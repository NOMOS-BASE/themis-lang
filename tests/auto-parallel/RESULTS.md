# Automatic-parallelization Stage A results

Recorded run of `python3 tests/auto-parallel/run_auto_parallel_suite.py --write-results`.

- Base commit: `33edf87`
- Binary profile: `release` (`compiler/target/release/themis-parallel-analyze`)
- Recorded (UTC): 2027-01-01T22:53:29Z
- Fixture cases: 11/11 passed
- CLI checks: 7/7 passed

## Fixture results

| Fixture | Result | Evidence |
|---|---|---|
| `below_threshold` | PASS | candidates=0 rejected=1 not_pure=0 |
| `checked_arithmetic_trap` | PASS | candidates=0 rejected=1 not_pure=2 |
| `dependent_let_pair` | PASS | candidates=0 rejected=1 not_pure=0 |
| `effects_memory_mutate` | PASS | candidates=0 rejected=1 not_pure=2 |
| `loop_not_bounded` | PASS | candidates=0 rejected=0 not_pure=1 |
| `pure_call_args` | PASS | candidates=1 rejected=0 not_pure=0 |
| `pure_const_arithmetic` | PASS | candidates=1 rejected=0 not_pure=0 |
| `pure_float_arithmetic` | PASS | candidates=1 rejected=0 not_pure=0 |
| `pure_lets` | PASS | candidates=1 rejected=0 not_pure=0 |
| `recursion_factorial` | PASS | candidates=0 rejected=1 not_pure=2 |
| `structured_tasks` | PASS | candidates=0 rejected=0 not_pure=1 |

## CLI checks

| Check | Result | Evidence |
|---|---|---|
| `version` | PASS | themis-parallel-analyze 0.1.0 |
| `min_cost_disables` | PASS | pure_lets --min-cost 100 -> 0 candidates, below_cost_threshold |
| `min_cost_enables` | PASS | below_threshold --min-cost 1 -> 1 candidate (6 units) |
| `invalid_tir_document` | PASS | exit 1, themis-parallel-analyze: invalid TIR document: TIR-21: missing required field canonical_fo |
| `malformed_json` | PASS | exit 1 |
| `missing_input` | PASS | exit 1 |
| `invalid_min_cost` | PASS | exit 2 |

## What this records

- Positive fixtures: `pure_lets` (independent pure-total let RHS), `pure_call_args` (independent pure-total call arguments), `pure_const_arithmetic` (constant i64 checked add proven in range), `pure_float_arithmetic` (f64 arithmetic with no TIR runtime-check obligation).
- Negative fixtures: `effects_memory_mutate` (declared effects and effectful callee), `checked_arithmetic_trap` (overflow runtime check and non-constant i64 add), `loop_not_bounded` (loop_body region and CFG back edge; derived from `spec/tir/fixtures/TIR-27.json`), `recursion_factorial` (self-recursive call cycle), `structured_tasks` (task/scope/cancel regions and instructions; derived from `spec/tir/fixtures/TIR-39.json`), `dependent_let_pair` (binding reads earlier binding), and `below_threshold` (pure-total independent pair below the work-unit threshold).
- CLI checks: version, threshold can disable (`--min-cost 100`) or enable (`--min-cost 1`), structurally invalid TIR and malformed JSON fail closed without stdout report, missing input fails, and `--min-cost 0` is a usage error.
- The report records `analysis.auto_spawn: false` and `analysis.codegen_enabled: false`; Stage B is not implemented and no task is spawned or TIR changed.

Not run here: full conformance, runtime-task scheduler, mutation, stdlib, selfhost and release gates.
