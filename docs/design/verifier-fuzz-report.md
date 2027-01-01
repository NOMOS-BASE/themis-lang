# Independent TIR Verifier Fuzz Report (WP-10)

Status: non-normative design and test record.

Date: 1 January 2027

Ruleset: `themis-verify.obligations.v3`, ruleset version `0.2.0`
(verifier `themis-verify` 0.1.0, TIR schema `0.0.9`).

## Command

Run from `compiler/` (relative to the repository root):

```
cargo run -q --release -p themis-verify --bin tir-verify -- --fuzz 1000 --seed 1 --fixtures ../spec/tir/fixtures
```

Actual output line:

```
{"cases":1000,"corpus_fixtures":81,"crashes":0,"duration_ms":15,"hangs":0,"mutations":2131,"random":149,"seed":1}
```

## Parameters and result

| Item | Value |
|---|---|
| Total cases | 1000 |
| Seeds | 1 (plus deterministic unit-test runs with seed 0 and seed 1) |
| Corpus directory | `spec/tir/fixtures` |
| Corpus fixture count | 81 (49 positive `TIR-01`..`TIR-49` and 32 negative `TIR-N01`..`TIR-N32`) |
| Mutation cases | 851 cases, 2131 mutation operations total |
| Random-byte cases | 149 cases (about 15 percent of 1000), length 0..512 bytes |
| Crashes | 0 |
| Hangs | 0 |
| Measured duration_ms | 15 |
| Defects found | none |

## Harness behavior

The fuzz engine is `themis_verify::fuzz::run(cases, seed, corpus)`:

- Deterministic xorshift64* PRNG. A zero seed is replaced by the fixed nonzero
  constant `0x9E3779B97F4A7C15`.
- For each case: about 15 percent random bytes of length 0..512, otherwise a
  corpus fixture chosen deterministically with 1..=4 mutations per case.
  Mutation operators: byte flip, truncate, delete range, insert byte, duplicate
  slice.
- Every input is passed through `decode_bounded`, then `check_document_bounds`
  when decoding succeeds, then `verify_bytes`, without `catch_unwind` and
  without `unsafe`.
- `crashes` and `hangs` are 0 when all cases complete under the bounded work
  limits; `duration_ms` is measured with `std::time::Instant` around the run.
- `tests/obligations.rs` exercises `fuzz_run(300, 1, corpus)` over the fixture
  corpus and the CLI `--fuzz 50 --seed 1`, both with 0 crashes and valid
  canonical JSON output.
- The tracked conformance suite case V30 in `tests/verify/run_verify_suite.py`
  runs the CLI `--fuzz 200 --seed 1 --fixtures spec/tir/fixtures` twice,
  checks deterministic counters (ignoring `duration_ms`), zero crashes and
  zero hangs, and canonical one-line JSON output.

## Decoder bounds exercised

- `MAX_BYTES = 4194304` bytes (`VR-DECODE-BYTE-LIMIT`)
- `MAX_DEPTH = 128` (`VR-DECODE-DEPTH`)
- `MAX_NODES = 500000` (`VR-DECODE-NODES`)
- `MAX_INSTRUCTIONS = 100000` (`VR-DECODE-INSTRUCTIONS`)
- `MAX_TYPE_NESTING = 64` (`VR-DECODE-TYPE-NESTING`)

The decoder rejects malformed JSON, duplicate keys, JSON floats, invalid
escapes, invalid UTF-8 and out-of-range integers with `VR-DECODE-JSON` (a
valid-JSON float document is reported by `verify_bytes` as the canonical
projection failure `TIR-18`), and never panics on arbitrary input.

## Defect list

None. No crash, hang, panic, unbounded allocation or nondeterministic result was
observed in the report run or in the seeded unit tests.

## Notes

This report is a fuzz result record, not a proof of absence of defects. It
complements the release record in
[verifier-release-record.md](verifier-release-record.md), the rule tests in
`compiler/crates/verify/tests/coverage_v3.rs` and the black-box conformance
suite in `tests/verify/`.
