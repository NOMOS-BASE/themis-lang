# Themis Translation Specification

**Document ID:** THEMIS-TRANSLATION-SPEC-001
**Version:** 0.10.0
**Status:** Normative translator and human-review baseline
**Date:** 29 December 2026
**Authority:** Human-facing semantic projections and review reports

This specification is written in English. TCTL (§8) applies to all human-facing technical material produced under this specification; the specification text itself follows TCTL terminology rules where practicable.

## 0. Purpose

The Themis Translation System converts machine-native program semantics and assurance evidence into human-reviewable reports.

The purpose is not to translate source syntax into prose. The purpose is to explain what a program is established to do, what authority it has, what resources it uses, how it can fail and what remains unknown.

Human reviewers are not required to read or understand ANS source. They MUST be able to inspect material behavior through reports whose claims are traceable to canonical semantic facts and assurance evidence.

A translator is not a verifier, compiler, policy engine or source of truth.

## 1. Normative terms

- MUST / MUST NOT: mandatory.
- SHOULD / SHOULD NOT: recommended; deviations require rationale.
- MAY: optional.
- Semantic fact: a fact extracted from canonical TIR by a trusted semantic query.
- Assurance claim: a typed claim and status supplied by the Assurance System [THEMIS-ASSURANCE-SPEC-001 §4].
- Translation claim: a human-facing statement mapped to semantic facts and assurance evidence.
- Coverage: the part of the program and behavior represented by a report.
- Omission: a known fact or behavior not included in a report.
- Unknown: information not established by source semantics, verifier or runtime evidence.
- Translator profile: a report-specific schema and policy.

This specification references, and does not redefine, the authority of the Language Design Specification, the Architecture Specification and the Assurance Specification. Assurance status values are defined solely by [THEMIS-ASSURANCE-SPEC-001 §4]. TIR, semantic query, source revision and `tir_hash` are defined by the Language Design Specification and the Architecture Specification; this specification only requires the translator to record and preserve them.

## 2. Core rules

1. All translator profiles MUST consume the same canonical TIR semantics and assurance package.
2. A translator MUST NOT parse ANS as its semantic authority.
3. A translator MUST NOT invent behavior, infer undeclared capabilities or assume missing contracts.
4. Every material statement MUST map to semantic fact IDs or assurance claim IDs.
5. Every confidence statement MUST preserve the underlying assurance status.
6. Missing evidence MUST be shown as unknown when material.
7. Every report MUST identify source revision, TIR hash, assurance package, tool versions and report coverage.
8. Translator output MUST be read-only.
9. Natural-language generation MUST be constrained by a typed intermediate report schema.
10. A report MUST fail validation if a claim lacks required semantic or evidence references.

## 3. Trust model

```text
Canonical TIR
     |
     v
Semantic Query Service
     |
     +------ Assurance Package
     |              |
     v              v
Typed Fact Set + Typed Evidence Set
              |
              v
       Translator Profile
              |
              v
       Structured Report IR
              |
              v
       TCTL Validator
              |
              v
       Claim and Coverage Validator
              |
              v
       Human Review Report
```

A language model MAY produce wording from typed facts and evidence only on the optional non-authoritative paraphrase path; it MUST NOT run in the authoritative path. It MUST NOT:
- Add a fact that is not in the input.
- Change a claim status.
- Convert a test result into a proof.
- Hide an assumption or unknown.
- Drop a material failure path.
- State that a permission is absent if capability analysis is incomplete.
- Claim complete coverage when semantic query coverage is partial.

The final report MUST have a deterministic structure even if natural-language phrasing varies. A canonical structured report MUST be retained. Where a language model produces wording, the canonical structured report remains the authoritative artifact; rendered sentences MUST anchor to the claim IDs they express (§5.4).

In V1 the canonical translator is a deterministic renderer from the structured report IR using versioned templates (`template_id`, `template_version`) (D-24, record [DR-TRL-D24](../../docs/decisions/DR-TRL-D24.md)); no language model is in the authoritative path. Every rendered sentence carries `claim_ids` and `template_id`, and identical inputs produce an equal `report_content_hash` (§12). The optional language model paraphrase is a separate, non-authoritative rendering anchored to `claim_ids` with `model_config_hash`, gated by TCTL and claim validators, and disabled by default; it never replaces the canonical structured report or the deterministic rendering. A model MUST NOT be used on the authoritative path.

## 4. Translator profiles

All profiles share the same semantic source and evidence model. They differ only in selection, grouping and explanation rules. Each profile MUST define a `required_sections` list with stable `section_id` values for every topic it must explain. A report that omits a required section is invalid.

### 4.1 Human Review Translator

Must explain:
- Program and module purpose.
- Inputs and outputs.
- Main control and data flows.
- State changes.
- External interactions.
- Failure paths.
- Dependencies.
- Important assumptions and unknowns.
- Changes since the previously reviewed revision.

### 4.2 Security Translator

Must explain:
- Required and granted capabilities.
- Trust boundaries.
- External inputs and outputs.
- Authentication and authorization paths.
- Data sensitivity labels.
- Secrets access.
- Network and filesystem access.
- Trusted components.
- Attack surface and isolation boundaries.
- Unverified dependencies and assumptions.

It MUST distinguish absence of a capability from incomplete analysis.

### 4.3 Performance Translator

Must explain:
- Allocation classes and lifetimes.
- Peak and bounded memory where known.
- CPU/GPU/NPU execution placement where represented.
- Synchronization and data movement.
- Algorithmic complexity when established.
- Hot paths and profiling evidence.
- Resource limits and contention.
- Estimated versus measured performance.

It MUST label estimates, static bounds and measured observations separately.

### 4.4 Architecture Translator

Must explain:
- Module and service boundaries.
- Dependency graph.
- Public interfaces and ABI.
- Data ownership and flow.
- Execution topology.
- Dynamic loading and replacement behavior.
- Coupling and change impact.
- External system dependencies.

### 4.5 Compliance Translator

Must explain:
- Applicable declared policies.
- Data categories and processing operations.
- Retention and deletion behavior when specified.
- Access and authority paths.
- Audit events.
- Policy controls and evidence.
- Gaps, assumptions and non-applicable rules.

It MUST NOT assert legal compliance solely from source semantics. Legal or organizational conclusions require an identified policy and competent review.

### 4.6 Debug Translator

Must explain:
- Runtime trace and event sequence.
- Error and termination paths.
- Failed invariants and check IDs.
- Relevant state transitions.
- Resource acquisition and release.
- Causal links supported by trace evidence.
- Missing trace coverage.

It MUST distinguish observed runtime events from inferred causal hypotheses.

## 5. Claim schema

Every report claim MUST use a structured record with at least the following required fields:

```json
{
  "claim_id": "claim_...",
  "report_id": "report_...",
  "schema_version": "0.1",
  "profile": "security",
  "subject_id": "symbol_...",
  "statement": "The function requires filesystem read authority.",
  "claim_kind": "proven_static",
  "assurance_status": "proven_static",
  "assurance_claim_ids": ["assurance_claim_..."],
  "semantic_fact_ids": ["fact_..."],
  "evidence_ids": ["evidence_..."],
  "assumption_ids": [],
  "coverage": {
    "status": "complete",
    "scope_hash": "sha256:...",
    "included": ["symbol_..."],
    "excluded": [],
    "unresolved_dependencies": [],
    "uncovered_paths": []
  },
  "limitations": [],
  "source_revision": "revision_...",
  "tir_hash": "sha256:..."
}
```

Optional fields SHOULD include: `claim_title`, `severity`, `subject_display`, `source_span`, `render_unit_ids`.

`claim_kind` MUST take one of the claim classes defined in §6: `proven_static`, `checked_static`, `checked_runtime`, `tested`, `assumed`, `unknown`, `rejected`, `not_applicable`, or `policy_decision`. `coverage.status` MUST be one of `complete`, `partial`, `unknown` or `not_applicable`. `limitations` elements MUST be structured objects with `id` and `text`.

Referential integrity: every ID in `semantic_fact_ids`, `assurance_claim_ids`, `evidence_ids` and `assumption_ids` MUST resolve through the semantic query service or assurance package. A dangling ID MUST make the report invalid. `assurance_claim_ids` MUST be distinct from `semantic_fact_ids`.

Serialization is fixed by D-19 in §5.2. The schema and required fields are normative. Every claim record carries explicit `schema_version` and `canonicalization_version` plus a stable schema identifier referenced in §12.

### 5.1 Structured report envelope

Every report MUST be a structured record with at least:
- `report_id`, `report_schema_version`, `profile`, `scope`.
- `source_revision`, `tir_hash`, `assurance_package_id`, `assurance_package_hash`.
- `sections`: an ordered list of `{section_id, title, claim_ids}`.
- `claims`: the claim records of §5.
- `assumptions`: referenced assumption records.
- `coverage_summary`.
- `summary`: counts by assurance status, domain, severity and coverage, presented before the detail (D-22, record [DR-TRL-D22](../../docs/decisions/DR-TRL-D22.md)).
- `total_claim_count` and `omitted_claim_count` on the report and on every rendered page and header.
- Pagination view fields `page_size`, `cursor` and `ordering`: a view over the canonical structured report only; a claim limit or pagination never removes a material claim from the canonical report, and rendered summaries and pages reference claims by `claim_ids`.
- `large_report_threshold`: the configured claim count above which a large-report warning is emitted and an explicit deeper-report or show-all request is required before full expansion; the warning is emitted, not a silent truncation.
- `provenance` (§12).
- `validation`: `{status, findings[]}` and `invalid_reason` when invalid.
- `generation_status`: one of `generated`, `partial`, `failed` or `invalid`.

The envelope is the canonical structured report retained under §12.

### 5.2 Canonical JSON serialization profile (D-19)

One shared serialization profile per RFC 8785 (JCS) applies to every structured JSON artifact in the specification set: claim, report, TCTL finding, diff, review, promotion policy and promotion decision record. Encoding is UTF-8 without BOM, with deterministic property order (property names sorted by UTF-16 code units) and no insignificant whitespace.

Input MUST be the I-JSON subset of RFC 7493: duplicate keys and non-I-JSON input are rejected at parse time and never coerced (NaN, Infinity, integers outside the IEEE 754 binary64 safe integer range and lone surrogates are rejected).

Every artifact carries `schema_version` and `canonicalization_version` with profile identifier `jcs-rfc8785-1`; a missing or unsupported version is invalid. A different canonicalization profile requires a new identifier and a decision record.

Hashes over JSON artifacts are the `{canonicalization_version, hash_algorithm, digest}` record of [THEMIS-ARCH-LANG-001 §7.2] computed over canonical bytes only (SHA-256 default, BLAKE3 allowed); a bare digest is not accepted and hashes from different version tuples MUST NOT be compared.

Schema evolution is strict: any field addition or removal bumps `schema_version`, optional additive fields are not exempt, every schema is closed-world and unknown fields MUST be rejected at validation, an unknown `schema_version` is rejected, and a profile change changes `canonicalization_version` for every artifact and invalidates earlier hashes.

Alignment with D-01 (record [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)): TIR is hashed as deterministic CBOR per [THEMIS-ARCH-LANG-001 §7.2]. The JCS projection of TIR is review-only and never hashed or accepted as canonical TIR. A JSON artifact records `tir_hash` as the versioned record of §7.2 without substituting a JCS hash; the two encodings share the record shape but have separate canonicalization-version namespaces and MUST NOT be compared across.

### 5.3 Evidence retrieval state vocabulary (D-23)

Evidence retrieval uses three exact states: `present`, `unretrievable` and `absent`. `present` means the evidence record exists, the artifact is fetched and its digest equals the recorded `output_digest`; `present` is a retrieval fact, not a validation. `unretrievable` means the evidence record exists but a hash-verified artifact cannot be fetched now (unavailable store, timeout, transport or access error, or a fetched artifact whose digest mismatches `output_digest`). `absent` means no evidence record exists for the referenced evidence identifier.

Each evidence record and report evidence projection carries `retrieval_status` (the exact enum) and `retrieval_attempt` with `attempted_at` (timestamp with time zone and clock source), `error_class` (stable enum; `none` when present; `storage_unavailable`, `timeout`, `access_denied`, `transport_error` or `integrity_mismatch` for `unretrievable`) and `retry_after` (null for `absent`). `absent` has no fetch attempt: `retrieval_attempt` is null.

Both non-present states block promotion when mandatory under [THEMIS-ASSURANCE-SPEC-001 §17] and MUST NOT be reported as validated, as a pass or as `present`. An `unretrievable` item MUST NOT be reported as `absent`, and an `absent` item MUST NOT be reported as `unretrievable`. Retry follows `retry_after`; after the retry limit an unretrievable mandatory item stays unretrievable and blocking, never flipping to absent.

Evidence health (`valid`, `incomplete`, `invalidated`, `unretrievable`) and `retrieval_status` are separate fields and separate vocabularies from the eight assurance statuses of [THEMIS-ASSURANCE-SPEC-001 §4] and the staleness states (`fresh`, `stale`, `invalidated`, `unverified`) of [THEMIS-ASSURANCE-SPEC-001 §16]; a translator or policy report MUST keep claim assurance status, evidence staleness state and retrieval status as separate fields and MUST NOT reuse an assurance status value as retrieval status or evidence health.

| Retrieval status | Report wording | Policy outcome (mandatory / not mandatory) |
|---|---|---|
| `present` | The evidence record exists and its artifact hash is verified. | Determined by the existing mandate rules / determined by the existing mandate rules |
| `unretrievable` | The evidence record exists but its artifact cannot be retrieved. | `block` / `unknown` |
| `absent` | No evidence record exists. | `block` / `unknown` |

## 6. Claim classes and wording

The report MUST distinguish these claim classes:
- Proven static fact (`proven_static`).
- Static analysis result (`checked_static`).
- Runtime-checked condition (`checked_runtime`).
- Test observation (`tested`).
- Explicit assumption (`assumed`).
- Unknown or incomplete analysis (`unknown`).
- Policy decision (not an assurance status; a declared policy outcome; the claim class code is `claim_kind = "policy_decision"`).
- Rejected obligation (`rejected`).
- Not-applicable property (`not_applicable`).

The last two classes are representations of the corresponding Assurance Specification statuses and MUST NOT be merged into another class. `rejected` MUST be worded as a failed obligation, not as an error observed by the translator. `not_applicable` MUST cite the documented rule that makes the property inapplicable.

Allowed assurance statuses are defined by [THEMIS-ASSURANCE-SPEC-001 §4]. The translator MUST NOT invent additional status values.

Examples:
- Proven static: "The verifier established that this module declares no network effect within the analyzed call graph."
- Static analysis: "The static analysis found no network operation in the analyzed scope."
- Runtime checked: "The program checks the path before opening the file."
- Tested: "The test suite observed successful completion for the listed test inputs."
- Assumed: "This report assumes that the operating system enforces the declared file permissions."
- Unknown: "The dependency call graph is incomplete. Network access cannot be ruled out."
- Rejected: "The verifier rejected the mandatory memory-safety obligation for this function."
- Not applicable: "The concurrency rule does not apply under the documented single-threaded execution rule."
- Policy decision: "Deployment is blocked because required dependency provenance evidence is missing."

The translator MUST NOT shorten these statements into a stronger claim.

## 7. Coverage and completeness

Every report MUST contain:
- Included modules and symbols.
- Excluded modules and symbols.
- Unresolved dependencies.
- Analysis boundaries.
- Unavailable metadata.
- Uncovered control-flow paths.
- Missing or stale evidence.
- Report generation status.

Coverage MUST be machine-readable (§5), including `coverage.status`, `scope_hash`, included and excluded scopes, unresolved dependencies and uncovered paths. A report MUST NOT use "complete" unless the semantic query and assurance package both declare complete coverage for the requested scope, expressed as `coverage.status = "complete"` with a matching `scope_hash`; the validator MUST reject a "complete" claim without that evidence.

Material omissions MUST be listed explicitly. Evidence retrieval uses the three-state vocabulary of §5.3 (D-23, record [DR-TRL-D23](../../docs/decisions/DR-TRL-D23.md)); both `unretrievable` and `absent` evidence is reported as unknown or unavailable and never as validated; an unretrievable item is never reported as absent; both block promotion when mandatory.

## 8. TCTL: Themis Controlled Technical Language

TCTL is the controlled language standard for all human-facing Themis technical material. It is inspired by ASD-STE100 and adapted for software semantics, assurance and audit.

TCTL does not constrain ANS syntax. It constrains explanations, specifications, diagnostics, reports, operational instructions and review messages.

### 8.1 Writing rules

- Use one canonical term for one concept.
- Use short, direct sentences.
- Identify the actor and action where relevant.
- State conditions and outcomes explicitly.
- Avoid ambiguous pronouns.
- Avoid unsupported adjectives such as "safe", "secure", "fast" or "complete".
- Distinguish fact, estimate, assumption, test observation and proof.
- Distinguish proof, static analysis, runtime check, test, assumption and unknown; do not collapse one into another.
- Use stable identifiers for claims, evidence, modules and operations.
- State the scope and boundary of every assurance claim.
- Do not hide exceptions or failure paths.
- Do not convert an unknown into a negative claim.
- Do not state a policy conclusion as a semantic fact.

### 8.2 Terminology registry (D-20)

The project MUST maintain a versioned machine-readable registry at the fixed path `spec/tctl/terminology-registry.json`. The registry is owned by this specification, THEMIS-TRANSLATION-SPEC-001 §8.2 and §15 (D-20, record [DR-TRL-D20](../../docs/decisions/DR-TRL-D20.md)). The registry artifact records its own location (`path`), owner (`owner`), identifier (`registry_id`), version (`schema_version`), update date (`updated`), changelog array (`changelog`) and term array (`terms`).

Each term record MUST carry:
- Canonical term.
- Stable term ID.
- Definition.
- Allowed variants.
- Prohibited ambiguous terms.
- Related terms.
- Example usage.
- Version and deprecation state: `status` (`active` or `deprecated`), `since` and, for a deprecated term, `deprecated_since`.

Terms such as `proven`, `verified`, `tested`, `assumed`, `unknown`, `capability`, `effect`, `ownership`, `borrow`, `region`, `runtime check` and `promotion` MUST have stable definitions. Reports record the registry path, `registry_id` and `schema_version` and reference them by that provenance (§12).

**Versioning.** `schema_version` follows the house rule of [THEMIS-VERSION-001 §5.1]:

- A term addition, an errata correction or an editorial clarification increments PATCH: `0.y.z` becomes `0.y.(z+1)`.
- A change to the meaning (definition) of an existing term, a deprecation or a removal of a term increments MINOR: `0.y.z` becomes `0.(y+1).0`. A removed term ID and canonical term MUST NOT be reused with a different meaning.
- Every `schema_version` change adds one entry to the registry `changelog` array with `schema_version`, `date`, `change_class` and `summary`; a `schema_version` change without a matching changelog entry is invalid.
- A deprecated term remains in the registry with `status` set to `deprecated` and `deprecated_since` set to the `schema_version` that deprecated it; it is never deleted in place. A deprecated term is an error in a new report (§8.3). Removal follows the deprecation rule of [THEMIS-VERSION-001 §8.2].
- The earlier proposal that adding a term increments MINOR conflicted with [THEMIS-VERSION-001 §5.1] (a compatible addition increments PATCH). The conflict is resolved in favour of §5.1: term addition, errata and editorial clarification are PATCH; meaning change, deprecation and removal are MINOR. D-20 record [DR-TRL-D20](../../docs/decisions/DR-TRL-D20.md) records the resolution, and [THEMIS-VERSION-001 §5.1] is unchanged because it already states the compatible-addition rule.

**Validator test in CI.** The registry MUST be validated mechanically: the file parses as JSON, `path`, `owner`, `registry_id`, `schema_version`, `updated`, `changelog` and `terms` are present, each `term_id` is unique, every term has the required fields and a `status` of `active` or `deprecated`, a deprecated term carries `deprecated_since`, and `schema_version` has a matching changelog entry. The validator fixtures (`TCTL-V01` to `TCTL-V10`, D-20 record) run inside the existing `docs-check` CI workflow by extending `scripts/check-docs.py` or the TCTL validator when the translator implementation exists; no second checker tool is created (D-28).

### 8.3 TCTL validation

Mechanical checks produce errors. The validator MUST check, as errors, at least:
- Registry terms: unknown or deprecated terms.
- Banned terms.
- Status wording: unsupported assurance wording.
- Missing claim/evidence references.
- Coverage declarations: missing coverage declarations.
- Missing assumptions and limitations.
- Unsupported statements of completeness.
- Inconsistent names and identifiers.
- Report/source revision mismatch.

Checks that cannot be decided mechanically, including ambiguous requirements where detectable and other wording checks, MUST be reported as warnings and NEVER as errors (D-24, record [DR-TRL-D24](../../docs/decisions/DR-TRL-D24.md)). A mechanical check decision is deterministic; an undecidable wording check does not block a report as an error.

TCTL validation MUST NOT rewrite technical meaning. If a sentence cannot be expressed within the controlled vocabulary without loss, the report MUST preserve the technical term and register it.

### 8.4 TCTL finding schema

Every validation finding MUST be a structured record with at least:
- `rule_id`: stable validator rule identifier.
- `severity`: `error` or `warning`.
- `target_claim_id` or section location.
- `term_id` and `registry_version` for terminology findings.
- `message_id` and human-readable message.
- `location`: sentence or field range where detected.

A report with any `error` finding MUST be marked invalid.

## 9. Semantic mapping

Every translator profile MUST define deterministic queries over TIR for its required facts.

The mapping specification MUST identify:
- TIR operations and attributes consumed.
- Semantic fact IDs emitted.
- Relationships traversed.
- Coverage rules.
- Unknown conditions.
- Evidence dependencies.
- Version compatibility.

LLM prompts are not semantic mapping specifications. Mapping rules must be executable and testable independently of the language model.

## 10. Change and diff reports

A translator MUST support revision-to-revision comparison.

A change report MUST distinguish:
- Textual source change.
- TIR structural change.
- Observable semantic change.
- Contract change.
- Capability/effect change.
- Resource behavior change.
- Assurance status change.
- Test evidence change.
- Translator wording-only change.

A wording-only change MUST NOT be presented as a program behavior change.

Each diff entry MUST be structured with at least: `entry_id`, `change_kind` (the enum above), `subject_id`, `before_claim_id` and `after_claim_id` where applicable, `semantic_equivalent` (boolean), and evidence IDs added or removed. A `wording_only` entry MUST set `semantic_equivalent = true` and MUST NOT change the behavior-change presentation.

## 11. Security and adversarial behavior

Translator inputs MUST be treated as untrusted data, including comments, names, string literals, test output and external error messages.

The translator MUST resist prompt injection contained in source strings, comments, metadata and logs. Such content is data, not instructions.

The translator MUST NOT have write authority over source, TIR, assurance evidence or deployment policy.

Rendered report output MUST escape untrusted strings so that source content cannot inject markup or terminal control sequences into the review interface.

A compromised translator MUST NOT be able to:
- Change assurance status.
- Alter evidence.
- Suppress mandatory findings.
- Authorize promotion.
- Modify code.
- Forge provenance.

## 12. Report reproducibility and provenance

Each report MUST identify:
- Source revision and hash.
- TIR schema and hash.
- Assurance package ID and hash; assurance package signature where present.
- Assurance package and evidence staleness state.
- Semantic query version.
- Translator profile and version.
- TCTL registry path, `registry_id` and `schema_version` (§8.2), and validator version.
- Report schema version and `report_content_hash`.
- Generation timestamp with time zone and clock source.
- Coverage summary.

`report_content_hash` is the versioned record `{canonicalization_version, hash_algorithm, digest}` computed over the JCS canonical bytes (§5.2) of the structured report after removing `generation_timestamp` and any member of the reserved `rendering_metadata` object (non-deterministic rendering metadata: render timestamps, host, duration and ephemeral renderer runtime data). All semantic fields, claims, evidence references, section ordering, schema and canonicalization versions, provenance versions, `template_id` and `model_config_hash` remain included. Excluded members are removed before canonicalization. Two generations from identical inputs MUST have equal `report_content_hash`.

A canonical structured report MUST be retained. Natural-language renderings MUST be reproducible from the structured report and versioned templates or model configuration where feasible. Each rendered sentence MUST carry `claim_ids` and `template_id`; the optional paraphrase path additionally carries `model_config_hash`.

- Report evidence projections carry `retrieval_status` and `retrieval_attempt` per §5.3.

### 12.1 Deterministic renderer and optional paraphrase (D-24)

In V1 the canonical translator is a deterministic renderer from the structured report IR using versioned templates (`template_id`, `template_version`) (D-24, record [DR-TRL-D24](../../docs/decisions/DR-TRL-D24.md)); no language model runs in the authoritative path. Every rendered sentence carries `claim_ids` and `template_id`. Identical inputs produce an equal `report_content_hash`, and deterministic rendering adds no timestamp or rendering metadata to the hash.

The optional LLM paraphrase is a separate, non-authoritative rendering, anchored to `claim_ids`, carrying `model_config_hash`, gated by TCTL and claim validators, and disabled by default. It never replaces the canonical structured report or the deterministic rendering and is not hashed as the authoritative report.

## 13. Human review workflow

A reviewer MUST be able to:
1. Select a report profile and scope.
2. Read the report and its limitations.
3. Navigate from a claim to semantic facts and evidence.
4. Compare the report with the prior reviewed revision.
5. Record a review decision against the exact revision.
6. Request a deeper report or evidence expansion.

A review decision MUST be separate from translator output. The translator MUST NOT represent silence or report generation as approval.

The review unit is the claim (D-21, record [DR-TRL-D21](../../docs/decisions/DR-TRL-D21.md)). A review decision references `claim_ids`, `report_content_hash` and `source_revision`; `reviewed_report_hash` stays bound to `report_content_hash`. Report-level approval is an aggregate of per-claim decisions and exists only when every material claim in the reviewed report has a current per-claim decision of `approved`; a `rejected` or `changes_requested` decision blocks report approval. The aggregate is computed and is not a substitute for the per-claim records.

A new revision reopens ONLY claims whose proposition or statement, assurance status (`claim_kind` or `assurance_status`), evidence references, `tir_hash` or `report_content_hash` changed; unchanged claims keep their prior decision and carry a pointer `prior_review_id` (the prior `review_id`) with the prior decision preserved. Reopening is a NEW decision record with a new `review_id`, never an edit of an existing record; prior review records are immutable and append-only.

Every review decision MUST record reviewer identity (`reviewer_id`), producer identity (translator or producer identity and version) and `rationale`. Generation or reviewer silence is NEVER approval; the absence of a review decision is not `approved` and MUST NOT be aggregated as approval.

A review decision MUST be a separate artifact containing at least:
- `review_id`, `review_schema_version`, `reviewer_id`, `producer_id`.
- `claim_ids`, `report_content_hash` and `source_revision`; `reviewed_report_hash` bound to `report_content_hash`.
- `decision`: one of `approved`, `rejected`, `changes_requested`, `deeper_evidence_requested`.
- `rationale` and `decided_at`.
- `prior_review_id` where applicable.

## 14. Conformance and acceptance

A conforming V1 Translation System MUST demonstrate:
1. All profiles consume canonical TIR-derived facts.
2. All material claims map to semantic fact or assurance claim IDs, and every referenced ID resolves; dangling IDs make the report invalid.
3. Assurance statuses are preserved exactly, tested over all statuses defined by [THEMIS-ASSURANCE-SPEC-001 §4].
4. Unknowns, assumptions and coverage gaps are visible.
5. The translator cannot mutate source, TIR, evidence or policy.
6. Prompt injection in source data does not alter translator behavior.
7. TCTL validation rejects unsupported claims; mechanical TCTL checks are errors and undecidable wording checks are warnings only.
8. Reports are revision-bound, reproducible and rendered by a deterministic renderer from versioned templates; summary-first report views omit no material claim from the canonical report.
9. Semantic diffs are separated from textual diffs.
10. Translator output is never treated as verification evidence.
11. Human review decisions are separately recorded per claim as append-only records bound to `report_content_hash` and `source_revision`; report approval is an aggregate of per-claim decisions; a new revision reopens only changed claims and unchanged claims carry `prior_review_id`.
12. Positive, negative, adversarial and regression tests pass.

A report that fails validation MUST be marked invalid and MUST NOT be presented as a trusted review artifact.

## 15. Open decisions and limitations

The following items remain OPEN and do not alter the normative rules above:
- Definition and canonicalization of `tir_hash` and `source_revision` are owned by the Language Design Specification and the Architecture Specification; this specification records them by reference.
- D-19 (record [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)), D-20 (record [DR-TRL-D20](../../docs/decisions/DR-TRL-D20.md)), D-21 (record [DR-TRL-D21](../../docs/decisions/DR-TRL-D21.md)), D-22 (record [DR-TRL-D22](../../docs/decisions/DR-TRL-D22.md)), D-23 (record [DR-TRL-D23](../../docs/decisions/DR-TRL-D23.md)) and D-24 (record [DR-TRL-D24](../../docs/decisions/DR-TRL-D24.md)) are DECIDED and no longer OPEN: D-19 fixes the canonical JSON serialization profile (§5.2); D-20 fixes the TCTL terminology registry path `spec/tctl/terminology-registry.json`, owner, versioning under THEMIS-VERSION-001 §5.1, changelog, deprecation state and validator test (§8.2); D-23 fixes the three-state evidence retrieval vocabulary (§5.3); D-21 fixes the claim-level review unit and claim-scoped reopening (§13); D-22 fixes the summary-first report with stable pagination over the canonical report (§5.1); D-24 fixes the deterministic renderer and mechanical TCTL validation (§3, §8.3, §12).
- Validation responsibility for resolving referenced IDs is assigned to the claim and coverage validator (§7); any change requires a documented decision.
- No translation decision remains OPEN in [THEMIS-INDEX-001 §3].

## 16. Revision history

- 0.0.1 — 29 December 2026: Initial SemVer baseline: versions reset to 0.0.1 under Semantic Versioning 2.0.0; file names drop the version suffix; no decision changed.
- 0.0.2 — 29 December 2026: PATCH: version header aligned to the 0.0.2 release set; no content change.
- 0.0.18 — 29 December 2026: PATCH: closed D-19 (canonical JSON profile, §5.2) and D-23 (three-state evidence retrieval, §5.3); updated §5, §7, §12 and §15; aligned the version to the 0.0.18 release set.
- 0.0.20 — 29 December 2026: PATCH: closed D-21 (claim-level review unit, §13), D-22 (summary-first report, §5.1) and D-24 (deterministic renderer and mechanical TCTL, §3, §8.3, §12, §14); updated §14 items 7, 8 and 11; updated §15; aligned the version to the 0.0.20 release set.
- 0.0.21 — 29 December 2026: PATCH: closed D-20 (TCTL terminology registry path, owner, versioning, changelog, deprecation and validator test, §8.2); updated §12 provenance and §15; aligned the version to the 0.0.21 release set.
- 0.0.22 — 30 December 2026: PATCH: version header aligned to the 0.0.22 release set; no content change (grammar decision O-01/L-05 recorded in the Language Design Specification).
- 0.0.23 — 30 December 2026: PATCH: version header aligned to the 0.0.23 release set; no content change (identifier naming policy O-02 and string literal escape form O-03 recorded in the Language Design Specification and the grammar artifact).
- 0.0.24 — 30 December 2026: PATCH: version header aligned to the 0.0.24 release set; no content change (SYN-NESTING-DEPTH diagnostic template recorded in the grammar artifact diagnostics registry).
- 0.0.25 — 30 December 2026: PATCH: version header aligned to the 0.0.25 release set; no content change (canonical format prose errata in the grammar artifact).
- 0.0.26 — 30 December 2026: PATCH: version header aligned to the 0.0.26 release set; no content change (diagnostics schema and code registry companion artifact published under `spec/diagnostics/`, record DR-LDS-D12).
- 0.0.27 — 30 December 2026: PATCH: version header aligned to the 0.0.27 release set; no content change (TIR schema companion artifact published under `spec/tir/` at schema version 0.0.2 and canonical form version 0.0.2, THEMIS-TIR-SCHEMA-001).
- 0.0.28 — 30 December 2026: PATCH: version header aligned to the 0.0.28 release set; no content change (TIR schema companion artifact republished under `spec/tir/` at schema version 0.0.3 and canonical form version 0.0.3, THEMIS-TIR-SCHEMA-001).
- 0.0.29 — 30 December 2026: PATCH: version header aligned to the 0.0.29 release set; no content change (TIR schema companion artifact republished under `spec/tir/` at schema version 0.0.4 and canonical form version 0.0.4, THEMIS-TIR-SCHEMA-001).
- 0.0.30 — 30 December 2026: PATCH: version header aligned to the 0.0.30 release set; no content change (TIR schema companion artifact republished under `spec/tir/` at schema version 0.0.5 and canonical form version 0.0.5, THEMIS-TIR-SCHEMA-001).
- 0.0.31 — 30 December 2026: PATCH: version header aligned to the 0.0.31 release set; no content change (the Architecture Specification closes OD-03, OD-05, OD-09, OD-10 and OD-11 to match records DR-LDS-D04, DR-LDS-O14, DR-ARCH-D11, DR-LDS-O13 and DR-LDS-D12).
- 0.0.32 — 30 December 2026: PATCH: version header aligned to the 0.0.32 release set; no content change (the Architecture Specification closes D-29 by record DR-ARCH-D29).
- 0.0.33 — 30 December 2026: PATCH: version header aligned to the 0.0.33 release set; no content change (the Architecture Specification closes D-30 by record DR-ARCH-D30).
- 0.0.34 — 30 December 2026: PATCH: version header aligned to the 0.0.34 release set; no content change (the Architecture Specification §8.2 links the published bytecode companion artifact THEMIS-BYTECODE-001 under `spec/bytecode/`).
- 0.0.35 — 30 December 2026: PATCH: version header aligned to the 0.0.35 release set; no content change (diagnostics schema 1.1 and diagnostics code registry version 0.0.2 are published under `spec/diagnostics/`).
- 0.0.36 — 30 December 2026: PATCH: version header aligned to the 0.0.36 release set; no content change (the Architecture Specification, Language Design Specification, Versioning Policy and Documentation Index replace the remaining OPEN wording for decided items; no translation decision changed and no translation content changed).
- 0.1.0 — 1 January 2027: MINOR: version header aligned to the 0.1.0 V1 release set (release-set milestone recorded in the change record under THEMIS-VERSION-001 §5.1: all thirteen gates GATE-01 to GATE-13 `Passed`); no content change and no translation decision, rule or conformance ID changed.
- 0.2.0 — 1 January 2027: MINOR: release-set milestone — the consolidated V1.1/V1.2 closure release set (all fifteen gates GATE-01 to GATE-15 `Passed` at revision `4632291`, GATE-15 with declared limitations); version header aligned to 0.2.0; no translation decision, rule, TCTL rule id or conformance ID changed. The translator accepts the TIR 0.0.7/0.0.8/0.0.9 compatibility window at the closure and the recorded translator suite is 51 of 51 cases.
- 0.2.1 — 1 January 2027: PATCH (compatible): release-set alignment for the WP-32 pass-3 verifier closure release set; version header aligned to 0.2.1; no translation decision, rule, TCTL rule id or conformance ID changed; the recorded translator suite is 51 of 51 cases.
- 0.3.0 — 1 January 2027: MINOR (release-set milestone): post-V1 expansion release set; version header aligned to 0.3.0; no translation decision, rule, TCTL rule id or conformance ID changed; the recorded translator suite is 51 of 51 cases and the mutation campaign re-run leaves no surviving mutant.
- 0.4.0 — 2 January 2027: MINOR (release-set milestone): 0.4.0 working release set; version header aligned to 0.4.0; no translation decision, rule, TCTL rule id or conformance ID changed; the recorded translator suite is unchanged and the E14 mutation re-anchor for 0.4.0 is pending final verification.
- 0.5.0 — 2 January 2027: MINOR (release-set milestone): final release set 0.5.0; version header aligned to 0.5.0; no translation decision, rule, TCTL rule id or conformance ID changed; the recorded translator suite is 51 of 51 cases and the E14 mutation campaign is clean at `a6a24bf` (report SHA-256 `f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6`; 275856 ms), re-anchored in [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3.
- 0.6.0 — 2 January 2027: MINOR (release-set milestone): final release set 0.6.0; version header aligned to 0.6.0; no translation decision, rule, TCTL rule id or conformance ID changed; the recorded translator suite is 51 of 51 cases and the E14 mutation campaign is clean at `a46ea4c` (report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`; 311207 ms), re-anchored in [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3.
- 0.7.0 — 2 January 2027: MINOR (release-set milestone): final release set 0.7.0; version header aligned to 0.7.0; no translation decision, rule, TCTL rule id or conformance ID changed; the recorded translator suite is 51 of 51 cases and the E14 mutation campaign is clean at `20decc6` (report SHA-256 `9c3769698672474f5a7e0d36e9e1b36087550af0e3f1e48da37ff078f0102256`; 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 278008 ms: verifier 109994, TCTL 99783, claim mapping 68199), re-anchored in [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3; the independent 0.7.0 audit addendum is pending reviewer at this commit.
- 0.8.0 — 2 January 2027: MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.8.0; version header aligned to 0.8.0; no translation decision, rule, TCTL rule id or conformance ID changed; the translator suite remains 51 of 51 cases from the historical v0.7.0 record and was not rerun for 0.8.0; the Option A C1 subset compiler candidate is not a translation artifact; the independent 0.8.0 audit addendum is pending reviewer at this commit.

- 0.9.0 — 2 January 2027: MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.9.0; version header aligned to 0.9.0; no translation decision, rule, TCTL rule id or conformance ID changed; the translator suite remains 51 of 51 cases from the historical v0.7.0 record and was not rerun for 0.8.0 or 0.9.0; the Option A C1 subset compiler S31 candidate (source code `417d5665`; release baseline `20041874`) and the S32-S36 gap analysis are not translation artifacts; the independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; no full conformance, cargo or E14 mutation rerun occurred after S28; TCB manifests are unchanged; formatting residual declared.

- 0.10.0 — 2 January 2027: MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.10.0; version header aligned to 0.10.0; no translation decision, rule, TCTL rule id or conformance ID changed; the translator suite remains 51 of 51 cases from the historical v0.7.0 record and was not rerun for 0.8.0, 0.9.0 or 0.10.0; the Option A S38 rich compiler candidate (implementation `8536f7a4`; release baseline `d5637c46`; Patch A checker safety; TIR backend stage0/LLVM), the S32-S37 substrate/runner preflight and the refreshed S38 selfhost records at `d5637c46` are not translation artifacts; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; no full conformance, cargo or E14 mutation rerun occurred after S28; TCB manifests are unchanged; formatting residual declared.
