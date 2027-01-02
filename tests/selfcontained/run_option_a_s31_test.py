#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A Slice S31 tests: spec-conformant u{HEX} text literal escapes.

DR-LDS-O03 / THEMIS-GRAMMAR-001 define text literal escapes only as
`u{HEX}`: uppercase hex, 1 to 6 digits, no leading zeros, Unicode scalar
0..10FFFF non-surrogate. Printable ASCII 0x20..0x7E except the double quote
and the trigger `u{` is literal; literal `u{` is `u{75}{`; the double quote is
`u{22}`; backslash is an ordinary content byte and there are NO backslash
escapes. S31 replaces S30's non-conformant backslash escapes.

This runner builds the stage0-seeded C0' (scripts/build_option_a_compiler.py)
and checks:
- positives: `string_escapes.themis` (`u{22}`, `u{9}`, `u{A}`, `u{0}`,
  `u{75}{`, literal backslash, `"\\u{22}"` -> 5C 22, `"\\\\"` -> 5C 5C, `u{E9}`
  -> C3 A9, `u{1F600}` -> F0 9F 98 80, boundaries `u{7F}`/`u{80}`/`u{7FF}`/
  `u{800}`/`u{FFFF}`/`u{10000}`/`u{10FFFF}`/`u{0}`, plain ASCII and `U{22}`),
  `backslash_literal.themis` (exact stdout 5C 22 5C 5C) and
  `unicode_escapes.themis` (exact stdout C3 A9 F0 9F 98 80): compile twice
  (byte-deterministic), Tier A0 audit + source scan, clean-env run, exact
  exit 42, bytes, SHA-256 and stdout.
- negatives: malformed or raw escapes fail closed (exit 1, no artifact):
  lowercase hex, too many digits, leading zeros, empty escape, raw `u{`,
  missing `}`, space/invalid hex digit, surrogates D800/DFFF, >10FFFF,
  raw control/DEL/non-ASCII bytes inside a literal, raw newline/CR, and the
  checked-in `neg_string_unterminated.themis`.
- narrow escape-free targets keep their S29/S30 bytes: ret42 `d1ef766a...`,
  hello_write `0b9da892...`, argv_fs `695a235c...`, text_concat `23c75066...`,
  call_record_arg `60fc232b...`.
This runner does not compile S; the C1=C2=C3 fixed point, guarded RSS and the
real option-a chain are validated separately (see OPTION-A.md section 34).
Candidate/experimental subset only; release_evidence remains false.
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

# (name, source, bytes, sha256, exit, stdout bytes)
POSITIVES = [
    ("string_escapes", "tests/selfcontained/option_a/string_escapes.themis", 1064960,
     "948db5293fe01eb7d12c10cdb9bade76f940db0ebef94a38268a666f5c5570f7", 42,
     bytes.fromhex(
         "412022204220092043200a20442000204520757b2046205c222047205c5c204820c3a9204920f09f9880204a")),
    ("backslash_literal", "tests/selfcontained/option_a/backslash_literal.themis", 1064960,
     "4f4e1685d96418535720a832304a663791def5f809f9d90a2e5e69449aa861ea", 42,
     bytes.fromhex("5c225c5c")),
    ("unicode_escapes", "tests/selfcontained/option_a/unicode_escapes.themis", 1064960,
     "feca7e5fb54a1983bb9f6946026419e7705cf5e2432c48981719d81843838db4", 42,
     bytes.fromhex("c3a9f09f9880")),
]

# (name, literal bytes inserted after `let s: Text = `, description)
NEGATIVE_LITERALS = [
    ("lowercase_hex", b'"u{2a}"', "lowercase hex digit a (uppercase A-F only)"),
    ("lowercase_e9", b'"u{e9}"', "lowercase hex digits e9"),
    ("lowercase_emoji", b'"u{1f600}"', "lowercase hex digits 1f600"),
    ("leading_zero_022", b'"u{022}"', "leading zero 022"),
    ("leading_zero_00", b'"u{00}"', "leading zero 00"),
    ("leading_zero_0A", b'"u{0A}"', "leading zero 0A"),
    ("leading_zero_0041", b'"u{0041}"', "leading zero 0041"),
    ("too_many_digits", b'"u{1000000}"', "seven hex digits (max six)"),
    ("empty_escape", b'"u{}"', "empty escape u{}"),
    ("raw_trigger", b'"u{"', "raw u{ with no body or close"),
    ("missing_close", b'"u{22"', "missing } before the closing quote"),
    ("missing_close_text", b'"a u{22 b"', "missing } inside surrounding text"),
    ("space_in_hex", b'"u{22 }"', "space before }"),
    ("invalid_hex_G", b'"u{G}"', "non-hex digit G"),
    ("invalid_hex_z", b'"u{2z}"', "non-hex digit z after a valid digit"),
    ("surrogate_D800", b'"u{D800}"', "UTF-16 surrogate U+D800"),
    ("surrogate_DFFF", b'"u{DFFF}"', "UTF-16 surrogate U+DFFF"),
    ("out_of_range_110000", b'"u{110000}"', "scalar 0x110000 above 0x10FFFF"),
    ("out_of_range_FFFFFF", b'"u{FFFFFF}"', "six digits above 0x10FFFF"),
    ("out_of_range_1F6000", b'"u{1F6000}"', "five digits above 0x10FFFF"),
    ("raw_tab", b'"a\tb"', "raw tab 0x09 inside a literal"),
    ("raw_del", b'"a\x7fb"', "raw DEL 0x7F inside a literal"),
    ("raw_non_ascii", b'"a\xc3\xa9b"', "raw non-ASCII UTF-8 bytes inside a literal"),
    ("raw_newline", b'"a\nb"', "raw newline inside a literal"),
    ("raw_cr", b'"a\rb"', "raw carriage return inside a literal"),
]

NEG_HEADER = (
    b'module m id "option_a.neg_escape" generation 1 aliasing tree_borrows do\n'
    b'  export version 1 fn themis_main (allocator heap: Allocator) -> Int effects memory_mutate do\n'
    b'    region rb alloc heap do\n'
    b'      let s: Text = '
)
NEG_FOOTER = (
    b'\n      let n: Int = text_len(s)\n'
    b'      ret 0\n'
    b'    end\n'
    b'  end\n'
    b'end\n'
)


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


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S31 u{HEX} escape conformance tests")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--results-file", default="OPTION-A-S31-RESULTS.json",
                        help="results file under tests/selfcontained when --write-results is given")
    parser.add_argument("--c0", help="Use an existing C0' binary instead of rebuilding")
    args = parser.parse_args()
    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s31-"))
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
            print("option A S31: FAIL")
            return 1
        build_doc = json.loads((seed_dir / "build.json").read_text())
        c0 = Path(build_doc["compiler"])

    records = []

    # 1. Positive escape fixtures: compile x2, audit, clean-env run.
    for name, rel, expected_bytes, expected_sha, expected_exit, expected_stdout in POSITIVES:
        cw = work / ("compile-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        src = ROOT / rel
        shutil.copyfile(src, cw / "source.themis")
        r1 = run([c0, "compile", "source.themis", "-o", "out1.macho"], cwd=cw, env=env, timeout=240)
        r2 = run([c0, "compile", "source.themis", "-o", "out2.macho"], cwd=cw, env=env, timeout=240)
        rec = {"name": name, "kind": "positive_escape", "source": rel,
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
        rec.update({"target_exit": rp.returncode, "expected_target_exit": expected_exit,
                    "target_stdout_hex": rp.stdout.hex(),
                    "expected_target_stdout_hex": expected_stdout.hex()})
        rec["target_ok"] = (rp.returncode == expected_exit and rp.stdout == expected_stdout)
        rec["ok"] = bool(rec.get("audit_ok") and rec.get("source_scan_findings", 1) == 0
                         and rec.get("target_ok") and rec.get("deterministic")
                         and rec.get("bytes") == expected_bytes and rec.get("sha256") == expected_sha)
        if not rec["ok"]:
            fail("%s: audit/target/hash mismatch: exit=%r stdout=%r sha=%r bytes=%r" % (
                name, rp.returncode, rp.stdout, rec.get("sha256"), rec.get("bytes")))
        records.append(rec)

    # 2. Checked-in unterminated literal fails closed.
    cw = work / "compile-neg-string"
    cw.mkdir(parents=True, exist_ok=True)
    env, _ = clean_env(cw / "env")
    neg_src = ROOT / "tests/selfcontained/option_a/neg_string_unterminated.themis"
    neg_out = cw / "out.macho"
    rn = run([c0, "compile", str(neg_src), "-o", str(neg_out)], cwd=cw, env=env, timeout=120)
    rec = {"name": "neg_string_unterminated", "kind": "negative_fail_closed",
           "source": str(neg_src.relative_to(ROOT)), "compile_exit": rn.returncode,
           "artifact_absent": not neg_out.exists(),
           "ok": bool(rn.returncode == 1 and not neg_out.exists())}
    if not rec["ok"]:
        fail("neg_string_unterminated: expected exit 1 and no artifact, got exit=%r artifact=%r" % (
            rn.returncode, neg_out.exists()))
    records.append(rec)

    # 3. Malformed / raw escape negatives: each generated literal must fail
    # closed with exit 1 and no artifact.
    for name, literal, desc in NEGATIVE_LITERALS:
        cw = work / ("neg-" + name)
        cw.mkdir(parents=True, exist_ok=True)
        env, _ = clean_env(cw / "env")
        src = cw / "source.themis"
        out = cw / "out.macho"
        src.write_bytes(NEG_HEADER + literal + NEG_FOOTER)
        rr = run([c0, "compile", "source.themis", "-o", "out.macho"], cwd=cw, env=env, timeout=120)
        rec = {"name": "neg_escape_" + name, "kind": "negative_fail_closed",
               "description": desc, "literal_hex": literal.hex(),
               "literal_utf8": literal.decode("utf-8", errors="backslashreplace"),
               "source_sha256": sha256_file(src), "compile_exit": rr.returncode,
               "artifact_absent": not out.exists(),
               "ok": bool(rr.returncode == 1 and not out.exists())}
        if not rec["ok"]:
            fail("neg_escape_%s: expected exit 1 and no artifact, got exit=%r artifact=%r (%s)" % (
                name, rr.returncode, out.exists(), desc))
        records.append(rec)

    # 4. Narrow escape-free target byte-identity regressions.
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

    ok = not failures
    record = {
        "schema": "themis.option_a_s31_results.v1",
        "slice": "S31 spec-conformant u{HEX} text literal escapes (DR-LDS-O03: uppercase hex, 1-6 digits, no leading zeros, scalar 0..10FFFF non-surrogate, UTF-8 bytes; backslash literal, no backslash escapes; malformed/raw -> fail closed) + narrow byte-identity; candidate/experimental subset only",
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
        "notes": "Malformed-escape negatives are generated in the work dir (one literal per source) and must fail closed with exit 1 and no artifact; the checked-in unterminated fixture is neg_string_unterminated.themis. The C1=C2=C3 fixed point, guarded RSS and the real option-a chain are validated separately (OPTION-A.md section 34). Candidate/experimental subset only; release_evidence remains false.",
    }
    if args.write_results:
        (HERE / args.results_file).write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for rec in records:
        print("%s %s%s" % ("PASS" if rec.get("ok") else "FAIL", rec["name"],
                           (" exit=%s" % rec.get("target_exit") if rec.get("target_exit") is not None else "")))
    print("option A S31: %s (%d cases, %d failures)" % (
        "pass" if ok else "fail", len(records), len(failures)))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
