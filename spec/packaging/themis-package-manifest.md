# Themis Package Manifest, Lock Record, Store and Build Provenance Companion Artifact, version 0.2.1

## Companion artifact: on-disk manifest and lock record, deterministic MVS resolver, content-addressed store, SLSA-style build provenance and reproducible build rules

**Document ID:** THEMIS-PKG-001  
**Version:** 0.2.1  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §13; §23.1  
**Date:** 2 January 2027  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 §13](../architecture/themis-architecture-spec.md))  
**Decision records:** [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md), [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md), [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md), [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)  
**Schema file:** [`spec/packaging/themis-package-manifest.schema.json`](themis-package-manifest.schema.json)  
**Record kinds:** `themis.package_manifest.v1`, `themis.package_lock.v1`, `themis.package_provenance.v1`, `themis.reproducibility_report.v1`, `themis.resolver_determinism_report.v1`, `themis.package_yank.v1`, `themis.package_yank_index.v1`, `themis.package_module_table.v1`, `themis.package_build_record.v1`  
**Record schema versions:** manifest `1.0` and `1.1`; lock, provenance, reproducibility report, resolver determinism report and yank records `1.0`; the module table carries `schema_version` `themis.package_module_table.v1`; the build record carries `schema_version` `themis.package_build_record.v1`  
**Seed example package:** [`example-package/themis.manifest.json`](example-package/themis.manifest.json), [`example-package/themis.lock.json`](example-package/themis.lock.json), [`example-package/themis.provenance.json`](example-package/themis.provenance.json); schema 1.1 module package [`example-module-package/themis.manifest.json`](example-module-package/themis.manifest.json), [`example-module-package/themis.lock.json`](example-module-package/themis.lock.json)  
**Seed evidence records:** [`example-evidence/yanks.json`](example-evidence/yanks.json), [`example-evidence/demo-lib.manifest.json`](example-evidence/demo-lib.manifest.json), [`example-evidence/resolver-input.json`](example-evidence/resolver-input.json), [`example-evidence/reproducibility-report.json`](example-evidence/reproducibility-report.json), [`example-evidence/resolver-determinism-report.json`](example-evidence/resolver-determinism-report.json); module table [`example-module-evidence/module-table.json`](example-module-evidence/module-table.json); build record [`example-module-evidence/build-record.json`](example-module-evidence/build-record.json)  
**Check tool:** [`spec/packaging/check-package.py`](check-package.py)

## 0. Authority and scope

This document is the versioned normative companion artifact required by WP-20 of the [build plan](../../docs/plan/build-plan.md) ("Packages, manifest, lock record and reproducible builds") and by GATE-05 and GATE-11 of the same plan. It publishes the concrete on-disk record formats that [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md) (D-09) fixes: a versioned package manifest, a committed machine-maintained lock record, deterministic minimal version selection (MVS), a content-addressed immutable store, yank handling, a SLSA-style build provenance record, the reproducible build rule, the manifest `modules` listing of record schema 1.1 and the derived package module table `themis.package_module_table.v1` (artifact version 0.1.0), the derived package build record `themis.package_build_record.v1` that binds the verified table, build plan, interface/TIR/object digests and build artifacts (artifact version 0.2.0), and its consumer-side verification rules (artifact version 0.2.1). It implements [THEMIS-ARCH-LANG-001 §13](../architecture/themis-architecture-spec.md) and reuses the versioned hash record of [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) (D-01), the canonical JSON profile of [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) (D-19) and the pinned toolchain of [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) (D-11).

The owning specifications remain the single normative definition of the package and dependency architecture ([THEMIS-ARCH-LANG-001 §13](../architecture/themis-architecture-spec.md)), the system components and compiler pipeline ([THEMIS-ARCH-LANG-001 §6](../architecture/themis-architecture-spec.md)), the TIR model, the canonical serialization and the shared source-revision identifier ([THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md)), and the native build provenance record of a native artifact ([THEMIS-ABI-001 §6](../abi/themis-abi-arm64.md)). If this artifact and an owning specification differ, the owning specification wins.

Authority boundaries:

- [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md) owns the separate authored manifest and machine-maintained committed lock record, the `schema_version` field separate from package SemVer, the deterministic MVS policy with a committed resolved build list and recorded resolver identity and version, the content-addressed immutable store, yank without deletion, the SLSA-style provenance field set with a reserved attestation field, and the rule that the manifest and lock `source_revision` is the same identifier as the TIR `source_revision`.
- [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) owns the hash record `{canonicalization_version, hash_algorithm, digest}` with SHA-256 as default and BLAKE3 as allowed alternative, and the rule that a bare digest string is rejected. Every hash in every record of this artifact is that record.
- [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) owns the exact `major.minor.patch` pin of the LLVM toolchain, the seed compiler identity and minimum version, and the rule that a floating latest toolchain is not permitted.
- [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) owns the canonical JSON profile `jcs-rfc8785-1` reused for hash inputs and for the committed lock file bytes.
- [THEMIS-ABI-001 §6](../abi/themis-abi-arm64.md) owns `themis.build_provenance.v1` of a native artifact (embedded in the object file). Section 8 of this artifact defines the package-level provenance record `themis.package_provenance.v1` that names the pinned toolchain values of that profile and adds the package build recipe, input artifacts, lock hash and reproducibility fields. The two records are linked by the shared `lock` hash pair and `source_revision`; neither redefines the other.
- [THEMIS-TIR-SCHEMA-001 §3.3](../tir/themis-tir-schema.md) owns the `source_revision` identifier carried by TIR. This artifact consumes the same identifier in the manifest, the lock record and the package provenance record and does not define a second format.

Scope limits of version 0.2.1 are stated in section 12.3.

## 1. On-disk artifacts and the format decision

This section records the on-disk name and encoding decision left open by the WP-20 card ("po decides the on-disk name and format"). The decision is normative for artifact version 0.2.1 and a change is a schema-version change under section 12.2.

| Artifact | On-disk file name | Authored or machine-generated | Encoding |
|---|---|---|---|
| Package manifest | `themis.manifest.json` | Authored and reviewed in a change | UTF-8 JSON, ASCII-only text, closed record `themis.package_manifest.v1`, schema 1.0 or 1.1 |
| Lock record | `themis.lock.json` | Machine-generated by the resolver, committed to version control | UTF-8 JSON, ASCII-only text, canonical bytes of `themis.package_lock.v1` |
| Build provenance | `themis.provenance.json` | Machine-generated per build, not committed for a source-only package | UTF-8 JSON, ASCII-only text, closed record `themis.package_provenance.v1` |
| Yank index | `<store-root>/yanks.json` | Machine-maintained by the store | UTF-8 JSON, ASCII-only text, closed record `themis.package_yank_index.v1` |
| Reproducibility report | `reproducibility-report.json` | Machine-generated build evidence | UTF-8 JSON, ASCII-only text, closed record `themis.reproducibility_report.v1` |
| Resolver determinism report | `resolver-determinism-report.json` | Machine-generated resolver evidence | UTF-8 JSON, ASCII-only text, closed record `themis.resolver_determinism_report.v1` |
| Package module table | `module-table.json` when written (the `--out FILE` path) | Machine-generated derived evidence; not a committed authority | UTF-8 JSON, canonical bytes of the closed record `themis.package_module_table.v1` |
| Package build record | `build-record.json` when written (the `--emit-build-record <file>` path) | Machine-generated per-build evidence sidecar; not a committed authority | UTF-8 JSON, canonical bytes of the closed record `themis.package_build_record.v1`, no trailing newline |

Decision and rationale:

- **Both records are JSON, not TOML.** The manifest is `themis.manifest.json` and the lock is `themis.lock.json`. Every hash in this artifact is computed over canonical JSON under `jcs-rfc8785-1` (D-19), the same profile the published ABI and preservation record schemas already consume. A TOML manifest would add a second parser and a second canonical byte form with no canonicalization defined by the house; JSON removes that divergence. The `.json` extension is self-describing so that tooling and review dispatch on the encoding without guessing.
- **The two files stay separate.** The manifest is authored and reviewed; the lock record is machine-generated, regenerated by the resolver, and committed so that a release build reads the committed lock (D-09 alternative A1 rejected). A single merged file would make review and regeneration collide.
- **ASCII and closed-world.** Every tracked record is ASCII-only English text (the repository rule for all tracked text). Each record object is closed: an unknown member is rejected (section 12.1).
- **The module table is derived evidence, not a second lock.** The manifest `modules` listing, the package lock and the verified package set are the authority for which modules exist and where their sources are. The module table in section 10 is a deterministic view of that authority for a module-aware build; it is not committed as a lock, and it does not add a module-level resolver or module-level pins.
- **A bare `themis.lock` or `themis.toml` file is not recognised.** A file without an exact name and encoding in this table is a schema error (`PKG-ERR-SCHEMA`), never a best-effort parse.

The repository-local store lives at `.themis/store/` (section 7) and is not tracked; the repository never records an absolute store path.

## 2. Digest record and package content hash

### 2.1 The shared digest record (D-01)

Every hash in every record of this artifact is the object:

| Field | Type | Rule |
|---|---|---|
| `canonicalization_version` | string | Always `"jcs-rfc8785-1"` for every record of this artifact (D-19). |
| `hash_algorithm` | string | Closed set: `sha-256` (default, FIPS 180-4) or `blake3` (allowed alternative). The algorithm is named in the record. |
| `digest` | string | Lowercase hexadecimal digest of the hash input under `hash_algorithm`. SHA-256 digests are 64 lowercase hex characters (`^[0-9a-f]{64}$`). |

A bare digest string where a digest record is required is rejected (`PKG-ERR-BARE-DIGEST`); a record with an unknown algorithm is rejected as a schema error; a digest computed under one `hash_algorithm` or one `canonicalization_version` never compares equal to a digest under another.

### 2.2 Length prefix and hash input rules

- `length_prefix(bytes)` is the 4-byte big-endian unsigned length of the byte string followed by the bytes, for UTF-8 text and byte strings alike.
- `u64be(n)` is the 8-byte big-endian unsigned encoding of a non-negative integer.
- No hash input in this artifact contains a wall-clock timestamp, a random value, a host name, an absolute host path, or a locale-dependent rendering. Every path in a hash input is a repository-relative path with `/` separators, no leading `/`, no `..` segment and ASCII characters only; a path that violates this is rejected (`PKG-ERR-PATH-ABSOLUTE`).
- Every list in a record that the schema marks as ordered is written in the deterministic order stated in its field rule so two conforming implementations produce byte-identical records.

### 2.3 Package content hash rule

The package content hash is the digest record recorded as `content_hash` of the manifest and as `content_hash` of each lock pin. It identifies the package payload, never the manifest or the lock:

1. The **content tree** is the set of regular files of the package directory, recursively, excluding the top-level `themis.manifest.json`, `themis.lock.json`, `themis.provenance.json`, the reports `reproducibility-report.json` and `resolver-determinism-report.json`, and every path under `.themis/`.
2. Sort the content-tree files by ascending bytewise order of the UTF-8 relative path.
3. Build the hash input:

   ```text
   "themis.package_content.v1" (ASCII domain tag, no terminator)
   || length_prefix(canonicalization_version)
   || length_prefix(hash_algorithm)
   || u64be(number_of_files)
   || for each file in sorted order:
        length_prefix(relative_path)
     || u64be(byte_length)
     || raw_digest_bytes(file content under hash_algorithm)
   ```

4. `content_hash = {canonicalization_version: "jcs-rfc8785-1", hash_algorithm, digest: hex(digest(hash_input))}`.
5. The content tree has no timestamps, no owner identifiers, no file modes, no host path. An empty tree is allowed and hashes over `number_of_files = 0`.
6. Two builds whose content tree has identical files produce an identical `content_hash`. Changing one byte of one file changes it.
7. Every module source named by a manifest `modules` entry (section 3.4) MUST be a regular file of the content tree. A module path under a `.themis` directory, a top-level hidden path, or a reserved top-level record file is rejected (`PKG-ERR-SCHEMA`), because the content hash would not cover that source. A module file whose bytes change changes the content hash.

### 2.4 Record hash rules

- **Manifest body hash.** `manifest_hash` is the digest record over the JCS canonical UTF-8 bytes (RFC 8785, D-19) of the manifest record with its top-level `provenance` member removed (section 3). Removing the member before canonicalization is the same exclusion rule the preservation manifest hash uses. The member is removed, never zeroed.
- **Module table hash.** `table_hash` is the digest record over the JCS canonical UTF-8 bytes of the module table record (section 10) after removing the top-level `table_hash` member and each module's `resolved_path` member. The projection binds the root name, version, manifest hash and content hash, the lock hash, the build profile, and each module's ID, owning package, version, content hash, source kind, source locator and package-relative path. `resolved_path` is a derived filesystem path that can be absolute; excluding it keeps every host path out of the hash input and makes `table_hash` portable across checkouts and stores.
- **Build record hash.** `record_hash` is the digest record over the JCS canonical UTF-8 bytes of the package build record (section 11) with its top-level `record_hash` member removed before canonicalization (removed, never zeroed). The projection binds every other member: the build profile and mode, artifact kind, entry and link order, root/lock/module-table/plan hashes, compiler identity, every module's package/table, interface, TIR and object bindings, and the output hashes. No checkout, store or output path is present, so `record_hash` is portable across locations.
- **Lock hash.** `lock_hash` is the digest record over the JCS canonical UTF-8 bytes of the whole lock record (section 4).
- **Provenance hash.** `provenance_hash` is the digest record over the JCS canonical UTF-8 bytes of the whole provenance record (section 8).
- **Requirement graph hash.** `requirement_graph_hash` is the digest record over the JCS canonical UTF-8 bytes of the resolver input record of section 5.5.

`spec/packaging/check-package.py` recomputes the content hash of the seed package, the manifest body hash, the lock hash, the provenance hash, the requirement graph hash, the module table hash and the build record hash, and rejects a mismatch.

## 3. Package manifest record (`themis.package_manifest.v1`)

The manifest is the authored, reviewed record `themis.package_manifest.v1`, on disk as `themis.manifest.json` (section 1). Record schema `1.0` is the original closed shape without modules; record schema `1.1` adds the optional `modules` member of section 3.4. The `record_kind` remains `package_manifest` in both schema versions.

### 3.1 Manifest fields

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"` or `"1.1"`. Separate from package SemVer; it versions the record shape (D-09). Schema `1.0` has no `modules` member. Schema `1.1` may carry `modules`; omitting it is allowed. |
| `record_kind` | string | `"package_manifest"`. |
| `name` | string | Stable package identity; `^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*$`; ASCII, lowercase, unique in one source tree. |
| `version` | string | Package SemVer `major.minor.patch`, pattern `^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$`. Record schema 1.0 and 1.1 admit the numeric triple only; pre-release and build-metadata forms are outside these record schemas. It never doubles as the record schema version. |
| `source_revision` | string | Non-empty; the same identifier as the TIR `source_revision` of [THEMIS-TIR-SCHEMA-001 §3.3](../tir/themis-tir-schema.md) (D-01, D-09). One revision string names the same source state in the manifest, the lock record and the TIR hash input. |
| `content_hash` | object | Digest record of the package content tree by section 2.3. |
| `dependencies` | array | Zero or more dependency entries per section 3.2, sorted in strict ascending bytewise order of `name`; no duplicate `name`. |
| `targets` | array | Non-empty; target entries per section 3.3, sorted in strict ascending bytewise order of `triple`; no duplicate `triple`. |
| `capability_requirements` | array | Zero or more capability identifiers (strings matching `^[a-z][a-z0-9_.]*$`), sorted in strict ascending bytewise order, no duplicates. The capability boundary declared for the package ([THEMIS-ARCH-LANG-001 §13](../architecture/themis-architecture-spec.md)); an empty list declares no boundary capability. |
| `modules` | array | Optional in schema `1.1` only; array of closed module entries per section 3.4, sorted in strict ascending bytewise order of `id`, no duplicate `id`. Omitted or empty for a package that owns no modules; a module-aware build requires the listing (section 10.3). |
| `license` | string | Non-empty SPDX license expression, for example `Apache-2.0`. |
| `policy_metadata` | object or null | `{publish_allowed: boolean, policy_ref: string or null}` where `policy_ref` is a non-empty identifier when present. Null when the package carries no policy metadata. |
| `provenance` | object or null | Digest record (`provenance_hash`) of the build provenance record of section 8 that produced this package; `null` for an authored source manifest before a build. Excluded from the manifest body hash of section 2.4, so the manifest and its provenance record do not form a hash cycle. |

Closed rules:

- A field outside the table is rejected.
- A schema 1.0 reader MUST reject a manifest whose `schema_version` is not `"1.0"`; a reader MUST NOT silently upgrade a record. A schema 1.1 reader accepts `"1.0"` and `"1.1"`. A schema 1.0 manifest that carries `modules` is rejected (`PKG-ERR-SCHEMA`); the reader does not infer a schema upgrade from the member.
- The `modules` member is part of the manifest body hash of section 2.4. Adding, removing or changing a module entry changes `manifest_hash` and therefore requires a regenerated lock (`PKG-ERR-LOCK-STALE` otherwise).
- Module IDs are unique within one manifest (`PKG-ERR-MODULE-DUPLICATE`). Module IDs are also globally unique across the selected package set of a module table (`PKG-ERR-MODULE-DUPLICATE`, section 10.3).
- Every module path names a regular file covered by the content tree (section 2.3). The path grammar is given in section 3.4; escaping, absolute, non-ASCII or content-tree-excluded paths are rejected.
- A digest record anywhere a hash is required is the three-member object of section 2.1; a bare hex string is rejected (`PKG-ERR-BARE-DIGEST`).
- `name` and `version` together identify one package; two manifests with the same `name` and `version` but different `content_hash` are an ambiguous source in resolution (`PKG-ERR-AMBIGUOUS-SOURCE`, section 5.4).
- `content_hash.digest` recomputed from the content tree MUST equal the recorded digest; a mismatch is a hard error (`PKG-ERR-HASH-MISMATCH`, section 9).

### 3.2 Dependency entries and requirement grammar

A dependency entry is the closed object:

| Field | Type | Rule |
|---|---|---|
| `name` | string | Package name pattern of section 3.1. |
| `requirement` | string | Closed grammar: `^` or `=` followed by a numeric `major.minor.patch` SemVer: `^(=|\^)(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$`. `^X.Y.Z` is the caret requirement: `>= X.Y.Z` and `< (X+1).0.0` when `X > 0`, and `>= 0.Y.Z` and `< 0.(Y+1).0` when `X = 0`. `=X.Y.Z` is the exact requirement. Ranges, wildcards, `latest`, git references and empty requirements are outside the grammar and rejected. |
| `source` | object | `{kind, locator}`; `kind` is the closed set `store` or `local_path`. |

Source kinds:

| `source.kind` | `locator` | Mutability | Release-build eligibility |
|---|---|---|---|
| `store` | `"<hash_algorithm>:<digest>"` of the package content hash, for example `sha-256:abcd...` | Immutable; the entry cannot change under the reference | Eligible |
| `local_path` | A repository-relative directory path with `/` separators, no leading `/`, no `..`, ASCII only | Mutable; the directory content can change between builds | Not eligible: a release build with a `local_path` dependency fails (`PKG-ERR-MUTABLE-DEP`) |

`source.kind` is not inferred from the locator text; a locator that does not match its kind's grammar is a schema error. The root package is always a local directory; only its dependencies carry a `source`.

### 3.3 Target entries

A target entry is the closed object:

| Field | Type | Rule |
|---|---|---|
| `triple` | string | LLVM target triple; the V1 target is `arm64-apple-macosx14.0.0` ([THEMIS-ABI-001 §6.2](../abi/themis-abi-arm64.md)). |
| `abi_profile_version` | string | ABI profile version the target requires; `"0.0.1"` at this publication ([THEMIS-ABI-001](../abi/themis-abi-arm64.md)). |
| `cpu` | string | `generic` or a named CPU; non-empty. |
| `features` | array | Zero or more target feature names, ASCII matching `^[a-z0-9_-]+$`, sorted ascending, no duplicates. |

### 3.4 Module entries

The schema 1.1 `modules` member is an array of closed `{id, path}` objects:

```json
"modules": [
  { "id": "demo_mod.alpha", "path": "src/alpha.themis" },
  { "id": "demo_mod.main", "path": "src/main.themis" }
]
```

| Field | Type | Rule |
|---|---|---|
| `id` | string | Stable module ID: non-empty ASCII, dot-separated `lower_snake_case` segments, pattern `^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*$`. A package-name prefix is recommended but not required. The ID is independent of the display name and of the file path. |
| `path` | string | Package-relative module source path: non-empty ASCII with `/` separators, no leading `/`, no `\`, no empty, `.` or `..` segment, no trailing slash, characters limited to ASCII alphanumerics plus `_`, `.` and `-`. It must be covered by the content tree: no top-level hidden path, no `.themis` segment and no reserved top-level record file. |

Rules:

1. Entries are sorted in strict ascending bytewise order of `id`; no duplicate `id`. A duplicate is `PKG-ERR-MODULE-DUPLICATE`; an unsorted or malformed entry is `PKG-ERR-SCHEMA`.
2. A malformed ID is `PKG-ERR-SCHEMA`; an invalid, absolute, escaping, non-ASCII or content-tree-excluded path is `PKG-ERR-PATH-ABSOLUTE` or `PKG-ERR-SCHEMA` (section 10.3).
3. Files under the package directory that are not listed in `modules` are not modules and are not auto-discovered. A file may be listed by at most one entry.
4. `modules` is optional in schema 1.1. An omitted member and `modules: []` both parse in the manifest reader; a module-aware build requires an explicit listing and returns `PKG-ERR-MODULE-MISSING` when it is absent on the root or on a selected package. `modules: []` marks a data-only package and contributes no modules to the table.
5. Module entries enter the manifest body hash and, through `manifest_hash`, the lock root binding and the module table root binding.

The seed schema 1.1 package [`example-module-package/themis.manifest.json`](example-module-package/themis.manifest.json) demonstrates this member; its unlisted `src/unlisted.themis` file is not a module.

### 3.5 Manifest example

The seed package [`example-package/themis.manifest.json`](example-package/themis.manifest.json) is a valid manifest record at schema version `1.0` for the package `demo_app` version `0.1.0` with one dependency (`demo_lib`, exact pin, `store` source), one `arm64-apple-macosx14.0.0` target and one declared capability requirement. `check-package.py` validates it and recomputes its content hash. The companion seed records live under `example-evidence/` (section 12.4) and are validated by the same check tool. The schema 1.1 module package [`example-module-package/themis.manifest.json`](example-module-package/themis.manifest.json) is a second authored example: package `demo_mod_app` version `0.1.0` with no dependencies, two modules and one unlisted source file.

## 4. Lock record (`themis.package_lock.v1`)

The lock record is machine-generated by the resolver, committed to version control and read by a release build. It is written as the exact canonical bytes of the record to `themis.lock.json` (section 1); the reader rejects a lock file whose bytes are not the canonical form of the record (`PKG-ERR-SCHEMA`).

### 4.1 Lock record fields

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"` for this schema family. |
| `record_kind` | string | `"package_lock"`. |
| `root` | object | `{name, version, manifest_hash}`: package name and SemVer of the root manifest, and `manifest_hash` the manifest body hash of section 2.4. A lock whose `root.manifest_hash` differs from the current manifest body hash is stale (`PKG-ERR-LOCK-STALE`). |
| `resolver` | object | `{identity, version, policy, tie_break}`; records the resolver identity and version as D-09 requires. `policy` MUST be `"mvs"`; `tie_break` MUST be `"max-lower-bound-smallest-available-ascending-name"` (section 5). `identity` and `version` are non-empty strings of the resolver implementation that generated the lock, for example `{"identity": "themis-pkg-resolver", "version": "0.1.0"}`. |
| `source_revision` | string | The same identifier as the manifest `source_revision`. |
| `build_profile` | string | Closed set: `release` or `development`. A release build requires `"release"`; a release build reading a lock with `"development"` fails (`PKG-ERR-UNPINNED-DEP`). |
| `pins` | array | Zero or more pin entries per section 4.2, sorted in strict ascending bytewise order of `name`; no duplicate `name`. This is the resolved build list. |
| `attestation` | object or null | Reserved versioned field for later signing and attestation; MUST be `null` in record schema 1.0. |

### 4.2 Pin entries

A pin is the closed object:

| Field | Type | Rule |
|---|---|---|
| `name` | string | Package name. |
| `version` | string | Exact resolved version, numeric SemVer `major.minor.patch`. The pin is exact by construction; a caret or range text in a pin is rejected. |
| `content_hash` | object | Digest record of the package content tree (section 2.3). Not a bare digest. |
| `source` | object | `{kind, locator}` with the same grammar as section 3.2. The locator is the content-addressed store reference (`store`) or the repository-relative path (`local_path`); a release lock contains only `store` pins. |
| `yank_status` | string | Closed set: `current` or `yanked`. `yanked` is admissible only in an existing lock pin that names a version yanked after the lock was generated; loading such a lock emits the warning `PKG-WARN-YANKED-PIN` and the pin still resolves from the content-addressed store (section 6). |

### 4.3 Lock invariants

1. **Complete build list.** Every dependency reachable from the root manifest appears in `pins` exactly once; a dependency absent from the pins is an unpinned dependency in a release build (`PKG-ERR-UNPINNED-DEP`).
2. **Exact pins.** Every pin carries an exact `version` and a `content_hash` digest record; a pin missing either is rejected.
3. **Root agreement.** `root.name`, `root.version` and `root.manifest_hash` agree with the manifest; a changed manifest without a regenerated lock is stale (`PKG-ERR-LOCK-STALE`).
4. **Resolver echo.** `resolver.policy` is `"mvs"` and `resolver.tie_break` is the fixed value of section 4.1; a lock with another policy or tie-break is rejected.
5. **Deterministic bytes.** Two conforming resolver implementations over the same requirement graph, available-version index and yank index produce the same `pins` list in the same order and the same lock bytes (section 5.6).

## 5. Deterministic resolver (MVS)

### 5.1 Resolver identity and version

The V1 resolver implements policy `mvs`. The lock record records `resolver = {identity, version, policy: "mvs", tie_break: "max-lower-bound-smallest-available-ascending-name"}`. The recorded identity is the resolver implementation that produced the lock; conformance requires two independent conforming implementations to record their own `identity` and `version` while producing the same `pins` and the same lock output apart from those two fields.

### 5.2 Requirement graph

The resolver input is the complete requirement graph: the root manifest and, for every reachable dependency, the manifest of every candidate version of that dependency available in the referenced source. The resolver reads the graph from the manifests and the source index; it never selects a version that is not reachable through a requirement of the graph, and it never consults a floating "latest" pointer (D-09 alternative A5 rejected).

### 5.3 MVS selection rule

For each package name `M` reachable in the requirement graph:

1. Collect every requirement on `M` from every node of the graph. Each requirement is either exact `=E` or caret `^L` (lower bound `L`, upper bound `U = (L.major + 1).0.0` when `L.major > 0`, `U = 0.(L.minor + 1).0` when `L.major = 0`).
2. Let the **lower bound** `B` be the maximum of all lower bounds of the collected requirements (the version after `=` or `^`). This is the minimal version selection rule: the build list holds the highest required versions, never the newest available version (D-09 alternative A4 rejected).
3. If an exact requirement `=E` exists for `M`: when two distinct exact requirements name different versions, the resolution fails (`PKG-ERR-MVS-CONFLICT`). Otherwise the candidate is `E`; if `E < B`, or if `E` violates any caret upper bound, the resolution fails (`PKG-ERR-MVS-CONFLICT`).
4. If no exact requirement exists: the candidate is the **smallest available, non-yanked version `V` of `M` with precedence `V >= B`** that satisfies every collected caret requirement (`V < U` for each upper bound `U`, and the version exists in the source index). If no such version exists, the resolution fails (`PKG-ERR-MVS-CONFLICT`).
5. A version is **available** when its source index entry exists in a `store` source (or a `local_path` source in a development resolution). A `yanked` version is not available for new resolution (section 6); an exact requirement `=E` naming a yanked version in a new resolution fails (`PKG-ERR-YANKED-EXACT`).
6. The selected candidate `V` becomes a pin: `{name: M, version: V, content_hash: content_hash of the candidate manifest, source: source of the candidate, yank_status: "current" or "yanked"}`. In an existing lock an existing pin to a yanked version is kept with `yank_status: "yanked"`.
7. Resolve every reachable package by the same steps; the resolver does not backtrack: it never replaces a version by another version that no requirement named. If the graph is unsatisfiable under these rules the resolution fails with `PKG-ERR-MVS-CONFLICT`; it never approximates a version.

### 5.4 Tie-break rule

The tie-break rule is **max lower bound, then smallest available version at or above it, then ascending name order** (`tie_break: "max-lower-bound-smallest-available-ascending-name"`):

- Equal lower bounds from several requirements produce one lower bound; no order dependence exists.
- If two sources offer the same `name` and same `version` with the same `content_hash`, the entries are the same package and one pin is emitted.
- If two sources offer the same `name` and same `version` with different `content_hash` values, the resolution fails (`PKG-ERR-AMBIGUOUS-SOURCE`); the resolver does not choose by source order.
- The `pins` array is ordered in strict ascending bytewise order of `name`, so the emitted lock bytes do not depend on traversal order.

### 5.5 Resolver input record and determinism

The resolver input for a determinism run is the record:

```text
{
  "schema_version": "1.0",
  "record_kind": "resolver_input",
  "root_manifest": { ... the root manifest record ... },
  "requirement_graph": [ ... every reachable manifest record sorted ascending by (name, version) ... ],
  "yank_index": { ... the yank index of section 6.3, or null ... }
}
```

`requirement_graph_hash` (section 2.4) is the digest record over the JCS canonical bytes of that record. The two determinism inputs recorded by a resolver determinism report (section 9.3) are the graph `requirement_graph_hash` and the optional `yank_index_hash`.

### 5.6 Determinism guarantee

The resolver is a pure function of `(root_manifest, requirement_graph, yank_index, build_profile)`. Release order, clock time, host, locale, filesystem enumeration order and traversal order are not inputs; two runs with equal inputs produce equal `pins` and equal lock bytes, and two conforming resolver implementations produce the same `pins` list (conformance ID `PKG-MVS-01`, evidence record section 9.3).

## 6. Yank and retract rules

### 6.1 Yank record (`themis.package_yank.v1`)

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"package_yank"`. |
| `name` | string | Package name pattern. |
| `version` | string | Exact numeric SemVer of the yanked version. |
| `content_hash` | object | Digest record of the yanked package content tree; binds the yank to one artifact. |
| `yanked` | boolean | MUST be `true`; a record with `false` is rejected (un-yank is a removal of the entry, never a `false` record). |
| `reason` | string | Non-empty; why the version is hidden from new resolutions. |
| `source_revision` | string | Non-empty; the source revision at which the yank was recorded. |

### 6.2 Yank index (`themis.package_yank_index.v1`)

The store keeps the mutable index `<store-root>/yanks.json`:

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"package_yank_index"`. |
| `entries` | array | Zero or more yank records sorted in strict ascending bytewise order of `(name, version)`; no duplicate `(name, version)`. |

The yank index is mutable metadata and is not part of any package content hash or manifest hash. Its hash is computed over its JCS canonical bytes when a resolver determinism report records `yank_index_hash`.

### 6.3 Behaviour

1. **Hide from new resolutions.** A yanked version is excluded from the available candidate set of a new resolution (section 5.3 step 5). A caret requirement resolves to the next available version at or above the lower bound; an exact requirement naming the yanked version fails with `PKG-ERR-YANKED-EXACT`.
2. **Existing lock pin stays valid.** A lock record whose pin names a yanked version still resolves: the content-addressed store entry is not deleted, the pin is read by its digest, the resolve emits the warning `PKG-WARN-YANKED-PIN`, and the build proceeds unless another rule fails. The lock regenerated from the same graph carries `yank_status: "yanked"` on that pin; a regeneration that follows section 6.3 rule 1 and would select another version is a new resolution and records `yank_status: "current"` on the new pin.
3. **Artifact is never deleted.** Yank hides; it does not remove the store entry, the manifest copy or the provenance record. A store entry is immutable (section 7).
4. **Order sensitivity.** A yanked version and an existing pin that names it produce the same pin identity (name, exact version, content hash); only `yank_status` and the warning differ, so a rebuild from the committed lock is byte-reproducible.

## 7. Content-addressed immutable store

### 7.1 Store roots

- The **repository-local store** is the directory `.themis/store/` at the repository root. It is not tracked in version control.
- An external **global cache** MAY exist; its location is chosen by the tool from the environment and is never written into a tracked manifest, lock record, provenance record or hash input. The store root is not a hash input.

### 7.2 Entry path convention

A store entry is keyed by the algorithm-tagged `content_hash` digest record and lives at the relative path:

```text
<store-root>/<hash_algorithm>/<digest[0..2]>/<digest>/
```

for example `.themis/store/sha-256/ab/ab.../`. The shard is the first two lowercase hex characters of the digest; the digest is the full lowercase hex digest. The path is a pure function of the digest record; the same content under the same algorithm yields the same path on every host.

An entry directory contains:

| Path | Content |
|---|---|
| `manifest.json` | The canonical manifest record of the stored package (`themis.package_manifest.v1`, exact JCS bytes of the record). |
| `content/` | The package content tree, with the same repository-relative paths that entered the content hash of section 2.3. |
| `provenance.json` | Optional; the canonical provenance record of the build that produced the entry, when one exists. |

A module of a store package is resolved under the verified entry content directory: `content/<package-relative path>`. The module table of section 10 verifies the entry (section 7.3) before it reads a module source; a missing or tampered entry yields no module record.

### 7.3 Immutability and integrity rules

1. **Write once.** Creating an entry with a path that already exists MUST NOT overwrite it; a differing payload for an existing path is `PKG-ERR-STORE-IMMUTABLE`, and an identical payload is a no-op.
2. **Verify on read.** A reader recomputes the content hash of `content/` (section 2.3) and the manifest body hash (section 2.4) and compares them with the entry path digest and the recorded `content_hash`; a mismatch is a hard error `PKG-ERR-HASH-MISMATCH` and the entry is not used. Module table resolution performs this verification for every selected store pin before reading module sources, and verifies every selected `local_path` pin content hash against its pin.
3. **Key equality.** The entry path digest equals `content_hash.digest` and `content_hash.hash_algorithm` equals the `<hash_algorithm>` path segment; a record whose algorithm disagrees with its path is rejected.
4. **No deletion for yank.** A yanked package's entry remains readable for existing pins (section 6.3); a dangling pin (entry absent) is `PKG-ERR-HASH-MISMATCH` or a store-miss hard error, never a silent fallback to another version.

## 8. Build provenance record (`themis.package_provenance.v1`, SLSA-style)

Every release build writes one package provenance record beside the artifact as `themis.provenance.json` (section 1). It is the package-level instance of the SLSA-style provenance D-09 requires; a native artifact also carries `themis.build_provenance.v1` of [THEMIS-ABI-001 §6.1](../abi/themis-abi-arm64.md), linked by the same `source_revision`, the same lock hash pair and the same pinned toolchain values.

### 8.1 Provenance fields

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"package_build_provenance"`. |
| `build_id` | string | `^PKG-BUILD-[A-Z0-9][A-Z0-9-]*$`; unique per build invocation. |
| `build_profile` | string | Closed set `release`, `development`. |
| `builder` | object | `{name, version}`: builder identity and version (ASCII, non-empty), for example the Themis build driver `themis-pkg` at a version. |
| `recipe` | object | `{recipe_id, recipe_version, commands}`: `recipe_id` non-empty; `recipe_version` non-empty; `commands` a non-empty array of ASCII command lines in execution order, each a relative invocation with no host path. The recipe version is the `recipe_version` D-09 requires. |
| `toolchain` | object | `{llvm_pin, llvm_build, seed_compiler, host, target_profile}`: `llvm_pin` an exact `major.minor.patch` version (`^[0-9]+\.[0-9]+\.[0-9]+$`), the exact pinned LLVM release (D-11); `llvm_build` non-empty build identifier (for example `clang-2100.5.3.3`); `seed_compiler` is `{identity, version, minimum_version}` (identity for example `rustc`, exact version, minimum accepted version); `host` is `{os, os_version, architecture, host_toolchain}`; `target_profile` is `{triple, abi_profile_version}`. |
| `inputs` | object | `{manifest_hash, lock_hash, source_revision, input_artifacts}`: `manifest_hash` manifest body hash digest record; `lock_hash` digest record of the committed lock record; `source_revision` the same identifier as the manifest and TIR; `input_artifacts` a non-empty array of `{path, digest}` entries for the lock record and every source input (the manifest is bound by `manifest_hash`), sorted ascending by `path`, `path` repository-relative ASCII with `/` separators, `digest` a digest record. |
| `outputs` | object | `{content_hash, artifacts}`: `content_hash` the package content hash digest record of section 2.3; `artifacts` a non-empty array of `{path, digest}` entries for the emitted artifacts, sorted ascending by `path`, each `digest` a digest record. |
| `target` | object | `{triple, abi_profile_version}` of the build target; the V1 target is `arm64-apple-macosx14.0.0` and ABI profile `0.0.1`. |
| `source_date_epoch` | integer | `>= 0`; the fixed epoch value used to normalize any timestamp in the build inputs. It is an explicit deterministic input, never read from the wall clock. |
| `recorded_at` | string or null | Optional ISO 8601 UTC timestamp of when the record was written, or `null`. It is excluded from every hash input and from the reproducibility comparison; it never enters `content_hash`, `manifest_hash`, `lock_hash` or `provenance_hash`. |
| `reproducible` | boolean | `true` when the build ran under the hermetic rules of section 9; `false` when the rule set was not in force (and then the build is not a release-build evidence). |
| `attestation` | object or null | Reserved versioned field for later signing and attestation; MUST be `null` in record schema 1.0 (D-09). |

### 8.2 Toolchain pin rule (D-11)

1. `toolchain.llvm_pin` MUST be an exact `major.minor.patch` release. A floating `latest`, a minor-only pin, a range or an unpinned environment lookup is rejected (`PKG-ERR-UNPINNED-TOOLCHAIN`) and the build fails.
2. `toolchain.seed_compiler.identity` and `version` record the seed compiler identity and exact version; `minimum_version` records the minimum seed compiler version accepted for the release.
3. A pin update is a reviewed change with a rebuild-and-compare test; the new provenance record names the new pin. No release build input (target triple, pinned toolchain, seed version, SDK version) may be mutable between the two reproducible builds.
4. The pinned values in force for artifact version 0.2.1 are the values recorded in [THEMIS-ABI-001 §6.2](../abi/themis-abi-arm64.md): LLVM/clang `21.0.0` (`clang-2100.5.3.3`), seed `rustc 1.101.0 (4fe83d837 2026-12-22)` with minimum `1.101.0`, target `arm64-apple-macosx14.0.0`, host OS `27.3.1 (26C91)`, architecture `arm64`. The seed package's provenance record uses these values as a shape demonstration, not as a claim that such a build occurred.

### 8.3 Provenance binding

- The provenance record binds the build to its inputs by digest: `inputs.manifest_hash` binds the manifest, `inputs.lock_hash` binds the pinned build list, `inputs.input_artifacts` binds every consumed file, and `outputs.content_hash` binds the produced package payload.
- When the package was built in a workspace, the manifest's `provenance` member is the `provenance_hash` digest record of this record; the manifest body hash excludes that member (section 2.4), so binding is acyclic.
- A build artifact without a provenance record, a record with a non-exact `llvm_pin`, or a record whose `inputs.manifest_hash` or `inputs.lock_hash` disagrees with the committed records fails (`PKG-ERR-UNPINNED-TOOLCHAIN` or `PKG-ERR-HASH-MISMATCH`).

## 9. Reproducibility rules and evidence reports

### 9.1 Reproducibility rule

Two builds from identical inputs MUST produce equal content hashes: `content_hash` (section 2.3) is byte-identical and the emitted artifact digests are byte-identical. "Identical inputs" means equal `manifest_hash`, equal `lock_hash`, equal `source_revision`, equal `source_date_epoch`, equal toolchain pin values, equal recipe commands and equal input artifact digests.

Hermetic build rules that make this hold:

1. **Normalized timestamps.** Every timestamp that can enter an artifact is set from `source_date_epoch`; no wall-clock time, local time zone or file mtime enters an artifact or a hash input. `recorded_at` of the provenance record is excluded from every hash input.
2. **Stable sorted ordering.** Every list that reaches an artifact or a hash input is sorted by the rule stated for it: content tree by relative path byte order; dependencies by name; pins by name; targets by triple; input and output artifacts by path; `requirement_graph` by `(name, version)`; yank entries by `(name, version)`.
3. **No host paths.** Hash inputs carry repository-relative `/`-separated ASCII paths only; no absolute path, no home directory, no user name, no host name.
4. **Deterministic records.** A conforming encoder emits the canonical JSON bytes; a field order difference in memory produces the same bytes on disk because JCS orders keys.
5. **No mutable inputs.** A release build reads every dependency from the content-addressed `store` source, reads the committed lock record, and pins the exact toolchain of section 8.2.

### 9.2 Reproducibility report (`themis.reproducibility_report.v1`)

WP-20 evidence: the reproducibility report. Closed record:

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"reproducibility_report"`. |
| `report_id` | string | `^PKG-REPRO-[A-Z0-9][A-Z0-9-]*$`; unique. |
| `manifest_hash` | object | Digest record of the manifest body the two builds read, equal for both. |
| `lock_hash` | object | Digest record of the lock record both builds read, equal for both. |
| `source_date_epoch` | integer | `>= 0`; the fixed epoch value both builds used. |
| `build_profile` | string | `release` or `development`. |
| `builds` | array | Exactly two entries, each `{build_id, builder_identity, builder_version, content_hash, provenance_hash}`: `build_id` and `provenance_hash` of each build's provenance record, and its `content_hash` digest record. |
| `rule` | string | Constant `"identical-inputs-equal-content-hash"`. |
| `result` | string | Closed set: `identical`, `mismatch`. `identical` requires the two `content_hash` records to be equal in all three members (same canonicalization version, same algorithm, same digest); a differing content hash is recorded as `mismatch`, and any `mismatch` is a build failure (`PKG-ERR-HASH-MISMATCH`). |

A report with `result: "identical"` whose `builds[0].content_hash` and `builds[1].content_hash` differ is rejected, not accepted.

### 9.3 Resolver determinism report (`themis.resolver_determinism_report.v1`)

WP-20 evidence: the resolver determinism report. Closed record:

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"resolver_determinism_report"`. |
| `report_id` | string | `^PKG-RES-[A-Z0-9][A-Z0-9-]*$`; unique. |
| `requirement_graph_hash` | object | Digest record of the resolver input record of section 5.5. |
| `yank_index_hash` | object or null | Digest record of the yank index used, or `null` when no yank index was read. |
| `resolver` | object | `{identity, version, policy, tie_break}`; `policy` MUST be `"mvs"` and `tie_break` the fixed value of section 4.1. |
| `runs` | array | Non-empty array of `{implementation_identity, implementation_version, lock_hash}`: one entry per resolver run or per conforming implementation over the same input; `lock_hash` is the digest record of the lock record it produced in the same input run. |
| `rule` | string | Constant `"same-graph-same-lock"`. |
| `result` | string | Closed set `identical`, `divergent`. `identical` requires every `runs[i].lock_hash` to carry the same algorithm and digest as every other run; a differing lock hash is `divergent` and the resolver fails the determinism conformance check (`PKG-MVS-01`). |

### 9.4 WP-20 evidence set

The evidence artifacts WP-20 requires at exit are, and remain, the manifest and lock record schema path [`spec/packaging/themis-package-manifest.schema.json`](themis-package-manifest.schema.json), a reproducibility report (`themis.reproducibility_report.v1`) and a resolver determinism report (`themis.resolver_determinism_report.v1`). This publication fixes the record formats and provides shape-demonstration seed records. The package tool `themis-pkg` implements the resolver, store, provenance, reproducibility checks and the derived module table; the recorded suite evidence is in [`tests/packages/RESULTS.md`](../../tests/packages/RESULTS.md) (section 12.4). For a module-aware build, the derived module table of section 10 is additional build evidence that the driver consumes; it is not a committed lock authority. The package build record of section 11 is the sidecar that binds the table, plan, interface/TIR/object digests and artifact hashes for one build.

## 10. Package module table (`themis.package_module_table.v1`)

### 10.1 Role and inputs

The package module table is the deterministic module view of one resolved package set. It is derived evidence for a module-aware build; it is not committed, not a lock record and not an input to MVS. The authority remains the root manifest and its schema 1.1 `modules` listing (section 3.4), the package lock (section 4) and the verified package contents (sections 2.3 and 7.3).

Inputs are the root manifest, the package lock, the store root, the root directory and the build profile. The package set is the root package plus every lock pin. MVS runs exactly as section 5; the module table does not select package versions, re-resolve dependencies or add module-level pins.

Resolution rules:

1. Verify the lock and the package set before reading any module source: root content hash, lock root name, version and `manifest_hash`, `source_revision`, build-profile rules, and every pin content hash (sections 4.1 and 7.3). A stale, tampered, mutable or unpinned package set fails before a module record is produced.
2. A `local_path` pin resolves its package directory from the root directory and `locator`, with the same fallback candidates as `verify-lock`. The module table verifies the content hash of the exact directory it reads. A missing directory is `PKG-ERR-PACKAGE-MISSING`; content drift is `PKG-ERR-HASH-MISMATCH`.
3. A `store` pin is verified per section 7.3. Its module sources are read from `<store-root>/<hash_algorithm>/<digest[0..2]>/<digest>/content/<package-relative path>`.
4. The root package and every selected package MUST carry an explicit `modules` listing. An omitted member returns `PKG-ERR-MODULE-MISSING`; `modules: []` is a valid data-only listing and contributes no modules.
5. Every dependency of the root and of each selected package MUST be a lock pin (`PKG-ERR-UNPINNED-DEP`).
6. Module IDs MUST be unique across the whole selected package set (`PKG-ERR-MODULE-DUPLICATE`), not only within one manifest.
7. Each module path is resolved under its package directory and MUST name an existing regular file (`PKG-ERR-MODULE-MISSING` otherwise). A path that canonicalizes outside the package root or traverses a symbolic link is `PKG-ERR-PATH-ABSOLUTE`; a path excluded from the content tree is `PKG-ERR-SCHEMA`.
8. The table contains every module listed by the root and by every selected package. Files not listed in `modules` are not auto-discovered and do not enter the table. Records are sorted in strict ascending bytewise order of `module_id`.

### 10.2 Record fields

The record is the closed `themis.package_module_table.v1` record. Unlike the manifest family records, its `schema_version` member carries the record identity itself, and `record_kind` is `package_module_table`.

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | Always `themis.package_module_table.v1`. |
| `record_kind` | string | `package_module_table`. |
| `build_profile` | string | `release` or `development`: the profile used to verify the lock. |
| `root` | object | Closed `{name, version, manifest_hash, content_hash}` for the root package. `manifest_hash` is the manifest body hash of section 2.4, which includes the `modules` listing. |
| `lock_hash` | object | Digest record over the canonical lock bytes of the resolved package set. |
| `modules` | array | Module records sorted in strict ascending bytewise order of `module_id`; no duplicate `module_id`. Empty when no selected package owns a module. |
| `table_hash` | object | Digest record defined in section 2.4: canonical bytes with `table_hash` and every `resolved_path` removed. |

Each module record is the closed object:

| Field | Type | Rule |
|---|---|---|
| `module_id` | string | Stable module ID from the manifest entry (section 3.4). |
| `package` | string | Owning package name. |
| `version` | string | Owning package SemVer. |
| `content_hash` | object | Owning package content hash digest record: the lock pin content hash, or the root manifest content hash for the root package. |
| `source_kind` | string | `store` or `local_path`; a root package is always `local_path`. |
| `source_locator` | string | Pin source locator (`sha-256:<digest>` or the `local_path` locator). The root package uses `.`. |
| `path` | string | Package-relative module source path from the manifest entry. |
| `resolved_path` | string | Path the resolver opens: the package directory joined with `path`. It is absolute when the invocation roots are absolute and relative when they are relative. It is derived and excluded from `table_hash`. |

All hashes are digest records of section 2.1. The seed record [`example-module-evidence/module-table.json`](example-module-evidence/module-table.json) is the canonical record for [`example-module-package`](example-module-package/themis.manifest.json):

```json
{
  "build_profile": "release",
  "lock_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "c7f439145b4e195505a222eab1a98c6033c0c25f44039a9c1ed2b7d60d9a0f77",
    "hash_algorithm": "sha-256"
  },
  "modules": [
    {
      "content_hash": {
        "canonicalization_version": "jcs-rfc8785-1",
        "digest": "18ae8fdf215d15669ef5c6ea15799d7e76b57e00bb8d34753e5e68d5c6915da9",
        "hash_algorithm": "sha-256"
      },
      "module_id": "demo_mod.alpha",
      "package": "demo_mod_app",
      "path": "src/alpha.themis",
      "resolved_path": "src/alpha.themis",
      "source_kind": "local_path",
      "source_locator": ".",
      "version": "0.1.0"
    },
    {
      "content_hash": {
        "canonicalization_version": "jcs-rfc8785-1",
        "digest": "18ae8fdf215d15669ef5c6ea15799d7e76b57e00bb8d34753e5e68d5c6915da9",
        "hash_algorithm": "sha-256"
      },
      "module_id": "demo_mod.main",
      "package": "demo_mod_app",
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
      "digest": "18ae8fdf215d15669ef5c6ea15799d7e76b57e00bb8d34753e5e68d5c6915da9",
      "hash_algorithm": "sha-256"
    },
    "manifest_hash": {
      "canonicalization_version": "jcs-rfc8785-1",
      "digest": "94d35a538926fa022cd963da7ae997a9004c3016d27adacea4168b6b402b7e0d",
      "hash_algorithm": "sha-256"
    },
    "name": "demo_mod_app",
    "version": "0.1.0"
  },
  "schema_version": "themis.package_module_table.v1",
  "table_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "1db36022722576b7811577c98d6fbd3c53f02abdf34ae3828e8b02e7f6b213de",
    "hash_algorithm": "sha-256"
  }
}
```

### 10.3 Failure rules

| Situation | Error |
|---|---|
| Schema 1.0 manifest with `modules`; unknown schema version; unsorted or malformed module entry; invalid module ID; non-array `modules`; module path excluded from the content tree | `PKG-ERR-SCHEMA` |
| Duplicate module ID inside one manifest or across two selected packages | `PKG-ERR-MODULE-DUPLICATE` |
| Absolute, `..`, non-ASCII or malformed module path; canonical path outside the package root; symbolic-link traversal | `PKG-ERR-PATH-ABSOLUTE` |
| Missing `modules` listing on the root or a selected package, including a schema 1.0 manifest; listed module file missing or not a regular file | `PKG-ERR-MODULE-MISSING` |
| Missing `local_path` package directory | `PKG-ERR-PACKAGE-MISSING` |
| Stale lock, root content drift, store content drift or missing store entry, local module drift | `PKG-ERR-LOCK-STALE`, `PKG-ERR-HASH-MISMATCH` |
| Release build with a `local_path` pin; development lock offered to a release profile; dependency absent from pins | `PKG-ERR-MUTABLE-DEP`, `PKG-ERR-UNPINNED-DEP` |
| Malformed module table record or digest mismatch | `PKG-ERR-SCHEMA`, `PKG-ERR-BARE-DIGEST`, `PKG-ERR-MODULE-DUPLICATE`, `PKG-ERR-HASH-MISMATCH` |

A module table request on a schema 1.0 manifest always fails with `PKG-ERR-MODULE-MISSING` (after the lock verifies), because a schema 1.0 manifest has no `modules` listing.

### 10.4 Determinism

Two module table resolutions over the same manifest, lock and verified package set produce the same module records in the same order and the same `table_hash`. The ordering depends on `module_id` only; manifest module order, lock pin order and package read order do not change the record. The file bytes are the canonical JCS bytes of the record with no trailing newline when written by `--out`.

`resolved_path` is the only location-dependent field. Two checkouts with the same package layout produce byte-identical records when invoked with the same relative roots and the same `table_hash` regardless of absolute location; a different absolute root changes `resolved_path` and the record bytes but not `table_hash`. No host path enters `table_hash`.

The package-aware build plan `themis.build_plan.v2` records the table `table_hash` as `module_table_hash`, so the plan binds package and module identity without binding checkout or store locations (section 10.5).

### 10.5 Implementation API, command and driver integration

The package tool `themis-pkg` (crate `themis-pkg` 0.1.0) implements this section:

- Rust API in `themis_pkg::module_table`: `ModuleTableRequest { manifest_path, manifest, lock, store_root, root_dir, profile }`, `resolve(&request)`, `resolve_from_files(manifest_path, lock_path, store_root, root_dir, profile: Option<BuildProfile>)`, `module_table_hash(&Value)`, `validate_module_table_value(&Value)`, `ModuleTable` and `ModuleRecord`. `resolve_from_files` uses the lock `build_profile` when no profile is given. `Manifest` adds `schema_version()`, `modules() -> Option<Vec<ModuleEntry>>` and `require_modules()`.
- Command: `themis-pkg module-table <MANIFEST> [--manifest FILE] [--lock FILE] [--store DIR] [--root-dir DIR] [--profile release|development] [--json] [--out FILE]`. Defaults are `themis.manifest.json`, `themis.lock.json`, `.themis/store`, root directory `.`, and the lock profile. `--json` prints the canonical record followed by one newline; `--out` writes the canonical bytes without a newline; without `--json` the command prints a human-readable summary that includes `table_hash`.

The package tool and API do not compile modules or read module headers. Since artifact version 0.1.1 the workspace driver consumes the verified table for canonical package workspaces:

1. `themis-build --workspace` detects a canonical package manifest (`schema_version` `"1.0"` or `"1.1"`) and calls `resolve_from_files` after lock/MVS with `--lock` (default `<manifest dir>/themis.lock.json`), `--store` (default `<root-dir>/.themis/store`) and `--root-dir` (default workspace directory). A `development` lock resolves `local_path` pins relative to `--root-dir` and may carry verified store pins for transitive dependencies; a `release` lock reads verified content-addressed store entries. A missing lock or a `PKG-ERR-*` failure is reported as `MOD-ERR-MANIFEST` with the package code and `themis-pkg resolve` guidance in the actual text.
2. The driver maps each table module to its `resolved_path`, uses `<package>:<path>` (for example `mod_lib:src/lib.themis`) as the deterministic display and source name, parses only those files, checks duplicate IDs and each module header `id` against the manifest entry (`MOD-ERR-ID-MISMATCH`), and applies the shared graph rules for reachability, visibility, interface extraction and ordering. The absolute `resolved_path` is not written into diagnostics or the plan.
3. The package-aware path supports `--check`, merged builds, `--emit-tir`, `--emit-module-tir`, `--separate`, per-module object emission and linking. A canonical schema 1.0 workspace fails closed through the module table because schema 1.0 has no `modules` listing; prototype `themis.package_manifest.v1.1` manifests and directory scans keep the legacy loader.
4. For a canonical package workspace, `--emit-build-plan-json` writes canonical `themis.build_plan.v2` with `schema_version: "themis.build_plan.v2"`, `entry_module`, `abi_profile_version`, `target_triple`, `tir_schema_version` (`"0.0.10"`), `build_profile`, `root {name, version, manifest_hash, content_hash}`, `lock_hash`, `module_table_hash` (the table `table_hash`), `link_order`, sorted `packages` (the root plus each package owning at least one module, with source kind and locator) and sorted `modules` (reachable compiled modules with `source`, `package`, `package_version`, `content_hash`, `source_kind`, `source_locator`, `package_path`, extracted `interface_hash`, `imports` and `direct_imports`). `themis.build_plan.v1` is unchanged for prototype-manifest and directory-scan workspaces; `--emit-build-plan` keeps its deterministic text projection. The v2 record shape and driver details are described in [module imports](../../docs/module-imports.md) section 5.2.
5. `--emit-build-record <file>` writes the package build record of section 11 for a canonical package workspace, in merged or separate mode, alone or with `--emit-build-plan-json`. The sidecar binds `plan_hash`, the root/lock/module-table hashes, compiler identity, per-module package/table/interface bindings, per-module TIR/object hashes in separate mode or the merged TIR hash in merged mode, and the executable/object hash. It is opt-in and does not change plan v2 or artifact bytes; section 11.4 records its failure rules.
6. Limits: the existing `themis.provenance.json` and ABI-closed `themis.build_provenance.v1` do not embed the build record; per-module TIR/object metadata and the link verifier carry no package fields; data-only packages are omitted from plan `packages`; canonical schema 1.1 module entries carry no interface pins; `themis-interface workspace` does not consume the table; the default build remains merged and there is no runtime loader; `--separate` keeps its export subset and `--lib --separate` remains unsupported. Section 12.4 records these limits.

## 11. Package build record (`themis.package_build_record.v1`)

### 11.1 Role and emission

The package build record is the opt-in sidecar that binds one package-aware build to the verified package module table, the resolved build plan, the module interface and artifact digests and the compiler identity. It is derived build evidence for a canonical package workspace; it is not a lock record, not a committed authority and not embedded in `themis.provenance.json` or the ABI-closed `themis.build_provenance.v1`.

Emission rules:

1. **Opt-in command.** `themis-build --workspace ... --emit-build-record <file>` writes the record. The flag is workspace-only and requires a canonical package manifest (`schema_version` `"1.0"` or `"1.1"`) with a verified module table. Prototype manifests (`themis.package_manifest.v1.1`), directory scans and single-file builds reject the flag with exit code 2 and write no record.
2. **Artifact required.** `--check` produces no artifact and rejects `--emit-build-record` with exit code 2. The flag is accepted only for a build that emits an executable or object.
3. **Modes.** The record is emitted for the merged default build and for `--separate`. It may be requested alone or together with `--emit-build-plan-json`; adding it does not change the default outputs, the `themis.build_plan.v2` bytes or the executable/object bytes.
4. **Canonical bytes.** The file is the canonical JCS UTF-8 bytes of the closed record with no trailing newline. The bytes written are exactly the record whose `record_hash` is computed.
5. **Artifact hashing at emission.** The driver reads the artifact it just wrote and hashes its bytes. A missing or unreadable artifact fails emission with exit code 1 and no record is written; a record write failure also fails with exit code 1. A failed build writes no record.
6. **No paths.** No checkout path, store root, output path, object directory or timestamp is recorded. All location-dependent identities are represented by hashes.

### 11.2 Record fields

The record is a closed object:

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | Always `themis.package_build_record.v1`. |
| `record_kind` | string | `package_build_record`. |
| `build_profile` | string | `release` or `development`, from the verified module table. |
| `build_mode` | string | `merged` or `separate`. |
| `artifact_kind` | string | `executable` or `object`. |
| `entry_module` | string | Compiled entry module ID. |
| `link_order` | array | Reachable module IDs in deterministic link order; unique. |
| `root` | object | `{name, version, manifest_hash, content_hash}` copied from the verified module table root. |
| `lock_hash` | object | Digest record over the canonical lock bytes, copied from the verified module table. |
| `module_table_hash` | object | The verified module table `table_hash`, which excludes `resolved_path`. |
| `plan_hash` | object | Digest record over the canonical JCS bytes of `themis.build_plan.v2` (without the trailing newline the plan file appends). |
| `compiler` | object | Closed `{identity, version, opt_level, abi_profile_version, target_triple, tir_schema_version}`. |
| `modules` | array | Compiled module records, sorted in strict ascending bytewise order of `module_id`; no duplicate `module_id`. |
| `outputs` | object | Closed `{executable_hash, object_hash, merged_tir_hash}`; each is a digest record or `null`. |
| `record_hash` | object | Digest record over the canonical bytes of the record with `record_hash` removed (section 2.4). |

The closed `compiler` object:

| Field | Rule |
|---|---|
| `identity` | Builder identity, `themis-build` for this driver. |
| `version` | Builder crate version, `0.0.1` at this publication. |
| `opt_level` | Closed set `O0`, `O1`, `O2`; the requested `-O` level. |
| `abi_profile_version` | ABI profile from the build plan (`0.0.1` at this publication). |
| `target_triple` | Target triple from the build plan (`arm64-apple-macosx14.0.0` for V1). |
| `tir_schema_version` | TIR schema version from the build plan (`0.0.10`). |

Each compiled module record is closed:

| Field | Rule |
|---|---|
| `module_id` | Stable module ID; unique in the record and present in the verified module table. |
| `source` | Deterministic `<package>:<path>` display, equal to the plan `source` and never an absolute path. |
| `package` | Owning package name. |
| `package_version` | Owning package version. |
| `content_hash` | Owning package content hash digest record. |
| `source_kind` | `store` or `local_path`. |
| `source_locator` | Pin source locator; `.` for the root package. |
| `package_path` | Package-relative module path from the table. |
| `interface_hash` | Extracted `themis.module_interface.v1` hash digest record. |
| `tir_hash` | Separate mode: the `themis-tir-hash-v0` digest record of that module's per-module TIR document (TIR 0.0.10; its `canonicalization_version` is the TIR canonical form version). Merged mode: `null`. |
| `object_hash` | Separate mode: SHA-256 digest record of that module's `.o` object, including objects built in a temporary directory and removed after linking. Merged mode: `null`. |

`outputs` shape rules:

- `artifact_kind: "executable"`: `outputs.executable_hash` is the SHA-256 digest record of the executable bytes; `outputs.object_hash` is `null`.
- `artifact_kind: "object"`: `outputs.object_hash` is the SHA-256 digest record of the object bytes; `outputs.executable_hash` is `null`.
- `build_mode: "merged"`: `outputs.merged_tir_hash` is the TIR hash of the merged TIR document (the V1 no-import emission is TIR 0.0.9) and every module `tir_hash`/`object_hash` is `null`.
- `build_mode: "separate"`: `outputs.merged_tir_hash` is `null` and every module carries `tir_hash` and `object_hash` digest records.

The seed sidecar [`example-module-evidence/build-record.json`](example-module-evidence/build-record.json) is a shape demonstration bound to the real root, lock and module-table seed hashes; its plan, interface, TIR, object and executable digests are illustrative values computed by `check-package.py` over labelled inputs, not evidence that the example package was built. The `record_hash` is real and recomputable.

`record_hash` is computed over the canonical JCS bytes of the record with top-level `record_hash` removed before canonicalization (removed, never zeroed). It covers every other member, including the merged/separate module hash fields and `outputs`.

### 11.3 Determinism and portability

Two builds of the same package graph with the same compiler identity, opt level and output content produce the same record bytes. Because no path is recorded:

- building the same workspace from a copied checkout and a copied store root produces byte-identical plan, executable/object, per-module object and build-record bytes;
- a repeated build into different output paths produces identical record bytes;
- `plan_hash` and `module_table_hash` are location-independent, and `record_hash` binds only the record's own canonical bytes.

The record is tamper-evident. A consumer recomputes the SHA-256 digest record of the executable or object it holds (and of each per-module object in separate mode) and compares it with `outputs`/`modules[].object_hash`, then recomputes `record_hash`. A modified or missing executable/object no longer matches the record. The driver hashes the artifact at emission but does not verify artifacts again after the build; verification is the consumer's responsibility.

### 11.4 Failure rules

| Situation | Behaviour |
|---|---|
| `--emit-build-record` with `--check`, a prototype/scan workspace or a single-file build | Driver rejects with exit code 2 and writes no record. |
| Missing lock, unverified package table, or any `PKG-ERR-*` resolution failure | The package table fails before the build; no record is written (exit code 1 with `MOD-ERR-MANIFEST` and the package code). |
| Compile/link failure | Build fails; no record is written. |
| Missing or unreadable output artifact at emission; record write failure | Driver reports the error and exits 1; no complete record is written. |
| Missing table binding for a compiled module or an inconsistent per-module TIR/object set | Record emission fails closed with an error; no partial record is written. |
| Tampered or missing executable/object when a consumer verifies a record | Artifact digest mismatch (or missing artifact); the record does not match the artifact. |
| Malformed record: unknown member, wrong `schema_version` or `record_kind`, missing required field, invalid `build_mode`/`artifact_kind`, wrong merged/separate or executable/object shape, bare digest string, or malformed module/output hash | Record is invalid; the closed schema (section 11.2) and the section 2.4 hash rule reject it. |

The driver's rejections are command errors (exit code 2 for usage/unsupported combinations; exit code 1 for build or emission failures), not new `PKG-*` codes.

### 11.5 Implementation API, CLI and limits

The builder lives in `themis_modules::plan` and is re-exported from the `themis-modules` crate: `PackageBuildRecordInputs`, `package_build_record_value`, `package_build_record_json` and `package_build_record_hash_value`. The driver's `--emit-build-record <file>` path supplies the merged TIR document or the per-module TIR set and object hashes, hashes the executable/object it wrote, and calls the builder. The builder also supports `artifact_kind: "object"` for an object output and is covered by a unit test; the package-aware workspace runs in the recorded suites emit executables, because workspace `--lib` remains constrained by the existing entry/`--lib` rule and `--lib --separate` remains unsupported.

Limits of this record and publication:

- **Unsigned sidecar.** The record is not signed or attested; `record_hash` is an integrity digest, not an authenticity proof.
- **Not embedded in existing provenance.** `themis.provenance.json` (`themis.package_provenance.v1`) and the ABI-closed `themis.build_provenance.v1` are unchanged and do not embed the build record. Binding the sidecar into provenance or signing it is future work.
- **No automatic post-build re-verification.** The driver hashes artifacts at emission but does not re-read or re-verify them later, and it writes no lock/commitment after the build. Consumer-side verification is the separate `themis-pkg verify-build-record` command of section 11.6; it is manual/on-demand, not an automatic build hook.
- **Toolchain and host bindings not separately bound.** The record binds compiler identity/version, opt level, ABI profile, target triple, TIR schema version and the resulting artifact hashes; it does not record the pinned LLVM/clang identity, the `--host-bindings` input file or the host environment separately.
- **Package fields are not in per-module artifacts.** Build-record module bindings do not add package fields to TIR documents, object metadata or linker verification; those key on module, content and interface hashes.
- **Existing module limits remain.** Data-only packages omitted from plan `packages` and build-record modules, canonical schema 1.1 module entries without interface pins, `themis-interface workspace` not consuming the table, the default merged build and the absence of a runtime loader remain as stated in section 12.

The record's conformance evidence is `PKG-BUILD-01` and `PKG-RECORD-01` in section 12.5.

### 11.6 Consumer verification (`themis-pkg verify-build-record`)

The consumer-side verifier recomputes the record and its bindings from the package inputs and existing artifacts. It does not rebuild native artifacts and performs no network access. Command:

```text
themis-pkg verify-build-record <RECORD> [--record FILE] [--manifest FILE]
    [--lock FILE] [--store DIR] [--root-dir DIR] --artifact PATH
    [--module-objects DIR] [--plan FILE] [--tir FILE] [--module-tir DIR]
```

The record is positional or `--record FILE`. Defaults are `themis.manifest.json`, `themis.lock.json`, `.themis/store` and root directory `.`; `--artifact PATH` is required. The verifier only reads inputs and artifacts; it writes or modifies nothing.

Verification steps:

1. **Record shape.** The record file must be the canonical JCS bytes of the closed record with no trailing newline. Pretty-printed, whitespace-modified or non-canonical bytes are `PKG-ERR-SCHEMA`; unknown members, wrong types, malformed digest records (`PKG-ERR-BARE-DIGEST` for a bare digest string), invalid module IDs, unsorted or duplicate module IDs, a non-portable `source` (`<package>:<path>` is required), or inconsistent merged/separate or executable/object shapes are rejected. TIR hash records carry the TIR canonical form version (`0.0.9` for V1 no-import TIR, `0.0.10` for import-using TIR) and SHA-256, not `jcs-rfc8785-1`.
2. **Record hash.** Recompute `record_hash` per section 2.4 and compare it with the recorded value; a mismatch is `PKG-ERR-HASH-MISMATCH`.
3. **Root manifest and lock.** Load the manifest and lock, recompute the manifest body hash and the canonical lock hash, and compare `root.manifest_hash` and `lock_hash`; mismatches are `PKG-ERR-HASH-MISMATCH`. A wrong or stale manifest/lock that passes these checks is rejected by the module table resolution in step 4 with that step's error code.
4. **Module table.** Resolve `themis.package_module_table.v1` with the section 10 rules using the record `build_profile` and the manifest, lock, store and root directory. Compare the root name, version, manifest hash and content hash, lock hash, `module_table_hash` and build profile. Every record module must exist in the verified table with identical package, version, content hash, source kind, source locator, package path and `<package>:<path>` source; mismatches fail closed (`PKG-ERR-BUILD-RECORD`; digest mismatches are `PKG-ERR-HASH-MISMATCH`). Missing or unverified packages fail with the table's codes (`PKG-ERR-PACKAGE-MISSING`, `PKG-ERR-HASH-MISMATCH`, `PKG-ERR-LOCK-STALE`, and the other `PKG-ERR-*` codes).
5. **Module graph and interfaces.** Recompute the module graph and interface hashes from the resolved package sources with the same source loader and interface extraction the driver uses. The recomputed entry module, link order and compiled module set must equal `entry_module`, `link_order` and the sorted `modules[].module_id` set; each recomputed `interface_hash` must equal the record value; mismatches are `PKG-ERR-HASH-MISMATCH` and a graph/interface recomputation failure is `PKG-ERR-BUILD-RECORD`.
6. **Build plan.** Recompute the canonical `themis.build_plan.v2` bytes from the recomputed graph and verified table, hash them, and compare `plan_hash`; a mismatch is `PKG-ERR-HASH-MISMATCH`. When `--plan FILE` is supplied, the file (canonical JCS bytes with at most one trailing newline) must equal the recomputed plan bytes; a mismatch is `PKG-ERR-HASH-MISMATCH`.
7. **TIR.** Recompute TIR hashes from the current frontend: for `separate`, per-module TIR 0.0.10 via per-module lowering and compare each `modules[].tir_hash`; for `merged`, merged TIR via merged lowering and compare `outputs.merged_tir_hash`. Mismatches are `PKG-ERR-HASH-MISMATCH`; a recomputation failure is `PKG-ERR-BUILD-RECORD`. When `--module-tir DIR` (separate) or `--tir FILE` (merged) is supplied, the supplied TIR documents must hash to the recorded TIR hash; a missing or unreadable file is `PKG-ERR-BUILD-RECORD` and a hash mismatch is `PKG-ERR-HASH-MISMATCH`. `--tir` with a separate record or `--module-tir` with a merged record is `PKG-ERR-BUILD-RECORD`.
8. **Objects and artifact.** For `separate`, `--module-objects DIR` is required: each `<module_id>.o` is hashed with SHA-256 and compared with `modules[].object_hash`. A missing/unreadable object is `PKG-ERR-BUILD-RECORD`; a mismatch is `PKG-ERR-HASH-MISMATCH`. The `--artifact PATH` file is hashed with SHA-256 and compared with `outputs.executable_hash` for `artifact_kind: "executable"` or `outputs.object_hash` for `artifact_kind: "object"`; missing/unreadable is `PKG-ERR-BUILD-RECORD`, a mismatch is `PKG-ERR-HASH-MISMATCH`. In merged mode there are no per-module objects.
9. **Result.** A successful verification prints `verify-build-record: OK`, the `build_record_hash`, `plan_hash`, build mode, artifact kind, artifact hash and one `module <id>` line per module, and exits 0. A failure prints `error[PKG-ERR-...]: ...` to stderr and exits 1.

Limits of the verifier: it does not rebuild the executable or objects; it hashes the artifact/object files the consumer supplies. It does not verify LLVM/clang toolchain identity, sign or attest the record, or prove that the compiler was not compromised. Recomputation uses the current compiler sources and frontend, so a compiler change that alters interfaces, TIR or the plan produces a mismatch rather than a false pass. A two-build reproducible check is a consumer procedure: build twice into separate output paths, require identical record/plan/artifact bytes, and verify each record with this command; the verifier itself has no rebuild mode.

The TIR hash record shape in the build-record schema uses THEMIS-TIR-SCHEMA-001's TIR hash record canonicalization convention (TIR canonical form version), while `plan_hash`, `record_hash`, manifest/lock/table hashes, interface hashes and artifact/object hashes use the package D-01 digest record with `jcs-rfc8785-1`. Artifact version 0.2.1 corrects the schema to distinguish the TIR hash record from the JSON digest record; no package build record produced by the 0.2.0 driver changes.

## 12. Error codes, conformance IDs and version rules

### 12.1 Closed error and warning codes

| Code | Class | Condition |
|---|---|---|
| `PKG-ERR-SCHEMA` | error | Record violates the schema, has an unknown member, an unsupported `schema_version`, a schema 1.0 manifest with `modules`, an unsorted or malformed module entry, an invalid module ID, a module path excluded from the content tree, a non-canonical lock or module table file, or a file not named and encoded by section 1. |
| `PKG-ERR-BARE-DIGEST` | error | A bare digest string appears where a digest record is required. |
| `PKG-ERR-HASH-MISMATCH` | error | A recomputed digest (`content_hash`, manifest body hash, lock hash, module table hash, artifact digest) differs from the recorded value or from the store path key; hard build error. |
| `PKG-ERR-MVS-CONFLICT` | error | No version satisfies every requirement of the complete graph. |
| `PKG-ERR-AMBIGUOUS-SOURCE` | error | Two sources offer the same `name` and `version` with different `content_hash`. |
| `PKG-ERR-UNPINNED-DEP` | error | A release build has a dependency absent from the lock pins, a lock with `build_profile` not `release`, or a pin missing its exact version or content hash; a module table over a lock whose dependency closure is incomplete. |
| `PKG-ERR-MUTABLE-DEP` | error | A release build has a dependency whose `source.kind` is `local_path`. |
| `PKG-ERR-LOCK-STALE` | error | `root.manifest_hash` differs from the current manifest body hash. |
| `PKG-ERR-YANKED-EXACT` | error | A new resolution names a yanked version by exact requirement. |
| `PKG-ERR-STORE-IMMUTABLE` | error | An attempt to overwrite an existing store entry with a different payload. |
| `PKG-ERR-UNPINNED-TOOLCHAIN` | error | The provenance record lacks an exact `major.minor.patch` LLVM pin, or the seed identity or minimum version is missing. |
| `PKG-ERR-PATH-ABSOLUTE` | error | A path in a hash input is absolute, contains `..`, or is not ASCII `/`-separated repository-relative; or a module path is absolute, contains `..`, is not ASCII, canonicalizes outside its package root or traverses a symbolic link. |
| `PKG-ERR-MODULE-DUPLICATE` | error | A module ID appears twice in one manifest `modules` listing or in two selected packages of one module table. |
| `PKG-ERR-MODULE-MISSING` | error | A module-aware build requests a module table and the root or a selected package has no `modules` listing, or a listed module source is missing or is not a regular file. |
| `PKG-ERR-PACKAGE-MISSING` | error | A selected `local_path` pin has no package directory during module table resolution. |
| `PKG-ERR-BUILD-RECORD` | error | Consumer-side build-record verification cannot proceed: a required artifact, module object, plan/TIR evidence file is missing or unreadable, or the module graph/interface/TIR recomputation fails. Digest mismatches use `PKG-ERR-HASH-MISMATCH`. |
| `PKG-WARN-YANKED-PIN` | warning | An existing lock pin names a yanked version; the pin resolves from the content-addressed store and the build proceeds. |

### 12.2 Bump rules

- Adding, removing or changing a member of any record kind, or changing the on-disk file names or the canonical encoding, bumps the schema version of that record; the records are closed-world, so an optional additive member is not exempt. Manifest schema 1.1 adds the optional `modules` member to schema 1.0; a schema 1.0 reader MUST reject 1.1, and a schema 1.1 reader accepts both 1.0 and 1.1.
- A new derived record kind is published as its own closed record with a `schema_version` naming the record, as `themis.package_module_table.v1` and `themis.package_build_record.v1` do; it does not change the lock record or the MVS rule. The lock, provenance, reproducibility report, resolver determinism report and yank records remain at schema `1.0` in this publication. Artifact version 0.2.0 is a MINOR publication that adds the package build record; the manifest record schema 1.0/1.1 and the module table record are unchanged.
- Changing the package content hash rule, a hash input formula or the `canonicalization_version` bumps the schema version and the `canonicalization_version` when the canonical JSON profile changes.
- Changing the resolver policy, the tie-break rule or the MVS selection rule bumps the schema version and the resolver `version`; a lock record records the resolver that produced it.
- Adding a source kind or a requirement form is a MINOR schema change under the house versioning rule.
- The record `schema_version` moves separately from every package SemVer: a package release never changes the record schema and a record schema change never renames a package version.

### 12.3 Out of scope for artifact version 0.2.1

- A remote package registry or any network resolution; V1 and this artifact resolve local packages and the local content-addressed store only. The registry is a separate companion artifact.
- A module-level resolver, module-level lock pins or a second MVS over modules; MVS and the lock stay package-level, and the module table of section 10 is derived.
- Embedding or signing the package build record in `themis.provenance.json`, the ABI-closed `themis.build_provenance.v1` or a trust root; the existing package provenance remains single-module and does not embed the sidecar, and the sidecar is unsigned. Consumer verification of section 11.6 is an explicit `themis-pkg` command, not an automatic build hook; the driver still does not re-verify artifacts after emission.
- Rebuilding native artifacts inside the verifier or an in-verifier two-build reproducibility mode: `verify-build-record` hashes the existing executable/object and module-object files. A two-build reproducible check is a consumer procedure (build twice, compare identical record/plan/artifact bytes, verify each record).
- Binding the pinned LLVM/clang toolchain, the `--host-bindings` input file or the host environment separately inside the build record; the record binds compiler identity/version, opt level, ABI/target/TIR identity and the resulting artifact hashes instead.
- Package-aware workspace `--lib` output for the build record: `artifact_kind: "object"` is defined and unit-tested, while workspace `--lib` remains constrained by the existing entry/`--lib` rule and `--lib --separate` remains unsupported; the recorded end-to-end build-record cases emit executables.
- Package identity fields inside per-module TIR or object metadata, or package-identity checks in the link verifier or ABI; per-module artifacts key on module, content and interface hashes. A module table record does not assert that a module compiles or that two modules' interfaces agree.
- `themis-interface workspace` consuming the package module table; that tool still reads a prototype manifest or a directory scan.
- Data-only package records in `themis.build_plan.v2` `packages`: the package tool verifies data-only packages, but the plan lists only the root and packages owning at least one module.
- Interface pins in canonical schema 1.1 manifest entries: the entries are closed `{id, path}` records. Package-aware builds compute and record interface hashes in the plan and TIR rather than pinning them in the manifest; prototype manifests keep their interface-pin form.
- A runtime loader; the default build remains merged. `--separate` covers the declared export subset and `--lib --separate` is unsupported.
- Signing, attestation chains and a trust root; the `attestation` field is reserved and `null` in schema 1.0.
- Pre-release and build-metadata SemVer forms in package versions; record schema 1.0 and 1.1 admit the numeric `major.minor.patch` triple only.
- The native artifact provenance `themis.build_provenance.v1` and module metadata, owned by [THEMIS-ABI-001 §6, §7](../abi/themis-abi-arm64.md).
- `themis.transform_record.v1`, preservation contracts and TCB manifests, owned by [THEMIS-ABI-001 §7.3](../abi/themis-abi-arm64.md) and [THEMIS-PRES-001](../preservation/themis-preservation-and-tcb.md).

### 12.4 Recorded limitations of this publication

- The package tool `themis-pkg` 0.1.0 implements the manifest schema 1.0 and 1.1 parser, deterministic MVS resolver, lock record, content-addressed store, yank handling, build provenance, reproducibility checks, the derived module table and the section 11.6 consumer build-record verifier; `themis-modules::plan` implements the build-plan v2 and build-record builder. `tests/packages/run_packages_suite.py` records 81/81 package cases in [`tests/packages/RESULTS.md`](../../tests/packages/RESULTS.md), including 13 module manifest/table cases, 2 published module seed/check-tool cases, 10 package-aware build driver cases, 7 package build-record cases and 8 build-record verifier cases; `cargo test -p themis-pkg` records 59 crate tests (4 build-record verifier tests) and `cargo test -p themis-modules` records 31 tests (3 build-record unit tests). `tests/imports` records 50/50 cases (11 positive, 37 negative and 2 legacy, including 2 positive and 5 negative package cases; both package positives emit and validate build records). The seed records remain shape demonstrations; their `source_revision` and digests are illustrative values computed by `check-package.py` over the seed files, not evidence about a real source revision.
- The seed package `example-package/` and `example-evidence/` remain at manifest schema `1.0`. `example-module-package/` and `example-module-evidence/module-table.json` are the schema `1.1` and module table seed records; `example-module-evidence/build-record.json` is the build-record seed sidecar. Its root, lock and module-table hashes bind the real module table seed; its plan, interface, TIR, object and executable digests are illustrative (TIR hashes use canonicalization version `0.0.10`), while `record_hash` is recomputed. `check-package.py` validates 12 seed records and 68 negative probes.
- The workspace driver `themis-build --workspace` consumes the verified module table for canonical package manifests (schema `1.0`/`1.1`), maps module IDs to resolved sources with `<package>:<path>` display, checks module header `id`s (`MOD-ERR-ID-MISMATCH`) and emits `themis.build_plan.v2` with root manifest/content hashes, lock hash, `module_table_hash`, package records, module package/table bindings and extracted interface/import hashes. The opt-in `--emit-build-record` sidecar of section 11 binds `plan_hash`, the root/lock/module-table hashes, compiler/ABI/TIR identity, per-module package/table/interface/TIR/object hashes and the executable/object hash, with `record_hash` over canonical bytes minus `record_hash` and no paths; it works in merged and separate modes, is byte-identical across copied checkout/store roots and repeated builds, and rejects `--check`, prototype/scan workspaces and single-file builds with exit 2. The consumer command `themis-pkg verify-build-record` of section 11.6 recomputes and checks those bindings against the manifest, lock, store/`local_path` inputs, `themis-modules` graph/interface/plan/TIR recomputation and the supplied artifact/object files, including merged and separate records, optional plan/TIR evidence, tampered/missing artifacts and wrong manifest/lock/table inputs. `themis.build_plan.v1` remains unchanged for prototype-manifest and directory-scan workspaces. Remaining limits: the existing single-module `themis.provenance.json` and ABI-closed `themis.build_provenance.v1` do not embed the build record; the sidecar is unsigned and the driver does not re-verify artifacts after emission (verification is the explicit `themis-pkg` command, not an automatic hook); the verifier hashes existing artifacts and does not rebuild native output, and it does not bind LLVM toolchain identity; `--host-bindings` and the LLVM toolchain are not separately bound; `artifact_kind: object` is unit-tested only and package-aware workspace `--lib` keeps its entry/`--lib` constraint; package fields are not carried in per-module TIR/object metadata or checked by the link verifier; data-only packages are omitted from plan `packages` and build-record modules; canonical schema 1.1 module entries carry no interface pins; `themis-interface workspace` does not consume the table; the default build remains merged and there is no runtime loader; `--separate` keeps its export subset and `--lib --separate`, generic exports, traits/impls, cross-module function values and third-module provider types remain outside the separate path.
- The `yanks.json` seed demonstrates the yank index record; it does not claim that any real package version is yanked.
- The pinned toolchain values in the seed provenance record repeat the values fixed by [THEMIS-ABI-001 §6.2](../abi/themis-abi-arm64.md) as a shape demonstration.

### 12.5 Conformance test IDs

This artifact owns these package conformance test IDs (the `PKG-*` IDs named in [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md) and additions consistent with it):

| ID | Checks |
|---|---|
| `PKG-MANIFEST-01` | Manifest and lock record carry `schema_version` separate from package SemVer; a schema 1.0 reader rejects an unknown field, another `schema_version`, a schema 1.1 manifest and a schema 1.0 manifest carrying `modules`; a schema 1.1 reader accepts 1.0 and 1.1; a bare digest is rejected. |
| `PKG-MODULE-01` | Manifest schema 1.1 `modules` entries are closed `{id, path}` objects, sorted by ID, unique within the manifest, with `lower_snake_case` IDs and content-tree-covered paths; a module-aware build requires the listing on the root and each selected package and rejects duplicate IDs across packages, missing or non-regular module files, path escapes and symbolic-link traversal. |
| `PKG-TABLE-01` | `themis.package_module_table.v1` records the root name, version, manifest hash and content hash, the lock hash and the build profile; modules are sorted by `module_id` with owning package, version, content hash, source kind, source locator, package-relative path and derived `resolved_path`; the root, lock and package content hashes verify before module records are emitted; `table_hash` follows the section 2.4 projection and excludes `resolved_path`. |
| `PKG-BUILD-01` | A canonical package workspace is resolved through `themis_pkg::module_table` after lock/MVS (`local_path` development or verified store entries); module IDs map to table sources with `<package>:<path>` display and header `id` checks (`MOD-ERR-ID-MISMATCH`); `themis.build_plan.v2` binds the root manifest/content hashes, lock hash, `module_table_hash`, package records, module package/table bindings and extracted interface/import hashes; `themis.build_plan.v1` is unchanged for prototype-manifest and directory-scan workspaces; `PKG-ERR-*` driver failures surface as `MOD-ERR-MANIFEST`. |
| `PKG-RECORD-01` | The opt-in `themis.package_build_record.v1` sidecar exists only for a canonical package workspace with a built artifact (merged or separate; `local_path` or verified store); it is canonical JCS bytes without a trailing newline and binds `plan_hash`, root/lock/module-table hashes, build profile/mode, entry/link order, compiler/ABI/TIR identity, per-module package/table/interface bindings, per-module TIR/object hashes in separate mode or the merged TIR hash in merged mode, the executable/object hash and a `record_hash` over the canonical record minus `record_hash`; no path is recorded and the record/plan/artifacts are byte-identical across copied checkout/store roots and repeated builds; `--check`, prototype/scan workspaces and single-file builds reject the flag with exit 2 and no record; a tampered or missing executable/object fails consumer digest verification; existing `themis.provenance.json` and ABI-closed `themis.build_provenance.v1` are unchanged and do not embed the sidecar. |
| `PKG-VERIFY-01` | `themis-pkg verify-build-record` recomputes `record_hash`, validates the closed record shape and portable paths, verifies root manifest/lock/module-table hashes from the manifest, lock, store or `local_path` inputs, recomputes the module graph/interface hashes and `themis.build_plan.v2` hash, recomputes per-module or merged TIR hashes, hashes the module objects and artifact, and checks optional plan/TIR evidence files; it detects record-field or artifact tampering, missing artifacts/objects/evidence, and wrong manifest/lock/table inputs, and does not rebuild native artifacts. |
| `PKG-LOCK-01` | Lock record pins the resolved build list, the resolver identity and version, the resolver policy `mvs` and the fixed tie-break, and the versioned hash records; lock bytes are canonical. |
| `PKG-MVS-01` | MVS over the complete requirement graph yields one stable build list; two conforming resolver implementations produce the same `pins` and lock hash (report `themis.resolver_determinism_report.v1`). |
| `PKG-STORE-01` | Content-addressed immutable store keyed by the digest record at the settled path; an overwrite attempt is rejected; a read digest mismatch is a hard error. |
| `PKG-YANK-01` | Yank hides from new resolutions, an existing lock pin stays valid with warning `PKG-WARN-YANKED-PIN`, and the artifact is not deleted. |
| `PKG-PROV-01` | Provenance records builder, recipe version and commands, toolchain identity including the exact LLVM pin, input and lock hashes, output digest, target, `reproducible` flag and the reserved `attestation` field. |
| `PKG-REPRO-01` | Two builds from identical inputs produce equal content hashes; a differing content hash is `PKG-ERR-HASH-MISMATCH`; the reproducibility report records the comparison. |
| `PKG-PIN-01` | A release build with an unpinned dependency, a stale lock or a mutable `local_path` dependency fails; a provenance record with a non-exact LLVM pin fails. |
| `PKG-HASH-01` | Every hash is the digest record `{canonicalization_version, hash_algorithm, digest}`; the package content hash, manifest body hash, lock hash and provenance hash follow sections 2.3 and 2.4. |
| `CMP-PROV-01` | The package provenance records the seed identity, the minimum seed version and the exact LLVM pin shared with [THEMIS-ABI-001 §6](../abi/themis-abi-arm64.md) and [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md). |
| `TIR-HASH-01` | The shared versioned hash record applies to manifest, lock and provenance hashes; the manifest `source_revision` is the same identifier as the TIR `source_revision`. |

`CMP-PROV-01` and `TIR-HASH-01` are owned by [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) and [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md); they are reused here, not redefined. Suite evidence for these IDs is recorded in [`tests/packages/RESULTS.md`](../../tests/packages/RESULTS.md); `spec/packaging/check-package.py` is the shape, seed hash and negative-probe check of this publication.

## 13. Version fields, revision history and record kinds

### 13.1 Version fields of this artifact

| Field | Value |
|---|---|
| Document ID | `THEMIS-PKG-001` |
| Artifact version | `0.2.1` |
| Manifest record schema versions | `1.0` (no modules) and `1.1` (optional sorted `modules`) |
| Other record schema version of the family | `1.0` for lock, provenance, reproducibility report, resolver determinism report, yank record, yank index and resolver input |
| Module table record | `themis.package_module_table.v1` (`schema_version` and record identity; `record_kind` `package_module_table`) |
| Build record | `themis.package_build_record.v1` (`schema_version` and record identity; `record_kind` `package_build_record`) |
| Canonical JSON profile consumed | `jcs-rfc8785-1` (D-19) |
| Hash algorithms | `sha-256` (default), `blake3` (allowed) (D-01) |
| TIR schema range (informational) | Published `0.0.10`; accepted window `0.0.7`-`0.0.10`; V1 no-import emission `0.0.9`; import-using emission `0.0.10`. Package records do not bind a TIR tuple; this row records the TIR schema surface this publication was reviewed against. |
| ABI profile consumed | `0.0.1` |
| Decision records implemented | DR-ARCH-D09 (D-09), DR-ARCH-D01 (D-01), DR-ARCH-D11 (D-11), DR-TRL-D19 (D-19) |

The package manifest, lock record, provenance record, reproducibility and resolver determinism reports and module table carry no `tir_schema_version` member. The build record carries its compiler/ABI/TIR identity in the closed `compiler` object (`tir_schema_version` is the plan's `0.0.10` surface) and records per-module TIR hashes in separate mode (TIR 0.0.10) or the merged TIR hash in merged mode (V1 no-import emission 0.0.9). A package build may consume TIR documents in the published `0.0.10` schema or in the accepted `0.0.7`-`0.0.10` window; V1 no-import documents keep emitting `0.0.9` bytes and hashes, and import-using modules emit `0.0.10`. This artifact does not bind package records to one TIR tuple.

### 13.2 Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication of THEMIS-PKG-001: on-disk manifest `themis.manifest.json` and lock record `themis.lock.json` in ASCII canonical JSON; record kinds `themis.package_manifest.v1`, `themis.package_lock.v1`, `themis.package_provenance.v1`, `themis.reproducibility_report.v1`, `themis.resolver_determinism_report.v1`, `themis.package_yank.v1` and `themis.package_yank_index.v1`; digest record and package content hash rule; dependency requirement grammar and source kinds; deterministic MVS resolver with resolver identity, version, policy and tie-break; yank rules; content-addressed immutable store layout; SLSA-style package build provenance with the pinned LLVM and seed toolchain; reproducibility rule and evidence reports; closed error and warning code table; JSON Schema `themis-package-manifest.schema.json`, seed package records and `check-package.py`. | THEMIS-PKG-001 |
| 0.1.0 | 2 January 2027 | MINOR publication adding manifest record schema 1.1 and the derived package module table. Manifest schema 1.1 adds the optional sorted closed `modules` array of `{id, path}` entries: ID and path grammar, content-tree coverage, source-revision/body-hash binding, 1.0/1.1 compatibility (a schema 1.0 reader rejects 1.1 and a 1.0 manifest with `modules`; a 1.1 reader accepts both), and `PKG-ERR-MODULE-DUPLICATE`, `PKG-ERR-MODULE-MISSING` and `PKG-ERR-PACKAGE-MISSING`. Adds `themis.package_module_table.v1` with root/lock/profile fields, sorted module records (module ID, package, version, content hash, source kind, source locator, package-relative path, derived `resolved_path`), `table_hash` over the canonical projection excluding `table_hash` and `resolved_path`, and resolution over verified `local_path` and content-addressed store packages. Updates the JSON Schema, `check-package.py`, schema 1.1 seed package `example-module-package/`, seed table `example-module-evidence/module-table.json` and conformance IDs `PKG-MODULE-01` and `PKG-TABLE-01`; records the driver-wiring limit (module table consumption, module header checks, interface hashes and build-plan binding remain pending). Lock, MVS, provenance, reproducibility and yank records stay at schema 1.0. | THEMIS-PKG-001 |
| 0.1.1 | 2 January 2027 | PATCH (descriptive integration update; no record or schema change). Records that `themis-build --workspace` consumes `themis_pkg::module_table` for canonical package manifests after lock/MVS (`local_path` development and verified store entries), maps module IDs to resolved sources with `<package>:<path>` display, checks module header IDs (`MOD-ERR-ID-MISMATCH`), and emits `themis.build_plan.v2` with root manifest/content hashes, lock hash, `module_table_hash`, package records, module package/table bindings and extracted interface/import hashes; `themis.build_plan.v1` is unchanged for prototype-manifest and directory-scan workspaces. Updates section 10.5 driver integration, section 11.3 out-of-scope items, section 11.4 recorded limits and counts (`tests/packages` 66/66 including 10 driver cases; `tests/imports` 50/50 including 2 positive and 5 negative package cases), adds `PKG-BUILD-01`, and updates the artifact/schema version metadata. Real limits retained: no build-provenance binding of plan/table/interface/object digests, no package fields in TIR/object metadata or link-verifier checks, data-only packages omitted from plan `packages`, canonical schema 1.1 entries carry no interface pins, `themis-interface workspace` does not consume the table, the default build remains merged, no runtime loader, and `--separate` keeps its export subset. Manifest schema 1.0/1.1, the module table record and all other record schemas are unchanged; the 0.1.0 row is history. | THEMIS-PKG-001 |
| 0.2.0 | 2 January 2027 | MINOR publication adding the derived `themis.package_build_record.v1` sidecar. Defines the closed build record with `build_profile`, `build_mode` (`merged`/`separate`), `artifact_kind` (`executable`/`object`), entry/link order, root/lock/module-table/plan hashes, compiler/ABI/TIR identity, per-module package/table/interface/TIR/object bindings and executable/object hashes, plus `record_hash` over canonical bytes with `record_hash` removed. Canonical JCS bytes have no trailing newline and no checkout/store/output path; records, plans and artifacts are byte-identical across copied roots and repeated builds; a tampered or missing artifact fails consumer verification. Adds the `--emit-build-record <file>` CLI rules (workspace-only, canonical package workspace, artifact required, merged or separate, rejected for `--check`/prototype scans/single-file with exit 2, missing artifact exit 1), failure rules and limits (unsigned sidecar, not embedded in existing provenance, no later re-verification, toolchain/host bindings not separately bound, object artifact unit-tested only). Adds the JSON Schema record definition and mode/artifact shape rules, `example-module-evidence/build-record.json` seed, `check-package.py` build-record checks and probes, `PKG-RECORD-01`, the section 11 record text and count updates (packages 73/73 including 7 build-record cases; imports 50/50; 12 seed records and 67 probes). Manifest record schema 1.0/1.1 and the module table record are unchanged; lock, MVS, provenance, reproducibility and yank records remain schema 1.0. | THEMIS-PKG-001 |
| 0.2.1 | 2 January 2027 | PATCH: consumer-side build-record verification and TIR hash record correction. Adds section 11.6 `themis-pkg verify-build-record` with its command, recomputation steps (canonical record and closed shape, `record_hash`, root manifest/lock hashes, module table resolution and bindings, recomputed module graph/interfaces and build plan hash, per-module/merged TIR hashes, module object and artifact hashes, optional plan/TIR evidence files), `PKG-ERR-BUILD-RECORD` for missing/unreadable artifacts or graph/interface/TIR recomputation failure (`PKG-ERR-HASH-MISMATCH` for digest mismatches), `PKG-VERIFY-01`, and limits (no native rebuild, no toolchain/signing proof, current-frontend recomputation). Corrects the build-record schema to use a TIR hash record definition (TIR canonical form version 0.0.9 or 0.0.10, SHA-256) for `modules[].tir_hash` and `outputs.merged_tir_hash` instead of the JSON digest record, and updates the illustrative build-record seed to `0.0.10` TIR hashes and the check tool/probes. Updates section 11.5/12.3 limits and section 12.4 counts (packages 81/81 including 8 verifier cases; 59 `themis-pkg` crate tests; 12 seed records and 68 probes). Record members, manifest schema 1.0/1.1, module table v1 and build record v1 are unchanged; lock, MVS, provenance and reproducibility rules are unchanged. | THEMIS-PKG-001 |
