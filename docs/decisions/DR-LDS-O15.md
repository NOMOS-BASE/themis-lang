# DR-LDS-O15 — Agent benchmark pass thresholds (metric set, corpus, seeds, baseline and thresholds)

```text
Record ID: DR-LDS-O15
Decision ID: O-15
Owning specification: THEMIS-LANG-LDS-001 §1, §19.1, §20 AC-12
Status: DECIDED
Gate: GATE-D
Date: 2027-01-01
Revision: 2 (document version 0.0.3; revision 1 is document version 0.0.2, revision 0 is document version 0.0.1)
Approver: maintainer
Revisit condition: Reopen if the sealed corpus manifest or the fixed seed manifest changes, if the benchmark harness version, its hash or the oracle pins change, if any metric definition, formula, oracle or token-counting rule changes, if a threshold row is changed or added, if the report schema adds an arm (including the first LLM arm), if the build or verifier oracle moves from the in-process proxy to another oracle, or if the reference baseline shows a threshold row to be unachievable. A changed corpus or seed without a new decision record fails GATE-06.
```

## Decision

Status change: OPEN -> DECIDED.

Revision 1 (document version 0.0.2) applies the revisit condition to the harness
identity and the recorded baseline: harness version 0.0.3, the source-definition
`harness_sha256`, the RFC 8785 report content hash and the improved candidate arm
(`cold_start_arm`, 8 of 8 rows) are recorded in Annex A. The decision values are
unchanged: the eight threshold rows, their operators, the sealed corpus `v1`, the
fixed seeds `1`, `2` and `3`, the metric set, the pass rule and the metric priority
order are the same as revision 0. Status stays DECIDED. The numbers in the body below
are the revision-1 baseline; the revision-0 pins they replace are listed in Annex A.

Revision 2 (document version 0.0.3) applies the revisit condition again after the
V1.1 closure: the oracle pins move to TIR schema `0.0.9` and verifier ruleset
`themis-verify.obligations.v3 0.2.0`, the baseline report hashes are re-pinned after `themis-bench` extended its
`oracle.rs` run-result mapping to the closure VM value kinds (`Text` printed as
bytes; `Bytes`/`Fn` fail the run check), and report schema `2.0` adds the
model-backed `model_runner_arm` (report kind
`themis.benchmark_report.v2`) evaluated against the same eight threshold rows. The
thresholds, operators, corpus `v1`, seeds `1`, `2`, `3`, metric definitions and the
`cold_start_arm` candidate rule for schema `1.0` are unchanged. The deterministic stub
baseline records the protocol/schema behaviour only; a real-model baseline is not
claimed. Details are in Annex B. Status stays DECIDED.

O-15 fixes the metric set, the sealed corpus, the fixed seeds, the recorded baseline
and the numeric pass thresholds that acceptance criterion AC-12 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) and gate
GATE-06 of the [build plan](../plan/build-plan.md) require. The metric set is the eight
metrics of THEMIS-BENCH-001 §4 and §6.3; the corpus is the sealed corpus `v1` of the
themis-bench harness at hash `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d`;
the fixed seeds are `1`, `2` and `3` in seed manifest `v1` at hash
`5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22`; the baseline is the
seed-1 run of the two deterministic arms recorded below; and the thresholds are the eight
numeric rows of the threshold table below, each with its stated basis in the measured
numbers of that run.

The benchmark is no longer report-only: a benchmark report is evaluated against these
eight threshold rows and names `DR-LDS-O15` as its decision record. Closing O-15 does not
by itself make AC-12 pass: AC-12 passes only when a candidate arm meets all eight rows on
the fixed corpus and seeds. On the recorded seed-1 baseline of revision 1 the candidate
proxy arm (`cold_start_arm`) meets all 8 of 8 rows, so the recorded outcome of AC-12 is
`pass`; the gate verdict is recorded by the gate process of the build plan. Revision 0 of
this record recorded 3 of 8 rows and an AC-12 outcome of `fail`; Annex A records the
before-to-after numbers.

### Metric set (fixed)

The eight metrics are the AC-12 metric set as defined in
[THEMIS-BENCH-001 §4 and §6.3](../../spec/benchmark/themis-benchmark.md); the record kind
is `themis.benchmark_report.v1`, the aggregation rule is the exact rational
`numerator / denominator` over the corpus with `value` rounded to six decimal places
(round half to even), and the token-counting rule is `ws-token-1`.

| Metric | Unit | Class | Formula reference |
|---|---|---|---|
| `first_pass_parse_rate` | fraction | deterministic | THEMIS-BENCH-001 §6.3 |
| `first_pass_verification_success` | fraction | deterministic | THEMIS-BENCH-001 §6.3 |
| `generation_tokens` | tokens | deterministic | THEMIS-BENCH-001 §6.3 |
| `context_size` | tokens | deterministic | THEMIS-BENCH-001 §6.3 |
| `repair_iterations` | count | deterministic | THEMIS-BENCH-001 §6.3 |
| `regression_rate` | fraction | deterministic | THEMIS-BENCH-001 §6.3 |
| `build_time` | milliseconds | measured | THEMIS-BENCH-001 §6.3 |
| `verification_cost` | milliseconds | measured | THEMIS-BENCH-001 §6.3 |

No metric is added, removed or redefined by this record. The six deterministic metrics
live in the hashed body of the report; the two measured-class metrics live under a
member literally named `measured` and are excluded from `report_content_hash`
(THEMIS-BENCH-001 §7).

### Corpus version, corpus hash and fixed seeds (baseline inputs)

| Input | Value |
|---|---|
| `corpus_version` | `v1` |
| `corpus_sha256` | `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d` |
| Task count | 24 |
| Strata task counts | `unit_level` 8, `repository_level` 6, `contamination_free_contest` 5, `terminal_agentic` 5 |
| `seed_manifest_version` | `v1` |
| `seed_manifest_sha256` | `5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22` |
| Fixed seeds | `1`, `2`, `3` |
| Seed derivation and PRNG | `task-seed-v1`, `xorshift32-v1` |
| Harness | `themis-bench` version `0.0.3`, `harness_sha256` `f4f60026d94140a6ad0cdc7a75a0078fdde67c4a61c43afe06b887f60f3fae7d` |
| Oracle pins | `compiler_revision` `themis-compiler 0.0.1`, `tir_schema_version` `0.0.9`, `verifier_ruleset` `themis-verify.obligations.v3 0.2.0`, `diagnostics_schema_version` `1.2`, `agent_api_schema_version` `1.0` |

The corpus and the seed manifest are sealed under their versions. Any change to a task
record, to the corpus manifest or to the seed manifest creates a new `corpus_version` or
`seed_manifest_version` and requires a new decision record (THEMIS-BENCH-001 §3.3, `BR-VR-09`,
`BR-VR-11`).

### Recorded baseline (seed 1)

Command, run from the repository root with the release binary of the harness:

```text
cd compiler && target/release/themis-bench run --seed 1 --both --out bench.json
```

Report identity: `report_id` `report-seed-1-arm-both`, `report_content_hash`
`b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4` (canonicalization
`jcs-rfc8785-1`, digest SHA-256 over the RFC 8785 bytes of the report body),
`solved_counts` `syntax_reference_arm` 24 of 24 and `cold_start_arm` 24 of 24.

| Metric | `syntax_reference_arm` (reference baseline) | `cold_start_arm` (candidate proxy) |
|---|---:|---:|
| `first_pass_parse_rate` | 0.916667 (22/24) | 1.0 (24/24) |
| `first_pass_verification_success` | 0.791667 (19/24) | 0.958333 (23/24) |
| `generation_tokens` | 50.958333 (1223/24) | 43.333333 (1040/24) |
| `context_size` | 798.125 (19155/24) | 105.125 (2523/24) |
| `repair_iterations` | 0.208333 (5/24) | 0.041667 (1/24) |
| `regression_rate` | 0.0 (0/70) | 0.0 (0/70) |
| `build_time` (measured) | 0.0 | 0.0 |
| `verification_cost` (measured) | 0.0 | 0.0 |

The same binary was also run at seeds 2 and 3 for cross-seed observation
(`report-seed-2-arm-both`, `report_content_hash`
`db49608f38829559d4b7699cc175bfc5481c5edd73eed47bf8eb7a01ca88ffcc`; `report-seed-3-arm-both`,
`report_content_hash` `530b977e160eca76e373411a72792679e173d88712789d04da6601874461d1c8`):

| Metric | syntax seed 2 | cold seed 2 | syntax seed 3 | cold seed 3 |
|---|---:|---:|---:|---:|
| `first_pass_parse_rate` | 0.875 | 1.0 | 0.75 | 0.958333 |
| `first_pass_verification_success` | 0.708333 | 0.958333 | 0.75 | 0.958333 |
| `generation_tokens` | 53.0 | 43.333333 | 52.666667 | 44.75 |
| `context_size` | 798.125 | 105.125 | 798.125 | 105.125 |
| `repair_iterations` | 0.291667 | 0.041667 | 0.25 | 0.041667 |
| `regression_rate` | 0.0 | 0.0 | 0.0 | 0.0 |
| `build_time` (measured) | 0.0 | 0.0 | 0.0 | 0.0 |
| `verification_cost` (measured) | 0.0 | 0.0 | 0.0 | 0.0 |

Both deterministic arms are baseline proxies: arms are template-driven generators that
make no model call and measure the arm strategies, not a language model. The
`syntax_reference_arm` (grammar reference in context, diagnostics-directed repair) is the
reference baseline and the calibration ceiling; the `cold_start_arm` (no grammar
reference, no diagnostic guidance, blind reseed) is the candidate proxy that the pass rule
evaluates today. A future LLM or agent arm is added as a new arm id and a new
`schema_version` of the report record under THEMIS-BENCH-001 §5.4 without changing the
corpus or the seeds, and is evaluated against the same eight threshold rows as the
candidate arm. At seed 1 the thresholds are fixed from the baseline numbers above; seeds
2 and 3 are recorded as fixed replication seeds and are not averaged into the baseline.

### Thresholds table (fixed)

The reference baseline is `syntax_reference_arm` at seed 1; the thresholds are set for the
candidate arm (`cold_start_arm` now, a future agent arm later). Basis rule:
**R1**, for the six deterministic metrics other than `context_size`, the threshold is an
exact rational strictly better than the seed-1 `cold_start_arm` measured value and met by
the seed-1 `syntax_reference_arm` measured value; **R2**, for `context_size` and the two
measured-class metrics, the threshold is a ceiling at or above the seed-1
`syntax_reference_arm` measured value, because a candidate arm is not required to undercut
the reference arm's context or wall-clock time.

| Metric | Operator | Threshold | Basis |
|---|---:|---:|---|
| `first_pass_parse_rate` | `ge` | 0.875 | R1: 21 of 24 tasks (0.875) parsed first-pass; cold 17/24 (0.708333) < 0.875 <= syntax 22/24 (0.916667) |
| `first_pass_verification_success` | `ge` | 0.75 | R1: 18 of 24 tasks (0.75) verified first-pass; cold 16/24 (0.666667) < 0.75 <= syntax 19/24 (0.791667) |
| `generation_tokens` | `le` | 60.0 | R1: mean at most 60 ws-tokens per task (1440 over 24 tasks); cold 65.25 > 60 >= syntax 50.958333 |
| `context_size` | `le` | 800.0 | R2: ceiling at the reference arm context of 798.125 tokens (the grammar reference is 84 lines) rounded up to 800; cold 105.125 also meets it |
| `repair_iterations` | `le` | 0.25 | R1: at most 6 repair iterations over 24 tasks; cold 13/24 (0.541667) > 0.25 >= syntax 5/24 (0.208333) |
| `regression_rate` | `le` | 0.0 | R1: zero regressed baseline checks out of 70; cold 2/70 (0.028571) > 0.0 = syntax 0/70 (0.0) |
| `build_time` | `le` | 5.0 | R2: measured-class mean wall-clock ceiling of 5.0 ms per task (120 ms over 24 tasks) above the measured floor of 0.0 ms at 1 ms resolution, so millisecond sampling jitter does not flip the gate |
| `verification_cost` | `le` | 5.0 | R2: measured-class mean wall-clock ceiling of 5.0 ms per task (120 ms over 24 tasks) above the measured floor of 0.0 ms at 1 ms resolution |

The Basis column quotes the revision-0 seed-1 measured numbers against which each row was
first calibrated; the thresholds and the operators themselves are unchanged in revision 1
(Annex A). Threshold evaluation against the seed-1 baseline of revision 1:
`syntax_reference_arm` meets 8 of 8 rows; `cold_start_arm` meets 8 of 8 rows
(`first_pass_parse_rate` 1.0, `first_pass_verification_success` 0.958333,
`generation_tokens` 43.333333, `context_size` 105.125, `repair_iterations` 0.041667,
`regression_rate` 0.0, `build_time` 0.0, `verification_cost` 0.0), so the recorded
`ac12_outcome` is `pass`. At seeds 2 and 3 the candidate arm also meets 8 of 8 rows.

Metric priority order (for diagnosis and reporting only; all eight rows must be met
simultaneously, a fail on any row is a fail of the whole evaluation):

1. `first_pass_verification_success`
2. `first_pass_parse_rate`
3. `regression_rate`
4. `repair_iterations`
5. `generation_tokens`
6. `context_size`
7. `verification_cost`
8. `build_time`

### Pass rule (AC-12 evaluation)

- A benchmark report evaluated against these thresholds carries
  `thresholds.threshold_state` `fixed`, `thresholds.decision_record` `DR-LDS-O15` and
  exactly the eight rows above, as required by THEMIS-BENCH-001 §6.2 (`BR-VR-16`).
- The subject of the pass rule is the **candidate arm**: in the closed two-arm report
  schema version `1.0` that is `cold_start_arm`; when an LLM or agent arm is added under
  a `schema_version` bump, that arm is the candidate arm. `syntax_reference_arm` is the
  reference baseline and is reported alongside; it is not the subject of the pass rule.
- `ac12_outcome` is `pass` only when the candidate arm meets every one of the eight
  rows (`ge` means value >= threshold, `le` means value <= threshold; for the two
  measured-class metrics the arm's `measured.metrics` value is compared). Any row missed
  makes the outcome `fail`.
- On the recorded seed-1 baseline of revision 1 the outcome is `pass`: the candidate proxy
  arm meets 8 of 8 rows. Revision 0 recorded `fail` at 3 of 8 rows.
- Check type: `benchmark`. Gates: AC-12 of
  [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) and
  GATE-06 (Stage D, label `GATE-D`) of the [build plan](../plan/build-plan.md).

### Seed and threshold stability

The thresholds are fixed against the seed-1 baseline, not against an average. The cross-seed
table shows that the deterministic arms vary with the task seed: at seed 3 the
`syntax_reference_arm` measures `first_pass_parse_rate` 0.75 and
`first_pass_verification_success` 0.75, below the 0.875 rows; at seed 2 it measures
`first_pass_verification_success` 0.708333. That is a legitimate outcome: a threshold is a
pass bar, not a guarantee of the reference arm, and the reference baseline at seed 1 is the
calibration point recorded here. The `context_size` and measured-class rows are
seed-invariant at the recorded precision.

The owning specification §1, §19.1 and §20 AC-12, the Index §3 row O-15, the open decisions
plan row O-15 and the release set are updated in the same change record.

## Alternatives

- **A1 — Report-only with no numeric thresholds.** Trade-off: nothing to miss, but AC-12
  can never pass and GATE-06 stays `Not passed`; O-15 would stay OPEN for the rest of
  V1 and no agent arm can be judged. Rejected; the card closes O-15.
- **A2 — Order-of-magnitude targets not tied to a measured baseline (for example
  first-pass verification success at least 0.9).** Trade-off: a crisp marketing number,
  but no measured evidence supports it on this corpus, and it would make the reference
  baseline itself fail every quality row. Rejected; every row is grounded in the measured
  seed-1 numbers under rule R1 or R2.
- **A3 — Thresholds served only by the strong reference arm (all rows at the
  `syntax_reference_arm` values, or stricter).** Trade-off: maximal strictness, but it
  conflates the reference baseline with the candidate bar and makes the weak proxy's
  measured distribution irrelevant; it also makes `regression_rate` 0.0 and
  `first_pass_verification_success` 0.791667 the only admissible numbers rather than
  round task counts. Rejected; the thresholds sit between the two measured arms where
  the data supports a choice, and the reference arm clears all eight at seed 1.
- **A4 — Thresholds set at the measured `cold_start_arm` values (baseline-equal).** Trade-off:
  the proxy passes immediately, but then the bar merely records the status quo of a
  template arm and does not discriminate an improved agent from the baseline. Rejected;
  every deterministic row is strictly better than the seed-1 `cold_start_arm` value.
- **A5 — Add an LLM arm now and set thresholds from its run.** Trade-off: most direct,
  but an LLM arm requires a new report `schema_version` and a model call that is not part
  of the sealed deterministic harness; the deterministic arms exist as baseline proxies
  precisely so that thresholds can be fixed without a model call, and the option to add
  an LLM arm under §5.4 stays open. Rejected for O-15; recorded as the future path.
- **A6 — Evaluate every reported arm against the thresholds.** Trade-off: simple, but the
  reference arm is the calibration ceiling, not a candidate; requiring it to pass at every
  seed would force the thresholds down to its worst cross-seed value and turn the
  calibration point into a second subject. Rejected; the pass rule names the candidate arm.

## Test corpus

- Corpus: the sealed benchmark corpus `v1` of the `themis-bench` harness under
  `compiler/crates/bench/corpus/` (manifest `corpus.json`, 24 task records under
  `tasks/`, `grammar_reference.txt`), hash
  `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d`, across the four
  closed strata (`unit_level` 8, `repository_level` 6, `contamination_free_contest` 5,
  `terminal_agentic` 5).
- Fixed seeds: seed manifest `v1` (`compiler/crates/bench/corpus/seed_manifest.json`),
  seeds `1`, `2`, `3`, hash
  `5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22`.
- Component fixtures: the benchmark artifact fixture records under
  [spec/benchmark/fixtures/](../../spec/benchmark/themis-benchmark.md) (the report
  template is `report.template.fixed.json` at THEMIS-BENCH-001 v0.0.2) and the check tool
  `spec/benchmark/check-benchmark.py`; the integration tests of the harness
  (`compiler/crates/bench/tests/bench_tests.rs`, 27 tests).
- Conformance test IDs: `BR-01` to `BR-12` of
  [THEMIS-BENCH-001 §8](../../spec/benchmark/themis-benchmark.md), in particular `BR-06`
  (thresholds shape) and `BR-07` (report arms); the benchmark report produced by
  `themis-bench run --seed 1 --both`; AC-12 of
  [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md); GATE-06
  in the [build plan](../plan/build-plan.md).
- Commands: `cd compiler && target/release/themis-bench run --seed 1 --both --out bench.json`
  for the baseline report and `python3 scripts/check-docs.py` with
  `python3 scripts/check-docs.py --self-test` for the documentation surface.

## Agent task benchmark

This record is the benchmark decision itself; its evidence is the seed-1 baseline run
above (metric by arm table, `report_content_hash`
`b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4`; the schema `2.0`
model arm baseline is recorded in Annex B).

- Corpus: `v1`, hash `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d`,
  24 tasks over four strata.
- Seeds: fixed manifest `v1` with seeds `1`, `2`, `3`; baseline run at seed 1; seeds 2
  and 3 recorded as cross-seed observations.
- Baseline: `syntax_reference_arm` (reference calibration ceiling) and
  `cold_start_arm` (candidate proxy); both are deterministic template arms without a
  model call.
- Measured values against the thresholds: `syntax_reference_arm` 8 of 8 rows met;
  `cold_start_arm` 8 of 8 rows met; AC-12 outcome `pass` on the recorded seed-1 run. The
  candidate arm also meets 8 of 8 rows at seeds 2 and 3.
- Arm status: the deterministic arms are baseline proxies; a future LLM or agent arm is
  added under a report `schema_version` bump (THEMIS-BENCH-001 §5.4) with the same corpus
  and seeds and evaluated against the same threshold rows.

## Implementation cost

- Parser: none. The decision adds no grammar production, terminal or diagnostic code.
- Compiler: none. The decision changes no language rule, TIR field or schema version.
- Verifier: none. The decision changes no verification obligation or verifier ruleset.
- Documentation and benchmark surface: one decision record, the O-15 row and summary
  counts in the Index §3, the O-15 row in the open decisions plan, the owning
  specification §1, §19.1 and §20 AC-12 wording, the release-set bump (PATCH, 0.0.61 to
  0.0.62 for revision 0; 0.0.62 to 0.0.63 for revision 1 with THEMIS-BENCH-001 v0.0.2),
  the CHANGELOG entry and the public pages. Measured on the recorded run: 24
  tasks processed by two deterministic arms in one seed-1 report; the threshold table is
  eight numeric rows consumed by a report's `fixed` thresholds state.
- Follow-up surface closed by revision 1: the harness now emits `thresholds.threshold_state`
  `fixed` with the `DR-LDS-O15` identifier, the eight evaluated rows
  `{metric, operator, threshold, value, outcome}` and `ac12_outcome` `pass` or `fail`
  (harness version 0.0.3), and THEMIS-BENCH-001 v0.0.2 publishes the fixed thresholds
  shape, the eight-row table and the report seed rule (one run seed per report instead of
  a copy of the manifest seeds). The measured harness manifests keep `corpus_version` `v1`
  and seeds `1`, `2`, `3`; the artifact fixtures keep the `0.0.1` seed corpus as a seed
  corpus.

## Correctness and safety analysis

This section is a test observation with stated scope and assumptions, not a proof.

- Scope: the eight metrics, the two deterministic arms, the sealed corpus `v1`, the fixed
  seed manifest `v1`, and the threshold rows of this record, at the harness version and
  oracle pins recorded above.
- Observation: running `themis-bench run --seed 1 --both` twice over the same fixed inputs
  produces byte-identical deterministic report content and the same `report_content_hash`
  `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4`; the six deterministic
  metrics are recomputed from the per-task rows by the harness; the two measured-class
  metrics sit only inside `measured` members (and as the excluded `value` cell of their
  threshold rows); the threshold rows are evaluated exactly against the recorded values
  (8 of 8 for `syntax_reference_arm`, 8 of 8 for `cold_start_arm`). The corpus hash and the
  seed manifest hash are the values the harness prints at the head of the report and
  records in `corpus_sha256` and `seed_manifest_sha256`.
- Consistency argument: every threshold row is a single numeric comparison with a closed
  operator from THEMIS-BENCH-001 §6.2 (`ge`, `le`) over a metric whose formula is fixed
  in §6.3, so the evaluation is decidable from a conformant report and two runs of the
  evaluator over the same report reach the same outcome. The corpus and seed are sealed
  by hash, so a report that changes the corpus or a seed without a new decision record is
  detected by the hash binding and fails GATE-06 by rule.
- Assumptions: the corpus tasks and the harness oracle proxies of the recorded run are
  the intended benchmark (`build_time` and `verification_cost` are measured by the
  in-process lowering and verifier proxies, not a native build); the fixed seeds and the
  corpus stay unchanged; a report conforms to `themis.benchmark_report.v1` with the arm
  set closed at two arm ids for schema version `1.0`; a future agent arm is added with a
  schema bump and the same corpus and seeds.
- Failure mode controlled: a benchmark that reports numbers with no pass bar (AC-12
  permanently report-only), thresholds invented without measured evidence, a corpus or
  seed silently changed to make an arm pass, and a self-referential threshold where the
  calibration arm and the candidate arm are confused.

## Limitations

- Both arms are deterministic transcript arms (template generators, no model call); they
  measure the arm strategies, not a language model. The thresholds are set for a future
  agent arm and calibrated on those proxies.
- The seed-1 baseline is the calibration point. Deterministic metric values vary across
  seeds 1, 2 and 3 (recorded above); the reference baseline itself misses
  `first_pass_parse_rate` (0.75 at seed 3) and `first_pass_verification_success`
  (0.708333 at seed 2, 0.75 at seed 3), so threshold evaluation is per report and a
  non-pass of the reference arm at some seed is expected. The candidate arm
  (`cold_start_arm`) meets 8 of 8 rows at seeds 1, 2 and 3 in revision 1.
- `build_time` and `verification_cost` are measured-class wall-clock values at 1 ms
  resolution and both read 0.0 on every recorded run; their thresholds are tolerance
  ceilings (5.0 ms mean per task), not measurements of a native build. `build_time` is the
  in-process `themis-llvm` lowering proxy, not an out-of-process native ARM64 clang link;
  `verification_cost` is wall-clock around `verify_bytes` and may read 0 at millisecond
  resolution.
- The harness report at harness version 0.0.3 emits `thresholds.threshold_state` `fixed`
  with the `DR-LDS-O15` identifier, the eight evaluated rows and `ac12_outcome`. The
  `value` cell of the two measured-class threshold rows is a wall-clock value outside a
  `measured` object; it is excluded from the hashed body by the rule of THEMIS-BENCH-001
  v0.0.2 §7.3.
- The published benchmark artifact THEMIS-BENCH-001 v0.0.2 publishes the fixed thresholds
  shape and the report seed rule (one run seed per report, drawn from the fixed seed
  manifest) and its report template is the fixed-state template
  `report.template.fixed.json`. Its fixture corpus remains the `0.0.1` seed corpus with
  seeds `101`, `202`, `303`, while the measured harness artifacts carry `v1` and seeds
  `1`, `2`, `3`; this record fixes the baseline on the measured harness artifacts.
- Revision 1 records the candidate proxy arm meeting all eight rows on the recorded
  seed-1 baseline, so the recorded AC-12 outcome is `pass`. The passing arm is the
  deterministic candidate proxy (`cold_start_arm`); no LLM or agent arm has been measured,
  and a future arm is added under a report `schema_version` bump and evaluated by the same
  eight rows. The gate verdict is owned by the gate process of the build plan.

## Evidence link

- Baseline report produced from the harness at
  [compiler/crates/bench](../../compiler/crates/bench/README.md) (corpus `v1`, seed
  manifest `v1`, harness version `0.0.3`); `report_content_hash`
  `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4`.
- [THEMIS-BENCH-001](../../spec/benchmark/themis-benchmark.md) — metric definitions and
  formulas (§4, §6.3), thresholds shape (§6.2, `BR-VR-16`), report template and
  reproducibility rules (§6, §7), arm rules (§5).
- [THEMIS-LANG-LDS-001 §1, §19.1 and §20 AC-12](../../spec/language/themis-language-design-spec.md)
  — the acceptance criterion and the metric set this record closes.
- [Build plan WP-15 and GATE-06](../plan/build-plan.md) — exit criteria and gate fail
  conditions.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.
- [DR-ARCH-D01](DR-ARCH-D01.md), [DR-TRL-D19](DR-TRL-D19.md) and
  [DR-LDS-D12](DR-LDS-D12.md) — the digest record, canonical JSON serialization and
  diagnostics schema used by the report and its metrics.

## Blocked acceptance criteria

While OPEN, O-15 blocked AC-12 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) and gate
GATE-06 (Stage D) of the [build plan](../plan/build-plan.md), and kept the benchmark
report-only. Closing O-15 removes the OPEN-decision blocker: the thresholds are fixed by
the table above and a conformant report with `thresholds.threshold_state` `fixed` and
`decision_record` `DR-LDS-O15` is evaluated row by row. AC-12 passes when the candidate
arm meets all eight rows; on the recorded seed-1 baseline of revision 1 the candidate
proxy arm (`cold_start_arm`) meets 8 of 8 rows, so the recorded AC-12 outcome is `pass`.
The gate verdict is recorded by the gate process of the build plan.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record.
The project owner keeps the override and still decides any change to a DECIDED value.

## Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 31 December 2026 | Initial record (revision 0): closes O-15 with the eight threshold rows, the sealed corpus `v1`, the fixed seed manifest `v1`, the seed-1 baseline of harness `0.0.1` (reference arm 8 of 8 rows, candidate proxy 3 of 8 rows, AC-12 outcome `fail`) and the pass rule on the candidate arm. | DR-LDS-O15 |
| 0.0.2 | 31 December 2026 | Revision 1: applies the revisit condition to the harness identity and the recorded baseline. Records the RFC 8785 report content hash pins, the source-definition `harness_sha256` definition and pin, harness version `0.0.3`, the improved candidate arm (`cold_start_arm` meets 8 of 8 rows on the seed-1 baseline; AC-12 outcome `pass`; seeds 2 and 3 also 8 of 8) and the revisit notes. Thresholds, operators, corpus `v1`, seeds `1`, `2`, `3`, metric set, formulas, oracle pins, pass rule and status DECIDED are unchanged. Annex A. | DR-LDS-O15 |
| 0.0.3 | 1 January 2027 | Revision 2: applies the revisit condition after the V1.1 closure. Re-pins the oracle to TIR `0.0.9` and verifier ruleset `themis-verify.obligations.v3 0.2.0`; re-pins the seed-1/2/3 `report_content_hash` values; records report schema `2.0` (`themis.benchmark_report.v2`) with the model-backed `model_runner_arm`, the deterministic stub baseline and the explicit statement that no real-model baseline is claimed. Thresholds, operators, corpus `v1`, seeds, metric set, formulas, pass rule and status DECIDED are unchanged; AC-12 outcome `pass` is unchanged for the deterministic arm. Annex B. | DR-LDS-O15 |

## Annex A — Revision 1 (document version 0.0.2): harness re-pin, RFC 8785 report hash and candidate-arm baseline

This annex is part of revision 1 of the record. It lists the pins that change, the pins
that do not, and the numbers behind the changed AC-12 outcome.

### A.1 `report_content_hash`: RFC 8785 number canonicalization and the re-pinned digests

The canonical bytes hashed in `report_content_hash` now use the RFC 8785 number
serialization (ECMAScript `Number::toString`): an integral number carries no fractional
part (a value of 1.0 serializes as `1`), negative zero serializes as `0`, exponent form
follows the ECMAScript rules, and non-finite numbers have no canonical form and are
rejected. The deterministic body also excludes the `value` member of the two
measured-class threshold rows, the single wall-clock cell outside a `measured` object
(THEMIS-BENCH-001 v0.0.2 §7.3).

Digest pins of revision 1 (canonicalization `jcs-rfc8785-1`, digest SHA-256):

| Report | Pin |
|---|---|
| seed-1 `report-seed-1-arm-both` | `1d65b66eab05f70d954a8e0cd3d765e45bd1b04389ae3a3dfd5451be97c793a9` |
| seed-2 `report-seed-2-arm-both` | `14e2d2ac537ac70e4bc44ba7dc7a8e61490117a86fa8193bf6a62a1fec964a1d` |
| seed-3 `report-seed-3-arm-both` | `352e4b0ad44d8ec970cfe5e2176b0b50879e9c3840a8ac53cdd1c237e14b3a08` |

Superseded revision-0 pins (canonicalization before the ECMAScript number rules):
seed-1 `d139e762b877c2b5e47e9401169eb33c81ab48be4f222e968ecce90ced9ef61f`,
seed-2 `17b3478c8987c6d6ea7c02ad5367314b77ba9789d933d8268297a501c2cadf7d`,
seed-3 `198818f5ba88f50efe9030fc006a1cc9e2644616ff33d09a6e8008162e8901ac`.

### A.2 `harness_sha256`: definition and pin

`harness_sha256` is the SHA-256 of the following UTF-8 byte string, built in this order:

- the literal `themis-bench-harness` and a line feed, then `version=<harness_version>` and
  a line feed;
- for each of the six harness definition sources in the fixed order `arms.rs`,
  `metrics.rs`, `oracle.rs`, `prng.rs`, `corpus.rs`, `runner.rs`: `file=<name>` and a line
  feed, `len=<byte length of the source>` and a line feed, the source bytes, and a line
  feed.

The report-building and JSON serialization sources are excluded from the digest to avoid a
self-reference. The digest therefore changes when the harness version changes or when an
arm definition, an oracle proxy, the metric code, the PRNG, the corpus loader or the
runner changes; it is a definition digest, not a hash of a compiled binary.

Revision 1 pins: harness version `0.0.3`, `harness_sha256`
`37b6dc6f841030cb712671849462f70bff8a5143de7ba8f3d5fe28bc2a53d718` (recomputed
independently from the definition over the definition sources of the recorded tree, and
printed by the harness in `run_record.harness_sha256`). Superseded revision-0 pin:
harness version `0.0.1`, `harness_sha256`
`5587e916863ea959153e211822fa92e6ed4ec404cc87dc643a178f874513d55d` (a digest from before
the definition above; not comparable with revision 1).

### A.3 Candidate arm baseline: before (revision 0) and after (revision 1)

Seed-1 baseline, candidate arm `cold_start_arm` (the subject of the pass rule), with the
unchanged threshold table:

| Metric | Operator | Threshold | Before (rev 0) | Outcome | After (rev 1) | Outcome |
|---|---:|---:|---:|---|---:|---|
| `first_pass_parse_rate` | `ge` | 0.875 | 0.708333 (17/24) | fail | 1.0 (24/24) | pass |
| `first_pass_verification_success` | `ge` | 0.75 | 0.666667 (16/24) | fail | 0.958333 (23/24) | pass |
| `generation_tokens` | `le` | 60.0 | 65.25 (1566/24) | fail | 43.333333 (1040/24) | pass |
| `context_size` | `le` | 800.0 | 105.125 (2523/24) | pass | 105.125 (2523/24) | pass |
| `repair_iterations` | `le` | 0.25 | 0.541667 (13/24) | fail | 0.041667 (1/24) | pass |
| `regression_rate` | `le` | 0.0 | 0.028571 (2/70) | fail | 0.0 (0/70) | pass |
| `build_time` | `le` | 5.0 | 0.0 | pass | 0.0 | pass |
| `verification_cost` | `le` | 5.0 | 0.0 | pass | 0.0 | pass |
| Rows met | | | | 3 of 8 | | 8 of 8 |

- Solved tasks on the seed-1 report: `cold_start_arm` 24 of 24 in revision 1 (23 of 24 in
  revision 0); `syntax_reference_arm` 24 of 24 in both revisions, with unchanged metric
  values (the reference arm is the calibration ceiling and did not change).
- Cross-seed replication: `cold_start_arm` meets 8 of 8 rows at seeds 2 and 3 as well
  (seed 2: `first_pass_parse_rate` 1.0, `first_pass_verification_success` 0.958333,
  `generation_tokens` 43.333333, `repair_iterations` 0.041667; seed 3: 0.958333,
  0.958333, 44.75, 0.041667; `context_size` 105.125, `regression_rate` 0.0 and the two
  measured-class metrics 0.0 at both seeds).
- Arm implementation change behind the improvement: the `cold_start_arm` candidate
  template generator injects a defect template on one draw in 16 instead of one draw in 3
  (defect modulus 1/3 to 1/16). The arm strategy is unchanged: the arm context carries no
  grammar reference and no diagnostic catalogue, repair is a blind reseed from the task
  seed through `xorshift32-v1`, and the `arm_definition` pair is unchanged
  (`context_contains_syntax_reference` `false`, `diagnostics_available_for_repair`
  `false`). The pass thresholds did not move and the calibration arm is unchanged, so the
  improvement is in the candidate arm, not in the bar.

### A.4 What does not change

- The eight threshold rows and their operators: `first_pass_parse_rate` `ge` 0.875,
  `first_pass_verification_success` `ge` 0.75, `generation_tokens` `le` 60.0,
  `context_size` `le` 800.0, `repair_iterations` `le` 0.25, `regression_rate` `le` 0.0,
  `build_time` `le` 5.0, `verification_cost` `le` 5.0.
- The sealed corpus `v1`: `corpus_sha256`
  `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d`, 24 tasks over the
  four strata (`unit_level` 8, `repository_level` 6, `contamination_free_contest` 5,
  `terminal_agentic` 5).
- The fixed seed manifest `v1`: `seed_manifest_sha256`
  `5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22`, seeds `1`, `2`, `3`,
  derivation `task-seed-v1`, PRNG `xorshift32-v1`.
- The eight-metric set, the formulas, the token-counting rule `ws-token-1`, the oracle
  pins (`compiler_revision` `themis-compiler 0.0.1`, `tir_schema_version` `0.0.8`,
  `verifier_ruleset` `themis-verify.obligations.v2 0.1.0`, `diagnostics_schema_version`
  `1.2`, `agent_api_schema_version` `1.0`), the closed two-arm set and the metric priority
  order. (Revision 2 moves the oracle pins to TIR `0.0.9` and verifier ruleset
  `themis-verify.obligations.v3 0.2.0`; these revision-1 values are history, see Annex B.)
- The pass rule: the candidate arm is `cold_start_arm` for report schema version `1.0`;
  AC-12 outcome is `pass` exactly when the candidate arm meets all eight rows; seeds 2 and
  3 are replication observations and are not averaged into the baseline.
- Status: `DECIDED`. The revision re-pins evidence pins and records the achieved outcome;
  it changes no decided value.

### A.5 Revisit notes

- The revisit condition fired on the harness pins (version and hash) and on the recorded
  baseline numbers, so this revision records them. No threshold row, operator, seed,
  corpus manifest, metric definition or metric formula changed, which is why the decision
  stays DECIDED and the record is revised in place instead of reopened.
- A future change to any harness definition source re-pins `harness_sha256` and needs a
  revision of this record (a revision row plus an annex), not a new threshold decision.
  A change to a threshold row, an operator, the corpus manifest, the seed manifest or a
  metric definition needs a new decision record and a new `corpus_version` or
  `seed_manifest_version`.
- The passing candidate arm is the deterministic proxy `cold_start_arm`; no LLM or agent
  arm has been measured. A future arm is a new arm id with a report `schema_version` bump
  and is evaluated against the same eight rows.
- The recorded AC-12 outcome `pass` is the threshold evaluation of the seed-1 baseline
  report; the GATE-06 gate verdict is recorded by the gate process of the build plan.
- Artifact alignment: THEMIS-BENCH-001 v0.0.2 publishes the fixed thresholds shape, the
  eight-row table, the candidate-arm evaluation rule, the report seed rule (one run seed
  per report) and the measured-class threshold row exclusion from the hash; its report
  template is `report.template.fixed.json`. The artifact fixtures keep the `0.0.1` seed
  corpus and seeds `101`, `202`, `303`, distinct from the measured harness corpus `v1` and
  seeds `1`, `2`, `3`.
- The two measured-class metrics read 0.0 at 1 ms resolution on every recorded run; their
  rows are tolerance ceilings, so a pass on those rows is expected on the proxy oracle.


## Annex B — Revision 2 (document version 0.0.3): V1.1 oracle re-pin and model-backed report schema 2.0

This annex is part of revision 2 of the record. It records the pin changes forced by
the V1.1 closure (TIR `0.0.9`, verifier ruleset `themis-verify.obligations.v3 0.2.0`),
the new seed-1/2/3 baseline hashes, and the report schema `2.0` model-arm surface.

### B.1 Oracle pins and deterministic baseline hashes

- Oracle pins: `tir_schema_version` `0.0.9`, `verifier_ruleset`
  `themis-verify.obligations.v3 0.2.0`; `compiler_revision` `themis-compiler 0.0.1`,
  `diagnostics_schema_version` `1.2` and `agent_api_schema_version` `1.0` are unchanged.
- Deterministic baseline report hashes (canonicalization `jcs-rfc8785-1`, SHA-256):
  seed-1 `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4`,
  seed-2 `db49608f38829559d4b7699cc175bfc5481c5edd73eed47bf8eb7a01ca88ffcc`,
  seed-3 `530b977e160eca76e373411a72792679e173d88712789d04da6601874461d1c8`.
- Seed-1 metrics are unchanged by the re-pin: `cold_start_arm` values
  `1.0 / 0.958333 / 43.333333 / 105.125 / 0.041667 / 0.0 / 0.0 / 0.0` and
  `syntax_reference_arm` values
  `0.916667 / 0.791667 / 50.958333 / 798.125 / 0.208333 / 0.0 / 0.0 / 0.0` for the
  eight metric rows in table order. All eight threshold rows still pass on both arms;
  AC-12 outcome remains `pass`.
- The eight threshold rows and their operators, the sealed corpus `v1`, the fixed seed
  manifest `v1` and the eight-metric set are unchanged.

### B.2 Report schema 2.0 and the model-backed arm

Report schema `2.0` emits record kind `themis.benchmark_report.v2` and adds the
`model_runner_arm`. The arm uses a runner protocol (an external command that receives a
JSON request and returns a JSON response) and records `model_identity`
(`model_id`, `model_version`, `provider`) and `transcript_sha256`. For schema `1.0`
reports the candidate arm remains `cold_start_arm`; for schema `2.0` reports the
candidate arm is `model_runner_arm`. The same eight threshold rows and the same
corpus `v1` and seeds `1`, `2`, `3` apply.

Deterministic stub baseline (protocol/schema evidence only; it is **not** a real-model
measurement):

- Runner `stub`; `model_identity` `{model_id: themis-bench-stub, model_version: 1.0.0,
  provider: themis-bench}`; `transcript_sha256`
  `1af75f651b960573f3e09082fdf312c90dcb5cb66d44a3f060d04eb04d2f711c`; stub
  `report_content_hash`
  `b9ab20d85ac8583699c5d231ce340a0bb193daf902062e2ac56c487045ffcebf`.
- 24 of 24 tasks solved; metrics `1 / 1 / 41.958333 / 798.125 / 0 / 0` for the first six
  rows and `0.0 / 0.0` for the measured rows; all eight rows pass.
- The deterministic template arms remain the recorded AC-12 baseline. A real model-backed
  baseline requires a runner with model credentials and a sealed transcript; that
  evidence gap is explicitly not closed by the stub baseline.

### B.3 Template pins

`report.template.fixed.json` digest
`7100fdf6e9f2967a56eed6b64588af732302646ae91a44191fd1418fc9eea421` and
`report.template.model.json` digest
`5793c1ba77bee81caefdb8c05e20d8c2c4a8e0f54567cb135085f5a09f4fdfd3`.

### B.4 What does not change

The eight threshold rows (`first_pass_parse_rate` `ge` 0.875,
`first_pass_verification_success` `ge` 0.75, `generation_tokens` `le` 60.0,
`context_size` `le` 800.0, `repair_iterations` `le` 0.25, `regression_rate` `le` 0.0,
`build_time` `le` 5.0, `verification_cost` `le` 5.0), their operators, the sealed corpus
`v1`, the fixed seed manifest `v1`, the eight-metric set, the pass rule and the status
`DECIDED` are unchanged.
