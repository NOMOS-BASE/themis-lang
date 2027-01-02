#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A S36 tests: generic stack fixes that unblock the rich compile.

S36 changed S (still 280 functions; existing function bodies only) in two
generic ways, with no new functions and no change to emitted code for any
existing source:

  1. Whole-source existence flags (`hasrt`, `hasrec`, `ext`) in
     `g_compile_source` are checked line by line through the new `g_find_line`,
     which replaces the dead `sha_next_w` (SHA-256's message schedule was
     inlined in S34). `g_find_text` remains for single lines and tables.
     The S35 8-position batching made scans of ~50 KB probes stack-safe, but a
     ~406 KB source that mentions `rt_argc` only at the end needed ~50.6K
     frames (~13 MB) and crashed in the 8 MiB main-thread stack.
  2. `g_emit_chunk` no longer keeps one large frame per skipped body line;
     the new small-frame `g_emit_next_hdr` (replacing the dead
     `g_emit_fn_at`) advances to the next function header, so `g_emit_chunk`
     recurses once per header instead of once per source line. The 6,242-line
     rich source exceeded the old skip-walk depth (~4,600 lines at ~1.6 KB per
     frame before crash); the two dead legacy sequential emitters
     (`g_emit_functions`, `g_emit_fn_line`) were reduced to stubs so S stays
     at 280 functions.

This runner verifies the fixes without compiling the rich source itself
(that is `run_option_a_s36_guarded.py`, ~25 s / ~1.3 GB):

  - S pins (142,676 B / 2,461 lines / 280 functions, sha 872578d4...), the
    fix markers, absence of the old whole-source `g_find_text` flag scans, and
    that the dead legacy emitters are stubs;
  - the rich `selfhost/compiler.themis` pin is unchanged (404,716 B / 6,242
    lines / 860 declarations, sha 145363b0...);
  - `scripts/build_rich_option_a.py` deterministically assembles the rich
    source + generated `themis_main` wrapper (406,594 B / 6,277 lines / 864
    declarations, sha eb2f8f32...; wrapper 4 functions / 1,878 B; references
    all four rt_* names; calls check_program; no compile_program call yet);
  - three synthetic probes compile with the S36 C1 under a 2048 MiB cap after
    host preflight:
      * scan_end  - 400,836 B / 413 lines, rt_* names only at the end
                    (reproduces the whole-source scan crash);
      * lines_end - 43,836 B / 6,213 lines, rt_* names only at the end
                    (reproduces the per-line skip-walk crash);
      * scan_top  - the same 400,836 B content with rt_* at the top
                    (the control that already compiled before the fixes);
    `scan_end` and `lines_end` both compile to the same 1,064,960 B big-tier
    target pin d36099eb... (comment-only differences do not change emitted
    code); `scan_top` compiles to da44691f... (different function order).
    `scan_end` is compiled twice to check byte determinism.

Heavy compiles run serially through `themis-run --memory-preflight refuse
--memory-metric rss --memory-limit 2048MiB --resource-report` after the same
host preflight as S33b/S34/S35 (free% >= 55, swap <= 2000 MB, load1 <= 4,
available >= limit + max(512 MiB, limit/4)). Candidate/experimental slice;
release_evidence remains false; R7/R8 remain pending.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run_option_a_s33_test as s33  # noqa: E402

ROOT = s33.ROOT
SOURCE = s33.SOURCE
RICH = ROOT / "selfhost" / "compiler.themis"
ASSEMBLE = "scripts/build_rich_option_a.py"
CAP_LABEL = "2048MiB"
CAP_BYTES = 2147483648

EXPECTED_SOURCE = {
    "bytes": 142676,
    "sha256": "872578d4b54e40c48762ce70e217f906b542af4b16ccab6239ba74066c9bcb6e",
    "lines": 2461,
    "functions": 280,
}
EXPECTED_RICH = {
    "bytes": 404716,
    "sha256": "145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346",
    "lines": 6242,
    "function_declarations": 860,
    "export_fn": 2,
}
EXPECTED_ASSEMBLED = {
    "bytes": 406594,
    "sha256": "eb2f8f32ffc6fd30b9adf31087171416d4661bc08e5695e2fc2a3060c53498e7",
    "lines": 6277,
    "function_declarations": 864,
    "wrapper_bytes": 1878,
}
EXPECTED_PROBES = {
    "scan_end": {"bytes": 400836, "lines": 413,
                 "sha256": "fa94156967deeeec4497576cd951c6bbdd6a614244825493805393195f2fa09e",
                 "target_bytes": 1064960,
                 "target_sha256": "d36099eb200ef13101b2fcc4f4e422f588eda2043860d97aaeaf2fd81f07162d"},
    "lines_end": {"bytes": 43836, "lines": 6213,
                  "sha256": "e7a4a1328d175354a62a4e6b19f96bc0ea85e0ebaed6fea872869c2a2b7f99c7",
                  "target_bytes": 1064960,
                  "target_sha256": "d36099eb200ef13101b2fcc4f4e422f588eda2043860d97aaeaf2fd81f07162d"},
    "scan_top": {"bytes": 400836, "lines": 413,
                 "sha256": "efaaeb28835ae1abbb21bb434acc48d4cc7cf1771e525a2de3539d5a89b52c6d",
                 "target_bytes": 1064960,
                 "target_sha256": "da44691f7e3ed67b786b49d14dcb5742bba0bc30315010092b79bc0f5f250f31"},
}

S36_MARKERS = [
    # whole-source flags now line-based
    "fn g_find_line (t: Text, lit: Text, pos: Int, allocator heap: Allocator) -> Int effects memory_mutate do",
    'let hasrt: Bool = g_find_line(src, "rt_", 0, heap) ge 0',
    'let hasrec: Bool = (text_len(tabs.rtab) gt 0) or (g_find_line(src, "record ", 0, heap) ge 0)',
    'let ext: Bool = (g_find_line(src, "rt_argc", 0, heap) ge 0) or (g_find_line(src, "rt_argv_into", 0, heap) ge 0) or (g_find_line(src, "rt_read_file", 0, heap) ge 0) or (g_find_line(src, "rt_write_file", 0, heap) ge 0)',
    # header-advance helper used by g_emit_chunk
    "fn g_emit_next_hdr (src: Text, pos: Int, allocator heap: Allocator) -> g_line effects memory_mutate do",
    "let l: g_line = if pos ge n then { text: \"\", next: pos, eof: true } else g_emit_next_hdr(src, pos, heap)",
    # the dead legacy emitters stay as stubs (S stays at 280 functions)
    "ret { code: \"\", next: pos, ok: false }",
]
# The old whole-source g_find_text flag scans must be gone.
FORBIDDEN = [
    'g_find_text(src, "rt_", 0)',
    'g_find_text(src, "record ", 0)',
    'g_find_text(src, "rt_argc", 0)',
    'g_find_text(src, "rt_argv_into", 0)',
    'g_find_text(src, "rt_read_file", 0)',
    'g_find_text(src, "rt_write_file", 0)',
]

HDR = 'module s36_probe id "s36.probe" generation 1 aliasing tree_borrows do\n'
REC = '  record pstate { x: Int }\n'
WRAPPER = "".join([
    "  fn themis_main (allocator heap: Allocator) -> Int effects memory_mutate do\n",
    "    let a0: Int = rt_argc(0)\n",
    '    let a1: Int = rt_argv_into(1, "x")\n',
    '    let a2: Int = rt_read_file("x", "y")\n',
    '    let a3: Int = rt_write_file("x", "y")\n',
    "    ret a0 add a1 add a2 add a3\n",
    "  end\n",
])
DUMMY = "".join([
    "  fn dummy_one (x: Int) -> Int effects none do\n",
    "    ret x add 1\n",
    "  end\n",
])
FILLER_LONG = ("  // " + "f" * 995 + "\n") * 400
FILLER_SHORT = "  // x\n" * 6200


def probe_sources() -> dict:
    """Deterministic probe sources for the two stack fixes (and a control)."""
    end = "end\n"
    return {
        "scan_end": HDR + REC + FILLER_LONG + DUMMY + WRAPPER + end,
        "lines_end": HDR + REC + FILLER_SHORT + DUMMY + WRAPPER + end,
        "scan_top": HDR + REC + WRAPPER + FILLER_LONG + DUMMY + end,
    }


def static_checks(work: Path) -> dict:
    src = SOURCE.read_text(encoding="utf-8")
    src_fns = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", src))
    rich_text = RICH.read_text(encoding="utf-8")
    rich_fns = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", rich_text))
    rich_exports = len(re.findall(r"(?m)^  export version 1 fn ", rich_text))
    asm_out = work / "rich-selfhost.themis"
    asm_report = work / "assembled.json"
    proc = subprocess.run([sys.executable, ASSEMBLE, "--out", str(asm_out), "--report", str(asm_report)],
                          cwd=str(ROOT), capture_output=True, text=True, timeout=300)
    asm = json.loads(asm_report.read_text()) if asm_report.is_file() else {}
    markers = {m: (m in src) for m in S36_MARKERS}
    forbidden = [f for f in FORBIDDEN if f in src]
    rec = {
        "schema": "themis.option_a_s36_generic_fix_results.v1",
        "source": {
            "path": "selfhost/selfcontained/option_a/compiler.themis",
            "bytes": SOURCE.stat().st_size,
            "sha256": s33.sha256_file(SOURCE),
            "lines": src.count("\n") + (0 if src.endswith("\n") else 1),
            "functions": src_fns,
        },
        "rich_source": {
            "path": "selfhost/compiler.themis",
            "bytes": RICH.stat().st_size,
            "sha256": s33.sha256_file(RICH),
            "lines": rich_text.count("\n") + (0 if rich_text.endswith("\n") else 1),
            "function_declarations": rich_fns,
            "export_fn": rich_exports,
        },
        "markers": markers,
        "forbidden_old_whole_source_scans": forbidden,
        "assembler": {
            "exit": proc.returncode,
            "ok": bool(asm.get("ok")),
            "assembled_bytes": asm.get("assembled_bytes"),
            "assembled_sha256": asm.get("assembled_sha256"),
            "assembled_lines": asm.get("assembled_lines"),
            "assembled_function_declarations": asm.get("assembled_function_declarations"),
            "wrapper_functions": asm.get("wrapper_functions"),
            "wrapper_bytes": asm.get("wrapper_bytes"),
            "wrapper_mentions_rt": asm.get("wrapper_mentions_rt"),
            "wrapper_calls_check_program": asm.get("wrapper_calls_check_program"),
            "rich_source_unchanged": asm.get("rich_source_unchanged"),
            "ext_expected": asm.get("ext_expected"),
            "tier": asm.get("tier"),
            "expected_target_bytes": asm.get("expected_target_bytes"),
            "out_sha256": s33.sha256_file(asm_out) if asm_out.is_file() else None,
            "out_bytes": asm_out.stat().st_size if asm_out.is_file() else None,
        },
    }
    rec["failures"] = []
    f = rec["failures"]

    def chk(cond, msg):
        if not cond:
            f.append(msg)

    chk(rec["source"]["bytes"] == EXPECTED_SOURCE["bytes"], "source bytes %r != %r" % (rec["source"]["bytes"], EXPECTED_SOURCE["bytes"]))
    chk(rec["source"]["sha256"] == EXPECTED_SOURCE["sha256"], "source sha mismatch: %s" % rec["source"]["sha256"])
    chk(rec["source"]["lines"] == EXPECTED_SOURCE["lines"], "source lines %r != %r" % (rec["source"]["lines"], EXPECTED_SOURCE["lines"]))
    chk(rec["source"]["functions"] == EXPECTED_SOURCE["functions"], "source functions %r != %r" % (rec["source"]["functions"], EXPECTED_SOURCE["functions"]))
    chk(rec["rich_source"]["bytes"] == EXPECTED_RICH["bytes"], "rich source bytes changed")
    chk(rec["rich_source"]["sha256"] == EXPECTED_RICH["sha256"], "rich source sha changed")
    chk(rec["rich_source"]["lines"] == EXPECTED_RICH["lines"], "rich source lines changed")
    chk(rec["rich_source"]["function_declarations"] == EXPECTED_RICH["function_declarations"], "rich source function count changed")
    chk(rec["rich_source"]["export_fn"] == EXPECTED_RICH["export_fn"], "rich source export count changed")
    chk(all(markers.values()), "missing S36 markers: %r" % [k for k, v in markers.items() if not v])
    chk(not forbidden, "old whole-source g_find_text flag scans remain: %r" % forbidden)
    chk(rec["assembler"]["exit"] == 0 and rec["assembler"]["ok"], "assembler failed")
    chk(rec["assembler"]["out_sha256"] == EXPECTED_ASSEMBLED["sha256"], "assembled sha mismatch: %s" % rec["assembler"]["out_sha256"])
    chk(rec["assembler"]["out_bytes"] == EXPECTED_ASSEMBLED["bytes"], "assembled bytes mismatch")
    chk(rec["assembler"]["assembled_lines"] == EXPECTED_ASSEMBLED["lines"], "assembled lines mismatch")
    chk(rec["assembler"]["assembled_function_declarations"] == EXPECTED_ASSEMBLED["function_declarations"], "assembled function count mismatch")
    chk(rec["assembler"]["wrapper_bytes"] == EXPECTED_ASSEMBLED["wrapper_bytes"], "wrapper bytes mismatch")
    chk(rec["assembler"]["wrapper_functions"] == ["s36_pow2_step", "s36_pow2_text", "s36_text_from", "themis_main"], "wrapper functions mismatch")
    chk(rec["assembler"]["wrapper_mentions_rt"] is True, "wrapper does not reference all rt_* names")
    chk(rec["assembler"]["wrapper_calls_check_program"] is True, "wrapper does not call check_program")
    chk(rec["assembler"]["rich_source_unchanged"] is True, "rich source hash changed during assembly")
    chk(rec["assembler"]["tier"] == "641..900", "unexpected tier")
    rec["ok"] = not f
    return rec


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S36 generic stack-fix probes")
    parser.add_argument("--compiler", required=True, help="S36 C1 executable (from run_option_a_s36_guarded.py)")
    parser.add_argument("--work-dir", default="/tmp/s36/test")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--results-file", default="OPTION-A-S36-GENERIC-FIX-RESULTS.json")
    parser.add_argument("--free-min", type=float, default=s33.DEFAULT_FREE_MIN)
    parser.add_argument("--swap-max-mb", type=float, default=s33.DEFAULT_SWAP_MAX_MB)
    parser.add_argument("--load-max", type=float, default=s33.DEFAULT_LOAD_MAX)
    parser.add_argument("--preflight-only", action="store_true")
    args = parser.parse_args()
    work = Path(args.work_dir)
    work.mkdir(parents=True, exist_ok=True)
    thresholds = {"free_min": args.free_min, "swap_max_mb": args.swap_max_mb,
                  "load_max": args.load_max,
                  "available_min": s33.required_available_bytes(CAP_BYTES)}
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
    compiler = Path(args.compiler)
    if not compiler.is_file():
        print("FAIL compiler not found: %s" % compiler, file=sys.stderr)
        return 1
    failures = []
    stop_reasons = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    static = static_checks(work)
    print("static: %s (S %d B/%d fns sha %s; assembled %d B/%d fns sha %s; markers %s)" % (
        "PASS" if static["ok"] else "FAIL", static["source"]["bytes"], static["source"]["functions"],
        static["source"]["sha256"][:8], static["assembler"]["out_bytes"] or 0,
        static["assembler"]["assembled_function_declarations"] or 0,
        (static["assembler"]["out_sha256"] or "")[:8],
        "ok" if all(static["markers"].values()) and not static["forbidden_old_whole_source_scans"] else "bad"))
    for msg in static["failures"]:
        fail("static: " + msg)

    kind = {name: ("whole-source byte scan (rt_* only at end, 400,836 B)" if name == "scan_end"
                   else "per-line skip walk (rt_* only at end, 6,213 lines)" if name == "lines_end"
                   else "control (rt_* at top)") for name in EXPECTED_PROBES}
    probes = probe_sources()
    probe_records = []
    for name in ("scan_end", "lines_end", "scan_top"):
        exp = EXPECTED_PROBES[name]
        src = work / (name + ".themis")
        out = work / (name + ".macho")
        src.write_text(probes[name], encoding="utf-8")
        src_sha = s33.sha256_file(src)
        rec = {"name": name, "kind": kind[name], "source_bytes": src.stat().st_size,
               "source_lines": probes[name].count("\n"), "source_sha256": src_sha,
               "compiles": []}
        if src.stat().st_size != exp["bytes"] or src_sha != exp["sha256"]:
            fail("%s source pin mismatch: %d B %s" % (name, src.stat().st_size, src_sha))
        runs = ["first", "second"] if name == "scan_end" else ["first"]
        for run_name in runs:
            run_out = out if run_name == "first" else work / (name + "-second.macho")
            report = work / ("%s-%s.resources.json" % (name, run_name))
            cr = s33.run_guarded_compile(compiler, src, run_out, cap_label=CAP_LABEL,
                                         cap_bytes=CAP_BYTES, report_path=report,
                                         thresholds=thresholds, timeout=300)
            rec["compiles"].append({"run": run_name, "exit_status": cr.get("exit_status"),
                                    "duration_s": cr.get("duration_s"),
                                    "artifact_bytes": cr.get("artifact_bytes"),
                                    "artifact_sha256": cr.get("artifact_sha256"),
                                    "rss_bytes": cr.get("child", {}).get("peak_rss_bytes"),
                                    "stop_reasons": cr.get("stop_reasons", []),
                                    "preflight_failures": cr.get("preflight_failures", []),
                                    "host_before": cr.get("host_before"),
                                    "host_after": cr.get("host_after"),
                                    "stderr_tail": (cr.get("stderr_tail") or "")[-300:]})
            if cr.get("aborted"):
                stop_reasons.extend(["%s %s preflight refused: %s" % (name, run_name, "; ".join(cr.get("preflight_failures", [])))])
                break
            if cr.get("stop_reasons"):
                stop_reasons.extend("%s %s: %s" % (name, run_name, s) for s in cr["stop_reasons"])
            good = (cr.get("exit_status") == 0 and cr.get("artifact_bytes") == exp["target_bytes"]
                    and cr.get("artifact_sha256") == exp["target_sha256"])
            if not good:
                fail("%s %s: exit=%r bytes=%r sha=%s stderr=%r stops=%r" % (
                    name, run_name, cr.get("exit_status"), cr.get("artifact_bytes"),
                    (cr.get("artifact_sha256") or "")[:16], (cr.get("stderr_tail") or "")[-160:],
                    cr.get("stop_reasons")))
            print("%s %s: %s exit=%s bytes=%s sha=%s rss=%s wall=%ss" % (
                "PASS" if good else "FAIL", name, run_name, cr.get("exit_status"),
                cr.get("artifact_bytes"), (cr.get("artifact_sha256") or "")[:8],
                cr.get("child", {}).get("peak_rss_bytes"), cr.get("duration_s")))
        rec["ok"] = (len(rec["compiles"]) == len(runs) and
                     all(c["exit_status"] == 0 and c["artifact_bytes"] == exp["target_bytes"]
                         and c["artifact_sha256"] == exp["target_sha256"] for c in rec["compiles"]))
        if not rec["ok"]:
            fail("%s: not all compiles matched the pin" % name)
        probe_records.append(rec)

    ok = bool(static["ok"] and all(p["ok"] for p in probe_records)
              and not failures and not stop_reasons)
    results = {
        "schema": "themis.option_a_s36_generic_fix_results.v1",
        "ok": ok,
        "slice": "S36 generic stack fixes (line-based whole-source flags; header-advance skip walk)",
        "compiler": {"path": "./C1.macho", "bytes": compiler.stat().st_size,
                     "sha256": s33.sha256_file(compiler)},
        "static": static,
        "probes": probe_records,
        "failures": failures,
        "stop_reasons": stop_reasons,
        "qualification": "Candidate/experimental A-0 subset evidence only; release_evidence=false; R7/R8 remain pending; the rich target is compiled by run_option_a_s36_guarded.py, not here.",
        "notes": [
            "scan_end and lines_end are deliberately separate: scan_end is a 400,836 B / 413-line source that only mentions rt_* at the end (the whole-source byte-scan crash); lines_end is a 43,836 B / 6,213-line source that only mentions rt_* at the end (the per-line skip-walk crash). Both produce the same target pin because comment-only differences do not change emitted code.",
            "scan_top is the control: the same 400,836 B content with rt_* at the top, which already compiled before the fixes; its target pin differs only because the function order (themis_main first vs last) differs.",
            "The probes are generated deterministically by this runner; no generated large source is committed.",
        ],
    }
    results = s33._sanitize_paths(results, [(str(work), "./work"), (str(ROOT), "."), (str(compiler), "./C1.macho")])
    if args.write_results:
        path = HERE / args.results_file
        path.write_text(json.dumps(results, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print("wrote %s" % path.relative_to(ROOT))
    print("option A S36 generic-fix tests: %s (%d probes, %d failures, %d stop reasons)" % (
        "PASS" if ok else "FAIL", len(probe_records), len(failures), len(stop_reasons)))
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
