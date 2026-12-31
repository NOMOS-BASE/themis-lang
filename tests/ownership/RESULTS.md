# tests/ownership -- run results

## Source state

- Base revision: `a2edf6df5daf3c5233b44fdda0dd0830f57a228e` (Stage B lowering
  and printing of typed constructs), with only `tests/ownership/**` added by
  this suite.
- Binaries: `compiler/target/release/themis-check`, `themis-lower`,
  `tir-check`, built in release mode by the runner.
- Registry schema version read at run time from
  `spec/diagnostics/registry.json` (`1.2` at this run). TIR schema and
  canonical form versions read from `spec/tir/themis-tir-schema.md` (`0.0.7`
  at this run).
- Date: 2026-12-31 (Asia/Ho_Chi_Minh).
- Re-run on HEAD 94f0bbb (includes C9a 7c3a0a7): golden expected.json now
  asserts the DB-0.1 mandatory runtime_checks (resource_quota call-depth check
  per non-low_level function, overflow check per i64 add/sub/mul binop) via
  mandatory_runtime_checks instead of no_runtime_checks; counts unchanged
  (60/60, 37/37).
- Re-run for F19 on HEAD `1691dbf` (F18: joins before exit path, verifier
  scope checks on `seconds` timeout, nested scopes with derived cancel
  tokens); no earlier expected file changed.
- Re-run for F21 on HEAD `4d06e3f` (F20: joins before every scope exit path
  including a mid-block `ret`, scope exit-path join rule, forged derived
  cancel-token rejection, task-local `ret unit`); added 3 concurrency
  fixtures, no earlier expected file changed.
- Re-run for F23 on HEAD `e16d437` (F22: task-local `unreachable` scope
  exits get joins, no dead-block joins, printer reconstructs nested
  task-local `ret`); added 1 concurrency fixture, tightened
  `cc_positive_scope_ret_mid_block` with `block_count` and `single_joins`
  (dead-block joins are gone), no other expected file changed. The runner
  now also requires `themis-print` round-trip exit 0 for every lowered
  fixture and asserts exit-block joins plus no dead-block/duplicate joins.
- Re-run for the sibling inner scope `ret` fix on HEAD `2e68317`: a nested
  scope whose body always returns stops lowering dead enclosing statements
  that would register a duplicate dead exit block and `scope_join`; added 1
  concurrency fixture `cc_positive_sibling_inner_scope_ret`, and the runner
  now accepts optional `scope_exit.joins` and `scope_join_counts`
  assertions; no earlier expected file changed.
- Re-run for F4f on HEAD `fc9f00d`: the TIR 0.0.8 recursion budget (LDS 4.6)
  makes the per-function `resource_quota` check fail with `panic_record`; the
  runner now asserts `failure_behavior` per check_kind (overflow `trap`,
  resource_quota `panic_record`) instead of forcing `trap` on every mandatory
  check. No expected file changed. Two consecutive runs `ALL 60 CASES PASS`
  (registry 1.2, TIR schema and canonical form 0.0.8).

## Replay

```
python3 tests/ownership/run_ownership_suite.py
```

Runs from any working directory; offline; Python 3 standard library only.
Single fixture check:

```
cd tests/ownership/<group>/<name>
../../../compiler/target/release/themis-check --json --check *.themis
```

## Result

Last line of the runner output:

```
ALL 60 CASES PASS
```

Run twice in a row with the same result (both runs ended with `ALL 60 CASES
PASS`, identical logs, exit code 0). Determinism: for every fixture the
runner executes `themis-check` twice and, where requested, `themis-lower
--json` twice, and requires byte-identical stdout, stderr and exit codes.

| Group | Cases | Pass | Fail |
|---|---:|---:|---:|
| positive | 10 | 10 | 0 |
| prohibition | 16 | 16 | 0 |
| rule_boundary | 13 | 13 | 0 |
| concurrency | 21 | 21 | 0 |
| total | 60 | 60 | 0 |

Every expected and emitted diagnostic code was checked against
`spec/diagnostics/registry.json` (membership, category and severity), and
every check document carried the registry schema version.

## LDS 6.2 prohibition map (9 of 9)

| # | Prohibition | Fixture(s) | Expected code(s) |
|---|---|---|---|
| 1 | Use-after-free | prohibition/p01_use_after_move, prohibition/p11_move_of_borrowed | OWN-USE-AFTER-MOVE, OWN-MOVE-OF-BORROWED |
| 2 | Double free | prohibition/p02_double_consume, prohibition/p10_unconsumed_linear | OWN-LINEAR-DUPLICATE, OWN-LINEAR-LEAK |
| 3 | Invalid aliasing of mutable memory | prohibition/p03_mutable_aliasing, prohibition/p12_aliasing_violation | BRW-MUTABLE-ALIAS, BRW-ALIASING-VIOLATION |
| 4 | Out-of-bounds access | prohibition/p04_out_of_bounds | SYN-UNEXPECTED-TOKEN (no index expression in the closed V1 subset; the source is rejected at parse) |
| 5 | Invalid reference creation | prohibition/p05_invalid_reference_creation | BRW-DANGLING-REFERENCE |
| 6 | Lifetime bypass | prohibition/p06_lifetime_bypass, p13_region_escape, p14_allocator_mismatch, p15_join_escape | BRW-DANGLING-REFERENCE, RGN-ESCAPE, RGN-ALLOCATOR-MISMATCH, SCP-JOIN-ESCAPE |
| 7 | Data races | prohibition/p07_data_race, p16_cancel_misuse | SCP-DATA-RACE, SCP-CANCEL-MISUSE |
| 8 | Uninitialized reads | prohibition/p08_uninitialized_read | SYN-EXPECTED-TOKEN (grammar has no uninitialized binding form; OWN-UNINITIALIZED-USE is library-only, see tests/diagnostics/library-only.json) |
| 9 | Arbitrary pointer dereference without a verified contract | prohibition/p09_arbitrary_pointer_deref | TYP-UNKNOWN-TYPE (no pointer type exists in the closed V1 subset) |

## Rule-boundary corpus (mutation-analogue)

`rule_boundary/` is a mutation-analogue corpus: it does not mutate compiler
code. Each variant is the smallest accepted-boundary program that breaks one
ownership or borrowing rule, with a baseline positive `rb00_baseline_move_borrow_ok`.
A compiler change that removes the matching rule check makes the variant
accept, which fails this suite.

| Variant | Rule removal it witnesses | Expected code |
|---|---|---|
| rb01_move_then_use | move tracking | OWN-USE-AFTER-MOVE |
| rb02_field_use_after_field_move | field-level move tracking | OWN-USE-AFTER-MOVE |
| rb03_whole_record_after_partial_move | whole-record-after-partial-move | OWN-USE-AFTER-MOVE |
| rb04_linear_double_consume | linear consume-once | OWN-LINEAR-DUPLICATE, OWN-LINEAR-LEAK |
| rb05_linear_unconsumed | linear no-leak | OWN-LINEAR-LEAK |
| rb06_move_while_borrowed | borrow-live move check | OWN-MOVE-OF-BORROWED |
| rb07_two_mut_borrows | mutable+mutable alias | BRW-MUTABLE-ALIAS |
| rb08_shared_over_mutable | shared-over-mutable alias | BRW-ALIASING-VIOLATION |
| rb09_borrow_of_moved | borrow-of-moved | OWN-USE-AFTER-MOVE |
| rb10_lifetime_mismatch | declared lifetime parameter | BRW-LIFETIME-MISMATCH |
| rb11_return_short_lifetime | dangling return | BRW-DANGLING-REFERENCE |
| rb12_lifetime_swap | output lifetime match | BRW-LIFETIME-MISMATCH, TYP-RETURN-MISMATCH |

Ownership/borrowing mutation coverage is 12 rules mapped to 12 variants. Rules
with no variant in this suite: none in the ownership/borrow checker list
tracked in `compiler/crates/typeck/src/ownership.rs` and `borrow.rs`; the
reserved OWN-UNINITIALIZED-USE and RGN-GENERATION-EXPIRED codes have no
source form and are library-only per tests/diagnostics/library-only.json.

## Concurrency corpus

| Case | Kind | Expected code |
|---|---|---|
| cc_positive_atomic_seq_cas | valid seq load/store/cas; lowered TIR has no runtime check | none |
| cc_positive_atomic_relaxed | valid relaxed load/store/cas | none |
| cc_positive_siblings_read_shared_param | race-free sibling reads of an immutable parameter | none |
| cc_positive_siblings_atomic_stores | race-free atomic stores to one cell | none |
| cc_negative_data_race_two_writes | non-atomic write/write | SCP-DATA-RACE |
| cc_negative_data_race_write_read | non-atomic write/read | SCP-DATA-RACE |
| cc_negative_data_race_atomic_vs_nonatomic | atomic store vs non-atomic read | SCP-DATA-RACE |
| cc_negative_data_race_field_write | field write/write | SCP-DATA-RACE |
| cc_negative_data_race_parent_after_spawn | parent scope-body write after the child task spawn (task vs parent) | SCP-DATA-RACE |
| cc_positive_parent_write_before_spawn | parent scope-body write before the child task spawn is ordered | none |
| cc_negative_data_race_nested_scope | outer task write vs nested-scope task write on one place | SCP-DATA-RACE |
| cc_positive_nested_scope_disjoint | nested scopes reuse source cancel token `tok`: inner scope derives `tok_2`, checkpoints rewritten, task parents per scope; `tir-verify` pass | none |
| cc_positive_scope_ret_before_join | scope body `ret` before `join` with a spawned task: `task_join` then `scope_join` before the `return` terminator; `tir-verify` pass | none |
| cc_positive_scope_ret_mid_block | scope body `ret unit` in the middle of the block with a spawned task: `task_join` then `scope_join` before the `return` terminator, statements after the `ret` dead, no dead block or duplicate joins; `tir-verify` pass | none |
| cc_positive_scope_in_task_ret_mid_block | `scope inner` nested inside `task t1` exits through a mid-block `ret`: exit block (terminator `unreachable`) has `task_join` t2 then `scope_join` inner (asserted: `block_count` 2, `single_joins`, no dead-block joins); outer `s` joins t1 before `return`; derived tokens `tok`/`tok2`; `themis-print` rc=0; `tir-verify` pass | none |
| cc_positive_sibling_inner_scope_ret | sibling `scope inner` inside `scope outer` exits through a mid-block `ret`: inner `return` block joins t2/inner then t1/outer once, outer scope has 3 blocks with no dead-block joins, function continuation is empty `unreachable` (asserted: `scope_exit` `block_count` 2, `joins`, `single_joins`, `scope_join_counts` 1/1); derived tokens `tok`/`tok_2`; `themis-print` rc=0; `tir-verify` pass plus `task_join`/`scope_join` drop mutations `SCP-JOIN-MISSING` | none |
| cc_negative_forged_cancel_token | nested scope uses forged derived token `tok_9` (not the next canonical derived token) | SCP-CANCEL-MISUSE |
| cc_positive_task_ret_unit_int_fn | task body `ret unit` in a fn returning `Int` is accepted: task-local return lowers to `unreachable` in the task region, task joined at scope exit; `tir-verify` pass | none |
| cc_out_of_subset_spawn | `spawn` reserved excluded construct | SYN-EXCLUDED-CONSTRUCT |
| cc_out_of_subset_detached | `detached` reserved excluded construct | SYN-EXCLUDED-CONSTRUCT |
| cc_negative_atomic_tier_invalid | `acq_rel` outside the two-tier set | SYN-ATOMIC-TIER-INVALID |

Every `lower: ok` fixture is validated with `tir-check --document` and must
round-trip through `themis-print` with exit 0 and non-empty output. The
lowered positive fixtures that request `verify` also run `tir-verify --json` on the lowered
document (`verify: pass`) and on a mutated copy with scope timeout unit set to
`seconds` and every `task_join` instruction removed (`verify_mutations`); the
verifier must still return `fail(SCP-JOIN-MISSING)`. A control with timeout
unit `seconds` and no removed instruction returns `pass` with
`SCP-TIMEOUT-UNIT-UNKNOWN` (VR-SCP unknown, never proven).

## TIR inspection notes

Lowered fixtures assert function coverage markers (`e01`-style checks live in
tests/effects; here `region_alloc_borrow`, `scope_checkpoint_join`,
`atomic_seq`, `atomic_relaxed` are lowered and validated with `tir-check
--document`). `scope_checkpoint_join` asserts the cancellation checkpoint
`path_id` (`p.f0.b2.checkpoint0`) on the `cancel` instruction and the
`run` function coverage `{effects: present, capabilities: absent,
obligations: proven}`.

## Limitations and gaps

- `positive/region_alloc_borrow` is lowered and validated under TIR 0.0.7
  (F12 closed the borrow-region rule): `borrow rr` on the region block handle
  `rr` lowers, `tir-check --document` accepts it, and the fixture asserts
  `lower: ok` plus the `incomplete` region coverage markers.
- Legacy effect names `io`, `state`, `heap` are rejected by the parser after
  F13 with `SYN-UNKNOWN-EFFECT`; the closed effect set is the only accepted
  spelling and this suite uses only closed effect keywords.
- The four library-only registry codes named in `FEATURE-MAP.md` have no CLI
  source form; the suite does not claim to cover them.

Every tracked file in this suite is ASCII and free of repository-internal
markers.
