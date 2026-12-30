# tests/type -- tracked type checker conformance suites (WP-04)

Conformance suites for the V1 type checker (`themis-typeck`, CLI
`themis-check`), covering VT-06 (type determinism), VT-07 (type negative) and
VT-08 (generics and monomorphization). Fixtures exercise the closed V1 subset
of DR-LDS-O14 and every diagnostic code emitted by the checker.

The runner only reads the crate build output and fixture files. It never edits
`compiler/**`, `spec/**`, `docs/**` or any other tracked file.

## Run

From the repository root (or any other working directory; the runner resolves
the repo root from its own path):

```
python3 tests/type/run_type_suite.py
```

What the runner does:

1. Builds the release binary with
   `cargo build --release --manifest-path compiler/Cargo.toml -p themis-typeck`
   (`cargo` is taken from `PATH`, then `~/.cargo/bin/cargo`), and uses
   `compiler/target/release/themis-check`.
2. Finds every fixture directory `tests/type/<group>/<name>/` that contains an
   `expected.json` file.
3. For each fixture, runs `themis-check --json --check [--profile profile.json]
   <*.themis sorted by file name>` twice from the fixture directory.
4. Asserts:
   - exit code is `0` when `expected.ok` is true and `1` when it is false;
   - stdout of the two runs is byte-identical;
   - the JSON document is one line with `schema_version` equal to the
     `schema_version` field of `spec/diagnostics/registry.json` (`1.2` at the
     Stage B re-baseline);
   - `ok` equals `expected.ok`;
   - `diagnostic_codes` equals `sorted(expected.codes)` exactly;
   - every entry of `expected.selection` has an `impl_selection` entry in the
     document with matching `trait`, `for_type` and `impl` identity;
   - `specializations[].identity` sorted equals `sorted(expected.specializations)`
     when the key is present.
5. Prints a per-group table and ends with `ALL <N> FIXTURES PASS`; prints each
   failing fixture with the expected and actual values and exits `1`.

The runner is offline, uses only the Python standard library, and writes
nothing except Cargo build output under `compiler/target/`.

Replay a single fixture by hand:

```
cd tests/type/positive/prims_and_binops
../../../compiler/target/release/themis-check --json --check main.themis
```

With a profile:

```
cd tests/type/budget/depth_limit
../../../compiler/target/release/themis-check --json --check --profile profile.json main.themis
```

## Fixture layout

```
tests/type/<group>/<name>/
  <one or more>.themis   one module per file; several files form one build
  expected.json          required: {"ok": bool, "codes": [...]}
  profile.json           optional: build profile passed with --profile
```

- `<group>` is one of `positive`, `negative`, `coherence`, `budget`, `mono`.
- `*.themis` files are passed to `themis-check` sorted by file name; the CLI
  sorts modules by module id inside the build, so file order does not change
  the result.
- `expected.json`:
  - `ok`: expected value of the document's `ok` field and the exit code
    (`true` -> `0`, `false` -> `1`);
  - `codes`: expected `diagnostic_codes`, sorted, exact equality (empty when
    `ok` is true);
  - `selection` (optional): object mapping `"<trait> <for_type>"` to the
    expected `impl` identity;
  - `specializations` (optional): array of expected specialization identities,
    sorted, exact equality with `specializations[].identity`.
- `profile.json` (optional): JSON object with `compile_time_budgets` and/or
  `monomorphization_caps` overrides, for example
  `{"compile_time_budgets": {"recursion_depth": 2}}` or
  `{"monomorphization_caps": {"specializations_per_item": 2}}`.

All tracked files are ASCII and carry no repository-internal markers; the
fixture text is English only.

## Files

- `run_type_suite.py` -- runner (SPDX Apache-2.0).
- `positive/` -- programs that check cleanly (`ok` true, no diagnostics).
- `negative/` -- programs rejected with type diagnostics; one or more fixtures
  per type diagnostic code, plus several multi-error fixtures.
- `coherence/` -- orphan rule, overlap, unique selection and trait bounds.
- `budget/` -- compile-time evaluation budgets, cycles and profile overrides.
- `mono/` -- monomorphization caps, cycles, specialization listing and
  overrides.
- `RESULTS.md` -- run record: counts, pass/fail, replay command, source state.
- `FEATURE-MAP.md` -- closed V1 subset features and every diagnostic code
  mapped to fixtures.
