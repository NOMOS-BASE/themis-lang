# Themis Lang Versioning and Compatibility Policy

**Document ID:** THEMIS-VERSION-001
**Version:** 0.10.0
**Status:** Normative compatibility and release policy
**Date:** 29 December 2026
**Authority:** Versioning and release policy for all Themis Lang artifacts

## 0. Purpose and authority

This document defines the version number format, the version bump rules, the release tagging and changelog conventions, the compatibility records, the deprecation rules and the approval gate for every versioned Themis Lang artifact.

This document does not redefine the authority of the Documentation Index, the Language Design Specification, the Architecture Specification, the Assurance Specification or the Translation Specification. Those authorities are stated in their own documents and mapped in [THEMIS-INDEX-001 §1; §5]. This document refers to those documents by Document ID and does not restate their domains.

The normative terms MUST, MUST NOT, SHOULD, SHOULD NOT and MAY have the meanings defined in [THEMIS-LANG-LDS-001 §0.1]. This document is written in English and follows Google developer documentation style where that style does not conflict with the normative terms.

This document does not change the status or the value of any decision recorded in [THEMIS-INDEX-001 §3]. In this version, the version of every document in the release set is `0.10.0`. The decision D-26 (version-bump and compatibility-record convention) is DECIDED and recorded as DR-IDX-D26 in [THEMIS-INDEX-001 §3]; the decision D-18 (machine-readable format and storage location of decision records) is DECIDED and recorded as DR-IDX-D18. The language decisions L-05 (exact punctuation allowlist) and O-01 (complete source grammar) are DECIDED by record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md) in [THEMIS-INDEX-001 §3] and [THEMIS-LANG-LDS-001 §18], and the V1 grammar artifact is published under `spec/grammar/`. The language decisions O-02 (canonical identifier naming policy) and O-03 (text literal escape form) are DECIDED by records [DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md) and [DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md) and refined in the grammar artifact version 0.0.23.

## 1. Normative terms

The uppercase keywords in this document are defined by [THEMIS-LANG-LDS-001 §0.1] and follow the usage of RFC 2119 and RFC 8174. Only the uppercase forms carry the normative meaning; the lowercase forms carry their ordinary English meaning.

- **MUST / MUST NOT:** mandatory requirement; a deviation is a defect in the artifact or in the release.
- **SHOULD / SHOULD NOT:** recommended requirement; a deviation requires a recorded rationale in the change record or the decision record.
- **MAY:** optional behavior; it does not create a requirement.
- **Version:** a Semantic Versioning string `X.Y.Z` assigned to a versioned artifact.
- **MAJOR:** the `X` component of `X.Y.Z`. It identifies the compatibility era of the artifact. A change to MAJOR signals a compatibility break under Semantic Versioning.
- **MINOR:** the `Y` component of `X.Y.Z`. It identifies a feature level within the compatibility era. Under this policy, while `X` is `0`, MINOR also identifies an incompatible change.
- **PATCH:** the `Z` component of `X.Y.Z`. It identifies a fix or a compatible maintenance change.
- **Release set:** the set of specification documents that share one version, as defined in [THEMIS-INDEX-001 §1].
- **Compatibility record:** the recorded statement of what a version changes and whether a change is compatible with the prior version.

## 2. Semantic Versioning 2.0.0 adoption

Themis Lang adopts Semantic Versioning 2.0.0 as defined at <https://semver.org/>. SemVer 2.0.0 defines a version as three non-negative integer components joined by periods, with an optional pre-release identifier and optional build metadata:

`MAJOR.MINOR.PATCH`

The three components MUST be interpreted as follows:

- **MAJOR** (`X`) identifies the compatibility era. After 1.0.0, a change that breaks the declared public surface increments MAJOR and resets MINOR and PATCH to zero.
- **MINOR** (`Y`) identifies a feature level inside a compatibility era. After 1.0.0, a backward-compatible addition increments MINOR and resets PATCH to zero.
- **PATCH** (`Z`) identifies a backward-compatible fix. It increments for a change that adds no new public surface and does not alter existing behavior that the public surface guarantees.

A version string MUST be valid under the SemVer 2.0.0 grammar. Pre-release identifiers and build metadata MAY be used only as permitted by SemVer 2.0.0 and by §5. TIR schema versions and canonical form versions carried in TIR hashes are governed by [THEMIS-ARCH-LANG-001 §7.2] and follow the same `X.Y.Z` form.

For Themis Lang, the public surface of an artifact is the set of interfaces that the artifact declares for other artifacts or for users. Examples are the grammar accepted by the parser, the language semantics, the TIR schema, the canonical serialization and hash input, the VM bytecode format, the ABI, the package manifest and lock record schema, the TCTL terminology registry and the documented standard-library interface.

## 3. Scope and starting version

Every versioned artifact listed in §4 starts at version `0.0.1`.

No version of any Themis Lang artifact may have a MAJOR component greater than zero before the project owner approves version `1.0.0`. A version with MAJOR greater than zero, including a pre-release form such as `1.0.0-rc.1`, MUST NOT be assigned, tagged, documented or published before that approval. The approval MUST be a project owner decision recorded in `GOVERNANCE.md`. All versions remain below `1.0.0` until that decision exists.

The starting version `0.0.1` is the same for all six specification documents in the release set, as recorded in [THEMIS-INDEX-001 §1] and in `CHANGELOG.md`. The reset to `0.0.1` is the baseline for this policy. The starting version is a project decision; Semantic Versioning 2.0.0 does not require any particular initial value inside `0.y.z`.

The version of a specification document is recorded in the `Version` field of its header and in its revision-history table (§7). The version of an artifact that is not a specification document is recorded in the artifact itself or in the release record named in §4.

## 4. Versioned artifacts

The following artifacts are versioned. The `Source of truth` column names where the authoritative version of each artifact is recorded. Where a format or schema is OPEN, the versioning rule in this table applies when the artifact is defined.

| Artifact | Versioned? | Source of truth | Notes |
|---|---|---|---|
| Specification set (release set) | Yes | [THEMIS-INDEX-001 §1]; release tag `v<version>` | Single shared version for the six specification documents; an annotated tag marks the release baseline (§6). |
| Each specification document | Yes | `Version` field in the document header; revision-history table in the document | The version of a document in a released specification set MUST equal the release-set version. |
| Language implementation (compiler and runtime) | Yes | Release record of the implementation; `CHANGELOG.md` | No implementation exists in the `0.0.1` documentation baseline. |
| V1 grammar artifact | Yes | Artifact header under `spec/grammar/`, required by [THEMIS-LANG-LDS-001 §3.4] | The grammar artifact MUST declare the language-version compatibility it covers. Published as `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001, version 0.0.36); DR-LDS-O01 records the closure of L-05 and O-01, and DR-LDS-O02 and DR-LDS-O03 record the identifier naming policy and string literal escape form. |
| TIR schema companion artifact | Yes | `spec/tir/` artifact; schema version and canonical form version carried in TIR per [THEMIS-ARCH-LANG-001 §7.1; §7.2] | TIR schema changes require versioning and compatibility tests; the publication and bump procedure is decided by D-10 (record DR-ARCH-D10), and the artifact is published under `spec/tir/` as THEMIS-TIR-SCHEMA-001 (schema version 0.0.5). |
| Diagnostics schema and code registry | Yes | `spec/diagnostics/` artifact (`themis-diagnostics-registry.md` and `registry.json`); schema version carried in every diagnostic per [THEMIS-LANG-LDS-001 §13] | Published under `spec/diagnostics/` as THEMIS-DIAG-REG-001 (version 0.0.2, diagnostics `schema_version` 1.1, `registry_version` 0.0.2, 60 codes across six categories); the code set is additive-only within schema `1.x`; DR-LDS-D12. |
| Themis VM bytecode format | Yes | [THEMIS-ARCH-LANG-001 §8.2] | Published under `spec/bytecode/` as `spec/bytecode/themis-bytecode.md` (THEMIS-BYTECODE-001, version 0.0.1, format version 0.0.1, schema version 0.0.1); a bytecode module MUST record the bytecode format version that it requires. |
| ABI (calling convention and binary interface) | Yes | [THEMIS-ARCH-LANG-001 §6.1; §18] and the implementation release record | The host language and bootstrap are decided by D-11 (record DR-ARCH-D11); the ABI profile is not yet published (WP-11); a release record MUST name the ABI version it implements. |
| Package manifest and lock record format | Yes | [THEMIS-ARCH-LANG-001 §13] | The on-disk schema is decided by D-09 (record DR-ARCH-D09); the artifact is not yet published (WP-20); when published, the schema MUST be versioned and a manifest MUST declare its schema version. |
| TCTL terminology registry | Yes | Registry file; version field required by [THEMIS-TRANSLATION-SPEC-001 §8.2] | Path `spec/tctl/terminology-registry.json`, owner THEMIS-TRANSLATION-SPEC-001 §8.2/§15, and the `schema_version` bump rule are fixed by D-20 (record DR-TRL-D20): additions, errata and editorial clarification are PATCH; meaning change, deprecation and removal are MINOR under §5.1; the registry carries a changelog and `deprecated_since`. |
| Compiler toolchain and pinned build inputs | Yes | Build provenance recorded per [THEMIS-ARCH-LANG-001 §6.1; §13] | The host language, bootstrap strategy and pinned LLVM version are decided by D-11 (record DR-ARCH-D11) and MUST be recorded for every artifact. |
| V1 standard library | Yes | Implementation release record; delivery scope per [THEMIS-ARCH-LANG-001 §14] | Cluster delivery scope for V1 is decided by D-13 (record DR-ARCH-D13). |

Other artifacts that carry a version field are versioned under the same rules when they declare a public surface to other artifacts.

## 5. Bump rules

Semantic Versioning 2.0.0 does not define a bump rule inside `0.y.z`; it states that anything MAY change in `0.y.z`. The rules in §5.1 and §5.2 are therefore a project house rule, not a requirement of Semantic Versioning 2.0.0.

### 5.1 House rule while the version is below 1.0.0

For any version `0.y.z`:

- An incompatible change increments MINOR and resets PATCH to zero: `0.y.z` becomes `0.(y+1).0`.
- A compatible change increments PATCH: `0.y.z` becomes `0.y.(z+1)`. A compatible change is a correction, a clarification, an editorial fix or a backward-compatible addition that does not remove or alter a declared public surface.
- A version MUST NOT increment MINOR without a recorded incompatible change or a release-set milestone recorded in the change record.
- The MAJOR component MUST remain `0`; the gate in §3 and §9 applies.

An incompatible change includes any of the following in the public surface of an artifact:

- Removing or renaming a grammar construct, a token, a semantic rule, a TIR field, a schema element, an ABI entry or an interface that the previous version declared.
- Changing the meaning or the guarantee of an existing construct, type rule, effect rule, ownership rule, assurance status or diagnostic.
- Changing the TIR canonical serialization, the TIR hash input or the TCTL finding schema in a way that invalidates a recorded hash or a recorded claim.
- Adding a mandatory rule that rejects an input or a program that the previous version accepted.

### 5.2 Bump rules at and after 1.0.0

When version `1.0.0` exists after project owner approval, the standard Semantic Versioning 2.0.0 rules apply:

- An incompatible change increments MAJOR and resets MINOR and PATCH to zero.
- A backward-compatible feature increments MINOR and resets PATCH to zero.
- A backward-compatible fix increments PATCH.
- A change MUST NOT increment more than one component unless it changes that component under these rules.

No bump rule in this section authorizes version `1.0.0`. A change that would justify a MAJOR increment under these rules while the current version is `0.y.z` increments MINOR under §5.1 and does not create a `1.0.0` version.

### 5.3 Bump procedure

A version bump MUST follow these steps:

1. Identify the affected artifacts in the §4 table and the owning specification of each one.
2. Classify the change as incompatible or compatible under §5.1, or as MAJOR, MINOR or PATCH under §5.2.
3. Compute the next version with one rule only. Do not combine a MINOR and a PATCH increment in one step.
4. Update the `Version` field in the header of every changed specification, add a row to each revision-history table (§7), add an entry to `CHANGELOG.md` (§7) and update the compatibility record (§8).
5. Update every affected cross-reference and every affected entry in the decision register of [THEMIS-INDEX-001 §3] as required by [THEMIS-INDEX-001 §6].
6. Record a decision record when the change modifies or resolves an OPEN decision. The decision record MUST identify the change class, the affected artifacts, the compatibility statement and the conformance test IDs that verify the change, as required by [THEMIS-LANG-LDS-001 §19.3].
7. Obtain review and approval under §9 before the release is tagged.

A version bump that skips the classification, the compatibility record or the approval step MUST NOT be released.

### 5.4 Pre-release identifiers

Below `1.0.0`, a pre-release identifier of the form `0.y.z-rc.N` or `0.y.z-alpha.N` MAY be used for a trial release, where `N` is a positive integer. The pre-release form is recorded in the artifact or the release record that the trial covers and in the annotated tag `v<version>`. A pre-release identifier MUST NOT be used in the `Version` header of a released specification document, and build metadata MUST NOT be used in a document header. A trial release does not replace the released specification set at the final `0.y.z` version.

## 6. Git tags and releases

A release of the specification set MUST be marked with an annotated Git tag named `v<version>`, for example `v0.0.1`, created at the commit that is the baseline of that release set.

- The tag MUST be an annotated tag; a lightweight tag MUST NOT be used.
- The tag message MUST name the release-set version and the release date.
- The tag MUST point to the commit that contains the released artifact versions, their revision-history rows and the matching `CHANGELOG.md` entry.
- The version in headers and changelog entries is written without the `v` prefix; only the tag uses the `v` prefix.
- A version MUST NOT be tagged twice. A tag MUST NOT be moved, deleted and re-created, or reused for a different commit.
- A version whose content changed after tagging MUST be released under a new version with a new tag.
- A tag whose name would be `v1.0.0` or would start with `v` followed by a MAJOR component greater than zero MUST NOT be created before the project owner approval recorded under §9.

The version of each individual artifact is recorded in its header, its own version field or its release record as listed in §4, and in its revision-history table where the artifact is a specification document. A release is the combination of the versioned artifacts, the annotated tag and the `CHANGELOG.md` entry for that version.

## 7. Revision history and changelog conventions

Each specification document MUST contain a revision-history table with the columns `Version`, `Date`, `Change` and `Authority`.

- The table MUST have one row for each released version of the document, with the oldest version first.
- The `Change` cell MUST state the change class from §5 (MINOR or PATCH while below 1.0.0) and summarize the change.
- The `Authority` cell MUST name the Document ID of the document.
- A document change without a revision-history row MUST NOT be released.

The repository `CHANGELOG.md` MUST follow Keep a Changelog 1.1.0 (<https://keepachangelog.com/en/1.1.0/>) and MUST state that the project follows Semantic Versioning 2.0.0.

- `CHANGELOG.md` MUST keep an `Unreleased` section at the top and one section for each released version, with the newest version first.
- Each version section MUST carry the release date in ISO 8601 form, `YYYY-MM-DD`.
- Change entries MUST be grouped under the categories `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` and `Security`; a category with no entries MAY be omitted.
- Each release MUST have an entry that lists every deprecation, removal and incompatible change in that release.
- A commit log is not a changelog; the `CHANGELOG.md` entry MUST describe the change in terms of its effect on the public surface.

A specification document SHOULD also state its changes for the current version in a dedicated section, as [THEMIS-INDEX-001 §10] does.

## 8. Compatibility records, deprecation and invalidated evidence

The change-management triggers and record requirements in [THEMIS-INDEX-001 §6] apply to every change made under this policy. This section does not change those requirements; it defines how a compatibility record, a deprecation and an invalidated evidence item are recorded.

### 8.1 Compatibility record

Each release set version MUST have a compatibility record. The record MUST state:

- The release-set version and the date.
- The change class: MINOR or PATCH while below 1.0.0; MAJOR, MINOR or PATCH after 1.0.0.
- The list of incompatible changes, with the affected artifact and public surface for each one.
- The list of deprecated and removed elements, with the version in which each element was deprecated and the version in which it is removed.
- The list of affected specification documents and the revision-history rows that record the change.
- The conformance test IDs and acceptance criteria that verify the change.
- Any OPEN decision that the change touches, by decision ID.

The compatibility record is recorded in the `CHANGELOG.md` entry for the version and in the revision-history rows of the affected documents.

### 8.2 Deprecation

When a public surface element becomes deprecated, the change record MUST mark it as `Deprecated` in `CHANGELOG.md` and, where the element is defined in a specification, mark it deprecated in the specification text.

- The deprecation record MUST name the replacement element or state that no replacement exists.
- While the version is below 1.0.0, a deprecated element MAY be removed in the next MINOR release.
- At and after 1.0.0, a deprecated element SHOULD remain available for at least one MINOR release before removal, and removal requires a MAJOR increment.

### 8.3 Invalidated evidence

A test observation, a proof, an assurance claim or a recorded hash that was produced against an earlier version of an artifact is invalidated when a change to the TIR schema, the TIR canonical serialization, the TIR hash input, the VM bytecode format or the ABI prevents the evidence from applying to the new version.

- An invalidated evidence item MUST be marked invalidated in the compatibility record for the release that causes the invalidation.
- An invalidated evidence item MUST NOT be reused as evidence for the new version; the evidence MUST be regenerated or re-validated under the new version.
- The hash rule in [THEMIS-ARCH-LANG-001 §7.2] applies: hashes produced under different canonical serialization versions MUST NOT be compared.
- The status vocabulary and evidence rules remain owned by [THEMIS-ASSURANCE-SPEC-001]. This section records when an item becomes invalidated; it does not define or change an assurance status.

## 9. Review and approval

A release with a version below `1.0.0` MUST be approved by a maintainer as defined in `GOVERNANCE.md`. The approval MUST be visible in the change record for the release.

A release of version `1.0.0`, or of any version with a MAJOR component greater than zero, requires project owner approval. The approval MUST be recorded as a project owner decision in `GOVERNANCE.md` before the version is assigned, before any artifact carries that version and before the annotated tag is created. An approval record MUST name the approved version, the date and the approving role.

A version with a MAJOR component greater than zero MUST NOT exist in the repository without that approval record. A maintainer approval is not sufficient for `1.0.0`.

A change to this policy document follows the change rules of `GOVERNANCE.md` for governance changes and the version bump rules in §5.

## 10. Open questions

The following items are not resolved in version `0.0.2` of this document:

- **Decision D-26.** D-26 is DECIDED and recorded as DR-IDX-D26 in [THEMIS-INDEX-001 §3]. The house rule in §5.1, the pre-release rule in §5.4, the artifact list in §4, the annotated tag rule in §6, the changelog rule in §7 and the compatibility-record rule in §8 are the recorded convention. A change to the convention requires a new decision record and a version bump under §5.
- **Status of L-05.** The exact punctuation allowlist is DECIDED by record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md) in [THEMIS-INDEX-001 §3] and [THEMIS-LANG-LDS-001 §18]; the 13-token ASCII allowlist and the grammar artifact under `spec/grammar/` are published with it. This document does not change that status.
- **Confirmation of the house rule.** The bump rule for `0.y.z` in §5.1 is a project policy that Semantic Versioning 2.0.0 does not define. The D-26 decision record records the confirmation of this house rule for releases below `1.0.0`.
- **Starting version.** The release set starts at `0.0.1` by project decision. The V1 milestone release uses `0.1.0` under the release-set milestone clause of §5.1, as recorded in the change record of version `0.1.0`; the 0.2.0 closure release set uses a further MINOR increment under the same clause, as recorded in the 0.2.0 change record; the 0.3.0 post-V1 expansion release set, the 0.4.0 post-0.3.0 increments release set, the 0.5.0 post-0.4.0 increments release set and the 0.6.0 post-0.5.0 increments release set each use the release-set milestone clause again, as recorded in their change records; the MAJOR component stays `0` and no version with a MAJOR component greater than zero exists.
- **Pre-release identifiers.** The pre-release forms allowed below `1.0.0` are stated in §5.4. A change to that set requires a new decision record.
- **Machine-readable compatibility records.** Decision D-18 is DECIDED and recorded as DR-IDX-D18: decision records live in the registry `docs/decisions/` and follow `docs/decisions/README.md`. The compatibility record remains the `CHANGELOG.md` entry for the version and the revision-history rows required by §8.1.
- **Companion artifact procedures.** The TIR schema publication and bump procedure (D-10, record DR-ARCH-D10) is decided and the artifact is published under `spec/tir/` as THEMIS-TIR-SCHEMA-001; the package manifest and lock record schema (D-09, record DR-ARCH-D09) is decided and the artifact is published under `spec/packaging/` at artifact version 0.0.1 / record schema 1.0 (the implementation accepts additive manifest schema 1.1 with optional `modules`, while the artifact republish for 1.1 is pending); the ABI details (D-11, record DR-ARCH-D11) are decided and the ABI profile is published under `spec/abi/` at version 0.6.0 (69 host runtime symbols; 149 bindings); the VM bytecode format (D-02, record DR-ARCH-D02) is decided and published as THEMIS-BYTECODE-001 under `spec/bytecode/`, with the two-tier execution model of D-29 (record DR-ARCH-D29). This policy applies to each artifact as it is published.
- **Non-normative documents.** Whether non-normative project documents carry a version number is not decided. This policy requires a version only for the artifacts in §4.

## Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 29 December 2026 | Initial versioning policy baseline under Semantic Versioning 2.0.0, starting at 0.0.1, with the 1.0.0 approval gate; no decision status changed. | THEMIS-VERSION-001 |
| 0.0.2 | 29 December 2026 | PATCH: recorded the closure of D-26 and D-18; added the pre-release identifier rule in §5.4; updated the open questions for the 0.0.2 release set. | THEMIS-VERSION-001 |
| 0.0.21 | 29 December 2026 | PATCH: recorded the closure of D-20 in §4 (TCTL terminology registry path, owner and `schema_version` bump rule under §5.1); no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.22 | 30 December 2026 | PATCH: recorded the closure of L-05 and O-01 (record DR-LDS-O01) in §0, §4 and §10 and the published grammar artifact under `spec/grammar/`; no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.23 | 30 December 2026 | PATCH: recorded the closure of O-02 and O-03 (records DR-LDS-O02 and DR-LDS-O03) and the refined grammar artifact (version 0.0.23) in §0 and §4; no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.24 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.24 (additive SYN-NESTING-DEPTH diagnostic template) in §0 and §4; no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.25 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.25 (canonical format prose errata for generic spacing and top-level item layout) in §0 and §4; no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.26 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.26 in §0 and §4 and the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (version 0.0.1, record DR-LDS-D12); no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.27 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.27 in §0 and §4 and the TIR schema companion artifact under `spec/tir/` (schema version 0.0.2, canonical form version 0.0.2, THEMIS-TIR-SCHEMA-001); no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.28 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.28 in §0 and §4 and the TIR schema companion artifact under `spec/tir/` (schema version 0.0.3, canonical form version 0.0.3, THEMIS-TIR-SCHEMA-001); no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.29 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.29 in §0 and §4 and the TIR schema companion artifact under `spec/tir/` (schema version 0.0.4, canonical form version 0.0.4, THEMIS-TIR-SCHEMA-001); no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.30 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.30 in §0 and §4 and the TIR schema companion artifact under `spec/tir/` (schema version 0.0.5, canonical form version 0.0.5, THEMIS-TIR-SCHEMA-001); no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.31 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.31 in §0 and §4; no bump rule changed (the Architecture Specification closes OD-03, OD-05, OD-09, OD-10 and OD-11 to match records DR-LDS-D04, DR-LDS-O14, DR-ARCH-D11, DR-LDS-O13 and DR-LDS-D12). | THEMIS-VERSION-001 |
| 0.0.32 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.32 in §0 and §4; no bump rule changed (the Architecture Specification closes D-29 by record DR-ARCH-D29). | THEMIS-VERSION-001 |
| 0.0.33 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.33 in §0 and §4; no bump rule changed (the Architecture Specification closes D-30 by record DR-ARCH-D30). | THEMIS-VERSION-001 |
| 0.0.34 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.34 in §0 and §4 and the published VM bytecode format companion artifact under `spec/bytecode/` (THEMIS-BYTECODE-001, version 0.0.1, format version 0.0.1) in §4; no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.35 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.35 in §0 and §4 and the published diagnostics schema and code registry companion artifact in §4 (THEMIS-DIAG-REG-001, version 0.0.2, diagnostics schema_version 1.1, registry version 0.0.2, 60 codes); no bump rule changed. | THEMIS-VERSION-001 |
| 0.0.36 | 30 December 2026 | PATCH: recorded the grammar artifact version 0.0.36 in §0 and §4; §4 and §10 replace the OPEN wording for the TIR schema procedure, the ABI profile, the package manifest and lock record schema, the toolchain pins, the V1 standard library scope and the VM bytecode format with the closed decisions D-10, D-11, D-09, D-13, D-02 and D-29 and their publication status (TIR schema and bytecode published; ABI profile and manifest/lock schema not yet published, WP-11 and WP-20); no bump rule changed. | THEMIS-VERSION-001 |
| 0.1.0 | 1 January 2027 | MINOR: release-set milestone — the V1 release set (all thirteen gates GATE-01 to GATE-13 `Passed`, the V1 release condition of the build plan met), recorded in the change record under §5.1 with the MAJOR component at `0` and no `1.0.0` version; §10 "Starting version" records that the V1 milestone release uses `0.1.0`; no bump rule, tag rule, changelog rule or approval gate changed. | THEMIS-VERSION-001 |
| 0.2.0 | 1 January 2027 | MINOR: release-set milestone — the consolidated V1.1/V1.2 closure release set (all fifteen gates GATE-01 to GATE-15 `Passed` at revision `4632291`, GATE-15 with declared limitations), using the release-set milestone clause of §5.1 again before `1.0.0`; §0 records the release-set document version 0.2.0; §10 "Starting version" records that a further MINOR milestone before `1.0.0` may be used; the incompatible companion-artifact changes (grammar, TIR, ABI, standard library) are recorded in the 0.2.0 compatibility record; no bump rule, tag rule, changelog rule or approval gate changed. | THEMIS-VERSION-001 |
| 0.2.1 | 1 January 2027 | PATCH (compatible): release-set alignment for the WP-32 pass-3 verifier closure release set; §0 records the release-set document version 0.2.1; no bump rule, tag rule, changelog rule or approval gate changed. | THEMIS-VERSION-001 |
| 0.3.0 | 1 January 2027 | MINOR: release-set milestone — the post-V1 expansion release set under decision [DR-IDX-D34](../../docs/decisions/DR-IDX-D34.md), using the release-set milestone clause of §5.1 before `1.0.0`; §0 records the release-set document version 0.3.0; no bump rule, tag rule, changelog rule or approval gate changed. | THEMIS-VERSION-001 |
| 0.4.0 | 2 January 2027 | MINOR: release-set milestone — the 0.4.0 working release set of post-0.3.0 increments, using the release-set milestone clause of §5.1 before `1.0.0`; §0 records the release-set document version 0.4.0; §10 records the 0.3.0 and 0.4.0 milestones and the published package-manifest and ABI artifacts; no bump rule, tag rule, changelog rule or approval gate changed. | THEMIS-VERSION-001 |
| 0.5.0 | 2 January 2027 | MINOR: release-set milestone — the final 0.5.0 release set of post-0.4.0 increments, using the release-set milestone clause of §5.1 before `1.0.0`; §0 records the release-set document version 0.5.0; §10 records the 0.4.0 and 0.5.0 milestones; no bump rule, tag rule, changelog rule or approval gate changed. | THEMIS-VERSION-001 |
| 0.6.0 | 2 January 2027 | MINOR: release-set milestone — the final 0.6.0 release set of post-0.5.0 increments, using the release-set milestone clause of §5.1 before `1.0.0`; §0 records the release-set document version 0.6.0; §10 records the 0.5.0 and 0.6.0 milestones; no bump rule, tag rule, changelog rule or approval gate changed. | THEMIS-VERSION-001 |
| 0.7.0 | 2 January 2027 | MINOR: release-set milestone — the final 0.7.0 release set of post-0.6.0 increments, using the release-set milestone clause of §5.1 before `1.0.0`; §0 records the release-set document version 0.7.0; §10 records the 0.6.0 and 0.7.0 milestones; no bump rule, tag rule, changelog rule or approval gate changed; the independent 0.6.0 audit addendum remains recorded in section 12 of `docs/design/post-v1-audit.md` and the independent 0.7.0 audit addendum is pending reviewer at this commit. | THEMIS-VERSION-001 |
| 0.8.0 | 2 January 2027 | MINOR: release-set milestone — the 0.8.0 experimental candidate release set of post-0.7.0 increments, using the release-set milestone clause of §5.1 before `1.0.0`; §0 records the release-set document version 0.8.0; §10 records the 0.7.0 and 0.8.0 milestones; no bump rule, tag rule, changelog rule or approval gate changed; candidate/experimental status is recorded as release/evidence status with plain 0.8.0 version headers (no pre-release identifier); the independent 0.7.0 audit addendum remains recorded in section 13 of `docs/design/post-v1-audit.md` and the independent 0.8.0 audit addendum is pending reviewer at this commit. | THEMIS-VERSION-001 |
| 0.9.0 | 2 January 2027 | MINOR: release-set milestone — the 0.9.0 experimental candidate release set of post-0.8.0 increments, using the release-set milestone clause of §5.1 before `1.0.0`; §0 records the release-set document version 0.9.0; the revision history records the 0.8.0 and 0.9.0 milestones; no bump rule, tag rule, changelog rule or approval gate changed; candidate/experimental status is recorded as release/evidence status with plain 0.9.0 version headers (no pre-release identifier); the release baseline commit is `20041874` (S31 source code `417d5665`) and `release_evidence=false`; the independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; release set 0.9.0 is finalized as an experimental candidate at this commit, and the annotated tag `v0.9.0` and GitHub release are created by the maintainer from this release commit. | THEMIS-VERSION-001 |
| 0.10.0 | 2 January 2027 | MINOR: release-set milestone — the 0.10.0 experimental candidate release set of post-0.9.0 increments, using the release-set milestone clause of §5.1 before `1.0.0`; §0 records the release-set document version 0.10.0; the revision history records the 0.9.0 and 0.10.0 milestones; no bump rule, tag rule, changelog rule or approval gate changed; candidate/experimental status is recorded as release/evidence status with plain 0.10.0 version headers (no pre-release identifier); the release baseline commit is `d5637c46` (S38 implementation `8536f7a4`) and `release_evidence=false`; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; release set 0.10.0 is finalized as an experimental candidate at this commit, and the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit. | THEMIS-VERSION-001 |
