# Themis Lang Technical Roadmap

**Release set:** 0.0.40
**Updated:** 31 December 2026

This page is the public technical roadmap of the V1 implementation program. It summarizes the stage gates, the Stage A work package status, the decision gates and the planning documents that own them. It is non-normative and it changes no status. Where this page and the [build plan](plan/build-plan.md) or a normative specification differ, the owning document governs ([Documentation Index](../spec/documentation-index.md) §0 and §5).

GATE-03 (Stage A) has passed with a gate record at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` (30 December 2026), recorded in the [build plan §Gate records](plan/build-plan.md). Stage A is complete: all five Stage A work packages (WP-02, WP-03, WP-04, WP-05 and WP-06) are complete with tracked evidence. At this release the V1 grammar artifact is at version 0.0.38 (grammar v1.1 part 2), the TIR schema companion artifact is at schema version 0.0.7 and canonical form version 0.0.7 (Stage B constructs, Result/Option switch patterns and failure-branch path ids, per-function coverage triple and low_level marker, 49 positive and 32 negative fixtures) and the diagnostics schema and code registry is at version 0.0.4 (diagnostics `schema_version` 1.2, 120 codes across 13 categories); the Stage A conformance suites under `tests/` record their runs at the earlier 0.0.36 release-set baseline and the tracked schema 1.1 emitters are due to be synced to schema 1.2 by the next implementation work. GATE-01 (Readiness) and GATE-02 (Stage 0) are recorded as `Not passed` with their reasons in the same gate records; no later stage gate has passed. The program is completion-driven: a stage completes when its gate passes with its conformance record attached. No calendar date is a completion criterion ([Architecture §19](../spec/architecture/themis-architecture-spec.md); [Documentation Index §8](../spec/documentation-index.md)).

## Stage gates

The gates below follow the stage order of [Architecture §19](../spec/architecture/themis-architecture-spec.md) and the gate table of the [build plan](plan/build-plan.md). The exit condition column is a short form; the build plan owns the measurable pass condition and the fail condition for each gate. `WP-` identifiers are work packages of the build plan.

| Gate | Stage | Work packages | Exit condition (short) | Status |
|---|---|---|---|---|
| GATE-01 | Readiness, before Stage 0 | WP-21; baseline | Every Definition of Ready item is true and checked; the documentation check exits 0 and its self-test passes; the continuous integration (CI) workflow runs the check on every change. | Not passed |
| GATE-02 | Stage 0 | WP-01 | One decision record selects one grammar and one punctuation allowlist from measured agent performance, with every required metric measured. | Not passed |
| GATE-03 | Stage A | WP-02, WP-03, WP-04, WP-05, WP-06 | Deterministic parse, type check and TIR (Themis Intermediate Representation) round trip for the supported subset; the supported subset list is closed and mapped to suites. | Passed (revision `9e90d49`) |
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

## Work package status

The status of a work package is read from its deliverables and exit criteria in the [build plan](plan/build-plan.md) and from the tracked evidence artifacts present at this commit. It is not a calendar statement. The table covers the five Stage A work packages; `WP-` identifiers and deliverables belong to the build plan.

| Work package | Stage | Status | Evidence at this commit |
|---|---|---|---|
| WP-02 | Stage A | Complete | V1 grammar artifact under [`spec/grammar/`](../spec/grammar/themis-grammar-v1.md) and the grammar conformance suites in [`tests/grammar/`](../tests/grammar/RESULTS.md) (`ALL 5 SUITES PASS`, 30 December 2026). |
| WP-03 | Stage A | Complete | Lexer, parser and canonical formatter in `compiler/crates/lexer/` and `compiler/crates/parser/`; the grammar suites in [`tests/grammar/RESULTS.md`](../tests/grammar/RESULTS.md) replay determinism, round trip and canonical form. |
| WP-04 | Stage A | Complete | Type checker in `compiler/crates/typeck/`; the type conformance suites in [`tests/type/`](../tests/type/RESULTS.md) (`ALL 100 FIXTURES PASS`, 30 December 2026). |
| WP-05 | Stage A | Complete | TIR schema companion artifact under [`spec/tir/`](../spec/tir/themis-tir-schema.md) at schema version 0.0.5 and canonical form version 0.0.5 (fixtures TIR-01 to TIR-36, negative TIR-N01 to TIR-N24, verified by `scripts/tir_ref.py verify-dir`: 36 verified, 24 negative rejected, 0 failures); the TIR crates `compiler/crates/tir/`, `compiler/crates/tir-check/` and `compiler/crates/tir-lower/`; the TIR conformance suite in [`tests/tir/RESULTS.md`](../tests/tir/RESULTS.md) (`ALL 46 FIXTURES PASS`: 28 roundtrip, 2 unsupported, 16 negative; 30 December 2026). |
| WP-06 | Stage A | Complete | Diagnostics schema and code registry under [`spec/diagnostics/`](../spec/diagnostics/themis-diagnostics-registry.md): `spec/diagnostics/registry.json` at registry version 0.0.2, diagnostics `schema_version` 1.1, 60 codes across six categories (syntax 19, type 20, coherence 3, budget 5, monomorphization 5, tir 8), the runtime-check diagnostic record shape, the golden snapshot scheme keyed by stable code and the lossless LSP 3.17 and SARIF 2.1.0 adapter mapping, with three fixtures under `spec/diagnostics/fixtures/`; schema `1.1` emitters in `compiler/crates/diag/` and the lossless LSP 3.17 and SARIF 2.1.0 adapters in `compiler/crates/diag-adapt/`; the diagnostics conformance suite in [`tests/diagnostics/RESULTS.md`](../tests/diagnostics/RESULTS.md) (`ALL 84 CASES PASS`: 56 golden snapshots keyed by stable code plus 4 library-only codes covering the 60 registry codes, 5 validation negatives, 1 remediation fixture, 10 LSP and 10 SARIF project/unproject round trips, 2 runtime-check record cases). |

GATE-03 is the gate of WP-02, WP-03, WP-04, WP-05 and WP-06 together. All five work packages are complete with tracked evidence, and the gate record in the [build plan §Gate records](plan/build-plan.md) records GATE-03 as `Passed` at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7` (30 December 2026) with the evidence artifact, the check output and the declared limitations. The same records keep GATE-01 and GATE-02 as `Not passed` with their reasons: for GATE-01 the Definition of Ready item 4 repository layout directories are absent and its automatic path check is not implemented; for GATE-02 required metrics have no measured value at Stage 0 and the selected grammar is provisional pending O-15. No later stage gate has passed.

## Decision gates

The authoritative decision register is [Documentation Index §3](../spec/documentation-index.md). The counts below are measured from that register at the commit that contains this page on 30 December 2026 with a parser that selects the table rows whose first cell is a register identifier (`L-nn`, `X-nn`, `O-nn` or `D-nn`) and whose status cell is `DECIDED` or `OPEN`; header and separator rows are excluded.

| Measure | Count |
|---|---:|
| Register rows, total | 78 |
| Rows with status `DECIDED` | 77 |
| Rows with status `OPEN` | 1 |

The 1 `OPEN` row is O-15. Each `DECIDED` row outside the language-domain register has a decision record under [`docs/decisions/`](decisions/README.md); the documentation check verifies that pairing ([Documentation style standard](documentation-style.md) §7).

The [build plan §Decision gates](plan/build-plan.md) maps each decision to the work packages and gates it blocks. That section names the original open set of 44 rows; the register counts above are the live values. A row stays `OPEN` until a decision record closes it and both the owning specification and the register are updated in the same change.

## Planning documents

- [Build plan](plan/build-plan.md): V1 target, non-goals, work packages WP-01 to WP-21, stage gates GATE-01 to GATE-12, decision gates, Definition of Ready and change control.
- [Verification and test plan](plan/verification-and-test-plan.md): verification suites `VT-01` to `VT-28`, verification gates `VGATE-01` to `VGATE-10` and the acceptance traceability matrix.
- [Grammar experiment plan](plan/grammar-experiment-plan.md): experiment protocol, metrics, corpus and decision record template for Stage 0.
- [Open decisions plan](plan/open-decisions.md): the open decision register, the decision record process and the proposed closure order.
- [Risk register](plan/risk-register.md): risks `RISK-01` to `RISK-23` and their gate mapping.

## How this page is maintained

- **Sources of truth.** Stage and gate status is read from the [build plan](plan/build-plan.md) and from the conformance records referenced there. Work package status in [Work package status](#work-package-status) is read from the build-plan deliverables and exit criteria for WP-02 to WP-06 and from the tracked evidence files named in the table. Decision counts are measured from [Documentation Index §3](../spec/documentation-index.md). This page does not raise a status on its own: a gate is marked passed only after the build plan records a pass with a conformance record, and a decision is marked `DECIDED` only after the register records it.
- **When to update.** Update this page when a gate passes with its conformance record, when a work package completes or its evidence moves, when a decision closes, or when the release set moves. The update lands in the same release-set bump as the change that triggers it, with the `**Release set:**` line and the `**Updated:**` line updated together.
- **Consistency.** The `**Release set:**` line matches the index version of the six normative documents at the commit that contains this page. A reviewer checks this line as part of the documentation review checklist ([Documentation style standard](documentation-style.md) §6).
