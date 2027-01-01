#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/specialization (post-V1 trait specialization).

Builds the themis-typeck release binary (themis-check), then runs every
fixture under tests/specialization/cases/<name>/ twice and compares the JSON
check document against expected.json. Fixtures may be single-module or
multi-module (`*.themis` files are passed together as one build).

expected.json keys:
  ok        -- expected top-level `ok`
  codes     -- sorted diagnostic_codes
  selection -- optional map "trait for_type" -> impl identity expected in
               `impl_selection` (the full map must match when present)

Also writes a deterministic RESULTS.json next to this script: sorted keys,
fixture-name order, no timestamps, durations or absolute paths. A repeated run
on the same tree is byte-identical.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
from pathlib import Path


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent


def expected_schema_version(root: Path) -> str:
    path = root / "spec" / "diagnostics" / "registry.json"
    try:
        version = json.loads(path.read_text(encoding="utf-8"))["schema_version"]
    except (OSError, ValueError, KeyError) as exc:
        raise SystemExit("FAIL: cannot read schema_version from %s: %s" % (path, exc))
    if not isinstance(version, str) or not version:
        raise SystemExit("FAIL: invalid schema_version in %s" % path)
    return version


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    if home.exists():
        return str(home)
    return "cargo"


def build_check(root: Path) -> Path:
    manifest = root / "compiler" / "Cargo.toml"
    cmd = [
        find_cargo(),
        "build",
        "--release",
        "--manifest-path",
        str(manifest),
        "-p",
        "themis-typeck",
    ]
    proc = subprocess.run(cmd, cwd=str(root), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build of themis-typeck failed (rc=%d)" % proc.returncode)
    binary = root / "compiler" / "target" / "release" / "themis-check"
    if not binary.exists():
        raise SystemExit("FAIL: missing release binary %s" % binary)
    return binary


def list_cases(suite_dir: Path) -> list[Path]:
    cases_dir = suite_dir / "cases"
    if not cases_dir.is_dir():
        return []
    return sorted(
        case_dir
        for case_dir in cases_dir.iterdir()
        if case_dir.is_dir() and (case_dir / "expected.json").exists()
    )


def run_once(binary: Path, case_dir: Path) -> tuple[int, bytes, bytes]:
    sources = sorted(p.name for p in case_dir.glob("*.themis"))
    cmd = [str(binary), "--json", "--check"] + sources
    proc = subprocess.run(cmd, cwd=str(case_dir), capture_output=True)
    return proc.returncode, proc.stdout, proc.stderr


def selection_map(document: dict) -> dict[str, str]:
    out: dict[str, str] = {}
    for entry in document.get("impl_selection", []):
        key = "%s %s" % (entry["trait"], entry["for_type"])
        out[key] = entry["impl"]
    return out


def check_case(binary: Path, case_dir: Path, want_schema: str) -> tuple[list[str], dict]:
    failures: list[str] = []
    expected = json.loads((case_dir / "expected.json").read_text(encoding="utf-8"))
    expected_summary = {"ok": bool(expected["ok"]), "codes": sorted(expected["codes"])}
    if "selection" in expected:
        expected_summary["selection"] = expected["selection"]
    record = {
        "name": case_dir.name,
        "expected": expected_summary,
        "observed": None,
        "result": "FAIL",
        "failures": failures,
    }
    sources = sorted(p.name for p in case_dir.glob("*.themis"))
    if not sources:
        failures.append("no *.themis source file in fixture directory")
        return failures, record

    rc1, out1, err1 = run_once(binary, case_dir)
    rc2, out2, err2 = run_once(binary, case_dir)

    if out1 != out2:
        failures.append("stdout differs between run 1 and run 2 (non-deterministic)")
    if rc1 != rc2:
        failures.append("exit code differs between runs: %s vs %s" % (rc1, rc2))
    if err1 != err2:
        failures.append("stderr differs between runs")

    want_rc = 0 if expected["ok"] else 1
    if rc1 != want_rc:
        failures.append("exit code expected %d, got %d" % (want_rc, rc1))
    try:
        document = json.loads(out1.decode("utf-8"))
    except Exception as exc:  # noqa: BLE001
        failures.append(
            "stdout is not one JSON document: %s; stderr=%s"
            % (exc, err1.decode("utf-8", errors="replace").strip()[:400])
        )
        return failures, record

    if document.get("schema_version") != want_schema:
        failures.append(
            "schema_version expected %s, got %r" % (want_schema, document.get("schema_version"))
        )
    if document.get("ok") != expected["ok"]:
        failures.append("ok expected %r, got %r" % (expected["ok"], document.get("ok")))

    want_codes = sorted(expected["codes"])
    got_codes = document.get("diagnostic_codes", [])
    if got_codes != want_codes:
        failures.append("diagnostic_codes expected %s, got %s" % (want_codes, got_codes))

    if "selection" in expected:
        got_selection = selection_map(document)
        want_selection = expected["selection"]
        if got_selection != want_selection:
            failures.append(
                "selection expected %s, got %s" % (want_selection, got_selection)
            )

    record["observed"] = {
        "ok": document.get("ok"),
        "codes": sorted(document.get("diagnostic_codes", [])),
        "selection": selection_map(document),
    }
    record["result"] = "FAIL" if failures else "PASS"
    return failures, record


def write_results(suite_dir: Path, records: list[dict], passed: int, failed: int) -> None:
    """Write the deterministic machine-readable record for this suite."""
    payload = {
        "schema": "themis.specialization_suite_results.v1",
        "suite": "tests/specialization",
        "status": "pass" if failed == 0 else "fail",
        "total": len(records),
        "passed": passed,
        "failed": failed,
        "cases": records,
    }
    (suite_dir / "RESULTS.json").write_text(
        json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )


def main() -> int:
    root = repo_root()
    suite_dir = Path(__file__).resolve().parent
    want_schema = expected_schema_version(root)
    binary = build_check(root)
    cases = list_cases(suite_dir)
    if not cases:
        raise SystemExit("FAIL: no specialization fixtures found under %s/cases" % suite_dir)

    passed = 0
    failed = 0
    records: list[dict] = []
    for case_dir in cases:
        failures, record = check_case(binary, case_dir, want_schema)
        records.append(record)
        if failures:
            failed += 1
            print("FAIL %s" % case_dir.name)
            for failure in failures:
                print("  - %s" % failure)
        else:
            passed += 1
            print("PASS %s" % case_dir.name)

    write_results(suite_dir, records, passed, failed)
    print(
        "Specialization suite: %d passed, %d failed, %d total"
        % (passed, failed, len(cases))
    )
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
