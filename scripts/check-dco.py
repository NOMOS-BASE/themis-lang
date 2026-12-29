#!/usr/bin/env python3
"""Developer Certificate of Origin (DCO 1.1) sign-off checker.

Run from anywhere inside the repository (the repository root is resolved
with git rev-parse --show-toplevel):

    python3 scripts/check-dco.py --base <sha> --head <sha>
    python3 scripts/check-dco.py --self-test

Every non-merge commit in the range base..head must carry a
"Signed-off-by: <Name> <email>" trailer whose email matches the commit
author email (case-insensitive). Merge commits (two or more parents) are
skipped because they do not introduce changes of their own. When --base is
omitted, the range starts at origin/main; --head is always required and is
never guessed.

Exit codes: 0 when every checked commit has a matching sign-off, 1 when a
commit is missing or has a mismatched sign-off, 2 when arguments or git
input are invalid.
"""

from __future__ import annotations

import argparse
import contextlib
import io
import itertools
import os
import re
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field


# ---------------------------------------------------------------------------
# Rule configuration
# ---------------------------------------------------------------------------

DEFAULT_BASE = "origin/main"

# Field separators for the git log --format payload. The record separator
# and the field separator are ASCII control characters that cannot appear
# in a commit message or identity in practice.
RECORD_SEP = "\x1e"
FIELD_SEP = "\x1f"
LOG_FORMAT = "%H%x1f%P%x1f%an%x1f%ae%x1f%B%x1e"

# A git trailer is "Token: value" at the end of the commit message. The token
# may contain letters, digits and hyphens; git treats the token case
# insensitively, so the DCO trailer key is matched case insensitively too.
TRAILER_RE = re.compile(r"^([A-Za-z][A-Za-z0-9-]*):[ \t]+(.*\S)[ \t]*$")
SIGNOFF_KEY = "signed-off-by"
IDENTITY_RE = re.compile(r"^(?P<name>.*?)\s*<(?P<email>[^<>\s]+@[^<>\s]+)>$")


@dataclass
class CommitResult:
    sha: str
    status: str
    reason: str = ""
    trailers: list = field(default_factory=list)


class GitError(Exception):
    """Raised when a git command needed by the checker fails."""


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------


def git_env(extra: dict = None) -> dict:
    """Return an environment that isolates git calls from parent git state."""
    env = dict(os.environ)
    for key in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):
        env.pop(key, None)
    if extra:
        env.update(extra)
    return env


def git_run(args: list, cwd: str, extra_env: dict = None) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git"] + args,
        cwd=cwd,
        env=git_env(extra_env),
        capture_output=True,
        text=True,
    )


def short_sha(sha: str) -> str:
    return sha[:12]


def resolve_repo_root(start_dir: str):
    """Return the git top-level directory for start_dir, or None."""
    proc = git_run(["rev-parse", "--show-toplevel"], start_dir)
    if proc.returncode != 0:
        return None
    root = proc.stdout.strip()
    if not root or not os.path.isdir(root):
        return None
    return root


def parse_message_trailers(message: str) -> list:
    """Return the (key, value) trailers at the end of a commit message.

    Only the final paragraph of the message is inspected, mirroring git's own
    interpretation of trailers: consecutive lines from the end that match the
    "Token: value" shape, plus indented continuation lines, are trailers.
    """
    lines = message.replace("\r\n", "\n").split("\n")
    while lines and not lines[-1].strip():
        lines.pop()
    trailers = []
    pending = None
    index = len(lines) - 1
    while index >= 0:
        line = lines[index]
        if not line.strip():
            # A blank line inside the trailer block separates paragraphs;
            # keep walking only while trailers have already been found.
            break
        match = TRAILER_RE.match(line)
        if match:
            if pending is not None:
                trailers.append(pending)
            pending = (match.group(1).lower(), match.group(2).strip())
        elif line[:1] in (" ", "\t") and pending is not None:
            # Continuation line of the previous trailer value.
            key, value = pending
            pending = (key, (value + " " + line.strip()).strip())
        else:
            break
        index -= 1
    if pending is not None:
        trailers.append(pending)
    trailers.reverse()
    return trailers


def check_commit(sha: str, parents: list, message: str, author_email: str) -> CommitResult:
    """Check the DCO sign-off of a single commit."""
    if len(parents) >= 2:
        return CommitResult(
            sha=sha,
            status="SKIP",
            reason="merge commit",
        )
    if not message.strip():
        return CommitResult(sha=sha, status="FAIL", reason="empty commit message")
    trailers = parse_message_trailers(message)
    signoffs = [value for key, value in trailers if key == SIGNOFF_KEY]
    author = author_email.strip().lower()
    if not signoffs:
        return CommitResult(
            sha=sha,
            status="FAIL",
            reason="missing Signed-off-by trailer",
        )
    emails = []
    for value in signoffs:
        match = IDENTITY_RE.match(value.strip())
        if match is None:
            emails.append(None)
            continue
        emails.append(match.group("email").strip().lower())
    if any(email == author for email in emails):
        return CommitResult(
            sha=sha,
            status="PASS",
            reason="Signed-off-by matches the author email",
        )
    found = ", ".join(value for value in signoffs)
    return CommitResult(
        sha=sha,
        status="FAIL",
        reason=(
            f"Signed-off-by email does not match author email "
            f"<{author_email.strip()}>: {found}"
        ),
    )


def list_commits(root: str, base: str, head: str) -> list:
    """Return (sha, parents, author_email, message) tuples for base..head."""
    proc = git_run(
        ["log", "--no-decorate", f"--format={LOG_FORMAT}", f"{base}..{head}", "--"],
        root,
    )
    if proc.returncode != 0:
        message = proc.stderr.strip() or f"git log {base}..{head} failed"
        raise GitError(message)
    commits = []
    for record in proc.stdout.split(RECORD_SEP):
        record = record.lstrip("\n")
        if not record.strip():
            continue
        fields = record.split(FIELD_SEP)
        if len(fields) < 5:
            raise GitError(f"unexpected git log output: {record!r}")
        sha, parents_raw, _author_name, author_email, message = fields[:5]
        parents = parents_raw.split()
        commits.append((sha.strip(), parents, author_email, message))
    return commits


def check_range(root: str, base: str, head: str) -> list:
    """Check every non-merge commit in base..head; raise GitError on git failure."""
    results = []
    for sha, parents, author_email, message in list_commits(root, base, head):
        results.append(check_commit(sha, parents, message, author_email))
    return results


def report(results: list) -> int:
    """Print one line per commit plus a summary and return the exit code."""
    passed = failed = skipped = 0
    for result in results:
        if result.status == "PASS":
            passed += 1
        elif result.status == "SKIP":
            skipped += 1
        else:
            failed += 1
        reason = f" {result.reason}" if result.reason else ""
        print(f"{result.status} {short_sha(result.sha)}{reason}")
    total = passed + failed
    print(
        f"SUMMARY: {passed}/{total} commits signed off, "
        f"{skipped} skipped, {failed} failed"
    )
    return 0 if failed == 0 else 1


# ---------------------------------------------------------------------------
# Self-test
# ---------------------------------------------------------------------------

FIXTURE_IDENTITY = {
    "GIT_AUTHOR_NAME": "Example Author",
    "GIT_AUTHOR_EMAIL": "author@example.com",
    "GIT_COMMITTER_NAME": "Example Author",
    "GIT_COMMITTER_EMAIL": "author@example.com",
}

# Command line overrides that make fixture commits independent of the
# developer's ambient git config (gpg signing, commit templates, hooks).
FIXTURE_GIT_CONFIG = [
    "-c",
    "commit.gpgSign=false",
    "-c",
    "commit.template=",
    "-c",
    "core.hooksPath=/dev/null",
]


def self_test() -> int:
    """Run DCO fixtures in a temporary directory outside the repository."""
    tmp_base = tempfile.mkdtemp(prefix="check-dco-selftest-")
    script_dir = os.path.dirname(os.path.abspath(__file__))
    repo_root = os.path.dirname(script_dir)
    if os.path.commonpath([os.path.abspath(tmp_base), repo_root]) == repo_root:
        shutil.rmtree(tmp_base, ignore_errors=True)
        print("FAIL self-test: temporary fixture directory is inside the repository")
        return 1

    case_counter = itertools.count(1)
    ambient_env = {}

    def fixture_env(extra: dict = None) -> dict:
        env = dict(ambient_env)
        if extra:
            env.update(extra)
        return env

    def fixture_git(args: list, cwd: str, extra_env: dict = None):
        return git_run(FIXTURE_GIT_CONFIG + args, cwd, extra_env=fixture_env(extra_env))

    def new_repo() -> str:
        root = os.path.join(tmp_base, f"case-{next(case_counter):02d}")
        os.makedirs(root)
        proc = fixture_git(["init", "-q", "-b", "main"], root)
        if proc.returncode != 0:
            raise AssertionError(f"git init failed: {proc.stderr.strip()}")
        return root

    def commit(root: str, filename: str, content: str, message: str, identity: dict = None) -> str:
        path = os.path.join(root, filename)
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(content)
        add = fixture_git(["add", filename], root)
        if add.returncode != 0:
            raise AssertionError(f"git add failed: {add.stderr.strip()}")
        env = dict(FIXTURE_IDENTITY)
        if identity:
            env.update(identity)
        proc = fixture_git(["commit", "-q", "-m", message], root, extra_env=env)
        if proc.returncode != 0:
            raise AssertionError(f"git commit failed: {proc.stderr.strip()}")
        rev = fixture_git(["rev-parse", "HEAD"], root)
        if rev.returncode != 0:
            raise AssertionError(f"git rev-parse failed: {rev.stderr.strip()}")
        return rev.stdout.strip()

    def run_cases(root: str, base: str, head: str) -> list:
        try:
            return check_range(root, base, head)
        except GitError as exc:
            raise AssertionError(f"check_range raised: {exc}") from exc

    tests = []

    def register(name: str):
        def decorator(fn):
            tests.append((name, fn))
            return fn

        return decorator

    @register("commit with matching sign-off passes")
    def _matching_signoff():
        root = new_repo()
        base = commit(root, "a.txt", "one\n", "chore: base commit")
        head = commit(
            root,
            "b.txt",
            "two\n",
            "feat: add signed commit\n\nSigned-off-by: Example Author <author@example.com>\n",
        )
        results = run_cases(root, base, head)
        if len(results) != 1 or results[0].status != "PASS":
            raise AssertionError(f"expected one PASS, got {results}")

    @register("commit without sign-off fails")
    def _missing_signoff():
        root = new_repo()
        base = commit(root, "a.txt", "one\n", "chore: base commit")
        head = commit(root, "b.txt", "two\n", "feat: add unsigned commit\n")
        results = run_cases(root, base, head)
        if len(results) != 1 or results[0].status != "FAIL":
            raise AssertionError(f"expected one FAIL, got {results}")
        if "missing Signed-off-by" not in results[0].reason:
            raise AssertionError(f"unexpected reason: {results[0].reason}")

    @register("sign-off with a different email fails")
    def _mismatched_signoff():
        root = new_repo()
        base = commit(root, "a.txt", "one\n", "chore: base commit")
        head = commit(
            root,
            "b.txt",
            "two\n",
            "feat: add mismatched commit\n\nSigned-off-by: Someone Else <other@example.com>\n",
        )
        results = run_cases(root, base, head)
        if len(results) != 1 or results[0].status != "FAIL":
            raise AssertionError(f"expected one FAIL, got {results}")
        if "does not match author email" not in results[0].reason:
            raise AssertionError(f"unexpected reason: {results[0].reason}")

    @register("unsigned merge commit is skipped and passes")
    def _merge_commit_skipped():
        root = new_repo()
        base = commit(root, "a.txt", "one\n", "chore: base commit")
        checkout = fixture_git(["checkout", "-q", "-b", "feature"], root)
        if checkout.returncode != 0:
            raise AssertionError(f"git checkout failed: {checkout.stderr.strip()}")
        commit(
            root,
            "b.txt",
            "two\n",
            "feat: add feature commit\n\nSigned-off-by: Example Author <author@example.com>\n",
        )
        back = fixture_git(["checkout", "-q", "main"], root)
        if back.returncode != 0:
            raise AssertionError(f"git checkout failed: {back.stderr.strip()}")
        merge = fixture_git(
            ["merge", "-q", "--no-ff", "-m", "Merge branch feature", "feature"],
            root,
            extra_env=FIXTURE_IDENTITY,
        )
        if merge.returncode != 0:
            raise AssertionError(f"git merge failed: {merge.stderr.strip()}")
        rev = fixture_git(["rev-parse", "HEAD"], root)
        if rev.returncode != 0:
            raise AssertionError(f"git rev-parse failed: {rev.stderr.strip()}")
        head = rev.stdout.strip()
        results = run_cases(root, base, head)
        statuses = [result.status for result in results]
        if statuses.count("SKIP") != 1 or "FAIL" in statuses:
            raise AssertionError(f"expected one SKIP and no FAIL, got {results}")

    @register("empty range (base equals head) passes")
    def _empty_range():
        root = new_repo()
        base = commit(root, "a.txt", "one\n", "chore: base commit")
        results = run_cases(root, base, base)
        if results:
            raise AssertionError(f"expected no commits, got {results}")

    baseline_cases = list(tests)

    @register("fixtures ignore ambient gpgSign and hooks config")
    def _ambient_config_ignored():
        ambient_dir = os.path.join(tmp_base, "ambient-config")
        hooks_dir = os.path.join(ambient_dir, "hooks")
        os.makedirs(hooks_dir, exist_ok=True)
        config_path = os.path.join(ambient_dir, "gitconfig")
        with open(config_path, "w", encoding="utf-8") as fh:
            fh.write(
                "[commit]\n"
                "\tgpgSign = true\n"
                "[core]\n"
                f"\thooksPath = {hooks_dir.replace(os.sep, '/')}\n"
                "[gpg]\n"
                "\tprogram = /bin/false\n"
            )
        ambient_env.clear()
        ambient_env.update(
            {"GIT_CONFIG_GLOBAL": config_path, "GIT_CONFIG_SYSTEM": "/dev/null"}
        )
        try:
            for name, fn in baseline_cases:
                try:
                    fn()
                except AssertionError as exc:
                    raise AssertionError(f"{name}: {exc}") from exc
        finally:
            ambient_env.clear()

    @register("invocation from a repository subdirectory works")
    def _subdirectory_invocation():
        root = new_repo()
        base = commit(root, "a.txt", "one\n", "chore: base commit")
        head = commit(
            root,
            "b.txt",
            "two\n",
            "feat: add signed commit\n\nSigned-off-by: Example Author <author@example.com>\n",
        )
        subdir = os.path.join(root, "nested", "deeper")
        os.makedirs(subdir)
        previous = os.getcwd()
        buffer = io.StringIO()
        os.chdir(subdir)
        try:
            with contextlib.redirect_stdout(buffer):
                rc = main(["--base", base, "--head", head])
        finally:
            os.chdir(previous)
        output = buffer.getvalue()
        if rc != 0 or "SUMMARY: 1/1 commits signed off" not in output:
            raise AssertionError(
                f"expected rc 0 and a passing summary, got rc={rc} output={output!r}"
            )

    failed = 0
    for name, fn in tests:
        try:
            fn()
        except AssertionError as exc:
            failed += 1
            print(f"FAIL self-test: {name}: {exc}")
        except Exception as exc:  # noqa: BLE001 - report unexpected fixture errors
            failed += 1
            print(f"FAIL self-test: {name}: unexpected error: {exc}")
        else:
            print(f"PASS self-test: {name}")

    print(f"SUMMARY: {len(tests) - failed}/{len(tests)} self-tests passed, {failed} failed")
    shutil.rmtree(tmp_base, ignore_errors=True)
    return 0 if failed == 0 else 1


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description="Check DCO 1.1 sign-off trailers on commits in a revision range."
    )
    parser.add_argument(
        "--base",
        default=DEFAULT_BASE,
        help=f"Exclusive start revision of the range (default: {DEFAULT_BASE}).",
    )
    parser.add_argument(
        "--head",
        default=None,
        help="Inclusive end revision of the range; required unless --self-test.",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="Run DCO fixtures in a temporary directory outside the repository.",
    )
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if not args.head:
        print("FAIL --head is required (the checker does not guess the range end)")
        return 2
    root = resolve_repo_root(os.getcwd())
    if root is None:
        print("FAIL not inside a git repository; run from the repository or a subdirectory")
        return 2
    try:
        results = check_range(root, args.base, args.head)
    except GitError as exc:
        print(f"FAIL git error: {exc}")
        return 2
    return report(results)


if __name__ == "__main__":
    sys.exit(main())
