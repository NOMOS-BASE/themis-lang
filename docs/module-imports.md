# Module imports prototype: workspace driver and merged-lowering limits

Status: prototype description of an implemented post-V1 slice. Date: 1 January 2027. This note describes the `--workspace` driver and its limits. The design proposal is [module imports, source layout and package resolution](design/module-import-resolution.md); the conformance cases are under [`tests/imports/`](../tests/imports/README.md). No grammar, manifest-schema, ABI, TIR-schema or package-lock version is published by this slice.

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
- **Module table:** a prototype `themis.manifest.json` with `"modules": [{"id": "pkg.mod", "path": "src/mod.themis"}]` (or an object map `{id: path}`), or a deterministic scan of `src/**/*.themis` (`**/*.themis` when there is no `src/`). Manifest paths are relative to the manifest directory and may not contain `.`/`..` segments; header IDs must match manifest IDs. Unlisted files are not read in manifest mode.
- **Graph:** the reachable set is the transitive closure of declared imports from the entry module. The entry is `--entry MODULE_ID` or the unique module that exports `fn themis_main`. Unreachable modules are not validated for imports and not compiled. Topological order is dependencies first with module ID ascending as the tie-break, independent of file and import-declaration order.
- **Visibility:** only declarations exported with `export version N ...` in the target module are visible through an alias. Private functions, types, capabilities and enum variants are rejected. Unqualified references to another module's names fail with the existing `TYP-UNKNOWN-NAME` / `TYP-UNKNOWN-TYPE` diagnostics; there are no implicit cross-module globals.
- **Legacy paths:** single-file `themis-build <source>` and the legacy multi-file unqualified `themis-check FILE...` behavior for V1 sources are unchanged. The legacy `themis-check` path now fails closed (`MOD-ERR-WORKSPACE-REQUIRED`) when a source contains an import declaration, because it does not implement import semantics.
- **Diagnostics:** the `MOD-ERR-*` codes are registered in [THEMIS-DIAG-REG-001](../spec/diagnostics/themis-diagnostics-registry.md) registry version `0.0.7` (schema `1.2`), category `module`, 16 codes. The workspace driver reports them through `--diagnostics-json`.

## 2. Merged lowering is not separate compilation

The workspace driver resolves the module graph and then links the reachable modules into one synthetic Themis module for the existing checker, lowerer and LLVM backend:

- The entry module keeps its identity, header and export names; its `fn`, `const` and `capability` exports remain in the TIR export table.
- Every non-entry module has its top-level type and value names renamed with a deterministic per-module prefix, and local bindings, parameters, generic parameters and match bindings that share a name are renamed the same way. Qualified references are checked for export visibility and rewritten to the target's linked name. Import declarations are removed.
- Non-entry `export` wrappers are stripped, so only the entry module's exports reach TIR and the ABI. This is the reason `dispatch` in an imported module is rejected with `MOD-ERR-UNSUPPORTED`.

Consequences and limits of this first slice:

- There are no per-module objects, no TIR `module.imports`, no external type identity, no `dispatch_external`, no interface hashes, no ABI external-slot relocation, no link verifier and no runtime loader. Imported functions become ordinary local calls in one TIR module.
- `--lib` emits one object for the linked graph, not a library object per module.
- The manifest shape is a prototype read only by the workspace driver. The closed `themis.package_manifest.v1` reader in `themis-pkg`, package lock/MVS/store resolution, cross-package imports and the standard-library packaging decision are unchanged.
- Trait exports, imported traits in impl heads, the public-type rule for exported signatures and cross-module coherence are not implemented. Exported records and enums may appear in entry signatures and are linked, but no interface-level check exists.
- Importing `load`/`unload` semantics, selective imports, glob imports, re-exports and cyclic imports are not implemented. Cycles are rejected.
- The deterministic mangling prefix is derived from the module IDs; a collision with a user identifier that literally spells the mangled name is not checked. The mangled names are an implementation detail and not a stable syntax.
- The build-plan output is a deterministic text projection for repeatability checks, not a `themis.build_plan.v1` schema record. Build provenance is the existing single-module provenance.

## 3. Verification and next stages

`tests/imports` builds and runs 8 positive multi-file programs (including records, enums, constants, capabilities and a three-module chain), checks determinism across two builds and reversed import order, and asserts 25 negative diagnostics by code, file, line, column and message field; see [`tests/imports/RESULTS.md`](../tests/imports/RESULTS.md). `tests/diagnostics` carries a golden snapshot for each `MOD-ERR-*` code.

The next stages remain the staged plan of the design note: separate per-module compilation with interface records and hashes, TIR imports and external dispatch, multi-object static linking, then package/MVS/store integration, runtime loading and the self-hosted compiler split. Until those land, treat `--workspace` as a supported prototype for single-package static programs only.
