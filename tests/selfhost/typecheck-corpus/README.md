# Selfhost typecheck corpus (R6 acceptance base and selfhost evidence)

This directory holds the **R6 acceptance corpus** for the self-hosted compiler
type/borrow/capability checker: 81 fixtures (16 positive, 65 negative) that emit
registered diagnostics with spans. The original 40-case R6.0-R6.5 base is
preserved; R6.6 adds 41 cases (10 positive, 31 negative): generic function
parameters/inference, trait and impl declarations, impl signature conformance,
trait-bound checks, same-module and cross-module coherence overlap, `COH-ORPHAN`
via multi-module bundles, trait/impl method bodies, and generic record/enum
declarations and nominal type arguments. It is independent of
[`tests/selfhost/corpus`](../corpus/) and its runner.

The trusted stage0 `themis-check` (the Rust type checker in
`compiler/crates/typeck`) is the oracle: `manifest.json` records its exact
diagnostic contract. The R6 self-hosted checker (`selfhost/compiler.themis`,
CLI `stage1 --json --check FILE`) is authorised against that contract and is
currently **81/81** (all 16 positives, 65/65 negatives) on both stage1 and the
stage2 fixed-point compiler. See
[docs/design/selfhost-typecheck-plan.md](../../../docs/design/selfhost-typecheck-plan.md)
for the R6 architecture, rule-to-diagnostic mapping, analysis approach and
declared limits (including the R6.6 slice in section 3.6).

## Run

From the repository root:

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py
```

Options: `--themis-check PATH` and `--themis-build PATH` overrides,
`--checker-kind stage0|selfhost`, `--checker-label LABEL`, `--checker-note
NOTE`, `--results-basename NAME`, `--no-build` (require existing release
binaries), `--no-run` (skip positive build/run checks; check only),
`--no-write` (do not rewrite the results files), `--json` (print the
deterministic result record as JSON).

Run the selfhost checker against the same manifest (positive executable checks
still use stage0 `themis-build`):

```
python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py \
  --themis-check <stage1-or-stage2> --no-build \
  --checker-kind selfhost --checker-label "selfhost checker (stage1)" \
  --results-basename RESULTS-selfhost
```

The record labels the actual checker (kind, label, binary basename and
SHA-256, and for selfhost runs the `selfhost/compiler.themis` SHA-256); the
`stage0` block is always the oracle contract, not the executor.

By default the runner builds `themis-check` and, only when a positive case
declares `run.build: true`, `themis-build` in release through
`cargo build --release --manifest-path compiler/Cargo.toml -p ...`. It uses the
Python 3 standard library only.

The runner writes deterministic `RESULTS.json` and `RESULTS.md` next to this
file: sorted keys, manifest case order, no timestamps, durations or absolute
paths. A repeated run on the same tree yields byte-identical result files.

## Layout

| Path | Purpose |
|---|---|
| `manifest.json` | Case list: name, kind, `program` (or `programs` for multi-module cases), rule id, expected `ok`, exact sorted `diagnostic_codes`, code-to-category map, and positive build/run declaration. |
| `positive/*.themis` | Single-file programs that must pass stage0 `themis-check` (`ok: true`, zero codes) and, where `run.build` is true, build and run with stage0 `themis-build` at the declared exit status. |
| `positive/<case>/a.themis`, `b.themis` | Multi-module positive programs (both files passed to stage0; concatenated for the selfhost checker). |
| `negative/*.themis` | Single-file programs that must fail stage0 `themis-check` with exactly the recorded registered code(s). |
| `negative/<case>/a.themis`, `b.themis` | Multi-module negative programs (cross-module orphan/overlap/signature cases). |
| `run_typecheck_corpus.py` | Deterministic runner: stage0 oracle or selfhost checker comparison (`--themis-check` override); multi-module cases are passed as multiple paths to stage0 and as one temporary bundle to the selfhost checker. |
| `RESULTS.json`, `RESULTS.md` | Deterministic stage0 oracle record: 81 cases, 81 passed, 0 failed (5 built and ran, 11 check-only). |
| `RESULTS-selfhost.json`, `RESULTS-selfhost.md` | Deterministic selfhost-checker evidence record: 81/81 against the stage0 oracle contract. |

## Cases

81 cases: 16 positive and 65 negative, exposing 37 distinct registered codes.
The negative set covers type mismatches, mutability, record field kinds, effect
sets, missing capability, capability rights and scope escape, capability
linearity, move/use-after-move, borrow aliasing and dangling references, atomic
place/tier, scope/task rules, conversion/propagate and return mismatch,
array/record/enum/tuple errors, and the R6.6 trait/impl/coherence/generic
families (trait bound missing/unsatisfied, impl signature mismatch including
missing/extra methods and effect mismatch, same-head and blanket overlap,
specialization same-head rejection, cross-module overlap and signature mismatch,
orphan foreign-trait/foreign-type and blanket cases, impl body return/effect
errors, generic inference conflict and unresolved return inference, generic
record/enum arity and field errors, generic enum payload/pattern/exhaustiveness
errors and unsatisfied generic-record trait bounds).

**Multi-module cases** use `"programs": ["a.themis", "b.themis"]` in the manifest
instead of `"program"`. Stage0 `themis-check` receives the original files (so its
diagnostics carry per-file spans); the selfhost checker receives a concatenated
source bundle in a temporary file because its CLI still takes one source path.
Selfhost spans for those cases are bundle-relative and are not exact-parity
compared with stage0's spans.

| Family | Positive | Negative cases |
|---|---|---|
| Types, operators, calls, returns, mutability, records, enums, arrays, tuples | `positive_types_records_enums_arrays_tuples` | `neg_type_mismatch_let`, `neg_operator_mismatch`, `neg_not_callable`, `neg_return_mismatch`, `neg_arity_mismatch`, `neg_immutable_assign`, `neg_record_unknown_field`, `neg_record_missing_field`, `neg_record_field_type`, `neg_enum_pattern_mismatch`, `neg_non_exhaustive_match`, `neg_array_size`, `neg_array_element_type`, `neg_tuple_element_type` |
| Effects and capabilities | `positive_effects_capabilities` | `neg_effect_outside_set`, `neg_capability_absent`, `neg_capability_rights_widen`, `neg_capability_right_absent`, `neg_capability_scope_escape`, `neg_capability_linear_leak` |
| Ownership, moves, borrows, linearity | `positive_ownership_borrow_linear` | `neg_use_after_move`, `neg_move_of_borrowed`, `neg_mutable_alias`, `neg_aliasing_violation`, `neg_dangling_reference` |
| Atomics, scopes, tasks | `positive_atomics`, `positive_scope_task` | `neg_atomic_tier_invalid`, `neg_atomic_place_not_atomic`, `neg_task_outside_scope`, `neg_data_race`, `neg_cancel_misuse` |
| Conversion, propagation, error model | `positive_conversion_propagate` | `neg_propagate_operand`, `neg_propagate_return_mismatch`, `neg_conversion_missing`, `neg_conversion_not_failure_path` |
| R6.6 traits, impls, coherence, generics (first slice) | `positive_r66_trait_bound_satisfied`, `positive_r66_generic_impl_and_inference`, `positive_r66_specialization_select` | `neg_r66_bound_trait_missing`, `neg_r66_bound_not_satisfied`, `neg_r66_impl_bound_missing`, `neg_r66_trait_bound_missing`, `neg_r66_impl_signature_mismatch`, `neg_r66_impl_missing_method`, `neg_r66_impl_extra_method`, `neg_r66_impl_effects_mismatch`, `neg_r66_impl_sig_and_overlap`, `neg_r66_coh_overlap_same`, `neg_r66_coh_overlap_blanket`, `neg_r66_special_same_head`, `neg_r66_unknown_impl_trait`, `neg_r66_unknown_impl_type`, `neg_r66_generic_conflicting`, `neg_r66_generic_unresolved` |
| R6.6 multi-module coherence, impl bodies, orphan (a.themis + b.themis cases) | `positive_r66_orphan_local_type_accept`, `positive_r66_orphan_local_trait_accept` | `neg_r66_orphan_foreign_trait_foreign_type`, `neg_r66_orphan_foreign_trait_primitive`, `neg_r66_orphan_blanket_foreign_trait`, `neg_r66_cross_module_overlap`, `neg_r66_cross_module_impl_signature`; plus single-file `neg_r66_impl_body_return_mismatch`, `neg_r66_impl_body_effect` |
| R6.6 generic nominal records/enums and bounds | `positive_r66_generic_record`, `positive_r66_generic_record_fn`, `positive_r66_generic_enum`, `positive_r66_generic_enum_let_infer`, `positive_r66_generic_bound` | `neg_r66_generic_record_field_mismatch`, `neg_r66_generic_record_arity`, `neg_r66_generic_enum_arity`, `neg_r66_generic_unknown_field`, `neg_r66_generic_enum_variant_mismatch`, `neg_r66_generic_enum_non_exhaustive`, `neg_r66_generic_enum_wrong_pattern`, `neg_r66_generic_bound_unmet` |

The five positives with `run.build: true` are built and executed by stage0
`themis-build`. `positive_scope_task` is check-only because the native backend
rejects the `CancelToken` enum (`LLVM-E-ABI: unresolved enum declaration
CancelToken`); the seven R6.6 declaration/generic/orphan positives are check-only
acceptance fixtures without a `themis_main` entry. The manifest records each
reason.

## Recorded selfhost-check evidence (2 January 2027, continuation slice after v0.5.0)

- Selfhost source: `selfhost/compiler.themis` aggregate sha256
  `368c66d81238aa7850672370659d8fcab7859246c78ab171ece3cf1cade7f45a`
  (385,620 bytes; `scripts/build_selfhost.py --check` ok, 7 fragments).
- Stage1 checker (`/tmp/r66build/stage1`, sha256
  `5c4f423a6daf27f611ed0983ad9ca4b22174cdbf90f10f8141d26414c18cf33e`):
  `RESULTS-selfhost.json` / `.md` — **81 passed, 0 failed** (16 positive,
  65 negative; 5 built and ran, 11 check-only).
- Stage2 fixed-point checker (`/tmp/r66build/stage2`, sha256
  `6820a7c0b646c98234b36ab94ba8c0f235376f30568ec53fb8ff56ab1dd35116`):
  same runner with `--themis-check /tmp/r66build/stage2 --no-build --no-write`
  — **81 passed, 0 failed** (16 positive, 65 negative; 5 built and ran, 11
  check-only). Stage2 was built from stage1's TIR for the updated compiler
  source; stage1==stage2 TIR (25,480,539 bytes, sha256
  `4b6c87a6b02f1309f148966a378d87236eeacebe3e45c84b7742cafdf315dd7f`) and
  stage2==stage3 object (14,476,520 bytes, sha256
  `d14f5702762fb4fb3f5a22b4a8d73e3de3c69fe3ef29b2b7f95c0ae9866d430f`) are
  byte-identical.
- The selfhost checker runs on a dirty tree that also carried other task work;
  the R6.6 continuation compiler source is the seven-fragment Option A aggregate
  above. The binaries are generated bootstrap artifacts, not committed; their
  hashes identify the evidence run and are not reproducible-build promises.
- The stage0-oracle record `RESULTS.{json,md}` reports **81 passed, 0 failed**
  (5 built and ran, 11 check-only). `tests/selfhost/corpus` reports **340/340**
  and the canonical selfhost suite **447/447** with `--no-write`; see the R6
  plan and coverage 11C for the full gate list.
- `tests/selfhost/launcher-regression/run_launcher_regression.py` passes 5/5:
  `--json --check` is length-bounded (non-NUL-terminated false envelope with an
  out-of-bounds `"ok":true` tail exits 1; in-bounds `"ok":true` exits 0), and
  duplicate `--memory-limit` flags are last-value-wins.

## Acceptance contract for the R6 selfhost checker

Using this runner with `--themis-check <selfhost-check-binary>` (or replacing
the stage0 binary path) is the comparison procedure. A case passes when:

- the check is deterministic across two runs (identical stdout bytes and exit
  code);
- the JSON document `schema_version` equals the registry schema version
  (`spec/diagnostics/registry.json`, currently `1.2`);
- `ok` equals the manifest expectation and the exit code is `0` for a positive
  and `1` for a negative;
- for negatives, the sorted `diagnostic_codes` equal the manifest `codes`
  exactly, and every observed diagnostic has a registered code, the registry
  category and severity, a matching diagnostic `schema_version`, and a `span`
  object carrying `file`, `start_byte`, `end_byte`, `start_line`, `start_col`,
  `end_line` and `end_col` (for multi-module selfhost runs the span is
  bundle-relative, and exact span values are not compared);
- for positives, `codes` is empty and `ok` is true.

The corpus compares codes, code-to-category mapping, registry validity and
span presence. It does not compare diagnostic text (`expected`, `actual`,
`constraints`, `rendered`) or the exact byte/line values of spans; those are
later R6 parity targets. The `themis-check --json` envelope also carries
`compile_time_budgets`, `monomorphization_caps`, `impl_selection`,
`modules` and `specializations`; the typecheck corpus does not require an R6
checker to reproduce those metadata fields.

## Notes and limits

- The 81/81 result is acceptance against this bounded corpus, not a full V1
  borrow/lifetime/effect/coherence checker claim. R6.3-R6.5 implement local
  move/borrow/capability/linear, structured-scope/sibling-task and
  propagation/conversion rules needed by the corpus. R6.6 adds a bounded slice
  for generic function parameters/inference, trait and impl declaration checks,
  impl signature conformance, trait/impl method bodies, trait-bound checks,
  same-module and multi-module bundle coherence (including `COH-ORPHAN` and
  strict `impl special` ordering), and generic record/enum declarations and
  nominal type arguments. `COH-GEN-OVERLAP` (generation reload API, not emitted
  by single-source `themis-check`) remains outside the slice; monomorphization
  caps, const-evaluation budgets, forward nominal type declarations,
  multi-module imports/interface tables and exact diagnostic-text/span parity
  are also not checked. General region/lifetime inference, task/join escape,
  conversion ambiguities/chains/blankets and panic classification remain outside
  it.
- The selfhost checker emits bootstrap-scope registered diagnostics with spans;
  the corpus compares codes, categories, registry validity and span presence,
  not diagnostic text or exact span byte/line values. The stage0 oracle still
  owns the full registry and effect/coherence analysis.
- Passing the corpus with stage0 alone says nothing about the selfhost checker;
  use the `--themis-check` run above or the recorded `RESULTS-selfhost.*`.
- The 65 negatives are the requested bounded set; they are not the whole V1
  diagnostic registry. See the R6 plan for the additional `TYP-*`, `CAP-*`,
  `BRW-*`, `RGN-*`, `SCP-*`, `ERR-*` and `COH-*` codes that a later R6 phase
  must cover.
- Most negative cases are single-file single-module programs; seven R6.6 cases
  are multi-module (`programs` in the manifest). Cross-module imports/interface
  tables, generation/reload coherence and monomorphization/const-evaluation
  budgets are outside this corpus.
- `neg_atomic_place_not_atomic` records `TYP-MISMATCH` (place is not
  `atomic T`) while `neg_atomic_tier_invalid` records the parser-level
  `SYN-ATOMIC-TIER-INVALID`; `neg_task_outside_scope` records the parser-level
  `SYN-TASK-OUTSIDE-SCOPE` rather than `SCP-TASK-ESCAPE`.
