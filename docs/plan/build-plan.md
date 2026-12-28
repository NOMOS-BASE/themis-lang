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

## Work packages

The plan has 21 work packages, WP-01 to WP-21, across Stage 0 to Stage F and the cross-cutting documentation and packaging work. Each work package is one unit of work with a single goal, named deliverables, declared dependencies, measurable exit criteria and named evidence. A work package is complete when its exit criteria pass with evidence attached; a work package is not complete because time passed or because code was merged. Stage gates are in Stage gates; open decisions that block an exit criterion are listed per work package and mapped in Decision gates.

| WP | Stage | Deliverable in one line | Depends on | Gate |
|---|---|---|---|---|
| WP-01 | Stage 0 | Grammar and punctuation allowlist selected by measured agent performance | none | GATE-02 |
| WP-02 | Stage A | Published grammar artifact under `spec/grammar/` and grammar conformance suites | WP-01 | GATE-03 |
| WP-03 | Stage A | Lexer, parser, stable symbols and canonical formatting | WP-02 | GATE-03 |
| WP-04 | Stage A | Type checker, generics monomorphization and specialization limits | WP-03 | GATE-03 |
| WP-05 | Stage A | TIR schema, canonical serialization and `tir_hash` | WP-03, WP-04 | GATE-03 |
| WP-06 | Stage A | Diagnostics schema, code registry and golden snapshots | WP-03 | GATE-03 |
| WP-07 | Stage B | Ownership, borrowing, lifetimes, regions and the verified concurrency subset | WP-04, WP-05 | GATE-04 |
| WP-08 | Stage B | Effects, capabilities and authority checking | WP-04, WP-05 | GATE-04 |
| WP-09 | Stage B | `Result` and `Option` error model and failure-path records | WP-04, WP-05 | GATE-04 |
| WP-10 | Stage B | Independent TIR verifier with declared scope | WP-05, WP-06, WP-07, WP-08, WP-09 | GATE-04 |
| WP-11 | Stage C | LLVM lowering, ARM64 backend, ABI profile and debug information | WP-05, WP-10 | GATE-05 |
| WP-12 | Stage C | Reference TIR evaluator and verified VM | WP-05, WP-10 | GATE-05 |
| WP-13 | Stage C | Compiler preservation mechanism and TCB composition | WP-11, WP-12 | GATE-05 |
| WP-14 | Stage D | Agent toolchain APIs and semantic diff | WP-06, WP-10 | GATE-06 |
| WP-15 | Stage D | Agent benchmark suite and pass thresholds | WP-14 | GATE-06 |
| WP-16 | Stage E | Evidence package, assurance status model and assurance pipeline | WP-05, WP-10, WP-13 | GATE-07, GATE-11 |
| WP-17 | Stage E | Translator system, TCTL validation and review workflow | WP-05, WP-16 | GATE-07, GATE-12 |
| WP-18 | Stage E | Policy engine and fail-closed promotion gate | WP-16, WP-17 | GATE-07 |
| WP-19 | Stage F | Runtime evolution, state migration and external supervisor | WP-11, WP-12, WP-18 | GATE-08 |
| WP-20 | Cross-cutting | Package manifest, lock record and reproducible builds | WP-05 | GATE-05, GATE-11 |
| WP-21 | Cross-cutting | Documentation, repository operations and CI check | none | GATE-01; all gates |

### WP-01 — Grammar selection experiment

- **Stage:** Stage 0.
- **Goal:** Select one grammar family and one punctuation allowlist by measured agent task performance, using candidate families 1, 2 and 3 of [THEMIS-LANG-LDS-001 §3.4].
- **Deliverables:** experiment run per `docs/plan/grammar-experiment-plan.md`; fixed corpus, seeds and prompts; measured values of first-pass parse rate, first-pass semantic verification rate, token cost, repair iterations, patch locality, regression rate and diagnostic recovery quality per candidate family; decision record closing L-05 and O-01, and O-02 and O-03 where the experiment scope covers them.
- **Depends on:** no earlier work package.
- **Exit criteria (measurable):** a recorded decision record selects one grammar and one punctuation allowlist and links the measurement record; every required metric has a measured value for every candidate family; the decision record contains the eight items of [THEMIS-LANG-LDS-001 §19.3]; human aesthetic preference is not a scoring objective.
- **Evidence:** decision record ID; archived corpus, seeds, prompts and experiment report; conformance test IDs.
- **Open decisions that block exit:** L-05, O-01, O-02, O-03.
- **Gate:** GATE-02.

### WP-02 — Grammar artifact and conformance suites

- **Stage:** Stage A.
- **Goal:** Publish the V1 grammar as a separate normative artifact and establish the grammar conformance suites that the parser is checked against ([THEMIS-LANG-LDS-001 §3.4]).
- **Deliverables:** machine-readable grammar artifact under `spec/grammar/`; canonical serialization and formatting rules; language-version compatibility statement; positive, negative, ambiguity and round-trip suites under `tests/grammar/`; the closed V1 supported subset feature list with each feature mapped to at least one suite.
- **Depends on:** WP-01.
- **Exit criteria (measurable):** every valid input has exactly one parse; ambiguous inputs have exactly one declared parse; malformed inputs are rejected with a structured diagnostic; all four grammar suites pass; the supported subset list is closed and every feature maps to at least one suite; the grammar artifact carries a version.
- **Evidence:** grammar artifact path and version; suite results; supported subset mapping table.
- **Open decisions that block exit:** O-01, O-02, O-03, O-14.
- **Gate:** GATE-03.

### WP-03 — Lexer, parser, stable symbols and canonical formatting

- **Stage:** Stage A.
- **Goal:** Turn the grammar artifact into a deterministic parser with stable identifiers and structured diagnostics.
- **Deliverables:** lexer and parser; symbol table with stable symbol IDs; source spans; canonical formatter; rejection of unsupported characters and ambiguous constructs; structured diagnostics for lexical and grammar errors.
- **Depends on:** WP-02.
- **Exit criteria (measurable):** two parses of the same input produce identical output, including symbol IDs; non-ASCII source and undeclared punctuation are rejected with a registered diagnostic code; bounded parser fuzz runs complete with zero crashes and zero hangs; round-trip parse preserves token and symbol identity.
- **Evidence:** conformance report; parser fuzz report; schema validation output.
- **Open decisions that block exit:** O-02, O-03, D-11, D-12.
- **Gate:** GATE-03.

### WP-04 — Type checker, generics and specialization limits

- **Stage:** Stage A.
- **Goal:** Enforce the static type system and deterministic monomorphization with declared, finite limits.
- **Deliverables:** type checker with deterministic compile-time inference; trait or interface and coherence model per O-04; monomorphization with deterministic specialization identities; finite, declared limits on compile-time evaluation and generic specialization (O-11, O-12) with diagnostics naming the cycle or the limit reached; positive and negative type fixtures.
- **Depends on:** WP-03.
- **Exit criteria (measurable):** two runs on the same input produce identical diagnostic code sets; the negative suite rejects each ill-typed fixture before execution; non-terminating or self-expanding instantiation is rejected with a diagnostic identifying the cycle or the limit; two builds of the same input produce identical specialization identities; no silent lossy conversion; no silent fallback to dictionary passing or type erasure.
- **Evidence:** positive and negative suite reports; determinism report; specialization identity comparison.
- **Open decisions that block exit:** O-04, O-11, O-12, D-11.
- **Gate:** GATE-03.

### WP-05 — TIR schema, canonical serialization and TIR hash

- **Stage:** Stage A.
- **Goal:** Establish canonical TIR as the single semantic authority with a deterministic serialization and hash.
- **Deliverables:** TIR schema companion artifact under `spec/tir/` as the single normative definition ([THEMIS-ARCH-LANG-001 §7.1]); canonicalizer; canonical serialization and `tir_hash` with the canonicalization version and the TIR schema version in the hash input ([THEMIS-ARCH-LANG-001 §7.2]); ANS to TIR to ANS round-trip corpus; publication and version-bump procedure for the companion artifact (D-10).
- **Depends on:** WP-03, WP-04.
- **Exit criteria (measurable):** canonical serialization and hash computed twice over the same TIR are identical; the hash input includes the canonicalization version and the TIR schema version; the round-trip corpus preserves behaviour and symbol IDs; the same input yields the same TIR hash twice; the TIR of the same input is deterministic; unsupported constructs carry a declared marker instead of a silent approximation.
- **Evidence:** round-trip report; hash determinism report; companion artifact path and version.
- **Open decisions that block exit:** D-01, D-10, D-11.
- **Gate:** GATE-03.

### WP-06 — Diagnostics schema and code registry

- **Stage:** Stage A. Cross-cutting across later stages.
- **Goal:** Make diagnostics machine-readable, versioned and stable so that agents can repair from them.
- **Deliverables:** versioned diagnostics schema with a stable `code`, closed severity and category enumerations and a code registry (D-12); structured remediation fields (span, replacement, applicability); runtime-check diagnostic record shape shared with the verifier and runtime ([THEMIS-ASSURANCE-SPEC-001 §14]); golden snapshots keyed by stable code; LSP and SARIF adapters as lossless presentation layers.
- **Depends on:** WP-03.
- **Exit criteria (measurable):** every emitted diagnostic validates against the versioned schema; severity and category values are members of the declared enumerations; every code exists in the registry; golden snapshots match across repeated runs; the schema version appears in every emitted document.
- **Evidence:** schema validation report; golden snapshot report; registry listing.
- **Open decisions that block exit:** D-12.
- **Gate:** GATE-03.

### WP-07 — Ownership, borrowing, lifetimes, regions and the verified concurrency subset

- **Stage:** Stage B.
- **Goal:** Reject invalid safe programs in the V1 supported subset for memory, lifetime, region and concurrency rules.
- **Deliverables:** ownership and move checking; borrow and lifetime checking (O-05); region and allocator checking with region escape rejected (O-06); the declared memory model contract, atomic ordering set and verified concurrency subset for V1 (D-04), including structured scopes, cancellation and cleanup on every exit path (O-10); a module-level low-level marker for code that crosses the checked-code boundary ([THEMIS-LANG-LDS-001 §6.3]; L-19); compile-fail corpus.
- **Depends on:** WP-04, WP-05.
- **Exit criteria (measurable):** the compile-fail corpus has at least one fixture for each prohibition in [THEMIS-LANG-LDS-001 §6.2]; every mutation of an ownership or borrowing rule makes the matching fixture fail; region escape and invalid lifetime relationships are rejected; every data race in the verified subset is rejected rather than assigned semantics; out-of-subset concurrency constructs are rejected or reported as `unknown`; every fixture in the closed supported subset rejects with the expected diagnostic code.
- **Evidence:** negative corpus report with recorded verdicts; mutation report; concurrency corpus report.
- **Open decisions that block exit:** O-05, O-06, O-10, O-14, D-03, D-04.
- **Gate:** GATE-04.

### WP-08 — Effects, capabilities and authority

- **Stage:** Stage B.
- **Goal:** Represent effects and capabilities in canonical TIR and check them statically.
- **Deliverables:** effect set per function and operation in canonical TIR with call-site inclusion checking; capabilities as explicit values with no ambient authority, grant only at a declared boundary, and attenuation and revocation (O-13); TIR analysis coverage markers that distinguish "capability absent" from "capability analysis partial".
- **Depends on:** WP-04, WP-05.
- **Exit criteria (measurable):** a callee effect outside the caller's declared effect set is rejected; access without the required capability on the call path is rejected; TIR records effect sets and capability analysis coverage markers; a failed static capability check is never downgraded to a runtime check.
- **Evidence:** effect and capability negative corpus report; TIR inspection report; coverage-marker test.
- **Open decisions that block exit:** O-13, D-04, D-03.
- **Gate:** GATE-04.

### WP-09 — Error model and failure paths

- **Stage:** Stage B.
- **Goal:** Make expected failure explicit in the type system and in TIR, with no implicit exception channel.
- **Deliverables:** `Result` and `Option` as the only expected-failure carriers; propagation syntax (O-07) desugared explicitly in TIR; error conversion mechanism (O-08) declared and recorded in TIR; panic and termination classification (O-09) with traceable identifiers; failure-path records per branch in TIR; the error-path coverage definition for assurance domain 9 (D-16).
- **Depends on:** WP-04, WP-05.
- **Exit criteria (measurable):** no source syntax provides implicit exception propagation; every `Result` or `Option` branch is handled or explicitly propagated; TIR contains failure-path records for each branch; every panic site and runtime check is traceable to an identifier and a termination behaviour; the error-path coverage definition is recorded and applied.
- **Evidence:** conformance and negative suite report; TIR failure-path inspection; coverage report.
- **Open decisions that block exit:** O-07, O-08, O-09, D-16.
- **Gate:** GATE-04.

### WP-10 — Independent TIR verifier

- **Stage:** Stage B.
- **Goal:** Verify canonical TIR independently of the compiler and emit machine-readable claims and evidence.
- **Deliverables:** independent verifier that reads canonical TIR only; declared verifier scope and the division of static obligations (D-03) recorded in the verifier release record; bounded TIR decoder; verifier rules for ownership, lifetime, region, effect, capability and concurrency obligations; machine-readable claims and evidence output; proof-logic and proof-object format (D-17) where `proven_static` is claimed.
- **Depends on:** WP-05, WP-06, WP-07, WP-08, WP-09.
- **Exit criteria (measurable):** bounded TIR decoder fuzz runs with no crash or hang; malformed or non-canonical TIR is rejected by the verifier without trusting compiler output; a negative test where the compiler emits invalid TIR ends in a verifier rejection; a dependency check shows the verifier does not depend on compiler internals; the verifier release record states its supported logic, the obligations it re-checks independently and the obligations it checks only for structural well-formedness; obligations outside the declared logic are reported `unknown`.
- **Evidence:** fuzz report; negative and dependency reports; verifier release record.
- **Open decisions that block exit:** D-03, D-17, D-01.
- **Gate:** GATE-04.

### WP-11 — Native compiler: LLVM lowering and ARM64 backend

- **Stage:** Stage C.
- **Goal:** Compile canonical TIR to native ARM64 code on macOS with correct ABI and traceable provenance.
- **Deliverables:** pipeline from canonical TIR through the optimization IR to LLVM ([THEMIS-ARCH-LANG-001 §6.2]); ARM64 code generation; the Apple ARM64 ABI profile with an assembly-level conformance suite; module metadata; debug and source maps emitted from a single TIR source-span table (DWARF 5 for native debugging, ECMA-426 source map for the agent projection); transformation records for critical passes; a pinned LLVM toolchain version in build provenance (D-11).
- **Depends on:** WP-05, WP-10.
- **Exit criteria (measurable):** representative programs compile and execute with results equal to the reference evaluator on the shared corpus; end-to-end native execution passes on macOS Apple Silicon ARM64; the ABI conformance suite passes; a trace from artifact to source map to TIR to source resolves, and a negative test confirms that a broken link is detected; every artifact records the pinned toolchain version.
- **Evidence:** end-to-end report; differential report; ABI suite report; provenance trace test.
- **Open decisions that block exit:** D-11, D-05, D-09.
- **Gate:** GATE-05.

### WP-12 — Verified VM and reference TIR evaluator

- **Stage:** Stage C.
- **Goal:** Provide a validated VM path and a reference evaluator that preserves the same language semantics as native execution.
- **Deliverables:** reference TIR evaluator with a stated well-defined subset in which behaviour is total and deterministic; Themis VM bytecode format (D-02) with a decoder and validator; VM execution path; a shared corpus for differential execution.
- **Depends on:** WP-05, WP-10.
- **Exit criteria (measurable):** the same corpus on the reference evaluator and on the VM yields equal results; malformed or unvalidated bytecode is rejected before execution; differential execution of the shared corpus passes; unsupported bytecode constructs are reported rather than approximated.
- **Evidence:** differential report; bytecode validation report; shared corpus definition.
- **Open decisions that block exit:** D-02.
- **Gate:** GATE-05.

### WP-13 — Compiler preservation and TCB composition

- **Stage:** Stage C.
- **Goal:** Show that critical compiler passes preserve semantics, or record the passes that are trusted.
- **Deliverables:** the preservation mechanism for critical passes (D-05): differential execution against the reference evaluator for TIR-level passes and translation validation where a validator applies; every pass without a preservation mechanism recorded in the TCB manifest; differential compiler fuzzing with a generator restricted to the well-defined TIR subset; TCB composition per assurance profile (D-06).
- **Depends on:** WP-11, WP-12.
- **Exit criteria (measurable):** differential execution against the reference evaluator passes on the corpus; at least one preservation mechanism is applied to critical passes, or the uncovered passes are recorded in the TCB, as [THEMIS-ARCH-LANG-001 §19 Stage C] requires; every critical pass is either validated or listed in the TCB manifest; each preservation run records corpus, seeds, duration and defect count.
- **Evidence:** preservation report; TCB manifest; fuzz report.
- **Open decisions that block exit:** D-05, D-06.
- **Gate:** GATE-05.

### WP-14 — Agent toolchain: semantic query, typed patch and semantic diff

- **Stage:** Stage D.
- **Goal:** Give agents typed, schema-versioned operations over semantics instead of opaque compiler internals.
- **Deliverables:** the typed agent operations of [THEMIS-ARCH-LANG-001 §5.1]: parse and validate source; query symbols, references, call graphs and dependencies; inspect types, effects, capabilities, ownership and lifetime relationships; apply typed patches; request semantic diffs; run compiler, verifier and tests; query diagnostics and remediation; validate and canonicalize TIR through a schema-aware operation that rejects non-canonical TIR; request translator reports; inspect runtime state and traces. Every request and response carries a schema version and a request ID; semantic diffs are separate from textual diffs.
- **Depends on:** WP-06, WP-10.
- **Exit criteria (measurable):** API contract tests validate each operation schema and its schema version; the round trip of TIR, typed patch and TIR query passes; unauthorized writes are rejected per the authority boundaries matrix of [THEMIS-ARCH-LANG-001 §5.10]; semantic and textual diffs are separated in the output.
- **Evidence:** API contract report; authority boundary negative report; schema version inventory.
- **Open decisions that block exit:** D-12, D-19.
- **Gate:** GATE-06.

### WP-15 — Agent benchmark suite and thresholds

- **Stage:** Stage D.
- **Goal:** Measure agent performance on Themis with a fixed, reproducible benchmark and fix pass thresholds by decision record.
- **Deliverables:** fixed, versioned benchmark corpus across strata (unit-level, repository-level, contamination-free contest, terminal and agentic tasks); fixed seeds and baseline; the reported metric set of [THEMIS-LANG-LDS-001 §1] and §20 AC-12; a syntax-reference arm and a cold-start arm; decision record closing O-15 that fixes the pass thresholds; benchmark report template.
- **Depends on:** WP-14.
- **Exit criteria (measurable):** the benchmark runs on a fixed corpus with fixed seeds and reports first-pass parse rate, first-pass verification success, generation tokens, context size, repair iterations, regression rate, build time and verification cost against thresholds recorded in the decision record; before O-15 closes the benchmark is report-only and AC-12 cannot pass.
- **Evidence:** benchmark report; decision record; archived corpus and seeds.
- **Open decisions that block exit:** O-15, O-14.
- **Gate:** GATE-06.

### WP-16 — Evidence package, status model and assurance pipeline

- **Stage:** Stage E.
- **Goal:** Make claims, evidence and assurance statuses revision-bound, dependency-tracked and reproducible.
- **Deliverables:** claim and evidence schemas; evidence dependency graph with cycle rejection and transitive invalidation; the eight assurance statuses with a validated `status_basis`; evidence bound to a source revision and a `tir_hash`; TCB manifest and assumption records (D-06, D-14); reproducible assurance package with a package hash; inputs for the promotion decision record; mutation-score reporting with operator set, mutants generated and killed (D-15); rule IDs for `not_applicable` applicability rules (D-14).
- **Depends on:** WP-05, WP-10, WP-13.
- **Exit criteria (measurable):** one fixture per status (all eight) with `status_basis` validates, and a negative test that a report collapsing statuses into one pass flag is rejected; a negative test where a source change without a revision change marks evidence stale, and a hash mismatch fails validation; a cycle-rejection test for the evidence graph and a test that invalidating one input marks all transitive dependents stale and revokes dependent promotion decisions; TCB manifest (component, version, hash, role, justification) and assumption records (owner, scope, expiry or review trigger) validate; two builds from identical inputs produce equal package hashes and equal canonical manifest bytes; a claim that implies external verification without evidence is rejected.
- **Evidence:** status fixture report; invalidation report; TCB and assumption validation report; reproducibility report.
- **Open decisions that block exit:** D-06, D-08, D-14, D-15, D-16, D-17.
- **Gate:** GATE-07, GATE-11.

### WP-17 — Translator system and TCTL validation

- **Stage:** Stage E.
- **Goal:** Produce evidence-linked, revision-bound human review reports that cannot authorize deployment.
- **Deliverables:** the six translator profiles of [THEMIS-TRANSLATION-SPEC-001 §4]; claim schema and claim classes; semantic mapping from canonical TIR-derived facts (`agent_projection`) and assurance evidence; TCTL terminology registry and validator (D-20); coverage and omission declaration; report provenance: content hash, claim count, validation status and TCTL findings by rule ID; semantic diff report (D-19); human review workflow record (D-21, D-22, D-23, D-24).
- **Depends on:** WP-05, WP-16.
- **Exit criteria (measurable):** a translator run with ANS source absent still renders a valid report from TIR and assurance evidence; all eight assurance statuses are preserved exactly and cannot be changed by the translator; every referenced claim ID resolves and a dangling ID makes the report invalid; a negative TCTL corpus is rejected; prompt injection in source data does not alter behaviour; a translator write attempt to source, TIR, evidence or policy is rejected; a report that fails validation is marked invalid and is not presented as a trusted review artifact.
- **Evidence:** translation conformance report; TCTL negative report; adversarial and injection report; report provenance sample.
- **Open decisions that block exit:** D-19, D-20, D-21, D-22, D-23, D-24.
- **Gate:** GATE-07, GATE-12.

### WP-18 — Policy engine and fail-closed promotion gate

- **Stage:** Stage E.
- **Goal:** Control promotion through an independent, fail-closed policy engine that rejects incomplete or stale evidence.
- **Deliverables:** policy engine separate from the compiler and translator; machine-readable promotion policy schema, decision record schema and audit location (D-08); the default fail-closed promotion profile ([THEMIS-ASSURANCE-SPEC-001 §17.2]); promotion profiles for development, staging and production (D-07); evidence freshness and signature checks; decision-record storage convention (D-18).
- **Depends on:** WP-16, WP-17.
- **Exit criteria (measurable):** truth-table tests over the §17 default rules pass; a negative test exists for each blocking condition: rejected, unknown, insufficient status, missing runtime check, failing test, unaccepted assumption, stale or unsigned evidence, unknown profile; the policy engine rejects a translator report presented as assurance evidence or as a promotion authorization; a promotion decision record is machine-readable and names the policy version.
- **Evidence:** truth-table report; negative policy matrix; decision record sample.
- **Open decisions that block exit:** D-07, D-08, D-18.
- **Gate:** GATE-07.

### WP-19 — Runtime evolution and external supervisor

- **Stage:** Stage F.
- **Goal:** Replace running code and state without unloading live code or losing durable state, with recovery driven from outside the runtime process.
- **Deliverables:** module loading; dispatch indirection and generation IDs; safe reclamation driven by a registry of executable reachability (stack frames, callbacks, threads, tasks, function references, external handles); state migration contracts validated before traffic shifts; process-generation replacement and rollback; an external supervisor with health checks, restart policy and retained rollback artifacts; runtime evidence emission; runtime-evolution levels per D-13.
- **Depends on:** WP-11, WP-12, WP-18.
- **Exit criteria (measurable):** replacement and rollback tests pass with a live stack frame, callback, thread and function reference; no code is unloaded while any execution can still reach it; state migration contract tests pass; process-termination fault injection driven by the external supervisor recovers with required durable state intact; the limitation of rollback for side effects already performed is documented.
- **Evidence:** replacement and rollback report; state migration contract report; fault-injection report.
- **Open decisions that block exit:** D-13, D-05, O-09.
- **Gate:** GATE-08.

### WP-20 — Packages, manifest, lock record and reproducible builds

- **Stage:** Cross-cutting, Stage A to Stage C.
- **Goal:** Make local package resolution deterministic and builds reproducible, so that the trust root of V1 is the lock record and the content hash.
- **Deliverables:** on-disk package manifest and lock record schema (D-09) with an explicit `schema_version` and an algorithm-tagged content hash; content-addressed local package store; deterministic resolver policy with recorded resolver identity and tie-break rule; lock record committed to version control; build provenance fields including builder, build recipe, pinned toolchain identity, input and lock hashes, and target; hermetic build rules with normalized timestamps and stable ordering.
- **Depends on:** WP-05.
- **Exit criteria (measurable):** two builds from identical inputs produce equal content hashes; resolving the same requirement graph twice yields the same lock record; a content-hash mismatch is a hard error; a release build with an unpinned or mutable dependency fails; lock pins that reference a withdrawn version keep resolving with a warning.
- **Evidence:** manifest and lock record schema path; reproducibility report; resolver determinism report.
- **Open decisions that block exit:** D-09, D-11, D-01.
- **Gate:** GATE-05, GATE-11.

### WP-21 — Documentation, repository operations and continuous integration

- **Stage:** Cross-cutting, all stages.
- **Goal:** Keep the documentation set, the repository layout and the automated documentation check coherent so that every gate can cite a checked record.
- **Deliverables:** the companion documents `docs/documentation-style.md`, `docs/repo-organization.md`, `spec/compatibility/versioning-policy.md`, `docs/plan/verification-and-test-plan.md`, `docs/plan/open-decisions.md` and `docs/plan/risk-register.md`; the documentation check `scripts/check-docs.py` and the workflow `.github/workflows/docs-check.yml`; corrected contribution references where `CONTRIBUTING.md` names files that do not exist yet; a gate conformance-record template; the decision-record storage convention (D-18); the change-record checklist of [THEMIS-INDEX-001 §6].
- **Depends on:** no earlier work package; runs across every stage.
- **Exit criteria (measurable):** the documentation check exits 0 on the repository and its self-test passes; the CI workflow runs the check on every change; every gate record names the evidence artifact, the revision identity and the check output; a cross-domain change carries the change record required by [THEMIS-INDEX-001 §6]; no plan document uses a calendar date as a completion criterion.
- **Evidence:** check output; workflow run record; conformance-record template path.
- **Open decisions that block exit:** D-10, D-11, D-18, D-20, D-25, D-26, D-27, D-28.
- **Gate:** GATE-01; precondition to every later gate.
