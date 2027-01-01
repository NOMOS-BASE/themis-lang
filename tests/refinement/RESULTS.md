# Refinement and bounded dependent/indexed-array results (post-V1 static semantics)

Suite: `tests/refinement` -- post-V1 refinement types `refine T where P` over
`it` (bounded affine-interval proof; unproven obligations rejected) and the
declared bounded dependent/indexed-array slice (`array T IDENT`, `dependent
fn`). The fragment, proof rules, enforcement sites and dependent-type boundary
are specified in
[`docs/design/post-v1-static-semantics.md`](../../docs/design/post-v1-static-semantics.md)
sections 3 and 4.

## Command

From the repository root:

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/refinement/run_refinement_suite.py
```

The runner builds `themis-check` in release
(`cargo build --release --manifest-path compiler/Cargo.toml -p themis-typeck`),
runs each fixture twice with `themis-check --json --check main.themis` in the
fixture directory, and requires: identical stdout/exit code across runs, JSON
schema version equal to `spec/diagnostics/registry.json`, expected `ok`, and
exact sorted `diagnostic_codes`.

## Machine-readable record

Every run also writes [`RESULTS.json`](RESULTS.json) next to this file. The
record is deterministic -- sorted keys, fixture-name order, no timestamps,
durations or absolute paths -- so a repeated run on the same tree is
byte-identical. It carries `schema` (`themis.refinement_suite_results.v1`),
`suite`, `status`, `total`, `passed`, `failed` and a `cases` list with each
fixture's name, expected and observed `ok` plus sorted `diagnostic_codes`,
`result` (`PASS`/`FAIL`) and `failures` (empty on a pass).

## Result (final worktree)

```
$ python3 tests/refinement/run_refinement_suite.py
PASS accept_dependent_alias
PASS accept_dependent_array_literal
PASS accept_dependent_forwarding
PASS accept_dependent_literal
PASS accept_dependent_local_size_constant
PASS accept_dependent_return_size
PASS accept_refined_assignment
PASS accept_refined_call_arg
PASS accept_refined_const
PASS accept_refined_field_read
PASS accept_refined_flow_sensitive
PASS accept_refined_let_interval
PASS accept_refined_let_literal
PASS accept_refined_param_return
PASS accept_refined_record_field
PASS accept_refined_return_contract
PASS accept_refined_unannotated_preserves
PASS accept_secret_refine_composition
PASS reject_const_refined_unproven
PASS reject_dependent_forward_different_symbol
PASS reject_dependent_let_unproven
PASS reject_dependent_mutable_size_binding
PASS reject_dependent_non_dependent_fn
PASS reject_dependent_non_int_size_param
PASS reject_dependent_reassigned_size_param
PASS reject_dependent_return_mismatch
PASS reject_dependent_size_mismatch
PASS reject_dependent_size_unproven
PASS reject_dependent_unknown_size_ident
PASS reject_refined_assignment
PASS reject_refined_base_not_int
PASS reject_refined_call_arg_out_of_range
PASS reject_refined_call_arg_unproven
PASS reject_refined_field_assignment
PASS reject_refined_let_negative
PASS reject_refined_let_unknown
PASS reject_refined_nested_position
PASS reject_refined_param_return
PASS reject_refined_predicate_unsupported
PASS reject_refined_record_field
PASS reject_refined_return_out_of_range
REFINEMENT suite: 41 passed, 0 failed, 41 total
```

All 41 fixtures pass: 25 refinement (12 accept + 13 reject) and 16
dependent/indexed-array (6 accept + 10 reject). Rejections use the existing
`TYP-MISMATCH` code for refinement obligations/unsupported predicates/positions
and the existing `TYP-ARRAY-SIZE` code for dependent-size violations; no new
diagnostic code was introduced.

## Coverage map -- refinement (25)

| Fixture | Checked rule |
|---|---|
| `accept_refined_let_literal` | `let x: refine Int where it ge 0 = 5` |
| `accept_refined_let_interval` | `ge 0 and le 10` conjunction, boundary value 10 |
| `accept_refined_flow_sensitive` | immutable flow `x` -> `y` satisfies narrower `[0,10]` |
| `accept_refined_param_return` | refined parameter returned at refined `ge 0` return |
| `accept_refined_call_arg` | `take(5)` against `ge 0 and le 10` parameter |
| `accept_refined_return_contract` | call result uses callee's refined return set (`take(make())`) |
| `accept_refined_record_field` | record literal field against refined field declaration |
| `accept_refined_field_read` | reading refined field `b.n` yields its predicate set |
| `accept_refined_assignment` | assignment to mutable refined local checked |
| `accept_refined_const` | refined const initializer and use |
| `accept_secret_refine_composition` | `secret refine Int where it ge 0` in param, let and return |
| `accept_refined_unannotated_preserves` | unannotated `let y = x` preserves value set for `eq 5` |
| `reject_refined_let_negative` | `0 sub 1` for `ge 0` rejected |
| `reject_refined_let_unknown` | unconstrained parameter `n` for `ge 0` rejected |
| `reject_refined_param_return` | `ge 0` parameter not within `le 10` return |
| `reject_refined_call_arg_unproven` | `take(n)` unproven |
| `reject_refined_call_arg_out_of_range` | `take(11)` outside `[0,10]` |
| `reject_refined_return_out_of_range` | `0 sub 1` for `ge 0` return |
| `reject_refined_record_field` | record literal `{ n: 11 }` for `[0,10]` field |
| `reject_refined_field_assignment` | `b.n = 11` for refined field |
| `reject_refined_assignment` | `x = 0 sub 1` for refined local |
| `reject_refined_predicate_unsupported` | predicate mentions `n` instead of `it` |
| `reject_const_refined_unproven` | refined const initialised to `0 sub 1` |
| `reject_refined_base_not_int` | `refine Text where it eq 0` base rejected |
| `reject_refined_nested_position` | refined type nested in a fn-type parameter rejected |

## Coverage map -- dependent/indexed arrays (16)

| Fixture | Checked rule |
|---|---|
| `accept_dependent_literal` | `first(3, a)` with `a: array Int 3` |
| `accept_dependent_array_literal` | `first(3, array(1, 2, 3))` literal length |
| `accept_dependent_forwarding` | `let a: array Int n = xs; first(n, a)` symbolic identity |
| `accept_dependent_return_size` | `identity(2, array(1, 2))` returned as `array Int 2` via result shape |
| `accept_dependent_alias` | `let k = n; first(k, xs)` alias keeps symbolic identity |
| `accept_dependent_local_size_constant` | immutable `let k: Int = 3` used as size |
| `reject_dependent_size_mismatch` | `first(2, a)` where `a` has length 3 |
| `reject_dependent_size_unproven` | `first(m, a)` with unconstrained `m` |
| `reject_dependent_return_mismatch` | dependent fn returning `array Int 3` from length-`n` `xs` |
| `reject_dependent_non_dependent_fn` | symbolic size in non-dependent fn signature |
| `reject_dependent_unknown_size_ident` | size ident not bound by an earlier `Int` parameter |
| `reject_dependent_reassigned_size_param` | `n = 4` in body of `dependent fn` using `n` as size |
| `reject_dependent_non_int_size_param` | `n: Bool` used as size |
| `reject_dependent_mutable_size_binding` | `let mut k: Int = 3` used as size |
| `reject_dependent_let_unproven` | `let a: array Int n = array(1, 2, 3)` with `n` unconstrained |
| `reject_dependent_forward_different_symbol` | `first(m, xs)` where `xs: array Int n` and `m != n` |

## V1 regression evidence

* `python3 tests/type/run_type_suite.py` -> `ALL 104 FIXTURES PASS`
  (positive 41, negative 34, coherence 11, budget 9, mono 9).
* `cargo test --manifest-path compiler/Cargo.toml -p themis-typeck` ->
  326 lib tests + 16 binary tests pass (0 failed).

## Notes / limits

* The proof engine is a bounded affine-interval abstraction, not an SMT solver;
  disjunctive/relational predicates and symbolic arithmetic sizes that cannot
  be represented are rejected, not accepted.
* Refinement types are accepted only at top-level value positions
  (module-level fn params/returns, let annotations, consts, record fields);
  trait/effect/impl signatures, enum payloads and nested positions are rejected.
* Symbolic array sizes are accepted only in module-level `dependent fn`
  declarations; `dependent` on impl/trait/effect signatures is parsed but
  symbolic sizes there are rejected. `dependent` with no symbolic size is
  accepted vacuously.
* The V1 `Ty` model erases symbolic sizes to sentinel `0` and refined/secret
  wrappers to their base; the dependent-size and refinement checks are
  front-end passes over the AST and are not re-derived by the verifier.
* Trait/impl conformance compares erased base types only; refined or symbolic
  signatures are rejected rather than compared.
