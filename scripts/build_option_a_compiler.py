#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Build the Option A bootstrap seed compiler C0'.

C0' is the stage0-built executable of the Option A compiler source S
(`selfhost/selfcontained/option_a/compiler.themis`). stage0 `themis-lower` /
`themis-build` compile S to a Mach-O object with a custom host-bindings
manifest whose entries map S's raw-pointer runtime stubs to the host runtime
(`seed_runtime.c` implements the closed-ABI argv and fs read/fs write symbols
with correct Darwin error handling; `seed_runtime.s` supplies only the
allocator/arena/panic helpers; `seed_bindings.json` maps S's runtime stubs to
those closed ABI host symbols). `driver_entry.s` supplies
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
            "C0' is the allowed seed only to produce C1; C1/C2/C3 are the self-contained S33a candidate artifacts (C1 = C2 = C3 = 4,767,744 B, SHA-256 0fecf397ca77b943ff9507dd12bdbed8f4428c1ab40d3e9c61e897e28961cc7e; real option-a full chain PASS, evidence option-a-candidate-chain, release_evidence=false)",
            "C1 is an Option A subset compiler only: not the full Themis V1 language or toolchain; S33a derives wide-image geometry from code_size (text_size=round_up_64KiB(1024+code_size+65536); pages=text_size/4096; cdlen=99+pages*32; sblen=20+cdlen; sig_size=round_up_16KiB(sblen)) so the 280 tier reproduces __TEXT 4,718,592 / 1,152 pages / CD 36,963 / SB 36,983 / sig 49,152 and target 4,767,744, while a 281..512-function wide tier (maxf 512, hbase 8,388,624, stride 16 KiB) emits 8,601,600 B targets; >512 functions fail closed (exit 1, no artifact). Narrow/big mode and widestride (ext and count > 250) are unchanged; S32's 12-register user ABI (x0-x11; >12 parameters/arguments fail closed) and S31's spec-conformant u{HEX} escapes remain; existing narrow/big fixture pins are byte-identical; the rich selfhost/compiler.themis is not compiled by C1 (function count >512, no themis_main/export output path, slot limits/unsupported constructs remain S33b+); C0' emits Tier A0 targets with no LC_LOAD_DYLIB and no undefined symbols",
            "S33a guarded RSS and memory protocol (serial, preflight free%>=50, swap used<=2.2 GB, load1<=6; stop on SIGKILL/SIGSEGV, watchdog/cap kill, free%<35, swap used>2.4 GB): C0'->C1 cap 2560 MiB exit 0, observed peaks 1,847,853,056 B/8.46 s (validation build) and 2,701,344,768 B/7.77 s (guarded evidence run; ~16.2 MiB above nominal cap without a watchdog kill, same class as S30's 2.755 GB peak; flagged near/above-cap, no further heavy runs); C1->C2 cap 3072 MiB exit 0 1,222,148,096 B/3.256 s; C2->C3 cap 3072 MiB exit 0 1,235,189,760 B/3.256 s; swap unchanged at 1550.06 MB; probes 300/400/450/500/512 compiled by C1 under 3072 MiB: 8,601,600 B deterministic, RSS 2.014-2.150 GB, 2.25-3.89 s; 513/600 negatives exit 1 at 32 KB RSS; the real chain internally recompiles unguarded (outer 3,067,166,720 B max RSS across the guarded script; attribution not captured); wide bump heap reserves 2 GB and falls back to mmap pages on exhaustion, exiting 1 cleanly if the fallback mmap fails",
            "release_evidence is false: S33a is a geometry/tier slice only; the 513-900 tier (~15 MB) is not implemented and S33's 513+ SIGKILL/SIGSEGV crashes remain unresolved (do not re-probe); memory headroom is required before the 900 tier; S33a external/third-party sign-off (R7) and clean-VM/hidden-dependency closure (R8) remain pending; default hardware policy is 85% but actual usage must stay far lower",
        ],
        "steps": steps,
    }
    (out_dir / "build.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("option A compiler (C0' seed): ok compiler=%s bytes=%d sha256=%s" % (
        compiler, summary["compiler_bytes"], summary["compiler_sha256"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
