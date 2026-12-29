# Themis Lang Technical Roadmap

**Release set:** 0.0.16
**Updated:** 29 December 2026

This page is the public technical roadmap of the V1 implementation program. It summarizes the stage gates, the decision gates and the planning documents that own them. It is non-normative and it changes no status. Where this page and the [build plan](plan/build-plan.md) or a normative specification differ, the owning document governs ([Documentation Index](../spec/documentation-index.md) §0 and §5).

No stage gate has passed. The [build plan](plan/build-plan.md) declares no stage complete, and no work package is recorded as finished. The program is completion-driven: a stage completes when its gate passes with its conformance record attached. No calendar date is a completion criterion ([Architecture §19](../spec/architecture/themis-architecture-spec.md); [Documentation Index §8](../spec/documentation-index.md)).

## Stage gates

The gates below follow the stage order of [Architecture §19](../spec/architecture/themis-architecture-spec.md) and the gate table of the [build plan](plan/build-plan.md). The exit condition column is a short form; the build plan owns the measurable pass condition and the fail condition for each gate. `WP-` identifiers are work packages of the build plan.

| Gate | Stage | Work packages | Exit condition (short) | Status |
|---|---|---|---|---|
| GATE-01 | Readiness, before Stage 0 | WP-21; baseline | Every Definition of Ready item is true and checked; the documentation check exits 0 and its self-test passes; the continuous integration (CI) workflow runs the check on every change. | Not passed |
| GATE-02 | Stage 0 | WP-01 | One decision record selects one grammar and one punctuation allowlist from measured agent performance, with every required metric measured. | Not passed |
| GATE-03 | Stage A | WP-02, WP-03, WP-04, WP-05, WP-06 | Deterministic parse, type check and TIR (Themis Intermediate Representation) round trip for the supported subset; the supported subset list is closed and mapped to suites. | Not passed |
| GATE-04 | Stage B | WP-07, WP-08, WP-09, WP-10 | Positive and negative suites reject invalid safe programs; the independent verifier rejects malformed and non-canonical TIR without trusting the compiler. | Not passed |
| GATE-05 | Stage C | WP-11, WP-12, WP-13, WP-20 | Reference evaluator, verified VM and native ARM64 execution agree on the corpus; each critical pass is validated or named in the trusted computing base (TCB) manifest. | Not passed |
| GATE-06 | Stage D | WP-14, WP-15 | API contract tests pass; the benchmark reports the fixed metric set against thresholds recorded in a decision record. | Not passed |
| GATE-07 | Stage E | WP-16, WP-17, WP-18 | Reports are evidence-linked and revision-bound; the negative policy matrix covers each fail-closed condition; all eight assurance statuses are preserved. | Not passed |
| GATE-08 | Stage F | WP-19 | Replacement and rollback tests pass with live execution; state migration contract tests pass; supervisor-driven fault injection recovers. | Not passed |
| GATE-09 | V1 acceptance | all | All 14 criteria of [Language Design §20](../spec/language/themis-language-design-spec.md) pass with the stated check types and oracle output. | Not passed |
| GATE-10 | V1 acceptance | all | All 10 criteria of [Architecture §20](../spec/architecture/themis-architecture-spec.md) pass with the stated verification method. | Not passed |
| GATE-11 | V1 acceptance | all | All 12 items of [Assurance §20](../spec/assurance/themis-assurance-spec.md) are demonstrated, and unsupported domains and limitations are published. | Not passed |
| GATE-12 | V1 acceptance | all | All 12 items of [Translation §14](../spec/translation/themis-translation-spec.md) are demonstrated. | Not passed |

The gates GATE-09 to GATE-12 are cumulative: every earlier stage gate must pass first. A gate record names the evidence artifact, the revision identity, the check output and any declared limitation.

## Decision gates

The authoritative decision register is [Documentation Index §3](../spec/documentation-index.md). The counts below are measured from that register at the commit that contains this page on 29 December 2026 with a parser that selects the table rows whose first cell is a register identifier (`L-nn`, `X-nn`, `O-nn` or `D-nn`) and whose status cell is `DECIDED` or `OPEN`; header and separator rows are excluded.

| Measure | Count |
|---|---:|
| Register rows, total | 76 |
| Rows with status `DECIDED` | 61 |
| Rows with status `OPEN` | 15 |

The 15 `OPEN` rows are L-05, O-01, O-02, O-03, O-15, D-07, D-08, D-14, D-15, D-19, D-20, D-21, D-22, D-23 and D-24. Each `DECIDED` row outside the language-domain register has a decision record under [`docs/decisions/`](decisions/README.md); the documentation check verifies that pairing ([Documentation style standard](documentation-style.md) §7).

The [build plan §Decision gates](plan/build-plan.md) maps each decision to the work packages and gates it blocks. That section names the original open set of 44 rows; the register counts above are the live values. A row stays `OPEN` until a decision record closes it and both the owning specification and the register are updated in the same change.

## Planning documents

- [Build plan](plan/build-plan.md): V1 target, non-goals, work packages WP-01 to WP-21, stage gates GATE-01 to GATE-12, decision gates, Definition of Ready and change control.
- [Verification and test plan](plan/verification-and-test-plan.md): verification suites `VT-01` to `VT-28`, verification gates `VGATE-01` to `VGATE-10` and the acceptance traceability matrix.
- [Grammar experiment plan](plan/grammar-experiment-plan.md): experiment protocol, metrics, corpus and decision record template for Stage 0.
- [Open decisions plan](plan/open-decisions.md): the open decision register, the decision record process and the proposed closure order.
- [Risk register](plan/risk-register.md): risks `RISK-01` to `RISK-23` and their gate mapping.

## How this page is maintained

- **Sources of truth.** Stage and gate status is read from the [build plan](plan/build-plan.md) and from the conformance records referenced there. Decision counts are measured from [Documentation Index §3](../spec/documentation-index.md). This page does not raise a status on its own: a gate is marked passed only after the build plan records a pass with a conformance record, and a decision is marked `DECIDED` only after the register records it.
- **When to update.** Update this page when a gate passes with its conformance record, when a decision closes, or when the release set moves. The update lands in the same release-set bump as the change that triggers it, with the `**Release set:**` line and the `**Updated:**` line updated together.
- **Consistency.** The `**Release set:**` line matches the index version of the six normative documents at the commit that contains this page. A reviewer checks this line as part of the documentation review checklist ([Documentation style standard](documentation-style.md) §6).
