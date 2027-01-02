# Themis Language and AI-Native Systems Architecture

**Document ID:** THEMIS-ARCH-LANG-001
**Version:** 0.10.0
**Status:** Architecture baseline aligned to Themis Language Design Specification 0.0.1
**Date:** 29 December 2026
**Authority:** System architecture, compiler, TIR, runtime and agent protocol

## 0. Purpose and scope

This document defines the architecture for Themis Lang and its agent-native development ecosystem.

Themis is a general-purpose language for AI agents to build and operate software. It is not a language for training or implementing LLM models.

V1 targets local development on macOS and Apple Silicon ARM64. It does not require Themis OS, distributed execution, a remote package registry or a distributed runtime.

The architecture supports:
- Agent-native source generation and transformation.
- Canonical semantic representation.
- Independent verification and assurance evidence.
- Multiple read-only human translators.
- Native execution and a verified dynamic execution path.
- Runtime module evolution and process-generation recovery.
- Autonomous agent-led implementation under mandatory gates.

### 0.1 Audience

The primary readers of this specification are agent implementers and human technical reviewers of the architecture. Language semantics belong to THEMIS-LANG-LDS-001. Assurance statuses, evidence and promotion rules belong to THEMIS-ASSURANCE-SPEC-001. Translator profiles, claim schemas, controlled language and review reports belong to THEMIS-TRANSLATION-SPEC-001.

### 0.2 Normative terms and authority boundary

MUST, MUST NOT, SHOULD, SHOULD NOT, MAY and OPEN have the meanings defined in THEMIS-LANG-LDS-001 §0.1. The evidence classes fact, proof, static analysis, test and assumption are distinguished in §22.

This specification owns the system architecture, compiler architecture, the TIR schema and its canonicalization, execution, runtime evolution and the agent tool protocol. It does not redefine the authority of the Language Design Specification, the Assurance Specification or the Translation Specification. It does not define assurance statuses, claim schemas, evidence schemas, translator profiles, TCTL rules or promotion rules.

## 1. Architecture principles

1. Agent-first authoring and maintenance.
2. Explicit semantics and deterministic transformations.
3. One canonical semantic authority.
4. Separation of compiler, verifier, translator and policy authority.
5. Static verification before runtime.
6. Native performance without weakening language guarantees.
7. Small, explicit trusted computing base.
8. Versioned interfaces and reproducible artifacts.
9. Fail-closed assurance and promotion.
10. Incremental implementation without silently weakening requirements.

Each principle is testable through the architecture acceptance criteria in §20.

## 2. System context

The primary actors are:
- Agent: authors and modifies ANS or typed semantic patches.
- Compiler: parses, checks and lowers source.
- Verifier: independently validates semantic obligations.
- Test system: produces empirical execution evidence.
- Translator: produces read-only human review projections.
- Policy engine: decides whether an artifact can be promoted.
- Runtime supervisor: monitors and recovers runtime generations.
- Human reviewer: inspects reports and records governance decisions.

No actor receives authority outside its declared responsibility. The authority of each component is bounded by the responsibility list in §5 and summarized in the matrix in §5.10.

## 3. Representation architecture

### 3.1 Agent-Native Source

ANS is the canonical textual authoring interface. It is ASCII-only in V1 and optimized for agent generation, reading, patching and repair. Human readability is not required.

The grammar and punctuation allowlist are DECIDED by record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md) and published as the V1 grammar artifact [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) under `spec/grammar/`; the selection is provisional on Stage 0 syntax-surface metrics and final selection carries to O-15 semantic verification. The source must be deterministic and strict; machine-oriented does not mean ambiguous or probabilistic.

### 3.2 Canonical TIR

TIR is the semantic authority. It is:
- Versioned.
- Backend-independent.
- Typed.
- Canonicalizable.
- Independently verifiable.
- Rich enough to represent effects, capabilities, ownership, lifetimes, control flow, contracts and provenance.

TIR is not an AST serialization. It must carry the semantic information required by the verifier, optimizer, backend, runtime and translator. The TIR schema is defined in §7.

### 3.3 Human review projections

Human-facing reports are read-only projections of TIR and assurance evidence. They do not define semantics and cannot be compiled.

## 4. High-level architecture

```text
Agent
  |
  | source generation / typed semantic patch
  v
ANS Parser and Canonicalizer
  |
  v
Semantic Analyzer
  |
  v
Canonical TIR
  |
  +-----------------------------+
  |                             |
  v                             v
Independent Verifier       Compiler / Optimizer
  |                             |
  v                             v
Assurance Evidence         Native Artifact / VM Artifact
  |                             |
  +--------------+--------------+
                 |
                 v
          Policy Evaluation
                 |
          Promotion Decision
                 |
                 v
          Runtime Supervisor
                 |
        Runtime Generations
                 |
                 v
          Runtime Evidence

Canonical TIR + Assurance Evidence
                 |
                 v
          Translator System
                 |
                 v
        Human Review Reports
```

The diagram shows authority direction, not only data flow. Compiler success is necessary but not sufficient for promotion. The policy engine consumes assurance results, artifact provenance, target compatibility and operational evidence.

## 5. Component responsibilities

### 5.1 Agent interface

The agent interface MUST provide typed operations rather than requiring agents to manipulate opaque compiler internals.

Required operations:
- Parse and validate source.
- Query symbols and references.
- Query call graphs and dependencies.
- Inspect types, effects and capabilities.
- Inspect ownership and lifetime relationships.
- Apply typed patches.
- Request semantic diffs.
- Run compiler, verifier and tests.
- Query diagnostics and remediation hints.
- Request translator reports.
- Inspect runtime state and traces.
- Validate and canonicalize TIR supplied through a schema-aware API, with provenance and source revision recorded; the operation MUST reject TIR that is not in canonical form. Direct textual TIR editing is not an agent interface.

The API MUST expose stable IDs and versioned schemas. Each request and response MUST carry a schema version and a request ID. The exact schema names and versions are architecture implementation artifacts; they MUST be versioned, and a change to a response schema MUST follow the compatibility rules of §7.1.

### 5.2 Parser and canonicalizer

Responsibilities:
- Strict lexical and grammatical validation.
- Canonical formatting.
- Stable source locations.
- Source-to-syntax-tree mapping.
- Deterministic conversion to semantic analysis inputs.
- Rejection of unsupported characters and ambiguous constructs.

The parser MUST NOT infer user intent.

### 5.3 Semantic analyzer

Responsibilities:
- Name and symbol resolution.
- Type inference and checking.
- Generic constraint checking.
- Ownership and borrowing analysis.
- Effect and capability analysis.
- Control-flow and error-path construction.
- TIR generation.
- Source provenance mapping.
- Recording analysis coverage markers in TIR for effect and capability analysis (§7.1).

The semantic analyzer is not the final assurance authority. Its TIR output is independently checked.

### 5.4 Compiler

Responsibilities:
- Lower verified semantic input.
- Optimize while preserving observable semantics.
- Generate native or VM artifacts.
- Emit artifact provenance and source maps.
- Provide transformation records for critical passes.

The compiler MUST NOT issue its own final deployment authorization.

### 5.5 Independent verifier

Responsibilities:
- Validate TIR structure and canonical form.
- Check mandatory static obligations.
- Validate contracts and invariants in its supported logic.
- Check effect and capability constraints.
- Validate ownership, lifetime and concurrency properties.
- Emit machine-readable claims and evidence.
- Report unsupported constructs and assumptions.

The verifier MUST NOT trust compiler assertions without independent validation.

The division of static obligations between compiler checks and independent verifier checks is fixed by decision D-03 (record [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md)); the closed V1 verifier obligation set is recorded in [THEMIS-ASSURANCE-SPEC-001 §5.2](../../spec/assurance/themis-assurance-spec.md). The verifier derives every obligation from canonical TIR with its own declared ruleset and version and never accepts a compiler assertion as the result.

### 5.6 Test system

Responsibilities:
- Unit and integration tests.
- Property-based tests.
- Fuzzing.
- Differential tests.
- Regression tests.
- Fault injection.
- Runtime and performance observations.

Tests provide empirical evidence, not universal proof.

### 5.7 Translator system

Responsibilities:
- Query semantic facts and assurance claims.
- Generate profile-specific reports.
- Validate controlled terminology.
- Attach claim and evidence references.
- Identify unknowns, assumptions and coverage gaps.
- Emit, for every report, a report content hash, the claim count and a validation status with the list of TCTL findings identified by rule ID.

Translators have no write access to source, TIR, assurance status or deployment policy.

### 5.8 Policy engine

Responsibilities:
- Evaluate promotion rules.
- Check evidence freshness and signatures.
- Check mandatory assurance domains.
- Check dependency and target compatibility.
- Record promotion decisions.
- Fail closed when mandatory evidence is missing or stale.

The policy engine is separate from the compiler and translator.

Policy inputs and the promotion decision record MUST be machine-readable. The schemas for the policy, for a promotion decision record and for the audit location are owned by the Assurance Specification (THEMIS-ASSURANCE-SPEC-001 §17); the schema and the three graded promotion profiles are fixed by [THEMIS-ASSURANCE-SPEC-001 §17.1 and §17.2] (decisions D-07 and D-08, records [DR-ASR-D07](../../docs/decisions/DR-ASR-D07.md) and [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md)). The policy engine MUST reject a translator report presented as assurance evidence or as a promotion authorization.

### 5.9 Runtime supervisor

Responsibilities:
- Monitor process and runtime generations.
- Manage health checks.
- Coordinate safe generation replacement.
- Retain rollback artifacts.
- Record runtime evidence.
- Restart failed generations under policy.

An external supervisor is required for recovery from runtime-process failure. In-process code cannot recover from arbitrary process termination.

### 5.10 Authority boundaries matrix

The matrix summarizes read (R) and write (W) authority over the principal resources. A dash means the component has no authority over that resource. The normative constraint for each boundary is the clause cited in the right-hand column; where this matrix and the clause text differ, the clause text governs.

| Resource | Agent | Parser / canonicalizer | Semantic analyzer | Compiler | Independent verifier | Test system | Translator system | Policy engine | Runtime supervisor |
|---|---|---|---|---|---|---|---|---|---|
| ANS source | W via typed operations (§5.1) | R (§5.2) | R (§5.3) | R (§5.4) | R (§5.5) | R (§5.6) | – (§5.7) | R (§5.8) | – (§5.9) |
| Canonical TIR | W only through the schema-aware validate operation (§5.1) | – (§5.2) | W (§5.3) | R (§5.4) | R (§5.5) | R (§5.6) | R, `agent_projection` only (§5.7, §7.3) | R, hash only (§5.8) | R, module metadata only (§5.9) |
| Assurance evidence | R | – | – | W, artifact provenance and transformation records only (§5.4) | W (§5.5) | W, test evidence only (§5.6) | – (§5.7) | R (§5.8) | W, runtime evidence only (§5.9) |
| Promotion policy and decision record | – | – | – | – | – | – | – | W (§5.8) | R (§5.9) |
| Runtime generation | – | – | – | – | – | – | – | R (§5.8) | W (§5.9) |
| Translator report | R | – | – | – | – | – | W (§5.7) | R (§5.8) | – |

A governance review record is written by the human reviewer only. No system component has write authority over it.

## 6. Compiler architecture

### 6.1 Bootstrap backend

LLVM is the initial native backend. The first target is macOS ARM64 on Apple Silicon.

LLVM is not the language specification. Language semantics are defined independently in the Language Specification and TIR.

The host language of the V1 compiler is Rust, a memory-safe host language, and the V1 compiler is non-self-hosted (D-11, record [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md)). The compiler is a reloadable unit from the first implementation slice: it carries a stable module ID, a generation ID and a versioned export table, and is reached through dispatch indirection with a reachability registry (§11, §18, §19).

The build provenance of every artifact MUST record the seed compiler identity and its exact version, the minimum seed compiler version accepted for the release, and the pinned LLVM toolchain as an exact `major.minor.patch` release (§13). When MLIR is adopted the pin covers the LLVM/MLIR monorepo at the same revision. A toolchain pin update is a reviewed change with a rebuild-and-compare test; a floating latest toolchain MUST NOT be used.

Self-hosting is a staged step after V1, opened by a written gate: stage0 seed to stage1, stage2 and stage3 with a same-result comparison, and diverse double-compiling as a periodic audit rather than a build path.

The Apple ARM64 ABI profile, AAPCS64 with the Apple platform divergences, MUST be published as a normative companion artifact with an assembly-level conformance suite; the same suite gates any later backend (§6.4). Source maps MUST be emitted as DWARF 5 debug information and an ECMA-426 source map from one TIR source-span table, with no second span source.

### 6.2 Pipeline

```text
ANS
 |
 v
Lexer and Parser
 |
 v
Canonical Syntax
 |
 v
Name and Type Analysis
 |
 v
Ownership / Lifetime / Effect Analysis
 |
 v
Canonical TIR
 |
 +------> Independent Verifier
 |
 v
Optimization IR
 |
 v
LLVM Lowering
 |
 v
Native Object / Executable
```

The compiler MUST preserve a mapping from source entities to TIR entities and generated artifacts.

### 6.3 Optimization assurance

Optimization MUST preserve language semantics.

The preservation mechanism for critical passes is fixed by decision D-05 (record [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md)). Every critical TIR-to-TIR pass carries a **per-pass preservation contract**: the pass identity and version, the preservation contract it claims, the mechanism that discharges it and the evidence produced by that mechanism. A pass that cannot show its preservation evidence does not get promoted.

The per-pass preservation contract is:
- **Differential execution against the reference TIR evaluator is mandatory for every critical TIR-to-TIR pass.** The frozen corpus runs through the reference TIR evaluator and through the pass; any disagreement blocks the release. The oracle input stays inside the defined-behaviour boundary of TIR.
- **Bounded SMT translation validation (Alive2-style) where a validator exists.** It checks each transformation instance automatically under a resource bound and may miss a bug; it supplements and never replaces differential execution. The validator and the IR semantics it checks are TCB members.
- **TIR-to-LLVM lowering and LLVM passes are explicit TCB members.** TIR-level evidence does not cover the lowering or LLVM's own passes; both are named in the TCB manifest ([THEMIS-ASSURANCE-SPEC-001 §11](../../spec/assurance/themis-assurance-spec.md)), and the pinned LLVM toolchain is an assumption record with provenance.
- **Bounded translation validation on the LLVM side (alive-tv in CI) is an evidence kind distinct from proof.** It is recorded as bounded translation-validation evidence, never as a proof or a static analysis verdict; a pass or IR shape it does not cover stays in the TCB manifest.
- **Every pass not covered by a declared preservation mechanism MUST be named in the TCB manifest** of the profile under [THEMIS-ASSURANCE-SPEC-001 §11](../../spec/assurance/themis-assurance-spec.md), with its justification. The fallback is explicit and per pass.
- **No fully verified compiler (CompCert/CakeML-style) in V1.** It is a post-V1 gate, not a V1 build option.

Property-based tests and proof-producing transformations where practical MAY supplement the contract but do not replace it. An optimization MUST NOT remove required runtime checks unless the compiler proves the checked condition always holds under the relevant assumptions.

### 6.4 Future backend

A custom backend MAY be developed after the LLVM bootstrap. It must implement the same TIR semantics, ABI and conformance suite. Backend selection must not change program meaning.

## 7. TIR architecture

### 7.1 TIR schema and content

This section is the single normative definition of the TIR schema. THEMIS-LANG-LDS-001 §15 constrains the semantic facts that TIR MUST preserve; this section defines the TIR structure, its schema and its canonicalization.

Canonical TIR is a control-flow graph with typed SSA values and explicit regions and blocks (D-01, record [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)). One semantic canonical form MUST be kept separate from any optimizer normal form; an optimizer-internal form MUST NOT be used as the canonical TIR.

The TIR schema MUST be published as a versioned companion normative artifact under `spec/tir/`. It MUST carry a TIR schema version and a canonical form version. The publication and version-bump procedure is decided by D-10 (record [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md)): an additive change is a MINOR bump, a semantic change is a MAJOR-class bump under the `0.y.z` house rule, a published canonical form is immutable, and every publication carries golden fixtures and a TIR hash re-baseline.

The first schema version MUST reserve the generation ID and versioned export fields required by the reloadable-unit contract of D-11 and D-13, so that the module identity, generation ID and versioned export table of the compiler and of every V1 standard-library module are representable in canonical TIR without a later breaking change (§11, §18, §19).

The companion artifact is published under `spec/tir/` as THEMIS-TIR-SCHEMA-001; this release publishes schema version 0.0.10 and canonical form version 0.0.10 (22 type kinds, 54 instruction kinds, 11 switch pattern kinds, 5 terminator kinds, 7 region kinds, 8 declaration kinds, 3 export kinds and 5 import-contract export kinds), covering the V1 closed subset of DR-LDS-O14 and its hash re-baseline and adding the `module.imports`, external `module_id` named-type and `dispatch_external` external-reference surface. The validator compatibility window accepts 0.0.7 to 0.0.10; the external constructs require 0.0.10, V1 no-import modules keep emitting 0.0.9/0.0.9 with unchanged bytes and hashes and import-using per-module TIR emits 0.0.10/0.0.10. The published fixture corpus is 50 positive + 46 negative = 96 files.

TIR must represent:
- Module and symbol identities.
- Types and concrete generic instances.
- Control-flow graph.
- Data-flow relationships.
- Ownership and borrowing.
- Lifetimes and regions.
- Effects and capabilities.
- Preconditions, postconditions and invariants.
- Error and termination paths.
- Concurrency and synchronization semantics.
- Resource acquisition and release.
- Source maps.
- Build and dependency provenance.
- Verification claims and evidence references.
- Analysis coverage markers for effect and capability analysis, so that a consumer can distinguish "the capability is absent" from "the analysis is incomplete".

TIR schema changes require versioning and compatibility tests. A TIR compatibility test MUST include canonical round-trip across the affected schema versions and MUST fail if a supported semantic fact cannot be represented in the new schema. Every publication MUST carry golden fixtures: same-version and cross-version round-trip, hash stability and negative fixtures (D-10).

### 7.2 Canonical serialization and TIR hash

Canonical TIR MUST have one deterministic serialization (D-01, record [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)).

- The hashed form of canonical TIR MUST be deterministic CBOR: the core deterministic encoding of RFC 8949, with preferred serialization, no indefinite-length items, map keys sorted in bytewise lexicographic order of their deterministic encodings, and duplicate keys rejected at decode.
- Canonical JSON under RFC 8785 (JCS) is a review projection only. It MUST NOT be hashed and MUST NOT be accepted as canonical TIR.
- The hash input MUST be the domain-separation tag, the TIR schema version, the canonicalization version, the source revision and the canonical CBOR bytes, in that order, with each version and revision field length-prefixed.
- Every recorded `tir_hash` MUST be the record `{canonicalization_version, hash_algorithm, digest}`. SHA-256 (FIPS 180-4) is the default digest algorithm; BLAKE3 is an allowed alternative. A bare digest with no version tuple MUST NOT be accepted.
- The source revision used in the hash input MUST be the same identifier used by the package manifest and the lock record (§13).
- A consumer MUST NOT compare hashes produced under different version tuples.

### 7.3 Projections

The architecture MUST expose two named projections:
- `execution_projection`: optimized for the compiler and runtime.
- `agent_projection`: optimized for semantic navigation, patching, explanations and translator queries. It MUST expose symbol display names, source spans, semantic fact IDs and coverage markers.

Both projections MUST derive from the same canonical semantics. Both projections are bound to the TIR schema version of their source TIR.

## 8. Execution architecture

### 8.1 Native execution

The execution model is two-tier, and the boundary between AOT native execution and bytecode execution is the change-frequency boundary (D-29, record [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md)). Native ARM64 execution through LLVM is the primary execution mode for the tiers L0–L3 and for performance-critical code:

- L0–L1 (boot and core, runtime services): AOT native, immutable; a change is delivered by blue-green replacement.
- L2–L3 (standard library, framework): versioned AOT native modules; they change rarely and are replaced by blue-green deployment or a version switch.
- L4 (business logic): bytecode, which changes frequently and is loaded and replaced by hot-load and hot-swap under the two generations of D-13.

### 8.2 Verified VM

The verified VM is the execution engine for the dynamic tier L4 and for:
- Dynamic modules.
- Untrusted extensions.
- Rapidly changing agent-generated code.
- Isolated execution.
- Pre-native execution and validation.

Bytecode is the carrier of hot-load, hot-reload and hot-swap for the dynamic tier L4 (D-29, record [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md)). Every bytecode module is validated at load time before any instruction executes (D-02, record [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md)). The interpreter of the verified VM is the execution tier 0 of the dynamic tier in V1; hot-swap still uses the two generations `current` and `old` and the reachability registry of D-13, with no deoptimization, no in-place swap and no runtime ownership or reference-count promotion.

The VM also serves as the candidate sandbox for agent-generated code and as the differential oracle that cross-checks the reference evaluator.

The VM bytecode format is fixed by decision D-02 (record [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md)) and specified in the normative companion artifact [THEMIS-BYTECODE-001](../../spec/bytecode/themis-bytecode.md) (`spec/bytecode/themis-bytecode.md`, version 0.0.1), owned independently of the native backend:
- Typed bytecode with structured control flow and deterministic semantics. The V1 instruction set is typed and stack-based and is validated on the WebAssembly validation model; register allocation is internal to the VM and is not part of the format. Unstructured jumps are not part of the format.
- Validated at load time. The decoder and the validator run before any instruction executes and are members of the trusted computing base ([THEMIS-ASSURANCE-SPEC-001 §11](../../spec/assurance/themis-assurance-spec.md)); a container that fails decoding or validation is rejected with a stable error code.
- Versioned container sections and chunks. A container carries a format version and is divided into length-delimited sections; unknown required sections are rejected; debug chunks (source spans, names, TIR mapping) are optional and strippable without changing validation or semantics.
- Generation identity. Every bytecode module carries the generation identity of the module generation it was produced from (record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)); the reachability registry uses it for safe reclamation, and loading a third generation while an older generation is reachable fails closed.
- Ownership, lifetime and capability facts. The obligation set the load-time validator re-derives is the closed declared V1 fragment of [THEMIS-ASSURANCE-SPEC-001 §5.2](../../spec/assurance/themis-assurance-spec.md); partial or out-of-fragment analysis is recorded with a coverage marker and reported `unknown` or `unsupported`, never as absent.

The VM and the native backend consume the same canonical TIR; the bytecode format is not shaped by the native backend. The VM must preserve language semantics. A module must not gain weaker safety guarantees merely because it executes in the VM. VM execution is cross-checked against the reference evaluator on the corpus; a disagreement is a release-blocking failure.

### 8.3 JIT

JIT compilation MAY be added after verification. JIT is not part of the V1 profile: the interpreter of the verified VM is the execution tier 0 of the dynamic tier in V1 (D-29, record [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md)). JIT output must be bound to the verified TIR and compiler version and consumes load-time-validated bytecode or verified TIR; it may not bypass load-time validation. Runtime-generated native code must not bypass assurance policy.

## 9. Memory and resource architecture

The language uses ownership, borrowing, regions and explicit allocators. There is no tracing GC.

The runtime provides:
- Allocator interfaces.
- Region and arena support.
- Deterministic resource release.
- Runtime checks where static proof is impossible and explicitly permitted.
- Resource accounting and tracing.

The runtime MUST NOT silently introduce unbounded allocation or implicit resource acquisition.

Arena lifetime is bound to the module generation (D-30, record [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md)): a region or arena of a module generation has the lifetime of that generation, and module-scoped storage of a generation lives in the arena of that generation. Lexical `region` and `arena` blocks keep the rules of [THEMIS-LANG-LDS-001 §6.4](../../spec/language/themis-language-design-spec.md). The single release gate for a generation arena is the reachability registry of D-13 (record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)): the arena is freed only when the registry confirms that no stack frame, callback, thread, task, function reference or external handle can reach the generation, and static escape analysis alone MUST NOT be used to free it. A swap that would change the lifetime of an existing value, that is a value escaping across a generation boundary, is rejected fail-closed; promoting ownership or lifetime at runtime is prohibited. Reference counting and shared ownership are not part of V1 (D-30); if they are needed later they are a language abstraction with a verifier obligation under record [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md), not a runtime-only behaviour, and there is no implicit resource acquisition.

## 10. Concurrency architecture

The runtime supports multicore execution. Safe concurrency relies on ownership, borrowing, synchronization and explicit task creation.

The runtime and verifier must agree on:
- Memory model.
- Atomic ordering.
- Task lifecycle.
- Cancellation.
- Cleanup.
- Failure propagation.
- Synchronization behavior.

A sampled test result cannot establish universal data-race freedom.

The memory model, the atomic ordering set and the verified concurrency subset for V1 are DECIDED by D-04, record [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md), with the language-level model owned by THEMIS-LANG-LDS-001 §10. TIR MUST record the ordering of every atomic operation and the synchronization identity of every synchronization operation.

## 11. Runtime evolution

### 11.1 Hot-load

Load a new module without stopping the process. The module must satisfy ABI and capability constraints.

### 11.2 Hot-reload

Replace future dispatch targets while existing invocations complete against the old generation. Dispatch indirection and generation IDs are required.

### 11.3 Safe reclamation

Code and metadata may be unloaded only when no stack frame, callback, thread, task, function reference or external handle can execute or reference the old generation. The arena of a module generation is released through the same reachability registry of D-13 (record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)) and only after the registry confirms that no handle of those classes can reach the generation (D-30, record [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md)); static escape analysis alone MUST NOT be used to free the arena, and a swap that would require promoting ownership or lifetime of an existing value at runtime is rejected fail-closed.

### 11.4 State migration

State migration requires explicit versioned migration contracts. Migration must be validated before traffic is moved.

### 11.5 Process-generation replacement

For major runtime upgrades:
1. Start a candidate generation.
2. Validate runtime and module compatibility.
3. Run health and assurance checks.
4. Transfer eligible state.
5. Shift traffic under policy.
6. Observe the candidate.
7. Commit or roll back.

Rollback cannot reverse arbitrary external side effects. Use transactions, idempotency keys, durable logs, outbox patterns or compensating actions.

## 12. Reliability and recovery

Reliability layers:
1. Prevent.
2. Detect.
3. Contain.
4. Recover.
5. Learn.

The runtime process and its supervisor must have separate failure domains. The supervisor must retain enough durable metadata to restart or roll back a failed generation.

No in-process mechanism can guarantee recovery from arbitrary process, kernel, hardware or power failure.

## 13. Package and dependency architecture

V1 supports local packages and deterministic dependency resolution. A remote registry is deferred.

A package MUST carry a versioned package manifest and a machine-maintained, committed lock record (D-09, record [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md)). Both records MUST carry `schema_version`, separate from the package version, and MUST be published as a versioned companion normative artifact. The manifest must record:
- Stable package identity.
- Version.
- Content hash, as the record `{canonicalization_version, hash_algorithm, digest}` shared with §7.2.
- Dependency constraints.
- Target compatibility.
- Capability requirements.
- Build provenance.
- License and policy metadata where required.
- The shared source revision identifier.

Deterministic dependency resolution MUST be minimal version selection (MVS) over the complete requirement graph: the build list is the set of highest required versions that satisfy every requirement. The resolved build list MUST be pinned in the lock record, the lock record MUST be committed, and the resolver identity and version MUST be recorded in it. Packages MUST be stored in a content-addressed immutable store keyed by digest.

A yank or retract MUST hide a version from new resolutions without deleting the artifact; an existing lock pin MUST stay valid and MUST resolve with a warning.

Every build MUST carry a SLSA-style build provenance record with the builder identity, the recipe version, the toolchain identity including the exact pinned LLVM release (§6.1), the input and lock hashes, the target profile and a reproducible flag, plus a reserved versioned attestation field for later signing and attestation. The source-revision identifier of the manifest and lock record MUST be the same identifier as the `source_revision` of TIR provenance (§7.2).

Release build: a build whose dependency set is fully pinned by the lock record, whose inputs are recorded by content hash, and which is eligible for policy evaluation under THEMIS-ASSURANCE-SPEC-001 §17. Dependency resolution must be reproducible. Unpinned or mutable dependencies must not be silently accepted in release builds.

## 14. Standard library architecture

The standard library is divided into:
- Core and collections.
- Memory and allocators.
- Sync and task.
- Time.
- Filesystem.
- Process and OS.
- Crypto.
- Logging and tracing.
- Test and introspection.
- Network transport.
- Network protocols.
- HTTP framework.
- Agent SDK.

HTTP is part of the standard library. The API must expose streaming, cancellation, timeouts, pooling, TLS verification, limits and graceful shutdown.

## 15. Assurance integration

THEMIS-ASSURANCE-SPEC-001 is the authority for:
- Assurance statuses [THEMIS-ASSURANCE-SPEC-001 §4].
- Static verification obligations [§5].
- Runtime-check classification [§14].
- Claim model [§7].
- Evidence model [§8].
- Trusted computing base [§11].
- Assumptions [§12].
- Promotion policy [§17].

The architecture must make these boundaries enforceable. Compiler success does not imply verified or deployable status. This specification restates those boundaries only to the extent needed to enforce them; it does not define their content.

## 16. Translator integration

THEMIS-TRANSLATION-SPEC-001 is the authority for:
- Translator profiles [THEMIS-TRANSLATION-SPEC-001 §4].
- Claim schemas [§5].
- TCTL [§8].
- Coverage and omission rules [§7].
- Report provenance [§12].
- Human review workflow [§13].

Translators consume TIR-derived facts (the `agent_projection` in §7.3) and assurance evidence. They do not independently interpret source as semantic authority. Effect and capability facts delivered to translators MUST include the analysis coverage marker defined in §7.1, so that a translator can distinguish "no capability" from "incomplete analysis".

## 17. Security boundaries

Untrusted source, dependencies, metadata, tests and runtime input must be treated as adversarial.

The architecture must provide the following. Each requirement has a stated verification method.

| Requirement | Verification method |
|---|---|
| Bounded parsing and decoding | Fuzz parser and decoders with bounded input sizes; input exceeding a limit must be rejected. |
| Resource limits | Negative test that exceeds each declared limit; the operation must fail with a resource diagnostic. |
| Isolated execution for untrusted code | Run an untrusted module in the verified VM and verify that it holds no process authority outside its declared capabilities. |
| Capability-based authority | Negative suite: an operation without its capability must be rejected. |
| Signed and hash-bound artifacts | Signature and hash-binding verification test; a tampered artifact must be rejected. |
| Audit records | Schema test of the record; append-only check. |
| Verifier fuzzing | Fuzz campaign over the TIR decoder and the verifier; every malformed or non-canonical TIR must be rejected. |
| Dependency provenance | Test that a lock-record content hash mismatch is rejected. |
| Protection against stale evidence | Negative test: stale evidence must block promotion under THEMIS-ASSURANCE-SPEC-001 §17. |
| Translator isolation from deployment authority | Negative test: a translator write attempt must be rejected; the policy engine must reject a translator report presented as evidence. |
| Report replay protection | A translator report MUST record the `assurance_package_hash` and the staleness state of the evidence it cites; a report whose evidence is not fresh MUST be marked stale and must not be presented as current. |

## 18. Initial implementation profile

This section is the single authoritative statement of the V1 implementation profile. Where another specification or plan states V1 scope, it references this section.

V1 profile:
- Platform: macOS on Apple Silicon ARM64.
- Backend: LLVM.
- Execution: two execution modes at the change-frequency tiers of D-29 (record [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md)): AOT native (LLVM) for L0–L3 and performance-critical code; validated bytecode on the verified VM, whose interpreter is tier 0, for the dynamic tier L4 (hot-load, hot-reload and hot-swap). No JIT in V1.
- Memory: ownership, borrowing, regions and explicit allocators.
- GC: none.
- Source: ASCII-only agent-native source.
- Semantic authority: versioned TIR.
- Packages: local only; manifest and lock record required; the schema is decided by D-09 (record [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md)); the manifest and lock-record artifact is not yet published (WP-20).
- Runtime evolution: hot-load, hot-reload and hot-swap are all in V1 (D-13, record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)). The generation and swap contract is frozen from the first implementation slice; hot-load and hot-reload with two generations `current` and `old` are delivered at Slice 1; process-generation replacement, state migration and the external supervisor are implemented inside V1 before V1 acceptance. The compiler and every standard-library module delivered in V1 are reloadable units under the same model.
- Distributed runtime: deferred.
- Remote package registry: deferred.
- Themis OS dependency: none.

## 19. Implementation sequence

This section is the authoritative technical implementation order. A documentation priority list is a summary that references the stages below; where the two differ, this section governs the technical order.

The implementation MUST be agent-led and completion-oriented. It must not use elapsed days as a completion criterion.

Each stage exit criterion MUST be verified by the named check or artifact. Where a numeric threshold is required, it MUST be recorded in the decision record before the stage is declared complete. The V1 supported subset that the negative suites refer to is DECIDED by O-14, record [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md), and owned by THEMIS-LANG-LDS-001 §20.

### Stage 0: Grammar selection experiment

- Run the competing syntax candidate families defined in THEMIS-LANG-LDS-001 §3.4.
- Measure first-pass parse rate, first-pass semantic verification rate, token cost, repair iterations, patch locality, regression rate and diagnostic recovery quality.
- Record the grammar and punctuation decision with evidence (record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); grammar artifact [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) under `spec/grammar/`).

Exit criteria: a recorded decision record selects one grammar and punctuation allowlist; Stage A cannot start without it.

### Stage A: Semantic foundation

- Publish language grammar.
- Implement lexer and parser.
- Implement stable symbols.
- Implement type checking.
- Implement TIR schema and canonicalization.
- Establish semantic conformance tests.

Exit criteria: deterministic parse, type check and TIR round trip for the supported subset. Verification: a parse twice on the same input yields identical output; a positive, negative, ambiguity and round-trip grammar suite passes; a TIR canonicalization round-trip corpus passes; the same input yields the same TIR hash twice.

### Stage A1: Reloadable module foundation

This stage starts immediately after Stage A and is separate from Stage F (D-13, record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)).

- Module loading with stable module ID, generation ID and versioned export table.
- Dispatch indirection and generation IDs.
- The compiler as a swappable module behind the same boundary.
- Two generations `current` and `old` for hot-load and hot-reload.
- Reachability registry with fail-closed behaviour: a third generation load while the old generation is reachable is rejected, and code is unloaded only when the registry confirms that no execution or handle can reach it.

Exit criteria: a module built against the boundary is loaded as generation 1 and generation 2 while generation 1 still has a live stack frame; new calls enter generation 2 while the live frame completes on generation 1; a third load while the old generation is reachable is rejected without terminating live code; rollback to the previous generation is a switch of the current generation. Verification: load, generation-two, fail-closed third-load, unload-guard and rollback fixtures reported by the runtime-evolution foundation of §11.

### Stage B: Safety foundation

- Ownership and borrowing.
- Lifetime and region checking.
- Effects and capabilities.
- Explicit Result and Option.
- Independent TIR verifier.

Exit criteria: positive and negative test suites demonstrate rejection of invalid safe programs. Verification: a compile-fail corpus derived from the V1 supported subset (OD-05, DECIDED by O-14, record [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md)) covers each rejection rule of THEMIS-LANG-LDS-001 §6.2; the verifier rejects malformed and non-canonical TIR independently of the compiler.

### Stage C: Native compiler

The bytecode container, the load-time validator and the interpreter (work package WP-12 of the build plan) MAY proceed before or in parallel with the native compiler (work package WP-11); the Stage C exit criteria and gate are unchanged (D-29, record [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md)).

- LLVM lowering.
- ARM64 code generation.
- ABI and module metadata.
- Debug and source mapping.
- Differential and translation validation.

Exit criteria: representative programs compile and execute with semantics matching the reference model. Verification: differential execution against the reference evaluator passes on the corpus; every critical TIR-to-TIR pass carries the per-pass preservation contract of D-05 (record [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md)) and TIR-to-LLVM lowering and LLVM passes are named in the TCB manifest; end-to-end native execution passes on macOS Apple Silicon ARM64.

### Stage D: Agent toolchain

- Semantic query API.
- Typed patch API.
- Structured diagnostics.
- Semantic diff.
- Agent benchmark suite.

Exit criteria: agents can implement, repair and refactor tasks with measurable reliability. Verification: API contract tests validate each operation schema and its schema version; a round-trip test of TIR, typed patch and TIR query passes; the benchmark runs on a fixed corpus with fixed seeds and reports the metrics of THEMIS-LANG-LDS-001 §1 against thresholds recorded in the decision record.

### Stage E: Assurance and translation

- Evidence package.
- Assurance status model.
- Translator profiles.
- TCTL validator.
- Policy gate.

Exit criteria: reports are evidence-linked, revision-bound and unable to authorize deployment. Verification: a negative policy matrix covers each fail-closed condition of THEMIS-ASSURANCE-SPEC-001 §17; a negative TCTL corpus is rejected; a translator run without ANS source produces a valid report; a translator write attempt to evidence or policy is rejected.

### Stage F: Runtime evolution

- State migration contracts with `forward`, `reverse` or `irreversible` direction.
- External supervisor with durable metadata, health checks and a recorded rollback target.
- Process-generation replacement.
- Full hot-swap execution inside V1, before V1 acceptance.
- Change classification of body-only versus layout, export and signature change, checked by the verifier with stable error codes.

Module loading, dispatch indirection, generation IDs, the compiler as a swappable module and the fail-closed reachability registry are delivered in Stage A1; Stage F keeps the supervisor, process-generation replacement and state migration in full.

Exit criteria: tested replacement and rollback without unloading live code or losing required durable state. Verification: replacement and rollback tests with a live stack frame, callback, thread and function reference; state migration contract tests covering forward, reverse and irreversible declarations; process-termination fault injection driven by the external supervisor.

## 20. Architecture acceptance criteria

The architecture is conformant when each criterion below holds; the verification method states how conformance is demonstrated.

- Components have explicit authority boundaries.
  Verification: the authority matrix in §5.10 is checked against the component responsibilities, and every MUST NOT boundary has a negative test that an unauthorized write is rejected.
- TIR is the semantic authority.
  Verification: verifier, optimizer and translator consume the same TIR hash; a conformance test confirms that no second semantic source is accepted.
- Compiler and verifier are separated.
  Verification: negative test in which the compiler emits invalid TIR and the verifier rejects it; dependency check shows the verifier does not depend on compiler internals.
- Translator cannot change evidence or policy.
  Verification: negative test that a translator write to evidence, TIR, source or policy is rejected.
- Promotion is independent and fail-closed.
  Verification: a decision truth table over the fail-closed conditions of THEMIS-ASSURANCE-SPEC-001 §17, with one negative test per missing, invalid, stale or unsigned input.
- Static-first verification is enforced.
  Verification: negative test in which a required static check is replaced by a runtime check and the policy must flag or reject it.
- Native and VM execution preserve the same semantics.
  Verification: differential execution of the same corpus on native and VM paths.
- Runtime replacement respects code lifetime and state migration.
  Verification: replacement tests with live frame, callback, thread and function reference; state migration contract tests; fault injection.
- Agent APIs support semantic navigation and typed transformations.
  Verification: API contract and schema tests, plus a round trip of TIR, typed patch and TIR query.
- Provenance is preserved end-to-end.
  Verification: trace test from artifact to source map to TIR to source; a negative test confirms that a broken link is detected.
- Standard-library delivery matches the delivery contract.
  Verification: the GATE-13 standard-library gate passes under [THEMIS-LANG-LDS-001 §20 AC-15](../language/themis-language-design-spec.md); the tracked suite covers all 13 clusters, every module and every conformance ID of [THEMIS-STDLIB-001](../stdlib/themis-stdlib.md), and the gate record names the measured revision and any declared limitation.

## 21. Final architecture position

Themis is an agent-operated software production system built around a strict programming language, canonical semantics, independent assurance and evidence-backed human review.

The architecture does not require humans to read source. It requires the system to make behavior inspectable, claims traceable and deployment decisions enforceable.

## 22. Evidence classes and vocabulary

One term has one meaning in this specification. The following classes are distinct and MUST NOT be substituted for one another.

- **Fact**: a semantic property encoded in canonical TIR or recorded in an evidence record. A fact is what the system states; it is not by itself an assurance status or a conclusion.
- **Proof**: a machine-checkable derivation that establishes a property under declared assumptions, verifier version and scope. A proof is recorded as a proof object.
- **Static analysis**: a compiler or verifier check that derives a property by a defined analysis procedure. A static analysis result can be conservative, that is, it can fail to establish a property that actually holds.
- **Test**: an empirical observation of one or more executions. A test is evidence for the exercised inputs only and never establishes a universal property.
- **Assumption**: a declared condition that is not established by evidence, owned and scoped in THEMIS-ASSURANCE-SPEC-001 §12, and accepted by policy. An assumption is not evidence.

"Compiler success" states that compilation completed; it does not state that an obligation is verified or that an artifact is deployable. Assurance status names and their definitions belong to THEMIS-ASSURANCE-SPEC-001 §4 and are not redefined here. TCTL terminology, prohibited wording and the terminology registry belong to THEMIS-TRANSLATION-SPEC-001 §8.

## 23. Open decisions and assumptions

No decision recorded in the architecture baseline is changed by this revision. Proposals that would change a decision, or that need an experiment before a decision is possible, are recorded here with their owner. This section does not decide them.

### 23.1 Open decisions

- OD-01 TIR canonical serialization and hash algorithm. Owner: Architecture §7.2. Status: DECIDED by D-01, record [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md).
- OD-02 Division of static obligations between compiler checks and independent verifier checks: independent re-check of types and ownership, or structural validation plus declared obligations. Owner: Assurance (THEMIS-ASSURANCE-SPEC-001 §5, §10) with Architecture §5.5. Status: DECIDED by D-03, record [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md).
- OD-03 Memory model, atomic ordering set and verified concurrency subset for V1. Owner: Language Design (THEMIS-LANG-LDS-001 §10) with Architecture §10. Status: DECIDED by D-04, record [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md).
- OD-04 Preservation mechanism for critical optimization passes in V1 and the resulting TCB composition. Owner: Architecture §6.3 with Assurance §11. Status: DECIDED by D-05 and D-06, records [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md) and [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md).
- OD-05 Enumeration of the V1 supported subset. Owner: Language Design (THEMIS-LANG-LDS-001 §20) with Architecture §18 and §19. Status: DECIDED by O-14, record [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md). Unblocks: Stage A and Stage B exit criteria.
- OD-06 On-disk schema of the V1 package manifest and lock record. Owner: Architecture §13. Status: DECIDED by D-09, record [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md).
- OD-07 Machine-readable promotion policy schema, decision record schema, audit location and the promotion profiles for development, staging and production. Owner: Assurance (THEMIS-ASSURANCE-SPEC-001 §17). Status: DECIDED by D-07 and D-08, records [DR-ASR-D07](../../docs/decisions/DR-ASR-D07.md) and [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md). Architecture §5.8 requires the policy engine to consume and produce these.
- OD-08 Publication and version-bump procedure for the TIR schema companion artifact. Owner: Architecture §7.1 with the documentation change-management rules. Status: DECIDED by D-10, record [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md).
- OD-09 Compiler host language, bootstrap strategy, pinned LLVM toolchain version, source-map emission and ARM64 macOS ABI details. Owner: Architecture §6.1 and §6.2. Status: DECIDED by D-11, record [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md).
- OD-10 Capability grant, attenuation and revocation semantics and effect inclusion rules. Owner: Language Design (THEMIS-LANG-LDS-001 §8). Status: DECIDED by O-13, record [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md). Architecture §7.1 carries analysis coverage markers regardless of this decision.
- OD-11 Diagnostic schema ownership, versioned diagnostic code registry and severity and category enumerations. Owner: Language Design (THEMIS-LANG-LDS-001 §13). Status: DECIDED by D-12, record [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md).

### 23.2 Assumptions

- A-01 The V1 compiler is hosted in Rust, a memory-safe host language, with an LLVM toolchain available on macOS ARM64, and is non-self-hosted in V1 (D-11, record [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md)); the host choice OD-09 is closed by D-11.
- A-02 OD-01 is closed by D-01 (record [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)); every recorded `tir_hash` carries the version tuple `{canonicalization_version, hash_algorithm, digest}` of §7.2.
- A-03 Assurance assumption records, their owners and their acceptance rules are defined by THEMIS-ASSURANCE-SPEC-001 §12 and are not defined here.
- A-04 No architecture decision of the baseline is changed by this revision.

### 23.3 Proposals not adopted in this revision

- Making translation validation, differential execution or bounded translation validation a MUST for critical passes in §6.3 was recorded as OD-04 and is now fixed by D-05 (record [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md)); the per-pass preservation contract replaces the baseline SHOULD level.
- Removing the TIR content list from THEMIS-LANG-LDS-001 §15 is outside the authority of this specification; §7.1 instead declares this section the single normative definition of the TIR schema, consistent with the authority table of THEMIS-LANG-LDS-001 §0.2. Synchronisation of the Language Design Specification is left to that document's owner.
- Proposals that add fields to claim, evidence, report or TCTL schemas belong to THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 and are not adopted in this document.

## 24. Changes in this revision

- §7.1 declares §7 the single normative definition of the TIR schema, with a versioned companion artifact under `spec/tir/`; §7.2 adds canonical serialization and hash-input requirements and records OD-01.
- §5.5 records the open decision OD-02 on the scope of the independent verifier, with a release-record obligation for the verifier.
- §6.3 adds the TCB fallback rule for optimization passes and records OD-04 without changing the baseline SHOULD level for preservation mechanisms.
- §7.1 adds effect and capability analysis coverage markers to the TIR content list and to the translator-facing facts.
- §5.8 requires machine-readable policy input and a decision record; the schema and audit location are recorded as OD-07.
- §13 adds manifest and lock-record requirements and defines "release build"; the on-disk schema is recorded as OD-06.
- §5.10 adds the authority boundaries matrix with negative-test requirements; §5.1 requires a schema version and a request ID on every request and response.
- §19 and §20 add a named verification method to each stage exit criterion and each acceptance criterion, and §19 states the authoritative technical implementation order.
- §8.2 and §8.3 fix the verified VM bytecode model (typed stack-based instruction set, structured control flow, validation at load time, versioned container sections/chunks with strippable debug chunks, generation identity, decoder and validator in the TCB, VM as candidate sandbox and differential oracle) and record the closure of D-02. §5.5 and §23.1 record the closure of D-03 and the closed V1 verifier obligation set.
- §6.3 fixes the per-pass preservation contract for critical TIR-to-TIR passes (mandatory differential execution against the reference TIR evaluator, bounded SMT translation validation where a validator exists, TIR-to-LLVM lowering and LLVM passes as explicit TCB members, alive-tv in CI as an evidence kind distinct from proof, uncovered passes named in the TCB manifest, no fully verified compiler in V1) and records the closure of D-05; §19 Stage C and §23.1 OD-04 record the closure of D-05 and D-06.
- §5.8 and §23.1 OD-07 record the closure of D-07 and D-08 by records DR-ASR-D07 and DR-ASR-D08: the policy and decision-record schema, the append-only audit, the role-separated threshold signing and the three graded promotion profiles are owned by THEMIS-ASSURANCE-SPEC-001 §17.
- §10, §19 and §23.1 OD-03 record the closure of D-04 by record DR-LDS-D04: the V1 memory model, atomic ordering set and verified concurrency subset are the repaired RC11-style axiomatic memory model with the two-tier atomic ordering set and the Tree Borrows aliasing family owned by THEMIS-LANG-LDS-001 §10, and TIR records the ordering of every atomic operation and the synchronization identity of every synchronization operation.
- §19 and §23.1 OD-05 record the closure of O-14 by record DR-LDS-O14: the V1 supported subset is the closed and frozen list owned by THEMIS-LANG-LDS-001 §20, which unblocks the Stage A and Stage B exit criteria.
- §23.1 OD-09 records the closure of D-11 by record DR-ARCH-D11; §23.2 A-01 states the host fixed by §6.1: Rust, a memory-safe host language, non-self-hosted in V1.
- §23.1 OD-10 records the closure of O-13 by record DR-LDS-O13: the capability grant, attenuation and revocation model and the effect inclusion rules are owned by THEMIS-LANG-LDS-001 §8.
- §23.1 OD-11 records the closure of D-12 by record DR-LDS-D12: the versioned diagnostics schema and the additive-only diagnostic code registry are published under `spec/diagnostics/`.
- §9 and §11.3 record D-30 by record DR-ARCH-D30: the lifetime of a module generation's arena is bound to the generation (lexical region and arena blocks keep THEMIS-LANG-LDS-001 §6.4); the reachability registry of D-13 is the single release gate for a generation arena and static escape analysis alone must not be used to free it; a swap that would change the lifetime of an existing value across a generation boundary is rejected fail-closed and runtime ownership or lifetime promotion is prohibited; reference counting and shared ownership are not part of V1 and a later need is a language abstraction with a verifier obligation, never a runtime-only behaviour, with no implicit resource acquisition.
- §8.1, §8.2, §8.3, §18 and §19 record D-29 by record DR-ARCH-D29: the execution model is two-tier at the change-frequency boundary (AOT native for L0–L3 and performance-critical code, validated bytecode on the verified VM interpreter, tier 0, for the dynamic tier L4); bytecode is the carrier of hot-load, hot-reload and hot-swap for L4; the interpreter is the V1 dynamic-tier engine and JIT remains "MAY be added after verification"; the hot-swap contract of D-13 is unchanged and no JIT, deoptimization or in-place swap is in V1; the WP-12 bytecode container, validator and interpreter may proceed before or in parallel with WP-11 without changing the Stage C gate.
- §8.2 links the published normative companion artifact of the VM bytecode format, [THEMIS-BYTECODE-001](../../spec/bytecode/themis-bytecode.md) (`spec/bytecode/themis-bytecode.md`, version 0.0.1), as the concrete v0.0.1 container, instruction set, validation algorithm and obligation facts; the owning specification remains the single normative definition of the format and D-02 keeps its value and status.
- §23.1 OD-11 (record DR-LDS-D12) and the diagnostics companion artifact: [THEMIS-DIAG-REG-001](../../spec/diagnostics/themis-diagnostics-registry.md) is republished at version 0.0.2 with diagnostics schema_version 1.1, registry_version 0.0.2 (60 codes across six categories including `tir`), the runtime-check diagnostic record shape, the golden snapshot scheme and the lossless LSP 3.17 and SARIF 2.1.0 adapter mapping; no architecture rule changed.
- §18 records that the package manifest and lock-record schema is decided by D-09 (record [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md)) and that the artifact is not yet published (WP-20); no decision value, status or normative rule changed; version header aligned to 0.0.36.

## 25. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 29 December 2026 | Initial SemVer baseline: versions reset to 0.0.1 under Semantic Versioning 2.0.0; file names drop the version suffix; no decision changed. | THEMIS-ARCH-LANG-001 |
| 0.0.2 | 29 December 2026 | PATCH: version header aligned to the 0.0.2 release set; no content change. | THEMIS-ARCH-LANG-001 |
| 0.0.3 | 29 December 2026 | PATCH: closed D-11 and D-13 (records DR-ARCH-D11 and DR-ARCH-D13). §6.1 fixes the Rust memory-safe non-self-hosted host, seed and exact LLVM pin provenance, gated post-V1 self-hosting, the Apple ARM64 ABI profile companion artifact and one TIR span table for DWARF 5 and ECMA-426 source maps. §18 places hot-load, hot-reload and hot-swap in V1. §19 adds Stage A1 (reloadable module foundation after Stage A) and keeps Stage F for the supervisor, process-generation replacement and state migration. | THEMIS-ARCH-LANG-001 |
| 0.0.4 | 29 December 2026 | PATCH: closed D-01, D-10 and D-09 (records DR-ARCH-D01, DR-ARCH-D10 and DR-ARCH-D09). §7.1 fixes canonical TIR as CFG with typed SSA values and explicit regions and blocks, separate from optimizer normal forms, reserves the generation ID and versioned export fields from the first schema version, and records the `spec/tir/` publication and bump procedure. §7.2 fixes deterministic CBOR as the hashed form, JCS as review projection only, the hash-input formula and the `{canonicalization_version, hash_algorithm, digest}` record with SHA-256 default and BLAKE3 allowed. §13 fixes the versioned manifest and lock record, separate `schema_version`, MVS resolver with the resolved build list pinned in the lock, content-addressed immutable store, yank without deletion, SLSA-style build provenance with a reserved attestation field, and one shared source-revision identifier. | THEMIS-ARCH-LANG-001 |
| 0.0.13 | 29 December 2026 | PATCH: closed D-02 and D-03 (records DR-ARCH-D02 and DR-ASR-D03). §8.2 fixes the typed stack-based bytecode validated at load time, structured control flow, versioned container sections/chunks with strippable debug chunks, generation identity, decoder and validator in the TCB and the VM dual role as candidate sandbox and differential oracle; §8.3 binds JIT to load-time-validated bytecode; §5.5 and §23.1 record the closure of D-03. | THEMIS-ARCH-LANG-001 |
| 0.0.14 | 29 December 2026 | PATCH: closed D-05 and D-06 (records DR-ARCH-D05 and DR-ASR-D06). §6.3 fixes the per-pass preservation contract for critical TIR-to-TIR passes: mandatory differential execution against the reference TIR evaluator, bounded SMT translation validation where a validator exists, TIR-to-LLVM lowering and LLVM passes as explicit TCB members, alive-tv in CI as an evidence kind distinct from proof, every uncovered pass named in the TCB manifest and no fully verified compiler in V1; §19 Stage C and §23.1 OD-04 record the closure. | THEMIS-ARCH-LANG-001 |
| 0.0.22 | 30 December 2026 | PATCH: §3.1 records the grammar and punctuation decision (record DR-LDS-O01, grammar artifact THEMIS-GRAMMAR-001 under `spec/grammar/`); §19 Stage 0 points to the record and artifact; version header aligned to the 0.0.22 release set. | THEMIS-ARCH-LANG-001 |
| 0.0.23 | 30 December 2026 | PATCH: version header aligned to the 0.0.23 release set; no content change (identifier naming policy O-02 and string literal escape form O-03 recorded in the Language Design Specification and the grammar artifact). | THEMIS-ARCH-LANG-001 |
| 0.0.24 | 30 December 2026 | PATCH: version header aligned to the 0.0.24 release set; no content change (SYN-NESTING-DEPTH diagnostic template recorded in the grammar artifact diagnostics registry). | THEMIS-ARCH-LANG-001 |
| 0.0.25 | 30 December 2026 | PATCH: version header aligned to the 0.0.25 release set; no content change (canonical format prose errata in the grammar artifact). | THEMIS-ARCH-LANG-001 |
| 0.0.26 | 30 December 2026 | PATCH: version header aligned to the 0.0.26 release set; no content change (diagnostics schema and code registry companion artifact published under `spec/diagnostics/`, record DR-LDS-D12). | THEMIS-ARCH-LANG-001 |
| 0.0.27 | 30 December 2026 | PATCH: version header aligned to the 0.0.27 release set; §7.1 records the TIR schema companion artifact publication at schema version 0.0.2 and canonical form version 0.0.2 (THEMIS-TIR-SCHEMA-001). | THEMIS-ARCH-LANG-001 |
| 0.0.28 | 30 December 2026 | PATCH: version header aligned to the 0.0.28 release set; §7.1 records the TIR schema companion artifact publication at schema version 0.0.3 and canonical form version 0.0.3 (THEMIS-TIR-SCHEMA-001). | THEMIS-ARCH-LANG-001 |
| 0.0.29 | 30 December 2026 | PATCH: version header aligned to the 0.0.29 release set; §7.1 records the TIR schema companion artifact publication at schema version 0.0.4 and canonical form version 0.0.4 (THEMIS-TIR-SCHEMA-001). | THEMIS-ARCH-LANG-001 |
| 0.0.30 | 30 December 2026 | PATCH: version header aligned to the 0.0.30 release set; §7.1 records the TIR schema companion artifact publication at schema version 0.0.5 and canonical form version 0.0.5 (THEMIS-TIR-SCHEMA-001). | THEMIS-ARCH-LANG-001 |
| 0.0.31 | 30 December 2026 | PATCH: closed OD-03, OD-05, OD-09, OD-10 and OD-11 in §23.1 to match the decision records DR-LDS-D04 (D-04), DR-LDS-O14 (O-14), DR-ARCH-D11 (D-11), DR-LDS-O13 (O-13) and DR-LDS-D12 (D-12); §10, §19 and §23.1 record the closure of D-04 and O-14, and §23.2 A-01 states the Rust memory-safe non-self-hosted host of D-11. No decision value changed. | THEMIS-ARCH-LANG-001 |
| 0.0.32 | 30 December 2026 | PATCH: closed D-29 (record DR-ARCH-D29). §8.1 and §8.2 fix the two-tier execution model at the change-frequency boundary L0–L4, bytecode as the carrier of the dynamic tier L4 and the interpreter of the verified VM as tier 0; §8.3 keeps JIT "MAY be added after verification" and out of V1; §18 states the Execution line as the two modes at the L0–L4 tiers; §19 lets the WP-12 bytecode container, validator and interpreter proceed before or in parallel with WP-11 without changing the Stage C gate. No earlier decision reopened. | THEMIS-ARCH-LANG-001 |
| 0.0.33 | 30 December 2026 | PATCH: closed D-30 (record DR-ARCH-D30). §9 binds arena lifetime to the module generation, keeps lexical region and arena blocks under THEMIS-LANG-LDS-001 §6.4 and prohibits runtime ownership or lifetime promotion and reference counting or shared ownership in V1; §9 and §11.3 make the reachability registry of D-13 the single release gate for a generation arena and prohibit static escape analysis alone as the release reason; a swap that would change the lifetime of an existing value across a generation boundary is rejected fail-closed. No earlier decision reopened. | THEMIS-ARCH-LANG-001 |
| 0.0.34 | 30 December 2026 | PATCH: §8.2 links the published normative companion artifact [THEMIS-BYTECODE-001](../../spec/bytecode/themis-bytecode.md) (`spec/bytecode/`, version 0.0.1) for the VM bytecode format fixed by D-02; §24 records the change; no decision value, status or normative rule changed; version header aligned to 0.0.34. | THEMIS-ARCH-LANG-001 |
| 0.0.35 | 30 December 2026 | PATCH: §24 records the republication of the diagnostics companion artifact [THEMIS-DIAG-REG-001](../../spec/diagnostics/themis-diagnostics-registry.md) (`spec/diagnostics/`, version 0.0.2, diagnostics schema_version 1.1, registry version 0.0.2, 60 codes, runtime-check record shape, snapshot scheme and lossless adapters); no decision value, status or normative rule changed; version header aligned to 0.0.35. | THEMIS-ARCH-LANG-001 |
| 0.0.36 | 30 December 2026 | PATCH: §18 replaces the OPEN schema wording for the package manifest and lock record (OD-06) with the decision record DR-ARCH-D09 and the WP-20 publication status; §24 records the change; no decision value, status or normative rule changed; version header aligned to 0.0.36. | THEMIS-ARCH-LANG-001 |
| 0.1.0 | 1 January 2027 | MINOR: version header aligned to the 0.1.0 V1 release set (release-set milestone recorded in the change record under THEMIS-VERSION-001 §5.1: all thirteen gates GATE-01 to GATE-13 `Passed`, the V1 implementation delivered across Stages A to F); no decision value, status or normative rule changed. | THEMIS-ARCH-LANG-001 |
| 0.2.0 | 1 January 2027 | MINOR: release-set milestone — the consolidated V1.1/V1.2 closure release set (all fifteen gates GATE-01 to GATE-15 `Passed` at revision `4632291`, GATE-15 with declared limitations); version header aligned to 0.2.0; §7.1 records the TIR schema companion artifact at schema version 0.0.9 and canonical form version 0.0.9; GATE-13 is the normative standard-library gate under D-32 and AC-15/criterion 11 are recorded at the V1.1 revision; no decision value, status or normative rule changed. | THEMIS-ARCH-LANG-001 |
| 0.2.1 | 1 January 2027 | PATCH (compatible): release-set alignment for the WP-32 pass-3 verifier closure release set; version header aligned to 0.2.1; no decision value, status or normative rule changed. | THEMIS-ARCH-LANG-001 |
| 0.3.0 | 1 January 2027 | MINOR (release-set milestone): post-V1 expansion release set; version header aligned to 0.3.0; the additive post-V1 companion artifacts (LSP 0.1.0, registry 0.1.1, distributed runtime 0.1.1) and the bounded post-V1 language extensions of decision [DR-IDX-D34](../../docs/decisions/DR-IDX-D34.md) are recorded without changing any V1 architecture rule, decision value or gate condition. | THEMIS-ARCH-LANG-001 |
| 0.4.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.4.0; version header aligned to 0.4.0; the additive post-0.3.0 increments (ABI 0.6.0 with 69 host runtime symbols, TIR schema 0.0.10 published (54 instruction kinds; 50 positive + 46 negative = 96 fixture files; no-import V1 emission stays 0.0.9), registry 0.1.2 and distributed 0.1.3, selfhost 0.5.0 working record) are recorded without changing any V1 architecture rule, decision value or gate condition. | THEMIS-ARCH-LANG-001 |
| 0.5.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.5.0; version header aligned to 0.5.0; the additive post-0.4.0 increments (package-aware build driver and `themis.build_plan.v2`, R9 syscall target runtime and Themis-owned driver, runtime R3 memory accounting, optimized host-runtime archive, selfhost 0.6.0 with R6.6 and refreshed TCB manifests) are recorded without changing any V1 architecture rule, decision value or gate condition. | THEMIS-ARCH-LANG-001 |
| 0.6.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.6.0; version header aligned to 0.6.0; records the additive post-0.5.0 increments (selfhost 0.7.0 R6.6 continuation, R9 C0 source-subset compiler CLI and compile-only chain, Stage A report-only auto-parallel analysis, `themis.package_build_record.v1` and THEMIS-PKG-001 0.2.0, THEMIS-DIST-001 0.1.4 adaptive exec poll, task-56 compiler build performance and refreshed TCB manifests) without changing any V1 architecture rule, decision value or gate condition. | THEMIS-ARCH-LANG-001 |
| 0.7.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.7.0; version header aligned to 0.7.0; records the additive post-0.6.0 increments (selfhost 0.8.0 R6.7 diagnostic parity and function-span sidecar, R9 C0 extended source-subset compiler, THEMIS-PKG-001 0.2.1 consumer build-record verification and TIR hash record correction, external enum references/layout witnesses, task-66 parallel build memory admission, task-67 network/TLS readiness optimization and refreshed TCB manifests) without changing any V1 architecture rule, decision value or gate condition; the independent 0.7.0 audit addendum is pending reviewer at this commit. | THEMIS-ARCH-LANG-001 |
| 0.8.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.8.0; version header aligned to 0.8.0; records the Option A C1 subset compiler candidate artifacts/evidence (S28; C0' seed, C1=C2=C3 fixed point, audits, `release_evidence=false`) without changing any V1 architecture rule, decision value or gate condition; no companion artifact version changes; TCB manifests unchanged; the v0.7.0 full records remain historical and were not rerun for 0.8.0; the independent 0.8.0 audit addendum is pending reviewer at this commit. | THEMIS-ARCH-LANG-001 |
| 0.9.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.9.0; version header aligned to 0.9.0; records the Option A C1 subset compiler candidate at S31 (source code `417d5665`; release baseline `20041874`; C0' seed, S 133,096 B, C1=C2=C3 fixed point 4,767,744 B, Tier A0 PASS, 28 fixture stage runs, 59 clean-env checks, `release_evidence=false`; `u{HEX}` escapes; S29/S30 memory work; runner `--memory-metric` (`rss` or `footprint`); rich compiler not compiled by C1; gap analysis/S32-S36 roadmap as non-claim) without changing any V1 architecture rule, decision value or gate condition; no companion artifact changes; TCB unchanged; no full conformance/cargo/E14 rerun at 0.8.0 or 0.9.0 after S28 (v0.7.0 records historical); formatting residual declared; the independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. | THEMIS-ARCH-LANG-001 |
| 0.10.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.10.0; version header aligned to 0.10.0; records the Option A S38 rich compiler candidate (implementation `8536f7a4`; release baseline `d5637c46`; C0' 1,478,560 B; S 149,358 B; C1=C2=C3 4,767,744 B; rich source 406,185 B / 860 declarations; rich target 15,007,744 B; Patch A checker safety; TIR backend stage0/LLVM; not full V1), S32-S37 substrate and runner host-memory preflight, and refreshed S38 selfhost records at `d5637c46` (447/447, 340/340, 16/16, typecheck 81/81, span 860 rows/149,416 B `d0d68caf...`, TIR 26,433,726 B `52484409...`, object 15,058,168 B `437bbb17...`; pre-Patch-A values history) without changing any V1 architecture rule, decision value or gate condition; no companion artifact changes; TCB unchanged; no full conformance/cargo/E14 rerun at 0.8.0, 0.9.0 or 0.10.0 after S28; formatting residual declared; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. | THEMIS-ARCH-LANG-001 |
