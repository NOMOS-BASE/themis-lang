# VT-05 bounded lexer+parser fuzz — REPORT

Date: 2026-12-30 (Asia/Ho_Chi_Minh, run 3: 15:51-15:57, run 4: 15:57-16:03)
Status: **PASS — bounded run complete, crashes=0, hangs=0.**
History: first attempt (15:35) found a real stack-overflow crash on deep expression nesting and was
blocked; parser owner fixed it in A6 (`t_e83c4cd2`, `MAX_NESTING_DEPTH=128`, `SYN-NESTING-DEPTH`);
the minimized repro now returns a diagnostic with exit 0 (verified again below) and the full bound
was rerun twice.

## Harness choice

Rust binary `compiler/crates/parser/src/bin/themis_fuzz.rs` (built as `themis-fuzz`, SPDX Apache-2.0),
driven by `tests/grammar/fuzz/fuzz.sh`. It loads the corpus once, generates mutations with a
fixed SplitMix64 seed and parses every input **in-process** (`themis_parser::parse_module`, which
calls `themis_lexer::lex`), with no per-input process spawn. Per input: parse on a worker thread
(32 MiB stack), `catch_unwind` for panics, and `mpsc::recv_timeout(1 s)` to count a 1 s hang.
A stack-overflow abort cannot be caught in-process, so inputs that look deep (`len > 16384` or
`>512 `(`) are written to `failures/current.bin` + `current.meta` before parsing.

Rust was chosen over a python subprocess driver so 500k+ inputs run in 2 minutes of wall clock
(thread spawn per input, no exec); the 32 MiB worker stack also detects recursion regressions
earlier than the 8 MiB CLI main thread.

## Corpus identity

- 96 full tasks (`experiments/grammar-v1/tasks/full/T*.json`) → 120 C2 modules
- 12 pilot tasks (`experiments/grammar-v1/tasks/pilot/T*.json`) → 15 C2 modules
- 4 C2 samples (`experiments/grammar-v1/tools/samples.json`)
- **139 modules, 456,190 bytes**
- `corpus_manifest_sha256=7f02fa46ed1754a5be5d09cf0ffa9dd813ea258dd2a6d265ee25f767d1d5e4ba`
  (sha256 over the sorted `shasum -a 256` lines of those 109 files; printed by `fuzz.sh`)

Mutation modes (harness `mutate`, 16 modes picked uniformly per input): byte bit-flip, byte
insert, byte delete, punctuation outside allowlist (`; \ ` # @ $ ~ %`), UTF-8 emoji, invalid
UTF-8 (`0xFF`, `0x80`, `0xC3 0x28`, `0xED 0xA0 0x80`), truncate, duplicate lines, long identifier
(>10k chars), deep nesting (10k `(` / `if true then ` / `do\n`), empty, random bytes (≤4 KiB),
byte swap, byte repeat, control bytes (`0x00`, `0x01`, `0x7f`), and 2-7 round multi-mutation.
Every seed also runs a deterministic prelude: the 139 raw corpus modules plus one of each special
case (empty, long-ident 10,001, deep `do`×10k, deep `(`×10k, invalid UTF-8, emoji, random 1 KiB).

## Seeds and duration (actual)

Seeds: `1337`, `4242`, `0` deterministically (`FUZZ_SECONDS=120` per seed, `FUZZ_TIMEOUT=300` wall cap).
Two full replays were run after the fix:

| seed | run 3 inputs | run 3 max latency | run 4 inputs | run 4 max latency |
|------|--------------|-------------------|--------------|-------------------|
| 1337 | 176,328 | 146,127 µs (0.146 s) | 161,179 | 104,380 µs (0.104 s) |
| 4242 | 152,987 | 130,034 µs (0.130 s) | 195,035 | 77,325 µs (0.077 s) |
| 0    | 176,346 | **200,651 µs (0.201 s)** | 135,495 | 124,848 µs (0.125 s) |
| total | **505,661** | 0.201 s | **491,709** | 0.125 s |

- Per-seed wall: 120,000-120,003 ms each (120 s bound met on all 3 seeds, both runs); whole
  `fuzz.sh` replay real time 6m04s (run 3: 6m4.466s, run 4: 6m4.963s).
- Inputs per replay ≈ 492k-506k, well over the ≥100k bound, and ≥163k per seed.
- Latency measured in-process per input on the parse thread (max_latency_us in the summary).

## Results

- inputs: 505,661 (run 3) + 491,709 (run 4) = **997,370**
- **crashes=0** (no panic, no stack-overflow abort, no non-zero exit; `RESULT: PASS` rc=0)
- **hangs=0** (no input exceeded the 1 s per-input timeout)
- parsed_ok: run 3 23,244 / 20,095 / 23,033; run 4 21,250 / 25,620 / 17,755
- max latency: **200,651 µs (0.201 s)** run 3 seed 0; 124,848 µs run 4
- memory: not measured as RSS; each parse runs on a fixed 32 MiB stack thread, and the deepest
  input class (10k nesting) now terminates with a diagnostic instead of recursing past depth 128.

## First-attempt crash — now FIXED (kept as regression evidence)

- Trigger from fuzz: `repro/fuzz-mode9-trigger.bin` (12,691 bytes: 10,000 `(` inserted into
  `T2-W4.json` C2 golden). Minimized: `repro/minimal-nesting-996-crash.themis` (1,088 bytes),
  boundary input `repro/minimal-nesting-995-pass.themis`.
- Old behaviour: `themis-parse` exit 134 (SIGABRT stack overflow), recursion with no depth guard at
  `parser.rs` `parse_expr` → `parse_atom` → `parse_paren_or_tuple`.
- After A6 fix (`MAX_NESTING_DEPTH=128`, `SYN-NESTING-DEPTH`), re-verified 2026-12-30:
  - `repro/minimal-nesting-996-crash.themis` → exit **0**, diagnostic
    `main: line 3:129: expected nesting depth at most 128, found nesting depth 129 at (`
  - `repro/minimal-nesting-995-pass.themis` → exit 0, same nesting-depth diagnostic (fail-fast at 129).
- Boundary re-check (QA independent, outside the diff): synthesized modules with 127/128/129/996/10000
  nested `(` → exit 0 in all cases; 128 opens pass the guard and fail only on ordinary
  `SYN-EXPECTED-EXPR` (no expression inside), 129 emits `SYN-NESTING-DEPTH`. Also verified exit 0
  with diagnostics for deep `do`×10k, deep `if true then `×10k, 20k-char identifier, invalid UTF-8,
  emoji, `; \ ` # @ $ ~ %`, empty input, and 4 KiB random bytes.

## Replay

```
bash tests/grammar/fuzz/fuzz.sh
# overrides: FUZZ_SEEDS="1337 4242 0" FUZZ_SECONDS=120 FUZZ_TIMEOUT=300
# single seed directly (build first):
cargo build --release --bin themis-fuzz --manifest-path compiler/Cargo.toml
./compiler/target/release/themis-fuzz --seed 1337 --seconds 120 --fail-dir tests/grammar/fuzz/failures
```

Logged runs:
- `replay-run1.log`, `replay-run2.log` — first attempt (pre-fix), identical crash at input 161, rc=134.
- `replay-run3-full.log` — full pass after A6 fix (3 seeds × 120 s), `RESULT: PASS (all seeds, crashes=0 hangs=0)`.
- `replay-run4-full.log` — second full pass confirmation, identical corpus sha, same seeds/duration, `RESULT: PASS`.

## QA checks (2026-12-30, post-fix)

1. `bash tests/grammar/fuzz/fuzz.sh` run 2 times after pass (run 3 and run 4): both rc=0, same
   corpus sha `7f02fa46…d5e4ba`, 120 s/seed, crashes=0 hangs=0.
2. `cargo test --quiet --manifest-path compiler/Cargo.toml` whole workspace: rc=0, 0 failed
   (all test binaries ok, including themis-parser 64 and themis-lexer 14+).
3. SPDX headers: `themis_fuzz.rs` and `fuzz.sh` carry `SPDX-License-Identifier: Apache-2.0`.
4. No parser/lexer/spec/docs/experiments code changed by this card; no commit/push.

## AC check

1. `tests/grammar/fuzz` has `REPORT.md`, `README.md`, harness (`fuzz.sh` + Rust binary):
   yes. `crashes=0` and `hangs=0` in this report: met; historical crash recorded separately.
2. Replay command runs; 2 post-fix runs logged; 505,661 + 491,709 inputs, 120 s per seed:
   met.
3. `cargo test --quiet` whole workspace: pass.
4. SPDX headers: present.
