# Automatic-parallelization Stage A feature map

Maps the Stage A requirements of
[`docs/design/runtime-task-scheduler.md`](../../docs/design/runtime-task-scheduler.md)
section 6.4.1 and section 6.2/6.3 to the fixtures, checks and tests in this
directory and `compiler/crates/tir-opt`.

| Requirement (design section 6.4.1 / Stage A) | Evidence |
|---|---|
| Opt-in, report-only analysis: no auto-spawn, no codegen, no existing default output bytes changed | Every report carries `analysis.stage: "A"`, `auto_spawn: false`, `codegen_enabled: false` (runner invariant and `tests/auto_parallel.rs`); existing `tir-opt` CLI/lib tests remain in `cargo test -p themis-tir-opt`; `tests/auto-parallel` never invokes a runtime task API. |
| Deterministic canonical report (`themis.auto_parallel_report.v1`) | Runner compares canonical stdout, second-run bytes and `--out` bytes; `compiler/crates/tir-opt/tests/auto_parallel.rs` checks `analyze_bytes` twice and `analyze_document`; golden `expected.json` per fixture. |
| Candidate 2: independent pure-total `let` right-hand sides in straight-line code | `pure_lets`, `pure_const_arithmetic`, `pure_float_arithmetic`; rejection cases `dependent_let_pair`, `below_threshold`. |
| Candidate 1: independent pure-total argument computations of a pure call | `pure_call_args` (`region.f2.b0.call.v4`, proof includes `call_target_pure_total`). |
| Effect-free only: never auto-parallelize declared/inferred effects or effectful callees | `effects_memory_mutate` (`declared_effects`, `effectful_callee`, `function_not_pure_total` on the rejected region); report proof asserts `effects: "none"`. |
| Non-trapping: checked arithmetic, division/remainder, runtime checks, panic paths | `checked_arithmetic_trap` (`checked_arithmetic_potential_trap`, unproven `rc.f0.b0.1`, propagated to caller/region); `pure_const_arithmetic` proves a constant i64 add in range and exempts its overflow check. Other checks/panic/result propagation reject in code. |
| No loops unless proven bounded; Stage A has no bounded-loop proof | `loop_not_bounded` (`loop_or_back_edge`: `loop_body` region r1 and CFG cycle b1<->b2); no candidate. |
| No recursion unless proven bounded; Stage A has no bounded-recursion proof | `recursion_factorial` (`recursion` on recursive `f0`, `runtime_check_not_proven`, propagated recursion/call reasons and rejected region in `f1`). |
| Never structured tasks/scopes, cancellation or explicit task bodies | `structured_tasks` (`structured_task_or_scope`, `declared_effects`; task/scope regions and `cancel`/`task_spawn`/`task_join`/`scope_join`). |
| No capability, allocator, region mutation, borrow, atomic or linear operations; pure value types only | Enforced in `function_local_analysis`/`eval_instruction`/`type_is_dangerous`; `effects_memory_mutate` covers allocator parameter/capability-adjacent rejection; report fact `no_capability_region_or_task_construct` must hold for candidates. |
| Direct local non-generic calls only; reject dynamic, external, indirect, specialized and unknown callees | Enforced in `eval_instruction` and call propagation; candidate proof facts require `call_closure_pure_total` / `local_calls_pure_total`; no fixture candidate uses dynamic/indirect calls. |
| Explicit do-not-parallelize reasons for every rejected function and candidate-shaped region | Runner asserts non-empty reasons on every `do_not_parallelize` entry and functions; golden reports contain `{code, detail}` reasons; semantic checks assert the required codes for all negative fixtures. |
| Independence: no binding reads another RHS in the group; argument slices disjoint; shared read-only inputs allowed | `dependent_let_pair` (`dependent_let_rhs`); candidate proof fact `independence_disjoint_ssa_slices`; `pure_lets`/`pure_call_args`. |
| Cost threshold is a heuristic that may disable, never enable unsound work | Default 4 work units; `below_threshold` rejected with `below_cost_threshold`; CLI checks `--min-cost 100` disables `pure_lets` and `--min-cost 1` enables `below_threshold` (6 units). |
| Invalid or missing input fails closed (no partial report) | CLI checks `invalid_tir_document`, `malformed_json`, `missing_input`, `invalid_min_cost`; `tests/auto_parallel.rs::invalid_inputs_fail_closed`. |
| Report exposes proof facts and call-depth/check evidence | `pure_*` proof facts include `call_graph_acyclic`, `call_depth_bounded`, `runtime_checks_proven_safe`, `call_closure_pure_total`; `checked_arithmetic_trap` asserts unproven check status. |
| Stage B not enabled; explicit tasks unchanged | Design section 6.4.1; every report `auto_spawn: false`/`codegen_enabled: false`; `tests/runtime-tasks` unchanged (explicit spawn only); no host-runtime/ABI/codegen edits in this slice. |

## Fixture map

| Fixture | TIR origin | Expected report summary |
|---|---|---|
| `pure_lets` | `source.themis` (lowered) | 3 functions all pure-total; candidate `region.f2.b0.lets.0` (14 units). |
| `pure_call_args` | `source.themis` (lowered) | 3 functions all pure-total; candidate `region.f2.b0.call.v4` (14 units). |
| `pure_const_arithmetic` | `source.themis` (lowered) | 2 functions pure-total; candidate `region.f1.b0.lets.0`; proven check `rc.f0.b0.1`. |
| `pure_float_arithmetic` | `source.themis` (lowered) | 2 functions pure-total; candidate `region.f1.b0.lets.0`. |
| `effects_memory_mutate` | `source.themis` (lowered) | `f0`/`f1` not pure-total; rejected `region.f1.b0.lets.0`. |
| `checked_arithmetic_trap` | `source.themis` (lowered) | `f0`/`f1` not pure-total; rejected `region.f1.b0.lets.0`; `rc.f0.b0.1` unproven. |
| `loop_not_bounded` | `spec/tir/fixtures/TIR-27.json` | `f0` not pure-total (`loop_or_back_edge`); no regions. |
| `recursion_factorial` | `source.themis` (lowered) | `f0` recursive; `f1` reaches recursion; rejected `region.f1.b0.lets.0`. |
| `structured_tasks` | `spec/tir/fixtures/TIR-39.json` | `f0` not pure-total (`structured_task_or_scope`, `declared_effects`); no regions. |
| `dependent_let_pair` | `source.themis` (lowered) | both functions pure-total; rejected `region.f1.b0.lets.0` (`dependent_let_rhs`). |
| `below_threshold` | `source.themis` (lowered) | function pure-total; rejected `region.f0.b0.lets.0` (3+3 units < threshold 4). |

## Integration notes

- `compiler/crates/tir-opt/src/parallel.rs` is the only analyzer library
  module; `compiler/crates/tir-opt/src/bin/themis_parallel_analyze.rs` is the
  CLI. No new crate or workspace member is required.
- `tests/runtime-tasks` owns the host-runtime scheduler tests and remains
  unchanged; this suite is the compiler-side Stage A evidence and is
  cross-referenced from `tests/runtime-tasks/README.md` and
  `FEATURE-MAP.md` (R12).
- Full regression gates (`tests/tir`, `tests/native`, `tests/preservation`,
  `tests/imports`, `tests/packages`, `tests/runtime-tasks`) are not run by this
  runner; the slice changes no language, TIR schema, ABI, host-runtime, LLVM
  emission or default output path.
