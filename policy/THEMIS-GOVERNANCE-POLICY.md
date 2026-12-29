# Themis governance policy

**Document ID:** THEMIS-GOVERNANCE-POLICY-001  
**Version:** 0.0.1  
**Status:** Policy  
**Date:** 29 December 2026  
**Authority:** The IP owner (an individual)

## 0. Purpose and scope

This policy defines the decision authority for the Themis ecosystem, the role of the Publisher in the official project, the role of the maintainers and the release authority. This policy covers the ecosystem level. The technical decision process of the specification set stays in [GOVERNANCE.md](../GOVERNANCE.md).

## 1. Decision authority

| Decision | Authority |
| --- | --- |
| Original IP ownership | The IP owner (an individual) |
| Trademark ownership | The IP owner (an individual) |
| Official publishing | The Publisher (the company that holds the exclusive publishing right) |
| Official releases | The release authority designated by the Publisher |
| Technical contributions | Maintainers |
| Language specification changes | Technical governance |
| Open Source license changes | The IP owner and the required rights holders |
| Commercial pricing | The Publisher |
| Enterprise services | The Publisher |
| Community contribution acceptance | Maintainers |
| Security emergency response | Authorized security maintainers |

The decision authority applies per decision row. A decision that touches two rows needs the authority of each row.

## 2. Publisher and technical governance

The Publisher has the right to operate the official project, the official repositories and the official release channels. The Publisher does not have the right to change a language specification outside `technical governance`. An officer of the Publisher follows the same technical governance process as any other participant.

## 3. Maintainers

`Maintainers` review and accept technical contributions and keep the specification set consistent. A maintainer can accept a contribution, request changes, triage an issue and approve a release under the rules of [GOVERNANCE.md](../GOVERNANCE.md). The appointment and the removal of maintainers are OPEN and are recorded by the project owner.

## 4. Release authority

The Publisher designates the release authority that publishes official releases. The release authority publishes only a change that passed the contribution flow of [THEMIS-CONTRIBUTION-POLICY.md](THEMIS-CONTRIBUTION-POLICY.md) §6 and the release checks of [THEMIS-LICENSING-POLICY.md](THEMIS-LICENSING-POLICY.md) §4. The release authority does not change the license or the specification of an artifact during a release.

## 5. Security emergency response

`Security emergency response` belongs to the authorized security maintainers. A security maintainer can act on a security incident without waiting for the normal review cycle, within the scope of [SECURITY.md](../SECURITY.md). The security maintainer records the action and reports it to the maintainers after the response.

## 6. Relation to other governance documents

- [GOVERNANCE.md](../GOVERNANCE.md) defines the technical roles, the decision process and the versioning policy of the specification set.
- [CONTRIBUTING.md](../CONTRIBUTING.md) defines how to propose and to commit a change.
- [LICENSE](../LICENSE) contains the `Apache-2.0` license text.
- [THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md](THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md) defines the scope and the continuity of the publishing right.
- [THEMIS-TRADEMARK-POLICY.md](THEMIS-TRADEMARK-POLICY.md) defines the trademark authority.

## 7. Revision history

| Version | Date | Change |
| --- | --- | --- |
| 0.0.1 | 29 December 2026 | Initial policy: decision authority table, Publisher and technical governance, maintainers, release authority, security emergency response and the relation to the governance documents. |
