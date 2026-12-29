# DR-TRL-D20 — TCTL terminology registry path, owner, versioning and deprecation

```text
Record ID: DR-TRL-D20
Decision ID: D-20
Owning specification: THEMIS-TRANSLATION-SPEC-001 §8.2, §12, §15; THEMIS-VERSION-001 §5.1
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the registry moves from `spec/tctl/terminology-registry.json`, if a bump rule under THEMIS-VERSION-001 §5.1 changes, if the validator cannot be wired into the existing docs-check CI workflow without a second tool, or if a term's meaning must change or be removed.
```

## Decision

Status change: OPEN -> DECIDED.

- **Fixed path.** The TCTL terminology registry lives at `spec/tctl/terminology-registry.json`, the file that already exists and that the Documentation Index §1.1 records. The registry carries a `path` field naming its own location; a registry at any other path does not satisfy THEMIS-TRANSLATION-SPEC-001 §8.2.
- **Owner.** The registry is owned by THEMIS-TRANSLATION-SPEC-001 §8.2 and §15. Changes to the registry artifact are Translation Specification changes and require the Translation Specification revision and the release-set bump to move together (THEMIS-INDEX-001 §6).
- **Bump rule under the house rule.** `schema_version` follows THEMIS-VERSION-001 §5.1 without an exception:
  - a term addition, an errata correction or an editorial clarification is a compatible addition and increments PATCH (`0.y.z` -> `0.y.(z+1)`);
  - a change to the meaning (definition) of an existing term, a deprecation or a removal of a term increments MINOR (`0.y.z` -> `0.(y+1).0`); a removed term ID and canonical term are not reused with a different meaning.
- **Conflict resolved in favour of §5.1.** Earlier terminology proposal Q-TCTL-02 stated "add term = MINOR", which conflicted with THEMIS-VERSION-001 §5.1 ("a compatible addition increments PATCH"). This record resolves the conflict in favour of §5.1: term addition = PATCH; meaning change, deprecation and removal = MINOR. THEMIS-TRANSLATION-SPEC-001 §8.2 and §15 now state the §5.1 rule and point to this record; THEMIS-VERSION-001 §5.1 needed no wording change because it already stated the compatible-addition rule, and its §4 row records the closure and the registry path and owner. No other document states the superseded rule.
- **Changelog in the registry.** Every `schema_version` change adds one entry to the top-level `changelog` array of the registry with `schema_version`, `date`, `change_class` and `summary`. A `schema_version` change without a matching changelog entry is invalid. The top-level `path` field and `changelog` array added by this decision change no term and are a compatible addition, so `schema_version` increments PATCH from 0.0.1 to 0.0.2; the term set (50 active terms) and every definition are unchanged.
- **Deprecated terms kept in place.** A deprecated term stays in `terms` with `status` set to `deprecated` and `deprecated_since` set to the `schema_version` that deprecated it. It is never deleted in place; a deprecated term is an error in a new report and is reported as a mechanical error by the validator. Removal follows the deprecation rule of THEMIS-VERSION-001 §8.2.
- **Validator test in CI.** The registry is validated mechanically: JSON parse, required top-level fields (`registry_id`, `path`, `owner`, `schema_version`, `updated`, `changelog`, `terms`), unique stable `term_id`, required term fields, `status` in `{active, deprecated}`, `deprecated_since` on a deprecated term, and a changelog entry for `schema_version`. The validator fixtures run inside the existing `docs-check` CI workflow by extending `scripts/check-docs.py` or the TCTL validator when the translator implementation exists. No second checker tool is created (D-28, record DR-IDX-D28).

The owning specification THEMIS-TRANSLATION-SPEC-001 §8.2, §12 and §15, THEMIS-VERSION-001 §4, the Index §1.1 and §3 row and §7, the open decisions plan row D-20 and the registry artifact (`schema_version` 0.0.2, `path`, `changelog`) are updated in the same change record.

## Alternatives

- **A1 — Add a term with a MINOR bump as Q-TCTL-02 proposed.** Trade-off: treats a new term as a feature level, but it conflicts with THEMIS-VERSION-001 §5.1 which classifies a backward-compatible addition as PATCH, and it would leave two bump rules for one artifact so the next bump would be ambiguous and could increment MINOR without the incompatible change §5.1 requires. Rejected; the §5.1 rule applies unchanged (add = PATCH, meaning change/deprecation/removal = MINOR).
- **A2 — Keep the registry unversioned.** Trade-off: no bump or changelog bookkeeping, but a terminology finding could not record the `registry_version` required by §8.4, a report could not record the registry version required by §12, and a definition change would be undetectable. Rejected; the registry keeps `schema_version` with a changelog entry per change.
- **A3 — Convert the registry to YAML.** Trade-off: more readable line-based diffs, but the existing artifact `spec/tctl/terminology-registry.json` is already published and referenced by the Documentation Index and the feature roadmap, the specification set already fixes JSON and JCS for structured artifacts (D-19), and the conversion would be an incompatible format change with no validator benefit. Rejected; the registry stays JSON at `spec/tctl/terminology-registry.json`.
- **A4 — Keep both bump rules and only document the conflict.** Trade-off: no document rewrite, but two contradictory rules remain in the normative set and a contributor cannot classify the next registry change; the matrix requires one rule chosen and both documents edited. Rejected; one rule (§5.1) is chosen and both documents state it.
- **A5 — Delete a deprecated term from the registry.** Trade-off: smaller registry, but deleting a term loses the record of why wording is prohibited and makes reuse of the same term with a new meaning possible; old reports also lose the explanation of their terminology finding. Rejected; a deprecated term stays with `status: deprecated` and `deprecated_since`.
- **A6 — Build a separate registry validator tool and CI job.** Trade-off: independent checker, but D-28 fixes `scripts/check-docs.py` as the single documentation checker, a second tool would duplicate the tracked-file, link and CI plumbing and would drift from the existing `docs-check` workflow. Rejected; the registry validator fixtures extend the existing checker or the TCTL validator in the same `docs-check` workflow.
- **A7 — Changelog in a separate file beside the registry.** Trade-off: keeps the registry payload compact, but a separate file is one more path to keep in step with the registry and the Index does not yet list it. Rejected; the changelog is the top-level `changelog` array of the registry.

## Test corpus

- Registry parse fixture `TCTL-V01`: `spec/tctl/terminology-registry.json` parses as JSON at the fixed path and is a tracked file.
- Required-fields fixture `TCTL-V02`: top-level `registry_id`, `path`, `owner`, `schema_version`, `updated`, `changelog` and `terms` are present, and `path` equals `spec/tctl/terminology-registry.json`.
- Bump and changelog fixtures `TCTL-V03` and `TCTL-V10`: `schema_version` matches `0.y.z` and has a matching changelog entry; a `schema_version` change without a matching entry is rejected.
- Term-field fixtures `TCTL-V04` and `TCTL-V05`: `term_id` values are unique and stable, every term carries the required fields, and an active term carries `status: active` with `since`.
- Deprecation fixtures `TCTL-V06` and `TCTL-V09`: a deprecated term without `deprecated_since` is rejected; a deprecated term stays in `terms` with `status: deprecated` and `deprecated_since` set to the deprecating `schema_version`; a removed or reused term ID is rejected and a deprecated term is an error in a new report.
- Bump-classification fixtures `TCTL-V07` and `TCTL-V08`: a term addition or errata with a PATCH bump is accepted; a term addition without a bump is rejected; a meaning change, deprecation or removal carrying only a PATCH bump is rejected and requires MINOR.
- Bump frequency sample: the bump history in the registry `changelog` is the sample; this closure gives the first data point (0.0.1 -> 0.0.2, PATCH for a compatible field addition, 0.0.2). Bump frequency is measured after 3 to 5 further bumps.
- Commands: `python3 -c "import json; json.load(open('spec/tctl/terminology-registry.json'))"`, `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`. The `TCTL-V*` fixtures run inside the `docs-check` CI workflow once the translator or extended checker exists; the existing documentation checks pass in this change.

## Agent task benchmark

`not_applicable`.

Reason: D-20 is a documentation and governance decision fixing a registry path, owner, versioning and deprecation convention; it has no source-facing effect on programs agents author, as recorded in the not_applicable group for documentation and governance decisions in the decision recommendation matrix §3.2. The evidence used instead is the validator fixture set `TCTL-V01` to `TCTL-V10`, the registry changelog bump sample, the decision structure and storage convention of DR-IDX-D18 and the documentation consistency checker DR-IDX-D28.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none.
- Translator: registry validation rules (`TCTL-V01` to `TCTL-V10`) and the existing `registry_version` binding on terminology findings (§8.4) and reports (§12).
- Documentation and fixtures: registry `path` and `changelog` fields, the Translation Specification §8.2, §12 and §15, the Versioning Policy §4, the Index rows and the decision record.
- CI: no new tool or job; the validator fixtures extend `scripts/check-docs.py` or run through the translator validator in the existing `docs-check` workflow.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the registry path `spec/tctl/terminology-registry.json`, its owner THEMIS-TRANSLATION-SPEC-001 §8.2/§15, the `schema_version` bump rule under THEMIS-VERSION-001 §5.1, the registry `changelog` entry per bump, the `status`/`deprecated_since` deprecation state, and the single chosen rule for term addition versus meaning change.
- Observation: the registry file parses as JSON at the fixed path with 50 active terms, `schema_version` 0.0.2 and two changelog entries matching 0.0.1 and 0.0.2; the Translation Specification states the §5.1 rule and points to this record; the Versioning Policy §5.1 already states that a compatible addition increments PATCH and its §4 row records the closure; `python3 scripts/check-docs.py` reports 10/10 rules passed, 0 failed, 0 warnings and `--self-test` passes.
- Static analysis: because one rule is chosen and stated in both the Translation Specification and the Versioning Policy, a registry change has exactly one bump class and cannot simultaneously be PATCH and MINOR; because every `schema_version` change requires a matching changelog entry, an unrecorded bump is detected; because a deprecated term stays with `deprecated_since` and is reported as an error in a new report, deprecation does not silently lose the term's history and does not silently accept old wording; because the path is fixed and recorded in the registry and in the Index, a registry at another path is rejected; because the validator extends the existing checker, there is one documentation check and no duplicate tool to drift.
- Assumptions: the 50 terms and their definitions are the 0.0.1 baseline and do not change in this closure; the registry validator fixtures run when the translator or the extended checker exists; THEMIS-VERSION-001 §5.1 remains the house rule for `0.y.z` artifacts per DR-IDX-D26.
- Failure modes controlled: two conflicting bump rules for one artifact; MINOR increment without an incompatible change; a term added with no version bump; a `schema_version` change with no changelog entry; a deprecated term deleted in place or reused with a new meaning; a registry placed at an undocumented path; a duplicate checker tool.

## Evidence link

- [Semantic Versioning 2.0.0](https://semver.org/) — version number format and the `0.y.z` initial-development position.
- [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/) — changelog entries and deprecation, removal and breaking-change recording.
- [ASD-STE100 Simplified Technical English](https://www.asd-ste100.org/) — controlled terminology basis for TCTL.
- [RFC 8259: The JavaScript Object Notation (JSON) Data Interchange Format](https://www.rfc-editor.org/rfc/rfc8259) — the registry file format.
- The [terminology registry](../../spec/tctl/terminology-registry.json); the [Translation Specification](../../spec/translation/themis-translation-spec.md) §8.2, §8.4, §12 and §15; the [Versioning Policy](../../spec/compatibility/versioning-policy.md) §4, §5.1 and §8.2; decision records [DR-IDX-D26](DR-IDX-D26.md), [DR-IDX-D28](DR-IDX-D28.md), [DR-TRL-D19](DR-TRL-D19.md) and [DR-TRL-D24](DR-TRL-D24.md); the [open decisions plan](../plan/open-decisions.md) §1; the [documentation index](../../spec/documentation-index.md) §1.1 and §3; and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-20. The decision unblocks the Stage E exit criterion on the TCTL terminology registry and the Translation Specification §8.2 registry requirement. The `TCTL-V*` fixtures remain to be run inside the `docs-check` CI workflow once the translator or the extended checker exists.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.
