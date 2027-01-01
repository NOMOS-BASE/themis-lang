# RESULTS -- tracked grammar conformance suites (WP-02 / Stage B re-baseline)

Date: 2027-01-01 (Asia/Ho_Chi_Minh).
Artifact: THEMIS-GRAMMAR-CONF-001 (`spec/grammar/conformance.md`,
`conformance.json`, `canonical-format.md`, `diagnostics.md`), candidate C2
`kw-record-delimited`, grammar v1.2 (artifact version 0.0.39, WP-27: keyword
`requires` and the grant capability parameter annotation).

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
GX-CON-POS-01    PASS  inputs=141 parsed_ok=141
GX-CON-NEG-01    PASS  inputs=144 rejected=144 codes=27/41
GX-CON-AMB-01    PASS  probes=2 clean=2
GX-CON-RT-01     PASS  inputs=141 roundtrip_ok=141
GX-CON-CAN-01    PASS  inputs=141 deterministic_ok=141
ALL 5 SUITES PASS
```

Two consecutive runs produced identical output and exit code 0.

| Suite | Count | Pass condition met |
|---|---|---|
| GX-CON-POS-01 | 141 inputs (120 corpus modules + 15 C2 and Stage B syntax samples + 6 naming witnesses, including the grammar v1.2 `stage_b_grant_requires` sample) | every input ok, zero diagnostics, non-empty symbols |
| GX-CON-NEG-01 | 144 reject inputs (96 malformed + 16 seeded defects + 7 C2 rejects + 20 Stage B syntax negatives including the 3 grammar v1.2 `requires` negatives + 5 invalid escapes) | every input rejected with a diagnostics.md template code, schema version read from `spec/diagnostics/registry.json` (`1.2` at this run) / error / syntax envelope, non-empty expected/actual/rendered and valid span |
| GX-CON-AMB-01 | 2 probes (`store seq h 1 add 2`, `cas seq h 0 1 add 2`) | parse ok, zero diagnostics, two runs identical canonical and symbols |
| GX-CON-RT-01 | 141 inputs (same positive set) | parse -> canonical -> re-parse ok, canonical idempotent, symbol (kind, name, parent) identity preserved |
| GX-CON-CAN-01 | 141 inputs (same positive set) | two parses identical (canonical + symbols), canonical ASCII-only, one trailing LF, no trailing CR or trailing space, canonical idempotent |

## Grammar v1.2 fixture additions (WP-27)

Grammar v1.2 adds the keyword `requires` (112 keywords) and the grant capability
parameter annotation `grant c: capability CAP requires RIGHT (, RIGHT)*`
(`spec/grammar/themis-grammar-v1.ebnf`, `lexer-allowlist.json`,
`grammar-reference.md`, `canonical-format.md`). The conformance corpus adds one
positive sample (`cases/positive/samples/stage_b_grant_requires.themis`, with
the rights list canonicalized and a grant parameter followed by more
parameters) and three negative rejects (`stage_b_neg_requires_right_invalid`,
`stage_b_neg_requires_duplicate`, `stage_b_neg_requires_non_grant`) covering
`SYN-INVALID-CAPABILITY-RIGHT`, `SYN-DUPLICATE-RIGHT` and
`SYN-UNEXPECTED-TOKEN`.

## Stage B grammar v1.1 fixture additions

The legacy golden corpus was kept as-is in this run and its legacy effect
keywords (`io`, `state`, `heap`) were later normalized to the closed grammar v1.1
set (`io` to `filesystem`, `state` and `heap` to `memory_mutate`) in F13. 27 new
fixtures were added through `make_cases.py`:

- 10 positive samples (`cases/positive/samples/stage_b_*.themis`): named
  lifetime/region parameter borrow, region block, arena block, structured
  scope with fail_fast timeout cancel token task and join, capability
  attenuation, non-attenuable audit grant, Result/Option constructors with
  postfix propagate and convert_to, panic with termination unwind, low_level
  block, closed effect keyword set. Each also runs through the round-trip and
  canonical suites.
- 17 negative rejects (`cases/negative/rejects/stage_b_neg_*.themis`):
  SYN-DUPLICATE-EFFECT, SYN-UNKNOWN-EFFECT, SYN-MISSING-SCOPE-POLICY,
  SYN-MISSING-SCOPE-TIMEOUT, SYN-SCOPE-TIMEOUT-INVALID,
  SYN-MISSING-SCOPE-JOIN, SYN-TASK-OUTSIDE-SCOPE, SYN-INVALID-PANIC-CLASS,
  SYN-INVALID-CAPABILITY-CLASS, SYN-MISSING-ALLOCATOR,
  SYN-MISSING-AUDIT-MARKER, SYN-DUPLICATE-RIGHT,
  SYN-INVALID-CAPABILITY-RIGHT, SYN-PROPAGATE-MISPLACED,
  SYN-CANCEL-TOKEN-UNDECLARED, SYN-UNWIND-MISPLACED,
  SYN-LOW-LEVEL-MISPLACED.

## Negative suite composition

| Group | Inputs | Rejected | Source |
|---|---|---|---|
| malformed | 96 | 96 | `golden.C2` main module of each of the 96 full tasks with the last 5 characters removed |
| seeded | 16 | 16 | `existing_source.C2` defective module of the 16 `diagnostic_repair` tasks (12 single-file + 4 T4 `lib`); the 4 T4 `main` modules are checked separately (`seeded_baseline_ok=4/4`) |
| rejects | 24 | 24 | 7 `experiments/grammar-v1/tools/rejects.json` C2 inputs + 17 Stage B grammar v1.1 negatives |
| escapes | 5 | 5 | GX-CON-STR-01 invalid escape shapes `u{0041}`, `u{`, `u{G}`, `u{FFFFFFFF}`, `u{}` |

## Negative diagnostic code coverage

Codes observed on the 141 rejected inputs (26 of 41 diagnostics.md templates):
SYN-CANCEL-TOKEN-UNDECLARED, SYN-DISALLOWED-TOKEN, SYN-DUPLICATE-EFFECT,
SYN-DUPLICATE-RIGHT, SYN-EXCLUDED-CONSTRUCT, SYN-EXPECTED-KEYWORD,
SYN-EXPECTED-TOKEN, SYN-INVALID-CAPABILITY-CLASS,
SYN-INVALID-CAPABILITY-RIGHT, SYN-INVALID-ESCAPE, SYN-INVALID-PANIC-CLASS,
SYN-LOW-LEVEL-MISPLACED, SYN-MISSING-ALLOCATOR, SYN-MISSING-AUDIT-MARKER,
SYN-MISSING-EFFECTS, SYN-MISSING-SCOPE-JOIN, SYN-MISSING-SCOPE-POLICY,
SYN-MISSING-SCOPE-TIMEOUT, SYN-MISSING-TYPE-ANNOTATION,
SYN-PROPAGATE-MISPLACED, SYN-RESERVED-KEYWORD, SYN-SCOPE-TIMEOUT-INVALID,
SYN-TASK-OUTSIDE-SCOPE, SYN-UNKNOWN-EFFECT, SYN-UNTERMINATED-BLOCK,
SYN-UNWIND-MISPLACED.

Remaining templates are exercised by the in-crate parser negative tests
(`compiler/crates/parser/tests/negative.rs`, one per template) but have no
tracked fixture in `tests/grammar/`.

## Gaps and notes

- Round-trip token identity: the `themis-parse --json` output exposes `ok`,
  `diagnostics`, `symbols` and `canonical`, but no token stream and no
  expression tree. Token identity is approximated by canonical byte equality,
  canonical idempotence and equality of the symbol list projected to
  `(kind, name, parent)`.
- Ambiguity: the parser is deterministic recursive descent; the suite checks
  parse ok, zero diagnostics and byte-identical double parses on the two probes.
- Fixtures are tracked as plain ASCII files (294 files under
  `tests/grammar/cases/`); no secret material, no network use.
