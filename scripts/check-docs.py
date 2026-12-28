#!/usr/bin/env python3
"""Documentation consistency checker for the Themis Lang repository.

Run from the repository root:

    python3 scripts/check-docs.py
    python3 scripts/check-docs.py --self-test

The default mode checks the tracked files of the repository that contains
the current working directory. The --self-test mode builds small throwaway
git repositories in a temporary directory outside the repository and
verifies that each rule reports PASS and FAIL as expected.
"""

from __future__ import annotations

import argparse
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

SPEC_DIR_PREFIX = "spec/"
SPEC_VERSION_SAFE_RE = re.compile(r"^0\.\d+\.\d+$")
SPEC_VERSION_FORBIDDEN_RE = re.compile(r"^([1-9]\d*)\.\d+\.\d+$")
SPEC_VERSION_LINE_RE = re.compile(r"^\*\*Version:\*\*[ \t]*(.+?)[ \t]*$", re.MULTILINE)
SPEC_METADATA_MARKERS = ("**Document ID:**", "**Version:**", "**Status:**")
SPEC_FILENAME_VERSION_RE = re.compile(r"-v\d+\.\d+\.\d+\.md$")

BANNED_TEXT_EXTENSIONS = (".md", ".json", ".yml", ".yaml", ".py")
BANNED_EXEMPT_FILES = frozenset({"scripts/check-docs.py", ".gitignore"})
BANNED_PATTERNS = (
    ("/Users/", re.compile(r"/Users/")),
    ("techlead", re.compile(r"techlead")),
    ("kanban", re.compile(r"kanban")),
    ("brainstorm", re.compile(r"brainstorm")),
    ("notes/", re.compile(r"notes/")),
    ("internal/", re.compile(r"internal/")),
    ("task id t_[0-9a-f]{8}", re.compile(r"t_[0-9a-f]{8}")),
    ("Vietnamese character", re.compile(r"[\u00c0-\u1ef9]")),
)

LINK_RE = re.compile(r"\]\(([^)\n]+)\)")
LINK_SKIP_PREFIXES = ("http://", "https://", "mailto:", "#")
INLINE_CODE_RE = re.compile(r"`[^`\n]*`")

DOC_INDEX_PATH = "spec/documentation-index.md"
DOC_INDEX_HEADING = "Document inventory"
DOC_INDEX_PATH_RE = re.compile(r"spec/[A-Za-z0-9_./-]+\.md")


@dataclass
class RuleResult:
    name: str
    passed: bool
    failures: list = field(default_factory=list)


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------


def read_text(root: str, rel: str) -> str:
    """Read a tracked file as UTF-8 text, replacing undecodable bytes."""
    with open(os.path.join(root, rel), "r", encoding="utf-8", errors="replace") as fh:
        return fh.read()


def git_env() -> dict:
    """Return an environment that isolates fixture commands from parent git state."""
    env = dict(os.environ)
    for key in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):
        env.pop(key, None)
    return env


def git_run(args: list, cwd: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git"] + args,
        cwd=cwd,
        env=git_env(),
        capture_output=True,
        text=True,
    )


def tracked_files(root: str) -> list:
    """Return the list of files tracked by git in the repository at root."""
    proc = git_run(["ls-files", "-z"], root)
    if proc.returncode != 0:
        message = proc.stderr.strip() or "git ls-files failed"
        raise SystemExit(f"FAIL git ls-files: {message}")
    return [path for path in proc.stdout.split("\0") if path]


def strip_code_blocks(text: str) -> str:
    """Blank out fenced code blocks so examples are not scanned as links."""
    output = []
    in_fence = False
    for line in text.splitlines():
        stripped = line.lstrip()
        if stripped.startswith("```") or stripped.startswith("~~~"):
            in_fence = not in_fence
            output.append("")
            continue
        output.append("" if in_fence else line)
    return "\n".join(output)


# ---------------------------------------------------------------------------
# Rules
# ---------------------------------------------------------------------------


def check_spec_metadata(root: str, files: list) -> list:
    """Rule 1: every spec Markdown file carries metadata with a 0.y.z version."""
    failures = []
    for rel in sorted(f for f in files if f.startswith(SPEC_DIR_PREFIX) and f.endswith(".md")):
        text = read_text(root, rel)
        for marker in SPEC_METADATA_MARKERS:
            if marker not in text:
                failures.append(f"{rel}: missing {marker}")
        match = SPEC_VERSION_LINE_RE.search(text)
        if match is None:
            if "**Version:**" in text:
                failures.append(f"{rel}: **Version:** has no value")
            continue
        version = match.group(1).strip()
        if SPEC_VERSION_SAFE_RE.match(version):
            continue
        if SPEC_VERSION_FORBIDDEN_RE.match(version):
            failures.append(
                f"{rel}: version {version} is not allowed; "
                "1.0.0 and above require project owner approval"
            )
        else:
            failures.append(
                f"{rel}: version {version!r} does not match 0.<minor>.<patch>"
            )
    return failures


def check_spec_filenames(root: str, files: list) -> list:
    """Rule 2: spec file names do not embed a version suffix."""
    failures = []
    for rel in sorted(files):
        if rel.startswith(SPEC_DIR_PREFIX) and SPEC_FILENAME_VERSION_RE.search(rel):
            failures.append(
                f"{rel}: spec file name contains a version suffix; "
                "keep the version in the **Version:** field only"
            )
    return failures


def check_banned_patterns(root: str, files: list) -> list:
    """Rule 3: tracked text files contain no internal or non-English markers."""
    failures = []
    for rel in sorted(files):
        if rel in BANNED_EXEMPT_FILES:
            continue
        if not rel.endswith(BANNED_TEXT_EXTENSIONS):
            continue
        text = read_text(root, rel)
        for lineno, line in enumerate(text.splitlines(), 1):
            for label, pattern in BANNED_PATTERNS:
                if pattern.search(line):
                    failures.append(f"{rel}:{lineno}: banned pattern {label}")
    return failures


def check_tracked_ignored(root: str, files: list) -> list:
    """Rule 4: no tracked file is also matched by ignore rules."""
    proc = git_run(["ls-files", "-ci", "--exclude-standard"], root)
    if proc.returncode != 0:
        message = proc.stderr.strip() or "git ls-files -ci --exclude-standard failed"
        return [message]
    failures = []
    for path in proc.stdout.splitlines():
        path = path.strip()
        if path:
            failures.append(
                f"{path}: tracked but ignored; untrack it or adjust the ignore rules"
            )
    return failures


def check_relative_links(root: str, files: list) -> list:
    """Rule 5: every relative Markdown link points at an existing local path."""
    failures = []
    for rel in sorted(f for f in files if f.endswith(".md")):
        text = strip_code_blocks(read_text(root, rel))
        base = os.path.dirname(rel)
        for lineno, line in enumerate(text.splitlines(), 1):
            line = INLINE_CODE_RE.sub(lambda m: " " * len(m.group(0)), line)
            for match in LINK_RE.finditer(line):
                target = match.group(1).strip()
                if not target:
                    continue
                if " " in target:
                    target = target.split(" ", 1)[0]
                target = target.strip("<>")
                if target.startswith(LINK_SKIP_PREFIXES):
                    continue
                path_part = target.split("#", 1)[0].split("?", 1)[0]
                if not path_part:
                    continue
                candidate = os.path.normpath(os.path.join(base, path_part))
                if not os.path.exists(os.path.join(root, candidate)):
                    failures.append(
                        f"{rel}:{lineno}: broken relative link {target!r} "
                        f"(resolved to {candidate})"
                    )
    return failures


def check_documentation_index(root: str, files: list) -> list:
    """Rule 6: the documentation index inventory lists existing spec files."""
    failures = []
    if DOC_INDEX_PATH not in files and not os.path.isfile(os.path.join(root, DOC_INDEX_PATH)):
        return failures
    text = read_text(root, DOC_INDEX_PATH)
    lines = text.splitlines()
    start_idx = None
    heading_level = None
    for index, line in enumerate(lines):
        stripped = line.lstrip()
        if stripped.startswith("#") and DOC_INDEX_HEADING in line:
            start_idx = index
            heading_level = len(stripped) - len(stripped.lstrip("#"))
            break
    if start_idx is None:
        if DOC_INDEX_HEADING in text:
            failures.append(
                f"{DOC_INDEX_PATH}: {DOC_INDEX_HEADING!r} must be a Markdown heading"
            )
        else:
            failures.append(f"{DOC_INDEX_PATH}: missing {DOC_INDEX_HEADING!r} section")
        return failures

    section = []
    for line in lines[start_idx + 1:]:
        stripped = line.lstrip()
        if stripped.startswith("#"):
            level = len(stripped) - len(stripped.lstrip("#"))
            if level <= heading_level:
                break
        section.append(line)

    paths = []
    for line in section:
        for match in DOC_INDEX_PATH_RE.finditer(line):
            path = match.group(0)
            if path not in paths:
                paths.append(path)

    if not paths:
        failures.append(
            f"{DOC_INDEX_PATH}: {DOC_INDEX_HEADING!r} lists no spec Markdown paths"
        )
    for path in paths:
        if not os.path.isfile(os.path.join(root, path)):
            failures.append(
                f"{DOC_INDEX_PATH}: inventory path {path} does not exist"
            )
    return failures


CHECKS = (
    ("spec-metadata", check_spec_metadata),
    ("spec-filename", check_spec_filenames),
    ("banned-patterns", check_banned_patterns),
    ("tracked-ignored", check_tracked_ignored),
    ("relative-links", check_relative_links),
    ("documentation-index", check_documentation_index),
)


def run_checks(root: str) -> list:
    """Run every rule against the git repository at root."""
    files = tracked_files(root)
    results = []
    for name, check in CHECKS:
        failures = check(root, files)
        results.append(RuleResult(name=name, passed=not failures, failures=failures))
    return results


def report(results: list) -> int:
    """Print PASS or FAIL for each rule and return the process exit code."""
    failed = 0
    for result in results:
        status = "PASS" if result.passed else "FAIL"
        print(f"{status} {result.name}")
        if not result.passed:
            failed += 1
            for message in result.failures:
                print(f"  - {message}")
    total = len(results)
    print(f"SUMMARY: {total - failed}/{total} rules passed, {failed} failed")
    return 0 if failed == 0 else 1


# ---------------------------------------------------------------------------
# Self-test
# ---------------------------------------------------------------------------

VALID_SPEC = (
    "# Example Specification\n\n"
    "**Document ID:** EXAMPLE-SPEC-001  \n"
    "**Version:** 0.0.1  \n"
    "**Status:** Draft  \n\n"
    "Body text.\n"
)

VALID_INDEX = (
    "# Documentation Index\n\n"
    "**Document ID:** EXAMPLE-INDEX-001  \n"
    "**Version:** 0.0.1  \n"
    "**Status:** Draft  \n\n"
    "## 1. Document inventory\n\n"
    "| Document | Repository path |\n"
    "|---|---|\n"
    "| Example Specification | `spec/guide.md` |\n"
    "| Documentation Index | `spec/documentation-index.md` |\n"
)


def self_test() -> int:
    """Run fixtures for every rule in a temporary directory outside the repository."""
    tmp_base = tempfile.mkdtemp(prefix="check-docs-selftest-")
    script_dir = os.path.dirname(os.path.abspath(__file__))
    repo_root = os.path.dirname(script_dir)
    if os.path.commonpath([os.path.abspath(tmp_base), repo_root]) == repo_root:
        shutil.rmtree(tmp_base, ignore_errors=True)
        print("FAIL self-test: temporary fixture directory is inside the repository")
        return 1

    case_counter = itertools.count(1)

    def make_fixture(files: dict, force_add: tuple = ()) -> str:
        root = os.path.join(tmp_base, f"case-{next(case_counter):02d}")
        os.makedirs(root)
        for rel, content in files.items():
            path = os.path.join(root, rel)
            parent = os.path.dirname(path)
            if parent:
                os.makedirs(parent, exist_ok=True)
            with open(path, "w", encoding="utf-8") as fh:
                fh.write(content)
        init = git_run(["init", "-q"], root)
        if init.returncode != 0:
            raise AssertionError(f"git init failed: {init.stderr.strip()}")
        add = git_run(["add", "-A"], root)
        if add.returncode != 0:
            raise AssertionError(f"git add failed: {add.stderr.strip()}")
        for rel in force_add:
            forced = git_run(["add", "-f", rel], root)
            if forced.returncode != 0:
                raise AssertionError(f"git add -f failed: {forced.stderr.strip()}")
        return root

    def checks_for(files: dict, force_add: tuple = ()) -> dict:
        root = make_fixture(files, force_add=force_add)
        return {result.name: result for result in run_checks(root)}

    def expect(results: dict, rule: str, should_fail: bool, needle: str = None) -> None:
        result = results[rule]
        if should_fail and result.passed:
            raise AssertionError(f"rule {rule} was expected to fail but passed")
        if not should_fail and not result.passed:
            raise AssertionError(
                f"rule {rule} was expected to pass but failed: {result.failures}"
            )
        if needle is not None and not any(needle in message for message in result.failures):
            raise AssertionError(
                f"rule {rule} failures do not mention {needle!r}: {result.failures}"
            )

    tests = []

    def register(name: str):
        def decorator(fn):
            tests.append((name, fn))
            return fn

        return decorator

    @register("clean fixture passes every rule")
    def _clean():
        results = checks_for({
            ".gitignore": "internal/\n",
            "README.md": "# Example\n\nSee [the guide](spec/guide.md).\n",
            "spec/guide.md": VALID_SPEC,
            "spec/documentation-index.md": VALID_INDEX,
        })
        for rule, result in results.items():
            if not result.passed:
                raise AssertionError(f"rule {rule} failed on clean fixture: {result.failures}")

    @register("rule 1 rejects missing metadata")
    def _rule1_missing():
        results = checks_for({
            "README.md": "# Example\n",
            "spec/guide.md": "# Specification\n\nBody without metadata.\n",
        })
        expect(results, "spec-metadata", True, "missing **Document ID:**")
        expect(results, "spec-metadata", True, "missing **Version:**")
        expect(results, "spec-metadata", True, "missing **Status:**")

    @register("rule 1 rejects version 1.0.0 and above")
    def _rule1_major():
        results = checks_for({
            "README.md": "# Example\n",
            "spec/guide.md": (
                "# Specification\n\n"
                "**Document ID:** EXAMPLE-SPEC-001  \n"
                "**Version:** 1.0.0  \n"
                "**Status:** Draft  \n"
            ),
        })
        expect(
            results,
            "spec-metadata",
            True,
            "1.0.0 and above require project owner approval",
        )

    @register("rule 1 rejects a version that does not match 0.y.z")
    def _rule1_pattern():
        results = checks_for({
            "README.md": "# Example\n",
            "spec/guide.md": (
                "# Specification\n\n"
                "**Document ID:** EXAMPLE-SPEC-001  \n"
                "**Version:** 0.1  \n"
                "**Status:** Draft  \n"
            ),
        })
        expect(results, "spec-metadata", True, "does not match 0.<minor>.<patch>")

    @register("rule 2 rejects a version suffix in a spec filename")
    def _rule2():
        results = checks_for({
            "README.md": "# Example\n",
            "spec/guide-v0.0.1.md": VALID_SPEC,
        })
        expect(results, "spec-filename", True, "version suffix")
        expect(results, "spec-metadata", False)

    @register("rule 3 rejects each banned pattern")
    def _rule3():
        samples = (
            ("/Users/", "see /Users/example/project/file.txt"),
            ("techlead", "the techlead reviewed this change"),
            ("kanban", "the kanban board shows the task"),
            ("brainstorm", "notes from the brainstorm session"),
            ("notes/", "see notes/archive.md for context"),
            ("internal/", "see internal/plan.md for context"),
            ("task id t_[0-9a-f]{8}", "task t_deadbeef is complete"),
            ("Vietnamese character", "T\u00e0i li\u1ec7u n\u1ed9i b\u1ed9"),
        )
        for label, sample in samples:
            results = checks_for({"README.md": f"# Example\n\n{sample}\n"})
            expect(results, "banned-patterns", True, label)

    @register("rule 3 exempts the checker script and .gitignore")
    def _rule3_exempt():
        results = checks_for({
            ".gitignore": "notes/\ninternal/\n",
            "scripts/check-docs.py": "# techlead kanban /Users/ t_deadbeef\n",
            "README.md": "# Example\n\nClean text.\n",
        })
        expect(results, "banned-patterns", False)

    @register("rule 4 rejects a tracked file that is ignored")
    def _rule4():
        results = checks_for(
            {
                ".gitignore": "ignored.md\n",
                "ignored.md": "tracked but ignored content\n",
                "README.md": "# Example\n",
            },
            force_add=("ignored.md",),
        )
        expect(results, "tracked-ignored", True, "tracked but ignored")

    @register("rule 5 rejects a broken relative Markdown link")
    def _rule5():
        results = checks_for({
            "README.md": "# Example\n\nSee [the guide](docs/missing.md).\n",
        })
        expect(results, "relative-links", True, "broken relative link")

    @register("rule 5 ignores external, anchor, and mailto links")
    def _rule5_skip():
        results = checks_for({
            "README.md": (
                "# Example\n\n"
                "[site](https://example.com) "
                "[anchor](#example) "
                "[mail](mailto:docs@example.com) "
                "[guide](spec/guide.md) "
                "[section](spec/guide.md#body)\n"
            ),
            "spec/guide.md": VALID_SPEC,
        })
        expect(results, "relative-links", False)

    @register("rule 6 rejects an inventory path that does not exist")
    def _rule6():
        index = VALID_INDEX + "| Missing Specification | `spec/missing.md` |\n"
        results = checks_for({
            "README.md": "# Example\n",
            "spec/guide.md": VALID_SPEC,
            "spec/documentation-index.md": index,
        })
        expect(results, "documentation-index", True, "spec/missing.md")

    @register("rule 6 rejects an index without the Document inventory heading")
    def _rule6_heading():
        index = (
            "# Documentation Index\n\n"
            "**Document ID:** EXAMPLE-INDEX-001  \n"
            "**Version:** 0.0.1  \n"
            "**Status:** Draft  \n\n"
            "No inventory table here.\n"
        )
        results = checks_for({
            "README.md": "# Example\n",
            "spec/documentation-index.md": index,
        })
        expect(results, "documentation-index", True, "Document inventory")

    @register("rule 6 passes when the documentation index is absent")
    def _rule6_absent():
        results = checks_for({"README.md": "# Example\n"})
        expect(results, "documentation-index", False)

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
        description="Check documentation consistency rules for this repository."
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="Run rule fixtures in a temporary directory outside the repository.",
    )
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if not os.path.isdir(".git") and not os.path.isfile(".git"):
        print("FAIL not in a git repository root; run from the repository root")
        return 1
    return report(run_checks(os.getcwd()))


if __name__ == "__main__":
    sys.exit(main())
