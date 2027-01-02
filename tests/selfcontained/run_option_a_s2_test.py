#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A Slice S2 tests: stage0-seeded C0' harness and CLI contract.

Builds the Option A bootstrap seed compiler C0' with scripts/build_option_a_compiler.py
(stage0 themis-lower/themis-build + clang; seed only), runs C0' in stripped
environments on Option A fixtures, audits and executes the emitted targets,
checks determinism and fail-closed cases, and records OPTION-A-S2-RESULTS.json.

The S2 CLI contract checks (compile <source> -o <output>, stripped-env run,
determinism, audit, exit 42 for hello/ret42, fail-closed missing/empty/bad
args) remain valid; since S3 the targets are real tiny-core codegen outputs
(16,640 B) rather than a fixed target. Not a C1/C2/C3 claim; see
selfhost/selfcontained/OPTION-A.md.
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
BUILD = ROOT / "scripts" / "build_option_a_compiler.py"
AUDIT = ROOT / "scripts" / "audit-selfcontained.py"
HELLO = ROOT / "examples" / "hello.themis"
RET42 = HERE / "option_a" / "ret42.themis"


def run(cmd, timeout=600, cwd=None, env=None):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd or ROOT), env=env,
                          capture_output=True, text=True, timeout=timeout)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def clean_env(root: Path):
    empty_bin = root / "empty-bin"
    home = root / "home"
    tmp = root / "tmp"
    for d in (empty_bin, home, tmp):
        d.mkdir(parents=True, exist_ok=True)
    env = {"PATH": str(empty_bin), "HOME": str(home), "TMPDIR": str(tmp),
           "LANG": "C", "LC_ALL": "C", "TZ": "UTC"}
    return env, empty_bin


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S2 seed C0' harness tests")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    args = parser.parse_args()
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s2-"))
    work.mkdir(parents=True, exist_ok=True)
    failures = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    seed_dir = work / "c0-seed"
    build = run([sys.executable, BUILD, "--out-dir", seed_dir], timeout=1200)
    if build.returncode != 0:
        fail("build_option_a_compiler failed: " + (build.stderr or build.stdout).strip()[-600:])
        print("option A S2: FAIL")
        return 1
    build_doc = json.loads((seed_dir / "build.json").read_text())
    c0 = Path(build_doc["compiler"])

    records = []
    audit_artifacts = []

    def compile_case(name, source_src, expect_ok=True, create_source=True):
        cw = work / ("compile-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, empty = clean_env(cw / "env")
        rec = {"name": name, "source": str(source_src.relative_to(ROOT)) if source_src.is_relative_to(ROOT) else source_src.name}
        src_arg = "source.themis"
        if create_source and source_src.is_file():
            shutil.copyfile(source_src, cw / src_arg)
            rec["source_sha256"] = sha256_file(source_src)
        out1 = cw / "out1.macho"
        out2 = cw / "out2.macho"
        r1 = run([c0, "compile", src_arg, "-o", "out1.macho"], cwd=cw, env=env, timeout=120)
        rec["compile_exit"] = r1.returncode
        rec["compile_stderr"] = r1.stderr[:300]
        rec["clean_env"] = {
            "path_entry_count": 1,
            "forbidden_tools_resolvable": {
                t: shutil.which(t, path=env["PATH"]) is not None
                for t in ("clang", "ld", "codesign", "themis-build", "python3")},
        }
        if any(rec["clean_env"]["forbidden_tools_resolvable"].values()):
            fail("%s: forbidden tool resolvable in C0' compile env" % name)
        if expect_ok:
            r2 = run([c0, "compile", src_arg, "-o", "out2.macho"], cwd=cw, env=env, timeout=120)
            rec["second_compile_exit"] = r2.returncode
            if r1.returncode != 0 or r2.returncode != 0 or not out1.is_file() or not out2.is_file():
                fail("%s: compile failed or missing artifact" % name)
                rec["ok"] = False
                return rec
            rec["bytes"] = out1.stat().st_size
            rec["sha256"] = sha256_file(out1)
            rec["deterministic"] = out1.read_bytes() == out2.read_bytes()
            if not rec["deterministic"]:
                fail("%s: non-deterministic target" % name)
            os.chmod(out1, 0o755)
            audit = run([sys.executable, AUDIT, "audit", "--tamper-exec", "--scan-source",
                         "selfhost/selfcontained/option_a", "--artifact", str(out1), "--json"], timeout=300)
            try:
                adoc = json.loads(audit.stdout)
                rec["audit_ok"] = bool(adoc.get("ok"))
                rec["audit_artifact_count"] = len(adoc.get("artifacts", []))
                rec["source_scan_findings"] = len(adoc.get("source_scan_findings", []))
                tamper = [a.get("tamper", {}) for a in adoc.get("artifacts", [])]
                rec["tamper_exec_returncodes"] = [t.get("execution_returncode") for t in tamper]
                rec["codesign_status"] = [a.get("codesign", {}).get("status") for a in adoc.get("artifacts", [])]
                audit_artifacts.append(out1)
            except Exception as exc:  # noqa: BLE001
                rec["audit_ok"] = False
                rec["audit_error"] = "%s: %s" % (exc, (audit.stderr or audit.stdout)[-300:])
            if not rec.get("audit_ok") or rec.get("source_scan_findings", 1) != 0:
                fail("%s: independent audit failed" % name)
            renv, _ = clean_env(cw / "runenv")
            try:
                rp = run([str(out1)], cwd=cw, env=renv, timeout=30)
                rec.update({"target_exit": rp.returncode, "expected_target_exit": 42,
                            "target_stdout": rp.stdout, "target_stderr": rp.stderr[:200]})
                rec["target_ok"] = (rp.returncode == 42 and rp.stdout == "")
            except subprocess.TimeoutExpired:
                rec.update({"target_ok": False, "reason": "target timeout"})
            if not rec.get("target_ok"):
                fail("%s: emitted target did not exit 42" % name)
            rec["ok"] = bool(rec.get("audit_ok") and rec.get("target_ok")
                             and rec.get("deterministic") and rec.get("bytes") == 16640)
        else:
            rec["expected_failure"] = True
            rec["artifact_absent"] = not out1.exists()
            rec["ok"] = bool(r1.returncode != 0 and not out1.exists())
            if not rec["ok"]:
                fail("%s: expected clean fail-closed (nonzero exit, no artifact)" % name)
        return rec

    records.append(compile_case("hello", HELLO))
    records.append(compile_case("ret42", RET42))
    records.append(compile_case("missing_source", work / "nope.themis", expect_ok=False, create_source=False))
    # empty source file
    empty_src = work / "empty_source.themis"
    empty_src.write_text("", encoding="utf-8")
    records.append(compile_case("empty_source", empty_src, expect_ok=False))
    # bad args
    cw = work / "compile-badargs"
    cw.mkdir(parents=True, exist_ok=True)
    env, _ = clean_env(cw / "env")
    r = run([c0, "wrong"], cwd=cw, env=env, timeout=60)
    records.append({"name": "bad_args", "compile_exit": r.returncode,
                    "ok": r.returncode != 0})

    ok = not failures
    record = {
        "schema": "themis.option_a_s2_results.v1",
        "slice": "S2 stage0-seeded C0' harness + CLI contract checks (targets now produced by S3 tiny-core codegen; re-run after S3); no C1/C2/C3 claim",
        "plan": "selfhost/selfcontained/OPTION-A.md",
        "c0_seed": {
            "stage0_built": True,
            "gating": False,
            "note": "C0' is built with stage0 themis-build + clang and links libSystem; its audit is non-gating. Targets emitted by C0' are Tier A0 audited.",
            "build": {k: build_doc.get(k) for k in (
                "compiler_sha256", "compiler_bytes", "source_sha256", "source_bytes",
                "seed_bindings_sha256", "seed_runtime_c_sha256", "seed_runtime_asm_sha256",
                "entry_asm_sha256", "bootstrap_recursion_budget")},
        },
        "ok": ok,
        "failures": failures,
        "cases": records,
        "c1_claim": False,
    }
    if args.write_results:
        (HERE / "OPTION-A-S2-RESULTS.json").write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for rec in records:
        print("%s %s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"]))
    print("option A S2: %s (%d cases, %d failures)" % (
        "pass" if ok else "fail", len(records), len(failures)))
    print("NOTE: S2 is the seed C0' + CLI contract checks (targets now S4 codegen); no self-compile and no C1/C2/C3 claim.")
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
