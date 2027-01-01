# Themis Promotion Policy and Decision Record Artifact

**Document ID:** THEMIS-POLICY-001  
**Version:** 0.0.6  
**Record schema version:** 1.0  
**Release set:** 0.6.0  
**Date:** 2 January 2027  
**Status:** Normative companion artifact  
**Authority:** Machine-readable promotion policy record, promotion decision record, evaluation input, fail-closed default V1 rule set and audit storage convention for [THEMIS-ASSURANCE-SPEC-001 §17, §17.1, §17.2]; WP-18  
**Owner:** Assurance Specification ([THEMIS-ASSURANCE-SPEC-001](../assurance/themis-assurance-spec.md))  
**Decision records:** [DR-ASR-D07](../../docs/decisions/DR-ASR-D07.md) (D-07), [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md) (D-08), [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md) (D-06), [DR-ASR-D14](../../docs/decisions/DR-ASR-D14.md) (D-14), [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) (D-15), [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) (D-01), [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) (D-19)  
**Schema file:** [`spec/policy/themis-promotion-policy.schema.json`](themis-promotion-policy.schema.json)  
**Fixtures:** `spec/policy/fixtures/`  
**Check tool:** [`spec/policy/check-policy.py`](check-policy.py)  
**Record kinds:** `themis.promotion_policy.v1`, `themis.policy_evaluation_input.v1`, `themis.promotion_decision_record.v1`, `themis.promotion_decision_index_entry.v1`

This document is written in English and is ASCII-only. It is the companion artifact that [THEMIS-ASSURANCE-SPEC-001 §17](../assurance/themis-assurance-spec.md) and [THEMIS-ARCH-LANG-001 §5.8](../architecture/themis-architecture-spec.md) require to exist as machine-readable records for the fail-closed policy engine of WP-18.

## 0. Purpose

[THEMIS-ASSURANCE-SPEC-001 §17, §17.1 and §17.2](../assurance/themis-assurance-spec.md) fix the promotion policy in prose, by required field list and by the per-profile rule table, and leave the concrete record layer to a companion artifact. Decisions D-07 (record [DR-ASR-D07](../../docs/decisions/DR-ASR-D07.md)) and D-08 (record [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md)) fix the three graded profiles, the closed-world versioned JSON schema family, the per-rule outcome enum, the append-only audit store and the signing rules. This artifact publishes that record layer:

| Record kind | Record | Section |
|---|---|---|
| `themis.promotion_policy.v1` | Promotion policy record | §4, §5, §6 |
| `themis.policy_evaluation_input.v1` | Evaluation input bundle | §7 |
| `themis.promotion_decision_record.v1` | Promotion decision record | §8, §9 |
| `themis.promotion_decision_index_entry.v1` | Append-only audit index entry | §10 |

The owning specification remains the single normative definition of the assurance statuses ([§4](../assurance/themis-assurance-spec.md)), the promotion-required content of a policy (§17, §17.1), the graded profiles (§17.2) and the fail-closed rule that the policy engine MUST reject a translator report as assurance evidence or as promotion authorization (§17, §17.1, [THEMIS-ARCH-LANG-001 §5.8](../architecture/themis-architecture-spec.md)). If this artifact and an owning specification differ, the owning specification wins. This artifact does not change a MUST rule of the owning specification, does not add, drop, merge or upgrade an assurance status and does not change a decision value.

## 1. Normative terms, ownership and field mapping

The normative terms MUST, MUST NOT, SHOULD, SHOULD NOT, MAY and MAY NOT have the meanings of [THEMIS-LANG-LDS-001 §0.1](../language/themis-language-design-spec.md). A record that violates a MUST rule of this artifact or of the owning specification is invalid under §13.

1. Every record in this artifact is canonical JSON under `jcs-rfc8785-1` with UTF-8 without BOM (D-19, record [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)). Every schema is closed-world: an unknown field MUST be rejected at validation, never ignored (D-08, §17.1). The single deliberate open object is the embedded foreign record (`evidence_package`, `tcb_manifest`, `runtime_evidence`, `deployment_record` in §7), which is validated against its owning schema and not re-declared here.
2. Every record carries `record_kind`, `schema_version` and `canonicalization_version`. For schema version `1.0` the value of `canonicalization_version` is `jcs-rfc8785-1`. A record missing either version member, or naming an unsupported value, is invalid.
3. Hashes over JSON artifacts are the versioned digest record `{canonicalization_version, hash_algorithm, digest}` of [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md) ([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)); a bare digest string is never accepted. `hash_algorithm` is `sha-256` (default) or `blake3`; `digest` is 64 lowercase hexadecimal characters.
4. The eight assurance statuses are quoted verbatim from [THEMIS-ASSURANCE-SPEC-001 §4](../assurance/themis-assurance-spec.md): `proven_static`, `checked_static`, `checked_runtime`, `tested`, `assumed`, `unknown`, `rejected`, `not_applicable`. The policy record, the evaluation input and the decision record MUST NOT introduce a new status value. A policy never derives one status from another and never uses an ordering over the eight statuses (EVIDENCE-001 §11); a rule that admits a status names it explicitly in `accepted_statuses`.
5. The fourteen domain codes of [THEMIS-ASSURANCE-SPEC-001 §6](../assurance/themis-assurance-spec.md) and EVIDENCE-001 §6 are the only domain values: `struct`, `type`, `mem`, `life`, `res`, `eff`, `cap`, `conc`, `errpath`, `abi`, `trans`, `target`, `dep`, `runtime`.
6. The `themis.tcb_manifest.v1` shape is owned by [THEMIS-PRES-001 §3](../preservation/themis-preservation-and-tcb.md); the evidence package record and the `themis.runtime_evidence.v1` and `themis.deployment_record.v1` records are owned by [THEMIS-EVIDENCE-001](../evidence/themis-evidence-package.md) and [THEMIS-REVEVO-001](../runtime/themis-runtime-evolution.md). This artifact consumes those records verbatim and re-declares none of their fields.
7. The ownership of the promotion decision store is [THEMIS-ASSURANCE-SPEC-001 §17.1](../assurance/themis-assurance-spec.md) and D-08 (§17.1 append-only audit store keyed by `decision_id`). Decision D-18 (record [DR-IDX-D18](../../docs/decisions/DR-IDX-D18.md)) owns the Markdown registry `docs/decisions/` of design decision records, which is a different record class; this artifact does not change D-18 and does not write promotion decisions into `docs/decisions/`.

### 1.1 Mapping from the work item sketch to owning-specification field names

Where the work item sketch and the owning specification use different names, or where the sketch cites a decision record that owns a different subject, the owning specification wins and this artifact records the mapping below. The mapping is normative for consumers of this artifact.

| Sketch term | Field, code or location in this artifact | Authority |
|---|---|---|
| `record_kind: "themis.promotion_policy.v1"` | `themis.promotion_policy.v1` policy record | §17.1, D-08 |
| `record_kind: "themis.promotion_decision_record.v1"` | `themis.promotion_decision_record.v1` decision record | §17.1, D-08 |
| policy `profile` (dev\|staging\|production) | `assurance_profile` (closed set `development`, `staging`, `production`) plus `target_profile` | §17.1, §17.2, D-07 (`POL-01`) |
| decision record `profile` | `assurance_profile` plus `target_profile` | §17.1, D-07 |
| `rules_evaluated[].result: satisfied \| blocked \| not_applicable(reason)` | `rules_evaluated[].outcome` from the owning enum `satisfied`, `violated`, `unknown`, `not_applicable` plus `not_applicable_reason` | §17.1, D-08 (`PDS-07`) |
| `blocking[] {rule_id, reason}` | `blocking[] {rule_id, outcome, reason, input_refs}` | §17.1, D-08 (`PDS-05`, `PDS-08`) |
| `decision record signature` / `signed_by + digest` | `signatures[]` entries with `role`, `key_id`, `algorithm`, `signature`, `signed_by`, `signed_input_digest`, verified against `signature_policy` | §17.1, D-08 (`PDS-11` to `PDS-13`) |
| `policy_record_hash` | `policy_record_hash` on the policy record and on the decision record; recomputable per §4.4 | §17.1, D-08 (`PDS-04`) |
| `artifacts[] (hash + revision + tir_hash)` on the decision record | `artifacts[] {artifact_id, artifact_kind, content_hash, source_revision, tir_hash}` plus `subject_revision`, `tir_hash`, `tir_schema_version`, `assurance_package_hash` | §17.1, D-08 (`PDS-06`) |
| `claims_considered[] (claim_id -> status)` | `claims_considered[] {claim_id, status, effective_status, blocking_rule_ids}` | §17.1, EVIDENCE-001 §10.4 |
| storage convention `D-18`, path `decisions/<date>/<decision_id>.json` plus index | §10 of this artifact: audit store layout under §17.1 / D-08 (path `decisions/<YYYY-MM-DD>/<decision_id>.json` plus the append-only `decisions/index.jsonl`). D-18 (record [DR-IDX-D18](../../docs/decisions/DR-IDX-D18.md)) owns the `docs/decisions/` Markdown registry and is a different record class | §17.1, D-08; [DR-IDX-D18](../../docs/decisions/DR-IDX-D18.md) |
| `DR-ARCH-D11 (TCB)` as the TCB authority | The TCB composition per profile is D-06 (record [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md)), §11 of the Assurance Specification; the `themis.tcb_manifest.v1` record shape is [THEMIS-PRES-001 §3](../preservation/themis-preservation-and-tcb.md). DR-ARCH-D11 (record [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md)) owns the host language and toolchain pin, not the TCB manifest | §11, D-06; THEMIS-PRES-001 §3 |
| `requirement` closed enum with eleven values | The eleven sketch values plus `status_prohibition` for the two §17 default prohibition bullets plus five additive values fixed by §17.1 policy content (`provenance_level`, `tcb_manifest`, `independent_reviewer`, `evidence_source`, `rule_evaluability`), closed at seventeen | §17, §17.1, §17.2 |
| `rule_id` default set of the §17 bullets | Closed default V1 rule set of 22 rule IDs (§5.1); every sketch rule ID of the §17 bullet list is present and every §17 policy-content requirement has a rule ID | §17, §17.1, §17.2 |
| `assurance_profile`/`target_profile` unrecognized -> block | `POL-E-PROFILE` for `assurance_profile`; `POL-TARGET-COMPATIBILITY` for a `target_profile` outside the policy-declared `supported_target_profiles` | §17, §17.1 |
| policy composition may add rules, must not waive/weaken | §5.5 added rules; §5.4 floors; `POL-E-WEAKEN` rejects the policy | §17, D-07 (`POL-12`) |

### 1.2 Per-profile rule table quoted from §17.2

The profile columns below are quoted from [THEMIS-ASSURANCE-SPEC-001 §17.2](../assurance/themis-assurance-spec.md) unchanged; the last column names the default rule ID of §5.1 that carries the requirement.

| Requirement (quoted) | development | staging | production | Rule ID |
|---|---|---|---|---|
| §5.1 mandatory static checks | required | required | required | `POL-PROVEN-STATIC`, `POL-MANDATORY-DOMAIN` |
| Tests (§15) | required | required | required | `POL-TESTS-PASS` |
| Source and artifact provenance | L1 provenance record | signed provenance record (L2) | hardened provenance (L3 target) | `POL-PROVENANCE` |
| Independent verifier (§5.2, D-03) | not required | required | required | `POL-INDEPENDENT-VERIFIER` |
| Mutation threshold | not required | required, declared per domain in the policy | required, declared per domain in the policy | `POL-MUTATION` |
| Application-code mutation threshold | not required | not required; if declared, strictly lower than verifier-rule, TCTL-validator and claim-mapping thresholds | same as staging | `POL-MUTATION` |
| Accepted assumptions (§12) | not required | not required | required; every assumption in scope accepted with owner, scope, review trigger or expiry | `POL-ASSUMPTIONS-ACCEPTED` |
| TCB manifest (§11) | not required | not required | required; manifest hash bound into the assurance package; every non-base entry validated or explicitly accepted | `POL-TCB-MANIFEST` |
| Independent reviewer | not required | not required | required; one human reviewer distinct from the author of the change | `POL-INDEPENDENT-REVIEWER` |

## 2. Common record rules and identifiers

| Member | Rule |
|---|---|
| `record_kind` | Const of the record class: `themis.promotion_policy.v1`, `themis.policy_evaluation_input.v1`, `themis.promotion_decision_record.v1` or `themis.promotion_decision_index_entry.v1`. |
| `schema_version` | Const `"1.0"` for this artifact version; a consumer rejects a value outside the supported set (`POL-E-VERSION`). |
| `canonicalization_version` | Const `"jcs-rfc8785-1"`; a consumer rejects an unsupported value (`POL-E-VERSION`). |

Identifiers:

| Identifier | Pattern | Rule |
|---|---|---|
| `policy_id` | `^[a-z][a-z0-9_-]{2,63}$` | Opaque; unique; a policy version change keeps the `policy_id` and increments `policy_version`. |
| `decision_id` | `^dec-[a-z0-9][a-z0-9_-]{3,59}$` | Unique in the audit store; never reused; a correction carries a new `decision_id` and names the superseded one (§10). |
| `rule_id` | `^POL(-[A-Z0-9]+)+$` | Stable. A `rule_id` is never reused for a different rule. The 22 default IDs of §5.1 are reserved to their default definition: the same `rule_id` with a different `requirement` or `subject` is rejected (`POL-E-RULE-ID`). |
| `policy_version` | `^[0-9]+\.[0-9]+\.[0-9]+$` | Separate from `schema_version` (D-08). |

`target_profile` is an opaque non-empty string in the owning specifications ([THEMIS-ASSURANCE-SPEC-001 §7, §17.1](../assurance/themis-assurance-spec.md); EVIDENCE-001 §6). The recognized target profiles of a policy are the `supported_target_profiles` it declares (§4.1); a `target_profile` outside that set evaluates under `POL-TARGET-COMPATIBILITY` to `violated` with reason `unrecognized_target_profile`. An empty or missing `supported_target_profiles` makes the policy invalid (`POL-E-FIELD`); there is no permissive default.

## 3. Record kinds and artifact version

| Item | Value |
|---|---|
| Document ID | `THEMIS-POLICY-001` |
| Artifact version | `0.0.1` |
| Record schema version | `1.0` |
| Canonical JSON profile | `jcs-rfc8785-1` (D-19) |
| Assurance statuses consumed | The eight statuses of [THEMIS-ASSURANCE-SPEC-001 §4](../assurance/themis-assurance-spec.md), quoted verbatim in §1 item 4 |
| Domain codes consumed | The fourteen domain codes of [THEMIS-ASSURANCE-SPEC-001 §6](../assurance/themis-assurance-spec.md) |
| Profile enum | `development`, `staging`, `production` (D-07); `default` and any other name rejected |
| Default rule set | 22 stable `rule_id` values, closed for V1 (§5.1) |
| Requirement enum | 17 values (§4.2) |
| Evaluation profile inputs consumed | Evidence package (THEMIS-EVIDENCE-001), TCB manifest (THEMIS-PRES-001 §3 / D-06), runtime evidence and deployment record (THEMIS-REVEVO-001), policy record (§4), evaluation input bundle (§7) |
| TIR schema range (informational) | V1 no-import emission `0.0.9` through the embedded evidence package (`tir_schema_version`); historical publication pin, see the TIR range note below |

The record family carries four record kinds, all UTF-8 ASCII-only JSON, all closed-world except the embedded foreign records of §7.

TIR range note (publication clarification). This artifact version `0.0.6` was published against the TIR `0.0.9` V1 no-import emission, while the embedded evidence seed records in `spec/policy/fixtures/` retain their own `tir_schema_version` values (`0.0.8`). The current published TIR schema artifact is [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) version `0.0.10`, which accepts the window `0.0.7`-`0.0.10`; V1 no-import documents keep emitting `0.0.9` and import-using modules emit `0.0.10`. The policy record, evaluation input and decision record do not constrain `tir_schema_version` to one fixed TIR version beyond the SemVer pattern; the embedded evidence package carries and checks its own `tir_schema_version` binding.

## 4. Policy record `themis.promotion_policy.v1`

### 4.1 Policy record fields

| Field | Type | Required | Rule and source |
|---|---|---|---|
| `record_kind` | string | Yes | `"themis.promotion_policy.v1"`. |
| `schema_version` | string | Yes | `"1.0"`. |
| `canonicalization_version` | string | Yes | `"jcs-rfc8785-1"`. |
| `policy_id` | string | Yes | Identifier of §2. |
| `policy_version` | string | Yes | SemVer `major.minor.patch`; separate from `schema_version` (§17.1, D-08). |
| `policy_record_hash` | digest record | Yes | §4.4. |
| `assurance_profile` | string | Yes | Closed set `development`, `staging`, `production`; `default` and any other name rejected (`POL-E-PROFILE`, D-07 `POL-01`). |
| `target_profile` | string | Yes | Non-empty; the target profile this policy is written for; MUST be a member of `supported_target_profiles`. |
| `supported_target_profiles` | array of string | Yes | Non-empty, unique; the closed set of target profiles this policy recognizes (§2). |
| `signature_policy` | object | Yes | §4.5. |
| `rules` | array of rule | Yes | Non-empty; one rule object per §4.2; unique `rule_id`; every default rule required for the profile is present (§5.3, `POL-VR-09`). |
| `rationale` | string | Yes | Non-empty; why this policy is written; a policy that adds a rule records the added-rule rationale on the rule as well (§5.5). |
| `created_at` | string | Yes | Timestamp; outside the policy hash. |
| `signatures` | array of signature | Yes | Policy-role signatures over the canonical bytes of §4.4; an unsigned or under-threshold policy blocks promotion (§8.2). |

The policy content that §17.1 requires is carried by these fields and by the rule parameters, as mapped in the table below. The table names the single place each required member lives; a duplicate copy under a second name is not permitted (closed-world).

| §17.1 policy content member | Carried by |
|---|---|
| `policy_id`, `policy_version`, `schema_version`, `canonicalization_version` | Top-level policy record fields (§4.1) |
| `assurance_profile`, `target_profile` | Top-level policy record fields (§4.1) |
| for each required obligation the `minimum_status` and `domain` | `rule.min_status`, `rule.subject`, `rule.parameters.domains` of the rules of §5.1 |
| accepted `assumption_ids` | `POL-ASSUMPTIONS-ACCEPTED` parameters `accepted_assumption_ids` |
| runtime-check and test requirements | `POL-RUNTIME-CHECK` and `POL-TESTS-PASS` parameters |
| the `mutation_thresholds` map declared per profile and keyed by mutation target class | `POL-MUTATION` parameters `gated_classes` and `mutation_thresholds` |
| the required provenance level | `POL-PROVENANCE` parameters `required_provenance_level` |
| the TCB manifest requirement | `POL-TCB-MANIFEST` parameters |
| the independent reviewer requirement | `POL-INDEPENDENT-REVIEWER` parameters |
| vulnerability source and exclusions | `POL-KNOWN-VULN-EXCLUSIONS` parameters `vulnerability_source` and `exclusions` |
| stable `rule_id` values | `rule.rule_id` on every rule |
| signing roles, thresholds, keys, offline root | `signature_policy` (§4.5) |

### 4.2 Rule object and the closed requirement enum

Each member of `rules` is a closed-world object:

| Field | Type | Required | Rule |
|---|---|---|---|
| `rule_id` | string | Yes | Pattern of §2; stable; unique in `rules`. |
| `requirement` | string | Yes | One of the closed 17-value enum below. |
| `subject` | string | Yes | One of the closed 20-value subject enum below; the subject expression the requirement is evaluated over. |
| `min_status` | string or null | Conditional | Required non-null when `requirement` is `min_status`; null otherwise; one of the eight assurance statuses. |
| `parameters` | object | Yes | Closed per requirement (§4.2.1); an unknown parameter member is rejected (`POL-E-FIELD`). |
| `rationale` | string or null | Conditional | Required non-empty when `rule_id` is not one of the 22 default IDs of §5.1 (§5.5); null or a non-empty string otherwise. |

**Closed requirement enum (17 values).** The eleven values of the work item sketch, `status_prohibition`, and five additive values that §17 and §17.1 require to be expressible:

| Requirement | Meaning | Added by |
|---|---|---|
| `mandatory_domain` | Every declared mandatory domain has an established mandatory claim. | sketch |
| `min_status` | Every subject claim has an effective status in the explicit `accepted_statuses` set. | sketch |
| `status_prohibition` | No mandatory claim has a declared or effective status in `forbidden_statuses`. | additive (§17 default V1 bullets "Any mandatory `rejected` claim blocks", "Any mandatory `unknown` claim blocks") |
| `dependency_status` | Dependencies of mandatory claims are established; dependency advisories are dispositioned. | sketch (§17 "Dependency status", "Known vulnerabilities and exclusions") |
| `capability_grant` | Declared capability grants match the required grant set. | sketch (§17 "Capability grants") |
| `target_compatibility` | The evaluated target profile, target triple and ABI profile version are the declared compatible ones. | sketch (§17 "Target compatibility") |
| `tests_pass` | Required test evidence passes with zero failures. | sketch (§17 "Test and operational evidence") |
| `mutation_score` | Mutation evidence meets the declared per-class thresholds. | sketch (§17 "Mutation testing evidence where the profile requires it") |
| `assumptions_accepted` | Assumptions in scope are explicitly accepted by policy. | sketch (§17 "Assumptions must be explicitly accepted by policy") |
| `freshness` | Package freshness, revision binding and package hash hold. | sketch (§17 "Stale ... evidence blocks promotion") |
| `signature` | Policy and decision-record signatures meet the role thresholds and bind the content digest. | sketch (§17 "unsigned evidence blocks promotion", §17.1 Signing) |
| `rollback_readiness` | Runtime evidence meets the rollback and recovery readiness conditions. | sketch (§17 "Rollback and recovery readiness where relevant") |
| `provenance_level` | Source and artifact provenance meets the profile provenance level. | additive (§17 "Source and artifact provenance", §17.1 "required provenance level") |
| `tcb_manifest` | The profile TCB manifest is present and bound into the assurance package. | additive (§17.1 "the TCB manifest requirement") |
| `independent_reviewer` | The independent human reviewer record is present and distinct from the author and from the evidence producers. | additive (§17.1 "the independent reviewer requirement") |
| `evidence_source` | Required inputs are present and inputs from a forbidden source kind or record kind are absent. | additive (§17 "missing ... input", §17.1 fail-closed and independent; `POL-TRANSLATOR-NOT-EVIDENCE`) |
| `rule_evaluability` | Every rule of the policy is evaluable; an unevaluable or unknown rule blocks. | additive (§17 "a rule that cannot be evaluated ... evaluate to `block`") |

**Closed subject enum (20 values):** `mandatory_claims`, `proven_static_claims`, `runtime_checked_claims`, `tested_claims`, `assumptions`, `evidence_package`, `policy_and_decision_signatures`, `mutation_evidence`, `dependency_advisories`, `runtime_evidence`, `package_provenance`, `declared_domains`, `claim_dependencies`, `capability_grants`, `target_binding`, `evaluation_input`, `rule_set`, `independent_verifier_obligations`, `tcb_manifest_binding`, `independent_reviewer_record`.

Subject expressions resolve against the evaluation input (§7):

| Subject | Members the expression selects |
|---|---|
| `mandatory_claims` | Every claim of `evidence_package.claims` (all claims are mandatory; a non-mandatory scope is recorded as an exclusion of the claim, never as a silent skip). |
| `proven_static_claims` | Claims whose `required_status` is `proven_static`. |
| `runtime_checked_claims` | Claims whose `required_status` is `checked_runtime`. |
| `tested_claims` | Claims whose `required_status` is `tested`, and every `test` evidence record referenced by them. |
| `assumptions` | Every assumption record of `evidence_package.assumptions` plus every assumption id referenced by a mandatory claim. |
| `evidence_package` | The embedded `evidence_package` record. |
| `policy_and_decision_signatures` | `policy_record.signatures` and, at sign time, `decision_record.signatures`. |
| `mutation_evidence` | Every `mutation` evidence record of `evidence_package.evidence`. |
| `dependency_advisories` | `evaluation_input.dependency_advisories`. |
| `runtime_evidence` | `evaluation_input.runtime_evidence` and `evaluation_input.deployment_record`. |
| `package_provenance` | `evidence_package.provenance` and `evaluation_input.provenance_declaration`. |
| `declared_domains` | `evidence_package.coverage.domains` against `parameters.domains`. |
| `claim_dependencies` | Every `derived_from` and `evidence_refs` edge of a mandatory claim (EVIDENCE-001 §10). |
| `capability_grants` | `evaluation_input.capability_grants`. |
| `target_binding` | `evaluation_input.target_profile`, `evaluation_input.target`, and every claim `target_profile`. |
| `evaluation_input` | The `themis.policy_evaluation_input.v1` record. |
| `rule_set` | `policy_record.rules`. |
| `independent_verifier_obligations` | Every `proof` evidence record of `evidence_package.evidence` whose payload carries an `obligation_id` in `parameters.verified_obligation_ids` and the claims citing them. |
| `tcb_manifest_binding` | `evaluation_input.tcb_manifest` and `evidence_package.tcb_manifest_ref`. |
| `independent_reviewer_record` | `evaluation_input.independent_reviewer` and `evidence_package.provenance.signer_identity`. |

#### 4.2.1 Closed parameter shape per requirement

Every `parameters` object is closed. Unknown parameter members are rejected (`POL-E-FIELD`). Required members per default rule are fixed in §5.2; an added rule (§5.5) carries the members of its requirement that §5.2 enumerates for evaluation.

| Requirement | Parameter members (closed set) |
|---|---|
| `mandatory_domain` | `domains`: array of domain code |
| `min_status` | `accepted_statuses`: array of assurance status; `verified_obligation_ids`: array of string (optional; used by `POL-INDEPENDENT-VERIFIER`) |
| `status_prohibition` | `forbidden_statuses`: array of assurance status |
| `dependency_status` | `require_established_dependencies`: boolean; `vulnerability_source`: string; `exclusions`: array of `{advisory_id, justification, approver_role}`; `blocking_severities`: array of `critical`, `high`, `medium`, `low`, `unknown` |
| `capability_grant` | `required_grants`: array of `{capability_class, rights, boundary}`; `forbid_undeclared_grants`: boolean |
| `target_compatibility` | `supported_target_profiles`: array of string; `required_abi_profile_version`: string |
| `tests_pass` | `required_suites`: array of string; `failure_count_max`: integer >= 0 |
| `mutation_score` | `gated_classes`: array of `verifier_rules`, `tctl_validator_rules`, `claim_mapping_rules`, `application_code`; `mutation_thresholds`: object with a member per gated class, each `{minimum_score: {numerator, denominator}, threshold_reference}` |
| `assumptions_accepted` | `accepted_assumption_ids`: array of string; `require_all_in_scope_accepted`: boolean |
| `freshness` | `freshness_states_allowed`: array of `fresh`, `stale`, `invalidated`, `unverified`; `require_revision_binding`: boolean; `require_package_hash_recompute`: boolean |
| `signature` | `roles_required`: array of `policy`, `decision_record` |
| `rollback_readiness` | `requirement_level`: one of `required`, `when_runtime_change` |
| `provenance_level` | `required_provenance_level`: one of `L1`, `L2`, `L3`; `allow_declared_gap`: boolean; `gap_requires_reviewer_acceptance`: boolean |
| `tcb_manifest` | `manifest_hash_bound`: boolean; `accept_entry_states`: array of `validated`, `explicitly_accepted`, `development_only`, `planned`; `require_profile_match`: boolean |
| `independent_reviewer` | `distinct_from_author`: boolean; `reviewer_kind_required`: one of `human`, `agent`; `require_reviewer_did_not_produce_evidence`: boolean |
| `evidence_source` | `required_inputs`: array of `policy_record`, `evaluation_input`, `evidence_package`, `evaluated_artifact_hash`; `forbidden_record_kinds`: array of translator record kind; `forbidden_producer_kinds`: array of `translator`; `on_forbidden_present`: one of `block`, `ignore` |
| `rule_evaluability` | `on_unknown_rule_id`: one of `block`, `allow`; `on_not_evaluable`: one of `block`, `allow` |

Parameter members whose value domain includes a permissive option (`blocking_severities`, `freshness_states_allowed`, `accepted_statuses`, `accept_entry_states`, `reviewer_kind_required`, `allow_declared_gap`, `on_forbidden_present`, `on_unknown_rule_id`, `on_not_evaluable`, `forbid_undeclared_grants`, `distinct_from_author`, `require_*`, `roles_required`, `failure_count_max`, `threshold`, `offline`, `requirement_level`, `required_provenance_level`, `gated_classes`, `domains`, `forbidden_statuses`, `forbidden_record_kinds`, `required_inputs`) are accepted by the schema and then judged against the floor table of §5.4; a permissive value is rejected at policy validation with `POL-E-WEAKEN`. This split is deliberate: it keeps the schema the structural contract and the floor table the weakening contract, so a weakening fixture is rejected with a weakening code and not with a generic schema error.

### 4.3 Profile enum and the withdrawn `default` profile

A policy names exactly one of the three graded profiles as its `assurance_profile` (D-07, `POL-01`). The former single `default` profile is withdrawn: the policy record with `assurance_profile: "default"`, or with any value outside the three, is schema-invalid and rejected (`POL-E-PROFILE`). The profile names are promotion-rigor grades and import no level name of DO-178C, IEC 61508 or ISO 26262; a policy that uses those level names or claims compliance is rejected (`POL-E-LEVEL-NAME`, `POL-11`).

### 4.4 Canonical hash rule for the policy record

`policy_record_hash` is the digest record `{canonicalization_version: "jcs-rfc8785-1", hash_algorithm, digest}` over the JCS canonical UTF-8 bytes of the policy record with the top-level members `policy_record_hash` and `signatures` removed (D-08: the signing and hashing input excludes `signatures`; timestamps stay outside content hashes). `created_at` is removed as well. Every other member, including `rationale`, `signature_policy` and every rule parameter, is inside the hash. A recorded `policy_record_hash` that does not equal the recomputed digest is rejected (`POL-E-HASH`, `POL-VR-03`).

### 4.5 Signature policy and signature entries

`signature_policy` is a closed object:

| Field | Type | Required | Rule |
|---|---|---|---|
| `root` | object | Yes | `{role: "root", offline: true, key_ids[]}`; `offline` MUST be true (§17.1 offline root, D-08); `key_ids` non-empty, unique. |
| `policy` | object | Yes | `{role: "policy", threshold, key_ids[], key_record_ref}`; `threshold` integer >= 1 and <= `key_ids` length. |
| `decision_record` | object | Yes | `{role: "decision_record", threshold, key_ids[], key_record_ref}`; same constraints. |

`key_record_ref` is `{kind: "tcb_entry" | "assumption_record", id: string}` and names the record under [THEMIS-ASSURANCE-SPEC-001 §11 or §12](../assurance/themis-assurance-spec.md) where the verification key is recorded (D-08: signing keys, verification keys and the offline root are recorded in the TCB manifest or as assumption records). Key ids of the `policy` role and of the `decision_record` role MUST be disjoint (role separation, D-08); an overlapping key id, a threshold below one, an online root or an empty key list is rejected (`POL-E-SIGNATURE`).

A signature entry is a closed object:

| Field | Type | Required | Rule |
|---|---|---|---|
| `role` | string | Yes | One of `policy`, `decision_record`. |
| `key_id` | string | Yes | Must be a member of the role's `key_ids` of the policy's `signature_policy`. |
| `algorithm` | string | Yes | Closed set `ed25519`, `ecdsa-p256-sha256`, `rsa-pss-sha256`. |
| `signature` | string | Yes | Opaque signature value, base64url `^[A-Za-z0-9_-]{16,}$`. |
| `signed_by` | string | Yes | Non-empty signer identity (role or key custodian). |
| `signed_input_digest` | digest record | Yes | The digest record of the canonical bytes signed: `policy_record_hash` for a `policy`-role signature, the decision record `record_content_hash` (§9.2) for a `decision_record`-role signature. |

A signature count below the role `threshold`, an entry whose `role` or `key_id` is outside the role's key set, a `signed_input_digest` that does not equal the recomputed content hash, or a key record that does not resolve in the input are all failing conditions of `POL-UNSIGNED-BLOCK` with the reasons `unsigned`, `under_threshold`, `untrusted_key`, `digest_mismatch` and `unresolvable_key` (§8.2).

## 5. The default V1 rule set

### 5.1 Default rule table (closed for V1, 22 rule IDs)

Each row fixes `rule_id`, `requirement`, `subject`, whether `min_status` is required, and the default parameters. A policy record carries a rule object per §4.2; for a default `rule_id` the `requirement`, `subject` and `min_status` MUST equal this table and the parameters MUST be at least as strict as the floor of §5.4.

| rule_id | requirement | subject | min_status | Default parameters (V1 floor base) | Mandatory for |
|---|---|---|---|---|---|
| `POL-REJECTED-BLOCKS` | `status_prohibition` | `mandatory_claims` | - | `{"forbidden_statuses":["rejected"]}` | all |
| `POL-UNKNOWN-BLOCKS` | `status_prohibition` | `mandatory_claims` | - | `{"forbidden_statuses":["unknown"]}` | all |
| `POL-PROVEN-STATIC` | `min_status` | `proven_static_claims` | `proven_static` | `{"accepted_statuses":["proven_static"]}` | all |
| `POL-RUNTIME-CHECK` | `min_status` | `runtime_checked_claims` | `checked_runtime` | `{"accepted_statuses":["checked_runtime"]}` | all |
| `POL-TESTS-PASS` | `tests_pass` | `tested_claims` | - | `{"required_suites":[],"failure_count_max":0}` | all |
| `POL-ASSUMPTIONS-ACCEPTED` | `assumptions_accepted` | `assumptions` | - | `{"accepted_assumption_ids":[],"require_all_in_scope_accepted":false}` | all; production `require_all_in_scope_accepted: true` |
| `POL-STALE-BLOCK` | `freshness` | `evidence_package` | - | `{"freshness_states_allowed":["fresh"],"require_revision_binding":true,"require_package_hash_recompute":true}` | all |
| `POL-UNSIGNED-BLOCK` | `signature` | `policy_and_decision_signatures` | - | `{"roles_required":["policy","decision_record"]}` | all |
| `POL-MUTATION` | `mutation_score` | `mutation_evidence` | - | development: `{"gated_classes":[],"mutation_thresholds":{}}`; staging and production: `gated_classes` = the three V1 classes and a `mutation_thresholds` entry per gated class calibrated by D-15 revision 1 (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100, `threshold_reference` `dr-asr-d15-rev1-e14-v1`) | development: excluded (§5.3); staging, production: required |
| `POL-KNOWN-VULN-EXCLUSIONS` | `dependency_status` | `dependency_advisories` | - | `{"vulnerability_source":"themis-advisory-feed-v1","exclusions":[],"blocking_severities":["critical","high"]}` | all |
| `POL-ROLLBACK-READINESS` | `rollback_readiness` | `runtime_evidence` | - | development, staging: `{"requirement_level":"when_runtime_change"}`; production: `{"requirement_level":"required"}` | all |
| `POL-PROVENANCE` | `provenance_level` | `package_provenance` | - | development: `{"required_provenance_level":"L1",...}`; staging: `{"required_provenance_level":"L2",...}`; production: `{"required_provenance_level":"L3","allow_declared_gap":true,"gap_requires_reviewer_acceptance":true}` | all |
| `POL-MANDATORY-DOMAIN` | `mandatory_domain` | `declared_domains` | - | `{"domains":[the fourteen domain codes]}` | all |
| `POL-DEPENDENCY-STATUS` | `dependency_status` | `claim_dependencies` | - | `{"require_established_dependencies":true}` | all |
| `POL-CAPABILITY-GRANT` | `capability_grant` | `capability_grants` | - | `{"required_grants":[],"forbid_undeclared_grants":true}` | all |
| `POL-TARGET-COMPATIBILITY` | `target_compatibility` | `target_binding` | - | `{"supported_target_profiles":["<policy target_profile>"],"required_abi_profile_version":"0.3.0"}` | all |
| `POL-TRANSLATOR-NOT-EVIDENCE` | `evidence_source` | `evaluation_input` | - | `{"required_inputs":[],"forbidden_record_kinds":["themis.translation_report.v1","themis.review_comment.v1","themis.review_decision.v1"],"forbidden_producer_kinds":["translator"],"on_forbidden_present":"block"}` | all |
| `POL-INPUT-MISSING` | `evidence_source` | `evaluation_input` | - | `{"required_inputs":["policy_record","evaluation_input","evidence_package"],"forbidden_record_kinds":[],"forbidden_producer_kinds":[],"on_forbidden_present":"block"}` | all |
| `POL-RULE-UNEVALUABLE` | `rule_evaluability` | `rule_set` | - | `{"on_unknown_rule_id":"block","on_not_evaluable":"block"}` | all |
| `POL-INDEPENDENT-VERIFIER` | `min_status` | `independent_verifier_obligations` | `checked_static` | `{"accepted_statuses":["proven_static","checked_static"],"verified_obligation_ids":["VR-STRUCT","VR-OWN","VR-LIFE","VR-EFF","VR-CAP","VR-EXH","VR-ABI"]}` | development: excluded (§5.3); staging, production: required |
| `POL-TCB-MANIFEST` | `tcb_manifest` | `tcb_manifest_binding` | - | `{"manifest_hash_bound":true,"accept_entry_states":["validated","explicitly_accepted"],"require_profile_match":true}` | development, staging: excluded (§5.3); production: required |
| `POL-INDEPENDENT-REVIEWER` | `independent_reviewer` | `independent_reviewer_record` | - | `{"distinct_from_author":true,"reviewer_kind_required":"human","require_reviewer_did_not_produce_evidence":true}` | development, staging: excluded (§5.3); production: required |

Every bullet of the §17 default V1 policy is carried: "Any mandatory `rejected` claim blocks promotion" (`POL-REJECTED-BLOCKS`), "Any mandatory `unknown` claim blocks promotion" (`POL-UNKNOWN-BLOCKS`), "Required static proofs must be `proven_static` or the exact policy-approved static-analysis status" (`POL-PROVEN-STATIC`), "Required runtime checks must be present and validated" (`POL-RUNTIME-CHECK`), "Required tests must pass" (`POL-TESTS-PASS`), "Assumptions must be explicitly accepted by policy" (`POL-ASSUMPTIONS-ACCEPTED`), "Stale or unsigned evidence blocks promotion" (`POL-STALE-BLOCK`, `POL-UNSIGNED-BLOCK`), and the §17 mandatory requirement bullets for provenance, mandatory domains, minimum status, dependency status, capability grants, target compatibility, test and operational evidence, mutation evidence, known vulnerabilities and exclusions, and rollback readiness.

### 5.2 Rule semantics (evaluation operation per requirement)

A rule evaluates to exactly one `outcome` from the owning enum of §17.1 and D-08: `satisfied`, `violated`, `unknown` or `not_applicable`. `unknown` means the rule could not be evaluated; it blocks exactly as `violated` does. Each rule carries the input references it read (§9.1).

| Requirement | Evaluation operation (fail-closed) |
|---|---|
| `mandatory_domain` | For every domain code in `parameters.domains`: the package `coverage.domains` entry for the domain MUST exist with `supported: true`, and at least one mandatory claim of the domain MUST have an effective status outside `unknown` and `rejected`. A missing coverage entry, an unsupported domain or zero established claims yields `violated` with reason `mandatory_domain_not_established`. |
| `min_status` | Select the claims of `subject`. For every selected claim: the effective status MUST be in `parameters.accepted_statuses`; an effective `unknown` or `rejected` is never in `accepted_statuses` for a default rule; a `not_applicable` effective status counts only when the claim binds a `rule_id` and `registry_version` that resolve under EVIDENCE-001 §11, otherwise the claim effective status is `unknown`. For `POL-INDEPENDENT-VERIFIER`: for every obligation id in `verified_obligation_ids`, at least one `proof` evidence record exists with payload `obligation_id` equal to the id and `verdict` in `accepted_statuses`, its `producer.id` resolves to a TCB manifest entry of `component_kind: verifier`, and a claim citing it has an effective status in `accepted_statuses`; a missing obligation yields `violated` with reason `obligation_not_established`, a verdict outside `accepted_statuses` (including `unsupported` and `unknown`) yields `violated` with reason `verifier_verdict_not_accepted`. |
| `status_prohibition` | For every mandatory claim: neither the declared `status` nor the effective status may be in `parameters.forbidden_statuses`. Otherwise `violated` with reason `forbidden_status:<status>` and the claim id cited. |
| `dependency_status` | With `require_established_dependencies: true`: every dependency claim of `claim_dependencies` has an effective status outside `unknown` and `rejected`; every referenced evidence record has `status: valid` and `artifact_retrievable: true`; a dependency that is not established yields `violated` with reason `dependency_not_established`. With `vulnerability_source` (`POL-KNOWN-VULN-EXCLUSIONS`): every entry of `dependency_advisories` whose `advisory_source` equals `vulnerability_source` and whose `severity` is in `blocking_severities` (or `unknown`) MUST be listed in `parameters.exclusions` with a non-empty `justification` and `approver_role`; an advisory whose `advisory_source` differs from `vulnerability_source` is not covered and yields `violated` with reason `advisory_source_mismatch`; an unexcluded blocking advisory yields `violated` with reason `advisory_not_excluded`; a missing `dependency_advisories` member yields `POL-INPUT-MISSING`. |
| `capability_grant` | The `capability_grants` entries and the `parameters.required_grants` entries must match as sets on `{capability_class, rights, boundary}`; with `forbid_undeclared_grants: true` a grant in the input that is not required yields `violated` with reason `undeclared_grant`; a required grant that is absent yields `violated` with reason `required_grant_missing`; a missing `capability_grants` member yields `POL-INPUT-MISSING`. |
| `target_compatibility` | `evaluation_input.target_profile` MUST be in `parameters.supported_target_profiles` and equal `policy_record.target_profile`; `evaluation_input.target.abi_profile_version` MUST equal `parameters.required_abi_profile_version`; every claim `target_profile` MUST equal `evaluation_input.target_profile`. An unrecognized target profile yields `violated` with reason `unrecognized_target_profile`; a target triple outside `evaluation_input.target_profile`'s declared triple yields `violated` with reason `target_mismatch`. |
| `tests_pass` | For every selected claim whose `required_status` is `tested` and every `test` evidence record it cites: the record `test` payload `failure_count` MUST be <= `parameters.failure_count_max`; every suite in `parameters.required_suites` MUST have at least one passing `test` evidence record; a claim whose only evidence failed yields `violated` with reason `test_failed`; a coverage claim whose `coverage.status` is `none` for a mandatory suite yields `violated` with reason `coverage_missing`. |
| `mutation_score` | For every `target_class` in `parameters.gated_classes`: at least one `mutation` evidence record of that class MUST exist in the package (none yields `violated` with reason `missing_mutation_evidence`); for every `mutation` evidence record of that class: the record MUST declare `mutation_thresholds[target_class]`, its `mutation_score` rational MUST be >= `minimum_score` (exact rational comparison, `numerator/denominator`), and its `threshold_reference` MUST be non-empty; the claim citing it MUST be `tested` (D-15, mutation evidence is `tested` only, never `proven_static`). A mutation-backed claim declared stronger than `tested` yields `violated` with reason `mutation_not_tested_only`; a score below the threshold yields `violated` with reason `mutation_below_threshold`; a gated class with no declared threshold yields `violated` with reason `missing_threshold` and is a policy weakening for staging and production (`POL-E-WEAKEN`). |
| `assumptions_accepted` | For every assumption in `assumptions`: the assumption id MUST be in `parameters.accepted_assumption_ids`, and its `acceptance_state` MUST be `accepted`; with `require_all_in_scope_accepted: true` every assumption record of the package, in scope or referenced, MUST be `accepted` with non-empty `owner`, `scope` and at least one of `review_trigger` or `expiry`. An unaccepted, pending or expired assumption yields `violated` with reason `assumption_not_accepted`; an assumption that is cited but not listed yields `violated` with reason `assumption_not_accepted_by_policy`. |
| `freshness` | `evidence_package.freshness_state` MUST be in `parameters.freshness_states_allowed` and, for every default rule, that set is exactly `["fresh"]`. With `require_revision_binding: true`: `evaluation_input.revision` equals the package triple `(source_revision, tir_hash, tir_schema_version)`, and `artifacts[].source_revision` and `artifacts[].tir_hash` equal the same triple. With `require_package_hash_recompute: true`: the recorded `package_hash` equals the digest recomputed over the package hash input of EVIDENCE-001 §9. A stale, invalidated or unverified package yields `violated` with reason `evidence_not_fresh`; a revision mismatch yields `violated` with reason `revision_mismatch`; a package hash that does not recompute yields `violated` with reason `package_hash_mismatch`. |
| `signature` | For every role in `parameters.roles_required`: the record of that role carries at least `signature_policy.<role>.threshold` signature entries with `role` equal to the role, `key_id` in that role's `key_ids`, `signed_input_digest` equal to the recomputed content hash (§4.4, §9.2), and a key record resolvable through `key_record_ref` in the input (`tcb_manifest.tcb_entries[].entry_id` when `kind` is `tcb_entry`; `evidence_package.assumptions[].assumption_id` when `kind` is `assumption_record`). A missing entry yields `violated` with reason `unsigned`; too few entries `under_threshold`; an entry outside the role key set `untrusted_key`; a digest mismatch `digest_mismatch`; an unresolvable key record `unresolvable_key`. |
| `rollback_readiness` | With `requirement_level: "when_runtime_change"`: when `evaluation_input.runtime_change` is `false` the rule is `not_applicable` with reason `no_runtime_change`; when it is `true` the runtime evidence conditions apply; a missing `runtime_change` member is `POL-INPUT-MISSING`. The conditions read the `themis.runtime_evidence.v1` and `themis.deployment_record.v1` records of [THEMIS-REVEVO-001 §"Policy input POL-ROLLBACK-READINESS"](../runtime/themis-runtime-evolution.md) fail-closed: a supported `runtime_evidence_version`; `build_artifact_hash` equal to `evaluation_input.evaluated_artifact_hash`; a `module_generations` entry with state `current` and a retained entry matching `deployment_record.rollback_target.generation`; at least one `replacement_events` entry for the current generation; a `rollback_events` entry whose `result` is `succeeded`, or `failed_not_available` with `state_migration` `irreversible_no_reverse`; and `supervisor_events` covering both a `fault_injection` and a `recovery` event. Any failing or missing condition, unsupported version or mismatched artifact hash yields `violated` with the specific reason (`runtime_evidence_missing`, `unsupported_runtime_evidence_version`, `artifact_hash_mismatch`, `rollback_target_not_retained`, `no_replacement_event`, `rollback_not_observed`, `supervisor_evidence_incomplete`). |
| `provenance_level` | Level ladder `L1 < L2 < L3`. The package `provenance` block substantiates `L1` when `attestation_ref` and `signer_identity` are non-empty and `L2` when additionally `signature` and `signed_at` are non-empty; `L3` is the hardened target beyond the V1 block and is never substantiated by the package provenance block alone (no hardened build platform exists in V1, §17.2). `evaluation_input.provenance_declaration` carries `{declared_level, achieved_level, gap}`. A missing declaration when the rule requires a level above `L1` yields `POL-INPUT-MISSING`. `declared_level` below `required_provenance_level` yields `violated` with reason `declared_provenance_level_below_required`; an `achieved_level` above the level the package provenance block substantiates yields `violated` with reason `provenance_level_unsubstantiated`; an achieved level equal to or above the required level is `satisfied`; an achieved level below the required level is `satisfied` only when `allow_declared_gap` is true, `gap` is non-null with a non-empty `justification`, and, with `gap_requires_reviewer_acceptance: true`, `gap.reviewer_acceptance_ref` equals `evaluation_input.independent_reviewer.reviewer_ref`; the gap is listed as a declared gap. Otherwise `violated` with reason `provenance_below_level` or `provenance_gap_unaccepted`. `L1` is a recorded provenance, not authenticity evidence. |
| `tcb_manifest` | `evaluation_input.tcb_manifest` MUST be present; `manifest_hash` MUST equal the digest recomputed over the manifest content hash input of [THEMIS-PRES-001 §3.7](../preservation/themis-preservation-and-tcb.md) and MUST equal `evidence_package.tcb_manifest_ref.manifest_hash` with matching `manifest_id`; with `require_profile_match: true` the manifest `assurance_profile` equals `policy_record.assurance_profile`; every non-base entry (`coverage` not `base_member`) MUST have `acceptance.state` in `parameters.accept_entry_states`; with `manifest_hash_bound: true` the package `tcb_manifest_ref.manifest_hash` MUST be non-null. A missing manifest yields `violated` with reason `tcb_manifest_missing`; a hash mismatch `tcb_manifest_hash_mismatch`; a profile mismatch `tcb_manifest_profile_mismatch`; an unvalidated or unaccepted entry `tcb_entry_not_accepted`. |
| `independent_reviewer` | `evaluation_input.independent_reviewer` MUST be present as `{reviewer_ref, author_ref, distinct, reviewer_kind}`; `distinct` MUST be true and `reviewer_ref` MUST differ from `author_ref` (D-07 production independence); with `reviewer_kind_required: "human"` the `reviewer_kind` is `human`; with `require_reviewer_did_not_produce_evidence: true` the `reviewer_ref` MUST NOT equal any claim `producer_id`, evidence `producer.id` or assumption `owner` in the package, nor `provenance.signer_identity`. A missing record yields `violated` with reason `reviewer_missing`; a self-review `reviewer_is_author`; a non-human reviewer `reviewer_not_human`; a reviewer that produced evidence `reviewer_produced_evidence`. |
| `evidence_source` | With `forbidden_record_kinds` and `forbidden_producer_kinds` (`POL-TRANSLATOR-NOT-EVIDENCE`): no record of a forbidden kind may appear in `presented_records` or anywhere in `evaluation_input` except in `explanation_reference` of a decision record; no claim `producer_id`, evidence `producer.id`, or `producer_kind` may be a translator; a `themis.translation_report.v1`, `themis.review_comment.v1` or `themis.review_decision.v1` record is **rejected, not ignored** — `violated` with reason `translator_report_presented_as_evidence` and the offending path cited (§8.3). With `required_inputs` (`POL-INPUT-MISSING`): every listed member MUST be present and non-null; a missing required input yields `violated` with reason `required_input_missing:<member>`. |
| `rule_evaluability` | Every rule of `policy_record.rules` MUST produce an outcome other than `unknown`. A rule whose `requirement` has no evaluator, whose required parameters are incomplete, whose subject cannot resolve, or a `rule_id` that appears in an input or in a decision record but is not defined in the policy yields `unknown` on that rule, and `POL-RULE-UNEVALUABLE` is `violated` with reason `unknown_rule_id` or `rule_not_evaluable`. With `on_unknown_rule_id` or `on_not_evaluable` other than `block`, the policy is rejected (`POL-E-WEAKEN`). |

### 5.3 Per-profile applicability and permitted `not_applicable` reasons

Every default rule applies to every profile unless the row below excludes it (D-07: "every §17 blocking default rule applies to every profile"; a profile changes the required evidence only). A rule is `not_applicable` ONLY for a reason from the closed enum below and ONLY where the table permits that reason for that `rule_id`; any other attempt at `not_applicable` makes the outcome `unknown` and blocks promotion.

Closed `not_applicable` reason enum: `profile_excludes_requirement`, `no_claim_with_required_status`, `no_runtime_change`, `no_capability_grants_declared`, `no_dependency_advisories`.

| rule_id | Permitted `not_applicable` reason | Condition |
|---|---|---|
| `POL-MUTATION` | `profile_excludes_requirement` | `assurance_profile` is `development` (D-15: development does not require mutation evidence). |
| `POL-INDEPENDENT-VERIFIER` | `profile_excludes_requirement` | `assurance_profile` is `development` (§17.2). |
| `POL-TCB-MANIFEST` | `profile_excludes_requirement` | `assurance_profile` is `development` or `staging` (§17.2). |
| `POL-INDEPENDENT-REVIEWER` | `profile_excludes_requirement` | `assurance_profile` is `development` or `staging` (§17.2). |
| `POL-PROVEN-STATIC` | `no_claim_with_required_status` | No mandatory claim has `required_status: proven_static`. |
| `POL-RUNTIME-CHECK` | `no_claim_with_required_status` | No mandatory claim has `required_status: checked_runtime`. |
| `POL-TESTS-PASS` | `no_claim_with_required_status` | No mandatory claim has `required_status: tested`. |
| `POL-ROLLBACK-READINESS` | `no_runtime_change` | `requirement_level` is `when_runtime_change` and `evaluation_input.runtime_change` is `false`. |
| `POL-CAPABILITY-GRANT` | `no_capability_grants_declared` | `parameters.required_grants` is empty and `evaluation_input.capability_grants` is empty. |
| `POL-KNOWN-VULN-EXCLUSIONS` | `no_dependency_advisories` | `evaluation_input.dependency_advisories` is empty and `parameters.exclusions` is empty. |

All other rules (including `POL-REJECTED-BLOCKS`, `POL-UNKNOWN-BLOCKS`, `POL-ASSUMPTIONS-ACCEPTED`, `POL-STALE-BLOCK`, `POL-UNSIGNED-BLOCK`, `POL-PROVENANCE`, `POL-MANDATORY-DOMAIN`, `POL-DEPENDENCY-STATUS`, `POL-TARGET-COMPATIBILITY`, `POL-TRANSLATOR-NOT-EVIDENCE`, `POL-INPUT-MISSING`, `POL-RULE-UNEVALUABLE`) have no permitted `not_applicable` reason and MUST evaluate to `satisfied` or `violated` (or `unknown`, which blocks).

### 5.4 Default floors and weakening (rejected policy)

Each default rule has a floor: the weakest parameter values a policy of a profile may set. A policy that sets a weaker value, drops a mandatory rule, changes a default rule's `requirement` or `subject`, reuses a default `rule_id` for another rule, or adds a permissive option is **rejected before evaluation** with `POL-E-WEAKEN` (or `POL-E-RULE-ID` / `POL-E-SIGNATURE` as named). The decision record then carries the error code in `blocking[]` with the offending input path.

| rule_id | Floor (per profile where it differs) | Example of a setting rejected as `POL-E-WEAKEN` |
|---|---|---|
| `POL-REJECTED-BLOCKS` | `forbidden_statuses` contains `rejected`; non-empty | `["unknown"]` or `[]` |
| `POL-UNKNOWN-BLOCKS` | `forbidden_statuses` contains `unknown`; non-empty | `[]` |
| `POL-PROVEN-STATIC` | `accepted_statuses` contains `proven_static` and a subset of `{proven_static, checked_static}` | adding `tested`, `assumed`, `not_applicable` |
| `POL-RUNTIME-CHECK` | `accepted_statuses` equals `["checked_runtime"]` | `["checked_runtime","tested"]` |
| `POL-TESTS-PASS` | `failure_count_max` equals `0` | `1` |
| `POL-ASSUMPTIONS-ACCEPTED` | production: `require_all_in_scope_accepted: true`; development and staging: any value allowed (true is stricter) | production `false` |
| `POL-STALE-BLOCK` | `freshness_states_allowed` equals `["fresh"]`; both `require_*` flags `true` | `["fresh","stale"]`, `require_package_hash_recompute: false` |
| `POL-UNSIGNED-BLOCK` | `roles_required` contains `policy` and `decision_record`; each role threshold >= 1; root `offline: true`; role key sets disjoint | `roles_required: ["decision_record"]`, `threshold: 0`, `offline: false` |
| `POL-MUTATION` | staging, production: `gated_classes` contains `verifier_rules`, `tctl_validator_rules`, `claim_mapping_rules` and not `application_code`; a `mutation_thresholds` entry per gated class with non-empty `threshold_reference`, `0 <= numerator <= denominator`, `denominator >= 1`; each gated class threshold at or above the calibrated value of D-15 revision 1 (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100) and strictly above the application-code baseline 1/2; any `application_code` threshold strictly lower than each of the three (D-15); the pending-campaign placeholder `threshold_reference` `e14-campaign-pending-uncalibrated` rejected; development: `gated_classes: []` and `mutation_thresholds: {}` (a development policy that declares thresholds must satisfy the staging rules) | staging with `mutation_thresholds: {}`; a gated class with no threshold; `threshold_reference: ""` or `threshold_reference: "e14-campaign-pending-uncalibrated"`; a gated class threshold at or below 1/2 or below the calibrated value; `application_code` score equal to or above the `verifier_rules` score; `gated_classes` adding `application_code` or requiring whole-codebase mutation |
| `POL-KNOWN-VULN-EXCLUSIONS` | `vulnerability_source` non-empty; `blocking_severities` contains `critical` and `high`; every exclusion has non-empty `advisory_id`, `justification` and `approver_role` | `blocking_severities: []` or `["low"]`; exclusion without `justification` |
| `POL-ROLLBACK-READINESS` | development, staging: `when_runtime_change` or `required`; production: `required` | production `when_runtime_change` |
| `POL-PROVENANCE` | development `L1` or higher; staging `L2` or higher with `allow_declared_gap: false`; production `L3` with `gap_requires_reviewer_acceptance: true`; `allow_declared_gap: true` requires `gap_requires_reviewer_acceptance: true` | staging `L1`; production `allow_declared_gap: false`; staging `allow_declared_gap: true` |
| `POL-MANDATORY-DOMAIN` | `domains` equals the fourteen domain codes of §1 item 5 | dropping `dep` or any domain |
| `POL-DEPENDENCY-STATUS` | `require_established_dependencies: true` | `false` |
| `POL-CAPABILITY-GRANT` | `forbid_undeclared_grants: true` | `false` |
| `POL-TARGET-COMPATIBILITY` | `supported_target_profiles` contains `policy_record.target_profile`; `required_abi_profile_version` non-empty | removing the policy's own `target_profile` |
| `POL-TRANSLATOR-NOT-EVIDENCE` | `forbidden_record_kinds` contains the three translator record kinds; `on_forbidden_present` equals `block` | `on_forbidden_present: "ignore"`; dropping `themis.translation_report.v1` |
| `POL-INPUT-MISSING` | `required_inputs` contains `policy_record`, `evaluation_input`, `evidence_package`; `on_forbidden_present` equals `block` | dropping `evidence_package` from `required_inputs` |
| `POL-RULE-UNEVALUABLE` | `on_unknown_rule_id` equals `block`; `on_not_evaluable` equals `block` | `"allow"` |
| `POL-INDEPENDENT-VERIFIER` | `accepted_statuses` contains `checked_static` and a subset of `{proven_static, checked_static}`; `verified_obligation_ids` contains the seven obligation IDs `VR-STRUCT`, `VR-OWN`, `VR-LIFE`, `VR-EFF`, `VR-CAP`, `VR-EXH`, `VR-ABI` (D-03) | `accepted_statuses: ["checked_static","unknown"]`; dropping `VR-CAP` |
| `POL-TCB-MANIFEST` | `manifest_hash_bound: true`; `require_profile_match: true`; `accept_entry_states` non-empty subset of `{validated, explicitly_accepted}` | `accept_entry_states: ["validated","planned"]`; `require_profile_match: false` |
| `POL-INDEPENDENT-REVIEWER` | `distinct_from_author: true`; `reviewer_kind_required: "human"`; `require_reviewer_did_not_produce_evidence: true` | `distinct_from_author: false`; `reviewer_kind_required: "agent"` |

### 5.5 Added rules (a profile MAY add rules)

A profile policy MAY add rules to the default policy (§17, D-07: "a policy adds a rule only with its rationale in the policy record"; V1 cap = the rules needed for fail-closed promotion). An added rule:

1. has a `rule_id` that is not one of the 22 default IDs, matching the `rule_id` pattern;
2. carries a non-empty `rationale`; an added rule without a rationale is rejected (`POL-E-RULE-ID`);
3. uses a `requirement` from the closed 17-value enum and a `subject` from the closed 20-value subject enum, with the closed parameter shape of §4.2.1;
4. is evaluated by the same operation of §5.2 as its requirement; an added rule whose required parameters are incomplete, whose subject cannot resolve, or whose `requirement` has no evaluator yields `unknown` and blocks; `POL-RULE-UNEVALUABLE` is then `violated`;
5. cannot waive, disable, restrict or weaken a default rule: a permissive value in an added rule is rejected by the same floor rules (`POL-E-WEAKEN`) where the requirement is one of the default requirements; an attempt to give an added rule one of the default `rule_id` values is `POL-E-RULE-ID`.

## 6. Policy composition and validation

A policy is validated before any rule is evaluated (`POL-VR-07` to `POL-VR-14`). A rejected policy yields a decision record with `decision: "block"`, an empty evaluation of rules (no rule outcome is computed over a rejected policy) and one `blocking[]` entry per error. Closed policy error codes:

| Code | Meaning |
|---|---|
| `POL-E-FIELD` | Record shape violation: unknown field, missing required field, duplicate `rule_id`, unknown parameter member, empty `supported_target_profiles` or malformed identifier. |
| `POL-E-VERSION` | `schema_version` or `canonicalization_version` outside the supported set; `policy_version` not a SemVer triple. |
| `POL-E-HASH` | Recorded `policy_record_hash` does not equal the recomputed digest (§4.4). |
| `POL-E-PROFILE` | `assurance_profile` outside `{development, staging, production}` (including `default`), or `assurance_profile`/`target_profile` of the policy differs from the evaluation input. |
| `POL-E-REQUIREMENT` | `requirement` outside the closed 17-value enum. |
| `POL-E-RULE-ID` | Malformed `rule_id`; a default `rule_id` reused with a different `requirement`, `subject` or `min_status`; an added rule without `rationale`; an added rule reusing a default `rule_id`. |
| `POL-E-WEAKEN` | Any floor violation of §5.4; a default rule mandatory for the profile is missing or marked excluded in the policy; a permissive option; a missing mutation threshold for a gated class; a threshold relation violation (D-15). |
| `POL-E-LEVEL-NAME` | A string of the policy names a design-assurance, integrity or safety level of DO-178C, IEC 61508 or ISO 26262 (`DO-178C`, `DO-178`, `IEC 61508`, `ISO 26262`, `DAL A` to `DAL D`, `SIL 1` to `SIL 4`, `ASIL`) or claims compliance with those standards (D-07, `POL-11`). |
| `POL-E-SIGNATURE` | `signature_policy` invalid: role threshold below one or above the key count, empty key list, overlapping `policy` and `decision_record` key ids, `root.offline` false, or malformed `key_record_ref`. |

A policy error is one way a promotion blocks; the fail-closed input conditions of §8.2 are the other. Both appear in `blocking[]` with the error/rule code, the reason and the input reference.

## 7. Evaluation input `themis.policy_evaluation_input.v1`

### 7.1 Fields

The evaluation input is the single machine-readable bundle the policy engine consumes together with the policy record. It is closed-world at its own members; the embedded foreign records are validated against their owning schemas (`POL-VR-15`).

| Field | Type | Required | Rule |
|---|---|---|---|
| `record_kind` | string | Yes | `"themis.policy_evaluation_input.v1"`. |
| `schema_version` | string | Yes | `"1.0"`. |
| `canonicalization_version` | string | Yes | `"jcs-rfc8785-1"`. |
| `input_id` | string | Yes | Identifier of §2. |
| `assurance_profile` | string | Yes | Closed set `development`, `staging`, `production`; MUST equal the policy `assurance_profile` (`POL-E-PROFILE`). |
| `target_profile` | string | Yes | MUST be in the policy `supported_target_profiles` and equal the policy `target_profile` (`POL-TARGET-COMPATIBILITY` otherwise). |
| `policy_ref` | object | Yes | `{policy_id, policy_version, policy_record_hash}` of the policy record evaluated; MUST equal the evaluated policy record (`POL-VR-23`). |
| `evidence_package` | object | Yes | The `themis.evidence_package.v1` record verbatim (EVIDENCE-001); validated against `spec/evidence/themis-evidence-package.schema.json`. Its required top-level members are pinned in the schema; the record is otherwise validated against its owning schema. |
| `tcb_manifest` | object or null | Yes | The `themis.tcb_manifest.v1` record verbatim ([THEMIS-PRES-001 §3](../preservation/themis-preservation-and-tcb.md)) or null when the profile excludes `POL-TCB-MANIFEST`. |
| `runtime_evidence` | object or null | Yes | The `themis.runtime_evidence.v1` record verbatim (THEMIS-REVEVO-001) or null when no runtime change is evaluated. |
| `deployment_record` | object or null | Yes | The `themis.deployment_record.v1` record verbatim (THEMIS-REVEVO-001) or null. |
| `revision` | object | Yes | `{source_revision, tir_hash, tir_schema_version}`; MUST equal the package revision triple (`POL-STALE-BLOCK`). |
| `target` | object | Yes | `{triple, abi_profile_version}`; the ABI target record of the evaluated artifact. |
| `evaluated_artifact_hash` | digest record | Yes | Hash of the build artifact under evaluation; compared with `runtime_evidence.build_artifact_hash` and with `artifacts[]` (§9.1). |
| `capability_grants` | array | Yes | `[{grant_id, capability_class, rights, boundary, tir_hash}]`; the capability-grant declaration attested against the TIR hash; empty array allowed and never omitted. |
| `dependency_advisories` | array | Yes | `[{advisory_id, dependency_id, severity, advisory_source}]`; `severity` in `critical`, `high`, `medium`, `low`, `unknown`; empty array allowed and never omitted. |
| `provenance_declaration` | object | Yes | `{declared_level, achieved_level, gap}` with `declared_level` and `achieved_level` in `L1`, `L2`, `L3` and `gap` null or `{justification, reviewer_acceptance_ref}`. |
| `independent_reviewer` | object or null | Yes | `{reviewer_ref, author_ref, distinct, reviewer_kind}` or null when the profile excludes `POL-INDEPENDENT-REVIEWER`. |
| `runtime_change` | boolean | Yes | Whether the evaluated change is a runtime-evolution or deployment change whose rollback readiness is evaluated. |
| `presented_records` | array | Yes | Records presented to the engine as assurance evidence; empty array allowed and never omitted. A record whose `record_kind` is a translator record kind is rejected under `POL-TRANSLATOR-NOT-EVIDENCE` (§5.2, §8.3); any other record is validated against its owning schema. |
| `created_at` | string | Yes | Timestamp; outside any hash. |

### 7.2 Translator report is never an evaluation input

A translator report is not a valid input for promotion. The record kinds `themis.translation_report.v1`, `themis.review_comment.v1` and `themis.review_decision.v1` of [THEMIS-REPORT-001](../translation/themis-report.md) MUST NOT appear in `presented_records`, as a member or nested member of the evaluation input, as an evidence reference of a claim, as a `producer` or `producer_id` of a claim or evidence record, or as an input reference of a rule. A translator report presented as assurance evidence or as promotion authorization is **rejected** (`violated`, reason `translator_report_presented_as_evidence`, rule `POL-TRANSLATOR-NOT-EVIDENCE`) and never ignored or silently dropped (D-08 `PDS-14`; §17.1 "MUST NOT accept a translator report as assurance evidence or as promotion authorization"). A translator projection may be named only by the `explanation_reference` of a decision record (§9.1), which is a rendering pointer and carries no authority.

## 8. Evaluation semantics and fail-closed behaviour

### 8.1 Decision rule

The decision record `decision` takes exactly `allow` or `block`.

- `allow` if and only if: policy validation produced no `POL-E-*` code; every rule of `policy_record.rules` has outcome `satisfied` or `not_applicable` with a permitted reason (§5.3); and no rule has outcome `unknown`.
- `block` otherwise. `blocking[]` lists every rule outcome in `{violated, unknown}` and every `POL-E-*` code, each with `rule_id` (or error code), `outcome`, a non-empty `reason` and a non-empty `input_refs` array.

There is no permissive default. A condition the engine cannot evaluate is `unknown` and blocks (§17: "an unknown `rule_id` and a rule that cannot be evaluated all evaluate to `block`; no permissive default applies").

### 8.2 Fail-closed conditions

| Condition | Outcome | rule_id / code |
|---|---|---|
| Missing required input member | block | `POL-INPUT-MISSING` (reason `required_input_missing:<member>`) |
| Stale, invalidated or unverified package | block | `POL-STALE-BLOCK` (`evidence_not_fresh`) |
| Revision or `tir_hash` mismatch | block | `POL-STALE-BLOCK` (`revision_mismatch`) |
| Package hash does not recompute | block | `POL-STALE-BLOCK` (`package_hash_mismatch`) |
| Unsigned, under-threshold, untrusted-key or digest-mismatched signature | block | `POL-UNSIGNED-BLOCK` (`unsigned`, `under_threshold`, `untrusted_key`, `digest_mismatch`, `unresolvable_key`) |
| Unrecognized `assurance_profile` or `default` | block | `POL-E-PROFILE` |
| Unrecognized `target_profile` | block | `POL-TARGET-COMPATIBILITY` (`unrecognized_target_profile`) |
| Unknown `rule_id` or rule not evaluable | block | the rule's outcome `unknown` plus `POL-RULE-UNEVALUABLE` (`unknown_rule_id`, `rule_not_evaluable`) |
| Translator report presented as evidence | block | `POL-TRANSLATOR-NOT-EVIDENCE` (`translator_report_presented_as_evidence`) |
| Weak/waived policy, forbidden level name, bad signature policy | block | `POL-E-WEAKEN`, `POL-E-LEVEL-NAME`, `POL-E-SIGNATURE` |

### 8.3 Translator isolation in the decision path

The policy engine is separate from the compiler and the translator ([THEMIS-ARCH-LANG-001 §5.8](../architecture/themis-architecture-spec.md)). The decision record is the decision authority. The human-readable explanation is a translator projection whose id may be recorded in `explanation_reference`; the explanation is not the decision authority and a translator MUST NOT alter a decision, a policy or a per-rule outcome (§17). The decision record carries no translator-authored status, evidence or policy field.

## 9. Promotion decision record `themis.promotion_decision_record.v1`

### 9.1 Fields

| Field | Type | Required | Rule and source |
|---|---|---|---|
| `record_kind` | string | Yes | `"themis.promotion_decision_record.v1"`. |
| `schema_version` | string | Yes | `"1.0"`. |
| `canonicalization_version` | string | Yes | `"jcs-rfc8785-1"`. |
| `decision_id` | string | Yes | Pattern of §2; unique in the audit store. |
| `decision` | string | Yes | `allow` or `block` (§8.1). |
| `policy_id` | string | Yes | From the evaluated policy record. |
| `policy_version` | string | Yes | From the evaluated policy record. |
| `policy_record_hash` | digest record | Yes | Must equal the evaluated policy record's recomputed hash (`POL-VR-23`). |
| `assurance_profile` | string | Yes | Closed set; equals the policy and input profile. |
| `target_profile` | string | Yes | Equals the policy and input target profile. |
| `subject_revision` | string | Yes | Source revision of the evaluated subject (D-08). |
| `tir_hash` | digest record | Yes | TIR hash of the evaluated subject (D-08). |
| `tir_schema_version` | string | Yes | TIR schema version bound to `tir_hash`. |
| `artifacts` | array | Yes | `[{artifact_id, artifact_kind, content_hash, source_revision, tir_hash}]`; `artifact_kind` closed set `source_tree`, `tir`, `build_artifact`, `evidence_package`, `tcb_manifest`; at least one `build_artifact` entry whose `content_hash` equals `evaluated_artifact_hash` (D-08 `artifact_hashes`). |
| `assurance_package_hash` | digest record | Yes | Equals `evidence_package.package_hash` (D-08). |
| `input_record_hash` | digest record | Yes | JCS digest of the evaluation input record (§7) with its `created_at` removed (`POL-VR-24`): the replay key of the evaluation. |
| `claims_considered` | array | Yes | `[{claim_id, status, effective_status, blocking_rule_ids}]`; one entry per claim of the package, sorted by `claim_id`; `status` is the declared status, `effective_status` the computed effective status (EVIDENCE-001 §10.4), `blocking_rule_ids` the rules that cited the claim. |
| `rules_evaluated` | array | Yes | `[{rule_id, requirement, outcome, not_applicable_reason, reason, inputs}]`; one entry per rule of `policy_record.rules`; `outcome` in `satisfied`, `violated`, `unknown`, `not_applicable` (D-08); `not_applicable_reason` is non-null iff `outcome` is `not_applicable` and from the closed enum of §5.3; `reason` non-empty when `outcome` is not `satisfied`; `inputs` non-empty array of input reference strings (`POL-VR-19`). |
| `blocking` | array | Yes | `[{rule_id, outcome, reason, input_refs}]`; `outcome` in `violated`, `unknown`; empty array iff `decision` is `allow`; every entry cites a `rule_id` (default rule, added rule or `POL-E-*` code), a non-empty `reason` and a non-empty `input_refs` array. |
| `explanation_reference` | object or null | Yes | `{kind: "translator_projection", ref}` or null; a rendering pointer only, never authority and outside the content hash (§9.2). |
| `independent_reviewer_reference` | object or null | Yes | `{reviewer_ref, author_ref, distinct, reviewer_kind}` or null; required non-null in `production` (§17.2, `POL-INDEPENDENT-REVIEWER`). |
| `timestamp` | string | Yes | UTC timestamp `YYYY-MM-DDTHH:MM:SSZ`; outside the content hash and determines the audit path date (§10). |
| `supersedes_decision_id` | string or null | Yes | Non-null only on a correction record that names the superseded `decision_id` (§10); never equal to its own `decision_id`. |
| `record_content_hash` | digest record | Yes | §9.2. |
| `signatures` | array | Yes | `decision_record`-role signature entries per §4.5 over `record_content_hash`; an unsigned or under-threshold decision record blocks promotion (§8.2). |

### 9.2 Content hash and signatures

`record_content_hash` is the digest record `{canonicalization_version: "jcs-rfc8785-1", hash_algorithm, digest}` over the JCS canonical UTF-8 bytes of the decision record with the top-level members `record_content_hash`, `signatures`, `timestamp` and `explanation_reference` removed (D-08: the signing and hashing input is the canonical bytes of the record with `signatures` removed; timestamps and rendering metadata stay outside content hashes). Every other member of §9.1 is inside the hash, including `rules_evaluated`, `blocking`, `claims_considered`, `artifacts`, `policy_record_hash` and `input_record_hash`. A recorded `record_content_hash` that does not recompute is invalid (`POL-VR-04`). Each `decision_record`-role signature entry carries `signed_input_digest` equal to the recomputed `record_content_hash`.

### 9.3 Per-rule outcome enum

The owning outcome enum is `satisfied`, `violated`, `unknown`, `not_applicable` (§17.1, D-08). `satisfied` and `violated` are established evaluations; `unknown` is the fail-closed outcome of a rule that could not be evaluated and blocks as `violated` does; `not_applicable` requires a reason from the closed enum of §5.3 permitted for that `rule_id`. An allow decision therefore means every mandatory rule of the policy is `satisfied` or permitted `not_applicable`.

## 10. Promotion decision audit storage convention

The decision record is durable before promotion proceeds; a promotion without a durable record is blocked (§17.1). The store is owned by the promotion gate, is outside the compiler and the translator, is append-only and is keyed by `decision_id` (D-08). This artifact fixes the concrete layout; the owning decision is §17.1 and D-08 (see §1 item 7 on D-18).

1. **Root.** A `decisions/` directory of the promotion gate, outside the compiler source tree and outside the translator. The record content is stored exactly as the canonical JSON bytes whose digest is `record_content_hash`.
2. **Record path and naming.** `decisions/<YYYY-MM-DD>/<decision_id>.json`, where `<YYYY-MM-DD>` is the UTC date part of the record `timestamp` and `<decision_id>` matches §2. A path whose date differs from the `timestamp` date is invalid (`POL-VR-22`). A promotion without a durable record blocks.
3. **Write-once.** An existing path is never modified or deleted. A write to an existing path with different bytes is an audit conflict (`POL-E-AUDIT-CONFLICT`) and blocks the promotion; a write with identical bytes is an idempotent replay and is accepted. A stored record whose recomputed `record_content_hash` differs from the recorded value is invalid.
4. **Correction.** A correction is a new decision record with a new `decision_id` and `supersedes_decision_id` naming the superseded record; the superseded record stays in the store unchanged; an index entry is appended for the correction. A `supersedes_decision_id` that does not resolve to an existing record is invalid (`POL-VR-21`).
5. **Index.** `decisions/index.jsonl` is append-only newline-delimited canonical JSON; one `themis.promotion_decision_index_entry.v1` record per line per written decision record, in the order the records were written, never rewritten or truncated. Each entry: `{record_kind, schema_version, canonicalization_version, decision_id, audit_path, record_content_hash, timestamp, decision, assurance_profile, supersedes_decision_id}`. An entry whose `decision_id` already appears in the index, whose `record_content_hash` does not equal the stored record's recomputed hash, or whose `audit_path` does not follow the naming rule is invalid (`POL-VR-21`). The index is the lookup surface only; the record file is the content.
6. **Reference by hash.** The assurance package references a decision record by hash (§17.1); the referenced hash equals the stored record's `record_content_hash`.
7. **Retention.** A decision record and its index entry stay durable; invalidation propagates transitively through the evidence dependency graph and a revoked decision is recorded as a correction that names the revoked `decision_id`, never by deleting or rewriting the record.

## 11. Truth table and negative conditions

### 11.1 Truth table (14 cases; every default block condition and one allow)

The truth table below is the normative expected outcome set for a policy-engine contract test over the default V1 rule set. Each block case differs from the allow baseline (`T01`) in one condition. `blocking` names the rule that MUST appear in `blocking[]`; other rules may also block.

| Case | Profile | Input condition (difference from `T01`) | Expected decision | Expected blocking rule_id |
|---|---|---|---|---|
| `T01` | development | Allow baseline: every mandatory domain has an established claim; statuses in accepted sets; tests pass with zero failures; freshness `fresh`; revision triple and package hash hold; policy and decision signatures meet thresholds; provenance at `L1`; no runtime change; no capability grants; no advisories; no translator record | `allow` | none |
| `T02` | development | One mandatory claim has declared status `rejected` | `block` | `POL-REJECTED-BLOCKS` |
| `T03` | development | One mandatory claim has declared status `unknown` | `block` | `POL-UNKNOWN-BLOCKS` |
| `T04` | development | A claim with `required_status: proven_static` has status `checked_static` and the policy does not approve `checked_static` under `POL-PROVEN-STATIC` | `block` | `POL-PROVEN-STATIC` |
| `T05` | development | A `runtime_check` evidence record has a mandatory check with `present_in_final_artifact: false` | `block` | `POL-RUNTIME-CHECK` |
| `T06` | development | A referenced `test` evidence record has `failure_count: 1` | `block` | `POL-TESTS-PASS` |
| `T07` | development | A mandatory claim cites an assumption whose `acceptance_state` is `pending` | `block` | `POL-ASSUMPTIONS-ACCEPTED` |
| `T08` | development | Package `freshness_state` is `stale` | `block` | `POL-STALE-BLOCK` |
| `T09` | development | The policy record carries zero `policy`-role signatures (threshold `1`) | `block` | `POL-UNSIGNED-BLOCK` |
| `T10` | staging | A gated `verifier_rules` mutation record has `mutation_score` below the declared threshold | `block` | `POL-MUTATION` |
| `T11` | development | A `critical` advisory of the declared `vulnerability_source` is not in the policy `exclusions` | `block` | `POL-KNOWN-VULN-EXCLUSIONS` |
| `T12` | production | `runtime_change: true` and the deployment's rollback observation is missing or has `result: failed` on a `reversible` migration | `block` | `POL-ROLLBACK-READINESS` |
| `T13` | staging | `provenance_declaration.declared_level` is `L1` while the policy requires `L2` | `block` | `POL-PROVENANCE` |
| `T14` | development | One declared domain (for example `dep`) has no coverage entry or no established claim | `block` | `POL-MANDATORY-DOMAIN` |

Additional block conditions with the same status (each is a required contract-test case; listed outside the numbered table because they mirror a row above under a different rule ID):

| Case | Profile | Input condition | Expected decision | Expected blocking rule_id |
|---|---|---|---|---|
| `T15` | development | A mandatory claim depends on a claim whose effective status is `unknown` | `block` | `POL-DEPENDENCY-STATUS` |
| `T16` | development | `capability_grants` carries a grant that the policy `required_grants` does not declare | `block` | `POL-CAPABILITY-GRANT` |
| `T17` | development | One mandatory claim has a `target_profile` different from the evaluation input | `block` | `POL-TARGET-COMPATIBILITY` |
| `T18` | development | The evaluation input contains a `themis.translation_report.v1` record cited as evidence | `block` | `POL-TRANSLATOR-NOT-EVIDENCE` |
| `T19` | development | `evidence_package` member is absent from the evaluation input | `block` | `POL-INPUT-MISSING` |
| `T20` | development | A policy rule carries an added `requirement: mutation_score` with no `mutation_thresholds` member; the rule cannot be evaluated | `block` | `POL-RULE-UNEVALUABLE` and the added rule's `rule_id` |
| `T21` | production | Policy `assurance_profile` is `default` | `block` | `POL-E-PROFILE` |
| `T22` | production | Package `tcb_manifest_ref.manifest_hash` differs from the TCB manifest `manifest_hash` | `block` | `POL-TCB-MANIFEST` |
| `T23` | production | `independent_reviewer.reviewer_ref` equals `author_ref` (self-review) | `block` | `POL-INDEPENDENT-REVIEWER` |
| `T24` | staging | No `proof` evidence record covers obligation `VR-CAP` for the independent verifier | `block` | `POL-INDEPENDENT-VERIFIER` |

### 11.2 Negative conditions (rejected, not evaluated)

| Probe | Condition | Expected rejection | Code |
|---|---|---|---|
| `N01` | Production policy sets `POL-PROVENANCE` to `L1` | Policy rejected before evaluation | `POL-E-WEAKEN` |
| `N02` | Production policy sets `allow_declared_gap: false` on `POL-PROVENANCE` | Policy rejected | `POL-E-WEAKEN` |
| `N03` | Policy sets `freshness_states_allowed: ["fresh","stale"]` | Policy rejected | `POL-E-WEAKEN` |
| `N04` | Staging policy has `mutation_thresholds: {}` | Policy rejected | `POL-E-WEAKEN` |
| `N05` | Staging policy declares an `application_code` mutation threshold equal to the `verifier_rules` threshold | Policy rejected | `POL-E-WEAKEN` |
| `N06` | Policy sets `failure_count_max: 1` | Policy rejected | `POL-E-WEAKEN` |
| `N07` | Policy sets `on_forbidden_present: "ignore"` | Policy rejected | `POL-E-WEAKEN` |
| `N08` | Policy drops domain `dep` from `POL-MANDATORY-DOMAIN` | Policy rejected | `POL-E-WEAKEN` |
| `N09` | Policy reuses default `rule_id` `POL-REJECTED-BLOCKS` with `requirement: freshness` | Policy rejected | `POL-E-RULE-ID` |
| `N10` | Policy adds a rule without `rationale` | Policy rejected | `POL-E-RULE-ID` |
| `N11` | Policy `rationale` names `DO-178C` or claims `SIL 3` compliance | Policy rejected | `POL-E-LEVEL-NAME` |
| `N12` | Policy has `assurance_profile: "default"` | Schema-invalid, policy rejected | `POL-E-PROFILE` |
| `N13` | Policy has an unknown top-level field or an unknown parameter member | Schema-invalid (`POL-E-FIELD`) | `POL-E-FIELD` |
| `N14` | Policy `policy` and `decision_record` roles share a `key_id`, or `root.offline` is false | Policy rejected | `POL-E-SIGNATURE` |
| `N15` | Evaluation input embeds a `themis.translation_report.v1` record as evidence | Evaluation blocked; record rejected, not ignored | `POL-TRANSLATOR-NOT-EVIDENCE` |
| `N16` | Decision record states `decision: allow` while a mandatory rule is `violated` or `unknown` | Decision record invalid | `POL-VR-17` |
| `N17` | Decision record `rules_evaluated` cites a `rule_id` absent from the policy's `rules` | Decision record invalid | `POL-VR-19` |
| `N18` | Decision record `signatures` carry a `decision_record`-role entry whose `signed_input_digest` differs from the recomputed `record_content_hash` | Signature rejected | `POL-UNSIGNED-BLOCK` (`digest_mismatch`) |
| `N19` | Decision record is written to an existing audit path with different bytes | Audit conflict; promotion blocked | `POL-E-AUDIT-CONFLICT` |
| `N20` | Decision record carries an unknown field | Schema-invalid, record rejected | `POL-VR-01` |
| `N21` | Staging policy gated class threshold carries `threshold_reference: "e14-campaign-pending-uncalibrated"` | Policy rejected | `POL-E-WEAKEN` |
| `N22` | Staging policy declares a gated class threshold at or below the application-code baseline 1/2, or below the calibrated value of D-15 revision 1 | Policy rejected | `POL-E-WEAKEN` |

## 12. Examples

The schema-valid example records are the files under [`spec/policy/fixtures/`](fixtures/):

| File | Record kind | Content |
|---|---|---|
| [`fixtures/policy.development.json`](fixtures/policy.development.json) | `themis.promotion_policy.v1` | Default V1 development policy: all 22 default rule IDs with their default parameters for `development`, `required_provenance_level: L1`, no mutation thresholds, `signature_policy` with policy and decision-record role keys recorded as assumption records, policy-role signatures over `policy_record_hash`. |
| [`fixtures/policy.staging.json`](fixtures/policy.staging.json) | `themis.promotion_policy.v1` | Default V1 staging policy: declared `mutation_thresholds` for the three V1 gated classes calibrated by D-15 revision 1 (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100, `threshold_reference` `dr-asr-d15-rev1-e14-v1`, see §15.2), `POL-INDEPENDENT-VERIFIER` required, `required_provenance_level: L2`. |
| [`fixtures/policy.production.json`](fixtures/policy.production.json) | `themis.promotion_policy.v1` | Default V1 production policy: the same calibrated `mutation_thresholds` of D-15 revision 1, `required_provenance_level: L3` with declared-gap acceptance, `POL-ASSUMPTIONS-ACCEPTED` with `require_all_in_scope_accepted: true`, `POL-TCB-MANIFEST` and `POL-INDEPENDENT-REVIEWER` required, `POL-ROLLBACK-READINESS` `required`, `signature_policy` keys recorded as TCB entries. |
| [`fixtures/evaluation-input.development.json`](fixtures/evaluation-input.development.json) | `themis.policy_evaluation_input.v1` | Development evaluation input with an embedded schema-valid `themis.evidence_package.v1` (fourteen domains, established claims, passing tests, fresh package), `tcb_manifest: null`, `runtime_evidence: null`, no advisories, no grants, `runtime_change: false`, `provenance_declaration` at `L1`. |
| [`fixtures/evaluation-input.development.block.json`](fixtures/evaluation-input.development.block.json) | `themis.policy_evaluation_input.v1` | Development evaluation input with a translator report record in `presented_records` and a stale package: the block example of `T18` and `T08`. |
| [`fixtures/decision-record.allow.json`](fixtures/decision-record.allow.json) | `themis.promotion_decision_record.v1` | Allowed decision over the development input: every rule `satisfied` or permitted `not_applicable`, `blocking: []`, signed by the decision-record role. |
| [`fixtures/decision-record.block.json`](fixtures/decision-record.block.json) | `themis.promotion_decision_record.v1` | Blocked decision over the development block input: `blocking[]` cites `POL-TRANSLATOR-NOT-EVIDENCE` and `POL-STALE-BLOCK` with reasons and input references. |
| [`fixtures/index-entry.json`](fixtures/index-entry.json) | `themis.promotion_decision_index_entry.v1` | One audit index entry for the allowed decision record, with the audit path `decisions/2026-12-31/<decision_id>.json`. |

`spec/policy/check-policy.py` validates the schema, validates every fixture, recomputes `policy_record_hash`, `record_content_hash` and each `signed_input_digest`, checks the reason and outcome conventions and runs the weakening and schema negative probes of §11.2 over the policy floor table.

## 13. Validation rules and conformance IDs

### 13.1 Validation rules

| Rule | Statement |
|---|---|
| `POL-VR-01` | Every record carries `record_kind` const, `schema_version: "1.0"` and `canonicalization_version: "jcs-rfc8785-1"`; an unknown field in a policy, decision or input record is rejected (`POL-E-FIELD`). |
| `POL-VR-02` | An unsupported `schema_version` or `canonicalization_version` is rejected (`POL-E-VERSION`). |
| `POL-VR-03` | `policy_record_hash` equals the digest recomputed per §4.4 (`POL-E-HASH`). |
| `POL-VR-04` | `record_content_hash` equals the digest recomputed per §9.2. |
| `POL-VR-05` | Every hash is a digest record; a bare digest is rejected; `hash_algorithm` in `{sha-256, blake3}`; `digest` is 64 lowercase hex characters. |
| `POL-VR-06` | Signature entries are role-bound; a signed input digest equals the recomputed content hash; role key sets are disjoint; the root is offline; a key record resolves through `key_record_ref` (`POL-E-SIGNATURE`, `POL-UNSIGNED-BLOCK`). |
| `POL-VR-07` | `assurance_profile` is one of the three graded profiles; `default` and any other name is rejected; `target_profile` is in `supported_target_profiles` (`POL-E-PROFILE`). |
| `POL-VR-08` | `requirement` is in the closed 17-value enum; `subject` is in the closed 20-value enum; `rule_id` is unique and matches the pattern; a default `rule_id` keeps its default `requirement`, `subject` and `min_status`; an added rule carries a non-empty `rationale` (`POL-E-REQUIREMENT`, `POL-E-RULE-ID`). |
| `POL-VR-09` | Every default rule mandatory for the profile (§5.1 last column) is present in `rules`; a missing one is a weakening (`POL-E-WEAKEN`). |
| `POL-VR-10` | No parameter is weaker than the floor table of §5.4 (`POL-E-WEAKEN`). |
| `POL-VR-11` | No policy string names or claims compliance with a DO-178C, IEC 61508 or ISO 26262 level (`POL-E-LEVEL-NAME`). |
| `POL-VR-12` | Staging and production declare a `mutation_thresholds` entry per gated V1 class with a non-empty `threshold_reference` that is not the retired placeholder `e14-campaign-pending-uncalibrated`, a `minimum_score` at or above the calibrated value of D-15 revision 1 and strictly above the application-code baseline 1/2; a V1 policy does not gate `application_code` or require whole-codebase mutation (D-15). |
| `POL-VR-13` | Any declared `application_code` threshold is strictly lower than each of the three gated class thresholds (D-15). |
| `POL-VR-14` | `POL-MANDATORY-DOMAIN` `domains` equals the fourteen domain codes; no domain code outside the closed set appears anywhere. |
| `POL-VR-15` | Required evaluation input members are present and non-null (`POL-INPUT-MISSING`); the embedded `evidence_package`, `tcb_manifest`, `runtime_evidence` and `deployment_record` validate against their owning schemas. |
| `POL-VR-16` | No record of a translator record kind appears in the evaluation input except in a decision record `explanation_reference`; no claim or evidence producer is a translator; a translator report presented as evidence is rejected (`POL-TRANSLATOR-NOT-EVIDENCE`, D-08 `PDS-14`). |
| `POL-VR-17` | `decision: allow` iff policy validation produced no error and every rule outcome is `satisfied` or permitted `not_applicable`; any `violated` or `unknown` outcome yields `block`; `blocking[]` is empty iff `decision` is `allow` and lists every violated/unknown rule and every `POL-E-*` code with reason and input references. |
| `POL-VR-18` | `not_applicable` carries a reason from the closed enum of §5.3 permitted for that `rule_id`; any other attempt yields `unknown` and blocks. |
| `POL-VR-19` | `rules_evaluated` has exactly one entry per rule of `policy_record.rules` and no entry for a `rule_id` absent from the policy; every entry has a non-empty `inputs` array. |
| `POL-VR-20` | `claims_considered` has exactly one entry per claim of the package, sorted by `claim_id`, with declared status, effective status and the blocking rule ids. |
| `POL-VR-21` | The audit store is write-once; a correction names an existing `supersedes_decision_id`; the index entry matches the stored record's recomputed hash; an existing `decision_id` in the index is rejected. |
| `POL-VR-22` | The record path is `decisions/<YYYY-MM-DD>/<decision_id>.json` with the date equal to the UTC date of `timestamp`; `decision_id` matches §2. |
| `POL-VR-23` | `policy_id`, `policy_version` and `policy_record_hash` of the decision record equal the evaluated policy record. |
| `POL-VR-24` | `assurance_package_hash` equals the package `package_hash`; `input_record_hash` equals the JCS digest of the evaluation input with `created_at` removed; `artifacts[]` carries the revision triple and the evaluated build artifact hash. |

### 13.2 Conformance IDs

The conformance IDs of D-07 (record [DR-ASR-D07](../../docs/decisions/DR-ASR-D07.md)) and D-08 (record [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md)) map onto this artifact as follows. The policy engine (crate `themis-policy`) is the implementation that runs the fixtures; this artifact supplies the records and the normative rule statements.

| Conformance ID | Statement (from D-07 or D-08) | Where this artifact fixes it |
|---|---|---|
| `POL-01` | Profile name recognition: three accepted; `default` and unknown rejected | §4.3, `POL-VR-07`, `N12` |
| `POL-02` | Development minimal rule set | §5.1, §5.3, `fixtures/policy.development.json` |
| `POL-03` | Staging requires independent verifier evidence | `POL-INDEPENDENT-VERIFIER` §5.1, §5.2, `T24` |
| `POL-04` | Staging requires a declared mutation threshold; absent blocks | `POL-MUTATION` §5.2, §5.4, `N04`, `T10` |
| `POL-05` | Staging requires signed L2 provenance | `POL-PROVENANCE` §5.1, §5.4, `T13` |
| `POL-06` | Production requires every assumption accepted (unaccepted or expired blocks) | `POL-ASSUMPTIONS-ACCEPTED` `require_all_in_scope_accepted` §5.1, §5.2, `T07` |
| `POL-07` | Production requires the TCB manifest hash bound into the assurance package and every non-base entry validated or accepted | `POL-TCB-MANIFEST` §5.1, §5.2, `T22` |
| `POL-08` | Production provenance below the declared level is a listed gap with reviewer acceptance | `POL-PROVENANCE` §5.2 (declared gap), §5.4 |
| `POL-09` | Production requires one human reviewer distinct from the author (same author blocks) | `POL-INDEPENDENT-REVIEWER` §5.1, §5.2, `T23` |
| `POL-10` | Production independence cap: no third-party assessor required | §5.1 `POL-INDEPENDENT-REVIEWER` clause; no rule requires a third-party assessor |
| `POL-11` | A policy using DO-178C, IEC 61508 or ISO 26262 level names or claiming compliance is rejected | `POL-E-LEVEL-NAME` §6, `N11` |
| `POL-12` | A policy cannot waive or weaken a blocking default rule | §5.4, `POL-E-WEAKEN`, `N01` to `N08` |
| `POL-13` | Unknown rule id or absent mandatory input fails closed | `POL-RULE-UNEVALUABLE`, `POL-INPUT-MISSING`, §8.2, `T19`, `T20` |
| `PDS-01` | Schema family validation and unknown-field rejection | `POL-VR-01`, `POL-VR-02`, `N13`, `N20` |
| `PDS-02` | Canonicalization round trip and hash stability | §4.4, §9.2, `POL-VR-03`, `POL-VR-04`, check tool recomputation |
| `PDS-03` | Duplicate-key and non-I-JSON rejection | §1 item 1, `POL-VR-01` |
| `PDS-04` | Hash and signing input excludes `signatures` | §4.4, §9.2, `POL-VR-03`, `POL-VR-04` |
| `PDS-05` | Policy required fields | §4.1, §4.2 |
| `PDS-06` | Decision record required fields | §9.1 |
| `PDS-07` | Per-rule outcome enum and `not_applicable` rule id | §9.3, §5.3, `POL-VR-18` |
| `PDS-08` | Allow only when every mandatory rule is satisfied | §8.1, `POL-VR-17`, `N16` |
| `PDS-09` | Unknown rule or unevaluable rule fails closed | `POL-RULE-UNEVALUABLE`, `T20` |
| `PDS-10` | Append-only audit keyed by `decision_id` and correction record | §10, `POL-VR-21`, `N19` |
| `PDS-11` | Role-separated threshold signature verification | §4.5, `POL-VR-06` |
| `PDS-12` | Offline root rotation | §4.5 (`root.offline`, key ids), `POL-E-SIGNATURE` |
| `PDS-13` | Unsigned or under-threshold record blocks | `POL-UNSIGNED-BLOCK`, `T09`, `N18` |
| `PDS-14` | Policy engine rejects translator output as evidence or authorization | §7.2, `POL-TRANSLATOR-NOT-EVIDENCE`, `POL-VR-16`, `T18`, `N15` |

## 14. Mapping and recorded design decisions

### 14.1 Field mapping

The field mapping from the work item sketch to owning-specification names is §1.1. The schema uses the owning field names; a consumer never sees the sketch names in a record.

### 14.2 Design decisions recorded in this artifact

These decisions are recorded here so a later reader does not take them for an unowned invention. Each is consistent with the owning specifications and changes none of them.

1. **Record kinds.** The four record kinds of §3 are named `themis.promotion_policy.v1`, `themis.policy_evaluation_input.v1`, `themis.promotion_decision_record.v1` and `themis.promotion_decision_index_entry.v1`. The evaluation input and the index entry are additive record kinds of this companion artifact; the policy record and the decision record are the two members of the schema family of D-08.
2. **Policy content lives in rule parameters.** The §17.1 required policy content is carried once, by the rule parameters of the default rule set plus top-level policy identity and signature fields, never duplicated under a second name (§4.1 mapping table).
3. **Seventeen-value requirement enum.** The eleven sketch requirement values, `status_prohibition` for the two §17 default prohibition bullets, and `provenance_level`, `tcb_manifest`, `independent_reviewer`, `evidence_source` and `rule_evaluability` cover every §17 default bullet, §17 mandatory requirement bullet and §17.1 required policy member in one closed enum.
4. **Outcome enum is the owning enum.** The sketch `blocked` maps to the owning `violated` (established violation) and `unknown` (unevaluable); `not_applicable` carries a reason from the closed §5.3 enum.
5. **Schema holds the structure; the floor table holds the weakening contract.** Permissive parameter values are structurally valid enum members so a weakening fixture is rejected with `POL-E-WEAKEN` rather than a generic schema error (§4.2.1).
6. **Default rule set is closed at 22 rule IDs** covering the §17 default V1 bullets, the §17 mandatory requirement bullets and the §17.2 per-profile rows; a profile policy must include every default rule mandatory for it.
7. **Reason closed enum and per-rule permitted reasons.** `not_applicable` is permitted only for a closed reason set and only where §5.3 permits it for that rule, so `not_applicable` cannot become a silent bypass.
8. **Recognized target profiles are policy-declared.** The owning specifications leave `target_profile` an opaque string; a policy declares `supported_target_profiles` and a target outside it evaluates to `violated` (`unrecognized_target_profile`).
9. **Provenance ladder L1 < L2 < L3 is read from the package `provenance` block plus the input `provenance_declaration`.** L1 is a recorded provenance and not authenticity evidence; the L3 declared-gap path is the §17.2 production rule and requires the independent reviewer acceptance.
10. **Capability grants, dependency advisories, provenance declaration, independent reviewer record and evaluated artifact hash are carried by the evaluation input bundle.** The evidence package does not carry these evaluation-side records; the input bundle is the closed place they live and is itself hashed by `input_record_hash` for replay.
11. **Signature entries add `signed_by` and `signed_input_digest`.** D-08 names role, key id, algorithm and the signature over canonical bytes; this artifact adds the signer identity and the digest of the signed canonical bytes so an evaluation can check digest binding without cryptographic key infrastructure (§15.2 limitation).
12. **Audit store layout is fixed under D-08/§17.1 and not under D-18.** The path convention `decisions/<YYYY-MM-DD>/<decision_id>.json` plus the append-only `decisions/index.jsonl` implements the D-08 append-only store keyed by `decision_id`. D-18 governs the `docs/decisions/` Markdown registry and is untouched.
13. **`POL-TRANSLATOR-NOT-EVIDENCE` is a rule of the default set.** A translator report presented as evidence is a `violated` outcome with the offending path cited, not a silent drop.
14. **`POL-UNSIGNED-BLOCK` covers both the policy record and the decision record.** An unsigned or under-threshold policy record is rejected; an unsigned or under-threshold decision record blocks; the decision record carries its own `record_content_hash` and signature entries over it.
15. **Calibrated mutation thresholds are the floor of the V1 gated classes.** D-15 revision 3 (record [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) Annex B; E14 V1 mutation campaign report [docs/design/mutation-campaign-report.json](../../docs/design/mutation-campaign-report.json) at measured revision `a46ea4c0f6ad4a18e07e9bb798ae4c73982f1461`, tracked report file SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`) records the full-rule-coverage campaign after the mutation closure (129 mutants generated, 129 killed, 0 survived, 0 equivalent; `verifier_rules` 57/57, `tctl_validator_rules` 42/42, `claim_mapping_rules` 30/30; 125 of 125 declared rules fully killed) and the DECIDED V1 scope decision that application code is out of scope and not gated. The calibrated thresholds are unchanged (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100; `threshold_reference` `dr-asr-d15-rev1-e14-v1`), and each remains at or below the new measured campaign score and its two-decimal floor, so no policy fixture or threshold changes. This artifact validates a staging or production gated class threshold against that calibrated value and against the application-code baseline 1/2, and retires the `e14-campaign-pending-uncalibrated` placeholder reference; the strictly-higher-than-application-code relation still applies to any application-code threshold a policy declares. The calibrated values are a floor on the declared threshold, so a policy may declare a stricter value and a lower one is rejected with `POL-E-WEAKEN`.

## 15. Compatibility, limitations and revision history

### 15.1 Version fields and bump rules

| Field | Value at this publication |
|---|---|
| Document version | `0.0.6` |
| Record schema version | `1.0` (all four record kinds) |
| Canonicalization version | `jcs-rfc8785-1` |

Adding a record kind, a rule parameter member, a requirement value, a subject value, a `not_applicable` reason or a default rule ID is a schema change that bumps `schema_version` (MINOR for an additive compatible change). Adding a new default `rule_id` keeps existing IDs and their definitions unchanged and is an additive schema change. Changing the meaning of an existing `rule_id`, its floor or a default parameter is a schema MINOR change and requires a policy record version bump. Reusing a retired `rule_id` is never allowed. The release-set version follows [THEMIS-VERSION-001](../compatibility/versioning-policy.md).

### 15.2 Declared limitations of this publication

- **No cryptographic key infrastructure in V1.** This publication ships no verification keys and no signing tool. The schema and the rules validate the signature entries structurally: presence, role, key id in the trusted key set of the role, threshold count, the signed input digest over the canonical bytes, the offline root flag and the key record reference. Cryptographic verification of the `signature` value, and key generation, rotation and offline root custody, are recorded as pending infrastructure; `signature` values in the fixtures are placeholders. A consumer that has verification keys verifies the `signature` value over the same canonical input; a consumer without them treats the record as structurally signed and records the limitation.
- **Mutation thresholds are calibrated from the E14 campaign.** The values of the per-class mutation thresholds are calibrated by the E14 V1 mutation campaign of D-15 revision 1 and re-recorded unchanged in revision 3 (record [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) Annex B; report [docs/design/mutation-campaign-report.json](../../docs/design/mutation-campaign-report.json) at measured revision `a46ea4c0f6ad4a18e07e9bb798ae4c73982f1461`, tracked report file SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`): `verifier_rules` 21/25 (0.84), `tctl_validator_rules` 19/25 (0.76) and `claim_mapping_rules` 59/100 (0.59), each strictly above the application-code baseline 1/2 (0.50), with `threshold_reference` `dr-asr-d15-rev1-e14-v1`. The staging and production example policies carry these calibrated values and their recomputed `policy_record_hash` and policy signature digest. A threshold below the calibrated value, at or below the baseline, or carrying the retired placeholder reference `e14-campaign-pending-uncalibrated` is rejected with `POL-E-WEAKEN`; recalibration after a corpus, target-class or operator-set change is a new revision of D-15. The expanded campaign at the 0.6.0 candidate (re-anchored from the 0.5.0 candidate closure on 2 January 2027) measured 129 mutants (129 killed, 0 survived, 0 equivalent; scores `verifier_rules` 57/57, `tctl_validator_rules` 42/42 and `claim_mapping_rules` 30/30) with all 125 of 125 declared rules fully killed after the 11 survivors of the 0.2.1 run were closed by strengthened tests (the per-mutant review of `mut_ver_02` found an observable difference through the public `evaluate` boundary, so it is killed rather than excluded); the result is `tested` evidence only and application-code mutation is DECIDED out of scope for V1. The clean re-run at revision `a46ea4c0f6ad4a18e07e9bb798ae4c73982f1461` records class durations 156538 / 92894 / 61758 ms (total 311207 ms) and report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`; calibrated thresholds are unchanged.
- **No policy engine in this publication.** The evaluator is the `themis-policy` crate, which is a separate work item. This artifact publishes the records, the rule semantics, the truth table and the check tool; the truth-table cases of §11.1 are normative expectations for the crate's contract tests, not executed here beyond the structural validation and the weakening probes of the check tool.
- **Target profile is opaque.** No owning specification fixes a global closed enum of target profiles; the recognized set is the policy-declared `supported_target_profiles`.
- **`capability_grants`, `dependency_advisories`, `provenance_declaration`, `independent_reviewer` and `evaluated_artifact_hash` are supplied in the evaluation input.** Their producers are outside this artifact; an absent required member fails closed through `POL-INPUT-MISSING` or the rule that reads it.
- **Assumption records in the package are the acceptance source.** An assumption not accepted by the profile promotion policy is treated as `unknown` for a mandatory obligation (§12, §17); the evaluation reads `acceptance_state` and the policy `accepted_assumption_ids` and does not re-derive an acceptance from prose.

### 15.3 Out of scope for artifact version 0.0.6

- The `themis-policy` implementation, its CLI and its test suite.
- Signing keys, key rotation and the offline root custody procedure.
- The explanation projection text of the translator (THEMIS-REPORT-001 owns the translator report record).
- The `docs/decisions/` Markdown registry (D-18) and the design decision records.
- Any change to `spec/assurance/`, `spec/evidence/`, `spec/translation/`, `spec/runtime/`, `spec/preservation/` or `docs/plan/`.

### 15.4 Revision history

| Date | Version | Change | Document ID |
|---|---|---|---|
| 31 December 2026 | 0.0.1 | Initial publication of THEMIS-POLICY-001 under `spec/policy/` for WP-18 and Stage E: the policy record `themis.promotion_policy.v1` (profile enum of the three graded profiles, closed requirement enum of seventeen values, closed subject enum of twenty values, closed parameter shapes, signature policy and signature entries, `policy_record_hash`); the default V1 rule set closed at 22 rule IDs with per-rule semantics, per-profile applicability and permitted `not_applicable` reasons, the default floor table and weakening rejection; policy composition with added rules; the evaluation input `themis.policy_evaluation_input.v1` with translator report rejection; fail-closed evaluation semantics, the outcome enum of D-08 and the decision rule; the decision record `themis.promotion_decision_record.v1` with content hash, signatures, per-rule outcomes and blocking entries; the append-only audit store layout `decisions/<YYYY-MM-DD>/<decision_id>.json` plus `decisions/index.jsonl` and its entry record kind; the truth table `T01` to `T24` and negative conditions `N01` to `N20`; validation rules `POL-VR-01` to `POL-VR-24`; conformance ID mapping for `POL-01` to `POL-13` and `PDS-01` to `PDS-14`; the JSON Schema `spec/policy/themis-promotion-policy.schema.json`, the fixtures under `spec/policy/fixtures/` and the check tool `spec/policy/check-policy.py`. | THEMIS-POLICY-001 |
| 1 January 2027 | 0.0.2 | Calibrated mutation thresholds of D-15 revision 1 (record [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) Annex A, E14 V1 mutation campaign report [docs/design/mutation-campaign-report.json](../../docs/design/mutation-campaign-report.json) at measured revision `717f642e07ff569a8488a44023dbc24589833b03`): the staging and production fixtures carry the calibrated `mutation_thresholds` (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100, `threshold_reference` `dr-asr-d15-rev1-e14-v1`) with recomputed `policy_record_hash` and signature digest, and the retired placeholder `e14-campaign-pending-uncalibrated` is removed. The `POL-MUTATION` floor (`§5.4`), default table (`§5.1`), `POL-VR-12`, negative conditions `N21` and `N22`, §14.2 decision 15, §15.2 limitation, §15.3 out-of-scope list and §12 example rows are updated; `spec/policy/check-policy.py` validates each gated class threshold against the calibrated value and the application-code baseline 1/2, rejects the pending placeholder reference and adds probes N30 to N33 (34/34 probes pass). No record kind, field, schema version, rule ID or decision value changed. | THEMIS-POLICY-001 |
| 1 January 2027 | 0.0.3 | PATCH: the current normative narrative of §14.2 now cites the regenerated E14 V1 mutation campaign report [docs/design/mutation-campaign-report.json](../../docs/design/mutation-campaign-report.json) at measured revision `518dfb3f03c5991202f256fb92f87bec91e0ecb2`, tracked report file SHA-256 `9bdc222ce8b54c2c25e2abaf417e2631c7742aa48dff3cc14340438291010376` and class durations 17215 / 62926 / 80009 ms, matching the tracked report and record [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 2. The campaign counts (52 mutants generated, 37 killed, 15 survived, 0 equivalent; scores 11/13, 13/17 and 13/22) and the calibrated thresholds (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100, `threshold_reference` `dr-asr-d15-rev1-e14-v1`) are unchanged. The 0.0.2 row is kept as history; the header, §15.1 version fields and §15.3 out-of-scope heading renumbered to 0.0.3. No record kind, field, schema version, rule ID, threshold or decision value changed. | THEMIS-POLICY-001 |
| 1 January 2027 | 0.0.4 | PATCH (text-only): the current normative narrative of §14.2 and the §15.2 calibration limitation now cite the full-rule-coverage E14 V1 mutation campaign report [docs/design/mutation-campaign-report.json](../../docs/design/mutation-campaign-report.json) at measured revision `7ac434ef96fc57efb2920028337148b14240d93c`, tracked report file SHA-256 `70c866f2e16e0ceda42041ec5061c9669a9dfc80d4cffc249c210fdcc9394e18`, matching [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3. The campaign counts are 129 mutants generated, 118 killed, 11 survived and 0 equivalent; scores verifier 56/57, TCTL 37/42 and claim mapping 25/30; 125 of 125 declared rules covered; total duration 353531 ms. The calibrated thresholds (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100; `threshold_reference` `dr-asr-d15-rev1-e14-v1`), the operator set, the equivalent-mutant policy, the truth table, the schema and every policy fixture are unchanged; application-code mutation is DECIDED out of scope for V1 and not gated. The 0.0.3 row is kept as history; the header, §15.1 version fields and §15.3 out-of-scope heading record 0.0.4. | THEMIS-POLICY-001 |
| 1 January 2027 | 0.0.5 | PATCH (text-only): the current normative narrative of §14.2 and the §15.2 calibration limitation now cite the re-anchored E14 V1 campaign report [docs/design/mutation-campaign-report.json](../../docs/design/mutation-campaign-report.json) at measured revision `0d3607c18b039f87ef2b8a4d84ca7724d81aae48`, tracked report file SHA-256 `be2351709846cb0a31216b0fc8291d7ff61c3110bd75316116dee54fb3cf580d`, after the verifier pass-3 re-run (class durations 125484 / 118780 / 91212 ms; total 335508 ms), matching [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3. Campaign counts 129 generated, 118 killed, 11 survived and 0 equivalent; scores verifier 56/57, TCTL 37/42 and claim mapping 25/30; 125 of 125 declared rules covered. Counts, survivors, scores and calibrated thresholds are unchanged; the operator set, equivalent-mutant policy, truth table, schema and every policy fixture are unchanged. The 0.0.4 row is kept as history; the header, §15.1 version fields and §15.3 out-of-scope heading record 0.0.5. | THEMIS-POLICY-001 |
| 2 January 2027 | 0.0.6 | PATCH (text-only): release-set alignment to the 0.6.0 candidate and the E14 mutation re-anchor. The current normative narrative of §14.2 and the §15.2 calibration limitation cite the E14 campaign report at measured revision `a46ea4c0f6ad4a18e07e9bb798ae4c73982f1461` and report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a` (129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules fully killed; durations 156538 / 92894 / 61758 ms, total 311207 ms) in [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3, re-anchoring the 0.3.0 closure pins without changing counts, thresholds (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100; `threshold_reference` `dr-asr-d15-rev1-e14-v1`), operator set, equivalent-mutant policy, truth table, schema or every policy fixture. The header and release-set line record 0.0.6 and the 0.6.0 candidate; the 0.0.5 row is kept as history. | THEMIS-POLICY-001 |
