#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A Slice S35 tests: 641..900 wide tier (maxf 900, hbase 14,745,616).

S35 implements the 641..900 function wide tier on top of S33a's derived wide
geometry and the S33b 513..640 tier. It targets the rich
selfhost/compiler.themis scale: that source declares 860 functions (the 860
probe below has the same declaration count, but it is a synthetic probe, not
the rich compiler). The rich compiler itself is still NOT compiled.

Compiler source changes (S stays at 280 functions; existing functions only):
- g_compile_source adds tier900 = widestride and ft.count > 640. 641..900
  functions on the wide path use maxf 900, hbase 16 + 900*16384 = 14,745,616,
  stride 16 KiB; >900 functions fail the `ft.count le maxf` check and emit no
  artifact (exit 1). <=640 tier selection, maxf/hbase and every target byte
  are unchanged.
- emit_image_wide needs no new constants: with code_size = 14,745,616 + 2048
  = 14,747,664 the derived geometry is:
    __TEXT       14,876,672 B (3,632 pages of 4 KiB)
    __text        14,747,664 B (code_size)
    CD            116,323 B (99 + 3,632*32)
    SB            116,343 B (20 + CD)
    sig           131,072 B (round_up_16KiB(SB))
    __LINKEDIT   vmaddr 4,294,967,296 + 14,876,672 = 4,309,843,968,
                 fileoff 14,876,672, vmsize/filesize 131,072
    target       14,876,672 + 131,072 = 15,007,744 B
- g_fn_finish still maps a 4 GiB wide bump reserve (movz x1,#1,lsl#32) only
  for the 280-tier wide target (helper 4,587,536: C1/C2/C3); 512/640/900-tier
  targets keep the 2 GiB reserve (the 900 target's own runtime heap; the
  compiler C1 keeps its 4 GiB compile-time reserve). No reserve change.
- g_find_text is batched 8 positions per call (stack fix, revision 2 of the
  S35 source). g_compile_source's hasrec scans a record-less source for
  "record " across the whole text with g_find_text. The old
  one-position-per-call recursion hit the 8 MiB stack guard on the
  700-function probe (37,689 B) - child signal 11 / SIGSEGV, 21 ms, no
  artifact - while 641's 34,562 B just fit. Batching 8 positions preserves the
  result and cuts the depth 8x. The first S35 attempt compiled 641 at
  982,122,496 B / 8.997 s (target pin 88b71f8b...) and crashed on 700; the
  fixed C1 reproduces 641's 88b71f8b... pin byte-identically.

This runner compiles synthetic probes with 641, 700, 800, 860 and 900 total
functions (four rt_* ext stubs + dummy functions + a themis_main that calls
the two highest-numbered dummy functions, calls rt_argc, writes "s33" through
rt_write and returns 42 on success). Each probe must:
- compile twice by C1, byte-deterministically, to exactly 15,007,744 B;
- keep its recorded target SHA-256 pin;
- pass Tier A0 audit: codesign strict, tampered target killed by the kernel
  (execution return code -9), no dylibs, no undefined symbols, no artifact
  string findings, derived 900-tier __TEXT/__LINKEDIT/CD/SB geometry;
- run standalone from a clean environment with exit 42 and stdout "s33".
A 901-function source must fail closed: compiler exit 1, no artifact (count
guard before codegen, ~32 KB RSS). It is only a count-guard check.

Pin discovery: run once with `--discover-pins` (one guarded compile per probe,
still under the full host preflight/stop protocol) to record the new target
pins, then record them in EXPECTED_PROBE_PINS; the evidence run checks them.
The evidence run is run_option_a_s35_test.py --compiler <S35 C1> --write-results.

Memory protocol (owner-directed after the S33 incident; S33b tightening):
- heavy compiles run strictly serially, one C1 compile at a time, no
  background jobs;
- before EVERY heavy compile the host preflight must pass: memory_pressure
  free >= 55%, swap used <= 2000 MB, load average (1 min) <= 4.0, and
  available memory >= limit + max(512 MiB, limit/4); otherwise the runner
  refuses and exits 2 without invoking the compiler;
- every compile goes through themis-run --memory-preflight refuse
  --memory-metric rss --memory-limit 2048MiB --resource-report (the expected
  900-tier compile RSS is about 1.0-1.25 GB); free%, swap, load and available
  bytes are recorded before and after each compile;
- the runner stops immediately (exit 2, no retry) on a child signal, a
  watchdog trigger, a wrapper host-memory refusal (exit 73), free% < 35, or
  swap used > 2400 MB. Never use C0' for these >640 probes: C1 only.

Candidate/experimental subset only; release_evidence remains false; R7/R8
remain pending; the rich selfhost/compiler.themis is not compiled.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run_option_a_s33_test as s33  # noqa: E402
import run_option_a_s34_test as s34  # noqa: E402

ROOT = s33.ROOT
BUILD = s33.BUILD
AUDIT = s33.AUDIT
THEMIS_RUN = s33.THEMIS_RUN
SOURCE = s33.SOURCE
RICH_COMPILER = ROOT / "selfhost" / "compiler.themis"

PROBES = [641, 700, 800, 860, 900]
NEGATIVES = [901]
RICH_DECLARATIONS = 860

EXPECTED_900 = {
    "text_size": 14876672,
    "pages": 3632,
    "cdlen": 116323,
    "sblen": 116343,
    "sig_size": 131072,
    "target_bytes": 15007744,
    "linkedit_vmaddr": 4294967296 + 14876672,
    "linkedit_fileoff": 14876672,
    "text_section_size": 14747664,
}
EXPECTED_TARGET_BYTES = EXPECTED_900["target_bytes"]

# Recorded 900-tier probe pins (from OPTION-A-S35-PIN-DISCOVERY.json, compiled
# by the fixed S35 C1 sha 9986f240...; the evidence run asserts them and
# compiles each probe twice byte-identically). 641's pin 88b71f8b... was also
# produced by the pre-fix revision-1 C1, confirming the g_find_text batch fix
# is output-preserving.
EXPECTED_PROBE_PINS = {
    641: "88b71f8b25ee89ed32a35badc5bf1069c4a767ac51df898295f2fd1a1323e84c",
    700: "81cdd8937e4175cd6989a3e59d6c6c73a0ee6996d8645ac706e4cfaa470ab550",
    800: "efa176fb15ff9c90f8baa41944d08d441bb7a94b37acf1bfa3bfbf80c0932d2e",
    860: "39f5c580c203b9d461b09c2fdc9d365eef28b5ba31b212e06d4283aa4ceed0d4",
    900: "6a1383ed19b866c7c6c5b2e753e970c007f1031be4d902492d2af1bb0f5eb170",
}

# Host preflight thresholds (same as S33b/S34).
DEFAULT_FREE_MIN = s33.DEFAULT_FREE_MIN
DEFAULT_SWAP_MAX_MB = s33.DEFAULT_SWAP_MAX_MB
DEFAULT_LOAD_MAX = s33.DEFAULT_LOAD_MAX

# 900-tier compile memory estimate from S34 (not a claim): SHA records
# ~257 MB + g_pages hash-string concatenation ~211 MB + codegen/emission
# ~0.6-0.7 GB => ~1.0-1.25 GB total, under the 2048 MiB cap and the 2 GiB
# wide bump reserve of a 641-900 tier target.
MEMORY_ESTIMATE = {
    "expected_peak_rss_bytes_min": 1000000000,
    "expected_peak_rss_bytes_max": 1250000000,
    "sha_records_bytes_at_900": 256855040,
    "g_pages_concat_bytes_at_900": 211120896,
    "codegen_emission_estimate": "0.6-0.7 GB (extrapolated from 640's ~465 MB measured residual)",
    "source": "selfhost/selfcontained/OPTION-A.md section 38 (S34 641-900 memory plan)",
}


def tier_of(n: int) -> int:
    if n > 640:
        return 900
    if n > 512:
        return 640
    if n > 280:
        return 512
    return 280


def geometry_formulas() -> dict:
    """Check the derived wide geometry reproduces all recorded tier constants."""
    def round_up(n: int, m: int) -> int:
        return ((n + m - 1) // m) * m

    def geom(hbase: int) -> dict:
        code_size = hbase + 2048  # helper base + 1024 first block + 1024 ext block
        text_size = round_up(1024 + code_size + 65536, 65536)
        pages = text_size // 4096
        cdlen = 99 + pages * 32
        sblen = 20 + cdlen
        sig_size = round_up(sblen, 16384)
        return {
            "code_size": code_size, "text_size": text_size, "pages": pages,
            "cdlen": cdlen, "sblen": sblen, "sig_size": sig_size,
            "target_bytes": text_size + sig_size,
            "linkedit_vmaddr": 4294967296 + text_size,
            "linkedit_fileoff": text_size,
            "text_section_size": code_size,
        }

    tiers = {
        "280": (geom(4587536), s33.EXPECTED_280),
        "512": (geom(8388624), s33.EXPECTED_512),
        "640": (geom(10485776), s33.EXPECTED_640),
        "900": (geom(14745616), EXPECTED_900),
    }
    out = {}
    ok_all = True
    for name, (got, expected) in tiers.items():
        tier_ok = all(got[k] == v for k, v in expected.items())
        ok_all = ok_all and tier_ok
        out[name] = {"computed": got, "expected": expected, "ok": tier_ok}
    return {
        "formula": "text_size=round_up_64KiB(1024+code_size+65536); code_size=hbase+2048; pages=text_size/4096; cdlen=99+pages*32; sblen=20+cdlen; sig_size=round_up_16KiB(sblen); target=text_size+sig_size",
        "tiers": out,
        "ok": bool(ok_all),
    }


def source_shape() -> dict:
    """Static read-only shape check of the S35 compiler source and rich source."""
    src = SOURCE.read_text(encoding="utf-8")
    fn_count = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", src))
    lines = src.count("\n") + (0 if src.endswith("\n") else 1)
    markers = {tok: (tok in src) for tok in (
        "let tier900: Bool = widestride and (ft.count gt 640)",
        "let maxf: Int = if tier900 then 900 else if tier640 then 640 else if tier512 then 512 else if widestride then 280 else if big then 478 else 14",
        "let hbase: Int = if tier900 then 14745616 else if tier640 then 10485776 else if tier512 then 8388624 else if widestride then 4587536 else 980992",
        "let resv: Int = if s.helper eq 4587536 then 3535798305 else 3534749697",
        "let stride: Int = if widestride then 16384 else if big then 2048 else 1024",
        "else g_find_text(t, lit, i add 8)",
        "else if g_eq_range(t, i add 7, lit, 0, m) then i add 7",
        "let text_size: Int = ((1024 add code_size add 65536 add 65535) div 65536) mul 65536",
        "let pages: Int = text_size div 4096",
        "let cdlen: Int = 99 add (pages mul 32)",
        "let sblen: Int = 20 add cdlen",
        "let sig_size: Int = ((sblen add 16383) div 16384) mul 16384",
        "helper eq 4587536",
    )}
    rich_text = RICH_COMPILER.read_text(encoding="utf-8")
    rich_fns = len(re.findall(r"(?m)^[ \t]*(?:export version 1 )?fn ", rich_text))
    rich = {
        "path": "selfhost/compiler.themis",
        "bytes": RICH_COMPILER.stat().st_size,
        "lines": rich_text.count("\n") + (0 if rich_text.endswith("\n") else 1),
        "functions": rich_fns,
        "sha256": s33.sha256_file(RICH_COMPILER),
        "matches_860_probe": rich_fns == RICH_DECLARATIONS,
        "compiled_by_this_slice": False,
    }
    return {
        "source": "selfhost/selfcontained/option_a/compiler.themis",
        "source_sha256": s33.sha256_file(SOURCE),
        "source_bytes": SOURCE.stat().st_size,
        "lines": lines,
        "functions": fn_count,
        "functions_le_280": fn_count <= 280,
        "s35_markers": markers,
        "rich_compiler": rich,
        "note": "S stays at 280 functions: only locals/expressions in the existing g_compile_source were changed (tier900: maxf 900, hbase 14,745,616). g_fn_finish's reserve selection is unchanged (4 GiB only for helper 4,587,536; 900-tier targets keep 2 GiB). The rich selfhost/compiler.themis declares 860 functions and is not compiled here.",
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S35 641..900 wide-tier probes")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--discover-pins", action="store_true",
                        help="compile each 900-tier probe once to record its target pin, then exit; not an evidence run")
    parser.add_argument("--compiler", required=False,
                        help="S35 candidate C1 used to compile the probes (required; never C0' for >640)")
    parser.add_argument("--results-file", default="OPTION-A-S35-RESULTS.json",
                        help="results file under tests/selfcontained when --write-results is given")
    parser.add_argument("--discovery-file", default="OPTION-A-S35-PIN-DISCOVERY.json",
                        help="pin discovery results file under tests/selfcontained when --discover-pins --write-results")
    parser.add_argument("--memory-limit", default="2048MiB",
                        help="themis-run RSS cap for 900-tier probe compiles (default 2048MiB)")
    parser.add_argument("--memory-limit-bytes", type=int, default=2147483648)
    parser.add_argument("--free-min", type=float, default=DEFAULT_FREE_MIN)
    parser.add_argument("--swap-max-mb", type=float, default=DEFAULT_SWAP_MAX_MB)
    parser.add_argument("--load-max", type=float, default=DEFAULT_LOAD_MAX)
    parser.add_argument("--preflight-only", action="store_true",
                        help="Check and print host preflight, then exit (0 pass, 2 refuse); no compile")
    args = parser.parse_args()
    thresholds = {"free_min": args.free_min, "swap_max_mb": args.swap_max_mb,
                  "load_max": args.load_max,
                  "available_min": s33.required_available_bytes(args.memory_limit_bytes)}

    host0 = s33.host_state()
    pre0 = s33.preflight_failures(host0, args.free_min, args.swap_max_mb,
                                  args.load_max, thresholds["available_min"])
    print("HOST PREFLIGHT: %s" % s33.host_line(host0))
    if pre0:
        print("HOST PREFLIGHT: REFUSE (%s)" % "; ".join(pre0), file=sys.stderr)
        return 2
    if args.preflight_only:
        print("HOST PREFLIGHT: PASS")
        return 0
    if not args.compiler:
        print("FAIL --compiler <S35 C1> is required for the 641..900 probes "
              "(C0' is stage0-built and NEVER used for >640 heavy compiles)", file=sys.stderr)
        return 1
    compiler = Path(args.compiler)
    if not compiler.is_file():
        print("FAIL compiler not found: %s" % compiler, file=sys.stderr)
        return 1
    compiler_sha = s33.sha256_file(compiler)
    compiler_bytes = compiler.stat().st_size
    print("compiler: %s (%d B, sha256 %s) [S35 C1]" % (compiler, compiler_bytes, compiler_sha))

    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s35-"))
    work.mkdir(parents=True, exist_ok=True)
    failures = []
    cases = []
    stop_reasons = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    # 1. Static geometry-formula and source-shape checks.
    gf = geometry_formulas()
    cases.append({"name": "wide_geometry_formulas_900", "kind": "static_formula_check", "ok": gf["ok"],
                  "tiers": gf["tiers"]})
    if not gf["ok"]:
        fail("derived geometry formulas do not reproduce expected 280/512/640/900 tier values")
    ss = source_shape()
    ss_ok = bool(ss["functions_le_280"] and all(ss["s35_markers"].values())
                 and ss["rich_compiler"]["matches_860_probe"])
    ss["ok"] = ss_ok
    cases.append({"name": "compiler_source_shape", "kind": "static_source_check", "ok": ss_ok,
                  "source_sha256": ss["source_sha256"], "source_bytes": ss["source_bytes"],
                  "lines": ss["lines"], "functions": ss["functions"],
                  "s35_markers": ss["s35_markers"], "rich_compiler": ss["rich_compiler"]})
    if not ss_ok:
        fail("compiler source shape check failed: %r" % {k: ss[k] for k in (
            "functions", "s35_markers", "rich_compiler")})

    def run_negative(n: int) -> dict:
        cw = work / ("negative-%d" % n)
        cw.mkdir(parents=True, exist_ok=True)
        src = cw / ("probe_%d.themis" % n)
        src.write_text(s33.probe_source(n), encoding="utf-8")
        out = cw / "out.macho"
        rn = s33.run_guarded_compile(compiler, src, out, cap_label=args.memory_limit,
                                     cap_bytes=args.memory_limit_bytes,
                                     report_path=cw / "compile.resources.json",
                                     thresholds=thresholds)
        rec = {"name": "negative_%d" % n, "kind": "negative_fail_closed_above_900",
               "functions": n,
               "description": "%d functions exceed the 900-function wide tier and must fail closed (count-guard check only; exits before codegen)" % n,
               "source_sha256": s33.sha256_file(src), "source_bytes": src.stat().st_size,
               "compile": rn, "ok": False}
        if rn["stop_reasons"]:
            stop_reasons.extend("negative_%d: %s" % (n, s) for s in rn["stop_reasons"])
            rec["stop_reasons"] = rn["stop_reasons"]
            return rec
        if rn.get("aborted"):
            stop_reasons.extend(["negative_%d preflight refused: %s" % (
                n, "; ".join(rn["preflight_failures"]))])
            rec["stop_reasons"] = ["preflight refused"]
            return rec
        rec.update({
            "compile_exit": rn.get("exit_status"),
            "child_exit": rn["child"].get("exit_code"),
            "artifact_absent": not out.exists(),
            "peak_rss_bytes": rn["child"].get("peak_rss_bytes"),
            "wall_s": rn.get("duration_s"),
            "stop_reasons": rn["stop_reasons"],
        })
        rec["ok"] = bool(rn.get("exit_status") == 1 and rn["child"].get("exit_code") == 1
                         and not out.exists())
        if not rec["ok"]:
            fail("negative_%d: expected exit 1 and no artifact, got exit=%r child=%r artifact=%r (%s)" % (
                n, rn.get("exit_status"), rn["child"].get("exit_code"), out.exists(),
                (rn.get("stderr_tail") or "")[-200:]))
        return rec

    def new_probe(n: int, pin: str | None) -> tuple[dict, Path, Path, Path, Path, Path]:
        tier = tier_of(n)
        expected_geom = EXPECTED_900
        cw = work / ("probe-%d" % n)
        cw.mkdir(parents=True, exist_ok=True)
        src = cw / ("probe_%d.themis" % n)
        src.write_text(s33.probe_source(n), encoding="utf-8")
        rec = {"name": "probe_%d" % n, "kind": "positive_900_tier",
               "functions": n, "tier": tier,
               "source_sha256": s33.sha256_file(src), "source_bytes": src.stat().st_size,
               "expected_target_bytes": expected_geom["target_bytes"],
               "expected_target_sha256": pin,
               "expected_exit": 42, "expected_stdout": "s33", "ok": False}
        return rec, cw, src, cw / "out1.macho", cw / "out2.macho", cw

    # 2. Pin discovery mode: one guarded compile per probe, record target bytes /
    # SHA-256, run the negative count guard; not an evidence run and never writes
    # the evidence results file.
    if args.discover_pins:
        discovered = {}
        host_d = s33.host_state()
        for n in PROBES:
            if stop_reasons:
                break
            rec, cw, src, out1, _out2, _cw = new_probe(n, None)
            r1 = s33.run_guarded_compile(compiler, src, out1, cap_label=args.memory_limit,
                                         cap_bytes=args.memory_limit_bytes,
                                         report_path=cw / "discover.resources.json",
                                         thresholds=thresholds)
            if r1["stop_reasons"]:
                stop_reasons.extend("probe_%d discovery: %s" % (n, s) for s in r1["stop_reasons"])
                rec["stop_reasons"] = r1["stop_reasons"]
                cases.append(rec)
                break
            if r1.get("aborted"):
                stop_reasons.extend(["probe_%d discovery preflight refused: %s" % (
                    n, "; ".join(r1["preflight_failures"]))])
                rec["stop_reasons"] = ["preflight refused"]
                cases.append(rec)
                break
            c1_ok = (r1.get("exit_status") == 0 and r1["child"].get("exit_code") == 0
                     and r1.get("artifact_exists"))
            rec.update({
                "discovery_compile": r1,
                "target_bytes": out1.stat().st_size if out1.is_file() else None,
                "target_sha256": s33.sha256_file(out1) if out1.is_file() else None,
                "peak_rss_bytes": r1["child"].get("peak_rss_bytes"),
                "wall_s": r1.get("duration_s"),
            })
            if c1_ok and out1.is_file():
                discovered[str(n)] = {"bytes": rec["target_bytes"], "sha256": rec["target_sha256"]}
            else:
                fail("probe_%d discovery compile failed: rc=%r child=%r artifact=%r stderr=%r" % (
                    n, r1.get("exit_status"), r1["child"].get("exit_code"),
                    out1.is_file(), (r1.get("stderr_tail") or "")[-300:]))
            print("%s probe_%d discovery: bytes=%s sha256=%s rss=%s wall=%ss" % (
                "OK" if rec.get("target_sha256") else "FAIL", n, rec.get("target_bytes"),
                rec.get("target_sha256"), rec.get("peak_rss_bytes"), rec.get("wall_s")))
            cases.append(rec)
        neg_rec = None
        if not stop_reasons:
            neg_rec = run_negative(NEGATIVES[0])
            cases.append(neg_rec)
        host_d_end = s33.host_state()
        rec_out = {
            "schema": "themis.option_a_s35_pin_discovery.v1",
            "purpose": "Pin discovery for the new 641..900 tier probes: one guarded compile per probe under the S35 memory protocol. Not an evidence run; the evidence run is run_option_a_s35_test.py --write-results.",
            "compiler": {"path": "./compiler/C1.macho", "bytes": compiler_bytes,
                         "sha256": compiler_sha, "role": "S35 candidate C1"},
            "memory_protocol": {"cap_label": args.memory_limit, "cap_bytes": args.memory_limit_bytes,
                                "free_min": args.free_min, "swap_max_mb": args.swap_max_mb,
                                "load_max": args.load_max,
                                "available_min_bytes": thresholds["available_min"]},
            "discovered_pins": discovered,
            "host_before": host_d, "host_after": host_d_end,
            "cases": cases, "failures": failures, "stop_reasons": stop_reasons,
            "ok": bool(not failures and not stop_reasons and len(discovered) == len(PROBES)),
        }
        _repl = [(str(work) + "/", "./"), (str(ROOT) + "/", "./"), (str(work), "."), (str(ROOT), ".")]
        if compiler.parent.is_absolute() and str(compiler.parent) not in ("/", ".") and not str(compiler.parent).startswith(str(work)) and not str(compiler.parent).startswith(str(ROOT)):
            _repl.append((str(compiler.parent) + "/", "./compiler/"))
        rec_out = s34.sanitize_paths(rec_out, _repl)
        if args.write_results:
            (HERE / args.discovery_file).write_text(
                json.dumps(rec_out, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print("HOST after discovery: %s" % s33.host_line(host_d_end))
        print("option A S35 pin discovery: %s (%d/%d pins%s)" % (
            "pass" if rec_out["ok"] else "fail", len(discovered), len(PROBES),
            (", stopped: " + "; ".join(stop_reasons)) if stop_reasons else ""))
        if args.work_dir is None and not args.keep_work:
            shutil.rmtree(work, ignore_errors=True)
        if rec_out["ok"]:
            return 0
        return 2 if stop_reasons else 1

    # 3. Positive evidence probes: 641, 700, 800, 860 and 900 functions.
    probe_recs = []
    for n in PROBES:
        if stop_reasons:
            break
        expected_pin = EXPECTED_PROBE_PINS.get(n)
        rec, cw, src, out1, out2, _cw = new_probe(n, expected_pin)
        r1 = s33.run_guarded_compile(compiler, src, out1, cap_label=args.memory_limit,
                                     cap_bytes=args.memory_limit_bytes,
                                     report_path=cw / "compile1.resources.json",
                                     thresholds=thresholds)
        rec["compile1"] = r1
        if r1["stop_reasons"]:
            stop_reasons.extend("probe_%d compile1: %s" % (n, s) for s in r1["stop_reasons"])
            rec["stop_reasons"] = r1["stop_reasons"]
            cases.append(rec)
            break
        if r1.get("aborted"):
            stop_reasons.extend(["probe_%d compile1 preflight refused: %s" % (
                n, "; ".join(r1["preflight_failures"]))])
            rec["stop_reasons"] = ["preflight refused"]
            cases.append(rec)
            break
        r2 = s33.run_guarded_compile(compiler, src, out2, cap_label=args.memory_limit,
                                     cap_bytes=args.memory_limit_bytes,
                                     report_path=cw / "compile2.resources.json",
                                     thresholds=thresholds)
        rec["compile2"] = r2
        if r2["stop_reasons"]:
            stop_reasons.extend("probe_%d compile2: %s" % (n, s) for s in r2["stop_reasons"])
            rec["stop_reasons"] = r2["stop_reasons"]
            cases.append(rec)
            break
        if r2.get("aborted"):
            stop_reasons.extend(["probe_%d compile2 preflight refused: %s" % (
                n, "; ".join(r2["preflight_failures"]))])
            rec["stop_reasons"] = ["preflight refused"]
            cases.append(rec)
            break
        c1_ok = (r1.get("exit_status") == 0 and r1["child"].get("exit_code") == 0
                 and r1.get("artifact_exists") and r2.get("exit_status") == 0
                 and r2["child"].get("exit_code") == 0 and r2.get("artifact_exists"))
        if not c1_ok:
            fail("probe_%d: compile failed (rc1=%r child1=%r artifact1=%r rc2=%r child2=%r artifact2=%r)" % (
                n, r1.get("exit_status"), r1["child"].get("exit_code"), r1.get("artifact_exists"),
                r2.get("exit_status"), r2["child"].get("exit_code"), r2.get("artifact_exists")))
            cases.append(rec)
            continue
        deterministic = out1.read_bytes() == out2.read_bytes()
        rec.update({
            "target_bytes": out1.stat().st_size,
            "target_sha256": s33.sha256_file(out1),
            "deterministic": deterministic,
            "compile1_peak_rss_bytes": r1["child"].get("peak_rss_bytes"),
            "compile1_wall_s": r1.get("duration_s"),
            "compile2_peak_rss_bytes": r2["child"].get("peak_rss_bytes"),
            "compile2_wall_s": r2.get("duration_s"),
            "compile1_peak_minus_cap_bytes": (
                (r1["child"].get("peak_rss_bytes") or 0) - args.memory_limit_bytes),
            "compile1_peak_pct_of_cap": round(
                100.0 * (r1["child"].get("peak_rss_bytes") or 0) / args.memory_limit_bytes, 2),
        })
        audit = s33.audit_target(out1, expected=EXPECTED_900)
        rec["audit"] = audit
        env = s33.clean_env(cw / "runenv")
        os.chmod(out1, 0o755)
        try:
            rp = subprocess.run([str(out1)], cwd=str(cw), env=env, capture_output=True,
                                timeout=60, text=False)
            run_exit, run_stdout, run_stderr = rp.returncode, rp.stdout, rp.stderr
        except subprocess.TimeoutExpired:
            run_exit, run_stdout, run_stderr = None, b"", b"timeout"
        rec.update({"target_exit": run_exit, "target_stdout": run_stdout.decode("latin-1"),
                    "target_stdout_hex": run_stdout.hex(),
                    "target_stderr": run_stderr.decode("latin-1")[-200:]})
        rec["target_ok"] = (run_exit == 42 and run_stdout == b"s33" and not run_stderr)
        rec["pin_ok"] = bool(expected_pin is not None and rec.get("target_sha256") == expected_pin)
        if expected_pin is None:
            fail("probe_%d: no recorded pin in EXPECTED_PROBE_PINS; run --discover-pins first and record it" % n)
        rec["ok"] = bool(c1_ok and deterministic and out1.stat().st_size == EXPECTED_TARGET_BYTES
                         and audit.get("ok") and rec["target_ok"] and rec["pin_ok"])
        if not rec["ok"]:
            fail("probe_%d: deterministic=%r bytes=%r pin_ok=%r audit_ok=%r (details: %r)" % (
                n, deterministic, rec.get("target_bytes"), rec.get("pin_ok"), audit.get("ok"),
                {k: audit.get(k) for k in ("audit_overall_ok", "codesign_status", "tamper_status",
                                           "tamper_exec_returncode", "dylibs", "undefined_symbols",
                                           "artifact_string_findings", "source_scan_findings",
                                           "errors", "geometry_ok", "audit_error")}))
        cases.append(rec)
        probe_recs.append(rec)

    # 4. Fail-closed negative: 901 functions (one above the 900 boundary) must
    # exit 1 with no artifact. Count-guard check only: exits before codegen.
    if not stop_reasons:
        neg_rec = run_negative(NEGATIVES[0])
        cases.append(neg_rec)

    host_end = s33.host_state()
    ok = (not failures) and (not stop_reasons) and all(c.get("ok") for c in cases)
    negative_recs = [c for c in cases if c.get("kind") == "negative_fail_closed_above_900"]
    record = {
        "schema": "themis.option_a_s35_results.v1",
        "slice": "S35 641..900 function wide tier (maxf 900, hbase 14,745,616, stride 16 KiB, derived geometry target 15,007,744 B), probes 641/700/800/860/900 compiled twice by C1 under 2048 MiB + negative 901 count guard; candidate/experimental subset only",
        "plan": "selfhost/selfcontained/OPTION-A.md",
        "compiler": {"path": "./compiler/C1.macho", "bytes": compiler_bytes, "sha256": compiler_sha,
                     "role": "S35 candidate C1 (--compiler; guarded build in OPTION-A-S35-GUARDED-RESULTS.json)"},
        "memory_protocol": {
            "serial": True, "one_heavy_process_at_a_time": True, "background_jobs": False,
            "cap_label": args.memory_limit, "cap_bytes": args.memory_limit_bytes,
            "preflight": {"free_percent_min": args.free_min,
                          "swap_used_mb_max": args.swap_max_mb,
                          "load1_max": args.load_max,
                          "available_min_bytes": thresholds["available_min"],
                          "wrapper_preflight": "themis-run --memory-preflight refuse (RES-E-HOST-MEMORY exit 73 => stop)",
                          "refuse_behavior": "exit 2, no heavy compile invoked"},
            "stop_conditions": {"free_percent_below": s33.STOP_FREE_MIN,
                                "swap_used_mb_above": s33.STOP_SWAP_MAX_MB,
                                "child_signal": "stop", "watchdog_trigger": "stop",
                                "wrapper_host_memory_refusal": "stop", "retry_on_stop": False},
            "note": "Host state (memory_pressure free%, sysctl vm.swapusage used, os.getloadavg 1-min, vm_stat available bytes) is measured before/after every heavy compile. Compiles run through themis-run --memory-preflight refuse --memory-metric rss with the cap above; the explicit-limit wrapper headroom limit + max(512 MiB, limit/4) is pre-checked. Only C1 compiles these >640 probes; C0' is never used for >640 targets. All recorded paths are relative to the repository/work directory.",
        },
        "host_before_suite": host0,
        "host_after_suite": host_end,
        "tier": {
            "name": "641-900 function wide tier",
            "selection": "widestride and ft.count > 640",
            "maxf": 900,
            "hbase": 14745616,
            "stride": 16384,
            "code_size": 14747664,
            "target_bytes": EXPECTED_TARGET_BYTES,
            "target_runtime_reserve": "2 GiB wide bump reserve (g_fn_finish else branch; the 280-tier C1/C2/C3 target keeps the 4 GiB reserve; reserve assignment unchanged)",
            "geometry": EXPECTED_900,
            "fail_closed_above": 900,
        },
        "geometry": {
            "tiers": {"280": s33.EXPECTED_280, "512": s33.EXPECTED_512,
                      "640": s33.EXPECTED_640, "900": EXPECTED_900},
            "formula_check": gf,
        },
        "source_shape": ss,
        "rich_compiler": {
            **ss["rich_compiler"],
            "note": "selfhost/compiler.themis declares 860 functions (860 probe declaration count). It is NOT compiled by this slice: it has no themis_main entry (its exports are check_program/compile_program, not the Option A themis_main ABI), its output sinks are rt_output_append_raw stubs, some rich functions may exceed the 16 KiB per-function wide slot, and unsupported constructs/limit checks remain. Only the synthetic 860-function probe is compiled.",
        },
        "memory_estimate": MEMORY_ESTIMATE,
        "pins": {
            "source": {"bytes": ss["source_bytes"], "sha256": ss["source_sha256"],
                       "functions": ss["functions"], "lines": ss["lines"]},
            "rich_compiler_source": {"bytes": ss["rich_compiler"]["bytes"],
                                     "sha256": ss["rich_compiler"]["sha256"],
                                     "functions": ss["rich_compiler"]["functions"],
                                     "lines": ss["rich_compiler"]["lines"]},
            "compiler_c1": {"bytes": compiler_bytes, "sha256": compiler_sha},
            "probes": {str(c["functions"]): {"bytes": c.get("target_bytes"),
                                             "sha256": c.get("target_sha256"),
                                             "pin_ok": c.get("pin_ok"),
                                             "deterministic": c.get("deterministic"),
                                             "compile1_peak_rss_bytes": c.get("compile1_peak_rss_bytes"),
                                             "compile2_peak_rss_bytes": c.get("compile2_peak_rss_bytes"),
                                             "compile1_wall_s": c.get("compile1_wall_s"),
                                             "compile2_wall_s": c.get("compile2_wall_s")}
                       for c in probe_recs if c.get("target_sha256")},
        },
        "ok": ok,
        "stopped": bool(stop_reasons),
        "stop_reasons": stop_reasons,
        "failures": failures,
        "cases": cases,
        "probe_count": len(probe_recs),
        "negative_count": len(negative_recs),
        "notes": "S35 implements the 641..900 wide tier (maxf 900, hbase 14,745,616, stride 16 KiB, derived target 15,007,744 B) for the rich compiler scale (860 fn declarations) and moves the fail-closed boundary to 901. <=640 tiers and their targets/pins are unchanged (S31/S32 fixtures, S33a 300..512, S33b 513..640, S34 280/512/640 revalidated by their runners). Probes 641/700/800/860/900 are compiled twice by C1 under 2048 MiB, byte-deterministic, Tier A0 audit clean, standalone exit 42 / stdout s33; negative 901 exits 1 with no artifact. The rich selfhost/compiler.themis is still NOT compiled (no themis_main entry/export ABI, rt_output_append_raw output-sink stubs, possible >16 KiB rich function slots, unsupported constructs/limit checks). Candidate/experimental subset only; release_evidence=false; R7/R8 pending. Full S2-S8/S11 loop skipped for host safety.",
    }
    _repl = [(str(work) + "/", "./"), (str(ROOT) + "/", "./"), (str(work), "."), (str(ROOT), ".")]
    if compiler.parent.is_absolute() and str(compiler.parent) not in ("/", ".") and not str(compiler.parent).startswith(str(work)) and not str(compiler.parent).startswith(str(ROOT)):
        _repl.append((str(compiler.parent) + "/", "./compiler/"))
    record = s34.sanitize_paths(record, _repl)
    if args.write_results:
        (HERE / args.results_file).write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for c in cases:
        extra = ""
        if c.get("kind") == "positive_900_tier" and c.get("target_exit") is not None:
            extra = " exit=%s stdout=%r rss=%s/%s bytes=%s pin=%s" % (
                c.get("target_exit"), c.get("target_stdout"),
                c.get("compile1_peak_rss_bytes"), c.get("compile2_peak_rss_bytes"),
                c.get("target_bytes"), c.get("target_sha256"))
        elif c.get("kind") == "negative_fail_closed_above_900":
            extra = " exit=%s artifact_absent=%s rss=%s" % (
                c.get("compile_exit"), c.get("artifact_absent"), c.get("peak_rss_bytes"))
        print("%s %s%s" % ("PASS" if c.get("ok") else "FAIL", c["name"], extra))
    if stop_reasons:
        print("STOP: " + "; ".join(stop_reasons), file=sys.stderr)
    print("HOST after suite: %s" % s33.host_line(host_end))
    print("option A S35: %s (%d cases, %d failures%s)" % (
        "pass" if ok else "fail", len(cases), len(failures),
        (", stopped: " + "; ".join(stop_reasons)) if stop_reasons else ""))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    if ok:
        return 0
    return 2 if stop_reasons else 1


if __name__ == "__main__":
    sys.exit(main())
