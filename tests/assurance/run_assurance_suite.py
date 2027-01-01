# SPDX-License-Identifier: Apache-2.0
"""Independent conformance suite for the Stage E evidence package
(THEMIS-EVIDENCE-001) driven through the released `themis-assurance` binary
and a small public-API probe for package hash recomputation.

Run from any directory:

    python3 tests/assurance/run_assurance_suite.py

The suite starts from the tracked seed fixture `fixtures/base-package.json`,
mutates it per case, recomputes the package hash through the probe
(`tests/assurance/probe`, public library API only) and asserts the JSON
report of `themis-assurance verify-package` / `validate-package` /
`mutation-report`. It never modifies compiler sources, specs or fixtures.

ASCII only, Python standard library only. Writes deterministic RESULTS.json
and RESULTS.md next to this script (no timestamps, no absolute paths).
"""

from __future__ import annotations

import copy
import hashlib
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
COMPILER_DIR = ROOT / "compiler"
ASSURANCE_BIN = COMPILER_DIR / "target" / "debug" / "themis-assurance"
PROBE_MANIFEST = HERE / "probe" / "Cargo.toml"
BASE_PACKAGE = HERE / "fixtures" / "base-package.json"
MUTATION_VALID = HERE / "fixtures" / "mutation-report.valid.json"
MUTATION_INVALID = HERE / "fixtures" / "mutation-report.invalid.json"
CAMPAIGN_REPORT = ROOT / "docs" / "design" / "mutation-campaign-report.json"
RESULTS_JSON = HERE / "RESULTS.json"
RESULTS_MD = HERE / "RESULTS.md"

CAMPAIGN_CLASSES = ["claim_mapping_rules", "tctl_validator_rules", "verifier_rules"]
# Pinned facts of the tracked E14 V1 full-rule-coverage campaign report
# (docs/design/mutation-campaign-report.json) recorded in DR-ASR-D15 revision 3
# Annex A. Updated only together with that report and the decision record.
CAMPAIGN_REPORT_SHA256 = "70c866f2e16e0ceda42041ec5061c9669a9dfc80d4cffc249c210fdcc9394e18"
CAMPAIGN_MEASURED_REVISION = "7ac434ef96fc57efb2920028337148b14240d93c"
CAMPAIGN_COUNTS = {
    "claim_mapping_rules": (30, 25, 5, 0),
    "tctl_validator_rules": (42, 37, 5, 0),
    "verifier_rules": (57, 56, 1, 0),
}
CAMPAIGN_TOTAL_COUNTS = (129, 118, 11, 0)
CAMPAIGN_CLASS_DURATIONS = {"claim_mapping_rules": 100615, "tctl_validator_rules": 133096, "verifier_rules": 119793}
CAMPAIGN_TOTAL_DURATION = 353531
CAMPAIGN_RULE_COUNTS = {"claim_mapping_rules": 30, "tctl_validator_rules": 40, "verifier_rules": 55}
MUTATION_RECORD_REQUIRED = [
    "mutation_operator_set",
    "equivalent_mutant_policy",
    "mutants_generated",
    "mutants_killed",
    "mutants_survived",
    "mutants_equivalent",
    "survived_mutant_ids",
    "excluded_equivalent_mutant_ids",
    "mutation_score",
    "scope_targets",
    "target_class",
    "domain",
    "assurance_profile",
    "test_run_ids",
    "test_corpus_id",
    "environment_hashes",
]

SEED_PACKAGE_HASH = "5afed8dbc5a91d821c11aafc44a222450bbdfc2f40651ac24994b835d014b07c"
TMP_ROOT = ""
PROBE_BIN = None


class CaseFailure(Exception):
    pass


def cargo_env() -> dict:
    env = dict(os.environ)
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    if cargo_bin not in env.get("PATH", ""):
        env["PATH"] = cargo_bin + os.pathsep + env.get("PATH", "")
    return env


def run_cargo(args: list[str], cwd: Path) -> None:
    result = subprocess.run(
        ["cargo"] + args,
        cwd=str(cwd),
        env=cargo_env(),
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        sys.stderr.write(result.stdout)
        sys.stderr.write(result.stderr)
        raise SystemExit("cargo %s failed" % " ".join(args))


def ensure_binaries() -> None:
    run_cargo(["build", "-p", "themis-assurance"], COMPILER_DIR)
    if not ASSURANCE_BIN.exists():
        raise SystemExit("missing binary after build: %s" % ASSURANCE_BIN)


def build_probe() -> Path:
    target_dir = Path(TMP_ROOT) / "probe-target"
    run_cargo(
        [
            "build",
            "--manifest-path",
            str(PROBE_MANIFEST),
            "--target-dir",
            str(target_dir),
        ],
        COMPILER_DIR,
    )
    probe = target_dir / "debug" / "assurance-qa-probe"
    if not probe.exists():
        raise SystemExit("probe binary missing after build")
    return probe


def run_json(binary: Path, args: list[str]) -> tuple[int, dict, str]:
    result = subprocess.run(
        [str(binary)] + args,
        capture_output=True,
        text=True,
        timeout=60,
    )
    stdout = result.stdout.strip()
    try:
        payload = json.loads(stdout) if stdout else {}
    except json.JSONDecodeError as error:
        raise CaseFailure(
            "binary output is not JSON rc=%s: %s (%s)"
            % (result.returncode, stdout[:200], error)
        )
    return result.returncode, payload, result.stderr.strip()


def probe(*args: str) -> str:
    result = subprocess.run(
        [str(PROBE_BIN)] + list(args),
        capture_output=True,
        text=True,
        timeout=60,
    )
    if result.returncode != 0:
        raise CaseFailure(
            "probe %s failed rc=%s: %s"
            % (" ".join(args), result.returncode, result.stderr.strip())
        )
    return result.stdout.strip()


def seed() -> dict:
    return json.loads(BASE_PACKAGE.read_text(encoding="utf-8"))


def find(items: list[dict], key: str, value: str) -> dict:
    for item in items:
        if item.get(key) == value:
            return item
    raise CaseFailure("record %s=%s not found" % (key, value))


def claim(package: dict, claim_id: str) -> dict:
    return find(package["claims"], "claim_id", claim_id)


def evidence(package: dict, evidence_id: str) -> dict:
    return find(package["evidence"], "evidence_id", evidence_id)


def campaign_report() -> dict:
    return json.loads(CAMPAIGN_REPORT.read_text(encoding="utf-8"))


def project_mutation_payload(klass: dict) -> dict:
    payload = {key: copy.deepcopy(klass[key]) for key in MUTATION_RECORD_REQUIRED if key in klass}
    for key in ("threshold_reference", "seed", "replay_ref"):
        if key in klass:
            payload[key] = copy.deepcopy(klass[key])
    return payload


def mutation_evidence_record(evidence_id: str, payload: dict) -> dict:
    return {
        "record_kind": "themis.evidence_record.v1",
        "evidence_kind": "mutation",
        "evidence_id": evidence_id,
        "mutation": payload,
    }


def validate_campaign_report(ctx: Context, report: dict) -> dict:
    raw = ctx.write_raw("campaign-report", report)
    return json.loads(probe("validate-report", str(raw)))


def assumption(package: dict, assumption_id: str) -> dict:
    return find(package["assumptions"], "assumption_id", assumption_id)


def attach_evidence(package: dict, claim_id: str, evidence_id: str) -> None:
    record = evidence(package, evidence_id)
    target = claim(package, claim_id)
    if evidence_id not in target["evidence_ids"]:
        target["evidence_ids"].append(evidence_id)
    target["evidence_refs"].append(
        {"evidence_id": evidence_id, "output_digest": copy.deepcopy(record["output_digest"])}
    )


def normalize_package(package: dict) -> dict:
    for array, key in (("claims", "claim_id"), ("evidence", "evidence_id"), ("assumptions", "assumption_id")):
        package[array].sort(key=lambda item: item[key])
    return package


class Context:
    def __init__(self) -> None:
        self.counter = 0

    def write_raw(self, name: str, value: dict) -> Path:
        self.counter += 1
        path = Path(TMP_ROOT) / ("raw-%03d-%s.json" % (self.counter, name))
        path.write_text(json.dumps(value, sort_keys=True), encoding="utf-8")
        return path

    def refresh(self, name: str, package: dict) -> tuple[Path, dict]:
        package = normalize_package(package)
        raw = self.write_raw(name, package)
        self.counter += 1
        out = Path(TMP_ROOT) / ("pkg-%03d-%s.json" % (self.counter, name))
        probe("refresh", str(raw), str(out))
        return out, json.loads(out.read_text(encoding="utf-8"))

    def verify(self, name: str, package: dict, extra: list[str] | None = None):
        path, _ = self.refresh(name, package)
        rc, payload, stderr = run_json(ASSURANCE_BIN, ["verify-package", str(path)] + (extra or []))
        return rc, payload, stderr

    def verify_path(self, path: Path, extra: list[str] | None = None):
        return run_json(ASSURANCE_BIN, ["verify-package", str(path)] + (extra or []))


class Case:
    def __init__(self, case_id: str, title: str, spec: str) -> None:
        self.case_id = case_id
        self.title = title
        self.spec = spec
        self.checks: list[tuple[str, bool, str]] = []

    def check(self, description: str, condition: bool, detail: str = "") -> None:
        self.checks.append((description, bool(condition), "" if condition else detail))

    def require(self, description: str, condition: bool, detail: str = "") -> None:
        self.check(description, condition, detail)
        if not condition:
            raise CaseFailure("%s: %s" % (self.case_id, description) + (" [%s]" % detail if detail else ""))


def codes(payload: dict) -> list[str]:
    return [error.get("code", "") for error in payload.get("errors", [])]


def status_map(payload: dict) -> dict[str, dict]:
    return {entry["claim_id"]: entry for entry in payload.get("claims_status", [])}


def expect_invalid(case: Case, rc: int, payload: dict, expected_code: str) -> None:
    case.require("exit code 1 for invalid package", rc == 1, "rc=%s" % rc)
    case.require("valid is false", payload.get("valid") is False, str(payload.get("valid")))
    found = codes(payload)
    case.require(
        "error code %s present" % expected_code,
        expected_code in found,
        "codes=%s" % found,
    )


# ---------------------------------------------------------------------------
# Cases
# ---------------------------------------------------------------------------


def a01_seed_valid_and_hash_reproducible(ctx: Context, case: Case) -> None:
    rc, payload, _ = ctx.verify_path(BASE_PACKAGE)
    case.require("seed fixture exit 0", rc == 0, "rc=%s errors=%s" % (rc, payload.get("errors")))
    case.require("valid is true", payload.get("valid") is True)
    case.require(
        "package_hash reproduces the recorded seed digest",
        payload.get("package_hash") == SEED_PACKAGE_HASH,
        str(payload.get("package_hash")),
    )
    rc2, payload2, _ = ctx.verify_path(BASE_PACKAGE)
    case.require("second run exit 0", rc2 == 0)
    case.require(
        "package_hash identical across two runs",
        payload2.get("package_hash") == payload.get("package_hash"),
        "%s vs %s" % (payload.get("package_hash"), payload2.get("package_hash")),
    )
    digest1 = probe("digest", str(BASE_PACKAGE))
    digest2 = probe("digest", str(BASE_PACKAGE))
    case.require("probe digest equals seed digest", digest1 == SEED_PACKAGE_HASH, digest1)
    case.require("probe digest stable across two calls", digest1 == digest2)


def a02_eight_statuses_roundtrip(ctx: Context, case: Case) -> None:
    package = seed()
    rc, payload, _ = ctx.verify_path(BASE_PACKAGE)
    case.require("exit 0", rc == 0, str(payload.get("errors")))
    statuses = status_map(payload)
    case.require("all 9 claims reported", len(statuses) == 9, str(len(statuses)))
    expected = {c["claim_id"]: c["status"] for c in package["claims"]}
    for claim_id, want in sorted(expected.items()):
        entry = statuses.get(claim_id, {})
        case.check(
            "%s declared status %s" % (claim_id, want),
            entry.get("declared_status") == want,
            str(entry.get("declared_status")),
        )
        case.check(
            "%s effective status %s" % (claim_id, want),
            entry.get("effective_status") == want,
            str(entry.get("effective_status")),
        )
    distinct = sorted({entry["effective_status"] for entry in statuses.values()})
    case.require(
        "all eight statuses preserved distinctly",
        distinct
        == [
            "assumed",
            "checked_runtime",
            "checked_static",
            "not_applicable",
            "proven_static",
            "rejected",
            "tested",
            "unknown",
        ],
        str(distinct),
    )
    case.require(
        "status_basis validated on every claim (basis_kind present)",
        all(c.get("status_basis", {}).get("basis_kind") for c in package["claims"]),
    )


def a03_status_basis_missing_checker(ctx: Context, case: Case) -> None:
    package = seed()
    del claim(package, "clm_own_0001")["status_basis"]["checker_id"]
    rc, payload, _ = ctx.verify("missing-checker", package)
    expect_invalid(case, rc, payload, "EVP-VR-04")
    case.require(
        "error names clm_own_0001",
        any(e.get("record_id") == "clm_own_0001" for e in payload.get("errors", [])),
        str(payload.get("errors")),
    )


def a04_not_applicable_missing_rule_id(ctx: Context, case: Case) -> None:
    package = seed()
    target = claim(package, "clm_mem_0009")
    target["rule_id"] = None
    target["registry_version"] = None
    target["status_basis"]["rule_id"] = "NA-bad-999"
    rc, payload, _ = ctx.verify("na-missing-rule", package)
    found = codes(payload)
    case.require("exit code 1", rc == 1, "rc=%s" % rc)
    case.require("valid is false", payload.get("valid") is False)
    case.require("EVP-VR-05 present for null rule_id", "EVP-VR-05" in found, "codes=%s" % found)
    case.require("EVP-VR-15 present for unresolved applicability binding", "EVP-VR-15" in found, "codes=%s" % found)
    statuses = status_map(payload)
    case.check(
        "not_applicable does not stay established",
        statuses.get("clm_mem_0009", {}).get("effective_status") in ("unknown", None),
        str(statuses.get("clm_mem_0009")),
    )


def a05_not_applicable_unresolved_rule(ctx: Context, case: Case) -> None:
    package = seed()
    target = claim(package, "clm_mem_0009")
    target["rule_id"] = "NA-mem-999"
    target["status_basis"]["rule_id"] = "NA-mem-999"
    rc, payload, _ = ctx.verify("na-unresolved-rule", package)
    case.require("package remains schema-valid", rc == 0 and payload.get("valid") is True, "rc=%s errors=%s" % (rc, payload.get("errors")))
    entry = status_map(payload).get("clm_mem_0009", {})
    case.require(
        "declared status remains not_applicable",
        entry.get("declared_status") == "not_applicable",
        str(entry),
    )
    case.require(
        "unresolvable rule fails closed to unknown",
        entry.get("effective_status") == "unknown",
        str(entry),
    )
    case.require(
        "fail-closed status carries a reason_code",
        bool(entry.get("reason_code")),
        str(entry),
    )


def a06_not_applicable_non_tool_basis(ctx: Context, case: Case) -> None:
    package = seed()
    claim(package, "clm_mem_0009")["status_basis"]["basis_kind"] = "proof"
    rc, payload, _ = ctx.verify("na-non-tool-basis", package)
    found = codes(payload)
    case.require("exit code 1", rc == 1, "rc=%s" % rc)
    case.require("valid is false", payload.get("valid") is False)
    case.require(
        "rejected with EVP-VR-04 or EVP-VR-01",
        "EVP-VR-04" in found or "EVP-VR-01" in found,
        "codes=%s" % found,
    )


def a07_mutation_never_backs_proven_static(ctx: Context, case: Case) -> None:
    package = seed()
    target = claim(package, "clm_mut_0005")
    target["status"] = "proven_static"
    target["status_basis"] = {
        "basis_kind": "proof",
        "proposition": target["proposition"],
        "verifier_id": "themis-verify",
        "verifier_version": "0.1.0",
        "ruleset_version": "themis-verify.obligations.v2 0.1.0",
        "proof_logic_name": "themis-pcc-logic",
        "proof_logic_version": "0.0.1",
        "proof_object_format": "themis-proof-object",
        "proof_object_format_version": "0.0.1",
        "checker_id": "themis-proof-checker",
        "checker_version": "0.0.1",
        "proof_artifact_id": "evd_mut_0005",
        "assumption_ids": [],
        "scope": target["scope"],
    }
    rc, payload, _ = ctx.verify("mutation-as-proof", package)
    found = codes(payload)
    case.require("exit code 1", rc == 1, "rc=%s" % rc)
    case.require("D-15 code EVP-VR-13 present", "EVP-VR-13" in found, "codes=%s" % found)
    statuses = status_map(payload)
    case.require(
        "mutation-backed claim does not become proven_static",
        statuses.get("clm_mut_0005", {}).get("effective_status") != "proven_static",
        str(statuses.get("clm_mut_0005")),
    )


def a08_tv_never_backs_proven_static(ctx: Context, case: Case) -> None:
    package = seed()
    attach_evidence(package, "clm_own_0001", "evd_trans_0010")
    rc, payload, _ = ctx.verify("tv-as-proof", package)
    expect_invalid(case, rc, payload, "EVP-VR-14")
    case.require(
        "message names translation-validation evidence",
        any(
            "translation-validation" in e.get("message", "")
            for e in payload.get("errors", [])
        ),
        str(payload.get("errors")),
    )


def a09_differential_backs_at_most_tested(ctx: Context, case: Case) -> None:
    package = seed()
    evidence(package, "evd_test_0004")["evidence_type"] = "differential_execution_report"
    attach_evidence(package, "clm_own_0001", "evd_test_0004")
    rc, payload, _ = ctx.verify("diff-exec-as-proof", package)
    expect_invalid(case, rc, payload, "EVP-VR-14")
    case.require(
        "message names differential-execution evidence",
        any(
            "differential-execution" in e.get("message", "")
            for e in payload.get("errors", [])
        ),
        str(payload.get("errors")),
    )


def a10_runtime_check_backs_only_checked_runtime(ctx: Context, case: Case) -> None:
    package = seed()
    attach_evidence(package, "clm_type_0002", "evd_rc_0003")
    rc, payload, _ = ctx.verify("runtime-as-static", package)
    expect_invalid(case, rc, payload, "EVP-VR-14")
    case.require(
        "message names runtime_check evidence",
        any("runtime_check evidence" in e.get("message", "") for e in payload.get("errors", [])),
        str(payload.get("errors")),
    )


def a11_rejected_dominates(ctx: Context, case: Case) -> None:
    package = seed()
    rc, payload, _ = ctx.verify_path(BASE_PACKAGE)
    case.require("seed exit 0", rc == 0)
    entry = status_map(payload).get("clm_life_0008", {})
    case.require("rejected claim declared rejected", entry.get("declared_status") == "rejected", str(entry))
    case.require("rejected claim effective rejected", entry.get("effective_status") == "rejected", str(entry))
    target = claim(package, "clm_life_0008")
    case.require("rejected claim cites failed obligations", bool(target.get("failed_obligation_ids")))


def a12_unknown_dominates(ctx: Context, case: Case) -> None:
    rc, payload, _ = ctx.verify_path(BASE_PACKAGE)
    case.require("seed exit 0", rc == 0)
    entry = status_map(payload).get("clm_conc_0007", {})
    case.require("unknown claim declared unknown", entry.get("declared_status") == "unknown", str(entry))
    case.require("unknown claim effective unknown", entry.get("effective_status") == "unknown", str(entry))


def a13_valid_chain_ok(ctx: Context, case: Case) -> None:
    rc, payload, _ = ctx.verify_path(BASE_PACKAGE)
    case.require("seed chain exit 0", rc == 0, str(payload.get("errors")))
    statuses = status_map(payload)
    case.require(
        "dependency clm_test_0004 remains tested",
        statuses.get("clm_test_0004", {}).get("effective_status") == "tested",
        str(statuses.get("clm_test_0004")),
    )
    case.require(
        "dependent clm_mut_0005 remains tested",
        statuses.get("clm_mut_0005", {}).get("effective_status") == "tested",
        str(statuses.get("clm_mut_0005")),
    )
    package = seed()
    case.require(
        "clm_mut_0005 declares derived_from clm_test_0004",
        {"kind": "claim", "id": "clm_test_0004"} in claim(package, "clm_mut_0005")["derived_from"],
    )


def a14_cycle_rejected(ctx: Context, case: Case) -> None:
    package = seed()
    claim(package, "clm_test_0004")["derived_from"].append({"kind": "claim", "id": "clm_mut_0005"})
    rc, payload, _ = ctx.verify("cycle", package)
    expect_invalid(case, rc, payload, "ASR-E-DEP-CYCLE")
    case.require(
        "message reports the cycle path",
        any("clm_mut_0005 -> clm_test_0004 -> clm_mut_0005" in e.get("message", "")
            for e in payload.get("errors", [])),
        str(payload.get("errors")),
    )


def a15_transitive_invalidation(ctx: Context, case: Case) -> None:
    package = seed()
    evidence(package, "evd_test_0004")["status"] = "invalidated"
    rc, payload, _ = ctx.verify("transitive-invalidation", package)
    case.require("package stays structurally valid", payload.get("valid") is True, str(payload.get("errors")))
    statuses = status_map(payload)
    case.require(
        "invalidated evidence marks clm_test_0004 unknown",
        statuses.get("clm_test_0004", {}).get("effective_status") == "unknown",
        str(statuses.get("clm_test_0004")),
    )
    case.require(
        "transitive dependent clm_mut_0005 fails closed to unknown",
        statuses.get("clm_mut_0005", {}).get("effective_status") == "unknown",
        str(statuses.get("clm_mut_0005")),
    )
    case.require(
        "dependent carries dependency_not_established reason",
        statuses.get("clm_mut_0005", {}).get("reason_code") == "dependency_not_established",
        str(statuses.get("clm_mut_0005")),
    )


def a16_dependency_on_rejected_claim(ctx: Context, case: Case) -> None:
    package = seed()
    claim(package, "clm_own_0001")["derived_from"].append({"kind": "claim", "id": "clm_life_0008"})
    rc, payload, _ = ctx.verify("dep-on-rejected", package)
    case.require("package stays structurally valid", payload.get("valid") is True, str(payload.get("errors")))
    statuses = status_map(payload)
    case.require(
        "dependent of a rejected claim fails closed to unknown",
        statuses.get("clm_own_0001", {}).get("effective_status") == "unknown",
        str(statuses.get("clm_own_0001")),
    )
    case.require(
        "rejected dependency keeps rejected status",
        statuses.get("clm_life_0008", {}).get("effective_status") == "rejected",
        str(statuses.get("clm_life_0008")),
    )


def a17_dependency_on_pending_assumption_chain(ctx: Context, case: Case) -> None:
    package = seed()
    assumption(package, "asm_os_cap_01")["acceptance_state"] = "pending"
    rc, payload, _ = ctx.verify("dep-on-pending-assumption", package)
    case.require("package stays structurally valid", payload.get("valid") is True, str(payload.get("errors")))
    statuses = status_map(payload)
    case.require(
        "direct dependent clm_cap_0006 fails closed to unknown",
        statuses.get("clm_cap_0006", {}).get("effective_status") == "unknown",
        str(statuses.get("clm_cap_0006")),
    )
    case.require(
        "transitive dependent clm_conc_0007 fails closed to unknown",
        statuses.get("clm_conc_0007", {}).get("effective_status") == "unknown",
        str(statuses.get("clm_conc_0007")),
    )


def a18_source_revision_stale(ctx: Context, case: Case) -> None:
    rc, payload, _ = ctx.verify_path(BASE_PACKAGE, ["--source-revision", "rev-other-0002"])
    expect_invalid(case, rc, payload, "ASR-E-STALE")
    stale = payload.get("stale", [])
    package = seed()
    case.require("package itself is stale", "pkg_evd_0001" in stale, str(stale[:3]))
    case.require(
        "every claim is stale",
        all(c["claim_id"] in stale for c in package["claims"]),
        "missing=%s" % [c["claim_id"] for c in package["claims"] if c["claim_id"] not in stale],
    )
    case.require(
        "every evidence record is stale",
        all(e["evidence_id"] in stale for e in package["evidence"]),
        "missing=%s" % [e["evidence_id"] for e in package["evidence"] if e["evidence_id"] not in stale],
    )


def a19_tir_hash_mismatch(ctx: Context, case: Case) -> None:
    rc, payload, _ = ctx.verify_path(BASE_PACKAGE, ["--tir-hash", "0" * 64])
    expect_invalid(case, rc, payload, "ASR-E-TIR-HASH-MISMATCH")
    stale = payload.get("stale", [])
    case.require("package is stale after TIR hash mismatch", "pkg_evd_0001" in stale, str(stale[:3]))
    case.require("claim records are stale", len(stale) > 9, str(len(stale)))


def a20_revision_match_passes(ctx: Context, case: Case) -> None:
    package = seed()
    tir_digest = package["tir_hash"]["digest"]
    rc, payload, _ = ctx.verify_path(
        BASE_PACKAGE,
        ["--source-revision", package["source_revision"], "--tir-hash", tir_digest],
    )
    case.require("exit 0 with matching revision and tir hash", rc == 0, str(payload.get("errors")))
    case.require("valid is true", payload.get("valid") is True)
    case.require("stale list is empty", payload.get("stale") == [], str(payload.get("stale")))


def a21_revision_change_requires_rebind(ctx: Context, case: Case) -> None:
    package = seed()
    package["source_revision"] = "rev-new-0002"
    rc, payload, _ = ctx.verify("revision-package-only", package)
    expect_invalid(case, rc, payload, "EVP-VR-10")
    case.require(
        "claims and evidence still carry the old revision",
        any("source_revision" in e.get("message", "") for e in payload.get("errors", [])),
        str(payload.get("errors")[:2]),
    )


def a22_package_hash_reproducible_and_stable(ctx: Context, case: Case) -> None:
    package = seed()
    before = probe("digest", str(BASE_PACKAGE))
    recorded = package["package_hash"]["digest"]
    case.require("recorded digest equals recomputed digest", before == recorded, "%s vs %s" % (recorded, before))
    path1, refreshed1 = ctx.refresh("hash-stable-1", package)
    path2, refreshed2 = ctx.refresh("hash-stable-2", package)
    case.require(
        "canonical bytes identical across two refreshes",
        path1.read_bytes() == path2.read_bytes(),
    )
    variant = copy.deepcopy(package)
    variant["created_at"] = "2027-01-01T00:00:00Z"
    variant["supersedes"] = "pkg_evd_0000"
    variant["provenance"]["signature"] = "sig:base64:OTHER"
    variant["provenance"]["signed_at"] = "2027-01-01T00:00:00Z"
    for entry in evidence(variant, "evd_oper_0011")["operational"]["operational_log"]:
        entry["timestamp"] = "2027-01-01T00:00:00.000Z"
        entry["duration_ms"] = entry["duration_ms"] + 500
    case.require(
        "package_hash unchanged by created_at, provenance and operational_log",
        probe("digest", str(ctx.write_raw("hash-stable-variant", variant))) == before,
    )


def a23_package_hash_tamper(ctx: Context, case: Case) -> None:
    package = seed()
    claim(package, "clm_type_0002")["proposition"] += " (changed)"
    raw = ctx.write_raw("hash-tamper", package)
    rc, payload, _ = ctx.verify_path(raw)
    expect_invalid(case, rc, payload, "EVP-VR-11")
    case.require(
        "recorded package_hash does not match the changed body",
        any("package_hash" in e.get("message", "") for e in payload.get("errors", [])),
        str(payload.get("errors")),
    )


def a24_schema_closed_world(ctx: Context, case: Case) -> None:
    package = seed()
    package["unexpected_member"] = True
    rc, payload, _ = ctx.verify("unknown-member", package)
    expect_invalid(case, rc, payload, "EVP-VR-01")
    case.require(
        "message names the unknown field",
        any("unexpected_member" in e.get("message", "") for e in payload.get("errors", [])),
        str(payload.get("errors")),
    )
    package = seed()
    package["tir_hash"] = "0" * 64
    rc2, payload2, _ = ctx.verify("bare-digest", package)
    found = codes(payload2)
    case.require("bare digest string rejected", rc2 == 1 and payload2.get("valid") is False, "rc=%s" % rc2)
    case.require(
        "bare digest maps to EVP-VR-19 (digest record shape)",
        "EVP-VR-19" in found,
        "codes=%s" % found,
    )


def a25_duplicate_and_ordering(ctx: Context, case: Case) -> None:
    package = seed()
    package["claims"].append(copy.deepcopy(claim(package, "clm_own_0001")))
    rc, payload, _ = ctx.verify("duplicate-claim", package)
    expect_invalid(case, rc, payload, "EVP-VR-09")
    case.require(
        "message reports duplicate or ordering violation",
        any("duplicate" in e.get("message", "") or "sorted" in e.get("message", "")
            for e in payload.get("errors", [])),
        str(payload.get("errors")[:3]),
    )
    package = seed()
    package["claims"].reverse()
    raw = ctx.write_raw("unsorted-claims", package)
    rc2, payload2, _ = ctx.verify_path(raw)
    found2 = codes(payload2)
    case.require("unsorted claims list rejected", rc2 == 1 and payload2.get("valid") is False, "rc=%s" % rc2)
    case.require(
        "ordering violation maps to EVP-VR-09",
        "EVP-VR-09" in found2,
        "codes=%s" % found2,
    )
    case.require(
        "message reports sorted or duplicate violation",
        any("sorted" in e.get("message", "") or "order" in e.get("message", "") or "duplicate" in e.get("message", "")
            for e in payload2.get("errors", [])),
        str(payload2.get("errors")[:3]),
    )


def a26_mutation_score_record_valid(ctx: Context, case: Case) -> None:
    rc, payload, _ = run_json(ASSURANCE_BIN, ["mutation-report", str(MUTATION_VALID)])
    case.require("mutation-report exit 0", rc == 0, "rc=%s errors=%s" % (rc, payload.get("errors")))
    case.require("valid is true", payload.get("valid") is True)
    score = payload.get("mutation_score", {})
    case.require("aggregate mutation_score numerator is 17", score.get("numerator") == 17, str(score))
    case.require("aggregate mutation_score denominator is 19", score.get("denominator") == 19, str(score))
    total = payload.get("total", {})
    case.require("aggregate generated count is 20", total.get("generated") == 20, str(total))
    case.require("aggregate killed count is 17", total.get("killed") == 17, str(total))
    case.require("aggregate survived count is 2", total.get("survived") == 2, str(total))
    case.require("aggregate equivalent count is 1", total.get("equivalent") == 1, str(total))
    records = payload.get("records", [])
    case.require("one source record aggregated", len(records) == 1 and records[0].get("source") == "evd_mut_0005", str(records))
    valid_record = json.loads(MUTATION_VALID.read_text(encoding="utf-8"))
    case.require(
        "D-15 record declares survived mutant ids",
        valid_record["mutation"]["survived_mutant_ids"] == ["mut_0011", "mut_0014"],
    )


def a27_mutation_score_record_invalid(ctx: Context, case: Case) -> None:
    rc, payload, _ = run_json(ASSURANCE_BIN, ["mutation-report", str(MUTATION_INVALID)])
    case.require("invalid mutation report exit 1", rc == 1, "rc=%s" % rc)
    case.require("valid is false", payload.get("valid") is False)
    found = codes(payload)
    case.require("EVP-VR-13 present", "EVP-VR-13" in found, "codes=%s" % found)


def a28_evidence_digest_binding(ctx: Context, case: Case) -> None:
    package = seed()
    target = claim(package, "clm_own_0001")
    target["evidence_refs"][0]["output_digest"]["digest"] = "f" * 64
    rc, payload, _ = ctx.verify("digest-binding", package)
    expect_invalid(case, rc, payload, "EVP-VR-07")
    case.require(
        "message names the substituted output_digest",
        any("output_digest" in e.get("message", "") for e in payload.get("errors", [])),
        str(payload.get("errors")),
    )


def a29_campaign_report_declared_facts_valid(ctx: Context, case: Case) -> None:
    report = campaign_report()
    result = validate_campaign_report(ctx, report)
    case.require(
        "tracked campaign report passes the campaign validator",
        result.get("valid") is True and result.get("errors") == [],
        str(result.get("errors")),
    )
    case.require("record_kind is themis.evidence_record.v1", report.get("record_kind") == "themis.evidence_record.v1", str(report.get("record_kind")))
    case.require("evidence_kind is mutation", report.get("evidence_kind") == "mutation", str(report.get("evidence_kind")))
    case.require("evidence_type is mutation_test_report", report.get("evidence_type") == "mutation_test_report", str(report.get("evidence_type")))
    case.require(
        "status and assurance_status are tested only",
        report.get("status") == "tested" and report.get("assurance_status") == "tested",
        str((report.get("status"), report.get("assurance_status"))),
    )
    case.require("campaign id is campaign:E14:V1", report.get("campaign_id") == "campaign:E14:V1", str(report.get("campaign_id")))
    case.require("declared seed is seed=20270101-e14-v1", report.get("seed") == "seed=20270101-e14-v1", str(report.get("seed")))
    case.require(
        "measured revision is a 40 hex commit",
        re.fullmatch(r"[0-9a-f]{40}", report.get("measured_revision", "")) is not None,
        str(report.get("measured_revision")),
    )
    case.require(
        "tracked report sha256 matches DR-ASR-D15 revision 3 Annex A",
        hashlib.sha256(CAMPAIGN_REPORT.read_bytes()).hexdigest()
        == CAMPAIGN_REPORT_SHA256,
        hashlib.sha256(CAMPAIGN_REPORT.read_bytes()).hexdigest(),
    )
    case.require(
        "report measured revision matches DR-ASR-D15 revision 3 Annex A",
        report.get("measured_revision") == CAMPAIGN_MEASURED_REVISION,
        str(report.get("measured_revision")),
    )
    operator_set = report["mutation_operator_set"]
    case.require(
        "operator set is ops-assurance-v1 version 1.0",
        operator_set.get("operator_set_id") == "ops-assurance-v1" and operator_set.get("version") == "1.0",
        str((operator_set.get("operator_set_id"), operator_set.get("version"))),
    )
    operators = operator_set.get("operators", [])
    names = [operator.get("name") for operator in operators]
    case.require(
        "six declared operators in DR Annex A order",
        names == ["drop-guard", "invert-condition", "weaken-boundary", "swap-verdict-status", "drop-finding", "swap-mapping-key"],
        str(names),
    )
    defaults = [operator for operator in operators if operator.get("default") is True]
    non_defaults = [operator for operator in operators if operator.get("default") is False]
    case.require("five default operators", len(defaults) == 5, str([operator.get("name") for operator in defaults]))
    case.require("one non-default operator", len(non_defaults) == 1, str([operator.get("name") for operator in non_defaults]))
    case.require(
        "non-default operator carries a non-empty rationale",
        bool((non_defaults[0].get("rationale") or "").strip()),
        str(non_defaults[0]),
    )
    case.require(
        "every operator carries a non-empty definition",
        all(bool((operator.get("definition") or "").strip()) for operator in operators),
    )
    equivalent_policy = report["equivalent_mutant_policy"]
    triage = equivalent_policy.get("triage_rule", "")
    case.require(
        "equivalent-mutant policy declares the triage rule with survivor and justification clauses",
        "unclassified surviving mutant counts as survived" in triage and "justification" in triage,
        triage[:120],
    )
    case.require(
        "equivalent-mutant policy has zero exclusions",
        equivalent_policy.get("exclusions") == [],
        str(equivalent_policy.get("exclusions")),
    )
    classes = report.get("classes", [])
    case.require("exactly three target classes", len(classes) == 3, str(len(classes)))
    targets = sorted(item.get("target_class") for item in classes)
    case.require("class target classes are the three V1 classes", targets == CAMPAIGN_CLASSES, str(targets))
    case.require("target_classes lists the three V1 classes", sorted(report.get("target_classes", [])) == CAMPAIGN_CLASSES, str(report.get("target_classes")))
    scope_targets = sorted(report.get("scope_targets", []))
    case.require(
        "scope_targets are the three declared class targets",
        scope_targets
        == ["themis-translate:claim-mapping:v1", "themis-translate:validate:tctl:v1", "themis-verify:ruleset:v3"],
        str(scope_targets),
    )
    case.require(
        "tracked report scope does not name application code",
        all("application_code" not in target for target in report.get("scope_targets", [])),
        str(report.get("scope_targets")),
    )
    case.require(
        "every class domain is the legal E0a code trans",
        all(item.get("domain") == "trans" for item in classes),
        str({item["target_class"]: item.get("domain") for item in classes}),
    )
    generated = sum(item["mutants_generated"] for item in classes)
    killed = sum(item["mutants_killed"] for item in classes)
    survived = sum(item["mutants_survived"] for item in classes)
    equivalent = sum(item["mutants_equivalent"] for item in classes)
    case.require(
        "aggregate counts match the recorded E14 V1 full-coverage campaign",
        (generated, killed, survived, equivalent) == CAMPAIGN_TOTAL_COUNTS,
        str((generated, killed, survived, equivalent)),
    )
    totals = report["totals"]
    case.require(
        "totals match the class sums",
        (totals["mutants_generated"], totals["mutants_killed"], totals["mutants_survived"], totals["mutants_equivalent"]) == (generated, killed, survived, equivalent),
        str(totals),
    )
    total_score = totals["mutation_score"]
    case.require(
        "totals.mutation_score is killed/(generated - equivalent)",
        (total_score["numerator"], total_score["denominator"]) == (killed, generated - equivalent),
        str(total_score),
    )
    output = report["output"]
    case.require(
        "output counts match totals",
        (output["mutants_generated"], output["mutants_killed"], output["mutants_survived"], output["mutants_equivalent"]) == (generated, killed, survived, equivalent),
        str(output),
    )
    case.require(
        "output.mutation_score is killed/(generated - equivalent)",
        output.get("mutation_score") == "%d/%d" % (killed, generated - equivalent),
        str(output.get("mutation_score")),
    )
    durations = [item["duration_ms"] for item in classes]
    case.require("class durations are positive", all(value > 0 for value in durations), str(durations))
    case.require(
        "class durations match DR rev 3 Annex A",
        {item["target_class"]: item["duration_ms"] for item in classes}
        == CAMPAIGN_CLASS_DURATIONS,
        str({item["target_class"]: item["duration_ms"] for item in classes}),
    )
    case.require(
        "campaign duration covers the class durations and totals.duration_ms",
        report["duration_ms"] == totals["duration_ms"] == CAMPAIGN_TOTAL_DURATION
        and report["duration_ms"] >= sum(durations),
        "%s vs %s vs %s" % (report["duration_ms"], sum(durations), totals["duration_ms"]),
    )
    for item in classes:
        klass = item["target_class"]
        cls_generated = item["mutants_generated"]
        cls_killed = item["mutants_killed"]
        cls_survived = item["mutants_survived"]
        cls_equivalent = item["mutants_equivalent"]
        score = item["mutation_score"]
        case.require(
            "%s counts add up killed + survived + equivalent = generated" % klass,
            cls_killed + cls_survived + cls_equivalent == cls_generated,
            "%d + %d + %d vs %d" % (cls_killed, cls_survived, cls_equivalent, cls_generated),
        )
        case.require("%s score numerator is mutants_killed" % klass, score["numerator"] == cls_killed, str(score))
        case.require(
            "%s score denominator is generated - equivalent and >= 1" % klass,
            score["denominator"] == cls_generated - cls_equivalent and score["denominator"] >= 1,
            str(score),
        )
        case.require(
            "%s survived_mutant_ids length matches survived count" % klass,
            len(item["survived_mutant_ids"]) == cls_survived,
            str(len(item["survived_mutant_ids"])),
        )
        case.require(
            "%s excluded_equivalent_mutant_ids length matches equivalent count" % klass,
            len(item["excluded_equivalent_mutant_ids"]) == cls_equivalent,
            str(item["excluded_equivalent_mutant_ids"]),
        )


def a30_campaign_evidence_records_e0a(ctx: Context, case: Case) -> None:
    report = campaign_report()
    classes = {item["target_class"]: item for item in report["classes"]}
    expected = dict(CAMPAIGN_COUNTS)
    paths = []
    for klass, (gen, kill, surv, equiv) in sorted(expected.items()):
        payload = project_mutation_payload(classes[klass])
        case.require(
            "%s projected payload carries every E0a required field" % klass,
            all(field in payload for field in MUTATION_RECORD_REQUIRED),
            str(sorted(payload.keys())),
        )
        case.require(
            "%s projected payload uses the legal E0a domain trans" % klass,
            payload.get("domain") == "trans",
            str(payload.get("domain")),
        )
        path = ctx.write_raw("evd-" + klass, mutation_evidence_record("evd_mut_e14_" + klass, payload))
        paths.append(path)
        rc, result, _ = run_json(ASSURANCE_BIN, ["mutation-report", str(path)])
        case.require("%s E0a evidence record exits 0" % klass, rc == 0, "rc=%s errors=%s" % (rc, result.get("errors")))
        case.require("%s E0a evidence record valid true" % klass, result.get("valid") is True and result.get("errors") == [], str(result.get("errors")))
        score = result.get("mutation_score", {})
        case.require("%s E0a score is killed/(generated - equivalent)" % klass, (score.get("numerator"), score.get("denominator")) == (kill, gen - equiv), str(score))
        total = result.get("total", {})
        case.require(
            "%s E0a counts preserved" % klass,
            (total.get("generated"), total.get("killed"), total.get("survived"), total.get("equivalent")) == (gen, kill, surv, equiv),
            str(total),
        )
    rc, result, _ = run_json(ASSURANCE_BIN, ["mutation-report"] + [str(path) for path in paths])
    case.require("real campaign records aggregate exit 0", rc == 0 and result.get("valid") is True, str(result.get("errors")))
    total = result["total"]
    case.require(
        "aggregate counts across all three V1 classes",
        (total["generated"], total["killed"], total["survived"], total["equivalent"])
        == CAMPAIGN_TOTAL_COUNTS,
        str(total),
    )
    score = result["mutation_score"]
    case.require(
        "aggregate score is killed/(generated - equivalent)",
        (score["numerator"], score["denominator"])
        == (CAMPAIGN_TOTAL_COUNTS[1], CAMPAIGN_TOTAL_COUNTS[0] - CAMPAIGN_TOTAL_COUNTS[3]),
        str(score),
    )
    records = result.get("records", [])
    case.require("three records reported", len(records) == 3, str(records))
    case.require(
        "records cover all three V1 classes",
        sorted(record.get("source") for record in records) == ["evd_mut_e14_claim_mapping_rules", "evd_mut_e14_tctl_validator_rules", "evd_mut_e14_verifier_rules"],
        str([record.get("source") for record in records]),
    )


def a31_campaign_score_formula_mismatch_invalid(ctx: Context, case: Case) -> None:
    report = campaign_report()
    klass = find(report["classes"], "target_class", "claim_mapping_rules")
    payload = project_mutation_payload(klass)
    numerator_bad = copy.deepcopy(payload)
    numerator_bad["mutation_score"]["numerator"] = payload["mutants_killed"] + 1
    rc, result, _ = run_json(ASSURANCE_BIN, ["mutation-report", str(ctx.write_raw("bad-numerator", mutation_evidence_record("evd_bad_num", numerator_bad)))])
    case.require("numerator mismatch exits 1", rc == 1, "rc=%s" % rc)
    case.require("numerator mismatch valid false", result.get("valid") is False)
    case.require("numerator mismatch reports EVP-VR-13", "EVP-VR-13" in codes(result), str(codes(result)))
    case.require(
        "numerator mismatch message names mutants_killed (%d)" % payload["mutants_killed"],
        any(
            "numerator must equal mutants_killed (%d)" % payload["mutants_killed"] in error.get("message", "")
            for error in result.get("errors", [])
        ),
        str(result.get("errors")),
    )
    denominator_bad = copy.deepcopy(payload)
    denominator_bad["mutation_score"]["denominator"] = payload["mutants_generated"] - 1
    rc, result, _ = run_json(ASSURANCE_BIN, ["mutation-report", str(ctx.write_raw("bad-denominator", mutation_evidence_record("evd_bad_den", denominator_bad)))])
    case.require("denominator mismatch exits 1", rc == 1, "rc=%s" % rc)
    case.require("denominator mismatch valid false", result.get("valid") is False)
    case.require("denominator mismatch reports EVP-VR-13", "EVP-VR-13" in codes(result), str(codes(result)))
    expected_denominator = payload["mutants_generated"] - payload["mutants_equivalent"]
    case.require(
        "denominator mismatch message names generated - equivalent (%d)" % expected_denominator,
        any(
            "denominator must equal generated - equivalent (%d)" % expected_denominator in error.get("message", "")
            for error in result.get("errors", [])
        ),
        str(result.get("errors")),
    )
    mutated_report = copy.deepcopy(report)
    find(mutated_report["classes"], "target_class", "claim_mapping_rules")["mutation_score"]["numerator"] = 14
    validator = validate_campaign_report(ctx, mutated_report)
    case.require("campaign validator rejects a report whose score does not match counts", validator.get("valid") is False, str(validator))
    case.require(
        "campaign validator error names mutation_score numerator",
        any("mutation_score numerator must equal mutants_killed" in message for message in validator.get("errors", [])),
        str(validator.get("errors")),
    )


def a32_campaign_equivalent_without_justification_invalid(ctx: Context, case: Case) -> None:
    report = campaign_report()
    klass = find(report["classes"], "target_class", "claim_mapping_rules")
    base = project_mutation_payload(klass)
    for label, justification in (("empty", ""), ("null", None)):
        payload = copy.deepcopy(base)
        payload["mutants_equivalent"] = 1
        payload["excluded_equivalent_mutant_ids"] = ["mut_map_eq_01"]
        payload["equivalent_mutant_policy"]["exclusions"] = [
            {"mutant_id": "mut_map_eq_01", "justification": justification}
        ]
        payload["mutants_survived"] = base["mutants_survived"] - 1
        payload["survived_mutant_ids"] = base["survived_mutant_ids"][:-1]
        payload["mutation_score"] = {
            "numerator": base["mutants_killed"],
            "denominator": base["mutants_generated"] - 1,
        }
        path = ctx.write_raw("eq-%s" % label, mutation_evidence_record("evd_eq_" + label, payload))
        rc, result, _ = run_json(ASSURANCE_BIN, ["mutation-report", str(path)])
        case.require("equivalent exclusion with %s justification exits 1" % label, rc == 1, "rc=%s errors=%s" % (rc, result.get("errors")))
        case.require("equivalent exclusion with %s justification valid false" % label, result.get("valid") is False)
        case.require("equivalent exclusion with %s justification reports EVP-VR-13" % label, "EVP-VR-13" in codes(result), str(codes(result)))
        case.require(
            "equivalent exclusion with %s justification message names mut_map_eq_01 and justification" % label,
            any(
                "mut_map_eq_01" in error.get("message", "") and "justification" in error.get("message", "")
                for error in result.get("errors", [])
            ),
            str(result.get("errors")),
        )


def a33_campaign_scope_application_code_invalid(ctx: Context, case: Case) -> None:
    report = campaign_report()
    mutated = copy.deepcopy(report)
    find(mutated["classes"], "target_class", "verifier_rules")["target_class"] = "application_code"
    result = validate_campaign_report(ctx, mutated)
    case.require("report naming application_code as a target class is rejected", result.get("valid") is False, str(result))
    case.require(
        "validator error states the V1 report must not name application_code in scope",
        any("V1 report must not name application_code in scope" in message for message in result.get("errors", [])),
        str(result.get("errors")),
    )
    case.require(
        "validator error states the missing V1 target class verifier_rules",
        any("report is missing V1 target class verifier_rules" in message for message in result.get("errors", [])),
        str(result.get("errors")),
    )


def a34_campaign_scope_targets_application_code_invalid(ctx: Context, case: Case) -> None:
    report = campaign_report()
    class_scope = copy.deepcopy(report)
    find(class_scope["classes"], "target_class", "verifier_rules")["scope_targets"] = [
        "application_code:compiler/crates/verify"
    ]
    result = validate_campaign_report(ctx, class_scope)
    case.require("report class scope_targets naming application_code is rejected", result.get("valid") is False, str(result))
    case.require(
        "validator error names the offending class scope_targets entry",
        any(
            "V1 report scope_targets must not name application_code" in message
            and "application_code:compiler/crates/verify" in message
            for message in result.get("errors", [])
        ),
        str(result.get("errors")),
    )
    root_scope = copy.deepcopy(report)
    root_scope["scope_targets"] = ["themis-verify:ruleset:v3", "APPLICATION_CODE:compiler/crates/verify"]
    result = validate_campaign_report(ctx, root_scope)
    case.require("report root scope_targets naming application_code is rejected", result.get("valid") is False, str(result))
    case.require(
        "root scope_targets rejection is case-insensitive",
        any(
            "V1 report scope_targets must not name application_code" in message
            and "APPLICATION_CODE:compiler/crates/verify" in message
            for message in result.get("errors", [])
        ),
        str(result.get("errors")),
    )
    klass = find(report["classes"], "target_class", "verifier_rules")
    base = project_mutation_payload(klass)
    for label, entry in (
        ("pure", "application_code:compiler/crates/verify"),
        ("mixed", "themis-verify:ruleset:v2"),
        ("upper", "Application_Code:obc"),
    ):
        payload = copy.deepcopy(base)
        payload["scope_targets"] = [entry] if label != "mixed" else [entry, "application_code:obc"]
        path = ctx.write_raw("scope-" + label, mutation_evidence_record("evd_scope_" + label, payload))
        rc, result, _ = run_json(ASSURANCE_BIN, ["mutation-report", str(path)])
        case.require("assurance payload with application_code scope_targets %s exits 1" % label, rc == 1, "rc=%s errors=%s" % (rc, result.get("errors")))
        case.require("assurance payload with application_code scope_targets %s valid false" % label, result.get("valid") is False)
        case.require(
            "assurance payload with application_code scope_targets %s reports EVP-VR-13" % label,
            "EVP-VR-13" in codes(result),
            str(codes(result)),
        )
        case.require(
            "assurance payload with application_code scope_targets %s message names the entry" % label,
            any(
                "scope_targets entry" in error.get("message", "")
                and "names application_code" in error.get("message", "")
                for error in result.get("errors", [])
            ),
            str(result.get("errors")),
        )


def a35_campaign_full_rule_coverage_and_scope_decision(ctx: Context, case: Case) -> None:
    """The E14 V1 report covers the declared rule inventory of all three V1
    target classes and records the DECIDED application-code scope decision
    with its measured cost basis."""
    report = campaign_report()
    classes = {item["target_class"]: item for item in report["classes"]}
    expected_tctl = ["TRP-VR-%02d" % index for index in range(1, 21)] + [
        "TCTL-AMBIGUOUS-WORDING",
        "TCTL-UNKNOWN-TERM",
        "TCTL-DEPRECATED-TERM",
        "TCTL-BANNED-TERM",
        "TCTL-STATUS-WORDING",
        "TCTL-STATUS-TERM-MISMATCH",
        "TCTL-MISSING-REF",
        "TCTL-MISSING-COVERAGE",
        "TCTL-MISSING-ASSUMPTION",
        "TCTL-MISSING-LIMITATION",
        "TCTL-COMPLETENESS-UNSUPPORTED",
        "TCTL-INCONSISTENT-NAME",
        "TCTL-REVISION-MISMATCH",
        "TCTL-REG-JSON",
        "TCTL-REG-FIELD",
        "TCTL-REG-DEFINITION",
        "TCTL-REG-DUPLICATE-ID",
        "TCTL-REG-STATUS",
        "TCTL-REG-DEPRECATED-SINCE",
        "TCTL-REG-CHANGELOG",
    ]
    total_declared = 0
    for klass, item in sorted(classes.items()):
        expected = CAMPAIGN_RULE_COUNTS[klass]
        coverage = item.get("rule_coverage", [])
        mutant_rules = {}
        for mutant in item.get("mutants", []):
            rule_id = mutant.get("rule_id")
            case.require("%s mutant %s carries a rule_id" % (klass, mutant.get("id")), bool(rule_id), str(mutant.get("id")))
            mutant_rules.setdefault(rule_id, []).append(mutant.get("id"))
        case.require(
            "%s declares %d rules and reports rules_declared/rules_covered both %d" % (klass, expected, expected),
            item.get("rules_declared") == expected and item.get("rules_covered") == expected,
            str((item.get("rules_declared"), item.get("rules_covered"))),
        )
        case.require(
            "%s rule_coverage has one entry per declared rule" % klass,
            len(coverage) == expected and len(mutant_rules) == expected,
            str((len(coverage), len(mutant_rules))),
        )
        coverage_by_rule = {entry.get("rule_id"): entry for entry in coverage}
        case.require(
            "%s rule_coverage matches the mutants carrying each rule_id" % klass,
            sorted(coverage_by_rule.keys()) == sorted(mutant_rules.keys())
            and all(
                coverage_by_rule[rule].get("mutant_ids") == ids
                and coverage_by_rule[rule].get("mutants_generated") == len(ids)
                for rule, ids in mutant_rules.items()
            ),
            str(sorted(set(coverage_by_rule.keys()) ^ set(mutant_rules.keys()))),
        )
        fully_killed = sum(
            1
            for entry in coverage
            if entry.get("mutants_generated", 0) > 0
            and entry.get("mutants_killed") == entry.get("mutants_generated")
        )
        case.require(
            "%s rules_fully_killed equals the coverage entries with all mutants killed" % klass,
            item.get("rules_fully_killed") == fully_killed,
            str((item.get("rules_fully_killed"), fully_killed)),
        )
        total_declared += expected
    case.require(
        "tctl_validator_rules covers the closed TRP-VR-01..20 and TCTL-* rule set",
        sorted(entry.get("rule_id") for entry in classes["tctl_validator_rules"]["rule_coverage"])
        == sorted(expected_tctl),
        str(sorted(entry.get("rule_id") for entry in classes["tctl_validator_rules"]["rule_coverage"])),
    )
    case.require(
        "claim_mapping_rules covers the declared MAP-* mapping rule inventory",
        all(entry.get("rule_id", "").startswith("MAP-") for entry in classes["claim_mapping_rules"]["rule_coverage"]),
        str(sorted(entry.get("rule_id") for entry in classes["claim_mapping_rules"]["rule_coverage"])[:5]),
    )
    case.require(
        "verifier_rules covers the declared verifier rule inventory of the v3 ruleset",
        all(entry.get("rule_id", "").startswith(("OWN-", "LIFE-", "RGN-", "SCP-", "CONC-", "EFF-", "CAP-", "ERR-", "EXH-", "ABI-", "VERDICT-")) for entry in classes["verifier_rules"]["rule_coverage"]),
        str(sorted(entry.get("rule_id") for entry in classes["verifier_rules"]["rule_coverage"])[:5]),
    )
    summary = report.get("rule_coverage", {})
    case.require(
        "root rule_coverage declares every rule covered with no uncovered rule",
        summary.get("rules_declared") == total_declared
        and summary.get("rules_covered") == total_declared
        and summary.get("uncovered_rule_ids") == []
        and sorted(summary.get("classes", {}).keys()) == CAMPAIGN_CLASSES,
        str(summary),
    )
    scope = report.get("scope_decision", {})
    case.require(
        "scope_decision records DR-ASR-D15 revision 3 as decided",
        scope.get("decision_record") == "DR-ASR-D15"
        and scope.get("decision_revision") == 3
        and scope.get("status") == "decided"
        and sorted(scope.get("gated_classes", [])) == CAMPAIGN_CLASSES,
        str(scope),
    )
    application = scope.get("application_code", {})
    case.require(
        "scope_decision records application code as out of scope and not gated",
        application.get("in_scope") is False
        and application.get("gated") is False
        and application.get("status") == "out_of_scope"
        and all(bool((application.get(key) or "").strip()) for key in ("rationale", "basis", "reopen_condition")),
        str(application),
    )
    case.require(
        "scope_decision application-code rationale cites the closed three-class V1 scope",
        "closed three-class set" in application.get("rationale", ""),
        application.get("rationale", ""),
    )
    cost = scope.get("cost_basis", {})
    totals = report["totals"]
    case.require(
        "scope_decision cost_basis equals the measured campaign totals",
        all(cost.get(key) == totals.get(key) for key in ("mutants_generated", "mutants_killed", "mutants_survived", "mutants_equivalent", "duration_ms"))
        and cost.get("test_command_invocations") == totals.get("mutants_generated"),
        str((cost, totals)),
    )
    case.require(
        "scope_decision cost_basis carries one measured entry per gated class",
        sorted(entry.get("target_class") for entry in cost.get("classes", [])) == CAMPAIGN_CLASSES
        and all(entry.get("duration_ms") == classes[entry["target_class"]]["duration_ms"] for entry in cost.get("classes", [])),
        str(cost.get("classes")),
    )
    case.require(
        "no application_code target class or scope target is published",
        all("application_code" not in entry.get("target_class", "") for entry in report["classes"])
        and all("application_code" not in target.lower() for target in report.get("scope_targets", [])),
        str(report.get("scope_targets")),
    )


CASES = [
    (a01_seed_valid_and_hash_reproducible, "A01", "Seed fixture validates; package hash reproduces and is stable", "THEMIS-EVIDENCE-001 13 EVP-01, EVP-11; GATE-07"),
    (a02_eight_statuses_roundtrip, "A02", "All eight statuses roundtrip with declared status equal to effective", "THEMIS-EVIDENCE-001 4, 5; THEMIS-ASSURANCE-SPEC-001 20.5"),
    (a03_status_basis_missing_checker, "A03", "status_basis missing checker_id on proven_static rejected", "THEMIS-EVIDENCE-001 12 EVP-VR-04; 13 EVP-02"),
    (a04_not_applicable_missing_rule_id, "A04", "not_applicable with missing rule_id fails closed", "THEMIS-EVIDENCE-001 12 EVP-VR-05, EVP-VR-15; D-14"),
    (a05_not_applicable_unresolved_rule, "A05", "not_applicable with unresolvable rule_id fails closed to unknown", "THEMIS-EVIDENCE-001 12 EVP-VR-15; 13 EVP-03"),
    (a06_not_applicable_non_tool_basis, "A06", "not_applicable with non-tool basis_kind rejected", "THEMIS-EVIDENCE-001 12 EVP-VR-04; 13 EVP-02"),
    (a07_mutation_never_backs_proven_static, "A07", "Mutation evidence cannot back proven_static", "THEMIS-EVIDENCE-001 12 EVP-VR-13, EVP-VR-14; D-15"),
    (a08_tv_never_backs_proven_static, "A08", "Translation-validation evidence cannot back proven_static", "THEMIS-EVIDENCE-001 12 EVP-VR-14; 13 EVP-04"),
    (a09_differential_backs_at_most_tested, "A09", "Differential-execution evidence backs at most tested", "THEMIS-EVIDENCE-001 12 EVP-VR-14"),
    (a10_runtime_check_backs_only_checked_runtime, "A10", "Runtime-check evidence backs only checked_runtime", "THEMIS-EVIDENCE-001 12 EVP-VR-14"),
    (a11_rejected_dominates, "A11", "Rejected status dominates and stays rejected", "THEMIS-EVIDENCE-001 10.4, 12 EVP-VR-16"),
    (a12_unknown_dominates, "A12", "Unknown status dominates and stays unknown", "THEMIS-EVIDENCE-001 10.4, 12 EVP-VR-16"),
    (a13_valid_chain_ok, "A13", "Valid dependency chain keeps established statuses", "THEMIS-EVIDENCE-001 10.1, 10.4"),
    (a14_cycle_rejected, "A14", "Dependency cycle rejected with ASR-E-DEP-CYCLE and cycle path", "THEMIS-EVIDENCE-001 10.2, 12 EVP-VR-08; 13 EVP-08"),
    (a15_transitive_invalidation, "A15", "Invalidated evidence propagates transitively to unknown", "THEMIS-EVIDENCE-001 10.3, 10.4; 13 EVP-09, EVP-15"),
    (a16_dependency_on_rejected_claim, "A16", "Dependent of a rejected claim fails closed to unknown", "THEMIS-EVIDENCE-001 10.3, 10.4; 13 EVP-09"),
    (a17_dependency_on_pending_assumption_chain, "A17", "Pending assumption invalidates direct and transitive dependents", "THEMIS-EVIDENCE-001 10.3, 12 EVP-VR-17; 13 EVP-09"),
    (a18_source_revision_stale, "A18", "Changed source_revision marks package, claims and evidence stale", "THEMIS-EVIDENCE-001 3, 12 EVP-VR-10; 13 EVP-10"),
    (a19_tir_hash_mismatch, "A19", "TIR hash mismatch rejected with ASR-E-TIR-HASH-MISMATCH", "THEMIS-EVIDENCE-001 3, 12 EVP-VR-10; 13 EVP-10"),
    (a20_revision_match_passes, "A20", "Matching revision and TIR hash verify with empty stale list", "THEMIS-EVIDENCE-001 3.1, 12 EVP-VR-10"),
    (a21_revision_change_requires_rebind, "A21", "Package revision change without record rebind rejected", "THEMIS-EVIDENCE-001 12 EVP-VR-10"),
    (a22_package_hash_reproducible_and_stable, "A22", "Package hash reproducible twice and stable across non-semantic fields", "THEMIS-EVIDENCE-001 9, 12 EVP-VR-11; 13 EVP-11"),
    (a23_package_hash_tamper, "A23", "Changed proposition without package hash recompute rejected", "THEMIS-EVIDENCE-001 9, 12 EVP-VR-11"),
    (a24_schema_closed_world, "A24", "Closed-world schema rejects unknown member and bare digest", "THEMIS-EVIDENCE-001 12 EVP-VR-01, EVP-VR-19; 13 EVP-02"),
    (a25_duplicate_and_ordering, "A25", "Duplicate claim_id and unsorted claims rejected", "THEMIS-EVIDENCE-001 12 EVP-VR-09"),
    (a26_mutation_score_record_valid, "A26", "Mutation score record validates with exact rational aggregates", "THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; D-15; 13 EVP-12"),
    (a27_mutation_score_record_invalid, "A27", "Mutation score record with inconsistent counts rejected", "THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; D-15"),
    (a28_evidence_digest_binding, "A28", "Substituted evidence_ref output_digest rejected", "THEMIS-EVIDENCE-001 12 EVP-VR-07; 13 EVP-07"),
    (a29_campaign_report_declared_facts_valid, "A29", "Tracked E14 full-rule-coverage campaign report validates; operator set, equivalent policy, counts, score formula, scope and duration match DR-ASR-D15 revision 3 Annex A and the report hash is pinned", "THEMIS-EVIDENCE-001 7.3; DR-ASR-D15 rev 3 A.1; D-15; MUT-16"),
    (a30_campaign_evidence_records_e0a, "A30", "Real campaign mutation payloads of all three V1 classes validate as E0a mutation evidence records and aggregate to 118/129", "THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; DR-ASR-D15 rev 3 A.1; MUT-01, MUT-03, MUT-06"),
    (a31_campaign_score_formula_mismatch_invalid, "A31", "Campaign payload with score numerator or denominator off the killed/(generated-equivalent) formula rejected", "THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; DR-ASR-D15 MUT-06"),
    (a32_campaign_equivalent_without_justification_invalid, "A32", "Equivalent mutant excluded without a non-empty justification rejected", "THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; DR-ASR-D15 MUT-03, MUT-04"),
    (a33_campaign_scope_application_code_invalid, "A33", "Campaign report naming application_code as a target class rejected for the V1 gate", "DR-ASR-D15 V1 mutation scope, MUT-11; THEMIS-EVIDENCE-001 7.3"),
    (a34_campaign_scope_targets_application_code_invalid, "A34", "Campaign report class or root scope_targets naming application_code rejected by the report validator and by the E0a mutation payload validator (EVP-VR-13)", "DR-ASR-D15 rev 3 V1 mutation scope, MUT-11; THEMIS-EVIDENCE-001 7.3"),
    (a35_campaign_full_rule_coverage_and_scope_decision, "A35", "E14 V1 campaign covers the full declared rule inventory of all three target classes and records the DECIDED application-code scope decision with its measured cost basis", "DR-ASR-D15 rev 3 A.1; THEMIS-EVIDENCE-001 7.3; MUT-11, MUT-16"),
]


def sanitize(value: str) -> str:
    root = str(ROOT)
    return value.replace(root, "<repo>")


def main() -> int:
    global TMP_ROOT, PROBE_BIN
    if any(ord(ch) > 127 for ch in Path(__file__).read_text(encoding="utf-8")):
        sys.stderr.write("suite source must be ASCII only\n")
        return 2
    TMP_ROOT = tempfile.mkdtemp(prefix="themis-assurance-suite-")
    try:
        ensure_binaries()
        PROBE_BIN = build_probe()
        ctx = Context()
        records = []
        passed = 0
        failed = 0
        for function, case_id, title, spec in CASES:
            case = Case(case_id, title, spec)
            error = ""
            try:
                function(ctx, case)
            except CaseFailure as failure:
                error = sanitize(str(failure))
            except Exception as exc:  # noqa: BLE001 - report any harness error as a failure
                error = sanitize("%s: %s" % (type(exc).__name__, exc))
            ok = not error and all(check[1] for check in case.checks)
            if ok:
                passed += 1
                print("PASS %s %s" % (case_id, title))
            else:
                failed += 1
                print("FAIL %s %s: %s" % (case_id, title, error or "check failed"))
                for description, good, detail in case.checks:
                    if not good:
                        print("     - %s [%s]" % (description, detail))
            records.append(
                {
                    "case_id": case_id,
                    "title": title,
                    "spec": spec,
                    "result": "PASS" if ok else "FAIL",
                    "checks": len(case.checks),
                    "error": error,
                }
            )
        total = len(records)
        print("")
        print("ALL %d CASES PASS" % total if failed == 0 else "%d/%d CASES PASS, %d FAILED" % (passed, total, failed))
        summary = {
            "suite": "assurance",
            "total": total,
            "passed": passed,
            "failed": failed,
            "cases": records,
        }
        RESULTS_JSON.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        lines = [
            "# Evidence package assurance suite results",
            "",
            "Deterministic record of the last run; no timestamps, paths or process ids.",
            "",
            "- Total: %d" % total,
            "- Passed: %d" % passed,
            "- Failed: %d" % failed,
            "",
            "| Case | Title | Result | Checks | Spec |",
            "|---|---|---|---|---|",
        ]
        for record in records:
            lines.append(
                "| %s | %s | %s | %d | %s |"
                % (record["case_id"], record["title"], record["result"], record["checks"], record["spec"])
            )
        lines.append("")
        RESULTS_MD.write_text("\n".join(lines), encoding="utf-8")
        return 0 if failed == 0 else 1
    finally:
        if TMP_ROOT and Path(TMP_ROOT).exists():
            shutil.rmtree(TMP_ROOT, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
