# Trait specialization results (post-V1 static semantics)

Suite: `tests/specialization` -- post-V1 `impl special` coherence and selection.
Rules and boundaries are specified in
[`docs/design/post-v1-static-semantics.md`](../../docs/design/post-v1-static-semantics.md)
section 5.

## Command

From the repository root:

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/specialization/run_specialization_suite.py
```

The runner builds `themis-check` in release
(`cargo build --release --manifest-path compiler/Cargo.toml -p themis-typeck`),
runs each fixture twice with `themis-check --json --check *.themis` in the
fixture directory (multi-module fixtures are passed together as one build), and
requires: identical stdout/exit code across runs, JSON schema version equal to
`spec/diagnostics/registry.json`, expected `ok`, exact sorted
`diagnostic_codes`, and -- when `selection` is present in `expected.json` --
the full `impl_selection` map `"trait for_type" -> impl identity`.

## Machine-readable record

Every run also writes [`RESULTS.json`](RESULTS.json) next to this file. The
record is deterministic -- sorted keys, fixture-name order, no timestamps,
durations or absolute paths -- so a repeated run on the same tree is
byte-identical. It carries `schema`
(`themis.specialization_suite_results.v1`), `suite`, `status`, `total`,
`passed`, `failed` and a `cases` list with each fixture's name, expected and
observed `ok` plus sorted `diagnostic_codes`, the observed `selection` map
`"trait for_type" -> impl identity`, `result` (`PASS`/`FAIL`) and `failures`
(empty on a pass).

## Result (final worktree)

```
$ python3 tests/specialization/run_specialization_suite.py
PASS accept_cross_module_specialization
PASS accept_special_over_blanket
PASS accept_special_without_base
PASS accept_specialization_chain
PASS reject_non_special_narrower_than_special
PASS reject_special_broader_than_non_special
PASS reject_special_impl_signature_mismatch
PASS reject_special_same_head_as_base
PASS reject_two_incomparable_specials
PASS reject_v1_non_special_overlap_unchanged
Specialization suite: 10 passed, 0 failed, 10 total
```

All 10 fixtures pass: 4 accept (each asserting the `impl_selection` map) and 6
reject. Rejections use existing codes: `COH-OVERLAP` for coherence violations
and `TYP-IMPL-SIGNATURE-MISMATCH` for a special impl whose method signature
does not match the trait; no new diagnostic code was introduced.

## Coverage map

| Fixture | Checked rule | Selection expectation |
|---|---|---|
| `accept_special_over_blanket` | blanket base + `impl special describe for Int` coherent; selection prefers special for `Int`, base for `Bool` | `Int -> impl#1`, `Bool -> impl#0` |
| `accept_specialization_chain` | blanket -> `impl special [t] describe for Option<t>` -> `impl special describe for Option<Int>` chain; unique most specific per concrete type | `Int -> impl#0`, `Option<Bool> -> impl#1`, `Option<Int> -> impl#2` |
| `accept_special_without_base` | lone `impl special` (vacuous specialization) behaves as an ordinary impl | `Int -> impl#0` |
| `accept_cross_module_specialization` | base blanket in module `a`, `impl special` for local record `card` in module `b`; cross-module coherence and selection | `record { n: Int } -> cross_b/impl#0@1` |
| `reject_special_same_head_as_base` | special head equal to base head is not strictly narrower | `COH-OVERLAP` |
| `reject_special_broader_than_non_special` | special blanket broader than non-special `Int` impl | `COH-OVERLAP` |
| `reject_non_special_narrower_than_special` | non-special `Option<Int>` narrower than special `Option<t>`: the more specific side must be special | `COH-OVERLAP` |
| `reject_two_incomparable_specials` | two special impls `(Int, b)` and `(a, Bool)` overlap with no strict order | `COH-OVERLAP` |
| `reject_v1_non_special_overlap_unchanged` | two overlapping non-special impls still `COH-OVERLAP` | `COH-OVERLAP` |
| `reject_special_impl_signature_mismatch` | special impl method returning `Int` where trait declares `Text` | `TYP-IMPL-SIGNATURE-MISMATCH` |

## Semantics summary

* `covers(general, special)` holds when every instance of the special head is
  an instance of the general head (general generic parameters bindable,
  special parameters rigid). Overlap is permitted only when one impl is
  strictly more specific (`covers` one way and not the other) and the more
  specific impl is marked `special`.
* Selection among several matching impls picks the unique special impl that is
  strictly more specific than every other match; ambiguity remains
  `COH-OVERLAP` at the use site. Non-special-only overlap keeps the V1
  selection/`COH-OVERLAP` behavior and wording.
* Orphan rules, trait method signature conformance and body checking apply to
  special impls unchanged.

## V1 regression evidence

* `python3 tests/type/run_type_suite.py` -> `ALL 104 FIXTURES PASS`
  (positive 41, negative 34, coherence 11, budget 9, mono 9); the coherence
  group includes the V1 overlap/orphan/selection fixtures.
* `cargo test --manifest-path compiler/Cargo.toml -p themis-typeck` ->
  326 lib tests + 16 binary tests pass (0 failed); this includes
  `tests_coherence.rs` generation-coherence and overlap unit tests.
* `cargo check --workspace` is clean on the final worktree.

## Notes / limits

* Specialization is decided on erased V1 type heads (`secret`/`refine` erase to
  their base), so refined/secret-specific dispatch is not supported; a refined
  special head colliding with a base `Int` head is `COH-OVERLAP`.
* `check_generation_coherence` is intentionally unchanged: any live/incoming
  overlap across generations is `COH-GEN-OVERLAP`, including specializations.
  Reload-time specialization changes are not supported in this pass.
* A lone `impl special` without a base impl is accepted (vacuous
  specialization); no base-required diagnostic exists in the V1 code set.
* Specialization changes coherence and the `impl_selection` record only; it
  does not alter monomorphization `specializations` or TIR code generation.
