#!/usr/bin/env python3
"""Check tool for THEMIS-POLICY-001 promotion policy records and decision records.

Run from the repository root:

    python3 spec/policy/check-policy.py

Checks:
  1. The schema parses and is a valid JSON Schema draft 2020-12 document.
  2. Every fixture under spec/policy/fixtures/ validates against the
     closed-world schema.
  3. Every policy fixture recomputes its policy_record_hash, carries a
     policy-role signature that binds that hash and satisfies the policy
     floor table of section 5.4 (no weakening, no forbidden level name, the
     default rules mandatory for its profile present).
  4. Every decision record fixture recomputes its record_content_hash, binds
     the hash of the policy fixture it names, satisfies the section 9.1 and
     section 8.1 conventions (outcome enum, not_applicable reasons, blocking
     entries, allow only when every rule is satisfied or permitted
     not_applicable) and matches its evaluation input fixture.
  5. The index entry fixture matches the allowed decision record.
  6. The weakening and schema negative probes of section 11.2 are rejected
     with the expected code.
"""

from __future__ import annotations

import copy
import hashlib
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
POLICY_DIR = os.path.join(ROOT, "spec", "policy")
SCHEMA_PATH = os.path.join(POLICY_DIR, "themis-promotion-policy.schema.json")
FIXTURE_DIR = os.path.join(POLICY_DIR, "fixtures")

try:
    import jsonschema
except ImportError as error:  # pragma: no cover
    print(f"FAIL: jsonschema is required: {error}")
    sys.exit(1)

STATUSES = [
    "proven_static", "checked_static", "checked_runtime", "tested",
    "assumed", "unknown", "rejected", "not_applicable",
]
PROFILES = ["development", "staging", "production"]
DOMAINS = [
    "struct", "type", "mem", "life", "res", "eff", "cap", "conc",
    "errpath", "abi", "trans", "target", "dep", "runtime",
]
VR_OBLIGATIONS = ["VR-STRUCT", "VR-OWN", "VR-LIFE", "VR-EFF", "VR-CAP", "VR-EXH", "VR-ABI"]
TRANSLATOR_KINDS = [
    "themis.translation_report.v1",
    "themis.review_comment.v1",
    "themis.review_decision.v1",
]
V1_MUTATION_CLASSES = ["verifier_rules", "tctl_validator_rules", "claim_mapping_rules"]
# Calibrated per-domain mutation thresholds of DR-ASR-D15 revision 1 (Annex A) and
# the application-code baseline of the E14 campaign. A staging or production gated
# class threshold must be strictly above the baseline and at or above its calibrated
# value; the pending-campaign placeholder reference is rejected.
MUTATION_CALIBRATED = {
    "verifier_rules": (21, 25),
    "tctl_validator_rules": (19, 25),
    "claim_mapping_rules": (59, 100),
}
APPLICATION_CODE_BASELINE = (1, 2)
PENDING_MUTATION_REFERENCE = "e14-campaign-pending-uncalibrated"

# Default V1 rule set of section 5.1: rule_id -> (requirement, subject, min_status)
DEFAULT_RULES = {
    "POL-REJECTED-BLOCKS": ("status_prohibition", "mandatory_claims", None),
    "POL-UNKNOWN-BLOCKS": ("status_prohibition", "mandatory_claims", None),
    "POL-PROVEN-STATIC": ("min_status", "proven_static_claims", "proven_static"),
    "POL-RUNTIME-CHECK": ("min_status", "runtime_checked_claims", "checked_runtime"),
    "POL-TESTS-PASS": ("tests_pass", "tested_claims", None),
    "POL-ASSUMPTIONS-ACCEPTED": ("assumptions_accepted", "assumptions", None),
    "POL-STALE-BLOCK": ("freshness", "evidence_package", None),
    "POL-UNSIGNED-BLOCK": ("signature", "policy_and_decision_signatures", None),
    "POL-MUTATION": ("mutation_score", "mutation_evidence", None),
    "POL-KNOWN-VULN-EXCLUSIONS": ("dependency_status", "dependency_advisories", None),
    "POL-ROLLBACK-READINESS": ("rollback_readiness", "runtime_evidence", None),
    "POL-PROVENANCE": ("provenance_level", "package_provenance", None),
    "POL-MANDATORY-DOMAIN": ("mandatory_domain", "declared_domains", None),
    "POL-DEPENDENCY-STATUS": ("dependency_status", "claim_dependencies", None),
    "POL-CAPABILITY-GRANT": ("capability_grant", "capability_grants", None),
    "POL-TARGET-COMPATIBILITY": ("target_compatibility", "target_binding", None),
    "POL-TRANSLATOR-NOT-EVIDENCE": ("evidence_source", "evaluation_input", None),
    "POL-INPUT-MISSING": ("evidence_source", "evaluation_input", None),
    "POL-RULE-UNEVALUABLE": ("rule_evaluability", "rule_set", None),
    "POL-INDEPENDENT-VERIFIER": ("min_status", "independent_verifier_obligations", "checked_static"),
    "POL-TCB-MANIFEST": ("tcb_manifest", "tcb_manifest_binding", None),
    "POL-INDEPENDENT-REVIEWER": ("independent_reviewer", "independent_reviewer_record", None),
}

PROFILE_EXCLUSIONS = {
    "development": {
        "POL-MUTATION", "POL-INDEPENDENT-VERIFIER",
        "POL-TCB-MANIFEST", "POL-INDEPENDENT-REVIEWER",
    },
    "staging": {"POL-TCB-MANIFEST", "POL-INDEPENDENT-REVIEWER"},
    "production": set(),
}

PERMITTED_NA = {
    "POL-MUTATION": {"profile_excludes_requirement"},
    "POL-INDEPENDENT-VERIFIER": {"profile_excludes_requirement"},
    "POL-TCB-MANIFEST": {"profile_excludes_requirement"},
    "POL-INDEPENDENT-REVIEWER": {"profile_excludes_requirement"},
    "POL-PROVEN-STATIC": {"no_claim_with_required_status"},
    "POL-RUNTIME-CHECK": {"no_claim_with_required_status"},
    "POL-TESTS-PASS": {"no_claim_with_required_status"},
    "POL-ROLLBACK-READINESS": {"no_runtime_change"},
    "POL-CAPABILITY-GRANT": {"no_capability_grants_declared"},
    "POL-KNOWN-VULN-EXCLUSIONS": {"no_dependency_advisories"},
}

LEVEL_NAME_RE = re.compile(
    r"DO-178|DO178|IEC[ \-]?61508|ISO[ \-]?26262|DAL[ \-][A-D]\b|\bSIL[ \-]?[1-4]\b|\bASIL\b"
)
HASH_EXCLUDED_TOP = (
    "package_hash", "provenance", "created_at", "supersedes",
    "freshness_state", "last_validated_at", "invalidated_by_event_id",
)

FAILURES = []


def fail(message):
    FAILURES.append(message)


def jcs(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode("utf-8")


def sha_hex(data):
    return hashlib.sha256(data).hexdigest()


def digest_record(hexdigest):
    return {"canonicalization_version": "jcs-rfc8785-1", "hash_algorithm": "sha-256", "digest": hexdigest}


def policy_hash(policy):
    body = copy.deepcopy(policy)
    for key in ("policy_record_hash", "signatures", "created_at"):
        body.pop(key, None)
    return digest_record(sha_hex(jcs(body)))


def decision_hash(decision):
    body = copy.deepcopy(decision)
    for key in ("record_content_hash", "signatures", "timestamp", "explanation_reference"):
        body.pop(key, None)
    return digest_record(sha_hex(jcs(body)))


def input_hash(inp):
    body = copy.deepcopy(inp)
    body.pop("created_at", None)
    return digest_record(sha_hex(jcs(body)))


def package_hash(package):
    body = copy.deepcopy(package)
    for key in HASH_EXCLUDED_TOP:
        body.pop(key, None)
    body["claims"] = sorted(body.get("claims", []), key=lambda c: c["claim_id"])
    body["evidence"] = sorted(body.get("evidence", []), key=lambda e: e["evidence_id"])
    body["assumptions"] = sorted(body.get("assumptions", []), key=lambda a: a["assumption_id"])
    for rec in body["evidence"]:
        if rec.get("evidence_kind") == "operational":
            rec["operational"].pop("operational_log", None)
    return digest_record(sha_hex(jcs(body)))


# ---------------------------------------------------------------------------
# Policy validation (section 5.4 floors and section 6 error codes)
# ---------------------------------------------------------------------------

def _strings(obj):
    if isinstance(obj, str):
        yield obj
    elif isinstance(obj, dict):
        for value in obj.values():
            yield from _strings(value)
    elif isinstance(obj, list):
        for value in obj:
            yield from _strings(value)


def _fraction(score):
    return score["numerator"] / score["denominator"]


def _ratio(pair):
    return pair[0] / pair[1]


def _rule_floor(rule, profile, policy):
    """Return a weakening message for a default rule, or None."""
    rid = rule["rule_id"]
    p = rule["parameters"]
    if rid == "POL-REJECTED-BLOCKS":
        if "rejected" not in p["forbidden_statuses"]:
            return "rejected not forbidden"
    elif rid == "POL-UNKNOWN-BLOCKS":
        if "unknown" not in p["forbidden_statuses"]:
            return "unknown not forbidden"
    elif rid == "POL-PROVEN-STATIC":
        accepted = set(p["accepted_statuses"])
        if "proven_static" not in accepted or not accepted <= {"proven_static", "checked_static"}:
            return "proven_static accepted set weakened"
    elif rid == "POL-RUNTIME-CHECK":
        if set(p["accepted_statuses"]) != {"checked_runtime"}:
            return "runtime check accepted set weakened"
    elif rid == "POL-TESTS-PASS":
        if p["failure_count_max"] != 0:
            return "failure_count_max above zero"
    elif rid == "POL-ASSUMPTIONS-ACCEPTED":
        if profile == "production" and p["require_all_in_scope_accepted"] is not True:
            return "production require_all_in_scope_accepted false"
    elif rid == "POL-STALE-BLOCK":
        if p["freshness_states_allowed"] != ["fresh"]:
            return "freshness_states_allowed not exactly fresh"
        if p["require_revision_binding"] is not True:
            return "require_revision_binding false"
        if p["require_package_hash_recompute"] is not True:
            return "require_package_hash_recompute false"
    elif rid == "POL-UNSIGNED-BLOCK":
        if not {"policy", "decision_record"} <= set(p["roles_required"]):
            return "roles_required misses a role"
    elif rid == "POL-MUTATION":
        gated = p["gated_classes"]
        thresholds = p["mutation_thresholds"]
        if profile == "development" and not gated and not thresholds:
            return None
        if not set(V1_MUTATION_CLASSES) <= set(gated):
            return "gated_classes misses a V1 class"
        if "application_code" in gated:
            return "application_code gated"
        for klass in V1_MUTATION_CLASSES:
            entry = thresholds.get(klass)
            if entry is None:
                return f"missing threshold for {klass}"
            if not entry.get("threshold_reference"):
                return f"missing threshold_reference for {klass}"
            if entry["threshold_reference"] == PENDING_MUTATION_REFERENCE:
                return f"pending-campaign threshold_reference for {klass}"
            score = entry["minimum_score"]
            if score["denominator"] < 1 or score["numerator"] < 0 or score["numerator"] > score["denominator"]:
                return f"invalid minimum_score for {klass}"
            got = score["numerator"] / score["denominator"]
            if got <= _ratio(APPLICATION_CODE_BASELINE):
                return f"threshold for {klass} not strictly above the application-code baseline"
            if got < _ratio(MUTATION_CALIBRATED[klass]):
                return f"threshold for {klass} below the calibrated value"
        if "application_code" in thresholds:
            app = thresholds["application_code"]
            if not app.get("threshold_reference"):
                return "missing threshold_reference for application_code"
            if app["threshold_reference"] == PENDING_MUTATION_REFERENCE:
                return "pending-campaign threshold_reference for application_code"
            for klass in V1_MUTATION_CLASSES:
                if _fraction(app["minimum_score"]) >= _fraction(thresholds[klass]["minimum_score"]):
                    return "application_code threshold not strictly lower"
    elif rid == "POL-KNOWN-VULN-EXCLUSIONS":
        if not p["vulnerability_source"]:
            return "empty vulnerability_source"
        if not {"critical", "high"} <= set(p["blocking_severities"]):
            return "blocking_severities misses critical or high"
        for exc in p["exclusions"]:
            if not (exc["advisory_id"] and exc["justification"] and exc["approver_role"]):
                return "exclusion field empty"
    elif rid == "POL-ROLLBACK-READINESS":
        level = p["requirement_level"]
        if profile == "production" and level != "required":
            return "production rollback requirement_level weakened"
    elif rid == "POL-PROVENANCE":
        required = p["required_provenance_level"]
        floor = {"development": {"L1", "L2", "L3"}, "staging": {"L2", "L3"}, "production": {"L3"}}[profile]
        if required not in floor:
            return f"required_provenance_level {required} below the {profile} floor"
        if p["allow_declared_gap"] and profile != "production":
            return "declared gap allowed outside production"
        if p["allow_declared_gap"] and p["gap_requires_reviewer_acceptance"] is not True:
            return "declared gap without reviewer acceptance"
        if profile == "production" and p["allow_declared_gap"] is not True:
            return "production L3 target without declared gap path"
    elif rid == "POL-MANDATORY-DOMAIN":
        if set(p["domains"]) != set(DOMAINS):
            return "mandatory domains dropped"
    elif rid == "POL-DEPENDENCY-STATUS":
        if p["require_established_dependencies"] is not True:
            return "require_established_dependencies false"
    elif rid == "POL-CAPABILITY-GRANT":
        if p["forbid_undeclared_grants"] is not True:
            return "forbid_undeclared_grants false"
    elif rid == "POL-TARGET-COMPATIBILITY":
        if policy["target_profile"] not in p["supported_target_profiles"]:
            return "policy target_profile outside supported_target_profiles"
    elif rid == "POL-TRANSLATOR-NOT-EVIDENCE":
        if not set(TRANSLATOR_KINDS) <= set(p["forbidden_record_kinds"]):
            return "translator record kind dropped"
        if p["on_forbidden_present"] != "block":
            return "on_forbidden_present not block"
    elif rid == "POL-INPUT-MISSING":
        if not {"policy_record", "evaluation_input", "evidence_package"} <= set(p["required_inputs"]):
            return "required_inputs dropped"
        if p["on_forbidden_present"] != "block":
            return "on_forbidden_present not block"
    elif rid == "POL-RULE-UNEVALUABLE":
        if p["on_unknown_rule_id"] != "block" or p["on_not_evaluable"] != "block":
            return "rule_evaluability not fail closed"
    elif rid == "POL-INDEPENDENT-VERIFIER":
        accepted = set(p["accepted_statuses"])
        if "checked_static" not in accepted or not accepted <= {"proven_static", "checked_static"}:
            return "independent verifier accepted set weakened"
        if not set(VR_OBLIGATIONS) <= set(p["verified_obligation_ids"]):
            return "verified_obligation_ids dropped"
    elif rid == "POL-TCB-MANIFEST":
        if p["manifest_hash_bound"] is not True or p["require_profile_match"] is not True:
            return "tcb manifest flag false"
        states = set(p["accept_entry_states"])
        if not states or not states <= {"validated", "explicitly_accepted"}:
            return "accept_entry_states admits an unaccepted state"
    elif rid == "POL-INDEPENDENT-REVIEWER":
        if p["distinct_from_author"] is not True:
            return "distinct_from_author false"
        if p["reviewer_kind_required"] != "human":
            return "reviewer_kind_required not human"
        if p["require_reviewer_did_not_produce_evidence"] is not True:
            return "reviewer evidence producer allowed"
    return None


def policy_errors(policy):
    """Return a list of (code, message) for a schema-valid policy record."""
    errors = []
    profile = policy["assurance_profile"]
    if profile not in PROFILES:
        errors.append(("POL-E-PROFILE", "unknown assurance_profile " + str(profile)))
        return errors
    sp = policy["signature_policy"]
    if sp["root"]["offline"] is not True or not sp["root"]["key_ids"]:
        errors.append(("POL-E-SIGNATURE", "root role not offline or no root key"))
    policy_keys = set(sp["policy"]["key_ids"])
    decision_keys = set(sp["decision_record"]["key_ids"])
    if policy_keys & decision_keys:
        errors.append(("POL-E-SIGNATURE", "policy and decision_record roles share a key id"))
    for role in ("policy", "decision_record"):
        obj = sp[role]
        if obj["threshold"] < 1 or obj["threshold"] > len(obj["key_ids"]) or not obj["key_ids"]:
            errors.append(("POL-E-SIGNATURE", f"{role} role threshold or key list invalid"))
    if policy["target_profile"] not in policy["supported_target_profiles"]:
        errors.append(("POL-E-FIELD", "policy target_profile outside supported_target_profiles"))
    seen = set()
    for rule in policy["rules"]:
        rid = rule["rule_id"]
        if rid in seen:
            errors.append(("POL-E-RULE-ID", f"duplicate rule_id {rid}"))
            continue
        seen.add(rid)
        if rid in DEFAULT_RULES:
            requirement, subject, min_status = DEFAULT_RULES[rid]
            if rule["requirement"] != requirement:
                errors.append(("POL-E-RULE-ID", f"{rid}: requirement {rule['requirement']} differs from default"))
                continue
            if rule["subject"] != subject:
                errors.append(("POL-E-RULE-ID", f"{rid}: subject {rule['subject']} differs from default"))
                continue
            if rule.get("min_status") != min_status:
                errors.append(("POL-E-RULE-ID", f"{rid}: min_status {rule.get('min_status')} differs from default"))
                continue
            reason = _rule_floor(rule, profile, policy)
            if reason:
                errors.append(("POL-E-WEAKEN", f"{rid}: {reason}"))
        else:
            if not rule.get("rationale"):
                errors.append(("POL-E-RULE-ID", f"{rid}: added rule without rationale"))
    required = set(DEFAULT_RULES) - PROFILE_EXCLUSIONS[profile]
    missing = sorted(required - seen)
    for rid in missing:
        errors.append(("POL-E-WEAKEN", f"{rid}: mandatory default rule missing for {profile}"))
    for text in _strings(policy):
        if LEVEL_NAME_RE.search(text):
            errors.append(("POL-E-LEVEL-NAME", "policy string names an external assurance level: " + text[:80]))
            break
    return errors


def signature_errors(record, hash_field, policy, roles):
    """Return a list of failing reasons for the record signatures of the given roles."""
    errors = []
    sp = policy["signature_policy"]
    entries = record.get("signatures", [])
    content_hash = record[hash_field]
    for role in roles:
        role_entries = [e for e in entries if e["role"] == role]
        if not role_entries:
            errors.append(f"{role}: unsigned")
            continue
        threshold = sp[role]["threshold"]
        key_ids = set(sp[role]["key_ids"])
        if len(role_entries) < threshold:
            errors.append(f"{role}: under_threshold")
            continue
        for entry in role_entries:
            if entry["key_id"] not in key_ids:
                errors.append(f"{role}: untrusted_key {entry['key_id']}")
            if entry["signed_input_digest"] != content_hash:
                errors.append(f"{role}: digest_mismatch")
    return errors


# ---------------------------------------------------------------------------
# Decision record convention checks (section 8.1, 9.1, 13.1)
# ---------------------------------------------------------------------------

def decision_errors(decision, policy, inp):
    errors = []
    recomputed = decision_hash(decision)
    if decision["record_content_hash"] != recomputed:
        errors.append(("POL-VR-04", "record_content_hash does not recompute"))
    for reason in signature_errors(decision, "record_content_hash", policy, ["decision_record"]):
        errors.append(("POL-UNSIGNED-BLOCK", "decision signature: " + reason))
    if (decision["policy_id"] != policy["policy_id"]
            or decision["policy_version"] != policy["policy_version"]
            or decision["policy_record_hash"] != policy["policy_record_hash"]):
        errors.append(("POL-VR-23", "policy identity or hash differs from the policy record"))
    if decision["policy_record_hash"] != policy_hash(policy):
        errors.append(("POL-VR-23", "policy_record_hash does not recompute from the policy record"))
    policy_rule_ids = [r["rule_id"] for r in policy["rules"]]
    evaluated_ids = [r["rule_id"] for r in decision["rules_evaluated"]]
    if sorted(evaluated_ids) != sorted(policy_rule_ids):
        errors.append(("POL-VR-19", "rules_evaluated does not match the policy rule set"))
    for entry in decision["rules_evaluated"]:
        rid = entry["rule_id"]
        outcome = entry["outcome"]
        if not entry["inputs"]:
            errors.append(("POL-VR-19", f"{rid}: empty inputs"))
        if outcome not in ("satisfied", "violated", "unknown", "not_applicable"):
            errors.append(("POL-VR-17", f"{rid}: outcome outside the owning enum"))
        if outcome == "not_applicable":
            if entry["not_applicable_reason"] not in PERMITTED_NA.get(rid, set()):
                errors.append(("POL-VR-18", f"{rid}: not_applicable reason not permitted"))
        elif entry["not_applicable_reason"] is not None:
            errors.append(("POL-VR-18", f"{rid}: not_applicable_reason set without not_applicable"))
        if outcome in ("violated", "unknown") and not entry["reason"]:
            errors.append(("POL-VR-17", f"{rid}: missing reason for outcome {outcome}"))
    allowed = all(e["outcome"] in ("satisfied", "not_applicable") for e in decision["rules_evaluated"])
    if decision["decision"] == "allow":
        if not allowed or decision["blocking"]:
            errors.append(("POL-VR-17", "allow with a non-satisfied rule or non-empty blocking"))
    else:
        if not decision["blocking"]:
            errors.append(("POL-VR-17", "block with empty blocking"))
    for b in decision["blocking"]:
        if b["outcome"] not in ("violated", "unknown"):
            errors.append(("POL-VR-17", "blocking outcome outside violated/unknown"))
        if not b["reason"] or not b["input_refs"]:
            errors.append(("POL-VR-17", "blocking entry without reason or input_refs"))
    claims = sorted(inp["evidence_package"]["claims"], key=lambda c: c["claim_id"])
    if [c["claim_id"] for c in decision["claims_considered"]] != [c["claim_id"] for c in claims]:
        errors.append(("POL-VR-20", "claims_considered does not match the package claims"))
    if decision["assurance_package_hash"] != inp["evidence_package"]["package_hash"]:
        errors.append(("POL-VR-24", "assurance_package_hash differs from the package"))
    if decision["assurance_package_hash"] != package_hash(inp["evidence_package"]):
        errors.append(("POL-VR-24", "package_hash does not recompute"))
    if decision["input_record_hash"] != input_hash(inp):
        errors.append(("POL-VR-24", "input_record_hash does not recompute"))
    if inp["policy_ref"]["policy_record_hash"] != policy["policy_record_hash"]:
        errors.append(("POL-VR-23", "evaluation input policy_ref differs from the policy record"))
    revision = inp["revision"]
    for art in decision["artifacts"]:
        if art["source_revision"] != revision["source_revision"] or art["tir_hash"] != revision["tir_hash"]:
            errors.append(("POL-VR-24", "artifact revision triple differs from the input"))
    build = [a for a in decision["artifacts"] if a["artifact_kind"] == "build_artifact"]
    if not build or build[0]["content_hash"] != inp["evaluated_artifact_hash"]:
        errors.append(("POL-VR-24", "build_artifact hash differs from evaluated_artifact_hash"))
    if decision["subject_revision"] != revision["source_revision"] or decision["tir_hash"] != revision["tir_hash"]:
        errors.append(("POL-VR-24", "subject revision differs from the input revision"))
    return errors


def index_errors(entry, decision):
    errors = []
    if entry["decision_id"] != decision["decision_id"]:
        errors.append(("POL-VR-21", "index decision_id differs"))
    if entry["record_content_hash"] != decision["record_content_hash"]:
        errors.append(("POL-VR-21", "index record_content_hash differs"))
    if entry["record_content_hash"] != decision_hash(decision):
        errors.append(("POL-VR-21", "index hash does not recompute"))
    date = decision["timestamp"][:10]
    expected = "decisions/" + date + "/" + decision["decision_id"] + ".json"
    if entry["audit_path"] != expected:
        errors.append(("POL-VR-22", "audit_path differs from decisions/<date>/<decision_id>.json"))
    if entry["timestamp"] != decision["timestamp"] or entry["decision"] != decision["decision"]:
        errors.append(("POL-VR-21", "index timestamp or decision differs"))
    return errors


def main():
    with open(SCHEMA_PATH, "r", encoding="utf-8") as fh:
        schema = json.load(fh)
    jsonschema.Draft202012Validator.check_schema(schema)
    validator = jsonschema.Draft202012Validator(schema)
    print("schema: draft 2020-12 valid")

    names = sorted(os.listdir(FIXTURE_DIR))
    records = {}
    for name in names:
        if not name.endswith(".json"):
            continue
        with open(os.path.join(FIXTURE_DIR, name), "r", encoding="utf-8") as fh:
            record = json.load(fh)
        records[name] = record
        errs = sorted(validator.iter_errors(record), key=lambda e: list(e.path))
        if errs:
            for e in errs[:5]:
                fail(f"{name}: schema: {list(e.path)}: {e.message[:200]}")
            print(f"FAIL {name}: {len(errs)} schema errors")
        else:
            print(f"ok   {name}: schema valid")

    policies = {n: records[n] for n in ("policy.development.json", "policy.staging.json", "policy.production.json")}
    for name, policy in policies.items():
        recomputed = policy_hash(policy)
        if policy["policy_record_hash"] != recomputed:
            fail(f"{name}: policy_record_hash does not recompute")
        sig_errors = signature_errors(policy, "policy_record_hash", policy, ["policy"])
        for message in sig_errors:
            fail(f"{name}: signature: {message}")
        errs = policy_errors(policy)
        for code, message in errs:
            fail(f"{name}: {code}: {message}")
        if not errs and not sig_errors and policy["policy_record_hash"] == recomputed:
            print(f"ok   {name}: hash, signatures and floor table hold")

    pol_dev = policies["policy.development.json"]
    inp_allow = records["evaluation-input.development.json"]
    inp_block = records["evaluation-input.development.block.json"]
    dec_allow = records["decision-record.allow.json"]
    dec_block = records["decision-record.block.json"]
    index_entry = records["index-entry.json"]

    for name, record in (("evaluation-input.development.json", inp_allow),
                         ("evaluation-input.development.block.json", inp_block)):
        if record["evidence_package"]["package_hash"] != package_hash(record["evidence_package"]):
            fail(f"{name}: embedded package_hash does not recompute")
        if record["policy_ref"]["policy_record_hash"] != pol_dev["policy_record_hash"]:
            fail(f"{name}: policy_ref differs from the development policy")

    for name, dec, inp in (("decision-record.allow.json", dec_allow, inp_allow),
                           ("decision-record.block.json", dec_block, inp_block)):
        errs = decision_errors(dec, pol_dev, inp)
        for code, message in errs:
            fail(f"{name}: {code}: {message}")
        if not errs:
            print(f"ok   {name}: hash, signature, outcomes and blocking conventions hold")

    errs = index_errors(index_entry, dec_allow)
    for code, message in errs:
        fail(f"index-entry.json: {code}: {message}")
    if not errs:
        print("ok   index-entry.json: audit path and record hash hold")

    # -----------------------------------------------------------------------
    # Negative probes (section 11.2)
    # -----------------------------------------------------------------------
    probe_results = []

    def expect_schema_reject(label, mutate, base="policy.production.json"):
        rec = copy.deepcopy(records[base])
        mutate(rec)
        ok = not validator.is_valid(rec)
        probe_results.append((label, ok, "schema reject" if ok else "schema ACCEPTED"))

    def expect_code(label, mutate, expected_code, base="policy.production.json"):
        rec = copy.deepcopy(records[base])
        mutate(rec)
        codes = [c for c, _ in policy_errors(rec)]
        ok = expected_code in codes
        probe_results.append((label, ok, "codes=" + ",".join(codes)))

    def find_rule(policy, rule_id):
        for rule in policy["rules"]:
            if rule["rule_id"] == rule_id:
                return rule
        raise KeyError(rule_id)

    # N01 production provenance L1
    expect_code("N01 provenance L1 in production",
                lambda p: find_rule(p, "POL-PROVENANCE")["parameters"].update({"required_provenance_level": "L1"}),
                "POL-E-WEAKEN")
    # N02 production allow_declared_gap false
    expect_code("N02 allow_declared_gap false in production",
                lambda p: find_rule(p, "POL-PROVENANCE")["parameters"].update({"allow_declared_gap": False}),
                "POL-E-WEAKEN")
    # N03 freshness allows stale
    expect_code("N03 freshness_states_allowed stale",
                lambda p: find_rule(p, "POL-STALE-BLOCK")["parameters"].update({"freshness_states_allowed": ["fresh", "stale"]}),
                "POL-E-WEAKEN")
    # N04 staging with empty mutation thresholds
    expect_code("N04 staging mutation_thresholds empty",
                lambda p: find_rule(p, "POL-MUTATION")["parameters"].update({"mutation_thresholds": {}}),
                "POL-E-WEAKEN", base="policy.staging.json")
    # N05 application_code threshold equal to verifier threshold
    def n05(p):
        params = find_rule(p, "POL-MUTATION")["parameters"]
        params["mutation_thresholds"]["application_code"] = {"minimum_score": {"numerator": 21, "denominator": 25},
                                                            "threshold_reference": "app-threshold"}
    expect_code("N05 application_code threshold equal to verifier threshold", n05, "POL-E-WEAKEN",
                base="policy.staging.json")
    # N30 gated class threshold_reference still the pending-campaign placeholder
    def n30(p):
        params = find_rule(p, "POL-MUTATION")["parameters"]
        params["mutation_thresholds"]["verifier_rules"]["threshold_reference"] = PENDING_MUTATION_REFERENCE
    expect_code("N30 pending-campaign placeholder threshold_reference", n30, "POL-E-WEAKEN",
                base="policy.staging.json")
    # N31 gated class threshold at the application-code baseline
    def n31(p):
        params = find_rule(p, "POL-MUTATION")["parameters"]
        params["mutation_thresholds"]["verifier_rules"]["minimum_score"] = {"numerator": 1, "denominator": 2}
    expect_code("N31 gated threshold at application-code baseline", n31, "POL-E-WEAKEN",
                base="policy.staging.json")
    # N32 gated class threshold below the calibrated campaign value
    def n32(p):
        params = find_rule(p, "POL-MUTATION")["parameters"]
        params["mutation_thresholds"]["claim_mapping_rules"]["minimum_score"] = {"numerator": 11, "denominator": 20}
    expect_code("N32 gated threshold below calibrated value", n32, "POL-E-WEAKEN",
                base="policy.production.json")
    # N33 one gated class threshold omitted
    def n33(p):
        params = find_rule(p, "POL-MUTATION")["parameters"]
        params["mutation_thresholds"].pop("tctl_validator_rules")
    expect_code("N33 missing gated class threshold", n33, "POL-E-WEAKEN",
                base="policy.production.json")
    # N06 failure_count_max 1
    expect_code("N06 failure_count_max 1",
                lambda p: find_rule(p, "POL-TESTS-PASS")["parameters"].update({"failure_count_max": 1}),
                "POL-E-WEAKEN")
    # N07 on_forbidden_present ignore
    expect_code("N07 on_forbidden_present ignore",
                lambda p: find_rule(p, "POL-TRANSLATOR-NOT-EVIDENCE")["parameters"].update({"on_forbidden_present": "ignore"}),
                "POL-E-WEAKEN")
    # N08 drop domain dep
    def n08(p):
        params = find_rule(p, "POL-MANDATORY-DOMAIN")["parameters"]
        params["domains"] = [d for d in params["domains"] if d != "dep"]
    expect_code("N08 mandatory domain dropped", n08, "POL-E-WEAKEN")
    # N09 default rule id reused for another requirement
    def n09(p):
        rule = find_rule(p, "POL-REJECTED-BLOCKS")
        rule["requirement"] = "freshness"
        rule["parameters"] = {"freshness_states_allowed": ["fresh"], "require_revision_binding": True,
                              "require_package_hash_recompute": True}
    expect_code("N09 default rule id reused with another requirement", n09, "POL-E-RULE-ID")
    # N10 added rule without rationale
    def n10(p):
        p["rules"].append({
            "rule_id": "POL-EXTRA-001",
            "requirement": "min_status",
            "subject": "mandatory_claims",
            "min_status": "checked_static",
            "parameters": {"accepted_statuses": ["checked_static"]},
        })
        # schema requires rationale? it is nullable, so the record stays schema-valid;
        # the floor validator rejects the added rule without a rationale.
    expect_code("N10 added rule without rationale", n10, "POL-E-RULE-ID")
    # N11 forbidden level name
    expect_code("N11 level name DO-178C in rationale",
                lambda p: p.update({"rationale": p["rationale"] + " Aligned with DO-178C DAL A."}),
                "POL-E-LEVEL-NAME")
    # N12 profile default rejected by schema
    expect_schema_reject("N12 assurance_profile default", lambda p: p.update({"assurance_profile": "default"}))
    # N13 unknown field and unknown parameter member
    expect_schema_reject("N13a unknown top-level field", lambda p: p.update({"waive_defaults": True}))
    expect_schema_reject("N13b unknown parameter member",
                         lambda p: find_rule(p, "POL-STALE-BLOCK")["parameters"].update({"allow_stale": True}))
    # N14 signature policy role overlap or online root
    def n14(p):
        p["signature_policy"]["decision_record"]["key_ids"] = ["key-policy-0001"]
    expect_code("N14a role key overlap", n14, "POL-E-SIGNATURE")
    expect_code("N14b root online",
                lambda p: p["signature_policy"]["root"].update({"offline": False}),
                "POL-E-SIGNATURE")
    # N14c root offline only; schema still accepts offline false; floor check catches it
    # missing mandatory default rule for staging
    expect_code("N15 staging missing POL-MUTATION",
                lambda p: p.update({"rules": [r for r in p["rules"] if r["rule_id"] != "POL-MUTATION"]}),
                "POL-E-WEAKEN", base="policy.staging.json")
    # N18 decision signature digest mismatch
    rec = copy.deepcopy(dec_allow)
    rec["signatures"][0]["signed_input_digest"] = digest_record("0" * 64)
    got = [c for c, _ in decision_errors(rec, pol_dev, inp_allow)]
    probe_results.append(("N18 decision signature digest mismatch", "POL-UNSIGNED-BLOCK" in got, "codes=" + ",".join(got)))
    # N18b policy signature digest mismatch
    rec = copy.deepcopy(pol_dev)
    rec["signatures"][0]["signed_input_digest"] = digest_record("0" * 64)
    got = signature_errors(rec, "policy_record_hash", rec, ["policy"])
    probe_results.append(("N18b policy signature digest mismatch", "policy: digest_mismatch" in got, "reasons=" + ",".join(got)))
    # N19 unsigned policy
    rec = copy.deepcopy(pol_dev)
    rec["signatures"] = []
    got = signature_errors(rec, "policy_record_hash", rec, ["policy"])
    probe_results.append(("N19 unsigned policy", any("unsigned" in g for g in got), "reasons=" + ",".join(got)))
    # N20 decision record allow with a violated rule
    rec = copy.deepcopy(dec_allow)
    for entry in rec["rules_evaluated"]:
        if entry["rule_id"] == "POL-STALE-BLOCK":
            entry["outcome"] = "violated"
            entry["reason"] = "evidence_not_fresh"
    got = [c for c, _ in decision_errors(rec, pol_dev, inp_allow)]
    probe_results.append(("N20 allow with violated rule invalid", "POL-VR-17" in got, "codes=" + ",".join(got)))
    # N21 decision record not_applicable with a non-permitted reason
    rec = copy.deepcopy(dec_allow)
    for entry in rec["rules_evaluated"]:
        if entry["rule_id"] == "POL-REJECTED-BLOCKS":
            entry["outcome"] = "not_applicable"
            entry["not_applicable_reason"] = "profile_excludes_requirement"
    got = [c for c, _ in decision_errors(rec, pol_dev, inp_allow)]
    probe_results.append(("N21 not_applicable without a permitted reason", "POL-VR-18" in got, "codes=" + ",".join(got)))
    # N22 decision record cites a rule outside the policy
    rec = copy.deepcopy(dec_allow)
    rec["rules_evaluated"][0]["rule_id"] = "POL-NOT-IN-POLICY"
    got = [c for c, _ in decision_errors(rec, pol_dev, inp_allow)]
    probe_results.append(("N22 unknown rule_id in rules_evaluated", "POL-VR-19" in got, "codes=" + ",".join(got)))
    # N23 record_content_hash mismatch
    rec = copy.deepcopy(dec_allow)
    rec["decision"] = "block"
    got = [c for c, _ in decision_errors(rec, pol_dev, inp_allow)]
    probe_results.append(("N23 content hash mismatch", "POL-VR-04" in got, "codes=" + ",".join(got)))
    # N24 index entry mismatch and wrong audit path
    rec = copy.deepcopy(index_entry)
    rec["audit_path"] = "decisions/2026-12-30/" + rec["decision_id"] + ".json"
    got = [c for c, _ in index_errors(rec, dec_allow)]
    probe_results.append(("N24 index audit path date mismatch", "POL-VR-22" in got, "codes=" + ",".join(got)))
    # N25 decision record unknown field
    rec = copy.deepcopy(dec_allow)
    rec["extra"] = 1
    probe_results.append(("N25 decision record unknown field", not validator.is_valid(rec), "schema"))
    # N26 bare digest string rejected
    rec = copy.deepcopy(dec_allow)
    rec["record_content_hash"] = rec["record_content_hash"]["digest"]
    probe_results.append(("N26 bare digest string", not validator.is_valid(rec), "schema"))
    # N27 translator record in presented_records is schema-valid input; the rule is violated
    rec = copy.deepcopy(inp_block)
    kinds = [r["record_kind"] for r in rec["presented_records"]]
    probe_results.append(("N27 translator record present in block input",
                          "themis.translation_report.v1" in kinds and validator.is_valid(rec), "input valid + translator kind present"))
    # N28 evidence_source rule catches translator producer id in a claim
    translated = copy.deepcopy(inp_allow)
    translated["evidence_package"]["claims"][0]["producer_id"] = "producer.translator"
    rule = find_rule(pol_dev, "POL-TRANSLATOR-NOT-EVIDENCE")
    caught = any(c["producer_id"] == "producer.translator" for c in translated["evidence_package"]["claims"]) and \
        "translator" in rule["parameters"]["forbidden_producer_kinds"]
    probe_results.append(("N28 translator producer id is forbidden by policy", caught, "rule parameter href"))
    # N29 production policy target_profile outside supported_target_profiles
    expect_code("N29 target_profile outside supported_target_profiles",
                lambda p: p["supported_target_profiles"].remove(p["target_profile"]),
                "POL-E-FIELD")

    passed = 0
    for label, ok, detail in probe_results:
        if ok:
            passed += 1
        else:
            fail(f"probe {label}: {detail}")
            print(f"FAIL probe {label}: {detail}")
    print(f"probes: {passed}/{len(probe_results)} passed")

    if FAILURES:
        print(f"FAIL: {len(FAILURES)} failures")
        for message in FAILURES:
            print(" -", message)
        return 1
    print("PASS: all checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
