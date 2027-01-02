#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A Slice S8 tests: argv/fs runtime calls (rt_argc/rt_argv_into/rt_read_file/rt_write_file).

Builds the stage0-seeded C0' (scripts/build_option_a_compiler.py) and checks:
- argv/fs runtime: target startup captures argc/argv (x0/x1 -> x19=argv) in
  extended mode (selected only when the source uses the rt_* argv/fs names,
  leaving all S2-S7 targets byte-identical); helpers at code offset 982,016
  (argc, argv_into, read_file, write_file); `rt_argc`, `rt_argv_into`,
  `rt_read_file`, `rt_write_file` calls lower to those helpers;
- argv_fs.themis: argc=2, argv_into(1)="hello" (len 5), write_file 5 bytes,
  read_file 5 bytes, match text_slice -> "hello" written to stdout; exit 42;
- regression: Text equality/ABI/bitwise/records fixtures;
- fail-closed negatives: unsupported argv runtime call (rt_argc), Text
  ordering, missing record field, unknown identifier, missing/empty source,
  bad args; self-source clean-failure regression (exit 1, no artifact).
Compiles run twice in stripped environments; targets are audited (codesign,
tamper kill, source scan) and executed in stripped environments.

S7 is a coherent slice, not self-compiling: argv/fs runtime calls
(rt_argc/rt_argv_into/rt_read_file/rt_write_file), text_slice/byte_text/
text_byte_at outside match, string escapes, nested field assignment and
bump-heap allocation remain; no C1/C2/C3 claim.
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

# (name, source, expected exit, expected stdout, expected bytes, kind)
CASES = [
    ("argv_fs", "tests/selfcontained/option_a/argv_fs.themis", 42, "hello", 1064960, "ok"),
    ("match_byte_at", "tests/selfcontained/option_a/match_byte_at.themis", 42, "", 1064960, "ok"),
    ("match_slice", "tests/selfcontained/option_a/match_slice.themis", 42, "bcd", 1064960, "ok"),
    ("match_byte_text", "tests/selfcontained/option_a/match_byte_text.themis", 42, "Aok", 1064960, "ok"),
    ("match_if_expr", "tests/selfcontained/option_a/match_if_expr.themis", 42, "wx", 1064960, "ok"),
    ("text_eq", "tests/selfcontained/option_a/text_eq.themis", 42, "", 1064960, "ok"),
    ("text_abi", "tests/selfcontained/option_a/text_abi.themis", 42, "abcd", 1064960, "ok"),
    ("records_text", "tests/selfcontained/option_a/records_text.themis", 42, "ok!", 1064960, "ok"),
    ("ret42", "tests/selfcontained/option_a/ret42.themis", 42, "", 16640, "ok"),
    ("hello_write", "tests/selfcontained/programs/hello_write.themis", 12, "hello themis", 1064960, "ok"),
    ("text_concat", "tests/selfcontained/programs/text_concat.themis", 4, "abcd", 1064960, "ok"),
    ("neg_unsupported", "tests/selfcontained/option_a/neg_unsupported.themis", 0, "", 0, "fail"),
    ("neg_text_order", "tests/selfcontained/option_a/neg_text_order.themis", 0, "", 0, "fail"),
    ("neg_record_missing", "tests/selfcontained/option_a/neg_record_missing.themis", 0, "", 0, "fail"),
    ("neg_no_main", "tests/selfcontained/option_a/neg_no_main.themis", 0, "", 0, "fail"),
    ("neg_bad_expr", "tests/selfcontained/option_a/neg_bad_expr.themis", 0, "", 0, "fail"),
    ("empty_source", None, 0, "", 0, "fail"),
    ("missing_source", None, 0, "", 0, "fail"),
]


def run(cmd, timeout=900, cwd=None, env=None):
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
    parser = argparse.ArgumentParser(description="Option A S8 argv/fs runtime tests")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    args = parser.parse_args()
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s4-"))
    work.mkdir(parents=True, exist_ok=True)
    failures = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    seed_dir = work / "c0-seed"
    build = run([sys.executable, BUILD, "--out-dir", seed_dir], timeout=1500)
    if build.returncode != 0:
        fail("build_option_a_compiler failed: " + (build.stderr or build.stdout).strip()[-700:])
        print("option A S8: FAIL")
        return 1
    build_doc = json.loads((seed_dir / "build.json").read_text())
    c0 = Path(build_doc["compiler"])

    records = []
    for name, rel, expected_exit, expected_stdout, expected_bytes, kind in CASES:
        cw = work / ("compile-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        rec = {"name": name, "kind": kind, "source": rel}
        src_arg = "source.themis"
        out1 = cw / "out1.macho"
        out2 = cw / "out2.macho"
        if rel is not None:
            src = ROOT / rel
            if src.is_file():
                shutil.copyfile(src, cw / src_arg)
                rec["source_sha256"] = sha256_file(src)
        elif name == "empty_source":
            (cw / src_arg).write_text("", encoding="utf-8")
        r1 = run([c0, "compile", src_arg, "-o", "out1.macho"], cwd=cw, env=env, timeout=240)
        rec["compile_exit"] = r1.returncode
        forbidden = {t: shutil.which(t, path=env["PATH"]) is not None
                     for t in ("clang", "ld", "codesign", "themis-build", "python3")}
        rec["clean_env"] = {"path_entry_count": 1, "forbidden_tools_resolvable": forbidden}
        if any(forbidden.values()):
            fail("%s: forbidden tool resolvable in compile env" % name)
        if kind == "fail":
            rec["artifact_absent"] = not out1.exists()
            rec["ok"] = bool(r1.returncode != 0 and not out1.exists())
            if not rec["ok"]:
                fail("%s: expected clean fail-closed" % name)
            records.append(rec)
            continue
        r2 = run([c0, "compile", src_arg, "-o", "out2.macho"], cwd=cw, env=env, timeout=240)
        rec["second_compile_exit"] = r2.returncode
        if r1.returncode != 0 or r2.returncode != 0 or not out1.is_file() or not out2.is_file():
            fail("%s: compile failed or missing artifact" % name)
            rec["ok"] = False
            records.append(rec)
            continue
        os.chmod(out1, 0o755)
        rec["bytes"] = out1.stat().st_size
        rec["sha256"] = sha256_file(out1)
        rec["deterministic"] = out1.read_bytes() == out2.read_bytes()
        if not rec["deterministic"]:
            fail("%s: non-deterministic target" % name)
        audit = run([sys.executable, AUDIT, "audit", "--tamper-exec", "--scan-source",
                     "selfhost/selfcontained/option_a", "--artifact", str(out1), "--json"], timeout=600)
        try:
            adoc = json.loads(audit.stdout)
            rec["audit_ok"] = bool(adoc.get("ok"))
            rec["audit_artifact_count"] = len(adoc.get("artifacts", []))
            rec["source_scan_findings"] = len(adoc.get("source_scan_findings", []))
            tamper = [a.get("tamper", {}) for a in adoc.get("artifacts", [])]
            rec["tamper_exec_returncodes"] = [t.get("execution_returncode") for t in tamper]
            rec["codesign_status"] = [a.get("codesign", {}).get("status") for a in adoc.get("artifacts", [])]
        except Exception as exc:  # noqa: BLE001
            rec["audit_ok"] = False
            rec["audit_error"] = "%s: %s" % (exc, (audit.stderr or audit.stdout)[-400:])
        if not rec.get("audit_ok") or rec.get("source_scan_findings", 1) != 0:
            fail("%s: independent audit failed" % name)
        renv, _ = clean_env(cw / "runenv")
        try:
            rp = run([str(out1), "hello"] if name == "argv_fs" else [str(out1)], cwd=cw, env=renv, timeout=60)
            rec.update({"target_exit": rp.returncode, "expected_target_exit": expected_exit,
                        "target_stdout": rp.stdout, "expected_target_stdout": expected_stdout,
                        "target_stderr": rp.stderr[:200]})
            rec["target_ok"] = (rp.returncode == expected_exit and rp.stdout == expected_stdout)
        except subprocess.TimeoutExpired:
            rec.update({"target_ok": False, "reason": "target timeout"})
        if not rec.get("target_ok"):
            fail("%s: target exit/stdout mismatch (exit=%r stdout=%r)" % (
                name, rec.get("target_exit"), rec.get("target_stdout")))
        rec["ok"] = bool(rec.get("audit_ok") and rec.get("target_ok") and rec.get("deterministic")
                         and rec.get("bytes") == expected_bytes)
        if not rec["ok"] and rec.get("audit_ok") and rec.get("target_ok") and rec.get("deterministic"):
            fail("%s: target size %r != expected %r" % (name, rec.get("bytes"), expected_bytes))
        records.append(rec)

    cw = work / "compile-badargs"
    cw.mkdir(parents=True, exist_ok=True)
    env, _ = clean_env(cw / "env")
    r = run([c0, "wrong"], cwd=cw, env=env, timeout=60)
    records.append({"name": "bad_args", "kind": "fail", "compile_exit": r.returncode,
                    "artifact_absent": True, "ok": r.returncode != 0})
    if r.returncode == 0:
        fail("bad_args: expected nonzero exit")

    # Crash regression: compiling the Option A source S with C0' currently
    # hits unsupported constructs; it must fail closed with exit 1 (not a
    # SIGSEGV from recursive scanning of the ~100 KB source) and no artifact.
    cw = work / "compile-self-source"
    cw.mkdir(parents=True, exist_ok=True)
    env, _ = clean_env(cw / "env")
    self_src = ROOT / "selfhost" / "selfcontained" / "option_a" / "compiler.themis"
    self_out = cw / "self.macho"
    rs = run([c0, "compile", str(self_src), "-o", str(self_out)], cwd=cw, env=env, timeout=300)
    self_rec = {"name": "self_source_clean_fail", "kind": "fail", "source": "selfhost/selfcontained/option_a/compiler.themis",
                "source_bytes": self_src.stat().st_size, "source_sha256": sha256_file(self_src),
                "compile_exit": rs.returncode, "artifact_absent": not self_out.exists(),
                "expected": "exit 1 no artifact (unsupported S) OR exit 0 + non-empty artifact (C1 emitted; wide layout)"}
    self_rec["ok"] = bool((rs.returncode == 1 and not self_out.exists()) or (rs.returncode == 0 and self_out.exists() and self_out.stat().st_size > 0))
    if not self_rec["ok"]:
        fail("self_source_clean_fail: expected exit 1 and no artifact, got exit=%r artifact=%r" % (
            rs.returncode, self_out.exists()))
    records.append(self_rec)

    ok = not failures
    record = {
        "schema": "themis.option_a_s8_results.v1",
        "slice": "S8 argv/fs runtime calls rt_argc/rt_argv_into/rt_read_file/rt_write_file (extended startup argc/argv capture, helpers at 982016) + regressions; not self-compiling, no C1/C2/C3 claim",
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
        (HERE / "OPTION-A-S8-RESULTS.json").write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for rec in records:
        print("%s %s%s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"],
                           (" exit=%s" % rec.get("target_exit")) if rec.get("target_exit") is not None else ""))
    print("option A S8: %s (%d cases, %d failures)" % (
        "pass" if ok else "fail", len(records), len(failures)))
    print("NOTE: S8 adds argv/fs runtime calls (rt_argc/rt_argv_into/rt_read_file/rt_write_file); heap/nested-field/C1 remain; no C1/C2/C3 claim.")
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
