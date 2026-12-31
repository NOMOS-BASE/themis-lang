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
| `STD-SYN-02` | Sync and task | `std.sync.atomic`, `std.sync.task` | positive | implemented | `tests/stdlib/modules/std.sync.task/positive/scope_lifecycle/driver.themis` |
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
| `STD-FS-01` | Filesystem | `std.fs.path`, `std.fs.file`, `std.fs.dir` | positive | implemented | `tests/stdlib/modules/std.fs.path/positive/path_validate_join/driver.themis`, `tests/stdlib/modules/std.fs.file/positive/file_lifecycle/driver.themis`, `tests/stdlib/modules/std.fs.dir/positive/dir_lifecycle/driver.themis` |
| `STD-FS-02` | Filesystem | `std.fs.path`, `std.fs.file`, `std.fs.dir` | negative | implemented | `tests/stdlib/modules/std.fs.path/negative/invalid_path/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/invalid_path/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/absent_path/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/closed_handle/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/kind_mismatch/driver.themis`, `tests/stdlib/modules/std.fs.file/negative/io_failure/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/invalid_path/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/absent_dir/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/kind_mismatch/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/closed_handle/driver.themis`, `tests/stdlib/modules/std.fs.dir/negative/io_failure/driver.themis` |
| `STD-FS-03` | Filesystem | `std.fs.path`, `std.fs.file`, `std.fs.dir` | capability | implemented | `tests/stdlib/modules/std.fs.file/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.fs.file/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.fs.dir/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.fs.dir/capability/scope_escape/driver.themis` |
| `STD-FS-04` | Filesystem | `std.fs.path`, `std.fs.file`, `std.fs.dir` | reloadable | implemented | `tests/stdlib/modules/std.fs.path/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.fs.path/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.fs.path/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.fs.path/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.fs.path/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.fs.file/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.fs.dir/reloadable/load_05/expected.json` |
| `STD-OS-01` | Process and OS | `std.os.process`, `std.os.system` | positive | implemented | `tests/stdlib/modules/std.os.process/positive/args_env_identity/driver.themis`, `tests/stdlib/modules/std.os.system/positive/error_map_and_profile/driver.themis` |
| `STD-OS-02` | Process and OS | `std.os.process`, `std.os.system` | negative | implemented | `tests/stdlib/modules/std.os.process/negative/env_absent/driver.themis`, `tests/stdlib/modules/std.os.process/negative/arg_out_of_range/driver.themis`, `tests/stdlib/modules/std.os.process/negative/env_name_invalid/driver.themis`, `tests/stdlib/modules/std.os.process/negative/op_unavailable/driver.themis`, `tests/stdlib/modules/std.os.system/negative/unmappable_error/driver.themis`, `tests/stdlib/modules/std.os.system/negative/invalid_exit_status/driver.themis` |
| `STD-OS-03` | Process and OS | `std.os.process`, `std.os.system` | capability | implemented | `tests/stdlib/modules/std.os.process/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.os.process/capability/grant_without_audit/source.themis`, `tests/stdlib/modules/std.os.process/capability/derived_process_control/source.themis` |
| `STD-OS-04` | Process and OS | `std.os.process`, `std.os.system` | reloadable | implemented | `tests/stdlib/modules/std.os.process/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.os.process/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.os.process/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.os.process/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.os.process/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.os.system/reloadable/load_05/expected.json` |
| `STD-CRY-01` | Crypto | `std.crypto.digest`, `std.crypto.random` | positive | implemented | `tests/stdlib/modules/std.crypto.digest/positive/digest_vectors/driver.themis`, `tests/stdlib/modules/std.crypto.random/positive/entropy_fill/driver.themis` |
| `STD-CRY-02` | Crypto | `std.crypto.digest`, `std.crypto.random` | negative | implemented | `tests/stdlib/modules/std.crypto.digest/negative/unsupported_selector/driver.themis`, `tests/stdlib/modules/std.crypto.digest/negative/invalid_key/driver.themis`, `tests/stdlib/modules/std.crypto.digest/negative/invalid_length/driver.themis`, `tests/stdlib/modules/std.crypto.digest/negative/tag_mismatch/driver.themis`, `tests/stdlib/modules/std.crypto.random/negative/entropy_unavailable/driver.themis`, `tests/stdlib/modules/std.crypto.random/negative/invalid_length/driver.themis`, `tests/stdlib/modules/std.crypto.random/capability/effect_random_missing/driver.themis` |
| `STD-CRY-03` | Crypto | `std.crypto.digest`, `std.crypto.random` | reloadable | implemented | `tests/stdlib/modules/std.crypto.digest/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.crypto.digest/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.crypto.digest/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.crypto.digest/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.crypto.digest/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.crypto.random/reloadable/load_05/expected.json` |
| `STD-NET-01` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | positive | partial (socket, tls policy-surface and dns cardinality clauses implemented; recorded gap: TLS handshake positive clause, dns address formatting cardinality-only gap) | `tests/stdlib/modules/std.net.socket/positive/tcp_udp_loopback/driver.themis`, `tests/stdlib/modules/std.net.tls/positive/policy_surface/driver.themis`, `tests/stdlib/modules/std.net.dns/positive/resolve_localhost/driver.themis` |
| `STD-NET-02` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | negative | partial (socket clauses STD-E-NET-01..05 and -10, tls clauses STD-E-NET-08/09/10/05/03/04 and dns clauses STD-E-NET-06/05/03/04/10 implemented; recorded gap: STD-E-NET-07 untrusted-chain TLS clause) | `tests/stdlib/modules/std.net.socket/negative/connect_refused/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/bind_in_use/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/invalid_address/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/unsupported_param/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/handshake_failed/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/anchors_missing/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/unsupported_param/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/invalid_server_name/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.net.tls/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/unresolved/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/invalid_name/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/unsupported_family/driver.themis` |
| `STD-NET-03` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | capability | partial (socket, tls and dns clauses implemented; recorded gap: read-only attenuated right refusal Q6) | `tests/stdlib/modules/std.net.socket/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.net.socket/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.net.socket/capability/attenuation_widen/source.themis`, `tests/stdlib/modules/std.net.tls/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.net.tls/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.net.tls/capability/missing_anchor_param/driver.themis`, `tests/stdlib/modules/std.net.tls/capability/effect_random_missing/driver.themis`, `tests/stdlib/modules/std.net.dns/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.net.dns/capability/scope_escape/driver.themis` |
| `STD-NET-04` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | positive, negative | partial (socket timeout/cancel clauses, tls verify-by-default parameter shape and effect-random rejection and dns timeout/cancel clauses implemented; recorded gap: certificate verification by default against a real untrusted chain TLS clause) | `tests/stdlib/modules/std.net.socket/positive/timeouts_cancel_check/driver.themis`, `tests/stdlib/modules/std.net.socket/negative/must_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.net.tls/positive/verify_default_policy/driver.themis`, `tests/stdlib/modules/std.net.dns/positive/must_timeouts_cancel/driver.themis`, `tests/stdlib/modules/std.net.dns/negative/must_timeouts_cancel/driver.themis` |
| `STD-NET-05` | Network transport | `std.net.socket`, `std.net.tls`, `std.net.dns` | reloadable | partial (std.net.socket, std.net.tls and std.net.dns LOAD-01..05 implemented; remaining WP-24 modules pending) | `tests/stdlib/modules/std.net.socket/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.net.socket/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.net.socket/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.net.socket/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.net.socket/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.net.tls/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.net.dns/reloadable/load_05/expected.json` |
| `STD-PRO-01` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | positive | partial (std.proto.http parse/limit/pool clauses implemented by parse_head_limits, pool_reuse and must_stream_pool_limit_timeout_cancel; std.proto.websocket upgrade-and-frame-header clauses implemented by upgrade_and_header and must_stream_timeout_cancel; std.proto.codec decode clauses implemented by decode_roundtrip and must_bounds; recorded gaps: http serializer runtime region-return, loopback client exchange without a bound listener symbol, request/response exchange over the network, Sec-WebSocket-Accept SHA-1/base64 derivation, WebSocket payload masking/frame encode, server->client frame byte observability, codec encode and encode/decode round trip blocked by no byte-to-Text constructor and no Bytes literal) | `tests/stdlib/modules/std.proto.http/positive/parse_head_limits/driver.themis`, `tests/stdlib/modules/std.proto.http/positive/pool_reuse/driver.themis`, `tests/stdlib/modules/std.proto.http/positive/must_stream_pool_limit_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/upgrade_and_header/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/must_stream_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/decode_roundtrip/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/must_bounds/driver.themis` |
| `STD-PRO-02` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | negative | partial (std.proto.http clauses STD-E-PRO-01..07 and -10, std.proto.websocket clauses STD-E-PRO-01, -03, -04, -05, -09 and -10 and std.proto.codec clauses STD-E-PRO-08 and STD-E-PRO-03 implemented by truncated_input, varint_overlong, unsupported_codec, over_limit and must_bounds; recorded gaps: codec encode-side input failures (no encode operation exists), WebSocket payload mask/encode and accept-key derivation) | `tests/stdlib/modules/std.proto.http/negative/malformed_request/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/body_limit_exceeded/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/unsupported_method/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/pool_exhausted/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/stream_closed/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/invalid_header_name/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/must_stream_pool_limit_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/malformed_frame/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/unsupported_opcode/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/frame_too_large/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/upgrade_rejected/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/invalid_header_name/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/must_stream_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/truncated_input/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/varint_overlong/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/unsupported_codec/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/over_limit/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/must_bounds/driver.themis` |
| `STD-PRO-03` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | capability | partial (std.proto.http and std.proto.websocket CAP-ABSENT and CAP-SCOPE-ESCAPE implemented; std.proto.codec requires no capability value: covered by the positive fixtures decode_roundtrip and must_bounds calling codec operations with no capability argument, design 6.6 records no capability fixture for this module; recorded gap: read-only attenuated right refusal Q6) | `tests/stdlib/modules/std.proto.http/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.proto.http/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.proto.websocket/capability/no_capability_absent/driver.themis`, `tests/stdlib/modules/std.proto.websocket/capability/scope_escape/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/decode_roundtrip/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/must_bounds/driver.themis` |
| `STD-PRO-04` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | positive, negative | partial (std.proto.http streaming chunk bound, pool reuse and maximum, body limit, timeout and cancellation rows, std.proto.websocket frame bound, streaming chunk bound, timeout and cancellation rows and std.proto.codec bounded decode surface (input bound 4096, offset, selector and varint max_bytes bounds) implemented by must_bounds positive/negative; recorded gaps: http streaming body write and network loopback read, WebSocket payload streaming and mask/encode, codec encode out_limit and stream codec timeout/cancel parameter shape) | `tests/stdlib/modules/std.proto.http/positive/must_stream_pool_limit_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/body_limit_exceeded/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/pool_exhausted/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/timeout_zero/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/cancelled_scope/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/stream_closed/driver.themis`, `tests/stdlib/modules/std.proto.http/negative/must_stream_pool_limit_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.websocket/positive/must_stream_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.websocket/negative/must_stream_timeout_cancel/driver.themis`, `tests/stdlib/modules/std.proto.codec/positive/must_bounds/driver.themis`, `tests/stdlib/modules/std.proto.codec/negative/must_bounds/driver.themis` |
| `STD-PRO-05` | Network protocols | `std.proto.http`, `std.proto.websocket`, `std.proto.codec` | reloadable | partial (std.proto.http, std.proto.websocket and std.proto.codec LOAD-01..05 implemented; remaining WP-24 modules std.http.* and std.agent.* pending) | `tests/stdlib/modules/std.proto.http/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.proto.http/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.proto.http/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.proto.http/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.proto.http/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.proto.websocket/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.proto.codec/reloadable/load_05/expected.json` |
| `STD-HTT-01` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | positive | partial (std.http.router routing clauses implemented by positive route_match and must_disposal: closed route table registration of up to 8 routes, dispatch by method and path over exact and single-parameterized {name} path-segment patterns, closed handler tag returned; std.http.middleware chain clauses implemented by positive chain_order and must_disposal: chain runs in declared registration order over slots m0..m(count-1), returns the caller-supplied handler result value unchanged, empty chain passes, tag set closed 1..4, chain cap 8 slots, forged chains rejected; recorded gaps: the matched handler is dispatched by the caller from the returned handler tag and the terminal handler result is a caller-supplied Result value rather than a direct handler call because grammar v1 / TIR 0.0.8 has no indirect-call lowering (design 5.5/5.6, Q5 ruling), server lifecycle clauses pending std.http.server) | `tests/stdlib/modules/std.http.router/positive/route_match/driver.themis`, `tests/stdlib/modules/std.http.router/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/chain_order/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/must_disposal/driver.themis` |
| `STD-HTT-02` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | negative | partial (std.http.router clauses STD-E-HTT-01 route_not_found, STD-E-HTT-02 method_not_allowed, STD-E-HTT-03 invalid_pattern and STD-E-HTT-04 duplicate_route implemented by route_not_found, method_not_allowed, invalid_pattern, duplicate_route and must_disposal; std.http.middleware clauses STD-E-HTT-05 middleware rejected request and STD-E-HTT-06 handler failed implemented by short_circuit (1205), handler_failed (1206) and must_disposal (1205); recorded gaps: STD-E-HTT-07..10 lifecycle/shutdown/timeout clauses pending std.http.server) | `tests/stdlib/modules/std.http.router/negative/route_not_found/driver.themis`, `tests/stdlib/modules/std.http.router/negative/method_not_allowed/driver.themis`, `tests/stdlib/modules/std.http.router/negative/invalid_pattern/driver.themis`, `tests/stdlib/modules/std.http.router/negative/duplicate_route/driver.themis`, `tests/stdlib/modules/std.http.router/negative/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.middleware/negative/short_circuit/driver.themis`, `tests/stdlib/modules/std.http.middleware/negative/handler_failed/driver.themis`, `tests/stdlib/modules/std.http.middleware/negative/must_disposal/driver.themis` |
| `STD-HTT-03` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | capability | partial (std.http.router requires no capability value and declares no host effect: covered by the positive fixtures route_match and must_disposal calling router operations with no capability argument, design 6.7 records no capability fixture for std.http.router; std.http.middleware requires no capability value and declares no host effect: covered by the positive fixtures chain_order and must_disposal calling middleware operations with no capability argument, design 6.8 records no capability fixture for std.http.middleware; recorded gaps: server start/accept/serve capability refusal, read-only attenuated right refusal and lexical scope escape clauses pending std.http.server) | `tests/stdlib/modules/std.http.router/positive/route_match/driver.themis`, `tests/stdlib/modules/std.http.router/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/chain_order/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/must_disposal/driver.themis` |
| `STD-HTT-04` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | positive, negative | partial (std.http.router dispatch clauses implemented by positive must_disposal and negative must_disposal: deterministic total dispatch over the closed code table at the declared 8-route table cap and the declared 256-byte pattern/path bounds with explicit Result and no panic; std.http.middleware chain clauses implemented by positive must_disposal and negative must_disposal: deterministic in-order chain at the declared 8-slot cap over the closed tag set 1..4 with explicit Result and no panic; recorded gaps: no timeout or cancel exists in the pure router or middleware chain (design 6.7, 6.8), graceful shutdown drain, request during shutdown, handler timeout and cancelled scope clauses pending std.http.server) | `tests/stdlib/modules/std.http.router/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.router/negative/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.router/negative/route_not_found/driver.themis`, `tests/stdlib/modules/std.http.router/negative/method_not_allowed/driver.themis`, `tests/stdlib/modules/std.http.router/negative/invalid_pattern/driver.themis`, `tests/stdlib/modules/std.http.router/negative/duplicate_route/driver.themis`, `tests/stdlib/modules/std.http.middleware/positive/must_disposal/driver.themis`, `tests/stdlib/modules/std.http.middleware/negative/must_disposal/driver.themis` |
| `STD-HTT-05` | HTTP framework | `std.http.router`, `std.http.middleware`, `std.http.server` | reloadable | partial (std.http.router and std.http.middleware LOAD-01..05 implemented; std.http.server pending) | `tests/stdlib/modules/std.http.router/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.http.router/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.http.router/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.http.router/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.http.router/reloadable/load_05/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_01/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_02/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_03/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_04/expected.json`, `tests/stdlib/modules/std.http.middleware/reloadable/load_05/expected.json` |
| `STD-AGT-01` | Agent SDK | `std.agent.tool`, `std.agent.policy` | positive | not yet implemented | none |
| `STD-AGT-02` | Agent SDK | `std.agent.tool`, `std.agent.policy` | negative | not yet implemented | none |
| `STD-AGT-03` | Agent SDK | `std.agent.tool`, `std.agent.policy` | capability | not yet implemented | none |
| `STD-AGT-04` | Agent SDK | `std.agent.tool`, `std.agent.policy` | refusal | not yet implemented | none |
| `STD-AGT-05` | Agent SDK | `std.agent.tool`, `std.agent.policy` | reloadable | not yet implemented | none |
| `STD-AGT-06` | Agent SDK | `std.agent.tool`, `std.agent.policy` | positive | not yet implemented | none |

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
`tests/stdlib/modules/std.sync.task/positive/scope_lifecycle/driver.themis`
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
explicit allocator buffer, stat kind and size, close),
`negative/invalid_path` (`STD-E-FS-01`), `negative/absent_path`
(`STD-E-FS-02`), `negative/io_failure` (`STD-E-FS-04`),
`negative/closed_handle` (`STD-E-FS-05`), `negative/kind_mismatch`
(`STD-E-FS-06`), `capability/no_capability_absent` (`CAP-ABSENT`) and
`capability/scope_escape` (`CAP-SCOPE-ESCAPE`, lexical revocation). Both
capability fixtures pass the harness check mode. Known gap: the `STD-FS-03`
read-rights clause ("an attenuated capability with only the `read` right
rejects a write operation") has no static diagnostic code (Q6 ruling) and the
compiler has no LLVM lowering for `capability_derive`, so the runtime
`STD-E-FS-03` refusal path (host `capability_check` on the write right) is not
executable from a fixture; it is enforced by the host runtime and mapped by the
modules.

Note on `STD-FS-01`, `STD-FS-02` and `STD-FS-03` for `std.fs.dir`: the module
`std/fs/dir.themis` supplies the directory clauses of the three rows under the
same `filesystem_cap` grant (all six directory symbols bound, the shared
`themis_rt_fs_stat`/`close` handle the entry token and dir handle):
`positive/dir_lifecycle` (create a directory and one nested entry, open, next
returns a token then 0 when exhausted, entry name length (9 bytes) and kind, close token
and handle, remove the entry and the directory),
`negative/invalid_path` (`STD-E-FS-01`), `negative/absent_dir`
(`STD-E-FS-02`), `negative/io_failure` (non-empty directory removal and a mode
outside the closed set -> `STD-E-FS-04`), `negative/closed_handle`
(`STD-E-FS-05`), `negative/kind_mismatch` (file removal mode on a directory ->
`STD-E-FS-06`), `capability/no_capability_absent` (`CAP-ABSENT`) and
`capability/scope_escape` (`CAP-SCOPE-ESCAPE`, lexical revocation). Known gap:
the same Q6 read-rights clause (an attenuated read-only capability refusing
`dir_create`/`dir_remove`) has no static diagnostic code and no LLVM lowering
for `capability_derive`, so no runtime `STD-E-FS-03` directory fixture exists;
the host enforces the write right and the module maps the refusal. Gap Q7: entry
name bytes are not observable in module code, so `dir_entry_name_length` is the
only name property exposed; the module allocates no buffer and takes no
allocator parameter.

Note on `STD-OS-01`, `STD-OS-02` and `STD-OS-03` for `std.os.process`: the
module `std/os/process.themis` supplies the process clauses of the three rows
under a granted audited `process_control` root grant (`entry_grants` class
`process_control`, `audit: true`; all five `themis_rt_process_*` symbols
bound): `positive/args_env_identity` (harness fixed argv argc 2, arg[1] byte
length 18, `THEMIS_STDLIB_FIXTURE` value length 13, identity selectors 1 to 4,
V1 self termination request target 0 signal 15), `negative/env_absent`
(`STD-E-OS-01`), `negative/arg_out_of_range` (`STD-E-OS-02`),
`negative/env_name_invalid` (empty name, `A=B`, NUL byte -> `STD-E-OS-03`),
`negative/op_unavailable` (selector outside 1..4 and termination target/signal
outside the V1 profile -> `STD-E-OS-04`), `capability/no_capability_absent`
(`CAP-ABSENT`), `capability/grant_without_audit`
(`SYN-MISSING-AUDIT-MARKER`) and `capability/derived_process_control`
(`CAP-DERIVED-NON-ATTENUABLE`). Known gap (Q7): argument and environment value
bytes are not observable in module code, so `process_arg` and `process_env`
expose the byte length (ABI 0.3.0 length-query form) and allocate no buffer.
`STD-E-OS-05` (invalid exit status) and the `system_error_unmappable` clause of
`STD-E-OS-06` belong to `std.os.system`; the host `process_terminate` status 4
maps to `STD-E-OS-06` but is not reachable in the V1 host runtime.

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
metadata `entry_grants` class `network`, audit false) and binds all nine socket
host symbols of ABI 0.4.0 (`themis_rt_net_bind`, `_listen`, `_accept`,
`_connect`, `_send`, `_recv`, `_close`, `_udp_send`, `_udp_recv`) through
`std/host-bindings.json`; `rt_task_cancel_raw` is a private intrinsic bound to
`themis_rt_task_cancel` for the cancellation recipe (design note section 2.3).
The positive `positive/tcp_udp_loopback` fixture runs the single-process
loopback sequence (bind 127.0.0.1:0, unpack the packed `(port << 32) | handle`
with `net_bound_port`/`net_bound_handle`, listen backlog 8, connect, accept,
send "ping" 4 bytes, recv 4 bytes, send "pong" 4 bytes, recv 4 bytes, close
all three; UDP bind, udp_send "pong" to the own port 4 bytes, udp_recv 4
bytes, close) and asserts the byte counts. The negative fixtures cover
`negative/connect_refused` (`STD-E-NET-01`), `negative/bind_in_use`
(`STD-E-NET-02`), `negative/timeout_zero` (`STD-E-NET-03`),
`negative/cancelled_scope` (`STD-E-NET-04`), `negative/invalid_address`
(`STD-E-NET-05`), `negative/unsupported_param` (`STD-E-NET-10`) and
`negative/must_timeout_cancel` (`STD-NET-04` timeout and cancellation clauses;
it asserts both `STD-E-NET-03` and `STD-E-NET-04`). The capability fixtures
cover `capability/no_capability_absent` (`CAP-ABSENT`),
`capability/scope_escape` (`CAP-SCOPE-ESCAPE`) and
`capability/attenuation_widen` (`CAP-RIGHTS-WIDEN`). `STD-NET-05` is covered by
`reloadable/load_01` to `load_05`.

Known gaps recorded for `std.net.socket` (not faked): the TLS clauses of
`STD-NET-01` (a TLS connection completes a handshake with verification by
default), `STD-NET-02` (`STD-E-NET-07` certificate verification failed) and
`STD-NET-04` (verification by default rejects an untrusted chain) belong to
`std.net.tls`, whose policy-only V1 host symbol has no TLS provider, no peer
symbol and no certificate fixture (WP-24 design note section 3, Q3), so no
`STD-E-NET-07` fixture is created and the rows stay `partial` until a TLS work
package is funded. The `STD-NET-03` read-only attenuated right refusal clause
has no static operation-rights rule and no LLVM lowering for
`capability_derive` (Q6); the host enforces the per-operation right mask and
the module maps refusal `-10` to `STD-E-NET-10`. Received bytes are not
observable in module code (Q7): stream and datagram round trips assert byte
counts only, byte-exact echo is covered by the host-runtime Rust loopback
tests. The `std.net.dns` module supplies the DNS clauses in its own note below.

Note on `STD-NET-01` to `STD-NET-05` for `std.net.tls` (policy-only V1, WP-24
Q3 ruling): `std/net/tls.themis` declares `export version 1 capability net_cap
network` with `grant net_cap at boundary main` and the effects `network` and
`random` on `tls_handshake` (explicit `entropy_source` parameter, closed {0});
it binds `themis_rt_tls_handshake` (ABI 0.4.0) plus the four loopback socket
symbols `themis_rt_net_bind`/`_listen`/`_connect`/`_close` needed only by the
fixture drivers (a driver appended to the module cannot import
`std.net.socket`; the V1 host returns `-1` for any handle that is not a live
TcpStream) and the private `rt_task_cancel_raw` intrinsic for the cancellation
recipe. `tls_verify_anchors` is a pure-source guard scan (non-empty blob with
`-----BEGIN CERTIFICATE-----` followed by `-----END CERTIFICATE-----` ->
ok(0), else `STD-E-NET-09`); the anchors scan is recursive (V1 has no loop) so
a blob longer than about 900 bytes exceeds the recursion budget (recorded
limitation; the host also validates the anchors bytes). `tls_handshake`
validates the closed policy sets in module source before the host call
(verify_mode closed {1 verify default, 2 explicit opt-in disable}, verify_mode
2 requires opt_in 1, server_name non-empty, anchors guarded when verification
is active, entropy_source closed {0}) and maps host `-1`/`-3`/`-4`/`-5`/`-8`/
`-9`/`-10` to `STD-E-NET-01`/`03`/`04`/`05`/`08`/`09`/`10`. The positive
`positive/policy_surface` fixture asserts the anchors validator, a live
loopback connection with verify_mode 1 reaching handshake-failed
(`STD-E-NET-08`) and the capability path; `positive/verify_default_policy`
asserts the opt-in parameter shape only (no host call). The negative fixtures
cover `negative/handshake_failed` (`STD-E-NET-08`, live loopback connection,
V1 host returns `-8`), `negative/anchors_missing` (`STD-E-NET-09`),
`negative/unsupported_param` (`STD-E-NET-10`), `negative/invalid_server_name`
(`STD-E-NET-05`), `negative/timeout_zero` (`STD-E-NET-03`) and
`negative/cancelled_scope` (`STD-E-NET-04`). The capability fixtures cover
`capability/no_capability_absent` (`CAP-ABSENT`), `capability/scope_escape`
(`CAP-SCOPE-ESCAPE`), `capability/missing_anchor_param` (`TYP-ARITY-MISMATCH`,
the mandatory anchors parameter omitted) and `capability/effect_random_missing`
(`EFX-OUTSIDE-SET`, caller effect set without `random`). `STD-NET-05` is
covered by `reloadable/load_01` to `load_05`.

Known gaps recorded for `std.net.tls` (not faked): the V1 host runtime ships
no TLS provider and no TLS peer symbol, so no TLS handshake can complete. The
`STD-NET-01` positive clause "a TLS connection completes a handshake with
certificate verification by default against the supplied trust anchors and an
explicit entropy source", the `STD-NET-02` `STD-E-NET-07` untrusted-chain path
and the `STD-NET-04` "certificate verification by default rejects an untrusted
chain with STD-E-NET-07" clause stay recorded gaps (WP-24 design note section
3, Q3; ABI 0.4.0 section 9.3 limitation 8); no `untrusted_chain` fixture and
no "handshake succeeds" fixture exists, because any such fixture would be
fabricated evidence. The rows stay `partial` until a TLS provider and a
`tls_accept` peer symbol are funded. The module deliberately does not bind
`themis_rt_net_send`/`themis_rt_net_recv` for a TLS handle (design note 1.3):
the V1 host never returns a TLS connection handle.

Note on `STD-NET-01` to `STD-NET-05` for `std.net.dns`: `std/net/dns.themis`
declares `export version 1 capability net_cap network` with `grant net_cap at
boundary main` (attenuable class, no audit marker; metadata `entry_grants`
class `network`, audit false) and binds the single ABI 0.4.0 DNS host symbol
`themis_rt_net_resolve` through `std/host-bindings.json` (`rt_net_resolve_raw`
manifest params `[i64, text, i64, i64, i64]`); `rt_task_cancel_raw` is a
private intrinsic bound to `themis_rt_task_cancel` for the cancellation recipe
(design note section 2.3). `dns_name_valid` is a pure-source lexical check
(non-empty, length at most 253, no NUL byte, ASCII host characters
alphanumeric plus `-` `.` `_` `:`). `dns_resolve` validates the closed family
set {0 default IPv4+IPv6, 1 IPv4 only, 2 IPv6 only} (`STD-E-NET-10` outside)
and the lexical name (`STD-E-NET-05`) before the host call, maps host
`-3`/`-4`/`-5`/`-6`/`-10` to `STD-E-NET-03`/`04`/`05`/`06`/`10`, and returns
`ok(count)` with `1 <= count <= 8` (host cap 8; the module clamps above 8).
The positive `positive/resolve_localhost` fixture asserts the lexical check,
`dns_resolve(c, "localhost", 0, 1000, 0)` -> `ok(n)` with `1 <= n <= 8` and
`dns_resolve(c, "127.0.0.1", 1, 1000, 0)` -> `ok(1)`. The negative fixtures
cover `negative/unresolved` (`STD-E-NET-06`, `nonexistent.invalid` with
timeout 2000 per design note section 7.2), `negative/invalid_name`
(`STD-E-NET-05`: empty, space and NUL names), `negative/timeout_zero`
(`STD-E-NET-03`), `negative/cancelled_scope` (`STD-E-NET-04`, scope 7) and
`negative/unsupported_family` (`STD-E-NET-10`, family 7).
`positive/must_timeouts_cancel` and `negative/must_timeouts_cancel` cover the
`STD-NET-04` timeout and cancellation clauses (both codes asserted; the
negative descriptor returns 1003). The capability fixtures cover
`capability/no_capability_absent` (`CAP-ABSENT`) and `capability/scope_escape`
(`CAP-SCOPE-ESCAPE`). `STD-NET-05` is covered by `reloadable/load_01` to
`load_05` (the `load_05` control pair is body-only; the export-change pair
renames `dns_name_valid`).

Known gap recorded for `std.net.dns` (not faked): the "address formatting"
clause of section 11.1 and the address elements of `STD-NET-01` are not
deliverable with the closed scalar response shape of ABI 0.4.0 row 11 (the
host returns a bounded count only; formatting an address as `Text` needs the
address values and an allocator-backed builder; WP-24 design note section 4.3,
Q6). No 12th symbol and no formatting helper was added; the rows stay
`partial` on that clause and the module maps `ok(count)` cardinality only.

Note on `STD-PRO-01` to `STD-PRO-05` for `std.proto.http`: `std/proto/http.themis` declares `export version 1 capability net_cap network` with `grant net_cap at boundary main` and binds the four ABI 0.4.0 net client symbols `themis_rt_net_connect`/`_send`/`_recv`/`_close` through `std/host-bindings.json` (`rt_net_connect_raw`, `rt_net_send_raw`, `rt_net_recv_raw`, `rt_net_close_raw`), plus `rt_task_cancel_raw` bound to `themis_rt_task_cancel` for the cancellation recipe. Pure-source API (no capability, no host effect): `http_parse_request`, `http_parse_request_line`, `http_header_view`, `http_view_eq`, `http_header_eq`, `http_content_length`, `http_body_limit_check`, `http_pool_open`, `http_pool_reuse`, `http_stream_state`, `http_stream_chunk_ok`; network operations with effect `network`: `http_client_send`, `http_stream_read`; allocator operation: `http_serialize_request` with the explicit `allocator heap: Allocator` parameter. Bounds: request line and every header line at most 256 bytes, at most 16 headers, header block at most 1024 bytes, total head at most 1284 bytes; larger input returns `STD-E-PRO-01` and each scan stays under the 1024-frame recursion budget. Closed method tags 1..9 (GET POST PUT DELETE HEAD OPTIONS CONNECT TRACE PATCH) and HTTP/1.0-1.1; outside the closed set returns `STD-E-PRO-03`. Header name validation (RFC 7230 tchar, obs-fold forbidden) returns `STD-E-PRO-10`. `http_parse_request` builds a zero-copy `http_request_head` (method tag, target `byte_view`, major/minor, header_count, header_block `byte_view`, body_start).

The positive fixtures cover `positive/parse_head_limits` (`GET /x HTTP/1.1` with Host and Content-Length: 5 -> method 1, target `/x`, header_count 2, content_length 5, body limit admits 5 at limit 5), `positive/pool_reuse` (conn > 0 reuses, conn == 0 opens below max) and `positive/must_stream_pool_limit_timeout_cancel` (chunk at buffer bound, pool open, limit admit, stream state). The negative fixtures cover `negative/malformed_request` (`STD-E-PRO-01`, bounds included), `negative/body_limit_exceeded` (`STD-E-PRO-02`), `negative/unsupported_method` (`STD-E-PRO-03`), `negative/timeout_zero` (`STD-E-PRO-04`, host -3), `negative/cancelled_scope` (`STD-E-PRO-05`, host -4), `negative/pool_exhausted` (`STD-E-PRO-06`), `negative/stream_closed` (`STD-E-PRO-07`) and `negative/invalid_header_name` (`STD-E-PRO-10`), plus `negative/must_stream_pool_limit_timeout_cancel` asserting the `STD-PRO-04` rows (result 1104). Capability fixtures: `capability/no_capability_absent` (`CAP-ABSENT`) and `capability/scope_escape` (`CAP-SCOPE-ESCAPE`). `STD-PRO-05` is covered by `reloadable/load_01` to `load_05` (the `load_05` export-change pair renames `http_body_limit_check`, the control pair changes one body literal).

Known gaps recorded for `std.proto.http` (not faked): (i) serializer runtime: `http_serialize_request` is compiled and type-checked, but the LLVM region lowering resolves the `text_concat` allocator to the lexical region arena handle (`compiler/crates/llvm/src/emit.rs:1424-1429`) and destroys that arena on the region return terminator (`compiler/crates/llvm/src/emit.rs:891-899`), so the returned Text is freed before the caller reads it (use-after-free, measured: first byte reads back 0 after the region exits; same pattern as `std.fs.path path_join`). No call-mode fixture claims the serializer as passing until the compiler keeps returned region values alive; (ii) loopback client exchange: the module binds the client symbols only (design note 5.2) and a driver appended to the module cannot import `std.net.socket`, so no listener can be created for a loopback exchange; `http_client_send` is exercised for timeout, cancellation, pool-maximum and capability rejection, and the transport symbols are bound and present as `bl _themis_rt_net_*`; (iii) streamed body write and response body read require an allocator-backed body write and a loopback peer, not deliverable in V1; `http_stream_read` is exercised for the closed-stream rejection only; (iv) received bytes are not observable in module code (Q7); `http_stream_read` returns the byte count.

Note on `STD-PRO-01` to `STD-PRO-05` for `std.proto.websocket`: `std/proto/websocket.themis` declares `export version 1 capability net_cap network` with `grant net_cap at boundary main` and binds the ABI 0.4.0 net client symbols `themis_rt_net_connect`/`_send`/`_close` through `std/host-bindings.json` (`rt_net_connect_raw`, `rt_net_send_raw`, `rt_net_close_raw`), plus `rt_task_cancel_raw` bound to `themis_rt_task_cancel` for the cancellation recipe (`rt_net_recv` is not bound: received frame bytes are not observable in module code, Q7). Pure-source API (no capability, no host effect): `ws_parse_upgrade_request`, `ws_parse_frame_header`, `ws_frame_bound_ok`, `ws_stream_chunk_ok`, `ws_close_code_valid`, `ws_close_code_parse`; network operation with effect `network`: `ws_client_upgrade`. Upgrade head parsing uses the same bounds as std.proto.http (request line and every header line at most 256 bytes, at most 16 headers, header block at most 1024 bytes, total head at most 1284 bytes; larger input returns `STD-E-PRO-01`). The upgrade checks `GET` and `HTTP/1.1`, the `Upgrade: websocket` value, the `Connection` token list containing `upgrade`, the 24-byte base64 shape of `Sec-WebSocket-Key` ending `==`, and `Sec-WebSocket-Version: 13`; malformed syntax returns `STD-E-PRO-01`, an unsupported method/HTTP version/Sec-WebSocket-Version returns `STD-E-PRO-03`, a rejected handshake returns `STD-E-PRO-09`, and an invalid header name (RFC 7230 tchar, obs-fold forbidden) returns `STD-E-PRO-10`. `ws_parse_frame_header` decodes FIN/RSV/opcode over the closed set {0, 1, 2, 8, 9, 10} (RSV != 0 -> `STD-E-PRO-01`, opcode outside the set -> `STD-E-PRO-03`), the mask bit (a masked server->client frame -> `STD-E-PRO-09`) and payload length forms (7-bit, 16-bit and 64-bit big-endian; 64-bit MSB set -> `STD-E-PRO-09`), returns a `ws_frame` record and fails closed with `STD-E-PRO-09` above `frame_max`. `ws_close_code_valid` admits 1000..1003, 1007..1014 and 3000..4999; `ws_close_code_parse` reads the two big-endian payload code bytes.

The positive fixtures cover `positive/upgrade_and_header` (valid upgrade head -> method 1, version 13, header_count 5, key length 24; frame headers `0x81 0x05`, 16-bit 125-byte and 64-bit 65536-byte forms; close code 1000; closed close-code set checks; frame bound admit) and `positive/must_stream_timeout_cancel` (frame bound admit/reject and streaming chunk bound admit/reject). The negative fixtures cover `negative/malformed_frame` (`STD-E-PRO-01`: truncated 2/4/10-byte headers, RSV1/RSV3 set, empty and unterminated upgrade head, over-bound request line, short close payload), `negative/unsupported_opcode` (`STD-E-PRO-03`: reserved opcodes 3 and 11, POST method, Sec-WebSocket-Version 12, frame_max 0, buf_len 0), `negative/frame_too_large` (`STD-E-PRO-09`: payload above frame_max in 7-bit/16-bit forms, 64-bit MSB set, masked server->client frame, frame bound/chunk bound violations, invalid close code 1005), `negative/upgrade_rejected` (`STD-E-PRO-09`: missing/short/bad-alphabet Sec-WebSocket-Key, Upgrade h2c, Connection keep-alive, missing version), `negative/invalid_header_name` (`STD-E-PRO-10`), `negative/timeout_zero` (`STD-E-PRO-04`, host -3), `negative/cancelled_scope` (`STD-E-PRO-05`, host -4) and `negative/must_stream_timeout_cancel` (the `STD-PRO-04` rows, result 1104). Capability fixtures: `capability/no_capability_absent` (`CAP-ABSENT`) and `capability/scope_escape` (`CAP-SCOPE-ESCAPE`). `STD-PRO-05` is covered by `reloadable/load_01` to `load_05` (the `load_05` export-change pair renames `ws_close_code_valid`, the control pair changes one body literal `65536` to `65535`).

Known gaps recorded for `std.proto.websocket` (not faked; design note 5.3/5.9 PARTIAL): (i) `Sec-WebSocket-Accept` derivation (SHA-1 + base64 of the key plus the GUID) is not computable in V1 (no SHA-1 or base64 primitive, no cross-module digest import; design 5.8 item 4) and no fixture claims it; the module verifies the request fields only; (ii) payload masking and frame encode need a byte-to-Text constructor plus an allocator (design 5.8 item 2) and are not implemented; no encode/mask fixture exists; (iii) server->client frame bytes are not observable through recv (Q7) and a loopback exchange needs a bound listener symbol that a driver appended to the module cannot create (client-only bindings), so `ws_client_upgrade` is exercised for timeout, cancellation and capability rejection only and frame header parsing runs over caller-supplied byte Text; (iv) because Text literals are UTF-8 encoded and no byte constructor exists, the frame-header and close-code fixtures obtain raw header bytes by slicing the UTF-8 bytes of a literal through `text_slice` with the explicit allocator of the entry (`entry_allocator: true`); the slice stays inside the fixture's lexical region and is consumed before the region exits.

Note on `STD-PRO-01` to `STD-PRO-05` for `std.proto.codec`: `std/proto/codec.themis` is a pure-source module (section 12.1 capability column `none`; section 12.4 `std.proto.codec` requires no capability and declares no host effect): no capability export, no grant, no host symbol in `std/host-bindings.json`, every operation `effects none` and no allocator. Sentence 12.2 `codec` MUST: bounded pure function over caller-supplied byte slices with a declared input bound of 4096 bytes (`codec_input_bound`); Text is the byte-slice representation (byte-indexed `text_len`/`text_byte_at`; design 5.4 Q7) because no Bytes value can be constructed in source. API (closed codec family design choice of this module): `codec_input_bound () -> Int`; `codec_size_of (format) -> Result <Int, Text>`; `codec_decode_u64_le`, `codec_decode_u32_le`, `codec_decode_u16_le`, `codec_decode_i64_le`, `codec_decode_u64_be`, `codec_decode_u32_be`, `codec_decode_u16_be` with `(input: Text, offset: Int) -> Result <Int, Text>`; `codec_decode_select (input, offset, format) -> Result <Int, Text>` over the closed selector set 1 u64_le, 2 u32_le, 3 u16_le, 4 i64_le, 5 u64_be, 6 u32_be, 7 u16_be; `codec_decode_varint (input, offset, max_bytes) -> Result <varint, Text>` (unsigned LEB128, 1..9 bytes, `varint { value, consumed }`, value an unsigned 63-bit Int). Error mapping (section 12.3): input Text longer than 4096 bytes, negative offset, `offset + width > text_len` (truncated/empty input), varint position at or past the end, varint with no terminator within `max_bytes` bytes or a form needing more than 9 bytes -> `STD-E-PRO-08`; format selector outside 1..7 or `max_bytes` outside 1..9 -> `STD-E-PRO-03` (checked before bounds). A u64 value at or above 2^63 decodes to the wrapping negative i64 with the same 64-bit two's-complement pattern (THEMIS-LANG-LDS-001 section 4.5) and `codec_decode_i64_le` returns the same Int.

The positive fixtures cover `positive/decode_roundtrip` (`codec_decode_u64_le` over the 8-byte Text `01 02 03 04 05 06 07 08` -> 578437695752307201 at offset 0, at offset 2 and with trailing bytes; the high-bit Text `2A 00 00 00 F0 9F 98 80` -> -9180411987253788630 for u64 and i64; big-endian u64 -> 72623859790382856; u32/u16 little and big endian; selector 1..7 and widths 8/4/2/8/8/4/2; `codec_input_bound` 4096; varint 42 consumed 1, 1070275 consumed 3, 287299844756675 consumed 7, the 9-byte maximum 4707120656493368515 consumed 9) and `positive/must_bounds` (4096-byte Text at the declared input limit: decode at offset 2, offset 4088, offset 4094 and varint at offset 4095). The negative fixtures cover `negative/truncated_input` (`STD-E-PRO-08`: short 8/4/2-byte words, offset+width past the end, negative offset, select decode at offset 3, varint at empty input, no terminator, negative/past-the-end varint offset), `negative/varint_overlong` (`STD-E-PRO-08`: forms needing more than max_bytes 1/2/4/6/8/9, 10-continuation input with no terminator, controls that the 7-byte form at max_bytes 7 and the 9-byte form at max_bytes 9 are accepted), `negative/unsupported_codec` (`STD-E-PRO-03`: size_of selectors 0/8/-1/99, select formats 0/8/-2, varint max_bytes 0/10/-1; control that format 1 on empty input is `STD-E-PRO-08`), `negative/over_limit` (`STD-E-PRO-08`: 4097-byte Text refused by u64, u16, u32_be, select and varint; control that the 4096-byte Text at the limit decodes) and `negative/must_bounds` (`STD-E-PRO-08`: offsets 4089/4096/4097, u16 at 4095, u32 at 4093, negative offset, varint at 4096; control offset 4088 admitted).

Known gaps recorded for `std.proto.codec` (not faked; design note 5.4/5.9 PARTIAL): (i) the ENCODE side is not implemented. `codec_encode_u64_le (value: Int, out_limit: Int, allocator heap: Allocator) -> Result <Text, Text>` and every encode operation are blocked: source grammar v1 has no byte-to-Text constructor and no Bytes literal (design 5.8 item 2) and no int-to-byte Text primitive (a 256-branch literal lookup would be huge and still needs the allocator value that design 5.8 item 1 unblocks); no encode fixture exists and no fixture claims an encode result; `STD-PRO-01` positive fixture exercises the decode side, the selector/size surface and the bounded varint decode only. Re-opening: a predeclared byte constructor (or `Bytes` literal) plus harness allocator provisioning, then add the encode operations, `codec_encode_u64_le`, the `out_limit` bound and an encode/decode round-trip fixture; (ii) section 12.2 names a stream codec operation with a timeout parameter, but this module declares no host effect and binds no host symbol, so there is no blocking stream codec and no timeout/cancel parameter shape; the `out_limit` output bound belongs to the encode gap; the bounded decode surface is covered by the `must_bounds` fixtures; (iii) the closed codec family (little/big-endian u16/u32/u64, unsigned LEB128 varint up to 9 bytes) and the 4096-byte input bound are design choices of this module: the artifact fixes no concrete codec family or wire format (section 12.2), so no fixture claims any other family; (iv) the test vectors are built from UTF-8 Text literals (ASCII bytes directly; multi-byte bytes through the UTF-8 bytes of a scalar-value escape such as `u{E9}` = `C3 A9` and `u{1F600}` = `F0 9F 98 80`), so byte values that cannot occur in UTF-8 (`C0`, `C1`, `F5..FF`) are not used in any vector; a Bytes literal would remove this constraint.


Note on `STD-HTT-01` to `STD-HTT-05` for `std.http.router`: `std/http/router.themis` is a pure-source module (section 13.1 capability column `none`; section 13.4 `std.http.router` requires no capability and declares no host effect): no capability export, no grant, no host symbol in `std/host-bindings.json`, every operation `effects none` and no allocator. API: `router_new` (empty 8-route table record), `route_count`, `route_pattern_validate` (declared pattern form -> route_pattern record), `route_pattern_view` (stored pattern record of a registered route), `route_register` (method tag 1..9, pattern, closed handler tag 1..16 -> new router), `route_dispatch` (method tag, path -> handler tag). Closed method tags are the 1..9 set of `std.proto.http` (GET POST PUT DELETE HEAD OPTIONS CONNECT TRACE PATCH). Pattern form: kind 1 exact path `/` or `/seg(/seg)*`; kind 2 exactly one `{name}` path segment (identifier name) among literal segments; anything else `STD-E-HTT-03`. Registration: invalid pattern, method outside 1..9, handler tag outside 1..16 or a ninth route -> `STD-E-HTT-03`; same method and same pattern Text -> `STD-E-HTT-04`. Dispatch: exact-kind match wins over parameterized-kind, earliest registered wins within a kind; no route matching the path -> `STD-E-HTT-01`; path matched but no route admits the method -> `STD-E-HTT-02`. Declared bounds: pattern and path 256 bytes, route table 8 routes; bounded byte recursion stays well under the 1024-frame budget.

The positive fixtures cover `positive/route_match` (design 6.7 row: GET `/users/{id}` tag 7 and POST `/users` tag 8; GET `/users/42` -> 7; POST `/users` -> 8; middle parameter `/a/{id}/b`; exact route POST `/users/42` tag 11 wins over earlier parameterized POST `/users/{id}` tag 10; earliest parameterized route wins; root `/` -> 3; route_pattern_view kind/base/start/finish/param_index) and `positive/must_disposal` (eight routes at the cap all dispatch; deterministic; immutable table threading; total dispatch). The negative fixtures cover `negative/route_not_found` (`STD-E-HTT-01`, 1201), `negative/method_not_allowed` (`STD-E-HTT-02`, 1202), `negative/invalid_pattern` (`STD-E-HTT-03`, 1203, pattern form, method set, handler tag set and table capacity), `negative/duplicate_route` (`STD-E-HTT-04`, 1204) and `negative/must_disposal` (`STD-E-HTT-01`, 1201, the 256-byte path bound fails closed). `STD-HTT-05` is covered by `reloadable/load_01` to `load_05` (the `load_05` export-change pair renames `route_pattern_view`, the control pair changes the pattern-length bound literal 256 to 255 in the body of `route_pattern_validate`). No capability fixture: design 6.7 records none for this module (routing requires no capability value); `STD-HTT-03` is covered by the positive fixtures calling router operations with no capability argument.

Known gaps recorded for `std.http.router` (not faked): (i) HANDLER REPRESENTATION (WP-24 Q5 ruling; design 5.5): grammar v1 / TIR 0.0.8 has no indirect-call lowering, so a handler is a closed handler tag `Int` in 1..16 returned by `route_dispatch` and the application dispatches the tag to its own handler; the literal clause of `STD-HTT-01` "calls the handler" is met in two steps (tag return + caller dispatch); reopening: first-class function values with TIR indirect-call lowering (design 5.8 item 3). (ii) NO PATH-PARAMETER SLICE EXTRACTOR: the parameterized pattern records the `{name}` byte span (start, finish, param_index) but returning the matched path parameter as a `Text` needs `text_slice` with an allocator/region (design 5.8 item 1 gap); reopening: an allocator-free view or harness allocator provisioning, then add a `route_param_view` helper and a fixture row. (iii) WILDCARD FORM: the design 5.5 declared pattern form fixes exact and single-parameterized `{name}` path-segment patterns only; no prefix/wildcard pattern exists and none is claimed (reopening: an owning specification that fixes a route pattern grammar, spec 13.2 reopening condition). (iv) ROUTER-ONLY CONFORMANCE ROWS: `STD-HTT-01`..`STD-HTT-05` are shared with `std.http.middleware` and `std.http.server`; middleware (`STD-E-HTT-05`, `STD-E-HTT-06`) and server lifecycle/timeout/cancel/shutdown clauses remain pending those modules.

Note on `STD-HTT-01` to `STD-HTT-05` for `std.http.middleware`: `std/http/middleware.themis` is a pure-source module (section 13.1 capability column `none`; section 13.4 `std.http.middleware` requires no capability and declares no host effect): no capability export, no grant, no host symbol in `std/host-bindings.json`, every operation `effects none` and no allocator. API: `middleware_new` (empty 8-slot chain record), `middleware_count`, `middleware_tag_valid` (closed tag set 1..4), `middleware_register` (appends a closed tag in registration order -> new chain; invalid tag, malformed chain or a ninth slot -> `STD-E-HTT-05`), `middleware_chain_valid` (validates a chain value -> slot count; invalid -> `STD-E-HTT-05`), `middleware_first_reject` (0-based index of the first short-circuiting slot or -1; invalid chain -> `STD-E-HTT-05`), `middleware_run (chain, mw_request, Result <mw_response, Text>) -> Result <mw_response, Text>` (runs slots m0..m(count-1) in declared order; first short-circuiting slot -> `err(STD-E-HTT-05)`; after the last slot the caller-supplied handler result is returned unchanged on ok and mapped to `err(STD-E-HTT-06)` on err; malformed chain -> `STD-E-HTT-05`). Records: `chain { count, m0..m7 }`, `mw_request { method, path, header_count, body_len }`, `mw_response { status, body_len }`. Closed middleware tags and their declared short-circuit conditions (design 5.6 closed tag set; conditions are design choices of this module recorded in the source header): 0 none (empty slot), 1 auth-check rejects header_count < 1, 2 request-limit rejects body_len > 1048576 or body_len < 0 or header_count > 64, 3 header-guard rejects header_count < 0 or header_count > 32, 4 custom-hook closed-table marker always passes. Chain cap 8 slots. Bounded recursion stays well under the 1024-frame budget.

The positive fixtures cover `positive/chain_order` (design 6.8 row: chain [1, 3] built from middleware_new + middleware_register runs in order and returns the caller-supplied handler result ok(mw_response 200/12) unchanged; empty chain passes; middleware_tag_valid closed set 1..4; middleware_first_reject ordering 0/1/-1 on chain [1, 3] and reversed [3, 1]; tag conditions at their bounds; tag set and 8-slot cap registration failures; immutable earlier chains; forged chain count 9 / invalid slot tag rejected; terminal err mapped to STD-E-HTT-06 only when every slot passes) and `positive/must_disposal` (chain [1, 3, 2, 4] passes and returns the handler result deterministically; 8-slot chain at the cap passes; empty chain returns handler result and maps err; short-circuit at 0 headers; forged chain count 9 rejected without panic). The negative fixtures cover `negative/short_circuit` (`STD-E-HTT-05`, 1205: auth-check 0 headers; request-limit body_len 1048577 / -1 / header_count 65; header-guard 33 / -1; chain [1, 3] short-circuit takes precedence over a terminal handler failure; forged chain invalid slot tag) and `negative/handler_failed` (`STD-E-HTT-06`, 1206: terminal handler err with empty chain, passing chain [1, 3] and passing chain [4]; caller error text replaced by the mapped code), plus `negative/must_disposal` (`STD-E-HTT-05`, 1205: ninth slot and invalid tags 0/5/-1, header-guard at slot 6 of the 8-slot chain [1, 2, 4, 1, 2, 4, 3, 4] rejects 33 headers, deterministic repeat, forged chain invalid slot tag rejected). `STD-HTT-05` is covered by `reloadable/load_01` to `load_05` (the `load_05` export-change pair renames `middleware_first_reject`, the control pair changes the body-limit literal 1048576 to 1048575 in the body of `tag_rejects`). No capability fixture: design 6.8 records none for this module (middleware requires no capability value); `STD-HTT-03` is covered by the positive fixtures calling middleware operations with no capability argument.

Known gaps recorded for `std.http.middleware` (not faked): (i) HANDLER RESULT BY VALUE (WP-24 Q5 ruling; design 5.6): grammar v1 / TIR 0.0.8 has no indirect-call lowering, so no middleware invokes an application callback; the chain is a pure computation over the caller-supplied terminal handler `Result <mw_response, Text>` value and the `custom-hook` tag 4 is a closed-table ordering marker that always passes; the literal clause of `STD-HTT-01` "calls the handler" is met by the caller evaluating its handler and passing the result value (Q5 ruling); reopening: first-class function values with TIR indirect-call lowering (design 5.8 item 3). (ii) TAG SHORT-CIRCUIT CONDITIONS: the artifact fixes the closed tag names (design 5.6) but no policy parameter values; the declared conditions (auth-check header_count < 1, request-limit body_len > 1048576 / header_count > 64, header-guard header_count > 32) are design choices of this module with stated reopening (a decision record or owning specification that fixes middleware policy parameters); no request/response rewriting exists because design 5.6 specifies pass-through only. (iii) SHARED CONFORMANCE ROWS: `STD-HTT-01`..`STD-HTT-05` are shared with `std.http.router` and `std.http.server`; server lifecycle/timeout/cancel/shutdown clauses remain pending `std.http.server`. (iv) NO CAPABILITY FIXTURE: section 13.4 and design 6.8 record no capability value for middleware; none created.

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
| `std.crypto.random` | Crypto | none in V1 (explicit entropy source parameter; effect `random`) | positive, negative, reloadable, capability | implemented |
| `std.net.socket` | Network transport | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (recorded gaps: read-only attenuated right refusal Q6; received bytes count-only Q7) |
| `std.net.tls` | Network transport | `network` capability (class `network`; `call`, `read` and `write` rights); effect `random` with an explicit entropy source | positive, negative, reloadable, capability | implemented (recorded gaps: TLS handshake positive clause and STD-E-NET-07 untrusted chain verify-by-default Q3) |
| `std.net.dns` | Network transport | `network` capability (class `network`; `call` and `read` rights) | positive, negative, reloadable, capability | implemented (recorded gap: address formatting not deliverable with the scalar count boundary Q6/design 4.3) |
| `std.proto.http` | Network protocols | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (recorded gaps: serializer runtime region-return use-after-free, loopback client exchange without a bound listener symbol, streaming body write) |
| `std.proto.websocket` | Network protocols | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (recorded gaps: Sec-WebSocket-Accept SHA-1/base64 derivation, payload masking/frame encode, server->client frame byte observability Q7) |
| `std.proto.codec` | Network protocols | none | positive, negative, reloadable | implemented (recorded gaps: encode side and encode/decode round trip blocked by no byte-to-Text constructor and no Bytes literal; stream codec timeout/cancel parameter shape) |
| `std.http.router` | HTTP framework | none | positive, negative, reloadable | implemented (recorded gaps: handler is a closed handler tag 1..16 returned by route_dispatch and dispatched by the caller, not called directly - grammar v1 / TIR 0.0.8 has no indirect-call lowering, design 5.5 Q5 ruling; the declared pattern form is an exact path or a single-parameterized {name} path-segment pattern with a 256-byte pattern/path bound and an 8-route table cap; no path-parameter slice extractor is exported because text_slice needs an allocator, the byte span is recorded in the route_pattern record) |
| `std.http.middleware` | HTTP framework | none | positive, negative, reloadable | implemented (recorded gaps: handler result passed as a caller-supplied Result value and custom-hook tag 4 is a closed-table marker with no application callback - grammar v1 / TIR 0.0.8 has no indirect-call lowering, design 5.6 Q5 ruling; tag short-circuit conditions are module design choices with an 8-slot chain cap and pass-through only; server lifecycle clauses pending std.http.server) |
| `std.http.server` | HTTP framework | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | not yet implemented |
| `std.agent.tool` | Agent SDK | none of its own; each tool declares its own capability policy evaluated at dispatch (sections 14.2, 14.4) | positive, negative, reloadable, refusal | not yet implemented |
| `std.agent.policy` | Agent SDK | none | positive, negative, reloadable | not yet implemented |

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
| `std.crypto.random` | Crypto | none in V1 (explicit entropy source parameter; effect `random`) | positive, negative, reloadable, capability | implemented |
| `std.net.socket` | Network transport | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (recorded gaps: read-only attenuated right refusal Q6; received bytes count-only Q7) |
| `std.net.tls` | Network transport | `network` capability (class `network`; `call`, `read` and `write` rights); effect `random` with an explicit entropy source | positive, negative, reloadable, capability | implemented (recorded gaps: TLS handshake positive clause and STD-E-NET-07 untrusted chain verify-by-default Q3) |
| `std.net.dns` | Network transport | `network` capability (class `network`; `call` and `read` rights) | positive, negative, reloadable, capability | implemented (recorded gap: address formatting not deliverable with the scalar count boundary Q6/design 4.3) |
| `std.proto.http` | Network protocols | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (recorded gaps: serializer runtime region-return use-after-free, loopback client exchange without a bound listener symbol, streaming body write) |
| `std.proto.websocket` | Network protocols | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | implemented (recorded gaps: Sec-WebSocket-Accept SHA-1/base64 derivation, payload masking/frame encode, server->client frame byte observability Q7) |
| `std.proto.codec` | Network protocols | none | positive, negative, reloadable | implemented (recorded gaps: encode side and encode/decode round trip blocked by no byte-to-Text constructor and no Bytes literal; stream codec timeout/cancel parameter shape) |
| `std.http.router` | HTTP framework | none | positive, negative, reloadable | implemented (recorded gaps: handler is a closed handler tag 1..16 returned by route_dispatch and dispatched by the caller, not called directly - grammar v1 / TIR 0.0.8 has no indirect-call lowering, design 5.5 Q5 ruling; the declared pattern form is an exact path or a single-parameterized {name} path-segment pattern with a 256-byte pattern/path bound and an 8-route table cap; no path-parameter slice extractor is exported because text_slice needs an allocator, the byte span is recorded in the route_pattern record) |
| `std.http.middleware` | HTTP framework | none | positive, negative, reloadable | implemented (recorded gaps: handler result passed as a caller-supplied Result value and custom-hook tag 4 is a closed-table marker with no application callback - grammar v1 / TIR 0.0.8 has no indirect-call lowering, design 5.6 Q5 ruling; tag short-circuit conditions are module design choices with an 8-slot chain cap and pass-through only; server lifecycle clauses pending std.http.server) |
| `std.http.server` | HTTP framework | `network` capability (class `network`; `call`, `read` and `write` rights) | positive, negative, reloadable, capability | not yet implemented |
| `std.agent.tool` | Agent SDK | none of its own; each tool declares its own capability policy evaluated at dispatch (sections 14.2, 14.4) | positive, negative, reloadable, refusal | not yet implemented |
| `std.agent.policy` | Agent SDK | none | positive, negative, reloadable | not yet implemented |
