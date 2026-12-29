# Themis licensing policy

**Document ID:** THEMIS-LICENSING-POLICY-001  
**Version:** 0.0.2  
**Status:** Policy  
**Date:** 29 December 2026  
**Authority:** The IP owner (an individual)

## 0. Purpose and scope

This policy defines the default license for each component of the Themis ecosystem, the rights that the license grants to recipients, and the checks that precede a release. Read this policy together with [LICENSE](../LICENSE) and with [THEMIS-IP-OWNERSHIP-POLICY.md](THEMIS-IP-OWNERSHIP-POLICY.md).

## 1. Default license per component

The table defines the default policy for the ecosystem. The table states the default license and the default copyright ownership; it does not state that every component exists or that every component is already licensed. Determine the actual copyright holders and the third-party dependencies of a repository before you release it, as required by §4.

| Component | Default license | Copyright ownership |
| --- | --- | --- |
| Themis Lang | `Apache-2.0` | The IP owner and contributors |
| Compiler | `Apache-2.0` | The IP owner and contributors |
| Runtime | `Apache-2.0` | The IP owner and contributors |
| Standard Library | `Apache-2.0` | The IP owner and contributors |
| SDK | `Apache-2.0` | The IP owner and contributors |
| Toolchain | `Apache-2.0` | The IP owner and contributors |
| Build System | `Apache-2.0` | The IP owner and contributors |
| Package Manager | `Apache-2.0` | The IP owner and contributors |
| Specifications | `Apache-2.0` | Respective authors |
| Documentation | `CC BY 4.0` | Respective authors |
| Commercial managed services | `Proprietary` | The Publisher or respective authors |

The default source license is `Apache-2.0`. The default documentation license is `CC BY 4.0`. Commercial managed services are `Proprietary` unless a separate agreement states otherwise.

## 2. Rights of an Apache-2.0 recipient

Under `Apache-2.0`, every recipient receives a non-exclusive right to:

- Fork the source code.
- Modify the source code.
- Redistribute the source code and derivative works.
- Use the source code for commercial purposes.
- Build proprietary applications on top of the source code.

These rights do not depend on a relationship with the Publisher or with the IP owner. A separate contract between the IP owner and the Publisher does not revoke the rights that `Apache-2.0` grants to a recipient who has received a valid license.

## 3. Trademark boundary

`Apache-2.0` does not grant trademark rights. The license does not grant a right to use the Themis name or logos to promote or to endorse a third-party product. Trademark use is governed by [THEMIS-TRADEMARK-POLICY.md](THEMIS-TRADEMARK-POLICY.md).

## 4. Checks before a release

Before a release, the release authority must determine and record:

1. The copyright holders of the repository and of each copied or adapted part.
2. The third-party dependencies of the repository and their licenses.
3. The license file and the notice file of the release artifact.

A dependency whose license conflicts with `Apache-2.0` blocks the release until the conflict is resolved. The copyright holder names are recorded in the `NOTICE` file of the release artifact, not in this policy.

## 5. Current repository status

In this repository:

- The root `LICENSE` file contains `Apache-2.0`.
- The documentation files in this repository are covered by the root `LICENSE` (`Apache-2.0`). The IP owner decided on 29 December 2026 that the `CC BY 4.0` documentation default does not apply to this repository; a separate documentation repository may adopt it.

## 6. Relation to other policies

- The ownership of the copyright is defined in [THEMIS-IP-OWNERSHIP-POLICY.md](THEMIS-IP-OWNERSHIP-POLICY.md).
- The inbound license of a contribution is defined in [THEMIS-CONTRIBUTION-POLICY.md](THEMIS-CONTRIBUTION-POLICY.md) §5.
- A change to the open source license needs the rights holders stated in [THEMIS-GOVERNANCE-POLICY.md](THEMIS-GOVERNANCE-POLICY.md) §1.

## 7. Revision history

| Version | Date | Change |
| --- | --- | --- |
| 0.0.1 | 29 December 2026 | Initial policy: default license table, Apache-2.0 recipient rights, trademark boundary, release checks and the current repository status. |
| 0.0.2 | 29 December 2026 | Close the documentation license status: the root LICENSE (Apache-2.0) covers the files in this repository; the CC BY 4.0 default does not apply to this repository. |
