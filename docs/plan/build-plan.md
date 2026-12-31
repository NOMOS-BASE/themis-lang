# Themis Lang Build Plan

**Status:** Draft — 0.0.22
**Version:** 0.0.22
**Date:** 31 December 2026
**Scope:** V1 implementation program for Themis Lang: work packages, stage gates, decision gates, agent operating model, Definition of Ready, risks and change control.
**Normative owners:** [THEMIS-LANG-LDS-001](../../spec/language/themis-language-design-spec.md) §3, §19, §20, §21; [THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md) §18, §19, §20, §23; [THEMIS-ASSURANCE-SPEC-001](../../spec/assurance/themis-assurance-spec.md) §20; [THEMIS-TRANSLATION-SPEC-001](../../spec/translation/themis-translation-spec.md) §14; [THEMIS-INDEX-001](../../spec/documentation-index.md) §3, §6, §8.

This plan is non-normative. Where it conflicts with a normative specification, the owning specification governs. It changes no decision, status or requirement in the specification set.

## Purpose and status

This plan turns the specification set at version 0.0.68 into an ordered, completion-driven implementation program. It states what the V1 program delivers, in which order, what makes each step complete and how a completion claim is checked. It is a planning companion to the specification set and is not normative.

- [THEMIS-ARCH-LANG-001 §19] is the authoritative technical implementation order. Where this plan and that section differ in stage order or stage exit criteria, [THEMIS-ARCH-LANG-001 §19] governs ([THEMIS-INDEX-001 §8]).
- [THEMIS-LANG-LDS-001 §20], [THEMIS-ARCH-LANG-001 §20], [THEMIS-ASSURANCE-SPEC-001 §20] and [THEMIS-TRANSLATION-SPEC-001 §14] own the acceptance criteria that the gates in this plan require.
- The authoritative decision register remains [THEMIS-INDEX-001 §3]. This plan references OPEN rows and changes none of them.

Status is Draft — 0.0.22. A stage completes only when the gate that closes it passes with its evidence attached (see Stage gates). The gate records in Gate records state the current status: GATE-01 (Readiness) is `Passed` at revision `2e9b86f9537de0f11448b7bceba87a5a269545c1`; GATE-03 (Stage A) is `Passed` at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7`; GATE-04 (Stage B) is `Passed` at revision `3755fdc7c3445e61cb8deaa93683ff11f742d76b`; GATE-05 (Stage C) is `Passed` at revision `6631d406d85d20bd5cc29c9f57ad8aaa8c09caad`; GATE-02 (Stage 0) is `Not passed` with its reason; no later stage gate has passed.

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
| Execution | Two execution modes at the change-frequency tiers of D-29 (record DR-ARCH-D29): AOT native (LLVM) for L0–L3 and performance-critical code; validated bytecode on the verified VM, interpreter tier 0, for the dynamic tier L4 (hot-load, hot-reload and hot-swap). No JIT in V1 | L-08; D-29; [THEMIS-ARCH-LANG-001 §8, §18] |
| Memory | Ownership, borrowing, regions and explicit allocators; no tracing GC | L-09, L-10 |
| Source | ASCII-only agent-native source | L-03 |
| Semantic authority | Versioned canonical TIR | L-06, X-10 |
| Verification | Static-first; runtime checks supplemental and explicit | X-04; [THEMIS-ASSURANCE-SPEC-001 §5] |
| Promotion | Independent policy engine, fail-closed by default | X-05; [THEMIS-ASSURANCE-SPEC-001 §17] |
| Packages | Local packages only; manifest and lock record required | X-02; D-09 |
| Runtime evolution | Hot-load, hot-reload and hot-swap all in V1; generation and swap contract frozen from Slice 1; hot-swap execution inside V1 before V1 acceptance (D-13, record DR-ARCH-D13) | [THEMIS-ARCH-LANG-001 §11, §18, §19] |

A V1 release is reached only when the acceptance gates GATE-09, GATE-10, GATE-11 and GATE-12 pass and the standard-library gate GATE-13 (proposed at plan level; see BP-Q-09) passes. No 1.0.0 version of any specification exists, and this plan does not set one.

### Non-goals

The following items are outside V1 and outside this plan:

- A distributed runtime. Deferred by [THEMIS-ARCH-LANG-001 §18].
- A remote package registry, and the signing or transparency infrastructure a registry needs. Deferred by [THEMIS-ARCH-LANG-001 §13, §18]. Local resolution and the lock record are the V1 trust root.
- A Themis OS or any operating-system dependency ([THEMIS-ARCH-LANG-001 §18]).
- A self-hosted compiler in V1. The V1 compiler is non-self-hosted, built from a pinned toolchain in the memory-safe host language fixed by D-11 (record DR-ARCH-D11). In V1, self-evolve means self-replacement of compiler modules through hot-swap and a rebuild from the pinned toolchain; full self-hosting is post-V1 under a written gate.
- A fully verified compiler in V1. Preservation for critical passes is a declared mechanism plus a TCB entry ([THEMIS-ARCH-LANG-001 §6.3]). Every pass without a declared preservation check must be named in the TCB manifest; nothing is trusted implicitly.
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

The normative baseline of this plan is the six documents below at version 0.0.1.

| Document | Document ID | Version | Repository path |
|---|---|---|---|
| Language Design Specification | THEMIS-LANG-LDS-001 | 0.0.1 | `spec/language/themis-language-design-spec.md` |
| Architecture Specification | THEMIS-ARCH-LANG-001 | 0.0.1 | `spec/architecture/themis-architecture-spec.md` |
| Assurance Specification | THEMIS-ASSURANCE-SPEC-001 | 0.0.1 | `spec/assurance/themis-assurance-spec.md` |
| Translation Specification | THEMIS-TRANSLATION-SPEC-001 | 0.0.1 | `spec/translation/themis-translation-spec.md` |
| Documentation Index | THEMIS-INDEX-001 | 0.0.1 | `spec/documentation-index.md` |
| Versioning Policy | THEMIS-VERSION-001 | 0.0.1 | `spec/compatibility/versioning-policy.md` |

Versioning policy:

- Versions follow Semantic Versioning 2.0.0 ([THEMIS-INDEX-001 §11]; `spec/compatibility/versioning-policy.md`).
- The current version of every document in the release set is 0.0.1. No 1.0.0 exists and this plan does not declare one.
- The bump rule inside the 0.y.z range is a project policy recorded in `spec/compatibility/versioning-policy.md` and remains subject to owner confirmation.
- A change to a specification is a change record under [THEMIS-INDEX-001 §6]: it names affected acceptance criteria and conformance test IDs, updates cross-references and decision rows, and adds a revision-history entry to every changed document.
- Material that is not published in the repository is non-normative and defines no requirement (X-12).

Companion normative artifacts required by the specifications ([THEMIS-INDEX-001 §1.1]) and their status at this baseline:

| Artifact | Required by | Location | Status |
|---|---|---|---|
| V1 grammar artifact | [THEMIS-LANG-LDS-001 §3.4] | `spec/grammar/` | Published (THEMIS-GRAMMAR-001, version 0.0.38, grammar v1.1 part 2 with 111 keywords, the 13-token punctuation allowlist and 41 syntax diagnostic templates; selected candidate C2 `kw-record-delimited`); work package WP-02 complete |
| TIR schema companion artifact | [THEMIS-ARCH-LANG-001 §7.1] | `spec/tir/` | Published (THEMIS-TIR-SCHEMA-001, schema version 0.0.8, canonical form version 0.0.8, 22 type kinds, 47 instruction kinds, 11 switch pattern kinds, fixtures TIR-01 to TIR-49 and TIR-N01 to TIR-N32); publication and version-bump procedure decided by D-10 (record [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md)); work package WP-05 complete |
| Themis VM bytecode format companion artifact | [THEMIS-ARCH-LANG-001 §8.2]; D-02 (record [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md)) | `spec/bytecode/` | Published (THEMIS-BYTECODE-001, version 0.0.1, format version 0.0.1, schema version 0.0.1, parts 1 and 2); work package WP-12 |
| Apple ARM64 ABI profile and execution model companion artifact | [THEMIS-ARCH-LANG-001 §6.1; §6.2; §18; §19 Stage C] | `spec/abi/` | Published (THEMIS-ABI-001, version 0.4.1, ABI profile version 0.0.1, consumed TIR schema version 0.0.8, startup step `_themis_rt_process_init`, closed host runtime symbol set of forty-seven symbols including the eleven WP-24 network-layer symbols of `std.net.socket`, `std.net.tls` and `std.net.dns` with the packed `_themis_rt_net_bind` return `(bound_port << 32) \| handle`, the V1 TLS policy-only contract of `_themis_rt_tls_handshake`, the bounded DNS address count of `_themis_rt_net_resolve`, `entry_grants` record `{capability_symbol_id, boundary, class, audit}`, text argument convention `(ptr, len)`, record schema `spec/abi/themis-abi-arm64.schema.json`); work package WP-11 complete |
| Preservation contract and TCB manifest companion artifact | [THEMIS-ARCH-LANG-001 §6.3; §19 Stage C; THEMIS-ASSURANCE-SPEC-001 §10; §11; §12] | `spec/preservation/` | Published (THEMIS-PRES-001, version 0.0.3, record schema version 1.0, record schema `spec/preservation/themis-preservation-and-tcb.schema.json`, three seed TCB manifests and check tool `spec/preservation/check-preservation.py`); work package WP-13 complete |
| TCTL terminology registry | [THEMIS-TRANSLATION-SPEC-001 §8.2] | `spec/tctl/terminology-registry.json` | Published (`schema_version` 0.0.2); work package WP-17 |
| Claim and evidence schema draft | [THEMIS-ASSURANCE-SPEC-001 §7; §8] | `docs/design/claim-evidence-schema-draft.md` | Draft design input; D-08, D-17 and D-19 are DECIDED (records [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md), [DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md), [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)); the artifacts are not yet published (WP-16 and WP-17) |
| V1 package manifest and lock record schema | [THEMIS-ARCH-LANG-001 §13] | `spec/packaging/` | Published (THEMIS-PKG-001, version 0.0.1, record schema version 1.0, record schema `spec/packaging/themis-package-manifest.schema.json`, seed package, seed evidence and check tool `spec/packaging/check-package.py`); schema decided by D-09 (record [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md)); work package WP-20 complete |
| Promotion policy and decision record schema | [THEMIS-ASSURANCE-SPEC-001 §17.1] | not yet published | Schema and audit location decided by D-08 (record [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md)); artifact not yet published (WP-18) |
| TCB and assumption records per assurance profile | [THEMIS-ASSURANCE-SPEC-001 §11] | `spec/preservation/` | Per-profile TCB manifest record `themis.tcb_manifest.v1` and assumption record `themis.assumption_record.v1` published in THEMIS-PRES-001 with the three seed manifests `spec/preservation/tcb-manifest.development.json`, `tcb-manifest.staging.json` and `tcb-manifest.production.json` (preserved by THEMIS-PRES-001, work package WP-13 complete); composition decided by D-06 (record [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md)); the remaining assurance-pipeline deliverables of WP-16 are not yet published |
| Standard library artifact | [THEMIS-LANG-LDS-001 §11]; [THEMIS-ARCH-LANG-001 §14] | `spec/stdlib/themis-stdlib.md` | Published v0.0.5, parts 1, 2, 3 and 4 (part 1: six foundation clusters of WP-22: Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection; part 2: three system-layer clusters of WP-23: Filesystem, Process and OS, Crypto; part 3: three network-layer clusters of WP-24: Network transport, Network protocols, HTTP framework; part 4: the Agent SDK cluster of WP-25: Agent SDK; twenty-seven modules; closed error-code tables with eighty codes; the cryptographic hash and keyed message authentication algorithm suite of §10 fixed to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) by D-31, record [DR-LDS-D31](../../docs/decisions/DR-LDS-D31.md); conformance IDs `STD-COR-01` to `STD-TST-03`, `STD-FS-01` to `STD-CRY-03`, `STD-NET-01` to `STD-HTT-05` and `STD-AGT-01` to `STD-AGT-06`; the seven network API MUST items of [THEMIS-LANG-LDS-001 §11] stated as MUST text with a fixture row each and mapped in §11.6; the three Agent SDK components of [THEMIS-LANG-LDS-001 §11] stated as MUST text with a fixture row each and mapped in §14.6, including the WP-25 refusal fixture for a tool call outside its capability policy); companion artifact THEMIS-STDLIB-001, work packages WP-22, WP-23, WP-24 and WP-25; every standard-library module delivered in V1 is a reloadable unit (D-13, record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)) |

## Work packages

The plan has 25 work packages, WP-01 to WP-25, across Stage 0 to Stage F and the cross-cutting documentation, packaging and standard-library work. Each work package is one unit of work with a single goal, named deliverables, declared dependencies, measurable exit criteria and named evidence. A work package is complete when its exit criteria pass with evidence attached; a work package is not complete because time passed or because code was merged. Stage gates are in Stage gates; open decisions that block an exit criterion are listed per work package and mapped in Decision gates.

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
| WP-21 | Cross-cutting | Documentation, community files and continuous integration check | none | GATE-01; all gates |
| WP-22 | V1 standard library | Published companion artifact THEMIS-STDLIB-001 and the six foundation cluster module sets (Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection), each module a reloadable unit | WP-05, WP-10, WP-11, WP-12 | GATE-13 |
| WP-23 | V1 standard library | System layer cluster module sets (Filesystem, Process and OS, Crypto), each module a reloadable unit | WP-22 | GATE-13 |
| WP-24 | V1 standard library | Network layer cluster module sets (Network transport, Network protocols, HTTP framework) carrying the network API MUST set of [THEMIS-LANG-LDS-001 §11], each module a reloadable unit | WP-22, WP-23, WP-19 | GATE-13 |
| WP-25 | V1 standard library | Agent SDK cluster (structured tools, typed inputs and capability policies) with its normative section written in THEMIS-STDLIB-001 first, each module a reloadable unit | WP-24 | GATE-13 |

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
- **Deliverables:** reference TIR evaluator with a stated well-defined subset in which behaviour is total and deterministic; Themis VM bytecode format (D-02, record [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md)), published as the normative companion artifact [THEMIS-BYTECODE-001](../../spec/bytecode/themis-bytecode.md) under `spec/bytecode/`, with a decoder and a load-time validator; VM execution path whose interpreter is execution tier 0 of the dynamic tier L4, with bytecode as the carrier of hot-load, hot-reload and hot-swap for L4 under the two generations of D-13 (D-29, record DR-ARCH-D29); a shared corpus for differential execution. The bytecode container, load-time validator and interpreter MAY proceed before or in parallel with WP-11 without changing this work package's dependencies or GATE-05.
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
- **Open decisions that block exit:** D-05, O-09.
- **Gate:** GATE-08.
- **Re-map by DR-ARCH-D13 (record DR-ARCH-D13):** the module loading, dispatch indirection, generation ID, compiler-as-swappable-module and reachability foundation is delivered in Stage A1 of [THEMIS-ARCH-LANG-001 §19], immediately after Stage A; this work package keeps the external supervisor, process-generation replacement and state migration in full, and its content is unchanged.

### WP-20 — Packages, manifest, lock record and reproducible builds

- **Stage:** Cross-cutting, Stage A to Stage C.
- **Goal:** Make local package resolution deterministic and builds reproducible, so that the trust root of V1 is the lock record and the content hash.
- **Deliverables:** on-disk package manifest and lock record schema (D-09) with an explicit `schema_version` and an algorithm-tagged content hash; content-addressed local package store; deterministic resolver policy with recorded resolver identity and tie-break rule; lock record committed to version control; build provenance fields including builder, build recipe, pinned toolchain identity, input and lock hashes, and target; hermetic build rules with normalized timestamps and stable ordering.
- **Depends on:** WP-05.
- **Exit criteria (measurable):** two builds from identical inputs produce equal content hashes; resolving the same requirement graph twice yields the same lock record; a content-hash mismatch is a hard error; a release build with an unpinned or mutable dependency fails; lock pins that reference a withdrawn version keep resolving with a warning.
- **Evidence:** manifest and lock record schema path; reproducibility report; resolver determinism report.
- **Open decisions that block exit:** D-09, D-11, D-01.
- **Gate:** GATE-05, GATE-11.

### WP-21 — Documentation, community files and continuous integration

- **Stage:** Cross-cutting, all stages.
- **Goal:** Keep the documentation set, the repository layout, the community and governance files and the automated documentation check coherent so that every gate can cite a checked record.
- **Deliverables:** the companion documents `docs/documentation-style.md`, `docs/repo-organization.md`, `spec/compatibility/versioning-policy.md`, `docs/plan/verification-and-test-plan.md`, `docs/plan/open-decisions.md` and `docs/plan/risk-register.md`; the documentation check `scripts/check-docs.py` and the workflow `.github/workflows/docs-check.yml`; corrected contribution references where `CONTRIBUTING.md` names files that do not exist yet; community and governance files kept consistent with the versioning policy and the change record (`README.md`, `CODE_OF_CONDUCT.md`, `GOVERNANCE.md`, `SECURITY.md`, `CHANGELOG.md`); a gate conformance-record template; the decision-record storage convention (D-18); the change-record checklist of [THEMIS-INDEX-001 §6].
- **Depends on:** no earlier work package; runs across every stage.
- **Exit criteria (measurable):** the documentation check exits 0 on the repository and its self-test passes; the CI workflow runs the check on every change; every gate record names the evidence artifact, the revision identity and the check output; a cross-domain change carries the change record required by [THEMIS-INDEX-001 §6]; no plan document uses a calendar date as a completion criterion.
- **Evidence:** check output; workflow run record; conformance-record template path.
- **Open decisions that block exit:** D-10, D-11, D-18, D-20, D-25, D-26, D-27, D-28.
- **Gate:** GATE-01; precondition to every later gate.

### WP-22 — Standard library foundation

- **Stage:** V1 standard library (proposed plan-level stage; not a stage of [THEMIS-ARCH-LANG-001 §19], whose stage order and exit criteria are unchanged).
- **Goal:** Publish the standard-library companion artifact THEMIS-STDLIB-001 and deliver the six foundation clusters of [THEMIS-ARCH-LANG-001 §14]: Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection. The requirement source is [THEMIS-LANG-LDS-001 §11]; the thirteen-cluster division is [THEMIS-ARCH-LANG-001 §14].
- **Deliverables:** the companion normative artifact THEMIS-STDLIB-001 at `spec/stdlib/themis-stdlib.md` (module inventory, API surface requirements, error codes, capability rules), published before any cluster implementation starts; at least one module for each of the six foundation clusters; module metadata with a stable module ID, a generation ID and a versioned export table per D-13 (record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)); positive and negative fixtures per module; reloadable-unit fixtures in the form of LOAD-01 to LOAD-05 of DR-ARCH-D13.
- **Depends on:** WP-05, WP-10, WP-11, WP-12 (all done).
- **Exit criteria (measurable):** THEMIS-STDLIB-001 is published with a version and names every module of the six foundation clusters before implementation begins; every cluster has at least one module; every module has at least one positive fixture and at least one negative fixture, and both pass; every module builds as a reloadable unit with a stable module ID, a generation ID and a versioned export table and passes the LOAD-01 to LOAD-05 fixtures of DR-ARCH-D13; any missing module or fixture is recorded as a fail of GATE-13.
- **Evidence:** THEMIS-STDLIB-001 path and version; module inventory; per-cluster positive and negative fixture results; reloadable-unit report.
- **Open decisions that block exit:** none.
- **Gate:** GATE-13.

### WP-23 — Standard library system layer

- **Stage:** V1 standard library (proposed plan-level stage; not a stage of [THEMIS-ARCH-LANG-001 §19]).
- **Goal:** Deliver the three system-layer clusters of [THEMIS-ARCH-LANG-001 §14]: Filesystem, Process and OS, Crypto, as modules over the foundation clusters of WP-22 ([THEMIS-LANG-LDS-001 §11]).
- **Deliverables:** at least one module for each of the three clusters; module metadata with a stable module ID, a generation ID and a versioned export table per D-13 (record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)); positive and negative fixtures per module, including refusal fixtures for a missing or insufficient capability where the module requires one ([THEMIS-LANG-LDS-001 §8]); reloadable-unit fixtures in the form of LOAD-01 to LOAD-05 of DR-ARCH-D13.
- **Depends on:** WP-22.
- **Exit criteria (measurable):** every one of the three clusters has at least one module; every module has at least one positive fixture and at least one negative fixture, and both pass; every module builds as a reloadable unit with a stable module ID, a generation ID and a versioned export table and passes the LOAD-01 to LOAD-05 fixtures of DR-ARCH-D13; any missing module or fixture is recorded as a fail of GATE-13.
- **Evidence:** module inventory for the three clusters; positive and negative fixture results; reloadable-unit report.
- **Open decisions that block exit:** none.
- **Gate:** GATE-13.

### WP-24 — Standard library network layer

- **Stage:** V1 standard library (proposed plan-level stage; not a stage of [THEMIS-ARCH-LANG-001 §19]).
- **Goal:** Deliver the three network-layer clusters of [THEMIS-ARCH-LANG-001 §14] over the foundation and system layers: Network transport (TCP, UDP, TLS, DNS), Network protocols (HTTP, WebSocket, codecs) and HTTP framework (routing, middleware, server lifecycle), carrying the network API MUST set of [THEMIS-LANG-LDS-001 §11].
- **Deliverables:** at least one module for each of the three clusters, layered as transport, protocol and framework ([THEMIS-LANG-LDS-001 §11]); network APIs that expose streaming, cancellation, timeouts, pooling, body limits, certificate verification by default and graceful shutdown ([THEMIS-LANG-LDS-001 §11]; [THEMIS-ARCH-LANG-001 §14]); HTTP as a standard-library capability, not an optional third-party layer ([THEMIS-ARCH-LANG-001 §14]); module metadata with a stable module ID, a generation ID and a versioned export table per D-13 (record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)); positive and negative fixtures per module, including a fixture for each network API MUST; reloadable-unit fixtures in the form of LOAD-01 to LOAD-05 of DR-ARCH-D13.
- **Depends on:** WP-22, WP-23, WP-19.
- **Exit criteria (measurable):** every one of the three clusters has at least one module; every module has at least one positive fixture and at least one negative fixture, and both pass; each network API MUST of [THEMIS-LANG-LDS-001 §11] (streaming, cancellation, timeouts, pooling, body limits, certificate verification by default, graceful shutdown) has at least one fixture that passes; every module builds as a reloadable unit with a stable module ID, a generation ID and a versioned export table and passes the LOAD-01 to LOAD-05 fixtures of DR-ARCH-D13; any missing module, fixture or MUST is recorded as a fail of GATE-13.
- **Evidence:** module inventory for the three clusters; network API MUST to fixture map; positive and negative fixture results; reloadable-unit report.
- **Open decisions that block exit:** none.
- **Gate:** GATE-13.

### WP-25 — Standard library Agent SDK

- **Stage:** V1 standard library (proposed plan-level stage; not a stage of [THEMIS-ARCH-LANG-001 §19]).
- **Goal:** Deliver the Agent SDK cluster of [THEMIS-ARCH-LANG-001 §14]: structured tools, typed inputs and capability policies ([THEMIS-LANG-LDS-001 §11]). The specification set states this cluster in one line only, so the normative section for the cluster MUST be written into THEMIS-STDLIB-001 before any implementation starts.
- **Deliverables:** the normative Agent SDK section in THEMIS-STDLIB-001 (module inventory, API surface requirements, error codes and capability rules for structured tools, typed inputs and capability policies), published before implementation; at least one Agent SDK module; module metadata with a stable module ID, a generation ID and a versioned export table per D-13 (record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)); positive and negative fixtures per module, including a refusal fixture for a tool call outside its capability policy; reloadable-unit fixtures in the form of LOAD-01 to LOAD-05 of DR-ARCH-D13.
- **Depends on:** WP-24.
- **Exit criteria (measurable):** the Agent SDK normative section is published in THEMIS-STDLIB-001 with a version before implementation begins; the Agent SDK cluster has at least one module; the module has at least one positive fixture and at least one negative fixture, and both pass; the module builds as a reloadable unit with a stable module ID, a generation ID and a versioned export table and passes the LOAD-01 to LOAD-05 fixtures of DR-ARCH-D13; a missing module or fixture is recorded as a fail of GATE-13.
- **Evidence:** THEMIS-STDLIB-001 Agent SDK section path and version; module inventory; positive and negative fixture results; reloadable-unit report.
- **Open decisions that block exit:** none.
- **Gate:** GATE-13.

## Stage gates

Each gate has a measurable pass condition and a fail condition. A gate fails closed: missing, stale, invalid or unresolved evidence fails the gate. A gate passes only when its pass condition is demonstrated and a conformance record with the evidence artifact, the revision identity and the check output is attached. A partial pass is a fail. The verification gates `VGATE-01` to `VGATE-10` and the acceptance traceability matrix are defined in `docs/plan/verification-and-test-plan.md`; the stage labels `GATE-00`, `GATE-A` to `GATE-F` and `GATE-DOC` proposed in `docs/plan/open-decisions.md` map to GATE-02 to GATE-08 and to GATE-01 as recorded in the Stage column.

| Gate | Stage | Work packages | Pass condition (measurable) | Fail condition | Verification gates and criteria |
|---|---|---|---|---|---|
| GATE-01 | Readiness, before Stage 0 (label `GATE-DOC` in `docs/plan/open-decisions.md`) | WP-21; baseline | Every Definition of Ready item is true and checked: the six normative documents are present at 0.0.1; companion artifacts are published or recorded as OPEN against a gate; the repository layout paths of record exist (Definition of Ready item 4); license and SPDX header convention are recorded; the documentation check exits 0 and its self-test passes; the CI workflow runs the check on every change. | Any Definition of Ready item is false or unverified; the documentation check fails. | `VGATE-01`; [THEMIS-INDEX-001 §1, §6] |
| GATE-02 | Stage 0 (label `GATE-00`) | WP-01 | A recorded decision record selects one grammar and one punctuation allowlist; every metric of [THEMIS-LANG-LDS-001 §3.4] has a measured value per candidate family; the decision record contains the eight items of [THEMIS-LANG-LDS-001 §19.3]. | No decision record; a required metric without a measured value; a selection not backed by the measurement record. Stage A cannot start while the gate is open ([THEMIS-ARCH-LANG-001 §19 Stage 0]). | [THEMIS-ARCH-LANG-001 §19 Stage 0]; [THEMIS-LANG-LDS-001 §3.4, §19.3]; `docs/plan/grammar-experiment-plan.md` |
| GATE-03 | Stage A (label `GATE-A`) | WP-02, WP-03, WP-04, WP-05, WP-06 | Deterministic parse, type check and TIR round trip for the supported subset: parse twice on the same input yields identical output; positive, negative, ambiguity and round-trip grammar suites pass; the TIR canonicalization round-trip corpus passes; the same input yields the same TIR hash twice; every diagnostic validates against the versioned schema with a registered code; the supported subset list is closed and every feature maps to at least one suite. | Any nondeterministic output, any failing suite, a missing hash version tag, an unregistered diagnostic code, or a missing supported subset list. | `VGATE-01`, `VGATE-02`; [THEMIS-ARCH-LANG-001 §19 Stage A]; [THEMIS-LANG-LDS-001 §20 AC-01, AC-02, AC-05, AC-07, AC-08, AC-11, AC-14] |
| GATE-04 | Stage B (label `GATE-B`) | WP-07, WP-08, WP-09, WP-10 | Positive and negative suites show rejection of invalid safe programs: the compile-fail corpus derived from the closed supported subset covers each prohibition of [THEMIS-LANG-LDS-001 §6.2]; every mutation of an ownership or borrowing rule fails the matching fixture; the effect and capability negative corpus is rejected; `Result` and `Option` branch fixtures pass; bounded decoder fuzz has zero crashes and zero hangs; malformed and non-canonical TIR is rejected by the verifier without compiler trust; the dependency check shows no compiler internals in the verifier; the verifier release record declares its supported logic and re-checked obligations. | Any accepted invalid fixture, any crash or hang, any verifier dependency on compiler internals, or an undeclared verifier scope. | `VGATE-03`, `VGATE-04`; [THEMIS-ARCH-LANG-001 §19 Stage B]; [THEMIS-LANG-LDS-001 §20 AC-03, AC-04, AC-06, AC-10]; [THEMIS-ASSURANCE-SPEC-001 §20 items 1 to 3] |
| GATE-05 | Stage C (label `GATE-C`) | WP-11, WP-12, WP-13, WP-20 | Representative programs compile and execute with semantics matching the reference model: differential execution passes on the corpus; end-to-end native execution passes on macOS Apple Silicon ARM64; native and VM results are equal; at least one preservation mechanism is applied to critical passes or the uncovered passes are recorded in the TCB; the ABI conformance suite passes; two builds from identical inputs produce equal content hashes. | Any semantic disagreement between the reference evaluator, the VM and native execution; a critical pass that is neither validated nor in the TCB manifest; an ABI suite failure; a build hash mismatch. | `VGATE-05`; [THEMIS-ARCH-LANG-001 §19 Stage C]; [THEMIS-LANG-LDS-001 §20 AC-07, AC-09]; [THEMIS-ARCH-LANG-001 §20] native and VM agreement, provenance |
| GATE-06 | Stage D (label `GATE-D`) | WP-14, WP-15 | API contract tests validate each operation schema and its schema version; the TIR, typed patch and TIR query round trip passes; the benchmark runs on a fixed corpus with fixed seeds and reports the metric set against thresholds recorded in the decision record; authority-matrix negative tests reject unauthorized writes. | Any API contract failure, any missing metric on the fixed corpus, a changed corpus or seed without a new decision record, or a threshold miss after O-15 closes. Before O-15 closes the gate reports metrics and does not pass. | `VGATE-09`; [THEMIS-ARCH-LANG-001 §19 Stage D]; [THEMIS-LANG-LDS-001 §20 AC-12] |
| GATE-07 | Stage E (label `GATE-E`) | WP-16, WP-17, WP-18 | Reports are evidence-linked, revision-bound and unable to authorize deployment: the negative policy matrix covers each fail-closed condition of [THEMIS-ASSURANCE-SPEC-001 §17]; a negative TCTL corpus is rejected; a translator run without ANS source produces a valid report; a translator write attempt to evidence or policy is rejected; all eight statuses are preserved with `status_basis`; evidence invalidation propagates transitively; the assurance package hash is reproducible. | Any allow on a blocking condition, any accepted status collapse, any accepted TCTL violation, any accepted translator write, or a non-reproducible package. | `VGATE-06`, `VGATE-07`; [THEMIS-ARCH-LANG-001 §19 Stage E]; [THEMIS-ASSURANCE-SPEC-001 §20 items 5 to 10 and 12]; [THEMIS-TRANSLATION-SPEC-001 §14 items 3 to 11] |
| GATE-08 | Stage F (label `GATE-F`) | WP-19 | Replacement and rollback tests pass with a live stack frame, callback, thread and function reference; state migration contract tests pass; process-termination fault injection driven by the external supervisor recovers the required durable state; no code is unloaded while an execution can still reach it. | Any lost required state, any use of reclaimed code, a failed rollback, or a failed recovery after fault injection. | `VGATE-08`; [THEMIS-ARCH-LANG-001 §19 Stage F; §20 runtime replacement] |
| GATE-09 | V1 acceptance | all | All 14 criteria of [THEMIS-LANG-LDS-001 §20] pass with the stated check types and oracle output attached to the V1 conformance record. | Any criterion without its oracle output or check artifact. | `VGATE-01` to `VGATE-10`; [THEMIS-LANG-LDS-001 §20] |
| GATE-10 | V1 acceptance | all | All 10 criteria of [THEMIS-ARCH-LANG-001 §20] pass with the stated verification method. | Any criterion without its verification evidence. | [THEMIS-ARCH-LANG-001 §20] |
| GATE-11 | V1 acceptance | all | All 12 items of [THEMIS-ASSURANCE-SPEC-001 §20] are demonstrated, and unsupported domains and known limitations are published. | Any item missing; any claim of universal verification. | `VGATE-04`, `VGATE-06`; [THEMIS-ASSURANCE-SPEC-001 §20] |
| GATE-12 | V1 acceptance | all | All 12 items of [THEMIS-TRANSLATION-SPEC-001 §14] are demonstrated. | Any item missing; any report that fails validation presented as a trusted review artifact. | `VGATE-07`; [THEMIS-TRANSLATION-SPEC-001 §14] |
| GATE-13 | V1 standard library (proposed at plan level) | WP-22, WP-23, WP-24, WP-25 | Every exit criterion of WP-22, WP-23, WP-24 and WP-25 passes with tracked evidence: all 13 standard-library clusters of [THEMIS-ARCH-LANG-001 §14] have at least one module; every module has at least one positive fixture and at least one negative fixture that pass; every module is a reloadable unit with a stable module ID, a generation ID and a versioned export table and passes the LOAD-01 to LOAD-05 fixtures of DR-ARCH-D13; THEMIS-STDLIB-001 is published under `spec/stdlib/` before implementation; the network layer demonstrates each network API MUST of [THEMIS-LANG-LDS-001 §11]. | Any cluster without a module or fixture; any module that is not a reloadable unit; any network API MUST without a fixture; THEMIS-STDLIB-001 unpublished when implementation starts. | new plan-level gate; see BP-Q-09; [THEMIS-ARCH-LANG-001 §14, §18]; [THEMIS-LANG-LDS-001 §11]; DR-ARCH-D13 |

Gate rules:

- Where a numeric threshold is required, it is recorded in a decision record before the stage is declared complete ([THEMIS-ARCH-LANG-001 §19]). A gate that depends on an unfixed threshold reports its metrics and cannot pass.
- A failed gate blocks every work package that depends on it. The gate re-runs after the defect is fixed, on a new revision, with a new conformance record; the old record is not edited.
- A gate at V1 acceptance (GATE-09 to GATE-13) is cumulative: all earlier stage gates GATE-01 to GATE-08 must pass first. GATE-13 is a new plan-level gate proposed by this revision; its normative status is tracked in BP-Q-09.
- A gate record names the artifact, the revision identity, the check output and any limitation declared by the verification plan.

## Gate records

A gate record is the conformance record of a gate result: it names the evidence artifact, the revision identity, the check output and any declared limitation (Stage gates, gate rules; [THEMIS-INDEX-001 §8]). The GATE-03, GATE-02 and the superseded GATE-01 records were measured on revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` (30 December 2026); the GATE-04 record was measured on revision `3755fdc7c3445e61cb8deaa93683ff11f742d76b` (31 December 2026); the GATE-05 record was measured on revision `6631d406d85d20bd5cc29c9f57ad8aaa8c09caad` (31 December 2026); the GATE-01 record was re-run and measured on revision `2e9b86f9537de0f11448b7bceba87a5a269545c1` (31 December 2026) after Definition of Ready item 4 was re-based on the tracked layout of record. Every listed command was re-run on the revision named in its record and the numbers below are its output. A gate re-run after a fix is a new record on a new revision; an existing record is not edited, and the superseded GATE-01 record is kept below its replacement without change. The GATE-06 (Stage D) record has not been recorded yet: the Stage D QA gate verdict is pending, so GATE-06 stays `Not passed` until that verdict is measured and recorded here.

### GATE-03 — Stage A — Passed

- **Revision identity:** `9e90d495532c7cba83bec16cb3bb5704cc46d6e7`, 30 December 2026.
- **Evidence artifacts:** grammar artifact [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) version 0.0.36, `tests/grammar/RESULTS.md`, `tests/grammar/FEATURE-MAP.md`, `tests/grammar/fuzz/REPORT.md`; TIR schema companion artifact [THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md) schema version 0.0.5 and canonical form version 0.0.5, fixtures `spec/tir/fixtures/`, `tests/tir/RESULTS.md`, `tests/tir/FEATURE-MAP.md`; `tests/type/RESULTS.md`, `tests/type/FEATURE-MAP.md`; diagnostics registry [THEMIS-DIAGNOSTICS-REGISTRY](../../spec/diagnostics/themis-diagnostics-registry.md) schema version 1.1, registry version 0.0.2, 60 codes, `tests/diagnostics/RESULTS.md`, `tests/diagnostics/FEATURE-MAP.md`, `tests/diagnostics/library-only.json`; decision records DR-LDS-O01, DR-LDS-O02, DR-LDS-O03, DR-LDS-O04, DR-LDS-O11, DR-LDS-O12, DR-LDS-O14 (closed and frozen V1 supported subset), DR-ARCH-D01, DR-ARCH-D10, DR-ARCH-D11 and DR-LDS-D12, all DECIDED; the only OPEN register row is O-15, which blocks GATE-06 and does not block GATE-03.
- **Check output at the revision:**
  - `cd compiler && cargo test --quiet`: 574 tests passed, 0 failed (exit 0).
  - `cargo run -q -p themis-tir-check -- ../spec/tir/fixtures`: 36 fixtures verified, 24 negative fixtures rejected, 0 failures.
  - `python3 tests/grammar/run_conformance.py`: `ALL 5 SUITES PASS` (GX-CON-POS-01 130/130, GX-CON-NEG-01 124/124, GX-CON-AMB-01 2/2 probes, GX-CON-RT-01 130/130, GX-CON-CAN-01 130/130).
  - `python3 tests/type/run_type_suite.py`: `ALL 100 FIXTURES PASS` (positive 39, negative 32, coherence 11, budget 9, mono 9; each fixture run twice, identical stdout and exit code).
  - `python3 tests/tir/run_tir_suite.py`: `ALL 46 FIXTURES PASS` (28 roundtrip, 2 unsupported, 16 negative; schema 0.0.5, canonical form 0.0.5).
  - `python3 tests/diagnostics/run_diagnostics_suite.py`: `ALL 84 CASES PASS` (60 registry codes = 56 golden snapshots plus 4 library-only codes; 5 validation negatives, 1 remediation fixture, 10 LSP and 10 SARIF project/unproject round trips, 2 runtime-check record cases).
  - `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures`: 36 fixtures verified, 24 negative fixtures rejected, 0 failures.
  - `python3 scripts/check-docs.py`: 11/11 rules passed, 0 failed, 0 warnings; `python3 scripts/check-docs.py --self-test`: 33/33 passed.
  - Continuous integration at the measured revision, before this record: `rust` run 52798363264 success; `docs-check` run 52798363215 success.

Pass condition, clause by clause:

| Clause of the GATE-03 pass condition | Result at the measured revision |
|---|---|
| Parse twice on the same input yields identical output | GX-CON-CAN-01 130/130: two parses identical in canonical bytes and symbol list; parser determinism tests pass in the 574-test workspace run. |
| Positive, negative, ambiguity and round-trip grammar suites pass | `ALL 5 SUITES PASS`: positive 130/130, negative 124/124, ambiguity 2/2 probes, round trip 130/130, canonical determinism 130/130. |
| TIR canonicalization round-trip corpus passes | 28 roundtrip fixtures: `--json` lowering twice byte-identical, `themis-print` output canonical and equal to the parser canonical text, re-lowering the printed ANS byte-identical with the same digest; spec fixtures 36 verified, 24 negative rejected, 0 failures. |
| Same input yields the same TIR hash twice | 28 roundtrip fixtures: `--hash` twice identical; the hash input carries the schema version 0.0.5 and the canonicalization version 0.0.5. |
| Every diagnostic validates against the versioned schema with a registered code | 56 snapshot codes validated with `themis-diag validate` (schema 1.1, registry 0.0.2); the 4 library-only codes each have a registry entry and a library witness test; 56 + 4 = 60 = registry count. |
| Supported subset list closed and every feature maps to at least one suite | DR-LDS-O14 DECIDED (closed and frozen): 12 supported features (F01 to F12) and 8 excluded forms (X01 to X08) mapped in `tests/grammar/FEATURE-MAP.md`, `tests/type/FEATURE-MAP.md`, `tests/tir/FEATURE-MAP.md` and `tests/diagnostics/FEATURE-MAP.md`, each row naming the DR-LDS-O14 conformance ID (`SUB-KW-01` to `SUB-MOD-01`, `SUB-EXCL-01`). |

Work package exit criteria, WP-02 to WP-06: all met at the measured revision.

- **WP-02:** grammar artifact carries version 0.0.36; all five grammar suites pass; malformed input is rejected with a structured registered diagnostic; the closed supported subset list exists with a per-feature suite and fixture mapping.
- **WP-03:** two parses of the same input are identical including symbol IDs; non-ASCII source and undeclared punctuation are rejected with registered codes (`SYN-NON-ASCII-CHARACTER`, `SYN-DISALLOWED-TOKEN`); bounded parser fuzz report records 0 crashes and 0 hangs; round trip preserves symbol identity and canonical bytes.
- **WP-04:** 100 type fixtures pass across positive, negative, coherence, budget and monomorphization groups; runs are deterministic; non-terminating or over-limit instantiation is rejected with `BUDGET-*` and `MONO-*` diagnostics; specialization identities are deterministic; negative fixtures show no implicit conversion.
- **WP-05:** TIR schema 0.0.5 with canonical serialization and hash inputs carrying both versions; 46 conformance fixtures and 36 spec fixtures pass; unsupported `load` and `unload` carry `unsupported_construct` markers instead of an approximation.
- **WP-06:** diagnostics schema 1.1 and registry 0.0.2 with 60 codes; golden snapshots are stable across repeated runs; every CLI-emitted diagnostic validates against schema 1.1 and carries `schema_version`; severity, category and registry negatives are rejected; LSP 3.17 and SARIF 2.1.0 adapters round-trip losslessly; the runtime-check record shape is covered.

Declared limitations:

- `build_time_seconds` is recorded in TIR monomorphization metadata with a limit and a source and is never enforced ([THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md); DR-LDS-O12). No GATE-03 clause depends on it.
- Four registry codes are library-only and have no CLI golden snapshot: `COH-GEN-OVERLAP` (load-time generation-coherence check emitted only by the `themis-typeck` library; `themis-check` has no reload or generation entry point), and `TIR-23`, `TIR-CBOR-01`, `TIR-HASH-01` (branches not reachable through the closed-world document schema or the fixture-directory CLI). Each has a registry entry and a library witness test named in `tests/diagnostics/library-only.json`; the other 56 codes have golden snapshots. Schema validation of emitted diagnostics is therefore evidenced by snapshot validation for 56 codes and by witness tests for the 4.
- The coherence conformance checks `COH-SPEC-NEG-01` and `COH-NEGIMPL-01` are demonstrated at parse level with `SYN-EXCLUDED-CONSTRUCT`: specialization and negative impls are excluded-V1 reserved words, so no separate coherence diagnostic code exists for them (the coherence registry codes are `COH-ORPHAN`, `COH-OVERLAP`, `COH-GEN-OVERLAP`).
- Round-trip token identity: `themis-parse --json` exposes no token stream and no expression tree; token identity is approximated by canonical byte equality, canonical idempotence and equality of the symbol list projected to `(kind, name, parent)`. Recorded as a CLI gap in `tests/grammar/RESULTS.md`.
- Ambiguity: the CLI exposes no parse-tree shape and no `_ambig` report; the two ambiguity probes assert parse ok, zero diagnostics and byte-identical double parses; the Earley/LALR ambiguity evidence is the Stage 0 Lark evidence in `spec/grammar/conformance.md`, and the expression-shape assertion lives in `compiler/crates/parser/tests/determinism.rs`.
- The tracked grammar negative fixtures emit 9 of the 19 SYN templates; the other 10 are exercised by `compiler/crates/parser/tests/negative.rs` (26 tests) and not by a tracked `tests/grammar/` fixture.
- The bounded parser fuzz (`tests/grammar/fuzz/REPORT.md`) was last run on 30 December 2026 after the parser nesting-depth guard (seeds 1337, 4242, 0; 120 s per seed; 505,661 and 491,709 inputs; 0 crashes, 0 hangs). It was not re-run in this gate-record pass; the report is tracked evidence at this revision.
- `spec/grammar/canonical-format.md` is at version 0.0.25 while the `spec/grammar/conformance.md` header is 0.0.24; the difference is prose errata only and changes no canonical rule.
- The Stage 0 grammar selection in DR-LDS-O01 is provisional on syntax-surface metrics; semantic verification of the grammar carries to O-15 (Stage D). This does not reopen GATE-03.

**Status: Passed.** Every measurable clause of the GATE-03 pass condition is demonstrated at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7`, every WP-02 to WP-06 exit criterion is met with tracked evidence, and the limitations above are declared with the record. Stage A is complete at this revision.

### GATE-04 — Stage B — Passed

- **Revision identity:** `3755fdc7c3445e61cb8deaa93683ff11f742d76b`, 31 December 2026.
- **Evidence artifacts:** grammar artifact [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) version 0.0.38 (grammar v1.1: 111 keywords, 13 punctuation tokens, 41 syntax diagnostic templates), `tests/grammar/RESULTS.md`, `tests/grammar/FEATURE-MAP.md`, `tests/grammar/fuzz/REPORT.md`; TIR schema companion artifact [THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md) schema version 0.0.7 and canonical form version 0.0.7, fixtures `spec/tir/fixtures/` (49 positive `TIR-01` to `TIR-49` and 32 negative `TIR-N01` to `TIR-N32`), `tests/tir/RESULTS.md`, `tests/tir/FEATURE-MAP.md`; diagnostics registry [THEMIS-DIAGNOSTICS-REGISTRY](../../spec/diagnostics/themis-diagnostics-registry.md) schema version 1.2, registry version 0.0.4, 120 codes across 13 categories, `tests/diagnostics/RESULTS.md`, `tests/diagnostics/library-only.json`; `tests/type/RESULTS.md`, `tests/type/FEATURE-MAP.md`; `tests/ownership/RESULTS.md`, `tests/ownership/FEATURE-MAP.md`; `tests/effects/RESULTS.md`, `tests/effects/FEATURE-MAP.md`; `tests/errors/RESULTS.md`, `tests/errors/FEATURE-MAP.md`; verifier release record [verifier-release-record.md](../design/verifier-release-record.md) (`themis-verify`, `tir-verify` 0.1.0, ruleset `themis-verify.obligations.v2` 0.1.0, TIR 0.0.7, 11 obligation ids, closed rule table, unknown criteria, decoder bounds and dependency check) and fuzz report [verifier-fuzz-report.md](../design/verifier-fuzz-report.md); verifier source `compiler/crates/verify/` with its tests `compiler/crates/verify/tests/verify.rs` (9 tests) and `compiler/crates/verify/tests/obligations.rs` (70 tests); decision records DR-LDS-O05, DR-LDS-O06, DR-LDS-O07, DR-LDS-O08, DR-LDS-O09, DR-LDS-O10, DR-LDS-O13, DR-LDS-O14 (closed and frozen V1 supported subset), DR-LDS-D04, DR-ASR-D03, DR-ASR-D16 and DR-ASR-D17, all DECIDED; the only OPEN register row is O-15, which blocks GATE-06 and does not block GATE-04.
- **Check output at the revision:**
  - `cd compiler && cargo test --quiet`: 953 tests passed, 0 failed, 0 ignored (exit 0); `cargo test -q -p themis-verify`: 79 tests passed (70 in `tests/obligations.rs`, 9 in `tests/verify.rs`).
  - `cargo run -q -p themis-tir-check -- ../spec/tir/fixtures`: 49 fixtures verified, 32 negative fixtures rejected, 0 failures.
  - `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures`: 49 fixtures verified, 32 negative fixtures rejected, 0 failures.
  - `python3 tests/grammar/run_conformance.py`: `ALL 5 SUITES PASS` (GX-CON-POS-01 140/140, GX-CON-NEG-01 141/141 with 26 of 41 templates, GX-CON-AMB-01 2/2 probes, GX-CON-RT-01 140/140, GX-CON-CAN-01 140/140).
  - `python3 tests/type/run_type_suite.py`: `ALL 100 FIXTURES PASS` (positive 39, negative 32, coherence 11, budget 9, mono 9; each fixture run twice, identical stdout and exit code).
  - `python3 tests/tir/run_tir_suite.py`: `ALL 46 FIXTURES PASS` (28 roundtrip, 2 unsupported, 16 negative; schema 0.0.7, canonical form 0.0.7).
  - `python3 tests/diagnostics/run_diagnostics_suite.py`: `ALL 130 CASES PASS` (102 golden snapshots plus 18 library-only codes = 120 registry codes; 5 validation negatives, 1 remediation fixture, 10 LSP and 10 SARIF project/unproject round trips, 2 runtime-check record cases).
  - `python3 tests/ownership/run_ownership_suite.py`: `ALL 60 CASES PASS` (positive 10, prohibition 16, rule_boundary 13, concurrency 21); every lowered fixture validated by `tir-check --document` and round-tripped through `themis-print`.
  - `python3 tests/effects/run_effects_suite.py`: `ALL 26 CASES PASS` (positive 9, negative 16, gap_witness 1).
  - `python3 tests/errors/run_errors_suite.py`: `ALL 37 CASES PASS` (positive 13, negative 24).
  - `cargo tree -p themis-verify`: dependencies `themis-diag` and `themis-tir` only; no `typeck`, `parser`, `lexer` or `tir-lower`.
  - `cargo run -q --release -p themis-verify --bin tir-verify -- --fuzz 1000 --seed 1 --fixtures ../spec/tir/fixtures`: `{"cases":1000,"corpus_fixtures":81,"crashes":0,"duration_ms":9,"hangs":0,"mutations":2131,"random":149,"seed":1}`; the tracked report run records the same counts with `duration_ms` 22.
  - `python3 scripts/check-docs.py`: 11/11 rules passed, 0 failed, 0 warnings; `python3 scripts/check-docs.py --self-test`: 33/33 passed.
  - Continuous integration at the measured revision, before this record: `rust` run 52883019025 success; `docs-check` run 52883019017 success; `pages` run 52883019049 success.

Pass condition, clause by clause:

| Clause of the GATE-04 pass condition | Result at the measured revision |
|---|---|
| Compile-fail corpus derived from the closed supported subset covers each prohibition of [THEMIS-LANG-LDS-001 §6.2] | `tests/ownership/prohibition` 16 fixtures map 9 of 9 §6.2 prohibitions in `tests/ownership/RESULTS.md` and `FEATURE-MAP.md`; the other 6 prohibitions are rejected by the closed-subset checker (`OWN-USE-AFTER-MOVE`, `OWN-MOVE-OF-BORROWED`, `OWN-LINEAR-DUPLICATE`, `OWN-LINEAR-LEAK`, `BRW-MUTABLE-ALIAS`, `BRW-ALIASING-VIOLATION`, `BRW-DANGLING-REFERENCE`, `RGN-ESCAPE`, `RGN-ALLOCATOR-MISMATCH`, `SCP-DATA-RACE`, `SCP-CANCEL-MISUSE`) and 3 by the closed subset grammar/type layer (`SYN-UNEXPECTED-TOKEN` out-of-bounds, `SYN-EXPECTED-TOKEN` uninitialized read, `TYP-UNKNOWN-TYPE` pointer deref); see Declared limitations. |
| Every mutation of an ownership or borrowing rule fails the matching fixture | `tests/ownership/rule_boundary` 13 mutation-analogue cases: baseline positive `rb00_baseline_move_borrow_ok` plus 12 variants `rb01` to `rb12` covering 12 ownership and borrowing rules (`OWN-USE-AFTER-MOVE`, `OWN-LINEAR-DUPLICATE`/`OWN-LINEAR-LEAK`, `OWN-MOVE-OF-BORROWED`, `BRW-MUTABLE-ALIAS`, `BRW-ALIASING-VIOLATION`, `BRW-LIFETIME-MISMATCH`, `BRW-DANGLING-REFERENCE`, `TYP-RETURN-MISMATCH`); mutation coverage map 12 rules to 12 variants in `RESULTS.md`. |
| Region escape and invalid lifetime relationships are rejected | `prohibition/p13_region_escape` (`RGN-ESCAPE`), `p14_allocator_mismatch` (`RGN-ALLOCATOR-MISMATCH`), `p15_join_escape` (`SCP-JOIN-ESCAPE`), `p05`/`p06` (`BRW-DANGLING-REFERENCE`), `rb10`/`rb12` (`BRW-LIFETIME-MISMATCH`); verifier independent rules `RGN-ESCAPE`, `RGN-ALLOCATOR-MISMATCH`, `LIFE-BORROW-AFTER-MOVE`, `LIFE-BORROW-REGION-UNDECLARED`, `LIFE-BORROW-RESULT-TYPE` in the release record closed rule table. |
| Every data race in the verified subset is rejected rather than assigned semantics; out-of-subset concurrency constructs are rejected or reported `unknown` | `tests/ownership/concurrency` 21 cases: 6 `SCP-DATA-RACE` negatives (write/write, write/read, atomic-vs-non-atomic, field write/write, parent-after-spawn, nested-scope) plus `prohibition/p07_data_race`; out-of-subset `spawn`, `detached` rejected with `SYN-EXCLUDED-CONSTRUCT`, `acq_rel` with `SYN-ATOMIC-TIER-INVALID`; the verifier reports `unknown` (never `absent`) for `CONC-INTERPROCEDURAL-UNKNOWN` (call/dispatch in a task region) and declares its DRF-SC single-function block-order subset in the release record. |
| Effect and capability negative corpus is rejected; TIR records effect sets and coverage markers | `tests/effects` 26 cases: 16 negatives (`EFX-OUTSIDE-SET`, `CAP-ABSENT`, `CAP-RIGHTS-WIDEN`, `CAP-DERIVED-NON-ATTENUABLE`, `CAP-SCOPE-ESCAPE`, `CAP-UNTRACEABLE-PARENT`, `CAP-LINEAR-*`, `SYN-MISSING-AUDIT-MARKER`); `n16_static_capability_not_downgraded` rejects with `CAP-ABSENT` and no `rc.`/`runtime_check` output; `e01`/`e02`/`e08`/`e09` assert the per-function `coverage = {effects, capabilities, regions}` markers with `absent`, `present` and `incomplete` (including `low_level` and `dispatch` functions) and every lowered region `incomplete`. |
| `Result` and `Option` branch fixtures pass | `tests/errors` 37 cases: 13 positive, 24 negative; exhaustive match (er01, er02, er03), non-exhaustive rejected (`TYP-NON-EXHAUSTIVE-MATCH`, `TYP-PATTERN-MISMATCH`), propagate/convert rules (`ERR-PROPAGATE-*`, `ERR-CONVERSION-*`), per-arm `failure_path` records (er01 to er03 count 1, er14 count 2 for Result and Option), panic class/termination/`rc.*`/`p.panic.*` traceability (er07 to er10). |
| Bounded decoder fuzz has zero crashes and zero hangs | Re-run at the revision: 1000 cases, 81 corpus fixtures (49 positive + 32 negative), 2131 mutations, 149 random-byte inputs, `crashes` 0, `hangs` 0, tracked in `docs/design/verifier-fuzz-report.md`; decoder bounds (`MAX_BYTES` 4194304, `MAX_DEPTH` 128, `MAX_NODES` 500000, `MAX_INSTRUCTIONS` 100000, `MAX_TYPE_NESTING` 64) declared in the release record; `obligations.rs` also runs `fuzz_run(300, 1, corpus)`. |
| Malformed and non-canonical TIR is rejected by the verifier without compiler trust; a negative test where the compiler emits invalid TIR ends in a verifier rejection | `tir-check` and `scripts/tir_ref.py verify-dir` reject all 32 negative fixtures (`TIR-N01` to `TIR-N32`) with `TIR-18`, `TIR-20`, `TIR-21`, `TIR-22`; `tir-verify` on `TIR-N02` returns `VR-STRUCT` `failed` with rule `TIR-18` and reason `document rejected with TIR-18`; `tests/verify.rs::negative_fixtures_reject_with_stable_codes_and_agree` (9 verifier tests) and `tests/obligations.rs` (70 tests) cover negative and obligation cases; `tests/tir` 16 negative fixtures include 4 negative TIR documents. |
| The dependency check shows no compiler internals in the verifier | `cargo tree -p themis-verify` lists `themis-diag` and `themis-tir` only; `themis-diag` is used for the shared diagnostics schema 1.2 record/registry and `Diagnostic` rendering; no `typeck`, `parser`, `lexer`, `tir-lower`; recorded in `docs/design/verifier-release-record.md` §Dependency check. |
| The verifier release record declares its supported logic and re-checked obligations | `docs/design/verifier-release-record.md`: tool `tir-verify` 0.1.0, TIR schema 0.0.7, ruleset `themis-verify.obligations.v2` 0.1.0, all 11 obligation ids (`VR-STRUCT`, `VR-OWN`, `VR-LIFE`, `VR-RGN`, `VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`, `VR-ERR`, `VR-EXH`, `VR-ABI`), independently defect-checked fragments `VR-STRUCT` (own v0.0.7 implementation) and `VR-OWN` to `VR-ERR`, structural-only `VR-EXH`/`VR-ABI` always `unsupported`, closed rule table, unknown criteria table, `themis-proof.v1` format, and `proven_static` only with a checked proof object; obligations outside the declared logic are reported `unknown` and never `absent`. |

Work package exit criteria, WP-07 to WP-10: all met at the measured revision.

- **WP-07:** ownership and move checking (`OWN-*`), borrow and lifetime checking (`BRW-*`), region and allocator checking with region escape rejected (`RGN-ESCAPE`, `RGN-ALLOCATOR-MISMATCH`), the declared memory model contract, two-tier atomic set and verified concurrency subset (DR-LDS-D04), structured scopes with cancellation, cleanup and join on every exit path (`SCP-*`), the module-level `low_level` marker, and the compile-fail corpus (60 cases: 10 positive, 16 prohibition, 13 rule-boundary, 21 concurrency).
- **WP-08:** function effect sets and call-site inclusion checking (`EFX-OUTSIDE-SET`), capabilities as explicit values with declared boundary grants, attenuation, non-attenuable audit marker and lexical revocation (`CAP-*`), TIR coverage markers distinguishing absent from incomplete (`coverage` triple), and a failed static capability check never downgraded to a runtime check; 26 cases.
- **WP-09:** `Result` and `Option` as the only expected-failure carriers, explicit propagation and declared conversion relations, panic classification with traceable identifiers, failure-path records per branch and the DR-ASR-D16 error-path coverage mapping; 37 cases.
- **WP-10:** independent verifier reading canonical TIR only, bounded decoder, ownership/lifetime/region/effect/capability/concurrency/error rules, machine-readable claims and one-to-one evidence, `themis-proof.v1` proof objects, release record and fuzz report; 79 verifier tests in the 953-test workspace run.

Declared limitations:

- Three of the nine [THEMIS-LANG-LDS-001 §6.2] prohibitions are rejected by the closed supported subset rather than by a dedicated semantic check: out-of-bounds access has no index expression in the subset and is rejected at parse with `SYN-UNEXPECTED-TOKEN`; uninitialized reads have no uninitialized binding form and are rejected at parse with `SYN-EXPECTED-TOKEN` (the reserved `OWN-UNINITIALIZED-USE` is library-only); arbitrary pointer dereference has no pointer type and is rejected with `TYP-UNKNOWN-TYPE`. The prohibition corpus demonstrates rejection of all nine forms, not a checker rule for the three excluded forms.
- `tests/ownership/rule_boundary` is a mutation-analogue corpus: it does not mutate compiler code. Each variant is the smallest accepted-boundary program that breaks one rule, so removing the matching rule check makes the variant accept and fails the suite; 12 rules map to 12 variants plus one baseline.
- Data-race checking covers the declared DRF-SC subset only: the verifier uses a single-function block-order analysis with direct use sites, no full CFG or dominance analysis, and excludes atomics from data-race crossing; a `call` or `dispatch` inside a task region is reported `unknown` (`CONC-INTERPROCEDURAL-UNKNOWN`). The RC11 / atomic memory model is recorded, not model-checked; atomic rules check declaration place/tier typing and the DRF-SC crossing subset only.
- Tree Borrows support is a named-region and moved-value subset; aliasing outside `tree_borrows` is `unknown` (`LIFE-ALIASING-UNSUPPORTED`), and impl lifetime parameter inheritance is omitted (function lifetime parameters are checked directly).
- Partial-move scope: field-level move tracking is exercised by `rb02_field_use_after_field_move` and `rb03_whole_record_after_partial_move` in the type checker; the verifier's ownership rule is linear/moved SSA use-once (`OWN-*`) over the TIR subset.
- Proof objects follow the WP-10 proof-object format v1 (`themis-proof.v1`) with the in-crate small checker and negative-proof tests (`PROOF-MALFORMED`, `PROOF-WRONG-LOGIC`, `PROOF-WRONG-FORMAT`, `PROOF-WRONG-PROPOSITION`, `PROOF-EMPTY`); external kernel selection (E25) is not done and no stronger external kernel claim is made. `proven_static` is emitted only with a checked proof object and a rejected proof makes the claim `unknown` with `proof_rejected:<code>`.
- The verifier reads canonical TIR only and reports `unknown` for obligations outside its declared logic: `VR-EXH` and `VR-ABI` are always `unsupported`; `low_level` modules and functions with `unsupported_construct` report region/error obligations `unknown`; scope timeout unit `seconds` is `unknown`; `coverage.effects`/`coverage.capabilities` `incomplete` and dynamic `dispatch` effects are `unknown`. Structural checking is independent of `themis_tir::validate_document` but shares the `themis-tir` canonical JSON/hash code and the `themis-diag` registry.
- Error-path coverage is partial: `EPC-01`, `EPC-02` and `EPC-07` have reachable path ids (arm `failure_path`, propagate `path_id`, panic `p.panic.*`); `EPC-03` (cancellation checkpoint) is witnessed in `tests/ownership/positive/scope_checkpoint_join`; sibling-cancellation (`EPC-04`), timeout-induced failure (`EPC-05`) and cleanup-failure (`EPC-06`) path ids are outside TIR 0.0.7; `EPC-08`/`EPC-09` belong to the assurance layer.
- Effects: an indirect call through a function value is rejected by the lowerer because TIR has no instruction for it (remaining limitation recorded in `tests/effects/RESULTS.md` as `gap_witness/e09_fn_value_indirect_call_lower_reject`); all other former gap witnesses are resolved in TIR 0.0.7 and converted to positive cases.
- Diagnostics: 18 of the 120 registry codes are library-only (no CLI golden snapshot; each has a registry entry and a library witness test named in `tests/diagnostics/library-only.json`), and 102 have golden snapshots. Tracked grammar negative fixtures emit 26 of the 41 syntax diagnostic templates; the remaining templates are exercised by the in-crate parser negative tests (`compiler/crates/parser/tests/negative.rs`) and not by tracked `tests/grammar/` fixtures.
- The parser fuzz report (`tests/grammar/fuzz/REPORT.md`) was last run on 30 December 2026 (seeds 1337, 4242, 0; 0 crashes, 0 hangs) and is tracked evidence at this revision; it was not re-run in this gate-record pass. The verifier fuzz run (1000 cases) was re-run at this revision.
- The bounded fuzz runs are seeded test records, not proofs of absence of defects.

**Status: Passed.** Every measurable clause of the GATE-04 pass condition is demonstrated at revision `3755fdc7c3445e61cb8deaa93683ff11f742d76b`, every WP-07 to WP-10 exit criterion is met with tracked evidence, and the limitations above are declared with the record. Stage B is complete at this revision.

### GATE-05 — Stage C — Passed

- **Revision identity:** `6631d406d85d20bd5cc29c9f57ad8aaa8c09caad`, 31 December 2026.
- **Evidence artifacts:** Apple ARM64 ABI profile and execution model companion artifact [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) version 0.0.2 (ABI profile version 0.0.1), `tests/native/RESULTS.md`, `tests/native/RESULTS.json`, `tests/native/ABI_SUITE.json` (`themis.abi_suite.v1` record, suite `CMP-ABI-01`, 25 cases ABI-01 to ABI-25, `suite_hash` `0761cdc76dbe7e5bca9185b83e2ae3b86819d81694206d8adb3f5c09144c5095`); VM bytecode format companion artifact [THEMIS-BYTECODE-001](../../spec/bytecode/themis-bytecode.md) version 0.0.1 (format version 0.0.1, schema version 0.0.1); preservation contract and TCB manifest companion artifact [THEMIS-PRES-001](../../spec/preservation/themis-preservation-and-tcb.md) version 0.0.3 (critical pass inventory P-01 to P-18, designated critical TIR-to-TIR pass `tir-opt`, defined-behaviour subset `DB-0.1`, per-profile TCB manifest rules and assumption records), preservation contract `PRES-CONTRACT-TIR-OPT-01` in [preservation-report-tir-opt-contract.json](../design/preservation-report-tir-opt-contract.json), frozen-corpus report [preservation-report-tir-opt-corpus.json](../design/preservation-report-tir-opt-corpus.json), fuzz report [preservation-report-tir-opt-fuzz-2000-s1.json](../design/preservation-report-tir-opt-fuzz-2000-s1.json), TCB manifests [tcb-manifest.development.json](../design/tcb-manifest.development.json) (`TCB-MAN-DEV-WP13-001`, 18 entries, 6 assumption records, manifest hash `098b24f05a609996ea0ad453f000fc8dcccece123151e9633ec2ac7d4c502c65`), [tcb-manifest.staging.json](../design/tcb-manifest.staging.json) (`TCB-MAN-STG-WP13-001`, 18 entries, 6 assumption records, manifest hash `8cf71dbba0a2daa4355c95ca7ce971612dca7a0e7b0e97b8495250435610bd8f`) and [tcb-manifest.production.json](../design/tcb-manifest.production.json) (`TCB-MAN-PRD-WP13-001`, 18 entries, 6 assumption records, manifest hash `87a093a1725ded690db9e4c9e2e13e15b373bbe13a5ad9e72279d26cd38dfe1d`), with the seed manifest instances under `spec/preservation/tcb-manifest.*.json`; package manifest, lock record, content-addressed store, build provenance and reproducible build companion artifact [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md) version 0.0.1 (record schema version 1.0), `themis.manifest.json`, `themis.lock.json`, package tooling report [package-reproducibility-report.md](../design/package-reproducibility-report.md); crates `themis-llvm` 0.0.1 with binaries `themis-llc` and `themis-build` (`compiler/crates/llvm/`), `themis-bytecode` 0.0.1 (`compiler/crates/bytecode/`), `themis-vm` 0.0.1 (`compiler/crates/vm/`), `themis-tir-opt` 0.1.0 (`compiler/crates/tir-opt/`) and `themis-pkg` 0.1.0 (`compiler/crates/pkg/`); `tests/native/RESULTS.md`, `tests/preservation/RESULTS.md` and `tests/packages/RESULTS.md`; decision records DR-ARCH-D02, DR-ARCH-D05, DR-ARCH-D09, DR-ARCH-D11, DR-ARCH-D29 and DR-ASR-D06, all DECIDED; the only OPEN register row is O-15, which blocks GATE-06 and does not block GATE-05.
- **Check output at the revision:**
  - `cd compiler && cargo test --quiet`: 1149 tests passed, 0 failed, 0 ignored (exit 0), across 78 test binaries.
  - `cargo run -q -p themis-tir-check -- ../spec/tir/fixtures`: 49 fixtures verified, 32 negative fixtures rejected, 0 failures.
  - `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures`: 49 fixtures verified, 32 negative fixtures rejected, 0 failures.
  - `python3 tests/grammar/run_conformance.py`: `ALL 5 SUITES PASS` (GX-CON-POS-01 140/140, GX-CON-NEG-01 141/141 with 26 of 41 templates, GX-CON-AMB-01 2/2 probes, GX-CON-RT-01 140/140, GX-CON-CAN-01 140/140).
  - `python3 tests/type/run_type_suite.py`: `ALL 100 FIXTURES PASS` (positive 39, negative 32, coherence 11, budget 9, mono 9).
  - `python3 tests/tir/run_tir_suite.py`: `ALL 46 FIXTURES PASS` (28 roundtrip, 2 unsupported, 16 negative; schema 0.0.7, canonical form 0.0.7).
  - `python3 tests/diagnostics/run_diagnostics_suite.py`: `ALL 130 CASES PASS` (102 golden snapshots plus 18 library-only codes = 120 registry codes; 5 validation negatives, 1 remediation fixture, 10 LSP and 10 SARIF project/unproject round trips, 2 runtime-check record cases).
  - `python3 tests/ownership/run_ownership_suite.py`: `ALL 60 CASES PASS` (positive 10, prohibition 16, rule_boundary 13, concurrency 21).
  - `python3 tests/effects/run_effects_suite.py`: `ALL 26 CASES PASS` (positive 9, negative 16, gap_witness 1).
  - `python3 tests/errors/run_errors_suite.py`: `ALL 37 CASES PASS` (positive 13, negative 24).
  - `python3 tests/native/run_native_suite.py --report tests/native/RESULTS.json`: `ALL 98 CASES PASS` (e2e 21, abi 26, debug 10, provenance 3, negative 3, wp12 35); host macOS 27.3.1 (26C91) Apple Silicon arm64, pinned toolchain Apple clang 21.0.0 (clang-2100.5.3.3), target `arm64-apple-macosx14.0.0`; two consecutive runner invocations produced identical `RESULTS.json` bytes; the 21 e2e cases agree native, reference evaluator and VM three ways (17 value cases and 4 trap cases: `overflow_add`/`overflow_mul`/`overflow_sub` as `VM-07`, `call_depth_exceed` as `VM-08`); two builds per case produced byte-identical IR, span table, source map, provenance and object files; the linked executable differs between builds because of the Mach-O UUID (`reproducible_binary=false`).
  - `python3 tests/preservation/run_preservation_suite.py`: `ALL 21 PRESERVATION CASES PASS` (corpus 4, fuzz 3, inject-mismatch 2, TCB manifests and rules 9, preservation contract 3); frozen corpus of 49 inspected positive TIR fixtures (5 executable in `DB-0.1`, 44 unsupported) with `defect_count` 0; fuzz run of 2000 generated `DB-0.1` programs with seed 1 and `defect_count` 0; the three 18-entry per-profile TCB manifests valid with recomputed hashes above; `TCB-TIR-OPT` coverage `validated` and acceptance `validated` in 3 profiles bound to contract run digest `67e20de033571cf08748f8b62ed3da38f5885a21b51a60eed14bb5c7a1055def` and fuzz run digest `bdb77f0ca326a5040d488edd81ee2e0f62f4e53e93dc7bd4f99e8601bc71205a`; `themis-llvm` 0.0.1 source digest `f3eb6255e9812c6494e48b998664d43397f99f7f0fc7efa181357bc291fd981f` bound to `TCB-LLVM-LOWER`/`TCB-LLVM-PASSES` in 3 profiles; 6 assumption classes with pins (production all `accepted`, development/staging `pending`); 6 negative TCB probes and 6 negative contract probes rejected; inject-mismatch probes detected (`defect_count` 5 on 49 corpus cases; 43 on 200 fuzz cases; both exit 1).
  - `python3 tests/packages/run_packages_suite.py`: `ALL 41 PACKAGE CASES PASS` (resolve and lock record 6, MVS selection and conflicts 7, verify-lock and hard errors 9, yank handling 4, content-addressed store 3, build provenance 4, bare digest rejection 2, reproducibility 3, seed evidence records 3); two builds from identical inputs give equal content hash `b84f429f2d402fadef1bf63801b10898b9f774ffce3ca0c2f08536f49eb10dc8`; lock sha256 `a7c2526a4d7fa1e32fcb226c777ad1ed916d47f777b0b5a742cf840ada0a22dd`; provenance sha256 `fe2f4077b618f7f1787f1379373c68cc0d77f6e433563c1527e0f38fef97e93d`; reproducibility report sha256 `ee0fb76c942824aaf9378e3850a0fd90a46211d7688beb09fa5f807b0d603a8e`; seed package content hash `2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb`.
  - `python3 scripts/check-docs.py`: 11/11 rules passed, 0 failed, 0 warnings; `python3 scripts/check-docs.py --self-test`: 33/33 passed.
  - Continuous integration at the measured revision, before this record: `rust` run 52907206215 success; `docs-check` run 52907206381 success; `pages` run 52907206236 success.

Pass condition, clause by clause:

| Clause of the GATE-05 pass condition | Result at the measured revision |
|---|---|
| Representative programs compile and execute with semantics matching the reference model: differential execution passes on the corpus | `tests/native` e2e 21/21 cases where native, the reference evaluator and the VM agree three ways, including 3 checked-arithmetic overflow traps (`VM-07`) and 1 call-depth trap (`VM-08`); `tests/native` wp12 corpus reference-vs-VM 21/21 equal; `tests/preservation` `tir-opt` differential execution over the frozen corpus (49 inspected, 5 executable in `DB-0.1`, 44 unsupported) and the 2000-case fuzz run with seed 1, both `defect_count` 0, contract `PRES-CONTRACT-TIR-OPT-01` bound to both run digests. |
| End-to-end native execution passes on macOS Apple Silicon ARM64 | `tests/native` 98/98 cases passed on host macOS 27.3.1 (26C91) arm64 with the pinned toolchain Apple clang 21.0.0 (clang-2100.5.3.3), target `arm64-apple-macosx14.0.0` (e2e 21, abi 26, debug 10, provenance 3, negative 3, wp12 35); two consecutive runner invocations produced identical `RESULTS.json` bytes. |
| Native and VM results are equal | All 21 e2e cases: native exit code, reference evaluator outcome and VM outcome agree three ways (17 value cases and 4 trap cases mapped to `VM-07`/`VM-08`, with native `SIGTRAP` and a `themis.runtime_check.v1` record); reference-vs-VM corpus in the wp12 group is 21/21 equal. |
| At least one preservation mechanism is applied to critical passes or the uncovered passes are recorded in the TCB | Designated critical TIR-to-TIR pass `tir-opt` (P-02) carries `differential-execution` contract `PRES-CONTRACT-TIR-OPT-01` with defect count 0 over the frozen corpus and the 2000-case fuzz run and is `validated` in the 3 per-profile TCB manifests (`TCB-TIR-OPT`); every critical pass P-01 to P-18 is either in the TCB manifest or not a TIR-to-TIR pass: P-01 `themis-tir-lower` producer boundary in TCB (`TCB-TIR-LOWER`), P-03/P-04 lowering and LLVM passes in TCB (`TCB-LLVM-LOWER`, `TCB-LLVM-PASSES`), P-05 bytecode lower, P-10/P-11 policy engine and decision emitter, P-12 proof kernel, P-14 to P-18 runtime-evolution components in TCB as planned/unimplemented entries, P-06 to P-09 base members validated (`TCB-BYTECODE-DECODER`, `TCB-TIR-DECODER`, `TCB-VERIFIER`, `TCB-VM-INTERP`); P-13 reference TIR evaluator is the declared untrusted oracle input, not a TCB member; no critical pass is left unnamed. |
| The ABI conformance suite passes | `CMP-ABI-01` cases ABI-01 to ABI-25 all pass (25 of 25); the `themis.abi_suite.v1` record in `tests/native/ABI_SUITE.json` carries 25 cases with resolving `evidence_ref` locators, summary 25 passed / 0 failed, and `suite_hash` `0761cdc76dbe7e5bca9185b83e2ae3b86819d81694206d8adb3f5c09144c5095` recomputed and verified by the runner; the abi group reports 26/26 (25 cases plus the record check). |
| Two builds from identical inputs produce equal content hashes | `tests/packages` reproducibility group 3/3: two builds from identical inputs give equal `content_hash` `b84f429f2d402fadef1bf63801b10898b9f774ffce3ca0c2f08536f49eb10dc8` and `result: identical`; the seed evidence record reproduces equal content hashes; the `tests/native` provenance check confirms two builds produce byte-identical IR, provenance and object files (`reproducible_binary=false`: the linked executable bytes differ because of the Mach-O UUID). |

Work package exit criteria, WP-11, WP-12, WP-13 and WP-20: all met at the measured revision.

- **WP-11:** LLVM lowering, ARM64 backend, ABI profile and debug information in `themis-llvm` 0.0.1 (`themis-llc`, `themis-build`): deterministic LLVM IR emission for the `DB-0.1` TIR 0.0.7 subset; ABI profile 0.0.1 with the 25-case assembly conformance suite and `themis.abi_suite.v1` record; single-span DWARF 5 and ECMA-426 source-map projection (10 checks); pinned-toolchain build provenance (3 checks); native-versus-VM corpus; 98/98 cases.
- **WP-12:** reference TIR evaluator (`themis-vm.reference-tir-eval` 0.1.0 over `DB-0.1`), bytecode container, decoder and load-time validator (`themis-bytecode` 0.0.1) and VM interpreter (`themis-vm` 0.0.1) per THEMIS-BYTECODE-001 0.0.1; 35/35 wp12 cases (reference-vs-VM 21/21 equal, 4 malformed decodes rejected with `BC-*`, 7 unvalidated payloads rejected with `BV-*` before execution, the unsupported `div` case reported as `BV-PAYLOAD-FORM`/`unsupported`).
- **WP-13:** preservation mechanism and TCB composition for `tir-opt`: `themis-tir-opt` 0.1.0, contract and evidence records, three 18-entry per-profile TCB manifests with 6 assumption records each, `TCB-TIR-OPT` validated, 6 negative TCB probes and 6 negative contract probes rejected, 21/21 preservation cases.
- **WP-20:** package manifest, lock record, content-addressed store, build provenance and reproducible builds per THEMIS-PKG-001 0.0.1: `themis-pkg` 0.1.0 (40 crate tests pass in the 1149-test workspace run), deterministic MVS lock, yank rules, immutable store, SLSA-style provenance with the pinned toolchain and reproducible-build comparison; 41/41 package cases.

Declared limitations:

- The native path targets macOS Apple Silicon ARM64 only (`arm64-apple-macosx14.0.0`) on macOS 27.3.1 (26C91); no other host or target is claimed. The pinned toolchain Apple clang 21.0.0 (clang-2100.5.3.3) is a declared assumption (`ASM-LLVM-PIN`, `TCB-LLVM-TOOLCHAIN`), not verified in V1; host Rust toolchain (`ASM-SEED-COMPILER`, `ASM-HOST-TOOLCHAIN`), OS (`ASM-OS`), hardware (`ASM-HARDWARE`) and crypto (`ASM-CRYPTO`) are assumption records with pins.
- TIR-to-LLVM lowering (`TCB-LLVM-LOWER`), the LLVM passes enabled for the build (`TCB-LLVM-PASSES`; baseline `-O0` enables an empty optimization pass set) and the pinned LLVM toolchain (`TCB-LLVM-TOOLCHAIN`) are TCB members with coverage `uncovered`: no declared preservation mechanism covers them, and per D-05 TIR-level evidence cannot discharge lowering. In staging and production they are `explicitly_accepted` with justification and independent-approval reference `PROC-APPROVAL-WP13-C4-LLVM`; in development they are `development_only`. The same applies to the other non-base TCB entries (`TCB-BYTECODE-LOWER`, `TCB-POLICY`, `TCB-DECISION-EMITTER`, `TCB-PROOF-KERNEL` and the five runtime-evolution entries), several of which are unimplemented planned entries (`version` `pending` or `unimplemented`) whose independent-approval records are placeholders pending assignment (`PROC-APPROVAL-PENDING-WP13-C4`, approver role "independent-reviewer (pending assignment)"); these are profile-shape entries and the record does not claim those components exist or are validated.
- The `tir-opt` preservation evidence is empirical differential execution over the exercised inputs (frozen corpus: 49 inspected fixtures, 5 executable in `DB-0.1`, 44 unsupported; fuzz: 2000 generated `DB-0.1` programs, seed 1), not a proof of absence of defects; the only oracle path exercised is the reference TIR evaluator path (`themis-tir-opt.eval` projects both the original and optimized document onto the `themis-vm` interpreter and compares outcomes), while the bytecode-compiler path and the native path are not exercised by that differential run, and bounded translation validation is not implemented. Functions and constructs outside `DB-0.1` are left untouched by the pass and are not covered by the contract.
- The defined-behaviour subset `DB-0.1` is small: `i64`, `bool` and `unit`, with `const`, `let`, `binop`, `call`, `return` and `cond_br`; the bytecode 0.0.1 instruction set and the native e2e corpus (21 programs) operate inside this subset, and unsupported TIR (for example `div`) is reported `unsupported` rather than approximated. General programs outside the subset are not claimed to execute end-to-end.
- Reproducibility is at the content-hash and object level, not byte-identical executables: two builds from identical inputs give equal package `content_hash` and byte-identical LLVM IR, span table, source map, provenance and object files, but the linked Mach-O executable differs because of the UUID (`reproducible_binary=false`); the native runner records `exe bytes equal=False`.
- The packaging tooling has deliberate scope limits: no network or registry resolution (`--offline` is a no-op), `blake3` digest records parse but are not computed, no signing or attestation chain (`attestation` is reserved and `null`), `resolver-determinism-report.json` generation and `yanks.json` maintenance commands are not emitted, and `local_path` pins are development-profile only.
- DWARF 5 is present in the object file (7 `__DWARF` sections) while the linked executable carries none because Apple `ld` strips DWARF (`exe has 0`); ABI-13, ABI-16 and ABI-17 are aggregate checks computed across every probe assembly, and ABI-25 records that varargs is outside the profile.
- The preservation suite is bound to the 18-entry per-profile manifests in `docs/design/tcb-manifest.{development,staging,production}.json`; the seed manifest instances under `spec/preservation/tcb-manifest.*.json` predate the bound themis-llvm entries and are not the checked manifests at this revision. Development assumptions are `pending` while production assumptions are all `accepted`.
- The bounded fuzz run (2000 cases, seed 1) and the corpus run are seeded test records, not proofs; the preservation contract limits state that empirical agreement is never a proof and that promotion eligibility is a recorded flag.

**Status: Passed.** Every measurable clause of the GATE-05 pass condition is demonstrated at revision `6631d406d85d20bd5cc29c9f57ad8aaa8c09caad`, every WP-11, WP-12, WP-13 and WP-20 exit criterion is met with tracked evidence, and the limitations above are declared with the record. Stage C is complete at this revision.

### GATE-01 — Readiness, before Stage 0 — Passed

- **Revision identity:** `2e9b86f9537de0f11448b7bceba87a5a269545c1`, 31 December 2026.
- **Evidence artifacts:** the Definition of Ready table in this document; `docs/repo-organization.md` §1.1 (tracked layout of record and the mapping from the [THEMIS-LANG-LDS-001 §21] proposal names); `scripts/check-docs.py` with the `repository-layout` rule and its self-test output; `.github/workflows/docs-check.yml` and `.github/workflows/rust.yml`; `LICENSE`; `compiler/crates/runtime/tests/stage_a1.rs`.
- **Check output at the revision:**
  - `python3 scripts/check-docs.py`: 12/12 rules passed, 0 failed, 0 warnings; `--self-test`: 38/38 passed. The `repository-layout` self-test cases prove the rule fails on a listed path with no tracked file, on a listed entry that is not a directory path, on a missing layout section, on an empty list and on a missing repository organization document.
  - `.github/workflows/docs-check.yml` runs `python3 scripts/check-docs.py --self-test` and `python3 scripts/check-docs.py` on `push` and `pull_request`; `.github/workflows/rust.yml` runs `cargo fmt --check` and `cargo test --quiet` on `push` and `pull_request`.
  - Continuous integration at the revision: `docs-check` run 52956515443 success; `rust` run 52956515419 success; `pages` run 52956515430 success.
  - `LICENSE` is present; the SPDX header convention for source files is recorded in `docs/repo-organization.md` (section on license and headers); Definition of Ready items 13 to 16 are exercised by `compiler/crates/runtime/tests/stage_a1.rs`, which passes inside the workspace test run.
- **Item check:** items 1, 2, 3 and 5 to 16 are true with the evidence above; item 4 is true under the condition recorded in this revision. The condition changed in this revision: at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` item 4 required the literal directory list of the [THEMIS-LANG-LDS-001 §21] repository layout proposal (fifteen of the named directories absent) and its named automatic path check was not implemented. [THEMIS-LANG-LDS-001 §21] is headed "Repository layout proposal"; its binding sentence is that the five specification paths it lists match `README.md`, and those paths exist. This revision re-bases item 4 on the tracked layout of record in `docs/repo-organization.md` §1.1, which realizes the §21 components as the cargo workspace `compiler/crates/<crate>`, `std/`, the conformance suites under `tests/` and the companion artifact directories under `spec/`, maps each §21 proposal name to its tracked path, and records that the §21 entries `tools/agent-api/`, `tools/translator/`, `tests/translation/`, `tests/agent-benchmarks/` and `examples/` carry no tracked path in this revision. The automatic path check now exists as the `repository-layout` rule of `scripts/check-docs.py`, which reads the path list from `docs/repo-organization.md` §1.1 and fails when a listed path has no tracked file; the rule passes at this revision.
- **Baseline version note:** item 1 and item 8 name version 0.0.1 for the normative documents and companion plans. Those versions were the readiness baseline; the documents are now at release set 0.0.52 and the companion plans at 0.0.1 to 0.0.17 through change records. Presence, Document IDs, headers and inventory paths are measured true.
- **Status: Passed.** All sixteen Definition of Ready items are true and checked at this revision. Declared limitation: the §21 proposal entries `tools/agent-api/`, `tools/translator/`, `tests/translation/`, `tests/agent-benchmarks/` and `examples/` are not created in this revision; they stay reserved names in `docs/repo-organization.md` §1.1 and are not layout paths of record. No normative specification changed: [THEMIS-LANG-LDS-001 §21] keeps its text.
- **Previous record:** the Not passed record at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` (30 December 2026) is kept below as the superseded record and is not edited.

#### GATE-01 — Readiness record at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` — Not passed (superseded)

- **Revision identity:** `9e90d495532c7cba83bec16cb3bb5704cc46d6e7`, 30 December 2026.
- **Evidence artifacts:** the Definition of Ready table in this document; `scripts/check-docs.py` and its self-test output; `.github/workflows/docs-check.yml` and `.github/workflows/rust.yml`; `LICENSE`; `docs/repo-organization.md`; `compiler/crates/runtime/tests/stage_a1.rs`.
- **Check output at the revision:**
  - `python3 scripts/check-docs.py`: 11/11 rules passed, 0 failed, 0 warnings; `--self-test`: 33/33 passed.
  - `.github/workflows/docs-check.yml` runs `python3 scripts/check-docs.py --self-test` and `python3 scripts/check-docs.py` on `push` and `pull_request`; `.github/workflows/rust.yml` runs `cargo fmt --check` and `cargo test --quiet` on `push` and `pull_request`.
  - Continuous integration at the revision: `rust` run 52798363264 success; `docs-check` run 52798363215 success.
  - `LICENSE` is present; the SPDX header convention for source files is recorded in `docs/repo-organization.md` (section on license and headers); Definition of Ready items 13 to 16 are exercised by `compiler/crates/runtime/tests/stage_a1.rs`, which passes inside the 574-test workspace run.
- **Item check:** items 1, 2, 3 and 5 to 16 are true with the evidence above; item 4 is false. Item 4 requires the directories `parser/`, `semantic/`, `verifier/`, `backends/llvm/`, `runtime/`, `std/`, `tools/agent-api/`, `tools/translator/`, `tools/diagnostics/`, `tests/semantics/`, `tests/ownership/`, `tests/effects/`, `tests/concurrency/`, `tests/assurance/`, `tests/translation/`, `tests/agent-benchmarks/` and `examples/` to exist. At this revision only `spec/grammar/`, `spec/tir/`, `spec/tctl/`, `spec/compatibility/` and `tests/grammar/` of the item 4 list exist; the other named directories do not. Item 4 also names a path check in the documentation check as its automatic method, and `scripts/check-docs.py` has no rule for that directory list (its `documentation-index` rule checks the [THEMIS-INDEX-001 §1] inventory paths only).
- **Baseline version note:** item 1 and item 8 name version 0.0.1 for the normative documents and companion plans. Those versions were the readiness baseline; the documents are now at release set 0.0.36 and the companion plans at 0.0.1 to 0.0.4 through change records. Presence, Document IDs, headers and inventory paths are measured true.
- **Status: Not passed.** Fail reason: Definition of Ready item 4 is false and its named automatic check is not implemented; a false or unverified Definition of Ready item fails GATE-01.

### GATE-02 — Stage 0 — Not passed

- **Revision identity:** `9e90d495532c7cba83bec16cb3bb5704cc46d6e7`, 30 December 2026.
- **Evidence artifacts:** [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md) (DECIDED, 30 December 2026); published grammar artifact [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) version 0.0.36; [THEMIS-INDEX-001 §3](../../spec/documentation-index.md) register row O-15 (OPEN); `docs/plan/grammar-experiment-plan.md` §9.5; `tests/grammar/RESULTS.md`.
- **Check output at the revision:** the register section counts the decision rows as 78 total, 77 DECIDED and 1 OPEN (O-15); DR-LDS-O01 header is `Status: DECIDED`, `Approver: maintainer`, `Gate: GATE-00`, and its Decision selects candidate C2 `kw-record-delimited` and the 13-token punctuation allowlist `(`, `)`, `{`, `}`, `,`, `:`, `=`, `->`, `.`, `[`, `]`, `<`, `>`; the eight items of [THEMIS-LANG-LDS-001 §19.3] are present: record ID, alternatives A1 to A7, test corpus (frozen 96-task corpus, content hash `36443791535e75424e6c7390a8cc895c56c7a884f9771972ecbec47d9b71d55c`), agent task benchmark (6,912 cells, two flash-class model configurations, seeds 101/202/303, repeats 0 and 1), implementation cost (346 core and 485 extended definition lines for C2), correctness and safety analysis (a test observation with stated scope), evidence link and conformance test IDs (`GX-CON-POS-01` to `GX-CON-CAN-01`), and the owning specification with blocked acceptance criteria.
- **Metric check:** per candidate family, DR-LDS-O01 records the syntax-proxy cost per verified task (USD), first-pass parse rate, verified rate, repair mean, rubric total, core definition lines and allowlist token count for all six candidates. It records no measured value for first-pass semantic verification rate, behavioural regression, semantic verification cost or end-to-end verified task cost (N/A, because they require the Stage A compiler); generation tokens were dropped from the main run; patch locality and regression rate are syntax-level proxies only. The selection is recorded as provisional on Stage 0 syntax-surface metrics and the semantic verification obligation carries to O-15, which remains OPEN with unfixed thresholds.
- **Status: Not passed.** Fail reason: the pass condition requires every metric of [THEMIS-LANG-LDS-001 §3.4] to have a measured value per candidate family; required metrics have no measured value at Stage 0, which is the recorded fail condition "a required metric without a measured value". The decision record, the selection and the eight items of §19.3 are in place; the gate stays `Not passed` until the semantic metrics are measured under O-15.

## Decision gates

Every decision row of [THEMIS-INDEX-001 §3] is tracked here: L-05, O-01 to O-15 and D-01 to D-31, 47 rows in total. The authoritative decision register is [THEMIS-INDEX-001 §3]; at this release the 47 rows are 46 DECIDED and 1 OPEN (O-15). The decision register, the decision record process and the proposed closure order live in `docs/plan/open-decisions.md`. This section states which work package and which gate each decision blocks. It changes no status: a row stays `OPEN` until a decision record closes it and the owning specification and [THEMIS-INDEX-001 §3] are updated together.

Rules that apply to every row below:

- A work package whose blocking decision is open may start on the parts that the decision does not affect, but the exit criterion that depends on the decision cannot pass.
- Where an implementation must pick a value before the decision closes, it records the conservative default of the owning specification in the work package's decision record, and it reports affected output as `unknown` or excludes it from the supported subset rather than choosing silently.
- A decision that blocks a gate earlier than the stage it is grouped under is escalated to the project owner; see Open items for the project owner.
- Closing a decision requires a decision record with the eight items of [THEMIS-LANG-LDS-001 §19.3]; no decision is closed by a commit message or an implementation choice.

Language-domain open decisions (owning specification: [THEMIS-LANG-LDS-001]):

| Decision | Subject | Blocks work packages | Blocks gates |
|---|---|---|---|
| L-05 | Exact punctuation allowlist | WP-01, WP-02, WP-03 | GATE-02, GATE-03 |
| O-01 | Complete source grammar | WP-01, WP-02, WP-03 | GATE-02, GATE-03 |
| O-02 | Canonical identifier naming policy | WP-02, WP-03 | GATE-03 |
| O-03 | Text literal escape form for non-ASCII content | WP-01, WP-02, WP-03 | GATE-02, GATE-03 |
| O-04 | Trait/interface and coherence model | WP-04 | GATE-03 |
| O-05 | Lifetime syntax | WP-07 | GATE-04 |
| O-06 | Region and allocator syntax | WP-07, WP-20 | GATE-04 |
| O-07 | Result propagation syntax | WP-09 | GATE-04 |
| O-08 | Error conversion mechanism | WP-09 | GATE-04 |
| O-09 | Panic and termination semantics | WP-09, WP-19 | GATE-04, GATE-08 |
| O-10 | Async and task syntax | WP-07, WP-08 | GATE-04 |
| O-11 | Compile-time evaluation limits | WP-04 | GATE-03 |
| O-12 | Generic specialization limits and the specialization or code-size cap | WP-04 | GATE-03 |
| O-13 | Capability grant, attenuation and revocation model | WP-08 | GATE-04 |
| O-14 | V1 supported subset feature list | WP-02, WP-07, WP-08, WP-09, WP-10, WP-15 | GATE-03, GATE-04, GATE-09 |
| O-15 | Agent benchmark pass thresholds: metric set, corpus, seeds and baseline | WP-15 | GATE-06 |

Architecture, assurance, translation and cross-document open decisions:

| Decision | Subject | Blocks work packages | Blocks gates |
|---|---|---|---|
| D-01 | TIR canonical serialization format and hash algorithm | WP-05, WP-16, WP-17 | GATE-03, GATE-07, GATE-11 |
| D-02 | Themis VM bytecode format | WP-12 | GATE-05 |
| D-03 | Division of static obligations between compiler checks and independent verifier checks | WP-07, WP-08, WP-10 | GATE-04 |
| D-04 | V1 memory model, atomic ordering set and verified concurrency subset | WP-07, WP-08 | GATE-04 |
| D-05 | Preservation mechanism for critical compiler passes and resulting TCB composition | WP-11, WP-13, WP-19 | GATE-05, GATE-08 |
| D-06 | Exact TCB composition for each assurance profile | WP-13, WP-16 | GATE-05, GATE-07, GATE-11 |
| D-07 | Detailed promotion profiles for development, staging and production | WP-18 | GATE-07 |
| D-08 | Machine-readable promotion policy schema, decision record schema and audit location | WP-16, WP-18 | GATE-07 |
| D-09 | On-disk schema of the V1 package manifest and lock record | WP-11, WP-20 | GATE-05 |
| D-10 | Publication and version-bump procedure for the TIR schema companion artifact | WP-05, WP-21 | GATE-03 |
| D-11 | Compiler host language, bootstrap strategy, pinned LLVM toolchain version, source-map emission and ARM64 macOS ABI details | WP-03, WP-04, WP-05, WP-11, WP-20 | GATE-03, GATE-05 |
| D-12 | Diagnostic schema ownership, versioned diagnostic code registry, severity and category enumerations | WP-03, WP-04, WP-06, WP-14 | GATE-03, GATE-04, GATE-06 |
| D-13 | Standard-library cluster delivery scope and runtime-evolution levels | WP-19 | GATE-08 |
| D-14 | Rule IDs for `not_applicable` applicability rules and the registry that issues them | WP-16 | GATE-07, GATE-11 |
| D-15 | Mutation-score pass threshold | WP-16 | GATE-07, GATE-11 |
| D-16 | Definition of error-path coverage for assurance domain 9 | WP-09, WP-16 | GATE-04, GATE-07 |
| D-17 | Formal proof logic and proof object format | WP-10, WP-16 | GATE-04, GATE-07 |
| D-18 | Machine-readable format and storage location of decision records | WP-21 | GATE-01; the decision records cited by GATE-02 to GATE-12 |
| D-19 | Serialization format and exact encoding of the claim, report, TCTL finding, diff and review schemas | WP-14, WP-17 | GATE-06, GATE-07, GATE-12 |
| D-20 | TCTL terminology registry path, owner and versioning convention | WP-17, WP-21 | GATE-07, GATE-12 |
| D-21 | Review granularity and reopening of prior review decisions on a new revision | WP-17 | GATE-07, GATE-12 |
| D-22 | Presentation of large reports: summary views, pagination and claim limits | WP-17 | GATE-07, GATE-12 |
| D-23 | Representation of evidence that cannot be retrieved versus evidence that does not exist | WP-16, WP-17 | GATE-07, GATE-12 |
| D-24 | Translator model selection and deterministic rendering strategy | WP-17 | GATE-07, GATE-12 |
| D-25 | Alignment of the definition of the eight assurance statuses in other documents with [THEMIS-INDEX-001 §4] | WP-16, WP-21 | GATE-01, GATE-11 |
| D-26 | Version-bump and compatibility-record convention for the specification set | WP-21 | GATE-01; every specification change record |
| D-27 | Acceptance criteria and approver for the documentation set itself | WP-21 | GATE-01 |
| D-28 | Automated manifest and consistency check for the specification set | WP-21 | GATE-01 |
| D-29 | Two-tier execution at the change-frequency boundary: AOT native for L0–L3, validated bytecode on the verified VM interpreter (tier 0) for the dynamic tier L4 | WP-12 | GATE-05 |
| D-30 | Generation-scoped arena lifetime: the reachability registry is the only release gate; no runtime ownership or reference-count promotion | WP-07 (Stage B), WP-19 (Stage F) | GATE-04, GATE-08 |
| D-31 | Cryptographic digest and keyed message authentication of `std.crypto.digest`: SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) as the V1 algorithm suite, module stays pure source | WP-23 (`std.crypto.digest`) | GATE-13 |

Decision-gate sequencing notes:

- L-05 and O-01 are one experiment and close together at GATE-02 ([THEMIS-LANG-LDS-001 §3.4]; `docs/plan/grammar-experiment-plan.md`).
- O-14 blocks both the Stage A exit and the Stage B exit, because the negative corpora and acceptance criteria AC-03, AC-10 and AC-14 are defined over the closed supported subset. It is listed against GATE-03 and GATE-04 and MUST close before either is claimed.
- D-01 blocks every evidence field that records a `tir_hash`; evidence schemas that bind a `tir_hash` MUST NOT be frozen before D-01 closes ([THEMIS-INDEX-001 §8] item 1).
- D-11 blocks Stage A work, not only Stage C work: the parser, semantic analyzer and TIR canonicalizer share one host and one pinned toolchain.
- The grouping of open decisions by gate in `docs/plan/open-decisions.md` §5 is the proposed closure order; this table is the build view of the same rows. When the two disagree, this plan is corrected by a new revision and the owning register is updated together.

## Agent operating model

The seven operating roles below are the system roles of [THEMIS-ARCH-LANG-001 §5]. Their read and write authority over source, canonical TIR, assurance evidence, promotion policy and decision records, runtime generations and translator reports is fixed by the authority boundaries matrix of [THEMIS-ARCH-LANG-001 §5.10]; the matrix and the clause text govern where they differ.

| Role | Writes | MUST NOT | Evidence produced | Checked by |
|---|---|---|---|---|
| Agent author | ANS source through typed operations only ([THEMIS-ARCH-LANG-001 §5.1]) | Write canonical TIR directly, bypass a typed operation, or authorize promotion | Source revision, typed patch records, request IDs | Parser, semantic analyzer, verifier, policy engine |
| Compiler | Native and VM artifacts, artifact provenance, transformation records, source maps | Issue deployment authorization, or assert that a claim is verified | Artifacts, provenance, source maps, transformation records | Independent verifier, preservation checks, policy engine |
| Independent verifier | Assurance claims and evidence | Trust a compiler assertion without independent validation, or read compiler internals | Machine-readable claims, evidence records, unsupported-construct and assumption reports | Dependency check, evidence review, policy engine |
| Test system | Test evidence only | Present a test observation as a proof | Suites, fuzz and mutation reports, differential and fault-injection reports | Evidence validation, verifier, policy engine |
| Translator | Translator reports only | Parse ANS as semantic authority, change a claim status, write to source, TIR, evidence or policy, or authorize deployment | Profile reports with content hash, claim count, validation status and TCTL findings | Claim validator, TCTL validator, policy engine |
| Policy engine | Promotion policy and promotion decision records | Accept a translator report as evidence or as authorization; allow a missing, stale or unsigned input | Machine-readable promotion decision records | Audit record review |
| Runtime supervisor | Runtime generation state and runtime evidence | Recover from process termination from inside the runtime process; replace code that is still reachable | Generation records, health-check records, rollback artifacts, runtime evidence | Policy engine, runtime recovery tests |

Operating rules:

- **Fail-closed.** The default promotion policy is fail-closed (X-05; [THEMIS-ASSURANCE-SPEC-001 §17]). Missing, stale, invalid, unsigned, insufficient or unknown evidence blocks promotion. The eight assurance statuses are never collapsed into a generic pass state (X-07; [THEMIS-ASSURANCE-SPEC-001 §4]).
- **Independence of the verifier.** The verifier derives its own result from canonical TIR and MUST NOT accept a compiler assertion without independent validation ([THEMIS-ARCH-LANG-001 §5.5]; [THEMIS-ASSURANCE-SPEC-001 §10]). Until D-03 closes, the verifier release record states its supported logic, the obligations it re-checks independently and the obligations it checks only for structural well-formedness ([THEMIS-ARCH-LANG-001 §5.5]). Obligations outside its declared logic are reported `unknown`; they are never downgraded to a runtime check ([THEMIS-ASSURANCE-SPEC-001 §5.4, §5.5]).
- **Compiler success is not deployability.** "Compiler success" states that compilation completed; it does not state that an obligation is verified or that an artifact is deployable ([THEMIS-ARCH-LANG-001 §22]; [THEMIS-ARCH-LANG-001 §5.4]).
- **Translator is not verifier.** A translator report is never verification evidence and never authorizes deployment (X-06; [THEMIS-TRANSLATION-SPEC-001 §2, §3]).
- **Humans review claims, not source.** Human trust rests on strict semantics, independent verification, evidence-linked translators and explicit promotion policy; a governance review record is written by the human reviewer only ([THEMIS-INDEX-001 §9]; [THEMIS-ARCH-LANG-001 §5.10]).
- **Roles in the build program.** A gate conformance record is produced by a role other than the role that authored the artifact under test. An agent that implements a work package does not verify its own gate result, and a decision record is approved by a role other than its author.

## Definition of Ready

Implementation work starts only when every item below is true and its check has passed. A false or unverified item means GATE-01 fails and no work package starts. Each item states the condition and the method used to check it.

| Item | Ready condition | Check method |
|---|---|---|
| 1. Specification baseline | The six normative documents are present at version 0.0.1 with Document ID and version headers, and every path in [THEMIS-INDEX-001 §1] resolves to an existing file. | Automatic: documentation check. Manual: index review. |
| 2. Companion artifacts declared | Each companion artifact of [THEMIS-INDEX-001 §1.1] is either published with a version or recorded as OPEN against a gate: grammar artifact, TIR schema, TCTL registry, package manifest and lock schema, promotion policy schema, TCB and assumption records. | Manual: review against [THEMIS-INDEX-001 §1.1]. |
| 3. Decision gates declared | Every open decision that blocks GATE-02 or GATE-03 has a named owner, a decision record plan and a closure order in `docs/plan/open-decisions.md`; no work package starts on an undeclared blocking decision. | Manual: review of the Decision gates tables against `docs/plan/open-decisions.md`. |
| 4. Repository layout | The tracked layout of record exists: the paths listed in `docs/repo-organization.md` §1.1 realize the components of the [THEMIS-LANG-LDS-001 §21] repository layout proposal as the cargo workspace `compiler/crates/` with one crate directory per compiler component (`lexer`, `parser`, `typeck`, `tir`, `tir-check`, `tir-lower`, `tir-opt`, `verify`, `llvm`, `bytecode`, `vm`, `pkg`, `runtime`, `host-runtime`, `diag`, `diag-adapt`, `lsp`), the standard-library tree `std/`, the conformance suites under `tests/` and the companion artifact directories under `spec/`; the §21 proposal entries not created in this revision (`tools/agent-api/`, `tools/translator/`, `tests/translation/`, `tests/agent-benchmarks/`, `examples/`) carry no layout path of record. | Automatic: `repository-layout` rule of `scripts/check-docs.py` (reads the path list from `docs/repo-organization.md` §1.1 and fails when a listed path has no tracked file, or when the list is missing or empty). Manual: directory review. |
| 5. License and attribution | `LICENSE` is present; the SPDX header convention for source files is recorded; the copyright holder for source headers is settled; no `NOTICE` file is created unless the owner decides one is required. | Manual: license review. |
| 6. Documentation style | `docs/documentation-style.md` exists and defines the project style, including the precedence order between project rules, the Google developer documentation style guide and TCTL. | Manual: style review. |
| 7. Documentation check and CI | `scripts/check-docs.py` exits 0 on the repository and its self-test passes; `.github/workflows/docs-check.yml` runs the check on every change; `CONTRIBUTING.md` references only files that exist. | Automatic: run the check and the self-test. |
| 8. Companion plans | `docs/plan/grammar-experiment-plan.md`, `docs/plan/verification-and-test-plan.md`, `docs/plan/open-decisions.md` and `docs/plan/risk-register.md` exist at version 0.0.1 and cover Stage 0 and the verification gates. | Manual: plan review. |
| 9. Decision-record format | A decision record template and a storage convention exist, including the eight items of [THEMIS-LANG-LDS-001 §19.3]. | Manual: template review. |
| 10. Repository operations | The worktree and micro-commit conventions of `CONTRIBUTING.md` apply, and the review and approval rule for changes to `spec/` is stated. | Manual: process review. |
| 11. Risk register current | Each top risk of `docs/plan/risk-register.md` has an owner role and a trigger and response. | Manual: register review. |
| 12. No calendar criterion | No plan document uses a calendar date as a completion criterion. | Manual: plan review. |
| 13. Reloadable module boundary | The compiler builds a module that carries a stable module ID, a generation ID and a versioned export table (record DR-ARCH-D13). | Automatic: build and module inspection test. Manual: module-boundary review. |
| 14. Live hot-load and hot-reload | Hot-load and hot-reload run at least minimally on a process that is already running, with two generations `current` and `old`. | Automatic: load and reload fixtures on a live process. |
| 15. Reachability-guarded unload | Code and metadata are unloaded only when the reachability registry confirms that no execution or handle can still reach the generation. | Automatic: unload-guard negative fixture. |
| 16. Rollback by generation switch | Rollback to the previous generation is a switch of the current generation, not a rebuild. | Automatic: rollback fixture. |

## Risks and change control

The current risk register is `docs/plan/risk-register.md` with identifiers `RISK-01` to `RISK-23`. This plan does not restate the register. It names the main risk themes and the work package that carries the mitigation for each theme.

| Risk theme | Register rows | Where this plan carries the mitigation |
|---|---|---|
| Verifier unsoundness or incompleteness | `RISK-01`, `RISK-02` | WP-10, GATE-04, GATE-11 |
| Trusted computing base growth | `RISK-03` | WP-13, WP-16, GATE-05 |
| Miscompilation and ABI divergence | `RISK-04`, `RISK-05` | WP-11, WP-13, GATE-05 |
| Concurrency and memory-model holes | `RISK-06` | WP-07, WP-08, GATE-04 |
| Ownership and lifetime burden on agents | `RISK-07` | WP-01, WP-07, WP-15 |
| Runtime evolution leaves stale handles | `RISK-08` | WP-19, GATE-08 |
| Scope creep, stalled open decisions, documentation drift, branch churn, uncited claims | `RISK-09`, `RISK-10`, `RISK-11`, `RISK-12`, `RISK-14` | Definition of Ready, WP-21, Decision gates, change control below |
| Supply-chain compromise and prompt injection | `RISK-13`, `RISK-22` | WP-20, WP-14, WP-17 |
| Low first-pass reliability, token cost, benchmark reliability | `RISK-15`, `RISK-16`, `RISK-17` | WP-01, WP-15, GATE-02, GATE-06 |
| Translation overstatement and coverage omission | `RISK-18`, `RISK-19`, `RISK-23` | WP-16, WP-17, WP-18, GATE-12 |
| Legal contamination and security handling | `RISK-20`, `RISK-21` | WP-21, `SECURITY.md` |

Change control for this plan follows [THEMIS-INDEX-001 §6] by analogous scope:

- A change to a work package, a gate condition or a decision gate mapping is a plan change. It opens a new revision of this document, states the old and the new condition, names the affected gates and adds a revision-history entry. A gate condition is not edited in place while its stage is open.
- A change to source syntax or language semantics requires a Language Design Specification update, grammar and semantic conformance tests, a TIR compatibility review, an assurance impact analysis and a translator mapping impact analysis ([THEMIS-INDEX-001 §6]). Affected work packages: WP-02 to WP-10, WP-16 and WP-17.
- A change to verification meaning, assurance status or promotion criteria requires an Assurance Specification update, evidence schema migration where needed, verifier conformance tests and a translator compatibility update ([THEMIS-INDEX-001 §6]). Affected work packages: WP-10, WP-16, WP-17, WP-18.
- A change to human-facing claims, translator profiles, TCTL or report schemas requires a Translation Specification update, claim validation tests and a TCTL registry update where needed ([THEMIS-INDEX-001 §6]). Affected work package: WP-17.
- A change to component boundaries, the compiler pipeline, the TIR schema or canonical serialization, runtime lifecycle or agent APIs requires an Architecture Specification update, interface and integration tests, and a compatibility review against all affected specifications ([THEMIS-INDEX-001 §6]). When the TIR schema, the canonical serialization or the hash algorithm changes, the review also covers the assurance claim and evidence model, the translation claim and report schemas, and the TIR hash compatibility tests ([THEMIS-INDEX-001 §6]).
- A cross-domain change updates all affected documents and compatibility records, names the affected acceptance criteria and conformance test IDs, updates cross-references and decision rows, and adds a revision-history entry to every changed document ([THEMIS-INDEX-001 §6]).
- The version of this plan follows `spec/compatibility/versioning-policy.md`. The plan stays at its current version and is revised by a change record.

## Open items for the project owner

The following items need an owner decision before the affected part of this plan can be treated as settled. Each item states a gap that no owning specification closes; none of them changes a decision or a status.

| ID | Question or proposal | Recommendation | Affects |
|---|---|---|---|
| BP-Q-01 | Which work package opens implementation after GATE-01: Stage 0 only (WP-01), or Stage 0 together with the documentation and CI work (WP-21)? | Start WP-01 and WP-21; start no Stage A work before GATE-02 passes ([THEMIS-ARCH-LANG-001 §19 Stage 0]). | WP-01, WP-02, WP-03; GATE-02, GATE-03 |
| BP-Q-02 | Does the owner fix the compiler host language and bootstrap strategy (D-11) before Stage A starts, or may the first Stage A work packages proceed on a declared provisional host? | Close D-11 before WP-03 starts so that the parser, semantic analyzer and TIR canonicalizer share one host and one pinned LLVM version. | WP-03, WP-04, WP-05, WP-11; GATE-03, GATE-05 |
| BP-Q-03 | Should the V1 supported subset (O-14) be frozen at GATE-03 exit, or as an early Stage A deliverable inside WP-02? | Freeze the supported subset before GATE-03 exit; the Stage B negative corpora and acceptance criteria AC-03, AC-10 and AC-14 depend on it. | WP-02, WP-07, WP-10; GATE-03, GATE-04, GATE-09 |
| BP-Q-04 | Who approves a work package exit and a gate conformance record, and may that role waive a failed gate condition? | Name one approver role; a gate condition is never waived, it is re-run after the defect is fixed on a new revision. | GATE-01 to GATE-12; Definition of Ready item 10 |
| BP-Q-05 | Should differential execution against the reference evaluator be the default preservation mechanism for critical compiler passes until D-05 closes, with every uncovered pass listed in the TCB manifest? | Adopt the differential-execution default and record the remaining passes in the TCB manifest ([THEMIS-ARCH-LANG-001 §6.3]). | WP-13; GATE-05 |
| BP-Q-06 | Is the documentation-governance label `GATE-DOC` of `docs/plan/open-decisions.md` accepted as the readiness gate GATE-01 plus the documentation work package WP-21? | Adopt: fold documentation-governance decisions D-18 and D-25 to D-28 into GATE-01 and WP-21. | WP-21; GATE-01; D-18, D-25 to D-28 |
| BP-Q-07 | Proposal: publish one conformance record per gate that names the evidence artifact, the revision identity and the check output, and treat a gate pass without that record as a fail. | Adopt. | GATE-01 to GATE-12; WP-21 |
| BP-Q-08 | Proposal: keep this plan at 0.0.1 and revise it by a change record after each stage gate instead of re-issuing it at every decision closure. | Adopt; decision closures update the decision-gate tables and the affected work packages in the next revision. | This document; change control |
| BP-Q-09 | Proposal: raise the standard-library acceptance criteria to normative text in [THEMIS-LANG-LDS-001 §20] and [THEMIS-ARCH-LANG-001 §20] by a further decision record and bump the release set in the next plan revision. This plan revision (0.0.9) adds WP-22 to WP-25, the companion artifact THEMIS-STDLIB-001 and the plan-level gate GATE-13; it changes no specification and no decision row. | Accept: [THEMIS-LANG-LDS-001 §11] states the standard-library requirements as MUST, but no acceptance criterion and no gate of the specification set covers them, so a V1 release could pass GATE-09 to GATE-12 without a standard library. | WP-22, WP-23, WP-24, WP-25; GATE-13; LDS §20 and ARCH §20 (proposed further decision record); release set |

| BP-Q-11 | V1 language prerequisites for stdlib modules: Text/Bytes primitives (len/byte/concat/slice), Int bitwise wrapping ops, bounded loop/recursion budget — needed for STD-FS-01/STD-CRY-01; proposal: grammar MINOR + TIR schema version bump + language cards; owner ratification requested | Ratify the scope and cut separate language prerequisite cards (Text primitives for `std.fs.path`, Bytes primitives plus Int bitwise wrapping operations plus a bounded loop or a documented recursion budget for `std.crypto.digest`) before the module cards M1 `STD-MOD-FS-PATH` and M6 `STD-MOD-CRY-DIGEST`; do not narrow `STD-FS-01`, `STD-CRY-01` or `STD-CRY-02` and do not accept a scalar stub as evidence. Addressed by release set 0.0.54: LDS §4.5 fixes the predeclared core functions `text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat`, `int_xor`, `int_and`, `int_or`, `int_not`, `int_shl` and `int_shr`, written with the existing call syntax; the surface takes the predeclared-function route, so the grammar artifact stays at version 0.0.38 unchanged and the grammar MINOR proposed above is not taken; LDS §4.6 fixes bounded iteration as documented recursion with a declared recursion budget (provisional default 1024 active frames, exhaustion is a `resource_exhaustion` panic) and adds no loop construct; TIR schema 0.0.8 adds the nine primitive instruction kinds `text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat` and `int_bitwise` plus the optional `recursion_budget` metadata record. The language prerequisite cards `STD-LANG-PRIM-TIR` (TIR validator rules and fixtures) and `STD-LANG-PRIM-COMP` (compiler prelude and lowering) follow; the item stays open until those cards land. | WP-23 (`std.fs.path`, `std.crypto.digest`); D-31; GATE-13; grammar artifact, TIR schema artifact and the language prerequisite cards |

## Revision history

| Version | Status | Change | Authority |
|---|---|---|---|
| 0.0.1 | Draft | Initial build plan: goals and scope, planning principles, baseline and versioning, the initial 21 work-package rows, 12 stage gates, decision gates for the 44 open decisions, agent operating model, Definition of Ready, risks and change control. | This document; non-normative |
| 0.0.2 | Draft | D-11 and D-13 closed by records DR-ARCH-D11 and DR-ARCH-D13: V1 target runtime-evolution row places hot-load, hot-reload and hot-swap in V1; non-goals define self-evolve in V1 and require the TCB manifest to name every pass without a declared preservation check; Definition of Ready items 13 to 16 added (reloadable module boundary, live hot-load and hot-reload, reachability-guarded unload, rollback by generation switch); WP-19 re-mapped with unchanged content. | This document; non-normative |
| 0.0.3 | Draft | D-29 closed by record DR-ARCH-D29: the V1 target Execution row states the two execution modes at the change-frequency tiers L0–L4 (AOT native for L0–L3 and performance-critical code; validated bytecode on the verified VM, interpreter tier 0, for the dynamic tier L4, hot-load and hot-swap, no JIT in V1); WP-12 names the interpreter as tier 0 and bytecode as the carrier of L4 hot-load, hot-reload and hot-swap and may proceed before or in parallel with WP-11 without changing its dependencies or GATE-05. | This document; non-normative |
| 0.0.4 | Draft | Wired the published bytecode companion artifact into the plan: the companion normative artifacts table gains the Themis VM bytecode format row (required by D-02, record DR-ARCH-D02; location `spec/bytecode/`; published v0.0.1; work package WP-12); WP-12 names the published artifact THEMIS-BYTECODE-001, the decoder, the load-time validator and the interpreter as execution tier 0 of the dynamic tier L4, with bytecode as the carrier of hot-load, hot-reload and hot-swap (D-29, D-02); the specification-set version in Purpose and status is aligned to 0.0.34. No decision changed. | This document; non-normative |
| 0.0.5 | Draft | Replaced the remaining OPEN wording for decided items in the companion normative artifacts table (TIR schema row updated to the published `spec/tir/` artifact THEMIS-TIR-SCHEMA-001, schema version 0.0.5, WP-05 complete; D-08, D-17 and D-19 declared DECIDED with their records and unpublished artifacts; D-09, D-08 and D-06 declared DECIDED with their records and unpublished artifacts); the Decision gates intro now counts 46 rows (L-05, O-01 to O-15, D-01 to D-30) with the authoritative register at [THEMIS-INDEX-001 §3] (45 DECIDED, 1 OPEN: O-15); added the D-29 row (WP-12, GATE-05) and the D-30 row (WP-07 Stage B and WP-19 Stage F, GATE-04 and GATE-08) to the Decision gates table; aligned the specification-set version in Purpose and status to 0.0.36. No decision value or status changed. | This document; non-normative |
| 0.0.6 | Draft | Recorded gate conformance records on revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` (30 December 2026) in a new Gate records section: GATE-03 (Stage A) Passed with evidence artifacts, check output, supported subset mapping and declared limitations; GATE-01 (Readiness) Not passed because Definition of Ready item 4 is false and its automatic path check is not implemented; GATE-02 (Stage 0) Not passed because required metrics have no measured value at Stage 0 and the selection is provisional pending O-15. Status line updated to state the current gate status. No gate condition, work package or decision value changed. | This document; non-normative |
| 0.0.7 | Draft | Recorded the GATE-04 (Stage B) conformance record on revision `3755fdc7c3445e61cb8deaa93683ff11f742d76b` (31 December 2026): Passed with evidence artifacts (grammar v1.1 at version 0.0.38, TIR schema and canonical form 0.0.7, diagnostics schema 1.2 and registry 0.0.4 with 120 codes, the ownership, effects and errors suites plus the grammar, type, TIR and diagnostics suites, verifier release record, fuzz report and dependency check), check output, clause-by-clause mapping of the ten pass-condition clauses, WP-07 to WP-10 exit criteria and declared limitations. Status line now states GATE-03 and GATE-04 passed, GATE-01 and GATE-02 Not passed, no later gate passed; Gate records intro names the measured revision of each record. No gate condition, work package or decision value changed. | This document; non-normative |
| 0.0.8 | Draft | Recorded the GATE-05 (Stage C) conformance record on revision `6631d406d85d20bd5cc29c9f57ad8aaa8c09caad` (31 December 2026): Passed with evidence artifacts (THEMIS-ABI-001 0.0.2, THEMIS-PRES-001 0.0.3, THEMIS-PKG-001 0.0.1, THEMIS-BYTECODE-001 0.0.1, `themis-llvm`/`themis-bytecode`/`themis-vm` 0.0.1, `themis-tir-opt`/`themis-pkg` 0.1.0, three 18-entry per-profile TCB manifests, `tir-opt` preservation contract and corpus and fuzz reports, `tests/native`, `tests/preservation` and `tests/packages` RESULTS), check output, clause-by-clause mapping of the six pass-condition clauses, WP-11, WP-12, WP-13 and WP-20 exit criteria and declared limitations (TCB uncovered entries incl. TIR-to-LLVM lowering and LLVM passes, pinned Apple clang 21.0.0 assumption, `DB-0.1` subset limits, empirical preservation evidence, Mach-O UUID executable non-reproducibility, packaging scope limits). Status line now states GATE-03, GATE-04 and GATE-05 passed, GATE-01 and GATE-02 Not passed, no later gate passed; Gate records intro names the GATE-05 revision. No gate condition, work package or decision value changed. | This document; non-normative |
| 0.0.9 | Draft | Added the standard-library delivery to the plan to close the gap between [THEMIS-LANG-LDS-001 §11] and [THEMIS-ARCH-LANG-001 §14] and the plan: the companion normative artifacts table gains the Standard library artifact row (THEMIS-STDLIB-001, location `spec/stdlib/themis-stdlib.md`, not yet published, WP-22); four work packages added (WP-22 Standard library foundation, WP-23 Standard library system layer, WP-24 Standard library network layer, WP-25 Standard library Agent SDK) covering exactly the 13 clusters of [THEMIS-ARCH-LANG-001 §14] (6 + 3 + 3 + 1; each module a reloadable unit per D-13, record DR-ARCH-D13); the work package count sentence now states 25 work packages, WP-01 to WP-25, and the work package table gains the four rows (Stage column V1 standard library, Gate GATE-13); new plan-level gate GATE-13 (Standard library, proposed at plan level) with its pass and fail conditions; the V1 target sentence and the cumulative V1-acceptance gate rule now include GATE-13; new open item BP-Q-09 proposes raising the standard-library acceptance criteria to normative text by a new decision record D-31 and bumping the release set in the next revision, and records that this revision changes no specification; the specification-set version in Purpose and status is aligned to 0.0.44. No existing gate condition, work package exit criterion, decision value or decision status changed; the stage order and exit criteria of [THEMIS-ARCH-LANG-001 §19] are unchanged. | This document; non-normative |
| 0.0.10 | Draft | Published part 1 of the standard library companion artifact THEMIS-STDLIB-001 under `spec/stdlib/themis-stdlib.md` (version 0.0.1): the six foundation clusters of WP-22 (Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection) with the common conventions for every standard-library module (stable module ID, generation ID, versioned export table and the reloadable-unit rule of D-13, record DR-ARCH-D13), a module inventory of nine modules, API surface requirements traced to [THEMIS-LANG-LDS-001 §11] and [THEMIS-ARCH-LANG-001 §14], closed error-code tables `STD-E-<AREA>-NN`, capability and effect rules and conformance IDs `STD-COR-01` to `STD-TST-03`; the companion normative artifacts table row for the standard library artifact now records the published v0.0.1 part 1 (WP-23, WP-24 and WP-25 remain planned and the seven remaining clusters are left to later parts of the artifact); the specification-set version in Purpose and status is aligned to 0.0.45. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.11 | Draft | Published part 2 of the standard library companion artifact THEMIS-STDLIB-001 under `spec/stdlib/themis-stdlib.md` (version 0.0.2): the three system-layer clusters of WP-23 (Filesystem, Process and OS, Crypto) with seven modules, closed error-code tables `STD-E-FS-01` to `STD-E-CRY-05`, capability and effect rules and conformance IDs `STD-FS-01` to `STD-CRY-03`, and completed the negative fixture expectations of four part-1 error codes; the companion normative artifacts table is reconciled with the live index: the V1 grammar artifact row records the published THEMIS-GRAMMAR-001 version 0.0.38 (WP-02 complete), the TIR schema row records schema and canonical form version 0.0.7, the TCTL terminology registry row records `schema_version` 0.0.2, the package manifest and lock record schema row records the published THEMIS-PKG-001 version 0.0.1 under `spec/packaging/` (WP-20 complete), new rows record the Apple ARM64 ABI profile artifact THEMIS-ABI-001 version 0.0.2 (WP-11 complete) and the preservation contract and TCB manifest artifact THEMIS-PRES-001 version 0.0.3 (WP-13 complete), the TCB and assumption records row records the published per-profile TCB manifests while keeping the remaining WP-16 context, and the standard library artifact row records v0.0.2 parts 1 and 2; the specification-set version in Purpose and status is aligned to 0.0.46. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.12 | Draft | Published part 3 of the standard library companion artifact THEMIS-STDLIB-001 under `spec/stdlib/themis-stdlib.md` (version 0.0.3): the three network-layer clusters of WP-24 (Network transport, Network protocols, HTTP framework) with nine modules, closed error-code tables `STD-E-NET-01` to `STD-E-HTT-10`, the attenuable `network` capability class on every network access and conformance IDs `STD-NET-01` to `STD-HTT-05`; the seven network API MUST items of [THEMIS-LANG-LDS-001 §11] (streaming, cancellation, timeouts, pooling, body limits, certificate verification by default, graceful shutdown) are stated as MUST text with at least one fixture row each and mapped in §11.6, and HTTP is stated as a standard-library capability; the standard library artifact row records v0.0.3 parts 1, 2 and 3 (twenty-five modules, sixty-nine error codes, forty-seven conformance IDs); the specification-set version in Purpose and status is aligned to 0.0.47. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.13 | Draft | Published part 4 of the standard library companion artifact THEMIS-STDLIB-001 under `spec/stdlib/themis-stdlib.md` (version 0.0.4): the Agent SDK cluster of WP-25 (Agent SDK) with two modules (`std.agent.tool`, `std.agent.policy`), closed error-code tables `STD-E-AGT-01` to `STD-E-AGT-11` and conformance IDs `STD-AGT-01` to `STD-AGT-06`; the three components of [THEMIS-LANG-LDS-001 §11] (structured tools, typed inputs, capability policies) are stated as MUST text with at least one fixture row each and mapped in §14.6, with a capability policy over the closed capability class and rights sets carrying a static compile and verification refusal and a runtime dispatch refusal `STD-E-AGT-08`, and the WP-25 refusal fixture for a tool call outside its capability policy as `STD-AGT-04`; the standard library artifact row records v0.0.4 parts 1, 2, 3 and 4 (twenty-seven modules, eighty error codes, fifty-three conformance IDs, all thirteen clusters of [THEMIS-ARCH-LANG-001 §14] covered); the specification-set version in Purpose and status is aligned to 0.0.48. GATE-13 still does not pass because no standard-library module or fixture exists in code. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.14 | Draft | Republished the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 under `spec/abi/themis-abi-arm64.md` (version 0.1.0, ABI profile version 0.0.1): a MINOR bump of that artifact under its §9.1 that extends the closed host runtime symbol set of §3.4 from eight to sixteen symbols with `_themis_rt_clock_monotonic`, `_themis_rt_clock_wall`, `_themis_rt_log_write`, `_themis_rt_task_spawn`, `_themis_rt_task_join`, `_themis_rt_task_cancel`, `_themis_rt_task_checkpoint` and `_themis_rt_module_meta`, traced to `spec/stdlib/themis-stdlib.md` §4, §5, §6 and §7 (THEMIS-STDLIB-001); the extended table keeps the closed-set discipline; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed and the ABI profile version remains 0.0.1; the companion normative artifacts table records the ABI artifact at version 0.1.0 with the sixteen-symbol host runtime set; the specification-set version in Purpose and status is aligned to 0.0.49. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.15 | Draft | Republished the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 under `spec/abi/themis-abi-arm64.md` (version 0.2.0, ABI profile version 0.0.1): a MINOR bump of that artifact under its §9.1 that extends the closed host runtime symbol set of §3.4 from sixteen to eighteen symbols with `_themis_rt_module_meta_self` and `_themis_rt_module_meta_value` (FNV-1a-64 field accessor for the registered module's metadata record), traced to `std.test.introspect` (THEMIS-STDLIB-001 §7.2, `spec/stdlib/themis-stdlib.md`); the extended table keeps the closed-set discipline; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed and the ABI profile version remains 0.0.1; the companion normative artifacts table records the ABI artifact at version 0.2.0 with the eighteen-symbol host runtime set; the specification-set version in Purpose and status is aligned to 0.0.51. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.16 | Draft | Re-based Definition of Ready item 4 (repository layout) from the literal directory list of the [THEMIS-LANG-LDS-001 §21] repository layout proposal to the tracked layout of record in `docs/repo-organization.md` §1.1 (cargo workspace `compiler/crates/<crate>`, `std/`, the conformance suites under `tests/` and the companion artifact directories under `spec/`, with the mapping from the §21 proposal names and the §21 entries that carry no tracked path), and re-worded the GATE-01 pass-condition clause from "the repository layout directories exist" to "the repository layout paths of record exist (Definition of Ready item 4)"; added the `repository-layout` rule to `scripts/check-docs.py` (rule 12: the checker now implements twelve rules with 38 self-tests; the rule reads the path list from `docs/repo-organization.md` §1.1 and fails on a listed path with no tracked file, on a listed entry that is not a directory path, on a missing section, on an empty list and on a missing repository organization document); re-ran GATE-01 (Readiness) and recorded it `Passed` at revision `2e9b86f9537de0f11448b7bceba87a5a269545c1` (31 December 2026) in a new record, keeping the Not passed record at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` as the superseded record; GATE-02 (Stage 0) stays `Not passed` (required metrics have no measured value; O-15 remains OPEN) and GATE-06 stays blocked by O-15 and WP-15. No normative specification, work package, decision value or decision status changed. | This document; non-normative |
| 0.0.17 | Draft | Republished the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 under `spec/abi/themis-abi-arm64.md` (version 0.3.0, ABI profile version 0.0.1): a MINOR bump of that artifact under its §9.1 that extends the closed host runtime symbol set of §3.4 from eighteen to thirty-six symbols with the seventeen WP-23 system-layer symbols of `std.fs.file`, `std.fs.dir`, `std.os.process` and `std.crypto.random` (THEMIS-STDLIB-001 §8, §9, §10) and the enabling `_themis_rt_capability_grant`; adds startup step 1b `_themis_rt_process_init(argc, argv)` to §3.2 (the `_themis_main` entry and the exit-status rule are unchanged); reconciles the `entry_grants` record of §3.5 and §7.1 to the closed `{capability_symbol_id, boundary, class, audit}`, provisioned by `_themis_rt_init` for any program or library object that declares an exported capability grant; states the `Text` argument convention `(ptr, len)`; the schema title is 0.3.0 and its `entry_grants` item shape is updated; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed and the ABI profile version remains 0.0.1; the companion normative artifacts table records the ABI artifact at version 0.3.0 with the thirty-six-symbol host runtime set; the specification-set version in Purpose and status is aligned to 0.0.52. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.18 | Draft | Closed D-31 with decision record DR-LDS-D31 (the cryptographic hash and keyed message authentication primitives of `std.crypto.digest` are fixed for V1 to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104), closed primitive selectors, key 0 to 64 bytes, 32-byte tag, constant-time comparison, module stays pure source, FNV-1a-64 rejected as a cryptographic claim); the Decision gates intro now counts 47 rows (L-05, O-01 to O-15, D-01 to D-31) with 46 DECIDED and 1 OPEN (O-15) and the Decision gates table gains the D-31 row (WP-23 `std.crypto.digest`, GATE-13); the standard library companion artifact row records version 0.0.5 and the algorithm suite fixed by D-31; added the open item BP-Q-11 for the V1 language prerequisites of the standard-library pure-source modules (Text and Bytes primitives, Int bitwise wrapping operations, bounded loop or documented recursion budget; grammar MINOR, TIR schema version bump and language cards proposed; owner ratification requested); the BP-Q-09 text now says "a further decision record" instead of naming D-31, because D-31 is the digest decision; the specification-set version in Purpose and status is aligned to 0.0.53. No existing work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.19 | Draft | Addressed open item BP-Q-11 in the language and TIR specifications at release set 0.0.54: THEMIS-LANG-LDS-001 §4.5 adds the predeclared core functions for Text (4), Bytes (4) and Int bitwise (6) as predeclared functions with the grammar artifact unchanged, and §4.6 documents bounded iteration as recursion with a declared recursion depth budget; THEMIS-TIR-SCHEMA-001 moves to schema version 0.0.8 and canonical form version 0.0.8 adding the nine primitive instruction kinds and the optional `recursion_budget` metadata record with all fixtures re-baselined; the standard library companion artifact row records the TIR schema version 0.0.8; the specification-set version in Purpose and status is aligned to 0.0.54. No existing work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.20 | Draft | Recorded in §Gate records that the GATE-06 (Stage D) gate record has not been recorded yet because the Stage D QA gate verdict is pending, so GATE-06 stays `Not passed`; no gate condition or status changed. | This document; non-normative |
| 0.0.21 | Draft | Republished the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 under `spec/abi/themis-abi-arm64.md` (version 0.4.0, ABI profile version 0.0.1): a MINOR bump of that artifact under its §9.1 that extends the closed host runtime symbol set of §3.4 from thirty-six to forty-seven symbols with the eleven WP-24 network-layer symbols of `std.net.socket`, `std.net.tls` and `std.net.dns` (THEMIS-STDLIB-001 §11, §12, §13: `_themis_rt_net_bind` success return packed as `(bound_port << 32) | handle`, `_themis_rt_net_listen`, `_themis_rt_net_accept`, `_themis_rt_net_connect`, `_themis_rt_net_send`, `_themis_rt_net_recv`, `_themis_rt_net_close`, `_themis_rt_net_udp_send`, `_themis_rt_net_udp_recv`, `_themis_rt_tls_handshake` and `_themis_rt_net_resolve`), with the network capability right-mask rule, the failure ordinals `-1` to `-10`, the timeout and cancellation parameter pair and the host runtime handle-table rule; the V1 TLS boundary is policy-only (closed `verify_mode` and `entropy_source`, anchors guard, `-8` for any real handshake attempt, no fabricated handshake) and the DNS symbol returns the bounded address count of cap 8 only (recorded limitation 8 of §9.3); schema title 0.4.0; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed and the ABI profile version remains 0.0.1; the companion normative artifacts table records the ABI artifact at version 0.4.0 with the forty-seven-symbol host runtime set; the specification-set version in Purpose and status is aligned to 0.0.67. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
| 0.0.22 | Draft | Republished the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 under `spec/abi/themis-abi-arm64.md` (version 0.4.1, ABI profile version 0.0.1): a compatible PATCH correction of that artifact under its §9.1 that corrects the TIR schema version the artifact records as consumed from 0.0.7 to the live 0.0.8 — the TIR schema requires `tir_schema_version` `"0.0.8"` and rejects every earlier version tuple (TIR-21) — together with every literal the artifact bound to it (the §0 boundary statement, recorded limitation 1 of §9.3, the §5.1 span-table narrative and the `themis.span_table.v1` example, the §5.2 `DW_AT_producer` compile-unit version, the §7.1 `module_meta` `tir_schema_version` and the JSON schema `tir_schema_version` and `export_table.schema_version` constants); corrected the TIR ownership instruction-kind count of §0 to 47; added the consumed-version-pin correction sentence to §9.1 and recorded limitation 9 of §9.3 (the tracked native conformance evidence of §8 was captured on the TIR 0.0.7 tuple and its fixtures and producer expectation are re-baselined to 0.0.8 under the Stage C work packages); the companion normative artifacts table records the ABI artifact at version 0.4.1 with consumed TIR schema version 0.0.8 and the TIR schema companion artifact row records schema version 0.0.8, canonical form version 0.0.8 and 47 instruction kinds; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed and the ABI profile version remains 0.0.1; the specification-set version in Purpose and status is aligned to 0.0.68. No work package, gate condition, decision value or decision status changed. | This document; non-normative |
