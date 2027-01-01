#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Zero-copy direct host-read evidence runner (task-23, ABI 0.6.0).

The runner proves that the direct-into read family in
docs/design/zero-copy-host-buffers.md executes the zero-copy path, not the
host-buffer plus `_themis_rt_buf_copy` fallback:

- host-runtime integration tests exercise the direct-into C ABI symbols with
  in-process payloads and the host-buffer counters;
- selected standard-library fixtures run through the real natively compiled
  module and harness with `THEMIS_RT_STATS=1`; the `themis-rt-stats:` stderr
  line from the fixture process is parsed from the harness JSON report.

A case passes only when the fixture passes AND its counters show
`host_buf_allocations == 0`, `buf_copy_calls == 0`, `buf_copy_bytes == 0`,
at least one direct read call and at least the case's expected direct-read
bytes. The fallback counter proof lives in the host-runtime test
`host_buffer_fallback_counters` (it asserts the old path increments the copy
counters).

Deterministic output: RESULTS.json and RESULTS.md contain no timestamps and no
elapsed times; the revision is the git HEAD at run time.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

SCHEMA = "themis.zero_copy.result.v1"
STATS_PREFIX = "themis-rt-stats:"
# Fixture id -> (minimum direct-read bytes, require at least one direct call).
# The three large-read fixtures are added with the implementation; the other
# cases are existing fixtures whose receive/read helper now uses direct-into.
FIXTURE_CASES = {
    "std.fs.file/positive/large_zero_copy_read": (1048576, True),
    "std.fs.file/positive/file_lifecycle": (1, True),
    "std.net.socket/positive/large_zero_copy_recv": (262144, True),
    "std.net.socket/positive/recv_bytes_loopback": (1, True),
    "std.net.tls/positive/large_zero_copy_recv": (262144, True),
    "std.net.tls/positive/verify_by_default_handshake": (1, True),
    "std.fs.dir/positive/dir_lifecycle": (1, True),
    "std.net.dns/positive/address_formatting": (1, True),
    "std.net.dns/negative/resolve_addr_buffer_too_small": (0, True),
    "std.proto.http/positive/loopback_exchange": (1, True),
    "std.proto.websocket/positive/upgrade_frame_loopback": (1, True),
    "std.http.server/positive/drain_dynamic_body": (1, True),
}

HOST_RUNTIME_TEST = "zero_copy"


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent


def run_command(cmd: list[str], cwd: Path, env: dict[str, str] | None = None):
    return subprocess.run(
        cmd,
        cwd=str(cwd),
        capture_output=True,
        text=True,
        env=env,
        timeout=900,
    )


def build_harness(root: Path) -> tuple[Path, str | None]:
    """Build the stdlib QA harness; returns (binary, error)."""
    cargo = os.environ.get("CARGO", "cargo")
    manifest = root / "tests" / "stdlib" / "harness" / "Cargo.toml"
    binary = root / "tests" / "stdlib" / "harness" / "target" / "debug" / "stdlib-qa-harness"
    env = dict(os.environ)
    env["PATH"] = str(Path.home() / ".cargo" / "bin") + os.pathsep + env.get("PATH", "")
    proc = run_command([cargo, "build", "--manifest-path", str(manifest)], root, env)
    if proc.returncode != 0 or not binary.is_file():
        return binary, "harness build failed: " + ((proc.stderr or proc.stdout).strip()[-400:])
    return binary, None


def build_spec_index(root: Path) -> tuple[Path | None, str | None]:
    """Build the harness spec index with the stdlib runner's own parsers."""
    try:
        sys.path.insert(0, str(root / "tests" / "stdlib"))
        import run_stdlib_suite as stdlib_runner
    except Exception as exc:  # pragma: no cover - environment failure
        return None, "cannot import tests/stdlib/run_stdlib_suite.py: %s" % exc
    try:
        spec = stdlib_runner.parse_spec(root)
        abi = stdlib_runner.parse_abi(root)
        spec["code_numbers"] = stdlib_runner.error_code_numbers(spec["codes"])
        index = stdlib_runner.build_spec_index(spec, abi)
    except Exception as exc:
        return None, "cannot build spec index: %s" % exc
    import tempfile

    path = Path(tempfile.mkdtemp(prefix="themis-zero-copy-")) / "spec-index.json"
    path.write_text(json.dumps(index, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    return path, None


def parse_stats(stderr: str) -> tuple[dict[str, int] | None, str | None]:
    lines = [line for line in stderr.splitlines() if line.startswith(STATS_PREFIX)]
    if len(lines) != 1:
        return None, "expected exactly one `%s` line, found %d in stderr %r" % (
            STATS_PREFIX,
            len(lines),
            stderr[-400:],
        )
    body = lines[0][len(STATS_PREFIX):].strip()
    stats: dict[str, int] = {}
    for token in body.split():
        if "=" not in token:
            return None, "malformed stats token %r" % token
        key, value = token.split("=", 1)
        try:
            stats[key] = int(value)
        except ValueError:
            return None, "non-integer stats value for %r: %r" % (key, value)
    required = (
        "host_buf_allocations",
        "buf_copy_calls",
        "buf_copy_bytes",
        "direct_read_calls",
        "direct_read_bytes",
    )
    missing = [key for key in required if key not in stats]
    if missing:
        return None, "stats line missing %s" % ", ".join(missing)
    return stats, None


def run_fixture(
    root: Path, harness: Path, spec_index: Path, fixture_id: str, min_bytes: int, need_call: bool
) -> dict:
    case = {
        "fixture_id": fixture_id,
        "outcome": "error",
        "detail": "",
        "min_direct_read_bytes": min_bytes,
        "stats": {},
    }
    expected = root / "tests" / "stdlib" / "modules" / fixture_id / "expected.json"
    if not expected.is_file():
        case["detail"] = "missing fixture descriptor %s" % expected
        return case
    env = dict(os.environ)
    env["THEMIS_RT_STATS"] = "1"
    env["PATH"] = str(Path.home() / ".cargo" / "bin") + os.pathsep + env.get("PATH", "")
    proc = run_command(
        [
            str(harness),
            "call",
            "--expected",
            str(expected),
            "--repo-root",
            str(root),
            "--spec-index",
            str(spec_index),
        ],
        root,
        env,
    )
    try:
        report = json.loads(proc.stdout)
    except Exception as exc:
        case["detail"] = "harness output is not JSON (%s): %r" % (exc, proc.stdout[-400:])
        return case
    if proc.returncode != 0 or report.get("ok") is not True:
        failed = [
            "%s: %s" % (check.get("name"), check.get("detail"))
            for check in report.get("checks", [])
            if not check.get("ok")
        ]
        case["detail"] = "fixture failed: " + "; ".join(failed[:4])
        return case
    stats, error = parse_stats(report.get("stderr", ""))
    if error is not None:
        case["detail"] = error
        return case
    case["stats"] = stats
    problems: list[str] = []
    if stats["host_buf_allocations"] != 0:
        problems.append("host_buf_allocations=%d (expected 0)" % stats["host_buf_allocations"])
    if stats["buf_copy_calls"] != 0:
        problems.append("buf_copy_calls=%d (expected 0)" % stats["buf_copy_calls"])
    if stats["buf_copy_bytes"] != 0:
        problems.append("buf_copy_bytes=%d (expected 0)" % stats["buf_copy_bytes"])
    if need_call and stats["direct_read_calls"] < 1:
        problems.append("direct_read_calls=%d (expected >= 1)" % stats["direct_read_calls"])
    if stats["direct_read_bytes"] < min_bytes:
        problems.append(
            "direct_read_bytes=%d (expected >= %d)" % (stats["direct_read_bytes"], min_bytes)
        )
    if problems:
        case["detail"] = "; ".join(problems)
        return case
    case["outcome"] = "pass"
    case["detail"] = "ok"
    return case


def run_host_runtime_tests(root: Path) -> dict:
    cargo = os.environ.get("CARGO", "cargo")
    env = dict(os.environ)
    env["PATH"] = str(Path.home() / ".cargo" / "bin") + os.pathsep + env.get("PATH", "")
    compiler = root / "compiler"
    proc = run_command(
        [cargo, "test", "-p", "themis-host-runtime", "--test", HOST_RUNTIME_TEST, "--", "--test-threads=1"],
        compiler,
        env,
    )
    output = ((proc.stdout or "") + (proc.stderr or "")).strip()
    tail = "\n".join(output.splitlines()[-12:])
    return {
        "test": HOST_RUNTIME_TEST,
        "outcome": "pass" if proc.returncode == 0 else "fail",
        "detail": tail[-1200:],
    }


def revision(root: Path) -> str | None:
    proc = run_command(["git", "rev-parse", "HEAD"], root, None)
    if proc.returncode != 0:
        return None
    text = proc.stdout.strip()
    return text or None


def render_markdown(result: dict) -> str:
    lines = [
        "# tests/zero-copy -- run results",
        "",
        "## Source state",
        "",
        "- Repository HEAD at the recorded run: `%s`." % (result.get("repository_head") or "unknown"),
        "- Standard-library artifact: `spec/stdlib/themis-stdlib.md`, version %s (parsed at run time)."
        % result.get("stdlib_spec_version", "?"),
        "- ABI artifact: `spec/abi/themis-abi-arm64.md`, version %s, %d host runtime symbols (parsed at run time)."
        % (result.get("abi_artifact_version", "?"), result.get("abi_symbol_count", 0)),
        "- Date: %s (Asia/Ho_Chi_Minh)." % result.get("date", "?"),
        "",
        "## Replay",
        "",
        "```",
        "python3 tests/zero-copy/run_zero_copy_suite.py",
        "```",
        "",
        "## Summary",
        "",
        "- Status: `%s`" % result["status"],
        "- Host-runtime zero-copy test target: `%s`" % result["host_runtime"]["outcome"],
        "- Fixture cases: total %d, passed %d, failed %d, error %d"
        % (
            result["summary"]["total"],
            result["summary"]["passed"],
            result["summary"]["failed"],
            result["summary"]["error"],
        ),
        "",
        "## Fixture cases",
        "",
        "| Fixture | Outcome | host_buf_allocations | buf_copy_calls | buf_copy_bytes | direct_read_calls | direct_read_bytes | Detail |",
        "|---|---|---:|---:|---:|---:|---:|---|",
    ]
    for case in result["cases"]:
        stats = case.get("stats") or {}
        lines.append(
            "| `%s` | %s | %s | %s | %s | %s | %s | %s |"
            % (
                case["fixture_id"],
                case["outcome"],
                stats.get("host_buf_allocations", "-"),
                stats.get("buf_copy_calls", "-"),
                stats.get("buf_copy_bytes", "-"),
                stats.get("direct_read_calls", "-"),
                stats.get("direct_read_bytes", "-"),
                case["detail"].replace("|", "\\|")[:160],
            )
        )
    lines.extend(["", "## Host-runtime zero-copy tests", "", "```", result["host_runtime"]["detail"], "```", ""])
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description="zero-copy host-read evidence runner (ABI 0.6.0)")
    parser.add_argument("--no-write", action="store_true", help="do not write RESULTS.json/RESULTS.md")
    parser.add_argument("--json", action="store_true", help="print the RESULTS.json document")
    args = parser.parse_args()

    root = repo_root()
    harness, harness_error = build_harness(root)
    spec_index, index_error = build_spec_index(root)
    if harness_error is not None or spec_index is None:
        error = harness_error or index_error
        result = {
            "schema": SCHEMA,
            "status": "error",
            "repository_head": revision(root),
            "error": error,
            "cases": [],
            "host_runtime": {"test": HOST_RUNTIME_TEST, "outcome": "error", "detail": ""},
            "summary": {"total": 0, "passed": 0, "failed": 0, "error": 0},
        }
        print(json.dumps(result, indent=2))
        return 1

    # Parse the spec and ABI versions/counts with the stdlib runner parsers.
    sys.path.insert(0, str(root / "tests" / "stdlib"))
    import run_stdlib_suite as stdlib_runner

    spec = stdlib_runner.parse_spec(root)
    abi = stdlib_runner.parse_abi(root)

    host_runtime = run_host_runtime_tests(root)
    cases: list[dict] = []
    for fixture_id, (min_bytes, need_call) in FIXTURE_CASES.items():
        cases.append(run_fixture(root, harness, spec_index, fixture_id, min_bytes, need_call))

    passed = sum(1 for case in cases if case["outcome"] == "pass")
    failed = sum(1 for case in cases if case["outcome"] == "fail")
    error = sum(1 for case in cases if case["outcome"] == "error")
    complete = host_runtime["outcome"] == "pass" and passed == len(cases) and len(cases) > 0
    result = {
        "schema": SCHEMA,
        "status": "complete" if complete else "incomplete",
        "repository_head": revision(root),
        "date": "2027-01-01",
        "stdlib_spec_version": spec["version"],
        "abi_artifact_version": abi.get("version", "0.6.0"),
        "abi_symbol_count": len(abi["symbols"]),
        "host_runtime": host_runtime,
        "cases": cases,
        "summary": {"total": len(cases), "passed": passed, "failed": failed, "error": error},
    }
    if not args.no_write:
        (root / "tests" / "zero-copy" / "RESULTS.json").write_text(
            json.dumps(result, indent=2, ensure_ascii=True) + "\n", encoding="utf-8"
        )
        (root / "tests" / "zero-copy" / "RESULTS.md").write_text(
            render_markdown(result), encoding="utf-8"
        )
    if args.json:
        print(json.dumps(result, indent=2))
    else:
        print(
            "zero-copy: status=%s host_runtime=%s cases=%d passed=%d failed=%d error=%d"
            % (
                result["status"],
                host_runtime["outcome"],
                len(cases),
                passed,
                failed,
                error,
            )
        )
        for case in cases:
            if case["outcome"] != "pass":
                print("  %s: %s %s" % (case["fixture_id"], case["outcome"], case["detail"]))
    return 0 if complete else 1


if __name__ == "__main__":
    raise SystemExit(main())
