# DR-TRL-D24 — Deterministic canonical renderer with versioned templates and mechanical TCTL validation

```text
Record ID: DR-TRL-D24
Decision ID: D-24
Owning specification: THEMIS-TRANSLATION-SPEC-001 §3, §8.3, §12, §14, §15
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if template coverage prevents a required section from being rendered, if a reviewer study demands LLM wording, or if mechanical TCTL checks cannot be decided deterministically.
```

## Decision

Status change: OPEN -> DECIDED.

- **Deterministic canonical translator.** In V1 the canonical translator is a deterministic renderer from the structured report IR using versioned templates (`template_id`, `template_version`). No LLM runs in the authoritative path.
- **Sentence provenance.** Every rendered sentence carries `claim_ids` and `template_id`.
- **Deterministic hash.** Identical inputs produce an equal `report_content_hash`; rendering is deterministic and no timestamp or rendering metadata enters the hash.
- **Optional paraphrase is non-authoritative.** An optional LLM paraphrase is a separate, non-authoritative rendering, anchored to `claim_ids`, carrying `model_config_hash`, gated by TCTL and claim validators, and DISABLED BY DEFAULT. It never replaces the canonical structured report or the deterministic rendering and is not hashed as the authoritative report.
- **Mechanical TCTL validation.** TCTL validation is limited to mechanical checks: registry terms (unknown or deprecated terms), banned terms, status wording, missing references and coverage declarations. Mechanical checks produce errors; checks that cannot be decided mechanically produce warnings only and are never errors.
- **No authoritative model path.** A model may produce wording only on the optional non-authoritative paraphrase path; no model output is accepted as the canonical report, as an assurance status or as evidence.

The owning specification THEMIS-TRANSLATION-SPEC-001 §3, §8.3, §12, §14 and §15, the Index §3 row D-24 and the open decisions plan row D-24 are updated in the same change record.

## Alternatives

- **A1 — LLM-generated report as the canonical artifact.** Trade-off: natural wording with no template authoring, but model confabulation would enter the authoritative review artifact and identical inputs could yield different report content. Rejected; the canonical path is a deterministic renderer.
- **A2 — LLM wording with no deterministic renderer.** Trade-off: one rendering path to build, but no reproducible authoritative output exists and validation depends on model behavior. Rejected; a deterministic renderer is required and any LLM wording is optional and non-authoritative.
- **A3 — Multiple models in V1.** Trade-off: broader wording coverage, but model selection multiplies configuration, cost and validation surface before the deterministic baseline exists. Rejected; V1 fixes the deterministic renderer and keeps any model path optional and disabled by default.
- **A4 — Full semantic TCTL judgement by an LLM.** Trade-off: catches subtle wording issues, but the verdict is non-deterministic and cannot be reproduced or audited mechanically. Rejected; TCTL validation is limited to mechanical checks and undecidable checks are warnings.
- **A5 — Undecidable wording checks as errors.** Trade-off: strict enforcement, but a check that cannot be decided mechanically would block valid reports unpredictably. Rejected; only mechanical checks produce errors and undecidable checks produce warnings.
- **A6 — Unversioned templates.** Trade-off: no template version bookkeeping, but a template change silently changes rendered wording and provenance cannot identify which template produced a sentence. Rejected; templates carry `template_id` and `template_version` and every sentence carries `template_id`.
- **A7 — Hard-coded renderer strings without templates.** Trade-off: simpler renderer, but required sections cannot be selected, versioned or audited per profile. Rejected; the renderer uses versioned templates that cover every required section.
- **A8 — Optional LLM paraphrase enabled by default.** Trade-off: reviewers see model phrasing without opting in, but non-authoritative text would be the default view and model cost and risk apply to every report. Rejected; the paraphrase path is disabled by default.

## Test corpus

- Deterministic-renderer fixtures where identical inputs yield identical rendered bytes and equal `report_content_hash` with different timestamps and rendering metadata.
- Template fixtures asserting `template_id` and `template_version` on templates and `claim_ids` plus `template_id` on every rendered sentence.
- Template-coverage fixture asserting a required section that no template covers is rejected.
- Negative fixtures for an LLM in the authoritative path, unversioned templates and timestamped or rendering-metadata fields in `report_content_hash`.
- Optional-paraphrase fixtures: disabled by default; separate and non-authoritative rendering; anchored to `claim_ids` with `model_config_hash`; gated by TCTL and claim validators; never hashed as the authoritative report.
- TCTL fixtures: registry unknown or deprecated terms, banned terms, status wording, missing references and coverage declarations produce errors; undecidable wording checks produce warnings only.
- Conformance test IDs: `REN-01` deterministic rendered output for identical inputs, `REN-02` equal `report_content_hash` for identical inputs, `REN-03` sentence carries `claim_ids`, `REN-04` sentence carries `template_id`, `REN-05` templates carry `template_id` and `template_version`, `REN-06` optional paraphrase disabled by default, `REN-07` paraphrase is non-authoritative and never replaces the canonical report, `REN-08` paraphrase carries `model_config_hash` and anchors to `claim_ids`, `REN-09` paraphrase is gated by TCTL and claim validators, `REN-10` unknown or deprecated registry term produces an error, `REN-11` banned terms, status wording, missing references and coverage declarations produce errors, `REN-12` undecidable wording check produces a warning, not an error, `REN-13` timestamps and rendering metadata are excluded from `report_content_hash`, `REN-14` no LLM in the authoritative path and uncovered required section rejected.
- Measurements: E21 (deterministic renderer versus LLM paraphrase reviewer comprehension and validator regression) and E23 (review workflow corpus).
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`; the fixture suite runs from the repository root once the translator implementation exists.

## Agent task benchmark

`not_applicable`.

Reason: D-24 fixes an internal assurance, evidence and translation rendering schema and validation policy; it has no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix section 3.2. The evidence used instead is the E21 deterministic renderer versus LLM paraphrase measurement (a reviewer comprehension study, not an agent code benchmark), the E23 review workflow corpus and the D-19 report round-trip fixtures.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none.
- Translator: deterministic renderer with versioned templates and a mechanical TCTL validator; the optional LLM paraphrase path is disabled by default and anchored to `claim_ids` with `model_config_hash`.
- Documentation and fixtures.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the deterministic canonical renderer from the structured report IR using versioned templates, sentence-level `claim_ids` and `template_id` provenance, `report_content_hash` stability, the optional non-authoritative LLM paraphrase path disabled by default, and the split between mechanical TCTL errors and undecidable warnings.
- Observation: the `REN-*` fixtures produce identical rendered bytes and equal `report_content_hash` for identical inputs without timestamps or rendering metadata; templates carry `template_id` and `template_version`; every rendered sentence carries `claim_ids` and `template_id`; the paraphrase path is off by default, carries `model_config_hash` and is never hashed as the authoritative report; mechanical TCTL checks produce errors and undecidable checks produce warnings only.
- Static analysis: because the authoritative path is a deterministic renderer with no LLM, model confabulation cannot enter the canonical report and identical inputs reproduce the same hash; because every sentence carries `claim_ids` and `template_id`, wording is traceable to claims and templates; because the paraphrase path is separate, non-authoritative and disabled by default, it cannot replace the canonical structured report; because only mechanical checks produce errors, the validator verdict is deterministic and undecidable wording cannot block valid reports; because templates are versioned, a template change is identifiable and does not silently alter provenance.
- Assumptions: versioned templates cover every required section of every translator profile; the structured report IR is deterministic; a claim validator exists for the optional paraphrase gate.
- Failure modes controlled: an LLM in the authoritative path; model wording accepted as the canonical report; identical inputs yielding different `report_content_hash` values; a rendered sentence without `claim_ids` or `template_id`; an unversioned template change; an optional paraphrase enabled by default or treated as authoritative; an undecidable wording check blocking a report as an error; an uncovered required section rendered best-effort.

## Evidence link

- [ASD-STE100 Simplified Technical English](https://www.asd-ste100.org/)
- [NIST AI 600-1, Generative AI Profile](https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.600-1.pdf)
- [rustc-dev-guide: Diagnostics](https://rustc-dev-guide.rust-lang.org/diagnostics.html)
- Decision records [DR-TRL-D19](DR-TRL-D19.md), [DR-TRL-D21](DR-TRL-D21.md), [DR-TRL-D23](DR-TRL-D23.md), [DR-ASR-D03](DR-ASR-D03.md), [DR-ASR-D08](DR-ASR-D08.md); the [Translation Specification](../../spec/translation/themis-translation-spec.md) §3, §8.3 and §12; the [open decisions plan](../plan/open-decisions.md) §1; the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-24. The decision unblocks the Stage E exit criterion on deterministic report rendering with mechanical TCTL validation and the Translation §14 item on the deterministic renderer. The `REN-*` fixtures and the E21/E23 measurements remain to be run.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.
