#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Build the Themis-owned bootstrap Mach-O driver executable.

The driver is Themis source: `selfhost/backend/macho_emit.themis` (the emitter)
plus `selfhost/backend/driver_fragment.themis` (argv/file I/O loop). It is built
with the stage0 bootstrap seed (`themis-lower`, `themis-build`) using a custom
bootstrap host-bindings manifest whose four entries map the driver's I/O
functions to syscall-only runtime symbols implemented in
`selfhost/backend/driver_runtime.s`. The driver object's own allocator calls
(`_themis_rt_alloc`, arena create/destroy, panic) are provided by that same
runtime; no Rust host runtime archive is linked.

The tiny assembly entry `selfhost/backend/driver_entry.s` supplies the C
`_main(argc, argv)` hook expected by macOS's linker. The bootstrap driver
executable is a build-time tool: ld64 links libSystem into it by policy, but
the driver performs all allocation and file I/O through the syscall-only
runtime symbols. Generated target executables do not link or use libSystem,
the host runtime, the C harness, or this driver.

This is a bootstrap seed build, not C1/C2/C3 and not a clean-environment
self-contained compiler claim.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BACKEND = ROOT / "selfhost" / "backend"
EMITTER = BACKEND / "macho_emit.themis"
FRONTEND = ROOT / "selfhost" / "selfcontained" / "frontend.themis"
FRAGMENT = BACKEND / "driver_fragment.themis"
BINDINGS = BACKEND / "driver_bindings.json"
ENTRY_ASM = BACKEND / "driver_entry.s"
RUNTIME_ASM = BACKEND / "driver_runtime.s"
THEMIS_LOWER = ROOT / "compiler" / "target" / "release" / "themis-lower"
THEMIS_BUILD = ROOT / "compiler" / "target" / "release" / "themis-build"
CLANG = "/usr/bin/clang"
TARGET = "arm64-apple-macosx14.0.0"
BOOTSTRAP_BUDGET = 4_000_000
DRIVER_SYMBOL = "_themis_std_x2eos_x2eprocess__driver_x5fmain"


def run(cmd, timeout=600):
    return subprocess.run([str(c) for c in cmd], cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description="Build the Themis-owned bootstrap Mach-O driver")
    parser.add_argument("--out-dir", default="/tmp/themis-backend-driver", help="bootstrap build directory (not committed)")
    parser.add_argument("--out", help="driver executable path (default: <out-dir>/themis-driver)")
    parser.add_argument("--keep", action="store_true", help="keep intermediate build files (always kept in out-dir)")
    args = parser.parse_args()

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    driver = Path(args.out) if args.out else out_dir / "themis-driver"
    steps: list[dict] = []

    def step(name, proc):
        ok = proc.returncode == 0
        steps.append({"name": name, "ok": ok, "stderr": (proc.stderr or "").strip()[-400:]})
        if not ok:
            print("FAIL %s: %s" % (name, (proc.stderr or proc.stdout).strip()[-600:]), file=sys.stderr)
        return ok

    if not THEMIS_LOWER.is_file() or not THEMIS_BUILD.is_file():
        print("FAIL missing stage0 seed binaries under compiler/target/release", file=sys.stderr)
        return 1

    # Combine emitter + driver fragment into one bootstrap module. The module
    # id is one of the closed ABI's stdlib ids so the custom bootstrap host
    # bindings manifest passes stage0 validation; the mapping is only used for
    # this seed build and is documented in driver_bindings.json.
    source = EMITTER.read_text(encoding="utf-8")
    header = 'module selfhost_backend_macho id "selfhost.backend.macho"'
    if not source.startswith(header):
        print("FAIL unexpected emitter module header", file=sys.stderr)
        return 1
    source = source.replace(header, 'module std_os_process id "std.os.process"', 1)
    if not source.rstrip().endswith("end"):
        print("FAIL emitter source does not end with end", file=sys.stderr)
        return 1
    frontend_text = FRONTEND.read_text(encoding="utf-8") if FRONTEND.is_file() else ""
    combined = source.rstrip()[:-3].rstrip() + "\n" + frontend_text + FRAGMENT.read_text(encoding="utf-8") + "end\n"
    combined_path = out_dir / "driver_combined.themis"
    combined_path.write_text(combined, encoding="utf-8")

    lowered = out_dir / "driver_combined.lowered.tir.json"
    proc = run([THEMIS_LOWER, "--json", combined_path], timeout=300)
    if not step("driver_lower", proc):
        return 1
    lowered.write_text(proc.stdout, encoding="utf-8")
    doc = json.loads(proc.stdout)
    doc["module"]["metadata"]["recursion_budget"]["limit"] = BOOTSTRAP_BUDGET
    for entry in doc["module"].get("runtime_checks", []):
        if entry.get("check_kind") == "resource_quota":
            entry["condition"] = "call depth stays at or below %d nested frames" % BOOTSTRAP_BUDGET
    boot = out_dir / "driver_combined.bootstrap.tir.json"
    boot.write_text(json.dumps(doc, sort_keys=True, separators=(",", ":")), encoding="utf-8")

    driver_obj = out_dir / "driver.o"
    if not step("driver_object", run([THEMIS_BUILD, "--lib", "--tir", boot, "--source-root", out_dir,
                                       "--host-bindings", BINDINGS, "-o", driver_obj], timeout=600)):
        return 1

    entry_obj = out_dir / "driver_entry.o"
    runtime_obj = out_dir / "driver_runtime.o"
    if not step("driver_entry_asm", run([CLANG, "-target", TARGET, "-c", ENTRY_ASM, "-o", entry_obj])):
        return 1
    if not step("driver_runtime_asm", run([CLANG, "-target", TARGET, "-c", RUNTIME_ASM, "-o", runtime_obj])):
        return 1

    if not step("driver_link", run([CLANG, "-target", TARGET, entry_obj, runtime_obj, driver_obj, "-o", driver])):
        return 1
    driver.chmod(0o755)

    summary = {
        "schema": "themis.backend_driver_build.v1",
        "ok": True,
        "driver": str(driver),
        "driver_bytes": driver.stat().st_size,
        "driver_sha256": sha256_file(driver),
        "driver_symbol": DRIVER_SYMBOL,
        "emitter_sha256": sha256_file(EMITTER),
        "driver_fragment_sha256": sha256_file(FRAGMENT),
        "source_frontend_sha256": sha256_file(FRONTEND) if FRONTEND.is_file() else None,
        "driver_bindings_sha256": sha256_file(BINDINGS),
        "driver_entry_sha256": sha256_file(ENTRY_ASM),
        "driver_runtime_sha256": sha256_file(RUNTIME_ASM),
        "bootstrap_recursion_budget": BOOTSTRAP_BUDGET,
        "generator_dependencies": [
            "stage0 themis-lower (seed lowering)",
            "stage0 themis-build (seed LLVM object build)",
            "/usr/bin/clang (assemble entry/runtime and link the bootstrap driver)",
            "ld64/linker and libSystem link policy for the bootstrap driver tool",
        ],
        "target_dependencies": [
            "Darwin kernel syscalls (write/exit/mmap/read/open/close) and /usr/lib/dyld",
            "compiler-emitted ad-hoc signature; no LC_LOAD_DYLIB, host runtime, C harness or libSystem in target",
        ],
        "limits": [
            "bootstrap driver tool is linked with libSystem by ld64 policy and is not a Tier A0 target artifact",
            "driver reads up to 1 MiB TIR into a Themis-allocated buffer (drv_pow2_text(20))",
            "driver still uses stage0 themis-build/clang; no C1/C2/C3 fixed point or clean-env compile path",
        ],
        "steps": steps,
    }
    (out_dir / "build.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("backend driver: ok driver=%s bytes=%d sha256=%s" % (driver, summary["driver_bytes"], summary["driver_sha256"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
