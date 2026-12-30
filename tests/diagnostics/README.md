# Diagnostics conformance suite

Tracked conformance suite for the diagnostics schema `1.1` and the 60-code
registry (`spec/diagnostics/registry.json`, THEMIS-DIAG-REG-001 version
0.0.2). The suite runs the release command line tools only: `themis-parse`,
`themis-check`, `tir-check` and `themis-diag`. It never modifies compiler
sources.

## Layout

```
tests/diagnostics/cases/<category>/<CODE>.json      how to generate the code
tests/diagnostics/snapshots/<category>/<CODE>.json  golden schema 1.1 snapshot
tests/diagnostics/fixtures/*.themis                 small sources for syntax codes
tests/diagnostics/fixtures/tir_19_document.json     TIR-01 with a bad terminator
tests/diagnostics/library-only.json                 codes with no CLI path
tests/diagnostics/run_diagnostics_suite.py          runner (python3 stdlib)
tests/diagnostics/RESULTS.md                        recorded run
tests/diagnostics/FEATURE-MAP.md                    DIAG-* to test and snapshot
```

## Case files

Each case file is JSON with:

- `code`: registry code (same as the file name without `.json`).
- `tool`: `themis-parse`, `themis-check` or `tir-check`.
- `argv`: arguments passed to the release binary, relative to the repository
  root.
- `files`: repository-relative fixture paths the case reads (read-only reuse of
  `tests/grammar/cases/**`, `tests/type/**`, `spec/tir/fixtures/**` or a small
  file under `tests/diagnostics/fixtures/`).
- `note`: one-line description of the trigger.

## Snapshot files

A snapshot for a code emitted once by its command is one full internal
diagnostic object in schema `1.1` including `rendered`, with sorted keys. When
one command emits more than one diagnostic with the same code (for example the
two non-ASCII byte reports of `SYN-NON-ASCII-CHARACTER`), the snapshot is a
document `{"schema_version":"1.1","diagnostics":[...]}` with entries sorted by
span and code. The comparison is deep-equal on parsed JSON values.

## Library-only codes

`library-only.json` maps each registered code that has no command line path to
a reason and a witness test. Four codes are library-only:
`COH-GEN-OVERLAP` (coherence), `TIR-23`, `TIR-CBOR-01` and `TIR-HASH-01`
(tir). The other 56 codes have a case and a snapshot.

## What the runner checks

- `DIAG-SNAP-01`: each case runs its tool twice; stdout must be byte-identical,
  the tool exit code stable, every diagnostic reports `schema_version` `1.1`
  (a document-level `schema_version`, when emitted, must be `1.1`), and the
  diagnostics picked by `code` are deep-equal to the committed snapshot.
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
- `DIAG-LSP-01` / `DIAG-SARIF-01`: ten snapshots spanning all six categories,
  with and without remediation and with and without related entries, are
  projected twice (byte-identical), projected fields are checked in Python
  (zero-based LSP range, integer LSP severity, LSP message equals `rendered`,
  SARIF level, one-based SARIF region, `properties` equals the diagnostic,
  `relatedInformation`/`relatedLocations` and `fixes` when present), and
  `themis-diag unproject` must return the original diagnostic deep-equal.
- runtime-check record: `spec/diagnostics/fixtures/runtime-check-record.json`
  is accepted (exit 0) and a copy without `evidence_ref` is rejected (exit 1).

## Run

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/diagnostics/run_diagnostics_suite.py
```

The runner resolves the repository root from its own path, so it works from
any working directory. It builds the release binaries with:

```
cargo build --release --manifest-path compiler/Cargo.toml \
  -p themis-parser -p themis-typeck -p themis-tir-check -p themis-diag-adapt
```

The run prints a per-category table (registry codes, snapshots, library-only),
the library-only list, and ends with `ALL 84 CASES PASS` on success or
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
