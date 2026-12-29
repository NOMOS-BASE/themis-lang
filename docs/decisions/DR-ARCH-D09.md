# DR-ARCH-D09 — Versioned manifest, lock record, MVS resolver, immutable store and build provenance

```text
Record ID: DR-ARCH-D09
Decision ID: D-09
Owning specification: THEMIS-ARCH-LANG-001 §13, §23.1
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the conflict corpus cannot produce one identical lock record from two conforming resolver implementations, if a yanked version cannot stay available to an existing lock pin, if the two-builder rebuild is not bit-for-bit equal under the recorded provenance fields, or if the shared source-revision identifier diverges from the TIR provenance field of DR-ARCH-D01.
```

## Decision

Status change: OPEN -> DECIDED.

- A package carries a **versioned manifest** and a machine-maintained, committed
  **lock record**. Both records carry `schema_version`, which is separate from the
  package SemVer and moves under the house versioning rule.
- Every hash in the manifest and the lock record is the record
  `{canonicalization_version, hash_algorithm, digest}` shared with
  [DR-ARCH-D01](DR-ARCH-D01.md); a bare digest string is rejected.
- Dependency resolution is deterministic **minimal version selection (MVS)** over
  the complete requirement graph: the build list is the set of highest required
  versions that satisfy every requirement. The resolved build list is pinned in
  the lock record, the lock record is committed, and the resolver identity and
  version are recorded in it.
- Packages are stored in a **content-addressed immutable store** keyed by digest.
- A **yank** or retract hides a version from new resolutions without deleting the
  artifact; an existing lock pin stays valid and resolves with a warning.
- Every build carries a **SLSA-style build provenance record** with the builder
  identity, recipe version, toolchain identity including the exact pinned LLVM
  release, input and lock hashes, target profile and a reproducible flag, plus a
  **reserved versioned attestation field** for later signing and attestation.
- The source-revision field of the manifest and lock record is the **same
  identifier** as the `source_revision` of TIR provenance in
  [DR-ARCH-D01](DR-ARCH-D01.md).

The owning specification §13, the Index §3 row D-09 and the open decisions plan
row D-09 are updated in the same change record.

## Alternatives

- **A1 — One merged manifest that also pins exact versions and hashes.**
  Trade-off: one file, but a manifest is authored and a lock record is
  machine-generated, and merging them makes review and regeneration collide.
  Rejected; manifest and lock record are separate versioned records.
- **A2 — Bare digest strings with no version tuple.** Trade-off: a shorter
  record, but the hash cannot be recomputed after a canonicalization change and
  the algorithm is unknown. Rejected; hashes carry the shared versioned record.
- **A3 — Package SemVer doubles as the schema version.** Trade-off: one version
  per package, but a package release would move the record schema and an
  unrelated major release would break readers. Rejected; `schema_version` is
  separate.
- **A4 — Cargo-style maximal-version selection with unification and
  backtracking.** Trade-off: a familiar resolver, but the result depends on the
  resolver implementation and available versions at build time. Rejected in
  favour of MVS over the complete graph with a pinned build list.
- **A5 — Floating version ranges resolved only at build time.** Trade-off:
  always the newest compatible version, but two builds of the same source can
  resolve differently and a release build is not reproducible. Rejected.
- **A6 — Deletion or unpublish of a bad version.** Trade-off: removes a faulty
  artifact from sight, but breaks existing lock pins and removes the evidence a
  reproduced build needs. Rejected; yank hides from new resolutions only.
- **A7 — No provenance, or full signing and attestation in V1.** Trade-off: less
  work, but without provenance a build cannot be traced to its inputs and
  toolchain, while full attestation adds a signing trust chain before V1. The
  fields are recorded now and the attestation field is reserved.

## Test corpus

- Fixtures: a manifest and lock record pair at `schema_version` 0.1; a conflict
  corpus where two conforming resolver implementations must produce one identical
  lock record; a yank fixture (new resolution skips the yanked version, an existing
  lock pin resolves with a warning, the artifact remains in the store); a
  content-addressed store fixture keyed by digest; a double-build reproducibility
  fixture with a fixed epoch value and stable ordering; a provenance fixture with
  the pinned LLVM release and the shared source-revision identifier; a negative
  fixture with a bare digest string and a merged manifest.
- Conformance test IDs: `PKG-MANIFEST-01` (manifest and lock record carry
  `schema_version` separate from package SemVer), `PKG-LOCK-01` (lock record pins
  the resolved build list, resolver identity and version, and the versioned hash
  records), `PKG-MVS-01` (MVS over the complete requirement graph yields one
  stable build list), `PKG-STORE-01` (content-addressed immutable store keyed by
  digest), `PKG-YANK-01` (yank hides from new resolutions, existing pin stays
  valid with a warning, artifact not deleted), `PKG-PROV-01` (provenance records
  builder, recipe version, toolchain identity including the LLVM pin, input and
  lock hashes, target and reproducible flag, plus the reserved attestation field),
  `CMP-PROV-01` (provenance records seed identity, minimum seed version and the
  exact LLVM pin), `TIR-HASH-01` (shared versioned hash record), and one shared
  source-revision fixture with [DR-ARCH-D01](DR-ARCH-D01.md).
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the resolver, store, yank and double-build suites run from the
  repository root once the package tool exists.

## Agent task benchmark

`not_applicable`.

Reason: D-09 fixes the manifest, lock record, resolver policy, store, yank and
build provenance fields. It adds no source syntax, compiler diagnostic or repair
loop of its own; package authoring is governed by the package surface and the
source-facing benchmark corpus of the language decisions. The evidence used
instead is the conflict corpus, the yank and double-build fixtures and the
provenance records in Test corpus.

## Implementation cost

- Parser: none directly; the parser reads the source revision and the package
  identity the manifest records.
- Compiler: the build writes the provenance record, resolves the pinned build
  list and hashes inputs and lock records with the shared versioned hash record.
- Verifier: consumes the manifest and lock record as input hashes for the claim
  and evidence binding and rejects a bare digest or a mismatched schema version.
- Documentation: one versioned schema companion for the manifest and the lock
  record, the provenance field set and the shared source-revision identifier.

## Correctness and safety analysis

Static analysis of the resolver and store rules plus a test observation on the
double-build fixture, stated with scope and assumptions.

- Scope: behavior of the manifest, lock record, resolver, immutable store, yank
  and build provenance. Package semantics and the package surface belong to the
  Language Design Specification; the canonical encoding and hash record are
  shared with [DR-ARCH-D01](DR-ARCH-D01.md).
- Observation: MVS over the complete requirement graph produces a deterministic
  build list independent of release order; pinning the resolved list in the lock
  record makes a release build reproducible from the committed lock; a
  content-addressed immutable store lets a yanked artifact remain resolvable for
  an existing pin; the provenance record names the inputs, toolchain and target
  of every build; the reserved attestation field adds signing later without a
  record change.
- Assumptions: the resolver reads the complete requirement graph; the store is
  keyed by digest and never overwrites an entry; the double-build fixture runs on
  a clean machine with the pinned toolchain; the source-revision identifier is
  produced identically by the TIR and package paths.
- Failure mode controlled: two builds of the same source resolving differently,
  a deleted artifact breaking a recorded lock pin, an unrecorded or floating
  toolchain, a bare digest compared across canonicalization versions, and two
  incompatible source-revision formats in the TIR and package records.

## Evidence link

- [Go Modules Reference: MVS, go.sum, retract](https://go.dev/ref/mod) — minimal
  version selection, the deterministic build list and retraction.
- [The Cargo Book: Cargo.toml vs Cargo.lock](https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html),
  [Dependency Resolution](https://doc.rust-lang.org/cargo/reference/resolver.html)
  and [cargo-yank](https://doc.rust-lang.org/cargo/commands/cargo-yank.html) —
  the lock record, the maximal resolver alternative and yank without deletion.
- [Nix Reference Manual: Store Path](https://nix.dev/manual/nix/latest/store/store-path)
  — content-addressed immutable store and digest identity.
- [SLSA v1.2 build provenance](https://slsa.dev/spec/v1.2/build-provenance) and
  [SLSA v1.0 security levels](https://slsa.dev/spec/v1.0/levels) — provenance
  fields and the build track levels.
- [Reproducible Builds: definitions](https://reproducible-builds.org/docs/definition/)
  and [SOURCE_DATE_EPOCH](https://reproducible-builds.org/docs/source-date-epoch/) —
  the reproducibility condition and the fixed epoch input.
- [Semantic Versioning 2.0.0](https://semver.org/) — package SemVer precedence
  separate from the record schema version.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is
blocked by D-09. The decision unblocks the manifest and lock record schema, the
reproducible build check and the shared source-revision identifier used by
[DR-ARCH-D01](DR-ARCH-D01.md).

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.
