# SPDX-License-Identifier: Apache-2.0
"""Independent conformance suite for the Stage F runtime-evolution profile
(WP-19) and the external supervisor.

Run from any directory:

    python3 tests/runtime-evolution/run_runtime_evolution_suite.py

The suite drives the released `themis-runtime-demo` binary, the external
`themis-supervisor` binary with the stub worker, and a small QA probe built
from tests/runtime-evolution/probe against the public library API.  It
validates every emitted record against
spec/runtime/themis-runtime-evolution.schema.json with a small in-file
validator and evaluates the POL-ROLLBACK-READINESS conditions of
spec/runtime/themis-runtime-evolution.md section 5.

ASCII only, Python standard library only.  Writes deterministic RESULTS.json
and RESULTS.md next to this script (no timestamps, no absolute paths).
"""

from __future__ import annotations

import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SCHEMA_PATH = ROOT / "spec" / "runtime" / "themis-runtime-evolution.schema.json"
FIXTURES_DIR = ROOT / "spec" / "runtime" / "fixtures"
DEPLOYMENT_FIXTURE = FIXTURES_DIR / "deployment-record.json"
COMPILER_DIR = ROOT / "compiler"
RUNTIME_DEMO = COMPILER_DIR / "target" / "debug" / "themis-runtime-demo"
SUPERVISOR_BIN = COMPILER_DIR / "target" / "debug" / "themis-supervisor"
STUB_BIN = COMPILER_DIR / "target" / "debug" / "themis-supervisor-stub"
THEMIS_BUILD_BIN = COMPILER_DIR / "target" / "debug" / "themis-build"
PROBE_MANIFEST = HERE / "probe" / "Cargo.toml"

MODULE_ID = "fixture.revevo.order"
G1 = "fixture.revevo.order@g1"
G2 = "fixture.revevo.order@g2"
G3 = "fixture.revevo.order@g3"

TMP_ROOT = ""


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
    # Always build (incremental, fast) so the suite never tests a stale binary.
    run_cargo(
        ["build", "-p", "themis-runtime", "-p", "themis-supervisor"],
        COMPILER_DIR,
    )
    for path in (RUNTIME_DEMO, SUPERVISOR_BIN, STUB_BIN):
        if not path.exists():
            raise SystemExit("missing binary after build: %s" % path)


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
    probe = target_dir / "debug" / "runtime-evolution-qa-probe"
    if not probe.exists():
        raise SystemExit("probe binary missing after build")
    return probe


def probe(probe_bin: Path, scenario: str, arg: str | None = None) -> dict:
    cmd = [str(probe_bin), scenario]
    if arg is not None:
        cmd.append(arg)
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    if result.returncode != 0:
        raise CaseFailure(
            "probe %s failed rc=%s: %s" % (scenario, result.returncode, result.stderr.strip())
        )
    line = result.stdout.strip().splitlines()[-1]
    return json.loads(line)


# ---------------------------------------------------------------------------
# JSON Schema validator (draft 2020-12 subset used by the runtime schema)
# ---------------------------------------------------------------------------


class SchemaValidator:
    def __init__(self, schema: dict) -> None:
        self.root = schema
        self.defs = schema.get("$defs", {})

    def validate(self, instance, schema: dict | None = None, path: str = "$") -> list[str]:
        if schema is None:
            schema = self.root
        errors: list[str] = []
        if "$ref" in schema:
            ref = schema["$ref"]
            if not ref.startswith("#/$defs/"):
                return ["%s: unsupported $ref %s" % (path, ref)]
            name = ref[len("#/$defs/"):]
            if name not in self.defs:
                return ["%s: unknown $ref %s" % (path, ref)]
            return self.validate(instance, self.defs[name], path)
        if "oneOf" in schema:
            matches = 0
            last_errors: list[str] = []
            for branch in schema["oneOf"]:
                branch_errors = self.validate(instance, branch, path)
                if not branch_errors:
                    matches += 1
                else:
                    last_errors = branch_errors
            if matches != 1:
                return ["%s: expected exactly one matching branch, got %d (%s)" % (
                    path, matches, last_errors[0] if last_errors else "")]
            return []
        if "const" in schema and instance != schema["const"]:
            errors.append("%s: expected const %r" % (path, schema["const"]))
        if "enum" in schema and instance not in schema["enum"]:
            errors.append("%s: value %r not in enum" % (path, instance))
        expected = schema.get("type")
        if expected is not None:
            if not self.type_ok(instance, expected):
                errors.append("%s: expected type %s" % (path, expected))
                return errors
        if isinstance(instance, dict):
            for key in schema.get("required", []):
                if key not in instance:
                    errors.append("%s: missing required member %s" % (path, key))
            props = schema.get("properties", {})
            if schema.get("additionalProperties") is False:
                for key in instance:
                    if key not in props:
                        errors.append("%s: unknown member %s" % (path, key))
            for key, sub in props.items():
                if key in instance:
                    errors.extend(self.validate(instance[key], sub, "%s.%s" % (path, key)))
        if isinstance(instance, str):
            if "minLength" in schema and len(instance) < schema["minLength"]:
                errors.append("%s: shorter than minLength" % path)
            if "pattern" in schema and re.fullmatch(schema["pattern"], instance) is None:
                errors.append("%s: does not match pattern `%s`" % (path, schema["pattern"]))
        if isinstance(instance, (int, float)) and not isinstance(instance, bool):
            if "minimum" in schema and instance < schema["minimum"]:
                errors.append("%s: below minimum %s" % (path, schema["minimum"]))
        if isinstance(instance, list):
            if "minItems" in schema and len(instance) < schema["minItems"]:
                errors.append("%s: fewer than minItems" % path)
            if schema.get("uniqueItems"):
                encoded = [json.dumps(item, sort_keys=True) for item in instance]
                if len(encoded) != len(set(encoded)):
                    errors.append("%s: duplicate items" % path)
            if "items" in schema:
                for index, item in enumerate(instance):
                    errors.extend(self.validate(item, schema["items"], "%s[%d]" % (path, index)))
        return errors

    @staticmethod
    def type_ok(instance, expected) -> bool:
        if isinstance(expected, list):
            return any(SchemaValidator.type_ok(instance, e) for e in expected)
        if expected == "object":
            return isinstance(instance, dict)
        if expected == "array":
            return isinstance(instance, list)
        if expected == "string":
            return isinstance(instance, str)
        if expected == "boolean":
            return isinstance(instance, bool)
        if expected == "integer":
            return isinstance(instance, int) and not isinstance(instance, bool)
        if expected == "number":
            return isinstance(instance, (int, float)) and not isinstance(instance, bool)
        if expected == "null":
            return instance is None
        return False


# ---------------------------------------------------------------------------
# POL-ROLLBACK-READINESS input conditions (THEMIS-REVEVO-001 section 5 and
# spec/policy/themis-promotion-policy.md rule POL-ROLLBACK-READINESS)
# ---------------------------------------------------------------------------


def evaluate_policy_rollback_readiness(
    evidence: dict | None,
    evaluated_artifact_digest: str,
    rollback_target_generation: str,
) -> tuple[bool, list[str]]:
    if not evidence:
        return False, ["runtime_evidence_missing"]
    reasons: list[str] = []
    if evidence.get("runtime_evidence_version") != "0.0.1":
        reasons.append("unsupported_runtime_evidence_version")
    build_hash = evidence.get("build_artifact_hash", {})
    if build_hash.get("digest") != evaluated_artifact_digest:
        reasons.append("artifact_hash_mismatch")
    generations = evidence.get("module_generations", [])
    current_entries = [g for g in generations if g.get("state") == "current"]
    if not current_entries:
        reasons.append("rollback_target_not_retained")
    current_generation = current_entries[0]["generation"] if current_entries else None
    retained_target = any(
        g.get("generation") == rollback_target_generation and g.get("state") in ("current", "old")
        for g in generations
    )
    if not retained_target:
        reasons.append("rollback_target_not_retained")
    replacements = evidence.get("replacement_events", [])
    if not any(
        e.get("to_generation") == current_generation or e.get("from_generation") == current_generation
        for e in replacements
    ):
        reasons.append("no_replacement_event")
    rollbacks = evidence.get("rollback_events", [])
    rollback_observed = any(
        rb.get("result") == "succeeded"
        or (
            rb.get("result") == "failed_not_available"
            and rb.get("state_migration") == "irreversible_no_reverse"
        )
        for rb in rollbacks
    )
    if not rollback_observed:
        reasons.append("rollback_not_observed")
    events = evidence.get("supervisor_events", [])
    kinds = {e.get("event") for e in events}
    if "fault_injection" not in kinds or "recovery" not in kinds:
        reasons.append("supervisor_evidence_incomplete")
    return len(reasons) == 0, reasons


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_hex(path.read_bytes())


def ck(checks: list[str], condition: bool, text: str) -> None:
    if not condition:
        raise CaseFailure(text)
    checks.append("ok: " + text)


def has_path_detail(details: list[str], path: str, needle: str) -> bool:
    return any(("%s: %s" % (path, needle)) in detail for detail in details)


def json_records(outcome: dict) -> list[dict]:
    records = []
    for raw in outcome.get("records", []):
        text = raw.strip()
        if text.startswith("{"):
            records.append(json.loads(text))
    return records


def record_kinds(outcome: dict) -> dict:
    grouped: dict[str, list[dict]] = {}
    for record in json_records(outcome):
        grouped.setdefault(record.get("record_kind", ""), []).append(record)
    return grouped


def write_spec_file(directory: Path, generation: str, payload: bytes) -> Path:
    payload_name = generation.replace("@", "_").replace(".", "_") + ".payload"
    (directory / payload_name).write_bytes(payload)
    spec = {
        "generation": generation,
        "tier": "L4",
        "carrier": "bytecode",
        "tir_hash": sha256_hex(generation.encode()),
        "bytecode_version": "0.0.2",
        "artifacts": [
            {"artifact_kind": "bytecode_container", "path": payload_name}
        ],
        "retained_for_rollback": True,
    }
    path = directory / ("spec-%s.json" % generation.replace("@", "_").replace(".", "_"))
    path.write_text(json.dumps(spec))
    return path


def write_native_spec_file(directory: Path, generation: str, payload: bytes) -> Path:
    """Archive spec for an L2 aot_native generation (native_object payload)."""
    payload_name = generation.replace("@", "_").replace(".", "_") + ".native"
    (directory / payload_name).write_bytes(payload)
    spec = {
        "generation": generation,
        "tier": "L2",
        "carrier": "aot_native",
        "tir_hash": sha256_hex(generation.encode()),
        "bytecode_version": None,
        "artifacts": [
            {"artifact_kind": "native_object", "path": payload_name}
        ],
        "retained_for_rollback": True,
    }
    path = directory / ("spec-native-%s.json" % generation.replace("@", "_").replace(".", "_"))
    path.write_text(json.dumps(spec))
    return path


NATIVE_TIR_TEMPLATE = """{"canonical_form_version":"0.0.9","module":{"aliasing":"tree_borrows","declarations":[{"function_id":"f0","kind":"fn","name":"themis_main","symbol_id":"sym.native.exec.answer"}],"export_table":{"exports":[{"export_name":"themis_main","kind":"fn","signature":{"params":[],"result":{"kind":"i64"}},"symbol_id":"sym.native.exec.answer","version":1}],"schema_version":"0.0.9"},"functions":[{"arguments":[],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"themis_main","effects":[],"entry_block":"b0","generic_params":[],"id":"f0","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v0","kind":"const","type":{"kind":"i64"},"value":__VALUE__}],"terminator":{"kind":"return","value":"v0"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[],"result":{"kind":"i64"}},"symbol_id":"sym.native.exec.answer","visibility":"public"}],"generation_id":"__GENERATION__","metadata":{"compile_time_budgets":{"const_eval_fuel":{"limit":1000000,"source":"default"},"recursion_depth":{"limit":128,"source":"default"},"type_length":{"limit":1048576,"source":"default"}},"monomorphization_caps":{"build_time_seconds":{"limit":300,"source":"default"},"code_size_bytes":{"limit":67108864,"source":"default"},"instantiation_depth":{"limit":128,"source":"default"},"specializations_per_item":{"limit":1024,"source":"default"}},"specializations":[]},"module_id":"__MODULE__","module_name":"m"},"source_revision":"fixture:native-exec","tir_schema_version":"0.0.9"}"""


def write_native_tir(directory: Path, module_id: str, generation: str, value: int) -> Path:
    """Canonical TIR 0.0.9 document with one themis_main () -> i64 function."""
    text = (
        NATIVE_TIR_TEMPLATE.replace("__MODULE__", module_id)
        .replace("__GENERATION__", generation)
        .replace("__VALUE__", str(value))
    )
    path = directory / ("%s.tir.json" % generation.replace("@", "_").replace(".", "_"))
    path.write_text(text)
    return path


def ensure_native_toolchain() -> bool:
    """Build themis-build when the pinned macOS ARM64 toolchain is present."""
    if sys.platform != "darwin" or platform.machine() not in ("arm64", "aarch64"):
        return False
    clang = subprocess.run(
        ["/usr/bin/clang", "--version"], capture_output=True, text=True
    )
    if clang.returncode != 0 or "Apple clang version 21.0.0" not in clang.stdout:
        return False
    result = subprocess.run(
        ["cargo", "build", "-p", "themis-llvm", "--bin", "themis-build", "--quiet"],
        cwd=str(COMPILER_DIR),
        env=cargo_env(),
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise CaseFailure(
            "themis-build could not be built: %s"
            % ((result.stderr.strip() or result.stdout.strip())[-300:])
        )
    if not THEMIS_BUILD_BIN.is_file():
        raise CaseFailure("themis-build binary is missing after the build")
    return True


def build_native_executable(
    directory: Path, module_id: str, generation: str, value: int, name: str
) -> Path:
    """Build a real Mach-O executable from canonical TIR with themis-build."""
    tir = write_native_tir(directory, module_id, generation, value)
    exe = directory / name
    result = subprocess.run(
        [str(THEMIS_BUILD_BIN), "--tir", str(tir), "-o", str(exe)],
        cwd=str(directory),
        capture_output=True,
        text=True,
        timeout=180,
    )
    if result.returncode != 0 or not exe.is_file():
        raise CaseFailure(
            "themis-build failed for %s: %s"
            % (generation, (result.stderr.strip() or result.stdout.strip())[-300:])
        )
    return exe


def worker_args(extra: str = "") -> str:
    base = (
        "--module-id fixture.revevo.order "
        "--state-store-dir {durable_dir}/state-store "
        "--generation {generation} --checkpoint {checkpoint}"
    )
    return (base + " " + extra).strip()


def supervisor_run(
    directory: Path,
    durable_dir: Path,
    script_text: str,
    evidence_out: Path,
    *,
    init_spec: Path | None = None,
    retains: list[Path] = (),
    deployment: Path | None = DEPLOYMENT_FIXTURE,
    extra_worker: str = "",
    extra_args: list[str] = (),
) -> tuple[subprocess.CompletedProcess, Path]:
    directory.mkdir(parents=True, exist_ok=True)
    script = directory / "script.txt"
    script.write_text(script_text)
    cmd = [
        str(SUPERVISOR_BIN),
        "run",
        "--worker",
        str(STUB_BIN),
        "--worker-args",
        worker_args(extra_worker),
        "--durable-dir",
        str(durable_dir),
        "--evidence-out",
        str(evidence_out),
        "--module-id",
        MODULE_ID,
        "--script",
        str(script),
    ]
    if init_spec is not None:
        cmd += ["--init-spec", str(init_spec)]
    for path in retains:
        cmd += ["--retain", str(path)]
    if deployment is not None:
        cmd += ["--deployment", str(deployment)]
    cmd += list(extra_args)
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
    return result, evidence_out


def supervisor_serve_cmd(
    durable_dir: Path,
    evidence_out: Path,
    *,
    init_spec: Path,
    retains: list[Path],
    probes: str,
    interval: str,
    probe_timeout: str = "1500",
    worker_extra: str = "",
    ready_file: Path | None = None,
) -> list[str]:
    cmd = [
        str(SUPERVISOR_BIN),
        "serve",
        "--worker",
        str(STUB_BIN),
        "--worker-args",
        worker_args(worker_extra),
        "--durable-dir",
        str(durable_dir),
        "--evidence-out",
        str(evidence_out),
        "--module-id",
        MODULE_ID,
        "--init-spec",
        str(init_spec),
        "--deployment",
        str(DEPLOYMENT_FIXTURE),
        "--supervisor-id",
        "supervisor-01",
        "--probes",
        probes,
        "--probe-interval-ms",
        interval,
        "--probe-timeout-ms",
        probe_timeout,
    ]
    for path in retains:
        cmd += ["--retain", str(path)]
    if ready_file is not None:
        cmd += ["--ready-file", str(ready_file)]
    return cmd


def pid_alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


def wait_until(predicate, timeout_s: float, step_s: float = 0.02) -> bool:
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        if predicate():
            return True
        time.sleep(step_s)
    return predicate()


# ---------------------------------------------------------------------------
# Suite state
# ---------------------------------------------------------------------------


class Suite:
    def __init__(self) -> None:
        self.validator: SchemaValidator | None = None
        self.probe_bin: Path | None = None
        self.demo_outcomes: dict[str, dict] = {}
        self.demo_changed = False
        self.saved_evidence: dict[str, dict] = {}
        self.saved_state: dict[str, dict] = {}
        self.supervisor_evidence_files: list[Path] = []
        self.case_dir = lambda case_id: Path(TMP_ROOT) / case_id

    def load_demo(self) -> dict[str, dict]:
        if not self.demo_outcomes:
            result = subprocess.run(
                [str(RUNTIME_DEMO), "--all"], capture_output=True, text=True, timeout=120
            )
            if result.returncode != 0:
                raise CaseFailure(
                    "themis-runtime-demo --all rc=%s stderr=%s"
                    % (result.returncode, result.stderr.strip())
                )
            for line in result.stdout.splitlines():
                if line.strip():
                    outcome = json.loads(line)
                    self.demo_outcomes[outcome["fixture_id"]] = outcome
            # Second run must produce identical stdout.
            again = subprocess.run(
                [str(RUNTIME_DEMO), "--all"], capture_output=True, text=True, timeout=120
            )
            self.demo_changed = again.stdout != result.stdout
        return self.demo_outcomes

    def fixture_outcome(self, fixture_id: str) -> dict:
        outcome = self.load_demo()[fixture_id]
        if not outcome.get("passed"):
            raise CaseFailure("fixture %s reported passed=false: %s" % (fixture_id, outcome.get("details")))
        return outcome


SUITE = Suite()


# ---------------------------------------------------------------------------
# LOAD / MIG fixture cases
# ---------------------------------------------------------------------------


def validate_records(checks: list[str], outcome: dict, label: str) -> dict:
    grouped = record_kinds(outcome)
    json_checked = 0
    for record in json_records(outcome):
        errors = SUITE.validator.validate(record)
        if errors:
            raise CaseFailure("%s record %s invalid: %s" % (label, record.get("record_kind"), errors[0]))
        json_checked += 1
    ck(checks, json_checked > 0, "%s emits %d schema-valid JSON record(s)" % (label, json_checked))
    return grouped


def case_c01_load01(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("LOAD-01")
    grouped = validate_records(checks, outcome, "LOAD-01")
    details = outcome["details"]
    ck(checks, any("generation name is fixture.revevo.order@g1" in d for d in details), "LOAD-01 generation is fixture.revevo.order@g1")
    ck(checks, any("current generation is @g1" in d for d in details), "LOAD-01 generation 1 is current")
    ck(checks, any("dispatch target_symbol is f.place" in d for d in details), "LOAD-01 dispatch slot installed")
    ck(checks, any("call returns 1" in d for d in details), "LOAD-01 call executes generation 1")
    evidence = grouped.get("themis.runtime_evidence.v1", [])
    ck(checks, len(evidence) >= 1, "LOAD-01 emits runtime evidence")
    ev = evidence[0]
    ck(checks, ev["evidence_class"] == "test", "evidence class is test")
    ck(checks, any(g["generation"] == G1 and g["state"] == "current" for g in ev["module_generations"]), "evidence records current generation @g1")
    ck(checks, any(e["outcome"] == "committed" and e["to_generation"] == G1 for e in ev["replacement_events"]), "evidence records committed replacement event")
    manifests = grouped.get("themis.reloadable_unit_manifest.v1", [])
    ck(checks, len(manifests) == 1 and manifests[0]["module_id"] == "fixture.revevo.order", "manifest identity matches TIR module_id")
    ck(checks, manifests[0]["generation"] == "fixture.revevo.order@g1", "manifest generation matches header")
    ck(checks, manifests[0]["tier"] == "L4" and manifests[0]["carrier"] == "bytecode", "manifest tier L4 bytecode carrier")


def case_c02_load02(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("LOAD-02")
    grouped = validate_records(checks, outcome, "LOAD-02")
    details = outcome["details"]
    for path in ("vm", "native"):
        ck(checks, has_path_detail(details, path, "g2 is current"), "LOAD-02 %s path: hot-reload makes @g2 current while frame live" % path)
        ck(checks, has_path_detail(details, path, "new call enters g2 and returns 2"), "LOAD-02 %s path: new call enters @g2" % path)
        ck(checks, has_path_detail(details, path, "live frame completes on g1 and returns 1"), "LOAD-02 %s path: live frame completes on @g1" % path)
        ck(checks, has_path_detail(details, path, "report resource category is stack_frame"), "LOAD-02 %s path: registry report lists live stack_frame handle" % path)
        ck(checks, has_path_detail(details, path, "report reclaimable is false"), "LOAD-02 %s path: old generation not reclaimable while frame live" % path)
        ck(checks, has_path_detail(details, path, "unload error message contains REV-E-REACHABLE"), "LOAD-02 %s path: unload rejected with REV-E-REACHABLE" % path)
        ck(checks, has_path_detail(details, path, "old g1 still present after rejected unload"), "LOAD-02 %s path: old generation retained after rejected unload" % path)
        ck(checks, has_path_detail(details, path, "report empty and reclaimable after release"), "LOAD-02 %s path: empty report after frame release" % path)
        ck(checks, has_path_detail(details, path, "quiesce accepted"), "LOAD-02 %s path: quiescence accepted after drain" % path)
        ck(checks, has_path_detail(details, path, "g1 reclaimed flag is true"), "LOAD-02 %s path: old generation reclaimed only after release and quiesce" % path)
        ck(checks, has_path_detail(details, path, "evidence records the expected carrier and tier"), "LOAD-02 %s path: evidence records the expected carrier and tier" % path)
    reports = grouped.get("themis.reachability_report.v1", [])
    ck(checks, len(reports) == 2 and all(not r["reclaimable"] and any(x["category"] == "stack_frame" for x in r["reachable_resources"]) for r in reports), "reachability report record carries the stack_frame hold on both paths")
    quiesce = grouped.get("themis.quiescence_record.v1", [])
    ck(checks, any(q["accepted"] and q["quiescence_level"] == "generation" for q in quiesce), "VM path quiescence record accepted at generation level")
    ck(checks, any(q["accepted"] and q["quiescence_level"] == "version" for q in quiesce), "native path quiescence record accepted at version level")
    evidences = grouped.get("themis.runtime_evidence.v1", [])
    ck(checks, len(evidences) == 2, "LOAD-02 emits one runtime evidence record per execution path")
    ck(checks, all(any(e["outcome"] == "committed" and e["to_generation"] == G2 for e in ev["replacement_events"]) for ev in evidences), "evidence records committed replacement to @g2 on both paths")
    carriers = {g["carrier"] for ev in evidences for g in ev["module_generations"]}
    ck(checks, carriers == {"bytecode", "aot_native"}, "LOAD-02 executes on both the VM bytecode and native carriers")


def case_c03_load03(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("LOAD-03")
    grouped = validate_records(checks, outcome, "LOAD-03")
    details = outcome["details"]
    for path in ("vm", "native"):
        ck(checks, has_path_detail(details, path, "third load error message contains BC-GEN-THIRD-LOAD"), "LOAD-03 %s path: third load fails closed with BC-GEN-THIRD-LOAD" % path)
        ck(checks, has_path_detail(details, path, "evidence has one rejected_third_generation event"), "LOAD-03 %s path: evidence records rejected_third_generation event" % path)
        ck(checks, has_path_detail(details, path, "rejected event rejection_code is BC-GEN-THIRD-LOAD"), "LOAD-03 %s path: rejected event carries BC-GEN-THIRD-LOAD" % path)
        ck(checks, has_path_detail(details, path, "g1 not reclaimed"), "LOAD-03 %s path: no purge-and-kill, g1 not reclaimed" % path)
        ck(checks, has_path_detail(details, path, "live frame still invokes g1 and returns 1"), "LOAD-03 %s path: live frame continues to completion on g1" % path)
        ck(checks, has_path_detail(details, path, "rejected g3 was not installed"), "LOAD-03 %s path: third generation not installed" % path)
        ck(checks, has_path_detail(details, path, "g1 reclaims after release and quiesce"), "LOAD-03 %s path: g1 reclaims after release and quiesce" % path)
        ck(checks, has_path_detail(details, path, "evidence records the expected carrier and tier"), "LOAD-03 %s path: evidence records the expected carrier and tier" % path)
    evidences = grouped.get("themis.runtime_evidence.v1", [])
    ck(checks, len(evidences) == 2, "LOAD-03 emits one runtime evidence record per execution path")
    for ev in evidences:
        rejected = [e for e in ev["replacement_events"] if e["outcome"] == "rejected_third_generation"]
        ck(checks, len(rejected) == 1 and rejected[0]["rejection_code"] == "BC-GEN-THIRD-LOAD", "evidence event matches rejection")
        ck(checks, rejected[0]["to_generation"] == G3, "rejected event names @g3 as target")
    carriers = {g["carrier"] for ev in evidences for g in ev["module_generations"]}
    ck(checks, carriers == {"bytecode", "aot_native"}, "LOAD-03 executes on both the VM bytecode and native carriers")


def case_c04_load04(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("LOAD-04")
    grouped = validate_records(checks, outcome, "LOAD-04")
    details = outcome["details"]
    for path in ("vm", "native"):
        ck(checks, has_path_detail(details, path, "held report lists 6 resources"), "LOAD-04 %s path: report lists all six handle categories" % path)
        ck(checks, has_path_detail(details, path, "held report resources are in registration order"), "LOAD-04 %s path: reachable resources in registration order" % path)
        ck(checks, has_path_detail(details, path, "unload rejected with 6 reachable resources"), "LOAD-04 %s path: unload rejected while six categories held" % path)
        for step in range(5):
            ck(checks, has_path_detail(details, path, "remaining resource count decrements to %d" % (5 - step)), "LOAD-04 %s path: removal step %d observed" % (path, step + 1))
            ck(checks, has_path_detail(details, path, "unload rejected at removal step %d" % (step + 1)), "LOAD-04 %s path: unload rejected at removal step %d" % (path, step + 1))
            ck(checks, has_path_detail(details, path, "no reclamation at removal step %d" % (step + 1)), "LOAD-04 %s path: no reclamation at removal step %d" % (path, step + 1))
        ck(checks, has_path_detail(details, path, "final report empty and reclaimable true"), "LOAD-04 %s path: report empty after last release" % path)
        ck(checks, has_path_detail(details, path, "quiesce accepted with accepted_after_seq"), "LOAD-04 %s path: quiescence accepted with accepted_after_seq" % path)
        ck(checks, has_path_detail(details, path, "quiescence record carries the tier-mapped level"), "LOAD-04 %s path: quiescence record carries the tier-mapped level" % path)
        ck(checks, has_path_detail(details, path, "unload succeeds and marks g1 reclaimed"), "LOAD-04 %s path: reclaim occurs only after registry empty and quiesce accepted" % path)
        ck(checks, has_path_detail(details, path, "evidence records the expected carrier"), "LOAD-04 %s path: evidence records the expected carrier" % path)
    error_texts = [r for r in outcome["records"] if r.startswith("REV-E-REACHABLE")]
    ck(checks, len(error_texts) == 2, "one REV-E-REACHABLE unload error emitted per execution path")
    ordered = ["stack_frame", "callback", "thread", "task", "function_reference", "external_handle"]
    for text in error_texts:
        positions = [text.find(c) for c in ordered]
        ck(checks, all(pos > 0 for pos in positions) and positions == sorted(positions), "unload error lists six categories in registration order")
    reports = grouped.get("themis.reachability_report.v1", [])
    ck(checks, len(reports) == 2, "LOAD-04 emits a final reachability report per execution path")
    for report in reports:
        ck(checks, report["query_seq"] == 7, "final reachability report is query 7")
        ck(checks, report["reclaimable"] is True and report["reachable_resources"] == [], "final report reclaimable with empty resources")
    quiesce = grouped.get("themis.quiescence_record.v1", [])
    levels = sorted(q["quiescence_level"] for q in quiesce if q["accepted"])
    ck(checks, levels == ["generation", "version"], "LOAD-04 accepted quiescence records carry generation (VM) and version (native) levels")
    carriers = {g["carrier"] for ev in grouped.get("themis.runtime_evidence.v1", []) for g in ev["module_generations"]}
    ck(checks, carriers == {"bytecode", "aot_native"}, "LOAD-04 executes on both the VM bytecode and native carriers")


def case_c05_load05(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("LOAD-05")
    grouped = validate_records(checks, outcome, "LOAD-05")
    details = outcome["details"]
    ck(checks, any("pairA g2 committed" in d for d in details), "body-only pair A accepted and committed")
    ck(checks, any("pairB export change rejected with TIR-CHANGE-CLASS-01" in d for d in details), "export change rejected with TIR-CHANGE-CLASS-01")
    ck(checks, any("pairB current remains g1" in d for d in details), "export change leaves current generation unchanged")
    ck(checks, any("pairC signature change rejected with TIR-CHANGE-CLASS-01" in d for d in details), "signature change rejected with TIR-CHANGE-CLASS-01")
    ck(checks, any("pairC call returns 1" in d for d in details), "signature rejection keeps old generation serving")
    ck(checks, any("pairD same-size field-layout change rejected with REVO-ERR-ABI" in d for d in details), "same-size field-layout change rejected with REVO-ERR-ABI")
    ck(checks, any("pairD current remains g1" in d for d in details), "field-layout rejection leaves current generation unchanged")
    ck(checks, any("pairD call returns 1" in d for d in details), "field-layout rejection keeps old generation serving")
    evidences = grouped["themis.runtime_evidence.v1"]
    ck(checks, len(evidences) == 1, "LOAD-05 emits one runtime evidence record")
    ev = evidences[0]
    committed_to_g2 = [
        e for e in ev["replacement_events"]
        if e["outcome"] == "committed" and e["to_generation"] == "fixture.revevo.load05a@g2"
    ]
    ck(checks, len(committed_to_g2) == 1, "only the body-only reload committed a replacement to @g2")
    ck(checks, not any(e["outcome"] == "rejected_third_generation" for e in ev["replacement_events"]), "no rejected replacement event emitted")
    ck(checks, any(e["outcome"] == "aborted" and e["to_generation"] == "fixture.revevo.load05d@g2" and e["rejection_code"] == "REVO-ERR-ABI" for e in ev["replacement_events"]), "evidence records the field-layout rejection with REVO-ERR-ABI")
    rejected_msgs = [r for r in outcome["records"] if r.startswith("TIR-CHANGE-CLASS-01")]
    ck(checks, len(rejected_msgs) == 2, "both rejected changes carry TIR-CHANGE-CLASS-01")
    abi_msgs = [r for r in outcome["records"] if r.startswith("REVO-ERR-ABI")]
    ck(checks, len(abi_msgs) == 1, "the field-layout rejection carries REVO-ERR-ABI")


def mig_records(outcome: dict) -> tuple[list[dict], list[dict]]:
    grouped = record_kinds(outcome)
    return grouped.get("themis.migration_validation.v1", []), grouped.get("themis.runtime_evidence.v1", [])


def evidence_for_module(evidences: list[dict], module_id: str) -> dict:
    for ev in evidences:
        generations = ev.get("module_generations", [])
        if generations and generations[0].get("module_id") == module_id:
            return ev
    raise AssertionError("no evidence for module %s" % module_id)


def case_c06_mig_forward(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("MIG-01")
    validations, evidences = mig_records(outcome)
    validate_records(checks, outcome, "MIG-01")
    forward = [v for v in validations if v["migration_id"] == "mig.order.g1-g2" and v["validated"]]
    ck(checks, len(forward) == 1, "forward contract validates before traffic shift")
    ck(checks, forward[0]["action"] == "proceed" and forward[0]["failing_check_ids"] == [], "forward validation action proceed with no failing checks")
    ev = evidence_for_module(evidences, "fixture.revevo.mig.forward")
    committed = [e for e in ev["replacement_events"] if e["migration_id"] == "mig.order.g1-g2" and e["outcome"] == "committed"]
    ck(checks, len(committed) == 1 and committed[0]["rejection_code"] is None, "forward migration commits with null rejection code")
    ck(checks, any("forward state_map renamed to lines/currency_code" in d for d in outcome["details"]), "forward transform applied to state")
    ck(checks, any("forward call returns g2 result 2" in d for d in outcome["details"]), "traffic moves to @g2 after validation")


def case_c07_mig_invalid_abort(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("MIG-01")
    validations, evidences = mig_records(outcome)
    invalid = [v for v in validations if v["validated"] is False and v["action"] == "abort_keep_old_generation"]
    ck(checks, len(invalid) == 1, "invalid contract yields validated false and action abort_keep_old_generation")
    ck(checks, any(cid == "STATE_FIELDS_PRESENT" for cid in invalid[0]["failing_check_ids"]), "failing check STATE_FIELDS_PRESENT recorded")
    ev = evidence_for_module(evidences, "fixture.revevo.mig.invalid")
    aborted = [e for e in ev["replacement_events"] if e["outcome"] == "aborted"]
    ck(checks, any(e["rejection_code"] == "REVO-ERR-MIGRATION-VALIDATION" for e in aborted), "aborted event carries REVO-ERR-MIGRATION-VALIDATION")
    details = outcome["details"]
    ck(checks, any("invalid current remains g1" in d for d in details), "old generation stays current after invalid migration")
    ck(checks, any("invalid call still returns 1 on g1" in d for d in details), "traffic continues on old generation")


def case_c08_mig_incompat_rollback(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("MIG-01")
    validations, evidences = mig_records(outcome)
    incompat = [v for v in validations if v["action"] == "reject_switch_rollback"]
    ck(checks, len(incompat) == 1, "state incompatibility records action reject_switch_rollback")
    ev = evidence_for_module(evidences, "fixture.revevo.mig.incompat")
    rolled = [e for e in ev["replacement_events"] if e["outcome"] == "rolled_back"]
    ck(checks, len(rolled) == 1 and rolled[0]["rejection_code"] == "REVO-ERR-MIGRATION", "state incompatibility replacement event rolled_back with REVO-ERR-MIGRATION")
    rb = [r for r in ev["rollback_events"] if r["result"] == "failed_validation" and r["state_migration"] == "none"]
    ck(checks, len(rb) >= 1, "rollback event records failed_validation and state_migration none")
    details = outcome["details"]
    ck(checks, any("incompat current remains g1" in d for d in details), "old generation retained as current after incompatibility")
    ck(checks, any("incompat call still returns 1 on g1" in d for d in details), "traffic continues on old generation")


def case_c09_mig_irreversible(checks: list[str]) -> None:
    outcome = SUITE.fixture_outcome("MIG-01")
    validations, evidences = mig_records(outcome)
    irrev = [v for v in validations if v["migration_id"].startswith("mig.irrev") and v["validated"]]
    ck(checks, len(irrev) == 1, "irreversible contract validates before traffic shift")
    ev = evidence_for_module(evidences, "fixture.revevo.mig.irreversible")
    rb = [r for r in ev["rollback_events"] if r["result"] == "failed_not_available" and r["state_migration"] == "irreversible_no_reverse"]
    ck(checks, len(rb) >= 1, "irreversible rollback records failed_not_available/irreversible_no_reverse")
    ev_rev = evidence_for_module(evidences, "fixture.revevo.mig.reverse")
    rb_rev = [r for r in ev_rev["rollback_events"] if r["result"] == "succeeded" and r["state_migration"] == "reverse_applied"]
    ck(checks, len(rb_rev) == 1, "reverse migration rollback records succeeded/reverse_applied")
    details = outcome["details"]
    ck(checks, any("current remains g2 after failed rollback" in d for d in details), "irreversible rollback fails closed, current unchanged")
    ck(checks, any("reverse rollback state_migration is ReverseApplied" in d for d in details), "declared reverse transform rolls state back")
    ck(checks, any("reverse state_map restored to amount=7" in d for d in details), "reverse transform restores before-state")


def case_c10_quiesce_l0(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "quiesce-tier", "L0")
    ck(checks, obs["manifest_valid"] is True, "L0 native manifest validates")
    ck(checks, obs["mapped_level"] == "process", "L0 maps to process quiescence level")
    ck(checks, obs["load_error"] is None and obs["loaded_generation"] == "qa.tier.l0@g1", "L0 aot_native unit loads as @g1")
    ck(checks, obs["call"] == "I64(1)", "L0 native dispatch returns the generation result")
    ck(checks, obs["quiesce_accepted"] is True and obs["quiesce_level"] == "process", "L0 quiescence record accepted at process level")
    ck(checks, isinstance(obs["accepted_after_seq"], int) and obs["accepted_after_seq"] >= 1, "accepted_after_seq is set")


def case_c11_quiesce_l1(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "quiesce-tier", "L1")
    ck(checks, obs["manifest_valid"] is True, "L1 native manifest validates")
    ck(checks, obs["mapped_level"] == "process", "L1 maps to process quiescence level")
    ck(checks, obs["load_error"] is None and obs["loaded_generation"] == "qa.tier.l1@g1", "L1 aot_native unit loads as @g1")
    ck(checks, obs["call"] == "I64(1)", "L1 native dispatch returns the generation result")
    ck(checks, obs["quiesce_accepted"] is True and obs["quiesce_level"] == "process", "L1 quiescence record accepted at process level")
    ck(checks, isinstance(obs["accepted_after_seq"], int) and obs["accepted_after_seq"] >= 1, "accepted_after_seq is set")


def case_c12_quiesce_l2(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "quiesce-tier", "L2")
    ck(checks, obs["manifest_valid"] is True, "L2 native manifest validates")
    ck(checks, obs["mapped_level"] == "version", "L2 maps to version quiescence level")
    ck(checks, obs["load_error"] is None and obs["loaded_generation"] == "qa.tier.l2@g1", "L2 aot_native unit loads as @g1")
    ck(checks, obs["call"] == "I64(1)", "L2 native dispatch returns the generation result")
    ck(checks, obs["quiesce_accepted"] is True and obs["quiesce_level"] == "version", "L2 quiescence record accepted at version level")
    ck(checks, isinstance(obs["accepted_after_seq"], int) and obs["accepted_after_seq"] >= 1, "accepted_after_seq is set")


def case_c13_quiesce_l3(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "quiesce-tier", "L3")
    ck(checks, obs["manifest_valid"] is True, "L3 native manifest validates")
    ck(checks, obs["mapped_level"] == "version", "L3 maps to version quiescence level")
    ck(checks, obs["load_error"] is None and obs["loaded_generation"] == "qa.tier.l3@g1", "L3 aot_native unit loads as @g1")
    ck(checks, obs["call"] == "I64(1)", "L3 native dispatch returns the generation result")
    ck(checks, obs["quiesce_accepted"] is True and obs["quiesce_level"] == "version", "L3 quiescence record accepted at version level")
    ck(checks, isinstance(obs["accepted_after_seq"], int) and obs["accepted_after_seq"] >= 1, "accepted_after_seq is set")


def case_c14_quiesce_l4(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "quiesce-tier", "L4")
    ck(checks, obs["manifest_valid"] is True, "L4 bytecode manifest validates")
    ck(checks, obs["load_error"] is None and obs["loaded_generation"] == "qa.tier.l4@g1", "L4 bytecode unit loads as @g1")
    ck(checks, obs["call"] == "I64(1)", "L4 VM dispatch returns the generation result")
    ck(checks, obs["mapped_level"] == "generation", "L4 maps to generation quiescence level")
    ck(checks, obs["quiesce_accepted"] is True, "quiescence accepted with empty registry")
    ck(checks, obs["quiesce_level"] == "generation", "quiescence record carries level generation")
    ck(checks, isinstance(obs["accepted_after_seq"], int) and obs["accepted_after_seq"] >= 1, "accepted_after_seq is set")


def category_case(category: str):
    def run(checks: list[str]) -> None:
        obs = probe(SUITE.probe_bin, "category", category)
        ck(checks, obs["report_categories"] == [category] and obs["report_reclaimable"] is False, "registry report lists %s and reclaimable false" % category)
        ck(checks, obs["blocked_code"] == "REV-E-REACHABLE", "unload rejected with REV-E-REACHABLE while %s held" % category)
        ck(checks, obs["blocked_resources"] == [category] and obs["blocked_has_code"] is True, "unload error carries the %s resource" % category)
        ck(checks, obs["reclaimed_while_held"] is False, "no reclamation while %s held" % category)
        ck(checks, obs["after_release_quiesce_accepted"] is True, "quiescence accepted after %s released" % category)
        ck(checks, obs["unloaded_ok"] is True and obs["reclaimed_after"] is True, "generation reclaimed after %s released and quiesced" % category)
        ck(checks, obs["old_after"] is None and obs["call_after"] == "I64(2)", "current generation keeps serving after reclaim")
    return run


def case_c21_unknown_generation(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "unknown-generation")
    for key in ("report_code", "register_code", "unload_code", "call_code"):
        ck(checks, obs[key] == "REVO-ERR-UNKNOWN-GENERATION", "%s rejects unknown generation with REVO-ERR-UNKNOWN-GENERATION" % key)
    ck(checks, obs["current"] == "qa.unknown@g1" and obs["call_current"] == "I64(1)", "active generation unaffected by unknown-generation queries")


def case_c22_unload_without_quiesce(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "unload-without-quiesce")
    ck(checks, obs["blocked_code"] == "REVO-ERR-QUIESCE" and obs["blocked_has_code"] is True, "unload without quiescence rejected with REVO-ERR-QUIESCE")
    ck(checks, obs["old_after_block"] == "qa.unload.gate@g1", "old generation retained after rejected unload")
    ck(checks, obs["reclaimed_while_blocked"] is False, "no reclamation without accepted quiescence")
    ck(checks, obs["quiesce_accepted"] is True and obs["unloaded_after_quiesce"] is True, "unload succeeds once quiescence accepted")
    ck(checks, obs["reclaimed_after"] is True and obs["call"] == "I64(2)", "reclaimed after gate opens; current still serves")
    ck(checks, obs["replacement_outcomes"] == ["committed", "committed"], "no rejected replacement event produced by failed unload")


def case_c23_unload_current(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "unload-current")
    ck(checks, obs["g1_unload_code"] == "REVO-ERR-INVALID-STATE", "unload of current generation @g1 rejected")
    ck(checks, obs["current_after"] == "qa.unload.current@g1", "current generation unchanged after rejected unload")
    ck(checks, obs["g2_unload_code"] == "REVO-ERR-INVALID-STATE", "unload of new current generation @g2 rejected")
    ck(checks, obs["call"] == "I64(2)", "current generation still serves")


def case_c24_quiesce_blocked(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "quiesce-blocked")
    ck(checks, obs["blocked_accepted"] is False and obs["blocked_after_seq"] is None, "quiesce not accepted while a handle is held")
    ck(checks, obs["blocked_categories"] == ["task"], "blocked quiescence lists the held task handle")
    blocked = json.loads(obs["blocked_record"])
    errors = SUITE.validator.validate(blocked)
    ck(checks, not errors, "blocked quiescence record is schema-valid")
    ck(checks, obs["accepted"] is True and isinstance(obs["accepted_after_seq"], int), "quiesce accepted after release with accepted_after_seq")
    ck(checks, obs["accepted_level"] == "generation", "accepted quiescence at generation level")
    accepted = json.loads(obs["accepted_record"])
    errors = SUITE.validator.validate(accepted)
    ck(checks, not errors, "accepted quiescence record is schema-valid")
    ck(checks, accepted["reachable_resources"] == [] and accepted["accepted_after_seq"] == obs["accepted_after_seq"], "accepted record has empty resources and sequence")


def case_c25_rollback_switch(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "rollback-switch")
    ck(checks, obs["current"] == "qa.rollback@g1" and obs["previous"] == "qa.rollback@g2", "rollback swaps current back to @g1 with @g2 previous")
    ck(checks, obs["state_migration"] == "none" and obs["event_result"] == "succeeded", "rollback result succeeded with no state migration")
    ck(checks, obs["via_current"] == "qa.rollback@g1" and obs["via_old"] == "qa.rollback@g2", "runtime registry reports swapped generations")
    ck(checks, obs["via_dispatch"] == "qa.rollback@g1" and obs["call"] == "I64(1)", "dispatch slot swapped to @g1 and call returns 1")
    ck(checks, obs["rb_result"] == "succeeded" and obs["rb_state"] == "none" and obs["rb_to"] == "qa.rollback@g1", "rollback event record matches switch")
    evidence = json.loads(obs["evidence"])
    errors = SUITE.validator.validate(evidence)
    ck(checks, not errors, "runtime evidence emitted by rollback is schema-valid")
    ck(checks, any(g["generation"] == "qa.rollback@g1" and g["state"] == "current" for g in evidence["module_generations"]), "evidence records @g1 current after rollback")
    ck(checks, any(g["generation"] == "qa.rollback@g2" and g["state"] == "old" for g in evidence["module_generations"]), "evidence records @g2 old after rollback")


def case_c26_stale_write_seq(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "stale-write-seq", str(SUITE.case_dir("c26_stale")))
    ck(checks, obs["equal_code"] == "REVO-ERR-STALE", "equal write_seq rejected as stale")
    ck(checks, obs["lower_code"] == "REVO-ERR-STALE", "lower write_seq rejected as stale")
    ck(checks, obs["higher_ok"] is True and obs["loaded_seq"] == 3, "higher write_seq accepted and persisted")


# ---------------------------------------------------------------------------
# Supervisor cases
# ---------------------------------------------------------------------------


def save_evidence(label: str, path: Path, checks: list[str]) -> dict:
    text = path.read_text()
    evidence = json.loads(text)
    errors = SUITE.validator.validate(evidence)
    if errors:
        raise CaseFailure("%s evidence invalid: %s" % (label, errors[0]))
    checks.append("ok: %s evidence validates against schema" % label)
    SUITE.saved_evidence[label] = evidence
    SUITE.supervisor_evidence_files.append(path)
    return evidence


def event_kinds(evidence: dict) -> list[str]:
    return [e["event"] for e in evidence["supervisor_events"]]


def case_c27_sup_probe_graceful(checks: list[str]) -> None:
    directory = SUITE.case_dir("c27")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    result, _ = supervisor_run(
        directory, durable, "probe\nstatus\n", evidence_out, init_spec=init
    )
    ck(checks, result.returncode == 0, "supervisor run exits 0")
    ck(checks, "probe outcome=no_failure" in result.stdout, "health probe reports no_failure")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G1, G1) in result.stdout, "status reports @g1 current and rollback target")
    state = json.loads((durable / "state.json").read_text())
    ck(checks, not SUITE.validator.validate(state), "durable state record is schema-valid")
    evidence = save_evidence("c27", evidence_out, checks)
    ck(checks, "health_probe" in event_kinds(evidence), "evidence records health_probe events")
    ck(checks, "fault_injection" not in event_kinds(evidence), "healthy run records no fault injection")
    ck(checks, not (durable / "running.marker").exists(), "running marker removed on clean shutdown")
    SUITE.saved_state["c27"] = state


def case_c28_health_timeout_restart(checks: list[str]) -> None:
    directory = SUITE.case_dir("c28")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    result, _ = supervisor_run(
        directory,
        durable,
        "probe\nstatus\n",
        evidence_out,
        init_spec=init,
        extra_worker="--mode timeout-once",
        extra_args=["--probe-timeout-ms", "1500", "--worker-start-timeout-ms", "3000"],
    )
    ck(checks, result.returncode == 0, "supervisor run recovers and exits 0")
    ck(checks, "probe outcome=no_failure" in result.stdout, "scripted probe after recovery reports no_failure")
    evidence = save_evidence("c28", evidence_out, checks)
    events = evidence["supervisor_events"]
    probes = [e for e in events if e["event"] == "health_probe"]
    restarts = [e for e in events if e["event"] == "restart"]
    recoveries = [e for e in events if e["event"] == "recovery"]
    ck(checks, any("status=unreachable" in e["detail"] for e in probes), "first probe recorded unreachable on timeout")
    ck(checks, len(restarts) == 1 and "restart attempt 1" in restarts[0]["detail"], "exactly one bounded restart attempt")
    ck(checks, any("intact" in e["detail"] for e in recoveries), "recovery event confirms durable state intact")
    ck(checks, any("status=healthy" in e["detail"] for e in probes), "restarted worker reports healthy")


def case_c29_max_restarts_fail_closed(checks: list[str]) -> None:
    directory = SUITE.case_dir("c29")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    result, _ = supervisor_run(
        directory,
        durable,
        "probe\n",
        evidence_out,
        init_spec=init,
        extra_worker="--mode unhealthy",
        extra_args=["--max-restarts", "1", "--period-seconds", "60"],
    )
    ck(checks, result.returncode == 3, "supervisor exits 3 on escalation fail_closed_stop")
    evidence = save_evidence("c29", evidence_out, checks)
    events = evidence["supervisor_events"]
    restarts = [e for e in events if e["event"] == "restart"]
    escalations = [e for e in events if e["event"] == "escalation"]
    ck(checks, len(restarts) == 1, "only one restart performed before intensity exceeded")
    ck(checks, len(escalations) == 1, "escalation event recorded")
    ck(checks, "max_restarts=1" in escalations[0]["detail"] and "fail_closed_stop" in escalations[0]["detail"], "escalation detail names max_restarts=1 and fail_closed_stop")
    ck(checks, not any(e["event"] == "recovery" for e in events), "no recovery event on fail-closed stop")
    ck(checks, evidence["rollback_events"] == [], "no rollback event on fail-closed stop")


def case_c30_worker_sigkill(checks: list[str]) -> None:
    directory = SUITE.case_dir("c30")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    result, _ = supervisor_run(
        directory,
        durable,
        "probe\nsigkill-worker\nprobe\nstatus\n",
        evidence_out,
        init_spec=init,
    )
    ck(checks, result.returncode == 0, "supervisor survives worker SIGKILL and exits 0")
    ck(checks, "sigkill-worker outcome=recovered(attempt=1)" in result.stdout, "worker SIGKILL triggers recovery attempt 1")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G1, G1) in result.stdout, "worker restarted on durable generation")
    state = json.loads((durable / "state.json").read_text())
    ck(checks, state["current_generation"]["generation"] == G1 and state["rollback_target"]["generation"] == G1, "durable state intact after recovery")
    ck(checks, state["write_seq"] == 1 and state["pending_replacement_id"] is None, "write_seq and pending state intact")
    checkpoint = durable / "state-store" / state["durable_state_ref"]
    ck(checks, checkpoint.is_file() and checkpoint.stat().st_size > 0, "durable state store checkpoint readable")
    evidence = save_evidence("c30", evidence_out, checks)
    ck(checks, any(e["event"] == "fault_injection" and "SIGKILL" in e["detail"] for e in evidence["supervisor_events"]), "evidence records SIGKILL fault injection")
    ck(checks, any(e["event"] == "recovery" and "intact" in e["detail"] for e in evidence["supervisor_events"]), "evidence records recovery with intact state")


def case_c31_supervisor_sigkill(checks: list[str]) -> None:
    directory = SUITE.case_dir("c31")
    directory.mkdir(parents=True)
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    spec1 = write_spec_file(directory, G1, b"bytecode-v1")
    spec2 = write_spec_file(directory, G2, b"bytecode-v2")
    ready = directory / "ready"
    worker_pid_file = directory / "worker.pid"
    worker_extra = "--pid-file %s" % worker_pid_file
    cmd1 = supervisor_serve_cmd(
        durable,
        evidence_out,
        init_spec=spec1,
        retains=[spec2],
        probes="100000",
        interval="20",
        worker_extra=worker_extra,
        ready_file=ready,
    )
    proc1 = subprocess.Popen(cmd1, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    try:
        ck(checks, wait_until(lambda: ready.exists() and worker_pid_file.exists(), 15.0), "first supervisor ready and worker started")
        worker_pid = int(worker_pid_file.read_text().strip())
        ck(checks, pid_alive(worker_pid), "worker process alive before fault injection")
        proc1.kill()
        proc1.wait(timeout=10)
        ck(checks, wait_until(lambda: not pid_alive(worker_pid), 5.0), "orphaned worker exits after supervisor SIGKILL")
        ck(checks, (durable / "running.marker").exists(), "unclean running marker left by SIGKILL")
        cmd2 = supervisor_serve_cmd(
            durable, evidence_out, init_spec=spec1, retains=[spec2], probes="2", interval="5"
        )
        result = subprocess.run(cmd2, capture_output=True, text=True, timeout=60)
        ck(checks, result.returncode == 0, "restarted supervisor exits 0")
        ck(checks, "started generation=%s recovered=true" % G1 in result.stdout, "restarted supervisor reports recovered=true on durable generation @g1")
        ck(checks, not (durable / "running.marker").exists(), "running marker removed after clean shutdown")
        state = json.loads((durable / "state.json").read_text())
        ck(checks, state["current_generation"]["generation"] == G1 and state["rollback_target"]["generation"] == G1, "durable metadata recovered current and rollback target")
        archive = durable / "archives" / G2.replace("@", "_") / "archive.json"
        ck(checks, archive.is_file(), "retained rollback artifact for @g2 survives supervisor restart")
        evidence = json.loads(evidence_out.read_text())
        ck(checks, not SUITE.validator.validate(evidence), "evidence after restart validates against schema")
        kinds = event_kinds(evidence)
        ck(checks, "fault_injection" in kinds and any("SIGKILL" in e["detail"] for e in evidence["supervisor_events"] if e["event"] == "fault_injection"), "evidence records supervisor SIGKILL fault injection")
        ck(checks, any(e["event"] == "recovery" and "recovered current_generation=%s" % G1 in e["detail"] for e in evidence["supervisor_events"]), "evidence records recovery of current generation")
        ck(checks, any(e["event"] == "durable_state_restored" and "durable_state_ref=cp-0001 verified readable" in e["detail"] for e in evidence["supervisor_events"]), "evidence records durable state store verified readable")
        ck(checks, kinds.count("generation_archive_retained") >= 2, "evidence continuity: archive-retained events preserved across crash")
        SUITE.saved_evidence["c31"] = evidence
    finally:
        if proc1.poll() is None:
            proc1.kill()
            proc1.wait()


def replace_rollback_script(spec2: Path, with_fault: bool = True) -> str:
    lines = [
        "probe",
        "retain %s" % spec2,
        "replace %s mig.order.g1-g2 forward" % G2,
        "probe",
    ]
    if with_fault:
        lines += ["sigkill-worker", "probe"]
    lines += ["rollback", "probe", "status"]
    return "\n".join(lines) + "\n"


def case_c32_replace_rollback_artifact(checks: list[str]) -> None:
    directory = SUITE.case_dir("c32")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    spec2 = write_spec_file(directory, G2, b"bytecode-v2")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    side_effect = directory / "external-side-effect.flag"
    result, _ = supervisor_run(
        directory,
        durable,
        replace_rollback_script(spec2),
        evidence_out,
        init_spec=init,
        extra_worker="--side-effect-file %s" % side_effect,
    )
    ck(checks, result.returncode == 0, "replace and rollback script exits 0")
    ck(checks, "replace outcome=committed" in result.stdout, "replacement commits")
    ck(checks, "rollback result=succeeded" in result.stdout, "rollback via retained artifact succeeds")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G1, G2) in result.stdout, "rollback switches current to @g1 with @g2 rollback target")
    state = json.loads((durable / "state.json").read_text())
    ck(checks, not SUITE.validator.validate(state), "durable state record is schema-valid")
    ck(checks, state["current_generation"]["generation"] == G1, "durable state current generation is @g1")
    ck(checks, state["rollback_target"]["generation"] == G2, "durable rollback target is @g2")
    archive_dir = durable / "archives" / G2.replace("@", "_")
    archive_record = json.loads((archive_dir / "archive.json").read_text())
    ck(checks, not SUITE.validator.validate(archive_record), "retained generation archive record is schema-valid")
    ck(checks, sha256_file(archive_dir / "archive.json") == state["rollback_target"]["archive_digest"]["digest"], "rollback target archive_digest matches sha-256 of archive.json")
    archive_errors = []
    for index, artifact in enumerate(archive_record["artifacts"]):
        payload = archive_dir / ("artifact-%d-%s" % (index, artifact["artifact_kind"]))
        if not payload.is_file() or sha256_file(payload) != artifact["artifact_digest"]["digest"]:
            archive_errors.append(str(index))
    ck(checks, archive_errors == [], "every retained archive payload matches its artifact digest")
    ck(checks, archive_record["artifacts"][0]["artifact_digest"]["digest"] == sha256_hex(b"bytecode-v2"), "archive payload digest binds the deployed payload bytes")
    evidence = save_evidence("c32", evidence_out, checks)
    committed = [e for e in evidence["replacement_events"] if e["outcome"] == "committed"]
    ck(checks, len(committed) == 1 and committed[0]["to_generation"] == G2, "evidence records one committed replacement to @g2")
    rollbacks = evidence["rollback_events"]
    ck(checks, len(rollbacks) == 1 and rollbacks[0]["result"] == "succeeded" and rollbacks[0]["from_generation"] == G2 and rollbacks[0]["to_generation"] == G1, "evidence records succeeded rollback from @g2 to @g1")
    probes = [e for e in evidence["supervisor_events"] if e["event"] == "health_probe"]
    ck(checks, any("generation=%s" % G2 in e["detail"] for e in probes), "probe observed worker on @g2 after replacement")
    ck(checks, "generation=%s" % G1 in probes[-1]["detail"], "final probe observes worker back on @g1 after rollback")
    SUITE.saved_state["c32"] = state


def case_c33_rollback_limitation(checks: list[str]) -> None:
    directory = SUITE.case_dir("c32")
    side_effect = directory / "external-side-effect.flag"
    evidence = SUITE.saved_evidence.get("c32")
    if evidence is None:
        case_c32_replace_rollback_artifact([])
        evidence = SUITE.saved_evidence["c32"]
    ck(checks, side_effect.is_file(), "external side effect file still exists after rollback")
    side_text = side_effect.read_text()
    ck(checks, "not reversed by rollback" in side_text and G2 in side_text, "side effect file records the effect from @g2 and that rollback did not reverse it")
    deployment = json.loads(DEPLOYMENT_FIXTURE.read_text())
    ck(checks, not SUITE.validator.validate(deployment), "deployment record validates against schema")
    recovery = [e for e in evidence["supervisor_events"] if e["event"] == "recovery" and "NOT rolled back" in e["detail"]]
    ck(checks, len(recovery) >= 1, "evidence recovery event records the rollback limitation")
    ck(checks, deployment["rollback_limitation"] in recovery[-1]["detail"], "evidence quotes the deployment rollback_limitation statement")
    ck(checks, deployment["rollback_limitation_documented"] is True, "deployment documents the rollback limitation")
    effect = deployment["external_side_effects"][0]
    ck(checks, effect["side_effect_id"] == "payment-capture-001" and effect["compensated"] is False and effect["mechanism"] == "idempotency_key", "uncompensated external side effect declared with compensating mechanism")


def deployment_variant(directory: Path, mutate) -> Path:
    record = json.loads(DEPLOYMENT_FIXTURE.read_text())
    mutate(record)
    path = directory / "deployment-variant.json"
    path.write_text(json.dumps(record))
    return path


def case_c34_deployment_undocumented(checks: list[str]) -> None:
    directory = SUITE.case_dir("c34")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    deployment = deployment_variant(
        directory, lambda r: r.__setitem__("rollback_limitation_documented", False)
    )
    result, _ = supervisor_run(
        directory,
        directory / "durable",
        "probe\n",
        directory / "evidence.json",
        init_spec=init,
        deployment=deployment,
    )
    ck(checks, result.returncode == 2, "supervisor refuses undocumented deployment record with exit 2")
    ck(checks, "REVO-ERR-DEPLOYMENT" in result.stderr and "does not document the rollback limitation" in result.stderr, "error names REVO-ERR-DEPLOYMENT and the undocumented limitation")
    ck(checks, not (directory / "evidence.json").exists(), "no --evidence-out written when deployment record rejected")
    evidence = json.loads((directory / "durable" / "evidence.json").read_text())
    ck(checks, evidence["replacement_events"] == [] and not any(e["event"] in ("health_probe", "restart", "recovery") for e in evidence["supervisor_events"]), "rejected deployment record stops before worker start and traffic shift")


def case_c35_deployment_none_compensated(checks: list[str]) -> None:
    directory = SUITE.case_dir("c35")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")

    def mutate(record: dict) -> None:
        effect = record["external_side_effects"][0]
        effect["mechanism"] = "none"
        effect["compensated"] = True

    deployment = deployment_variant(directory, mutate)
    result, _ = supervisor_run(
        directory,
        directory / "durable",
        "probe\n",
        directory / "evidence.json",
        init_spec=init,
        deployment=deployment,
    )
    ck(checks, result.returncode == 2, "supervisor refuses none+compensated deployment record with exit 2")
    ck(checks, "REVO-ERR-DEPLOYMENT" in result.stderr and "mechanism none with compensated true" in result.stderr, "error names REVO-ERR-DEPLOYMENT and none+compensated")
    ck(checks, not (directory / "evidence.json").exists(), "no --evidence-out written when deployment record rejected")
    evidence = json.loads((directory / "durable" / "evidence.json").read_text())
    ck(checks, evidence["replacement_events"] == [] and not any(e["event"] in ("health_probe", "restart", "recovery") for e in evidence["supervisor_events"]), "rejected deployment record stops before worker start and traffic shift")


def case_c36_irreversible_rollback(checks: list[str]) -> None:
    directory = SUITE.case_dir("c36")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    spec2 = write_spec_file(directory, G2, b"bytecode-v2")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    script = "\n".join(
        [
            "probe",
            "retain %s" % spec2,
            "replace %s mig.irrev irreversible" % G2,
            "probe",
            "sigkill-worker",
            "probe",
            "rollback",
            "probe",
            "status",
        ]
    ) + "\n"
    result, _ = supervisor_run(directory, durable, script, evidence_out, init_spec=init)
    ck(checks, result.returncode == 3, "irreversible rollback fails closed with exit 3")
    ck(checks, "rollback result=failed_not_available" in result.stdout, "rollback result is failed_not_available")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G2, G1) in result.stdout, "current generation remains @g2 after failed rollback")
    evidence = save_evidence("c36", evidence_out, checks)
    rollbacks = [r for r in evidence["rollback_events"] if r["state_migration"] == "irreversible_no_reverse"]
    ck(checks, len(rollbacks) == 1 and rollbacks[0]["result"] == "failed_not_available", "rollback event records failed_not_available with irreversible_no_reverse")
    probes = [e for e in evidence["supervisor_events"] if e["event"] == "health_probe"]
    ck(checks, "generation=%s" % G2 in probes[-1]["detail"], "worker keeps serving @g2 after failed rollback")


def case_c37_invalid_migration_abort(checks: list[str]) -> None:
    directory = SUITE.case_dir("c37")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    spec2 = write_spec_file(directory, G2, b"bytecode-v2")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    script = "\n".join(
        [
            "probe",
            "retain %s" % spec2,
            "replace %s mig.order.g1-g2 forward invalid" % G2,
            "probe",
            "status",
        ]
    ) + "\n"
    result, _ = supervisor_run(directory, durable, script, evidence_out, init_spec=init)
    ck(checks, result.returncode == 0, "invalid migration is an expected rejection; supervisor keeps running")
    ck(checks, "replace error code=REVO-ERR-MIGRATION-VALIDATION" in result.stdout, "invalid migration rejected with REVO-ERR-MIGRATION-VALIDATION")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G1, G1) in result.stdout, "old generation stays current; traffic keeps running")
    evidence = save_evidence("c37", evidence_out, checks)
    aborted = [e for e in evidence["replacement_events"] if e["outcome"] == "aborted"]
    ck(checks, len(aborted) == 1 and aborted[0]["rejection_code"] == "REVO-ERR-MIGRATION-VALIDATION", "replacement event aborted with REVO-ERR-MIGRATION-VALIDATION")
    probes = [e for e in evidence["supervisor_events"] if e["event"] == "health_probe"]
    ck(checks, "generation=%s" % G1 in probes[-1]["detail"], "probe after rejection still observes @g1")


def case_c38_third_load(checks: list[str]) -> None:
    directory = SUITE.case_dir("c38")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    spec2 = write_spec_file(directory, G2, b"bytecode-v2")
    spec3 = write_spec_file(directory, G3, b"bytecode-v3")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    script = "\n".join(
        [
            "probe",
            "retain %s" % spec2,
            "retain %s" % spec3,
            "replace %s mig.order.g1-g2 forward" % G2,
            "replace %s mig.order.g2-g3 forward" % G3,
            "status",
        ]
    ) + "\n"
    result, _ = supervisor_run(directory, durable, script, evidence_out, init_spec=init)
    ck(checks, result.returncode == 0, "third load rejection keeps supervisor running")
    ck(checks, "replace outcome=committed" in result.stdout, "second generation commits")
    ck(checks, "replace error code=BC-GEN-THIRD-LOAD" in result.stdout, "third generation rejected with BC-GEN-THIRD-LOAD")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G2, G1) in result.stdout, "current remains @g2 with @g1 retained")
    archive = durable / "archives" / G1.replace("@", "_") / "archive.json"
    ck(checks, archive.is_file(), "old generation archive is not purged on rejected third load")
    evidence = save_evidence("c38", evidence_out, checks)
    rejected = [e for e in evidence["replacement_events"] if e["outcome"] == "rejected_third_generation"]
    ck(checks, len(rejected) == 1 and rejected[0]["rejection_code"] == "BC-GEN-THIRD-LOAD" and rejected[0]["to_generation"] == G3, "evidence records rejected_third_generation for @g3")


def case_c39_pending_worker_death(checks: list[str]) -> None:
    directory = SUITE.case_dir("c39")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    spec2 = write_spec_file(directory, G2, b"bytecode-v2")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    script = "\n".join(
        [
            "probe",
            "retain %s" % spec2,
            "replace %s mig.order.g1-g2 forward" % G2,
            "status",
        ]
    ) + "\n"
    result, _ = supervisor_run(
        directory,
        durable,
        script,
        evidence_out,
        init_spec=init,
        extra_worker="--mode kill-on-replace",
    )
    ck(checks, result.returncode == 3, "worker death during pending replacement aborts and exits 3")
    ck(checks, "replace outcome=aborted" in result.stdout, "replacement outcome is aborted")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G1, G1) in result.stdout, "old generation @g1 kept as current")
    state = json.loads((durable / "state.json").read_text())
    ck(checks, state["pending_replacement_id"] is None and state["current_generation"]["generation"] == G1, "pending replacement cleared and current kept")
    ck(checks, not (durable / "pending.json").exists(), "pending replacement file removed on abort")
    evidence = save_evidence("c39", evidence_out, checks)
    aborted = [e for e in evidence["replacement_events"] if e["outcome"] == "aborted"]
    ck(checks, len(aborted) == 1 and aborted[0]["to_generation"] == G2, "evidence records aborted replacement to @g2")
    ck(checks, any(e["event"] == "fault_injection" and "abort_keep_old_generation" in e["detail"] for e in evidence["supervisor_events"]), "evidence records abort_keep_old_generation fault")
    ck(checks, any(e["event"] == "recovery" and "kept as current" in e["detail"] for e in evidence["supervisor_events"]), "evidence records recovery keeping @g1")


def case_c40_pending_on_disk_recovery(checks: list[str]) -> None:
    directory = SUITE.case_dir("c40")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    phase1 = supervisor_serve_cmd(
        durable, evidence_out, init_spec=init, retains=[], probes="1", interval="5"
    )
    first = subprocess.run(phase1, capture_output=True, text=True, timeout=60)
    ck(checks, first.returncode == 0 and "recovered=false" in first.stdout, "first clean startup reports recovered=false")
    state = json.loads((durable / "state.json").read_text())
    state["write_seq"] += 1
    state["pending_replacement_id"] = "repl-0099"
    (durable / "state.json").write_text(json.dumps(state))
    pending = {
        "replacement_id": "repl-0099",
        "module_id": MODULE_ID,
        "from_generation": G1,
        "to_generation": G2,
        "migration_id": "mig.order.g1-g2",
        "direction": "forward",
    }
    (durable / "pending.json").write_text(json.dumps(pending))
    (durable / "running.marker").write_text("999999\n")
    phase2 = supervisor_serve_cmd(
        durable, evidence_out, init_spec=init, retains=[], probes="1", interval="5"
    )
    second = subprocess.run(phase2, capture_output=True, text=True, timeout=60)
    ck(checks, second.returncode == 0, "recovery from crash with pending replacement exits 0")
    ck(checks, "started generation=%s recovered=true" % G1 in second.stdout, "recovery continues on current generation @g1")
    state_after = json.loads((durable / "state.json").read_text())
    ck(checks, state_after["pending_replacement_id"] is None and state_after["current_generation"]["generation"] == G1, "pending cleared, current kept as @g1")
    ck(checks, not (durable / "pending.json").exists(), "pending replacement file removed after recovery")
    evidence = save_evidence("c40", evidence_out, checks)
    aborted = [e for e in evidence["replacement_events"] if e["event_id"] == "repl-0099" and e["outcome"] == "aborted"]
    ck(checks, len(aborted) == 1 and aborted[0]["to_generation"] == G2, "evidence records aborted pending replacement repl-0099")
    ck(checks, any(e["event"] == "fault_injection" and "abort_keep_old_generation" in e["detail"] for e in evidence["supervisor_events"]), "evidence records fault injection abort_keep_old_generation")
    ck(checks, any(e["event"] == "recovery" and "pending replacement repl-0099 discarded" in e["detail"] for e in evidence["supervisor_events"]), "evidence records pending replacement discarded")


def tamper_phase(case_id: str, mode: str, checks: list[str]) -> None:
    directory = SUITE.case_dir(case_id)
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    spec2 = write_spec_file(directory, G2, b"bytecode-v2")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    first_script = "\n".join(
        ["probe", "retain %s" % spec2, "replace %s mig.order.g1-g2 forward" % G2, "status"]
    ) + "\n"
    first, _ = supervisor_run(directory, durable, first_script, evidence_out, init_spec=init)
    ck(checks, first.returncode == 0 and "status current_generation=%s rollback_target=%s" % (G2, G1) in first.stdout, "phase one replaces to @g2 with @g1 rollback target")
    archive_dir = durable / "archives" / G1.replace("@", "_")
    if mode == "tampered":
        archive_json = archive_dir / "archive.json"
        ck(checks, archive_json.is_file(), "rollback target archive exists before tampering")
        raw = bytearray(archive_json.read_bytes())
        raw[-3] ^= 0x01
        archive_json.write_bytes(bytes(raw))
    else:
        ck(checks, archive_dir.is_dir(), "rollback target archive directory exists before removal")
        shutil.rmtree(archive_dir)
    second_script = "probe\nrollback\nstatus\n"
    second, _ = supervisor_run(
        directory, durable, second_script, evidence_out, init_spec=None
    )
    ck(checks, second.returncode == 3, "rollback fails closed with exit 3 on %s archive" % mode)
    ck(checks, "rollback error code=REVO-ERR-ARCHIVE" in second.stdout, "rollback rejected with REVO-ERR-ARCHIVE on %s archive" % mode)
    ck(checks, "status current_generation=%s rollback_target=%s" % (G2, G1) in second.stdout, "current generation remains @g2 after archive rejection")
    evidence = json.loads(evidence_out.read_text())
    ck(checks, len(evidence["rollback_events"]) == 1, "one failed rollback event recorded for %s archive" % mode)
    ck(checks, not any(r["result"] == "succeeded" for r in evidence["rollback_events"]), "no succeeded rollback event when archive verification fails")
    expected_result = "failed_validation" if mode == "tampered" else "failed_not_available"
    ck(checks, all(r["result"] == expected_result for r in evidence["rollback_events"]), "rollback event result is %s for %s archive" % (expected_result, mode))
    ck(checks, not SUITE.validator.validate(evidence), "evidence remains schema-valid after archive rejection")


def case_c41_archive_tampered(checks: list[str]) -> None:
    tamper_phase("c41", "tampered", checks)


def case_c42_archive_missing(checks: list[str]) -> None:
    tamper_phase("c42", "missing", checks)


def case_c43_evidence_determinism(checks: list[str]) -> None:
    outputs = []
    evidences = []
    for tag in ("run-1", "run-2"):
        directory = SUITE.case_dir("c43") / tag
        directory.mkdir(parents=True)
        init = write_spec_file(directory, G1, b"bytecode-v1")
        spec2 = write_spec_file(directory, G2, b"bytecode-v2")
        side_effect = directory / "side.flag"
        result, evidence_out = supervisor_run(
            directory,
            directory / "durable",
            replace_rollback_script(spec2, with_fault=True),
            directory / "evidence.json",
            init_spec=init,
            extra_worker="--side-effect-file %s" % side_effect,
        )
        if result.returncode != 0:
            raise CaseFailure("determinism run %s failed: %s" % (tag, result.stderr))
        outputs.append(result.stdout)
        evidences.append(evidence_out.read_bytes())
    ck(checks, outputs[0] == outputs[1], "identical script sequence produces byte-identical stdout")
    ck(checks, evidences[0] == evidences[1], "identical script sequence produces byte-identical runtime evidence")
    ck(checks, sha256_hex(evidences[0]) == sha256_hex(evidences[1]), "evidence sha-256 equal across runs")
    ck(checks, b"/Users" not in evidences[0] and b"/var/" not in evidences[0], "evidence contains no absolute filesystem paths")


def case_c44_evidence_schema(checks: list[str]) -> None:
    examples = sorted(FIXTURES_DIR.glob("*.json"))
    ck(checks, len(examples) == 13, "thirteen example records under spec/runtime/fixtures")
    valid = 0
    for path in examples:
        record = json.loads(path.read_text())
        errors = SUITE.validator.validate(record)
        if errors:
            raise CaseFailure("example %s invalid: %s" % (path.name, errors[0]))
        valid += 1
    ck(checks, valid == 13, "all 13 example records validate against the schema")
    evidence_files = list(SUITE.supervisor_evidence_files)
    ck(checks, len(evidence_files) >= 8, "collected runtime evidence from %d supervisor runs" % len(evidence_files))
    for path in evidence_files:
        record = json.loads(path.read_text())
        errors = SUITE.validator.validate(record)
        if errors:
            raise CaseFailure("emitted evidence %s invalid: %s" % (path.name, errors[0]))
    ck(checks, True, "every emitted runtime evidence record validates against schema")
    negative = {"record_kind": "themis.runtime_evidence.v1", "schema_version": "1.1"}
    ck(checks, len(SUITE.validator.validate(negative)) > 0, "schema validator rejects incomplete runtime evidence")
    record = json.loads((FIXTURES_DIR / "runtime-evidence.json").read_text())
    record["extra_member"] = 1
    ck(checks, len(SUITE.validator.validate(record)) > 0, "schema validator rejects unknown member (closed object)")


def case_c45_policy_ready_succeeded(checks: list[str]) -> None:
    evidence = SUITE.saved_evidence.get("c32")
    if evidence is None:
        case_c32_replace_rollback_artifact([])
        evidence = SUITE.saved_evidence["c32"]
    ok, reasons = evaluate_policy_rollback_readiness(
        evidence, evidence["build_artifact_hash"]["digest"], G2
    )
    ck(checks, ok is True and reasons == [], "POL-ROLLBACK-READINESS ready on succeeded rollback evidence")
    ck(checks, evidence["runtime_evidence_version"] == "0.0.1", "supported runtime_evidence_version observed")
    ck(checks, evidence["evidence_class"] == "test", "evidence_class is test")


def case_c46_policy_ready_irreversible(checks: list[str]) -> None:
    evidence = SUITE.saved_evidence.get("c36")
    ck(checks, evidence is not None, "irreversible evidence collected")
    ok, reasons = evaluate_policy_rollback_readiness(
        evidence, evidence["build_artifact_hash"]["digest"], G1
    )
    ck(checks, ok is True and reasons == [], "POL-ROLLBACK-READINESS ready on irreversible rollback evidence via failed_not_available/irreversible_no_reverse")


def case_c47_policy_fails_closed_conditions(checks: list[str]) -> None:
    base = SUITE.saved_evidence.get("c32")
    if base is None:
        case_c32_replace_rollback_artifact([])
        base = SUITE.saved_evidence["c32"]

    def mutated(fn):
        copy = json.loads(json.dumps(base))
        fn(copy)
        return copy

    ok, reasons = evaluate_policy_rollback_readiness(None, base["build_artifact_hash"]["digest"], G2)
    ck(checks, not ok and reasons == ["runtime_evidence_missing"], "missing evidence yields runtime_evidence_missing")
    ok, reasons = evaluate_policy_rollback_readiness(
        mutated(lambda e: e.__setitem__("rollback_events", [])), base["build_artifact_hash"]["digest"], G2
    )
    ck(checks, not ok and "rollback_not_observed" in reasons, "missing rollback event yields rollback_not_observed")
    ok, reasons = evaluate_policy_rollback_readiness(
        mutated(lambda e: [g.__setitem__("state", "reclaimed") for g in e["module_generations"] if g["generation"] == G2]),
        base["build_artifact_hash"]["digest"],
        G2,
    )
    ck(checks, not ok and "rollback_target_not_retained" in reasons, "reclaimed rollback target yields rollback_target_not_retained")
    ok, reasons = evaluate_policy_rollback_readiness(
        mutated(lambda e: e.__setitem__("supervisor_events", [x for x in e["supervisor_events"] if x["event"] != "fault_injection"])),
        base["build_artifact_hash"]["digest"],
        G2,
    )
    ck(checks, not ok and "supervisor_evidence_incomplete" in reasons, "missing fault_injection event yields supervisor_evidence_incomplete")
    ok, reasons = evaluate_policy_rollback_readiness(
        mutated(
            lambda e: [
                (x.__setitem__("to_generation", G3), x.__setitem__("from_generation", G3))
                for x in e["replacement_events"]
            ]
            and None
        ),
        base["build_artifact_hash"]["digest"],
        G2,
    )
    ck(checks, not ok and "no_replacement_event" in reasons, "no replacement event for current generation yields no_replacement_event")


def case_c48_policy_fails_closed_version_hash(checks: list[str]) -> None:
    base = SUITE.saved_evidence.get("c32")
    if base is None:
        case_c32_replace_rollback_artifact([])
        base = SUITE.saved_evidence["c32"]

    def mutated(fn):
        copy = json.loads(json.dumps(base))
        fn(copy)
        return copy

    ok, reasons = evaluate_policy_rollback_readiness(
        mutated(lambda e: e.__setitem__("runtime_evidence_version", "9.9.9")), base["build_artifact_hash"]["digest"], G2
    )
    ck(checks, not ok and "unsupported_runtime_evidence_version" in reasons, "unsupported runtime_evidence_version fails closed")
    ok, reasons = evaluate_policy_rollback_readiness(base, "f" * 64, G2)
    ck(checks, not ok and "artifact_hash_mismatch" in reasons, "build_artifact_hash mismatch fails closed")


# ---------------------------------------------------------------------------
# F4c additions: direction validation, crash-window recovery rows, slow-start
# readiness, LOAD-05 layout scope and the closed section 8 error code table
# ---------------------------------------------------------------------------


def case_c49_direction_invalid(checks: list[str]) -> None:
    directory = SUITE.case_dir("c49")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    spec2 = write_spec_file(directory, G2, b"bytecode-v2")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    script = "\n".join(
        [
            "probe",
            "retain %s" % spec2,
            "replace %s mig.bogus bogus" % G2,
            "replace %s mig.bogus Forward" % G2,
            "status",
        ]
    ) + "\n"
    result, _ = supervisor_run(directory, durable, script, evidence_out, init_spec=init)
    ck(checks, result.returncode == 0, "invalid direction is an expected rejection; supervisor keeps running")
    ck(checks, result.stdout.count("replace error code=REVO-ERR-MIGRATION") == 2, "bogus and wrongly cased direction rejected with REVO-ERR-MIGRATION")
    ck(checks, "replace outcome=committed" not in result.stdout, "invalid direction never commits a replacement")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G1, G1) in result.stdout, "old generation @g1 stays current and rollback target")
    state = json.loads((durable / "state.json").read_text())
    ck(checks, state["pending_replacement_id"] is None and state["current_generation"]["generation"] == G1, "no pending replacement recorded after direction rejection")
    ck(checks, state["write_seq"] == 1, "direction rejection performs no durable state write (write_seq stays 1)")
    ck(checks, not (durable / "pending.json").exists(), "no pending.json written for an invalid direction")
    evidence = save_evidence("c49", evidence_out, checks)
    aborted = [e for e in evidence["replacement_events"] if e["outcome"] == "aborted"]
    ck(checks, len(aborted) == 2, "evidence records two aborted replacement events")
    ck(checks, all(e["rejection_code"] == "REVO-ERR-MIGRATION" for e in aborted), "aborted events carry REVO-ERR-MIGRATION")
    ck(checks, all(e["to_generation"] == G2 and e["from_generation"] == G1 and e["migration_id"] == "mig.bogus" for e in aborted), "aborted events name @g1 to @g2 and the rejected migration id")
    ck(checks, not any(e["outcome"] == "committed" for e in evidence["replacement_events"]), "evidence contains no committed replacement")
    probes = [e for e in evidence["supervisor_events"] if e["event"] == "health_probe"]
    ck(checks, "generation=%s" % G1 in probes[-1]["detail"], "worker keeps serving @g1 after direction rejection")


def crash_window_phase_one(case_id: str) -> tuple[Path, Path, Path]:
    directory = SUITE.case_dir(case_id)
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    phase1 = supervisor_serve_cmd(
        durable, evidence_out, init_spec=init, retains=[], probes="1", interval="5"
    )
    first = subprocess.run(phase1, capture_output=True, text=True, timeout=60)
    if first.returncode != 0 or "recovered=false" not in first.stdout:
        raise CaseFailure("first clean startup failed rc=%s" % first.returncode)
    return directory, durable, evidence_out


def case_c50_crash_window_state_flag(checks: list[str]) -> None:
    directory, durable, evidence_out = crash_window_phase_one("c50")
    init = directory / ("spec-%s.json" % G1.replace("@", "_").replace(".", "_"))
    ck(checks, (durable / "state.json").is_file(), "phase one wrote durable state")
    state = json.loads((durable / "state.json").read_text())
    state["write_seq"] += 1
    state["pending_replacement_id"] = "repl-0099"
    crash_seq = state["write_seq"]
    (durable / "state.json").write_text(json.dumps(state))
    ck(checks, not (durable / "pending.json").exists(), "crash window row: state flag set, pending.json absent")
    (durable / "running.marker").write_text("999999\n")
    phase2 = supervisor_serve_cmd(
        durable, evidence_out, init_spec=init, retains=[], probes="1", interval="5"
    )
    second = subprocess.run(phase2, capture_output=True, text=True, timeout=60)
    ck(checks, second.returncode == 0, "recovery from state-flagged pending without pending.json exits 0")
    ck(checks, "started generation=%s recovered=true" % G1 in second.stdout, "recovery keeps @g1 as current")
    state_after = json.loads((durable / "state.json").read_text())
    ck(checks, state_after["pending_replacement_id"] is None and state_after["current_generation"]["generation"] == G1, "pending flag cleared, current stays @g1")
    ck(checks, state_after["write_seq"] > crash_seq, "recovery advances write_seq past the crash record")
    ck(checks, not (durable / "pending.json").exists(), "no pending.json appears after recovery")
    evidence = save_evidence("c50", evidence_out, checks)
    aborted = [e for e in evidence["replacement_events"] if e["event_id"] == "repl-0099" and e["outcome"] == "aborted"]
    ck(checks, len(aborted) == 1 and aborted[0]["from_generation"] == G1, "evidence records aborted replacement repl-0099 from @g1")
    ck(checks, any(e["event"] == "fault_injection" and "no pending.json" in e["detail"] for e in evidence["supervisor_events"]), "evidence records fault injection naming the missing pending.json")
    ck(checks, any(e["event"] == "recovery" and "pending replacement repl-0099 discarded" in e["detail"] for e in evidence["supervisor_events"]), "evidence records recovery discarding repl-0099")


def case_c51_crash_window_pending_without_state_flag(checks: list[str]) -> None:
    directory, durable, evidence_out = crash_window_phase_one("c51")
    init = directory / ("spec-%s.json" % G1.replace("@", "_").replace(".", "_"))
    state = json.loads((durable / "state.json").read_text())
    ck(checks, state["pending_replacement_id"] is None, "phase one state carries no pending flag")
    pending = {
        "replacement_id": "repl-0099",
        "module_id": MODULE_ID,
        "from_generation": G1,
        "to_generation": G2,
        "migration_id": "mig.order.g1-g2",
        "direction": "forward",
    }
    (durable / "pending.json").write_text(json.dumps(pending))
    (durable / "running.marker").write_text("999999\n")
    phase2 = supervisor_serve_cmd(
        durable, evidence_out, init_spec=init, retains=[], probes="1", interval="5"
    )
    second = subprocess.run(phase2, capture_output=True, text=True, timeout=60)
    ck(checks, second.returncode == 0, "recovery from pending.json without state flag exits 0")
    ck(checks, "started generation=%s recovered=true" % G1 in second.stdout, "recovery keeps @g1 as current")
    state_after = json.loads((durable / "state.json").read_text())
    ck(checks, state_after["pending_replacement_id"] is None and state_after["current_generation"]["generation"] == G1, "pending cleared, current stays @g1")
    ck(checks, state_after["write_seq"] > state["write_seq"], "recovery advances write_seq past the clean record")
    ck(checks, not (durable / "pending.json").exists(), "pending.json removed after recovery")
    evidence = save_evidence("c51", evidence_out, checks)
    aborted = [e for e in evidence["replacement_events"] if e["event_id"] == "repl-0099" and e["outcome"] == "aborted"]
    ck(checks, len(aborted) == 1 and aborted[0]["to_generation"] == G2 and aborted[0]["from_generation"] == G1, "evidence records aborted repl-0099 from @g1 to @g2")
    ck(checks, any(e["event"] == "fault_injection" and "pending replacement repl-0099 in flight" in e["detail"] for e in evidence["supervisor_events"]), "evidence records fault injection for the in-flight pending record")
    ck(checks, any(e["event"] == "recovery" and "pending replacement repl-0099 discarded" in e["detail"] for e in evidence["supervisor_events"]), "evidence records recovery discarding repl-0099")


def case_c52_slow_start_readiness(checks: list[str]) -> None:
    directory = SUITE.case_dir("c52")
    directory.mkdir(parents=True)
    init = write_spec_file(directory, G1, b"bytecode-v1")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    result, _ = supervisor_run(
        directory,
        durable,
        "probe\nstatus\n",
        evidence_out,
        init_spec=init,
        extra_worker="--start-delay-ms 400",
        extra_args=[
            "--probe-timeout-ms",
            "120",
            "--worker-start-timeout-ms",
            "3000",
            "--max-restarts",
            "1",
            "--period-seconds",
            "60",
        ],
    )
    ck(checks, result.returncode == 0, "slow-starting worker within worker_start_timeout_ms does not fail closed")
    ck(checks, "probe outcome=no_failure" in result.stdout, "scripted probe after slow start reports no_failure")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G1, G1) in result.stdout, "worker runs on durable generation @g1")
    evidence = save_evidence("c52", evidence_out, checks)
    events = evidence["supervisor_events"]
    probes = [e for e in events if e["event"] == "health_probe"]
    restarts = [e for e in events if e["event"] == "restart"]
    recoveries = [e for e in events if e["event"] == "recovery"]
    escalations = [e for e in events if e["event"] == "escalation"]
    ck(checks, any("status=unreachable" in e["detail"] for e in probes), "initial probe recorded unreachable on the short probe timeout")
    ck(checks, len(restarts) == 1, "slow start costs exactly one bounded restart, not a restart loop")
    ck(checks, len(escalations) == 0, "no escalation fail_closed_stop on slow start")
    ck(checks, any("status=healthy" in e["detail"] for e in probes), "readiness probe within worker_start_timeout_ms observes healthy")
    ck(checks, len(recoveries) >= 1, "recovery event recorded after slow-start restart")
    ck(checks, evidence["rollback_events"] == [], "no rollback event on slow-start recovery")


def case_c53_load05_layout_scope(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "layout-change")
    ck(checks, obs["default_structures"] == ["fat_value", "handle", "record", "scalar"], "default manifest abi_profile.structures observed")
    ck(checks, obs["abi_code"] == "REVO-ERR-ABI", "abi_profile.structures change rejected with REVO-ERR-ABI")
    ck(checks, obs["current_after_abi"] == "qa.layout.change@g1", "structure-class change leaves @g1 current")
    ck(checks, obs["aborted_outcome"] == "aborted" and obs["aborted_code"] == "REVO-ERR-ABI", "aborted replacement event carries REVO-ERR-ABI")
    ck(checks, obs["body_only_ok"] is True and obs["current_after_body"] == "qa.layout.change@g2" and obs["call"] == "I64(2)", "body-only candidate with unchanged manifest members commits under LOAD-02")
    spec_text = (ROOT / "spec" / "runtime" / "themis-runtime-evolution.md").read_text()
    ck(checks, "field_layout" in spec_text and "offset" in spec_text and "size" in spec_text and "type" in spec_text, "spec LOAD-05 defines the field-level layout entries (record, field, offset, size, type)")
    ck(checks, "same total size" in spec_text, "spec LOAD-05 states that a same total size field-layout change is rejected")
    ck(checks, "Explicit limitation" not in spec_text, "spec no longer records the field-level layout limitation")
    runtime_readme = (COMPILER_DIR / "crates" / "runtime" / "README.md").read_text()
    ck(checks, "field_layout" in runtime_readme and "LOAD-05" in runtime_readme, "runtime crate README documents the LOAD-05 field_layout detection")
    schema = json.loads(SCHEMA_PATH.read_text())
    manifest_props = set(schema["$defs"]["reloadable_unit_manifest"]["properties"].keys())
    abi_props = set(schema["$defs"]["abi_profile"]["properties"].keys())
    ck(checks, manifest_props == {"record_kind", "schema_version", "module_id", "generation", "tier", "carrier", "tir_hash", "bytecode_version", "abi_profile", "field_layout", "dispatch_slots"}, "manifest schema carries the optional field_layout member")
    ck(checks, abi_props == {"abi_profile_version", "target_triple", "structures"}, "abi_profile schema layout-bearing members are the structure classes")
    ck(checks, schema["$defs"]["schema_version"]["const"] == "1.1", "record schema_version is 1.1")
    ck(checks, "field_layout_entry" in schema["$defs"], "schema defines the field_layout_entry record")


def case_c55_native_lifecycle(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "native-lifecycle")
    ck(checks, obs["load_g1_ok"] is True and obs["call_g1"] == "I64(1)", "L2 aot_native generation @g1 loads and executes")
    ck(checks, obs["frame_g1"] == "Ok(I64(1))" and obs["frame_after_replace"] == "Ok(I64(1))", "live native frame completes on @g1 after replacement")
    ck(checks, obs["replace_ok"] is True and obs["call_g2"] == "I64(2)", "native replacement makes @g2 current and a new call enters @g2")
    ck(checks, obs["report_reclaimable"] is False and obs["report_categories"] == ["stack_frame"], "native registry report lists the live stack_frame and is not reclaimable")
    ck(checks, obs["blocked_code"] == "REV-E-REACHABLE", "native unload blocked by the reachability registry")
    ck(checks, obs["third_code"] == "BC-GEN-THIRD-LOAD" and obs["third_evidence_code"] == "BC-GEN-THIRD-LOAD", "third native load fails closed with BC-GEN-THIRD-LOAD and records the rejection")
    ck(checks, obs["g1_reclaimed_while_held"] is False, "no native generation reclaimed while the frame is held")
    ck(checks, obs["quiesce_accepted"] is True and obs["quiesce_level"] == "version", "native quiescence accepted at version level")
    ck(checks, obs["unload_g1_ok"] is True and obs["g1_reclaimed_after"] is True, "native old generation reclaimed after release and accepted quiescence")
    ck(checks, obs["rollback_before_g3"] == "REVO-ERR-ROLLBACK-UNAVAILABLE", "rollback with no retained old generation rejected REVO-ERR-ROLLBACK-UNAVAILABLE")
    ck(checks, obs["load_g3_ok"] is True and obs["call_g3"] == "I64(3)", "native third generation loads after reclaim and executes")
    ck(checks, obs["rollback_current"] == "qa.native.lifecycle@g2" and obs["rollback_previous"] == "qa.native.lifecycle@g3" and obs["rollback_result"] == "succeeded", "native rollback switches dispatch back to @g2")
    ck(checks, obs["call_after_rollback"] == "I64(2)" and obs["dispatch_generation"] == "qa.native.lifecycle@g2", "native rollback dispatch slot and call observe @g2")
    ck(checks, obs["carriers"] == ["aot_native", "aot_native", "aot_native"], "native lifecycle evidence records the aot_native carrier for every generation")


def case_c56_field_layout_detection(checks: list[str]) -> None:
    obs = probe(SUITE.probe_bin, "layout-change")
    ck(checks, obs["field_layout_code"] == "REVO-ERR-ABI", "same-size field-layout swap rejected with REVO-ERR-ABI")
    ck(checks, obs["current_after_layout"] == "qa.layout.change@g1", "field-layout change leaves @g1 current")
    ck(checks, obs["field_layout_outcome"] == "aborted" and obs["field_layout_event_code"] == "REVO-ERR-ABI", "aborted replacement event carries REVO-ERR-ABI for the layout change")
    ck(checks, "offset, size or type" in obs["field_layout_message"], "REVO-ERR-ABI message names the changed field offset, size or type")
    ck(checks, obs["omit_code"] == "REVO-ERR-ABI", "incoming generation omitting field_layout while current carries one rejected with REVO-ERR-ABI")
    ck(checks, obs["current_after_omit"] == "qa.layout.change@g1", "omitted-layout rejection leaves @g1 current")
    ck(checks, obs["body_only_ok"] is True and obs["current_after_body"] == "qa.layout.change@g2", "unchanged field_layout body-only candidate commits")
    tests_text = (COMPILER_DIR / "crates" / "runtime" / "tests" / "stage_f.rs").read_text()
    ck(checks, "fn change_class_field_layout_same_size_change_rejected_abi" in tests_text, "crate test covers the same-size field-layout change")
    ck(checks, "fn native_unsupported_assets_keep_revo_err_tier" in tests_text, "crate test covers REVO-ERR-TIER for genuinely unsupported assets")
    ck(checks, "fn native_tier_or_carrier_change_on_reload_rejected_tier" in tests_text, "crate test covers tier/carrier stability across a reload")


def case_c57_supervisor_native_archive(checks: list[str]) -> None:
    directory = SUITE.case_dir("c57")
    directory.mkdir(parents=True)
    init = write_native_spec_file(directory, G1, b"native-object-v1")
    spec2 = write_native_spec_file(directory, G2, b"native-object-v2")
    durable = directory / "durable"
    evidence_out = directory / "evidence.json"
    result, _ = supervisor_run(
        directory,
        durable,
        replace_rollback_script(spec2),
        evidence_out,
        init_spec=init,
    )
    ck(checks, result.returncode == 0, "native replace and rollback script exits 0")
    ck(checks, "replace outcome=committed" in result.stdout, "native replacement commits")
    ck(checks, "rollback result=succeeded" in result.stdout, "native rollback via retained native archive succeeds")
    ck(checks, "status current_generation=%s rollback_target=%s" % (G1, G2) in result.stdout, "native rollback switches current to @g1 with @g2 rollback target")
    state = json.loads((durable / "state.json").read_text())
    ck(checks, not SUITE.validator.validate(state), "durable state record is schema-valid")
    ck(checks, state["current_generation"]["generation"] == G1 and state["rollback_target"]["generation"] == G2, "durable state records the native generations")
    archive_dir = durable / "archives" / G2.replace("@", "_")
    archive_record = json.loads((archive_dir / "archive.json").read_text())
    ck(checks, not SUITE.validator.validate(archive_record), "retained native generation archive record is schema-valid")
    ck(checks, archive_record["tier"] == "L2" and archive_record["carrier"] == "aot_native" and archive_record["bytecode_version"] is None, "native archive records tier L2, carrier aot_native and null bytecode_version")
    ck(checks, archive_record["artifacts"] == [{"artifact_kind": "native_object", "artifact_digest": archive_record["artifacts"][0]["artifact_digest"]}], "native archive carries one native_object artifact")
    ck(checks, archive_record["artifacts"][0]["artifact_digest"]["digest"] == sha256_hex(b"native-object-v2"), "native archive digest binds the deployed native payload bytes")
    ck(checks, sha256_file(archive_dir / "archive.json") == state["rollback_target"]["archive_digest"]["digest"], "rollback target archive_digest matches sha-256 of archive.json")
    payload = archive_dir / "artifact-0-native_object"
    ck(checks, payload.is_file() and payload.read_bytes() == b"native-object-v2", "retained native payload is restorable")
    evidence = save_evidence("c57", evidence_out, checks)
    committed = [e for e in evidence["replacement_events"] if e["outcome"] == "committed"]
    ck(checks, len(committed) == 1 and committed[0]["to_generation"] == G2, "native evidence records one committed replacement to @g2")
    rollbacks = evidence["rollback_events"]
    ck(checks, len(rollbacks) == 1 and rollbacks[0]["result"] == "succeeded" and rollbacks[0]["from_generation"] == G2 and rollbacks[0]["to_generation"] == G1, "native evidence records succeeded rollback from @g2 to @g1")


def case_c54_error_code_table_closed(checks: list[str]) -> None:
    spec_text = (ROOT / "spec" / "runtime" / "themis-runtime-evolution.md").read_text()
    start = spec_text.index("## 8. Stable error codes")
    end = spec_text.index("## 9. Versioning, compatibility and scope limits")
    section = spec_text[start:end]
    rows = re.findall(r"^\| `([A-Za-z0-9_-]+)` \|", section, re.M)
    expected_rows = {
        "REVO-ERR-MANIFEST", "REVO-ERR-TIER", "REVO-ERR-ABI", "REVO-ERR-HANDLE-CATEGORY",
        "REVO-ERR-REPORT", "REVO-ERR-QUIESCE", "REVO-ERR-MIGRATION", "REVO-ERR-MIGRATION-VALIDATION",
        "REVO-ERR-UNKNOWN-MODULE", "REVO-ERR-UNKNOWN-EXPORT", "REVO-ERR-UNKNOWN-GENERATION",
        "REVO-ERR-INVALID-HANDLE", "REVO-ERR-INVALID-CONTAINER", "REVO-ERR-ROLLBACK-UNAVAILABLE",
        "REVO-ERR-ROLLBACK-IRREVERSIBLE", "REVO-ERR-INVALID-STATE", "REVO-ERR-VM",
        "REV-E-REACHABLE", "REVO-ERR-HEALTH-ECHO", "REVO-ERR-RESTART-POLICY", "REVO-ERR-ARCHIVE",
        "REVO-ERR-DEPLOYMENT", "REVO-ERR-STALE", "REVO-ERR-DURABLE-STATE", "REVO-ERR-PROTOCOL",
        "REVO-ERR-WORKER-SPAWN",
    }
    ck(checks, len(rows) == 26, "section 8 table has 26 code rows")
    ck(checks, set(rows) == expected_rows, "section 8 code rows match the closed table of THEMIS-REVEVO-001 0.1.0")
    ck(checks, "REV-E-MIGRATION" not in rows, "REV-E-MIGRATION is not a table code row")
    ck(checks, "`REV-E-MIGRATION` is not an error code" in section, "section 8 records REV-E-MIGRATION as a message prefix")
    reused = ["BC-GEN-IDENTITY", "BC-GEN-THIRD-LOAD", "BV-GEN-MISMATCH", "TIR-CHANGE-CLASS-01"]
    ck(checks, all(code in section for code in reused), "section 8 names the reused codes owned by other artifacts")
    suite_codes = {
        "REV-E-REACHABLE", "REVO-ERR-TIER", "REVO-ERR-QUIESCE", "REVO-ERR-UNKNOWN-GENERATION",
        "REVO-ERR-INVALID-STATE", "REVO-ERR-STALE", "REVO-ERR-DEPLOYMENT", "REVO-ERR-ARCHIVE",
        "REVO-ERR-MIGRATION", "REVO-ERR-MIGRATION-VALIDATION", "REVO-ERR-ABI", "REVO-ERR-RESTART-POLICY",
        "BC-GEN-THIRD-LOAD", "TIR-CHANGE-CLASS-01",
    }
    allowed = set(rows) | set(reused)
    missing = sorted(code for code in suite_codes if code not in allowed)
    ck(checks, missing == [], "every code asserted by this suite is owned by section 8 or a reused artifact: %s" % (missing or "none"))
    readme_text = (HERE / "README.md").read_text()
    ck(checks, "outside the artifact's stable code table" not in readme_text, "README no longer claims expected codes are outside the artifact table")


def case_c58_native_executable_bridge(checks: list[str]) -> None:
    spec_text = (ROOT / "spec" / "runtime" / "themis-runtime-evolution.md").read_text()
    tests_text = (
        COMPILER_DIR / "crates" / "runtime" / "tests" / "native_exec.rs"
    ).read_text()
    if not ensure_native_toolchain():
        ck(checks, True, "pinned macOS ARM64 native toolchain unavailable on this host; machine-code execution is covered there by the themis-runtime integration test tests/native_exec.rs")
        ck(checks, "DECIDED limitation" in spec_text and "native executable" in spec_text, "spec records the DECIDED in-process boundary and the native executable bridge")
        ck(checks, "fn native_executable_bridge_runs_llvm_generated_code" in tests_text, "crate integration test covers LLVM-generated native execution")
        ck(checks, "fn native_library_object_exposes_module_meta_and_export_symbol" in tests_text, "crate integration test decodes a real native library object's module_meta and export symbol")
        return
    directory = SUITE.case_dir("c58")
    directory.mkdir(parents=True)
    module = "qa.native.exec"
    g1 = module + "@g1"
    g2 = module + "@g2"
    g3 = module + "@g3"
    for name, generation, value in (("g1", g1, 1), ("g2", g2, 2), ("g3", g3, 3)):
        exe = build_native_executable(directory, module, generation, value, name)
        direct = subprocess.run([str(exe)], capture_output=True, timeout=60)
        ck(checks, direct.returncode == value, "LLVM-generated Mach-O executable for %s exits with %d" % (generation, value))
    obs = probe(SUITE.probe_bin, "native-executable", str(directory))
    ck(checks, obs["load_g1_ok"] is True and obs["call_g1"] == "I64(1)", "real LLVM-built native generation @g1 loads and executes through the executable bridge")
    ck(checks, obs["frame_g1"] == "Ok(I64(1))" and obs["frame_after_replace"] == "Ok(I64(1))", "live frame completes on the @g1 native executable after replacement")
    ck(checks, obs["replace_ok"] is True and obs["call_g2"] == "I64(2)", "replacement makes the @g2 native executable current and a new call enters it")
    ck(checks, obs["report_reclaimable"] is False and obs["report_categories"] == ["stack_frame"], "registry report lists the live frame and is not reclaimable")
    ck(checks, obs["blocked_code"] == "REV-E-REACHABLE", "unload of the executed @g1 native generation blocked by the registry")
    ck(checks, obs["third_code"] == "BC-GEN-THIRD-LOAD", "third native executable load fails closed with BC-GEN-THIRD-LOAD")
    ck(checks, obs["quiesce_accepted"] is True and obs["quiesce_level"] == "version", "quiescence accepted at version level after release")
    ck(checks, obs["unload_g1_ok"] is True and obs["g1_reclaimed"] is True, "executed @g1 native generation reclaimed after release and accepted quiescence")
    ck(checks, obs["load_g3_ok"] is True and obs["call_g3"] == "I64(3)", "third native executable loads after reclaim and executes")
    ck(checks, obs["rollback_current"] == g2 and obs["call_after_rollback"] == "I64(2)", "rollback switches dispatch to the @g2 native executable and executes it")
    ck(checks, obs["carriers"] == ["aot_native", "aot_native", "aot_native"], "evidence records the aot_native carrier for every executed generation")
    ck(checks, "DECIDED limitation" in spec_text and "native executable" in spec_text, "spec records the DECIDED in-process boundary and the native executable bridge")
    ck(checks, "fn native_executable_bridge_runs_llvm_generated_code" in tests_text, "crate integration test covers LLVM-generated native execution")
    ck(checks, "fn native_library_object_exposes_module_meta_and_export_symbol" in tests_text, "crate integration test decodes a real native library object's module_meta and export symbol")


# ---------------------------------------------------------------------------
# Case registry
# ---------------------------------------------------------------------------


CASES = [
    ("C01", "LOAD-01 module load, generation identity, export table and evidence", "THEMIS-REVEVO-001 6.2 LOAD-01; D-13", case_c01_load01),
    ("C02", "LOAD-02 replace while stack frame active; live frame completes on old", "THEMIS-REVEVO-001 6.2 LOAD-02; 6.3", case_c02_load02),
    ("C03", "LOAD-03 third load while old reachable fails closed, no purge-kill", "THEMIS-REVEVO-001 6.2 LOAD-03; D-13", case_c03_load03),
    ("C04", "LOAD-04 unload gate over six handle categories in order", "THEMIS-REVEVO-001 6.2 LOAD-04; 2.3", case_c04_load04),
    ("C05", "LOAD-05 body-only accepted; export/signature TIR-CHANGE-CLASS-01; field-layout REVO-ERR-ABI", "THEMIS-REVEVO-001 6.2 LOAD-05; 1.4 step 5; 1.4 step 6", case_c05_load05),
    ("C06", "MIG-01 forward contract validates then commits and transforms state", "THEMIS-REVEVO-001 6.2 MIG-01; 3.2", case_c06_mig_forward),
    ("C07", "MIG-01 invalid contract aborts, keeps old generation, traffic continues", "THEMIS-REVEVO-001 6.2 MIG-01; 3.2", case_c07_mig_invalid_abort),
    ("C08", "MIG-01 state incompatibility reject_switch_rollback keeps old generation", "THEMIS-REVEVO-001 6.2 MIG-01; 3.2", case_c08_mig_incompat_rollback),
    ("C09", "MIG-01 irreversible rollback fail closed; reverse transform restores state", "THEMIS-REVEVO-001 6.2 MIG-01; 3.2", case_c09_mig_irreversible),
    ("C10", "Quiesce D-29 tier L0 maps to process; L0 aot_native loads and executes", "THEMIS-REVEVO-001 2.4; 1.1; D-29", case_c10_quiesce_l0),
    ("C11", "Quiesce D-29 tier L1 maps to process; L1 aot_native loads and executes", "THEMIS-REVEVO-001 2.4; 1.1; D-29", case_c11_quiesce_l1),
    ("C12", "Quiesce D-29 tier L2 maps to version; L2 aot_native loads and executes", "THEMIS-REVEVO-001 2.4; 1.1; D-29", case_c12_quiesce_l2),
    ("C13", "Quiesce D-29 tier L3 maps to version; L3 aot_native loads and executes", "THEMIS-REVEVO-001 2.4; 1.1; D-29", case_c13_quiesce_l3),
    ("C14", "Quiesce D-29 tier L4 maps to generation; accepted record", "THEMIS-REVEVO-001 2.4; 1.5", case_c14_quiesce_l4),
    ("C15", "Reachability stack_frame blocks unload with REV-E-REACHABLE, reclaim after release", "THEMIS-REVEVO-001 2.1; 2.3", category_case("stack_frame")),
    ("C16", "Reachability callback outstanding blocks unload, reclaim after release", "THEMIS-REVEVO-001 2.1; 2.3; 6.3", category_case("callback")),
    ("C17", "Reachability thread blocks unload across threads, reclaim after release", "THEMIS-REVEVO-001 2.1; 2.3; 6.3", category_case("thread")),
    ("C18", "Reachability task blocks unload, reclaim after release", "THEMIS-REVEVO-001 2.1; 2.3; 6.3", category_case("task")),
    ("C19", "Reachability function_reference blocks unload, reclaim after release", "THEMIS-REVEVO-001 2.1; 2.3; 6.3", category_case("function_reference")),
    ("C20", "Reachability external_handle blocks unload, reclaim after release", "THEMIS-REVEVO-001 2.1; 2.3", category_case("external_handle")),
    ("C21", "Negative: unknown generation rejected on report, register, unload and call", "THEMIS-REVEVO-001 2.2; 2.3", case_c21_unknown_generation),
    ("C22", "Negative: unload without accepted quiescence rejected REVO-ERR-QUIESCE", "THEMIS-REVEVO-001 1.5; 2.3", case_c22_unload_without_quiesce),
    ("C23", "Negative: unload of current generation rejected REVO-ERR-INVALID-STATE", "THEMIS-REVEVO-001 2.3", case_c23_unload_current),
    ("C24", "Quiesce not accepted while reachable; accepted record is schema-valid", "THEMIS-REVEVO-001 1.5; 2.4", case_c24_quiesce_blocked),
    ("C25", "Rollback is a switch to retained generation, dispatch swapped, evidence valid", "THEMIS-REVEVO-001 1.5; 4.4", case_c25_rollback_switch),
    ("C26", "Negative: stale durable write_seq rejected REVO-ERR-STALE", "THEMIS-REVEVO-001 4.5; 8", case_c26_stale_write_seq),
    ("C27", "Supervisor health probe, graceful stop, durable state and evidence", "THEMIS-REVEVO-001 4.1; 4.2; 4.5", case_c27_sup_probe_graceful),
    ("C28", "Supervisor health timeout triggers one bounded restart and recovers", "THEMIS-REVEVO-001 4.2; 4.3; 4.6", case_c28_health_timeout_restart),
    ("C29", "Supervisor unhealthy worker exhausts max_restarts and fails closed", "THEMIS-REVEVO-001 4.3; 8 REVO-ERR-RESTART-POLICY", case_c29_max_restarts_fail_closed),
    ("C30", "Worker SIGKILL recovery restarts durable generation, state intact", "THEMIS-REVEVO-001 4.6", case_c30_worker_sigkill),
    ("C31", "Supervisor SIGKILL then restart from same durable dir recovers state", "THEMIS-REVEVO-001 4.5; 4.6", case_c31_supervisor_sigkill),
    ("C32", "Supervisor replace and rollback using verified retained archive", "THEMIS-REVEVO-001 4.4; 3.3; SUP-01", case_c32_replace_rollback_artifact),
    ("C33", "Rollback limitation: external side effect is not undone", "THEMIS-REVEVO-001 4.7", case_c33_rollback_limitation),
    ("C34", "Negative: deployment record without documented limitation rejected", "THEMIS-REVEVO-001 4.7; 8 REVO-ERR-DEPLOYMENT", case_c34_deployment_undocumented),
    ("C35", "Negative: mechanism none with compensated true rejected", "THEMIS-REVEVO-001 4.7; 8 REVO-ERR-DEPLOYMENT", case_c35_deployment_none_compensated),
    ("C36", "Supervisor irreversible migration rollback fails closed", "THEMIS-REVEVO-001 3.2; 4.7", case_c36_irreversible_rollback),
    ("C37", "Supervisor invalid migration validation aborts, keeps old generation", "THEMIS-REVEVO-001 3.2; 3.3", case_c37_invalid_migration_abort),
    ("C38", "Supervisor third load rejected BC-GEN-THIRD-LOAD, no purge", "THEMIS-REVEVO-001 1.2; 2.3", case_c38_third_load),
    ("C39", "Worker death during pending replacement aborts keep old generation", "THEMIS-REVEVO-001 4.6", case_c39_pending_worker_death),
    ("C40", "Crash with pending replacement on disk aborts on recovery", "THEMIS-REVEVO-001 4.5; 4.6", case_c40_pending_on_disk_recovery),
    ("C41", "Negative: tampered rollback archive fails closed REVO-ERR-ARCHIVE", "THEMIS-REVEVO-001 4.4; 8 REVO-ERR-ARCHIVE", case_c41_archive_tampered),
    ("C42", "Negative: missing rollback archive fails closed REVO-ERR-ARCHIVE", "THEMIS-REVEVO-001 4.4; 8 REVO-ERR-ARCHIVE", case_c42_archive_missing),
    ("C43", "Identical supervisor sequence gives byte-identical stdout and evidence", "THEMIS-REVEVO-001 5; F2 determinism", case_c43_evidence_determinism),
    ("C44", "Runtime evidence schema: 13 examples and all emitted records valid", "THEMIS-REVEVO-001 7; schema", case_c44_evidence_schema),
    ("C45", "POL-ROLLBACK-READINESS ready on succeeded rollback evidence", "THEMIS-REVEVO-001 5; POL-ROLLBACK-READINESS", case_c45_policy_ready_succeeded),
    ("C46", "POL-ROLLBACK-READINESS ready on irreversible evidence", "THEMIS-REVEVO-001 5; POL-ROLLBACK-READINESS", case_c46_policy_ready_irreversible),
    ("C47", "POL-ROLLBACK-READINESS fails closed on missing conditions", "THEMIS-REVEVO-001 5; POL-ROLLBACK-READINESS", case_c47_policy_fails_closed_conditions),
    ("C48", "POL-ROLLBACK-READINESS fails closed on unsupported version or hash mismatch", "THEMIS-REVEVO-001 5; POL-ROLLBACK-READINESS", case_c48_policy_fails_closed_version_hash),
    ("C49", "Negative: migration direction outside the closed set rejected REVO-ERR-MIGRATION, no durable write", "THEMIS-REVEVO-001 3.1; 8 REVO-ERR-MIGRATION", case_c49_direction_invalid),
    ("C50", "Crash window: state pending flag without pending.json aborts on recovery with evidence", "THEMIS-REVEVO-001 4.5; 4.6; 7", case_c50_crash_window_state_flag),
    ("C51", "Crash window: pending.json without state flag aborts on recovery with evidence", "THEMIS-REVEVO-001 4.5; 4.6; 7", case_c51_crash_window_pending_without_state_flag),
    ("C52", "Supervisor slow-start readiness within worker_start_timeout_ms avoids restart loop", "THEMIS-REVEVO-001 4.2; 4.3; 4.6", case_c52_slow_start_readiness),
    ("C53", "LOAD-05 layout scope: field_layout schema member, spec and README updated", "THEMIS-REVEVO-001 6.2 LOAD-05; 9.3 item 7", case_c53_load05_layout_scope),
    ("C54", "Section 8 stable error code table closed over suite codes; REV-E-MIGRATION prefix only", "THEMIS-REVEVO-001 8", case_c54_error_code_table_closed),
    ("C55", "L0-L3 native lifecycle: load, dispatch, third load, reclaim, reload and rollback", "THEMIS-REVEVO-001 1.1; 1.2; 1.5; 2.3; D-29", case_c55_native_lifecycle),
    ("C56", "LOAD-05 field-level layout: same-size swap, type/name change and omission rejected REVO-ERR-ABI", "THEMIS-REVEVO-001 6.2 LOAD-05; 1.4 step 6", case_c56_field_layout_detection),
    ("C57", "Supervisor L2 aot_native generation archive retained, verified and rolled back", "THEMIS-REVEVO-001 4.4; 3.3; 1.1", case_c57_supervisor_native_archive),
    ("C58", "Native machine-code bridge: LLVM-generated executables load, dispatch, replace, roll back and reclaim", "THEMIS-REVEVO-001 1.1; 9.3 item 8; D-29", case_c58_native_executable_bridge),
]


def write_results(results: list[dict]) -> None:
    passed = sum(1 for r in results if r["passed"])
    failed = len(results) - passed
    payload = {
        "suite": "runtime-evolution",
        "cases": results,
        "summary": {"total": len(results), "passed": passed, "failed": failed},
    }
    (HERE / "RESULTS.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")
    lines = [
        "# Runtime-evolution conformance suite results",
        "",
        "Deterministic record of the last run; no timestamps, paths or process ids.",
        "",
        "- Total: %d" % len(results),
        "- Passed: %d" % passed,
        "- Failed: %d" % failed,
        "",
        "| Case | Title | Result | Checks | Spec |",
        "|---|---|---|---|---|",
    ]
    for item in results:
        lines.append(
            "| %s | %s | %s | %d | %s |"
            % (
                item["id"],
                item["title"],
                "PASS" if item["passed"] else "FAIL",
                len(item["checks"]),
                item["spec"],
            )
        )
    lines.append("")
    lines.append("## Checks per case")
    lines.append("")
    for item in results:
        lines.append("### %s - %s" % (item["id"], item["title"]))
        lines.append("")
        for check in item["checks"]:
            lines.append("- %s" % check)
        if item.get("failure"):
            lines.append("- FAILED: %s" % item["failure"])
        lines.append("")
    (HERE / "RESULTS.md").write_text("\n".join(lines).rstrip() + "\n")


def main() -> int:
    global TMP_ROOT
    TMP_ROOT = tempfile.mkdtemp(prefix="runtime-evolution-qa-")
    try:
        ensure_binaries()
        SUITE.validator = SchemaValidator(json.loads(SCHEMA_PATH.read_text()))
        SUITE.probe_bin = build_probe()
        SUITE.load_demo()
        results = []
        passed = 0
        for case_id, title, spec, func in CASES:
            checks: list[str] = []
            failure = None
            ok = True
            try:
                func(checks)
            except CaseFailure as error:
                ok = False
                failure = str(error)
            except Exception as error:  # noqa: BLE001 - report as case failure
                ok = False
                failure = "%s: %s" % (type(error).__name__, error)
            if ok:
                passed += 1
                print("%s PASS %s" % (case_id, title))
            else:
                print("%s FAIL %s :: %s" % (case_id, title, failure))
            results.append(
                {
                    "id": case_id,
                    "title": title,
                    "spec": spec,
                    "passed": ok,
                    "checks": checks,
                    "failure": failure,
                }
            )
        write_results(results)
        total = len(results)
        if passed == total:
            print("ALL %d CASES PASS" % total)
            return 0
        print("%d/%d CASES PASS, %d FAILED" % (passed, total, total - passed))
        return 1
    finally:
        shutil.rmtree(TMP_ROOT, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
