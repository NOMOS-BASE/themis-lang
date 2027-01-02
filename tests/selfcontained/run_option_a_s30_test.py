#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
r"""Option A Slice S30 tests: wide bump-heap exhaustion fallback + corrected string escapes.

S31 corrected the S30 escape behavior: DR-LDS-O03 / THEMIS-GRAMMAR-001 define
text literal escapes only as `u{HEX}` (uppercase hex, 1 to 6 digits, no
leading zeros, Unicode scalar, non-surrogate); backslash is an ordinary
content byte and there are no backslash escapes. S30's backslash-escape form
was non-conformant. This runner keeps the S30 heap fallback + narrow target
byte-identity checks and now checks the spec-conformant fixture (the broad
S31 escape conformance suite is tests/selfcontained/run_option_a_s31_test.py):
- string escapes (spec-conformant, S31): `string_escapes.themis` decodes
  `u{22}`, `u{9}`, `u{A}`, `u{0}`, `u{75}{`, literal backslashes, `\u{22}`
  (backslash+quote), `\\` (two backslashes), `u{E9}` and `u{1F600}` UTF-8; it
  exits 42 and writes exact bytes (incl. NUL) to stdout; an unterminated
  string fails closed with exit 1 and no artifact.
- narrow target bytes must stay identical:
  ret42 d1ef766a..., hello_write 0b9da892..., argv_fs 695a235c...,
  text_concat 23c75066..., call_record_arg 60fc232b...
- wide bump-heap exhaustion safety: the wide (widestride) target initialises a
  bump heap in x20/x21 and every wide bump site (record literal, byte_text,
  text_concat via rt_concat_code_wide) checks pointer+size <= heap end; on
  exhaustion it falls back to mmap page allocation, and if mmap fails it exits
  cleanly with status 1 instead of writing past the mapping. S33b maps a 4 GiB
  reserve (`movz x1,#1,lsl#32`) for the 280-tier wide target (S30/S33a used
  2 GiB, `movz x1,#0x8000,lsl #16`). Three synthetic wide probes (250 dummy
  fns + rt_argc so widestride is selected -> 280 tier) are compiled with C0',
  then their two heap-size `movz x1,#1,lsl #32` immediates (mmap length and
  x21 heap end) are patched to 16 bytes and the target is re-signed ad-hoc
  (`codesign --force --sign -`). With a 16-byte heap the first allocation fits
  bump and the rest take the mmap fallback:
    * record probe: 1101 pair records (17,616 B requested) -> exit 77
    * byte_text probe: 1101 byte_text allocations (17,616 B) -> exit 77
    * concat probe: 129 concatenations (16,770 B) -> exit 2, len 258
  The unpatched (4 GiB heap, S33b) targets must produce the same exits.
This runner does not compile S; the C1=C2=C3 guarded fixed point and chain are
validated separately (run_selfcontained_chain.py option-a). Candidate/experimental
subset only; release_evidence remains false.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / "scripts" / "build_option_a_compiler.py"
AUDIT = ROOT / "scripts" / "audit-selfcontained.py"
CODESIGN = "/usr/bin/codesign"

# Narrow / non-widestride targets must stay byte-identical (S29 pins).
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

ESCAPES = {
    "source": "tests/selfcontained/option_a/string_escapes.themis",
    "bytes": 1064960,
    "sha256": "948db5293fe01eb7d12c10cdb9bade76f940db0ebef94a38268a666f5c5570f7",
    "exit": 42,
    "stdout": bytes.fromhex(
        "412022204220092043200a20442000204520757b2046205c222047205c5c204820c3a9204920f09f9880204a"),
}

WIDE_TARGET_BYTES = 4767744
HEAP_MOVZ = 0xD2C00021  # movz x1, #1, lsl #32 (4 GiB; S33b 280-tier wide target)
HEAP_SMALL = 16
HEAP_SMALL_WORD = 0xD2800000 | (HEAP_SMALL << 5) | 1  # movz x1, #16
INVALID_SYSCALL_WORD = 0xD2803210  # movz x16, #400 (no such syscall -> carry set)

# Instruction prefixes (as 32-bit words) used to locate the wide helper
# sequences inside a target; each must occur exactly once.
INITW_PREFIX = [0xD2800000, 0xD2C00021, 0xD2800062, 0xD2820043,
                0x92800004, 0xD2800005, 0xD28018B0, 0xD4001001]
ALLOC_PREFIX = [2853438432, 2332098562, 3944022111, 1409286441,
                3531604066, 3531735107, 2457862148, 3531603973,
                3531610288, 3556773889]
CONCAT_PREFIX = [2853438441, 2332229674, 2332688678, 3944022239,
                 1409286793, 2852127734, 2852193271, 2852258808,
                 2852324345, 2852783073, 3531603968, 3531604066,
                 3531735107, 2457862148, 3531603973, 3531610288,
                 3556773889]

# (kind, requested bytes, description, variants)
# variant: (name, heap16, init_invalid, alloc_invalid, concat_invalid, expected_exit, description)
PROBES = [
    ("record_heap16", 1101 * 16,
     "recs(1100): 1101 pair records (16 B each); reads r.a after each allocation",
     [
         ("record_heap16", True, False, False, False, 77,
          "16-byte heap: first record fits bump, 1100 allocations take the mmap fallback"),
         ("record_init_fail", False, True, False, False, 77,
          "heap reserve mmap forced to fail: x20=x21=0 and every allocation uses the fallback"),
         ("record_alloc_fail", True, False, True, False, 1,
          "fallback mmap forced to fail: clean exit(1), never SIGSEGV"),
     ]),
    ("byte_text_heap16", 1101 * 16,
     "bts(1100): 1101 byte_text(65) allocations (16 B each); checks text_len=1 and content eq A",
     [
         ("byte_text_heap16", True, False, False, False, 77,
          "16-byte heap: first byte_text fits bump, 1100 take the fallback"),
     ]),
    ("concat_heap16", 129 * 130,
     "cats(129): 129 text_concat allocations (sum 2..258 = 16,770 B); checks len 258 and first/last bytes",
     [
         ("concat_heap16", True, False, False, False, 2,
          "16-byte heap: concat bump fits 3 allocations, 126 take the fallback"),
         ("concat_fail_closed", True, False, False, True, 1,
          "concat fallback mmap forced to fail: clean exit(1), never SIGSEGV"),
     ]),
]

PROBE_HEADER = 'module probe id "option_a.wide_heap_probe" generation 1 aliasing tree_borrows do'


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


def words_bytes(words) -> bytes:
    return b"".join(struct.pack("<I", w) for w in words)


def find_words(raw: bytes, words) -> int:
    """Return the file offset of a unique word sequence (or -1 / -2 if not unique)."""
    needle = words_bytes(words)
    first = raw.find(needle)
    if first < 0:
        return -1
    if raw.find(needle, first + 1) >= 0:
        return -2
    return first


def patch_word(raw: bytearray, offset: int, word: int) -> None:
    raw[offset:offset + 4] = struct.pack("<I", word)


def make_probe_source(kind: str) -> str:
    """Build a synthetic widestride (ext + >250 fns) source for heap probes."""
    lines = [PROBE_HEADER]
    if kind == "record_heap16":
        lines.append("  record pair { a: Int, b: Int }")
    for i in range(250):
        lines += [
            "  fn d%d (x: Int) -> Int effects none do" % i,
            "    ret x",
            "  end",
        ]
    if kind == "record_heap16":
        lines += [
            "  fn recs (n: Int, allocator heap: Allocator) -> Int effects memory_mutate do",
            "    region rb alloc heap do",
            "      let r: pair = { a: n, b: 1 }",
            "      ret if n le 0 then 1 else (if r.a eq n then 1 else 100) add recs(n sub 1, heap)",
            "    end",
            "  end",
            "  export version 1 fn themis_main (allocator heap: Allocator) -> Int effects memory_mutate do",
            "    region rb alloc heap do",
            "      let a: Int = rt_argc(0)",
            "      ret recs(1100, heap)",
            "    end",
            "  end",
        ]
    elif kind == "byte_text_heap16":
        lines += [
            "  fn bts (n: Int, allocator heap: Allocator) -> Int effects memory_mutate do",
            "    region rb alloc heap do",
            "      let t: Text = match byte_text(65, heap) { some(x) -> x, none -> \"\" }",
            "      ret if n le 0 then (if (text_len(t) eq 1) and (t eq \"A\") then 1 else 100) else (if (text_len(t) eq 1) and (t eq \"A\") then 1 else 100) add bts(n sub 1, heap)",
            "    end",
            "  end",
            "  export version 1 fn themis_main (allocator heap: Allocator) -> Int effects memory_mutate do",
            "    region rb alloc heap do",
            "      let a: Int = rt_argc(0)",
            "      ret bts(1100, heap)",
            "    end",
            "  end",
        ]
    elif kind == "concat_heap16":
        lines += [
            "  fn cats (n: Int, allocator heap: Allocator) -> Text effects memory_mutate do",
            "    region rb alloc heap do",
            "      ret if n le 0 then \"\" else text_concat(cats(n sub 1, heap), \"ab\", heap)",
            "    end",
            "  end",
            "  export version 1 fn themis_main (allocator heap: Allocator) -> Int effects memory_mutate do",
            "    region rb alloc heap do",
            "      let a: Int = rt_argc(0)",
            "      let t: Text = cats(129, heap)",
            "      let f: Int = match text_byte_at(t, 0) { some(b) -> b, none -> 0 sub 1 }",
            "      let l: Int = match text_byte_at(t, 257) { some(b) -> b, none -> 0 sub 1 }",
            "      ret if (text_len(t) eq 258) and (f eq 97) and (l eq 98) then 2 else 0",
            "    end",
            "  end",
        ]
    else:
        raise ValueError(kind)
    lines += ["end", ""]
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S30 escapes + heap fallback tests")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--results-file", default="OPTION-A-S30-RESULTS.json",
                        help="results file under tests/selfcontained when --write-results is given")
    parser.add_argument("--c0", help="Use an existing C0' binary instead of rebuilding")
    args = parser.parse_args()
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s30-"))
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
            print("option A S30: FAIL")
            return 1
        build_doc = json.loads((seed_dir / "build.json").read_text())
        c0 = Path(build_doc["compiler"])

    records = []

    # 1. String escapes: deterministic compile x2, audit, exact binary stdout.
    cw = work / "compile-string-escapes"
    cw.mkdir(parents=True, exist_ok=True)
    env, _ = clean_env(cw / "env")
    src = ROOT / ESCAPES["source"]
    shutil.copyfile(src, cw / "source.themis")
    r1 = run([c0, "compile", "source.themis", "-o", "out1.macho"], cwd=cw, env=env, timeout=240)
    r2 = run([c0, "compile", "source.themis", "-o", "out2.macho"], cwd=cw, env=env, timeout=240)
    rec = {"name": "string_escapes", "kind": "ok", "source": ESCAPES["source"],
           "source_sha256": sha256_file(src), "compile_exit": r1.returncode,
           "second_compile_exit": r2.returncode}
    out1, out2 = cw / "out1.macho", cw / "out2.macho"
    if r1.returncode != 0 or r2.returncode != 0 or not out1.is_file() or not out2.is_file():
        fail("string_escapes: compile failed or missing artifact")
        rec["ok"] = False
    else:
        os.chmod(out1, 0o755)
        rec["bytes"] = out1.stat().st_size
        rec["sha256"] = sha256_file(out1)
        rec["deterministic"] = out1.read_bytes() == out2.read_bytes()
        audit = run([sys.executable, AUDIT, "audit", "--tamper-exec", "--scan-source",
                     "selfhost/selfcontained/option_a", "--artifact", str(out1), "--json"], timeout=600)
        try:
            adoc = json.loads(audit.stdout)
            rec["audit_ok"] = bool(adoc.get("ok"))
            rec["source_scan_findings"] = len(adoc.get("source_scan_findings", []))
            rec["codesign_status"] = [a.get("codesign", {}).get("status") for a in adoc.get("artifacts", [])]
            rec["tamper_exec_returncodes"] = [a.get("tamper", {}).get("execution_returncode")
                                             for a in adoc.get("artifacts", [])]
        except Exception as exc:  # noqa: BLE001
            rec["audit_ok"] = False
            rec["audit_error"] = "%s: %s" % (exc, (audit.stderr or audit.stdout)[-400:])
        renv, _ = clean_env(cw / "runenv")
        rp = run([str(out1)], cwd=cw, env=renv, timeout=60, binary=True)
        rec.update({"target_exit": rp.returncode, "expected_target_exit": ESCAPES["exit"],
                    "target_stdout_hex": rp.stdout.hex(),
                    "expected_target_stdout_hex": ESCAPES["stdout"].hex()})
        rec["target_ok"] = (rp.returncode == ESCAPES["exit"] and rp.stdout == ESCAPES["stdout"])
        rec["ok"] = bool(rec.get("audit_ok") and rec.get("source_scan_findings", 1) == 0
                         and rec.get("target_ok") and rec.get("deterministic")
                         and rec.get("bytes") == ESCAPES["bytes"] and rec.get("sha256") == ESCAPES["sha256"])
        if not rec["ok"]:
            fail("string_escapes: audit/target/hash mismatch: exit=%r stdout=%r sha=%r bytes=%r" % (
                rp.returncode, rp.stdout, rec.get("sha256"), rec.get("bytes")))
    records.append(rec)

    # 2. Unterminated string literal fails closed.
    cw = work / "compile-neg-string"
    cw.mkdir(parents=True, exist_ok=True)
    env, _ = clean_env(cw / "env")
    neg_src = ROOT / "tests/selfcontained/option_a/neg_string_unterminated.themis"
    neg_out = cw / "out.macho"
    rn = run([c0, "compile", str(neg_src), "-o", str(neg_out)], cwd=cw, env=env, timeout=120)
    rec = {"name": "neg_string_unterminated", "kind": "fail", "source": str(neg_src.relative_to(ROOT)),
           "compile_exit": rn.returncode, "artifact_absent": not neg_out.exists(),
           "ok": bool(rn.returncode != 0 and not neg_out.exists())}
    if not rec["ok"]:
        fail("neg_string_unterminated: expected nonzero exit and no artifact")
    records.append(rec)

    # 3. Narrow target byte-identity regressions.
    for name, rel, expected_bytes, expected_sha in NARROW:
        cw = work / ("compile-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        out = cw / "out.macho"
        rr = run([c0, "compile", str(ROOT / rel), "-o", str(out)], cwd=cw, env=env, timeout=240)
        rec = {"name": name, "kind": "narrow_byte_identity", "source": rel,
               "compile_exit": rr.returncode, "ok": False}
        if rr.returncode == 0 and out.is_file():
            rec.update({"bytes": out.stat().st_size, "sha256": sha256_file(out),
                        "expected_bytes": expected_bytes, "expected_sha256": expected_sha})
            rec["ok"] = bool(rec["bytes"] == expected_bytes and rec["sha256"] == expected_sha)
        if not rec["ok"]:
            fail("%s: narrow target bytes changed (got %r/%r)" % (
                name, rec.get("bytes"), rec.get("sha256")))
        records.append(rec)

    # 4. Wide bump-heap exhaustion / mmap-failure probes. Each synthetic target
    # is compiled once; variants patch the heap-size movz immediates to 16 B
    # and/or force raw-syscall failure (init reserve, alloc fallback, concat
    # fallback), re-sign ad-hoc and must exit with the expected status.
    needle = struct.pack("<I", HEAP_MOVZ)
    for kind, requested, desc, variants in PROBES:
        cw = work / ("probe-" + kind)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        source = make_probe_source(kind)
        (cw / "probe.themis").write_text(source, encoding="utf-8")
        out = cw / "probe.macho"
        rr = run([c0, "compile", "probe.themis", "-o", "probe.macho"], cwd=cw, env=env, timeout=300)
        if rr.returncode != 0 or not out.is_file():
            fail("%s: probe compile failed or missing artifact" % kind)
            records.append({"name": kind, "kind": "wide_heap_probe_compile", "ok": False,
                            "compile_exit": rr.returncode})
            continue
        raw = bytearray(out.read_bytes())
        base_sha = sha256_file(out)
        os.chmod(out, 0o755)
        renv, _ = clean_env(cw / "runenv")
        rp = run([str(out)], cwd=cw, env=renv, timeout=60)
        heap_offsets = []
        pos = raw.find(needle)
        while pos >= 0:
            heap_offsets.append(pos)
            pos = raw.find(needle, pos + 1)
        init_off = find_words(bytes(raw), INITW_PREFIX)
        alloc_off = find_words(bytes(raw), ALLOC_PREFIX)
        concat_off = find_words(bytes(raw), CONCAT_PREFIX)
        layout_ok = bool(len(raw) == WIDE_TARGET_BYTES and len(heap_offsets) == 2
                         and init_off >= 0 and alloc_off >= 0 and concat_off >= 0)
        if not layout_ok:
            fail("%s: unexpected wide layout (size=%d heap_movz=%d initw=%d alloc=%d concat=%d)" % (
                kind, len(raw), len(heap_offsets), init_off, alloc_off, concat_off))
            records.append({"name": kind, "kind": "wide_heap_layout", "ok": False,
                            "bytes": len(raw), "sha256": base_sha,
                            "heap_movz_offsets": heap_offsets, "initw_offset": init_off,
                            "alloc_offset": alloc_off, "concat_offset": concat_off})
            continue
        for vname, heap16, init_invalid, alloc_invalid, concat_invalid, expected_exit, vdesc in variants:
            data = bytearray(raw)
            if heap16:
                for off in heap_offsets:
                    patch_word(data, off, HEAP_SMALL_WORD)
            if init_invalid:
                patch_word(data, init_off + 24, INVALID_SYSCALL_WORD)
            if alloc_invalid:
                patch_word(data, alloc_off + 32, INVALID_SYSCALL_WORD)
            if concat_invalid:
                patch_word(data, concat_off + 60, INVALID_SYSCALL_WORD)
            patched = cw / (vname + ".macho")
            patched.write_bytes(bytes(data))
            cs = run([CODESIGN, "--force", "--sign", "-", str(patched)], cwd=cw, timeout=120)
            rec = {"name": vname, "kind": "wide_heap_fallback", "probe": kind,
                   "description": vdesc, "source_description": desc,
                   "heap_bytes": HEAP_SMALL if heap16 else None,
                   "requested_bytes": requested, "expected_target_exit": expected_exit,
                   "base_target_sha256": base_sha, "unpatched_exit": rp.returncode,
                   "init_mmap_forced_fail": bool(init_invalid),
                   "alloc_fallback_forced_fail": bool(alloc_invalid),
                   "concat_fallback_forced_fail": bool(concat_invalid),
                   "patched_bytes": len(data), "patched_equals_base_size": len(data) == len(raw),
                   "codesign_exit": cs.returncode, "ok": False}
            if cs.returncode != 0:
                fail("%s: codesign failed: %s" % (vname, (cs.stderr or cs.stdout).strip()[-200:]))
                records.append(rec)
                continue
            os.chmod(patched, 0o755)
            rs = run([str(patched)], cwd=cw, env=renv, timeout=60)
            rec["smallheap_exit"] = rs.returncode
            rec["fallback_exercised"] = bool(init_invalid or alloc_invalid or concat_invalid
                                             or (heap16 and requested > HEAP_SMALL))
            rec["ok"] = bool(rs.returncode == expected_exit and rp.returncode == variants[0][5]
                             and rec["fallback_exercised"] and rec["patched_equals_base_size"]
                             and rec["codesign_exit"] == 0)
            if not rec["ok"]:
                fail("%s: patched exit=%r unpatched exit=%r expected=%r" % (
                    vname, rs.returncode, rp.returncode, expected_exit))
            records.append(rec)

    ok = not failures
    record = {
        "schema": "themis.option_a_s30_results.v1",
        "slice": "S30 wide bump-heap exhaustion mmap fallback (record/byte_text/concat) + narrow byte-identity, with the S31 spec-conformant u{HEX} string_escapes fixture; candidate/experimental subset only (S30 backslash escapes were non-conformant and are corrected in S31)",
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
        "notes": "Synthetic heap probes are test-only targets whose heap-size movz immediates are patched to 16 B and re-signed ad-hoc; they are not evidence artifacts. The C1=C2=C3 fixed point and chain are validated separately.",
    }
    if args.write_results:
        (HERE / args.results_file).write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for rec in records:
        print("%s %s%s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"],
                           (" exit=%s" % rec.get("target_exit") if rec.get("target_exit") is not None else "")))
    print("option A S30: %s (%d cases, %d failures)" % (
        "pass" if ok else "fail", len(records), len(failures)))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
