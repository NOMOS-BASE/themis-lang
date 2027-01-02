#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Build the Option A bootstrap seed compiler C0'.

C0' is the stage0-built executable of the Option A compiler source S
(`selfhost/selfcontained/option_a/compiler.themis`). stage0 `themis-lower` /
`themis-build` compile S to a Mach-O object with a custom host-bindings
manifest whose entries map S's raw-pointer runtime stubs to the host runtime
(`seed_runtime.c` implements the closed-ABI argv and fs read/fs write symbols
with correct Darwin error handling; `seed_runtime.s` supplies the
allocator/arena/panic helpers - S34 introduced and S35 keeps: `_themis_rt_alloc` is a lazy 4 GiB bump
allocator with a page-rounded mmap fallback, not one mmap per allocation;
`seed_bindings.json` maps S's runtime stubs to those closed ABI host symbols). `driver_entry.s` supplies
`_main(argc, argv)` and calls S's `driver_main`; ld64 links libSystem into the
seed executable by policy.

This is a build-time seed only (C0'): stage0, clang, ld64 and libSystem are
allowed for C0'. C1/C2/C3 targets emitted by C0' are Tier A0 clean and use
only the runtime helpers emitted into them. No C1/C2/C3 fixed point or claim
is made here; see selfhost/selfcontained/OPTION-A.md.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OA = ROOT / "selfhost" / "selfcontained" / "option_a"
SOURCE = OA / "compiler.themis"
BINDINGS = OA / "seed_bindings.json"
ENTRY_ASM = ROOT / "selfhost" / "backend" / "driver_entry.s"
SEED_ASM = OA / "seed_runtime.s"
SEED_C = OA / "seed_runtime.c"
THEMIS_LOWER = ROOT / "compiler" / "target" / "release" / "themis-lower"
THEMIS_BUILD = ROOT / "compiler" / "target" / "release" / "themis-build"
CLANG = "/usr/bin/clang"
TARGET = "arm64-apple-macosx14.0.0"
BOOTSTRAP_BUDGET = 4_000_000
DRIVER_SYMBOL = "_themis_std_x2eos_x2eprocess__driver_x5fmain"
SOURCE_HEADER = 'module option_a_compiler id "option_a.compiler"'
SEED_HEADER = 'module std_os_process id "std.os.process"'


def run(cmd, timeout=900):
    return subprocess.run([str(c) for c in cmd], cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description="Build the Option A bootstrap seed compiler C0'")
    parser.add_argument("--out-dir", default="/tmp/themis-option-a-compiler", help="seed build directory (not committed)")
    parser.add_argument("--out", help="C0' executable path (default: <out-dir>/option-a-compiler)")
    args = parser.parse_args()
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    compiler = Path(args.out) if args.out else out_dir / "option-a-compiler"
    steps = []

    def step(name, proc):
        ok = proc.returncode == 0
        steps.append({"name": name, "ok": ok, "stderr": (proc.stderr or "").strip()[-400:]})
        if not ok:
            print("FAIL %s: %s" % (name, (proc.stderr or proc.stdout).strip()[-700:]), file=sys.stderr)
        return ok

    if not THEMIS_LOWER.is_file() or not THEMIS_BUILD.is_file():
        print("FAIL missing stage0 seed binaries under compiler/target/release", file=sys.stderr)
        return 1
    if not SOURCE.is_file():
        print("FAIL missing Option A compiler source: %s" % SOURCE, file=sys.stderr)
        return 1

    source = SOURCE.read_text(encoding="utf-8")
    if not source.startswith(SOURCE_HEADER):
        print("FAIL unexpected Option A compiler module header", file=sys.stderr)
        return 1
    if not source.rstrip().endswith("end"):
        print("FAIL Option A compiler source does not end with end", file=sys.stderr)
        return 1
    # Bindings validate against the closed ABI's stdlib module id; the module id
    # is rewritten only for this seed build (the checked-in source keeps its
    # own id, which the Option A codegen ignores).
    seed_source = source.replace(SOURCE_HEADER, SEED_HEADER, 1)
    seed_source_path = out_dir / "option_a_compiler.seed.themis"
    seed_source_path.write_text(seed_source, encoding="utf-8")

    lowered = out_dir / "option_a_compiler.lowered.tir.json"
    proc = run([THEMIS_LOWER, "--json", seed_source_path], timeout=300)
    if not step("oa_lower", proc):
        return 1
    lowered.write_text(proc.stdout, encoding="utf-8")
    doc = json.loads(proc.stdout)
    doc["module"]["metadata"]["recursion_budget"]["limit"] = BOOTSTRAP_BUDGET
    for entry in doc["module"].get("runtime_checks", []):
        if entry.get("check_kind") == "resource_quota":
            entry["condition"] = "call depth stays at or below %d nested frames" % BOOTSTRAP_BUDGET
    boot = out_dir / "option_a_compiler.bootstrap.tir.json"
    boot.write_text(json.dumps(doc, sort_keys=True, separators=(",", ":")), encoding="utf-8")

    oa_obj = out_dir / "option_a_compiler.o"
    if not step("oa_object", run([THEMIS_BUILD, "--lib", "--tir", boot, "--source-root", out_dir,
                                  "--host-bindings", BINDINGS, "-o", oa_obj], timeout=900)):
        return 1
    entry_obj = out_dir / "driver_entry.o"
    seed_asm_obj = out_dir / "seed_runtime.o"
    seed_c_obj = out_dir / "seed_runtime_c.o"
    if not step("entry_asm", run([CLANG, "-target", TARGET, "-c", ENTRY_ASM, "-o", entry_obj])):
        return 1
    if not step("seed_runtime_asm", run([CLANG, "-target", TARGET, "-c", SEED_ASM, "-o", seed_asm_obj])):
        return 1
    if not step("seed_runtime_c", run([CLANG, "-target", TARGET, "-O2", "-c", SEED_C, "-o", seed_c_obj])):
        return 1
    if not step("seed_link", run([CLANG, "-target", TARGET, entry_obj, seed_asm_obj, seed_c_obj, oa_obj, "-o", compiler])):
        return 1
    compiler.chmod(0o755)

    summary = {
        "schema": "themis.option_a_compiler_build.v1",
        "ok": True,
        "compiler": str(compiler),
        "compiler_bytes": compiler.stat().st_size,
        "compiler_sha256": sha256_file(compiler),
        "driver_symbol": DRIVER_SYMBOL,
        "source_sha256": sha256_file(SOURCE),
        "source_bytes": SOURCE.stat().st_size,
        "seed_bindings_sha256": sha256_file(BINDINGS),
        "entry_asm_sha256": sha256_file(ENTRY_ASM),
        "seed_runtime_asm_sha256": sha256_file(SEED_ASM),
        "seed_runtime_c_sha256": sha256_file(SEED_C),
        "bootstrap_recursion_budget": BOOTSTRAP_BUDGET,
        "seed_dependencies": [
            "stage0 themis-lower (seed lowering)",
            "stage0 themis-build (seed LLVM object build)",
            "/usr/bin/clang (assemble/link the C0' seed executable)",
            "ld64/linker and libSystem for the C0' seed executable",
            "closed-ABI host symbols themis_rt_process_arg_count/process_args/fs_read/fs_write implemented in seed_runtime.c + seed_runtime.s for seed I/O",
        ],
        "target_dependencies": [
            "C0' emits Tier A0 targets: dyld + LC_MAIN + in-process ad-hoc signature, no LC_LOAD_DYLIB, no undefined symbols",
        ],
        "limits": [
            "C0' is a stage0/clang-built seed executable, linked with libSystem; it is not a Tier A0 artifact and its chain audit is non-gating",
            "C0' is the allowed seed only to produce C1; C1/C2/C3 are the self-contained S36 candidate artifacts (C1 = C2 = C3 = 4,767,744 B, SHA-256 047d5ee5eb3fa736f88f253b0b5cd4178ccce2903262bbffd65f43e8fd800a02; real option-a full chain PASS, evidence option-a-candidate-chain, release_evidence=false). S36 source S is 142,676 B / 2,461 lines / 280 functions, SHA-256 872578d4b54e40c48762ce70e217f906b542af4b16ccab6239ba74066c9bcb6e; the stage0-built C0' is 1,429,024 B, SHA-256 f7f8eb23944d6679fa4e106943deb85ed06e3485ecf9cbfe902d5e065ef5149a; C1 = C2 = C3 were reproduced by the guarded S36 evidence run (tests/selfcontained/OPTION-A-S36-GUARDED-RESULTS.json)",
            "C1 is an Option A subset compiler only: not the full Themis V1 language or toolchain; S36 keeps the S35 tiers and geometry (S33a/S33b/S34 280/512/640 plus S35's 641..900 tier; S36 adds no tier): emit_image_wide derives text_size=round_up_64KiB(1024+code_size+65536), pages=text_size/4096, cdlen=99+pages*32, sblen=20+cdlen, sig_size=round_up_16KiB(sblen), so the 280 tier reproduces __TEXT 4,718,592 / 1,152 pages / CD 36,963 / SB 36,983 / sig 49,152 / target 4,767,744, the 281..512 tier (maxf 512, hbase 8,388,624, stride 16 KiB) emits 8,601,600 B targets, the 513..640 tier (maxf 640, hbase 16 + 640*16384 = 10,485,776, stride 16 KiB) emits 10,715,136 B targets (__TEXT 10,616,832 / 2,592 pages / CD 83,043 / SB 83,063 / sig 98,304) and the 641..900 tier (maxf 900, hbase 16 + 900*16384 = 14,745,616, stride 16 KiB) emits 15,007,744 B targets (__TEXT 14,876,672 / 3,632 pages / CD 116,323 / SB 116,343 / sig 131,072 / __text 14,747,664 / __LINKEDIT vmaddr 4,309,843,968 / fileoff 14,876,672); >900 functions fail closed (exit 1, no artifact; checked at 901 as a count-guard check, ~32 KB RSS). Narrow/big mode, widestride (ext and count > 250), S32's 12-register user ABI (x0-x11; >12 parameters/arguments fail closed) and S31's u{HEX} escapes are unchanged. The g_fn_finish reserve assignment is unchanged: 4 GiB only for the 280-tier target (helper 4,587,536: C1/C2/C3); 512/640/900-tier targets keep 2 GiB. S34's SHA-256 rewrite is unchanged (8 rounds per sha_block_step call, direct sliding-window message schedule, scalar a..h state, one sha_ring record per 8 rounds and one sha_state per block: 811,200 -> 70,720 B per 4 KiB page, 11.47x); every <=640 target pin and narrow/big fixture is unchanged (S33a 300..512, S33b 513..640, S34 280/512/640, S31/S32 fixtures). S35's g_find_text is batched 8 starting positions per call so the record-less full-source hasrec scan is stack-safe (the tier-only first attempt crashed at 700 functions with a stack guard SIGSEGV: 37,689 B source, ~37.7K one-position frames > 8 MiB stack; 641's 34,562 B just fit; 641 pin 88b71f8b... is reproduced by the fixed C1). S36 adds generic stack fixes: whole-source hasrt/hasrec/ext flags are line-based via g_find_line (replacing dead sha_next_w), and g_emit_chunk advances to the next header with the small-frame g_emit_next_hdr (replacing dead g_emit_fn_at) so it recurses per header instead of per skipped line; dead g_emit_functions/g_emit_fn_line are stubs; S stays at 280 functions and all existing target pins are byte-identical. S36 assembles the rich selfhost/compiler.themis (unmodified; plus a generated 4-function themis_main wrapper before the final module end -> 406,594 B / 864 functions, sha eb2f8f32...) and C1 compiles it at 3072 MiB: exit 0, 15,007,744 B target sha 067db319..., 25.907 s, peak RSS 1,351,106,560 B; Tier A0 audit and clean-env check_program smoke pass (73 B ok JSON / 548 B TYP-RETURN-MISMATCH JSON). compile_program TIR production is NOT claimed: the rich rt_output_* sinks are still ret 0 stubs; real four-stream output/CLI, export table/dispatch ABI, full V1/imports/stdlib and a self-contained TIR backend remain; C0' emits Tier A0 targets with no LC_LOAD_DYLIB and no undefined symbols",
            "Seed allocator and wide reserve kept from S34/S33b: C0' (stage0 seed only) _themis_rt_alloc bump-allocates from one lazily-mapped 4 GiB anonymous reserve (16-byte alignment; page-rounded per-allocation mmap fallback if exhausted), not a fresh 4 KiB mmap per allocation (the old allocator gave C0' a 38.8 GB footprint and a 2.6-3.5 GB resident peak at S compile). C0'->C1 is now ~0.26 GB. The 4 GiB wide bump reserve stays on the 280-tier C1/C2/C3 (which compile the larger tiers) and 512/640/900-tier targets keep 2 GiB, so all S33a/S33b/S34 target pins are unaffected. S35 C0'->C1: 259,391,488 B / 3.715 s (footprint 258,146,784 B; S34 254,328,832 B / 4.010 s); C1->C2 358,531,072 B / 2.537 s; C2->C3 385,679,360 B / 2.612 s; chain 25.84 s (S34 34.04 s)",
            "S36 guarded RSS and memory protocol: C0'->C1 3072 MiB exit 0 258,146,304-261,193,728 B / 3.74-3.78 s; C1->C2 345,866,240-349,306,880 B / 2.68-2.69 s; C2->C3 346,456,064-374,685,696 B / 2.69-2.73 s; C1 = C2 = C3 047d5ee5...; Tier A0 audits of C1/C2/C3 ok; rich compile 3072 MiB exit 0 1,351,106,560 B / 25.907 s -> 15,007,744 B sha 067db319...; host free 65->65%, swap 1494.06 MB unchanged, load1 3.21->3.19; chain PASS 24.64-26.66 s; revalidation S31 34/34, S32 16/16, S33a 8/8, S33b 9/9, S34 6/6, S35 8/8 with existing target pins byte-identical; generic-fix probes scan_end/lines_end/scan_top pass (run_option_a_s36_test.py, OPTION-A-S36-GENERIC-FIX-RESULTS.json); negative 901 exit 1. First rich attempt with the S35 C1 crashed child signal 11 at 1.092 s / 67,764,224 B (whole-source g_find_text scan then g_emit_chunk skip walk), isolated and fixed generically as above",
            "S35 guarded RSS and memory protocol (serial, one heavy compile at a time; preflight memory_pressure free%>=55, swap used<=2000 MB, load1<=4.0, available>=limit+max(512 MiB, limit/4); themis-run --memory-preflight refuse; stop on SIGKILL/SIGSEGV, watchdog/cap kill, wrapper refusal (exit 73), free%<35, swap used>2400 MB): C0'->C1 at 3072 MiB exit 0 259,391,488 B / 3.715 s (free 65->65%, swap 1510.06 MB unchanged, watchdog not triggered); C1->C2 3072 MiB exit 0 358,531,072 B / 2.537 s; C2->C3 3072 MiB exit 0 385,679,360 B / 2.612 s; Tier A0 audits of C1/C2/C3 ok (0 source findings, codesign pass, tamper -9, 280-tier geometry); probes 641/700/800/860/900 compiled twice each by C1 under 2048 MiB: all targets 15,007,744 B, pins 88b71f8b.../81cdd893.../efa176fb.../39f5c580.../6a1383ed..., first/second RSS 1,001,488,384/991,641,600, 1,008,517,120/1,038,385,152, 1,102,856,192/1,106,018,304, 1,142,325,248/1,147,944,960, 1,142,833,152/1,176,354,816 B, walls 7.278/7.400, 8.588/8.834, 10.895/10.753, 12.023/12.184, 13.119/13.002 s; peak 1,176,354,816 B = 53.22% of the 2048 MiB cap, inside the 2 GiB target reserve; all Tier A0 audit clean (900-tier geometry verified) and standalone exit 42 stdout s33; negative 901 exit 1 at 32,768 B RSS / 0.023-0.031 s. S32 runner 16/16, S31 runner 34/34, S33 runner revalidation 8/8 (300..512 pins unchanged), S33b runner revalidation 9/9 (513..640 pins unchanged), S34 runner revalidation 6/6 (280/512/640 pins unchanged), each negative 901 exit 1; host free 64-65%, swap 1510.06 MB unchanged, load1 2.4-3.6",
            "release_evidence is false: S36 is a candidate/experimental slice (continuing S35; the rich target compiles and its check_program runs, but compile_program TIR production is not claimed); the 641..900 tier is implemented and probed (641/700/800/860/900: all 15,007,744 B, peak 1,176,354,816 B under the 2048 MiB cap; negative 901 exits 1, no artifact). C0' is never used for >640 probes. The 900 probe result matches S34's ~1.0-1.25 GB estimate, so the watchdog ceiling and host policy were not raised and g_pages O(n^2) hash accumulation / emit_image_wide copies were not reduced. The rich selfhost/compiler.themis (860 fn declarations) is NOT compiled; next slices are entry/export ABI, output sink (rt_output_append_raw), per-function slot and unsupported-construct work, then a guarded compile attempt. S35 external/third-party sign-off (R7) and clean-VM/hidden-dependency closure (R8) remain pending; default hardware policy is 85% but actual usage must stay far lower",
        ],
        "steps": steps,
    }
    (out_dir / "build.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("option A compiler (C0' seed): ok compiler=%s bytes=%d sha256=%s" % (
        compiler, summary["compiler_bytes"], summary["compiler_sha256"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
