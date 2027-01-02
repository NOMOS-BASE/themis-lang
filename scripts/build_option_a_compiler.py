#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Build the Option A bootstrap seed compiler C0'.

C0' is the stage0-built executable of the Option A compiler source S
(`selfhost/selfcontained/option_a/compiler.themis`). stage0 `themis-lower` /
`themis-build` compile S to a Mach-O object with a custom host-bindings
manifest whose entries map S's raw-pointer runtime stubs to the host runtime
(`seed_runtime.c` implements the closed-ABI argv and fs read/fs write symbols
with correct Darwin error handling; `seed_runtime.s` supplies the
allocator/arena/panic helpers - S34: `_themis_rt_alloc` is a lazy 4 GiB bump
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
            "C0' is the allowed seed only to produce C1; C1/C2/C3 are the self-contained S34 candidate artifacts (C1 = C2 = C3 = 4,767,744 B, SHA-256 ed320c425e4b88449783354825742482f2db1b39d56186cff900c824da76e38e; real option-a full chain PASS, evidence option-a-candidate-chain, release_evidence=false). S34 source S is 140,319 B / 2,436 lines / 280 functions, SHA-256 67584cda4b91ff8588b26306996a4eb684bbe7b9bb0e7429e0cf65324b5d6968; the stage0-built C0' is 1,412,512 B, SHA-256 4db9c7eef748f2e1ea1e9428af23e7283c7da86a2bb6550ef956f1ff9f55cf62; C1 = C2 = C3 were reproduced by the guarded S34 evidence run (tests/selfcontained/OPTION-A-S34-GUARDED-RESULTS.json)",
            "C1 is an Option A subset compiler only: not the full Themis V1 language or toolchain; S34 keeps S33a/S33b wide geometry and tiers: emit_image_wide derives text_size=round_up_64KiB(1024+code_size+65536), pages=text_size/4096, cdlen=99+pages*32, sblen=20+cdlen, sig_size=round_up_16KiB(sblen), so the 280 tier reproduces __TEXT 4,718,592 / 1,152 pages / CD 36,963 / SB 36,983 / sig 49,152 / target 4,767,744, the 281..512 tier (maxf 512, hbase 8,388,624, stride 16 KiB) emits 8,601,600 B targets and the 513..640 tier (maxf 640, hbase 16 + 640*16384 = 10,485,776, stride 16 KiB) emits 10,715,136 B targets (__TEXT 10,616,832 / 2,592 pages / CD 83,043 / SB 83,063 / sig 98,304); >640 functions fail closed (exit 1, no artifact; checked at 641 as a count-guard check, ~32 KB RSS). Narrow/big mode, widestride (ext and count > 250), S32's 12-register user ABI (x0-x11; >12 parameters/arguments fail closed) and S31's u{HEX} escapes are unchanged. S34 rewrites only the SHA-256 functions in S: 8 rounds per sha_block_step call, direct sliding-window message schedule from the incoming ring, scalar a..h state through the 12-parameter ABI, one sha_ring record per 8 rounds and one sha_state per block (811,200 -> 70,720 B per 4 KiB page, 11.47x); SHA-256 outputs and every target pin are unchanged (narrow/big fixtures, S33a 300..512, S33b 513..640, new 280-tier probe a2c4f0b3...). The rich selfhost/compiler.themis is not compiled by C1 (function count 858 > 640, no themis_main/export output path, slot limits/unsupported constructs remain); C0' emits Tier A0 targets with no LC_LOAD_DYLIB and no undefined symbols",
            "S34 seed allocator: C0' (stage0 seed only) _themis_rt_alloc bump-allocates from one lazily-mapped 4 GiB anonymous reserve (16-byte alignment; page-rounded per-allocation mmap fallback if exhausted) instead of a fresh 4 KiB mmap per allocation. On arm64 macOS each old mapping occupied a 16 KiB page, so C0' compiling S (2,362,632 small allocations requesting 230,962,809 B) had a 38.8 GB footprint and a 2.6-3.5 GB resident peak that was the S33b C0'->C1 peak (2,620,833,792 B), not SHA records. S33b's 4 GiB 280-tier wide bump reserve and 2 GiB 512/640-target reserve in g_fn_finish are kept unchanged, so S33a/S33b target pins are unaffected. S34 C0'->C1: 254,328,832 B / 4.010 s, footprint 253,100,512 B (10.30x lower RSS, 2.14x faster), C1 = C2 = C3 ed320c42...; S34 C1->C2 359,038,976 B / 3.105 s; C2->C3 359,186,432 B / 3.133 s; chain 34.04 s (standalone 25.27 s, outer max RSS 385,794,048 B; S33b outer 2,895,396,864 B)",
            "S34 guarded RSS and memory protocol (serial, one heavy compile at a time; preflight memory_pressure free%>=55, swap used<=2000 MB, load1<=4.0, available>=limit+max(512 MiB, limit/4); themis-run --memory-preflight refuse; stop on SIGKILL/SIGSEGV, watchdog/cap kill, wrapper refusal (exit 73), free%<35, swap used>2400 MB): C0'->C1 at 3072 MiB exit 0 254,328,832 B / 4.010 s (free 62->62%, swap 1526.06 MB unchanged, watchdog not triggered); C1->C2 3072 MiB exit 0 359,038,976 B / 3.105 s; C2->C3 3072 MiB exit 0 359,186,432 B / 3.133 s; Tier A0 audits of C1/C2/C3 ok (0 source findings, codesign pass, tamper -9, 280-tier geometry); probes 280/512/640 compiled twice each by C1 under 3072 MiB: targets 4,767,744 / 8,601,600 / 10,715,136 B, first-compile RSS 303,448,064 / 531,742,720 / 761,004,032 B, wall 1.306 / 3.479 / 8.625 s (S33b 640 2,692,481,024 B / 9.229 s; S33b 512 2,142,437,376 B / 3.943 s), all Tier A0 audit clean and standalone exit 42 stdout s33; negative 641 exit 1 at ~32 KB RSS. S32 runner 16/16 (7.52 s, outer max RSS 243,744,768 B), S31 runner 34/34 (6.77 s, 243,548,160 B), S33 runner revalidation 8/8 (300..512 pins unchanged), S33b runner revalidation 9/9 (513..640 pins unchanged); host free 60-62%, swap 1526.06 MB unchanged, load1 2.7-3.7",
            "release_evidence is false: S34 is a memory-only slice; no 641-900 tier is implemented and no >640 target is compiled or run (the only >640 invocation is the 641-function count-guard negative at ~32 KB RSS). After S34 the 900 tier (maxf 900, hbase 14,745,616, target 15,007,744 B, 3,632 pages) is estimated at ~1.0-1.25 GB compile RSS (SHA records ~257 MB + g_pages hash-string concatenation ~211 MB + codegen/emission ~0.6-0.7 GB extrapolated from 640's ~465 MB), which fits the 2 GiB bump reserve of a 641-900 target and a 2048 MiB tested cap; C0'->C1 is ~0.26 GB and C0' is never used for 900-function probes, so no runner watchdog-ceiling change is needed. Next slice: implement tier900 with fail-closed >900 (boundary negative 901), probe 641/700/800/900 twice under 2048 MiB (or 3072 MiB) with the same preflight/stop rules, Tier A0 audits and clean-env runs; if 900 approaches 3072 MiB, reduce g_pages O(n^2) hash accumulation and whole-image copies first. S34 external/third-party sign-off (R7) and clean-VM/hidden-dependency closure (R8) remain pending; default hardware policy is 85% but actual usage must stay far lower",
        ],
        "steps": steps,
    }
    (out_dir / "build.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("option A compiler (C0' seed): ok compiler=%s bytes=%d sha256=%s" % (
        compiler, summary["compiler_bytes"], summary["compiler_sha256"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
