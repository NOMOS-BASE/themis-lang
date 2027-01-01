# Agent benchmark suite (Stage D, WP-15, GATE-06)

Independent black-box suite for the agent benchmark (THEMIS-BENCH-001) and
decision record DR-LDS-O15, driven through the released `themis-bench`
binary (`run`, `verify`, `--help`). It covers the schema 1.0 two-arm report
and the schema 2.0 model-backed report (deterministic stub runner and the
external `themis-bench-runner-v1` process protocol).

The runner builds `themis-bench` in `compiler/target/release` when needed,
runs the benchmark against the sealed corpus `v1` and fixed seed manifest
`v1` under `compiler/crates/bench/corpus/`, and parses the thresholds,
baseline values, hashes and seed list live from
`docs/decisions/DR-LDS-O15.md`. No compiler source, spec or fixture is
modified; negative cases work on temporary copies of the corpus.

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/bench/run_bench_suite.py
```

Python 3 standard library only, ASCII only, no network. A passing run prints
one line per case and `ALL N CASES PASS`; any failure prints the failed checks
and `P/N CASES PASS, K FAILED` with exit 1. `RESULTS.json` and `RESULTS.md` are
deterministic (no timestamps, durations, absolute paths or process ids); two
consecutive runs produce byte-identical files.

## Layout

```text
tests/bench/run_bench_suite.py     runner
tests/bench/RESULTS.json           recorded per-case checks and metric table
tests/bench/RESULTS.md             recorded run summary, metric table, case table
tests/bench/FEATURE-MAP.md         requirement to case map
tests/bench/README.md              this file
```

## Cases

28 cases, B01-B28: B01-B21 are the schema 1.0 sweep (19 cases plus the two
independent digest cases B20-B21 and the single-arm cases B19/B23); B24-B28
cover report schema 2.0 and the model-backed arm:

- B01-B02: `--help` usage and `verify` output (24 tasks, four strata counts,
  corpus and seed manifest hashes).
- B03-B04: sealed corpus manifest and fixed seed manifest: recomputed JCS
  SHA-256 over `corpus_sha256`-omitted manifest and whole seed manifest, task
  record hashes, sorted unique task ids, `corpus_version` and
  `seed_manifest_version` `v1`, seeds `1`, `2`, `3` and the fixed derivation
  and PRNG rules, all matching DR-LDS-O15.
- B05-B06: seed-1 run twice: `--deterministic-out` files byte-identical
  and equal to the independent RFC 8785 canonical bytes of the report with
  hash exclusions stripped; `report_content_hash` identical; baseline identity
  (`report-seed-1-arm-both`, `report_content_hash` `b1f599bd...` under the
  closure oracle pins TIR `0.0.9` and verifier ruleset
  `themis-verify.obligations.v3 0.2.0`, solved counts 24 and 24, six
  deterministic metrics equal the DR baseline table, thresholds `fixed` for
  `DR-LDS-O15` with eight rows and `ac12_outcome` `pass`).
- B07-B08: the eight metrics per arm with units and classes; the six
  deterministic aggregates and the two measured aggregates recompute from the
  per-task rows.
- B09-B10: the eight fixed threshold rows of DR-LDS-O15 (operators and
  thresholds parsed live), emitted in the report with the closed
  `{metric, operator, threshold, value, outcome}` shape, evaluated per metric
  and per arm: both `syntax_reference_arm` and candidate `cold_start_arm` meet
  8 of 8 rows on the seed-1 baseline, every row `outcome` is `pass` and
  `ac12_outcome` is `pass`, matching the DR baseline.
- B11-B13: 24 tasks across four strata (unit 8, repository 6, contamination
  free 5, terminal agentic 5), ordered per-task rows per arm; every task
  record is closed, carries `expected_checks` with closed check records and
  the stratum shape rules; held-out flags only on the contamination-free
  stratum; task-seed derivation distinct within each seed and no task seed
  value reused across seeds 1, 2 and 3.
- B14: report template conformance: closed top-level members, record kinds,
  `run_record` with harness version `0.0.3`, the `harness_sha256` definition
  digest recomputed from the Annex A.2 sources and oracle pins matching
  DR-LDS-O15, `thresholds` in the `fixed` state (`DR-LDS-O15`, eight rows,
  `ac12_outcome` `pass`), summary derivation and limitations, and
  `report_content_hash` recomputation.
- B15-B17: negatives: wrong corpus path, tampered task record (unknown
  member), tampered corpus manifest (`task_count` mismatch) and duplicate
  seed all rejected with exit 1; invalid seed, unknown arm, unknown flag and
  unknown command exit 2.
- B18: seeds 2 and 3 reproduce the DR cross-seed `report_content_hash` values
  `db49608f...` and `530b977e...`, each with `fixed` thresholds, eight rows
  evaluated on the candidate arm and `ac12_outcome` `pass`.
- B19: single-arm `--arm cold_start_arm` run records the single-arm
  limitation, recomputes its hash and evaluates the eight fixed rows on the
  remaining candidate arm.
- B20: independent RFC 8785 serializer (ES6 number rules, UTF-16 key order,
  control-character escapes): recomputes the recorded `report_content_hash`
  from the parsed report, checks the pre-ES6 revision-0 pin differs, and
  checks the hash exclusion rules (measured-class threshold row `value` and
  every `measured` member excluded, deterministic metric change alters the
  hash, object member order does not).
- B21: `harness_sha256` as a definition digest: recomputed from harness
  version `0.0.3` and the six definition sources (`arms.rs`, `metrics.rs`,
  `oracle.rs`, `prng.rs`, `corpus.rs`, `runner.rs`) using the exact Annex A.2
  byte layout; equals the recorded and DR pin `f4f60026...`, is not the
  version label, and changes when the version string or a definition source
  changes.
- B24-B28 (report schema 2.0, model-backed arm; THEMIS-BENCH-001 0.0.5
  sections 5.5, 5.6, 6.1.1, 6.2): the built-in deterministic stub
  (`--model-runner stub`) emits `themis.benchmark_report.v2` with three arms
  (`syntax_reference_arm`, `cold_start_arm`, `model_runner_arm`), `run_record`
  harness version `0.1.0` and the nine-source schema 2.0 definition digest,
  the closed `model_run {protocol_version, runner, model_identity, transcript,
  transcript_sha256}` object, a 24-entry attempt-0 transcript in corpus order,
  the eight DR-LDS-O15 rows evaluated on the candidate arm `model_runner_arm`
  (all `pass`, `ac12_outcome` `pass`), and a `report_content_hash` that
  commits to the model identity, transcript and model-arm metrics while still
  excluding `measured` and the measured-class threshold row values. The
  external stub `spec/benchmark/model-runner-stub.py` is driven through the
  real stdin/stdout runner process and yields the same model metrics, task
  rows and transcript hash as the built-in stub (runner label differs). B26
  pins candidate-arm selection: the threshold rows take the model arm values
  (`first_pass_verification_success` `1` vs cold `0.958333`; `context_size`
  `798.125` vs cold `105.125`), not the cold-start baseline. B27 exercises
  the protocol failure modes (runner closing stdout, invalid JSON, wrong
  protocol, changed model identity, mismatched candidate files, `--arm` or
  `--both` combined with `--model-runner`, missing runner value, `--arm
  model_runner_arm`). B28 drives a repair attempt: a runner returns the
  unchanged seed first for `task-unit-0001` and the clean candidate second,
  and the suite checks that request `diagnostic_codes` and
  `previous_candidate` are populated on attempt 2, that the task row records
  `repair_iterations` `1`, that `generation_tokens` sums both candidate texts,
  and that the transcript has two ordered entries for that task.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- Harness version `0.0.3` emits `thresholds.threshold_state` `fixed` with
  `decision_record` `DR-LDS-O15`, the eight evaluated rows
  `{metric, operator, threshold, value, outcome}` for the candidate arm
  `cold_start_arm`, and `ac12_outcome` `pass` on the seed-1 baseline (and at
  seeds 2 and 3). The measured-class row `value` cells are excluded from
  `report_content_hash` by THEMIS-BENCH-001 v0.0.2 section 7.3.
- `harness_sha256` is a definition digest, not a build artifact hash: it
  changes when the harness version or any of the six definition sources
  change, and is recorded in `run_record.harness_sha256`.
- The two measured-class metrics are wall-clock values at 1 ms resolution:
  `build_time` and `verification_cost` read 0.0 on the recorded runs and can
  read small non-zero values across runs (for example mean 0.041667 ms);
  they are excluded from deterministic equality.
  `verifier_peak_rss_bytes` is recorded as 0.
- Seed-1 both arms solve 24 of 24 tasks.
- Schema 2.0 stub baseline (seed 1, built-in `stub` runner): model arm solves
  24 of 24 tasks; deterministic metrics `first_pass_parse_rate` `1`,
  `first_pass_verification_success` `1`, `generation_tokens` `41.958333`,
  `context_size` `798.125`, `repair_iterations` `0`, `regression_rate` `0`;
  all eight DR-LDS-O15 rows `pass`; `transcript_sha256`
  `1af75f65...`; `report_content_hash` `b9ab20d8...` (oracle pins TIR 0.0.9 and
  verifier ruleset v3 0.2.0; the seed-1 two-arm baseline hash is `b1f599bd...`). This is a deterministic
  protocol/schema baseline from the stub, not a real-model baseline: no
  real-model run is recorded in the repository and a real-model report needs
  a runner with model credentials and a separate publication.
- A single-arm run (`--arm <arm_id>`) is a partial run artifact, not a
  `themis.benchmark_report.v1` record (THEMIS-BENCH-001 0.0.4 sections 5.1 and
  6.1, BR-VR-14); it uses `report_id` `report-seed-1-arm-cold-start-arm` and
  appends a single-arm limitation line.
