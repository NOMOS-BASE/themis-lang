# Diagnostics conformance suite

Tracked conformance suite for the diagnostics schema `1.2` and the 140-code
registry (`spec/diagnostics/registry.json`, THEMIS-DIAG-REG-001, registry
version `0.0.8`). The suite reads the expected `schema_version` and the code
set dynamically from the registry and runs the release command line tools
only: `themis-parse`, `themis-check`, `themis-build` (workspace mode),
`tir-check`, `tir-verify` and `themis-diag`. It never modifies compiler
sources.

## Layout

```
tests/diagnostics/cases/<category>/<CODE>.json      how to generate the code
tests/diagnostics/snapshots/<category>/<CODE>.json  golden diagnostic snapshot
tests/diagnostics/fixtures/*.themis                 small sources for Stage B codes
tests/diagnostics/fixtures/mod_*/                   small workspaces for module codes
tests/diagnostics/fixtures/tir_19_document.json     TIR-01 with a bad terminator (0.0.8)
tests/diagnostics/fixtures/tir_change_class_gen2.json  TIR-05 with export_name answer_v2
tests/diagnostics/library-only.json                 codes with no CLI path
tests/diagnostics/run_diagnostics_suite.py          runner (python3 stdlib)
tests/diagnostics/RESULTS.md                        recorded run
tests/diagnostics/FEATURE-MAP.md                    DIAG-* to test and snapshot
```

## Case files

Each case file is JSON with:

- `code`: registry code (same as the file name without `.json`).
- `tool`: `themis-parse`, `themis-check`, `themis-build`, `tir-check` or
  `tir-verify`.
- `argv`: arguments passed to the release binary, relative to the repository
  root.
- `files`: repository-relative fixture paths the case reads (read-only reuse of
  `tests/grammar/cases/**`, `tests/type/**`, `tests/imports/cases/**`,
  `spec/tir/fixtures/**` or a small file under `tests/diagnostics/fixtures/`).
- `note`: one-line description of the trigger.

## Snapshot files

Per `spec/diagnostics/themis-diagnostics-registry.md` section 6.1, a snapshot is
exactly one full internal diagnostic object in the registry schema version
including `rendered`, with sorted keys; there is no wrapper document. Every
case triggers exactly one diagnostic for its code, and the runner fails when a
snapshot is not one diagnostic object or when the regenerated diagnostics
differ from it. The comparison is deep-equal on parsed JSON values.

## Library-only codes

`library-only.json` maps each registered code that has no command line path to
a reason and a witness test or source location. Eighteen codes are
library-only: the four pre-Stage-B codes (`COH-GEN-OVERLAP`, `TIR-23`,
`TIR-CBOR-01`, `TIR-HASH-01`) and fourteen reserved or parser-shadowed Stage B
codes (`CAP-ANALYSIS-PARTIAL`, `EFX-ANALYSIS-PARTIAL`,
`EFX-CANCEL-WITHOUT-TOKEN`, `ERR-PANIC-IMPLICIT-UNWIND`,
`ERR-RUNTIME-CHECK-UNATTRIBUTED`, `OWN-UNINITIALIZED-USE`,
`RGN-GENERATION-EXPIRED`, `RGN-RELEASE-LIVE-VALUE`, `SCP-TASK-ESCAPE`,
`SYN-AMBIGUOUS-LIFETIME`, `SYN-CHILD-HANDLE-ESCAPE`,
`SYN-LIFETIME-UNDECLARED`, `SYN-MISSING-LIFETIME-PARAM`,
`SYN-REGION-HANDLE-OUT-OF-SCOPE`). The other 122 codes have a case and a
snapshot, including the 18 `MOD-ERR-*` codes of the `module` category
(registry version `0.0.8`).

## What the runner checks

- `DIAG-SNAP-01`: each case runs its tool twice; stdout must be byte-identical,
  the tool exit code stable, every diagnostic reports the registry
  `schema_version` (a document-level `schema_version`, when emitted, must match
  too), and the diagnostics picked by `code` are deep-equal to the committed
  snapshot.
- `DIAG-SCHEMA-01` / `DIAG-REG-01` / `DIAG-ENUM-01` / `DIAG-TEXT-01`: every
  snapshot passes `themis-diag validate --registry spec/diagnostics/registry.json`.
  Negative copies of a snapshot with an unknown code, unknown severity,
  unknown category, tampered `rendered` or wrong `schema_version` must exit 1.
  The case set must equal the registry minus `library-only.json`, and the
  snapshot set must equal the case set.
- `DIAG-REMED-01`: `spec/diagnostics/fixtures/remediation-grades.json` is
  checked in Python (four grades, applicability equals grade, code in registry,
  integer span offsets, string replacement) and one full diagnostic per grade
  is built and validated with `themis-diag validate`.
- `DIAG-LSP-01` / `DIAG-SARIF-01`: ten snapshots spanning the legacy six
  categories, with and without remediation and with and without related
  entries, are projected twice (byte-identical), projected fields are checked
  in Python (zero-based LSP range, integer LSP severity, LSP message equals
  `rendered`, SARIF level, one-based SARIF region, `properties` equals the
  diagnostic, `relatedInformation`/`relatedLocations` and `fixes` when
  present), and `themis-diag unproject` must return the original diagnostic
  deep-equal.
- runtime-check record: `spec/diagnostics/fixtures/runtime-check-record.json`
  is accepted (exit 0) and a copy without `evidence_ref` is rejected (exit 1).
- module cases: 17 `MOD-ERR-*` codes are emitted by `themis-build --workspace
  <dir> --check --diagnostics-json` from workspaces under
  `tests/imports/cases/negative/**` or `tests/diagnostics/fixtures/mod_*`;
  `MOD-ERR-WORKSPACE-REQUIRED` is emitted by legacy `themis-check --json
  --check` on a source containing an import declaration. The interface cases
  `MOD-ERR-INTERFACE-MISMATCH` and `MOD-ERR-INTERFACE-VERSION` reuse the
  `interface_mismatch` and `interface_pin_version` workspaces. Each case runs
  twice and its diagnostic is deep-equal to the snapshot under
  `tests/diagnostics/snapshots/module/`.

## Run

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/diagnostics/run_diagnostics_suite.py
```

The runner resolves the repository root from its own path, so it works from
any working directory. It builds the release binaries with:

```
cargo build --release --manifest-path compiler/Cargo.toml \
  -p themis-parser -p themis-typeck -p themis-tir-check -p themis-diag-adapt \
  -p themis-verify -p themis-llvm
```

The run prints a per-category table (registry codes, snapshots, library-only),
the library-only list, and ends with `ALL 150 CASES PASS` on success or
`FAIL ...` lines and exit 1 on any failure.

## Replay one case by hand

```
export PATH="$HOME/.cargo/bin:$PATH"
compiler/target/release/themis-check --json --check \
  tests/type/negative/typ_arity_mismatch/main.themis
compiler/target/release/themis-diag validate \
  --registry spec/diagnostics/registry.json \
  tests/diagnostics/snapshots/type/TYP-ARITY-MISMATCH.json
compiler/target/release/themis-diag project --format lsp \
  --registry spec/diagnostics/registry.json \
  tests/diagnostics/snapshots/type/TYP-ARITY-MISMATCH.json
```
