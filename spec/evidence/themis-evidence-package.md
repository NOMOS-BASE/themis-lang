# Themis Evidence Package Companion Artifact, version 0.0.1

## Companion artifact: claim records, evidence records, dependency graph, revision binding, package hash and status rules for the assurance package

**Document ID:** THEMIS-EVIDENCE-001  
**Version:** 0.0.1  
**Status:** Normative companion artifact to THEMIS-ASSURANCE-SPEC-001 §4, §4.1, §4.2, §7, §8, §8.1, §9, §11, §12, §16, §18 and §20; WP-16  
**Date:** 31 December 2026  
**Owner:** Assurance Specification ([THEMIS-ASSURANCE-SPEC-001](../assurance/themis-assurance-spec.md))  
**Decision records:** [DR-ASR-D14](../../docs/decisions/DR-ASR-D14.md) (D-14), [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) (D-15), [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md) (D-06), [DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md) (D-17), [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) (D-01), [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) (D-19)  
**Schema file:** [`spec/evidence/themis-evidence-package.schema.json`](themis-evidence-package.schema.json)  
**Record kinds:** `themis.evidence_package.v1`, `themis.claim.v1`, `themis.evidence_record.v1`, `themis.assumption_record.v1`  
**Seed package:** [`example-evidence-package.json`](example-evidence-package.json)  
**Check tool:** [`spec/evidence/check-evidence.py`](check-evidence.py)

## 0. Authority and scope

This document is the versioned normative companion artifact required by WP-16 of the [build plan](../../docs/plan/build-plan.md) ("Assurance evidence package and claim/evidence schemas"). It publishes the concrete, machine-readable record shapes and the validation rules for the assurance package that [THEMIS-ASSURANCE-SPEC-001 §7](../assurance/themis-assurance-spec.md), §8, §8.1, §9, §11 and §12 require to exist with "machine-readable field names" without fixing a serialization format. The design draft [`docs/design/claim-evidence-schema-draft.md`](../../docs/design/claim-evidence-schema-draft.md) is the input; this artifact supersedes it for the record shapes it defines and is normative where the draft was not.

The owning specifications remain the single normative definition of the eight assurance statuses and their meanings ([THEMIS-ASSURANCE-SPEC-001 §4](../assurance/themis-assurance-spec.md)), the per-status `status_basis` required fields (§4.1), the applicability-rule registry (§4.2, D-14), the claim model (§7), the evidence model (§8), the package manifest (§8.1), the dependency graph (§9), the TCB manifest composition (§11, D-06), the assumption records (§12), the staleness states (§16) and the invalidation triggers (§18). If this artifact and an owning specification differ, the owning specification wins; this artifact does not paraphrase a status meaning and does not extend the eight-status set.

Field-name rule: where the owning specification gives a machine-readable field name (`claim_id`, `claim_kind`, `domain`, `proposition`, `subject_id`, `source_revision`, `tir_hash`, `tir_schema_version`, `target_profile`, `status`, `status_basis`, `evidence_ids`, `assumption_ids`, `runtime_check_ids`, `test_run_ids`, `rule_id`, `registry_version`, `failed_obligation_ids`, `scope`, `exclusions`, `producer_id`, `producer_version`, `created_at`, `validity_conditions`, `invalidation_triggers`, `evidence_id`, `evidence_type`, `producer`, `version`, `input_hashes`, `configuration`, `output`, `output_digest`, `limitations`, `artifact_uri`, `inline_payload`, `package_id`, `package_version`, `package_hash`, `freshness_state`), that field name is used verbatim.

Additive fields fixed by this artifact on top of §7 and §8 are: `subject` (structured subject object next to `subject_id`), `evidence_kind`, `evidence_refs` (digest-bound evidence references), `required_status`, `policy_version`, `assurance_profile`, `owner`, `status_basis.basis_kind`, `mutation` (the D-15 record), `tcb`, `transformation`, `operational`, `coverage`, `tcb_manifest_ref` and `promotion_relevant_configuration`. Each additive field carries a rule in this document; none changes the meaning of a specification field.

Authority boundaries:

- [DR-ASR-D14](../../docs/decisions/DR-ASR-D14.md) owns the applicability-rule registry, the stable `NA-<domain>-<nnn>` IDs, the claim binding of `rule_id` and `registry_version` and the fail-closed mapping to `unknown`.
- [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) owns the mutation record fields, the operator set, the equivalent-mutant policy, the score formula, the `tested`-only rule and the V1 mutation scope.
- [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md) owns the per-profile TCB manifests, the assumption records and the rule that the compiler is never authoritative for its own claims.
- [DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md) owns the proof-carrying split; the proof-object and proof-checker fields stay opaque in this artifact.
- [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) owns the `{canonicalization_version, hash_algorithm, digest}` digest record and the rule that a bare digest is rejected.
- [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) owns the `jcs-rfc8785-1` canonical JSON profile, the I-JSON subset, the closed-world schema rule and the rule that any field addition bumps `schema_version`.
- [`THEMIS-PRES-001`](../preservation/themis-preservation-and-tcb.md) owns the `themis.tcb_manifest.v1` and `themis.assumption_record.v1` shapes; this artifact reuses the same field names for the assumption record and binds a TCB manifest by its manifest ID and manifest hash ([THEMIS-PRES-001 §3.7](../preservation/themis-preservation-and-tcb.md)).
- [`THEMIS-TIR-SCHEMA-001`](../tir/themis-tir-schema.md) §3.3 and §3.4 own the `tir_hash` input formula and its digest record.

## 1. Artifact version, record kinds and encoding

| Item | Value |
|---|---|
| Document ID | `THEMIS-EVIDENCE-001` |
| Artifact version | `0.0.1` |
| Record schema version | `1.0` |
| Canonical JSON profile | `jcs-rfc8785-1` (D-19) |
| TIR schema consumed | `0.0.8` (`tir_schema_version` member; historical publication pin, see the TIR range note below) |
| Assurance statuses | The eight statuses of [THEMIS-ASSURANCE-SPEC-001 §4](../assurance/themis-assurance-spec.md), quoted verbatim in section 4 |
| Applicability registry version | `0.1.0` ([THEMIS-ASSURANCE-SPEC-001 §4.2](../assurance/themis-assurance-spec.md), D-14) |

TIR range note (publication clarification). `0.0.8` is the TIR schema version this artifact and its seed package [`example-evidence-package.json`](example-evidence-package.json) were published against on 31 December 2026. The current published TIR schema artifact is [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) version `0.0.10`, which accepts the window `0.0.7`-`0.0.10`; V1 no-import documents keep emitting `0.0.9` and import-using modules emit `0.0.10`. Evidence records remain bound to the `tir_schema_version` they carry; this artifact does not re-pin old evidence to a newer TIR version. The `tir_schema_version` member is constrained only by the schema's `0.0.x` pattern and by agreement with the package and claim bindings of section 3, not to one fixed TIR version.

The record family carries four record kinds, all UTF-8 ASCII-only JSON, all closed-world except the free-form evidence `output` payload:

| Record kind | Where it lives | Role |
|---|---|---|
| `themis.evidence_package.v1` | The package manifest file (for example `evidence-package.json`) | Package identity, revision, `package_hash`, freshness and the arrays of the three record kinds below |
| `themis.claim.v1` | Entries of the package `claims` array | One assurance claim with its status, `status_basis`, evidence references, assumptions and dependencies |
| `themis.evidence_record.v1` | Entries of the package `evidence` array | One evidence record; `evidence_kind` selects one of seven payload shapes (section 7) |
| `themis.assumption_record.v1` | Entries of the package `assumptions` array | One explicit assumption record ([THEMIS-ASSURANCE-SPEC-001 §12](../assurance/themis-assurance-spec.md)) |

The eight evidence shapes named by the assurance package are carried as seven `evidence` record kinds (`proof`, `test`, `runtime_check`, `mutation`, `tcb`, `transformation`, `operational`) plus the assumption record in `assumptions`, which is the eighth shape and is not duplicated inside `evidence`. A claim with status `assumed` cites assumption records through `assumption_ids` and `status_basis.assumption_ids`.

Every record of the family carries `schema_version: "1.0"` where it is not inside an array; the package manifest carries `schema_version` and `canonicalization_version`; each claim and evidence record carries the `source_revision`, `tir_hash` and `tir_schema_version` binding of section 3; every `themis.assumption_record.v1` carries `schema_version` and `canonicalization_version`.

## 2. Digest record, canonical JSON and identifiers

Every hash in every record of this artifact is the digest record of [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) and [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md):

| Field | Rule |
|---|---|
| `canonicalization_version` | The canonical profile the hashed bytes were produced under. For `tir_hash` it is the TIR `canonical_form_version` (`"0.0.8"` at this publication); for every JSON hash of this artifact (`output_digest`, `package_hash`) it is `jcs-rfc8785-1`. |
| `hash_algorithm` | Closed set `sha-256` (default, FIPS 180-4) or `blake3` (allowed alternative). The algorithm is named in the record. |
| `digest` | 64-character lowercase hexadecimal digest. |

A bare digest string where a digest record is required is rejected (EVP-VR-19). A digest computed under one version tuple never compares equal to a digest under another.

Canonical JSON: every JSON hash of this artifact is computed over the JCS canonical UTF-8 bytes (RFC 8785, D-19): I-JSON input only, duplicate object member names rejected at parse time, deterministic property order, no insignificant whitespace, no trailing newline. The seed package is stored as canonical-sortable JSON with all strings ASCII.

Identifiers: an identifier is an ASCII string matching `^[a-z][a-z0-9_-]{2,63}$` and is opaque; a consumer must not parse semantic meaning from it. Identifiers are unique within their namespace and within a package revision and are never reused for a different record. `claim_id` is stable across package revisions while the proposition and subject are unchanged; a corrected proposition produces a new `claim_id` and a new package revision. TCB manifest IDs keep the `^TCB-MAN-[A-Z0-9][A-Z0-9-]*$` pattern of [`THEMIS-PRES-001 §3.1`](../preservation/themis-preservation-and-tcb.md). Applicability rule IDs keep the `^NA-[a-z]+-[0-9]{3}$` pattern of [THEMIS-ASSURANCE-SPEC-001 §4.2](../assurance/themis-assurance-spec.md).

## 3. Revision binding and staleness

### 3.1 The revision record

The revision record is the triple `(source_revision, tir_hash, tir_schema_version)`:

| Field | Type | Rule |
|---|---|---|
| `source_revision` | string | The shared source-revision identifier of [THEMIS-TIR-SCHEMA-001 §1.1](../tir/themis-tir-schema.md); the same identifier is used by the package manifest and lock record of [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md). |
| `tir_hash` | digest record | The TIR hash of the canonical TIR the claim or package ranges over, as the digest record of [THEMIS-TIR-SCHEMA-001 §3.4](../tir/themis-tir-schema.md); its `canonicalization_version` equals `tir_schema_version` and its `hash_algorithm` names the algorithm. |
| `tir_schema_version` | string | TIR schema version bound to `tir_hash`; `0.0.8` at this publication. |

On the claim record and on the package manifest the triple appears as the three top-level members `source_revision`, `tir_hash` and `tir_schema_version` ([THEMIS-ASSURANCE-SPEC-001 §7, §8.1](../assurance/themis-assurance-spec.md)). On an evidence record the same triple appears in `input_hashes.source_revision` and `input_hashes.tir_hash`.

Rules:

- **One revision per package.** Every claim and every evidence record in a package carries exactly the `source_revision`, `tir_hash` and `tir_schema_version` of the package manifest. A difference makes the package invalid and fails closed (EVP-VR-10).
- **Evidence digest includes the revision.** The evidence binding record is the pair `(evidence_id, output_digest)` carried in a claim's `evidence_refs` entry; the evidence record itself carries the same `output_digest`, the same `input_hashes` triple, the producer identity and version, and `created_at`. `output_digest` is the digest record over the canonical JSON bytes (JCS) of the record's `output` payload under the domain separation prefix `themis-evidence-output-v1:`; a preimage or a substituted payload changes the digest and the reference no longer resolves.
- **TIR hash mismatch fails.** A `tir_hash` field that is not the digest record shape, whose `canonicalization_version` differs from `tir_schema_version`, or whose digest does not match the canonical TIR the package ranges over is a validation failure (`EVP-VR-10`).
- **Source change without revision change is stale.** Evidence is bound to a source revision; when the source changes without a revision change, every claim and evidence record bound to that revision is stale, and a `source_revision` that changes makes every record of the earlier revision stale and in need of recomputation ([THEMIS-ASSURANCE-SPEC-001 §18](../assurance/themis-assurance-spec.md); §20 item 6).
- **Staleness states.** Freshness takes one of the four states of [THEMIS-ASSURANCE-SPEC-001 §16](../assurance/themis-assurance-spec.md): `fresh`, `stale`, `invalidated`, `unverified`, with `last_validated_at` and, where applicable, `invalidated_by_event_id`. The package manifest carries `freshness_state`, `last_validated_at` and `invalidated_by_event_id`; the optional claim `freshness` object carries the same projection. The freshness fields are assurance-engine projections and stay outside the package hash.
- **Invalidation triggers.** Every claim names its triggers in `invalidation_triggers`; the six values of the closed enum are `source_revision_change`, `tir_hash_change`, `verifier_version_change`, `ruleset_change`, `evidence_invalidated` and `assumption_withdrawn`. The list carries all six values at schema version 1.0 because [THEMIS-ASSURANCE-SPEC-001 §18](../assurance/themis-assurance-spec.md) requires at minimum those triggers on every claim; a claim that narrows its triggers does so through `validity_conditions`, never by dropping a trigger.

## 4. Assurance status model and collapse prohibition

The eight assurance statuses are defined solely by [THEMIS-ASSURANCE-SPEC-001 §4](../assurance/themis-assurance-spec.md). The table below is a verbatim quotation of the status table of that section; the owning specification remains the sole authority. No other value is accepted in `status`, `required_status`, `claim_kind` or `status_basis` (EVP-VR-03).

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

Collapse prohibition (`EVP-VR-14`, `EVP-VR-13`):

- **No generic pass state.** A report or package MUST NOT collapse these statuses into a single pass flag; each claim carries exactly one status and its `status_basis`. A record that states a verdict without the status and its `status_basis` is invalid.
- **Translation-validation evidence (TV) never becomes proof.** A `transformation` evidence record of type `translation_validation_result` (a bounded SMT translation-validation run, including an alive-tv run) is an evidence kind distinct from proof ([THEMIS-ASSURANCE-SPEC-001 §10](../assurance/themis-assurance-spec.md)). Its result is at most `checked_static`; it MUST NOT back a `proven_static` claim, and its bounded result is never described as a proof.
- **Differential-execution and runtime-check evidence (RD) never becomes proof.** A `test` evidence record of type `differential_execution_report` backs at most `tested`; a `runtime_check` evidence record backs `checked_runtime`; neither replaces a required static check ([THEMIS-ASSURANCE-SPEC-001 §5.4, §15](../assurance/themis-assurance-spec.md)).
- **Mutation evidence is `tested` only.** A claim whose `evidence_refs` includes a `mutation` record has `status` `tested` and no stronger status ([DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md); EVP-VR-13). A mutation score MUST NOT be recorded as `proven_static` and is never a proof.
- **No derivation across statuses.** A status is never derived from another claim's status by a report or a translator; a dependent claim's status is either its own basis-backed status or the fail-closed `unknown` of section 10.

## 5. The `status_basis` record and the `basis_kind` enum

Every claim carries a `status_basis` record. The required fields for each status are those of [THEMIS-ASSURANCE-SPEC-001 §4.1](../assurance/themis-assurance-spec.md); this artifact adds one mandatory member, `basis_kind`, a closed enum that classifies the evidence mechanism the basis rests on. The `basis_kind` value is constrained per status by the schema.

| `basis_kind` | Allowed with status | Meaning |
|---|---|---|
| `proof` | `proven_static`, `rejected` | A proof object or proof-producing method verdict checked by the proof-checker kernel; when the status is `rejected`, the proof path issued the rejection. |
| `static_analysis` | `checked_static`, `rejected` | A static analysis result that is not a formal proof or is conservative relative to the property. |
| `runtime` | `checked_runtime`, `rejected` | A runtime check record evaluated at an identified program point. |
| `test` | `tested`, `rejected` | An empirical observation from specified executions. |
| `mutation` | `tested` | A mutation test report; `tested` only (D-15). |
| `assumption` | `assumed` | Explicit assumption records. |
| `manual_review` | `unknown` | A human review that did not establish the property; it never establishes a stronger status and carries `review_ref`. |
| `tool` | `checked_static`, `unknown`, `rejected`, `not_applicable` | A tool verdict, including the verifier's re-derivation of absence for `not_applicable` and a fail-closed `unknown`. |

Required fields per status (schema `$defs/status_basis_<status>`, closed-world):

| Status | Required fields (plus `basis_kind`) |
|---|---|
| `proven_static` | `proposition`, `verifier_id`, `verifier_version`, `ruleset_version`, `proof_logic_name`, `proof_logic_version`, `proof_object_format`, `proof_object_format_version`, `checker_id`, `checker_version`, one of `proof_artifact_id` or `proof_method`, `assumption_ids`, `scope` |
| `checked_static` | `analysis_id`, `analysis_version`, `ruleset_version`, `conservativeness` flag or `precision` declaration, `scope` |
| `checked_runtime` | `runtime_check_ids` (one or more), `program_points` (one or more), `in_tir` flag, `in_final_artifact` evidence reference |
| `tested` | `test_run_ids` (one or more), `test_corpus_id`, `environment_hashes`, `failure_count`, optional `coverage_ref`, `seed` or `replay_ref` where relevant |
| `assumed` | `assumption_ids` (one or more) |
| `unknown` | `reason_code`, `analysis_scope` |
| `rejected` | `failed_obligation_ids` (one or more), `diagnostic_ref` |
| `not_applicable` | `rule_id`, `registry_version` |

A missing or incomplete `status_basis` makes the record schema-invalid; a stored claim with a missing basis is normalized to `status: "unknown"` with `reason_code: "missing_status_basis"` and is never established by policy ([THEMIS-ASSURANCE-SPEC-001 §4.1](../assurance/themis-assurance-spec.md)). A `proven_static` basis whose proof fields are missing, unresolvable or name a different logic, format or checker version than the accepted proof object fails closed to `unknown` ([DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md)).

## 6. Claim record (`themis.claim.v1`)

| Field | Type | Required | Rule and source |
|---|---|---|---|
| `record_kind` | string | Yes | `"themis.claim.v1"`. |
| `claim_id` | string | Yes | Stable unique ID, identifier pattern of section 2 (§7). |
| `claim_kind` | string | Yes | One of the eight statuses of section 4: the claim type. The promotion-decision projection `policy_decision` belongs to the decision record of [THEMIS-ASSURANCE-SPEC-001 §17.1](../assurance/themis-assurance-spec.md) and is outside this package schema. |
| `domain` | string | Yes | Closed set of the §4.2 lowercase domain codes: `struct`, `type`, `mem`, `life`, `res`, `eff`, `cap`, `conc`, `errpath`, `abi`, `trans`, `target`, `dep`, `runtime`. |
| `proposition` | string | Yes | Exact proposition; the property, not a summary (§7). |
| `subject_id` | string | Yes | Subject symbol, module or artifact identifier (§7). |
| `subject` | object | Yes | `{component, module?, function?, obligation?}`; `component` is required, the other members are optional. |
| `source_revision` | string | Yes | Revision binding (section 3). |
| `tir_hash` | digest record | Yes | Revision binding (section 3); D-01 record. |
| `tir_schema_version` | string | Yes | Revision binding (section 3). |
| `target_profile` | string | Yes | Target profile the claim is stated for (§7). |
| `assurance_profile` | string | Yes | Closed set `development`, `staging`, `production` ([THEMIS-ASSURANCE-SPEC-001 §17.2](../assurance/themis-assurance-spec.md), D-07); `default` is rejected. |
| `policy_version` | string or null | Yes | Policy version the `required_status` came from; null when no policy version applies yet. |
| `status` | string | Yes | Closed set of the eight statuses (section 4). |
| `status_basis` | object | Yes | Section 5, shape per status. |
| `required_status` | string | Yes | Closed set of the eight statuses; the minimum status the applicable policy requires for this claim. Satisfaction rule in section 11. |
| `evidence_ids` | array of string | Yes | Evidence references (§7); empty only where no evidence exists (`unknown`, `not_applicable` or an unevidenced `assumed` claim). |
| `evidence_refs` | array of object | Yes | Digest-bound references `{evidence_id, output_digest}`; ids equal `evidence_ids`, digests equal the referenced `output_digest` (EVP-VR-07). |
| `assumption_ids` | array of string | Yes | Assumption references (§7); empty array allowed. |
| `runtime_check_ids` | array of string | Yes | Non-empty when and only when `status` is `checked_runtime`; entries name `check_id` values inside `runtime_check` evidence records of the same package. |
| `test_run_ids` | array of string | Yes | Non-empty when and only when `status` is `tested`; entries name `evidence_id` values of `test` evidence records. |
| `rule_id` | string or null | Yes | Mandatory `NA-<domain>-<nnn>` when `status` is `not_applicable`, null otherwise (D-14). |
| `registry_version` | string or null | Yes | Mandatory registry version when `status` is `not_applicable`, null otherwise (D-14). |
| `failed_obligation_ids` | array of string | Yes | Non-empty when and only when `status` is `rejected`; empty otherwise. |
| `scope` | object | Yes | `{subject_ids, paths, note}`; the scope the claim holds in (§7). |
| `exclusions` | array of string | Yes | Explicit exclusions (§7); an empty array is allowed only with a reason in `scope.note`. |
| `owner` | string | Yes | Accountable owner role of the claim. |
| `producer_id` | string | Yes | Identity of the claim producer (§7). |
| `producer_version` | string | Yes | Version of the producing component (§7). |
| `created_at` | string | Yes | Creation timestamp. |
| `validity_conditions` | array of object | Yes | `{kind, ref?, value?, state?}` conditions under which the claim stays valid (§7). |
| `invalidation_triggers` | array of string | Yes | Closed enum of the six triggers of section 3.1; all six present at schema version 1.0 (§18). |
| `derived_from` | array of object | Yes | `{kind: claim|evidence|assumption, id}` upstream records the claim was derived from (§9); empty array allowed. |
| `freshness` | object | No | Assurance-engine projection `{freshness_state, last_validated_at, invalidated_by_event_id}` (§16); outside the package hash. |

## 7. Evidence records (`themis.evidence_record.v1`) and the assumption record

### 7.1 Common evidence fields

| Field | Type | Required | Rule and source |
|---|---|---|---|
| `record_kind` | string | Yes | `"themis.evidence_record.v1"`. |
| `evidence_id` | string | Yes | Unique ID (§8); never reused for a different record. |
| `evidence_kind` | string | Yes | Closed set `proof`, `test`, `runtime_check`, `mutation`, `tcb`, `transformation`, `operational`; selects the payload shape. |
| `evidence_type` | string | Yes | Closed set per `evidence_kind` (section 7.2). |
| `producer` | object | Yes | `{id, version, kind}`; `kind` is `tool`, `person` or `service` (§8). |
| `version` | string | Yes | Version of the record format or producing tool (§8). |
| `input_hashes` | object | Yes | `{source_revision, tir_hash}` required; optional `corpus`, `environment`, `artifacts[]` (`{role, digest}`) and `upstream_evidence[]` digest records (§8). |
| `configuration` | object | Yes | `{command, ruleset_version?, flags?}`: command line, rule set and flags used (§8). |
| `output` | object or null | Yes | Structured result summary; the free-form payload (closed-world applies to the record envelope, not to this payload); `null` allowed only with an `output_digest` and a retrievable artifact. |
| `output_digest` | digest record | Yes | The D-01 record over the JCS bytes of the canonical `output` payload under the domain prefix `themis-evidence-output-v1:` (§8). |
| `status` | string | Yes | Evidence health value, closed set `valid`, `incomplete`, `invalidated`, `artifact_unretrievable`; these are evidence-record health values, not assurance statuses, and MUST NOT be placed in a claim's `status` (EVP-VR-12). |
| `limitations` | array of object | Yes | `[{id, text}]`; empty array allowed. |
| `artifact_uri` | string or null | Yes | External artifact location; mutually exclusive with `inline_payload`. |
| `inline_payload` | object or null | Yes | Embedded payload; mutually exclusive with `artifact_uri`. |
| `artifact_retrievable` | boolean | Yes | Whether the artifact can be retrieved now; a non-retrievable artifact is surfaced as `artifact_unretrievable`, never omitted and never reported as validated (§8). |
| `signature_ref` | string | Yes | Provenance attestation reference binding the record to a signer (§8, §19). |
| `created_at` | string | Yes | Creation timestamp. |
| `dependencies` | array of object | Yes | `{kind, id}` upstream records the evidence consumes (§9); empty array allowed. |

### 7.2 Evidence kinds and payload shapes

| `evidence_kind` | `evidence_type` closed set | Payload member and required content |
|---|---|---|
| `proof` | `formal_proof_object`, `proof_checker_result`, `static_analysis_result`, `compiler_diagnostic_result` | `proof`: `{obligation_id, verifier_id, verifier_version, ruleset_version, verdict}` with `verdict` in `proven_static`, `checked_static`, `rejected`, `unknown`, `unsupported`. The verifier claim/obligation, the verifier and rule-set versions and the verdict are recorded. `unsupported` and `unknown` are never reported as a pass (§5.2). |
| `test` | `property_based_test_report`, `fuzzing_report`, `differential_execution_report`, `unit_integration_system_test_result` | `test`: `{suite, case_ids (non-empty), run_digest, coverage, failure_count}`. `coverage` is `null` or `{status (full|partial|none), scope_hash?, included[], excluded[]}`. A test pass is bound to exact source, TIR and environment hashes (§15). |
| `runtime_check` | `runtime_check_record`, `runtime_trace` | `runtime_check`: `{plan_id?, schema_version, runtime_checks[]}`; every check entry carries `check_id`, `kind`, `condition`, `program_point`, `inputs_dependencies`, `failure_behavior`, `mandatory`, `removable_under_proof` and `present_in_final_artifact` ([THEMIS-ASSURANCE-SPEC-001 §14](../assurance/themis-assurance-spec.md)). |
| `mutation` | `mutation_test_report` | `mutation`: the D-15 record of section 7.3. |
| `tcb` | `tcb_manifest_reference` | `tcb`: `{manifest_id, manifest_hash, assurance_profile, accepted_assumption_ids}`: the TCB manifest ref and the assumptions accepted by the profile ([THEMIS-ASSURANCE-SPEC-001 §11](../assurance/themis-assurance-spec.md), [THEMIS-PRES-001 §3.1](../preservation/themis-preservation-and-tcb.md)). |
| `transformation` | `translation_validation_result`, `transformation_record` | `transformation`: `{pass_id, pass_version, mechanism, contract_ref?, input_hash, output_hash, translation_validation?}`. `mechanism` is `differential_execution`, `bounded_translation_validation` or `transformation_record`; `translation_validation` is `{validator_id, validator_version, bounds, result (pass|fail|unknown), bounded: true}` and is required when `evidence_type` is `translation_validation_result`. Transformation records are the critical-pass records of [THEMIS-ARCH-LANG-001 §5.4](../architecture/themis-architecture-spec.md); the preservation contract of [`THEMIS-PRES-001 §2`](../preservation/themis-preservation-and-tcb.md) and [THEMIS-ABI-001 §7.3](../abi/themis-abi-arm64.md) remain the owners of their records. |
| `operational` | `operational_runtime_evidence`, `benchmark_report` | `operational`: `{runtime_evidence_schema_version, coverage_classes[], operational_log?}`. `coverage_classes` entries are `{class_id, covered, record_ref}` and bind the runtime evidence emitted by the runtime supervisor ([THEMIS-ARCH-LANG-001 §5.9](../architecture/themis-architecture-spec.md)). `operational_log` entries carry `{sequence, timestamp, duration_ms, event}` and are excluded from the package hash (section 9). |

### 7.3 Mutation record (D-15)

A `mutation` evidence record carries every field below; an absent or undeclared operator set or equivalent-mutant policy makes the mutation evidence invalid and it is never reported as validated ([DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md); [THEMIS-ASSURANCE-SPEC-001 §8, §15](../assurance/themis-assurance-spec.md)).

| Field | Rule |
|---|---|
| `mutation_operator_set` | `{operator_set_id, version, operators[]}`; each operator `{name, definition, default, rationale?}`. A non-default operator carries a non-empty rationale; default operators are stable and minimise equivalent mutants. |
| `equivalent_mutant_policy` | `{triage_rule, exclusions[] [{[mutant_id, justification]}]}`; every mutant excluded from the denominator has a recorded per-mutant justification; an unclassified surviving mutant counts as survived. |
| `mutants_generated` | Integer >= 0: total mutants generated. |
| `mutants_killed` | Integer >= 0: mutants killed. |
| `mutants_survived` | Integer >= 0: mutants that survived (including unclassified survivors). |
| `mutants_equivalent` | Integer >= 0: mutants excluded as equivalent under the recorded policy; equals the length of `excluded_equivalent_mutant_ids` and of `equivalent_mutant_policy.exclusions`. |
| `survived_mutant_ids` | Array of mutant IDs; length equals `mutants_survived`. |
| `excluded_equivalent_mutant_ids` | Array of mutant IDs; length equals `mutants_equivalent`. |
| `mutation_score` | `{numerator, denominator}` with `numerator = mutants_killed` and `denominator = mutants_generated - mutants_equivalent` (>= 1). The exact rational ratio avoids floating-point ambiguity; the decimal rendering may accompany it in `output`, never replaces it. |
| `scope_targets` | Non-empty array of mutation target identifiers. |
| `target_class` | Closed set `verifier_rules`, `tctl_validator_rules`, `claim_mapping_rules`, `application_code`. V1 gates run mutation only on the first three ([DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md)). |
| `domain` | Verification domain of the target. |
| `assurance_profile` | Closed set `development`, `staging`, `production`. |
| `threshold_reference` | String or null: reference to the calibrated campaign evidence; required for a staging or production threshold. |
| `test_run_ids`, `test_corpus_id`, `environment_hashes` | Test binding of the mutation run; `test_run_ids` resolve to `test` evidence records of the same package. |
| `seed`, `replay_ref` | Seed or replay reference where relevant; null allowed. |

Counts rule (EVP-VR-13): `mutants_killed + mutants_survived + mutants_equivalent = mutants_generated`, the score numerator and denominator equal the values above, and a mutation record in `evidence_refs` of a claim requires that claim's `status` to be `tested`.

### 7.4 Assumption record (`themis.assumption_record.v1`)

Assumption records are not TCB members by default ([DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md)). The fields match [THEMIS-ASSURANCE-SPEC-001 §12](../assurance/themis-assurance-spec.md) and [`THEMIS-PRES-001 §3.3`](../preservation/themis-preservation-and-tcb.md):

| Field | Rule |
|---|---|
| `record_kind` | `"themis.assumption_record.v1"`. |
| `schema_version` | `"1.0"`. |
| `canonicalization_version` | `"jcs-rfc8785-1"`. |
| `assumption_id` | Stable ID; identifier pattern of section 2. |
| `owner` | Accountable role. |
| `scope` | Boundary the assumption covers. |
| `rationale` | Why the assumption is accepted or pending. |
| `review_trigger` | Condition that triggers review; at least one of `review_trigger` and `expiry` is non-null. |
| `expiry` | ISO 8601 date `YYYY-MM-DD`; at least one of `review_trigger` and `expiry` is non-null. |
| `dependent_claim_ids` | Claim IDs that depend on the assumption; empty array allowed and never omitted. |
| `acceptance_state` | Closed set `accepted`, `unaccepted`, `pending`, `expired`. An unaccepted, pending or expired assumption is treated as `unknown` for a mandatory obligation (section 10). |
| `provenance` | `{source, locator?, artifact_digest?}`; `source` non-empty; `artifact_digest` is a digest record when present. |

## 8. Package record (`themis.evidence_package.v1`)

| Field | Type | Required | Rule and source |
|---|---|---|---|
| `record_kind` | string | Yes | `"themis.evidence_package.v1"`. |
| `schema_version` | string | Yes | `"1.0"`. |
| `canonicalization_version` | string | Yes | `"jcs-rfc8785-1"`. |
| `package_id` | string | Yes | Package ID (§8.1). |
| `package_version` | string | Yes | SemVer of the package revision (`major.minor.patch`); a new revision increments this value (§8.1). |
| `assurance_profile` | string | Yes | Closed set `development`, `staging`, `production`. |
| `target_profile` | string | Yes | Target profile of the package. |
| `policy_version` | string or null | Yes | Policy version in force; null when unset. Part of the package hash input (present as null, never omitted). |
| `source_revision` | string | Yes | Revision binding (section 3). |
| `tir_hash` | digest record | Yes | Revision binding (section 3). |
| `tir_schema_version` | string | Yes | Revision binding (section 3). |
| `claims` | array | Yes | `themis.claim.v1` records; sorted by `claim_id`; unique. |
| `evidence` | array | Yes | `themis.evidence_record.v1` records; sorted by `evidence_id`; unique. |
| `assumptions` | array | Yes | `themis.assumption_record.v1` records; sorted by `assumption_id`; unique. |
| `tcb_manifest_ref` | object | Yes | `{manifest_id, manifest_hash, assurance_profile}`; the TCB manifest of the profile and its manifest hash ([THEMIS-ASSURANCE-SPEC-001 §8.1, §11](../assurance/themis-assurance-spec.md)). |
| `coverage` | object | Yes | `{domains: [{domain, supported, claim_ids}]}`; unsupported domains are published, not omitted (§6). |
| `promotion_relevant_configuration` | object | Yes | `{assurance_profile, target_profile, verifier_id?, verifier_version?, ruleset_version?, policy_id?}` (§8.1). |
| `provenance` | object | Yes | `{attestation_ref, signer_identity, signature, signed_at}`; excluded from the package hash. |
| `package_hash` | digest record | Yes | Section 9. |
| `created_at` | string | Yes | Creation timestamp; outside the package hash. |
| `supersedes` | string or null | Yes | Previous package revision ID this revision corrects; outside the package hash. |
| `freshness_state` | string | Yes | `fresh`, `stale`, `invalidated` or `unverified` (§16). |
| `last_validated_at` | string | Yes | Timestamp of the last validation (§16). |
| `invalidated_by_event_id` | string or null | Yes | Event that invalidated the package; null while `fresh` or `unverified` (§16). |

## 9. Package hash rule

The `package_hash` is the digest record `{canonicalization_version: "jcs-rfc8785-1", hash_algorithm, digest}` where `digest` is the digest over the JCS canonical UTF-8 bytes of the **package hash input** object. The input is built from the package record by the deterministic steps below; members are removed before canonicalization, never zeroed ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)).

1. Start from a copy of the package record.
2. Remove the top-level members `package_hash`, `provenance`, `created_at`, `supersedes`, `freshness_state`, `last_validated_at` and `invalidated_by_event_id`. These are signature, provenance, creation and assurance-engine projection members and carry no semantic content of the claims.
3. Keep the top-level members `record_kind`, `schema_version`, `canonicalization_version`, `package_id`, `package_version`, `assurance_profile`, `target_profile`, `policy_version` (present as `null` when unset), `source_revision`, `tir_hash`, `tir_schema_version`, `tcb_manifest_ref`, `coverage` and `promotion_relevant_configuration`. `policy_version` is always present so the member set is fixed.
4. Sort `claims` by `claim_id`, `evidence` by `evidence_id` and `assumptions` by `assumption_id` (records are stored sorted; the step makes the hash input order-independent).
5. For every `operational` evidence record, remove the `operational_log` member from its `operational` payload: per-event log timestamps and durations stay outside the package hash. The rest of the `operational` payload (`runtime_evidence_schema_version`, `coverage_classes` with their `record_ref` digests) stays inside the hash. Every other evidence kind is hashed in full, including its `output_digest` and its `created_at`.
6. Serialize the object as canonical JSON under `jcs-rfc8785-1` and compute the digest under `hash_algorithm` (default `sha-256`).
7. Record the result as the digest record `package_hash`; the digest is 64 lowercase hexadecimal characters. A bare digest is never accepted.

Reproducibility (EVP-VR-11; [THEMIS-ASSURANCE-SPEC-001 §8.1, §20 item 12](../assurance/themis-assurance-spec.md)):

- Generating the package twice from identical semantic inputs produces the same `package_hash` and the same canonical bytes.
- Changing any member of the hash input — a claim proposition, a status, a `status_basis` field, an evidence digest, an assumption record, the TIR hash or source revision, the TCB manifest hash, the coverage map, the configuration or `policy_version` — changes the digest.
- Changing only `operational_log` timestamps or durations, `created_at`, `provenance`, `supersedes` or the freshness projection leaves the digest unchanged.
- A package whose recorded `package_hash` does not recompute to the stored value fails validation (EVP-VR-11).
- `spec/evidence/check-evidence.py` recomputes the digest for the seed package and runs both stability probes (section 13).

## 10. Dependency graph, cycle rejection and status propagation

### 10.1 Edges

The graph nodes are the claims, evidence records and assumption records of one package revision. Edges are:

- a claim's `derived_from` entry `{kind, id}`: claim → claim, claim → evidence, claim → assumption;
- a claim's `evidence_refs` entry: claim → evidence (digest-bound);
- an evidence record's `dependencies` entry: evidence → claim, evidence → evidence, evidence → assumption.

Every edge resolves inside the same package revision; a dangling ID makes the package invalid and fails closed (EVP-VR-06).

### 10.2 Acyclicity (MUST)

The graph MUST be a directed acyclic graph ([THEMIS-ASSURANCE-SPEC-001 §9](../assurance/themis-assurance-spec.md)). Validation MUST reject a cycle at ingest; a cyclic package is invalid input and is never accepted, neither on ingest nor on policy evaluation (EVP-VR-08). The check tool detects a cycle by depth-first traversal and reports the cycle path.

### 10.3 Transitive invalidation

When one node is invalidated (an evidence record becomes `invalidated`, an assumption is withdrawn, the source or TIR changes, or the verifier version or ruleset changes), every claim that transitively depends on it is marked stale and recomputed; invalidation propagates transitively through the graph, and any promotion decision that relied on an invalidated item is revoked ([THEMIS-ASSURANCE-SPEC-001 §9, §18](../assurance/themis-assurance-spec.md)). A dependent claim is never silently kept with its prior status and freshness `fresh`. Revalidation recomputes the effective status by the rule of section 10.4.

### 10.4 Status propagation and effective status

The package stores each claim's declared `status`. Validation computes an **effective status** for every claim with the following ordered rules; the effective status is what policy evaluation reads:

1. **Declared `rejected` stays `rejected`.** `rejected` dominates: no dependency, assumption or evidence state upgrades it.
2. **Declared `unknown` stays `unknown`** with its declared `reason_code`.
3. **`not_applicable` resolves or fails closed.** `rule_id` and `registry_version` must both be present in the claim and in `status_basis`, `rule_id` must be `active` in the registry of [THEMIS-ASSURANCE-SPEC-001 §4.2](../assurance/themis-assurance-spec.md) at the cited `registry_version` (the initial version is `0.1.0` with `NA-mem-001`, `NA-life-001`, `NA-cap-001`, `NA-conc-001`), and `status_basis.basis_kind` is `tool`. Missing, malformed or unresolvable values fail closed to `unknown` with `reason_code: "unresolved_applicability_rule"` (D-14); never `not_applicable`.
4. **`assumed` requires every cited assumption accepted.** Every ID in `assumption_ids` resolves to an assumption record whose `acceptance_state` is `accepted`. An `unaccepted`, `pending` or `expired` assumption yields `unknown` with `reason_code: "unaccepted_assumption"` ([THEMIS-ASSURANCE-SPEC-001 §12, §17](../assurance/themis-assurance-spec.md)).
5. **Dependency propagation.** Every evidence record referenced through `evidence_ids`, `evidence_refs` or `derived_from` has `status: "valid"` and `artifact_retrievable: true` and has an established effective status; every referenced assumption is `accepted`; every referenced dependency claim (direct or transitive through the graph) has an effective status in `proven_static`, `checked_static`, `checked_runtime`, `tested` or `assumed`. If any dependency is `unknown` or `rejected`, or an evidence record is `incomplete`, `invalidated` or `artifact_unretrievable`, or an assumption is not accepted, the claim cannot be promoted: its effective status is `unknown` with `reason_code: "dependency_not_established"`.

Rules of the propagation:

- **Dependency status at least the required minimum.** A dependency claim is itself evaluated against its own `required_status`; a dependent claim satisfies its own requirement only when every transitive dependency is established and satisfies its own requirement. A dependency whose effective status is below its `required_status` fails closed the same way.
- **No promotion from a failed dependency.** A dependent claim declared stronger than its not-established dependency (for example `proven_static` depending on a `rejected` claim) is invalid semantic input: it fails closed to `unknown` with `reason_code: "dependency_not_established"` and blocks promotion; it is never reported at its declared status.
- **Evidence health.** `status` values `incomplete`, `invalidated` and `artifact_unretrievable` propagate as not established. A non-retrievable artifact is reported as `artifact_unretrievable`, never omitted and never validated (§8).
- **Declared `rejected` dominates transitive closure.** A `rejected` dependency yields the dependent `unknown` at best; it never yields `rejected` for the dependent unless the dependent's own basis is `rejected`.

### 10.5 Queries the record fields support

Which claims depend on a verifier version (`status_basis.verifier_version`, `producer.version`); which modules rely on an assumption (`assumption_ids`, `dependent_claim_ids`); which claims and evidence are affected by a source change (`source_revision`, `tir_hash`, `invalidation_triggers`); and which records must be recomputed after evidence invalidation (`derived_from`, `dependencies`, `evidence_refs`).

## 11. Status rules

- **The eight-status enum is the only status vocabulary.** `status`, `required_status` and `claim_kind` take one of the eight values of section 4. No numeric rank or strength score is defined across the eight statuses; a consumer never derives one status from another by ordering.
- **Satisfaction of `required_status`.** A claim satisfies its `required_status` when its effective status equals `required_status`, or when the applicable policy record explicitly names the claim's status as accepted for that obligation (for example `checked_static` accepted where `proven_static` is required, per [THEMIS-ASSURANCE-SPEC-001 §17](../assurance/themis-assurance-spec.md)). The policy record is owned by [THEMIS-ASSURANCE-SPEC-001 §17.1](../assurance/themis-assurance-spec.md) and [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md) and is outside this artifact; the default V1 rules apply: any mandatory `rejected` claim blocks, any mandatory `unknown` claim blocks, required static proofs must be `proven_static` or the exact policy-approved static-analysis status, required runtime checks must be present and validated, required tests must pass, assumptions must be explicitly accepted, and stale or unsigned evidence blocks.
- **`rejected` and `unknown` dominate.** Neither is promoted, neither satisfies a requirement, and neither lets a dependent claim be promoted (section 10.4).
- **`not_applicable` needs an explicit rule.** A `not_applicable` claim is valid only with `rule_id` and `registry_version` at the claim level and in `status_basis`, resolving to an `active` rule in the §4.2 registry at that version, and with `basis_kind: "tool"`. Missing `rule_id`, missing `registry_version`, an unresolvable or malformed rule, an unknown registry version, or a rule that is `deprecated` or `retired` at the cited version fails closed to `unknown` with a `reason_code` and blocks promotion (D-14; EVP-VR-15). Free text may accompany the reference and never replaces it.
- **`status_basis` is mandatory.** Every claim carries a complete `status_basis` for its status; missing or incomplete means `unknown` with `reason_code: "missing_status_basis"` (§4.1; EVP-VR-04). `basis_kind` is mandatory and constrained per status (section 5).
- **`checked_runtime` and `tested` references are conditional.** `runtime_check_ids` is non-empty when and only when `status` is `checked_runtime`; `test_run_ids` is non-empty when and only when `status` is `tested`; `failed_obligation_ids` is non-empty when and only when `status` is `rejected`; `rule_id` and `registry_version` are non-null when and only when `status` is `not_applicable` (EVP-VR-05).
- **`status_basis` and claim references agree.** `status_basis.runtime_check_ids` equals the claim `runtime_check_ids`, `status_basis.test_run_ids` equals the claim `test_run_ids`, `status_basis.assumption_ids` equals the claim `assumption_ids`, `status_basis.rule_id` and `status_basis.registry_version` equal the claim values, and `status_basis.failed_obligation_ids` equals the claim `failed_obligation_ids` (EVP-VR-06). A mismatch is inconsistent basis and fails closed to `unknown`.

## 12. Validation rules

A package checker applies these rules before policy evaluation. A rule violation makes the package invalid and fails closed; the rule identifiers are stable.

| Rule | Statement |
|---|---|
| `EVP-VR-01` | **Parseability and closed world.** Each record parses as I-JSON with duplicate keys rejected; validates against the closed-world schema of this artifact; unknown fields are rejected; only the free-form evidence `output` payload is open. |
| `EVP-VR-02` | **Version members.** The package carries `schema_version` and `canonicalization_version: "jcs-rfc8785-1"`; every assumption record carries both; an unknown version is rejected, not parsed best-effort. |
| `EVP-VR-03` | **Status domain.** `status`, `required_status` and `claim_kind` are one of the eight statuses of section 4; no other value is accepted. |
| `EVP-VR-04` | **Status basis.** `status_basis` carries `basis_kind` and every field required for the status by [THEMIS-ASSURANCE-SPEC-001 §4.1](../assurance/themis-assurance-spec.md) (section 5); missing or incomplete is invalid and, if stored, normalized to `unknown` with `reason_code: "missing_status_basis"`. |
| `EVP-VR-05` | **Conditional references.** `runtime_check_ids` non-empty iff `checked_runtime`; `test_run_ids` non-empty iff `tested`; `rule_id` and `registry_version` non-null iff `not_applicable`; `failed_obligation_ids` non-empty iff `rejected`. |
| `EVP-VR-06` | **Referential integrity and basis agreement.** Every ID in `evidence_ids`, `evidence_refs`, `assumption_ids`, `runtime_check_ids`, `test_run_ids`, `rule_id`, `failed_obligation_ids`, `derived_from` and `dependencies` resolves inside the same package revision; `status_basis` references equal the claim references; a dangling ID makes the package invalid. |
| `EVP-VR-07` | **Evidence digest binding.** `evidence_refs` ids equal `evidence_ids`; each `output_digest` equals the referenced evidence record's `output_digest`; `output_digest` recomputes over the JCS bytes of the canonical `output` payload. |
| `EVP-VR-08` | **Acyclic graph.** The graph of section 10.1 has no directed cycle; a cyclic package is rejected at ingest. |
| `EVP-VR-09` | **Ordering and identifiers.** `claims`, `evidence` and `assumptions` are sorted by their IDs and have unique IDs; identifiers match the pattern of section 2 and are unique per namespace. |
| `EVP-VR-10` | **Revision binding.** `tir_hash` is a complete digest record whose `canonicalization_version` equals `tir_schema_version`; every claim and evidence record carries the package `source_revision`, `tir_hash` and `tir_schema_version`, and claims carry the package `assurance_profile` and `target_profile`; a mismatch fails validation. |
| `EVP-VR-11` | **Package hash.** `package_hash` is a digest record and recomputes under section 9; a mismatch fails validation; identical semantic inputs produce equal hashes and equal canonical bytes. |
| `EVP-VR-12` | **Evidence health and artifact visibility.** `status` is one of `valid`, `incomplete`, `invalidated`, `artifact_unretrievable` and is never placed in a claim's `status`; `artifact_uri` and `inline_payload` are mutually exclusive; `artifact_retrievable: false` is surfaced as `artifact_unretrievable`, never omitted and never reported as validated. |
| `EVP-VR-13` | **Mutation record and `tested` only.** A mutation record carries the D-15 fields of section 7.3 with consistent counts and score (`numerator = killed`, `denominator = generated - equivalent`, counts sum to generated); the operator set and equivalent-mutant policy are declared; a non-default operator has a rationale; every excluded equivalent mutant has a justification; a mutation record in a claim's evidence requires the claim status `tested` (never `proven_static`). |
| `EVP-VR-14` | **No collapse.** No status is collapsed into a pass flag; translation-validation evidence never backs `proven_static`; differential-execution evidence backs at most `tested`; runtime-check evidence backs `checked_runtime`; a status is not derived from another claim's status by a report or translator. |
| `EVP-VR-15` | **Applicability binding fail closed.** A `not_applicable` claim with a missing, malformed or unresolvable `rule_id`, a missing or unknown `registry_version`, or a `deprecated`/`retired` rule at the cited version fails closed to `unknown` with a `reason_code`; `basis_kind` is `tool`; free text is not a substitute for the reference (D-14). |
| `EVP-VR-16` | **Status dominance and dependency propagation.** `rejected` and `unknown` dominate; a dependent claim whose transitive dependency is not established, whose evidence is not `valid`, or whose assumption is not `accepted` fails closed to `unknown` with `reason_code: "dependency_not_established"` and cannot be promoted (section 10.4). |
| `EVP-VR-17` | **Assumption records.** Every assumption record carries the §12 fields of section 7.4 with `review_trigger` or `expiry` non-null; an unaccepted, pending or expired assumption is `unknown` for a mandatory obligation. |
| `EVP-VR-18` | **TCB manifest binding.** `tcb_manifest_ref` carries the manifest ID, the D-01 manifest hash record and the profile; an evidence record of kind `tcb` names the same manifest ID and hash. |
| `EVP-VR-19` | **Digest record shape.** Every hash is the D-01 record `{canonicalization_version, hash_algorithm, digest}` with a 64-character lowercase hex digest and an allowed algorithm; a bare digest string is rejected; digests under different version tuples never compare equal. |

## 13. Conformance checks and test IDs

| ID | Check |
|---|---|
| `EVP-01` | Seed package validates against the closed-world schema; all eight statuses appear with a validated `status_basis` ([THEMIS-ASSURANCE-SPEC-001 §20 item 5](../assurance/themis-assurance-spec.md)). |
| `EVP-02` | `status_basis` negative probes: missing `checker_id` on `proven_static`, `not_applicable` with a non-`tool` `basis_kind`, unknown member, bare digest — each rejected. |
| `EVP-03` | `not_applicable` positive fixture cites `NA-mem-001` at registry `0.1.0`; negative probes with a missing/unresolvable `rule_id` or `registry_version` fail closed to `unknown`. |
| `EVP-04` | No-collapse negative probes: mutation evidence under `proven_static` rejected (D-15); translation-validation evidence under `proven_static` detected; a report collapsing statuses is rejected. |
| `EVP-05` | Conditional references: `checked_runtime` without `runtime_check_ids`, `tested` without `test_run_ids`, `rejected` without `failed_obligation_ids`, `not_applicable` without `rule_id` are schema-invalid. |
| `EVP-06` | Referential integrity: dangling `evidence_ids`, `evidence_refs`, `assumption_ids`, `runtime_check_ids`, `test_run_ids`, `derived_from` or `dependencies` are rejected. |
| `EVP-07` | Evidence digest binding: a substituted `output_digest` in `evidence_refs` or a changed `output` payload fails validation. |
| `EVP-08` | Cycle rejection: an edge cycle is rejected at ingest and the check tool reports the cycle path. |
| `EVP-09` | Transitive invalidation: invalidating one evidence record marks every transitive dependent `unknown`; a dependent of a rejected claim or a pending assumption fails closed. |
| `EVP-10` | Revision binding: a claim or evidence record whose `source_revision`, `tir_hash` or `tir_schema_version` differs from the package fails validation; a source change with a changed revision makes the earlier revision stale. |
| `EVP-11` | Package hash reproducibility: recomputes to the stored value; stable across `operational_log` timestamps and durations, `created_at`, `provenance`; changes when a claim proposition changes. |
| `EVP-12` | Mutation record fixtures: D-15 fields, operator set, equivalent-mutant policy, score formula, count sum, `tested`-only. |
| `EVP-13` | TCB and assumption reporting: `tcb_manifest_ref` and the `tcb` evidence record bind the same manifest ID and hash; assumption records carry owner, scope, rationale, review trigger or expiry, acceptance state and provenance. |
| `EVP-14` | Dependency status propagation: a dependency below its `required_status` and a dependent declared stronger than its dependency fail closed to `unknown`. |
| `EVP-15` | Evidence health: `incomplete`, `invalidated` and `artifact_unretrievable` records fail closed; a non-retrievable artifact is surfaced, not omitted. |

Commands: `python3 spec/evidence/check-evidence.py` for the seed package, the hash rule, the graph rules, the status rules and the negative probes; `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the documentation surface.

## 14. Seed package and check tool

- [`example-evidence-package.json`](example-evidence-package.json) is a syntactically valid, schema-valid seed package at `package_version` `1.0.0` with nine claims covering all eight statuses (one `tested` claim is mutation-backed), eleven evidence records covering all seven evidence kinds (including a `mutation` record of section 7.3, a `tcb` reference, a bounded translation-validation `transformation` record and an `operational` record with an `operational_log`), three assumption records and a `tcb_manifest_ref`. Its illustrative digests are placeholders for shape demonstration; it is not evidence that the listed components exist or are verified.
- [`check-evidence.py`](check-evidence.py) validates the seed against the schema, recomputes `package_hash`, checks ordering, references, digest binding, revision binding, acyclicity and the status rules of section 10.4, runs the reproducibility probes and the negative probes of section 13, and prints one `PASS` line per check. It exits non-zero on any failure.

## 15. Version, compatibility and out-of-scope items

### 15.1 Version fields

| Field | Value |
|---|---|
| Document ID | `THEMIS-EVIDENCE-001` |
| Artifact version | `0.0.1` |
| Record schema version | `1.0` |
| Canonical JSON profile | `jcs-rfc8785-1` |
| TIR schema consumed | `0.0.8` (historical publication pin; see the TIR range note in section 1) |
| Applicability registry version | `0.1.0` |
| Decision records implemented | DR-ASR-D14, DR-ASR-D15, DR-ASR-D06, DR-ASR-D17, DR-ARCH-D01, DR-TRL-D19 |

### 15.2 Bump rules

- Adding, removing or changing a field of any record kind, or adding or removing a value of a closed enum of this artifact (`basis_kind`, `domain`, `evidence_kind`, `evidence_type`, `target_class`, health `status`, freshness states, triggers), bumps the record schema version; the family is closed-world, so optional additive fields are not exempt (D-19).
- A change to the package hash rule (section 9) or to the canonicalization profile bumps the record schema version and `canonicalization_version` where the profile changes.
- A change to a status meaning or to the eight-status set belongs to [THEMIS-ASSURANCE-SPEC-001 §4](../assurance/themis-assurance-spec.md) and is out of scope of this artifact.
- The applicability-rule registry content is owned by [THEMIS-ASSURANCE-SPEC-001 §4.2](../assurance/themis-assurance-spec.md); a registry version bump does not change this artifact.

### 15.3 Out of scope for artifact version 0.0.1

- The promotion policy schema, the decision-record schema, the append-only audit store and the signing rules: owned by [THEMIS-ASSURANCE-SPEC-001 §17.1](../assurance/themis-assurance-spec.md) and [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md).
- The translator report claim schema and report envelope: owned by [`THEMIS-TRANSLATION-SPEC-001 §5`](../translation/themis-translation-spec.md).
- The proof logic, proof-object format and proof-checker kernel (D-17): the `proven_static` proof fields stay opaque references.
- The `themis.tcb_manifest.v1` and `themis.preservation_contract.v1` record shapes: owned by [`THEMIS-PRES-001`](../preservation/themis-preservation-and-tcb.md); this artifact binds a TCB manifest by ID and hash.
- The runtime-evidence record emitted by the runtime supervisor ([THEMIS-ARCH-LANG-001 §5.9](../architecture/themis-architecture-spec.md)): this artifact records its schema version and coverage classes in an `operational` record and binds the emitted evidence by digest; the runtime-evidence schema is published with the runtime implementation.
- Concrete evidence records produced by the verifier, test harness, preservation harness and policy engine; they are produced by the Stage E implementation cards.

### 15.4 Recorded limitations of this publication

- No assurance engine, policy engine or evidence producer is implemented at this revision; the seed package is a shape and rule demonstration with illustrative digests.
- The `proven_static` seed claim uses an illustrative proof logic name, version and checker identity; D-17 keeps those fields opaque until the checker prototype passes the negative-proof tests.
- The `operational` runtime-evidence schema version `1.0` is recorded as an opaque version string; no runtime-evidence schema is published by this artifact.
- `assurance_profile` is carried and constrained to the three graded profiles, but policy evaluation and promotion decisions are outside this artifact.

## 16. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication of THEMIS-EVIDENCE-001: claim record `themis.claim.v1`; evidence record `themis.evidence_record.v1` with the seven payload kinds `proof`, `test`, `runtime_check`, `mutation`, `tcb`, `transformation` and `operational`; assumption record `themis.assumption_record.v1`; package record `themis.evidence_package.v1`; the eight assurance statuses quoted from [THEMIS-ASSURANCE-SPEC-001 §4](../assurance/themis-assurance-spec.md) with the `status_basis` fields of §4.1 and the closed `basis_kind` enum; applicability binding `rule_id` + `registry_version` fail-closed to `unknown` (D-14); mutation record fields of D-15; revision binding `source_revision` + `tir_hash` + `tir_schema_version` and staleness rules; dependency graph with cycle rejection and transitive invalidation and the effective-status propagation rule; package hash over the JCS canonical bytes of the package hash input excluding `operational_log` timestamps and durations; validation rules `EVP-VR-01` to `EVP-VR-19`; conformance IDs `EVP-01` to `EVP-15`; JSON Schema `themis-evidence-package.schema.json`; seed package `example-evidence-package.json`; check tool `check-evidence.py`. | THEMIS-EVIDENCE-001 |
