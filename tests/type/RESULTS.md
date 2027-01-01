# tests/type -- run results

## Source state

- Repository HEAD at the recorded run: `720fa62ee4bc412243f33254a9d2f900d26fe042`
  (type checker with coherence, compile-time budgets and monomorphization
  collector). The suite lives in `tests/type/**` and does not modify the crate.
- Binary: `compiler/target/release/themis-check`, built by the runner from
  `compiler/Cargo.toml` package `themis-typeck` in release mode.
- Date: 2026-12-30 (Asia/Ho_Chi_Minh).

## Replay

```
python3 tests/type/run_type_suite.py
```

Runs from any working directory; offline; Python 3 standard library only.
Single fixture replay:

```
cd tests/type/<group>/<name>
../../../compiler/target/release/themis-check --json --check [--profile profile.json] <*.themis sorted>
```

## Result

Last line of the runner output:

```
ALL 104 FIXTURES PASS
```

Run twice in a row with the same result (both runs ended with
`ALL 104 FIXTURES PASS`, exit code 0). Determinism: for every fixture the runner
executes `themis-check` twice and requires the two stdout byte streams to be
identical and the two exit codes to match.

| Group | Fixtures | Minimum | Pass | Fail |
|---|---:|---:|---:|---:|
| positive | 41 | 28 | 41 | 0 |
| negative | 34 | 24 | 34 | 0 |
| coherence | 11 | 8 | 11 | 0 |
| budget | 9 | 8 | 9 | 0 |
| mono | 9 | 8 | 9 | 0 |
| total | 104 | 76 | 104 | 0 |

## WP-27 addendum (1 January 2027, TIR 0.0.9)

Four fixtures were added for the WP-27 language prerequisites and the suite was
re-run on TIR 0.0.9 (104 fixtures, all pass):

- `positive/grant_requires_static_rights`: `requires read` operations accept a
  `{ read }`-attenuated binding; a `requires` grant parameter may be followed by
  more parameters.
- `positive/bytes_conversion_primitives`: `bytes_from_text`,
  `text_from_bytes`, `byte_text` and `Bytes` `eq`/`ne` type-check inside a
  region with the explicit allocator.
- `negative/grant_requires_write_right_absent`: a `{ read }`-attenuated binding
  calling an operation whose grant parameter `requires write` is rejected with
  `CAP-RIGHT-ABSENT`.
- `negative/bytes_ordering_rejected`: ordering comparison on `Bytes` is
  rejected with `TYP-OPERATOR-MISMATCH`.

## Why these fixture counts

The counts are above the stated minimums on purpose, so the suite covers every
feature of the closed DR-LDS-O14 subset and every checker diagnostic rather
than only sampling them:

- `positive/` (39 before the WP-27 addendum; 41 with it): each feature bullet in the card has its own small fixture,
  split where a fixture would otherwise mix unrelated constructs: primitives
  and operators, comparison and logic, tuples, records (literal/field and
  pattern match), enums (payload, no payload, wildcard, identifier catch-all),
  Bool match, if/then/else, arrays and slices, function values, `let`
  annotated/inferred/mutable, mutable parameters and field assignment, scopes
  and shadowing, regions and borrows, linear/atomic/borrow types, seq and
  relaxed load/store/cas, dispatch, generic functions and records, traits and
  impls, blanket impls and generic bounds, const references, capabilities and
  grants, versioned exports, load/unload, move and borrow.
- `negative/` (32 before the WP-27 addendum; 34 with it): one single-error fixture per each of the 20 type diagnostic
  codes (25 fixtures counting the three implicit-conversion rejections and the
  extra duplicate-binding and const-overflow cases), plus 6 multi-error
  fixtures with two codes each. Implicit conversions are rejected in both
  directions for Int/Float and for Int to Bool.
- `negative/typ_dispatch_not_exported` was added because dispatch now requires
  an exported fn name per TIR 0.0.2 section 1.6 / DR-LDS-O14 export table.
- `coherence/` (11): three orphan shapes (foreign trait with foreign type,
  foreign trait for primitive, foreign blanket impl), two acceptance cases
  (local trait, local type), three overlap shapes (same module, cross module,
  blanket vs concrete), unique selection, bound satisfied and bound not
  satisfied.
- `budget/` (9): recursion depth override, type length override, fuel declared
  in source, fuel global override, type cycle self, type cycle through a
  generic record, const cycle, unbounded override rejection and a raised
  override accepted.
- `mono/` (9): depth limit, specialization limit, cycle, size limit, unbounded
  override rejection, raised override accepted, two specializations listed,
  generic record specialization, generic enum specialization.

## Diagnostic code coverage

All 33 codes in scope are mapped to fixtures in `FEATURE-MAP.md`: 20 type
codes, 2 coherence codes emitted by the check document, 5 budget codes and 5
monomorphization codes. `COH-GEN-OVERLAP` is listed in `FEATURE-MAP.md` with
its coverage source: it is produced by the library API
`check_generation_coherence` and has no CLI path that emits it, so it is
covered by the crate unit test in `compiler/crates/typeck/src/tests_coherence.rs`
and has no fixture in this suite.

## Stage B re-baseline

- Date: 2026-12-31 (Asia/Ho_Chi_Minh). Expected `schema_version` is read
  dynamically from `spec/diagnostics/registry.json` (`1.2` at this run).
- One fixture changed: `positive/linear_type`. The old fixture took a linear
  parameter and returned `1` without consuming it, which the Stage B
  ownership rule now rejects with `OWN-LINEAR-LEAK`. The fixture now returns
  the linear value (`-> linear pt`, `ret tok`, `effects memory_mutate` for the
  closed effect keyword set), so it stays valid under the spec rule rather
  than widening it. No fixture was removed; the total stays 100.

## Limits and notes

- Every tracked file in this suite is ASCII and free of repository-internal
  markers.
- Grammar C2 allows exactly one `module` declaration per file. A cross-module
  build therefore needs at least two `.themis` files; the orphan rule
  inherently compares an impl in one module with a trait/type in another, so
  the orphan fixtures use two files (a trait and a type declared in module `a`,
  the impl in module `b`). A single-file orphan is not expressible in C2.
- The raised-override acceptance fixtures assert `ok` only; profile provenance
  (`source: build_profile`) and limit values are asserted by the crate CLI
  tests, not duplicated here.
- A nested same-name generic instantiation such as `box<box<Int>>` is
  deliberately not a positive fixture: type expansion currently keys its cycle
  stack by type name, a known checker defect with a separate follow-up. The
  budget cycle fixtures use the real cycles only (`record node { next: node }`
  and `record box[t] { item: t }` with `record wrap { inner: box<wrap> }`).
- `load "path"` and `unload NAME` are checked as accepted statements; the
  checker has no reachability diagnostic in this stage, so the positive fixture
  only asserts they check cleanly.
