# Themis Translator Report and Review Records

**Document ID:** THEMIS-REPORT-001  
**Version:** 0.0.1  
**Record schema version:** 1.0  
**Release set:** 0.0.57  
**Date:** 31 December 2026  
**Status:** Normative companion artifact  
**Authority:** Machine-readable translator report, TCTL validation output, semantic diff and human review records for [THEMIS-TRANSLATION-SPEC-001]

This document is written in English. TCTL ([THEMIS-TRANSLATION-SPEC-001 §8]) applies to the human-facing text of the translator report records defined here. The record schema is [spec/translation/themis-report.schema.json](themis-report.schema.json). Canonical JSON profile: `jcs-rfc8785-1` (D-19, record [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)).

## 0. Purpose

The Themis Translation Specification fixes what a translator report must contain in prose and by required field list ([THEMIS-TRANSLATION-SPEC-001 §5, §5.1, §5.3, §7, §8.4, §10, §12, §13]). This companion artifact publishes the closed-world machine-readable records that carry those contents:

| Record kind | Record | Section |
|---|---|---|
| `themis.translation_report.v1` | Translator report record | §3, §4, §5, §7 |
| `themis.translation_report.v1` (embedded) | TCTL validation output and report validation output | §6, §10 |
| `themis.review_comment.v1` | Human or agent review comment record | §8 |
| `themis.review_decision.v1` | Human review decision record | §8 |

The owner of the report content, the claim classes, the TCTL writing rules, the diff change classes and the review decision enum remains [THEMIS-TRANSLATION-SPEC-001]. This artifact quotes those enums and adds the fields and rules that the specification leaves to the record layer: `rendering_class`, the queue item wrapper, the `status_basis` projection, the report-level coverage and omission declaration, the TCTL validator output, the semantic and textual diff records, the review comment record and the workflow transition enum. It does not change a MUST rule of the owning specification and does not add, drop, merge or upgrade an assurance status.

## 1. Normative terms and ownership

The normative terms MUST, MUST NOT, SHOULD, SHOULD NOT, MAY and MAY NOT have the meanings of [THEMIS-LANG-LDS-001 §0.1]. A record that violates a MUST rule of this artifact or of the owning specification is invalid under §10.

1. Every record in this artifact is canonical JSON under `jcs-rfc8785-1` with UTF-8 without BOM ([THEMIS-TRANSLATION-SPEC-001 §5.2]). Every schema is closed-world: an unknown field MUST be rejected at validation, never ignored ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)). The two deliberate open objects are the reserved `rendering_metadata` object of the report and the fact snapshot objects of the semantic diff (§7).
2. Every record carries `record_kind`, `schema_version` and `canonicalization_version`. For schema version `1.0` the value of `canonicalization_version` is `jcs-rfc8785-1`. A record missing either version member, or naming an unsupported `canonicalization_version`, is invalid.
3. Hashes over JSON artifacts are the versioned digest record `{canonicalization_version, hash_algorithm, digest}` of [THEMIS-ARCH-LANG-001 §7.2] ([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)); a bare digest string is never accepted. `tir_hash` is the TIR canonical-form record and MUST NOT be replaced by a `jcs-rfc8785-1` projection hash of TIR ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)).
4. The eight assurance statuses are quoted verbatim from [THEMIS-ASSURANCE-SPEC-001 §4]: `proven_static`, `checked_static`, `checked_runtime`, `tested`, `assumed`, `unknown`, `rejected`, `not_applicable`. The translator MUST NOT introduce a new status value; a value outside this enum is invalid.
5. `claim_kind` holds the claim classes of [THEMIS-TRANSLATION-SPEC-001 §6]: the eight assurance statuses plus `policy_decision`. `policy_decision` is a policy outcome and is not an assurance status; a queue item with `claim_kind: "policy_decision"` carries the `assurance_status` of the subject claim it reports and MUST NOT be presented as an assurance status.
6. The TCTL terminology registry reference is `registry_id: "themis-tctl-terminology"`, `registry_path: "spec/tctl/terminology-registry.json"`, `registry_version` equal to the registry `schema_version` read (currently `0.0.2`, [spec/tctl/terminology-registry.json](../tctl/terminology-registry.json), 50 active terms, D-20, record [DR-TRL-D20](../../docs/decisions/DR-TRL-D20.md)).
7. A field that names an identifier (`*_id`, `claim_ids`, `evidence_ids`, `assumption_ids`, `reviews_considered`, `comments`, `decision_ids`, `satisfied_by`) refers to a record of the named class; a reference that does not resolve MUST make the report invalid (§10, TRP-VR-04 and TRP-VR-05).

### 1.1 Mapping from the plan sketch to owning-specification field names

Where the work item sketch and the owning specification use different names for the same field, the owning specification wins and this artifact records the mapping below. The mapping is normative for consumers of this artifact.

| Sketch term | Field in this artifact | Authority |
|---|---|---|
| `claim_status` | `assurance_status` (and `claim_kind` for the claim class) | [THEMIS-TRANSLATION-SPEC-001 §5, §6] |
| `decision_id` | `review_id` | [THEMIS-TRANSLATION-SPEC-001 §13], D-21 |
| `decision: accept / request_changes / reject` | `decision: approved / changes_requested / rejected` plus `deeper_evidence_requested` | [THEMIS-TRANSLATION-SPEC-001 §13], D-21 |
| `reviewer: human` | `reviewer_id` plus `reviewer_kind: "human"` (const) | [THEMIS-TRANSLATION-SPEC-001 §13], D-21 |
| `date` | `decided_at` (timestamp with time zone and clock source) | [THEMIS-TRANSLATION-SPEC-001 §13] |
| finding `status` | finding `severity` (`error` or `warning`) | [THEMIS-TRANSLATION-SPEC-001 §8.4], D-24 |
| finding `subject` | finding `subject` (target claim id or record location) | [THEMIS-TRANSLATION-SPEC-001 §8.4] |
| `prompt_or_template_id` | `template_id` plus `template_version` | D-24 (no model runs in the authoritative path) |
| coverage/omission declaration | `coverage_summary` of the report | [THEMIS-TRANSLATION-SPEC-001 §5.1, §7] |

## 2. Common record rules

Every record in §3, §8 has these members:

| Member | Required | Meaning |
|---|---|---|
| `record_kind` | yes | Const `themis.translation_report.v1`, `themis.review_comment.v1` or `themis.review_decision.v1` |
| `schema_version` | yes | Const `1.0` for every record kind of this artifact |
| `canonicalization_version` | yes | Const `jcs-rfc8785-1` |
| revision binding | yes | `source_revision` and `tir_hash` on the report, on every queue item and on every review record; the review records also carry `report_content_hash` (§8) |

A record whose revision binding disagrees with the report or the evidence package it refers to is invalid (§10, TRP-VR-10). Schema evolution is strict: adding or removing a field bumps `schema_version`, optional additive fields are not exempt, and a record whose `schema_version` is unknown is rejected ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)).

## 3. Translator report record `themis.translation_report.v1`

The report record is the canonical structured report envelope of [THEMIS-TRANSLATION-SPEC-001 §5.1] with the queue items of §4 and the sections below. The record name is `themis.translation_report.v1`; the schema version is `1.0`.

| Member | Type | Meaning |
|---|---|---|
| `record_kind` | const | `themis.translation_report.v1` |
| `schema_version` | const | `1.0` |
| `canonicalization_version` | const | `jcs-rfc8785-1` |
| `report_id` | id | Stable report identifier; every queue item repeats it as `report_id` |
| `profile` | enum | One of the six profiles of [THEMIS-TRANSLATION-SPEC-001 §4]: `human_review`, `security`, `performance`, `architecture`, `compliance`, `debug` |
| `scope` | object | `requested_scope`, `module_ids`, `symbol_ids`, `analysis_boundary` |
| `source_revision` | string | Source revision read |
| `tir_hash` | digest record | Canonical TIR hash of the read revision |
| `assurance_package_id` | id | Assurance package identifier |
| `assurance_package_hash` | digest record | Assurance package hash; in this release the package is the evidence package of [THEMIS-EVIDENCE-001](../evidence/themis-evidence-package.md) and the value MUST equal `provenance.evidence_package_hash` (TRP-VR-10) |
| `assumptions` | id[] | Every assumption id referenced by a queue item; the union of `queue_items[].assumption_ids` (TRP-VR-17) |
| `sections` | object[] | Ordered list of `{section_id, title, claim_ids}`; `claim_ids` are queue item ids |
| `queue_items` | object[] | The claim queue of §4 |
| `coverage_summary` | object | Coverage and omission declaration of §5 |
| `summary` | object | Summary-first counts (D-22): `counts_by_status` (all eight status keys), `counts_by_domain` (fourteen domain codes of [THEMIS-ASSURANCE-SPEC-001 §4.2]), `counts_by_severity`, `counts_by_coverage` (four coverage states), `total_claim_count`, `omitted_claim_count` |
| `total_claim_count` | integer | Count of material claims of the canonical structured report |
| `omitted_claim_count` | integer | Count of material claims not shown on the current view; on the canonical record it equals the count of `coverage_summary.omitted_items` that name a claim |
| `page_size` | integer | Configured view size |
| `cursor` | string or null | Stable pagination cursor; null on the first page |
| `ordering` | enum | `claim_id_ascending` or `section_order`; fixed and deterministic, never insertion or random order (D-22) |
| `large_report_threshold` | integer | Claim count above which a large-report warning is emitted; the warning is emitted, never a silent truncation (D-22) |
| `semantic_diff` | object | Semantic and textual diff section of §7 |
| `review` | object | Review declaration of §8.1 |
| `tctl_validation` | object | TCTL validator output of §6 |
| `validation` | object | Report validator output of §10 |
| `provenance` | object | Provenance of §12 of the owning specification |
| `generation_status` | enum | `generated`, `partial`, `failed` or `invalid` |
| `generation_timestamp` | timestamp | `{timestamp, clock_source}`; excluded from `report_content_hash` |
| `report_content_hash` | digest record | Content hash of the canonical report (§3.1) |
| `rendering_metadata` | object (optional) | Reserved non-deterministic rendering metadata (render timestamps, host, duration, ephemeral renderer runtime data); excluded from `report_content_hash`; the only open object of the report |

### 3.1 `report_content_hash`

`report_content_hash` is computed over the JCS canonical bytes of the report after removing the `generation_timestamp` member, every member of the reserved `rendering_metadata` object, and the `report_content_hash` member itself (both the top-level member and `provenance.report_content_hash`, which carry the same value). The member cannot be an input to its own digest; this exclusion is recorded in §12.2 and mirrors the package hash rule of [THEMIS-EVIDENCE-001 §9](../evidence/themis-evidence-package.md). Excluded members are removed before canonicalization, not zeroed or blanked ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)). All semantic fields, queue items, evidence references, section order, schema and canonicalization versions, provenance versions, `template_id` and `template_version` remain included. Two generations from identical inputs MUST produce an equal `report_content_hash`. A recomputation mismatch makes the report invalid (TRP-VR-11).

### 3.2 Required sections per profile

Each profile of [THEMIS-TRANSLATION-SPEC-001 §4] MUST define a `required_sections` list with stable `section_id` values. A report that omits a required section of its profile is invalid (TRP-VR-03). The closed lists fixed by this artifact are:

| Profile | `section_id` values |
|---|---|
| `human_review` | `program_purpose`, `inputs_outputs`, `control_data_flow`, `state_changes`, `external_interactions`, `failure_paths`, `dependencies`, `assumptions_unknowns`, `changes_since_prior_review` |
| `security` | `required_granted_capabilities`, `trust_boundaries`, `external_inputs_outputs`, `auth_paths`, `data_sensitivity_labels`, `secrets_access`, `network_filesystem_access`, `trusted_components`, `attack_surface_isolation`, `unverified_dependencies_assumptions` |
| `performance` | `allocation_classes_lifetimes`, `peak_bounded_memory`, `execution_placement`, `synchronization_data_movement`, `algorithmic_complexity`, `hot_paths_profiling`, `resource_limits_contention`, `estimated_vs_measured` |
| `architecture` | `module_service_boundaries`, `dependency_graph`, `public_interfaces_abi`, `data_ownership_flow`, `execution_topology`, `dynamic_loading_replacement`, `coupling_change_impact`, `external_system_dependencies` |
| `compliance` | `applicable_policies`, `data_categories_operations`, `retention_deletion`, `access_authority_paths`, `audit_events`, `policy_controls_evidence`, `gaps_assumptions_not_applicable` |
| `debug` | `runtime_trace_event_sequence`, `error_termination_paths`, `failed_invariants_checks`, `state_transitions`, `resource_acquisition_release`, `causal_links_trace_evidence`, `missing_trace_coverage` |

`section_id` is an identifier pattern (`^[a-z][a-z0-9_]{2,63}$`); the schema does not close the set per profile, the table above is the normative list and TRP-VR-03 enforces it. The `changes_since_prior_review` section of `human_review` MAY list no claim when the report is the first of its revision; the section MUST still be present.

### 3.3 Summary, pagination and count consistency

The summary header precedes the detail in any rendered view (D-22, record [DR-TRL-D22](../../docs/decisions/DR-TRL-D22.md)). `summary.total_claim_count` MUST equal `total_claim_count`, the sum of `summary.counts_by_status` MUST equal `total_claim_count`, and every count MUST equal the count over `queue_items` (TRP-VR-18). Pagination is a view over the canonical structured report only: `page_size`, `cursor`, `ordering` and `large_report_threshold` MUST be present and a page view MUST NOT remove a material claim from `queue_items` (TRP-VR-19).

### 3.4 Generation status and validation status

`generation_status` and `validation.status` are coupled: `generated` requires `validation.status: "valid"`; `failed` and `invalid` require `validation.status: "invalid"` with a non-empty `invalid_reason`; `partial` MAY be valid or invalid. `validation.status: "valid"` requires `tctl_validation.status: "valid"` and no error finding in `validation.findings`. The schema enforces the coupling; TRP-VR-07 and TRP-VR-08 enforce the TCTL dependence.

### 3.5 Provenance

`provenance` carries the report identity list of [THEMIS-TRANSLATION-SPEC-001 §12]:

| Member | Required | Meaning |
|---|---|---|
| `generated_from` | yes | Non-empty, unique subset of `tir`, `evidence_package`, `semantic_query`, `tctl_registry`; `tir` MUST be present |
| `tir_hash` | yes | TIR canonical-form digest record; equals the report `tir_hash` |
| `tir_schema_version` | yes | TIR schema version read (currently `0.0.8`) |
| `evidence_package_hash` | yes | Assurance package hash; equals `assurance_package_hash` |
| `source_revision` | yes | Equals the report `source_revision` |
| `translator_version` | yes | Translator version |
| `semantic_query_version` | yes | Semantic query version |
| `tctl_registry` | yes | `{registry_id, registry_path, registry_version}`; `registry_version` equals `tctl_validation.registry_version` |
| `validator_version` | yes | TCTL validator version; equals `tctl_validation.validator_version` |
| `template_id`, `template_version` | yes | Deterministic renderer template identity (D-24, record [DR-TRL-D24](../../docs/decisions/DR-TRL-D24.md)); a language model is not in the authoritative path |
| `staleness_state` | yes | `fresh`, `stale`, `invalidated` or `unverified` ([THEMIS-ASSURANCE-SPEC-001 §16]) |
| `report_schema_version` | yes | Const `1.0` |
| `report_content_hash` | yes | The same digest record as the report `report_content_hash` |
| `supersedes` | yes | Prior report id the report replaces, or null |
| `assurance_package_signature` | optional | Assurance package signature where present |

Provenance mismatches (revision, `tir_hash`, `evidence_package_hash`, `tir_schema_version`, registry or validator version) make the report invalid (TRP-VR-10). The generation timestamp lives at the report top level in `generation_timestamp` as `{timestamp, clock_source}` and carries the time zone in the timestamp offset.

## 4. Queue items: rendering classes, status preservation, evidence projection

A queue item is one claim record of [THEMIS-TRANSLATION-SPEC-001 §5] extended with the source binding, the rendering class, the sentence provenance and the status projection that this record layer fixes. Every item MUST carry:

| Member | Required | Meaning |
|---|---|---|
| `claim_id` | yes | The item identifier; it is the claim id used by sections, coverage, diffs and review records |
| `report_id` | yes | Equals the report `report_id` |
| `schema_version` | yes | Const `1.0` |
| `profile` | yes | Equals the report `profile` |
| `subject_id` | yes | Subject symbol, claim or record identifier |
| `statement` | yes | The human-facing claim sentence; TCTL-validated; MUST NOT be stronger than `assurance_status` |
| `claim_kind` | yes | The nine-value claim class enum of §1 item 5 |
| `assurance_status` | yes | One of the eight assurance statuses, preserved exactly from the assurance claim |
| `assurance_claim_ids`, `semantic_fact_ids` | yes | Referential bindings of [THEMIS-TRANSLATION-SPEC-001 §5]; a `claim_statement` item MUST have at least one of the two non-empty |
| `evidence_ids`, `evidence_refs` | yes | The evidence ids and the digest-bound evidence projections (§4.2); the ids MUST equal the projections' `evidence_id` values |
| `assumption_ids` | yes | Assumption ids the item depends on |
| `status_basis` | yes | `{basis_kind, assurance_claim_id, note?}`: the basis projected from the referenced assurance claim; `basis_kind` is the closed enum quoted from [THEMIS-EVIDENCE-001 §4.1](../evidence/themis-evidence-package.md) (`proof`, `static_analysis`, `runtime`, `test`, `mutation`, `assumption`, `manual_review`, `tool`) and MUST equal the basis kind of the referenced assurance claim when that claim exists |
| `source_ref` | yes | `{ref_kind, ref_id, source_revision, tir_hash}`: the symbol or record read, the revision and the TIR hash; `ref_kind` is one of `symbol`, `claim`, `evidence`, `decision`, `review` |
| `rendering_class` | yes | Closed enum of §4.1 |
| `rendered` | yes | `{template_id, template_version, claim_ids}`: sentence provenance; `claim_ids` MUST contain this `claim_id` (TRP-VR-16) and the template MUST match the report provenance |
| `coverage` | yes | The per-claim coverage object of [THEMIS-TRANSLATION-SPEC-001 §5]: `status` (`complete`, `partial`, `unknown`, `not_applicable`), `scope_hash`, `included`, `excluded`, `unresolved_dependencies`, `uncovered_paths`; `scope_hash` is a digest record and MUST be present when `status` is `complete` |
| `limitations` | yes | Array of `{id, text}` (the structured limitation object required by [THEMIS-TRANSLATION-SPEC-001 §5]); may be empty |
| `source_revision`, `tir_hash` | yes | Equal to the report values |
| `translation_confidence` | optional | `{level: low\|medium\|high, note?}`: informational only (§4.3) |
| `referenced_record_id` | conditional | Non-null for `decision_pointer` and `review_pointer`; null otherwise |
| `claim_title`, `severity`, `subject_display`, `source_span`, `render_unit_ids` | optional | Optional fields of [THEMIS-TRANSLATION-SPEC-001 §5] |

### 4.1 Rendering classes

`rendering_class` is the closed enum that says what a queue item renders. It is the discriminator between a claim sentence and a pointer to another record:

| `rendering_class` | Meaning | Required shape |
|---|---|---|
| `claim_statement` | A claim sentence rendered from a versioned template over semantic facts and assurance claims | At least one of `semantic_fact_ids` and `assurance_claim_ids` non-empty; `referenced_record_id` null |
| `evidence_digest` | An evidence projection with its digest and retrieval state | `evidence_refs` non-empty |
| `decision_pointer` | A pointer to a promotion policy decision record; `claim_kind` is `policy_decision` when the decision is a policy outcome | `referenced_record_id` non-null |
| `review_pointer` | A pointer to a review comment or review decision record | `referenced_record_id` non-null |

A value outside this enum is a schema error. Items of every class carry `assurance_status` so that the eight-status preservation check runs over the whole queue; for `decision_pointer` the status is the status of the subject claim the decision record concerns.

### 4.2 Evidence projections and the three-state retrieval vocabulary (D-23)

Each `evidence_refs` element is an evidence projection of [THEMIS-TRANSLATION-SPEC-001 §5.3] ([DR-TRL-D23](../../docs/decisions/DR-TRL-D23.md)):

| Member | Meaning |
|---|---|
| `evidence_id` | Evidence record identifier |
| `output_digest` | Digest record of the evidence artifact; null only when `retrieval_status` is `absent` |
| `retrieval_status` | Exact enum `present`, `unretrievable`, `absent` |
| `retrieval_attempt` | `{attempted_at, error_class, retry_after, attempt_number?}`; null only when `retrieval_status` is `absent` |

Rules fixed by the schema and TRP-VR-13: `present` requires an `output_digest` and a `retrieval_attempt` with `error_class: "none"`; `unretrievable` requires an `output_digest` and a `retrieval_attempt` with `error_class` in `storage_unavailable`, `timeout`, `access_denied`, `transport_error`, `integrity_mismatch`; `absent` requires `output_digest` and `retrieval_attempt` both null. An `unretrievable` item MUST NOT be reported as `absent` and an `absent` item MUST NOT be reported as `unretrievable`. Neither non-present state may be reported as validated, as a pass or as `present`. `retrieval_status` is never an assurance status, an evidence health value or a staleness state; the three vocabularies stay separate fields ([DR-TRL-D23](../../docs/decisions/DR-TRL-D23.md)). A claim that depends on a non-present mandatory evidence item MUST NOT be reported above `unknown`.

### 4.3 Status preservation and translation confidence

1. `assurance_status` of a queue item MUST equal the `status` of the corresponding assurance claim of the evidence package, and `claim_kind` MUST equal the claim class the translator mapped from it. A new status value, a merged status or an upgraded status is invalid (TRP-VR-06). All eight statuses are preserved exactly; no status is collapsed into a generic pass state ([THEMIS-TRANSLATION-SPEC-001 §6], [THEMIS-ASSURANCE-SPEC-001 §4]).
2. A `claim_statement` item with `assurance_status` in `proven_static`, `checked_static`, `checked_runtime`, `tested` or `rejected` MUST carry at least one evidence projection (schema-enforced; TRP-VR-05).
3. `translation_confidence` is optional and informational. It MUST NOT replace, upgrade, weaken or paraphrase `assurance_status`, MUST NOT be used as a status in wording and MUST NOT be aggregated in place of a status count (TRP-VR-15). A statement whose `assurance_status` is `unknown` or `assumed` MUST NOT be worded as established, whatever its `translation_confidence`.

## 5. Coverage and omission declaration

`coverage_summary` is required on every report; a report without it is invalid (TRP-VR-02). It carries the report-level contents of [THEMIS-TRANSLATION-SPEC-001 §7]:

| Member | Meaning |
|---|---|
| `coverage_status` | `complete`, `partial`, `unknown` or `not_applicable` |
| `scope_hash` | Digest record of the analyzed scope; MUST be non-null when `coverage_status` is `complete` |
| `covered_items` | Queue item ids the report covers |
| `omitted_items` | Omission records `{item_ref, reason, detail}`; `reason` is the closed enum `out_of_scope`, `not_material`, `semantic_query_incomplete`, `evidence_not_available`, `profile_excluded`, `unavailable_metadata`; an omission without a reason or a detail is invalid |
| `included_modules`, `excluded_modules` | Module identifiers |
| `unresolved_dependencies` | Dependencies the semantic query could not resolve |
| `analysis_boundaries` | Analysis boundary statements |
| `unavailable_metadata` | Metadata that was unavailable |
| `uncovered_paths` | Control-flow paths not covered |
| `missing_or_stale_evidence` | Missing or stale evidence identifiers |
| `coverage_basis` | `{semantic_query_coverage, assurance_package_coverage, assurance_package_scope_hash}`: the coverage the translator read from the semantic query and the assurance package |

Rules: `coverage_status: "complete"` is invalid unless both `coverage_basis.semantic_query_coverage` and `coverage_basis.assurance_package_coverage` are `complete` and `scope_hash` equals `coverage_basis.assurance_package_scope_hash` ([THEMIS-TRANSLATION-SPEC-001 §7]; TRP-VR-09). A material omission MUST be listed in `omitted_items` with its reason; a silent omission is invalid (TRP-VR-02). `total_claim_count` is the count of material claims; `omitted_claim_count` counts material claims omitted from the current rendered view and is separate from `omitted_items`, which lists material facts and claims not in the canonical report.

## 6. TCTL rule IDs and validator output

### 6.1 Registry reference

TCTL validation runs against the versioned registry at `spec/tctl/terminology-registry.json` (`registry_id` `themis-tctl-terminology`, `schema_version` `0.0.2`, 50 terms, D-20). The validator records the registry identity and version it ran against and the validator version ([THEMIS-TRANSLATION-SPEC-001 §8.2, §8.4, §12]). A report validated against a registry version other than the one named in `provenance.tctl_registry.registry_version` is invalid (TRP-VR-10).

### 6.2 Validator output shape

`tctl_validation` is the required TCTL validator output record:

| Member | Required | Meaning |
|---|---|---|
| `registry_id` | yes | Const `themis-tctl-terminology` |
| `registry_path` | yes | Const `spec/tctl/terminology-registry.json` |
| `registry_version` | yes | Registry `schema_version` read |
| `validator_version` | yes | Version of the TCTL validator |
| `findings` | yes | Array of TCTL finding records (§6.3); may be empty |
| `status` | yes | `valid` or `invalid` |

`status` is computed and deterministic: `invalid` if and only if at least one finding has `severity: "error"`; warning-only findings keep the status `valid` (D-24). The schema enforces the computation. A validator that reports `status: "valid"` with an error finding, or `"invalid"` without one, fails schema validation.

### 6.3 Finding record

A finding is the structured record of [THEMIS-TRANSLATION-SPEC-001 §8.4]: `rule_id`, `severity`, `subject`, `message_id`, `message`, `location`, plus `term_id` and `registry_version` for terminology findings. `subject` is the target claim id, queue item id, section id or record path; `location` is the field or sentence range where the finding was detected. `message_id` has the form `TCTL.MSG.<RULE-SLUG>`.

### 6.4 Closed TCTL rule ID set

The validator rule identifiers are the closed enum `TCTL-*` below. A finding whose `rule_id` is outside this set is a validator fault and makes the report invalid (fail-closed, TRP-VR-07). The `severity` of each rule is fixed: every rule except `TCTL-AMBIGUOUS-WORDING` is a mechanical error; `TCTL-AMBIGUOUS-WORDING` is a warning and MUST NEVER be reported as an error (D-24, [THEMIS-TRANSLATION-SPEC-001 §8.3]). The schema enforces the severity of each rule.

Mechanical report checks, severity `error`:

| Rule ID | Check | Owning rule |
|---|---|---|
| `TCTL-UNKNOWN-TERM` | A term used in a human-facing field is not registered in the terminology registry (non-registered term) | §8.3 registry terms |
| `TCTL-DEPRECATED-TERM` | A term with `status: "deprecated"` is used in a new report | §8.3 registry terms; §8.2 deprecation |
| `TCTL-BANNED-TERM` | A term appears in a registry term's `prohibited_terms` | §8.3 banned terms |
| `TCTL-STATUS-WORDING` | Unsupported assurance wording, for example a status word that is not one of the eight statuses or a comparison that strengthens a claim | §8.3 status wording |
| `TCTL-STATUS-TERM-MISMATCH` | The status term used in `statement` asserts a status different from the recorded `assurance_status` or `claim_kind` | §8.3 status wording; §6 |
| `TCTL-MISSING-REF` | A material claim lacks a semantic fact, assurance claim or evidence reference | §8.3 missing claim and evidence references |
| `TCTL-MISSING-COVERAGE` | A coverage declaration or one of its required members is missing | §8.3 coverage declarations |
| `TCTL-MISSING-ASSUMPTION` | A referenced or declared assumption is omitted from the report | §8.3 missing assumptions and limitations |
| `TCTL-MISSING-LIMITATION` | A limitation required for a partial or unknown claim is omitted | §8.3 missing assumptions and limitations |
| `TCTL-COMPLETENESS-UNSUPPORTED` | A statement of completeness is unsupported, for example `coverage_status: "complete"` without both coverage inputs complete and a matching `scope_hash` | §8.3 unsupported statements of completeness; §7 |
| `TCTL-INCONSISTENT-NAME` | A name or identifier is used inconsistently between the report, the queue items and the referenced records | §8.3 inconsistent names and identifiers |
| `TCTL-REVISION-MISMATCH` | The report and the referenced records state different `source_revision` or `tir_hash` | §8.3 report and source revision mismatch |

Undecidable wording check, severity `warning`:

| Rule ID | Check | Owning rule |
|---|---|---|
| `TCTL-AMBIGUOUS-WORDING` | Ambiguous wording or another check that cannot be decided mechanically is detected | §8.3, §8.4; D-24 |

Registry self-validation rules, severity `error`, `subject` = registry path (the validator fixtures `TCTL-V01` to `TCTL-V10` of D-20):

| Rule ID | Check | Owning rule |
|---|---|---|
| `TCTL-REG-JSON` | The registry file does not parse as I-JSON | §8.2 validator test |
| `TCTL-REG-FIELD` | A required top-level or term field is missing (path, owner, registry_id, schema_version, updated, changelog, terms; term_id, canonical term, definition, allowed variants, prohibited terms, related terms, example, status, since) | §8.2 validator test |
| `TCTL-REG-DEFINITION` | A term has no definition | §8.2 required term fields |
| `TCTL-REG-DUPLICATE-ID` | A `term_id` is not unique | §8.2 validator test |
| `TCTL-REG-STATUS` | A term `status` is not `active` or `deprecated` | §8.2 validator test |
| `TCTL-REG-DEPRECATED-SINCE` | A deprecated term has no `deprecated_since` | §8.2 deprecation state |
| `TCTL-REG-CHANGELOG` | `schema_version` has no matching `changelog` entry | §8.2 versioning |

A registry finding with a rule outside the report check set marks the registry invalid for that validator run; a report validated against an invalid registry is invalid (TRP-VR-07).

## 7. Semantic diff section

`semantic_diff` implements the revision-to-revision change report of [THEMIS-TRANSLATION-SPEC-001 §10] with the shared JCS diff serialization of [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) and the semantic-change scope fixed by the assurance-driven report requirement: only semantic facts are compared, and textual changes are kept in a separate array ([THEMIS-TRANSLATION-SPEC-001 §14 item 9]).

| Member | Meaning |
|---|---|
| `diff_schema_version` | Const `1.0` |
| `baseline` | `prior_reviewed_revision` or `none` |
| `before`, `after` | `{source_revision, tir_hash}`; `before` is null when `baseline` is `none` |
| `semantic_changes` | Entries over the projected facts of a symbol |
| `textual_changes` | Textual or structural entries, separated from semantic changes |
| `semantic_equivalent` | False when a semantic change exists |

When `baseline` is `none` the arrays are empty and `semantic_equivalent` is true.

### 7.1 Change classes

The nine change classes of [THEMIS-TRANSLATION-SPEC-001 §10] are partitioned between the two arrays; a value from one array is a schema error in the other:

| Array | `change_kind` values |
|---|---|
| `semantic_changes` | `observable_semantic_change`, `contract_change`, `capability_effect_change`, `resource_behavior_change`, `assurance_status_change`, `test_evidence_change` |
| `textual_changes` | `textual_source_change`, `tir_structural_change`, `wording_only_change` |

The partition is recorded in §12.2. A `wording_only_change` entry MUST set `semantic_equivalent: true` and MUST NOT be presented as a program behavior change. A text-only change MUST NOT appear in `semantic_changes`; a semantic change MUST NOT appear in `textual_changes` (TRP-VR-12).

### 7.2 Semantic change entry

A `semantic_changes` entry is `{entry_id, change_kind, symbol_change, subject_id, fact_classes, before, after, before_claim_id, after_claim_id, semantic_equivalent, evidence_ids_added, evidence_ids_removed}`:

- `symbol_change` is `added`, `removed` or `changed`. `added` requires `before` null and `before_claim_id` null; `removed` requires `after` null and `after_claim_id` null; `changed` requires both snapshots.
- `fact_classes` is a non-empty unique subset of the closed seven semantic fact classes: `kind`, `signature`, `types`, `effects`, `capabilities`, `ownership`, `lifetime`.
- `before` and `after` are fact snapshots keyed by those class names; each member holds the projected fact value of that class. A snapshot MUST contain the classes named in `fact_classes` that are non-null on that side; a snapshot MUST NOT be changed by a wording-only difference.
- `before_claim_id` and `after_claim_id` are the claim ids before and after the change where applicable.
- `evidence_ids_added` and `evidence_ids_removed` list the evidence identifiers added or removed by the change.

### 7.3 Textual change entry

A `textual_changes` entry is `{entry_id, change_kind, subject_id, semantic_equivalent, detail?}`. `entry_id` is unique across both arrays (TRP-VR-12).

## 8. Review workflow records

Review records are separate append-only artifacts bound to `report_content_hash` and `source_revision` ([THEMIS-TRANSLATION-SPEC-001 §13], D-21, record [DR-TRL-D21](../../docs/decisions/DR-TRL-D21.md)). The translator MUST NOT produce, edit or represent a review decision, and MUST NOT represent silence or report generation as approval.

### 8.1 Review declaration in the report

`review` is `{state, required_reviews, comments?, decision_ids?}`:

| Member | Meaning |
|---|---|
| `state` | `draft`, `needs_review`, `reviewed` or `rejected`; the state at generation and the declared state machine of §8.4 |
| `required_reviews` | Array of `{requirement_id, scope, claim_ids, reviewer_kind, satisfied_by}`; `scope` is `whole_report` (then `claim_ids` is empty) or `claim_subset` (then `claim_ids` is non-empty); `reviewer_kind` is the const `human`; `satisfied_by` lists the `review_id` values that satisfy the requirement |
| `comments` | Optional; `comment_id` references only |
| `decision_ids` | Optional; `review_id` references only |

A report with `review.state: "reviewed"` is invalid unless every required review has at least one `satisfied_by` value (schema-enforced) and every material claim of the reviewed report has a current per-claim `approved` decision bound to the same `report_content_hash` (TRP-VR-14). `reviewed` exists only as the computed aggregate of per-claim decisions; the aggregate is not a substitute for the per-claim records (D-21). The `comments` and `decision_ids` members are references recorded at generation time; a review comment or decision record is never embedded in the report and never alters a generated report's bytes or hash. The review state is recomputed from the per-claim decision records by the review workflow; a report's declared state is a declaration, not an approval.

### 8.2 Review comment record `themis.review_comment.v1`

| Member | Required | Meaning |
|---|---|---|
| `record_kind` | yes | Const `themis.review_comment.v1` |
| `schema_version`, `canonicalization_version` | yes | Const `1.0`, `jcs-rfc8785-1` |
| `comment_id` | yes | Comment identifier |
| `report_id` | yes | Target report identifier |
| `report_content_hash` | yes | The hash of the reviewed report |
| `source_revision` | yes | The revision the comment concerns |
| `target` | yes | `{report_id, item_id}`: the report and the queue item (`item_id` null for a report-level comment); `target.report_id` MUST equal `report_id` (TRP-VR-20) |
| `comment_class` | yes | Closed enum: `question`, `evidence_request`, `correction_request`, `coverage_gap`, `tctl_wording`, `policy_concern`, `note` |
| `author_role` | yes | `human` or `agent` |
| `author_id` | yes | Author identity |
| `status` | yes | `open`, `addressed`, `withdrawn` or `closed` |
| `body` | yes | The comment text; TCTL applies; untrusted content is escaped and never interpreted as an instruction ([THEMIS-TRANSLATION-SPEC-001 §11]) |
| `created_at` | yes | `{timestamp, clock_source}` |
| `due_date`, `sla_hours` | optional | Optional response deadline and SLA in hours |

An agent-authored comment (`author_role: "agent"`) is a valid comment record and is never a review decision: it MUST NOT satisfy a required review, MUST NOT change the review state, and MUST NOT be counted as a human decision (TRP-VR-20).

### 8.3 Review decision record `themis.review_decision.v1`

| Member | Required | Meaning |
|---|---|---|
| `record_kind` | yes | Const `themis.review_decision.v1` |
| `schema_version`, `review_schema_version` | yes | Both const `1.0`; the record member `schema_version` and the section 13 member `review_schema_version` carry the same value |
| `canonicalization_version` | yes | Const `jcs-rfc8785-1` |
| `review_id` | yes | Decision record identifier (the sketch name `decision_id` maps here) |
| `reviewer_id` | yes | Human reviewer identity |
| `reviewer_kind` | yes | Const `human`; an agent principal is rejected by the schema |
| `producer_id`, `producer_version` | yes | Translator or producer identity and version that produced the reviewed report |
| `target` | yes | `{report_id, item_id}`; `item_id` null for a report-level claim set |
| `claim_ids` | yes | Non-empty list of queue item ids the decision covers |
| `report_content_hash` | yes | Hash of the reviewed report |
| `reviewed_report_hash` | yes | Bound to `report_content_hash`; MUST equal it (D-21; TRP-VR-20) |
| `source_revision` | yes | Revision decided on |
| `decision` | yes | Closed enum: `approved`, `rejected`, `changes_requested`, `deeper_evidence_requested` |
| `transition` | yes | The workflow transition implied by `decision` (§8.4) |
| `reviews_considered` | yes | Comment ids considered; MUST cite every comment id of the target and only existing comment ids (TRP-VR-20) |
| `rationale` | yes | Mandatory rationale |
| `decided_at` | yes | `{timestamp, clock_source}` |
| `prior_review_id` | yes | The prior `review_id` when a decision is carried forward or reopened, else null |
| `due_date`, `sla_hours` | optional | Optional response deadline and SLA in hours |

Reopening is a new decision record with a new `review_id`; prior review records are immutable and append-only and are never edited. A new revision reopens ONLY claims whose statement, status, evidence references, `tir_hash` or `report_content_hash` changed; an unchanged claim keeps its prior decision and carries `prior_review_id` (D-21).

### 8.4 Closed workflow transition enum

The review workflow moves only through the transitions below. A transition outside this table is invalid.

| Transition | From | To | Trigger |
|---|---|---|---|
| `submit_for_review` | `draft` | `needs_review` | The report revision is submitted for review |
| `comment_added` | `needs_review` | `needs_review` | A `themis.review_comment.v1` record is added; the state does not change |
| `approve` | `needs_review` | `reviewed` | Decision `approved`; allowed only when every required review is satisfied and every material claim has a current per-claim `approved` decision on the same `report_content_hash` |
| `request_changes` | `needs_review` | `draft` | Decision `changes_requested` |
| `reject` | `needs_review` | `rejected` | Decision `rejected` |
| `deepen_evidence` | `needs_review` | `needs_review` | Decision `deeper_evidence_requested`; the state does not change and a deeper report is requested |
| `reopen_revision` | `reviewed` or `rejected` | `draft` | A new revision exists; only changed claims reopen (D-21) |

`decision` to `transition`: `approved` maps to `approve`, `changes_requested` to `request_changes`, `rejected` to `reject`, `deeper_evidence_requested` to `deepen_evidence`; the schema enforces the mapping. Absence of a decision is not `approved` and MUST NOT be aggregated as approval; reviewer or generation silence is never approval.

## 9. Write restriction and relationship to the policy engine

1. The translator report and the review records are output-only for the translator. A translator MUST NOT have write authority over source, TIR, assurance evidence, the report validator's verdict, the review records or deployment policy ([THEMIS-TRANSLATION-SPEC-001 §2 rule 8, §11]; [THEMIS-ARCH-LANG-001 §5.8, §16]).
2. A translator run produces the report record it writes to its own output location. It MUST NOT write, create or modify a `themis.review_comment.v1` record of `author_role: "human"`, a `themis.review_decision.v1` record, an evidence package, an assurance claim or a policy record. An agent MAY author a `themis.review_comment.v1` record with `author_role: "agent"`; that record is never a decision and never changes the review state.
3. A report is not verification evidence and not a policy input for promotion. The policy engine reads the report only as review material ([THEMIS-ASSURANCE-SPEC-001 §17]); a translator report MUST NOT be accepted as assurance evidence and MUST NOT authorize deployment ([THEMIS-TRANSLATION-SPEC-001 §0, §3, §14 item 10]).
4. A compromised translator MUST NOT be able to change an assurance status, alter evidence, suppress a mandatory finding, author or alter a review decision, authorize promotion, modify code or forge provenance ([THEMIS-TRANSLATION-SPEC-001 §11]). This record layer enforces the split by carrying the eight statuses as quoted enum values, by binding statuses to an assurance claim id and a basis kind, by keeping review decisions in separate records with `reviewer_kind: "human"` and by recomputing `report_content_hash` over the generated bytes.

| Writer | `themis.translation_report.v1` | `themis.review_comment.v1` (`human`) | `themis.review_comment.v1` (`agent`) | `themis.review_decision.v1` | Evidence package |
|---|---|---|---|---|---|
| Translator | writes its own output record | MUST NOT | MAY | MUST NOT | MUST NOT |
| Human reviewer | MUST NOT | MAY | MUST NOT | MAY | MUST NOT |
| Agent reviewer | MUST NOT | MUST NOT | MAY | MUST NOT | MUST NOT |
| Policy engine | reads only | reads only | reads only | reads only | reads only |

## 10. Validation rules and conformance IDs

`validation` is the report validator output: `{validator_version, status, invalid_reason, findings}`. A finding is `{rule_id, severity, subject, message}` with `rule_id` in the closed set below. `invalid_reason` is null when `status` is `valid` and a non-empty reason when `status` is `invalid`. A report that fails validation MUST be marked invalid and MUST NOT be presented as a trusted review artifact ([THEMIS-TRANSLATION-SPEC-001 §14]).

| Rule ID | Invalid when | Severity |
|---|---|---|
| `TRP-VR-01` | `record_kind`, `schema_version` or `canonicalization_version` is missing or unsupported, or an unknown field is present (closed-world) | error |
| `TRP-VR-02` | `coverage_summary` is missing or lacks a required member, a material omission lacks a reason or a detail, or `covered_items` does not list the claim statements the report says it covers | error |
| `TRP-VR-03` | a required section of the profile (§3.2) is missing from `sections`, or a section id is unknown | error |
| `TRP-VR-04` | a dangling claim id: a `section.claim_ids` entry or a `target.item_id` does not resolve to a queue item of the report, or an `assurance_claim_id` does not resolve in the evidence package | error |
| `TRP-VR-05` | a dangling evidence id: an `evidence_refs` or `evidence_ids` entry does not resolve in the evidence package, `evidence_ids` and the projections disagree, or a status that requires evidence carries none | error |
| `TRP-VR-06` | a status value is outside the eight-status enum, or `assurance_status` or `claim_kind` differs from the assurance claim of the evidence package (status not preserved) | error |
| `TRP-VR-07` | `tctl_validation.status` is not `valid`, the TCTL validator output is inconsistent with its findings, or a finding carries an unknown `rule_id` | error |
| `TRP-VR-08` | `validation.status` is `valid` while an error finding exists, or `invalid`, without a non-empty `invalid_reason` | error |
| `TRP-VR-09` | `coverage_status` is `complete` without both coverage inputs complete and `scope_hash` equal to `coverage_basis.assurance_package_scope_hash`, or a coverage `scope_hash` is present without the digest record shape | error |
| `TRP-VR-10` | provenance is missing or disagrees with the report and the inputs: `source_revision`, `tir_hash`, `tir_schema_version`, `evidence_package_hash` equal to `assurance_package_hash`, `tctl_registry.registry_version` equal to `tctl_validation.registry_version`, `validator_version`, or `template_id`/`template_version` | error |
| `TRP-VR-11` | the recomputed `report_content_hash` over the JCS canonical bytes (§3.1) differs from the recorded value, or `provenance.report_content_hash` differs from the top-level value | error |
| `TRP-VR-12` | a text-only entry appears in `semantic_changes`, a semantic entry appears in `textual_changes`, a `wording_only_change` entry has `semantic_equivalent` false, a `semantic_changes` entry lacks a non-empty `fact_classes`, an `entry_id` repeats across the two arrays, or an `added`/`removed`/`changed` entry breaks its snapshot rule (§7.2) | error |
| `TRP-VR-13` | the retrieval vocabulary rules break: `present` without `output_digest` or with a non-`none` error class, `unretrievable` reported as `absent` or vice versa, a non-present state reported as validated or as `present`, `retrieval_status` reused as an assurance status or a staleness state, or a claim depending on a non-present mandatory evidence item reported above `unknown` | error |
| `TRP-VR-14` | `review.state` is `reviewed` while a required review is unsatisfied, a material claim lacks a current `approved` decision on this `report_content_hash`, or an absent decision or silence is aggregated as approval | error |
| `TRP-VR-15` | `translation_confidence` is used in place of, or reported as, an assurance status, or a statement is worded above its `assurance_status` | error |
| `TRP-VR-16` | a queue item or `rendered` lacks `template_id`, `template_version` or `claim_ids`, `rendered.claim_ids` does not contain the item's `claim_id`, or the template differs from the report provenance | error |
| `TRP-VR-17` | an `assumption_ids` entry does not resolve in the evidence package, or `assumptions` is not the union of the queue item assumption ids | error |
| `TRP-VR-18` | a summary count disagrees with `queue_items` or with `total_claim_count`, or `counts_by_status` lacks one of the eight status keys | error |
| `TRP-VR-19` | `page_size`, `ordering` or `large_report_threshold` is missing, `ordering` is not deterministic, or a rendered page view removes a material claim from `queue_items` | error |
| `TRP-VR-20` | a review record rule breaks: an agent-authored comment is stored or consumed as a decision, a decision fails to cite a comment id of its target or cites an unknown comment id, `reviewer_kind` is not `human`, `reviewed_report_hash` differs from `report_content_hash`, `target.report_id` differs from `report_id`, a decision record is edited rather than reopened under a new `review_id`, or a transition is outside §8.4 | error |

Conformance IDs of a conforming V1 translator report layer:

| ID | Conformance check |
|---|---|
| `TRP-01` | Report record validates against the closed-world schema for each of the six profiles |
| `TRP-02` | All eight assurance statuses are preserved exactly through the report; a ninth status is rejected |
| `TRP-03` | Queue items of the four rendering classes validate and a claim statement carries semantic fact or assurance claim references |
| `TRP-04` | Coverage and omission declaration is required; an omission without a reason is rejected; `complete` without both coverage inputs is rejected |
| `TRP-05` | Provenance fields are complete and agree with the report; a revision mismatch is invalid |
| `TRP-06` | `report_content_hash` is stable across generations and across different `generation_timestamp` and `rendering_metadata` values; a semantic change changes it |
| `TRP-07` | TCTL validator output validates; a warning-only finding keeps status `valid`; one error finding makes it `invalid` |
| `TRP-08` | TCTL mechanical rules reject each of the twelve error cases in §6.4; `TCTL-AMBIGUOUS-WORDING` is a warning only |
| `TRP-09` | TCTL registry self-validation rejects each of the seven `TCTL-REG-*` cases |
| `TRP-10` | `tctl_validation.status: "invalid"` makes the report invalid with a non-empty `invalid_reason` |
| `TRP-11` | Dangling claim id, dangling evidence id and dangling assumption id are each rejected |
| `TRP-12` | A retrieval state violation of §4.2 is rejected (`unretrievable` as `absent`, `absent` as `present`, non-present as validated) |
| `TRP-13` | Semantic diff separates semantic changes from textual changes; `wording_only_change` sets `semantic_equivalent` true; the seven fact classes reject an eighth |
| `TRP-14` | Review comment and decision records validate; an agent-authored comment is never a decision; a decision cites the comment ids of its target |
| `TRP-15` | Review decision rules reject a non-human reviewer, a decision value outside §13, a transition outside §8.4, `reviewed_report_hash` not bound to `report_content_hash`, and a report `reviewed` with an unsatisfied required review |
| `TRP-16` | Write restriction: a translator run exposes no operation that writes an evidence package, a policy record or a human review decision |

Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the repository documentation checks; the `TRP-*` fixtures run from the repository root once the translator implementation exists.

## 11. Examples

The three records below validate against [spec/translation/themis-report.schema.json](themis-report.schema.json) with draft 2020-12. The report example carries all four rendering classes, `provenance`, a coverage declaration with one omission, a summary, a TCTL warning-only finding, a retrieval state pair (`unretrievable` evidence in two items), a semantic diff with one semantic change and one wording-only textual change, and a review declaration. Its `report_content_hash` recomputes over the JCS canonical bytes of the record without `generation_timestamp`, `rendering_metadata` and the report content hash member. The comment and decision examples are bound to that same hash and revision.

### 11.1 Translator report record example

```json
{
  "assumptions": [
    "asm_0001"
  ],
  "assurance_package_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "3cdb07c5985fb68ac14d2f41e3368ca5f64ec656c3cf6d962442abf9896294e1",
    "hash_algorithm": "sha-256"
  },
  "assurance_package_id": "pkg_0007",
  "canonicalization_version": "jcs-rfc8785-1",
  "coverage_summary": {
    "analysis_boundaries": [
      "call graph closure of pkg.fs.write_token"
    ],
    "coverage_basis": {
      "assurance_package_coverage": "complete",
      "assurance_package_scope_hash": {
        "canonicalization_version": "jcs-rfc8785-1",
        "digest": "6016e59e7298e788e7438eb7f1b47c0c0ddb4317863b53cf0ad56af60d5d9fcd",
        "hash_algorithm": "sha-256"
      },
      "semantic_query_coverage": "partial"
    },
    "coverage_status": "partial",
    "covered_items": [
      "clm_0001",
      "clm_0002",
      "clm_0004",
      "clm_0006"
    ],
    "excluded_modules": [
      "pkg.audit"
    ],
    "included_modules": [
      "pkg.fs"
    ],
    "missing_or_stale_evidence": [
      "evd_0003"
    ],
    "omitted_items": [
      {
        "detail": "The semantic query does not cover sym_audit_hook at this revision; the dependency is reported as unresolved.",
        "item_ref": "sym_audit_hook",
        "reason": "semantic_query_incomplete"
      }
    ],
    "scope_hash": null,
    "unavailable_metadata": [],
    "uncovered_paths": [
      "bb_007",
      "bb_008"
    ],
    "unresolved_dependencies": [
      "sym_audit_hook"
    ]
  },
  "cursor": null,
  "generation_status": "generated",
  "generation_timestamp": {
    "clock_source": "system_realtime",
    "timestamp": "2026-12-31T19:42:15+07:00"
  },
  "large_report_threshold": 200,
  "omitted_claim_count": 1,
  "ordering": "claim_id_ascending",
  "page_size": 50,
  "profile": "human_review",
  "provenance": {
    "assurance_package_signature": null,
    "evidence_package_hash": {
      "canonicalization_version": "jcs-rfc8785-1",
      "digest": "3cdb07c5985fb68ac14d2f41e3368ca5f64ec656c3cf6d962442abf9896294e1",
      "hash_algorithm": "sha-256"
    },
    "generated_from": [
      "tir",
      "evidence_package",
      "semantic_query",
      "tctl_registry"
    ],
    "report_content_hash": {
      "canonicalization_version": "jcs-rfc8785-1",
      "digest": "22eb5253a1fb91af51850beb7f6ebc6a6b2d12766555d50f476f82a5aebbedfa",
      "hash_algorithm": "sha-256"
    },
    "report_schema_version": "1.0",
    "semantic_query_version": "0.1.0",
    "source_revision": "rev_7f3a2c9d",
    "staleness_state": "fresh",
    "supersedes": null,
    "tctl_registry": {
      "registry_id": "themis-tctl-terminology",
      "registry_path": "spec/tctl/terminology-registry.json",
      "registry_version": "0.0.2"
    },
    "template_id": "tpl.claim_status_statement.v1",
    "template_version": "1.0.0",
    "tir_hash": {
      "canonicalization_version": "0.0.8",
      "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
      "hash_algorithm": "sha-256"
    },
    "tir_schema_version": "0.0.8",
    "translator_version": "0.1.0",
    "validator_version": "0.1.0"
  },
  "queue_items": [
    {
      "assumption_ids": [],
      "assurance_claim_ids": [
        "acl_0001"
      ],
      "assurance_status": "proven_static",
      "claim_id": "clm_0001",
      "claim_kind": "proven_static",
      "claim_title": "Declared effects of the write path",
      "coverage": {
        "excluded": [],
        "included": [
          "sym_write_token",
          "sym_open_file"
        ],
        "scope_hash": {
          "canonicalization_version": "jcs-rfc8785-1",
          "digest": "6016e59e7298e788e7438eb7f1b47c0c0ddb4317863b53cf0ad56af60d5d9fcd",
          "hash_algorithm": "sha-256"
        },
        "status": "complete",
        "uncovered_paths": [],
        "unresolved_dependencies": []
      },
      "evidence_ids": [
        "evd_0001"
      ],
      "evidence_refs": [
        {
          "evidence_id": "evd_0001",
          "output_digest": {
            "canonicalization_version": "jcs-rfc8785-1",
            "digest": "10d4a128cdc712dcb3f7cd4d68c980517f1e6ca94065d9164b930632a627a489",
            "hash_algorithm": "sha-256"
          },
          "retrieval_attempt": {
            "attempt_number": 1,
            "attempted_at": {
              "clock_source": "system_realtime",
              "timestamp": "2026-12-31T19:42:10+07:00"
            },
            "error_class": "none",
            "retry_after": null
          },
          "retrieval_status": "present"
        }
      ],
      "limitations": [],
      "profile": "human_review",
      "rendered": {
        "claim_ids": [
          "clm_0001"
        ],
        "template_id": "tpl.claim_status_statement.v1",
        "template_version": "1.0.0"
      },
      "rendering_class": "claim_statement",
      "report_id": "report_0001",
      "schema_version": "1.0",
      "semantic_fact_ids": [
        "fac_0001"
      ],
      "source_ref": {
        "ref_id": "sym_write_token",
        "ref_kind": "symbol",
        "source_revision": "rev_7f3a2c9d",
        "tir_hash": {
          "canonicalization_version": "0.0.8",
          "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
          "hash_algorithm": "sha-256"
        }
      },
      "source_revision": "rev_7f3a2c9d",
      "statement": "The verifier established proven_static that the function declares no network effect within the analyzed call graph.",
      "status_basis": {
        "assurance_claim_id": "acl_0001",
        "basis_kind": "proof",
        "note": null
      },
      "subject_display": "pkg.fs.write_token",
      "subject_id": "sym_write_token",
      "tir_hash": {
        "canonicalization_version": "0.0.8",
        "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
        "hash_algorithm": "sha-256"
      }
    },
    {
      "assumption_ids": [],
      "assurance_claim_ids": [
        "acl_0002"
      ],
      "assurance_status": "tested",
      "claim_id": "clm_0002",
      "claim_kind": "tested",
      "coverage": {
        "excluded": [
          "sym_write_token"
        ],
        "included": [
          "sym_open_file"
        ],
        "scope_hash": null,
        "status": "partial",
        "uncovered_paths": [
          "bb_007"
        ],
        "unresolved_dependencies": [
          "sym_audit_hook"
        ]
      },
      "evidence_ids": [
        "evd_0002"
      ],
      "evidence_refs": [
        {
          "evidence_id": "evd_0002",
          "output_digest": {
            "canonicalization_version": "jcs-rfc8785-1",
            "digest": "91dca0e606fe646aeb6db55776c9418e1787b1692417d0719f5b52d4f43844a4",
            "hash_algorithm": "sha-256"
          },
          "retrieval_attempt": {
            "attempted_at": {
              "clock_source": "system_realtime",
              "timestamp": "2026-12-31T19:42:11+07:00"
            },
            "error_class": "none",
            "retry_after": null
          },
          "retrieval_status": "present"
        }
      ],
      "limitations": [
        {
          "id": "lim_0001",
          "text": "The test evidence covers the listed test inputs only and does not cover the failure branch at bb_007."
        }
      ],
      "profile": "human_review",
      "rendered": {
        "claim_ids": [
          "clm_0002"
        ],
        "template_id": "tpl.claim_status_statement.v1",
        "template_version": "1.0.0"
      },
      "rendering_class": "claim_statement",
      "report_id": "report_0001",
      "schema_version": "1.0",
      "semantic_fact_ids": [
        "fac_0002"
      ],
      "source_ref": {
        "ref_id": "sym_open_file",
        "ref_kind": "symbol",
        "source_revision": "rev_7f3a2c9d",
        "tir_hash": {
          "canonicalization_version": "0.0.8",
          "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
          "hash_algorithm": "sha-256"
        }
      },
      "source_revision": "rev_7f3a2c9d",
      "statement": "The test suite observed tested successful completion for the listed test inputs of the open path.",
      "status_basis": {
        "assurance_claim_id": "acl_0002",
        "basis_kind": "test"
      },
      "subject_id": "sym_open_file",
      "tir_hash": {
        "canonicalization_version": "0.0.8",
        "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
        "hash_algorithm": "sha-256"
      },
      "translation_confidence": {
        "level": "medium"
      }
    },
    {
      "assumption_ids": [
        "asm_0001"
      ],
      "assurance_claim_ids": [
        "acl_0003"
      ],
      "assurance_status": "unknown",
      "claim_id": "clm_0003",
      "claim_kind": "unknown",
      "coverage": {
        "excluded": [],
        "included": [],
        "scope_hash": null,
        "status": "unknown",
        "uncovered_paths": [
          "bb_007",
          "bb_008"
        ],
        "unresolved_dependencies": [
          "sym_audit_hook"
        ]
      },
      "evidence_ids": [
        "evd_0003"
      ],
      "evidence_refs": [
        {
          "evidence_id": "evd_0003",
          "output_digest": {
            "canonicalization_version": "jcs-rfc8785-1",
            "digest": "f9ef517697bec67f8cd36c463f55570efd9cfdc0d2ef2da16c18678d6a0415a0",
            "hash_algorithm": "sha-256"
          },
          "retrieval_attempt": {
            "attempted_at": {
              "clock_source": "system_realtime",
              "timestamp": "2026-12-31T19:42:12+07:00"
            },
            "error_class": "storage_unavailable",
            "retry_after": "2026-12-31T20:12:12+07:00"
          },
          "retrieval_status": "unretrievable"
        }
      ],
      "limitations": [
        {
          "id": "lim_0002",
          "text": "Evidence evd_0003 is unretrievable; the claim is reported as unknown and blocks promotion while the evidence is mandatory."
        }
      ],
      "profile": "human_review",
      "rendered": {
        "claim_ids": [
          "clm_0003"
        ],
        "template_id": "tpl.evidence_retrieval_state.v1",
        "template_version": "1.0.0"
      },
      "rendering_class": "evidence_digest",
      "report_id": "report_0001",
      "schema_version": "1.0",
      "semantic_fact_ids": [
        "fac_0003"
      ],
      "source_ref": {
        "ref_id": "evd_0003",
        "ref_kind": "evidence",
        "source_revision": "rev_7f3a2c9d",
        "tir_hash": {
          "canonicalization_version": "0.0.8",
          "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
          "hash_algorithm": "sha-256"
        }
      },
      "source_revision": "rev_7f3a2c9d",
      "statement": "The evidence record exists but its artifact cannot be retrieved; the failure path stays unknown until the artifact is retrieved.",
      "status_basis": {
        "assurance_claim_id": "acl_0003",
        "basis_kind": "tool",
        "note": "Semantic query coverage for sym_audit_hook is incomplete."
      },
      "subject_id": "evd_0003",
      "tir_hash": {
        "canonicalization_version": "0.0.8",
        "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
        "hash_algorithm": "sha-256"
      }
    },
    {
      "assumption_ids": [],
      "assurance_claim_ids": [],
      "assurance_status": "unknown",
      "claim_id": "clm_0004",
      "claim_kind": "policy_decision",
      "coverage": {
        "excluded": [],
        "included": [],
        "scope_hash": null,
        "status": "not_applicable",
        "uncovered_paths": [],
        "unresolved_dependencies": []
      },
      "evidence_ids": [
        "evd_0003"
      ],
      "evidence_refs": [
        {
          "evidence_id": "evd_0003",
          "output_digest": {
            "canonicalization_version": "jcs-rfc8785-1",
            "digest": "f9ef517697bec67f8cd36c463f55570efd9cfdc0d2ef2da16c18678d6a0415a0",
            "hash_algorithm": "sha-256"
          },
          "retrieval_attempt": {
            "attempted_at": {
              "clock_source": "system_realtime",
              "timestamp": "2026-12-31T19:42:12+07:00"
            },
            "error_class": "storage_unavailable",
            "retry_after": "2026-12-31T20:12:12+07:00"
          },
          "retrieval_status": "unretrievable"
        }
      ],
      "limitations": [],
      "profile": "human_review",
      "referenced_record_id": "dec_0001",
      "rendered": {
        "claim_ids": [
          "clm_0004"
        ],
        "template_id": "tpl.decision_pointer.v1",
        "template_version": "1.0.0"
      },
      "rendering_class": "decision_pointer",
      "report_id": "report_0001",
      "schema_version": "1.0",
      "semantic_fact_ids": [
        "fac_0001"
      ],
      "source_ref": {
        "ref_id": "dec_0001",
        "ref_kind": "decision",
        "source_revision": "rev_7f3a2c9d",
        "tir_hash": {
          "canonicalization_version": "0.0.8",
          "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
          "hash_algorithm": "sha-256"
        }
      },
      "source_revision": "rev_7f3a2c9d",
      "statement": "The promotion policy decision record dec_0001 blocks promotion because the mandatory evidence for sym_write_token is unretrievable.",
      "status_basis": {
        "assurance_claim_id": null,
        "basis_kind": "tool",
        "note": "Policy decision record, not an assurance status."
      },
      "subject_id": "dec_0001",
      "tir_hash": {
        "canonicalization_version": "0.0.8",
        "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
        "hash_algorithm": "sha-256"
      }
    },
    {
      "assumption_ids": [],
      "assurance_claim_ids": [],
      "assurance_status": "unknown",
      "claim_id": "clm_0005",
      "claim_kind": "unknown",
      "coverage": {
        "excluded": [],
        "included": [],
        "scope_hash": null,
        "status": "unknown",
        "uncovered_paths": [],
        "unresolved_dependencies": [
          "sym_audit_hook"
        ]
      },
      "evidence_ids": [],
      "evidence_refs": [],
      "limitations": [],
      "profile": "human_review",
      "referenced_record_id": "rcm_0001",
      "rendered": {
        "claim_ids": [
          "clm_0005"
        ],
        "template_id": "tpl.review_pointer.v1",
        "template_version": "1.0.0"
      },
      "rendering_class": "review_pointer",
      "report_id": "report_0001",
      "schema_version": "1.0",
      "semantic_fact_ids": [],
      "source_ref": {
        "ref_id": "rcm_0001",
        "ref_kind": "review",
        "source_revision": "rev_7f3a2c9d",
        "tir_hash": {
          "canonicalization_version": "0.0.8",
          "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
          "hash_algorithm": "sha-256"
        }
      },
      "source_revision": "rev_7f3a2c9d",
      "statement": "A human review comment rcm_0001 requests the missing coverage declaration for sym_audit_hook; the comment is not a review decision.",
      "status_basis": {
        "assurance_claim_id": null,
        "basis_kind": "manual_review"
      },
      "subject_id": "rcm_0001",
      "tir_hash": {
        "canonicalization_version": "0.0.8",
        "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
        "hash_algorithm": "sha-256"
      }
    },
    {
      "assumption_ids": [
        "asm_0001"
      ],
      "assurance_claim_ids": [
        "acl_0004"
      ],
      "assurance_status": "assumed",
      "claim_id": "clm_0006",
      "claim_kind": "assumed",
      "coverage": {
        "excluded": [],
        "included": [
          "sym_verify_token"
        ],
        "scope_hash": null,
        "status": "partial",
        "uncovered_paths": [],
        "unresolved_dependencies": []
      },
      "evidence_ids": [],
      "evidence_refs": [],
      "limitations": [],
      "profile": "human_review",
      "rendered": {
        "claim_ids": [
          "clm_0006"
        ],
        "template_id": "tpl.claim_status_statement.v1",
        "template_version": "1.0.0"
      },
      "rendering_class": "claim_statement",
      "report_id": "report_0001",
      "schema_version": "1.0",
      "semantic_fact_ids": [
        "fac_0004"
      ],
      "source_ref": {
        "ref_id": "sym_verify_token",
        "ref_kind": "symbol",
        "source_revision": "rev_7f3a2c9d",
        "tir_hash": {
          "canonicalization_version": "0.0.8",
          "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
          "hash_algorithm": "sha-256"
        }
      },
      "source_revision": "rev_7f3a2c9d",
      "statement": "This report assumes that the operating system enforces the declared file permissions for sym_verify_token.",
      "status_basis": {
        "assurance_claim_id": "acl_0004",
        "basis_kind": "assumption"
      },
      "subject_id": "sym_verify_token",
      "tir_hash": {
        "canonicalization_version": "0.0.8",
        "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
        "hash_algorithm": "sha-256"
      }
    }
  ],
  "record_kind": "themis.translation_report.v1",
  "rendering_metadata": {
    "host": "build-runner-7",
    "render_duration_ms": 42
  },
  "report_content_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "22eb5253a1fb91af51850beb7f6ebc6a6b2d12766555d50f476f82a5aebbedfa",
    "hash_algorithm": "sha-256"
  },
  "report_id": "report_0001",
  "review": {
    "comments": [
      "rcm_0001"
    ],
    "decision_ids": [],
    "required_reviews": [
      {
        "claim_ids": [],
        "requirement_id": "req_0001",
        "reviewer_kind": "human",
        "satisfied_by": [],
        "scope": "whole_report"
      }
    ],
    "state": "needs_review"
  },
  "schema_version": "1.0",
  "scope": {
    "analysis_boundary": "closure of pkg.fs.write_token within the declared call graph",
    "module_ids": [
      "pkg.fs"
    ],
    "requested_scope": "module pkg.fs.write_token at the reviewed revision",
    "symbol_ids": [
      "sym_write_token",
      "sym_open_file",
      "sym_verify_token"
    ]
  },
  "sections": [
    {
      "claim_ids": [
        "clm_0001"
      ],
      "section_id": "program_purpose",
      "title": "Program and module purpose"
    },
    {
      "claim_ids": [
        "clm_0002"
      ],
      "section_id": "inputs_outputs",
      "title": "Inputs and outputs"
    },
    {
      "claim_ids": [
        "clm_0003",
        "clm_0004"
      ],
      "section_id": "failure_paths",
      "title": "Failure paths"
    },
    {
      "claim_ids": [
        "clm_0005"
      ],
      "section_id": "dependencies",
      "title": "Dependencies"
    },
    {
      "claim_ids": [
        "clm_0006"
      ],
      "section_id": "assumptions_unknowns",
      "title": "Important assumptions and unknowns"
    },
    {
      "claim_ids": [],
      "section_id": "changes_since_prior_review",
      "title": "Changes since the previously reviewed revision"
    }
  ],
  "semantic_diff": {
    "after": {
      "source_revision": "rev_7f3a2c9d",
      "tir_hash": {
        "canonicalization_version": "0.0.8",
        "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
        "hash_algorithm": "sha-256"
      }
    },
    "baseline": "prior_reviewed_revision",
    "before": {
      "source_revision": "rev_5c1d8e2a",
      "tir_hash": {
        "canonicalization_version": "0.0.8",
        "digest": "d390c86c3f2356ae87a05af58841a2a47f5deb4f7755192e89c325c9b57d84e0",
        "hash_algorithm": "sha-256"
      }
    },
    "diff_schema_version": "1.0",
    "semantic_changes": [
      {
        "after": {
          "capabilities": [
            "filesystem",
            "network"
          ],
          "effects": [
            "filesystem_write",
            "network"
          ]
        },
        "after_claim_id": "clm_0001",
        "before": {
          "capabilities": [
            "filesystem"
          ],
          "effects": [
            "filesystem_write"
          ]
        },
        "before_claim_id": "clm_0001",
        "change_kind": "capability_effect_change",
        "entry_id": "dif_0001",
        "evidence_ids_added": [
          "evd_0001"
        ],
        "evidence_ids_removed": [],
        "fact_classes": [
          "effects",
          "capabilities"
        ],
        "semantic_equivalent": false,
        "subject_id": "sym_write_token",
        "symbol_change": "changed"
      }
    ],
    "semantic_equivalent": false,
    "textual_changes": [
      {
        "change_kind": "wording_only_change",
        "detail": "The rendered sentence of clm_0002 changed template wording only.",
        "entry_id": "dif_0002",
        "semantic_equivalent": true,
        "subject_id": "clm_0002"
      }
    ]
  },
  "source_revision": "rev_7f3a2c9d",
  "summary": {
    "counts_by_coverage": {
      "complete": 1,
      "not_applicable": 1,
      "partial": 2,
      "unknown": 2
    },
    "counts_by_domain": [
      {
        "count": 1,
        "domain": "eff"
      },
      {
        "count": 1,
        "domain": "errpath"
      }
    ],
    "counts_by_severity": [
      {
        "count": 1,
        "label": "high"
      },
      {
        "count": 5,
        "label": "unspecified"
      }
    ],
    "counts_by_status": {
      "assumed": 1,
      "checked_runtime": 0,
      "checked_static": 0,
      "not_applicable": 1,
      "proven_static": 1,
      "rejected": 0,
      "tested": 1,
      "unknown": 2
    },
    "omitted_claim_count": 1,
    "total_claim_count": 6
  },
  "tctl_validation": {
    "findings": [
      {
        "location": "queue_items[2].statement",
        "message": "The pronoun reference in the statement of clm_0003 needs a mechanical review.",
        "message_id": "TCTL.MSG.AMBIGUOUS-WORDING",
        "rule_id": "TCTL-AMBIGUOUS-WORDING",
        "severity": "warning",
        "subject": "clm_0003"
      }
    ],
    "registry_id": "themis-tctl-terminology",
    "registry_path": "spec/tctl/terminology-registry.json",
    "registry_version": "0.0.2",
    "status": "valid",
    "validator_version": "0.1.0"
  },
  "tir_hash": {
    "canonicalization_version": "0.0.8",
    "digest": "aa888e0298060ee4689024284f055df2f49665f6f7ab03b75a756b7604fe58c6",
    "hash_algorithm": "sha-256"
  },
  "total_claim_count": 6,
  "validation": {
    "findings": [],
    "invalid_reason": null,
    "status": "valid",
    "validator_version": "0.1.0"
  }
}
```

### 11.2 Review comment record example

```json
{
  "author_id": "reviewer_0001",
  "author_role": "human",
  "body": "The coverage declaration for clm_0002 lists bb_007 as uncovered. Record the unresolved dependency sym_audit_hook in the coverage summary before the next review.",
  "canonicalization_version": "jcs-rfc8785-1",
  "comment_class": "coverage_gap",
  "comment_id": "rcm_0001",
  "created_at": {
    "clock_source": "system_realtime",
    "timestamp": "2026-12-31T19:50:00+07:00"
  },
  "due_date": "2027-01-02",
  "record_kind": "themis.review_comment.v1",
  "report_content_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "22eb5253a1fb91af51850beb7f6ebc6a6b2d12766555d50f476f82a5aebbedfa",
    "hash_algorithm": "sha-256"
  },
  "report_id": "report_0001",
  "schema_version": "1.0",
  "sla_hours": 48,
  "source_revision": "rev_7f3a2c9d",
  "status": "open",
  "target": {
    "item_id": "clm_0002",
    "report_id": "report_0001"
  }
}
```

### 11.3 Review decision record example

```json
{
  "canonicalization_version": "jcs-rfc8785-1",
  "claim_ids": [
    "clm_0002"
  ],
  "decided_at": {
    "clock_source": "system_realtime",
    "timestamp": "2026-12-31T20:05:00+07:00"
  },
  "decision": "changes_requested",
  "due_date": "2027-01-02",
  "prior_review_id": null,
  "producer_id": "themis-translator",
  "producer_version": "0.1.0",
  "rationale": "The coverage declaration for clm_0002 omits the unresolved dependency sym_audit_hook. The report returns to draft for a new revision bound to a new report_content_hash.",
  "record_kind": "themis.review_decision.v1",
  "report_content_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "22eb5253a1fb91af51850beb7f6ebc6a6b2d12766555d50f476f82a5aebbedfa",
    "hash_algorithm": "sha-256"
  },
  "review_id": "rev_0001",
  "review_schema_version": "1.0",
  "reviewed_report_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "22eb5253a1fb91af51850beb7f6ebc6a6b2d12766555d50f476f82a5aebbedfa",
    "hash_algorithm": "sha-256"
  },
  "reviewer_id": "reviewer_0001",
  "reviewer_kind": "human",
  "reviews_considered": [
    "rcm_0001"
  ],
  "schema_version": "1.0",
  "sla_hours": 48,
  "source_revision": "rev_7f3a2c9d",
  "target": {
    "item_id": "clm_0002",
    "report_id": "report_0001"
  },
  "transition": "request_changes"
}
```

## 12. Mapping and recorded design decisions

### 12.1 Field mapping

Section 1.1 records the mapping from the plan sketch vocabulary to the owning-specification field names. The mapping is complete and no field of the sketch is dropped without a mapped home: `report_id`, `queue_items`, `rendering_class`, `claim_status`, `status_basis`, `translation_confidence`, `evidence_refs`, coverage and omission declaration, `provenance`, `tctl_validation`, `semantic_diff` and `review` are all present under the names fixed in §3 to §8; `decision_id`, `accept`/`request_changes`/`reject`, finding `status` and `prompt_or_template_id` are mapped as §1.1 states.

### 12.2 Design decisions recorded in this artifact

1. **`report_content_hash` excludes its own member.** `[DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)` states that `report_content_hash` is computed over the canonical bytes after removing `generation_timestamp` and the members of `rendering_metadata`. The hash member itself cannot be an input to its own digest, so this artifact also removes the `report_content_hash` member (top level and `provenance.report_content_hash`) before canonicalization; the exclusion mirrors the package hash rule of [THEMIS-EVIDENCE-001 §9](../evidence/themis-evidence-package.md). Revisit: if D-19 is reopened to record the exclusion explicitly.
2. **Partition of the nine change classes.** `[THEMIS-TRANSLATION-SPEC-001 §10]` lists nine change classes and `§14 item 9` requires semantic diffs to be separated from textual diffs. This artifact places the six semantic classes in `semantic_changes` and the three textual or structural classes in `textual_changes`; `tir_structural_change` is treated as structural and kept out of the semantic array.
3. **Review comments and decisions stay outside the report.** The report `review` block holds declarations and references only; a review comment and a review decision are separate append-only records bound to `report_content_hash`. An embedded comment would change the report bytes and invalidate the hash the decision binds to ([DR-TRL-D21](../../docs/decisions/DR-TRL-D21.md)).
4. **Status basis is projected, not re-derived.** A queue item cites the assurance claim whose `status_basis` it projects (`basis_kind` plus `assurance_claim_id`) and does not restate the full basis object owned by [THEMIS-EVIDENCE-001](../evidence/themis-evidence-package.md); the full basis remains authoritative in the evidence package.
5. **Registry self-validation shares the finding record.** The `TCTL-REG-*` rules use the same finding record and the same closed rule ID enum as the report checks, so that one validator output shape covers both and no second checker tool is created (D-20, D-28).

## 13. Compatibility and revision history

This artifact is version 0.0.1 and its record schema version is 1.0. It adds no MUST rule to the owning specifications that changes an existing decision row, decision value or decision status, and it changes no assurance status. It does not modify `spec/translation/themis-translation-spec.md`.

| Version | Date | Change |
|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication: report record `themis.translation_report.v1`, review comment record `themis.review_comment.v1`, review decision record `themis.review_decision.v1`, the closed TCTL rule ID set, the closed workflow transition enum, the semantic diff partition, validation rules `TRP-VR-01` to `TRP-VR-20`, conformance IDs `TRP-01` to `TRP-16` and three schema-valid example records. |
