# Package module table: manifest schema 1.1 and `themis.package_module_table.v1`

Status: implementation record for the package-tool slice (non-normative). Date: 2 January 2027. This note records the manifest schema 1.1 `modules` contract, the deterministic module table that `themis-pkg` derives from the root manifest, the lock and the verified package set, the public Rust API and the `module-table` command. It implements the package-side part of section 4.2 of [the module import design proposal](./module-import-resolution.md). The contract is published normatively in [THEMIS-PKG-001 version 0.1.0](../../spec/packaging/themis-package-manifest.md) section 3.4 and section 10.

This slice does not claim package imports end to end. The build driver still has to consume the table, check each module header `id` against its manifest entry, extract interfaces and bind interface hashes to modules, and carry the table into the build plan and provenance. The package manifest specification, JSON Schema and check tool now publish manifest record schema 1.1 (with schema 1.0 still accepted) and `themis.package_module_table.v1`; the remaining general-document version pins are listed in section 7.2.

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

`resolve_from_files` uses the lock's `build_profile` when `profile` is `None`. `ModuleTable` exposes `modules()`, `module(id)`, `root()`, `hash()`, `to_value()`, `canonical_bytes()` and `canonical_json()`. `ModuleRecord` exposes `module_id`, `package`, `version`, `content_hash`, `package_path`, `resolved_path` (a `PathBuf`), `source_kind` and `source_locator`. The build driver can therefore request the table after it loads the manifest and lock, or from files, and read modules by ID; it must still check module headers and extract interfaces.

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
- [tests/packages/run_packages_suite.py](../../tests/packages/run_packages_suite.py) grows from 41 to 56 cases. The 13 module cases cover single-package modules, deterministic and portable table digest, MVS selection with modules, duplicate IDs, invalid paths, missing module file, missing listing, schema 1.0 not module-aware, data-only dependency, store content verification, `local_path` development resolution, stale lock and CLI `--out`/human output; 2 seed-record cases cross-check `spec/packaging/example-module-package` and `example-module-evidence/module-table.json` against the tool's generated lock and canonical table bytes. New tracked fixtures live under `tests/packages/fixtures/packages/mod_*` and `tests/packages/fixtures/modules/`.
- `python3 spec/packaging/check-package.py` passes with 11 seed records schema-valid (including the schema 1.1 module package, its lock and the module table) and 47 negative probes rejected; it recomputes the module table hash and checks the seed table bytes are canonical and equal to `themis-pkg module-table --out` output.
- `python3 scripts/check-docs.py` passes 12/12 rules.

See [tests/packages/RESULTS.md](../../tests/packages/RESULTS.md) for the recorded run and the exact digests.

## 7. Driver integration, freeze pins and non-claims

### 7.1 What the driver still must do

1. Consume `themis_pkg::module_table` after package resolution, and pass the verified module paths into the workspace loader instead of discovering `.themis` files.
2. Check each module file header `id` against the manifest entry (the existing `MOD-ERR-ID-MISMATCH` rule) and reject a mismatch before interface extraction. The package table deliberately does not parse Themis source.
3. Bind extracted interface hashes to these module records and add the module table plus interface hashes to `themis.build_plan.v1` and build provenance. The table has no interface fields.
4. Carry module package bindings into per-module TIR/objects and the link verifier.
5. Reconcile the driver's prototype workspace manifest reader with the canonical schema 1.1 form. The prototype fixtures under `tests/imports/cases` currently use a shorthand `"schema_version": "themis.package_manifest.v1.1"` and, in one positive case, an unsorted `modules` array. The package tooling accepts only the canonical `"schema_version": "1.1"` with modules sorted by ID; the driver must either read the canonical form or map the prototype shorthand before calling this API. These fixtures are owned by the imports workstream and are not changed here.

### 7.2 Publication status and remaining pins

Published in this task (THEMIS-PKG-001 version 0.1.0, manifest record schema 1.1; other family records remain schema 1.0):

| File | Published change |
|---|---|
| [spec/packaging/themis-package-manifest.md](../../spec/packaging/themis-package-manifest.md) | Artifact version 0.1.0; manifest record schema 1.0/1.1 compatibility and 1.0+modules rejection; section 3.4 module entries and schema 1.1 rules; section 10 `themis.package_module_table.v1` fields, failure rules, determinism, API and CLI; section 2.4 module table hash projection; new error codes; `PKG-MODULE-01` and `PKG-TABLE-01`; driver-wiring limit recorded. |
| [spec/packaging/themis-package-manifest.schema.json](../../spec/packaging/themis-package-manifest.schema.json) | Manifest `schema_version` enum `1.0`/`1.1`; 1.0 excludes `modules`; closed `module_entry` with module ID and content-tree-covered path patterns; module table record definitions. |
| [spec/packaging/check-package.py](../../spec/packaging/check-package.py) | Validates 11 seed records, including `example-module-package/` and `example-module-evidence/module-table.json`; recomputes `table_hash`; 47 negative probes cover the 1.0/1.1 rules, module paths, duplicates, body-hash coverage, table bindings and the `resolved_path` exclusion. |
| [spec/packaging/example-module-package/](../../spec/packaging/example-module-package/themis.manifest.json) and [spec/packaging/example-module-evidence/module-table.json](../../spec/packaging/example-module-evidence/module-table.json) | Schema 1.1 seed package with two modules and one unlisted source, its canonical empty-pin release lock, and the canonical derived module table. |

Remaining version pins in general documentation, owned by task-33 and other workstreams and not edited here:

| File | Current pin to update |
|---|---|
| `CHANGELOG.md` | Current-release affected-document list names THEMIS-PKG-001 at 0.0.1; the 31 December 2026 entry records version 0.0.1 and record schema 1.0. Add the 0.1.0/schema 1.1 entry and new record kind. |
| `docs/plan/build-plan.md` | Companion artifact table and WP-20 summary record THEMIS-PKG-001 0.0.1 and record schema 1.0 (package cases 41/41, crate tests 40); update to 0.1.0, schema 1.1, 56/56 package cases and 55 crate tests. |
| `spec/documentation-index.md` | `spec/packaging/` inventory, change log and version index record THEMIS-PKG-001 0.0.1 and record schema 1.0. |
| `spec/registry/themis-registry.md` | Version fields table consumes THEMIS-PKG-001 0.0.1 record schema 1.0; review for the 1.1 compatibility statement. |
| `docs/README.md` | Add this design note and the updated packaging artifact note to the document hub if the lead wants them indexed. |
| `docs/design/module-import-resolution.md` | Section 4.2 and the stage table can record that manifest schema 1.1, the package module table, module-table CLI and store/local resolution landed. |
| `docs/module-imports.md` | Owner: imports workstream. Record that the driver consumes `themis_pkg::module_table` once wired, and note the canonical manifest schema 1.1 form. |

### 7.3 Non-claims

- This slice is not package imports end to end. No driver, TIR, object, link or runtime behavior changes are included.
- Module IDs are globally unique across the selected package set. The table does not resolve module imports or aliases; that remains the driver and module-graph work.
- Module headers, interface records, interface hashes and ABI checks are not read. The table binds source location and content identity only.
- MVS stays package-level. No module-level resolver, module-level lock pin or second version selection is introduced. The lock format and resolver behavior are unchanged.
- The table is not a committed lock record. It is a derived record for the driver and build evidence; `themis.lock.json` remains the package authority.
- The normative publication in section 7.2 covers the package-side contract only. The driver-wiring limits of section 7.1 and section 11.4 of THEMIS-PKG-001 still apply; general documentation pins in section 7.2 remain pending until their owners update them.
