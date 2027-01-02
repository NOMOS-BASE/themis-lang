#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Test the Themis-owned source compiler CLI (`compile <source> -o <output>`).

Builds the stage0-seeded C0 driver, runs it in stripped environments to compile
real `.themis` source fixtures from the documented subset (including records,
bitwise/div-rem operators, Text byte/slice builtins and Text-parameter ABI),
audits every target with the independent toolkit, runs the targets in stripped
environments, checks determinism, and records the current C0->C1->C2 chain
progress honestly.

The driver front end is Themis source compiled by the stage0 seed; the emitted
targets are standalone signed arm64 Mach-O with only Darwin syscalls + dyld.
No C1/C2/C3 claim is made by this test: the chain's compiler self-compile step
(C1 -> C2) is expected to fail until the C1 compiler source/front end lands.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / "scripts" / "build_backend_driver.py"
AUDIT = ROOT / "scripts" / "audit-selfcontained.py"
CHAIN = ROOT / "scripts" / "run_selfcontained_chain.py"
LOWER = ROOT / "compiler" / "target" / "release" / "themis-lower"


def run(cmd, timeout=300, cwd=None, env=None):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd or ROOT), env=env, capture_output=True, text=True, timeout=timeout)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def clean_env(root: Path) -> tuple[dict, Path]:
    empty_bin = root / "empty-bin"
    home = root / "home"
    tmp = root / "tmp"
    for d in (empty_bin, home, tmp):
        d.mkdir(parents=True, exist_ok=True)
    env = {"PATH": str(empty_bin), "HOME": str(home), "TMPDIR": str(tmp), "LANG": "C", "LC_ALL": "C", "TZ": "UTC"}
    return env, empty_bin


def main() -> int:
    parser = argparse.ArgumentParser(description="Compile .themis source with the Themis driver CLI and audit targets")
    parser.add_argument("--work-dir", help="work directory (default: temporary)")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true", help="write tests/selfcontained/SOURCE-RESULTS.json")
    args = parser.parse_args()

    manifest = json.loads((HERE / "manifest.json").read_text())
    # The TIR-mode backend subset still rejects records, so the manifest's
    # unsupported_record entry applies to run_backend_subset.py/run_driver_test.py
    # only. Source mode now supports records; its fail-closed cases cover
    # constructs outside the documented source subset (e.g. while loops).
    cases = [c for c in manifest["cases"] if c["name"] != "unsupported_record"]
    cases += [
        {"name": "example_hello", "source": "../../examples/hello.themis", "expected_exit": 42, "supported": True},
        {"name": "example_add2", "source": "../../examples/add2.themis", "expected_exit": 42, "supported": True},
        {"name": "bitwise", "source": "programs/bitwise.themis", "expected_exit": 42, "supported": True},
        {"name": "divrem", "source": "programs/divrem.themis", "expected_exit": 42, "supported": True},
        {"name": "text_bytes", "source": "programs/text_bytes.themis", "expected_exit": 42, "expected_stdout": "hi bc!", "supported": True},
        {"name": "text_abi", "source": "programs/text_abi.themis", "expected_exit": 42, "expected_stdout": "ok!", "supported": True},
        {"name": "records", "source": "programs/records.themis", "expected_exit": 42, "supported": True},
        {"name": "records_text", "source": "programs/records_text.themis", "expected_exit": 42, "expected_stdout": "ok!", "supported": True},
        {"name": "records_rec", "source": "programs/records_rec.themis", "expected_exit": 42, "supported": True},
        {"name": "unsupported_while", "source": "programs/unsupported_while.themis", "supported": False,
         "note": "while/loops are outside the documented source subset; source compilation must fail closed without an artifact"},
    ]
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-source-test-"))
    work.mkdir(parents=True, exist_ok=True)
    failures: list[str] = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    build_dir = work / "driver-build"
    build = run([sys.executable, BUILD, "--out-dir", build_dir], timeout=900)
    if build.returncode != 0:
        fail("build_backend_driver failed: " + (build.stderr or build.stdout).strip()[-500:])
        print("source test: FAIL (%d failures)" % len(failures))
        return 1
    build_doc = json.loads((build_dir / "build.json").read_text())
    driver = Path(build_doc["driver"])

    artifacts: list[Path] = []
    records: list[dict] = []
    for case in cases:
        name = case["name"]
        src = (HERE / case["source"]).resolve()
        record = {"name": name, "source": case["source"], "supported": bool(case.get("supported")),
                  "source_sha256": sha256_file(src) if src.is_file() else None}
        if not src.is_file():
            fail("%s: source missing %s" % (name, src))
            record.update({"ok": False, "reason": "source missing"})
            records.append(record)
            continue

        # First clean-env compile + run.
        cdir1 = work / "clean" / name / "run1"
        cdir1.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, cdir1 / "source.themis")
        env1, _ = clean_env(cdir1)
        comp1 = run([driver, "compile", "source.themis", "-o", "out.bin"], cwd=cdir1, env=env1, timeout=120)
        out_bin = cdir1 / "out.bin"
        if not case.get("supported"):
            ok = comp1.returncode != 0 and not out_bin.exists()
            if not ok:
                fail("%s: unsupported source must fail closed (rc=%d artifact=%s)" % (name, comp1.returncode, out_bin.exists()))
            record.update({"ok": ok, "compile_exit": comp1.returncode, "artifact_written": out_bin.exists()})
            records.append(record)
            continue
        if comp1.returncode != 0 or not out_bin.is_file():
            fail("%s: clean-env compile failed rc=%d: %s" % (name, comp1.returncode, (comp1.stderr or comp1.stdout).strip()[-300:]))
            record.update({"ok": False, "compile_exit": comp1.returncode, "reason": "compile failed"})
            records.append(record)
            continue
        # Second clean-env compile for determinism.
        cdir2 = work / "clean" / name / "run2"
        cdir2.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, cdir2 / "source.themis")
        env2, _ = clean_env(cdir2)
        comp2 = run([driver, "compile", "source.themis", "-o", "out.bin"], cwd=cdir2, env=env2, timeout=120)
        out2 = cdir2 / "out.bin"
        deterministic = comp2.returncode == 0 and out2.is_file() and out2.read_bytes() == out_bin.read_bytes()

        target = work / "targets" / (name + ".macho")
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(out_bin, target)
        os.chmod(target, 0o755)
        artifacts.append(target)

        # Run the produced application in a stripped environment.
        adir = work / "apps" / name
        adir.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(out_bin, adir / "app")
        os.chmod(adir / "app", 0o755)
        aenv, _ = clean_env(adir)
        run_args = [str(a) for a in case.get("run_args", [])]
        runp = run(["./app"] + run_args, cwd=adir, env=aenv, timeout=20)
        expected_exit = int(case["expected_exit"])
        expected_stdout = case.get("expected_stdout", "")
        digest = sha256_file(out_bin)
        checks = {
            "compile_clean": comp1.returncode == 0,
            "deterministic": deterministic,
            "run_exit": runp.returncode == expected_exit,
            "stdout": runp.stdout == expected_stdout,
            "stderr_empty": runp.stderr == "",
        }
        ok = all(checks.values())
        for k, v in checks.items():
            if not v:
                fail("%s: %s" % (name, k))
        record.update({"ok": ok, "bytes": out_bin.stat().st_size, "sha256": digest,
                       "expected_exit": expected_exit, "observed_exit": runp.returncode,
                       "expected_stdout": expected_stdout, "observed_stdout": runp.stdout,
                       "run_args": run_args, "checks": checks,
                       "clean_env_compile": True, "clean_env_run": True})
        records.append(record)

    # Independent audit over all source-built targets.
    indep = {"ok": False}
    if artifacts:
        cmd = [sys.executable, AUDIT, "audit", "--tamper-exec", "--scan-source", "selfhost/selfcontained", "--json"]
        for art in artifacts:
            cmd += ["--artifact", art.resolve()]
        ia = run(cmd, timeout=300)
        try:
            doc = json.loads(ia.stdout)
        except json.JSONDecodeError:
            doc = {}
        indep = {
            "ok": ia.returncode == 0 and bool(doc.get("ok")),
            "returncode": ia.returncode,
            "artifacts_ok": all(a.get("ok") for a in doc.get("artifacts", [])),
            "artifact_count": len(doc.get("artifacts", [])),
            "source_scan_findings": (doc.get("source_scan") or {}).get("findings", []),
        }
        if not indep["ok"]:
            fail("independent audit failed: rc=%d" % ia.returncode)
    else:
        fail("no source targets to audit")

    # Honest chain progress: C0 compiles hello source to C1 in a stripped env,
    # C1 passes the target audit, then C1->C2 fails because C1 is hello, not a
    # self-contained compiler.
    chain_progress = {"run": False}
    chain_dir = work / "chain"
    chain_out = work / "chain-out"
    chain_report = work / "chain-report.json"
    ch = run([sys.executable, CHAIN, "run", "--c0", driver, "--source", ROOT / "examples" / "hello.themis",
              "--fixture", ROOT / "examples" / "hello.themis", "--report", chain_report, "--output-dir", chain_out],
             timeout=300)
    if chain_report.is_file():
        try:
            cdoc = json.loads(chain_report.read_text())
        except json.JSONDecodeError:
            cdoc = {}
        steps = cdoc.get("steps", [])
        first = steps[0] if steps else {}
        c0c1 = first.get("compile", {}) if first.get("step") == "C0->C1" else {}
        audits = cdoc.get("audits", {})
        error_codes = [e.get("code") for e in cdoc.get("errors", [])]
        chain_progress = {
            "run": True,
            "chain_ok": bool(cdoc.get("ok")),
            "c0_c1_compile_ok": bool(c0c1.get("ok")),
            "c0_c1_artifact_sha256": c0c1.get("artifact_sha256"),
            "c1_audit_ok": bool((audits.get("c1") or {}).get("ok")),
            "c0_audit_ok": bool((audits.get("c0") or {}).get("ok")),
            "error_codes": error_codes,
            "expected_remaining_gap": "COMPILE-FAIL at C1->C2 (C1 is the hello app, not a self-contained compiler)",
        }
        if not chain_progress["c0_c1_compile_ok"]:
            fail("chain: C0->C1 clean-env compile did not succeed")
        if not chain_progress["c1_audit_ok"]:
            fail("chain: C1 target audit did not pass")
        if chain_progress["chain_ok"]:
            # If this unexpectedly passes, do not claim C1/C2/C3 until reviewed.
            chain_progress["note"] = "chain reported ok; review before claiming C1/C2/C3"
    else:
        fail("chain report missing: %s" % (ch.stderr or ch.stdout).strip()[-300:])

    ok = not failures
    record = {
        "schema": "themis.selfcontained_source_results.v1",
        "driver_build": {k: build_doc.get(k) for k in (
            "driver_sha256", "driver_bytes", "emitter_sha256", "source_frontend_sha256",
            "driver_fragment_sha256", "driver_bindings_sha256", "driver_entry_sha256",
            "driver_runtime_sha256", "bootstrap_recursion_budget", "generator_dependencies",
            "target_dependencies", "limits")},
        "source_subset": "selfhost/selfcontained/README.md",
        "ok": ok,
        "failures": failures,
        "independent_audit": indep,
        "chain_progress": chain_progress,
        "cases": records,
    }
    if args.write_results:
        (HERE / "SOURCE-RESULTS.json").write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for rec in records:
        print("%s %s%s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"],
                           "" if rec.get("supported", True) else " (unsupported, fail-closed)"))
    print("independent audit: %s (artifacts=%d source_findings=%d)" % (
        "PASS" if indep.get("ok") else "FAIL", indep.get("artifact_count", 0),
        len(indep.get("source_scan_findings", []))))
    print("chain progress: C0->C1 compile=%s C1 audit=%s chain_ok=%s errors=%s" % (
        chain_progress.get("c0_c1_compile_ok"), chain_progress.get("c1_audit_ok"),
        chain_progress.get("chain_ok"), chain_progress.get("error_codes")))
    print("source test: %s (%d cases, %d failures)" % ("pass" if ok else "fail", len(cases), len(failures)))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
