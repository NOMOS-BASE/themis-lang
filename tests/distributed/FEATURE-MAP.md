# Distributed suite feature map

Maps the requirements of THEMIS-DIST-001 version 0.1.3 to suite cases and Rust
tests. Case names match `RESULTS.json` and `RESULTS.md`.

| Requirement | Spec | Suite cases | Rust tests |
|---|---|---|---|
| Closed node configuration with typed exports and closed-set validation | sections 1.1 to 1.4 | `dist_check_config_ok`, `dist_invalid_configs_rejected` | `config::tests::*` |
| Exports sorted, leak-free health and export-list records | sections 3.6 and 2.4 item 3 | `dist_health_ok`, `dist_exports_list_sorted_no_leak` | `protocol.rs` builders; Python end-to-end |
| Loopback-only bind and dial; bounded heads, bodies and request-read timeout | section 3.1 | `dist_loopback_bind_refused`, `dist_usage_errors`, `dist_body_limit`, `dist_request_read_timeout`, `dist_client_connection_refused` | `server::tests::bind_requires_loopback`, `http::tests::*` |
| Dispatch request/response records, canonical bodies, raw and CLI agreement | sections 3.3 and 3.4 | `dist_dispatch_add`, `dist_dispatch_deterministic`, `dist_malformed_dispatch_bodies` | `protocol.rs`; `tests/engine.rs` |
| Typed parameters and deterministic argument errors | sections 1.2, 1.3 and 8 | `dist_dispatch_typed_values`, `dist_args_errors`, `dist_export_not_found` | `config::tests::valid_config_parses_and_validates_parent_chains`; `tests/engine.rs` |
| Deterministic expression evaluation, checked arithmetic, indexing, limits | section 4 | `dist_dispatch_add`, `dist_dispatch_typed_values`, `dist_remote_failure_deterministic` | `eval::tests::*` |
| Caller allowlist and caller-bound capability tokens | sections 2.1 to 2.4 | `dist_authority_caller_checks`, `dist_capability_missing`, `dist_capability_unknown` | `tests/engine.rs` |
| Capability class and rights policy, no token echo, handler not invoked | sections 2.3, 2.4 and 8 | `dist_capability_policy_denials`, `dist_capability_unknown`, `dist_authority_caller_checks` | `config::tests::valid_config_parses_and_validates_parent_chains`, `config::tests::policy_and_grant_vocabulary_is_closed` |
| Grant table: root audit, non-attenuable derivation, subset-only attenuation and cycles | sections 1.4, 2.2 and 8 | `dist_invalid_configs_rejected` | `config::tests::widening_parent_rights_is_rejected`, `config::tests::root_grant_requires_audit_and_cannot_be_attenuated`, `config::tests::grant_for_unlisted_caller_and_missing_parent_are_policy_errors` |
| Process-isolated Themis executable bridge (nullary `themis_main () -> i64`, exit status result) | section 6 | `dist_exec_themis_bridge`, `dist_exec_capability_required` | `exec::tests::exit_status_is_the_integer_result`; `tests/engine.rs` |
| Exec policy and root-grant requirement | sections 1.2, 2.3 and 6 | `dist_exec_capability_required`, `dist_invalid_configs_rejected` | `config::tests::root_grant_requires_audit_and_cannot_be_attenuated`; `tests/engine.rs` |
| Exec deadline kill, cancel kill, signal termination and spawn failure | section 6 and section 5 | `dist_exec_timeout`, `dist_exec_cancellation`, `dist_exec_signal_failure`, `dist_exec_spawn_failure` | `exec::tests::timeout_and_cancel_kill_the_child`, `exec::tests::missing_executable_is_a_deterministic_failure`; `tests/engine.rs` |
| Invocation timeout, deadline clamping and monotonic checkpoints | sections 5.1 and 4 | `dist_invocation_timeout`, `dist_exec_timeout` | `eval::tests::sleep_observes_deadline_and_cancellation`; `tests/engine.rs` |
| Cooperative cancellation, cancel authority and unknown request | sections 2.5 and 5.2 | `dist_cancel_cli`, `dist_cancel_raw_authority_and_unknown`, `dist_exec_cancellation` | `tests/engine.rs` |
| Duplicate in-flight request identifiers and reuse | section 5.4 | `dist_duplicate_request_id` | `tests/engine.rs` |
| Client transport timeout, refused connection and protocol error | section 5.3 | `dist_client_transport_timeout`, `dist_client_connection_refused`, `dist_client_protocol_error` | `http::tests::*` |
| Admin shutdown authority, drain and exit status | sections 2.5 and 3.7 | `dist_graceful_shutdown_drains` | `tests/engine.rs` |
| Deterministic cluster routing and node echo | section 7 | `dist_cluster_routing_deterministic` | `cli::tests::flags_and_cluster_routing_are_deterministic` |
| Usage errors exit 2, other errors exit 1, canonical stdout on success | section 8 | `dist_usage_errors`, `dist_malformed_dispatch_bodies`, `dist_args_errors` and every `check_error` case | `cli::tests::*` |

Not covered because out of scope for version 0.1.3 (THEMIS-DIST-001 section 10):
executing compiled Themis modules, TIR or bytecode in a node; static
compile-time capability analysis; token issuance, rotation, expiry, revocation or
audit; TLS and non-loopback networking; scheduling, discovery, replication,
retry, failover, consensus, persistence or multi-hop dispatch; streaming and
keep-alive; process-group kill or node-imposed resource quotas for children; and a published
JSON Schema or fixture directory.

## Independent post-V1 review hardening regressions (version 0.1.1)

| Review finding | Requirement | Suite cases / Rust tests |
|---|---|---|
| B1 accepted sockets inherit `O_NONBLOCK`, immediate request timeout on segmented requests | Section 3.1: blocking accepted sockets, one wall-clock head+body deadline, segmented/streamed bodies and `Expect: 100-continue` | `dist_segmented_requests_and_expect`, `dist_request_read_trickle_deadline`, `dist_request_read_timeout` |
| B2 unbounded JSON nesting aborts the process | Section 3.1/1.1: bounded strict JSON parser (nesting depth at most 256), deterministic `DIST-ERR-SCHEMA` / `DIST-ERR-CONFIG` | `dist_deep_json_rejected` |
| M1 hostile Host/Origin and non-JSON request bodies | Section 3.2: loopback Host authority, cross-origin Origin refusal, JSON media type on dispatch/cancel | `dist_host_origin_policy`, `dist_content_type_policy` |
| M2 `cluster --cancel-after-ms` claimed but rejected | Section 5.2: both `call` and `cluster` accept `--cancel-after-ms`; bounded helper join wait | `dist_cluster_cancel_after_ms` |
| m1 token comparison and grant-lookup overclaim | Section 2.4: fixed-length SHA-256 digest comparison and full grant-table scan; claim narrowed | `server::tests::tokens_compare_without_length_dependent_loop`, spec text |
| m2/m3 client validation and closed envelopes | Section 3.5/3.7: per-record closed member sets, export-list entry validation, closed typed error record | `dist_client_closed_envelope_rejection`, `client::tests::*` |
| m4/n6 duration casts and bounds | Section 5.1: timeout ranges 1..=3600000 ms, drain 0..=i64::MAX, defensive clamp | `dist_duration_bounds` |
| m5 read-before-size-bound | Section 1.1: config length checked before allocation (4 MiB cap) | `dist_oversized_config_rejected` |
| m7 in-flight exec child at shutdown/drain expiry | Section 3.8/6: drain expiry cancels remaining dispatches, waits grace for child kill/reap | `dist_shutdown_drain_expiry_kills_exec` |
| n1/n2/n3/n5 headers, head bound, dead branch, helper latency | Section 3.1/5.2: strict headers, exact head bound, timeout-aware client write error mapping, bounded join wait | `dist_header_strictness`, `dist_cluster_cancel_after_ms`, Rust `http::tests::header_parsing_is_strict` |

## Connection admission and overload hardening (version 0.1.2)

| Requirement | Requirement source | Suite cases / Rust tests |
|---|---|---|
| Configurable concurrent-connection limit (default 128, range 1 to 4096), CLI/node validation | Spec sections 3.1, 8; design section 4 | `dist_connection_limit_bounds`, `server::tests::connection_limiter_enforces_cap_and_releases_permits`, `cli::tests::max_connections_flag_is_bounded` |
| Deterministic overload result: 503 `DIST-ERR-OVERLOADED`, `Retry-After: 1`, canonical error record, no handler run | Spec sections 3.1, 8, 10 | `dist_connection_limit_overload`, `dist_connection_limit_burst`, `http::tests::overload_response_is_503_with_retry_after`, `server::tests::overload_messages_are_deterministic` |
| Bounded handler/thread growth and accept-path backpressure without a thread per over-limit connection; in-flight dispatches within the cap still complete | Spec sections 3.1, 10; design section 4 | `dist_connection_limit_overload` (two slow dispatches complete), `dist_connection_limit_burst` (16 concurrent over-limit clients rejected while two slots held), limiter permit accounting unit test |
| Recovery after slots are released and graceful shutdown still works | Spec sections 3.1, 3.8 | `dist_connection_limit_overload`, `dist_connection_limit_burst`, `dist_connection_limit_bounds`, `dist_graceful_shutdown_drains` |

## Runtime resource contract enforcement (version 0.1.3)

The Python suite remains 49 cases; these requirements are covered by the Rust crate tests (`cargo test --manifest-path compiler/Cargo.toml -p themis-dist`) and the shared `themis-runner` contract implementation. No Python case name is added.

| Requirement | Requirement source | Suite cases / Rust tests |
|---|---|---|
| Validate the ambient `THEMIS_RESOURCE_*` contract at node startup; invalid value -> `DIST-ERR-USAGE` exit 2 with the `RES-E-*` code, while node configuration errors keep `DIST-ERR-CONFIG` exit 1 | Spec sections 1.5 and 8; design section 4.2 | `tests/resource_contract.rs::invalid_ambient_contract_is_usage_exit_2`; `resource::tests::invalid_contract_maps_to_usage_error_with_res_e_code`, `resource::tests::valid_contract_pairs_are_accepted` |
| CPU-budget checkpoint at the first evaluated step and every 64 steps; overrun -> 422 `DIST-ERR-RESOURCE` with deterministic `dispatch '<id>' exceeded the CPU budget of <N> us at an evaluation checkpoint`; active request removed and node stays alive (health, second dispatch, shutdown) | Spec section 4 rule 3 and section 8; design section 4.2 | `tests/resource_contract.rs::cpu_budget_overrun_maps_to_dist_err_resource_and_node_stays_alive`; `resource::tests::cpu_budget_message_is_deterministic`; `eval::tests::cpu_budget_overrun_maps_to_cpu_budget_error` |
| Step-budget `DIST-ERR-RESOURCE` (100000 steps) remains and keeps its own deterministic message independent of the CPU budget | Spec section 4 rules 2 and 3 and section 8 | `eval::tests::step_budget_is_enforced`; server mapping unchanged; `tests/resource_contract.rs` asserts the CPU message is not the step-budget message |
| Explicit CPU-rate checkpoint throttling; explicit memory-limit payload/result charge (overrun -> 422 `DIST-ERR-RESOURCE` memory message, charge released, node alive); jobs/task/thread caps, temporary-value/heap accounting and per-invocation overrides remain unenforced; exec bridge children inherit the node environment and are not charged to the node | Spec sections 1.5, 4 rule 3, 6 and 10; design section 4.2 | `resource::tests::valid_contract_pairs_are_accepted`; `tests/resource_memory.rs`; existing `exec.rs` spawn path and `dist_exec_themis_bridge`; gaps recorded in `docs/design/runtime-resource-manager.md` section 9.4 and the report |

## Exec-bridge adaptive polling and validated paths (post-0.1.3 hardening)

The Python suite remains 49 cases; the deterministic bridge evidence is in the Rust crate tests and the standalone measurement helper. No protocol record, error code, timeout or cancellation contract changed; the 5 ms maximum poll bound is unchanged.

| Requirement | Requirement source | Suite cases / Rust tests |
|---|---|---|
| Adaptive child poll: 1 ms for the first four checks after spawn, then the steady 5 ms bound, clamped to the deadline; observation order (cancel, exit, deadline), timeout/cancel kill-and-reap and child status mapping preserved | Spec sections 5.1, 5.2 and 6.5 (5 ms bound unchanged; fixed "every 5 ms" wording update is a spec-owner follow-up); design section 4.3; performance plan section 5.2 | `exec::tests::poll_schedule_starts_fast_then_backs_off_to_the_bound`, `exec::tests::immediate_exit_returns_its_status`, `exec::tests::timeout_and_cancel_kill_the_child`; `tests/exec_bridge.rs::timeout_and_cancel_kill_the_child_and_the_node_stays_alive`; `dist_exec_timeout`, `dist_exec_cancellation` |
| Executable path validation at config load (absolute, existing regular file, execute bit): relative/missing/directory/non-executable rejected as `DIST-ERR-CONFIG`; absolute and symlink paths accepted and retained uncanonicalized | Spec sections 1.2, 6.2, 6.4 and 8; design section 4.3 | `tests/exec_bridge.rs::config_validation_rejects_relative_and_invalid_executables_and_accepts_absolute_and_symlink_paths`; `dist_invalid_configs_rejected` |
| No cached resolved target/metadata at dispatch; spawn revalidates by OS path resolution: symlink repoint, chmod or removal after load observed as new result or 422 `DIST-ERR-EXEC`; node stays healthy; restored executable succeeds again | Spec sections 1.2, 6.4 and 8; design section 4.3 | `tests/exec_bridge.rs::executable_changes_are_revalidated_at_spawn_and_the_node_stays_alive`; `dist_exec_spawn_failure` (health after failure and recovery after restore) |
| Bounded exec-bridge overhead measured: spawn floor and immediate-exit dispatch median before/after (`2cda6c5` 9.01 ms vs adaptive 6.02 ms; spawn floor ~3.84 ms; 1.50x) | Design section 4.3; performance plan section 5.2 | `tests/distributed/measure_exec_bridge.py`; recorded table in `tests/distributed/RESULTS.md` |
| Process isolation and safety boundary unchanged: direct child spawn, no FFI/`dlopen`/in-process loading, `#![forbid(unsafe_code)]` | Spec sections 0.1, 6 and 10; design section 4.3 | `compiler/crates/dist/src/lib.rs` and `src/main.rs` `forbid(unsafe_code)`; `tests/exec_bridge.rs`; existing bridge tests |
