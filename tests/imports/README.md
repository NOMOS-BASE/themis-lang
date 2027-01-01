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
- `--emit-merged-source <file>`: canonical text of the linked synthetic single
  module (the selfhost bridge; not source-level imports).
- `--emit-module-tir <dir>`: one canonical TIR 0.0.10 document per reachable
  module, with `module.imports` and `dispatch_external` external calls. The
  first increment supports exported functions only; other export surfaces are
  rejected with `MOD-ERR-UNSUPPORTED`.

The stage 2a interface tool shares the driver's extractor:

```text
themis-interface hash <source.themis> [--provider <record.json>]...
themis-interface extract <source.themis> [--provider <record.json>]... [--emit-record <file>]
themis-interface workspace <dir|themis.manifest.json> [--entry MODULE_ID] [--out-dir <dir>]
themis-interface verify <record.json>
```

A manifest `modules` entry may pin `"interface_hash": {"canonicalization_version":
"jcs-rfc8785-1", "hash_algorithm": "sha-256", "digest": "<64 hex>"}`. The driver
extracts one `themis.module_interface.v1` record per reachable module and
requires exact equality with the pin; a mismatch is
`MOD-ERR-INTERFACE-MISMATCH` and an unsupported record version/hash algorithm is
`MOD-ERR-INTERFACE-VERSION`.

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
- Visibility: private functions, records and enum variants rejected; the
  public-type rule rejects exported signatures or exported type definitions
  that name a private local type (`private_public_type`, `private_public_record`).
- Module interfaces: canonical `themis.module_interface.v1` hash per module,
  independent of private bodies; manifest interface pins
  (`interface_pins`), interface mismatch after a provider record or export
  version change (`interface_mismatch`, `interface_export_version`) and an
  unsupported pin version (`interface_pin_version`).
- Resolution errors: missing module, self import, duplicate import, duplicate
  module ID, alias collisions (duplicate alias, alias vs declaration, alias vs
  local binding), import cycle, unknown alias, unknown member, two-segment
  variant, malformed import declarations (missing `as`, import after an item),
  entry ambiguity/missing/no `themis_main`, manifest path escape, duplicate
  manifest ID, manifest/header ID mismatch, missing `modules` map.
- No implicit cross-module globals: unqualified use of another module's
  function or type is `TYP-UNKNOWN-NAME` / `TYP-UNKNOWN-TYPE`.
- Per-module TIR (TIR 0.0.10): `two_module_fn`, `three_module_chain` and
  `manifest_modules` also emit one TIR document per module, validate each with
  `tir-check --document`, require byte-identical documents across two runs and
  check that `dispatch_external`/`module.imports` appear where expected.
- Determinism: identical TIR, build plan and executable across two builds and
  across reversed import declaration order.
- Legacy compatibility: single-file `themis-build`, legacy multi-file
  unqualified `themis-check FILE...`, and fail-closed legacy checking of a
  source containing an `import` declaration (`MOD-ERR-WORKSPACE-REQUIRED`).

## What is not covered (first slice)

- Separate compilation, per-module objects, ABI external slots, multi-object
  linking and runtime loading. Interface records and hashes exist in the driver
  and `themis-interface` tool (stage 2a); per-module TIR 0.0.10 emission with
  `module.imports`/`dispatch_external` exists behind `--emit-module-tir`
  (stage 2b) for exported-function modules, but the default build still links
  the reachable modules into one synthetic module and compiles it with the
  existing single-module pipeline. Per-module TIR is not yet compiled to
  objects or linked; LLVM lowering of `dispatch_external` and external types
  is the next slice.
- Per-module TIR emission rejects exported constants, capabilities, records,
  enums and traits, traits/impls, conversion relations and cross-module function
  values with `MOD-ERR-UNSUPPORTED`; type checking still uses the merged module
  and the TIR schema artifact still publishes 0.0.9 (0.0.10 is an approved
  additive prototype).
- Imported-type compatibility is checked only through exact manifest interface
  pins; the interface record is not yet consumed by a link verifier or runtime
  loader. Exported refinement types and non-literal exported constant
  expressions fail extraction with `MOD-ERR-UNSUPPORTED`; imported traits and
  exported traits are not implemented.
- `import` with a package version clause, selective/glob imports, re-exports,
  importing traits (`export version N trait` is not implemented), importing
  `load`/`unload` semantics, `dispatch` from an imported module (diagnosed
  `MOD-ERR-UNSUPPORTED`), or cyclic imports.
- Package lock/MVS/store integration; the manifest shape here is a prototype
  and the existing closed `themis.package_manifest.v1` reader is not changed.
- Cross-package imports and stdlib packaging.
- `MOD-ERR-*` codes are registered in THEMIS-DIAG-REG-001 registry version
  `0.0.8` (schema `1.2`, category `module`, 18 codes) and have golden snapshots
  in `tests/diagnostics/snapshots/module/`. This suite asserts the codes by
  message fields; the diagnostics suite asserts the full snapshot shape.

## Reading `RESULTS.md`

`RESULTS.md` is a recorded run of the suite with the release binaries. It lists
each case, expected kind, PASS/FAIL and evidence (module order, exit code, TIR
hash prefix, diagnostic codes, determinism flags). Re-run with
`--write-results` after changing the slice.
