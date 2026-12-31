# Policy suite: requirement to case map

Sources: `spec/policy/themis-promotion-policy.md` (THEMIS-POLICY-001),
`spec/assurance/themis-assurance-spec.md` section 17, D-07, D-08, D-15, and
the Stage E QA acceptance criteria.

| Requirement | Case ids |
|---|---|
| Default development policy allows with all rules satisfied or not_applicable | P01 |
| Machine-readable decision record with required fields (D-08) | P02 |
| Decision content hash, signature digest and verify-decision | P03, P33 |
| Append-only audit store path convention and index entry (D-08, D-18) | P04, P32 |
| Deterministic evaluation with --now; changes with another timestamp | P05 |
| Truth table: rejected claim blocks | P06 |
| Truth table: unknown claim blocks | P07 |
| Truth table: required proven_static with checked_static blocks | P08 |
| Truth table: missing runtime check blocks | P09 |
| Truth table: failing test blocks | P10 |
| Truth table: unaccepted or pending assumption blocks | P11, P12 |
| Truth table: stale evidence blocks | P13, P14, P15, P16 |
| Truth table: unsigned evidence blocks | P17 |
| Unknown profile (including withdrawn default) rejected | P18, P31 |
| Unknown target profile blocks | P19 |
| Policy weakening rejected before evaluation (POL-E-WEAKEN) | P20, P21, P22 |
| Three graded profiles validate; V1 mutation thresholds declared per gated class (D-15) | P23 |
| Calibrated per-domain thresholds declared; staging allows with real campaign evidence (DR-ASR-D15 A.2) | P34 |
| Missing or empty mutation thresholds fail closed; absent mutation evidence blocks POL-MUTATION | P35 |
| Mutation evidence threshold reference and score boundaries (below blocks, exact allows) | P36 |
| Application-code threshold equal to or above a gated class threshold rejected; strictly lower passes | P37 |
| Development profile does not require mutation evidence (POL-MUTATION not_applicable) | P38 |
| Translator report is never assurance evidence | P24 |
| Missing required input blocks fail closed | P25 |
| Unevaluable or unknown rule blocks fail closed | P26 |
| Mandatory domain coverage blocks | P27 |
| Dependency status blocks | P28 |
| Capability grants block | P29 |
| Known vulnerability exclusions block | P30 |
| Concurrent double-run against the shared audit store | policy crate test (unique pid and nanosecond test dirs); QA runner uses per-invocation temp dirs and stays deterministic |
| ASCII/English tracked, python3 stdlib runner | suite files are ASCII; runner imports stdlib only |
