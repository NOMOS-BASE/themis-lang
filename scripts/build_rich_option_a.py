#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Assemble the rich self-hosted compiler for Option A (S38).

This is a deterministic *assembler*, not a source rewrite: it reads the
unmodified rich compiler `selfhost/compiler.themis` (read-only; its bytes and
SHA-256 are pinned below), inserts a generated `themis_main` entry wrapper
immediately before the final module `end`, and writes the assembled Themis
source for an Option A compiler (C1) to compile.

Why a wrapper is needed:
- the rich compiler has 858 `fn` + 2 `export version 1 fn` declarations
  (`check_program`, `compile_program`) and no `themis_main`; Option A's
  prescan requires a function named `themis_main` and calls it from the
  target startup;
- Option A's `ext` detection selects the wide 16 KiB-stride path (and with
  861+ functions the 641..900 tier) only when the source text contains one of
  `rt_argc`, `rt_argv_into`, `rt_read_file`, `rt_write_file`; the rich source
  has none of them (it only declares `rt_output_*` stubs). The generated
  wrapper therefore calls the four `rt_*` entry helpers.

S38 wrapper / CLI (five generated A-0 functions: `s37_pow2_step`,
`s37_pow2_text`, `s37_text_from`, `s37_emit_stream`, `themis_main`; 865
declarations total, still inside the 641..900 tier, 15,007,744 B target):

  `compile <source> -o <out>` -- reads argv source into a 1 MiB buffer and
      calls the rich exported `compile_program(source, heap, h_rel, h_decl,
      h_func, h_checks, 0)`. Four sibling temporary stream files
      (`<out>.s37rel`, `.s37decl`, `.s37func`, `.s37checks`) are opened with
      `rt_output_open_path_raw`, closed with `rt_output_close_raw`, then
      concatenated in canonical order (rel, decl, func, checks) into `<out>`
      with `rt_read_file` + `rt_output_append_raw` (each stream copied through
      a 32 MiB buffer, `s37_pow2_text(25)`; S38 raises this from S37's 1 MiB
      so the full self-source TIR stream fits), and removed with
      `rt_output_unlink_raw`. `out_span` is 0, so the rich compiler emits no
      span sidecar. On a rich `ERROR: ...` result the wrapper writes the text
      to fd 2, leaves an existing `<out>` untouched, removes the temp files
      and exits 1. Exit 0 means the four streams were concatenated.
  `check <source> -o <out>` -- calls `check_program(source, heap)` and writes
      its JSON result through `rt_write_file` (the S36 smoke path, retained
      under the `check` mode word).

The S37 output sinks are emitted into the target's ext helper block only
when the source calls `rt_output_*` (S37 S: open at helper+1024+388, append at
982504, close at 982588, unlink at 982604 in the narrow layout; 660 of the
1024 ext bytes; existing sources that do not mention `rt_output_*` keep their
S36 target bytes). The rich source itself is unchanged; only this wrapper is
generated.

Limits (honest, S38): the input source is limited to a 1 MiB buffer
(`s37_pow2_text(20)`) and each TIR stream to a 32 MiB copy buffer
(`s37_pow2_text(25)`; the 405 KiB self-source emits ~26.4 MiB total with a
~26.3 MiB functions stream, which fits); argv paths to 1023 bytes and
open/unlink paths to 255 bytes (the runtime helpers copy the path to a stack
NUL-terminated buffer). The span sidecar is not produced (`out_span=0`), and
concatenation is still not an atomic rename (a copy failure can leave a
partial `<out>` and exits 1). `compile_program` still does not reject type
errors (e.g. TYP-RETURN-MISMATCH is accepted and TIR is emitted; `check_program`
reports it; stage0 `themis-lower`/`themis-build` run the full checker before
lowering) because compile mirrors the rich launcher's compile_program
contract. S38 lands the rich-source checker-safety Patch A (`ck_stmts`
progress guard, `ck_string` unterminated-string advance, `ck_atom` unknown
token diagnostic, `ck_let` missing-`=` diagnostic), so `check_program` is
clean on malformed input; `coverage.obligations` rich semantics are unchanged
(known parity gap vs stage0 for effect-bearing modules). TIR production here
is the rich front end only: the TIR backend is still stage0/LLVM, exports are
internal, full V1/imports/stdlib and R7/R8 remain pending; `release_evidence`
stays false.

This script never modifies `selfhost/compiler.themis` or any `selfhost/src`
fragment. It is deterministic: same rich source + same wrapper => identical
assembled bytes/hash. By default the assembled source is written outside the
repository (`/tmp/themis-option-a-rich/rich-selfhost.themis`) so no generated
409 KB source is committed.

Limits: this only prepares and statically checks the assembled source. It
does not compile it; compile/audit/smoke evidence is recorded by
`tests/selfcontained/run_option_a_s38_guarded.py` (S37's runner remains the
historical S37 record).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RICH_SOURCE_REL = "selfhost/compiler.themis"
DEFAULT_OUT = "/tmp/themis-option-a-rich/rich-selfhost.themis"
DEFAULT_REPORT = "/tmp/themis-option-a-rich/assembled.json"

# Pinned rich compiler source. S38 lands the approved checker-safety Patch A
# in `selfhost/src/50_checker.themis` (ck_stmts progress guard, ck_string
# unterminated-string advance, ck_atom unknown-token diagnostic, ck_let
# missing-`=` diagnostic); `scripts/build_selfhost.py` regenerates the
# aggregate to 406,185 B / 6,257 lines / 860 function declarations (858 fn +
# 2 export version 1 fn), SHA-256 c2f1f595.... The pre-Patch-A aggregate was
# 404,716 B / 6,242 lines, SHA-256 145363b0....
RICH_SOURCE = {
    "bytes": 406185,
    "sha256": "c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679",
    "lines": 6257,
    "function_declarations": 860,
    "plain_fn": 858,
    "export_fn": 2,
}
RICH_EXPORTS = ["check_program", "compile_program"]
WRAPPER_FUNCTIONS = ["s37_pow2_step", "s37_pow2_text", "s37_text_from", "s37_emit_stream", "themis_main"]
EXPECTED_ASSEMBLED_FUNCTIONS = 865
# S38 wrapper facts are computed here (the assembled source stays 409,231 B /
# 6,315 lines / 865 declarations; only the stream buffer size changes from
# s37_pow2_text(20) to s37_pow2_text(25), so the assembled SHA changes).
# tests/selfcontained/run_option_a_s38_test.py pins them.
TIER = {
    "name": "641..900",
    "maxf": 900,
    "stride": 16384,
    "hbase": 14745616,
    "text_size": 14876672,
    "pages": 3632,
    "cdlen": 116323,
    "sblen": 116343,
    "sig_size": 131072,
    "target_bytes": 15007744,
}
# The rich source has no `themis_main`; the wrapper is the only entry and the
# only source of the four rt_* names (ext=true).
WRAPPER_MARKER = "  // ---- S37 generated Option A rich entry wrapper (assembled; not in selfhost/compiler.themis) ----"

# A-0-valid entry wrapper. Built as a list of source lines so the generated
# text is explicit and stable (ASCII only, two-space module indentation).
WRAPPER_LINES = [
    WRAPPER_MARKER,
    "  fn s37_pow2_step (n: Int, allocator heap: Allocator) -> Text effects memory_mutate do",
    "    region rb alloc heap do",
    "      let half: Text = s37_pow2_text(n sub 1, heap)",
    "      ret text_concat(half, half, heap)",
    "    end",
    "  end",
    "  fn s37_pow2_text (n: Int, allocator heap: Allocator) -> Text effects memory_mutate do",
    '    ret if n le 0 then " " else s37_pow2_step(n, heap)',
    "  end",
    "  fn s37_text_from (buf: Text, n: Int, allocator heap: Allocator) -> Text effects memory_mutate do",
    "    region rb alloc heap do",
    '      ret if n le 0 then "" else match text_slice(buf, 0, n, heap) { some(t) -> t, none -> "" }',
    "    end",
    "  end",
    "  fn s37_emit_stream (inpath: Text, outh: Int, buf: Text, allocator heap: Allocator) -> Int effects memory_mutate do",
    "    region rb alloc heap do",
    "      let n: Int = rt_read_file(inpath, buf)",
    "      ret if n lt 0 then 1 else if n ge text_len(buf) then 2 else if n eq 0 then 0 else rt_output_append_raw(outh, s37_text_from(buf, n, heap))",
    "    end",
    "  end",
    "  fn themis_main (allocator heap: Allocator) -> Int effects memory_mutate do",
    "    region rb alloc heap do",
    "      let argc: Int = rt_argc(0)",
    "      let abuf: Text = s37_pow2_text(10, heap)",
    "      let a1: Text = s37_text_from(abuf, rt_argv_into(1, abuf), heap)",
    "      let bbuf: Text = s37_pow2_text(10, heap)",
    "      let a2: Text = s37_text_from(bbuf, rt_argv_into(2, bbuf), heap)",
    "      let cbuf: Text = s37_pow2_text(10, heap)",
    "      let a3: Text = s37_text_from(cbuf, rt_argv_into(3, cbuf), heap)",
    "      let dbuf: Text = s37_pow2_text(10, heap)",
    "      let a4: Text = s37_text_from(dbuf, rt_argv_into(4, dbuf), heap)",
    '      let mode_ok: Bool = (argc eq 5) and (a3 eq "-o") and (text_len(a2) gt 0) and (text_len(a4) gt 0)',
    '      let ischeck: Bool = a1 eq "check"',
    '      let iscompile: Bool = a1 eq "compile"',
    "      let ibuf: Text = s37_pow2_text(20, heap)",
    "      let inlen: Int = rt_read_file(a2, ibuf)",
    "      let input: Text = s37_text_from(ibuf, inlen, heap)",
    '      let chk: Text = if mode_ok and ischeck and (inlen gt 0) then check_program(input, heap) else ""',
    "      let chkn: Int = if mode_ok and ischeck and (inlen gt 0) and (text_len(chk) gt 0) then rt_write_file(a4, chk) else 0",
    '      let p1: Text = text_concat(a4, ".s37rel", heap)',
    '      let p2: Text = text_concat(a4, ".s37decl", heap)',
    '      let p3: Text = text_concat(a4, ".s37func", heap)',
    '      let p4: Text = text_concat(a4, ".s37checks", heap)',
    "      let on: Bool = mode_ok and iscompile and (inlen gt 0)",
    "      let h1: Int = if on then rt_output_open_path_raw(p1) else 0 sub 1",
    "      let h2: Int = if on then rt_output_open_path_raw(p2) else 0 sub 1",
    "      let h3: Int = if on then rt_output_open_path_raw(p3) else 0 sub 1",
    "      let h4: Int = if on then rt_output_open_path_raw(p4) else 0 sub 1",
    "      let okh: Bool = (h1 ge 0) and (h2 ge 0) and (h3 ge 0) and (h4 ge 0)",
    '      let res: Text = if okh then compile_program(input, heap, h1, h2, h3, h4, 0) else ""',
    "      let c1: Int = if h1 ge 0 then rt_output_close_raw(h1) else 0",
    "      let c2: Int = if h2 ge 0 then rt_output_close_raw(h2) else 0",
    "      let c3: Int = if h3 ge 0 then rt_output_close_raw(h3) else 0",
    "      let c4: Int = if h4 ge 0 then rt_output_close_raw(h4) else 0",
    "      let closed: Bool = (c1 eq 0) and (c2 eq 0) and (c3 eq 0) and (c4 eq 0)",
    '      let cok: Bool = okh and closed and (res eq "OK")',
    "      let fh: Int = if cok then rt_output_open_path_raw(a4) else 0 sub 1",
    "      let obuf: Text = s37_pow2_text(25, heap)",
    "      let e1: Int = if fh ge 0 then s37_emit_stream(p1, fh, obuf, heap) else 1",
    "      let e2: Int = if fh ge 0 then s37_emit_stream(p2, fh, obuf, heap) else 1",
    "      let e3: Int = if fh ge 0 then s37_emit_stream(p3, fh, obuf, heap) else 1",
    "      let e4: Int = if fh ge 0 then s37_emit_stream(p4, fh, obuf, heap) else 1",
    "      let fc: Int = if fh ge 0 then rt_output_close_raw(fh) else 0",
    "      let doneok: Bool = (e1 eq 0) and (e2 eq 0) and (e3 eq 0) and (e4 eq 0) and (fc eq 0)",
    "      let u1: Int = if on then rt_output_unlink_raw(p1) else 0",
    "      let u2: Int = if on then rt_output_unlink_raw(p2) else 0",
    "      let u3: Int = if on then rt_output_unlink_raw(p3) else 0",
    "      let u4: Int = if on then rt_output_unlink_raw(p4) else 0",
    "      let ew: Int = if on and (not cok) and (text_len(res) gt 0) then rt_write(2, res) else 0",
    "      ret if (not mode_ok) or (inlen le 0) then 1 else if ischeck then (if (text_len(chk) gt 0) and (chkn eq text_len(chk)) then 0 else 1) else if iscompile then (if cok and doneok then 0 else 1) else 1",
    "    end",
    "  end",
]

HEADER_RE = re.compile(r"^  (export version 1 )?fn ([A-Za-z_][A-Za-z_0-9]*) ")
DECL_RE = re.compile(r"(?m)^  (?:export version 1 )?fn ([A-Za-z_][A-Za-z_0-9]*) ")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def wrapper_text() -> str:
    return "\n".join(WRAPPER_LINES) + "\n"


def assemble(rich_text: str) -> dict:
    """Return the assembled source and assembly facts for the rich text."""
    lines = rich_text.split("\n")
    # The rich source ends with the module `end` line (column 0; function
    # bodies end with `  end`); require it to be the last non-empty line.
    nonempty = [i for i, line in enumerate(lines) if line.strip() != ""]
    if not nonempty or lines[nonempty[-1]] != "end":
        raise SystemExit("FAIL rich source does not end with the module end line")
    end_idx = nonempty[-1]
    if any(line.strip() for line in lines[end_idx + 1:]):
        raise SystemExit("FAIL rich source has content after the final module end")
    before = "\n".join(lines[:end_idx])
    after = "\n".join(lines[end_idx:])
    wrapper = wrapper_text()
    # Insert the wrapper immediately before the final module `end` with one
    # separating newline on each side.
    assembled = before + "\n" + wrapper + after
    if not assembled.endswith("end\n"):
        assembled += "\n"
    return {"assembled": assembled, "inserted_at_line": end_idx + 1}


def static_checks(rich_text: str, assembled: str) -> dict:
    """Static A-0 compatibility/usefulness checks for the assembled source."""
    rich_decls = DECL_RE.findall(rich_text)
    asm_decls = DECL_RE.findall(assembled)
    rich_exports = re.findall(r"(?m)^  export version 1 fn ([A-Za-z_][A-Za-z_0-9]*) ", rich_text)
    wrapper_names = [m for m in WRAPPER_FUNCTIONS if m in asm_decls]
    rt_refs = {name: assembled.count(name) for name in
               ["rt_argc", "rt_argv_into", "rt_read_file", "rt_write_file",
                "rt_output_open_path_raw", "rt_output_append_raw",
                "rt_output_close_raw", "rt_output_unlink_raw"]}
    # Sanity on the wrapper: no line comments, ASCII only, balanced braces and
    # parentheses across the wrapper text, no collision with rich names.
    wrapper = wrapper_text()
    checks = {
        "rich_bytes": len(rich_text.encode("utf-8")),
        "rich_lines": rich_text.count("\n"),
        "rich_sha256": sha256_bytes(rich_text.encode("utf-8")),
        "rich_function_declarations": len(rich_decls),
        "rich_plain_fn": len(rich_decls) - len(rich_exports),
        "rich_export_fn": len(rich_exports),
        "rich_exports": rich_exports,
        "rich_max_params": max(_param_count(line) for line in rich_text.split("\n")
                               if HEADER_RE.match(line)),
        "rich_records": {},
        "assembled_bytes": len(assembled.encode("utf-8")),
        "assembled_lines": assembled.count("\n"),
        "assembled_sha256": sha256_bytes(assembled.encode("utf-8")),
        "assembled_function_declarations": len(asm_decls),
        "assembled_plain_fn": len(asm_decls) - len(re.findall(r"(?m)^  export version 1 fn ", assembled)),
        "assembled_export_fn": len(re.findall(r"(?m)^  export version 1 fn ", assembled)),
        "wrapper_functions": wrapper_names,
        "wrapper_bytes": len(wrapper.encode("utf-8")),
        "wrapper_ascii": all(ord(c) < 128 for c in wrapper),
        "wrapper_braces_balanced": wrapper.count("{") == wrapper.count("}"),
        "wrapper_parens_balanced": wrapper.count("(") == wrapper.count(")"),
        "wrapper_mentions_rt": all(rt_refs[n] > 0 for n in rt_refs),
        "wrapper_calls_check_program": "check_program(input, heap)" in wrapper,
        "wrapper_calls_compile_program": "compile_program(input, heap, h1, h2, h3, h4, 0)" in wrapper,
        "wrapper_streams_four": all(tok in wrapper for tok in ('.s37rel', '.s37decl', '.s37func', '.s37checks')),
        "wrapper_concatenates": 's37_emit_stream(p1, fh, obuf, heap)' in wrapper and 's37_emit_stream(p4, fh, obuf, heap)' in wrapper,
        "wrapper_cleans_temp": 'rt_output_unlink_raw(p4)' in wrapper,
        "rich_has_themis_main": "themis_main" in rich_decls,
        "asm_themis_main_count": asm_decls.count("themis_main"),
        "rt_references": rt_refs,
        "ext_expected": all(rt_refs[n] > 0 for n in rt_refs),
        "widestride_expected": len(asm_decls) > 250,
        "tier": TIER["name"],
        "expected_target_bytes": TIER["target_bytes"],
        "rich_source_unchanged": sha256_bytes(rich_text.encode("utf-8")) == RICH_SOURCE["sha256"],
    }
    for m in re.finditer(r"(?m)^  record ([A-Za-z_][A-Za-z_0-9]*) \{([^}]*)\}", rich_text):
        fields = [p for p in m.group(2).split(",") if p.strip()]
        checks["rich_records"][m.group(1)] = len(fields)
    # No generated wrapper name may collide with an existing rich declaration.
    collisions = [n for n in WRAPPER_FUNCTIONS if rich_decls.count(n) > 0]
    checks["wrapper_name_collisions"] = collisions
    checks["unique_assembled_names"] = len(asm_decls) == len(set(asm_decls))
    return checks


def _param_count(header_line: str) -> int:
    lp = header_line.find("(")
    rp = header_line.find(")")
    if lp < 0 or rp < lp:
        return 0
    body = header_line[lp + 1:rp].strip()
    return 0 if not body else body.count(",") + 1


def pin_failures(checks: dict) -> list:
    failures = []
    for key in ("bytes", "sha256", "lines", "function_declarations", "plain_fn", "export_fn"):
        want = RICH_SOURCE[key]
        got = checks.get("rich_" + key)
        if got != want:
            failures.append("rich source %s mismatch: %r != expected %r" % (key, got, want))
    if checks.get("rich_exports") != RICH_EXPORTS:
        failures.append("rich exports mismatch: %r != %r" % (checks.get("rich_exports"), RICH_EXPORTS))
    if checks.get("assembled_function_declarations") != EXPECTED_ASSEMBLED_FUNCTIONS:
        failures.append("assembled function count %r != expected %r" % (
            checks.get("assembled_function_declarations"), EXPECTED_ASSEMBLED_FUNCTIONS))
    if checks.get("wrapper_functions") != WRAPPER_FUNCTIONS:
        failures.append("wrapper functions mismatch: %r" % (checks.get("wrapper_functions"),))
    if checks.get("wrapper_name_collisions"):
        failures.append("wrapper name collisions: %r" % (checks.get("wrapper_name_collisions"),))
    if not checks.get("unique_assembled_names"):
        failures.append("duplicate function names in assembled source")
    if not checks.get("wrapper_mentions_rt") or not checks.get("ext_expected"):
        failures.append("wrapper does not reference all eight rt_* entry/sink names")
    if not checks.get("wrapper_calls_check_program"):
        failures.append("wrapper does not call check_program")
    if not checks.get("wrapper_calls_compile_program"):
        failures.append("wrapper does not call compile_program with the four stream handles")
    if not checks.get("wrapper_streams_four"):
        failures.append("wrapper does not define the four canonical stream temp suffixes")
    if not checks.get("wrapper_concatenates"):
        failures.append("wrapper does not concatenate the four streams through s37_emit_stream")
    if not checks.get("wrapper_cleans_temp"):
        failures.append("wrapper does not unlink its temp stream files")
    if checks.get("rich_has_themis_main"):
        failures.append("rich source unexpectedly already has themis_main")
    if checks.get("asm_themis_main_count") != 1:
        failures.append("assembled source must have exactly one themis_main")
    for key in ("wrapper_ascii", "wrapper_braces_balanced", "wrapper_parens_balanced"):
        if not checks.get(key):
            failures.append("wrapper check failed: %s" % key)
    if not checks.get("rich_source_unchanged"):
        failures.append("rich source hash differs from pinned unmodified source")
    return failures


def main() -> int:
    parser = argparse.ArgumentParser(description="Assemble rich selfhost/compiler.themis with an Option A themis_main wrapper")
    parser.add_argument("--source", default=str(ROOT / RICH_SOURCE_REL), help="rich compiler source (read-only)")
    parser.add_argument("--out", default=DEFAULT_OUT, help="assembled Themis source output path")
    parser.add_argument("--report", default=DEFAULT_REPORT, help="assembly facts JSON output path")
    parser.add_argument("--dry-run", action="store_true", help="assemble and check only; write nothing")
    args = parser.parse_args()
    source = Path(args.source)
    try:
        rich_bytes = source.read_bytes()
    except OSError as exc:
        print("FAIL cannot read rich source %s: %s" % (source, exc), file=sys.stderr)
        return 1
    rich_text = rich_bytes.decode("utf-8")
    asm = assemble(rich_text)
    checks = static_checks(rich_text, asm["assembled"])
    checks["inserted_before_line"] = asm["inserted_at_line"]
    checks["source"] = RICH_SOURCE_REL if source.resolve() == (ROOT / RICH_SOURCE_REL).resolve() else str(source)
    checks["schema"] = "themis.option_a_rich_assembly.v1"
    failures = pin_failures(checks)
    checks["ok"] = not failures
    checks["failures"] = failures
    if failures:
        print("FAIL rich Option A assembly: %s" % "; ".join(failures), file=sys.stderr)
    if not args.dry_run:
        out = Path(args.out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(asm["assembled"].encode("utf-8"))
        # Record paths relative to the repository when possible; the default
        # output under /tmp is recorded as-is (never a committed path).
        report = Path(args.report)
        report.parent.mkdir(parents=True, exist_ok=True)
        checks["assembled_path"] = args.out
        report.write_text(json.dumps(checks, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("rich Option A assembly: %s rich=%d B/%d lines/%d fns assembled=%d B/%d lines/%d fns wrapper=%d fns/%d B sha256=%s -> %s" % (
        "ok" if not failures else "FAIL",
        checks["rich_bytes"], checks["rich_lines"], checks["rich_function_declarations"],
        checks["assembled_bytes"], checks["assembled_lines"], checks["assembled_function_declarations"],
        len(checks["wrapper_functions"]), checks["wrapper_bytes"], checks["assembled_sha256"], args.out))
    return 0 if not failures else 1


if __name__ == "__main__":
    raise SystemExit(main())
