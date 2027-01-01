#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Acceptance runner for the self-contained native backend TIR subset.

The emitter lives in `selfhost/backend/macho_emit.themis` (Themis source).  The
C harness `selfhost/backend/macho_driver.c` is only a bootstrap seed writer for
the bytes returned by the emitter; the generated executable has no dependency
on the harness, host runtime, stage0, LLVM, clang or libSystem.

For each supported fixture in `manifest.json` this runner:
  * lowers the fixture to canonical TIR with the stage0 `themis-lower` seed
    (the seed is used only as the TIR producer in this bootstrap test);
  * emits a signed arm64 Mach-O with the Themis emitter;
  * checks the target's exit status, expected stdout (empty except for the
    output fixtures) and empty stderr;
  * checks `otool -L` empty, `nm -u` no symbols, `codesign --verify --strict`,
    deterministic re-emission, and tamper rejection/kill via the independent
    `scripts/audit-selfcontained.py` toolkit;
  * checks that an unsupported (Text) TIR input fails closed with no artifact.

The runner is stdlib-only and works from a clean tree; the bootstrap harness is
built once by `scripts/run_macho_backend.py` in a temporary directory (pass
`--host-archive` to reuse an existing libthemis_host_runtime.a).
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
MANIFEST = HERE / "manifest.json"
RUNNER = ROOT / "scripts" / "run_macho_backend.py"
AUDIT = ROOT / "scripts" / "audit-selfcontained.py"
THEMIS_LOWER = ROOT / "compiler" / "target" / "release" / "themis-lower"


def run(cmd, timeout=600, cwd=None):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd or ROOT), capture_output=True, text=True, timeout=timeout)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description="Run the selfhost native backend TIR-subset acceptance suite")
    parser.add_argument("--host-archive", help="reuse an existing libthemis_host_runtime.a for the bootstrap harness")
    parser.add_argument("--work-dir", help="work directory (default: temporary directory)")
    parser.add_argument("--keep-work", action="store_true", help="keep the temporary work directory")
    parser.add_argument("--write-results", action="store_true", help="write deterministic tests/selfcontained/RESULTS.json")
    parser.add_argument("--json", action="store_true", help="print the result record as JSON")
    args = parser.parse_args()

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    cases = manifest["cases"]
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-backend-subset-"))
    work.mkdir(parents=True, exist_ok=True)
    failures: list[str] = []
    records: list[dict] = []
    artifacts: list[Path] = []

    def fail(msg: str):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    if not THEMIS_LOWER.is_file():
        print("FAIL missing stage0 seed themis-lower at %s" % THEMIS_LOWER, file=sys.stderr)
        return 1

    # 1. Lower all fixtures to TIR with the stage0 seed.
    tir_paths: dict[str, Path] = {}
    for case in cases:
        src = HERE / case["source"]
        tir = work / (case["name"] + ".tir.json")
        proc = run([THEMIS_LOWER, "--json", src], timeout=120)
        if proc.returncode != 0:
            fail("%s: themis-lower failed: %s" % (case["name"], (proc.stderr or proc.stdout).strip()[-300:]))
            continue
        tir.write_text(proc.stdout, encoding="utf-8")
        tir_paths[case["name"]] = tir

    # 2. Build the emitter/harness once by running the audit runner on the first
    # supported case; this also audits that target with the independent toolkit.
    first = next((c for c in cases if c.get("supported")), None)
    if first is None or first["name"] not in tir_paths:
        print("FAIL no supported case to bootstrap the emitter harness", file=sys.stderr)
        return 1
    base_out = work / "build"
    build_cmd = [sys.executable, RUNNER, "--out-dir", base_out, "--tir", tir_paths[first["name"]],
                 "--exit-code", str(first["expected_exit"])]
    if args.host_archive:
        build_cmd += ["--host-archive", args.host_archive]
    build = run(build_cmd, timeout=600)
    if build.returncode != 0:
        fail("backend runner bootstrap failed: %s" % ((build.stderr or build.stdout).strip()[-500:]))
        print("backend subset: FAIL (%d failures)" % len(failures))
        return 1
    harness = base_out / "macho_emit"
    if not harness.is_file():
        fail("backend runner did not produce harness %s" % harness)
        print("backend subset: FAIL (%d failures)" % len(failures))
        return 1

    # 3. Emit, run and audit each case.
    for case in cases:
        name = case["name"]
        if name not in tir_paths:
            records.append({"name": name, "ok": False, "reason": "lowering failed"})
            continue
        tir = tir_paths[name]
        artifact = work / (name + ".macho")
        if not case.get("supported"):
            proc = run([harness, "--tir", tir, artifact], timeout=120)
            ok = proc.returncode != 0 and not artifact.exists()
            if not ok:
                fail("%s: unsupported TIR must fail closed without artifact (rc=%d artifact=%s)" % (name, proc.returncode, artifact.exists()))
            records.append({"name": name, "supported": False, "ok": ok, "emit_returncode": proc.returncode,
                            "artifact_written": artifact.exists()})
            continue
        emit = run([harness, "--tir", tir, artifact], timeout=120)
        if emit.returncode != 0 or not artifact.is_file():
            fail("%s: emit failed: %s" % (name, (emit.stderr or emit.stdout).strip()[-300:]))
            records.append({"name": name, "ok": False, "supported": True, "reason": "emit failed"})
            continue
        artifact.chmod(0o755)
        artifacts.append(artifact)
        run_args = [str(a) for a in case.get("run_args", [])]
        runp = run([artifact] + run_args, timeout=20)
        expected = int(case["expected_exit"])
        expected_stdout = case.get("expected_stdout", "")
        ok = True
        checks = {}
        checks["exit"] = runp.returncode == expected
        checks["stdout_ok"] = runp.stdout == expected_stdout
        checks["stderr_empty"] = runp.stderr == ""
        if not checks["exit"]:
            fail("%s: exit %r expected %r" % (name, runp.returncode, expected))
        if not checks["stdout_ok"]:
            fail("%s: stdout %r expected %r" % (name, runp.stdout[:120], expected_stdout))
        if not checks["stderr_empty"]:
            fail("%s: unexpected stderr %r" % (name, runp.stderr[:120]))
        cs = run(["codesign", "--verify", "--strict", "--verbose", str(artifact)], timeout=60)
        checks["codesign_strict_ok"] = cs.returncode == 0
        ot = run(["otool", "-L", artifact], timeout=60)
        checks["otool_L_empty"] = ot.returncode == 0 and len((ot.stdout or "").strip().splitlines()) == 1
        nm = run(["nm", "-u", artifact], timeout=60)
        checks["nm_u_empty"] = nm.returncode == 0 and "no symbols" in ((nm.stdout or "") + (nm.stderr or "")).lower()
        artifact2 = work / (name + "2.macho")
        emit2 = run([harness, "--tir", tir, artifact2], timeout=120)
        checks["deterministic"] = emit2.returncode == 0 and artifact2.is_file() and artifact2.read_bytes() == artifact.read_bytes()
        if artifact2.is_file():
            artifact2.unlink()
        for cname, cval in checks.items():
            if not cval:
                fail("%s: %s" % (name, cname))
                ok = False
        records.append({"name": name, "supported": True, "ok": ok, "expected_exit": expected,
                        "observed_exit": runp.returncode, "expected_stdout": expected_stdout,
                        "observed_stdout": runp.stdout, "run_args": run_args,
                        "bytes": artifact.stat().st_size,
                        "sha256": sha256_file(artifact), "checks": checks})

    # 4. Template mode remains available for the syscall write/exit path.
    template = work / "template.macho"
    message = "themis selfhost backend\n"
    tp = run([harness, template, message, "7"], timeout=120)
    template_ok = False
    if tp.returncode == 0 and template.is_file():
        template.chmod(0o755)
        runp = run([template], timeout=20)
        cs = run(["codesign", "--verify", "--strict", str(template)], timeout=60)
        template_ok = runp.returncode == 7 and runp.stdout == message and cs.returncode == 0
        artifacts.append(template)
        if not template_ok:
            fail("template: exit=%r stdout=%r codesign_rc=%d" % (runp.returncode, runp.stdout, cs.returncode))
    else:
        fail("template: emit failed: %s" % ((tp.stderr or tp.stdout).strip()[-200:]))
    template_record = {"name": "template", "supported": True, "ok": template_ok,
                       "expected_exit": 7, "expected_stdout": message,
                       "bytes": template.stat().st_size if template.is_file() else None,
                       "sha256": sha256_file(template) if template.is_file() else None}

    # 5. Independent toolkit audit over all generated targets, plus a source scan.
    indep = {"ok": False}
    if AUDIT.is_file() and artifacts:
        cmd = [sys.executable, AUDIT, "audit", "--scan-source", "selfhost/backend", "--tamper-exec", "--json"]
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
            "schema": doc.get("schema"),
            "artifacts_ok": all(a.get("ok") for a in doc.get("artifacts", [])),
            "artifact_results": [{"name": Path(a["artifact"]).name, "ok": a.get("ok"), "sha256": a.get("sha256"),
                                  "size": a.get("size")} for a in doc.get("artifacts", [])],
            "source_scan_findings": (doc.get("source_scan") or {}).get("findings", []),
        }
        if not indep["ok"]:
            fail("independent audit failed: rc=%d %s" % (ia.returncode, (ia.stderr or "").strip()[-300:]))
    else:
        fail("independent audit unavailable or no artifacts")

    ok = not failures
    record = {
        "schema": "themis.selfcontained_backend_subset_results.v1",
        "manifest": "tests/selfcontained/manifest.json",
        "emitter": "selfhost/backend/macho_emit.themis",
        "emitter_sha256": sha256_file(ROOT / "selfhost/backend/macho_emit.themis"),
        "harness": "selfhost/backend/macho_driver.c",
        "harness_sha256": sha256_file(ROOT / "selfhost/backend/macho_driver.c"),
        "runner_sha256": sha256_file(ROOT / "scripts/run_macho_backend.py"),
        "supported_tir_subset": [
            "const (i64/bool)", "let", "binop add/sub/mul", "binop eq/ne/lt/le/gt/ge",
            "unary not", "local call (<=8 args)", "br/cond_br with block args and block params",
            "return (i64; low 8 bits are the process exit status)", "themis_main() -> Int"
        ],
        "limits": [
            "no Text/bytes/allocator/records/enums/arrays/match/switch/imports/host calls",
            "<=16 blocks/function, block id order increasing, <=384 bytes/block, <=15360 bytes code total, value id <=500",
            "entry block b0; function arguments <=8; payload ids assume fN/bK/vN numbering",
            "C bootstrap seed harness writes emitter bytes; emitter library built via stage0 themis-lower/themis-build and clang; no C1/C2/C3",
            "template mode emits raw write/exit syscalls; TIR mode emits exit only (no stdout)"
        ],
        "ok": ok,
        "failures": failures,
        "template": template_record,
        "independent_audit": indep,
        "cases": records,
    }
    if args.write_results:
        (HERE / "RESULTS.json").write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if args.json:
        print(json.dumps(record, indent=2, sort_keys=True))
    else:
        for rec in records:
            print("%s %s%s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"],
                               "" if rec.get("supported", True) else " (unsupported, fail-closed)"))
        print("%s template" % ("PASS" if template_ok else "FAIL"))
        print("independent audit: %s (artifacts=%d source_findings=%d)" % (
            "PASS" if indep.get("ok") else "FAIL", len(indep.get("artifact_results", [])),
            len(indep.get("source_scan_findings", []))))
        print("backend subset: %s (%d cases, %d failures)" % ("pass" if ok else "fail", len(cases), len(failures)))

    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
