# Automatic-parallelization Stage A analysis suite

Tests for the opt-in, report-only pure-total analysis of
[`docs/design/runtime-task-scheduler.md`](../../docs/design/runtime-task-scheduler.md)
section 6.4 (Stage A). The analysis runs over TIR and reports candidate regions
with proof facts and explicit `do_not_parallelize` reasons. It never spawns a
task, rewrites TIR, emits code or changes existing default output bytes.

**Stage A implemented, Stage B not enabled.** The scheduler still executes only
explicit `task_spawn` calls; explicit structured tasks and scopes are
unchanged. Automatic spawning/code generation (Stage B) is not implemented.

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/auto-parallel/run_auto_parallel_suite.py
python3 tests/auto-parallel/run_auto_parallel_suite.py --write-results
```

The runner builds the release `themis-parallel-analyze` binary from
`compiler/crates/tir-opt` and works from any working directory. It does not
build or run `tests/runtime-tasks`; the host-runtime scheduler suite remains
separate.

Analyzer CLI:

```text
themis-parallel-analyze <tir.json> [--out <report.json>] [--min-cost <N>]
themis-parallel-analyze --version
```

`--out` writes the canonical report bytes (single-line JCS JSON, no trailing
newline). Standard output always prints the canonical report followed by one
newline and is byte-identical across repeated runs for the same input and
options. Exit codes: `0` report written (even when there are no candidates),
`1` unreadable input or invalid TIR, `2` usage error (including
`--min-cost 0`). `--min-cost` defaults to `4` work units. The existing
`tir-opt` binary and its default outputs are untouched (its existing tests
remain in `cargo test -p themis-tir-opt`).

## Layout

```text
tests/auto-parallel/
  fixtures/<name>/
    source.themis      input Themis source where one exists
    input.tir.json     canonical TIR input analyzed by the binary
    expected.json      golden canonical report (pretty-printed JSON)
    SOURCE.txt         provenance note for TIR-only fixtures
  run_auto_parallel_suite.py   runner (python3 stdlib)
  README.md
  FEATURE-MAP.md
  RESULTS.md
```

Fixtures with a source file use `themis-lower --json source.themis` to produce
`input.tir.json` (the committed source is the provenance; TIR is committed so
the test does not depend on lowering). `loop_not_bounded` and
`structured_tasks` are TIR-only and derived from the published canonical
fixtures `spec/tir/fixtures/TIR-27.json` and `TIR-39.json`. Refresh goldens
after an intentional report change with:

```sh
python3 tests/auto-parallel/run_auto_parallel_suite.py --update-expected
```

The semantic assertions in the runner (candidate IDs, reason codes, proof
facts, unproven checks) still run on every `--update-expected` invocation.

## Fixtures

| Fixture | Kind | What it proves |
|---|---|---|
| `pure_lets` | positive | Two independent pure-total `let` right-hand sides calling a total helper produce `region.f2.b0.lets.0` (`independent_let_rhs`), cost 14 units (7 each), with proof facts for effect-none, acyclic bounded calls, disjoint slices and cost threshold. |
| `pure_call_args` | positive | Two independent pure-total argument computations of a pure call produce `region.f2.b0.call.v4` (`call_arguments`), cost 14 units, with the pure call target and argument independence recorded. |
| `pure_const_arithmetic` | positive | `fn c() -> Int { ret 2 add 3 }` still has an emitted `overflow` runtime check (`rc.f0.b0.1`), but constant folding proves the checked i64 add in range, so the helper and its two call sites are pure-total and `region.f1.b0.lets.0` is a candidate; the proof includes `checked_arithmetic_proven_safe_by_constants`. |
| `pure_float_arithmetic` | positive | `f64` arithmetic has no TIR overflow/divide-by-zero runtime-check obligation, so the helper and pair of call sites are pure-total and become a candidate with `f64_arithmetic_total_without_runtime_check`. |
| `effects_memory_mutate` | negative | `side` declares `memory_mutate` and takes an allocator; `caller` declares `memory_mutate` and calls it twice. Both are not pure-total (`declared_effects`, `effectful_callee`); the independent-looking let group is a rejected region with explicit effect reasons. |
| `checked_arithmetic_trap` | negative | `inc` performs non-constant i64 `add`, whose `overflow` check `rc.f0.b0.1` is unproven (`trap`); `inc` is not pure-total (`checked_arithmetic_potential_trap`) and `themis_main`'s two-call let group is rejected with the propagated trap reason, `call_to_non_pure_total_callee` and `function_not_pure_total`. |
| `loop_not_bounded` | negative | `sum_to` contains a `loop_body` region and CFG cycle `b1 <-> b2`; it is not pure-total (`loop_or_back_edge`) and no candidate is reported. Stage A has no bounded trip-count proof. |
| `recursion_factorial` | negative | `fact` is in a self-recursive call cycle (`recursive: true`); it has `recursion`, `runtime_check_not_proven` and checked-arithmetic trap reasons. `themis_main`'s two calls are rejected with propagated recursion/trap reasons; its let region is rejected. |
| `structured_tasks` | negative | `run_scope` contains `cancel`, `task_spawn`, `task_join`, `scope_join`, a `scope` region and a `task` region and declares `cancel, task_control`; it is rejected with `structured_task_or_scope` and `declared_effects`. No structured task is ever auto-parallelized. |
| `dependent_let_pair` | negative | A pure-total function with `let y = x and is_small(2)` after `let x = is_small(1)` has no candidate; the pair is rejected with `dependent_let_rhs`. |
| `below_threshold` | negative | A pure-total function with two independent but trivial `let` RHS (`1 lt 2`, `3 lt 4`, 3 units each below threshold 4) is rejected with `below_cost_threshold`; `--min-cost 1` turns it into a candidate, showing the threshold is a heuristic that can only disable work. |

## CLI checks

In addition to the 11 fixture cases, the runner checks:

- `--version` prints `themis-parallel-analyze 0.1.0`;
- `--min-cost 100` on `pure_lets` disables the candidate and reports
  `below_cost_threshold`; `--min-cost 1` on `below_threshold` enables a
  6-unit, threshold-1 candidate;
- structurally invalid TIR and malformed JSON exit 1 with no report on stdout;
- a missing input path exits 1; `--min-cost 0` exits 2;
- every fixture's canonical stdout, repeated-run bytes, `--out` bytes and
  report invariants (`auto_spawn: false`, `codegen_enabled: false`, no host
  path leakage, summary/function/region consistency) are checked.

## Report shape

The report is `schema_version: "themis.auto_parallel_report.v1"`,
`record_kind: "auto_parallel_analysis"`, with:

- `analysis`: `pass_id`, `pass_version`, `stage: "A"`, `auto_spawn: false`,
  `codegen_enabled: false`;
- `options`: `min_cost`;
- `tir`: TIR schema/canonical versions, module ID/name and source revision;
- `summary`: function/region/rejection counts;
- `candidates`: proven regions with `region_id`, `region_kind`, function/block,
  `instruction_ids`, `bindings` or `arguments`, `cost`, and `proof`
  (`effects: "none"`, `pure/total/non_trapping: true`, termination, callees,
  shared read-only inputs, proven runtime checks, call target for call
  arguments, and `facts`);
- `do_not_parallelize`: function-level entries (non-pure-total functions with
  reasons) and rejected-region entries (candidate-shaped regions that failed a
  proof, independence or cost condition, with reasons);
- `functions`: per-function effects/coverage/low-level, purity/recursion/call
  depth, check statuses, facts, reasons, and candidate/rejected region IDs.

Proof facts are explicit `{code, detail}` records; do-not-parallelize reasons
are explicit `{code, detail}` records. The detailed proof rules and the reason
code set are in section 6.4.1 of the scheduler design.

## Scope and limits

- Only candidates 1 and 2 of design section 6.2 are analyzed: independent pure
  `let` right-hand sides and pure-call argument computations in straight-line
  code. Reductions over fixed ranges, loops, recursion and structured tasks are
  never candidates; Stage A does not prove bounded loops or recursion.
- The enclosing function must be pure-total: effect-free and coverage-negative,
  non-low-level, no capability/region/allocator/atomic/linear/borrow operations,
  no dynamic/external/indirect/generic/specialized calls, and non-trapping.
- i64 `add`/`sub`/`mul`/`div`/`rem` are accepted only when every operand is a
  compile-time i64 constant and the checked result is proven in range (and the
  divisor non-zero); all other checked arithmetic is rejected with its
  runtime-check ID. `f64` arithmetic is accepted as total because TIR emits no
  runtime-check obligation for it; any attached check record is still rejected.
- Runtime checks other than acyclic call-depth `resource_quota` checks and
  constant-proven overflow/divide-by-zero checks are unproven and reject the
  function. The call-depth budget is `metadata.recursion_budget` (default 1024
  when absent).
- `--min-cost` is a heuristic: each binding RHS / computed argument must reach
  it and at least two computations are required; it can disable a candidate but
  never make an unsound one valid.
- The report is analysis evidence only: it is not a published specification
  artifact, not a runtime loader/dispatch contract, and not consumed by
  `themis-build` automatically. Stage B code generation/auto-spawn remains
  disabled by default and unimplemented.
- TCB manifest note: adding `compiler/crates/tir-opt/src/parallel.rs` changes the
  `TCB-TIR-OPT` source digest (the manifest records the non-recursive
  `compiler/crates/tir-opt/src` file set and count), and any `themis-llvm/src`
  change changes the `TCB-LLVM-*` source digest. The tracked TCB manifests are
  owned by the lead/preservation workstream and are not refreshed by this
  slice; see the task report for the exact stale/current digest pins.

See `RESULTS.md` for the recorded run and `FEATURE-MAP.md` for the requirement
map.
