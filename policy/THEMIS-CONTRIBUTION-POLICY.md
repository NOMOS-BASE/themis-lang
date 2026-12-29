# Themis contribution policy

**Document ID:** THEMIS-CONTRIBUTION-POLICY-001  
**Version:** 0.0.1  
**Status:** Policy  
**Date:** 29 December 2026  
**Authority:** The IP owner (an individual)

## 0. Purpose and scope

This policy defines the sign-off rule, the copyright position, the inbound license and the pull request flow for a contribution to Themis. Read this policy together with [CONTRIBUTING.md](../CONTRIBUTING.md) and [THEMIS-IP-OWNERSHIP-POLICY.md](THEMIS-IP-OWNERSHIP-POLICY.md).

## 1. DCO 1.1 sign-off

Every commit in a contribution carries a sign-off under `DCO 1.1`. The sign-off is the trailer `Signed-off-by: Name <email>` in the commit message. The contributor certifies the statements of the [Developer Certificate of Origin 1.1](https://developercertificate.org).

The sign-off confirms that the contributor has the right to submit the contribution under the project license. The sign-off is not a copyright transfer.

## 2. Copyright retention

A contributor retains the copyright of their contribution. This policy does not apply a default copyright assignment. The contributor grants the project the right to use, modify and distribute the contribution under the inbound license defined in §5.

A maintainer who accepts a contribution does not become its copyright holder.

## 3. Contribution source and copyright

| Contribution source | Copyright |
| --- | --- |
| Original code | The IP owner (an individual) |
| Employee-created code | Per the employment contract and applicable law |
| Contractor-created code | Per the contractor agreement |
| External human contributor | The contributor, who retains their copyright |
| External AI-generated contribution | Per the rights and provenance of the person or organization that submits the contribution |
| Company-funded independent development | Per the agreement and the actual ownership |

Split a contribution that mixes sources so that each commit states the correct copyright position.

## 4. AI-generated contributions

A contributor may submit an `AI-generated` contribution. The submitter states the provenance of the contribution and the rights position of the person or organization that submits it. The `Signed-off-by` trailer covers the submission. The submitter must have the right to submit the generated content under the project license.

A maintainer may ask for the provenance details of an `AI-generated` contribution before acceptance.

## 5. Inbound license and relicensing

The inbound license of every contribution is `Apache-2.0`. A contributor accepts the inbound license by submitting a contribution with a `Signed-off-by` trailer.

A change of the license of a file or a repository needs the rights of every relevant copyright holder. Managing the repository is not sufficient to relicense a contribution. See [THEMIS-GOVERNANCE-POLICY.md](THEMIS-GOVERNANCE-POLICY.md) §1 for the authority of an open source license change.

## 6. Pull request flow

A contribution follows this sequence:

1. The automated check verifies the `DCO 1.1` sign-off and the provenance record.
2. The continuous integration runs the automated validation, including `python3 scripts/check-docs.py`.
3. A reviewer reviews the change under the relevant policy.
4. A maintainer approves the change.
5. The maintainer merges the change.
6. The release authority publishes the merged change in an official release.

A contribution that fails the sign-off check or the provenance check stops at step 1. The release authority does not publish an unapproved change.

## 7. Revision history

| Version | Date | Change |
| --- | --- | --- |
| 0.0.1 | 29 December 2026 | Initial policy: DCO 1.1 sign-off, copyright retention, contribution source table, AI-generated contributions, inbound license, relicensing rule and pull request flow. |
