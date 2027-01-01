#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Self-hosted compiler bootstrap for the SB-0.1 subset.
#
# Builds and runs the Themis-authored compiler in selfhost/compiler.themis
# through stage0 (existing Rust themis-lower/themis-build), stage1, stage2 and
# stage3, and reports whether the stage1/stage2/stage3 equations hold.
#
# This script mirrors tests/selfhost/run_selfhost_suite.py (which also runs the
# corpus, canonical TIR checks and negative test). It is intentionally explicit
# so every step can be inspected and reproduced:
#
#   stage0  themis-lower --json selfhost/compiler.themis      (Rust seed)
#           themis-build --lib --tir <tir> -o stage1.o        (Rust backend, host bindings)
#   stage1  ./stage1 selfhost/compiler.themis -> stage1_out.tir.json
#   stage2  themis-build --lib --tir <patched stage1_out> -o stage2.o
#   stage3  themis-build --lib --tir <patched stage2_out> -o stage3.o
#           stage2 selfhost/compiler.themis -> stage2_out.tir.json
#
# The compiler's own TIR metadata recursion budget is raised from the default
# 1024 frames to BOOTSTRAP_RECURSION_BUDGET because the compiler is a recursive
# descent compiler over an 80,583-byte module and exceeds 1024 nested calls when it
# compiles itself. This is a declared resource-budget metadata setting of the
# bootstrap build only; programs emitted by the compiler keep the default 1024.
# See docs/design/selfhost-bootstrap.md.
#
# Requires macOS arm64 with the pinned clang, Rust (for the host runtime
# static library) and the stage0 release binaries under compiler/target/release.
# Usage: scripts/selfhost-bootstrap.sh [output-dir]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
OUT="${1:-$(mktemp -d "${TMPDIR:-/tmp}/themis-selfhost-bootstrap.XXXXXX")}"
mkdir -p "$OUT"
LIMIT="${BOOTSTRAP_RECURSION_BUDGET:-4000000}"
CLANG="/usr/bin/clang"
TARGET="arm64-apple-macosx14.0.0"
RUSTC="${RUSTC:-$HOME/.cargo/bin/rustc}"
if [ ! -x "$RUSTC" ]; then RUSTC="rustc"; fi
THEMIS_LOWER="${THEMIS_LOWER:-compiler/target/release/themis-lower}"
THEMIS_BUILD="${THEMIS_BUILD:-compiler/target/release/themis-build}"
TIR_CHECK="${TIR_CHECK:-compiler/target/release/tir-check}"

echo "selfhost-bootstrap: output directory $OUT"
echo "selfhost-bootstrap: stage0 seed $THEMIS_LOWER / $THEMIS_BUILD"

# Host runtime static library (needed only for the C launcher's framework links
# and the generated code's host runtime symbols). Production archive policy:
# opt-level=2 with one codegen unit (deterministic for the fixed archive
# basename; see docs/design/runtime-performance-plan.md and the compiler
# build.rs, which uses the same flags and embeds the archive in themis-build).
"$RUSTC" --crate-name themis_host_runtime --edition 2021 --crate-type staticlib \
  -C opt-level=2 -C codegen-units=1 -o "$OUT/libthemis_host_runtime.a" "$ROOT/compiler/crates/host-runtime/src/lib.rs"

patch_budget() {
  python3 - "$1" "$2" "$LIMIT" <<'PY'
import json, sys
src, dst, limit = sys.argv[1], sys.argv[2], int(sys.argv[3])
doc = json.load(open(src))
doc["module"]["metadata"]["recursion_budget"]["limit"] = limit
for entry in doc["module"].get("runtime_checks", []):
    if entry.get("check_kind") == "resource_quota":
        entry["condition"] = "call depth stays at or below %d nested frames" % limit
open(dst, "w").write(json.dumps(doc, sort_keys=True, separators=(",", ":")))
PY
}

link_stage() {
  "$CLANG" -target "$TARGET" -O0 "$ROOT/selfhost/launcher.c" "$1" "$OUT/libthemis_host_runtime.a" \
    -framework Security -framework CoreFoundation -o "$2"
}

# ---- stage1: stage0 lowers the selfhost source, backend builds it ----------
"$THEMIS_LOWER" --json selfhost/compiler.themis > "$OUT/stage1_lowered.tir.json"
"$TIR_CHECK" --document "$OUT/stage1_lowered.tir.json" >/dev/null
patch_budget "$OUT/stage1_lowered.tir.json" "$OUT/stage1_boot.tir.json"
"$THEMIS_BUILD" --lib --tir "$OUT/stage1_boot.tir.json" -o "$OUT/stage1.o" --source-root "$ROOT" --host-bindings "$ROOT/std/host-bindings.json" >/dev/null
link_stage "$OUT/stage1.o" "$OUT/stage1"

# ---- stage1 compiles the compiler source (self-compile) --------------------
"$OUT/stage1" selfhost/compiler.themis "$OUT/stage1_out.tir.json"
"$TIR_CHECK" --document "$OUT/stage1_out.tir.json" >/dev/null

# ---- stage2: stage1's TIR (budget declared) built by the stage0 backend ---
patch_budget "$OUT/stage1_out.tir.json" "$OUT/stage2_boot.tir.json"
"$THEMIS_BUILD" --lib --tir "$OUT/stage2_boot.tir.json" -o "$OUT/stage2.o" --source-root "$ROOT" --host-bindings "$ROOT/std/host-bindings.json" >/dev/null
link_stage "$OUT/stage2.o" "$OUT/stage2"

# ---- stage2 compiles the compiler source ----------------------------------
"$OUT/stage2" selfhost/compiler.themis "$OUT/stage2_out.tir.json"
"$TIR_CHECK" --document "$OUT/stage2_out.tir.json" >/dev/null

# ---- stage3 object rebuilt from stage2's TIR -------------------------------
patch_budget "$OUT/stage2_out.tir.json" "$OUT/stage3_boot.tir.json"
"$THEMIS_BUILD" --lib --tir "$OUT/stage3_boot.tir.json" -o "$OUT/stage3.o" --source-root "$ROOT" --host-bindings "$ROOT/std/host-bindings.json" >/dev/null

echo "selfhost-bootstrap: stage1_out bytes=$(wc -c < "$OUT/stage1_out.tir.json" | tr -d ' ') sha256=$(shasum -a 256 "$OUT/stage1_out.tir.json" | awk '{print $1}')"
echo "selfhost-bootstrap: stage2_out bytes=$(wc -c < "$OUT/stage2_out.tir.json" | tr -d ' ') sha256=$(shasum -a 256 "$OUT/stage2_out.tir.json" | awk '{print $1}')"
if ! cmp -s "$OUT/stage1_out.tir.json" "$OUT/stage2_out.tir.json"; then
  echo "selfhost-bootstrap: FAIL stage1 and stage2 TIR differ" >&2
  exit 1
fi
if ! cmp -s "$OUT/stage2.o" "$OUT/stage3.o"; then
  echo "selfhost-bootstrap: FAIL stage2 and stage3 objects differ" >&2
  exit 1
fi
echo "selfhost-bootstrap: PASS stage1 == stage2 TIR (byte-identical) and stage2 == stage3 object (byte-identical)"
