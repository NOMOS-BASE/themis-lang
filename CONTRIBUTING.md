# Contributing to Themis Lang

Themis Lang is an early-stage specification project. This document describes how to propose, write and commit changes.

By contributing, you agree that your contributions are licensed under the Apache License 2.0. See [LICENSE](LICENSE). Every commit carries a `Signed-off-by` trailer under the DCO 1.1; see [Sign-off and license](#sign-off-and-license).

## Sign-off and license

- Every commit carries a sign-off trailer in the form `Signed-off-by: Your Name <your@email>`. Create the trailer with `git commit -s`. The sign-off must match the author of the commit.
- The sign-off certifies the [Developer Certificate of Origin 1.1](https://developercertificate.org). It states that you have the right to submit the contribution under the project license; it is not a copyright transfer.
- A contribution is licensed under the Apache License 2.0 (inbound = outbound). A contributor retains the copyright of their contribution. The project does not require a copyright assignment or a contributor license agreement (CLA).
- For an AI-generated contribution, the person or organization that submits it must have the right to submit the content under the project license and must state its provenance. See [policy/THEMIS-CONTRIBUTION-POLICY.md](policy/THEMIS-CONTRIBUTION-POLICY.md).
- The sign-off is checked automatically: `python3 scripts/check-dco.py` checks a commit range locally, and the `dco` GitHub Actions workflow checks the sign-off on every pull request.

## Before you start

- Read the [Documentation Index](spec/documentation-index.md) to learn which document is authoritative for the area you want to change.
- Search the decision register in the Documentation Index before you propose a new decision. If a related decision is OPEN, link it in your proposal.
- For a change to a DECIDED item or to the project direction, open an issue first and wait for a maintainer decision. See [GOVERNANCE.md](GOVERNANCE.md).
- Follow the [Code of Conduct](CODE_OF_CONDUCT.md) in all project spaces.

## Work in git worktrees

Use one git worktree and one branch per task so that parallel work does not collide on the same checkout.

1. Create a worktree from `main`: `git worktree add <path> -b <branch>`.
2. Work and commit inside that worktree.
3. Merge the branch into `main` when the task is complete and its checks pass.
4. Remove the worktree and delete the branch after the merge: `git worktree remove <path>` and `git branch -d <branch>`.

Do not leave orphan worktrees or branches behind. Do not commit on another task's worktree.

## Make micro-commits

Commit every small, complete change on its own. A micro-commit is one idea, one file group and one outcome.

- Write the commit message in English and use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) prefixes: `docs:`, `chore:`, `spec:`, `feat:`, `fix:`, `test:`.
- Use the imperative mood: `docs: add security policy`, not `added security policy`.
- Keep the subject in lowercase and under about 72 characters.
- Do not mix unrelated changes in one commit. Split a rename, a content change and a wording fix into separate commits.
- Do not amend a commit that you already pushed. Add a new commit instead.

## Push often to `main`

Push frequently instead of holding work on a local branch.

- Merge the task branch into `main` and push `main` as soon as the task is complete and its checks pass.
- Never force-push a shared branch. Never rewrite history that others have pulled.
- Resolve conflicts locally on the task branch before you merge, and rerun the checks after the merge.

## Documentation style

All documentation follows the [Google developer documentation style guide](https://developers.google.com/style): English, short sentences, active voice, second person, sentence case headings, code in code font. Do not use "please" or company "we" in reference documentation.

The detailed project standard lives in `docs/documentation-style.md`. Run `python3 scripts/check-docs.py` from the repository root to check a documentation change before you commit it.

Keep specification files under `spec/` consistent with the vocabulary and versioning rules of the Documentation Index and the Language Design Specification.

## Release notes

Add every user-visible change to [CHANGELOG.md](CHANGELOG.md) under the `Unreleased` heading, following the [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) categories.

## Review and approval

- Every change to `spec/` requires one approving review from a maintainer who is not the author. The approver role and the `maintainer` label are defined in [GOVERNANCE.md](GOVERNANCE.md) and [docs/decisions/README.md](docs/decisions/README.md).
- A change that alters a DECIDED value, the project direction or the scope of a release also requires the project owner's approval under [GOVERNANCE.md](GOVERNANCE.md). An approver MUST NOT waive a failed gate condition; the condition is re-run after the defect is fixed on a new revision.
- A decision record follows [docs/decisions/README.md](docs/decisions/README.md): the owning specification, the Index §3 row and the record are updated in the same change record.
- A change to [GOVERNANCE.md](GOVERNANCE.md) requires project owner approval; a change to this document is approved by a maintainer and reported in the changelog.

## Issue triage

- A maintainer triages a new issue within 5 working days and applies the labels `bug`, `docs`, `spec`, `proposal`, `decision` or `security` as applicable. A proposal that needs an owner decision gets the `decision` label and stays open until the owner decides.
- Security reports follow [SECURITY.md](SECURITY.md): report in private through GitHub vulnerability reporting. The maintainers acknowledge a report within 3 working days and give an initial assessment within 10 working days; the disclosure timeline is agreed with the reporter.
- The response times are best-effort commitments. They do not promise a fix, a release date or a particular outcome.

## Automated checks

The automated checks beyond the documentation check are fixed as follows:

- On every push and pull request: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` (the `docs-check` workflow), `python3 scripts/check-dco.py` sign-off verification (the `dco` workflow), and `cargo fmt --check` with `cargo test --quiet` in `compiler/` (the `rust` workflow).
- Before a release: run `python3 scripts/run-conformance.py` on macOS Apple Silicon ARM64 with the pinned Rust 1.101.0 and Apple clang 21.0.0 toolchain. The runner executes every suite under `tests/` (`--list` prints them; `--only` and `--skip` select areas). The native and standard-library suites require the pinned macOS toolchain; the other suites run on the same platform. Each suite records its run in its `RESULTS.md` and `RESULTS.json`.
- A change in an area with a conformance suite runs that suite locally before the change is proposed. The conformance suites are release-gate evidence and are not substituted by the documentation check.
- The workflows under `.github/workflows/` are the source of truth for the automated portion of this scope; a new workflow extends this list only with a documented owner decision.
