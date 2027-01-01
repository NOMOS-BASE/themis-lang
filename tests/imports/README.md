# Module import suite (`tests/imports`)

This suite exercises the first module/import milestone: explicit imports across
multiple `.themis` source files in one workspace, strict visibility, deterministic
module resolution and a real multi-file program build/run. It is intentionally
separate from the V1 conformance suites (`tests/grammar`, `tests/type`, ...),
which remain unchanged and keep passing.

The implementation is a prototype toward the next release; see the
[module imports prototype](../../docs/module-imports.md) for the workspace
driver and merged-lowering limits, the
[module-import design proposal](../../docs/design/module-import-resolution.md)
for the full staged design, and the sections below for this suite's scope.

## Run

```sh
python3 tests/imports/run_imports_suite.py                 # release binaries
python3 tests/imports/run_imports_suite.py --debug         # debug binaries
python3 tests/imports/run_imports_suite.py --build --write-results
```

`--build` builds `themis-build` (`themis-llvm`) and `themis-check`
(`themis-typeck`) with cargo before running. Test artifacts are written to a
temporary directory; the fixture tree is read-only.

## Layout

```text
tests/imports/
  cases/positive/<name>/{themis.manifest.json,src/*.themis,expected.json}
  cases/negative/<name>/{src/*.themis,expected.json}
  cases/legacy/<name>/{src/*.themis,expected.json}
  run_imports_suite.py
  RESULTS.md
  README.md
```

- `positive/` cases build and run a multi-file program with
  `themis-build --workspace <dir> -o <exe>`; the process exit code is the value
  returned by `themis_main`. Cases with `"deterministic": true` rebuild in a
  second directory and require byte-identical TIR (`--emit-tir`), build-plan
  projection (`--emit-build-plan`) and executable. `import_order_independent`
  builds two workspaces whose import declaration orders are reversed and
  requires identical TIR, plan, executable and module order.
- `negative/` cases run `themis-build --workspace <dir> --check
  --diagnostics-json` and compare the JSON diagnostics field by field: code,
  file, line, column and substrings of `actual`, `expected` and `constraints`.
- `legacy/` cases exercise the existing single-file `themis-build` path and
  the legacy multi-file unqualified `themis-check FILE...` path.

## Case format

`expected.json` kinds:

| Kind | Meaning |
|---|---|
| `run` | Build + run `--workspace`; fields: `exit`, optional `entry`, optional `modules` (expected topological order), optional `deterministic`. |
| `tir-equal` | Build several workspace variants (`workspaces` relative dirs); require identical TIR/plan/executable and the `exit` code from the first variant. |
| `check-error` | `--workspace DIR --check --diagnostics-json` must exit 1 with the listed diagnostics. Optional `args` (`--entry ...`). |
| `legacy-build-run` | Build a single file with the legacy `themis-build <source>` path and run it. |
| `legacy-check-ok` | `themis-check --check FILE...` must exit 0. |
| `legacy-check-error` | `themis-check --json --check FILE...` must exit 1 with the listed diagnostics. |

## CLI surface

The workspace mode is additive to the existing driver:

```text
themis-build --workspace <dir|themis.manifest.json> [--entry MODULE_ID] [--check]
             [-o <exe|object.o>] [--lib] [--emit-tir <json>]
             [--emit-build-plan <txt>] [--diagnostics-json] [--opt O0|O1|O2]
```

- `--workspace DIR`: `DIR` may contain `themis.manifest.json` with a `modules`
  list/object mapping stable module IDs to package-relative paths (prototype
  schema-1.1 shape); otherwise the driver scans `src/**/*.themis` (or
  `**/*.themis` when there is no `src/`).
- `--entry MODULE_ID`: choose the entry module. Without it, exactly one module
  must export `fn themis_main`.
- `--check`: parse, resolve imports, link and type check without producing an
  executable.
- `--diagnostics-json`: print `{"ok", "entry", "modules", "diagnostics"}`
  (diagnostics use the standard diagnostic schema 1.2 JSON).
- `--emit-tir`, `--emit-build-plan`: deterministic artifacts for reproducibility
  checks.

## What is covered

- `import "STABLE.MODULE.ID" as alias`; two- and three-module programs; a
  transitive chain where the entry imports only the middle module.
- Imported functions, constants, capabilities, records and enums; qualified
  types in signatures and locals, qualified record patterns, variants
  (`alias.Enum.Variant`), `capability alias.CAP` and `grant alias.CAP ...`.
- Qualified-name disambiguation with two modules exporting the same member
  names (`alias_disambiguation`).
- Entry selection (`--entry`, `entry_flag`), manifest `modules` map
  (`manifest_modules`) and directory scan.
- Visibility: private functions, records and enum variants rejected.
- Resolution errors: missing module, self import, duplicate import, duplicate
  module ID, alias collisions (duplicate alias, alias vs declaration, alias vs
  local binding), import cycle, unknown alias, unknown member, two-segment
  variant, malformed import declarations (missing `as`, import after an item),
  entry ambiguity/missing/no `themis_main`, manifest path escape, duplicate
  manifest ID, manifest/header ID mismatch, missing `modules` map.
- No implicit cross-module globals: unqualified use of another module's
  function or type is `TYP-UNKNOWN-NAME` / `TYP-UNKNOWN-TYPE`.
- Determinism: identical TIR, build plan and executable across two builds and
  across reversed import declaration order.
- Legacy compatibility: single-file `themis-build`, legacy multi-file
  unqualified `themis-check FILE...`, and fail-closed legacy checking of a
  source containing an `import` declaration (`MOD-ERR-WORKSPACE-REQUIRED`).

## What is not covered (first slice)

- Separate compilation, per-module objects, ABI external symbols /
  `dispatch_external`, interface hashes and runtime loading. The workspace
  driver links the reachable modules into one synthetic module and compiles it
  with the existing single-module pipeline.
- `import` with a package version clause, selective/glob imports, re-exports,
  importing traits (`export version N trait` is not implemented), importing
  `load`/`unload` semantics, `dispatch` from an imported module (diagnosed
  `MOD-ERR-UNSUPPORTED`), or cyclic imports.
- Package lock/MVS/store integration; the manifest shape here is a prototype
  and the existing closed `themis.package_manifest.v1` reader is not changed.
- Cross-package imports and stdlib packaging.
- `MOD-ERR-*` codes are registered in THEMIS-DIAG-REG-001 registry version
  `0.0.7` (schema `1.2`, category `module`) and have golden snapshots in
  `tests/diagnostics/snapshots/module/`. This suite asserts the codes by
  message fields; the diagnostics suite asserts the full snapshot shape.

## Reading `RESULTS.md`

`RESULTS.md` is a recorded run of the suite with the release binaries. It lists
each case, expected kind, PASS/FAIL and evidence (module order, exit code, TIR
hash prefix, diagnostic codes, determinism flags). Re-run with
`--write-results` after changing the slice.
