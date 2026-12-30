# Diagnostics conformance results

## Recorded run

- Code HEAD under test: `1bdce6a` (`fix(parser): add schema_version to
  themis-parse json documents`) with this suite in the same tree
- Commands:

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/diagnostics/run_diagnostics_suite.py
find tests/diagnostics/snapshots -name '*.json' | wc -l
python3 scripts/check-docs.py
```

- Invocation directories: repository root and a scratch directory outside the
  repository, two consecutive runs, identical output, both exit 0
- Registered codes: 60 (`spec/diagnostics/registry.json`, schema `1.1`,
  registry version `0.0.2`)
- Snapshot files: 56 (`find tests/diagnostics/snapshots -name '*.json' | wc -l`
  = 56); case files: 56; library-only codes: 4; total 56 + 4 = 60

## Category summary

| Category | Registry codes | Snapshots | Library-only |
|---|---|---|---|
| budget | 5 | 5 | 0 |
| coherence | 3 | 2 | 1 |
| monomorphization | 5 | 5 | 0 |
| syntax | 19 | 19 | 0 |
| tir | 8 | 5 | 3 |
| type | 20 | 20 | 0 |
| total | 60 | 56 | 4 |

## Library-only codes

| Code | Category | Witness package and test |
|---|---|---|
| `COH-GEN-OVERLAP` | coherence | `themis-typeck` `tests_coherence::generation_coherence_direct_calls` |
| `TIR-23` | tir | `themis-tir` `tests::hash_input_layout_and_version_binding` |
| `TIR-CBOR-01` | tir | `themis-tir` `tests::strict_cbor_decode_rejects_defects` |
| `TIR-HASH-01` | tir | `themis-diag` `tests::registry_lookup_and_unknown_code_rejection` |

Reasons and file locations are in `tests/diagnostics/library-only.json`.

## Case counts

| Check | Cases |
|---|---|
| snapshot regeneration plus validate (one per snapshot) | 56 |
| validation negatives (code, severity, category, rendered, schema_version) | 5 |
| remediation four-grade fixture and diagnostics | 1 |
| LSP 3.17 project/unproject round-trip | 10 |
| SARIF 2.1.0 project/unproject round-trip | 10 |
| runtime-check record valid and missing `evidence_ref` | 2 |
| total | 84 |

The runner exits 0 and prints `ALL 84 CASES PASS`.

## Notes

- `themis-parse --json` prints `{"ok":..,"diagnostics":[..],"symbols":[..]}` and
  carries `schema_version` `1.1` on each diagnostic; `themis-check --json` and
  `tir-check --document --json` also carry a document-level `schema_version`
  `1.1`. The runner requires every diagnostic to be `1.1` and requires any
  document-level `schema_version` to be `1.1`.
- `spec/diagnostics/fixtures/remediation-grades.json` is a wrapper document
  (`examples` array), not a single diagnostic, so it is checked in Python and
  four full diagnostics built from its examples are validated with
  `themis-diag validate`.
- Every snapshot is exactly one schema `1.1` diagnostic JSON object, per
  `spec/diagnostics/themis-diagnostics-registry.md` section 6.1: no wrapper
  document. The runner fails when a snapshot is not one diagnostic object.
- `SYN-NON-ASCII-CHARACTER` uses `tests/diagnostics/fixtures/non_ascii_single.themis`,
  which holds exactly one non-ASCII byte (0xC3), so the parser reports exactly
  one diagnostic and the snapshot is that one diagnostic object. The lexer is
  byte-oriented and reports one diagnostic per non-ASCII byte, so a multi-byte
  UTF-8 character emits one diagnostic per byte.
