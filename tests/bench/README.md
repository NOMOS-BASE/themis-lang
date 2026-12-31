# Agent benchmark suite (Stage D, WP-15, GATE-06)

Independent black-box suite for the agent benchmark (THEMIS-BENCH-001) and
decision record DR-LDS-O15, driven through the released `themis-bench`
binary (`run`, `verify`, `--help`).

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

19 cases, B01-B19:

- B01-B02: `--help` usage and `verify` output (24 tasks, four strata counts,
  corpus and seed manifest hashes).
- B03-B04: sealed corpus manifest and fixed seed manifest: recomputed JCS
  SHA-256 over `corpus_sha256`-omitted manifest and whole seed manifest, task
  record hashes, sorted unique task ids, `corpus_version` and
  `seed_manifest_version` `v1`, seeds `1`, `2`, `3` and the fixed derivation
  and PRNG rules, all matching DR-LDS-O15.
- B05-B06: seed-1 run twice: `--deterministic-out` files byte-identical,
  `report_content_hash` identical, deterministic part equals the report with
  every `measured` member stripped; baseline identity (`report-seed-1-arm-both`,
  `report_content_hash` `d139e762...`, solved counts 24 and 23, six
  deterministic metrics equal the DR baseline table).
- B07-B08: the eight metrics per arm with units and classes; the six
  deterministic aggregates and the two measured aggregates recompute from the
  per-task rows.
- B09-B10: the eight fixed threshold rows of DR-LDS-O15 (operators and
  thresholds parsed live), evaluated per metric and per arm: reference arm
  `syntax_reference_arm` meets 8 of 8, candidate arm `cold_start_arm` meets 3
  of 8 and fails first-pass parse rate, first-pass verification success,
  generation tokens, repair iterations and regression rate; the implied AC-12
  outcome is `fail`, matching the DR baseline.
- B11-B13: 24 tasks across four strata (unit 8, repository 6, contamination
  free 5, terminal agentic 5), ordered per-task rows per arm; every task
  record is closed, carries `expected_checks` with closed check records and
  the stratum shape rules; held-out flags only on the contamination-free
  stratum; task-seed derivation distinct within each seed and no task seed
  value reused across seeds 1, 2 and 3.
- B14: report template conformance: closed top-level members, record kinds,
  `run_record` with harness hash and oracle pins matching DR-LDS-O15,
  thresholds shape valid for the emitted state, summary derivation and
  limitations, and `report_content_hash` recomputation.
- B15-B17: negatives: wrong corpus path, tampered task record (unknown
  member), tampered corpus manifest (`task_count` mismatch) and duplicate
  seed all rejected with exit 1; invalid seed, unknown arm, unknown flag and
  unknown command exit 2.
- B18: seeds 2 and 3 reproduce the DR cross-seed `report_content_hash` values
  `17b3478c...` and `198818f5...`.
- B19: single-arm `--arm cold_start_arm` run records the single-arm
  limitation and recomputes its hash.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- The harness at the recorded commit still emits
  `thresholds.threshold_state` `open_report_only` with a null decision record,
  empty rows and `ac12_outcome` `report_only`, which is internally consistent
  with THEMIS-BENCH-001 rule `BR-VR-16`. DR-LDS-O15 records this as a
  follow-up harness change (emitting the `fixed` state with the eight rows and
  an evaluator). This suite evaluates the eight fixed rows itself from the
  decision record and reports the per metric per arm pass/fail table in
  `RESULTS.md`.
- The two measured-class metrics are wall-clock values at 1 ms resolution:
  `build_time` and `verification_cost` read 0.0 on the recorded runs and can
  read small non-zero values across runs (for example mean 0.041667 ms);
  they are excluded from deterministic equality.
  `verifier_peak_rss_bytes` is recorded as 0.
- Seed-1 `syntax_reference_arm` solves 24 of 24 tasks and `cold_start_arm`
  solves 23 of 24 (one terminal-agentic task unsolved).
- A single-arm run uses `report_id` `report-seed-1-arm-cold-start-arm` and
  appends a single-arm limitation line.
