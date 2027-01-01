# tests/stdlib -- feature, conformance-ID and module map (THEMIS-STDLIB-001)

Map of every conformance ID and every module ID of the standard-library
companion artifact `spec/stdlib/themis-stdlib.md` to the cluster modules, the
fixture kinds the artifact requires, the fixture rows and the status.

This file is maintained by the standard-library module cards: a module card
adds its fixture paths to the `Fixtures` column and replaces the `Status` value
`not yet implemented` with `implemented` in the rows it covers. Keep the
conformance-ID rows in the artifact order (sections 2.5 to 14.5) and keep the
module-ID rows in artifact order.

`run_stdlib_suite.py` parses the artifact at run time and checks that the set of
conformance IDs and the set of module IDs in this file equal the sets parsed
from the artifact. A conformance ID is counted as missing while its `Status` is
`not yet implemented` or its `Fixtures` cell is `none`.

`Fixture kinds required` uses the table-layout vocabulary `positive`,
`negative`, `capability`, `refusal`, `reloadable`. The expected fixture prefix
of the artifact maps as follows: `positive:` to `positive`; `negative:` to
`negative`; `capability:` to `capability`; `capability refusal:` to `refusal`;
`network API MUST:` to `positive` and `negative`; `reloadable:` to
`reloadable`; `requirement coverage:` to `positive`.

## Conformance-ID map

| Conformance ID | Cluster | Module(s) | Fixture kinds required | Status | Fixtures |
|---|---|---|---|---|---|
| `STD-COR-01` | Core and collections | `std.core.types`, `std.core.collections` | positive | implemented | `tests/stdlib/modules/std.core.types/positive/compare_and_convert/driver.themis`, `tests/stdlib/modules/std.core.types/negative/out_of_domain_int_to_bool/driver.themis` |
| `STD-COR-02` | Core and collections | `std.core.types`, `std.core.collections` | positive | implemented | `tests/stdlib/modules/std.core.collections/positive/collections_ops/driver.themis` |
| `STD-COR-03` | Core and collections | `std.core.types`, `std.core.collections` | negative | implemented | `tests/stdlib/modules/std.core.collections/negative/out_of_bounds/driver.themis`, `tests/stdlib/modules/std.core.collections/negative/absent_key/driver.themis`, `tests/stdlib/modules/std.core.collections/negative/invalid_range/driver.themis`, `tests/stdlib/modules/std.core.collections/negative/alloc_failed/driver.themis` |
| `STD-COR-04` | Core and collections | `std.core.types`, `std.core.collections` | reloadable | implemented | `tests/stdlib/modules/std.core.types/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.core.types/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.core.types/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.core.types/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.core.types/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.core.collections/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.core.collections/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.core.collections/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.core.collections/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.core.collections/reloadable/load_05/expected.json` |
| `STD-MEM-01` | Memory and allocators | `std.mem.allocator`, `std.mem.region` | positive | implemented | `tests/stdlib/modules/std.mem.allocator/positive/allocate_and_release/driver.themis`, `tests/stdlib/modules/std.mem.allocator/negative/invalid_alignment/driver.themis` |
| `STD-MEM-02` | Memory and allocators | `std.mem.allocator`, `std.mem.region` | positive | implemented | `tests/stdlib/modules/std.mem.region/positive/arena_lifecycle/driver.themis`, `tests/stdlib/modules/std.mem.allocator/positive/allocate_and_release/driver.themis` |
| `STD-MEM-03` | Memory and allocators | `std.mem.allocator`, `std.mem.region` | negative | implemented | `tests/stdlib/modules/std.mem.region/negative/use_after_release/driver.themis`, `tests/stdlib/modules/std.mem.region/negative/capacity_exceeded/driver.themis`, `tests/stdlib/modules/std.mem.region/negative/invalid_alignment/driver.themis`, `tests/stdlib/modules/std.mem.region/negative/alloc_failed/driver.themis`, `tests/stdlib/modules/std.mem.allocator/negative/invalid_alignment/driver.themis` |
| `STD-MEM-04` | Memory and allocators | `std.mem.allocator`, `std.mem.region` | reloadable | implemented | `tests/stdlib/modules/std.mem.allocator/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.mem.allocator/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.mem.allocator/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.mem.allocator/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.mem.allocator/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.mem.region/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.mem.region/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.mem.region/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.mem.region/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.mem.region/reloadable/load_05/expected.json` |
| `STD-SYN-01` | Sync and task | `std.sync.atomic`, `std.sync.task` | positive | implemented | `tests/stdlib/modules/std.sync.atomic/positive/atomic_tiers/driver.themis` |
| `STD-SYN-02` | Sync and task | `std.sync.atomic`, `std.sync.task` | positive | implemented | `tests/stdlib/modules/std.sync.task/positive/scope_lifecycle/driver.themis`, `tests/stdlib/modules/std.sync.task/positive/concurrent_children/driver.themis` |
| `STD-SYN-03` | Sync and task | `std.sync.atomic`, `std.sync.task` | negative | implemented | `tests/stdlib/modules/std.sync.atomic/negative/try_lock_held/driver.themis`, `tests/stdlib/modules/std.sync.task/negative/checkpoint_cancelled/driver.themis`, `tests/stdlib/modules/std.sync.task/negative/child_failed/driver.themis`, `tests/stdlib/modules/std.sync.task/negative/scope_timeout/driver.themis`, `tests/stdlib/modules/std.sync.task/negative/cross_task_value/driver.themis` |
| `STD-SYN-04` | Sync and task | `std.sync.atomic`, `std.sync.task` | reloadable | implemented | `tests/stdlib/modules/std.sync.atomic/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.sync.atomic/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.sync.atomic/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.sync.atomic/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.sync.atomic/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.sync.task/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.sync.task/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.sync.task/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.sync.task/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.sync.task/reloadable/load_05/expected.json` |
| `STD-TIM-01` | Time | `std.time.clock` | positive | implemented | `tests/stdlib/modules/std.time.clock/positive/clock_reading/driver.themis` |
| `STD-TIM-02` | Time | `std.time.clock` | negative | implemented | `tests/stdlib/modules/std.time.clock/negative/negative_duration/driver.themis`, `tests/stdlib/modules/std.time.clock/negative/deadline_overflow/driver.themis` |
| `STD-TIM-03` | Time | `std.time.clock` | reloadable | implemented | `tests/stdlib/modules/std.time.clock/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.time.clock/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.time.clock/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.time.clock/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.time.clock/reloadable/load_05/expected.json` |
| `STD-LOG-01` | Logging and tracing | `std.log.trace` | positive | implemented | `tests/stdlib/modules/std.log.trace/positive/log_and_span/driver.themis` |
| `STD-LOG-02` | Logging and tracing | `std.log.trace` | negative | implemented | `tests/stdlib/modules/std.log.trace/negative/sink_rejected/driver.themis`, `tests/stdlib/modules/std.log.trace/negative/invalid_record/driver.themis`, `tests/stdlib/modules/std.log.trace/negative/closed_span/driver.themis` |
| `STD-LOG-03` | Logging and tracing | `std.log.trace` | reloadable | implemented | `tests/stdlib/modules/std.log.trace/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.log.trace/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.log.trace/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.log.trace/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.log.trace/reloadable/load_05/expected.json` |
| `STD-TST-01` | Test and introspection | `std.test.introspect` | positive | implemented | `tests/stdlib/modules/std.test.introspect/positive/introspect_and_assert/driver.themis` |
| `STD-TST-02` | Test and introspection | `std.test.introspect` | negative | implemented | `tests/stdlib/modules/std.test.introspect/negative/assertion_failed/driver.themis`, `tests/stdlib/modules/std.test.introspect/negative/invalid_declaration/driver.themis`, `tests/stdlib/modules/std.test.introspect/negative/unavailable_metadata/driver.themis` |
| `STD-TST-03` | Test and introspection | `std.test.introspect` | reloadable | implemented | `tests/stdlib/modules/std.test.introspect/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.test.introspect/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.test.introspect/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.test.introspect/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.test.introspect/reloadable/load_05/expected.json` |
| `STD-FS-01` | Filesystem | `std.fs.path`, `std.fs.file`, `std.fs.dir` | positive | implemented | `tests/stdlib/modules/std.fs.path/positive/path_validate_join/driver.themis`, `tests/stdlib/modules/std.fs.path/positive/path_join_allocator/driver.themis`, `tests/stdlib/modules/std.fs.file/positive/file_lifecycle/driver.themis`, `tests/stdlib/modules/std.fs.file/positive/large_zero_copy_read/driver.themis`, `tests/stdlib/modules/std.fs.dir/positive/dir_lifecycle/driver.themis` |
| `STD-FS-02` | Filesystem | `std.fs.path`, `std.fs.file`, `std.fs.dir` | negative | implemented | `tests/stdlib/modules/std.fs.path/negative/invalid_path/driver.themis`, `tests/stdlib/modules/std.fs.path/negative/path_join_invalid/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/invalid_path/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/absent_path/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/closed_handle/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/kind_mismatch/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/io_failure/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/read_into_empty_buffer/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/invalid_path/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/absent_dir/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/kind_mismatch/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/closed_handle/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/io_failure/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/name_into_empty_buffer/driver.themis` |
| `STD-FS-03` | Filesystem | `std.fs.path`, `std.fs.file`, `std.fs.dir` | capability | implemented (static read-only attenuated write refusal through `requires read`/`requires write` on the public operations and capability fixtures `attenuated_read_only_write`; runtime attenuation `attenuate` lowers to TIR `capability_derive` / `_themis_rt_capability_derive` and the host refuses the write right on the derived handle: `std.fs.file/negative/attenuated_write_denied` and `std.fs.dir/negative/attenuated_write_denied` assert the runtime `STD-E-FS-03` refusal; the host-bound intrinsics carry no `requires` annotation, the public wrappers carry it) | `tests/stdlib/modules/std.fs.file/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.fs.file/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.fs.file/capability/attenuated_read_only_write/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/attenuated_write_denied/driver.themis`, `tests/stdlib/modules/std.fs.dir/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.fs.dir/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.fs.dir/capability/attenuated_read_only_write/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/attenuated_write_denied/driver.themis` |
| `STD-FS-04` | Filesystem | `std.fs.path`, `std.fs.file`, `std.fs.dir` | reloadable | implemented | `tests/stdlib/modules/std.fs.path/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.fs.path/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.fs.path/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.fs.path/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.fs.path/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_05/expected.json` |
| `STD-OS-01` | Process and OS | `std.os.process`, `std.os.system` | positive | implemented | `tests/stdlib/modules/std.os.process/positive/args_env_identity/driver.themis`, `tests/stdlib/modules/std.os.process/positive/self_signal_delivery/driver.themis`, `tests/stdlib/modules/std.os.system/positive/error_map_and_profile/driver.themis` |
| `STD-OS-02` | Process and OS | `std.os.process`, `std.os.system` | negative | implemented | `tests/stdlib/modules/std.os.process/negative/env_absent/driver.themis`, `tests/stdlib/modules/std.os.process/negative/arg_out_of_range/driver.themis`, `tests/stdlib/modules/std.os.process/negative/env_name_invalid/driver.themis`, `tests/stdlib/modules/std.os.process/negative/op_unavailable/driver.themis`, `tests/stdlib/modules/std.os.process/negative/terminate_status_mapping/driver.themis`, `tests/stdlib/modules/std.os.process/negative/byte_buffer_too_small/driver.themis`, `tests/stdlib/modules/std.os.system/negative/unmappable_error/driver.themis`, `tests/stdlib/modules/std.os.system/negative/invalid_exit_status/driver.themis` |
| `STD-OS-03` | Process and OS | `std.os.process`, `std.os.system` | capability | implemented | `tests/stdlib/modules/std.os.process/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.os.process/capability/grant_without_audit/source.themis`, `tests/stdlib/modules/std.os.process/capability/derived_process_control/source.themis` |
| `STD-OS-04` | Process and OS | `std.os.process`, `std.os.system` | reloadable | implemented | `tests/stdlib/modules/std.os.process/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.os.process/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.os.process/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.os.process/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.os.process/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_05/expected.json` |
| `STD-CRY-01` | Crypto | `std.crypto.digest`, `std.crypto.random` | positive | implemented | `tests/stdlib/modules/std.crypto.digest/positive/digest_vectors/driver.themis`, `tests/stdlib/modules/std.crypto.random/positive/entropy_fill/driver.themis` |
| `STD-CRY-02` | Crypto | `std.crypto.digest`, `std.crypto.random` | negative | implemented | `tests/stdlib/modules/std.crypto.digest/negative/unsupported_selector/driver.themis`, `tests/stdlib/modules/std.crypto.digest/negative/invalid_key/driver.themis`, `tests/stdlib/modules/std.crypto.digest/negative/invalid_length/driver.themis`, `tests/stdlib/modules/std.crypto.digest/negative/tag_mismatch/driver.themis`, `tests/stdlib/modules/std.crypto.digest/negative/bytes_invalid_key/driver.themis`, `tests/stdlib/modules/std.crypto.digest/negative/bytes_invalid_tag_length/driver.themis`, `tests/stdlib/modules/std.crypto.random/negative/entropy_unavailable/driver.themis`, `tests/stdlib/modules/std.crypto.random/negative/invalid_length/driver.themis`, `tests/stdlib/modules/std.crypto.random/refusal/effect_random_missing/driver.themis` |
| `STD-CRY-03` | Crypto | `std.crypto.digest`, `std.crypto.random` | reloadable | implemented | `tests/stdlib/modules/std.crypto.digest/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.crypto.digest/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.crypto.digest/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.crypto.digest/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.crypto.digest/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_05/expected.json` |
| `STD-NET-01` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | positive | implemented (TCP listener/connect/send/receive and UDP datagram loopback with received bytes observed through the ABI 0.6.0 direct-into zero-copy convention; host name resolution to a bounded address list with formatted address text through `dns_resolve_addr`; real TLS 1.2 handshake with certificate verification by default against the supplied CA trust anchor and an explicit entropy source, via the documented in-process loopback TLS peer for single-threaded fixtures) | tests/stdlib/modules/std.net.socket/positive/tcp_udp_loopback/driver.themis`, `tests/stdlib/modules/std.net.socket/positive/recv_bytes_loopback/driver.themis`, `tests/stdlib/modules/std.net.socket/positive/large_zero_copy_recv/driver.themis`, `tests/stdlib/modules/std.net.socket/positive/timeouts_cancel_check/driver.themis`, `tests/stdlib/modules/std.net.tls/positive/verify_by_default_handshake/driver.themis`, `tests/stdlib/modules/std.net.tls/positive/large_zero_copy_recv/driver.themis`, `tests/stdlib/modules/std.net.tls/positive/opt_in_disable/driver.themis`, `tests/stdlib/modules/std.net.tls/positive/verify_default_policy/driver.themis`, `tests/stdlib/modules/std.net.dns/positive/resolve_localhost/driver.themis`, `tests/stdlib/modules/std.net.dns/positive/address_formatting/driver.themis`, `tests/stdlib/modules/std.net.dns/positive/must_timeouts_cancel/driver.themis |
| `STD-NET-02` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | negative | implemented (clauses STD-E-NET-01..06 and -07/-08/-09/-10 all pass: refused/unreachable connect, bind in use, timeout, cancellation, invalid address/name, unresolved name, untrusted TLS chain with verification by default, handshake failure against a non-TLS peer, malformed trust anchors, unsupported parameter) | tests/stdlib/modules/std.net.socket/negative/connect_refused/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/bind_in_use/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/invalid_address/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/unsupported_param/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/handshake_failed/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/untrusted_chain/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/hostname_mismatch/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/anchors_missing/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/unsupported_param/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/invalid_server_name/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/unresolved/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/resolve_addr_buffer_too_small/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/invalid_name/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/unsupported_family/driver.themis |
| `STD-NET-03` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | capability | implemented (no capability on the call path CAP-ABSENT, scope escape, attenuation widen, read-only attenuated right refusal CAP-RIGHT-ABSENT through `requires` annotations on the grant parameters of the network operations, TLS handshake with no explicit trust anchor parameter rejected) | tests/stdlib/modules/std.net.socket/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.net.socket/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.net.socket/capability/attenuation_widen/source.themis`, `tests/stdlib/modules/std.net.socket/capability/read_only_right_refusal/driver.themis`, `tests/stdlib/modules/std.net.tls/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.net.tls/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.net.tls/capability/missing_anchor_param/driver.themis`, `tests/stdlib/modules/std.net.tls/capability/effect_random_missing/driver.themis`, `tests/stdlib/modules/std.net.tls/capability/read_only_right_refusal/driver.themis`, `tests/stdlib/modules/std.net.dns/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.net.dns/capability/scope_escape/driver.themis |
| `STD-NET-04` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | positive, negative | implemented (timeouts and cancellation on connect/accept/receive/send/resolve/handshake return STD-E-NET-03/04; certificate verification by default rejects an untrusted chain and a server-name mismatch with STD-E-NET-07; the explicit opt-in pair verify_mode 2 + opt_in 1 is the only path that disables verification) | tests/stdlib/modules/std.net.socket/positive/timeouts_cancel_check/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/must_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.net.tls/positive/verify_by_default_handshake/driver.themis`, `tests/stdlib/modules/std.net.tls/positive/opt_in_disable/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/untrusted_chain/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/hostname_mismatch/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.net.dns/positive/address_formatting/driver.themis`, `tests/stdlib/modules/std.net.dns/positive/must_timeouts_cancel/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/must_timeouts_cancel/driver.themis |
| `STD-NET-05` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | reloadable | implemented (std.net.socket, std.net.tls and std.net.dns LOAD-01..05 pass) | tests/stdlib/modules/std.net.socket/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.net.socket/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.net.socket/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.net.socket/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.net.socket/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_05/expected.json |
| `STD-PRO-01` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | positive | implemented (HTTP parse/limit/pool clauses, loopback client exchange of a serialized request with a streamed body write and an observed response, WebSocket upgrade and frame header parsing, Sec-WebSocket-Accept SHA-1/base64 derivation, masked/unmasked frame encode and decode, server-to-client wire bytes observed through the host-buffer convention, and a codec encode/decode round trip over the Bytes primitives) | tests/stdlib/modules/std.proto.http/positive/parse_head_limits/driver.themis`, `tests/stdlib/modules/std.proto.http/positive/pool_reuse/driver.themis`, `tests/stdlib/modules/std.proto.http/positive/must_stream_pool_limit_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.http/positive/loopback_exchange/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/upgrade_and_header/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/must_stream_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/upgrade_frame_loopback/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/decode_roundtrip/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/must_bounds/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/driver.themis |
| `STD-PRO-02` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | negative | implemented (STD-E-PRO-01..10 clauses all pass: malformed message, body limit, unsupported method/parameter, timeout, cancellation, pool exhausted, stream closed, codec failure, rejected upgrade/frame, invalid header name) | tests/stdlib/modules/std.proto.http/negative/malformed_request/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/body_limit_exceeded/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/unsupported_method/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/pool_exhausted/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/stream_closed/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/invalid_header_name/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/must_stream_pool_limit_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/malformed_frame/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/unsupported_opcode/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/frame_too_large/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/upgrade_rejected/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/invalid_header_name/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/must_stream_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/truncated_input/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/varint_overlong/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/unsupported_codec/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/over_limit/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/must_bounds/driver.themis |
| `STD-PRO-03` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | capability | implemented (HTTP and WebSocket operations with no network capability CAP-ABSENT, scope escape, read-only attenuated right refusal CAP-RIGHT-ABSENT for a request and an upgrade; the codec requires no capability value) | tests/stdlib/modules/std.proto.http/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.proto.http/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.proto.http/capability/read_only_right_refusal/driver.themis`, `tests/stdlib/modules/std.proto.websocket/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.proto.websocket/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.proto.websocket/capability/read_only_right_refusal/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/decode_roundtrip/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/must_bounds/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/driver.themis |
| `STD-PRO-04` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | positive, negative | implemented (streaming body write/read with declared buffer bounds, pool reuse and exhaustion STD-E-PRO-06, body limit STD-E-PRO-02, timeouts STD-E-PRO-04, cancellation STD-E-PRO-05, codec input/output bounds and encode out_limit over the Bytes primitives) | tests/stdlib/modules/std.proto.http/positive/must_stream_pool_limit_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.http/positive/loopback_exchange/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/body_limit_exceeded/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/pool_exhausted/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/stream_closed/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/must_stream_pool_limit_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/must_stream_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/upgrade_frame_loopback/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/must_stream_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/must_bounds/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/must_bounds/driver.themis |
| `STD-PRO-05` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | reloadable | implemented (std.proto.http, std.proto.websocket and std.proto.codec LOAD-01..05 pass) | tests/stdlib/modules/std.proto.http/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.proto.http/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.proto.http/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.proto.http/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.proto.http/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_05/expected.json |
| `STD-HTT-01` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | positive | implemented (router registration stores a first-class handler function value `fn (route_request) -> Result <route_response, Text>` and `route_dispatch` calls the matched handler directly with the request value through TIR 0.0.9 `fn_ref`/`call_indirect`, returning its Result unchanged (handler identity, request echo, custom status and handler-error propagation checked); the middleware chain runs slots m0..m(count-1) in declared order and calls the application handler function value `fn (mw_request) -> Result <mw_response, Text>` directly with the request once every slot passes, mapping a handler error to STD-E-HTT-06 and never calling the handler on a short-circuiting slot or forged chain; the server parses the wire head from bytes received through the ABI 0.6.0 direct-into receive API, builds dynamic responses with the explicit allocator and drains a genuine concurrent in-flight handler within the declared drain budget) | `tests/stdlib/modules/std.http.router/positive/route_match/driver.themis`, `tests/stdlib/modules/std.http.router/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/chain_order/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.server/positive/serve_lifecycle/driver.themis`, `tests/stdlib/modules/std.http.server/positive/dispatch_head/driver.themis`, `tests/stdlib/modules/std.http.server/positive/must_graceful_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.http.server/positive/drain_dynamic_body/driver.themis` |
| `STD-HTT-02` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | negative | implemented (STD-E-HTT-01 route_not_found, -02 method_not_allowed, -03 invalid_pattern, -04 duplicate_route, -05 middleware rejected request, -06 handler failed, -07 lifecycle_invalid, -08 shutdown_timeout, -09 shutdown_in_progress and -10 handler_timeout all pass; the server delegations report the transport/protocol codes unchanged) | tests/stdlib/modules/std.http.router/negative/route_not_found/driver.themis`, `tests/stdlib/modules/std.http.router/negative/method_not_allowed/driver.themis`, `tests/stdlib/modules/std.http.router/negative/invalid_pattern/driver.themis`, `tests/stdlib/modules/std.http.router/negative/duplicate_route/driver.themis`, `tests/stdlib/modules/std.http.router/negative/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.middleware/negative/short_circuit/driver.themis`, `tests/stdlib/modules/std.http.middleware/negative/handler_failed/driver.themis`, `tests/stdlib/modules/std.http.middleware/negative/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.server/negative/lifecycle_invalid/driver.themis`, `tests/stdlib/modules/std.http.server/negative/shutdown_timeout/driver.themis`, `tests/stdlib/modules/std.http.server/negative/shutdown_in_progress/driver.themis`, `tests/stdlib/modules/std.http.server/negative/handler_timeout/driver.themis`, `tests/stdlib/modules/std.http.server/negative/route_not_found/driver.themis`, `tests/stdlib/modules/std.http.server/negative/method_not_allowed/driver.themis`, `tests/stdlib/modules/std.http.server/negative/malformed_head/driver.themis |
| `STD-HTT-03` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | capability | implemented (routing and middleware need no capability value; server serve with no network capability CAP-ABSENT, scope escape, and read-only attenuated right refusal CAP-RIGHT-ABSENT through the `requires read, write, call` annotation on the server serve grant parameters) | tests/stdlib/modules/std.http.router/positive/route_match/driver.themis`, `tests/stdlib/modules/std.http.router/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/chain_order/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.server/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.http.server/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.http.server/capability/read_only_right_refusal/driver.themis |
| `STD-HTT-04` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | positive, negative | implemented (graceful shutdown drains a genuine concurrent in-flight handler task within the declared drain budget and returns STD-E-HTT-08 when the drain budget expires against the in-flight handler; a request during shutdown returns STD-E-HTT-09; handler timeout returns STD-E-HTT-10; cancellation cancels the in-flight handler at a declared checkpoint with the transport cancelled code STD-E-NET-04; router/middleware dispatch is deterministic over the declared caps) | tests/stdlib/modules/std.http.router/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.router/negative/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.router/negative/route_not_found/driver.themis`, `tests/stdlib/modules/std.http.router/negative/method_not_allowed/driver.themis`, `tests/stdlib/modules/std.http.router/negative/invalid_pattern/driver.themis`, `tests/stdlib/modules/std.http.router/negative/duplicate_route/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.middleware/negative/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.server/positive/must_graceful_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.http.server/positive/drain_dynamic_body/driver.themis`, `tests/stdlib/modules/std.http.server/negative/must_graceful_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.http.server/negative/cancelled_scope/driver.themis |
| `STD-HTT-05` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | reloadable | implemented (std.http.router, std.http.middleware and std.http.server LOAD-01..05 pass) | tests/stdlib/modules/std.http.router/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.http.router/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.http.router/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.http.router/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.http.router/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.http.server/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.http.server/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.http.server/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.http.server/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.http.server/reloadable/load_05/expected.json |
| `STD-AGT-01` | Agent SDK | `std.agent.tool`, `std.agent.policy` | positive | implemented (std.agent.tool: closed tool table registration and deterministic dispatch via positive register_and_invoke; function-value handler dispatch with scalar, bounded two-field record kind 4 and bounded list kind 5 inputs via positive handler_fn_values; runtime attenuation allowed path via positive attenuated_rights_allowed (read-only derived capability admitted for a read-only policy); std.agent.policy: policy_default_rights closed map, policy_audit_required, policy_validate, policy_register/policy_lookup/policy_check/policy_check_tool via positive policy_eval_allow and the read-only attenuated allowed path via positive attenuated_rights_allowed) | `tests/stdlib/modules/std.agent.tool/positive/register_and_invoke/driver.themis`, `tests/stdlib/modules/std.agent.tool/positive/handler_fn_values/driver.themis`, `tests/stdlib/modules/std.agent.tool/positive/attenuated_rights_allowed/driver.themis`, `tests/stdlib/modules/std.agent.policy/positive/policy_eval_allow/driver.themis`, `tests/stdlib/modules/std.agent.policy/positive/attenuated_rights_allowed/driver.themis` |
| `STD-AGT-02` | Agent SDK | `std.agent.tool`, `std.agent.policy` | negative | implemented (std.agent.tool: STD-E-AGT-01..07 and -09..11 via negative duplicate_tool_name, invalid_tool_name, tool_not_found, input_type_mismatch, input_missing_argument, input_out_of_bound, input_size_exceeded, invalid_policy_declaration, timeout_expired, cancelled_token, handler_input_validation (record/list bounds) and handler_elapsed_timeout (slow function-value handler over the declared invocation timeout -> STD-E-AGT-10, cancelled token -> STD-E-AGT-11); no case panics and no rejected call invokes the handler; std.agent.policy: invalid_policy_declaration covers class tag 6/-1, rights 16/-1, audit 2, non-attenuable classes 3/4/5 without audit, tool_tag 0/17, duplicate tool_tag and ninth entry -> STD-E-AGT-09) | `tests/stdlib/modules/std.agent.tool/negative/duplicate_tool_name/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/invalid_tool_name/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/tool_not_found/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/input_type_mismatch/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/input_missing_argument/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/input_out_of_bound/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/input_size_exceeded/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/invalid_policy_declaration/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/timeout_expired/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/cancelled_token/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/handler_input_validation/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/handler_elapsed_timeout/driver.themis`, `tests/stdlib/modules/std.agent.policy/negative/invalid_policy_declaration/driver.themis` |
| `STD-AGT-03` | Agent SDK | `std.agent.tool`, `std.agent.policy` | capability | implemented (std.agent.tool: attenuation widen CAP-RIGHTS-WIDEN, scope escape CAP-SCOPE-ESCAPE, process_control root grant without audit SYN-MISSING-AUDIT-MARKER, invalid policy declaration STD-E-AGT-09, static write-only attenuation refusal CAP-RIGHT-ABSENT via capability/attenuated_without_read_refused; std.agent.policy: own capability fixture capability/attenuated_without_read_refused (write-only attenuation reaching policy_check -> CAP-RIGHT-ABSENT); runtime attenuation executes through `attenuate` -> TIR `capability_derive` -> `_themis_rt_capability_derive` with the narrowed rights mask, and the capability class tag is observable through `_themis_rt_capability_class` (class-mismatch refusals under STD-AGT-04)) | `tests/stdlib/modules/std.agent.tool/capability/attenuation_widen/source.themis`, `tests/stdlib/modules/std.agent.tool/capability/scope_escape/source.themis`, `tests/stdlib/modules/std.agent.tool/capability/root_grant_without_audit/source.themis`, `tests/stdlib/modules/std.agent.tool/capability/attenuated_without_read_refused/driver.themis`, `tests/stdlib/modules/std.agent.policy/capability/attenuated_without_read_refused/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/invalid_policy_declaration/driver.themis`, `tests/stdlib/modules/std.agent.policy/negative/invalid_policy_declaration/driver.themis`, `tests/stdlib/modules/std.agent.policy/positive/returned_derived_capability/driver.themis`, `tests/stdlib/modules/std.agent.policy/positive/returned_receipt_capability_live/driver.themis`, `tests/stdlib/modules/std.agent.policy/positive/returned_capability_after_scope_assignment/driver.themis` |
| `STD-AGT-04` | Agent SDK | `std.agent.tool`, `std.agent.policy` | refusal | implemented (runtime dispatch refusal STD-E-AGT-08 (1308) with handler not invoked: negative/policy_denied masks 4/8/12/15 denied on rights 3; class identity class_mismatch_denied (network/process_control/generic/ffi/device policies denied on the filesystem capability tag 1, class 1 admitted); runtime attenuation attenuated_rights_denied (read-only derived capability refused for a policy requiring write/call/attenuate, handler not invoked; read-only allowed path in positive/attenuated_rights_allowed); std.agent.policy negative/policy_check_denied (runtime masks denied, absent mapping fails closed, masks 0/3 admitted), class_mismatch_denied and attenuated_rights_denied; static compile-and-verification refusal CAP-ABSENT via refusal/tool_call_capability_absent for both std.agent.tool and std.agent.policy) | `tests/stdlib/modules/std.agent.tool/refusal/tool_call_capability_absent/source.themis`, `tests/stdlib/modules/std.agent.policy/refusal/tool_call_capability_absent/source.themis`, `tests/stdlib/modules/std.agent.tool/negative/policy_denied/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/class_mismatch_denied/driver.themis`, `tests/stdlib/modules/std.agent.tool/negative/attenuated_rights_denied/driver.themis`, `tests/stdlib/modules/std.agent.policy/negative/policy_check_denied/driver.themis`, `tests/stdlib/modules/std.agent.policy/negative/class_mismatch_denied/driver.themis`, `tests/stdlib/modules/std.agent.policy/negative/attenuated_rights_denied/driver.themis` |
| `STD-AGT-05` | Agent SDK | `std.agent.tool`, `std.agent.policy` | reloadable | implemented (std.agent.tool LOAD-01..05: load_05 export-change pair renames tool_count to tool_count_v2 and the body-only control pair changes the tool_name_ok bound literal 32 to 31; std.agent.policy LOAD-01..05: load_05 export-change pair renames policy_count to policy_count_v2 and the body-only control pair changes the policy_audit_required bound le 5 to le 4; the boundary capability_grant of the effects-none policy/tool functions is exempt from the class-effect rule per lead ruling) | `tests/stdlib/modules/std.agent.tool/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.agent.tool/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.agent.tool/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.agent.tool/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.agent.tool/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.agent.policy/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.agent.policy/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.agent.policy/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.agent.policy/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.agent.policy/reloadable/load_05/expected.json` |
| `STD-AGT-06` | Agent SDK | `std.agent.tool`, `std.agent.policy` | positive | implemented (std.agent.tool clauses implemented by positive requirement_coverage and handler_fn_values: structured tool declarations, closed table deterministic dispatch by name, typed Int/Bool/Text and multi-field record/list input validation, function-value handlers and policy satisfied with masks 0/1/3 on the filesystem boundary grant; std.agent.policy clauses implemented by positive policy_eval_allow) | `tests/stdlib/modules/std.agent.tool/positive/requirement_coverage/driver.themis`, `tests/stdlib/modules/std.agent.tool/positive/handler_fn_values/driver.themis`, `tests/stdlib/modules/std.agent.policy/positive/policy_eval_allow/driver.themis` |

Note on `STD-COR-04`: the row covers both core modules. Both `std.core.types`
and `std.core.collections` pass their `load_01` to `load_05` fixtures, so the
row is implemented.

Note on `STD-MEM-01`: the `std.mem.allocator` positive fixture and its negative
`STD-E-MEM-02` alignment fixture carry this row for the explicit allocator
interface; the row's fixture cells list the allocator rows.

Note on `STD-MEM-02`, `STD-MEM-03` and `STD-MEM-04`: all three rows cover
`std.mem.allocator` and `std.mem.region`. `std.mem.allocator` supplies the
allocator positive fixture and its `STD-E-MEM-02` negative fixture
(`tests/stdlib/modules/std.mem.allocator/negative/invalid_alignment/driver.themis`);
`std.mem.region` supplies the region and arena positive fixture
(`tests/stdlib/modules/std.mem.region/positive/arena_lifecycle/driver.themis`)
and the `STD-E-MEM-01`, `STD-E-MEM-02`, `STD-E-MEM-03` and `STD-E-MEM-04`
negative fixtures. For `STD-MEM-04` both modules pass `load_01` to `load_05`.

Note on `STD-SYN-01`: `std.sync.atomic` supplies the positive fixture
`tests/stdlib/modules/std.sync.atomic/positive/atomic_tiers/driver.themis`
(load, store and cas across the `seq` and `relaxed` tiers for Int, Float and
Bool). `STD-SYN-02` (structured scope with spawn, join, cancel token and
timeout) is supplied by `std.sync.task` with its positive fixture
`tests/stdlib/modules/std.sync.task/positive/scope_lifecycle/driver.themis`, `tests/stdlib/modules/std.sync.task/positive/concurrent_children/driver.themis`
(scope open with fail_fast policy and bounded timeout, spawn, join with status
0, normal checkpoint, cancel and a cancelled checkpoint); the atomic module has
no structured scope.

Note on `STD-SYN-03`: the row is shared by `std.sync.atomic` and `std.sync.task`.
`std.sync.atomic` supplies the `STD-E-SYN-05` try-lock fixture
(`tests/stdlib/modules/std.sync.atomic/negative/try_lock_held/driver.themis`:
a non-blocking acquisition on a held atomic Bool lock returns `STD-E-SYN-05`).
`std.sync.task` supplies the four remaining codes of the row: cancelled token
returns `STD-E-SYN-01`
(`tests/stdlib/modules/std.sync.task/negative/checkpoint_cancelled/driver.themis`),
scope timeout returns `STD-E-SYN-03`
(`tests/stdlib/modules/std.sync.task/negative/scope_timeout/driver.themis`),
rejected cross-task value returns `STD-E-SYN-04`
(`tests/stdlib/modules/std.sync.task/negative/cross_task_value/driver.themis`),
and the joined child join-failure path returns `STD-E-SYN-02`
(`tests/stdlib/modules/std.sync.task/negative/child_failed/driver.themis`;
the host runtime records no distinct child-failure status, so the fixture
exercises the reachable rejected-join status path).

Note on `STD-SYN-04`: the row requires both sync modules to pass `load_01` to
`load_05`. `std.sync.atomic` and `std.sync.task` each pass their five
reloadable cases.

Note on `STD-FS-01` and `STD-FS-02`: the two rows are shared by
`std.fs.path`, `std.fs.file` and `std.fs.dir`. `std.fs.path` supplies the
lexical path part: `STD-FS-01` positive
`tests/stdlib/modules/std.fs.path/positive/path_validate_join/driver.themis`
(path validation, absolute check and zero-copy parent and name views) and
`STD-FS-02` negative
`tests/stdlib/modules/std.fs.path/negative/invalid_path/driver.themis` (empty
path and NUL byte return `STD-E-FS-01`). The harness call entry is a
zero-parameter fn and an `Allocator` value can only be a parameter, so the
allocating `path_join` export is compiled and type-checked by the module build
but is not called from a call-mode driver (recorded gap in the module
doc-comment). The file and directory clauses of the two rows arrive with the
`std.fs.file` and `std.fs.dir` module cards.

Note on `STD-FS-04`: the row requires all three filesystem modules to pass
`load_01` to `load_05`. `std.fs.path` supplies its five reloadable cases
(`tests/stdlib/modules/std.fs.path/reloadable/load_01/expected.json` to
`load_05/expected.json`); `std.fs.file` supplies `load_01` to `load_05`
(`tests/stdlib/modules/std.fs.file/reloadable/load_01/expected.json` to
`load_05/expected.json`); and `std.fs.dir` supplies `load_01` to `load_05`
(`tests/stdlib/modules/std.fs.dir/reloadable/load_01/expected.json` to
`load_05/expected.json`). All three modules pass their five reloadable cases,
so the row is `implemented`. The harness gaps that earlier blocked the
`std.fs.file` call and `load_01` to `load_04` fixtures (stale empty
`entry_grants` rule, grant parameter in the metadata export signature, and the
closed descriptor schema rejecting an empty capability `native_symbol`) were
fixed by the ABI 0.3.0 harness and compiler sync cards; no fixture is blocked.

Note on `STD-FS-01`, `STD-FS-02` and `STD-FS-03` for `std.fs.file`: the module
`std/fs/file.themis` supplies the file clauses of the three rows:
`positive/file_lifecycle` (open, write a text payload, seek, read into an
explicit allocator buffer, seek and read the same bytes into a caller Text
buffer with `file_read_into` over the ABI 0.6.0 direct-into read path
asserting the observed bytes `themis` and an EOF read of 0, stat kind and size,
close),
`negative/invalid_path` (`STD-E-FS-01`), `negative/absent_path`
(`STD-E-FS-02`), `negative/io_failure` (`STD-E-FS-04`),
`negative/closed_handle` (`STD-E-FS-05`, file_read, file_read_into and a second
close), `negative/kind_mismatch` (`STD-E-FS-06`),
`negative/read_into_empty_buffer` (`STD-E-FS-04` without a host call),
`capability/no_capability_absent` (`CAP-ABSENT`),
`capability/scope_escape` (`CAP-SCOPE-ESCAPE`, lexical revocation) and
`capability/attenuated_read_only_write` (`CAP-RIGHT-ABSENT`). WP-29 closure: the
STD-FS-03 read-only attenuated write clause is enforced statically by the
`requires read` / `requires write` annotations on the grant parameters of the
read, write and metadata operations and on their bound intrinsics; the runtime
host `capability_check` right mask still maps a refused write to STD-E-FS-03.
Runtime attenuation executes: `attenuate` lowers to `capability_derive` /
`_themis_rt_capability_derive` and `negative/attenuated_write_denied` asserts
the host refusal of the write right on the derived read-only handle
(`STD-E-FS-03`); the host-bound intrinsics carry no `requires` annotation while
the public wrappers do. Read buffers are caller-owned Text values allocated
from the explicit `heap` allocator, and `file_read_into` reads directly into
them through the ABI 0.6.0 `_themis_rt_fs_read` text-buffer binding (the
ABI 0.5.0 host-buffer `themis_rt_buf_len`/`copy`/`release` path remains the
compatibility fallback; no bytes are returned by the module).

Note on `STD-FS-01`, `STD-FS-02` and `STD-FS-03` for `std.fs.dir`: the module
`std/fs/dir.themis` supplies the directory clauses of the three rows under the
same `filesystem_cap` grant (all six directory symbols bound, the shared
`themis_rt_fs_stat`/`close` handle the entry token and dir handle):
`positive/dir_lifecycle` (create a directory and one nested entry, open, next
returns a token then 0 when exhausted, entry name length (9 bytes), kind,
`dir_entry_name_into` copying the observed entry name bytes `entry.tmp`
directly into a caller Text buffer through the ABI 0.6.0 direct-into path,
close token and
handle, remove the entry and the directory), `negative/invalid_path`
(`STD-E-FS-01`), `negative/absent_dir` (`STD-E-FS-02`), `negative/io_failure`
(non-empty directory removal and a mode outside the closed set ->
`STD-E-FS-04`), `negative/closed_handle` (`STD-E-FS-05`),
`negative/kind_mismatch` (file removal mode on a directory -> `STD-E-FS-06`),
`negative/name_into_empty_buffer` (`STD-E-FS-04` without a host call),
`capability/no_capability_absent` (`CAP-ABSENT`),
`capability/scope_escape` (`CAP-SCOPE-ESCAPE`, lexical revocation) and
`capability/attenuated_read_only_write` (`CAP-RIGHT-ABSENT`). WP-29 closure: the
STD-FS-03 read-only attenuated write clause is enforced statically by `requires
read` on the open/next/entry/name operations and `requires write` on
`dir_create`/`dir_remove`; runtime attenuation executes through
`capability_derive` and `negative/attenuated_write_denied` asserts the host
refusal of the write right on the derived read-only handle (`STD-E-FS-03`).
Q7 byte observability is closed: `dir_entry_name_into` returns the
entry name bytes in a caller-supplied Text buffer allocated from the caller's
explicit allocator; the module itself allocates nothing.

Note on `STD-OS-01`, `STD-OS-02` and `STD-OS-03` for `std.os.process`: the
module `std/os/process.themis` supplies the process clauses of the three rows
under a granted audited `process_control` root grant (`entry_grants` class
`process_control`, `audit: true`; all seven `themis_rt_process_*` symbols
bound): `positive/args_env_identity` (harness fixed argv argc 2, arg[1] byte
length 18 and observed bytes `themis-fixture-arg`, `THEMIS_STDLIB_FIXTURE` value
length 13 and observed bytes `fixture-value` via `process_arg_into` and
`process_env_into`, identity selectors 1 to 4), `positive/self_signal_delivery`
(`process_terminate` target 0 signal 15 records a self request and the host
delivers SIGTERM to the calling process; the fixture expects signal 15 / shell
status 143 through `expected.expected_signal: "SIGTERM"` and an empty stdout),
`negative/env_absent` (`STD-E-OS-01`), `negative/arg_out_of_range`
(`STD-E-OS-02`), `negative/env_name_invalid` (empty name, `A=B`, NUL byte ->
`STD-E-OS-03`), `negative/op_unavailable` (selector outside 1..4 and termination
target/signal outside the V1 profile -> `STD-E-OS-04`),
`negative/byte_buffer_too_small` (empty or too-small caller Text buffer for
`process_arg_into`/`process_env_into` -> `STD-E-OS-04` without a partial copy),
`capability/no_capability_absent` (`CAP-ABSENT`),
`capability/grant_without_audit` (`SYN-MISSING-AUDIT-MARKER`) and
`capability/derived_process_control` (`CAP-DERIVED-NON-ATTENUABLE`). WP-29
closure: the Q7 byte observability gap is closed by the `*_into` queries
copying the whole value into a caller Text buffer; the length-query forms
remain. `STD-E-OS-05` (invalid exit status) and the `system_error_unmappable`
clause of `STD-E-OS-06` belong to `std.os.system`; the host
`process_terminate` status 4 maps to `STD-E-OS-06` but is not reachable in the
V1 host runtime.

Note on `STD-OS-01` and `STD-OS-02` for `std.os.system`: the pure-source
module `std/os/system.themis` (no capability, effects none) supplies the V1
profile constant (`platform_profile`), the closed host error mapping
(`system_error_map` 1..6 to `STD-E-OS-01..06`) and exit status validation
(`exit_status_valid` 0..255). `positive/error_map_and_profile` covers the
profile constant, the six mapped codes and in-range exit statuses 0, 127 and
255; `negative/unmappable_error` covers host error values 0, 7 and -1
(`STD-E-OS-06`); `negative/invalid_exit_status` covers exit statuses 256, -1
and 1000 (`STD-E-OS-05`). The module declares no capability, so no capability
fixture applies (section 9.4).

Note on `STD-OS-04`: the row requires both process and OS modules to pass
`load_01` to `load_05`. `std.os.process` supplies its five reloadable cases
(`tests/stdlib/modules/std.os.process/reloadable/load_01/expected.json` to
`load_05/expected.json`) and `std.os.system` supplies its five reloadable cases
(`tests/stdlib/modules/std.os.system/reloadable/load_01/expected.json` to
`load_05/expected.json`); all ten pass and the row is implemented.

Note on `STD-NET-01` to `STD-NET-05` for `std.net.socket`: the hybrid module
`std/net/socket.themis` declares `export version 1 capability net_cap network`
with `grant net_cap at boundary main` (attenuable class, no audit marker;
metadata `entry_grants` class `network`, audit false) and binds the socket
host symbols of ABI 0.4.0 and 0.5.0 (`themis_rt_net_bind`, `_listen`,
`_accept`, `_connect`, `_send`, `_recv`, `_recv_bytes`, `_close`, `_udp_send`,
`_udp_recv`, `_udp_recv_bytes`) and the host-buffer accessors (`themis_rt_buf_len`,
`_buf_copy`, `_buf_release`) through `std/host-bindings.json`; `rt_task_cancel_raw`
is a private intrinsic bound to `themis_rt_task_cancel` for the cancellation
fixture recipe. API: `net_bind` (packed `(bound_port << 32) | handle`),
`net_bound_port`, `net_bound_handle`, `net_listen`, `net_accept`, `net_connect`,
`net_send`, `net_recv` (count-only, kept for compatibility), `net_recv_bytes`
(reads up to the caller Text buffer capacity through a host buffer allocated
from the explicit allocator handle and copies the bytes in place; the received
bytes are observable with `text_byte_at`), `net_close`, `net_udp_send`,
`net_udp_recv` (count-only), `net_udp_recv_bytes`. A received byte count above
the buffer capacity returns `STD-E-NET-10` and leaves the buffer untouched; an
empty buffer capacity is refused before the host call. Grant parameters carry
`requires` rights: `call` for bind/listen/accept/connect, `write` for
send/udp_send, `read` for recv/recv_bytes/udp_recv/udp_recv_bytes (close takes
no right). Fixtures: `positive/tcp_udp_loopback`,
`positive/recv_bytes_loopback`, `positive/timeouts_cancel_check`,
`negative/{connect_refused,bind_in_use,timeout_zero,cancelled_scope,invalid_address,unsupported_param,must_timeout_cancel}`,
`capability/{no_capability_absent,scope_escape,attenuation_widen,read_only_right_refusal}`,
`reloadable/load_01..05`. All pass; row implemented.

Note on `STD-NET-01` to `STD-NET-05` for `std.net.tls`: the hybrid module
`std/net/tls.themis` binds ABI 0.5.0 TLS and transport symbols
(`themis_rt_tls_handshake`, `_tls_accept`, `_tls_loopback`, `themis_rt_net_send`,
`_recv`, `_recv_bytes`, `_close`, `_bind`, `_listen`, `_accept`, `_connect` and
the host-buffer accessors). The host implements a real TLS 1.2 provider with
macOS Security.framework SecureTransport and SecTrust: verification is the
default (`verify_mode` 1) against the supplied PEM trust anchors only (system
roots disabled) with an SSL server-name policy, a rejected chain or a
server-name mismatch is host `-7` -> `STD-E-NET-07`, a malformed anchor blob is
`-9` -> `STD-E-NET-09`, any other handshake failure is `-8` -> `STD-E-NET-08`;
verification is disabled only by the explicit opt-in pair `verify_mode` 2 with
`opt_in` 1. A successful handshake returns the TLS connection handle usable by
`tls_send`, `tls_recv`, `tls_recv_bytes` and `tls_close`. `tls_accept` accepts
one raw connection from a listening handle and completes a server handshake
from a PEM certificate chain and private key; `tls_loopback` is the documented
in-process local loopback TLS peer used by the single-threaded fixtures (it
runs a client and a server handshake over a fresh loopback TCP pair and returns
`(server_handle << 32) | client_handle`; it never fabricates a handshake).
Grant parameters carry `requires` rights (`call` for handshake/accept/loopback,
`write` for send, `read` for recv/recv_bytes). The committed local EC P-256
certificate pair lives under `compiler/crates/host-runtime/tests/certs/`. All
fixtures pass; rows `STD-NET-01..05` implemented.

Note on `STD-NET-01` to `STD-NET-05` for `std.net.dns`: `std/net/dns.themis`
binds `themis_rt_net_resolve` (bounded count, cap 8, compatible) and the ABI
0.5.0 `themis_rt_net_resolve_addr` plus the host-buffer accessors.
`dns_resolve_addr (grant c, name, family, index, timeout_ms, cancel_scope, buf)`
writes the formatted address text of the 0-based resolved element (IPv4 dotted
quad or canonical compressed IPv6) into the caller Text buffer through a host
buffer and returns `ok(formatted byte length)`; the bytes are observable with
`text_byte_at`. A negative index or invalid lexical name is `STD-E-NET-05`, an
index at or above the resolved count or no address is `STD-E-NET-06`, a family
outside {0,1,2} or a target buffer smaller than the formatted address is
`STD-E-NET-10` (no partial copy), and the host timeout/cancel checkpoints map
to `STD-E-NET-03`/`04`. Grant parameters carry `requires call`. Fixtures:
`positive/resolve_localhost`, `positive/address_formatting`,
`positive/must_timeouts_cancel`,
`negative/{unresolved,invalid_name,timeout_zero,cancelled_scope,unsupported_family,must_timeouts_cancel}`,
`capability/{no_capability_absent,scope_escape}`. All pass; rows implemented.

Note on `STD-PRO-01` to `STD-PRO-05` for `std.proto.http`: `std/net/http.themis`
(A module source `std/proto/http.themis`) binds the net symbols including the
ABI 0.5.0 `themis_rt_net_bind`, `_listen`, `_accept`, `_recv_bytes` and the
host-buffer accessors. Pure-source API: `http_parse_request`,
`http_parse_request_line`, `http_header_view`, `http_view_eq`, `http_header_eq`,
`http_content_length`, `http_body_limit_check`, `http_pool_open`,
`http_pool_reuse`, `http_stream_state`, `http_stream_chunk_ok`; network
operations with effect `network`: `http_client_send` (opens or reuses a
connection through a declared pool and sends a parsed head), `http_stream_read`
(incremental body read, count-only), `http_stream_write` (streaming body write
of one chunk bounded by `remaining` and the declared `buf_len`, with
STD-E-PRO-02/03/07 admission failures and timeout/cancel mapping);
`http_serialize_request (method, target, content_length, allocator heap)`
allocates the request head through the explicit allocator and its result is
consumed at runtime by the loopback fixture. The loopback fixture binds a
listener and runs a client exchange over a raw loopback TCP pair with the
request head + streamed body and the response bytes observed through the
host-buffer convention. Grant parameters carry `requires` rights (`call, write`
for `http_client_send`, `read` for `http_stream_read`, `write` for
`http_stream_write`). Fixtures: `positive/{parse_head_limits,pool_reuse,must_stream_pool_limit_timeout_cancel,loopback_exchange}`,
`negative/{malformed_request,body_limit_exceeded,unsupported_method,timeout_zero,cancelled_scope,pool_exhausted,stream_closed,invalid_header_name,must_stream_pool_limit_timeout_cancel}`,
`capability/{no_capability_absent,scope_escape,read_only_right_refusal}`,
`reloadable/load_01..05`. All pass; rows implemented.

Note on `STD-PRO-01` to `STD-PRO-05` for `std.proto.websocket`: source module
`std/proto/websocket.themis` with the pure parsers (`ws_parse_upgrade_request`,
`ws_parse_frame_header`, `ws_frame_bound_ok`, `ws_stream_chunk_ok`,
`ws_close_code_valid`, `ws_close_code_parse`), the client upgrade
`ws_client_upgrade`, and the ABI 0.5.0 closure surface: `ws_sha1_hex` (SHA-1
test vectors), `ws_accept_key` (Sec-WebSocket-Accept = base64(SHA-1(key + RFC
6455 GUID)), RFC example key -> `s3pPLMBiTxaQ9kYGzzhZRbK+xOo=`), `ws_frame_encode`
(FIN=1 masked client frame or unmasked server frame, 7-bit and 16-bit length
forms, payload masking via `int_xor` and `byte_text`), `ws_read_frame` (complete
frame parse with unmasking, payload bound 256 bytes) and the loopback bindings
(`themis_rt_net_bind`/`_listen`/`_accept`/`_recv`/`_recv_bytes`). Fixtures:
`positive/{upgrade_and_header,must_stream_timeout_cancel,accept_and_frame_codec,upgrade_frame_loopback}`
(the last runs a full upgrade + masked client frame + unmasked server frame +
close handshake over a raw loopback TCP pair, so server-to-client frame bytes
are observable), `negative/{malformed_frame,unsupported_opcode,frame_too_large,upgrade_rejected,invalid_header_name,timeout_zero,cancelled_scope,must_stream_timeout_cancel}`,
`capability/{no_capability_absent,scope_escape,read_only_right_refusal}`,
`reloadable/load_01..05`. All pass; rows implemented.

Note on `STD-PRO-01` to `STD-PRO-05` for `std.proto.codec`: `std/proto/codec.themis`
is a pure-source module with no capability and no host binding. Decode surface:
`codec_input_bound`, `codec_size_of`, `codec_decode_u64_le`,
`codec_decode_u32_le`, `codec_decode_u16_le`, `codec_decode_i64_le`,
`codec_decode_u64_be`, `codec_decode_u32_be`, `codec_decode_u16_be`,
`codec_decode_select`, `codec_decode_varint` with the 4096-byte input bound and
STD-E-PRO-08/03 mapping. Encode side (ABI 0.5.0 closure over `byte_text`,
`bytes_from_text`, `bytes_concat`): `codec_encode_select`, `codec_encode_u64_le`,
`codec_encode_u32_le`, `codec_encode_u16_le`, `codec_encode_i64_le`,
`codec_encode_u64_be`, `codec_encode_u32_be`, `codec_encode_u16_be` and
`codec_encode_varint`, each taking `out_limit` and the explicit `allocator heap:
Allocator` in a lexical region; a negative limit or an encoding longer than
`out_limit` is STD-E-PRO-08, an unsupported selector or max_bytes is
STD-E-PRO-03. `text_from_bytes` turns an encoded Bytes value into Text for the
decode round trip. The module is a bounded pure function over caller-supplied
byte slices (section 12.4), so it exposes no blocking stream operation and no
timeout/cancel parameter of its own; the section 12.2 timeout/cancel shape
applies to the protocol stream operations. Fixtures:
`positive/{decode_roundtrip,must_bounds,encode_roundtrip}`,
`negative/{truncated_input,varint_overlong,unsupported_codec,over_limit,must_bounds}`,
`reloadable/load_01..05`. All pass; rows implemented.

Note on `STD-HTT-01` to `STD-HTT-05` for `std.http.router`: pure-source module
(section 13.1 capability column `none`), no host binding, every operation
`effects none`. TIR 0.0.9 closure (WP-28): a handler is a first-class function
value of type `fn (route_request) -> Result <route_response, Text>` with
`record route_request { method, path }` and `record route_response { status,
body }`. API: `router_new`, `route_count`, `route_pattern_validate`,
`route_pattern_view`, `route_register (table, method, pattern, h)` storing the
handler value in the route slot, and `route_dispatch (table, method, path)`
which selects the best route (exact-kind over parameterized-kind, earliest
registered within one kind), builds `{ method, path }` and calls the matched
handler directly through the TIR 0.0.9 `fn_ref`/`call_indirect` indirect-call
lowering, returning the handler's `Result` unchanged (an application handler
reads `req.method`/`req.path` and its own error value is propagated). No route
matching the path returns STD-E-HTT-01 and a matched path with no admitted
method returns STD-E-HTT-02, in both cases without calling a handler. No
handler tag range exists any more; the sentinel `no_handle` fills empty slots
and is never called. The declared pattern form is an exact path or a
single-parameterized `{name}` path-segment pattern with a 256-byte pattern/path
bound and an 8-route table cap; the pattern record still carries the parameter
byte span (`start`, `finish`, `param_index`), the handler receives the whole
path Text (no path-parameter slice extractor). Fixtures:
`positive/{route_match,must_disposal}`,
`negative/{route_not_found,method_not_allowed,invalid_pattern,duplicate_route,must_disposal}`,
`reloadable/load_01..05` (the LOAD-05 TIR pair was regenerated at TIR 0.0.9 for
the function-value API: export-change `route_pattern_view` ->
`route_pattern_view_v2` rejected with TIR-CHANGE-CLASS-01, body-only control
allowed). All pass; rows implemented.

Note on `STD-HTT-01` to `STD-HTT-05` for `std.http.middleware`: pure-source
module (capability column `none`), no host binding, every operation
`effects none`. TIR 0.0.9 closure (WP-28): `middleware_run (c, req, handle)`
takes the application terminal handler as a first-class function value
`fn (mw_request) -> Result <mw_response, Text>`. API: `middleware_new`,
`middleware_count`, `middleware_tag_valid`, `middleware_register`,
`middleware_chain_valid`, `middleware_first_reject` and `middleware_run`: slots
m0..m(count-1) run in declared registration order over the closed tag set 1..4
when the chain is well formed; the first slot whose declared condition rejects
returns STD-E-HTT-05 before the handler is called (so a failing handler never
runs on a rejected request); when every slot passes the handler is called
directly with the request value through TIR 0.0.9 `fn_ref`/`call_indirect`,
`ok(response)` is returned unchanged and a handler `err` maps to STD-E-HTT-06;
a malformed chain (count outside 0..8 or invalid used slot tag) returns
STD-E-HTT-05 without calling the handler. Custom-hook tag 4 is a closed-table
ordering marker that always passes; the application callback is the terminal
handler value and the chain is pass-through only. Fixtures:
`positive/{chain_order,must_disposal}`,
`negative/{short_circuit,handler_failed,must_disposal}`,
`reloadable/load_01..05` (LOAD-05 TIR pair regenerated at TIR 0.0.9: export
change `middleware_count` -> `middleware_count_v2` rejected, body-only control
allowed). All pass; rows implemented.

Note on `STD-HTT-01` to `STD-HTT-05` for `std.http.server`: source + host-binding
module (section 13.1 capability `network`; effects `network`, `task_control`,
`cancel` and `clock`). Binds the net symbols including the ABI 0.6.0
direct-into `themis_rt_net_recv_into` plus the ABI 0.5.0
`themis_rt_net_recv_bytes` fallback and host-buffer accessors, the monotonic clock,
`themis_rt_task_checkpoint` and the task scope symbols `themis_rt_task_spawn`
(function value child body `fn (Int) -> Int`), `themis_rt_task_join` and
`themis_rt_task_set_deadline`. API: `server_new`, `server_phase`, `server_start`,
`server_readiness`, `server_stop`, `server_drain`, `server_await`,
`server_graceful`, the pure `server_parse_head`, `server_route_request`,
`server_response_len`, `server_dispatch_head`, the closed static-table
`server_serve_one` (kept for compatibility), the explicit-allocator
`server_serialize_response (status, body, allocator heap)` and the closure
serve path `server_serve_drain (grant c, s, listener, handler_timeout_ms,
cancel_scope, drain_ms, allocator heap)`. `server_serve_drain` receives up to
1284 head bytes through the ABI 0.6.0 direct-into API into a heap head Text
buffer, parses the
received wire head, routes GET `/` (handler tag 1, dynamic body `welcome`) and
POST `/echo` (tag 2, dynamic body `echo:<target>`), serializes the response with
`server_serialize_response`, sets the scope deadline (earlier of the handler
timeout and the drain budget), spawns the handler body as a real child task on
a pool worker or helping joiner, requests shutdown while the child is in flight
and joins it (the
drain): child status 0 completes within the budget, 1 maps to `STD-E-NET-04`,
2 maps to `STD-E-HTT-10` when the handler timeout expired first and
`STD-E-HTT-08` when the drain budget expired first. Grant parameters carry
`requires read, write, call`. Fixtures:
`positive/{serve_lifecycle,dispatch_head,must_graceful_timeout_cancel,drain_dynamic_body}`
(the last proves a genuine concurrent in-flight drain and both deadline
outcomes with the handler on a pool worker or helping joiner),
`negative/{lifecycle_invalid,shutdown_timeout,shutdown_in_progress,handler_timeout,route_not_found,method_not_allowed,malformed_head,must_graceful_timeout_cancel,cancelled_scope}`,
`capability/{no_capability_absent,scope_escape,read_only_right_refusal}`,
`reloadable/load_01..05`. All pass; rows `STD-HTT-02..05` implemented and the
server clauses of `STD-HTT-01` pass, with the shared router/middleware handler
representation gap recorded on those two module rows.

Note on `STD-AGT-01` to `STD-AGT-06` for `std.agent.tool`: `std/agent/tool.themis` is a source + host-binding module. It exports `capability policy_cap filesystem` with `grant policy_cap at boundary main` (metadata `entry_grants` record class `filesystem`, boundary `main`, audit false) as the V1 capability carrier for the boundary-grant dispatch, and binds through `std/host-bindings.json` (`module_id std.agent.tool`) `themis_rt_capability_check` (`rt_capability_check_raw`, exported because a grant parameter is admitted only on an entry function), `themis_rt_capability_class` (`rt_capability_class_raw`, exported; closed class tag 1 filesystem, 2 network, 3 process_control, 4 ffi, 5 device, 0 generic default, -1 not live), `themis_rt_task_checkpoint` (`rt_task_checkpoint_raw`, private), `themis_rt_task_cancel` (`rt_task_cancel_raw`, private), `themis_rt_task_set_deadline` (`rt_task_deadline_raw`, private, ABI 0.5.0) and `themis_rt_clock_monotonic` (`rt_clock_monotonic_raw`, private). The modules hold no filesystem host symbol and perform no host access; `capability_grant` is exempt from the class-effect rule per lead ruling. API and records: `tool_policy { class_tag, rights_mask, audit }`, `tool_decl { name, param_kind, min_value, max_value, max_text_len, result_kind, handler_tag, handler_effects, policy }`, `tool_table { count, t0..t7 }` (cap 8), `tool_input { kind, present, ival, tval, encoded_size }` for the built-in tag dispatch, `tool_args { kind, present, ival, tval, list_len, l0..l3, encoded_size }` for function-value handlers, `tool_result { handler_tag, result_kind, ival, tval }` and `tool_receipt { decision, cap }`; exports `tool_new`, `tool_count`, `tool_decl_at`, `tool_register`, `tool_find`, `tool_invoke`, `tool_invoke_handler`, `tool_invoke_value` and `tool_invoke_handler_value`. WP-29 closures: capability class identity is observed through `themis_rt_capability_class` and a policy class different from the observed capability class is refused closed with STD-E-AGT-08 (`negative/class_mismatch_denied`); runtime attenuation executes through `attenuate` -> TIR `capability_derive` -> `_themis_rt_capability_derive` (narrowed rights mask) and TIR `capability_revoke` -> `_themis_rt_capability_revoke`; the value-taking dispatch APIs evaluate an explicitly supplied (possibly derived) capability value and return the receipt carrying the decision and the capability value, so a read-only attenuation whose rights do not cover the tool policy is refused closed with STD-E-AGT-08 without invoking the handler (`negative/attenuated_rights_denied`, allowed path `positive/attenuated_rights_allowed`); handler function values are invoked through an indirect call by `tool_invoke_handler` / `tool_invoke_handler_value` (the closed built-in tags 1..3 remain for tag-only dispatch); typed input covers scalar kinds 1 Int, 2 Bool, 3 Text, bounded two-field record kind 4 (Int + Text) and bounded list kind 5 (0..4 Int elements); elapsed invocation timeout uses the monotonic clock and the scope deadline (`negative/handler_elapsed_timeout`); grant parameters of the capability primitives and dispatch APIs declare `requires read`, so a write-only attenuated binding is rejected with CAP-RIGHT-ABSENT (`capability/attenuated_without_read_refused`). `tool_invoke`, `tool_invoke_handler`, `tool_invoke_value` and `tool_invoke_handler_value` declare effects `task_control, cancel, clock`; all other exports declare `effects none`. Fixtures: 29 in `tests/stdlib/modules/std.agent.tool/` (4 positive, 15 negative, 4 capability, 1 refusal, 5 reloadable); refusal evidence is `negative/policy_denied` (STD-E-AGT-08, 1308, handler not invoked), `negative/class_mismatch_denied`, `negative/attenuated_rights_denied` plus `refusal/tool_call_capability_absent` (themis-check CAP-ABSENT). Lexical capability revocation (conservative and sound): the compiler emits `capability_revoke` at lexical scope exit ONLY for non-composite handles derived by `attenuate`/`capability_derive` in straight-line code of a function/region/task/scope, not returned or forwarded and not placed in a composite. A returned capability handle (directly or through `let`/`move` aliases) transfers to the caller and is not revoked; a capability-typed call result is NOT auto-revoked (it may alias a provisioned root grant or an outer-owned handle) and stays live for program lifetime unless a new derived handle is created from it; handles derived inside `if`/`match` branches are opaque and not auto-revoked (they do not dominate the join); handles embedded in or extracted through composites are outside ownership tracking and never auto-revoked; root grants are never auto-revoked. The composite-handle fixtures live in `std.agent.policy`; automatic revoke runtime evidence is in the tir-lower tests, the LLVM build test (mid-scope revoke) and the host-runtime tests. No stdlib fixture observes a dead handle because a source-observable escape is composite-carried or a capability-typed call result and is kept live. Remaining recorded limit: the boundary grant `policy_cap` is the V1 capability carrier for the grant-parameter dispatch (the value-taking APIs cover explicitly supplied/attenuated capability values, and a receipt carries the supplied capability value; a distinct runtime capability value representation remains a §14.2 reopening). `std.agent.policy` clauses are implemented by the policy module note that follows.

Note on `STD-AGT-01` to `STD-AGT-06` for `std.agent.policy`: `std/agent/policy.themis` is a pure-evaluation source + host-binding module (section 14.4: no host effect). It exports `capability policy_cap filesystem` with `grant policy_cap at boundary main` (metadata `entry_grants` record class `filesystem`, boundary `main`, audit false) as the V1 capability carrier for `policy_check`/`policy_check_tool`, and binds through `std/host-bindings.json` (`module_id std.agent.policy`) `themis_rt_capability_check` (`rt_capability_check_raw`, exported because a grant parameter is admitted only on an entry function) and `themis_rt_capability_class` (`rt_capability_class_raw`, exported; closed class tags 1 filesystem, 2 network, 3 process_control, 4 ffi, 5 device, 0 generic default, -1 not live). API and records: `agent_policy { class_tag, rights_mask, audit }`, `policy_entry { tool_tag, policy }`, `policy_table { count, e0..e7 }` (cap 8, tool tags 1..16) and `policy_receipt { decision, cap }`; exports `policy_new`, `policy_count`, `policy_default_rights` (closed map 0->3, 1->3, 2->7, 3->15, 4->15, 5->15 else 0), `policy_audit_required` (true for classes 3/4/5 only), `policy_validate`, `policy_register`, `policy_lookup`, `policy_check`, `policy_check_value` and `policy_check_tool`. WP-29 closures: the grant parameters of the capability primitives and checks declare `requires read`, so a write-only attenuated binding is rejected with CAP-RIGHT-ABSENT (`capability/attenuated_without_read_refused`); `policy_check` observes the capability class tag through `themis_rt_capability_class` and refuses a missing/mismatched class closed with STD-E-AGT-08 (`negative/class_mismatch_denied`: network, process_control, generic default, ffi and device policies denied on the filesystem capability tag 1; class 1 policies admitted); `policy_check_value` evaluates an explicitly supplied (possibly `attenuate`-derived) capability value and returns a receipt, so a read-only attenuation whose rights do not cover the policy is refused closed with STD-E-AGT-08 (`negative/attenuated_rights_denied`) and a read-only policy is admitted (`positive/attenuated_rights_allowed`); TIR `capability_derive` -> `_themis_rt_capability_derive` and `capability_revoke` -> `_themis_rt_capability_revoke` are implemented. Fixtures: 16 in `tests/stdlib/modules/std.agent.policy/` (5 positive, 4 negative, 1 capability, 1 refusal, 5 reloadable). Lexical capability revocation closes on the compiler and runtime sides with a conservative and sound policy: the compiler emits `capability_revoke` at lexical scope exit ONLY for non-composite handles derived by `attenuate`/`capability_derive` in straight-line code of a function/region/task/`scope` statement, not returned or forwarded and not placed in a composite. A returned capability handle (direct return or `let`/`move` aliases) transfers to the caller and is not revoked; a capability-typed call result is NOT auto-revoked (it may alias a provisioned root grant or an outer-owned handle) and stays live for program lifetime unless a new derived handle is created from it; handles derived inside `if`/`match` branches are opaque and not auto-revoked (they do not dominate the join); handles embedded in or extracted through composites (record, Option, tuple or call result) are outside ownership tracking and are never auto-revoked; root grants are never auto-revoked. `positive/returned_derived_capability` proves direct return transfer; `positive/returned_receipt_capability_live` proves a receipt returned from a helper keeps `r.cap` live; `positive/returned_capability_after_scope_assignment` proves a scope body that reassigns an outer receipt with a derived-capability receipt has no use-after-revoke. No stdlib fixture observes a dead handle: a source-observable escape is composite-carried or a capability-typed call result and is kept live; automatic revoke runtime evidence is in the tir-lower tests, the LLVM build test (mid-scope revoke) and the host-runtime tests. Remaining recorded limits: boundary grant `policy_cap` is the V1 capability carrier for the grant-parameter checks (a distinct runtime capability value representation remains a §14.2 reopening); the non-attenuable policy-without-audit-marker clause is a result code STD-E-AGT-09 asserted by negative `invalid_policy_declaration` (the compile diagnostic SYN-MISSING-AUDIT-MARKER is asserted in `std.agent.tool` capability fixtures). The module declares no host effect; the boundary `capability_grant` is exempt from the class-effect rule per lead ruling.

## Module map

Every module requires `positive`, `negative` and `reloadable`. A module that
declares a capability requirement also requires a `capability` fixture; a module
named by a capability refusal conformance row also requires a `refusal` fixture.

| Module ID | Cluster | Capabilities required | Required fixture kinds | Status |
|---|---|---|---|---|
| `std.core.types` | Core and collections | none | positive, negative, reloadable | implemented |
| `std.core.collections` | Core and collections | none | positive, negative, reloadable | implemented |
| `std.mem.allocator` | Memory and allocators | none | positive, negative, reloadable | implemented |
| `std.mem.region` | Memory and allocators | none | positive, negative, reloadable | implemented |
| `std.sync.atomic` | Sync and task | none | positive, negative, reloadable | implemented |
| `std.sync.task` | Sync and task | none | positive, negative, reloadable | implemented |
| `std.time.clock` | Time | none | positive, negative, reloadable | implemented |
| `std.log.trace` | Logging and tracing | none | positive, negative, reloadable | implemented |
| `std.test.introspect` | Test and introspection | none | positive, negative, reloadable | implemented |
| `std.fs.path` | Filesystem | none | positive, negative, reloadable | implemented |
| `std.fs.file` | Filesystem | `filesystem` capability (class `filesystem`; `read` and `write` rights) | positive, negative, reloadable, capability | implemented |
| `std.fs.dir` | Filesystem | `filesystem` capability (class `filesystem`; `read` and `write` rights) | positive, negative, reloadable, capability | implemented |
| `std.os.process` | Process and OS | `process_control` root grant (class `process_control`, non-attenuable, with audit marker) | positive, negative, reloadable, capability | implemented |
| `std.os.system` | Process and OS | none | positive, negative, reloadable | implemented |
| `std.crypto.digest` | Crypto | none | positive, negative, reloadable | implemented |
| `std.crypto.random` | Crypto | none in V1 (explicit entropy source parameter; effect `random`) | positive, negative, reloadable, refusal | implemented |
| `std.net.socket` | Network transport | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (ABI 0.6.0 direct-into receive API `net_recv_bytes`/`net_udp_recv_bytes` into caller-owned Text buffers, with the ABI 0.5.0 host-buffer producers/accessors remaining as the compatibility and length-query fallback, `requires`-annotated grant parameters; count-only `net_recv`/`net_udp_recv` kept for compatibility) |
| `std.net.tls` | Network transport | `network` capability (class `network`; `call`, `read` and `write` rights); effect `random` with an explicit entropy source | positive, negative, reloadable, capability | implemented (real TLS 1.2 provider through macOS SecureTransport/SecTrust, verification by default against explicit trust anchors only, explicit opt-in disable as the only disable path, STD-E-NET-07/08/09 mapping, TLS connection handle usable by `tls_send`/`tls_recv`/`tls_recv_bytes`/`tls_close`, in-process server peer `tls_accept` and local loopback peer `tls_loopback` for single-threaded fixtures) |
| `std.net.dns` | Network transport | `network` capability (class `network`; `call` and `read` rights) | positive, negative, reloadable, capability | implemented (bounded count API plus `dns_resolve_addr` formatted address text through host buffer handles; `requires call` on the grant parameters) |
| `std.proto.http` | Network protocols | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (request parsing/limits/pool checks, explicit-allocator `http_serialize_request`, loopback client exchange through a bound listener, streaming body write `http_stream_write` and incremental body read, response bytes observed through the host-buffer convention; `requires`-annotated grant parameters) |
| `std.proto.websocket` | Network protocols | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (upgrade/frame parsing, SHA-1 + base64 Sec-WebSocket-Accept derivation, masked client frame and unmasked server frame encode/decode with 7-bit and 16-bit lengths, close handshake, loopback upgrade + frame exchange over a raw TCP pair with server-to-client wire bytes observed) |
| `std.proto.codec` | Network protocols | none | positive, negative, reloadable | implemented (bounded pure codec over caller-supplied byte slices; decode side and encode side for u64/u32/u16 little/big-endian worlds and unsigned LEB128 varints over the Bytes primitives with the explicit allocator and declared out_limit; encode/decode round trips; no host effect and no stream operation by design) |
| `std.http.router` | HTTP framework | none | positive, negative, reloadable | implemented (a handler is a first-class function value `fn (route_request) -> Result <route_response, Text>` stored in the route slot; `route_register` takes the handler value and `route_dispatch` calls the matched handler directly with `{ method, path }` through TIR 0.0.9 `fn_ref`/`call_indirect` and returns its Result unchanged; exact-kind beats parameterized-kind and earliest registered wins within one kind; the declared pattern form is an exact path or a single-parameterized {name} path-segment pattern with a 256-byte pattern/path bound and an 8-route table cap; the parameter span is not extracted into a Text value — the handler receives the whole path) |
| `std.http.middleware` | HTTP framework | none | positive, negative, reloadable | implemented (the chain runs slots m0..m(count-1) in declared registration order over the closed tag set 1..4 with an 8-slot cap; `middleware_run` takes the application handler function value `fn (mw_request) -> Result <mw_response, Text>`, calls it directly with the request through TIR 0.0.9 `fn_ref`/`call_indirect` only after the last slot passes, returns `ok(response)` unchanged and maps a handler `err` to STD-E-HTT-06; a short-circuiting slot returns STD-E-HTT-05, a forged chain is rejected before the handler runs; custom-hook tag 4 is a closed-table ordering marker; pass-through only, conditions are module design choices) |
| `std.http.server` | HTTP framework | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (single-request lifecycle with wire head received through the ABI 0.6.0 direct-into receive API and parsed from the received bytes, dynamic response bodies with the explicit allocator, genuine concurrent in-flight handler drained through the structured task scope with a child on a pool worker or helping joiner and scope deadline (STD-E-HTT-08 drain expiry, STD-E-HTT-10 handler timeout, STD-E-NET-04 cancellation), `requires read, write, call` on the serve grant parameters) |
| `std.agent.tool` | Agent SDK | none of its own; each tool declares its own capability policy evaluated at dispatch (sections 14.2, 14.4) | positive, negative, reloadable, capability, refusal | implemented (capability class identity is observed through `_themis_rt_capability_class` and a mismatched/missing policy class is refused closed with STD-E-AGT-08; runtime attenuation executes through `capability_derive` and the value-taking dispatch `tool_invoke_value`/`tool_invoke_handler_value`; the boundary grant `policy_cap` remains the V1 capability carrier for the existing grant-parameter dispatch; function handlers via `tool_invoke_handler` indirect calls; scalar + bounded record/list typed inputs; elapsed timeout via clock + scope deadline; dispatch effects `task_control, cancel, clock`) |
| `std.agent.policy` | Agent SDK | none | positive, negative, reloadable, capability, refusal | implemented (capability class identity is observed through `_themis_rt_capability_class` and a mismatched/missing policy class is refused closed with STD-E-AGT-08; runtime attenuation executes through `capability_derive` and the value-taking `policy_check_value`; the boundary grant `policy_cap` remains the V1 capability carrier for `policy_check`/`policy_check_tool`; pure evaluation declares no host effect and the boundary capability_grant is exempt from the class-effect rule per lead ruling; has its own capability and refusal fixtures) |

## ABI 0.6.0 zero-copy direct-into reads

The 0.6.0 direct-into read family replaces the host-buffer plus
`_themis_rt_buf_copy` path for large file, socket, TLS, DNS and HTTP-server
head reads. `std.fs.file/file_read_into` binds a text-buffer form of
`_themis_rt_fs_read`; `std.fs.dir/dir_entry_name_into`,
`std.net.socket/net_recv_bytes`, `net_udp_recv_bytes`,
`std.net.tls/tls_recv_bytes`, `std.net.dns/dns_resolve_addr` and the
`std.http.server` head receive use `_themis_rt_fs_dir_name_into`,
`_themis_rt_net_recv_into`, `_themis_rt_net_udp_recv_into` and
`_themis_rt_net_resolve_addr_into`. The host borrows the caller-owned `Text`
buffer for the call only, allocates no host buffer, keeps no pointer and
writes `[0, n)` (closed capacity 1..1048576 for network/file; any positive
capacity for DNS/directory names, with no partial write on a too-small
buffer). The ABI 0.5.0 host-buffer producers and
`_themis_rt_buf_len`/`_themis_rt_buf_copy`/`_themis_rt_buf_release` remain the
compatibility/length-query fallback. Host status `-11` (`HOST-E-RESOURCE`)
maps to `STD-E-MEM-01` in the read error mappings; direct-into reads allocate
nothing on the direct path. `std.proto.http` and `std.proto.websocket` carry
the `rt_net_recv_into_raw` binding for their loopback fixture drivers; their
module operations remain the count-only `http_stream_read` and the
caller-supplied frame `Text` APIs. New fixtures:
`std.fs.file/positive/large_zero_copy_read`,
`std.net.socket/positive/large_zero_copy_recv`,
`std.net.tls/positive/large_zero_copy_recv` and
`std.net.dns/negative/resolve_addr_buffer_too_small`; the existing
`file_lifecycle`, `dir_lifecycle`, `recv_bytes_loopback`,
`verify_by_default_handshake`, `address_formatting`,
`std.proto.{http,websocket}/positive/*` and
`std.http.server/positive/drain_dynamic_body` fixtures also exercise the
direct path. The zero-copy proof is `tests/zero-copy/run_zero_copy_suite.py`
(host-runtime counters and `THEMIS_RT_STATS=1` stderr line: zero host-buffer
allocations and zero `buf_copy` calls/bytes with nonzero direct reads); the
eight modified modules' `reloadable/load_01/expected.json` export lists were
regenerated for the new exported raw intrinsics.
