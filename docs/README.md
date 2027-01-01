# Themis Lang documentation hub

**Release set:** 0.1.0
**Updated:** 1 January 2027

This page is the single index of the documentation in this repository. It lists every tracked document in one place, grouped by the question it answers, with the intended audience and the nature of the document. The normative authority map is the [Documentation Index](../spec/documentation-index.md) (THEMIS-INDEX-001); where this hub and the Index differ, the Index governs.

> **V1.1/V1.2 closure in progress.** The 0.1.0 release set and the V1 gate records (GATE-01 to GATE-13 `Passed`) are history. Branch `v1.1-closure` carries WP-26 to WP-35 for the plan-level gates GATE-14 (V1.1) and GATE-15 (V1.2); neither gate has a gate record yet and several suites are still being re-run. The current working tree is not a released state and keeps the 0.1.0 release-set headers until the release manager cuts the next release sets. See the [technical roadmap](technical-roadmap.md) for the closure work-package status.

Nature values used in the tables:

| Nature | Meaning |
|---|---|
| Normative | Defines requirements or authority. Where any other document conflicts with it, the normative document governs. |
| Normative companion artifact | Companion artifact owned by a normative specification; carries its own version. |
| Guidance | Non-normative explanation, tutorial or tool reference. |
| Roadmap | Non-normative status of capabilities, stages, work packages and gates. |
| Plan | Non-normative delivery, verification, experiment, decision or risk plan. |
| Design record | Non-normative design draft, report or machine-readable record that evidences a gate. |
| Decision | Decision record that evidences a status change in the Index §3 decision register. |
| Machine-readable | JSON schema, registry or record read by a tool. |

## Start here

Read in this order when you are new to the repository:

1. [Getting started](getting-started.md) and the [examples](../examples/README.md) — build the compiler, produce a native macOS ARM64 executable and run the four example programs.
2. [Tool and command reference](manual.md) — every release binary, its usage, flags, input, output and exit status, plus workflow recipes.
3. [Landing page](landing.md) — what works in V1, what the V1.1/V1.2 closure has and has not yet verified, how it is proven, the roadmap and the honest status.
4. [Documentation Index](../spec/documentation-index.md) (THEMIS-INDEX-001) — document inventory, authority map and the consolidated decision register.

## Understand the language

The normative specification set consists of six documents. All six are at release-set version 0.1.0.

| Document | Audience | Nature | Path |
|---|---|---|---|
| Themis Language Design Specification (THEMIS-LANG-LDS-001) | Language users, implementers, auditors | Normative | [`spec/language/themis-language-design-spec.md`](../spec/language/themis-language-design-spec.md) |
| Themis Language and AI-Native Systems Architecture (THEMIS-ARCH-LANG-001) | Implementers, auditors | Normative | [`spec/architecture/themis-architecture-spec.md`](../spec/architecture/themis-architecture-spec.md) |
| Themis Assurance Specification (THEMIS-ASSURANCE-SPEC-001) | Assurance reviewers, auditors | Normative | [`spec/assurance/themis-assurance-spec.md`](../spec/assurance/themis-assurance-spec.md) |
| Themis Translation Specification (THEMIS-TRANSLATION-SPEC-001) | Translators, reviewers | Normative | [`spec/translation/themis-translation-spec.md`](../spec/translation/themis-translation-spec.md) |
| Themis Lang Documentation Index (THEMIS-INDEX-001) | Everyone | Normative | [`spec/documentation-index.md`](../spec/documentation-index.md) |
| Themis Versioning Policy (THEMIS-VERSION-001) | Maintainers, release managers | Normative | [`spec/compatibility/versioning-policy.md`](../spec/compatibility/versioning-policy.md) |

Normative companion artifacts, owned by the specification set:

| Document | Audience | Nature | Path |
|---|---|---|---|
| V1 grammar artifact (grammar v1.2, version 0.0.39, 112 keywords) | Implementers, parser authors | Normative companion artifact | [`spec/grammar/themis-grammar-v1.md`](../spec/grammar/themis-grammar-v1.md) |
| Apple ARM64 ABI profile and execution model (THEMIS-ABI-001, version 0.5.0, 58 host runtime symbols) | Backend implementers | Normative companion artifact | [`spec/abi/themis-abi-arm64.md`](../spec/abi/themis-abi-arm64.md) |
| VM bytecode format (THEMIS-BYTECODE-001, version 0.0.1) | VM and tooling implementers | Normative companion artifact | [`spec/bytecode/themis-bytecode.md`](../spec/bytecode/themis-bytecode.md) |
| Diagnostic schema and code registry (schema 1.2, registry 0.0.6, 122 codes) | Tool authors, agent integrators | Machine-readable | [`spec/diagnostics/themis-diagnostics-registry.md`](../spec/diagnostics/themis-diagnostics-registry.md) |
| Evidence package (THEMIS-EVIDENCE-001, version 0.0.1) | Assurance reviewers | Normative companion artifact | [`spec/evidence/themis-evidence-package.md`](../spec/evidence/themis-evidence-package.md) |
| Package manifest, lock record, provenance and reproducible build (THEMIS-PKG-001, version 0.0.1) | Package tool users | Normative companion artifact | [`spec/packaging/themis-package-manifest.md`](../spec/packaging/themis-package-manifest.md) |
| Promotion policy and decision record (THEMIS-POLICY-001, version 0.0.3) | Policy reviewers, auditors | Normative companion artifact | [`spec/policy/themis-promotion-policy.md`](../spec/policy/themis-promotion-policy.md) |
| Preservation contract and TCB manifest (THEMIS-PRES-001, version 0.0.3) | Compiler auditors | Normative companion artifact | [`spec/preservation/themis-preservation-and-tcb.md`](../spec/preservation/themis-preservation-and-tcb.md) |
| Runtime evolution and supervisor (THEMIS-REVEVO-001, version 0.1.0, record schema 1.1) | Runtime operators | Normative companion artifact | [`spec/runtime/themis-runtime-evolution.md`](../spec/runtime/themis-runtime-evolution.md) |
| Standard library (THEMIS-STDLIB-001, version 0.0.5) | Standard-library users | Normative companion artifact | [`spec/stdlib/themis-stdlib.md`](../spec/stdlib/themis-stdlib.md) |
| TIR schema companion artifact (schema version 0.0.9, canonical form 0.0.9, 53 instruction kinds) | Compiler and verifier implementers | Normative companion artifact | [`spec/tir/themis-tir-schema.md`](../spec/tir/themis-tir-schema.md) |
| Translator report and review records (THEMIS-REPORT-001, version 0.0.1) | Translators, reviewers | Normative companion artifact | [`spec/translation/themis-report.md`](../spec/translation/themis-report.md) |
| Agent interface (THEMIS-AGENT-001, version 0.0.1) | Agent integrators | Normative companion artifact | [`spec/agent/themis-agent-api.md`](../spec/agent/themis-agent-api.md) |
| Agent benchmark (THEMIS-BENCH-001, version 0.0.5, report schema 1.0 and 2.0) | Benchmark users | Normative companion artifact | [`spec/benchmark/themis-benchmark.md`](../spec/benchmark/themis-benchmark.md) |
| TCTL terminology registry | Translators, writers | Machine-readable | [`spec/tctl/terminology-registry.json`](../spec/tctl/terminology-registry.json) |

## Status and roadmaps

| Document | Audience | Nature | Path |
|---|---|---|---|
| Landing page: what works in V1, evidence, roadmap, honest status | New readers, evaluators | Guidance | [`docs/landing.md`](landing.md) |
| Feature roadmap: V1 capabilities in plain language, with the owning source per row, plus the V1.1 editor-integration rows | Product evaluators, users | Roadmap | [`docs/feature-roadmap.md`](feature-roadmap.md) |
| Technical roadmap: stage gates GATE-01 to GATE-13 (recorded) and GATE-14/GATE-15 (V1.1/V1.2 closure in progress), work package status, decision counts | Contributors, auditors | Roadmap | [`docs/technical-roadmap.md`](technical-roadmap.md) |
| Build plan: work packages, exit criteria, gate records and declared limitations | Contributors, auditors | Plan | [`docs/plan/build-plan.md`](plan/build-plan.md) |

## Plans

| Document | Audience | Nature | Path |
|---|---|---|---|
| Build plan (delivery plan, gate records, declared limitations) | Contributors, auditors | Plan | [`docs/plan/build-plan.md`](plan/build-plan.md) |
| Verification and test plan | Test authors, reviewers | Plan | [`docs/plan/verification-and-test-plan.md`](plan/verification-and-test-plan.md) |
| Grammar experiment plan | Grammar reviewers | Plan | [`docs/plan/grammar-experiment-plan.md`](plan/grammar-experiment-plan.md) |
| Open decisions plan | Decision record authors | Plan | [`docs/plan/open-decisions.md`](plan/open-decisions.md) |
| Risk register | Maintainers, auditors | Plan | [`docs/plan/risk-register.md`](plan/risk-register.md) |

## Design records and evidence

| Document | Audience | Nature | Path |
|---|---|---|---|
| Language design brief | Language designers | Design record | [`docs/design/language-design-brief.md`](design/language-design-brief.md) |
| TIR schema design draft | Compiler implementers | Design record | [`docs/design/tir-schema-draft.md`](design/tir-schema-draft.md) |
| Claim and evidence schema design draft | Assurance implementers | Design record | [`docs/design/claim-evidence-schema-draft.md`](design/claim-evidence-schema-draft.md) |
| Independent TIR verifier release record | Auditors | Design record | [`docs/design/verifier-release-record.md`](design/verifier-release-record.md) |
| Independent TIR verifier fuzz report | Auditors | Design record | [`docs/design/verifier-fuzz-report.md`](design/verifier-fuzz-report.md) |
| TCB manifests (development, staging, production) | Compiler auditors | Machine-readable | [`docs/design/tcb-manifest.development.json`](design/tcb-manifest.development.json), [`docs/design/tcb-manifest.staging.json`](design/tcb-manifest.staging.json), [`docs/design/tcb-manifest.production.json`](design/tcb-manifest.production.json) |
| Preservation reports for the `tir-opt` pass (contract, corpus, fuzz 2000 seed 1) | Compiler auditors | Machine-readable | [`docs/design/preservation-report-tir-opt-contract.json`](design/preservation-report-tir-opt-contract.json), [`docs/design/preservation-report-tir-opt-corpus.json`](design/preservation-report-tir-opt-corpus.json), [`docs/design/preservation-report-tir-opt-fuzz-2000-s1.json`](design/preservation-report-tir-opt-fuzz-2000-s1.json) |
| Package reproducibility report | Package tool users, auditors | Design record | [`docs/design/package-reproducibility-report.md`](design/package-reproducibility-report.md) |
| Authority matrix check record (60 cells, 50 MUST NOT boundaries) | Auditors | Design record | [`docs/design/authority-matrix-check.md`](design/authority-matrix-check.md) and [`docs/design/authority-matrix-check.json`](design/authority-matrix-check.json) |
| E14 V1 mutation campaign report (52 mutants) | Assurance reviewers | Machine-readable | [`docs/design/mutation-campaign-report.json`](design/mutation-campaign-report.json) |
| V1 acceptance audit (GATE-09 to GATE-12 criteria to evidence) | Auditors | Design record | [`docs/design/v1-acceptance-audit.md`](design/v1-acceptance-audit.md) and [`docs/design/v1-acceptance-audit.json`](design/v1-acceptance-audit.json) |

## Decisions

The decision register is [Documentation Index §3](../spec/documentation-index.md). At the current working set all 81 register rows are DECIDED and 0 are OPEN (the 0.1.0 release recorded 79). Each DECIDED `O-` or `D-` row has one record file under [`docs/decisions/`](decisions/README.md): 48 decision records after adding [DR-LDS-D32](decisions/DR-LDS-D32.md) and [DR-LDS-D33](decisions/DR-LDS-D33.md).

| Document | Audience | Nature | Path |
|---|---|---|---|
| Decision record registry: identifier rules, header format and conventions | Decision record authors, reviewers | Decision | [`docs/decisions/README.md`](decisions/README.md) |
| Decision records DR-ARCH-*, DR-ASR-*, DR-IDX-*, DR-LDS-*, DR-TRL-* (48 files) | Auditors, maintainers | Decision | [`docs/decisions/`](decisions/README.md) |

## Contributing and governance

| Document | Audience | Nature | Path |
|---|---|---|---|
| Repository organization and workflow (layout, path inventory, checks) | Contributors | Guidance | [`docs/repo-organization.md`](repo-organization.md) |
| Documentation style standard (THEMIS-DOC-STYLE-001) | Documentation authors | Guidance | [`docs/documentation-style.md`](documentation-style.md) |
| Contributing guide | Contributors | Guidance | [`CONTRIBUTING.md`](../CONTRIBUTING.md) |
| Governance: roles, decision process and versioning policy | Contributors, maintainers | Guidance | [`GOVERNANCE.md`](../GOVERNANCE.md) |
| Code of conduct | Everyone | Guidance | [`CODE_OF_CONDUCT.md`](../CODE_OF_CONDUCT.md) |
| Security policy | Reporters | Guidance | [`SECURITY.md`](../SECURITY.md) |
| Changelog | Everyone | Guidance | [`CHANGELOG.md`](../CHANGELOG.md) |
| License (Apache License 2.0) | Everyone | Guidance | [`LICENSE`](../LICENSE) |
| Copyright, attribution and trademark notice | Everyone | Guidance | [`NOTICE`](../NOTICE) |
| Ecosystem policy index (IP ownership, licensing, exclusive publishing, trademark, contribution and governance) | Everyone | Guidance | [`policy/README.md`](../policy/README.md) |

## Conformance results

The recorded results of the conformance suites under `tests/` are the evidence behind the gate records in the [build plan](plan/build-plan.md) §Gate records. The table below is the state of the tracked results at this working tree: the V1.1/V1.2 closure has re-recorded some suites and is still re-running others, so these runs are candidate evidence and **not** gate records for GATE-14 or GATE-15. Each suite records counts, verdict and replay instructions; ten suites also publish a machine-readable `RESULTS.json` (the new `tests/verify` suite is the tenth). The 0.1.0 baseline figures for the changed suites are kept in the [CHANGELOG](../CHANGELOG.md) `[0.1.0]` section.

| Suite | Recorded result | Path |
|---|---|---|
| Grammar | 5 suites pass (141 positive, 144 negative, 2 ambiguity probes; grammar v1.2) | [`tests/grammar/RESULTS.md`](../tests/grammar/RESULTS.md) |
| Type | 104 fixtures pass | [`tests/type/RESULTS.md`](../tests/type/RESULTS.md) |
| TIR | 46 fixtures pass | [`tests/tir/RESULTS.md`](../tests/tir/RESULTS.md) |
| Diagnostics | 131 cases pass recorded at 0.1.0; the `CAP-RIGHT-ABSENT` case added by WP-27 is awaiting re-record | [`tests/diagnostics/RESULTS.md`](../tests/diagnostics/RESULTS.md) |
| Ownership | 60 cases pass | [`tests/ownership/RESULTS.md`](../tests/ownership/RESULTS.md) |
| Effects | 28 cases pass | [`tests/effects/RESULTS.md`](../tests/effects/RESULTS.md) |
| Errors | 37 cases pass | [`tests/errors/RESULTS.md`](../tests/errors/RESULTS.md) |
| Native | 144 cases pass (21 e2e, 45 opt, 26 ABI, 10 debug, 4 provenance, 3 negative, 35 WP-12) | [`tests/native/RESULTS.md`](../tests/native/RESULTS.md) |
| Preservation | 22 cases pass | [`tests/preservation/RESULTS.md`](../tests/preservation/RESULTS.md) |
| Packages | 41 cases pass | [`tests/packages/RESULTS.md`](../tests/packages/RESULTS.md) |
| Assurance | 34 cases recorded; the expanded E14 mutation campaign is in progress and the recorded suite is being re-run | [`tests/assurance/RESULTS.md`](../tests/assurance/RESULTS.md) |
| Translator | 51 cases pass | [`tests/translator/RESULTS.md`](../tests/translator/RESULTS.md) |
| Policy | 38 cases pass | [`tests/policy/RESULTS.md`](../tests/policy/RESULTS.md) |
| Agent API | 52 cases pass | [`tests/agent/RESULTS.md`](../tests/agent/RESULTS.md) |
| Agent benchmark | 28 cases pass (includes the schema 2.0 `model_runner_arm` stub baseline, not a real-model baseline) | [`tests/bench/RESULTS.md`](../tests/bench/RESULTS.md) |
| Runtime evolution and supervisor | 58 cases pass, 537 checks | [`tests/runtime-evolution/RESULTS.md`](../tests/runtime-evolution/RESULTS.md) |
| Independent verifier (WP-32) | 23 cases pass, 204 checks (ruleset `themis-verify.obligations.v3` 0.2.0) | [`tests/verify/RESULTS.md`](../tests/verify/RESULTS.md) |
| LSP | 24 cases pass | [`tests/lsp/RESULTS.md`](../tests/lsp/RESULTS.md) |
| Standard library | 318 of 318 fixtures recorded at 0.1.0 (27 of 27 modules, 53 of 53 conformance IDs); the WP-27 to WP-29 closure fixtures are in the working tree, the tracked result still carries the 0.1.0 baseline and `FEATURE-MAP.md` still has `partial` rows, so the suite has not been re-recorded | [`tests/stdlib/RESULTS.md`](../tests/stdlib/RESULTS.md) |

## Related entry points

- [Repository README](../README.md) — project overview, quickstart and the eight-section summary.
- [Examples](../examples/README.md) — the four example programs and their expected results.
- [Repository checks](../scripts/check-docs.py) — the documentation consistency checker (`python3 scripts/check-docs.py`).
