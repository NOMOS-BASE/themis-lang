# Themis Lang

**Release set:** 0.0.43
**Updated:** 31 December 2026

Themis Lang is an agent-native programming language and software assurance system. AI agents write source in Agent-Native Source (ANS); a compiler lowers it to versioned canonical TIR (Themis Intermediate Representation); an independent verifier establishes bounded assurance claims; and an independent policy engine controls promotion.

Themis Lang is a specification-first project. This repository holds the normative specification set, the consolidated decision register, the supporting plans, and the Stage A and Stage B compiler crates under `compiler/crates/` with their conformance suites under `tests/`, including the TIR (Themis Intermediate Representation) schema artifact under [`spec/tir/`](../spec/tir/themis-tir-schema.md) at schema version 0.0.7 (49 positive and 32 negative fixtures) and the TIR round-trip suite under [`tests/tir/`](../tests/tir/RESULTS.md), the diagnostics schema and code registry under [`spec/diagnostics/`](../spec/diagnostics/themis-diagnostics-registry.md) at diagnostics schema version 1.2 and registry version 0.0.4 (120 codes across 13 categories) with schema `1.2` emitters under `compiler/crates/diag/` and lossless LSP 3.17 and SARIF 2.1.0 adapters under `compiler/crates/diag-adapt/` and the diagnostics conformance suite under [`tests/diagnostics/`](../tests/diagnostics/RESULTS.md), the V1 grammar artifact under [`spec/grammar/`](../spec/grammar/themis-grammar-v1.md) at version 0.0.38 (grammar v1.1 part 2), the independent verifier `themis-verify` (`tir-verify` 0.1.0) under `compiler/crates/verify/` with its release record under [`docs/design/verifier-release-record.md`](design/verifier-release-record.md), and the ownership, effects and errors conformance suites under [`tests/ownership/`](../tests/ownership/RESULTS.md), [`tests/effects/`](../tests/effects/RESULTS.md) and [`tests/errors/`](../tests/errors/RESULTS.md). There is no backend and no complete virtual machine or runtime yet.

## What you can read today

The release set at version 0.0.43 contains six normative documents:

- [Language Design Specification](../spec/language/themis-language-design-spec.md) (THEMIS-LANG-LDS-001) — source syntax, types, memory, effects and concurrency.
- [Architecture Specification](../spec/architecture/themis-architecture-spec.md) (THEMIS-ARCH-LANG-001) — components, compiler, TIR, execution and agent interface.
- [Assurance Specification](../spec/assurance/themis-assurance-spec.md) (THEMIS-ASSURANCE-SPEC-001) — verification obligations, assurance statuses, claims, evidence and promotion.
- [Translation Specification](../spec/translation/themis-translation-spec.md) (THEMIS-TRANSLATION-SPEC-001) — translator profiles, claim schemas, Themis Controlled Technical Language (TCTL) and human review.
- [Documentation Index](../spec/documentation-index.md) (THEMIS-INDEX-001) — document authority, decision register and compatibility rules.
- [Versioning Policy](../spec/compatibility/versioning-policy.md) (THEMIS-VERSION-001) — version bumps, release tags and compatibility records.

The repository also publishes the ecosystem policies under [`policy/`](../policy/README.md), the decision records under [`docs/decisions/`](decisions/README.md), the planning documents under [`docs/plan/`](plan/build-plan.md), the V1 grammar artifact under [`spec/grammar/`](../spec/grammar/themis-grammar-v1.md), the diagnostics schema and code registry under [`spec/diagnostics/`](../spec/diagnostics/themis-diagnostics-registry.md), the TIR (Themis Intermediate Representation) schema companion artifact under [`spec/tir/`](../spec/tir/themis-tir-schema.md), the Apple ARM64 ABI profile and execution model companion artifact under [`spec/abi/`](../spec/abi/themis-abi-arm64.md) at version 0.0.1 (ABI profile version 0.0.1: type-to-ABI mapping, entry point and host boundary, trap boundary, one span table feeding DWARF 5 and ECMA-426, pinned toolchain provenance, module metadata and the assembly conformance suite `CMP-ABI-01`), the preservation contract and trusted computing base (TCB) manifest companion artifact under [`spec/preservation/`](../spec/preservation/themis-preservation-and-tcb.md) at version 0.0.1 (critical pass inventory, per-pass preservation contract, differential fuzzing contract, defined-behaviour TIR subset and per-profile TCB manifests with assumption records), the package manifest, lock record, content-addressed store, build provenance and reproducible build companion artifact under [`spec/packaging/`](../spec/packaging/themis-package-manifest.md) at version 0.0.1 (on-disk manifest `themis.manifest.json` and lock `themis.lock.json`, deterministic MVS resolver, yank rules, immutable store, SLSA-style provenance with the pinned toolchain and reproducible build records), the TCTL terminology registry at [`spec/tctl/terminology-registry.json`](../spec/tctl/terminology-registry.json), and the grammar, type, TIR, diagnostics, ownership, effects and errors conformance suites under [`tests/grammar/`](../tests/grammar/RESULTS.md), [`tests/type/`](../tests/type/RESULTS.md), [`tests/tir/`](../tests/tir/RESULTS.md), [`tests/diagnostics/`](../tests/diagnostics/RESULTS.md), [`tests/ownership/`](../tests/ownership/RESULTS.md), [`tests/effects/`](../tests/effects/RESULTS.md) and [`tests/errors/`](../tests/errors/RESULTS.md), and the verifier release record under [`docs/design/verifier-release-record.md`](design/verifier-release-record.md).

## What the design commits to

Each statement below names the document that owns it. Where the specification and this page differ, the specification governs.

- **Agents author source.** The primary author, reader and maintainer of source is an AI agent, and human readability of source is not a requirement (L-01, L-02 in the [Decision register](../spec/documentation-index.md)). Source characters are ASCII-only in V1 (L-03).
- **One semantic authority.** Themis has one versioned canonical intermediate representation, TIR, that the compiler, verifier, optimizer and translators consume ([Architecture §3.2 and §7](../spec/architecture/themis-architecture-spec.md)).
- **Verification is static-first.** Mandatory static checks and proof obligations are never replaced by runtime checks. Each property carries one of eight assurance statuses, and a report never collapses them into a pass state ([Assurance §4 and §5](../spec/assurance/themis-assurance-spec.md)).
- **Memory management without a tracing GC.** The memory model uses ownership, borrowing, regions and explicit allocators, with no tracing garbage collector (L-09, L-10; [Language Design §6](../spec/language/themis-language-design-spec.md)).
- **Runtime evolution is part of V1.** Hot-load, hot-reload and hot-swap are all required from the start (D-13, record [DR-ARCH-D13](decisions/DR-ARCH-D13.md); [Architecture §11 and §19](../spec/architecture/themis-architecture-spec.md)).
- **Promotion is separate from compilation.** An independent policy engine decides promotion and fails closed by default ([Assurance §17](../spec/assurance/themis-assurance-spec.md)).

## Where to start

- [Documentation Index](../spec/documentation-index.md) — read first: document inventory, authority mapping and the consolidated decision register.
- [Feature roadmap](feature-roadmap.md) — what V1 covers and what it leaves outside V1, with the source for each row.
- [Technical roadmap](technical-roadmap.md) — the work package status of Stage A and Stage B, the stage gates GATE-01 to GATE-12 and the live decision counts.
- [Discussions](https://github.com/NOMOS-BASE/themis-lang/discussions) — ask a question in Q&A, propose an idea in Ideas, or follow maintainer news in Announcements.
- [Issues](https://github.com/NOMOS-BASE/themis-lang/issues/new/choose) — report a problem or propose a change with the issue template that matches it.
- [Security advisories](https://github.com/NOMOS-BASE/themis-lang/security/advisories/new) — report a vulnerability privately; see [SECURITY.md](../SECURITY.md).
- [Contributing guide](../CONTRIBUTING.md) — how to propose, write, commit and push a change.

## Status and scope

- **Phase:** Stage A and Stage B complete at gates GATE-03 and GATE-04 — the Stage A front end (WP-02 to WP-06) and the Stage B checks (WP-07, WP-08, WP-09 and WP-10) are complete with tracked evidence, and the gate records in the [build plan](plan/build-plan.md) record GATE-03 as `Passed` at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` (30 December 2026) and GATE-04 as `Passed` at revision `3755fdc7c3445e61cb8deaa93683ff11f742d76b` (31 December 2026). The Stage B evidence covers grammar v1.1, TIR 0.0.7, type checker ownership/borrowing/region/scope/effects/capability/error-model checks, the independent verifier with release record and fuzz report, and the ownership, effects and errors suites plus the re-baselined grammar, type, TIR and diagnostics suites. GATE-01 (Readiness) and GATE-02 (Stage 0) are recorded as `Not passed` with their reasons, and no later stage gate has passed. The [technical roadmap](technical-roadmap.md) records the work package and gate status.
- **Release set:** version 0.0.43. All six normative documents share this version; the release history is in [CHANGELOG.md](../CHANGELOG.md).
- **Decision register:** 77 DECIDED rows and 1 OPEN rows at this release, counted from [Documentation Index §3](../spec/documentation-index.md). The count and its method are recorded in the [technical roadmap](technical-roadmap.md).
- **Capability status:** a capability marked Specified (V1) in the [feature roadmap](feature-roadmap.md) has normative text and, where an open decision governed it, a decision record. It is not running software.
- **Schedule:** the work is completion-driven. A stage completes when its gate passes with its evidence attached; the project publishes no calendar dates.

Last updated: 31 December 2026
