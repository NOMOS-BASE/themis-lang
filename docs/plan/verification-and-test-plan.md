# Themis Lang Verification and Test Plan

**Status:** Draft — 0.0.1
**Version:** 0.0.1
**Scope:** Verification strategy, test suites, evidence model, and CI gates for the V1 implementation of Themis Lang.
**Normative owners:** [THEMIS-LANG-LDS-001](../../spec/language/themis-language-design-spec.md) §20, [THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md) §20, [THEMIS-ASSURANCE-SPEC-001](../../spec/assurance/themis-assurance-spec.md) §15 and §20, [THEMIS-TRANSLATION-SPEC-001](../../spec/translation/themis-translation-spec.md) §14, and [THEMIS-INDEX-001](../../spec/documentation-index.md) §3.4 and §6.

This plan is non-normative. Where it conflicts with a normative specification, the owning specification governs. It cites [THEMIS-ASSURANCE-SPEC-001 §4] for assurance statuses and does not redefine them.

## Purpose and scope

This plan defines how the V1 implementation demonstrates that it satisfies the acceptance criteria of the four normative specifications. It covers:

- Test levels, domain suites, and stable suite codes (`VT-01` through `VT-28`).
- The traceability matrix from every V1 acceptance criterion to suite codes, evidence types, and gates.
- Verification methods: unit and integration tests, property-based tests, fuzzing, mutation testing, differential testing, translation validation, regression tests, and fault injection.
- The evidence and claim model that binds every result to a revision.
- CI gates (`VGATE-01` through `VGATE-10`) and their mapping to version bands from 0.0.1 to less than 1.0.0.
- The agent benchmark plan that supports acceptance criterion AC-12 and open decision O-15.
- Tooling, roles, responsibilities, and the finding process.

Out of scope for this revision: a full verification plan for a certified safety product, and compliance mapping to external safety standards.

## Verification principles and assurance statuses

### Static-first verification

Static verification is primary. The compiler and the independent verifier must perform every mandatory static check listed in [THEMIS-ASSURANCE-SPEC-001 §5.1] whenever the property is decidable within the supported language and analysis model. Runtime checks are supplemental, explicit, recorded in TIR, and permitted only under the conditions of [THEMIS-ASSURANCE-SPEC-001 §5.3]. Replacing a mandatory static check with a runtime check is a failure, not a mitigation ([THEMIS-INDEX-001 X-04]).

### Tests are empirical evidence, not proof

A test result is an empirical observation over the exercised inputs. It never establishes a universal property ([THEMIS-ARCH-LANG-001 §22], [THEMIS-ASSURANCE-SPEC-001 §15]). No test result, benchmark result, mutation score, or fuzz run may be reported with a status stronger than `tested`. A pass in the suites below supports `tested` evidence only; proof-level claims require a sound static proof with a declared verifier version, ruleset, assumptions, and scope.

### Assurance statuses

Every claim records exactly one of the eight statuses defined in [THEMIS-ASSURANCE-SPEC-001 §4]. The status meanings below are quoted verbatim from that section, which is the sole authority:

| Status | Meaning | Proof? |
|---|---|---|
| `proven_static` | Established by a sound static proof within declared assumptions and verifier scope | Yes, with scope |
| `checked_static` | Established by a static analysis that is not a formal proof or is conservative | No |
| `checked_runtime` | Checked during execution at an identified program point | No |
| `tested` | Observed in specified test executions | No |
| `assumed` | Accepted as an explicit assumption | No |
| `unknown` | Not established or insufficiently analyzed | No |
| `rejected` | A mandatory obligation failed | No |
| `not_applicable` | Property does not apply under a documented rule | No |

A report or summary must not collapse these statuses into a generic pass state. Each claim also carries the `status_basis` record required by [THEMIS-ASSURANCE-SPEC-001 §4.1]; a missing or unresolved `status_basis` fails closed as `unknown`.

### Oracle discipline

Each test declares its oracle before it runs:

- Compiler diagnostics for rejection suites, keyed by stable diagnostic codes.
- A reference evaluator for semantic differential tests.
- Canonical TIR bytes and `tir_hash` for determinism tests.
- A decision truth table for policy tests.
- A schema validator for structured records.
- Recorded golden snapshots for diagnostics and reports.

A test without a declared oracle is documentation, not evidence.

## Test levels, suites, and domain coverage

The levels are ordered from cheapest to most expensive: unit, conformance, property-based, differential, fuzz, mutation, integration, end-to-end, and benchmark. Run every level on the same revision identity; record a missing level as a known limitation rather than skipping it silently.

| Code | Domain | Purpose and fixtures | Evidence type | Gate |
|---|---|---|---|---|
| VT-01 | Grammar positive | Published grammar conformance corpus; every valid input has exactly one parse and a canonical AST. | Conformance report | VGATE-02 |
| VT-02 | Grammar negative | Malformed inputs, lexical violations, ASCII-only source violations; each is rejected with a structured diagnostic. | Negative test report | VGATE-03 |
| VT-03 | Grammar ambiguity | Inputs intended to be ambiguous; each has exactly one declared parse and no parser conflict. | Conformance report | VGATE-02 |
| VT-04 | Grammar round-trip | Parse, print, and re-parse ANS; token and symbol identity preserved. | Round-trip report | VGATE-02 |
| VT-05 | Parser fuzz | Bounded parser and lexer fuzzing with corpus identity, seeds, duration, and crash or hang count. | Fuzzing report | VGATE-04 |
| VT-06 | Type determinism | Positive type suite; two runs on the same input yield identical diagnostic code sets. | Conformance report | VGATE-02 |
| VT-07 | Type negative | Ill-typed fixtures rejected before execution; one fixture per type rule class. | Negative test report | VGATE-03 |
| VT-08 | Generics and monomorphization | Determinism of specialization identities; cycle and limit rejection fixtures. | Conformance and negative report | VGATE-02 |
| VT-09 | Ownership and borrowing negative | Compile-fail corpus with at least one fixture for each prohibition in [THEMIS-LANG-LDS-001 §6.2] within the closed supported subset. | Negative test report | VGATE-03 |
| VT-10 | Ownership mutation | Mutants of ownership and borrowing rules; each matching fixture must fail the suite. | Mutation report | VGATE-04 |
| VT-11 | Lifetimes, regions, low-level boundary | Region escape and lifetime fixtures; checked-to-low-level boundary status tests; unauthorized escape fixtures. | Negative and integration report | VGATE-03 |
| VT-12 | Effects and capabilities | Callee effect outside the caller declared effect set; capability access missing on the call path; capability coverage markers in TIR. | Negative and differential report | VGATE-03 |
| VT-13 | Concurrency | Declared memory model and atomic orderings; data-race rejection in the verified subset; cancellation and cleanup paths; out-of-subset constructs marked unknown. | Negative, dynamic, and model report | VGATE-03 |
| VT-14 | Error paths | Explicit Result and Option branches; no implicit exception propagation; TIR failure-path records for each branch; error-path coverage report. | Conformance and negative report | VGATE-03 |
| VT-15 | Diagnostics and error model | Diagnostics schema validation, closed severity and category enums, registry membership, golden snapshots keyed by code. | Conformance report | VGATE-02 |
| VT-16 | TIR canonical form | ANS to TIR to ANS round trip; symbol identity; canonical serialization and `tir_hash` equal across two builds; version tags present. | Conformance report | VGATE-02 |
| VT-17 | TIR decoder and verifier fuzz | Bounded decoding fuzz; no crash or hang; malformed or non-canonical TIR rejected by the verifier without compiler trust. | Fuzzing and negative report | VGATE-04 |
| VT-18 | Verifier rules and static-first | Mutation of verifier rules; negative test replacing a mandatory static check with a runtime check; optimizer removal of a required check fails. | Mutation and negative report | VGATE-03 |
| VT-19 | Assurance claims and statuses | Fixtures for all eight statuses with valid `status_basis`; collapsing statuses fails; runtime-check records; fail-closed promotion truth table. | Schema and policy test report | VGATE-06 |
| VT-20 | Evidence binding and invalidation | Revision binding, hash mismatch, cycle rejection, transitive stale propagation, promotion revocation, two-build package hash equality. | Evidence validation report | VGATE-06 |
| VT-21 | Differential execution | Shared corpus on reference evaluator, verified VM, and native ARM64 macOS; results must be equal. | Differential report | VGATE-05 |
| VT-22 | Compiler preservation | Translation validation or differential fuzzing of critical passes; uncovered passes listed in the TCB manifest. | Translation-validation and fuzz report | VGATE-05 |
| VT-23 | Translation and TCTL | Translator profiles from canonical TIR and assurance evidence; claim ID resolution; TCTL negative corpus; prompt injection; mutation isolation. | Conformance, negative, and adversarial report | VGATE-07 |
| VT-24 | Runtime evolution | Module load, reload, reclamation, state migration, process-generation replacement, rollback, supervisor fault injection. | Integration and fault-injection report | VGATE-08 |
| VT-25 | Authority boundaries and provenance | Negative tests for unauthorized writes to source, TIR, evidence, or policy; trace from artifact to source map to TIR to source; broken-link detection. | Negative and trace report | VGATE-04 |
| VT-26 | Agent API contracts | Schema and schema-version validation for each agent operation; TIR query, typed patch, and TIR round trip. | API contract report | VGATE-09 |
| VT-27 | Agent benchmarks and evaluation | Stratified fixed corpus, fixed seeds and baseline, reported metrics, threshold check when O-15 is fixed. | Benchmark report | VGATE-09 |
| VT-28 | Regression corpus | Every fixed defect has a regression fixture keyed by defect and diagnostic code; replay is deterministic. | Regression report | VGATE-10 |

## Verification methods

Each method maps to specific suite codes. Every run records inputs, corpus identity, seeds, tool versions, environment hashes, duration, and summary metrics in an evidence record as required by [THEMIS-ASSURANCE-SPEC-001 §15].

| Method | Target | Minimum requirement | Primary suites |
|---|---|---|---|
| Unit and integration tests | Every component and each boundary between components | One positive and one negative test per public obligation; integration tests cross authority boundaries. | VT-01, VT-06, VT-16, VT-24, VT-26 |
| Property-based tests | Parser, canonicalizer, TIR serializer, type checker | At least one invariant per property class: parse determinism, round trip, idempotent canonicalization, monotone diagnostic sets. Record seed and replay command. | VT-03, VT-04, VT-16 |
| Fuzzing | Parser, TIR decoder, verifier | Bounded decoding and resource limits; zero crashes and zero hangs; corpus identity and duration recorded. | VT-05, VT-17, VT-22 |
| Mutation testing | Ownership and borrowing rules, verifier rules, translator isolation | Generate mutants per declared operator set; report mutants generated, killed, and mutation score; the pass threshold follows D-15 when fixed. | VT-10, VT-18, VT-23 |
| Differential testing | Native execution, verified VM, reference evaluator, translator facts | Same inputs and environment across paths; any disagreement is a failure; shared corpus hashed. | VT-12, VT-21, VT-22 |
| Translation validation | Critical compiler passes | Per-run validation output when a validator applies; otherwise the pass is listed in the TCB manifest under D-05. | VT-22 |
| Regression testing | Every fixed defect and every closed finding | New fixture or golden snapshot added before the fix is accepted; replay keyed by revision. | VT-28, VT-15, VT-23 |
| Fault injection | Runtime evolution, recovery, supervisor | Inject process termination, migration failure, and rollback faults; required state must survive and cleanup must complete. | VT-24 |

## Acceptance traceability matrix

Each row maps one V1 acceptance criterion to the suite codes that exercise it, the evidence type recorded, and the gate that enforces it. Criterion IDs use the owning specification section: `LDS` for [THEMIS-LANG-LDS-001 §20], `ARCH` for [THEMIS-ARCH-LANG-001 §20], `ASSUR` for [THEMIS-ASSURANCE-SPEC-001 §20], and `TRANS` for [THEMIS-TRANSLATION-SPEC-001 §14].

| Criterion | Requirement (short) | Suite codes | Evidence type | Gate |
|---|---|---|---|---|
| LDS-AC-01 | Grammar deterministic with conformance tests | VT-01, VT-02, VT-03, VT-05 | Conformance, positive, negative, fuzz reports | VGATE-02 |
| LDS-AC-02 | Type checking static and deterministic | VT-06, VT-07 | Conformance and negative reports | VGATE-02 |
| LDS-AC-03 | Ownership and borrowing reject invalid programs | VT-09, VT-10, VT-11 | Negative corpus and mutation report | VGATE-03 |
| LDS-AC-04 | Effects and capabilities represented and checked | VT-12, VT-16 | Negative and differential reports | VGATE-03 |
| LDS-AC-05 | Generic monomorphization deterministic | VT-08 | Conformance and negative reports | VGATE-02 |
| LDS-AC-06 | Result and Option handling explicit | VT-14 | Negative and conformance reports | VGATE-03 |
| LDS-AC-07 | TIR preserves all supported semantics | VT-16, VT-21 | Round-trip and differential reports | VGATE-05 |
| LDS-AC-08 | Diagnostics structured and stable | VT-15 | Conformance and golden report | VGATE-02 |
| LDS-AC-09 | Native ARM64 execution on macOS | VT-21 | End-to-end and differential report | VGATE-05 |
| LDS-AC-10 | Verifier rejects invalid TIR independently | VT-17, VT-18 | Fuzz and negative reports | VGATE-04 |
| LDS-AC-11 | Canonical TIR serialization and hash deterministic | VT-16 | Conformance report | VGATE-02 |
| LDS-AC-12 | Agent benchmarks demonstrate measurable performance | VT-27 | Benchmark report | VGATE-09 |
| LDS-AC-13 | Translator output from semantic facts and evidence | VT-23, VT-25 | Negative and mutation reports | VGATE-07 |
| LDS-AC-14 | V1 supported subset defined and covered | VT-28, VT-01 to VT-26 coverage map | Documentary gate and conformance report | VGATE-01, VGATE-10 |
| ARCH-AC-01 | Explicit authority boundaries | VT-25 | Negative test report | VGATE-04 |
| ARCH-AC-02 | TIR is the semantic authority | VT-16, VT-25 | Conformance and negative reports | VGATE-02 |
| ARCH-AC-03 | Compiler and verifier separated | VT-17, VT-18 | Negative test and dependency check | VGATE-04 |
| ARCH-AC-04 | Translator cannot change evidence or policy | VT-23, VT-25 | Negative test report | VGATE-07 |
| ARCH-AC-05 | Promotion independent and fail-closed | VT-19 | Decision truth table and negative report | VGATE-06 |
| ARCH-AC-06 | Static-first verification enforced | VT-18 | Negative test report | VGATE-03 |
| ARCH-AC-07 | Native and VM preserve the same semantics | VT-21 | Differential execution report | VGATE-05 |
| ARCH-AC-08 | Replacement respects code lifetime and state migration | VT-24 | Replacement, migration, and fault-injection report | VGATE-08 |
| ARCH-AC-09 | Agent APIs support semantic navigation and typed transforms | VT-26 | API contract and round-trip report | VGATE-09 |
| ARCH-AC-10 | Provenance preserved end to end | VT-25 | Trace test and broken-link negative report | VGATE-06 |
| ASSUR-AC-01 | Independent TIR validation | VT-17 | Bounded-decoding fuzz and negative report | VGATE-04 |
| ASSUR-AC-02 | Static-first enforcement | VT-18 | Negative and mutation reports | VGATE-03 |
| ASSUR-AC-03 | Reject invalid ownership, lifetime, effect, capacity cases | VT-09, VT-11, VT-12 | Negative corpus with recorded verdicts | VGATE-03 |
| ASSUR-AC-04 | Explicit runtime-check records | VT-18, VT-19 | Schema validation and optimizer-removal negative test | VGATE-03 |
| ASSUR-AC-05 | Distinct statuses for all eight assurance statuses | VT-19 | Status fixture and collapse negative report | VGATE-06 |
| ASSUR-AC-06 | Revision-bound evidence | VT-20 | Hash mismatch and stale-evidence negative report | VGATE-06 |
| ASSUR-AC-07 | Evidence dependency and invalidation | VT-20 | Cycle rejection, transitive stale, revocation report | VGATE-06 |
| ASSUR-AC-08 | TCB and assumption reporting | VT-19, VT-20 | Schema validation and negative report | VGATE-06 |
| ASSUR-AC-09 | Fail-closed promotion policy | VT-19 | Truth-table and blocking-condition report | VGATE-06 |
| ASSUR-AC-10 | Translator isolation from verification authority | VT-23, VT-25 | Negative test report | VGATE-07 |
| ASSUR-AC-11 | Positive, negative, fuzz, mutation suites with metrics | VT-05, VT-10, VT-17, VT-18 | Suite inventory and metrics report | VGATE-04 |
| ASSUR-AC-12 | Reproducible assurance package generation | VT-20 | Two-build hash and manifest comparison report | VGATE-06 |
| TRANS-AC-01 | All profiles consume canonical TIR-derived facts | VT-23 | Conformance report | VGATE-07 |
| TRANS-AC-02 | Claims map to fact or claim IDs; dangling IDs invalid | VT-23 | Negative test report | VGATE-07 |
| TRANS-AC-03 | Assurance statuses preserved exactly across all statuses | VT-23 | Status coverage report | VGATE-07 |
| TRANS-AC-04 | Unknowns, assumptions, coverage gaps visible | VT-23 | Positive and negative report | VGATE-07 |
| TRANS-AC-05 | Translator cannot mutate source, TIR, evidence, policy | VT-23, VT-25 | Negative test report | VGATE-07 |
| TRANS-AC-06 | Prompt injection in source data does not alter behavior | VT-23 | Adversarial test report | VGATE-07 |
| TRANS-AC-07 | TCTL validation rejects unsupported claims | VT-23 | Negative TCTL corpus report | VGATE-07 |
| TRANS-AC-08 | Reports revision-bound and reproducible | VT-20, VT-23 | Reproducibility report | VGATE-07 |
| TRANS-AC-09 | Semantic diffs separated from textual diffs | VT-23 | Conformance report | VGATE-07 |
| TRANS-AC-10 | Translator output never treated as verification evidence | VT-19, VT-23 | Negative test report | VGATE-06 |
| TRANS-AC-11 | Human review decisions separately recorded | VT-23 | Conformance report | VGATE-07 |
| TRANS-AC-12 | Positive, negative, adversarial, regression tests pass | VT-23, VT-28 | Suite inventory and regression report | VGATE-10 |

A criterion passes only when its oracle output and check artifacts are attached to the V1 conformance record ([THEMIS-LANG-LDS-001 §20]).

## Evidence and claim model

### Revision-bound evidence

Every evidence record carries the fields required by [THEMIS-ASSURANCE-SPEC-001 §8]: `evidence_id`, `evidence_type`, `producer`, `version`, `input_hashes`, `configuration`, `output` or `output_digest`, `status`, `limitations`, and an artifact URI or inline payload. In addition, each record binds:

- `source_revision`, `tir_hash`, `tir_hash_algorithm`, `tir_schema_version`, and `canonicalization_version`.
- Artifact hashes, dependency hashes, and execution environment hashes.
- Corpus identity, seeds or replay command, duration, and failure count where relevant.
- Whether the artifact is retrievable; an unretrievable artifact is reported as an explicit unavailable state and never as absent or validated.

Evidence IDs are stable and unique within an assurance package revision. A test result with an unresolved or missing hash binding is invalid input.

### Claims and staleness

Claims follow [THEMIS-ASSURANCE-SPEC-001 §7] and §4.1. A claim is immutable once included in a signed package; a correction produces a new package revision. Staleness is one of `fresh`, `stale`, `invalidated`, or `unverified` and is accompanied by `last_validated_at` and, where applicable, `invalidated_by_event_id`.

Invalidation triggers include a source revision change, a TIR hash change, a verifier version or ruleset change, invalidation of an input evidence item, and assumption withdrawal. Invalidation propagates transitively through the acyclic evidence dependency graph; any promotion decision that relied on an invalidated input is revoked. A cyclic evidence graph is rejected as invalid input.

### Evidence IDs and conformance record

Evidence IDs use a stable, readable form: `EV-<VTCODE>-<revision-prefix>-<sequence>`, for example `EV-VT17-abc1234-01`. The revision prefix is the short form of the source revision, so an ID cannot silently survive a revision change. A superseded evidence ID keeps its record and gains a stale or invalidated state rather than being reused or deleted.

The V1 conformance record is the single index used by VGATE-10. For each acceptance criterion it lists the suite result IDs, the evidence IDs, the oracle output location, the gate outcome, the environment hashes, and any declared limitation. A criterion row with a missing, stale, or invalidated evidence ID does not pass.

### Independence and QA reports

The compiler is never the sole authority for claims about its own correctness. The verifier consumes canonical TIR, uses its own declared ruleset and version, and does not accept a compiler assertion as a result ([THEMIS-ASSURANCE-SPEC-001 §10]). A dependency check confirms that the verifier does not depend on compiler internals.

QA reports are produced independently of the implementation author:

- The QA reviewer reruns the required commands at the claimed revision and attaches the command output and evidence IDs.
- The QA reviewer adds at least one check not present in the implementation change that targets an acceptance criterion.
- The QA reviewer records the environment, the revision, and the exact commands.
- A green claim from the implementer is not accepted without an independent rerun.
- QA may add tests but does not modify implementation code; a defect is reported as a finding rather than fixed in place.

## CI gates and version mapping

Each gate has measurable pass and fail conditions. A gate fails closed: missing, stale, invalid, or unresolved evidence fails the gate. Gates run on the same revision identity and record a conformance record as evidence.

| Gate | Subject | Pass condition | Fail condition |
|---|---|---|---|
| VGATE-01 | Specification and plan consistency | Every documentation file is ASCII except declared allowed characters, every link resolves to a file present on the branch, every cited specification ID and section exists, and the supported subset map is complete. | Any broken link, missing reference, unsupported character, or unmapped feature. |
| VGATE-02 | Static conformance and determinism | Positive grammar, type, monomorphization, TIR round-trip, and diagnostics golden suites pass; two runs on identical input yield identical parse trees, diagnostic code sets, canonical TIR bytes, and `tir_hash`; version tags are present. | Any failing suite, any nondeterministic byte or code set, or any missing version tag. |
| VGATE-03 | Negative corpus and static-first enforcement | Every negative fixture in the closed supported subset rejects with the expected diagnostic code; replacing a mandatory static check with a runtime check is rejected; optimizer removal of a required runtime check fails the suite. | Any accepted invalid fixture, any mismatched diagnostic code, or any static check downgraded without rejection. |
| VGATE-04 | Verifier independence, fuzz, and mutation | Dependency check shows no compiler internals in the verifier; bounded decoder and parser fuzz runs complete with zero crashes and zero hangs; malformed and non-canonical TIR are rejected; mutation score is at or above the threshold recorded under D-15 once fixed, and every protected rule has at least one killed mutant. | Any crash, hang, accepted malformed input, dependency violation, or mutation score below the recorded threshold. Until D-15 closes, the gate requires the mutation report metrics but records the threshold as unresolved and does not pass a release. |
| VGATE-05 | Semantic preservation and target conformance | Differential execution agrees across reference evaluator, verified VM, and native ARM64 macOS on the shared corpus; translation validation output is recorded where a validator applies; every critical pass without validation appears in the TCB manifest; target ABI suite passes. | Any semantic disagreement, missing validation record for a covered pass, missing TCB entry, or target suite failure. |
| VGATE-06 | Assurance evidence and fail-closed policy | All eight status fixtures validate with `status_basis`; status-collapse negative test is rejected; the promotion truth table returns block for every blocking condition; stale or unsigned evidence blocks; invalidation propagates transitively and revokes dependent decisions; two builds produce equal package hashes and canonical manifest bytes; TCB and assumption records validate. | Any accepted collapse, any allow on a blocking condition, any stale or unsigned input accepted, any cycle accepted, any build hash mismatch, or any invalid TCB or assumption record. |
| VGATE-07 | Translator, TCTL, and adversarial isolation | All profiles render from canonical TIR facts and assurance evidence without ANS source; claim IDs resolve; all eight statuses round-trip unchanged; TCTL negative corpus is rejected; prompt injection and unauthorized write negatives are rejected; reports are revision-bound and reproducible; semantic and textual diffs are separated. | Any dangling claim ID, altered status, accepted TCTL violation, injection success, unauthorized write, or non-reproducible report. |
| VGATE-08 | Runtime evolution, recovery, and fault injection | Replacement, rollback, reclamation, and state migration tests pass with a live stack frame, callback, thread, and function reference; supervisor process-termination fault injection recovers required durable state and completes cleanup. | Any lost required state, used reclaimed code, failed rollback, or failed recovery after injection. |
| VGATE-09 | Agent toolchain and benchmark | Agent API contract and schema-version tests pass; TIR query, typed patch, and TIR round trip pass; the benchmark reports the full metric set on a fixed corpus with fixed seeds and a recorded baseline. After O-15 closes, every threshold in the decision record is met. | Any API contract failure, missing metric, changed corpus or seed without a new record, or threshold miss once O-15 is fixed. Before O-15 closes, the gate reports metrics but cannot pass AC-12. |
| VGATE-10 | Regression and release conformance record | Every fixed defect has a regression fixture; every declared suite has results or an explicit limitation; all criteria in the traceability matrix have evidence IDs attached to the conformance record; no open blocker finding remains. | Any defect without a regression fixture, any matrix row without evidence, any skipped suite without a declared limitation, or any open blocker finding. |

### Version mapping

Versions follow Semantic Versioning 2.0.0. Inside the `0.y.z` range, the mapping below is the project policy for required gates by version band. The content requirement is cumulative: a later band requires all earlier gates.

| Version band | Milestone | Required gates | Exit condition |
|---|---|---|---|
| 0.0.1 to 0.1.x | Documentation baseline and Stage 0 grammar selection | VGATE-01 | Specification and plan consistency; grammar and punctuation decision record recorded. |
| 0.2.x | Stage A semantic foundation | VGATE-01 to VGATE-03 | Deterministic parse, type check, diagnostics, and TIR round trip for the supported subset. |
| 0.3.x | Stage B safety foundation | VGATE-01 to VGATE-04 | Compile-fail corpus and independent verifier pass; mutation threshold recorded under D-15. |
| 0.4.x | Stage C native compiler | VGATE-01 to VGATE-05 | Differential execution and target suite pass; preservation record or TCB fallback recorded. |
| 0.5.x | Stage D agent toolchain | VGATE-01 to VGATE-05, VGATE-09, VGATE-10 | API contracts pass; benchmark report produced; O-15 thresholds fixed before AC-12 can pass. |
| 0.6.x | Stage E assurance and translation | VGATE-01 to VGATE-07, VGATE-10 | Fail-closed policy truth table and translator isolation pass. |
| 0.7.x | Stage F runtime evolution | VGATE-01 to VGATE-08, VGATE-10 | Replacement, migration, rollback, and fault injection pass. |
| 0.9.x | Release candidate | VGATE-01 to VGATE-10 | Every traceability matrix row has current evidence IDs in the conformance record. |
| 1.0.0 | V1 release | VGATE-01 to VGATE-10 plus all V1 acceptance criteria | Every criterion in the matrix passes with its oracle output attached; all open items that block a criterion are closed by decision records. |

## Agent benchmark plan

The benchmark supports LDS-AC-12 and prepares the decision record for open decision O-15. Until O-15 fixes the metric set, corpus, seeds, baseline, and pass thresholds, the benchmark is report-only and cannot satisfy AC-12.

### Corpus

The corpus is fixed and versioned. It includes four strata:

1. Unit-level tasks that fit one function or module.
2. Repository-level tasks that require cross-module changes and typed patches.
3. A contamination-free contest set with a documented refresh rule and recorded corpus version.
4. Terminal or agentic tasks with multi-step tool use and verification loops.

Each task records its language for prompts (frozen to one language), required features within the supported subset, and expected test oracle. Corpus identity is recorded by hash.

### Experiment arms

Run these arms separately and never merge their results:

- From-scratch generation with no syntax reference.
- Generation with a token-bounded syntax reference generated from the published grammar.
- Grammar-constrained decoding, if enabled by experiment.
- Compiler-diagnostic-only repair.
- Test-feedback and mixed-feedback repair, stratified by task difficulty.

### Metrics

| Metric | Definition | Unit |
|---|---|---|
| First-pass parse rate | Tasks whose first generated program parses without repair | Percentage |
| First-pass verification success | Tasks whose first generated program passes static verification | Percentage |
| Repair iterations | Repair loops until parse and verification success or cap | Count, with cap and distribution |
| Generation tokens | Model input and output tokens for generation and repair | Tokens |
| Context size | Prompt tokens including reference and diagnostics | Tokens |
| End-to-end verified task cost | Tokens plus repair iterations plus verification cost | Composite, reported by component |
| Patch locality | Files and lines changed per successful repair or refactor | Files and lines |
| Regression rate | Changes that break a previously passing oracle test | Percentage |
| Build time and verification cost | Wall time and resource use for compile and verify | Seconds and cost unit |

Every run records model identity and version, tokenizer identity, prompt language, seed, corpus version, baseline, and environment hashes. Thresholds, baseline, and a refresh rule are fixed in the O-15 decision record before AC-12 can pass.

## Tooling and reproducibility

Planned verification tooling lives under `tools/verification/` and `tests/` following the layout in [THEMIS-LANG-LDS-001 §21]:

- A conformance runner executes every suite code from VT-01 to VT-28 on a declared revision and emits a machine-readable results file with evidence IDs.
- An evidence validator checks required fields, reference resolution, graph acyclicity, revision binding, and staleness state.
- A gate evaluator maps results to VGATE-01 to VGATE-10 and fails closed on missing or stale evidence.
- A benchmark runner executes fixed seeds and corpus versions and emits the metric table.
- Fuzz harnesses run under bounded time and resource limits and archive inputs that trigger failures.

Reproducibility requirements:

- Pin tool versions, dependency lock records, and the LLVM toolchain version in build provenance.
- Record environment hashes and exact command lines; one command reproduces one evidence ID.
- Sort outputs deterministically and hash canonical forms; avoid timestamps in compared artifacts.
- Archive failing fuzz inputs and seeds as regression fixtures.
- Run without network access except through pinned dependencies, and record any exception.
- Scripts exit non-zero on any violation so CI can enforce gates without prose parsing.

## Roles, responsibilities, and finding process

| Role | Responsibility |
|---|---|
| Specification owners | Own acceptance criteria, open decisions, and the ruling on normative interpretation. |
| Implementation owner | Produces implementation, positive and negative tests, and claims with evidence; cannot be the sole reviewer of own evidence. |
| Verifier owner | Owns independent verifier scope, ruleset version, and the verification responsibility matrix under [THEMIS-ASSURANCE-SPEC-001 §5.2]. |
| Assurance owner | Owns status model, evidence package, TCB manifest, assumption records, and fail-closed promotion policy. |
| Translation owner | Owns translator profiles, TCTL validator, report schemas, and adversarial tests. |
| Independent QA | Reruns required checks at the claimed revision, adds at least one check not in the implementation change, reviews the change for scope and smallest complete fix, and records a verdict with evidence. |

### Finding process

1. Record the finding with revision identity, environment, commands, observed result, expected result, and an evidence ID or attachment.
2. Classify severity: blocker prevents a gate or acceptance criterion; major is a correctness, security, or evidence-integrity defect; minor is documentation or diagnostics quality.
3. Report every finding in a comment or issue with `file:line` for code findings and the specification section for criteria findings.
4. A blocker finding returns the change for rework with evidence. Findings outside the current scope open a separate tracked issue and cite the source revision.
5. Do not close a finding on a claim alone. Reopen the fix, rerun the check, and attach fresh evidence.
6. Do not relax an acceptance criterion to close a finding; criterion changes require the owning specification process.

## Open items for the project owner

| ID | Item | Why it matters | Recommendation | Owner decision |
|---|---|---|---|---|
| VT-Q-01 | Agent benchmark thresholds and corpus decision record (O-15) | AC-12 cannot pass without fixed metric set, corpus, seeds, baseline, and refresh rule; tokenizer identity and feedback arms change results. | Record thresholds, per-arm reporting, from-scratch and syntax-reference arms, and a refresh rule in one decision record before Stage D exit. | pending owner answer |
| VT-Q-02 | Mutation-score threshold and mutant operator set (D-15) | VGATE-04 is measurable only with a recorded threshold; verifier rules may need a higher threshold than ordinary code. | Set per-profile thresholds, declare operators and equivalent-mutant policy, and gate verifier rules at the higher threshold. | pending owner answer |
| VT-Q-03 | Error-path coverage definition for assurance domain 9 (D-16) | VT-14 needs a countable coverage definition tied to the failure-path rule; otherwise the domain claim is ambiguous. | Define coverage over TIR failure-path records per Result and Option branch and bind it to [THEMIS-LANG-LDS-001 §7.2]. | pending owner answer |
| VT-Q-04 | V1 supported subset closure and verifier obligation split (O-14, D-03) | VT-09, VT-13, VT-17, and VT-18 depend on the closed subset list and on which obligations the verifier re-checks independently. | Close the supported subset feature list and record the verification responsibility matrix before Stage B exit. | pending owner answer |
| VT-Q-05 | Preservation mechanism per critical pass (D-05) | VGATE-05 and the TCB manifest depend on which passes have translation validation or differential checks and which remain in the TCB. | Declare covered passes and TCB fallback entries in the decision record and mirror them in the profile manifest. | pending owner answer |
| VT-Q-06 | Canonical serialization and `tir_hash` binding (D-01) | VT-16 and VGATE-04 determinism checks need a fixed canonicalization version, schema version, and hash algorithm reference. | Fix the canonical encoding and hash input composition; require the version tuple on every evidence and claim record. | pending owner answer |
| VT-Q-07 | Acceptance and approver for this plan (D-27) | The plan defines gates that gate releases; ownership and approval of plan changes are not yet assigned. | Name the approver and a review trigger for this plan, and keep it non-normative under the documentation change process. | pending owner answer |
