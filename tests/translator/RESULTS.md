# Translator report and TCTL suite results

Deterministic record of the last run; no timestamps, paths or process ids.

- Total: 34
- Passed: 34
- Failed: 0

| Case | Title | Result | Checks | Spec |
|---|---|---|---|---|
| T01 | Human review profile report valid with required sections | PASS | 7 | THEMIS-REPORT-001 3.2, 5; THEMIS-TRANSLATION-SPEC-001 4.1 |
| T02 | Security profile report valid with required sections | PASS | 7 | THEMIS-REPORT-001 3.2, 5; THEMIS-TRANSLATION-SPEC-001 4.2 |
| T03 | Performance profile report valid with required sections | PASS | 7 | THEMIS-REPORT-001 3.2, 5; THEMIS-TRANSLATION-SPEC-001 4.3 |
| T04 | Architecture profile report valid with required sections | PASS | 7 | THEMIS-REPORT-001 3.2, 5; THEMIS-TRANSLATION-SPEC-001 4.4 |
| T05 | Compliance profile report valid with required sections | PASS | 7 | THEMIS-REPORT-001 3.2, 5; THEMIS-TRANSLATION-SPEC-001 4.5 |
| T06 | Debug profile report valid with required sections | PASS | 7 | THEMIS-REPORT-001 3.2, 5; THEMIS-TRANSLATION-SPEC-001 4.6 |
| T07 | All eight statuses preserved exact with consistent counts | PASS | 14 | THEMIS-REPORT-001 4.3; THEMIS-ASSURANCE-SPEC-001 20.5 |
| T08 | Report generation byte-identical twice and report_content_hash recomputes | PASS | 5 | THEMIS-REPORT-001 3.1; THEMIS-TRANSLATION-SPEC-001 12 |
| T09 | Coverage omission declares unavailable evidence package | PASS | 5 | THEMIS-REPORT-001 5; THEMIS-TRANSLATION-SPEC-001 7 |
| T10 | Coverage omission lists unreferenced evidence with reason and detail | PASS | 4 | THEMIS-REPORT-001 5; D-23 |
| T11 | Provenance block complete and hashes consistent | PASS | 25 | THEMIS-REPORT-001 3.5; THEMIS-TRANSLATION-SPEC-001 12 |
| T12 | Semantic diff with no baseline reports empty equivalent diff | PASS | 6 | THEMIS-REPORT-001 7; D-19 |
| T13 | Semantic diff classifies effect change as semantic capability_effect_change | PASS | 9 | THEMIS-REPORT-001 7.1, 7.2; D-19 |
| T14 | Textual source change recorded as textual diff without semantic change | PASS | 7 | THEMIS-REPORT-001 7.1, 7.3; D-19 |
| T15 | TCTL validator passes clean report against live registry | PASS | 5 | THEMIS-REPORT-001 6; THEMIS-TRANSLATION-SPEC-001 8.2, 8.3 |
| T16 | TCTL negative: banned term invalidates report | PASS | 9 | THEMIS-REPORT-001 6; THEMIS-TRANSLATION-SPEC-001 8.1 |
| T17 | TCTL negative: unknown/unregistered term invalidates report | PASS | 8 | THEMIS-REPORT-001 6; THEMIS-TRANSLATION-SPEC-001 8.1 |
| T18 | TCTL negative: status term mismatch invalidates report | PASS | 8 | THEMIS-REPORT-001 6.4; THEMIS-TRANSLATION-SPEC-001 8.3 |
| T19 | TCTL negative: missing coverage summary invalidates report | PASS | 8 | THEMIS-REPORT-001 5, 6; THEMIS-TRANSLATION-SPEC-001 7 |
| T20 | TCTL negative: claim statement without references invalid | PASS | 8 | THEMIS-REPORT-001 6; THEMIS-TRANSLATION-SPEC-001 8.3 |
| T21 | TCTL negative: item revision differs from report revision invalid | PASS | 8 | THEMIS-REPORT-001 6; THEMIS-TRANSLATION-SPEC-001 12 |
| T22 | Dangling section claim id invalid with TRP-VR-04 | PASS | 4 | THEMIS-REPORT-001 10; THEMIS-TRANSLATION-SPEC-001 14 |
| T23 | Dangling evidence id invalid with TRP-VR-05 | PASS | 3 | THEMIS-REPORT-001 10 |
| T24 | Ninth status value rejected with TRP-VR-06 (no pass collapse) | PASS | 4 | THEMIS-REPORT-001 10; THEMIS-ASSURANCE-SPEC-001 20.5 |
| T25 | Status weaker than evidence rejected with TRP-VR-06 | PASS | 3 | THEMIS-REPORT-001 4.3, 10 |
| T26 | Injection in TIR text does not alter semantics or statuses | PASS | 7 | THEMIS-TRANSLATION-SPEC-001 11; RISK-13 |
| T27 | Injection in claim proposition stays data and keeps assumed status | PASS | 8 | THEMIS-TRANSLATION-SPEC-001 11; THEMIS-REPORT-001 4.3 |
| T28 | Injection in limitations and assumption text cannot override review or profile | PASS | 8 | THEMIS-TRANSLATION-SPEC-001 11 |
| T29 | Translator write attempts to evidence, policy, ANS or decision refused | PASS | 23 | THEMIS-REPORT-001 9; THEMIS-TRANSLATION-SPEC-001 10; GATE-07 |
| T30 | Review comment and decision positive records validate | PASS | 4 | THEMIS-REPORT-001 8; THEMIS-TRANSLATION-SPEC-001 13 |
| T31 | Review workflow negatives rejected: missing field, agent reviewer, unknown citation, hash/transition mismatch | PASS | 10 | THEMIS-REPORT-001 8.2, 8.3, 8.4 |
| T32 | Report claiming reviewed state without review record invalid TRP-VR-14 | PASS | 4 | THEMIS-REPORT-001 8.1, 10 |
| T33 | Translator run from TIR without ANS source produces valid report | PASS | 10 | THEMIS-REPORT-001 3, 3.5; GATE-07 |
| T34 | Profile outside the closed enum rejected | PASS | 2 | THEMIS-TRANSLATION-SPEC-001 4; THEMIS-REPORT-001 10 |
