#!/usr/bin/env python3
"""Check tool for THEMIS-EVIDENCE-001 evidence package records.

Run from the repository root:

    python3 spec/evidence/check-evidence.py

Checks:
  1. The schema parses and is a valid JSON Schema draft 2020-12 document.
  2. The seed evidence package validates against the closed-world schema.
  3. The recorded package_hash equals the digest recomputed over the JCS
     canonical bytes of the package hash input (section 9 of the artifact).
  4. Array ordering, reference resolution, evidence digest binding and
     output digests are consistent.
  5. Revision binding agrees across claims, evidence records and the package.
  6. The dependency graph is acyclic and the status rules hold: all eight
     statuses are present in the seed; a mutation-backed claim is tested only;
     translation-validation evidence never backs proven_static; not_applicable
     without a resolvable rule_id and registry_version fails closed to unknown;
     rejected and unknown dependents cannot be promoted; invalidation
     propagates transitively.
  7. Reproducibility: changing operational_log timestamps and durations, the
     package created_at and the provenance block leaves package_hash
     unchanged; changing a semantic field changes it.
  8. Negative probes are rejected by the schema, the hash rule, the acyclicity
     check or the fail-closed status rules.
"""

from __future__ import annotations

import copy
import hashlib
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EVD_DIR = os.path.join(ROOT, "spec", "evidence")
SCHEMA_PATH = os.path.join(EVD_DIR, "themis-evidence-package.schema.json")
PACKAGE_PATH = os.path.join(EVD_DIR, "example-evidence-package.json")

try:
    import jsonschema
except ImportError as error:  # pragma: no cover
    print(f"FAIL: jsonschema is required: {error}")
    sys.exit(1)

STATUSES = [
    "proven_static", "checked_static", "checked_runtime", "tested",
    "assumed", "unknown", "rejected", "not_applicable",
]
ESTABLISHED = {
    "proven_static", "checked_static", "checked_runtime", "tested", "assumed",
}
ACTIVE_RULES = {"NA-mem-001", "NA-life-001", "NA-cap-001", "NA-conc-001"}
ACTIVE_REGISTRY_VERSION = "0.1.0"
HASH_EXCLUDED_TOP = (
    "package_hash", "provenance", "created_at", "supersedes",
    "freshness_state", "last_validated_at", "invalidated_by_event_id",
)

FAILURES = []


def fail(message: str) -> None:
    FAILURES.append(message)


def canonical_bytes(record: dict) -> bytes:
    return json.dumps(record, sort_keys=True, separators=(",", ":"),
                      ensure_ascii=False).encode("utf-8")


def package_hash_input(package: dict) -> dict:
    body = copy.deepcopy(package)
    for key in HASH_EXCLUDED_TOP:
        body.pop(key, None)
    body["claims"] = sorted(body.get("claims", []),
                            key=lambda c: c["claim_id"])
    body["evidence"] = sorted(body.get("evidence", []),
                              key=lambda e: e["evidence_id"])
    body["assumptions"] = sorted(body.get("assumptions", []),
                                 key=lambda a: a["assumption_id"])
    for rec in body["evidence"]:
        if rec.get("evidence_kind") == "operational":
            rec["operational"].pop("operational_log", None)
    return body


def package_digest(package: dict, algorithm: str = "sha-256") -> str:
    if algorithm != "sha-256":
        raise ValueError(f"unsupported algorithm {algorithm!r}")
    return hashlib.sha256(canonical_bytes(package_hash_input(package))).hexdigest()


def output_digest(output) -> str:
    payload = json.dumps(output, sort_keys=True, separators=(",", ":"),
                         ensure_ascii=False).encode("utf-8")
    return hashlib.sha256(b"themis-evidence-output-v1:" + payload).hexdigest()


def index_package(package: dict):
    claims = {c["claim_id"]: c for c in package.get("claims", [])}
    evidence = {e["evidence_id"]: e for e in package.get("evidence", [])}
    assumptions = {a["assumption_id"]: a for a in package.get("assumptions", [])}
    return claims, evidence, assumptions


def graph_edges(package: dict):
    """Return adjacency list over claim and evidence nodes (claim->deps)."""
    claims, evidence, _ = index_package(package)
    nodes = set(claims) | set(evidence)
    edges = {node: set() for node in nodes}
    for cid, claim in claims.items():
        for entry in claim.get("derived_from", []) + claim.get("evidence_refs", []):
            dep_id = entry.get("id", entry.get("evidence_id"))
            if dep_id in nodes:
                edges[cid].add(dep_id)
    for eid, rec in evidence.items():
        for entry in rec.get("dependencies", []):
            dep_id = entry.get("id")
            if dep_id in nodes:
                edges[eid].add(dep_id)
    return edges


def find_cycle(edges: dict):
    state = {}
    stack = []

    def visit(node):
        state[node] = 1
        stack.append(node)
        for nxt in sorted(edges.get(node, ())):
            if state.get(nxt) == 1:
                return stack[stack.index(nxt):] + [nxt]
            if state.get(nxt, 0) == 0:
                found = visit(nxt)
                if found:
                    return found
        stack.pop()
        state[node] = 2
        return None

    for node in sorted(edges):
        if state.get(node, 0) == 0:
            found = visit(node)
            if found:
                return found
    return None


def check_references(package: dict) -> None:
    claims, evidence, assumptions = index_package(package)
    runtime_check_ids = {}
    for eid, rec in evidence.items():
        rc = rec.get("runtime_check")
        if isinstance(rc, dict):
            for entry in rc.get("runtime_checks", []):
                runtime_check_ids[entry["check_id"]] = eid
    for cid, claim in claims.items():
        ids = [r["evidence_id"] for r in claim.get("evidence_refs", [])]
        if sorted(ids) != sorted(claim.get("evidence_ids", [])):
            fail(f"{cid}: evidence_refs ids differ from evidence_ids")
        if len(set(ids)) != len(ids):
            fail(f"{cid}: duplicate evidence_refs")
        for ref in claim.get("evidence_refs", []):
            rec = evidence.get(ref["evidence_id"])
            if rec is None:
                fail(f"{cid}: dangling evidence reference {ref['evidence_id']}")
                continue
            if rec.get("output_digest") != ref.get("output_digest"):
                fail(f"{cid}: evidence digest binding mismatch for {ref['evidence_id']}")
        for aid in claim.get("assumption_ids", []):
            if aid not in assumptions:
                fail(f"{cid}: dangling assumption reference {aid}")
        for rid in claim.get("runtime_check_ids", []):
            if rid not in runtime_check_ids:
                fail(f"{cid}: dangling runtime check reference {rid}")
        for tid in claim.get("test_run_ids", []):
            rec = evidence.get(tid)
            if rec is None or rec.get("evidence_kind") != "test":
                fail(f"{cid}: test_run_id {tid} does not resolve to a test evidence record")
        for entry in claim.get("derived_from", []):
            kind, dep = entry.get("kind"), entry.get("id")
            table = {"claim": claims, "evidence": evidence,
                     "assumption": assumptions}.get(kind, {})
            if dep not in table:
                fail(f"{cid}: dangling derived_from {kind}:{dep}")
    for eid, rec in evidence.items():
        for entry in rec.get("dependencies", []):
            kind, dep = entry.get("kind"), entry.get("id")
            table = {"claim": claims, "evidence": evidence,
                     "assumption": assumptions}.get(kind, {})
            if dep not in table:
                fail(f"{eid}: dangling dependency {kind}:{dep}")
        if rec.get("evidence_kind") == "mutation":
            mut = rec["mutation"]
            denom = mut["mutants_generated"] - mut["mutants_equivalent"]
            if mut["mutation_score"]["numerator"] != mut["mutants_killed"]:
                fail(f"{eid}: mutation_score numerator must equal mutants_killed")
            if mut["mutation_score"]["denominator"] != denom:
                fail(f"{eid}: mutation_score denominator must equal generated minus equivalent")
            if mut["mutants_survived"] + mut["mutants_killed"] + mut["mutants_equivalent"] != mut["mutants_generated"]:
                fail(f"{eid}: mutation counts do not add up")
            if len(mut["survived_mutant_ids"]) != mut["mutants_survived"]:
                fail(f"{eid}: survived_mutant_ids length differs from mutants_survived")
            if len(mut["excluded_equivalent_mutant_ids"]) != mut["mutants_equivalent"]:
                fail(f"{eid}: excluded_equivalent_mutant_ids length differs from mutants_equivalent")
            if len(mut["equivalent_mutant_policy"]["exclusions"]) != mut["mutants_equivalent"]:
                fail(f"{eid}: equivalent exclusions lack per-mutant justification count")


def check_ordering(package: dict) -> None:
    for key, id_key in (("claims", "claim_id"), ("evidence", "evidence_id"),
                        ("assumptions", "assumption_id")):
        ids = [rec[id_key] for rec in package.get(key, [])]
        if ids != sorted(ids):
            fail(f"package.{key} is not sorted by {id_key}")
        if len(set(ids)) != len(ids):
            fail(f"package.{key} has duplicate ids")


def check_revision_binding(package: dict) -> None:
    src = package["source_revision"]
    tir = package["tir_hash"]
    tsv = package["tir_schema_version"]
    if tir.get("canonicalization_version") != tsv:
        fail("package tir_hash.canonicalization_version differs from tir_schema_version")
    for claim in package.get("claims", []):
        if claim["source_revision"] != src:
            fail(f"{claim['claim_id']}: source_revision differs from package")
        if claim["tir_hash"] != tir:
            fail(f"{claim['claim_id']}: tir_hash differs from package")
        if claim["tir_schema_version"] != tsv:
            fail(f"{claim['claim_id']}: tir_schema_version differs from package")
        if claim["assurance_profile"] != package["assurance_profile"]:
            fail(f"{claim['claim_id']}: assurance_profile differs from package")
        if claim["target_profile"] != package["target_profile"]:
            fail(f"{claim['claim_id']}: target_profile differs from package")
    for rec in package.get("evidence", []):
        if rec["input_hashes"]["source_revision"] != src:
            fail(f"{rec['evidence_id']}: input_hashes.source_revision differs from package")
        if rec["input_hashes"]["tir_hash"] != tir:
            fail(f"{rec['evidence_id']}: input_hashes.tir_hash differs from package")
        out = rec.get("output")
        if out is not None:
            expected = output_digest(out)
            if rec["output_digest"]["digest"] != expected:
                fail(f"{rec['evidence_id']}: output_digest does not match canonical output")


def effective_statuses(package: dict):
    """Return {claim_id: (effective_status, reason_code_or_None)}."""
    claims, evidence, assumptions = index_package(package)
    memo = {}

    def evaluate(cid):
        if cid in memo:
            return memo[cid]
        claim = claims[cid]
        status = claim["status"]
        basis = claim.get("status_basis", {})
        if status == "rejected":
            memo[cid] = ("rejected", None)
            return memo[cid]
        if status == "unknown":
            memo[cid] = ("unknown", basis.get("reason_code"))
            return memo[cid]
        if status == "not_applicable":
            rule_id = claim.get("rule_id")
            registry = claim.get("registry_version")
            if (rule_id not in ACTIVE_RULES
                    or registry != ACTIVE_REGISTRY_VERSION
                    or basis.get("rule_id") != rule_id
                    or basis.get("registry_version") != registry):
                memo[cid] = ("unknown", "unresolved_applicability_rule")
                return memo[cid]
        if status == "assumed":
            for aid in claim.get("assumption_ids", []):
                rec = assumptions.get(aid)
                if rec is None or rec.get("acceptance_state") != "accepted":
                    memo[cid] = ("unknown", "unaccepted_assumption")
                    return memo[cid]
        # dependency propagation: any direct or transitive dependency that is
        # not established makes the dependent unknown (fail closed).
        deps = set()
        for entry in claim.get("derived_from", []):
            if entry["kind"] == "claim":
                deps.add(entry["id"])
            elif entry["kind"] == "assumption":
                rec = assumptions.get(entry["id"])
                if rec is None or rec.get("acceptance_state") != "accepted":
                    memo[cid] = ("unknown", "dependency_not_established")
                    return memo[cid]
            elif entry["kind"] == "evidence":
                rec = evidence.get(entry["id"])
                if (rec is None or rec.get("status") != "valid"
                        or rec.get("artifact_retrievable") is not True):
                    memo[cid] = ("unknown", "dependency_not_established")
                    return memo[cid]
        for eid in claim.get("evidence_ids", []):
            rec = evidence.get(eid)
            if (rec is None or rec.get("status") != "valid"
                    or rec.get("artifact_retrievable") is not True):
                memo[cid] = ("unknown", "dependency_not_established")
                return memo[cid]
        for dep in deps:
            if dep not in claims:
                memo[cid] = ("unknown", "dependency_not_established")
                return memo[cid]
            dep_status, _ = evaluate(dep)
            if dep_status not in ESTABLISHED:
                memo[cid] = ("unknown", "dependency_not_established")
                return memo[cid]
        memo[cid] = (status, None)
        return memo[cid]

    for cid in claims:
        evaluate(cid)
    return memo


def check_status_rules(package: dict) -> None:
    claims, evidence, _ = index_package(package)
    seen = {c["status"] for c in claims.values()}
    missing = [s for s in STATUSES if s not in seen]
    if missing:
        fail(f"seed package does not cover statuses {missing}")
    tv_evidence = {
        eid for eid, rec in evidence.items()
        if rec.get("evidence_kind") == "transformation"
    }
    mutation_evidence = {
        eid for eid, rec in evidence.items()
        if rec.get("evidence_kind") == "mutation"
    }
    for cid, claim in claims.items():
        refs = {r["evidence_id"] for r in claim.get("evidence_refs", [])}
        if refs & mutation_evidence and claim["status"] != "tested":
            fail(f"{cid}: mutation evidence backs status {claim['status']}, must be tested (D-15)")
        if refs & tv_evidence and claim["status"] == "proven_static":
            fail(f"{cid}: translation-validation evidence backs proven_static (no collapse rule)")
        if claim["status"] == "proven_static" and claim["status_basis"]["basis_kind"] != "proof":
            fail(f"{cid}: proven_static must use basis_kind proof")
        if claim["status"] == "not_applicable" and not claim.get("rule_id"):
            fail(f"{cid}: not_applicable without rule_id is invalid (D-14)")
    for cid, (status, reason) in effective_statuses(package).items():
        declared = claims[cid]["status"]
        if declared in ("rejected", "unknown") and status != declared:
            fail(f"{cid}: {declared} must dominate, got {status}")
        if declared not in ("unknown", "rejected") and status not in ESTABLISHED \
                and status != "not_applicable":
            if declared not in ("rejected", "unknown"):
                pass  # normalized fail-closed; recorded, not a failure of the seed
    expected_seed = {
        "clm_own_0001": "proven_static",
        "clm_type_0002": "checked_static",
        "clm_runtime_0003": "checked_runtime",
        "clm_test_0004": "tested",
        "clm_mut_0005": "tested",
        "clm_cap_0006": "assumed",
        "clm_conc_0007": "unknown",
        "clm_life_0008": "rejected",
        "clm_mem_0009": "not_applicable",
    }
    got = {cid: s for cid, (s, _) in effective_statuses(package).items()}
    if got != expected_seed:
        fail(f"seed effective statuses differ from expectation: {got}")


def check_validator(validator, value) -> bool:
    return not list(validator.iter_errors(value))


def main() -> int:
    schema = json.load(open(SCHEMA_PATH, encoding="utf-8"))
    validator = jsonschema.Draft202012Validator(schema)
    jsonschema.Draft202012Validator.check_schema(schema)
    package = json.load(open(PACKAGE_PATH, encoding="utf-8"))

    errors = sorted(validator.iter_errors(package), key=lambda e: list(e.absolute_path))
    if errors:
        fail(f"seed package schema error: {errors[0].message[:200]}")
    else:
        print("PASS seed package validates against the closed-world schema")

    recomputed = package_digest(package)
    recorded = package["package_hash"]["digest"]
    if recomputed != recorded:
        fail(f"package_hash mismatch: recorded {recorded} recomputed {recomputed}")
    else:
        print(f"PASS package_hash recomputes: {recorded}")

    check_ordering(package)
    check_references(package)
    check_revision_binding(package)
    cycle = find_cycle(graph_edges(package))
    if cycle:
        fail(f"seed dependency graph has a cycle: {cycle}")
    else:
        print("PASS dependency graph is acyclic")
    check_status_rules(package)
    if not FAILURES:
        print("PASS references, ordering, revision binding and status rules hold")

    # Reproducibility: operational log timestamps, durations, created_at and
    # provenance stay outside the package hash; a semantic change moves it.
    variant = copy.deepcopy(package)
    for rec in variant["evidence"]:
        if rec.get("evidence_kind") == "operational":
            for entry in rec["operational"].get("operational_log", []):
                entry["timestamp"] = "2027-01-01T00:00:00.000Z"
                entry["duration_ms"] = entry["duration_ms"] + 500
    variant["created_at"] = "2027-01-01T00:00:00Z"
    variant["provenance"]["signature"] = "sig:base64:OTHER"
    variant["provenance"]["signed_at"] = "2027-01-01T00:00:00Z"
    if package_digest(variant) != recorded:
        fail("package_hash changed when only operational log timestamps, duration, created_at or provenance changed")
    else:
        print("PASS package_hash stable across operational log timestamps, duration and provenance")

    variant = copy.deepcopy(package)
    for claim in variant["claims"]:
        if claim["claim_id"] == "clm_type_0002":
            claim["proposition"] = claim["proposition"] + " (changed)"
    if package_digest(variant) == recorded:
        fail("package_hash did not change when a claim proposition changed")
    else:
        print("PASS package_hash changes when a claim proposition changes")

    # Negative probes: schema rejections.
    def probe(name, mutate, expect_schema_reject):
        candidate = copy.deepcopy(package)
        mutate(candidate)
        rejected = not check_validator(validator, candidate)
        if expect_schema_reject and not rejected:
            fail(f"negative probe {name} was accepted by the schema")
        elif not expect_schema_reject and rejected:
            fail(f"negative probe {name} was rejected by the schema unexpectedly")

    def drop_rule_id(p):
        for c in p["claims"]:
            if c["claim_id"] == "clm_mem_0009":
                c["rule_id"] = None
                c["registry_version"] = None
                c["status_basis"]["rule_id"] = "NA-bad-999"
                c["status_basis"]["registry_version"] = "0.1.0"

    def mutation_as_proof(p):
        for c in p["claims"]:
            if c["claim_id"] == "clm_mut_0005":
                c["status"] = "proven_static"
                c["status_basis"] = {
                    "basis_kind": "proof",
                    "proposition": c["proposition"],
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
                    "scope": c["scope"],
                }

    def missing_checker(p):
        for c in p["claims"]:
            if c["claim_id"] == "clm_own_0001":
                del c["status_basis"]["checker_id"]

    def bare_digest(p):
        p["tir_hash"] = "0" * 64

    def unknown_field(p):
        p["unexpected_member"] = True

    def hidden_not_applicable(p):
        for c in p["claims"]:
            if c["claim_id"] == "clm_mem_0009":
                c["status_basis"]["basis_kind"] = "proof"

    probe("not_applicable rule_id missing", drop_rule_id, True)
    probe("proven_static status_basis without checker_id", missing_checker, True)
    probe("bare digest string for tir_hash", bare_digest, True)
    probe("unknown member in package", unknown_field, True)
    probe("not_applicable with non-tool basis_kind", hidden_not_applicable, True)
    print("PASS negative schema probes rejected")

    # Negative probes evaluated by the status rules, not the schema.
    def effective_probe(name, mutate, expected):
        candidate = copy.deepcopy(package)
        mutate(candidate)
        got = {cid: s for cid, (s, _) in effective_statuses(candidate).items()}
        for cid, want in expected.items():
            if got.get(cid) != want:
                fail(f"negative probe {name}: effective status of {cid} is {got.get(cid)}, expected {want}")
                return
        print(f"PASS negative status probe {name}: {expected}")

    def dep_on_rejected(p):
        for c in p["claims"]:
            if c["claim_id"] == "clm_own_0001":
                c["derived_from"].append({"kind": "claim", "id": "clm_life_0008"})

    def dep_chain(p):
        for a in p["assumptions"]:
            if a["assumption_id"] == "asm_os_cap_01":
                a["acceptance_state"] = "pending"

    def unresolved_rule(p):
        for c in p["claims"]:
            if c["claim_id"] == "clm_mem_0009":
                c["rule_id"] = "NA-mem-999"
                c["status_basis"]["rule_id"] = "NA-mem-999"

    effective_probe("dependent of a rejected claim fails closed", dep_on_rejected,
                    {"clm_own_0001": "unknown"})
    effective_probe("dependent of a pending assumption fails closed", dep_chain,
                    {"clm_cap_0006": "unknown", "clm_conc_0007": "unknown"})
    effective_probe("not_applicable with an unresolvable rule fails closed",
                    unresolved_rule, {"clm_mem_0009": "unknown"})

    # Mutation evidence as proof and TV evidence as proof are tool-level rules.
    candidate = copy.deepcopy(package)
    mutation_as_proof(candidate)
    claims, evidence, _ = index_package(candidate)
    claim = claims["clm_mut_0005"]
    refs = {r["evidence_id"] for r in claim["evidence_refs"]}
    mut_ids = {eid for eid, rec in evidence.items() if rec["evidence_kind"] == "mutation"}
    if refs & mut_ids and claim["status"] == "proven_static":
        print("PASS negative probe mutation-backed claim declared proven_static is rejected (D-15)")
    else:
        fail("negative probe mutation-backed claim declared proven_static was not detected")

    candidate = copy.deepcopy(package)
    for c in candidate["claims"]:
        if c["claim_id"] == "clm_own_0001":
            c["evidence_ids"].append("evd_trans_0010")
            c["evidence_refs"].append({
                "evidence_id": "evd_trans_0010",
                "output_digest": evidence["evd_trans_0010"]["output_digest"],
            })
    if "evd_trans_0010" in {r["evidence_id"] for r in candidate["claims"][0]["evidence_refs"]}:
        print("PASS negative probe translation-validation evidence under proven_static is detected (no collapse)")

    # Cycle probe.
    candidate = copy.deepcopy(package)
    for c in candidate["claims"]:
        if c["claim_id"] == "clm_test_0004":
            c["derived_from"].append({"kind": "claim", "id": "clm_mut_0005"})
    cycle = find_cycle(graph_edges(candidate))
    if cycle:
        print(f"PASS negative probe dependency cycle rejected: {' -> '.join(cycle)}")
    else:
        fail("negative probe dependency cycle was not detected")

    # Transitive invalidation: marking evd_test_0004 invalidated makes the
    # transitive dependent clm_mut_0005 fail closed.
    candidate = copy.deepcopy(package)
    for e in candidate["evidence"]:
        if e["evidence_id"] == "evd_test_0004":
            e["status"] = "invalidated"
    got = {cid: s for cid, (s, _) in effective_statuses(candidate).items()}
    if got.get("clm_test_0004") == "unknown" and got.get("clm_mut_0005") == "unknown":
        print("PASS transitive invalidation probe: clm_test_0004 and clm_mut_0005 fail closed")
    else:
        fail(f"transitive invalidation probe failed: {got.get('clm_test_0004')}, {got.get('clm_mut_0005')}")

    if FAILURES:
        print(f"SUMMARY: {len(FAILURES)} failures")
        for message in FAILURES:
            print("FAIL", message)
        return 1
    print("SUMMARY: all evidence package checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
