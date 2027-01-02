#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A Slice S32 tests: 12-register user function/call ABI (x0-x11).

A-0's user ABI used x0-x7 for arguments. S32 extends it to x0-x11 so functions
with 9-12 total parameters (including a trailing `allocator heap`) and call
sites with 9-12 arguments compile. The 14 rich `selfhost/compiler.themis`
functions with 9-12 parameters and their 67 call sites are the compatibility
target (shape check only; the rich source is still not compiled by A-0).

ABI (A-0 user functions):
- argument k (0-based) is passed in x{k}, k = 0..11; Int/Bool/record pointers
  are 64-bit values loaded from the caller's argument slot; Text arguments are
  the address of the caller's 16-byte Text slot (pointer+length), copied by the
  callee's Text-parameter prefix.
- the callee prologue stores x0..x2 (g_prologue), x3..x5 and, in big mode,
  x6..x7 (g_prologue2); functions with >8 parameters additionally store
  x8..x11 into parameter slots 8..11 (parameter slots are 16 B each, so a
  12-parameter frame is at least 192 B). Functions with <=8 parameters emit no
  extra code and keep their previous target bytes.
- the frame-size scratch register is x9 for <=8-parameter functions (existing
  bytes) and x12 for 9-12-parameter functions, so x9 survives the prologue.
- results stay in x0 (and x1 for the Text length); x9 is the body scratch and
  x12 is unused outside the >8-parameter prologue. x8-x15 are caller-saved in
  this A-0 convention; a function table entry encodes count*16 + param_count
  with the count in the low 4 bits, so 12 fits unchanged.
- a header with >12 parameters is rejected at prescan, and a call with >12
  arguments (or a mismatched count) is rejected by g_args: both exit 1 with no
  artifact.

This runner builds C0' (scripts/build_option_a_compiler.py) and checks:
- positives: `args12.themis` (12-parameter Int check with per-position
  expected values, weighted arithmetic sum, nested 12-argument call,
  12-argument recursion, Int/Bool/Text/record mix, rich-shape c8..c11 Text
  concat functions with 9-12 total parameters, Text in x11), `args9.themis`
  (9 Int parameters, big mode selected by maxparams > 6 alone) and
  `args8.themis` (8-parameter boundary, unchanged pre-S32 bytes/exit): compile
  twice (byte-deterministic), Tier A0 audit + source scan, clean-env run, exact
  bytes/SHA-256/exit/stdout.
- negatives: `neg_args13.themis` (13 parameters), `neg_call13.themis`
  (12-parameter callee called with 13 arguments), generated uncalled
  13-parameter function (prescan cap, independent of any call) and generated
  11-argument call to a 12-parameter callee (count mismatch); each must exit 1
  with no artifact.
- pre-S32 byte identity for existing targets (5 narrow pins from S31 plus the
  S31 big-mode positives and the S4/S31 8-argument target pin): ret42
  `d1ef766a...`, hello_write `0b9da892...`, argv_fs `695a235c...`, text_concat
  `23c75066...`, call_record_arg `60fc232b...`, string_escapes `948db529...`,
  backslash_literal `4f4e1685...`, unicode_escapes `feca7e5f...`, args8
  `cd2cf1bb...`.
- rich-source shape check: the 14 `selfhost/compiler.themis` functions with
  9-12 total parameters and their 67 call sites are unchanged (read-only
  static count; no rich-source compilation claim).
This runner does not compile S; the C1=C2=C3 fixed point, guarded RSS, the real
option-a chain and the pre-S32 C0' cross-check are validated separately (see
OPTION-A.md section 35 and OPTION-A-S32-GUARDED-RESULTS.json).
Candidate/experimental subset only; release_evidence remains false.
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
HERE = Path(__file__).resolve().parent
BUILD = ROOT / "scripts" / "build_option_a_compiler.py"
AUDIT = ROOT / "scripts" / "audit-selfcontained.py"

# Pre-S32 target byte pins (recorded by S4/S31 before the 12-register ABI).
NARROW = [
    ("ret42", "tests/selfcontained/option_a/ret42.themis", 16640,
     "d1ef766ab2c0c9aa69d24a76e6d49242952d9dc5c14e286c050ebd8cd9e14423"),
    ("hello_write", "tests/selfcontained/programs/hello_write.themis", 1064960,
     "0b9da89265ad0be9ceb3edc0ddf6a5491b9f7aca1db24fb1ce048d3243f7cb6e"),
    ("argv_fs", "tests/selfcontained/option_a/argv_fs.themis", 1064960,
     "695a235c02efd713dfd1a0e759a61b4ba30b0ebdddf1e17e9f6f255485d875f1"),
    ("text_concat", "tests/selfcontained/programs/text_concat.themis", 1064960,
     "23c750662a44724f39a5c97ef606f27acfaf4c9d9a0115405d912fe31cee519e"),
    ("call_record_arg", "tests/selfcontained/option_a/call_record_arg.themis", 1064960,
     "60fc232bc978452dcc16fc781f556aa35eb54c8d5264b2224d432a1bbbc91a83"),
]
BIG_EXISTING = [
    ("string_escapes", "tests/selfcontained/option_a/string_escapes.themis", 1064960,
     "948db5293fe01eb7d12c10cdb9bade76f940db0ebef94a38268a666f5c5570f7"),
    ("backslash_literal", "tests/selfcontained/option_a/backslash_literal.themis", 1064960,
     "4f4e1685d96418535720a832304a663791def5f809f9d90a2e5e69449aa861ea"),
    ("unicode_escapes", "tests/selfcontained/option_a/unicode_escapes.themis", 1064960,
     "feca7e5fb54a1983bb9f6946026419e7705cf5e2432c48981719d81843838db4"),
]

# (name, source, bytes, sha256, exit, stdout bytes)
POSITIVES = [
    ("args12", "tests/selfcontained/option_a/args12.themis", 1064960,
     "55051662948dbf1a1f76ab9d261601aa7df098c4b4794bf215769dec91b59acc", 42,
     b"ABCDEFGHIJK"),
    ("args9", "tests/selfcontained/option_a/args9.themis", 1064960,
     "2d8f3d862375051008e7e08fcf3cc75a26a1f260950469144aeca21a1518f626", 42,
     b""),
    ("args8", "tests/selfcontained/option_a/args8.themis", 1064960,
     "cd2cf1bb3b22a39a3b4fcd10d6af6e7f889597a9204163b4832891907e9dd2de", 36,
     b""),
]

# Checked-in fail-closed negatives.
CHECKED_NEGATIVES = [
    ("neg_args13", "tests/selfcontained/option_a/neg_args13.themis",
     "13-parameter function (and 13-argument call) exceeds the 12-register ABI"),
    ("neg_call13", "tests/selfcontained/option_a/neg_call13.themis",
     "12-parameter callee called with 13 arguments"),
]

NEG_UNCALLED_13 = """module m id "option_a.neg_gen" generation 1 aliasing tree_borrows do
  fn too_many (a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int, h: Int, i: Int, j: Int, k: Int, l: Int, m: Int) -> Int effects none do
    ret a add m
  end
  export version 1 fn themis_main () -> Int effects none do
    ret 42
  end
end
"""
NEG_SHORT_12 = """module m id "option_a.neg_gen" generation 1 aliasing tree_borrows do
  fn twelve (a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int, h: Int, i: Int, j: Int, k: Int, l: Int) -> Int effects none do
    ret a add l
  end
  export version 1 fn themis_main () -> Int effects none do
    ret twelve(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11)
  end
end
"""

RICH_SOURCE = ROOT / "selfhost/compiler.themis"
RICH_FUNCS = {
    "c8": 9, "c9": 10, "c10": 11, "c11": 12,
    "gm_arm": 11, "gm_arm_body": 11, "gm_finish": 9,
    "rebuild_record": 10, "rebuild_record_item": 10,
    "ck7_diag_rich": 11, "ck7_diag_build": 11,
    "ck66_conform_tmethods": 10, "ck66_conform_tmethod": 10,
    "ck66_tunify_fields_typ": 9,
}
RICH_EXPECTED_CALLS = {
    "c8": 8, "c9": 20, "c10": 3, "c11": 8,
    "gm_arm": 3, "gm_arm_body": 1, "gm_finish": 1,
    "rebuild_record": 2, "rebuild_record_item": 1,
    "ck7_diag_rich": 15, "ck7_diag_build": 1,
    "ck66_conform_tmethods": 2, "ck66_conform_tmethod": 1,
    "ck66_tunify_fields_typ": 1,
}


def run(cmd, timeout=900, cwd=None, env=None, binary=False):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd or ROOT), env=env,
                          capture_output=True, text=not binary, timeout=timeout)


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


def rich_shape() -> dict:
    src = RICH_SOURCE.read_text(encoding="utf-8")
    arities = {}
    header_spans = []
    for m in re.finditer(r"^\s*(?:export\s+)?fn\s+(\w+)\s*\(([^)]*)\)\s*->", src, re.M):
        name = m.group(1)
        if name in RICH_FUNCS:
            params = m.group(2).strip()
            arities[name] = len(params.split(",")) if params else 0
            header_spans.append((m.start(), m.end()))

    def in_header(pos: int) -> bool:
        return any(a <= pos < b for a, b in header_spans)

    def arg_count(open_idx: int) -> int:
        i = open_idx + 1
        depth = 1
        count = 0
        nonempty = False
        while i < len(src) and depth > 0:
            ch = src[i]
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
                if depth == 0:
                    if nonempty:
                        count += 1
                    break
            elif ch == "," and depth == 1:
                count += 1
                nonempty = False
            elif ch == '"':
                i += 1
                while i < len(src) and src[i] != '"':
                    if src[i] == "\\":
                        i += 1
                    i += 1
                nonempty = True
            elif not ch.isspace():
                nonempty = True
            i += 1
        return count

    calls = {}
    call_args = {}
    bad_args = []
    for name in RICH_FUNCS:
        count = 0
        for m in re.finditer(r"(?<![A-Za-z0-9_])" + re.escape(name) + r"\s*\(", src):
            if in_header(m.start()):
                continue
            count += 1
            ac = arg_count(m.end() - 1)
            call_args[str(ac)] = call_args.get(str(ac), 0) + 1
            if not (9 <= ac <= 12):
                bad_args.append({"function": name, "args": ac,
                                 "line": src.count("\n", 0, m.start()) + 1})
        calls[name] = count
    return {
        "source": "selfhost/compiler.themis",
        "source_sha256": sha256_file(RICH_SOURCE),
        "expected_arities": RICH_FUNCS,
        "observed_arities": arities,
        "expected_call_sites": RICH_EXPECTED_CALLS,
        "observed_call_sites": calls,
        "functions_9_12": len(arities),
        "call_sites_total": sum(calls.values()),
        "arity_distribution": {
            str(a): sum(1 for v in arities.values() if v == a)
            for a in sorted(set(arities.values()))
        },
        "call_arg_distribution": dict(sorted(call_args.items(), key=lambda kv: int(kv[0]))),
        "bad_call_args": bad_args,
        "note": "Read-only static shape check of the compatibility target; the rich source is not compiled by A-0/S32.",
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S32 12-register user ABI tests")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--results-file", default="OPTION-A-S32-RESULTS.json",
                        help="results file under tests/selfcontained when --write-results is given")
    parser.add_argument("--c0", help="Use an existing C0' binary instead of rebuilding")
    args = parser.parse_args()
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s32-"))
    work.mkdir(parents=True, exist_ok=True)
    failures = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    if args.c0:
        c0 = Path(args.c0)
        src = ROOT / "selfhost/selfcontained/option_a/compiler.themis"
        build_doc = {
            "compiler": str(c0),
            "compiler_sha256": sha256_file(c0),
            "compiler_bytes": c0.stat().st_size,
            "source_sha256": sha256_file(src),
            "source_bytes": src.stat().st_size,
            "seed_bindings_sha256": sha256_file(ROOT / "selfhost/selfcontained/option_a/seed_bindings.json"),
            "seed_runtime_c_sha256": sha256_file(ROOT / "selfhost/selfcontained/option_a/seed_runtime.c"),
            "seed_runtime_asm_sha256": sha256_file(ROOT / "selfhost/selfcontained/option_a/seed_runtime.s"),
            "entry_asm_sha256": sha256_file(ROOT / "selfhost/backend/driver_entry.s"),
            "bootstrap_recursion_budget": 4000000,
        }
    else:
        seed_dir = work / "c0-seed"
        build = run([sys.executable, BUILD, "--out-dir", seed_dir], timeout=1500)
        if build.returncode != 0:
            fail("build_option_a_compiler failed: " + (build.stderr or build.stdout).strip()[-700:])
            print("option A S32: FAIL")
            return 1
        build_doc = json.loads((seed_dir / "build.json").read_text())
        c0 = Path(build_doc["compiler"])

    records = []

    # 1. Positive 9/12-argument fixtures: compile x2, audit, clean-env run.
    for name, rel, expected_bytes, expected_sha, expected_exit, expected_stdout in POSITIVES:
        cw = work / ("compile-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        src = ROOT / rel
        shutil.copyfile(src, cw / "source.themis")
        r1 = run([c0, "compile", "source.themis", "-o", "out1.macho"], cwd=cw, env=env, timeout=240)
        r2 = run([c0, "compile", "source.themis", "-o", "out2.macho"], cwd=cw, env=env, timeout=240)
        rec = {"name": name, "kind": "positive_12reg_abi", "source": rel,
               "source_sha256": sha256_file(src), "compile_exit": r1.returncode,
               "second_compile_exit": r2.returncode}
        out1, out2 = cw / "out1.macho", cw / "out2.macho"
        if r1.returncode != 0 or r2.returncode != 0 or not out1.is_file() or not out2.is_file():
            fail("%s: compile failed or missing artifact" % name)
            rec["ok"] = False
            records.append(rec)
            continue
        os.chmod(out1, 0o755)
        rec.update({"bytes": out1.stat().st_size, "sha256": sha256_file(out1),
                    "expected_bytes": expected_bytes, "expected_sha256": expected_sha,
                    "deterministic": out1.read_bytes() == out2.read_bytes()})
        audit = run([sys.executable, AUDIT, "audit", "--tamper-exec", "--scan-source",
                     "selfhost/selfcontained/option_a", "--artifact", str(out1), "--json"], timeout=600)
        try:
            adoc = json.loads(audit.stdout)
            arts = adoc.get("artifacts", [])
            rec["audit_ok"] = bool(adoc.get("ok"))
            rec["source_scan_ok"] = bool(adoc.get("source_scan", {}).get("ok"))
            rec["source_scan_findings"] = len(adoc.get("source_scan", {}).get("findings", []))
            rec["codesign_status"] = [a.get("codesign", {}).get("status") for a in arts]
            rec["tamper_status"] = [a.get("tamper", {}).get("status") for a in arts]
            rec["tamper_exec_returncodes"] = [a.get("tamper", {}).get("execution_returncode") for a in arts]
            rec["artifact_dylibs"] = [a.get("facts", {}).get("dylibs") for a in arts]
            rec["artifact_undefined_symbols"] = [a.get("facts", {}).get("undefined_symbols") for a in arts]
        except Exception as exc:  # noqa: BLE001
            rec["audit_ok"] = False
            rec["audit_error"] = "%s: %s" % (exc, (audit.stderr or audit.stdout)[-400:])
        renv, _ = clean_env(cw / "runenv")
        rp = run([str(out1)], cwd=cw, env=renv, timeout=60, binary=True)
        rec.update({"target_exit": rp.returncode, "expected_target_exit": expected_exit,
                    "target_stdout_hex": rp.stdout.hex(),
                    "expected_target_stdout_hex": expected_stdout.hex()})
        rec["target_ok"] = (rp.returncode == expected_exit and rp.stdout == expected_stdout)
        rec["ok"] = bool(rec.get("audit_ok") and rec.get("source_scan_ok")
                         and rec.get("source_scan_findings", 1) == 0
                         and rec.get("target_ok") and rec.get("deterministic")
                         and rec.get("bytes") == expected_bytes and rec.get("sha256") == expected_sha)
        if not rec["ok"]:
            fail("%s: audit/target/hash mismatch: exit=%r stdout=%r sha=%r bytes=%r" % (
                name, rp.returncode, rp.stdout, rec.get("sha256"), rec.get("bytes")))
        records.append(rec)

    # 2. Checked-in fail-closed negatives.
    for name, rel, desc in CHECKED_NEGATIVES:
        cw = work / ("compile-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        neg_src = ROOT / rel
        neg_out = cw / "out.macho"
        rn = run([c0, "compile", str(neg_src), "-o", str(neg_out)], cwd=cw, env=env, timeout=120)
        rec = {"name": name, "kind": "negative_fail_closed", "description": desc,
               "source": rel, "source_sha256": sha256_file(neg_src),
               "compile_exit": rn.returncode, "artifact_absent": not neg_out.exists(),
               "ok": bool(rn.returncode == 1 and not neg_out.exists())}
        if not rec["ok"]:
            fail("%s: expected exit 1 and no artifact, got exit=%r artifact=%r" % (
                name, rn.returncode, neg_out.exists()))
        records.append(rec)

    # 3. Generated fail-closed negatives (13 params uncalled; 11-arg short call).
    for name, text, desc in (
        ("neg_generated_uncalled_13params", NEG_UNCALLED_13,
         "13-parameter function that is never called: prescan must reject the header"),
        ("neg_generated_short_call_11args", NEG_SHORT_12,
         "12-parameter callee called with only 11 arguments: count mismatch"),
    ):
        cw = work / ("compile-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        src = cw / "source.themis"
        out = cw / "out.macho"
        src.write_text(text, encoding="utf-8")
        rr = run([c0, "compile", "source.themis", "-o", "out.macho"], cwd=cw, env=env, timeout=120)
        rec = {"name": name, "kind": "negative_fail_closed", "description": desc,
               "source_sha256": sha256_file(src), "compile_exit": rr.returncode,
               "artifact_absent": not out.exists(),
               "ok": bool(rr.returncode == 1 and not out.exists())}
        if not rec["ok"]:
            fail("%s: expected exit 1 and no artifact, got exit=%r artifact=%r (%s)" % (
                name, rr.returncode, out.exists(), desc))
        records.append(rec)

    # 4. Pre-S32 target byte identity (<=8 parameters/arguments).
    for name, rel, expected_bytes, expected_sha in NARROW + BIG_EXISTING:
        cw = work / ("pin-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        out = cw / "out.macho"
        rr = run([c0, "compile", str(ROOT / rel), "-o", str(out)], cwd=cw, env=env, timeout=240)
        rec = {"name": name, "kind": "pre_s32_byte_identity", "source": rel,
               "compile_exit": rr.returncode, "ok": False}
        if rr.returncode == 0 and out.is_file():
            rec.update({"bytes": out.stat().st_size, "sha256": sha256_file(out),
                        "expected_bytes": expected_bytes, "expected_sha256": expected_sha})
            rec["ok"] = bool(rec["bytes"] == expected_bytes and rec["sha256"] == expected_sha)
        if not rec["ok"]:
            fail("%s: pre-S32 target bytes changed (got %r/%r)" % (
                name, rec.get("bytes"), rec.get("sha256")))
        records.append(rec)

    # 5. Rich-source compatibility target shape (static, read-only).
    shape = rich_shape()
    shape_ok = bool(
        shape["observed_arities"] == RICH_FUNCS
        and shape["observed_call_sites"] == RICH_EXPECTED_CALLS
        and shape["functions_9_12"] == 14
        and shape["call_sites_total"] == 67
        and not shape["bad_call_args"]
        and shape["call_arg_distribution"] == {"9": 10, "10": 26, "11": 23, "12": 8}
        and shape["arity_distribution"] == {"9": 3, "10": 5, "11": 5, "12": 1}
    )
    shape["ok"] = shape_ok
    if not shape_ok:
        fail("rich-source shape changed: %r / %r" % (shape["observed_arities"], shape["observed_call_sites"]))
    records.append({
        "name": "rich_source_shape",
        "kind": "compatibility_target_shape",
        "ok": shape_ok,
        "observed_arities": shape["observed_arities"],
        "observed_call_sites": shape["observed_call_sites"],
        "functions_9_12": shape["functions_9_12"],
        "call_sites_total": shape["call_sites_total"],
        "arity_distribution": shape["arity_distribution"],
        "call_arg_distribution": shape["call_arg_distribution"],
        "bad_call_args": shape["bad_call_args"],
    })

    ok = not failures
    record = {
        "schema": "themis.option_a_s32_results.v1",
        "slice": "S32 12-register user function/call ABI (x0-x11), x9-safe prologue scratch, >12 fail-closed; fixtures args12/args9/args8 and rich-shape static compatibility check; candidate/experimental subset only",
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
        "abi": {
            "argument_registers": ["x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7",
                                   "x8", "x9", "x10", "x11"],
            "max_user_parameters": 12,
            "max_big_mode_parameters_before": 8,
            "max_narrow_mode_parameters": 6,
            "parameter_slot_bytes": 16,
            "frame": "g_frame(nval, big) = max(nval*16, 128 big / 96 narrow) rounded to 16; slots 0..nval-1",
            "prologue_stores": {
                "x0_x2": "g_prologue (str x0..x2, [sp,#0..#32])",
                "x3_x5": "g_prologue2 always; x6_x7 additionally when big",
                "x8_x11": "only when declared parameter count > 8 (extra prefix before Text-parameter copies)",
            },
            "frame_size_scratch": {"nparams<=8": "x9 (unchanged)", "nparams>8": "x12"},
            "text_arguments": "x{k} holds the address of the caller's 16-byte Text slot; callee Text-parameter prefix copies ptr/len into its own slot k via x9 scratch",
            "results": {"Int/Bool/record": "x0", "Text": "x0 pointer, x1 length"},
            "caller_saved": ["x8", "x9", "x10", "x11", "x12"],
            "body_scratch": "x9 (existing); x12 only in the >8-parameter prologue",
            "function_table": "entry = count*16 + param_count; low 4 bits hold 0..12",
            "fail_closed": "header param_count > 12 rejected at g_prescan_hdr; call args > 12 (or count mismatch) rejected by g_args",
        },
        "ok": ok,
        "failures": failures,
        "cases": records,
        "rich_source_shape": shape,
        "c1_claim": False,
        "notes": "S32 changes are conditional: functions with <=8 parameters emit no extra stores and use the old x9 prologue scratch (pre-S32 target bytes preserved; the S32 validation report records a 41/41 byte-identical comparison against the pre-S32 C0' 3ae1d5f5...). args12/args9 fail closed on the pre-S32 C0' and compile with the S32 C0'. The C1=C2=C3 fixed point, guarded RSS, Tier A0 audit of C1/C2/C3, the real option-a chain and the pre-S32-C0' -> C1 cross-check are validated separately (OPTION-A.md section 35, OPTION-A-S32-GUARDED-RESULTS.json). Candidate/experimental subset only; release_evidence remains false; R7/R8 pending.",
    }
    if args.write_results:
        (HERE / args.results_file).write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for rec in records:
        print("%s %s%s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"],
                           (" exit=%s" % rec.get("target_exit") if rec.get("target_exit") is not None else "")))
    print("option A S32: %s (%d cases, %d failures)" % (
        "pass" if ok else "fail", len(records), len(failures)))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
