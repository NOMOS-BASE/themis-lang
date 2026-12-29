# DR-ARCH-D10 — TIR schema companion artifact publication and version bump

```text
Record ID: DR-ARCH-D10
Decision ID: D-10
Owning specification: THEMIS-ARCH-LANG-001 §7.1, §23.1
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the golden fixture matrix cannot distinguish an additive change from a semantic change, if a published canonical form has to be edited in place, or if a schema version bump can pass the publication procedure without re-baselining the recorded TIR hashes.
```

## Decision

Status change: OPEN -> DECIDED.

- The TIR schema is published as a versioned companion normative artifact under
  `spec/tir/`, owned by THEMIS-ARCH-LANG-001 §7.1. The publication procedure
  follows the house versioning rule of
  [THEMIS-VERSION-001 §5.1](../../spec/compatibility/versioning-policy.md).
- The artifact carries two independent version fields: `schema_version` for the
  schema surface and `canonical_form_version` for the canonical form and the
  hash input defined in [DR-ARCH-D01](DR-ARCH-D01.md).
- Bump rules are explicit:
  - an additive change (new optional field, new entity, new closed-set value that
    no previous valid TIR used) is a MINOR bump of `schema_version`;
  - a semantic change (meaning or guarantee of an existing field, rule or
    canonical byte) is a MAJOR-class change, recorded as a MINOR bump under the
    `0.y.z` house rule and resetting PATCH to zero;
  - `canonical_form_version` changes only with a canonical-form change and never
    silently with a `schema_version` bump.
- A published canonical form is **immutable**: a correction is a new version, not
  an in-place edit.
- Every publication carries golden fixtures — same-version round trip, cross-version
  round trip, hash stability and negative fixtures — plus a decision record for
  the publication or bump.
- A `schema_version` bump requires a TIR hash **re-baseline**: every fixture hash is
  recomputed and recorded under the new version tuple before the version is
  published; hashes from different version tuples are never compared.

The owning specification §7.1, the Index §3 row D-10 and the open decisions plan
row D-10 are updated in the same change record.

## Alternatives

- **A1 — Edit the published schema in place.** Trade-off: no version
  multiplication, but a published canonical form loses its identity and recorded
  hashes can no longer be reproduced. Rejected; the canonical form is immutable.
- **A2 — Derive `schema_version` from the package version or the language SemVer.**
  Trade-off: fewer version numbers, but a package release would move the TIR
  schema and invalidate recorded hashes, and a language release says nothing
  about schema compatibility. Rejected; the two version fields are independent.
- **A3 — One merged version field for schema and canonical form.** Trade-off: a
  simpler record, but an additive schema change would move the canonical form
  version and force a hash re-baseline for a compatible change. Rejected; the
  two fields move under different rules.
- **A4 — Ad hoc migration tests per change.** Trade-off: no fixture discipline,
  but the compatibility claim then rests on the author's assertion. Rejected;
  golden fixtures and a re-baseline check are part of every publication.
- **A5 — Treat hash stability as implicit.** Trade-off: nothing to maintain, but
  a schema bump could silently change recorded hashes. Rejected; the re-baseline
  check is mandatory.

## Test corpus

- Fixtures: the golden fixture matrix from the schema draft — one fixture per
  entity `TIR-01` to `TIR-16` per schema version; same-version round-trip
  fixtures; cross-version round-trip fixtures; hash-stability fixtures with the
  recorded version tuple and expected digest; negative fixtures (non-canonical
  ordering, duplicate keys, missing coverage markers, missing version fields,
  unsupported version).
- Conformance test IDs: `TIR-SCHEMA-01` (publication carries the two version
  fields and the golden fixture set), `TIR-SCHEMA-02` (a `schema_version` bump
  fails without a re-baselined hash table), `TIR-18` (canonical form check),
  `TIR-21` (version fields present and supported), `TIR-23` (version-bound hash
  record), `TIR-24` (claim and evidence reference resolution), with `TIR-HASH-01`
  and `TIR-HASH-02` from [DR-ARCH-D01](DR-ARCH-D01.md).
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the fixture and re-baseline suites run from the repository root
  once `spec/tir/` and the first TIR implementation exist.

## Agent task benchmark

`not_applicable`.

Reason: D-10 is a publication and version-bump procedure for a companion
specification artifact; it changes no source syntax, diagnostic or repair
surface. The evidence used instead is the golden fixture matrix, the cross-version
round-trip fixtures and the hash re-baseline check in Test corpus.

## Implementation cost

- Parser: none directly; the parser consumes the schema version recorded by the
  artifact.
- Compiler: no new pass; the compiler must reject a TIR whose version tuple is
  not supported, which the schema-aware validate operation already performs.
- Verifier: reads the schema and canonical form versions from the artifact and
  recomputes hashes against the recorded version tuple.
- Documentation: one companion artifact under `spec/tir/` with its own version
  fields, compatibility record and golden fixture set; one decision record per
  publication or bump.

## Correctness and safety analysis

Static analysis of the version rules plus a test observation on the fixture
matrix, stated with scope and assumptions.

- Scope: publication and version-bump procedure for the TIR schema artifact,
  its two version fields, immutability and the re-baseline rule. The canonical
  byte encoding and hash input are owned by [DR-ARCH-D01](DR-ARCH-D01.md).
- Observation: two independent version fields let an additive schema change keep
  the canonical form and its hashes stable; an immutable published canonical
  form keeps a recorded hash reproducible; a golden fixture matrix with a
  same-version, cross-version, hash-stability and negative row makes a compatible
  change distinguishable from a semantic one; a mandatory re-baseline catches a
  silent hash change at publication time rather than at claim time.
- Assumptions: the fixture matrix covers every entity of the schema version;
  the version tuple is recorded with every hash; the publication change record
  runs the documentation check.
- Failure mode controlled: a schema edited in place after publication, a hash
  moving silently across versions, an additive change misclassified as semantic
  (or the reverse), and a schema version derived from an unrelated release.

## Evidence link

- [Semantic Versioning 2.0.0](https://semver.org/) — version precedence syntax
  and the house rule applied inside `0.y.z`.
- [rustc JSON output format](https://doc.rust-lang.org/rustc/json.html) and the
  [Rust error codes index](https://doc.rust-lang.org/error_codes/) — a versioned
  schema with a stable registry and forward-tolerant consumers.
- [RFC 8949, Concise Binary Object Representation (CBOR)](https://www.rfc-editor.org/rfc/rfc8949)
  and [RFC 8785, JSON Canonicalization Scheme (JCS)](https://www.rfc-editor.org/rfc/rfc8785)
  — the canonical encoding and review projection that the artifact versions.
- [TIR schema draft](../design/tir-schema-draft.md) §6.2 and §6.3 — the companion
  artifact contents and the compatibility round-trip test used as input.
- [Versioning and compatibility policy](../../spec/compatibility/versioning-policy.md)
  §5.1 to §5.3 — the bump rules and the bump procedure.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is
blocked by D-10. The decision unblocks the TIR schema artifact publication and the
hash-stability check that [DR-ARCH-D01](DR-ARCH-D01.md) relies on; it depends on
the versioning convention already decided by [DR-IDX-D26](DR-IDX-D26.md).

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.
