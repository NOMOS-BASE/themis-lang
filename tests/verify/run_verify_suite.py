#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Independent TIR verifier conformance suite (WP-32, obligations v3).

Run from any directory:

    python3 tests/verify/run_verify_suite.py

The suite builds the tracked `tir-verify` binary and drives it black-box over
the tracked fixtures in `tests/verify/fixtures/`, the canonical TIR fixture
corpus under `spec/tir/fixtures/`, the `--fuzz` mode and the `--claims` mode.
It never inspects compiler internals and never calls `themis_tir::validate_*`
except through the released verifier binary and its differential mode.

ASCII only, Python standard library only. Writes deterministic RESULTS.json
and RESULTS.md next to this script (no timestamps, no absolute paths, no
process ids, no wall-clock durations).
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
FIXTURES_DIR = HERE / "fixtures"
MANIFEST_PATH = FIXTURES_DIR / "manifest.json"
SPEC_FIXTURES_DIR = ROOT / "spec" / "tir" / "fixtures"
COMPILER_DIR = ROOT / "compiler"
BINARY = COMPILER_DIR / "target" / "debug" / "tir-verify"

OBLIGATION_IDS = [
    "VR-STRUCT",
    "VR-OWN",
    "VR-LIFE",
    "VR-RGN",
    "VR-SCP",
    "VR-CONC",
    "VR-EFF",
    "VR-CAP",
    "VR-ERR",
    "VR-EXH",
    "VR-ABI",
]
RULESET = "themis-verify.obligations.v3"
RULESET_VERSION = "0.2.0"
VERIFIER_VERSION = "0.1.0"
TIR_SCHEMA_VERSION = "0.0.9"
CANONICAL_FORM_VERSION = "0.0.9"

NEGATIVE_CODES = {
    "TIR-N01.json": "TIR-21",
    "TIR-N02.json": "TIR-18",
    "TIR-N03.json": "TIR-20",
    "TIR-N04.json": "TIR-21",
    "TIR-N05.json": "TIR-21",
    "TIR-N06.json": "TIR-22",
    "TIR-N07.json": "TIR-21",
    "TIR-N08.json": "TIR-21",
    "TIR-N09.json": "TIR-21",
    "TIR-N10.json": "TIR-22",
    "TIR-N11.json": "TIR-18",
    "TIR-N12.json": "TIR-22",
    "TIR-N13.json": "TIR-22",
    "TIR-N14.json": "TIR-22",
    "TIR-N15.json": "TIR-22",
    "TIR-N16.json": "TIR-21",
    "TIR-N17.json": "TIR-21",
    "TIR-N18.json": "TIR-22",
    "TIR-N19.json": "TIR-22",
    "TIR-N20.json": "TIR-22",
    "TIR-N21.json": "TIR-21",
    "TIR-N22.json": "TIR-21",
    "TIR-N23.json": "TIR-21",
    "TIR-N24.json": "TIR-21",
    "TIR-N25.json": "TIR-21",
    "TIR-N26.json": "TIR-21",
    "TIR-N27.json": "TIR-21",
    "TIR-N28.json": "TIR-21",
    "TIR-N29.json": "TIR-22",
    "TIR-N30.json": "TIR-22",
    "TIR-N31.json": "TIR-22",
    "TIR-N32.json": "TIR-20",
    "TIR-EXT-N01.json": "TIR-22",
    "TIR-EXT-N02.json": "TIR-21",
    "TIR-EXT-N03.json": "TIR-21",
    "TIR-EXT-N04.json": "TIR-22",
    "TIR-EXT-N05.json": "TIR-22",
    "TIR-EXT-N06.json": "TIR-21",
    "TIR-EXT-N07.json": "TIR-22",
    "TIR-EXT-N08.json": "TIR-21",
    "TIR-EXT-N09.json": "TIR-21",
    "TIR-EXT-N10.json": "TIR-21",
    "TIR-EXT-N11.json": "TIR-22",
    "TIR-EXT-N12.json": "TIR-22",
    "TIR-EXT-N13.json": "TIR-22",
    "TIR-EXT-N14.json": "TIR-22",
}
POSITIVE_NAMES = ["TIR-%02d.json" % index for index in range(1, 50)] + ["TIR-EXT-01.json"]


class CaseFailure(Exception):
    pass


def cargo_env() -> dict:
    env = dict(os.environ)
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    if cargo_bin not in env.get("PATH", ""):
        env["PATH"] = cargo_bin + os.pathsep + env.get("PATH", "")
    return env


def ensure_binary() -> None:
    result = subprocess.run(
        ["cargo", "build", "--quiet", "-p", "themis-verify", "--bin", "tir-verify"],
        cwd=str(COMPILER_DIR),
        env=cargo_env(),
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        sys.stderr.write(result.stdout)
        sys.stderr.write(result.stderr)
        raise SystemExit("cargo build of tir-verify failed")
    if not BINARY.exists():
        raise SystemExit("tir-verify binary missing after build")


def run_verify(args: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(BINARY)] + args,
        cwd=str(ROOT),
        env=cargo_env(),
        capture_output=True,
        text=True,
    )


def parse_json(text: str, what: str) -> dict:
    try:
        value = json.loads(text)
    except Exception as error:  # noqa: BLE001 - report the raw failure
        raise CaseFailure("%s is not JSON: %s" % (what, error))
    if not isinstance(value, dict):
        raise CaseFailure("%s is not a JSON object" % what)
    return value


def check(checks: list[str], condition: bool, message: str) -> None:
    if not condition:
        raise CaseFailure(message)
    checks.append("ok: " + message)


def derive_obligations(report: dict) -> dict:
    statuses = {}
    for obligation_id in OBLIGATION_IDS:
        claims = [
            claim
            for claim in report.get("claims", [])
            if claim.get("obligation_id") == obligation_id
        ]
        failed = [claim for claim in claims if claim.get("verdict") == "failed"]
        if failed:
            statuses[obligation_id] = "fail(%s)" % failed[0].get("rule_id")
        elif any(claim.get("verdict") == "unknown" for claim in claims):
            statuses[obligation_id] = "unknown"
        elif any(claim.get("verdict") == "proven_static" for claim in claims):
            statuses[obligation_id] = "pass"
        elif claims:
            statuses[obligation_id] = "unsupported"
        else:
            statuses[obligation_id] = "absent"
    return statuses


def verify_claim_shape(checks: list[str], report: dict, label: str) -> None:
    claims = report.get("claims", [])
    evidence = report.get("evidence", [])
    check(checks, len(claims) == len(evidence), "%s claims and evidence have equal length" % label)
    for index, claim in enumerate(claims):
        suffix = index + 1
        if claim.get("claim_id") != "clm_%06d" % suffix:
            raise CaseFailure("%s claim id %s is not sequential" % (label, claim.get("claim_id")))
        if claim.get("evidence_id") != "evd_%06d" % suffix:
            raise CaseFailure("%s evidence id %s is not sequential" % (label, claim.get("evidence_id")))
        if index >= len(evidence):
            raise CaseFailure("%s is missing evidence %d" % (label, index))
        evidence_entry = evidence[index]
        if evidence_entry.get("evidence_id") != claim.get("evidence_id"):
            raise CaseFailure("%s claim/evidence id mismatch at %d" % (label, index))
        if evidence_entry.get("location") != claim.get("location"):
            raise CaseFailure("%s claim/evidence location mismatch at %d" % (label, index))
        if evidence_entry.get("kind") != "tir_span":
            raise CaseFailure("%s evidence kind is not tir_span at %d" % (label, index))
        if claim.get("verdict") == "proven_static":
            if not isinstance(claim.get("proof"), dict):
                raise CaseFailure("%s proven claim has no proof object at %d" % (label, index))
        elif claim.get("proof") is not None:
            raise CaseFailure("%s non-proven claim carries a proof at %d" % (label, index))
    checks.append("ok: %s claims/evidence shape and proof presence are coherent" % label)


def check_identity(checks: list[str], report: dict, label: str) -> None:
    expected = {
        "ruleset": RULESET,
        "ruleset_version": RULESET_VERSION,
        "verifier": "themis-verify",
        "verifier_version": VERIFIER_VERSION,
        "tir_schema_version": TIR_SCHEMA_VERSION,
        "canonical_form_version": CANONICAL_FORM_VERSION,
    }
    for key, value in expected.items():
        if report.get(key) != value:
            raise CaseFailure("%s %s is %r, expected %r" % (label, key, report.get(key), value))
    checks.append("ok: %s report identity is ruleset v3 / TIR 0.0.9" % label)


def run_manifest_case(case: dict) -> tuple[list[str], dict | None]:
    checks: list[str] = []
    fixture_path = FIXTURES_DIR / case["fixture"]
    if not fixture_path.exists():
        raise CaseFailure("fixture %s is missing" % case["fixture"])
    first = run_verify(["--json", str(fixture_path)])
    second = run_verify(["--json", str(fixture_path)])
    expected_fail = case["verdict"].startswith("fail(")
    check(
        checks,
        first.returncode == (1 if expected_fail else 0),
        "%s exit code is %d for verdict %s" % (case["id"], first.returncode, case["verdict"]),
    )
    if first.returncode != second.returncode or first.stdout != second.stdout:
        raise CaseFailure("%s output is not deterministic" % case["id"])
    checks.append("ok: %s output is byte-identical across two runs" % case["id"])
    if first.stdout.count("\n") != 1 or not first.stdout.endswith("\n"):
        raise CaseFailure("%s report is not one canonical JSON line" % case["id"])
    report = parse_json(first.stdout, case["id"] + " report")
    check(checks, report.get("verdict") == case["verdict"], "%s verdict is %s" % (case["id"], case["verdict"]))
    check_identity(checks, report, case["id"])
    verify_claim_shape(checks, report, case["id"])

    obligations = derive_obligations(report)
    for key, value in sorted(obligations.items()):
        if value == "absent":
            raise CaseFailure("%s reports obligation %s absent" % (case["id"], key))
    for key, expected in sorted(case["obligations"].items()):
        if obligations.get(key) != expected:
            raise CaseFailure(
                "%s obligation %s is %r, expected %r" % (case["id"], key, obligations.get(key), expected)
            )
    checks.append("ok: %s obligation statuses match (%s)" % (case["id"], ", ".join(
        "%s=%s" % (key, case["obligations"][key]) for key in sorted(case["obligations"])
    )))

    failed_rules = sorted({
        claim.get("rule_id") for claim in report.get("claims", []) if claim.get("verdict") == "failed"
    })
    if failed_rules != sorted(case["failed_rules"]):
        raise CaseFailure(
            "%s failed rules are %r, expected %r" % (case["id"], failed_rules, case["failed_rules"])
        )
    checks.append("ok: %s failed rule set matches" % case["id"])

    unknown_rules = sorted({
        claim.get("rule_id") for claim in report.get("claims", []) if claim.get("verdict") == "unknown"
    })
    if unknown_rules != sorted(case["unknown_rules"]):
        raise CaseFailure(
            "%s unknown rules are %r, expected %r" % (case["id"], unknown_rules, case["unknown_rules"])
        )
    checks.append("ok: %s unknown rule set matches" % case["id"])

    proven_rules = {
        claim.get("rule_id") for claim in report.get("claims", []) if claim.get("verdict") == "proven_static"
    }
    for rule in case["proven_rules"]:
        if rule not in proven_rules:
            raise CaseFailure("%s expected proven rule %s" % (case["id"], rule))
    if case["proven_rules"]:
        checks.append("ok: %s carries proven claims %s" % (case["id"], ", ".join(case["proven_rules"])))
    return checks, report


def run_corpus_case() -> tuple[list[str], dict]:
    checks: list[str] = []
    result = run_verify([str(SPEC_FIXTURES_DIR)])
    if result.returncode != 0:
        sys.stderr.write(result.stderr)
        raise CaseFailure("corpus directory run failed: " + result.stderr.strip())
    lines = [line for line in result.stdout.splitlines() if line.strip()]
    if len(lines) != 96:
        raise CaseFailure("corpus run printed %d lines, expected 96" % len(lines))
    records = []
    for line in lines:
        records.append(parse_json(line, "corpus record"))
    check(checks, len(records) == 96, "corpus contains 96 fixtures (50 positive, 46 negative)")
    by_name = {record.get("fixture"): record for record in records}
    for name in POSITIVE_NAMES + sorted(NEGATIVE_CODES):
        if name not in by_name:
            raise CaseFailure("corpus record %s is missing" % name)
    for record in records:
        name = record.get("fixture")
        if record.get("ruleset") != RULESET or record.get("ruleset_version") != RULESET_VERSION:
            raise CaseFailure("%s corpus record ruleset identity mismatch" % name)
        if record.get("tir_schema_version") != TIR_SCHEMA_VERSION:
            raise CaseFailure("%s corpus record TIR schema version mismatch" % name)
        if record.get("agree") is not True:
            raise CaseFailure("%s compiler and verifier disagree" % name)
        obligations = record.get("obligations", {})
        if sorted(obligations) != sorted(OBLIGATION_IDS):
            raise CaseFailure("%s does not report exactly the 11 obligation ids" % name)
        if any(status == "absent" for status in obligations.values()):
            raise CaseFailure("%s reports an absent obligation" % name)
    checks.append("ok: all 96 corpus records carry 11 obligations, no absent, ruleset v3 and agree")
    for name in POSITIVE_NAMES:
        record = by_name[name]
        if record.get("compiler") != "pass" or record.get("verifier") != "pass":
            raise CaseFailure("%s is not pass on both sides" % name)
        obligations = record["obligations"]
        if obligations.get("VR-EXH") != "pass" or obligations.get("VR-ABI") != "pass":
            raise CaseFailure("%s VR-EXH/VR-ABI are not pass" % name)
    checks.append("ok: every positive fixture is pass and reports VR-EXH=pass VR-ABI=pass")
    for name, code in NEGATIVE_CODES.items():
        record = by_name[name]
        expected = "fail(%s)" % code
        if record.get("compiler") != expected or record.get("verifier") != expected:
            raise CaseFailure(
                "%s expected %s, got compiler=%r verifier=%r"
                % (name, expected, record.get("compiler"), record.get("verifier"))
            )
    checks.append("ok: every negative fixture rejects with the recorded stable code on both sides")
    return checks, {
        "fixtures": len(records),
        "positive": len(POSITIVE_NAMES),
        "negative": len(NEGATIVE_CODES),
        "agreements": len(records),
    }


def run_fuzz_case() -> tuple[list[str], dict]:
    checks: list[str] = []
    args = ["--fuzz", "200", "--seed", "1", "--fixtures", str(SPEC_FIXTURES_DIR)]
    first = run_verify(args)
    second = run_verify(args)
    if first.returncode != 0:
        raise CaseFailure("fuzz run failed: " + first.stderr.strip())
    if first.stdout.count("\n") != 1:
        raise CaseFailure("fuzz report is not one JSON line")
    first_report = parse_json(first.stdout, "fuzz report")
    second_report = parse_json(second.stdout, "fuzz report")
    check(checks, first_report.get("seed") == 1, "fuzz seed is 1")
    check(checks, first_report.get("cases") == 200, "fuzz ran 200 cases")
    check(checks, first_report.get("corpus_fixtures") == 96, "fuzz corpus has 96 fixtures")
    check(checks, first_report.get("crashes") == 0 and first_report.get("hangs") == 0,
          "fuzz reports 0 crashes and 0 hangs")
    check(checks, first_report.get("random", 0) > 0 and first_report.get("mutations", 0) > 0,
          "fuzz exercised random bytes and fixture mutations")
    stable_first = {key: value for key, value in first_report.items() if key != "duration_ms"}
    stable_second = {key: value for key, value in second_report.items() if key != "duration_ms"}
    check(checks, stable_first == stable_second, "fuzz counters are deterministic across two runs")
    canonical = json.dumps(first_report, sort_keys=True, separators=(",", ":")) + "\n"
    check(checks, first.stdout == canonical, "fuzz report is canonical JSON")
    return checks, {
        "cases": first_report.get("cases"),
        "crashes": first_report.get("crashes"),
        "hangs": first_report.get("hangs"),
        "mutations": first_report.get("mutations"),
        "random": first_report.get("random"),
        "corpus_fixtures": first_report.get("corpus_fixtures"),
        "seed": first_report.get("seed"),
    }


def run_mode_parity_case() -> tuple[list[str], dict]:
    checks: list[str] = []
    fixture = FIXTURES_DIR / "abi-themis-main.json"
    json_mode = run_verify(["--json", str(fixture)])
    claims_mode = run_verify(["--claims", str(fixture)])
    check(checks, json_mode.returncode == 0 and claims_mode.returncode == 0,
          "--json and --claims both exit 0 on a passing fixture")
    check(checks, json_mode.stdout == claims_mode.stdout,
          "--claims output is byte-identical to --json output")
    report = parse_json(json_mode.stdout, "parity report")
    check_identity(checks, report, "mode-parity")
    return checks, {}


def run_external_schema_case() -> tuple[list[str], dict]:
    """V39: published 0.0.10 external-reference documents are accepted/rejected."""
    checks: list[str] = []
    positive_path = SPEC_FIXTURES_DIR / "TIR-EXT-01.json"
    positive = run_verify(["--json", str(positive_path)])
    if positive.returncode != 0:
        raise CaseFailure("0.0.10 external fixture rejected: " + positive.stderr.strip()[:200])
    report = parse_json(positive.stdout, "external positive report")
    check(checks, report.get("verdict") == "pass", "external positive fixture verdict is pass")
    check(
        checks,
        report.get("tir_hash")
        == "sha256:88ff4ee4a86ab46df40c0c2ba229469c96731c804d051bfcd37c892755fc291c",
        "external positive report binds the 0.0.10 document tuple hash",
    )
    check_identity(checks, report, "external positive")
    checks.append(
        "ok: report identity stays the verifier report tuple (0.0.9) while the 0.0.10 document tuple is bound into tir_hash"
    )
    negative_path = SPEC_FIXTURES_DIR / "TIR-EXT-N13.json"
    negative = run_verify(["--json", str(negative_path)])
    check(checks, negative.returncode == 1, "external negative fixture exits 1")
    negative_report = parse_json(negative.stdout, "external negative report")
    check(
        checks,
        negative_report.get("verdict") == "fail(TIR-22)",
        "external negative verdict is fail(TIR-22)",
    )
    return checks, {}


def write_results(cases: list[dict], total: int, passed: int, failed: int) -> None:
    payload = {
        "suite": "themis-verify conformance",
        "ruleset": RULESET,
        "ruleset_version": RULESET_VERSION,
        "verifier_version": VERIFIER_VERSION,
        "tir_schema_version": TIR_SCHEMA_VERSION,
        "total": total,
        "passed": passed,
        "failed": failed,
        "cases": cases,
    }
    (HERE / "RESULTS.json").write_text(json.dumps(payload, sort_keys=True, indent=2) + "\n")

    lines = [
        "# Independent TIR verifier conformance suite results",
        "",
        "Deterministic record of the last run; no timestamps, paths or process ids.",
        "",
        "- Total: %d" % total,
        "- Passed: %d" % passed,
        "- Failed: %d" % failed,
        "- Ruleset: `%s` %s" % (RULESET, RULESET_VERSION),
        "- TIR schema: `%s` (canonical form `%s`)" % (TIR_SCHEMA_VERSION, CANONICAL_FORM_VERSION),
        "",
        "| Case | Title | Result | Checks | Spec |",
        "|---|---|---|---|---|",
    ]
    for case in cases:
        lines.append(
            "| %s | %s | %s | %d | %s |"
            % (
                case["id"],
                case["title"],
                "PASS" if case["passed"] else "FAIL",
                len(case["checks"]),
                case["spec"],
            )
        )
    lines.append("")
    lines.append("Observed behaviour and known limits are recorded in README.md and")
    lines.append("FEATURE-MAP.md beside this file.")
    (HERE / "RESULTS.md").write_text("\n".join(lines) + "\n")


def main() -> int:
    ensure_binary()
    manifest = parse_json(MANIFEST_PATH.read_text(), "manifest")
    if manifest.get("ruleset") != RULESET or manifest.get("ruleset_version") != RULESET_VERSION:
        raise SystemExit("manifest ruleset identity does not match this runner")
    results: list[dict] = []
    total = 0
    passed = 0
    failed = 0

    def record(case_id: str, title: str, spec: str, run) -> None:
        nonlocal total, passed, failed
        total += 1
        checks: list[str] = []
        failure = None
        try:
            checks, _ = run()
            ok = True
        except CaseFailure as error:
            ok = False
            failure = str(error)
        if ok:
            passed += 1
            print("PASS %s %s" % (case_id, title))
        else:
            failed += 1
            print("FAIL %s %s: %s" % (case_id, title, failure))
        results.append(
            {
                "id": case_id,
                "title": title,
                "spec": spec,
                "passed": ok,
                "failure": failure,
                "checks": checks,
            }
        )

    for case in manifest["cases"]:
        record(
            case["id"],
            case["title"],
            case["spec"],
            lambda case=case: run_manifest_case(case),
        )

    record(
        "V36",
        "Canonical TIR corpus differential: 50 positive, 46 negative, VR-EXH/VR-ABI pass",
        "THEMIS-TIR-SCHEMA-001 5; THEMIS-ASSURANCE-SPEC-001 5.2; WP-32",
        run_corpus_case,
    )
    record(
        "V37",
        "Seeded fuzz run is deterministic with zero crashes and zero hangs",
        "THEMIS-ASSURANCE-SPEC-001 15; docs/design/verifier-fuzz-report.md",
        run_fuzz_case,
    )
    record(
        "V38",
        "--claims and --json report modes agree byte-for-byte",
        "THEMIS-ASSURANCE-SPEC-001 5.2; WP-32",
        run_mode_parity_case,
    )
    record(
        "V39",
        "TIR 0.0.10 external-reference fixture is accepted and a malformed external import is rejected",
        "THEMIS-TIR-SCHEMA-001 1.12; docs/design/verifier-release-record.md",
        run_external_schema_case,
    )

    write_results(results, total, passed, failed)
    print()
    if failed:
        print("%d/%d CASES PASS, %d FAILED" % (passed, total, failed))
        return 1
    print("ALL %d CASES PASS" % total)
    return 0


if __name__ == "__main__":
    sys.exit(main())
