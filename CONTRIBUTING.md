# Contributing to Themis Lang

Themis Lang is an early-stage specification project. This document describes how to propose, write and commit changes.

By contributing, you agree that your contributions are licensed under the Apache License 2.0. See [LICENSE](LICENSE).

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

## Sign-off and license

- Sign-off is not required. A `Signed-off-by` trailer in the DCO style is welcome but optional.
- A contributor license agreement (CLA) is not in place. Whether the project adopts a CLA is OPEN and is recorded with the project owner.

## Release notes

Add every user-visible change to [CHANGELOG.md](CHANGELOG.md) under the `Unreleased` heading, following the [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) categories.

## Open items

The following parts of the contribution process are not fixed yet:

- A CLA or equivalent legal agreement.
- The reviewer assignment and approval rule for changes to `spec/`.
- The issue triage process and response times.
- The scope of automated checks beyond `python3 scripts/check-docs.py`.
