# SPDX-License-Identifier: Apache-2.0
"""Independent conformance suite for the Stage E fail-closed promotion policy
engine (THEMIS-POLICY-001) driven through the released `themis-policy` binary
and a small public-API probe for package/policy hash refresh.

Run from any directory:

    python3 tests/policy/run_policy_suite.py

The suite starts from the published fixtures under spec/policy/fixtures,
mutates policy, evaluation input or evidence package per case, refreshes the
package hash (or policy hash and policy signature digests) through the probe
(`tests/policy/probe`, public library API only) and asserts the JSON summary
and the machine-readable decision record from `themis-policy evaluate`,
`validate-policy` and `verify-decision`. It never modifies compiler sources,
specs or fixtures.

ASCII only, Python standard library only. Writes deterministic RESULTS.json
and RESULTS.md next to this script (no timestamps, no absolute paths).
"""

from __future__ import annotations

import copy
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
POLICY_BIN = COMPILER_DIR / "target" / "debug" / "themis-policy"
PROBE_MANIFEST = HERE / "probe" / "Cargo.toml"
FIXTURES = ROOT / "spec" / "policy" / "fixtures"
RESULTS_JSON = HERE / "RESULTS.json"
RESULTS_MD = HERE / "RESULTS.md"

NOW = "2026-12-31T12:10:00Z"
NOW_LATER = "2026-12-31T12:11:00Z"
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
    run_cargo(["build", "-p", "themis-policy"], COMPILER_DIR)
    if not POLICY_BIN.exists():
        raise SystemExit("missing binary after build: %s" % POLICY_BIN)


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
    probe = target_dir / "debug" / "policy-qa-probe"
    if not probe.exists():
        raise SystemExit("probe binary missing after build")
    return probe


def run_json(args: list[str]) -> tuple[int, dict, str]:
    result = subprocess.run([str(POLICY_BIN)] + args, capture_output=True, text=True, timeout=60)
    stdout = result.stdout.strip()
    try:
        payload = json.loads(stdout) if stdout else {}
    except json.JSONDecodeError as error:
        raise CaseFailure("binary output is not JSON rc=%s: %s (%s)" % (result.returncode, stdout[:200], error))
    return result.returncode, payload, result.stderr.strip()


def probe(*args: str) -> str:
    result = subprocess.run([str(PROBE_BIN)] + list(args), capture_output=True, text=True, timeout=60)
    if result.returncode != 0:
        raise CaseFailure("probe %s failed rc=%s: %s" % (" ".join(args), result.returncode, result.stderr.strip()))
    return result.stdout.strip()


def fixture(name: str) -> dict:
    return json.loads((FIXTURES / name).read_text(encoding="utf-8"))


def policy_dev() -> dict:
    return fixture("policy.development.json")


def input_dev() -> dict:
    return fixture("evaluation-input.development.json")


CAMPAIGN_REPORT = ROOT / "docs" / "design" / "mutation-campaign-report.json"
THRESHOLD_REFERENCE = "dr-asr-d15-rev1-e14-v1"
MUTATION_RECORD_FIELDS = [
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


def campaign_report() -> dict:
    return json.loads(CAMPAIGN_REPORT.read_text(encoding="utf-8"))


def mutation_rule(policy: dict) -> dict:
    return next(rule for rule in policy["rules"] if rule["rule_id"] == "POL-MUTATION")


def mutation_record(klass: dict, threshold_reference: str | None = THRESHOLD_REFERENCE) -> dict:
    payload = {key: copy.deepcopy(klass[key]) for key in MUTATION_RECORD_FIELDS if key in klass}
    payload["threshold_reference"] = threshold_reference
    return {
        "evidence_id": "evd_mut_e14_" + klass["target_class"],
        "evidence_kind": "mutation",
        "evidence_type": "mutation_test_report",
        "record_kind": "themis.evidence_record.v1",
        "status": "valid",
        "artifact_retrievable": True,
        "mutation": payload,
    }


def campaign_records() -> list[dict]:
    return [mutation_record(klass) for klass in campaign_report()["classes"]]


def frac_ge(left: tuple[int, int], right: tuple[int, int]) -> bool:
    return left[0] * right[1] >= right[0] * left[1]


def frac_gt(left: tuple[int, int], right: tuple[int, int]) -> bool:
    return left[0] * right[1] > right[0] * left[1]


def staging_data(ctx: "Context", policy: dict, name: str, records: list[dict]) -> dict:
    data = input_dev()
    data["assurance_profile"] = "staging"
    pkg = data["evidence_package"]
    pkg["assurance_profile"] = "staging"
    pkg["tcb_manifest_ref"]["assurance_profile"] = "staging"
    for record in records:
        pkg["evidence"].append(copy.deepcopy(record))
    pkg["evidence"].sort(key=lambda item: item["evidence_id"])
    data["provenance_declaration"] = {"achieved_level": "L2", "declared_level": "L2", "gap": None}
    ctx.sync_policy_ref(data, policy)
    ctx.refresh_package_in_input(data, name)
    return data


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


class Context:
    def __init__(self) -> None:
        self.counter = 0

    def next_path(self, name: str) -> Path:
        self.counter += 1
        return Path(TMP_ROOT) / ("%03d-%s" % (self.counter, name))

    def write(self, name: str, value: dict) -> Path:
        path = self.next_path(name)
        path.write_text(json.dumps(value, sort_keys=True), encoding="utf-8")
        return path

    def refresh_package_in_input(self, data: dict, name: str) -> dict:
        raw = self.write(name + ".pkg.raw.json", data["evidence_package"])
        out = self.next_path(name + ".pkg.json")
        probe("refresh-package", str(raw), str(out))
        data["evidence_package"] = json.loads(out.read_text(encoding="utf-8"))
        return data

    def refresh_policy(self, policy: dict, name: str) -> dict:
        raw = self.write(name + ".policy.raw.json", policy)
        out = self.next_path(name + ".policy.json")
        probe("refresh-policy", str(raw), str(out))
        return json.loads(out.read_text(encoding="utf-8"))

    def sync_policy_ref(self, data: dict, policy: dict) -> dict:
        data["policy_ref"] = {
            "policy_id": policy["policy_id"],
            "policy_version": policy["policy_version"],
            "policy_record_hash": copy.deepcopy(policy["policy_record_hash"]),
        }
        return data

    def evaluate(self, policy: dict, data: dict, now: str = NOW, store_name: str | None = None) -> tuple[int, dict, dict, Path, Path]:
        policy_path = self.write(self.next_path("policy.json").name, policy)
        input_path = self.write(self.next_path("input.json").name, data)
        out = self.next_path((store_name or "decision") + ".decision.json")
        store = self.next_path((store_name or "store") + ".store")
        rc, summary, stderr = run_json(
            [
                "evaluate",
                "--policy", str(policy_path),
                "--evidence", str(input_path),
                "--out", str(out),
                "--store-root", str(store),
                "--now", now,
            ]
        )
        if stderr and "POL-E-" in stderr:
            raise CaseFailure("evaluate failed: %s" % stderr)
        if not out.exists():
            raise CaseFailure("evaluate did not write %s (rc=%s stderr=%s)" % (out, rc, stderr))
        record = json.loads(out.read_text(encoding="utf-8"))
        return rc, summary, record, out, store

    def validate_policy(self, policy: dict) -> tuple[int, dict]:
        path = self.write("validate.policy.json", policy)
        rc, payload, _ = run_json(["validate-policy", "--policy", str(path)])
        return rc, payload


def blocking(record: dict) -> list[dict]:
    return record.get("blocking", [])


def blocking_ids(record: dict) -> list[str]:
    return [entry.get("rule_id", "") for entry in blocking(record)]


def blocking_has(record: dict, rule_id: str) -> bool:
    return rule_id in blocking_ids(record)


def blocking_reason_contains(record: dict, rule_id: str, needle: str) -> bool:
    return any(
        entry.get("rule_id") == rule_id and needle in entry.get("reason", "")
        for entry in blocking(record)
    )


def rule_outcome(record: dict, rule_id: str) -> str | None:
    for entry in record.get("rules_evaluated", []):
        if entry.get("rule_id") == rule_id:
            return entry.get("outcome")
    return None


def expect_block(case: Case, record: dict, rule_id: str) -> None:
    case.require("decision is block", record.get("decision") == "block", str(record.get("decision")))
    case.require("blocking cites %s" % rule_id, blocking_has(record, rule_id), str(blocking_ids(record)))
    case.require(
        "blocking entry for %s carries reason and input_refs" % rule_id,
        all(
            entry.get("reason") and entry.get("input_refs")
            for entry in blocking(record)
            if entry.get("rule_id") == rule_id
        ),
        str(blocking(record)),
    )


def digest_of_hex(value: str) -> dict:
    return {"canonicalization_version": "jcs-rfc8785-1", "hash_algorithm": "sha-256", "digest": value}


# ---------------------------------------------------------------------------
# Cases
# ---------------------------------------------------------------------------


def p01_development_allow(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    data = input_dev()
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p01")
    case.require("evaluate exit 0", rc == 0)
    case.require("summary decision allow", summary.get("decision") == "allow", str(summary))
    case.require("record decision allow", record.get("decision") == "allow", str(blocking(record)))
    case.require("blocking empty", blocking(record) == [], str(blocking(record)))
    rules = record.get("rules_evaluated", [])
    case.require("22 default rules evaluated", len(rules) == 22, str(len(rules)))
    case.require(
        "every rule outcome satisfied or not_applicable",
        all(entry.get("outcome") in ("satisfied", "not_applicable") for entry in rules),
        str([(e.get("rule_id"), e.get("outcome")) for e in rules if e.get("outcome") not in ("satisfied", "not_applicable")]),
    )
    case.require("no unknown outcome", all(entry.get("outcome") != "unknown" for entry in rules))
    case.require("POL-REJECTED-BLOCKS satisfied", rule_outcome(record, "POL-REJECTED-BLOCKS") == "satisfied")
    case.require("POL-MUTATION not_applicable in development", rule_outcome(record, "POL-MUTATION") == "not_applicable")


def p02_decision_record_fields(ctx: Context, case: Case) -> None:
    rc, summary, record, out, store = ctx.evaluate(policy_dev(), input_dev(), store_name="p02")
    case.require("evaluate exit 0", rc == 0)
    case.require("record_kind is promotion decision record", record.get("record_kind") == "themis.promotion_decision_record.v1", str(record.get("record_kind")))
    case.require("schema_version 1.0", record.get("schema_version") == "1.0")
    case.require("canonicalization_version jcs-rfc8785-1", record.get("canonicalization_version") == "jcs-rfc8785-1")
    for key in [
        "decision_id",
        "policy_id",
        "policy_version",
        "policy_record_hash",
        "subject_revision",
        "tir_hash",
        "assurance_package_hash",
        "artifacts",
        "claims_considered",
        "rules_evaluated",
        "decision",
        "timestamp",
        "explanation_reference",
        "independent_reviewer_reference",
        "signatures",
        "record_content_hash",
    ]:
        case.require("record member %s present" % key, key in record, str(sorted(record.keys())))
    case.require("decision_id starts with dec-", str(record.get("decision_id", "")).startswith("dec-"), str(record.get("decision_id")))
    case.require("timestamp equals injected --now", record.get("timestamp") == NOW, str(record.get("timestamp")))
    case.require("policy_id matches policy", record.get("policy_id") == "themis-default-development")
    case.require("policy_version matches 1.0.0", record.get("policy_version") == "1.0.0")
    entry = next((e for e in record["rules_evaluated"] if e.get("rule_id") == "POL-STALE-BLOCK"), {})
    case.require("per-rule outcome entry carries requirement, inputs and outcome", bool(entry.get("requirement")) and isinstance(entry.get("inputs"), list) and entry.get("outcome") == "satisfied", str(entry))
    case.require("claims_considered covers 14 claims", len(record.get("claims_considered", [])) == 14, str(len(record.get("claims_considered", []))))


def p03_decision_hash_signature_and_verify(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    data = input_dev()
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p03")
    case.require("evaluate exit 0", rc == 0)
    content_hash = record.get("record_content_hash", {})
    case.require("record_content_hash digest record 64 lowercase hex", re.fullmatch(r"[0-9a-f]{64}", content_hash.get("digest", "")) is not None, str(content_hash))
    case.require("record_content_hash hash_algorithm sha-256", content_hash.get("hash_algorithm") == "sha-256")
    case.require("summary content hash equals record content hash", summary.get("record_content_hash") == content_hash)
    signatures = record.get("signatures", [])
    case.require("one decision signature entry", len(signatures) == 1, str(signatures))
    case.require("decision signature role is decision_record", signatures[0].get("role") == "decision_record", str(signatures[0]))
    case.require("signature signed_input_digest equals record_content_hash", signatures[0].get("signed_input_digest") == content_hash)
    policy_path = ctx.write("verify.policy.json", policy)
    input_path = ctx.write("verify.input.json", data)
    rc2, payload, _ = run_json(
        ["verify-decision", "--decision", str(out), "--policy", str(policy_path), "--evidence", str(input_path)]
    )
    case.require("verify-decision exit 0", rc2 == 0, str(payload))
    case.require("verify-decision valid true", payload.get("valid") is True and payload.get("errors") == [], str(payload))


def p04_storage_path_convention(ctx: Context, case: Case) -> None:
    rc, summary, record, out, store = ctx.evaluate(policy_dev(), input_dev(), store_name="p04")
    case.require("evaluate exit 0", rc == 0)
    decision_id = record["decision_id"]
    expected_relative = "decisions/2026-12-31/%s.json" % decision_id
    case.require("audit_path is relative decisions/<date>/<decision_id>.json", summary.get("audit_path") == expected_relative, str(summary.get("audit_path")))
    case.require("audit_path is not absolute", not Path(summary.get("audit_path", "/")).is_absolute())
    audit_file = store / expected_relative
    case.require("audit file exists under store root", audit_file.exists(), str(audit_file))
    case.require("audit file bytes equal --out decision record", audit_file.read_bytes() == out.read_bytes())
    index_file = store / "decisions" / "index.jsonl"
    case.require("decisions/index.jsonl exists", index_file.exists())
    lines = [line for line in index_file.read_text(encoding="utf-8").splitlines() if line.strip()]
    case.require("index has one entry", len(lines) == 1, str(len(lines)))
    entry = json.loads(lines[0])
    case.require("index entry names decision_id", entry.get("decision_id") == decision_id)
    case.require("index entry names audit_path", entry.get("audit_path") == expected_relative)
    case.require("index entry carries record_content_hash", entry.get("record_content_hash") == record["record_content_hash"])
    case.require("index entry record_kind", entry.get("record_kind") == "themis.promotion_decision_index_entry.v1", str(entry.get("record_kind")))


def p05_determinism_with_now(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    data = input_dev()
    rc1, _, record1, out1, _ = ctx.evaluate(policy, data, now=NOW, store_name="p05a")
    rc2, _, record2, out2, _ = ctx.evaluate(policy, data, now=NOW, store_name="p05b")
    case.require("first evaluate exit 0", rc1 == 0)
    case.require("second evaluate exit 0", rc2 == 0)
    case.require("identical decision record bytes for same --now", out1.read_bytes() == out2.read_bytes())
    case.require("identical decision_id for same --now", record1["decision_id"] == record2["decision_id"])
    case.require("identical record_content_hash for same --now", record1["record_content_hash"] == record2["record_content_hash"])
    rc3, _, record3, out3, _ = ctx.evaluate(policy, data, now=NOW_LATER, store_name="p05c")
    case.require("later evaluate exit 0", rc3 == 0)
    case.require("different --now changes timestamp", record3["timestamp"] == NOW_LATER, str(record3["timestamp"]))
    case.require("different --now changes decision_id", record3["decision_id"] != record1["decision_id"])
    case.require("different --now changes record_content_hash", record3["record_content_hash"] != record1["record_content_hash"])


def p06_rejected_claim_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["evidence_package"]["claims"][0]["status"] = "rejected"
    ctx.refresh_package_in_input(data, "p06")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p06")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-REJECTED-BLOCKS")
    case.require("rule outcome violated", rule_outcome(record, "POL-REJECTED-BLOCKS") == "violated", str(rule_outcome(record, "POL-REJECTED-BLOCKS")))
    case.require("reason cites forbidden rejected status", blocking_reason_contains(record, "POL-REJECTED-BLOCKS", "rejected"), str(blocking(record)))


def p07_unknown_claim_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["evidence_package"]["claims"][0]["status"] = "unknown"
    ctx.refresh_package_in_input(data, "p07")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p07")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-UNKNOWN-BLOCKS")
    case.require("rule outcome violated", rule_outcome(record, "POL-UNKNOWN-BLOCKS") == "violated", str(rule_outcome(record, "POL-UNKNOWN-BLOCKS")))


def p08_insufficient_proven_static_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["evidence_package"]["claims"][0]["required_status"] = "proven_static"
    ctx.refresh_package_in_input(data, "p08")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p08")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-PROVEN-STATIC")


def p09_runtime_check_missing_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    pkg = data["evidence_package"]
    claim = pkg["claims"][0]
    claim["required_status"] = "checked_runtime"
    claim["status"] = "checked_runtime"
    claim["evidence_ids"].append("evd_runtime_check_0001")
    pkg["evidence"].append(
        {
            "evidence_id": "evd_runtime_check_0001",
            "evidence_kind": "runtime_check",
            "runtime_check": {
                "runtime_checks": [
                    {"check_id": "rc-0001", "mandatory": True, "present_in_final_artifact": False}
                ]
            },
            "status": "valid",
            "artifact_retrievable": True,
        }
    )
    ctx.refresh_package_in_input(data, "p09")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p09")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-RUNTIME-CHECK")


def p10_test_failure_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    pkg = data["evidence_package"]
    claim = pkg["claims"][0]
    claim["required_status"] = "tested"
    claim["status"] = "tested"
    claim["evidence_ids"].append("evd_test_0001")
    pkg["evidence"].append(
        {
            "evidence_id": "evd_test_0001",
            "evidence_kind": "test",
            "test": {"suite": "core", "failure_count": 1},
            "status": "valid",
            "artifact_retrievable": True,
        }
    )
    ctx.refresh_package_in_input(data, "p10")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p10")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-TESTS-PASS")


def p11_pending_assumption_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["evidence_package"]["assumptions"][0]["acceptance_state"] = "pending"
    ctx.refresh_package_in_input(data, "p11")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p11")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-ASSUMPTIONS-ACCEPTED")


def p12_assumption_not_accepted_by_policy(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    for rule in policy["rules"]:
        if rule["rule_id"] == "POL-ASSUMPTIONS-ACCEPTED":
            rule["parameters"]["accepted_assumption_ids"] = []
    policy = ctx.refresh_policy(policy, "p12")
    data = ctx.sync_policy_ref(input_dev(), policy)
    rc, summary, record, out, _ = ctx.evaluate(policy, data, store_name="p12")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-ASSUMPTIONS-ACCEPTED")
    case.require(
        "assumption not listed fails closed",
        blocking_reason_contains(record, "POL-ASSUMPTIONS-ACCEPTED", "assumption_not_accepted"),
        str(blocking(record)),
    )


def p13_stale_package_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["evidence_package"]["freshness_state"] = "stale"
    ctx.refresh_package_in_input(data, "p13")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p13")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-STALE-BLOCK")
    case.require("stale reason evidence_not_fresh", blocking_reason_contains(record, "POL-STALE-BLOCK", "evidence_not_fresh"), str(blocking(record)))


def p14_package_hash_tamper_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["evidence_package"]["claims"][0]["proposition"] += " (changed)"
    # Deliberately do NOT refresh the package hash.
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p14")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-STALE-BLOCK")
    case.require("package_hash_mismatch reason", blocking_reason_contains(record, "POL-STALE-BLOCK", "package_hash_mismatch"), str(blocking(record)))


def p15_revision_mismatch_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["revision"]["source_revision"] = "rev-other-0002"
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p15")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-STALE-BLOCK")
    case.require("revision_mismatch reason", blocking_reason_contains(record, "POL-STALE-BLOCK", "revision_mismatch"), str(blocking(record)))


def p16_tir_hash_mismatch_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["revision"]["tir_hash"]["digest"] = "f" * 64
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p16")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-STALE-BLOCK")
    case.require("revision_mismatch reason for tir hash", blocking_reason_contains(record, "POL-STALE-BLOCK", "revision_mismatch"), str(blocking(record)))


def p17_unsigned_policy_blocks(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    policy["signatures"] = []
    rc, summary, record, out, _ = ctx.evaluate(policy, input_dev(), store_name="p17")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-UNSIGNED-BLOCK")
    case.require("unsigned reason", blocking_reason_contains(record, "POL-UNSIGNED-BLOCK", "unsigned"), str(blocking(record)))


def p18_default_profile_rejected(ctx: Context, case: Case) -> None:
    policy = fixture("policy.production.json")
    policy["assurance_profile"] = "default"
    policy = ctx.refresh_policy(policy, "p18")
    data = ctx.sync_policy_ref(input_dev(), policy)
    rc, summary, record, out, _ = ctx.evaluate(policy, data, store_name="p18")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-E-PROFILE")
    case.require("no rule outcome computed over rejected policy", record.get("rules_evaluated") == [], str(record.get("rules_evaluated")))
    case.require("policy_errors lists POL-E-PROFILE", "POL-E-PROFILE" in summary.get("policy_errors", []), str(summary.get("policy_errors")))


def p19_unknown_target_profile_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["target_profile"] = "unknown-target"
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p19")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-TARGET-COMPATIBILITY")
    case.require("unrecognized_target_profile reason", blocking_reason_contains(record, "POL-TARGET-COMPATIBILITY", "unrecognized_target_profile"), str(blocking(record)))


def p20_weaken_freshness_rejected(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    for rule in policy["rules"]:
        if rule["rule_id"] == "POL-STALE-BLOCK":
            rule["parameters"]["require_package_hash_recompute"] = False
    policy = ctx.refresh_policy(policy, "p20")
    rc, payload = ctx.validate_policy(policy)
    case.require("validate-policy exits 1", rc == 1, "rc=%s payload=%s" % (rc, payload))
    case.require("validate-policy valid false", payload.get("valid") is False)
    codes = [error.get("code") for error in payload.get("errors", [])]
    case.require("validate-policy reports POL-E-WEAKEN", "POL-E-WEAKEN" in codes, str(codes))
    data = ctx.sync_policy_ref(input_dev(), policy)
    rc2, summary, record, out, _ = ctx.evaluate(policy, data, store_name="p20")
    case.require("evaluate exit 0", rc2 == 0)
    expect_block(case, record, "POL-E-WEAKEN")
    case.require("rules_evaluated empty on rejected policy", record.get("rules_evaluated") == [], str(record.get("rules_evaluated")))


def p21_weaken_tests_threshold_rejected(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    for rule in policy["rules"]:
        if rule["rule_id"] == "POL-TESTS-PASS":
            rule["parameters"]["failure_count_max"] = 1
    policy = ctx.refresh_policy(policy, "p21")
    rc, payload = ctx.validate_policy(policy)
    case.require("validate-policy exits 1", rc == 1, "rc=%s" % rc)
    codes = [error.get("code") for error in payload.get("errors", [])]
    case.require("POL-E-WEAKEN reported", "POL-E-WEAKEN" in codes, str(codes))


def p22_weaken_mutation_threshold_rejected(ctx: Context, case: Case) -> None:
    policy = fixture("policy.staging.json")
    for rule in policy["rules"]:
        if rule["rule_id"] == "POL-MUTATION":
            del rule["parameters"]["mutation_thresholds"]["verifier_rules"]["threshold_reference"]
    policy = ctx.refresh_policy(policy, "p22")
    rc, payload = ctx.validate_policy(policy)
    case.require("validate-policy exits 1", rc == 1, "rc=%s" % rc)
    codes = [error.get("code") for error in payload.get("errors", [])]
    case.require("POL-E-WEAKEN reported for missing threshold_reference", "POL-E-WEAKEN" in codes, str(codes))


def p23_three_profiles_validate(ctx: Context, case: Case) -> None:
    for name in ("policy.development.json", "policy.staging.json", "policy.production.json"):
        policy = fixture(name)
        rc, payload = ctx.validate_policy(policy)
        case.require("%s validate-policy exit 0" % name, rc == 0, "rc=%s payload=%s" % (rc, payload))
        case.require("%s valid true" % name, payload.get("valid") is True and payload.get("errors") == [], str(payload))
        case.require("%s has 22 rules" % name, len(policy.get("rules", [])) == 22, str(len(policy.get("rules", []))))
    staging = fixture("policy.staging.json")
    rule = next(r for r in staging["rules"] if r["rule_id"] == "POL-MUTATION")
    thresholds = rule["parameters"]["mutation_thresholds"]
    case.require(
        "staging declares thresholds for the three V1 classes",
        sorted(thresholds.keys()) == ["claim_mapping_rules", "tctl_validator_rules", "verifier_rules"],
        str(sorted(thresholds.keys())),
    )
    case.require(
        "each gated class has minimum_score and threshold_reference",
        all(t.get("minimum_score", {}).get("denominator") and t.get("threshold_reference") for t in thresholds.values()),
        str(thresholds),
    )
    case.require(
        "application_code is not a gated class by default",
        "application_code" not in rule["parameters"]["gated_classes"],
        str(rule["parameters"]["gated_classes"]),
    )


def p24_translator_report_not_evidence(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["presented_records"] = [{"record_kind": "themis.translation_report.v1", "report_id": "tr-0001"}]
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p24")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-TRANSLATOR-NOT-EVIDENCE")
    case.require(
        "reason translator_report_presented_as_evidence",
        blocking_reason_contains(record, "POL-TRANSLATOR-NOT-EVIDENCE", "translator_report_presented_as_evidence"),
        str(blocking(record)),
    )
    case.require("rule outcome violated", rule_outcome(record, "POL-TRANSLATOR-NOT-EVIDENCE") == "violated", str(rule_outcome(record, "POL-TRANSLATOR-NOT-EVIDENCE")))


def p25_missing_evidence_package_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    del data["evidence_package"]
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p25")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-INPUT-MISSING")
    case.require(
        "required_input_missing:evidence_package reason",
        blocking_reason_contains(record, "POL-INPUT-MISSING", "required_input_missing:evidence_package"),
        str(blocking(record)),
    )


def p26_unevaluable_added_rule_blocks(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    policy["rules"].append(
        {
            "rule_id": "POL-EXTRA-001",
            "requirement": "mutation_score",
            "subject": "mutation_evidence",
            "parameters": {},
            "rationale": "Added mutation rule missing its thresholds; must fail closed",
        }
    )
    policy = ctx.refresh_policy(policy, "p26")
    data = ctx.sync_policy_ref(input_dev(), policy)
    rc, summary, record, out, _ = ctx.evaluate(policy, data, store_name="p26")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-RULE-UNEVALUABLE")
    case.require("extra rule present in blocking", blocking_has(record, "POL-EXTRA-001"), str(blocking_ids(record)))
    case.require("extra rule outcome unknown", rule_outcome(record, "POL-EXTRA-001") == "unknown", str(rule_outcome(record, "POL-EXTRA-001")))


def p27_mandatory_domain_missing_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    pkg = data["evidence_package"]
    pkg["coverage"]["domains"] = [d for d in pkg["coverage"]["domains"] if d.get("domain") != "dep"]
    ctx.refresh_package_in_input(data, "p27")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p27")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-MANDATORY-DOMAIN")
    case.require("reason names dep", blocking_reason_contains(record, "POL-MANDATORY-DOMAIN", "dep"), str(blocking(record)))


def p28_dependency_on_unknown_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    pkg = data["evidence_package"]
    for claim in pkg["claims"]:
        if claim["claim_id"] == "clm_struct_0001":
            claim["derived_from"].append({"kind": "claim", "id": "clm_type_0001"})
        if claim["claim_id"] == "clm_type_0001":
            claim["status"] = "unknown"
    ctx.refresh_package_in_input(data, "p28")
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p28")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-DEPENDENCY-STATUS")
    case.require("dependency_not_established reason", blocking_reason_contains(record, "POL-DEPENDENCY-STATUS", "dependency_not_established"), str(blocking(record)))


def p29_undeclared_capability_grant_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["capability_grants"] = [
        {
            "grant_id": "grant-0001",
            "capability_class": "net",
            "rights": ["connect"],
            "boundary": "egress",
            "tir_hash": digest_of_hex("a" * 64),
        }
    ]
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p29")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-CAPABILITY-GRANT")
    case.require("undeclared_grant reason", blocking_reason_contains(record, "POL-CAPABILITY-GRANT", "undeclared_grant"), str(blocking(record)))


def p30_unexcluded_critical_advisory_blocks(ctx: Context, case: Case) -> None:
    data = input_dev()
    data["dependency_advisories"] = [
        {
            "advisory_id": "adv-0001",
            "dependency_id": "dep-0001",
            "severity": "critical",
            "advisory_source": "themis-advisory-feed-v1",
        }
    ]
    rc, summary, record, out, _ = ctx.evaluate(policy_dev(), data, store_name="p30")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-KNOWN-VULN-EXCLUSIONS")
    case.require("advisory_not_excluded reason", blocking_reason_contains(record, "POL-KNOWN-VULN-EXCLUSIONS", "advisory_not_excluded"), str(blocking(record)))


def p31_profile_mismatch_blocks(ctx: Context, case: Case) -> None:
    policy = fixture("policy.production.json")
    data = ctx.sync_policy_ref(input_dev(), policy)
    rc, summary, record, out, _ = ctx.evaluate(policy, data, store_name="p31")
    case.require("evaluate exit 0", rc == 0)
    expect_block(case, record, "POL-E-PROFILE")
    case.require("rules_evaluated empty", record.get("rules_evaluated") == [], str(record.get("rules_evaluated")))


def p32_append_only_store(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    data = input_dev()
    rc1, summary1, record1, out1, store = ctx.evaluate(policy, data, now=NOW, store_name="p32a")
    first_file = store / summary1["audit_path"]
    # Re-run with the same store root.
    policy_path = ctx.write("p32.policy.json", policy)
    input_path = ctx.write("p32.input.json", data)
    out2 = ctx.next_path("p32b.decision.json")
    rc2, summary2, _ = run_json(
        [
            "evaluate",
            "--policy", str(policy_path),
            "--evidence", str(input_path),
            "--out", str(out2),
            "--store-root", str(store),
            "--now", NOW_LATER,
        ]
    )
    case.require("first evaluate exit 0", rc1 == 0)
    case.require("second evaluate exit 0", rc2 == 0)
    record2 = json.loads(out2.read_text(encoding="utf-8"))
    case.require("second decision differs from first", record2["decision_id"] != record1["decision_id"])
    first_bytes = first_file.read_bytes()
    expected_audit2 = "decisions/2026-12-31/%s.json" % record2["decision_id"]
    case.require("second evaluate reports its audit_path", summary2.get("audit_path") == expected_audit2, str(summary2.get("audit_path")))
    audit_path2 = Path(store) / expected_audit2
    case.require("both audit files exist", first_file.exists() and audit_path2.exists())
    case.require("second audit file equals second decision record", audit_path2.read_bytes() == out2.read_bytes())
    case.require("first audit file was not modified by second write", first_file.read_bytes() == first_bytes)
    lines = [line for line in (store / "decisions" / "index.jsonl").read_text(encoding="utf-8").splitlines() if line.strip()]
    case.require("index has two appended entries", len(lines) == 2, str(len(lines)))
    ids = sorted(json.loads(line)["decision_id"] for line in lines)
    case.require("index contains both decision ids", ids == sorted([record1["decision_id"], record2["decision_id"]]), str(ids))


def p33_verify_decision_rejects_tampered(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    data = input_dev()
    rc, summary, record, out, _ = ctx.evaluate(policy, data, store_name="p33")
    case.require("evaluate exit 0", rc == 0)
    tampered = copy.deepcopy(record)
    tampered["decision"] = "allow"
    tampered["rules_evaluated"][0]["outcome"] = "violated"
    tampered["blocking"].append(
        {"rule_id": "POL-REJECTED-BLOCKS", "outcome": "violated", "reason": "tampered", "input_refs": ["x"]}
    )
    # Recompute nothing: the recorded content hash no longer matches.
    tampered_path = ctx.write("p33.tampered.json", tampered)
    policy_path = ctx.write("p33.policy.json", policy)
    input_path = ctx.write("p33.input.json", data)
    rc2, payload, _ = run_json(
        ["verify-decision", "--decision", str(tampered_path), "--policy", str(policy_path), "--evidence", str(input_path)]
    )
    case.require("verify-decision rejects tampered record exit 1", rc2 == 1, "rc=%s payload=%s" % (rc2, payload))
    case.require("verify-decision valid false", payload.get("valid") is False)
    case.require("verify-decision reports errors", bool(payload.get("errors")), str(payload))


def p34_staging_production_thresholds_declared_pass(ctx: Context, case: Case) -> None:
    expected = {
        "verifier_rules": (21, 25),
        "tctl_validator_rules": (19, 25),
        "claim_mapping_rules": (59, 100),
    }
    for name in ("policy.staging.json", "policy.production.json"):
        policy = fixture(name)
        rc, payload = ctx.validate_policy(policy)
        case.require("%s validate-policy exit 0" % name, rc == 0, "rc=%s payload=%s" % (rc, payload))
        case.require("%s valid true" % name, payload.get("valid") is True and payload.get("errors") == [], str(payload))
        rule = mutation_rule(policy)
        parameters = rule["parameters"]
        case.require(
            "%s gates the three V1 classes" % name,
            sorted(parameters["gated_classes"]) == sorted(expected),
            str(parameters["gated_classes"]),
        )
        thresholds = parameters["mutation_thresholds"]
        case.require(
            "%s declares a threshold for every gated class" % name,
            sorted(thresholds.keys()) == sorted(expected),
            str(sorted(thresholds.keys())),
        )
        for klass, (num, den) in sorted(expected.items()):
            entry = thresholds[klass]
            score = entry.get("minimum_score", {})
            case.require(
                "%s %s minimum_score is %d/%d" % (name, klass, num, den),
                (score.get("numerator"), score.get("denominator")) == (num, den),
                str(score),
            )
            case.require(
                "%s %s threshold_reference is the calibrated campaign revision" % (name, klass),
                entry.get("threshold_reference") == THRESHOLD_REFERENCE,
                str(entry.get("threshold_reference")),
            )
            case.require(
                "%s %s threshold strictly above the 1/2 application-code baseline" % (name, klass),
                frac_gt((num, den), (1, 2)),
                "%d/%d" % (num, den),
            )
    measured = {klass["target_class"]: klass["mutation_score"] for klass in campaign_report()["classes"]}
    thresholds = mutation_rule(fixture("policy.staging.json"))["parameters"]["mutation_thresholds"]
    for klass, score in sorted(measured.items()):
        declared = thresholds[klass]["minimum_score"]
        case.require(
            "%s threshold is at or below the measured campaign score %d/%d (two-decimal floor)" % (klass, score["numerator"], score["denominator"]),
            frac_ge((score["numerator"], score["denominator"]), (declared["numerator"], declared["denominator"])),
            "%d/%d" % (declared["numerator"], declared["denominator"]),
        )
    staging = fixture("policy.staging.json")
    data = staging_data(ctx, staging, "p34", campaign_records())
    rc, summary, record, out, store = ctx.evaluate(staging, data, store_name="p34")
    case.require("staging evaluate exit 0", rc == 0)
    case.require(
        "staging decision allow with the real campaign mutation evidence",
        record.get("decision") == "allow" and blocking(record) == [],
        str(blocking(record)),
    )
    case.require("staging POL-MUTATION satisfied", rule_outcome(record, "POL-MUTATION") == "satisfied", str(rule_outcome(record, "POL-MUTATION")))
    case.require(
        "staging every rule satisfied or not_applicable",
        all(entry.get("outcome") in ("satisfied", "not_applicable") for entry in record.get("rules_evaluated", [])),
        str([(e.get("rule_id"), e.get("outcome")) for e in record.get("rules_evaluated", []) if e.get("outcome") not in ("satisfied", "not_applicable")]),
    )
    production = fixture("policy.production.json")
    data = staging_data(ctx, production, "p34prod", campaign_records())
    data["assurance_profile"] = "production"
    data["evidence_package"]["assurance_profile"] = "production"
    data["evidence_package"]["tcb_manifest_ref"]["assurance_profile"] = "production"
    ctx.refresh_package_in_input(data, "p34prod")
    rc, summary, record, out, store = ctx.evaluate(production, data, store_name="p34prod")
    case.require("production evaluate exit 0", rc == 0)
    case.require(
        "production POL-MUTATION satisfied with the real campaign evidence",
        rule_outcome(record, "POL-MUTATION") == "satisfied",
        str(rule_outcome(record, "POL-MUTATION")),
    )
    case.require("production POL-MUTATION not blocking", not blocking_has(record, "POL-MUTATION"), str(blocking_ids(record)))


def p35_staging_missing_or_empty_thresholds_fail_closed(ctx: Context, case: Case) -> None:
    base = fixture("policy.staging.json")
    policy = copy.deepcopy(base)
    del mutation_rule(policy)["parameters"]["mutation_thresholds"]["verifier_rules"]
    policy = ctx.refresh_policy(policy, "p35a")
    rc, payload = ctx.validate_policy(policy)
    case.require("missing verifier_rules threshold validate-policy exit 1", rc == 1, "rc=%s" % rc)
    case.require("validate-policy valid false", payload.get("valid") is False, str(payload.get("valid")))
    errors = payload.get("errors", [])
    case.require("POL-E-WEAKEN present", any(error.get("code") == "POL-E-WEAKEN" for error in errors), str(errors))
    case.require(
        "error message names missing threshold for verifier_rules",
        any("missing threshold for verifier_rules" in error.get("message", "") for error in errors),
        str(errors),
    )
    data = staging_data(ctx, policy, "p35a", campaign_records())
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p35a")
    case.require("evaluate exits 0 on a rejected policy", rc == 0)
    case.require("decision block", record.get("decision") == "block", str(record.get("decision")))
    case.require("blocking cites POL-E-WEAKEN", blocking_has(record, "POL-E-WEAKEN"), str(blocking_ids(record)))
    case.require("no rule outcome computed over the rejected policy", record.get("rules_evaluated") == [], str(record.get("rules_evaluated")))
    case.require("POL-MUTATION never satisfied on a rejected policy", rule_outcome(record, "POL-MUTATION") is None, str(rule_outcome(record, "POL-MUTATION")))
    policy = copy.deepcopy(base)
    mutation_rule(policy)["parameters"]["mutation_thresholds"] = {}
    policy = ctx.refresh_policy(policy, "p35b")
    rc, payload = ctx.validate_policy(policy)
    case.require(
        "empty mutation_thresholds map rejected POL-E-WEAKEN",
        rc == 1 and any("missing threshold for verifier_rules" in error.get("message", "") for error in payload.get("errors", [])),
        str(payload),
    )
    policy = copy.deepcopy(base)
    mutation_rule(policy)["parameters"]["gated_classes"] = []
    policy = ctx.refresh_policy(policy, "p35c")
    rc, payload = ctx.validate_policy(policy)
    case.require(
        "empty gated_classes list rejected POL-E-WEAKEN",
        rc == 1 and any("gated_classes misses a V1 class" in error.get("message", "") for error in payload.get("errors", [])),
        str(payload),
    )
    data = staging_data(ctx, base, "p35d", [])
    rc, summary, record, out, store = ctx.evaluate(base, data, store_name="p35d")
    expect_block(case, record, "POL-MUTATION")
    case.require(
        "staging package without mutation evidence blocks with missing_mutation_evidence:verifier_rules",
        blocking_reason_contains(record, "POL-MUTATION", "missing_mutation_evidence:verifier_rules"),
        str(blocking(record)),
    )
    case.require("POL-MUTATION outcome violated", rule_outcome(record, "POL-MUTATION") == "violated", str(rule_outcome(record, "POL-MUTATION")))
    partial = [record_item for record_item in campaign_records() if record_item["mutation"]["target_class"] != "claim_mapping_rules"]
    data = staging_data(ctx, base, "p35e", partial)
    rc, summary, record, out, store = ctx.evaluate(base, data, store_name="p35e")
    expect_block(case, record, "POL-MUTATION")
    case.require(
        "package missing one gated class blocks with missing_mutation_evidence:claim_mapping_rules",
        blocking_reason_contains(record, "POL-MUTATION", "missing_mutation_evidence:claim_mapping_rules"),
        str(blocking(record)),
    )


def p36_staging_mutation_evidence_gaps_and_boundaries(ctx: Context, case: Case) -> None:
    policy = fixture("policy.staging.json")
    classes = {klass["target_class"]: klass for klass in campaign_report()["classes"]}
    records = campaign_records()
    for record in records:
        if record["mutation"]["target_class"] == "verifier_rules":
            record["mutation"]["threshold_reference"] = None
    data = staging_data(ctx, policy, "p36a", records)
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p36a")
    expect_block(case, record, "POL-MUTATION")
    case.require(
        "null threshold_reference on a record blocks with missing_threshold:verifier_rules",
        blocking_reason_contains(record, "POL-MUTATION", "missing_threshold:verifier_rules"),
        str(blocking(record)),
    )
    below = mutation_record(classes["verifier_rules"])
    below["mutation"]["mutants_generated"] = 4
    below["mutation"]["mutants_killed"] = 3
    below["mutation"]["mutants_survived"] = 1
    below["mutation"]["survived_mutant_ids"] = ["mut_ver_02"]
    below["mutation"]["mutation_score"] = {"numerator": 3, "denominator": 4}
    records = [below] + [mutation_record(classes[klass]) for klass in ("tctl_validator_rules", "claim_mapping_rules")]
    data = staging_data(ctx, policy, "p36b", records)
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p36b")
    expect_block(case, record, "POL-MUTATION")
    case.require(
        "verifier score 3/4 just below 21/25 blocks mutation_below_threshold:verifier_rules:3/4",
        blocking_reason_contains(record, "POL-MUTATION", "mutation_below_threshold:verifier_rules:3/4"),
        str(blocking(record)),
    )
    just_below = mutation_record(classes["claim_mapping_rules"])
    just_below["mutation"]["mutants_generated"] = 100
    just_below["mutation"]["mutants_killed"] = 58
    just_below["mutation"]["mutants_survived"] = 42
    just_below["mutation"]["survived_mutant_ids"] = ["mut_map_s%02d" % index for index in range(42)]
    just_below["mutation"]["mutation_score"] = {"numerator": 58, "denominator": 100}
    records = [mutation_record(classes[klass]) for klass in ("verifier_rules", "tctl_validator_rules")] + [just_below]
    data = staging_data(ctx, policy, "p36c", records)
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p36c")
    expect_block(case, record, "POL-MUTATION")
    case.require(
        "claim_mapping score 58/100 just below 59/100 blocks mutation_below_threshold:claim_mapping_rules:58/100",
        blocking_reason_contains(record, "POL-MUTATION", "mutation_below_threshold:claim_mapping_rules:58/100"),
        str(blocking(record)),
    )
    at_threshold = mutation_record(classes["tctl_validator_rules"])
    at_threshold["mutation"]["mutants_generated"] = 25
    at_threshold["mutation"]["mutants_killed"] = 19
    at_threshold["mutation"]["mutants_survived"] = 6
    at_threshold["mutation"]["survived_mutant_ids"] = ["mut_tctl_s%d" % index for index in range(6)]
    at_threshold["mutation"]["mutation_score"] = {"numerator": 19, "denominator": 25}
    records = [mutation_record(classes[klass]) for klass in ("verifier_rules", "claim_mapping_rules")] + [at_threshold]
    data = staging_data(ctx, policy, "p36d", records)
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p36d")
    case.require("score exactly at the declared threshold 19/25 allows", record.get("decision") == "allow" and blocking(record) == [], str(blocking(record)))
    case.require("POL-MUTATION satisfied at the exact threshold", rule_outcome(record, "POL-MUTATION") == "satisfied", str(rule_outcome(record, "POL-MUTATION")))


def p37_application_code_gate_relation(ctx: Context, case: Case) -> None:
    base = fixture("policy.staging.json")

    def with_app_score(policy: dict, num: int, den: int, reference: str | None = THRESHOLD_REFERENCE) -> dict:
        policy = copy.deepcopy(policy)
        entry: dict = {"minimum_score": {"numerator": num, "denominator": den}}
        if reference is not None:
            entry["threshold_reference"] = reference
        mutation_rule(policy)["parameters"]["mutation_thresholds"]["application_code"] = entry
        return policy

    cases = [
        ("equal to verifier threshold 21/25", 21, 25),
        ("higher than verifier threshold 22/25", 22, 25),
        ("equal to tctl threshold 19/25", 19, 25),
    ]
    for label, num, den in cases:
        policy = ctx.refresh_policy(with_app_score(base, num, den), "p37")
        rc, payload = ctx.validate_policy(policy)
        case.require("application_code %s rejected by validate-policy" % label, rc == 1, "rc=%s payload=%s" % (rc, payload))
        case.require("application_code %s valid false" % label, payload.get("valid") is False, str(payload.get("valid")))
        errors = payload.get("errors", [])
        case.require(
            "application_code %s reports POL-E-WEAKEN" % label,
            any(error.get("code") == "POL-E-WEAKEN" for error in errors),
            str(errors),
        )
        case.require(
            "application_code %s message names the gate relation" % label,
            any("application_code threshold not strictly lower" in error.get("message", "") for error in errors),
            str(errors),
        )
        if num == 21:
            data = staging_data(ctx, policy, "p37eval", campaign_records())
            rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p37eval")
            case.require("rejected policy evaluates to block", record.get("decision") == "block", str(record.get("decision")))
            case.require("blocking cites POL-E-WEAKEN", blocking_has(record, "POL-E-WEAKEN"), str(blocking_ids(record)))
            case.require("no rule outcome computed", record.get("rules_evaluated") == [], str(record.get("rules_evaluated")))
    policy = ctx.refresh_policy(with_app_score(base, 1, 2, reference=None), "p37noref")
    rc, payload = ctx.validate_policy(policy)
    case.require(
        "application_code threshold without threshold_reference rejected",
        rc == 1 and any("missing threshold_reference for application_code" in error.get("message", "") for error in payload.get("errors", [])),
        str(payload),
    )
    policy = copy.deepcopy(base)
    mutation_rule(policy)["parameters"]["gated_classes"].append("application_code")
    policy = ctx.refresh_policy(policy, "p37gate")
    rc, payload = ctx.validate_policy(policy)
    case.require(
        "gating application_code rejected with application_code must not be gated",
        rc == 1 and any("application_code must not be gated" in error.get("message", "") for error in payload.get("errors", [])),
        str(payload),
    )
    policy = ctx.refresh_policy(with_app_score(base, 1, 2), "p37ok")
    rc, payload = ctx.validate_policy(policy)
    case.require(
        "application_code threshold 1/2 strictly lower than all three gated classes passes",
        rc == 0 and payload.get("valid") is True and payload.get("errors") == [],
        "rc=%s payload=%s" % (rc, payload),
    )
    data = staging_data(ctx, policy, "p37ok", campaign_records())
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p37ok")
    case.require(
        "staging policy with a valid lower application_code threshold allows",
        record.get("decision") == "allow" and blocking(record) == [],
        str(blocking(record)),
    )
    case.require("POL-MUTATION satisfied with the lower application_code threshold", rule_outcome(record, "POL-MUTATION") == "satisfied", str(rule_outcome(record, "POL-MUTATION")))


def p38_development_profile_mutation_not_required(ctx: Context, case: Case) -> None:
    policy = policy_dev()
    parameters = mutation_rule(policy)["parameters"]
    case.require("development gated_classes empty", parameters["gated_classes"] == [], str(parameters["gated_classes"]))
    case.require("development mutation_thresholds empty", parameters["mutation_thresholds"] == {}, str(parameters["mutation_thresholds"]))
    rc, payload = ctx.validate_policy(policy)
    case.require("development policy validate-policy exit 0", rc == 0 and payload.get("valid") is True and payload.get("errors") == [], "rc=%s payload=%s" % (rc, payload))
    data = input_dev()
    case.require(
        "development input carries no mutation evidence",
        all(item.get("evidence_kind") != "mutation" for item in data["evidence_package"]["evidence"]),
    )
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p38a")
    case.require("development evaluate exit 0", rc == 0)
    case.require("development decision allow without mutation evidence", record.get("decision") == "allow" and blocking(record) == [], str(blocking(record)))
    case.require("development POL-MUTATION not_applicable", rule_outcome(record, "POL-MUTATION") == "not_applicable", str(rule_outcome(record, "POL-MUTATION")))
    entry = next(item for item in record.get("rules_evaluated", []) if item.get("rule_id") == "POL-MUTATION")
    case.require(
        "development not_applicable reason is profile_excludes_requirement",
        entry.get("not_applicable_reason") == "profile_excludes_requirement",
        str(entry),
    )
    data = input_dev()
    pkg = data["evidence_package"]
    pkg["evidence"].append(mutation_record(campaign_report()["classes"][1]))
    pkg["evidence"].sort(key=lambda item: item["evidence_id"])
    ctx.refresh_package_in_input(data, "p38b")
    rc, summary, record, out, store = ctx.evaluate(policy, data, store_name="p38b")
    case.require(
        "development policy with mutation evidence present stays allow and not_applicable",
        record.get("decision") == "allow" and rule_outcome(record, "POL-MUTATION") == "not_applicable",
        str((record.get("decision"), rule_outcome(record, "POL-MUTATION"))),
    )


CASES = [
    (p01_development_allow, "P01", "Development baseline evaluates to allow with all rules satisfied or not_applicable", "THEMIS-POLICY-001 5.1, 8.1; THEMIS-ASSURANCE-SPEC-001 17"),
    (p02_decision_record_fields, "P02", "Decision record is machine-readable with all required fields", "THEMIS-POLICY-001 9.1; THEMIS-ASSURANCE-SPEC-001 17.1; D-08"),
    (p03_decision_hash_signature_and_verify, "P03", "Decision content hash, signature digest and verify-decision hold", "THEMIS-POLICY-001 4.4, 9.2; D-08"),
    (p04_storage_path_convention, "P04", "Audit store path convention decisions/<date>/<id>.json and index entry", "THEMIS-POLICY-001 10; D-08, D-18"),
    (p05_determinism_with_now, "P05", "Evaluation deterministic for a fixed --now and changes with another --now", "THEMIS-POLICY-001 9.2; D-08"),
    (p06_rejected_claim_blocks, "P06", "Truth table: rejected claim blocks with POL-REJECTED-BLOCKS", "THEMIS-POLICY-001 5.1, 5.2; THEMIS-ASSURANCE-SPEC-001 17"),
    (p07_unknown_claim_blocks, "P07", "Truth table: unknown claim blocks with POL-UNKNOWN-BLOCKS", "THEMIS-POLICY-001 5.1, 5.2; THEMIS-ASSURANCE-SPEC-001 17"),
    (p08_insufficient_proven_static_blocks, "P08", "Truth table: required proven_static with checked_static blocks", "THEMIS-POLICY-001 5.1, 5.2; THEMIS-ASSURANCE-SPEC-001 17"),
    (p09_runtime_check_missing_blocks, "P09", "Truth table: runtime check not present in final artifact blocks", "THEMIS-POLICY-001 5.1, 5.2"),
    (p10_test_failure_blocks, "P10", "Truth table: failing test evidence blocks POL-TESTS-PASS", "THEMIS-POLICY-001 5.1, 5.2"),
    (p11_pending_assumption_blocks, "P11", "Truth table: pending assumption blocks POL-ASSUMPTIONS-ACCEPTED", "THEMIS-POLICY-001 5.1, 5.2; THEMIS-ASSURANCE-SPEC-001 17"),
    (p12_assumption_not_accepted_by_policy, "P12", "Assumption absent from policy accepted list blocks", "THEMIS-POLICY-001 5.2 POL-ASSUMPTIONS-ACCEPTED"),
    (p13_stale_package_blocks, "P13", "Stale evidence package blocks POL-STALE-BLOCK evidence_not_fresh", "THEMIS-POLICY-001 5.2, 8.2; THEMIS-ASSURANCE-SPEC-001 17"),
    (p14_package_hash_tamper_blocks, "P14", "Package hash that does not recompute blocks POL-STALE-BLOCK", "THEMIS-POLICY-001 5.2, 8.2"),
    (p15_revision_mismatch_blocks, "P15", "Revision source_revision mismatch blocks POL-STALE-BLOCK", "THEMIS-POLICY-001 5.2, 8.2"),
    (p16_tir_hash_mismatch_blocks, "P16", "Revision tir_hash mismatch blocks POL-STALE-BLOCK", "THEMIS-POLICY-001 5.2, 8.2"),
    (p17_unsigned_policy_blocks, "P17", "Unsigned policy blocks POL-UNSIGNED-BLOCK unsigned", "THEMIS-POLICY-001 4.5, 5.2, 8.2"),
    (p18_default_profile_rejected, "P18", "Withdrawn default profile rejected POL-E-PROFILE with no rule outcomes", "THEMIS-POLICY-001 4.3, 6, 8.2; D-07"),
    (p19_unknown_target_profile_blocks, "P19", "Unrecognized target profile blocks POL-TARGET-COMPATIBILITY", "THEMIS-POLICY-001 5.2, 8.2"),
    (p20_weaken_freshness_rejected, "P20", "Policy weakening freshness floor rejected POL-E-WEAKEN before evaluation", "THEMIS-POLICY-001 5.4, 6"),
    (p21_weaken_tests_threshold_rejected, "P21", "Policy weakening failure_count_max rejected POL-E-WEAKEN", "THEMIS-POLICY-001 5.4, 6"),
    (p22_weaken_mutation_threshold_rejected, "P22", "Staging mutation threshold without threshold_reference rejected POL-E-WEAKEN", "THEMIS-POLICY-001 5.4, 6; D-15"),
    (p23_three_profiles_validate, "P23", "Development, staging and production policies validate with 22 rules and V1 mutation thresholds", "THEMIS-POLICY-001 4.1, 5.1, 5.4; THEMIS-ASSURANCE-SPEC-001 17.2"),
    (p24_translator_report_not_evidence, "P24", "Translator report presented as evidence rejected POL-TRANSLATOR-NOT-EVIDENCE", "THEMIS-POLICY-001 7.2, 8.2, 8.3; THEMIS-ASSURANCE-SPEC-001 17.1"),
    (p25_missing_evidence_package_blocks, "P25", "Missing required input member blocks POL-INPUT-MISSING", "THEMIS-POLICY-001 5.2, 8.2"),
    (p26_unevaluable_added_rule_blocks, "P26", "Unevaluable added rule outcome unknown and blocks POL-RULE-UNEVALUABLE", "THEMIS-POLICY-001 5.2, 5.5, 6"),
    (p27_mandatory_domain_missing_blocks, "P27", "Missing mandatory domain coverage blocks POL-MANDATORY-DOMAIN", "THEMIS-POLICY-001 5.2"),
    (p28_dependency_on_unknown_blocks, "P28", "Dependency on unknown claim blocks POL-DEPENDENCY-STATUS", "THEMIS-POLICY-001 5.2; THEMIS-ASSURANCE-SPEC-001 17"),
    (p29_undeclared_capability_grant_blocks, "P29", "Undeclared capability grant blocks POL-CAPABILITY-GRANT", "THEMIS-POLICY-001 5.2"),
    (p30_unexcluded_critical_advisory_blocks, "P30", "Unexcluded critical advisory blocks POL-KNOWN-VULN-EXCLUSIONS", "THEMIS-POLICY-001 5.2"),
    (p31_profile_mismatch_blocks, "P31", "Policy and input assurance profile mismatch blocks POL-E-PROFILE", "THEMIS-POLICY-001 6, 8.2; D-07"),
    (p32_append_only_store, "P32", "Audit store append-only: second decision keeps first record and appends index", "THEMIS-POLICY-001 10; D-08"),
    (p33_verify_decision_rejects_tampered, "P33", "Tampered decision record rejected by verify-decision", "THEMIS-POLICY-001 9.2; D-08"),
    (p34_staging_production_thresholds_declared_pass, "P34", "Staging and production policies declare calibrated per-domain thresholds; staging allows with real campaign evidence", "THEMIS-POLICY-001 5.1, 5.2, 5.4; DR-ASR-D15 rev 1 A.2; THEMIS-ASSURANCE-SPEC-001 17.2"),
    (p35_staging_missing_or_empty_thresholds_fail_closed, "P35", "Missing or empty staging mutation thresholds fail closed and absent mutation evidence blocks POL-MUTATION", "THEMIS-POLICY-001 5.2, 5.4; DR-ASR-D15; THEMIS-ASSURANCE-SPEC-001 17.2"),
    (p36_staging_mutation_evidence_gaps_and_boundaries, "P36", "Undeclared threshold reference and scores below declared threshold block; exact threshold allows", "THEMIS-POLICY-001 5.2; DR-ASR-D15 A.2; THEMIS-ASSURANCE-SPEC-001 17.2"),
    (p37_application_code_gate_relation, "P37", "Application-code threshold equal to or above a gated class threshold is rejected; strictly lower passes", "THEMIS-POLICY-001 5.4, 6; DR-ASR-D15 gate relation; D-15"),
    (p38_development_profile_mutation_not_required, "P38", "Development policy does not require mutation evidence and POL-MUTATION stays not_applicable", "THEMIS-POLICY-001 5.1, 5.3; DR-ASR-D15 per-profile requirement; THEMIS-ASSURANCE-SPEC-001 17.2"),
]


def sanitize(value: str) -> str:
    return value.replace(str(ROOT), "<repo>")


def main() -> int:
    global TMP_ROOT, PROBE_BIN
    if any(ord(ch) > 127 for ch in Path(__file__).read_text(encoding="utf-8")):
        sys.stderr.write("suite source must be ASCII only\n")
        return 2
    TMP_ROOT = tempfile.mkdtemp(prefix="themis-policy-suite-")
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
            except Exception as exc:  # noqa: BLE001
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
            "suite": "policy",
            "total": total,
            "passed": passed,
            "failed": failed,
            "cases": records,
        }
        RESULTS_JSON.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        lines = [
            "# Promotion policy suite results",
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
