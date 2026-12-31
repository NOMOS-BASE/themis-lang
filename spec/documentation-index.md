# Themis Lang Documentation Index

**Document ID:** THEMIS-INDEX-001  
**Version:** 0.0.54  
**Release set:** Language 0.0.54, Architecture 0.0.54, Assurance 0.0.54, Translation 0.0.54  
**Date:** 31 December 2026  
**Status:** Documentation authority and compatibility index  
**Authority:** Document authority mapping, consolidated decision register, specification relationships, compatibility records and change-management rules

## 0. Document authority and conventions

This document is the Documentation Index of the Themis Lang normative specification set. It records which document is authoritative for which domain, the consolidated cross-document decision register, the relationships and dependencies between the specifications, and the compatibility and change-management rules. It does not define language semantics, the TIR schema, assurance statuses, evidence schemas, translator profiles or TCTL rules; those authorities belong to the owning specifications and are referenced here.

The normative terms MUST, MUST NOT, SHOULD, SHOULD NOT, MAY, DECIDED and OPEN have the meanings defined in [THEMIS-LANG-LDS-001 §0.1]. This specification is written in English. TCTL ([THEMIS-TRANSLATION-SPEC-001 §8]) applies to human-facing technical material; this specification follows TCTL terminology rules where practicable. A cross-reference to another document is written `[<Document ID> §<section>]`, with a version when the target is not the current release-set version.

Material that is not published in this repository does not define requirements.

## 1. Document inventory

The normative specification set consists of the six documents below. The repository paths are the official locations and match `README.md`.

| Document | Version | Document ID | Repository path | Authority |
|---|---:|---|---|---|
| Themis Language Design Specification | 0.0.54 | THEMIS-LANG-LDS-001 | `spec/language/themis-language-design-spec.md` | Source syntax, language semantics, types, memory, effects and concurrency |
| Themis Language and AI-Native Systems Architecture | 0.0.54 | THEMIS-ARCH-LANG-001 | `spec/architecture/themis-architecture-spec.md` | System components, compiler, TIR schema and canonicalization, runtime, agent protocol and implementation architecture |
| Themis Assurance Specification | 0.0.54 | THEMIS-ASSURANCE-SPEC-001 | `spec/assurance/themis-assurance-spec.md` | Verification obligations, assurance statuses, claims, evidence, TCB, assumptions and promotion policy |
| Themis Translation Specification | 0.0.54 | THEMIS-TRANSLATION-SPEC-001 | `spec/translation/themis-translation-spec.md` | Translator profiles, claim schemas, semantic mapping, TCTL, coverage rules, report provenance and human review workflow |
| Themis Lang Documentation Index | 0.0.54 | THEMIS-INDEX-001 | `spec/documentation-index.md` | Document authority mapping, consolidated decision register, specification relationships and compatibility rules |
| Themis Versioning Policy | 0.0.54 | THEMIS-VERSION-001 | `spec/compatibility/versioning-policy.md` | Versioning, bump rules, release tagging, changelog and deprecation policy |

Notes on the inventory:

- The canonical document name for `spec/documentation-index.md` in the specification set is "Documentation Index"; the heading of the earlier draft ("Themis Lang Documentation Set") is superseded by this document.
- Material that is not published in this repository does not define requirements.
- Decision recorded for this release: the Architecture Specification is placed at `spec/architecture/`. The merged [THEMIS-LANG-LDS-001 §21] lists this directory; the decision is recorded here because the earlier §21 layout proposal did not contain `spec/architecture/`.
- The paths of the six normative documents above match the repository layout proposal in [THEMIS-LANG-LDS-001 §21].

### 1.1 Companion artifacts required by the specifications

Companion artifacts are not part of the six-document inventory. Each is owned by a specification and is recorded here so that its location and status are traceable. A row marked draft is design input only and is not normative.

| Artifact | Required by | Owner | Location / status |
|---|---|---|---|
| V1 grammar artifact | [THEMIS-LANG-LDS-001 §3.4] | Language Design | `spec/grammar/` (published normative companion artifact: `spec/grammar/themis-grammar-v1.md`, EBNF `spec/grammar/themis-grammar-v1.ebnf`, lexer allowlist `spec/grammar/lexer-allowlist.json`, and the canonical format, diagnostics, conformance and grammar-reference files; Document ID THEMIS-GRAMMAR-001, version 0.0.38, grammar v1.1 part 2 with 111 keywords and the 13-token punctuation allowlist; selected candidate C2 `kw-record-delimited`; identifier naming policy and string escape form fixed by DR-LDS-O02 and DR-LDS-O03; DR-LDS-O01, DR-LDS-O05, DR-LDS-O06, DR-LDS-O10, DR-LDS-D04, DR-LDS-O07, DR-LDS-O08, DR-LDS-O09, DR-LDS-O13, DR-LDS-O14) |
| Diagnostics schema and code registry | [THEMIS-LANG-LDS-001 §13] | Language Design | `spec/diagnostics/` (published normative companion artifact: `spec/diagnostics/themis-diagnostics-registry.md`, machine-readable `spec/diagnostics/registry.json` and fixtures `spec/diagnostics/fixtures/`; Document ID THEMIS-DIAG-REG-001, version 0.0.5, diagnostics `schema_version` 1.2, registry version 0.0.5 with 121 codes across syntax 41, type 20, coherence 3, budget 5, monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6 and error 12; `TIR-CHANGE-CLASS-01` for the `LOAD-05` layout, export or signature change-class rule of DR-ARCH-D13; runtime-check diagnostic record shape, golden snapshot scheme, lossless LSP 3.17 and SARIF 2.1.0 adapter mapping; DR-LDS-D12) |
| TIR schema companion artifact | [THEMIS-ARCH-LANG-001 §7.1] | Architecture | `spec/tir/` (published normative artifact: `spec/tir/themis-tir-schema.md`, `spec/tir/themis-tir-schema.schema.json`, fixtures `spec/tir/fixtures/`, reference tool `scripts/tir_ref.py`; Document ID THEMIS-TIR-SCHEMA-001, schema version 0.0.8, canonical form version 0.0.8, 22 type kinds, 47 instruction kinds, 11 switch pattern kinds, 5 terminator kinds, 7 region kinds, the nine primitive instruction kinds `text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat` and `int_bitwise` of THEMIS-LANG-LDS-001 §4.5 and the optional `recursion_budget` metadata record of §4.6, fixtures TIR-01 to TIR-49 and negative TIR-N01 to TIR-N32 re-baselined under the 0.0.8 version tuple; DR-ARCH-D01 and DR-ARCH-D10) |
| VM bytecode format companion artifact | [THEMIS-ARCH-LANG-001 §8.2] | Architecture | `spec/bytecode/` (published normative companion artifact: `spec/bytecode/themis-bytecode.md`, `spec/bytecode/themis-bytecode.schema.json`, fixtures `spec/bytecode/fixtures/` (accept/reject samples, the debug-strip pair and `check-fixtures.py`); Document ID THEMIS-BYTECODE-001, version 0.0.1, format version 0.0.1, schema version 0.0.1, parts 1 and 2: container and section framing, closed typed stack-based instruction set and structured control flow, one-pass load-time validation, obligation facts with four-cell coverage markers, deterministic semantics, test IDs VM-VAL-01, VM-VAL-02, VM-GEN-01 and VM-OBJ-01; DR-ARCH-D02 and DR-ARCH-D29) |
| Apple ARM64 ABI profile and execution model companion artifact | [THEMIS-ARCH-LANG-001 §6.1; §6.2; §18; §19 Stage C] | Architecture | `spec/abi/` (published normative companion artifact: `spec/abi/themis-abi-arm64.md`, machine-readable record schemas `spec/abi/themis-abi-arm64.schema.json`; Document ID THEMIS-ABI-001, version 0.3.0, ABI profile version 0.0.1; AAPCS64 Apple ARM64 profile with register roles, parameter/result passing, stack and frame rules, the composite and HFA rules, the `x8` indirect result register and the Apple divergence rows; 22-kind TIR type-to-ABI mapping with record, tuple, array, sum-type and atomic layout; entry `_themis_main` with the exit-status rule, the host startup sequence (step 1b `_themis_rt_process_init` added at 0.3.0) and the closed host runtime symbol set of thirty-six symbols (the eight symbols of 0.0.1, the eight added at 0.1.0 for the standard library clusters of WP-22 to WP-25, the two added at 0.2.0 for `std.test.introspect`, and the eighteen added at 0.3.0 for the WP-23 system layer — `std.fs.file`, `std.fs.dir`, `std.os.process`, `std.crypto.random` — plus the `_themis_rt_capability_grant` grant-fetch symbol, with the `entry_grants` record `{capability_symbol_id, boundary, class, audit}` and the text argument convention `(ptr, len)`); trap and undefined-behaviour boundary with the runtime-check lowering and the native `themis.runtime_check.v1` record; one `themis.span_table.v1` feeding the DWARF 5 and ECMA-426 projections with the trace chain; `themis.build_provenance.v1` with the pinned toolchain values and the exact-pin rule; `themis.module_meta.v1`, symbol visibility under the deterministic identifier escaping rule of §3.3, dispatch slots and `themis.transform_record.v1`; assembly-level conformance suite `CMP-ABI-01` cases ABI-01 to ABI-25 with the `themis.abi_suite.v1` record (complete shape: `suite_hash` over canonical JSON, per-case `id` and `evidence_ref`); conformance IDs CMP-ABI-01, CMP-PROV-01, CMP-MAP-01 and LOAD-01; DR-ARCH-D11) |
| Preservation contract and TCB manifest companion artifact | [THEMIS-ARCH-LANG-001 §6.3; §19 Stage C; THEMIS-ASSURANCE-SPEC-001 §10; §11; §12] | Assurance and Architecture | `spec/preservation/` (published normative companion artifact: `spec/preservation/themis-preservation-and-tcb.md`, record schema `spec/preservation/themis-preservation-and-tcb.schema.json`, seed manifests `spec/preservation/tcb-manifest.development.json`, `spec/preservation/tcb-manifest.staging.json` and `spec/preservation/tcb-manifest.production.json`, and check tool `spec/preservation/check-preservation.py`; Document ID THEMIS-PRES-001, version 0.0.2, record schema version 1.0, defined-behaviour TIR subset DB-0.1 (closed terminators `return` and `cond_br`; `br`, block arguments and block parameters outside the subset); critical pass inventory P-01 to P-18 from TIR down to execution with the designated critical TIR-to-TIR pass `tir-opt`; record kinds `themis.preservation_contract.v1`, `themis.preservation_run.v1`, `themis.assumption_record.v1` and `themis.tcb_manifest.v1`; per-profile TCB manifest rules for development, staging and production, assumption records and manifest content hash rule; differential compiler fuzzing contract; conformance IDs PRES-01 to PRES-17; DR-ARCH-D05, DR-ASR-D06, DR-ASR-D17 and DR-TRL-D19) |
| TCTL terminology registry | [THEMIS-TRANSLATION-SPEC-001 §8.2] | Translation | `spec/tctl/terminology-registry.json` (published, `schema_version` 0.0.2; path, owner, versioning, changelog and deprecation fixed by record DR-TRL-D20) |
| Claim and evidence schema draft | [THEMIS-ASSURANCE-SPEC-001 §7; §8; §17.1] | Assurance | `docs/design/claim-evidence-schema-draft.md` (draft; not normative; canonical JSON serialization profile DECIDED (records DR-TRL-D19 and DR-TRL-D23); proof-carrying `status_basis` proof fields fixed by record DR-ASR-D17) |
| V1 package manifest and lock record schema | [THEMIS-ARCH-LANG-001 §13] | Architecture | `spec/packaging/` (published normative companion artifact: `spec/packaging/themis-package-manifest.md`, record schema `spec/packaging/themis-package-manifest.schema.json`, seed package `spec/packaging/example-package/` and seed evidence `spec/packaging/example-evidence/`, and check tool `spec/packaging/check-package.py`; Document ID THEMIS-PKG-001, version 0.0.1, record schema version 1.0; on-disk manifest `themis.manifest.json` and lock record `themis.lock.json` in ASCII canonical JSON; record kinds `themis.package_manifest.v1`, `themis.package_lock.v1`, `themis.package_provenance.v1`, `themis.reproducibility_report.v1`, `themis.resolver_determinism_report.v1`, `themis.package_yank.v1` and `themis.package_yank_index.v1`; digest record and package content hash rule; deterministic MVS resolver with resolver identity, version, policy and tie-break; yank rules; content-addressed immutable store layout; SLSA-style build provenance with the pinned LLVM and seed toolchain; reproducible build rule and reports; conformance IDs PKG-*; DR-ARCH-D09, DR-ARCH-D01, DR-ARCH-D11 and DR-TRL-D19) |
| Standard library companion artifact | [THEMIS-LANG-LDS-001 §11]; [THEMIS-ARCH-LANG-001 §14] | Language Design and Architecture | `spec/stdlib/` (published normative companion artifact: `spec/stdlib/themis-stdlib.md`; Document ID THEMIS-STDLIB-001, version 0.0.5, part 1 covering the six foundation clusters of WP-22: Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection; part 2 covering the three system-layer clusters of WP-23: Filesystem, Process and OS, Crypto; part 3 covering the three network-layer clusters of WP-24: Network transport, Network protocols, HTTP framework; part 4 covering the Agent SDK cluster of WP-25; common conventions for module ID, generation ID, versioned export table and the reloadable-unit rule of DR-ARCH-D13; module inventory of twenty-seven modules (nine foundation, three Filesystem, two Process and OS, two Crypto, three Network transport, three Network protocols, three HTTP framework, two Agent SDK); API surface requirements; closed error-code tables `STD-E-<AREA>-NN` with eighty codes; capability and effect rules, including the `filesystem` capability class, the non-attenuable `process_control` root grant with audit marker, the explicit entropy source of the Crypto cluster (the digest and keyed message authentication algorithm suite of `std.crypto.digest` is fixed to SHA-256 and HMAC-SHA-256 by record DR-LDS-D31), the attenuable `network` capability class declared on every network access and the default certificate verification of the TLS module, and the Agent SDK capability policy over the closed capability class and rights sets with a static compile and verification refusal and a runtime dispatch refusal; the seven network API MUST items of [THEMIS-LANG-LDS-001 §11] stated as MUST text with a fixture row each; the three Agent SDK components of [THEMIS-LANG-LDS-001 §11] (structured tools, typed inputs, capability policies) stated as MUST text with a fixture row each; the WP-25 refusal fixture for a tool call outside its capability policy; conformance IDs `STD-COR-01` to `STD-TST-03` (part 1), `STD-FS-01` to `STD-CRY-03` (part 2), `STD-NET-01` to `STD-HTT-05` (part 3) and `STD-AGT-01` to `STD-AGT-06` (part 4)) |
| Promotion policy schema and decision record | [THEMIS-ASSURANCE-SPEC-001 §17.1; §17.2] | Assurance | schema, audit store and the three graded promotion profiles DECIDED (records DR-ASR-D07 and DR-ASR-D08); schema fixed by [THEMIS-ASSURANCE-SPEC-001 §17.1] |
| TCB and assumption records per assurance profile | [THEMIS-ASSURANCE-SPEC-001 §11] | Assurance | composition per profile DECIDED (record DR-ASR-D06); manifest format and per-profile composition fixed by [THEMIS-ASSURANCE-SPEC-001 §11] |
| Documentation consistency check | [THEMIS-INDEX-001 §6; §7] | Documentation | `scripts/check-docs.py` (active; manifest and consistency rules extended by record DR-IDX-D28) |

### 1.2 Supporting documentation (non-normative)

The files below are supporting documentation. They are guidance, roadmap or design input. They are non-normative and do not define requirements; where a supporting document conflicts with a normative specification, the owning specification governs.

- `docs/documentation-style.md` — documentation style standard.
- `docs/repo-organization.md` — repository organization and change workflow.
- `docs/landing.md` — public landing page: what Themis Lang is, what can be read today, and where to start.
- `docs/feature-roadmap.md` — public feature roadmap in user language: V1 capabilities, open decisions and features outside V1, each with its source.
- `docs/technical-roadmap.md` — public technical roadmap: stage gates GATE-01 to GATE-12, decision gate counts and planning document links.
- `docs/plan/build-plan.md` — V1 build plan and stage gates.
- `docs/plan/verification-and-test-plan.md` — verification and test plan.
- `docs/plan/grammar-experiment-plan.md` — grammar and punctuation experiment plan.
- `docs/plan/open-decisions.md` — planning companion for the open decisions.
- `docs/plan/risk-register.md` — planning risk register.
- `docs/design/tir-schema-draft.md` — TIR schema design draft.
- `docs/design/claim-evidence-schema-draft.md` — claim and evidence schema design draft.
- `docs/design/language-design-brief.md` — language design brief.
- `docs/decisions/` — decision record registry. `docs/decisions/README.md` defines the record identifier, the machine-readable header, the record body and the closing procedure; `docs/decisions/DR-IDX-D18.md`, `DR-IDX-D25.md`, `DR-IDX-D26.md` and `DR-IDX-D27.md` are the records referenced by §3 (decision D-18, record DR-IDX-D18).
- `spec/grammar/` — published V1 grammar artifact (Document ID THEMIS-GRAMMAR-001, version 0.0.38, grammar v1.1 part 2): normative companion artifact for [THEMIS-LANG-LDS-001 §3.4], publishing the selected grammar candidate C2 `kw-record-delimited`, the 13-token punctuation allowlist, the canonical identifier naming policy, the string literal escape form, the canonical format, the diagnostic template list, the conformance suites and the grammar reference; closes L-05 and O-01 (record [DR-LDS-O01](../docs/decisions/DR-LDS-O01.md)) and fixes O-02 and O-03 (records [DR-LDS-O02](../docs/decisions/DR-LDS-O02.md) and [DR-LDS-O03](../docs/decisions/DR-LDS-O03.md)), publishes the ownership, memory, scope and atomic syntax of DR-LDS-O05, DR-LDS-O06, DR-LDS-O10 and DR-LDS-D04, and the effect, capability, error-model and boundary syntax of DR-LDS-O07, DR-LDS-O08, DR-LDS-O09, DR-LDS-O13 and DR-LDS-O14.
- `spec/tir/` — published TIR schema companion artifact (Document ID THEMIS-TIR-SCHEMA-001, schema version 0.0.8, canonical form version 0.0.8): normative artifact for [THEMIS-ARCH-LANG-001 §7.1], recorded as a normative companion artifact row in §1.1, with its closed-world JSON Schema (22 type kinds, 47 instruction kinds, 11 switch pattern kinds with recursive nested patterns including the Result/Option `ok`/`err`/`some`/`none` arms and the `payload` instruction, 5 terminator kinds, 7 region kinds, Stage B lifetime/region, scope/task, atomic, effect, capability, error-model, failure_path, runtime_check_ids and coverage constructs of grammar v1.1, required `path_id` on propagate/convert, required `failure_path` on err/none arms, the per-function coverage triple `{effects, capabilities, regions}` and the per-function `low_level` marker, the nine primitive instruction kinds of THEMIS-LANG-LDS-001 §4.5 typed by TIR schema §1.6.4, and the optional `recursion_budget` metadata record of THEMIS-LANG-LDS-001 §4.6), golden fixtures TIR-01 to TIR-49, negative fixtures TIR-N01 to TIR-N32, re-baselined expected digests and reference tool.
- `spec/abi/` — published Apple ARM64 ABI profile and execution model companion artifact (Document ID THEMIS-ABI-001, version 0.3.0, ABI profile version 0.0.1): normative companion artifact for [THEMIS-ARCH-LANG-001 §6.1, §6.2, §18 and §19 Stage C], recorded as a normative companion artifact row in §1.1 and fixed by [DR-ARCH-D11](../docs/decisions/DR-ARCH-D11.md). It publishes the Apple ARM64 ABI profile (AAPCS64 with the Apple platform divergences: `x18` reserved, frame record rule, no red zone, 16-byte stack alignment, variadic exclusion, Mach-O `_` symbol naming), the 22-kind TIR type-to-ABI mapping (scalars, fat values, handles, record/tuple/array layout, sum-type tag and payload layout, slice, linear, atomic and function pointer), the entry point `_themis_main` with the exit-status mapping and the closed host runtime symbol set (thirty-six symbols: the eight of 0.0.1, `_themis_rt_clock_monotonic`, `_themis_rt_clock_wall`, `_themis_rt_log_write`, `_themis_rt_task_spawn`, `_themis_rt_task_join`, `_themis_rt_task_cancel`, `_themis_rt_task_checkpoint` and `_themis_rt_module_meta` added at 0.1.0 for the standard library clusters of WP-22 to WP-25, `_themis_rt_module_meta_self` and `_themis_rt_module_meta_value` added at 0.2.0 for the module introspection of `std.test.introspect` (THEMIS-STDLIB-001 §7.2), and the seventeen WP-23 system-layer symbols of `std.fs.file`, `std.fs.dir`, `std.os.process` and `std.crypto.random` plus `_themis_rt_capability_grant` added at 0.3.0 (THEMIS-STDLIB-001 §8, §9, §10)), the startup sequence with step 1b `_themis_rt_process_init` and the `entry_grants` record `{capability_symbol_id, boundary, class, audit}` provisioned for program and library objects alike, the text argument convention `(ptr, len)`, the trap and undefined-behaviour boundary (the UB list, the runtime-check lowering rules and the native `themis.runtime_check.v1` record), one `themis.span_table.v1` source-span table feeding both the DWARF 5 and the ECMA-426 source-map projections, the `themis.build_provenance.v1` record with the pinned toolchain values and the exact `major.minor.patch` pin rule, the `themis.module_meta.v1` module metadata with symbol visibility under the deterministic identifier escaping rule (bytes outside `[A-Za-z0-9]` encoded as `_xHH`, segments joined by `__`, injective) and dispatch slots, the `themis.transform_record.v1` transformation record, the assembly-level conformance suite `CMP-ABI-01` (cases ABI-01 to ABI-25, `themis.abi_suite.v1` output record with `suite_hash` over canonical JSON and per-case `evidence_ref`) and the conformance IDs `CMP-ABI-01`, `CMP-PROV-01`, `CMP-MAP-01` and `LOAD-01`, with the JSON schema `spec/abi/themis-abi-arm64.schema.json`.
- `spec/preservation/` — published preservation contract and TCB manifest companion artifact (Document ID THEMIS-PRES-001, version 0.0.2, record schema version 1.0): normative companion artifact for [THEMIS-ARCH-LANG-001 §6.3, §19 Stage C] and [THEMIS-ASSURANCE-SPEC-001 §10, §11, §12], fixed by [DR-ARCH-D05](../docs/decisions/DR-ARCH-D05.md) (D-05) and [DR-ASR-D06](../docs/decisions/DR-ASR-D06.md) (D-06), recorded as a normative companion artifact row in §1.1. It publishes the critical pass inventory for the pipeline from TIR down to execution (P-01 to P-18) with the designated critical TIR-to-TIR pass `tir-opt`, the per-pass preservation contract record `themis.preservation_contract.v1` with mandatory differential execution on the defined-behaviour TIR subset `DB-0.1` (closed terminators `return` and `cond_br`, no block arguments and no block parameters; `br`, `switch`, `unreachable` outside the subset), the preservation run record `themis.preservation_run.v1`, the differential compiler fuzzing contract restricted to the subset generator and bounded mutations, the assumption record `themis.assumption_record.v1`, the per-profile TCB manifest record `themis.tcb_manifest.v1` for development, staging and production with the D-06 base members, profile rules and manifest content hash rule, the JSON Schema `spec/preservation/themis-preservation-and-tcb.schema.json`, the three seed manifests and the check tool `spec/preservation/check-preservation.py`.
- `spec/packaging/` — published package manifest, lock record, content-addressed store, build provenance and reproducibility companion artifact (Document ID THEMIS-PKG-001, version 0.0.1, record schema version 1.0): normative companion artifact for [THEMIS-ARCH-LANG-001 §13], fixed by [DR-ARCH-D09](../docs/decisions/DR-ARCH-D09.md) (D-09) and consuming [DR-ARCH-D01](../docs/decisions/DR-ARCH-D01.md), [DR-ARCH-D11](../docs/decisions/DR-ARCH-D11.md) and [DR-TRL-D19](../docs/decisions/DR-TRL-D19.md), recorded as a normative companion artifact row in §1.1. It publishes the on-disk file names and encoding decision (authored manifest `themis.manifest.json` and machine-generated committed lock `themis.lock.json`, ASCII canonical JSON under `jcs-rfc8785-1`, with TOML and extensionless lock files rejected), the digest record and package content hash rule, the manifest record `themis.package_manifest.v1` with `schema_version` separate from package SemVer, the closed caret and exact dependency requirement grammar and the `store` and `local_path` source kinds, the lock record `themis.package_lock.v1` with resolver identity, version, policy `mvs` and the fixed tie-break over the exact resolved build list, the yank record `themis.package_yank.v1` and yank index with the rule that a yank hides from new resolutions while an existing pin resolves with a warning, the content-addressed immutable store layout, the SLSA-style package provenance record `themis.package_provenance.v1` with builder, recipe version and commands, exact LLVM pin with the pinned toolchain values, seed compiler identity and minimum version, input and output digest records and the reserved `attestation` field, the reproducible build rule with the `themis.reproducibility_report.v1` and `themis.resolver_determinism_report.v1` evidence records, the closed error and warning code table, the JSON Schema `spec/packaging/themis-package-manifest.schema.json`, the seed package `spec/packaging/example-package/`, the seed evidence `spec/packaging/example-evidence/` and the check tool `spec/packaging/check-package.py`.
- `spec/diagnostics/` — published diagnostics schema and code registry companion artifact (Document ID THEMIS-DIAG-REG-001, version 0.0.5): normative artifact for [THEMIS-LANG-LDS-001 §13], recorded as a normative companion artifact row in §1.1, with the versioned diagnostics schema (schema_version 1.2), the closed severity and category enumerations (13 categories), the additive-only 121-code registry (registry version 0.0.5, adding `TIR-CHANGE-CLASS-01` for the DR-ARCH-D13 `LOAD-05` change-class rule) and the conformance-ID to code map (record [DR-LDS-D12](../docs/decisions/DR-LDS-D12.md)).
- `spec/stdlib/` — published standard library companion artifact (Document ID THEMIS-STDLIB-001, version 0.0.5, parts 1, 2, 3 and 4): normative companion artifact for [THEMIS-LANG-LDS-001 §11] and [THEMIS-ARCH-LANG-001 §14], recorded as a normative companion artifact row in §1.1 and fixed in the reloadable-unit rule by [DR-ARCH-D13](../docs/decisions/DR-ARCH-D13.md). It publishes the common conventions for every standard-library module (stable module ID, generation ID, versioned export table and the reloadable-unit rule, module and API naming, the closed `STD-E-<AREA>-NN` error-code namespace, capability and effect declaration, conformance IDs `STD-<AREA>-NN` and the fixture rule of at least one positive, one negative and one reloadable-unit fixture per module against `LOAD-01` to `LOAD-05`), the six foundation clusters of WP-22 (Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection) with a module inventory of nine modules (`std.core.types`, `std.core.collections`, `std.mem.allocator`, `std.mem.region`, `std.sync.atomic`, `std.sync.task`, `std.time.clock`, `std.log.trace`, `std.test.introspect`) and conformance IDs `STD-COR-01` to `STD-TST-03`, the three system-layer clusters of WP-23 (Filesystem, Process and OS, Crypto) with seven modules (`std.fs.path`, `std.fs.file`, `std.fs.dir`, `std.os.process`, `std.os.system`, `std.crypto.digest`, `std.crypto.random`), closed error-code tables from `STD-E-COR-01` to `STD-E-CRY-05`, the explicit capability requirements of the system-layer modules and conformance IDs `STD-FS-01` to `STD-CRY-03`, the three network-layer clusters of WP-24 (Network transport, Network protocols, HTTP framework) with nine modules (`std.net.socket`, `std.net.tls`, `std.net.dns`, `std.proto.http`, `std.proto.websocket`, `std.proto.codec`, `std.http.router`, `std.http.middleware`, `std.http.server`), the `network` capability class on every network access, closed error-code tables from `STD-E-NET-01` to `STD-E-HTT-10`, the seven network API MUST items of [THEMIS-LANG-LDS-001 §11] stated as MUST text with a fixture row each and mapped in §11.6, and conformance IDs `STD-NET-01` to `STD-HTT-05`, and the Agent SDK cluster of WP-25 (Agent SDK) with two modules (`std.agent.tool`, `std.agent.policy`), the capability policy over the closed capability class and rights sets with a static compile and verification refusal and a runtime dispatch refusal `STD-E-AGT-08`, the WP-25 refusal fixture for a tool call outside its capability policy, closed error-code tables from `STD-E-AGT-01` to `STD-E-AGT-11`, the three Agent SDK components of [THEMIS-LANG-LDS-001 §11] (structured tools, typed inputs, capability policies) stated as MUST text with a fixture row each and mapped in §14.6, and conformance IDs `STD-AGT-01` to `STD-AGT-06`; the digest and keyed message authentication algorithm suite of §10 is fixed to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) by record [DR-LDS-D31](../docs/decisions/DR-LDS-D31.md).
- `spec/bytecode/` — published VM bytecode format companion artifact (Document ID THEMIS-BYTECODE-001, version 0.0.1, format version 0.0.1, schema version 0.0.1): normative companion artifact for [THEMIS-ARCH-LANG-001 §8.2] fixed by D-02 (record [DR-ARCH-D02](../docs/decisions/DR-ARCH-D02.md)), recorded as a normative companion artifact row in §1.1, with the closed v0.0.1 container (magic, version fields, length-delimited sections, closed section tag registry, reject rules and their stable `BV-*` error codes), the strippable debug section, the typed stack-based instruction set with structured control flow, the one-pass load-time validation algorithm, the obligation facts with four-cell coverage markers (partial and out-of-fragment analysis is never recorded as absent), the deterministic semantics, the JSON Schema surface and the conformance test IDs VM-VAL-01, VM-VAL-02, VM-GEN-01 and VM-OBJ-01; bytecode is the carrier of the dynamic tier L4 and the verified VM interpreter is execution tier 0 (D-29, record [DR-ARCH-D29](../docs/decisions/DR-ARCH-D29.md)).

## 2. Locked direction

- Primary author, reader and maintainer of source: AI agents.
- Human readability of source is not required.
- Canonical textual source: ASCII-only in V1.
- Exotic Unicode glyphs, decorative operators and symbol-heavy shorthand are prohibited.
- Ordinary ASCII structural punctuation is allowed where required for deterministic grammar.
- Exact punctuation allowlist and V1 grammar: DECIDED by record [DR-LDS-O01](../docs/decisions/DR-LDS-O01.md) and published under `spec/grammar/` (THEMIS-GRAMMAR-001); the Stage 0 selection is provisional on syntax-surface metrics pending semantic verification under O-15.
- Canonical identifier naming policy (flat lower_snake_case for every identifier) and text literal escape form (`u{HEX}`): DECIDED by records [DR-LDS-O02](../docs/decisions/DR-LDS-O02.md) and [DR-LDS-O03](../docs/decisions/DR-LDS-O03.md) and recorded in the grammar artifact under `spec/grammar/`.
- Canonical semantic authority: versioned TIR.
- Human review: read-only translators backed by semantic facts and assurance evidence.
- Verification: static-first.
- Runtime checks are supplemental and explicit.
- Runtime checks cannot replace mandatory static rejection or proof obligations.
- Translator is not verifier and cannot authorize deployment.
- Promotion is controlled by an independent policy engine.
- TCTL applies to specifications, diagnostics and human-facing reports, not ANS source syntax.
- Single consolidated cross-document decision register: §3 of this document; language-domain decision values remain owned by [THEMIS-LANG-LDS-001 §18].
- Runtime evolution: hot-load, hot-reload and hot-swap are required from the start and all three levels belong to V1 (D-13, record [DR-ARCH-D13](../docs/decisions/DR-ARCH-D13.md); [THEMIS-ARCH-LANG-001 §18, §19]).

## 3. Decision register

This register consolidates the decided and open decisions recorded across the specification set. The `Status` column uses `DECIDED` or `OPEN` as defined in [THEMIS-LANG-LDS-001 §0.1]. No status or value in this register changes a decision recorded in an owning specification. The `Reference` column identifies the owning section for each row.

Language-domain rows L-01 to L-20 reproduce the values of [THEMIS-LANG-LDS-001 §18] without change; [THEMIS-LANG-LDS-001 §18] remains the language-domain decision register. Cross-domain rows X-01 to X-13 and open rows O-01 to O-15, D-01 to D-31 are consolidated from the owning specifications and from the open decisions of the earlier Index draft.

### 3.1 Language-domain decisions

| ID | Decision | Status | Owner spec | Reference |
|---|---|---|---|---|
| L-01 | Primary audience: AI agents | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-01] |
| L-02 | Human readability of source not required | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-02] |
| L-03 | Source character set: ASCII-only in V1 | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-03] |
| L-04 | Exotic Unicode syntax: prohibited | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-04] |
| L-05 | Exact punctuation allowlist: 13-token ASCII set `( ) { } , : = -> . [ ] < >` | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-05; §3.2; §19.1]; record DR-LDS-O01 |
| L-06 | Canonical representation: versioned TIR | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-06; §15] |
| L-07 | Native backend: LLVM bootstrap | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-07; THEMIS-ARCH-LANG-001 §6.1] |
| L-08 | Execution model: native primary, verified VM for dynamic execution and isolation | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-08; THEMIS-ARCH-LANG-001 §8] |
| L-09 | Memory model: ownership, borrowing, regions and explicit allocators | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-09; §6] |
| L-10 | Garbage collection: no tracing GC | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-10] |
| L-11 | Generics: monomorphization | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-11; §5.1] |
| L-12 | Error model: explicit Result and Option | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-12; §7.1] |
| L-13 | Syntax philosophy: hybrid semantics; surface grammar optimized for agents | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-13; §3] |
| L-14 | Type system: strong and static | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-14; §4.1] |
| L-15 | Type inference: compile-time | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-15; §4.2] |
| L-16 | Mutability: immutable by default | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-16; §4.3] |
| L-17 | Effects: explicit effect system | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-17; §8.1] |
| L-18 | Low-level programming: allowed | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-18; §6.3] |
| L-19 | General unsafe escape hatch: prohibited for application code | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-19; §6.5] |
| L-20 | TCTL: applies to technical language and review output, not ANS | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §18 L-20; §14] |

### 3.2 Cross-domain decisions

| ID | Decision | Status | Owner spec | Reference |
|---|---|---|---|---|
| X-01 | Initial platform: macOS on Apple Silicon ARM64 | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §18] |
| X-02 | Package management: local packages and deterministic resolution first; remote package registry deferred | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §13; §18] |
| X-03 | TIR schema has one normative definition; the versioned companion artifact is published under `spec/tir/`; publication and version-bump procedure decided by D-10 (record DR-ARCH-D10) | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §7.1]; record DR-ARCH-D10 |
| X-04 | Verification is static-first; runtime checks are supplemental and explicit and cannot replace mandatory static rejection or proof obligations | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ASSURANCE-SPEC-001 §5] |
| X-05 | Promotion is controlled by an independent policy engine; the default promotion policy is fail-closed | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ASSURANCE-SPEC-001 §17; §17.1; §17.2] |
| X-06 | A translator is not a verifier, is not a policy engine and cannot authorize deployment; a translator report is not verification evidence | DECIDED | THEMIS-TRANSLATION-SPEC-001 | [THEMIS-TRANSLATION-SPEC-001 §0; §2; §3; THEMIS-ASSURANCE-SPEC-001 §0] |
| X-07 | Each property and claim carries one of eight distinct assurance statuses; statuses are not collapsed into a generic pass state | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ASSURANCE-SPEC-001 §4] |
| X-08 | Architecture Specification repository location: `spec/architecture/` | DECIDED | THEMIS-INDEX-001 | [THEMIS-INDEX-001 §1; THEMIS-LANG-LDS-001 §21] (decision recorded in this Index) |
| X-09 | The Documentation Index records the authoritative cross-document authority mapping and compatibility rules; it does not redefine another specification's authority | DECIDED | THEMIS-INDEX-001 | [THEMIS-INDEX-001 §0; §5; THEMIS-LANG-LDS-001 §0.2] |
| X-10 | Canonical TIR is the single semantic authority consumed by compiler, verifier, optimizer and translators | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §3.2; §7; THEMIS-LANG-LDS-001 §15] |
| X-11 | Release set for this documentation cycle: Language 0.0.1, Architecture 0.0.1, Assurance 0.0.1, Translation 0.0.1, with Documentation Index 0.0.1 | DECIDED | THEMIS-INDEX-001 | [THEMIS-INDEX-001 header; §6] |
| X-12 | Working material that is not published in this repository is non-normative and does not define requirements | DECIDED | THEMIS-INDEX-001 | [THEMIS-INDEX-001 §1; THEMIS-LANG-LDS-001 §21] |
| X-13 | Versioning follows Semantic Versioning 2.0.0: every versioned artifact starts at 0.0.1 and remains below 1.0.0 until the project owner approves 1.0.0 (see [THEMIS-VERSION-001]) | DECIDED | THEMIS-VERSION-001 | [THEMIS-VERSION-001 §2; §3] |

### 3.3 Open decisions: language domain

| ID | Decision | Status | Owner spec | Reference |
|---|---|---|---|---|
| O-01 | Complete source grammar: candidate C2 `kw-record-delimited`, published under `spec/grammar/` | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §3.4; §19.1]; record DR-LDS-O01 |
| O-02 | Canonical identifier naming policy: flat lower_snake_case for every identifier | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §3.2; §19.1]; record DR-LDS-O02 |
| O-03 | Text literal escape form for non-ASCII content under the ASCII-only source policy: u{HEX} | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §3.2; §19.1]; record DR-LDS-O03 |
| O-04 | Trait/interface and coherence model | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §4.1; §5.2; §19.1]; record DR-LDS-O04 |
| O-05 | Lifetime syntax | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §6.4; §6.6; §19.1]; record DR-LDS-O05 |
| O-06 | Region and allocator syntax | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §6.4; §19.1]; record DR-LDS-O06 |
| O-07 | Result propagation syntax | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §7.2; §19.1]; record DR-LDS-O07 |
| O-08 | Error conversion mechanism (interface/trait constraint or explicit conversion table) | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §7.2; §19.1]; record DR-LDS-O08 |
| O-09 | Panic and termination semantics | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §7.2; §19.1]; record DR-LDS-O09 |
| O-10 | Async and task syntax | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §10; §19.1]; record DR-LDS-O10 |
| O-11 | Compile-time evaluation limits | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §4.2; §5.2; §19.1]; record DR-LDS-O11 |
| O-12 | Generic specialization limits and the numeric specialization or code-size cap | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §5.1; §5.2; §19.1]; record DR-LDS-O12 |
| O-13 | Capability grant, attenuation and revocation model | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §8.2; §19.1]; record DR-LDS-O13 |
| O-14 | V1 supported subset feature list | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §19.1; THEMIS-ARCH-LANG-001 §23.1 OD-05; THEMIS-ASSURANCE-SPEC-001 §21 O-7]; record DR-LDS-O14 |
| O-15 | Agent benchmark pass thresholds: metric set, corpus, seeds and baseline | OPEN | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §19.1] |

### 3.4 Open decisions: architecture, assurance, translation and cross-document

| ID | Decision | Status | Owner spec | Reference |
|---|---|---|---|---|
| D-01 | TIR canonical serialization format and hash algorithm | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §23.1 OD-01; §7.1; §7.2; THEMIS-ASSURANCE-SPEC-001 §21 O-1; THEMIS-LANG-LDS-001 §19.2]; record DR-ARCH-D01 |
| D-02 | Themis VM bytecode format | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-LANG-LDS-001 §19.2; THEMIS-ARCH-LANG-001 §8.2; §8.3]; record DR-ARCH-D02 |
| D-03 | Division of static obligations between compiler checks and independent verifier checks | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ARCH-LANG-001 §23.1 OD-02; THEMIS-ASSURANCE-SPEC-001 §21 O-2; §5.2]; record DR-ASR-D03 |
| D-04 | V1 memory model, atomic ordering set and verified concurrency subset | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-LANG-LDS-001 §6.2; §10; §19.2; THEMIS-ARCH-LANG-001 §23.1 OD-03; THEMIS-ASSURANCE-SPEC-001 §21 O-3]; record DR-LDS-D04 |
| D-05 | Preservation mechanism for critical compiler passes (translation validation or differential execution) and resulting TCB composition | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §23.1 OD-04; §6.3; THEMIS-ASSURANCE-SPEC-001 §21 O-10; §10; §11]; record DR-ARCH-D05 |
| D-06 | Exact TCB composition for each assurance profile | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ASSURANCE-SPEC-001 §21 O-4; §11; §12; THEMIS-INDEX-001 §7]; record DR-ASR-D06 |
| D-07 | Detailed promotion profiles for development, staging and production | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ASSURANCE-SPEC-001 §21 O-5; §17.2; THEMIS-INDEX-001 §7]; record DR-ASR-D07 |
| D-08 | Machine-readable promotion policy schema, decision record schema and audit location | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ARCH-LANG-001 §23.1 OD-07; THEMIS-ASSURANCE-SPEC-001 §21 O-6; §17.1]; record DR-ASR-D08 |
| D-09 | On-disk schema of the V1 package manifest and lock record | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §23.1 OD-06; §13]; record DR-ARCH-D09 |
| D-10 | Publication and version-bump procedure for the TIR schema companion artifact | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §23.1 OD-08; §7.1]; record DR-ARCH-D10 |
| D-11 | Compiler host language, bootstrap strategy, pinned LLVM toolchain version, source-map emission and ARM64 macOS ABI details | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §23.1 OD-09; §6.1; THEMIS-LANG-LDS-001 §19.2]; record DR-ARCH-D11 |
| D-12 | Diagnostic schema ownership, versioned diagnostic code registry and severity and category enumerations | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-ARCH-LANG-001 §23.1 OD-11; THEMIS-LANG-LDS-001 §19.2; §13]; record DR-LDS-D12 |
| D-13 | Standard-library cluster delivery scope and runtime-evolution levels relative to the V1 implementation profile | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-LANG-LDS-001 §19.2; THEMIS-ARCH-LANG-001 §11; §18; §19]; record DR-ARCH-D13 |
| D-14 | Rule IDs for `not_applicable` applicability rules and the registry that issues them | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ASSURANCE-SPEC-001 §21 O-11; §4.1; §4.2]; record DR-ASR-D14 |
| D-15 | Mutation-score pass threshold | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ASSURANCE-SPEC-001 §21 O-8; §8; §15; §17.1; §20 item 11]; record DR-ASR-D15 |
| D-16 | Definition of error-path coverage for assurance domain 9 | DECIDED | THEMIS-LANG-LDS-001 | [THEMIS-ASSURANCE-SPEC-001 §21 O-9; §6]; record DR-ASR-D16 |
| D-17 | Formal proof logic and proof object format | DECIDED | THEMIS-ASSURANCE-SPEC-001 | [THEMIS-ASSURANCE-SPEC-001 §4; §11; THEMIS-INDEX-001 §7]; record DR-ASR-D17 |
| D-18 | Machine-readable format and storage location of decision records | DECIDED | THEMIS-INDEX-001 | [THEMIS-LANG-LDS-001 §19.2; THEMIS-INDEX-001 §7]; record DR-IDX-D18 |
| D-19 | Serialization format and exact encoding of the claim, report, TCTL finding, diff and review schemas | DECIDED | THEMIS-TRANSLATION-SPEC-001 | [THEMIS-TRANSLATION-SPEC-001 §15; §5; §5.2; §8.4; §10; §12; §13]; record DR-TRL-D19 |
| D-20 | TCTL terminology registry path, owner and versioning convention | DECIDED | THEMIS-TRANSLATION-SPEC-001 | [THEMIS-TRANSLATION-SPEC-001 §15; §8.2; THEMIS-VERSION-001 §5.1]; record DR-TRL-D20 |
| D-21 | Review granularity (per report or per claim) and reopening of prior review decisions on a new revision | DECIDED | THEMIS-TRANSLATION-SPEC-001 | [THEMIS-TRANSLATION-SPEC-001 §15; §13]; record DR-TRL-D21 |
| D-22 | Presentation of large reports: summary views, pagination and claim limits for reviewers | DECIDED | THEMIS-TRANSLATION-SPEC-001 | [THEMIS-TRANSLATION-SPEC-001 §15]; record DR-TRL-D22 |
| D-23 | Representation of evidence that cannot be retrieved versus evidence that does not exist | DECIDED | THEMIS-TRANSLATION-SPEC-001 | [THEMIS-TRANSLATION-SPEC-001 §15; §5.3; §7]; record DR-TRL-D23 |
| D-24 | Translator model selection and deterministic rendering strategy | DECIDED | THEMIS-TRANSLATION-SPEC-001 | [THEMIS-TRANSLATION-SPEC-001 §3; §12; THEMIS-INDEX-001 §7]; record DR-TRL-D24 |
| D-25 | Alignment of the definition of the eight assurance statuses in other documents with [THEMIS-INDEX-001 §4] | DECIDED | THEMIS-INDEX-001 | [THEMIS-ASSURANCE-SPEC-001 §21 O-12]; record DR-IDX-D25 |
| D-26 | Version-bump and compatibility-record convention for the specification set | DECIDED | THEMIS-INDEX-001 | [THEMIS-INDEX-001 §6; §11]; record DR-IDX-D26 |
| D-27 | Acceptance criteria and approver for the documentation set itself | DECIDED | THEMIS-INDEX-001 | [THEMIS-INDEX-001 §7]; record DR-IDX-D27 |
| D-28 | Automated manifest and consistency check for the specification set | DECIDED | THEMIS-INDEX-001 | [THEMIS-INDEX-001 §6; §7]; record DR-IDX-D28 |
| D-29 | Two-tier execution at the change-frequency boundary: AOT native for L0–L3, validated bytecode on the verified VM interpreter (tier 0) for the dynamic tier L4 | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §8.1; §8.2; §8.3; §18; §19]; record DR-ARCH-D29 |
| D-30 | Generation-scoped arena lifetime: the reachability registry is the only release gate, runtime ownership and reference-count promotion is prohibited | DECIDED | THEMIS-ARCH-LANG-001 | [THEMIS-ARCH-LANG-001 §9; §11.3; THEMIS-LANG-LDS-001 §6.4]; record DR-ARCH-D30 |
| D-31 | Cryptographic digest and keyed message authentication of `std.crypto.digest`: SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) as the V1 algorithm suite, module stays pure source | DECIDED | THEMIS-STDLIB-001 | [THEMIS-STDLIB-001 §10.2; §10.5; THEMIS-LANG-LDS-001 §11]; record DR-LDS-D31 |

## 4. Assurance vocabulary

The eight assurance statuses are defined solely by [THEMIS-ASSURANCE-SPEC-001 §4]. The table below is a verbatim quotation of the status table in [THEMIS-ASSURANCE-SPEC-001 §4]; the owning specification remains the sole authority. No status may be paraphrased or silently upgraded, and a report MUST NOT collapse these statuses into a generic pass state.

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

## 5. Specification relationships and cross-document authority

### 5.1 Ownership

The table below records the authority mapping of the specification set. Each row restates the authority stated by the owning specification and [THEMIS-LANG-LDS-001 §0.2]; the owning specification remains the source of its own authority definition.

| Specification | Document ID | Owns |
|---|---|---|
| Language Design | THEMIS-LANG-LDS-001 | ANS lexical and grammar rules, type system, generic semantics, ownership, borrowing and memory rules, error semantics, effects and capabilities, concurrency semantics and language-level guarantees |
| Architecture | THEMIS-ARCH-LANG-001 | System architecture, compiler architecture, the TIR schema and its canonicalization, execution, runtime evolution and the agent tool protocol |
| Assurance | THEMIS-ASSURANCE-SPEC-001 | Verification obligations, assurance statuses, claim and evidence model, evidence dependency, trusted computing base, assumptions, static and runtime check classification and promotion policy |
| Translation | THEMIS-TRANSLATION-SPEC-001 | Translator profiles, claim schemas and claim classes, semantic mapping, TCTL terminology and writing rules, coverage and omission rules, report provenance and human review workflow |
| Documentation Index | THEMIS-INDEX-001 | Document authority mapping, consolidated decision register, specification relationships, compatibility records and change-management rules |
| Versioning Policy | THEMIS-VERSION-001 | Versioning, bump rules, release tagging, changelog and deprecation policy |

### 5.2 Dependency and consumption relationships

- **Language Design → TIR.** The Language Design Specification defines the language semantics and requires canonical TIR as the semantic authority ([THEMIS-LANG-LDS-001 §15]). The TIR schema, its serialization and its canonicalization are owned by the Architecture Specification ([THEMIS-ARCH-LANG-001 §7.1]). TIR is the single semantic authority consumed by compiler, verifier, optimizer and translators ([THEMIS-ARCH-LANG-001 §3.2]).
- **Architecture → Assurance and Translation.** The Architecture Specification references the Assurance Specification as the authority for assurance statuses, obligations, claim model, evidence model, TCB, assumptions and promotion policy ([THEMIS-ARCH-LANG-001 §15]), and references the Translation Specification as the authority for translator profiles, claim schemas, TCTL, coverage, report provenance and human review workflow ([THEMIS-ARCH-LANG-001 §16]). The Architecture Specification does not define those contents.
- **Assurance → Language Design and Architecture.** The Assurance Specification defines verification obligations over language semantics and consumes canonical TIR as its verification input. Assurance claims and evidence bind to a source revision and a `tir_hash`; the TIR canonical serialization and hash algorithm are owned by the Architecture Specification and are decided by D-01 (record DR-ARCH-D01) ([THEMIS-ASSURANCE-SPEC-001 §7; §8; §21 O-1]).
- **Translation → TIR and Assurance.** Every translator profile consumes canonical TIR-derived semantic facts (the `agent_projection` of [THEMIS-ARCH-LANG-001 §7.3]) and assurance evidence. A translator is not a verifier, compiler, policy engine or source of truth, MUST NOT parse ANS as its semantic authority, MUST NOT change a claim status and MUST NOT authorize deployment. It uses the eight assurance statuses from [THEMIS-ASSURANCE-SPEC-001 §4] and does not redefine them ([THEMIS-TRANSLATION-SPEC-001 §0; §2; §3; §5]).
- **Documentation Index → all.** This Index records the authority mapping, the consolidated decision register and compatibility rules. It does not define language semantics, the TIR schema, assurance statuses, evidence schemas, translator profiles or TCTL rules, and it does not redefine the authority of another specification.
- **Versioning Policy ↔ specifications.** [THEMIS-VERSION-001] defines the version number format, bump rules, release tagging, changelog, compatibility-record and deprecation rules for versioned Themis Lang artifacts. It applies to the specifications without changing their authority in §5.1: the release-set versions are listed in §1, decision D-26 is DECIDED (record DR-IDX-D26) and decision D-10 is DECIDED (record DR-ARCH-D10), and a change to the version-bump or compatibility-record convention requires a revision under §6.

### 5.3 Precedence when documents overlap

Where two documents appear to address the same topic, each document governs its own authority as stated in §5.1 and [THEMIS-LANG-LDS-001 §0.2]:

- TIR schema, serialization and canonicalization: [THEMIS-ARCH-LANG-001 §7.1].
- Assurance statuses: [THEMIS-ASSURANCE-SPEC-001 §4]; §4 of this Index is a verbatim quotation only.
- Language-domain decision values: [THEMIS-LANG-LDS-001 §18].
- Translator profiles, claim schemas, TCTL and report schemas: [THEMIS-TRANSLATION-SPEC-001].
- Cross-document authority mapping, consolidated decisions and compatibility: this Index (§1, §3, §5, §6).

A specification MUST NOT silently redefine another specification's authority.

## 6. Change management

A change to source syntax or language semantics requires:

- Language Specification update.
- Grammar and semantic conformance tests.
- TIR compatibility review.
- Assurance impact analysis.
- Translator mapping impact analysis.

A change to verification meaning, assurance status or promotion criteria requires:

- Assurance Specification update.
- Evidence schema migration where needed.
- Verifier conformance tests.
- Translator compatibility update.

A change to human-facing claims, translator profiles, TCTL or report schemas requires:

- Translation Specification update.
- Claim validation tests.
- TCTL registry update where needed.

A change to component boundaries, compiler pipeline, TIR schema or canonical serialization, runtime lifecycle or agent APIs requires:

- Architecture Specification update.
- Interface and integration tests.
- Compatibility review against all affected specifications.
- When the TIR schema, canonical serialization or hash algorithm changes: review of the Assurance claim and evidence model, the Translation claim and report schemas, and the TIR hash compatibility tests.

A cross-domain change MUST update all affected documents and compatibility records. The change record MUST name the affected acceptance criteria and conformance test IDs, MUST update affected cross-references and Decision Register entries, and MUST add a revision-history entry to every changed document. No document may silently redefine another document's authority.

Version bumps and compatibility records follow [THEMIS-VERSION-001] and the convention recorded in D-26 (record DR-IDX-D26): while the release-set version is below 1.0.0, an incompatible change increments MINOR and resets PATCH to zero, a compatible change increments PATCH, and version 1.0.0 requires written project owner approval. A release-set version has a compatibility record in [CHANGELOG.md](../CHANGELOG.md) and an annotated Git tag `v<version>`; the repository has no root `VERSION` file.

Decision records are stored in the decision registry `docs/decisions/` (record DR-IDX-D18), whose conventions are defined in `docs/decisions/README.md`. The approver role for a decision record and for the gate conformance record is the single role `maintainer` (record DR-IDX-D27); QA produces gate evidence independently and the project owner keeps the override.

## 7. Open decisions

The authoritative open-decision register is the set of `OPEN` rows in §3 (O-01 to O-15 and D-01 to D-31). The following decisions are intentionally not frozen in this release:

- Language semantics: agent benchmark pass thresholds ([THEMIS-LANG-LDS-001 §19.1]). Decisions L-05 (exact punctuation allowlist) and O-01 (complete source grammar) are DECIDED and recorded in `docs/decisions/` (record DR-LDS-O01); the grammar artifact is published under `spec/grammar/` (THEMIS-GRAMMAR-001) and the selection is provisional Stage 0 syntax-only pending semantic verification under O-15. Decisions O-02 (canonical identifier naming policy, flat lower_snake_case) and O-03 (text literal escape form, u{HEX}) are DECIDED and recorded in `docs/decisions/` (records DR-LDS-O02 and DR-LDS-O03). Decisions O-04 (coherence), O-05 (lifetime syntax), O-06 (region and allocator syntax), O-07 (result propagation syntax), O-08 (error conversion mechanism), O-09 (panic and termination semantics), O-10 (task syntax and structured scope), O-11 (compile-time evaluation limits), O-12 (generic caps), O-13 (capability grant, attenuation and revocation), O-14 (V1 supported subset), D-04 (memory model, atomic ordering set and verified concurrency subset) and D-12 (diagnostics schema, registry and enumerations) are DECIDED and recorded in `docs/decisions/` (records DR-LDS-O04, DR-LDS-O05, DR-LDS-O06, DR-LDS-O07, DR-LDS-O08, DR-LDS-O09, DR-LDS-O10, DR-LDS-O11, DR-LDS-O12, DR-LDS-O13, DR-LDS-O14, DR-LDS-D04 and DR-LDS-D12).
- Architecture: TIR serialization format and hash algorithm, compiler host language and bootstrap, V1 memory model and atomic ordering set, verified concurrency subset, package manifest and lock record schema, TIR schema companion artifact version-bump procedure, V1 standard-library and runtime-evolution scope ([THEMIS-ARCH-LANG-001 §23.1]). Decisions D-01 (TIR serialization and hash algorithm), D-02 (VM bytecode format), D-05 (preservation mechanism and TCB composition), D-09 (package manifest and lock record schema), D-10 (TIR schema publication and bump procedure), D-11 (compiler host language and bootstrap), D-13 (V1 standard-library and runtime-evolution scope), D-29 (two-tier execution at the change-frequency boundary) and D-30 (generation-scoped arena lifetime, the reachability registry as the only release gate and no runtime ownership or reference-count promotion) are DECIDED and recorded in `docs/decisions/` (records DR-ARCH-D01, DR-ARCH-D02, DR-ARCH-D05, DR-ARCH-D09, DR-ARCH-D10, DR-ARCH-D11, DR-ARCH-D13, DR-ARCH-D29 and DR-ARCH-D30). Decision D-31 (cryptographic digest and keyed message authentication of `std.crypto.digest`: SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) as the V1 algorithm suite, module stays pure source) is DECIDED and recorded in `docs/decisions/` (record DR-LDS-D31).
- Assurance: no assurance-owner row remains OPEN; the open items of [THEMIS-ASSURANCE-SPEC-001 §21] that remain are owned by Architecture (O-1), Language Design (O-3, O-7) and the Documentation Index (O-12). Decisions D-03 (compiler and verifier obligation division), D-06 (TCB composition per assurance profile), D-07 (graded promotion profiles), D-08 (policy schema, decision record, audit store and signing), D-14 (versioned applicability-rule registry), D-15 (per-profile and per-domain mutation thresholds), D-16 (error-path coverage definition) and D-17 (proof logic, proof-object format and proof-carrying split) are DECIDED and recorded in `docs/decisions/` (records DR-ASR-D03, DR-ASR-D06, DR-ASR-D07, DR-ASR-D08, DR-ASR-D14, DR-ASR-D15, DR-ASR-D16 and DR-ASR-D17).
- Translation: no translation-owner row remains OPEN. Decisions D-19 (canonical JSON serialization profile), D-20 (TCTL terminology registry path, owner, versioning, changelog, deprecation and validator test), D-21 (claim-level review unit and reopening), D-22 (summary-first report with stable pagination), D-23 (three-state evidence retrieval vocabulary) and D-24 (deterministic renderer and mechanical TCTL validation) are DECIDED and recorded in `docs/decisions/` (records DR-TRL-D19, DR-TRL-D20, DR-TRL-D21, DR-TRL-D22, DR-TRL-D23 and DR-TRL-D24).
- Cross-document: automated manifest and consistency check (D-28). Decisions D-18, D-25, D-26, D-27 and D-28 are DECIDED and recorded in `docs/decisions/`.

Each open decision requires alternatives, experiments, conformance tests, risk analysis and a recorded decision. Each open decision MUST have a decision record containing: a stable decision record ID; competing alternatives; test corpus; agent task benchmark; parser/compiler/verifier implementation cost; correctness analysis stated as a proof, a static analysis or a test observation with its scope; an evidence link and conformance test IDs; and the owning specification and the §20 items the decision blocks ([THEMIS-LANG-LDS-001 §19.3]).

## 8. Implementation priority

The technical implementation sequence is owned by [THEMIS-ARCH-LANG-001 §19] (Stage 0 to Stage F). The priority list below is the documentation-level summary and references the owning stages; where this list and [THEMIS-ARCH-LANG-001 §19] differ in detail, [THEMIS-ARCH-LANG-001 §19] is the authoritative technical order.

The recommended priority order is:

1. Freeze the assurance vocabulary and mandatory static obligations ([THEMIS-ASSURANCE-SPEC-001 §4; §5]). Freezing the vocabulary and the eight statuses does not depend on the TIR serialization format (D-01); evidence schemas that bind a `tir_hash` MUST NOT be frozen before D-01 closes.
2. Define the minimal semantic subset and canonical TIR, including TIR canonical serialization and hash input when D-01 closes ([THEMIS-LANG-LDS-001 §19.1; §15]; [THEMIS-ARCH-LANG-001 §7]; Stage 0 and Stage A).
3. Prototype competing agent-native grammars and measure agent task performance ([THEMIS-LANG-LDS-001 §3.4]; [THEMIS-ARCH-LANG-001 §19 Stage 0]).
4. Implement parser, type checker and TIR canonicalizer (Stage A).
5. Implement the independent verifier for the supported subset (Stage B).
6. Implement the LLVM bootstrap backend (Stage C).
7. Implement typed agent APIs and semantic diff (Stage D).
8. Implement translator claim schema and TCTL validation (Stage E).
9. Implement the fail-closed promotion gate (Stage E).
10. Expand runtime evolution and recovery (Stage F).

The implementation is completion-driven, not calendar-driven. Unsupported features must be explicitly reported rather than silently approximated.

## 9. Final design position

Themis is not a conventional human-first language with AI assistance. It is an agent-native programming and software assurance system.

The core model is:

**Agents author. The compiler defines executable artifacts. The verifier establishes bounded claims. Translators explain evidence. Policy controls promotion.**

Humans do not need to read source, but they must be able to inspect what is known, what is assumed, what is unverified and why a system is or is not permitted to run.

## 10. Changes in this version

Changes in version 0.0.54 (PATCH, compatible; TIR schema additive MINOR 0.0.7 to 0.0.8):

- THEMIS-LANG-LDS-001 §4.5 adds the predeclared core functions for the V1 language prerequisites of BP-Q-11: `text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat`, `int_xor`, `int_and`, `int_or`, `int_not`, `int_shl` and `int_shr`. They are predeclared functions of the core prelude written with the existing call syntax, so the grammar artifact stays at version 0.0.38 unchanged (no production, keyword, punctuation token or canonical rule); the text and bytes primitives are byte-oriented, an out-of-range index or an invalid slice range is `Option` absence `none`, the four allocating functions take the explicit allocator argument and an enclosing `region` or `arena` block (DR-LDS-O06), and the six bitwise functions wrap over 64-bit two's-complement patterns with the shift count reduced modulo 64 and an arithmetic right shift; the design choices and reopening conditions are recorded in §4.5.
- THEMIS-LANG-LDS-001 §4.6 documents bounded iteration as function recursion with a declared, overridable recursion depth budget recorded in canonical TIR module metadata under `recursion_budget` `{limit, source}` (provisional default 1024 active frames); exhaustion fails closed as a `resource_exhaustion` panic (DR-LDS-O09) reported by a `resource_quota` runtime check with `panic_record` failure behavior; no loop construct, keyword or instruction kind is added.
- Republished the TIR schema companion artifact at schema version 0.0.8 and canonical form version 0.0.8 under `spec/tir/` (Document ID THEMIS-TIR-SCHEMA-001): nine primitive instruction kinds (`text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat` and `int_bitwise` with closed `op` set `xor`, `and`, `or`, `not`, `shl`, `shr`; 47 instruction kinds) typed by §1.6.4, the optional `recursion_budget` metadata record, the migration record from 0.0.7 to 0.0.8, and all 49 positive and 32 negative fixtures re-baselined under the 0.0.8 version tuple with `expected-tir-hashes.json`.
- Updated the §1.1 TIR schema companion artifact row and the `spec/tir/` entry in §1.2 to schema version 0.0.8, canonical form version 0.0.8, 47 instruction kinds, the nine primitive instruction kinds and the `recursion_budget` metadata record; updated §7.
- Addressed build plan item BP-Q-11 in `docs/plan/build-plan.md` (version 0.0.19): the LDS and TIR language prerequisite specifications are published at release set 0.0.54 and the language prerequisite cards `STD-LANG-PRIM-TIR` and `STD-LANG-PRIM-COMP` follow; the item stays open until those cards land.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.54; aligned the headers of the six specification documents to 0.0.54.
- The decision register still counts 78 DECIDED and 1 OPEN rows (O-15); no decision row, decision value or decision status changed and no decision record is added (no OPEN decision is touched; consistent with the prior TIR schema publications 0.0.2 to 0.0.7 under DR-ARCH-D10 the change record is the artifact revision-history row, the CHANGELOG compatibility record and this §10 entry).

Changes in version 0.0.53 (PATCH, compatible):

- Closed decision D-31 in §3 with record [DR-LDS-D31](../docs/decisions/DR-LDS-D31.md) and added the record identifier to its `Reference` cell: the cryptographic hash and keyed message authentication primitives of `std.crypto.digest` are fixed for V1 to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104), with a closed primitive selector, a key acceptance range of 0 to 64 bytes, a 32-byte tag, constant-time tag comparison and the error-code mapping of THEMIS-STDLIB-001 §10.3; FNV-1a-64 is rejected because a non-cryptographic checksum MUST NOT back a cryptographic hash claim; the module stays pure source with no host symbol and no capability value; the language prerequisite for byte-slice access, integer bitwise operations and bounded iteration is recorded as the build plan open item `BP-Q-11`.
- Republished the standard library companion artifact at version 0.0.5 under `spec/stdlib/` (Document ID THEMIS-STDLIB-001): additive algorithm traceability in §10.2, §10.5, §15 and the revision history; no MUST text, module ID, error code or conformance ID changed.
- Updated the §1.1 standard library companion artifact row and the `spec/stdlib/` entry in §1.2 to artifact version 0.0.5 and the algorithm suite fixed by record DR-LDS-D31; updated §7.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.53; aligned the headers of the six specification documents to 0.0.53.
- The decision register now counts 78 DECIDED and 1 OPEN rows (O-15).

Changes in version 0.0.52 (PATCH, compatible):

- Republished the Apple ARM64 ABI profile and execution model companion artifact at version 0.3.0 under `spec/abi/` (Document ID THEMIS-ABI-001, ABI profile version 0.0.1, record schema `spec/abi/themis-abi-arm64.schema.json`): a MINOR bump under §9.1 that extends the closed host runtime symbol set of §3.4 from eighteen to thirty-six symbols with the seventeen WP-23 system-layer symbols (`_themis_rt_fs_open`, `_themis_rt_fs_read`, `_themis_rt_fs_write`, `_themis_rt_fs_seek`, `_themis_rt_fs_stat`, `_themis_rt_fs_close`, `_themis_rt_fs_dir_open`, `_themis_rt_fs_dir_next`, `_themis_rt_fs_dir_create`, `_themis_rt_fs_dir_remove` for `std.fs.file` and `std.fs.dir`; `_themis_rt_process_init`, `_themis_rt_process_arg_count`, `_themis_rt_process_args`, `_themis_rt_process_env`, `_themis_rt_process_identity`, `_themis_rt_process_terminate` for `std.os.process`; `_themis_rt_random` for `std.crypto.random`, traced to THEMIS-STDLIB-001 §8, §9 and §10) and the enabling `_themis_rt_capability_grant` grant-fetch symbol; added startup step 1b `_themis_rt_process_init(argc, argv)` to §3.2 between `_themis_rt_init` and `_themis_main` with the same failure handling (stderr line, exit 125) and the unchanged `_themis_main` and exit-status rule; reconciled the `entry_grants` record of §3.5 and §7.1 to the closed `{capability_symbol_id, boundary, class, audit}` (dropped `handle_register`), provisioned by `_themis_rt_init` for any program or library object that declares an exported capability grant, with `audit` required `true` for non-attenuable classes; stated the text argument convention (a `Text` host-symbol argument is passed as two i64 registers `(ptr, len)`, manifest schema 0.0.2); aligned the `ABI-24` expected observation and recorded limitation 3 to step 1b; schema title 0.3.0 and `entry_grants` item shape updated; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed, the ABI profile version remains 0.0.1 and no new decision record is opened.
- Updated the §1.1 Apple ARM64 ABI profile row and the `spec/abi/` entry in §1.2 to artifact version 0.3.0, the thirty-six-symbol host runtime set, step 1b and the reconciled `entry_grants` record; updated §10 and §11 revision history.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.52; aligned the headers of the six specification documents to 0.0.52.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.51 (PATCH, compatible):

- Republished the Apple ARM64 ABI profile and execution model companion artifact at version 0.2.0 under `spec/abi/` (Document ID THEMIS-ABI-001, ABI profile version 0.0.1, record schema `spec/abi/themis-abi-arm64.schema.json`): a MINOR bump under §9.1 that extends the closed host runtime symbol set of §3.4 from sixteen to eighteen symbols with `_themis_rt_module_meta_self` (copy the `themis.module_meta.v1` bytes of the module registered by the most recent `_themis_rt_init` call into a caller buffer; returns the byte length, or 0 when no module is registered, `out_ptr` is 0, or `out_cap` is smaller than the record) and `_themis_rt_module_meta_value` (scalar field accessor: field 1 is the FNV-1a-64 hash of the UTF-8 `module_id` string, field 2 the same hash of the UTF-8 `generation_id` string, field 3 the export count, field 4 the metadata record byte length; returns `-1` for an unknown field or when no module is registered), both traced to `std.test.introspect` (THEMIS-STDLIB-001 §7.2, `spec/stdlib/themis-stdlib.md`); the extended table keeps the closed-set discipline (a native artifact MUST NOT reference a symbol outside the table and the set may grow only by a further MINOR version); no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed, the ABI profile version remains 0.0.1 and no new decision record is opened.
- Updated the §1.1 Apple ARM64 ABI profile row and the `spec/abi/` entry in §1.2 to artifact version 0.2.0 and the eighteen-symbol host runtime set; updated §10 and §11 revision history.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.51; aligned the headers of the six specification documents to 0.0.51.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.50 (PATCH, compatible):

- Republished the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (THEMIS-DIAG-REG-001, version 0.0.5): additive registry change (registry version 0.0.4 to 0.0.5) that adds one `tir` code, `TIR-CHANGE-CLASS-01`, for the `LOAD-05` change-class rule of [DR-ARCH-D13](../docs/decisions/DR-ARCH-D13.md) and [spec/stdlib/themis-stdlib.md §1.5](stdlib/themis-stdlib.md): two TIR documents of the same `module_id` that differ in a layout, export or signature change class are rejected by the verifier, while a body-only change is allowed; remediation is never `MachineApplicable`. The registry now lists 121 codes across the same 13 categories (syntax 41, type 20, coherence 3, budget 5, monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6, error 12); the diagnostics `schema_version` stays `1.2` and no existing code, category member or meaning changed. The code sits in the existing category `tir` rather than a new `VER-` family because the verifier already emits `tir` registry codes (`TIR-18`, `TIR-21`, `TIR-22`) and no `VER-` prefix exists in the registry (`spec/diagnostics/themis-diagnostics-registry.md` §3.9). The `spec/diagnostics/` entry in §1.2 records the same version and the new code.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).
- Updated the §1.1 diagnostics row and the `spec/diagnostics/` entry in §1.2; updated §10 and §11 revision history.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.50; aligned the headers of the six specification documents to 0.0.50.

Changes in version 0.0.49 (PATCH, compatible):

- Republished the Apple ARM64 ABI profile and execution model companion artifact at version 0.1.0 under `spec/abi/` (Document ID THEMIS-ABI-001, ABI profile version 0.0.1, record schema `spec/abi/themis-abi-arm64.schema.json`): a MINOR bump under §9.1 that extends the closed host runtime symbol set of §3.4 from eight to sixteen symbols with `_themis_rt_clock_monotonic`, `_themis_rt_clock_wall`, `_themis_rt_log_write`, `_themis_rt_task_spawn`, `_themis_rt_task_join`, `_themis_rt_task_cancel`, `_themis_rt_task_checkpoint` and `_themis_rt_module_meta`, traced to `spec/stdlib/themis-stdlib.md` §4, §5, §6 and §7 (THEMIS-STDLIB-001); the extended table keeps the closed-set discipline (a native artifact MUST NOT reference a symbol outside the table and the set may grow only by a further MINOR version); no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed, the ABI profile version remains 0.0.1 and no new decision record is opened.
- Updated the §1.1 Apple ARM64 ABI profile row and the `spec/abi/` entry in §1.2 to artifact version 0.1.0 and the sixteen-symbol host runtime set; updated §10 and §11 revision history.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.49; aligned the headers of the six specification documents to 0.0.49.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.48 (PATCH, compatible):

- Published part 4 of the standard library companion artifact under `spec/stdlib/` (Document ID THEMIS-STDLIB-001, version 0.0.4, parts 1, 2, 3 and 4): the Agent SDK cluster of WP-25 of the build plan (Agent SDK) with two new modules (`std.agent.tool`, `std.agent.policy`), closed error-code tables `STD-E-AGT-01` to `STD-E-AGT-11` (eleven new codes), explicit capability and effect requirements (a capability policy over the closed capability class and rights sets of grammar v1.1 with a static compile and verification refusal under DR-LDS-O13 and a runtime dispatch refusal returning `STD-E-AGT-08`; no ambient authority; the structured task scope and explicit limits of DR-LDS-O10), typed input validation returning `Result` without panic and explicit input size and length bounds, and conformance IDs `STD-AGT-01` to `STD-AGT-06` (six new IDs), including the WP-25 refusal fixture for a tool call outside its capability policy; the three components of the Agent SDK line of [THEMIS-LANG-LDS-001 §11] (structured tools, typed inputs, capability policies) are stated as MUST text with at least one fixture row each and mapped in §14.6; a scope guard distinguishes the Agent SDK cluster from the compiler agent interface of [THEMIS-ARCH-LANG-001 §5.1]; the artifact now covers all thirteen clusters of [THEMIS-ARCH-LANG-001 §14] with twenty-seven modules, eighty error codes and fifty-three conformance IDs; GATE-13 still does not pass because no module or fixture exists in code; no machine-readable schema file or check tool in part 4.
- Updated the §1.1 standard library companion artifact row and the `spec/stdlib/` entry in §1.2; updated §10 and §11 revision history.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.48; aligned the headers of the six specification documents to 0.0.48.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.47 (PATCH, compatible):

- Published part 3 of the standard library companion artifact under `spec/stdlib/` (Document ID THEMIS-STDLIB-001, version 0.0.3, parts 1, 2 and 3): the three network-layer clusters of WP-24 of the build plan (Network transport, Network protocols, HTTP framework) with nine new modules (`std.net.socket`, `std.net.tls`, `std.net.dns`, `std.proto.http`, `std.proto.websocket`, `std.proto.codec`, `std.http.router`, `std.http.middleware`, `std.http.server`), closed error-code tables `STD-E-NET-01` to `STD-E-HTT-10` (thirty new codes), explicit capability and effect requirements (a `network` capability class declared on every network access, attenuable under DR-LDS-O13, with rights from the closed grammar v1.1 rights set; an explicit entropy source with the `random` effect for TLS; an explicit trust anchor parameter with certificate verification by default and an explicit opt-in to disable it; the pure routing, middleware and codec modules requiring no capability), and conformance IDs `STD-NET-01` to `STD-HTT-05` (fifteen new IDs); the seven network API MUST items of [THEMIS-LANG-LDS-001 §11] (streaming, cancellation, timeouts, pooling, body limits, certificate verification by default, graceful shutdown) are stated as MUST text with at least one fixture row each and mapped in §11.6; HTTP is stated as a standard-library capability; the artifact now carries twenty-five modules, sixty-nine error codes and forty-seven conformance IDs; the Agent SDK cluster of WP-25 is left to part 4; no machine-readable schema file or check tool in part 3.
- Updated the §1.1 standard library companion artifact row and the `spec/stdlib/` entry in §1.2; updated §10 and §11 revision history.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.47; aligned the headers of the six specification documents to 0.0.47.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.46 (PATCH, compatible):

- Published part 2 of the standard library companion artifact under `spec/stdlib/` (Document ID THEMIS-STDLIB-001, version 0.0.2, parts 1 and 2): the three system-layer clusters of WP-23 of the build plan (Filesystem, Process and OS, Crypto) with seven new modules (`std.fs.path`, `std.fs.file`, `std.fs.dir`, `std.os.process`, `std.os.system`, `std.crypto.digest`, `std.crypto.random`), closed error-code tables `STD-E-FS-01` to `STD-E-CRY-05` (seventeen new codes), explicit capability and effect requirements (a `filesystem` capability class with attenuation and lexical revocation; a non-attenuable `process_control` root grant with audit marker and the V1 macOS Apple Silicon ARM64 profile limit; an explicit entropy source with the `random` effect and design choices that fix no algorithm), and conformance IDs `STD-FS-01` to `STD-CRY-03` (eleven new IDs); the artifact now carries sixteen modules, thirty-nine error codes and thirty-two conformance IDs; the negative fixture expectations of the four part-1 codes `STD-E-COR-02`, `STD-E-MEM-01`, `STD-E-SYN-02` and `STD-E-SYN-05` are completed; the four clusters of WP-24 and WP-25 are left to later parts; no machine-readable schema file or check tool in part 2.
- Updated the §1.1 standard library companion artifact row and the `spec/stdlib/` entry in §1.2; updated §11 revision history.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.46; aligned the headers of the six specification documents to 0.0.46.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.45 (PATCH, compatible):

- Published part 1 of the standard library companion artifact under `spec/stdlib/` (Document ID THEMIS-STDLIB-001, version 0.0.1): the six foundation clusters of WP-22 of the build plan (Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection), the common conventions for every standard-library module (stable module ID, generation ID, versioned export table and the reloadable-unit rule of DR-ARCH-D13, module and API naming, the closed `STD-E-<AREA>-NN` error-code namespace, capability and effect declaration, conformance IDs `STD-<AREA>-NN` and the fixture rule of at least one positive, one negative and one reloadable-unit fixture per module against `LOAD-01` to `LOAD-05`), a module inventory of nine modules (`std.core.types`, `std.core.collections`, `std.mem.allocator`, `std.mem.region`, `std.sync.atomic`, `std.sync.task`, `std.time.clock`, `std.log.trace`, `std.test.introspect`), API surface requirements traced to [THEMIS-LANG-LDS-001 §11] and [THEMIS-ARCH-LANG-001 §14], closed error-code tables and conformance IDs `STD-COR-01` to `STD-TST-03`; the seven clusters of WP-23, WP-24 and WP-25 are left to later parts of the artifact; no machine-readable schema file or check tool in part 1.
- Added the companion artifact row in §1.1 and the `spec/stdlib/` entry in §1.2.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.45; aligned the headers of the six specification documents to 0.0.45.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.44 (PATCH, compatible):

- Republished the Apple ARM64 ABI profile and execution model companion artifact at version 0.0.2 (`spec/abi/themis-abi-arm64.md`, ABI profile version 0.0.1, record schema `spec/abi/themis-abi-arm64.schema.json`) with the deterministic identifier escaping rule of §3.3: the name grammar that required identifiers to consist only of `[A-Za-z0-9_]` and rejected any other module is replaced by the total function `esc` (bytes outside `[A-Za-z0-9]` emitted as `_xHH` lowercase hex, segments joined by `__`, literal symbol prefixes unescaped), which is injective, keeps every emitted symbol inside `[A-Za-z0-9_]` and rejects no identifier for its characters; the symbol templates of §3.3, §5.1, §6.2 and §7.1 and the `ABI-18` expected observation follow the escaped names; the examples table covers `pkg.c1` and `pkg.c1/fn#2`; the `themis_const` local constant row is added; the schema `symbol_native` pattern is `^[A-Za-z_][A-Za-z0-9_]*$`; the §8.3 `themis.abi_suite.v1` rules are completed (id format `ABI-NN`, `evidence_ref` `<artifact-path>#<locator>`, validation against the schema `abi_suite` definition, `suite_hash` over `jcs-rfc8785-1` canonical JSON without `suite_hash`, no dropped or skipped case); §9.3 item 7 records the `themis-llvm` 0.0.1 divergence from the escaping rule; §9.1 states the PATCH-correction class; ABI profile version remains 0.0.1.
- Republished the preservation contract and TCB manifest companion artifact at version 0.0.2 (`spec/preservation/themis-preservation-and-tcb.md`, record schema version 1.0) with DB-0.1 aligned to the executable subset of bytecode 0.0.1: §5.1 terminators are the closed pair `return` and `cond_br` over blocks that carry no block arguments and no block parameters; §5.3 names `br`, `switch`, `unreachable`, block arguments and block parameters as outside the subset; §5.4 states that a gate classifying such a document as inside DB-0.1 violates `PRES-04`. No record kind, field, manifest rule or subset identifier changed.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.44; aligned the headers of the six specification documents to 0.0.44.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.43 (PATCH, compatible):

- Published the package manifest, lock record, content-addressed store, build provenance and reproducible build companion artifact under `spec/packaging/` (Document ID THEMIS-PKG-001, version 0.0.1, record schema version 1.0, fixed by DR-ARCH-D09 and consuming DR-ARCH-D01, DR-ARCH-D11 and DR-TRL-D19): the on-disk file names and encoding decision (`themis.manifest.json` for the authored manifest, `themis.lock.json` for the machine-generated committed lock, ASCII canonical JSON under `jcs-rfc8785-1`, with `themis.toml` and extensionless lock files rejected); the versioned digest record `{canonicalization_version, hash_algorithm, digest}` shared with DR-ARCH-D01 and the package content hash rule over the sorted content tree with no timestamps or host paths; the manifest record `themis.package_manifest.v1` with `schema_version` separate from package SemVer, package name and SemVer, `source_revision` shared with TIR, `content_hash`, dependency entries with the closed caret and exact requirement grammar and the `store` and `local_path` source kinds, targets, capability requirements, license and policy metadata, and provenance binding; the lock record `themis.package_lock.v1` with `resolver` identity, version, policy `mvs` and the fixed tie-break, the resolved build list of exact pins with content hash records, source and yank status, and the `root` manifest hash; the deterministic MVS selection rule and tie-break; the yank record `themis.package_yank.v1` and yank index `themis.package_yank_index.v1` with the rule that a yank hides from new resolutions, an existing lock pin resolves with warning `PKG-WARN-YANKED-PIN` and the artifact is not deleted; the content-addressed immutable store layout keyed by the digest record; the SLSA-style package provenance record `themis.package_provenance.v1` with builder, recipe version and commands, the exact `major.minor.patch` LLVM pin with the pinned toolchain values, seed compiler identity and minimum version, input and output artifact digest records, manifest and lock hashes, `source_date_epoch`, excluded `recorded_at`, `reproducible` flag and the reserved `attestation` field; the reproducibility rule and the `themis.reproducibility_report.v1` and `themis.resolver_determinism_report.v1` evidence records; the closed error and warning code table, the JSON Schema `spec/packaging/themis-package-manifest.schema.json`, the seed package `spec/packaging/example-package/`, the seed evidence `spec/packaging/example-evidence/` and the check tool `spec/packaging/check-package.py`.
- Added the companion artifact row in §1.1 and the `spec/packaging/` entry in §1.2.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.43; aligned the headers of the six specification documents to 0.0.43.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.42 (PATCH, compatible):

- Published the preservation contract and trusted computing base manifest companion artifact under `spec/preservation/` (Document ID THEMIS-PRES-001, version 0.0.1, record schema version 1.0, fixed by DR-ARCH-D05 and DR-ASR-D06) with the record schema `spec/preservation/themis-preservation-and-tcb.schema.json` and three seed manifests `spec/preservation/tcb-manifest.development.json`, `spec/preservation/tcb-manifest.staging.json` and `spec/preservation/tcb-manifest.production.json`: the critical pass inventory for the V1 pipeline from TIR down to execution (P-01 to P-18) with the designated critical TIR-to-TIR pass `tir-opt` and the TIR-to-LLVM lowering, enabled LLVM passes, bytecode decoder and validator, VM interpreter, canonical TIR decoder, independent verifier and runtime-evolution components classified with their preservation disposition; the per-pass preservation contract record `themis.preservation_contract.v1` with mandatory differential execution, optional bounded translation validation, and the rule that a pass without evidence is named in the TCB manifest and not promoted; the differential compiler fuzzing contract with a generator restricted to the defined-behaviour subset, bounded mutations and the `themis.preservation_run.v1` record carrying corpus, seeds, duration and defect count; the defined-behaviour TIR subset `DB-0.1` over `i64`, `bool` and `unit` with deterministic checked-arithmetic and call-depth traps; the TCB manifest record `themis.tcb_manifest.v1` with the D-06 base members, per-profile rules for development, staging and production, the `themis.assumption_record.v1` shape with provenance, review trigger or expiry, acceptance state and dependent claim IDs, and the manifest content hash rule over JCS canonical bytes; conformance IDs PRES-01 to PRES-17.
- Added the companion artifact row in §1.1 and the `spec/preservation/` entry in §1.2.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.42; aligned the headers of the six specification documents to 0.0.42.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.41 (PATCH, compatible):

- Published the Apple ARM64 ABI profile and execution model companion artifact under `spec/abi/` (Document ID THEMIS-ABI-001, version 0.0.1, ABI profile version 0.0.1, fixed by DR-ARCH-D11) with the record schema `spec/abi/themis-abi-arm64.schema.json` (draft 2020-12, 15 definitions for the five record kinds): the AAPCS64 Apple ARM64 profile (register roles, parameter and result passing with the independent integer and floating-point sequences, 16-byte stack alignment, frame record layout, no red zone, `x18` reserved, no variadic boundary, Mach-O `_` symbol naming, target triple `arm64-apple-macosx14.0.0` and data layout); the 22-kind TIR type-to-ABI mapping (scalars, `text`/`bytes`/`slice` fat values, allocator/region/arena/capability handles, record/tuple/array layout, sum-type tag-and-payload layout, `linear`, `atomic`, `borrow`, `fn`, `param`); the entry point `_themis_main` (`() -> i64`), the host startup sequence and exit-status rule, the symbol naming and visibility table and the closed host runtime symbol set; the trap and undefined-behaviour boundary (16 UB rows, runtime-check lowering rules, panic abort rule and the native `themis.runtime_check.v1` record); one `themis.span_table.v1` TIR source-span table feeding the DWARF 5 projection and the ECMA-426 version 3 source-map projection with the artifact-to-map-to-TIR-to-source trace chain; the `themis.build_provenance.v1` record with the pinned toolchain values (Apple clang 21.0.0 (clang-2100.5.3.3), rustc 1.101.0 seed) and the exact `major.minor.patch` pin rule; the `themis.module_meta.v1` module metadata, dispatch slots and `themis.transform_record.v1` transformation records; the assembly-level conformance suite `CMP-ABI-01` (cases ABI-01 to ABI-25, output record `themis.abi_suite.v1`) with the conformance IDs `CMP-ABI-01`, `CMP-PROV-01`, `CMP-MAP-01` and `LOAD-01`.
- Added the companion artifact row in §1.1 and the `spec/abi/` entry in §1.2.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.41; aligned the headers of the six specification documents to 0.0.41.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.40 (PATCH, compatible):

- Republished the TIR schema companion artifact at schema version 0.0.7 and canonical form version 0.0.7 under `spec/tir/` (Document ID THEMIS-TIR-SCHEMA-001) as the additive MINOR extension closing the seven TIR representation gaps of the Stage B conformance suites (WP-07, WP-08, WP-09 exit criteria): four Result/Option switch pattern kinds (`ok`, `err`, `some`, `none`; 11 pattern kinds) with optional `binding`, recursive nested Result/Option sub-patterns, scrutinee-type agreement and the `payload` instruction (38 instruction kinds); required `path_id` on `propagate` and `convert` and a required `failure_path` on every `err` and `none` arm, with the arm record and its propagate/convert node sharing one D-16 path id, one `conversion_relation_id` and the node value id; the per-function `coverage` triple `{effects, capabilities, regions}` with `incomplete` required for `low_level` functions (all three markers) and `dispatch` functions (`effects`, `capabilities`); the per-function `low_level` marker with `module.low_level` consistency; the `propagate` return rule aligned with DR-LDS-O07 and DR-LDS-O08; the borrow region rule admitting the `region_alloc`/`arena` handle of the same function (DR-LDS-O06); the clarifying note that only the closed eleven-name effect set is accepted (no legacy `io`, `state`, `heap`); new fixtures TIR-45 to TIR-49 and negative fixtures TIR-N29 to TIR-N32, all fixtures re-baselined under the 0.0.7 version tuple, reference tool rules and self-test extended.
- Updated the §1.1 companion-artifact row and the §1.2 entry for `spec/tir/`.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.40; aligned the headers of the six specification documents to 0.0.40.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.39 (PATCH, compatible):

- Republished the TIR schema companion artifact at schema version 0.0.6 and canonical form version 0.0.6 under `spec/tir/` (Document ID THEMIS-TIR-SCHEMA-001) as the additive MINOR Stage B extension for grammar v1.1: five new type kinds (22 total: `region`, `arena`, `capability`, `result`, `option`); optional `lifetime_params` on function, record, enum, trait, trait method and impl declarations; optional module `termination`, `low_level`, `runtime_checks` and `conversion_relations`; optional capability `class`, grant `audit`, function `runtime_check_ids`, coverage `obligations` and switch-arm `failure_path`; new `arena` and `task` region kinds with required scope `policy`, `timeout` and `cancel_token`; argument modifiers `region` and `cancel`; fifteen new instruction kinds (37 total); closed effect keyword set; fifteen Stage B fixtures TIR-37 to TIR-44 and negative fixtures TIR-N25 to TIR-N28, all fixtures re-baselined under the 0.0.6 version tuple, reference tool rules and self-test extended.
- Updated the §1.1 companion-artifact row and the §1.2 entry for `spec/tir/`.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.39; aligned the headers of the six specification documents to 0.0.39.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.38 (PATCH, compatible):

- Published grammar v1.1 part 2 under `spec/grammar/` (THEMIS-GRAMMAR-001, version 0.0.38): productions for explicit effect sets over the closed effect keyword set, the capability type, capability classes, the root-grant audit marker and capability attenuation (DR-LDS-O13, DR-LDS-O14), the `Result` and `Option` builtin types, the postfix `propagate` keyword, the `convert_to` conversion expression and the three panic classes (DR-LDS-O07, DR-LDS-O08, DR-LDS-O09), and the module-level `termination abort|unwind?` boundary clause (DR-LDS-O09); 27 keywords added (111 total), 13 punctuation tokens unchanged, 9 new syntax diagnostic templates (41 total) and the canonical rules and conformance fixture plan for the new productions.
- Republished the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (THEMIS-DIAG-REG-001, version 0.0.4): schema version 1.2 (MINOR additive from 1.1) adds seven closed `category` members (`ownership`, `borrow`, `region`, `scope`, `effect`, `capability`, `error`), registry version 0.0.4 with 120 codes (syntax 41, type 20, coherence 3, budget 5, monomorphization 5, tir 8, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6, error 12), the §3.8 Stage B conformance-ID map and fixtures at schema 1.2 (`diagnostic-1.2.json`, `remediation-grades.json`, `runtime-check-record.json`).
- Updated the §1.1 companion-artifact rows and the §1.2 entries for the V1 grammar artifact and the diagnostics registry.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.38; aligned the headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` to 0.0.38.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.37 (PATCH, compatible):

- Published grammar v1.1 part 1 under `spec/grammar/` (THEMIS-GRAMMAR-001, version 0.0.37): productions for named lifetime/region parameters and lifetime references (DR-LDS-O05), lexical region and arena blocks with the explicit allocator argument form (DR-LDS-O06), the structured scope with failure policy, timeout, cancel token, child task and join marker (DR-LDS-O10), two-tier atomic operations (DR-LDS-D04) and the module-level `low_level` marker; 13 keywords added (84 total), 13 punctuation tokens unchanged, 13 new syntax diagnostic templates (32 total) and the canonical rules and conformance fixture plan for the new productions.
- Republished the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (THEMIS-DIAG-REG-001, version 0.0.3): registry version 0.0.3 with 73 codes (syntax 32, type 20, coherence 3, budget 5, monomorphization 5, tir 8), schema_version 1.1 unchanged, and the §3.7 conformance-ID map for the grammar v1.1 part 1 codes.
- Updated the §1.1 companion-artifact rows and the §1.2 entries for the V1 grammar artifact and the diagnostics registry.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.37; aligned the headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` to 0.0.37.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.36 (PATCH, compatible):

- Replaced the remaining `OPEN` wording for decided items with the decision record and publication status: the package manifest and lock record schema (D-09, record DR-ARCH-D09; artifact not yet published, WP-20) in §1.1; the X-03 TIR schema row (D-10, record DR-ARCH-D10; artifact published under `spec/tir/`); the TIR canonical serialization and hash algorithm (D-01, record DR-ARCH-D01) in §5.2; the Versioning Policy relation (D-10) in §5.2; and the architecture paragraph of §7 (D-01, D-02, D-05, D-09, D-10, D-11, D-13, D-29 and D-30).
- Updated the version header, the release-set line and §1 inventory versions to 0.0.36; aligned the headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` to 0.0.36.
- No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

Changes in version 0.0.35 (PATCH, compatible):

- Republished the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (THEMIS-DIAG-REG-001, version 0.0.2): diagnostics schema_version 1.1 (mandatory `subject` key of type string or null, `category` gains `tir`, the `rendered` formula fixed), registry version 0.0.2 with 60 codes (syntax 19, type 20, coherence 3, budget 5, monomorphization 5, tir 8; eight TIR codes added), the runtime-check diagnostic record shape, the golden snapshot scheme, the lossless LSP 3.17 and SARIF 2.1.0 adapter mapping and three fixtures under `spec/diagnostics/fixtures/`.
- Updated the §1.1 companion-artifact row of the diagnostics schema and code registry.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.35; aligned the headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` to 0.0.35.
- No decision row, decision value or status changed.

Changes in version 0.0.34 (PATCH, compatible):

- Added the VM bytecode format companion artifact row to §1.1 (owner Architecture, required by [THEMIS-ARCH-LANG-001 §8.2], location `spec/bytecode/`, Document ID THEMIS-BYTECODE-001, version 0.0.1, format and schema version 0.0.1, records DR-ARCH-D02 and DR-ARCH-D29) and the `spec/bytecode/` entry to §1.2.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.34; aligned the headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` to 0.0.34.
- No decision row, decision value or status changed.

Changes in version 0.0.33 (PATCH, compatible):

- Closed decision D-30 in §3 and added the record identifier to its `Reference` cell (record DR-ARCH-D30): a module generation's arena has the lifetime of that generation, the reachability registry of D-13 is the only release gate (static escape analysis alone is insufficient), a swap that would change the lifetime of an existing value across a generation boundary is rejected fail-closed with no runtime ownership or lifetime promotion, and reference counting or shared ownership is not part of V1.
- Updated §7 to record D-30 as DECIDED.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.33; aligned the headers of the six specification documents and the five V1 grammar artifact documents and `conformance.json` to 0.0.33.

Changes in version 0.0.32 (PATCH, compatible):

- Closed decision D-29 in §3 and added the record identifier to its `Reference` cell (record DR-ARCH-D29): the execution model is two-tier at the change-frequency boundary, with AOT native (LLVM) for L0–L3 and performance-critical code and validated bytecode on the verified VM, interpreter tier 0, for the dynamic tier L4 (hot-load, hot-reload and hot-swap, with the D-13 two-generation contract unchanged and no JIT in V1).
- Updated §7 to record D-29 as DECIDED.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.32; aligned the headers of the six specification documents and the five V1 grammar artifact documents and `conformance.json` to 0.0.32.

Changes in version 0.0.31 (PATCH, compatible):

- Closed the status of OD-03, OD-05, OD-09, OD-10 and OD-11 in THEMIS-ARCH-LANG-001 §23.1 to match the decision register: OD-03 by D-04 (record DR-LDS-D04), OD-05 by O-14 (record DR-LDS-O14), OD-09 by D-11 (record DR-ARCH-D11), OD-10 by O-13 (record DR-LDS-O13) and OD-11 by D-12 (record DR-LDS-D12); the Architecture Specification §10, §19 and §23.2 A-01 record the same closure and the Rust memory-safe non-self-hosted host of D-11. No decision value or status in this index changed.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.31; aligned the headers of the six specification documents and the five V1 grammar artifact documents and `conformance.json` to 0.0.31.

Changes in version 0.0.30 (PATCH, compatible):

- Republished the TIR schema companion artifact at schema version 0.0.5 and canonical form version 0.0.5 under `spec/tir/` (Document ID THEMIS-TIR-SCHEMA-001) with the `switch` rules aligned to the type checker record-match semantics: an arm is irrefutable when its pattern is `wildcard`, `ident` or a `record` pattern whose every sub-pattern is irrefutable; an irrefutable record arm MAY be followed by other arms (unreachable but well-formed), and the v0.0.4 rule that an irrefutable record arm must be the only arm is removed; at most one catch-all `wildcard`/`ident` arm and at most one irrefutable record arm are allowed per `switch`; a switch is exhaustive when every declared enum variant is covered, both `bool` values are covered, or a catch-all arm is present. Golden fixtures TIR-01 to TIR-36 re-baselined and negative fixtures TIR-N01 to TIR-N24 under the 0.0.5 version tuple; TIR-N20 is the two catch-all `wildcard`/`ident` arms negative fixture and TIR-36 is the irrefutable record arm followed by an unreachable `wildcard` arm positive fixture.
- Updated the §1.1 companion artifact row and the §1.2 entry for `spec/tir/` to schema version 0.0.5, canonical form version 0.0.5, fixtures TIR-01 to TIR-36 and TIR-N01 to TIR-N24.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.30; aligned the headers of the six specification documents and the five V1 grammar artifact documents and `conformance.json` to 0.0.30.

Changes in version 0.0.29 (PATCH, compatible):

- Republished the TIR schema companion artifact at schema version 0.0.4 and canonical form version 0.0.4 under `spec/tir/` (Document ID THEMIS-TIR-SCHEMA-001) as an additive MINOR extension for the remaining lossless ANS to TIR to ANS round trip gaps: trait method signatures carry required named parameters `{name, type}` (identifier, unique within the method); optional `functions[].arguments[].modifier` closed set `move`, `allocator`, `grant` (any other value rejected); impl method function generic parameter scope = `impl.generic_params ++ own generic_params` with own names that MUST NOT duplicate the impl names, and the printer rule that the impl header prints the impl parameters while a method function prints only its own parameters. Golden fixtures TIR-01 to TIR-35 re-baselined and negative fixtures TIR-N01 to TIR-N24 under the 0.0.4 version tuple.
- Updated the §1.1 companion artifact row and the §1.2 entry for `spec/tir/` to schema version 0.0.4, canonical form version 0.0.4, fixtures TIR-01 to TIR-35 and TIR-N01 to TIR-N24.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.29; aligned the headers of the six specification documents and the five V1 grammar artifact documents and `conformance.json` to 0.0.29.

Changes in version 0.0.28 (PATCH, compatible):

- Republished the TIR schema companion artifact at schema version 0.0.3 and canonical form version 0.0.3 under `spec/tir/` (Document ID THEMIS-TIR-SCHEMA-001) as an additive MINOR extension for lossless ANS to TIR to ANS round trips and record patterns: required `functions[].arguments[].name` (unique source parameter name); optional record type alias `name` + `args` (both-or-neither, record declaration resolution, generic arity, structural `fields` equality after substitution, alias text rendering in specialization identities and alias printing rule); optional `variant_payload.name` payload binder; `switch` pattern kind `record` with closed recursive nested patterns (wildcard, ident, int, text, bool, variant, record) and irrefutability rules; new `scrutinee_field` instruction (22 instruction kinds, 7 switch pattern kinds); `dispatch` keeps the export name of an export kind fn. Golden fixtures TIR-01 to TIR-32 re-baselined and negative fixtures TIR-N01 to TIR-N20 under the 0.0.3 version tuple.
- Updated the §1.1 companion artifact row and the §1.2 entry for `spec/tir/` to schema version 0.0.3, canonical form version 0.0.3, 22 instruction kinds, 7 switch pattern kinds, fixtures TIR-01 to TIR-32 and TIR-N01 to TIR-N20.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.28; aligned the headers of the six specification documents and the five V1 grammar artifact documents and `conformance.json` to 0.0.28.

Changes in version 0.0.27 (PATCH, compatible):

- Published the TIR schema companion artifact at schema version 0.0.2 and canonical form version 0.0.2 under `spec/tir/` (Document ID THEMIS-TIR-SCHEMA-001, records DR-ARCH-D01, DR-ARCH-D10, DR-LDS-O11, DR-LDS-O12 and DR-LDS-O14): closed-world model of 17 type kinds, 8 declaration kinds, required `metadata` (`compile_time_budgets`, `monomorphization_caps`, sorted `specializations` with canonical identities), 21 instruction kinds, 5 terminator kinds including `switch` for `match`, 5 region kinds including `region_alloc`, block parameters for value-producing `if` and `match` joins, `scope_name` on blocks, and `unsupported_construct` for `load` and `unload` only; goldens TIR-01 to TIR-28, negatives TIR-N01 to TIR-N14, JSON Schema, reference tool and digest re-baseline.
- Updated the §1.1 companion artifact row and the §1.2 entry for `spec/tir/` to schema version 0.0.2 and canonical form version 0.0.2.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.27; aligned the headers of the six specification documents and the five V1 grammar artifact documents and `conformance.json` to 0.0.27.

Changes in version 0.0.26 (PATCH, compatible):

- Published the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (Document ID THEMIS-DIAG-REG-001, version 0.0.1, record DR-LDS-D12): the versioned diagnostics schema (`schema_version` 1.0), the closed `severity` enumeration `{error, warning, info, hint}`, the closed `category` enumeration `{syntax, type, coherence, budget, monomorphization}`, the four-grade remediation applicability, the additive-only registry rule, the machine-readable `registry.json` with 52 codes (syntax 19, type 20, coherence 3, budget 5, monomorphization 5) and the conformance-ID to code map for DR-LDS-O04, DR-LDS-O11, DR-LDS-O12, DR-LDS-D12 and DR-LDS-O14.
- Added the companion artifact row in §1.1 and the entry in §1.2 for `spec/diagnostics/`.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.26; aligned the headers of the six specification documents and the V1 grammar artifact headers to 0.0.26.

Changes in version 0.0.25 (PATCH, compatible):

- Corrections to the whitespace and layout prose of `spec/grammar/canonical-format.md` section 2 (errata against the canonical printer and the golden corpus): a generic parameter list follows the declared name with one space before `[` (`fn NAME [T]`, `record NAME [T]`, `trait NAME [T]`, `impl [T] NAME for T`), a generic argument attaches to the type name with one space before `<` (`Map <Text, Int>`-style), and no blank line separates top-level items; the section 3 generics bullet is aligned. No canonical rule, grammar production, terminal, punctuation token, diagnostic template, conformance suite, golden corpus text or hash changed, and no decision row changed.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.25; aligned the headers of the six specification documents and the V1 grammar artifact headers to 0.0.25.

Changes in version 0.0.24 (PATCH, compatible):

- Added the SYN-NESTING-DEPTH diagnostic template to the additive diagnostics registry of the V1 grammar artifact (`spec/grammar/diagnostics.md`, 19 templates) for the parser nesting depth guard of 128, and listed the template id in `spec/grammar/grammar-reference.md`; no grammar production, terminal, keyword or punctuation token changed and no decision row changed.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.24; aligned the headers of the six specification documents to 0.0.24.

Changes in version 0.0.23 (PATCH, compatible):

- Closed decisions O-02 and O-03 in §3 and added the record identifiers to their `Reference` cells (records DR-LDS-O02 and DR-LDS-O03); the canonical identifier naming policy is flat lower_snake_case for every identifier and the text literal escape form is u{HEX}.
- Refined the V1 grammar artifact under `spec/grammar/` (THEMIS-GRAMMAR-001, version 0.0.23): `IDENT` naming policy and `STRING` escape terminal, `SYN-INVALID-ESCAPE` reconciled, canonical format, grammar reference and conformance re-check; updated §1.1, §1.2 and §2.
- Updated §7 to record the closure of O-02 and O-03; only O-15 remains OPEN in the register.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.23; aligned the headers of the six specification documents to 0.0.23.

Changes in version 0.0.22 (PATCH, compatible):

- Closed decisions L-05 and O-01 in §3 and added the record identifier to their `Reference` cells (record DR-LDS-O01); the selected V1 grammar is candidate C2 `kw-record-delimited` with the 13-token ASCII punctuation allowlist, provisional on Stage 0 syntax-surface metrics.
- Published the V1 grammar artifact under `spec/grammar/` (THEMIS-GRAMMAR-001, version 0.0.22) and updated the §1.1 companion artifact row and the §1.2 entry.
- Updated §2 and §7 to record the closure of L-05 and O-01 and the remaining open language decisions O-02, O-03 and O-15.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.22; aligned the headers of the six specification documents to 0.0.22.

Changes in version 0.0.21 (PATCH, compatible):

- Closed decision D-20 in §3 and added the record identifier to its `Reference` cell (record DR-TRL-D20).
- Updated §1.1 to record registry `schema_version` 0.0.2 and the D-20 closure for path, owner, versioning, changelog and deprecation.
- Updated §7 to record that no translation-owner row remains OPEN.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.21; aligned the headers of the six specification documents to 0.0.21.

Changes in version 0.0.20 (PATCH, compatible):

- Closed decisions D-21, D-22 and D-24 in §3 and added the record identifiers to their `Reference` cells (records DR-TRL-D21, DR-TRL-D22 and DR-TRL-D24).
- Updated §7 to record the closure of the claim-level review unit, summary-first report presentation and deterministic renderer with mechanical TCTL validation, leaving only D-20 OPEN in the translation list.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.20; aligned the headers of the six specification documents to 0.0.20.

Changes in version 0.0.19 (PATCH, compatible):

- Closed decisions D-14 and D-15 in §3 and added the record identifiers to their `Reference` cells (records DR-ASR-D14 and DR-ASR-D15).
- Updated §7 to remove the mutation-score threshold and `not_applicable` rule-ID clauses from the open assurance list and to record the closures.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.19; aligned the headers of the six specification documents to 0.0.19.

Changes in version 0.0.18 (PATCH, compatible):

- Closed decisions D-19 and D-23 in §3 and added the record identifiers to their `Reference` cells (records DR-TRL-D19 and DR-TRL-D23).
- Updated §1.1 to record the DECIDED canonical JSON serialization profile on the claim and evidence schema draft and §7 to remove the serialization and unavailable-versus-nonexistent-evidence clauses from the open translation list.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.18; aligned the headers of the six specification documents to 0.0.18.

Changes in version 0.0.17 (PATCH, compatible):

- Closed decisions D-07 and D-08 in §3 and added the record identifiers to their `Reference` cells (records DR-ASR-D07 and DR-ASR-D08).
- Updated §1.1 to record the DECIDED promotion policy schema, audit store and three graded profiles, and §7 to remove the promotion policy schema, audit location and promotion profile clauses from the open assurance list.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.17; aligned the headers of the six specification documents to 0.0.17.

Changes in version 0.0.16 (PATCH, compatible):

- Added the public pages `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` to §1.2 as supporting (non-normative) documentation.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.16; aligned the headers of the six specification documents to 0.0.16. No decision status or normative clause changed.

Changes in version 0.0.15 (PATCH, compatible):

- Closed decisions D-16 and D-17 in §3 and added the record identifiers to their `Reference` cells (records DR-ASR-D16 and DR-ASR-D17).
- Updated §7 to remove the error-path coverage definition and the formal proof logic and proof object format clauses from the open assurance list and record the closures; updated the §1.1 claim and evidence schema draft row to record the proof-carrying `status_basis` fields of D-17.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.15; aligned the headers of the six specification documents to 0.0.15.

Changes in version 0.0.14 (PATCH, compatible):

- Closed decisions D-05 and D-06 in §3 and added the record identifiers to their `Reference` cells (records DR-ARCH-D05 and DR-ASR-D06).
- Updated §7 to remove the preservation-mechanism and TCB-composition clauses from the open lists and record the closures; updated the supplementary-artifact row for TCB and assumption records to the DECIDED status.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.14; aligned the headers of the six specification documents to 0.0.14.

Changes in version 0.0.13 (PATCH, compatible):

- Closed decisions D-02 and D-03 in §3 and added the record identifiers to their `Reference` cells (records DR-ARCH-D02 and DR-ASR-D03).
- Updated §7 to remove the VM bytecode format and verifier independent scope clauses from the open lists and record the closures.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.13; aligned the headers of the six specification documents to 0.0.13.

Changes in version 0.0.12 (PATCH, compatible):

- Closed decision O-13 in §3 and added the record identifier to its `Reference` cell (record DR-LDS-O13).
- Updated §7 to remove the capability grant/attenuation/revocation clause from the open language list and record the closure.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.12; aligned the headers of the six specification documents to 0.0.12.

Changes in version 0.0.11 (PATCH, compatible):

- Closed decisions O-10 and D-04 in §3 and added the record identifier to each `Reference` cell (records DR-LDS-O10 and DR-LDS-D04).
- Updated §7 to remove the async and task syntax clause from the open language list and record the two closures.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.11; aligned the headers of the six specification documents to 0.0.11.

Changes in version 0.0.10 (PATCH, compatible):

- Closed decisions O-07, O-08 and O-09 in §3 and added the record identifier to each `Reference` cell (records DR-LDS-O07, DR-LDS-O08 and DR-LDS-O09).
- Updated §7 to remove the result-propagation, error-conversion and panic/termination clauses from the open language list and record the three closures.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.10; aligned the headers of the six specification documents to 0.0.10.

Changes in version 0.0.9 (PATCH, compatible):

- Closed decisions O-05 and O-06 in §3 and added the record identifier to each `Reference` cell (records DR-LDS-O05 and DR-LDS-O06).
- Updated §7 to remove the lifetime-syntax and region/allocator-syntax clauses from the open language list and record the two closures.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.9; aligned the headers of the six specification documents to 0.0.9.

Changes in version 0.0.8 (PATCH, compatible):

- Closed decisions O-04, O-11 and O-12 in §3 and added the record identifier to each `Reference` cell (records DR-LDS-O04, DR-LDS-O11 and DR-LDS-O12).
- Updated §7 to remove the coherence, compile-time evaluation limit and generic cap clauses from the open language list and record the three closures.
- Updated the version header, the release-set line and §1 inventory versions to 0.0.8; aligned the headers of the six specification documents to 0.0.8.

Changes in version 0.0.7 (PATCH, compatible):

- Published the TIR schema companion artifact under `spec/tir/` (Document ID THEMIS-TIR-SCHEMA-001, schema version 0.0.1, canonical form version 0.0.1) with its JSON Schema draft 2020-12, golden fixtures TIR-01 to TIR-06, negative fixtures TIR-N01 to TIR-N03, expected digest records and reference tool `scripts/tir_ref.py`; §1.1 updates the companion artifact row and §1.2 lists `spec/tir/`.
- Updated the version header, release-set line and §1 inventory versions to 0.0.7; aligned the headers of the six specification documents to 0.0.7.

Changes in version 0.0.6 (PATCH, compatible):

- Closed decision D-28 in §3 and added the record identifier to its `Reference` cell (record DR-IDX-D28).
- Added the `scripts/check-docs.py` companion artifact row to §1.1 with owner Documentation and active status.
- Updated §7 to record D-28 as DECIDED; no cross-document decision remains OPEN.
- Updated the version header and the release-set line to 0.0.6, and aligned the inventory versions in §1 to the 0.0.6 release set.

Changes in version 0.0.5 (PATCH, compatible):

- Closed decisions O-14 and D-12 in §3 and added the record identifier to each `Reference` cell (records DR-LDS-O14 and DR-LDS-D12).
- Updated the version header and the release-set line to 0.0.5, and aligned the inventory versions in §1 to the 0.0.5 release set.
- Updated the §7 open-decision lists to remove the closed V1 supported subset and diagnostics schema clauses.

Changes in version 0.0.4 (PATCH, compatible):

- Closed decisions D-01, D-09 and D-10 in §3 and added the record identifier to each `Reference` cell (records DR-ARCH-D01, DR-ARCH-D09 and DR-ARCH-D10).
- Updated the version header and the release-set line to 0.0.4.

Changes in version 0.0.3 (PATCH, compatible):

- Closed decisions D-11 and D-13 in §3 and added the record identifier to each `Reference` cell (records DR-ARCH-D11 and DR-ARCH-D13).
- Added the runtime-evolution bullet to §2 Locked direction: hot-load, hot-reload and hot-swap are required from the start and all three levels belong to V1.
- Updated the inventory versions in §1 to the 0.0.3 release set.

Changes in version 0.0.2 (PATCH, compatible):

- Closed decisions D-18, D-25, D-26 and D-27 in §3 and added the record identifier to each `Reference` cell (records DR-IDX-D18, DR-IDX-D25, DR-IDX-D26 and DR-IDX-D27).
- Added the decision registry `docs/decisions/` to §1.2.
- Recorded the version-bump and compatibility-record convention and the decision record location in §6.
- Updated the inventory versions in §1 to the 0.0.2 release set.

Changes in version 0.0.1:

- Added the Document ID `THEMIS-INDEX-001`, the Authority line and the Version line, and added a Document ID column to the document inventory in §1.
- Added the `[<Document ID> §<n>]` cross-reference convention in §0 and applied it throughout the document.
- Added the companion normative artifacts table in §1.1 with an owner and a location or status for each artifact.
- Added the consolidated decision register in §3 with stable IDs, `DECIDED` and `OPEN` status, owner specification and reference; language-domain values remain owned by [THEMIS-LANG-LDS-001 §18].
- Replaced the paraphrase of assurance statuses in §4 with a verbatim quotation of [THEMIS-ASSURANCE-SPEC-001 §4] and left the authority with Assurance; D-25 records the open alignment item.
- Added the TIR schema and hash change trigger in §6, and required a change record to name affected acceptance criteria and conformance test IDs.
- Synchronized the open items of the Language Design, Architecture, Assurance and Translation specifications in §7 under their owning documents.
- Recorded D-26, D-27 and D-28 for the version-bump and compatibility-record convention, the documentation-set acceptance criteria and approver, and the automated manifest and consistency check.
- Added [THEMIS-VERSION-001] to the §1 inventory and the §5.1 ownership table, and added the Versioning Policy relationship bullet in §5.2.
- Updated the §1.1 companion artifact statuses for the TCTL terminology registry (`spec/tctl/terminology-registry.json`, published) and the TIR schema (draft design input; schema publication OPEN), and added the claim and evidence schema draft row.
- Added §1.2 Supporting documentation (non-normative) and recorded X-13 in §3.2.

## 11. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 29 December 2026 | Initial SemVer baseline: versions reset to 0.0.1 under Semantic Versioning 2.0.0; file names drop the version suffix; no decision changed. | THEMIS-INDEX-001 |
| 0.0.2 | 29 December 2026 | PATCH: closed D-18, D-25, D-26 and D-27 with decision records in `docs/decisions/`; recorded the version-bump convention and the decision registry in §6 and §1.2; aligned the inventory versions to the 0.0.2 release set. | THEMIS-INDEX-001 |
| 0.0.3 | 29 December 2026 | PATCH: closed D-11 and D-13 with decision records DR-ARCH-D11 and DR-ARCH-D13; added the runtime-evolution bullet to §2 Locked direction; aligned the inventory versions to the 0.0.3 release set. | THEMIS-INDEX-001 |
| 0.0.4 | 29 December 2026 | PATCH: closed D-01, D-09 and D-10 with decision records DR-ARCH-D01, DR-ARCH-D09 and DR-ARCH-D10; aligned the version header and release set to 0.0.4. | THEMIS-INDEX-001 |
| 0.0.5 | 29 December 2026 | PATCH: closed O-14 and D-12 with decision records DR-LDS-O14 and DR-LDS-D12; aligned the version header, release set and §1 inventory to 0.0.5. | THEMIS-INDEX-001 |
| 0.0.6 | 29 December 2026 | PATCH: closed D-28 with decision record DR-IDX-D28; added the documentation consistency check companion artifact row to §1.1; aligned the version header, release set and §1 inventory to 0.0.6. | THEMIS-INDEX-001 |
| 0.0.7 | 29 December 2026 | PATCH: published the TIR schema companion artifact under `spec/tir/` (THEMIS-TIR-SCHEMA-001, schema version 0.0.1, canonical form version 0.0.1) with JSON Schema, fixtures and reference tool; updated the §1.1 companion artifact row and added the `spec/tir/` entry to §1.2; aligned the version header, release set and §1 inventory to 0.0.7. | THEMIS-INDEX-001 |
| 0.0.8 | 29 December 2026 | PATCH: closed O-04, O-11 and O-12 with decision records DR-LDS-O04, DR-LDS-O11 and DR-LDS-O12; aligned the version header, release set and §1 inventory to 0.0.8. | THEMIS-INDEX-001 |
| 0.0.9 | 29 December 2026 | PATCH: closed O-05 and O-06 with decision records DR-LDS-O05 and DR-LDS-O06; aligned the version header, release set and §1 inventory to 0.0.9. | THEMIS-INDEX-001 |
| 0.0.10 | 29 December 2026 | PATCH: closed O-07, O-08 and O-09 with decision records DR-LDS-O07, DR-LDS-O08 and DR-LDS-O09; aligned the version header, release set and §1 inventory to 0.0.10. | THEMIS-INDEX-001 |
| 0.0.11 | 29 December 2026 | PATCH: closed O-10 and D-04 with decision records DR-LDS-O10 and DR-LDS-D04; aligned the version header, release set and §1 inventory to 0.0.11. | THEMIS-INDEX-001 |
| 0.0.12 | 29 December 2026 | PATCH: closed O-13 with decision record DR-LDS-O13; aligned the version header, release set and §1 inventory to 0.0.12. | THEMIS-INDEX-001 |
| 0.0.13 | 29 December 2026 | PATCH: closed D-02 and D-03 with decision records DR-ARCH-D02 and DR-ASR-D03; aligned the version header, release set and §1 inventory to 0.0.13. | THEMIS-INDEX-001 |
| 0.0.14 | 29 December 2026 | PATCH: closed D-05 and D-06 with decision records DR-ARCH-D05 and DR-ASR-D06; aligned the version header, release set and §1 inventory to 0.0.14. | THEMIS-INDEX-001 |
| 0.0.15 | 29 December 2026 | PATCH: closed D-16 and D-17 with decision records DR-ASR-D16 and DR-ASR-D17; aligned the version header, release set and §1 inventory to 0.0.15. | THEMIS-INDEX-001 |
| 0.0.16 | 29 December 2026 | PATCH: added the public landing page, feature roadmap and technical roadmap to §1.2; aligned the version header, release set and §1 inventory to 0.0.16; no decision changed. | THEMIS-INDEX-001 |
| 0.0.17 | 29 December 2026 | PATCH: closed D-07 and D-08 with decision records DR-ASR-D07 and DR-ASR-D08; aligned the version header, release set and §1 inventory to 0.0.17. | THEMIS-INDEX-001 |
| 0.0.18 | 29 December 2026 | PATCH: closed D-19 and D-23 with decision records DR-TRL-D19 and DR-TRL-D23; aligned the version header, release set and §1 inventory to 0.0.18. | THEMIS-INDEX-001 |
| 0.0.19 | 29 December 2026 | PATCH: closed D-14 and D-15 with decision records DR-ASR-D14 and DR-ASR-D15; aligned the version header, release set and §1 inventory to 0.0.19. | THEMIS-INDEX-001 |
| 0.0.20 | 29 December 2026 | PATCH: closed D-21, D-22 and D-24 with decision records DR-TRL-D21, DR-TRL-D22 and DR-TRL-D24; aligned the version header, release set and §1 inventory to 0.0.20. | THEMIS-INDEX-001 |
| 0.0.21 | 29 December 2026 | PATCH: closed D-20 with decision record DR-TRL-D20; updated §1.1, §7 and §10; aligned the version header, release set and §1 inventory to 0.0.21. | THEMIS-INDEX-001 |
| 0.0.22 | 30 December 2026 | PATCH: closed L-05 and O-01 with decision record DR-LDS-O01; published the V1 grammar artifact under `spec/grammar/` (THEMIS-GRAMMAR-001); updated §1.1, §1.2, §2, §7 and §10; aligned the version header, release set and §1 inventory to 0.0.22. | THEMIS-INDEX-001 |
| 0.0.23 | 30 December 2026 | PATCH: closed O-02 and O-03 with decision records DR-LDS-O02 and DR-LDS-O03; refined the V1 grammar artifact (THEMIS-GRAMMAR-001, version 0.0.23) with the identifier naming policy and the u{HEX} string escape form; updated §1.1, §1.2, §2, §7 and §10; aligned the version header, release set and §1 inventory to 0.0.23. | THEMIS-INDEX-001 |
| 0.0.24 | 30 December 2026 | PATCH: added the SYN-NESTING-DEPTH diagnostic template to the V1 grammar artifact additive registry (THEMIS-GRAMMAR-001, version 0.0.24) and to the grammar reference; updated §10; aligned the version header, release set and §1 inventory to 0.0.24. | THEMIS-INDEX-001 |
| 0.0.25 | 30 December 2026 | PATCH: errata in the V1 grammar artifact canonical format prose (THEMIS-GRAMMAR-CANON-001, version 0.0.25): one space before `[` for generic parameters and before `<` for generic arguments, and no blank line between top-level items; updated §10; aligned the version header, release set and §1 inventory to 0.0.25. | THEMIS-INDEX-001 |
| 0.0.26 | 30 December 2026 | PATCH: published the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (THEMIS-DIAG-REG-001, version 0.0.1, 52 codes, record DR-LDS-D12); updated §1.1, §1.2 and §10; aligned the version header, release set and §1 inventory to 0.0.26. | THEMIS-INDEX-001 |
| 0.0.27 | 30 December 2026 | PATCH: published the TIR schema companion artifact at schema version 0.0.2 and canonical form version 0.0.2 under `spec/tir/` (THEMIS-TIR-SCHEMA-001, fixtures TIR-01 to TIR-28 and TIR-N01 to TIR-N14, hash re-baseline); updated §1.1, §1.2 and §10; aligned the version header, release set and §1 inventory to 0.0.27. | THEMIS-INDEX-001 |
| 0.0.28 | 30 December 2026 | PATCH: republished the TIR schema companion artifact at schema version 0.0.3 and canonical form version 0.0.3 under `spec/tir/` (THEMIS-TIR-SCHEMA-001, 22 instruction kinds, 7 switch pattern kinds, fixtures TIR-01 to TIR-32 and TIR-N01 to TIR-N20, hash re-baseline); updated §1.1, §1.2 and §10; aligned the version header, release set and §1 inventory to 0.0.28. | THEMIS-INDEX-001 |
| 0.0.29 | 30 December 2026 | PATCH: republished the TIR schema companion artifact at schema version 0.0.4 and canonical form version 0.0.4 under `spec/tir/` (THEMIS-TIR-SCHEMA-001, trait method named parameters, argument modifiers, impl method generic parameter scope, fixtures TIR-01 to TIR-35 and TIR-N01 to TIR-N24, hash re-baseline); updated §1.1, §1.2 and §10; aligned the version header, release set and §1 inventory to 0.0.29. | THEMIS-INDEX-001 |
| 0.0.30 | 30 December 2026 | PATCH: republished the TIR schema companion artifact at schema version 0.0.5 and canonical form version 0.0.5 under `spec/tir/` (THEMIS-TIR-SCHEMA-001, switch irrefutable record arm alignment to typeck, TIR-36, new TIR-N20, fixtures TIR-01 to TIR-36 and TIR-N01 to TIR-N24, hash re-baseline); updated §1.1, §1.2 and §10; aligned the version header, release set and §1 inventory to 0.0.30. | THEMIS-INDEX-001 |
| 0.0.31 | 30 December 2026 | PATCH: closed OD-03, OD-05, OD-09, OD-10 and OD-11 in THEMIS-ARCH-LANG-001 §23.1 to match records DR-LDS-D04, DR-LDS-O14, DR-ARCH-D11, DR-LDS-O13 and DR-LDS-D12, with §10, §19 and §23.2 A-01 recording the same closure; no decision row changed; aligned the version header, release set and §1 inventory to 0.0.31. | THEMIS-INDEX-001 |
| 0.0.32 | 30 December 2026 | PATCH: closed D-29 with decision record DR-ARCH-D29 (two-tier execution at the change-frequency boundary: AOT native for L0–L3, validated bytecode on the verified VM interpreter, tier 0, for the dynamic tier L4); added the decision row to §3, updated §7 and §10; aligned the version header, release set and §1 inventory to 0.0.32. | THEMIS-INDEX-001 |
| 0.0.33 | 30 December 2026 | PATCH: closed D-30 with decision record DR-ARCH-D30 (generation-scoped arena lifetime, the reachability registry as the only release gate, no runtime ownership or lifetime promotion, no reference counting in V1); added the decision row to §3, updated §7 and §10; aligned the version header, release set and §1 inventory to 0.0.33. | THEMIS-INDEX-001 |
| 0.0.34 | 30 December 2026 | PATCH: wired the published VM bytecode format companion artifact (THEMIS-BYTECODE-001, version 0.0.1, `spec/bytecode/`) into §1.1 and §1.2; the Architecture Specification §8.2 links the artifact; no decision row changed; aligned the version header, release set and §1 inventory to 0.0.34. | THEMIS-INDEX-001 |
| 0.0.35 | 30 December 2026 | PATCH: republished the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (THEMIS-DIAG-REG-001, version 0.0.2, diagnostics schema_version 1.1, registry version 0.0.2, 60 codes with eight TIR codes, runtime-check diagnostic record shape, golden snapshot scheme, lossless LSP 3.17 and SARIF 2.1.0 adapter mapping, three fixtures); updated §1.1 and §10; no decision row changed; aligned the version header, release set and §1 inventory to 0.0.35. | THEMIS-INDEX-001 |
| 0.0.36 | 30 December 2026 | PATCH: replaced the remaining OPEN wording for decided items (§1.1 package manifest and lock record schema, §3.2 X-03, §5.2 Assurance and Versioning Policy relations, §7 architecture paragraph) with the decision records and publication status; updated §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.36. | THEMIS-INDEX-001 |
| 0.0.37 | 31 December 2026 | PATCH: published grammar v1.1 part 1 (THEMIS-GRAMMAR-001, version 0.0.37) and republished the diagnostics registry companion artifact at version 0.0.3 (73 codes, schema_version 1.1 unchanged); updated §1.1 and §1.2; updated §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.37. | THEMIS-INDEX-001 |
| 0.0.38 | 31 December 2026 | PATCH: published grammar v1.1 part 2 (THEMIS-GRAMMAR-001, version 0.0.38) and republished the diagnostics registry companion artifact at version 0.0.4 (schema_version 1.2, 120 codes, 13 categories); updated §1.1 and §1.2; updated §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.38. | THEMIS-INDEX-001 |
| 0.0.39 | 31 December 2026 | PATCH: republished the TIR schema companion artifact at schema version 0.0.6 and canonical form version 0.0.6 under `spec/tir/` (THEMIS-TIR-SCHEMA-001, Stage B constructs of grammar v1.1, 22 type kinds, 37 instruction kinds, 7 region kinds, fixtures TIR-01 to TIR-44 and TIR-N01 to TIR-N28, hash re-baseline, reference tool rules and self-test); updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.39. | THEMIS-INDEX-001 |
| 0.0.40 | 31 December 2026 | PATCH: republished the TIR schema companion artifact at schema version 0.0.7 and canonical form version 0.0.7 under `spec/tir/` (THEMIS-TIR-SCHEMA-001, Result/Option switch patterns and `payload` instruction, failure_path arm records and propagate/convert path_id, per-function coverage triple and low_level marker, propagate conversion-relation rule, region-handle borrow rule, legacy-effect note; 38 instruction kinds, 11 switch pattern kinds, fixtures TIR-01 to TIR-49 and TIR-N01 to TIR-N32, hash re-baseline, reference tool rules and self-test); updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.40. | THEMIS-INDEX-001 |
| 0.0.42 | 31 December 2026 | PATCH: published the preservation contract and TCB manifest companion artifact under `spec/preservation/` (THEMIS-PRES-001, version 0.0.1, record schema version 1.0, DR-ARCH-D05 and DR-ASR-D06): critical pass inventory P-01 to P-18 with the designated critical TIR-to-TIR pass `tir-opt`, per-pass preservation contract `themis.preservation_contract.v1`, differential compiler fuzzing contract and run record `themis.preservation_run.v1`, defined-behaviour TIR subset `DB-0.1`, assumption record `themis.assumption_record.v1`, per-profile TCB manifest `themis.tcb_manifest.v1` for development, staging and production with base members and manifest content hash rule, record schema `themis-preservation-and-tcb.schema.json`, three seed manifests and `check-preservation.py`; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.42. | THEMIS-INDEX-001 |
| 0.0.41 | 31 December 2026 | PATCH: published the Apple ARM64 ABI profile and execution model companion artifact under `spec/abi/` (THEMIS-ABI-001, version 0.0.1, ABI profile version 0.0.1, record schema `spec/abi/themis-abi-arm64.schema.json`, DR-ARCH-D11): AAPCS64 Apple ARM64 profile with the Apple divergence rows, 22-kind TIR type-to-ABI mapping, entry `_themis_main` and host boundary with the closed host runtime symbol set, trap and UB boundary with the native `themis.runtime_check.v1` record, one `themis.span_table.v1` feeding DWARF 5 and ECMA-426, `themis.build_provenance.v1` with the pinned toolchain values and exact-pin rule, `themis.module_meta.v1` and `themis.transform_record.v1`, assembly conformance suite `CMP-ABI-01` cases ABI-01 to ABI-25 with conformance IDs CMP-ABI-01, CMP-PROV-01, CMP-MAP-01 and LOAD-01; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.41. | THEMIS-INDEX-001 |
| 0.0.43 | 31 December 2026 | PATCH: published the package manifest, lock record, content-addressed store, build provenance and reproducible build companion artifact under `spec/packaging/` (THEMIS-PKG-001, version 0.0.1, record schema version 1.0, DR-ARCH-D09 with DR-ARCH-D01, DR-ARCH-D11 and DR-TRL-D19): on-disk manifest `themis.manifest.json` and lock `themis.lock.json` in ASCII canonical JSON, digest record and package content hash rule, manifest `themis.package_manifest.v1` with closed requirement grammar and source kinds, lock `themis.package_lock.v1` with resolver identity, version, policy `mvs` and tie-break, yank `themis.package_yank.v1` and yank index, content-addressed immutable store layout, SLSA-style `themis.package_provenance.v1` with the exact LLVM pin and seed toolchain, reproducibility rule with `themis.reproducibility_report.v1` and `themis.resolver_determinism_report.v1`, closed error and warning codes, JSON Schema, seed package, seed evidence and `check-package.py`; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.43. | THEMIS-INDEX-001 |
| 0.0.44 | 31 December 2026 | PATCH: republished the Apple ARM64 ABI profile artifact at version 0.0.2 (THEMIS-ABI-001, ABI profile version 0.0.1) with the deterministic identifier escaping rule of §3.3 (`_xHH` for bytes outside `[A-Za-z0-9]`, `__` segment separator, injective, examples table, `themis_const` row, `symbol_native` pattern `^[A-Za-z_][A-Za-z0-9_]*$`), completed §8.3 `themis.abi_suite.v1` rules (`id`, `evidence_ref`, schema validation, `suite_hash` over canonical JSON, no dropped case) and §9.3 item 7 recording the `themis-llvm` 0.0.1 divergence; republished the preservation artifact at version 0.0.2 (THEMIS-PRES-001, record schema version 1.0) with DB-0.1 §5.1 terminators closed to `return` and `cond_br` without block arguments or block parameters, §5.3 naming `br`/`switch`/`unreachable`/block parameters outside the subset and §5.4 stating the `PRES-04` gate rule; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.44. | THEMIS-INDEX-001 |
| 0.0.45 | 31 December 2026 | PATCH: published part 1 of the standard library companion artifact under `spec/stdlib/` (THEMIS-STDLIB-001, version 0.0.1) covering the six foundation clusters of WP-22 with the reloadable-unit conventions of DR-ARCH-D13, a module inventory of nine modules, closed error-code tables (`STD-E-<AREA>-NN`), capability and effect rules and conformance IDs `STD-COR-01` to `STD-TST-03`; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.45. | THEMIS-INDEX-001 |
| 0.0.46 | 31 December 2026 | PATCH: published part 2 of the standard library companion artifact under `spec/stdlib/` (THEMIS-STDLIB-001, version 0.0.2) covering the three system-layer clusters of WP-23 (Filesystem, Process and OS, Crypto) with seven new modules, seventeen new closed error codes `STD-E-FS-01` to `STD-E-CRY-05`, explicit capability and effect requirements and conformance IDs `STD-FS-01` to `STD-CRY-03`, and completed the negative fixture expectations of four part-1 error codes; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.46. | THEMIS-INDEX-001 |
| 0.0.47 | 31 December 2026 | PATCH: published part 3 of the standard library companion artifact under `spec/stdlib/` (THEMIS-STDLIB-001, version 0.0.3) covering the three network-layer clusters of WP-24 (Network transport, Network protocols, HTTP framework) with nine new modules, thirty new closed error codes `STD-E-NET-01` to `STD-E-HTT-10`, the attenuable `network` capability class on every network access, the seven network API MUST items of [THEMIS-LANG-LDS-001 §11] each with a fixture row, and conformance IDs `STD-NET-01` to `STD-HTT-05`; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.47. | THEMIS-INDEX-001 |
| 0.0.48 | 31 December 2026 | PATCH: published part 4 of the standard library companion artifact under `spec/stdlib/` (THEMIS-STDLIB-001, version 0.0.4) covering the Agent SDK cluster of WP-25 (Agent SDK) with two new modules (`std.agent.tool`, `std.agent.policy`), eleven new closed error codes `STD-E-AGT-01` to `STD-E-AGT-11`, a capability policy over the closed capability class and rights sets with a static compile and verification refusal and a runtime dispatch refusal `STD-E-AGT-08`, the WP-25 refusal fixture for a tool call outside its capability policy, and conformance IDs `STD-AGT-01` to `STD-AGT-06`; the artifact now covers all thirteen clusters; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.48. | THEMIS-INDEX-001 |
| 0.0.49 | 31 December 2026 | PATCH: republished the Apple ARM64 ABI profile and execution model companion artifact at version 0.1.0 (THEMIS-ABI-001, ABI profile version 0.0.1), a MINOR bump of that artifact under its §9.1 that extends the closed host runtime symbol set of §3.4 from eight to sixteen symbols with `_themis_rt_clock_monotonic`, `_themis_rt_clock_wall`, `_themis_rt_log_write`, `_themis_rt_task_spawn`, `_themis_rt_task_join`, `_themis_rt_task_cancel`, `_themis_rt_task_checkpoint` and `_themis_rt_module_meta`, traced to `spec/stdlib/themis-stdlib.md` §4, §5, §6 and §7; the extended table keeps the closed-set discipline; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.49. | THEMIS-INDEX-001 |
| 0.0.50 | 31 December 2026 | PATCH: republished the diagnostics schema and code registry companion artifact at version 0.0.5 (THEMIS-DIAG-REG-001, diagnostics `schema_version` 1.2 unchanged, registry version 0.0.5) adding the single `tir` code `TIR-CHANGE-CLASS-01` for the `LOAD-05` layout, export or signature change-class rule of DR-ARCH-D13 and `spec/stdlib/themis-stdlib.md` §1.5, 121 codes across the same 13 categories (tir 9), remediation never `MachineApplicable`; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.50. | THEMIS-INDEX-001 |
| 0.0.51 | 31 December 2026 | PATCH: republished the Apple ARM64 ABI profile and execution model companion artifact at version 0.2.0 (THEMIS-ABI-001, ABI profile version 0.0.1), a MINOR bump of that artifact under its §9.1 that extends the closed host runtime symbol set of §3.4 from sixteen to eighteen symbols with `_themis_rt_module_meta_self` and `_themis_rt_module_meta_value` (FNV-1a-64 field accessor for the registered module's metadata record), traced to `std.test.introspect` (THEMIS-STDLIB-001 §7.2, `spec/stdlib/themis-stdlib.md`); the extended table keeps the closed-set discipline; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.51. | THEMIS-INDEX-001 |
| 0.0.52 | 31 December 2026 | PATCH: republished the Apple ARM64 ABI profile and execution model companion artifact at version 0.3.0 (THEMIS-ABI-001, ABI profile version 0.0.1), a MINOR bump of that artifact under its §9.1 that extends the closed host runtime symbol set of §3.4 from eighteen to thirty-six symbols with the seventeen WP-23 system-layer symbols of `std.fs.file`, `std.fs.dir`, `std.os.process` and `std.crypto.random` (THEMIS-STDLIB-001 §8, §9, §10) and `_themis_rt_capability_grant`, adds startup step 1b `_themis_rt_process_init(argc, argv)` to §3.2, reconciles the `entry_grants` record of §3.5 and §7.1 to `{capability_symbol_id, boundary, class, audit}` provisioned for program and library objects, states the `Text` argument convention `(ptr, len)`, and updates the schema title and `entry_grants` item shape to 0.3.0; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed; updated §1.1, §1.2 and §10; no decision row changed (77 DECIDED and 1 OPEN); aligned the version header, release set and §1 inventory to 0.0.52. | THEMIS-INDEX-001 |
| 0.0.53 | 31 December 2026 | PATCH: closed D-31 with decision record DR-LDS-D31 (the cryptographic hash and keyed message authentication primitives of `std.crypto.digest` are fixed for V1 to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104), closed primitive selectors, key 0 to 64 bytes, 32-byte tag, constant-time comparison, module stays pure source, FNV-1a-64 rejected as a cryptographic claim); republished the standard library companion artifact at version 0.0.5 (THEMIS-STDLIB-001) with the additive algorithm traceability in §10.2, §10.5, §15 and the revision history; added the decision row to §3, updated §1.1, §1.2, §7 and §10; the register now counts 78 DECIDED and 1 OPEN rows (O-15); aligned the version header, release set and §1 inventory to 0.0.53. | THEMIS-INDEX-001 |
| 0.0.54 | 31 December 2026 | PATCH: added the V1 language prerequisites of BP-Q-11 at the specification level. THEMIS-LANG-LDS-001 §4.5 fixes fourteen predeclared core functions (`text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat`, `int_xor`, `int_and`, `int_or`, `int_not`, `int_shl`, `int_shr`) written with the existing call syntax, so the grammar artifact stays at version 0.0.38 unchanged; Text and Bytes are byte-oriented, range failure is `Option` absence `none`, the four allocating functions take the explicit allocator argument and an enclosing region, and the six bitwise functions wrap over 64-bit two's-complement patterns with a modulo-64 shift count and arithmetic right shift; §4.6 documents bounded iteration as recursion with a declared recursion depth budget recorded in TIR metadata `recursion_budget` (provisional default 1024 frames) whose exhaustion is a `resource_exhaustion` panic reported by a `resource_quota` runtime check. Republished the TIR schema companion artifact at schema version 0.0.8 and canonical form version 0.0.8 (nine primitive instruction kinds, 47 instruction kinds, optional `recursion_budget` metadata record, all fixtures re-baselined under the 0.0.8 version tuple); updated §1.1, §1.2, §7 and §10; addressed BP-Q-11 in the build plan (0.0.19); the register still counts 78 DECIDED and 1 OPEN rows (O-15); aligned the version header, release set and §1 inventory to 0.0.54. | THEMIS-INDEX-001 |
