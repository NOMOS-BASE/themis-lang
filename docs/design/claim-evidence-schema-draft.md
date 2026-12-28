# Themis Lang Claim and Evidence Schema Draft

**Status:** Draft design input - not normative; input to D-08, D-17, D-19
**Version:** 0.0.1
**Scope:** Draft JSON record shapes for assurance claims, evidence, assurance packages and promotion decisions.
**Normative owners:** [THEMIS-ASSURANCE-SPEC-001](../../spec/assurance/themis-assurance-spec.md) §4, §4.1, §7, §8, §8.1, §9, §11, §12, §16, §17, §17.1, §18; [THEMIS-TRANSLATION-SPEC-001](../../spec/translation/themis-translation-spec.md) §5 and §5.1; [THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md) §7; [THEMIS-INDEX-001](../../spec/documentation-index.md) §3.4 and §7.
**Draft codes:** `CLM-01` through `CLM-14` (rules and draft decisions in this document).

This document is a draft design input. It is not normative. Where it conflicts with a normative specification, the owning specification governs. It cites [THEMIS-ASSURANCE-SPEC-001 §4] for the eight assurance statuses and does not redefine them. It cites [THEMIS-ASSURANCE-SPEC-001 §16] for staleness states and does not redefine them.

## Purpose and scope

This draft proposes concrete JSON record shapes for the assurance objects that [THEMIS-ASSURANCE-SPEC-001 §7, §8, §8.1, §17.1] require to exist with "machine-readable field names" but without fixing a serialization format.

The draft covers:

- The **claim record** of [THEMIS-ASSURANCE-SPEC-001 §7], including the per-status `status_basis` record of [THEMIS-ASSURANCE-SPEC-001 §4.1].
- The **evidence record** of [THEMIS-ASSURANCE-SPEC-001 §8], including test, mutation and fuzz report extras.
- The **assurance package manifest** of [THEMIS-ASSURANCE-SPEC-001 §8.1].
- The **promotion decision record** (and its policy inputs) of [THEMIS-ASSURANCE-SPEC-001 §17.1].
- Identifier conventions, referential integrity, immutability, and staleness propagation through the evidence dependency graph of [THEMIS-ASSURANCE-SPEC-001 §9].
- A validation rule list that a checker can apply to a package before policy evaluation.

Out of scope: choice of proof logic and proof-object encoding (D-17), final policy language and audit location (D-08), the absolute serialization format and canonical byte-level encoding (D-19, [THEMIS-ARCH-LANG-001 §7]), and per-environment promotion profiles (D-07).

## Relationship to the specifications

| Concern | Authority | This draft does |
|---|---|---|
| Eight assurance statuses and their meanings | [THEMIS-ASSURANCE-SPEC-001 §4] | References the names only; never paraphrases or extends them. |
| Required `status_basis` fields per status | [THEMIS-ASSURANCE-SPEC-001 §4.1] | Gives a JSON object shape for each required field set. |
| Claim field names and semantics | [THEMIS-ASSURANCE-SPEC-001 §7] | Groups them into required, conditional and optional fields. |
| Evidence types, evidence fields, test-report extras | [THEMIS-ASSURANCE-SPEC-001 §8] | Gives a JSON shape and draft `evidence_status` values (`CLM-04`). |
| Package manifest contents | [THEMIS-ASSURANCE-SPEC-001 §8.1], §11 | Adds a manifest envelope with canonicalization and hash fields. |
| Evidence graph, propagation, revocation | [THEMIS-ASSURANCE-SPEC-001 §9], §18 | Adds edge and invalidation fields used for graph queries. |
| Promotion policy and decision record | [THEMIS-ASSURANCE-SPEC-001 §17], §17.1 | Proposes JSON shapes for the policy input subset and the emitted decision. |
| Staleness states `fresh`, `stale`, `invalidated`, `unverified` | [THEMIS-ASSURANCE-SPEC-001 §16] | Reuses these values verbatim on package-level and claim-level freshness fields. |
| Report claim schema and report envelope | [THEMIS-TRANSLATION-SPEC-001 §5], §5.1 | Maps report `assurance_claim_ids` and `assurance_package_hash` onto this schema; adds no report authority. |
| Canonical TIR serialization and hash | [THEMIS-ARCH-LANG-001 §7] | Carries `tir_hash` plus algorithm/version references; does not define the algorithm. |

Authority rules:

- **CLM-01:** This document does not redefine any status, evidence type, obligation, or policy rule from the normative specifications. A reader needing the meaning of a status reads [THEMIS-ASSURANCE-SPEC-001 §4]; a reader needing the required fields reads the cited section.
- **CLM-02:** A field name used here matches the normative field name where the specification gives one (`claim_id`, `status_basis`, `evidence_ids`, `assumption_ids`, `tir_hash`, `producer`, `input_hashes`, `package_id`, `package_version`, `policy_id`, `policy_version`, `decision`). Where the specification names a concept without a field name (for example, the claim type in §7 is called "claim type and domain" and the field `claim_kind` is fixed by [THEMIS-ASSURANCE-SPEC-001 §7]), the specification's field name is used.

Fields of a report claim in [THEMIS-TRANSLATION-SPEC-001 §5] map onto this draft as follows. The report claim schema remains the authority for report records.

| Report claim field ([THEMIS-TRANSLATION-SPEC-001 §5]) | Draft assurance field | Rule |
|---|---|---|
| `claim_id` | `claim_id` | Coincidental name only: the report claim ID is report-scoped and is not an assurance claim ID. |
| `assurance_claim_ids` | `claim_id` | Each entry resolves to a claim in the package named by `assurance_package_id` and `assurance_package_hash`. |
| `statement` | `proposition` | The report wording is a projection; the assurance `proposition` is the exact property. |
| `claim_kind`, `assurance_status` | `status` | Equal to or weaker than the referenced claim's `status`; never stronger. |
| `evidence_ids`, `assumption_ids` | `evidence_ids`, `assumption_ids` | Must be a subset of the referenced claim's references. |
| `source_revision`, `tir_hash` | `source_revision`, `tir_hash` | Must equal the package and claim values. |
| `report_id` (envelope) | - | No assurance field; reports are not evidence. |

## Identifier conventions and referential integrity

Draft prefixes for opaque identifiers:

| Record | Prefix | Example | Stability |
|---|---|---|---|
| Claim | `clm_` | `clm_ms_0007` | Stable for the life of the proposition. |
| Evidence | `evd_` | `evd_0001` | Never reused; a recomputation gets a new ID. |
| Assumption | `asm_` | `asm_os_mem_01` | Stable; changes create a new record. |
| Test run | `tst_` | `tst_prop_0031` | Unique per execution. |
| Runtime check | `rc_` | `rc_bounds_014` | Stable per TIR check site and revision. |
| Obligation | `obl_` | `obl_own_042` | Stable per obligation instance. |
| Applicability rule | `arl_` | `arl_trivial_01` | Stable per rule. |
| Package | `pkg_` | `pkg_v1_0001` | Unique per package revision. |
| Policy | `pol_` | `pol_default_v1` | Unique per policy version. |
| Decision | `dec_` | `dec_0001` | Unique per evaluation. |

**CLM-03 (identifier rules):**

- An identifier is an ASCII string matching `[a-z][a-z0-9_-]{2,63}`.
- Identifiers are opaque. A consumer must not parse semantic meaning from an identifier.
- An identifier is never reused for a different record, even after invalidation.
- `claim_id` is stable across package revisions while the proposition and subject are unchanged; a corrected proposition produces a new `claim_id` and a new package revision ([THEMIS-ASSURANCE-SPEC-001 §7], [THEMIS-ASSURANCE-SPEC-001 §9]).

Referential integrity rules:

- Every ID in `evidence_ids`, `assumption_ids`, `runtime_check_ids`, `test_run_ids`, `rule_id`, `failed_obligation_ids` resolves to a record inside the same assurance package revision ([THEMIS-ASSURANCE-SPEC-001 §7]).
- Dangling references make the package invalid and fail closed at policy evaluation ([THEMIS-ASSURANCE-SPEC-001 §4.1], §7).
- A translated report claim carries `assurance_claim_ids` and `evidence_ids` that resolve into the package named by its `assurance_package_id` and `assurance_package_hash` ([THEMIS-TRANSLATION-SPEC-001 §5], §5.1). Report claims are projections; they are not verification evidence ([THEMIS-ASSURANCE-SPEC-001 §16]).
- Assumption records follow [THEMIS-ASSURANCE-SPEC-001 §12]: `assumption_id`, `owner`, `scope`, `rationale`, `review_trigger`, `dependent_claim_ids`, and acceptance state.

## Claim record

Draft JSON shape for the claim record of [THEMIS-ASSURANCE-SPEC-001 §7]. The table gives each field, its JSON type, its requirement level, and its source.

| # | Field | Type | Required | Source and notes |
|---|---|---|---|---|
| 1 | `claim_id` | string | Required | Stable claim ID (§7). |
| 2 | `claim_kind` | string | Required | Claim type; one of the status names in §4 or `policy_decision` where a report projects a policy outcome ([THEMIS-TRANSLATION-SPEC-001 §6]). |
| 3 | `domain` | string | Required | Verification domain from the list in §6 (for example `memory_ownership`, `type_safety`, `compiler_transformation_preservation`). |
| 4 | `proposition` | string | Required | Exact proposition text; the property, not a summary. |
| 5 | `subject_id` | string | Required | Subject symbol, module, or artifact (§7). |
| 6 | `source_revision` | string | Required | Source revision (§7). |
| 7 | `tir_hash` | string | Required | `sha256:<hex>` over the canonical TIR ([THEMIS-ARCH-LANG-001 §7]). |
| 8 | `tir_hash_algorithm` | string | Required | Name the canonical hash algorithm; bound to `tir_hash` (§7). |
| 9 | `tir_schema_version` | string | Required | TIR schema version bound to `tir_hash` (§7). |
| 10 | `canonicalization_version` | string | Required | Canonicalization version bound to `tir_hash` (§7). |
| 11 | `target_profile` | string | Required | Target profile the claim is stated for (§7). |
| 12 | `status` | string | Required | Exactly one of the eight statuses in §4. No other value is permitted. |
| 13 | `status_basis` | object | Required | The record required by §4.1; shape depends on `status` (see below). Missing or incomplete means `unknown`. |
| 14 | `evidence_ids` | array of string | Required | Evidence references (§7). Empty only when no evidence exists for the status (for example `unknown` or `not_applicable`). |
| 15 | `assumption_ids` | array of string | Required | Assumption references (§7). Empty array allowed. |
| 16 | `runtime_check_ids` | array of string | Conditional | Mandatory when `status` is `checked_runtime`; empty otherwise. |
| 17 | `test_run_ids` | array of string | Conditional | Mandatory when `status` is `tested`; empty otherwise. |
| 18 | `rule_id` | string or null | Conditional | Mandatory when `status` is `not_applicable`; resolves to a documented applicability rule (§4.1, §7). |
| 19 | `failed_obligation_ids` | array of string | Conditional | Mandatory when `status` is `rejected`; empty otherwise. |
| 20 | `scope` | object | Required | Scope the claim holds in. Draft shape: `{"subject_ids": [...], "paths": [...], "note": "..."}`. |
| 21 | `exclusions` | array of string | Required | Explicit exclusions; empty array allowed only with a reason in `scope`. |
| 22 | `producer_id` | string | Required | Identity of the claim producer (§7). |
| 23 | `producer_version` | string | Required | Version of the producing tool (§7). |
| 24 | `created_at` | string | Required | RFC 3339 UTC timestamp (§7). |
| 25 | `validity_conditions` | array of object | Required | Conditions under which the claim stays valid (for example accepted assumption IDs, verifier version, target profile). |
| 26 | `invalidation_triggers` | array of string | Required | Named triggers (§18): at minimum `source_revision_change`, `tir_hash_change`, `verifier_version_change`, `ruleset_change`, `evidence_invalidated`, `assumption_withdrawn`. |
| 27 | `derived_from` | array of object | Optional | Upstream claims and evidence and assumptions the claim was derived from (§9); each entry is `{"kind": "claim|evidence|assumption", "id": "..."}`. |
| 28 | `freshness` | object | Optional | Projection of `freshness_state`, `last_validated_at`, `invalidated_by_event_id` from [THEMIS-ASSURANCE-SPEC-001 §16]. Carried by the assurance engine, not authored by the claim producer. |

`status_basis` JSON object per status, mirroring the required field sets of [THEMIS-ASSURANCE-SPEC-001 §4.1] without adding fields:

| `status` | Required keys inside `status_basis` |
|---|---|
| `proven_static` | `proposition`, `verifier_id`, `verifier_version`, `ruleset_version`, `proof_artifact_id` or `proof_method`, `assumption_ids`, `scope` |
| `checked_static` | `analysis_id`, `analysis_version`, `ruleset_version`, `conservativeness` (boolean) or `precision`, `scope` |
| `checked_runtime` | `runtime_check_ids`, `program_points`, `in_tir` (boolean), `in_final_artifact` |
| `tested` | `test_run_ids`, `test_corpus_id`, `environment_hashes`, `failure_count`, `coverage_ref` where available, `seed` or `replay_ref` where relevant |
| `assumed` | `assumption_ids` |
| `unknown` | `reason_code`, `analysis_scope` |
| `rejected` | `failed_obligation_ids`, `diagnostic_ref` |
| `not_applicable` | `rule_id` |

**CLM-05:** A claim with a missing or incomplete `status_basis` is stored with `status: "unknown"` and `status_basis.reason_code: "missing_status_basis"`. It must not be promoted by policy ([THEMIS-ASSURANCE-SPEC-001 §4.1]).

## Evidence record

Draft JSON shape for the evidence record of [THEMIS-ASSURANCE-SPEC-001 §8]. `evidence_type` takes one of the evidence types listed in §8 (formal proof object, proof-checker result, static analysis result, compiler diagnostic result, translation-validation result, property-based test report, fuzzing report, differential execution report, unit/integration/system test result, runtime check record, runtime trace, benchmark report, dependency attestation, reproducible build record, signature and provenance attestation).

| # | Field | Type | Required | Source and notes |
|---|---|---|---|---|
| 1 | `evidence_id` | string | Required | Unique evidence ID (§8). |
| 2 | `evidence_type` | string | Required | One of the evidence types in §8. |
| 3 | `producer` | object | Required | `{"id": "...", "version": "...", "kind": "tool|person|service"}`; producer identity (§8). |
| 4 | `version` | string | Required | Version of the evidence-producing tool or schema-independent record version (§8). |
| 5 | `input_hashes` | object | Required | Map of input role to hash: source revision, TIR hash, dependency hashes, corpus hash, and upstream evidence digests (§8). |
| 6 | `configuration` | object | Required | Configuration, command line, flags and rule set used (§8). |
| 7 | `output` | object or null | Required | Structured result summary; null allowed only when `output_digest` and an artifact are present. |
| 8 | `output_digest` | string | Required | `sha256:<hex>` of the canonical output payload (§8). |
| 9 | `status` | string | Required | Draft evidence status; see below. |
| 10 | `limitations` | array of object | Required | `[{"id": "lim_...", "text": "..."}]`; empty array allowed. |
| 11 | `artifact_uri` | string or null | Conditional | Required when the artifact is stored outside the record. |
| 12 | `inline_payload` | object or null | Conditional | Required when the artifact is small enough to embed; mutually exclusive with `artifact_uri`. |
| 13 | `artifact_retrievable` | boolean or string | Required | Whether the artifact can be retrieved now; see `CLM-04`. |
| 14 | `signature_ref` | string or object | Required | Provenance attestation reference binding this record to a signer identity (§8, §19). |
| 15 | `created_at` | string | Required | RFC 3339 UTC timestamp. |
| 16 | `test_corpus_id` | string | Conditional | Test report extra: corpus identity (§8). Mandatory for test, fuzz, property and mutation reports. |
| 17 | `coverage` | object | Conditional | Test report extra: coverage information where available; `{"status": "...", "scope_hash": "...", "included": [], "excluded": []}`. |
| 18 | `environment` | object | Conditional | Test report extra: `environment_hashes` for OS, target, runtime and harness. |
| 19 | `seed` | string or number or null | Conditional | Test report extra: seed or replay reference where relevant. |
| 20 | `failure_count` | integer | Conditional | Test report extra: number of failed cases. Mandatory for test-type evidence. |
| 21 | `mutation_score` | object | Conditional | Mutation report extra: `{"score": 0.0, "mutants_generated": 0, "mutants_killed": 0, "operator_set": "..."}` (§8). |
| 22 | `dependencies` | array of object | Optional | Upstream evidence items this record consumes; each `{"kind": "evidence", "id": "..."}`; used to build the dependency graph (§9). |

**CLM-04 (draft evidence status):** This draft proposes `evidence_status` values `valid`, `incomplete`, `invalidated`, and `artifact_unretrievable`. These are draft evidence-record health values. They are not assurance statuses and must not be placed in a claim's `status`. A record with `artifact_retrievable: false` or `status: "artifact_unretrievable"` must be surfaced as an explicit state and must not be reported as absent or as validated ([THEMIS-ASSURANCE-SPEC-001 §8]).

## Assurance package record

Draft JSON shape for the package manifest of [THEMIS-ASSURANCE-SPEC-001 §8.1].

| # | Field | Type | Required | Source and notes |
|---|---|---|---|---|
| 1 | `package_id` | string | Required | Package ID (§8.1). |
| 2 | `package_version` | string | Required | Package version; a new revision increments this value (§8.1). |
| 3 | `package_schema_version` | string | Required | Schema version of this manifest. |
| 4 | `canonicalization_version` | string | Required | Canonical serialization version used to compute `package_hash` (§8.1, [THEMIS-ARCH-LANG-001 §7]). |
| 5 | `source_revision` | string | Required | Source revision the package covers (§8.1). |
| 6 | `tir_hash` | string | Required | TIR hash the package covers (§8.1). |
| 7 | `tir_hash_algorithm` | string | Required | Hash-algorithm reference bound to `tir_hash` (§8.1). |
| 8 | `claims` | array of object | Required | Claim records of this package revision. |
| 9 | `evidence` | array of object | Required | Evidence records of this package revision. |
| 10 | `assumptions` | array of object | Required | Assumption records per §12, each with acceptance state. |
| 11 | `tcb_manifest_hash` | string | Required | Hash of the TCB manifest (§8.1, §11). |
| 12 | `coverage` | object | Required | Package-level coverage: per-domain supported/unsupported state and coverage references ([THEMIS-ASSURANCE-SPEC-001 §6]). |
| 13 | `promotion_relevant_configuration` | object | Required | Configuration that affects policy evaluation (§8.1, §17). |
| 14 | `provenance` | object | Required | `{"attestation_ref": "...", "signer_identity": "...", "signature": "...", "signed_at": "...", "transparency_log_ref": "..."}` (§8.1). |
| 15 | `package_hash` | string | Required | Hash of the canonical serialization of the manifest with `package_hash` excluded (§8.1). |
| 16 | `created_at` | string | Required | RFC 3339 UTC timestamp. |
| 17 | `supersedes` | string or null | Optional | Previous package revision ID this revision corrects. |
| 18 | `freshness_state` | string | Required | One of `fresh`, `stale`, `invalidated`, `unverified` ([THEMIS-ASSURANCE-SPEC-001 §16]). |
| 19 | `last_validated_at` | string | Required | RFC 3339 UTC timestamp of the last validation of the package ([THEMIS-ASSURANCE-SPEC-001 §16]). |
| 20 | `invalidated_by_event_id` | string or null | Required | Event that invalidated the package; null while `freshness_state` is `fresh` or `unverified` ([THEMIS-ASSURANCE-SPEC-001 §16]). |

**CLM-06:** Generating the package twice from identical inputs must produce the same `package_hash` ([THEMIS-ASSURANCE-SPEC-001 §8.1]). The manifest arrays are ordered by ID before hashing.

**CLM-07 (immutability):** A signed package revision is immutable. A correction produces a new `package_version` that either references unchanged records by ID or carries new records with new IDs. An in-place edit of a signed revision is a validation failure (`CLM-12`).

## Promotion decision record

A promotion policy is a versioned machine-readable record ([THEMIS-ASSURANCE-SPEC-001 §17.1]). The draft policy subset below is the minimum input a decision record needs to be evaluated:

| Field | Type | Required | Notes |
|---|---|---|---|
| `policy_id` | string | Required | Stable policy identifier (§17.1). |
| `policy_version` | string | Required | Policy version (§17.1). |
| `assurance_profile` | string | Required | Assurance profile the policy applies to (§17.1). |
| `target_profile` | string | Required | Target profile the policy applies to (§17.1). |
| `required_obligations` | array of object | Required | `{"rule_id": "...", "domain": "...", "minimum_status": "..."}` (§17.1). |
| `accepted_assumption_ids` | array of string | Required | Assumptions explicitly accepted by policy (§17.1). |
| `runtime_check_requirements` | array of object | Required | Required runtime checks and their validation conditions (§17.1). |
| `test_requirements` | array of object | Required | Required tests, corpus, coverage and mutation requirements (§17.1). |
| `vulnerability_sources` | array of string | Required | Vulnerability sources and known exclusions (§17.1). |
| `exclusions` | array of object | Required | Policy-level exclusions with stable `rule_id` values (§17.1). |

Draft JSON shape for the decision record emitted by the policy engine ([THEMIS-ASSURANCE-SPEC-001 §17], §17.1):

| # | Field | Type | Required | Source and notes |
|---|---|---|---|---|
| 1 | `decision_id` | string | Required | Unique decision ID (§17.1). |
| 2 | `policy_id` | string | Required | Policy identifier (§17.1). |
| 3 | `policy_version` | string | Required | Policy version (§17.1). |
| 4 | `assurance_profile` | string | Required | Profile used for evaluation; an unrecognized profile is rejected, never defaulted (§17.2). |
| 5 | `target_profile` | string | Required | Target profile (§17.1). |
| 6 | `source_revision` | string | Required | Subject revision evaluated (§17.1). |
| 7 | `tir_hash` | string | Required | TIR hash evaluated (§17.1). |
| 8 | `artifact_hashes` | object | Required | Map of artifact role to hash (§17.1). |
| 9 | `assurance_package_id` | string | Required | Package evaluated. |
| 10 | `assurance_package_hash` | string | Required | Package hash evaluated (§17.1). |
| 11 | `rule_outcomes` | array of object | Required | One entry per policy rule: `{"rule_id": "...", "outcome": "allow|block", "input_refs": [...]}` (§17.1). |
| 12 | `decision` | string | Required | Overall `allow` or `block`. Any mandatory rule not satisfied yields `block` (§17.1). |
| 13 | `reasons` | array of object | Required | Machine-readable reasons: `{"code": "...", "rule_id": "...", "ref": "..."}`. |
| 14 | `evaluator` | object | Required | `{"id": "...", "version": "..."}` of the policy engine that evaluated the rules. |
| 15 | `timestamp` | string | Required | RFC 3339 UTC timestamp (§17.1). |
| 16 | `explanation_ref` | string | Required | Reference to the human-readable explanation; the explanation is a translator projection, not the decision authority (§17). |

**CLM-08:** `decision` is derived only from `rule_outcomes` and the policy rules. A human-readable explanation never changes, extends or overrides a `block` outcome ([THEMIS-ASSURANCE-SPEC-001 §17]).

**CLM-09 (default V1 policy inputs):** Policy evaluation blocks on any mandatory `rejected` claim, any mandatory `unknown` claim, missing required runtime checks, failed required tests, unaccepted assumptions, or stale or unsigned evidence ([THEMIS-ASSURANCE-SPEC-001 §17]).

## Immutability, staleness, and revocation

Rules for the evidence dependency graph of [THEMIS-ASSURANCE-SPEC-001 §9]:

- **CLM-10 (graph shape):** Evidence items form a directed acyclic graph. Edges come from `dependencies` on evidence records and from `derived_from` on claims. A cycle is rejected as invalid input; validation must not accept a cyclic graph ([THEMIS-ASSURANCE-SPEC-001 §9]).
- **CLM-11 (propagation):** When an evidence item is invalidated, every claim that transitively depends on it becomes stale. Revalidation recomputes the dependent claims; a dependent claim is never silently kept with its prior status and freshness `fresh` ([THEMIS-ASSURANCE-SPEC-001 §9]).
- **CLM-12 (revocation):** A promotion decision whose `assurance_package_hash` refers to a package that contains invalidated evidence, or that has become stale, must be revoked. Revocation emits a new decision record with `decision: "block"` and a `reasons` entry with `code: "evidence_invalidated"` ([THEMIS-ASSURANCE-SPEC-001 §9]).
- **CLM-13 (trigger set):** Invalidation triggers include at minimum source revision change, TIR hash change, verifier version or ruleset change, evidence invalidation, and assumption withdrawal ([THEMIS-ASSURANCE-SPEC-001 §18]). A claim names the triggers that apply in `invalidation_triggers`.
- **Queries the fields support:** which claims depend on a verifier version (`status_basis.verifier_version`, `producer.version`), which modules rely on an assumption (`assumption_ids`, `dependent_claim_ids`), which report statements are affected by a source change (`assurance_claim_ids`, `source_revision`), and which promotion decisions must be revoked after evidence invalidation (`assurance_package_hash`, `rule_outcomes.input_refs`).

## JSON examples

The examples below are illustrative, syntactically valid JSON documents that use the field names in the tables above.

### Example: tested claim record

```json
{
  "claim_id": "clm_mem_0007",
  "claim_kind": "tested",
  "domain": "memory_ownership",
  "proposition": "Every loan returned by module buffer_pass is released before the module returns.",
  "subject_id": "sym_buffer_pass_loans",
  "source_revision": "git:9f2c1ab7e4d0",
  "tir_hash": "sha256:4a6f0c2e9b1d7a53c8e0f4b6d2a19c7e5b3f8a0d6c2e4b1f9a7d5c3e0b8f6a2d1",
  "tir_hash_algorithm": "sha256",
  "tir_schema_version": "0.1",
  "canonicalization_version": "tir-canon-v0.1",
  "target_profile": "aarch64-macos",
  "status": "tested",
  "status_basis": {
    "test_run_ids": ["tst_prop_0031", "tst_prop_0032"],
    "test_corpus_id": "corpus_loans_v3",
    "environment_hashes": {
      "os": "sha256:0b1c...",
      "runtime": "sha256:7d2e...",
      "harness": "sha256:c3f4..."
    },
    "failure_count": 0,
    "coverage_ref": "evd_cover_0009",
    "seed": "seed=20261229-01"
  },
  "evidence_ids": ["evd_0001", "evd_cover_0009"],
  "assumption_ids": ["asm_os_mem_01"],
  "runtime_check_ids": [],
  "test_run_ids": ["tst_prop_0031", "tst_prop_0032"],
  "rule_id": null,
  "failed_obligation_ids": [],
  "scope": {
    "subject_ids": ["sym_buffer_pass_loans"],
    "paths": ["modules/buffer_pass.tm"],
    "note": "Public entry points of the module only."
  },
  "exclusions": ["Unsafe blocks inside the module are excluded and covered by claim clm_mem_0008."],
  "producer_id": "producer.suite.loans",
  "producer_version": "1.4.0",
  "created_at": "2026-12-29T04:10:00Z",
  "validity_conditions": [
    {"kind": "assumption", "ref": "asm_os_mem_01", "state": "accepted"},
    {"kind": "source_revision", "value": "git:9f2c1ab7e4d0"},
    {"kind": "target_profile", "value": "aarch64-macos"}
  ],
  "invalidation_triggers": [
    "source_revision_change",
    "tir_hash_change",
    "evidence_invalidated",
    "assumption_withdrawn"
  ],
  "derived_from": [
    {"kind": "evidence", "id": "evd_0001"},
    {"kind": "assumption", "id": "asm_os_mem_01"}
  ],
  "freshness": {
    "freshness_state": "fresh",
    "last_validated_at": "2026-12-29T04:10:05Z",
    "invalidated_by_event_id": null
  }
}
```

### Example: property-based test evidence record

```json
{
  "evidence_id": "evd_0001",
  "evidence_type": "property_based_test_report",
  "producer": {"id": "tool.themis.test.harness", "version": "0.3.2", "kind": "tool"},
  "version": "1",
  "input_hashes": {
    "source_revision": "git:9f2c1ab7e4d0",
    "tir_hash": "sha256:4a6f0c2e9b1d7a53c8e0f4b6d2a19c7e5b3f8a0d6c2e4b1f9a7d5c3e0b8f6a2d1",
    "test_corpus": "sha256:91aa3c7d0b5e2f48c6a9d1e3f7b2c4a8d0e6f2b4c8a0d6e2f4b6c8a0d2e4f6"
  },
  "configuration": {
    "command": "themis test --suite loans --property ownership.release_before_return --runs 10000",
    "ruleset_version": "rules-tests-0.1",
    "flags": ["--deterministic"]
  },
  "output": {
    "cases_executed": 10000,
    "cases_failed": 0,
    "counterexamples": []
  },
  "output_digest": "sha256:2c8b1e4f6a0d3c5e7b9f1a2c4e6b8d0f2a4c6e8b0d2f4a6c8e0b2d4f6a8c0e2b4",
  "status": "valid",
  "limitations": [
    {"id": "lim_01", "text": "Generated inputs sample the declared type domain; they do not enumerate it."}
  ],
  "artifact_uri": "s3://assurance-artifacts/evd_0001.json",
  "inline_payload": null,
  "artifact_retrievable": true,
  "signature_ref": "attest:sha256:5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6f",
  "created_at": "2026-12-29T04:10:03Z",
  "test_corpus_id": "corpus_loans_v3",
  "coverage": {
    "status": "partial",
    "scope_hash": "sha256:0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e",
    "included": ["sym_buffer_pass_loans", "sym_buffer_pass_acquire"],
    "excluded": ["sym_buffer_pass_internal_drop"]
  },
  "environment": {
    "environment_hashes": {
      "os": "sha256:0b1c...",
      "runtime": "sha256:7d2e...",
      "harness": "sha256:c3f4..."
    }
  },
  "seed": "seed=20261229-01",
  "failure_count": 0,
  "dependencies": []
}
```

### Example: assurance package manifest

```json
{
  "package_id": "pkg_v1_0001",
  "package_version": "1.0.0",
  "package_schema_version": "0.1",
  "canonicalization_version": "clm-canon-v0.1",
  "source_revision": "git:9f2c1ab7e4d0",
  "tir_hash": "sha256:4a6f0c2e9b1d7a53c8e0f4b6d2a19c7e5b3f8a0d6c2e4b1f9a7d5c3e0b8f6a2d1",
  "tir_hash_algorithm": "sha256",
  "claims": [
    {
      "claim_id": "clm_mem_0007",
      "claim_kind": "tested",
      "domain": "memory_ownership",
      "status": "tested",
      "status_basis": {"test_run_ids": ["tst_prop_0031"], "test_corpus_id": "corpus_loans_v3"},
      "evidence_ids": ["evd_0001"],
      "assumption_ids": ["asm_os_mem_01"]
    }
  ],
  "evidence": [
    {
      "evidence_id": "evd_0001",
      "evidence_type": "property_based_test_report",
      "output_digest": "sha256:2c8b1e4f6a0d3c5e7b9f1a2c4e6b8d0f2a4c6e8b0d2f4a6c8e0b2d4f6a8c0e2b4",
      "status": "valid",
      "artifact_retrievable": true
    }
  ],
  "assumptions": [
    {
      "assumption_id": "asm_os_mem_01",
      "owner": "assurance-team",
      "scope": "Allocator behavior of the supported OS profile on aarch64-macos.",
      "rationale": "Allocator implementation is outside the verified TCB boundary.",
      "review_trigger": "2027-06-30",
      "dependent_claim_ids": ["clm_mem_0007"],
      "acceptance_state": "accepted"
    }
  ],
  "tcb_manifest_hash": "sha256:6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6f",
  "coverage": {
    "domains": [
      {"domain": "memory_ownership", "supported": true, "claim_ids": ["clm_mem_0007"]},
      {"domain": "concurrency_data_race_safety", "supported": false, "claim_ids": []}
    ]
  },
  "promotion_relevant_configuration": {
    "assurance_profile": "default",
    "target_profile": "aarch64-macos",
    "verifier_version": "0.1.0",
    "ruleset_version": "rules-0.1"
  },
  "provenance": {
    "attestation_ref": "attest:sha256:1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b",
    "signer_identity": "assurance-root@themis",
    "signature": "sig:base64:MEUCIQD...",
    "signed_at": "2026-12-29T04:15:00Z",
    "transparency_log_ref": "log:sha256:8a9b0c1d..."
  },
  "package_hash": "sha256:3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c",
  "created_at": "2026-12-29T04:15:00Z",
  "supersedes": null,
  "freshness_state": "fresh",
  "last_validated_at": "2026-12-29T04:15:00Z",
  "invalidated_by_event_id": null
}
```

### Example: promotion decision record

```json
{
  "decision_id": "dec_0001",
  "policy_id": "pol_default_v1",
  "policy_version": "1.0.0",
  "assurance_profile": "default",
  "target_profile": "aarch64-macos",
  "source_revision": "git:9f2c1ab7e4d0",
  "tir_hash": "sha256:4a6f0c2e9b1d7a53c8e0f4b6d2a19c7e5b3f8a0d6c2e4b1f9a7d5c3e0b8f6a2d1",
  "artifact_hashes": {
    "binary": "sha256:d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e2",
    "source_bundle": "sha256:e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3"
  },
  "assurance_package_id": "pkg_v1_0001",
  "assurance_package_hash": "sha256:3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c",
  "rule_outcomes": [
    {
      "rule_id": "pol_default_v1.provenance.signed_package",
      "outcome": "allow",
      "input_refs": ["pkg_v1_0001"]
    },
    {
      "rule_id": "pol_default_v1.domain.memory_ownership.minimum_status",
      "outcome": "allow",
      "input_refs": ["clm_mem_0007"]
    },
    {
      "rule_id": "pol_default_v1.domain.compiler_transformation_preservation.minimum_status",
      "outcome": "block",
      "input_refs": ["clm_xform_0003"]
    }
  ],
  "decision": "block",
  "reasons": [
    {
      "code": "mandatory_status_below_minimum",
      "rule_id": "pol_default_v1.domain.compiler_transformation_preservation.minimum_status",
      "ref": "clm_xform_0003"
    }
  ],
  "evaluator": {"id": "tool.themis.policy.engine", "version": "0.2.0"},
  "timestamp": "2026-12-29T04:20:00Z",
  "explanation_ref": "explain:dec_0001.md"
}
```

## Validation rules

A package checker applies these rules before policy evaluation. A rule violation makes the package invalid and fails closed.

- **VR-01 - Parseability:** Each record parses as JSON and carries `schema_version` or an equivalent version field. Duplicate keys are a violation.
- **VR-02 - Required fields:** Every required field in the claim, evidence, package and decision tables is present and non-null. Unknown fields are rejected when the schema disallows extensions.
- **VR-03 - Status domain:** `status` is one of the eight statuses in [THEMIS-ASSURANCE-SPEC-001 §4]. No other value is accepted.
- **VR-04 - Status basis:** `status_basis` contains every field required for that status by [THEMIS-ASSURANCE-SPEC-001 §4.1]. A missing or incomplete basis is normalized to `status: "unknown"` with `reason_code: "missing_status_basis"`.
- **VR-05 - Conditional references:** `runtime_check_ids` is non-empty when and only when `status` is `checked_runtime`; `test_run_ids` when and only when `status` is `tested`; `rule_id` is present when `status` is `not_applicable`; `failed_obligation_ids` is non-empty when `status` is `rejected`.
- **VR-06 - Referential integrity:** Every ID in `evidence_ids`, `assumption_ids`, `runtime_check_ids`, `test_run_ids`, `rule_id`, `failed_obligation_ids`, `derived_from` and `dependencies` resolves inside the same package revision. A dangling ID makes the package invalid.
- **VR-07 - Acyclic graph:** The evidence and derivation graph has no directed cycle. A cyclic graph is rejected as invalid input.
- **VR-08 - Artifact visibility:** `artifact_uri` and `inline_payload` are mutually exclusive, and `artifact_retrievable` is always present. A non-retrievable artifact is reported as `artifact_unretrievable`, never omitted and never reported as validated.
- **VR-09 - Test evidence discipline:** Test-type evidence carries `test_corpus_id`, `environment`, `failure_count`, and `seed` or a replay reference where relevant. Mutation evidence carries `mutation_score` with `mutants_generated` and `mutants_killed`. No test evidence is reported with a claim status stronger than `tested`.
- **VR-10 - Hash binding:** `tir_hash`, `tir_hash_algorithm`, `tir_schema_version` and `canonicalization_version` are present together on every claim and on the package. `output_digest` matches the canonical output payload. `package_hash` recomputes to the stored value when the manifest is re-serialized under the declared `canonicalization_version`.
- **VR-11 - Timestamps and IDs:** Timestamps are RFC 3339 UTC strings; identifiers match `[a-z][a-z0-9_-]{2,63}` and are unique within their namespace and package revision.
- **VR-12 - Immutability:** Reusing an existing `claim_id` or `evidence_id` with different content in a newer package revision is a violation. Corrections use new IDs and a new `package_version`.
- **VR-13 - Staleness propagation:** Invalidation of an evidence item marks every transitively dependent claim stale. A claim with stale, invalidated, or unverified freshness does not satisfy a mandatory policy obligation.
- **VR-14 - Promotion decision soundness:** `decision` is `block` whenever any mandatory `rule_outcomes` entry is `block`, or when any mandatory claim is `rejected`, `unknown`, stale or unsigned, or when a required assumption is not accepted, or when the `assurance_profile` is unrecognized. `reasons` is non-empty whenever `decision` is `block`. A decision that relies on invalidated evidence is revoked.
- **VR-15 - Report projection:** A report claim's `assurance_claim_ids` resolve to claims in the package identified by `assurance_package_id` and `assurance_package_hash` ([THEMIS-TRANSLATION-SPEC-001 §5], §5.1). A report claim's `assurance_status` is equal to or weaker than the referenced assurance claim's `status`. A report is never accepted as verification evidence.

## Open items for the project owner

The following questions need an owner decision before this draft becomes part of a normative schema or an implementation decision.

- **CLM-Q-01 (serialization format, D-19):** Is JSON with a declared canonicalization profile the chosen serialization for claims, evidence, packages and decisions, or does the project require a binary or content-addressed encoding? This draft assumes canonicalized JSON but does not fix the canonicalization algorithm, which belongs to [THEMIS-ARCH-LANG-001 §7].
- **CLM-Q-02 (proof object shape, D-17):** Which proof logic and proof-object encoding fills `status_basis.proof_artifact_id` and `status_basis.proof_method` for `proven_static`? This draft leaves both as opaque references.
- **CLM-Q-03 (policy schema, D-08):** Should the policy record be embedded in the same JSON schema family as the decision record, and where should policy versions and decision audit records be stored?
- **CLM-Q-04 (evidence status vocabulary):** Are the draft evidence health values `valid`, `incomplete`, `invalidated`, `artifact_unretrievable` acceptable, or should evidence health be expressed only through the four staleness states of [THEMIS-ASSURANCE-SPEC-001 §16] plus `artifact_retrievable`? The owner must confirm that no evidence health value can be confused with an assurance status.
- **CLM-Q-05 (identifier stability):** Must `claim_id` stay stable across package revisions when the proposition is unchanged, or must every package revision mint new claim IDs and keep a `supersedes_claim_id` link? This draft chooses stability with new IDs on correction; the owner should confirm.
- **CLM-Q-06 (schema versioning and compatibility):** What compatibility rule applies when a new field is added to these records: additive optional fields without a version bump, or a strict version bump for every schema change?
- **CLM-Q-07 (mutation threshold field, D-15):** The mutation report carries `mutants_generated`, `mutants_killed` and `score`. The pass threshold is not defined here and is tracked under D-15; the owner should decide whether the threshold lives in the policy record or in the evidence record.
