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

REPO_ORG_PATH = "docs/repo-organization.md"
LAYOUT_HEADING = "Tracked layout paths"
LAYOUT_BLOCK_RE = re.compile(r"```text[ \t]*\n(.*?)```", re.DOTALL)

RELEASE_SET_LINE_RE = re.compile(
    r"^\*\*Release set:\*\*[ \t]*(.+?)[ \t]*$", re.MULTILINE
)
VERSION_TOKEN_RE = re.compile(r"\b\d+\.\d+\.\d+\b")
DECISION_ROW_ID_RE = re.compile(r"^(L|X|O|D)-\d+$")
DR_PATH_PREFIX = "docs/decisions/DR-"
DR_TEXT_BLOCK_RE = re.compile(r"```text[ \t]*\n(.*?)```", re.DOTALL)
REF_DEF_RE = re.compile(r"^[ ]{0,3}\[([^\]]+)\]:\s*(\S+)")
REF_USAGE_RE = re.compile(r"\[([^\[\]\n]+)\]\[([^\[\]\n]*)\]")

PUBLIC_PAGE_PATHS = (
    "docs/landing.md",
    "docs/feature-roadmap.md",
    "docs/technical-roadmap.md",
)
PUBLIC_RELEASE_SET_RE = re.compile(
    r"^\*\*Release set:\*\*[ \t]*(\d+\.\d+\.\d+)[ \t]*$", re.MULTILINE
)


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
    for rel in sorted(
        f for f in files if f.startswith(SPEC_DIR_PREFIX) and f.endswith(".md")
    ):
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
    if DOC_INDEX_PATH not in files and not os.path.isfile(
        os.path.join(root, DOC_INDEX_PATH)
    ):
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
    for line in lines[start_idx + 1 :]:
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
            failures.append(f"{DOC_INDEX_PATH}: inventory path {path} does not exist")
    return failures


def release_set_paths(root: str) -> set:
    """Return the release-set document paths from the INDEX inventory table.

    Only the six documents in the inventory table are release-set members.
    Companion artifacts (for example spec/tir/) sit in a later subsection and
    carry their own version, so they are excluded here.
    """
    if not os.path.isfile(os.path.join(root, DOC_INDEX_PATH)):
        return set()
    paths = set()
    in_inventory = False
    for line in read_text(root, DOC_INDEX_PATH).splitlines():
        stripped = line.lstrip()
        if stripped.startswith("#") and DOC_INDEX_HEADING in line:
            in_inventory = True
            continue
        if not in_inventory:
            continue
        if stripped.startswith("#"):
            break
        if stripped.startswith("|"):
            for match in DOC_INDEX_PATH_RE.finditer(stripped):
                paths.add(match.group(0))
    return paths


def check_release_set_version(root: str, files: list) -> list:
    """Rule 7: release-set spec headers, index version and release-set line agree."""
    failures = []
    spec_versions = {}
    in_release_set = release_set_paths(root)
    for rel in sorted(f for f in files if f in in_release_set):
        text = read_text(root, rel)
        match = SPEC_VERSION_LINE_RE.search(text)
        if match is not None:
            spec_versions[rel] = match.group(1).strip()

    index_text = None
    if DOC_INDEX_PATH in files or os.path.isfile(os.path.join(root, DOC_INDEX_PATH)):
        index_text = read_text(root, DOC_INDEX_PATH)
    index_match = (
        SPEC_VERSION_LINE_RE.search(index_text) if index_text is not None else None
    )
    index_version = index_match.group(1).strip() if index_match is not None else None

    if len(set(spec_versions.values())) > 1:
        failures.append(
            "spec headers disagree on **Version:** "
            + ", ".join(
                f"{rel}={version}" for rel, version in sorted(spec_versions.items())
            )
        )
    if index_version is None:
        if spec_versions:
            failures.append(
                f"{DOC_INDEX_PATH}: missing **Version:** to compare against spec headers"
            )
        return failures

    for rel, version in sorted(spec_versions.items()):
        if version != index_version:
            failures.append(
                f"{rel}: version {version!r} does not match index version {index_version!r}"
            )

    if index_text is not None:
        release_match = RELEASE_SET_LINE_RE.search(index_text)
        if release_match is not None:
            for token in VERSION_TOKEN_RE.findall(release_match.group(1)):
                if token != index_version:
                    failures.append(
                        f"{DOC_INDEX_PATH}: release set version {token} does not match "
                        f"index version {index_version}"
                    )
    return failures


def check_public_pages_release_set(root: str, files: list) -> list:
    """Rule 11: public page release-set headers match the release-set version."""
    expected = None
    if os.path.isfile(os.path.join(root, DOC_INDEX_PATH)):
        match = SPEC_VERSION_LINE_RE.search(read_text(root, DOC_INDEX_PATH))
        if match is not None:
            expected = match.group(1).strip()
    else:
        versions = set()
        for rel in release_set_paths(root):
            if os.path.isfile(os.path.join(root, rel)):
                match = SPEC_VERSION_LINE_RE.search(read_text(root, rel))
                if match is not None:
                    versions.add(match.group(1).strip())
        if len(versions) == 1:
            expected = next(iter(versions))
    if expected is None:
        return []
    failures = []
    for rel in PUBLIC_PAGE_PATHS:
        if not os.path.isfile(os.path.join(root, rel)):
            continue
        match = PUBLIC_RELEASE_SET_RE.search(read_text(root, rel))
        if match is None:
            failures.append(f"{rel}: missing **Release set:** header")
        else:
            version = match.group(1)
            if version != expected:
                failures.append(
                    f"{rel}: release set version {version} does not match "
                    f"expected release-set version {expected}"
                )
    return failures


def check_decision_register(root: str, files: list) -> list:
    """Rule 8: decision records match the index decision register."""
    failures = []
    records = sorted(
        f for f in files if f.startswith(DR_PATH_PREFIX) and f.endswith(".md")
    )
    index_text = None
    if DOC_INDEX_PATH in files or os.path.isfile(os.path.join(root, DOC_INDEX_PATH)):
        index_text = read_text(root, DOC_INDEX_PATH)

    section_lines = None
    if index_text is not None:
        lines = index_text.splitlines()
        for index, line in enumerate(lines):
            stripped = line.lstrip()
            if stripped.startswith("## ") and "Decision register" in stripped:
                section_lines = []
                for section_line in lines[index + 1 :]:
                    section_stripped = section_line.lstrip()
                    if section_stripped.startswith("#"):
                        level = len(section_stripped) - len(
                            section_stripped.lstrip("#")
                        )
                        if level <= 2:
                            break
                    section_lines.append(section_line)
                break

    if section_lines is None:
        if records:
            failures.append(
                f"{DOC_INDEX_PATH}: missing '## 3. Decision register' section"
            )
        return failures

    rows = []
    for line in section_lines:
        stripped = line.strip()
        if not stripped.startswith("|"):
            continue
        cells = [cell.strip() for cell in stripped.strip("|").split("|")]
        if len(cells) < 3:
            continue
        if DECISION_ROW_ID_RE.match(cells[0]):
            rows.append((cells[0], cells[2]))
    row_status = {decision_id: status for decision_id, status in rows}

    record_data = []
    for rel in records:
        stem = os.path.splitext(os.path.basename(rel))[0]
        text = read_text(root, rel)
        block_match = DR_TEXT_BLOCK_RE.search(text)
        if block_match is None:
            failures.append(f"{rel}: missing ```text header block")
            continue
        header = {}
        for line in block_match.group(1).splitlines():
            if ":" in line:
                key, value = line.split(":", 1)
                header[key.strip()] = value.strip()
        record_id = header.get("Record ID")
        decision_id = header.get("Decision ID")
        status = header.get("Status")
        for field_name, field_value in (
            ("Record ID", record_id),
            ("Decision ID", decision_id),
            ("Status", status),
        ):
            if not field_value:
                failures.append(f"{rel}: missing {field_name} in header")
        if record_id and record_id != stem:
            failures.append(
                f"{rel}: Record ID {record_id!r} does not match file name {stem!r}"
            )
        if decision_id and decision_id not in row_status:
            failures.append(
                f"{rel}: Decision ID {decision_id} not found in the index decision register"
            )
        if decision_id and status and decision_id in row_status:
            if status != row_status[decision_id]:
                failures.append(
                    f"{rel}: status {status!r} does not match index row "
                    f"{decision_id} status {row_status[decision_id]!r}"
                )
        record_data.append((decision_id, status))

    decided_od_rows = [
        decision_id
        for decision_id, status in rows
        if status == "DECIDED" and re.match(r"^(O|D)-", decision_id)
    ]
    decided_records = sum(1 for _, status in record_data if status == "DECIDED")
    if len(decided_od_rows) != decided_records:
        failures.append(
            f"DECIDED record count ({decided_records}) does not match DECIDED "
            f"O-/D- row count in the index ({len(decided_od_rows)})"
        )
    record_decision_ids = {decision_id for decision_id, _ in record_data if decision_id}
    for decision_id in decided_od_rows:
        if decision_id not in record_decision_ids:
            failures.append(
                f"{decision_id}: DECIDED index row has no matching decision record"
            )
    return failures


def check_changelog_entry(root: str, files: list) -> list:
    """Rule 9: CHANGELOG.md carries an entry for the index version."""
    failures = []
    if DOC_INDEX_PATH not in files and not os.path.isfile(
        os.path.join(root, DOC_INDEX_PATH)
    ):
        return failures
    index_text = read_text(root, DOC_INDEX_PATH)
    index_match = SPEC_VERSION_LINE_RE.search(index_text)
    if index_match is None:
        return [f"{DOC_INDEX_PATH}: missing **Version:** for changelog check"]
    version = index_match.group(1).strip()

    changelog = "CHANGELOG.md"
    if changelog not in files and not os.path.isfile(os.path.join(root, changelog)):
        return [f"{changelog}: file is missing"]
    text = read_text(root, changelog)
    heading_re = re.compile(
        rf"^## \[{re.escape(version)}\](?: - \d{{4}}-\d{{2}}-\d{{2}})?[ \t]*$",
        re.MULTILINE,
    )
    if heading_re.search(text) is None:
        failures.append(
            f"{changelog}: missing heading '## [{version}]' for the index version"
        )
    return failures


def check_reference_links(root: str, files: list) -> list:
    """Rule 10: reference-style Markdown definitions and usages resolve."""
    failures = []

    def normalize(label: str) -> str:
        return re.sub(r"\s+", " ", label.strip().lower())

    for rel in sorted(f for f in files if f.endswith(".md")):
        text = strip_code_blocks(read_text(root, rel))
        base = os.path.dirname(rel)
        processed = [
            INLINE_CODE_RE.sub(lambda m: " " * len(m.group(0)), line)
            for line in text.splitlines()
        ]
        labels = set()
        for lineno, line in enumerate(processed, 1):
            match = REF_DEF_RE.match(line)
            if match is None:
                continue
            labels.add(normalize(match.group(1)))
            target = match.group(2).strip("<>")
            if target.startswith(LINK_SKIP_PREFIXES):
                continue
            path_part = target.split("#", 1)[0].split("?", 1)[0]
            if not path_part:
                continue
            candidate = os.path.normpath(os.path.join(base, path_part))
            if not os.path.exists(os.path.join(root, candidate)):
                failures.append(
                    f"{rel}:{lineno}: broken reference-style definition target "
                    f"{target!r} (resolved to {candidate})"
                )
        for lineno, line in enumerate(processed, 1):
            for match in REF_USAGE_RE.finditer(line):
                link_text = match.group(1)
                label = match.group(2)
                if not link_text.strip():
                    continue
                if not label:
                    label = link_text
                normalized = normalize(label)
                if not normalized:
                    continue
                if normalized not in labels:
                    failures.append(
                        f"{rel}:{lineno}: unresolved reference-style usage "
                        f"label {label!r}"
                    )
    return failures


def layout_paths(root: str) -> tuple:
    """Read the tracked layout path list from the repository organization document.

    Returns (paths, failures). The list is the fenced ```text block under the
    heading that contains LAYOUT_HEADING; a missing document, heading, block or
    an empty list is reported as a failure so the rule fails loud.
    """
    failures = []
    if not os.path.isfile(os.path.join(root, REPO_ORG_PATH)):
        return [], [f"{REPO_ORG_PATH}: file is missing"]
    lines = read_text(root, REPO_ORG_PATH).splitlines()
    start_idx = None
    for index, line in enumerate(lines):
        stripped = line.lstrip()
        if stripped.startswith("#") and LAYOUT_HEADING in line:
            start_idx = index
            break
    if start_idx is None:
        return [], [f"{REPO_ORG_PATH}: missing {LAYOUT_HEADING!r} section"]
    section = []
    for line in lines[start_idx + 1 :]:
        if line.lstrip().startswith("#"):
            break
        section.append(line)
    block_match = LAYOUT_BLOCK_RE.search("\n".join(section))
    if block_match is None:
        return [], [
            f"{REPO_ORG_PATH}: {LAYOUT_HEADING!r} section has no ```text block"
        ]
    paths = []
    for raw in block_match.group(1).splitlines():
        entry = raw.strip()
        if not entry or entry.startswith("#"):
            continue
        if not entry.endswith("/"):
            failures.append(
                f"{REPO_ORG_PATH}: layout path {entry!r} is not a directory path "
                "ending in '/'"
            )
            continue
        paths.append(entry)
    if not paths and not failures:
        failures.append(f"{REPO_ORG_PATH}: {LAYOUT_HEADING!r} list is empty")
    return paths, failures


def check_repository_layout(root: str, files: list) -> list:
    """Rule 12: every tracked layout path of record has at least one tracked file."""
    paths, failures = layout_paths(root)
    if failures:
        return failures
    for path in paths:
        prefix = path.rstrip("/") + "/"
        if not any(rel.startswith(prefix) for rel in files):
            failures.append(f"{path}: layout path has no tracked file")
    return failures


CHECKS = (
    ("spec-metadata", check_spec_metadata),
    ("spec-filename", check_spec_filenames),
    ("banned-patterns", check_banned_patterns),
    ("tracked-ignored", check_tracked_ignored),
    ("relative-links", check_relative_links),
    ("documentation-index", check_documentation_index),
    ("release-set-version", check_release_set_version),
    ("decision-register", check_decision_register),
    ("changelog-entry", check_changelog_entry),
    ("reference-links", check_reference_links),
    ("public-pages-release-set", check_public_pages_release_set),
    ("repository-layout", check_repository_layout),
)

ADVISORY_RULES = frozenset(
    {
        "release-set-version",
        "decision-register",
        "changelog-entry",
        "reference-links",
    }
)


def run_checks(root: str) -> list:
    """Run every rule against the git repository at root."""
    files = tracked_files(root)
    results = []
    for name, check in CHECKS:
        failures = check(root, files)
        results.append(RuleResult(name=name, passed=not failures, failures=failures))
    return results


def report(results: list, strict: bool = False) -> int:
    """Print PASS, FAIL or WARN for each rule and return the process exit code."""
    failed = 0
    warnings = 0
    for result in results:
        if result.passed:
            print(f"PASS {result.name}")
        elif result.name in ADVISORY_RULES and not strict:
            warnings += 1
            print(f"WARN {result.name}")
            for message in result.failures:
                print(f"  - {message}")
        else:
            failed += 1
            print(f"FAIL {result.name}")
            for message in result.failures:
                print(f"  - {message}")
    total = len(results)
    passed = total - failed - warnings
    print(
        f"SUMMARY: {passed}/{total} rules passed, {failed} failed, {warnings} warnings"
    )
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


def layout_doc(entries: str) -> str:
    """Return a repository organization document carrying the layout list."""
    return (
        "# Repository Organization\n\n"
        "### 1.1 Tracked layout paths\n\n"
        "```text\n"
        f"{entries}"
        "```\n"
    )


LAYOUT_DOC = layout_doc("spec/\ndocs/\n")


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
        if needle is not None and not any(
            needle in message for message in result.failures
        ):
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
        results = checks_for(
            {
                ".gitignore": "internal/\n",
                "CHANGELOG.md": "## [0.0.1]\n",
                "README.md": "# Example\n\nSee [the guide](spec/guide.md).\n",
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": VALID_INDEX,
                "docs/repo-organization.md": LAYOUT_DOC,
            }
        )
        for rule, result in results.items():
            if not result.passed:
                raise AssertionError(
                    f"rule {rule} failed on clean fixture: {result.failures}"
                )

    @register("rule 1 rejects missing metadata")
    def _rule1_missing():
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide.md": "# Specification\n\nBody without metadata.\n",
            }
        )
        expect(results, "spec-metadata", True, "missing **Document ID:**")
        expect(results, "spec-metadata", True, "missing **Version:**")
        expect(results, "spec-metadata", True, "missing **Status:**")

    @register("rule 1 rejects version 1.0.0 and above")
    def _rule1_major():
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide.md": (
                    "# Specification\n\n"
                    "**Document ID:** EXAMPLE-SPEC-001  \n"
                    "**Version:** 1.0.0  \n"
                    "**Status:** Draft  \n"
                ),
            }
        )
        expect(
            results,
            "spec-metadata",
            True,
            "1.0.0 and above require project owner approval",
        )

    @register("rule 1 rejects a version that does not match 0.y.z")
    def _rule1_pattern():
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide.md": (
                    "# Specification\n\n"
                    "**Document ID:** EXAMPLE-SPEC-001  \n"
                    "**Version:** 0.1  \n"
                    "**Status:** Draft  \n"
                ),
            }
        )
        expect(results, "spec-metadata", True, "does not match 0.<minor>.<patch>")

    @register("rule 2 rejects a version suffix in a spec filename")
    def _rule2():
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide-v0.0.1.md": VALID_SPEC,
            }
        )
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
        results = checks_for(
            {
                ".gitignore": "notes/\ninternal/\n",
                "scripts/check-docs.py": "# techlead kanban /Users/ t_deadbeef\n",
                "README.md": "# Example\n\nClean text.\n",
            }
        )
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
        results = checks_for(
            {
                "README.md": "# Example\n\nSee [the guide](docs/missing.md).\n",
            }
        )
        expect(results, "relative-links", True, "broken relative link")

    @register("rule 5 ignores external, anchor, and mailto links")
    def _rule5_skip():
        results = checks_for(
            {
                "README.md": (
                    "# Example\n\n"
                    "[site](https://example.com) "
                    "[anchor](#example) "
                    "[mail](mailto:docs@example.com) "
                    "[guide](spec/guide.md) "
                    "[section](spec/guide.md#body)\n"
                ),
                "spec/guide.md": VALID_SPEC,
            }
        )
        expect(results, "relative-links", False)

    @register("rule 6 rejects an inventory path that does not exist")
    def _rule6():
        index = VALID_INDEX + "| Missing Specification | `spec/missing.md` |\n"
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": index,
            }
        )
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
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/documentation-index.md": index,
            }
        )
        expect(results, "documentation-index", True, "Document inventory")

    @register("rule 6 passes when the documentation index is absent")
    def _rule6_absent():
        results = checks_for({"README.md": "# Example\n"})
        expect(results, "documentation-index", False)

    DECISION_INDEX_HEADER = (
        VALID_INDEX + "\n## 3. Decision register\n\n"
        "| ID | Decision | Status | Owner spec | Reference |\n"
        "|---|---|---|---|---|\n"
    )

    def dr_record(record_id: str, decision_id: str, status: str) -> str:
        return (
            f"# {record_id}\n\n"
            "```text\n"
            f"Record ID: {record_id}\n"
            f"Decision ID: {decision_id}\n"
            f"Status: {status}\n"
            "```\n\n"
            "Body.\n"
        )

    @register("rule 7 passes when spec headers and release set agree")
    def _rule7_pass():
        index = VALID_INDEX + "**Release set:** Language 0.0.1, Index 0.0.1\n"
        results = checks_for(
            {
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": index,
            }
        )
        expect(results, "release-set-version", False)

    @register("rule 7 rejects a release-set version mismatch")
    def _rule7_fail():
        index = VALID_INDEX + "**Release set:** Language 0.0.2, Index 0.0.1\n"
        results = checks_for(
            {
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": index,
            }
        )
        expect(results, "release-set-version", True, "release set version 0.0.2")
        spec_mismatch = VALID_SPEC.replace("**Version:** 0.0.1", "**Version:** 0.0.2")
        results = checks_for(
            {
                "spec/guide.md": spec_mismatch,
                "spec/documentation-index.md": VALID_INDEX,
            }
        )
        expect(results, "release-set-version", True, "does not match index version")

    @register("rule 7 ignores companion artifacts outside the release-set inventory")
    def _rule7_companion():
        companion = VALID_SPEC.replace("EXAMPLE-SPEC-001", "EXAMPLE-TIR-SCHEMA-001")
        companion = companion.replace("**Version:** 0.0.1", "**Version:** 0.0.9")
        index = (
            VALID_INDEX
            + "**Release set:** Language 0.0.1, Index 0.0.1\n\n"
            "### 1.1 Companion artifacts\n\n"
            "| Artifact | Location |\n"
            "|---|---|\n"
            "| TIR schema | `spec/tir/themis-tir-schema.md` |\n"
        )
        results = checks_for(
            {
                "spec/guide.md": VALID_SPEC,
                "spec/tir/themis-tir-schema.md": companion,
                "spec/documentation-index.md": index,
            }
        )
        expect(results, "release-set-version", False)
        expect(results, "spec-metadata", False)

    @register("rule 7 still fails a mismatched release-set document")
    def _rule7_release_set_member():
        index = (
            "# Documentation Index\n\n"
            "**Document ID:** EXAMPLE-INDEX-001  \n"
            "**Version:** 0.0.1  \n"
            "**Status:** Draft  \n\n"
            "## 1. Document inventory\n\n"
            "| Document | Repository path |\n"
            "|---|---|\n"
            "| Language Design Specification | "
            "`spec/language/themis-language-design-spec.md` |\n"
            "| Documentation Index | `spec/documentation-index.md` |\n"
        )
        mismatched = VALID_SPEC.replace("**Version:** 0.0.1", "**Version:** 0.0.2")
        results = checks_for(
            {
                "spec/language/themis-language-design-spec.md": mismatched,
                "spec/documentation-index.md": index,
            }
        )
        expect(results, "release-set-version", True, "does not match index version")
        expect(results, "spec-metadata", False)

    @register("rule 8 passes when the decision register and records agree")
    def _rule8_pass():
        results = checks_for(
            {
                "CHANGELOG.md": "## [0.0.1]\n",
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": DECISION_INDEX_HEADER
                + "| D-01 | Thing | DECIDED | OWNER | ref |\n"
                + "| D-02 | Other | OPEN | OWNER | ref |\n",
                "docs/decisions/DR-ARCH-D01.md": dr_record(
                    "DR-ARCH-D01", "D-01", "DECIDED"
                ),
            }
        )
        expect(results, "decision-register", False)

    @register("rule 8 rejects a filename and Record ID mismatch")
    def _rule8_filename():
        results = checks_for(
            {
                "CHANGELOG.md": "## [0.0.1]\n",
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": DECISION_INDEX_HEADER
                + "| D-01 | Thing | DECIDED | OWNER | ref |\n",
                "docs/decisions/DR-ARCH-D02.md": dr_record(
                    "DR-ARCH-D01", "D-01", "DECIDED"
                ),
            }
        )
        expect(results, "decision-register", True, "Record ID")

    @register("rule 8 rejects a Decision ID missing from the index")
    def _rule8_missing_id():
        results = checks_for(
            {
                "spec/documentation-index.md": DECISION_INDEX_HEADER
                + "| D-01 | Thing | DECIDED | OWNER | ref |\n",
                "docs/decisions/DR-ARCH-D99.md": dr_record(
                    "DR-ARCH-D99", "D-99", "DECIDED"
                ),
            }
        )
        expect(results, "decision-register", True, "Decision ID D-99")

    @register("rule 8 rejects a record and INDEX status mismatch")
    def _rule8_status():
        results = checks_for(
            {
                "spec/documentation-index.md": DECISION_INDEX_HEADER
                + "| D-01 | Thing | OPEN | OWNER | ref |\n",
                "docs/decisions/DR-ARCH-D01.md": dr_record(
                    "DR-ARCH-D01", "D-01", "DECIDED"
                ),
            }
        )
        expect(
            results, "decision-register", True, "does not match index row D-01 status"
        )

    @register("rule 8 rejects a DECIDED row count mismatch")
    def _rule8_count():
        results = checks_for(
            {
                "spec/documentation-index.md": DECISION_INDEX_HEADER
                + "| D-01 | Thing | DECIDED | OWNER | ref |\n"
                + "| D-02 | Other | DECIDED | OWNER | ref |\n",
                "docs/decisions/DR-ARCH-D01.md": dr_record(
                    "DR-ARCH-D01", "D-01", "DECIDED"
                ),
            }
        )
        expect(results, "decision-register", True, "record count (1)")
        expect(results, "decision-register", True, "D-02")

    @register("rule 8 rejects records when the index has no section 3 heading")
    def _rule8_no_section():
        results = checks_for(
            {
                "spec/documentation-index.md": VALID_INDEX,
                "docs/decisions/DR-ARCH-D01.md": dr_record(
                    "DR-ARCH-D01", "D-01", "DECIDED"
                ),
            }
        )
        expect(results, "decision-register", True, "Decision register")
        results = checks_for({"spec/documentation-index.md": VALID_INDEX})
        expect(results, "decision-register", False)

    @register("rule 9 passes when CHANGELOG has the index version heading")
    def _rule9_pass():
        results = checks_for(
            {
                "CHANGELOG.md": "## [0.0.1] - 2026-12-29\n",
                "spec/documentation-index.md": VALID_INDEX,
            }
        )
        expect(results, "changelog-entry", False)

    @register("rule 9 rejects a missing CHANGELOG heading")
    def _rule9_fail():
        results = checks_for(
            {
                "CHANGELOG.md": "## [0.0.2] - 2026-12-29\n",
                "spec/documentation-index.md": VALID_INDEX,
            }
        )
        expect(results, "changelog-entry", True, "CHANGELOG")

    @register("rule 10 passes with valid reference-style links")
    def _rule10_pass():
        results = checks_for(
            {
                "README.md": (
                    "# Example\n\n"
                    "See [the guide][g], [g][] and [site][home].\n"
                    "Inline `[missing][nope]` is ignored.\n\n"
                    "```\n[missing][nope]\n```\n\n"
                    '[g]: spec/guide.md "Title"\n'
                    "[home]: https://example.com\n"
                ),
                "spec/guide.md": VALID_SPEC,
            }
        )
        expect(results, "reference-links", False)

    @register("rule 10 rejects a broken reference-style definition target")
    def _rule10_definition():
        results = checks_for(
            {
                "README.md": "# Example\n\n[g]: docs/missing.md\n",
            }
        )
        expect(
            results,
            "reference-links",
            True,
            "broken reference-style definition target",
        )

    @register("rule 10 rejects an unresolved reference-style usage")
    def _rule10_usage():
        results = checks_for(
            {
                "README.md": "# Example\n\nSee [text][missing] and [gone][].\n",
            }
        )
        expect(results, "reference-links", True, "unresolved reference-style usage")

    @register("metadata rule does not apply to non-spec Markdown")
    def _metadata_scope():
        results = checks_for(
            {
                "docs/note.md": "# Note\n\nNo metadata here.\n",
                "spec/guide.md": VALID_SPEC,
            }
        )
        expect(results, "spec-metadata", False)
        results = checks_for(
            {
                "docs/note.md": "# Note\n\nNo metadata here.\n",
                "spec/guide.md": "# Guide\n\nNo metadata here.\n",
            }
        )
        expect(results, "spec-metadata", True, "missing **Document ID:**")

    @register("advisory mode warns and exits 0 while strict mode exits 1")
    def _advisory_vs_strict():
        root = make_fixture(
            {
                "CHANGELOG.md": "## [0.0.2] - 2026-12-29\n",
                "README.md": "# Example\n",
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": VALID_INDEX,
                "docs/repo-organization.md": LAYOUT_DOC,
            }
        )
        results = run_checks(root)
        failing = [result.name for result in results if not result.passed]
        if failing != ["changelog-entry"]:
            raise AssertionError(f"expected only changelog-entry to fail: {failing}")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            advisory_code = report(results, strict=False)
        if advisory_code != 0:
            raise AssertionError(f"advisory mode exited {advisory_code}")
        if "WARN changelog-entry" not in out.getvalue():
            raise AssertionError(f"missing WARN line: {out.getvalue()}")
        with contextlib.redirect_stdout(io.StringIO()):
            strict_code = report(results, strict=True)
        if strict_code != 1:
            raise AssertionError(f"strict mode exited {strict_code}")

    @register("rule 11 passes when public pages match the release-set version")
    def _rule11_pass():
        results = checks_for(
            {
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": VALID_INDEX,
                "docs/landing.md": "# Page\n\n**Release set:** 0.0.1\n",
                "docs/feature-roadmap.md": "# Page\n\n**Release set:** 0.0.1\n",
                "docs/technical-roadmap.md": "# Page\n\n**Release set:** 0.0.1\n",
            }
        )
        expect(results, "public-pages-release-set", False)

    @register("rule 11 rejects a public page with a mismatched release-set version")
    def _rule11_mismatch():
        results = checks_for(
            {
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": VALID_INDEX,
                "docs/landing.md": "# Page\n\n**Release set:** 0.0.1\n",
                "docs/feature-roadmap.md": "# Page\n\n**Release set:** 0.0.2\n",
                "docs/technical-roadmap.md": "# Page\n\n**Release set:** 0.0.1\n",
            }
        )
        expect(results, "public-pages-release-set", True, "does not match")

    @register("rule 11 rejects a public page missing the Release set line")
    def _rule11_missing():
        results = checks_for(
            {
                "spec/guide.md": VALID_SPEC,
                "spec/documentation-index.md": VALID_INDEX,
                "docs/landing.md": "# Page\n\n**Release set:** 0.0.1\n",
                "docs/feature-roadmap.md": "# Page\n\n**Release set:** 0.0.1\n",
                "docs/technical-roadmap.md": "# Page\n\nNo release set line here.\n",
            }
        )
        expect(results, "public-pages-release-set", True, "missing **Release set:**")

    @register("rule 12 rejects a layout path with no tracked file")
    def _rule12_missing_path():
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide.md": VALID_SPEC,
                "docs/repo-organization.md": layout_doc("spec/\nmissing-area/\n"),
            }
        )
        expect(results, "repository-layout", True, "missing-area/")
        expect(results, "repository-layout", True, "no tracked file")

    @register("rule 12 rejects a layout path that is not a directory")
    def _rule12_not_directory():
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide.md": VALID_SPEC,
                "docs/repo-organization.md": layout_doc("spec/\nREADME.md\n"),
            }
        )
        expect(results, "repository-layout", True, "is not a directory path")

    @register("rule 12 fails loud when the layout section is missing")
    def _rule12_no_section():
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide.md": VALID_SPEC,
                "docs/repo-organization.md": "# Repository Organization\n\nNo list.\n",
            }
        )
        expect(results, "repository-layout", True, "Tracked layout paths")

    @register("rule 12 fails loud when the layout list is empty")
    def _rule12_empty():
        results = checks_for(
            {
                "README.md": "# Example\n",
                "spec/guide.md": VALID_SPEC,
                "docs/repo-organization.md": layout_doc(""),
            }
        )
        expect(results, "repository-layout", True, "list is empty")

    @register("rule 12 fails loud when the repository organization document is missing")
    def _rule12_no_document():
        results = checks_for({"README.md": "# Example\n"})
        expect(results, "repository-layout", True, "docs/repo-organization.md")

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

    print(
        f"SUMMARY: {len(tests) - failed}/{len(tests)} self-tests passed, {failed} failed"
    )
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
    parser.add_argument(
        "--strict-consistency",
        action="store_true",
        help="Treat consistency rule failures as errors instead of warnings.",
    )
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if not os.path.isdir(".git") and not os.path.isfile(".git"):
        print("FAIL not in a git repository root; run from the repository root")
        return 1
    return report(run_checks(os.getcwd()), strict=args.strict_consistency)


if __name__ == "__main__":
    sys.exit(main())
