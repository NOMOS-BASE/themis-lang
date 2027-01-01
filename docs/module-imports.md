# Module imports prototype: workspace driver, interfaces and merged-lowering limits

Status: prototype description of an implemented post-V1 slice. Date: 1 January 2027. This note describes the `--workspace` driver, the stage 2a module interface record and the limits of merged lowering. The design proposal is [module imports, source layout and package resolution](design/module-import-resolution.md); the conformance cases are under [`tests/imports/`](../tests/imports/README.md). No grammar, manifest-schema, ABI, TIR-schema or package-lock version is published by this slice.

## 1. What the slice implements

The V1 compiler compiles one module per source file. The import slice adds explicit imports across several source files in one workspace and builds a real multi-file program:

```sh
themis-build --workspace <dir|themis.manifest.json> [--entry MODULE_ID] [--check] \
             [-o <exe|object.o>] [--lib] [--emit-tir <json>] \
             [--emit-build-plan <txt>] [--diagnostics-json] [--opt O0|O1|O2]
```

- **Imports:** `import "STABLE.MODULE.ID" as alias` at the top of a module body. `import` and `as` are contextual identifiers in the parser; V1 sources that use them as names keep parsing. The alias is required and must be a plain identifier.
- **Qualified references:** `alias.fn`, `alias.CONST`, `alias.CAP`, `alias.Type` in type positions, `alias.Enum.Variant` in expression and pattern positions, qualified record patterns, `capability alias.CAP` and `grant alias.CAP at boundary NAME`.
- **Exported types:** `export version N record ...` and `export version N enum ...`. Trait exports are not implemented.
- **Module table:** a prototype `themis.manifest.json` with `"modules": [{"id": "pkg.mod", "path": "src/mod.themis"}]` (or an object map `{id: path}`), or a deterministic scan of `src/**/*.themis` (`**/*.themis` when there is no `src/`). Manifest paths are relative to the manifest directory and may not contain `.`/`..` segments; header IDs must match manifest IDs. Unlisted files are not read in manifest mode. A manifest `modules` entry may carry an `interface_hash` digest record pin; the driver verifies it by exact hash equality (section 2).
- **Graph:** the reachable set is the transitive closure of declared imports from the entry module. The entry is `--entry MODULE_ID` or the unique module that exports `fn themis_main`. Unreachable modules are not validated for imports and not compiled. Topological order is dependencies first with module ID ascending as the tie-break, independent of file and import-declaration order.
- **Visibility:** only declarations exported with `export version N ...` in the target module are visible through an alias. Private functions, types, capabilities and enum variants are rejected. Unqualified references to another module's names fail with the existing `TYP-UNKNOWN-NAME` / `TYP-UNKNOWN-TYPE` diagnostics; there are no implicit cross-module globals. The linker's visibility checks resolve against the extracted module interface (section 2), not an ad-hoc export-name set.
- **Legacy paths:** single-file `themis-build <source>` and the legacy multi-file unqualified `themis-check FILE...` behavior for V1 sources are unchanged. The legacy `themis-check` path fails closed (`MOD-ERR-WORKSPACE-REQUIRED`) when a source contains an import declaration, because it does not implement import semantics.
- **Diagnostics:** the `MOD-ERR-*` codes are registered in [THEMIS-DIAG-REG-001](../spec/diagnostics/themis-diagnostics-registry.md) registry version `0.0.8` (schema `1.2`), category `module`, 18 codes. The workspace driver reports them through `--diagnostics-json`.

## 2. Module interfaces (stage 2a)

Every reachable module gets one canonical `themis.module_interface.v1` record and interface hash, extracted from its exported surface only. The extractor never reads private declarations or function bodies, so a body-only change, a comment or whitespace change, a private item rename, an export declaration reorder or a parameter/generic-parameter rename leaves the hash unchanged.

The record contains:

- `module_id`, `abi_profile_version`, `target_triple` and `tir_schema_version` (current prototype pins mirror the compiler's ABI/TIR constants);
- `exports`, sorted by name: exported functions with alpha-normalized generic/lifetime counts, parameter types, modifiers, grant `requires` rights, result type, sorted effect set and dependent marker; exported constants with type and literal value; exported capabilities with class;
- `types`, sorted by name: exported records and enums with their generic/lifetime counts and public fields or variants;
- `imports`, sorted by module ID with the provider interface hash each direct import was checked against;
- `interface_hash`, a digest record `{canonicalization_version: "jcs-rfc8785-1", hash_algorithm: "sha-256", digest}` over the JCS canonical JSON of the interface body;
- `package` (`null` until the package stage) and `compiler` metadata, both outside the hash.

Two prototype tools and the driver use the same extractor:

```sh
themis-interface extract <source.themis> [--provider <record.json>]... [--emit-record <file>]
themis-interface hash <source.themis> [--provider <record.json>]...
themis-interface workspace <dir|themis.manifest.json> [--entry MODULE_ID] [--out-dir <dir>]
themis-interface verify <record.json>
```

`hash` prints the digest record, `extract` prints the canonical record, `workspace` prints one hash per reachable module and `verify` recomputes the record hash and fails closed on a mismatch or an unsupported record version/hash algorithm. For a single-module extraction with imports, pass each provider record with `--provider`.

The driver computes interfaces in dependency order (a provider interface hash is part of each consumer hash), so changing a provider export, signature, exported type, effect, capability or import contract changes the consumer hash too. A manifest `interface_hash` pin must equal the computed interface hash; a different hash or an unsupported pin version fails with `MOD-ERR-INTERFACE-MISMATCH` or `MOD-ERR-INTERFACE-VERSION`.

The public-type rule is enforced for local types: an exported signature or exported record/enum definition that names a local private type, private capability or private trait bound fails with `MOD-ERR-PRIVATE`. Imported types are checked by the linker against the provider interface; they are canonicalized in the interface record to `{module_id, name}` so a local import alias does not enter the hash. Refinement predicates in exported signatures and non-literal exported constant expressions are not yet representable and fail closed with `MOD-ERR-UNSUPPORTED`; exported traits are not parseable yet.

This is stage 2a only. Interfaces are not yet stored as TIR imports, are not yet used for separate compilation, and the hash is not yet recorded in a canonical build plan or provenance record.

## 3. Merged lowering is not separate compilation

The workspace driver resolves the module graph and then links the reachable modules into one synthetic Themis module for the existing checker, lowerer and LLVM backend:

- The entry module keeps its identity, header and export names; its `fn`, `const` and `capability` exports remain in the TIR export table.
- Every non-entry module has its top-level type and value names renamed with a deterministic per-module prefix, and local bindings, parameters, generic parameters and match bindings that share a name are renamed the same way. Qualified references are checked for export visibility and rewritten to the target's linked name. Import declarations are removed.
- Non-entry `export` wrappers are stripped, so only the entry module's exports reach TIR and the ABI. This is the reason `dispatch` in an imported module is rejected with `MOD-ERR-UNSUPPORTED`.

Consequences and limits of this slice:

- There are no per-module objects, no TIR `module.imports`, no external type identity, no `dispatch_external`, no ABI external-slot relocation, no link verifier and no runtime loader. The interface hash exists in the driver and tool only; imported functions become ordinary local calls in one TIR module.
- `--lib` emits one object for the linked graph, not a library object per module.
- The manifest shape is a prototype read only by the workspace driver. The closed `themis.package_manifest.v1` reader in `themis-pkg`, package lock/MVS/store resolution, cross-package imports and the standard-library packaging decision are unchanged.
- Trait exports, imported traits in impl heads and cross-module coherence are not implemented. Exported records and enums may appear in entry signatures and are linked; the local public-type rule is checked by interface extraction, but there is no consumer-side interface compatibility check beyond manifest pins.
- Importing `load`/`unload` semantics, selective imports, glob imports, re-exports and cyclic imports are not implemented. Cycles are rejected.
- The deterministic mangling prefix is derived from the module IDs; a collision with a user identifier that literally spells the mangled name is not checked. The mangled names are an implementation detail and not a stable syntax.
- The build-plan output is a deterministic text projection for repeatability checks, not a `themis.build_plan.v1` schema record. Build provenance is the existing single-module provenance and does not yet carry interface hashes.

## 4. Verification and next stages

`tests/imports` builds and runs 9 positive multi-file programs (including records, enums, constants, capabilities, a three-module chain and a workspace with manifest interface pins), checks determinism across two builds and reversed import order, and asserts 31 negative diagnostics by code, file, line, column and message field; see [`tests/imports/RESULTS.md`](../tests/imports/RESULTS.md). The `themis-modules` crate tests cover deterministic interface hashes, body/private independence, the public-type rule, import binding and record verification. `tests/diagnostics` carries a golden snapshot for each `MOD-ERR-*` code.

The next stages remain the staged plan of the design note: decision records for the import grammar, exportable types/traits, interface hash and TIR imports/external references; then per-module TIR objects with external dispatch, multi-object static linking, package/MVS/store integration, runtime loading and the self-hosted compiler split. Until those land, treat `--workspace` as a supported prototype for single-package static programs only.
