# Themis Lang documentation hub

**Release set:** 0.6.0
**Updated:** 2 January 2027

This page is the single index of the documentation in this repository. It lists every tracked document in one place, grouped by the question it answers, with the intended audience and the nature of the document. The normative authority map is the [Documentation Index](../spec/documentation-index.md) (THEMIS-INDEX-001); where this hub and the Index differ, the Index governs.

Release set 0.6.0 (2 January 2027) is a MINOR release-set milestone under [THEMIS-VERSION-001 §5.1](../spec/compatibility/versioning-policy.md), using the release-set milestone clause. It consolidates the additive work landed after `v0.5.0`: selfhost 0.7.0 (R6.6 continuation; 81/81 typecheck corpus; 7 fragments 385,620 B; fixed point TIR `4b6c87a6...`/object `d14f5702...`), the R9 C0 source-subset compiler CLI and compile-only chain (15 source cases; 14 audited targets + 1 fail-closed; no C1/C2/C3), automatic-parallelization Stage A report-only analysis (11 fixtures + 7 CLI checks + 9 Rust tests; no Stage B/auto-spawn), the package build record sidecar and THEMIS-PKG-001 0.2.0 (packages 73/73, imports 50/50), distributed runtime 0.1.4 adaptive exec-bridge poll (49 cases, 54 crate tests), and task-56 compiler build performance (stage0 build 36.485 s → 19.759 s, 1.85x on the same v0.5.0 source with byte-identical outputs; runtime-perf 25/25). No V1 decision value, gate condition, acceptance criterion, verifier obligation, assurance status or calibrated threshold changes; no new decision record, work package or plan-level gate is created. The six release-set documents move to 0.6.0; release set 0.6.0 is final at this commit and the annotated tag `v0.6.0` and GitHub release are created by the maintainer from this release commit. Final release-engine verification at source revision `a46ea4c` records 39 of 39 conformance suites passed, 0 failed, 949.2 s total and `cargo test --workspace --no-fail-fast` 2235 passed, 0 failed, 0 ignored across 175 test binaries; E14 mutation campaign clean at `a46ea4c` (report commit `ab1bddb`: 129/129/0/0; 125/125 rules; 311207 ms: 156538/92894/61758; report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`); `cargo fmt --all --check` is not clean on several new files (formatting residual declared; no formatting-clean claim).

Release set 0.5.0 (2 January 2027) remains history in [CHANGELOG 0.5.0](../CHANGELOG.md#050---2027-01-02) and the [0.5.0 release notes](releases/v0.5.0.md). Release set 0.4.0 (2 January 2027) remains history in [CHANGELOG 0.4.0](../CHANGELOG.md#040---2027-01-02) and the [0.4.0 release notes](releases/v0.4.0.md). Release set 0.3.0 (1 January 2027) remains the post-V1 expansion release under decision [D-34](../docs/decisions/DR-IDX-D34.md) (GATE-16), and release sets 0.2.1 and 0.2.0 remain history in the [CHANGELOG](../CHANGELOG.md). The current gate records and declared limitations are in the [build plan](plan/build-plan.md) §Gate records, and the 0.6.0 highlights and limitations are in the [release notes](releases/v0.6.0.md).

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
3. [Landing page](landing.md) — what the current release delivers, what its evidence shows and what its declared limitations are.
4. [Documentation Index](../spec/documentation-index.md) (THEMIS-INDEX-001) — document inventory, authority map and the consolidated decision register.
5. [v0.6.0 release notes](releases/v0.6.0.md) — highlights, compatibility notes, honest limits and evidence links for the current release set.

## Understand the language

The normative specification set consists of six documents. All six are at release-set version 0.3.0.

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
| Grammar artifact (grammar v1.3, version 0.0.40, 125 keywords, 11 reserved excluded words, bounded post-V1 syntax surface) | Implementers, parser authors | Normative companion artifact | [`spec/grammar/themis-grammar-v1.md`](../spec/grammar/themis-grammar-v1.md) |
| Apple ARM64 ABI profile and execution model (THEMIS-ABI-001, version 0.6.0, 69 host runtime symbols, 149 host bindings, current consumed TIR pin 0.0.9 within accepted window 0.0.7-0.0.10; current published TIR surface 22 type kinds / 54 instruction kinds, 53 consumed; 0.0.10 external constructs outside the ABI record literals; direct-into host-buffer reads, checked allocator `_themis_rt_alloc_checked`, selfhost output sinks, host-buffer convention, real TLS 1.2 provider, DNS address formatting, TLS loopback, task deadline and capability class/derive/revoke) | Backend implementers | Normative companion artifact | [`spec/abi/themis-abi-arm64.md`](../spec/abi/themis-abi-arm64.md) |
| VM bytecode format (THEMIS-BYTECODE-001, version 0.0.2, DB-1.0 type tokens and opcodes) | VM and tooling implementers | Normative companion artifact | [`spec/bytecode/themis-bytecode.md`](../spec/bytecode/themis-bytecode.md) |
| Diagnostic schema and code registry (schema 1.2, registry 0.0.8, 140 codes across 14 categories, including 18 `MOD-ERR-*` codes) | Tool authors, agent integrators | Machine-readable | [`spec/diagnostics/themis-diagnostics-registry.md`](../spec/diagnostics/themis-diagnostics-registry.md) |
| Evidence package (THEMIS-EVIDENCE-001, version 0.0.1) | Assurance reviewers | Normative companion artifact | [`spec/evidence/themis-evidence-package.md`](../spec/evidence/themis-evidence-package.md) |
| Package manifest, lock record, provenance and reproducible build (THEMIS-PKG-001, version 0.2.0; manifest record schemas 1.0 and 1.1; `themis.package_module_table.v1` and `themis.package_build_record.v1` records published; 0.2.0 MINOR adds the build-record sidecar; 0.1.1 driver integration retained) | Package tool users | Normative companion artifact | [`spec/packaging/themis-package-manifest.md`](../spec/packaging/themis-package-manifest.md) |
| Promotion policy and decision record (THEMIS-POLICY-001, version 0.0.6) | Policy reviewers, auditors | Normative companion artifact | [`spec/policy/themis-promotion-policy.md`](../spec/policy/themis-promotion-policy.md) |
| Preservation contract and TCB manifest (THEMIS-PRES-001, version 0.0.6 (PATCH), TIR 0.0.9, bytecode 0.0.2, defined-behaviour subset `DB-1.0`; seeds unchanged) | Compiler auditors | Normative companion artifact | [`spec/preservation/themis-preservation-and-tcb.md`](../spec/preservation/themis-preservation-and-tcb.md) |
| Runtime evolution and supervisor (THEMIS-REVEVO-001, version 0.1.0, record schema 1.1) | Runtime operators | Normative companion artifact | [`spec/runtime/themis-runtime-evolution.md`](../spec/runtime/themis-runtime-evolution.md) |
| Standard library (THEMIS-STDLIB-001, version 0.0.9; direct-into reads for ABI 0.6.0 and `-11` mapped to `STD-E-MEM-01`) | Standard-library users | Normative companion artifact | [`spec/stdlib/themis-stdlib.md`](../spec/stdlib/themis-stdlib.md) |
| TIR schema companion artifact (schema version 0.0.10, canonical form 0.0.10, 22 type kinds, 54 instruction kinds; 50 positive + 46 negative spec fixture files; validator window 0.0.7-0.0.10; V1 no-import emission 0.0.9; import-using per-module TIR 0.0.10) | Compiler and verifier implementers | Normative companion artifact | [`spec/tir/themis-tir-schema.md`](../spec/tir/themis-tir-schema.md) |
| Translator report and review records (THEMIS-REPORT-001, version 0.0.1) | Translators, reviewers | Normative companion artifact | [`spec/translation/themis-report.md`](../spec/translation/themis-report.md) |
| Agent interface (THEMIS-AGENT-001, version 0.0.1) | Agent integrators | Normative companion artifact | [`spec/agent/themis-agent-api.md`](../spec/agent/themis-agent-api.md) |
| Agent benchmark (THEMIS-BENCH-001, version 0.0.5, report schema 1.0 and 2.0) | Benchmark users | Normative companion artifact | [`spec/benchmark/themis-benchmark.md`](../spec/benchmark/themis-benchmark.md) |
| Self-hosted compiler bootstrap (THEMIS-SELFHOST-001, version 0.7.0, SB-0.1 subset compiler plus the R1-R4 full-language extension, R5 post-V1 IFC/refinement subset and R6.0-R6.6 checker acceptance, R6.6 continuation multi-module/impl-body/generic nominal types, stage0/stage1/stage2/stage3 fixed point, clean 0.6.0 records) | Language implementers, auditors | Normative companion artifact | [`spec/selfhost/themis-selfhost-bootstrap.md`](../spec/selfhost/themis-selfhost-bootstrap.md); R6 checker acceptance 81/81 on stage1 and stage2 (16 positive, 65 negative; 37 codes; 7 multi-module; 5 built+run, 11 check-only); clean canonical 447/447 (`ab1bddb`, `RESULTS` `8c9c584`), corpus 340/340 (`97067b4`, `RESULTS` `c9c4770`) and workspace 16/16 (`8c9c584`, `RESULTS` `97067b4`); fixed point TIR `4b6c87a6...` (25,480,539 B) and object `d14f5702...`; R9 target 13 cases (12 TIR + 1 unsupported) + driver 13 cases (12 audited) + source 15 cases (14 audited + 1 fail-closed) + audit 45 self-tests + 25/25 chain mock self-tests; no C1/C2/C3 or R9.0-R9.7 |
| Post-V1 language extensions (THEMIS-POST-LANG-001, version 0.1.0, bounded IFC, refinement/dependent fragment, user effects and handlers, trait specialization and detached tasks) | Language implementers, users | Normative companion artifact | [`spec/language/themis-post-v1-extensions.md`](../spec/language/themis-post-v1-extensions.md) |
| LSP editor protocol (THEMIS-LSP-001, version 0.1.0, six navigation requests, UTF-16 positions and symbol index) | Editor and tool implementers | Normative companion artifact | [`spec/lsp/themis-lsp.md`](../spec/lsp/themis-lsp.md) |
| Remote package registry (THEMIS-REG-001, version 0.1.2, loopback HTTP/1.1, content-addressed publish/fetch/verify/yank, `--max-connections` 128 default with accept-path 503 overload) | Package tool users, registry operators | Normative companion artifact | [`spec/registry/themis-registry.md`](../spec/registry/themis-registry.md) |
| Distributed runtime (THEMIS-DIST-001, version 0.1.4, loopback nodes, remote dispatch, capability policy, deadlines and cancellation, adaptive exec-bridge poll (1 ms first four checks, then at most 5 ms), path re-resolution at spawn, runtime resource contract slice (ambient contract validation, in-process CPU-budget checkpoints mapped to 422 `DIST-ERR-RESOURCE`, rate throttling and exec-bridge environment inheritance with memory/jobs/task/thread caps and per-invocation overrides unenforced), `--max-connections` 128 default with accept-path 503 overload) | Runtime operators | Normative companion artifact | [`spec/distributed/themis-distributed-runtime.md`](../spec/distributed/themis-distributed-runtime.md) |
| TCTL terminology registry | Translators, writers | Machine-readable | [`spec/tctl/terminology-registry.json`](../spec/tctl/terminology-registry.json) |

## Status and roadmaps

| Document | Audience | Nature | Path |
|---|---|---|---|
| Landing page: what works, evidence, roadmap, honest status | New readers, evaluators | Guidance | [`docs/landing.md`](landing.md) |
| Feature roadmap: V1 capabilities in plain language, with the owning source per row, plus the V1.1/V1.2 closure rows and the bounded post-V1 expansion rows | Product evaluators, users | Roadmap | [`docs/feature-roadmap.md`](feature-roadmap.md) |
| Technical roadmap: stage gates GATE-01 to GATE-16, work package status, decision counts | Contributors, auditors | Roadmap | [`docs/technical-roadmap.md`](technical-roadmap.md) |
| Build plan: work packages, exit criteria, gate records and declared limitations | Contributors, auditors | Plan | [`docs/plan/build-plan.md`](plan/build-plan.md) |
| v0.6.0 release notes: highlights, compatibility notes, honest limits and evidence | Users, release reviewers | Release notes | [`docs/releases/v0.6.0.md`](releases/v0.6.0.md) |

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
| Independent TIR verifier release record (ruleset v3 0.2.0, coverage matrix, pass-3 unknown closure and out-of-subset/out-of-fragment classification) | Auditors | Design record | [`docs/design/verifier-release-record.md`](design/verifier-release-record.md) |
| Independent TIR verifier fuzz report | Auditors | Design record | [`docs/design/verifier-fuzz-report.md`](design/verifier-fuzz-report.md) |
| TCB manifests (development, staging, production) | Compiler auditors | Machine-readable | [`docs/design/tcb-manifest.development.json`](design/tcb-manifest.development.json), [`docs/design/tcb-manifest.staging.json`](design/tcb-manifest.staging.json), [`docs/design/tcb-manifest.production.json`](design/tcb-manifest.production.json) |
| Preservation reports for the `tir-opt` pass (contract, corpus, fuzz 2000 seed 1) | Compiler auditors | Machine-readable | [`docs/design/preservation-report-tir-opt-contract.json`](design/preservation-report-tir-opt-contract.json), [`docs/design/preservation-report-tir-opt-corpus.json`](design/preservation-report-tir-opt-corpus.json), [`docs/design/preservation-report-tir-opt-fuzz-2000-s1.json`](design/preservation-report-tir-opt-fuzz-2000-s1.json) |
| Package reproducibility report | Package tool users, auditors | Design record | [`docs/design/package-reproducibility-report.md`](design/package-reproducibility-report.md) |
| Authority matrix check record (60 cells, 50 MUST NOT boundaries) | Auditors | Design record | [`docs/design/authority-matrix-check.md`](design/authority-matrix-check.md) and [`docs/design/authority-matrix-check.json`](design/authority-matrix-check.json) |
| E14 V1 mutation campaign report (129 mutants, 125 of 125 declared rules covered) | Assurance reviewers | Machine-readable | [`docs/design/mutation-campaign-report.json`](design/mutation-campaign-report.json) |
| LSP symbols design record | Editor implementers | Design record | [`docs/design/lsp-symbols.md`](design/lsp-symbols.md) |
| Remote registry design record | Registry implementers | Design record | [`docs/design/registry-remote-registry.md`](design/registry-remote-registry.md) |
| Distributed runtime design record | Runtime implementers | Design record | [`docs/design/distributed-runtime.md`](design/distributed-runtime.md) |
| Post-V1 language syntax design record | Language implementers | Design record | [`docs/design/post-v1-language-syntax.md`](design/post-v1-language-syntax.md) |
| Post-V1 runtime semantics design record | Runtime implementers | Design record | [`docs/design/post-v1-runtime-semantics.md`](design/post-v1-runtime-semantics.md) |
| Post-V1 static semantics design record (IFC, refinement and dependent fragment, specialization) | Language implementers | Design record | [`docs/design/post-v1-static-semantics.md`](design/post-v1-static-semantics.md) |
| Self-hosted bootstrap design record (SB-0.1 + R1-R4/R5/R6.6 continuation compiler working record, stage protocol and declared limits) | Language implementers, auditors | Design record | [`docs/design/selfhost-bootstrap.md`](design/selfhost-bootstrap.md) |
| Self-hosted full-language coverage matrix and staged plan (construct-by-construct status after R6.0-R6.5; R6.6 and remaining gaps) | Language implementers, auditors | Design record | [`docs/design/selfhost-full-language-coverage.md`](design/selfhost-full-language-coverage.md) |
| Self-hosted type/borrow checker R6 plan and stage0 acceptance corpus (40 fixtures, 30 diagnostic codes) | Language implementers, auditors | Design record and test base | [`docs/design/selfhost-typecheck-plan.md`](design/selfhost-typecheck-plan.md), [`tests/selfhost/typecheck-corpus/README.md`](../tests/selfhost/typecheck-corpus/README.md) |
| Module imports, multi-file source layout and package resolution (design proposal; current grammar/driver gap) | Language implementers, compiler maintainers | Design record | [`docs/design/module-import-resolution.md`](design/module-import-resolution.md) |
| Compiler resource manager (stage0 R1 policy/flags/report, default 85% cap, clamps and R2 limits) | Language implementers, compiler maintainers | Design record | [`docs/design/compiler-resource-manager.md`](design/compiler-resource-manager.md) |
| App runtime resource manager (memory/core/CPU flags, quotas, OOM fail-fast, task limits) | Runtime implementers, application developers | Design record | [`docs/design/runtime-resource-manager.md`](design/runtime-resource-manager.md) |
| Runtime task scheduler (bounded worker pool, work stealing, affinity/priority, auto-parallelization scope) | Runtime implementers, application developers | Design record | [`docs/design/runtime-task-scheduler.md`](design/runtime-task-scheduler.md) |
| Runtime performance plan and measured baseline (25 deterministic checks; task-56 stage0 build optimization; non-normative timings/RSS; optimized host-runtime archive) | Runtime and compiler implementers, auditors | Design record | [`docs/design/runtime-performance-plan.md`](design/runtime-performance-plan.md), [`docs/design/runtime-performance-baseline.md`](design/runtime-performance-baseline.md) |
| Package module table (manifest schema 1.1, `themis.package_module_table.v1`; package-aware driver consumes the table and emits `themis.build_plan.v2`; `themis.package_build_record.v1` sidecar via `--emit-build-record`; THEMIS-PKG-001 0.2.0) | Package tool and compiler implementers | Design record | [`docs/design/package-module-table.md`](design/package-module-table.md) |
| Zero-copy host-buffer reads (direct-into symbols, lifetime and fallback rules) | Runtime and stdlib implementers | Design record | [`docs/design/zero-copy-host-buffers.md`](design/zero-copy-host-buffers.md) |
| Self-contained compiler (strict Tier A0/A1 target, dependency audit, R9.0-R9.7 migration plan, S2/S3 Mach-O spike, syscall target runtime, Themis-owned driver, C0 source-subset compiler CLI and compile-only chain, independent R9 audit/chain toolkit) | Language implementers, auditors | Design record | [`docs/design/self-contained-compiler.md`](design/self-contained-compiler.md) |
| Self-hosted self-contained backend plan (current dependency boundary, replacement modules, S0-S5 stages, S2/S3 Mach-O emitter PoC at `selfhost/backend/`) | Language implementers, auditors | Design record | [`docs/design/selfhost-self-contained-backend-plan.md`](design/selfhost-self-contained-backend-plan.md) |
| Self-containment audit toolkit and recorded run (self-tests 45/45, prototype target PASS, seed emitter boundary FAIL) | Auditors, release engineers | Design record and evidence | [`scripts/audit-selfcontained.py`](../scripts/audit-selfcontained.py), [`tests/selfcontained-audit/RESULTS.md`](../tests/selfcontained-audit/RESULTS.md) |
| Post-V1 closure evidence audit | Auditors | Design record | [`docs/design/post-v1-closure.md`](design/post-v1-closure.md) |
| Independent whole-repo audit for release 0.3.0 (post-V1 expansion, review fixes, docs and claims) | Auditors, maintainers | Design record | [`docs/design/post-v1-audit.md`](design/post-v1-audit.md) |
| V1 acceptance audit (GATE-09 to GATE-12 criteria to evidence) | Auditors | Design record | [`docs/design/v1-acceptance-audit.md`](design/v1-acceptance-audit.md) and [`docs/design/v1-acceptance-audit.json`](design/v1-acceptance-audit.json) |

## Decisions

The decision register is [Documentation Index §3](../spec/documentation-index.md). All 82 register rows are DECIDED and 0 are OPEN (the 0.2.1 release recorded 81 rows and the 0.1.0 release recorded 79). Each DECIDED `O-` or `D-` row has one record file under [`docs/decisions/`](decisions/README.md): 49 decision records, including [DR-IDX-D34](decisions/DR-IDX-D34.md), [DR-LDS-D32](decisions/DR-LDS-D32.md), [DR-LDS-D33](decisions/DR-LDS-D33.md), [DR-ASR-D15](decisions/DR-ASR-D15.md) revision 3 and [DR-LDS-O15](decisions/DR-LDS-O15.md) revision 2.

| Document | Audience | Nature | Path |
|---|---|---|---|
| Decision record registry: identifier rules, header format and conventions | Decision record authors, reviewers | Decision | [`docs/decisions/README.md`](decisions/README.md) |
| Decision records DR-ARCH-*, DR-ASR-*, DR-IDX-*, DR-LDS-*, DR-TRL-* (49 files) | Auditors, maintainers | Decision | [`docs/decisions/`](decisions/README.md) |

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

The recorded results of the conformance suites under `tests/` are the evidence behind the gate records in the [build plan](plan/build-plan.md) §Gate records. At release set 0.6.0 the tracked conformance records include the V1 suites, the post-V1 expansion suites and the post-0.5.0 suites (selfhost R6.6 continuation, auto-parallel Stage A, package build record, dist adaptive poll, R9 target/driver/source and audit/chain, runtime performance); each suite records counts, verdict and replay instructions where it has a tracked record, and the suites that publish a machine-readable `RESULTS.json` are recorded with their results. The rows below carry the release-set 0.6.0 figures; the 0.1.0, 0.2.1, 0.3.0, 0.4.0 and 0.5.0 baseline figures for the suites each release changed are kept in the [CHANGELOG](../CHANGELOG.md) sections. Final release-engine verification at source revision `a46ea4c`: full conformance 39 of 39 suites passed, 0 failed, 949.2 s total; `cargo test --workspace --no-fail-fast` 2235 passed, 0 failed, 0 ignored across 175 test binaries; E14 mutation campaign clean at `a46ea4c` (report commit `ab1bddb`: 129 generated / 129 killed / 0 survived / 0 equivalent; 125/125 declared rules; 311207 ms: verifier 156538, TCTL 92894, claim mapping 61758; report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`). `cargo fmt --all --check` is not clean on several new files; this formatting residual is declared and no formatting-clean claim is made. The 0.5.0 pins (37/37, 1028.8 s; cargo 2217/172; mutation `a6a24bf`/`f8dbebd3...`/275856 ms) and 0.4.0/0.3.0 pins remain historical. The independent 0.5.0 audit addendum is recorded in section 11 of [post-v1-audit.md](design/post-v1-audit.md) (commit `3b4bb4b`; audited release commit `1b28e63`; no blocking finding; limits declared); the independent 0.6.0 audit addendum is recorded in section 12 (commit `d089ea5`; audited release commit `43649f0`; verification source `a46ea4c`; mutation `a46ea4c`; no blocking finding; limits declared).

| Suite | Recorded result | Path |
|---|---|---|
| Grammar | 5 suites pass (146 positive, 151 negative, 2 ambiguity probes, 146 round-trip and 146 deterministic canonical inputs; grammar v1.3, artifact 0.0.40) | [`tests/grammar/RESULTS.md`](../tests/grammar/RESULTS.md) |
| Type | 104 fixtures pass | [`tests/type/RESULTS.md`](../tests/type/RESULTS.md) |
| TIR | 61 fixtures pass (28 roundtrip, 2 unsupported, 16 negative, 15 external) against TIR 0.0.10; spec corpus 50 positive + 46 negative = 96 files (TIR-01..49 positive and N01..N32 negative frozen on 0.0.9; TIR-EXT-01 positive and EXT-N01..N14 negative on 0.0.10); `tir_ref verify-dir` 50 verified / 46 rejected, self-test 147; V1 no-import emission remains 0.0.9 | [`tests/tir/RESULTS.md`](../tests/tir/RESULTS.md) |
| Diagnostics | 150 cases pass (122 snapshots plus 18 library-only codes; registry 0.0.8 carries 140 codes across 14 categories, including 18 `MOD-ERR-*` codes) | [`tests/diagnostics/RESULTS.md`](../tests/diagnostics/RESULTS.md) |
| Ownership | 60 cases pass | [`tests/ownership/RESULTS.md`](../tests/ownership/RESULTS.md) |
| Effects | 28 cases pass | [`tests/effects/RESULTS.md`](../tests/effects/RESULTS.md) |
| Errors | 37 cases pass | [`tests/errors/RESULTS.md`](../tests/errors/RESULTS.md) |
| Native | 147 cases pass (22 e2e including the canonical TIR row, 45 opt, 26 ABI, 10 debug, 4 provenance, 3 negative, 35 WP-12, 2 WP-27 `DB-1.0`) | [`tests/native/RESULTS.md`](../tests/native/RESULTS.md) |
| Preservation | 22 cases pass (49 inspected fixtures, 6 executable in `DB-1.0`, 2000-case fuzz, defect count 0; THEMIS-PRES-001 0.0.6) | [`tests/preservation/RESULTS.md`](../tests/preservation/RESULTS.md) |
| Packages | 73 cases pass (including 13 module manifest/table cases, 2 published module seed/check-tool cases, 10 package-aware build driver cases and 7 build-record cases; THEMIS-PKG-001 0.2.0 MINOR publishes `themis.package_build_record.v1` while retaining manifest schemas 1.0 and 1.1 and the module table; the driver consumes the table, emits `themis.build_plan.v2` and the opt-in build-record sidecar) | [`tests/packages/RESULTS.md`](../tests/packages/RESULTS.md) |
| Assurance | 35 cases pass | [`tests/assurance/RESULTS.md`](../tests/assurance/RESULTS.md) |
| Translator | 51 cases pass | [`tests/translator/RESULTS.md`](../tests/translator/RESULTS.md) |
| Policy | 38 cases pass | [`tests/policy/RESULTS.md`](../tests/policy/RESULTS.md) |
| Agent API | 52 cases pass | [`tests/agent/RESULTS.md`](../tests/agent/RESULTS.md) |
| Agent benchmark | 28 cases pass (schema 1.0 deterministic arms and the schema 2.0 model-arm stub baseline, not a real-model baseline) | [`tests/bench/RESULTS.md`](../tests/bench/RESULTS.md) |
| Runtime evolution and supervisor | 58 cases pass, 537 checks (THEMIS-REVEVO-001 0.1.0, record schema 1.1) | [`tests/runtime-evolution/RESULTS.md`](../tests/runtime-evolution/RESULTS.md) |
| Independent verifier (WP-32) | 39 cases pass, 352 checks (ruleset `themis-verify.obligations.v3` 0.2.0; 150 crate tests; V1-in-scope unknown count 0) | [`tests/verify/RESULTS.md`](../tests/verify/RESULTS.md) |
| LSP completion and navigation | 38 cases pass (C01 to C38); 71 crate tests | [`tests/lsp/RESULTS.md`](../tests/lsp/RESULTS.md) |
| Remote package registry | 55 cases pass; 36 crate tests (33 unit, 2 roundtrip integration and 1 write_timeout); `--max-connections` default 128, range 1 to 4096, 503 `REG-ERR-OVERLOADED` on the accept path | [`tests/registry/RESULTS.md`](../tests/registry/RESULTS.md) |
| Distributed runtime | 49 cases pass, 0 skipped; 54 crate tests (44 unit and 10 integration, including 3 `exec_bridge` tests); THEMIS-DIST-001 0.1.4 adaptive exec-bridge poll (1 ms first four checks, then at most 5 ms; path re-resolution at spawn; record schema 1.0 and 0.1.3 resource contract unchanged; ambient contract validation -> `DIST-ERR-USAGE` exit 2; CPU-budget overrun -> 422 `DIST-ERR-RESOURCE` with node alive; memory/jobs/task/thread caps and per-invocation overrides unenforced); immediate-exit dispatch 9.01 ms → 6.02 ms (1.50x) | [`tests/distributed/RESULTS.md`](../tests/distributed/RESULTS.md) |
| Post-V1 closure evidence audit | 7 of 7 items pass, 99 of 99 checks | [`tests/post-v1/RESULTS.md`](../tests/post-v1/RESULTS.md) |
| IFC (post-V1 static semantics) | 19 cases pass (7 accept, 12 reject, including 2 detached-task fixtures) | [`tests/ifc/run_ifc_suite.py`](../tests/ifc/run_ifc_suite.py) |
| Refinement and bounded dependent fragment | 41 cases pass | [`tests/refinement/run_refinement_suite.py`](../tests/refinement/run_refinement_suite.py) |
| Trait specialization | 10 cases pass | [`tests/specialization/run_specialization_suite.py`](../tests/specialization/run_specialization_suite.py) |
| User-defined effect handlers | 42 cases pass (20 positive, 22 negative) | [`tests/effect-handlers/RESULTS.md`](../tests/effect-handlers/RESULTS.md) |
| Detached tasks | 28 cases pass (14 positive, 14 negative; `themis-post` 13 tests) | [`tests/detached-tasks/RESULTS.md`](../tests/detached-tasks/RESULTS.md) |
| Self-hosted bootstrap | 447 of 447 checks pass (105 SB-0.1 + 340 full-language corpus + 1 generator check + 1 gate; clean at `ab1bddb`, `RESULTS` committed `8c9c584`; full-language corpus 340 of 340 clean at `97067b4`, `RESULTS` committed `c9c4770`; workspace bridge 16/16 clean at `8c9c584`, `RESULTS` committed `97067b4`); R6 checker acceptance 81 of 81 (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 build/run, 11 check-only) on stage0 and selfhost stage1/stage2; stage1/stage2 TIR byte-identical (25,480,539 bytes sha256 `4b6c87a6...`) and stage2/stage3 object byte-identical (14,476,520 bytes sha256 `d14f5702...`); stage1 lowered TIR `d1b3398e...` (24,752,691 bytes), stage1 object `b40a2cea...`; Option A aggregate from 7 `selfhost/src/` fragments (385,620 bytes, sha256 `368c66d8...`) with `--check` gate; THEMIS-SELFHOST-001 0.7.0; `COH-GEN-OVERLAP`, mono caps/const budgets, diagnostic-text/exact-span parity, TIR spans/source maps and cross-module duplicate names/imports/interface tables remain open; not full V1 self-hosting; coverage matrix: [`docs/design/selfhost-full-language-coverage.md`](design/selfhost-full-language-coverage.md) | [`tests/selfhost/RESULTS.md`](../tests/selfhost/RESULTS.md) |
| Module imports | 50 cases pass (11 positive, 37 negative and 2 legacy, including 2 positive and 5 negative package cases); stage 2a interface hashes/pins, stage 2b per-module TIR/0.0.10, stage 2c per-module objects/link/link verifier/build plan, stage 3a per-module checking, and package-aware resolution through the module table with `--lock`/`--store`/`--root-dir` and `themis.build_plan.v2` (`c258d9a`); merged lowering remains default, `--separate` is opt-in and no runtime loader exists | [`tests/imports/RESULTS.md`](../tests/imports/RESULTS.md) |
| Zero-copy host-buffer reads | 12 of 12 fixtures pass with `host_buf_allocations=0` and `buf_copy_calls=0`; ABI 0.6.0 direct-into reads; host-buffer fallback retained | [`tests/zero-copy/RESULTS.md`](../tests/zero-copy/RESULTS.md) |
| Runtime resources | `ALL 26 CHECKS PASS` for the `themis-run` wrapper and R1 native memory quota; R2 CPU/task/thread limits are covered by `host-runtime` tests and the runtime-tasks record | [`tests/runtime-resources/RESULTS.md`](../tests/runtime-resources/RESULTS.md) |
| Automatic parallelization (Stage A) | 11 fixtures + 7 CLI checks pass; 9 Rust integration tests; opt-in report-only `themis-parallel-analyze` pure-total TIR analysis (`themis.auto_parallel_report.v1`) with proof facts and `do_not_parallelize` reasons; every report has `auto_spawn: false` and `codegen_enabled: false`; no Stage B/auto-spawn/codegen, not wired into `themis-build`; scheduler defaults unchanged | [`tests/auto-parallel/RESULTS.md`](../tests/auto-parallel/RESULTS.md) |
| Runtime task scheduler and R2/R3 limits | `cargo test -p themis-host-runtime` 152 passed; bounded worker pool, work stealing, join helping; task-30/task-32/task-42 R3 memory accounting (VM/post/dist exit 70/`DIST-ERR-RESOURCE`, host-runtime pressure/`try_reserve`); VM/post/dist 35/23/54 crate tests. Stage A opt-in report-only auto-parallelization analysis is separate (`tests/auto-parallel`); no Stage B/auto-spawn. Exact per-allocation tracking, post replay/task/report JSON, dist parsed buffers/temporary expressions, per-invocation overrides, real pressure tests and low-cap soak remain open. | [`tests/runtime-tasks/README.md`](../tests/runtime-tasks/README.md), [`docs/design/runtime-resource-manager.md`](design/runtime-resource-manager.md) |
| Runtime performance | `ALL 25 CHECKS PASS` deterministic checks, including stage0 in-process RSS watchdog arming/low-cap clean exit 70 and `perf_stage0_build_output_identity`; task-56 stage0 build 36.485 s → 19.759 s (1.85x) on the same v0.5.0 source with byte-identical object/IR/provenance/span/source-map, current `79a8e95` capture 20.387 s / 1.909 GB, selfhost compile 15.777 s (1.10x with opt2 archive, identical TIR); thin LTO evaluated and not adopted, PGO not run; production archive repeat-build byte-identical only in the recorded environment and archive bytes can vary across environments; baseline non-normative, excluded from hashes/provenance | [`tests/runtime-perf/RESULTS.md`](../tests/runtime-perf/RESULTS.md), [`tests/runtime-perf/BASELINE.md`](../tests/runtime-perf/BASELINE.md) |
| Self-contained backend subset | 13 target cases: 12 TIR targets plus one fail-closed unsupported case; 13 audited artifacts PASS (12 TIR-mode 66,560-byte images plus 1 16,640-byte template image); 12 target hashes; Themis-owned driver 13 cases (12 audited artifacts) with 12 byte-identical outputs; C0 source CLI 15 source cases (14 audited targets + 1 fail-closed record), clean-env compile/run, 0 source findings, driver 751,328 bytes; compile-only chain PASS with `complete=false`, full chain stops at C1→C2 `COMPILE-FAIL`; chain mock self-test 25/25; no C1/C2/C3 fixed point | [`tests/selfcontained/RESULTS.json`](../tests/selfcontained/RESULTS.json), [`tests/selfcontained/DRIVER-RESULTS.json`](../tests/selfcontained/DRIVER-RESULTS.json), [`tests/selfcontained/SOURCE-RESULTS.json`](../tests/selfcontained/SOURCE-RESULTS.json) |
| Self-containment audit toolkit | self-tests 45/45; target, driver and source artifacts PASS with 0 source findings; seed emitter/generator boundary expected FAIL (32 errors); chain verifier mock self-test 25/25 only (not C1/C2/C3 evidence); compile-only partial record (`complete=false`); no-argument wrapper runs the 45-check self-test | [`tests/selfcontained-audit/RESULTS.md`](../tests/selfcontained-audit/RESULTS.md) |
| Standard library | 367 of 367 fixtures pass (27 of 27 modules, 53 of 53 conformance IDs; THEMIS-STDLIB-001 0.0.9) | [`tests/stdlib/RESULTS.md`](../tests/stdlib/RESULTS.md) |

## Related entry points

- [Repository README](../README.md) — project overview, quickstart and the eight-section summary.
- [v0.6.0 release notes](releases/v0.6.0.md) — highlights, compatibility notes, limits and evidence for release set 0.6.0.
- [Examples](../examples/README.md) — the four example programs and their expected results.
- [Repository checks](../scripts/check-docs.py) — the documentation consistency checker (`python3 scripts/check-docs.py`).
