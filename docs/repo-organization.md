# Themis Lang Repository Organization and Workflow

**Status:** Draft — 0.0.1  
**Version:** 0.0.1  
**Date:** 29 December 2026  
**Authority:** Working agreement for the organization of the public Themis Lang repository and for the change workflow. This document is non-normative. It does not define language semantics, the TIR schema, assurance statuses, translator profiles or TCTL rules; those authorities belong to the specifications named in the [Documentation Index](spec/documentation-index.md).

## 0. Purpose and scope

This document describes how the public Themis Lang repository is laid out and how a change moves from a worktree to `main`. The repository is public, is licensed under the Apache License 2.0, and its specification set is at version 0.0.1.

The entry point to the project is the [Documentation Index](spec/documentation-index.md). It records the document inventory, the authority mapping, the consolidated decision register and the compatibility rules. Read the Index before this document.

This document covers:

- The repository layout, the paths and the owner of each path.
- Naming conventions for files, identifiers, branches and commit messages.
- The companion normative artifacts and their owning specifications.
- The rule that every tracked file must be publishable.
- The branch, worktree, commit and push workflow.
- The license, the planned SPDX headers and the automated documentation checks.

This document does not cover:

- Language semantics, the TIR schema, assurance statuses or TCTL rules.
- The decision process for changing a DECIDED item; [GOVERNANCE.md](GOVERNANCE.md) and [THEMIS-INDEX-001 §6] own that process.
- Release numbering and compatibility records; `spec/compatibility/versioning-policy.md` owns that policy (planned).

Material that is not published in this repository does not define requirements ([THEMIS-INDEX-001 §1]; decision X-12).

## 1. Repository layout

The tree below shows the repository layout. Paths marked `# planned` follow the repository layout proposal in [THEMIS-LANG-LDS-001 §21] and the directory entries recorded in the [Documentation Index](spec/documentation-index.md) §1.1. At version 0.0.1, the repository tracks the root files, the five specification documents and this document.

```text
themis-lang/
  README.md
  LICENSE
  CONTRIBUTING.md
  CODE_OF_CONDUCT.md
  SECURITY.md
  GOVERNANCE.md
  CHANGELOG.md
  .gitignore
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
      versioning-policy.md          # planned
    grammar/                        # planned (grammar artifact)
    tir/                            # planned (TIR schema companion artifact)
    tctl/
      terminology-registry.json     # planned (TCTL terminology registry)
  docs/
    documentation-style.md          # planned (documentation style standard)
    repo-organization.md
    plan/                           # planned (planning documents)
    design/                         # planned (design drafts)
  scripts/
    check-docs.py                   # planned
  .github/
    workflows/                      # planned (docs-check)
  compiler/                         # planned
  parser/                           # planned
  semantic/                         # planned
  verifier/                          # planned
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
  examples/                         # planned
```

`spec/` holds the normative specification set and its companion normative artifacts. `docs/` holds supporting documents: the documentation style standard, this document, planning documents under `docs/plan/` and design drafts under `docs/design/`. A supporting document is non-normative unless the owning specification or the Index records otherwise. `scripts/` holds repository checks. `.github/workflows/` holds continuous integration workflows. The directories listed in [THEMIS-LANG-LDS-001 §21] for the compiler, verifier, runtime, standard library, tools, tests and examples are reserved for the V1 implementation.

## 2. Path inventory

The table records the purpose, the state and the owner of each path. `Status` is `exists` when the path is tracked in the repository at version 0.0.1 and `planned` when the path is reserved and not yet created.

| Path | Purpose | Status | Owning spec / doc |
| --- | --- | --- | --- |
| `README.md` | Project overview, specification table and links to the project documents | exists | Repository entry; [THEMIS-INDEX-001] |
| `LICENSE` | Apache License 2.0 text, kept verbatim | exists | This document §7 |
| `CONTRIBUTING.md` | How to propose, write, commit and push a change | exists | [GOVERNANCE.md]; this document §6 |
| `CODE_OF_CONDUCT.md` | Community standards and enforcement | exists | [GOVERNANCE.md] |
| `SECURITY.md` | How to report a vulnerability | exists | [GOVERNANCE.md] |
| `GOVERNANCE.md` | Roles, decision process and versioning policy | exists | [THEMIS-INDEX-001 §6] |
| `CHANGELOG.md` | Notable changes in each release under `Unreleased` and per version | exists | `spec/compatibility/versioning-policy.md` (planned) |
| `.gitignore` | Excludes local working material and worktree checkouts | exists | This document §5 |
| `spec/documentation-index.md` | Document inventory, authority mapping, decision register and compatibility rules | exists | THEMIS-INDEX-001 |
| `spec/language/themis-language-design-spec.md` | Language semantics and the repository layout proposal | exists | THEMIS-LANG-LDS-001 §21 |
| `spec/architecture/themis-architecture-spec.md` | System architecture, compiler, TIR, execution and agent interface | exists | THEMIS-ARCH-LANG-001 |
| `spec/assurance/themis-assurance-spec.md` | Verification obligations, assurance statuses, claims, evidence and promotion | exists | THEMIS-ASSURANCE-SPEC-001 |
| `spec/translation/themis-translation-spec.md` | Translator profiles, claim schemas, TCTL and review workflow | exists | THEMIS-TRANSLATION-SPEC-001 |
| `spec/compatibility/versioning-policy.md` | Version bump, release tag, changelog and compatibility rules | planned | THEMIS-VERSION-001 |
| `spec/grammar/` | V1 grammar artifact | planned | THEMIS-LANG-LDS-001 §3.4 |
| `spec/tir/` | TIR schema companion artifact | planned | THEMIS-ARCH-LANG-001 §7.1; decision D-10 |
| `spec/tctl/terminology-registry.json` | TCTL terminology registry | planned | THEMIS-TRANSLATION-SPEC-001 §8.2; decision D-20 |
| `docs/documentation-style.md` | Documentation style standard for public documentation | planned | THEMIS-DOC-STYLE-001 |
| `docs/repo-organization.md` | This document: repository layout, naming, companion artifacts and change workflow | exists | This document |
| `docs/plan/` | Planning documents for delivery, verification, grammar experiments, open decisions and risks | planned | Planning documents; non-normative |
| `docs/design/` | Design drafts that feed OPEN decisions, including the TIR schema draft and the claim and evidence schema draft | planned | Design drafts; non-normative |
| `scripts/check-docs.py` | Mechanical documentation checker | planned | THEMIS-DOC-STYLE-001 §7; this document §8 |
| `.github/workflows/` | Continuous integration workflows, including the `docs-check` workflow | planned | This document §8 |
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
| `examples/` | Illustrative and conformance examples | planned | THEMIS-LANG-LDS-001 §17 |

## 3. Naming conventions

These conventions apply to every tracked path. A convention marked proposed or OPEN is not fixed and is recorded with the project owner in §10.

- Use lowercase kebab-case for every directory name and file name: lowercase ASCII letters, digits and single hyphens. Examples: `docs/repo-organization.md`, `spec/tir/`, `scripts/check-docs.py`.
- Specification file names are versionless. The version lives in the metadata header of the document, and a new version replaces the file content in place instead of adding a suffix to the name. For example, `themis-language-design-spec.md` carries `**Version:** 0.0.1` in its header; do not add `-v0.2` to the name.
- Document IDs are immutable. Each specification has one Document ID: `THEMIS-LANG-LDS-001`, `THEMIS-ARCH-LANG-001`, `THEMIS-ASSURANCE-SPEC-001`, `THEMIS-TRANSLATION-SPEC-001` and `THEMIS-INDEX-001`. An ID identifies the document for its lifetime: it does not change when the version changes, and it is not reused after the document is retired.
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
| TIR schema companion artifact | THEMIS-ARCH-LANG-001 §7.1 | `spec/tir/` | Architecture | planned; publication and version-bump procedure OPEN (D-10) |
| TCTL terminology registry | THEMIS-TRANSLATION-SPEC-001 §8.2 | `spec/tctl/terminology-registry.json` | Translation | planned; path, owner and versioning convention OPEN (D-20) |
| V1 package manifest and lock record schema | THEMIS-ARCH-LANG-001 §13 | not chosen | Architecture | schema OPEN (D-09) |
| Promotion policy schema and decision record | THEMIS-ASSURANCE-SPEC-001 §17.1 | not chosen | Assurance | schema and audit location OPEN (D-08) |
| TCB and assumption records | THEMIS-ASSURANCE-SPEC-001 §11; §12 | not chosen | Assurance | composition per profile OPEN (D-06) |
| Claim and evidence schemas | THEMIS-ASSURANCE-SPEC-001 §7; §8; THEMIS-TRANSLATION-SPEC-001 §5 | design draft `docs/design/claim-evidence-schema-draft.md` (planned) | Assurance and Translation | serialization OPEN (D-19) |
| Diagnostic schema and code registry | THEMIS-ARCH-LANG-001 §23.1 OD-11 | not chosen | Architecture and Language Design | schema OPEN (D-12) |

A companion artifact is not one of the five documents of the normative inventory. When a companion artifact lands, record its path here and in [THEMIS-INDEX-001 §1.1], and keep its version in its own header or schema field. A design draft under `docs/design/` is an input to an OPEN decision and is not normative until the owning specification records the decision.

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
