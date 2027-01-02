# Themis Lang Repository Organization and Workflow

**Status:** Draft — 0.0.13  
**Version:** 0.0.13  
**Date:** 1 January 2027  
**Authority:** Working agreement for the organization of the public Themis Lang repository and for the change workflow. This document is non-normative. It does not define language semantics, the TIR schema, assurance statuses, translator profiles or TCTL rules; those authorities belong to the specifications named in the [Documentation Index](../spec/documentation-index.md).

## 0. Purpose and scope

This document describes how the public Themis Lang repository is laid out and how a change moves from a worktree to `main`. The repository is public, is licensed under the Apache License 2.0, and its specification set is at version 0.1.0.

The entry point to the project is the [Documentation Index](../spec/documentation-index.md). It records the document inventory, the authority mapping, the consolidated decision register and the compatibility rules. Read the Index before this document.

This document covers:

- The repository layout, the paths and the owner of each path.
- Naming conventions for files, identifiers, branches and commit messages.
- The companion normative artifacts and their owning specifications.
- The rule that every tracked file must be publishable.
- The branch, worktree, commit and push workflow.
- The license, the planned SPDX headers and the automated documentation checks.

This document does not cover:

- Language semantics, the TIR schema, assurance statuses or TCTL rules.
- The decision process for changing a DECIDED item; [GOVERNANCE.md](../GOVERNANCE.md) and [THEMIS-INDEX-001 §6] own that process.
- Release numbering and compatibility records; `spec/compatibility/versioning-policy.md` owns that policy.

Material that is not published in this repository does not define requirements ([THEMIS-INDEX-001 §1]; decision X-12).

## 1. Repository layout

The tree below shows the repository layout. Paths marked `# planned` follow the repository layout proposal in [THEMIS-LANG-LDS-001 §21] and the directory entries recorded in the [Documentation Index](../spec/documentation-index.md) §1.1. At version 0.0.3, the repository tracks the root community files, `NOTICE`, `policy/`, the six specification documents, this document, `docs/documentation-style.md`, the public landing page and roadmaps under `docs/`, the planning documents under `docs/plan/`, the design drafts under `docs/design/`, `scripts/check-docs.py`, `scripts/check-dco.py`, `.github/workflows/docs-check.yml` and `.github/workflows/dco.yml`.

```text
themis-lang/
  README.md
  LICENSE
  CONTRIBUTING.md
  CODE_OF_CONDUCT.md
  SECURITY.md
  GOVERNANCE.md
  CHANGELOG.md
  NOTICE
  .gitignore
  policy/
    README.md
    THEMIS-IP-OWNERSHIP-POLICY.md
    THEMIS-LICENSING-POLICY.md
    THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md
    THEMIS-TRADEMARK-POLICY.md
    THEMIS-CONTRIBUTION-POLICY.md
    THEMIS-GOVERNANCE-POLICY.md
  spec/
    documentation-index.md
    language/
      themis-language-design-spec.md
    architecture/
      themis-architecture-spec.md
    assurance/
      themis-assurance-spec.md
    translation/
      themis-translation-spec.md
    compatibility/
      versioning-policy.md
    grammar/                        # planned (grammar artifact)
    tir/                            # planned (TIR schema companion artifact)
    tctl/
      terminology-registry.json     # published (TCTL terminology registry)
  docs/
    landing.md                      # public landing page
    feature-roadmap.md              # public feature roadmap
    technical-roadmap.md            # public technical roadmap
    documentation-style.md
    repo-organization.md
    plan/                           # planning documents
    design/                         # design drafts
  scripts/
    check-docs.py
    check-dco.py
  .github/
    workflows/
      docs-check.yml
      dco.yml
  compiler/                         # planned
  parser/                           # planned
  semantic/                         # planned
  verifier/                         # planned
  backends/
    llvm/                           # planned
  runtime/                          # planned
  std/                              # planned
  tools/
    agent-api/                      # planned
    translator/                     # planned
    diagnostics/                    # planned
  tests/
    grammar/                        # planned
    semantics/                      # planned
    ownership/                      # planned
    effects/                        # planned
    concurrency/                    # planned
    assurance/                      # planned
    translation/                    # planned
    agent-benchmarks/               # planned
  examples/                        # planned
```

`spec/` holds the normative specification set and its companion normative artifacts. `policy/` holds the ecosystem-level policies: IP ownership, licensing, exclusive publishing, trademark, contribution and governance. `docs/` holds supporting documents: the documentation style standard, this document, the public landing page and roadmaps (`docs/landing.md`, `docs/feature-roadmap.md`, `docs/technical-roadmap.md`), planning documents under `docs/plan/` and design drafts under `docs/design/`. A supporting document is non-normative unless the owning specification or the Index records otherwise. `scripts/` holds repository checks. `.github/workflows/` holds continuous integration workflows. The directories listed in [THEMIS-LANG-LDS-001 §21] for the compiler, verifier, runtime, standard library, tools, tests and examples are reserved for the V1 implementation.

### 1.1 Tracked layout paths

[THEMIS-LANG-LDS-001 §21] is a repository layout proposal: its directory names are a component proposal, and its only normative statement is that the specification paths it lists match `README.md`. The tracked layout of record realizes the proposal as a cargo workspace under `compiler/crates/` with one crate directory per compiler component, the standard-library tree under `std/`, the conformance suites under `tests/` and the companion artifact directories under `spec/`. Where a §21 proposal name and a tracked path differ, the layout of record below governs; the matching rows of §2 keep the proposal name.

Mapping from the §21 proposal names to the tracked layout of record:

| §21 proposal entry | Tracked path |
| --- | --- |
| `compiler/`, `parser/` | `compiler/crates/` (cargo workspace) and `compiler/crates/parser/` |
| `semantic/` | `compiler/crates/typeck/` (name resolution, type checking and semantic analysis) |
| `verifier/` | `compiler/crates/verify/` |
| `backends/llvm/` | `compiler/crates/llvm/` |
| `runtime/` | `compiler/crates/runtime/` and `compiler/crates/host-runtime/` |
| `std/` | `std/` |
| `tools/diagnostics/` | `compiler/crates/diag/` and `compiler/crates/diag-adapt/` with `spec/diagnostics/` |
| `tests/grammar/` | `tests/grammar/` |
| `tests/semantics/` | `tests/type/`, `tests/tir/` and `tests/errors/` |
| `tests/ownership/` | `tests/ownership/` |
| `tests/effects/` | `tests/effects/` |
| `tests/concurrency/` | `tests/ownership/concurrency/` |
| `tests/assurance/` | `tests/preservation/` |
| `tests/verify/` | `tests/verify/` (independent TIR verifier conformance suite, WP-32) |
| `examples/` | `examples/` (four small source programs for the native path, with the [getting started guide](getting-started.md)) |
| `tools/agent-api/`, `tools/translator/`, `tests/translation/`, `tests/agent-benchmarks/` | no tracked path in this revision; the §21 names stay reserved and are not layout paths of record |

The `repository-layout` rule of `scripts/check-docs.py` reads the fenced block below and fails when a listed path has no tracked file, or when this section or the block is missing or empty. The tracked layout of record:

```text
spec/language/
spec/architecture/
spec/assurance/
spec/translation/
spec/compatibility/
spec/grammar/
spec/tir/
spec/tctl/
spec/abi/
spec/bytecode/
spec/diagnostics/
spec/packaging/
spec/preservation/
spec/stdlib/
spec/lsp/
spec/registry/
spec/distributed/
spec/selfhost/
compiler/crates/
compiler/crates/lexer/
compiler/crates/parser/
compiler/crates/typeck/
compiler/crates/tir/
compiler/crates/tir-check/
compiler/crates/tir-lower/
compiler/crates/tir-opt/
compiler/crates/verify/
compiler/crates/llvm/
compiler/crates/bytecode/
compiler/crates/vm/
compiler/crates/pkg/
compiler/crates/runtime/
compiler/crates/host-runtime/
compiler/crates/diag/
compiler/crates/diag-adapt/
compiler/crates/lsp/
compiler/crates/registry/
compiler/crates/dist/
compiler/crates/post/
std/
tests/grammar/
tests/type/
tests/tir/
tests/diagnostics/
tests/ownership/
tests/effects/
tests/errors/
tests/native/
tests/preservation/
tests/packages/
tests/stdlib/
tests/verify/
tests/lsp/
tests/registry/
tests/distributed/
tests/post-v1/
tests/effect-handlers/
tests/detached-tasks/
tests/ifc/
tests/refinement/
tests/specialization/
tests/selfhost/
selfhost/
examples/
policy/
scripts/
docs/plan/
docs/design/
docs/decisions/
brand/
.github/workflows/
```

## 2. Path inventory

The table records the purpose, the state and the owner of each path. `Status` is `exists` when the path is tracked in the repository at version 0.0.3 and `planned` when the path is reserved and not yet created.

| Path | Purpose | Status | Owning spec / doc |
| --- | --- | --- | --- |
| `README.md` | Project overview, specification table and links to the project documents | exists | Repository entry; [THEMIS-INDEX-001] |
| `LICENSE` | Apache License 2.0 text, kept verbatim | exists | This document §7 |
| `CONTRIBUTING.md` | How to propose, write, commit and push a change | exists | [GOVERNANCE.md]; this document §6 |
| `CODE_OF_CONDUCT.md` | Community standards and enforcement | exists | [GOVERNANCE.md] |
| `SECURITY.md` | How to report a vulnerability | exists | [GOVERNANCE.md] |
| `GOVERNANCE.md` | Roles, decision process and versioning policy | exists | [THEMIS-INDEX-001 §6] |
| `CHANGELOG.md` | Notable changes in each release under `Unreleased` and per version | exists | `spec/compatibility/versioning-policy.md` |
| `NOTICE` | Copyright, attribution and trademark notice | exists | This document §7; [THEMIS-IP-OWNERSHIP-POLICY-001] |
| `policy/` | Ecosystem policies: IP ownership, licensing, exclusive publishing, trademark, contribution and governance | exists | [policy/README.md](../policy/README.md) |
| `.gitignore` | Excludes local working material and worktree checkouts | exists | This document §5 |
| `spec/documentation-index.md` | Document inventory, authority mapping, decision register and compatibility rules | exists | THEMIS-INDEX-001 |
| `spec/language/themis-language-design-spec.md` | Language semantics and the repository layout proposal | exists | THEMIS-LANG-LDS-001 §21 |
| `spec/architecture/themis-architecture-spec.md` | System architecture, compiler, TIR, execution and agent interface | exists | THEMIS-ARCH-LANG-001 |
| `spec/assurance/themis-assurance-spec.md` | Verification obligations, assurance statuses, claims, evidence and promotion | exists | THEMIS-ASSURANCE-SPEC-001 |
| `spec/translation/themis-translation-spec.md` | Translator profiles, claim schemas, TCTL and review workflow | exists | THEMIS-TRANSLATION-SPEC-001 |
| `spec/compatibility/versioning-policy.md` | Version bump, release tag, changelog and compatibility rules | exists | THEMIS-VERSION-001 |
| `spec/grammar/` | V1 grammar artifact | planned | THEMIS-LANG-LDS-001 §3.4 |
| `spec/tir/` | TIR schema companion artifact | planned | THEMIS-ARCH-LANG-001 §7.1; decision D-10 |
| `spec/tctl/terminology-registry.json` | TCTL terminology registry | exists | THEMIS-TRANSLATION-SPEC-001 §8.2; decision D-20 |
| `docs/landing.md` | Public landing page: what Themis Lang is, what can be read today and where to start | exists | This document; THEMIS-INDEX-001 §1.2 |
| `docs/feature-roadmap.md` | Public feature roadmap in user language, with the source for each row | exists | This document; THEMIS-INDEX-001 §1.2 |
| `docs/technical-roadmap.md` | Public technical roadmap: stage gates, decision gate counts and planning links | exists | This document; THEMIS-INDEX-001 §1.2 |
| `docs/documentation-style.md` | Documentation style standard for public documentation | exists | THEMIS-DOC-STYLE-001 |
| `docs/repo-organization.md` | This document: repository layout, naming, companion artifacts and change workflow | exists | This document |
| `docs/plan/` | Planning documents for delivery, verification, grammar experiments, open decisions and risks | exists | Planning documents; non-normative |
| `docs/design/` | Design drafts that feed OPEN decisions, including the TIR schema draft and the claim and evidence schema draft | exists | Design drafts; non-normative |
| `brand/` | Visual identity assets, brand guidelines and the product-family lockup generator | exists | [brand/README.md](../brand/README.md) |
| `scripts/check-docs.py` | Mechanical documentation checker | exists | THEMIS-DOC-STYLE-001 §7; this document §8 |
| `scripts/check-dco.py` | DCO 1.1 sign-off checker for a commit range | exists | [THEMIS-CONTRIBUTION-POLICY-001]; this document §8 |
| `.github/workflows/` | Continuous integration workflows, including the `docs-check` and `dco` workflows | exists | This document §8 |
| `.github/workflows/dco.yml` | `dco` workflow: checks the DCO 1.1 sign-off on every pull request | exists | [THEMIS-CONTRIBUTION-POLICY-001]; this document §8 |
| `compiler/` | Compiler driver and pipeline | planned | THEMIS-ARCH-LANG-001 §5.4; §6 |
| `parser/` | Parser for the Agent-Native Source (ANS) grammar | planned | THEMIS-ARCH-LANG-001 §5.2 |
| `semantic/` | Name resolution, type checking and semantic analysis | planned | THEMIS-ARCH-LANG-001 §5.3 |
| `verifier/` | Independent verifier | planned | THEMIS-ASSURANCE-SPEC-001 §5; THEMIS-ARCH-LANG-001 §5.5 |
| `backends/llvm/` | LLVM bootstrap backend | planned | THEMIS-ARCH-LANG-001 §6.1; decision L-07 |
| `runtime/` | Native runtime, verified VM and runtime supervisor | planned | THEMIS-ARCH-LANG-001 §5.9; §8 |
| `std/` | Standard library | planned | THEMIS-LANG-LDS-001 §11 |
| `tools/agent-api/` | Typed agent APIs and agent-native tooling | planned | THEMIS-LANG-LDS-001 §13; THEMIS-ARCH-LANG-001 §5.1 |
| `tools/translator/` | Read-only translators | planned | THEMIS-TRANSLATION-SPEC-001 §2; §4 |
| `tools/diagnostics/` | Diagnostic tooling and the diagnostic code registry | planned | THEMIS-ARCH-LANG-001 §23.1 OD-11; decision D-12 |
| `tests/` | Grammar, semantic, ownership, effects, concurrency, assurance, translation and agent-benchmark test suites | planned | THEMIS-LANG-LDS-001 §20; THEMIS-ASSURANCE-SPEC-001 §15; THEMIS-ARCH-LANG-001 §5.6 |
| `tests/verify/` | Independent TIR verifier conformance suite (`tir-verify` ruleset `themis-verify.obligations.v3`): tracked canonical TIR fixtures, runner, deterministic RESULTS, feature map | exists | THEMIS-ASSURANCE-SPEC-001 §15; WP-32 |
| `examples/` | Illustrative and conformance examples | planned | THEMIS-LANG-LDS-001 §17 |

## 3. Naming conventions

These conventions apply to every tracked path. A convention marked proposed or OPEN is not fixed and is recorded with the project owner in §10.

- Use lowercase kebab-case for every directory name and file name: lowercase ASCII letters, digits and single hyphens. Examples: `docs/repo-organization.md`, `spec/tir/`, `scripts/check-docs.py`.
- Specification file names are versionless. The version lives in the metadata header of the document, and a new version replaces the file content in place instead of adding a suffix to the name. For example, `themis-language-design-spec.md` carries `**Version:** 0.0.1` in its header; do not add `-v0.2` to the name.
- Document IDs are immutable. Each specification has one Document ID: `THEMIS-LANG-LDS-001`, `THEMIS-ARCH-LANG-001`, `THEMIS-ASSURANCE-SPEC-001`, `THEMIS-TRANSLATION-SPEC-001`, `THEMIS-INDEX-001` and `THEMIS-VERSION-001`. An ID identifies the document for its lifetime: it does not change when the version changes, and it is not reused after the document is retired.
- Cross-references use the form `[<Document ID> §<n>]`, with a version added when the target is not at the current release-set version ([THEMIS-INDEX-001 §0]).
- Decision identifiers are issued by the owning register only: `L-nn`, `X-nn`, `O-nn` and `D-nn` in [THEMIS-INDEX-001 §3]; language-domain values stay in [THEMIS-LANG-LDS-001 §18]. A companion document uses its own code prefix and does not reissue a register identifier.
- Commit subject lines use Conventional Commits in English with an imperative mood and lowercase text under about 72 characters. Allowed prefixes include `docs:`, `chore:`, `spec:`, `feat:`, `fix:` and `test:`.
- Branch names use lowercase kebab-case with an area prefix in the form `<area>/<topic>` (proposed; see REPO-Q-03).
- Normative documents use the five-field metadata header: Document ID, Version, Status, Date and Authority.
- Test and source file names for the V1 implementation are not fixed. The planned convention is lowercase kebab-case with an area prefix and one file per test subject (see REPO-Q-07).

| Element | Convention | Example | Status |
| --- | --- | --- | --- |
| Directory and file names | lowercase kebab-case | `docs/repo-organization.md` | fixed |
| Specification file names | versionless; version in the metadata header | `themis-language-design-spec.md` | fixed |
| Document ID | immutable, form `THEMIS-<AREA>-<NNN>` | `THEMIS-LANG-LDS-001` | fixed |
| Cross-references | `[<Document ID> §<n>]` | `[THEMIS-INDEX-001 §3]` | fixed |
| Decision identifiers | issued by the owning register | `D-10`, `L-07` | fixed |
| Commit messages | Conventional Commits, English, imperative mood | `docs: add repository layout and path inventory` | fixed |
| Branch names | `<area>/<topic>`, lowercase kebab-case | `docs/repo-organization` | proposed (REPO-Q-03) |
| Metadata header | Document ID, Version, Status, Date, Authority | `**Version:** 0.0.1` | fixed for normative documents |
| Test and source file names | lowercase kebab-case, area prefix | not fixed | OPEN (REPO-Q-07) |

## 4. Companion normative artifacts

The companion normative artifacts required by the specification set are recorded in [THEMIS-INDEX-001 §1.1]. The table restates the owning specification, the location and the state of each artifact; the owning specification remains the authority for its content.

| Artifact | Owning spec | Location | Owner | Status |
| --- | --- | --- | --- | --- |
| V1 grammar artifact | THEMIS-LANG-LDS-001 §3.4 | `spec/grammar/` | Language Design | planned; file format and file names OPEN |
| TIR schema companion artifact | THEMIS-ARCH-LANG-001 §7.1 | `spec/tir/` | Architecture | published (THEMIS-TIR-SCHEMA-001, schema version 0.0.5, canonical form version 0.0.5); publication and version-bump procedure decided by D-10 (record DR-ARCH-D10); work package WP-05 |
| TCTL terminology registry | THEMIS-TRANSLATION-SPEC-001 §8.2 and §15 | `spec/tctl/terminology-registry.json` | Translation | published at the location above (`schema_version` 0.0.2); path, owner, versioning, changelog and deprecation fixed by record DR-TRL-D20 |
| V1 package manifest and lock record schema | THEMIS-ARCH-LANG-001 §13 | not yet published | Architecture | schema decided by D-09 (record DR-ARCH-D09); artifact not yet published (WP-20) |
| Promotion policy schema and decision record | THEMIS-ASSURANCE-SPEC-001 §17.1 | not yet published | Assurance | schema and audit location decided by D-08 (record DR-ASR-D08); artifact not yet published (WP-18) |
| TCB and assumption records | THEMIS-ASSURANCE-SPEC-001 §11; §12 | not yet published | Assurance | composition per profile decided by D-06 (record DR-ASR-D06); artifact not yet published (WP-16) |
| Claim and evidence schemas | THEMIS-ASSURANCE-SPEC-001 §7; §8; THEMIS-TRANSLATION-SPEC-001 §5 | design draft `docs/design/claim-evidence-schema-draft.md` | Assurance and Translation | serialization decided by D-19 (record DR-TRL-D19); artifact not yet published (WP-17) |
| Diagnostic schema and code registry | THEMIS-ARCH-LANG-001 §23.1 OD-11 | `spec/diagnostics/` | Architecture and Language Design | decided by D-12 (record DR-LDS-D12); published as THEMIS-DIAG-REG-001 (version 0.0.2, diagnostics `schema_version` 1.1, registry version 0.0.2) |

A companion artifact is not one of the six documents of the normative inventory. When a companion artifact lands, record its path here and in [THEMIS-INDEX-001 §1.1], and keep its version in its own header or schema field. A design draft under `docs/design/` is an input to an OPEN decision and is not normative until the owning specification records the decision.

## 5. Public and local-only material

- The repository is public. Every tracked file must be publishable as it stands: written in English, with no personal names, personal file paths, machine names, account identifiers or credentials.
- Secrets and credentials do not go into tracked files or commit messages. A tracked document names the environment variable or the secret store, not the value.
- `.gitignore` excludes local working material and worktree checkouts from version control. Local working material is non-normative material on a local disk that is not tracked in the repository ([THEMIS-INDEX-001 §1]; decision X-12).
- A worktree is a checkout of the repository created for one branch of work. A worktree checkout sits outside the tracked paths and is not committed.
- When local working material becomes a requirement, publish it as a tracked file at the path that owns the subject, and record the owner in the path inventory.
- Check every staged file for publishability before you commit it. Use `git status --short` and `git diff --cached --stat` to confirm the tracked set.

| Material | Tracked | Rule |
| --- | --- | --- |
| Specification documents and companion artifacts | yes, under `spec/` | Publishable, English, metadata header, owner recorded in the Index |
| Supporting documents | yes, under `docs/` | Publishable, English, style standard applied |
| Root project documents | yes, at the repository root | Publishable, English |
| Repository checks and workflows | yes, under `scripts/` and `.github/workflows/` | Publishable, English, SPDX header for source files |
| Local working material | no, excluded by `.gitignore` | Non-normative; never quoted as a requirement |
| Worktree checkouts | no, excluded by `.gitignore` | One worktree per task; removed after merge |
| Credentials and secret values | never | Name the variable and its storage location only |

## 6. Branch, worktree and commit workflow

The workflow uses one git worktree and one branch per task so that parallel work does not collide on the same checkout. [CONTRIBUTING.md](../CONTRIBUTING.md) states the same rules for contributors.

1. Update `main` and create a worktree from `main`: `git worktree add <path> -b <branch>`.
2. Work and commit inside that worktree. Do not commit on another task's worktree or branch.
3. Make micro-commits as the change takes shape. A micro-commit is one small, complete change: one idea, one file group and one outcome.
4. Run the documentation check before each commit: `python3 scripts/check-docs.py`.
5. Merge the branch into `main` and push `main` when the task is complete and the checks pass.
6. Remove the worktree and delete the branch after the merge: `git worktree remove <path>`, then `git branch -d <branch>`.

Micro-commits:

- Write the commit message in English and use Conventional Commits prefixes: `docs:`, `chore:`, `spec:`, `feat:`, `fix:`, `test:`.
- Use the imperative mood in a lowercase subject under about 72 characters: `docs: add security policy`.
- Keep one change per commit. Split a rename, a content change and a wording fix into separate commits.
- Do not mix unrelated changes in one commit.
- Do not amend a commit that has been pushed. Add a new commit instead.

Push to `main`:

- Merge the task branch into `main` and push `main` regularly, after a task or an integration merge completes and the checks pass. Do not hold finished work on a local branch.
- Merge fast-forward into `main` when `main` has not moved: `git merge --ff-only <branch>`. When another merge has moved `main`, integrate on the branch, rerun the checks and merge again.
- An integration merge combines finished task branches into `main` and pushes `main` once after the checks pass.
- Never force-push `main` and never rewrite history that others have pulled. Resolve conflicts locally on the branch before the merge.
- An external contributor without write access sends a pull request. A maintainer reviews and merges the pull request under [GOVERNANCE.md](../GOVERNANCE.md) (proposed; see REPO-Q-08).

| Step | Command or action | Rule |
| --- | --- | --- |
| Create the worktree | `git worktree add <path> -b <branch>` from `main` | One worktree and one branch per task |
| Work | Edit files inside the worktree | No commits on another task's worktree |
| Commit | `git add <paths>`, then `git commit -m "<type>: <summary>"` | One micro-commit per small change; Conventional Commits in English |
| Check | `python3 scripts/check-docs.py` | Run from the repository root before the commit |
| Merge | `git merge --ff-only <branch>` into `main` | Fast-forward when `main` has not moved |
| Push | `git push origin main` after the merge | Push regularly; no force-push on `main` |
| Clean up | `git worktree remove <path>`, then `git branch -d <branch>` | Remove the worktree and the branch after the merge |
| External contribution | Pull request against `main` | Reviewed by a maintainer (proposed) |

## 7. License and headers

- The repository license is the Apache License 2.0, in the root `LICENSE` file. The file keeps the upstream license text verbatim; do not edit its wording or formatting.
- The SPDX identifier for the license is `Apache-2.0`. [README.md](../README.md) and [CONTRIBUTING.md](../CONTRIBUTING.md) record the same license.
- Source code files for the V1 implementation use the one-line SPDX header in the comment syntax of the file's language, for example `# SPDX-License-Identifier: Apache-2.0` at the top of a Python script (proposed; see REPO-Q-06).
- Documentation does not carry a license header. A specification document uses its metadata header instead; Markdown files under `docs/` and `spec/` carry no SPDX line.
- At version 0.0.3 the repository has a root `NOTICE` file that records the copyright, attribution and trademark notice. The file follows the owner decision recorded in [NOTICE](../NOTICE) and the [IP ownership policy](../policy/THEMIS-IP-OWNERSHIP-POLICY.md).
- A contributor signs off every commit under the DCO 1.1 and retains the copyright of their contribution. The inbound license is the Apache License 2.0 ([CONTRIBUTING.md](../CONTRIBUTING.md); [contribution policy](../policy/THEMIS-CONTRIBUTION-POLICY.md)).

| File class | License header | Status |
| --- | --- | --- |
| `LICENSE` | Apache License 2.0 text, verbatim | exists |
| `README.md`, `CONTRIBUTING.md` | License statement in prose; no SPDX line | exists |
| Specification documents and metadata-header documents | Metadata header; no SPDX line | fixed |
| Documents under `docs/` | No SPDX line | fixed |
| Future source files under `compiler/`, `parser/`, `semantic/`, `verifier/`, `backends/`, `runtime/`, `std/`, `tools/`, `tests/` and `scripts/` | One-line SPDX `Apache-2.0` header | planned (REPO-Q-06) |
| `NOTICE` | Copyright, attribution and trademark notice; no SPDX line | exists |

## 8. Checks and automation

- Run `python3 scripts/check-docs.py` from the repository root before you commit a documentation change. Exit code 0 means that the mechanical checks pass.
- The GitHub workflow `docs-check` under `.github/workflows/` runs the same checker on every pull request and reports one status check named `docs-check`.
- The GitHub workflow `dco` under `.github/workflows/dco.yml` runs `python3 scripts/check-dco.py` on every pull request and checks the `Signed-off-by` trailer of every commit in the pull request.
- The documentation checker keeps the rules below; the DCO check is a separate script and workflow.
- The documentation checker implements twelve rules: `spec-metadata` (metadata fields of every file under `spec/`, including the `0.y.z` version), `spec-filename` (no version suffix in a specification file name), `banned-patterns` (internal and non-English text markers), `tracked-ignored` (no tracked file matched by the ignore rules), `relative-links` (every relative Markdown link resolves), `documentation-index` (the Document inventory of the Documentation Index lists existing `spec/` paths), `release-set-version` (release-set spec headers, index version and release-set line agree), `decision-register` (decision records match the index decision register), `changelog-entry` (CHANGELOG.md carries an entry for the index version), `reference-links` (reference-style definitions and usages resolve), `public-pages-release-set` (public page release-set headers match the release-set version) and `repository-layout` (every tracked layout path of record in §1.1 has at least one tracked file; the rule fails when the §1.1 list is missing or empty).
- A reviewer verifies the rules that a script cannot decide: voice, actor, scope, accuracy, terminology fit and inclusive language.
- Checks that the script does not implement, such as heading order, code-span usage, terminology-registry coverage and cross-reference syntax, are reviewer checklist items in `docs/documentation-style.md` §6 and proposed extensions to the checker (decision D-28).
- A check that a script cannot decide is recorded as a warning or as an open question, not as an error.
- At version 0.0.9, `scripts/check-docs.py`, `scripts/check-dco.py` and the `docs-check` and `dco` workflows exist and run. The `docs-check` workflow is a required status check on `main` (resolved; REPO-Q-04).

| Check | Command or workflow | Runs on | Status |
| --- | --- | --- | --- |
| Mechanical documentation checks | `python3 scripts/check-docs.py` | Local change, before commit | exists |
| Continuous integration | Workflow `docs-check` | Pull request; status check `docs-check` | exists |
| DCO sign-off | `python3 scripts/check-dco.py`; workflow `dco` | Local change, before commit; pull request | exists |
| Publishability | `git status --short`, `git diff --cached --stat` | Staged files, before commit | manual |
| Review checklist | Checklist in `docs/documentation-style.md` | Documentation change | exists |
| Test suites | Tests under `tests/` | Pull request | planned (V1) |

## 9. Related documents

- [Documentation Index](../spec/documentation-index.md) ([THEMIS-INDEX-001]): document inventory, authority mapping, decision register, companion artifacts in §1.1 and compatibility rules.
- [Language Design Specification](../spec/language/themis-language-design-spec.md) ([THEMIS-LANG-LDS-001]): §3.4 grammar artifact, §13 agent-native tooling, §20 acceptance criteria and §21 repository layout proposal.
- [Architecture Specification](../spec/architecture/themis-architecture-spec.md) ([THEMIS-ARCH-LANG-001]): §5 component responsibilities, §6 compiler architecture, §7.1 TIR schema and §8 execution architecture.
- [Assurance Specification](../spec/assurance/themis-assurance-spec.md) ([THEMIS-ASSURANCE-SPEC-001]): §7 claim model, §8 evidence model, §15 test assurance and §17 promotion policy.
- [Translation Specification](../spec/translation/themis-translation-spec.md) ([THEMIS-TRANSLATION-SPEC-001]): §5 claim schema, §8 TCTL, §8.2 terminology registry and §15 open decisions.
- [README.md](../README.md): project overview and the specification table.
- [CONTRIBUTING.md](../CONTRIBUTING.md): contribution process and the worktree, micro-commit and push rules.
- [GOVERNANCE.md](../GOVERNANCE.md): roles, decision process and versioning policy.
- [NOTICE](../NOTICE): copyright, attribution and trademark notice.
- [policy/README.md](../policy/README.md): index of the ecosystem policies (IP ownership, licensing, exclusive publishing, trademark, contribution and governance).
- `docs/documentation-style.md` (THEMIS-DOC-STYLE-001): writing, formatting and review rules for public documentation.
- `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001): version bump, release tags and compatibility records.

## 10. Open items for the project owner

- **REPO-Q-01** — Should `docs/repo-organization.md` be listed in the Documentation Index as a companion document, and does it receive a fixed Document ID? This Draft carries no Document ID.
- **REPO-Q-02** — Should the Index record `docs/plan/` and `docs/design/` as non-normative directories, and name the supporting documents `docs/documentation-style.md` and `docs/repo-organization.md` in the inventory?
- **REPO-Q-03** — Confirm the branch name convention `<area>/<topic>` in lowercase kebab-case. Should a task branch be deleted before a release tag, or kept until the release closes?
- **REPO-Q-04** — answered: `docs-check` is a required status check on `main`.
- **REPO-Q-05** — answered by the project owner: the repository adds a `NOTICE` file (see [NOTICE](../NOTICE); [policy/THEMIS-IP-OWNERSHIP-POLICY.md](../policy/THEMIS-IP-OWNERSHIP-POLICY.md)).
- **REPO-Q-06** — Confirm the SPDX header rule: one line `SPDX-License-Identifier: Apache-2.0` in every future source file, in the comment syntax of the language, and no SPDX line in documents. Should generated files carry a generated-file header as well?
- **REPO-Q-07** — Confirm the naming convention for future test and source files, for example one file per test subject with an area prefix. The convention is OPEN in this version.
- **REPO-Q-08** — Confirm that finished work is merged fast-forward into a single `main` branch and pushed regularly, with no long-lived branches, and that external contributions arrive as pull requests.
- **REPO-Q-09** — Confirm that continuous integration runs as GitHub Actions under `.github/workflows/`, and whether the workflow file name and the required check name are fixed as `docs-check`.

## 11. Revision history

| Version | Date | Change |
| --- | --- | --- |
| 0.0.1 | 29 December 2026 | Initial draft: purpose and scope, repository layout, path inventory, naming conventions, companion normative artifacts, public and local-only material, branch, worktree and commit workflow, license and headers, checks and automation, related documents and open items. |
| 0.0.2 | 29 December 2026 | Align repository organization with the ecosystem policies: NOTICE, policy/, DCO check. |
| 0.0.3 | 29 December 2026 | Add the public landing page and the feature and technical roadmaps to the layout and the path inventory; align the specification set version reference to 0.0.16. |
| 0.0.4 | 29 December 2026 | Align the specification set version reference to 0.0.17. |
| 0.0.5 | 29 December 2026 | Align the specification set version reference to 0.0.18. |
| 0.0.6 | 29 December 2026 | Align the specification set version reference to 0.0.19. |
| 0.0.7 | 29 December 2026 | Align the specification set version reference to 0.0.20. |
| 0.0.8 | 29 December 2026 | Align the specification set version reference to 0.0.21; record the closure of D-20 for the TCTL terminology registry. |
| 0.0.9 | 30 December 2026 | Replace the OPEN wording for the companion artifacts in §4 with the decision records and publication status (TIR schema published under `spec/tir/`, D-10; manifest and lock record, D-09; promotion policy and decision record, D-08; TCB and assumption records, D-06; claim and evidence schemas, D-19; diagnostic schema and code registry published under `spec/diagnostics/`, D-12); record `docs-check` as a required status check on `main` (§8, REPO-Q-04); align the specification set version reference to 0.0.36. No decision changed. |
| 0.0.10 | 31 December 2026 | Reconcile the layout with the tracked tree: new §1.1 records the tracked layout of record (`compiler/crates/<crate>` cargo workspace, `std/`, `tests/<suite>` conformance suites, `spec/` companion artifact directories) and the mapping from the [THEMIS-LANG-LDS-001 §21] proposal names, and carries the path list read by the `repository-layout` rule of `scripts/check-docs.py`; §1 states that §1.1 governs where a §21 proposal name and a tracked path differ; §8 states the twelve rules of the checker, including `repository-layout`. No normative specification changed. |
| 0.0.11 | 1 January 2027 | Align the specification set version reference in §0 to 0.1.0 (the 0.1.0 V1 release-set milestone; the reference was stale at 0.0.36). No normative specification changed. |
| 0.0.12 | 1 January 2027 | Add the `tests/verify/` independent TIR verifier conformance suite (WP-32) to the §1.1 mapping and to the §2 path inventory. It enters the §1.1 tracked layout path list when the suite is committed. No normative specification changed. |
| 0.0.13 | 1 January 2027 | Release set 0.3.0: record the post-V1 expansion layout paths in §1.1 and §2: the `spec/lsp/`, `spec/registry/` and `spec/distributed/` companion artifact directories; the `compiler/crates/registry/`, `compiler/crates/dist/` and `compiler/crates/post/` crates; and the `tests/registry/`, `tests/distributed/`, `tests/post-v1/`, `tests/effect-handlers/`, `tests/detached-tasks/`, `tests/ifc/`, `tests/refinement/`, `tests/specialization/` and `tests/selfhost/` conformance suites. No normative specification changed. |
