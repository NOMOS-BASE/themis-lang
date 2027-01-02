#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A S38 guarded run: checker-safety Patch A, out+wide 128 MiB stack, full-source TIR.

S38 continues S37 toward the full self-hosted compiler:

  1. rebuild C0' (stage0; light) from the S38 S, or use --c0; pin C0';
  2. guarded C0'->C1->C2->C3 fixed point at 3072 MiB (serial);
  3. Tier A0 audits of C1/C2/C3 (280-tier geometry; LC_MAIN stacksize 128 MiB
     for the out+wide compiler class);
  4. real `option-a` candidate chain with chain-fixtures-s32.json;
  5. deterministic assembly of the patched rich `selfhost/compiler.themis`
     (approved S38 checker-safety Patch A in selfhost/src/50_checker.themis)
     plus the S38 wrapper (same 5 functions / 4,515 B; stream copy buffer
     32 MiB via s37_pow2_text(25));
  6. C1 compile of the assembled rich source at 3072 MiB, twice (byte
     deterministic 15,007,744 B target), Tier A0 audit (900-tier geometry;
     LC_MAIN stacksize 128 MiB);
  7. TIR validation in a clean environment: the rich target's
     `compile <module> -o <out>` calls compile_program with four stream
     handles and concatenates them. TIR vs stage0 `themis-lower --json`:
       - strict deep equality for ret42/hello/counter/add2/bool_ops/
         neg_no_main (ignoring root source_revision and rich-only empty
         module.conversion_relations);
       - normalized (`module.functions[].coverage.obligations` absent vs
         proven; rich semantics unchanged in S38, known parity gap) for
         text_concat/hello_write;
       - JSON shape/order only for records_simple (stage0 rejects its effect
         set because rich compile_program does not typecheck);
  8. full-source compile: the rich target compiles (a) the recorded R6.7
     rich source (404,716 B sha 145363b0..., extracted from git 48176bf9)
     to TIR 26,397,790 B sha aea6d736... = the recorded stage1==stage2
     fixed-point TIR digest, and (b) the patched S38 source (406,185 B sha
     c2f1f595...) to TIR 26,433,726 B sha 52484409...; both pass
     `tir-check --document`; both exit 0, child 0, no temp leftovers;
  9. check_program SYN cases are clean after Patch A: examples/invalid.themis
     -> SYN-EXPECTED-TOKEN, neg_string_unterminated.themis ->
     SYN-UNTERMINATED-STRING, `ret @` -> SYN-DISALLOWED-TOKEN; clean JSON
     diagnostics, exit 0, no SIGSEGV; compile_program still returns
     `ERROR: SYN: ...` exit 1 no output;
 10. compile/check contract recorded: compile mirrors rich
     compile_program (syntax -> TIR only; no typecheck), stage0
     themis-lower/themis-build run the V1 checker first, so TYP-RETURN-MISMATCH
     is rejected by stage0 but accepted by rich compile and reported by rich
     check_program; gating compile on check_program is deliberately NOT done
     (rich check_program has false positives on stage0-accepted modules such
     as text_concat).

Heavy steps are serial, one at a time, under
`themis-run --memory-preflight refuse --memory-metric rss --memory-limit
3072MiB` (full-source compiles ~22 s / 2.1-2.2 GB RSS; rich target compile
~25 s / 1.35 GB). Host preflight: free%>=55, swap used<=2000 MB, load1<=4.0,
available>=limit+max(512 MiB, limit/4). Stop on SIGKILL/SIGSEGV, watchdog/cap
kill, wrapper refusal (exit 73), free%<35, swap>2400 MB. All target pins from
S31-S36 (and the S37 output_sink fixture target cf8f1512) remain byte-identical;
S37's S/rich-source/assembled/rich-target pins are superseded here.

Candidate/experimental slice only; release_evidence remains false; R7/R8
remain pending; the TIR backend is still stage0/LLVM.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run_option_a_s33_test as s33  # noqa: E402
import run_option_a_s36_guarded as s36  # noqa: E402

ROOT = s33.ROOT
SOURCE = s33.SOURCE
SOURCE_REL = "selfhost/selfcontained/option_a/compiler.themis"
RICH = ROOT / "selfhost" / "compiler.themis"
RICH_REL = "selfhost/compiler.themis"
ASSEMBLE = "scripts/build_rich_option_a.py"
BUILD = "scripts/build_option_a_compiler.py"
THEMIS_RUN = "compiler/target/release/themis-run"
THEMIS_LOWER = "compiler/target/release/themis-lower"
CHAIN = "scripts/run_selfcontained_chain.py"
FIXTURES = "tests/selfcontained/option_a/chain-fixtures-s32.json"
HEAVY_CAP_LABEL = "3072MiB"
HEAVY_CAP_BYTES = 3221225472
SMOKE_CAP_LABEL = "2048MiB"
SMOKE_CAP_BYTES = 2147483648

EXPECTED_SOURCE = {
    "bytes": 149358,
    "sha256": "ff7b8701a0a263abb8b248a502cfa514656b918c17e6f16ac2ca67e13f47b276",
    "lines": 2502,
    "functions": 280,
}
EXPECTED_C0 = {"bytes": 1478560, "sha256": "fd56ac70bda1d226f959c858758e9e7d795e3edc1baa3d317ee435e311cfad53"}
EXPECTED_C1 = {"bytes": 4767744, "sha256": "be2d7e7aff0b0c35a9f377eeeaa1ffd73a62dff72eced6a3923edda13fadcc87"}
EXPECTED_RICH = {
    "bytes": 406185,
    "sha256": "c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679",
    "lines": 6257,
    "function_declarations": 860,
    "export_fn": 2,
}
EXPECTED_ASSEMBLED = {
    "bytes": 410700,
    "sha256": "af444311c249febe3a1d29c73abcfa37f02a356ebb30abdb89adcb2e85e20c61",
    "lines": 6330,
    "function_declarations": 865,
    "wrapper_bytes": 4515,
    "wrapper_functions": ["s37_pow2_step", "s37_pow2_text", "s37_text_from", "s37_emit_stream", "themis_main"],
}
EXPECTED_RICH_TARGET = {
    "bytes": 15007744,
    "sha256": "33084585b0d2bf959408b60463b7a2c3c6ede7ad2ac8c71281f26914464ed914",
}
# S38 full-source compile pins.
EXPECTED_FULL_OLD = {
    "revision": "48176bf9",
    "source_bytes": 404716,
    "source_sha256": "145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346",
    "tir_bytes": 26397790,
    "tir_sha256": "aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2",
    "tir_check_digest": "df354ce4811b9f27a7d9342679e61f4065d3321f1a98e16457ba278eaa4abc0c",
}
EXPECTED_FULL_NEW = {
    "source_bytes": 406185,
    "source_sha256": "c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679",
    "tir_bytes": 26433726,
    "tir_sha256": "524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f",
    "tir_check_digest": "227ced8d3a6f392ac9a7dff58f489dfebbaea57e3415b47cf8bf3d075121063d",
}
EXPECTED_MAIN_STACK = 134217728  # out+wide targets (C1/C2/C3, rich target)
SYN_CHECKS = [
    ("examples_invalid", "examples/invalid.themis", "SYN-EXPECTED-TOKEN"),
    ("neg_string_unterminated", "tests/selfcontained/option_a/neg_string_unterminated.themis",
     "SYN-UNTERMINATED-STRING"),
    ("ret_at", None, "SYN-DISALLOWED-TOKEN"),
]
RET_AT_SOURCE = (
    'module m id "option_a.s38syn" generation 1 aliasing tree_borrows do\n'
    '  export version 1 fn themis_main () -> Int effects none do\n'
    '    ret @\n'
    '  end\n'
    'end\n'
)
EXPECTED_280 = s36.EXPECTED_280
EXPECTED_900 = s36.EXPECTED_900

# (name, module, output_bytes, output_sha256)
TIR_STRICT = [
    ("ret42", "tests/selfcontained/option_a/ret42.themis", 2104,
     "d1d14297ceff76fb6b867a7930ec6f91627aa2f97b3f8727df17746afbaf94e2"),
    ("hello", "examples/hello.themis", 2139,
     "ce77d7e781825cba3f7513aea826dab655fc1b7d1ff071ab80d493877f8a326b"),
    ("counter", "examples/counter.themis", 4339,
     "f4a195688db4cbd62e090c31dd572c2e4f9a997c0c68010ee08a76ebc91d442c"),
    ("add2", "examples/add2.themis", 3976,
     "7ef9017cfad685dc52cf3adbd0837c1b70ed4997be25a52b1b298927096e2f23"),
    ("bool_ops", "tests/selfcontained/option_a/bool_ops.themis", 3372,
     "a21665ea3b7704ade5bf514789a67712326b09d7ba362c9c8f98ad579a619942"),
    ("neg_no_main", "tests/selfcontained/option_a/neg_no_main.themis", 1981,
     "4352b39e6a9f0b9e4b452ab2719d3e25cce66636948bbb365554439c911b4eb7"),
]
TIR_NORMALIZED = [
    ("text_concat", "tests/selfcontained/programs/text_concat.themis", 5200,
     "866128d8e3562113183a05509ef031607fb48d5252884f38aa93ee3d0c3a6ed6"),
    ("hello_write", "tests/selfcontained/programs/hello_write.themis", 3602,
     "09aea89a7ad633e555dca291863078669d92eeeed2f9864b00afbccc4782c753"),
]
TIR_JSON_ONLY = [
    ("records_simple", "tests/selfcontained/option_a/records_simple.themis", 6341,
     "a17edadd6d0619654a97c42ff83c3778b403ffcfeddd1754ec0bd00cdb3b2c6d"),
]
TYPE_ERROR_SOURCE = (
    'module bad id "option_a.s37bad" generation 1 aliasing tree_borrows do\n'
    '  export version 1 fn themis_main () -> Int effects none do\n'
    '    ret "x"\n'
    '  end\n'
    'end\n'
)
SYN_SOURCE = (
    'module m id "option_a.s37syn" generation 1 aliasing tree_borrows do\n'
    '  export version 1 fn themis_main () -> Int effects none do\n'
    '    ret @\n'
    '  end\n'
    'end\n'
)
SMOKE_OK_SOURCE = 'module m id "m" generation 1 aliasing tree_borrows do\nend\n'
SMOKE_OK_JSON = '{"diagnostic_codes":[],"diagnostics":[],"ok":true,"schema_version":"1.2"}'
SMOKE_BAD_SOURCE = (
    'module m id "m" generation 1 aliasing tree_borrows do\n'
    '  fn bad (x: Int) -> Int effects none do\n'
    '    ret "not an int"\n'
    '  end\n'
    'end\n'
)
SMOKE_OK_SHA = "586b38dc2fc0a2fe085c229f0dcf45836dd08b95a086283f96b058388b950287"
SMOKE_BAD_SHA = "c9f23997a55a7689acc0c90fd3fd11886be76192f2aea3eb6c02616b62eb1188"

TIR_REQUIRED_TOP = ["canonical_form_version", "module", "source_revision", "tir_schema_version"]
TIR_REQUIRED_MODULE = ["aliasing", "conversion_relations", "declarations", "export_table",
                       "functions", "generation_id", "metadata", "module_id", "module_name",
                       "runtime_checks"]


def tir_diffs(rich: dict, stage0: dict, normalize_obligations: bool = True) -> list:
    """Deep JSON diff; ignores root source_revision and rich-only conversion_relations."""
    out: list = []

    def walk(a, b, path=""):
        if type(a) is not type(b):
            out.append("TYPE %s rich=%s stage0=%s" % (path, type(a).__name__, type(b).__name__))
            return
        if isinstance(a, dict):
            for k in sorted(set(a) | set(b)):
                if path == "" and k == "source_revision":
                    continue
                if path == "/module" and k == "conversion_relations":
                    if k not in a:
                        out.append("rich-missing " + path + "/" + k)
                    continue
                if k not in a:
                    out.append("rich-missing %s/%s" % (path, k))
                elif k not in b:
                    out.append("stage0-missing %s/%s" % (path, k))
                else:
                    walk(a[k], b[k], path + "/" + k)
        elif isinstance(a, list):
            if len(a) != len(b):
                out.append("LEN %s rich=%d stage0=%d" % (path, len(a), len(b)))
            for i, (x, y) in enumerate(zip(a, b)):
                walk(x, y, path + "[%d]" % i)
        elif a != b:
            if normalize_obligations and path.endswith("/coverage/obligations"):
                return
            out.append("VAL %s rich=%r stage0=%r" % (path, a, b))

    walk(rich, stage0)
    return out


def audit_compiler(artifact: Path, label: str, timeout: int = 300) -> dict:
    """Tier A0 audit of a 280-tier compiler artifact; geometry is checked here."""
    a = s33.audit_target(artifact, expected=EXPECTED_280)
    a["label"] = label
    a["ok"] = bool(a.get("tier_a0_ok"))
    return a


def make_work(work: Path) -> None:
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)


def clean_env(work: Path) -> dict:
    e = s33.clean_env(work / "env")
    return e


def lc_main_stacksize(path: Path) -> int:
    """Return LC_MAIN.stacksize (4th u64) of a Mach-O image, or -1."""
    import struct
    data = path.read_bytes()[:1024]
    ncmds = struct.unpack_from("<I", data, 16)[0]
    off = 32
    for _ in range(ncmds):
        cmd, cmdsize = struct.unpack_from("<II", data, off)
        if cmd == 0x80000028:
            return struct.unpack_from("<Q", data, off + 16)[0]
        off += cmdsize
    return -1


def run_cli(target: Path, argv: list, cwd: Path, env: dict, report: Path,
            label: str, timeout: int = 240, cap_label: str = SMOKE_CAP_LABEL) -> dict:
    """Run a target through themis-run (RSS cap; 2048 MiB default) and measure it."""
    if report.exists():
        report.unlink()
    cmd = [str(THEMIS_RUN), "--memory-preflight", "refuse", "--memory-metric", "rss",
           "--memory-limit", cap_label, "--resource-report", str(report),
           str(target)] + [str(x) for x in argv]
    before = s33.host_state()
    t0 = time.monotonic()
    timed_out = False
    try:
        proc = subprocess.run(cmd, cwd=str(cwd), capture_output=True, text=True,
                              timeout=timeout, env=env)
        rc, stdout, stderr = proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired:
        timed_out = True
        rc, stdout, stderr = None, "", "timeout after %ss" % timeout
    duration = round(time.monotonic() - t0, 3)
    after = s33.host_state()
    rep = {}
    if report.is_file():
        try:
            rep = json.loads(report.read_text(encoding="utf-8"))
        except Exception as exc:  # noqa: BLE001
            rep = {"parse_error": str(exc)}
    child = rep.get("child", {}) or {}
    wd = rep.get("watchdog", {}) or {}
    stops = []
    if rc == 73:
        stops.append("wrapper host-memory preflight refused (exit 73)")
    if timed_out:
        stops.append("timeout after %ss" % timeout)
    if rc is not None and rc < 0:
        stops.append("themis-run terminated by signal %s" % rc)
    if child.get("signal") is not None:
        stops.append("child signal %s" % child.get("signal"))
    if wd.get("triggered"):
        stops.append("watchdog triggered (%s)" % wd.get("kind"))
    return {
        "label": label,
        "command": "themis-run --memory-preflight refuse --memory-metric rss --memory-limit %s "
                   "--resource-report <report> <target> %s" % (cap_label, " ".join(str(x) for x in argv)),
        "exit_status": rc,
        "duration_s": duration,
        "stdout": stdout,
        "stderr_tail": (stderr or "").strip()[-400:],
        "child": {"exit_code": child.get("exit_code"), "signal": child.get("signal"),
                  "peak_rss_bytes": child.get("peak_rss_bytes"),
                  "wall_us": child.get("wall_us")},
        "host_before": before,
        "host_after": after,
        "stop_reasons": stops,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S38 guarded run: checker safety, 128 MiB stack, full-source TIR")
    parser.add_argument("--work-dir", default="/tmp/s38/guarded")
    parser.add_argument("--c0", help="Use an existing C0' binary instead of rebuilding")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--results-file", default="OPTION-A-S38-GUARDED-RESULTS.json")
    parser.add_argument("--free-min", type=float, default=s33.DEFAULT_FREE_MIN)
    parser.add_argument("--swap-max-mb", type=float, default=s33.DEFAULT_SWAP_MAX_MB)
    parser.add_argument("--load-max", type=float, default=s33.DEFAULT_LOAD_MAX)
    parser.add_argument("--fixture-manifest", default=FIXTURES)
    parser.add_argument("--skip-chain", action="store_true")
    parser.add_argument("--preflight-only", action="store_true")
    args = parser.parse_args()
    work = Path(args.work_dir)
    make_work(work)
    thresholds = {"free_min": args.free_min, "swap_max_mb": args.swap_max_mb,
                  "load_max": args.load_max,
                  "available_min": s33.required_available_bytes(HEAVY_CAP_BYTES)}
    host0 = s33.host_state()
    pre0 = s33.preflight_failures(host0, args.free_min, args.swap_max_mb, args.load_max,
                                  thresholds["available_min"])
    print("HOST PREFLIGHT: %s" % s33.host_line(host0))
    if pre0:
        print("HOST PREFLIGHT: REFUSE (%s)" % "; ".join(pre0), file=sys.stderr)
        return 2
    if args.preflight_only:
        print("HOST PREFLIGHT: PASS")
        return 0

    failures = []
    stop_reasons = []
    host_trace = [host0]
    guarded_runs = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    def add_run(rec, name):
        run = s36.summarize_run(name, rec, rec.get("_out", Path("/nonexistent")))
        guarded_runs.append(run)
        if rec.get("aborted"):
            stop_reasons.extend(["%s preflight refused: %s" % (name, "; ".join(rec.get("preflight_failures", [])))])
        if rec.get("stop_reasons"):
            stop_reasons.extend("%s: %s" % (name, s) for s in rec["stop_reasons"])
        host_trace.append(rec.get("host_after"))
        print("%s: exit=%s child=%s rss=%s wall=%ss free=%s->%s swap=%s->%sMB%s" % (
            name, run["exit_status"], run["child"].get("exit_code"), run["child"].get("peak_rss_bytes"),
            run["duration_s"], run["free_percent_before"], run["free_percent_after"],
            run["swap_used_mb_before"], run["swap_used_mb_after"],
            (" STOP=" + "; ".join(run["stop_reasons"])) if run["stop_reasons"] else ""))
        return run

    def do_step(name, compiler, source, out, report_name, cap_label=HEAVY_CAP_LABEL,
                cap_bytes=HEAVY_CAP_BYTES):
        report = work / report_name
        rec = s33.run_guarded_compile(compiler, source, out, cap_label=cap_label,
                                      cap_bytes=cap_bytes, report_path=report,
                                      thresholds=thresholds, timeout=900)
        rec["_out"] = out
        return rec

    # 1. Static pins (S, rich source).
    src = SOURCE.read_text(encoding="utf-8")
    rich_text = RICH.read_text(encoding="utf-8")
    static = {
        "source": {"path": SOURCE_REL, "bytes": SOURCE.stat().st_size,
                   "sha256": s33.sha256_file(SOURCE),
                   "lines": src.count("\n") + (0 if src.endswith("\n") else 1),
                   "functions": len(re.findall(r"(?m)^  (?:export version 1 )?fn ", src))},
        "rich_source": {"path": RICH_REL, "bytes": RICH.stat().st_size,
                        "sha256": s33.sha256_file(RICH),
                        "lines": rich_text.count("\n") + (0 if rich_text.endswith("\n") else 1),
                        "function_declarations": len(re.findall(r"(?m)^  (?:export version 1 )?fn ", rich_text)),
                        "export_fn": len(re.findall(r"(?m)^  export version 1 fn ", rich_text))},
    }
    for key, exp in (("bytes", EXPECTED_SOURCE["bytes"]), ("sha256", EXPECTED_SOURCE["sha256"]),
                     ("lines", EXPECTED_SOURCE["lines"]), ("functions", EXPECTED_SOURCE["functions"])):
        if static["source"][key] != exp:
            fail("S %s mismatch: %r != %r" % (key, static["source"][key], exp))
    for key, exp in (("bytes", EXPECTED_RICH["bytes"]), ("sha256", EXPECTED_RICH["sha256"]),
                     ("lines", EXPECTED_RICH["lines"]),
                     ("function_declarations", EXPECTED_RICH["function_declarations"]),
                     ("export_fn", EXPECTED_RICH["export_fn"])):
        if static["rich_source"][key] != exp:
            fail("rich source %s mismatch" % key)

    # 2. C0' (rebuild or supplied).
    c0 = Path(args.c0) if args.c0 else work / "c0" / "option-a-compiler"
    if not args.c0:
        proc = subprocess.run([sys.executable, str(BUILD), "--out-dir", str(work / "c0")],
                              cwd=str(ROOT), capture_output=True, text=True, timeout=900)
        if proc.returncode != 0 or not c0.is_file():
            fail("C0' rebuild failed: %r" % ((proc.stderr or "")[-300:],))
    c0_pin = {"bytes": c0.stat().st_size, "sha256": s33.sha256_file(c0)} if c0.is_file() else {}
    if c0_pin != EXPECTED_C0:
        fail("C0' pin mismatch: %r != %r" % (c0_pin, EXPECTED_C0))
    print("C0': %s bytes=%s sha=%s" % ("rebuilt" if not args.c0 else "supplied",
                                       c0_pin.get("bytes"), (c0_pin.get("sha256") or "")[:8]))

    # 3-5. C1, C2, C3 + audits + fixed point.
    c1, c2, c3 = work / "C1.macho", work / "C2.macho", work / "C3.macho"
    pins = {"c0_prime": c0_pin}
    audits = []
    if c0.is_file() and not stop_reasons:
        r1 = do_step("c0_to_c1", c0, Path(SOURCE_REL), c1, "c0-to-c1.resources.json")
        add_run(r1, "c0_to_c1")
        if c1.is_file():
            c1.chmod(0o755)
            pins["c1"] = {"bytes": c1.stat().st_size, "sha256": s33.sha256_file(c1)}
            if pins["c1"] != EXPECTED_C1:
                fail("C1 pin mismatch: %r != %r" % (pins["c1"], EXPECTED_C1))
        else:
            fail("C1 not produced: stderr=%r" % ((r1.get("stderr_tail") or "")[-200:],))
    if c1.is_file() and not stop_reasons:
        a1 = audit_compiler(c1, "C1")
        audits.append(a1)
        print("audit C1: ok=%s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s" % (
            a1.get("ok"), a1.get("codesign_status"), a1.get("tamper_status"),
            a1.get("tamper_exec_returncode"), a1.get("geometry_ok")))
        if not a1.get("ok"):
            fail("C1 audit failed: %r" % {k: a1.get(k) for k in ("audit_overall_ok", "codesign_status", "tamper_status", "tamper_exec_returncode", "dylibs", "undefined_symbols", "artifact_string_findings", "geometry", "errors")})
        r2 = do_step("c1_to_c2", c1, Path(SOURCE_REL), c2, "c1-to-c2.resources.json")
        add_run(r2, "c1_to_c2")
        if c2.is_file():
            c2.chmod(0o755)
            pins["c2"] = {"bytes": c2.stat().st_size, "sha256": s33.sha256_file(c2)}
        else:
            fail("C2 not produced: stderr=%r" % ((r2.get("stderr_tail") or "")[-200:],))
    if c2.is_file() and not stop_reasons:
        a2 = audit_compiler(c2, "C2")
        audits.append(a2)
        print("audit C2: ok=%s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s" % (
            a2.get("ok"), a2.get("codesign_status"), a2.get("tamper_status"),
            a2.get("tamper_exec_returncode"), a2.get("geometry_ok")))
        if not a2.get("ok"):
            fail("C2 audit failed")
        r3 = do_step("c2_to_c3", c2, Path(SOURCE_REL), c3, "c2-to-c3.resources.json")
        add_run(r3, "c2_to_c3")
        if c3.is_file():
            c3.chmod(0o755)
            pins["c3"] = {"bytes": c3.stat().st_size, "sha256": s33.sha256_file(c3)}
        else:
            fail("C3 not produced: stderr=%r" % ((r3.get("stderr_tail") or "")[-200:],))
    if c3.is_file() and not stop_reasons:
        a3 = audit_compiler(c3, "C3")
        audits.append(a3)
        print("audit C3: ok=%s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s" % (
            a3.get("ok"), a3.get("codesign_status"), a3.get("tamper_status"),
            a3.get("tamper_exec_returncode"), a3.get("geometry_ok")))
        if not a3.get("ok"):
            fail("C3 audit failed")
    fixed_ok = bool(pins.get("c1") and pins.get("c2") and pins.get("c3")
                    and pins["c1"]["sha256"] == pins["c2"]["sha256"] == pins["c3"]["sha256"]
                    and pins["c1"]["sha256"] == EXPECTED_C1["sha256"])
    if pins.get("c1") and pins.get("c2") and pins.get("c3") and not fixed_ok:
        fail("fixed point failed: C1=%s C2=%s C3=%s expected=%s" % (
            pins["c1"]["sha256"], pins["c2"]["sha256"], pins["c3"]["sha256"], EXPECTED_C1["sha256"]))
    print("fixed point: %s C1=%s C2=%s C3=%s" % (
        "PASS" if fixed_ok else "FAIL",
        (pins.get("c1") or {}).get("sha256", "")[:8], (pins.get("c2") or {}).get("sha256", "")[:8],
        (pins.get("c3") or {}).get("sha256", "")[:8]))

    # 5b. S38: LC_MAIN.stacksize for out+wide compiler targets is 128 MiB.
    stack_checks = {}
    for label, art in (("C1", c1), ("C2", c2), ("C3", c3)):
        if art.is_file():
            st = lc_main_stacksize(art)
            stack_checks[label] = st
            if st != EXPECTED_MAIN_STACK:
                fail("%s LC_MAIN stacksize %r != %r" % (label, st, EXPECTED_MAIN_STACK))
    print("LC_MAIN stacksize: C1=%s C2=%s C3=%s (expected %s)" % (
        stack_checks.get("C1"), stack_checks.get("C2"), stack_checks.get("C3"), EXPECTED_MAIN_STACK))

    # 6. Real option-a chain candidate.
    chain_rec = {"ok": False, "ran": False}
    if not stop_reasons and not failures and not args.skip_chain:
        before = s33.host_state()
        pre = s33.preflight_failures(before, args.free_min, args.swap_max_mb, args.load_max,
                                     thresholds["available_min"])
        if pre:
            stop_reasons.extend(["chain preflight refused: %s" % "; ".join(pre)])
        else:
            chain_dir = work / "chain"
            chain_report = work / "chain-report.json"
            cmd = [sys.executable, str(CHAIN), "option-a", "--c0", str(c0),
                   "--source", SOURCE_REL, "--fixture-manifest", args.fixture_manifest,
                   "--c1", str(c1), "--c2", str(c2), "--c3", str(c3),
                   "--output-dir", str(chain_dir), "--report", str(chain_report), "--json"]
            t0 = time.monotonic()
            timed_out = False
            try:
                proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=900)
                rc, stdout, stderr = proc.returncode, proc.stdout, proc.stderr
            except subprocess.TimeoutExpired:
                timed_out = True
                rc, stdout, stderr = None, "", "timeout after 900s"
            duration = round(time.monotonic() - t0, 2)
            after = s33.host_state()
            host_trace.append(after)
            report = {}
            if chain_report.is_file():
                try:
                    report = json.loads(chain_report.read_text(encoding="utf-8"))
                except Exception as exc:  # noqa: BLE001
                    report = {"parse_error": str(exc)}
            ch = report.get("chain", {}) or {}
            fixtures = report.get("fixtures", []) or []
            audit_apps = (report.get("audits", {}) or {}).get("apps", []) or []
            clean = report.get("clean_env", {}) or {}
            fixture_failures = 0
            for f in fixtures:
                comp_ok = bool((f.get("compile") or {}).get("ok"))
                audit_ok = bool((f.get("audit") or {}).get("ok"))
                run_ok = bool((f.get("run") or {}).get("ok"))
                matches = (f.get("run") or {}).get("matches", {}) or {}
                if not (comp_ok and audit_ok and run_ok and all(matches.get(k) for k in ("exit", "stdout", "stderr"))):
                    fixture_failures += 1
            stops = []
            if timed_out:
                stops.append("chain timeout after 900s")
            if after.get("free_percent") is not None and after["free_percent"] < s33.STOP_FREE_MIN:
                stops.append("free%% after chain %s < %s" % (after["free_percent"], s33.STOP_FREE_MIN))
            if after.get("swap_used_mb") is not None and after["swap_used_mb"] > s33.STOP_SWAP_MAX_MB:
                stops.append("swap used after chain %s MB > %s MB" % (after["swap_used_mb"], s33.STOP_SWAP_MAX_MB))
            if stops:
                stop_reasons.extend(stops)
            chain_hashes_ok = bool(
                ch.get("c1_sha256") == (pins.get("c1") or {}).get("sha256")
                and ch.get("c2_sha256") == (pins.get("c2") or {}).get("sha256")
                and ch.get("c3_sha256") == (pins.get("c3") or {}).get("sha256"))
            chain_ok = bool(
                rc == 0 and report.get("ok") and report.get("evidence_class") == "option-a-candidate-chain"
                and report.get("mock") is False and report.get("release_evidence") is False
                and ch.get("complete") is True and ch.get("fixed_point") is True
                and not report.get("errors") and fixture_failures == 0
                and len(fixtures) == 40 and len(audit_apps) == 40
                and all(bool(a.get("ok")) for a in audit_apps)
                and clean.get("all_path_isolated") is True
                and clean.get("forbidden_tools_resolvable") is False and chain_hashes_ok
                and not stops)
            chain_rec = {
                "ran": True,
                "command": "python3 " + " ".join(str(c) for c in cmd[1:]),
                "exit_status": rc,
                "duration_s": duration,
                "host_before": before,
                "host_after": after,
                "free_percent_before": before.get("free_percent"),
                "free_percent_after": after.get("free_percent"),
                "available_bytes_before": before.get("available_bytes"),
                "available_bytes_after": after.get("available_bytes"),
                "swap_used_mb_before": before.get("swap_used_mb"),
                "swap_used_mb_after": after.get("swap_used_mb"),
                "load_before": [before.get("load1"), before.get("load5"), before.get("load15")],
                "load_after": [after.get("load1"), after.get("load5"), after.get("load15")],
                "stop_reasons": stops,
                "report": "chain-report.json",
                "result": "PASS" if report.get("ok") else "FAIL",
                "ok_report": bool(report.get("ok")),
                "evidence_class": report.get("evidence_class"),
                "mock": report.get("mock"),
                "release_evidence": report.get("release_evidence"),
                "chain": {k: ch.get(k) for k in ("complete", "fixed_point", "stop_reason", "produced",
                                                 "c1_sha256", "c2_sha256", "c3_sha256")},
                "fixture_stage_runs": len(fixtures),
                "fixture_failures": fixture_failures,
                "apps_audited": len(audit_apps),
                "apps_all_ok": bool(audit_apps) and all(bool(a.get("ok")) for a in audit_apps),
                "clean_env": {"checks": len(clean.get("checks", []) or []),
                              "all_path_isolated": clean.get("all_path_isolated"),
                              "forbidden_tools_resolvable": clean.get("forbidden_tools_resolvable")},
                "errors": report.get("errors", []),
                "hashes_match_guarded": chain_hashes_ok,
                "stdout_tail": (stdout or "").strip()[-400:],
                "stderr_tail": (stderr or "").strip()[-400:],
                "ok": chain_ok,
            }
            print("chain: %s exit=%s duration=%ss fixtures=%d failures=%d apps=%d hashes_match=%s" % (
                "PASS" if chain_ok else "FAIL", rc, duration, len(fixtures), fixture_failures,
                len(audit_apps), chain_hashes_ok))
            if not chain_ok and not stops:
                fail("real option-a chain failed: %r" % {
                    k: chain_rec.get(k) for k in ("result", "evidence_class", "mock", "release_evidence",
                                                  "chain", "fixture_stage_runs", "fixture_failures",
                                                  "apps_audited", "apps_all_ok", "clean_env", "errors",
                                                  "hashes_match_guarded")})
    elif args.skip_chain:
        chain_rec = {"ran": False, "ok": False, "skipped": "--skip-chain"}

    # 7. Assemble rich source + wrapper.
    assembled = {"ok": False, "ran": False}
    asm_out = work / "rich-selfhost.themis"
    asm_report = work / "assembled.json"
    if not stop_reasons and not failures:
        proc = subprocess.run([sys.executable, str(ASSEMBLE), "--out", str(asm_out),
                               "--report", str(asm_report)], cwd=str(ROOT),
                              capture_output=True, text=True, timeout=300)
        asm = json.loads(asm_report.read_text()) if asm_report.is_file() else {}
        assembled = {
            "ran": True,
            "exit_status": proc.returncode,
            "assembled_bytes": asm.get("assembled_bytes"),
            "assembled_sha256": asm.get("assembled_sha256"),
            "assembled_lines": asm.get("assembled_lines"),
            "assembled_function_declarations": asm.get("assembled_function_declarations"),
            "wrapper_bytes": asm.get("wrapper_bytes"),
            "wrapper_functions": asm.get("wrapper_functions"),
            "rt_references": asm.get("rt_references"),
            "wrapper_calls_check_program": asm.get("wrapper_calls_check_program"),
            "wrapper_calls_compile_program": asm.get("wrapper_calls_compile_program"),
            "wrapper_streams_four": asm.get("wrapper_streams_four"),
            "wrapper_concatenates": asm.get("wrapper_concatenates"),
            "wrapper_cleans_temp": asm.get("wrapper_cleans_temp"),
            "rich_source_unchanged": asm.get("rich_source_unchanged"),
            "tier": asm.get("tier"),
            "out_bytes": asm_out.stat().st_size if asm_out.is_file() else None,
            "out_sha256": s33.sha256_file(asm_out) if asm_out.is_file() else None,
        }
        assembled["ok"] = bool(
            proc.returncode == 0 and asm.get("ok")
            and asm.get("assembled_bytes") == EXPECTED_ASSEMBLED["bytes"]
            and asm.get("assembled_sha256") == EXPECTED_ASSEMBLED["sha256"]
            and asm.get("assembled_lines") == EXPECTED_ASSEMBLED["lines"]
            and asm.get("assembled_function_declarations") == EXPECTED_ASSEMBLED["function_declarations"]
            and asm.get("wrapper_bytes") == EXPECTED_ASSEMBLED["wrapper_bytes"]
            and asm.get("wrapper_functions") == EXPECTED_ASSEMBLED["wrapper_functions"]
            and asm.get("wrapper_calls_compile_program") is True
            and asm.get("wrapper_calls_check_program") is True
            and asm.get("wrapper_streams_four") is True
            and asm.get("wrapper_concatenates") is True
            and asm.get("wrapper_cleans_temp") is True
            and asm.get("rich_source_unchanged") is True and asm.get("tier") == "641..900")
        print("assemble: %s assembled=%s B/%s fns sha=%s wrapper=%s fns/%s B" % (
            "PASS" if assembled["ok"] else "FAIL", assembled.get("assembled_bytes"),
            assembled.get("assembled_function_declarations"),
            (assembled.get("assembled_sha256") or "")[:8],
            len(assembled.get("wrapper_functions") or []), assembled.get("wrapper_bytes")))
        if not assembled["ok"]:
            fail("rich assembly pin mismatch: %r" % {k: assembled.get(k) for k in (
                "exit_status", "assembled_bytes", "assembled_sha256", "assembled_lines",
                "assembled_function_declarations", "wrapper_bytes", "wrapper_functions",
                "wrapper_calls_compile_program", "wrapper_streams_four", "wrapper_concatenates",
                "wrapper_cleans_temp", "rich_source_unchanged", "tier")})

    # 8. Rich compile (twice, determinism).
    rich_target = work / "rich-compiler.macho"
    rich_compile = {"ran": False, "ok": False, "runs": []}
    if assembled["ok"] and not stop_reasons and not failures:
        for run_name, out in (("first", rich_target), ("second", work / "rich-compiler-2.macho")):
            rec = do_step("rich_compile_" + run_name, c1, asm_out, out, "rich-compile-%s.resources.json" % run_name)
            run = add_run(rec, "rich_compile_" + run_name)
            c = dict(run)
            c["stderr_tail"] = (rec.get("stderr_tail") or "")[-400:]
            c["ok"] = bool(
                run.get("exit_status") == 0 and run.get("child", {}).get("exit_code") == 0
                and run.get("output_bytes") == EXPECTED_RICH_TARGET["bytes"]
                and run.get("output_sha256") == EXPECTED_RICH_TARGET["sha256"]
                and not run.get("stop_reasons"))
            rich_compile["runs"].append(c)
            print("rich compile %s: %s exit=%s bytes=%s sha=%s rss=%s wall=%ss free=%s->%s swap=%s->%sMB" % (
                run_name, "PASS" if c["ok"] else "FAIL", run.get("exit_status"),
                run.get("output_bytes"), (run.get("output_sha256") or "")[:8],
                run.get("child", {}).get("peak_rss_bytes"), run.get("duration_s"),
                run.get("free_percent_before"), run.get("free_percent_after"),
                run.get("swap_used_mb_before"), run.get("swap_used_mb_after")))
            if not c["ok"]:
                fail("rich compile %s failed: exit=%r bytes=%r sha=%s stderr=%r" % (
                    run_name, run.get("exit_status"), run.get("output_bytes"),
                    (run.get("output_sha256") or "")[:16], (rec.get("stderr_tail") or "")[-200:]))
        rich_compile["ran"] = True
        rich_compile["deterministic"] = bool(
            len(rich_compile["runs"]) == 2
            and rich_compile["runs"][0].get("output_sha256") == rich_compile["runs"][1].get("output_sha256")
            and rich_compile["runs"][0].get("output_bytes") == rich_compile["runs"][1].get("output_bytes"))
        rich_compile["ok"] = bool(rich_compile["runs"] and all(r["ok"] for r in rich_compile["runs"])
                                  and rich_compile["deterministic"])
        if not rich_compile["deterministic"]:
            fail("rich compile is not byte-deterministic across two runs")

    # 9. Rich target audit (900 tier).
    rich_audit = {"ran": False, "ok": False}
    if rich_target.is_file() and not stop_reasons and rich_compile.get("ok"):
        rich_target.chmod(0o755)
        a = s33.audit_target(rich_target, expected=EXPECTED_900)
        a["label"] = "rich-compiler"
        a["expected_geometry"] = EXPECTED_900
        a["ok"] = bool(a.get("tier_a0_ok"))
        rich_audit = a
        rich_audit["ran"] = True
        print("rich audit: %s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s dylibs=%r undefined=%r strings=%r source_findings=%s" % (
            "PASS" if rich_audit["ok"] else "FAIL", a.get("codesign_status"),
            a.get("tamper_status"), a.get("tamper_exec_returncode"), a.get("geometry_ok"),
            a.get("dylibs"), a.get("undefined_symbols"), a.get("artifact_string_findings"),
            a.get("source_scan_findings")))
        if not rich_audit["ok"]:
            fail("rich target audit failed: %r" % {k: a.get(k) for k in (
                "audit_overall_ok", "codesign_status", "tamper_status", "tamper_exec_returncode",
                "dylibs", "undefined_symbols", "artifact_string_findings", "geometry", "errors")})
    elif rich_target.is_file():
        rich_audit = {"ran": False, "ok": False, "skipped": "rich compile failed or stopped"}
    if rich_target.is_file():
        stack_checks["rich"] = lc_main_stacksize(rich_target)
        if stack_checks["rich"] != EXPECTED_MAIN_STACK:
            fail("rich LC_MAIN stacksize %r != %r" % (stack_checks["rich"], EXPECTED_MAIN_STACK))

    # 10. TIR validation + CLI smoke (clean env, 2048 MiB cap).
    tir = {"ran": False, "ok": False, "cases": [], "known_gaps": []}
    smoke = {"ran": False, "ok": False, "cases": []}
    full = {"ran": False, "ok": False, "cases": []}
    syn_check = {"ran": False, "ok": False, "cases": []}
    if rich_target.is_file() and not stop_reasons and rich_compile.get("ok") and rich_audit.get("ok"):
        run_dir = work / "tir"
        run_dir.mkdir(parents=True, exist_ok=True)
        env = clean_env(run_dir)
        host_before = s33.host_state()

        def compile_case(name, module, exp_bytes, exp_sha, mode, normalize=True):
            module_path = ROOT / module
            src_sha = s33.sha256_file(module_path) if module_path.is_file() else None
            out = run_dir / (name + ".tir.json")
            for p in run_dir.glob(name + ".tir.json*"):
                p.unlink()
            rec = run_cli(rich_target, ["compile", module, "-o", out], ROOT, env,
                          run_dir / (name + ".resources.json"), "tir_" + name)
            for s in rec["stop_reasons"]:
                stop_reasons.append("tir %s: %s" % (name, s))
            data = out.read_bytes() if out.is_file() else b""
            temps = sorted(p.name for p in run_dir.glob(name + ".tir.json.s37*"))
            case = {
                "name": name, "module": module, "module_sha256": src_sha, "mode": mode,
                "exit_status": rec["exit_status"], "duration_s": rec["duration_s"],
                "rss_bytes": rec["child"].get("peak_rss_bytes"),
                "output_bytes": len(data), "output_sha256": s33.sha256_file(out) if out.is_file() else None,
                "expected_bytes": exp_bytes, "expected_sha256": exp_sha,
                "temp_leftovers": temps,
                "clean_env": True,
                "json_parse": False, "stage0_exit": None, "stage0_stderr_tail": "",
                "tir_diffs": None, "ok": False,
            }
            parsed = None
            try:
                parsed = json.loads(data.decode("utf-8")) if data else None
                case["json_parse"] = isinstance(parsed, dict)
            except Exception as exc:  # noqa: BLE001
                case["json_error"] = str(exc)
            s0 = subprocess.run([str(THEMIS_LOWER), "--json", str(module)], cwd=str(ROOT),
                                capture_output=True, text=True, timeout=120)
            case["stage0_exit"] = s0.returncode
            case["stage0_stderr_tail"] = (s0.stderr or "").strip()[-300:]
            base_ok = bool(
                rec["exit_status"] == 0 and rec["child"].get("exit_code") == 0
                and len(data) == exp_bytes and case["output_sha256"] == exp_sha
                and case["json_parse"] and not temps)
            if mode in ("strict", "normalized"):
                try:
                    s0_doc = json.loads(s0.stdout) if s0.returncode == 0 else None
                except Exception:  # noqa: BLE001
                    s0_doc = None
                if isinstance(parsed, dict) and isinstance(s0_doc, dict):
                    case["tir_diffs"] = tir_diffs(parsed, s0_doc, normalize_obligations=(mode == "normalized"))
                    stage_ok = bool(s0.returncode == 0 and case["tir_diffs"] == []
                                    and parsed.get("module", {}).get("conversion_relations") == [])
                else:
                    stage_ok = False
                case["ok"] = bool(base_ok and stage_ok)
            elif mode == "json_only":
                keys = list(parsed.keys()) if isinstance(parsed, dict) else []
                mod = parsed.get("module", {}) if isinstance(parsed, dict) else {}
                shape_ok = bool(isinstance(parsed, dict) and keys == TIR_REQUIRED_TOP
                                and list(mod.keys()) == TIR_REQUIRED_MODULE
                                and isinstance(mod.get("functions"), list) and mod.get("functions")
                                and isinstance(mod.get("runtime_checks"), list))
                case["shape_ok"] = shape_ok
                case["stage0_rejects_module"] = bool(s0.returncode != 0)
                case["ok"] = bool(base_ok and shape_ok and s0.returncode != 0)
            case["stop_reasons"] = rec["stop_reasons"]
            return case

        for name, module, eb, es in TIR_STRICT:
            tir["cases"].append(compile_case(name, module, eb, es, "strict"))
        for name, module, eb, es in TIR_NORMALIZED:
            tir["cases"].append(compile_case(name, module, eb, es, "normalized"))
        for name, module, eb, es in TIR_JSON_ONLY:
            tir["cases"].append(compile_case(name, module, eb, es, "json_only"))
        for c in tir["cases"]:
            if not c["ok"]:
                fail("TIR case %s failed: exit=%r bytes=%r sha=%s json=%s stage0=%r diffs=%r temps=%r" % (
                    c["name"], c["exit_status"], c["output_bytes"], c["output_sha256"],
                    c["json_parse"], c["stage0_exit"], c["tir_diffs"], c["temp_leftovers"]))
            print("TIR %-14s %s mode=%-10s bytes=%s sha=%s step0_exit=%s diffs=%s" % (
                c["name"], "PASS" if c["ok"] else "FAIL", c["mode"], c["output_bytes"],
                (c["output_sha256"] or "")[:8], c["stage0_exit"],
                "n/a" if c["tir_diffs"] is None else len(c["tir_diffs"])))

        # S38: full-source compile via the rich target (128 MiB LC_MAIN stack,
        # 32 MiB wrapper stream buffer). (a) the recorded R6.7 rich source from
        # git 48176bf9 must reproduce the stage1==stage2 fixed-point TIR digest
        # aea6d736...; (b) the patched S38 source compiles to its new TIR.
        old_src = run_dir / "compiler-old.themis"
        gitproc = subprocess.run(["git", "-C", str(ROOT), "show",
                                  EXPECTED_FULL_OLD["revision"] + ":selfhost/compiler.themis"],
                                 capture_output=True, timeout=120)
        old_src.write_bytes(gitproc.stdout)
        for case_name, src_path, exp, label in (
                ("recorded_r67", old_src, EXPECTED_FULL_OLD,
                 "recorded 48176bf9:selfhost/compiler.themis"),
                ("patched_s38", RICH, EXPECTED_FULL_NEW, "selfhost/compiler.themis")):
            out = run_dir / (case_name + ".tir.json")
            for p in run_dir.glob(case_name + ".tir.json*"):
                p.unlink()
            rec = run_cli(rich_target, ["compile", str(src_path), "-o", str(out)], ROOT, env,
                          run_dir / (case_name + ".resources.json"), "full_" + case_name,
                          timeout=600, cap_label=HEAVY_CAP_LABEL)
            for sr in rec["stop_reasons"]:
                stop_reasons.append("full %s: %s" % (case_name, sr))
            data = out.read_bytes() if out.is_file() else b""
            temps = sorted(p.name for p in run_dir.glob(case_name + ".tir.json.s37*"))
            tc = {"name": case_name, "source": label,
                  "source_bytes": src_path.stat().st_size if src_path.is_file() else None,
                  "source_sha256": s33.sha256_file(src_path) if src_path.is_file() else None,
                  "exit_status": rec["exit_status"], "duration_s": rec["duration_s"],
                  "rss_bytes": rec["child"].get("peak_rss_bytes"),
                  "child_exit_code": rec["child"].get("exit_code"),
                  "output_bytes": len(data),
                  "output_sha256": s33.sha256_file(out) if out.is_file() else None,
                  "expected_bytes": exp["tir_bytes"], "expected_sha256": exp["tir_sha256"],
                  "expected_source_sha256": exp["source_sha256"],
                  "temp_leftovers": temps, "tir_check_exit": None,
                  "tir_check_digest": None, "ok": False}
            if out.is_file():
                tcp = subprocess.run([str(ROOT / "compiler/target/release/tir-check"), "--document",
                                      str(out), "--json"], cwd=str(ROOT), capture_output=True,
                                     text=True, timeout=300)
                tc["tir_check_exit"] = tcp.returncode
                try:
                    tcd = json.loads(tcp.stdout)
                    tc["tir_check_ok"] = bool(tcd.get("ok"))
                    tc["tir_check_codes"] = tcd.get("diagnostic_codes")
                    # tir-check --json nests the canonical digest envelope:
                    # {"digest":{"canonicalization_version":...,"digest":...,"hash_algorithm":...}}
                    tc["tir_check_digest"] = (tcd.get("digest") or {}).get("digest")
                except Exception as exc:  # noqa: BLE001
                    tc["tir_check_stderr_tail"] = "%s: %s" % (exc, (tcp.stderr or "").strip()[-200:])
            tc["ok"] = bool(
                rec["exit_status"] == 0 and rec["child"].get("exit_code") == 0
                and not rec["stop_reasons"] and len(data) == exp["tir_bytes"]
                and tc["output_sha256"] == exp["tir_sha256"]
                and tc["source_sha256"] == exp["source_sha256"]
                and not temps and tc.get("tir_check_exit") == 0
                and tc.get("tir_check_ok") is True and tc.get("tir_check_codes") == []
                and tc["tir_check_digest"] == exp["tir_check_digest"])
            full["cases"].append(tc)
            if not tc["ok"]:
                fail("full-source compile %s failed: exit=%r child=%r bytes=%r sha=%s source_sha=%s temps=%r tir_check=%r digest=%r" % (
                    case_name, rec["exit_status"], rec["child"].get("exit_code"), len(data),
                    (tc["output_sha256"] or "")[:16], (tc["source_sha256"] or "")[:16], temps,
                    tc.get("tir_check_exit"), tc.get("tir_check_digest")))
            print("full-source %-12s %s exit=%s bytes=%s sha=%s rss=%s wall=%ss tir_check=%s digest=%s" % (
                case_name, "PASS" if tc["ok"] else "FAIL", rec["exit_status"], len(data),
                (tc["output_sha256"] or "")[:8], tc["rss_bytes"], rec["duration_s"],
                tc.get("tir_check_exit"), str(tc.get("tir_check_digest") or "")[:8]))
        full["ran"] = True
        full["ok"] = bool(len(full["cases"]) == 2 and all(c["ok"] for c in full["cases"]))
        full["host_before"] = host_before
        full["host_after"] = s33.host_state()
        host_trace.append(full["host_after"])
        tir["full_source"] = full

        # Known gap: compile_program accepts a TYP-RETURN-MISMATCH module.
        te_src = run_dir / "type_error.themis"
        te_src.write_text(TYPE_ERROR_SOURCE, encoding="utf-8")
        te_out = run_dir / "type_error.tir.json"
        for p in run_dir.glob("type_error.tir.json*"):
            p.unlink()
        te = run_cli(rich_target, ["compile", str(te_src), "-o", te_out], ROOT, env,
                     run_dir / "type_error.resources.json", "known_gap_compile")
        te_check = run_cli(rich_target, ["check", str(te_src), "-o", run_dir / "type_error.check.json"],
                           ROOT, env, run_dir / "type_error.check.resources.json", "known_gap_check")
        te_chk_text = ""
        try:
            te_chk_text = (run_dir / "type_error.check.json").read_text(encoding="utf-8")
        except OSError:
            pass
        known = {
            "name": "type_error_compile_accepted",
            "module_sha256": s33.sha256_file(te_src),
            "compile_exit_status": te["exit_status"],
            "compile_output_bytes": te_out.stat().st_size if te_out.is_file() else None,
            "compile_output_sha256": s33.sha256_file(te_out) if te_out.is_file() else None,
            "compile_temp_leftovers": sorted(p.name for p in run_dir.glob("type_error.tir.json.s37*")),
            "check_exit_status": te_check["exit_status"],
            "check_reports_typ_return_mismatch": ("TYP-RETURN-MISMATCH" in te_chk_text),
            "check_output_bytes": (run_dir / "type_error.check.json").stat().st_size
            if (run_dir / "type_error.check.json").is_file() else None,
            "note": "S38 compile/check contract: rich compile_program is a syntax->TIR emitter with no typechecker (same contract as the rich launcher); check_program is a separate R6 checker. stage0 themis-lower --json and themis-build run the V1 typechecker before lowering and reject TYP-RETURN-MISMATCH (exit 1), so rich compile is not yet stage0-pipeline-equivalent for ill-typed modules. Option A compile intentionally mirrors compile_program; gating it on check_program is NOT done because the R6 checker has false positives on stage0-accepted modules (text_concat reports TYP-MISMATCH expected Int found <error> because it does not know builtin text_len). The TIR backend is still stage0/LLVM, which re-checks types.",
        }
        known["ok"] = bool(te["exit_status"] == 0 and te_out.is_file()
                           and known["check_reports_typ_return_mismatch"])
        tir["known_gaps"].append(known)
        if not known["ok"]:
            fail("known-gap probe changed unexpectedly: %r" % {k: known.get(k) for k in (
                "compile_exit_status", "compile_output_bytes", "check_exit_status",
                "check_reports_typ_return_mismatch")})
        print("known gap: type-error compile exit=%s bytes=%s; check TYP-RETURN-MISMATCH=%s" % (
            known["compile_exit_status"], known["compile_output_bytes"],
            known["check_reports_typ_return_mismatch"]))

        # CLI smoke: check mode + negatives.
        ok_src = run_dir / "smoke_ok.themis"
        bad_src = run_dir / "smoke_bad.themis"
        syn_src = run_dir / "syn.themis"
        ok_src.write_text(SMOKE_OK_SOURCE, encoding="utf-8")
        bad_src.write_text(SMOKE_BAD_SOURCE, encoding="utf-8")
        syn_src.write_text(SYN_SOURCE, encoding="utf-8")

        def smoke_case(name, argv, expect_exit, out=None, exact_json=None,
                       expect_bytes=None, expect_sha=None, expect_stderr=None,
                       no_output=False, no_temps=False):
            if out is not None and out.exists():
                out.unlink()
            rec = run_cli(rich_target, argv, ROOT, env, run_dir / ("smoke_" + name + ".resources.json"),
                          "smoke_" + name)
            for s in rec["stop_reasons"]:
                stop_reasons.append("smoke %s: %s" % (name, s))
            data = out.read_bytes() if (out is not None and out.is_file()) else b""
            temps = sorted(p.name for p in run_dir.glob((out.name if out is not None else name) + ".s37*"))
            c = {"name": name, "argv": [str(a) for a in argv], "clean_env": True,
                 "exit_status": rec["exit_status"], "expected_exit": expect_exit,
                 "duration_s": rec["duration_s"], "rss_bytes": rec["child"].get("peak_rss_bytes"),
                 "stderr_tail": rec["stderr_tail"], "temp_leftovers": temps, "ok": False}
            good = bool(rec["exit_status"] == expect_exit and not rec["stop_reasons"])
            if out is not None:
                c["output_bytes"] = len(data)
                c["output_sha256"] = s33.sha256_file(out) if out.is_file() else None
                if no_output:
                    good = good and not out.is_file()
                else:
                    good = good and out.is_file() and len(data) == expect_bytes and c["output_sha256"] == expect_sha
                    if exact_json is not None:
                        good = good and data.decode("utf-8", "replace") == exact_json
            if expect_stderr is not None:
                good = good and (expect_stderr in rec["stderr_tail"])
            if no_temps:
                good = good and not temps
            c["ok"] = good
            return c

        # check valid: exact 73 B JSON
        c_ok = smoke_case("check_ok", ["check", str(ok_src), "-o", run_dir / "smoke_check_ok.json"],
                          expect_exit=0, out=run_dir / "smoke_check_ok.json", exact_json=SMOKE_OK_JSON,
                          expect_bytes=73, expect_sha=SMOKE_OK_SHA, no_temps=True)
        # check type error: 548 B JSON with TYP-RETURN-MISMATCH
        c_bad = smoke_case("check_bad", ["check", str(bad_src), "-o", run_dir / "smoke_check_bad.json"],
                           expect_exit=0, out=run_dir / "smoke_check_bad.json",
                           expect_bytes=548, expect_sha=SMOKE_BAD_SHA, no_temps=True)
        try:
            parsed_bad = json.loads((run_dir / "smoke_check_bad.json").read_text(encoding="utf-8"))
            c_bad["diagnostic_codes"] = parsed_bad.get("diagnostic_codes")
            c_bad["ok"] = bool(c_bad["ok"] and parsed_bad.get("ok") is False
                               and parsed_bad.get("diagnostic_codes") == ["TYP-RETURN-MISMATCH"])
        except Exception as exc:  # noqa: BLE001
            c_bad["parse_error"] = str(exc)
            c_bad["ok"] = False
        # compile SYN error: exit 1, no output, temps cleaned, ERROR: SYN on stderr
        c_syn = smoke_case("compile_syn", ["compile", str(syn_src), "-o", run_dir / "smoke_syn.tir.json"],
                           expect_exit=1, out=run_dir / "smoke_syn.tir.json", no_output=True,
                           expect_stderr="ERROR: SYN", no_temps=True)
        # compile missing source: exit 1, no output
        c_miss = smoke_case("compile_missing_source",
                            ["compile", str(run_dir / "does_not_exist.themis"), "-o",
                             run_dir / "smoke_missing.tir.json"],
                            expect_exit=1, out=run_dir / "smoke_missing.tir.json", no_output=True,
                            no_temps=True)
        # no arguments: exit 1
        c_noargs = smoke_case("no_args", [], expect_exit=1)
        smoke["cases"] = [c_ok, c_bad, c_syn, c_miss, c_noargs]

        # S38: check_program SYN cases are clean after the approved Patch A
        # (diagnostic JSON, exit 0, no SIGSEGV); compile still returns
        # ERROR: SYN, exit 1, no output and no temp leftovers.
        syn_dir = run_dir / "syn"
        syn_dir.mkdir(parents=True, exist_ok=True)
        ret_at_src = syn_dir / "ret_at.themis"
        ret_at_src.write_text(RET_AT_SOURCE, encoding="utf-8")
        for nm, rel, code in SYN_CHECKS:
            src = ret_at_src if rel is None else (ROOT / rel)
            for p in syn_dir.glob(nm + ".check.json*"):
                p.unlink()
            out = syn_dir / (nm + ".check.json")
            rec = run_cli(rich_target, ["check", str(src), "-o", str(out)], ROOT, env,
                          syn_dir / (nm + ".resources.json"), "syn_check_" + nm)
            for sr in rec["stop_reasons"]:
                stop_reasons.append("syn check %s: %s" % (nm, sr))
            data = out.read_text(encoding="utf-8") if out.is_file() else ""
            c = {"name": "check_" + nm, "source": rel or "generated ret @",
                 "mode": "check", "expected_code": code, "exit_status": rec["exit_status"],
                 "expected_exit": 0, "duration_s": rec["duration_s"],
                 "rss_bytes": rec["child"].get("peak_rss_bytes"),
                 "child_exit_code": rec["child"].get("exit_code"),
                 "child_signal": rec["child"].get("signal"),
                 "stderr_tail": rec["stderr_tail"],
                 "temp_leftovers": sorted(p.name for p in syn_dir.glob(nm + ".check.json.s37*")),
                 "output_bytes": len(data.encode("utf-8")), "diagnostic_codes": None, "ok": False}
            try:
                parsed = json.loads(data) if data else None
                c["diagnostic_codes"] = parsed.get("diagnostic_codes") if isinstance(parsed, dict) else None
                c["json_ok"] = bool(isinstance(parsed, dict) and parsed.get("ok") is False)
            except Exception as exc:  # noqa: BLE001
                c["json_error"] = str(exc)
            c["ok"] = bool(rec["exit_status"] == 0 and rec["child"].get("exit_code") == 0
                           and not rec["stop_reasons"] and c.get("json_ok")
                           and c["diagnostic_codes"] == [code]
                           and not c["temp_leftovers"] and "SIGSEGV" not in (rec["stderr_tail"] or ""))
            syn_check["cases"].append(c)
            if not c["ok"]:
                fail("SYN check %s failed: exit=%r child=%r codes=%r stderr=%r temps=%r" % (
                    nm, rec["exit_status"], rec["child"], c["diagnostic_codes"],
                    rec["stderr_tail"], c["temp_leftovers"]))
            print("syn check         %-24s %s exit=%s codes=%s bytes=%s" % (
                nm, "PASS" if c["ok"] else "FAIL", rec["exit_status"],
                c["diagnostic_codes"], c["output_bytes"]))
            # compile mode on the same malformed source
            for p in syn_dir.glob(nm + ".compile.json*"):
                p.unlink()
            cout = syn_dir / (nm + ".compile.json")
            crec = run_cli(rich_target, ["compile", str(src), "-o", str(cout)], ROOT, env,
                           syn_dir / (nm + ".compile.resources.json"), "syn_compile_" + nm)
            for sr in crec["stop_reasons"]:
                stop_reasons.append("syn compile %s: %s" % (nm, sr))
            cc = {"name": "compile_" + nm, "source": rel or "generated ret @",
                  "mode": "compile", "exit_status": crec["exit_status"], "expected_exit": 1,
                  "expected_stderr": "ERROR: SYN", "stderr_tail": crec["stderr_tail"],
                  "output_exists": cout.is_file(),
                  "temp_leftovers": sorted(p.name for p in syn_dir.glob(nm + ".compile.json.s37*")),
                  "ok": False}
            cc["ok"] = bool(crec["exit_status"] == 1 and not cout.is_file()
                            and not crec["stop_reasons"] and "ERROR: SYN" in (crec["stderr_tail"] or "")
                            and not cc["temp_leftovers"])
            syn_check["cases"].append(cc)
            if not cc["ok"]:
                fail("SYN compile %s failed: exit=%r output=%r stderr=%r temps=%r" % (
                    nm, crec["exit_status"], cout.is_file(), crec["stderr_tail"], cc["temp_leftovers"]))
            print("syn compile       %-24s %s exit=%s stderr=%r" % (
                nm, "PASS" if cc["ok"] else "FAIL", crec["exit_status"],
                (crec["stderr_tail"] or "")[-60:]))
        syn_check["ran"] = True
        syn_check["ok"] = bool(len(syn_check["cases"]) == 2 * len(SYN_CHECKS)
                               and all(c["ok"] for c in syn_check["cases"]))
        smoke["ran"] = True
        smoke["ok"] = all(c["ok"] for c in smoke["cases"])
        for c in smoke["cases"]:
            if not c["ok"]:
                fail("smoke %s failed: exit=%r expected=%r bytes=%r stderr=%r temps=%r" % (
                    c["name"], c["exit_status"], c["expected_exit"], c.get("output_bytes"),
                    c["stderr_tail"], c["temp_leftovers"]))
            print("smoke %-22s %s exit=%s out=%s%s" % (
                c["name"], "PASS" if c["ok"] else "FAIL", c["exit_status"],
                c.get("output_bytes"), (" codes=" + repr(c.get("diagnostic_codes"))) if c.get("diagnostic_codes") else ""))
        smoke["host_before"] = host_before
        smoke["host_after"] = s33.host_state()
        host_trace.append(smoke["host_after"])
        tir["ran"] = True
        tir["syn_check"] = syn_check
        tir["ok"] = bool(all(c["ok"] for c in tir["cases"]) and all(g["ok"] for g in tir["known_gaps"])
                         and full.get("ok") and syn_check.get("ok"))
    elif rich_target.is_file():
        tir = {"ran": False, "ok": False, "skipped": "rich compile/audit failed or stopped"}
        smoke = {"ran": False, "ok": False, "skipped": "rich compile/audit failed or stopped"}

    ok = bool(
        not failures and not stop_reasons and fixed_ok and chain_rec.get("ok")
        and assembled.get("ok") and rich_compile.get("ok") and rich_audit.get("ok")
        and tir.get("ok") and smoke.get("ok"))
    results = {
        "schema": "themis.option_a_s38_guarded_results.v1",
        "ok": ok,
        "slice": "S38 checker-safety Patch A, out+wide LC_MAIN 128 MiB stack, 32 MiB wrapper stream buffer, full-source TIR matching the recorded R6.7 fixed-point digest, SYN-check smoke; fixed point/audit/chain/TIR validation",
        "host": {"before": host0, "trace": host_trace,
                 "free_percent": "%s-%s" % (min([h.get("free_percent", 100) for h in host_trace if h]),
                                            max([h.get("free_percent", 0) for h in host_trace if h])),
                 "swap_used_mb": sorted({h.get("swap_used_mb") for h in host_trace if h}),
                 "load1_range": [min([h.get("load1", 0) for h in host_trace if h]),
                                 max([h.get("load1", 0) for h in host_trace if h])]},
        "static": static,
        "pins": pins,
        "expected": {"c0_prime": EXPECTED_C0, "c1": EXPECTED_C1,
                     "rich_target": EXPECTED_RICH_TARGET, "tier_280": EXPECTED_280,
                     "tier_900": EXPECTED_900, "main_stack": EXPECTED_MAIN_STACK,
                     "full_old": EXPECTED_FULL_OLD, "full_new": EXPECTED_FULL_NEW},
        "stack_checks": stack_checks,
        "guarded_runs": guarded_runs,
        "audits": audits,
        "fixed_point": {"ok": fixed_ok, "c1": (pins.get("c1") or {}).get("sha256"),
                        "c2": (pins.get("c2") or {}).get("sha256"),
                        "c3": (pins.get("c3") or {}).get("sha256"),
                        "expected": EXPECTED_C1["sha256"]},
        "chain": chain_rec,
        "assembled": assembled,
        "rich_compile": rich_compile,
        "rich_audit": rich_audit,
        "tir_validation": tir,
        "full_source": full,
        "syn_check": syn_check,
        "smoke": smoke,
        "known_limitations": [
            "TIR backend is still stage0/LLVM: the rich target only produces TIR JSON; it does not emit native code.",
            "compile/check separation: compile_program emits TIR (exit 0) for a TYP-RETURN-MISMATCH module, check_program reports TYP-RETURN-MISMATCH; stage0 themis-lower/themis-build run the V1 typechecker before lowering and reject it. Option A compile mirrors rich compile_program (no check gate); rich check_program has false positives on stage0-accepted modules (text_concat: TYP-MISMATCH expected Int found <error>, builtin text_len not known to R6).",
            "Rich coverage.obligations semantics are unchanged (Patch B not landed): for effect-bearing modules rich reports absent where stage0 reports proven (text_concat, hello_write are normalized, not strict).",
            "records_simple.themis is rejected by stage0 for an effect-set rule rich compile_program does not apply (rich check_program does report EFX-OUTSIDE-SET); its rich TIR is validated for JSON shape/order only.",
            "LC_MAIN.stacksize = 128 MiB only for out+wide targets (rt_output_* + >250 functions: C1/C2/C3 and the rich target); other targets keep the default 8 MiB stack (all S31-S36 target pins and output_sink cf8f1512 unchanged).",
            "Wrapper: input source limited to 1 MiB (s37_pow2_text(20)), each TIR stream to a 32 MiB copy buffer (s37_pow2_text(25)); paths to 1023 B (argv) and 255 B (open/unlink stack copy); out_span=0 (no span sidecar); streams concatenated without an atomic rename (a copy failure can leave a partial <out> and exits 1).",
            "Exports remain internal (check_program/compile_program are ordinary internal functions; no export_table dispatch); full V1/imports/stdlib pending; R7/R8 pending; release_evidence=false.",
            "Selfhost records stale: after Patch A the rich source is 406,185 B sha c2f1f595..., so tests/selfhost README/RESULTS fixed-point TIR/object/span-sidecar digests and the R6.7 aggregate digest 145363b0.../TIR aea6d736... describe the pre-Patch-A source; the new self-compile TIR is 26,433,726 B sha 52484409....",
        ],
        "failures": failures,
        "stop_reasons": stop_reasons,
        "qualification": "Candidate/experimental Option A subset evidence only; release_evidence=false; R7/R8 pending. C0' (stage0/clang seed) is used only to produce C1; C1/C2/C3 and the rich target are Tier A0 audited. TIR parity with stage0 is demonstrated for the listed modules; the TIR backend remains stage0/LLVM.",
        "notes": [
            "S38 Option A-side changes: LC_MAIN.stacksize=128 MiB for out+wide targets (g_out.stack; emit_image_wide 4th LC_MAIN word); rich wrapper stream copy buffer 32 MiB (s37_pow2_text(25)); non-out+wide targets byte-identical (S31-S36 target pins and the S37 output_sink fixture target cf8f1512 unchanged; revalidated separately).",
            "S38 rich-source Patch A (approved; selfhost/src/50_checker.themis): ck_stmts progress guard, ck_string unterminated-string diagnostic + advance past line (no rewind to 0), ck_atom unknown-token diagnostic + advance 1, ck_let missing-= diagnostic. Valid-module TIR is byte-identical to S37 for all nine TIR cases; check_program is clean on malformed input.",
            "Rich target compile: C1 compile of the patched assembled source at 3072 MiB, twice; 15,007,744 B sha 33084585...; audit clean (900-tier geometry, tamper -9, no dylibs/undefined/artifact strings, 0 source findings, LC_MAIN stacksize 128 MiB).",
            "Full-source compile: the rich target compiles the recorded R6.7 source (404,716 B sha 145363b0...) to 26,397,790 B sha aea6d736... (matches the recorded stage1==stage2 fixed-point TIR digest) and the patched S38 source (406,185 B sha c2f1f595...) to 26,433,726 B sha 52484409...; both pass tir-check --document, exit 0, no temp leftovers.",
            "TIR parity: strict deep equality with stage0 themis-lower after ignoring root source_revision (selfhost-sb0.1:<module id> vs sha256:<source hash>) and the rich-only empty module.conversion_relations array; coverage.obligations normalized for effect-bearing modules as described.",
            "The focus fixture tests/selfcontained/option_a/output_sink.themis (193 B exact content, bad-path/bad-handle/unlink error codes, target pin cf8f1512, LC_MAIN stacksize 0) is checked by run_option_a_s38_test.py (OPTION-A-S38-RESULTS.json).",
        ],
    }
    results = s33._sanitize_paths(results, [(str(work), "./work"), (str(ROOT), "."),
                                            (str(c0), "./work/c0/option-a-compiler")])
    if args.write_results:
        path = HERE / args.results_file
        path.write_text(json.dumps(results, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print("wrote %s" % path.relative_to(ROOT))
    print("option A S38 guarded: %s (%d failures, %d stop reasons)" % (
        "PASS" if ok else "FAIL", len(failures), len(stop_reasons)))
    if failures:
        for m in failures:
            print("  FAIL: " + m)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
