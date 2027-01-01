# TIR conformance feature map (WP-05)

## Construct to fixture

| Construct | Fixture | Notes |
|---|---|---|
| primitives, binops, logical ops, `not` | `roundtrip/prims_binop_not` | Int/Float arithmetic, comparisons, `and`, `not` |
| float, text, unit literals; Bytes values | `roundtrip/literals_float_text_bytes` | ANS grammar has no bytes literal atom; Bytes type covered through a parameter and `let` binding; TIR bytes const values are covered by the spec fixtures checked with `tir_ref.py` |
| `let`/`let mut`/assignment | `roundtrip/let_mut_assign`, `roundtrip/let_inferred` | `let_inferred` covers unannotated `let`; TIR round trip asserted, canonical text identity disabled because TIR stores the inferred type |
| `if` expression | `roundtrip/if_expr` | value-producing `if` with join block parameter |
| nested `if`/`match` | `roundtrip/nested_if_match` | `if` returning enum variants and `match` with nested `if` arm |
| `match` enum payload and catch-all | `roundtrip/enum_payload_match`, `roundtrip/enum_catchall` | payload binders `n`, `a`, `b` preserved under target 0.0.3; ident catch-all arm |
| enum with many variants | `roundtrip/enum_many_variants` | five zero-payload variants |
| record literal and field access | `roundtrip/record_literal_field` | named record alias `pt` in signature and `let` |
| record pattern with binders | `roundtrip/record_pattern` | `card { num: k, tag: _ }` plus `_` catch-all; target 0.0.3 record-pattern switch with `scrutinee_field` |
| tuple | `roundtrip/tuple` | tuple parameter, annotation and literal |
| array literal | `roundtrip/array_literal` | fixed-size array annotation and literal |
| generic function and specialization metadata | `roundtrip/generic_fn_specializations` | `same [t]` called at `Int` and `Bool`; `specializations` identities asserted |
| `const` and `const_ref` | `roundtrip/const_ref` | literal const budget and reference from a function |
| borrow and borrow mut | `roundtrip/borrow_immutable`, `roundtrip/borrow_mut` | scope region with immutable and mutable borrow of a record alias |
| move and linear types | `roundtrip/move_linear` | `move` of a record and of a linear record |
| atomic expression and load/store/cas seq | `roundtrip/atomic_seq`, `roundtrip/atomic_expr` | atomic type, seq store/load/cas |
| load/store/cas relaxed | `roundtrip/atomic_relaxed` | relaxed tier store/load/cas |
| dispatch to exported function | `roundtrip/dispatch_export` | exported `target` called through `dispatch` |
| export version declarations | `roundtrip/export_version` | exported fn, capability and const versions |
| scope and region/alloc | `roundtrip/scope_shadow`, `roundtrip/scope_region_alloc` | scope regions, `region rr alloc heap`, borrow in region |
| trait and impl | `roundtrip/trait_impl` | trait signature, impl method and record for-type |
| capability and grant | `roundtrip/capability_grant` | capability declarations and grant at boundary |
| generic record | `roundtrip/generic_record` | named generic alias `box [t] { item: t }`, `box <Int>` in signature, specialization identity `record#0[i64]` preserved on re-lower |
| unsupported `load` marker | `unsupported/load_ext` | `unsupported_construct` with construct `load` and exact `source_text` |
| unsupported `unload` marker | `unsupported/unload_ext` | `load` and `unload` markers preserved through print and re-lower |
| check-fail no TIR: type errors | `negative/type_mismatch_let`, `negative/return_mismatch`, `negative/arity_mismatch`, `negative/operator_mismatch`, `negative/immutable_assign_and_mismatch`, `negative/duplicate_decl_and_unknown_type`, `negative/non_exhaustive_match`, `negative/trait_bound_not_satisfied` | exit 1, empty stdout, expected diagnostic codes |
| check-fail no TIR: coherence | `negative/coherence_overlap` | COH-OVERLAP |
| check-fail no TIR: budget | `negative/budget_depth_limit`, `negative/budget_fuel_limit` | build profile recursion depth and const-eval fuel |
| check-fail no TIR: dispatch | `negative/dispatch_non_exported` | non-exported dispatch target rejected with TYP-UNKNOWN-NAME |
| invalid TIR document: edge args mismatch | `negative/tir_doc_block_args_mismatch` | TIR-22, block parameters versus branch args |
| invalid TIR document: invalid unsupported construct | `negative/tir_doc_unsupported_construct_bad` | TIR-21, construct outside `load`/`unload` |
| invalid TIR document: missing metadata | `negative/tir_doc_metadata_missing` | TIR-21, required module metadata removed |
| invalid TIR document: missing coverage | `negative/tir_doc_coverage_missing` | TIR-20, required coverage marker removed |

## WP-05 exit criteria to test

| Exit criterion | Test coverage |
|---|---|
| Canonical serialization and hash computed twice over the same TIR are identical | Runner check 1 for every `ok: true` fixture: two `themis-lower --json` runs byte-identical and two `themis-lower --hash` runs identical; `RESULTS.md` records the determinism run |
| The hash input includes the canonicalization version and the TIR schema version | Runner check 1 verifies the digest record `canonicalization_version` equals the document emission tuple (no-import V1 `0.0.9`/`0.0.9` at published 0.0.10; external-reference fixtures `0.0.10`/`0.0.10`) and the version fields are present and agreed; normative hash input coverage stays in `scripts/tir_ref.py verify-dir spec/tir/fixtures` and `tir-check` |
| The round-trip corpus preserves behaviour and symbol IDs | Runner checks 3 and 4: printed canonical ANS equals `themis-parse --canonical` (target behaviour), re-lowering printed ANS yields byte-identical TIR and digest; check 5 compares TIR symbol IDs against `themis-parse --json` symbols and `expected.json` `symbols`; `roundtrip/record_pattern`, `roundtrip/enum_payload_match`, `roundtrip/record_literal_field`, `roundtrip/generic_record` cover the lossless 0.0.3 target fields |
| The same input yields the same TIR hash twice | Runner check 1 (`--hash` twice) and check 4 (hash after print and re-lower equals source hash) |
| The TIR of the same input is deterministic | Runner check 1 (two `--json` runs byte-identical) for all 28 roundtrip and 2 unsupported fixtures; check-fail fixtures also compared across two runs |
| Unsupported constructs carry a declared marker instead of a silent approximation | `unsupported/load_ext` and `unsupported/unload_ext` check `unsupported_construct` kind, construct value, unit type and exact `source_text`; `negative/tir_doc_unsupported_construct_bad` checks the validator rejects a construct outside `load`/`unload` |
