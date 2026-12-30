#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
#
# Bounded VT-05 fuzz replay for themis-lexer + themis-parser.
# Builds the in-process Rust harness and runs it for each fixed seed.
# Stops at the first seed that crashes or hangs (exit 3 on panic/hang from
# the harness, 134 on a stack-overflow abort, 124 on wall timeout).
#
# Env overrides: FUZZ_SEEDS="1337 4242 0", FUZZ_SECONDS=120,
#                FUZZ_MAX_INPUTS unset, FUZZ_TIMEOUT=300 (wall seconds per seed).

set -u

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$PATH"

SEEDS="${FUZZ_SEEDS:-1337 4242 0}"
SECONDS_PER_SEED="${FUZZ_SECONDS:-120}"
WALL_TIMEOUT="${FUZZ_TIMEOUT:-300}"
FAIL_DIR="$ROOT/tests/grammar/fuzz/failures"
BIN="$ROOT/compiler/target/release/themis-fuzz"

echo "== build =="
cargo build --release --quiet --bin themis-fuzz --manifest-path "$ROOT/compiler/Cargo.toml" || exit 2

echo "== corpus sha256 (sha256 of the sorted per-file sha256 manifest) =="
{
  for f in experiments/grammar-v1/tasks/full/T*.json experiments/grammar-v1/tasks/pilot/T*.json experiments/grammar-v1/tools/samples.json; do
    shasum -a 256 "$f"
  done
} | shasum -a 256 | awk '{print "corpus_manifest_sha256=" $1}'

status=0
for seed in $SEEDS; do
  echo "== seed $seed =="
  extra=""
  if [ -n "${FUZZ_MAX_INPUTS:-}" ]; then extra="--max-inputs $FUZZ_MAX_INPUTS"; fi
  if command -v timeout >/dev/null 2>&1; then
    timeout "$WALL_TIMEOUT" "$BIN" --seed "$seed" --seconds "$SECONDS_PER_SEED" $extra --fail-dir "$FAIL_DIR"
  else
    "$BIN" --seed "$seed" --seconds "$SECONDS_PER_SEED" $extra --fail-dir "$FAIL_DIR"
  fi
  rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "seed $seed FAILED rc=$rc"
    if [ -f "$FAIL_DIR/current.meta" ]; then cat "$FAIL_DIR/current.meta"; fi
    if [ -f "$FAIL_DIR/current.bin" ]; then echo "trigger saved: $FAIL_DIR/current.bin"; fi
    status="$rc"
    break
  fi
done

if [ "$status" -ne 0 ]; then
  echo "RESULT: FAIL (rc=$status)"
  exit "$status"
fi
echo "RESULT: PASS (all seeds, crashes=0 hangs=0)"
