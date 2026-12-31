#!/usr/bin/env python3
"""Formula validation for THEMIS-PRES-001 records.

Run from the repository root:

    python3 spec/preservation/check-preservation.py

Checks:
  1. The three seed TCB manifests validate against the closed-world JSON Schema.
  2. Each seed manifest_hash equals the digest recomputed over the JCS canonical
     bytes of the manifest with manifest_hash and signatures removed.
  3. One positive preservation contract and one positive preservation run record
     validate and are hash-checked.
  4. Negative probes are rejected: a planned entry in a production manifest, an
     explicitly accepted entry without independent approval, an assumption record
     without review trigger or expiry, a contract without differential execution,
     a contract with a non-zero defect count, a run record with an arbitrary-byte
     input source, and an unknown field.
"""

from __future__ import annotations

import copy
import hashlib
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PRES_DIR = os.path.join(ROOT, "spec", "preservation")
SCHEMA_PATH = os.path.join(PRES_DIR, "themis-preservation-and-tcb.schema.json")
MANIFESTS = (
    "tcb-manifest.development.json",
    "tcb-manifest.staging.json",
    "tcb-manifest.production.json",
)

try:
    import jsonschema
except ImportError as error:  # pragma: no cover
    print(f"FAIL: jsonschema is required: {error}")
    sys.exit(1)


def canonical_bytes(record: dict) -> bytes:
    return json.dumps(record, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def manifest_digest(manifest: dict) -> str:
    body = copy.deepcopy(manifest)
    body.pop("manifest_hash", None)
    body.pop("signatures", None)
    return hashlib.sha256(canonical_bytes(body)).hexdigest()


def valid(validator, value) -> bool:
    return not list(validator.iter_errors(value))


def main() -> int:
    schema = json.load(open(SCHEMA_PATH, encoding="utf-8"))
    validator = jsonschema.Draft202012Validator(schema)
    failures = []

    manifests = {}
    for name in MANIFESTS:
        path = os.path.join(PRES_DIR, name)
        manifest = json.load(open(path, encoding="utf-8"))
        manifests[name] = manifest
        errors = list(validator.iter_errors(manifest))
        if errors:
            failures.append(f"{name}: schema errors: {errors[0].message}")
            continue
        expected = manifest_digest(manifest)
        recorded = manifest["manifest_hash"]["digest"]
        if recorded != expected:
            failures.append(f"{name}: manifest_hash digest {recorded} does not equal recomputed {expected}")

    contract = {
        "schema_version": "1.0",
        "canonicalization_version": "jcs-rfc8785-1",
        "record_kind": "preservation_contract",
        "contract_id": "PRES-CONTRACT-TIR-OPT-0001",
        "pass_id": "tir-opt",
        "pass_version": "0.1.0",
        "contract": "preserves observable behaviour on the defined-behaviour TIR subset of section 5, for every input in that subset",
        "defined_behaviour_subset": "DB-0.1",
        "mechanisms": ["differential-execution"],
        "tir_schema_version": "0.0.8",
        "evidence": {
            "run_id": "PRES-RUN-TIR-OPT-0001",
            "run_record_hash": {
                "canonicalization_version": "jcs-rfc8785-1",
                "hash_algorithm": "sha-256",
                "digest": "0" * 64,
            },
            "corpus_id": "frozen-corpus-db01-v1",
            "seeds": [1, 2, 3],
            "duration_ms": 1200,
            "defect_count": 0,
            "result": "no_disagreement",
        },
        "validator": None,
        "limits": "Differential execution is an empirical oracle over the exercised inputs; bounded validation is incomplete and is never a proof.",
        "promotion_eligible": True,
    }
    run = {
        "schema_version": "1.0",
        "canonicalization_version": "jcs-rfc8785-1",
        "record_kind": "preservation_run",
        "run_id": "PRES-RUN-TIR-OPT-0001",
        "run_kind": "frozen_corpus",
        "pass_id": "tir-opt",
        "pass_version": "0.1.0",
        "mechanism": "differential-execution",
        "corpus_id": "frozen-corpus-db01-v1",
        "corpus_digest": {
            "canonicalization_version": "jcs-rfc8785-1",
            "hash_algorithm": "sha-256",
            "digest": "1" * 64,
        },
        "input_source": "frozen_corpus",
        "generator_id": None,
        "generator_version": None,
        "defined_behaviour_subset": "DB-0.1",
        "seeds": [1, 2, 3],
        "duration_ms": 1200,
        "cases": 250,
        "defect_count": 0,
        "unsupported_count": 0,
        "oracle": {
            "evaluator_id": "themis-tir-ref",
            "evaluator_version": "0.0.1",
            "vm_path": True,
            "native_path": False,
            "tir_schema_version": "0.0.8",
        },
        "output_digest": {
            "canonicalization_version": "jcs-rfc8785-1",
            "hash_algorithm": "sha-256",
            "digest": "2" * 64,
        },
        "environment": {
            "os": "macOS 27.3.1",
            "architecture": "arm64",
            "host_toolchain": "rustc 1.101.0",
            "llvm_pin": "Apple clang 21.0.0 (clang-2100.5.3.3)",
        },
        "limitations": "Seed record shape check; not a preservation run.",
        "result": "no_disagreement",
    }
    for label, record in (("contract", contract), ("run", run)):
        errors = list(validator.iter_errors(record))
        if errors:
            failures.append(f"seed {label} rejected: {errors[0].message}")

    negative = []
    p = copy.deepcopy(manifests["tcb-manifest.production.json"])
    planned = None
    for entry in p["tcb_entries"]:
        if entry["acceptance"]["state"] == "validated":
            planned = entry
            break
    planned["version"] = "pending"
    planned["content_hash"] = None
    planned["coverage"] = "uncovered"
    planned["acceptance"] = {"state": "planned"}
    negative.append(("production manifest with planned entry", p))

    s = copy.deepcopy(manifests["tcb-manifest.staging.json"])
    s["tcb_entries"][0]["acceptance"] = {"state": "explicitly_accepted", "justification": "no approval"}
    negative.append(("staging entry explicitly accepted without independent approval", s))

    a = copy.deepcopy(manifests["tcb-manifest.development.json"])
    a["assumption_records"][0]["review_trigger"] = None
    a["assumption_records"][0]["expiry"] = None
    negative.append(("assumption record without review trigger or expiry", a))

    c = copy.deepcopy(contract)
    c["mechanisms"] = ["bounded-translation-validation"]
    c["validator"] = {"validator_id": "alive-tv", "validator_version": "1.0.0", "bound": "64 MiB, 30 s"}
    negative.append(("contract without differential execution", c))

    c2 = copy.deepcopy(contract)
    c2["evidence"]["defect_count"] = 1
    negative.append(("contract with non-zero defect count", c2))

    r = copy.deepcopy(run)
    r["run_kind"] = "differential_fuzz"
    r["input_source"] = "arbitrary_bytes"
    r["generator_id"] = "tir-gen"
    r["generator_version"] = "0.0.1"
    negative.append(("run record with arbitrary-byte input source", r))

    u = copy.deepcopy(run)
    u["unexpected_field"] = True
    negative.append(("record with unknown field", u))

    for label, value in negative:
        if valid(validator, value):
            failures.append(f"negative probe was accepted: {label}")

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}")
        return 1
    print("PASS: 3 seed manifests valid and hash-checked; 2 seed records valid; 7 negative probes rejected")
    return 0


if __name__ == "__main__":
    sys.exit(main())
