# TIR conformance suite (WP-05)

Tracked conformance fixtures and the runner for the TIR work package: ANS to
TIR to ANS round trip, hash determinism, symbol ID preservation, the
unsupported-construct marker and check-fail no-TIR behaviour.

The suite reads the release binaries only (`themis-lower`, `themis-print`,
`themis-parse` and the TIR validator `tir-check`); it never modifies compiler
sources. The `external` group exercises TIR 0.0.10 documents directly; all
other groups lower V1 sources with `themis-lower` and stay on the 0.0.9
emission tuple. The published TIR schema artifact is now version 0.0.10
(schema and canonical form 0.0.10): the validator accepts the 0.0.7-0.0.10
compatibility window, V1 no-import documents keep emitting 0.0.9 bytes/hashes,
and only import-using per-module TIR emits 0.0.10.

## Layout

```
tests/tir/<group>/<name>/main.themis       ANS source
tests/tir/<group>/<name>/expected.json     fixture expectations
tests/tir/<group>/<name>/profile.json      optional build profile
tests/tir/<group>/<name>/document.json     negative TIR document (negative only)
tests/tir/run_tir_suite.py                 runner (python3 stdlib)
tests/tir/RESULTS.md                       recorded run results
tests/tir/FEATURE-MAP.md                   construct and exit-criteria map
```

Groups:

- `roundtrip/`: lowering succeeds and the round trip is lossless under the
  current TIR schema version (function argument names, named record aliases
  with type arguments, variant payload binder names and record-pattern
  switches).
- `unsupported/`: module-level `load "path"` and `unload NAME` lower to the
  declared `unsupported_construct` marker with the exact `source_text`.
- `negative/`: ANS programs that fail the type checker or budget checks (exit
  1, no TIR on stdout, expected diagnostic codes) plus hand-written invalid TIR
  documents rejected by `tir-check --document` with the expected TIR code.
- `external/`: committed canonical TIR 0.0.10 documents for the additive
  external-reference surface (`module.imports`, external named-type `module_id`,
  `dispatch_external`). Each case has `document.json` and `expected.json` with
  `ok` and `codes`; the runner validates the document with `tir-check
  --document` twice, checks digest determinism on the positive case and the
  exact TIR code set on negatives. These fixtures do not originate from
  `themis-lower`; the default lowerer stays on TIR 0.0.9.

## expected.json

Required keys: `ok`, `roundtrip`, `unsupported` (booleans). Optional keys:

- `symbols`: sorted TIR symbol IDs (module, declarations, functions).
- `specializations`: sorted `metadata.specializations[].identity` values.
- `source_texts`: sorted `unsupported_construct.source_text` values.
- `canonical_text` (default true): when false, printer canonical text
  equality is not asserted for that fixture (only the TIR byte, digest and
  symbol identity assertions apply). Used by `roundtrip/let_inferred`.
- `codes`: sorted diagnostic codes for check-fail fixtures.
- `document` and `mutation`: negative TIR document file and the schema-neutral
  mutation that reproduces it. If the tracked `document.json` uses a different
  TIR schema version than the current lowering output, the runner applies the
  mutation to the current output instead of reading the tracked file.

## Runner checks

`python3 tests/tir/run_tir_suite.py` builds the release packages
`themis-tir-lower`, `themis-tir`, `themis-tir-check` and `themis-parser` with
`cargo build --release`, then for every fixture:

1. The published version pair and the emission policy are read from the
   normative artifact `spec/tir/themis-tir-schema.md` (the `**Schema version:**`,
   `**Canonical form version:**`, `**No-import V1 emission:**` and
   `**Import-using emission:**` header lines); a missing or unreadable
   artifact aborts the run with a `FAIL:` message instead of a silent
   fallback. For V1 source-lowering fixtures, `themis-lower --json
   --source-revision <fixed> main.themis` twice is byte-identical, and
   `themis-lower --hash` twice is identical; the document
   `tir_schema_version` and `canonical_form_version` must equal the
   no-import V1 emission pair (`0.0.9`/`0.0.9` at publication 0.0.10), the
   digest record names `sha-256`, the canonical form version and a
   64-character hex digest. External-reference fixtures are validated under
   the 0.0.10 import-using emission tuple.
2. `tir-check --document <tir>` exits 0.
3. `themis-print <tir>` exits 0 and its canonical ANS equals
   `themis-parse --canonical main.themis` (when `canonical_text` is true), and
   the printed text is itself canonical text.
4. Re-lowering the printed ANS with the same `--source-revision` (and
   `--profile` when present) produces byte-identical TIR and the identical
   digest record.
5. TIR symbol IDs (module, declarations, functions) equal the declaration
   level symbols of `themis-parse --json` (count and list), every TIR symbol
   exists in the parser symbol table and function symbols match `fn`
   declarations; `expected.json` `symbols` and `specializations` are compared
   when present.
6. For `ok: true` fixtures the `unsupported_construct` marker is present
   exactly when `unsupported` is true, carries a `load`/`unload` construct and
   a unit type, and its `source_text` values equal `source_texts`. For
   `ok: false` ANS fixtures `themis-lower` exits 1 twice with identical output,
   stdout is empty and contains no `"tir_schema_version"`, and the extracted
   diagnostic codes equal `codes`. For negative TIR document fixtures
   `tir-check --document` exits 1 twice with identical output and the TIR code
   equals `codes`.

The runner prints a per-group table and exits 0 only when every fixture passes,
printing `ALL <N> FIXTURES PASS`.

## Replay

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/tir/run_tir_suite.py
python3 scripts/tir_ref.py verify-dir spec/tir/fixtures
python3 scripts/check-docs.py
```

The runner resolves the repository root from its own file location, so it can
be invoked from any current directory.
