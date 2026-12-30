# Bounded lexer+parser fuzz (VT-05)

Deterministic in-process fuzz harness for `themis-lexer` + `themis-parser`, mutating the C2
goldens of the 96 full + 12 pilot tasks and the 4 C2 samples.

## Run

```
bash tests/grammar/fuzz/fuzz.sh
```

Env overrides: `FUZZ_SEEDS` (default `1337 4242 0`), `FUZZ_SECONDS` (default `120` per seed),
`FUZZ_MAX_INPUTS`, `FUZZ_TIMEOUT` (wall seconds per seed, default 300).

Single seed directly (build first with
`cargo build --release --bin themis-fuzz --manifest-path compiler/Cargo.toml`):

```
./compiler/target/release/themis-fuzz --seed 1337 --seconds 120 --fail-dir tests/grammar/fuzz/failures
```

A clean run prints one summary line:
`themis-fuzz summary seed=.. inputs=.. parsed_ok=.. crashes=.. hangs=.. max_latency_us=.. elapsed_ms=..`.
Exit codes: 0 clean, 3 panic or hang (trigger written under `--fail-dir`), 134 stack-overflow
abort (trigger in `failures/current.bin` + `current.meta`), 2 bad arguments.

## Layout

- `fuzz.sh` — build + corpus manifest sha256 + seeded runs; stops at the first failure.
- `compiler/crates/parser/src/bin/themis_fuzz.rs` — harness (SPDX Apache-2.0).
- `REPORT.md` — dated run record, corpus identity, seeds, results, replay.
- `failures/current.bin` + `current.meta` — rolling copy of the last deep-looking input
  (written before parsing so a stack-overflow abort still leaves the trigger).
- `repro/` — minimized inputs for the stack-overflow crash found in the first run (regression
  evidence; fixed by A6 `MAX_NESTING_DEPTH=128` / `SYN-NESTING-DEPTH`).
- `replay-run1.log`, `replay-run2.log` — first-attempt (pre-fix) crash logs.
- `replay-run3-full.log`, `replay-run4-full.log` — two full post-fix pass logs (3 seeds x 120 s).

## Current state

PASS: two full replays after the A6 depth-guard fix, 3 seeds x 120 s, 505,661 and 491,709 inputs,
crashes=0, hangs=0, max latency 0.201 s. See `REPORT.md`.
