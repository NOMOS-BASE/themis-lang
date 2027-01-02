# Package module table: manifest schema 1.1 and `themis.package_module_table.v1`

Status: implementation record for the package-tool slice, its build-driver integration and the opt-in build-record sidecar and consumer verifier (non-normative). Date: 2 January 2027; driver integration added the same day, publication refreshed as THEMIS-PKG-001 0.1.1, build-record sidecar published in THEMIS-PKG-001 0.2.0, consumer verifier published in 0.2.1. This note records the manifest schema 1.1 `modules` contract, the deterministic module table that `themis-pkg` derives from the root manifest, the lock and the verified package set, the public Rust API and the `module-table` command. It implements the package-side part of section 4.2 of [the module import design proposal](./module-import-resolution.md). The contract is published normatively in [THEMIS-PKG-001 version 0.2.1](../../spec/packaging/themis-package-manifest.md) section 3.4, section 10, section 11 and section 11.6; the driver consumption, `themis.build_plan.v2` contract and `themis.package_build_record.v1` sidecar are described in [module imports](../module-imports.md) sections 5.2 and 5.3.

The build driver consumes the table for canonical package workspaces: it resolves through `themis_pkg::module_table::resolve_from_files`, links source files resolved from the table (`link_workspace_from_sources`), checks module header `id`s against manifest entries, extracts interfaces and writes `themis.build_plan.v2` with root/lock/table hashes, package records, module package bindings and interface hashes. The opt-in `--emit-build-record <file>` sidecar `themis.package_build_record.v1` binds the plan, table, package and interface bindings, per-module TIR/object hashes and the artifact hash. The consumer command `themis-pkg verify-build-record` recomputes those bindings from the manifest, lock, store/`local_path` sources, existing artifact/object files and optional plan/TIR evidence, and detects tamper/missing/wrong inputs. Embedding/attesting the sidecar in the existing provenance records, data-only package records, canonical-manifest interface pins and runtime loading remain out of scope (section 7.3). The package manifest specification, JSON Schema and check tool publish manifest record schema 1.1 (with schema 1.0 still accepted), `themis.package_module_table.v1` and (since 0.2.0) `themis.package_build_record.v1`; the 0.2.1 PATCH adds the verifier contract and corrects the TIR hash record shape. Remaining general-document pins are listed in section 7.2.

## 0. Scope and terms

| Term | Meaning in this note |
|---|---|
| Package manifest | `themis.manifest.json`, a `package_manifest` record. Schema 1.1 adds an optional closed `modules` array to the existing schema 1.0 record. |
| Module entry | One `{id, path}` object in the manifest `modules` array. `id` is the stable module ID; `path` is relative to the package directory. |
| Module table | The `themis.package_module_table.v1` record and its Rust representation. It maps every module in the build package set to one package, content hash and resolved source path. |
| Package set | The root package plus every pin in `themis.lock.json`, as selected by the unchanged package-level MVS resolver. |
| Module-aware build | A build that requests the module table. It needs every package in the set to declare a `modules` listing. |

## 1. Manifest schema 1.1

### 1.1 Compatibility

- A schema 1.0 manifest parses unchanged. It has no `modules` member, and `manifest.modules()` returns `None`.
- A schema 1.1 manifest parses regardless of whether `modules` is present. `modules` is optional because a package that carries only data or evidence owns no modules.
- A schema 1.0 manifest that contains `modules` is rejected with `PKG-ERR-SCHEMA`; a reader does not silently upgrade a record.
- Any schema version other than `1.0` and `1.1` is rejected with `PKG-ERR-SCHEMA`.
- `modules` is part of the manifest value, so it enters `Manifest::body_hash()` and the lock `root.manifest_hash` binding. The package content hash covers the files under the package directory, not the manifest; changing a module path changes the manifest body hash, and changing a module file changes the content hash.

The closed schema 1.1 manifest member set is the schema 1.0 member set plus `modules`. No other field changes.

### 1.2 `modules` entries

`modules` is an array of closed `{id, path}` objects:

```json
"modules": [
  { "id": "app.alpha", "path": "src/alpha.themis" },
  { "id": "app.main", "path": "src/main.themis" }
]
```

Validation rules:

| Rule | Error code |
|---|---|
| `modules` is an array, not an object or null | `PKG-ERR-SCHEMA` |
| Each entry is an object with exactly `id` and `path` | `PKG-ERR-SCHEMA` |
| Module IDs are unique within the manifest | `PKG-ERR-MODULE-DUPLICATE` |
| Module IDs are sorted strictly ascending by byte value | `PKG-ERR-SCHEMA` |
| Module ID is non-empty ASCII, dot-separated `lower_snake_case` segments: first character of each segment is lowercase ASCII, the rest are lowercase ASCII letters, digits or `_` | `PKG-ERR-SCHEMA` |
| `path` is a package-relative path: non-empty ASCII, no leading `/`, no `\`, no empty, `.` or `..` segment, no trailing slash, characters limited to ASCII alphanumerics plus `_`, `.`, `-` | `PKG-ERR-PATH-ABSOLUTE` |

The module ID grammar admits the existing style (`std.core.types`, `imports.manifest.app`, `pkg.mod.core`). A package-name prefix is not mandatory. A package may own several module IDs.

### 1.3 Coverage of module sources

The module table also rejects a module path that the package content tree excludes, because the content hash would not cover that source. The rejected forms are:

- a top-level path whose first segment starts with `.`;
- any path with a `.themis` segment, because content hashing skips `.themis` directories;
- the top-level record files `themis.manifest.json`, `themis.lock.json`, `themis.provenance.json`, `reproducibility-report.json` and `resolver-determinism-report.json`.

These return `PKG-ERR-SCHEMA` from module table resolution. A path that resolves through a symbolic link, or that canonicalizes outside the package directory, returns `PKG-ERR-PATH-ABSOLUTE`.

### 1.4 Missing listings

The manifest parser keeps `modules` optional. The module table resolver requires a listing from the root package and from every selected package:

- `modules: []` is a valid listing and marks a data-only package; it contributes no modules.
- An omitted `modules` member, or any schema 1.0 manifest, returns `PKG-ERR-MODULE-MISSING` when the module table is requested.

This matches the proposal sentence that a package that carries only data or evidence may omit `modules` or use an empty array: omitting is allowed by the manifest reader, and an explicit empty array is required to participate in a module-aware build.

## 2. Resolution algorithm

The public entry points live in [module_table.rs](../../compiler/crates/pkg/src/module_table.rs). Resolution is derived only from the root manifest, the lock, the store root, the root directory and the build profile:

1. Load the manifest and lock. `resolve_from_files` parses both; `resolve` accepts already-loaded `Manifest` and `LockRecord` values.
2. Check every `local_path` pin has a directory. The resolver uses `root_dir.join(locator)` first and then the same fallback candidates as `verify-lock`. A missing directory returns `PKG-ERR-PACKAGE-MISSING`.
3. Run `verify::verify_lock_with_manifest`. This verifies the root content hash, the lock root binding and `source_revision`, the release-profile restrictions, every store entry content hash and every local pin content hash. Failures keep their existing codes (`PKG-ERR-HASH-MISMATCH`, `PKG-ERR-LOCK-STALE`, `PKG-ERR-MUTABLE-DEP`, `PKG-ERR-UNPINNED-DEP`, and so on). MVS is not re-run; the pins are the resolved package set.
4. Require the root `modules` listing.
5. Build the package list: root first, then each lock pin in lock order. Store pins load the verified store manifest through `store::load_entry_manifest`; `local_path` pins read the package manifest from the resolved directory. Pin name and version must match the loaded manifest.
6. Check the dependency closure: every dependency name of the root and of each selected package must be a lock pin. A development lock that omits a declared dependency returns `PKG-ERR-UNPINNED-DEP`.
7. For each package require its `modules` listing and build one record per entry. Reject a module ID already claimed by another package with `PKG-ERR-MODULE-DUPLICATE`. Module files must exist as regular files; a missing file returns `PKG-ERR-MODULE-MISSING`.
8. Sort records by `module_id` byte value and emit the canonical record.

The table never auto-discovers `.themis` files. A file not listed in `modules` is not a module source, even when it lives under the package directory.

### 2.1 Path resolution

| Package source | Package directory | `resolved_path` |
|---|---|---|
| Root package | Directory of `themis.manifest.json` | `<manifest dir>/<package-relative path>` |
| `local_path` pin | `root_dir/<locator>` | `<package dir>/<package-relative path>` |
| `store` pin | `<store>/<algorithm>/<shard>/<digest>/content` | `<content dir>/<package-relative path>` |

`resolved_path` is the path the resolver opened. It is absolute when the manifest path, `root_dir` or store root is absolute, and relative when they are relative. `table_hash` excludes it; see section 3.2.

## 3. Canonical record `themis.package_module_table.v1`

### 3.1 Fields

The record is canonical JCS JSON with sorted keys and no trailing newline in files.

| Field | Type | Meaning |
|---|---|---|
| `schema_version` | string | Always `themis.package_module_table.v1`. |
| `record_kind` | string | Always `package_module_table`. |
| `build_profile` | string | `release` or `development`, the profile used to verify the lock. |
| `root` | object | Closed `{name, version, manifest_hash, content_hash}` for the root package. `manifest_hash` is the manifest body hash that the lock binds. |
| `lock_hash` | digest record | SHA-256 of the canonical lock bytes. |
| `modules` | array | Records sorted strictly ascending by `module_id`. Empty when no package owns a module. |
| `table_hash` | digest record | Table digest defined in section 3.2. |

Each module record is closed:

| Field | Type | Meaning |
|---|---|---|
| `module_id` | string | Stable module ID from the manifest entry. |
| `package` | string | Owning package name. |
| `version` | string | Owning package version. |
| `content_hash` | digest record | Owning package content hash, equal to the pin content hash or the root manifest content hash. |
| `source_kind` | string | `store` or `local_path`. A root package is always `local_path`. |
| `source_locator` | string | Pin source locator (`sha-256:<digest>` or the `local_path` locator). The root package uses `.`. |
| `path` | string | Package-relative module source path from the manifest entry. |
| `resolved_path` | string | Path the resolver opened; see section 2.1. |

Every hash uses the three-member digest record `{canonicalization_version, hash_algorithm, digest}` with `jcs-rfc8785-1` and `sha-256`, matching the lock, provenance and reproducibility records.

### 3.2 `table_hash`

`table_hash` is the SHA-256 digest record of the canonical JSON of the record after:

- removing `table_hash` itself;
- removing each module's `resolved_path`.

The projection binds the root name, version, manifest hash and content hash, the lock hash, the build profile, and each module's ID, owning package, version, content hash, source kind, source locator and package-relative path. It does not bind the checkout or store location. Two checkouts with the same packages and layout therefore produce the same `table_hash`; their canonical bytes differ only in `resolved_path`.

`validate_module_table_value` checks the closed shape, module ID grammar, path grammar, sorting, digest records and the recomputed `table_hash`. `module_table_hash` recomputes the digest directly from a record value. Both are public so a driver can verify a table before consuming it.

### 3.3 Example

The record for the single-package fixture [`tests/packages/fixtures/modules/single`](../../tests/packages/fixtures/modules/single), invoked from the package directory with relative paths:

```json
{
  "build_profile": "release",
  "lock_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "959c0f40b027791c0358f6b0c926043ed32b5c7b704740291dc2806a4dc3b8ca",
    "hash_algorithm": "sha-256"
  },
  "modules": [
    {
      "content_hash": {
        "canonicalization_version": "jcs-rfc8785-1",
        "digest": "7b0310c13042c2539684019d6fa23dab7c745d304cf4f5f8e8c2e940f63ec750",
        "hash_algorithm": "sha-256"
      },
      "module_id": "app.alpha",
      "package": "mod_app",
      "path": "src/alpha.themis",
      "resolved_path": "src/alpha.themis",
      "source_kind": "local_path",
      "source_locator": ".",
      "version": "0.1.0"
    },
    {
      "content_hash": {
        "canonicalization_version": "jcs-rfc8785-1",
        "digest": "7b0310c13042c2539684019d6fa23dab7c745d304cf4f5f8e8c2e940f63ec750",
        "hash_algorithm": "sha-256"
      },
      "module_id": "app.main",
      "package": "mod_app",
      "path": "src/main.themis",
      "resolved_path": "src/main.themis",
      "source_kind": "local_path",
      "source_locator": ".",
      "version": "0.1.0"
    }
  ],
  "record_kind": "package_module_table",
  "root": {
    "content_hash": {
      "canonicalization_version": "jcs-rfc8785-1",
      "digest": "7b0310c13042c2539684019d6fa23dab7c745d304cf4f5f8e8c2e940f63ec750",
      "hash_algorithm": "sha-256"
    },
    "manifest_hash": {
      "canonicalization_version": "jcs-rfc8785-1",
      "digest": "6e9f1115f6b0599f222ea4d219ae1d2d60cb208803cb10895470b09b845d4f75",
      "hash_algorithm": "sha-256"
    },
    "name": "mod_app",
    "version": "0.1.0"
  },
  "schema_version": "themis.package_module_table.v1",
  "table_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "e81262318b5e5472ebc83ed5d505bd11345cf582e2ae4acfd804a7365351f168",
    "hash_algorithm": "sha-256"
  }
}
```

## 4. Rust API and CLI

### 4.1 Rust API

Public items are exported from `themis_pkg::module_table`:

```rust
pub const PACKAGE_MODULE_TABLE_SCHEMA: &str = "themis.package_module_table.v1";
pub const PACKAGE_MODULE_TABLE_RECORD_KIND: &str = "package_module_table";

pub struct ModuleTableRequest<'a> {
    pub manifest_path: &'a Path,
    pub manifest: &'a Manifest,
    pub lock: &'a LockRecord,
    pub store_root: &'a Path,
    pub root_dir: &'a Path,
    pub profile: BuildProfile,
}

pub fn resolve(request: &ModuleTableRequest<'_>) -> Result<ModuleTable>;
pub fn resolve_from_files(
    manifest_path: &Path,
    lock_path: &Path,
    store_root: &Path,
    root_dir: &Path,
    profile: Option<BuildProfile>,
) -> Result<ModuleTable>;
pub fn module_table_hash(value: &Value) -> Result<Digest>;
pub fn validate_module_table_value(value: &Value) -> Result<()>;
```

`resolve_from_files` uses the lock's `build_profile` when `profile` is `None`. `ModuleTable` exposes `modules()`, `module(id)`, `root()`, `hash()`, `to_value()`, `canonical_bytes()` and `canonical_json()`. `ModuleRecord` exposes `module_id`, `package`, `version`, `content_hash`, `package_path`, `resolved_path` (a `PathBuf`), `source_kind` and `source_locator`. The build driver calls `resolve_from_files` after loading the root manifest and lock, maps each record to a `SourceModule` for the source loader, checks module header IDs (`MOD-ERR-ID-MISMATCH`) and records the extracted interface hashes in `themis.build_plan.v2`; see [module imports](../module-imports.md) section 5.

The `Manifest` API adds:

```rust
pub const MANIFEST_SCHEMA_1_0: &str = "1.0";
pub const MANIFEST_SCHEMA_1_1: &str = "1.1";
pub struct ModuleEntry { pub id: String, pub path: String }
pub fn validate_module_id(id: &str) -> Result<()>;
impl Manifest {
    pub fn schema_version(&self) -> &str;
    pub fn modules(&self) -> Result<Option<Vec<ModuleEntry>>>;
    pub fn require_modules(&self) -> Result<Vec<ModuleEntry>>;
}
```

### 4.2 CLI

```text
themis-pkg module-table <MANIFEST> [--lock FILE] [--store DIR]
                        [--root-dir DIR] [--profile release|development]
                        [--json] [--out FILE]
```

`<MANIFEST>` may also be passed as `--manifest FILE`. Defaults are `themis.manifest.json`, `themis.lock.json`, `.themis/store`, root directory `.`, and the lock's build profile. `--json` prints the canonical record followed by one newline. `--out FILE` writes the canonical bytes without a newline. Without `--json`, the command prints a human-readable summary with `schema`, `root`, `lock_hash`, `profile`, `modules`, one line per module, and `table_hash`. Errors go to stderr with their `PKG-ERR-*` code and exit code 1.

## 5. Error behaviour

| Situation | Error |
|---|---|
| Schema 1.0 manifest with `modules`, unknown schema version, unsorted or malformed module entry, invalid module ID, non-array `modules` | `PKG-ERR-SCHEMA` |
| Duplicate module ID inside a manifest or across two selected packages | `PKG-ERR-MODULE-DUPLICATE` |
| Absolute, `..`, non-ASCII or malformed module path; symlink traversal or canonical path outside the package root | `PKG-ERR-PATH-ABSOLUTE` |
| Module path in the excluded content-tree files or directories | `PKG-ERR-SCHEMA` |
| Missing `modules` listing on the root or a selected package; listed module file missing or not a regular file | `PKG-ERR-MODULE-MISSING` |
| Missing `local_path` package directory | `PKG-ERR-PACKAGE-MISSING` |
| Stale lock, root content drift, store content drift, tampered entry, missing store entry | Existing `PKG-ERR-LOCK-STALE`, `PKG-ERR-HASH-MISMATCH` |
| Release build with a `local_path` pin, development lock accepted for release | Existing `PKG-ERR-MUTABLE-DEP`, `PKG-ERR-UNPINNED-DEP` |
| Dependency absent from the pin set | `PKG-ERR-UNPINNED-DEP` |

The module table runs the lock verifier before reading a module source. A package whose content hash does not verify never contributes a module record.

## 6. Tests and evidence

- [compiler/crates/pkg/tests/module_table.rs](../../compiler/crates/pkg/tests/module_table.rs) adds 15 integration tests: schema 1.1 parsing and 1.0 compatibility, duplicate and malformed entries, ID and path negatives, single-package sorting and unlisted-file exclusion, MVS multi-package selection (1.2.0 chosen over 1.0.0 and 1.4.0), duplicate IDs across packages, missing listing and missing files (local and store), content-tree exclusions, symlink traversal, store tamper/missing entry, development `local_path` resolution and drift/missing package, stale lock and incomplete development lock, portable `table_hash`, closed record validation, the loaded-record API and the CLI.
- `cargo test --manifest-path compiler/Cargo.toml -p themis-pkg` passes 55 tests: 3 CLI, 8 digest/manifest, 15 module table, 14 resolver, 7 store/provenance, 8 verify.
- [compiler/crates/modules/tests/package_plan.rs](../../compiler/crates/modules/tests/package_plan.rs) adds 3 tests for source-resolved linking and `themis.build_plan.v2`: resolved source linking plus header-ID mismatch, package/table binding fields with canonical/portable bytes and missing-binding failure. `compiler/crates/modules/src/plan.rs` adds 3 unit tests for `themis.package_build_record.v1`: merged plan/merged-TIR/executable binding, separate per-module TIR/object/executable binding with TIR hashes from the TIR hash record, and object-artifact binding plus missing-binding/missing-artifact fail-closed errors. `cargo test -p themis-modules` passes 31 tests (3 build record unit, 9 interface, 5 link, 3 package plan, 5 per-module, 3 separate, 3 split).
- [tests/packages/run_packages_suite.py](../../tests/packages/run_packages_suite.py) grows from 41 to 81 cases. The 13 module-table cases cover single-package modules, deterministic and portable table digest, MVS selection with modules, duplicate IDs, invalid paths, missing module file, missing listing, schema 1.0 not module-aware, data-only dependency, store content verification, `local_path` development resolution, stale lock and CLI `--out`/human output. Ten driver build cases exercise `themis-build` end to end: store multi-package `--separate` build with plan-v2 root/lock/table/package/module-binding and interface-hash checks; repeated and portable build determinism; `local_path` development separate and merged builds with a transitive store pin; and failures for module header mismatch, missing lock, duplicate module ID, missing module file, stale lock, tampered store, local drift and missing local package. Seven build-record cases cover store `--separate` record bindings with unchanged plan/executable bytes, record/plan/artifact byte identity across copied checkout/store roots and repeated builds, merged `local_path` record, standalone separate `local_path` record without `--emit-build-plan-json`, tampered/missing executable and object verification failure, rejection with `--check`/prototype/scan/single-file builds, and merged store record. Eight verifier cases cover `themis-pkg verify-build-record` for store and `local_path` builds in separate and merged modes, with optional plan/module-TIR/merged-TIR evidence; tampered executable/object/module TIR/merged TIR/plan; record-hash tamper, non-canonical/invalid records, recomputed-hash tamper of root/lock/table/plan/interface/TIR/object/executable bindings and module/link tamper; wrong manifest/lock/store content; missing or mode-mismatched evidence and missing `--artifact`; and a two-build reproducibility check (identical record/plan/executable/object/TIR bytes, both verified). Two seed-record cases cross-check `spec/packaging/example-module-package` and `example-module-evidence/module-table.json` against the tool's generated lock and canonical table bytes. Tracked fixtures live under `tests/packages/fixtures/packages/mod_*` and `tests/packages/fixtures/modules/`; package build cases use the existing module packages.
- [compiler/crates/pkg/tests/build_record.rs](../../compiler/crates/pkg/tests/build_record.rs) adds 4 verifier unit tests: canonical seed/record-hash verification, `record_hash` coverage of every member, closed shape plus TIR hash record rejection (not `jcs-rfc8785-1`), and merged/executable/object shape conditions. `cargo test -p themis-pkg` passes 59 tests (4 build-record verifier, 15 module table, 14 resolver, 8 verify, 8 digest/manifest, 7 store/provenance, 3 CLI).
- [tests/imports/run_imports_suite.py](../../tests/imports/run_imports_suite.py) stays at 50 cases: 2 positive package workspaces (`package_local_import` with a development lock and `local_path` dependency; `package_store_import` with a release lock and tracked content-addressed store entry) build/run and emit per-module TIR and `--separate` artifacts, and both set `build_record` so their two `--separate` builds emit byte-identical `themis.package_build_record.v1` records whose hashes and bindings are validated; 5 negative package cases cover missing lock, duplicate module ID across packages, module header ID mismatch, missing module file and stale lock.
- `python3 spec/packaging/check-package.py` passes with 12 seed records schema-valid (including the schema 1.1 module package, its lock, the module table and the build-record seed) and 68 negative probes rejected; it recomputes the module table and build record hashes, checks the seed table bytes are canonical and equal to `themis-pkg module-table --out` output, and checks the build record's root/lock/module-table/module bindings, TIR hash canonicalization and mode/artifact shape.
- `python3 scripts/check-docs.py` passes 12/12 rules.

See [tests/packages/RESULTS.md](../../tests/packages/RESULTS.md) for the recorded run and the exact digests.

## 7. Driver integration, freeze pins and non-claims

### 7.1 Driver integration status and remaining limits

The driver integration listed here as pending in the package-side slice has landed:

1. **Consume the table.** `themis-build --workspace` detects a canonical package manifest (`"schema_version"` `"1.0"` or `"1.1"`), resolves `themis_pkg::module_table::resolve_from_files` with `--lock`/`--store`/`--root-dir` (defaults `<manifest dir>/themis.lock.json`, `<root-dir>/.themis/store`, workspace directory) and passes the resolved module files to `link_workspace_from_sources`; no source is scanned. A missing lock is `MOD-ERR-MANIFEST` with `themis-pkg resolve` guidance; `PKG-ERR-*` failures are `MOD-ERR-MANIFEST` with the package code in the actual text. Prototype `themis.package_manifest.v1.1` manifests and directory scans keep the legacy loader; canonical schema 1.0 cannot list modules and fails closed through the module table.
2. **Check module headers.** Parsing the resolved files checks duplicate IDs and each header `id` against the table entry (`MOD-ERR-ID-MISMATCH`), with `<package>:<path>` as the deterministic display in diagnostics and plan `source` before interface extraction.
3. **Record module bindings in the build plan and build record, and verify them.** Extracted interface hashes and direct-import hashes are recorded in `themis.build_plan.v2` together with the root manifest/content hashes, lock hash, module-table hash, package records and module package/table bindings (see [module imports](../module-imports.md) section 5.2). The opt-in `--emit-build-record <file>` sidecar `themis.package_build_record.v1` (section 5.3) binds `plan_hash`, root/lock/table hashes, build profile/mode, entry/link order, compiler/ABI/TIR identity, the per-module package/table binding, interface hash, TIR hash and object hash, and the executable/object hash, with a `record_hash` over the canonical record minus `record_hash`; it works for merged and separate builds, writes canonical JCS bytes without a trailing newline, and records no paths. The consumer command `themis-pkg verify-build-record` (THEMIS-PKG-001 0.2.1 section 11.6) recomputes `record_hash`, the manifest/lock/table/plan/interface/TIR/object/artifact bindings from the manifest, lock, store/`local_path` inputs, `themis-modules` frontend and supplied artifact files, with optional plan/TIR evidence checks; it rejects tampered/missing/wrong inputs with `PKG-ERR-HASH-MISMATCH`, `PKG-ERR-BUILD-RECORD` or the table's `PKG-ERR-*` codes. `themis.build_plan.v1` is unchanged for prototype/scan workspaces. **Not yet:** the existing single-module `themis.provenance.json` and ABI-closed `themis.build_provenance.v1` do not embed the build record; the record is unsigned; the driver does not re-verify artifacts automatically (verification is the explicit `themis-pkg` command); the verifier hashes existing native artifacts rather than rebuilding them and does not bind LLVM toolchain identity; the plan's `packages` array omits data-only packages that own no modules, and `modules` lists only reachable compiled modules; the artifact-kind `object` form is implemented in the builder and unit-tested but package-aware `--lib` output remains constrained by the workspace entry/`--lib` rule; `--host-bindings` and the LLVM toolchain are not separately bound beyond the compiler identity/opt level and the artifact hash.
4. **Per-module artifacts.** Package bindings are available to the plan for the separate path; per-module TIR/objects and the link verifier still key on module/content/interface hashes from the graph rather than carrying a package record inside each artifact. **Not yet:** package fields in TIR/object metadata or link-verifier checks of package identity.
5. **Manifest forms.** The driver supports both: canonical `"schema_version": "1.0"`/`"1.1"` manifests go through the package table, while prototype `"themis.package_manifest.v1.1"` manifests and directory scans go through the legacy loader (object-map modules and `interface_hash` pins remain available there). Canonical schema 1.1 module entries are closed `{id, path}` entries and carry no interface pins; package-aware builds compute and record interface hashes instead. `themis-interface workspace` still uses the prototype/scan loader and does not consume the package table.

### 7.2 Publication status and remaining pins

Published as THEMIS-PKG-001 **0.2.1** (PATCH; 0.2.0 remains the MINOR publication that added the build record; manifest record schema 1.0/1.1, the module table record and all other family record schemas are unchanged; the build record members are unchanged):

| File | Published change |
|---|---|
| [spec/packaging/themis-package-manifest.md](../../spec/packaging/themis-package-manifest.md) | Artifact version 0.2.1. Adds section 11.6 `themis-pkg verify-build-record` (command, recomputation steps, optional plan/TIR evidence, failure rules, limits), `PKG-ERR-BUILD-RECORD`, `PKG-VERIFY-01`; updates section 11.5/12.3 limits and section 12.4 counts (`tests/packages` 81/81 including 8 verifier cases; `themis-pkg` 59 crate tests; `themis-modules` 31 tests; 12 seed records and 68 probes). Corrects the schema TIR hash record shape (`modules[].tir_hash`, `outputs.merged_tir_hash` use TIR canonical form version 0.0.9/0.0.10, SHA-256). The section 11 build-record member contract from 0.2.0 is unchanged. |
| [spec/packaging/themis-package-manifest.schema.json](../../spec/packaging/themis-package-manifest.schema.json) | Title/description artifact version 0.2.1; adds `tir_digest_record` and uses it for build-record TIR hashes (merged/separate shape rules updated); `package_build_record` fields and all other record definitions are unchanged. |
| [spec/packaging/check-package.py](../../spec/packaging/check-package.py) | Validates 12 seed records, including the regenerated `example-module-evidence/build-record.json` with `0.0.10` TIR hashes; recomputes `table_hash` and `record_hash`; 68 negative probes (adds TIR hash canonicalization probe); checks artifact version 0.2.1 metadata lockstep and that manifest 1.0/1.1, module table v1 and build record v1 remain the record schemas. |
| [spec/packaging/example-module-package/](../../spec/packaging/example-module-package/themis.manifest.json), [spec/packaging/example-module-evidence/module-table.json](../../spec/packaging/example-module-evidence/module-table.json) and [spec/packaging/example-module-evidence/build-record.json](../../spec/packaging/example-module-evidence/build-record.json) | Unchanged schema 1.1 seed package, lock and canonical module table; build-record seed uses `0.0.10` TIR hash records for the illustrative module TIR hashes and has recomputable `record_hash` (`a709c0b2...`). |

The driver-facing docs updated with this integration are [docs/design/module-import-resolution.md](./module-import-resolution.md) and this note; [docs/module-imports.md](../module-imports.md) is owned by the imports workstream in this round and was not edited here (pin listed below). [THEMIS-PKG-001 0.2.1](../../spec/packaging/themis-package-manifest.md) section 11.6 is the normative consumer-verifier contract; this note records the implementation and tests.

Remaining pins to sweep (general documentation is owned by docs-specs and other workstreams):

| Pin | Current state / action |
|---|---|
| `CHANGELOG.md`, `README.md`, `docs/README.md`, `docs/landing.md`, `docs/feature-roadmap.md`, `docs/technical-roadmap.md`, `docs/plan/build-plan.md`, `spec/documentation-index.md`, `docs/releases/v0.6.0.md`, `docs/manual.md`, `docs/getting-started.md` | The 0.6.0 entries are aligned to THEMIS-PKG-001 0.2.0 and packages 73/73. Sweep to THEMIS-PKG-001 **0.2.1**, packages **81/81**, and add `themis-pkg verify-build-record` / the consumer verification contract to the package driver/CLI rows and limits (the sidecar is unsigned, is verified manually via the command, and the verifier hashes existing artifacts rather than rebuilding them). The 0.5.0/0.4.0/0.3.0 history remains historical. |
| `spec/registry/themis-registry.md` | Version table consumes THEMIS-PKG-001 0.2.0; registry owner should review against 0.2.1 (schema 1.0-1.1 unchanged by this slice). |
| `docs/module-imports.md` | Imports workstream owner in this round: update header to THEMIS-PKG-001 0.2.1, section 5.3 with the `verify-build-record` verifier/0.2.1 TIR hash record correction, and section 7 packages count 81/81. |

### 7.3 Non-claims

- The package-side record contract in sections 1-4 is unchanged; the driver integration of section 7.1 consumes it, and the opt-in build-record sidecar binds the plan/table/interface/TIR/object/artifact digests. This note does not claim runtime loading, package fields inside per-module TIR/object metadata, an ABI-closed provenance record that embeds the sidecar, artifact signing or driver-side re-verification after build.
- Module IDs are globally unique across the selected package set. The table does not resolve module imports or aliases; that remains the driver and module-graph work.
- Module headers, interface records, interface hashes and ABI checks are not read. The table binds source location and content identity only.
- MVS stays package-level. No module-level resolver, module-level lock pin or second version selection is introduced. The lock format and resolver behavior are unchanged.
- The table is not a committed lock record. It is a derived record for the driver and build evidence; `themis.lock.json` remains the package authority.
- The normative publication of 0.2.1 in section 7.2 covers the package-side contract, the implemented driver integration, the build record and the consumer verifier; [module imports](../module-imports.md) sections 5.2-5.3 give the driver-facing build-plan v2 and sidecar contract. General-document pins in section 7.2 remain pending until their owners update them.
