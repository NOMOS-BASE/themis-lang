#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Test the Themis-owned bootstrap driver executable.

`scripts/build_backend_driver.py` builds a Themis-authored driver (emitter +
driver fragment) against a syscall-only runtime, with the stage0 seed only for
the bootstrap object/link. This test runs that driver over the supported
fixtures, checks the emitted targets behave as the C-harness-built targets do,
compares hashes with `tests/selfcontained/RESULTS.json` when present, verifies
that unsupported TIR fails closed, and runs the independent audit toolkit.

The driver executable itself is a bootstrap tool: ld64 links libSystem into it
by policy, but its allocation/file/argv operations use the syscall-only runtime
in `selfhost/backend/driver_runtime.s`. Generated targets remain Tier A0 clean.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / "scripts" / "build_backend_driver.py"
AUDIT = ROOT / "scripts" / "audit-selfcontained.py"
LOWER = ROOT / "compiler" / "target" / "release" / "themis-lower"


def run(cmd, timeout=300):
    return subprocess.run([str(c) for c in cmd], cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description="Build and test the Themis-owned bootstrap Mach-O driver")
    parser.add_argument("--work-dir", help="work directory (default: temporary)")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--reference", default=str(HERE / "RESULTS.json"), help="C-harness RESULTS.json to compare hashes with (default: tests/selfcontained/RESULTS.json)")
    parser.add_argument("--no-reference", action="store_true", help="do not compare against C-harness hashes")
    parser.add_argument("--write-results", action="store_true", help="write tests/selfcontained/DRIVER-RESULTS.json")
    args = parser.parse_args()

    manifest = json.loads((HERE / "manifest.json").read_text())
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-driver-test-"))
    work.mkdir(parents=True, exist_ok=True)
    failures: list[str] = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    build_dir = work / "driver-build"
    build = run([sys.executable, BUILD, "--out-dir", build_dir], timeout=900)
    if build.returncode != 0:
        fail("build_backend_driver failed: " + (build.stderr or build.stdout).strip()[-500:])
        print("driver test: FAIL (%d failures)" % len(failures))
        return 1
    build_doc = json.loads((build_dir / "build.json").read_text())
    driver = Path(build_doc["driver"])

    reference: dict[str, str] = {}
    if not args.no_reference and Path(args.reference).is_file():
        ref_doc = json.loads(Path(args.reference).read_text())
        for case in ref_doc.get("cases", []):
            if case.get("supported") and case.get("sha256"):
                reference[case["name"]] = case["sha256"]

    tir_dir = work / "tir"
    out_dir = work / "out"
    tir_dir.mkdir(exist_ok=True)
    out_dir.mkdir(exist_ok=True)
    artifacts: list[Path] = []
    records: list[dict] = []

    for case in manifest["cases"]:
        name = case["name"]
        src = HERE / case["source"]
        tir = tir_dir / (name + ".tir.json")
        proc = run([LOWER, "--json", src], timeout=120)
        if proc.returncode != 0:
            fail("%s: lower failed: %s" % (name, (proc.stderr or proc.stdout).strip()[-300:]))
            continue
        tir.write_text(proc.stdout, encoding="utf-8")
        out = out_dir / (name + ".macho")
        emit = run([driver, tir, out], timeout=120)
        if not case.get("supported"):
            ok = emit.returncode != 0 and not out.exists()
            if not ok:
                fail("%s: unsupported TIR must fail closed (rc=%d artifact=%s)" % (name, emit.returncode, out.exists()))
            records.append({"name": name, "supported": False, "ok": ok, "driver_returncode": emit.returncode,
                            "artifact_written": out.exists()})
            continue
        if emit.returncode != 0 or not out.is_file():
            fail("%s: driver emit failed rc=%d: %s" % (name, emit.returncode, (emit.stderr or emit.stdout).strip()[-300:]))
            records.append({"name": name, "supported": True, "ok": False, "reason": "driver emit failed"})
            continue
        out.chmod(0o755)
        artifacts.append(out)
        run_args = [str(a) for a in case.get("run_args", [])]
        expected_stdout = case.get("expected_stdout", "")
        expected_exit = int(case["expected_exit"])
        runp = run([out] + run_args, timeout=20)
        cs = run(["codesign", "--verify", "--strict", str(out)], timeout=60)
        ot = run(["otool", "-L", out], timeout=60)
        nm = run(["nm", "-u", out], timeout=60)
        out2 = out_dir / (name + "2.macho")
        emit2 = run([driver, tir, out2], timeout=120)
        deterministic = emit2.returncode == 0 and out2.is_file() and out2.read_bytes() == out.read_bytes()
        if out2.is_file():
            out2.unlink()
        digest = sha256_file(out)
        reference_ok = (name not in reference) or (reference[name] == digest)
        checks = {
            "exit": runp.returncode == expected_exit,
            "stdout": runp.stdout == expected_stdout,
            "stderr_empty": runp.stderr == "",
            "codesign_strict": cs.returncode == 0,
            "otool_L_empty": ot.returncode == 0 and len((ot.stdout or "").strip().splitlines()) == 1,
            "nm_u_empty": nm.returncode == 0 and "no symbols" in ((nm.stdout or "") + (nm.stderr or "")).lower(),
            "deterministic": deterministic,
            "matches_c_harness_hash": reference_ok,
        }
        ok = all(checks.values())
        for k, v in checks.items():
            if not v:
                fail("%s: %s%s" % (name, k, "" if k != "matches_c_harness_hash" else " (got %s expected %s)" % (digest, reference.get(name))))
        records.append({"name": name, "supported": True, "ok": ok, "expected_exit": expected_exit,
                        "observed_exit": runp.returncode, "expected_stdout": expected_stdout,
                        "observed_stdout": runp.stdout, "run_args": run_args,
                        "bytes": out.stat().st_size, "sha256": digest,
                        "reference_sha256": reference.get(name), "checks": checks})

    indep = {"ok": False}
    if artifacts:
        cmd = [sys.executable, AUDIT, "audit", "--tamper-exec", "--json"]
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
            "artifact_results": [{"name": Path(a["artifact"]).name, "ok": a.get("ok"), "sha256": a.get("sha256"),
                                  "size": a.get("size")} for a in doc.get("artifacts", [])],
        }
        if not indep["ok"]:
            fail("independent audit failed: rc=%d" % ia.returncode)
    else:
        fail("no driver artifacts to audit")

    ok = not failures
    record = {
        "schema": "themis.selfcontained_driver_results.v1",
        "manifest": "tests/selfcontained/manifest.json",
        "driver_build": {k: build_doc.get(k) for k in (
            "driver_sha256", "driver_bytes", "emitter_sha256", "source_frontend_sha256",
            "driver_fragment_sha256", "driver_bindings_sha256", "driver_entry_sha256", "driver_runtime_sha256",
            "bootstrap_recursion_budget", "generator_dependencies", "target_dependencies", "limits")},
        "reference": (str(Path(args.reference).resolve().relative_to(HERE.parent.parent)) if reference else None),
        "ok": ok,
        "failures": failures,
        "independent_audit": indep,
        "cases": records,
    }
    if args.write_results:
        (HERE / "DRIVER-RESULTS.json").write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for rec in records:
        print("%s %s%s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"],
                           "" if rec.get("supported", True) else " (unsupported, fail-closed)"))
    print("independent audit: %s (artifacts=%d)" % ("PASS" if indep.get("ok") else "FAIL",
                                                    len(indep.get("artifact_results", []))))
    print("driver test: %s (%d cases, %d failures)" % ("pass" if ok else "fail", len(manifest["cases"]), len(failures)))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
