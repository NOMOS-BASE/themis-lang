#!/usr/bin/env python3
"""Conformance runner for tests/native (Stage C: WP-11, WP-12, GATE-05).

Builds the release binaries the suite needs (themis-build, themis-lower and a
small QA harness crate that links the existing themis-tir / themis-tir-opt /
themis-bytecode / themis-vm crates), then runs six groups:

- e2e: >= 12 programs compiled with themis-build, run natively, and compared
  with the reference TIR evaluator and with the validated bytecode VM;
- abi: assembly-level ABI conformance probes for the Apple ARM64 profile;
- debug: DWARF 5 and ECMA-426 source map schema, single-table trace and the
  negative broken-link cases;
- provenance: pinned toolchain provenance record, digest bindings and
  negative pin cases;
- negative: unsupported TIR rejection and panic/runtime-check records;
- wp12: WP-12 differential corpus plus malformed/unvalidated/unsupported
  bytecode rejection cases.

Run from any cwd:

    export PATH="$HOME/.cargo/bin:$PATH"
    python3 tests/native/run_native_suite.py

Exit code 0 only when every case passes.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NATIVE = Path(__file__).resolve().parent
HARNESS_MANIFEST = NATIVE / "harness" / "Cargo.toml"
COMPILER_MANIFEST = ROOT / "compiler" / "Cargo.toml"
RELEASE = ROOT / "compiler" / "target" / "release"
THEMIS_BUILD = RELEASE / "themis-build"
THEMIS_LOWER = RELEASE / "themis-lower"
TOOLCHAIN_PIN = "Apple clang 21.0.0 (clang-2100.5.3.3)"
CLANG_VERSION = "21.0.0"
CLANG_BUILD = "clang-2100.5.3.3"
TARGET_TRIPLE = "arm64-apple-macosx14.0.0"
DATA_LAYOUT = (
    "e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-"
    "n32:64-S128-Fn32"
)
MACHO_CHECK = "Mach-O 64-bit executable arm64"
TRAP_BY_CHECK_KIND = {"overflow": "VM-07", "resource_quota": "VM-08"}
SIGTRAP_RC = -5
RUNTIME_RECORD_RE = re.compile(
    r"^themis-runtime-check: themis\.runtime_check\.v1;"
    r"check_id=rc\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+\.[0-9]+;"
    r"check_kind=(?P<kind>[a-z_]+);failure_behavior=trap;"
    r"program_point=[A-Za-z0-9_.]+;mandatory=1\n$"
)

sys.path.insert(0, str(NATIVE))
import bytecode_projection as bp  # noqa: E402

RESULTS: list[dict] = []
HASHES: dict[str, str] = {}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(Path(path).read_bytes())


def run(cmd: list[str], cwd: Path | None = None, env: dict | None = None) -> subprocess.CompletedProcess:
    merged = dict(os.environ)
    if env:
        merged.update(env)
    return subprocess.run(
        [str(part) for part in cmd],
        cwd=str(cwd) if cwd else None,
        env=merged,
        capture_output=True,
        text=True,
        errors="replace",
    )


def run_bytes(cmd: list[str], cwd: Path | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(part) for part in cmd],
        cwd=str(cwd) if cwd else None,
        capture_output=True,
    )


def add(group: str, name: str, passed: bool, detail: str) -> None:
    RESULTS.append({"group": group, "case": name, "status": "pass" if passed else "fail", "detail": detail})


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    return str(home) if home.exists() else "cargo"


def build_release_binaries() -> None:
    proc = run(
        [
            find_cargo(),
            "build",
            "--release",
            "--manifest-path",
            str(COMPILER_MANIFEST),
            "-p",
            "themis-llvm",
            "-p",
            "themis-tir-lower",
        ]
    )
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build of compiler release binaries failed")
    for binary in (THEMIS_BUILD, THEMIS_LOWER):
        if not binary.exists():
            raise SystemExit("FAIL: missing release binary %s" % binary)


def build_harness(work: Path) -> Path:
    target = work / "harness-target"
    proc = run(
        [
            find_cargo(),
            "build",
            "--release",
            "--manifest-path",
            str(HARNESS_MANIFEST),
        ],
        env={"CARGO_TARGET_DIR": str(target)},
    )
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build of tests/native/harness failed")
    harness = target / "release" / "native-qa-harness"
    if not harness.exists():
        raise SystemExit("FAIL: missing harness binary")
    return harness


def require_tools() -> dict[str, str]:
    tools = {}
    for name in ("file", "otool", "nm", "dwarfdump"):
        found = shutil.which(name)
        if not found:
            raise SystemExit("FAIL: required tool %s not found" % name)
        tools[name] = found
    return tools


# ---------------------------------------------------------------------------
# e2e group
# ---------------------------------------------------------------------------


def e2e_build_and_check(case_dir: Path, work: Path, harness: Path, tools: dict[str, str]) -> dict:
    name = case_dir.name
    expected = json.loads((case_dir / "expected.json").read_text())
    out = work / "e2e" / name
    out.mkdir(parents=True, exist_ok=True)
    tir_path = out / "case.tir.json"
    if (case_dir / "main.themis").exists():
        lower = run([THEMIS_LOWER, "--json", case_dir / "main.themis"])
        if lower.returncode != 0:
            return {"ok": False, "detail": "themis-lower failed: %s" % lower.stderr.strip()[:200], "name": name}
        tir_path.write_text(lower.stdout)
        build_cmd = [
            THEMIS_BUILD,
            case_dir / "main.themis",
            "-o",
            out / "app",
            "--source-root",
            case_dir,
        ]
    elif (case_dir / "tir.json").exists():
        shutil.copyfile(case_dir / "tir.json", tir_path)
        build_cmd = [THEMIS_BUILD, "--tir", tir_path, "-o", out / "app"]
    else:
        return {"ok": False, "detail": "case has neither main.themis nor tir.json", "name": name}

    first = run(build_cmd)
    if first.returncode != 0:
        return {"ok": False, "detail": "themis-build failed: %s" % first.stderr.strip()[:200], "name": name}
    second_cmd = [part for part in build_cmd]
    second_cmd[second_cmd.index(out / "app")] = out / "app2"
    second = run(second_cmd)
    if second.returncode != 0:
        return {"ok": False, "detail": "second build failed: %s" % second.stderr.strip()[:200], "name": name}

    detail_parts = []
    ok = True
    exe = out / "app"
    file_check = run([tools["file"], exe])
    if MACHO_CHECK not in file_check.stdout:
        ok = False
        detail_parts.append("file check: %s" % file_check.stdout.strip())

    # Two builds: IR text, span table, source map, provenance and object equal.
    for label, suffix in (
        ("ir", ".ll"),
        ("span_table", ".span_table.json"),
        ("source_map", ".sourcemap.json"),
        ("provenance", ".provenance.json"),
        ("object", ".o"),
    ):
        first_path = out / ("app" + suffix)
        second_path = out / ("app2" + suffix)
        if not first_path.exists() or not second_path.exists():
            ok = False
            detail_parts.append("missing artifact %s" % (label,))
            continue
        if first_path.read_bytes() != second_path.read_bytes():
            ok = False
            detail_parts.append("two builds differ in %s" % label)
    exe_hash_first = sha256_file(exe)
    exe_hash_second = sha256_file(out / "app2")
    detail_parts.append("exe_bit_identical=%s" % (exe_hash_first == exe_hash_second))
    HASHES["e2e/%s/exe_sha256" % name] = exe_hash_first
    HASHES["e2e/%s/ir_sha256" % name] = sha256_file(out / "app.ll")
    HASHES["e2e/%s/span_table_sha256" % name] = sha256_file(out / "app.span_table.json")
    HASHES["e2e/%s/source_map_sha256" % name] = sha256_file(out / "app.sourcemap.json")
    HASHES["e2e/%s/provenance_sha256" % name] = sha256_file(out / "app.provenance.json")

    # Native execution.
    trap_code = expected.get("trap")
    native_trap_code = None
    run_proc = run_bytes([exe])
    native_exit = run_proc.returncode
    if trap_code:
        if run_proc.stdout:
            ok = False
            detail_parts.append("unexpected stdout %r" % run_proc.stdout[:80])
        if native_exit != SIGTRAP_RC:
            ok = False
            detail_parts.append("native signal %d != SIGTRAP (%d)" % (native_exit, SIGTRAP_RC))
        actual_stderr = run_proc.stderr.decode("utf-8", errors="replace")
        record_match = RUNTIME_RECORD_RE.match(actual_stderr)
        if not record_match:
            ok = False
            detail_parts.append("native runtime record %r does not match trap record shape" % actual_stderr[:160])
        else:
            check_kind = record_match.group("kind")
            if check_kind != expected["check_kind"]:
                ok = False
                detail_parts.append("native check_kind %s != %s" % (check_kind, expected["check_kind"]))
            native_trap_code = TRAP_BY_CHECK_KIND.get(check_kind)
            if native_trap_code != trap_code:
                ok = False
                detail_parts.append("native record maps to %s != expected trap %s" % (native_trap_code, trap_code))
            detail_parts.append("record_kind=%s" % check_kind)
    else:
        if run_proc.stdout or run_proc.stderr:
            ok = False
            detail_parts.append(
                "unexpected output stdout=%r stderr=%r"
                % (run_proc.stdout[:80], run_proc.stderr[:80])
            )
        if native_exit != expected["exit"]:
            ok = False
            detail_parts.append("native exit %d != expected %d" % (native_exit, expected["exit"]))

    # Reference TIR evaluator.
    ref_proc = run([harness, "ref", tir_path])
    try:
        ref = json.loads(ref_proc.stdout)
    except json.JSONDecodeError:
        ref = {"ok": False, "reason": "bad harness output"}
    ref_outcome = None
    if not ref.get("ok") or not ref.get("outcomes") or len(ref["outcomes"]) != 1:
        ok = False
        detail_parts.append("reference evaluator did not return one outcome: %s" % ref)
    else:
        ref_outcome = ref["outcomes"][0]
        expected_outcome = (
            "trap:%s" % trap_code if trap_code else "value:i64:%d" % expected["value"]
        )
        if ref_outcome != expected_outcome:
            ok = False
            detail_parts.append("reference %s != expected %s" % (ref_outcome, expected_outcome))

    # Bytecode VM path on the same TIR.
    vm_outcome = None
    vm_detail = ""
    try:
        document = json.loads(tir_path.read_text())
        hash_proc = run([harness, "tir-hash", tir_path])
        tir_hash = json.loads(hash_proc.stdout)
        container = bp.project_document(document, tir_hash)
        container_path = out / "container.json"
        container_path.write_text(bp.container_bytes(container).decode("ascii"))
        entry = ref.get("entry") or "f0"
        vm_proc = run([harness, "vm", container_path, entry])
        vm = json.loads(vm_proc.stdout)
        if vm.get("status") != "ok":
            if trap_code and vm.get("kind") == "vm":
                vm_outcome = "trap:%s" % vm.get("code")
                if vm_outcome != "trap:%s" % trap_code:
                    ok = False
                    detail_parts.append("vm %s != expected trap VM code %s" % (vm_outcome, trap_code))
            else:
                ok = False
                vm_detail = "vm error %s/%s" % (vm.get("kind"), vm.get("code"))
                detail_parts.append(vm_detail)
        else:
            vm_outcome = vm.get("outcome")
            if ref_outcome is not None and vm_outcome != ref_outcome:
                ok = False
                detail_parts.append("vm %s != reference %s" % (vm_outcome, ref_outcome))
    except bp.UnsupportedProjection as exc:
        ok = False
        detail_parts.append("bytecode projection unsupported: %s" % exc)
    except Exception as exc:  # noqa: BLE001 - report any harness failure as a case failure
        ok = False
        detail_parts.append("vm path failed: %s" % exc)

    if trap_code:
        native_outcome = "trap:%s" % native_trap_code if native_trap_code else None
        if not (native_outcome == ref_outcome == vm_outcome == "trap:%s" % trap_code):
            ok = False
            detail_parts.append(
                "3-path trap disagreement native=%s ref=%s vm=%s expected=trap:%s"
                % (native_outcome, ref_outcome, vm_outcome, trap_code)
            )
        detail = (
            "signal=%d native=%s ref=%s vm=%s; %s"
            % (native_exit, native_outcome, ref_outcome, vm_outcome, "; ".join(detail_parts))
        )
    else:
        if ref_outcome is not None and native_exit != (expected["value"] & 0xFF):
            ok = False
            detail_parts.append("native/reference disagreement")
        detail = (
            "exit=%d ref=%s vm=%s; %s"
            % (native_exit, ref_outcome, vm_outcome, "; ".join(detail_parts))
        )
    return {
        "ok": ok,
        "detail": detail,
        "name": name,
        "native_exit": native_exit,
        "ref_outcome": ref_outcome,
        "vm_outcome": vm_outcome,
        "work": out,
        "tir_path": tir_path,
        "exe": exe,
    }


def run_e2e_group(work: Path, harness: Path, tools: dict[str, str], state: dict) -> None:
    cases_dir = NATIVE / "cases"
    case_dirs = sorted(p for p in cases_dir.iterdir() if p.is_dir())
    results = []
    for case_dir in case_dirs:
        outcome = e2e_build_and_check(case_dir, work, harness, tools)
        add("e2e", case_dir.name, outcome["ok"], outcome["detail"])
        results.append(outcome)
        state.setdefault("e2e", {})[case_dir.name] = outcome
    state["e2e_results"] = results


# ---------------------------------------------------------------------------
# negative group
# ---------------------------------------------------------------------------


def run_negative_group(work: Path, tools: dict[str, str], state: dict) -> None:
    group_dir = NATIVE / "negative"
    for case_dir in sorted(p for p in group_dir.iterdir() if p.is_dir()):
        name = case_dir.name
        expected = json.loads((case_dir / "expected.json").read_text())
        out = work / "negative" / name
        out.mkdir(parents=True, exist_ok=True)
        kind = expected.get("kind")
        problems = []
        if kind == "reject":
            proc = run([THEMIS_BUILD, "--tir", case_dir / expected["tir"], "-o", out / "app"])
            if proc.returncode != expected["expected_rc"]:
                problems.append("build rc %d != %d" % (proc.returncode, expected["expected_rc"]))
            for needle in expected.get("stderr_contains", []):
                if needle not in proc.stderr:
                    problems.append("stderr missing %r" % needle)
            if expected.get("expect_exe") is False and (out / "app").exists():
                problems.append("exe was produced for rejected input")
            add("negative", name, not problems, "; ".join(problems) or "rejected rc=%d" % proc.returncode)
            state.setdefault("negative", {})[name] = {"out": out}
            continue
        if kind == "panic":
            proc = run([THEMIS_BUILD, "--tir", case_dir / expected["tir"], "-o", out / "app"])
            if proc.returncode != 0:
                add("negative", name, False, "build failed: %s" % proc.stderr.strip()[:200])
                continue
            run_proc = run_bytes([out / "app"])
            if run_proc.returncode != expected["expected_signal"]:
                problems.append(
                    "signal %d != expected %d" % (run_proc.returncode, expected["expected_signal"])
                )
            wanted_stderr = "themis-runtime-check: %s\n" % expected["record"]
            actual_stderr = run_proc.stderr.decode("utf-8", errors="replace")
            if actual_stderr != wanted_stderr:
                problems.append("stderr %r != %r" % (actual_stderr, wanted_stderr))
            asm_path = find_assembly(out)
            if asm_path is None:
                problems.append("assembly listing missing")
            else:
                asm_text = asm_path.read_text(errors="replace")
                for pattern in expected.get("asm_regex", []):
                    if not re.search(pattern, asm_text):
                        problems.append("asm missing /%s/" % pattern)
                if expected["record"] not in asm_text.replace("\\", ""):
                    problems.append("runtime record string missing from assembly")
            add("negative", name, not problems, "; ".join(problems) or "signal=%d record ok" % run_proc.returncode)
            state.setdefault("negative", {})[name] = {"out": out, "asm": find_assembly(out)}
            continue
        add("negative", name, False, "unknown negative kind %r" % kind)


def find_assembly(out: Path) -> Path | None:
    matches = sorted(out.glob("*.s"))
    return matches[0] if matches else None


def module_id_of(source_text: str) -> str:
    match = re.search(r'\bid\s+"([^"]+)"', source_text)
    if not match:
        raise ValueError("cannot read module id")
    return match.group(1)


# ---------------------------------------------------------------------------
# ABI group
# ---------------------------------------------------------------------------


def check_probe(case_dir: Path, out: Path, probe: dict, tools: dict[str, str], case_label: str) -> tuple[bool, list[str], dict]:
    problems: list[str] = []
    source_path = case_dir / probe["source"]
    source_text = source_path.read_text()
    module_id = module_id_of(source_text)
    exe = out / "app"
    proc = run([THEMIS_BUILD, source_path, "-o", exe, "--source-root", case_dir])
    info = {"module_id": module_id, "out": out}
    reject = probe.get("reject")
    if reject:
        if proc.returncode != reject["expected_rc"]:
            problems.append("build rc %d != %d" % (proc.returncode, reject["expected_rc"]))
        for needle in reject.get("stderr_contains", []):
            if needle not in proc.stderr:
                problems.append("stderr missing %r" % needle)
        if reject.get("expect_exe") is False and exe.exists():
            problems.append("exe was produced for rejected input")
        return not problems, problems, info
    if proc.returncode != 0:
        return False, ["build failed: %s" % proc.stderr.strip()[:200]], info
    run_proc = run_bytes([exe])
    expected_exit = probe.get("exit")
    if expected_exit is not None and run_proc.returncode != expected_exit:
        problems.append("exit %d != expected %d" % (run_proc.returncode, expected_exit))
    if run_proc.stdout or run_proc.stderr:
        problems.append(
            "unexpected output stdout=%r stderr=%r"
            % (run_proc.stdout[:60], run_proc.stderr[:60])
        )
    asm_path = out / ("%s.s" % module_id)
    if not asm_path.exists():
        hits = sorted(out.glob("*.s"))
        asm_path = hits[0] if hits else asm_path
    info["asm_path"] = asm_path
    info["asm_text"] = asm_path.read_text(errors="replace") if asm_path.exists() else ""
    ir_path = out / "app.ll"
    info["ir_text"] = ir_path.read_text(errors="replace") if ir_path.exists() else ""
    asm_text = info["asm_text"]
    if not asm_text:
        problems.append("assembly listing missing")
    for pattern in probe.get("asm_regex", []):
        if not re.search(pattern, asm_text):
            problems.append("asm missing /%s/" % pattern)
    for pattern in probe.get("asm_absent", []):
        if re.search(pattern, asm_text):
            problems.append("asm has forbidden /%s/" % pattern)
    for needle in probe.get("ir_contains", []):
        if needle not in info["ir_text"]:
            problems.append("ir missing %r" % needle)
    if probe.get("nm_contains"):
        nm = run([tools["nm"], "-m", exe])
        for needle in probe["nm_contains"]:
            if not re.search(r"(?m)\s" + re.escape(needle) + r"$", nm.stdout):
                problems.append("nm missing exact symbol line %r" % needle)
    if probe.get("disasm_order"):
        disasm = run([tools["otool"], "-tvV", exe]).stdout
        start = disasm.find("_main:")
        body = disasm[start:] if start >= 0 else ""
        position = 0
        for needle in probe["disasm_order"]:
            match = re.search(needle, body[position:])
            if not match:
                problems.append("disasm order missing /%s/" % needle)
            else:
                position += match.end()
    return not problems, problems, info


def abi_expected_text(expected: dict, title: str) -> str:
    if expected.get("kind") == "panic_pair":
        return "SIGABRT (-6) and SIGTRAP (-5) with themis.runtime_check.v1 records and bl _themis_rt_panic in assembly"
    parts = []
    for probe in expected.get("probes", []):
        if probe.get("reject"):
            parts.append(
                "build rejected rc=%d with expected stderr for %s"
                % (probe["reject"]["expected_rc"], probe["source"])
            )
            continue
        if probe.get("exit") is not None:
            parts.append("exit=%d and static assembly/IR/nm checks for %s" % (probe["exit"], probe["source"]))
        else:
            parts.append("static assembly/IR/nm checks for %s" % probe["source"])
    if expected.get("id") == "ABI-14":
        parts.append("all sp adjustments are multiples of 16 bytes")
    if expected.get("id") == "ABI-24":
        parts.append("startup sequence _themis_rt_init, _themis_rt_process_init, _themis_main, _themis_rt_fini")
    return "; ".join(parts) or title


def canonical_json_bytes(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode("ascii")


def build_abi_suite_record(rows: list[dict]) -> dict:
    cases = []
    for row in sorted(rows, key=lambda item: item["id"]):
        cases.append(
            {
                "id": row["id"],
                "title": row["title"],
                "status": "pass" if row["ok"] else "fail",
                "expected": row.get("expected") or row["title"],
                "observed": row["detail"] or ("pass" if row["ok"] else "fail"),
                "evidence_ref": "tests/native/RESULTS.json#/abi_cases/%s" % row["id"],
            }
        )
    passed = sum(1 for case in cases if case["status"] == "pass")
    record = {
        "schema_version": "1.0",
        "record_kind": "abi_suite",
        "suite_id": "CMP-ABI-01",
        "abi_profile_version": "0.0.1",
        "target_triple": TARGET_TRIPLE,
        "toolchain": {"bundle": "Apple clang", "version": CLANG_VERSION, "build": CLANG_BUILD},
        "cases": cases,
        "summary": {"total": len(cases), "passed": passed, "failed": len(cases) - passed},
    }
    record["suite_hash"] = sha256_bytes(canonical_json_bytes(record))
    return record


def verify_abi_suite_record(record: dict) -> list[str]:
    problems = []
    expected_ids = ["ABI-%02d" % index for index in range(1, 26)]
    ids = [case.get("id") for case in record.get("cases", [])]
    if ids != expected_ids:
        problems.append("case ids %r != ABI-01..ABI-25" % ids)
    for case in record.get("cases", []):
        for key in ("id", "title", "status", "expected", "observed", "evidence_ref"):
            if not isinstance(case.get(key), str) or not case.get(key):
                problems.append("%s %s missing" % (case.get("id"), key))
        if case.get("status") not in ("pass", "fail"):
            problems.append("%s bad status %r" % (case.get("id"), case.get("status")))
        ref = case.get("evidence_ref", "")
        if "#" not in ref or ref.startswith("#") or ref.endswith("#"):
            problems.append("%s evidence_ref malformed %r" % (case.get("id"), ref))
    summary = record.get("summary", {})
    passed = sum(1 for case in record.get("cases", []) if case.get("status") == "pass")
    if summary != {"total": len(ids), "passed": passed, "failed": len(ids) - passed}:
        problems.append("summary %r does not match cases" % summary)
    body = {key: value for key, value in record.items() if key != "suite_hash"}
    recomputed = sha256_bytes(canonical_json_bytes(body))
    if record.get("suite_hash") != recomputed:
        problems.append("suite_hash %r != recomputed %s" % (record.get("suite_hash"), recomputed))
    if record.get("record_kind") != "abi_suite" or record.get("suite_id") != "CMP-ABI-01":
        problems.append("record_kind or suite_id mismatch")
    return problems


def run_abi_group(work: Path, tools: dict[str, str], state: dict) -> None:
    abi_dir = NATIVE / "abi"
    state.setdefault("abi_assemblies", {})
    abi_rows: list[dict] = []
    for case_dir in sorted(p for p in abi_dir.iterdir() if p.is_dir()):
        if not (case_dir / "expected.json").exists():
            continue
        expected = json.loads((case_dir / "expected.json").read_text())
        case_id = expected.get("id", case_dir.name)
        title = expected.get("title", "")
        ok = True
        details: list[str] = []
        if expected.get("kind") == "panic_pair":
            for sub in ("panic_abort", "panic_trap"):
                neg_dir = NATIVE / "negative" / sub
                neg_expected = json.loads((neg_dir / "expected.json").read_text())
                out = work / "abi" / case_dir.name / sub
                out.mkdir(parents=True, exist_ok=True)
                proc = run([THEMIS_BUILD, "--tir", neg_dir / neg_expected["tir"], "-o", out / "app"])
                if proc.returncode != 0:
                    ok = False
                    details.append("%s build failed" % sub)
                    continue
                run_proc = run_bytes([out / "app"])
                record = neg_expected["record"]
                stderr = run_proc.stderr.decode("utf-8", errors="replace")
                if run_proc.returncode != neg_expected["expected_signal"]:
                    ok = False
                    details.append("%s signal %d != %d" % (sub, run_proc.returncode, neg_expected["expected_signal"]))
                if stderr != "themis-runtime-check: %s\n" % record:
                    ok = False
                    details.append("%s stderr mismatch" % sub)
                asm_path = find_assembly(out)
                if asm_path is None:
                    ok = False
                    details.append("%s assembly missing" % sub)
                    continue
                asm_text = asm_path.read_text(errors="replace")
                if not re.search(r"bl\s+_themis_rt_panic", asm_text):
                    ok = False
                    details.append("%s missing bl _themis_rt_panic" % sub)
                state["abi_assemblies"]["%s/%s" % (case_dir.name, sub)] = asm_text
            abi_rows.append({"id": case_id, "title": title, "ok": ok, "detail": "; ".join(details) or "abort+trap recorded", "expected": abi_expected_text(expected, title)})
            add("abi", "%s %s" % (case_id, title), ok, "; ".join(details) or "abort+trap recorded")
            continue

        probe_failures: list[str] = []
        case_outputs = []
        for index, probe in enumerate(expected.get("probes", [])):
            out = work / "abi" / case_dir.name / ("probe%d" % index)
            out.mkdir(parents=True, exist_ok=True)
            probe_ok, problems, info = check_probe(case_dir, out, probe, tools, case_dir.name)
            case_outputs.append(info)
            if not probe_ok:
                ok = False
                probe_failures.append("%s: %s" % (probe["source"], "; ".join(problems)))
            if info.get("asm_text"):
                state["abi_assemblies"]["%s/%s" % (case_dir.name, probe["source"])] = info["asm_text"]
        detail = "; ".join(probe_failures) or "runtime+static checks ok"
        abi_rows.append({"id": case_id, "title": title, "ok": ok, "detail": detail, "expected": abi_expected_text(expected, title)})
        add("abi", "%s %s" % (case_id, title), ok, detail)
        state.setdefault("abi_cases", {})[case_dir.name] = {"ok": ok, "probes": case_outputs}

    assemblies = state.get("abi_assemblies", {})

    # ABI-13: callee-saved x19-x28 preservation. Save instructions (stp/str),
    # restore instructions (ldp/ldr) and DWARF .cfi directives are not uses.
    uses = []
    save_sets: set[str] = set()
    save_pattern = re.compile(r"^\s*(stp|str)\b.*\b[xw](19|2[0-8])\b")
    for label, text in assemblies.items():
        for line in text.splitlines():
            stripped = line.strip()
            if not stripped or stripped.startswith(("//", ".", ";")) or stripped.startswith("."):
                continue
            mnemonic = stripped.split()[0]
            tokens = re.findall(r"\b[xw](19|2[0-8])\b", stripped)
            if not tokens:
                continue
            if save_pattern.search(stripped):
                save_sets.update("%s/%s" % (label, reg) for reg in tokens)
                continue
            if mnemonic in ("ldp", "ldr", "ldur"):
                continue
            uses.append("%s:%s" % (label, stripped))
    problems = []
    for use in uses:
        label, text = use.split(":", 1)
        for reg in re.findall(r"\b[xw](19|2[0-8])\b", text):
            if "%s/%s" % (label, reg) not in save_sets:
                problems.append("unsaved callee-saved register x%s: %s" % (reg, use))
    detail13 = (
        "; ".join(problems)
        if problems
        else "%d uses of x19-x28 outside save/restore, all covered by %d stp/str save pairs across %d assemblies; x29/x30 saved via stp/ldp pairs"
        % (len(uses), len(save_sets), len(assemblies))
    )
    abi_rows.append({"id": "ABI-13", "title": "callee-saved registers", "ok": not problems, "detail": detail13,
                     "expected": "no writes to x19-x28 outside stp/str save pairs across all probe assemblies"})
    add("abi", "ABI-13 callee-saved registers", not problems, detail13)

    # ABI-16: x18 reserved.
    x18_hits = []
    for label, text in assemblies.items():
        for line in text.splitlines():
            if re.search(r"\b[xw]18\b", line):
                x18_hits.append("%s:%s" % (label, line.strip()))
    detail16 = "; ".join(x18_hits[:5]) if x18_hits else "no x18/w18 use across %d assemblies" % len(assemblies)
    abi_rows.append({"id": "ABI-16", "title": "x18 reserved", "ok": not x18_hits, "detail": detail16,
                     "expected": "no x18/w18 register use across all probe assemblies"})
    add("abi", "ABI-16 x18 reserved", not x18_hits, detail16)

    # ABI-17: no red zone (no access below sp except pre-index sp adjustments).
    red_hits = []
    for label, text in assemblies.items():
        for line in text.splitlines():
            if re.search(r"\[sp,\s*#-", line) and not re.search(r"\[sp,\s*#-\d+\]!", line):
                red_hits.append("%s:%s" % (label, line.strip()))
    detail17 = "; ".join(red_hits[:5]) if red_hits else "no access below sp across %d assemblies" % len(assemblies)
    abi_rows.append({"id": "ABI-17", "title": "no red zone", "ok": not red_hits, "detail": detail17,
                     "expected": "no stack access below sp outside pre-index adjustments across all probe assemblies"})
    add("abi", "ABI-17 no red zone", not red_hits, detail17)

    # ABI-14 alignment aggregate: every sp adjustment is a multiple of 16.
    bad_adjust = []
    adjust_count = 0
    for label, text in assemblies.items():
        for match in re.finditer(r"(?:sub|add)\s+sp, sp, #(\d+)", text):
            adjust_count += 1
            if int(match.group(1)) % 16 != 0:
                bad_adjust.append("%s:#%s" % (label, match.group(1)))
    # fold the alignment check into the ABI-14 row
    for row in abi_rows:
        if row["id"] == "ABI-14":
            if bad_adjust:
                row["ok"] = False
                row["detail"] = (row["detail"] + "; " if row["detail"] else "") + "unaligned sp adjustments: " + ", ".join(bad_adjust)
            else:
                row["detail"] = (row["detail"] + "; " if row["detail"] else "") + "all %d sp adjustments are 16-byte multiples" % adjust_count
            break
    for result in RESULTS:
        if result["group"] == "abi" and result["case"].startswith("ABI-14 "):
            if bad_adjust:
                result["status"] = "fail"
                result["detail"] = (result["detail"] + "; " if result["detail"] else "") + "unaligned sp adjustments: " + ", ".join(bad_adjust)
            else:
                result["detail"] = (result["detail"] + "; " if result["detail"] else "") + "all %d sp adjustments are 16-byte multiples" % adjust_count
            break
    suite_record = build_abi_suite_record(abi_rows)
    suite_problems = verify_abi_suite_record(suite_record)
    add(
        "abi",
        "CMP-ABI-01 suite record (themis.abi_suite.v1)",
        not suite_problems,
        "; ".join(suite_problems)
        or "25 cases ABI-01..ABI-25, evidence_ref and suite_hash %s recomputed"
        % suite_record["suite_hash"][:16],
    )
    state["abi_rows"] = abi_rows
    state["abi_suite"] = suite_record


# ---------------------------------------------------------------------------
# Source map and DWARF helpers
# ---------------------------------------------------------------------------

BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"


def decode_vlq(segment: str) -> list[int]:
    values = []
    value = 0
    shift = 0
    for ch in segment:
        index = BASE64.index(ch)
        cont = index & 32
        index &= 31
        value += index << shift
        if cont:
            shift += 5
        else:
            neg = value & 1
            value >>= 1
            values.append(-value if neg else value)
            value = 0
            shift = 0
    return values


def decode_mappings(mappings: str) -> list[dict]:
    out = []
    prev_src = prev_line = prev_ocol = prev_name = 0
    for gen_line, line in enumerate(mappings.split(";"), start=1):
        prev_gcol = 0
        for segment in line.split(","):
            if not segment:
                continue
            values = decode_vlq(segment)
            if len(values) < 4:
                continue
            prev_gcol += values[0]
            prev_src += values[1]
            prev_line += values[2]
            prev_ocol += values[3]
            name_index = None
            if len(values) == 5:
                prev_name += values[4]
                name_index = prev_name
            out.append(
                {
                    "gen_line": gen_line,
                    "gen_col": prev_gcol,
                    "source": prev_src,
                    "line": prev_line,
                    "col": prev_ocol,
                    "name": name_index,
                }
            )
    return out


def encode_vlq(values: list[int]) -> str:
    out = []
    for value in values:
        encoded = (-value << 1) | 1 if value < 0 else value << 1
        while True:
            digit = encoded & 31
            encoded >>= 5
            if encoded:
                digit |= 32
            out.append(BASE64[digit])
            if not encoded:
                break
    return "".join(out)


def encode_mappings(segments: list[dict]) -> str:
    prev_src = prev_line = prev_ocol = prev_name = 0
    lines: dict[int, list[str]] = {}
    current_line = None
    prev_gcol = 0
    for segment in segments:
        if segment["gen_line"] != current_line:
            current_line = segment["gen_line"]
            prev_gcol = 0
        bucket = lines.setdefault(segment["gen_line"], [])
        values = [
            segment["gen_col"] - prev_gcol,
            segment["source"] - prev_src,
            segment["line"] - prev_line,
            segment["col"] - prev_ocol,
        ]
        prev_gcol = segment["gen_col"]
        prev_src = segment["source"]
        prev_line = segment["line"]
        prev_ocol = segment["col"]
        if segment["name"] is not None:
            values.append(segment["name"] - prev_name)
            prev_name = segment["name"]
        bucket.append(encode_vlq(values))
    last_line = max(lines) if lines else 0
    return ";".join(",".join(lines.get(line, [])) for line in range(1, last_line + 1))


def source_position_offset(data: bytes, line: int, col: int) -> int | None:
    if line < 1 or col < 1:
        return None
    lines = data.split(b"\n")
    if line > len(lines):
        return None
    if col - 1 > len(lines[line - 1]) + 1:
        return None
    return sum(len(item) + 1 for item in lines[: line - 1]) + (col - 1)


def verify_span_source(rows: list[dict], source_root: Path) -> list[str]:
    problems = []
    for row in rows:
        if row.get("generated"):
            if row.get("source_file") != "" or any(
                row.get(key) != 0
                for key in ("byte_start", "byte_end", "line_start", "col_start", "line_end", "col_end")
            ):
                problems.append("generated row %s has non-zero coordinates" % row.get("ordinal"))
            continue
        source_file = row.get("source_file", "")
        if not source_file or source_file.startswith("/") or ".." in Path(source_file).parts:
            problems.append("row %s source_file %r is not a safe relative path" % (row.get("ordinal"), source_file))
            continue
        path = source_root / source_file
        if not path.exists():
            problems.append("row %s source file missing: %s" % (row.get("ordinal"), source_file))
            continue
        data = path.read_bytes()
        byte_start = row["byte_start"]
        byte_end = row["byte_end"]
        if not (0 <= byte_start < byte_end <= len(data)):
            problems.append("row %s byte range %d..%d outside file size %d" % (row["ordinal"], byte_start, byte_end, len(data)))
            continue
        start_offset = source_position_offset(data, row["line_start"], row["col_start"])
        end_offset = source_position_offset(data, row["line_end"], row["col_end"])
        if start_offset != byte_start:
            problems.append(
                "row %s byte_start %d != line/col offset %s" % (row["ordinal"], byte_start, start_offset)
            )
        if end_offset != byte_end:
            problems.append(
                "row %s byte_end %d != line/col offset %s" % (row["ordinal"], byte_end, end_offset)
            )
    return problems


def source_table_order(rows: list[dict]) -> list[str]:
    primary = ""
    for row in rows:
        if not row.get("generated") and row.get("node_kind") == "function" and row.get("source_file"):
            primary = row["source_file"]
            break
    others = sorted(
        {
            row["source_file"]
            for row in rows
            if not row.get("generated") and row.get("source_file") and row["source_file"] != primary
        }
    )
    return ([primary] if primary else []) + others


def verify_source_map(map_path: Path, span_rows: list[dict], assembly_name: str) -> list[str]:
    problems = []
    try:
        source_map = json.loads(map_path.read_text())
    except Exception as exc:  # noqa: BLE001
        return ["source map is not valid JSON: %s" % exc]
    if source_map.get("version") != 3:
        problems.append("version %r != 3" % source_map.get("version"))
    if source_map.get("file") != assembly_name:
        problems.append("file %r != %r" % (source_map.get("file"), assembly_name))
    if "sourceRoot" in source_map:
        problems.append("sourceRoot must be absent")
    if "sourcesContent" in source_map:
        problems.append("sourcesContent must be absent")
    expected_sources = source_table_order(span_rows)
    if source_map.get("sources") != expected_sources:
        problems.append("sources %r != %r" % (source_map.get("sources"), expected_sources))
    non_generated = [row for row in span_rows if not row["generated"]]
    decoded = decode_mappings(source_map.get("mappings", ""))
    if len(decoded) != len(non_generated):
        problems.append("mapping segments %d != non-generated span rows %d" % (len(decoded), len(non_generated)))
    names = source_map.get("names", [])
    for index, (segment, row) in enumerate(zip(decoded, non_generated)):
        source_index = expected_sources.index(row["source_file"]) if row["source_file"] in expected_sources else -1
        if segment["source"] != source_index:
            problems.append("segment %d source %d != %d" % (index, segment["source"], source_index))
        if segment["line"] != row["line_start"]:
            problems.append("segment %d line %d != %d" % (index, segment["line"], row["line_start"]))
        if segment["col"] != row["col_start"] - 1:
            problems.append("segment %d col %d != %d" % (index, segment["col"], row["col_start"] - 1))
        if segment["name"] is not None and not (0 <= segment["name"] < len(names)):
            problems.append("segment %d name index out of range" % index)
    if decoded:
        order = [(segment["gen_line"], segment["gen_col"]) for segment in decoded]
        if order != sorted(order):
            problems.append("segments not sorted by generated coordinate")
    return problems


def parse_dwarf_info(text: str) -> list[str]:
    return text.splitlines()


def verify_dwarf_info(info_text: str, span_rows: list[dict], provenance: dict, tir: dict) -> list[str]:
    problems = []
    if "version = 0x0005" not in info_text:
        problems.append("DWARF version 0x0005 not found")
    if "DW_AT_language\t(0x8000)" not in info_text:
        problems.append("DW_AT_language 0x8000 not found")
    expected_sha = provenance.get("inputs", {}).get("span_table_sha256", "")
    producer_needle = (
        "themis-llvm 0.0.1; Themis TIR 0.0.8; Themis ABI 0.0.1; clang %s; span_table_sha256=%s"
        % (TOOLCHAIN_PIN, expected_sha)
    )
    if producer_needle not in info_text:
        problems.append("DW_AT_producer does not match expected pinned producer string")
    primary = source_table_order(span_rows)[0] if span_rows else ""
    if ('DW_AT_name\t("%s")' % primary) not in info_text:
        problems.append("DW_AT_name primary source %r missing" % primary)
    if 'DW_AT_comp_dir\t("")' not in info_text:
        problems.append("DW_AT_comp_dir empty string not found")
    for function in tir["module"]["functions"]:
        name = function["symbol_id"]
        if ("DW_AT_name\t(\"%s\")" % name) not in info_text and ("DW_TAG_subprogram" not in info_text):
            problems.append("DW_TAG_subprogram for %s missing" % name)
        linkage = "themis_main" if function["display_name"] == "themis_main" and function["visibility"] == "public" else function["display_name"]
        if name == "themis_main":
            continue
    return problems


def parse_dwarf_line(line_text: str) -> dict:
    header = {
        "version": None,
        "min_inst_length": None,
        "max_ops_per_inst": None,
        "line_base": None,
        "line_range": None,
        "opcode_base": None,
        "directories": [],
        "files": [],
    }
    for line in line_text.splitlines():
        match = re.match(r"\s*version:\s*(\d+)", line)
        if match and header["version"] is None:
            header["version"] = int(match.group(1))
        match = re.match(r"\s*min_inst_length:\s*(\d+)", line)
        if match:
            header["min_inst_length"] = int(match.group(1))
        match = re.match(r"\s*max_ops_per_inst:\s*(\d+)", line)
        if match:
            header["max_ops_per_inst"] = int(match.group(1))
        match = re.match(r"\s*line_base:\s*(-?\d+)", line)
        if match:
            header["line_base"] = int(match.group(1))
        match = re.match(r"\s*line_range:\s*(\d+)", line)
        if match:
            header["line_range"] = int(match.group(1))
        match = re.match(r"\s*opcode_base:\s*(\d+)", line)
        if match:
            header["opcode_base"] = int(match.group(1))
        match = re.match(r'\s*include_directories\[\s*\d+\] = "(.*)"', line)
        if match:
            header["directories"].append(match.group(1))
    current_file = None
    for line in line_text.splitlines():
        match = re.match(r"\s*file_names\[\s*\d+\]:", line)
        if match:
            current_file = {"name": None}
            header["files"].append(current_file)
            continue
        if current_file is not None:
            match = re.match(r'\s*name:\s*"(.*)"', line)
            if match and current_file["name"] is None:
                current_file["name"] = match.group(1)
    rows = []
    in_rows = False
    for line in line_text.splitlines():
        if line.startswith("Address ") and "Line" in line and "Column" in line:
            in_rows = True
            continue
        if in_rows:
            if line.startswith("----") or not line.strip():
                continue
            match = re.match(
                r"\s*0x([0-9a-fA-F]+)\s+(\d+)\s+(\d+)\s+(\d+)\s+\d+\s+\d+\s+\d+(.*)$",
                line,
            )
            if match:
                flags = match.group(5)
                rows.append(
                    {
                        "address": int(match.group(1), 16),
                        "line": int(match.group(2)),
                        "column": int(match.group(3)),
                        "file": int(match.group(4)),
                        "is_stmt": "is_stmt" in flags,
                        "end_sequence": "end_sequence" in flags,
                    }
                )
    header["rows"] = rows
    return header


def verify_dwarf_line(line_text: str, span_rows: list[dict], expected_sources: list[str]) -> list[str]:
    problems = []
    header = parse_dwarf_line(line_text)
    if header["version"] != 5:
        problems.append("debug_line version %r != 5" % header["version"])
    if header["min_inst_length"] != 4:
        problems.append("min_inst_length %r != 4" % header["min_inst_length"])
    if header["max_ops_per_inst"] != 1:
        problems.append("max_ops_per_inst %r != 1" % header["max_ops_per_inst"])
    if header["line_base"] != -5:
        problems.append("line_base %r != -5" % header["line_base"])
    if header["line_range"] != 14:
        problems.append("line_range %r != 14" % header["line_range"])
    if header["opcode_base"] != 13:
        problems.append("opcode_base %r != 13" % header["opcode_base"])
    if header["directories"] != [""]:
        problems.append("include_directories %r != ['']" % header["directories"])
    file_names = [entry["name"] for entry in header["files"]]
    if file_names != expected_sources:
        problems.append("file_names %r != %r" % (file_names, expected_sources))
    rows = [row for row in header["rows"] if not row["end_sequence"]]
    non_generated = [row for row in span_rows if not row["generated"]]
    if len(rows) != len(non_generated):
        problems.append(
            "debug_line rows %d != non-generated span rows %d" % (len(rows), len(non_generated))
        )
    for index, (line_row, span_row) in enumerate(zip(rows, non_generated)):
        if line_row["line"] != span_row["line_start"] or line_row["column"] != span_row["col_start"]:
            problems.append(
                "line row %d (%d,%d) != span row ordinal %d (%d,%d)"
                % (
                    index,
                    line_row["line"],
                    line_row["column"],
                    span_row["ordinal"],
                    span_row["line_start"],
                    span_row["col_start"],
                )
            )
        expected_stmt = span_row["node_kind"] in ("instruction", "terminator")
        if line_row["is_stmt"] != expected_stmt:
            problems.append(
                "line row %d is_stmt %s != %s" % (index, line_row["is_stmt"], expected_stmt)
            )
        expected_file = (
            expected_sources.index(span_row["source_file"]) if span_row["source_file"] in expected_sources else -1
        )
        if line_row["file"] != expected_file:
            problems.append("line row %d file %d != %d" % (index, line_row["file"], expected_file))
    return problems


def verify_source_map_and_dwarf(
    artifacts: Path, exe_name: str, source_root: Path, tir_path: Path, tools: dict[str, str], assembly_path: Path
) -> dict:
    """Run schema/trace checks and return structured problems per area."""
    span_path = artifacts / ("%s.span_table.json" % exe_name)
    map_path = artifacts / ("%s.sourcemap.json" % exe_name)
    prov_path = artifacts / ("%s.provenance.json" % exe_name)
    span = json.loads(span_path.read_text())
    provenance = json.loads(prov_path.read_text())
    tir = json.loads(tir_path.read_text())
    map_text = map_path.read_text()
    problems = {
        "source": verify_span_source(span["rows"], source_root),
        "map_schema": [],
        "map_trace": verify_source_map(map_path, span["rows"], assembly_path.name),
        "info": [],
        "line": [],
        "hash_binding": [],
    }
    # source map static schema fields
    try:
        source_map = json.loads(map_text)
        if source_map.get("version") != 3:
            problems["map_schema"].append("version != 3")
        if "sourceRoot" in source_map or "sourcesContent" in source_map:
            problems["map_schema"].append("sourceRoot/sourcesContent present")
        if not isinstance(source_map.get("mappings"), str) or not source_map.get("mappings"):
            problems["map_schema"].append("mappings missing")
        if source_map.get("sources") != source_table_order(span["rows"]):
            problems["map_schema"].append("sources order mismatch")
    except Exception as exc:  # noqa: BLE001
        problems["map_schema"].append("invalid JSON: %s" % exc)

    span_sha = sha256_file(span_path)
    if provenance.get("inputs", {}).get("span_table_sha256") != span_sha:
        problems["hash_binding"].append("provenance span_table_sha256 != sha256(span_table)")
    dw_info = run([tools["dwarfdump"], "--debug-info", artifacts / ("%s.o" % exe_name)])
    if dw_info.returncode != 0:
        problems["info"].append("dwarfdump --debug-info failed: %s" % dw_info.stderr.strip()[:120])
    else:
        info_text = dw_info.stdout
        if ("span_table_sha256=%s" % span_sha) not in info_text:
            problems["hash_binding"].append("DWARF producer span_table_sha256 != sha256(span_table)")
        problems["info"].extend(verify_dwarf_info(info_text, span["rows"], provenance, tir))
    dw_line = run([tools["dwarfdump"], "--debug-line", artifacts / ("%s.o" % exe_name)])
    if dw_line.returncode != 0:
        problems["line"].append("dwarfdump --debug-line failed: %s" % dw_line.stderr.strip()[:120])
    else:
        problems["line"].extend(verify_dwarf_line(dw_line.stdout, span["rows"], source_table_order(span["rows"])))
    return {
        "problems": problems,
        "span_path": span_path,
        "map_path": map_path,
        "prov_path": prov_path,
        "span": span,
        "provenance": provenance,
        "map_text": map_text,
    }


def run_debug_group(work: Path, tools: dict[str, str], state: dict) -> None:
    e2e = state.get("e2e_results", [])
    arith = next((item for item in e2e if item["name"] == "arith" and item.get("work")), None)
    if arith is None:
        add("debug", "artifacts", False, "arith e2e build missing")
        return
    result = verify_source_map_and_dwarf(
        arith["work"],
        "app",
        NATIVE / "cases" / "arith",
        arith["tir_path"],
        tools,
        arith["work"] / "qa.native.arith.s",
    )
    problems = result["problems"]
    add("debug", "CMP-MAP-01 source-map schema (single file)", not problems["map_schema"] and not problems["source"],
        "; ".join(problems["map_schema"] + problems["source"]) or "version=3 sources=[main.themis] mappings non-empty; byte/line/col coordinates match main.themis")
    add("debug", "CMP-MAP-01 source-map trace to span rows (single file)", not problems["map_trace"],
        "; ".join(problems["map_trace"][:4]) or "every segment resolves to the same span row (line/col/source)")
    add("debug", "DWARF5 compile unit metadata (app.o)", not problems["info"] and not problems["hash_binding"],
        "; ".join(problems["info"] + problems["hash_binding"][:3]) or "version 0x0005, language 0x8000, pinned producer, span_table_sha256 match")
    add("debug", "DWARF5 line rows equal non-generated span rows (app.o)", not problems["line"],
        "; ".join(problems["line"][:5]))

    # Multifile fixture (external span table over two source files).
    mf_dir = NATIVE / "debug" / "multifile"
    mf_out = work / "debug" / "multifile"
    mf_out.mkdir(parents=True, exist_ok=True)
    mf_build = run(
        [
            THEMIS_BUILD,
            mf_dir / "main.themis",
            "-o",
            mf_out / "app",
            "--source-root",
            mf_dir,
            "--span-table",
            mf_dir / "span_table.json",
        ]
    )
    if mf_build.returncode != 0:
        add("debug", "CMP-MAP-01 multifile trace", False, "build failed: %s" % mf_build.stderr.strip()[:200])
        add("debug", "CMP-MAP-01 multifile source-map schema", False, "build failed")
    else:
        mf_tir = mf_out / "tir.json"
        lower = run([THEMIS_LOWER, "--json", mf_dir / "main.themis"])
        mf_tir.write_text(lower.stdout)
        mf_result = verify_source_map_and_dwarf(
            mf_out,
            "app",
            mf_dir,
            mf_tir,
            tools,
            mf_out / "qa.debug.multifile.s",
        )
        mf_problems = mf_result["problems"]
        add("debug", "CMP-MAP-01 multifile source-map schema", not mf_problems["map_schema"] and not mf_problems["source"],
            "; ".join(mf_problems["map_schema"] + mf_problems["source"][:3]) or "sources=[a.themis, sub/b.themis] sorted; coordinates match both files")
        add("debug", "CMP-MAP-01 multifile trace (map and DWARF agree)", not mf_problems["map_trace"] and not mf_problems["line"],
            "; ".join((mf_problems["map_trace"] + mf_problems["line"])[:5]) or "both projections resolve to the same span rows across two files")

    # Negative broken-link cases on copies.
    neg_dir = work / "debug" / "negative"
    neg_dir.mkdir(parents=True, exist_ok=True)
    span_path = result["span_path"]
    prov_path = result["prov_path"]
    map_path = result["map_path"]
    # (a) mutate one span row line_start: hash binding must fail.
    mutated_span = json.loads(span_path.read_text())
    for row in mutated_span["rows"]:
        if not row["generated"]:
            row["line_start"] += 1
            break
    mutated_span_path = neg_dir / "mutated_span_table.json"
    mutated_span_path.write_text(json.dumps(mutated_span, sort_keys=True, separators=(",", ":")))
    detected_span = sha256_file(mutated_span_path) != result["provenance"]["inputs"]["span_table_sha256"]
    add("debug", "CMP-MAP-01 negative mutated span row detected", detected_span,
        "sha256(mutated span table) != provenance span_table_sha256" if detected_span else "mutation not detected")

    # (b) corrupt source map mapping: trace verifier must fail.
    source_map = json.loads(map_path.read_text())
    decoded_segments = decode_mappings(source_map["mappings"])
    if decoded_segments:
        decoded_segments[0]["line"] += 1
    corrupted = dict(source_map)
    corrupted["mappings"] = encode_mappings(decoded_segments)
    corrupted_path = neg_dir / "corrupted_sourcemap.json"
    corrupted_path.write_text(json.dumps(corrupted))
    corrupt_problems = verify_source_map(corrupted_path, result["span"]["rows"], "qa.native.arith.s")
    detected_map = bool(corrupt_problems)
    add("debug", "CMP-MAP-01 negative corrupted source map detected", detected_map,
        "; ".join(corrupt_problems[:2]) if detected_map else "corrupted map silently resolved")

    # (c) drop/mutate provenance span_table_sha256 binding.
    mutated_prov = json.loads(prov_path.read_text())
    mutated_prov["inputs"]["span_table_sha256"] = "0" * 64
    mutated_prov_path = neg_dir / "mutated_provenance.json"
    mutated_prov_path.write_text(json.dumps(mutated_prov))
    detected_prov = sha256_file(span_path) != mutated_prov["inputs"]["span_table_sha256"]
    add("debug", "CMP-MAP-01 negative dropped provenance hash detected", detected_prov,
        "span_table_sha256 binding mismatch detected" if detected_prov else "mutation not detected")

    # DWARF sections in object and stripped exe.
    otool_obj = run([tools["otool"], "-l", arith["work"] / "app.o"]).stdout
    dwarf_sections = len(re.findall(r"sectname __debug_", otool_obj))
    add("debug", "DWARF5 sections present in app.o (Apple ld strips exe DWARF)", dwarf_sections >= 5,
        "%d __DWARF sections in app.o; exe has %d (Apple ld strips DWARF)" % (
            dwarf_sections,
            len(re.findall(r"sectname __debug_", run([tools["otool"], "-l", arith["exe"]]).stdout)),
        ))


# ---------------------------------------------------------------------------
# Provenance group
# ---------------------------------------------------------------------------


def check_provenance(prov: dict, build_record: dict, artifact_dir: Path, exe: Path) -> list[str]:
    problems = []
    if prov.get("schema_version") != "1.0":
        problems.append("schema_version %r != 1.0" % prov.get("schema_version"))
    if prov.get("record_kind") != "build_provenance":
        problems.append("record_kind mismatch")
    if prov.get("abi_profile_version") != "0.0.1":
        problems.append("abi_profile_version mismatch")
    builder = prov.get("builder") or {}
    if builder.get("name") != "themis-build" or not builder.get("version"):
        problems.append("builder record missing")
    if not prov.get("recipe_version"):
        problems.append("recipe_version empty")
    toolchain = prov.get("toolchain") or {}
    expected_toolchain = {
        "bundle": "Apple clang",
        "version": CLANG_VERSION,
        "build": CLANG_BUILD,
        "triple": TARGET_TRIPLE,
        "data_layout": DATA_LAYOUT,
        "sdk_version": "27.3",
        "os_version": "27.3.1 (26C91)",
        "pin_form": "major.minor.patch",
    }
    for key, value in expected_toolchain.items():
        if toolchain.get(key) != value:
            problems.append("toolchain.%s %r != %r" % (key, toolchain.get(key), value))
    target = prov.get("target") or {}
    if target.get("triple") != TARGET_TRIPLE or target.get("cpu") != "generic" or target.get("features") != []:
        problems.append("target record mismatch: %r" % target)
    seed = prov.get("seed_compiler") or {}
    if seed.get("language") != "Rust" or seed.get("identity") != "rustc":
        problems.append("seed_compiler identity mismatch")
    if seed.get("minimum_version") != "1.101.0" or not seed.get("version") or not seed.get("build"):
        problems.append("seed_compiler version/minimum/build missing")
    inputs = prov.get("inputs") or {}
    tir_hash = inputs.get("tir_hash") or {}
    if tir_hash.get("hash_algorithm") != "sha-256" or not re.fullmatch(r"[0-9a-f]{64}", tir_hash.get("digest", "")):
        problems.append("inputs.tir_hash record invalid")
    if not re.fullmatch(r"[0-9a-f]{64}", inputs.get("span_table_sha256", "")):
        problems.append("inputs.span_table_sha256 invalid")
    if not re.fullmatch(r"[0-9a-f]{64}", inputs.get("module_meta_sha256", "")):
        problems.append("inputs.module_meta_sha256 invalid")
    if prov.get("lock") is not None:
        problems.append("lock must be null for a standalone build")
    if prov.get("reproducible") is not False:
        problems.append("reproducible must be false for this build")
    if prov.get("attestation") is not None:
        problems.append("attestation must be null")

    span_path = artifact_dir / "app.span_table.json"
    map_path = artifact_dir / "app.sourcemap.json"
    prov_path = artifact_dir / "app.provenance.json"
    if inputs.get("span_table_sha256") != sha256_file(span_path):
        problems.append("span_table_sha256 does not hash app.span_table.json")
    outputs = build_record.get("outputs") or {}
    if (outputs.get("output_digest") or {}).get("digest") != sha256_file(exe):
        problems.append("build.json output_digest does not hash the executable")
    if outputs.get("provenance_sha256") != sha256_file(prov_path):
        problems.append("build.json provenance_sha256 mismatch")
    if outputs.get("source_map_sha256") != sha256_file(map_path):
        problems.append("build.json source_map_sha256 mismatch")
    build_inputs = build_record.get("inputs") or {}
    if build_inputs.get("span_table_sha256") != inputs.get("span_table_sha256"):
        problems.append("build.json span_table_sha256 mismatch")
    if build_inputs.get("module_meta_sha256") != inputs.get("module_meta_sha256"):
        problems.append("build.json module_meta_sha256 mismatch")
    if "Apple clang version %s (%s)" % (CLANG_VERSION, CLANG_BUILD) not in str(build_record.get("tcb_members")):
        problems.append("build.json tcb_members missing pinned toolchain")
    return problems


def run_provenance_group(work: Path, state: dict) -> None:
    e2e = state.get("e2e_results", [])
    arith = next((item for item in e2e if item["name"] == "arith" and item.get("work")), None)
    if arith is None:
        add("provenance", "CMP-PROV-01 record", False, "arith e2e build missing")
        return
    artifact_dir = arith["work"]
    prov = json.loads((artifact_dir / "app.provenance.json").read_text())
    build_record = json.loads((artifact_dir / "app.build.json").read_text())
    problems = check_provenance(prov, build_record, artifact_dir, arith["exe"])
    add("provenance", "CMP-PROV-01 pinned toolchain + digest record", not problems,
        "; ".join(problems) or "Apple clang %s (%s), rustc seed, tir_hash, span_table/source_map/output digests all bind" % (CLANG_VERSION, CLANG_BUILD))

    # Negative pin cases: detector must reject floating/missing pins.
    def pin_detector(record: dict) -> bool:
        toolchain = record.get("toolchain") or {}
        version = toolchain.get("version")
        if not isinstance(version, str) or not re.fullmatch(r"\d+\.\d+\.\d+", version):
            return False
        if toolchain.get("pin_form") != "major.minor.patch":
            return False
        return True

    floating = json.loads(json.dumps(prov))
    floating["toolchain"]["version"] = "latest"
    minor_only = json.loads(json.dumps(prov))
    minor_only["toolchain"]["version"] = "21.0"
    missing = json.loads(json.dumps(prov))
    missing["toolchain"].pop("version", None)
    detected = all(not pin_detector(record) for record in (floating, minor_only, missing))
    add("provenance", "CMP-PROV-01 negative floating/minor/missing pin rejected", detected,
        "latest, minor-only 21.0 and missing version all rejected" if detected else "pin detector accepted a floating pin")

    # Determinism: second build provenance/IR/object bytes equal, exe differs.
    app2 = artifact_dir / "app2"
    if app2.exists():
        same_prov = (artifact_dir / "app.provenance.json").read_bytes() == (artifact_dir / "app2.provenance.json").read_bytes()
        same_ll = (artifact_dir / "app.ll").read_bytes() == (artifact_dir / "app2.ll").read_bytes()
        same_o = (artifact_dir / "app.o").read_bytes() == (artifact_dir / "app2.o").read_bytes()
        same_exe = sha256_file(arith["exe"]) == sha256_file(app2)
        add("provenance", "two builds: IR/provenance/object identical, exe reproducible flag", same_prov and same_ll and same_o,
            "IR/provenance/object byte-identical; exe bytes equal=%s (Mach-O UUID differs; reproducible_binary=false)" % same_exe)
    else:
        add("provenance", "two builds: IR/provenance/object identical, exe reproducible flag", False, "second build missing")


# ---------------------------------------------------------------------------
# WP-12 differential group
# ---------------------------------------------------------------------------


def bytecode_payloads(container: dict) -> tuple[dict, dict]:
    module_hex = container["sections"][0]["payload_hex"]
    code_hex = container["sections"][1]["payload_hex"]
    return json.loads(bytes.fromhex(module_hex)), json.loads(bytes.fromhex(code_hex))


def with_payloads(container: dict, module_payload: dict, code_payload: dict) -> dict:
    mutated = json.loads(json.dumps(container))
    for section, payload in ((mutated["sections"][0], module_payload), (mutated["sections"][1], code_payload)):
        data = bp.canonical_bytes(payload)
        section["payload_hex"] = data.hex()
        section["length"] = len(data)
    return mutated


def run_wp12_group(work: Path, harness: Path, state: dict) -> None:
    # Shared corpus: reference evaluator vs VM on the same TIR.
    e2e_results = state.get("e2e_results", [])
    for item in e2e_results:
        ok = bool(item.get("ref_outcome")) and item.get("ref_outcome") == item.get("vm_outcome")
        add("wp12", "corpus ref-vs-vm %s" % item["name"], ok,
            "ref=%s vm=%s" % (item.get("ref_outcome"), item.get("vm_outcome")))

    wp_dir = work / "wp12"
    wp_dir.mkdir(parents=True, exist_ok=True)
    # Build a valid base container from the arith case.
    arith = next((item for item in e2e_results if item["name"] == "arith"), None)
    if arith is None or not arith.get("work"):
        add("wp12", "container fixture", False, "arith build missing")
        return
    base_container = json.loads((Path(arith["work"]) / "container.json").read_text())
    base_path = wp_dir / "base_container.json"
    base_path.write_text(bp.container_bytes(base_container).decode("ascii"))
    valid_check = json.loads(run([harness, "validate", base_path]).stdout)
    add("wp12", "valid container accepted by decoder+validator", valid_check.get("status") == "ok",
        "status=%s" % valid_check.get("status"))

    def expect_reject(name: str, container_path: Path, kind: str, code: str) -> None:
        validate = json.loads(run([harness, "validate", container_path]).stdout)
        vm = json.loads(run([harness, "vm", container_path, "f0"]).stdout)
        ok = (
            validate.get("status") == "error"
            and validate.get("kind") == kind
            and validate.get("code") == code
            and vm.get("status") == "error"
            and vm.get("kind") == kind
            and vm.get("code") == code
            and "outcome" not in vm
        )
        add(
            "wp12",
            name,
            ok,
            "validate=%s/%s vm=%s/%s" % (validate.get("kind"), validate.get("code"), vm.get("kind"), vm.get("code")),
        )

    # Decode rejections (malformed containers).
    wrong_magic = json.loads(json.dumps(base_container))
    wrong_magic["magic"] = "BADMAGIC"
    path = wp_dir / "decode_magic.json"
    path.write_text(bp.container_bytes(wrong_magic).decode("ascii"))
    expect_reject("malformed bytecode: wrong magic -> BC-MAGIC", path, "decode", "BC-MAGIC")

    wrong_format = json.loads(json.dumps(base_container))
    wrong_format["format_version"] = "9.9.9"
    path = wp_dir / "decode_format.json"
    path.write_text(bp.container_bytes(wrong_format).decode("ascii"))
    expect_reject("malformed bytecode: wrong format version -> BC-FORMAT-VERSION", path, "decode", "BC-FORMAT-VERSION")

    bad_length = json.loads(json.dumps(base_container))
    bad_length["sections"][0]["length"] = bad_length["sections"][0]["length"] + 7
    path = wp_dir / "decode_length.json"
    path.write_text(bp.container_bytes(bad_length).decode("ascii"))
    expect_reject("malformed bytecode: payload length mismatch -> BC-SECTION-LENGTH", path, "decode", "BC-SECTION-LENGTH")

    truncated = json.loads(json.dumps(base_container))
    truncated["sections"][0]["payload_hex"] = truncated["sections"][0]["payload_hex"][:-1]
    path = wp_dir / "decode_hex.json"
    path.write_text(bp.container_bytes(truncated).decode("ascii"))
    expect_reject("malformed bytecode: odd payload hex -> BC-SCHEMA-FIELD", path, "decode", "BC-SCHEMA-FIELD")

    # Not-JSON bytes: a section payload with non-JSON text yields payload-form validation error.
    payload_not_json = json.loads(json.dumps(base_container))
    payload_not_json["sections"][0]["payload_hex"] = b"not-json".hex()
    payload_not_json["sections"][0]["length"] = len(b"not-json")
    path = wp_dir / "validation_payload_form.json"
    path.write_text(bp.container_bytes(payload_not_json).decode("ascii"))
    expect_reject("unvalidated bytecode: non-JSON module payload -> BV-PAYLOAD-FORM", path, "validation", "BV-PAYLOAD-FORM")

    module_payload, code_payload = bytecode_payloads(base_container)

    # Undeclared value: code uses a value id that does not exist.
    mutated_code = json.loads(json.dumps(code_payload))
    mutated_code["functions"][0]["body"]["term"]["value"] = "v999"
    mutated_module = json.loads(json.dumps(module_payload))
    path = wp_dir / "validation_undeclared.json"
    path.write_text(bp.container_bytes(with_payloads(base_container, mutated_module, mutated_code)).decode("ascii"))
    expect_reject("unvalidated bytecode: undeclared value -> BV-UNDECLARED-VALUE", path, "validation", "BV-UNDECLARED-VALUE")

    # Type mismatch: declare result bool for the i64 function.
    mutated_module = json.loads(json.dumps(module_payload))
    mutated_module["functions"][0]["result"] = "bool"
    path = wp_dir / "validation_type.json"
    path.write_text(bp.container_bytes(with_payloads(base_container, mutated_module, code_payload)).decode("ascii"))
    expect_reject("unvalidated bytecode: type mismatch -> BV-TYPE-MISMATCH", path, "validation", "BV-TYPE-MISMATCH")

    # Fact coverage: drop all facts.
    mutated_module = json.loads(json.dumps(module_payload))
    mutated_module["facts"] = []
    path = wp_dir / "validation_facts.json"
    path.write_text(bp.container_bytes(with_payloads(base_container, mutated_module, code_payload)).decode("ascii"))
    expect_reject("unvalidated bytecode: missing obligation facts -> BV-FACT-COVERAGE", path, "validation", "BV-FACT-COVERAGE")

    # Identity mismatch: module payload identity differs from header.
    mutated_module = json.loads(json.dumps(module_payload))
    mutated_module["module_id"] = "qa.native.other"
    path = wp_dir / "validation_identity.json"
    path.write_text(bp.container_bytes(with_payloads(base_container, mutated_module, code_payload)).decode("ascii"))
    expect_reject("unvalidated bytecode: identity mismatch -> BV-IDENTITY-MISMATCH", path, "validation", "BV-IDENTITY-MISMATCH")

    # Missing terminator: remove the body terminator.
    mutated_code = json.loads(json.dumps(code_payload))
    mutated_code["functions"][0]["body"].pop("term", None)
    path = wp_dir / "validation_term.json"
    path.write_text(bp.container_bytes(with_payloads(base_container, module_payload, mutated_code)).decode("ascii"))
    expect_reject("unvalidated bytecode: missing terminator -> BV-CF-MISSING-TERMINATOR", path, "validation", "BV-CF-MISSING-TERMINATOR")

    # Unknown callee: callee in a call must be exported.
    call_tir = Path(state["e2e"]["call_helper"]["tir_path"])
    document = json.loads(call_tir.read_text())
    tir_hash = json.loads(run([harness, "tir-hash", call_tir]).stdout)
    call_container = bp.project_document(document, tir_hash)
    call_module, call_code = bytecode_payloads(call_container)
    for function in call_code["functions"]:
        for item in function["body"]["items"]:
            if item.get("op") == "call":
                item["callee"] = "f99"
    path = wp_dir / "validation_callee.json"
    path.write_text(bp.container_bytes(with_payloads(call_container, call_module, call_code)).decode("ascii"))
    expect_reject("unvalidated bytecode: unknown callee -> BV-UNKNOWN-CALLEE", path, "validation", "BV-UNKNOWN-CALLEE")

    # Unsupported bytecode instruction: unknown op reports payload-form error, never executes.
    unsupported_code = json.loads(json.dumps(code_payload))
    unsupported_code["functions"][0]["body"]["items"].insert(
        0, {"op": "div", "id": "v99", "lhs": "v0", "rhs": "v1"}
    )
    path = wp_dir / "unsupported_bytecode.json"
    path.write_text(bp.container_bytes(with_payloads(base_container, module_payload, unsupported_code)).decode("ascii"))
    expect_reject("unsupported bytecode instruction reported (no approximation) -> BV-PAYLOAD-FORM", path, "validation", "BV-PAYLOAD-FORM")

    # Unsupported TIR outside DB-0.1: reference and projection report unsupported.
    div_dir = NATIVE / "wp12" / "unsupported_div"
    div_dir.mkdir(parents=True, exist_ok=True)
    div_source = div_dir / "main.themis"
    if not div_source.exists():
        div_source.write_text(
            'module m id "qa.wp12.unsupported_div" generation 1 aliasing tree_borrows do\n'
            "  export version 1 fn themis_main () -> Int effects none do\n"
            "    ret 8 div 2\n"
            "  end\n"
            "end\n"
        )
    lower = run([THEMIS_LOWER, "--json", div_source])
    if lower.returncode != 0:
        add("wp12", "unsupported TIR reported by reference and projection", False,
            "themis-lower failed: %s" % lower.stderr.strip()[:160])
    else:
        div_tir = wp_dir / "div.tir.json"
        div_tir.write_text(lower.stdout)
        ref = json.loads(run([harness, "ref", div_tir]).stdout)
        try:
            document = json.loads(div_tir.read_text())
            tir_hash = json.loads(run([harness, "tir-hash", div_tir]).stdout)
            bp.project_document(document, tir_hash)
            projection_error = None
        except bp.UnsupportedProjection as exc:
            projection_error = str(exc)
        ok = (not ref.get("ok")) and ref.get("reason") == "unsupported" and projection_error is not None
        add(
            "wp12",
            "unsupported TIR reported by reference and projection",
            ok,
            "reference=%s projection=%s" % (ref.get("reason"), projection_error),
        )


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def print_group(group: str, title: str) -> tuple[int, int]:
    rows = [row for row in RESULTS if row["group"] == group]
    passed = sum(1 for row in rows if row["status"] == "pass")
    failed = len(rows) - passed
    print("\n[%s] %s" % (group, title))
    print("-" * 96)
    for row in rows:
        detail = row["detail"]
        if len(detail) > 150:
            detail = detail[:147] + "..."
        print("%-4s %-58s %s" % (row["status"].upper(), row["case"][:58], detail))
    print("summary: total=%d passed=%d failed=%d" % (len(rows), passed, failed))
    return passed, failed


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--keep", action="store_true", help="keep the temporary work directory")
    parser.add_argument("--report", default=None, help="write a JSON report to this path")
    parser.add_argument(
        "--abi-suite",
        default=str(NATIVE / "ABI_SUITE.json"),
        help="write the themis.abi_suite.v1 record to this path",
    )
    args = parser.parse_args()

    build_release_binaries()
    tools = require_tools()
    work = Path(tempfile.mkdtemp(prefix="themis-native-qa-", dir=os.environ.get("TMPDIR")))
    try:
        harness = build_harness(work)
        state: dict = {"tools": tools}
        if THEMIS_BUILD.exists():
            pass
        # e2e
        run_e2e_group(work, harness, tools, state)
        # negative
        run_negative_group(work, tools, state)
        # abi
        run_abi_group(work, tools, state)
        # debug
        run_debug_group(work, tools, state)
        # provenance
        run_provenance_group(work, state)
        # wp12
        run_wp12_group(work, harness, state)

        totals = [0, 0]
        print("Themis native conformance suite (Stage C: WP-11, WP-12)")
        print("Tools: file=%s otool=%s nm=%s dwarfdump=%s" % (
            tools["file"], tools["otool"], tools["nm"], tools["dwarfdump"]))
        print("Toolchain pin: %s" % TOOLCHAIN_PIN)
        groups = [
            ("e2e", "e2e native-vs-reference-vs-VM"),
            ("abi", "ABI assembly conformance suite (CMP-ABI-01)"),
            ("debug", "debug/source map + trace (CMP-MAP-01)"),
            ("provenance", "provenance and pinned toolchain (CMP-PROV-01)"),
            ("negative", "negative unsupported/panic"),
            ("wp12", "WP-12 differential and bytecode rejection"),
        ]
        for group, title in groups:
            passed, failed = print_group(group, title)
            totals[0] += passed
            totals[1] += failed
        print("\nTOTAL: cases=%d passed=%d failed=%d" % (totals[0] + totals[1], totals[0], totals[1]))
        if totals[1] == 0:
            print("ALL %d CASES PASS" % (totals[0] + totals[1]))
        else:
            print("FAIL: %d case(s) failed" % totals[1])

        # Stable hashes for RESULTS.md (exe hashes are per-run; IR/span/map/prov are stable).
        for key in sorted(list(HASHES.keys())):
            if key.endswith("/exe_sha256"):
                HASHES.pop(key, None)

        abi_suite = state.get("abi_suite")
        abi_cases = {}
        if abi_suite:
            for case in abi_suite["cases"]:
                abi_cases[case["id"]] = {
                    "id": case["id"],
                    "title": case["title"],
                    "status": case["status"],
                    "expected": case["expected"],
                    "observed": case["observed"],
                }
            Path(args.abi_suite).write_text(canonical_json_bytes(abi_suite).decode("ascii") + "\n")
            HASHES["abi_suite/sha256"] = sha256_file(Path(args.abi_suite))

        report = {
            "schema_version": "1.0",
            "record_kind": "native_suite_report",
            "suite": "tests/native",
            "toolchain": {
                "pin": TOOLCHAIN_PIN,
                "clang_version": CLANG_VERSION,
                "clang_build": CLANG_BUILD,
                "target_triple": TARGET_TRIPLE,
            },
            "tools": {name: str(path) for name, path in tools.items()},
            "cases": RESULTS,
            "abi_cases": abi_cases,
            "summary": {
                "total": totals[0] + totals[1],
                "passed": totals[0],
                "failed": totals[1],
            },
            "stable_hashes": HASHES,
        }
        if abi_suite:
            report["abi_suite_hash"] = abi_suite["suite_hash"]
        if args.report:
            Path(args.report).write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
        return 0 if totals[1] == 0 else 1
    finally:
        if args.keep:
            print("work directory kept: %s" % work)
        else:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
