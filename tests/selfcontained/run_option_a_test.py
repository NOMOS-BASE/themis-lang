#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A slice tests: runtime substrate probes built by the C0 driver.

Builds the stage0-seeded Themis C0 driver, compiles each probe in
selfhost/selfcontained/option_a/ twice in stripped environments, audits every
target with the independent toolkit, runs the probes in stripped environments
(with a per-case working directory for file output), and records
OPTION-A-RESULTS.json.

This is a Slice S1 (runtime substrate) test only. It does not compile a real
compiler and makes no C1/C2/C3 claim; see selfhost/selfcontained/OPTION-A.md.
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
PROBES = ROOT / "selfhost" / "selfcontained" / "option_a"

CASES = [
    {"name": "text_eq_probe", "expected_exit": 42, "expected_stdout": ""},
    {"name": "mem_probe", "expected_exit": 42, "expected_stdout": "hi"},
    {"name": "mem_load_probe", "expected_exit": 42, "expected_stdout": ""},
    {"name": "file_probe", "expected_exit": 42, "expected_stdout": "",
     "args": ["in.txt", "out.bin"], "input_files": {"in.txt": "hello-oa\n"},
     "expected_files": {"out.bin": "hdr:hello-oa\n"}},
]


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
    parser = argparse.ArgumentParser(description="Option A slice probes (runtime substrate)")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    args = parser.parse_args()
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-"))
    work.mkdir(parents=True, exist_ok=True)
    failures = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    build_dir = work / "driver-build"
    build = run([sys.executable, BUILD, "--out-dir", build_dir], timeout=900)
    if build.returncode != 0:
        fail("build_backend_driver failed: " + (build.stderr or build.stdout).strip()[-500:])
        return 1
    build_doc = json.loads((build_dir / "build.json").read_text())
    driver = Path(build_doc["driver"])

    artifacts = []
    records = []
    for case in CASES:
        name = case["name"]
        src = PROBES / (name + ".themis")
        rec = {"name": name, "source": "selfhost/selfcontained/option_a/" + name + ".themis",
               "source_sha256": sha256_file(src) if src.is_file() else None}
        if not src.is_file():
            fail("%s: source missing" % name)
            rec.update({"ok": False, "reason": "source missing"})
            records.append(rec)
            continue
        cw = work / ("compile-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, cw / "source.themis")
        env, _ = clean_env(cw / "env")
        c1 = run([driver, "compile", "source.themis", "-o", "out1.macho"], cwd=cw, env=env, timeout=300)
        c2 = run([driver, "compile", "source.themis", "-o", "out2.macho"], cwd=cw, env=env, timeout=300)
        a1 = cw / "out1.macho"
        a2 = cw / "out2.macho"
        rec.update({"compile_exit": c1.returncode, "compile_stdout": c1.stdout[:200],
                    "compile_stderr": c1.stderr[:300]})
        if c1.returncode != 0 or c2.returncode != 0 or not a1.is_file() or not a2.is_file():
            fail("%s: compile failed or produced no artifact" % name)
            rec.update({"ok": False, "reason": "compile failed"})
            records.append(rec)
            continue
        os.chmod(a1, 0o755)
        rec["bytes"] = a1.stat().st_size
        rec["sha256"] = sha256_file(a1)
        rec["deterministic"] = sha256_file(a1) == sha256_file(a2)
        if not rec["deterministic"]:
            fail("%s: second compile differs" % name)
        rec["clean_env"] = {
            "path_entry_count": 1,
            "forbidden_tools_resolvable": {
                t: shutil.which(t, path=env["PATH"]) is not None
                for t in ("clang", "ld", "codesign", "themis-build", "python3")},
        }
        if any(rec["clean_env"]["forbidden_tools_resolvable"].values()):
            fail("%s: forbidden tool resolvable in compile env" % name)
        art = cw / "audit.json"
        audit = run([sys.executable, AUDIT, "audit", "--tamper-exec", "--scan-source",
                     "selfhost/selfcontained/option_a", "--artifact", str(a1), "--json"],
                    timeout=300)
        try:
            adoc = json.loads(audit.stdout)
            rec["audit_ok"] = bool(adoc.get("ok"))
            rec["audit_artifact_count"] = len(adoc.get("artifacts", []))
            rec["source_scan_findings"] = len(adoc.get("source_scan_findings", []))
            art.write_text(json.dumps(adoc, indent=2, sort_keys=True) + "\n")
        except Exception as exc:  # noqa: BLE001
            rec["audit_ok"] = False
            rec["audit_error"] = "%s: %s" % (exc, (audit.stderr or audit.stdout)[-300:])
        if not rec.get("audit_ok") or rec.get("source_scan_findings", 1) != 0:
            fail("%s: independent audit failed" % name)
        artifacts.append(a1)
        rw = work / ("run-" + name)
        rw.mkdir(parents=True, exist_ok=True)
        for rel, content in case.get("input_files", {}).items():
            (rw / rel).write_text(content, encoding="utf-8")
        renv, _ = clean_env(rw / "env")
        argv = [a1] + list(case.get("args", []))
        try:
            rp = run(argv, cwd=rw, env=renv, timeout=60)
            rec.update({"run_exit": rp.returncode, "expected_exit": case["expected_exit"],
                        "stdout": rp.stdout, "expected_stdout": case["expected_stdout"],
                        "stderr": rp.stderr[:300]})
            rec["run_ok"] = (rp.returncode == case["expected_exit"]
                             and rp.stdout == case["expected_stdout"])
            file_ok = True
            files = {}
            for rel, content in case.get("expected_files", {}).items():
                p = rw / rel
                got = p.read_text(encoding="utf-8", errors="replace") if p.exists() else None
                files[rel] = got
                if got != content:
                    file_ok = False
            rec["files"] = files
            rec["files_ok"] = file_ok
            rec["ok"] = bool(rec.get("audit_ok") and rec["run_ok"] and file_ok
                             and rec.get("deterministic"))
            if not rec["ok"]:
                fail("%s: run/file/audit check failed" % name)
        except subprocess.TimeoutExpired:
            rec.update({"ok": False, "run_ok": False, "reason": "run timeout"})
            fail("%s: run timed out" % name)
        records.append(rec)

    audit_ok = all(r.get("audit_ok") for r in records)
    ok = not failures
    record = {
        "schema": "themis.selfcontained_option_a_results.v1",
        "slice": "S1 runtime substrate (option_a probes); not a compiler, no C1/C2/C3 claim",
        "plan": "selfhost/selfcontained/OPTION-A.md",
        "driver_build": {k: build_doc.get(k) for k in (
            "driver_sha256", "driver_bytes", "emitter_sha256", "source_frontend_sha256",
            "driver_fragment_sha256", "bootstrap_recursion_budget")},
        "ok": ok,
        "failures": failures,
        "audit_ok": audit_ok,
        "cases": records,
        "c1_claim": False,
    }
    if args.write_results:
        (HERE / "OPTION-A-RESULTS.json").write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for rec in records:
        print("%s %s%s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"],
                           "" if rec.get("supported", True) else ""))
    print("option A slice: %s (%d cases, %d failures); audit_ok=%s" % (
        "pass" if ok else "fail", len(records), len(failures), audit_ok))
    print("NOTE: Slice S1 runtime substrate only; no compiler self-compile and no C1/C2/C3 claim.")
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
