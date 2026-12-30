#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Tracked grammar conformance runner for THEMIS-GRAMMAR-CONF-001 (C2).

Replay from the repository root:
    python3 tests/grammar/run_conformance.py

Builds compiler release binary `themis-parse`, runs the five suites of
spec/grammar/conformance.md (GX-CON-POS-01, GX-CON-NEG-01, GX-CON-AMB-01,
GX-CON-RT-01, GX-CON-CAN-01) over tests/grammar/cases/, prints a PASS/FAIL
table with counts and exits 0 only when every suite passes. Offline; ASCII.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
CASES = HERE / "cases"
MANIFEST = ROOT / "compiler" / "Cargo.toml"
DIAGNOSTICS = ROOT / "spec" / "grammar" / "diagnostics.md"
NAMING_RE = r"[a-z][a-z0-9]*(_[a-z0-9]+)*"


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    fallback = Path.home() / ".cargo" / "bin" / "cargo"
    if fallback.exists():
        return str(fallback)
    raise SystemExit("cargo not found on PATH or in ~/.cargo/bin")


def build_parser() -> Path:
    cargo = find_cargo()
    proc = subprocess.run(
        [cargo, "build", "--release", "--bin", "themis-parse",
         "--manifest-path", str(MANIFEST)],
        cwd=str(ROOT), capture_output=True, text=True, timeout=900,
    )
    if proc.returncode != 0:
        sys.stderr.write(proc.stdout + proc.stderr)
        raise SystemExit("cargo build failed")
    binary = ROOT / "compiler" / "target" / "release" / "themis-parse"
    if not binary.exists():
        raise SystemExit("themis-parse binary missing after build")
    return binary


def load_templates() -> set[str]:
    text = DIAGNOSTICS.read_text(encoding="utf-8")
    return set(re.findall(r"^\| (SYN-[A-Z0-9-]+) \|", text, re.MULTILINE))


def load_schema_version() -> str:
    path = ROOT / "spec" / "diagnostics" / "registry.json"
    try:
        version = json.loads(path.read_text(encoding="utf-8"))["schema_version"]
    except (OSError, ValueError, KeyError) as exc:
        raise SystemExit("schema_version unreadable from %s: %s" % (path, exc))
    if not isinstance(version, str) or not version:
        raise SystemExit("invalid schema_version in %s" % path)
    return version


def run_cli(binary: Path, path: Path) -> dict:
    proc = subprocess.run(
        [str(binary), "--json", "--canonical", str(path)],
        capture_output=True, text=True, timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError("themis-parse exit %d on %s: %s"
                           % (proc.returncode, path, proc.stderr.strip()))
    line = proc.stdout.strip().splitlines()
    if len(line) != 1:
        raise RuntimeError("expected one JSON line for %s" % path)
    return json.loads(line[0])


def span_valid(span: dict, rendered: str) -> bool:
    try:
        if not isinstance(span.get("file"), str) or not span["file"]:
            return False
        if span["start_byte"] > span["end_byte"]:
            return False
        if span["start_line"] < 1 or span["end_line"] < span["start_line"]:
            return False
        if span["start_col"] < 1 or span["end_col"] < 1:
            return False
        if (span["end_line"] == span["start_line"]
                and span["end_col"] < span["start_col"]):
            return False
    except (KeyError, TypeError):
        return False
    return ("line %d:%d:" % (span["start_line"], span["start_col"])) in rendered


def canonical_ok(text: str) -> list[str]:
    problems = []
    if not isinstance(text, str) or not text:
        return ["canonical text is missing"]
    if not text.isascii():
        problems.append("canonical text is not ASCII")
    if "\r" in text:
        problems.append("canonical text contains CR")
    if not text.endswith("\n") or text.endswith("\n\n"):
        problems.append("canonical text must end with exactly one LF")
    for number, line in enumerate(text.split("\n"), 1):
        if line != line.rstrip(" \t"):
            problems.append("trailing space on canonical line %d" % number)
    return problems


def symbol_identity(symbols: list[dict]) -> list[tuple]:
    return [(s.get("kind"), s.get("name"), s.get("parent")) for s in symbols]


def positive_inputs() -> list[Path]:
    paths = sorted(CASES.glob("positive/tasks/*/*.themis"))
    paths += sorted(CASES.glob("positive/samples/*.themis"))
    paths += sorted(CASES.glob("positive/naming/*.themis"))
    return paths


def suite_positive(binary: Path) -> tuple[bool, dict, list[str]]:
    inputs = positive_inputs()
    ok_count = 0
    failures = []
    for path in inputs:
        result = run_cli(binary, path)
        if (result["ok"] and result["diagnostics"] == []
                and len(result["symbols"]) > 0):
            ok_count += 1
        else:
            failures.append("%s: ok=%s diagnostics=%d"
                            % (path.relative_to(CASES), result["ok"],
                               len(result["diagnostics"])))
    passed = ok_count == len(inputs) and len(inputs) >= 120
    return passed, {"inputs": len(inputs), "parsed_ok": ok_count}, failures


def suite_negative(binary: Path, templates: set[str],
                   schema_version: str) -> tuple[bool, dict, list[str], list[str]]:
    reject_groups = [
        ("malformed", sorted(CASES.glob("negative/malformed/*.themis"))),
        ("seeded", sorted(CASES.glob("negative/seeded/*.themis"))),
        ("rejects", sorted(CASES.glob("negative/rejects/*.themis"))),
        ("escapes", sorted(CASES.glob("negative/escapes/*.themis"))),
    ]
    failures = []
    codes: set[str] = set()
    counts = {}
    total_rejected = 0
    total_inputs = 0
    for group, paths in reject_groups:
        rejected = 0
        for path in paths:
            result = run_cli(binary, path)
            total_inputs += 1
            if result["ok"] or not result["diagnostics"]:
                failures.append("%s/%s: expected rejection, got ok=%s"
                                % (group, path.name, result["ok"]))
                continue
            good = True
            for diag in result["diagnostics"]:
                code = diag.get("code", "")
                codes.add(code)
                if code not in templates:
                    good = False
                    failures.append("%s/%s: code %r not in diagnostics.md"
                                    % (group, path.name, code))
                if diag.get("schema_version") != schema_version \
                        or diag.get("severity") != "error" \
                        or diag.get("category") != "syntax":
                    good = False
                    failures.append("%s/%s: bad diagnostic envelope"
                                    % (group, path.name))
                if not diag.get("expected") or not diag.get("actual") \
                        or not diag.get("rendered"):
                    good = False
                    failures.append("%s/%s: empty expected/actual/rendered"
                                    % (group, path.name))
                if not span_valid(diag.get("span", {}), diag.get("rendered", "")):
                    good = False
                    failures.append("%s/%s: invalid span"
                                    % (group, path.name))
            if good:
                rejected += 1
                total_rejected += 1
        counts[group] = {"inputs": len(paths), "rejected": rejected}

    baselines = sorted(CASES.glob("negative/seeded_baseline/*.themis"))
    baseline_ok = 0
    for path in baselines:
        result = run_cli(binary, path)
        if result["ok"] and result["diagnostics"] == []:
            baseline_ok += 1
        else:
            failures.append("seeded_baseline/%s: expected valid baseline to parse"
                            % path.name)

    canonical_ok_count = 0
    for path in sorted(CASES.glob("positive/naming/*.themis")):
        name = path.stem[len("canonical_"):]
        result = run_cli(binary, path)
        if re.fullmatch(NAMING_RE, name) and result["ok"]:
            canonical_ok_count += 1
        else:
            failures.append("naming/%s: canonical name must be policy-valid and parse"
                            % path.name)
    flagged = 0
    for path in sorted(CASES.glob("negative/naming/*.themis")):
        name = path.stem[len("noncanonical_"):]
        result = run_cli(binary, path)
        # DR-LDS-O02: the lexical IDENT terminal keeps [A-Za-z][A-Za-z0-9_]*
        # and does not reject non-canonical names; the naming policy flags them.
        if not re.fullmatch(NAMING_RE, name) and result["ok"]:
            flagged += 1
        else:
            failures.append("negative/naming/%s: expected policy-flagged but lexically accepted"
                            % path.name)

    passed = (total_rejected == total_inputs and total_inputs >= 96
              and len(codes) > 0)
    stats = {
        "inputs": total_inputs,
        "rejected": total_rejected,
        "groups": counts,
        "codes_covered": sorted(codes),
        "seeded_baseline_ok": baseline_ok,
        "seeded_baseline_total": len(baselines),
        "naming_canonical_ok": canonical_ok_count,
        "naming_noncanonical_flagged": flagged,
    }
    return passed, stats, failures, sorted(codes)


def suite_ambiguity(binary: Path) -> tuple[bool, dict, list[str]]:
    paths = sorted(CASES.glob("ambiguity/*.themis"))
    failures = []
    clean = 0
    for path in paths:
        first = run_cli(binary, path)
        second = run_cli(binary, path)
        if (first["ok"] and first["diagnostics"] == []
                and first["canonical"] == second["canonical"]
                and first["symbols"] == second["symbols"]
                and "canonical" in first):
            clean += 1
        else:
            failures.append("ambiguity/%s: not a deterministic single parse"
                            % path.name)
    passed = clean == len(paths) and len(paths) >= 2
    return passed, {"probes": len(paths), "clean": clean}, failures


def suite_roundtrip(binary: Path) -> tuple[bool, dict, list[str]]:
    inputs = positive_inputs()
    ok_count = 0
    failures = []
    tmp = Path(tempfile.mkdtemp(prefix="themis-rt-"))
    try:
        for path in inputs:
            first = run_cli(binary, path)
            canonical = first.get("canonical")
            if not first["ok"] or not isinstance(canonical, str):
                failures.append("%s: parse failed before round trip"
                                % path.relative_to(CASES))
                continue
            round_path = tmp / "round.themis"
            round_path.write_text(canonical, encoding="ascii")
            second = run_cli(binary, round_path)
            if not second["ok"] or second["diagnostics"] != []:
                failures.append("%s: canonical text failed to re-parse"
                                % path.relative_to(CASES))
                continue
            if second["canonical"] != canonical:
                failures.append("%s: canonical text not idempotent"
                                % path.relative_to(CASES))
                continue
            if symbol_identity(first["symbols"]) != symbol_identity(second["symbols"]):
                failures.append("%s: symbol identity changed across round trip"
                                % path.relative_to(CASES))
                continue
            ok_count += 1
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    passed = ok_count == len(inputs) and len(inputs) >= 120
    return passed, {"inputs": len(inputs), "roundtrip_ok": ok_count}, failures


def suite_canonical(binary: Path) -> tuple[bool, dict, list[str]]:
    inputs = positive_inputs()
    ok_count = 0
    failures = []
    tmp = Path(tempfile.mkdtemp(prefix="themis-can-"))
    try:
        for path in inputs:
            first = run_cli(binary, path)
            second = run_cli(binary, path)
            canonical = first.get("canonical")
            if not first["ok"]:
                failures.append("%s: parse failed" % path.relative_to(CASES))
                continue
            if first["canonical"] != second["canonical"] \
                    or first["symbols"] != second["symbols"]:
                failures.append("%s: two parses differ" % path.relative_to(CASES))
                continue
            problems = canonical_ok(canonical)
            if problems:
                failures.extend("%s: %s" % (path.relative_to(CASES), p)
                                for p in problems)
                continue
            canon_path = tmp / "canon.themis"
            canon_path.write_text(canonical, encoding="ascii")
            again = run_cli(binary, canon_path)
            if not again["ok"] or again["canonical"] != canonical:
                failures.append("%s: canonical text not idempotent"
                                % path.relative_to(CASES))
                continue
            ok_count += 1
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    passed = ok_count == len(inputs) and len(inputs) >= 120
    return passed, {"inputs": len(inputs), "deterministic_ok": ok_count}, failures


def main() -> int:
    if not CASES.exists():
        raise SystemExit("tests/grammar/cases missing; run tests/grammar/make_cases.py")
    binary = build_parser()
    templates = load_templates()
    schema_version = load_schema_version()

    rows = []
    all_failures: list[str] = []

    passed, stats, failures = suite_positive(binary)
    rows.append(("GX-CON-POS-01", "PASS" if passed else "FAIL",
                 "inputs=%d parsed_ok=%d" % (stats["inputs"], stats["parsed_ok"])))
    all_failures += failures

    passed, stats, failures, codes = suite_negative(binary, templates, schema_version)
    rows.append(("GX-CON-NEG-01", "PASS" if passed else "FAIL",
                 "inputs=%d rejected=%d codes=%d/%d" % (
                     stats["inputs"], stats["rejected"], len(codes), len(templates))))
    all_failures += failures
    negative_stats = stats
    print("negative groups: " + ", ".join(
        "%s %d/%d" % (k, v["rejected"], v["inputs"])
        for k, v in negative_stats["groups"].items()))
    print("negative codes: %s" % " ".join(codes))
    print("negative extras: seeded_baseline_ok=%d/%d naming_canonical_ok=%d naming_noncanonical_flagged=%d"
          % (negative_stats["seeded_baseline_ok"],
             negative_stats["seeded_baseline_total"],
             negative_stats["naming_canonical_ok"],
             negative_stats["naming_noncanonical_flagged"]))

    passed, stats, failures = suite_ambiguity(binary)
    rows.append(("GX-CON-AMB-01", "PASS" if passed else "FAIL",
                 "probes=%d clean=%d" % (stats["probes"], stats["clean"])))
    all_failures += failures

    passed, stats, failures = suite_roundtrip(binary)
    rows.append(("GX-CON-RT-01", "PASS" if passed else "FAIL",
                 "inputs=%d roundtrip_ok=%d" % (stats["inputs"], stats["roundtrip_ok"])))
    all_failures += failures

    passed, stats, failures = suite_canonical(binary)
    rows.append(("GX-CON-CAN-01", "PASS" if passed else "FAIL",
                 "inputs=%d deterministic_ok=%d" % (stats["inputs"], stats["deterministic_ok"])))
    all_failures += failures

    print()
    print("%-16s %-5s %s" % ("SUITE", "RESULT", "COUNTS"))
    for suite, status, counts in rows:
        print("%-16s %-5s %s" % (suite, status, counts))
    print()
    if all_failures:
        print("FAILURES (%d):" % len(all_failures))
        for failure in all_failures[:50]:
            print("  " + failure)
        return 1
    if any(status != "PASS" for _, status, _ in rows):
        return 1
    print("ALL 5 SUITES PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
