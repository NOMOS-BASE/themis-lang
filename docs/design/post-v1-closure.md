# Post-V1 closure evidence audit (WP-27, WP-28, WP-29, WP-31 residuals)

Status: non-normative design and evidence record.

## 0. Purpose and scope

This record verifies the post-V1 closure items that the 0.2.0 release set
attributes to work packages WP-27 (language and runtime prerequisites),
WP-28 (network closure), WP-29 (system and Agent SDK closure) and WP-31
(native execution closure). The audit covers seven claims:

1. a real TLS provider;
2. the `byte_text` byte constructor, SHA-1 and base64 in pure source, and the
   codec encode side;
3. host read-back bytes through the host-buffer convention;
4. the thread and deadline task runtime;
5. the capability class query;
6. `capability_derive` lowering;
7. the process-isolated native executable bridge and the absence of
   in-process `dlopen`/`unsafe` in `themis-runtime`.

The audit reads the specification artifacts, the compiler and host-runtime
source, the standard-library modules and fixtures, and the tracked conformance
results. It runs targeted cargo tests for each claim and re-runs the
standard-library and runtime-evolution suites. The runner, the full check
list and the measured revision are tracked in
[tests/post-v1/RESULTS.md](../../tests/post-v1/RESULTS.md) and
[tests/post-v1/RESULTS.json](../../tests/post-v1/RESULTS.json); the runner is
[run_post_v1_suite.py](../../tests/post-v1/run_post_v1_suite.py).

The audit did not modify production code, specification artifacts, standard
library modules or another suite's tracked results. The audit is test
evidence at the measured revision, not proof of universal correctness.

## 1. Measured state

- Release set: 0.3.0 (post-V1 expansion release set on the 0.2.x V1.1/V1.2
  closure line).
- Measured revision: `2109ea5d2650d2d7aa164aa0920888daf4cf00aa` as recorded by
  `measured_head` in `tests/post-v1/RESULTS.json`. The same file records the
  tracked working-tree modification count and status digest at the run
  (`measured_worktree`) and the digest over the evidence files read by the
  checks (`evidence`); a re-run records the state it measures. This run
  measured the R2 release-evidence commit on a clean tree (0 tracked changes)
  with 52 evidence files hashed; the closure items were measured by the
  targeted cargo runs and by the two live conformance suites.
- ABI artifact: [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) version
  0.5.0, 61 closed host runtime symbols in section 3.4; the host bindings
  table [std/host-bindings.json](../../std/host-bindings.json) records schema
  `themis.host_bindings` 0.0.2, ABI 0.5.0 and 137 bindings.
- Standard-library artifact: [THEMIS-STDLIB-001](../../spec/stdlib/themis-stdlib.md)
  version 0.0.8; the tracked run records 363 of 363 fixtures passing, 27
  modules, 53 conformance IDs and 61 ABI symbols.
- TIR artifact: [THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md)
  version 0.0.9, 53 instruction kinds.
- Runtime-evolution artifact:
  [THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md) version
  0.1.0; the tracked run records 58 of 58 cases passing.
- Targeted cargo runs: 15 runs, 164 tests passed, 0 failed.
- Conformance suites re-run by the audit: standard library 363 of 363
  fixtures passing (JSON mode, tracked result files unchanged); runtime
  evolution 58 of 58 cases passing (tracked result files unchanged).
- Audit checks: 99 checks passed, 0 failed, 0 skipped; 6 baseline checks, 11
  checks for PV-1, 17 for PV-2, 13 for PV-3, 8 for PV-4, 9 for PV-5, 21 for
  PV-6 and 14 for PV-7.

The audit found no gap in the seven claims. The residual limits listed in
section 10 remain recorded and open; they are limits of the implemented
scope, not failures of the seven claims.

## 2. Item PV-1: real TLS provider

Claim: `themis_rt_tls_handshake`, `themis_rt_tls_accept` and
`themis_rt_tls_loopback` perform a real TLS 1.2 handshake through the macOS
Security.framework provider, with certificate verification by default
against explicit trust anchors only.

Implementation evidence:

- [tls.rs](../../compiler/crates/host-runtime/src/tls.rs) declares and calls
  the SecureTransport `SSLCreateContext`, `SSLSetIOFuncs`, `SSLSetConnection`,
  `SSLSetCertificate`, `SSLSetProtocolVersionMin`, `SSLSetProtocolVersionMax`
  and `SSLHandshake` functions and the SecTrust `SecPolicyCreateSSL`,
  `SecTrustCreateWithCertificates`, `SecTrustSetAnchorCertificates`,
  `SecTrustSetAnchorCertificatesOnly`, `SecTrustSetNetworkFetchAllowed` and
  `SecTrustEvaluateWithError` functions. The module comment fixes TLS 1.2 for
  both sides.
- The verification path calls `SecTrustSetAnchorCertificatesOnly(trust, 1)`
  and `SecTrustSetNetworkFetchAllowed(trust, 0)` so system roots are disabled
  and only the supplied anchors are evaluated, and it creates an SSL server
  policy with `SecPolicyCreateSSL(1, host)` for server-name matching.
- [macos.rs](../../compiler/crates/host-runtime/src/macos.rs) implements the
  three entry points: `tls_handshake` calls `TlsSession::client` after the
  capability, policy, server-name and anchor checks; `tls_accept` accepts one
  raw connection and calls `TlsSession::server` with the PEM chain and key;
  `tls_loopback` calls `loopback_pair` over a fresh loopback TCP pair.
- [host-runtime lib.rs](../../compiler/crates/host-runtime/src/lib.rs) exposes
  the C ABI wrappers `themis_rt_tls_handshake`, `themis_rt_tls_accept` and
  `themis_rt_tls_loopback`. Other targets return `-8` for the handshake.
- [std/net/tls.themis](../../std/net/tls.themis) binds
  `rt_tls_handshake_raw`, `rt_tls_accept_raw` and `rt_tls_loopback_raw`, and
  the host bindings table maps those functions to the three host symbols for
  `std.net.tls`.
- The ABI 0.5.0 rows `_themis_rt_tls_handshake`, `_themis_rt_tls_accept` and
  `_themis_rt_tls_loopback` state the real provider contract and the closed
  `verify_mode`/`opt_in`/`entropy_source` parameter rules.

Test evidence:

- `cargo test -p themis-host-runtime --test network_closure -- --test-threads=1`
  passes 14 tests. The TLS tests include
  `tls_loopback_handshake_verifies_and_transfers_bytes`,
  `tls_untrusted_chain_returns_minus_seven`, and
  `tls_verify_disabled_by_explicit_opt_in_succeeds`,
  `tls_hostname_mismatch_returns_minus_seven`,
  `tls_malformed_anchors_returns_minus_nine`,
  `tls_handshake_timeout_and_cancel`,
  `tls_accept_rejects_malformed_identity` and
  `tls_loopback_pair_handshakes_and_observes_bytes_both_ways`.
- `cargo test -p themis-host-runtime --test network -- --test-threads=1`
  passes 16 tests including `tls_policy_anchors_and_handshake_refusal`, which
  observes that a connection with no TLS peer times out (`-3`) instead of
  fabricating a handshake.
- The local certificate pair and CA exist under
  [tests/certs](../../compiler/crates/host-runtime/tests/certs); the
  loopback tests use the committed `server.crt`/`server.key`,
  `ca.crt` and `untrusted.crt`/`untrusted.key`.
- Standard-library fixtures `std.net.tls/positive/verify_by_default_handshake`,
  `std.net.tls/positive/opt_in_disable`,
  `std.net.tls/negative/untrusted_chain` and
  `std.net.tls/negative/hostname_mismatch` pass in the tracked 363 of 363 run.
  The harness call mode builds the fixture object with `themis-build --lib`,
  links a launcher against the host-runtime archive and executes it, so these
  are native executions rather than source-only checks.

Result: pass within the stated scope. Residual limits are recorded in
section 10.1 and section 10.2.

## 3. Item PV-2: byte constructor, SHA-1/base64 and codec encode

Claim: TIR 0.0.9 provides the allocating one-byte constructor `byte_text`;
`std.proto.websocket` implements SHA-1 and base64 in pure source; and
`std.proto.codec` encodes fixed-width words and LEB128 varints over the Bytes
primitives.

Byte constructor evidence:

- [THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md) row `byte_text`
  fixes the operand and result shapes and the `some(t)`/`none` semantics for
  `0 <= n <= 255`; the artifact records 53 instruction kinds.
- [typeck builtins.rs](../../compiler/crates/typeck/src/builtins.rs)
  predeclares `byte_text` with `(Int, Allocator) -> Option<Text>` and marks
  the allocator parameter. The region tests
  `byte_text_accepts_in_region_and_returns_option_text` and
  `byte_text_outside_region_is_rejected` pass.
- [tir-lower lower.rs](../../compiler/crates/tir-lower/src/lower.rs) lowers
  `byte_text`; [TIR validate.rs](../../compiler/crates/tir/src/validate.rs)
  validates its shape; [LLVM emit.rs](../../compiler/crates/llvm/src/emit.rs)
  has `lower_byte_text` and dispatches the instruction. The LLVM primitive
  test `prim_tir_byte_text_some_and_none` passes, as do the five
  `prim_tir_bytes*` tests covering `bytes_from_text`, `text_from_bytes`,
  `bytes_eq`, `bytes_concat`, `bytes_get`, `bytes_len` and `bytes_slice`.
- [the type fixture](../../tests/type/positive/bytes_conversion_primitives/main.themis)
  type-checks `byte_text(65, heap)` and the Bytes conversions, and
  [tests/type/RESULTS.md](../../tests/type/RESULTS.md) records the fixture
  among the 104 passing fixtures.
- Standard-library modules use `byte_text` in the byte constructor path:
  `std.proto.websocket`, `std.proto.codec` and `std.crypto.random`.

SHA-1 and base64 evidence:

- [std/proto/websocket.themis](../../std/proto/websocket.themis) implements
  SHA-1 rounds and digest (`sha1_round`, `sha1_pad_byte`, `sha1_word`,
  `sha1_block`, `sha1_digest`, `state_byte`), base64 (`b64_char`,
  `b64_digest_from`) and the exported `ws_sha1_hex` and `ws_accept_key`
  functions. `ws_accept_key` concatenates the client key with the RFC 6455
  GUID `258EAFA5-E914-47DA-95CA-C5AB0DC85B11` and returns the base64 of the
  20-byte digest.
- The fixture
  [accept_and_frame_codec](../../tests/stdlib/modules/std.proto.websocket/positive/accept_and_frame_codec/driver.themis)
  checks the RFC 6455 example key to `s3pPLMBiTxaQ9kYGzzhZRbK+xOo=` and the
  RFC 3174 vectors for `abc`, the empty input and the two-block 56-byte
  message (`a9993e36...`, `da39a3ee...`, `84983e44...`); it also checks masked
  client frame bytes, unmasked server frames, frame decoding, the 16-bit
  extended length form and the negative parameter cases.
- `accept_and_frame_codec` and `upgrade_frame_loopback` pass in the tracked
  363 of 363 standard-library run, and the fresh suite re-run in the audit
  records the same result.

Codec encode evidence:

- [std/proto/codec.themis](../../std/proto/codec.themis) encodes each byte
  through `byte_text` plus `bytes_from_text` and appends through
  `bytes_concat`, with `encode_byte`, `encode_le`, `encode_be`,
  `varint_emit` and the exported `codec_encode_select`,
  `codec_encode_u64_le`, `codec_encode_u32_le`, `codec_encode_u16_le`,
  `codec_encode_i64_le`, `codec_encode_u64_be`, `codec_encode_u32_be`,
  `codec_encode_u16_be` and `codec_encode_varint` functions.
- The fixture
  [encode_roundtrip](../../tests/stdlib/modules/std.proto.codec/positive/encode_roundtrip/expected.json)
  checks byte-exact little-endian and big-endian words, selector bounds,
  `out_limit` and unsupported-selector failures (`STD-E-PRO-08` and
  `STD-E-PRO-03`), and LEB128 encodings for 0, 128, 300 and 2^63-1 with
  decode round trips. `encode_roundtrip`, `must_bounds` and
  `decode_roundtrip` pass in the 363 of 363 run.

Result: pass within the stated scope. The `byte_text` TIR boundary is
recorded in section 10.2.

## 4. Item PV-3: host read-back bytes (host-buffer convention)

Claim: receive, file-read, directory-name and DNS address bytes are
observable in module code through the ABI 0.5.0 host-buffer handles and the
`_themis_rt_buf_len`, `_themis_rt_buf_copy` and `_themis_rt_buf_release`
accessors.

Implementation evidence:

- [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) section 3.4 defines the
  host-buffer convention: a producer returns a positive handle below 2^32;
  the length is read with `_themis_rt_buf_len`; the bytes are copied with
  `_themis_rt_buf_copy` only when the target is at least the full length
  (no partial copy); the buffer is released with `_themis_rt_buf_release`.
  The producing rows are `_themis_rt_net_recv_bytes`,
  `_themis_rt_net_udp_recv_bytes`, `_themis_rt_fs_read_bytes`,
  `_themis_rt_fs_dir_name_bytes` and `_themis_rt_net_resolve_addr`.
- [host-runtime lib.rs](../../compiler/crates/host-runtime/src/lib.rs) has the
  `HostBufData` table entry, `insert_host_buf`, the portable `buf_len`,
  `buf_copy` and `buf_release` functions and the three C ABI wrappers. The
  copy path performs no partial copy; `buf_copy` returns the full length when
  the target is too small or when the pointer is 0; `buf_release` returns
  `-1` for an unknown or released handle; `finish_runtime` releases host
  buffers still live at finalization.
- [macos.rs](../../compiler/crates/host-runtime/src/macos.rs) allocates the
  host buffer from the explicit allocator handle in the network, file and
  directory producers; the address-formatting path allocates the formatted
  text through the default heap.
- The host bindings table maps the three accessors in 8 modules
  (`std.fs.dir`, `std.fs.file`, `std.http.server`, `std.net.dns`,
  `std.net.socket`, `std.net.tls`, `std.proto.http`,
  `std.proto.websocket`) and the producers in the modules listed above.
- [std/net/socket.themis](../../std/net/socket.themis),
  [std/net/tls.themis](../../std/net/tls.themis),
  [std/fs/file.themis](../../std/fs/file.themis),
  [std/fs/dir.themis](../../std/fs/dir.themis) and
  [std/net/dns.themis](../../std/net/dns.themis) bind the accessors and the
  producing symbols and expose the read-back APIs (`net_recv_bytes`,
  `tls_recv_bytes`, `file_read_into`, `dir_entry_name_into`,
  `dns_resolve_addr`).

Test evidence:

- `cargo test -p themis-host-runtime --test network_closure -- --test-threads=1`
  passes 14 tests including `host_buffer_len_copy_release_lifecycle`,
  `net_recv_bytes_eof_and_error_codes`,
  `net_udp_recv_bytes_returns_datagram_bytes`,
  `net_resolve_addr_formats_address_list`,
  `fs_read_bytes_returns_host_buffer_and_eof` and
  `fs_dir_name_bytes_returns_entry_name_bytes`. The lifecycle test checks the
  whole-value copy rule, the too-small target, the zero-pointer length query,
  release idempotence and the `-1` results for unknown or released handles.
- Standard-library fixtures `std.net.socket/positive/recv_bytes_loopback`,
  `std.net.tls/positive/verify_by_default_handshake`,
  `std.proto.websocket/positive/upgrade_frame_loopback`,
  `std.proto.http/positive/loopback_exchange`,
  `std.fs.dir/positive/dir_lifecycle`,
  `std.fs.file/positive/file_lifecycle` and
  `std.net.dns/positive/address_formatting` pass in the 363 of 363 run. The
  directory and file fixtures use `dir_entry_name_into` and
  `file_read_into`; the HTTP, TLS and WebSocket fixtures observe received
  bytes through the host-buffer APIs.

Result: pass within the stated scope. Residual limits are in section 10.3.

## 5. Item PV-4: thread and deadline task runtime

Claim: `themis_rt_task_spawn` submits the child body to the bounded
application task scheduler and the child runs on a pool worker or a helping
joiner, `themis_rt_task_join` waits and propagates the child status, and the
`themis_rt_task_set_deadline` setter with `themis_rt_task_checkpoint` exposes
deadline expiry to `std.sync.task`.

Implementation evidence:

- [host-runtime lib.rs](../../compiler/crates/host-runtime/src/lib.rs)
  implements `task_spawn` by submitting the child to the bounded worker-pool
  scheduler (`scheduler::submit`); the child runs on a pool worker or on a
  helping joiner that executes queued jobs while waiting. At the 0.3.0
  measurement the runtime spawned one OS thread per task; the bounded
  work-stealing pool landed after 0.3.0 (commits `035f87c` and `d30d838`),
  and automatic parallelization is not implemented. The child body runs
  under `std::panic::catch_unwind` so a panic becomes status `-2`.
  `task_join` waits on the shared completion cell (and may help execute queued
  jobs), so concurrent and repeated joins return the same status.
  `task_cancel` sets the cooperative token; `task_set_deadline` stores an
  absolute monotonic nanosecond deadline and replaces an earlier one;
  `task_checkpoint` returns `1` for a cancelled scope, else `2` when the clock
  reaches the deadline, else `0`.
- The C ABI wrappers are `themis_rt_task_spawn`, `themis_rt_task_join`,
  `themis_rt_task_cancel`, `themis_rt_task_checkpoint` and
  `themis_rt_task_set_deadline`. The ABI 0.5.0 rows `_themis_rt_task_spawn`,
  `_themis_rt_task_join`, `_themis_rt_task_cancel`,
  `_themis_rt_task_checkpoint` and `_themis_rt_task_set_deadline` define the
  signatures and the `0`/`1`/`2` checkpoint results.
- [std/sync/task.themis](../../std/sync/task.themis) binds the five task
  symbols and `themis_rt_clock_monotonic`, computes the deadline in
  `scope_open`, registers it with `_themis_rt_task_set_deadline`, and
  delegates scope expiry to the host `scope_checkpoint`. The module comment
  records that cancellation is cooperative and does not preempt a running
  child.

Test evidence:

- `cargo test -p themis-host-runtime --test host_runtime -- --test-threads=1`
  passes 53 tests including `task_children_execute_on_real_threads` (the
  child only observes the release flag set after spawn, so inline execution
  would time out),
  `task_join_waits_for_child_and_passes_env_ptr`,
  `task_join_is_safe_for_concurrent_joiners`,
  `task_child_panic_is_reported_as_failure_status`,
  `task_checkpoint_and_cancel_state_machine`,
  `task_deadline_setter_expires_at_checkpoint`,
  `task_child_observes_cancellation_and_deadline` and
  `task_spawn_on_cancelled_scope_is_refused`.
- Standard-library fixtures `std.sync.task/positive/scope_lifecycle`
  (deadline registered with the host setter; child runs on a host thread and
  joins), `std.sync.task/negative/scope_timeout` (deadline-expired
  checkpoint), `std.sync.task/negative/child_failed` and
  `std.sync.task/negative/checkpoint_cancelled` pass in the 363 of 363 run.

Result: pass within the stated scope. Residual limits are in section 10.4.

## 6. Item PV-5: capability class query

Claim: `themis_rt_capability_class` returns the closed class tag of a live
capability handle and `std.agent.policy`/`std.agent.tool` observe it to refuse
a policy class mismatch.

Implementation evidence:

- [host-runtime lib.rs](../../compiler/crates/host-runtime/src/lib.rs)
  implements `capability_class`: a live capability returns `1` for
  `filesystem`, `2` for `network`, `3` for `process_control`, `4` for `ffi`,
  `5` for `device` and `0` for any other class; a handle that is not live
  returns `-1`. `capability_revoke` removes the handle, so a revoked handle
  observes `-1`. The C ABI wrapper is `themis_rt_capability_class`.
- ABI 0.5.0 row `_themis_rt_capability_class` fixes the closed tags `0` to
  `5` and the `-1` result for a zero, unknown or non-capability handle.
- The host bindings table maps `rt_capability_class_raw` to
  `themis_rt_capability_class` in `std.agent.policy` and `std.agent.tool`.
  [std/agent/policy.themis](../../std/agent/policy.themis) and
  [std/agent/tool.themis](../../std/agent/tool.themis) compare
  `rt_capability_class_raw()` with the policy `class_tag` and return
  `STD-E-AGT-08` on a class or rights mismatch.

Test evidence:

- `cargo test -p themis-host-runtime --test host_runtime -- --test-threads=1`
  passes 53 tests including
  `capability_class_reports_closed_class_tags_and_liveness`,
  `capability_check_evaluates_rights_masks`,
  `capability_revoke_marks_handles_dead_and_is_idempotent` and
  `capability_derive_narrows_rights_and_refuses_widening_and_non_attenuable`.
  The class test asserts tags 1 to 5, tag 0 for generic, `-1` for handle 0
  and an unknown handle, and `-1` after release.
- Standard-library fixtures `std.agent.policy/negative/class_mismatch_denied`,
  `std.agent.policy/negative/policy_check_denied`,
  `std.agent.policy/positive/policy_eval_allow`,
  `std.agent.tool/negative/class_mismatch_denied` and
  `std.agent.tool/negative/policy_denied` pass in the 363 of 363 run.

Result: pass within the stated scope. Residual limits are in section 10.5.

## 7. Item PV-6: capability_derive lowering

Claim: the source `attenuate` expression lowers to TIR `capability_derive`
with the parent, capability and rights, and then to the ABI call
`themis_rt_capability_derive(parent, rights_mask)`; widening and
non-attenuable classes are refused statically and at runtime.

Implementation evidence:

- The type checker handles `attenuate` in
  [typeck capability.rs](../../compiler/crates/typeck/src/capability.rs)
  (`handle_attenuate`) and [typeck expr.rs](../../compiler/crates/typeck/src/expr.rs)
  (the parent must be a capability value). It rejects duplicate or moved
  parents, widening, non-attenuable classes and a `requires` right the value
  does not hold (`CAP-RIGHT-ABSENT`); the tests in
  [tests_b7.rs](../../compiler/crates/typeck/src/tests_b7.rs) and
  [tests_wp27.rs](../../compiler/crates/typeck/src/tests_wp27.rs) cover those
  paths.
- [tir-lower lower.rs](../../compiler/crates/tir-lower/src/lower.rs) lowers
  `TypedExprExt::Attenuate` to a `capability_derive` instruction with
  `parent`, `capability` and `rights`; the test
  `capability_class_grant_audit_and_attenuate_round_trip` in
  [tir-lower tests.rs](../../compiler/crates/tir-lower/src/tests.rs) asserts
  the instruction is present.
- [THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md) rows
  `capability_derive` and `capability_revoke` define the shapes;
  `capability_derive` represents `attenuate NAME { rights }`, and the
  `capability_revoke` row records that there is no source `revoke` operator.
  [TIR validate.rs](../../compiler/crates/tir/src/validate.rs) validates
  `capability_derive` (capability parent, matching capability type, non-empty
  unique closed rights) and `capability_revoke`.
- The `TIR-42` fixture
  ([spec/tir/fixtures/TIR-42.json](../../spec/tir/fixtures/TIR-42.json))
  carries a network-class grant, `capability_grant`, a `capability_derive`
  with rights `read` and `call`, and a `capability_revoke`; the TIR suite
  records 46 of 46 fixtures passing.
- [LLVM emit.rs](../../compiler/crates/llvm/src/emit.rs) lowers
  `capability_derive` in `lower_capability_derive` to
  `call i64 @themis_rt_capability_derive(i64 <parent>, i64 <mask>)`, with
  `read = 1`, `write = 2`, `call = 4` and `attenuate = 8`, and declares the
  symbol. `lower_capability_revoke` emits
  `call i32 @themis_rt_capability_revoke(i64 <value>)`.
- [host-runtime lib.rs](../../compiler/crates/host-runtime/src/lib.rs)
  implements `capability_derive`: a fresh handle of the same class and audit
  marker, a refused widening request, a refused empty or out-of-set mask, and
  a refused non-attenuable class (`process_control`, `ffi`, `device`); the
  parent stays live. The C ABI wrapper is
  `themis_rt_capability_derive`.

Test evidence:

- `cargo test -p themis-typeck attenuat` passes 6 tests:
  `positive_attenuation_rights_subset`, `positive_attenuation_full_rights`,
  `positive_attenuation_inferred_type`,
  `negative_attenuation_widened_rights`,
  `negative_attenuation_non_attenuable_class` and
  `negative_attenuation_parent_moved`.
- `cargo test -p themis-typeck requires_static_right_check` passes 2 tests
  covering the static refusal and the accepted case for `requires`.
- `cargo test -p themis-tir-lower capability_class_grant_audit_and_attenuate_round_trip`
  passes 1 test.
- `cargo test -p themis-llvm test_capability_derive_and_revoke_lowering_and_runtime`
  passes 1 test. It builds a library object and asserts the assembly contains
  `bl _themis_rt_capability_derive` and no revoke; it then builds an
  executable from canonical TIR with `capability_revoke` injected between two
  capability checks, asserts the assembly contains both calls, and runs the
  executable: exit status 0 means the first check observed the live derived
  handle and the second observed the revoked handle.
- `cargo test -p themis-host-runtime --test host_runtime -- --test-threads=1`
  includes the passing runtime test
  `capability_derive_narrows_rights_and_refuses_widening_and_non_attenuable`.
- Standard-library fixtures `std.agent.policy/positive/attenuated_rights_allowed`,
  `std.agent.policy/negative/attenuated_rights_denied`,
  `std.agent.tool/positive/attenuated_rights_allowed`,
  `std.agent.tool/negative/attenuated_rights_denied`,
  `std.fs.file/capability/attenuated_read_only_write` and
  `std.fs.file/negative/attenuated_write_denied` pass in the 363 of 363 run.

Result: pass within the stated scope. The source-level `attenuate` lowering and
runtime revocation remain as verified. Release set 0.3.0 also implements
automatic lexical `capability_revoke`: it is emitted only for straight-line
non-composite `attenuate`-derived handles at function, region, task or `scope`
exit after pending joins, while returned or forwarded handles, capability-typed
call results, branch-derived handles, handles embedded in or extracted through
composites and provisioned root grants remain live for program lifetime and
outside automatic ownership tracking (section 10.6).

## 8. Item PV-7: process-isolated native executable bridge

Claim: `themis-runtime` executes native machine code only by spawning a
`themis-build` executable as a child process and mapping its exit status; the
crate is `#![forbid(unsafe_code)]`, std-only and contains no in-process
`dlopen`/FFI loader.

Implementation evidence:

- [runtime lib.rs](../../compiler/crates/runtime/src/lib.rs) begins with
  `#![forbid(unsafe_code)]`. The runtime crate depends only on the local path
  crates `themis-bytecode` and `themis-vm`
  ([Cargo.toml](../../compiler/crates/runtime/Cargo.toml)); it has no build
  script and no registry dependency.
- The audit removes Rust comments and the crate `forbid` attribute from the
  five `src/**/*.rs` files and scans for `unsafe`, `dlopen`, `dlsym`,
  `dlclose`, `libloading`, `extern "C"`, `extern "system"` and
  `std::mem::transmute`. No occurrence remains in code.
- [evolution.rs](../../compiler/crates/runtime/src/evolution.rs) defines
  `NativeFunction::Executable(NativeExecutable)` and
  `execute_native_executable`: it rejects any symbol with arguments
  (`REVO-ERR-VM`), creates `Command::new(&executable.program)` directly (no
  shell), sets stdin to `Stdio::null()`, runs the program, maps a normal exit
  status to `Value::I64` and maps a spawn failure or signal termination to
  `REVO-ERR-VM`. The module comment records the process-isolated
  machine-code bridge and that in-process `dlopen`/FFI is outside the
  runtime's boundary.
- [THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md) item 8
  records the DECIDED machine-code boundary: no `dlopen`/FFI, no JIT, no
  in-process symbol binding; an executable-backed symbol must be a nullary
  `i64` entry point; the runtime spawns the executable directly (no shell) and
  maps its exit status. The specification also states the lifting condition
  (a safe host-owned loader API or a launcher protocol emitted by the native
  toolchain).
- [the runtime-evolution README](../../tests/runtime-evolution/README.md)
  states that `themis-runtime` is std-only and `#![forbid(unsafe_code)]`, and
  [README.md](../../README.md) records the process-isolated native executable
  bridge as a declared limitation.

Test evidence:

- `cargo test -p themis-runtime --test native_exec -- --nocapture` passes 2
  tests and prints no skip message. The test builds three real Mach-O
  executables with `themis-build` (`g1`, `g2`, `g3`), runs each directly and
  checks the exit status, loads them through `EvolutionRuntime` and observes
  `Value::I64(1)`, `Value::I64(2)` and `Value::I64(3)`, keeps a live frame
  pinned to `g1` across a replacement, checks the reachability report and
  blocks unload with `REV-E-REACHABLE`, unloads after release and quiesce,
  rolls back to `g2` and executes it, and validates the evidence shape. The
  companion test decodes the module metadata and export symbol of a real
  `themis-build --lib` object.
- `cargo test -p themis-runtime --test stage_f -- --test-threads=1` passes 51
  tests including `native_executable_bridge_maps_exit_status`,
  `native_executable_bridge_requires_nullary_i64_symbol`,
  `native_generation_lifecycle_replace_rollback_unload` and
  `native_host_symbol_runs_and_enforces_signature`.
- The tracked runtime-evolution suite records 58 of 58 cases passing; C58
  passes 17 checks including "LLVM-generated Mach-O executable for
  qa.native.exec@g1 exits with 1", "real LLVM-built native generation @g1
  loads and executes through the executable bridge", "rollback switches
  dispatch to the @g2 native executable and executes it", "spec records the
  DECIDED in-process boundary and the native executable bridge" and "crate
  integration test covers LLVM-generated native execution". The audit re-ran
  the suite and recorded the same result with the tracked result files
  unchanged.

Result: pass within the stated scope. Residual limits are in section 10.7.

## 9. Check manifest and reproduction

Every claim maps to three evidence classes: source facts, tracked conformance
artifacts and targeted tests. The runner records each check by name, kind,
result and detail:

| Layer | What it checks | Recorded by |
|---|---|---|
| Baseline | ABI 0.5.0 61 symbols, host bindings 137 at 0.5.0, stdlib 363 of 363, runtime-evolution 58 of 58, fresh suite runs | `tests/post-v1/RESULTS.json` `baseline_checks` |
| Source | required tokens in the implementation, specification, module and fixture files | item checks of kind `source` and `absence` |
| Artifact | closed JSON facts, fixture outcomes, host-binding pairs, TIR-42 contents, C58 checks | item checks of kind `artifact` |
| Test | 15 targeted cargo runs (164 tests), 2 conformance suite re-runs | `cargo_runs` and `suite_runs` |

Replay commands:

```text
python3 tests/post-v1/run_post_v1_suite.py
python3 tests/post-v1/run_post_v1_suite.py --with-suites
python3 tests/post-v1/run_post_v1_suite.py --no-cargo
python3 tests/post-v1/run_post_v1_suite.py --self-test
```

The default run executes the targeted cargo tests and reads the tracked
conformance artifacts. `--with-suites` re-runs
`tests/stdlib/run_stdlib_suite.py --json` (which writes no report file) and
`tests/runtime-evolution/run_runtime_evolution_suite.py`, then restores the
runtime-evolution tracked result files to their pre-run bytes and requires
the fresh run to match them. `--no-cargo` records the cargo checks as
skipped and is not a passing audit. `--json` prints `RESULTS.json` without
writing a file.

## 10. Residual limits and open items

The audit found no gap in the seven claims. The following limits remain
recorded in the specifications and results; they bound the claims and are not
closed by this audit.

### 10.1 TLS provider limits

- TLS 1.2 is fixed for both sides; no TLS 1.3, ALPN or session-resumption
  parameter is exposed.
- Verification uses the supplied anchors only; a chain that needs a system
  root is rejected with `STD-E-NET-07`.
- The provider is compiled for macOS Apple Silicon arm64 only; other targets
  return `-8`.
- The server identity accepts RSA (PKCS#1 or PKCS#8) and P-256 EC (SEC1 or
  PKCS#8) PEM keys.
- The resolver and address formatter return at most the eight-address cap;
  UDP does not expose a sender address.

### 10.2 byte constructor and digest limits

- `byte_text` is outside the declared `DB-1.0` three-path
  (reference/VM/native) agreement subset; `tests/native/RESULTS.md` records
  that it and the other 0.0.8 text/bytes primitives remain outside `DB-1.0`.
  `byte_text` is covered by TIR and type-checker tests, LLVM primitive tests
  and the natively built standard-library fixtures.
- SHA-1 in `std.proto.websocket` is bounded to inputs of at most 119 bytes
  (at most two 64-byte blocks); the WebSocket decoder accepts payloads up to
  256 bytes; the 64-bit length form returns `STD-E-PRO-03`.
- SHA-1 and base64 for the WebSocket accept key are pure-source operations;
  the TLS-record cryptography is provided by macOS Security.framework and
  `std.crypto.digest` provides SHA-256 and HMAC-SHA-256.

### 10.3 host-buffer limits

- The convention copies the whole value only. A target buffer smaller than
  the host buffer returns the full length and copies nothing; there is no
  partial copy.
- Host-buffer handles are table handles below 2^32 and are released
  explicitly or at `_themis_rt_fini`.
- UDP datagram bytes are observable; the sender address is not.

### 10.4 task runtime limits

- Cancellation and deadline expiry are cooperative: the host checks them at
  `themis_rt_task_checkpoint` and at host-operation checkpoints and does not
  preempt a running child.
- The deadline is an absolute monotonic nanosecond instant on a positive task
  scope; it replaces an earlier deadline.
- A child panic is reported at join as status `-2`; a failing child does not
  cancel siblings.

### 10.5 capability class query limits

- The class tag is observed only for a live handle at runtime; a revoked
  handle returns `-1`.
- The source binding exists in `std.agent.policy` and `std.agent.tool`;
  other standard-library modules use capability-gated host operations rather
  than binding the class query.

### 10.6 capability_derive and capability_revoke limits

- There is no source `revoke` operator. The TIR schema records that fact, and
  the LLVM build test injects a `capability_revoke` instruction into canonical
  TIR to exercise the lowering and runtime revocation. Automatic lexical
  `capability_revoke` emission is compiler-generated, not a source construct.
- Automatic lexical `capability_revoke` applies only to straight-line
  non-composite handles derived by `attenuate`/`capability_derive` at function,
  region, task or `scope` statement exit after pending joins. Handles returned
  or forwarded through calls, capability-typed call results, handles derived in
  `if`/`match` branches, handles embedded in or extracted through composites
  (record, `Option`, tuple or composite call result), and provisioned root
  grants are left live and are outside automatic ownership tracking for program
  lifetime. The policy is conservative and sound: an escaping handle is kept
  live rather than revoked.
- The parent handle stays live at the host after derivation; the source
  linear rule consumes the parent binding.
- The boundary-grant carrier for the Agent SDK grant-parameter APIs and the
  absence of a distinct runtime capability value representation remain recorded
  limits; automatic lexical revocation does not change them.

### 10.7 native bridge limits

- The executable entry point is a nullary `themis_main () -> i64` only;
  multi-export units, argument-passing entry points and in-process symbol
  binding are not supported by the bridge.
- The OS truncates the exit status to 0..=255 on Unix and the bridge exposes
  it verbatim; a spawn failure or signal termination is `REVO-ERR-VM`.
- L4 bytecode continues to execute on the verified VM.
- Lifting the machine-code boundary requires a safe host-owned loader API or
  a launcher protocol emitted by the native toolchain; this is the DECIDED
  limitation of THEMIS-REVEVO-001 section 9.3 item 8.

### 10.8 Audit scope limits

- The audit re-ran the targeted cargo tests, the standard-library suite and
  the runtime-evolution suite. It did not re-run the verifier suite,
  translator suite, mutation campaign, native suite, preservation suite or
  benchmark suite; their records remain as published in their own
  `RESULTS.md` and gate records.
- The audit verifies the seven closure claims at the measured revision. It
  makes no claim about releases or revisions other than the measured one.


## 11. Post-0.3.0 release-set 0.4.0 status

Sections 1 to 10 above remain the measured release-set 0.3.0 closure audit
(measured revision `2109ea5d...`; the PV-4 claim wording is updated to the
current pool execution model as noted in section 5). This section records the
additive post-0.3.0 increments included in release set 0.4.0; release set 0.4.0
is finalized (2 January 2027) and none of these is a new gate re-record.

- **ABI and host bindings.** THEMIS-ABI-001 0.6.0 with 69 closed host runtime
  symbols and 149 bindings in `std/host-bindings.json` schema 0.0.2, replacing
  the 0.5.0 / 61-symbol / 137-binding figures in section 1. The current
  consumed TIR pin is the V1 no-import emission 0.0.9 within the accepted
  0.0.7-0.0.10 window; the additive 0.0.10 external-reference constructs
  (`module.imports`, external `module_id` named types, `dispatch_external`)
  are outside the ABI record literals, and the published surface is 22 type
  kinds / 54 instruction kinds (53 in the consumed 0.0.9 tuple). The additive
  symbols are four direct-into reads, `_themis_rt_alloc_checked` and three
  output-sink symbols bound only to `selfhost.compiler`.
- **Preservation contract.** THEMIS-PRES-001 is published as PATCH 0.0.6
  (2 January 2027): `DB-1.0`, TIR consumed 0.0.9 and bytecode consumed 0.0.2;
  the consumed TIR tuple must be in the accepted 0.0.7-0.0.10 window and equal
  the current V1 no-import emission tuple 0.0.9, and the additive 0.0.10
  external-reference constructs are outside `DB-1.0`. The three seed manifests
  and their hashes are unchanged. This corrects the THEMIS-PRES-001 §8.1
  version-field table and §8.2 consumed-version rule.
- **Runtime resources and task scheduler.** The `themis-run` wrapper (R0) and
  native R1 memory quota (budget/ledger, checked allocator, implicit
  fail-fast exit 70, `THEMIS_RESOURCE_*`, five stdlib allocator rebindings)
  are recorded by `tests/runtime-resources` (`ALL 26 CHECKS PASS`). R2 adds
  native CPU budget/rate and task/thread admission (exit 71 with
  `RES-E-CPU-BUDGET`, 50 ms monitor, cooperative rate throttle, live-task and
  thread caps) and landed at `363eb07`; `cargo test -p themis-host-runtime`
  records 136 passing tests including 12 `resource_limits` tests. Tasks run on
  a bounded worker pool or helping joiner with work stealing; automatic
  parallelization is not implemented, and the post-V1 detached-task runtime
  remains real-OS-thread-per-task. VM/post/dist enforcement, runtime-side
  memory-pressure/swap checks and low-cap stress remain R3.
- **Module imports.** Stage 2a interface hashes/pins, stage 2b additive TIR
  0.0.10 and per-module TIR, and stage 2c per-module objects, deterministic
  link, link verifier and `themis.build_plan.v1` are landed (stage 2c at
  `e75659d`); stage 3a (`bff4c2a`) adds per-module checking against provider
  interfaces and a broadened separate surface; `tests/imports` records 43 of
  43 cases. Merged lowering remains the default and `--separate` is an opt-in
  prototype; type checking still uses the merged module, and per-module
  checking, full separate compilation, a runtime loader and package
  integration are not claimed. ABI 0.6.0 direct-into
  reads and the zero-copy suite (12 of 12 fixtures, no host-buffer allocation
  or copy on the declared paths) are recorded separately; this is not a
  general zero-copy claim.
- **Self-hosted compiler.** THEMIS-SELFHOST-001 0.5.0; canonical suite 447 of
  447 checks (105 SB-0.1 + 340 full-language corpus + 1 generator check + 1
  gate), full-language corpus 340 of 340, R6 checker acceptance 40 of 40 (6
  positive, 34 negative) on stage1 and stage2; Option A fragment generation
  with a `--check` gate in both runners; `--jobs`/`--memory-limit` resource
  flags. Records remain dirty-tree working records at `c2818d63...` (canonical)
  and `86cbf8cf...` (corpus); no clean-tree refresh was performed. R6.6
  traits/impls/generics/coherence, full registered-diagnostics parity and TIR
  spans/source maps remain open; no full V1 self-hosting claim.
- **Self-contained compiler.** The strict Tier A0/A1 target and R9.0-R9.7 plan
  are design records, not an implemented compiler. The S2/S3 spike at
  `38c032b` and `377bae8` emits a 16,640-byte signed arm64 Mach-O directly from
  Themis in template mode (sha256 `54b6982b...`) and TIR constant-return mode
  (`emit_tir_program`; sha256 `833e293d...`); the independent R9 audit toolkit
  at `d7942eb` (`scripts/audit-selfcontained.py`, `tests/selfcontained-audit/`)
  records self-tests 45/45, both targets PASS and the seed emitter/generator
  boundary FAIL with 32 errors because the generator still uses the C driver,
  Rust host runtime, stage0 `themis-build` and clang. The emitter is not a
  general source compiler (stage0 still produces the TIR input); `C1`/`C2`/`C3`
  fixed-point evidence does not exist; R9.0-R9.7 are not implemented and the
  released compiler still depends on stage0, LLVM/clang, the C launcher and the
  Rust host runtime. No self-contained compiler or self-hosting claim is made.
- **Post-V1 closure suite (0.4.0 refresh).** The `tests/post-v1` evidence
  pins and source/artifact checks were refreshed for release set 0.4.0. The
  baseline now asserts THEMIS-ABI-001 0.6.0 with 69 closed host runtime
  symbols (28 named target symbols including the 0.6.0 direct-into, checked
  allocation and output-sink additions), 149 host bindings,
  THEMIS-STDLIB-001 0.0.9 with 367 of 367 fixtures and 69 ABI symbols, and
  runtime-evolution 58 of 58. PV-4 now asserts the bounded worker pool,
  per-worker deques, work stealing and target-first join helping in
  `scheduler.rs`, the `scheduler::submit`/`scheduler::join` path in `lib.rs`,
  and the "pool worker or helping joiner" wording in `std.sync.task`,
  `std.http.server`, this record and the scheduler design; it keeps the
  deadline, cancel, cooperative-checkpoint and panic-to-status assertions.
  PV-2/PV-6 assert the published TIR 0.0.10 schema (54 instruction kinds) as
  the additive MINOR extension of 0.0.9: `byte_text` remains in the schema,
  the compatibility window accepts 0.0.7 to 0.0.10, the TIR suite records 61
  of 61 fixtures (`ALL 61 FIXTURES PASS`) with V1 no-import emission kept at
  0.0.9 and import-using TIR on 0.0.10, and TIR-42 remains a 0.0.9 V1
  emission-tuple fixture. The refreshed run records 7 of 7 items and 99 of 99
  checks (4 baseline, 11 PV-1, 17 PV-2, 13 PV-3, 10 PV-4, 9 PV-5, 21 PV-6 and
  14 PV-7 checks), 15 targeted cargo runs with 164 passing tests, 0 gaps and 0
  failed checks; `tests/post-v1/RESULTS.json` and `RESULTS.md` hold the
  measured revision, working-tree state and evidence digest. The measured
  artifact and check-count statements in sections 1 to 10 remain the 0.3.0
  measured audit (ABI 0.5.0 / 61 symbols / 137 bindings, stdlib 0.0.8 / 363
  fixtures, TIR 0.0.9 and the 0.3.0 measured revision).
- **Release set 0.4.0 status.** Release set 0.4.0 is finalized
  (2 January 2027); the annotated tag `v0.4.0` and GitHub release are created
  by the maintainer from this release commit. GATE-16 remains the 0.3.0 record
  at revision `5e0b7e6370dbee59295868286e095ae80abc1324`. Final release-engine
  evidence at source revision `a354fa3`: conformance 36 of 36 suites passed,
  0 failed, 1017.2 s total; `cargo test --workspace --no-fail-fast` 2203
  passed, 0 failed, 0 ignored across 170 test binaries. E14 mutation campaign
  clean at `e2039a1`: 129 generated / 129 killed / 0 survived / 0 equivalent,
  125/125 declared rules, 298859 ms (verifier 150578, TCTL 87883, claim mapping
  60380), report SHA-256
  `cc5e49a897bdfe28f3cdfbbad3dd94474954ef62b352dad237a76f68466a6282`.
  `cargo fmt --all --check` is not clean on several new files (formatting
  residual declared; no formatting-clean claim). TIR 0.0.10 is published
  (54 instruction kinds; 96 fixture files; V1 no-import emission remains
  0.0.9); the verifier suite is 39 cases / 352 checks; the refreshed post-V1
  closure suite is recorded in `tests/post-v1/RESULTS.*`; the recorded
  performance baseline is non-normative. THEMIS-ABI-001 0.6.0 records the
  current consumed TIR pin 0.0.9 within the accepted 0.0.7-0.0.10 window
  (54 published kinds, 53 consumed; 0.0.10 external constructs outside the ABI
  record literals); THEMIS-PRES-001 0.0.6 is a PATCH (DB-1.0, TIR consumed
  0.0.9, bytecode 0.0.2, seeds unchanged). The 0.3.0 `cargo test` total (1995
  passing across 143 test binaries) and E14 mutation report SHA-256
  `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa` remain
  historical. The independent 0.4.0 audit addendum is recorded in section 10 of
  [post-v1-audit.md](post-v1-audit.md) (commit `6c45e91`; no blocking finding).
  No new release version beyond 0.4.0 is set; the next release version remains
  undecided.

## 12. Post-0.4.0 release-set 0.5.0 status

Sections 1 to 10 remain the measured release-set 0.3.0 audit; section 11 records the
release-set 0.4.0 status and remains history. This section records the additive
post-0.4.0 increments included in release set 0.5.0. Release set 0.5.0 is finalized
(2 January 2027); no new gate, work package or decision record is created.

- **Package-aware build driver and build plan v2.** `themis-build --workspace`
  consumes the canonical package module table (schema 1.0/1.1) with
  `--lock`/`--store`/`--root-dir`, checks module header IDs against the table, and
  emits `themis.build_plan.v2` with root manifest/content hashes, lock and
  module-table hashes, package records, module package/table bindings and extracted
  interface/import hashes (`c258d9a`). The v1 plan remains unchanged for
  prototype-manifest and directory-scan workspaces. `tests/imports` records 50 of 50
  cases (11 positive, 37 negative and 2 legacy) and `tests/packages` 66 of 66 cases
  (including 10 driver cases); THEMIS-PKG-001 0.1.1 PATCH records the driver
  integration with unchanged manifest/module-table record schemas. Limits: not build
  provenance (no binding of plan/table/interface/object digests); no object digests in
  the plan; no package fields in per-module TIR/object metadata or link-verifier
  checks; data-only packages are omitted from plan `packages`; schema 1.1 module
  entries carry no interface pins; `themis-interface workspace` does not consume the
  table; merged lowering remains the default; no runtime loader; `--separate` keeps
  its export subset and `--lib --separate` remains unsupported.
- **R9 syscall target runtime and Themis-owned driver.** The Mach-O emitter now
  produces a syscall-only target runtime core (startup/argv, `write`, `exit`, `mmap`
  allocator, `Text` concatenation, `rt_*` reserved calls) and a broader TIR subset;
  TIR-mode images are 66,560 bytes (template mode 16,640 bytes). `tests/selfcontained`
  records 13 target cases (12 TIR targets + 1 fail-closed unsupported), 13 audited
  artifacts PASS (12 TIR-mode at 66,560 bytes + 1 template at 16,640 bytes) and 12
  target hashes; the Themis-owned driver (`driver_fragment.themis` plus
  entry/runtime assembly; `themis-driver` 477,088 bytes) passes 13 driver cases (12
  audited artifacts) with 12 outputs byte-identical to the C-harness path (`ca00452`). The R9 chain verifier
  (`2d27957`) records 24/24 mock self-tests only; its real run fails closed with
  `COMPILE-FAIL`. Limits: the driver is stage0/clang-built with `libSystem` and is
  not a Tier A0 target; no `compile <source> -o` CLI, no C1/C2/C3 fixed point, no
  clean-env compile path or clean VM; R9.0-R9.7 remain unimplemented and no
  self-contained compiler claim is made.
- **Runtime R3 memory accounting.** VM module/frame/environment/value accounting
  exits 70 (`RES-E-MEMORY-QUOTA`); post environment/frame/value accounting exits 70;
  dist request/result payload accounting maps overrun to `DIST-ERR-RESOURCE` with the
  node alive; host-runtime adds memory-pressure/swap sampling at task checkpoints and
  `try_reserve` for argument/environment copies and handle-table growth (`ff04900`).
  `cargo test -p themis-host-runtime` records 152 passing tests; VM/post/dist record
  35/23/49 crate tests. Remaining gaps: exact per-allocation tracking, post
  replay/task/report JSON, dist parsed buffers and temporary expressions,
  per-invocation overrides/records, real pressure tests and low-cap soak.
- **Optimized host-runtime archive and performance.** Production archives build with
  `-C opt-level=2 -C codegen-units=1`; in the recorded environment the archive was
  repeat-build byte-identical for the fixed basename (archive bytes can vary across
  build environments; 19,663,496 vs 19,663,504 bytes observed; no absolute
  cross-environment identity claim), exports the same 69 ABI 0.6.0 symbols and
  shrank from 21,457,168 to 19,663,496 bytes in the recorded environment; `tests/runtime-perf` records 24/24 deterministic checks; the non-normative
  baseline at clean `a6963c1` records archive-linked scheduler 1.26x, fallback fs
  1.56x, TCP 1.17x, TLS 1.05x, direct fs 1.07x and allocator churn 2.0x, with
  selfhost stage1 compile 13.23 s → 11.85 s and byte-identical TIR `adfd1b66...`.
  `tests/native` records 147/147 with 65 executable hash pins refreshed at `a6a24bf`;
  `lto=fat` is measured but not adopted; PGO/SIMD/async/exec-bridge are investigation
  only and the baseline is non-normative.
- **Selfhost R6.6.** THEMIS-SELFHOST-001 0.6.0 adds the bounded R6.6
  traits/impls/coherence and generic-inference slice (`b84a745`); typecheck corpus
  59/59 (9 positive, 50 negative; 36 distinct codes; 5 build/run, 4 check-only) on
  stage1 and stage2. Clean records: canonical 447/447 at `f9b935e` (`RESULTS`
  committed `0ae29f0`), corpus 340/340 at `b4e198f` (`RESULTS` committed `87dc24e`),
  workspace 16/16 at `0ae29f0` (`RESULTS` committed `b4e198f`); 7 fragments
  369,295 bytes sha256 `7f3dba60...`; fixed point TIR 24,810,615 bytes sha256
  `af024902...` and object sha256 `dcbc015e...`. `COH-ORPHAN`, `COH-GEN-OVERLAP`,
  trait/impl method bodies, generic record/enum types, diagnostic-text/exact-span
  parity, full registered-diagnostics parity, TIR spans/source maps and full checker
  acceptance on the compiler source remain open; no full V1 self-hosting claim.
- **TCB, mutation and final verification.** The three design and three seed TCB
  manifests are refreshed for the changed LLVM driver source (`c258d9a`; LLVM digest
  `0eac7bc4...`). E14 mutation is clean at measured revision `a6a24bf` (report commit
  `f9b935e`): 129/129/0/0, 125/125 rules, 275856 ms (132592/85432/57814), report
  SHA-256 `f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6`;
  DR-ASR-D15 revision 3 is re-anchored and THEMIS-POLICY-001 remains 0.0.6
  (release-set pin 0.5.0 candidate). Final release-engine evidence at `a6a24bf`:
  conformance 37/37 suites passed, 0 failed, 1028.8 s; `cargo test --workspace
  --no-fail-fast` 2217 passed, 0 failed, 0 ignored across 172 test binaries;
  `cargo fmt --all --check` is not clean on several new files (formatting residual
  declared; no formatting-clean claim). Release set 0.5.0 is finalized; the
  annotated tag `v0.5.0` and GitHub release are created by the maintainer from this
  release commit. The independent 0.4.0 audit addendum remains recorded in section 10
  of [post-v1-audit.md](post-v1-audit.md); the independent 0.5.0 audit addendum is
  recorded in section 11 (commit `3b4bb4b`; audited release commit `1b28e63`;
  verification source `a6a24bf`; mutation `a6a24bf`; no blocking finding; limits
  declared); no pending audit addendum remains. No new release version beyond 0.5.0
  is set; the next release version remains undecided.

## 13. Post-0.5.0 release-set 0.6.0 status

Sections 1 to 10 remain the measured release-set 0.3.0 audit; section 11 records
the release-set 0.4.0 status and section 12 the release-set 0.5.0 status; both
remain history. This section records the additive post-0.5.0 increments included
in release set 0.6.0. Release set 0.6.0 is finalized (2 January 2027); no new
gate, work package or decision record is created.

- **Selfhost 0.7.0 — R6.6 continuation.** THEMIS-SELFHOST-001 0.7.0 adds
  multi-module bundle mode/`COH-ORPHAN`, cross-module `COH-OVERLAP` and
  `TYP-IMPL-SIGNATURE-MISMATCH`, trait/impl method-body checks, generic nominal
  record/enum declarations with type arguments/arity/instantiation, a structural
  field-unification fix and pattern/exhaustiveness accumulation. Typecheck corpus
  81/81 (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 built+ran,
  11 check-only) on stage0 and selfhost stage1/stage2. Option A 7 fragments,
  385,620 bytes sha256 `368c66d8...`; fixed point TIR 25,480,539 bytes sha256
  `4b6c87a6...` and object 14,476,520 bytes sha256 `d14f5702...`; stage1 lowered
  TIR `d1b3398e...` (24,752,691 bytes), stage1 object `b40a2cea...`. Clean records:
  canonical 447/447 at `ab1bddb` (`RESULTS` committed `8c9c584`), corpus 340/340 at
  `97067b4` (`RESULTS` committed `c9c4770`), workspace 16/16 at `8c9c584`
  (`RESULTS` committed `97067b4`). Limits: `COH-GEN-OVERLAP`, monomorphization
  caps/const-evaluation budgets, diagnostic-text/exact-span parity, full
  registered-diagnostics parity, TIR spans/source maps and cross-module duplicate
  names/imports/interface tables remain open; no full V1 self-hosting claim.
- **R9 C0 source-subset compiler CLI and compile-only chain.** `selfhost/selfcontained/frontend.themis`
  fronts `themis.selfcontained_source.v1`; `themis-driver compile <source.themis> -o
  <output.macho>` emits 66,560-byte Tier A0 signed targets. `run_source_test.py`
  records 15 source cases (14 audited targets + 1 fail-closed record), clean-env
  compile/run and 0 source findings; driver 751,328 bytes sha256 `1f45392f...`.
  `run_selfcontained_chain.py --compile-only` records C0→C1 compile and audit PASS
  with `chain.complete=false`; the full chain exits 1 at C1→C2 `COMPILE-FAIL`
  because C1 is the hello application. Chain mock self-test 25/25. Limits: C0 is a
  stage0/clang-built `libSystem` bootstrap tool; no C1/C2/C3 fixed point,
  clean-env compiler self-compile or clean VM; R9.0-R9.7 remain unimplemented; no
  self-contained compiler claim.
- **Automatic-parallelization Stage A analysis.** `themis-parallel-analyze` and
  `themis_tir_opt::parallel` report pure-total TIR candidates for independent let
  RHS/call arguments with proof facts and `do_not_parallelize` reasons in
  deterministic `themis.auto_parallel_report.v1`; 11 fixtures + 7 CLI checks + 9
  Rust integration tests; every report records `auto_spawn: false` and
  `codegen_enabled: false`; `tir-opt` defaults, scheduler, TIR schema, ABI and
  explicit tasks are unchanged. Limits: no Stage B/auto-spawn/codegen, not wired
  into `themis-build`, no bounded-loop/bounded-recursion proof or fixed-range
  reductions, constants-only i64 checked-arithmetic proof, f64 accepted as total
  because TIR emits no check.
- **Package build record sidecar and THEMIS-PKG-001 0.2.0.** `themis-build
  --workspace ... --emit-build-record <file>` writes canonical path-free
  `themis.package_build_record.v1` binding root/lock/table/plan/interface/TIR/
  object/artifact hashes and compiler/ABI/TIR identity, profile/mode and entry/link
  order, with `record_hash`. Packages 73/73 (7 build-record cases), imports 50/50;
  manifest 1.0/1.1 and module-table record unchanged. Limits: unsigned, not
  embedded in `themis.provenance.json`/`themis.build_provenance.v1`, no post-build
  re-verification, host bindings/toolchain not separately bound, object artifact
  kind unit-tested only, rejected with `--check`/prototype/single-file, no package
  fields in per-module TIR/object metadata or link-verifier checks, default merged
  and no runtime loader, `--lib --separate` unsupported.
- **Distributed runtime 0.1.4.** Adaptive exec-bridge child poll (1 ms first four
  checks, then at most 5 ms; sleeps clamped to remaining deadline), path validation
  at configuration load and OS re-resolution at spawn without metadata/symlink
  caching; record schema 1.0 and 0.1.3 resource contract unchanged; 49 Python cases
  and 54 crate tests (44 unit + 10 integration); recorded immediate-exit dispatch
  9.01 → 6.02 ms (1.50x; p95 10.8 → 7.5 ms), direct spawn 3.84 → 3.83 ms against
  `2cda6c5`. Limits: loopback only, does not execute TIR/bytecode/stdlib modules,
  memory/jobs/task/thread caps and per-invocation overrides unenforced, no
  TLS/non-loopback/FFI/`dlopen`.
- **Task-56 compiler build performance.** Stage0 `themis-build --lib --tir` removes
  duplicate TIR validation/lowering and the redundant clang probe assembly pass
  with byte-identical object/IR/provenance/span/source-map outputs; same clean
  v0.5.0 source build 36.485 s → 19.759 s (1.85x; peak RSS 1.965 GB → 1.836 GB);
  current `79a8e95` capture 20.387 s / 1.909 GB, selfhost compile 15.777 s (1.10x
  with opt2 archive, identical TIR); runtime-perf 25/25. Thin LTO evaluated
  (19.78 s vs 19.72 s) and not adopted; PGO not run; baseline non-normative and
  archive determinism scoped to repeat builds in the recorded environment.
- **TCB, mutation and final verification.** TCB manifest scope: the three design manifests carry both
  refreshed LLVM `3a0b7118...` and TIR-OPT `e3dd3eaa...` (8-file) digests;
  `spec/preservation/tcb-manifest.development.json` carries the refreshed LLVM
  digest but keeps `TCB-TIR-OPT` pending/uncovered with no digest, and the spec
  seed staging/production manifests omit the bound entries;
  preservation 22/22; native 147/147 with unchanged stable hashes. E14 mutation is
  clean at measured revision `a46ea4c` (report commit `ab1bddb`): 129/129/0/0,
  125/125 rules, 311207 ms (156538/92894/61758), report SHA-256
  `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`;
  DR-ASR-D15 revision 3 is re-anchored and THEMIS-POLICY-001 remains 0.0.6
  (release-set pin 0.6.0 candidate). Final release-engine evidence at `a46ea4c`:
  conformance 39/39 suites passed, 0 failed, 949.2 s; `cargo test --workspace
  --no-fail-fast` 2235 passed, 0 failed, 0 ignored across 175 test binaries;
  `cargo fmt --all --check` is not clean on several new files (formatting residual
  declared; no formatting-clean claim). Release set 0.6.0 is finalized; the
  annotated tag `v0.6.0` and GitHub release are created by the maintainer from this
  release commit. The independent 0.4.0 and 0.5.0 audit addenda remain recorded in
  sections 10 and 11 of [post-v1-audit.md](post-v1-audit.md); the independent 0.6.0
  audit addendum is recorded in section 12 (commit `d089ea5`; audited release commit
  `43649f0`; verification source `a46ea4c`; mutation `a46ea4c`; no blocking finding;
  limits declared); no pending audit addendum remains. No new release version
  beyond 0.6.0 is set; the next release version remains undecided.

## 14. Post-0.6.0 release-set 0.7.0 status

Release set 0.7.0 (2 January 2027) is a MINOR release-set milestone under
[THEMIS-VERSION-001 §5.1](../../spec/compatibility/versioning-policy.md) and adds
no gate, work package or decision record. The capability descriptions above remain
the V1, post-V1 and earlier release-set record; this section is the bounded 0.7.0
status and does not replace the 0.6.0 record in section 13 or the audit addenda.

- **Selfhost 0.8.0 — R6.7 diagnostic parity and spans.** THEMIS-SELFHOST-001 moves
  from 0.7.0 to 0.8.0 (`cb43d78`; spec `b08b89e`). Diagnostics carry stage0-shaped
  fields and rendered text; exact diagnostic parity covers 19 marked fixtures
  across 10 codes, and per-file multi-module spans are verified against stage0 for
  5 span-parity negatives; the return-position match-arm mismatch code gap is
  closed. The launcher adds `--span-table PATH` and the
  `themis.selfhost_span_table.v1` function-span sidecar (860 rows, 149,416 bytes,
  SHA-256 `e356442d...`; stage1==stage2; TIR unchanged); the worker stack is
  128 MiB. Typecheck corpus 81/81 (16 positive, 65 negative; 37 codes; 7
  multi-module; 5 built+ran, 11 check-only); Option A 7 fragments, 404,716 bytes,
  SHA-256 `145363b0...`; fixed point TIR `aea6d736...` (26,397,790 bytes) and
  object `581d83e0...` (15,025,832 bytes). Clean records: canonical 447/447 at
  `9830f5c` (`RESULTS` `6c64aa8`), workspace 16/16 at `6c64aa8` (`RESULTS`
  `1daf7a2`), corpus 340/340 at `1daf7a2` (`RESULTS` `20decc6`). Limits: exact
  parity is scoped to the 19 marked fixtures/10 codes and the remaining 62 cases
  keep default fields/code/category/registry/span-presence checks; diagnostic
  order is not sorted; the sidecar maps functions only (`fn`..`end`), not blocks,
  instructions, declarations, exports, runtime checks, ECMA-426 lines or DWARF.
  `COH-GEN-OVERLAP`, mono caps/const budgets, forward nominal declarations,
  multi-module interface/import resolution and full checker acceptance on the
  compiler source remain open; no full V1 self-hosting claim; stage0 is the seed.
- **R9 C0 extended source-subset compiler.** `b15b8fd` adds an opt-in extended
  TIR/codegen subset for records, `div`/`rem`, boolean and bitwise operators,
  `Text` byte/slice operations and observed `Option` match forms, with 12,288-byte
  frames and extended argument/result ABI. `run_source_test.py` records 22 cases
  (21 audited targets + fail-closed `unsupported_while`), 22 audited artifacts
  including chain C1, and 0 source findings; C0→C1 compile/audit passes (C1 is the
  hello app), `--compile-only` is partial (`complete=false`) and the full chain
  exits 1 at C1→C2 `COMPILE-FAIL`. The current compiler source (377 functions,
  2,559 blocks, max 46 blocks, 3,012,388 bytes TIR, 167,498 bytes combined source)
  exceeds the front-end and 6-function/16-block backend caps. No C1/C2/C3 fixed
  point, clean-env compiler self-compile or clean VM; R9.0–R9.7 unimplemented.
- **THEMIS-PKG-001 0.2.1 and consumer build-record verification.** `ded2715`
  publishes the PATCH: `themis-pkg verify-build-record` recomputes `record_hash`,
  manifest/lock, module table, graph/interfaces, plan, TIR hashes and hashes
  existing artifact/object/plan/TIR evidence without rebuilding or network; new
  `PKG-ERR-BUILD-RECORD` and `PKG-VERIFY-01`; the TIR hash record correction
  distinguishes TIR canonical-form 0.0.9/0.0.10 SHA-256 records from D-01 digest
  records. Packages 81/81 (7 build-record + 8 verification cases), `themis-pkg`
  59 crate tests, 12 seed records/68 probes; manifest 1.0/1.1 and module-table and
  build-record record kinds unchanged. Limits: the verifier hashes existing
  artifacts only, does not rebuild or attest toolchain identity, and two-build
  reproducibility is a consumer procedure; the record is an unsigned sidecar.
- **Import external enum references and layout witnesses.** `948885d` uses the real
  external `module_id` enum type form when the imported enum name is unique and
  collision-free, with a validated local layout witness and prefixed fallback on
  collision; tampered/removed witnesses are rejected and hand-written external
  enum TIR without a witness fails `LLVM-E-ABI`. Imports 54/54 (13 positive, 37
  negative, 1 TIR-build, 3 legacy); `themis-modules` 32 tests, `themis-llvm` lib
  132 tests. Limits: external record-alias `module_id`, enum/record layout in
  `module.imports`, third-module provider types, cross-module function values,
  generic exports, traits/impls, `--lib --separate` and runtime loading remain
  unimplemented; default merged, TIR 0.0.10/ABI 0.6.0 unchanged.
- **Compiler build memory admission — task-66.** `b03468f`/`3cddde1` add
  conservative parallel `--separate` admission (`32 MiB + 80*TIR bytes + 32*source
  bytes` per module; capacity `memory_limit - driver_reserve`), deterministic
  `RES-W-MEMORY-PRESSURE` on reduced concurrency and pre-clang
  `RES-E-UNIT-TOO-LARGE` refusal. Runtime-perf 28/28; clean capture at `f83bf78`:
  stage0 `--lib --tir` 22.307 s / 1,899,266,048 B RSS with unchanged outputs;
  3-module jobs3/64MiB serializes with warning and identical outputs; 10-module
  chain jobs8/256MiB 0.480 s vs 0.201 s (2.38x) with identical objects/executable;
  2000-function module refused at 256MiB. Limits: link step and clang/linker
  children are not sampled; RLIMIT/measured feedback remain R2/R3; timings are
  non-normative.
- **Network/TLS readiness — task-67.** `8faff0c`/`f83bf78` add `poll(2)` accept
  readiness in 2 ms slices and `TCP_NODELAY` without ABI change (69 symbols) or
  new capability. Network-perf 13/13: HTTP connection-per-request close
  0.299→0.0142 s (21.0x; p50 2.95 ms→39 µs), TLS accept 0.632→0.270 s (2.34x),
  TLS connection-per-request 0.235→0.120 s (1.95x), keep-alive 400 HTTP in
  0.0138 s, four-worker TLS 1,075 handshakes/s. TLS session reuse is rejected and
  disabled after a resumed session crossed a certificate rotation (`tls-rotate`:
  first=5, second=-7); worker-blocking records a CPU task queued behind four
  blocking workers. Host-runtime 152, `host_bindings` 13/13 tests, stdlib 367; the new design
  record is [network-io-performance.md](network-io-performance.md). Limits:
  blocking calls remain; TLS reuse disabled; non-blocking event loop design-only;
  loopback timings non-normative.
- **TCB, mutation and final verification.** TCB scope: the three design manifests
  carry both refreshed LLVM `43d86024...` and TIR-OPT `e3dd3eaa...` (8-file)
  digests; `spec/preservation/tcb-manifest.development.json` carries the refreshed
  LLVM digest but keeps `TCB-TIR-OPT` pending/uncovered with no digest, and the spec
  seed staging/production manifests omit the bound entries; preservation 22/22;
  native 147/147 with 65 executable pins refreshed at `654a271` and non-executable
  hashes unchanged. E14 mutation is clean at measured revision `20decc6`
  (report commit `1c86268`): 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 278008 ms: verifier 109994, TCTL 99783, claim mapping 68199, report SHA-256 `9c3769698672474f5a7e0d36e9e1b36087550af0e3f1e48da37ff078f0102256`.
  Final release-engine evidence at `20decc6`: conformance
  39 of 39 suites passed, 0 failed, 1054.1 s total; `cargo test --workspace --no-fail-fast` 2253 passed, 0 failed, 0 ignored across 176 test binaries at `9830f5c`;
  `cargo fmt --all --check` is not clean on several new files (formatting residual
  declared; no formatting-clean claim). Release set 0.7.0 is finalized; the
  annotated tag `v0.7.0` and GitHub release are created by the maintainer from this
  release commit. The independent 0.4.0, 0.5.0 and 0.6.0 audit addenda remain
  recorded in sections 10, 11 and 12 of [post-v1-audit.md](post-v1-audit.md); the
  independent 0.7.0 audit addendum is recorded in section 13 (commit `6db4443`;
  audited release commit `d4730ea`; verification source `20decc6`; cargo `9830f5c`;
  mutation `20decc6`; no blocking finding; limits declared); no pending audit
  addendum remains. No new release version beyond 0.7.0 is set; the next release
  version remains undecided.

## 15. Post-0.7.0 experimental candidate release set 0.8.0 status

Release set 0.8.0 (2 January 2027) is a MINOR release-set milestone under
[THEMIS-VERSION-001 §5.1](../../spec/compatibility/versioning-policy.md), recorded
as an experimental/candidate release set for the Option A C1 subset compiler. It adds
no gate, work package or decision record; the V1, post-V1 and earlier closure claims
above are unchanged. No full conformance, cargo or E14 mutation rerun was performed
for 0.8.0 after S28.

- **Option A C1 subset compiler candidate (S28; code `01209e9a`).** The stage0-built
  seed C0' (`option-a-compiler`, 1,180,544 B, SHA-256 `53a9a77d...`) compiles the
  compact Option A source S (`selfhost/selfcontained/option_a/compiler.themis`,
  122,507 B / 2,203 lines / 272 functions, source SHA-256 `aae5cc83...`) to C1; C1
  compiles S to C2 and C2 to C3, with C1 = C2 = C3 = 4,767,744 B, SHA-256
  `c695bc46...`. The real `option-a` chain reports `RESULT: PASS`, `MODE: chain`,
  `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)` and
  `CHAIN: complete=True fixed_point=True`. C0' is a stage0/clang-built non-gating seed
  with 5 expected findings; C1/C2/C3 are Tier A0 targets (codesign strict, tamper
  killed `-9`, no dylibs/undefined symbols/tool strings). This is the self-contained
  Option A C1 subset compiler, distinct from the older R6 "Option A" fragment
  composition, and is not a full V1 compiler or self-hosted claim.
- **Independent audits and clean-environment qualification.** First independent
  in-project audit commit `7433c64f` (`selfcontained-dev`) and second independent
  review commit `60f0727a` (`reviewer-dev`), both at audit revision `01209e9a` on
  macOS 27.3.1 arm64. The Tier A0 audit reports 0 errors and 0 source findings (7
  source files scanned); the chain report records 35 clean-env checks,
  `all_path_isolated: true` and `forbidden_tools_resolvable: false`; the four audit
  fixtures (`hello_write`, `text_concat`, `call_record_arg`, `argv_fs`) pass at all
  four stages with identical target hashes; an `env -i` run records C0'->C1 7.08 s /
  2,079,113,216 B, C1->C2 21.59 s / 2,618,523,648 B and C2->C3 21.43 s /
  2,351,742,976 B. Audit self-tests 45/45 and chain mock 26/26. **R7** external /
  third-party sign-off is pending (two in-project independent reviewers); **R8**
  clean-VM / hidden-dependency closure is pending.
- **Subset and limits.** Int/Bool/Text, functions/recursion, let/assignment,
  expression if/match, records and record-literal call arguments, field access and
  assignment, Text operations/equality/ABI, bitwise builtins, argv/fs runtime calls,
  region/allocator heap and the compiler's own source S are supported. Loops,
  imports, traits, generics, enums, arrays, bytes, closures, full match forms, string
  escapes and a bump heap are unsupported; the candidate is not the full V1 language,
  standard library, package/module system or full toolchain and makes no full TIR
  0.0.10/diagnostic parity claim. Emitted targets are written with mode `0644` and
  require `chmod 0755` for direct execution; the C0' build-report limit text and OPTION-A/option_a README
  top status were refreshed in `dc181b7d` (C0' hash unchanged; the S28 audit
  observation remains historical). `release_evidence` remains false.
- **Memory and S29.** C1 compile-S remains O(n²) and peaks at about 2.62 GB RSS
  (audit; reviewer independent run 2.21 GB). S29 memory/scalability work was not
  landed and was reverted; the `themis-run` footprint guard (~2–3x RSS; hard ceiling
  about 3.67 GB on the recorded host, clamping a 4096 MB request) currently blocks the
  C0'->C1 regression run. Memory work is required before promotion.
- **Verification boundary.** No full conformance, cargo or E14 mutation run was
  performed for 0.8.0 after S28. The last full records remain v0.7.0: conformance
  39/39 suites, 0 failed, 1054.1 s at `20decc6`; `cargo test --workspace
  --no-fail-fast` 2253 passed, 0 failed, 0 ignored across 176 test binaries at
  `9830f5c`; E14 mutation clean at `20decc6` (report `1c86268`; 129/129/0/0;
  125/125 rules; 278008 ms; report SHA-256 `9c376969...`). These are historical and
  not 0.8.0 measurements. TCB manifests are unchanged; no new E14 campaign or TCB
  refresh was performed at 0.8.0; `cargo fmt --all --check` is not clean on several
  files (formatting residual declared; no formatting-clean claim).
- **Audit and final status.** Release set 0.8.0 is finalized as an experimental
  candidate at this commit; the annotated tag `v0.8.0` and GitHub release are created
  by the maintainer from this release commit. The independent 0.7.0 audit addendum
  remains recorded in section 13 of [post-v1-audit.md](post-v1-audit.md); the
  independent 0.8.0 audit addendum is recorded in section 14 of that file (commit
  `f98d4fa`; audited release commit `8b323e8`; code/source `01209e9`; experimental
  candidate; `release_evidence=false`; no blocking finding; limits declared); no
  pending audit addendum remains. No new release version beyond 0.8.0 is set; the
  next release version remains undecided.

## 16. Post-0.8.0 experimental candidate release set 0.9.0 status

Release set 0.9.0 (2 January 2027) is a MINOR release-set milestone under [THEMIS-VERSION-001 §5.1](../../spec/compatibility/versioning-policy.md), recorded as an experimental/candidate release set for the Option A C1 subset compiler at S31 (source code `417d5665`; release baseline `20041874`). It adds no gate, work package or decision record; the V1, post-V1 and earlier closure claims above are unchanged. No full conformance, cargo or E14 mutation rerun was performed for 0.8.0 or 0.9.0 after S28.

- **Option A C1 subset compiler candidate (S31; source code `417d5665`; release baseline `20041874`).** The stage0-built seed C0' (`option-a-compiler`, 1,329,872 B, SHA-256 `3ae1d5f5...`) compiles compact Option A source S (`selfhost/selfcontained/option_a/compiler.themis`, 133,096 B / 2,304 lines / 280 functions, source SHA-256 `52965603...`) to C1; C1 compiles S to C2 and C2 compiles S to C3, with C1 = C2 = C3 = 4,767,744 B, SHA-256 `ceb7860c...`. The real `option-a` chain reports `RESULT: PASS`, `MODE: chain`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)` and `CHAIN: complete=True fixed_point=True`. C0' is a stage0/clang-built non-gating seed with 5 expected findings; C1/C2/C3 are Tier A0 targets (codesign strict, tamper killed `-9`, no dylibs/undefined symbols/tool strings). S31 adds spec-conformant `u{HEX}` text-literal escapes per DR-LDS-O03 (uppercase hex, 1-6 digits, no leading zeros, non-surrogate Unicode scalar, UTF-8; printable ASCII and backslash literal; no backslash escapes; malformed/raw control/non-ASCII fail closed exit 1 with no artifact) and corrects the non-conformant S30 backslash escapes. S31 fixtures `string_escapes` (SHA-256 `948db529...`), `backslash_literal` (`4f4e1685...`) and `unicode_escapes` (`feca7e5f...`) plus the four narrow fixtures pass at all stages; the recorded chain has 28 fixture stage runs (7 fixtures x 4 stages) and 59 clean-env checks with `all_path_isolated: true`; suites S31 34/34, S30 13/13, S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20 and S11 14/14. The S28 independent audits (`7433c64f`, second review `60f0727a`) remain the historical independent S28 record; the independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. This is the self-contained Option A C1 subset compiler, distinct from the older R6 "Option A" fragment composition, and is not a full V1 compiler or self-hosted claim.
- **S29/S30 memory/scalability and runner memory metric.** S29-RSS (`886fc86f`) added wide-only bump-heap allocation, a 128-byte pending `g_emit` buffer and balanced emitter; its historical record reports C1 compile S at 1,683,308,544 B / 3.44 s with C1=C2=C3 `ecc2aa57...`. S30 (`d8a78702`) added the wide bump-heap mmap exhaustion fallback with carry-safe exit(1) and initial backslash escapes (corrected by S31); its historical C1=C2=C3 hash is `d93eb97f...` and its natural C0'->C1 peak was 2,755,330,048 B, sampled above the 2560MiB cap between watchdog samples. S31 guarded serial RSS (`themis-run --memory-metric rss --resource-report`): C0'->C1 at 2560MiB exit 0, peak RSS **2,126,938,112 B / 7.95 s** (free 53% -> 48%); C1->C2 at 3072MiB exit 0 **1,210,499,072 B / 3.37 s**; C2->C3 at 3072MiB exit 0 **1,237,286,912 B / 3.16 s**; swap unchanged and watchdog not triggered. The C0'->C1 margin remains tight; fallback mmaps are per-allocation and not reclaimed; narrow record/`byte_text` and `rt_alloc` inline mmap remain unchecked; the page-granular seed allocator and O(n²) emitter remain. Runner commit `39b9c2a9` adds `--memory-metric rss|footprint` (and `=METRIC`), ambient `THEMIS_RESOURCE_MEMORY_METRIC` (wrapper-only), config `memory_metric`, precedence flags > env > config > default footprint, invalid values exit 2, dual resident/footprint reporting, unchanged `B + max(32 MiB, B/10)` threshold and default footprint, and 53 library + 20 integration tests.
- **Gap analysis and S32-S36 roadmap (non-claim).** Commit `29f4f0af` adds [option-a-full-compiler-gap.md](option-a-full-compiler-gap.md): static analysis only, no heavy build and not a failed-compile transcript. The rich `selfhost/compiler.themis` (404,716 B / 6,242 lines; 860 function declarations = 858 `fn` + 2 exports) is **not compiled by C1**. Hard blockers: 860 functions vs maxf 280/478; 14 functions with more than 8 params and 67 call sites with 9-12 args; no `themis_main`/export dispatch; five `rt_output_append_raw` host-bound stubs; likely 16 KiB per-function slot overflow. Roadmap: S32 12-register ABI/large-target geometry/memory; S33 standalone rich compiler/native TIR emitter; S34 self-contained TIR-to-native backend/runtime; S35 full V1 front end/imports/modules/stdlib; S36 clean-VM fixed point/release. None is implemented by 0.9.0.
- **Subset and limits.** Int/Bool/Text, functions/recursion, let/assignment, expression if/match, records and record-literal call arguments, field access and assignment, Text operations/equality/ABI, bitwise builtins, argv/fs runtime calls, region/allocator heap, wide bump-heap allocation and the compiler's own source S are supported; S31 adds spec-conformant `u{HEX}` escapes. Loops, imports, traits, generics, enums, arrays, bytes, closures and full match forms are unsupported; the candidate is not the full V1 language, standard library, package/module system or full toolchain and makes no full TIR 0.0.10/diagnostic parity claim. Emitted targets are written with mode `0644` and require `chmod 0755` for direct execution. Escape failures are fail-closed only; there is no `SYN-INVALID-ESCAPE` diagnostics registry entry. `release_evidence` remains false.
- **Verification boundary and audit status.** No full conformance, cargo or E14 mutation run was performed for 0.8.0 or 0.9.0 after S28. The last full records remain v0.7.0: conformance 39/39 suites, 0 failed, 1054.1 s at `20decc6`; `cargo test --workspace --no-fail-fast` 2253 passed, 0 failed, 0 ignored across 176 test binaries at `9830f5c`; E14 mutation clean at `20decc6` (report `1c86268`; 129/129/0/0; 125/125 rules; 278008 ms; report SHA-256 `9c376969...`). These are historical and not 0.9.0 measurements. TCB manifests are unchanged; no new E14 campaign or TCB refresh was performed at 0.9.0; `cargo fmt --all --check` is not clean on several files (formatting residual declared; no formatting-clean claim). R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure remain pending. Release set 0.9.0 is finalized as an experimental candidate at this commit; the annotated tag `v0.9.0` and GitHub release are created by the maintainer from this release commit. The independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. The independent 0.7.0 and 0.8.0 audit addenda remain recorded in sections 13 and 14 of [post-v1-audit.md](post-v1-audit.md) and remain history. No new release version beyond 0.9.0 is set; the next release version remains undecided.

## 17. Post-0.9.0 experimental candidate release set 0.10.0 status

Release set 0.10.0 (2 January 2027) is a MINOR release-set milestone under [THEMIS-VERSION-001 §5.1](../../spec/compatibility/versioning-policy.md), recorded as an experimental/candidate release set for the Option A S38 rich compiler candidate and refreshed S38 selfhost records at release baseline HEAD `d5637c46` (S38 implementation `8536f7a4`; S38 selfhost records refreshed at `d5637c46`). It adds no gate, work package or decision record; the V1, post-V1 and earlier closure claims above are unchanged. No full conformance, cargo or E14 mutation rerun was performed for 0.8.0, 0.9.0 or 0.10.0 after S28.

- **S38 rich compiler candidate (implementation `8536f7a4`; release baseline `d5637c46`).** C0' 1,478,560 B sha256 `fd56ac70...`; S 149,358 B / 2,502 lines / 280 functions sha256 `ff7b8701...`; C1=C2=C3 4,767,744 B sha256 `be2d7e7a...`; rich source 406,185 B / 6,257 lines / 860 declarations sha256 `c2f1f595...`; assembled 410,700 B / 6,330 lines / 865 declarations sha256 `af444311...`; rich target 15,007,744 B sha256 `33084585...`; output_sink 1,064,960 B sha256 `cf8f1512...` (stacksize 0). Patch A (`selfhost/src/50_checker.themis`) makes rich `check_program` safe on malformed input (SYN JSON, exit 0, no SIGSEGV); `compile` still exits 1 (`ERROR: SYN`); valid-module TIR unchanged. Full-source TIR: recorded R6.7 source -> 26,397,790 B sha256 `aea6d736...` (recorded fixed point); patched S38 source -> 26,433,726 B sha256 `52484409...`. TIR parity strict-equal for six pure modules, normalized for `text_concat`/`hello_write`, shape-only for `records_simple`; rich `coverage.obligations` absent vs stage0 proven (Patch B not landed); TIR backend remains stage0/LLVM; rich compiler SB-0.1 + R1-R6.6 (no imports/stdlib/full V1 checker); compile mirrors compile_program (no typecheck); exports internal; `out_span=0`; no atomic rename; wrapper source <=1 MiB and streams <=32 MiB; 128 MiB stack out+wide only. Tier A0 audits pass; guarded chain 26.61 s (40 fixture stage runs, 40 app audits, 83 clean-env checks); S38 focused test and S31-S35 revalidation pass; S36/S37 runner pins historical.
- **S32-S37 substrate and runner host-memory preflight.** S32 12-register ABI (x0-x11; >12 fail-closed); S33a derived 280/512 tiers; S33b 513..640 tier (10,715,136 B target) and 4 GiB 280-tier reserve; S34 SHA page-hashing garbage cut 11.47x and C0' lazy 4 GiB bump seed allocator (C0'->C1 254,328,832 B / 4.010 s; C1->C2 359,038,976 B; C2->C3 359,186,432 B; 640 probe 761,004,032 B / 8.6 s); runner `17f29734` host-memory preflight (`--memory-preflight off|warn|refuse`, default off; ambient `THEMIS_RESOURCE_HOST_PREFLIGHT`; config `host_memory_preflight`; default 15% free / 256 MiB free swap; `RES-W-HOST-MEMORY`; exit 73 `RES-E-HOST-MEMORY` in refuse mode; 77 library + 27 integration tests; `tests/runtime-resources` 26 recorded checks not rerun); S35 641..900 tier (15,007,744 B target) and `g_find_text` batching (860/900 probes <=1,176,354,816 B RSS under 2048MiB); S36 first rich compile (25.907 s / 1,351,106,560 B; historical target `067db319...`); S37 `rt_output_*` runtime sinks, rich `compile_program` TIR path and TIR parity (26.066 s / 1.354 GB; historical target `b434d697...`).
- **Refreshed S38 selfhost records at `d5637c46`.** Canonical 447/447 at `8536f7a4` (`RESULTS` `27b7f361`), 358.54 s, stage1 self-compile 1,913,847,808 B / 29.627 s, runner max RSS 2,477,031,424 B; corpus 340/340 at `3fe125aa` (`RESULTS` `0afbae6f`), 197.66 s, stage1 self-compile 2,477,080,576 B / 28.728 s, runner max RSS 2,477,096,960 B; workspace 16/16 at `400394e4` (`RESULTS` `c06713de`), 77.25 s, max RSS 2,475,425,792 B; typecheck 81/81 on stage0 and selfhost stage1/stage2 (16 positive, 65 negative; 37 codes; 7 multi-module; 5 built+run, 11 check-only; 19 exact + 5 span parity; stage1 2.36 s / 60,342,272 B; stage2 2.40 s / 60,522,496 B; stage1 binary `7c512a9c...`; stage2 binary `a58cb30b...`); span sidecar 860 rows / 149,416 B sha256 `d0d68caf...`; stage1 lowered TIR 25,692,732 B `7989b798...`; stage1 object `dda1c8a7...`; stage1==stage2 TIR 26,433,726 B sha256 `52484409...`; stage2==stage3 object 15,058,168 B sha256 `437bbb17...`; launcher 5/5. THEMIS-SELFHOST-001 stays 0.8.0; pre-Patch-A values (`145363b0...` / 404,716 B, `aea6d736...` / 26,397,790 B, `581d83e0...` / 15,025,832 B, `e356442d...`, old clean revisions) remain history.
- **Memory and guarded evidence.** S38 guarded C0'->C1 261,505,024 B / 3.608 s; C1->C2 371,376,128 B / 2.812 s; C2->C3 350,109,696 B / 2.794 s; rich target compiled twice at 15,007,744 B with 1,355,366,400 B peak RSS (about 25.95 s and 26.16 s), free 64% -> 64%, swap 1478.06 MB unchanged; full-source TIR 22.567 s / 2,198,732,800 B and 22.535 s / 2,203,107,328 B; chain 26.61 s; host free 64-65%, swap stable. Selfhost clean reruns used preflight/serial execution: host free 57-62%, swap stable; stage1/corpus self-compile peaks 1.914 GB / 2.477 GB. The preflight is a launch-time guard, defaults to off, and changes no child budget or contract.
- **Other repository changes.** Documentation-site search updates: Cloudflare AI Search modal and chat-bubble work, with the AI chat bubble subsequently removed while AI Search remains; site/documentation only.
- **Verification boundary and audit status.** No full conformance, cargo or E14 mutation run was performed for 0.8.0, 0.9.0 or 0.10.0 after S28. The last full records remain v0.7.0: conformance 39/39 suites, 0 failed, 1054.1 s at `20decc6`; `cargo test --workspace --no-fail-fast` 2253 passed, 0 failed, 0 ignored across 176 test binaries at `9830f5c`; E14 mutation clean at `20decc6` (report `1c86268`; 129/129/0/0; 125/125 rules; 278008 ms; report SHA-256 `9c376969...`). These are historical and not 0.10.0 measurements. S38 refreshed the selfhost suite records and ran the S31-S35 revalidation, S38 focused/guarded tests and chain; these are not a full release regression. TCB manifests are unchanged; no new E14 campaign or TCB refresh at 0.10.0; `cargo fmt --all --check` is not clean on several files (formatting residual declared; no formatting-clean claim). R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure remain pending. Release set 0.10.0 is finalized as an experimental candidate at this commit; the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit. The independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. The independent 0.7.0, 0.8.0 and 0.9.0 audit addenda remain recorded in sections 13, 14 and 15 of [post-v1-audit.md](post-v1-audit.md) and remain history. No new release version beyond 0.10.0 is set; the next release version remains undecided.
