# themis-bench

`themis-bench` is the std-only deterministic benchmark harness for
THEMIS-BENCH-001. It loads and validates the sealed v1 corpus and fixed seed
manifest, runs the two deterministic transcript arms in process against the
real compiler crates, and emits a `themis.benchmark_report.v1` record with the
eight required metrics and per-task rows.

The crate has no external dependencies, uses `#![forbid(unsafe_code)]`, and
makes no model or network call.

## How to run

From `compiler/`:

```sh
cargo run -p themis-bench -- verify
cargo run -p themis-bench -- run --seed 1 --both
cargo run -p themis-bench -- run --arm syntax_reference_arm --out report.json --deterministic-out report.det.json
cargo run -p themis-bench -- --help
```

`run` accepts `--corpus DIR`, `--seed N` (1 to 65535, default 1),
`--arm syntax_reference_arm|cold_start_arm|both` (default both), `--out FILE`
and `--deterministic-out FILE`. `--out` writes the report as JCS bytes plus a
trailing newline. `--deterministic-out` writes the JCS report with every member
named `measured` removed recursively; `report_content_hash` is kept.

Exit codes: 0 success, 1 runtime or corpus validation error (stderr
`themis-bench: <err>`), 2 invalid arguments or command line usage.

## Corpus layout and inventory

The default corpus directory is `compiler/crates/bench/corpus/`:

- `corpus.json`: sealed corpus manifest `themis.benchmark_corpus.v1`
- `seed_manifest.json`: fixed seed manifest `themis.benchmark_seed_manifest.v1`
- `tasks/task-*.json`: 24 task records `themis.benchmark_task.v1`
- `grammar_reference.txt`: syntax-reference context for the reference arm

Task inventory (24 tasks):

| Stratum | Tasks |
|---|---:|
| `unit_level` | 8 |
| `repository_level` | 6 |
| `contamination_free_contest` | 5 |
| `terminal_agentic` | 5 |

Fixed manifest values:

- `corpus_version`: `v1`
- `corpus_sha256`: `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d`
- `seed_manifest_version`: `v1`
- `seed_manifest_sha256`: `5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22`
- seeds: `[1, 2, 3]` in the seed manifest
- derivation: `task-seed-v1`; PRNG: `xorshift32-v1`

Loading is closed-world: unknown members, missing required members, non-ASCII
source fields, bad strata shapes, duplicate keys, bad task hashes or a bad
manifest digest are rejected with an error and never panic.

## The eight metrics

Each arm row reports these metric keys:

1. `first_pass_parse_rate`: count of tasks whose candidate 1 parses cleanly
   divided by N task rows; unit fraction.
2. `first_pass_verification_success`: count of tasks whose candidate 1 passes
   every expected check divided by N; unit fraction.
3. `generation_tokens`: sum of whitespace-run token counts over every candidate
   text submitted for all tasks, divided by N; unit tokens.
4. `context_size`: sum of whitespace-run token counts of each arm context string,
   divided by N; unit tokens.
5. `repair_iterations`: sum of repair iterations per task divided by N; unit
   count (`0` when candidate 1 passes; equals the task cap when unsolved).
6. `regression_rate`: sum of regressed baseline checks divided by sum of
   baseline checks; unit fraction. Baseline checks are seed-passing checks with
   `expect: pass`; a solved task never regresses.
7. `build_time`: sum of measured build milliseconds over submitted candidates,
   divided by N; unit milliseconds. This is a measured-class metric: its
   arm-level aggregate is `null` in `metrics` and its value lives in
   `measured.metrics.build_time`.
8. `verification_cost`: sum of measured verifier milliseconds over submitted
   candidates, divided by N; unit milliseconds. It is measured-class: aggregate
   `null` in `metrics`, value in `measured.metrics.verification_cost`.

Values are exact rational numerators and denominators with `value` rounded to
six decimal places using round-half-to-even.

## Recorded implementation decisions

- `corpus_version` uses the literal label `v1` required by the benchmark card,
  not a semver string; the same label rule applies to `seed_manifest_version`.
- `corpus_sha256` is computed over the JCS bytes of the corpus manifest object
  with the `corpus_sha256` member itself removed. `seed_manifest_sha256` is
  computed over the JCS bytes of the whole seed manifest record.
- `report.seeds` is the array of run seed(s) used for this report, namely one
  element for the selected single seed. It does not copy all three fixed
  manifest seeds.
- A single-arm run (`--arm <arm_id>`) is a partial run artifact: it contains
  one arm row only and adds a limitation naming the arm that was not run. It is
  not a `themis.benchmark_report.v1` record (THEMIS-BENCH-001 0.0.4 sections
  5.1 and 6.1, BR-VR-14): it fails report schema version 1.0 validation and is
  not published as an AC-12 report. A two-arm report (`--both`) has `report_id`
  suffix `both` and is the report record shape.
- Build oracle proxy: the build check runs in-process `themis-llvm`
  `lower_document` on canonical TIR and treats success with non-empty LLVM IR
  as a build pass; the reported artifact hash is the SHA-256 of those IR bytes.
  It is documented as a proxy for an out-of-process native-arm64 clang link.
- Run oracle proxy: the run check uses the deterministic
  `themis-tir-opt::eval` reference evaluator over `themis-vm`, not a native
  executable. `Ok(I64(n))` maps to exit 0 with stdout `n`, `Ok(Unit)` to exit 0
  with empty stdout, `Ok(Bool)` to exit 0 with `true` or `false`, and an error
  maps to exit 1 with empty stdout.
- `verifier_calls` counts every `verify_bytes` call made whenever canonical TIR
  exists (including tasks without a `tir_verify` check). `verification_cost` is
  wall-clock time around those calls and can be `0` at millisecond resolution.
- `verifier_peak_rss_bytes` is always recorded as `0` because std provides no
  portable RSS query.
- Arm strategies: `syntax_reference_arm` re-emits each module from the
  THEMIS-GRAMMAR-REF-001 Module/Fn template lines (context includes the
  grammar reference text) and repairs from structured diagnostic codes (SYN-*
  rebuilds from the template, TYP-* rewrites recipe bodies); `cold_start_arm`
  uses raw seed-text substitution without the grammar reference and reseeds
  blindly from `xorshift32-v1` without reading diagnostics. Both arms are
  deterministic transcript generators, not LLM arms.
- Run-checked corpus tasks use only the arithmetic the deterministic
  `themis-tir-opt::eval` / `themis-vm` subset supports (add, sub, mul,
  comparisons, calls); `rem` and `div` appear only in parse/typecheck-only
  contest tasks so the run oracle is total and real.
- Measured separation: wall-clock values live only under members named
  `measured`. `report_content_hash` hashes the JCS report with
  `report_content_hash` and every `measured` member removed at every depth.
- To compare two runs deterministically, check that `report_content_hash`
  values are identical and that two `--deterministic-out` files are
  byte-identical. They contain no measured values; a differing deterministic
  member changes the hash and is a harness defect.
- Thresholds are open under O-15. Every report is report-only with
  `threshold_state` `open_report_only`, `decision_record` null, empty
  `thresholds.rows` and `ac12_outcome` `report_only`; AC-12 cannot pass until
  the decision record closing O-15 exists.
