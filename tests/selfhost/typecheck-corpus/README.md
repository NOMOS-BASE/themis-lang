# Selfhost typecheck corpus (R6 acceptance base and selfhost evidence)

This directory holds the **R6 acceptance corpus** for the self-hosted compiler
type/borrow/capability checker: 59 fixtures (9 positive, 50 negative) that emit
registered diagnostics with spans. The original 40-case R6.0-R6.5 base is
preserved; R6.6 adds 19 cases (3 positive, 16 negative) for generic function
parameters/inference, trait and impl declarations, impl signature conformance,
trait-bound checks and same-module coherence overlap. It is independent of
[`tests/selfhost/corpus`](../corpus/) and its runner.

The trusted stage0 `themis-check` (the Rust type checker in
`compiler/crates/typeck`) is the oracle: `manifest.json` records its exact
diagnostic contract. The R6 self-hosted checker (`selfhost/compiler.themis`,
CLI `stage1 --json --check FILE`) is authorised against that contract and is
currently **59/59** (all 9 positives, 50/50 negatives) on both stage1 and the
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
| `manifest.json` | Case list: name, kind, program path, rule id, expected `ok`, exact sorted `diagnostic_codes`, code-to-category map, and positive build/run declaration. |
| `positive/*.themis` | Programs that must pass stage0 `themis-check` (`ok: true`, zero codes) and, where `run.build` is true, build and run with stage0 `themis-build` at the declared exit status. |
| `negative/*.themis` | Programs that must fail stage0 `themis-check` with exactly the recorded registered code(s). |
| `run_typecheck_corpus.py` | Deterministic runner: stage0 oracle or selfhost checker comparison (`--themis-check` override). |
| `RESULTS.json`, `RESULTS.md` | Deterministic stage0 oracle record: 59 cases, 59 passed, 0 failed (5 built and ran, 4 check-only). |
| `RESULTS-selfhost.json`, `RESULTS-selfhost.md` | Deterministic selfhost-checker evidence record: 59/59 against the stage0 oracle contract. |

## Cases

59 cases: 9 positive and 50 negative, exposing 36 distinct registered codes.
The negative set covers type mismatches, mutability, record field kinds, effect
sets, missing capability, capability rights and scope escape, capability
linearity, move/use-after-move, borrow aliasing and dangling references, atomic
place/tier, scope/task rules, conversion/propagate and return mismatch,
array/record/enum/tuple errors, and the R6.6 trait/impl/coherence/generic
families (trait bound missing/unsatisfied, impl signature mismatch including
missing/extra methods and effect mismatch, same-head and blanket overlap,
specialization same-head rejection, unknown impl trait/type, generic inference
conflict and unresolved return inference).

| Family | Positive | Negative cases |
|---|---|---|
| Types, operators, calls, returns, mutability, records, enums, arrays, tuples | `positive_types_records_enums_arrays_tuples` | `neg_type_mismatch_let`, `neg_operator_mismatch`, `neg_not_callable`, `neg_return_mismatch`, `neg_arity_mismatch`, `neg_immutable_assign`, `neg_record_unknown_field`, `neg_record_missing_field`, `neg_record_field_type`, `neg_enum_pattern_mismatch`, `neg_non_exhaustive_match`, `neg_array_size`, `neg_array_element_type`, `neg_tuple_element_type` |
| Effects and capabilities | `positive_effects_capabilities` | `neg_effect_outside_set`, `neg_capability_absent`, `neg_capability_rights_widen`, `neg_capability_right_absent`, `neg_capability_scope_escape`, `neg_capability_linear_leak` |
| Ownership, moves, borrows, linearity | `positive_ownership_borrow_linear` | `neg_use_after_move`, `neg_move_of_borrowed`, `neg_mutable_alias`, `neg_aliasing_violation`, `neg_dangling_reference` |
| Atomics, scopes, tasks | `positive_atomics`, `positive_scope_task` | `neg_atomic_tier_invalid`, `neg_atomic_place_not_atomic`, `neg_task_outside_scope`, `neg_data_race`, `neg_cancel_misuse` |
| Conversion, propagation, error model | `positive_conversion_propagate` | `neg_propagate_operand`, `neg_propagate_return_mismatch`, `neg_conversion_missing`, `neg_conversion_not_failure_path` |
| R6.6 traits, impls, coherence, generics | `positive_r66_trait_bound_satisfied`, `positive_r66_generic_impl_and_inference`, `positive_r66_specialization_select` | `neg_r66_bound_trait_missing`, `neg_r66_bound_not_satisfied`, `neg_r66_impl_bound_missing`, `neg_r66_trait_bound_missing`, `neg_r66_impl_signature_mismatch`, `neg_r66_impl_missing_method`, `neg_r66_impl_extra_method`, `neg_r66_impl_effects_mismatch`, `neg_r66_impl_sig_and_overlap`, `neg_r66_coh_overlap_same`, `neg_r66_coh_overlap_blanket`, `neg_r66_special_same_head`, `neg_r66_unknown_impl_trait`, `neg_r66_unknown_impl_type`, `neg_r66_generic_conflicting`, `neg_r66_generic_unresolved` |

The five positives with `run.build: true` are built and executed by stage0
`themis-build`. `positive_scope_task` is check-only because the native backend
rejects the `CancelToken` enum (`LLVM-E-ABI: unresolved enum declaration
CancelToken`); the three R6.6 positives are check-only declaration/generic
acceptance fixtures without a `themis_main` entry. The manifest records each
reason.

## Recorded selfhost-check evidence (2 January 2027, working tree at HEAD `3daf2d3` plus the R6.6 slice)

- Selfhost source: `selfhost/compiler.themis` aggregate sha256
  `7f3dba60deea1c365fef6dbd5774753bd35e8ce3aacf37b1aeddb5f9fb3308b5`
  (369,295 bytes; `scripts/build_selfhost.py --check` ok, 7 fragments).
- Stage1 checker (`/tmp/r66build/stage1`, sha256
  `8a11ab47a34e4c1335265ddf5e779e729ea61d9ba16d2c855ceee6d4742fcda9`):
  `RESULTS-selfhost.json` / `.md` — **59 passed, 0 failed** (9 positive,
  50 negative; 5 built and ran, 4 check-only).
- Stage2 fixed-point checker (`/tmp/r66build/stage2`, sha256
  `63822c6d6fbec3be0e8e458a345886f1ef78d882664c64b2fb3b62d745db7a6f`):
  same runner with `--themis-check /tmp/r66build/stage2 --no-build --no-write`
  — **59 passed, 0 failed** (9 positive, 50 negative; 5 built and ran, 4
  check-only). Stage2 was built from stage1's TIR for the updated compiler
  source; stage1==stage2 TIR (24,810,615 bytes) and stage2==stage3 object are
  byte-identical.
- Both checker runs were on a dirty tree that also carried other task work; the
  R6.6 compiler source is the seven-fragment Option A aggregate above. The
  binaries are generated bootstrap artifacts, not committed; their hashes
  identify the evidence run and are not reproducible-build promises.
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
  `end_line` and `end_col`;
- for positives, `codes` is empty and `ok` is true.

The corpus compares codes, code-to-category mapping, registry validity and
span presence. It does not compare diagnostic text (`expected`, `actual`,
`constraints`, `rendered`) or the exact byte/line values of spans; those are
later R6 parity targets. The `themis-check --json` envelope also carries
`compile_time_budgets`, `monomorphization_caps`, `impl_selection`,
`modules` and `specializations`; the typecheck corpus does not require an R6
checker to reproduce those metadata fields.

## Notes and limits

- The 59/59 result is acceptance against this bounded corpus, not a full V1
  borrow/lifetime/effect/coherence checker claim. R6.3-R6.5 implement local
  move/borrow/capability/linear, structured-scope/sibling-task and
  propagation/conversion rules needed by the corpus. R6.6 adds a bounded
  single-module slice for generic function parameters/inference, trait and
  impl declaration checks, impl signature conformance, trait-bound checks and
  same-module overlap coherence (including strict `impl special` ordering).
  `COH-ORPHAN` (needs multi-module input) and `COH-GEN-OVERLAP` (generation
  reload API, not emitted by single-source `themis-check`) remain outside the
  slice; trait/impl method bodies, generic record/enum types,
  monomorphization caps and const-evaluation budgets are also not checked.
  General region/lifetime inference, task/join escape, conversion
  ambiguities/chains/blankets and panic classification remain outside it.
- The selfhost checker emits bootstrap-scope registered diagnostics with spans;
  the corpus compares codes, categories, registry validity and span presence,
  not diagnostic text or exact span byte/line values. The stage0 oracle still
  owns the full registry and effect/coherence analysis.
- Passing the corpus with stage0 alone says nothing about the selfhost checker;
  use the `--themis-check` run above or the recorded `RESULTS-selfhost.*`.
- The 50 negatives are the requested bounded set; they are not the whole V1
  diagnostic registry. See the R6 plan for the additional `TYP-*`, `CAP-*`,
  `BRW-*`, `RGN-*`, `SCP-*`, `ERR-*` and `COH-*` codes that a later R6 phase
  must cover.
- Negative cases are single-file single-module programs; cross-module builds,
  trait/impl coherence and monomorphization budgets are outside this corpus.
- `neg_atomic_place_not_atomic` records `TYP-MISMATCH` (place is not
  `atomic T`) while `neg_atomic_tier_invalid` records the parser-level
  `SYN-ATOMIC-TIER-INVALID`; `neg_task_outside_scope` records the parser-level
  `SYN-TASK-OUTSIDE-SCOPE` rather than `SCP-TASK-ESCAPE`.
