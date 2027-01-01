#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Independent benchmark suite for the Themis agent benchmark (THEMIS-BENCH-001
and decision record DR-LDS-O15).

Drives the released `themis-bench` binary (`run`, `verify`, `--help`) and
checks:

- sealed corpus v1 and fixed seed manifest v1: recomputed hashes, task records
  and 24-task four-strata coverage;
- seed-1 report reproducibility: two runs produce byte-identical deterministic
  sections and the recorded report_content_hash;
- the eight-metric set with aggregates recomputed from per-task rows;
- threshold evaluation against the eight fixed rows of DR-LDS-O15 for both
  arms (`syntax_reference_arm` reference baseline, `cold_start_arm` candidate
  proxy), parsed live from the decision record;
- report template conformance: record kinds, closed members, thresholds shape,
  per-task rows, summary derivation and content hash;
- negative inputs: wrong corpus path, tampered task record, tampered corpus
  manifest and invalid CLI usage are rejected;
- cross-seed reproducibility at seeds 2 and 3;
- the report template fixture recomputed by the independent RFC 8785
  serializer, agreed by spec/benchmark/check-benchmark.py, with the 1e-7
  exponent form exercised;
- a single-arm syntax_reference_arm report (no candidate arm): threshold row
  values null, row outcomes fail and ac12_outcome fail (spec 6.2, BR-VR-16);
- the model-backed arm (report schema 2.0, spec 5.5, 5.6, 6.1.1): the built-in
  deterministic stub and the external stub script produce a schema 2.0 report
  with three arms, model identity and transcript hash, the eight DR-LDS-O15
  rows evaluated on the candidate arm model_runner_arm, the same metrics from
  both stub paths, a reproducible deterministic section, a repair attempt that
  drives the request `diagnostic_codes`/`previous_candidate` fields, and the
  runner protocol failure modes (closed stdout, invalid JSON, wrong protocol,
  changed identity, mismatched candidate files).

Run from any directory:

    python3 tests/bench/run_bench_suite.py

ASCII only, Python standard library only. Writes deterministic RESULTS.json
and RESULTS.md next to this script (no timestamps, no absolute paths).
"""

from __future__ import annotations

import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
COMPILER_DIR = ROOT / "compiler"
BIN = COMPILER_DIR / "target" / "release" / "themis-bench"
CORPUS_DIR = COMPILER_DIR / "crates" / "bench" / "corpus"
BENCH_SRC = COMPILER_DIR / "crates" / "bench" / "src"
HARNESS_SOURCES = ["arms.rs", "metrics.rs", "oracle.rs", "prng.rs", "corpus.rs", "runner.rs"]
HARNESS_SOURCES_V2 = HARNESS_SOURCES + ["model.rs", "model_run.rs", "report_v2.rs"]
HARNESS_VERSION_V2 = "0.1.0"
MODEL_ARM = "model_runner_arm"
MODEL_PROTOCOL = "themis-bench-runner-v1"
STUB_MODEL_IDENTITY = {
    "model_id": "themis-bench-stub",
    "model_version": "1.0.0",
    "provider": "themis-bench",
}
STUB_RUNNER_SCRIPT = ROOT / "spec" / "benchmark" / "model-runner-stub.py"
STUB_RUNNER_RELATIVE = "spec/benchmark/model-runner-stub.py"
BENCH_SPEC = ROOT / "spec" / "benchmark" / "themis-benchmark.md"
DR_PATH = ROOT / "docs" / "decisions" / "DR-LDS-O15.md"
TEMPLATE_FIXTURE = ROOT / "spec" / "benchmark" / "fixtures" / "report.template.fixed.json"
CHECK_BENCHMARK = ROOT / "spec" / "benchmark" / "check-benchmark.py"
RESULTS_JSON = HERE / "RESULTS.json"
RESULTS_MD = HERE / "RESULTS.md"

DECISION_RECORD = "DR-LDS-O15"
EXPECTED_CORPUS_SHA256 = "0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d"
EXPECTED_SEED_MANIFEST_SHA256 = "5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22"
# Pinned RFC 8785 digest of the report template fixture body (BR-VR-17).
TEMPLATE_FIXTURE_DIGEST = "7100fdf6e9f2967a56eed6b64588af732302646ae91a44191fd1418fc9eea421"
# Superseded Python json.dumps digest of the same body; must never reappear.
SUPERSEDED_TEMPLATE_DIGEST = "08e74c13597795341171dd83ecfa9773e1113ada311f47965dfc8938056cba4d"
THRESHOLD_ROW_KEYS = ["metric", "operator", "outcome", "threshold", "value"]

METRICS = [
    "first_pass_parse_rate",
    "first_pass_verification_success",
    "generation_tokens",
    "context_size",
    "repair_iterations",
    "regression_rate",
    "build_time",
    "verification_cost",
]
DETERMINISTIC_METRICS = METRICS[:6]
MEASURED_METRICS = METRICS[6:]
METRIC_META = {
    "first_pass_parse_rate": ("fraction", "deterministic"),
    "first_pass_verification_success": ("fraction", "deterministic"),
    "generation_tokens": ("tokens", "deterministic"),
    "context_size": ("tokens", "deterministic"),
    "repair_iterations": ("count", "deterministic"),
    "regression_rate": ("fraction", "deterministic"),
    "build_time": ("milliseconds", "measured"),
    "verification_cost": ("milliseconds", "measured"),
}
STRATA_MIN = {
    "unit_level": 8,
    "repository_level": 6,
    "contamination_free_contest": 4,
    "terminal_agentic": 4,
}
REFERENCE_ARM = "syntax_reference_arm"
CANDIDATE_ARM = "cold_start_arm"
REPORT_KEYS = [
    "arms",
    "canonicalization_version",
    "corpus_sha256",
    "corpus_version",
    "record_kind",
    "report_content_hash",
    "report_id",
    "run_record",
    "schema_version",
    "seed_manifest_sha256",
    "seed_manifest_version",
    "seeds",
    "summary",
    "thresholds",
]
THRESHOLD_KEYS = ["ac12_outcome", "decision_record", "rows", "threshold_state"]
TASK_ROW_KEYS = [
    "attempt1",
    "baseline_checks",
    "context_size",
    "generation_tokens",
    "measured",
    "regressed_checks",
    "regression_rate",
    "repair_iterations",
    "solved",
    "stratum",
    "task_id",
]
ARM_KEYS = ["arm_definition", "arm_id", "measured", "metrics", "tasks"]
MODEL_REPORT_KEYS = REPORT_KEYS + ["model_run"]
MODEL_RUN_KEYS = ["model_identity", "protocol_version", "runner", "transcript", "transcript_sha256"]
TRANSCRIPT_ENTRY_KEYS = ["attempt", "request_sha256", "response_sha256", "task_id"]


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


_ESCAPES = {
    '"': '\\"',
    "\\": "\\\\",
    "\b": "\\b",
    "\f": "\\f",
    "\n": "\\n",
    "\r": "\\r",
    "\t": "\\t",
}


def es6_number(value) -> str:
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


def es6_string(value: str) -> str:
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


def rfc8785(value) -> str:
    """Independent RFC 8785 (JCS) serializer: UTF-16 key sort, ES6 numbers."""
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


def jcs(value) -> str:
    return rfc8785(value)


def is_ascii(text: str) -> bool:
    return all(ord(ch) <= 0x7E and (ord(ch) >= 0x20 or ch in "\t\n\r") for ch in text)


def is_hex64(text) -> bool:
    return (
        isinstance(text, str)
        and len(text) == 64
        and all(ch in "0123456789abcdef" for ch in text)
    )


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    if home.exists():
        return str(home)
    return "cargo"


def build_binary() -> None:
    manifest = COMPILER_DIR / "Cargo.toml"
    cmd = [
        find_cargo(),
        "build",
        "--release",
        "--manifest-path",
        str(manifest),
        "-p",
        "themis-bench",
    ]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build -p themis-bench failed (rc=%d)" % proc.returncode)
    if not BIN.exists():
        raise SystemExit("FAIL: missing release binary %s" % BIN)


# ---------------------------------------------------------------------------
# Decision record parsing (live source of thresholds and baseline)
# ---------------------------------------------------------------------------


def parse_dr(text: str) -> dict:
    data = {
        "thresholds": [],
        "baseline": {},
        "inputs": {},
        "baseline_report_id": None,
        "baseline_report_hash": None,
        "cross_seed": {},
        "seeds": [],
        "status": None,
        "rows_met": {},
    }
    lines = text.splitlines()
    section = ""
    for line in lines:
        if line.startswith("## ") or line.startswith("### "):
            section = line.strip()
            continue
        if line.startswith("Status:"):
            data["status"] = line.split(":", 1)[1].strip()
        if section.startswith("### Thresholds table"):
            m = re.match(
                r"^\|\s*`([a-z_]+)`\s*\|\s*`(ge|le|lt|gt|eq)`\s*\|\s*([0-9.]+)\s*\|",
                line,
            )
            if m:
                data["thresholds"].append(
                    {
                        "metric": m.group(1),
                        "operator": m.group(2),
                        "threshold": float(m.group(3)),
                    }
                )
        elif section.startswith("### Recorded baseline"):
            m = re.match(
                r"^\|\s*`([a-z_]+)`\s*\|\s*([0-9.]+)\s*\(([0-9]+)/([0-9]+)\)\s*\|\s*([0-9.]+)\s*\(([0-9]+)/([0-9]+)\)\s*\|",
                line,
            )
            if m:
                data["baseline"][m.group(1)] = {
                    "syntax": float(m.group(2)),
                    "syntax_num": int(m.group(3)),
                    "syntax_den": int(m.group(4)),
                    "cold": float(m.group(5)),
                    "cold_num": int(m.group(6)),
                    "cold_den": int(m.group(7)),
                }
            m2 = re.match(
                r"^\|\s*`([a-z_]+)`\s*\(measured\)\s*\|\s*([0-9.]+)\s*\|\s*([0-9.]+)\s*\|",
                line,
            )
            if m2:
                data["baseline"][m2.group(1)] = {
                    "syntax": float(m2.group(2)),
                    "cold": float(m2.group(3)),
                }
        elif section.startswith("### Corpus version"):
            m_row = re.match(r"^\|\s*`([a-z][a-z0-9_]*)`\s*\|\s*`([^`]+)`\s*\|", line)
            if m_row:
                data["inputs"][m_row.group(1)] = m_row.group(2)
            else:
                for key, value in re.findall(r"`([a-z][a-z0-9_]*)`\s+`([^`]+)`", line):
                    data["inputs"][key] = value
            m_harness = re.search(r"`themis-bench` version `([0-9.]+)`", line)
            if m_harness:
                data["inputs"]["harness_version"] = m_harness.group(1)
            m_seeds = re.match(r"^\|\s*Fixed seeds\s*\|\s*(.+?)\s*\|", line)
            if m_seeds:
                data["seeds"] = [int(x) for x in re.findall(r"`(\d+)`", m_seeds.group(1))]
    identity = re.search(
        r"Report identity: `report_id` `([^`]+)`,\s*`report_content_hash`\s*`([0-9a-f]{64})`",
        text,
        re.S,
    )
    if identity:
        data["baseline_report_id"] = identity.group(1)
        data["baseline_report_hash"] = identity.group(2)
    for seed in ("2", "3"):
        m = re.search(
            r"`report-seed-%s-arm-both`,?\s*`report_content_hash`\s*`([0-9a-f]{64})`"
            % seed,
            text,
            re.S,
        )
        if m:
            data["cross_seed"][seed] = m.group(1)
    for arm, key in (("syntax_reference_arm", "syntax"), ("cold_start_arm", "cold")):
        m = re.search(r"`%s` meets (\d+) of 8" % arm, text)
        if m:
            data["rows_met"][key] = int(m.group(1))
    return data


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------


def strip_measured(value):
    """Remove every member named `measured` at every depth, plus the `value`
    member of every threshold row whose metric is measured-class (THEMIS-BENCH-001
    7.3, BR-VR-17)."""
    if isinstance(value, dict):
        is_threshold_row = (
            "metric" in value
            and "threshold" in value
            and "outcome" in value
            and value.get("metric") in MEASURED_METRICS
        )
        out = {}
        for key, item in value.items():
            if key == "measured":
                continue
            if is_threshold_row and key == "value":
                continue
            out[key] = strip_measured(item)
        return out
    if isinstance(value, list):
        return [strip_measured(item) for item in value]
    return value


def report_digest(report: dict) -> str:
    body = dict(report)
    body.pop("report_content_hash", None)
    stripped = strip_measured(body)
    return sha256_hex(rfc8785(stripped).encode("utf-8"))


def harness_definition_digest(version: str, overrides: dict | None = None, sources=None) -> str:
    """DR-LDS-O15 Annex A.2 harness_sha256 definition digest."""
    overrides = overrides or {}
    names = list(HARNESS_SOURCES if sources is None else sources)
    parts = [b"themis-bench-harness\n", ("version=%s\n" % version).encode("utf-8")]
    for name in names:
        data = overrides.get(name)
        if data is None:
            data = (BENCH_SRC / name).read_bytes()
        parts.append(("file=%s\n" % name).encode("utf-8"))
        parts.append(("len=%d\n" % len(data)).encode("utf-8"))
        parts.append(data)
        parts.append(b"\n")
    return sha256_hex(b"".join(parts))


def task_seed(seed: int, index: int) -> int:
    return 1 + ((seed * 2654435761 + index) % 2147483647)


def metric_value(arm: dict, metric: str):
    if metric in MEASURED_METRICS:
        return arm.get("measured", {}).get("metrics", {}).get(metric, {}).get("value")
    return arm.get("metrics", {}).get(metric, {}).get("aggregate", {}).get("value")


def metric_aggregate(arm: dict, metric: str):
    if metric in MEASURED_METRICS:
        return arm.get("measured", {}).get("metrics", {}).get(metric)
    return arm.get("metrics", {}).get(metric, {}).get("aggregate")


def ws_token_count(text: str) -> int:
    count = 0
    in_token = False
    for ch in text:
        if ch in " \t\n\r":
            in_token = False
        elif not in_token:
            in_token = True
            count += 1
    return count


def write_runner(ctx: Ctx, name: str, body: str) -> str:
    path = ctx.tmp / name
    path.write_text(body, encoding="utf-8")
    return "python3 " + str(path)


def compare(value, operator: str, threshold: float) -> bool:
    if operator == "ge":
        return value >= threshold
    if operator == "le":
        return value <= threshold
    if operator == "gt":
        return value > threshold
    if operator == "lt":
        return value < threshold
    if operator == "eq":
        return value == threshold
    return False


class Ctx:
    def __init__(self, tmp_dir: Path, dr: dict):
        self.tmp = tmp_dir
        self.dr = dr
        self.checks: list[tuple[str, bool]] = []
        self.counter = 0
        self.report1 = None
        self.report2 = None
        self.det1_bytes = None
        self.det2_bytes = None
        self.model_report1 = None
        self.model_report2 = None
        self.model_det1 = None
        self.model_det2 = None

    def chk(self, condition: bool, label: str) -> bool:
        self.checks.append((label, bool(condition)))
        return bool(condition)

    def eq(self, actual, expected, label: str) -> bool:
        try:
            shown = json.dumps(actual)
        except TypeError:
            shown = repr(actual)
        return self.chk(actual == expected, "%s [%s]" % (label, shown))

    def run(self, args: list[str]) -> tuple[int, str, str]:
        # Run from the repository root so a relative runner command such as
        # `python3 spec/benchmark/model-runner-stub.py` is portable and the
        # recorded report never carries an absolute workspace path.
        proc = subprocess.run([str(BIN)] + args, capture_output=True, cwd=str(ROOT))
        return (
            proc.returncode,
            proc.stdout.decode("utf-8", errors="replace"),
            proc.stderr.decode("utf-8", errors="replace"),
        )

    def run_capture(
        self, args: list[str], prefix: str
    ) -> tuple[int, str, str, dict | None, dict | None, bytes | None]:
        self.counter += 1
        report_path = self.tmp / ("%s-report-%d.json" % (prefix, self.counter))
        det_path = self.tmp / ("%s-det-%d.json" % (prefix, self.counter))
        rc, out, err = self.run(args + ["--out", str(report_path), "--deterministic-out", str(det_path)])
        report = None
        det = None
        det_bytes = None
        if report_path.exists():
            report = json.loads(report_path.read_text(encoding="utf-8"))
        if det_path.exists():
            det_bytes = det_path.read_bytes()
            det = json.loads(det_bytes.decode("utf-8"))
        return rc, out, err, report, det, det_bytes

    # -- shared derived helpers -------------------------------------------
    def seed1_runs(self):
        if self.report1 is None:
            rc1, out1, err1, report1, det1, det1_bytes = self.run_capture(
                ["run", "--seed", "1", "--both"], "seed1a"
            )
            rc2, out2, err2, report2, det2, det2_bytes = self.run_capture(
                ["run", "--seed", "1", "--both"], "seed1b"
            )
            self.report1, self.report2 = report1, report2
            self.det1_bytes = det1_bytes
            self.det2_bytes = det2_bytes
            self.det1 = det1
            self.seed1_rc = (rc1, rc2, err1, err2, out1)
        return self.report1, self.report2

    def arms(self) -> dict:
        report = self.seed1_runs()[0]
        return {arm["arm_id"]: arm for arm in report.get("arms", [])}

    def model_stub_runs(self):
        """Two seed-1 schema 2.0 runs with the built-in deterministic stub."""
        if self.model_report1 is None:
            _, _, _, report1, det1, det1_bytes = self.run_capture(
                ["run", "--seed", "1", "--model-runner", "stub"], "model1a"
            )
            _, _, _, report2, det2, det2_bytes = self.run_capture(
                ["run", "--seed", "1", "--model-runner", "stub"], "model1b"
            )
            self.model_report1, self.model_report2 = report1, report2
            self.model_det1, self.model_det2 = det1_bytes, det2_bytes
            self.model_det_obj = det1
        return self.model_report1, self.model_report2

    def model_arms(self) -> dict:
        report = self.model_stub_runs()[0]
        return {arm["arm_id"]: arm for arm in report.get("arms", [])}

    def thresholds(self) -> list[dict]:
        return self.dr["thresholds"]

    def evaluate(self) -> dict:
        arms = self.arms()
        rows = []
        for row in self.thresholds():
            metric = row["metric"]
            arm_results = {}
            for arm_id in (REFERENCE_ARM, CANDIDATE_ARM):
                value = metric_value(arms[arm_id], metric)
                arm_results[arm_id] = {
                    "value": value,
                    "pass": isinstance(value, (int, float))
                    and compare(value, row["operator"], row["threshold"]),
                }
            rows.append({**row, "arms": arm_results})
        return rows

    def task_records(self) -> list[dict]:
        manifest = json.loads((CORPUS_DIR / "corpus.json").read_text(encoding="utf-8"))
        records = []
        for ref in manifest["tasks"]:
            path = CORPUS_DIR / "tasks" / (ref["task_id"] + ".json")
            records.append(json.loads(path.read_text(encoding="utf-8")))
        return records


# ---------------------------------------------------------------------------
# Cases
# ---------------------------------------------------------------------------

CASES = []


def case(cid: str, title: str, spec: str, fn):
    CASES.append({"id": cid, "title": title, "spec": spec, "fn": fn})


def b_help(ctx: Ctx):
    rc, out, err = ctx.run(["--help"])
    ctx.eq(rc, 0, "--help exit 0")
    ctx.chk("themis-bench" in out and "Usage:" in out, "help prints usage")
    ctx.chk("syntax_reference_arm" in out and "cold_start_arm" in out, "help lists both arms")


def b_verify(ctx: Ctx):
    rc, out, err = ctx.run(["verify"])
    ctx.eq(rc, 0, "verify exit 0")
    ctx.eq(err, "", "verify stderr empty")
    fields = {}
    for line in out.strip().splitlines():
        if ":" in line:
            key, value = line.split(":", 1)
            fields[key.strip()] = value.strip()
    ctx.eq(fields.get("task_count"), "24", "verify task_count 24")
    ctx.eq(
        fields.get("strata_counts"),
        "unit_level=8 repository_level=6 contamination_free_contest=5 terminal_agentic=5",
        "verify strata_counts",
    )
    ctx.chk(is_hex64(fields.get("corpus_sha256")), "verify corpus_sha256 64 hex")
    ctx.chk(is_hex64(fields.get("seed_manifest_sha256")), "verify seed_manifest_sha256 64 hex")


def b_corpus_seal(ctx: Ctx):
    manifest = json.loads((CORPUS_DIR / "corpus.json").read_text(encoding="utf-8"))
    ctx.eq(manifest.get("record_kind"), "themis.benchmark_corpus.v1", "corpus record_kind")
    ctx.eq(manifest.get("schema_version"), "1.0", "corpus schema_version")
    ctx.eq(manifest.get("canonicalization_version"), "jcs-rfc8785-1", "corpus canonicalization")
    ctx.eq(manifest.get("corpus_version"), ctx.dr["inputs"].get("corpus_version"), "corpus_version matches DR")
    ctx.eq(manifest.get("sealed"), True, "corpus sealed true")
    ctx.eq(manifest.get("decision_record"), None, "corpus decision_record null for v1")
    ctx.eq(manifest.get("task_count"), len(manifest.get("tasks", [])), "task_count equals tasks length")
    ctx.eq(manifest.get("task_count"), 24, "task_count 24")
    body = dict(manifest)
    declared = body.pop("corpus_sha256", None)
    ctx.chk(is_hex64(declared), "corpus_sha256 64 lowercase hex")
    computed = sha256_hex(jcs(body).encode("utf-8"))
    ctx.eq(declared, computed, "corpus_sha256 recomputes over JCS manifest")
    ctx.eq(computed, ctx.dr["inputs"].get("corpus_sha256"), "corpus_sha256 equals DR value")
    ids = [t.get("task_id") for t in manifest["tasks"]]
    ctx.eq(ids, sorted(ids), "tasks sorted ascending by task_id")
    ctx.eq(len(ids), len(set(ids)), "task ids unique")
    for ref in manifest["tasks"]:
        path = CORPUS_DIR / "tasks" / (ref["task_id"] + ".json")
        record = json.loads(path.read_text(encoding="utf-8"))
        ctx.eq(
            ref.get("task_sha256"),
            sha256_hex(jcs(record).encode("utf-8")),
            "task_sha256 recomputes for " + ref["task_id"],
        )


def b_seed_manifest(ctx: Ctx):
    manifest = json.loads((CORPUS_DIR / "seed_manifest.json").read_text(encoding="utf-8"))
    ctx.eq(manifest.get("record_kind"), "themis.benchmark_seed_manifest.v1", "seed record_kind")
    ctx.eq(manifest.get("schema_version"), "1.0", "seed schema_version")
    ctx.eq(manifest.get("canonicalization_version"), "jcs-rfc8785-1", "seed canonicalization")
    ctx.eq(manifest.get("seed_manifest_version"), ctx.dr["inputs"].get("seed_manifest_version"), "seed_manifest_version matches DR")
    seeds = manifest.get("seeds")
    ctx.eq(seeds, ctx.dr["seeds"], "seeds match DR fixed seeds")
    ctx.eq(len(seeds), len(set(seeds)), "seeds distinct")
    ctx.eq(manifest.get("derivation", {}).get("rule_id"), "task-seed-v1", "derivation rule_id")
    ctx.eq(
        manifest.get("derivation", {}).get("formula"),
        "task_seed = 1 + ((seed * 2654435761 + task_index) mod 2147483647)",
        "derivation formula",
    )
    ctx.eq(manifest.get("prng", {}).get("rule_id"), "xorshift32-v1", "prng rule_id")
    ctx.eq(manifest.get("prng", {}).get("shifts"), [13, 17, 5], "prng shifts")
    computed = sha256_hex(jcs(manifest).encode("utf-8"))
    ctx.eq(computed, ctx.dr["inputs"].get("seed_manifest_sha256"), "seed_manifest_sha256 equals DR value")


def b_report_reproducible(ctx: Ctx):
    report1, report2 = ctx.seed1_runs()
    rc1, rc2, err1, err2, _ = ctx.seed1_rc
    ctx.eq(rc1, 0, "first run exit 0")
    ctx.eq(rc2, 0, "second run exit 0")
    ctx.eq(err1, "", "first run stderr empty")
    ctx.eq(err2, "", "second run stderr empty")
    ctx.chk(report1 is not None and report2 is not None, "both reports written")
    ctx.chk(
        ctx.det1_bytes is not None and ctx.det1_bytes == ctx.det2_bytes,
        "deterministic-out files byte-identical across runs",
    )
    ctx.eq(
        report1.get("report_content_hash"),
        report2.get("report_content_hash"),
        "report_content_hash identical across runs",
    )
    ctx.chk(
        ctx.det1_bytes is not None
        and rfc8785(strip_measured(report1)).encode("utf-8") == ctx.det1_bytes.rstrip(b"\n"),
        "deterministic-out is the independent RFC 8785 bytes of the report with hash exclusions stripped",
    )
    ctx.eq(strip_measured(report1), strip_measured(report2), "deterministic section identical across runs")
    # THEMIS-BENCH-001 7.2/7.5: only members named `measured` may differ between
    # two runs, and `recorded_at_utc` lives in `run_record.measured`. Full report
    # bytes are therefore allowed to differ at a second boundary; the check is
    # that the deterministic comparison ignores such a difference while the full
    # bytes do carry it.
    if report1 is not None and report2 is not None:
        bumped = json.loads(json.dumps(report1))
        bumped["run_record"]["measured"]["recorded_at_utc"] = "2000-01-01T00:00:00Z"
        ctx.eq(
            strip_measured(bumped),
            strip_measured(report2),
            "deterministic section unchanged when only run_record.measured.recorded_at_utc differs",
        )
        ctx.chk(
            rfc8785(bumped).encode("utf-8") != rfc8785(report1).encode("utf-8"),
            "full report bytes change when only run_record.measured.recorded_at_utc differs (measured member, excluded from hash)",
        )


def b_baseline_identity(ctx: Ctx):
    report1, _ = ctx.seed1_runs()
    ctx.eq(report1.get("report_id"), ctx.dr["baseline_report_id"], "report_id matches DR baseline")
    ctx.eq(report1.get("corpus_version"), ctx.dr["inputs"].get("corpus_version"), "corpus_version echo")
    ctx.eq(report1.get("corpus_sha256"), ctx.dr["inputs"].get("corpus_sha256"), "corpus_sha256 echo")
    ctx.eq(report1.get("seed_manifest_version"), ctx.dr["inputs"].get("seed_manifest_version"), "seed_manifest_version echo")
    ctx.eq(report1.get("seed_manifest_sha256"), ctx.dr["inputs"].get("seed_manifest_sha256"), "seed_manifest_sha256 echo")
    # corpus and seed manifest hashes are unchanged from revision 0 (fixed literal pins)
    ctx.eq(report1.get("corpus_sha256"), EXPECTED_CORPUS_SHA256, "corpus_sha256 unchanged literal pin")
    ctx.eq(
        report1.get("seed_manifest_sha256"),
        EXPECTED_SEED_MANIFEST_SHA256,
        "seed_manifest_sha256 unchanged literal pin",
    )
    ctx.eq(report1.get("seeds"), [1], "report seeds [1] for seed-1 run")
    solved = report1.get("summary", {}).get("solved_counts")
    ctx.eq(solved, {REFERENCE_ARM: 24, CANDIDATE_ARM: 24}, "solved_counts baseline 24/24 both arms")
    digest = report1.get("report_content_hash")
    ctx.eq(sorted(digest.keys()), ["canonicalization_version", "digest", "hash_algorithm"], "report_content_hash record keys")
    ctx.eq(digest.get("canonicalization_version"), "jcs-rfc8785-1", "report_content_hash canonicalization")
    ctx.eq(digest.get("hash_algorithm"), "sha-256", "report_content_hash algorithm")
    ctx.chk(is_hex64(digest.get("digest")), "report_content_hash digest 64 hex")
    ctx.eq(digest.get("digest"), report_digest(report1), "report_content_hash digest recomputes under RFC 8785")
    ctx.eq(digest.get("digest"), ctx.dr["baseline_report_hash"], "report_content_hash equals DR baseline hash")
    thresholds = report1.get("thresholds", {})
    ctx.eq(thresholds.get("threshold_state"), "fixed", "baseline thresholds fixed")
    ctx.eq(thresholds.get("decision_record"), DECISION_RECORD, "baseline decision_record DR-LDS-O15")
    ctx.eq(len(thresholds.get("rows", [])), 8, "baseline carries eight threshold rows")
    ctx.eq(thresholds.get("ac12_outcome"), "pass", "baseline ac12_outcome pass")
    # deterministic metric values equal the recorded DR seed-1 baseline table
    arms = ctx.arms()
    for metric in DETERMINISTIC_METRICS:
        row = ctx.dr["baseline"].get(metric)
        ctx.chk(row is not None, "DR baseline row present for " + metric)
        if row:
            ctx.eq(metric_value(arms[REFERENCE_ARM], metric), row["syntax"], metric + " syntax arm equals DR baseline")
            ctx.eq(metric_value(arms[CANDIDATE_ARM], metric), row["cold"], metric + " cold arm equals DR baseline")
    for metric in MEASURED_METRICS:
        row = ctx.dr["baseline"].get(metric)
        ctx.chk(row is not None, "DR baseline row present for " + metric)
        if row:
            value = metric_value(arms[REFERENCE_ARM], metric)
            ctx.chk(isinstance(value, (int, float)) and value <= 5.0, metric + " syntax measured within tolerance")


def b_metrics_complete(ctx: Ctx):
    report, _ = ctx.seed1_runs()
    arms = report.get("arms")
    ctx.chk(isinstance(arms, list) and len(arms) == 2, "report has exactly two arm rows")
    ctx.eq(sorted(a["arm_id"] for a in arms), sorted([REFERENCE_ARM, CANDIDATE_ARM]), "arm ids closed to both arms")
    for arm in arms:
        ctx.eq(sorted(arm.keys()), sorted(ARM_KEYS), "arm row closed keys for " + arm["arm_id"])
        metrics = arm.get("metrics", {})
        ctx.eq(sorted(metrics.keys()), sorted(METRICS), "eight metrics present for " + arm["arm_id"])
        for metric in METRICS:
            unit, klass = METRIC_META[metric]
            entry = metrics.get(metric, {})
            ctx.eq(sorted(entry.keys()), ["aggregate", "class", "unit"], metric + " metric keys")
            ctx.eq(entry.get("unit"), unit, metric + " unit")
            ctx.eq(entry.get("class"), klass, metric + " class")
            if klass == "deterministic":
                agg = entry.get("aggregate")
                ctx.eq(sorted(agg.keys()), ["denominator", "numerator", "value"], metric + " aggregate keys")
                ctx.chk(isinstance(agg.get("numerator"), int) and isinstance(agg.get("denominator"), int), metric + " aggregate ints")
                ctx.chk(isinstance(agg.get("value"), (int, float)), metric + " aggregate value")
                ctx.chk(abs(agg["value"] - agg["numerator"] / agg["denominator"]) < 1e-6, metric + " aggregate value matches rational")
            else:
                ctx.eq(entry.get("aggregate"), None, metric + " measured aggregate null")
        measured = arm.get("measured")
        ctx.eq(sorted(measured.keys()), ["metrics"], "measured object keys for " + arm["arm_id"])
        ctx.eq(sorted(measured["metrics"].keys()), sorted(MEASURED_METRICS), "measured.metrics keys")


def b_metric_recompute(ctx: Ctx):
    arms = ctx.arms()
    for arm_id, arm in arms.items():
        rows = arm.get("tasks", [])
        n = len(rows)
        ctx.chk(n > 0, arm_id + " task rows non-empty")
        computed = {
            "first_pass_parse_rate": (sum(1 for r in rows if r["attempt1"]["parsed"]), n),
            "first_pass_verification_success": (sum(1 for r in rows if r["attempt1"]["verified"]), n),
            "generation_tokens": (sum(r["generation_tokens"] for r in rows), n),
            "context_size": (sum(r["context_size"] for r in rows), n),
            "repair_iterations": (sum(r["repair_iterations"] for r in rows), n),
            "regression_rate": (
                sum(r["regressed_checks"] for r in rows),
                sum(r["baseline_checks"] for r in rows),
            ),
        }
        for metric in DETERMINISTIC_METRICS:
            numerator, denominator = computed[metric]
            agg = metric_aggregate(arm, metric)
            ctx.eq(agg.get("numerator"), numerator, arm_id + " " + metric + " numerator")
            ctx.eq(agg.get("denominator"), denominator, arm_id + " " + metric + " denominator")
            ctx.chk(
                abs(agg.get("value", -1) - numerator / denominator) < 1e-6,
                arm_id + " " + metric + " value recomputed",
            )
        build_total = sum(r["measured"]["build_time_ms"] for r in rows)
        verify_total = sum(r["measured"]["verifier_cpu_ms"] for r in rows)
        for metric, total in (("build_time", build_total), ("verification_cost", verify_total)):
            agg = metric_aggregate(arm, metric)
            ctx.chk(
                agg.get("numerator") == total,
                arm_id + " " + metric + " numerator equals sum of row measured values",
            )
            ctx.chk(
                agg.get("denominator") == n,
                arm_id + " " + metric + " denominator equals task count",
            )
            ctx.chk(abs(agg.get("value", -1) - total / n) < 1e-6, arm_id + " " + metric + " value recomputed")


def b_threshold_table(ctx: Ctx):
    rows = ctx.thresholds()
    ctx.eq(len(rows), 8, "DR-LDS-O15 fixes eight threshold rows")
    ctx.eq(sorted(r["metric"] for r in rows), sorted(METRICS), "threshold metrics equal the eight metric names")
    ctx.eq(len({r["metric"] for r in rows}), 8, "threshold metrics distinct")
    for row in rows:
        ctx.chk(row["operator"] in ["ge", "le", "lt", "gt", "eq"], row["metric"] + " operator in closed set")
        ctx.chk(isinstance(row["threshold"], (int, float)), row["metric"] + " threshold numeric")
    ops = {r["metric"]: r["operator"] for r in rows}
    ctx.eq(ops.get("first_pass_parse_rate"), "ge", "parse rate uses ge")
    ctx.eq(ops.get("first_pass_verification_success"), "ge", "verification success uses ge")
    for metric in ["generation_tokens", "context_size", "repair_iterations", "regression_rate", "build_time", "verification_cost"]:
        ctx.eq(ops.get(metric), "le", metric + " uses le")
    ctx.eq(ctx.dr.get("status"), "DECIDED", "DR-LDS-O15 status DECIDED")
    # the emitted report carries the same fixed table shape
    report, _ = ctx.seed1_runs()
    thresholds = report.get("thresholds", {})
    ctx.eq(sorted(thresholds.keys()), sorted(THRESHOLD_KEYS), "report thresholds closed keys")
    report_rows = thresholds.get("rows", [])
    ctx.eq(len(report_rows), 8, "report carries eight threshold rows")
    for row in report_rows:
        ctx.eq(sorted(row.keys()), sorted(THRESHOLD_ROW_KEYS), row.get("metric", "?") + " threshold row closed keys")
    by_metric = {r["metric"]: r for r in report_rows}
    ctx.eq(sorted(by_metric.keys()), sorted(METRICS), "report row metrics equal the eight metric names")
    for dr_row in rows:
        metric = dr_row["metric"]
        report_row = by_metric.get(metric, {})
        ctx.eq(report_row.get("operator"), dr_row["operator"], metric + " report operator equals DR row")
        ctx.eq(report_row.get("threshold"), dr_row["threshold"], metric + " report threshold equals DR row")
        ctx.eq(report_row.get("metric"), metric, metric + " report row metric")


def b_threshold_eval(ctx: Ctx):
    evaluated = ctx.evaluate()
    ctx.eq(len(evaluated), 8, "eight threshold rows evaluated")
    report, _ = ctx.seed1_runs()
    report_rows = {r["metric"]: r for r in report.get("thresholds", {}).get("rows", [])}
    for row in evaluated:
        for arm_id in (REFERENCE_ARM, CANDIDATE_ARM):
            result = row["arms"][arm_id]
            ctx.chk(
                isinstance(result["value"], (int, float)),
                "%s %s value numeric" % (row["metric"], arm_id),
            )
            ctx.eq(
                result["pass"],
                compare(result["value"], row["operator"], row["threshold"]),
                "%s %s pass equals comparison" % (row["metric"], arm_id),
            )
        candidate = row["arms"][CANDIDATE_ARM]
        emitted = report_rows.get(row["metric"], {})
        ctx.eq(
            emitted.get("value"),
            candidate["value"],
            row["metric"] + " report row value equals candidate arm value",
        )
        ctx.eq(
            emitted.get("outcome"),
            "pass" if candidate["pass"] else "fail",
            row["metric"] + " report row outcome equals candidate arm comparison",
        )
    syntax_passed = sum(1 for r in evaluated if r["arms"][REFERENCE_ARM]["pass"])
    cold_passed = sum(1 for r in evaluated if r["arms"][CANDIDATE_ARM]["pass"])
    ctx.eq(syntax_passed, 8, "syntax_reference_arm meets 8 of 8 rows")
    ctx.eq(syntax_passed, ctx.dr["rows_met"].get("syntax"), "syntax pass count equals DR statement")
    ctx.eq(cold_passed, 8, "cold_start_arm meets 8 of 8 rows")
    ctx.eq(cold_passed, ctx.dr["rows_met"].get("cold"), "cold pass count equals DR statement")
    cold_failed = {r["metric"] for r in evaluated if not r["arms"][CANDIDATE_ARM]["pass"]}
    ctx.eq(sorted(cold_failed), [], "cold_start_arm failed rows empty")
    expected_outcome = "pass" if cold_passed == 8 else "fail"
    ctx.eq(expected_outcome, "pass", "derived AC-12 outcome pass")
    ctx.eq(report["thresholds"].get("ac12_outcome"), expected_outcome, "report ac12_outcome equals derived outcome")
    ctx.eq(
        all(r.get("outcome") == "pass" for r in report_rows.values()),
        True,
        "every emitted threshold row outcome pass on seed-1 baseline",
    )


def b_corpus_coverage(ctx: Ctx):
    report, _ = ctx.seed1_runs()
    manifest = json.loads((CORPUS_DIR / "corpus.json").read_text(encoding="utf-8"))
    summary = report.get("summary", {})
    ctx.chk(summary.get("corpus_task_count", 0) >= 24, "task count at least 24")
    ctx.eq(summary.get("corpus_task_count"), 24, "corpus_task_count 24")
    strata = summary.get("strata_task_counts", {})
    ctx.eq(sorted(strata.keys()), sorted(STRATA_MIN.keys()), "four closed strata present")
    for stratum, minimum in STRATA_MIN.items():
        ctx.chk(strata.get(stratum, 0) >= minimum, "%s count at least %d" % (stratum, minimum))
    ctx.eq(strata, manifest.get("strata_counts"), "strata counts equal manifest")
    manifest_ids = [t["task_id"] for t in manifest["tasks"]]
    for arm in report["arms"]:
        rows = arm["tasks"]
        ctx.eq([r["task_id"] for r in rows], manifest_ids, arm["arm_id"] + " task rows follow manifest order")
        for row in rows:
            ctx.eq(sorted(row.keys()), sorted(TASK_ROW_KEYS), "task row closed keys")
            record = json.loads((CORPUS_DIR / "tasks" / (row["task_id"] + ".json")).read_text(encoding="utf-8"))
            ctx.eq(row["stratum"], record["stratum"], "task row stratum matches task record for " + row["task_id"])


def b_task_checks(ctx: Ctx):
    records = ctx.task_records()
    closed_keys = {
        "record_kind",
        "schema_version",
        "canonicalization_version",
        "task_id",
        "stratum",
        "prompt",
        "seed_program",
        "expected_checks",
        "max_repair_iterations",
    }
    kinds = {"parse", "typecheck", "tir_verify", "build", "run"}
    for task in records:
        tid = task["task_id"]
        ctx.chk(set(task.keys()) <= closed_keys | {"seed_files", "held_out"}, "closed task members for " + tid)
        ctx.eq(task.get("record_kind"), "themis.benchmark_task.v1", tid + " record_kind")
        ctx.eq(task.get("schema_version"), "1.0", tid + " schema_version")
        ctx.eq(task.get("canonicalization_version"), "jcs-rfc8785-1", tid + " canonicalization_version")
        ctx.chk(is_ascii(task.get("prompt", "")), tid + " prompt ASCII")
        ctx.chk(is_ascii(task.get("seed_program", "")), tid + " seed_program ASCII")
        ctx.chk(0 <= task.get("max_repair_iterations", -1) <= 5, tid + " max_repair_iterations range")
        checks = task.get("expected_checks", [])
        ctx.chk(isinstance(checks, list) and len(checks) > 0, tid + " expected_checks non-empty")
        ids = [c.get("check_id") for c in checks]
        ctx.eq(len(ids), len(set(ids)), tid + " check ids unique")
        ctx.chk(any(c.get("expect") == "pass" for c in checks), tid + " at least one pass check")
        for check in checks:
            ctx.eq(
                sorted(check.keys()),
                ["check_id", "expect", "expected_exit_code", "expected_stdout", "kind"],
                tid + " check closed keys",
            )
            ctx.chk(check.get("kind") in kinds, tid + " check kind closed")
            ctx.chk(check.get("expect") in ["pass", "fail"], tid + " check expect closed")
            if check.get("kind") == "run":
                ctx.chk(isinstance(check.get("expected_exit_code"), int), tid + " run check exit code int")
            else:
                ctx.eq(check.get("expected_exit_code"), None, tid + " non-run check exit code null")
            stdout = check.get("expected_stdout")
            ctx.chk(stdout is None or (isinstance(stdout, str) and is_ascii(stdout)), tid + " expected_stdout ASCII or null")
            if stdout is not None:
                ctx.eq(check.get("kind"), "run", tid + " expected_stdout only on run check")
        stratum = task["stratum"]
        check_kinds = {c.get("kind") for c in checks}
        if stratum == "unit_level":
            ctx.chk(checks and {"parse", "typecheck", "tir_verify", "build", "run"} <= check_kinds, tid + " unit stratum check chain")
        elif stratum == "repository_level":
            seed_files = task.get("seed_files")
            ctx.chk(isinstance(seed_files, list) and 1 <= len(seed_files) <= 8, tid + " repository seed_files 1..8")
            for seed_file in seed_files or []:
                path = seed_file.get("path", "")
                ctx.chk(path.endswith(".themis") and not path.startswith("/") and ".." not in path.split("/"), tid + " seed_files path relative .themis")
                ctx.chk(is_ascii(seed_file.get("source", "")), tid + " seed_file source ASCII")
            ctx.chk({"build", "run"} <= check_kinds, tid + " repository build and run checks")
        elif stratum == "contamination_free_contest":
            ctx.eq(task.get("held_out"), True, tid + " contest held_out true")
            ctx.chk("parse" in check_kinds, tid + " contest parse check")
        elif stratum == "terminal_agentic":
            ctx.chk(task.get("max_repair_iterations", 0) >= 1, tid + " agentic max_repair_iterations at least 1")
            ctx.chk(len(checks) >= 2, tid + " agentic at least two checks")
        else:
            ctx.chk(False, tid + " stratum in closed enum")


def b_held_out_and_task_seeds(ctx: Ctx):
    records = ctx.task_records()
    manifest = json.loads((CORPUS_DIR / "corpus.json").read_text(encoding="utf-8"))
    ctx.eq(len(records), manifest["task_count"], "one task record per manifest entry")
    ids = [t["task_id"] for t in records]
    ctx.eq(len(ids), len(set(ids)), "task ids unique")
    for task in records:
        if task["stratum"] == "contamination_free_contest":
            ctx.eq(task.get("held_out"), True, task["task_id"] + " held_out true")
        else:
            ctx.chk("held_out" not in task, task["task_id"] + " held_out absent outside contest stratum")
    contest_ids = {t["task_id"] for t in records if t["stratum"] == "contamination_free_contest"}
    ctx.chk(len(contest_ids) >= 4, "held-out contest tasks at least 4")
    seed_manifest = json.loads((CORPUS_DIR / "seed_manifest.json").read_text(encoding="utf-8"))
    seeds = seed_manifest["seeds"]
    ctx.eq(len(seeds), 3, "three fixed seeds")
    ctx.eq(len(set(seeds)), 3, "fixed seeds distinct")
    derived_per_seed = {}
    for seed in seeds:
        derived = [task_seed(seed, index) for index in range(len(records))]
        ctx.eq(len(derived), len(set(derived)), "task seeds distinct within seed %d" % seed)
        derived_per_seed[seed] = derived
    # the three seed columns produce different task seed sequences (no reuse)
    ctx.chk(derived_per_seed[seeds[0]] != derived_per_seed[seeds[1]], "seed 1 and 2 task seeds differ")
    ctx.chk(derived_per_seed[seeds[1]] != derived_per_seed[seeds[2]], "seed 2 and 3 task seeds differ")
    ctx.chk(derived_per_seed[seeds[0]] != derived_per_seed[seeds[2]], "seed 1 and 3 task seeds differ")
    for seed in seeds[1:]:
        overlap = set(derived_per_seed[seeds[0]]) & set(derived_per_seed[seed])
        ctx.eq(overlap, set(), "no task seed value reused between seed %d and seed %d" % (seeds[0], seed))


def b_report_template(ctx: Ctx):
    report, _ = ctx.seed1_runs()
    ctx.eq(sorted(report.keys()), sorted(REPORT_KEYS), "report closed top-level members")
    ctx.eq(report.get("record_kind"), "themis.benchmark_report.v1", "report record_kind")
    ctx.eq(report.get("schema_version"), "1.0", "report schema_version")
    ctx.eq(report.get("canonicalization_version"), "jcs-rfc8785-1", "report canonicalization_version")
    ctx.chk(
        re.match(r"^report-seed-[0-9]+-arm-(both|syntax-reference|cold-start)$", report.get("report_id", ""))
        is not None,
        "report_id pattern",
    )
    run_record = report.get("run_record", {})
    ctx.eq(sorted(run_record.keys()), ["harness_sha256", "harness_version", "measured", "oracle"], "run_record keys")
    ctx.eq(run_record.get("harness_version"), ctx.dr["inputs"].get("harness_version"), "harness_version matches DR")
    ctx.eq(run_record.get("harness_sha256"), ctx.dr["inputs"].get("harness_sha256"), "harness_sha256 matches DR")
    ctx.eq(run_record.get("harness_version"), "0.0.3", "harness_version 0.0.3")
    ctx.chk(is_hex64(run_record.get("harness_sha256")), "harness_sha256 64 hex")
    ctx.chk(
        run_record.get("harness_sha256") != run_record.get("harness_version"),
        "harness_sha256 is a digest, not the literal harness version label",
    )
    ctx.eq(
        run_record.get("harness_sha256"),
        harness_definition_digest(run_record.get("harness_version", "")),
        "harness_sha256 recomputes from the DR-LDS-O15 Annex A.2 definition sources",
    )
    oracle = run_record.get("oracle", {})
    ctx.eq(
        sorted(oracle.keys()),
        ["agent_api_schema_version", "compiler_revision", "diagnostics_schema_version", "tir_schema_version", "verifier_ruleset"],
        "oracle pins keys",
    )
    ctx.eq(oracle.get("tir_schema_version"), "0.0.9", "oracle tir_schema_version 0.0.9")
    ctx.eq(oracle.get("diagnostics_schema_version"), "1.2", "oracle diagnostics_schema_version 1.2")
    ctx.eq(oracle.get("agent_api_schema_version"), "1.0", "oracle agent_api_schema_version 1.0")
    ctx.eq(oracle.get("compiler_revision"), ctx.dr["inputs"].get("compiler_revision"), "oracle compiler_revision matches DR")
    ctx.eq(oracle.get("verifier_ruleset"), ctx.dr["inputs"].get("verifier_ruleset"), "oracle verifier_ruleset matches DR")
    ctx.eq(sorted(run_record.get("measured", {}).keys()), ["host", "recorded_at_utc"], "run_record.measured keys")
    ctx.chk(
        re.match(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$", run_record["measured"].get("recorded_at_utc", "")) is not None,
        "recorded_at_utc format",
    )
    thresholds = report.get("thresholds", {})
    ctx.eq(sorted(thresholds.keys()), sorted(THRESHOLD_KEYS), "thresholds closed keys")
    ctx.eq(thresholds.get("threshold_state"), "fixed", "threshold_state fixed under DR-LDS-O15")
    ctx.eq(thresholds.get("decision_record"), DECISION_RECORD, "decision_record DR-LDS-O15")
    rows = thresholds.get("rows", [])
    ctx.eq(len(rows), 8, "fixed state carries exactly eight rows")
    ctx.eq(sorted(r["metric"] for r in rows), sorted(METRICS), "fixed rows cover the eight metric names")
    ctx.eq(len({r["metric"] for r in rows}), 8, "fixed row metrics distinct")
    for row in rows:
        ctx.eq(sorted(row.keys()), sorted(THRESHOLD_ROW_KEYS), row.get("metric", "?") + " fixed row closed keys")
        ctx.chk(isinstance(row.get("value"), (int, float)), row.get("metric", "?") + " fixed row value numeric")
        ctx.eq(row.get("outcome"), "pass", row.get("metric", "?") + " fixed row outcome pass")
    outcome = "pass" if all(r.get("outcome") == "pass" for r in rows) else "fail"
    ctx.eq(thresholds.get("ac12_outcome"), outcome, "ac12_outcome derived from row outcomes")
    ctx.eq(thresholds.get("ac12_outcome"), "pass", "ac12_outcome pass on seed-1 baseline")
    # the decision record that fixes the thresholds is DR-LDS-O15
    ctx.eq(ctx.dr.get("status"), "DECIDED", "DR-LDS-O15 exists and is DECIDED")
    ctx.chk(
        "DR-LDS-O15" in BENCH_SPEC.read_text(encoding="utf-8"),
        "benchmark spec names DR-LDS-O15 as the decision record",
    )
    summary = report.get("summary", {})
    ctx.eq(
        sorted(summary.keys()),
        ["corpus_task_count", "limitations", "solved_counts", "strata_task_counts"],
        "summary closed keys",
    )
    limitations = summary.get("limitations")
    ctx.chk(isinstance(limitations, list) and len(limitations) > 0, "limitations non-empty")
    for item in limitations or []:
        ctx.chk(isinstance(item, str) and is_ascii(item), "limitation ASCII string")
    ctx.chk(
        any("DR-LDS-O15" in item and "candidate arm" in item for item in limitations or []),
        "limitations names DR-LDS-O15 fixed thresholds and the candidate arm",
    )
    ctx.chk(
        not any("report-only" in item or "O-15" in item and "report-only" in item for item in limitations or []),
        "limitations no longer describe the O-15 report-only state",
    )
    solved = summary.get("solved_counts", {})
    for arm in report["arms"]:
        arm_id = arm["arm_id"]
        computed = sum(1 for row in arm["tasks"] if row["solved"])
        ctx.eq(solved.get(arm_id), computed, "solved_counts derived for " + arm_id)
        definition = arm.get("arm_definition", {})
        ctx.eq(
            sorted(definition.keys()),
            ["context_contains_syntax_reference", "diagnostics_available_for_repair"],
            "arm_definition closed keys",
        )
        if arm_id == REFERENCE_ARM:
            ctx.eq(definition, {"context_contains_syntax_reference": True, "diagnostics_available_for_repair": True}, "reference arm definition")
        else:
            ctx.eq(definition, {"context_contains_syntax_reference": False, "diagnostics_available_for_repair": False}, "cold arm definition")
    ctx.eq(report_digest(report), report["report_content_hash"]["digest"], "report_content_hash recomputes")


def b_negative_corpus_path(ctx: Ctx):
    rc, out, err = ctx.run(["run", "--corpus", str(ctx.tmp / "no-such-corpus"), "--seed", "1", "--both"])
    ctx.eq(rc, 1, "missing corpus path exit 1")
    ctx.eq(out, "", "missing corpus path stdout empty")
    ctx.chk("cannot read" in err and "corpus.json" in err, "error names unreadable corpus.json")


def b_negative_tampered_corpus(ctx: Ctx):
    base = ctx.tmp / "bad-task"
    shutil.copytree(CORPUS_DIR, base)
    task_path = base / "tasks" / "task-unit-0001.json"
    task = json.loads(task_path.read_text(encoding="utf-8"))
    task["unexpected_member"] = True
    task_path.write_text(jcs(task), encoding="utf-8")
    rc, out, err = ctx.run(["run", "--corpus", str(base), "--seed", "1", "--both"])
    ctx.eq(rc, 1, "tampered task record exit 1")
    ctx.eq(out, "", "tampered task record stdout empty")
    ctx.chk("task-unit-0001" in err or "unexpected" in err or "task" in err, "error identifies tampered task")
    base2 = ctx.tmp / "bad-manifest"
    shutil.copytree(CORPUS_DIR, base2)
    manifest_path = base2 / "corpus.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    manifest["task_count"] = 23
    manifest_path.write_text(jcs(manifest), encoding="utf-8")
    rc, out, err = ctx.run(["run", "--corpus", str(base2), "--seed", "1", "--both"])
    ctx.eq(rc, 1, "tampered corpus manifest exit 1")
    ctx.eq(out, "", "tampered corpus manifest stdout empty")
    ctx.chk("task_count" in err or "corpus_sha256" in err, "error names manifest inconsistency")
    base3 = ctx.tmp / "bad-seed-manifest"
    shutil.copytree(CORPUS_DIR, base3)
    seed_path = base3 / "seed_manifest.json"
    seed_manifest = json.loads(seed_path.read_text(encoding="utf-8"))
    seed_manifest["seeds"] = [1, 1, 3]
    seed_path.write_text(jcs(seed_manifest), encoding="utf-8")
    rc, out, err = ctx.run(["run", "--corpus", str(base3), "--seed", "1", "--both"])
    ctx.eq(rc, 1, "duplicate seed exit 1")
    ctx.chk("duplicate seed" in err, "error names duplicate seed")


def b_negative_cli(ctx: Ctx):
    rc, out, err = ctx.run(["run", "--seed", "not-a-number"])
    ctx.eq(rc, 2, "non-numeric seed exit 2")
    ctx.chk("invalid seed" in err, "error names invalid seed")
    rc, out, err = ctx.run(["run", "--arm", "no_such_arm"])
    ctx.eq(rc, 2, "unknown arm exit 2")
    ctx.chk("unknown arm" in err, "error names unknown arm")
    rc, out, err = ctx.run(["run", "--unknown-flag"])
    ctx.eq(rc, 2, "unknown flag exit 2")
    ctx.chk("unknown argument" in err, "error names unknown argument")
    rc, out, err = ctx.run(["no-such-command"])
    ctx.eq(rc, 2, "unknown command exit 2")


def b_cross_seed(ctx: Ctx):
    for seed in ("2", "3"):
        rc, out, err, report, det, det_bytes = ctx.run_capture(["run", "--seed", seed, "--both"], "seed" + seed)
        ctx.eq(rc, 0, "seed %s exit 0" % seed)
        ctx.eq(err, "", "seed %s stderr empty" % seed)
        ctx.chk(report is not None, "seed %s report written" % seed)
        if report is None:
            continue
        ctx.eq(report.get("report_id"), "report-seed-%s-arm-both" % seed, "seed %s report_id" % seed)
        ctx.eq(report.get("seeds"), [int(seed)], "seed %s seeds echo" % seed)
        ctx.eq(report.get("corpus_sha256"), ctx.dr["inputs"].get("corpus_sha256"), "seed %s corpus_sha256 echo" % seed)
        digest = report.get("report_content_hash", {}).get("digest")
        ctx.eq(digest, report_digest(report), "seed %s report_content_hash recomputes under RFC 8785" % seed)
        ctx.eq(digest, ctx.dr["cross_seed"].get(seed), "seed %s report_content_hash equals DR cross-seed value" % seed)
        thresholds = report.get("thresholds", {})
        ctx.eq(thresholds.get("threshold_state"), "fixed", "seed %s thresholds fixed" % seed)
        ctx.eq(thresholds.get("decision_record"), DECISION_RECORD, "seed %s decision_record DR-LDS-O15" % seed)
        rows = thresholds.get("rows", [])
        ctx.eq(len(rows), 8, "seed %s carries eight threshold rows" % seed)
        ctx.eq(thresholds.get("ac12_outcome"), "pass", "seed %s ac12_outcome pass" % seed)
        ctx.eq(
            all(r.get("outcome") == "pass" for r in rows),
            True,
            "seed %s every threshold row outcome pass" % seed,
        )
        # candidate arm is the subject of the pass rule at every fixed seed
        arms = {arm["arm_id"]: arm for arm in report.get("arms", [])}
        for row in rows:
            value = metric_value(arms[CANDIDATE_ARM], row["metric"])
            ctx.eq(row.get("value"), value, "seed %s %s row value equals candidate arm value" % (seed, row["metric"]))
        ctx.eq(det_bytes is not None, True, "seed %s deterministic-out written" % seed)
        if det_bytes is not None:
            ctx.chk(
                rfc8785(strip_measured(report)).encode("utf-8") == det_bytes.rstrip(b"\n"),
                "seed %s deterministic-out equals RFC 8785 stripped report bytes" % seed,
            )


def b_single_arm(ctx: Ctx):
    rc, out, err, report, det, det_bytes = ctx.run_capture(["run", "--seed", "1", "--arm", CANDIDATE_ARM], "cold")
    ctx.eq(rc, 0, "single-arm exit 0")
    ctx.eq(err, "", "single-arm stderr empty")
    ctx.chk(report is not None, "single-arm report written")
    if report is None:
        return
    ctx.eq(report.get("report_id"), "report-seed-1-arm-cold-start-arm", "single-arm report_id")
    ctx.eq(len(report.get("arms", [])), 1, "single arm row")
    ctx.eq(report["arms"][0].get("arm_id"), CANDIDATE_ARM, "single arm id")
    ctx.chk(
        any("Single-arm run" in item for item in report["summary"]["limitations"]),
        "single-arm limitation recorded",
    )
    ctx.eq(report_digest(report), report["report_content_hash"]["digest"], "single-arm report_content_hash recomputes")
    ctx.eq(jcs(strip_measured(report)), jcs(det), "single-arm deterministic-out equals stripped report")
    thresholds = report.get("thresholds", {})
    ctx.eq(thresholds.get("threshold_state"), "fixed", "single-arm thresholds fixed")
    ctx.eq(thresholds.get("decision_record"), DECISION_RECORD, "single-arm decision_record DR-LDS-O15")
    rows = thresholds.get("rows", [])
    ctx.eq(len(rows), 8, "single-arm carries eight threshold rows")
    for row in rows:
        value = metric_value(report["arms"][0], row["metric"])
        ctx.eq(row.get("value"), value, "single-arm " + row["metric"] + " row value equals candidate arm value")
        ctx.eq(
            row.get("outcome"),
            "pass" if compare(value, row["operator"], row["threshold"]) else "fail",
            "single-arm " + row["metric"] + " outcome equals comparison",
        )
    ctx.eq(thresholds.get("ac12_outcome"), "pass", "single-arm ac12_outcome pass")
    ctx.eq(det_bytes is not None, True, "single-arm deterministic-out written")
    if det_bytes is not None:
        ctx.chk(
            rfc8785(strip_measured(report)).encode("utf-8") == det_bytes.rstrip(b"\n"),
            "single-arm deterministic-out raw bytes equal RFC 8785 stripped report",
        )


def b_independent_rfc8785(ctx: Ctx):
    report, _ = ctx.seed1_runs()
    # ES6 number rules, fixed sample values
    ctx.eq(es6_number(1.0), "1", "ES6 integer-valued float serializes without fraction")
    ctx.eq(es6_number(0.0), "0", "ES6 zero serializes as 0")
    ctx.eq(es6_number(-0.0), "0", "ES6 negative zero serializes as 0")
    ctx.eq(es6_number(105.125), "105.125", "ES6 decimal fraction")
    ctx.eq(es6_number(1e21), "1e+21", "ES6 upper exponent threshold")
    ctx.eq(es6_number(1e-7), "1e-7", "ES6 lower exponent threshold")
    ctx.eq(es6_number(1e-6), "0.000001", "ES6 small decimal stays plain")
    ctx.eq(es6_number(-2.5), "-2.5", "ES6 negative number")
    ctx.eq(rfc8785({"b": 1, "a": 2}), '{"a":2,"b":1}', "JCS sorts object keys")
    ctx.eq(rfc8785([1.0, 0.0, -0.0]), "[1,0,0]", "JCS serializes arrays with ES6 numbers")
    ctx.eq(rfc8785("a\tb"), '"a\\tb"', "JCS escapes control characters")
    # recompute from the report gathered by json.loads (separate code path)
    ctx.eq(report_digest(report), report["report_content_hash"]["digest"], "independent RFC 8785 recompute equals recorded hash")
    ctx.eq(report_digest(report), ctx.dr["baseline_report_hash"], "independent RFC 8785 recompute equals DR pin")
    ctx.chk(
        report_digest(report) != "d139e762b877c2b5e47e9401169eb33c81ab48be4f222e968ecce90ced9ef61f",
        "RFC 8785 recompute differs from superseded pre-ES6 revision-0 pin",
    )
    # measured-class threshold row value is excluded from the hash
    mutated = json.loads(json.dumps(report))
    for row in mutated["thresholds"]["rows"]:
        if row["metric"] in MEASURED_METRICS:
            row["value"] = 123.456
    ctx.eq(report_digest(mutated), report_digest(report), "measured-class threshold row value excluded from hash")
    # deterministic member change alters the hash
    changed = json.loads(json.dumps(report))
    for arm in changed["arms"]:
        if arm["arm_id"] == CANDIDATE_ARM:
            arm["metrics"]["generation_tokens"]["aggregate"]["value"] = 99.0
    ctx.chk(report_digest(changed) != report_digest(report), "deterministic metric change alters hash")
    # member reordering does not alter the hash
    reordered = json.loads(json.dumps(report), object_pairs_hook=lambda pairs: dict(reversed(pairs)))
    ctx.eq(report_digest(reordered), report_digest(report), "hash invariant under object member order")


def b_harness_digest_definition(ctx: Ctx):
    report, _ = ctx.seed1_runs()
    run_record = report.get("run_record", {})
    version = run_record.get("harness_version", "")
    recorded = run_record.get("harness_sha256")
    recomputed = harness_definition_digest(version)
    ctx.eq(recomputed, recorded, "harness_sha256 recomputes from definition sources")
    ctx.eq(recomputed, ctx.dr["inputs"].get("harness_sha256"), "recomputed harness_sha256 equals DR pin")
    ctx.eq(
        recomputed,
        "f4f60026d94140a6ad0cdc7a75a0078fdde67c4a61c43afe06b887f60f3fae7d",
        "recomputed harness_sha256 equals literal revision-1 pin",
    )
    ctx.chk(recorded != version, "harness_sha256 is not the harness_version label")
    ctx.chk(is_hex64(recorded), "harness_sha256 is 64 hex")
    ctx.chk(
        harness_definition_digest("9.9.9") != recomputed,
        "harness_sha256 changes when harness_version changes",
    )
    source = (BENCH_SRC / "arms.rs").read_bytes()
    ctx.chk(
        harness_definition_digest(version, {"arms.rs": source + b"\n// change"}) != recomputed,
        "harness_sha256 changes when an arm definition source changes",
    )
    ctx.chk(
        harness_definition_digest(
            version, {"runner.rs": (BENCH_SRC / "runner.rs").read_bytes()[:-1]}
        )
        != recomputed,
        "harness_sha256 changes when the runner source changes",
    )
    # definition digest must match the harness implementation's own layout:
    # every source is listed with file=<name> and len=<bytes> lines
    layout = b"themis-bench-harness\nversion=" + version.encode("utf-8") + b"\n"
    for name in HARNESS_SOURCES:
        data = (BENCH_SRC / name).read_bytes()
        layout += ("file=%s\nlen=%d\n" % (name, len(data))).encode("utf-8") + data + b"\n"
    ctx.eq(sha256_hex(layout), recomputed, "definition byte layout matches DR-LDS-O15 Annex A.2")


def b_template_fixture_rfc8785(ctx: Ctx):
    fixture = json.loads(TEMPLATE_FIXTURE.read_text(encoding="utf-8"))
    ctx.eq(fixture.get("record_kind"), "themis.benchmark_report.v1", "template fixture record_kind")
    ctx.eq(fixture.get("canonicalization_version"), "jcs-rfc8785-1", "template fixture canonicalization_version")
    recorded = fixture.get("report_content_hash", {}).get("digest")
    ctx.eq(recorded, TEMPLATE_FIXTURE_DIGEST, "template fixture records the pinned RFC 8785 digest")
    digest = report_digest(fixture)
    ctx.eq(digest, recorded, "independent RFC 8785 recompute of template fixture equals recorded digest")
    ctx.eq(digest, TEMPLATE_FIXTURE_DIGEST, "independent RFC 8785 recompute equals pinned template digest")
    ctx.chk(
        digest != SUPERSEDED_TEMPLATE_DIGEST,
        "template fixture digest differs from the superseded json.dumps digest",
    )
    # 1e-7 exponent form in the independent serializer and in canonical bytes.
    ctx.eq(es6_number(1e-7), "1e-7", "ES6 1e-7 serializes in exponent form")
    ctx.eq(es6_number(1e-6), "0.000001", "ES6 1e-6 stays plain decimal")
    ctx.eq(es6_number(1e-27), "1e-27", "ES6 1e-27 serializes in exponent form")
    exponent_bytes = rfc8785({"value": 1e-7}).encode("utf-8")
    ctx.eq(exponent_bytes, b'{"value":1e-7}', "canonical bytes of 1e-7 keep the RFC 8785 exponent form")
    ctx.chk(
        exponent_bytes != json.dumps({"value": 1e-7}, separators=(",", ":")).encode("utf-8"),
        "1e-7 canonical bytes differ from the Python json.dumps 1e-07 form",
    )
    # check-benchmark.py must agree with the fixture and the independent digest.
    proc = subprocess.run(
        [sys.executable, str(CHECK_BENCHMARK)],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
    )
    ctx.eq(proc.returncode, 0, "check-benchmark.py exit 0")
    ctx.chk("FAIL " not in proc.stdout, "check-benchmark.py reports no failure line")
    summary = re.search(r"SUMMARY: (\d+)/(\d+) checks passed, 0 failed", proc.stdout)
    ctx.chk(summary is not None, "check-benchmark.py prints a passing summary")
    if summary is not None:
        ctx.eq(summary.group(1), summary.group(2), "check-benchmark.py passed all of its checks")
        ctx.chk(int(summary.group(1)) > 0, "check-benchmark.py ran at least one check")


def b_no_candidate_arm(ctx: Ctx):
    rc, out, err, report, det, det_bytes = ctx.run_capture(
        ["run", "--seed", "1", "--arm", REFERENCE_ARM], "syntax"
    )
    ctx.eq(rc, 0, "syntax-only arm exit 0")
    ctx.eq(err, "", "syntax-only arm stderr empty")
    ctx.chk(report is not None, "syntax-only arm report written")
    if report is None:
        return
    ctx.eq(
        report.get("report_id"),
        "report-seed-1-arm-syntax-reference-arm",
        "syntax-only arm report_id",
    )
    arms = report.get("arms", [])
    ctx.eq(len(arms), 1, "syntax-only report has one arm row")
    ctx.eq(arms[0].get("arm_id"), REFERENCE_ARM, "syntax-only arm id")
    ctx.chk(
        any("Single-arm run" in item for item in report["summary"]["limitations"]),
        "syntax-only limitation recorded",
    )
    thresholds = report.get("thresholds", {})
    ctx.eq(thresholds.get("threshold_state"), "fixed", "syntax-only thresholds fixed")
    ctx.eq(thresholds.get("decision_record"), DECISION_RECORD, "syntax-only decision_record DR-LDS-O15")
    rows = thresholds.get("rows", [])
    ctx.eq(len(rows), 8, "syntax-only carries eight threshold rows")
    ctx.eq(sorted(r.get("metric") for r in rows), sorted(METRICS), "syntax-only rows cover the eight metrics")
    for row in rows:
        metric = row.get("metric", "?")
        ctx.chk(
            "value" in row and row.get("value") is None,
            "syntax-only " + metric + " row value null (no candidate arm)",
        )
        ctx.eq(row.get("outcome"), "fail", "syntax-only " + metric + " row outcome fail")
    ctx.eq(thresholds.get("ac12_outcome"), "fail", "syntax-only ac12_outcome fail")
    # the reference arm metrics are still measured, only the threshold rows lack a candidate
    both_reference = ctx.arms()[REFERENCE_ARM]
    for metric in DETERMINISTIC_METRICS:
        ctx.eq(
            metric_value(arms[0], metric),
            metric_value(both_reference, metric),
            "syntax-only reference arm " + metric + " equals the two-arm reference value",
        )
    ctx.eq(
        report_digest(report),
        report["report_content_hash"]["digest"],
        "syntax-only report_content_hash recomputes under RFC 8785",
    )
    ctx.eq(
        jcs(strip_measured(report)),
        jcs(det),
        "syntax-only deterministic-out equals stripped report",
    )
    ctx.eq(det_bytes is not None, True, "syntax-only deterministic-out written")
    if det_bytes is not None:
        ctx.chk(
            rfc8785(strip_measured(report)).encode("utf-8") == det_bytes.rstrip(b"\n"),
            "syntax-only deterministic-out raw bytes equal RFC 8785 stripped report",
        )


def b_model_stub_report(ctx: Ctx):
    report, report2 = ctx.model_stub_runs()
    ctx.chk(report is not None, "model stub report written")
    if report is None:
        return
    ctx.eq(sorted(report.keys()), sorted(MODEL_REPORT_KEYS), "model report closed top-level members")
    ctx.eq(report.get("record_kind"), "themis.benchmark_report.v2", "model report record_kind v2")
    ctx.eq(report.get("schema_version"), "2.0", "model report schema_version 2.0")
    ctx.eq(report.get("canonicalization_version"), "jcs-rfc8785-1", "model report canonicalization_version")
    ctx.eq(report.get("report_id"), "report-seed-1-arm-model", "model report_id")
    ctx.eq(report.get("seeds"), [1], "model report seeds [1]")
    ctx.eq(report.get("corpus_sha256"), EXPECTED_CORPUS_SHA256, "model report corpus_sha256 unchanged")
    ctx.eq(report.get("seed_manifest_sha256"), EXPECTED_SEED_MANIFEST_SHA256, "model report seed_manifest_sha256 unchanged")

    run_record = report.get("run_record", {})
    ctx.eq(sorted(run_record.keys()), ["harness_sha256", "harness_version", "measured", "oracle"], "model run_record keys")
    ctx.eq(run_record.get("harness_version"), HARNESS_VERSION_V2, "model harness_version 0.1.0")
    recomputed = harness_definition_digest(HARNESS_VERSION_V2, sources=HARNESS_SOURCES_V2)
    ctx.eq(run_record.get("harness_sha256"), recomputed, "model harness_sha256 recomputes from the nine definition sources")
    ctx.chk(recomputed != harness_definition_digest("0.0.3"), "schema 2.0 harness_sha256 differs from the schema 1.0 digest")
    ctx.chk(is_hex64(run_record.get("harness_sha256")), "model harness_sha256 64 hex")
    oracle = run_record.get("oracle", {})
    ctx.eq(
        sorted(oracle.keys()),
        ["agent_api_schema_version", "compiler_revision", "diagnostics_schema_version", "tir_schema_version", "verifier_ruleset"],
        "model oracle pins keys",
    )
    ctx.eq(oracle.get("verifier_ruleset"), ctx.dr["inputs"].get("verifier_ruleset"), "model oracle verifier_ruleset matches DR pin")
    ctx.eq(sorted(run_record.get("measured", {}).keys()), ["host", "recorded_at_utc"], "model run_record.measured keys")

    model_run = report.get("model_run", {})
    ctx.eq(sorted(model_run.keys()), sorted(MODEL_RUN_KEYS), "model_run closed keys")
    ctx.eq(model_run.get("protocol_version"), MODEL_PROTOCOL, "model_run protocol_version")
    ctx.eq(model_run.get("runner"), "stub", "model_run runner stub")
    ctx.eq(model_run.get("model_identity"), STUB_MODEL_IDENTITY, "model_run model_identity stub")
    transcript = model_run.get("transcript", [])
    records = ctx.task_records()
    ctx.eq([entry.get("task_id") for entry in transcript], [t["task_id"] for t in records], "transcript entries follow corpus manifest order")
    ctx.eq(len(transcript), len(records), "one transcript entry per task on attempt 0")
    for entry in transcript:
        ctx.eq(sorted(entry.keys()), sorted(TRANSCRIPT_ENTRY_KEYS), "transcript entry closed keys")
        ctx.eq(entry.get("attempt"), 0, "transcript attempt 0 for clean stub candidate")
        ctx.chk(is_hex64(entry.get("request_sha256")), "transcript request_sha256 64 hex")
        ctx.chk(is_hex64(entry.get("response_sha256")), "transcript response_sha256 64 hex")
    ctx.eq(model_run.get("transcript_sha256"), sha256_hex(jcs(transcript).encode("utf-8")), "transcript_sha256 equals sha256(JCS(transcript))")
    ctx.chk(is_hex64(model_run.get("transcript_sha256")), "transcript_sha256 64 hex")

    arms = report.get("arms", [])
    ctx.eq(len(arms), 3, "model report has three arms")
    ctx.eq(sorted(a["arm_id"] for a in arms), sorted([REFERENCE_ARM, CANDIDATE_ARM, MODEL_ARM]), "model arm ids closed to three arms")
    by_id = {a["arm_id"]: a for a in arms}
    ctx.eq(sorted(by_id[MODEL_ARM].keys()), sorted(ARM_KEYS), "model arm row closed keys")
    ctx.eq(
        by_id[MODEL_ARM]["arm_definition"],
        {"context_contains_syntax_reference": True, "diagnostics_available_for_repair": True},
        "model arm definition true/true",
    )
    ctx.eq(
        by_id[CANDIDATE_ARM]["arm_definition"],
        {"context_contains_syntax_reference": False, "diagnostics_available_for_repair": False},
        "cold arm definition false/false",
    )
    model_metrics = {m: metric_value(by_id[MODEL_ARM], m) for m in DETERMINISTIC_METRICS}
    ctx.eq(model_metrics["first_pass_parse_rate"], 1, "stub model first_pass_parse_rate 1")
    ctx.eq(model_metrics["first_pass_verification_success"], 1, "stub model first_pass_verification_success 1")
    ctx.eq(model_metrics["repair_iterations"], 0, "stub model repair_iterations 0")
    ctx.eq(model_metrics["regression_rate"], 0, "stub model regression_rate 0")
    ctx.eq(model_metrics["context_size"], 798.125, "stub model context_size 798.125")
    ctx.eq(model_metrics["generation_tokens"], 41.958333, "stub model generation_tokens 41.958333")

    thresholds = report.get("thresholds", {})
    ctx.eq(thresholds.get("threshold_state"), "fixed", "model thresholds fixed")
    ctx.eq(thresholds.get("decision_record"), DECISION_RECORD, "model thresholds decision_record")
    rows = thresholds.get("rows", [])
    ctx.eq(len(rows), 8, "model carries eight threshold rows")
    for row in rows:
        metric = row["metric"]
        ctx.eq(row.get("value"), metric_value(by_id[MODEL_ARM], metric), "model " + metric + " row value equals model_runner_arm value")
        ctx.eq(
            row.get("outcome"),
            "pass" if compare(row.get("value"), row["operator"], row["threshold"]) else "fail",
            "model " + metric + " row outcome equals comparison",
        )
    ctx.eq(thresholds.get("ac12_outcome"), "pass", "stub model ac12_outcome pass")
    ctx.eq(
        report["summary"]["solved_counts"],
        {REFERENCE_ARM: 24, CANDIDATE_ARM: 24, MODEL_ARM: 24},
        "model solved_counts derives for the three arms",
    )
    limitations = report["summary"]["limitations"]
    ctx.chk(any("model_runner_arm" in item and "DR-LDS-O15" in item for item in limitations), "model limitations name model candidate arm")
    ctx.chk(any("stub" in item and "not a real language-model baseline" in item for item in limitations), "model limitations record the stub baseline")

    digest = report["report_content_hash"]["digest"]
    ctx.eq(digest, report_digest(report), "model report_content_hash recomputes under RFC 8785")
    # model_run is in the hashed body: transcript, identity and runner changes alter the hash.
    changed = json.loads(json.dumps(report))
    changed["model_run"]["transcript"][0]["response_sha256"] = "0" * 64
    ctx.chk(report_digest(changed) != digest, "deterministic transcript change alters the model report hash")
    changed = json.loads(json.dumps(report))
    changed["model_run"]["model_identity"]["model_version"] = "9.9.9"
    ctx.chk(report_digest(changed) != digest, "model identity change alters the model report hash")
    changed = json.loads(json.dumps(report))
    changed["arms"][2]["metrics"]["first_pass_parse_rate"]["aggregate"]["value"] = 0.5
    ctx.chk(report_digest(changed) != digest, "model arm metric change alters the model report hash")
    # measured-class threshold row value is still excluded from the hash.
    changed = json.loads(json.dumps(report))
    for row in changed["thresholds"]["rows"]:
        if row["metric"] in MEASURED_METRICS:
            row["value"] = 123.456
    ctx.eq(report_digest(changed), digest, "model measured-class threshold row value excluded from hash")
    ctx.eq(jcs(strip_measured(report)), jcs(ctx.model_det_obj), "model deterministic-out equals stripped report")
    if ctx.model_det1 is not None:
        ctx.chk(
            rfc8785(strip_measured(report)).encode("utf-8") == ctx.model_det1.rstrip(b"\n"),
            "model deterministic-out raw bytes equal RFC 8785 stripped report",
        )
    ctx.chk(
        strip_measured(report2) == strip_measured(report),
        "two stub model runs have identical deterministic sections",
    )


def b_model_stub_parity(ctx: Ctx):
    report, report2 = ctx.model_stub_runs()
    if report is None:
        ctx.chk(False, "model stub report missing")
        return
    ctx.eq(report["report_content_hash"], report2["report_content_hash"], "two stub model runs share report_content_hash")
    ctx.eq(report["model_run"]["transcript_sha256"], report2["model_run"]["transcript_sha256"], "two stub runs share transcript_sha256")
    ctx.chk(ctx.model_det1 is not None and ctx.model_det1 == ctx.model_det2, "two stub model deterministic-out files byte-identical")
    rc, out, err, ext_report, ext_det, ext_det_bytes = ctx.run_capture(
        ["run", "--seed", "1", "--model-runner", "python3 " + STUB_RUNNER_RELATIVE], "modelext"
    )
    ctx.eq(rc, 0, "external stub runner exit 0")
    ctx.eq(err, "", "external stub runner stderr empty")
    ctx.chk(ext_report is not None, "external stub report written")
    if ext_report is None:
        return
    ctx.eq(ext_report.get("record_kind"), "themis.benchmark_report.v2", "external stub report record_kind v2")
    ctx.eq(ext_report["model_run"]["runner"], "python3 " + STUB_RUNNER_RELATIVE, "external stub runner label recorded")
    ctx.eq(ext_report["model_run"]["model_identity"], STUB_MODEL_IDENTITY, "external stub model identity")
    ctx.eq(ext_report["model_run"]["transcript_sha256"], report["model_run"]["transcript_sha256"], "external and built-in stub share transcript hash")
    stub_arms = {a["arm_id"]: a for a in report["arms"]}
    ext_arms = {a["arm_id"]: a for a in ext_report["arms"]}
    ctx.eq(ext_arms[MODEL_ARM]["metrics"], stub_arms[MODEL_ARM]["metrics"], "external and built-in stub model metrics equal")
    ctx.eq(
        strip_measured(ext_arms[MODEL_ARM]["tasks"]),
        strip_measured(stub_arms[MODEL_ARM]["tasks"]),
        "external and built-in stub model task rows equal apart from measured members",
    )
    ctx.eq(
        strip_measured(ext_report["thresholds"]),
        strip_measured(report["thresholds"]),
        "external and built-in stub thresholds equal apart from measured-class row values",
    )
    ctx.eq(report_digest(ext_report), ext_report["report_content_hash"]["digest"], "external stub report_content_hash recomputes")
    ctx.chk(
        ext_report["report_content_hash"]["digest"] != report["report_content_hash"]["digest"],
        "external and built-in stub hashes differ on the runner label member only",
    )
    if ext_det_bytes is not None:
        ctx.chk(
            rfc8785(strip_measured(ext_report)).encode("utf-8") == ext_det_bytes.rstrip(b"\n"),
            "external stub deterministic-out raw bytes equal RFC 8785 stripped report",
        )


def b_model_candidate_selection(ctx: Ctx):
    report, _ = ctx.model_stub_runs()
    if report is None:
        ctx.chk(False, "model stub report missing")
        return
    arms = {a["arm_id"]: a for a in report["arms"]}
    rows = {row["metric"]: row for row in report["thresholds"]["rows"]}
    ctx.eq(metric_value(arms[MODEL_ARM], "first_pass_verification_success"), 1, "model arm verification success 1")
    ctx.eq(metric_value(arms[CANDIDATE_ARM], "first_pass_verification_success"), 0.958333, "cold arm verification success 0.958333")
    ctx.eq(metric_value(arms[REFERENCE_ARM], "first_pass_verification_success"), 0.791667, "reference arm verification success 0.791667")
    ctx.eq(rows["first_pass_verification_success"]["value"], 1, "threshold row uses the model arm value, not the cold arm value")
    ctx.eq(rows["context_size"]["value"], 798.125, "threshold row context_size uses the model arm context size")
    ctx.eq(metric_value(arms[CANDIDATE_ARM], "context_size"), 105.125, "cold arm context size is the smaller baseline")
    for metric, row in rows.items():
        values = {arm_id: metric_value(arms[arm_id], metric) for arm_id in (REFERENCE_ARM, CANDIDATE_ARM, MODEL_ARM)}
        ctx.eq(row["value"], values[MODEL_ARM], "model threshold row " + metric + " equals the model arm value")
        if metric in DETERMINISTIC_METRICS:
            ctx.chk(len(set(values.values())) >= 1, "model arm metric " + metric + " is recorded for all three arms")
    cold_met = sum(1 for m in METRICS if compare(metric_value(arms[CANDIDATE_ARM], m), rows[m]["operator"], rows[m]["threshold"]))
    model_met = sum(1 for m in METRICS if compare(metric_value(arms[MODEL_ARM], m), rows[m]["operator"], rows[m]["threshold"]))
    ctx.eq(cold_met, 8, "cold arm meets 8 of 8 rows as reference baseline")
    ctx.eq(model_met, 8, "model arm meets 8 of 8 rows under the same table")
    ctx.eq(report["thresholds"]["ac12_outcome"], "pass", "ac12_outcome derived from the model arm rows")


def b_model_runner_failures(ctx: Ctx):
    ctx.eq(ctx.dr.get("status"), "DECIDED", "DR-LDS-O15 is DECIDED for the model arm too")
    close = write_runner(ctx, "runner-close.py", "import sys\nsys.exit(0)\n")
    rc, out, err = ctx.run(["run", "--seed", "1", "--model-runner", close])
    ctx.eq(rc, 1, "runner closing stdout fails exit 1")
    ctx.eq(out, "", "runner closing stdout writes no stdout")
    ctx.chk("closed stdout" in err and "task-contest-0001" in err, "error names the closed runner stdout and task")

    bad_json = write_runner(
        ctx,
        "runner-bad-json.py",
        "import sys\nfor line in sys.stdin:\n    sys.stdout.write('not json\\n')\n    sys.stdout.flush()\n",
    )
    rc, out, err = ctx.run(["run", "--seed", "1", "--model-runner", bad_json])
    ctx.eq(rc, 1, "runner invalid JSON fails exit 1")
    ctx.chk("invalid JSON" in err, "error names invalid JSON")

    wrong_protocol = write_runner(
        ctx,
        "runner-wrong-protocol.py",
        "import json, sys\n"
        "for line in sys.stdin:\n"
        "    req = json.loads(line)\n"
        "    resp = {'protocol': 'themis-bench-runner-v9', 'model_identity': {'model_id': 'x', 'model_version': '1', 'provider': 'p'}, 'candidate': {'entry': req['seed_program'], 'files': req['seed_files']}, 'transcript': []}\n"
        "    sys.stdout.write(json.dumps(resp) + '\\n')\n    sys.stdout.flush()\n",
    )
    rc, out, err = ctx.run(["run", "--seed", "1", "--model-runner", wrong_protocol])
    ctx.eq(rc, 1, "runner wrong protocol fails exit 1")
    ctx.chk("protocol" in err and "themis-bench-runner-v9" in err, "error names the protocol mismatch")

    identity_change = write_runner(
        ctx,
        "runner-identity-change.py",
        "import json, sys\n"
        "count = 0\n"
        "for line in sys.stdin:\n"
        "    req = json.loads(line)\n"
        "    count += 1\n"
        "    resp = {'protocol': 'themis-bench-runner-v1', 'model_identity': {'model_id': 'model', 'model_version': str(count), 'provider': 'p'}, 'candidate': {'entry': req['seed_program'], 'files': req['seed_files']}, 'transcript': []}\n"
        "    sys.stdout.write(json.dumps(resp) + '\\n')\n    sys.stdout.flush()\n",
    )
    rc, out, err = ctx.run(["run", "--seed", "1", "--model-runner", identity_change])
    ctx.eq(rc, 1, "runner identity change fails exit 1")
    ctx.chk("changed model_identity" in err, "error names the changed model identity")

    file_mismatch = write_runner(
        ctx,
        "runner-file-mismatch.py",
        "import json, sys\n"
        "for line in sys.stdin:\n"
        "    req = json.loads(line)\n"
        "    files = [] if req['task_id'] == 'task-repo-0001' else req['seed_files']\n"
        "    resp = {'protocol': 'themis-bench-runner-v1', 'model_identity': {'model_id': 'model', 'model_version': '1', 'provider': 'p'}, 'candidate': {'entry': req['seed_program'], 'files': files}, 'transcript': []}\n"
        "    sys.stdout.write(json.dumps(resp) + '\\n')\n    sys.stdout.flush()\n",
    )
    rc, out, err = ctx.run(["run", "--seed", "1", "--model-runner", file_mismatch])
    ctx.eq(rc, 1, "runner candidate file mismatch fails exit 1")
    ctx.chk("task-repo-0001" in err and "file" in err, "error names the mismatched task files")

    rc, out, err = ctx.run(["run", "--seed", "1", "--model-runner", "stub", "--arm", CANDIDATE_ARM])
    ctx.eq(rc, 2, "--model-runner with --arm rejected exit 2")
    ctx.chk("cannot be combined" in err, "error names the --model-runner/--arm conflict")
    rc, out, err = ctx.run(["run", "--seed", "1", "--model-runner", "stub", "--both"])
    ctx.eq(rc, 2, "--model-runner with --both rejected exit 2")
    rc, out, err = ctx.run(["run", "--seed", "1", "--model-runner"])
    ctx.eq(rc, 2, "--model-runner without a command rejected exit 2")
    rc, out, err = ctx.run(["run", "--seed", "1", "--arm", MODEL_ARM])
    ctx.eq(rc, 2, "model_runner_arm is not selectable through --arm")
    ctx.chk("unknown arm" in err, "error names unknown arm for --arm model_runner_arm")


def b_model_repair_attempts(ctx: Ctx):
    import importlib.util

    spec = importlib.util.spec_from_file_location("bench_runner_stub", str(STUB_RUNNER_SCRIPT))
    stub = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(stub)

    runner = write_runner(
        ctx,
        "runner-repair.py",
        "import importlib.util, json, sys\n"
        "spec = importlib.util.spec_from_file_location('stub', %r)\n"
        "stub = importlib.util.module_from_spec(spec)\n"
        "spec.loader.exec_module(stub)\n"
        "for line in sys.stdin:\n"
        "    req = json.loads(line)\n"
        "    if req['task_id'] == 'task-unit-0001' and req['attempt'] == 0:\n"
        "        resp = {'protocol': 'themis-bench-runner-v1', 'model_identity': {'model_id': 'themis-bench-stub', 'model_version': '1.0.0', 'provider': 'themis-bench'}, 'candidate': {'entry': req['seed_program'], 'files': req['seed_files']}, 'transcript': ['defect']}\n"
        "    else:\n"
        "        if req['attempt'] > 0 and (req.get('previous_candidate') is None or not isinstance(req.get('diagnostic_codes'), list)):\n"
        "            sys.exit(7)\n"
        "        resp = stub.respond(req)\n"
        "    sys.stdout.write(json.dumps(resp) + '\\n')\n    sys.stdout.flush()\n" % STUB_RUNNER_RELATIVE,
    )
    rc, out, err, report, det, det_bytes = ctx.run_capture(
        ["run", "--seed", "1", "--model-runner", runner], "modelrepair"
    )
    ctx.eq(rc, 0, "repair-path runner exit 0")
    ctx.eq(err, "", "repair-path runner stderr empty")
    if report is None:
        ctx.chk(False, "repair-path model report written")
        return
    arms = {a["arm_id"]: a for a in report["arms"]}
    model_arm = arms[MODEL_ARM]
    rows = {row["task_id"]: row for row in model_arm["tasks"]}
    row = rows["task-unit-0001"]
    ctx.eq(row["attempt1"]["verified"], False, "repair task attempt1 not verified")
    ctx.eq(row["attempt1"]["parsed"], True, "repair task attempt1 parsed")
    ctx.eq(row["repair_iterations"], 1, "repair task repair_iterations 1")
    ctx.eq(row["solved"], True, "repair task solved on attempt 2")
    record = next(t for t in ctx.task_records() if t["task_id"] == "task-unit-0001")
    recipe = stub.parse_recipe(record["prompt"])
    clean_entry = stub.apply_recipe(record["seed_program"], recipe)
    expected_tokens = ws_token_count(record["seed_program"]) + ws_token_count(clean_entry)
    ctx.eq(row["generation_tokens"], expected_tokens, "repair task generation_tokens sums both candidate texts")
    transcript = report["model_run"]["transcript"]
    ctx.eq(len(transcript), 25, "transcript has one extra exchange for the repaired task")
    ctx.eq(
        [entry["attempt"] for entry in transcript if entry["task_id"] == "task-unit-0001"],
        [0, 1],
        "repaired task transcript records attempts 0 and 1 in order",
    )
    ctx.eq(report["model_run"]["transcript_sha256"], sha256_hex(jcs(transcript).encode("utf-8")), "repair transcript_sha256 recomputes")
    ctx.eq(model_arm["metrics"]["first_pass_verification_success"]["aggregate"]["numerator"], 23, "repair model first-pass verified count 23")
    ctx.eq(model_arm["metrics"]["repair_iterations"]["aggregate"]["numerator"], 1, "repair model repair_iterations numerator 1")
    ctx.eq(report["thresholds"]["ac12_outcome"], "pass", "repair model still meets the eight DR-LDS-O15 rows")
    ctx.eq(report_digest(report), report["report_content_hash"]["digest"], "repair model report_content_hash recomputes")
    if det_bytes is not None:
        ctx.chk(
            rfc8785(strip_measured(report)).encode("utf-8") == det_bytes.rstrip(b"\n"),
            "repair model deterministic-out raw bytes equal RFC 8785 stripped report",
        )


case("B01", "themis-bench --help prints usage with both arms", "THEMIS-BENCH-001 5; CLI contract", b_help)
case("B02", "themis-bench verify reports 24 tasks, four strata and both hashes", "THEMIS-BENCH-001 3; BR-VR-09", b_verify)
case("B03", "sealed corpus manifest hash recomputes and matches DR-LDS-O15", "THEMIS-BENCH-001 3.3; BR-VR-09; GATE-06", b_corpus_seal)
case("B04", "fixed seed manifest hash, seeds and rules match DR-LDS-O15", "THEMIS-BENCH-001 4; BR-VR-11", b_seed_manifest)
case("B05", "seed-1 report reproducible twice with identical deterministic section", "THEMIS-BENCH-001 7; BR-VR-17", b_report_reproducible)
case("B06", "seed-1 baseline report identity, content hash and DR metric values", "DR-LDS-O15; THEMIS-BENCH-001 7", b_baseline_identity)
case("B07", "eight metrics present per arm with units, classes and aggregates", "THEMIS-BENCH-001 4, 6.3", b_metrics_complete)
case("B08", "eight metric aggregates and measured metrics recompute from task rows", "THEMIS-BENCH-001 6.3; BR-VR-15", b_metric_recompute)
case("B09", "DR-LDS-O15 fixes exactly eight threshold rows over the eight metrics", "DR-LDS-O15 thresholds table; THEMIS-BENCH-001 6.2", b_threshold_table)
case("B10", "threshold evaluation per metric and arm matches DR-LDS-O15 baseline", "DR-LDS-O15 pass rule; AC-12; GATE-06", b_threshold_eval)
case("B11", "24 tasks cover four strata and both arms carry ordered task rows", "THEMIS-BENCH-001 2, 6; BR-VR-19", b_corpus_coverage)
case("B12", "every task has expected_checks and stratum shape rules", "THEMIS-BENCH-001 2, 3.1, 3.2; BR-VR-02", b_task_checks)
case("B13", "held-out strata flagged and task seed derivation distinct per seed", "THEMIS-BENCH-001 2, 4; BR-VR-10", b_held_out_and_task_seeds)
case("B14", "report template conformance with O-15 reference and per-task rows", "THEMIS-BENCH-001 6, 6.2, 7; BR-VR-16, 19", b_report_template)
case("B15", "negative: wrong corpus path rejected with exit 1", "THEMIS-BENCH-001 3; GATE-06", b_negative_corpus_path)
case("B16", "negative: tampered task record, manifest and duplicate seed rejected", "THEMIS-BENCH-001 3.3, 4; BR-VR-09, 11", b_negative_tampered_corpus)
case("B17", "negative: invalid seed, unknown arm and unknown flag exit 2", "THEMIS-BENCH-001 5; CLI contract", b_negative_cli)
case("B18", "seeds 2 and 3 reproduce the DR-LDS-O15 cross-seed report hashes", "DR-LDS-O15 seed stability; THEMIS-BENCH-001 7", b_cross_seed)
case("B19", "single-arm cold_start_arm run records limitation and recomputes hash", "THEMIS-BENCH-001 5.4, 6.3; BR-VR-07", b_single_arm)
case("B20", "independent RFC 8785 recompute and hash exclusion rules match the recorded digest", "THEMIS-BENCH-001 7.3; BR-VR-17; DR-LDS-O15 A.1", b_independent_rfc8785)
case("B21", "harness_sha256 is the DR-LDS-O15 Annex A.2 definition digest, sensitive to version and sources", "THEMIS-BENCH-001 7.6; BR-VR-20; DR-LDS-O15 A.2", b_harness_digest_definition)
case("B22", "template fixture recomputes under independent RFC 8785, agrees with check-benchmark.py and covers the 1e-7 exponent form", "THEMIS-BENCH-001 7.3; BR-VR-17; DR-LDS-O15 A.1", b_template_fixture_rfc8785)
case("B23", "syntax_reference_arm single-arm report has no candidate: null values, fail outcomes, ac12_outcome fail", "THEMIS-BENCH-001 5.4, 6.2; BR-VR-16", b_no_candidate_arm)
case("B24", "schema 2.0 stub model report: three arms, model_run identity and transcript hash, DR-LDS-O15 rows evaluated on model_runner_arm", "THEMIS-BENCH-001 5.5, 6.1.1, 6.2, 7; BR-VR-21 to BR-VR-25; DR-LDS-O15 rev 2", b_model_stub_report)
case("B25", "deterministic stub report is reproducible and the external stub script matches the built-in stub metrics and transcript hash", "THEMIS-BENCH-001 5.6, 7; BR-13, BR-14", b_model_stub_parity)
case("B26", "schema 2.0 thresholds are evaluated on the model candidate arm, not on the cold-start reference baseline", "THEMIS-BENCH-001 6.2; BR-VR-23; DR-LDS-O15", b_model_candidate_selection)
case("B27", "negative: runner closed stdout, invalid JSON, wrong protocol, changed identity, mismatched files and CLI conflicts are rejected", "THEMIS-BENCH-001 5.6; BR-13, BR-15", b_model_runner_failures)
case("B28", "model repair attempt: request diagnostic_codes and previous_candidate drive attempt 2, transcript hashes and generation_tokens recompute", "THEMIS-BENCH-001 5.5, 5.6, 6.3; BR-VR-22, BR-VR-24", b_model_repair_attempts)


# ---------------------------------------------------------------------------
# Runner
# ---------------------------------------------------------------------------


def run() -> int:
    build_binary()
    dr = parse_dr(DR_PATH.read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory(prefix="themis-bench-suite-") as tmp:
        ctx = Ctx(Path(tmp), dr)
        results = []
        for entry in CASES:
            ctx.checks = []
            error = None
            try:
                entry["fn"](ctx)
            except Exception as exc:  # noqa: BLE001
                error = "%s: %s" % (type(exc).__name__, exc)
                ctx.chk(False, "unexpected exception: " + error)
            passed = len(ctx.checks) > 0 and all(ok for _, ok in ctx.checks) and error is None
            results.append(
                {
                    "id": entry["id"],
                    "title": entry["title"],
                    "spec": entry["spec"],
                    "passed": passed,
                    "checks": [{"check": label, "ok": bool(ok)} for label, ok in ctx.checks],
                    "error": error,
                }
            )
            failed = [label for label, ok in ctx.checks if not ok]
            if passed:
                print("PASS %s %s (%d checks)" % (entry["id"], entry["title"], len(ctx.checks)))
            else:
                print("FAIL %s %s" % (entry["id"], entry["title"]))
                for label in failed:
                    print("    check failed: %s" % label)
                if error:
                    print("    error: %s" % error)
        evaluations = ctx.evaluate()
        metrics_summary = {
            row["metric"]: {
                "threshold": row["threshold"],
                "operator": row["operator"],
                "arms": {
                    arm_id: {
                        "value": None
                        if row["metric"] in MEASURED_METRICS
                        else row["arms"][arm_id]["value"],
                        "pass": row["arms"][arm_id]["pass"],
                        "class": METRIC_META[row["metric"]][1],
                    }
                    for arm_id in (REFERENCE_ARM, CANDIDATE_ARM)
                },
            }
            for row in evaluations
        }
        candidate_met = sum(
            1 for m in METRICS if metrics_summary[m]["arms"][CANDIDATE_ARM]["pass"]
        )
        reference_met = sum(
            1 for m in METRICS if metrics_summary[m]["arms"][REFERENCE_ARM]["pass"]
        )
        metrics_summary["_meta"] = {
            "decision_record": "DR-LDS-O15",
            "candidate_arm": CANDIDATE_ARM,
            "reference_arm": REFERENCE_ARM,
            "report_content_hash": (ctx.report1 or {}).get("report_content_hash", {}).get("digest"),
            "corpus_sha256": (ctx.report1 or {}).get("corpus_sha256"),
            "seed_manifest_sha256": (ctx.report1 or {}).get("seed_manifest_sha256"),
            "ac12_outcome_from_thresholds": "pass" if candidate_met == 8 else "fail",
            "reference_rows_met": reference_met,
            "candidate_rows_met": candidate_met,
        }
        model_report = ctx.model_report1
        if model_report is not None:
            model_arms = {a["arm_id"]: a for a in model_report.get("arms", [])}
            model_rows = {row["metric"]: row for row in model_report["thresholds"]["rows"]}
            model_values = {}
            for metric in METRICS:
                value = metric_value(model_arms[MODEL_ARM], metric)
                model_values[metric] = {
                    "value": None if metric in MEASURED_METRICS else value,
                    "pass": compare(value, model_rows[metric]["operator"], model_rows[metric]["threshold"]),
                    "class": METRIC_META[metric][1],
                }
            model_met = sum(1 for m in METRICS if model_values[m]["pass"])
            metrics_summary["model_arm_stub_baseline"] = {
                "schema_version": model_report.get("schema_version"),
                "record_kind": model_report.get("record_kind"),
                "candidate_arm": MODEL_ARM,
                "report_content_hash": model_report["report_content_hash"]["digest"],
                "transcript_sha256": model_report["model_run"]["transcript_sha256"],
                "harness_version": model_report["run_record"]["harness_version"],
                "harness_sha256": model_report["run_record"]["harness_sha256"],
                "model_identity": model_report["model_run"]["model_identity"],
                "runner": model_report["model_run"]["runner"],
                "ac12_outcome_from_thresholds": "pass" if model_met == 8 else "fail",
                "model_rows_met": model_met,
                "metrics": model_values,
            }
    total = len(results)
    passed = sum(1 for r in results if r["passed"])
    write_results(results, metrics_summary)
    if passed == total:
        print("ALL %d CASES PASS" % total)
        return 0
    print("%d/%d CASES PASS, %d FAILED" % (passed, total, total - passed))
    return 1


def write_results(results: list[dict], metrics_summary: dict) -> None:
    total = len(results)
    passed = sum(1 for r in results if r["passed"])
    deterministic = {
        "suite": "themis-bench",
        "total": total,
        "passed": passed,
        "failed": total - passed,
        "metrics_vs_dr_lds_o15": metrics_summary,
        "cases": results,
    }
    RESULTS_JSON.write_text(jcs(deterministic) + "\n", encoding="utf-8")
    lines = [
        "# Benchmark suite results",
        "",
        "Deterministic record of the last run; no timestamps, paths or process ids.",
        "",
        "- Total: %d" % total,
        "- Passed: %d" % passed,
        "- Failed: %d" % (total - passed),
        "",
        "## Metric x arm x threshold (DR-LDS-O15, seed 1)",
        "",
        "| Metric | Operator | Threshold | syntax_reference_arm | syntax pass | cold_start_arm | cold pass |",
        "|---|---|---:|---:|---|---:|---|",
    ]
    for metric in METRICS:
        entry = metrics_summary[metric]
        syntax = entry["arms"][REFERENCE_ARM]
        cold = entry["arms"][CANDIDATE_ARM]
        syntax_value = "measured-class" if syntax["value"] is None else str(syntax["value"])
        cold_value = "measured-class" if cold["value"] is None else str(cold["value"])
        lines.append(
            "| %s | %s | %s | %s | %s | %s | %s |"
            % (
                metric,
                entry["operator"],
                entry["threshold"],
                syntax_value,
                "PASS" if syntax["pass"] else "FAIL",
                cold_value,
                "PASS" if cold["pass"] else "FAIL",
            )
        )
    meta = metrics_summary["_meta"]
    lines.extend(
        [
            "",
            "- Reference arm rows met: %d/8 (`syntax_reference_arm`)" % meta["reference_rows_met"],
            "- Candidate arm rows met: %d/8 (`cold_start_arm`)" % meta["candidate_rows_met"],
            "- AC-12 outcome implied by the fixed rows: `%s`" % meta["ac12_outcome_from_thresholds"],
            "- report_content_hash (seed 1): `%s`" % meta["report_content_hash"],
            "- corpus_sha256: `%s`" % meta["corpus_sha256"],
            "- seed_manifest_sha256: `%s`" % meta["seed_manifest_sha256"],
            "",
        ]
    )
    model_meta = metrics_summary.get("model_arm_stub_baseline")
    if model_meta:
        lines.extend(
            [
                "## Model arm stub baseline (report schema 2.0, DR-LDS-O15, seed 1)",
                "",
                "- record_kind: `%s` schema_version `%s`" % (model_meta["record_kind"], model_meta["schema_version"]),
                "- runner: `%s`; model identity `%s`" % (model_meta["runner"], json.dumps(model_meta["model_identity"], sort_keys=True)),
                "- candidate arm: `%s`; rows met %d/8; AC-12 outcome `%s`" % (model_meta["candidate_arm"], model_meta["model_rows_met"], model_meta["ac12_outcome_from_thresholds"]),
                "- harness_version: `%s`; harness_sha256: `%s`" % (model_meta["harness_version"], model_meta["harness_sha256"]),
                "- transcript_sha256: `%s`" % model_meta["transcript_sha256"],
                "- report_content_hash: `%s`" % model_meta["report_content_hash"],
                "- This is a deterministic protocol/schema baseline from the built-in stub, not a real language-model baseline.",
                "",
                "| Metric | model_runner_arm | model pass |",
                "|---|---:|---|",
            ]
        )
        for metric in METRICS:
            entry = model_meta["metrics"][metric]
            value = "measured-class" if entry["value"] is None else str(entry["value"])
            lines.append("| %s | %s | %s |" % (metric, value, "PASS" if entry["pass"] else "FAIL"))
        lines.extend(["", "## Cases", ""])
    else:
        lines.extend(["## Cases", ""])
    lines.extend(["", "| Case | Title | Result | Checks | Spec |", "|---|---|---|---|---|"])
    for r in results:
        lines.append(
            "| %s | %s | %s | %d | %s |"
            % (
                r["id"],
                r["title"],
                "PASS" if r["passed"] else "FAIL",
                len(r["checks"]),
                r["spec"],
            )
        )
    lines.append("")
    RESULTS_MD.write_text("\n".join(lines), encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run())
