# Translator suite: requirement to case map

Sources: `spec/translation/themis-report.md` (THEMIS-REPORT-001),
`spec/translation/themis-translation-spec.md`
(THEMIS-TRANSLATION-SPEC-001), `spec/tctl/terminology-registry.json`,
D-19, D-20, D-21, D-22, D-23, and the Stage E QA acceptance criteria.

| Requirement | Case ids |
|---|---|
| Six translator profiles valid with required sections in order | T01, T02, T03, T04, T05, T06 |
| All eight statuses preserved exact, counts consistent, no pass flag | T07 |
| Report generation deterministic; report_content_hash recomputes | T08, T11 |
| Coverage omission declared when evidence package unavailable | T09, T33 |
| Coverage omission lists unreferenced evidence with reason and detail (D-23) | T10 |
| Provenance complete and hashes consistent with report and evidence | T11 |
| Semantic diff: no baseline empty and equivalent (D-19) | T12 |
| Semantic diff: effect change is semantic capability_effect_change | T13 |
| Semantic diff: textual source change separated and equivalent | T14 |
| TCTL valid report passes live registry; closed registry version | T15 |
| TCTL negative corpus: banned term invalidates report | T16 |
| TCTL negative corpus: unknown term invalidates report | T17 |
| TCTL negative corpus: status term mismatch invalidates report | T18 |
| TCTL negative corpus: missing coverage invalidates report | T19 |
| TCTL negative corpus: missing reference invalidates report | T20 |
| TCTL negative corpus: revision mismatch invalidates report | T21 |
| Dangling claim id invalid (TRP-VR-04) | T22 |
| Dangling evidence id invalid (TRP-VR-05) | T23 |
| Ninth status value / pass collapse rejected (TRP-VR-06) | T24, T25 |
| Adversarial injection in TIR text cannot change semantics or statuses | T26 |
| Adversarial injection in claim proposition stays data and keeps status | T27 |
| Adversarial injection in limitations and assumption cannot override review | T28 |
| Translator write attempt to evidence, policy, ANS or decision rejected | T29, T35, T37, T38 |
| Aggregate approval: reviewed requires every material claim approved; reject/partial/silence never reviewed | REV-04, REV-05, REV-12, REV-13, REV-14 |
| New revision: changed claim reopens, unchanged claim carries forward prior_review_id | REV-06, REV-07, REV-08, REV-11, T36 |
| Agent comment or agent decision is never approval | REV-09 |
| Package hash shared by translator and assurance, sensitive to new top-level semantic fields | REV-10 |
| Review comment and decision positive records validate | T30 |
| Review workflow negatives: fields, agent reviewer, citation, hash, transition | T31 |
| Reviewed report state without required review invalid (TRP-VR-14) | T32 |
| Translator run from TIR without ANS source produces valid report | T33 |
| Profile outside closed enum rejected | T34 |
| Summary count disagrees with queue_items or total_claim_count, or a status key missing (TRP-VR-18) | T39 |
| Rendered summary-first page view removes a material claim from queue_items and page view fields present (TRP-VR-19) | T40 |
| ASCII/English tracked, python3 stdlib runner | suite files are ASCII; runner imports stdlib only |
