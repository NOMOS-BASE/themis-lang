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
4. For an OPEN item, write a decision record that follows the Language Design Specification §19.3.

The rules for changing a decision are in the Language Design Specification §0.2 and the Documentation Index §6. A change to a DECIDED value requires a new version of the owning specification.

The machine-readable format and storage location of decision records are OPEN. See the Language Design Specification §19.2.

## Versioning policy

Themis Lang follows [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

- All versions stay below 1.0.0 until the project owner approves 1.0.0.
- Before 1.0.0, a public surface can change in any release. Each change is recorded in [CHANGELOG.md](CHANGELOG.md).
- After 1.0.0, a breaking change increments the major version, a backward-compatible feature increments the minor version, and a backward-compatible fix increments the patch version.
- The five specification documents share one release-set version, as defined in the Documentation Index.

The detailed compatibility and versioning rules are planned for `spec/compatibility/versioning-policy.md`. That file does not exist in the repository yet.

## Changing this document

A change to this governance document needs approval from the project owner. Send the change as a pull request that explains the reason, and record the change in [CHANGELOG.md](CHANGELOG.md).

## Open items

- The process for appointing and removing maintainers.
- The legal vehicle for the project owner role.
- A response-time commitment for issues and security reports.
- Whether the project adopts a contributor license agreement.
