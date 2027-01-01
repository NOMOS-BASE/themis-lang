#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Diagnostics conformance suite (WP-06b, DR-LDS-D12).

Replay from any directory:

    python3 tests/diagnostics/run_diagnostics_suite.py

Builds the release binaries of themis-parser, themis-typeck, themis-tir-check,
themis-diag-adapt and themis-llvm (for the themis-build workspace cases), then
checks:

  DIAG-SNAP-01   every case under tests/diagnostics/cases/<category>/<CODE>.json
                 regenerates the same diagnostics twice (byte-identical output)
                 and matches the committed snapshot deep-equal
  DIAG-SCHEMA-01 every snapshot and diagnostic validates with
                 `themis-diag validate` (schema_version read from the registry)
  DIAG-REG-01    the snapshot set covers the registry minus library-only.json;
                 an unregistered code is rejected
  DIAG-ENUM-01   unknown severity or category values are rejected
  DIAG-REMED-01  remediation-grades.json four-grade fixture plus one diagnostic
                 per grade validate; grade shape is checked in Python
  DIAG-TEXT-01   rendered follows the section 1.4 formula (validated in
                 themis-diag and checked again for tampered snapshots)
  DIAG-LSP-01    LSP 3.17 project/unproject round-trip on 10 diverse snapshots
  DIAG-SARIF-01  SARIF 2.1.0 project/unproject round-trip on 10 snapshots
  runtime-check  spec/diagnostics/fixtures/runtime-check-record.json accepted;
                 a record missing evidence_ref is rejected

Prints a per-category table and `ALL <N> CASES PASS`; exits 1 on any failure.
ASCII only, Python standard library only.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
REGISTRY_REL = "spec/diagnostics/registry.json"
REGISTRY_PATH = ROOT / REGISTRY_REL
CASES_DIR = HERE / "cases"
SNAPSHOTS_DIR = HERE / "snapshots"
LIBRARY_ONLY_PATH = HERE / "library-only.json"
FIXTURES = ROOT / "spec" / "diagnostics" / "fixtures"

PACKAGES = [
    "themis-parser",
    "themis-typeck",
    "themis-tir-check",
    "themis-diag-adapt",
    "themis-verify",
    "themis-llvm",
]
TOOLS = ["themis-parse", "themis-check", "tir-check", "tir-verify", "themis-diag", "themis-build"]
CASE_TOOLS = ("themis-parse", "themis-check", "tir-check", "tir-verify", "themis-build")

CATEGORIES = (
    "borrow",
    "budget",
    "capability",
    "coherence",
    "effect",
    "error",
    "module",
    "monomorphization",
    "ownership",
    "region",
    "scope",
    "syntax",
    "tir",
    "type",
)
SEVERITIES = {"error": 1, "warning": 2, "info": 3, "hint": 4}
SARIF_LEVELS = {"error": "error", "warning": "warning", "info": "note", "hint": "note"}
GRADES = ("MachineApplicable", "MaybeIncorrect", "HasPlaceholders", "Unspecified")

# Ten snapshots spanning all six categories, with and without remediation and
# with and without related entries.
ROUND_TRIP_CODES = [
    ("syntax", "SYN-ATOMIC-TIER-INVALID"),
    ("syntax", "SYN-DUPLICATE-FIELD"),
    ("type", "TYP-MISMATCH"),
    ("type", "TYP-DUPLICATE-DECL"),
    ("coherence", "COH-ORPHAN"),
    ("coherence", "COH-OVERLAP"),
    ("budget", "BUDGET-CYCLE"),
    ("monomorphization", "MONO-CYCLE"),
    ("tir", "TIR-21"),
    ("tir", "TIR-22"),
]


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    fallback = Path.home() / ".cargo" / "bin" / "cargo"
    if fallback.exists():
        return str(fallback)
    raise SystemExit("FAIL: cargo not found on PATH or in ~/.cargo/bin")


def build_binaries() -> dict[str, Path]:
    manifest = ROOT / "compiler" / "Cargo.toml"
    cmd = [
        find_cargo(),
        "build",
        "--release",
        "--manifest-path",
        str(manifest),
    ]
    for package in PACKAGES:
        cmd += ["-p", package]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=1800)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build failed (rc=%d)" % proc.returncode)
    binaries = {}
    for tool in TOOLS:
        binary = ROOT / "compiler" / "target" / "release" / tool
        if not binary.exists():
            raise SystemExit("FAIL: missing release binary %s" % binary)
        binaries[tool] = binary
    return binaries


def run_cmd(argv: list[str], cwd: Path = ROOT) -> tuple[int, bytes, bytes]:
    proc = subprocess.run(argv, cwd=str(cwd), capture_output=True, timeout=120)
    return proc.returncode, proc.stdout, proc.stderr


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def load_single_snapshot(path: Path) -> tuple[dict | None, list[str]]:
    snapshot = load_json(path)
    if not isinstance(snapshot, dict) or "code" not in snapshot or "diagnostics" in snapshot:
        return None, [
            "snapshot %s must be one diagnostic JSON object with top-level code and"
            " no wrapper (section 6.1)" % path.relative_to(ROOT)
        ]
    return snapshot, []


def sort_key(diag: dict):
    span = diag["span"]
    return (
        span["start_byte"],
        span["end_byte"],
        span["start_line"],
        span["start_col"],
        diag["code"],
        diag["rendered"],
    )


def rendered_formula(diag: dict) -> str:
    span = diag["span"]
    if diag["expected"]:
        clause = "expected %s, found %s" % (" or ".join(diag["expected"]), diag["actual"])
    else:
        clause = "found %s" % diag["actual"]
    return "line %d:%d: %s: %s" % (
        span["start_line"],
        span["start_col"],
        diag["code"],
        clause,
    )


class Suite:
    def __init__(self, binaries: dict[str, Path], registry: dict):
        self.binaries = binaries
        self.registry = {entry["code"]: entry for entry in registry["codes"]}
        self.schema_version = registry["schema_version"]
        self.failures: list[tuple[str, list[str]]] = []
        self.cases_passed = 0

    def record(self, name: str, errors: list[str]) -> None:
        if errors:
            self.failures.append((name, errors))
        else:
            self.cases_passed += 1

    # ---- DIAG-SNAP-01 and per-snapshot validation -------------------------

    def check_snapshot_case(self, category: str, case_path: Path) -> list[str]:
        errors: list[str] = []
        code = case_path.stem
        case = load_json(case_path)
        if case.get("code") != code:
            errors.append("case code %r does not match file name %s" % (case.get("code"), code))
        if case.get("tool") not in CASE_TOOLS:
            errors.append("unknown tool %r" % case.get("tool"))
        if code not in self.registry:
            errors.append("code %s is not in the registry" % code)
            return errors
        if self.registry[code]["category"] != category:
            errors.append(
                "case directory %s does not match registry category %s"
                % (category, self.registry[code]["category"])
            )
        expected_files = set(case.get("files", []))
        for name in expected_files:
            if not (ROOT / name).exists():
                errors.append("case file missing: %s" % name)

        argv = case["argv"]
        binary = str(self.binaries[case["tool"]])
        rc1, out1, err1 = run_cmd([binary] + argv)
        rc2, out2, err2 = run_cmd([binary] + argv)
        if out1 != out2:
            errors.append("stdout differs between two runs (non-deterministic)")
        if rc1 != rc2:
            errors.append("exit code differs between two runs: %d vs %d" % (rc1, rc2))
        if err1 != err2:
            errors.append("stderr differs between two runs")
        if rc1 not in (0, 1):
            errors.append(
                "unexpected exit code %d: %s"
                % (rc1, err1.decode("utf-8", errors="replace").strip()[:300])
            )
            return errors
        try:
            document = json.loads(out1.decode("utf-8"))
        except Exception as exc:  # noqa: BLE001
            errors.append("stdout is not one JSON document: %s" % exc)
            return errors
        if "schema_version" in document and document["schema_version"] != self.schema_version:
            errors.append(
                "document schema_version must be %s, got %r"
                % (self.schema_version, document.get("schema_version"))
            )
        emitted = document.get("diagnostics")
        if not isinstance(emitted, list):
            errors.append("document has no diagnostics array")
            return errors
        for index, diag in enumerate(emitted):
            if diag.get("schema_version") != self.schema_version:
                errors.append(
                    "diagnostics[%d] schema_version must be %s, got %r"
                    % (index, self.schema_version, diag.get("schema_version"))
                )

        picked = sorted([d for d in emitted if d.get("code") == code], key=sort_key)
        snapshot_path = SNAPSHOTS_DIR / category / (code + ".json")
        if not snapshot_path.exists():
            errors.append("missing snapshot %s" % snapshot_path.relative_to(ROOT))
            return errors
        snapshot, snapshot_errors = load_single_snapshot(snapshot_path)
        if snapshot_errors:
            errors.extend(snapshot_errors)
            return errors
        want = [snapshot]
        for diag in picked:
            if diag.get("category") != category:
                errors.append("emitted category %r != %s" % (diag.get("category"), category))
        if picked != want:
            errors.append(
                "regenerated diagnostics != snapshot (picked %d, snapshot %d)"
                % (len(picked), len(want))
            )
            if picked and want:
                errors.append(
                    "first difference: emitted=%s snapshot=%s"
                    % (
                        json.dumps(picked[0], sort_keys=True)[:300],
                        json.dumps(want[0], sort_keys=True)[:300],
                    )
                )
            return errors

        rc, out, err = run_cmd(
            [
                str(self.binaries["themis-diag"]),
                "validate",
                "--registry",
                REGISTRY_REL,
                str(snapshot_path.relative_to(ROOT)),
            ]
        )
        if rc != 0:
            errors.append(
                "themis-diag validate rejected snapshot (rc=%d): %s"
                % (rc, (out + err).decode("utf-8", errors="replace").strip()[:300])
            )
        return errors

    # ---- negative validation cases ----------------------------------------

    def check_validation_negatives(self) -> list[tuple[str, list[str]]]:
        base = load_json(SNAPSHOTS_DIR / "type" / "TYP-MISMATCH.json")
        results = []
        with tempfile.TemporaryDirectory() as tmp:
            tmpdir = Path(tmp)
            mutations = [
                ("validate-unknown-code", lambda d: d.update(code="SYN-NOT-A-REGISTERED-CODE")),
                ("validate-unknown-severity", lambda d: d.update(severity="fatal")),
                ("validate-unknown-category", lambda d: d.update(category="semantic")),
                (
                    "validate-tampered-rendered",
                    lambda d: d.update(rendered=d["rendered"] + " [tampered]"),
                ),
                ("validate-wrong-schema-version", lambda d: d.update(schema_version="1.0")),
            ]
            for name, mutate in mutations:
                tampered = json.loads(json.dumps(base))
                mutate(tampered)
                path = tmpdir / (name + ".json")
                path.write_text(json.dumps(tampered, sort_keys=True), encoding="utf-8")
                rc, out, err = run_cmd(
                    [
                        str(self.binaries["themis-diag"]),
                        "validate",
                        "--registry",
                        REGISTRY_REL,
                        str(path),
                    ]
                )
                errors = []
                if rc != 1:
                    errors.append("expected exit 1, got %d" % rc)
                if not (out + err).strip():
                    errors.append("no rejection message on stdout/stderr")
                results.append((name, errors))
        return results

    # ---- DIAG-REMED-01 -----------------------------------------------------

    def check_remediation(self) -> list[str]:
        errors: list[str] = []
        fixture = load_json(FIXTURES / "remediation-grades.json")
        if fixture.get("schema_version") != self.schema_version:
            errors.append(
                "remediation fixture schema_version is not %s" % self.schema_version
            )
        examples = fixture.get("examples")
        if not isinstance(examples, list) or len(examples) != 4:
            errors.append("remediation fixture does not have four examples")
            return errors
        seen_grades = set()
        with tempfile.TemporaryDirectory() as tmp:
            tmpdir = Path(tmp)
            for index, example in enumerate(examples):
                grade = example.get("grade")
                remediation = example.get("remediation", {})
                if grade not in GRADES:
                    errors.append("example %d grade %r not in the four-grade enum" % (index, grade))
                seen_grades.add(grade)
                if remediation.get("applicability") != grade:
                    errors.append(
                        "example %d applicability %r != grade %r"
                        % (index, remediation.get("applicability"), grade)
                    )
                code = example.get("code")
                if code not in self.registry:
                    errors.append("example %d code %r not in the registry" % (index, code))
                span = remediation.get("span", {})
                if not (
                    isinstance(span.get("start_byte"), int)
                    and isinstance(span.get("end_byte"), int)
                ):
                    errors.append("example %d span offsets are not integers" % index)
                if not isinstance(remediation.get("replacement"), str):
                    errors.append("example %d replacement is not a string" % index)
                if errors:
                    continue
                diag = {
                    "schema_version": self.schema_version,
                    "code": code,
                    "severity": "error",
                    "category": self.registry[code]["category"],
                    "span": {
                        "file": "fixture.themis",
                        "start_byte": span["start_byte"],
                        "end_byte": span["end_byte"],
                        "start_line": 1,
                        "start_col": 1,
                        "end_line": 1,
                        "end_col": 1,
                    },
                    "subject": None,
                    "expected": [],
                    "actual": "fixture",
                    "constraints": [],
                    "related": [],
                    "remediation": remediation,
                }
                diag["rendered"] = rendered_formula(diag)
                path = tmpdir / ("grade_%d.json" % index)
                path.write_text(json.dumps(diag, sort_keys=True), encoding="utf-8")
                rc, out, err = run_cmd(
                    [
                        str(self.binaries["themis-diag"]),
                        "validate",
                        "--registry",
                        REGISTRY_REL,
                        str(path),
                    ]
                )
                if rc != 0:
                    errors.append(
                        "diagnostic for grade %s rejected (rc=%d): %s"
                        % (grade, rc, (out + err).decode("utf-8", errors="replace").strip()[:300])
                    )
        if seen_grades != set(GRADES):
            errors.append("grades covered %s != %s" % (sorted(seen_grades), sorted(GRADES)))
        return errors

    # ---- DIAG-LSP-01 / DIAG-SARIF-01 --------------------------------------

    def check_lsp(self, category: str, code: str) -> list[str]:
        errors: list[str] = []
        snapshot_rel = "tests/diagnostics/snapshots/%s/%s.json" % (category, code)
        original, snapshot_errors = load_single_snapshot(ROOT / snapshot_rel)
        if snapshot_errors:
            return snapshot_errors
        argv = [
            str(self.binaries["themis-diag"]),
            "project",
            "--format",
            "lsp",
            "--registry",
            REGISTRY_REL,
            snapshot_rel,
        ]
        rc1, out1, err1 = run_cmd(argv)
        rc2, out2, err2 = run_cmd(argv)
        if rc1 != 0 or rc2 != 0:
            return [
                "project lsp exit %d/%d: %s"
                % (rc1, rc2, (out1 + err1).decode("utf-8", errors="replace").strip()[:300])
            ]
        if out1 != out2:
            errors.append("project lsp stdout differs between two runs")
        lsp = json.loads(out1.decode("utf-8"))
        span = original["span"]
        expected_range = {
            "start": {
                "line": span["start_line"] - 1,
                "character": span["start_col"] - 1,
            },
            "end": {"line": span["end_line"] - 1, "character": span["end_col"] - 1},
        }
        if lsp.get("range") != expected_range:
            errors.append("LSP range is not the zero-based projection of span")
        if lsp.get("severity") != SEVERITIES.get(original["severity"]):
            errors.append("LSP severity is not the integer projection of severity")
        if lsp.get("code") != original["code"]:
            errors.append("LSP code mismatch")
        if lsp.get("source") != "themis-lang":
            errors.append("LSP source is not themis-lang")
        if lsp.get("message") != original["rendered"]:
            errors.append("LSP message does not equal rendered")
        if lsp.get("data") != original:
            errors.append("LSP data does not carry the internal diagnostic")
        related = original["related"]
        if related:
            info = lsp.get("relatedInformation")
            if not isinstance(info, list) or len(info) != len(related):
                errors.append("LSP relatedInformation count mismatch")
            else:
                for index, item in enumerate(related):
                    rel_span = item
                    rel_code = original["code"]
                    if "code" in item:
                        rel_span = item["span"]
                        rel_code = item["code"]
                    want_location = {
                        "uri": rel_span["file"],
                        "range": {
                            "start": {
                                "line": rel_span["start_line"] - 1,
                                "character": rel_span["start_col"] - 1,
                            },
                            "end": {
                                "line": rel_span["end_line"] - 1,
                                "character": rel_span["end_col"] - 1,
                            },
                        },
                    }
                    entry = info[index]
                    if entry.get("location") != want_location:
                        errors.append("LSP relatedInformation[%d] location mismatch" % index)
                    if entry.get("message") != "related: %s" % rel_code:
                        errors.append("LSP relatedInformation[%d] message mismatch" % index)
        elif "relatedInformation" in lsp:
            errors.append("LSP relatedInformation present with empty related")
        if errors:
            return errors

        with tempfile.TemporaryDirectory() as tmp:
            projected = Path(tmp) / "lsp.json"
            projected.write_bytes(out1)
            rc, out, err = run_cmd(
                [
                    str(self.binaries["themis-diag"]),
                    "unproject",
                    "--format",
                    "lsp",
                    str(projected),
                ]
            )
            if rc != 0:
                return [
                    "unproject lsp exit %d: %s"
                    % (rc, (out + err).decode("utf-8", errors="replace").strip()[:300])
                ]
            document = json.loads(out.decode("utf-8"))
            if document.get("schema_version") != self.schema_version:
                errors.append(
                    "unproject lsp document schema_version is not %s" % self.schema_version
                )
            items = document.get("diagnostics", [])
            if items != [original]:
                errors.append("unproject lsp is not deep-equal to the original snapshot")
        return errors

    def check_sarif(self, category: str, code: str) -> list[str]:
        errors: list[str] = []
        snapshot_rel = "tests/diagnostics/snapshots/%s/%s.json" % (category, code)
        original, snapshot_errors = load_single_snapshot(ROOT / snapshot_rel)
        if snapshot_errors:
            return snapshot_errors
        argv = [
            str(self.binaries["themis-diag"]),
            "project",
            "--format",
            "sarif",
            "--registry",
            REGISTRY_REL,
            snapshot_rel,
        ]
        rc1, out1, err1 = run_cmd(argv)
        rc2, out2, err2 = run_cmd(argv)
        if rc1 != 0 or rc2 != 0:
            return [
                "project sarif exit %d/%d: %s"
                % (rc1, rc2, (out1 + err1).decode("utf-8", errors="replace").strip()[:300])
            ]
        if out1 != out2:
            errors.append("project sarif stdout differs between two runs")
        log = json.loads(out1.decode("utf-8"))
        if not log.get("$schema", "").endswith("sarif-schema-2.1.0.json"):
            errors.append("SARIF $schema is not the 2.1.0 schema")
        if log.get("version") != "2.1.0":
            errors.append("SARIF version is not 2.1.0")
        runs = log.get("runs", [])
        if len(runs) != 1:
            return errors + ["SARIF log must have one run"]
        run = runs[0]
        rules = run.get("tool", {}).get("driver", {}).get("rules", [])
        if [rule.get("id") for rule in rules] != [code]:
            errors.append("SARIF rules must contain one entry for %s" % code)
        results = run.get("results", [])
        if len(results) != 1:
            return errors + ["SARIF run must have one result"]
        result = results[0]
        span = original["span"]
        if result.get("ruleId") != code:
            errors.append("SARIF ruleId mismatch")
        if result.get("level") != SARIF_LEVELS.get(original["severity"]):
            errors.append("SARIF level is not the projection of severity")
        if result.get("message", {}).get("text") != original["rendered"]:
            errors.append("SARIF message.text does not equal rendered")
        want_location = {
            "physicalLocation": {
                "artifactLocation": {"uri": span["file"]},
                "region": {
                    "startLine": span["start_line"],
                    "startColumn": span["start_col"],
                    "endLine": span["end_line"],
                    "endColumn": span["end_col"],
                },
            }
        }
        locations = result.get("locations", [])
        if len(locations) != 1 or locations[0] != want_location:
            errors.append("SARIF locations[0] is not the one-based projection of span")
        if result.get("properties") != original:
            errors.append("SARIF properties does not carry the internal diagnostic")
        related = original["related"]
        if related:
            locations = result.get("relatedLocations")
            if not isinstance(locations, list) or len(locations) != len(related):
                errors.append("SARIF relatedLocations count mismatch")
            else:
                for index, item in enumerate(related):
                    rel_span = item
                    rel_code = original["code"]
                    if "code" in item:
                        rel_span = item["span"]
                        rel_code = item["code"]
                    entry = locations[index]
                    if entry.get("id") != index + 1:
                        errors.append("SARIF relatedLocations[%d] id mismatch" % index)
                    want_physical = {
                        "artifactLocation": {"uri": rel_span["file"]},
                        "region": {
                            "startLine": rel_span["start_line"],
                            "startColumn": rel_span["start_col"],
                            "endLine": rel_span["end_line"],
                            "endColumn": rel_span["end_col"],
                        },
                    }
                    if entry.get("physicalLocation") != want_physical:
                        errors.append("SARIF relatedLocations[%d] location mismatch" % index)
                    if entry.get("message", {}).get("text") != "related: %s" % rel_code:
                        errors.append("SARIF relatedLocations[%d] message mismatch" % index)
        elif "relatedLocations" in result:
            errors.append("SARIF relatedLocations present with empty related")
        remediation = original["remediation"]
        if remediation is not None:
            fixes = result.get("fixes")
            if not isinstance(fixes, list) or len(fixes) != 1:
                errors.append("SARIF fixes missing for a diagnostic with remediation")
            else:
                fix = fixes[0]
                changes = fix.get("artifactChanges", [])
                if len(changes) != 1:
                    errors.append("SARIF fix must have one artifactChange")
                else:
                    change = changes[0]
                    uri = remediation["span"].get("file", span["file"])
                    replacements = change.get("replacements", [])
                    want_change = {
                        "artifactLocation": {"uri": uri},
                        "replacements": [
                            {
                                "deletedRegion": {
                                    "charOffset": remediation["span"]["start_byte"],
                                    "charLength": remediation["span"]["end_byte"]
                                    - remediation["span"]["start_byte"],
                                },
                                "insertedContent": {"text": remediation["replacement"]},
                            }
                        ],
                    }
                    if change != want_change:
                        errors.append("SARIF fix artifactChange mismatch")
                    if replacements and replacements[0].get("deletedRegion", {}).get(
                        "charOffset"
                    ) != remediation["span"]["start_byte"]:
                        errors.append("SARIF fix charOffset mismatch")
                if fix.get("properties", {}).get("applicability") != remediation[
                    "applicability"
                ]:
                    errors.append("SARIF fix applicability mismatch")
        elif "fixes" in result:
            errors.append("SARIF fixes present with null remediation")
        if errors:
            return errors

        with tempfile.TemporaryDirectory() as tmp:
            projected = Path(tmp) / "sarif.json"
            projected.write_bytes(out1)
            rc, out, err = run_cmd(
                [
                    str(self.binaries["themis-diag"]),
                    "unproject",
                    "--format",
                    "sarif",
                    str(projected),
                ]
            )
            if rc != 0:
                return [
                    "unproject sarif exit %d: %s"
                    % (rc, (out + err).decode("utf-8", errors="replace").strip()[:300])
                ]
            document = json.loads(out.decode("utf-8"))
            if document.get("schema_version") != self.schema_version:
                errors.append(
                    "unproject sarif document schema_version is not %s" % self.schema_version
                )
            items = document.get("diagnostics", [])
            if items != [original]:
                errors.append("unproject sarif is not deep-equal to the original snapshot")
        return errors

    # ---- runtime-check record ---------------------------------------------

    def check_runtime_check(self) -> list[tuple[str, list[str]]]:
        results = []
        fixture_rel = "spec/diagnostics/fixtures/runtime-check-record.json"
        rc, out, err = run_cmd(
            [
                str(self.binaries["themis-diag"]),
                "runtime-check",
                "--registry",
                REGISTRY_REL,
                "--check",
                fixture_rel,
            ]
        )
        errors = []
        if rc != 0:
            errors.append(
                "valid runtime-check record rejected (rc=%d): %s"
                % (rc, (out + err).decode("utf-8", errors="replace").strip()[:300])
            )
        results.append(("runtime-check-valid", errors))

        record = load_json(ROOT / fixture_rel)
        record.pop("evidence_ref", None)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "missing_evidence_ref.json"
            path.write_text(json.dumps(record, sort_keys=True), encoding="utf-8")
            rc, out, err = run_cmd(
                [
                    str(self.binaries["themis-diag"]),
                    "runtime-check",
                    "--registry",
                    REGISTRY_REL,
                    "--check",
                    str(path),
                ]
            )
            errors = []
            if rc != 1:
                errors.append("expected exit 1 for missing evidence_ref, got %d" % rc)
            if not (out + err).strip():
                errors.append("no rejection message for missing evidence_ref")
            results.append(("runtime-check-missing-evidence-ref", errors))
        return results


def main() -> int:
    registry = load_json(REGISTRY_PATH)
    registry_codes = {entry["code"]: entry for entry in registry["codes"]}
    library_only = load_json(LIBRARY_ONLY_PATH)

    problems: list[str] = []
    schema_version = registry.get("schema_version")
    if not isinstance(schema_version, str) or not schema_version:
        problems.append("registry schema_version is missing or invalid")
    if len(registry_codes) != len(registry["codes"]):
        problems.append("registry has duplicate code entries")
    for code in library_only:
        if code not in registry_codes:
            problems.append("library-only code %s is not in the registry" % code)

    cases: list[tuple[str, Path]] = []
    for category in CATEGORIES:
        category_dir = CASES_DIR / category
        if not category_dir.is_dir():
            problems.append("missing cases category directory %s" % category)
            continue
        for case_path in sorted(category_dir.glob("*.json")):
            cases.append((category, case_path))
    case_codes = {path.stem for _, path in cases}
    snapshot_codes = {path.stem for path in SNAPSHOTS_DIR.rglob("*.json")}
    expected_reachable = set(registry_codes) - set(library_only)
    if case_codes != expected_reachable:
        problems.append(
            "case codes differ from registry minus library-only: missing=%s extra=%s"
            % (sorted(expected_reachable - case_codes), sorted(case_codes - expected_reachable))
        )
    if snapshot_codes != case_codes:
        problems.append(
            "snapshot codes differ from case codes: missing=%s extra=%s"
            % (sorted(case_codes - snapshot_codes), sorted(snapshot_codes - case_codes))
        )
    if problems:
        for problem in problems:
            print("FAIL registry: %s" % problem)
        print("FAIL 0 CASES PASS")
        return 1

    binaries = build_binaries()
    suite = Suite(binaries, registry)

    for category, case_path in cases:
        suite.record(
            "snapshot %s/%s" % (category, case_path.stem),
            suite.check_snapshot_case(category, case_path),
        )
    for name, errors in suite.check_validation_negatives():
        suite.record(name, errors)
    suite.record("remediation-four-grades", suite.check_remediation())
    for category, code in ROUND_TRIP_CODES:
        suite.record("lsp %s" % code, suite.check_lsp(category, code))
    for category, code in ROUND_TRIP_CODES:
        suite.record("sarif %s" % code, suite.check_sarif(category, code))
    for name, errors in suite.check_runtime_check():
        suite.record(name, errors)

    snapshot_counts = {category: 0 for category in CATEGORIES}
    library_counts = {category: 0 for category in CATEGORIES}
    registry_counts = {category: 0 for category in CATEGORIES}
    for code, entry in registry_codes.items():
        registry_counts[entry["category"]] += 1
        if code in library_only:
            library_counts[entry["category"]] += 1
        else:
            snapshot_counts[entry["category"]] += 1
    for category in CATEGORIES:
        extra = SNAPSHOTS_DIR / category
        actual = len(list(extra.glob("*.json"))) if extra.is_dir() else 0
        if actual != snapshot_counts[category]:
            suite.failures.append(
                (
                    "count %s" % category,
                    [
                        "snapshot files on disk %d != expected %d"
                        % (actual, snapshot_counts[category])
                    ],
                )
            )

    print("Category          Registry  Snapshots  Library-only")
    for category in CATEGORIES:
        print(
            "%-18s %8d %10d %13d"
            % (
                category,
                registry_counts[category],
                snapshot_counts[category],
                library_counts[category],
            )
        )
    print(
        "%-18s %8d %10d %13d"
        % (
            "TOTAL",
            sum(registry_counts.values()),
            sum(snapshot_counts.values()),
            sum(library_counts.values()),
        )
    )
    print("library-only: %s" % ", ".join(sorted(library_only)))

    if suite.failures:
        for name, errors in suite.failures:
            for error in errors:
                print("FAIL %s: %s" % (name, error))
        print("FAIL %d CASES PASS, %d CASES FAIL" % (suite.cases_passed, len(suite.failures)))
        return 1
    print("ALL %d CASES PASS" % suite.cases_passed)
    return 0


if __name__ == "__main__":
    sys.exit(main())
