# Diagnostics conformance results

## Recorded run

- Date: 2027-01-01 (Asia/Ho_Chi_Minh), diagnostics suite re-run after the TIR
  TIR schema 0.0.9 / diagnostics registry 0.0.8 baseline (schema 1.2, 140 codes)
- Command:

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/diagnostics/run_diagnostics_suite.py
find tests/diagnostics/snapshots -name '*.json' | wc -l
python3 scripts/check-docs.py
```

- Registered codes: 140 (`spec/diagnostics/registry.json` 0.0.8, schema `1.2`)
- Snapshot files: 122 (`find tests/diagnostics/snapshots -name '*.json' | wc -l`
  = 122); case files: 122; library-only codes: 18; total 122 + 18 = 140

## Category summary

| Category | Registry codes | Snapshots | Library-only |
|---|---|---|---|
| borrow | 4 | 4 | 0 |
| budget | 5 | 5 | 0 |
| capability | 7 | 6 | 1 |
| coherence | 3 | 2 | 1 |
| effect | 3 | 1 | 2 |
| error | 12 | 10 | 2 |
| module | 18 | 18 | 0 |
| monomorphization | 5 | 5 | 0 |
| ownership | 5 | 4 | 1 |
| region | 4 | 2 | 2 |
| scope | 4 | 3 | 1 |
| syntax | 41 | 36 | 5 |
| tir | 9 | 6 | 3 |
| type | 20 | 20 | 0 |
| total | 140 | 122 | 18 |

## Module category additions (registry 0.0.7 and 0.0.8)

- Registry version `0.0.7` adds the category member `module` (13 to 14
  categories) and 16 `MOD-ERR-*` codes for the workspace module/import driver
  and the legacy-checker import refusal; schema_version stays `1.2`.
- Every `module` code has a case and a snapshot: 15 cases run
  `themis-build --workspace <dir> --check --diagnostics-json` (13 reuse
  workspaces under `tests/imports/cases/negative/**`; `MOD-ERR-IMPORT-ID`,
  `MOD-ERR-IO` and `MOD-ERR-UNSUPPORTED` use new workspaces under
  `tests/diagnostics/fixtures/mod_*`), and `MOD-ERR-WORKSPACE-REQUIRED` runs
  legacy `themis-check --json --check` on a source containing an import
  declaration.
- Registry version `0.0.8` adds two `module` codes for stage 2a module
  interfaces: `MOD-ERR-INTERFACE-MISMATCH` (manifest pin differs from the
  computed provider interface hash) and `MOD-ERR-INTERFACE-VERSION`
  (unsupported interface record schema/hash version or digest shape). Their
  cases reuse `tests/imports/cases/negative/interface_mismatch` and
  `interface_pin_version`; both have golden snapshots under
  `snapshots/module/`.
- The `module` category has 18 registry codes, 18 snapshots and 0 library-only
  codes. The `themis-llvm` package and `themis-build` tool are added to the
  suite build and case tool set.

## Stage B additions

- All 56 pre-Stage-B snapshots were regenerated for registry schema `1.2`
  (every diagnostic field now carries `schema_version` `1.2`; parser expected
  lists reflect the v1.1 keyword set).
- 46 new CLI-reachable codes have a case and a snapshot: 17 parser `SYN-*`
  codes reuse the Stage B grammar negative fixtures under
  `tests/grammar/cases/negative/rejects/`; 29 typeck codes (BRW/CAP/EFX/ERR/
  OWN/RGN/SCP categories) use small fixtures under
  `tests/diagnostics/fixtures/diag_*.themis`. `ERR-PANIC-BOUNDARY-MIX` uses the
  two-module pair `diag_panic_boundary_mix_a.themis` and
  `diag_panic_boundary_mix_b.themis`.
- 13 new registry codes are library-only (reserved code with no emitter in this
  tree, or parser-shadowed by another code) plus `SCP-TASK-ESCAPE`; each has a
  reason and a witness in `tests/diagnostics/library-only.json`.
- `tests/diagnostics/fixtures/tir_19_document.json` was re-baselined from
  0.0.5 to 0.0.7 so the validator reports TIR-19 instead of TIR-21/TIR-20 (F13),
  and both `tir_19_document.json` and `tir_change_class_gen2.json` were
  re-baselined to the TIR schema 0.0.8 tuple (`tir_schema_version`,
  `canonical_form_version` and `export_table.schema_version` `0.0.8`) so the
  reference validator accepts the pair fixture and reports only the intended
  TIR-19 terminator fault on the negative fixture.

## Library-only codes

| Code | Category | Witness package and test |
|---|---|---|
| `CAP-ANALYSIS-PARTIAL` | capability | `themis-typeck` `tests_b7::positive_typed_coverage_partial_marker` |
| `COH-GEN-OVERLAP` | coherence | `themis-typeck` `tests_coherence::generation_coherence_direct_calls` |
| `EFX-ANALYSIS-PARTIAL` | effect | `themis-typeck` `tests_b7::positive_typed_coverage_partial_marker` |
| `EFX-CANCEL-WITHOUT-TOKEN` | effect | `themis-typeck` `tests_b6::negative_cancel_param_missing_cancel_effect` |
| `ERR-PANIC-IMPLICIT-UNWIND` | error | `themis-typeck` `tests_b8::positive_panic_unwind_declared_boundary` |
| `ERR-RUNTIME-CHECK-UNATTRIBUTED` | error | `themis-typeck` `tests_b8::positive_panic_three_classes_no_live_linear` |
| `OWN-UNINITIALIZED-USE` | ownership | `themis-typeck` `tests_ownership::negative_use_after_move` |
| `RGN-GENERATION-EXPIRED` | region | `themis-typeck` `tests_b6::negative_allocator_alloc_outside_block` |
| `RGN-RELEASE-LIVE-VALUE` | region | `themis-typeck` `tests_b6::negative_region_escape_return_allocated` |
| `SCP-TASK-ESCAPE` | scope | `themis-typeck` `tests_b6::syntax_task_outside_scope` |
| `SYN-AMBIGUOUS-LIFETIME` | syntax | `themis-typeck` `tests_ownership::negative_return_short_lifetime` |
| `SYN-CHILD-HANDLE-ESCAPE` | syntax | `themis-typeck` `tests_b6::negative_join_escape_after_scope` |
| `SYN-LIFETIME-UNDECLARED` | syntax | `themis-typeck` `tests_ownership::negative_undeclared_lifetime_in_borrow_expr` |
| `SYN-MISSING-LIFETIME-PARAM` | syntax | `themis-typeck` `tests_ownership::negative_missing_lifetime_param` |
| `SYN-REGION-HANDLE-OUT-OF-SCOPE` | syntax | `themis-typeck` `tests_b6::negative_region_escape_return_allocated` |
| `TIR-23` | tir | `themis-tir` `tests::hash_input_layout_and_version_binding` |
| `TIR-CBOR-01` | tir | `themis-tir` `tests::strict_cbor_decode_rejects_defects` |
| `TIR-HASH-01` | tir | `themis-diag` `tests::registry_lookup_and_unknown_code_rejection` |

Reasons and file locations are in `tests/diagnostics/library-only.json`.

## Case counts

| Check | Cases |
|---|---|
| snapshot regeneration plus validate (one per snapshot) | 122 |
| validation negatives (code, severity, category, rendered, schema_version) | 5 |
| remediation four-grade fixture and diagnostics | 1 |
| LSP 3.17 project/unproject round-trip | 10 |
| SARIF 2.1.0 project/unproject round-trip | 10 |
| runtime-check record valid and missing `evidence_ref` | 2 |
| total | 150 |

The runner exits 0 and prints `ALL 150 CASES PASS`.

## Notes

- `TIR-CHANGE-CLASS-01` is CLI-reachable through `tir-verify --pair` with
  the new case and snapshot: `spec/tir/fixtures/TIR-05.json` versus
  `tests/diagnostics/fixtures/tir_change_class_gen2.json`.
- `themis-parse --json` prints `{"ok":..,"diagnostics":[..],"symbols":[..]}` and
  carries `schema_version` `1.2` on each diagnostic; `themis-check --json` and
  `tir-check --document --json` also carry a document-level `schema_version`
  `1.2`. The runner reads the expected value from the registry.
- `spec/diagnostics/fixtures/remediation-grades.json` is a wrapper document
  (`examples` array), not a single diagnostic, so it is checked in Python and
  four full diagnostics built from its examples are validated with
  `themis-diag validate`.
- Every snapshot is exactly one schema `1.2` diagnostic JSON object, per
  `spec/diagnostics/themis-diagnostics-registry.md` section 6.1: no wrapper
  document. The runner fails when a snapshot is not one diagnostic object.
- `SYN-NON-ASCII-CHARACTER` uses `tests/diagnostics/fixtures/non_ascii_single.themis`,
  which holds exactly one non-ASCII byte (0xC3), so the parser reports exactly
  one diagnostic and the snapshot is that one diagnostic object.
