# Governance

This document describes the roles, the decision process and the versioning policy of Themis Lang.

## Roles

### Project owner

The project owner holds the final decision in these areas:

- Approval of the 1.0.0 release.
- Changes that are not reversible, such as a change to the locked direction in the [Documentation Index](spec/documentation-index.md) §2 or a change to a DECIDED item that alters an existing guarantee.
- Transfer or delegation of ownership of the project.

### Maintainers

Maintainers keep the specification set consistent and review contributions. A maintainer can:

- Accept or request changes on a contribution.
- Update a DECIDED decision within the rules of the owning specification, when the project owner agrees.
- Triage issues and assign reviewers.
- Approve a release below 1.0.0.

How the project owner appoints or removes maintainers is OPEN and is recorded by the project owner.

### Contributors

Anyone who proposes an issue, a pull request, a specification change or a review comment is a contributor. A contributor does not need write access to the repository. The rules for contributions are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Decision process

1. Propose the change in a GitHub issue. State the affected document, the current decision and the alternative you propose.
2. Discuss the proposal in the issue. Link the evidence: a prototype, a benchmark, a conformance test or a correctness argument.
3. Record the outcome in the consolidated decision register of the [Documentation Index](spec/documentation-index.md) §3, with the state DECIDED or OPEN. The language-domain decision register in the Language Design Specification §18 records the language-domain outcome.
4. For an OPEN item, write a decision record in the decision registry at [docs/decisions/README.md](docs/decisions/README.md). The record follows the template in [docs/plan/open-decisions.md](docs/plan/open-decisions.md) §3.2 and covers the six mandatory components of [THEMIS-LANG-LDS-001 §19.3](spec/language/themis-language-design-spec.md). The owning specification and the register in [Documentation Index](spec/documentation-index.md) §3 are updated in the same change record.

The rules for changing a decision are in the Language Design Specification §0.2 and the Documentation Index §6. A change to a DECIDED value requires a new version of the owning specification.

Decision records are stored in the decision registry at [docs/decisions/README.md](docs/decisions/README.md); the format and storage location are decided by D-18 (record DR-IDX-D18).

A single approver role, written as `maintainer` in every public document, approves a decision record and the gate conformance record (record DR-IDX-D27). The approver is not the author of the change being approved. QA produces the gate evidence independently of the approver. The project owner keeps the override and still decides a change to a DECIDED value, a change of scope, the 1.0.0 approval and legal matters.

## Versioning policy

Themis Lang follows [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

- All versions stay below 1.0.0 until the project owner approves 1.0.0. The approval is a written project owner decision recorded in this document.
- Below 1.0.0 the project applies the house rule of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md): an incompatible change increments MINOR and resets PATCH to zero, and a compatible change increments PATCH (record DR-IDX-D26).
- Pre-release identifiers of the form `0.y.z-rc.N` and `0.y.z-alpha.N` are allowed for trial releases and are not used in the `Version` header of a released specification document.
- After 1.0.0, a breaking change increments the major version, a backward-compatible feature increments the minor version, and a backward-compatible fix increments the patch version.
- The six specification documents share one release-set version, as defined in the Documentation Index. Each release-set version has a compatibility record in [CHANGELOG.md](CHANGELOG.md) and an annotated Git tag `v<version>`. The repository has no root `VERSION` file.
- Each change is recorded in [CHANGELOG.md](CHANGELOG.md) following Keep a Changelog 1.1.0, which lists every incompatible change, deprecation and removal of the release.

The detailed compatibility and versioning rules are in [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md).

## Changing this document

A change to this governance document needs approval from the project owner. Send the change as a pull request that explains the reason, and record the change in [CHANGELOG.md](CHANGELOG.md).

## Open items

- The process for appointing and removing maintainers.
- The legal vehicle for the project owner role.
- A response-time commitment for issues and security reports.
- Whether the project adopts a contributor license agreement.
