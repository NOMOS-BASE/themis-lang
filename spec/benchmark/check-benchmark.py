#!/usr/bin/env python3
"""Check tool for the THEMIS-BENCH-001 agent benchmark artifact.

Run from the repository root:

    python3 spec/benchmark/check-benchmark.py
    python3 spec/benchmark/check-benchmark.py --self-test

Default mode: validate the JSON Schema, validate every fixture record, confirm
that every ```json block in spec/benchmark/themis-benchmark.md validates and
equals a fixture record and that every fixture appears in the Markdown, run the
semantic checks (task hashes, corpus and seed hashes, metric aggregates, report
content hash, summary derivation, measured separation) and run the negative
probes (one per MUST rule of BR-VR-01 to BR-VR-20). The --self-test mode prints
every probe result.

Canonical serialization is RFC 8785 (JCS): UTF-16 code-unit key order, ECMAScript
`Number::toString` number serialization (an integral number carries no fraction,
negative zero serializes as `0`, exponent form only outside the RFC 8785 range),
and the RFC 8785 string escaping. The Monte Carlo / JCS serializer of this tool is
checked against the published RFC 8785 test vectors and against the pinned digest of
the report template fixture. The fixed threshold table of BR-VR-16 is parsed live
from docs/decisions/DR-LDS-O15.md so that a decision-record edit cannot leave the
checker stale.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SCHEMA_PATH = os.path.join(HERE, "themis-benchmark.schema.json")
MD_PATH = os.path.join(HERE, "themis-benchmark.md")
FIXTURE_DIR = os.path.join(HERE, "fixtures")
DR_PATH = os.path.join(REPO_ROOT, "docs", "decisions", "DR-LDS-O15.md")

FIXTURES = (
    "task-contest-0001.json",
    "task-repo-0001.json",
    "task-terminal-0001.json",
    "task-unit-0001.json",
    "corpus.v0.0.1.json",
    "seed_manifest.v0.0.1.json",
    "report.template.fixed.json",
    "report.template.model.json",
)

STRATA = ("unit_level", "repository_level", "contamination_free_contest", "terminal_agentic")
ARM_IDS = ("syntax_reference_arm", "cold_start_arm")
MODEL_ARM = "model_runner_arm"
V2_ARM_IDS = ("syntax_reference_arm", "cold_start_arm", "model_runner_arm")
CANDIDATE_ARM = "cold_start_arm"
MODEL_CANDIDATE_ARM = "model_runner_arm"
DECISION_RECORD = "DR-LDS-O15"
MODEL_PROTOCOL = "themis-bench-runner-v1"
ARM_DEFINITIONS = {
    "syntax_reference_arm": (True, True),
    "cold_start_arm": (False, False),
    "model_runner_arm": (True, True),
}
METRICS = (
    "first_pass_parse_rate",
    "first_pass_verification_success",
    "generation_tokens",
    "context_size",
    "repair_iterations",
    "regression_rate",
    "build_time",
    "verification_cost",
)
MEASURED_METRICS = ("build_time", "verification_cost")

# Pinned RFC 8785 digest of the report template fixture body with the
# report_content_hash exclusions of BR-VR-17 stripped. It is the oracle of the
# serializer of this tool: it was computed with an implementation outside this
# file and it changes only when the report template fixture changes.
TEMPLATE_REPORT_DIGEST = "7100fdf6e9f2967a56eed6b64588af732302646ae91a44191fd1418fc9eea421"

# Pinned RFC 8785 digest of the schema 2.0 model report template fixture body.
MODEL_TEMPLATE_DIGEST = "5793c1ba77bee81caefdb8c05e20d8c2c4a8e0f54567cb135085f5a09f4fdfd3"

# The superseded Python json.dumps digest of the same template body. It is kept
# only as a negative vector: the fixture must never record it again.
SUPERSEDED_TEMPLATE_DIGEST = "08e74c13597795341171dd83ecfa9773e1113ada311f47965dfc8938056cba4d"

# RFC 8785 number serialization vectors (ECMAScript Number::toString).
ES6_NUMBER_VECTORS = (
    (0.0, "0"),
    (-0.0, "0"),
    (1.0, "1"),
    (128.0, "128"),
    (1e-7, "1e-7"),
    (1e-6, "0.000001"),
    (1e20, "100000000000000000000"),
    (1e21, "1e+21"),
    (1e-27, "1e-27"),
    (-2.5, "-2.5"),
    (333333333.33333329, "333333333.3333333"),
    (0.5, "0.5"),
)


def load_threshold_table():
    """Parse the fixed threshold table live from DR-LDS-O15.

    Returns the eight (metric, operator, threshold) rows of the
    "### Thresholds table" section of docs/decisions/DR-LDS-O15.md. A decision
    record edit is read here, so the checker cannot hold a stale threshold table.
    """
    with open(DR_PATH, "r", encoding="utf-8") as fh:
        lines = fh.read().splitlines()
    rows = []
    in_section = False
    for line in lines:
        if line.startswith("## ") or line.startswith("### "):
            in_section = line.strip().startswith("### Thresholds table")
            continue
        if not in_section:
            continue
        match = re.match(
            r"^\|\s*`([a-z_]+)`\s*\|\s*`(ge|le|lt|gt|eq)`\s*\|\s*([0-9.]+)\s*\|",
            line,
        )
        if match:
            rows.append((match.group(1), match.group(2), float(match.group(3))))
    return tuple(rows)


DERIVATION_SAMPLES = (
    (101, 0, 1810039634),
    (101, 1, 1810039635),
    (202, 0, 1472595620),
    (303, 0, 1135151606),
)


def load_json(path):
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


_ESCAPES = {
    '"': '\\"',
    "\\": "\\\\",
    "\b": "\\b",
    "\f": "\\f",
    "\n": "\\n",
    "\r": "\\r",
    "\t": "\\t",
}


def es6_number(value):
    """RFC 8785 number serialization: ECMAScript Number::toString."""
    if isinstance(value, bool):
        raise TypeError("bool is not a number")
    if isinstance(value, int):
        return str(value)
    x = float(value)
    if x != x or x in (float("inf"), float("-inf")):
        raise ValueError("non-finite number has no canonical form")
    if x == 0:
        return "0"
    sign = "-" if x < 0 else ""
    x = abs(x)
    text = repr(x)
    if "e" in text or "E" in text:
        mantissa, exponent = text.lower().split("e")
        exp = int(exponent)
    else:
        mantissa, exp = text, 0
    if "." in mantissa:
        int_part, frac_part = mantissa.split(".")
    else:
        int_part, frac_part = mantissa, ""
    raw = int_part + frac_part
    leading = len(raw) - len(raw.lstrip("0"))
    digits = raw[leading:].rstrip("0") or "0"
    k = len(digits)
    n = len(int_part) - leading + exp
    if k <= n <= 21:
        out = digits + "0" * (n - k)
    elif 0 < n <= 21:
        out = digits[:n] + "." + digits[n:]
    elif -6 < n <= 0:
        out = "0." + "0" * (-n) + digits
    else:
        exponent_text = ("+" if n - 1 >= 0 else "-") + str(abs(n - 1))
        if k == 1:
            out = digits + "e" + exponent_text
        else:
            out = digits[0] + "." + digits[1:] + "e" + exponent_text
    return sign + out


def es6_string(value):
    out = ['"']
    for ch in value:
        if ch in _ESCAPES:
            out.append(_ESCAPES[ch])
        elif ord(ch) < 0x20:
            out.append("\\u%04x" % ord(ch))
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def rfc8785(value):
    """RFC 8785 (JCS) serializer: UTF-16 key order and ECMAScript numbers."""
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return es6_number(value)
    if isinstance(value, str):
        return es6_string(value)
    if isinstance(value, list):
        return "[" + ",".join(rfc8785(item) for item in value) + "]"
    if isinstance(value, dict):
        items = sorted(value.items(), key=lambda item: item[0].encode("utf-16-be"))
        return "{" + ",".join(
            es6_string(key) + ":" + rfc8785(item) for key, item in items
        ) + "}"
    raise TypeError("unsupported JSON value: %r" % (type(value),))


def jcs(obj):
    return rfc8785(obj).encode("utf-8")


def sha_hex(data):
    return hashlib.sha256(data).hexdigest()


def is_ascii(text):
    return isinstance(text, str) and re.fullmatch(r"[\t\n\r\x20-\x7e]*", text) is not None


def round6(numerator, denominator):
    return round(numerator / denominator, 6)


def report_hash_body(record):
    body = copy.deepcopy(record)
    body.pop("report_content_hash", None)

    def strip(value):
        if isinstance(value, dict):
            if (
                "metric" in value
                and "operator" in value
                and "threshold" in value
                and "outcome" in value
                and value.get("metric") in MEASURED_METRICS
            ):
                # The value of a threshold row for a measured-class metric is a
                # measured value and is excluded from the deterministic body.
                return {k: strip(v) for k, v in value.items() if k != "value"}
            return {k: strip(v) for k, v in value.items() if k != "measured"}
        if isinstance(value, list):
            return [strip(v) for v in value]
        return value

    return strip(body)


def report_content_hash(record):
    return {
        "canonicalization_version": "jcs-rfc8785-1",
        "hash_algorithm": "sha-256",
        "digest": sha_hex(jcs(report_hash_body(record))),
    }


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


def find_measured_violations(value, inside_measured=False, findings=None):
    findings = [] if findings is None else findings
    if isinstance(value, dict):
        for key, item in value.items():
            if key == "measured":
                find_measured_violations(item, True, findings)
            elif key.endswith(("_ms", "_bytes", "_utc")) and not inside_measured:
                findings.append(f"wall-clock member {key} outside measured")
            else:
                find_measured_violations(item, inside_measured, findings)
    elif isinstance(value, list):
        for item in value:
            find_measured_violations(item, inside_measured, findings)
    return findings


def semantic_checks(fixtures):
    """Run the semantic rules of BR-VR-09, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20."""
    failures = []
    tasks = {name: rec for name, rec in fixtures.items() if name.startswith("task-")}
    corpus = fixtures["corpus.v0.0.1.json"]
    seeds = fixtures["seed_manifest.v0.0.1.json"]
    report = fixtures["report.template.fixed.json"]

    # BR-VR-09 corpus manifest: task hashes, counts, ordering.
    by_id = {}
    for name, rec in tasks.items():
        by_id[rec["task_id"]] = rec
    for ref in corpus["tasks"]:
        task = by_id.get(ref["task_id"])
        if task is None:
            failures.append(f"BR-VR-09 corpus ref {ref['task_id']} has no task record")
            continue
        if sha_hex(jcs(task)) != ref["task_sha256"]:
            failures.append(f"BR-VR-09 task_sha256 mismatch for {ref['task_id']}")
    if corpus["task_count"] != len(corpus["tasks"]):
        failures.append("BR-VR-09 task_count != len(tasks)")
    ids = [ref["task_id"] for ref in corpus["tasks"]]
    if ids != sorted(ids):
        failures.append("BR-VR-09 corpus tasks not ordered by task_id")
    counted = {s: sum(1 for ref in corpus["tasks"] if by_id.get(ref["task_id"], {}).get("stratum") == s) for s in STRATA}
    if corpus["strata_counts"] != counted:
        failures.append("BR-VR-09 strata_counts do not match the tasks")

    # BR-VR-11 derivation samples and BR-VR-20 oracle pins.
    for seed, index, expected in DERIVATION_SAMPLES:
        actual = 1 + ((seed * 2654435761 + index) % 2147483647)
        if actual != expected:
            failures.append(f"BR-VR-11 derivation sample ({seed}, {index}) = {actual} != {expected}")
    if seeds["seeds"] != [101, 202, 303]:
        failures.append("BR-VR-11 published seed set is not 101, 202, 303")
    oracle = report["run_record"]["oracle"]
    if oracle["diagnostics_schema_version"] != "1.2":
        failures.append("BR-VR-20 diagnostics_schema_version is not 1.2")
    if oracle["agent_api_schema_version"] != "1.0":
        failures.append("BR-VR-20 agent_api_schema_version is not 1.0")

    # BR-VR-12, BR-VR-13 report binds to the sealed inputs by version and hash.
    if report["corpus_version"] != corpus["corpus_version"]:
        failures.append("BR-VR-12 corpus_version mismatch")
    if report["seed_manifest_version"] != seeds["seed_manifest_version"]:
        failures.append("BR-VR-12 seed_manifest_version mismatch")
    report_seeds = report["seeds"]
    if len(report_seeds) != 1:
        failures.append("BR-VR-12 report seeds is not exactly one run seed")
    elif report_seeds[0] not in seeds["seeds"]:
        failures.append("BR-VR-12 report run seed is not a fixed seed of the seed manifest")
    if report["corpus_sha256"] != sha_hex(jcs(corpus)):
        failures.append("BR-VR-13 corpus_sha256 does not equal sha256(JCS(corpus manifest))")
    if report["seed_manifest_sha256"] != sha_hex(jcs(seeds)):
        failures.append("BR-VR-13 seed_manifest_sha256 does not equal sha256(JCS(seed manifest))")

    # BR-VR-14 arms.
    arm_ids = [a["arm_id"] for a in report["arms"]]
    if sorted(arm_ids) != sorted(ARM_IDS):
        failures.append("BR-VR-14 report arms are not exactly the two closed arm ids")

    corpus_ids = [ref["task_id"] for ref in corpus["tasks"]]

    for a in report["arms"]:
        rows = a["tasks"]
        if [r["task_id"] for r in rows] != corpus_ids:
            failures.append(f"BR-VR-15 {a['arm_id']} task rows are not one per corpus task in manifest order")
        for r in rows:
            task = by_id.get(r["task_id"])
            if task is None:
                failures.append(f"BR-VR-15 {a['arm_id']} row {r['task_id']} has no task record")
                continue
            if r["stratum"] != task["stratum"]:
                failures.append(f"BR-VR-15 {a['arm_id']} row {r['task_id']} stratum differs from the task")
            if r["attempt1"]["verified"] and (r["repair_iterations"] != 0 or not r["solved"]):
                failures.append(f"BR-VR-15 {a['arm_id']} {r['task_id']} attempt1 verified but repairs or solved disagree")
            if not r["solved"] and r["repair_iterations"] != task["max_repair_iterations"]:
                failures.append(f"BR-VR-15 {a['arm_id']} {r['task_id']} unsolved task not at the repair cap")
            if r["repair_iterations"] > task["max_repair_iterations"]:
                failures.append(f"BR-VR-15 {a['arm_id']} {r['task_id']} repairs exceed the task cap")
            if r["solved"] and r["regressed_checks"] != 0:
                failures.append(f"BR-VR-15 {a['arm_id']} {r['task_id']} solved task has regressions")
            if r["regressed_checks"] > r["baseline_checks"]:
                failures.append(f"BR-VR-15 {a['arm_id']} {r['task_id']} regressions exceed the baseline")
            expect_rate = round6(r["regressed_checks"], r["baseline_checks"])
            rr = r["regression_rate"]
            if (rr["numerator"], rr["denominator"], rr["value"]) != (
                r["regressed_checks"],
                r["baseline_checks"],
                expect_rate,
            ):
                failures.append(f"BR-VR-15 {a['arm_id']} {r['task_id']} row regression_rate does not match its counts")
            if r["attempt1"]["diagnostic_codes"] != sorted(r["attempt1"]["diagnostic_codes"]):
                failures.append(f"BR-VR-15 {a['arm_id']} {r['task_id']} diagnostic_codes not sorted")

        # BR-VR-15 aggregates recomputed from the rows.
        n = len(rows)
        parsed = sum(1 for r in rows if r["attempt1"]["parsed"])
        verified = sum(1 for r in rows if r["attempt1"]["verified"])
        gen = sum(r["generation_tokens"] for r in rows)
        ctx = sum(r["context_size"] for r in rows)
        rep = sum(r["repair_iterations"] for r in rows)
        regr = sum(r["regressed_checks"] for r in rows)
        base = sum(r["baseline_checks"] for r in rows)
        bms = sum(r["measured"].get("build_time_ms", 0) for r in rows)
        cpu = sum(r["measured"].get("verifier_cpu_ms", 0) for r in rows)
        expected_metrics = {
            "first_pass_parse_rate": (parsed, n),
            "first_pass_verification_success": (verified, n),
            "generation_tokens": (gen, n),
            "context_size": (ctx, n),
            "repair_iterations": (rep, n),
            "regression_rate": (regr, base),
        }
        for name, (num, den) in expected_metrics.items():
            slot = a["metrics"][name]
            if slot["class"] != "deterministic":
                failures.append(f"BR-VR-15 {a['arm_id']} {name} is not deterministic class")
                continue
            agg = slot["aggregate"]
            if (agg["numerator"], agg["denominator"], agg["value"]) != (num, den, round6(num, den)):
                failures.append(f"BR-VR-15 {a['arm_id']} aggregate {name} does not recompute from the rows")
        for name, (num, den) in (("build_time", (bms, n)), ("verification_cost", (cpu, n))):
            if a["metrics"][name]["class"] != "measured" or a["metrics"][name]["aggregate"] is not None:
                failures.append(f"BR-VR-15 {a['arm_id']} {name} slot is not a measured slot with null aggregate")
            agg = a["measured"]["metrics"][name]
            if (agg["numerator"], agg["denominator"], agg["value"]) != (num, den, round6(num, den)):
                failures.append(f"BR-VR-15 {a['arm_id']} measured aggregate {name} does not recompute from the rows")

    # BR-VR-16 thresholds: O-15 is DECIDED by DR-LDS-O15, so the published
    # report carries the fixed eight-row table of the decision record evaluated
    # on the candidate arm (cold_start_arm in report schema version 1.0).
    th = report["thresholds"]
    if th["threshold_state"] != "fixed":
        failures.append("BR-VR-16 published report thresholds state is not fixed")
    if th["decision_record"] != DECISION_RECORD:
        failures.append("BR-VR-16 thresholds decision_record is not DR-LDS-O15")
    rows = th["rows"]
    if len(rows) != 8:
        failures.append("BR-VR-16 thresholds rows is not eight rows")
    if sorted(r["metric"] for r in rows) != sorted(METRICS):
        failures.append("BR-VR-16 thresholds rows do not cover the eight metric names")
    candidate = next((a for a in report["arms"] if a["arm_id"] == CANDIDATE_ARM), None)
    threshold_table = load_threshold_table()
    if len(threshold_table) != 8:
        failures.append(
            f"BR-VR-16 DR-LDS-O15 threshold table yields {len(threshold_table)} rows, expected 8"
        )
    by_metric = {r["metric"]: r for r in rows}
    all_pass = True
    for metric, operator, threshold in threshold_table:
        row = by_metric.get(metric)
        if row is None:
            failures.append(f"BR-VR-16 thresholds table is missing {metric}")
            continue
        if (row["operator"], row["threshold"]) != (operator, threshold):
            failures.append(f"BR-VR-16 {metric} row does not equal the DR-LDS-O15 table")
        if candidate is None:
            failures.append("BR-VR-16 report has no candidate arm cold_start_arm")
            break
        if metric in MEASURED_METRICS:
            value = candidate["measured"]["metrics"][metric]["value"]
        else:
            value = candidate["metrics"][metric]["aggregate"]["value"]
        if row["value"] != value:
            failures.append(f"BR-VR-16 {metric} row value does not equal the candidate arm value")
        passed = (value >= threshold) if operator == "ge" else (value <= threshold)
        if row["outcome"] != ("pass" if passed else "fail"):
            failures.append(f"BR-VR-16 {metric} row outcome does not match the operator evaluation")
        if not passed:
            all_pass = False
    if th["ac12_outcome"] != ("pass" if all_pass else "fail"):
        failures.append("BR-VR-16 ac12_outcome does not match the row outcomes of the candidate arm")

    # BR-VR-17 content hash and member-order invariance.
    if report["report_content_hash"] != report_content_hash(report):
        failures.append("BR-VR-17 report_content_hash does not recompute from the report body")


    def reorder(value):
        if isinstance(value, dict):
            return {k: reorder(value[k]) for k in reversed(list(value.keys()))}
        if isinstance(value, list):
            return [reorder(v) for v in value]
        return value

    shuffled = reorder(report)
    if report_content_hash(shuffled) != report["report_content_hash"]:
        failures.append("BR-VR-17 report_content_hash is not invariant under member order")

    # BR-VR-18 measured separation.
    for finding in find_measured_violations(report):
        failures.append(f"BR-VR-18 {finding}")

    # BR-VR-19 summary derivation.
    summary = report["summary"]
    if summary["corpus_task_count"] != len(corpus["tasks"]):
        failures.append("BR-VR-19 summary.corpus_task_count does not derive from the corpus")
    if summary["strata_task_counts"] != counted:
        failures.append("BR-VR-19 summary.strata_task_counts does not derive from the corpus")
    solved = {a["arm_id"]: sum(1 for r in a["tasks"] if r["solved"]) for a in report["arms"]}
    if summary["solved_counts"] != solved:
        failures.append("BR-VR-19 summary.solved_counts does not derive from the rows")
    if not summary["limitations"]:
        failures.append("BR-VR-19 summary.limitations is empty")

    # BR-VR-20 run record harness rule.
    run = report["run_record"]
    if not run["harness_version"]:
        failures.append("BR-VR-20 harness_version is empty")
    if run["harness_sha256"] is not None and re.fullmatch(r"[0-9a-f]{64}", run["harness_sha256"]) is None:
        failures.append("BR-VR-20 harness_sha256 is not 64 hex")

    # Schema 2.0 model report rules BR-VR-21 to BR-VR-25.
    semantic_checks_v2(fixtures, failures)
    return failures


def _check_arm_rows_v2(report, corpus, by_id, failures):
    """BR-VR-21/24: schema 2.0 arms, task rows and aggregates."""
    arm_ids = [a["arm_id"] for a in report["arms"]]
    if sorted(arm_ids) != sorted(V2_ARM_IDS):
        failures.append("BR-VR-21 schema 2.0 report arms are not exactly the three closed arm ids")
    if len(report["arms"]) != 3:
        failures.append("BR-VR-21 schema 2.0 report does not carry exactly three arm rows")
    corpus_ids = [ref["task_id"] for ref in corpus["tasks"]]
    for a in report["arms"]:
        arm_id = a["arm_id"]
        definition = a["arm_definition"]
        expected = ARM_DEFINITIONS.get(arm_id)
        if expected is None:
            continue
        actual = (
            definition.get("context_contains_syntax_reference"),
            definition.get("diagnostics_available_for_repair"),
        )
        if actual != expected:
            failures.append(f"BR-VR-21 {arm_id} arm_definition differs from the fixed pair")
        rows = a["tasks"]
        if [r["task_id"] for r in rows] != corpus_ids:
            failures.append(f"BR-VR-24 {arm_id} task rows are not one per corpus task in manifest order")
        for r in rows:
            task = by_id.get(r["task_id"])
            if task is None:
                failures.append(f"BR-VR-24 {arm_id} row {r['task_id']} has no task record")
                continue
            if r["stratum"] != task["stratum"]:
                failures.append(f"BR-VR-24 {arm_id} row {r['task_id']} stratum differs from the task")
            if r["attempt1"]["verified"] and (r["repair_iterations"] != 0 or not r["solved"]):
                failures.append(f"BR-VR-24 {arm_id} {r['task_id']} attempt1 verified but repairs or solved disagree")
            if r["repair_iterations"] > task["max_repair_iterations"]:
                failures.append(f"BR-VR-24 {arm_id} {r['task_id']} repairs exceed the task cap")
            if not r["solved"] and r["repair_iterations"] != task["max_repair_iterations"]:
                failures.append(f"BR-VR-24 {arm_id} {r['task_id']} unsolved task not at the repair cap")
            if r["solved"] and r["regressed_checks"] != 0:
                failures.append(f"BR-VR-24 {arm_id} {r['task_id']} solved task has regressions")
            rr = r["regression_rate"]
            expect_rate = round6(r["regressed_checks"], r["baseline_checks"])
            if (rr["numerator"], rr["denominator"], rr["value"]) != (
                r["regressed_checks"],
                r["baseline_checks"],
                expect_rate,
            ):
                failures.append(f"BR-VR-24 {arm_id} {r['task_id']} row regression_rate does not match its counts")
            if r["attempt1"]["diagnostic_codes"] != sorted(r["attempt1"]["diagnostic_codes"]):
                failures.append(f"BR-VR-24 {arm_id} {r['task_id']} diagnostic_codes not sorted")
        n = len(rows)
        parsed = sum(1 for r in rows if r["attempt1"]["parsed"])
        verified = sum(1 for r in rows if r["attempt1"]["verified"])
        gen = sum(r["generation_tokens"] for r in rows)
        ctx = sum(r["context_size"] for r in rows)
        rep = sum(r["repair_iterations"] for r in rows)
        regr = sum(r["regressed_checks"] for r in rows)
        base = sum(r["baseline_checks"] for r in rows)
        bms = sum(r["measured"].get("build_time_ms", 0) for r in rows)
        cpu = sum(r["measured"].get("verifier_cpu_ms", 0) for r in rows)
        expected_metrics = {
            "first_pass_parse_rate": (parsed, n),
            "first_pass_verification_success": (verified, n),
            "generation_tokens": (gen, n),
            "context_size": (ctx, n),
            "repair_iterations": (rep, n),
            "regression_rate": (regr, base),
        }
        for name, (num, den) in expected_metrics.items():
            slot = a["metrics"][name]
            if slot["class"] != "deterministic":
                failures.append(f"BR-VR-24 {arm_id} {name} is not deterministic class")
                continue
            agg = slot["aggregate"]
            if (agg["numerator"], agg["denominator"], agg["value"]) != (num, den, round6(num, den)):
                failures.append(f"BR-VR-24 {arm_id} aggregate {name} does not recompute from the rows")
        for name, (num, den) in (("build_time", (bms, n)), ("verification_cost", (cpu, n))):
            if a["metrics"][name]["class"] != "measured" or a["metrics"][name]["aggregate"] is not None:
                failures.append(f"BR-VR-24 {arm_id} {name} slot is not a measured slot with null aggregate")
            agg = a["measured"]["metrics"][name]
            if (agg["numerator"], agg["denominator"], agg["value"]) != (num, den, round6(num, den)):
                failures.append(f"BR-VR-24 {arm_id} measured aggregate {name} does not recompute from the rows")


def semantic_checks_v2(fixtures, failures):
    """Semantic rules for the schema 2.0 model report: BR-VR-21 to BR-VR-25."""
    report = fixtures["report.template.model.json"]
    tasks = {name: rec for name, rec in fixtures.items() if name.startswith("task-")}
    corpus = fixtures["corpus.v0.0.1.json"]
    seeds = fixtures["seed_manifest.v0.0.1.json"]
    if report["record_kind"] != "themis.benchmark_report.v2":
        failures.append("BR-VR-21 model report record_kind is not themis.benchmark_report.v2")
    if report["schema_version"] != "2.0":
        failures.append("BR-VR-21 model report schema_version is not 2.0")

    # Bindings to the sealed corpus and seed manifest (same rules as BR-VR-12/13).
    if report["corpus_version"] != corpus["corpus_version"]:
        failures.append("BR-VR-21 model report corpus_version mismatch")
    if report["seed_manifest_version"] != seeds["seed_manifest_version"]:
        failures.append("BR-VR-21 model report seed_manifest_version mismatch")
    report_seeds = report["seeds"]
    if len(report_seeds) != 1:
        failures.append("BR-VR-21 model report seeds is not exactly one run seed")
    elif report_seeds[0] not in seeds["seeds"]:
        failures.append("BR-VR-21 model report run seed is not a fixed seed of the seed manifest")
    if report["corpus_sha256"] != sha_hex(jcs(corpus)):
        failures.append("BR-VR-21 model report corpus_sha256 does not recompute")
    if report["seed_manifest_sha256"] != sha_hex(jcs(seeds)):
        failures.append("BR-VR-21 model report seed_manifest_sha256 does not recompute")

    # BR-VR-21/24 arms, rows and aggregates.
    by_id = {rec["task_id"]: rec for rec in tasks.values()}
    _check_arm_rows_v2(report, corpus, by_id, failures)

    # BR-VR-22 model_run identity and transcript commitment.
    mr = report["model_run"]
    if sorted(mr.keys()) != [
        "model_identity",
        "protocol_version",
        "runner",
        "transcript",
        "transcript_sha256",
    ]:
        failures.append("BR-VR-22 model_run closed keys differ")
    if mr.get("protocol_version") != MODEL_PROTOCOL:
        failures.append("BR-VR-22 model_run protocol_version is not themis-bench-runner-v1")
    if not isinstance(mr.get("runner"), str) or not mr["runner"]:
        failures.append("BR-VR-22 model_run runner is empty")
    identity = mr.get("model_identity", {})
    if sorted(identity.keys()) != ["model_id", "model_version", "provider"]:
        failures.append("BR-VR-22 model_identity closed keys differ")
    for key in ("model_id", "model_version", "provider"):
        value = identity.get(key)
        if not isinstance(value, str) or not value or not is_ascii(value):
            failures.append(f"BR-VR-22 model_identity.{key} is not a non-empty ASCII string")
    transcript = mr.get("transcript", [])
    if not isinstance(transcript, list) or not transcript:
        failures.append("BR-VR-22 model_run transcript is empty")
    else:
        corpus_ids = [ref["task_id"] for ref in corpus["tasks"]]
        order_index = {task_id: index for index, task_id in enumerate(corpus_ids)}
        seen = {}
        last_index = -1
        last_attempt = -1
        for entry in transcript:
            if sorted(entry.keys()) != [
                "attempt",
                "request_sha256",
                "response_sha256",
                "task_id",
            ]:
                failures.append("BR-VR-22 transcript entry closed keys differ")
                continue
            task_id = entry.get("task_id")
            if task_id not in order_index:
                failures.append(f"BR-VR-22 transcript entry names unknown task {task_id!r}")
                continue
            index = order_index[task_id]
            attempt = entry.get("attempt")
            if not isinstance(attempt, int) or isinstance(attempt, bool) or attempt < 0:
                failures.append(f"BR-VR-22 transcript entry {task_id} attempt is not a non-negative integer")
                continue
            for key in ("request_sha256", "response_sha256"):
                value = entry.get(key)
                if not isinstance(value, str) or re.fullmatch(r"[0-9a-f]{64}", value) is None:
                    failures.append(f"BR-VR-22 transcript entry {task_id} {key} is not 64-hex")
            if task_id in seen:
                if attempt != seen[task_id] + 1:
                    failures.append(f"BR-VR-22 transcript entries for {task_id} are not consecutive attempts")
                if index != last_index:
                    failures.append(f"BR-VR-22 transcript entries for {task_id} are not grouped")
            else:
                if index < last_index:
                    failures.append(f"BR-VR-22 transcript entries are not in corpus manifest order at {task_id}")
                if attempt != 0:
                    failures.append(f"BR-VR-22 transcript entries for {task_id} do not start at attempt 0")
            seen[task_id] = attempt
            last_index = index
        if sorted(seen.keys()) != sorted(corpus_ids):
            failures.append("BR-VR-22 transcript does not cover every corpus task exactly")
        if mr.get("transcript_sha256") != sha_hex(jcs(transcript)):
            failures.append("BR-VR-22 transcript_sha256 does not equal sha256(JCS(transcript))")

    # BR-VR-23 thresholds on the model arm.
    th = report["thresholds"]
    if th["threshold_state"] != "fixed" or th["decision_record"] != DECISION_RECORD:
        failures.append("BR-VR-23 model report thresholds are not fixed under DR-LDS-O15")
    rows = th["rows"]
    if len(rows) != 8 or sorted(r["metric"] for r in rows) != sorted(METRICS):
        failures.append("BR-VR-23 model report thresholds rows are not the eight metric names")
    candidate = next((a for a in report["arms"] if a["arm_id"] == MODEL_CANDIDATE_ARM), None)
    if candidate is None:
        failures.append("BR-VR-23 schema 2.0 report has no candidate arm model_runner_arm")
    threshold_table = load_threshold_table()
    by_metric = {r["metric"]: r for r in rows}
    all_pass = True
    for metric, operator, threshold in threshold_table:
        row = by_metric.get(metric)
        if row is None:
            failures.append(f"BR-VR-23 thresholds table is missing {metric}")
            continue
        if (row["operator"], row["threshold"]) != (operator, threshold):
            failures.append(f"BR-VR-23 {metric} row does not equal the DR-LDS-O15 table")
        if candidate is None:
            break
        if metric in MEASURED_METRICS:
            value = candidate["measured"]["metrics"][metric]["value"]
        else:
            value = candidate["metrics"][metric]["aggregate"]["value"]
        if row["value"] != value:
            failures.append(f"BR-VR-23 {metric} row value does not equal the model candidate arm value")
        passed = (value >= threshold) if operator == "ge" else (value <= threshold)
        if row["outcome"] != ("pass" if passed else "fail"):
            failures.append(f"BR-VR-23 {metric} row outcome does not match the operator evaluation")
        if not passed:
            all_pass = False
    if th["ac12_outcome"] != ("pass" if all_pass else "fail"):
        failures.append("BR-VR-23 ac12_outcome does not match the row outcomes of the model arm")

    # BR-VR-25 summary derivation.
    summary = report["summary"]
    if summary["corpus_task_count"] != len(corpus["tasks"]):
        failures.append("BR-VR-25 summary.corpus_task_count does not derive from the corpus")
    counted = {
        s: sum(1 for rec in tasks.values() if rec["stratum"] == s) for s in STRATA
    }
    if summary["strata_task_counts"] != counted:
        failures.append("BR-VR-25 summary.strata_task_counts does not derive from the corpus")
    solved = {a["arm_id"]: sum(1 for r in a["tasks"] if r["solved"]) for a in report["arms"]}
    if summary["solved_counts"] != solved:
        failures.append("BR-VR-25 summary.solved_counts does not derive from the rows")
    if sorted(summary["solved_counts"].keys()) != sorted(V2_ARM_IDS):
        failures.append("BR-VR-25 summary.solved_counts does not carry the three schema 2.0 arms")
    limitations = summary["limitations"]
    if not limitations or not all(isinstance(item, str) and item and is_ascii(item) for item in limitations):
        failures.append("BR-VR-25 summary.limitations is not a non-empty array of ASCII strings")
    if not any("model_runner_arm" in item and "DR-LDS-O15" in item for item in limitations):
        failures.append("BR-VR-25 limitations do not name DR-LDS-O15 thresholds and the model candidate arm")

    # BR-VR-24 run record and content hash (same hash exclusion rule).
    run = report["run_record"]
    if not run["harness_version"]:
        failures.append("BR-VR-24 harness_version is empty")
    if run["harness_sha256"] is not None and re.fullmatch(r"[0-9a-f]{64}", run["harness_sha256"]) is None:
        failures.append("BR-VR-24 harness_sha256 is not 64 hex")
    for finding in find_measured_violations(report):
        failures.append(f"BR-VR-18 model report {finding}")
    if report["report_content_hash"] != report_content_hash(report):
        failures.append("BR-VR-24 model report_content_hash does not recompute from the report body")

    def reorder(value):
        if isinstance(value, dict):
            return {k: reorder(value[k]) for k in reversed(list(value.keys()))}
        if isinstance(value, list):
            return [reorder(v) for v in value]
        return value

    if report_content_hash(reorder(report)) != report["report_content_hash"]:
        failures.append("BR-VR-24 model report_content_hash is not invariant under member order")


def negative_probes(validator, fixtures):
    task_unit = fixtures["task-unit-0001.json"]
    task_repo = fixtures["task-repo-0001.json"]
    task_contest = fixtures["task-contest-0001.json"]
    task_terminal = fixtures["task-terminal-0001.json"]
    corpus = fixtures["corpus.v0.0.1.json"]
    seeds = fixtures["seed_manifest.v0.0.1.json"]
    report = fixtures["report.template.fixed.json"]
    report_model = fixtures["report.template.model.json"]

    def mut(base, fn):
        record = copy.deepcopy(base)
        fn(record)
        return record

    def drop_check(task, kind):
        task["expected_checks"] = [c for c in task["expected_checks"] if c["kind"] != kind]

    def first_check(task, kind):
        return next(c for c in task["expected_checks"] if c["kind"] == kind)

    schema_probes = [
        ("BR-VR-01 unknown task member rejected", mut(task_unit, lambda r: r.__setitem__("extra", 1)), False),
        ("BR-VR-01 unknown report member rejected", mut(report, lambda r: r.__setitem__("notes", "x")), False),
        ("BR-VR-02 wrong record_kind rejected", mut(task_unit, lambda r: r.__setitem__("record_kind", "themis.benchmark_task.v2")), False),
        ("BR-VR-02 wrong schema_version rejected", mut(task_unit, lambda r: r.__setitem__("schema_version", "1.1")), False),
        ("BR-VR-02 wrong canonicalization rejected", mut(corpus, lambda r: r.__setitem__("canonicalization_version", "jcs-2")), False),
        ("BR-VR-03 unknown stratum rejected", mut(task_unit, lambda r: r.__setitem__("stratum", "repository_level")), False),
        ("BR-VR-03 bad task_id pattern rejected", mut(task_unit, lambda r: r.__setitem__("task_id", "unit-1")), False),
        ("BR-VR-04 non-ASCII prompt rejected", mut(task_unit, lambda r: r.__setitem__("prompt", "caf\u00e9")), False),
        ("BR-VR-04 empty prompt rejected", mut(task_unit, lambda r: r.__setitem__("prompt", "")), False),
        ("BR-VR-04 non-ASCII seed_program rejected", mut(task_unit, lambda r: r.__setitem__("seed_program", "ret \u00e9")), False),
        ("BR-VR-05 empty expected_checks rejected", mut(task_unit, lambda r: r.__setitem__("expected_checks", [])), False),
        ("BR-VR-05 unknown check kind rejected", mut(task_unit, lambda r: first_check(r, "run").__setitem__("kind", "lint")), False),
        ("BR-VR-05 run check without expected_exit_code rejected", mut(task_unit, lambda r: first_check(r, "run").__setitem__("expected_exit_code", None)), False),
        ("BR-VR-05 parse check with expected_exit_code rejected", mut(task_unit, lambda r: first_check(r, "parse").__setitem__("expected_exit_code", 0)), False),
        ("BR-VR-06 repository_level without seed_files rejected", mut(task_repo, lambda r: r.pop("seed_files")), False),
        ("BR-VR-06 unit_level with seed_files rejected", mut(task_unit, lambda r: r.__setitem__("seed_files", task_repo["seed_files"])), False),
        ("BR-VR-06 absolute seed file path rejected", mut(task_repo, lambda r: r["seed_files"][0].__setitem__("path", "/etc/x.themis")), False),
        ("BR-VR-06 traversing seed file path rejected", mut(task_repo, lambda r: r["seed_files"][0].__setitem__("path", "../x.themis")), False),
        ("BR-VR-07 contest task without held_out rejected", mut(task_contest, lambda r: r.pop("held_out")), False),
        ("BR-VR-07 held_out on a unit task rejected", mut(task_unit, lambda r: r.__setitem__("held_out", True)), False),
        ("BR-VR-07 held_out false rejected", mut(task_contest, lambda r: r.__setitem__("held_out", False)), False),
        ("BR-VR-08 repair cap above five rejected", mut(task_unit, lambda r: r.__setitem__("max_repair_iterations", 6)), False),
        ("BR-VR-08 terminal_agentic with zero repairs rejected", mut(task_terminal, lambda r: r.__setitem__("max_repair_iterations", 0)), False),
        ("BR-VR-08 unit_level without run check rejected", mut(task_unit, lambda r: drop_check(r, "run")), False),
        ("BR-VR-08 repository_level without build check rejected", mut(task_repo, lambda r: drop_check(r, "build")), False),
        ("BR-VR-08 contest without parse check rejected", mut(task_contest, lambda r: drop_check(r, "parse")), False),
        ("BR-VR-08 terminal_agentic with one check rejected", mut(task_terminal, lambda r: r.__setitem__("expected_checks", r["expected_checks"][:1])), False),
        ("BR-VR-09 corpus sealed false rejected", mut(corpus, lambda r: r.__setitem__("sealed", False)), False),
        ("BR-VR-09 corpus 0.0.1 with a decision record rejected", mut(corpus, lambda r: r.__setitem__("decision_record", "DR-LDS-O15")), False),
        ("BR-VR-09 corpus 0.0.2 without a decision record rejected", mut(corpus, lambda r: (r.__setitem__("corpus_version", "0.0.2"), r.__setitem__("decision_record", None))), False),
        ("BR-VR-09 corpus 0.0.2 with a decision record accepted", mut(corpus, lambda r: (r.__setitem__("corpus_version", "0.0.2"), r.__setitem__("decision_record", "DR-LDS-O15"))), True),
        ("BR-VR-09 bad task_sha256 rejected", mut(corpus, lambda r: r["tasks"][0].__setitem__("task_sha256", "abc")), False),
        ("BR-VR-11 two seeds rejected", mut(seeds, lambda r: r.__setitem__("seeds", [101, 202])), False),
        ("BR-VR-11 duplicate seeds rejected", mut(seeds, lambda r: r.__setitem__("seeds", [101, 101, 202])), False),
        ("BR-VR-11 seed zero rejected", mut(seeds, lambda r: r.__setitem__("seeds", [0, 202, 303])), False),
        ("BR-VR-11 seed manifest 0.0.2 without decision record rejected", mut(seeds, lambda r: (r.__setitem__("seed_manifest_version", "0.0.2"), r.__setitem__("decision_record", None))), False),
        ("BR-VR-11 derivation formula changed rejected", mut(seeds, lambda r: r["derivation"].__setitem__("formula", "task_seed = seed")), False),
        ("BR-VR-11 prng shifts changed rejected", mut(seeds, lambda r: r["prng"].__setitem__("shifts", [13, 17, 7])), False),
        ("BR-VR-12 report wrong corpus_sha256 format rejected", mut(report, lambda r: r.__setitem__("corpus_sha256", "0x" + "0" * 62)), False),
        ("BR-VR-14 report with one arm rejected", mut(report, lambda r: r.__setitem__("arms", r["arms"][:1])), False),
        ("BR-VR-14 report with duplicate arm rejected", mut(report, lambda r: r["arms"][1].__setitem__("arm_id", "syntax_reference_arm")), False),
        ("BR-VR-14 cold_start_arm claiming a syntax reference rejected", mut(report, lambda r: r["arms"][1]["arm_definition"].__setitem__("context_contains_syntax_reference", True)), False),
        ("BR-VR-14 syntax_reference_arm without diagnostics repair rejected", mut(report, lambda r: r["arms"][0]["arm_definition"].__setitem__("diagnostics_available_for_repair", False)), False),
        ("BR-VR-15 report missing a metric key rejected", mut(report, lambda r: r["arms"][0]["metrics"].pop("generation_tokens")), False),
        ("BR-VR-15 build_time as deterministic class rejected", mut(report, lambda r: r["arms"][0]["metrics"]["build_time"].__setitem__("class", "deterministic")), False),
        ("BR-VR-15 deterministic metric with null aggregate rejected", mut(report, lambda r: r["arms"][0]["metrics"]["context_size"].__setitem__("aggregate", None)), False),
        ("BR-VR-15 measured aggregate missing rejected", mut(report, lambda r: r["arms"][0]["measured"]["metrics"].pop("verification_cost")), False),
        ("BR-VR-15 unknown metric key rejected", mut(report, lambda r: r["arms"][0]["metrics"].__setitem__("token_cost", r["arms"][0]["metrics"]["generation_tokens"])), False),
        ("BR-VR-15 task row unknown member rejected", mut(report, lambda r: r["arms"][0]["tasks"][0].__setitem__("notes", "x")), False),
        ("BR-VR-16 fixed thresholds without a decision record rejected", mut(report, lambda r: r["thresholds"].__setitem__("decision_record", None)), False),
        ("BR-VR-16 fixed thresholds with fewer than eight rows rejected", mut(report, lambda r: r["thresholds"].__setitem__("rows", r["thresholds"]["rows"][:7])), False),
        ("BR-VR-16 fixed thresholds with a null ac12_outcome rejected", mut(report, lambda r: r["thresholds"].__setitem__("ac12_outcome", None)), False),
        ("BR-VR-16 unknown threshold operator rejected", mut(report, lambda r: r["thresholds"]["rows"][0].__setitem__("operator", "gte")), False),
        ("BR-VR-16 threshold row missing outcome rejected", mut(report, lambda r: r["thresholds"]["rows"][0].pop("outcome")), False),
        ("BR-VR-16 threshold row missing value rejected", mut(report, lambda r: r["thresholds"]["rows"][0].pop("value")), False),
        ("BR-VR-16 threshold row unknown outcome rejected", mut(report, lambda r: r["thresholds"]["rows"][0].__setitem__("outcome", "ok")), False),
        ("BR-VR-16 open thresholds with a decision record rejected", mut(report, lambda r: r["thresholds"].update({"threshold_state": "open_report_only", "rows": []})), False),
        ("BR-VR-16 open thresholds with a row rejected", mut(report, lambda r: r["thresholds"].update({"threshold_state": "open_report_only", "decision_record": None, "ac12_outcome": "report_only"})), False),
        ("BR-VR-16 open thresholds shape accepted", mut(report, lambda r: r["thresholds"].update({"threshold_state": "open_report_only", "decision_record": None, "ac12_outcome": "report_only", "rows": []})), True),
        ("BR-VR-12 report seeds with two elements rejected", mut(report, lambda r: r.__setitem__("seeds", [101, 202])), False),
        ("BR-VR-12 report seeds empty rejected", mut(report, lambda r: r.__setitem__("seeds", [])), False),
        ("BR-VR-12 report seeds out of range rejected", mut(report, lambda r: r.__setitem__("seeds", [70000])), False),
        ("BR-VR-17 bad report_content_hash rejected", mut(report, lambda r: r["report_content_hash"].__setitem__("digest", "abc")), False),
        ("BR-VR-19 empty limitations rejected", mut(report, lambda r: r["summary"].__setitem__("limitations", [])), False),
        ("BR-VR-19 non-ASCII limitation rejected", mut(report, lambda r: r["summary"].__setitem__("limitations", ["kh\u00f4ng"])), False),
        ("BR-VR-20 empty harness_version rejected", mut(report, lambda r: r["run_record"].__setitem__("harness_version", "")), False),
        ("BR-VR-20 unknown oracle member rejected", mut(report, lambda r: r["run_record"]["oracle"].__setitem__("extra", "x")), False),
        ("BR-VR-20 unknown run_record member rejected", mut(report, lambda r: r["run_record"].__setitem__("duration_ms", 5)), False),
        ("BR-VR-21 unknown v2 report member rejected", mut(report_model, lambda r: r.__setitem__("notes", "x")), False),
        ("BR-VR-21 schema 2.0 report without model_run rejected", mut(report_model, lambda r: r.pop("model_run")), False),
        ("BR-VR-21 schema 2.0 report with two arms rejected", mut(report_model, lambda r: r.__setitem__("arms", r["arms"][:2])), False),
        ("BR-VR-21 schema 2.0 report with a duplicated arm rejected", mut(report_model, lambda r: r["arms"][2].__setitem__("arm_id", "syntax_reference_arm")), False),
        ("BR-VR-21 model arm with a false syntax-reference definition rejected", mut(report_model, lambda r: r["arms"][2]["arm_definition"].__setitem__("context_contains_syntax_reference", False)), False),
        ("BR-VR-22 unknown model_run member rejected", mut(report_model, lambda r: r["model_run"].__setitem__("usage", {})), False),
        ("BR-VR-22 unknown model_identity member rejected", mut(report_model, lambda r: r["model_run"]["model_identity"].__setitem__("temperature", 0)), False),
        ("BR-VR-22 empty model_id rejected", mut(report_model, lambda r: r["model_run"]["model_identity"].__setitem__("model_id", "")), False),
        ("BR-VR-22 wrong runner protocol rejected", mut(report_model, lambda r: r["model_run"].__setitem__("protocol_version", "themis-bench-runner-v2")), False),
        ("BR-VR-22 bad transcript_sha256 rejected", mut(report_model, lambda r: r["model_run"].__setitem__("transcript_sha256", "abc")), False),
        ("BR-VR-22 empty transcript rejected", mut(report_model, lambda r: r["model_run"].__setitem__("transcript", [])), False),
        ("BR-VR-22 transcript entry unknown member rejected", mut(report_model, lambda r: r["model_run"]["transcript"][0].__setitem__("role", "assistant")), False),
        ("BR-VR-22 transcript entry bad hash rejected", mut(report_model, lambda r: r["model_run"]["transcript"][0].__setitem__("request_sha256", "abc")), False),
        ("BR-VR-25 schema 2.0 solved_counts missing the model arm rejected", mut(report_model, lambda r: r["summary"]["solved_counts"].pop("model_runner_arm")), False),
    ]

    semantic_probes = [
        ("BR-VR-13 corpus_sha256 not equal to sha256(JCS(corpus))", "report.corpus_sha256"),
        ("BR-VR-13 seed_manifest_sha256 not equal to sha256(JCS(seed manifest))", "report.seed_manifest_sha256"),
        ("BR-VR-09 task_sha256 mismatch", "corpus.task_sha256"),
        ("BR-VR-15 task row order swapped", "report.swap_rows"),
        ("BR-VR-15 aggregate does not recompute", "report.aggregate"),
        ("BR-VR-15 solved task with regressions", "report.regressed"),
        ("BR-VR-17 report_content_hash wrong", "report.hash"),
        ("BR-VR-16 ac12_outcome pass while a row fails", "report.thresholds.ac12"),
        ("BR-VR-16 threshold row differs from the DR-LDS-O15 table", "report.thresholds.table"),
        ("BR-VR-16 row value differs from the candidate arm value", "report.thresholds.value"),
        ("BR-VR-16 null threshold row value rejected in a two-arm report", "report.thresholds.null_value"),
        ("BR-VR-16 row outcome flipped", "report.thresholds.outcome"),
        ("BR-VR-16 thresholds state not fixed", "report.thresholds.state"),
        ("BR-VR-12 report run seed not in the seed manifest", "report.seeds"),
        ("BR-VR-19 solved_counts wrong", "report.solved_counts"),
        ("BR-VR-18 wall-clock member outside measured", "report.wallclock"),
        ("BR-VR-09 strata_counts wrong", "corpus.strata_counts"),
        ("BR-VR-09 corpus tasks unsorted", "corpus.unsorted"),
        ("BR-VR-22 model transcript_sha256 tampered", "model.transcript_hash"),
        ("BR-VR-22 model transcript entry dropped", "model.transcript_drop"),
        ("BR-VR-22 model transcript entry reordered", "model.transcript_reorder"),
        ("BR-VR-23 model threshold row value differs from the model arm value", "model.thresholds.value"),
        ("BR-VR-23 model threshold row evaluated on the cold arm value", "model.thresholds.cold_value"),
        ("BR-VR-23 model threshold row outcome flipped", "model.thresholds.outcome"),
        ("BR-VR-24 model report content hash wrong", "model.hash"),
        ("BR-VR-21 model arm definition changed", "model.arm_definition"),
        ("BR-VR-25 model solved_counts wrong", "model.solved_counts"),
    ]

    def semantic_mutation(fixtures_map, key):
        mut_f = copy.deepcopy(fixtures_map)
        if key.startswith("model."):
            report_model = mut_f["report.template.model.json"]
            if key == "model.transcript_hash":
                report_model["model_run"]["transcript_sha256"] = "0" * 64
            elif key == "model.transcript_drop":
                report_model["model_run"]["transcript"].pop()
            elif key == "model.transcript_reorder":
                entries = report_model["model_run"]["transcript"]
                entries[0], entries[1] = entries[1], entries[0]
            elif key == "model.thresholds.value":
                report_model["thresholds"]["rows"][0]["value"] = 0.5
            elif key == "model.thresholds.cold_value":
                candidate = next(a for a in report_model["arms"] if a["arm_id"] == "cold_start_arm")
                report_model["thresholds"]["rows"][1]["value"] = candidate["metrics"]["first_pass_verification_success"]["aggregate"]["value"]
            elif key == "model.thresholds.outcome":
                report_model["thresholds"]["rows"][0]["outcome"] = "fail" if report_model["thresholds"]["rows"][0]["outcome"] == "pass" else "pass"
            elif key == "model.hash":
                report_model["report_content_hash"]["digest"] = "0" * 64
            elif key == "model.arm_definition":
                report_model["arms"][2]["arm_definition"]["diagnostics_available_for_repair"] = False
            elif key == "model.solved_counts":
                report_model["summary"]["solved_counts"]["model_runner_arm"] = 3
            return mut_f
        out = mut_f["report.template.fixed.json"]
        if key == "report.corpus_sha256":
            out["corpus_sha256"] = "0" * 64
        elif key == "report.seed_manifest_sha256":
            out["seed_manifest_sha256"] = "0" * 64
        elif key == "corpus.task_sha256":
            mut_f["corpus.v0.0.1.json"]["tasks"][0]["task_sha256"] = "0" * 64
        elif key == "report.swap_rows":
            rows = out["arms"][0]["tasks"]
            rows[0], rows[1] = rows[1], rows[0]
        elif key == "report.aggregate":
            out["arms"][0]["metrics"]["generation_tokens"]["aggregate"]["value"] = 1.0
            out["arms"][0]["metrics"]["generation_tokens"]["aggregate"]["numerator"] = 4
        elif key == "report.regressed":
            row = out["arms"][0]["tasks"][0]
            row["regressed_checks"] = 1
            row["regression_rate"] = {"numerator": 1, "denominator": row["baseline_checks"], "value": round6(1, row["baseline_checks"])}
        elif key == "report.hash":
            out["report_content_hash"]["digest"] = "0" * 64
        elif key == "report.thresholds.ac12":
            out["thresholds"]["ac12_outcome"] = "pass" if out["thresholds"]["ac12_outcome"] == "fail" else "fail"
        elif key == "report.thresholds.table":
            out["thresholds"]["rows"][0]["threshold"] = 0.5
        elif key == "report.thresholds.value":
            out["thresholds"]["rows"][0]["value"] = 1.0
        elif key == "report.thresholds.null_value":
            out["thresholds"]["rows"][0]["value"] = None
            out["thresholds"]["rows"][0]["outcome"] = "fail"
        elif key == "report.thresholds.outcome":
            row = out["thresholds"]["rows"][0]
            row["outcome"] = "fail" if row["outcome"] == "pass" else "pass"
        elif key == "report.thresholds.state":
            out["thresholds"]["threshold_state"] = "open_report_only"
        elif key == "report.seeds":
            out["seeds"] = [65535]
        elif key == "report.solved_counts":
            out["summary"]["solved_counts"]["cold_start_arm"] = 4
        elif key == "report.wallclock":
            out["arms"][0]["tasks"][0]["build_time_ms"] = 5
            out["arms"][0]["tasks"][0]["measured"].pop("build_time_ms")
        elif key == "corpus.strata_counts":
            mut_f["corpus.v0.0.1.json"]["strata_counts"]["unit_level"] = 2
        elif key == "corpus.unsorted":
            tasks = mut_f["corpus.v0.0.1.json"]["tasks"]
            tasks[0], tasks[1] = tasks[1], tasks[0]
        return mut_f

    return schema_probes, semantic_probes, semantic_mutation


def canonicalization_probes(fixtures):
    """BR-VR-17 serializer vectors, the template digest pin and superseded digest."""
    report = fixtures["report.template.fixed.json"]
    results = []
    for value, expected in ES6_NUMBER_VECTORS:
        results.append(
            (
                "BR-VR-17 ES6 number %r serializes as %s" % (value, expected),
                es6_number(value) == expected,
            )
        )
    results.append(
        (
            "BR-VR-17 JCS sorts keys and serializes ES6 numbers",
            rfc8785({"b": 1.0, "a": [0.0, 1.0, 1e-7]}) == '{"a":[0,1,1e-7],"b":1}',
        )
    )
    results.append(
        (
            "BR-VR-17 exponent number 1e-7 keeps the RFC 8785 form in the canonical bytes",
            jcs({"x": 1e-7}) == b'{"x":1e-7}',
        )
    )
    results.append(
        (
            "BR-VR-17 exponent number 1e-7 does not take the Python json.dumps form 1e-07",
            jcs({"x": 1e-7}) != json.dumps({"x": 1e-7}, separators=(",", ":")).encode("utf-8"),
        )
    )
    digest = sha_hex(jcs(report_hash_body(report)))
    results.append(
        (
            "BR-VR-17 template digest equals the pinned independent RFC 8785 digest",
            digest == TEMPLATE_REPORT_DIGEST,
        )
    )
    model_report = fixtures["report.template.model.json"]
    model_digest = sha_hex(jcs(report_hash_body(model_report)))
    results.append(
        (
            "BR-VR-24 model template digest equals the pinned independent RFC 8785 digest",
            model_digest == MODEL_TEMPLATE_DIGEST,
        )
    )
    results.append(
        (
            "BR-VR-24 model template fixture records the pinned RFC 8785 digest",
            model_report["report_content_hash"]["digest"] == MODEL_TEMPLATE_DIGEST,
        )
    )
    results.append(
        (
            "BR-VR-22 model template transcript_sha256 equals sha256(JCS(transcript))",
            model_report["model_run"]["transcript_sha256"]
            == sha_hex(jcs(model_report["model_run"]["transcript"])),
        )
    )
    results.append(
        (
            "BR-VR-17 template fixture records the pinned RFC 8785 digest",
            report["report_content_hash"]["digest"] == TEMPLATE_REPORT_DIGEST,
        )
    )
    results.append(
        (
            "BR-VR-17 template fixture does not record the superseded json.dumps digest",
            report["report_content_hash"]["digest"] != SUPERSEDED_TEMPLATE_DIGEST,
        )
    )
    results.append(
        (
            "BR-VR-17 template digest differs from the superseded json.dumps digest",
            digest != SUPERSEDED_TEMPLATE_DIGEST,
        )
    )
    stale = copy.deepcopy(report)
    stale["report_content_hash"]["digest"] = SUPERSEDED_TEMPLATE_DIGEST
    stale_fixtures = dict(fixtures)
    stale_fixtures["report.template.fixed.json"] = stale
    results.append(
        (
            "BR-VR-17 report recording the superseded json.dumps digest is rejected",
            any(
                "BR-VR-17" in failure
                for failure in semantic_checks(stale_fixtures)
            ),
        )
    )
    return results


def run(verbose=False):
    validator, schema = get_validator()
    failures = []
    checks = 0

    fixtures = {name: load_json(os.path.join(FIXTURE_DIR, name)) for name in FIXTURES}
    for name, record in sorted(fixtures.items()):
        checks += 1
        if not is_valid(validator, record):
            errors = sorted(validator.iter_errors(record), key=lambda e: list(e.path))
            failures.append(f"fixture {name} does not validate: {errors[0].message}")
        if verbose:
            print(f"PASS fixture {name}" if is_valid(validator, record) else f"FAIL fixture {name}")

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
            errors = sorted(validator.iter_errors(block), key=lambda e: list(e.path))
            failures.append(f"md block {index} does not validate: {errors[0].message}")
        elif key not in fixture_values:
            failures.append(f"md block {index} has no equal fixture record")
        else:
            seen_blocks.add(key)
    checks += 1
    missing = fixture_values - seen_blocks
    if missing:
        failures.append(f"{len(missing)} fixture record(s) do not appear in the md examples")

    for label, record, expected in negative_probes(validator, fixtures)[0]:
        checks += 1
        actual = is_valid(validator, record)
        if actual != expected:
            failures.append(f"probe failed: {label} (expected valid={expected}, got {actual})")
        if verbose:
            print(f"{'PASS' if actual == expected else 'FAIL'} probe: {label}")

    for label, ok in canonicalization_probes(fixtures):
        checks += 1
        if not ok:
            failures.append(f"canonicalization probe failed: {label}")
        if verbose:
            print(f"{'PASS' if ok else 'FAIL'} canonicalization probe: {label}")

    semantic_probes = negative_probes(validator, fixtures)[1]
    semantic_mutation = negative_probes(validator, fixtures)[2]
    baseline = semantic_checks(fixtures)
    checks += 1
    if baseline:
        failures.append("semantic checks fail on the fixtures: " + baseline[0])
    elif verbose:
        print(f"PASS semantic checks on the fixtures ({len(semantic_probes) + 12} rules)")
    for label, key in semantic_probes:
        checks += 1
        mutated = semantic_mutation(fixtures, key)
        result = semantic_checks(mutated)
        if not result:
            failures.append(f"semantic probe failed: {label} was not rejected")
        if verbose:
            print(f"{'PASS' if result else 'FAIL'} semantic probe: {label}")

    for failure in failures:
        print(f"FAIL {failure}")
    print(f"SUMMARY: {checks - len(failures)}/{checks} checks passed, {len(failures)} failed")
    return 1 if failures else 0


def main():
    parser = argparse.ArgumentParser(description="Check THEMIS-BENCH-001 schema, fixtures, semantics and probes.")
    parser.add_argument("--self-test", action="store_true", help="Run the probes and print each result.")
    args = parser.parse_args()
    return run(verbose=args.self_test)


if __name__ == "__main__":
    sys.exit(main())
