#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A Slice S33b tests: 513..640 wide tier (maxf 640, hbase 10,485,776).

S33b implements the 513..640 function wide tier on top of S33a's derived
geometry. S35 later adds the 641..900 tier (run_option_a_s35_test.py), so the
fail-closed boundary is now >900 and is checked here at 901 functions (exit 1,
no artifact).

Compiler source changes (still 280 functions; existing functions only):
- g_compile_source adds tier640 = widestride and ft.count > 512: 513..640
  functions use maxf 640, hbase 16 + 640*16384 = 10,485,776, stride 16 KiB;
  more than 640 functions fail closed. <=512 tier selection is unchanged.
- emit_image_wide needs no new constants: with code_size = 10,485,776 + 2048
  = 10,487,824 the derived geometry is __TEXT 10,616,832, pages 2,592,
  CD 83,043, SB 83,063, sig 98,304, target 10,715,136 B, __LINKEDIT vmaddr
  4,294,967,296 + 10,616,832 = 4,305,584,128 and fileoff 10,616,832.
- g_fn_finish maps a 4 GiB wide bump reserve (movz x1,#1,lsl#32) for the
  280-tier wide target (C1/C2/C3) and keeps the 2 GiB reserve for 512/640-tier
  targets. This avoids the page-granular mmap fallback amplification observed
  at 513 when the 2 GiB bump ran out during SHA page hashing; the 300..512
  probe pins stay byte-identical because their reserve bytes are unchanged.

This runner compiles synthetic probes with 513, 540, 560, 576, 600 and 640
total functions (four rt_* ext stubs + dummy functions + a themis_main that
calls the two highest-numbered dummy functions, calls rt_argc, writes "s33"
through rt_write and returns 42 on success). Each probe must:
- compile twice, byte-deterministically, to exactly 10,715,136 B;
- pass Tier A0 audit: codesign strict, tampered target killed by the kernel
  (execution return code -9), no dylibs, no undefined symbols, no artifact
  string findings, derived 640-tier __TEXT/__LINKEDIT/CD/SB geometry;
- run standalone from a clean environment with exit 42 and stdout "s33".
A 901-function source must fail closed: compiler exit 1, no artifact. It
fails at the function-count check before codegen and is only a count-guard
check (S35 moved the boundary from 641 to 901 after implementing the 641..900
tier).

Memory protocol (owner-directed after the S33 incident; S33b tightening):
- heavy compiles run strictly serially, one C1 compile at a time, no
  background jobs;
- before EVERY heavy compile the host preflight must pass: memory_pressure
  free >= 55%, swap used <= 2000 MB, load average (1 min) <= 4.0, and
  available memory >= limit + max(512 MiB, limit/4) (mirrors the wrapper's
  explicit-limit headroom); otherwise the runner refuses and exits 2 without
  invoking the compiler;
- every compile goes through themis-run --memory-preflight refuse
  --memory-metric rss --memory-limit 3072MiB --resource-report; free%, swap,
  load and available bytes are recorded before and after each compile;
- the runner stops immediately (exit 2, no retry) on a child signal, a
  watchdog trigger, a wrapper host-memory refusal (exit 73), free% < 35, or
  swap used > 2400 MB.

The evidence run uses the candidate C1 built by run_option_a_s33b_guarded.py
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

PROBES = [513, 540, 560, 576, 600, 640]
NEGATIVES = [901]

# Recorded S33b probe pins (OPTION-A-S33B-RESULTS.json). S34 revalidates the
# same 513..640 targets byte-identically with the S34 C1 (SHA-256 output and
# wide codegen unchanged); the pins are asserted when EXPECTED_PROBE_PINS is
# used (--check-pins, default on).
EXPECTED_PROBE_PINS = {
    513: "52d30b731ee15e165241c435865bee38dd7d769a4b36ca2ed954b409c739c9e9",
    540: "4c4575c5197184405ffb43411067af4c95ea2dfa2f8ef44f3298246b5e72bf9c",
    560: "f0583cf1ec3c677f773394b8e2eb2cb8bf68b469f7fadac093928f80b6402cff",
    576: "fe0e28a1de963ffb2d3af3e6b6bb7dd8084d4226d983970365e15824361e780c",
    600: "f29a9a191dc2e3346726f57a10045843e090f7a53fd1f998b8098bf5d48a1fa3",
    640: "b4bbc1fcfe1a371b10be0cfacf32ce9aea62ab72ed5333cd55ab9e1ed39093d0",
}

EXPECTED_TARGET_BYTES = s33.EXPECTED_640["target_bytes"]
EXPECTED_640 = s33.EXPECTED_640
EXPECTED_LOAD_COMMANDS = s33.EXPECTED_LOAD_COMMANDS

# Host preflight thresholds (S33b; refuse to start a heavy compile below them).
DEFAULT_FREE_MIN = s33.DEFAULT_FREE_MIN
DEFAULT_SWAP_MAX_MB = s33.DEFAULT_SWAP_MAX_MB
DEFAULT_LOAD_MAX = s33.DEFAULT_LOAD_MAX


def source_shape() -> dict:
    """Static read-only shape check of the S33b compiler source."""
    src = SOURCE.read_text(encoding="utf-8")
    fn_count = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", src))
    lines = src.count("\n") + (0 if src.endswith("\n") else 1)
    old_constants = ["4718592", "36963", "36983", "49152", "4589584", "4299685888"]
    leftover = {tok: src.count(tok) for tok in old_constants if tok in src}
    markers = {tok: (tok in src) for tok in (
        "tier512", "tier640", "text_size", "cdlen", "sblen", "sig_size",
        "8388624", "10485776", "4587536", "65536", "16384", "3535798305")}
    return {
        "source": "selfhost/selfcontained/option_a/compiler.themis",
        "source_sha256": s33.sha256_file(SOURCE),
        "source_bytes": SOURCE.stat().st_size,
        "lines": lines,
        "functions": fn_count,
        "functions_le_280": fn_count <= 280,
        "old_wide_constants_left": leftover,
        "derived_geometry_markers": markers,
        "note": "S stays at 280 functions: only locals/expressions in existing functions were changed (g_compile_source 640 tier; g_fn_finish 4 GiB reserve for the 280-tier wide target).",
    }


def audit_target(artifact: Path, timeout: int = 300) -> dict:
    return s33.audit_target(artifact, timeout=timeout, expected=EXPECTED_640)


def _sanitize_paths(value, replacements):
    """Rewrite absolute work/compiler paths in the recorded result to ./ relative paths."""
    if isinstance(value, str):
        for old, new in replacements:
            if old and not old.endswith("/") and value == old:
                value = new
            elif old:
                value = value.replace(old, new)
        return value
    if isinstance(value, list):
        return [_sanitize_paths(v, replacements) for v in value]
    if isinstance(value, dict):
        return {k: _sanitize_paths(v, replacements) for k, v in value.items()}
    return value


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S33b 513..640 wide tier probes")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--compiler", required=False,
                        help="S33b candidate C1 used to compile the probes (required for a real run)")
    parser.add_argument("--results-file", default="OPTION-A-S33B-RESULTS.json",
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
        print("FAIL --compiler <S33b C1> is required for the 513..640 probes "
              "(C0' is stage0-built and not used for these heavy compiles)", file=sys.stderr)
        return 1
    compiler = Path(args.compiler)
    if not compiler.is_file():
        print("FAIL compiler not found: %s" % compiler, file=sys.stderr)
        return 1
    compiler_sha = s33.sha256_file(compiler)
    compiler_bytes = compiler.stat().st_size
    print("compiler: %s (%d B, sha256 %s) [S33b C1]" % (compiler, compiler_bytes, compiler_sha))

    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s33b-"))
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
    ss_ok = bool(ss["functions_le_280"] and not ss["old_wide_constants_left"]
                 and all(ss["derived_geometry_markers"].values()))
    ss["ok"] = ss_ok
    cases.append({"name": "compiler_source_shape", "kind": "static_source_check", "ok": ss_ok,
                  "source_sha256": ss["source_sha256"], "source_bytes": ss["source_bytes"],
                  "lines": ss["lines"], "functions": ss["functions"],
                  "old_wide_constants_left": ss["old_wide_constants_left"],
                  "derived_geometry_markers": ss["derived_geometry_markers"]})
    if not ss_ok:
        fail("compiler source shape check failed: %r" % {k: ss[k] for k in (
            "functions", "old_wide_constants_left", "derived_geometry_markers")})

    # 2. Positive probes: 513, 540, 560, 576, 600, 640 functions.
    for n in PROBES:
        if stop_reasons:
            break
        cw = work / ("probe-%d" % n)
        cw.mkdir(parents=True, exist_ok=True)
        src = cw / ("probe_%d.themis" % n)
        src.write_text(s33.probe_source(n), encoding="utf-8")
        rec = {"name": "probe_%d" % n, "kind": "positive_640_tier", "functions": n,
               "source_sha256": s33.sha256_file(src), "source_bytes": src.stat().st_size,
               "expected_target_bytes": EXPECTED_TARGET_BYTES,
               "expected_target_sha256": EXPECTED_PROBE_PINS.get(n),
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
        audit = audit_target(out1)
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
        rec["pin_ok"] = (EXPECTED_PROBE_PINS.get(n) is None
                         or rec.get("target_sha256") == EXPECTED_PROBE_PINS.get(n))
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

    # 3. Fail-closed negative: 901 functions (one above the moved 900 boundary;
    # S35 implements the 641..900 tier) must exit 1 with no artifact. Count-guard
    # check only: exits before codegen.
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
    probe_recs = [c for c in cases if c.get("kind") == "positive_640_tier"]
    record = {
        "schema": "themis.option_a_s33b_results.v1",
        "slice": "S35 revalidation of the S33b 513..640 wide tier (maxf 640, hbase 10,485,776, derived geometry, target 10,715,136 B), probes 513/540/560/576/600/640 + negative 901; candidate/experimental subset only",
        "plan": "selfhost/selfcontained/OPTION-A.md",
        "compiler": {"path": str(compiler), "bytes": compiler_bytes, "sha256": compiler_sha,
                     "role": "S33b candidate C1 (--compiler)"},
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
            "note": "Host state (memory_pressure free%, sysctl vm.swapusage used, os.getloadavg 1-min, vm_stat available bytes) is measured before/after every heavy compile. Compiles run through themis-run --memory-preflight refuse --memory-metric rss with the cap above; the explicit-limit wrapper headroom limit + max(512 MiB, limit/4) is pre-checked.",
        },
        "host_before_suite": host0,
        "host_after_suite": host_end,
        "geometry": {
            "tier": "640-function wide tier (widestride, maxf 640, hbase 10,485,776, stride 16,384, code_size 10,487,824)",
            "expected_640_tier": EXPECTED_640,
            "expected_target_bytes": EXPECTED_TARGET_BYTES,
            "formula_check": gf,
        },
        "source_shape": ss,
        "pins": {
            "source": {"bytes": ss["source_bytes"], "sha256": ss["source_sha256"],
                       "functions": ss["functions"], "lines": ss["lines"]},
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
        "notes": "S35 revalidation of the S33b 513..640 wide tier: <=512 tiers/functions are unchanged (S33a probe pins revalidated by run_option_a_s33_test.py; S31/S32 fixture pins unchanged). The fail-closed boundary moved from >640 to >900 when S35 added the 641..900 tier and is checked at 901 (exit 1, no artifact, ~32 KB RSS). The 641..900 tier (maxf 900, hbase 14,745,616, target 15,007,744 B) is covered by run_option_a_s35_test.py. 513 first failed the 3072 MiB RSS watchdog under the S33a 2 GiB C1 bump reserve (RSS blow-up at 3.65 GB from page-granular mmap fallback for 192-byte SHA records after bump exhaustion); the S33b 4 GiB 280-tier wide reserve removes that cliff. Candidate/experimental subset only; release_evidence=false; R7/R8 pending; rich selfhost/compiler.themis still not compiled. Full S2-S8/S11 loop skipped for host safety.",
    }
    _repl = [(str(work) + "/", "./"), (str(ROOT) + "/", "./"), (str(work), "."), (str(ROOT), ".")]
    if compiler.parent.is_absolute() and str(compiler.parent) not in ("/", ".") and not str(compiler.parent).startswith(str(work)) and not str(compiler.parent).startswith(str(ROOT)):
        _repl.append((str(compiler.parent) + "/", "./compiler/"))
    record = _sanitize_paths(record, _repl)
    if args.write_results:
        (HERE / args.results_file).write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for c in cases:
        extra = ""
        if c.get("kind") == "positive_640_tier" and c.get("target_exit") is not None:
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
    print("option A S33b: %s (%d cases, %d failures%s)" % (
        "pass" if ok else "fail", len(cases), len(failures),
        (", stopped: " + "; ".join(stop_reasons)) if stop_reasons else ""))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    if ok:
        return 0
    return 2 if stop_reasons else 1


if __name__ == "__main__":
    sys.exit(main())
