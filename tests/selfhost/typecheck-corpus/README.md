# Selfhost typecheck corpus (R6 acceptance base and selfhost evidence)

This directory holds the **R6 acceptance corpus** for the self-hosted compiler
type/borrow/capability checker: 40 fixtures (6 positive, 34 negative) that emit
registered diagnostics with spans. It is independent of
[`tests/selfhost/corpus`](../corpus/) and its runner.

The trusted stage0 `themis-check` (the Rust type checker in
`compiler/crates/typeck`) is the oracle: `manifest.json` records its exact
diagnostic contract. The R6 self-hosted checker (`selfhost/compiler.themis`,
CLI `stage1 --json --check FILE`) is authorised against that contract and is
currently **40/40** (all 6 positives, 34/34 negatives) on both stage1 and the
stage2 fixed-point compiler. See
[docs/design/selfhost-typecheck-plan.md](../../../docs/design/selfhost-typecheck-plan.md)
for the R6 architecture, rule-to-diagnostic mapping, analysis approach and
declared limits.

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
| `RESULTS.json`, `RESULTS.md` | Deterministic stage0 oracle record: 40 cases, 40 passed, 0 failed (5 built and ran, 1 check-only). |
| `RESULTS-selfhost.json`, `RESULTS-selfhost.md` | Deterministic selfhost-checker evidence record: 40/40 against the stage0 oracle contract. |

## Cases

40 cases: 6 positive and 34 negative. The negative set covers type mismatches,
mutability, record field kinds, effect sets, missing capability, capability
rights and scope escape, capability linearity, move/use-after-move, borrow
aliasing and dangling references, atomic place/tier, scope/task rules,
conversion/propagate and return mismatch, and array/record/enum/tuple errors.

| Family | Positive | Negative cases |
|---|---|---|
| Types, operators, calls, returns, mutability, records, enums, arrays, tuples | `positive_types_records_enums_arrays_tuples` | `neg_type_mismatch_let`, `neg_operator_mismatch`, `neg_not_callable`, `neg_return_mismatch`, `neg_arity_mismatch`, `neg_immutable_assign`, `neg_record_unknown_field`, `neg_record_missing_field`, `neg_record_field_type`, `neg_enum_pattern_mismatch`, `neg_non_exhaustive_match`, `neg_array_size`, `neg_array_element_type`, `neg_tuple_element_type` |
| Effects and capabilities | `positive_effects_capabilities` | `neg_effect_outside_set`, `neg_capability_absent`, `neg_capability_rights_widen`, `neg_capability_right_absent`, `neg_capability_scope_escape`, `neg_capability_linear_leak` |
| Ownership, moves, borrows, linearity | `positive_ownership_borrow_linear` | `neg_use_after_move`, `neg_move_of_borrowed`, `neg_mutable_alias`, `neg_aliasing_violation`, `neg_dangling_reference` |
| Atomics, scopes, tasks | `positive_atomics`, `positive_scope_task` | `neg_atomic_tier_invalid`, `neg_atomic_place_not_atomic`, `neg_task_outside_scope`, `neg_data_race`, `neg_cancel_misuse` |
| Conversion, propagation, error model | `positive_conversion_propagate` | `neg_propagate_operand`, `neg_propagate_return_mismatch`, `neg_conversion_missing`, `neg_conversion_not_failure_path` |

The five positives with `run.build: true` are built and executed by stage0
`themis-build`. `positive_scope_task` is check-only because the native backend
rejects the `CancelToken` enum (`LLVM-E-ABI: unresolved enum declaration
CancelToken`); the manifest records that reason.

## Recorded selfhost-check evidence (1 January 2027, working tree at HEAD `d70d32e`)

- Selfhost source: `selfhost/compiler.themis` aggregate sha256
  `12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`
  (321,855 bytes; `scripts/build_selfhost.py --check` ok, 6 fragments).
- Stage1 checker (`/tmp/pa/stage1`, sha256
  `3e291be65b811d8aa46da3f1931698037bc3b0187578cb0853b6c7382067b86d`):
  `RESULTS-selfhost.json` / `.md` — **40 passed, 0 failed** (6 positive,
  34 negative; 5 built and ran, 1 check-only).
- Stage2 fixed-point checker (`/tmp/pa/r6_stage2`, sha256
  `5057852f45805dc876bc01cafac23c67facde994d7a5006b28165caecfa19ca6`):
  same runner with `--themis-check /tmp/pa/r6_stage2 --no-build --no-write`
  — **40 passed, 0 failed** (6 positive, 34 negative; 5 built and ran, 1
  check-only).
- Both runs were on a dirty tree; the compiler source was unchanged after
  `64cf2ef` (`git log -1 -- selfhost/compiler.themis`). The binaries are
  generated bootstrap artifacts, not committed; their hashes identify the
  evidence run and are not reproducible-build promises.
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

- The 40/40 result is acceptance against this bounded corpus, not a full V1
  borrow/lifetime/effect/coherence checker claim. R6.3-R6.5 implement local
  move/borrow/capability/linear, structured-scope/sibling-task and
  propagation/conversion rules needed by the corpus; general region/lifetime
  inference, task/join escape, conversion ambiguities/chains/blankets, panic
  classification, traits/impls and monomorphization remain outside it.
- The selfhost checker emits bootstrap-scope registered diagnostics with spans;
  the corpus compares codes, categories, registry validity and span presence,
  not diagnostic text or exact span byte/line values. The stage0 oracle still
  owns the full registry and effect/coherence analysis.
- Passing the corpus with stage0 alone says nothing about the selfhost checker;
  use the `--themis-check` run above or the recorded `RESULTS-selfhost.*`.
- The 34 negatives are the requested bounded set; they are not the whole V1
  diagnostic registry. See the R6 plan for the additional `TYP-*`, `CAP-*`,
  `BRW-*`, `RGN-*`, `SCP-*`, `ERR-*` and `COH-*` codes that a later R6 phase
  must cover.
- Negative cases are single-file single-module programs; cross-module builds,
  trait/impl coherence and monomorphization budgets are outside this corpus.
- `neg_atomic_place_not_atomic` records `TYP-MISMATCH` (place is not
  `atomic T`) while `neg_atomic_tier_invalid` records the parser-level
  `SYN-ATOMIC-TIER-INVALID`; `neg_task_outside_scope` records the parser-level
  `SYN-TASK-OUTSIDE-SCOPE` rather than `SCP-TASK-ESCAPE`.
