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
