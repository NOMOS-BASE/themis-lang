# RESULTS -- tracked grammar conformance suites (WP-02 / A4)

Date: 2026-12-30 (UTC 2026-12-30T08:55Z).
Artifact: THEMIS-GRAMMAR-CONF-001 (`spec/grammar/conformance.md`,
`conformance.json`, `canonical-format.md`, `diagnostics.md`), candidate C2
`kw-record-delimited`.

## Parser state

- Repository HEAD at run time: `b1872b8` (`docs(grammar): correct canonical
  format generic spacing and top-level layout prose and bump release set to
  0.0.25`; `conformance.md` header is 0.0.24).
- Working tree is dirty with the uncommitted Stage A parser work (A1-A3):
  `M compiler/Cargo.toml`, `M compiler/Cargo.lock`, untracked
  `compiler/crates/lexer/`, `compiler/crates/parser/`, `tests/`. No commit or
  push was made by this card.
- Binary under test: `compiler/target/release/themis-parse`, rebuilt by the
  runner from `compiler/Cargo.toml` at run time.

## Replay command

```
python3 tests/grammar/run_conformance.py
```

Fixture regeneration (optional, sources are read-only):

```
python3 tests/grammar/make_cases.py
```

## Results (5 suites)

```
SUITE            RESULT COUNTS
GX-CON-POS-01    PASS   inputs=130 parsed_ok=130
GX-CON-NEG-01    PASS   inputs=124 rejected=124 codes=9/19
GX-CON-AMB-01    PASS   probes=2 clean=2
GX-CON-RT-01     PASS   inputs=130 roundtrip_ok=130
GX-CON-CAN-01    PASS   inputs=130 deterministic_ok=130
ALL 5 SUITES PASS
```

Exit code 0.

| Suite | Count | Pass condition met |
|---|---|---|
| GX-CON-POS-01 | 130 inputs (120 corpus modules + 4 samples + 6 naming witnesses) | every input ok, zero diagnostics, non-empty symbols |
| GX-CON-NEG-01 | 124 reject inputs (96 malformed + 16 seeded defects + 7 C2 rejects + 5 invalid escapes) | every input rejected with a diagnostics.md template code, schema version read from `spec/diagnostics/registry.json` (`1.1` at this run) / error / syntax envelope, non-empty expected/actual/rendered and valid span |
| GX-CON-AMB-01 | 2 probes (`store seq h 1 add 2`, `cas seq h 0 1 add 2`) | parse ok, zero diagnostics, two runs identical canonical and symbols |
| GX-CON-RT-01 | 130 inputs (same positive set) | parse -> canonical -> re-parse ok, canonical idempotent, symbol (kind, name, parent) identity preserved |
| GX-CON-CAN-01 | 130 inputs (same positive set) | two parses identical (canonical + symbols), canonical ASCII-only, one trailing LF, no trailing CR or trailing space, canonical idempotent |

## Negative suite composition

| Group | Inputs | Rejected | Source |
|---|---|---|---|
| malformed | 96 | 96 | `golden.C2` main module of each of the 96 full tasks with the last 5 characters removed (same mutation rule as `experiments/grammar-v1/runs/main/aggregates/run_local_conformance.py`), copied into `cases/negative/malformed/` |
| seeded | 16 | 16 | `existing_source.C2` defective module of the 16 `diagnostic_repair` tasks (12 single-file main modules + 4 T4 `lib` modules); the 4 T4 `main` modules are valid baselines and are checked separately (`seeded_baseline_ok=4/4`) |
| rejects | 7 | 7 | `experiments/grammar-v1/tools/rejects.json` C2 |
| escapes | 5 | 5 | GX-CON-STR-01 invalid escape shapes `u{0041}`, `u{`, `u{G}`, `u{FFFFFFFF}`, `u{}` inside a string literal (witnesses of DR-LDS-O03) |

Total seeded pair accounting from `conformance.md` section 2: 20 module pairs
= 16 defective modules rejected + 4 T4 lib-baseline exemptions (here the
exempt valid baseline is the T4 `main` module, per each task's
`seed_defect.description`; the defect is seeded in `lib`).

## Revision 0.0.23 checks in this suite

- GX-CON-ID-01: 6 canonical `lower_snake_case` names accepted by the DR-LDS-O02
  regex and by the parser (6/6); 7 non-canonical spellings (`BookingFee`,
  `bookingFee2`, `BOOKING_FEE`, `booking__fee`, `booking_`, `Booking2`,
  `Totals`) flagged by the regex and accepted by the lexical `IDENT` terminal
  (7/7). The parser does not reject non-canonical names: DR-LDS-O02 keeps the
  lexical terminal `[A-Za-z][A-Za-z0-9_]*` and the policy is a naming rule, not
  a diagnostic template, so these are policy-flagged witnesses, not rejects.
- GX-CON-STR-01: 5 of 5 invalid escape shapes rejected with
  SYN-INVALID-ESCAPE and valid spans. In some rejected inputs more than one
  diagnostic is emitted (e.g. SYN-MISSING-EFFECTS) because earlier defects in
  the truncated source are reported first; every emitted code is a template and
  every input rejects.

## Negative diagnostic code coverage

Codes observed on the 124 rejected inputs (occurrences / inputs where primary):

| Code | Occurrences | Primary inputs |
|---|---|---|
| SYN-UNTERMINATED-BLOCK | 96 | 96 |
| SYN-MISSING-EFFECTS | 7 | 7 |
| SYN-MISSING-TYPE-ANNOTATION | 7 | 7 |
| SYN-INVALID-ESCAPE | 5 | 5 |
| SYN-DISALLOWED-TOKEN | 3 | 3 |
| SYN-EXCLUDED-CONSTRUCT | 3 | 2 |
| SYN-EXPECTED-TOKEN | 2 | 2 |
| SYN-EXPECTED-KEYWORD | 1 | 1 |
| SYN-RESERVED-KEYWORD | 1 | 1 |

Covered templates: 9 of 19 in `spec/grammar/diagnostics.md` v0.0.24.
Templates not exercised by these fixtures (10): SYN-UNEXPECTED-TOKEN,
SYN-UNEXPECTED-EOF, SYN-EXPECTED-IDENT, SYN-EXPECTED-TYPE, SYN-EXPECTED-EXPR,
SYN-UNTERMINATED-STRING, SYN-NON-ASCII-CHARACTER, SYN-DUPLICATE-FIELD,
SYN-ATOMIC-TIER-INVALID, SYN-NESTING-DEPTH. Those templates are exercised by the
in-crate parser negative tests (`compiler/crates/parser/tests/negative.rs`, 26
tests, one per template) but not yet by a tracked `tests/grammar/` fixture.

## Gaps and notes

- Round-trip token identity: the `themis-parse --json` output exposes `ok`,
  `diagnostics`, `symbols` and `canonical`, but no token stream and no
  expression tree. Token identity is therefore approximated by canonical byte
  equality, canonical idempotence and equality of the symbol list projected to
  `(kind, name, parent)`. Recorded as a CLI gap; no parser change was made in
  this card.
- Ambiguity: the CLI cannot expose a parse tree shape or an `_ambig` report
  (the parser is deterministic recursive descent; the Earley/LALR ambiguity
  evidence is Stage 0 Lark evidence in `conformance.md`). The grammar suite
  checks parse ok, zero diagnostics and byte-identical double parses on the two
  probes; the expression-shape assertion for the same two probes lives in
  `compiler/crates/parser/tests/determinism.rs`.
- GX-CON-ID-01 name list: the local Lark re-check lists (6 canonical, 7
  non-canonical) are not tracked in the repository; the 13 witnesses here are
  defined in `tests/grammar/make_cases.py` from the DR-LDS-O02 regex.
- The O-03 1,172-string round-trip corpus (`experiments/grammar-v1/o02-o03/
  corpus_o03.jsonl`) is not copied into `tests/grammar/cases/`; only the 5
  invalid escape shapes are included. The canonical string printer round trip
  for the positive set is covered by GX-CON-RT-01.
- `spec/grammar/canonical-format.md` is v0.0.25 while `conformance.md` header is
  v0.0.24; the canonical rules used by the parser and these suites are
  unchanged by the 0.0.25 errata (prose alignment only).
- The A3 waiver for 3 pilot T4 tasks (stale `. ` spacing) does not affect this
  suite: it runs the 96 full tasks plus 4 samples, not the pilot set.
- Fixtures are tracked as plain ASCII files (267 files under
  `tests/grammar/cases/`); no secret material, no network use.
