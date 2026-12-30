#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/type (WP-04 VT-06, VT-07, VT-08).

Builds the themis-typeck release binary (themis-check), then runs every
fixture under tests/type/<group>/<name>/ twice and compares the JSON check
document against expected.json.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

GROUPS = ("positive", "negative", "coherence", "budget", "mono")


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


def list_fixtures(type_dir: Path) -> list[tuple[str, Path]]:
    fixtures: list[tuple[str, Path]] = []
    for group_dir in sorted(p for p in type_dir.iterdir() if p.is_dir()):
        group = group_dir.name
        for case_dir in sorted(p for p in group_dir.iterdir() if p.is_dir()):
            if (case_dir / "expected.json").exists():
                fixtures.append((group, case_dir))
    order = {name: index for index, name in enumerate(GROUPS)}
    fixtures.sort(key=lambda item: (order.get(item[0], len(order)), item[0], item[1].name))
    return fixtures


def run_once(binary: Path, case_dir: Path) -> tuple[int, bytes, bytes]:
    sources = sorted(p.name for p in case_dir.glob("*.themis"))
    cmd = [str(binary), "--json", "--check"]
    if (case_dir / "profile.json").exists():
        cmd += ["--profile", "profile.json"]
    cmd += sources
    proc = subprocess.run(cmd, cwd=str(case_dir), capture_output=True)
    return proc.returncode, proc.stdout, proc.stderr


def check_fixture(binary: Path, case_dir: Path, want_schema: str) -> list[str]:
    failures: list[str] = []
    expected = json.loads((case_dir / "expected.json").read_text(encoding="utf-8"))
    sources = sorted(p.name for p in case_dir.glob("*.themis"))
    if not sources:
        return ["no *.themis source file in fixture directory"]

    rc1, out1, err1 = run_once(binary, case_dir)
    rc2, out2, err2 = run_once(binary, case_dir)

    if out1 != out2:
        failures.append("stdout differs between run 1 and run 2 (non-deterministic)")
        failures.append("run1: %s" % out1.decode("utf-8", errors="replace").strip()[:400])
        failures.append("run2: %s" % out2.decode("utf-8", errors="replace").strip()[:400])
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
        failures.append("stdout is not one JSON document: %s; stderr=%s" % (
            exc,
            err1.decode("utf-8", errors="replace").strip()[:400],
        ))
        return failures

    if document.get("schema_version") != want_schema:
        failures.append(
            "schema_version expected %s, got %r" % (want_schema, document.get("schema_version"))
        )
    if document.get("ok") != expected["ok"]:
        failures.append("ok expected %r, got %r" % (expected["ok"], document.get("ok")))

    expected_codes = sorted(expected["codes"])
    doc_codes = document.get("diagnostic_codes", [])
    if doc_codes != expected_codes:
        failures.append("diagnostic_codes expected %s, got %s" % (expected_codes, doc_codes))

    if "selection" in expected:
        doc_map = {}
        for entry in document.get("impl_selection", []):
            key = "%s %s" % (entry["trait"], entry["for_type"])
            doc_map[key] = entry["impl"]
        for key, value in expected["selection"].items():
            if doc_map.get(key) != value:
                failures.append(
                    "selection[%r] expected %r, got %r (document entries: %s)"
                    % (key, value, doc_map.get(key), doc_map)
                )

    if "specializations" in expected:
        doc_specs = sorted(entry["identity"] for entry in document.get("specializations", []))
        want_specs = sorted(expected["specializations"])
        if doc_specs != want_specs:
            failures.append(
                "specializations expected %s, got %s" % (want_specs, doc_specs)
            )

    return failures


def main() -> int:
    root = repo_root()
    type_dir = Path(__file__).resolve().parent
    binary = build_check(root)
    want_schema = expected_schema_version(root)
    fixtures = list_fixtures(type_dir)
    if not fixtures:
        print("FAIL: no fixtures found under %s" % type_dir)
        return 1

    counts: dict[str, int] = {}
    passed = 0
    failed: list[tuple[str, str, list[str]]] = []
    for group, case_dir in fixtures:
        counts[group] = counts.get(group, 0) + 1
        problems = check_fixture(binary, case_dir, want_schema)
        if problems:
            failed.append((group, case_dir.name, problems))
        else:
            passed += 1

    print("group summary:")
    for group in sorted(counts, key=lambda g: (GROUPS.index(g) if g in GROUPS else 99, g)):
        group_failed = sum(1 for g, _, _ in failed if g == group)
        print(
            "  %-10s %3d fixtures  %3d pass  %3d fail"
            % (group, counts[group], counts[group] - group_failed, group_failed)
        )

    if failed:
        for group, name, problems in failed:
            print("FAIL %s/%s" % (group, name))
            for problem in problems:
                print("  - %s" % problem)
        print("FAILED %d of %d fixtures" % (len(failed), len(fixtures)))
        return 1

    print("ALL %d FIXTURES PASS" % passed)
    return 0


if __name__ == "__main__":
    sys.exit(main())
