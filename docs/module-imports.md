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
- **Selfhost bridge:** `themis-build --workspace ... --emit-merged-source <file>` writes the canonical text of the linked synthetic single module for consumers that only parse single-module sources. It is a bridge, not source-level imports; linked non-entry exports keep linked names.
- **Per-module objects and link:** `themis-build --workspace ... --separate [-o <exe>] [--emit-module-objects <dir>] [--emit-build-plan-json <file>]` emits one object per reachable module (TIR 0.0.10), verifies the per-module TIR set against the interfaces and links the objects with the host startup/runtime archive. The default build remains the merged single-module path.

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

## 3. Additive TIR 0.0.10: imports and external calls (stage 2b)

TIR schema/canonical form `0.0.10` adds the external-reference surface. The compatibility window still accepts `0.0.7`, `0.0.8` and `0.0.9`; V1 no-import modules keep emitting the `0.0.9` tuple and V1 bytes/hashes are unchanged. Only documents that use the new surface emit `0.0.10`.

- `module.imports`: sorted by `module_id`, unique; each entry carries `module_id`, `interface_hash` (digest record `jcs-rfc8785-1`/`sha-256`), `abi_profile_version` and `exports`. Export contract entries are sorted by `(export_name, kind)` and closed per kind: `fn` (with `signature {params, result}` and optional `effects`), `const` (with `type`), `capability` (optional `class`), `record`/`enum`. A declared import whose contract lists no referenced export is valid.
- **External named types:** the named `enum`, `record` (record alias with name/args/fields) and `capability` type objects may carry `module_id`; the validator requires the module to be in `module.imports`, the name to appear in that import's export contract with the matching kind, and the module ID to differ from the current module. Local types keep omitting `module_id`.
- **`dispatch_external`:** an instruction `{kind:"dispatch_external", id, module_id, export_name, export_version, arguments, type}`; the validator checks the import declaration, a `fn` export contract entry, the export version, argument count/types and the result type. Local `call`, `dispatch`, `fn_ref` and `call_indirect` keep their V1 meaning. The validator rejects `module.imports`, external type `module_id` and `dispatch_external` in 0.0.7-0.0.9 documents (`TIR-21`), and unknown modules/exports/versions/signatures with `TIR-22`.
- The `themis-tir` validator and `tir-check --document` implement these rules; `tests/tir/external/` carries one positive and 14 negative committed fixtures, and the TIR suite runs them (`ALL 61 FIXTURES PASS`). The independent verifier accepts 0.0.10 structurally through the shared validator bridge; obligations treat `dispatch_external` as an external call edge with no local target. Full effect/capability obligations for external calls and the independent 0.0.10 schema copy are later work.

**Per-module TIR emission (bridge to separate objects).** `themis-build --workspace ... --emit-module-tir <dir>` splits the merged TIR along the deterministic link prefixes and writes one canonical TIR `0.0.10` document per reachable module (`<module_id>.tir.json`): each module keeps its own functions/declarations with source names restored, direct calls across a module edge become `dispatch_external`, every module carries `module.imports` with provider interface hashes and exported-function contracts, and each export table is rebuilt from its interface. Each document is validated by `themis-tir` and its digest is deterministic across runs. This increment supports **exported functions only**: modules that export constants, capabilities, records, enums or traits, or use traits/impls, conversion relations or cross-module function values, are rejected with `MOD-ERR-UNSUPPORTED` instead of being split unsafely. Type checking still uses the merged module; per-module object emission and multi-object linking are available through `--separate` (section 4), while the default build remains merged.

## 4. Per-module objects, deterministic link and build plan (stage 2c)

`themis-build --workspace ... --separate` builds real per-module artifacts for the function-only module subset supported by the stage 2b splitter:

1. Resolve and type check the merged module as before, extract interfaces, split into per-module TIR 0.0.10 (`--emit-module-tir`), and write the objects to `--emit-module-objects <dir>` (or a temporary directory removed after the link).
2. **Link verifier** (`themis_modules::verify_module_tir_set`, before any object is linked): every module's TIR import table must equal its interface imports (provider interface hash digest + module IDs), every import contract must equal the provider interface's exported functions (name, version and TIR signature vs the provider function signature), every export table must equal the module's own exported functions and resolve to matching fn declarations, exactly the entry module exports `themis_main`, and the per-module TIR set must contain every reachable module in deterministic link order. Any mismatch fails closed with `MOD-ERR-INTERFACE-MISMATCH` and no executable is produced.
3. **Object emission:** each module TIR is compiled with `themis-llvm::build::build_module_object_with_opt`: a relocatable Mach-O object without startup/link; the entry module may export `themis_main`, library modules may not.
4. **LLVM lowering:** `dispatch_external` loads the target module's dispatch slot (`themis_slot_<esc(module_id)>__<esc(export_name)>`, declared as an external global in the caller) and calls through it with the contract signature; the target object defines that slot as a global pointing at its own exported function. External record types use their structural TIR fields; external enum layout needs an imported enum definition in the contract and is rejected with a clear `LLVM-E-ABI` error in this increment.
5. **Link:** `themis-llvm::build::link_module_objects` links the module objects in deterministic link order plus the entry module's host startup object and host-runtime archive, using the same fixed-basename intermediate and `-Wl,-S -Wl,-reproducible` flags as the single-module executable path. Identical inputs produce byte-identical objects and executable.
6. **Build plan:** `--emit-build-plan-json <file>` writes canonical `themis.build_plan.v1` JSON: `schema_version`, `entry_module`, `abi_profile_version`, `target_triple`, `tir_schema_version` (`0.0.10`), `link_order` and `modules` sorted by module ID (source path, interface hash, sorted direct imports with hashes). The existing text `--emit-build-plan` projection stays for the selfhost bridge.

The default build **still** uses merged lowering and the single-module executable path; `--separate` is the opt-in path until the link tests are green and the subset is extended. The per-module objects have their own `.ll`/`.provenance.json`/`.build.json` sidecars from `build_module_object`, keyed by the object path; build-plan/provenance binding of per-module object digests is a following refinement. External enum types, exported constants/capabilities/records/enums, imported capabilities, cross-module function values and `--lib` separate builds remain outside this increment (`MOD-ERR-UNSUPPORTED` or `BUILD-E-*`), and type checking still uses the merged module rather than a per-module checker reading only provider interfaces.

## 5. Merged lowering is not separate compilation

The workspace driver resolves the module graph and then links the reachable modules into one synthetic Themis module for the existing checker, lowerer and LLVM backend:

- The entry module keeps its identity, header and export names; its `fn`, `const` and `capability` exports remain in the TIR export table.
- Every non-entry module has its top-level type and value names renamed with a deterministic per-module prefix, and local bindings, parameters, generic parameters and match bindings that share a name are renamed the same way. Qualified references are checked for export visibility and rewritten to the target's linked name. Import declarations are removed.
- Non-entry `export` wrappers are stripped, so only the entry module's exports reach TIR and the ABI. This is the reason `dispatch` in an imported module is rejected with `MOD-ERR-UNSUPPORTED`.

Consequences and limits of this slice:

- The default build still compiles one merged TIR module: per-module TIR, objects, the link verifier and multi-object linking are available only through `--emit-module-tir` / `--separate` (sections 3-4) for the function-only subset, and there is no runtime loader. The default checker/lowerer still uses the merged module.
- `--lib` emits one object for the linked graph, not a library object per module.
- The manifest shape is a prototype read only by the workspace driver. The closed `themis.package_manifest.v1` reader in `themis-pkg`, package lock/MVS/store resolution, cross-package imports and the standard-library packaging decision are unchanged.
- Trait exports, imported traits in impl heads and cross-module coherence are not implemented. Exported records and enums may appear in entry signatures and are linked; the local public-type rule is checked by interface extraction, but there is no consumer-side interface compatibility check beyond manifest pins.
- Importing `load`/`unload` semantics, selective imports, glob imports, re-exports and cyclic imports are not implemented. Cycles are rejected.
- The deterministic mangling prefix is derived from the module IDs; a collision with a user identifier that literally spells the mangled name is not checked. The mangled names are an implementation detail and not a stable syntax.
- The text `--emit-build-plan` output is a deterministic projection for the selfhost bridge; `--emit-build-plan-json` produces the `themis.build_plan.v1` record (section 4). Build provenance is still the existing single-module provenance and does not yet bind per-module interface/object digests.

## 6. Verification and next stages

`tests/imports` builds and runs 9 positive multi-file programs (including records, enums, constants, capabilities, a three-module chain and a workspace with manifest interface pins), checks determinism across two builds and reversed import order, validates per-module TIR 0.0.10 for the function-only workspaces, builds and runs those workspaces with `--separate` (objects and executable byte-identical across two builds, `themis.build_plan.v1` identical) and asserts 32 negative diagnostics by code, file, line, column and message field; see [`tests/imports/RESULTS.md`](../tests/imports/RESULTS.md). The `themis-modules` crate tests cover deterministic interface hashes, body/private independence, the public-type rule, import binding, record verification and per-module TIR splitting/external-call determinism. `tests/tir` exercises the TIR 0.0.10 external-reference fixtures, and `tests/diagnostics` carries a golden snapshot for each `MOD-ERR-*` code.

The next stages remain: extend the per-module object/link subset to exported constants, capabilities and types (import contracts with type definitions and const/capability external forms), replace merged type checking with a per-module checker that reads only provider interface records and links interfaces at load/link time, bind per-module object digests into build plan/provenance, then package/MVS/store integration, runtime loading and the self-hosted compiler split. The TIR schema artifact (`spec/tir/themis-tir-schema.md`) still publishes 0.0.9 and must be republished for 0.0.10 together with its fixture/hash counts; until that release action, treat 0.0.10 as an approved additive prototype accepted alongside 0.0.9. Until the object/link stages land, treat `--workspace` as a supported prototype for single-package static programs only.
