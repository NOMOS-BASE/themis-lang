# Themis Lang

Themis Lang is an agent-native programming language. Themis source is Agent-Native Source: first-class, verifiable artifacts that AI agents author, compose and check. The primary author, reader and maintainer of Themis source is an AI agent; human readability of source is not a requirement.

**Status:** early design. The specification set is at version 0.0.68. Stage A, Stage B, Stage C, Stage D, Stage E and Stage F are complete: GATE-03 passed on 30 December 2026, GATE-04 passed on 31 December 2026, GATE-05 passed on 31 December 2026, GATE-06 passed on 1 January 2027, GATE-07 passed on 1 January 2027 and GATE-08 passed on 1 January 2027 with gate records in [`docs/plan/build-plan.md`](docs/plan/build-plan.md), covering the front end (WP-02 to WP-06), the four Stage B work packages (WP-07 to WP-10) and the Stage C work packages (WP-11, WP-12, WP-13 and WP-20) complete with tracked evidence; GATE-05 (Stage C) is `Passed` at revision `6631d406d85d20bd5cc29c9f57ad8aaa8c09caad`; GATE-06 (Stage D) is `Passed` at revision `5007c4661a69cf8cf634c8348be62e4dd982d28c`. The Stage D work packages (WP-14 and WP-15) are complete with tracked evidence: the typed agent interface (`themis-agent` 0.0.1 in `compiler/crates/agent/`, the companion artifact THEMIS-AGENT-001 under `spec/agent/` at version 0.0.1 and the agent API conformance suite in `tests/agent/` with 52 of 52 cases) and the agent benchmark (`themis-bench` 0.0.1 in `compiler/crates/bench/`, the companion artifact THEMIS-BENCH-001 under `spec/benchmark/` at version 0.0.4, the benchmark conformance suite in `tests/bench/` with 23 of 23 cases and the thresholds, corpus `v1` and seeds fixed by the DECIDED record [DR-LDS-O15](docs/decisions/DR-LDS-O15.md)); GATE-06 (Stage D) is `Passed` at revision `5007c4661a69cf8cf634c8348be62e4dd982d28c` (1 January 2027), recorded in [`docs/plan/build-plan.md`](docs/plan/build-plan.md). The Stage E work packages (WP-16, WP-17 and WP-18) are complete with tracked evidence: the evidence package pipeline (`themis-assurance` 0.0.1), the translator report with TCTL checks (`themis-translator` 0.1.0 with the `themis-translate` binary) and the fail-closed promotion policy engine (`themis-policy` 0.0.1). GATE-07 (Stage E) has passed with a gate record at revision `331b82e0b818e0d003d2f41d4966f371493ba215` (1 January 2027), recorded in [`docs/plan/build-plan.md`](docs/plan/build-plan.md); Stage E is complete. The Stage F work package WP-19 (runtime evolution, state migration and external supervisor) is complete with tracked evidence: the runtime evolution engine (`themis-runtime` 0.0.1) in `compiler/crates/runtime/`, the external supervisor (`themis-supervisor` 0.0.1) in `compiler/crates/supervisor/`, the runtime evolution and supervisor companion artifact THEMIS-REVEVO-001 under `spec/runtime/` at version 0.0.2 and the runtime-evolution conformance suite under `tests/runtime-evolution/` (54 of 54 cases). GATE-08 (Stage F) has passed with a gate record at revision `f7deb2f65d6c9d18b8a3f1da0f68a20afccab82f` (1 January 2027), recorded in [`docs/plan/build-plan.md`](docs/plan/build-plan.md); Stage F is complete, and no stage gate after GATE-08 has passed. GATE-09, GATE-10, GATE-11 and GATE-12 (V1 acceptance) are recorded `Not passed` at revision `2adf07d36163a2e7ace1c3c5ac20c20a418bd817` (1 January 2027) in [`docs/plan/build-plan.md`](docs/plan/build-plan.md) with their reasons (GATE-09 passes 14 of 14 criteria but is blocked by the cumulative prerequisite GATE-02; GATE-10 criterion 1 partial; GATE-11 item 11 failing and items 2 and 4 partial; GATE-12 item 8 partial), so no V1 release is reached. The compiler crates under `compiler/crates/` implement the Stage A front end, the Stage B checks, the Stage C backend, VM, preservation and packaging tools, the Stage E evidence, translator and policy tools and the Stage F runtime evolution engine and external supervisor: lexer; parser for the grammar v1.1 syntax; type checker with ownership, borrowing, region, scope, effect, capability and error-model checks; TIR round trip; diagnostics; the independent verifier `themis-verify` (`tir-verify` 0.1.0, ruleset `themis-verify.obligations.v2` 0.1.0) with machine-readable claims and evidence, a bounded decoder and its fuzz report in [`docs/design/verifier-fuzz-report.md`](docs/design/verifier-fuzz-report.md) and release record in [`docs/design/verifier-release-record.md`](docs/design/verifier-release-record.md); the native ARM64 path via LLVM (`themis-llvm` 0.0.1 with the `themis-llc` projection and `themis-build` driver, DWARF 5 and ECMA-426 source maps from one TIR span table, pinned-toolchain provenance); the bytecode container, load-time validator, VM interpreter and reference TIR evaluator (`themis-bytecode` 0.0.1, `themis-vm` 0.0.1); the TIR optimizer and preservation harness (`themis-tir-opt` 0.1.0, critical pass `tir-opt`); and the package tooling (`themis-pkg` 0.1.0, manifest, deterministic MVS lock, content-addressed store, provenance and reproducible builds). The Stage D implementation lives in `compiler/crates/`: `themis-agent` 0.0.1 with the `themis-agent` binary for the typed agent interface (request and response envelope, the seventeen closed operations, typed patches, TIR canonicalization, semantic diff and the authority rules) and `themis-bench` 0.0.1 with the `themis-bench` binary for the agent benchmark harness (the four corpus strata, the sealed corpus and fixed seed manifests, the eight-metric set, the two deterministic arms and the report template with the fixed thresholds of [DR-LDS-O15](docs/decisions/DR-LDS-O15.md)). GATE-06 (Stage D) is `Passed` at revision `5007c4661a69cf8cf634c8348be62e4dd982d28c` (1 January 2027), recorded in [`docs/plan/build-plan.md`](docs/plan/build-plan.md). The Stage E implementation lives in `compiler/crates/`: `themis-assurance` 0.0.1 for evidence package validation, effective-status propagation, staleness and the JCS package hash; `themis-translator` 0.1.0 with the `themis-translate` binary for report generation and validation, TCTL checks and review records; and `themis-policy` 0.0.1 with the `themis-policy` binary for the fail-closed promotion engine. The Stage F implementation lives in `compiler/crates/`: `themis-runtime` 0.0.1 for the runtime evolution engine (reloadable unit manifests and generation identities, the reachability registry with the six handle categories and the unload prohibition, state migration contracts, runtime evidence `themis.runtime_evidence.v1` and the `themis-runtime-demo` binary) and `themis-supervisor` 0.0.1 for the external supervisor (health-check protocol, bounded restart policy, retained rollback archives and durable state recovery, with the `themis-supervisor` binary and the `themis-supervisor-stub` worker). The V1 grammar artifact is at version 0.0.38 under `spec/grammar/` (grammar v1.1 part 2: 111 keywords, 13 punctuation tokens, 41 syntax diagnostic templates). The TIR schema companion artifact is at version 0.0.8 under `spec/tir/` (schema version 0.0.8, canonical form version 0.0.8, Stage B constructs of grammar v1.1 plus the Result/Option switch patterns, failure-branch path ids, per-function coverage triple and low_level marker introduced in v0.0.7 (31 December 2026), the nine primitive instruction kinds for the predeclared Text, Bytes and Int bitwise functions and the recursion_budget metadata record of v0.0.8, 49 positive and 32 negative fixtures re-baselined under the 0.0.8 version tuple and verified by `scripts/tir_ref.py verify-dir`), and the tracked TIR round-trip suite under `tests/tir/` records its run at schema 0.0.8. The Apple ARM64 ABI profile and execution model companion artifact is at version 0.4.1 under `spec/abi/` (ABI profile version 0.0.1: AAPCS64 Apple ARM64 profile with the Apple divergence rows, 22-kind type-to-ABI mapping, entry point `_themis_main` and host boundary with the startup step `_themis_rt_process_init` and the closed host runtime symbol set of forty-seven symbols including the eleven WP-24 network-layer symbols of `std.net.socket`, `std.net.tls` and `std.net.dns` with the packed `_themis_rt_net_bind` return `(bound_port << 32) | handle`, the V1 TLS policy-only boundary of `_themis_rt_tls_handshake` and the bounded DNS address count of `_themis_rt_net_resolve`, the `entry_grants` record `{capability_symbol_id, boundary, class, audit}` and the text argument convention `(ptr, len)`, trap and undefined-behaviour boundary, one TIR source-span table feeding DWARF 5 and the ECMA-426 source map, pinned toolchain provenance, module metadata and the assembly conformance suite `CMP-ABI-01`), with its record schema in `spec/abi/themis-abi-arm64.schema.json`. The preservation contract and TCB manifest companion artifact is at version 0.0.3 under `spec/preservation/` (critical pass inventory P-01 to P-18 with the designated critical TIR-to-TIR pass `tir-opt`, per-pass preservation contract, differential compiler fuzzing contract, defined-behaviour TIR subset `DB-0.1`, per-profile TCB manifests for development, staging and production with base members, assumption records and manifest content hash rule), with its record schema in `spec/preservation/themis-preservation-and-tcb.schema.json` and three seed manifests. The package manifest, lock record, content-addressed store, build provenance and reproducible build companion artifact is at version 0.0.1 under `spec/packaging/` (on-disk manifest `themis.manifest.json` and committed lock `themis.lock.json`, deterministic MVS resolver with recorded identity and tie-break, yank rules, content-addressed immutable store, SLSA-style provenance with the pinned toolchain, reproducibility rule and report records), with its record schema in `spec/packaging/themis-package-manifest.schema.json`, seed records and `spec/packaging/check-package.py`. The evidence package companion artifact is at version 0.0.1 under `spec/evidence/` (THEMIS-EVIDENCE-001, record schema version 1.0: claim, evidence, assumption and package record schemas, the eight assurance statuses with `status_basis`, the D-14 applicability binding, the D-15 mutation record, revision binding and staleness, the acyclic dependency graph with transitive invalidation and effective-status propagation, and the JCS package hash rule), with its record schema in `spec/evidence/themis-evidence-package.schema.json`, seed package and check tool. The translator report and review record companion artifact is at version 0.0.1 under `spec/translation/` (THEMIS-REPORT-001, record schema version 1.0: translator report record `themis.translation_report.v1`, review comment record `themis.review_comment.v1` and review decision record `themis.review_decision.v1`, the closed TCTL rule ID set, the closed review workflow transition enum, the semantic diff partition, validation rules `TRP-VR-01` to `TRP-VR-20` and conformance IDs `TRP-01` to `TRP-16`), with its record schema in `spec/translation/themis-report.schema.json`. The promotion policy and decision record companion artifact is at version 0.0.1 under `spec/policy/` (THEMIS-POLICY-001, record schema version 1.0: the policy record `themis.promotion_policy.v1` with the closed profile enum and the closed requirement enum of seventeen values, the default V1 rule set closed at twenty-two `rule_id` values with the floor table and weakening rejection, the evaluation input `themis.policy_evaluation_input.v1` with the translator report rejection rule `POL-TRANSLATOR-NOT-EVIDENCE`, the fail-closed decision rule, the decision record `themis.promotion_decision_record.v1`, the append-only audit storage convention, the truth table, validation rules `POL-VR-01` to `POL-VR-24` and conformance IDs `POL-01` to `POL-13` and `PDS-01` to `PDS-14`), with its record schema in `spec/policy/themis-promotion-policy.schema.json`, fixtures under `spec/policy/fixtures/` and check tool `spec/policy/check-policy.py`. The agent interface companion artifact is at version 0.0.1 under `spec/agent/` (THEMIS-AGENT-001, envelope schema version 1.0: request and response envelope `themis.agent_request.v1` and `themis.agent_response.v1` with `schema_version` `1.0` and verbatim `request_id` echo, a closed operation enum of seventeen operations covering every required operation of Architecture §5.1 with closed per-operation parameters and result shapes, a closed error code enum of nine `AGENT-ERR-*` codes, the agent authority rules and negative list `N-01` to `N-07` of the Architecture §5.10 matrix, the typed patch contract, the structured TIR canonicalization contract, the separate semantic and textual diff sections, deterministic responses and the two bridge operations), with its envelope schema in `spec/agent/themis-agent-api.schema.json`, ten fixture records under `spec/agent/fixtures/` and check tool `spec/agent/check-agent-api.py`. The agent benchmark companion artifact is at version 0.0.4 under `spec/benchmark/` (THEMIS-BENCH-001, record schema version 1.0: the four closed corpus strata `unit_level`, `repository_level`, `contamination_free_contest` and `terminal_agentic`; the task record `themis.benchmark_task.v1` with `expected_checks` mapped to the oracle operations of the agent interface; the sealed corpus manifest `themis.benchmark_corpus.v1` at `corpus_version` `0.0.1`; the fixed seed manifest `themis.benchmark_seed_manifest.v1` with seeds `101`, `202`, `303`, derivation `task-seed-v1` and PRNG `xorshift32-v1`; the eight-metric set with formulas, oracles and determinism classes; the two deterministic arms `syntax_reference_arm` and `cold_start_arm`; the report template `themis.benchmark_report.v1` with the fixed thresholds shape (eight evaluated rows `{metric, operator, threshold, value, outcome}` from the table of [DR-LDS-O15](docs/decisions/DR-LDS-O15.md), the candidate-arm evaluation rule with `cold_start_arm` for report schema version 1.0, `ac12_outcome` derived from the row outcomes, and the report seed rule of one run seed; on the recorded seed-1 baseline of revision 1 the candidate proxy arm meets 8 of 8 rows, so the recorded AC-12 outcome is `pass`, and the GATE-06 gate verdict is recorded by the gate process); validation rules `BR-VR-01` to `BR-VR-20`), with its record schema in `spec/benchmark/themis-benchmark.schema.json`, seven fixture records under `spec/benchmark/fixtures/` and check tool `spec/benchmark/check-benchmark.py`. The VM bytecode format companion artifact is at version 0.0.1 under `spec/bytecode/` (THEMIS-BYTECODE-001, format version 0.0.1, schema version 0.0.1: container and section framing, the closed v0.0.1 instruction set of `i64`, `bool` and `unit` with `const`, `let`, `binop`, `call`, `return` and `cond_br`, load-time validator rules and obligation facts), with its record schema in `spec/bytecode/themis-bytecode.schema.json` and fixtures under `spec/bytecode/fixtures/`. Parts 1, 2, 3 and 4 of the standard library companion artifact are at version 0.0.5 under `spec/stdlib/` (THEMIS-STDLIB-001: part 1 the six foundation clusters of WP-22 -- Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection -- part 2 the three system-layer clusters of WP-23 -- Filesystem, Process and OS, Crypto -- part 3 the three network-layer clusters of WP-24 -- Network transport, Network protocols, HTTP framework -- and part 4 the Agent SDK cluster of WP-25 -- Agent SDK -- with explicit capability and effect requirements under DR-LDS-O13, the cryptographic digest and keyed message authentication algorithm suite of `std.crypto.digest` fixed to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) by DR-LDS-D31, twenty-seven modules in total, closed error-code tables `STD-E-COR-01` to `STD-E-AGT-11`, the seven network API MUST items of Language Design §11 each with a fixture row, the three Agent SDK components of Language Design §11 each with a fixture row, and conformance IDs `STD-COR-01` to `STD-TST-03`, `STD-FS-01` to `STD-CRY-03`, `STD-NET-01` to `STD-HTT-05` and `STD-AGT-01` to `STD-AGT-06`). The diagnostics schema is at version 1.2 and the code registry at version 0.0.5 (121 codes across 13 categories) under `spec/diagnostics/`, with schema `1.2` emitters in `compiler/crates/diag/` and the lossless LSP 3.17 and SARIF 2.1.0 adapters in `compiler/crates/diag-adapt/`. The conformance suites under `tests/` record their runs at this release set: grammar 5 suites, type 100 fixtures, TIR 46 fixtures, diagnostics 131 cases, ownership 60 cases, effects 26 cases, errors 37 cases, native 98 cases (all pass), preservation 21 cases (all pass), packages 41 cases (all pass), agent 52 cases (all pass), bench 23 cases (all pass), assurance 28 cases (all pass), translator 49 cases (all pass), policy 33 cases (all pass) and runtime-evolution 54 cases (all pass). The native path targets macOS Apple Silicon ARM64, and the native and VM paths cover the defined-behaviour TIR subset `DB-0.1`; the Stage F runtime evolution (hot-load, hot-reload and hot-swap) runs on the L4 bytecode tier in `themis-runtime` 0.0.1, and L0 to L3 `aot_native` units are outside the Stage F loader and rejected with `REVO-ERR-TIER`.

Start with the [Documentation Index](spec/documentation-index.md). It is the entry point to the specification set: document inventory, specification relationships and the consolidated decision register.

## Specification set

The normative specification set consists of the six documents below. All six are at version 0.0.68.

| Document | Version | Path |
|---|---|---|
| Themis Language Design Specification | 0.0.68 | [`spec/language/themis-language-design-spec.md`](spec/language/themis-language-design-spec.md) |
| Themis Language and AI-Native Systems Architecture | 0.0.68 | [`spec/architecture/themis-architecture-spec.md`](spec/architecture/themis-architecture-spec.md) |
| Themis Assurance Specification | 0.0.68 | [`spec/assurance/themis-assurance-spec.md`](spec/assurance/themis-assurance-spec.md) |
| Themis Translation Specification | 0.0.68 | [`spec/translation/themis-translation-spec.md`](spec/translation/themis-translation-spec.md) |
| Themis Lang Documentation Index | 0.0.68 | [`spec/documentation-index.md`](spec/documentation-index.md) |
| Themis Versioning Policy | 0.0.68 | [`spec/compatibility/versioning-policy.md`](spec/compatibility/versioning-policy.md) |

Read the Documentation Index first. It records which document is authoritative for each domain and which decisions are DECIDED or OPEN; at this release all 79 register rows are DECIDED and 0 are OPEN, with O-15 closed by record [DR-LDS-O15](docs/decisions/DR-LDS-O15.md).

## Supporting documentation

The documents below are non-normative. They provide guidance, roadmap, design input, or machine-readable support data. They do not define requirements; where a supporting document conflicts with a normative specification, the owning specification governs.

| Document | Kind | Path |
|---|---|---|
| Documentation style standard | Guidance | [`docs/documentation-style.md`](docs/documentation-style.md) |
| Repository organization and workflow | Guidance | [`docs/repo-organization.md`](docs/repo-organization.md) |
| Landing page | Marketing | [`docs/landing.md`](docs/landing.md) |
| Feature roadmap | Roadmap | [`docs/feature-roadmap.md`](docs/feature-roadmap.md) |
| Technical roadmap | Roadmap | [`docs/technical-roadmap.md`](docs/technical-roadmap.md) |
| Build plan | Roadmap | [`docs/plan/build-plan.md`](docs/plan/build-plan.md) |
| Verification and test plan | Roadmap | [`docs/plan/verification-and-test-plan.md`](docs/plan/verification-and-test-plan.md) |
| Grammar experiment plan | Roadmap | [`docs/plan/grammar-experiment-plan.md`](docs/plan/grammar-experiment-plan.md) |
| Open decisions plan | Roadmap | [`docs/plan/open-decisions.md`](docs/plan/open-decisions.md) |
| Risk register | Roadmap | [`docs/plan/risk-register.md`](docs/plan/risk-register.md) |
| TIR schema design draft | Design input | [`docs/design/tir-schema-draft.md`](docs/design/tir-schema-draft.md) |
| Claim and evidence schema design draft | Design input | [`docs/design/claim-evidence-schema-draft.md`](docs/design/claim-evidence-schema-draft.md) |
| Independent TIR verifier release record | Design input | [`docs/design/verifier-release-record.md`](docs/design/verifier-release-record.md) |
| Independent TIR verifier fuzz report | Design input | [`docs/design/verifier-fuzz-report.md`](docs/design/verifier-fuzz-report.md) |
| TCB manifests and preservation reports | Design input | [`docs/design/tcb-manifest.development.json`](docs/design/tcb-manifest.development.json), [`docs/design/tcb-manifest.staging.json`](docs/design/tcb-manifest.staging.json), [`docs/design/tcb-manifest.production.json`](docs/design/tcb-manifest.production.json), [`docs/design/preservation-report-tir-opt-contract.json`](docs/design/preservation-report-tir-opt-contract.json), [`docs/design/preservation-report-tir-opt-corpus.json`](docs/design/preservation-report-tir-opt-corpus.json), [`docs/design/preservation-report-tir-opt-fuzz-2000-s1.json`](docs/design/preservation-report-tir-opt-fuzz-2000-s1.json) |
| Package tooling report | Design input | [`docs/design/package-reproducibility-report.md`](docs/design/package-reproducibility-report.md) |
| Language design brief | Design input | [`docs/design/language-design-brief.md`](docs/design/language-design-brief.md) |
| TCTL terminology registry | Machine-readable artifact | [`spec/tctl/terminology-registry.json`](spec/tctl/terminology-registry.json) |
| Diagnostics schema and code registry | Machine-readable artifact | [`spec/diagnostics/themis-diagnostics-registry.md`](spec/diagnostics/themis-diagnostics-registry.md) |
| TIR schema companion artifact | Machine-readable artifact | [`spec/tir/themis-tir-schema.md`](spec/tir/themis-tir-schema.md) |
| VM bytecode format companion artifact | Normative companion artifact | [`spec/bytecode/themis-bytecode.md`](spec/bytecode/themis-bytecode.md) |
| Standard library companion artifact | Normative companion artifact | [`spec/stdlib/themis-stdlib.md`](spec/stdlib/themis-stdlib.md) |
| Apple ARM64 ABI profile and execution model companion artifact | Normative companion artifact | [`spec/abi/themis-abi-arm64.md`](spec/abi/themis-abi-arm64.md) |
| Package manifest, lock record, build provenance and reproducible build companion artifact | Normative companion artifact | [`spec/packaging/themis-package-manifest.md`](spec/packaging/themis-package-manifest.md) |
| Preservation contract and TCB manifest companion artifact | Normative companion artifact | [`spec/preservation/themis-preservation-and-tcb.md`](spec/preservation/themis-preservation-and-tcb.md) |
| Evidence package companion artifact | Normative companion artifact | [`spec/evidence/themis-evidence-package.md`](spec/evidence/themis-evidence-package.md) |
| Translator report and review records companion artifact | Normative companion artifact | [`spec/translation/themis-report.md`](spec/translation/themis-report.md) |
| Runtime evolution and supervisor companion artifact | Normative companion artifact | [`spec/runtime/themis-runtime-evolution.md`](spec/runtime/themis-runtime-evolution.md) |
| Promotion policy and decision record companion artifact | Normative companion artifact | [`spec/policy/themis-promotion-policy.md`](spec/policy/themis-promotion-policy.md) |
| Agent interface companion artifact | Normative companion artifact | [`spec/agent/themis-agent-api.md`](spec/agent/themis-agent-api.md) |
| Agent benchmark companion artifact | Normative companion artifact | [`spec/benchmark/themis-benchmark.md`](spec/benchmark/themis-benchmark.md) |
| Grammar conformance suites | Conformance suite | [`tests/grammar/RESULTS.md`](tests/grammar/RESULTS.md) |
| Type conformance suites | Conformance suite | [`tests/type/RESULTS.md`](tests/type/RESULTS.md) |
| TIR conformance suites | Conformance suite | [`tests/tir/RESULTS.md`](tests/tir/RESULTS.md) |
| Diagnostics conformance suites | Conformance suite | [`tests/diagnostics/RESULTS.md`](tests/diagnostics/RESULTS.md) |
| Ownership conformance suites | Conformance suite | [`tests/ownership/RESULTS.md`](tests/ownership/RESULTS.md) |
| Effects conformance suites | Conformance suite | [`tests/effects/RESULTS.md`](tests/effects/RESULTS.md) |
| Error-model conformance suites | Conformance suite | [`tests/errors/RESULTS.md`](tests/errors/RESULTS.md) |
| Native conformance suites | Conformance suite | [`tests/native/RESULTS.md`](tests/native/RESULTS.md) |
| Preservation and TCB conformance suites | Conformance suite | [`tests/preservation/RESULTS.md`](tests/preservation/RESULTS.md) |
| Package conformance suites | Conformance suite | [`tests/packages/RESULTS.md`](tests/packages/RESULTS.md) |
| Agent API conformance suites | Conformance suite | [`tests/agent/RESULTS.md`](tests/agent/RESULTS.md) |
| Agent benchmark conformance suites | Conformance suite | [`tests/bench/RESULTS.md`](tests/bench/RESULTS.md) |
| Assurance conformance suites | Conformance suite | [`tests/assurance/RESULTS.md`](tests/assurance/RESULTS.md) |
| Translator report and TCTL conformance suites | Conformance suite | [`tests/translator/RESULTS.md`](tests/translator/RESULTS.md) |
| Promotion policy conformance suites | Conformance suite | [`tests/policy/RESULTS.md`](tests/policy/RESULTS.md) |
| Runtime-evolution and supervisor conformance suites | Conformance suite | [`tests/runtime-evolution/RESULTS.md`](tests/runtime-evolution/RESULTS.md) |
| Diagnostics emitters and lossless LSP/SARIF adapters | Compiler crate | `compiler/crates/diag/`, `compiler/crates/diag-adapt/` |
| Native, VM, optimizer and package compiler crates | Compiler crate | `compiler/crates/llvm/`, `compiler/crates/bytecode/`, `compiler/crates/vm/`, `compiler/crates/tir-opt/`, `compiler/crates/pkg/` |
| Agent interface, benchmark, evidence, translator and policy compiler crates | Compiler crate | `compiler/crates/agent/`, `compiler/crates/bench/`, `compiler/crates/assurance/`, `compiler/crates/translator/`, `compiler/crates/policy/` |
| Runtime evolution and supervisor compiler crates | Compiler crate | `compiler/crates/runtime/`, `compiler/crates/supervisor/` |

## Project documents

| Document | Purpose |
|---|---|
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to propose and submit changes |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Community standards and enforcement |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability |
| [GOVERNANCE.md](GOVERNANCE.md) | Roles, decision process and versioning policy |
| [CHANGELOG.md](CHANGELOG.md) | Notable changes in each release |
| [LICENSE](LICENSE) | Apache License 2.0 |
| [NOTICE](NOTICE) | Copyright, attribution and trademark notice |

## Ecosystem policies

The ecosystem-level policies of Themis are separate from the normative specification set. The index of the policies is [policy/README.md](policy/README.md).

| Policy | Path |
|---|---|
| IP ownership policy | [`policy/THEMIS-IP-OWNERSHIP-POLICY.md`](policy/THEMIS-IP-OWNERSHIP-POLICY.md) |
| Licensing policy | [`policy/THEMIS-LICENSING-POLICY.md`](policy/THEMIS-LICENSING-POLICY.md) |
| Exclusive publishing policy | [`policy/THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md`](policy/THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md) |
| Trademark policy | [`policy/THEMIS-TRADEMARK-POLICY.md`](policy/THEMIS-TRADEMARK-POLICY.md) |
| Contribution policy | [`policy/THEMIS-CONTRIBUTION-POLICY.md`](policy/THEMIS-CONTRIBUTION-POLICY.md) |
| Governance policy | [`policy/THEMIS-GOVERNANCE-POLICY.md`](policy/THEMIS-GOVERNANCE-POLICY.md) |

## Repository layout

- `spec/language/` — Language Design Specification.
- `spec/architecture/` — Architecture Specification.
- `spec/assurance/` — Assurance Specification.
- `spec/translation/` — Translation Specification.
- `spec/compatibility/` — Versioning Policy.
- `spec/tctl/` — TCTL terminology registry.
- `spec/grammar/` — V1 grammar artifact and grammar conformance files.
- `spec/diagnostics/` — diagnostics schema and code registry.
- `spec/tir/` — TIR schema companion artifact.
- `spec/bytecode/` — VM bytecode format companion artifact (THEMIS-BYTECODE-001) and its fixtures.
- `spec/stdlib/` — standard library companion artifact (THEMIS-STDLIB-001, version 0.0.5, parts 1, 2, 3 and 4: six foundation clusters of WP-22, three system-layer clusters of WP-23, three network-layer clusters of WP-24 and the Agent SDK cluster of WP-25).
- `spec/abi/` — Apple ARM64 ABI profile and execution model companion artifact (THEMIS-ABI-001, version 0.4.1) and its record schema.
- `spec/packaging/` — package manifest, lock record, build provenance and reproducible build companion artifact (THEMIS-PKG-001, version 0.0.1), its record schema, seed package, seed evidence and check tool.
- `spec/evidence/` — evidence package companion artifact (THEMIS-EVIDENCE-001, version 0.0.1), its record schema, seed package and check tool.
- `spec/translation/themis-report.md` — translator report and review record companion artifact (THEMIS-REPORT-001, version 0.0.1), its record schema and the TCTL rule IDs, semantic diff and review workflow records.
- `spec/preservation/` — preservation contract and TCB manifest companion artifact (THEMIS-PRES-001, version 0.0.3), its record schema, three profile TCB manifests and check tool.
- `spec/runtime/` — runtime evolution and supervisor companion artifact (THEMIS-REVEVO-001, version 0.0.2): reloadable units and generations, reachability registry, state migration contract, external supervisor contract, the D-13 `LOAD` fixtures, runtime evidence, the closed stable error-code table over every code returned by the `themis-runtime` and `themis-supervisor` crates, the `LOAD-05` layout change-detection basis and explicit limitation, record schema and example records.
- `spec/policy/` — promotion policy and decision record companion artifact (THEMIS-POLICY-001, version 0.0.1): policy record, evaluation input, default V1 rule set, decision record, audit storage convention, record schema, fixtures and check tool.
- `spec/benchmark/` — agent benchmark companion artifact (THEMIS-BENCH-001, version 0.0.4, record schema version 1.0): the four corpus strata, the sealed corpus and fixed seed manifests, the eight-metric set, the two deterministic arms, the report template with the fixed thresholds of DR-LDS-O15, record schema, fixtures and check tool.
- `spec/agent/` — agent interface companion artifact (THEMIS-AGENT-001, version 0.0.1, envelope schema version 1.0): request and response envelope, seventeen closed operations covering Architecture §5.1, nine `AGENT-ERR-*` codes, authority rules and negative list, typed patch contract, TIR canonicalization contract, semantic and textual diff, envelope schema, fixtures and check tool.
- `spec/documentation-index.md` — Documentation Index.
- `NOTICE` — copyright, attribution and trademark notice.
- `policy/` — ecosystem policies (IP ownership, licensing, exclusive publishing, trademark, contribution, governance).
- `docs/` — non-normative guidance, the landing page, the feature and technical roadmaps, plans and design drafts.
- `compiler/crates/` — compiler crates: lexer, parser, type checker, diagnostics (`diag`, `diag-adapt`), TIR (`tir`, `tir-check`, `tir-lower`), the independent verifier (`verify`), the native LLVM backend and build driver (`llvm`), bytecode and VM (`bytecode`, `vm`), the TIR optimizer and preservation harness (`tir-opt`), packaging (`pkg`), the evidence engine (`assurance`), the translator (`translator`), the promotion policy engine (`policy`), the agent interface (`agent`), the agent benchmark (`bench`), the runtime evolution engine (`runtime`) and the external supervisor (`supervisor`).
- `tests/grammar/` — grammar conformance suites and their recorded results.
- `tests/type/` — type conformance suites and their recorded results.
- `tests/tir/` — TIR conformance suites and their recorded results.
- `tests/diagnostics/` — diagnostics conformance suite, golden snapshots keyed by stable code and their recorded results.
- `tests/ownership/` — ownership, borrowing, region and concurrency conformance suite and its recorded results.
- `tests/effects/` — effects and capability conformance suite and its recorded results.
- `tests/errors/` — error-model conformance suite and its recorded results.
- `tests/native/` — native ARM64, ABI suite, debug/source-map, provenance, bytecode and VM differential conformance suite and its recorded results.
- `tests/preservation/` — preservation and TCB manifest conformance suite and its recorded results.
- `tests/packages/` — package manifest, lock record, content store, provenance and reproducibility conformance suite and its recorded results.
- `tests/agent/` — agent API conformance suite and its recorded results.
- `tests/bench/` — agent benchmark conformance suite and its recorded results.
- `tests/assurance/` — evidence package assurance conformance suite and its recorded results.
- `tests/translator/` — translator report, TCTL and review workflow conformance suite and its recorded results.
- `tests/policy/` — fail-closed promotion policy conformance suite and its recorded results.
- `tests/runtime-evolution/` — runtime evolution and external supervisor conformance suite (the D-13 `LOAD-01` to `LOAD-05`, `MIG-01` and `SUP-01` fixtures, the reachability registry and unload gate, quiesce levels, state migration contracts, runtime evidence and supervisor fault injection) and its recorded results.
- `scripts/check-docs.py` — documentation consistency checker.
- `scripts/check-dco.py` — DCO 1.1 sign-off checker.

The repository layout proposal in the Language Design Specification §21 lists directories for components that do not exist yet; this repository currently contains the specification set, supporting documentation, the ecosystem policies, the repository checks, the Stage A, Stage B, Stage C, Stage D, Stage E and Stage F compiler crates and conformance suites. The native path targets macOS Apple Silicon ARM64, and the native and VM paths cover the defined-behaviour TIR subset `DB-0.1`; the Stage F runtime evolution (hot-load, hot-reload and hot-swap) runs on the L4 bytecode tier in `themis-runtime` 0.0.1, and L0 to L3 `aot_native` units are outside the Stage F loader and rejected with `REVO-ERR-TIER`.

## Checks

Run the documentation consistency check from the repository root:

```
python3 scripts/check-docs.py
```

The `docs-check` workflow runs the same check on every push and pull request. The `dco` workflow runs `python3 scripts/check-dco.py` on every pull request to check the `Signed-off-by` trailer of each commit.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a change. All participants are expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Community

The rendered specification set is published at the Themis Lang website: https://nomos-base.github.io/themis-lang/

- Discussions: https://github.com/NOMOS-BASE/themis-lang/discussions — use the Q&A category for questions, Ideas for proposals, and Announcements for maintainer news.
- Issues: https://github.com/NOMOS-BASE/themis-lang/issues/new/choose — choose the issue template that matches your report.
- Security advisories: https://github.com/NOMOS-BASE/themis-lang/security/advisories/new — report a vulnerability privately. See [SECURITY.md](SECURITY.md).

## License

Themis Lang is licensed under the Apache License 2.0 (SPDX: `Apache-2.0`). See [LICENSE](LICENSE).
