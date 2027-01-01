# tests/stdlib -- run results

## Source state

- Repository HEAD at the recorded run: `86cbf8cf7f1a97929b8c59ee1e0d133205a09f12`.
- Standard-library artifact: `spec/stdlib/themis-stdlib.md`, version 0.0.9 (parsed at run time).
- ABI artifact: `spec/abi/themis-abi-arm64.md` section 3.4, 69 host runtime symbols (parsed at run time).
- Date: 2027-01-01 (Asia/Ho_Chi_Minh).

## Replay

```
python3 tests/stdlib/run_stdlib_suite.py
python3 tests/stdlib/run_stdlib_suite.py --self-test
```

## Summary

- Gate: GATE-13 (WP-22 to WP-25 standard-library fixtures)
- Status: `complete`
- Spec version: 0.0.9
- Harness: `tests/stdlib/harness/target/debug/stdlib-qa-harness`, built: yes (build status: built)
- Fixtures: total 367, passed 367, failed 0, not implemented 0
- Modules: 27, missing coverage: 0
- Error codes parsed: 80
- Conformance IDs: 53, missing fixture rows: 0
- ABI host runtime symbols: 69
- FEATURE-MAP: conformance IDs 53 (match spec: yes), modules 27 (match spec: yes)

### Per-module fixture counts

| Module | positive | negative | capability | refusal | reloadable |
|---|---:|---:|---:|---:|---:|
| `std.core.types` | 1 | 1 | 0 | 0 | 5 |
| `std.core.collections` | 1 | 4 | 0 | 0 | 5 |
| `std.mem.allocator` | 1 | 1 | 0 | 0 | 5 |
| `std.mem.region` | 1 | 4 | 0 | 0 | 5 |
| `std.sync.atomic` | 1 | 1 | 0 | 0 | 5 |
| `std.sync.task` | 2 | 4 | 0 | 0 | 5 |
| `std.time.clock` | 1 | 2 | 0 | 0 | 5 |
| `std.log.trace` | 1 | 3 | 0 | 0 | 5 |
| `std.test.introspect` | 1 | 3 | 0 | 0 | 5 |
| `std.fs.path` | 2 | 2 | 0 | 0 | 5 |
| `std.fs.file` | 2 | 7 | 3 | 0 | 5 |
| `std.fs.dir` | 1 | 7 | 3 | 0 | 5 |
| `std.os.process` | 2 | 6 | 3 | 0 | 5 |
| `std.os.system` | 1 | 2 | 0 | 0 | 5 |
| `std.crypto.digest` | 1 | 6 | 0 | 0 | 5 |
| `std.crypto.random` | 1 | 2 | 0 | 1 | 5 |
| `std.net.socket` | 4 | 7 | 4 | 0 | 5 |
| `std.net.tls` | 5 | 8 | 5 | 0 | 5 |
| `std.net.dns` | 3 | 7 | 2 | 0 | 5 |
| `std.proto.http` | 4 | 9 | 3 | 0 | 5 |
| `std.proto.websocket` | 4 | 8 | 3 | 0 | 5 |
| `std.proto.codec` | 3 | 5 | 0 | 0 | 5 |
| `std.http.router` | 2 | 5 | 0 | 0 | 5 |
| `std.http.middleware` | 2 | 3 | 0 | 0 | 5 |
| `std.http.server` | 4 | 9 | 3 | 0 | 5 |
| `std.agent.tool` | 4 | 15 | 4 | 1 | 5 |
| `std.agent.policy` | 5 | 4 | 1 | 1 | 5 |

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
| `std.sync.atomic/positive/atomic_tiers` | pass | call | 0 | ok |
| `std.sync.atomic/negative/try_lock_held` | pass | call | 0 | ok |
| `std.sync.atomic/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.sync.atomic/reloadable/load_02` | pass | load | 0 | ok |
| `std.sync.atomic/reloadable/load_03` | pass | load | 0 | ok |
| `std.sync.atomic/reloadable/load_04` | pass | load | 0 | ok |
| `std.sync.atomic/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.sync.task/positive/concurrent_children` | pass | call | 0 | ok |
| `std.sync.task/positive/scope_lifecycle` | pass | call | 0 | ok |
| `std.sync.task/negative/checkpoint_cancelled` | pass | call | 0 | ok |
| `std.sync.task/negative/child_failed` | pass | call | 0 | ok |
| `std.sync.task/negative/cross_task_value` | pass | call | 0 | ok |
| `std.sync.task/negative/scope_timeout` | pass | call | 0 | ok |
| `std.sync.task/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.sync.task/reloadable/load_02` | pass | load | 0 | ok |
| `std.sync.task/reloadable/load_03` | pass | load | 0 | ok |
| `std.sync.task/reloadable/load_04` | pass | load | 0 | ok |
| `std.sync.task/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.time.clock/positive/clock_reading` | pass | call | 0 | ok |
| `std.time.clock/negative/deadline_overflow` | pass | call | 0 | ok |
| `std.time.clock/negative/negative_duration` | pass | call | 0 | ok |
| `std.time.clock/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.time.clock/reloadable/load_02` | pass | load | 0 | ok |
| `std.time.clock/reloadable/load_03` | pass | load | 0 | ok |
| `std.time.clock/reloadable/load_04` | pass | load | 0 | ok |
| `std.time.clock/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.log.trace/positive/log_and_span` | pass | call | 0 | ok |
| `std.log.trace/negative/closed_span` | pass | call | 0 | ok |
| `std.log.trace/negative/invalid_record` | pass | call | 0 | ok |
| `std.log.trace/negative/sink_rejected` | pass | call | 0 | ok |
| `std.log.trace/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.log.trace/reloadable/load_02` | pass | load | 0 | ok |
| `std.log.trace/reloadable/load_03` | pass | load | 0 | ok |
| `std.log.trace/reloadable/load_04` | pass | load | 0 | ok |
| `std.log.trace/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.test.introspect/positive/introspect_and_assert` | pass | call | 0 | ok |
| `std.test.introspect/negative/assertion_failed` | pass | call | 0 | ok |
| `std.test.introspect/negative/invalid_declaration` | pass | call | 0 | ok |
| `std.test.introspect/negative/unavailable_metadata` | pass | call | 0 | ok |
| `std.test.introspect/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.test.introspect/reloadable/load_02` | pass | load | 0 | ok |
| `std.test.introspect/reloadable/load_03` | pass | load | 0 | ok |
| `std.test.introspect/reloadable/load_04` | pass | load | 0 | ok |
| `std.test.introspect/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.fs.path/positive/path_join_allocator` | pass | call | 0 | ok |
| `std.fs.path/positive/path_validate_join` | pass | call | 0 | ok |
| `std.fs.path/negative/invalid_path` | pass | call | 0 | ok |
| `std.fs.path/negative/path_join_invalid` | pass | call | 0 | ok |
| `std.fs.path/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.fs.path/reloadable/load_02` | pass | load | 0 | ok |
| `std.fs.path/reloadable/load_03` | pass | load | 0 | ok |
| `std.fs.path/reloadable/load_04` | pass | load | 0 | ok |
| `std.fs.path/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.fs.file/positive/file_lifecycle` | pass | call | 0 | ok |
| `std.fs.file/positive/large_zero_copy_read` | pass | call | 0 | ok |
| `std.fs.file/negative/absent_path` | pass | call | 0 | ok |
| `std.fs.file/negative/attenuated_write_denied` | pass | call | 0 | ok |
| `std.fs.file/negative/closed_handle` | pass | call | 0 | ok |
| `std.fs.file/negative/invalid_path` | pass | call | 0 | ok |
| `std.fs.file/negative/io_failure` | pass | call | 0 | ok |
| `std.fs.file/negative/kind_mismatch` | pass | call | 0 | ok |
| `std.fs.file/negative/read_into_empty_buffer` | pass | call | 0 | ok |
| `std.fs.file/capability/attenuated_read_only_write` | pass | check | 0 | ok |
| `std.fs.file/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.fs.file/capability/scope_escape` | pass | check | 0 | ok |
| `std.fs.file/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.fs.file/reloadable/load_02` | pass | load | 0 | ok |
| `std.fs.file/reloadable/load_03` | pass | load | 0 | ok |
| `std.fs.file/reloadable/load_04` | pass | load | 0 | ok |
| `std.fs.file/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.fs.dir/positive/dir_lifecycle` | pass | call | 0 | ok |
| `std.fs.dir/negative/absent_dir` | pass | call | 0 | ok |
| `std.fs.dir/negative/attenuated_write_denied` | pass | call | 0 | ok |
| `std.fs.dir/negative/closed_handle` | pass | call | 0 | ok |
| `std.fs.dir/negative/invalid_path` | pass | call | 0 | ok |
| `std.fs.dir/negative/io_failure` | pass | call | 0 | ok |
| `std.fs.dir/negative/kind_mismatch` | pass | call | 0 | ok |
| `std.fs.dir/negative/name_into_empty_buffer` | pass | call | 0 | ok |
| `std.fs.dir/capability/attenuated_read_only_write` | pass | check | 0 | ok |
| `std.fs.dir/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.fs.dir/capability/scope_escape` | pass | check | 0 | ok |
| `std.fs.dir/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.fs.dir/reloadable/load_02` | pass | load | 0 | ok |
| `std.fs.dir/reloadable/load_03` | pass | load | 0 | ok |
| `std.fs.dir/reloadable/load_04` | pass | load | 0 | ok |
| `std.fs.dir/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.os.process/positive/args_env_identity` | pass | call | 0 | ok |
| `std.os.process/positive/self_signal_delivery` | pass | call | 0 | ok |
| `std.os.process/negative/arg_out_of_range` | pass | call | 0 | ok |
| `std.os.process/negative/byte_buffer_too_small` | pass | call | 0 | ok |
| `std.os.process/negative/env_absent` | pass | call | 0 | ok |
| `std.os.process/negative/env_name_invalid` | pass | call | 0 | ok |
| `std.os.process/negative/op_unavailable` | pass | call | 0 | ok |
| `std.os.process/negative/terminate_status_mapping` | pass | call | 0 | ok |
| `std.os.process/capability/derived_process_control` | pass | check | 0 | ok |
| `std.os.process/capability/grant_without_audit` | pass | check | 0 | ok |
| `std.os.process/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.os.process/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.os.process/reloadable/load_02` | pass | load | 0 | ok |
| `std.os.process/reloadable/load_03` | pass | load | 0 | ok |
| `std.os.process/reloadable/load_04` | pass | load | 0 | ok |
| `std.os.process/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.os.system/positive/error_map_and_profile` | pass | call | 0 | ok |
| `std.os.system/negative/invalid_exit_status` | pass | call | 0 | ok |
| `std.os.system/negative/unmappable_error` | pass | call | 0 | ok |
| `std.os.system/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.os.system/reloadable/load_02` | pass | load | 0 | ok |
| `std.os.system/reloadable/load_03` | pass | load | 0 | ok |
| `std.os.system/reloadable/load_04` | pass | load | 0 | ok |
| `std.os.system/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.crypto.digest/positive/digest_vectors` | pass | call | 0 | ok |
| `std.crypto.digest/negative/bytes_invalid_key` | pass | call | 0 | ok |
| `std.crypto.digest/negative/bytes_invalid_tag_length` | pass | call | 0 | ok |
| `std.crypto.digest/negative/invalid_key` | pass | call | 0 | ok |
| `std.crypto.digest/negative/invalid_length` | pass | call | 0 | ok |
| `std.crypto.digest/negative/tag_mismatch` | pass | call | 0 | ok |
| `std.crypto.digest/negative/unsupported_selector` | pass | call | 0 | ok |
| `std.crypto.digest/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.crypto.digest/reloadable/load_02` | pass | load | 0 | ok |
| `std.crypto.digest/reloadable/load_03` | pass | load | 0 | ok |
| `std.crypto.digest/reloadable/load_04` | pass | load | 0 | ok |
| `std.crypto.digest/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.crypto.random/positive/entropy_fill` | pass | call | 0 | ok |
| `std.crypto.random/negative/entropy_unavailable` | pass | call | 0 | ok |
| `std.crypto.random/negative/invalid_length` | pass | call | 0 | ok |
| `std.crypto.random/refusal/effect_random_missing` | pass | check | 0 | ok |
| `std.crypto.random/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.crypto.random/reloadable/load_02` | pass | load | 0 | ok |
| `std.crypto.random/reloadable/load_03` | pass | load | 0 | ok |
| `std.crypto.random/reloadable/load_04` | pass | load | 0 | ok |
| `std.crypto.random/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.net.socket/positive/large_zero_copy_recv` | pass | call | 0 | ok |
| `std.net.socket/positive/recv_bytes_loopback` | pass | call | 0 | ok |
| `std.net.socket/positive/tcp_udp_loopback` | pass | call | 0 | ok |
| `std.net.socket/positive/timeouts_cancel_check` | pass | call | 0 | ok |
| `std.net.socket/negative/bind_in_use` | pass | call | 0 | ok |
| `std.net.socket/negative/cancelled_scope` | pass | call | 0 | ok |
| `std.net.socket/negative/connect_refused` | pass | call | 0 | ok |
| `std.net.socket/negative/invalid_address` | pass | call | 0 | ok |
| `std.net.socket/negative/must_timeout_cancel` | pass | call | 0 | ok |
| `std.net.socket/negative/timeout_zero` | pass | call | 0 | ok |
| `std.net.socket/negative/unsupported_param` | pass | call | 0 | ok |
| `std.net.socket/capability/attenuation_widen` | pass | check | 0 | ok |
| `std.net.socket/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.net.socket/capability/read_only_right_refusal` | pass | check | 0 | ok |
| `std.net.socket/capability/scope_escape` | pass | check | 0 | ok |
| `std.net.socket/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.net.socket/reloadable/load_02` | pass | load | 0 | ok |
| `std.net.socket/reloadable/load_03` | pass | load | 0 | ok |
| `std.net.socket/reloadable/load_04` | pass | load | 0 | ok |
| `std.net.socket/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.net.tls/positive/large_zero_copy_recv` | pass | call | 0 | ok |
| `std.net.tls/positive/opt_in_disable` | pass | call | 0 | ok |
| `std.net.tls/positive/policy_surface` | pass | call | 0 | ok |
| `std.net.tls/positive/verify_by_default_handshake` | pass | call | 0 | ok |
| `std.net.tls/positive/verify_default_policy` | pass | call | 0 | ok |
| `std.net.tls/negative/anchors_missing` | pass | call | 0 | ok |
| `std.net.tls/negative/cancelled_scope` | pass | call | 0 | ok |
| `std.net.tls/negative/handshake_failed` | pass | call | 0 | ok |
| `std.net.tls/negative/hostname_mismatch` | pass | call | 0 | ok |
| `std.net.tls/negative/invalid_server_name` | pass | call | 0 | ok |
| `std.net.tls/negative/timeout_zero` | pass | call | 0 | ok |
| `std.net.tls/negative/unsupported_param` | pass | call | 0 | ok |
| `std.net.tls/negative/untrusted_chain` | pass | call | 0 | ok |
| `std.net.tls/capability/effect_random_missing` | pass | check | 0 | ok |
| `std.net.tls/capability/missing_anchor_param` | pass | check | 0 | ok |
| `std.net.tls/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.net.tls/capability/read_only_right_refusal` | pass | check | 0 | ok |
| `std.net.tls/capability/scope_escape` | pass | check | 0 | ok |
| `std.net.tls/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.net.tls/reloadable/load_02` | pass | load | 0 | ok |
| `std.net.tls/reloadable/load_03` | pass | load | 0 | ok |
| `std.net.tls/reloadable/load_04` | pass | load | 0 | ok |
| `std.net.tls/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.net.dns/positive/address_formatting` | pass | call | 0 | ok |
| `std.net.dns/positive/must_timeouts_cancel` | pass | call | 0 | ok |
| `std.net.dns/positive/resolve_localhost` | pass | call | 0 | ok |
| `std.net.dns/negative/cancelled_scope` | pass | call | 0 | ok |
| `std.net.dns/negative/invalid_name` | pass | call | 0 | ok |
| `std.net.dns/negative/must_timeouts_cancel` | pass | call | 0 | ok |
| `std.net.dns/negative/resolve_addr_buffer_too_small` | pass | call | 0 | ok |
| `std.net.dns/negative/timeout_zero` | pass | call | 0 | ok |
| `std.net.dns/negative/unresolved` | pass | call | 0 | ok |
| `std.net.dns/negative/unsupported_family` | pass | call | 0 | ok |
| `std.net.dns/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.net.dns/capability/scope_escape` | pass | check | 0 | ok |
| `std.net.dns/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.net.dns/reloadable/load_02` | pass | load | 0 | ok |
| `std.net.dns/reloadable/load_03` | pass | load | 0 | ok |
| `std.net.dns/reloadable/load_04` | pass | load | 0 | ok |
| `std.net.dns/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.proto.http/positive/loopback_exchange` | pass | call | 0 | ok |
| `std.proto.http/positive/must_stream_pool_limit_timeout_cancel` | pass | call | 0 | ok |
| `std.proto.http/positive/parse_head_limits` | pass | call | 0 | ok |
| `std.proto.http/positive/pool_reuse` | pass | call | 0 | ok |
| `std.proto.http/negative/body_limit_exceeded` | pass | call | 0 | ok |
| `std.proto.http/negative/cancelled_scope` | pass | call | 0 | ok |
| `std.proto.http/negative/invalid_header_name` | pass | call | 0 | ok |
| `std.proto.http/negative/malformed_request` | pass | call | 0 | ok |
| `std.proto.http/negative/must_stream_pool_limit_timeout_cancel` | pass | call | 0 | ok |
| `std.proto.http/negative/pool_exhausted` | pass | call | 0 | ok |
| `std.proto.http/negative/stream_closed` | pass | call | 0 | ok |
| `std.proto.http/negative/timeout_zero` | pass | call | 0 | ok |
| `std.proto.http/negative/unsupported_method` | pass | call | 0 | ok |
| `std.proto.http/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.proto.http/capability/read_only_right_refusal` | pass | check | 0 | ok |
| `std.proto.http/capability/scope_escape` | pass | check | 0 | ok |
| `std.proto.http/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.proto.http/reloadable/load_02` | pass | load | 0 | ok |
| `std.proto.http/reloadable/load_03` | pass | load | 0 | ok |
| `std.proto.http/reloadable/load_04` | pass | load | 0 | ok |
| `std.proto.http/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.proto.websocket/positive/accept_and_frame_codec` | pass | call | 0 | ok |
| `std.proto.websocket/positive/must_stream_timeout_cancel` | pass | call | 0 | ok |
| `std.proto.websocket/positive/upgrade_and_header` | pass | call | 0 | ok |
| `std.proto.websocket/positive/upgrade_frame_loopback` | pass | call | 0 | ok |
| `std.proto.websocket/negative/cancelled_scope` | pass | call | 0 | ok |
| `std.proto.websocket/negative/frame_too_large` | pass | call | 0 | ok |
| `std.proto.websocket/negative/invalid_header_name` | pass | call | 0 | ok |
| `std.proto.websocket/negative/malformed_frame` | pass | call | 0 | ok |
| `std.proto.websocket/negative/must_stream_timeout_cancel` | pass | call | 0 | ok |
| `std.proto.websocket/negative/timeout_zero` | pass | call | 0 | ok |
| `std.proto.websocket/negative/unsupported_opcode` | pass | call | 0 | ok |
| `std.proto.websocket/negative/upgrade_rejected` | pass | call | 0 | ok |
| `std.proto.websocket/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.proto.websocket/capability/read_only_right_refusal` | pass | check | 0 | ok |
| `std.proto.websocket/capability/scope_escape` | pass | check | 0 | ok |
| `std.proto.websocket/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.proto.websocket/reloadable/load_02` | pass | load | 0 | ok |
| `std.proto.websocket/reloadable/load_03` | pass | load | 0 | ok |
| `std.proto.websocket/reloadable/load_04` | pass | load | 0 | ok |
| `std.proto.websocket/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.proto.codec/positive/decode_roundtrip` | pass | call | 0 | ok |
| `std.proto.codec/positive/encode_roundtrip` | pass | call | 0 | ok |
| `std.proto.codec/positive/must_bounds` | pass | call | 0 | ok |
| `std.proto.codec/negative/must_bounds` | pass | call | 0 | ok |
| `std.proto.codec/negative/over_limit` | pass | call | 0 | ok |
| `std.proto.codec/negative/truncated_input` | pass | call | 0 | ok |
| `std.proto.codec/negative/unsupported_codec` | pass | call | 0 | ok |
| `std.proto.codec/negative/varint_overlong` | pass | call | 0 | ok |
| `std.proto.codec/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.proto.codec/reloadable/load_02` | pass | load | 0 | ok |
| `std.proto.codec/reloadable/load_03` | pass | load | 0 | ok |
| `std.proto.codec/reloadable/load_04` | pass | load | 0 | ok |
| `std.proto.codec/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.http.router/positive/must_disposal` | pass | call | 0 | ok |
| `std.http.router/positive/route_match` | pass | call | 0 | ok |
| `std.http.router/negative/duplicate_route` | pass | call | 0 | ok |
| `std.http.router/negative/invalid_pattern` | pass | call | 0 | ok |
| `std.http.router/negative/method_not_allowed` | pass | call | 0 | ok |
| `std.http.router/negative/must_disposal` | pass | call | 0 | ok |
| `std.http.router/negative/route_not_found` | pass | call | 0 | ok |
| `std.http.router/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.http.router/reloadable/load_02` | pass | load | 0 | ok |
| `std.http.router/reloadable/load_03` | pass | load | 0 | ok |
| `std.http.router/reloadable/load_04` | pass | load | 0 | ok |
| `std.http.router/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.http.middleware/positive/chain_order` | pass | call | 0 | ok |
| `std.http.middleware/positive/must_disposal` | pass | call | 0 | ok |
| `std.http.middleware/negative/handler_failed` | pass | call | 0 | ok |
| `std.http.middleware/negative/must_disposal` | pass | call | 0 | ok |
| `std.http.middleware/negative/short_circuit` | pass | call | 0 | ok |
| `std.http.middleware/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.http.middleware/reloadable/load_02` | pass | load | 0 | ok |
| `std.http.middleware/reloadable/load_03` | pass | load | 0 | ok |
| `std.http.middleware/reloadable/load_04` | pass | load | 0 | ok |
| `std.http.middleware/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.http.server/positive/dispatch_head` | pass | call | 0 | ok |
| `std.http.server/positive/drain_dynamic_body` | pass | call | 0 | ok |
| `std.http.server/positive/must_graceful_timeout_cancel` | pass | call | 0 | ok |
| `std.http.server/positive/serve_lifecycle` | pass | call | 0 | ok |
| `std.http.server/negative/cancelled_scope` | pass | call | 0 | ok |
| `std.http.server/negative/handler_timeout` | pass | call | 0 | ok |
| `std.http.server/negative/lifecycle_invalid` | pass | call | 0 | ok |
| `std.http.server/negative/malformed_head` | pass | call | 0 | ok |
| `std.http.server/negative/method_not_allowed` | pass | call | 0 | ok |
| `std.http.server/negative/must_graceful_timeout_cancel` | pass | call | 0 | ok |
| `std.http.server/negative/route_not_found` | pass | call | 0 | ok |
| `std.http.server/negative/shutdown_in_progress` | pass | call | 0 | ok |
| `std.http.server/negative/shutdown_timeout` | pass | call | 0 | ok |
| `std.http.server/capability/no_capability_absent` | pass | check | 0 | ok |
| `std.http.server/capability/read_only_right_refusal` | pass | check | 0 | ok |
| `std.http.server/capability/scope_escape` | pass | check | 0 | ok |
| `std.http.server/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.http.server/reloadable/load_02` | pass | load | 0 | ok |
| `std.http.server/reloadable/load_03` | pass | load | 0 | ok |
| `std.http.server/reloadable/load_04` | pass | load | 0 | ok |
| `std.http.server/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.agent.tool/positive/attenuated_rights_allowed` | pass | call | 0 | ok |
| `std.agent.tool/positive/handler_fn_values` | pass | call | 0 | ok |
| `std.agent.tool/positive/register_and_invoke` | pass | call | 0 | ok |
| `std.agent.tool/positive/requirement_coverage` | pass | call | 0 | ok |
| `std.agent.tool/negative/attenuated_rights_denied` | pass | call | 0 | ok |
| `std.agent.tool/negative/cancelled_token` | pass | call | 0 | ok |
| `std.agent.tool/negative/class_mismatch_denied` | pass | call | 0 | ok |
| `std.agent.tool/negative/duplicate_tool_name` | pass | call | 0 | ok |
| `std.agent.tool/negative/handler_elapsed_timeout` | pass | call | 0 | ok |
| `std.agent.tool/negative/handler_input_validation` | pass | call | 0 | ok |
| `std.agent.tool/negative/input_missing_argument` | pass | call | 0 | ok |
| `std.agent.tool/negative/input_out_of_bound` | pass | call | 0 | ok |
| `std.agent.tool/negative/input_size_exceeded` | pass | call | 0 | ok |
| `std.agent.tool/negative/input_type_mismatch` | pass | call | 0 | ok |
| `std.agent.tool/negative/invalid_policy_declaration` | pass | call | 0 | ok |
| `std.agent.tool/negative/invalid_tool_name` | pass | call | 0 | ok |
| `std.agent.tool/negative/policy_denied` | pass | call | 0 | ok |
| `std.agent.tool/negative/timeout_expired` | pass | call | 0 | ok |
| `std.agent.tool/negative/tool_not_found` | pass | call | 0 | ok |
| `std.agent.tool/capability/attenuated_without_read_refused` | pass | check | 0 | ok |
| `std.agent.tool/capability/attenuation_widen` | pass | check | 0 | ok |
| `std.agent.tool/capability/root_grant_without_audit` | pass | check | 0 | ok |
| `std.agent.tool/capability/scope_escape` | pass | check | 0 | ok |
| `std.agent.tool/refusal/tool_call_capability_absent` | pass | check | 0 | ok |
| `std.agent.tool/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.agent.tool/reloadable/load_02` | pass | load | 0 | ok |
| `std.agent.tool/reloadable/load_03` | pass | load | 0 | ok |
| `std.agent.tool/reloadable/load_04` | pass | load | 0 | ok |
| `std.agent.tool/reloadable/load_05` | pass | load05 | 0 | ok |
| `std.agent.policy/positive/attenuated_rights_allowed` | pass | call | 0 | ok |
| `std.agent.policy/positive/policy_eval_allow` | pass | call | 0 | ok |
| `std.agent.policy/positive/returned_capability_after_scope_assignment` | pass | call | 0 | ok |
| `std.agent.policy/positive/returned_derived_capability` | pass | call | 0 | ok |
| `std.agent.policy/positive/returned_receipt_capability_live` | pass | call | 0 | ok |
| `std.agent.policy/negative/attenuated_rights_denied` | pass | call | 0 | ok |
| `std.agent.policy/negative/class_mismatch_denied` | pass | call | 0 | ok |
| `std.agent.policy/negative/invalid_policy_declaration` | pass | call | 0 | ok |
| `std.agent.policy/negative/policy_check_denied` | pass | call | 0 | ok |
| `std.agent.policy/capability/attenuated_without_read_refused` | pass | check | 0 | ok |
| `std.agent.policy/refusal/tool_call_capability_absent` | pass | check | 0 | ok |
| `std.agent.policy/reloadable/load_01` | pass | load01 | 0 | ok |
| `std.agent.policy/reloadable/load_02` | pass | load | 0 | ok |
| `std.agent.policy/reloadable/load_03` | pass | load | 0 | ok |
| `std.agent.policy/reloadable/load_04` | pass | load | 0 | ok |
| `std.agent.policy/reloadable/load_05` | pass | load05 | 0 | ok |

## Missing

### Modules without full fixture coverage

- none

### Conformance IDs without a fixture row

- none
