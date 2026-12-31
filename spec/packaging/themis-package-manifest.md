# Themis Package Manifest, Lock Record, Store and Build Provenance Companion Artifact, version 0.0.1

## Companion artifact: on-disk manifest and lock record, deterministic MVS resolver, content-addressed store, SLSA-style build provenance and reproducible build rules

**Document ID:** THEMIS-PKG-001  
**Version:** 0.0.1  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §13; §23.1  
**Date:** 31 December 2026  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 §13](../architecture/themis-architecture-spec.md))  
**Decision records:** [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md), [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md), [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md), [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)  
**Schema file:** [`spec/packaging/themis-package-manifest.schema.json`](themis-package-manifest.schema.json)  
**Record kinds:** `themis.package_manifest.v1`, `themis.package_lock.v1`, `themis.package_provenance.v1`, `themis.reproducibility_report.v1`, `themis.resolver_determinism_report.v1`, `themis.package_yank.v1`, `themis.package_yank_index.v1`  
**Seed example package:** [`example-package/themis.manifest.json`](example-package/themis.manifest.json), [`example-package/themis.lock.json`](example-package/themis.lock.json), [`example-package/themis.provenance.json`](example-package/themis.provenance.json)  
**Seed evidence records:** [`example-evidence/yanks.json`](example-evidence/yanks.json), [`example-evidence/demo-lib.manifest.json`](example-evidence/demo-lib.manifest.json), [`example-evidence/resolver-input.json`](example-evidence/resolver-input.json), [`example-evidence/reproducibility-report.json`](example-evidence/reproducibility-report.json), [`example-evidence/resolver-determinism-report.json`](example-evidence/resolver-determinism-report.json)  
**Check tool:** [`spec/packaging/check-package.py`](check-package.py)

## 0. Authority and scope

This document is the versioned normative companion artifact required by WP-20 of the [build plan](../../docs/plan/build-plan.md) ("Packages, manifest, lock record and reproducible builds") and by GATE-05 and GATE-11 of the same plan. It publishes the concrete on-disk record formats that [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md) (D-09) fixes: a versioned package manifest, a committed machine-maintained lock record, deterministic minimal version selection (MVS), a content-addressed immutable store, yank handling, a SLSA-style build provenance record and the reproducible build rule. It implements [THEMIS-ARCH-LANG-001 §13](../architecture/themis-architecture-spec.md) and reuses the versioned hash record of [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) (D-01), the canonical JSON profile of [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) (D-19) and the pinned toolchain of [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) (D-11).

The owning specifications remain the single normative definition of the package and dependency architecture ([THEMIS-ARCH-LANG-001 §13](../architecture/themis-architecture-spec.md)), the system components and compiler pipeline ([THEMIS-ARCH-LANG-001 §6](../architecture/themis-architecture-spec.md)), the TIR model, the canonical serialization and the shared source-revision identifier ([THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md)), and the native build provenance record of a native artifact ([THEMIS-ABI-001 §6](../abi/themis-abi-arm64.md)). If this artifact and an owning specification differ, the owning specification wins.

Authority boundaries:

- [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md) owns the separate authored manifest and machine-maintained committed lock record, the `schema_version` field separate from package SemVer, the deterministic MVS policy with a committed resolved build list and recorded resolver identity and version, the content-addressed immutable store, yank without deletion, the SLSA-style provenance field set with a reserved attestation field, and the rule that the manifest and lock `source_revision` is the same identifier as the TIR `source_revision`.
- [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) owns the hash record `{canonicalization_version, hash_algorithm, digest}` with SHA-256 as default and BLAKE3 as allowed alternative, and the rule that a bare digest string is rejected. Every hash in every record of this artifact is that record.
- [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) owns the exact `major.minor.patch` pin of the LLVM toolchain, the seed compiler identity and minimum version, and the rule that a floating latest toolchain is not permitted.
- [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) owns the canonical JSON profile `jcs-rfc8785-1` reused for hash inputs and for the committed lock file bytes.
- [THEMIS-ABI-001 §6](../abi/themis-abi-arm64.md) owns `themis.build_provenance.v1` of a native artifact (embedded in the object file). Section 8 of this artifact defines the package-level provenance record `themis.package_provenance.v1` that names the pinned toolchain values of that profile and adds the package build recipe, input artifacts, lock hash and reproducibility fields. The two records are linked by the shared `lock` hash pair and `source_revision`; neither redefines the other.
- [THEMIS-TIR-SCHEMA-001 §3.3](../tir/themis-tir-schema.md) owns the `source_revision` identifier carried by TIR. This artifact consumes the same identifier in the manifest, the lock record and the package provenance record and does not define a second format.

Scope limits of version 0.0.1 are stated in section 10.3.

## 1. On-disk artifacts and the format decision

This section records the on-disk name and encoding decision left open by the WP-20 card ("po decides the on-disk name and format"). The decision is normative for artifact version 0.0.1 and a change is a schema-version change under section 10.2.

| Artifact | On-disk file name | Authored or machine-generated | Encoding |
|---|---|---|---|
| Package manifest | `themis.manifest.json` | Authored and reviewed in a change | UTF-8 JSON, ASCII-only text, closed record `themis.package_manifest.v1` |
| Lock record | `themis.lock.json` | Machine-generated by the resolver, committed to version control | UTF-8 JSON, ASCII-only text, canonical bytes of `themis.package_lock.v1` |
| Build provenance | `themis.provenance.json` | Machine-generated per build, not committed for a source-only package | UTF-8 JSON, ASCII-only text, closed record `themis.package_provenance.v1` |
| Yank index | `<store-root>/yanks.json` | Machine-maintained by the store | UTF-8 JSON, ASCII-only text, closed record `themis.package_yank_index.v1` |
| Reproducibility report | `reproducibility-report.json` | Machine-generated build evidence | UTF-8 JSON, ASCII-only text, closed record `themis.reproducibility_report.v1` |
| Resolver determinism report | `resolver-determinism-report.json` | Machine-generated resolver evidence | UTF-8 JSON, ASCII-only text, closed record `themis.resolver_determinism_report.v1` |

Decision and rationale:

- **Both records are JSON, not TOML.** The manifest is `themis.manifest.json` and the lock is `themis.lock.json`. Every hash in this artifact is computed over canonical JSON under `jcs-rfc8785-1` (D-19), the same profile the published ABI and preservation record schemas already consume. A TOML manifest would add a second parser and a second canonical byte form with no canonicalization defined by the house; JSON removes that divergence. The `.json` extension is self-describing so that tooling and review dispatch on the encoding without guessing.
- **The two files stay separate.** The manifest is authored and reviewed; the lock record is machine-generated, regenerated by the resolver, and committed so that a release build reads the committed lock (D-09 alternative A1 rejected). A single merged file would make review and regeneration collide.
- **ASCII and closed-world.** Every tracked record is ASCII-only English text (the repository rule for all tracked text). Each record object is closed: an unknown member is rejected (section 10.1).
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

### 2.4 Record hash rules

- **Manifest body hash.** `manifest_hash` is the digest record over the JCS canonical UTF-8 bytes (RFC 8785, D-19) of the manifest record with its top-level `provenance` member removed (section 3). Removing the member before canonicalization is the same exclusion rule the preservation manifest hash uses. The member is removed, never zeroed.
- **Lock hash.** `lock_hash` is the digest record over the JCS canonical UTF-8 bytes of the whole lock record (section 4).
- **Provenance hash.** `provenance_hash` is the digest record over the JCS canonical UTF-8 bytes of the whole provenance record (section 8).
- **Requirement graph hash.** `requirement_graph_hash` is the digest record over the JCS canonical UTF-8 bytes of the resolver input record of section 5.5.

`spec/packaging/check-package.py` recomputes the content hash of the seed package, the manifest body hash, the lock hash, the provenance hash and the requirement graph hash, and rejects a mismatch.

## 3. Package manifest record (`themis.package_manifest.v1`)

The manifest is the authored, reviewed record `themis.package_manifest.v1`, on disk as `themis.manifest.json` (section 1).

### 3.1 Manifest fields

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | Always `"1.0"` for this schema family. Separate from package SemVer; it versions the record shape (D-09). |
| `record_kind` | string | `"package_manifest"`. |
| `name` | string | Stable package identity; `^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*$`; ASCII, lowercase, unique in one source tree. |
| `version` | string | Package SemVer `major.minor.patch`, pattern `^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$`. Schema 1.0 admits the numeric triple only; pre-release and build-metadata forms are outside record schema 1.0. It never doubles as the record schema version. |
| `source_revision` | string | Non-empty; the same identifier as the TIR `source_revision` of [THEMIS-TIR-SCHEMA-001 §3.3](../tir/themis-tir-schema.md) (D-01, D-09). One revision string names the same source state in the manifest, the lock record and the TIR hash input. |
| `content_hash` | object | Digest record of the package content tree by section 2.3. |
| `dependencies` | array | Zero or more dependency entries per section 3.2, sorted in strict ascending bytewise order of `name`; no duplicate `name`. |
| `targets` | array | Non-empty; target entries per section 3.3, sorted in strict ascending bytewise order of `triple`; no duplicate `triple`. |
| `capability_requirements` | array | Zero or more capability identifiers (strings matching `^[a-z][a-z0-9_.]*$`), sorted in strict ascending bytewise order, no duplicates. The capability boundary declared for the package ([THEMIS-ARCH-LANG-001 §13](../architecture/themis-architecture-spec.md)); an empty list declares no boundary capability. |
| `license` | string | Non-empty SPDX license expression, for example `Apache-2.0`. |
| `policy_metadata` | object or null | `{publish_allowed: boolean, policy_ref: string or null}` where `policy_ref` is a non-empty identifier when present. Null when the package carries no policy metadata. |
| `provenance` | object or null | Digest record (`provenance_hash`) of the build provenance record of section 8 that produced this package; `null` for an authored source manifest before a build. Excluded from the manifest body hash of section 2.4, so the manifest and its provenance record do not form a hash cycle. |

Closed rules:

- A field outside the table is rejected.
- A manifest whose `schema_version` is not `"1.0"` is rejected by a schema 1.0 reader; a reader MUST NOT silently upgrade a record.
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

### 3.4 Manifest example

The seed package [`example-package/themis.manifest.json`](example-package/themis.manifest.json) is a valid manifest record at schema version `1.0` for the package `demo_app` version `0.1.0` with one dependency (`demo_lib`, exact pin, `store` source), one `arm64-apple-macosx14.0.0` target and one declared capability requirement. `check-package.py` validates it and recomputes its content hash. The companion seed records live under `example-evidence/` (section 10.4) and are validated by the same check tool.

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

### 7.3 Immutability and integrity rules

1. **Write once.** Creating an entry with a path that already exists MUST NOT overwrite it; a differing payload for an existing path is `PKG-ERR-STORE-IMMUTABLE`, and an identical payload is a no-op.
2. **Verify on read.** A reader recomputes the content hash of `content/` (section 2.3) and the manifest body hash (section 2.4) and compares them with the entry path digest and the recorded `content_hash`; a mismatch is a hard error `PKG-ERR-HASH-MISMATCH` and the entry is not used.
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
4. The pinned values in force for artifact version 0.0.1 are the values recorded in [THEMIS-ABI-001 §6.2](../abi/themis-abi-arm64.md): LLVM/clang `21.0.0` (`clang-2100.5.3.3`), seed `rustc 1.101.0 (4fe83d837 2026-12-22)` with minimum `1.101.0`, target `arm64-apple-macosx14.0.0`, host OS `27.3.1 (26C91)`, architecture `arm64`. The seed package's provenance record uses these values as a shape demonstration, not as a claim that such a build occurred.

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

The evidence artifacts WP-20 requires at exit are, and remain, the manifest and lock record schema path [`spec/packaging/themis-package-manifest.schema.json`](themis-package-manifest.schema.json), a reproducibility report (`themis.reproducibility_report.v1`) and a resolver determinism report (`themis.resolver_determinism_report.v1`). This publication fixes the record formats and provides shape-demonstration seed records; the suite-produced reports attach when the package tool exists (section 10.4).

## 10. Error codes, conformance IDs and version rules

### 10.1 Closed error and warning codes

| Code | Class | Condition |
|---|---|---|
| `PKG-ERR-SCHEMA` | error | Record violates the schema, has an unknown member, an unsupported `schema_version`, a non-canonical lock file, or a file not named and encoded by section 1. |
| `PKG-ERR-BARE-DIGEST` | error | A bare digest string appears where a digest record is required. |
| `PKG-ERR-HASH-MISMATCH` | error | A recomputed digest (`content_hash`, manifest body hash, lock hash, artifact digest) differs from the recorded value or from the store path key; hard build error. |
| `PKG-ERR-MVS-CONFLICT` | error | No version satisfies every requirement of the complete graph. |
| `PKG-ERR-AMBIGUOUS-SOURCE` | error | Two sources offer the same `name` and `version` with different `content_hash`. |
| `PKG-ERR-UNPINNED-DEP` | error | A release build has a dependency absent from the lock pins, a lock with `build_profile` not `release`, or a pin missing its exact version or content hash. |
| `PKG-ERR-MUTABLE-DEP` | error | A release build has a dependency whose `source.kind` is `local_path`. |
| `PKG-ERR-LOCK-STALE` | error | `root.manifest_hash` differs from the current manifest body hash. |
| `PKG-ERR-YANKED-EXACT` | error | A new resolution names a yanked version by exact requirement. |
| `PKG-ERR-STORE-IMMUTABLE` | error | An attempt to overwrite an existing store entry with a different payload. |
| `PKG-ERR-UNPINNED-TOOLCHAIN` | error | The provenance record lacks an exact `major.minor.patch` LLVM pin, or the seed identity or minimum version is missing. |
| `PKG-ERR-PATH-ABSOLUTE` | error | A path in a hash input is absolute, contains `..`, or is not ASCII `/`-separated repository-relative. |
| `PKG-WARN-YANKED-PIN` | warning | An existing lock pin names a yanked version; the pin resolves from the content-addressed store and the build proceeds. |

### 10.2 Bump rules

- Adding, removing or changing a member of any record kind, or changing the on-disk file names or the canonical encoding, bumps the schema version of the family; the family is closed-world, so an optional additive member is not exempt.
- Changing the package content hash rule, a hash input formula or the `canonicalization_version` bumps the schema version and the `canonicalization_version` when the canonical JSON profile changes.
- Changing the resolver policy, the tie-break rule or the MVS selection rule bumps the schema version and the resolver `version`; a lock record records the resolver that produced it.
- Adding a source kind or a requirement form is a MINOR schema change under the house versioning rule.
- The record `schema_version` moves separately from every package SemVer: a package release never changes the record schema and a record schema change never renames a package version.

### 10.3 Out of scope for artifact version 0.0.1

- A remote package registry or any network resolution; V1 resolves local packages only (build plan non-goals).
- The package tool implementation (resolver binary, store writer, builder); the repository has no package tool at this revision, and this artifact fixes the record formats it must produce.
- Concrete suite-produced reproducibility and resolver determinism reports; the seed records in `example-package/` demonstrate shape and are hash-checked, not claims that the package tool ran.
- Signing, attestation chains and a trust root; the `attestation` field is reserved and `null` in schema 1.0.
- Pre-release and build-metadata SemVer forms in package versions; schema 1.0 admits the numeric `major.minor.patch` triple only.
- The native artifact provenance `themis.build_provenance.v1` and module metadata, owned by [THEMIS-ABI-001 §6, §7](../abi/themis-abi-arm64.md).
- `themis.transform_record.v1`, preservation contracts and TCB manifests, owned by [THEMIS-ABI-001 §7.3](../abi/themis-abi-arm64.md) and [THEMIS-PRES-001](../preservation/themis-preservation-and-tcb.md).

### 10.4 Recorded limitations of this publication

- The repository has no package tool, resolver implementation, content store instance or builder at this revision; this publication fixes the record formats and ships a validating check tool with seed records. The conflict corpus, yank fixture, store fixture, double-build fixture and provenance fixture of [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md) run from the repository root when the package tool exists.
- The seed package `example-package/` and the seed evidence records `example-evidence/` are a shape demonstration at schema version `1.0`; their `source_revision` and digests are illustrative values computed by `check-package.py` over the seed files, not evidence about a real source revision.
- The `yanks.json` seed demonstrates the yank index record; it does not claim that any real package version is yanked.
- The pinned toolchain values in the seed provenance record repeat the values fixed by [THEMIS-ABI-001 §6.2](../abi/themis-abi-arm64.md) as a shape demonstration.

### 10.5 Conformance test IDs

This artifact owns these package conformance test IDs (the `PKG-*` IDs named in [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md) and additions consistent with it):

| ID | Checks |
|---|---|
| `PKG-MANIFEST-01` | Manifest and lock record carry `schema_version` separate from package SemVer; a schema 1.0 reader rejects an unknown field, another `schema_version` and a bare digest. |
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

`CMP-PROV-01` and `TIR-HASH-01` are owned by [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) and [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md); they are reused here, not redefined. The suite evidence for these IDs attaches when the package tool exists; `spec/packaging/check-package.py` is the shape and hash check of this publication.

## 11. Version fields, revision history and record kinds

### 11.1 Version fields of this artifact

| Field | Value |
|---|---|
| Document ID | `THEMIS-PKG-001` |
| Artifact version | `0.0.1` |
| Record schema version of the family | `1.0` |
| Canonical JSON profile consumed | `jcs-rfc8785-1` (D-19) |
| Hash algorithms | `sha-256` (default), `blake3` (allowed) (D-01) |
| TIR schema consumed | `0.0.7` |
| ABI profile consumed | `0.0.1` |
| Decision records implemented | DR-ARCH-D09 (D-09), DR-ARCH-D01 (D-01), DR-ARCH-D11 (D-11), DR-TRL-D19 (D-19) |

### 11.2 Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication of THEMIS-PKG-001: on-disk manifest `themis.manifest.json` and lock record `themis.lock.json` in ASCII canonical JSON; record kinds `themis.package_manifest.v1`, `themis.package_lock.v1`, `themis.package_provenance.v1`, `themis.reproducibility_report.v1`, `themis.resolver_determinism_report.v1`, `themis.package_yank.v1` and `themis.package_yank_index.v1`; digest record and package content hash rule; dependency requirement grammar and source kinds; deterministic MVS resolver with resolver identity, version, policy and tie-break; yank rules; content-addressed immutable store layout; SLSA-style package build provenance with the pinned LLVM and seed toolchain; reproducibility rule and evidence reports; closed error and warning code table; JSON Schema `themis-package-manifest.schema.json`, seed package records and `check-package.py`. | THEMIS-PKG-001 |
