#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Post-V1 closure evidence audit runner.

Re-checks the seven post-V1 closure items tracked in
`docs/design/post-v1-closure.md`:

1. real TLS provider;
2. byte constructor (`byte_text`, TIR 0.0.9 under the additive 0.0.10
   schema) plus SHA-1/base64 in pure source plus codec encode;
3. host read-back bytes through the host-buffer convention;
4. bounded worker-pool / helping-joiner task runtime and deadlines;
5. capability class query;
6. `capability_derive` lowering;
7. process-isolated native executable bridge and the explicit absence of
   in-process `dlopen`/`unsafe` in `themis-runtime`.

Run from any directory:

    python3 tests/post-v1/run_post_v1_suite.py
    python3 tests/post-v1/run_post_v1_suite.py --with-suites
    python3 tests/post-v1/run_post_v1_suite.py --no-cargo
    python3 tests/post-v1/run_post_v1_suite.py --self-test

The default run checks source facts and the tracked conformance artifacts and
runs the targeted cargo tests for each item. `--with-suites` additionally
re-runs the full standard-library suite (JSON mode, no tracked file written)
and the runtime-evolution suite (the two tracked RESULTS files are restored to
their pre-run bytes after the run) and requires both to pass and to agree with
the tracked records. `--no-cargo` limits the run to static source and artifact
checks and records the cargo checks as skipped. `--json` prints RESULTS.json
to stdout and writes no file.

The runner uses the Python standard library only, is offline, and emits
deterministic RESULTS.json and RESULTS.md next to this script (no timestamps,
absolute paths or process ids; sorted keys; ASCII only). A check is never
recorded as passed unless the evidence was observed in this run or the
tracked conformance artifact matched the checked facts.

This runner never edits production code, specification artifacts, stdlib
modules or another suite's tracked results.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
COMPILER = ROOT / "compiler"

STDLIB_RESULTS_JSON = ROOT / "tests" / "stdlib" / "RESULTS.json"
STDLIB_RESULTS_MD = ROOT / "tests" / "stdlib" / "RESULTS.md"
REVO_RESULTS_JSON = ROOT / "tests" / "runtime-evolution" / "RESULTS.json"
REVO_RESULTS_MD = ROOT / "tests" / "runtime-evolution" / "RESULTS.md"

EXPECTED_ABI_VERSION = "0.6.0"
EXPECTED_ABI_SYMBOLS = 69
EXPECTED_BINDINGS = 149
EXPECTED_STDLIB_SPEC_VERSION = "0.0.9"
EXPECTED_STDLIB_FIXTURES = 367
EXPECTED_REVO_CASES = 58

ABI_TARGET_SYMBOLS = [
    "_themis_rt_tls_handshake",
    "_themis_rt_tls_accept",
    "_themis_rt_tls_loopback",
    "_themis_rt_net_recv_bytes",
    "_themis_rt_net_udp_recv_bytes",
    "_themis_rt_fs_read_bytes",
    "_themis_rt_fs_dir_name_bytes",
    "_themis_rt_net_resolve_addr",
    "_themis_rt_buf_len",
    "_themis_rt_buf_copy",
    "_themis_rt_buf_release",
    "_themis_rt_task_spawn",
    "_themis_rt_task_join",
    "_themis_rt_task_cancel",
    "_themis_rt_task_checkpoint",
    "_themis_rt_task_set_deadline",
    "_themis_rt_capability_class",
    "_themis_rt_capability_derive",
    "_themis_rt_capability_revoke",
    # ABI 0.6.0 additive symbols: checked runtime allocation, the direct-into
    # read family and the bootstrap output sink.
    "_themis_rt_alloc_checked",
    "_themis_rt_fs_read",
    "_themis_rt_net_recv_into",
    "_themis_rt_net_udp_recv_into",
    "_themis_rt_net_resolve_addr_into",
    "_themis_rt_fs_dir_name_into",
    "_themis_rt_output_open_path",
    "_themis_rt_output_append",
    "_themis_rt_output_close",
]

TEST_RESULT_RE = re.compile(
    r"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; "
    r"(\d+) measured; (\d+) filtered out"
)
TEST_LINE_RE = re.compile(r"^test (\S+) \.\.\. (ok|FAILED|ignored)$", re.MULTILINE)


# ---------------------------------------------------------------------------
# Text and process helpers
# ---------------------------------------------------------------------------


def rel(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def read_text(rel_path: str) -> str:
    return (ROOT / rel_path).read_text(encoding="utf-8")


def read_bytes(rel_path: str) -> bytes:
    return (ROOT / rel_path).read_bytes()


def norm_paths(text: str) -> str:
    return text.replace(str(ROOT), "<repo>")


def normalize_error(text: str, limit: int = 900) -> str:
    text = norm_paths(text)
    lines = [line.rstrip() for line in text.splitlines() if line.strip()]
    return "\n".join(lines)[-limit:]


def strip_rust_comments(source: str) -> str:
    """Remove Rust line/block comments while preserving string literals."""
    out: list[str] = []
    i = 0
    n = len(source)
    while i < n:
        ch = source[i]
        nxt = source[i + 1] if i + 1 < n else ""
        if ch == "/" and nxt == "/":
            i += 2
            while i < n and source[i] != "\n":
                i += 1
            continue
        if ch == "/" and nxt == "*":
            depth = 1
            i += 2
            while i < n and depth:
                if source.startswith("/*", i):
                    depth += 1
                    i += 2
                elif source.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
            continue
        if ch == '"':
            out.append(ch)
            i += 1
            while i < n:
                c = source[i]
                out.append(c)
                i += 1
                if c == "\\":
                    if i < n:
                        out.append(source[i])
                        i += 1
                elif c == '"':
                    break
            continue
        if ch == "'":
            if i + 2 < n and source[i + 2] == "'" and nxt != "\n":
                out.append(source[i : i + 3])
                i += 3
                continue
            if nxt == "\\":
                j = i + 2
                if j < n:
                    j += 1
                if j < n and source[j] == "'":
                    out.append(source[i : j + 1])
                    i = j + 1
                    continue
            out.append(ch)
            i += 1
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def cargo_env() -> dict:
    env = dict(os.environ)
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    if cargo_bin not in env.get("PATH", "").split(os.pathsep):
        env["PATH"] = cargo_bin + os.pathsep + env.get("PATH", "")
    return env


def run_cargo(pkg: str, args: list[str], timeout: int = 1800) -> dict:
    cmd = ["cargo", "test", "-p", pkg] + list(args)
    command = "cargo test -p %s %s" % (pkg, " ".join(args))
    result = {
        "command": command,
        "ok": False,
        "exit_code": None,
        "passed": 0,
        "failed": 0,
        "ignored": 0,
        "tests": [],
        "result_lines": [],
        "skipping": False,
    }
    try:
        proc = subprocess.run(
            cmd,
            cwd=str(COMPILER),
            env=cargo_env(),
            capture_output=True,
            text=True,
            timeout=timeout,
        )
    except FileNotFoundError:
        result["error"] = "cargo executable not found"
        return result
    except subprocess.TimeoutExpired:
        result["error"] = "timed out after %d seconds" % timeout
        return result
    out = (proc.stdout or "") + "\n" + (proc.stderr or "")
    passed = 0
    failed = 0
    ignored = 0
    result_lines = []
    for match in TEST_RESULT_RE.finditer(out):
        result_lines.append(match.group(0))
        passed += int(match.group(2))
        failed += int(match.group(3))
        ignored += int(match.group(4))
    names = sorted({m.group(1) for m in TEST_LINE_RE.finditer(out)})
    result.update(
        {
            "ok": proc.returncode == 0 and failed == 0,
            "exit_code": proc.returncode,
            "passed": passed,
            "failed": failed,
            "ignored": ignored,
            "tests": names,
            "result_lines": result_lines,
            "skipping": bool(re.search(r"\bskipping\b", out, re.IGNORECASE)),
        }
    )
    if proc.returncode != 0 or not result_lines:
        result["error"] = normalize_error(out)
    return result


# ---------------------------------------------------------------------------
# Check helpers
# ---------------------------------------------------------------------------


def make_check(
    name: str,
    kind: str,
    ok: bool,
    detail: str,
    command: str | None = None,
    evidence: list[str] | None = None,
    skipped: bool = False,
) -> dict:
    check = {"name": name, "kind": kind, "ok": bool(ok), "detail": detail}
    if command is not None:
        check["command"] = command
    if evidence:
        check["evidence"] = sorted(dict.fromkeys(evidence))
    if skipped:
        check["skipped"] = True
    return check


def skipped_check(name: str) -> dict:
    return make_check(name, "test", False, "skipped: --no-cargo", skipped=True)


def source_check(name: str, rel_path: str, tokens: list[str]) -> dict:
    path = ROOT / rel_path
    if not path.is_file():
        return make_check(name, "source", False, "missing file %s" % rel_path, evidence=[rel_path])
    text = path.read_text(encoding="utf-8")
    missing = [token for token in tokens if token not in text]
    ok = not missing
    detail = "%d/%d required tokens in %s" % (
        len(tokens) - len(missing),
        len(tokens),
        rel_path,
    )
    if missing:
        detail += "; missing: " + ", ".join(repr(token) for token in missing[:8])
    return make_check(name, "source", ok, detail, evidence=[rel_path])


def files_check(name: str, expectations: list[tuple[str, str]]) -> dict:
    missing = []
    for rel_path, token in expectations:
        path = ROOT / rel_path
        if not path.is_file():
            missing.append("%s (missing)" % rel_path)
            continue
        if token and token not in path.read_text(encoding="utf-8", errors="replace"):
            missing.append("%s (missing %r)" % (rel_path, token))
    ok = not missing
    detail = "%d/%d files contain the expected evidence" % (
        len(expectations) - len(missing),
        len(expectations),
    )
    if missing:
        detail += "; " + "; ".join(missing[:8])
    return make_check(
        name,
        "source",
        ok,
        detail,
        evidence=[rel_path for rel_path, _ in expectations],
    )


def json_facts(name: str, rel_path: str, facts: dict, exactly: dict | None = None) -> dict:
    path = ROOT / rel_path
    if not path.is_file():
        return make_check(name, "artifact", False, "missing file %s" % rel_path, evidence=[rel_path])
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        return make_check(name, "artifact", False, "unreadable JSON: %s" % error, evidence=[rel_path])
    bad = []
    for key, expected in facts.items():
        actual = data.get(key)
        if actual != expected:
            bad.append("%s=%r (expected %r)" % (key, actual, expected))
    for key, expected in (exactly or {}).items():
        actual = data.get(key)
        if actual != expected:
            bad.append("%s=%r (expected %r)" % (key, actual, expected))
    ok = not bad
    detail = "facts checked in %s" % rel_path
    if bad:
        detail += "; " + "; ".join(bad[:8])
    return make_check(name, "artifact", ok, detail, evidence=[rel_path])


class Audit:
    def __init__(self, cargo_enabled: bool, suites_enabled: bool) -> None:
        self.cargo_enabled = cargo_enabled
        self.suites_enabled = suites_enabled
        self.cargo_runs: dict[tuple[str, tuple[str, ...]], dict] = {}
        self.stdlib_tracked = self._load_json(STDLIB_RESULTS_JSON)
        self.revo_tracked = self._load_json(REVO_RESULTS_JSON)
        self.bindings_doc = self._load_json(ROOT / "std" / "host-bindings.json")
        self.fresh_stdlib: dict | None = None
        self.fresh_revo: dict | None = None
        self.suite_runs: list[dict] = []

    @staticmethod
    def _load_json(path: Path) -> dict:
        return json.loads(path.read_text(encoding="utf-8"))

    def cargo(self, pkg: str, args: list[str]) -> dict:
        key = (pkg, tuple(args))
        if key not in self.cargo_runs:
            self.cargo_runs[key] = run_cargo(pkg, args)
        return self.cargo_runs[key]

    def cargo_check(
        self,
        name: str,
        pkg: str,
        args: list[str],
        required_tests: list[str],
        min_passed: int | None = None,
        forbid_skipping: bool = False,
    ) -> dict:
        if not self.cargo_enabled:
            return skipped_check(name)
        run = self.cargo(pkg, args)
        missing = [test for test in required_tests if test not in run["tests"]]
        ok = run["ok"] and run["failed"] == 0 and not missing
        if min_passed is not None:
            ok = ok and run["passed"] >= min_passed
        if forbid_skipping:
            ok = ok and not run["skipping"]
        detail = "%d passed, %d failed, %d ignored" % (
            run["passed"],
            run["failed"],
            run["ignored"],
        )
        if required_tests:
            detail += "; required tests %d/%d present" % (
                len(required_tests) - len(missing),
                len(required_tests),
            )
        if missing:
            detail += "; missing: " + ", ".join(missing)
        if forbid_skipping and run["skipping"]:
            detail += "; skip message detected in test output"
        if not run["ok"]:
            detail += "; cargo exit %s" % run["exit_code"]
            if run.get("error"):
                last = run["error"].splitlines()[-1] if run["error"].splitlines() else run["error"]
                detail += "; " + last[:200]
        return make_check(name, "test", ok, detail, command=run["command"])

    def binding_check(
        self, name: str, expected: dict[str, set[tuple[str, str]]]
    ) -> dict:
        actual: dict[str, set[tuple[str, str]]] = {}
        for binding in self.bindings_doc.get("bindings", []):
            symbol = binding.get("host_symbol")
            pair = (binding.get("module_id"), binding.get("function"))
            actual.setdefault(symbol, set()).add(pair)
        missing = []
        for symbol, pairs in expected.items():
            for pair in sorted(pairs):
                if pair not in actual.get(symbol, set()):
                    missing.append("%s -> %s.%s" % (symbol, pair[0], pair[1]))
        ok = not missing
        detail = "host bindings verified for %d symbols" % len(expected)
        if missing:
            detail += "; missing: " + ", ".join(missing[:8])
        return make_check(
            name,
            "artifact",
            ok,
            detail,
            evidence=["std/host-bindings.json"],
        )

    def stdlib_fixtures(self, name: str, fixtures: list[str]) -> dict:
        bad = []
        tracked = {
            row.get("fixture_id"): row for row in self.stdlib_tracked.get("fixture_results", [])
        }
        for fixture in fixtures:
            row = tracked.get(fixture)
            if row is None:
                bad.append("%s (missing from tracked RESULTS)" % fixture)
            elif row.get("outcome") != "pass":
                bad.append("%s (tracked outcome %r)" % (fixture, row.get("outcome")))
        source_label = "tracked tests/stdlib/RESULTS.json"
        evidence = ["tests/stdlib/RESULTS.json"]
        if self.fresh_stdlib is not None:
            fresh = {
                row.get("fixture_id"): row
                for row in self.fresh_stdlib.get("fixture_results", [])
            }
            for fixture in fixtures:
                row = fresh.get(fixture)
                if row is None:
                    bad.append("%s (missing from fresh run)" % fixture)
                elif row.get("outcome") != "pass":
                    bad.append("%s (fresh outcome %r)" % (fixture, row.get("outcome")))
            source_label = "tracked RESULTS and the fresh --json run"
        ok = not bad
        detail = "%d/%d fixtures pass in %s" % (
            len(fixtures) - len([item for item in bad if not item.startswith("fresh")]),
            len(fixtures),
            source_label,
        )
        if bad:
            detail += "; " + "; ".join(bad[:8])
        return make_check(name, "artifact", ok, detail, evidence=evidence)


def suite_record(command: str, exit_code: int | None, ok: bool, detail: str) -> dict:
    return {"command": command, "exit_code": exit_code, "ok": bool(ok), "detail": detail}


def snapshot(paths: list[Path]) -> dict[str, bytes]:
    return {rel(path): path.read_bytes() for path in paths if path.is_file()}


def restore_snapshot(snap: dict[str, bytes]) -> None:
    for rel_path, data in snap.items():
        (ROOT / rel_path).write_bytes(data)


def run_stdlib_fresh(audit: Audit) -> dict:
    command = "python3 tests/stdlib/run_stdlib_suite.py --json"
    before = snapshot([STDLIB_RESULTS_JSON, STDLIB_RESULTS_MD])
    try:
        proc = subprocess.run(
            [sys.executable, "tests/stdlib/run_stdlib_suite.py", "--json"],
            cwd=str(ROOT),
            env=cargo_env(),
            capture_output=True,
            text=True,
            timeout=3600,
        )
        exit_code = proc.returncode
        stdout = proc.stdout or ""
        stderr = proc.stderr or ""
    except subprocess.TimeoutExpired:
        exit_code = None
        stdout = ""
        stderr = "timed out after 3600 seconds"
    after = snapshot([STDLIB_RESULTS_JSON, STDLIB_RESULTS_MD])
    unchanged = before == after
    data = None
    try:
        data = json.loads(stdout)
    except ValueError:
        data = None
    ok = exit_code == 0 and data is not None and unchanged
    detail = "exit %s; tracked RESULTS unchanged: %s" % (
        exit_code,
        "yes" if unchanged else "no",
    )
    if data is None:
        detail += "; stdout is not JSON; stderr tail: " + normalize_error(stderr, 300)
    else:
        detail += "; status=%s fixtures=%s/%s failed=%s not_implemented=%s" % (
            data.get("status"),
            data.get("fixtures_passed"),
            data.get("fixtures_total"),
            data.get("fixtures_failed"),
            data.get("fixtures_not_implemented"),
        )
    audit.fresh_stdlib = data
    record = suite_record(command, exit_code, ok, detail)
    audit.suite_runs.append(record)
    return record


def run_revo_fresh(audit: Audit) -> dict:
    command = "python3 tests/runtime-evolution/run_runtime_evolution_suite.py"
    before = snapshot([REVO_RESULTS_JSON, REVO_RESULTS_MD])
    try:
        proc = subprocess.run(
            [sys.executable, "tests/runtime-evolution/run_runtime_evolution_suite.py"],
            cwd=str(ROOT),
            env=cargo_env(),
            capture_output=True,
            text=True,
            timeout=3600,
        )
        exit_code = proc.returncode
        stderr = proc.stderr or ""
    except subprocess.TimeoutExpired:
        exit_code = None
        stderr = "timed out after 3600 seconds"
    after = snapshot([REVO_RESULTS_JSON, REVO_RESULTS_MD])
    unchanged = before == after
    data = None
    fresh_bytes = after.get(rel(REVO_RESULTS_JSON))
    if fresh_bytes is not None:
        try:
            data = json.loads(fresh_bytes.decode("utf-8"))
        except (ValueError, UnicodeDecodeError):
            data = None
    # The suite rewrites its two tracked result files. Restore the pre-run
    # bytes so this audit never leaves another suite's tracked record changed.
    restore_snapshot(before)
    summary = (data or {}).get("summary", {})
    ok = exit_code == 0 and unchanged and data is not None
    detail = "exit %s; tracked RESULTS unchanged: %s; total=%s passed=%s failed=%s" % (
        exit_code,
        "yes" if unchanged else "no",
        summary.get("total"),
        summary.get("passed"),
        summary.get("failed"),
    )
    if exit_code != 0 and stderr:
        detail += "; stderr tail: " + normalize_error(stderr, 300)
    audit.fresh_revo = data
    record = suite_record(command, exit_code, ok, detail)
    audit.suite_runs.append(record)
    return record


# ---------------------------------------------------------------------------
# Baseline checks
# ---------------------------------------------------------------------------


def baseline_checks(audit: Audit) -> list[dict]:
    checks: list[dict] = []
    abi_text = read_text("spec/abi/themis-abi-arm64.md")
    rows = re.findall(r"^\|\s*`(_themis_rt_[a-z_]+)`\s*\|", abi_text, re.MULTILINE)
    unique_rows = sorted(set(rows))
    missing = [symbol for symbol in ABI_TARGET_SYMBOLS if symbol not in unique_rows]
    ok = (
        len(unique_rows) == EXPECTED_ABI_SYMBOLS
        and not missing
        and ("**Version:** %s" % EXPECTED_ABI_VERSION) in abi_text
    )
    detail = "%d unique 3.4 symbol rows (expected %d); version %s: %s; target symbols %d/%d" % (
        len(unique_rows),
        EXPECTED_ABI_SYMBOLS,
        EXPECTED_ABI_VERSION,
        "yes" if ("**Version:** %s" % EXPECTED_ABI_VERSION) in abi_text else "no",
        len(ABI_TARGET_SYMBOLS) - len(missing),
        len(ABI_TARGET_SYMBOLS),
    )
    if missing:
        detail += "; missing: " + ", ".join(missing)
    checks.append(
        make_check(
            "ABI %s closed host runtime symbol set" % EXPECTED_ABI_VERSION,
            "artifact",
            ok,
            detail,
            evidence=["spec/abi/themis-abi-arm64.md"],
        )
    )

    bindings_doc = audit.bindings_doc
    bindings = bindings_doc.get("bindings", [])
    bad_bindings = []
    for binding in bindings:
        if set(binding) != {"module_id", "function", "host_symbol", "signature"}:
            bad_bindings.append("closed key set")
        known_symbols = {row.lstrip("_") for row in unique_rows}
        if binding.get("host_symbol") not in known_symbols:
            bad_bindings.append("unknown host symbol %r" % binding.get("host_symbol"))
    ok = (
        bindings_doc.get("schema") == "themis.host_bindings"
        and bindings_doc.get("schema_version") == "0.0.2"
        and bindings_doc.get("abi_artifact_version") == EXPECTED_ABI_VERSION
        and len(bindings) == EXPECTED_BINDINGS
        and not bad_bindings
    )
    detail = "abi_artifact_version=%s; %d bindings (expected %d)" % (
        bindings_doc.get("abi_artifact_version"),
        len(bindings),
        EXPECTED_BINDINGS,
    )
    if bad_bindings:
        detail += "; issues: " + ", ".join(sorted(set(bad_bindings))[:8])
    checks.append(
        make_check(
            "host bindings table at ABI %s" % EXPECTED_ABI_VERSION,
            "artifact",
            ok,
            detail,
            evidence=["std/host-bindings.json"],
        )
    )

    stdlib = audit.stdlib_tracked
    ok = (
        stdlib.get("status") == "complete"
        and stdlib.get("spec_version") == EXPECTED_STDLIB_SPEC_VERSION
        and stdlib.get("harness_built") is True
        and stdlib.get("fixtures_total", 0) >= EXPECTED_STDLIB_FIXTURES
        and stdlib.get("fixtures_total") == stdlib.get("fixtures_passed")
        and stdlib.get("fixtures_failed") == 0
        and stdlib.get("fixtures_not_implemented") == 0
        and stdlib.get("abi_profile_symbol_count") == EXPECTED_ABI_SYMBOLS
        and len(stdlib.get("abi_symbols", [])) == EXPECTED_ABI_SYMBOLS
    )
    detail = "status=%s spec=%s fixtures=%s/%s failed=%s not_implemented=%s abi_symbols=%s" % (
        stdlib.get("status"),
        stdlib.get("spec_version"),
        stdlib.get("fixtures_passed"),
        stdlib.get("fixtures_total"),
        stdlib.get("fixtures_failed"),
        stdlib.get("fixtures_not_implemented"),
        stdlib.get("abi_profile_symbol_count"),
    )
    checks.append(
        make_check(
            "tracked stdlib conformance results",
            "artifact",
            ok,
            detail,
            evidence=["tests/stdlib/RESULTS.json"],
        )
    )

    revo = audit.revo_tracked
    summary = revo.get("summary", {})
    ok = (
        revo.get("suite") == "runtime-evolution"
        and summary.get("total") == EXPECTED_REVO_CASES
        and summary.get("passed") == EXPECTED_REVO_CASES
        and summary.get("failed") == 0
    )
    detail = "total=%s passed=%s failed=%s" % (
        summary.get("total"),
        summary.get("passed"),
        summary.get("failed"),
    )
    checks.append(
        make_check(
            "tracked runtime-evolution conformance results",
            "artifact",
            ok,
            detail,
            evidence=["tests/runtime-evolution/RESULTS.json"],
        )
    )

    if audit.suites_enabled:
        stdlib_run = audit.suite_runs[0] if audit.suite_runs else None
        revo_run = audit.suite_runs[1] if len(audit.suite_runs) > 1 else None
        if stdlib_run is not None and audit.fresh_stdlib is not None:
            fresh = audit.fresh_stdlib
            ok = (
                stdlib_run["ok"]
                and fresh.get("status") == "complete"
                and fresh.get("spec_version") == EXPECTED_STDLIB_SPEC_VERSION
                and fresh.get("fixtures_total", 0) >= EXPECTED_STDLIB_FIXTURES
                and fresh.get("fixtures_total") == fresh.get("fixtures_passed")
                and fresh.get("fixtures_failed") == 0
                and fresh.get("fixtures_not_implemented") == 0
                and fresh.get("abi_profile_symbol_count") == EXPECTED_ABI_SYMBOLS
                and len(fresh.get("abi_symbols", [])) == EXPECTED_ABI_SYMBOLS
            )
            detail = "%s; fresh status=%s fixtures=%s/%s failed=%s" % (
                stdlib_run["detail"],
                fresh.get("status"),
                fresh.get("fixtures_passed"),
                fresh.get("fixtures_total"),
                fresh.get("fixtures_failed"),
            )
            checks.append(
                make_check(
                    "stdlib suite re-run (JSON mode)",
                    "suite",
                    ok,
                    detail,
                    command=stdlib_run["command"],
                )
            )
        if revo_run is not None and audit.fresh_revo is not None:
            fresh_summary = audit.fresh_revo.get("summary", {})
            ok = (
                revo_run["ok"]
                and fresh_summary.get("total") == EXPECTED_REVO_CASES
                and fresh_summary.get("passed") == EXPECTED_REVO_CASES
                and fresh_summary.get("failed") == 0
            )
            detail = "%s; fresh total=%s passed=%s failed=%s" % (
                revo_run["detail"],
                fresh_summary.get("total"),
                fresh_summary.get("passed"),
                fresh_summary.get("failed"),
            )
            checks.append(
                make_check(
                    "runtime-evolution suite re-run",
                    "suite",
                    ok,
                    detail,
                    command=revo_run["command"],
                )
            )
    return checks


# ---------------------------------------------------------------------------
# Item checks
# ---------------------------------------------------------------------------


def item_tls(audit: Audit) -> dict:
    checks: list[dict] = []
    checks.append(
        source_check(
            "SecureTransport/SecTrust TLS provider implementation",
            "compiler/crates/host-runtime/src/tls.rs",
            [
                "SecTrustEvaluateWithError",
                "SecTrustSetAnchorCertificatesOnly",
                "SecTrustSetNetworkFetchAllowed",
                "SecPolicyCreateSSL",
                "SecIdentityCreate",
                "SSLCreateContext",
                "SSLHandshake",
                "SSLSetProtocolVersionMin",
                "SSLSetProtocolVersionMax",
                "TLS 1.2",
            ],
        )
    )
    checks.append(
        source_check(
            "verification by default against explicit anchors only",
            "compiler/crates/host-runtime/src/tls.rs",
            [
                "SecTrustSetAnchorCertificatesOnly(trust, 1)",
                "SecTrustSetNetworkFetchAllowed(trust, 0)",
                "SecPolicyCreateSSL(1, host)",
                "return Err(-7)",
                "return Err(-9)",
            ],
        )
    )
    checks.append(
        source_check(
            "host TLS entry points call the provider",
            "compiler/crates/host-runtime/src/macos.rs",
            [
                "pub fn tls_handshake",
                "TlsSession::client",
                "pub fn tls_accept",
                "TlsSession::server",
                "pub fn tls_loopback",
                "loopback_pair",
                "verify_mode == 1 && !valid_anchors(anchors)",
                "if !valid_anchors(cert)",
            ],
        )
    )
    checks.append(
        source_check(
            "C ABI wrappers for the three TLS symbols",
            "compiler/crates/host-runtime/src/lib.rs",
            [
                'pub extern "C" fn themis_rt_tls_handshake',
                'pub extern "C" fn themis_rt_tls_accept',
                'pub extern "C" fn themis_rt_tls_loopback',
                "macos::tls_handshake",
                "macos::tls_accept",
                "macos::tls_loopback",
            ],
        )
    )
    checks.append(
        source_check(
            "stdlib TLS module binds the host symbols",
            "std/net/tls.themis",
            [
                "rt_tls_handshake_raw",
                "rt_tls_accept_raw",
                "rt_tls_loopback_raw",
                "export version 1 fn tls_handshake",
                "export version 1 fn tls_accept",
                "export version 1 fn tls_loopback",
                "tls_loopback",
            ],
        )
    )
    checks.append(
        audit.binding_check(
            "host bindings map the TLS symbols",
            {
                "themis_rt_tls_handshake": {("std.net.tls", "rt_tls_handshake_raw")},
                "themis_rt_tls_accept": {("std.net.tls", "rt_tls_accept_raw")},
                "themis_rt_tls_loopback": {("std.net.tls", "rt_tls_loopback_raw")},
            },
        )
    )
    checks.append(
        source_check(
            "ABI 0.5.0 real TLS provider contract and recorded limits",
            "spec/abi/themis-abi-arm64.md",
            [
                "real TLS 1.2 handshake through macOS Security.framework SecureTransport",
                "TLS 1.2 is fixed for both sides",
                "verification uses the supplied anchors only",
                "it never fabricates a handshake",
            ],
        )
    )
    checks.append(
        files_check(
            "local certificate fixtures for the loopback provider",
            [
                ("compiler/crates/host-runtime/tests/certs/server.crt", "-----BEGIN CERTIFICATE-----"),
                ("compiler/crates/host-runtime/tests/certs/server.key", "PRIVATE KEY-----"),
                ("compiler/crates/host-runtime/tests/certs/ca.crt", "-----BEGIN CERTIFICATE-----"),
                ("compiler/crates/host-runtime/tests/certs/untrusted.crt", "-----BEGIN CERTIFICATE-----"),
                ("compiler/crates/host-runtime/tests/certs/untrusted.key", "PRIVATE KEY-----"),
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: host-runtime network_closure TLS tests",
            "themis-host-runtime",
            ["--test", "network_closure", "--", "--test-threads=1"],
            [
                "tls_loopback_handshake_verifies_and_transfers_bytes",
                "tls_untrusted_chain_returns_minus_seven",
                "tls_verify_disabled_by_explicit_opt_in_succeeds",
                "tls_hostname_mismatch_returns_minus_seven",
                "tls_malformed_anchors_returns_minus_nine",
                "tls_handshake_timeout_and_cancel",
                "tls_accept_rejects_malformed_identity",
                "tls_loopback_pair_handshakes_and_observes_bytes_both_ways",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: host-runtime network TLS policy and timeout test",
            "themis-host-runtime",
            ["--test", "network", "--", "--test-threads=1"],
            ["tls_policy_anchors_and_handshake_refusal"],
        )
    )
    checks.append(
        audit.stdlib_fixtures(
            "stdlib fixtures: real TLS handshake, untrusted chain, opt-in disable",
            [
                "std.net.tls/positive/verify_by_default_handshake",
                "std.net.tls/positive/opt_in_disable",
                "std.net.tls/negative/untrusted_chain",
                "std.net.tls/negative/hostname_mismatch",
            ],
        )
    )
    return {
        "id": "PV-1",
        "title": "Real TLS provider",
        "claim": "tls_handshake/tls_accept/tls_loopback perform a real TLS 1.2 handshake through macOS Security.framework SecureTransport and SecTrust with verification by default against explicit anchors only.",
        "status": item_status(checks),
        "checks": checks,
        "residual_limits": [
            "TLS 1.2 is fixed for both sides; no TLS 1.3, ALPN or session-resumption parameter is exposed.",
            "Verification uses the supplied anchors only; a chain that needs a system root is rejected with STD-E-NET-07.",
            "The provider is compiled for macOS Apple Silicon arm64 only; other targets return -8.",
            "The server identity accepts RSA (PKCS#1/PKCS#8) and P-256 EC (SEC1/PKCS#8) PEM keys.",
        ],
    }


def item_byte_codec(audit: Audit) -> dict:
    checks: list[dict] = []
    checks.append(
        source_check(
            "TIR 0.0.10 additive byte constructor byte_text in the schema",
            "spec/tir/themis-tir-schema.md",
            [
                "**Version:** 0.0.10",
                "Scope of v0.0.10. This version is the additive MINOR extension of v0.0.9",
                "| `byte_text` |",
                "allocating one-byte constructor `byte_text`",
                "validators accept the additive window",
                "`\"0.0.9\"` and `\"0.0.10\"`",
                "54 instruction kinds",
            ],
        )
    )
    checks.append(
        source_check(
            "type checker predeclares byte_text returning option<text>",
            "compiler/crates/typeck/src/builtins.rs",
            [
                '"byte_text" => Some(PredeclaredSig {',
                'name: "byte_text"',
                "ret: option(text())",
                'name: "bytes_from_text"',
                'name: "text_from_bytes"',
            ],
        )
    )
    checks.append(
        source_check(
            "tir-lower lowers byte_text and the Bytes conversions",
            "compiler/crates/tir-lower/src/lower.rs",
            [
                '"byte_text" =>',
                '"bytes_from_text" =>',
                '"text_from_bytes" =>',
                '"bytes_concat" =>',
            ],
        )
    )
    checks.append(
        source_check(
            "TIR validator accepts byte_text",
            "compiler/crates/tir/src/validate.rs",
            ['"byte_text"', "byte_text yields option<text>"],
        )
    )
    checks.append(
        source_check(
            "LLVM backend lowers byte_text and the Bytes primitives",
            "compiler/crates/llvm/src/emit.rs",
            [
                "fn lower_byte_text",
                '"byte_text" => self.lower_byte_text',
                "bytes_from_text",
                "text_from_bytes",
                "bytes_eq",
                "bytes_concat",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: typeck byte_text region tests",
            "themis-typeck",
            ["byte_text"],
            [
                "tests_wp27::byte_text_accepts_in_region_and_returns_option_text",
                "tests_wp27::byte_text_outside_region_is_rejected",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: TIR byte_text validation test",
            "themis-tir",
            ["byte_text"],
            ["byte_text_validates_and_rejects_bad_shapes"],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: TIR WP-27 instruction test",
            "themis-tir",
            ["positive_wp27_instructions_validate_and_roundtrip"],
            ["positive_wp27_instructions_validate_and_roundtrip"],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: LLVM byte_text runtime primitive test",
            "themis-llvm",
            ["prim_tir_byte_text_some_and_none"],
            ["prim_tests::prim_tir_byte_text_some_and_none"],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: LLVM Bytes primitive tests",
            "themis-llvm",
            ["prim_tir_bytes"],
            [
                "prim_tests::prim_tir_bytes_conversion_and_equality",
                "prim_tests::prim_tir_bytes_concat_and_get",
            ],
        )
    )
    checks.append(
        files_check(
            "type fixture uses byte_text and the Bytes conversions",
            [
                ("tests/type/positive/bytes_conversion_primitives/main.themis", "byte_text(65, heap)"),
                ("tests/type/positive/bytes_conversion_primitives/main.themis", "bytes_from_text"),
                ("tests/type/positive/bytes_conversion_primitives/main.themis", "text_from_bytes"),
                ("tests/type/RESULTS.md", "bytes_conversion_primitives"),
            ],
        )
    )
    checks.append(
        source_check(
            "SHA-1 and base64 implemented in pure Themis source",
            "std/proto/websocket.themis",
            [
                "fn sha1_round",
                "fn sha1_digest",
                "fn b64_char",
                "fn b64_digest_from",
                "export version 1 fn ws_sha1_hex",
                "export version 1 fn ws_accept_key",
                "258EAFA5-E914-47DA-95CA-C5AB0DC85B11",
                "byte_text",
            ],
        )
    )
    checks.append(
        files_check(
            "WebSocket SHA-1/base64 fixture holds the RFC 6455 and RFC 3174 vectors",
            [
                (
                    "tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/expected.json",
                    "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=",
                ),
                (
                    "tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis",
                    "a9993e364706816aba3e25717850c26c9cd0d89d",
                ),
                (
                    "tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis",
                    "da39a3ee5e6b4b0d3255bfef95601890afd80709",
                ),
                (
                    "tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis",
                    "84983e441c3bd26ebaae4aa1f95129e5e54670f1",
                ),
                (
                    "tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis",
                    "ws_accept_key",
                ),
                (
                    "tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis",
                    "ws_sha1_hex",
                ),
                (
                    "tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis",
                    "ws_frame_encode",
                ),
                (
                    "tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis",
                    "ws_read_frame",
                ),
            ],
        )
    )
    checks.append(
        source_check(
            "codec encode side over byte_text/bytes_from_text/bytes_concat",
            "std/proto/codec.themis",
            [
                "fn encode_byte",
                "byte_text(b, heap)",
                "bytes_from_text(t, heap)",
                "bytes_concat",
                "export version 1 fn codec_encode_select",
                "export version 1 fn codec_encode_u64_le",
                "export version 1 fn codec_encode_varint",
                "STD-E-PRO-08",
            ],
        )
    )
    checks.append(
        files_check(
            "codec encode fixture exercises the encode functions and bounds",
            [
                (
                    "tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/expected.json",
                    "Codec encode side over the Bytes primitives",
                ),
                (
                    "tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/expected.json",
                    "codec_encode_u64_le",
                ),
                (
                    "tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/expected.json",
                    "codec_encode_varint",
                ),
                (
                    "tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/driver.themis",
                    "codec_encode_u64_le",
                ),
                (
                    "tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/driver.themis",
                    "codec_encode_u32_le",
                ),
                (
                    "tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/driver.themis",
                    "codec_encode_varint",
                ),
                (
                    "tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/driver.themis",
                    "codec_decode_varint",
                ),
                (
                    "tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/driver.themis",
                    "STD-E-PRO-08",
                ),
            ],
        )
    )
    checks.append(
        audit.stdlib_fixtures(
            "stdlib fixtures: SHA-1/base64, WebSocket frames and codec encode",
            [
                "std.proto.websocket/positive/accept_and_frame_codec",
                "std.proto.websocket/positive/upgrade_frame_loopback",
                "std.proto.codec/positive/encode_roundtrip",
                "std.proto.codec/positive/must_bounds",
                "std.proto.codec/positive/decode_roundtrip",
            ],
        )
    )
    checks.append(
        source_check(
            "recorded DB-1.0 boundary for byte_text",
            "tests/native/RESULTS.md",
            ["`byte_text` and the other 0.0.8 text/bytes primitives remain outside DB-1.0"],
        )
    )
    return {
        "id": "PV-2",
        "title": "Byte constructor, SHA-1/base64 and codec encode",
        "claim": "The TIR 0.0.9 byte_text constructor (carried unchanged in the additive TIR 0.0.10 schema), SHA-1 and base64 in pure Themis source, and the codec encode side exist and are exercised.",
        "status": item_status(checks),
        "checks": checks,
        "residual_limits": [
            "byte_text is outside the declared DB-1.0 three-path (reference/VM/native) agreement subset; it has LLVM primitive tests, TIR/typeck tests, and executes in the natively built stdlib fixtures.",
            "SHA-1 is bounded to 119-byte inputs (at most two 64-byte blocks) and the WebSocket decoder accepts payloads up to 256 bytes; the 64-bit length form is STD-E-PRO-03.",
        ],
    }


def item_host_buffer(audit: Audit) -> dict:
    checks: list[dict] = []
    checks.append(
        source_check(
            "ABI 0.5.0 host-buffer convention and producers",
            "spec/abi/themis-abi-arm64.md",
            [
                "Host-buffer convention (0.5.0)",
                "No partial copy is made",
                "`_themis_rt_buf_len`",
                "`_themis_rt_buf_copy`",
                "`_themis_rt_buf_release`",
                "`_themis_rt_net_recv_bytes`",
                "`_themis_rt_net_udp_recv_bytes`",
                "`_themis_rt_fs_read_bytes`",
                "`_themis_rt_fs_dir_name_bytes`",
                "`_themis_rt_net_resolve_addr`",
            ],
        )
    )
    checks.append(
        source_check(
            "host runtime host-buffer table and accessors",
            "compiler/crates/host-runtime/src/lib.rs",
            [
                "HandleEntry::HostBuf(HostBufData {",
                "pub(crate) fn insert_host_buf",
                "pub fn buf_len",
                "pub fn buf_copy",
                "pub fn buf_release",
                'pub extern "C" fn themis_rt_buf_len',
                'pub extern "C" fn themis_rt_buf_copy',
                'pub extern "C" fn themis_rt_buf_release',
                "released_buffers.push(data)",
                "no partial copy is made",
            ],
        )
    )
    checks.append(
        source_check(
            "host buffer producers are count-bounded and return handles",
            "compiler/crates/host-runtime/src/lib.rs",
            [
                "pub fn net_recv_bytes",
                "pub fn net_udp_recv_bytes",
                "pub fn fs_read_bytes",
                "pub fn fs_dir_name_bytes",
                "pub fn net_resolve_addr",
                "macos::net_recv_bytes",
                "macos::net_udp_recv_bytes",
                "macos::fs_read_bytes",
                "macos::fs_dir_name_bytes",
                "macos::net_resolve_addr",
            ],
        )
    )
    checks.append(
        source_check(
            "host buffer producers allocate a host buffer from the explicit heap",
            "compiler/crates/host-runtime/src/macos.rs",
            [
                "insert_host_buf(heap, ptr, read, max_len)",
                "insert_host_buf(heap, ptr, name.len() as i64, cap_len)",
                "insert_host_buf(0, ptr, bytes.len() as i64, cap)",
            ],
        )
    )
    buf_modules = {
        "std.fs.dir",
        "std.fs.file",
        "std.http.server",
        "std.net.dns",
        "std.net.socket",
        "std.net.tls",
        "std.proto.http",
        "std.proto.websocket",
    }
    expected: dict[str, set[tuple[str, str]]] = {}
    for symbol in ("themis_rt_buf_len", "themis_rt_buf_copy", "themis_rt_buf_release"):
        expected[symbol] = {
            (module, "rt_%s_raw" % symbol[len("themis_rt_") :]) for module in buf_modules
        }
    expected.update(
        {
            "themis_rt_net_recv_bytes": {
                ("std.net.socket", "rt_net_recv_bytes_raw"),
                ("std.net.tls", "rt_net_recv_bytes_raw"),
                ("std.proto.websocket", "rt_net_recv_bytes_raw"),
                ("std.proto.http", "rt_net_recv_bytes_raw"),
                ("std.http.server", "rt_net_recv_bytes_raw"),
            },
            "themis_rt_net_udp_recv_bytes": {
                ("std.net.socket", "rt_net_udp_recv_bytes_raw"),
            },
            "themis_rt_fs_read_bytes": {("std.fs.file", "rt_fs_read_bytes_raw")},
            "themis_rt_fs_dir_name_bytes": {("std.fs.dir", "rt_fs_dir_name_bytes_raw")},
            "themis_rt_net_resolve_addr": {("std.net.dns", "rt_net_resolve_addr_raw")},
        }
    )
    checks.append(
        audit.binding_check("host bindings map the host-buffer symbols", expected)
    )
    checks.append(
        source_check(
            "stdlib socket and TLS modules read host buffers",
            "std/net/socket.themis",
            [
                "rt_net_recv_bytes_raw",
                "rt_buf_len_raw",
                "rt_buf_copy_raw",
                "rt_buf_release_raw",
                "export version 1 fn net_recv_bytes",
            ],
        )
    )
    checks.append(
        source_check(
            "stdlib TLS module reads host buffers",
            "std/net/tls.themis",
            [
                "rt_net_recv_bytes_raw",
                "rt_buf_len_raw",
                "rt_buf_copy_raw",
                "rt_buf_release_raw",
                "tls_recv_bytes",
            ],
        )
    )
    checks.append(
        source_check(
            "stdlib file module reads host buffers",
            "std/fs/file.themis",
            [
                "rt_fs_read_bytes_raw",
                "rt_buf_len_raw",
                "rt_buf_copy_raw",
                "rt_buf_release_raw",
                "export version 1 fn file_read_into",
            ],
        )
    )
    checks.append(
        source_check(
            "stdlib directory module reads host buffers",
            "std/fs/dir.themis",
            [
                "rt_fs_dir_name_bytes_raw",
                "rt_buf_len_raw",
                "rt_buf_copy_raw",
                "export version 1 fn dir_entry_name_into",
            ],
        )
    )
    checks.append(
        source_check(
            "stdlib DNS module reads host buffers",
            "std/net/dns.themis",
            ["rt_net_resolve_addr_raw", "export version 1 fn dns_resolve_addr"],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: host-runtime host-buffer lifecycle tests",
            "themis-host-runtime",
            ["--test", "network_closure", "--", "--test-threads=1"],
            [
                "host_buffer_len_copy_release_lifecycle",
                "net_recv_bytes_eof_and_error_codes",
                "net_udp_recv_bytes_returns_datagram_bytes",
                "net_resolve_addr_formats_address_list",
                "fs_read_bytes_returns_host_buffer_and_eof",
                "fs_dir_name_bytes_returns_entry_name_bytes",
            ],
        )
    )
    checks.append(
        audit.stdlib_fixtures(
            "stdlib fixtures: receive, file, directory, DNS and protocol read-back bytes",
            [
                "std.net.socket/positive/recv_bytes_loopback",
                "std.net.tls/positive/verify_by_default_handshake",
                "std.proto.websocket/positive/upgrade_frame_loopback",
                "std.proto.http/positive/loopback_exchange",
                "std.fs.dir/positive/dir_lifecycle",
                "std.fs.file/positive/file_lifecycle",
                "std.net.dns/positive/address_formatting",
            ],
        )
    )
    checks.append(
        source_check(
            "recorded host-buffer limits",
            "spec/abi/themis-abi-arm64.md",
            [
                "host-buffer handles are table handles below 2^32 with no partial copy",
                "no sender address for UDP",
            ],
        )
    )
    return {
        "id": "PV-3",
        "title": "Host read-back bytes (host-buffer convention)",
        "claim": "Receive, file-read, directory-name and DNS address bytes are observable in module code through the ABI 0.5.0 host-buffer handles and the three portable accessors.",
        "status": item_status(checks),
        "checks": checks,
        "residual_limits": [
            "The convention copies the whole value only; a target buffer smaller than the host buffer returns the full length and copies nothing (no partial copy).",
            "Host-buffer handles are table handles below 2^32 and are released explicitly or at _themis_rt_fini.",
            "UDP datagram bytes are observable but the sender address is not.",
        ],
    }


def item_task_runtime(audit: Audit) -> dict:
    checks: list[dict] = []
    checks.append(
        source_check(
            "task_spawn submits the child to the bounded worker pool or a helping joiner",
            "compiler/crates/host-runtime/src/lib.rs",
            [
                "pub fn task_spawn",
                "scheduler::submit(handle, entry, env_ptr, Arc::clone(&completion))",
                "submits one child task body to the bounded worker",
                "pool worker or on a joining thread that helps while waiting",
                "is not executed inline by `task_spawn`",
                "pub fn task_join",
                "scheduler::join(handle, &completion)",
                "pub fn task_cancel",
                "pub fn task_set_deadline",
                "pub fn task_checkpoint",
                "deadline_ns",
                "child panic be caught and reported as a failure status",
            ],
        )
    )
    checks.append(
        source_check(
            "scheduler implements the bounded worker pool, work stealing and target-first join helping",
            "compiler/crates/host-runtime/src/scheduler.rs",
            [
                "Bounded worker-pool task scheduler for the structured task ABI.",
                "replaces the old one-OS-thread-per-task implementation for",
                "with a fixed pool of `N` worker threads, per-worker deques,",
                "work stealing and target-first join helping.",
                "fn pop_for_worker(&self, me: usize)",
                "fn pop_for_helper(&self, target: i64, me: Option<usize>)",
                "rotating steal for a non-worker",
                "fn worker_main(shared: Arc<Shared>, index: usize)",
                "pub(crate) fn join(handle: i64, completion: &TaskCompletion) -> i64",
            ],
        )
    )
    checks.append(
        files_check(
            "task runtime docs state pool worker or helping joiner",
            [
                ("std/sync/task.themis", "pool worker or helping joiner"),
                ("std/http/server.themis", "pool worker or helping joiner"),
                (
                    "docs/design/post-v1-closure.md",
                    "bounded worker pool or helping joiner",
                ),
                (
                    "docs/design/runtime-task-scheduler.md",
                    "pool with work stealing and join helping",
                ),
            ],
        )
    )
    checks.append(
        source_check(
            "task C ABI wrappers",
            "compiler/crates/host-runtime/src/lib.rs",
            [
                'pub extern "C" fn themis_rt_task_spawn',
                'pub extern "C" fn themis_rt_task_join',
                'pub extern "C" fn themis_rt_task_cancel',
                'pub extern "C" fn themis_rt_task_checkpoint',
                'pub extern "C" fn themis_rt_task_set_deadline',
            ],
        )
    )
    checks.append(
        source_check(
            "ABI task thread, join and deadline contract",
            "spec/abi/themis-abi-arm64.md",
            [
                "`_themis_rt_task_spawn`",
                "`_themis_rt_task_join`",
                "`_themis_rt_task_cancel`",
                "`_themis_rt_task_checkpoint`",
                "`_themis_rt_task_set_deadline`",
                "absolute monotonic deadline in nanoseconds",
                "0 normal, 1 cancelled, 2 deadline expired",
            ],
        )
    )
    checks.append(
        audit.binding_check(
            "host bindings map the task runtime symbols",
            {
                "themis_rt_task_spawn": {("std.sync.task", "rt_task_spawn_raw")},
                "themis_rt_task_join": {("std.sync.task", "rt_task_join_raw")},
                "themis_rt_task_cancel": {("std.sync.task", "rt_task_cancel_raw")},
                "themis_rt_task_checkpoint": {("std.sync.task", "rt_task_checkpoint_raw")},
                "themis_rt_task_set_deadline": {
                    ("std.sync.task", "rt_task_deadline_raw"),
                    ("std.agent.tool", "rt_task_deadline_raw"),
                    ("std.http.server", "rt_task_deadline_raw"),
                },
            },
        )
    )
    checks.append(
        source_check(
            "stdlib task module registers the deadline with the host setter",
            "std/sync/task.themis",
            [
                "rt_task_spawn_raw",
                "rt_task_join_raw",
                "rt_task_deadline_raw",
                "rt_task_checkpoint_raw",
                "rt_clock_monotonic_raw",
                "export version 1 fn scope_open",
                "export version 1 fn scope_checkpoint",
                "_themis_rt_task_set_deadline",
                "cooperative cancel token",
                "without preempting a running child",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: host-runtime task pool, thread and deadline tests",
            "themis-host-runtime",
            ["--test", "host_runtime", "--", "--test-threads=1"],
            [
                "task_spawn_requires_positive_scope_and_gives_distinct_handles",
                "task_join_reports_status_and_rejects_other_handles",
                "task_join_waits_for_child_and_passes_env_ptr",
                "task_children_execute_on_real_threads",
                "task_join_is_safe_for_concurrent_joiners",
                "task_child_panic_is_reported_as_failure_status",
                "task_checkpoint_and_cancel_state_machine",
                "task_deadline_setter_expires_at_checkpoint",
                "task_child_observes_cancellation_and_deadline",
                "task_spawn_on_cancelled_scope_is_refused",
            ],
        )
    )
    checks.append(
        audit.stdlib_fixtures(
            "stdlib fixtures: task scope lifecycle, deadline expiry and child failure",
            [
                "std.sync.task/positive/scope_lifecycle",
                "std.sync.task/negative/scope_timeout",
                "std.sync.task/negative/child_failed",
                "std.sync.task/negative/checkpoint_cancelled",
            ],
        )
    )
    checks.append(
        source_check(
            "recorded cooperative-cancellation limit",
            "std/sync/task.themis",
            [
                "cooperative cancel token",
                "without preempting a running child",
            ],
        )
    )
    return {
        "id": "PV-4",
        "title": "Bounded worker-pool task runtime, helping joiner and deadlines",
        "claim": "themis_rt_task_spawn submits the child body to the bounded worker-pool scheduler; the body executes on a pool worker or a helping joiner that executes queued work while waiting (work stealing, target-first join helping), not inline; task_join waits and propagates failure; the task_set_deadline setter and checkpoint expose deadline expiry to std.sync.task.",
        "status": item_status(checks),
        "checks": checks,
        "residual_limits": [
            "The structured task runtime uses a bounded worker pool with work stealing and join helping; automatic parallelization is not implemented, and the post-V1 detached-task runtime remains real-OS-thread-per-task.",
            "Cancellation and deadline expiry are cooperative: the host checks them at task_checkpoint and host-operation checkpoints and does not preempt a running child.",
            "The deadline is an absolute monotonic nanosecond instant set on a positive task scope; it replaces any earlier deadline.",
            "Child panic is reported at join as status -2; a failing child does not cancel siblings.",
        ],
    }


def item_capability_class(audit: Audit) -> dict:
    checks: list[dict] = []
    checks.append(
        source_check(
            "host runtime capability_class closed class tags",
            "compiler/crates/host-runtime/src/lib.rs",
            [
                "pub fn capability_class",
                "CAP_CLASS_FILESYSTEM => 1",
                "CAP_CLASS_NETWORK => 2",
                "CAP_CLASS_PROCESS_CONTROL => 3",
                'b"ffi" => 4',
                'b"device" => 5',
                "_ => 0,",
                "pub fn capability_revoke",
                "_ => -1,",
            ],
        )
    )
    checks.append(
        source_check(
            "capability_class C ABI wrapper",
            "compiler/crates/host-runtime/src/lib.rs",
            ['pub extern "C" fn themis_rt_capability_class'],
        )
    )
    checks.append(
        source_check(
            "ABI capability-class query contract",
            "spec/abi/themis-abi-arm64.md",
            [
                "Returns the closed class tag of a live capability handle",
                "`1` filesystem",
                "`5` device",
                "returns `-1` when `handle` is `0`, unknown or not a live capability",
                "STD-E-AGT-08",
            ],
        )
    )
    checks.append(
        audit.binding_check(
            "host bindings map capability_class in the Agent SDK modules",
            {
                "themis_rt_capability_class": {
                    ("std.agent.policy", "rt_capability_class_raw"),
                    ("std.agent.tool", "rt_capability_class_raw"),
                }
            },
        )
    )
    checks.append(
        source_check(
            "std.agent.policy compares the observed class tag with the policy class",
            "std/agent/policy.themis",
            [
                "themis_rt_capability_class",
                "rt_capability_class_raw",
                "rt_capability_check_raw",
                "class_tag",
                "STD-E-AGT-08",
            ],
        )
    )
    checks.append(
        source_check(
            "std.agent.tool compares the observed class tag with the tool policy class",
            "std/agent/tool.themis",
            [
                "themis_rt_capability_class",
                "rt_capability_class_raw",
                "class_tag",
                "STD-E-AGT-08",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: host-runtime capability class, check and revoke tests",
            "themis-host-runtime",
            ["--test", "host_runtime", "--", "--test-threads=1"],
            [
                "capability_class_reports_closed_class_tags_and_liveness",
                "capability_check_evaluates_rights_masks",
                "capability_revoke_marks_handles_dead_and_is_idempotent",
            ],
        )
    )
    checks.append(
        audit.stdlib_fixtures(
            "stdlib fixtures: class mismatch refused and policy class checks",
            [
                "std.agent.policy/negative/class_mismatch_denied",
                "std.agent.policy/negative/policy_check_denied",
                "std.agent.policy/positive/policy_eval_allow",
                "std.agent.tool/negative/class_mismatch_denied",
                "std.agent.tool/negative/policy_denied",
            ],
        )
    )
    checks.append(
        source_check(
            "recorded class-tag closed set and dead-handle result",
            "std/agent/policy.themis",
            ["closed class tag", "class_tag", "read 1, write 2, call 4, attenuate 8"],
        )
    )
    return {
        "id": "PV-5",
        "title": "Capability class query",
        "claim": "themis_rt_capability_class returns the closed class tag of a live capability handle (-1 for unknown, released or non-capability handles) and std.agent.policy/std.agent.tool observe it to refuse a policy class mismatch.",
        "status": item_status(checks),
        "checks": checks,
        "residual_limits": [
            "The class tag is observed only for a live handle at runtime; the query returns -1 after capability_revoke.",
            "The source-level binding exists in std.agent.policy and std.agent.tool; other modules do not bind the query.",
            "Closed class tags: 0 generic default, 1 filesystem, 2 network, 3 process_control, 4 ffi, 5 device.",
        ],
    }


def item_capability_derive(audit: Audit) -> dict:
    checks: list[dict] = []
    checks.append(
        source_check(
            "type checker handles attenuate and static right refusal",
            "compiler/crates/typeck/src/capability.rs",
            [
                "fn handle_attenuate",
                "attenuate of moved capability",
                "attenuate requests right `{}` not held by parent `{}`",
                "CAP-RIGHT-ABSENT",
            ],
        )
    )
    checks.append(
        source_check(
            "type checker rejects attenuate on a non-capability parent",
            "compiler/crates/typeck/src/expr.rs",
            [
                "themis_parser::ExprExt::Attenuate",
                "attenuate requires a capability value parent",
            ],
        )
    )
    checks.append(
        source_check(
            "stdlib attenuation tests cover widening and non-attenuable classes",
            "compiler/crates/typeck/src/tests_b7.rs",
            [
                "fn positive_attenuation_rights_subset",
                "fn negative_attenuation_widened_rights",
                "fn negative_attenuation_non_attenuable_class",
                "fn negative_attenuation_parent_moved",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: typeck attenuation tests",
            "themis-typeck",
            ["attenuat"],
            [
                "tests_b7::positive_attenuation_rights_subset",
                "tests_b7::positive_attenuation_full_rights",
                "tests_b7::positive_attenuation_inferred_type",
                "tests_b7::negative_attenuation_widened_rights",
                "tests_b7::negative_attenuation_non_attenuable_class",
                "tests_b7::negative_attenuation_parent_moved",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: typeck static requires-right refusal tests",
            "themis-typeck",
            ["requires_static_right_check"],
            [
                "tests_wp27::requires_static_right_check_rejects_read_only_write_call",
                "tests_wp27::requires_static_right_check_accepts_when_required_right_is_held",
            ],
        )
    )
    checks.append(
        source_check(
            "tir-lower emits capability_derive from attenuate",
            "compiler/crates/tir-lower/src/lower.rs",
            [
                "TypedExprExt::Attenuate",
                '"capability_derive"',
                '("parent", string(&parent_id))',
                '("capability", string(capability))',
                '"rights",',
                "Value::Array(rights.iter().map(|right| string(right)).collect())",
            ],
        )
    )
    checks.append(
        source_check(
            "tir-lower round-trip test asserts capability_derive",
            "compiler/crates/tir-lower/src/tests.rs",
            [
                "capability_class_grant_audit_and_attenuate_round_trip",
                'instruction_of_kind(narrow, "capability_derive")',
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: tir-lower attenuate to capability_derive test",
            "themis-tir-lower",
            ["capability_class_grant_audit_and_attenuate_round_trip"],
            ["tests::capability_class_grant_audit_and_attenuate_round_trip"],
        )
    )
    checks.append(
        source_check(
            "TIR schema capability_derive/capability_revoke rows",
            "spec/tir/themis-tir-schema.md",
            [
                "| `capability_derive` |",
                "| `capability_revoke` |",
                "Represents `attenuate NAME { rights }`",
                "there is no source `revoke` operator",
            ],
        )
    )
    checks.append(
        source_check(
            "TIR validator checks capability_derive and capability_revoke",
            "compiler/crates/tir/src/validate.rs",
            [
                '"capability_derive" =>',
                '"capability_revoke" =>',
                '"capability_derive requires a capability parent value"',
                "capability_derive requires the matching capability type",
            ],
        )
    )

    def tir42_check() -> dict:
        rel_path = "spec/tir/fixtures/TIR-42.json"
        path = ROOT / rel_path
        if not path.is_file():
            return make_check("TIR-42 fixture exercises grant, derive and revoke on the V1 0.0.9 emission tuple", "artifact", False, "missing file", evidence=[rel_path])
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except ValueError as error:
            return make_check("TIR-42 fixture exercises grant, derive and revoke on the V1 0.0.9 emission tuple", "artifact", False, "unreadable JSON: %s" % error, evidence=[rel_path])
        kinds: set[str] = set()
        derive_rights: list[str] = []

        def walk(value) -> None:
            if isinstance(value, dict):
                kind = value.get("kind")
                if kind in ("capability_grant", "capability_derive", "capability_revoke"):
                    kinds.add(kind)
                    if kind == "capability_derive" and isinstance(value.get("rights"), list):
                        derive_rights.extend(value["rights"])
                for child in value.values():
                    walk(child)
            elif isinstance(value, list):
                for child in value:
                    walk(child)

        walk(data)
        ok = (
            data.get("canonical_form_version") == "0.0.9"
            and {"capability_grant", "capability_derive", "capability_revoke"} <= kinds
            and sorted(derive_rights) == ["call", "read"]
        )
        detail = "V1 emission tuple canonical=%s kinds=%s derive_rights=%s" % (
            data.get("canonical_form_version"),
            ",".join(sorted(kinds)),
            ",".join(sorted(derive_rights)),
        )
        return make_check(
            "TIR-42 fixture exercises grant, derive and revoke on the V1 0.0.9 emission tuple",
            "artifact",
            ok,
            detail,
            evidence=[rel_path],
        )

    checks.append(tir42_check())
    checks.append(
        source_check(
            "TIR suite records 61 of 61 fixtures on the 0.0.10 additive schema",
            "tests/tir/RESULTS.md",
            [
                "ALL 61 FIXTURES PASS",
                "| total | 61 | 61 | 0 |",
                "published TIR schema artifact 0.0.10",
                "kept at 0.0.9",
                "fixtures must carry the `0.0.10` tuple",
            ],
        )
    )
    checks.append(
        source_check(
            "LLVM backend emits themis_rt_capability_derive",
            "compiler/crates/llvm/src/emit.rs",
            [
                "fn lower_capability_derive",
                '"capability_derive" => self.lower_capability_derive',
                "call i64 @themis_rt_capability_derive(i64 {}, i64 {})",
                "declare i64 @themis_rt_capability_derive(i64, i64)",
                'Some("read") => mask |= 1',
                'Some("write") => mask |= 2',
                'Some("call") => mask |= 4',
                'Some("attenuate") => mask |= 8',
            ],
        )
    )
    checks.append(
        source_check(
            "LLVM backend emits themis_rt_capability_revoke",
            "compiler/crates/llvm/src/emit.rs",
            [
                "fn lower_capability_revoke",
                '"capability_revoke" => self.lower_capability_revoke',
                "call i32 @themis_rt_capability_revoke(i64 {})",
                "declare i32 @themis_rt_capability_revoke(i64)",
            ],
        )
    )
    checks.append(
        source_check(
            "LLVM build test asserts derive and automatic plus injected revoke behavior",
            "compiler/crates/llvm/src/build_tests.rs",
            [
                "fn test_capability_derive_and_revoke_lowering_and_runtime",
                'contains("bl\\t_themis_rt_capability_derive")',
                'contains("bl\\t_themis_rt_capability_revoke")',
                "Source lowering now emits",
                "capability_revoke automatically at lexical scope exit",
                "injects an earlier revoke",
                "automatic lexical revoke is emitted at the return",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: LLVM capability_derive lowering and runtime test",
            "themis-llvm",
            ["test_capability_derive_and_revoke_lowering_and_runtime"],
            ["build_tests::test_capability_derive_and_revoke_lowering_and_runtime"],
        )
    )
    checks.append(
        source_check(
            "host runtime capability_derive narrows rights and refuses widening",
            "compiler/crates/host-runtime/src/lib.rs",
            [
                "pub fn capability_derive",
                'pub extern "C" fn themis_rt_capability_derive',
                "widening is refused; fail closed",
                "class == CAP_CLASS_PROCESS_CONTROL || class == b\"ffi\" || class == b\"device\"",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: host-runtime capability_derive runtime test",
            "themis-host-runtime",
            ["--test", "host_runtime", "--", "--test-threads=1"],
            ["capability_derive_narrows_rights_and_refuses_widening_and_non_attenuable"],
        )
    )
    checks.append(
        audit.stdlib_fixtures(
            "stdlib fixtures: attenuated rights allowed and denied",
            [
                "std.agent.policy/positive/attenuated_rights_allowed",
                "std.agent.policy/negative/attenuated_rights_denied",
                "std.agent.tool/positive/attenuated_rights_allowed",
                "std.agent.tool/negative/attenuated_rights_denied",
                "std.fs.file/capability/attenuated_read_only_write",
                "std.fs.file/negative/attenuated_write_denied",
            ],
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: tir-lower automatic capability_revoke and composite ownership tests",
            "themis-tir-lower",
            ["--lib", "--", "revoked"],
            [
                "tests::call_returned_capability_is_not_auto_revoked",
                "tests::composite_capability_return_is_not_revoked",
                "tests::derived_capability_is_revoked_at_scope_exit_after_consumption",
                "tests::extracted_composite_capability_is_not_revoked",
                "tests::returned_derived_capability_is_transferred_not_revoked",
                "tests::returned_derived_capability_through_move_and_identity_call_is_not_revoked",
                "tests::root_grant_forwarded_through_call_is_not_revoked",
                "tests::branch_derived_capabilities_are_not_revoked_at_join",
            ],
            min_passed=8,
        )
    )
    checks.append(
        source_check(
            "tir-lower emits conservative lexical capability_revoke and composite ownership tracking",
            "compiler/crates/tir-lower/src/lower.rs",
            [
                "capability_scopes",
                "fn escape_set",
                "fn mark_composite_handles",
                "fn taint_derives_since",
                "fn rebuild_record",
                "composite_handles",
                '"capability_revoke"',
            ],
        )
    )
    return {
        "id": "PV-6",
        "title": "capability_derive lowering",
        "claim": "A source attenuate expression lowers to TIR capability_derive (parent, capability, rights) and then to the ABI call themis_rt_capability_derive(parent, rights_mask); widening and non-attenuable classes are refused statically and at runtime.",
        "status": item_status(checks),
        "checks": checks,
        "residual_limits": [
            "Automatic lexical capability_revoke is emitted only for straight-line non-composite attenuate-derived handles at function, region, task or scope exit after pending joins. Handles returned or forwarded through calls, capability-typed call results, handles derived in if/match branches, handles embedded in or extracted through composites, and provisioned root grants are left live and are not auto-revoked.",
            "The parent handle stays live at the host after derivation; the source linear rule consumes the parent binding.",
            "There is no source revoke operator. Capability-typed call results and composite-carried handles have no caller-side automatic revocation; their lifetime is program scope unless a new handle is derived from them.",
        ],
    }


def item_native_bridge(audit: Audit) -> dict:
    checks: list[dict] = []
    runtime_src = ROOT / "compiler" / "crates" / "runtime" / "src"
    rust_files = sorted(runtime_src.rglob("*.rs"))
    forbidden = [
        "dlopen",
        "dlsym",
        "dlclose",
        "libloading",
        'extern "C"',
        'extern "system"',
        "std::mem::transmute",
    ]
    hits: list[str] = []
    for path in rust_files:
        text = strip_rust_comments(path.read_text(encoding="utf-8"))
        text = text.replace("#![forbid(unsafe_code)]", "")
        if re.search(r"\bunsafe\b", text):
            hits.append("%s: unsafe" % rel(path))
        for token in forbidden:
            if token in text:
                hits.append("%s: %s" % (rel(path), token))
    checks.append(
        make_check(
            "themis-runtime has no in-process unsafe, dlopen or FFI",
            "absence",
            not hits,
            "%d Rust source files scanned after comment removal; forbidden hits: %s"
            % (len(rust_files), "none" if not hits else "; ".join(sorted(set(hits))[:8])),
            evidence=[rel(path) for path in rust_files],
        )
    )
    checks.append(
        source_check(
            "themis-runtime forbids unsafe code at the crate root",
            "compiler/crates/runtime/src/lib.rs",
            ["#![forbid(unsafe_code)]"],
        )
    )
    deps: list[tuple[str, str]] = []
    section = None
    for line in read_text("compiler/crates/runtime/Cargo.toml").splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            section = stripped[1:-1].strip()
            continue
        if section == "dependencies" and stripped and not stripped.startswith("#"):
            deps.append((stripped.split("=", 1)[0].strip(), stripped))
    external = [name for name, line in deps if "path =" not in line]
    dep_ok = (
        not external
        and {"themis-bytecode", "themis-vm"} <= {name for name, _ in deps}
    )
    checks.append(
        make_check(
            "themis-runtime dependencies are std-only and local",
            "source",
            dep_ok,
            "dependencies: %s; external registry dependencies: %s"
            % (
                ", ".join(name for name, _ in sorted(deps)) or "none",
                ", ".join(external) or "none",
            ),
            evidence=["compiler/crates/runtime/Cargo.toml"],
        )
    )
    checks.append(
        make_check(
            "themis-runtime has no build script",
            "absence",
            not (ROOT / "compiler" / "crates" / "runtime" / "build.rs").exists(),
            "compiler/crates/runtime/build.rs %s"
            % ("exists" if (ROOT / "compiler" / "crates" / "runtime" / "build.rs").exists() else "absent"),
        )
    )
    checks.append(
        source_check(
            "evolution runs Executable-backed symbols as child processes and maps exit status",
            "compiler/crates/runtime/src/evolution.rs",
            [
                "process-isolated machine-code bridge",
                "NativeFunction::Executable",
                "pub struct NativeExecutable",
                "Command::new(&executable.program)",
                ".stdin(std::process::Stdio::null())",
                "output.status.code()",
                "Ok(Value::I64(code as i64))",
                "takes no arguments; the process entry point is nullary",
            ],
        )
    )
    checks.append(
        source_check(
            "runtime specification records the DECIDED process-isolated boundary",
            "spec/runtime/themis-runtime-evolution.md",
            [
                "DECIDED limitation (WP-34 machine-code boundary)",
                "no `dlopen`/FFI",
                "spawns the executable directly (no shell)",
                "nullary `i64` entry point",
                "lifting it requires a safe host-owned loader API",
            ],
        )
    )
    checks.append(
        source_check(
            "runtime-evolution README states the isolation boundary",
            "tests/runtime-evolution/README.md",
            [
                "In-process `dlopen`/FFI is the",
                "DECIDED limitation of THEMIS-REVEVO-001 section 9.3 item 8",
                "`themis-runtime` is std-only and `#![forbid(unsafe_code)]`",
            ],
        )
    )
    checks.append(
        source_check(
            "README declares the process-isolated native executable bridge",
            "README.md",
            [
                "process-isolated native executable bridge",
                "no in-process Mach-O loading, nullary `i64` entry points only",
            ],
        )
    )
    build_binaries = [
        ROOT / "compiler" / "target" / "debug" / "themis-build",
        ROOT / "compiler" / "target" / "release" / "themis-build",
    ]
    build_found = any(path.is_file() for path in build_binaries)
    checks.append(
        make_check(
            "themis-build binary available for the native bridge tests",
            "test",
            build_found,
            "themis-build present at %s"
            % ", ".join(rel(path) for path in build_binaries if path.is_file())
            if build_found
            else "themis-build absent; the native_exec test would skip",
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: runtime native executable bridge integration test",
            "themis-runtime",
            ["--test", "native_exec", "--", "--nocapture"],
            [
                "native_executable_bridge_runs_llvm_generated_code",
                "native_library_object_exposes_module_meta_and_export_symbol",
            ],
            min_passed=2,
            forbid_skipping=True,
        )
    )
    checks.append(
        audit.cargo_check(
            "cargo: runtime stage_f native path tests",
            "themis-runtime",
            ["--test", "stage_f", "--", "--test-threads=1"],
            [
                "native_executable_bridge_maps_exit_status",
                "native_executable_bridge_requires_nullary_i64_symbol",
                "native_generation_lifecycle_replace_rollback_unload",
                "native_host_symbol_runs_and_enforces_signature",
            ],
        )
    )

    def revo_c58_check() -> dict:
        data = audit.fresh_revo if audit.fresh_revo is not None else audit.revo_tracked
        cases = data.get("cases", []) if isinstance(data, dict) else []
        c58 = next((case for case in cases if case.get("id") == "C58"), None)
        if c58 is None:
            return make_check(
                "runtime-evolution C58 native bridge case",
                "artifact",
                False,
                "C58 case not found in runtime-evolution RESULTS",
                evidence=["tests/runtime-evolution/RESULTS.json"],
            )
        joined = "\n".join(c58.get("checks", []))
        required = [
            "real LLVM-built native generation @g1 loads and executes through the executable bridge",
            "replacement makes the @g2 native executable current and a new call enters it",
            "rollback switches dispatch to the @g2 native executable and executes it",
            "spec records the DECIDED in-process boundary and the native executable bridge",
            "crate integration test covers LLVM-generated native execution",
        ]
        missing = [item for item in required if item not in joined]
        ok = c58.get("passed") is True and not missing
        detail = "C58 passed=%s; %d checks; required checks %d/%d present" % (
            c58.get("passed"),
            len(c58.get("checks", [])),
            len(required) - len(missing),
            len(required),
        )
        if missing:
            detail += "; missing: " + "; ".join(missing[:4])
        return make_check(
            "runtime-evolution C58 native bridge case",
            "artifact",
            ok,
            detail,
            evidence=["tests/runtime-evolution/RESULTS.json"],
        )

    checks.append(revo_c58_check())
    checks.append(
        source_check(
            "runtime-evolution C58 case exercises LLVM-built executables",
            "tests/runtime-evolution/run_runtime_evolution_suite.py",
            [
                "def case_c58_native_executable_bridge",
                "native-executable",
                "LLVM-generated Mach-O executable",
                "spec records the DECIDED in-process boundary and the native executable bridge",
            ],
        )
    )
    checks.append(
        source_check(
            "recorded bridge limits (nullary i64 entry points, no in-process loading)",
            "spec/runtime/themis-runtime-evolution.md",
            [
                "An executable-backed symbol MUST be a nullary `i64` entry point",
                "multi-export units, argument-passing entry points and in-process symbol binding are not supported by this bridge",
                "The OS truncates the exit status to its platform range (0..=255 on Unix)",
            ],
        )
    )
    return {
        "id": "PV-7",
        "title": "Process-isolated native executable bridge",
        "claim": "themis-runtime executes native machine code only by spawning a themis-build executable as a child process and mapping its exit status; the crate is #![forbid(unsafe_code)], std-only and contains no dlopen/dlsym/FFI in-process loader.",
        "status": item_status(checks),
        "checks": checks,
        "residual_limits": [
            "The executable entry point is nullary themis_main () -> i64 only; multi-export units, argument-passing entry points and in-process symbol binding are not supported.",
            "The OS truncates the exit status to 0..=255 on Unix and the bridge exposes it verbatim; a spawn failure or signal termination is REVO-ERR-VM.",
            "L4 bytecode continues to execute on the verified VM; lifting the machine-code boundary needs a safe host-owned loader API or a launcher protocol.",
            "themis-runtime has no unsafe code and no dlopen/dlsym/libloading; this is a DECIDED limitation of THEMIS-REVEVO-001 section 9.3 item 8.",
        ],
    }


def item_status(checks: list[dict]) -> str:
    failed = [check for check in checks if not check["ok"] and not check.get("skipped")]
    if failed:
        return "fail"
    if any(check.get("skipped") for check in checks):
        return "pass_with_skips"
    return "pass"


ITEMS = [
    item_tls,
    item_byte_codec,
    item_host_buffer,
    item_task_runtime,
    item_capability_class,
    item_capability_derive,
    item_native_bridge,
]


# ---------------------------------------------------------------------------
# Self-test
# ---------------------------------------------------------------------------


def self_test() -> int:
    failures: list[str] = []

    stripped = strip_rust_comments(
        '// dlopen comment\nconst U: &str = "http://x // y";\n/* unsafe block */\n'
    )
    if "dlopen" in stripped or "unsafe" in stripped:
        failures.append("comment stripper left comment tokens")
    if '"http://x // y"' not in stripped:
        failures.append("comment stripper damaged a string literal")
    if "unsafe {" not in strip_rust_comments("unsafe { x }"):
        failures.append("comment stripper removed code")
    sample = (
        "running 2 tests\n"
        "test a::b ... ok\n"
        "test c ... FAILED\n"
        "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n"
    )
    passed = sum(int(m.group(2)) for m in TEST_RESULT_RE.finditer(sample))
    failed = sum(int(m.group(3)) for m in TEST_RESULT_RE.finditer(sample))
    names = sorted(m.group(1) for m in TEST_LINE_RE.finditer(sample))
    if passed != 1 or failed != 1 or names != ["a::b", "c"]:
        failures.append("cargo output parser mismatch")
    stripped_attr = "#![forbid(unsafe_code)]\nfn main() {}".replace(
        "#![forbid(unsafe_code)]", ""
    )
    if "unsafe" in stripped_attr:
        failures.append("crate attribute removal left an unsafe token")
    forbidden_sample = "unsafe { x }"
    if "unsafe" not in forbidden_sample:
        failures.append("forbidden token sample mismatch")

    print("post-v1 self-test: %d checks, %d failures" % (5, len(failures)))
    for failure in failures:
        print("FAIL: " + failure)
    return 0 if not failures else 1


# ---------------------------------------------------------------------------
# Report generation
# ---------------------------------------------------------------------------


def git_head() -> str | None:
    try:
        proc = subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
        )
    except FileNotFoundError:
        return None
    if proc.returncode != 0:
        return None
    head = proc.stdout.strip()
    return head or None


def git_tracked_state() -> dict:
    """Tracked modifications at measurement time (untracked files ignored).

    Untracked outputs of this audit and of other workstreams are excluded so
    the recorded state does not change between two consecutive runs of the
    runner on the same tracked tree.
    """
    state = {"tracked_changes": None, "status_sha256": None, "clean": None}
    try:
        proc = subprocess.run(
            ["git", "status", "--porcelain=v1", "--untracked-files=no"],
            cwd=str(ROOT),
            capture_output=True,
        )
    except FileNotFoundError:
        return state
    if proc.returncode != 0:
        return state
    lines = sorted(
        line.rstrip("\r")
        for line in proc.stdout.decode("utf-8", errors="replace").splitlines()
        if line.strip()
    )
    state["tracked_changes"] = len(lines)
    state["clean"] = not lines
    if lines:
        state["status_sha256"] = hashlib.sha256(
            "\n".join(lines).encode("utf-8")
        ).hexdigest()
    return state


def evidence_digest(checks: list[dict], extra_paths: list[str]) -> dict:
    paths = set(extra_paths)
    for check in checks:
        for path in check.get("evidence", []):
            paths.add(path)
    digest = hashlib.sha256()
    present = 0
    for rel_path in sorted(paths):
        file_path = ROOT / rel_path
        if not file_path.is_file():
            continue
        present += 1
        digest.update(rel_path.encode("utf-8"))
        digest.update(b"\0")
        digest.update(file_path.read_bytes())
        digest.update(b"\0")
    return {"files": present, "sha256": digest.hexdigest()}


def summarize(checks: list[dict]) -> dict:
    passed = sum(1 for check in checks if check["ok"])
    failed = sum(1 for check in checks if not check["ok"] and not check.get("skipped"))
    skipped = sum(1 for check in checks if check.get("skipped"))
    return {"passed": passed, "failed": failed, "skipped": skipped, "total": len(checks)}


def build_results(audit: Audit) -> dict:
    baseline = baseline_checks(audit)
    items = [builder(audit) for builder in ITEMS]
    all_checks = list(baseline)
    for item in items:
        all_checks.extend(item["checks"])
    counts = summarize(all_checks)
    gaps = []
    for check in all_checks:
        if not check["ok"] and not check.get("skipped"):
            gaps.append({"check": check["name"], "kind": check["kind"], "detail": check["detail"]})
    failed_items = [item["id"] for item in items if item["status"] == "fail"]
    if counts["failed"] == 0 and counts["skipped"] == 0:
        overall = "complete"
    elif counts["failed"] == 0:
        overall = "complete_with_skips"
    else:
        overall = "incomplete"
    cargo_runs = sorted(audit.cargo_runs.values(), key=lambda run: run["command"])
    cargo_summary = []
    tracked = git_tracked_state()
    evidence = evidence_digest(
        all_checks,
        [
            "tests/post-v1/run_post_v1_suite.py",
            "spec/abi/themis-abi-arm64.md",
            "std/host-bindings.json",
            "tests/stdlib/RESULTS.json",
            "tests/runtime-evolution/RESULTS.json",
        ],
    )
    for run in cargo_runs:
        entry = {
            "command": run["command"],
            "ok": run["ok"],
            "exit_code": run["exit_code"],
            "passed": run["passed"],
            "failed": run["failed"],
            "ignored": run["ignored"],
            "test_count": len(run["tests"]),
            "skipping": run["skipping"],
        }
        cargo_summary.append(entry)
    results = {
        "schema_version": "1.0",
        "suite": "post-v1",
        "runner": "tests/post-v1/run_post_v1_suite.py",
        "measured_head": git_head(),
        "measured_worktree": tracked,
        "evidence": evidence,
        "options": {
            "cargo_tests": audit.cargo_enabled,
            "conformance_suites": audit.suites_enabled,
        },
        "status": overall,
        "summary": {
            "items_total": len(items),
            "items_passed": sum(1 for item in items if item["status"] == "pass"),
            "items_with_skips": sum(1 for item in items if item["status"] == "pass_with_skips"),
            "items_failed": len(failed_items),
            "checks_total": counts["total"],
            "checks_passed": counts["passed"],
            "checks_failed": counts["failed"],
            "checks_skipped": counts["skipped"],
            "cargo_runs": len(cargo_summary),
            "cargo_runs_failed": sum(1 for run in cargo_summary if not run["ok"]),
            "conformance_suites_run": len(audit.suite_runs),
            "conformance_suites_failed": sum(1 for run in audit.suite_runs if not run["ok"]),
            "gaps": len(gaps),
        },
        "baseline_checks": baseline,
        "items": items,
        "cargo_runs": cargo_summary,
        "suite_runs": audit.suite_runs,
        "gaps": gaps,
    }
    return results


def render_markdown(results: dict) -> str:
    lines: list[str] = []
    lines.append("# Post-V1 closure evidence audit results")
    lines.append("")
    lines.append(
        "Deterministic record of the last run of `tests/post-v1/run_post_v1_suite.py`; "
        "no timestamps, absolute paths or process ids."
    )
    lines.append("")
    lines.append("## Source state")
    lines.append("")
    head = results.get("measured_head")
    lines.append("- Repository HEAD at the recorded run: `%s`." % (head or "unavailable"))
    tracked = results.get("measured_worktree", {})
    if tracked.get("tracked_changes") is None:
        lines.append("- Tracked working-tree state: unavailable.")
    elif tracked.get("clean"):
        lines.append("- Tracked working-tree modifications at the recorded run: none.")
    else:
        lines.append(
            "- Tracked working-tree modifications at the recorded run: %d "
            "(status sha-256 `%s`; untracked files excluded)."
            % (tracked["tracked_changes"], tracked.get("status_sha256"))
        )
    evidence = results.get("evidence", {})
    lines.append(
        "- Evidence files hashed at the recorded run: %d (sha-256 `%s`; each "
        "check names its evidence files)."
        % (evidence.get("files"), evidence.get("sha256"))
    )
    lines.append(
        "- Options: cargo tests `%s`; conformance suites re-run `%s`."
        % (
            "enabled" if results["options"]["cargo_tests"] else "skipped (--no-cargo)",
            "enabled" if results["options"]["conformance_suites"] else "not re-run",
        )
    )
    lines.append("")
    lines.append("## Replay")
    lines.append("")
    lines.append("```")
    lines.append("python3 tests/post-v1/run_post_v1_suite.py")
    lines.append("python3 tests/post-v1/run_post_v1_suite.py --with-suites")
    lines.append("python3 tests/post-v1/run_post_v1_suite.py --self-test")
    lines.append("```")
    lines.append("")
    lines.append("## Summary")
    lines.append("")
    summary = results["summary"]
    lines.append("- Status: `%s`" % results["status"])
    lines.append(
        "- Items: %d total, %d pass, %d pass with skips, %d fail."
        % (
            summary["items_total"],
            summary["items_passed"],
            summary["items_with_skips"],
            summary["items_failed"],
        )
    )
    lines.append(
        "- Checks: %d total, %d passed, %d failed, %d skipped."
        % (
            summary["checks_total"],
            summary["checks_passed"],
            summary["checks_failed"],
            summary["checks_skipped"],
        )
    )
    lines.append(
        "- Cargo runs: %d (%d failed)."
        % (summary["cargo_runs"], summary["cargo_runs_failed"])
    )
    lines.append(
        "- Conformance suites re-run: %d (%d failed)."
        % (
            summary["conformance_suites_run"],
            summary["conformance_suites_failed"],
        )
    )
    lines.append("- Gaps: %d." % summary["gaps"])
    lines.append("")
    lines.append("| Item | Claim | Status | Checks passed | Checks failed | Checks skipped |")
    lines.append("|---|---|---|---:|---:|---:|")
    for item in results["items"]:
        counts = summarize(item["checks"])
        lines.append(
            "| %s | %s | %s | %d | %d | %d |"
            % (
                item["id"],
                item["title"],
                item["status"].upper(),
                counts["passed"],
                counts["failed"],
                counts["skipped"],
            )
        )
    lines.append("")
    lines.append("## Baseline artifact checks")
    lines.append("")
    lines.append("| Check | Kind | Result | Detail |")
    lines.append("|---|---|---|---|")
    for check in results["baseline_checks"]:
        lines.append(
            "| %s | %s | %s | %s |"
            % (
                escape_cell(check["name"]),
                check["kind"],
                result_label(check),
                escape_cell(check["detail"]),
            )
        )
    lines.append("")
    for item in results["items"]:
        lines.append("## %s - %s" % (item["id"], item["title"]))
        lines.append("")
        lines.append("Claim: " + item["claim"])
        lines.append("")
        lines.append("| Check | Kind | Result | Detail |")
        lines.append("|---|---|---|---|")
        for check in item["checks"]:
            lines.append(
                "| %s | %s | %s | %s |"
                % (
                    escape_cell(check["name"]),
                    check["kind"],
                    result_label(check),
                    escape_cell(check["detail"]),
                )
            )
        lines.append("")
        if item["residual_limits"]:
            lines.append("Residual limits:")
            lines.append("")
            for limit in item["residual_limits"]:
                lines.append("- " + limit)
            lines.append("")
    lines.append("## Cargo test runs")
    lines.append("")
    lines.append("| Command (working directory `compiler`) | Exit | Passed | Failed | Ignored | Tests recorded |")
    lines.append("|---|---:|---:|---:|---:|---:|")
    for run in results["cargo_runs"]:
        lines.append(
            "| `%s` | %s | %d | %d | %d | %d |"
            % (
                escape_cell(run["command"]),
                run["exit_code"],
                run["passed"],
                run["failed"],
                run["ignored"],
                run["test_count"],
            )
        )
    if not results["cargo_runs"]:
        lines.append("| (not run) | - | 0 | 0 | 0 | 0 |")
    lines.append("")
    lines.append("## Conformance suite re-runs")
    lines.append("")
    if results["suite_runs"]:
        lines.append("| Command | Exit | Result | Detail |")
        lines.append("|---|---:|---|---|")
        for run in results["suite_runs"]:
            lines.append(
                "| `%s` | %s | %s | %s |"
                % (
                    escape_cell(run["command"]),
                    run["exit_code"],
                    "PASS" if run["ok"] else "FAIL",
                    escape_cell(run["detail"]),
                )
            )
    else:
        lines.append(
            "Not re-run in this invocation. Use `--with-suites` to re-run "
            "`tests/stdlib/run_stdlib_suite.py --json` and "
            "`tests/runtime-evolution/run_runtime_evolution_suite.py`."
        )
    lines.append("")
    lines.append("## Gaps")
    lines.append("")
    if results["gaps"]:
        for gap in results["gaps"]:
            lines.append("- **%s** (%s): %s" % (gap["check"], gap["kind"], gap["detail"]))
    else:
        lines.append("No failed check was recorded in this run.")
    lines.append("")
    lines.append("## Recorded residual limits")
    lines.append("")
    for item in results["items"]:
        for limit in item["residual_limits"]:
            lines.append("- %s (%s)" % (limit, item["id"]))
    lines.append("")
    lines.append(
        "This record is test evidence at the measured revision, not proof of "
        "universal correctness. The declared limits above, including the "
        "conservative automatic capability revocation boundary, are not closed "
        "by this audit."
    )
    lines.append("")
    return "\n".join(lines)


def escape_cell(text: str) -> str:
    return str(text).replace("|", "\\|").replace("\n", " ")


def result_label(check: dict) -> str:
    if check.get("skipped"):
        return "SKIP"
    return "PASS" if check["ok"] else "FAIL"


def write_results(results: dict) -> None:
    (HERE / "RESULTS.json").write_text(
        json.dumps(results, indent=2, sort_keys=True, ensure_ascii=True) + "\n",
        encoding="utf-8",
    )
    (HERE / "RESULTS.md").write_text(
        render_markdown(results).rstrip() + "\n", encoding="utf-8"
    )


def parse_options(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Post-V1 closure evidence audit")
    parser.add_argument(
        "--with-suites",
        action="store_true",
        help="re-run the stdlib and runtime-evolution conformance suites",
    )
    parser.add_argument(
        "--no-cargo",
        action="store_true",
        help="skip the targeted cargo tests (records them as skipped)",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="print RESULTS.json to stdout instead of writing report files",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="run the runner helper self-test and exit",
    )
    return parser.parse_args(argv)


def main() -> int:
    args = parse_options(sys.argv[1:])
    if args.self_test:
        return self_test()
    audit = Audit(cargo_enabled=not args.no_cargo, suites_enabled=args.with_suites)
    if args.with_suites:
        run_stdlib_fresh(audit)
        run_revo_fresh(audit)
    results = build_results(audit)
    if args.json:
        print(json.dumps(results, indent=2, sort_keys=True, ensure_ascii=True))
    else:
        write_results(results)
        summary = results["summary"]
        print(
            "post-v1 audit: status=%s items=%d/%d checks=%d/%d failed=%d gaps=%d"
            % (
                results["status"],
                summary["items_passed"],
                summary["items_total"],
                summary["checks_passed"],
                summary["checks_total"],
                summary["checks_failed"],
                summary["gaps"],
            )
        )
        print("wrote tests/post-v1/RESULTS.json and tests/post-v1/RESULTS.md")
    return 0 if results["status"] in ("complete", "complete_with_skips") else 1


if __name__ == "__main__":
    sys.exit(main())
