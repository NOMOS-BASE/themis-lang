#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/preservation (WP-13).

Exercises the released tir-opt binary against the frozen TIR fixture corpus and
the deterministic DB-0.1 generator (whose programs are inside DB-1.0), validates the three per-profile TCB
manifests and the tir-opt preservation contract against THEMIS-PRES-001, and
runs negative probes against the local record validators.

Runnable from any working directory with python3 standard library only.
"""

from __future__ import annotations

import copy
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
PRES_SPEC = ROOT / "spec" / "preservation" / "themis-preservation-and-tcb.md"
DESIGN = ROOT / "docs" / "design"
TCB_FILES = {
    "development": DESIGN / "tcb-manifest.development.json",
    "staging": DESIGN / "tcb-manifest.staging.json",
    "production": DESIGN / "tcb-manifest.production.json",
}
CONTRACT_PATH = DESIGN / "preservation-report-tir-opt-contract.json"
CORPUS_REPORT = DESIGN / "preservation-report-tir-opt-corpus.json"
FUZZ_REPORT = DESIGN / "preservation-report-tir-opt-fuzz-2000-s1.json"
CORPUS_DIR = ROOT / "spec" / "tir" / "fixtures"

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
DATE_RE = re.compile(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
MANIFEST_ID_RE = re.compile(r"^TCB-MAN-[A-Z0-9][A-Z0-9-]*$")
ENTRY_ID_RE = re.compile(r"^TCB-[A-Z0-9][A-Z0-9-]*$")
ASSUMPTION_ID_RE = re.compile(r"^ASM-[A-Z0-9][A-Z0-9-]*$")
RUN_ID_RE = re.compile(r"^PRES-RUN-[A-Z0-9][A-Z0-9-]*$")
CONTRACT_ID_RE = re.compile(r"^PRES-CONTRACT-[A-Z0-9][A-Z0-9-]*$")

COMPONENT_KINDS = {
    "tir_decoder", "verifier", "proof_checker_kernel", "policy_engine",
    "decision_record_emitter", "compiler_tir_pass", "tir_lowerer",
    "llvm_lowering", "llvm_pass", "llvm_toolchain", "bytecode_lowering",
    "bytecode_decoder_validator", "vm_interpreter", "runtime_evolution",
    "validator", "other",
}
ACCEPTANCE_STATES = {"validated", "explicitly_accepted", "development_only", "planned"}
ASSUMPTION_STATES = {"accepted", "unaccepted", "pending", "expired"}

CONTRACT_EXACT = (
    "preserves observable behaviour on the defined-behaviour TIR subset of "
    "section 5, for every input in that subset"
)


class InvalidRecord(ValueError):
    pass


def fail_record(ctx: str, message: str):
    raise InvalidRecord("%s: %s" % (ctx, message))


def is_int(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def is_nonempty_str(value) -> bool:
    return isinstance(value, str) and len(value) > 0


def check_closed(value, required, optional, ctx: str) -> None:
    if not isinstance(value, dict):
        fail_record(ctx, "expected object")
    allowed = set(required) | set(optional)
    keys = set(value.keys())
    missing = sorted(set(required) - keys)
    unknown = sorted(keys - allowed)
    if missing:
        fail_record(ctx, "missing required field(s) %s" % missing)
    if unknown:
        fail_record(ctx, "unknown field(s) %s" % unknown)


def check_digest(value, ctx: str, jcs_required: bool = False) -> None:
    check_closed(
        value,
        ["canonicalization_version", "hash_algorithm", "digest"],
        [],
        ctx,
    )
    canon = value["canonicalization_version"]
    if jcs_required:
        if canon != "jcs-rfc8785-1":
            fail_record(ctx, "canonicalization_version must be jcs-rfc8785-1")
    elif not is_nonempty_str(canon):
        fail_record(ctx, "canonicalization_version must be non-empty")
    if value["hash_algorithm"] not in ("sha-256", "blake3"):
        fail_record(ctx, "unsupported hash_algorithm")
    if not (isinstance(value["digest"], str) and HEX64_RE.match(value["digest"])):
        fail_record(ctx, "digest must be 64 lowercase hex characters")


def validate_run(record, ctx: str = "preservation_run") -> None:
    required = [
        "schema_version", "canonicalization_version", "record_kind", "run_id",
        "run_kind", "pass_id", "pass_version", "mechanism", "corpus_id",
        "corpus_digest", "input_source", "generator_id", "generator_version",
        "defined_behaviour_subset", "seeds", "duration_ms", "cases",
        "defect_count", "unsupported_count", "oracle", "output_digest",
        "environment", "limitations", "result",
    ]
    check_closed(record, required, [], ctx)
    if record["schema_version"] != "1.0":
        fail_record(ctx, "schema_version must be 1.0")
    if record["canonicalization_version"] != "jcs-rfc8785-1":
        fail_record(ctx, "canonicalization_version must be jcs-rfc8785-1")
    if record["record_kind"] != "preservation_run":
        fail_record(ctx, "record_kind must be preservation_run")
    if not (isinstance(record["run_id"], str) and RUN_ID_RE.match(record["run_id"])):
        fail_record(ctx, "invalid run_id")
    kind = record["run_kind"]
    if kind not in ("frozen_corpus", "differential_fuzz"):
        fail_record(ctx, "invalid run_kind")
    for key in ("pass_id", "pass_version", "corpus_id", "limitations"):
        if not is_nonempty_str(record[key]):
            fail_record(ctx, "%s must be non-empty" % key)
    if record["mechanism"] not in ("differential-execution", "bounded-translation-validation"):
        fail_record(ctx, "invalid mechanism")
    check_digest(record["corpus_digest"], ctx + ".corpus_digest")
    check_digest(record["output_digest"], ctx + ".output_digest")
    if record["input_source"] not in (
        "frozen_corpus", "subset_generator", "subset_generator_with_bounded_mutations"
    ):
        fail_record(ctx, "invalid input_source")
    if record["defined_behaviour_subset"] != "DB-1.0":
        fail_record(ctx, "defined_behaviour_subset must be DB-1.0")
    seeds = record["seeds"]
    if not (isinstance(seeds, list) and len(seeds) >= 1 and all(is_int(s) for s in seeds)):
        fail_record(ctx, "seeds must be a non-empty integer array")
    for key in ("duration_ms", "cases", "defect_count", "unsupported_count"):
        if not is_int(record[key]):
            fail_record(ctx, "%s must be an integer" % key)
    if record["duration_ms"] < 0 or record["cases"] < 1:
        fail_record(ctx, "invalid duration_ms or cases")
    if record["defect_count"] < 0 or record["unsupported_count"] < 0:
        fail_record(ctx, "negative counts")
    if record["result"] not in ("no_disagreement", "disagreement", "incomplete"):
        fail_record(ctx, "invalid result")
    oracle = record["oracle"]
    check_closed(
        oracle,
        ["evaluator_id", "evaluator_version", "vm_path", "native_path", "tir_schema_version"],
        [],
        ctx + ".oracle",
    )
    for key in ("evaluator_id", "evaluator_version", "tir_schema_version"):
        if not is_nonempty_str(oracle[key]):
            fail_record(ctx + ".oracle", "%s must be non-empty" % key)
    if not isinstance(oracle["vm_path"], bool) or not isinstance(oracle["native_path"], bool):
        fail_record(ctx + ".oracle", "vm_path and native_path must be booleans")
    env = record["environment"]
    check_closed(env, ["os", "architecture", "host_toolchain", "llvm_pin"], [], ctx + ".environment")
    for key in env:
        if not is_nonempty_str(env[key]):
            fail_record(ctx + ".environment", "%s must be non-empty" % key)
    if kind == "differential_fuzz":
        if record["input_source"] not in ("subset_generator", "subset_generator_with_bounded_mutations"):
            fail_record(ctx, "differential_fuzz requires generator input_source")
        if not is_nonempty_str(record["generator_id"]) or not is_nonempty_str(record["generator_version"]):
            fail_record(ctx, "differential_fuzz requires generator identity and version")
    else:
        if record["input_source"] != "frozen_corpus":
            fail_record(ctx, "frozen_corpus requires input_source frozen_corpus")
        if record["generator_id"] is not None or record["generator_version"] is not None:
            fail_record(ctx, "frozen_corpus requires null generator fields")


def validate_assumption(record, ctx: str) -> None:
    required = [
        "schema_version", "canonicalization_version", "record_kind",
        "assumption_id", "owner", "scope", "rationale", "review_trigger",
        "expiry", "dependent_claim_ids", "acceptance_state", "provenance",
    ]
    check_closed(record, required, [], ctx)
    if record["schema_version"] != "1.0":
        fail_record(ctx, "schema_version must be 1.0")
    if record["canonicalization_version"] != "jcs-rfc8785-1":
        fail_record(ctx, "canonicalization_version must be jcs-rfc8785-1")
    if record["record_kind"] != "assumption_record":
        fail_record(ctx, "record_kind must be assumption_record")
    if not (isinstance(record["assumption_id"], str) and ASSUMPTION_ID_RE.match(record["assumption_id"])):
        fail_record(ctx, "invalid assumption_id")
    for key in ("owner", "scope", "rationale"):
        if not is_nonempty_str(record[key]):
            fail_record(ctx, "%s must be non-empty" % key)
    trigger = record["review_trigger"]
    if trigger is not None and not is_nonempty_str(trigger):
        fail_record(ctx, "review_trigger must be a non-empty string or null")
    expiry = record["expiry"]
    if expiry is not None and not (isinstance(expiry, str) and DATE_RE.match(expiry)):
        fail_record(ctx, "expiry must be YYYY-MM-DD or null")
    if not is_nonempty_str(trigger) and expiry is None:
        fail_record(ctx, "at least one of review_trigger and expiry must be non-null")
    claims = record["dependent_claim_ids"]
    if not (isinstance(claims, list) and all(is_nonempty_str(c) for c in claims)):
        fail_record(ctx, "dependent_claim_ids must be an array of non-empty strings")
    if record["acceptance_state"] not in ASSUMPTION_STATES:
        fail_record(ctx, "invalid acceptance_state")
    prov = record["provenance"]
    check_closed(prov, ["source"], ["locator", "artifact_digest"], ctx + ".provenance")
    if not is_nonempty_str(prov["source"]):
        fail_record(ctx + ".provenance", "source must be non-empty")
    if "locator" in prov and not is_nonempty_str(prov["locator"]):
        fail_record(ctx + ".provenance", "locator must be non-empty")
    if "artifact_digest" in prov:
        check_digest(prov["artifact_digest"], ctx + ".provenance.artifact_digest")


def validate_acceptance(acceptance, ctx: str) -> None:
    check_closed(
        acceptance,
        ["state"],
        ["justification", "independent_approval", "approver_role", "approval_record_ref"],
        ctx,
    )
    state = acceptance["state"]
    if state not in ACCEPTANCE_STATES:
        fail_record(ctx, "invalid acceptance.state")
    if "justification" in acceptance and not is_nonempty_str(acceptance["justification"]):
        fail_record(ctx, "justification must be non-empty")
    if "independent_approval" in acceptance and not isinstance(acceptance["independent_approval"], bool):
        fail_record(ctx, "independent_approval must be a boolean")
    for key in ("approver_role", "approval_record_ref"):
        if key in acceptance and not is_nonempty_str(acceptance[key]):
            fail_record(ctx, "%s must be non-empty" % key)
    if state == "explicitly_accepted":
        for key in ("justification", "approver_role", "approval_record_ref"):
            if not is_nonempty_str(acceptance.get(key)):
                fail_record(ctx, "explicitly_accepted requires non-empty %s" % key)
        if acceptance.get("independent_approval") is not True:
            fail_record(ctx, "explicitly_accepted requires independent_approval true")


def validate_entry(entry, ctx: str) -> None:
    required = [
        "entry_id", "component", "component_kind", "version", "content_hash",
        "role", "justification", "coverage", "acceptance",
    ]
    check_closed(entry, required, [], ctx)
    if not (isinstance(entry["entry_id"], str) and ENTRY_ID_RE.match(entry["entry_id"])):
        fail_record(ctx, "invalid entry_id")
    if not is_nonempty_str(entry["component"]):
        fail_record(ctx, "component must be non-empty")
    if entry["component_kind"] not in COMPONENT_KINDS:
        fail_record(ctx, "invalid component_kind")
    if not is_nonempty_str(entry["version"]):
        fail_record(ctx, "version must be non-empty")
    if entry["coverage"] not in ("base_member", "validated", "uncovered"):
        fail_record(ctx, "invalid coverage")
    for key in ("role", "justification"):
        if not is_nonempty_str(entry[key]):
            fail_record(ctx, "%s must be non-empty" % key)
    validate_acceptance(entry["acceptance"], ctx + ".acceptance")
    state = entry["acceptance"]["state"]
    if entry["coverage"] == "validated" and state != "validated":
        fail_record(ctx, "coverage validated requires acceptance.state validated")
    if state == "planned":
        if entry["version"] != "pending":
            fail_record(ctx, "planned entry requires version pending")
        if entry["content_hash"] is not None:
            fail_record(ctx, "planned entry requires content_hash null")
        if entry["coverage"] != "uncovered":
            fail_record(ctx, "planned entry requires coverage uncovered")
    else:
        if entry["content_hash"] is None:
            fail_record(ctx, "non-planned entry requires content_hash")
        check_digest(entry["content_hash"], ctx + ".content_hash")


def canonical_bytes(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def recompute_source_files_hash(crate_dir: str, recursive: bool) -> str:
    """Rule C9c: sha-256 over sorted repo-relative paths + NUL + bytes + NUL."""
    src_dir = ROOT / crate_dir / "src"
    files = []
    for path in sorted(src_dir.rglob("*.rs") if recursive else src_dir.glob("*.rs")):
        if path.is_file():
            files.append(path)
    files.sort(key=lambda path: path.relative_to(ROOT).as_posix())
    data = bytearray()
    for path in files:
        rel = path.relative_to(ROOT).as_posix()
        data.extend(rel.encode("utf-8"))
        data.append(0)
        data.extend(path.read_bytes())
        data.append(0)
    return hashlib.sha256(bytes(data)).hexdigest()


def recompute_manifest_hash(manifest) -> str:
    body = copy.deepcopy(manifest)
    body.pop("manifest_hash", None)
    body.pop("signatures", None)
    return hashlib.sha256(canonical_bytes(body)).hexdigest()


def validate_tcb_manifest(manifest, profile: str, ctx: str) -> None:
    required = [
        "schema_version", "canonicalization_version", "record_kind",
        "manifest_id", "manifest_version", "assurance_profile",
        "tir_schema_version", "release_set", "tcb_entries",
        "assumption_records", "profile_delta", "assurance_package_ref",
        "independent_reviewer", "manifest_hash",
    ]
    check_closed(manifest, required, ["signatures"], ctx)
    if manifest["schema_version"] != "1.0":
        fail_record(ctx, "schema_version must be 1.0")
    if manifest["canonicalization_version"] != "jcs-rfc8785-1":
        fail_record(ctx, "canonicalization_version must be jcs-rfc8785-1")
    if manifest["record_kind"] != "tcb_manifest":
        fail_record(ctx, "record_kind must be tcb_manifest")
    if not (isinstance(manifest["manifest_id"], str) and MANIFEST_ID_RE.match(manifest["manifest_id"])):
        fail_record(ctx, "invalid manifest_id")
    for key in ("manifest_version", "tir_schema_version", "release_set"):
        if not is_nonempty_str(manifest[key]):
            fail_record(ctx, "%s must be non-empty" % key)
    if manifest["assurance_profile"] != profile:
        fail_record(ctx, "assurance_profile expected %s" % profile)
    entries = manifest["tcb_entries"]
    if not (isinstance(entries, list) and len(entries) >= 1):
        fail_record(ctx, "tcb_entries must be a non-empty array")
    ids = []
    for index, entry in enumerate(entries):
        validate_entry(entry, "%s.tcb_entries[%d]" % (ctx, index))
        ids.append(entry["entry_id"])
    if len(ids) != len(set(ids)):
        fail_record(ctx, "duplicate entry_id")
    assumptions = manifest["assumption_records"]
    if not (isinstance(assumptions, list) and len(assumptions) >= 1):
        fail_record(ctx, "assumption_records must be a non-empty array")
    for index, record in enumerate(assumptions):
        validate_assumption(record, "%s.assumption_records[%d]" % (ctx, index))
    delta = manifest["profile_delta"]
    check_closed(
        delta,
        [
            "inherits_from", "entries_validated_here",
            "entries_explicitly_accepted_here", "entries_unvalidated_here",
        ],
        [],
        ctx + ".profile_delta",
    )
    if delta["inherits_from"] not in ("development", "staging", None):
        fail_record(ctx + ".profile_delta", "invalid inherits_from")
    for key in (
        "entries_validated_here", "entries_explicitly_accepted_here", "entries_unvalidated_here"
    ):
        values = delta[key]
        if not (isinstance(values, list) and all(isinstance(v, str) and ENTRY_ID_RE.match(v) for v in values)):
            fail_record(ctx + ".profile_delta", "%s must be a list of entry ids" % key)
    ref = manifest["assurance_package_ref"]
    if ref is not None:
        check_digest(ref, ctx + ".assurance_package_ref")
    reviewer = manifest["independent_reviewer"]
    if reviewer is not None:
        check_closed(
            reviewer, ["reviewer_ref", "author_ref", "distinct"], [], ctx + ".independent_reviewer"
        )
        for key in ("reviewer_ref", "author_ref"):
            if not is_nonempty_str(reviewer[key]):
                fail_record(ctx + ".independent_reviewer", "%s must be non-empty" % key)
        if reviewer["distinct"] is not True:
            fail_record(ctx + ".independent_reviewer", "distinct must be true")
    if "signatures" in manifest:
        if not isinstance(manifest["signatures"], list):
            fail_record(ctx, "signatures must be an array")
        for index, sig in enumerate(manifest["signatures"]):
            sctx = "%s.signatures[%d]" % (ctx, index)
            check_closed(sig, ["role", "key_id", "algorithm", "signature"], [], sctx)
            for key in sig:
                if not is_nonempty_str(sig[key]):
                    fail_record(sctx, "%s must be non-empty" % key)
    check_digest(manifest["manifest_hash"], ctx + ".manifest_hash", jcs_required=True)
    recomputed = recompute_manifest_hash(manifest)
    if manifest["manifest_hash"]["digest"] != recomputed:
        fail_record(ctx, "manifest_hash digest does not match recomputed %s" % recomputed)
    if profile == "development":
        if delta["inherits_from"] is not None:
            fail_record(ctx, "development profile_delta.inherits_from must be null")
    elif profile == "staging":
        if delta["inherits_from"] != "development":
            fail_record(ctx, "staging profile_delta.inherits_from must be development")
    else:
        if delta["inherits_from"] != "staging":
            fail_record(ctx, "production profile_delta.inherits_from must be staging")
        if ref is None:
            fail_record(ctx, "production requires assurance_package_ref")
        if reviewer is None:
            fail_record(ctx, "production requires independent_reviewer")
        for record in assumptions:
            if record["acceptance_state"] != "accepted":
                fail_record(
                    ctx,
                    "production requires every assumption accepted (%s)" % record["assumption_id"],
                )
    if profile in ("staging", "production"):
        for entry in entries:
            state = entry["acceptance"]["state"]
            if state not in ("validated", "explicitly_accepted"):
                fail_record(
                    ctx,
                    "%s profile forbids acceptance.state %s on %s"
                    % (profile, state, entry["entry_id"]),
                )


def validate_contract(record, ctx: str = "preservation_contract") -> None:
    required = [
        "schema_version", "canonicalization_version", "record_kind",
        "contract_id", "pass_id", "pass_version", "contract",
        "defined_behaviour_subset", "mechanisms", "tir_schema_version",
        "evidence", "validator", "limits", "promotion_eligible",
    ]
    check_closed(record, required, [], ctx)
    if record["schema_version"] != "1.0":
        fail_record(ctx, "schema_version must be 1.0")
    if record["canonicalization_version"] != "jcs-rfc8785-1":
        fail_record(ctx, "canonicalization_version must be jcs-rfc8785-1")
    if record["record_kind"] != "preservation_contract":
        fail_record(ctx, "record_kind must be preservation_contract")
    if not (isinstance(record["contract_id"], str) and CONTRACT_ID_RE.match(record["contract_id"])):
        fail_record(ctx, "invalid contract_id")
    if not is_nonempty_str(record["pass_id"]) or not is_nonempty_str(record["pass_version"]):
        fail_record(ctx, "pass_id and pass_version must be non-empty")
    if record["contract"] != CONTRACT_EXACT:
        fail_record(ctx, "contract text differs from the normative claim")
    if record["defined_behaviour_subset"] != "DB-1.0":
        fail_record(ctx, "defined_behaviour_subset must be DB-1.0")
    if not is_nonempty_str(record["tir_schema_version"]):
        fail_record(ctx, "tir_schema_version must be non-empty")
    mechanisms = record["mechanisms"]
    allowed = {"differential-execution", "bounded-translation-validation"}
    if not (
        isinstance(mechanisms, list) and len(mechanisms) >= 1
        and len(mechanisms) == len(set(mechanisms))
        and all(m in allowed for m in mechanisms)
    ):
        fail_record(ctx, "invalid mechanisms")
    if "differential-execution" not in mechanisms:
        fail_record(ctx, "mechanisms must contain differential-execution")
    evidence = record["evidence"]
    check_closed(
        evidence,
        ["run_id", "run_record_hash", "corpus_id", "seeds", "duration_ms", "defect_count", "result"],
        [],
        ctx + ".evidence",
    )
    if not (isinstance(evidence["run_id"], str) and RUN_ID_RE.match(evidence["run_id"])):
        fail_record(ctx + ".evidence", "invalid run_id")
    check_digest(evidence["run_record_hash"], ctx + ".evidence.run_record_hash", jcs_required=True)
    if not is_nonempty_str(evidence["corpus_id"]):
        fail_record(ctx + ".evidence", "corpus_id must be non-empty")
    seeds = evidence["seeds"]
    if not (isinstance(seeds, list) and len(seeds) >= 1 and all(is_int(s) for s in seeds)):
        fail_record(ctx + ".evidence", "seeds must be a non-empty integer array")
    if not is_int(evidence["duration_ms"]) or evidence["duration_ms"] < 0:
        fail_record(ctx + ".evidence", "duration_ms must be an integer >= 0")
    if evidence["defect_count"] != 0:
        fail_record(ctx + ".evidence", "defect_count must be 0")
    if evidence["result"] != "no_disagreement":
        fail_record(ctx + ".evidence", "result must be no_disagreement")
    validator = record["validator"]
    if "bounded-translation-validation" in mechanisms:
        if validator is None:
            fail_record(ctx, "validator required when bounded-translation-validation is declared")
        check_closed(validator, ["validator_id", "validator_version", "bound"], [], ctx + ".validator")
        for key in validator:
            if not is_nonempty_str(validator[key]):
                fail_record(ctx + ".validator", "%s must be non-empty" % key)
    elif validator is not None:
        check_closed(validator, ["validator_id", "validator_version", "bound"], [], ctx + ".validator")
        for key in validator:
            if not is_nonempty_str(validator[key]):
                fail_record(ctx + ".validator", "%s must be non-empty" % key)
    if not is_nonempty_str(record["limits"]):
        fail_record(ctx, "limits must be non-empty")
    if record["promotion_eligible"] is not True:
        fail_record(ctx, "promotion_eligible must be true")


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    if home.exists():
        return str(home)
    return "cargo"


def build_binary(root: Path) -> Path:
    manifest = root / "compiler" / "Cargo.toml"
    cmd = [find_cargo(), "build", "--release", "--manifest-path", str(manifest), "-p", "themis-tir-opt"]
    proc = subprocess.run(cmd, cwd=str(root), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build failed (rc=%d)" % proc.returncode)
    release = root / "compiler" / "target" / "release"
    binary = release / "tir-opt"
    if not binary.exists():
        raise SystemExit("FAIL: missing release binary %s" % binary)
    return binary


def run(cmd, cwd: Path | None = None) -> tuple[int, bytes, bytes]:
    proc = subprocess.run(cmd, cwd=str(cwd) if cwd else None, capture_output=True)
    return proc.returncode, proc.stdout, proc.stderr


def text(data: bytes) -> str:
    return data.decode("utf-8", errors="replace")


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def normalize_run(record):
    copy_record = copy.deepcopy(record)
    copy_record.pop("duration_ms", None)
    return copy_record


def entry_map(manifest):
    return {entry["entry_id"]: entry for entry in manifest["tcb_entries"]}


def main() -> int:
    binary = build_binary(ROOT)
    if not PRES_SPEC.exists() or not CORPUS_DIR.is_dir():
        print("FAIL: missing preservation spec or corpus directory")
        return 1

    tmpdir = Path(tempfile.mkdtemp(prefix="preservation-suite-"))
    results: list[tuple[str, bool, str]] = []
    state: dict = {}

    def case(name, fn) -> None:
        try:
            detail = fn() or ""
            results.append((name, True, detail))
        except Exception as exc:  # noqa: BLE001
            results.append((name, False, "%s: %s" % (type(exc).__name__, exc)))

    def assert_true(condition, message):
        if not condition:
            raise AssertionError(message)

    try:
        manifests = {profile: load_json(path) for profile, path in TCB_FILES.items()}
        contract = load_json(CONTRACT_PATH)
        tracked_corpus = load_json(CORPUS_REPORT)
        tracked_fuzz = load_json(FUZZ_REPORT)

        def run_corpus(tag: str, extra=()):
            out = tmpdir / ("corpus-%s.json" % tag)
            cmd = [str(binary), "--diff-corpus", str(CORPUS_DIR), "--out", str(out), *extra]
            rc, out_bytes, err = run(cmd, cwd=ROOT)
            record = load_json(out) if out.exists() else None
            return rc, text(out_bytes), text(err), record

        def run_fuzz(tag: str, cases: int, seed: int, extra=()):
            out = tmpdir / ("fuzz-%s.json" % tag)
            cmd = [
                str(binary), "--fuzz", "--cases", str(cases), "--seed", str(seed),
                "--out", str(out), *extra,
            ]
            rc, out_bytes, err = run(cmd, cwd=ROOT)
            record = load_json(out) if out.exists() else None
            return rc, text(out_bytes), text(err), record

        # Corpus runs (two executions for determinism).
        c1 = run_corpus("one")
        c2 = run_corpus("two")
        state["corpus1"] = c1
        state["corpus2"] = c2

        def t01():
            rc, out, err, record = state["corpus1"]
            assert_true(rc == 0, "corpus exit %d; stderr=%s" % (rc, err[:200]))
            assert_true(record is not None, "no corpus report written")
            validate_run(record, "corpus")
            assert_true(record["cases"] == 49, "cases %r != 49" % record["cases"])
            assert_true(record["defect_count"] == 0, "defect_count %r != 0" % record["defect_count"])
            assert_true(record["unsupported_count"] == 43, "unsupported_count %r != 43" % record["unsupported_count"])
            assert_true(record["result"] == "no_disagreement", "result %r" % record["result"])
            assert_true(record["run_kind"] == "frozen_corpus", "run_kind %r" % record["run_kind"])
            return "cases=49 defect_count=0 unsupported_count=43"

        def t02():
            r1 = state["corpus1"][3]
            r2 = state["corpus2"][3]
            assert_true(state["corpus2"][0] == 0, "second corpus run failed")
            assert_true(is_int(r1["duration_ms"]) and r1["duration_ms"] >= 0, "duration_ms missing")
            assert_true(normalize_run(r1) == normalize_run(r2), "reports differ after dropping duration_ms")
            return "deterministic report (duration_ms run1=%d run2=%d)" % (
                r1["duration_ms"], r2["duration_ms"]
            )

        def t03():
            record = state["corpus1"][3]
            validate_run(record, "corpus")
            assert_true(record["pass_id"] == "tir-opt", "pass_id %r" % record["pass_id"])
            assert_true(record["pass_version"] == "0.1.0", "pass_version %r" % record["pass_version"])
            assert_true(record["mechanism"] == "differential-execution", "mechanism")
            assert_true(record["defined_behaviour_subset"] == "DB-1.0", "subset")
            assert_true(record["seeds"] == [1], "seeds %r" % record["seeds"])
            assert_true(record["input_source"] == "frozen_corpus", "input_source")
            assert_true(record["generator_id"] is None and record["generator_version"] is None, "generator fields")
            assert_true(record["oracle"]["tir_schema_version"] == "0.0.9", "oracle tir schema")
            assert_true("clang" in record["environment"]["llvm_pin"], "llvm_pin missing clang")
            assert_true(record["limitations"], "limitations empty")
            return "closed run record shape valid"

        def t04():
            generated = normalize_run(state["corpus1"][3])
            assert_true(generated == normalize_run(tracked_corpus), "generated report differs from recorded artifact")
            return "matches docs/design corpus report except duration_ms"

        # Fuzz runs (2000 cases, seed 1, twice for determinism).
        f1 = run_fuzz("one", 2000, 1)
        f2 = run_fuzz("two", 2000, 1)
        state["fuzz1"] = f1

        def t05():
            rc, out, err, record = state["fuzz1"]
            assert_true(rc == 0, "fuzz exit %d; stderr=%s" % (rc, err[:200]))
            assert_true(record is not None, "no fuzz report written")
            validate_run(record, "fuzz")
            assert_true(record["cases"] == 2000, "cases %r != 2000" % record["cases"])
            assert_true(record["defect_count"] == 0, "defect_count %r != 0" % record["defect_count"])
            assert_true(record["seeds"] == [1], "seeds %r" % record["seeds"])
            assert_true(record["run_kind"] == "differential_fuzz", "run_kind")
            assert_true(record["input_source"] == "subset_generator", "input_source")
            assert_true(record["generator_id"] and record["generator_version"], "generator missing")
            assert_true(record["run_id"] == "PRES-RUN-TIR-OPT-FUZZ-2000-S1", "run_id %r" % record["run_id"])
            assert_true(record["result"] == "no_disagreement", "result")
            return "cases=2000 seed=1 defect_count=0 duration_ms=%d" % record["duration_ms"]

        def t06():
            r1 = state["fuzz1"][3]
            r2 = state["fuzz2"][3]
            assert_true(state["fuzz2"][0] == 0, "second fuzz run failed")
            assert_true(normalize_run(r1) == normalize_run(r2), "fuzz reports differ after dropping duration_ms")
            assert_true(r1["output_digest"] == r2["output_digest"], "output_digest differs")
            assert_true(r1["corpus_digest"] == r2["corpus_digest"], "corpus_digest differs")
            return "deterministic fuzz report (duration_ms run1=%d run2=%d)" % (
                r1["duration_ms"], r2["duration_ms"]
            )

        def t07():
            generated = normalize_run(state["fuzz1"][3])
            assert_true(generated == normalize_run(tracked_fuzz), "fuzz report differs from recorded artifact")
            return "matches docs/design fuzz report except duration_ms"

        def t08():
            rc, out, err, record = run_corpus("inject", ("--inject-mismatch",))
            assert_true(rc == 1, "inject corpus exit %d != 1" % rc)
            assert_true(record is not None, "no inject corpus report")
            validate_run(record, "corpus-inject")
            assert_true(record["defect_count"] > 0, "inject corpus defect_count %r" % record["defect_count"])
            assert_true(record["result"] == "disagreement", "inject corpus result %r" % record["result"])
            assert_true("outcome mismatch" in err, "stderr does not report mismatch detail")
            return "inject corpus defect_count=%d result=disagreement" % record["defect_count"]

        def t09():
            rc, out, err, record = run_fuzz("inject", 200, 1, ("--inject-mismatch",))
            assert_true(rc == 1, "inject fuzz exit %d != 1" % rc)
            assert_true(record is not None, "no inject fuzz report")
            validate_run(record, "fuzz-inject")
            assert_true(record["defect_count"] > 0, "inject fuzz defect_count %r" % record["defect_count"])
            assert_true(record["result"] == "disagreement", "inject fuzz result %r" % record["result"])
            assert_true("outcome mismatch" in err, "stderr does not report mismatch detail")
            return "inject fuzz (200 cases, seed 1) defect_count=%d result=disagreement" % record["defect_count"]

        # TCB manifests.
        state["manifests"] = manifests

        def t10():
            validate_tcb_manifest(manifests["development"], "development", "tcb.development")
            return "development manifest valid, hash recomputed"

        def t11():
            validate_tcb_manifest(manifests["staging"], "staging", "tcb.staging")
            return "staging manifest valid, hash recomputed"

        def t12():
            validate_tcb_manifest(manifests["production"], "production", "tcb.production")
            return "production manifest valid, hash recomputed"

        def t13():
            required_ids = [
                "TCB-TIR-DECODER", "TCB-VERIFIER", "TCB-POLICY", "TCB-DECISION-EMITTER",
                "TCB-PROOF-KERNEL", "TCB-BYTECODE-DECODER", "TCB-VM-INTERP",
                "TCB-RT-LOADER", "TCB-RT-GENID", "TCB-RT-REACH",
                "TCB-RT-MIGRATION", "TCB-RT-SUPERVISOR",
            ]
            for profile, manifest in manifests.items():
                entries = entry_map(manifest)
                for entry_id in required_ids:
                    assert_true(entry_id in entries, "%s missing %s" % (profile, entry_id))
                for entry_id in ("TCB-TIR-DECODER", "TCB-VERIFIER", "TCB-BYTECODE-DECODER", "TCB-VM-INTERP"):
                    entry = entries[entry_id]
                    assert_true(entry["coverage"] == "base_member", "%s %s not base_member" % (profile, entry_id))
                    assert_true(entry["acceptance"]["state"] == "validated", "%s %s not validated" % (profile, entry_id))
                verifier = entries["TCB-VERIFIER"]["component"]
                assert_true("themis-verify.obligations.v3" in verifier, "%s verifier ruleset missing" % profile)
                assert_true("0.2.0" in verifier, "%s verifier version missing" % profile)
                assert_true(entries["TCB-POLICY"]["component_kind"] == "policy_engine", "policy kind")
                assert_true(
                    entries["TCB-DECISION-EMITTER"]["component_kind"] == "decision_record_emitter",
                    "decision emitter kind",
                )
                assert_true(
                    entries["TCB-PROOF-KERNEL"]["component_kind"] == "proof_checker_kernel",
                    "proof kernel kind",
                )
                runtime_ids = ["TCB-RT-LOADER", "TCB-RT-GENID", "TCB-RT-REACH", "TCB-RT-MIGRATION", "TCB-RT-SUPERVISOR"]
                for entry_id in runtime_ids:
                    assert_true(
                        entries[entry_id]["component_kind"] == "runtime_evolution",
                        "%s %s not runtime_evolution" % (profile, entry_id),
                    )
                for entry_id in required_ids:
                    assert_true(entries[entry_id]["role"], "%s %s empty role" % (profile, entry_id))
                    assert_true(entries[entry_id]["justification"], "%s %s empty justification" % (profile, entry_id))
            return "base members, verifier ruleset and runtime-evolution entries present in 3 profiles"

        def t14():
            for profile, manifest in manifests.items():
                entries = entry_map(manifest)
                assert_true("TCB-TIR-OPT" in entries, "%s missing TCB-TIR-OPT" % profile)
                entry = entries["TCB-TIR-OPT"]
                assert_true(entry["component_kind"] == "compiler_tir_pass", "%s tir-opt kind" % profile)
                assert_true(entry["coverage"] == "validated", "%s tir-opt coverage %r" % (profile, entry["coverage"]))
                assert_true(entry["acceptance"]["state"] == "validated", "%s tir-opt acceptance" % profile)
                assert_true(entry["version"] == "0.1.0", "%s tir-opt version %r" % (profile, entry["version"]))
                just = entry["justification"]
                assert_true("PRES-CONTRACT-TIR-OPT-01" in just, "%s tir-opt justification lacks contract id" % profile)
                assert_true(
                    "docs/design/preservation-report-tir-opt-contract.json" in just,
                    "%s tir-opt justification lacks report path" % profile,
                )
                assert_true("PRES-RUN-TIR-OPT-FROZEN-001" in just, "%s tir-opt justification lacks corpus run" % profile)
                entry["content_hash"]  # validated above
            return "tir-opt validated (evidence ref) and not a trusted base member in 3 profiles"

        def t15():
            llvm_source_digest = recompute_source_files_hash("compiler/crates/llvm", True)
            for profile, manifest in manifests.items():
                entries = entry_map(manifest)
                for entry_id, kind in (
                    ("TCB-LLVM-LOWER", "llvm_lowering"),
                    ("TCB-LLVM-PASSES", "llvm_pass"),
                    ("TCB-LLVM-TOOLCHAIN", "llvm_toolchain"),
                ):
                    assert_true(entry_id in entries, "%s missing %s" % (profile, entry_id))
                    entry = entries[entry_id]
                    assert_true(entry["component_kind"] == kind, "%s %s kind" % (profile, entry_id))
                    assert_true(entry["justification"], "%s %s empty justification" % (profile, entry_id))
                    state = entry["acceptance"]["state"]
                    if profile == "development":
                        assert_true(
                            state in ("planned", "development_only", "validated", "explicitly_accepted"),
                            "development %s state %r" % (entry_id, state),
                        )
                    else:
                        assert_true(
                            state in ("validated", "explicitly_accepted"),
                            "%s %s state %r" % (profile, entry_id, state),
                        )
                    if entry_id in ("TCB-LLVM-LOWER", "TCB-LLVM-PASSES"):
                        version = entry["version"]
                        assert_true(
                            is_nonempty_str(version) and version not in ("unimplemented", "pending"),
                            "%s %s must record a real version, got %r" % (profile, entry_id, version),
                        )
                        assert_true(version == "0.0.1", "%s %s version %r != 0.0.1" % (profile, entry_id, version))
                        assert_true(
                            entry["coverage"] == "uncovered",
                            "%s %s coverage %r" % (profile, entry_id, entry["coverage"]),
                        )
                        content_hash = entry["content_hash"]
                        assert_true(
                            isinstance(content_hash, dict),
                            "%s %s content_hash must be an object" % (profile, entry_id),
                        )
                        assert_true(
                            content_hash["canonicalization_version"] == "source-files-sorted",
                            "%s %s canonicalization %r" % (profile, entry_id, content_hash["canonicalization_version"]),
                        )
                        assert_true(
                            content_hash["hash_algorithm"] == "sha-256",
                            "%s %s hash_algorithm %r" % (profile, entry_id, content_hash["hash_algorithm"]),
                        )
                        assert_true(
                            content_hash["digest"] == llvm_source_digest,
                            "%s %s content_hash %s != recomputed themis-llvm source digest %s"
                            % (profile, entry_id, content_hash["digest"], llvm_source_digest),
                        )
                        expected_state = "development_only" if profile == "development" else "explicitly_accepted"
                        assert_true(
                            state == expected_state,
                            "%s %s state %r != %r" % (profile, entry_id, state, expected_state),
                        )
                toolchain = entries["TCB-LLVM-TOOLCHAIN"]
                assert_true(toolchain["version"] == "21.0.0", "%s llvm version %r" % (profile, toolchain["version"]))
                assert_true("Apple clang 21.0.0" in toolchain["component"], "%s llvm compiler pin" % profile)
                assert_true("clang-2100.5.3.3" in toolchain["component"], "%s llvm build pin" % profile)
            return (
                "themis-llvm 0.0.1 source digest %s bound to TCB-LLVM-LOWER/PASSES in 3 profiles; "
                "pinned LLVM 21.0.0 in TCB with profile rules" % llvm_source_digest[:12]
            )

        def t16():
            for profile, manifest in manifests.items():
                records = {r["assumption_id"]: r for r in manifest["assumption_records"]}
                expected = {
                    "ASM-HOST-TOOLCHAIN": ("toolchain",),
                    "ASM-LLVM-PIN": ("Apple clang 21.0.0", "clang-2100.5.3.3"),
                    "ASM-SEED-COMPILER": ("rustc 1.101.0",),
                    "ASM-OS": ("macOS",),
                    "ASM-HARDWARE": ("ARM64", "Apple Silicon"),
                    "ASM-CRYPTO": ("SHA-256",),
                }
                assert_true(len(records) >= 6, "%s assumption record count %d" % (profile, len(records)))
                for assumption_id, needles in expected.items():
                    assert_true(assumption_id in records, "%s missing %s" % (profile, assumption_id))
                    record = records[assumption_id]
                    scope = record["scope"]
                    assert_true(
                        any(needle in scope for needle in needles),
                        "%s %s scope lacks expected pin text" % (profile, assumption_id),
                    )
                    assert_true(record["owner"] and record["rationale"], "%s %s weak fields" % (profile, assumption_id))
                    assert_true(
                        is_nonempty_str(record["review_trigger"]) or record["expiry"] is not None,
                        "%s %s missing review trigger or expiry" % (profile, assumption_id),
                    )
                    assert_true(isinstance(record["dependent_claim_ids"], list), "%s %s claim ids" % (profile, assumption_id))
                    assert_true(record["provenance"]["source"], "%s %s provenance source" % (profile, assumption_id))
                    if profile == "production":
                        assert_true(record["acceptance_state"] == "accepted", "%s %s not accepted" % (profile, assumption_id))
                    else:
                        assert_true(
                            record["acceptance_state"] in ASSUMPTION_STATES,
                            "%s %s bad state" % (profile, assumption_id),
                        )
            return "6 assumption classes present with pins; production all accepted"

        def t17():
            for profile, manifest in manifests.items():
                entries = entry_map(manifest)
                delta = manifest["profile_delta"]
                non_base = {e["entry_id"] for e in manifest["tcb_entries"] if e["coverage"] != "base_member"}
                listed = (
                    list(delta["entries_validated_here"])
                    + list(delta["entries_explicitly_accepted_here"])
                    + list(delta["entries_unvalidated_here"])
                )
                assert_true(len(listed) == len(set(listed)), "%s profile_delta lists overlap" % profile)
                assert_true(set(listed) == non_base, "%s profile_delta lists do not partition non-base entries" % profile)
                for entry_id in listed:
                    assert_true(entry_id in entries, "%s profile_delta names unknown %s" % (profile, entry_id))
                if profile == "development":
                    assert_true(delta["inherits_from"] is None, "development inherits_from not null")
                elif profile == "staging":
                    assert_true(delta["inherits_from"] == "development", "staging inherits_from")
                    for entry in manifest["tcb_entries"]:
                        state = entry["acceptance"]["state"]
                        if entry["coverage"] != "base_member":
                            assert_true(state in ("validated", "explicitly_accepted"), "staging %s state %r" % (entry["entry_id"], state))
                        assert_true(state != "planned", "staging planned entry %s" % entry["entry_id"])
                else:
                    assert_true(delta["inherits_from"] == "staging", "production inherits_from")
                    ref = manifest["assurance_package_ref"]
                    assert_true(isinstance(ref, dict), "production assurance_package_ref missing")
                    check_digest(ref, "tcb.production.assurance_package_ref")
                    reviewer = manifest["independent_reviewer"]
                    assert_true(isinstance(reviewer, dict), "production independent_reviewer missing")
                    assert_true(reviewer["distinct"] is True, "production reviewer not distinct")
                    assert_true(reviewer["reviewer_ref"] != reviewer["author_ref"], "production reviewer equals author")
                    for entry in manifest["tcb_entries"]:
                        state = entry["acceptance"]["state"]
                        if entry["coverage"] != "base_member":
                            assert_true(state in ("validated", "explicitly_accepted"), "production %s state %r" % (entry["entry_id"], state))
                        assert_true(state != "planned", "production planned entry %s" % entry["entry_id"])
                    for record in manifest["assumption_records"]:
                        assert_true(record["acceptance_state"] == "accepted", "production assumption %s" % record["assumption_id"])
            return "profile_delta partitions non-base entries; staging/production strict; production refs present"

        def t18():
            probes = []
            manifest = copy.deepcopy(manifests["production"])
            target = manifest["tcb_entries"][0]
            target["version"] = "pending"
            target["content_hash"] = None
            target["coverage"] = "uncovered"
            target["acceptance"] = {"state": "planned"}
            probes.append(("production planned entry", manifest, "production"))
            manifest = copy.deepcopy(manifests["staging"])
            for entry in manifest["tcb_entries"]:
                if entry["acceptance"]["state"] == "explicitly_accepted":
                    entry["acceptance"] = {"state": "explicitly_accepted", "justification": "no approval"}
                    break
            probes.append(("staging explicit acceptance without independent approval", manifest, "staging"))
            manifest = copy.deepcopy(manifests["development"])
            manifest["assumption_records"][0]["review_trigger"] = None
            manifest["assumption_records"][0]["expiry"] = None
            probes.append(("assumption without review trigger or expiry", manifest, "development"))
            manifest = copy.deepcopy(manifests["development"])
            for entry in manifest["tcb_entries"]:
                if entry["entry_id"] == "TCB-TIR-OPT":
                    entry["acceptance"] = {"state": "development_only"}
            probes.append(("validated coverage with non-validated acceptance", manifest, "development"))
            manifest = copy.deepcopy(manifests["development"])
            manifest["unexpected_field"] = True
            probes.append(("unknown top-level field", manifest, "development"))
            manifest = copy.deepcopy(manifests["development"])
            manifest["manifest_hash"]["digest"] = "0" * 64
            probes.append(("manifest_hash mismatch", manifest, "development"))
            for label, candidate, profile in probes:
                rejected = False
                try:
                    validate_tcb_manifest(candidate, profile, "probe")
                except InvalidRecord:
                    rejected = True
                assert_true(rejected, "negative probe was accepted: %s" % label)
            return "6 negative TCB probes rejected"

        # Preservation contract record and bindings.
        def t19():
            validate_contract(contract, "contract")
            assert_true(contract["pass_id"] == "tir-opt", "pass_id %r" % contract["pass_id"])
            assert_true(contract["pass_version"] == "0.1.0", "pass_version %r" % contract["pass_version"])
            assert_true(contract["mechanisms"] == ["differential-execution"], "mechanisms %r" % contract["mechanisms"])
            assert_true(contract["validator"] is None, "validator must be null without bounded validation")
            assert_true(contract["evidence"]["result"] == "no_disagreement", "evidence result")
            return "contract fields valid: pass/version/contract/mechanisms/evidence"

        def t20():
            validate_contract(contract, "contract")
            validate_run(tracked_corpus, "corpus")
            validate_run(tracked_fuzz, "fuzz")
            assert_true(tracked_corpus["cases"] == 49 and tracked_corpus["defect_count"] == 0, "corpus artifact")
            assert_true(tracked_fuzz["cases"] == 2000 and tracked_fuzz["defect_count"] == 0, "fuzz artifact")
            assert_true(tracked_fuzz["seeds"] == [1], "fuzz artifact seeds %r" % tracked_fuzz["seeds"])
            corpus_digest = hashlib.sha256(CORPUS_REPORT.read_bytes()).hexdigest()
            fuzz_digest = hashlib.sha256(FUZZ_REPORT.read_bytes()).hexdigest()
            evidence = contract["evidence"]
            assert_true(evidence["run_id"] == tracked_corpus["run_id"], "run_id does not match tracked corpus report")
            assert_true(evidence["corpus_id"] == tracked_corpus["corpus_id"], "corpus_id does not match tracked report")
            assert_true(evidence["seeds"] == tracked_corpus["seeds"], "seeds do not match tracked report")
            assert_true(evidence["duration_ms"] == tracked_corpus["duration_ms"], "duration_ms does not match tracked report")
            assert_true(
                evidence["run_record_hash"]["digest"] == corpus_digest,
                "run_record_hash does not equal sha256 of the recorded corpus report",
            )
            limits = contract["limits"]
            assert_true("preservation-report-tir-opt-fuzz-2000-s1.json" in limits, "limits lacks fuzz report path")
            assert_true("empirical" in limits and "proof" in limits, "limits lacks empirical/not-proof statement")
            for profile, manifest in manifests.items():
                entry = entry_map(manifest)["TCB-TIR-OPT"]
                justify = entry["justification"]
                assert_true("PRES-RUN-TIR-OPT-FROZEN-001" in justify, "%s justification lacks corpus run" % profile)
                assert_true("PRES-RUN-TIR-OPT-FUZZ-2000-S1" in justify, "%s justification lacks fuzz run" % profile)
                assert_true(corpus_digest in justify, "%s justification lacks corpus report digest" % profile)
                assert_true(fuzz_digest in justify, "%s justification lacks fuzz report digest" % profile)
                assert_true("tir-opt" in entry["component"], "%s component lacks pass id" % profile)
            return "contract bound to corpus report sha256 %s and fuzz report sha256 %s" % (
                corpus_digest[:12], fuzz_digest[:12]
            )

        def t21():
            probes = []
            candidate = copy.deepcopy(contract)
            candidate["evidence"]["defect_count"] = 1
            probes.append(("contract with defect_count 1", candidate))
            candidate = copy.deepcopy(contract)
            candidate["mechanisms"] = ["bounded-translation-validation"]
            candidate["validator"] = {"validator_id": "alive-tv", "validator_version": "1.0.0", "bound": "64 MiB"}
            probes.append(("contract without differential-execution", candidate))
            candidate = copy.deepcopy(contract)
            candidate["mechanisms"] = ["differential-execution", "bounded-translation-validation"]
            candidate["validator"] = None
            probes.append(("bounded validation without validator", candidate))
            candidate = copy.deepcopy(contract)
            candidate["promotion_eligible"] = False
            probes.append(("contract with promotion_eligible false", candidate))
            candidate = copy.deepcopy(contract)
            candidate["unexpected_field"] = True
            probes.append(("contract with unknown field", candidate))
            candidate = copy.deepcopy(contract)
            del candidate["evidence"]["run_id"]
            probes.append(("contract evidence missing run_id", candidate))
            for label, candidate in probes:
                rejected = False
                try:
                    validate_contract(candidate, "probe")
                except InvalidRecord:
                    rejected = True
                assert_true(rejected, "negative contract probe was accepted: %s" % label)
            return "6 negative contract probes rejected"

        def preservation_differential_defects(original, optimized):
            """Differential preservation oracle for mandatory runtime checks.

            A candidate optimized document must keep every mandatory runtime
            check record of the original document unchanged. The reference
            evaluator never interprets check records, so this comparison is the
            part of the differential contract that observes check removal.
            """
            defects = []
            opt_module = optimized.get("module", {})
            opt_checks = {}
            for entry in opt_module.get("runtime_checks", []):
                if isinstance(entry, dict) and isinstance(entry.get("check_id"), str):
                    opt_checks[entry["check_id"]] = entry
            for entry in original.get("module", {}).get("runtime_checks", []):
                if not isinstance(entry, dict) or entry.get("mandatory") is not True:
                    continue
                check_id = entry.get("check_id")
                kept = opt_checks.get(check_id)
                if kept is None:
                    defects.append((
                        "PRES-DEFECT-MANDATORY-CHECK-REMOVED",
                        check_id,
                        "mandatory runtime check %s removed from optimized output" % check_id,
                    ))
                elif kept != entry:
                    defects.append((
                        "PRES-DEFECT-MANDATORY-CHECK-ALTERED",
                        check_id,
                        "mandatory runtime check %s differs from original" % check_id,
                    ))
            return defects

        def t22():
            case_dir = Path(__file__).resolve().parent / "cases" / "negative-preserve-check-removal"
            control_path = case_dir / "TIR-90-check-control.json"
            removed_path = case_dir / "TIR-91-check-removed.json"
            dangling_path = case_dir / "TIR-92-check-dangling.json"
            for path in (control_path, removed_path, dangling_path):
                assert_true(path.exists(), "missing fixture %s" % path)
            control_doc = load_json(control_path)
            removed_doc = load_json(removed_path)
            dangling_doc = load_json(dangling_path)
            control_checks = control_doc["module"]["runtime_checks"]
            assert_true(
                len(control_checks) == 1
                and control_checks[0]["check_id"] == "rc.f0.b0.0"
                and control_checks[0]["check_kind"] == "overflow"
                and control_checks[0]["mandatory"] is True
                and control_checks[0]["failure_behavior"] == "trap",
                "control fixture lacks the mandatory overflow runtime check",
            )
            assert_true(control_doc["module"]["functions"][0]["runtime_check_ids"] == ["rc.f0.b0.0"], "control function lacks runtime_check_ids")
            assert_true(removed_doc["module"]["runtime_checks"] == [], "removed-check mutant still carries the check record")
            assert_true(removed_doc["module"]["functions"][0]["runtime_check_ids"] == [], "removed-check mutant still references the check")
            assert_true(
                dangling_doc["module"]["runtime_checks"] == []
                and dangling_doc["module"]["functions"][0]["runtime_check_ids"] == ["rc.f0.b0.0"],
                "dangling mutant must drop the record and keep the reference",
            )

            # Control: the released differential harness passes the original.
            control_corpus = tmpdir / "check-removal-control-corpus"
            control_corpus.mkdir()
            shutil.copy(control_path, control_corpus / control_path.name)
            out = tmpdir / "check-removal-control.json"
            rc, out_b, err_b = run(
                [str(binary), "--diff-corpus", str(control_corpus), "--out", str(out)], cwd=ROOT
            )
            assert_true(rc == 0, "control corpus exit %d; stderr=%s" % (rc, text(err_b)[:200]))
            assert_true(out.exists(), "control corpus report missing")
            record = load_json(out)
            validate_run(record, "check-removal-control")
            assert_true(record["cases"] == 1, "control cases %r" % record["cases"])
            assert_true(record["defect_count"] == 0, "control defect_count %r" % record["defect_count"])
            assert_true(record["result"] == "no_disagreement", "control result %r" % record["result"])

            # Real optimized output of the control keeps the mandatory check.
            optimized_path = tmpdir / "check-removal-optimized.json"
            rc, out_b, err_b = run([str(binary), str(control_path), "--out", str(optimized_path)], cwd=ROOT)
            assert_true(rc == 0, "control optimize exit %d; stderr=%s" % (rc, text(err_b)[:200]))
            optimized_doc = load_json(optimized_path)
            assert_true(
                [c["check_id"] for c in optimized_doc["module"]["runtime_checks"]] == ["rc.f0.b0.0"],
                "real optimized output dropped the mandatory check",
            )
            assert_true(
                preservation_differential_defects(control_doc, optimized_doc) == [],
                "control pair reported a preservation defect",
            )
            assert_true(
                preservation_differential_defects(control_doc, control_doc) == [],
                "control baseline pair reported a preservation defect",
            )

            # Mutant A: schema-valid document whose mandatory check record and
            # reference were removed; the decoder/validator accepts it, so only
            # the preservation differential can flag it.
            rc, out_b, err_b = run([str(binary), str(removed_path)], cwd=ROOT)
            assert_true(rc == 0, "schema-valid removed-check mutant rejected: %s" % text(err_b)[:300])
            defects = preservation_differential_defects(control_doc, removed_doc)
            assert_true(len(defects) == 1, "removed-check mutant defects %r" % (defects,))
            defect_id, check_id, detail = defects[0]
            assert_true(defect_id == "PRES-DEFECT-MANDATORY-CHECK-REMOVED", "defect id %r" % defect_id)
            assert_true(check_id == "rc.f0.b0.0", "defect check id %r" % check_id)

            # Mutant B: record removed while the function reference survives;
            # the released differential harness itself must fail and record it.
            dangling_corpus = tmpdir / "check-removal-dangling-corpus"
            dangling_corpus.mkdir()
            shutil.copy(dangling_path, dangling_corpus / dangling_path.name)
            out = tmpdir / "check-removal-dangling.json"
            rc, out_b, err_b = run(
                [str(binary), "--diff-corpus", str(dangling_corpus), "--out", str(out)], cwd=ROOT
            )
            assert_true(rc == 1, "dangling corpus exit %d != 1" % rc)
            assert_true(out.exists(), "dangling corpus report missing")
            record = load_json(out)
            validate_run(record, "check-removal-dangling")
            assert_true(record["cases"] == 1, "dangling cases %r" % record["cases"])
            assert_true(record["defect_count"] == 1, "dangling defect_count %r" % record["defect_count"])
            assert_true(record["result"] == "disagreement", "dangling result %r" % record["result"])
            err = text(err_b)
            assert_true("TIR-92-check-dangling" in err, "dangling stderr lacks case name: %s" % err[:300])
            assert_true("rc.f0.b0.0" in err, "dangling stderr lacks removed check id: %s" % err[:300])
            assert_true("unresolved runtime check" in err, "dangling stderr lacks validator diagnostic: %s" % err[:300])
            return (
                "control defect_count=0; schema-valid removed-check detected %s %s; "
                "released differential dangling removal exit 1 defect_count=1" % (defect_id, check_id)
            )

        cases = [
            ("pres_corpus_cases49_zero_defects", t01),
            ("pres_corpus_deterministic_report", t02),
            ("pres_corpus_record_shape", t03),
            ("pres_corpus_matches_recorded_artifact", t04),
            ("pres_fuzz_2000_seed1_zero_defects", t05),
            ("pres_fuzz_deterministic_report", t06),
            ("pres_fuzz_matches_recorded_artifact", t07),
            ("pres_inject_mismatch_corpus_detected", t08),
            ("pres_inject_mismatch_fuzz_detected", t09),
            ("tcb_development_manifest_valid", t10),
            ("tcb_staging_manifest_valid", t11),
            ("tcb_production_manifest_valid", t12),
            ("tcb_base_members_present", t13),
            ("tcb_tir_opt_validated_evidence", t14),
            ("tcb_llvm_members_per_profile", t15),
            ("tcb_assumption_records_complete", t16),
            ("tcb_profile_rules", t17),
            ("tcb_negative_probes_rejected", t18),
            ("contract_schema_fields", t19),
            ("contract_evidence_binding", t20),
            ("contract_negative_probes_rejected", t21),
            ("pres_negative_preserve_check_removal", t22),
        ]
        # fuzz2 is defined after t07 closure; bind it before running cases.
        state["fuzz2"] = f2

        for name, fn in cases:
            case(name, fn)

        passed = sum(1 for _, ok, _ in results if ok)
        for name, ok, detail in results:
            print("%s %-44s %s" % ("PASS" if ok else "FAIL", name, detail))
        print("SUMMARY: %d/%d preservation cases pass" % (passed, len(results)))
        if passed != len(results):
            print("FAILED %d preservation cases" % (len(results) - passed))
            return 1
        print("ALL %d PRESERVATION CASES PASS" % len(results))
        return 0
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
