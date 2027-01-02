# Selfhost typecheck corpus (R6 acceptance base and selfhost evidence)

This directory holds the **R6 acceptance corpus** for the self-hosted compiler
type/borrow/capability checker: 81 fixtures (16 positive, 65 negative) that emit
registered diagnostics with spans. The original 40-case R6.0-R6.5 base is
preserved; R6.6 adds 41 cases (10 positive, 31 negative): generic function
parameters/inference, trait and impl declarations, impl signature conformance,
trait-bound checks, same-module and cross-module coherence overlap, `COH-ORPHAN`
via multi-module bundles, trait/impl method bodies, and generic record/enum
declarations and nominal type arguments. R6.7 keeps the 81 cases and adds exact
diagnostic parity for a marked subset (19 single-file negatives covering 10
codes), seven-field span parity for the 5 multi-module negatives via
`// @themis-file` bundle markers, and the `check_span_sidecar.py` validator for
selfhost TIR function-span sidecars. It is independent of
[`tests/selfhost/corpus`](../corpus/) and its runner.

The trusted stage0 `themis-check` (the Rust type checker in
`compiler/crates/typeck`) is the oracle: `manifest.json` records its exact
diagnostic contract. The R6 self-hosted checker (`selfhost/compiler.themis`,
CLI `stage1 --json --check FILE`) is authorised against that contract and is
currently **81/81** (all 16 positives, 65/65 negatives) on both stage1 and the
stage2 fixed-point compiler, including exact diagnostic parity on the 19 marked
fixtures and span parity on the 5 multi-module negatives. See
[docs/design/selfhost-typecheck-plan.md](../../../docs/design/selfhost-typecheck-plan.md)
for the R6 architecture, rule-to-diagnostic mapping, analysis approach and
declared limits (including the R6.6 and R6.7 slices in sections 3.6-3.7).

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
| `manifest.json` | Case list: name, kind, `program` (or `programs` for multi-module cases), rule id, expected `ok`, exact sorted `diagnostic_codes`, code-to-category map, positive build/run declaration, and R6.7 parity metadata (`parity: "exact"` + `expected_diagnostics`, or `span_parity: true` + `expected_spans`). |
| `positive/*.themis` | Single-file programs that must pass stage0 `themis-check` (`ok: true`, zero codes) and, where `run.build` is true, build and run with stage0 `themis-build` at the declared exit status. |
| `positive/<case>/a.themis`, `b.themis` | Multi-module positive programs (both files passed to stage0; concatenated for the selfhost checker). |
| `negative/*.themis` | Single-file programs that must fail stage0 `themis-check` with exactly the recorded registered code(s). |
| `negative/<case>/a.themis`, `b.themis` | Multi-module negative programs (cross-module orphan/overlap/signature cases). |
| `run_typecheck_corpus.py` | Deterministic runner: stage0 oracle or selfhost checker comparison (`--themis-check` override). Stage0 receives repo-relative paths; selfhost receives one marked bundle (`// @themis-file <path>` before each file) so per-file spans match stage0. Enforces `parity: exact` full-diagnostic equality and `span_parity` seven-field spans in addition to code/category/registry checks. |
| `check_span_sidecar.py` | R6.7 validator for `themis.selfhost_span_table.v1`: checks exact keys, module/source/TIR metadata, row order/ids/display names against TIR functions, span bounds/line/col against `--source`, and the `fn`...`end` slice. |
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
instead of `"program"`. Stage0 `themis-check` receives the repo-relative original
files; the selfhost checker receives a marked temporary bundle (a
`// @themis-file <path>` comment before each file) because its CLI still takes
one source path. The selfhost checker maps bundle offsets back to per-file
byte/line/column and file path, so the 5 multi-module negative fixtures have
exact seven-field span parity with stage0 (`span_parity: true`).

**R6.7 diagnostic parity subset:** 19 single-file fixtures carry
`"parity": "exact"` and full `expected_diagnostics` captured from stage0. The
runner compares the complete diagnostic list: `actual`, `category`, `code`,
`constraints`, `expected`, `related`, `remediation`, `rendered`,
`schema_version`, `severity`, `span` (all seven fields) and `subject`. The
subset covers 10 codes: `TYP-MISMATCH` (let initializer and record field),
`TYP-RETURN-MISMATCH` (return, impl body and generic enum variant),
`TYP-UNKNOWN-FIELD` (field access), `TYP-PATTERN-MISMATCH` (boolean pattern),
`TYP-NON-EXHAUSTIVE-MATCH` (base and generic enum), `TYP-TRAIT-BOUND-NOT-SATISFIED`
(trait/function/impl bound existence), `TYP-UNKNOWN-TYPE` (unknown impl trait
and `for` type), `TYP-ARITY-MISMATCH` (generic record/enum arity),
`TYP-IMPL-SIGNATURE-MISMATCH` (extra method) and `TYP-CONFLICTING-INFERENCE`.
The other 62 cases keep code/category/registry/span-presence checks; their
structured parity fields are defaulted (`expected: []`, `constraints: []`,
`related: []`, `remediation: null`, `subject: null`, `actual` = internal
message) pending further parity work. Diagnostic array order is not sorted by
stage0's `(file, start_byte, end_byte, code)` key, so multi-diagnostic ordering
is still a parity target.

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

## Recorded selfhost-check evidence (2 January 2027, S38 Patch A re-record)

- Selfhost source: `selfhost/compiler.themis` aggregate sha256
  `c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679`
  (406,185 bytes / 6,257 lines / 860 declarations; `scripts/build_selfhost.py
  --check` ok, 7 fragments). S38 Patch A (commit `8536f7a4`) is in
  `selfhost/src/50_checker.themis` (113,621 B, sha256 `80c96fab...`).
- Stage1 checker (the S38 build from the canonical suite's kept work directory,
  sha256 `7c512a9c4fea374ee2f0351fefc38ad1d3ab5103c2d4ab544096376718d49793`):
  `RESULTS-selfhost.json` / `.md` — **81 passed, 0 failed** (16 positive,
  65 negative; 5 built and ran, 11 check-only; 19 exact-parity cases and 5
  multi-module span-parity cases included) in 2.36 s, max RSS 60,342,272 B.
- Stage2 fixed-point checker (sha256
  `a58cb30b2413a99b5707ce586530dc2f8f8ca2aba4a4a96db88930e165568b83`):
  same runner with `--themis-check <stage2> --no-build --no-write
  --checker-kind selfhost --results-basename RESULTS-selfhost`
  — **81 passed, 0 failed** (16 positive, 65 negative; 5 built and ran, 11
  check-only) in 2.40 s, max RSS 60,522,496 B. Stage2 was built from stage1's
  TIR for the S38 compiler source; stage1==stage2 TIR (26,433,726 bytes, sha256
  `524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f`, `tir-check`
  digest `227ced8d3a6f392ac9a7dff58f489dfebbaea57e3415b47cf8bf3d075121063d`) and
  stage2==stage3 object (15,058,168 bytes, sha256
  `437bbb179380908f2791bdc435b0c956f98e229c1a7dcf5e444de34beffe7877`) are
  byte-identical.
- S38 Patch A safety behavior: `check_program` on malformed input now returns
  clean JSON exit 0 with `SYN-EXPECTED-TOKEN` (`examples/invalid.themis`),
  `SYN-UNTERMINATED-STRING`
  (`tests/selfcontained/option_a/neg_string_unterminated.themis`) and
  `SYN-DISALLOWED-TOKEN` (generated `ret @`); `ret =` gives `SYN-EXPECTED-EXPR`;
  no case SIGSEGVs. `compile_program` is unchanged (`ERROR: SYN`, exit 1, no
  output) and valid-module TIR is unchanged. The 81-case manifest and all
  expectations are unchanged: no fixture pins a pre-Patch-A SYN diagnostic, so
  no expectation was edited or weakened. The stage0-oracle record
  `RESULTS.{json,md}` remains byte-identical **81 passed, 0 failed**.
- Self-compile span sidecar (`--span-table`): 860 function rows for
  `selfhost/compiler.themis`; stage1==stage2 sidecar byte-identical (149,416
  bytes, sha256
  `d0d68caf35a0f3ffc2ecf69093ece1d619970bc47cb4920fa8025e7343cb6453`); both
  sidecars validate with `check_span_sidecar.py` (`ok: true`, 860 rows) against
  their TIR and source; TIR output is byte-identical with and without
  `--span-table`.
- The selfhost stage1/stage2 checker runs are clean-tree measurements (stage1
  at clean `c06713de`, stage2 at clean `3fe125aa`; the binaries were built from
  the `8536f7a4` source); the compiler source is the seven-fragment Option A
  aggregate above.
  Generated binaries/sidecars are not committed; hashes identify the evidence
  run and are not reproducible-build promises.
- Clean S38 records: canonical suite **447/447** at `8536f7a4` (`RESULTS`
  committed `27b7f361`; 358.54 s, stage1 self-compile peak RSS
  1,913,847,808 B / 29.627 s, runner max RSS 2,477,031,424 B; preflight free 62%
  / swap 1,414.06 MB / load1 2.71), full-language corpus **340/340** at
  `3fe125aa` (`RESULTS` committed `0afbae6f`; 197.66 s, stage1 self-compile peak
  RSS 2,477,080,576 B / 28.728 s, runner max RSS 2,477,096,960 B; preflight
  free 57% / swap 1,390.06 MB / load1 3.14) and workspace bridge **16/16** at
  `400394e4` (`RESULTS` committed `c06713de`; 77.25 s, max RSS 2,475,425,792 B;
  preflight free 59% / swap 1,390.06 MB / load1 3.51; workspace TIR unchanged
  9,238 B sha256 `1931b3dd...`). Swap did not grow during any run and no child
  was killed by a signal.
- Pre-Patch-A evidence (history, old 404,716-byte source aggregate
  `145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`): stage1
  binary `2c683d29...`, stage2 binary `c1e2c57d...`, TIR
  `aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2`
  (26,397,790 bytes), object
  `581d83e0719f5a0058998e9ff9d69d6c730c111ddd2957a8374f27e0f9432e1f`
  (15,025,832 bytes), sidecar `e356442d...` (149,416 bytes), canonical
  `9830f5c`/`RESULTS` `6c64aa8`, corpus `1daf7a2`/`RESULTS` `20decc6`,
  workspace `6c64aa8`/`RESULTS` `1daf7a2`. The pre-Patch-A TIR reproduces only
  the old source; the S38 values above are the current measured records.
- `tests/selfhost/launcher-regression/run_launcher_regression.py` passes 5/5:
  `--json --check` is length-bounded (non-NUL-terminated false envelope with an
  out-of-bounds `"ok":true` tail exits 1; in-bounds `"ok":true` exits 0), and
  duplicate `--memory-limit` flags are last-value-wins. `--span-table` is
  rejected with `--check`.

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
  caps, const-evaluation budgets, forward nominal type declarations and
  multi-module imports/interface tables are also not checked. R6.7 adds exact
  diagnostic fields/rendered text/seven-field spans for 19 marked fixtures and
  exact seven-field spans for the 5 multi-module negatives; for the other 62
  cases structured parity fields are defaulted and diagnostic text/exact spans
  are not yet compared, and multi-diagnostic ordering is not yet stage0-sorted.
  General region/lifetime inference, task/join escape, conversion
  ambiguities/chains/blankets and panic classification remain outside it.
- The selfhost checker emits bootstrap-scope registered diagnostics with spans;
  the corpus compares codes, categories, registry validity and span presence
  for all cases, plus exact diagnostic parity/span parity on the marked R6.7
  subset. The stage0 oracle still owns the full registry and effect/coherence
  analysis.
- The R6.7 TIR sidecar is a separate `themis.selfhost_span_table.v1` record:
  function rows (`fN` -> `fn`..`end`) only, no block/instruction/terminator rows,
  no ECMA-426 generated-line map or DWARF projection, and not the ABI
  `themis.span_table.v1`; validator: `check_span_sidecar.py --tir ... --sidecar
  ... --source ...`. `selfhost/launcher.c`'s worker stack is 128 MiB after the
  R6.7 compiler state/code growth (TIR output bytes are unchanged).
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
