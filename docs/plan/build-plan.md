# Themis Lang Build Plan

**Status:** Draft — 0.0.1
**Version:** 0.0.1
**Date:** 29 December 2026
**Scope:** V1 implementation program for Themis Lang: work packages, stage gates, decision gates, agent operating model, Definition of Ready, risks and change control.
**Normative owners:** [THEMIS-LANG-LDS-001](../../spec/language/themis-language-design-spec.md) §3, §19, §20, §21; [THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md) §18, §19, §20, §23; [THEMIS-ASSURANCE-SPEC-001](../../spec/assurance/themis-assurance-spec.md) §20; [THEMIS-TRANSLATION-SPEC-001](../../spec/translation/themis-translation-spec.md) §14; [THEMIS-INDEX-001](../../spec/documentation-index.md) §3, §6, §8.

This plan is non-normative. Where it conflicts with a normative specification, the owning specification governs. It changes no decision, status or requirement in the specification set.

## Purpose and status

This plan turns the specification set at version 0.0.1 into an ordered, completion-driven implementation program. It states what the V1 program delivers, in which order, what makes each step complete and how a completion claim is checked. It is a planning companion to the specification set and is not normative.

- [THEMIS-ARCH-LANG-001 §19] is the authoritative technical implementation order. Where this plan and that section differ in stage order or stage exit criteria, [THEMIS-ARCH-LANG-001 §19] governs ([THEMIS-INDEX-001 §8]).
- [THEMIS-LANG-LDS-001 §20], [THEMIS-ARCH-LANG-001 §20], [THEMIS-ASSURANCE-SPEC-001 §20] and [THEMIS-TRANSLATION-SPEC-001 §14] own the acceptance criteria that the gates in this plan require.
- The authoritative decision register remains [THEMIS-INDEX-001 §3]. This plan references OPEN rows and changes none of them.

Status is Draft — 0.0.1. No stage is declared complete by this document. A stage completes only when the gate that closes it passes with its evidence attached (see Stage gates).

Companion plans, all non-normative and at version 0.0.1:

- `docs/plan/open-decisions.md`: the open decision register, the decision record process and the proposed closure order.
- `docs/plan/verification-and-test-plan.md`: the verification suites `VT-01` to `VT-28`, the verification gates `VGATE-01` to `VGATE-10` and the acceptance traceability matrix.
- `docs/plan/grammar-experiment-plan.md`: the experiment protocol, metrics, corpus and decision record template for Stage 0.
- `docs/plan/risk-register.md`: the risk identifiers `RISK-01` to `RISK-23` and their gate mapping.
- `spec/compatibility/versioning-policy.md`: the Semantic Versioning 2.0.0 versioning policy of the release set.
- `docs/documentation-style.md`: the documentation style rules for public documents.
- `docs/repo-organization.md`: the meaning of each repository directory and where each artifact type lives.
- `docs/design/language-design-brief.md`, `docs/design/tir-schema-draft.md`, `docs/design/claim-evidence-schema-draft.md`: design drafts that feed the work packages that cite them.

## Goals and scope

### V1 target

The V1 implementation profile is fixed by [THEMIS-ARCH-LANG-001 §18] and is not restated in full here. The target of this plan is:

| Property | V1 target | Source |
|---|---|---|
| Platform | macOS on Apple Silicon ARM64 | X-01; [THEMIS-ARCH-LANG-001 §18] |
| Native backend | LLVM bootstrap | L-07; [THEMIS-ARCH-LANG-001 §6.1] |
| Execution | Native primary; verified VM for dynamic or isolated execution | L-08; [THEMIS-ARCH-LANG-001 §8] |
| Memory | Ownership, borrowing, regions and explicit allocators; no tracing GC | L-09, L-10 |
| Source | ASCII-only agent-native source | L-03 |
| Semantic authority | Versioned canonical TIR | L-06, X-10 |
| Verification | Static-first; runtime checks supplemental and explicit | X-04; [THEMIS-ASSURANCE-SPEC-001 §5] |
| Promotion | Independent policy engine, fail-closed by default | X-05; [THEMIS-ASSURANCE-SPEC-001 §17] |
| Packages | Local packages only; manifest and lock record required | X-02; D-09 |
| Runtime evolution | Module-level load and reload first; process-generation replacement after the core runtime | [THEMIS-ARCH-LANG-001 §11, §18] |

A V1 release is reached only when the acceptance gates GATE-09, GATE-10, GATE-11 and GATE-12 pass. No 1.0.0 version of any specification exists, and this plan does not set one.

### Non-goals

The following items are outside V1 and outside this plan:

- A distributed runtime. Deferred by [THEMIS-ARCH-LANG-001 §18].
- A remote package registry, and the signing or transparency infrastructure a registry needs. Deferred by [THEMIS-ARCH-LANG-001 §13, §18]. Local resolution and the lock record are the V1 trust root.
- A Themis OS or any operating-system dependency ([THEMIS-ARCH-LANG-001 §18]).
- A self-hosted compiler in V1. The default position is a non-self-hosted compiler built from a pinned toolchain; the host choice is D-11.
- A fully verified compiler in V1. Preservation for critical passes is a declared mechanism plus a TCB entry ([THEMIS-ARCH-LANG-001 §6.3]).
- Dependent types, refinement types, information-flow control labels, user-defined algebraic effect handlers with resumable continuations, trait specialization, negative implementations and preemptive cancellation as V1 core features. None of these is a V1 requirement; any addition is an O-14 scope decision.
- Human readability of source as a design objective ([THEMIS-INDEX-001 §2]; L-02).
- Calendar schedules. No date is a completion criterion in this plan.
- Redefining any specification content: semantics belong to [THEMIS-LANG-LDS-001], the TIR schema and architecture to [THEMIS-ARCH-LANG-001], statuses and promotion to [THEMIS-ASSURANCE-SPEC-001], translator and TCTL rules to [THEMIS-TRANSLATION-SPEC-001], authority and change rules to [THEMIS-INDEX-001].

## Planning principles

The plan is completion-driven: a work package or stage is complete when its exit criteria are met and its evidence is attached. No elapsed time and no calendar date is a completion criterion, as [THEMIS-ARCH-LANG-001 §19] requires and [THEMIS-INDEX-001 §8] repeats.

| Principle | Rule in this plan | Source |
|---|---|---|
| Completion-driven | A work package or stage passes only when its measurable exit criteria pass with evidence attached. A date is never a criterion. | [THEMIS-ARCH-LANG-001 §19]; [THEMIS-INDEX-001 §8] |
| Thresholds first | Where a numeric threshold is required, it is recorded in a decision record before the stage is declared complete. | [THEMIS-ARCH-LANG-001 §19] |
| Evidence beats assertion | Each gate attaches a conformance record with the artifact, the revision identity and the check output. A claim without evidence is not a pass. | [THEMIS-LANG-LDS-001 §20]; `docs/plan/verification-and-test-plan.md` |
| Fail-closed | Missing, stale, invalid, unsigned, unknown or insufficient evidence blocks. `unknown` is a status, not a pass. | X-05; [THEMIS-ASSURANCE-SPEC-001 §4, §17] |
| Static-first | A mandatory static check is never replaced by a runtime check. | X-04; [THEMIS-ASSURANCE-SPEC-001 §5.4] |
| One semantic authority | Compiler, verifier, optimizer and translators consume canonical TIR and the same `tir_hash`. | X-10; [THEMIS-ARCH-LANG-001 §3.2] |
| Declared independence | The compiler does not authorize promotion, the verifier re-derives its result from TIR, the translator is not a verifier and the policy engine is separate. | [THEMIS-ARCH-LANG-001 §5.4 to §5.8]; [THEMIS-ASSURANCE-SPEC-001 §10]; X-06 |
| Decisions by record | An open decision closes only by a decision record with the eight items of [THEMIS-LANG-LDS-001 §19.3], not by implementation drift. | [THEMIS-LANG-LDS-001 §19.3]; [THEMIS-INDEX-001 §7] |
| Unsupported is reported | Unsupported features and domains are reported explicitly; they are never silently approximated or claimed as verified. | [THEMIS-INDEX-001 §8]; [THEMIS-ASSURANCE-SPEC-001 §20] |
| Change control | A scope, gate or decision mapping change opens a new revision of this plan and follows [THEMIS-INDEX-001 §6]. | [THEMIS-INDEX-001 §6] |

## Baseline documents and versioning

The normative baseline of this plan is the five documents below at version 0.0.1.

| Document | Document ID | Version | Repository path |
|---|---|---|---|
| Language Design Specification | THEMIS-LANG-LDS-001 | 0.0.1 | `spec/language/themis-language-design-spec.md` |
| Architecture Specification | THEMIS-ARCH-LANG-001 | 0.0.1 | `spec/architecture/themis-architecture-spec.md` |
| Assurance Specification | THEMIS-ASSURANCE-SPEC-001 | 0.0.1 | `spec/assurance/themis-assurance-spec.md` |
| Translation Specification | THEMIS-TRANSLATION-SPEC-001 | 0.0.1 | `spec/translation/themis-translation-spec.md` |
| Documentation Index | THEMIS-INDEX-001 | 0.0.1 | `spec/documentation-index.md` |

Versioning policy:

- Versions follow Semantic Versioning 2.0.0 ([THEMIS-INDEX-001 §11]; `spec/compatibility/versioning-policy.md`).
- The current version of every document in the release set is 0.0.1. No 1.0.0 exists and this plan does not declare one.
- The bump rule inside the 0.y.z range is a project policy recorded in `spec/compatibility/versioning-policy.md` and remains subject to owner confirmation.
- A change to a specification is a change record under [THEMIS-INDEX-001 §6]: it names affected acceptance criteria and conformance test IDs, updates cross-references and decision rows, and adds a revision-history entry to every changed document.
- Material that is not published in the repository is non-normative and defines no requirement (X-12).

Companion normative artifacts required by the specifications ([THEMIS-INDEX-001 §1.1]) and their status at this baseline:

| Artifact | Required by | Location | Status |
|---|---|---|---|
| V1 grammar artifact | [THEMIS-LANG-LDS-001 §3.4] | `spec/grammar/` | Not yet published; work package WP-02 |
| TIR schema companion artifact | [THEMIS-ARCH-LANG-001 §7.1] | `spec/tir/` | Publication procedure OPEN (D-10); work package WP-05 |
| TCTL terminology registry | [THEMIS-TRANSLATION-SPEC-001 §8.2] | OPEN (D-20) | Path, owner and versioning OPEN; work package WP-17 |
| V1 package manifest and lock record schema | [THEMIS-ARCH-LANG-001 §13] | OPEN (D-09) | Schema OPEN; work package WP-20 |
| Promotion policy and decision record schema | [THEMIS-ASSURANCE-SPEC-001 §17.1] | OPEN (D-08) | Schema and audit location OPEN; work package WP-18 |
| TCB and assumption records per assurance profile | [THEMIS-ASSURANCE-SPEC-001 §11] | OPEN (D-06) | Composition OPEN; work package WP-16 |
