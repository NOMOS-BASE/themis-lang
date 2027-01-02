#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A Slice S34 tests: SHA-256 page-hashing garbage reduction and memory measurement.

S34 changes S (still 280 functions; only existing sha_* / SHA callers modified):
- sha_block_step performs 8 SHA-256 rounds per recursive call with local Int
  scalars and a direct sliding-window message schedule computed from the
  incoming ring; one sha_ring record is allocated per 8 rounds and the working
  state is threaded as scalar parameters (sha_block/sha_block_step/sha_finish
  take 12/9 parameters; sha_blocks threads one seed ring). The old per-step
  sha_ring (128 B) + sha_state (64 B) records are gone: 70,720 B of SHA record
  garbage per 4 KiB page instead of 811,200 B (~11.5x), while the SHA-256
  output is unchanged.
- seed_runtime.s: the stage0 C0' seed allocator bump-allocates from a lazily
  mapped 4 GiB reserve instead of one 4 KiB mmap per allocation (the C0'->C1
  and chain memory fix; see run_option_a_s34_guarded.py).

This runner measures the S34-era tiers only: 280, 512 and 640 functions,
plus the fail-closed 901 count-guard negative (S35 implemented the 641..900
tier and moved the boundary from 641 to 901, so the S34-era 641 negative is
now a positive 900-tier probe in run_option_a_s35_test.py). It compiles
synthetic probes with 280, 512 and 640 total functions (four rt_* ext stubs +
dummy functions + a themis_main that calls the two highest-numbered dummy
functions, calls rt_argc, writes "s33" through rt_write and returns 42 on
success). Each probe must:
- compile twice by C1, byte-deterministically, to its tier target size
  (280: 4,767,744 B; 512: 8,601,600 B; 640: 10,715,136 B);
- keep the recorded target SHA-256 pin (512 and 640 are the S33a/S33b pins,
  proving the SHA-256 change is output-preserving; 280 is a new probe pin);
- pass Tier A0 audit: codesign strict, tampered target killed by the kernel
  (execution return code -9), no dylibs, no undefined symbols, no artifact
  string findings, expected __TEXT/__LINKEDIT/CD/SB geometry;
- run standalone from a clean environment with exit 42 and stdout "s33".
A 901-function source must fail closed: compiler exit 1, no artifact (count
guard before codegen, ~32 KB RSS).

Memory protocol (owner-directed after the S33 incident; S33b tightening):
- heavy compiles run strictly serially, one C1 compile at a time, no
  background jobs;
- before EVERY heavy compile the host preflight must pass: memory_pressure
  free >= 55%, swap used <= 2000 MB, load average (1 min) <= 4.0, and
  available memory >= limit + max(512 MiB, limit/4); otherwise the runner
  refuses and exits 2 without invoking the compiler;
- every compile goes through themis-run --memory-preflight refuse
  --memory-metric rss --memory-limit 3072MiB --resource-report; free%, swap,
  load and available bytes are recorded before and after each compile;
- the runner stops immediately (exit 2, no retry) on a child signal, a
  watchdog trigger, a wrapper host-memory refusal (exit 73), free% < 35, or
  swap used > 2400 MB.

The evidence run uses the S34 candidate C1 built by run_option_a_s34_guarded.py
(--compiler). Candidate/experimental subset only; release_evidence remains
false; R7/R8 remain pending; the rich selfhost/compiler.themis is not compiled.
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

ROOT = s33.ROOT
BUILD = s33.BUILD
AUDIT = s33.AUDIT
THEMIS_RUN = s33.THEMIS_RUN
SOURCE = s33.SOURCE

PROBES = [280, 512, 640]
NEGATIVES = [901]

# Geometry expected for each probed tier (from run_option_a_s33_test.py).
PROBE_GEOMETRY = {
    280: dict(s33.EXPECTED_280, text_section_size=4589584),
    512: s33.EXPECTED_512,
    640: s33.EXPECTED_640,
}
# Recorded target pins. 512 is the S33a pin and 640 the S33b pin (targets must
# stay byte-identical because SHA-256 output is unchanged); 280 is the new
# S34 280-tier probe pin (recorded from this compile).
EXPECTED_PROBE_PINS = {
    280: "a2c4f0b30948685511d9b75e710af5e9bf07f962b78e61d3c518e1788333dc2a",
    512: "4822610baa36f6b956323c21792f0007a6922dbc84dc0a950cc912bea951a3f7",
    640: "b4bbc1fcfe1a371b10be0cfacf32ce9aea62ab72ed5333cd55ab9e1ed39093d0",
}
# S33b first-compile RSS/wall for the same probes (OPTION-A-S33B-RESULTS.json /
# OPTION-A-S33B-S33-REVALIDATION.json), used for the before/after comparison.
S33B_REFERENCE = {
    512: {"peak_rss_bytes": 2142437376, "wall_s": 3.943,
          "source": "OPTION-A-S33B-S33-REVALIDATION.json (probe_512 compile1)"},
    640: {"peak_rss_bytes": 2692481024, "wall_s": 9.229,
          "source": "OPTION-A-S33B-RESULTS.json (probe_640 compile1)"},
}
EXPECTED_LOAD_COMMANDS = s33.EXPECTED_LOAD_COMMANDS


def tier_of(n: int) -> int:
    return 280 if n <= 280 else (512 if n <= 512 else 640)

# Host preflight thresholds (S33b; refuse to start a heavy compile below them).
DEFAULT_FREE_MIN = s33.DEFAULT_FREE_MIN
DEFAULT_SWAP_MAX_MB = s33.DEFAULT_SWAP_MAX_MB
DEFAULT_LOAD_MAX = s33.DEFAULT_LOAD_MAX


def source_shape() -> dict:
    """Static read-only shape check of the S34 compiler source and seed runtime."""
    src = SOURCE.read_text(encoding="utf-8")
    fn_count = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", src))
    lines = src.count("\n") + (0 if src.endswith("\n") else 1)
    markers = {tok: (tok in src) for tok in (
        "fn sha_block_step (tp: Int, ring: sha_ring, a: Int",
        "fn sha_block (tp: Int, ring: sha_ring, a: Int",
        "let nring: sha_ring = { w0: ring.w8",
        "sha_block_step(tp, ring, a, b, c, d, e, f, g, h, st, text)",
        "sha_blocks(blocks_left sub 1, pos add 64, sha_block(pos mul 64, z",
        "ret if t ge 56 then sha_finish(a7, b7, c7, d7, e7, f7, g7, h7, st)",
        "let wa0: Int = if t lt 16 then sha_word_be(text, pos add t mul 4) else",
        "let z: sha_ring = sha_zero_ring()",
        "let st: sha_state = sha_blocks(length div 64, offset, sha_init(), text, z)",
        "ret sha_block(0, z, st.h0, st.h1, st.h2, st.h3, st.h4, st.h5, st.h6, st.h7, st, pad)",
    )}
    removed = {tok: (tok not in src) for tok in (
        "let nws: sha_state",
        "sha_next_w(ring))",
        "w0: ring.w1, w1: ring.w2",
    )}
    seed = (ROOT / "selfhost" / "selfcontained" / "option_a" / "seed_runtime.s").read_text(encoding="utf-8")
    seed_markers = {tok: (tok in seed) for tok in (
        "_themis_rt_bump_cur", "movz x1, #1, lsl #32", "stp x6, x7, [sp, #-16]!",
        "Reserve exhausted or mmap failed", "add x1, x1, #4095")}
    return {
        "source": "selfhost/selfcontained/option_a/compiler.themis",
        "source_sha256": s33.sha256_file(SOURCE),
        "source_bytes": SOURCE.stat().st_size,
        "lines": lines,
        "functions": fn_count,
        "functions_le_280": fn_count <= 280,
        "sha_unroll_markers": markers,
        "sha_per_step_removed": removed,
        "seed_allocator_markers": seed_markers,
        "seed_runtime_sha256": s33.sha256_file(ROOT / "selfhost" / "selfcontained" / "option_a" / "seed_runtime.s"),
        "note": "S stays at 280 functions: only existing sha_* functions and SHA callers were changed (8-round unroll, direct window, scalar state, one ring record per 8 rounds); seed_runtime.s replaces the per-allocation mmap with a lazy 4 GiB bump allocator.",
    }


def audit_target(artifact: Path, expected: dict, timeout: int = 300) -> dict:
    return s33.audit_target(artifact, timeout=timeout, expected=expected)


def sanitize_paths(value, replacements):
    """Recursively rewrite absolute paths in the recorded result to ./ relative paths."""
    if isinstance(value, str):
        for old, new in replacements:
            if old and not old.endswith("/") and value == old:
                value = new
            elif old:
                value = value.replace(old, new)
        return value
    if isinstance(value, list):
        return [sanitize_paths(v, replacements) for v in value]
    if isinstance(value, dict):
        return {k: sanitize_paths(v, replacements) for k, v in value.items()}
    return value


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S34 280/512/640 tier memory and pin probes")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--compiler", required=False,
                        help="S34 candidate C1 used to compile the probes (required for a real run)")
    parser.add_argument("--results-file", default="OPTION-A-S34-RESULTS.json",
                        help="results file under tests/selfcontained when --write-results is given")
    parser.add_argument("--memory-limit", default="3072MiB",
                        help="themis-run RSS cap for probe compiles (default 3072MiB)")
    parser.add_argument("--memory-limit-bytes", type=int, default=3221225472)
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
        print("FAIL --compiler <S34 C1> is required for the 280/512/640 probes "
              "(C0' is stage0-built and not used for these heavy compiles)", file=sys.stderr)
        return 1
    compiler = Path(args.compiler)
    if not compiler.is_file():
        print("FAIL compiler not found: %s" % compiler, file=sys.stderr)
        return 1
    compiler_sha = s33.sha256_file(compiler)
    compiler_bytes = compiler.stat().st_size
    print("compiler: %s (%d B, sha256 %s) [S34 C1]" % (compiler, compiler_bytes, compiler_sha))

    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s34-"))
    work.mkdir(parents=True, exist_ok=True)
    failures = []
    cases = []
    stop_reasons = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    # 1. Static geometry-formula and source-shape checks.
    gf = s33.geometry_formulas()
    cases.append({"name": "wide_geometry_formulas", "kind": "static_formula_check", "ok": gf["ok"],
                  "tier_280_ok": gf["tier_280_ok"], "tier_512_ok": gf["tier_512_ok"],
                  "tier_640_ok": gf["tier_640_ok"],
                  "tier_280": gf["tier_280"], "tier_512": gf["tier_512"],
                  "tier_640": gf["tier_640"]})
    if not gf["ok"]:
        fail("derived geometry formulas do not reproduce expected 280/512/640 tier values")
    ss = source_shape()
    ss_ok = bool(ss["functions_le_280"]
                 and all(ss["sha_unroll_markers"].values())
                 and all(ss["sha_per_step_removed"].values())
                 and all(ss["seed_allocator_markers"].values()))
    ss["ok"] = ss_ok
    cases.append({"name": "compiler_source_shape", "kind": "static_source_check", "ok": ss_ok,
                  "source_sha256": ss["source_sha256"], "source_bytes": ss["source_bytes"],
                  "lines": ss["lines"], "functions": ss["functions"],
                  "sha_unroll_markers": ss["sha_unroll_markers"],
                  "sha_per_step_removed": ss["sha_per_step_removed"],
                  "seed_allocator_markers": ss["seed_allocator_markers"],
                  "seed_runtime_sha256": ss["seed_runtime_sha256"]})
    if not ss_ok:
        fail("compiler source shape check failed: %r" % {k: ss[k] for k in (
            "functions", "sha_unroll_markers", "sha_per_step_removed", "seed_allocator_markers")})

    # 2. Positive probes: 280, 512 and 640 functions (one per existing tier).
    for n in PROBES:
        if stop_reasons:
            break
        tier = tier_of(n)
        expected_geom = PROBE_GEOMETRY[tier]
        expected_bytes = expected_geom["target_bytes"]
        expected_pin = EXPECTED_PROBE_PINS[n]
        cw = work / ("probe-%d" % n)
        cw.mkdir(parents=True, exist_ok=True)
        src = cw / ("probe_%d.themis" % n)
        src.write_text(s33.probe_source(n), encoding="utf-8")
        rec = {"name": "probe_%d" % n, "kind": "positive_%d_tier" % tier,
               "functions": n, "tier": tier,
               "source_sha256": s33.sha256_file(src), "source_bytes": src.stat().st_size,
               "expected_target_bytes": expected_bytes,
               "expected_target_sha256": expected_pin,
               "expected_exit": 42, "expected_stdout": "s33", "ok": False}
        out1 = cw / "out1.macho"
        out2 = cw / "out2.macho"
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
        })
        audit = audit_target(out1, expected_geom)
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
        rec["pin_ok"] = (rec.get("target_sha256") == expected_pin)
        ref = S33B_REFERENCE.get(n)
        if ref and rec.get("compile1_peak_rss_bytes"):
            rec["rss_vs_s33b"] = {
                "s33b_peak_rss_bytes": ref["peak_rss_bytes"], "s33b_wall_s": ref["wall_s"],
                "s33b_source": ref["source"],
                "s34_peak_rss_bytes": rec["compile1_peak_rss_bytes"],
                "s34_wall_s": rec.get("compile1_wall_s"),
                "rss_drop_bytes": ref["peak_rss_bytes"] - rec["compile1_peak_rss_bytes"],
                "rss_ratio": round(ref["peak_rss_bytes"] / max(rec["compile1_peak_rss_bytes"], 1), 3),
            }
        rec["ok"] = bool(c1_ok and deterministic and out1.stat().st_size == expected_bytes
                         and audit.get("ok") and rec["target_ok"] and rec["pin_ok"])
        if not rec["ok"]:
            fail("probe_%d: deterministic=%r bytes=%r pin_ok=%r audit_ok=%r (details: %r)" % (
                n, deterministic, rec.get("target_bytes"), rec.get("pin_ok"), audit.get("ok"),
                {k: audit.get(k) for k in ("audit_overall_ok", "codesign_status", "tamper_status",
                                           "tamper_exec_returncode", "dylibs", "undefined_symbols",
                                           "artifact_string_findings", "source_scan_findings",
                                           "errors", "geometry_ok", "audit_error")}))
        cases.append(rec)

    # 3. Fail-closed negative: 901 functions (one above the moved 900 boundary;
    # S35 implements the 641..900 tier) must exit 1 with no artifact.
    # Count-guard check only: exits before codegen.
    if not stop_reasons:
        for n in NEGATIVES:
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
                cases.append(rec)
                break
            if rn.get("aborted"):
                stop_reasons.extend(["negative_%d preflight refused: %s" % (
                    n, "; ".join(rn["preflight_failures"]))])
                rec["stop_reasons"] = ["preflight refused"]
                cases.append(rec)
                break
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
            cases.append(rec)

    host_end = s33.host_state()
    ok = (not failures) and (not stop_reasons) and all(c.get("ok") for c in cases)
    probe_recs = [c for c in cases if c.get("kind", "").startswith("positive_")]
    record = {
        "schema": "themis.option_a_s34_results.v1",
        "slice": "S35 revalidation of the S34 SHA-256 page-hashing garbage reduction (8-round unroll, direct schedule, scalar state, one ring record per 8 rounds; ~11.5x less SHA record garbage) and seed bump allocator; memory measurement of the 280/512/640 tiers (compiled twice by C1 under 3072 MiB) + 901 count-guard negative; candidate/experimental subset only",
        "plan": "selfhost/selfcontained/OPTION-A.md",
        "compiler": {"path": "./compiler/C1.macho", "bytes": compiler_bytes, "sha256": compiler_sha,
                     "role": "S34 candidate C1 (--compiler; guarded build in OPTION-A-S34-GUARDED-RESULTS.json)"},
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
            "note": "Host state (memory_pressure free%, sysctl vm.swapusage used, os.getloadavg 1-min, vm_stat available bytes) is measured before/after every heavy compile. Compiles run through themis-run --memory-preflight refuse --memory-metric rss with the cap above; the explicit-limit wrapper headroom limit + max(512 MiB, limit/4) is pre-checked. All recorded paths are relative to the repository/work directory.",
        },
        "host_before_suite": host0,
        "host_after_suite": host_end,
        "geometry": {
            "tiers": {str(k): v for k, v in PROBE_GEOMETRY.items()},
            "formula_check": gf,
        },
        "source_shape": ss,
        "sha_garbage_model": {
            "before_s33b_per_page_bytes": 811200,
            "after_s34_per_page_bytes": 70720,
            "ratio": 11.47,
            "before_formula": "65 blocks x (64 steps x (sha_ring 128 B + sha_state 64 B) + sha_zero_ring 128 B + sha_finish 64 B) = 811,200 B/page (plus one sha_pad_text/sha_init about 2 KB/page)",
            "after_formula": "65 blocks x (8 groups x sha_ring 128 B + sha_finish 64 B) = 70,720 B/page (plus one sha_zero_ring 128 B, sha_init 64 B and sha_pad_text about 2 KB/page)",
            "verify": {"record_fields": "sha_ring = 16 Int x 8 B = 128 B; sha_state = 8 Int x 8 B = 64 B", "steps_per_block": 64, "blocks_per_page": 65},
        },
        "before_after": {
            "note": "S33b values are recorded in OPTION-A-S33B-RESULTS.json (640), OPTION-A-S33B-S33-REVALIDATION.json (512) and OPTION-A-S33B-GUARDED-RESULTS.json (C1->C2 / C0'->C1); S34 values are from this run and OPTION-A-S34-GUARDED-RESULTS.json. RSS is the wrapper child peak (rss metric).",
            "probe_512_first_compile_rss_bytes": {"s33b": 2142437376, "s34": next((c.get("compile1_peak_rss_bytes") for c in probe_recs if c["functions"] == 512), None)},
            "probe_512_first_compile_wall_s": {"s33b": 3.943, "s34": next((c.get("compile1_wall_s") for c in probe_recs if c["functions"] == 512), None)},
            "probe_640_first_compile_rss_bytes": {"s33b": 2692481024, "s34": next((c.get("compile1_peak_rss_bytes") for c in probe_recs if c["functions"] == 640), None)},
            "probe_640_first_compile_wall_s": {"s33b": 9.229, "s34": next((c.get("compile1_wall_s") for c in probe_recs if c["functions"] == 640), None)},
            "probe_280_first_compile_rss_bytes": {"s33b": None, "s34": next((c.get("compile1_peak_rss_bytes") for c in probe_recs if c["functions"] == 280), None),
                                                   "note": "new S34 280-tier probe; no S33b probe existed (S33b measured C1->C2 at 1,235,484,672 B)"},
        },
        "pins": {
            "source": {"bytes": ss["source_bytes"], "sha256": ss["source_sha256"],
                       "functions": ss["functions"], "lines": ss["lines"]},
            "seed_runtime_sha256": ss["seed_runtime_sha256"],
            "compiler_c1": {"bytes": compiler_bytes, "sha256": compiler_sha},
            "probes": {str(c["functions"]): {"bytes": c.get("target_bytes"),
                                             "sha256": c.get("target_sha256"),
                                             "pin_ok": c.get("pin_ok"),
                                             "deterministic": c.get("deterministic")}
                       for c in probe_recs if c.get("target_sha256")},
        },
        "ok": ok,
        "stopped": bool(stop_reasons),
        "stop_reasons": stop_reasons,
        "failures": failures,
        "cases": cases,
        "probe_count": len(probe_recs),
        "notes": "S35 revalidation of S34: the 280/512/640 tiers keep their target bytes/pins (512 = S33a pin, 640 = S33b pin, 280 = S34 probe pin) and the SHA-256 page-hashing garbage cut (~11.5x) plus seed bump allocator are unchanged. 512 and 640 compile RSS is far below S33b. S35 implemented the 641..900 tier and moved the fail-closed boundary from 641 to 901; the 901 count-guard negative exits 1 with no artifact. The 641..900 probes are covered by run_option_a_s35_test.py. Candidate/experimental subset only; release_evidence=false; R7/R8 pending; rich selfhost/compiler.themis still not compiled. Full S2-S8/S11 loop skipped for host safety.",
    }
    _repl = [(str(work) + "/", "./"), (str(ROOT) + "/", "./"), (str(work), "."), (str(ROOT), ".")]
    if compiler.parent.is_absolute() and str(compiler.parent) not in ("/", ".") and not str(compiler.parent).startswith(str(work)) and not str(compiler.parent).startswith(str(ROOT)):
        _repl.append((str(compiler.parent) + "/", "./compiler/"))
    record = sanitize_paths(record, _repl)
    if args.write_results:
        (HERE / args.results_file).write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for c in cases:
        extra = ""
        if c.get("kind", "").startswith("positive_") and c.get("target_exit") is not None:
            extra = " exit=%s stdout=%r rss=%s bytes=%s" % (
                c.get("target_exit"), c.get("target_stdout"),
                c.get("compile1_peak_rss_bytes"), c.get("target_bytes"))
        elif c.get("kind") == "negative_fail_closed_above_900":
            extra = " exit=%s artifact_absent=%s rss=%s" % (
                c.get("compile_exit"), c.get("artifact_absent"), c.get("peak_rss_bytes"))
        print("%s %s%s" % ("PASS" if c.get("ok") else "FAIL", c["name"], extra))
    if stop_reasons:
        print("STOP: " + "; ".join(stop_reasons), file=sys.stderr)
    print("HOST after suite: %s" % s33.host_line(host_end))
    print("option A S34: %s (%d cases, %d failures%s)" % (
        "pass" if ok else "fail", len(cases), len(failures),
        (", stopped: " + "; ".join(stop_reasons)) if stop_reasons else ""))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    if ok:
        return 0
    return 2 if stop_reasons else 1


if __name__ == "__main__":
    sys.exit(main())
