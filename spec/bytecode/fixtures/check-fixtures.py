#!/usr/bin/env python3
"""Fixture checker for THEMIS-BYTECODE-001 part 1 (container and section framing).

Run from the repository root:

    python3 spec/bytecode/fixtures/check-fixtures.py

The checker applies the container rules of THEMIS-BYTECODE-001 section 3 in the
documented order, compares every fixture with expected.json, validates the
accepted fixtures against themis-bytecode.schema.json and checks the debug
strip pair (VM-DBG-01). It is a fixture harness for the framing projection of
part 1, not the VM decoder; the decoder belongs to the VM implementation.

Exit codes: 0 when every fixture matches its expected verdict and code, 1 when
a fixture, the schema or the debug strip pair disagrees, 2 when the fixture set
or the schema cannot be read.
"""

from __future__ import annotations

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCHEMA_PATH = os.path.join(os.path.dirname(HERE), "themis-bytecode.schema.json")
EXPECTED_PATH = os.path.join(HERE, "expected.json")

MAGIC = "THEMISVM"
FORMAT_VERSION = "0.0.2"
SCHEMA_VERSION = "0.0.2"
REQUIRED_TAG = 1
OPTIONAL_TAGS = (2, 3)
DEBUG_TAG = 3
REQUIRED_BIT = 1
HEX_RE = re.compile(r"^([0-9a-f]{2})*$")
SEMVER_RE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+$")
DIGEST_RE = re.compile(r"^[0-9a-f]{64}$")
HASH_ALGORITHMS = ("sha-256", "blake3")


def is_uint(value, maximum):
    return isinstance(value, int) and not isinstance(value, bool) and 0 <= value <= maximum


def non_empty_string(value):
    return isinstance(value, str) and value.strip() != ""


def check_container(doc):
    """Return the error code of the first failing rule in section 3 order, or None."""
    if not isinstance(doc, dict):
        return "BC-SCHEMA-FIELD"

    # R1 BC-MAGIC
    if doc.get("magic") != MAGIC:
        return "BC-MAGIC"
    # R2 BC-FORMAT-VERSION
    if doc.get("format_version") != FORMAT_VERSION:
        return "BC-FORMAT-VERSION"
    # R3 BC-SCHEMA-VERSION
    if doc.get("schema_version") != SCHEMA_VERSION:
        return "BC-SCHEMA-VERSION"

    # R4 BC-SCHEMA-FIELD: top-level and section entry shape
    if set(doc.keys()) != {"magic", "format_version", "schema_version", "header", "sections"}:
        return "BC-SCHEMA-FIELD"
    sections = doc["sections"]
    if not isinstance(sections, list):
        return "BC-SCHEMA-FIELD"
    for section in sections:
        if not isinstance(section, dict):
            return "BC-SCHEMA-FIELD"
        if set(section.keys()) != {"tag", "flags", "length", "payload_hex"}:
            return "BC-SCHEMA-FIELD"
        if not is_uint(section["tag"], 65535) or not is_uint(section["flags"], 4294967295):
            return "BC-SCHEMA-FIELD"
        if not is_uint(section["length"], 4294967295):
            return "BC-SCHEMA-FIELD"
        if not isinstance(section["payload_hex"], str) or not HEX_RE.match(section["payload_hex"]):
            return "BC-SCHEMA-FIELD"

    # R5 BC-HEADER-FIELD
    header = doc["header"]
    if not isinstance(header, dict):
        return "BC-HEADER-FIELD"
    if not set(header.keys()) <= {"module_id", "generation_id", "tir_hash", "provenance"}:
        return "BC-HEADER-FIELD"
    if not non_empty_string(header.get("module_id")):
        return "BC-HEADER-FIELD"
    provenance = header.get("provenance")
    if not isinstance(provenance, dict):
        return "BC-HEADER-FIELD"
    if not set(provenance.keys()) <= {"compiler_version", "toolchain_pin"}:
        return "BC-HEADER-FIELD"
    if not non_empty_string(provenance.get("compiler_version")):
        return "BC-HEADER-FIELD"
    if "toolchain_pin" in provenance and not non_empty_string(provenance["toolchain_pin"]):
        return "BC-HEADER-FIELD"

    # R6 BC-TIR-HASH-TUPLE
    tir_hash = header.get("tir_hash")
    if not isinstance(tir_hash, dict):
        return "BC-TIR-HASH-TUPLE"
    if set(tir_hash.keys()) != {"canonicalization_version", "hash_algorithm", "digest"}:
        return "BC-TIR-HASH-TUPLE"
    if not isinstance(tir_hash["canonicalization_version"], str) or not SEMVER_RE.match(
        tir_hash["canonicalization_version"]
    ):
        return "BC-TIR-HASH-TUPLE"
    if tir_hash["hash_algorithm"] not in HASH_ALGORITHMS:
        return "BC-TIR-HASH-TUPLE"
    if not isinstance(tir_hash["digest"], str) or not DIGEST_RE.match(tir_hash["digest"]):
        return "BC-TIR-HASH-TUPLE"

    # R7 BC-GEN-IDENTITY
    if not non_empty_string(header.get("generation_id")):
        return "BC-GEN-IDENTITY"

    # R8 BC-SECTION-TAG-RESERVED
    for section in sections:
        if section["tag"] == 0:
            return "BC-SECTION-TAG-RESERVED"

    # R9 BC-SECTION-FLAGS
    for section in sections:
        flags = section["flags"]
        if flags & ~REQUIRED_BIT:
            return "BC-SECTION-FLAGS"
        if section["tag"] == REQUIRED_TAG and flags != REQUIRED_BIT:
            return "BC-SECTION-FLAGS"
        if section["tag"] in OPTIONAL_TAGS and flags != 0:
            return "BC-SECTION-FLAGS"

    # R10 BC-SECTION-LENGTH
    for section in sections:
        if section["length"] != len(bytes.fromhex(section["payload_hex"])):
            return "BC-SECTION-LENGTH"

    # R11 BC-SECTION-UNKNOWN-REQUIRED
    for section in sections:
        if section["tag"] not in (REQUIRED_TAG,) + OPTIONAL_TAGS and section["flags"] & REQUIRED_BIT:
            return "BC-SECTION-UNKNOWN-REQUIRED"

    # R12 BC-SECTION-ORDER
    tags = [section["tag"] for section in sections]
    if any(later < earlier for earlier, later in zip(tags, tags[1:])):
        return "BC-SECTION-ORDER"

    # R13 BC-SECTION-MISSING-REQUIRED
    if REQUIRED_TAG not in tags:
        return "BC-SECTION-MISSING-REQUIRED"

    # R14 BC-SECTION-DUPLICATE-REQUIRED
    if tags.count(REQUIRED_TAG) > 1:
        return "BC-SECTION-DUPLICATE-REQUIRED"

    # R15 BC-SECTION-CARDINALITY
    for tag in OPTIONAL_TAGS:
        if tags.count(tag) > 1:
            return "BC-SECTION-CARDINALITY"

    # R16 BC-GEN-THIRD-LOAD is a loader rule, not a container rule.
    return None


def strip_debug(doc):
    return {
        key: value
        for key, value in doc.items()
        if key != "sections"
    } | {
        "sections": [section for section in doc["sections"] if section["tag"] != DEBUG_TAG]
    }


def load_json(path):
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


def main():
    try:
        schema = load_json(SCHEMA_PATH)
        expected = load_json(EXPECTED_PATH)
    except (OSError, ValueError) as error:
        print(f"FAIL cannot read schema or expected.json: {error}")
        return 2

    try:
        import jsonschema
    except ImportError:
        print("FAIL jsonschema is required to validate the accepted fixtures against the schema")
        return 2

    failures = []
    fixtures = expected["fixtures"]
    for name in sorted(fixtures):
        want = fixtures[name]
        path = os.path.join(HERE, name)
        try:
            doc = load_json(path)
        except (OSError, ValueError) as error:
            failures.append(f"{name}: cannot read fixture: {error}")
            continue
        code = check_container(doc)
        want_code = want.get("error_code")
        if want["verdict"] == "accept":
            if code is not None:
                failures.append(f"{name}: expected accept, rules reject with {code}")
                continue
            try:
                jsonschema.validate(instance=doc, schema=schema)
            except jsonschema.ValidationError as error:
                failures.append(f"{name}: accepted fixture does not validate against the schema: {error.message}")
                continue
            print(f"PASS {name}: accept")
        else:
            if code != want_code:
                failures.append(f"{name}: expected reject {want_code}, rules returned {code}")
                continue
            print(f"PASS {name}: reject {code}")

    pair = expected["debug_strip_pair"]
    with_debug = load_json(os.path.join(HERE, pair["with_debug"]))
    stripped = load_json(os.path.join(HERE, pair["stripped"]))
    recomputed = strip_debug(with_debug)
    if recomputed != stripped:
        failures.append("debug strip pair: strip-debug(with_debug) does not equal stripped fixture")
    else:
        print(f"PASS debug strip pair: strip-debug({pair['with_debug']}) equals {pair['stripped']}")

    for failure in failures:
        print(f"FAIL {failure}")
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
