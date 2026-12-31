# tests/stdlib -- run results

## Source state

- Repository HEAD at the recorded run: `c3cce67227e8b26f1950bee3d0a46aa8105a8b20`.
- Standard-library artifact: `spec/stdlib/themis-stdlib.md`, version 0.0.4 (parsed at run time).
- ABI artifact: `spec/abi/themis-abi-arm64.md` section 3.4, 16 host runtime symbols (parsed at run time).
- Date: 2026-12-31 (Asia/Ho_Chi_Minh).

## Replay

```
python3 tests/stdlib/run_stdlib_suite.py
python3 tests/stdlib/run_stdlib_suite.py --self-test
```

## Summary

- Gate: GATE-13 (WP-22 to WP-25 standard-library fixtures)
- Status: `incomplete`
- Spec version: 0.0.4
- Harness: `tests/stdlib/harness/target/debug/stdlib-qa-harness`, built: yes (build status: built)
- Fixtures: total 34, passed 34, failed 0, not implemented 0
- Modules: 27, missing coverage: 23
- Error codes parsed: 80
- Conformance IDs: 53, missing fixture rows: 45
- ABI host runtime symbols: 16
- FEATURE-MAP: conformance IDs 53 (match spec: yes), modules 27 (match spec: yes)

### Per-module fixture counts

| Module | positive | negative | capability | refusal | reloadable |
|---|---:|---:|---:|---:|---:|
| `std.core.types` | 1 | 1 | 0 | 0 | 5 |
| `std.core.collections` | 1 | 4 | 0 | 0 | 5 |
| `std.mem.allocator` | 1 | 1 | 0 | 0 | 5 |
| `std.mem.region` | 1 | 4 | 0 | 0 | 5 |
| `std.sync.atomic` | 0 | 0 | 0 | 0 | 0 |
| `std.sync.task` | 0 | 0 | 0 | 0 | 0 |
| `std.time.clock` | 0 | 0 | 0 | 0 | 0 |
| `std.log.trace` | 0 | 0 | 0 | 0 | 0 |
| `std.test.introspect` | 0 | 0 | 0 | 0 | 0 |
| `std.fs.path` | 0 | 0 | 0 | 0 | 0 |
| `std.fs.file` | 0 | 0 | 0 | 0 | 0 |
| `std.fs.dir` | 0 | 0 | 0 | 0 | 0 |
| `std.os.process` | 0 | 0 | 0 | 0 | 0 |
| `std.os.system` | 0 | 0 | 0 | 0 | 0 |
| `std.crypto.digest` | 0 | 0 | 0 | 0 | 0 |
| `std.crypto.random` | 0 | 0 | 0 | 0 | 0 |
| `std.net.socket` | 0 | 0 | 0 | 0 | 0 |
| `std.net.tls` | 0 | 0 | 0 | 0 | 0 |
| `std.net.dns` | 0 | 0 | 0 | 0 | 0 |
| `std.proto.http` | 0 | 0 | 0 | 0 | 0 |
| `std.proto.websocket` | 0 | 0 | 0 | 0 | 0 |
| `std.proto.codec` | 0 | 0 | 0 | 0 | 0 |
| `std.http.router` | 0 | 0 | 0 | 0 | 0 |
| `std.http.middleware` | 0 | 0 | 0 | 0 | 0 |
| `std.http.server` | 0 | 0 | 0 | 0 | 0 |
| `std.agent.tool` | 0 | 0 | 0 | 0 | 0 |
| `std.agent.policy` | 0 | 0 | 0 | 0 | 0 |

### Fixture results

| Fixture | Outcome | Mode | Exit | Detail |
|---|---|---|---:|---|
| `std.core.types/positive/compare_and_convert` | pass | call | 0 | ok |
| `std.core.types/negative/out_of_domain_int_to_bool` | pass | call | 0 | ok |
| `std.core.types/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.core.types/reloadable/load_02` | pass | load | 0 | ok |
| `std.core.types/reloadable/load_03` | pass | load | 0 | ok |
| `std.core.types/reloadable/load_04` | pass | load | 0 | ok |
| `std.core.types/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.core.collections/positive/collections_ops` | pass | call | 0 | ok |
| `std.core.collections/negative/absent_key` | pass | call | 0 | ok |
| `std.core.collections/negative/alloc_failed` | pass | call | 0 | ok |
| `std.core.collections/negative/invalid_range` | pass | call | 0 | ok |
| `std.core.collections/negative/out_of_bounds` | pass | call | 0 | ok |
| `std.core.collections/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.core.collections/reloadable/load_02` | pass | load | 0 | ok |
| `std.core.collections/reloadable/load_03` | pass | load | 0 | ok |
| `std.core.collections/reloadable/load_04` | pass | load | 0 | ok |
| `std.core.collections/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.mem.allocator/positive/allocate_and_release` | pass | call | 0 | ok |
| `std.mem.allocator/negative/invalid_alignment` | pass | call | 0 | ok |
| `std.mem.allocator/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.mem.allocator/reloadable/load_02` | pass | load | 0 | ok |
| `std.mem.allocator/reloadable/load_03` | pass | load | 0 | ok |
| `std.mem.allocator/reloadable/load_04` | pass | load | 0 | ok |
| `std.mem.allocator/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.mem.region/positive/arena_lifecycle` | pass | call | 0 | ok |
| `std.mem.region/negative/alloc_failed` | pass | call | 0 | ok |
| `std.mem.region/negative/capacity_exceeded` | pass | call | 0 | ok |
| `std.mem.region/negative/invalid_alignment` | pass | call | 0 | ok |
| `std.mem.region/negative/use_after_release` | pass | call | 0 | ok |
| `std.mem.region/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.mem.region/reloadable/load_02` | pass | load | 0 | ok |
| `std.mem.region/reloadable/load_03` | pass | load | 0 | ok |
| `std.mem.region/reloadable/load_04` | pass | load | 0 | ok |
| `std.mem.region/reloadable/load_05` | pass | load05 | 0 | ok |

## Missing

### Modules without full fixture coverage

- `std.sync.atomic`
- `std.sync.task`
- `std.time.clock`
- `std.log.trace`
- `std.test.introspect`
- `std.fs.path`
- `std.fs.file`
- `std.fs.dir`
- `std.os.process`
- `std.os.system`
- `std.crypto.digest`
- `std.crypto.random`
- `std.net.socket`
- `std.net.tls`
- `std.net.dns`
- `std.proto.http`
- `std.proto.websocket`
- `std.proto.codec`
- `std.http.router`
- `std.http.middleware`
- `std.http.server`
- `std.agent.tool`
- `std.agent.policy`

### Conformance IDs without a fixture row

- `STD-SYN-01`
- `STD-SYN-02`
- `STD-SYN-03`
- `STD-SYN-04`
- `STD-TIM-01`
- `STD-TIM-02`
- `STD-TIM-03`
- `STD-LOG-01`
- `STD-LOG-02`
- `STD-LOG-03`
- `STD-TST-01`
- `STD-TST-02`
- `STD-TST-03`
- `STD-FS-01`
- `STD-FS-02`
- `STD-FS-03`
- `STD-FS-04`
- `STD-OS-01`
- `STD-OS-02`
- `STD-OS-03`
- `STD-OS-04`
- `STD-CRY-01`
- `STD-CRY-02`
- `STD-CRY-03`
- `STD-NET-01`
- `STD-NET-02`
- `STD-NET-03`
- `STD-NET-04`
- `STD-NET-05`
- `STD-PRO-01`
- `STD-PRO-02`
- `STD-PRO-03`
- `STD-PRO-04`
- `STD-PRO-05`
- `STD-HTT-01`
- `STD-HTT-02`
- `STD-HTT-03`
- `STD-HTT-04`
- `STD-HTT-05`
- `STD-AGT-01`
- `STD-AGT-02`
- `STD-AGT-03`
- `STD-AGT-04`
- `STD-AGT-05`
- `STD-AGT-06`
