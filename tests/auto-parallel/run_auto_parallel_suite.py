#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for automatic-parallelization Stage A analysis.

Runs the released `themis-parallel-analyze` binary over tracked TIR fixtures
under `tests/auto-parallel/fixtures/` and compares each canonical report with
its golden `expected.json`. It also checks determinism, canonical JSON, the
`--out`, `--min-cost`, `--version` and invalid-input surfaces, and asserts the
semantic do-not-parallelize reasons for every negative fixture.

This suite does not run or enable automatic parallelization Stage B. The
analyzer emits a report only; no tasks are spawned and no TIR/code is changed.

Python 3 standard library only. Exits 0 only when every fixture and CLI check
passes.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
FIX = HERE / "fixtures"
REPORT_SCHEMA = "themis.auto_parallel_report.v1"
REPORT_KIND = "auto_parallel_analysis"
ANALYZER = ROOT / "compiler" / "target" / "release" / "themis-parallel-analyze"

# Semantic expectations beyond the golden report. Region/function ids are part
# of the report contract; reason codes are the stable do-not-parallelize codes.
SEMANTICS = {
    "pure_lets": {
        "candidates": ["region.f2.b0.lets.0"],
        "candidate_kinds": {"region.f2.b0.lets.0": "independent_let_rhs"},
        "not_pure_functions": [],
        "rejected": {},
        "required_facts": {
            "region.f2.b0.lets.0": [
                "independent_let_rhs",
                "independence_disjoint_ssa_slices",
                "cost_threshold_met",
                "call_closure_pure_total",
            ]
        },
    },
    "pure_call_args": {
        "candidates": ["region.f2.b0.call.v4"],
        "candidate_kinds": {"region.f2.b0.call.v4": "call_arguments"},
        "not_pure_functions": [],
        "rejected": {},
        "required_facts": {
            "region.f2.b0.call.v4": [
                "independent_call_arguments",
                "independence_disjoint_ssa_slices",
                "cost_threshold_met",
                "call_target_pure_total",
                "call_closure_pure_total",
            ]
        },
    },
    "pure_const_arithmetic": {
        "candidates": ["region.f1.b0.lets.0"],
        "candidate_kinds": {"region.f1.b0.lets.0": "independent_let_rhs"},
        "not_pure_functions": [],
        "rejected": {},
        "required_facts": {
            "region.f1.b0.lets.0": [
                "checked_arithmetic_proven_safe_by_constants",
                "runtime_checks_proven_safe",
            ]
        },
        "required_checks": ["rc.f0.b0.1"],
    },
    "pure_float_arithmetic": {
        "candidates": ["region.f1.b0.lets.0"],
        "candidate_kinds": {"region.f1.b0.lets.0": "independent_let_rhs"},
        "not_pure_functions": [],
        "rejected": {},
        "required_facts": {
            "region.f1.b0.lets.0": ["f64_arithmetic_total_without_runtime_check"]
        },
    },
    "effects_memory_mutate": {
        "candidates": [],
        "candidate_kinds": {},
        "not_pure_functions": ["f0", "f1"],
        "function_reasons": {
            "f0": ["declared_effects"],
            "f1": ["declared_effects", "effectful_callee"],
        },
        "rejected": {"region.f1.b0.lets.0": ["declared_effects", "effectful_callee"]},
    },
    "checked_arithmetic_trap": {
        "candidates": [],
        "candidate_kinds": {},
        "not_pure_functions": ["f0", "f1"],
        "function_reasons": {
            "f0": ["checked_arithmetic_potential_trap"],
            "f1": ["checked_arithmetic_potential_trap", "call_to_non_pure_total_callee"],
        },
        "rejected": {
            "region.f1.b0.lets.0": ["checked_arithmetic_potential_trap"]
        },
        "unproven_checks": ["rc.f0.b0.1"],
    },
    "loop_not_bounded": {
        "candidates": [],
        "candidate_kinds": {},
        "not_pure_functions": ["f0"],
        "function_reasons": {"f0": ["loop_or_back_edge"]},
        "rejected": {},
    },
    "recursion_factorial": {
        "candidates": [],
        "candidate_kinds": {},
        "not_pure_functions": ["f0", "f1"],
        "function_reasons": {
            "f0": ["recursion", "runtime_check_not_proven"],
            "f1": ["recursion", "call_to_non_pure_total_callee"],
        },
        "rejected": {"region.f1.b0.lets.0": ["recursion"]},
        "recursive_functions": ["f0"],
    },
    "structured_tasks": {
        "candidates": [],
        "candidate_kinds": {},
        "not_pure_functions": ["f0"],
        "function_reasons": {
            "f0": ["structured_task_or_scope", "declared_effects"]
        },
        "rejected": {},
    },
    "dependent_let_pair": {
        "candidates": [],
        "candidate_kinds": {},
        "not_pure_functions": [],
        "rejected": {"region.f1.b0.lets.0": ["dependent_let_rhs"]},
    },
    "below_threshold": {
        "candidates": [],
        "candidate_kinds": {},
        "not_pure_functions": [],
        "rejected": {"region.f0.b0.lets.0": ["below_cost_threshold"]},
    },
}


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    return str(home) if home.exists() else "cargo"


def run(cmd, cwd: Path | None = None):
    proc = subprocess.run(
        [str(part) for part in cmd],
        cwd=str(cwd) if cwd else None,
        capture_output=True,
    )
    return proc.returncode, proc.stdout, proc.stderr


def text(data: bytes) -> str:
    return data.decode("utf-8", errors="replace")


def jcs_bytes(value) -> bytes:
    return json.dumps(
        value, sort_keys=True, separators=(",", ":"), ensure_ascii=False
    ).encode("utf-8")


def build_binary() -> Path:
    command = [
        find_cargo(),
        "build",
        "--release",
        "--manifest-path",
        str(ROOT / "compiler" / "Cargo.toml"),
        "-p",
        "themis-tir-opt",
        "--bin",
        "themis-parallel-analyze",
    ]
    code, out, err = run(command, cwd=ROOT)
    if code != 0:
        sys.stdout.write(text(out))
        sys.stderr.write(text(err))
        raise SystemExit("FAIL: cargo build of themis-parallel-analyze failed")
    if not ANALYZER.exists():
        raise SystemExit("FAIL: missing release binary %s" % ANALYZER)
    return ANALYZER


def analyze(binary: Path, fixture_dir: Path, min_cost: int | None = None,
            out: Path | None = None):
    command = [binary, fixture_dir / "input.tir.json"]
    if min_cost is not None:
        command += ["--min-cost", str(min_cost)]
    if out is not None:
        command += ["--out", str(out)]
    return run(command, cwd=ROOT)


def check_report_invariants(report, fixture_name: str, problems: list[str]) -> None:
    if report.get("schema_version") != REPORT_SCHEMA:
        problems.append("schema_version is %r" % report.get("schema_version"))
    if report.get("record_kind") != REPORT_KIND:
        problems.append("record_kind is %r" % report.get("record_kind"))
    analysis = report.get("analysis", {})
    if analysis.get("stage") != "A":
        problems.append("analysis.stage is %r" % analysis.get("stage"))
    if analysis.get("auto_spawn") is not False:
        problems.append("analysis.auto_spawn must be false")
    if analysis.get("codegen_enabled") is not False:
        problems.append("analysis.codegen_enabled must be false")
    if analysis.get("pass_id") != "themis-tir-opt-auto-parallel":
        problems.append("unexpected pass_id")
    if analysis.get("pass_version") != "0.1.0":
        problems.append("unexpected pass_version")
    candidates = report.get("candidates", [])
    dnp = report.get("do_not_parallelize", [])
    functions = report.get("functions", [])
    summary = report.get("summary", {})
    expected_summary = {
        "functions": len(functions),
        "candidate_regions": len(candidates),
        "rejected_regions": sum(1 for entry in dnp if entry.get("scope") == "region"),
        "do_not_parallelize_entries": len(dnp),
        "pure_total_functions": sum(1 for fn in functions if fn.get("pure_total")),
        "not_pure_total_functions": sum(
            1 for fn in functions if not fn.get("pure_total")
        ),
    }
    if summary != expected_summary:
        problems.append("summary %r != %r" % (summary, expected_summary))
    function_by_id = {fn["function_id"]: fn for fn in functions}
    candidate_ids = [candidate["region_id"] for candidate in candidates]
    rejected_ids = [
        entry["region_id"] for entry in dnp if entry.get("scope") == "region"
    ]
    for candidate in candidates:
        if candidate.get("region_kind") not in (
            "independent_let_rhs",
            "call_arguments",
        ):
            problems.append("unknown candidate kind %r" % candidate.get("region_kind"))
        proof = candidate.get("proof", {})
        for key in ("effects", "pure", "total", "non_trapping", "facts"):
            if key not in proof:
                problems.append("candidate %s lacks proof.%s" % (candidate["region_id"], key))
        if proof.get("effects") != "none":
            problems.append("candidate proof effects must be none")
        if proof.get("pure") is not True or proof.get("total") is not True or proof.get("non_trapping") is not True:
            problems.append("candidate proof must establish pure/total/non_trapping")
        if not proof.get("facts"):
            problems.append("candidate %s has no proof facts" % candidate["region_id"])
        if "reasons" in candidate:
            problems.append("candidate %s must not carry reasons" % candidate["region_id"])
        if candidate.get("cost", {}).get("meets_threshold") is not True:
            problems.append("candidate cost must meet threshold")
        credentials = [
            fact.get("code") for fact in proof.get("facts", [])
        ]
        if "cost_threshold_met" not in credentials:
            problems.append("candidate proof lacks cost_threshold_met")
        if not any(
            code in credentials
            for code in ("independent_let_rhs", "independent_call_arguments")
        ):
            problems.append("candidate proof lacks independent region fact")
        if "independence_disjoint_ssa_slices" not in credentials:
            problems.append("candidate proof lacks disjoint-slice fact")
    for entry in dnp:
        if not entry.get("reasons"):
            problems.append("do_not_parallelize entry has no reasons")
        if entry.get("scope") == "function":
            function = function_by_id.get(entry.get("function_id"))
            if function is None:
                problems.append("function entry references unknown function")
            elif function.get("pure_total") is not False:
                problems.append("function entry for pure_total function")
            elif function.get("reasons") != entry.get("reasons"):
                problems.append("function reasons differ between functions[] and do_not_parallelize")
        elif entry.get("scope") == "region":
            function = function_by_id.get(entry.get("function_id"))
            if function is None or entry["region_id"] not in function.get("rejected_regions", []):
                problems.append("region entry not referenced by its function rejected_regions")
        else:
            problems.append("unknown do_not_parallelize scope %r" % entry.get("scope"))
    for function in functions:
        reasons = function.get("reasons", [])
        if function.get("pure_total") is True and reasons:
            problems.append("pure_total function %s has reasons" % function["function_id"])
        if function.get("pure_total") is False and not reasons:
            problems.append("non-pure_total function %s has no reasons" % function["function_id"])
        for candidate_id in function.get("candidate_regions", []):
            if candidate_id not in candidate_ids:
                problems.append("function references missing candidate %s" % candidate_id)
        for rejected_id in function.get("rejected_regions", []):
            if rejected_id not in rejected_ids:
                problems.append("function references missing rejected region %s" % rejected_id)
    # No host path may leak into the report.
    serialized = jcs_bytes(report).decode("utf-8", errors="replace")
    for needle in (str(ROOT), str(FIX), "/" + "Users/", "/tmp/"):
        if needle and needle in serialized:
            problems.append("report leaks host path %r" % needle)
    if fixture_name not in SEMANTICS:
        problems.append("no semantic expectation registered for fixture")


def check_semantics(report, fixture_name: str, problems: list[str]) -> None:
    want = SEMANTICS[fixture_name]
    candidates = report.get("candidates", [])
    got_ids = [candidate["region_id"] for candidate in candidates]
    if got_ids != want["candidates"]:
        problems.append("candidate ids %r != %r" % (got_ids, want["candidates"]))
    for candidate in candidates:
        expected_kind = want["candidate_kinds"].get(candidate["region_id"])
        if expected_kind is not None and candidate.get("region_kind") != expected_kind:
            problems.append(
                "%s kind %r != %r"
                % (candidate["region_id"], candidate.get("region_kind"), expected_kind)
            )
        required = want.get("required_facts", {}).get(candidate["region_id"], [])
        got_facts = {fact["code"] for fact in candidate["proof"]["facts"]}
        for fact in required:
            if fact not in got_facts:
                problems.append(
                    "candidate %s proof lacks fact %s" % (candidate["region_id"], fact)
                )
        for check_id in want.get("required_checks", []):
            if check_id not in candidate["proof"].get("runtime_checks_proven_safe", []):
                problems.append(
                    "candidate %s proof lacks proven check %s"
                    % (candidate["region_id"], check_id)
                )
    functions = {fn["function_id"]: fn for fn in report.get("functions", [])}
    got_not_pure = sorted(
        function_id for function_id, fn in functions.items() if not fn["pure_total"]
    )
    if got_not_pure != sorted(want["not_pure_functions"]):
        problems.append("non-pure functions %r != %r" % (got_not_pure, want["not_pure_functions"]))
    for function_id, required_codes in want.get("function_reasons", {}).items():
        fn = functions.get(function_id)
        if fn is None:
            problems.append("missing function %s" % function_id)
            continue
        got_codes = {reason["code"] for reason in fn.get("reasons", [])}
        for code in required_codes:
            if code not in got_codes:
                problems.append("function %s reasons lack %s" % (function_id, code))
    for function_id in want.get("recursive_functions", []):
        if not functions.get(function_id, {}).get("recursive"):
            problems.append("function %s must be marked recursive" % function_id)
    rejected: dict[str, set[str]] = {}
    for entry in report.get("do_not_parallelize", []):
        if entry.get("scope") == "region":
            rejected[entry["region_id"]] = {
                reason["code"] for reason in entry.get("reasons", [])
            }
    if sorted(rejected) != sorted(want["rejected"]):
        problems.append("rejected regions %r != %r" % (sorted(rejected), sorted(want["rejected"])))
    for region_id, required_codes in want["rejected"].items():
        got_codes = rejected.get(region_id, set())
        for code in required_codes:
            if code not in got_codes:
                problems.append("rejected region %s reasons lack %s" % (region_id, code))
    unproven = want.get("unproven_checks", [])
    if unproven:
        by_id = {}
        for fn in functions.values():
            for check in fn.get("checks", []):
                by_id[check["check_id"]] = check
        for check_id in unproven:
            check = by_id.get(check_id)
            if check is None or check.get("status") != "unproven":
                problems.append("check %s must be present and unproven" % check_id)


def run_fixtures(binary: Path, tmpdir: Path, update_expected: bool = False):
    results = []
    fixture_dirs = sorted(
        path for path in FIX.iterdir()
        if path.is_dir() and (path / "input.tir.json").exists()
    )
    for fixture_dir in fixture_dirs:
        name = fixture_dir.name
        problems: list[str] = []
        expected_path = fixture_dir / "expected.json"
        if not expected_path.exists():
            problems.append("missing expected.json")
            results.append((name, problems, "no expected report"))
            continue
        if expected_path.exists():
            expected = json.loads(expected_path.read_text(encoding="utf-8"))
            min_cost = expected.get("options", {}).get("min_cost", 4)
        else:
            expected = None
            min_cost = 4
        code, stdout, stderr = analyze(binary, fixture_dir, min_cost)
        if code != 0:
            problems.append("exit %d: %s" % (code, text(stderr)[:400]))
            results.append((name, problems, "analyzer failed"))
            continue
        if stderr:
            problems.append("unexpected stderr: %r" % text(stderr)[:200])
        if not stdout.endswith(b"\n") or stdout.count(b"\n") != 1:
            problems.append("stdout must be one canonical JSON line with a newline")
        stripped = stdout.rstrip(b"\n")
        try:
            report = json.loads(stripped)
        except Exception as exc:  # noqa: BLE001
            problems.append("stdout is not JSON: %s" % exc)
            results.append((name, problems, "invalid report JSON"))
            continue
        if jcs_bytes(report) != stripped:
            problems.append("stdout is not canonical JCS JSON")
        if update_expected:
            expected_path.write_text(
                json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8"
            )
            expected = report
        if report != expected:
            problems.append("report differs from expected.json")
        check_report_invariants(report, name, problems)
        check_semantics(report, name, problems)
        # Repeated run must be byte-identical.
        code2, stdout2, _ = analyze(binary, fixture_dir, min_cost)
        if code2 != 0 or stdout2 != stdout:
            problems.append("repeated run is not byte-identical")
        # --out writes the same canonical bytes without the stdout newline.
        out_file = tmpdir / ("%s.report.json" % name)
        code3, stdout3, stderr3 = analyze(binary, fixture_dir, min_cost, out=out_file)
        if code3 != 0:
            problems.append("--out run failed: %s" % text(stderr3)[:200])
        elif not out_file.exists() or out_file.read_bytes() != stripped:
            problems.append("--out bytes differ from stdout without trailing newline")
        elif stdout3 != stdout:
            problems.append("--out run stdout differs")
        summary = report.get("summary", {})
        detail = (
            "candidates=%d rejected=%d not_pure=%d"
            % (
                summary.get("candidate_regions", 0),
                summary.get("rejected_regions", 0),
                summary.get("not_pure_total_functions", 0),
            )
        )
        results.append((name, problems, detail))
    return results


def run_cli_checks(binary: Path, tmpdir: Path):
    checks: list[tuple[str, list[str]]] = []

    def record(name: str, problems: list[str], detail: str):
        checks.append((name, problems, detail))

    # --version
    code, stdout, stderr = run([binary, "--version"], cwd=ROOT)
    problems = []
    if code != 0 or text(stdout).strip() != "themis-parallel-analyze 0.1.0":
        problems.append("version output %r exit %d" % (text(stdout), code))
    record("version", problems, text(stdout).strip())

    # Threshold can disable a would-be candidate (heuristic may disable).
    code, stdout, stderr = analyze(binary, FIX / "pure_lets", 100)
    problems = []
    if code != 0:
        problems.append("exit %d: %s" % (code, text(stderr)[:200]))
    else:
        report = json.loads(stdout)
        if report["summary"]["candidate_regions"] != 0:
            problems.append("min-cost 100 still produced a candidate")
        region_ids = [
            entry["region_id"]
            for entry in report["do_not_parallelize"]
            if entry.get("scope") == "region"
        ]
        if region_ids != ["region.f2.b0.lets.0"]:
            problems.append("unexpected rejected regions %r" % region_ids)
        codes = {
            reason["code"]
            for entry in report["do_not_parallelize"]
            if entry.get("scope") == "region"
            for reason in entry["reasons"]
        }
        if "below_cost_threshold" not in codes:
            problems.append("missing below_cost_threshold reason")
        if report["options"]["min_cost"] != 100:
            problems.append("options.min_cost not recorded")
    record("min_cost_disables", problems, "pure_lets --min-cost 100 -> 0 candidates, below_cost_threshold")

    # Threshold can enable a trivial pure-total pair (heuristic only).
    code, stdout, stderr = analyze(binary, FIX / "below_threshold", 1)
    problems = []
    if code != 0:
        problems.append("exit %d: %s" % (code, text(stderr)[:200]))
    else:
        report = json.loads(stdout)
        if report["summary"]["candidate_regions"] != 1:
            problems.append("min-cost 1 did not produce a candidate")
        elif report["candidates"][0]["region_id"] != "region.f0.b0.lets.0":
            problems.append("unexpected candidate id")
        elif report["candidates"][0]["cost"] != {
            "meets_threshold": True, "threshold": 1, "units": 6
        }:
            problems.append("unexpected cost %r" % report["candidates"][0]["cost"])
        if report["do_not_parallelize"]:
            problems.append("unexpected do_not_parallelize entries")
    record("min_cost_enables", problems, "below_threshold --min-cost 1 -> 1 candidate (6 units)")

    # Invalid input surfaces fail closed.
    invalid = tmpdir / "invalid.tir.json"
    invalid.write_text('{"bad":1}', encoding="ascii")
    code, stdout, stderr = run([binary, invalid], cwd=ROOT)
    problems = []
    if code == 0:
        problems.append("structurally invalid TIR must fail")
    if "invalid TIR document" not in text(stderr):
        problems.append("stderr lacks invalid TIR document: %r" % text(stderr)[:200])
    if stdout:
        problems.append("invalid TIR must not write a report to stdout")
    record("invalid_tir_document", problems, "exit %d, %s" % (code, text(stderr).strip().splitlines()[0][:90]))

    malformed = tmpdir / "malformed.tir.json"
    malformed.write_text("{not json", encoding="ascii")
    code, stdout, stderr = run([binary, malformed], cwd=ROOT)
    problems = []
    if code == 0:
        problems.append("malformed JSON must fail")
    if "invalid TIR JSON" not in text(stderr):
        problems.append("stderr lacks invalid TIR JSON: %r" % text(stderr)[:200])
    record("malformed_json", problems, "exit %d" % code)

    missing = tmpdir / "missing.tir.json"
    code, stdout, stderr = run([binary, missing], cwd=ROOT)
    problems = []
    if code == 0 or "cannot read" not in text(stderr):
        problems.append("missing input must fail with cannot read (exit %d)" % code)
    record("missing_input", problems, "exit %d" % code)

    code, stdout, stderr = analyze(binary, FIX / "pure_lets", 0)
    problems = []
    if code != 2 or "--min-cost" not in text(stderr):
        problems.append("--min-cost 0 must exit 2 (exit %d, %r)" % (code, text(stderr)[:100]))
    record("invalid_min_cost", problems, "exit %d" % code)

    return checks


def write_results(results, checks, profile: str, bin_path: Path):
    try:
        commit = subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            cwd=ROOT,
            stdout=subprocess.PIPE,
            text=True,
        ).stdout.strip()
    except Exception:  # noqa: BLE001
        commit = "unknown"
    fixtures_passed = sum(1 for _, problems, _ in results if not problems)
    checks_passed = sum(1 for _, problems, _ in checks if not problems)
    lines = [
        "# Automatic-parallelization Stage A results",
        "",
        "Recorded run of `python3 tests/auto-parallel/run_auto_parallel_suite.py --write-results`.",
        "",
        f"- Base commit: `{commit}`",
        f"- Binary profile: `{profile}` (`{os.path.relpath(bin_path, ROOT)}`)",
        f"- Recorded (UTC): {time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}",
        f"- Fixture cases: {fixtures_passed}/{len(results)} passed",
        f"- CLI checks: {checks_passed}/{len(checks)} passed",
        "",
        "## Fixture results",
        "",
        "| Fixture | Result | Evidence |",
        "|---|---|---|",
    ]
    for name, problems, detail in results:
        status = "PASS" if not problems else "FAIL"
        cells = (detail if not problems else "; ".join(problems)).replace("|", "\\|")
        lines.append(f"| `{name}` | {status} | {cells} |")
    lines += [
        "",
        "## CLI checks",
        "",
        "| Check | Result | Evidence |",
        "|---|---|---|",
    ]
    for name, problems, detail in checks:
        status = "PASS" if not problems else "FAIL"
        cells = (detail if not problems else "; ".join(problems)).replace("|", "\\|")
        lines.append(f"| `{name}` | {status} | {cells} |")
    lines += [
        "",
        "## What this records",
        "",
        "- Positive fixtures: `pure_lets` (independent pure-total let RHS), `pure_call_args` (independent pure-total call arguments), `pure_const_arithmetic` (constant i64 checked add proven in range), `pure_float_arithmetic` (f64 arithmetic with no TIR runtime-check obligation).",
        "- Negative fixtures: `effects_memory_mutate` (declared effects and effectful callee), `checked_arithmetic_trap` (overflow runtime check and non-constant i64 add), `loop_not_bounded` (loop_body region and CFG back edge; derived from `spec/tir/fixtures/TIR-27.json`), `recursion_factorial` (self-recursive call cycle), `structured_tasks` (task/scope/cancel regions and instructions; derived from `spec/tir/fixtures/TIR-39.json`), `dependent_let_pair` (binding reads earlier binding), and `below_threshold` (pure-total independent pair below the work-unit threshold).",
        "- CLI checks: version, threshold can disable (`--min-cost 100`) or enable (`--min-cost 1`), structurally invalid TIR and malformed JSON fail closed without stdout report, missing input fails, and `--min-cost 0` is a usage error.",
        "- The report records `analysis.auto_spawn: false` and `analysis.codegen_enabled: false`; Stage B is not implemented and no task is spawned or TIR changed.",
        "",
        "Not run here: full conformance, runtime-task scheduler, mutation, stdlib, selfhost and release gates.",
        "",
    ]
    (HERE / "RESULTS.md").write_text("\n".join(lines), encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--binary", help="existing themis-parallel-analyze binary (skips build)")
    parser.add_argument("--profile", default="release")
    parser.add_argument(
        "--update-expected",
        action="store_true",
        help="rewrite each fixture expected.json from the current analyzer report (semantic checks still run)",
    )
    args = parser.parse_args()
    binary = Path(args.binary).resolve() if args.binary else build_binary()
    tmpdir = Path(tempfile.mkdtemp(prefix="auto-parallel-suite-"))
    try:
        results = run_fixtures(binary, tmpdir, update_expected=args.update_expected)
        checks = run_cli_checks(binary, tmpdir)
        for name, problems, detail in results:
            print("%s %-34s %s" % ("PASS" if not problems else "FAIL", name, detail))
            for problem in problems:
                print("    " + problem)
        for name, problems, detail in checks:
            print("%s cli/%-30s %s" % ("PASS" if not problems else "FAIL", name, detail))
            for problem in problems:
                print("    " + problem)
        fixtures_passed = sum(1 for _, problems, _ in results if not problems)
        checks_passed = sum(1 for _, problems, _ in checks if not problems)
        print(
            "SUMMARY: %d/%d fixture cases pass; %d/%d CLI checks pass"
            % (fixtures_passed, len(results), checks_passed, len(checks))
        )
        if args.write_results:
            write_results(results, checks, args.profile, binary)
        if fixtures_passed != len(results) or checks_passed != len(checks):
            print("FAILED")
            return 1
        print("ALL %d AUTO-PARALLEL STAGE A FIXTURES PASS" % len(results))
        return 0
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
