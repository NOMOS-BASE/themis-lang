#!/usr/bin/env python3
"""Check tool for the THEMIS-AGENT-001 agent interface artifact.

Run from the repository root:

    python3 spec/agent/check-agent-api.py
    python3 spec/agent/check-agent-api.py --self-test

Default mode: validate the JSON Schema, validate every fixture record, confirm
that every ```json block in spec/agent/themis-agent-api.md validates and equals
a fixture record, and run the negative probes (one per MUST of the artifact).
The --self-test mode runs the same probes and asserts that every probe rejects
or accepts as expected.
"""

from __future__ import annotations

import argparse
import copy
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SCHEMA_PATH = os.path.join(HERE, "themis-agent-api.schema.json")
MD_PATH = os.path.join(HERE, "themis-agent-api.md")
FIXTURE_DIR = os.path.join(HERE, "fixtures")

FIXTURES = (
    "request.parse_validate.json",
    "response.parse_validate.json",
    "request.apply_typed_patch.json",
    "response.apply_typed_patch.json",
    "request.semantic_diff.json",
    "response.semantic_diff.json",
    "request.tir_validate_canonicalize.json",
    "response.tir_validate_canonicalize.error.json",
    "request.apply_typed_patch.unauthorized.json",
    "response.apply_typed_patch.unauthorized.json",
)


def load_json(path):
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


def get_validator():
    from jsonschema import Draft202012Validator

    schema = load_json(SCHEMA_PATH)
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema), schema


def is_valid(validator, record):
    return validator.is_valid(record)


def md_json_blocks():
    with open(MD_PATH, "r", encoding="utf-8") as fh:
        text = fh.read()
    return [json.loads(block) for block in re.findall(r"```json\n(.*?)\n```", text, re.DOTALL)]


def negative_probes(validator, fixtures):
    req = fixtures["request.parse_validate.json"]
    resp = fixtures["response.parse_validate.json"]
    diff = fixtures["response.semantic_diff.json"]
    patch_req = fixtures["request.apply_typed_patch.json"]
    tir_req = fixtures["request.tir_validate_canonicalize.json"]
    err = fixtures["response.tir_validate_canonicalize.error.json"]

    def mut(base, fn):
        record = copy.deepcopy(base)
        fn(record)
        return record

    probes = [
        ("AG-VR-03 unknown request member rejected", mut(req, lambda r: r.__setitem__("extra", 1)), False),
        ("AG-VR-01 wrong schema_version rejected", mut(req, lambda r: r.__setitem__("schema_version", "1.1")), False),
        ("AG-VR-01 missing request_id rejected", mut(req, lambda r: r.pop("request_id")), False),
        ("AG-VR-01 bad canonicalization_version rejected", mut(req, lambda r: r.__setitem__("canonicalization_version", "jcs-2")), False),
        ("AG-VR-02 unknown op rejected", mut(req, lambda r: r.__setitem__("op", "delete_file")), False),
        ("AG-VR-03 unknown parameter member rejected", mut(req, lambda r: r["parameters"].__setitem__("mode", "fast")), False),
        ("AG-VR-03 parameters of another op rejected", mut(req, lambda r: r.__setitem__("op", "query_symbols")), False),
        ("AG-VR-04 success response with error rejected", mut(resp, lambda r: r.__setitem__("error", {"code": "AGENT-ERR-SCHEMA", "message": "x", "details": None})), False),
        ("AG-VR-04 error response with result rejected", mut(err, lambda r: r.__setitem__("result", {})), False),
        ("AG-VR-04 ok false without error rejected", mut(err, lambda r: r.pop("error")), False),
        ("AG-VR-05 unknown error code rejected", mut(err, lambda r: r["error"].__setitem__("code", "AGENT-ERR-BOGUS")), False),
        ("AG-VR-05 error with extra member rejected", mut(err, lambda r: r["error"].__setitem__("retry", True)), False),
        ("AG-VR-05 error without details key rejected", mut(err, lambda r: r["error"].pop("details")), False),
        ("AG-VR-11 textual change kind in semantic section rejected", mut(diff, lambda r: r["result"]["semantic"].__setitem__("change_kinds", ["wording_only_change"])), False),
        ("AG-VR-11 semantic change kind in textual section rejected", mut(diff, lambda r: r["result"]["textual"].__setitem__("change_kinds", ["observable_semantic_change"])), False),
        ("AG-VR-11 unknown semantic change class rejected", mut(diff, lambda r: r["result"]["semantic"].__setitem__("change_kinds", ["behaviour_change"])), False),
        ("AG-VR-09 patch target with two keys rejected", mut(patch_req, lambda r: r["parameters"]["patches"][0]["target"].__setitem__("path", "main.themis")), False),
        ("AG-VR-09 patch with unknown op rejected", mut(patch_req, lambda r: r["parameters"]["patches"][0].__setitem__("op", "rename")), False),
        ("AG-VR-09 empty patch list rejected", mut(patch_req, lambda r: r["parameters"].__setitem__("patches", [])), False),
        ("AG-VR-08 absolute path patch target rejected", mut(patch_req, lambda r: r["parameters"]["patches"][0].__setitem__("target", {"path": "/etc/passwd"})), False),
        ("AG-VR-13 TIR text string rejected", mut(tir_req, lambda r: r["parameters"].__setitem__("tir", "{\"tir_schema_version\":\"0.0.8\"}")), False),
        ("AG-VR-13 TIR provenance without version rejected", mut(tir_req, lambda r: r["parameters"]["provenance"].pop("producer_version")), False),
        ("AG-VR-10 applied patch old_hash must be hex", mut(fixtures["response.apply_typed_patch.json"], lambda r: r["result"]["applied_patches"][0].__setitem__("old_hash", "abc")), False),
        ("AG-VR-15 digest record algorithm closed", mut(fixtures["response.apply_typed_patch.json"], lambda r: r["result"]["applied_patches"][0].__setitem__("old_hash", "A" * 64)), False),
        ("AG-VR-12 bridge supported false shape accepted", mut(fixtures["response.parse_validate.json"], lambda r: (r.__setitem__("op", "translator_report"), r.__setitem__("result", {"supported": False, "reason": "translator not implemented", "report": None}))), True),
        ("AG-VR-12 bridge result missing reason rejected", mut(fixtures["response.parse_validate.json"], lambda r: (r.__setitem__("op", "translator_report"), r.__setitem__("result", {"supported": False, "report": None}))), False),
        ("AG-VR-17 unsupported op error shape accepted", mut(fixtures["response.tir_validate_canonicalize.error.json"], lambda r: (r.__setitem__("op", "query_symbols"), r["error"].__setitem__("code", "AGENT-ERR-UNSUPPORTED"), r["error"].__setitem__("details", {"op": "query_symbols"}))), True),
    ]
    return probes


def run(verbose=False):
    validator, schema = get_validator()
    failures = []
    checks = 0

    fixtures = {name: load_json(os.path.join(FIXTURE_DIR, name)) for name in FIXTURES}
    for name, record in sorted(fixtures.items()):
        checks += 1
        if not is_valid(validator, record):
            errors = sorted(validator.iter_errors(record), key=lambda e: e.path)
            failures.append(f"fixture {name} does not validate: {errors[0].message}")

    blocks = md_json_blocks()
    checks += 1
    if len(blocks) < len(FIXTURES):
        failures.append(f"md json blocks {len(blocks)} < fixtures {len(FIXTURES)}")
    fixture_values = {json.dumps(v, sort_keys=True) for v in fixtures.values()}
    seen_blocks = set()
    for index, block in enumerate(blocks):
        checks += 1
        key = json.dumps(block, sort_keys=True)
        if not is_valid(validator, block):
            errors = sorted(validator.iter_errors(block), key=lambda e: e.path)
            failures.append(f"md block {index} does not validate: {errors[0].message}")
        elif key not in fixture_values:
            failures.append(f"md block {index} has no equal fixture record")
        else:
            seen_blocks.add(key)
    checks += 1
    missing = fixture_values - seen_blocks
    if missing:
        failures.append(f"{len(missing)} fixture record(s) do not appear in the md examples")

    for label, record, expected in negative_probes(validator, fixtures):
        checks += 1
        actual = is_valid(validator, record)
        if actual != expected:
            failures.append(f"probe failed: {label} (expected valid={expected}, got {actual})")
        if verbose:
            print(f"{'PASS' if actual == expected else 'FAIL'} probe: {label}")

    for failure in failures:
        print(f"FAIL {failure}")
    print(f"SUMMARY: {checks - len(failures)}/{checks} checks passed, {len(failures)} failed")
    return 1 if failures else 0


def main():
    parser = argparse.ArgumentParser(description="Check THEMIS-AGENT-001 schema, fixtures and probes.")
    parser.add_argument("--self-test", action="store_true", help="Run the probes and print each result.")
    args = parser.parse_args()
    return run(verbose=args.self_test)


if __name__ == "__main__":
    sys.exit(main())
