# Themis Preservation Contract and Trusted Computing Base Manifest Companion Artifact, version 0.0.6

## Companion artifact: critical pass inventory, per-pass preservation contracts, differential compiler fuzzing, defined-behaviour TIR subset and per-profile TCB manifests with assumption records

**Document ID:** THEMIS-PRES-001  
**Version:** 0.0.6  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §6.3; §19 Stage C; THEMIS-ASSURANCE-SPEC-001 §10, §11, §12  
**Date:** 2 January 2027  
**Owner:** Assurance Specification ([THEMIS-ASSURANCE-SPEC-001 §11](../assurance/themis-assurance-spec.md)) and Architecture Specification ([THEMIS-ARCH-LANG-001 §6.3](../architecture/themis-architecture-spec.md))  
**Decision records:** [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md), [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md), [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md), [DR-ASR-D16](../../docs/decisions/DR-ASR-D16.md), [DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md), [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md), [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)  
**Schema file:** [`spec/preservation/themis-preservation-and-tcb.schema.json`](themis-preservation-and-tcb.schema.json)  
**Record kinds:** `themis.preservation_contract.v1`, `themis.preservation_run.v1`, `themis.assumption_record.v1`, `themis.tcb_manifest.v1`  
**Seed manifest examples:** [`tcb-manifest.development.json`](tcb-manifest.development.json), [`tcb-manifest.staging.json`](tcb-manifest.staging.json), [`tcb-manifest.production.json`](tcb-manifest.production.json)  
**Check tool:** [`spec/preservation/check-preservation.py`](check-preservation.py)

## 0. Authority and scope

This document is the versioned normative companion artifact required by WP-13 of the [build plan](../../docs/plan/build-plan.md) ("Compiler preservation and TCB composition") and by GATE-05 of the same plan. It publishes the concrete record formats that [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md) (D-05, per-pass preservation contract for critical TIR passes, mandatory differential execution, bounded translation validation, TIR-to-LLVM lowering and LLVM passes in the TCB) and [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md) (D-06, minimal explicit trusted computing base per assurance profile, assumption records, published TCB manifest) require. It implements the manifest format fixed by [THEMIS-ASSURANCE-SPEC-001 §11](../assurance/themis-assurance-spec.md) and the assumption record shape of [THEMIS-ASSURANCE-SPEC-001 §12](../assurance/themis-assurance-spec.md).

The owning specifications remain the single normative definition of the compiler pipeline ([THEMIS-ARCH-LANG-001 §6](../architecture/themis-architecture-spec.md)), the TIR model ([THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md)), the VM bytecode format ([THEMIS-BYTECODE-001](../bytecode/themis-bytecode.md)) and the assurance statuses and promotion policy ([THEMIS-ASSURANCE-SPEC-001 §4, §17](../assurance/themis-assurance-spec.md)). If this artifact and an owning specification differ, the owning specification wins.

Authority boundaries:

- [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md) owns the per-pass preservation contract obligation, the mandatory differential-execution baseline, bounded translation validation as an evidence kind distinct from proof, and the rule that TIR-to-LLVM lowering and every enabled LLVM pass are explicit TCB members.
- [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md) and [THEMIS-ASSURANCE-SPEC-001 §11, §12](../assurance/themis-assurance-spec.md) own the per-profile TCB composition, the profile rules, the manifestation fields (identity, version, content hash, role, justification), the assumption record fields and the rule that the compiler is never authoritative for its own claims.
- [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) owns the TIR document model, the 22 type kinds, the 54 instruction kinds of the current published 0.0.10 schema surface (53 in the 0.0.9 V1 no-import emission tuple consumed by this artifact; `dispatch_external` is the additive 0.0.10 kind), the 11 switch pattern kinds, the 5 terminator kinds and the 7 region kinds. Section 5 of this document selects a *subset* of that model for differential execution; it adds no TIR field and changes no TIR rule.
- [THEMIS-BYTECODE-001](../bytecode/themis-bytecode.md) owns the VM bytecode container, the closed v0.0.1 instruction set (`const`, `let`, `binop` over `add`, `sub`, `mul`, `eq`, `lt`, `call`), the terminators `return` and `cond_br`, the deterministic trap codes `VM-07` and `VM-08` and the one-pass load-time validator.
- [THEMIS-ABI-001](../abi/themis-abi-arm64.md) owns the Apple ARM64 ABI profile, the `themis.build_provenance.v1` record, the `themis.transform_record.v1` transformation record and the pinned toolchain values reused in section 7.
- [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) owns the `jcs-rfc8785-1` canonical JSON profile and the versioned hash record `{canonicalization_version, hash_algorithm, digest}` reused for the manifest content hash of section 3.7.
- [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md), [DR-ASR-D16](../../docs/decisions/DR-ASR-D16.md) and [DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md) own the independent verifier obligation split, the error-path coverage definition and the proof-carrying split; this artifact only names those components as TCB base members.

Scope limits of version 0.0.6 are stated in section 8.

## 1. Critical pass inventory

This section is the V1 critical-pass inventory for the pipeline from TIR down to execution, at the release set that contains this publication. It is derived from the crate list actually tracked under `compiler/crates/**` at this revision (themis-tir, themis-tir-lower, themis-verify, themis-bytecode, themis-vm, themis-runtime and the Stage A/B front-end crates) and from the published TIR schema artifact 0.0.10 (whose V1 no-import emission tuple `0.0.9` is the tuple consumed by this artifact and its evidence), bytecode 0.0.2 and ABI profile 0.0.1 artifacts. A pass or component that is required by D-05 or D-06 but not yet implemented is listed with status `not implemented` rather than omitted; a future release records it as built and must attach its preservation contract before promotion.

### 1.1 Classification keys

- **Kind.** `producer` (source-side construction of canonical TIR; output is validated, not a TIR-to-TIR transformation), `tir-pass` (a TIR-to-TIR transformation; critical per D-05), `lowering` (TIR to a different representation: LLVM IR or bytecode), `toolchain-pass` (a pass inside the pinned LLVM toolchain), `runtime` (an execution component), `base-tcb` (a D-06 base member or a D-06 runtime-evolution component or an assurance component).
- **Disposition.** `differential-contract` (must carry a per-pass preservation contract with differential execution as the mandatory baseline, section 2), `tcb-member` (explicit TCB member in every profile manifest, D-05 or D-06), `producer-boundary` (untrusted producer whose output is consumed only after the canonical decoder and the independent verifier).
- **Preservation evidence.** `required` when the component is a critical TIR-to-TIR pass; `not applicable` for the others, with the stated reason.

### 1.2 Inventory (THEMIS-PRES-001 v0.0.6)

| Pass ID | Component | Input -> Output | Kind | Status at this revision | Disposition | Preservation evidence |
|---|---|---|---|---|---|---|
| P-01 | `themis-tir-lower` (ANS typed AST -> canonical TIR) | typed AST of grammar v1.1 -> canonical TIR 0.0.9 | producer | implemented (`compiler/crates/tir-lower`) | producer-boundary; output consumed only after TIR decoder (P-08) and verifier (P-09) | not applicable: source-to-TIR construction is not a TIR-to-TIR transformation |
| P-02 | `tir-opt` (constant folding and dead-code elimination on canonical TIR) | canonical TIR 0.0.9 -> canonical TIR 0.0.9 | tir-pass | **not implemented**; designated critical TIR-to-TIR pass for WP-13 (dev card after this publication) | differential-contract; until validated it is listed in the TCB manifest (section 3; entry `TCB-TIR-OPT`) | required: `differential-execution` on the frozen corpus plus the fuzz corpus of section 4; `bounded-translation-validation` where a validator exists |
| P-03 | `themis-llvm` (TIR -> LLVM IR lowering) | canonical TIR 0.0.9 -> LLVM IR text | lowering | implemented (`compiler/crates/llvm`); the linked executable is byte-reproducible (section 3.8) | tcb-member in every profile (D-05); alive-tv run in CI is bounded translation-validation evidence, never proof | not applicable at TIR level; TCB entry `TCB-LLVM-LOWER` |
| P-04 | LLVM passes enabled for the build | LLVM IR -> LLVM IR | toolchain-pass | implemented (`compiler/crates/llvm/src/build.rs`): `-O0` is the default (pinned clang baseline pipeline), `-O1` and `-O2` are opt-in; the enabled pass sets are declared in section 3.8, frozen by `TCB-LLVM-PASSES` and recorded per build as `opt_level`, `llvm_pass_flags` and `llvm_passes` | tcb-member; the enabled pass names and the pinned toolchain are frozen by WP-11 and recorded per release | not applicable; TCB entry `TCB-LLVM-PASSES`; differential agreement at `-O1`/`-O2` is empirical evidence in `tests/native` (`opt` group), never a proof |
| P-05 | `themis-bytecode` compiler (TIR -> VM bytecode container) | canonical TIR 0.0.9 -> bytecode 0.0.2 container | lowering | not implemented (WP-12) | tcb-member unless a declared mechanism covers it; the load-time validator checks bytecode safety, not compiler semantic preservation | not applicable at TIR level; TCB entry `TCB-BYTECODE-LOWER` |
| P-06 | VM bytecode decoder and one-pass load-time validator (`themis-bytecode`) | bytecode bytes -> validated container | base-tcb | decoder and validator implemented in `compiler/crates/bytecode` for the bytecode 0.0.2 subset (DB-1.0) | tcb-member in every profile (D-06 base; D-02) | not applicable; TCB entry `TCB-BYTECODE-DECODER` |
| P-07 | VM interpreter, execution tier 0 (`themis-vm`) | validated container -> value or deterministic trap | runtime | minimal-subset evaluator implemented in `compiler/crates/vm` (`i64`, `bool`, `unit`; `const`, `let`, `binop`, `call`; `return`, `cond_br`) | tcb-member in every profile (D-06; D-29); cross-checked against the reference evaluator (`VM-DIFF-01`) | not applicable: runtime cross-check, not a TIR-to-TIR pass; TCB entry `TCB-VM-INTERP` |
| P-08 | Canonical TIR decoder and canonical-form check (`themis-tir`, bounded decoder in `themis-verify`) | TIR bytes -> canonical TIR document | base-tcb | decoder and canonical check implemented | tcb-member in every profile (D-06 base) | not applicable; TCB entry `TCB-TIR-DECODER` |
| P-09 | Independent verifier `tir-verify` 0.1.0, ruleset `themis-verify.obligations.v3` 0.2.0 (`themis-verify`) | canonical TIR -> claims and evidence | base-tcb | implemented (`compiler/crates/verify`) | tcb-member in every profile (D-06 base; D-03) | not applicable; TCB entry `TCB-VERIFIER` |
| P-10 | Policy engine | claims, evidence, assumptions -> promotion decision | base-tcb | not implemented (WP-18) | tcb-member in every profile (D-06 base) | not applicable; TCB entry `TCB-POLICY` |
| P-11 | Decision-record emitter and append-only audit store | promotion decision -> decision record | base-tcb | not implemented (WP-18) | tcb-member in every profile (D-06 base) | not applicable; TCB entry `TCB-DECISION-EMITTER` |
| P-12 | Proof-checker kernel (where a proof path is used) | proof object -> accept or reject | base-tcb | conditional on D-17; logic and kernel selection pending the E25 prototype; no `proven_static` claim is allowed before selection | tcb-member when a proof path is used (D-06; D-17) | not applicable; TCB entry `TCB-PROOF-KERNEL`, acceptance state `pending` for the development profile until selected |
| P-13 | Reference TIR evaluator (`themis-tir-ref` design name; WP-12) | canonical TIR in the defined-behaviour subset -> value or deterministic trap | runtime | not implemented (WP-12) | untrusted oracle input for preservation evidence; its results are evidence, not a TCB member asserted as correct by itself; where it is used as an oracle its implementation identity and version are recorded in every preservation run | not applicable; oracle identity recorded per run |
| P-14 | Module loader | bytecode container -> loaded module generation | base-tcb | not implemented (D-13) | tcb-member runtime-evolution (D-06; D-13) | not applicable; TCB entry `TCB-RT-LOADER` |
| P-15 | Generation-ID allocator | module installation -> generation identity | base-tcb | not implemented (D-13) | tcb-member runtime-evolution | not applicable; TCB entry `TCB-RT-GENID` |
| P-16 | Reachability registry | handle classes -> reachable generations | base-tcb | not implemented (D-13) | tcb-member runtime-evolution | not applicable; TCB entry `TCB-RT-REACH` |
| P-17 | Migration-contract validator | state snapshot, module change -> accept or reject | base-tcb | not implemented (D-13) | tcb-member runtime-evolution | not applicable; TCB entry `TCB-RT-MIGRATION` |
| P-18 | Supervisor | process lifecycle -> restart and recovery | base-tcb | not implemented (D-13) | tcb-member runtime-evolution | not applicable; TCB entry `TCB-RT-SUPERVISOR` |

### 1.3 The designated critical TIR-to-TIR pass

At this revision the repository contains **zero** implemented TIR-to-TIR transformation passes: `compiler/crates/` has the producer (`themis-tir-lower`), the TIR model and decoder (`themis-tir`), the verifier (`themis-verify`), the bytecode decoder/validator (`themis-bytecode`) and the minimal VM evaluator (`themis-vm`). To give WP-13 a concrete object, this publication designates **P-02 `tir-opt`** as the first critical TIR-to-TIR pass, with the minimal transformation set `constant-fold` and `dce` over canonical TIR 0.0.9. The pass is implemented by a later development card under WP-13; until it has preservation evidence it appears in the TCB manifest with coverage `uncovered` and is not promoted. The pass identity and version are recorded in the manifest entry and in every preservation contract and run record for it.

### 1.4 Rule

For every pass whose Kind is `tir-pass` (currently P-02) the release MUST record one preservation contract (section 2) whose evidence has `defect_count` 0, or the pass MUST be named in the TCB manifest of every profile that ships it. A pass never leaves the TCB manifest silently: the manifest entry is removed only in a release that attaches the contract and its evidence. A pass whose preservation evidence is missing, stale, or has a non-zero defect count is `uncovered` in the manifest and blocks promotion in staging and production unless explicitly accepted with independent approval.

## 2. Per-pass preservation contract format

A preservation contract is the standalone record `themis.preservation_contract.v1`. It declares, for one pass at one version, the behaviour claim it makes, the mechanism that discharges the claim and the evidence produced by that mechanism (D-05).

### 2.1 Record fields

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | Always `"1.0"` for this schema family. |
| `canonicalization_version` | string | Always `"jcs-rfc8785-1"` (D-19). |
| `record_kind` | string | `"preservation_contract"`. |
| `contract_id` | string | `^PRES-CONTRACT-[A-Z0-9][A-Z0-9-]*$`; unique in the release. |
| `pass_id` | string | Pass identifier from the inventory, for example `tir-opt`. |
| `pass_version` | string | Version of the pass build the claim applies to. |
| `contract` | string | The exact claim: `"preserves observable behaviour on the defined-behaviour TIR subset of section 5, for every input in that subset"`. |
| `defined_behaviour_subset` | string | Versioned identifier of the subset used, `DB-1.0` for this publication (`DB-0.1` is the older, narrower subset). |
| `mechanisms` | array | Non-empty; MUST contain `"differential-execution"` (mandatory baseline, D-05); MAY also contain `"bounded-translation-validation"` where a validator exists. Closed values: `differential-execution`, `bounded-translation-validation`. |
| `tir_schema_version` | string | TIR schema version the contract ranges over; `"0.0.9"` at this publication (the V1 no-import emission tuple within the accepted `0.0.7`-`0.0.10` compatibility window; the additive `0.0.10` external-reference constructs are outside DB-1.0). |
| `evidence` | object | Required evidence record of the run that discharges the contract: `run_id`, `run_record_hash` (D-01 hash record of the referenced `themis.preservation_run.v1` record), `corpus_id`, `seeds` (non-empty integer array), `duration_ms` (integer >= 0), `defect_count` (MUST be 0), `result` (`"no_disagreement"`). |
| `validator` | object or null | Present when `bounded-translation-validation` is in `mechanisms`: `{validator_id, validator_version, bound}` where `bound` names the resource bound. Null otherwise. |
| `limits` | string | Non-empty; states that differential execution is an empirical oracle over the exercised inputs and bounded validation is incomplete (D-05). |
| `promotion_eligible` | boolean | MUST be `true`; a contract with `false` is not a contract. |

### 2.2 Promotion rule

A pass is promoted only with a contract record whose `mechanisms` contains `differential-execution` and whose `evidence.defect_count` is 0 and whose referenced run record validates. A disagreement (any `defect_count` above 0) blocks the release; the pass stays `uncovered` in the TCB manifest. A bounded translation-validation result, including an alive-tv run over LLVM IR, is recorded as bounded translation-validation evidence and is never recorded as a proof (D-05).

## 3. TCB manifest schema per assurance profile

The TCB manifest is the standalone record `themis.tcb_manifest.v1`. Each assurance profile (`development`, `staging`, `production`) publishes its own manifest; there is no universal manifest inherited across profiles (D-06, [THEMIS-ASSURANCE-SPEC-001 §11](../assurance/themis-assurance-spec.md)).

### 3.1 Manifest fields

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `canonicalization_version` | string | `"jcs-rfc8785-1"`. |
| `record_kind` | string | `"tcb_manifest"`. |
| `manifest_id` | string | `^TCB-MAN-[A-Z0-9][A-Z0-9-]*$`; unique. |
| `manifest_version` | string | Version of the manifest record, for example `"0.0.1"`. |
| `assurance_profile` | string | Closed set `development`, `staging`, `production` (D-07). |
| `tir_schema_version` | string | TIR schema version the manifest ranges over; `"0.0.9"` at this publication (the V1 no-import emission tuple within the accepted `0.0.7`-`0.0.10` compatibility window; the additive `0.0.10` external-reference constructs are outside DB-1.0). |
| `release_set` | string | Release-set version of the publication; `"0.0.42"` for the seed manifests. |
| `tcb_entries` | array | Non-empty; each entry per section 3.2. |
| `assumption_records` | array | Non-empty; each assumption record per section 3.3. |
| `profile_delta` | object | `{inherits_from: "development" \| "staging" \| null, entries_validated_here: [entry_id], entries_explicitly_accepted_here: [entry_id], entries_unvalidated_here: [entry_id]}`; records the per-profile delta. For `development` `inherits_from` is null; for `staging` and `production` it is the lower profile name and the three lists partition the profile's non-base entries. |
| `assurance_package_ref` | object or null | D-01 hash record of the assurance package in which the manifest hash is bound ([THEMIS-ASSURANCE-SPEC-001 §8.1](../assurance/themis-assurance-spec.md)); required non-null in `production`. |
| `independent_reviewer` | object or null | `{reviewer_ref, author_ref, distinct: true}`; required in `production` with `distinct` true ([THEMIS-ASSURANCE-SPEC-001 §17.2](../assurance/themis-assurance-spec.md)). |
| `manifest_hash` | object | The D-01 hash record `{canonicalization_version, hash_algorithm, digest}` computed by the rule of section 3.7. |
| `signatures` | array | Optional TUF-style role-separated signatures; excluded from the manifest content hash. |

### 3.2 TCB entry fields

| Field | Type | Rule |
|---|---|---|
| `entry_id` | string | `^TCB-[A-Z0-9][A-Z0-9-]*$`; unique in the manifest. |
| `component` | string | Component identity, for example `themis-verify` or `tir-opt`. |
| `component_kind` | string | Closed set: `tir_decoder`, `verifier`, `proof_checker_kernel`, `policy_engine`, `decision_record_emitter`, `compiler_tir_pass`, `tir_lowerer`, `llvm_lowering`, `llvm_pass`, `llvm_toolchain`, `bytecode_lowering`, `bytecode_decoder_validator`, `vm_interpreter`, `runtime_evolution`, `validator`, `other`. |
| `version` | string | Pinned component version; the literal `"pending"` is allowed only when `acceptance.state` is `planned`. |
| `content_hash` | object or null | D-01 hash record `{canonicalization_version, hash_algorithm, digest}` of the component artifact; MUST be non-null unless `acceptance.state` is `planned`. |
| `role` | string | Role in the assurance chain, for example `canonical TIR decoding`, `independent obligation checking`, `runtime tier 0`. |
| `justification` | string | Non-empty; why the component is trusted rather than validated, or the reason it is a D-06 base member. |
| `coverage` | string | Closed set: `base_member` (D-06 base member), `validated` (covered by a declared preservation mechanism), `uncovered` (no declared mechanism covers it). |
| `acceptance` | object | `{state, justification?, independent_approval?, approver_role?, approval_record_ref?}`; `state` is one of `validated`, `explicitly_accepted`, `development_only`, `planned`. `explicitly_accepted` requires a non-empty `justification`, `independent_approval` true, a non-empty `approver_role` and a non-empty `approval_record_ref`. |

Consistency rules enforced by the schema:

- `coverage: "validated"` requires `acceptance.state: "validated"`.
- `acceptance.state: "planned"` requires `content_hash: null` and `version: "pending"`, and is forbidden in `staging` and `production`.
- Every base member of D-06 in section 3.4 is present with `coverage: "base_member"`, except an explicitly conditional component (proof-checker kernel) which is present with `acceptance.state: "planned"` in `development` and must be `validated` or `explicitly_accepted` before a profile uses a proof path.

### 3.3 Assumption record fields

Assumption records are not TCB members by default (D-06). Each record is the shape `themis.assumption_record.v1` with the fields required by [THEMIS-ASSURANCE-SPEC-001 §12](../assurance/themis-assurance-spec.md):

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `canonicalization_version` | string | `"jcs-rfc8785-1"`. |
| `record_kind` | string | `"assumption_record"`. |
| `assumption_id` | string | `^ASM-[A-Z0-9][A-Z0-9-]*$`; stable across releases. |
| `owner` | string | Accountable role, for example `maintainer`. |
| `scope` | string | Non-empty; the boundary the assumption covers. |
| `rationale` | string | Non-empty; why the assumption is accepted or pending. |
| `review_trigger` | string or null | Condition that triggers review; at least one of `review_trigger` and `expiry` MUST be non-null. |
| `expiry` | string or null | ISO 8601 date `YYYY-MM-DD`; at least one of `review_trigger` and `expiry` MUST be non-null. |
| `dependent_claim_ids` | array | Array of claim identifiers that depend on the assumption; MAY be empty when no claim yet depends on it (recorded explicitly, never omitted). |
| `acceptance_state` | string | Closed set: `accepted`, `unaccepted`, `pending`, `expired`. An unaccepted, pending or expired assumption in scope for a mandatory obligation is treated as `unknown` and blocks promotion; `production` requires every in-scope assumption `accepted` with `owner`, `scope` and a review trigger or expiry. |
| `provenance` | object | `{source, locator?, artifact_digest?}`; `source` is non-empty; `artifact_digest` is a D-01 hash record when present. |

The six required assumption classes for this publication are the host toolchain, the pinned LLVM toolchain, the seed compiler, the operating system, the hardware and the cryptographic infrastructure (D-06; [THEMIS-ASSURANCE-SPEC-001 §11](../assurance/themis-assurance-spec.md)).

### 3.4 Base members per profile (D-06)

Every profile lists at least:

- P-08 canonical TIR decoder, bounded decoding and canonical-form check (`TCB-TIR-DECODER`);
- P-09 independent verifier with its rule set and version (`TCB-VERIFIER`);
- P-12 proof-checker kernel where a proof path is used (`TCB-PROOF-KERNEL`, with proof logic name and version and proof-object format and version on the entry);
- P-10 policy engine and P-11 decision-record emitter (`TCB-POLICY`, `TCB-DECISION-EMITTER`);
- every compiler pass that no declared preservation mechanism covers (`TCB-TIR-OPT` while uncovered; `TCB-LLVM-LOWER`, `TCB-LLVM-PASSES`, `TCB-BYTECODE-LOWER`);
- P-06 bytecode decoder and load-time validator (`TCB-BYTECODE-DECODER`), P-07 VM interpreter (`TCB-VM-INTERP`);
- P-14 to P-18 runtime-evolution components: module loader, generation-ID allocator, reachability registry, migration-contract validator, supervisor (`TCB-RT-LOADER`, `TCB-RT-GENID`, `TCB-RT-REACH`, `TCB-RT-MIGRATION`, `TCB-RT-SUPERVISOR`).

### 3.5 Profile rules

| Rule | development | staging | production |
|---|---|---|---|
| Base members of section 3.4 present | required | required | required |
| `acceptance.state: "planned"` entry | allowed with justification | forbidden | forbidden |
| `coverage: "uncovered"` entry | allowed with `development_only` or `explicitly_accepted` | MUST be `validated` or `explicitly_accepted` with justification and independent approval | same as staging, no inheritance |
| `themis-llvm`, LLVM passes, LLVM toolchain entry | allowed with justification | validated or explicitly accepted with justification and independent approval | same as staging |
| `assumption_records` | recorded; `accepted` not required | recorded; `accepted` not required | every in-scope assumption `accepted` with owner, scope, review trigger or expiry |
| `assurance_package_ref` with the bound manifest hash | optional | optional | required, non-null |
| `independent_reviewer` distinct from the author | optional | optional | required, `distinct: true` |

No entry is inherited from the development profile without validation or explicit acceptance. A compiler or candidate module MUST NOT write its own TCB entry, its evidence, the policy or the promotion decision (D-06); the manifest is produced by the assurance tooling and signed under the role separation of [THEMIS-ASSURANCE-SPEC-001 §17.1](../assurance/themis-assurance-spec.md).

### 3.6 Seed manifest examples

- [`tcb-manifest.development.json`](tcb-manifest.development.json): the development profile, listing the implemented base members (`TCB-TIR-DECODER`, `TCB-VERIFIER`, `TCB-BYTECODE-DECODER`, `TCB-VM-INTERP`), the planned components as `planned` coverage `uncovered` entries (`TCB-TIR-OPT`, `TCB-LLVM-LOWER`, `TCB-LLVM-PASSES`, `TCB-BYTECODE-LOWER`, `TCB-POLICY`, `TCB-DECISION-EMITTER`, `TCB-PROOF-KERNEL`, the five runtime-evolution entries) with justification, and the six assumption records with acceptance state `pending`.
- [`tcb-manifest.staging.json`](tcb-manifest.staging.json): the same component list with no `planned` entries; every non-base entry is `validated` or `explicitly_accepted` with a justification, independent approval role and approval record reference, and the assumption records carry review triggers.
- [`tcb-manifest.production.json`](tcb-manifest.production.json): as staging, plus every assumption record `accepted`, a non-null `assurance_package_ref` and an `independent_reviewer` distinct from the author.

The three seeds are shape and rule demonstrations at the schema version of this publication; they are not evidence that the listed components exist or are validated. The component status at this revision is the inventory of section 1.

### 3.7 Manifest content hash rule

1. Serialize the manifest record as canonical JSON under `jcs-rfc8785-1` (I-JSON input, duplicate keys rejected, deterministic property order; D-19) after removing the top-level `manifest_hash` and `signatures` members. Excluded members are removed before canonicalization, not zeroed.
2. Compute the digest over the canonical UTF-8 bytes with `sha-256` (default) or `blake3` (allowed alternative); the algorithm is named in the record.
3. Record the result as `manifest_hash = {canonicalization_version: "jcs-rfc8785-1", hash_algorithm, digest}` with a 64-character lowercase hexadecimal digest. A bare digest is never accepted.
4. Changing one entry, one assumption record or any semantic field changes the digest. The assurance package records the manifest hash ([THEMIS-ASSURANCE-SPEC-001 §8.1](../assurance/themis-assurance-spec.md)); a claim that names a TCB is bound to that hash.

`spec/preservation/check-preservation.py` recomputes this digest for the seed manifests and rejects a mismatch.

### 3.8 Optimisation levels, declared LLVM pass sets and reproducible linking (WP-31)

The `themis-build` driver accepts `--opt O0` (the default), `--opt O1` and `--opt O2`; any other level fails with `BUILD-E-UNSUPPORTED-OPT` before an artefact is written. The IR compile and assembly flags embed exactly one `-O<level>`, keep `-g -gdwarf-5`, `-fno-omit-frame-pointer`, the pinned target triple and `-fno-color-diagnostics` (`compiler/crates/llvm/src/build.rs::ir_compile_flags`).

Each level enables the default optimisation pipeline of the pinned Apple clang 21.0.0 (`clang-2100.5.3.3`) toolchain. The declared pass sets are the deduplicated pass names reported by `clang -target arm64-apple-macosx14.0.0 -O<level> -S -mllvm -print-pipeline-passes`, frozen as `LLVM_PASSES_O0`, `LLVM_PASSES_O1` and `LLVM_PASSES_O2` in `compiler/crates/llvm/src/build.rs`, carried in the `TCB-LLVM-PASSES` entry of the three profile manifests and recorded in every build record as `llvm_passes`:

| Level | Declared pass set (TCB-LLVM-PASSES) | `llvm_pass_flags` | Provenance `recipe_version` |
|---|---|---|---|
| `O0` (default) | Minimal pinned clang baseline (9 passes): `ee-instrument`, `always-inline`, `lower-matrix-intrinsics`, `loop-idiom-vectorize`, `coro-early`, `coro-split`, `coro-cleanup`, `globaldce`, `annotation-remarks` | `[]` | `themis.native_build.v1` |
| `O1` | Baseline plus the scalar, loop, interprocedural and vector families (66 passes): `mem2reg`, `instcombine`, `simplifycfg`, `sroa`, `early-cse`, `inline`, `function-attrs`, `reassociate`, `sccp`, `bdce`, `adce`, `memcpyopt`, `tailcallelim`, `loop-rotate`, `licm`, `loop-vectorize`, `loop-unroll`, `deadargelim`, `globalopt`, `globaldce`, `constmerge`, `annotation-remarks`, and the remaining names in `LLVM_PASSES_O1` | `["-O1"]` | `themis.native_build.v1+O1` |
| `O2` | `O1` plus `gvn`, `dse`, `slp-vectorizer`, `jump-threading`, `correlated-propagation`, `aggressive-instcombine`, `constraint-elimination`, `mldst-motion`, `move-auto-init`, `speculative-execution`, `extra-simple-loop-unswitch-passes` and the remaining names in `LLVM_PASSES_O2` (78 passes) | `["-O2"]` | `themis.native_build.v1+O2` |

The optimisation level is recorded in the build record (`opt_level`, `llvm_pass_flags`, `llvm_passes`, `ir_compile_flags`) and bound in the ABI-closed `themis.build_provenance.v1` record through `recipe_version` (`themis.native_build.v1` for the default `-O0` recipe, `themis.native_build.v1+O1` / `+O2` for the opt-in levels); the build record's `inputs.module_meta_sha256` and `outputs.output_digest` bind the provenance record and the linked executable. The `TCB-LLVM-PASSES` content hash is the `themis-llvm` source snapshot and pins the pass configuration.

The linked executable is byte-reproducible under the hermetic rules of ABI section 6.1: the link strips the debug map (`-Wl,-S`, removing the `N_OSO` stabs that carry object-file paths and mtimes), runs ld in deterministic mode (`-Wl,-reproducible`), links the host-runtime TLS provider against the system `Security` and `CoreFoundation` frameworks, and always writes a fixed-basename intermediate `<tmp>/themis_out` that is copied to `-o`. The content-derived `LC_UUID` and the ad-hoc signature identifier (`themis_out`) therefore do not depend on the output path or name. `provenance.reproducible` and `build.json.reproducible_binary` are `true`; the driver claims reproducibility only because two builds from identical inputs byte-compare equal and the executable runs. The `tests/native` suite verifies the byte equality of every artefact (including the linked executable) across output names and levels, runs both images, checks `LC_UUID` / `LC_CODE_SIGNATURE` / `Identifier=themis_out` / zero `N_OSO` entries, and records two identical `RESULTS.json` runs.

At `-O1`/`-O2` the emitted assembly listing is optimised; the ECMA-426 source-map and DWARF 5 projections are verified on the default `-O0` build in the `debug` group, and rows folded away by the optimiser fall back to the previous emitted line (the source-map projection rule). Differential agreement at `-O1`/`-O2` (native = reference = VM on the 21-case DB-0.1 corpus (the WP-27 constructs are covered by the DB-1.0 `wp27` group), and the optimiser changes the executable for 21/21 cases per level) is recorded in the `opt` group of `tests/native` as empirical evidence for the TCB pass set, not as a preservation proof; the pass set stays `uncovered` in every profile manifest.

## 4. Differential compiler fuzzing

WP-13 requires differential compiler fuzzing with a generator restricted to the well-defined TIR subset. The fuzzing input is never arbitrary bytes: the generator emits canonical TIR documents inside the defined-behaviour subset of section 5 and applies bounded mutations that stay inside the subset.

### 4.1 Generator and mutation contract

- **Generator identity.** `generator_id` names the generator implementation; `generator_version` pins it. The generator is seeded and deterministic: the same seed and configuration produce the same sequence of canonical TIR documents.
- **Input source.** Closed set: `subset_generator` (fresh generation inside DB-0.1) or `subset_generator_with_bounded_mutations` (fresh generation followed by bounded mutations that remain inside DB-0.1). Arbitrary bytes, malformed TIR, and programs outside DB-0.1 are not fuzz inputs for the differential oracle; the byte-level verifier decoder fuzz of [docs/design/verifier-fuzz-report.md](../../docs/design/verifier-fuzz-report.md) is a separate activity.
- **Bounded mutations.** Mutations operate on typed TIR fields and keep the document well-formed and inside DB-0.1: replace a `const` literal with another literal of the same type; replace a `binop` operator within the DB-0.1 operator set; replace a callee with another non-generic function of matching signature in the module; duplicate a block; replace a `br` target with another block of matching parameter types. A mutation that would leave DB-0.1 is discarded, not approximated.

### 4.2 Harness contract

A differential run compares, for every generated program and input vector, the observable behaviour under:

- the reference TIR evaluator (WP-12; P-13) as the oracle for the defined-behaviour subset;
- the VM path (bytecode produced by P-05 and executed by P-07);
- the native path (P-03 and P-04) where the native backend exists.

Observable behaviour is the canonical return value of the export `_themis_main`-equivalent TIR entry function, or the deterministic trap code (`VM-07` arithmetic overflow, `VM-08` call-depth bound) when the program traps. The subset has no observable side effects. Three-way disagreement, a crash, a hang beyond the declared duration bound, or execution unsupported by a path is a defect: a disagreement increments `defect_count`; a program outside the subset is recorded as `unsupported` and is not compared (never approximated). The oracle is an empirical check over the exercised inputs; a bounded translation-validation run is an evidence kind distinct from proof (D-05).

### 4.3 Run record (`themis.preservation_run.v1`)

Each preservation run, corpus run or fuzz run, records the fields required by WP-13 ("each preservation run records corpus, seeds, duration and defect count") and by [THEMIS-ASSURANCE-SPEC-001 §8](../assurance/themis-assurance-spec.md):

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `canonicalization_version` | string | `"jcs-rfc8785-1"`. |
| `record_kind` | string | `"preservation_run"`. |
| `run_id` | string | `^PRES-RUN-[A-Z0-9][A-Z0-9-]*$`; unique. |
| `run_kind` | string | Closed set `frozen_corpus`, `differential_fuzz`. |
| `pass_id` | string | Pass under test, for example `tir-opt`. |
| `pass_version` | string | Pass build version under test. |
| `mechanism` | string | Closed set `differential-execution`, `bounded-translation-validation`. |
| `corpus_id` | string | Non-empty; the frozen corpus identifier for `frozen_corpus`, or the generator configuration identifier for `differential_fuzz`. |
| `corpus_digest` | object | D-01 hash record of the input corpus or generated sequence. |
| `input_source` | string | For `differential_fuzz`: `subset_generator` or `subset_generator_with_bounded_mutations`; for `frozen_corpus`: `frozen_corpus`. |
| `generator_id` / `generator_version` | string or null | Required for `differential_fuzz`; null for `frozen_corpus`. |
| `defined_behaviour_subset` | string | `DB-1.0` for this publication. |
| `seeds` | array | Non-empty array of integers (seed values or replay data). |
| `duration_ms` | integer | >= 0; wall-clock duration of the run. |
| `cases` | integer | >= 1; number of executed programs. |
| `defect_count` | integer | >= 0; number of disagreements, crashes or hangs. Promotion requires 0. |
| `unsupported_count` | integer | >= 0; programs outside DB-1.0 not compared. |
| `oracle` | object | `{evaluator_id, evaluator_version, vm_path, native_path (boolean), tir_schema_version}`. |
| `output_digest` | object | D-01 hash record of the run output. |
| `environment` | object | `{os, architecture, host_toolchain, llvm_pin}`; pinned toolchain values per [THEMIS-ABI-001 §6](../abi/themis-abi-arm64.md). |
| `limitations` | string | Non-empty; empirical scope and bounds of the run. |
| `result` | string | Closed set `no_disagreement`, `disagreement`, `incomplete`. |

## 5. Defined-behaviour TIR subset for differential execution

The defined-behaviour subset is the part of TIR 0.0.9 on which the reference evaluator is total and deterministic and on which the reference evaluator, the VM path and the native path can be compared. The oracle only receives programs inside this subset; a program or construct outside it is `unsupported` and is never approximated ([DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md); [THEMIS-ASSURANCE-SPEC-001 §10](../assurance/themis-assurance-spec.md)). The current subset identifier is `DB-1.0`; `DB-0.1` is the older, narrower subset and remains documented as history in section 5.1.

### 5.1 Closed DB-1.0 (version 1.0)

DB-1.0 is the intersection of TIR 0.0.9 with the executable subset of bytecode 0.0.2 ([THEMIS-BYTECODE-001 §10 to §14, §18](../bytecode/themis-bytecode.md)), so the same program can be executed by all three paths. It is a strict superset of DB-0.1: every DB-0.1 program is a DB-1.0 program, and DB-1.0 adds the TIR 0.0.9 WP-27 constructs.

DB-1.0 adds to DB-0.1:

- **Types (closed four more):** `text`, `bytes` and `fn` (first-class function values), alongside `i64`, `bool` and `unit`.
- **Instructions (closed five more):** `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref` and `call_indirect`.
  - `const` of type `text` (the canonical text literal; the runtime value is the UTF-8 byte sequence of the literal) and `const` of type `bytes` (a lowercase, even-length hexadecimal literal).
  - `bytes_from_text(t, allocator, region)` copies the bytes of `t` into a fresh `bytes` value; `text_from_bytes(b, allocator, region)` copies the bytes of `b` into a fresh `text` value. Both are total byte copies with no encoding validation and no observable allocation failure; the explicit allocator and region identifiers are recorded metadata of the allocating form and have no observable DB-1.0 effect.
  - Allocating conversions are admitted in a function whose single region is a `region_alloc` or `arena` region (allocator and region identifiers recorded on the instruction) without requiring the `region_alloc` marker instruction or a `br` terminator; DB-1.0 carries no region, allocator or arena runtime semantics.
  - `bytes_eq` with `op` `eq` or `ne` compares two `bytes` values byte-wise and yields `bool`; it allocates nothing and has no effect.
  - `fn_ref` names a non-generic module function id and yields a value of `fn` type; `call_indirect` calls a `fn` value with arguments of the callee's signature and yields the callee's result. Function values may be passed as `fn`-typed arguments and bound by `let`; the callee is resolved by its module function id.
- **Metadata:** `requires` on a `grant` capability argument is carry-through type-checker/validator metadata with no DB-1.0 runtime value or observable behaviour. `text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat`, `int_bitwise`, `byte_text` and every other TIR 0.0.9 instruction remain outside DB-1.0 (bytecode 0.0.2 carries no op record for them).

### 5.1.1 Closed DB-0.1 (version 0.1, older subset; kept as history)

DB-0.1 is the older, narrower subset: the intersection of TIR 0.0.9 with the executable subset of bytecode 0.0.1 ([THEMIS-BYTECODE-001 §10 to §14, §18](../bytecode/themis-bytecode.md)). Every DB-0.1 program remains inside DB-1.0; the preservation contract and run records of this publication use the identifier `DB-1.0`.

Types (closed three): `i64`, `bool`, `unit`.

Instructions (closed): `const`, `let`, `binop`, `call`.

- `const` with a scalar literal of one of the three types ([THEMIS-TIR-SCHEMA-001 §1.6.1](../tir/themis-tir-schema.md)).
- `let` binding a display name to a value of the same type.
- `binop` with `op` from the closed five: `add`, `sub`, `mul` on two `i64` values producing `i64`; `eq`, `lt` on two `i64` values producing `bool`. `div`, `rem`, `ne`, `le`, `gt`, `ge`, `and`, `or` are outside DB-0.1.
- `call` to a non-generic function with matching argument and result types; generic functions are outside DB-0.1 unless referenced through a recorded non-generic specialization, which DB-0.1 does not admit.

Terminators (closed): `return`, `cond_br`. `cond_br` carries a `bool` condition and two target blocks that have no block arguments and no block parameters. `br` (whether or not it carries block arguments), block arguments on a terminator edge, block parameters and blocks that receive arguments are outside DB-0.1, because the executable subset of bytecode 0.0.1 has no block parameters and no block results ([THEMIS-BYTECODE-001 §10, §14](../bytecode/themis-bytecode.md)). `switch` and `unreachable` are outside DB-0.1.

`const_ref` to a `const` declaration is admitted only when the declaration has a DB-0.1 scalar type. `unary not` on `bool` is outside DB-0.1.

### 5.2 Deterministic semantics of DB-1.0

- `i64` arithmetic is exact signed 64-bit arithmetic with checked operations: `add`, `sub`, `mul` whose exact result lies outside the `i64` range trap deterministically with trap code `VM-07` and never wrap, saturate or depend on the host.
- Call depth is bounded at 256 nested frames; entering a call beyond the bound traps deterministically with trap code `VM-08`.
- Evaluation order is program order, operands left to right, call arguments left to right; the subset has no side effects.
- `bool` equality and ordering are not in DB-0.1 (`eq`/`lt` compare `i64` only); `unit` is the single value `unit`.
- There is no division, remainder, allocation, I/O, mutation, concurrency, exception or unwinding in DB-1.0, so no division-by-zero, allocation-failure, effect-order or unwind behaviour exists to specify. `bytes_from_text`/`text_from_bytes` allocate a fresh value whose bytes are copied unchanged; since allocation failure is outside the subset, the result is a total deterministic function of the operand bytes. `byte_text` (an `Option<Text>` result) and the other 0.0.8 text/bytes primitives remain outside DB-1.0.
- `text` and `bytes` values are finite byte sequences; `bytes_from_text` and `text_from_bytes` copy the bytes unchanged with no UTF-8 validation, and `bytes_eq` compares length and every byte. `fn_ref` yields a function value naming a module function id, and `call_indirect` evaluates the callee and arguments left to right and enters the named function under the same 256-frame call-depth bound (`VM-08`) as a direct call.
- An allocating conversion in a `region_alloc`/`arena` region has no region, allocator or arena observable behaviour in DB-1.0: the region and allocator identifiers are recorded metadata, the region is not created or destroyed at run time, and the result value is never invalidated by a region exit.

### 5.3 Outside DB-1.0 (unsupported, never approximated)

The additive TIR 0.0.10 external-reference constructs — `module.imports`, external `module_id` named types and `dispatch_external` — are outside DB-1.0; DB-1.0 admits no imports or external calls and the differential harness consumes only V1 no-import documents emitted on the 0.0.9 tuple. Every construct of TIR 0.0.9 not listed in section 5.1 is outside DB-1.0 at this version, including: terminators `br`, `switch` and `unreachable`; block arguments on a terminator edge and block parameters (including the join block parameter of an `if` expression); `f64`, `allocator`, `region`, `arena`, `capability`, `result`, `option`, `record`, `enum`, `tuple`, `array`, `slice`, `linear`, `atomic`, `borrow`, `param`; instructions `unary`, `const_ref` to a non-scalar, `tuple`, `record_literal`, `variant`, `field`, `array_literal`, `borrow`, `atomic`, `move`, `load_atomic`, `store_atomic`, `cas`, `dispatch`, `region_alloc`, `variant_payload`, `scrutinee_field`, `payload`, `unsupported_construct`, `alloc`, `task_spawn`, `task_join`, `scope_join`, `cancel`, `propagate`, `convert`, `ok`, `err`, `some`, `none`, `capability_grant`, `capability_derive`, `capability_revoke`, `panic`, `byte_text`, `text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat`, `int_bitwise`; switch patterns `variant`, `int`, `text`, `bool`, `wildcard`, `ident`, `record`, `ok`, `err`, `some`, `none`; regions other than the single `function_body` (or, for allocating conversions, single `region_alloc`/`arena`) region admitted in section 5.1, in particular `scope`, `task` and multi-region programs; modules marked `low_level` or carrying `runtime_checks`; generic parameters and specialization identities; `f64` edge semantics. A later version (`DB-1.x` or `DB-2.0`) promotes a construct only after the reference evaluator, the VM path and the native path agree on its deterministic semantics in a recorded run. TIR 0.0.9 adds `requires` on a `grant` capability argument (type-checker and validator metadata on the function argument, with no runtime value): `requires` carries no DB-1.0 observable behaviour, and the five WP-27 constructs (`bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect`) are promoted into DB-1.0 with `const` `text`/`bytes` operands; the `byte_text`/`Option<Text>` constructor and the other 0.0.8 text/bytes primitives remain outside DB-1.0 because the bytecode 0.0.2 op set and the DB-1.0 value model admit no `option`/`result` aggregate and no op record for them. A recorded run of `tests/preservation` (frozen corpus and 2000-case fuzz, defect_count 0) and the DB-1.0 `wp27` three-path differential of `tests/native` are the empirical evidence for the promotion; **DB-1.0 is reached** at this publication.

### 5.4 Subset rejection rule

The harness validates each input document against TIR 0.0.9 and then against DB-1.0. A document that validates against TIR 0.0.9 but fails DB-1.0 is recorded as `unsupported` (never executed, never approximated, never counted as a defect); a document that fails TIR 0.0.9 is rejected. The subset is a declared input boundary of the differential oracle, as D-05 requires. A pass or harness gate that classifies a document as inside DB-1.0 while the document uses a construct of section 5.3 (for example `br`, a block argument on a terminator edge, a block parameter or `byte_text`) returns a false `supported` decision and violates `PRES-04`; the gate MUST agree with the reference evaluator, the VM path and the bytecode projection on the same document.

## 6. Conformance test IDs

This artifact owns the preservation and TCB record conformance IDs:

| ID | Checks |
|---|---|
| `PRES-01` | Per-pass preservation contract and the critical-pass inventory of section 1. |
| `PRES-02` | Mandatory differential execution on the frozen corpus; a disagreement (`defect_count` > 0) blocks the release. |
| `PRES-03` | Bounded translation validation where a validator exists; a counterexample or `unknown` outside the bound, never a false `pass`. |
| `PRES-04` | Defined-behaviour subset as the oracle input boundary; a program outside DB-1.0 is `unsupported`, never approximated. |
| `PRES-05` | TIR-to-LLVM lowering and enabled LLVM passes are TCB members in every profile manifest. |
| `PRES-06` | Alive-tv CI evidence is recorded as bounded translation-validation evidence, distinct from proof. |
| `PRES-07` | A pass with no declared preservation mechanism is named in the TCB manifest (`uncovered`). |
| `PRES-08` | Injected pass-bug catch rate and corpus-size measurement recorded per release. |
| `PRES-09` | TCB cost per pass recorded per release. |
| `PRES-10` | Every preservation run record carries `corpus_id`, `seeds`, `duration_ms` and `defect_count`; a run missing any of them is rejected. |
| `PRES-11` | TCB manifest has the base members of section 3.4 and the runtime-evolution components, with entry identity, version, content hash, role and justification. |
| `PRES-12` | Development manifest may carry `planned` and `uncovered` entries with justification; staging and production reject `planned` and require every non-base entry `validated` or `explicitly_accepted` with independent approval. |
| `PRES-13` | Assumption records carry `assumption_id`, owner, scope, rationale, review trigger or expiry, dependent claim IDs, acceptance state and provenance; production requires every in-scope assumption `accepted`. |
| `PRES-14` | Manifest content hash equals the digest recomputed by section 3.7; changing one entry changes the digest. |
| `PRES-15` | Feasibility: inputs restricted to generator and bounded mutations inside DB-0.1; arbitrary bytes are never differential fuzz input. |
| `PRES-16` | Authority: a compiler or candidate module attempt to write its own TCB entry, evidence, policy or promotion decision is rejected. |
| `PRES-17` | TCB entry count, manifest size and change rate are measured per release. |

The `TCB-*` conformance IDs of [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md) (`TCB-BASE-01`, `TCB-RT-01`, `TCB-DEV-01`, `TCB-STG-01`, `TCB-PRD-01`, `TCB-DELTA-01`, `TCB-MAN-01`, `TCB-HASH-01`, `TCB-ASM-01`, `TCB-AUTH-01`, `TCB-SIZE-01`) apply to the same manifest records and are not redefined here.

The evidence artifacts for these IDs (preservation report, TCB manifest instances, fuzz report) are produced when the passes and the reference evaluator of WP-12 and WP-13 exist; this publication fixes the record formats they must use.

## 7. Relationship to the transformation record and build provenance

- `themis.transform_record.v1` ([THEMIS-ABI-001 §7.3](../abi/themis-abi-arm64.md)) records a concrete pass execution instance with input and output hashes. This artifact's `themis.preservation_contract.v1` and `themis.preservation_run.v1` record the pass-level claim and the evidence over a corpus; the two are linked by `pass_id` and `pass_version`.
- `themis.build_provenance.v1` ([THEMIS-ABI-001 §6.1](../abi/themis-abi-arm64.md)) records the pinned toolchain for a build. The manifest assumption records for the host toolchain, the pinned LLVM toolchain and the seed compiler cite that record's provenance values (`bundle`, `version`, `build`, `triple`, `sdk_version`, `os_version`).
- The ABI profile 0.0.1 pins the values this artifact's seed manifests reuse: Apple clang 21.0.0 (`clang-2100.5.3.3`), seed `rustc 1.101.0`, target `arm64-apple-macosx14.0.0`, host OS `27.3.1`. Assumption records are records of external boundaries, not evidence that those components are verified (D-06).

## 8. Version, compatibility and out-of-scope items

### 8.1 Version fields of this artifact

| Field | Value |
|---|---|
| Document ID | `THEMIS-PRES-001` |
| Artifact version | `0.0.6` |
| Schema version of the record family | `1.0` (`themis.preservation_contract.v1`, `themis.preservation_run.v1`, `themis.assumption_record.v1`, `themis.tcb_manifest.v1`) |
| Defined-behaviour subset version | `DB-1.0` |
| TIR schema consumed | `0.0.9` (V1 no-import emission tuple within the accepted `0.0.7`-`0.0.10` compatibility window; the additive `0.0.10` external-reference constructs are outside DB-1.0) |
| Bytecode format consumed | `0.0.2` (DB-1.0 intersection; `DB-0.1` history used `0.0.1`) |
| ABI profile consumed | `0.0.1` |
| Decision records implemented | DR-ARCH-D05 (D-05), DR-ASR-D06 (D-06), DR-ASR-D17 (D-17 link), DR-TRL-D19 canonical JSON |

### 8.2 Bump rules

- Adding, removing or changing a field of any record kind bumps the schema version of the family; the family is closed-world, so optional additive fields are not exempt (D-19).
- Adding a construct to DB-1.0 (or a later subset) bumps the subset identifier and requires a recorded run demonstrating that the reference evaluator, the VM path and the native path agree; a subset change does not change the record kinds.
- Changing the manifest content hash rule bumps the schema version and the `canonicalization_version` if the canonical JSON profile changes.
- Adding a pass to the critical-pass inventory that is a TIR-to-TIR pass requires a contract (or an `uncovered` manifest entry) in the same release.
- The TIR schema version consumed by this artifact MUST be a tuple accepted by the additive compatibility window of [THEMIS-TIR-SCHEMA-001 §1.1](../tir/themis-tir-schema.md) (`0.0.7`-`0.0.10`) and MUST equal the V1 no-import emission tuple currently emitted by the producer (`0.0.9`/`0.0.9` at this publication). The published TIR schema artifact is 0.0.10: relative to the consumed 0.0.9 tuple it adds the `dispatch_external` instruction kind and the external-reference constructs (`module.imports`, external `module_id` named types and `dispatch_external`). Those 0.0.10 external-reference constructs are outside DB-1.0 and are not consumed by this artifact's seed manifests, preservation records or differential harness, which remain on the 0.0.9 tuple with unchanged `tir_schema_version` and hashes. A consumed-version pin that falls outside the accepted window or behind the current V1 no-import emission tuple is corrected in a PATCH publication that updates every literal bound to the pin; when only the additive 0.0.10 surface is published and the V1 no-import emission tuple is unchanged, the seed manifests and their hashes are not re-baselined.

### 8.3 Out of scope for artifact version 0.0.6

- Concrete preservation evidence records, fuzz reports and TCB manifest instances for a built compiler; they are produced by the WP-11, WP-12 and WP-13 implementation cards.
- A TIR-to-TIR optimizer beyond the designated P-02 `tir-opt` minimal pass.
- The identity and version of the proof logic and proof-checker kernel (D-17; pending the E25 prototype); the manifest admits a `planned` entry only in the development profile.
- Verification of the OS, hardware, cryptographic infrastructure, seed compiler or LLVM toolchain; they stay explicit assumption records ([THEMIS-ASSURANCE-SPEC-001 §12](../assurance/themis-assurance-spec.md)).
- A machine-checked preservation proof (CompCert- or CakeML-style); no fully verified compiler is part of V1 (D-05).
- The full TIR instruction set as differential oracle input; DB-1.0 is the closed executable intersection and later subset versions extend it. `byte_text` and the other 0.0.8 text/bytes primitives, `option`/`result` aggregates and region/allocator runtime semantics are outside DB-1.0 at this publication. The additive TIR 0.0.10 external-reference constructs (`module.imports`, external `module_id` named types and `dispatch_external`) are also outside DB-1.0.
- A preservation contract for the LLVM optimisation pass sets of P-04: the pass sets stay explicit `uncovered` TCB members (`TCB-LLVM-PASSES`); differential agreement at `-O1`/`-O2` is empirical evidence, not a proof.
- The promotion policy schema, the decision-record schema and the assurance package manifest fields, owned by [THEMIS-ASSURANCE-SPEC-001 §17.1](../assurance/themis-assurance-spec.md) and [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md).

### 8.4 Recorded limitations of this publication

- The repository has no implemented TIR-to-TIR pass at this revision; the designated pass `tir-opt` is planned and is recorded as `planned`/`uncovered` in the development seed manifest. The staging and production seed manifests demonstrate the schema rules for accepted entries; they are shape demonstrations, not a claim that the listed components exist or are validated.
- The seed manifest assumption records are pending or accepted for shape demonstration; they do not represent a completed host or toolchain qualification.
- The repository has no reference TIR evaluator and no native backend yet; the three-path differential harness is specified here and is executed when WP-11 and WP-12 land.
- `tir-opt` is designated by this publication rather than by a separate decision record; the designation follows the WP-13 deliverable ("the preservation mechanism for critical passes") and the instruction that a minimal critical pass gives WP-13 its object.
- At this publication (0.0.6) the native path supports `-O0` (default), `-O1` and `-O2` with declared pass sets and a byte-reproducible linked executable; the `tests/native` suite records three-path agreement on DB-0.1 at all three levels and, for DB-1.0, three-path agreement on the WP-27 constructs (`bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect`) in the `wp27` group. `byte_text` and the other constructs listed in section 5.3 are outside the differential corpus; the bytecode container is version 0.0.2 and the TIR 0.0.9 `requires` metadata has no DB-1.0 runtime behaviour.

## 9. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication of THEMIS-PRES-001: critical pass inventory for the V1 pipeline from TIR down to execution with the designated critical TIR-to-TIR pass `tir-opt`; per-pass preservation contract record `themis.preservation_contract.v1`; TCB manifest record `themis.tcb_manifest.v1` with per-profile rules for development, staging and production, base members, assumption record `themis.assumption_record.v1` and manifest content hash rule; differential compiler fuzzing contract and run record `themis.preservation_run.v1`; defined-behaviour TIR subset `DB-0.1`; JSON Schema `themis-preservation-and-tcb.schema.json`, three seed manifests and the check tool. | THEMIS-PRES-001 |
| 0.0.2 | 31 December 2026 | PATCH correction, compatible: removed `br` and block parameters from DB-0.1 (section 5.1 terminators are now the closed pair `return` and `cond_br` over blocks with no block arguments and no block parameters; section 5.3 names `br`, `switch`, `unreachable`, block arguments and block parameters as outside the subset, with the reason that the executable subset of bytecode 0.0.1 has no block parameters and no block results) and added the rule of section 5.4 that a gate reporting a document with those constructs as inside DB-0.1 violates `PRES-04`. The correction restores the definition already stated in section 5.1 (DB-0.1 is the intersection of TIR 0.0.7 with the executable subset of bytecode 0.0.1, whose terminators are `return` and `cond_br`); no record kind, field, manifest rule or subset identifier changed and no evidence record exists for the removed text. | THEMIS-PRES-001 |
| 0.0.3 | 31 December 2026 | PATCH correction, compatible: corrected the TIR schema version this artifact records as consumed from `0.0.7` to the live `0.0.8` in every place the artifact binds it — section 1 introductory paragraph, the P-01, P-02, P-03 and P-05 inventory rows, section 1.3, the `tir_schema_version` field rows of sections 2.1 and 3.1, sections 5, 5.1, 5.3 and 5.4 and the section 8.1 version-field table — and in the three seed manifests (`tir_schema_version` and the `TCB-TIR-DECODER` entry version), the JSON Schema description and the seed records of the check tool, with the seed `manifest_hash` digests recomputed. The pin was set at the first publication (release set 0.0.42) and was not moved when the TIR schema went to 0.0.8 (release set 0.0.54), while [THEMIS-TIR-SCHEMA-001 §1.1](../tir/themis-tir-schema.md) requires `tir_schema_version` `"0.0.8"` and rejects every earlier version tuple (TIR-21), so the pin and the records bound to it were unimplementable. Section 8.2 adds the consumed-version-pin rule. The tracked WP-13 evidence records under `docs/design/` (the `tir-opt` corpus, fuzz and contract reports and the three TCB manifest instances) and the `themis-tir-opt` 0.1.0 harness are re-baselined to the 0.0.8 tuple in the same change. No record kind, field, manifest rule, subset identifier or schema version changed. | THEMIS-PRES-001 |
| 0.0.5 | 1 January 2027 | MINOR, additive (DB-1.0): promoted the TIR 0.0.9 WP-27 constructs into the defined-behaviour subset and published `DB-1.0` as the current subset identifier (DB-0.1 remains documented in section 5.1.1 and every DB-0.1 program is inside DB-1.0). Section 5.1 adds the `text`, `bytes` and `fn` types, `const` `text`/`bytes`, the `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref` and `call_indirect` instructions with deterministic copy/equality and indirect-call semantics, the single `region_alloc`/`arena` region admission for allocating conversions with no region/allocator observable behaviour, and the ADJUSTED bytecode intersection at bytecode 0.0.2; section 5.3 names the remaining outside constructs (including `byte_text` and the other 0.0.8 text/bytes primitives); section 5.2 adds the DB-1.0 semantics; sections 8.3 and 8.4 record DB-1.0 as reached with the recorded `tests/preservation` runs and the three-path `wp27` differential. The TCB-TIR-OPT entry records the DB-1.0 justified evidence, the seed manifests are re-baselined with recomputed component content hashes and `manifest_hash` values, and the JSON Schema `defined_behaviour_subset` constants move from `DB-0.1` to `DB-1.0`. No record kind or field changed. | THEMIS-PRES-001 |
| 0.0.4 | 1 January 2027 | PATCH update, compatible: TIR schema consumed moved from the live `0.0.8` to the live `0.0.9` in every place the artifact binds it (section 1 introductory paragraph, the P-01, P-02, P-03 and P-05 inventory rows, section 1.3, the `tir_schema_version` field rows of sections 2.1 and 3.1, sections 5, 5.1, 5.3 and 5.4 and the section 8.1 version-field table); the three seed manifests (`tir_schema_version`, `TCB-TIR-DECODER` entry version, `TCB-LLVM-LOWER`/`TCB-LLVM-PASSES` source digest and `TCB-LLVM-PASSES` declaration), the JSON Schema description and the seed records of the check tool are re-baselined with recomputed `manifest_hash` values; the `tir-opt` corpus, fuzz and contract reports and the three TCB manifest instances under `docs/design/` are re-recorded on the 0.0.9 tuple. P-03 and P-04 record the implemented `themis-llvm` lowering and the `-O0`/`-O1`/`-O2` optimisation levels: new section 3.8 declares the pinned clang pass sets (`LLVM_PASSES_O0/O1/O2`), the `opt_level`/`llvm_pass_flags`/`llvm_passes` build-record fields, the provenance `recipe_version` binding and the byte-reproducible linking rules (`-Wl,-S`, `-Wl,-reproducible`, fixed link basename, `Security`/`CoreFoundation` frameworks); section 5.3 names the TIR 0.0.9 additions and records that DB-1.0 is not reached; sections 8.3 and 8.4 state the DB-1.0 and LLVM-pass preservation limits. No record kind, field, manifest schema rule or subset identifier changed. | THEMIS-PRES-001 |

| 0.0.6 | 2 January 2027 | PATCH correction, compatible: corrected the §8.1 version-field table (artifact version `0.0.4` to `0.0.6`; defined-behaviour subset `DB-0.1` to `DB-1.0`; bytecode format consumed `0.0.1` to `0.0.2`), the stale version references in the header, §0, §1.2 and §8.3/§8.4, and the §0 TIR ownership counts to the current published TIR schema surface (22 type kinds, 54 instruction kinds, 53 in the consumed 0.0.9 V1 no-import emission tuple); reworded the §8.2 consumed-version rule so the consumed tuple is explicitly `0.0.9` as the V1 no-import emission within the accepted `0.0.7`-`0.0.10` compatibility window, with the additive `0.0.10` external-reference constructs (`module.imports`, external `module_id` named types and `dispatch_external`) explicitly outside DB-1.0; added the same boundary to §5.3/§8.3 and the `tir_schema_version` field rows; updated the JSON Schema title/description to artifact version 0.0.6 with TIR schema consumed 0.0.9 and DB-1.0, and refreshed the artifact-version line of `tests/preservation/RESULTS.md`. The three seed manifests, their `tir_schema_version` 0.0.9 and their `manifest_hash` values are unchanged, and no record kind, field, manifest schema rule, subset identifier or evidence record changed. | THEMIS-PRES-001 |
