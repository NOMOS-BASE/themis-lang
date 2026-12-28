# Themis Lang Versioning and Compatibility Policy

**Document ID:** THEMIS-VERSION-001  
**Version:** 0.0.1  
**Status:** Normative compatibility and release policy  
**Date:** 29 December 2026  
**Authority:** Versioning and release policy for all Themis Lang artifacts

## 0. Purpose and authority

This document defines the version number format, the version bump rules, the release tagging and changelog conventions, the compatibility records, the deprecation rules and the approval gate for every versioned Themis Lang artifact.

This document does not redefine the authority of the Documentation Index, the Language Design Specification, the Architecture Specification, the Assurance Specification or the Translation Specification. Those authorities are stated in their own documents and mapped in [THEMIS-INDEX-001 §1; §5]. This document refers to those documents by Document ID and does not restate their domains.

The normative terms MUST, MUST NOT, SHOULD, SHOULD NOT and MAY have the meanings defined in [THEMIS-LANG-LDS-001 §0.1]. This document is written in English and follows Google developer documentation style where that style does not conflict with the normative terms.

This document does not change the status or the value of any decision recorded in [THEMIS-INDEX-001 §3]. In this version, the version of every document in the release set is `0.0.1`. The decision D-26 (version-bump and compatibility-record convention) remains OPEN in [THEMIS-INDEX-001 §3], and the language decision L-05 (exact punctuation allowlist) remains OPEN in [THEMIS-INDEX-001 §3] and in [THEMIS-LANG-LDS-001 §18]. Recording a status change to D-26 or L-05 requires a revision of the owning document under [THEMIS-INDEX-001 §6].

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

The starting version `0.0.1` is the same for all five specification documents in the release set, as recorded in [THEMIS-INDEX-001 §1] and in `CHANGELOG.md`. The reset to `0.0.1` is the baseline for this policy. The starting version is a project decision; Semantic Versioning 2.0.0 does not require any particular initial value inside `0.y.z`.

The version of a specification document is recorded in the `Version` field of its header and in its revision-history table (§7). The version of an artifact that is not a specification document is recorded in the artifact itself or in the release record named in §4.

## 4. Versioned artifacts

The following artifacts are versioned. The `Source of truth` column names where the authoritative version of each artifact is recorded. Where a format or schema is OPEN, the versioning rule in this table applies when the artifact is defined.

| Artifact | Versioned? | Source of truth | Notes |
|---|---|---|---|
| Specification set (release set) | Yes | [THEMIS-INDEX-001 §1]; release tag `v<version>` | Single shared version for the five specification documents; an annotated tag marks the release baseline (§6). |
| Each specification document | Yes | `Version` field in the document header; revision-history table in the document | The version of a document in a released specification set MUST equal the release-set version. |
| Language implementation (compiler and runtime) | Yes | Release record of the implementation; `CHANGELOG.md` | No implementation exists in the `0.0.1` documentation baseline. |
| V1 grammar artifact | Yes | Artifact header under `spec/grammar/`, required by [THEMIS-LANG-LDS-001 §3.4] | The grammar artifact MUST declare the language-version compatibility it covers. |
| TIR schema companion artifact | Yes | `spec/tir/` artifact; schema version and canonical form version carried in TIR per [THEMIS-ARCH-LANG-001 §7.1; §7.2] | TIR schema changes require versioning and compatibility tests; the publication and bump procedure is OPEN (OD-08). |
| Themis VM bytecode format | Yes | [THEMIS-ARCH-LANG-001 §8.2] | The format is OPEN in the Architecture Specification; when the format is defined, a bytecode module MUST record the bytecode format version that it requires. |
| ABI (calling convention and binary interface) | Yes | [THEMIS-ARCH-LANG-001 §6.1; §18] and the implementation release record | Host language, bootstrap and ABI details are OPEN (D-11); a release record MUST name the ABI version it implements. |
| Package manifest and lock record format | Yes | [THEMIS-ARCH-LANG-001 §13] | The on-disk schema is OPEN (OD-06); when defined, the schema MUST be versioned and a manifest MUST declare its schema version. |
| TCTL terminology registry | Yes | Registry file; version field required by [THEMIS-TRANSLATION-SPEC-001 §8.2] | Registry path, owner and versioning convention are OPEN (D-20). |
| Compiler toolchain and pinned build inputs | Yes | Build provenance recorded per [THEMIS-ARCH-LANG-001 §6.1; §13] | The host language, bootstrap strategy and pinned LLVM version are OPEN (OD-09) and MUST be recorded for every artifact. |
| V1 standard library | Yes | Implementation release record; delivery scope per [THEMIS-ARCH-LANG-001 §14] | Cluster delivery scope for V1 is OPEN (D-13). |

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
