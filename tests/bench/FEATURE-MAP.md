# Benchmark suite: requirement to case map

Sources: `spec/benchmark/themis-benchmark.md` (THEMIS-BENCH-001),
`docs/decisions/DR-LDS-O15.md`, `spec/language/themis-language-design-spec.md`
(AC-12), and the Stage D QA acceptance criteria.

| Requirement | Case ids |
|---|---|
| Fixed corpus and seeds reproducible by hash (`BR-VR-09`, `BR-VR-11`, GATE-06) | B03, B04 |
| Sealed corpus manifest structure and task record hashes | B03 |
| Fixed seed manifest: seeds 1, 2, 3, derivation and PRNG rules | B04, B13 |
| Seed-1 report reproducible twice, deterministic section byte-identical, independent RFC 8785 bytes | B05, B20 |
| Report identity and content hash equal the DR-LDS-O15 baseline | B06, B14 |
| Independent RFC 8785 recompute, old pin differs, hash exclusion rules, member order invariance (`BR-VR-17`) | B20 |
| `harness_sha256` definition digest from Annex A.2 sources, sensitive to version and source changes (`BR-VR-20`) | B21 |
| Eight-metric set present per arm with units and classes | B07 |
| Metric aggregates recompute from per-task rows (`BR-VR-15`) | B08 |
| DR-LDS-O15 fixes exactly eight threshold rows over the eight metrics | B09 |
| Threshold evaluation per metric and per arm matches the DR baseline (AC-12, GATE-06) | B10 |
| Task count at least 24 across four strata with minimum counts | B11 |
| Per-task rows ordered per arm with matching stratum (`BR-VR-15`) | B11 |
| Every task has `expected_checks` and stratum shape rules (`BR-VR-02`) | B12 |
| Held-out held-out contest tasks and distinct task seed derivation (`BR-VR-10`) | B13 |
| Report template conformance: closed members, thresholds shape, summary, limitations (`BR-VR-16`, `BR-VR-19`) | B14 |
| Negative: wrong corpus path rejected | B15 |
| Negative: tampered task record, corpus manifest and duplicate seed rejected | B16 |
| Negative: invalid seed, unknown arm, unknown flag exit 2 | B17 |
| Seeds 2 and 3 reproduce the DR cross-seed report hashes | B18 |
| Single-arm run records limitation and recomputes hash (`BR-VR-07`) | B19 |
| Model-backed arm report schema 2.0 with three arms, model identity and transcript hash (`BR-VR-21`, `BR-VR-22`, `BR-VR-24`, `BR-VR-25`) | B24 |
| Schema 2.0 thresholds evaluated on candidate arm `model_runner_arm`, not `cold_start_arm` (`BR-VR-23`) | B24, B26 |
| Deterministic stub parity between built-in stub and external runner process (`BR-13`, `BR-14`) | B25 |
| Model runner protocol failure modes: closed stdout, invalid JSON, wrong protocol, changed identity, mismatched files, CLI conflicts (`BR-13`, `BR-15`) | B27 |
| Model repair attempt: `diagnostic_codes` and `previous_candidate` requests, transcript and token recomputation (`BR-VR-22`, `BR-VR-24`) | B28 |
| ASCII/English tracked, python3 stdlib runner | suite files are ASCII; runner imports stdlib only |
