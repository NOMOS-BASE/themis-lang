# Benchmark suite results

Deterministic record of the last run; no timestamps, paths or process ids.

- Total: 28
- Passed: 28
- Failed: 0

## Metric x arm x threshold (DR-LDS-O15, seed 1)

| Metric | Operator | Threshold | syntax_reference_arm | syntax pass | cold_start_arm | cold pass |
|---|---|---:|---:|---|---:|---|
| first_pass_parse_rate | ge | 0.875 | 0.916667 | PASS | 1 | PASS |
| first_pass_verification_success | ge | 0.75 | 0.791667 | PASS | 0.958333 | PASS |
| generation_tokens | le | 60.0 | 50.958333 | PASS | 43.333333 | PASS |
| context_size | le | 800.0 | 798.125 | PASS | 105.125 | PASS |
| repair_iterations | le | 0.25 | 0.208333 | PASS | 0.041667 | PASS |
| regression_rate | le | 0.0 | 0 | PASS | 0 | PASS |
| build_time | le | 5.0 | measured-class | PASS | measured-class | PASS |
| verification_cost | le | 5.0 | measured-class | PASS | measured-class | PASS |

- Reference arm rows met: 8/8 (`syntax_reference_arm`)
- Candidate arm rows met: 8/8 (`cold_start_arm`)
- AC-12 outcome implied by the fixed rows: `pass`
- report_content_hash (seed 1): `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4`
- corpus_sha256: `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d`
- seed_manifest_sha256: `5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22`

## Model arm stub baseline (report schema 2.0, DR-LDS-O15, seed 1)

- record_kind: `themis.benchmark_report.v2` schema_version `2.0`
- runner: `stub`; model identity `{"model_id": "themis-bench-stub", "model_version": "1.0.0", "provider": "themis-bench"}`
- candidate arm: `model_runner_arm`; rows met 8/8; AC-12 outcome `pass`
- harness_version: `0.1.0`; harness_sha256: `3d09690be51597a2e1dbca9211e999c8f008654fe9a1ddf93ca0a8d588ebb632`
- transcript_sha256: `1af75f651b960573f3e09082fdf312c90dcb5cb66d44a3f060d04eb04d2f711c`
- report_content_hash: `92b3d8f7c6173f28435d6494ae8ba305301ba64f13167c2af823190de20cf8fd`
- This is a deterministic protocol/schema baseline from the built-in stub, not a real language-model baseline.

| Metric | model_runner_arm | model pass |
|---|---:|---|
| first_pass_parse_rate | 1 | PASS |
| first_pass_verification_success | 1 | PASS |
| generation_tokens | 41.958333 | PASS |
| context_size | 798.125 | PASS |
| repair_iterations | 0 | PASS |
| regression_rate | 0 | PASS |
| build_time | measured-class | PASS |
| verification_cost | measured-class | PASS |

## Cases


| Case | Title | Result | Checks | Spec |
|---|---|---|---|---|
| B01 | themis-bench --help prints usage with both arms | PASS | 3 | THEMIS-BENCH-001 5; CLI contract |
| B02 | themis-bench verify reports 24 tasks, four strata and both hashes | PASS | 6 | THEMIS-BENCH-001 3; BR-VR-09 |
| B03 | sealed corpus manifest hash recomputes and matches DR-LDS-O15 | PASS | 37 | THEMIS-BENCH-001 3.3; BR-VR-09; GATE-06 |
| B04 | fixed seed manifest hash, seeds and rules match DR-LDS-O15 | PASS | 11 | THEMIS-BENCH-001 4; BR-VR-11 |
| B05 | seed-1 report reproducible twice with identical deterministic section | PASS | 11 | THEMIS-BENCH-001 7; BR-VR-17 |
| B06 | seed-1 baseline report identity, content hash and DR metric values | PASS | 41 | DR-LDS-O15; THEMIS-BENCH-001 7 |
| B07 | eight metrics present per arm with units, classes and aggregates | PASS | 110 | THEMIS-BENCH-001 4, 6.3 |
| B08 | eight metric aggregates and measured metrics recompute from task rows | PASS | 50 | THEMIS-BENCH-001 6.3; BR-VR-15 |
| B09 | DR-LDS-O15 fixes exactly eight threshold rows over the eight metrics | PASS | 63 | DR-LDS-O15 thresholds table; THEMIS-BENCH-001 6.2 |
| B10 | threshold evaluation per metric and arm matches DR-LDS-O15 baseline | PASS | 57 | DR-LDS-O15 pass rule; AC-12; GATE-06 |
| B11 | 24 tasks cover four strata and both arms carry ordered task rows | PASS | 106 | THEMIS-BENCH-001 2, 6; BR-VR-19 |
| B12 | every task has expected_checks and stratum shape rules | PASS | 758 | THEMIS-BENCH-001 2, 3.1, 3.2; BR-VR-02 |
| B13 | held-out strata flagged and task seed derivation distinct per seed | PASS | 37 | THEMIS-BENCH-001 2, 4; BR-VR-10 |
| B14 | report template conformance with O-15 reference and per-task rows | PASS | 69 | THEMIS-BENCH-001 6, 6.2, 7; BR-VR-16, 19 |
| B15 | negative: wrong corpus path rejected with exit 1 | PASS | 3 | THEMIS-BENCH-001 3; GATE-06 |
| B16 | negative: tampered task record, manifest and duplicate seed rejected | PASS | 8 | THEMIS-BENCH-001 3.3, 4; BR-VR-09, 11 |
| B17 | negative: invalid seed, unknown arm and unknown flag exit 2 | PASS | 7 | THEMIS-BENCH-001 5; CLI contract |
| B18 | seeds 2 and 3 reproduce the DR-LDS-O15 cross-seed report hashes | PASS | 46 | DR-LDS-O15 seed stability; THEMIS-BENCH-001 7 |
| B19 | single-arm cold_start_arm run records limitation and recomputes hash | PASS | 31 | THEMIS-BENCH-001 5.4, 6.3; BR-VR-07 |
| B20 | independent RFC 8785 recompute and hash exclusion rules match the recorded digest | PASS | 17 | THEMIS-BENCH-001 7.3; BR-VR-17; DR-LDS-O15 A.1 |
| B21 | harness_sha256 is the DR-LDS-O15 Annex A.2 definition digest, sensitive to version and sources | PASS | 9 | THEMIS-BENCH-001 7.6; BR-VR-20; DR-LDS-O15 A.2 |
| B22 | template fixture recomputes under independent RFC 8785, agrees with check-benchmark.py and covers the 1e-7 exponent form | PASS | 16 | THEMIS-BENCH-001 7.3; BR-VR-17; DR-LDS-O15 A.1 |
| B23 | syntax_reference_arm single-arm report has no candidate: null values, fail outcomes, ac12_outcome fail | PASS | 38 | THEMIS-BENCH-001 5.4, 6.2; BR-VR-16 |
| B24 | schema 2.0 stub model report: three arms, model_run identity and transcript hash, DR-LDS-O15 rows evaluated on model_runner_arm | PASS | 163 | THEMIS-BENCH-001 5.5, 6.1.1, 6.2, 7; BR-VR-21 to BR-VR-25; DR-LDS-O15 rev 2 |
| B25 | deterministic stub report is reproducible and the external stub script matches the built-in stub metrics and transcript hash | PASS | 16 | THEMIS-BENCH-001 5.6, 7; BR-13, BR-14 |
| B26 | schema 2.0 thresholds are evaluated on the model candidate arm, not on the cold-start reference baseline | PASS | 23 | THEMIS-BENCH-001 6.2; BR-VR-23; DR-LDS-O15 |
| B27 | negative: runner closed stdout, invalid JSON, wrong protocol, changed identity, mismatched files and CLI conflicts are rejected | PASS | 18 | THEMIS-BENCH-001 5.6; BR-13, BR-15 |
| B28 | model repair attempt: request diagnostic_codes and previous_candidate drive attempt 2, transcript hashes and generation_tokens recompute | PASS | 15 | THEMIS-BENCH-001 5.5, 5.6, 6.3; BR-VR-22, BR-VR-24 |
