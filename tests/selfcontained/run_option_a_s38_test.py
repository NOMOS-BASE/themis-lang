#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A S38 tests: rt_output_* sink fixture pins and the S38 stack/stream changes.

S38 keeps the S37 rt_output_* runtime sinks unchanged and adds two generic
Option A-side changes on top of the approved rich-source checker-safety
Patch A:

  * LC_MAIN.stacksize = 128 MiB for out+wide targets (sources that call
    rt_output_* and have more than 250 functions: the rich compiler/CLI
    class). The rich launcher runs the same recursive-descent compiler on a
    128 MiB worker stack; the default 8 MiB main-thread stack exhausted at
    ~27k frames (ck_line) on the 405 KiB rich self-source. g_out gains a
    `stack` field and emit_image_wide writes it as the LC_MAIN 4th word;
    all non-out+wide targets keep stacksize 0 and byte-identical bytes.
    The big-narrow output_sink fixture (13 functions, out but not wide)
    therefore keeps its S37 target pin cf8f1512... exactly.
  * the generated rich wrapper copies each TIR stream through a 32 MiB
    buffer (s37_pow2_text(25)) instead of S37's 1 MiB, so the full
    self-source TIR (~26.4 MiB, functions stream ~26.3 MiB) fits.

This runner (light; heavy guarded builds are run_option_a_s38_guarded.py):
  - pins S (149,358 B / 2,502 lines / 280 functions, sha ff7b8701...), the
    patched rich source (406,185 B / 6,257 lines / 860 declarations, sha
    c2f1f595..., includes the approved S38 checker-safety Patch A in
    selfhost/src/50_checker.themis), and the S38 assembler output
    (410,700 B / 6,330 lines / 865 declarations, wrapper 5 functions /
    4,515 B, sha af444311...);
  - compiles tests/selfcontained/option_a/output_sink.themis twice with the
    rebuilt C0' (byte-deterministic, one 1,064,960 B target, sha cf8f1512...,
    LC_MAIN stacksize 0 since it is out but not wide), Tier A0 audits it
    (codesign strict, tamper -9, no dylibs / undefined symbols / artifact
    tool strings, 0 source findings, big narrow geometry __TEXT 1,048,576 /
    256 pages / sig 16,384), and runs it in a clean environment:
      * argv[1] path: exit 0, exact 193-byte content (empty, ASCII newline,
        NUL/UTF-8, u{HEX} 0xFF/0xFE/0x00/0x01/0x02/0x7F/0x80, a 150-byte
        multi-write block, repeated ASCII, "tail"), in-program readback check,
        bad-path open negative, bad-handle append/close nonzero, append after
        close nonzero, unlink check (re-read fails, second unlink nonzero);
      * bad output path: exit 11, no file;
      * no argument: exit 1;
      * no temp side files remain.

Candidate/experimental slice only; release_evidence=false; R7/R8 pending.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run_option_a_s33_test as s33  # noqa: E402

ROOT = s33.ROOT
SOURCE = s33.SOURCE
SOURCE_REL = "selfhost/selfcontained/option_a/compiler.themis"
RICH = ROOT / "selfhost" / "compiler.themis"
ASSEMBLE = "scripts/build_rich_option_a.py"
BUILD = "scripts/build_option_a_compiler.py"
AUDIT = "scripts/audit-selfcontained.py"
FIXTURE_REL = "tests/selfcontained/option_a/output_sink.themis"
FIXTURE = ROOT / FIXTURE_REL
CAP_LABEL = "1024MiB"
CAP_BYTES = 1073741824

EXPECTED_SOURCE = {
    "bytes": 149358,
    "sha256": "ff7b8701a0a263abb8b248a502cfa514656b918c17e6f16ac2ca67e13f47b276",
    "lines": 2502,
    "functions": 280,
}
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
EXPECTED_FIXTURE = {
    "bytes": 6086,
    "sha256": "e0a0a1e32c1101a9bc6372469df7685852793f02d5401cb51832dbfad5c0e0fa",
    "target_bytes": 1064960,
    "target_sha256": "cf8f15125aba2348a72f6700ccdf9c9d2b125fa2cc3a8fb3f01b29d748ab1d25",
    "content_bytes": 193,
}
EXPECTED_GEOMETRY = {
    "text_size": 1048576,
    "text_section_size": 983040,
    "pages": 256,
    "sig_size": 16384,
    "linkedit_vmaddr": 4294967296 + 1048576,
    "linkedit_fileoff": 1048576,
    "target_bytes": 1064960,
}

# Exit codes of output_sink.themis (see the fixture header).
FIXTURE_CODES = {"bad_path": 11, "no_arg": 1, "content": 18, "unlink": 19}

EXPECT_CONTENT = (
    b"hello s37\n"
    + b"A\x00B\xc3\xa9\xf0\x9f\x98\x80"
    + bytes([0xC3, 0xBF, 0xC3, 0xBE, 0x00, 0x01, 0x02, 0x7F, 0xC2, 0x80])
    + b"x" * 150
    + b"hello s37\n"
    + b"tail"
)
assert len(EXPECT_CONTENT) == EXPECTED_FIXTURE["content_bytes"]


def lc_main_stacksize(path: Path) -> int:
    """Return LC_MAIN.stacksize (4th u64) from a Mach-O header, or -1."""
    data = path.read_bytes()[:1024]
    import struct as _struct
    ncmds = _struct.unpack_from("<I", data, 16)[0]
    off = 32
    for _ in range(ncmds):
        cmd, cmdsize = _struct.unpack_from("<II", data, off)
        if cmd == 0x80000028:
            return _struct.unpack_from("<Q", data, off + 16)[0]
        off += cmdsize
    return -1


MARKERS = [
    # S37 runtime helper word table (dead g_emit_functions repurposed; S still 280 fns; S38 unchanged)
    "fn g_out_words (allocator heap: Allocator) -> Text effects memory_mutate do",
    # helper offsets after the 388 existing ext bytes (narrow layout)
    'else if name eq "rt_output_open_path_raw" then 982404 else if name eq "rt_output_append_raw" then 982504 else if name eq "rt_output_close_raw" then 982588 else 982604',
    # argument ABI: open/unlink(path), append(handle, data), close(handle)
    'else if (name eq "rt_output_open_path_raw") or (name eq "rt_output_unlink_raw") then g_emit(g_emit(x, g_ldr(0, a0, heap), heap), g_ldr8(1, a0, heap), heap) else if name eq "rt_output_close_raw" then g_emit(x, g_ldr(0, a0, heap), heap) else if name eq "rt_output_append_raw" then',
    # 1-argument calls for open/close/unlink
    'let need: Int = if (name eq "rt_argc") or (name eq "rt_output_open_path_raw") or (name eq "rt_output_close_raw") or (name eq "rt_output_unlink_raw") then 1 else 2',
    # g_call dispatch routes the four names to the runtime (never to a local stub)
    'or (name eq "rt_output_open_path_raw") or (name eq "rt_output_append_raw") or (name eq "rt_output_close_raw") or (name eq "rt_output_unlink_raw") then g_call_ext(x, name, heap)',
    # gated helper append: existing ext targets keep their bytes
    "fn g_attach_helper (raw: Text, ext: Bool, helper: Int, out: Bool, allocator heap: Allocator) -> Text effects memory_mutate do",
    "let ec: Text = if out then c2(g_ext_words(heap), g_out_words(heap), heap) else g_ext_words(heap)",
    # out flag = actual call syntax in the source; ext includes out
    'let out: Bool = (g_find_line(src, "rt_output_open_path_raw(", 0, heap) ge 0) or (g_find_line(src, "rt_output_append_raw(", 0, heap) ge 0) or (g_find_line(src, "rt_output_close_raw(", 0, heap) ge 0) or (g_find_line(src, "rt_output_unlink_raw(", 0, heap) ge 0)',
    'let ext: Bool = (g_find_line(src, "rt_argc", 0, heap) ge 0) or (g_find_line(src, "rt_argv_into", 0, heap) ge 0) or (g_find_line(src, "rt_read_file", 0, heap) ge 0) or (g_find_line(src, "rt_write_file", 0, heap) ge 0) or out',
    "g_attach_helper(raw, ext, hbase, out, heap)",
]
# S36's ungated ext line must be replaced by the S37 `or out` form.
FORBIDDEN = [
    'let ext: Bool = (g_find_line(src, "rt_argc", 0, heap) ge 0) or (g_find_line(src, "rt_argv_into", 0, heap) ge 0) or (g_find_line(src, "rt_read_file", 0, heap) ge 0) or (g_find_line(src, "rt_write_file", 0, heap) ge 0)\n',
]


def write_synthetic_checks() -> dict:
    """No synthetic probes: output_sink.themis is the checked-in fixture."""
    return {}


def audit_target(artifact: Path, timeout: int = 300) -> dict:
    proc = subprocess.run(
        [sys.executable, str(AUDIT), "audit", "--tamper-exec", "--scan-source",
         "selfhost/selfcontained/option_a", "--json", "--artifact", str(artifact)],
        cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)
    rec = {"audit_exit": proc.returncode, "ok": False}
    try:
        doc = json.loads(proc.stdout)
    except Exception as exc:  # noqa: BLE001
        rec["audit_error"] = "%s: %s" % (exc, (proc.stderr or proc.stdout)[-400:])
        return rec
    arts = doc.get("artifacts", [])
    if len(arts) != 1:
        rec["audit_error"] = "expected one artifact, got %d" % len(arts)
        return rec
    a = arts[0]
    facts = a.get("facts", {})
    segs = {s.get("name"): s for s in facts.get("segments", [])}
    cs = facts.get("code_signature", {})
    text = segs.get("__TEXT", {})
    link = segs.get("__LINKEDIT", {})
    sec = {}
    for s in text.get("sections", []):
        if s.get("name") == "__text":
            sec = s
    tamper = a.get("tamper", {})
    codesign = a.get("codesign", {})
    scan = doc.get("source_scan", {})
    geom = {
        "text_vmsize": int(text.get("vmsize", "0"), 16),
        "text_filesize": text.get("filesize"),
        "text_section_size": sec.get("size"),
        "linkedit_vmaddr": int(link.get("vmaddr", "0"), 16),
        "linkedit_vmsize": int(link.get("vmsize", "0"), 16),
        "linkedit_filesize": link.get("filesize"),
        "linkedit_fileoff": link.get("fileoff"),
        "n_code_slots": cs.get("n_code_slots"),
        "code_limit": cs.get("code_limit"),
        "dataoff": cs.get("dataoff"),
        "datasize": cs.get("datasize"),
        "own_hashes_valid": cs.get("own_hashes_valid"),
    }
    rec.update({
        "audit_overall_ok": bool(doc.get("ok")),
        "source_scan_ok": bool(scan.get("ok")),
        "source_scan_findings": len(scan.get("findings", [])),
        "artifact_ok": bool(a.get("ok")),
        "codesign_status": codesign.get("status"),
        "tamper_status": tamper.get("status"),
        "tamper_exec_returncode": tamper.get("execution_returncode"),
        "dylibs": facts.get("dylibs"),
        "undefined_symbols": facts.get("undefined_symbols"),
        "artifact_string_findings": facts.get("artifact_string_findings"),
        "load_commands": facts.get("load_commands"),
        "geometry": geom,
        "errors": a.get("errors", []),
        "size": a.get("size"),
        "sha256": a.get("sha256"),
    })
    e = EXPECTED_GEOMETRY
    geom_ok = (
        geom["text_vmsize"] == e["text_size"]
        and geom["text_filesize"] == e["text_size"]
        and geom["text_section_size"] == e["text_section_size"]
        and geom["linkedit_vmaddr"] == e["linkedit_vmaddr"]
        and geom["linkedit_vmsize"] == e["sig_size"]
        and geom["linkedit_filesize"] == e["sig_size"]
        and geom["linkedit_fileoff"] == e["linkedit_fileoff"]
        and geom["n_code_slots"] == e["pages"]
        and geom["code_limit"] == e["text_size"]
        and geom["dataoff"] == e["text_size"]
        and geom["datasize"] == e["sig_size"]
        and geom["own_hashes_valid"] is True
    )
    rec["geometry_ok"] = geom_ok
    rec["lc_main_stacksize"] = lc_main_stacksize(artifact)
    rec["main_stack_ok"] = rec["lc_main_stacksize"] == 0
    rec["tier_a0_ok"] = bool(
        rec["audit_exit"] == 0 and rec["audit_overall_ok"] and rec["source_scan_ok"]
        and rec["source_scan_findings"] == 0 and rec["artifact_ok"]
        and rec["codesign_status"] == "pass" and rec["tamper_status"] == "pass"
        and rec["tamper_exec_returncode"] == -9
        and rec["dylibs"] == [] and rec["undefined_symbols"] == []
        and rec["artifact_string_findings"] == [] and rec["errors"] == []
        and rec["load_commands"] == s33.EXPECTED_LOAD_COMMANDS and geom_ok
        and rec["main_stack_ok"])
    rec["ok"] = rec["tier_a0_ok"]
    return rec


def run_target(target: Path, args: list, cwd: Path, env: dict, timeout: int = 60) -> dict:
    t0 = time.monotonic()
    proc = subprocess.run([str(target)] + [str(a) for a in args], cwd=str(cwd), env=env,
                          capture_output=True, timeout=timeout)
    return {"exit_code": proc.returncode, "stdout_hex": proc.stdout.hex(),
            "stderr_hex": proc.stderr.hex(), "duration_s": round(time.monotonic() - t0, 3)}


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
    markers = {m: (m in src) for m in MARKERS}
    forbidden = [f for f in FORBIDDEN if f in src]
    rec = {
        "source": {
            "path": SOURCE_REL,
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
        "fixture": {
            "path": FIXTURE_REL,
            "bytes": FIXTURE.stat().st_size,
            "sha256": s33.sha256_file(FIXTURE),
        },
        "markers": markers,
        "forbidden_old_ext_line": forbidden,
        "assembler": {
            "exit": proc.returncode,
            "ok": bool(asm.get("ok")),
            "assembled_bytes": asm.get("assembled_bytes"),
            "assembled_sha256": asm.get("assembled_sha256"),
            "assembled_lines": asm.get("assembled_lines"),
            "assembled_function_declarations": asm.get("assembled_function_declarations"),
            "assembled_plain_fn": asm.get("assembled_plain_fn"),
            "assembled_export_fn": asm.get("assembled_export_fn"),
            "wrapper_functions": asm.get("wrapper_functions"),
            "wrapper_bytes": asm.get("wrapper_bytes"),
            "wrapper_mentions_rt": asm.get("wrapper_mentions_rt"),
            "wrapper_calls_check_program": asm.get("wrapper_calls_check_program"),
            "wrapper_calls_compile_program": asm.get("wrapper_calls_compile_program"),
            "wrapper_streams_four": asm.get("wrapper_streams_four"),
            "wrapper_concatenates": asm.get("wrapper_concatenates"),
            "wrapper_cleans_temp": asm.get("wrapper_cleans_temp"),
            "rt_references": asm.get("rt_references"),
            "rich_source_unchanged": asm.get("rich_source_unchanged"),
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
    chk(rec["rich_source"]["function_declarations"] == EXPECTED_RICH["function_declarations"], "rich function count changed")
    chk(rec["rich_source"]["export_fn"] == EXPECTED_RICH["export_fn"], "rich export count changed")
    chk(rec["fixture"]["bytes"] == EXPECTED_FIXTURE["bytes"], "fixture bytes %r != %r" % (rec["fixture"]["bytes"], EXPECTED_FIXTURE["bytes"]))
    chk(rec["fixture"]["sha256"] == EXPECTED_FIXTURE["sha256"], "fixture sha mismatch: %s" % rec["fixture"]["sha256"])
    chk(all(markers.values()), "missing S37 markers: %r" % [k for k, v in markers.items() if not v])
    chk(not forbidden, "old S36 ungated ext line remains: %r" % forbidden)
    chk(rec["assembler"]["exit"] == 0 and rec["assembler"]["ok"], "assembler failed")
    chk(rec["assembler"]["out_sha256"] == EXPECTED_ASSEMBLED["sha256"], "assembled sha mismatch: %s" % rec["assembler"]["out_sha256"])
    chk(rec["assembler"]["out_bytes"] == EXPECTED_ASSEMBLED["bytes"], "assembled bytes mismatch")
    chk(rec["assembler"]["assembled_lines"] == EXPECTED_ASSEMBLED["lines"], "assembled lines mismatch")
    chk(rec["assembler"]["assembled_function_declarations"] == EXPECTED_ASSEMBLED["function_declarations"], "assembled function count mismatch")
    chk(rec["assembler"]["wrapper_bytes"] == EXPECTED_ASSEMBLED["wrapper_bytes"], "wrapper bytes mismatch")
    chk(rec["assembler"]["wrapper_functions"] == EXPECTED_ASSEMBLED["wrapper_functions"], "wrapper functions mismatch")
    chk(rec["assembler"]["wrapper_mentions_rt"] is True, "wrapper does not reference all rt_* names")
    chk(rec["assembler"]["wrapper_calls_check_program"] is True, "wrapper does not call check_program")
    chk(rec["assembler"]["wrapper_calls_compile_program"] is True, "wrapper does not call compile_program with four stream handles")
    chk(rec["assembler"]["wrapper_streams_four"] is True, "wrapper does not define four canonical stream suffixes")
    chk(rec["assembler"]["wrapper_concatenates"] is True, "wrapper does not concatenate the four streams")
    chk(rec["assembler"]["wrapper_cleans_temp"] is True, "wrapper does not unlink temp streams")
    chk(rec["assembler"]["rich_source_unchanged"] is True, "rich source hash changed during assembly")
    chk(rec["assembler"]["tier"] == "641..900", "unexpected tier")
    rec["ok"] = not f
    return rec


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S38 rt_output_* sink fixture and stack pins")
    parser.add_argument("--c0", help="Use an existing C0' binary instead of rebuilding")
    parser.add_argument("--work-dir", default="/tmp/s38/test")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--results-file", default="OPTION-A-S38-RESULTS.json")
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
    failures = []
    stop_reasons = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    static = static_checks(work)
    print("static: %s (S %d B/%d lines/%d fns sha %s; fixture %d B sha %s; assembled %d B/%d fns sha %s)" % (
        "PASS" if static["ok"] else "FAIL", static["source"]["bytes"], static["source"]["lines"],
        static["source"]["functions"], static["source"]["sha256"][:8],
        static["fixture"]["bytes"], static["fixture"]["sha256"][:8],
        static["assembler"]["out_bytes"] or 0,
        static["assembler"]["assembled_function_declarations"] or 0,
        (static["assembler"]["out_sha256"] or "")[:8]))
    for msg in static["failures"]:
        fail("static: " + msg)

    c0 = Path(args.c0) if args.c0 else work / "c0" / "option-a-compiler"
    c0_info = {"path": "./c0/option-a-compiler", "rebuilt": False}
    if not args.c0:
        out_dir = work / "c0"
        if out_dir.exists():
            shutil.rmtree(out_dir)
        proc = subprocess.run([sys.executable, str(BUILD), "--out-dir", str(out_dir)],
                              cwd=str(ROOT), capture_output=True, text=True, timeout=900)
        c0_info["exit"] = proc.returncode
        c0_info["stdout_tail"] = (proc.stdout or "").strip()[-300:]
        c0_info["stderr_tail"] = (proc.stderr or "").strip()[-300:]
        if proc.returncode != 0 or not c0.is_file():
            fail("C0' rebuild failed: rc=%r stderr=%r" % (proc.returncode, (proc.stderr or "")[-300:]))
        else:
            c0_info["rebuilt"] = True
    if c0.is_file():
        c0_info.update({"bytes": c0.stat().st_size, "sha256": s33.sha256_file(c0)})
    print("C0': %s bytes=%s sha=%s" % ("rebuilt" if c0_info.get("rebuilt") else "supplied",
                                       c0_info.get("bytes"), (c0_info.get("sha256") or "")[:8]))

    fixture = {
        "path": FIXTURE_REL,
        "source_copy": "./work/compile/output_sink.themis",
        "compiles": [],
        "deterministic": False,
        "audit": {},
        "runs": [],
        "ok": False,
    }
    cw = work / "compile"
    cw.mkdir(parents=True, exist_ok=True)
    env = s33.clean_env(cw / "env")
    copy = cw / "output_sink.themis"
    shutil.copyfile(FIXTURE, copy)
    if c0.is_file():
        targets = []
        for run_name, out_name in (("first", "out1.macho"), ("second", "out2.macho")):
            out = cw / out_name
            report = cw / ("compile-%s.resources.json" % run_name)
            cr = s33.run_guarded_compile(c0, copy, out, cap_label=CAP_LABEL,
                                         cap_bytes=CAP_BYTES, report_path=report,
                                         thresholds=thresholds, timeout=300)
            if cr.get("aborted"):
                stop_reasons.extend(["fixture compile %s preflight refused: %s" % (
                    run_name, "; ".join(cr.get("preflight_failures", [])))])
            if cr.get("stop_reasons"):
                stop_reasons.extend("fixture compile %s: %s" % (run_name, s) for s in cr["stop_reasons"])
            c_rec = {
                "run": run_name,
                "exit_status": cr.get("exit_status"),
                "duration_s": cr.get("duration_s"),
                "artifact_bytes": cr.get("artifact_bytes"),
                "artifact_sha256": cr.get("artifact_sha256"),
                "rss_bytes": cr.get("child", {}).get("peak_rss_bytes"),
                "command": cr.get("command"),
                "host_before": cr.get("host_before"),
                "host_after": cr.get("host_after"),
                "stop_reasons": cr.get("stop_reasons", []),
            }
            fixture["compiles"].append(c_rec)
            targets.append(out)
            good = (cr.get("exit_status") == 0 and cr.get("artifact_bytes") == EXPECTED_FIXTURE["target_bytes"]
                    and cr.get("artifact_sha256") == EXPECTED_FIXTURE["target_sha256"])
            if not good:
                fail("fixture compile %s: exit=%r bytes=%r sha=%s stderr=%r" % (
                    run_name, cr.get("exit_status"), cr.get("artifact_bytes"),
                    (cr.get("artifact_sha256") or "")[:16], (cr.get("stderr_tail") or "")[-200:]))
            print("fixture compile %s: %s exit=%s bytes=%s sha=%s rss=%s wall=%ss" % (
                "PASS" if good else "FAIL", run_name, cr.get("exit_status"),
                cr.get("artifact_bytes"), (cr.get("artifact_sha256") or "")[:8],
                cr.get("child", {}).get("peak_rss_bytes"), cr.get("duration_s")))
        if len(targets) == 2 and all(t.is_file() for t in targets):
            fixture["deterministic"] = targets[0].read_bytes() == targets[1].read_bytes()
            if not fixture["deterministic"]:
                fail("fixture compile is not byte-deterministic")
        target = targets[0]
        if target.is_file():
            os.chmod(target, 0o755)
            audit = audit_target(target)
            fixture["audit"] = audit
            print("fixture audit: %s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s source_findings=%s" % (
                "PASS" if audit.get("ok") else "FAIL", audit.get("codesign_status"),
                audit.get("tamper_status"), audit.get("tamper_exec_returncode"),
                audit.get("geometry_ok"), audit.get("source_scan_findings")))
            if not audit.get("ok"):
                fail("fixture Tier A0 audit failed: %r" % {k: audit.get(k) for k in (
                    "audit_overall_ok", "codesign_status", "tamper_status", "tamper_exec_returncode",
                    "dylibs", "undefined_symbols", "artifact_string_findings", "geometry", "errors", "audit_error")})
            # Clean-env runs.
            rw = work / "run"
            rw.mkdir(parents=True, exist_ok=True)
            renv = s33.clean_env(rw / "env")
            good_out = rw / "sink.bin"
            for p in rw.glob("sink.bin*"):
                p.unlink()
            r = run_target(target, [good_out], rw, renv)
            data = good_out.read_bytes() if good_out.is_file() else b""
            leftovers = sorted(p.name for p in rw.glob("sink.bin.s37*"))
            good_run = {
                "name": "good_path",
                "argv": ["sink.bin"],
                "exit_code": r["exit_code"],
                "file_bytes": len(data),
                "file_sha256": s33.sha256_file(good_out) if good_out.is_file() else None,
                "content_matches": data == EXPECT_CONTENT,
                "content_hex_tail": data[-32:].hex(),
                "temp_leftovers": leftovers,
                "clean_env": True,
                "ok": bool(r["exit_code"] == 0 and data == EXPECT_CONTENT and not leftovers),
            }
            fixture["runs"].append(good_run)
            if not good_run["ok"]:
                fail("fixture good_path: exit=%r bytes=%r matches=%r leftovers=%r" % (
                    r["exit_code"], len(data), data == EXPECT_CONTENT, leftovers))
            bad = rw / "nodir" / "out.bin"
            r2 = run_target(target, [bad], rw, renv)
            bad_run = {
                "name": "bad_path",
                "argv": ["nodir/out.bin"],
                "exit_code": r2["exit_code"],
                "expected_exit": FIXTURE_CODES["bad_path"],
                "file_created": bad.is_file(),
                "ok": bool(r2["exit_code"] == FIXTURE_CODES["bad_path"] and not bad.is_file()),
            }
            fixture["runs"].append(bad_run)
            if not bad_run["ok"]:
                fail("fixture bad_path: exit=%r expected=%r created=%r" % (
                    r2["exit_code"], FIXTURE_CODES["bad_path"], bad.is_file()))
            r3 = run_target(target, [], rw, renv)
            noarg_run = {
                "name": "no_arg",
                "argv": [],
                "exit_code": r3["exit_code"],
                "expected_exit": FIXTURE_CODES["no_arg"],
                "ok": bool(r3["exit_code"] == FIXTURE_CODES["no_arg"]),
            }
            fixture["runs"].append(noarg_run)
            if not noarg_run["ok"]:
                fail("fixture no_arg: exit=%r expected=%r" % (r3["exit_code"], FIXTURE_CODES["no_arg"]))
            print("fixture runs: good=%s bad_path=%s no_arg=%s content=%d B" % (
                "PASS" if good_run["ok"] else "FAIL", "PASS" if bad_run["ok"] else "FAIL",
                "PASS" if noarg_run["ok"] else "FAIL", len(data)))
    fixture["ok"] = bool(
        fixture["deterministic"] and fixture["audit"].get("ok")
        and len(fixture["runs"]) == 3 and all(r["ok"] for r in fixture["runs"])
        and len(fixture["compiles"]) == 2
        and all(c["exit_status"] == 0 and c["artifact_bytes"] == EXPECTED_FIXTURE["target_bytes"]
                and c["artifact_sha256"] == EXPECTED_FIXTURE["target_sha256"] for c in fixture["compiles"]))
    if not fixture["ok"]:
        fail("fixture: not all checks passed")

    ok = bool(static["ok"] and fixture["ok"] and not failures and not stop_reasons)
    results = {
        "schema": "themis.option_a_s38_results.v1",
        "ok": ok,
        "slice": "S37 self-contained rt_output_open_path_raw/append_raw/close_raw (and unlink_raw) sinks in the Option A target runtime; focused output_sink.themis fixture; rich wrapper compile_program TIR path (assembled source; heavy compile in run_option_a_s37_guarded.py)",
        "compiler": {"c0_prime": c0_info},
        "host_before": host0,
        "static": static,
        "fixture": fixture,
        "failures": failures,
        "stop_reasons": stop_reasons,
        "expected_content": {
            "bytes": len(EXPECT_CONTENT),
            "sha256": __import__("hashlib").sha256(EXPECT_CONTENT).hexdigest(),
            "fragments": [
                "empty (''), appended first and last",
                "ASCII 'hello s37' + newline u{A}",
                "A u{0} B u{E9} u{1F600} (NUL + UTF-8)",
                "u{FF}u{FE}u{0}u{1}u{2}u{7F}u{80} (UTF-8 encoded scalars + control bytes)",
                "150 x bytes (multi-write block)",
                "ASCII 'hello s37' + newline again",
                "'tail'",
            ],
        },
        "qualification": "Candidate/experimental A-0 subset evidence only; release_evidence=false; R7/R8 pending. The rich compiler TIR path, SYN-check smoke and full-source compile are validated by run_option_a_s38_guarded.py, not here.",
        "notes": [
            "The output_sink.themis rt_output_* stubs are local ret-0 definitions with the same names as the rich compiler's; the exact 193-byte file proves G routed every call to the runtime helpers.",
            "S38: output_sink is an out target (13 functions) but not wide, so LC_MAIN.stacksize stays 0 and the target pin cf8f1512... is unchanged from S37; only out+wide targets (the rich compiler/CLI class) request 128 MiB.",
            "The sinks are emitted into the ext helper block only when the source contains an rt_output_* call; all existing S31-S36 target pins remain byte-identical (e.g. argv_fs 695a235c...).",
            "rt_output_unlink_raw is an S37 addition beyond the three streaming sinks: the rich CLI wrapper uses it to remove the four temporary stream files after concatenation.",
            "The fixture's themis_main is split into os37_write / os37_verify / os37_unlink_check helpers because the big narrow A-0 tier has a 2,048-byte slot stride and the original single function exceeded it.",
            "Bad-handle append/close and append-after-close return nonzero; the bad-path open returns -1 and the fixture exits 11 when argv[1] cannot be opened. Unlink is checked by rt_read_file on the removed path (open would recreate it because O_CREAT).",
        ],
    }
    results = s33._sanitize_paths(results, [(str(work), "./work"), (str(ROOT), "."),
                                            (str(c0), "./c0/option-a-compiler")])
    if args.write_results:
        path = HERE / args.results_file
        path.write_text(json.dumps(results, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print("wrote %s" % path.relative_to(ROOT))
    print("option A S38 tests: %s (%d failures, %d stop reasons)" % (
        "PASS" if ok else "FAIL", len(failures), len(stop_reasons)))
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
