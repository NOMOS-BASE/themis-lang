# tests/stdlib -- tracked standard-library fixture suite (GATE-13, WP-22 to WP-25)

Scaffold of the tracked standard-library conformance suite for
`spec/stdlib/themis-stdlib.md` (THEMIS-STDLIB-001). It holds the fixture
runner, the feature and conformance-ID map, the recorded baseline results and
the QA harness crate skeleton that the fixture execution design card fills in.

Exit criteria covered by this suite (build plan GATE-13, WP-22 to WP-25):

- every standard-library module has at least one positive fixture, at least
  one negative fixture and the five reloadable cases `load_01` to `load_05`;
- every network or Agent SDK MUST row has a fixture;
- every conformance ID of the artifact has a fixture row in `FEATURE-MAP.md`.

The suite lives only under `tests/stdlib/**`. It never edits `spec/**`,
`docs/**`, `compiler/**`, `std/**` or another suite.

## Run

From the repository root (or any working directory; the runner resolves the
repository root from its own path):

```
python3 tests/stdlib/run_stdlib_suite.py
python3 tests/stdlib/run_stdlib_suite.py --self-test
python3 tests/stdlib/run_stdlib_suite.py --json
```

- Default mode parses the artifacts, discovers fixtures, rewrites
  `RESULTS.json` and `RESULTS.md`, prints the summary and exits `0` only when
  the gate passes. While coverage is incomplete it exits `1` and records
  `"status": "incomplete"`; the tracked baseline is an honest incomplete
  record, not a passing claim.
- `--self-test` checks the parsing invariants and the consistency between the
  parsed artifact sets and `FEATURE-MAP.md`; it never writes files and exits
  `0` only when every check passes.
- `--json` prints the `RESULTS.json` document to stdout and does not write
  report files.

The runner uses the Python 3 standard library only and is offline.

## Runtime artifact parsing

No version, count, module ID, error code, conformance ID or ABI symbol is
hardcoded in `run_stdlib_suite.py`. On every run it parses:

- `spec/stdlib/themis-stdlib.md`:
  - the `**Version:**` line;
  - module IDs from the module inventory tables: table rows whose first cell
    is a backticked `std.<area>.<name>` token;
  - error codes from the code tables: table rows whose first cell is a
    backticked `STD-E-<AREA>-NN` token;
  - conformance IDs from the conformance tables: table rows whose first cell
    is a backticked `STD-<AREA>-NN` token with `STD-E-` excluded.
- `spec/abi/themis-abi-arm64.md` section 3.4: the closed host runtime symbol
  set `_themis_rt_*` from the table rows of that section only.

All parsers are anchored to table rows, so prose mentions of an ID (for
example in section 1.5) and error-code rows cannot leak into the conformance
ID set. `--self-test` exercises these regexes on sample rows, prose and error
rows and prints the real parsed counts.

The runner compares the parsed conformance-ID set and module-ID set with the
rows of `FEATURE-MAP.md`. If the artifact changes, the runner follows the
artifact; it does not fail because a count differs from the informational
baseline (`27` modules, `80` error codes, `53` conformance IDs, `16` ABI
symbols at this commit). The baseline is printed for reference only.

## Fixture layout

```
tests/stdlib/modules/<module_id>/<kind>/<case>/
```

- `<module_id>` is a module ID parsed from the artifact, for example
  `std.core.types`; the directory name is the full dotted module ID.
- `<kind>` is one of `positive`, `negative`, `capability`, `refusal`,
  `reloadable`.
- `<case>` is a case directory under the kind directory.
- A `reloadable` case set satisfies the gate only when the case directories
  `load_01`, `load_02`, `load_03`, `load_04` and `load_05` are all present.
- Each case directory may carry an `expected.json` descriptor. The descriptor
  schema is fixed by the harness design card; scaffold reads expected.json
  only when present (the runner checks that it parses as a JSON object and
  reports a fixture error otherwise). A placeholder shape, not a fixed
  schema:

  ```json
  {
    "module_id": "std.core.types",
    "conformance_id": "STD-COR-01",
    "kind": "positive",
    "outcome": "pass",
    "error_code": null
  }
  ```

- `tests/stdlib/load/` is reserved for the shared `LOAD-01` to `LOAD-05`
  fixture material of the reloadable-unit conformance; it is not used by the
  scaffold.

Fixture execution (rich-typed values, VM and runtime support, the LOAD
descriptor) is fixed by the following harness design card. This scaffold only
discovers directories, reads an optional `expected.json` and computes
coverage.

## FEATURE-MAP.md

`FEATURE-MAP.md` maps every conformance ID (artifact order, sections 2.5 to
14.5) to its cluster modules, the required fixture kinds, the fixture rows and
a status, and every module ID to its cluster, capability requirement and
required fixture kinds. Module cards maintain the file: they add fixture paths
to the `Fixtures` column and replace `not yet implemented` with `implemented`.

A conformance ID counts as missing while its `Status` cell is
`not yet implemented` or its `Fixtures` cell is `none`.

## Results schema (RESULTS.json)

The document is self-describing and records:

- `schema_version`, `gate`, `status` (`incomplete` or `complete`),
  `spec_version`, `commit` (repository HEAD at the recorded run), `date`;
- `abi_symbols` and `abi_profile_symbol_count`;
- `error_codes`, `modules`, `conformance_ids` (parsed artifact lists);
- `fixtures_found`, `expected_files`, `per_module` (counts per kind and the
  present reloadable case names), `missing_modules`,
  `missing_conformance_ids`, `fixture_errors`;
- `feature_map` (parsed row counts, set-match flags and validation errors).

`RESULTS.md` records the source state, the replay commands, the summary and
the missing lists. Both files are rewritten by every default run and use only
the repository date (no timestamps beyond the day).

## Harness crate

`tests/stdlib/harness/` is a separate crate (not a member of the compiler
workspace) with path dependencies on the internal repository crates
`themis-runtime`, `themis-tir`, `themis-bytecode` and `themis-vm`. The
skeleton builds now and answers `--self-check`; the fixture driver is added by
the harness design card.

```
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --manifest-path tests/stdlib/harness/Cargo.toml
cargo fmt --manifest-path tests/stdlib/harness/Cargo.toml --check
tests/stdlib/harness/target/debug/stdlib-qa-harness --self-check
```

## Files

- `run_stdlib_suite.py` -- runner (SPDX Apache-2.0).
- `README.md` -- this file.
- `FEATURE-MAP.md` -- conformance-ID and module map.
- `RESULTS.md`, `RESULTS.json` -- baseline results of the default run.
- `harness/` -- QA harness crate skeleton (`Cargo.toml`, `Cargo.lock`,
  `src/main.rs`).

All tracked files are ASCII and English only.
