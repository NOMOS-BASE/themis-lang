# Governance

This document describes the roles, the decision process and the versioning policy of Themis Lang.

## Roles

### IP owner (an individual)

The project owner is the IP owner: an individual who holds the copyright of the original Themis work and the ownership of the Themis trademarks. The IP owner decides the open source license of the project and grants the publishing right to the Publisher. Ownership of the original work does not transfer to the Publisher. See [policy/THEMIS-IP-OWNERSHIP-POLICY.md](policy/THEMIS-IP-OWNERSHIP-POLICY.md), [policy/THEMIS-TRADEMARK-POLICY.md](policy/THEMIS-TRADEMARK-POLICY.md) and [policy/THEMIS-LICENSING-POLICY.md](policy/THEMIS-LICENSING-POLICY.md).

The IP owner holds the final decision in these areas:

- Approval of the 1.0.0 release.
- Changes that are not reversible, such as a change to the locked direction in the [Documentation Index](spec/documentation-index.md) §2 or a change to a DECIDED item that alters an existing guarantee.
- Transfer or delegation of ownership of the project.

### Publisher (a company)

The Publisher is a company that holds the exclusive official publishing rights under a contract with the IP owner. The exclusive right covers the official channels: the official repositories, the official releases, the package registry, the documentation portal, the website and the community infrastructure. See [policy/THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md](policy/THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md).

The exclusive publishing right is a publishing and operating right. It is not copyright ownership. It does not prevent anyone from forking the source code or distributing a compliant derivative work, and it does not change the `Apache-2.0` obligations of a contributor.

### Maintainers

Maintainers keep the specification set consistent and review contributions. A maintainer can:

- Accept or request changes on a contribution.
- Update a DECIDED decision within the rules of the owning specification, when the project owner agrees.
- Triage issues and assign reviewers.
- Approve a release below 1.0.0.

The project owner appoints and removes maintainers by a written owner decision recorded in this document and in [CHANGELOG.md](CHANGELOG.md). A maintainer may resign by written notice. There is no fixed term.

### Contributors

Anyone who proposes an issue, a pull request, a specification change or a review comment is a contributor. A contributor does not need write access to the repository. The rules for contributions are in [CONTRIBUTING.md](CONTRIBUTING.md).

A contributor retains the copyright of their contribution and signs off every commit under the DCO 1.1. The project does not require a copyright assignment or a contributor license agreement. See [policy/THEMIS-CONTRIBUTION-POLICY.md](policy/THEMIS-CONTRIBUTION-POLICY.md).

## Ownership and decision authority

The ecosystem-level decision authority belongs to the ecosystem policies. The decision authority table is kept in [policy/THEMIS-GOVERNANCE-POLICY.md](policy/THEMIS-GOVERNANCE-POLICY.md) §1 and is not repeated here, so that this document and the policies do not drift apart. The license of each component is defined in [policy/THEMIS-LICENSING-POLICY.md](policy/THEMIS-LICENSING-POLICY.md).

The Publisher operates the official project but does not change a language specification outside technical governance. An officer of the Publisher follows the same technical governance process as any other participant.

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

Resolved by the ecosystem architecture: the project owner is an individual IP owner who retains the original IP and the trademarks, and contributions use DCO 1.1 sign-off without a CLA or copyright assignment. See [policy/THEMIS-IP-OWNERSHIP-POLICY.md](policy/THEMIS-IP-OWNERSHIP-POLICY.md) and [policy/THEMIS-CONTRIBUTION-POLICY.md](policy/THEMIS-CONTRIBUTION-POLICY.md).

- The process for appointing and removing maintainers is recorded under [Maintainers](#maintainers).
- The response-time commitment for issues is recorded in [CONTRIBUTING.md](CONTRIBUTING.md) §Issue triage; the commitment for security reports is recorded in [SECURITY.md](SECURITY.md).
