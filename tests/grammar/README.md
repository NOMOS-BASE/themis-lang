# tests/grammar -- tracked grammar conformance suites (WP-02)

Grammar conformance suites for the selected V1 grammar artifact
THEMIS-GRAMMAR-CONF-001 (`spec/grammar/conformance.md`, `conformance.json`,
`canonical-format.md`, `diagnostics.md`, C2 `kw-record-delimited`), run against
the Stage A/B parser `themis-parse` (`compiler/crates/parser`).

## Run

From the repository root:

```
python3 tests/grammar/run_conformance.py
```

The runner:

1. builds `themis-parse` in release (`cargo build --release --bin themis-parse
   --manifest-path compiler/Cargo.toml`; `cargo` is looked up on PATH, then in
   `~/.cargo/bin`),
2. runs the five suites over `tests/grammar/cases/`,
3. prints one PASS/FAIL row per suite with counts and exits 0 only when all
   five pass.

Offline, ASCII only, no network; no repository file outside `tests/grammar/`
is written by the runner (Cargo build output under `compiler/target/`).

To regenerate the fixtures from the tracked Stage 0 corpora:

```
python3 tests/grammar/make_cases.py
```

## Suites and cases

| Suite ID | Directory | What is checked |
|---|---|---|
| GX-CON-POS-01 | `cases/positive/` | 146 module inputs parse ok, zero diagnostics, at least one symbol: 120 golden C2 modules of the 96 full tasks (T4 tasks are `tasks/<task>/main.themis` + `lib.themis` pairs), 4 C2 samples, 11 Stage B syntax samples, 5 post-V1 language surface samples (grammar v1.3), 6 canonical naming witnesses |
| GX-CON-NEG-01 | `cases/negative/` | 151 inputs rejected with a diagnostics.md template code, valid span and envelope: 96 malformed truncations, 16 seeded defects, 7 C2 rejects, 20 Stage B syntax negatives, 7 post-V1 malformed-form negatives (grammar v1.3), 5 invalid string escape shapes; plus 4 T4 seeded baselines parse ok and the 6/7 naming policy witnesses |
| GX-CON-AMB-01 | `cases/ambiguity/` | the 2 store and cas probes parse clean and deterministically |
| GX-CON-RT-01 | `cases/positive/` | parse -> canonical -> parse: parse ok, canonical idempotent, symbol (kind, name, parent) identity preserved |
| GX-CON-CAN-01 | `cases/positive/` | two parses identical (canonical + symbols), canonical text ASCII-only, single trailing LF, no trailing space, idempotent |

## Layout

- `run_conformance.py` -- runner (SPDX Apache-2.0).
- `make_cases.py` -- fixture materializer (SPDX Apache-2.0), including the
  Stage B grammar v1.1 positive and negative fixtures under
  `cases/positive/samples/stage_b_*.themis` and
  `cases/negative/rejects/stage_b_neg_*.themis`, and the post-V1 language
  surface fixtures under `cases/positive/samples/post_v1_*.themis` and
  `cases/negative/rejects/post_v1_neg_*.themis`.
- `cases/` -- tracked fixtures (310 files), copied byte-for-byte from
  `experiments/grammar-v1/` except the documented malformed truncation and the
  small naming/escape/Stage B/post-V1 witnesses.
- `RESULTS.md` -- run record: parser commit/state, counts, pass/fail, negative
  code coverage, gaps.
- `FEATURE-MAP.md` -- DR-LDS-O14 closed V1 subset features mapped to suites.
- `fuzz/` -- separate VT-05 fuzz harness, not part of this runner.
