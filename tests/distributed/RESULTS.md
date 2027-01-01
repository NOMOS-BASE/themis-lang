# Distributed runtime conformance results

Conformance evidence for [THEMIS-DIST-001](../../spec/distributed/themis-distributed-runtime.md) version 0.1.4 and the `themis-dist` crate. The runner starts two real node processes on ephemeral loopback ports, drives the CLI and raw HTTP/1.1 over real sockets, and builds a real Themis executable with `themis-build` for the executable-bridge cases.

## Recorded run

- Date: 1 January 2027 (Asia/Ho_Chi_Minh)
- Command (from the repository root): `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/distributed/run_distributed_suite.py --results-json tests/distributed/RESULTS.json`
- Cases: 49, all pass, 0 skipped, 0 failed (`ALL 49 DISTRIBUTED CASES PASS`, exit 0); bridge fixture: `themis-build executable`.
- Repeat runs: the recorded run and repeats passed 49/49, including a run concurrent with the registry suite and with the real Themis executable.
- Suite duration in the recorded run: about 8 s with the release binary and `themis-build` already present; the suite builds `themis-dist` with `cargo build --release -p themis-dist` and, if needed, builds `themis-build`.
- Rust crate tests: 54 pass (44 unit tests and 10 integration tests: 2 in-process loopback tests in `tests/engine.rs`, 3 deterministic executable-bridge tests in `tests/exec_bridge.rs`, 2 runtime-resource contract tests in `tests/resource_contract.rs`, 1 runtime-resource memory test in `tests/resource_memory.rs`, 1 black-box response-write deadline test in `tests/write_timeout.rs` and 1 prompt-return test for `--cancel-after-ms` in `tests/cancel_helper.rs`) with `cargo test --manifest-path compiler/Cargo.toml -p themis-dist`.
- Machine-readable results: [RESULTS.json](RESULTS.json)
- Requirement mapping: [FEATURE-MAP.md](FEATURE-MAP.md); suite description: [README.md](README.md); implementation report: [docs/design/distributed-runtime.md](../../docs/design/distributed-runtime.md)

## Exactly what executed

The executable-bridge cases (`exec` group) ran a real executable produced by `themis-build` from a Themis module whose `themis_main () -> Int` returns 42; the node spawned it as a child process and mapped the exit status to the integer result 42. Timeout, cancellation and drain-expiry kill of a child process used a host shell probe (`exec sleep 5` that writes its pid) because the suite does not ship a long-running Themis program. The expression cases (`dispatch`, `cancellation`, `timeouts`) ran the closed deterministic expression language of THEMIS-DIST-001 section 4; they are not compiled Themis modules. The suite does not execute TIR, bytecode or standard-library modules, and neither does the crate; see THEMIS-DIST-001 section 0.1 and section 10.

## Review-hardening regressions

An independent post-V1 review found blockers B1 (non-blocking accepted sockets causing immediate 408 on segmented requests) and B2 (unbounded JSON nesting aborting the process), major M1 (no Host/Origin/Content-Type policy), M2 (`cluster --cancel-after-ms` claimed but rejected) and minors m1-m5, m7, n1, n2, n3, n5 and n6 in the distributed runtime. The following cases are the black-box regressions added for them; all pass in the recorded run:

| Finding | Regression cases | Result |
|---|---|---|
| B1 non-blocking accepted sockets, segmented and Expect requests | `dist_segmented_requests_and_expect`, `dist_request_read_trickle_deadline`, `dist_request_read_timeout` | pass: delayed connect, segmented head, segmented body, interim `100 Continue` and a streamed larger dispatch body; a trickled head does not extend the 400 ms total deadline |
| B2 unbounded JSON nesting | `dist_deep_json_rejected` | pass: 30000-deep dispatch/cancel bodies are deterministic 400 `DIST-ERR-SCHEMA` (nesting depth), depth 257 rejected, nodes survive and answer health, deep config is `DIST-ERR-CONFIG`; no SIGABRT |
| M1 hostile Host/Origin and non-JSON request bodies | `dist_host_origin_policy`, `dist_content_type_policy` | pass: hostile Host/Origin reads and dispatch are 403 `DIST-ERR-AUTHORITY`, missing Host is 400 `DIST-ERR-SCHEMA`, `localhost` and same-port loopback Origin accepted, text/plain/missing Content-Type refused before parse, JSON with charset accepted |
| M2 `cluster --cancel-after-ms` | `dist_cluster_cancel_after_ms` | pass: cluster cancels an in-flight `slow.wait` with `DIST-ERR-CANCELLED`; a 5000 ms cancel delay does not slow a fast successful cluster call |
| m1 token comparison and grant lookup claims | Rust tests `tokens_compare_without_length_dependent_loop`, `authority_and_origin_parsing`; spec section 2.4 | pass: fixed-length SHA-256 digest compare and a full grant-table scan without early exit; the formal constant-time claim was removed |
| m2/m3 client validation | `dist_client_closed_envelope_rejection`, Rust client tests | pass: dispatch and health responses with extra record members are rejected `DIST-ERR-PROTOCOL`; export-list entries and the error record are validated against their own closed shapes |
| m4/n6 duration casts and bounds | `dist_duration_bounds`, `dist_oversized_config_rejected` | pass: over-limit timeout/drain flags are usage errors; `i64::MAX` drain echoes exactly and exits; 5 MiB sparse config is `DIST-ERR-CONFIG` |
| m7 exec child on shutdown/drain expiry | `dist_shutdown_drain_expiry_kills_exec` | pass: at drain expiry the in-flight exec dispatch returns `DIST-ERR-CANCELLED`, the child pid is gone (killed and reaped) and the node exits 0 well before the 5 s child would finish |
| n1/n2 header leniency and head bound | `dist_header_strictness` | pass: signed/duplicate/space-before-colon `Content-Length` and an oversized head are 400 `DIST-ERR-SCHEMA`, node survives |
| n5 cancel-helper join latency | `dist_cluster_cancel_after_ms` (fast call with a 5000 ms cancel delay) | pass: successful call returns well under 1 s |

## Connection-limit hardening

Connection admission is bounded by `--max-connections` (default 128; range 1 to 4096). A connection accepted while every handler slot is occupied is answered on the accept path with HTTP 503 `Service Unavailable`, `Retry-After: 1` and a canonical error record; no handler thread is created for it. The accept loop is single-threaded, so while it writes an overload response further connections wait in the OS listen backlog (accept-path backpressure). The following black-box cases and Rust tests cover the limit; all pass in the recorded run:

| Check | Cases / tests | Result |
|---|---|---|
| Deterministic overload response under saturation | `dist_connection_limit_overload`, `dist_connection_limit_burst` | pass: with `--max-connections 2` and two `slow.wait` dispatches in flight (both occupied handler slots), a third request receives 503 `DIST-ERR-OVERLOADED` with `Retry-After: 1` and a canonical `themis.dist_error.v1` body, deterministically; both in-flight dispatches still complete with their results; 16 concurrent over-limit clients all receive the same 503 and no handler is started for them; the node recovers when the slots are released and shuts down cleanly |
| Config validation and bounds | `dist_connection_limit_bounds` | pass: `--max-connections 0`, `4097` and non-integers are usage errors (`DIST-ERR-USAGE`, exit 2); a limit of 1 starts, serves health and shuts down |
| Bounded handler growth and permit accounting | Rust tests `connection_limiter_enforces_cap_and_releases_permits`, `overload_messages_are_deterministic`, `overload_response_is_503_with_retry_after`; 16-client over-limit burst | pass: the limiter admits exactly the cap, rejects further acquisitions without blocking and releases permits through RAII on drop; spawned handler threads are named and bounded by the cap; over-limit connections are rejected inline on the accept loop without a thread |
| Graceful shutdown with admission | `dist_graceful_shutdown_drains`, `dist_connection_limit_overload`, `dist_connection_limit_bounds` | pass: shutdown still drains an in-flight dispatch to completion and exits 0; a shutdown request needs a handler slot, so a completely saturated node may answer it with 503 until a slot is released |

## Runtime resource contract evidence

The Python suite adds no case for the runtime resource contract; it remains 49 cases. The contract slice is covered by Rust tests in `cargo test --manifest-path compiler/Cargo.toml -p themis-dist`, run on 2 January 2027 (all 54 crate tests pass: 44 unit and 10 integration):

| Check | Tests | Result |
|---|---|---|
| Invalid ambient contract is a usage startup error | `tests/resource_contract.rs::invalid_ambient_contract_is_usage_exit_2`; `resource::tests::invalid_contract_maps_to_usage_error_with_res_e_code`, `valid_contract_pairs_are_accepted` | pass: `themis-dist serve` with `THEMIS_RESOURCE_CPU_BUDGET_US=0` exits 2, stderr contains `DIST-ERR-USAGE` and `RES-E-CPU-BUDGET-FORMAT`; node configuration errors keep `DIST-ERR-CONFIG` exit 1 |
| CPU-budget overrun maps to the closed invocation error | `tests/resource_contract.rs::cpu_budget_overrun_maps_to_dist_err_resource_and_node_stays_alive`; `resource::tests::cpu_budget_message_is_deterministic`; `eval::tests::cpu_budget_overrun_maps_to_cpu_budget_error` | pass: with a 1 us budget a dispatch returns 422 `DIST-ERR-RESOURCE` with `dispatch 'req-cpu-budget' exceeded the CPU budget of 1 us at an evaluation checkpoint` (not the step-budget message); the active request entry is removed, health and a second dispatch succeed, and shutdown is clean |
| Step-budget `DIST-ERR-RESOURCE` remains | `eval::tests::step_budget_is_enforced`; server mapping unchanged | pass: more than 100000 steps is still `DIST-ERR-RESOURCE` with `dispatch '<id>' exceeded the evaluation step budget of 100000 steps`, independent of the CPU budget |
| Exec bridge env inheritance and unenforced fields | existing `exec.rs` spawn path; `dist_exec_themis_bridge`; `resource::tests::valid_contract_pairs_are_accepted` | pass: children inherit the node environment including `THEMIS_RESOURCE_*`; the node does not charge child memory/CPU to its own contract. `JOBS`/`MAX_TASKS`/`MAX_THREADS`, temporary-value/heap accounting and per-invocation overrides are not enforced; explicit CPU rate is cooperatively throttled at checkpoints |
| Explicit memory-limit payload/result charge | `tests/resource_memory.rs`; `resource::tests::memory_value_estimate_and_message_are_deterministic` | pass: with a 16 MiB explicit limit a 15 MiB text argument is refused with 422 `DIST-ERR-RESOURCE` (`dispatch '<id>' exceeded the memory budget of <N> bytes while evaluating the invocation`), the failed invocation's charge is released, health and a following small dispatch succeed, and shutdown reports a zero ledger |

Overload and runtime-resource responses share the existing closed error model: the CPU-budget overrun reuses `DIST-ERR-RESOURCE` (422) with a distinct deterministic message, and invalid ambient contract values reuse `DIST-ERR-USAGE` (exit 2, message naming the `RES-E-*` code); no record member or endpoint was added.

## Exec-bridge overhead and validated paths

The Python suite remains 49 cases; the bridge overhead and path-revalidation evidence is in the Rust crate tests, the updated Python spawn-failure case and the standalone measurement helper. No protocol record, error code, timeout or cancellation contract changed; the maximum poll interval remains 5 ms.

| Check | Cases / tests | Result |
|---|---|---|
| Adaptive child poll schedule | `exec::tests::poll_schedule_starts_fast_then_backs_off_to_the_bound`, `exec::tests::immediate_exit_returns_its_status` | pass: 1 ms for the first four checks (`EXEC_POLL_FAST_MS`, `EXEC_POLL_FAST_CHECKS`), then the steady 5 ms bound (`EXEC_POLL_MS`), including the saturated index; an immediate-exit child returned status 9 inside the fast window |
| Timeout/cancel kill-and-reap and node survival | `exec::tests::timeout_and_cancel_kill_the_child`; `tests/exec_bridge.rs::timeout_and_cancel_kill_the_child_and_the_node_stays_alive`; Python `dist_exec_timeout`, `dist_exec_cancellation` | pass: deadline and out-of-band cancel kill and reap the shell child (pid no longer alive), return `DIST-ERR-TIMEOUT` / `DIST-ERR-CANCELLED`, and health still succeeds |
| Load-time executable path validation | `tests/exec_bridge.rs::config_validation_rejects_relative_and_invalid_executables_and_accepts_absolute_and_symlink_paths`; Python `dist_invalid_configs_rejected` | pass: relative path (`must be absolute`), missing path (`does not exist`), directory (`not a regular file`) and non-executable regular file (`not executable`) are `DIST-ERR-CONFIG`; absolute and symlink paths are accepted and retained uncanonicalized |
| Fresh path resolution at spawn; no metadata/symlink cache | `tests/exec_bridge.rs::executable_changes_are_revalidated_at_spawn_and_the_node_stays_alive`; Python `dist_exec_spawn_failure` | pass: symlink target repoint after load changes the dispatch result from 7 to 9; chmod to non-executable gives 422 `DIST-ERR-EXEC` (`spawn failed: permission denied`) with health 200; restoring execute permission returns 9; deleting the target gives 422 `DIST-ERR-EXEC` (`spawn failed: executable not found`) with health 200; node shuts down cleanly. The Python case deletes the executable after node start, checks health after the `DIST-ERR-EXEC`, restores the executable and dispatches 42 again, then shuts down 0 |
| Exec-bridge measurement | `tests/distributed/measure_exec_bridge.py` against baseline `2cda6c5` and the adaptive candidate | pass: recorded below; immediate-exit dispatch median 9.01 ms -> 6.02 ms (-3.0 ms, 1.50x), direct spawn floor 3.84 ms -> 3.83 ms, p95 10.8 ms -> 7.5 ms |

Measurement command (from the repository root; run once per binary with the same tiny Themis-built executable):

```text
python3 tests/distributed/measure_exec_bridge.py --binary /path/to/themis-dist \
    --tiny-exe /path/to/tiny-app --label LABEL --repeats 60 --warmup 8
```

Recorded 2 January 2027 on an Apple M4 arm64 host: baseline binary built from `2cda6c5`, adaptive candidate from this change; each phase has 60 timed samples after 8 warmups, three alternating runs per binary, medians of the per-run medians. The tiny probe is a Themis executable (`themis_main` returns 0) built with `themis-build`; the direct spawn floor is the same Python harness spawning and waiting on it without a node. Single-host snapshot; host load and OS scheduling are uncontrolled. Raw per-run values: spawn floor 3.71-3.92 ms baseline / 3.72-3.84 ms adaptive; dispatch median 8.96-9.01 ms baseline / 6.00-6.03 ms adaptive.

## Group summary

| Group | Cases | Pass | Fail | Skip |
|---|---|---|---|---|
| protocol | 8 | 8 | 0 | 0 |
| config | 2 | 2 | 0 | 0 |
| dispatch | 7 | 7 | 0 | 0 |
| authority | 7 | 7 | 0 | 0 |
| exec | 6 | 6 | 0 | 0 |
| cancellation | 3 | 3 | 0 | 0 |
| timeouts | 5 | 5 | 0 | 0 |
| limits | 5 | 5 | 0 | 0 |
| transport | 1 | 1 | 0 | 0 |
| cluster | 1 | 1 | 0 | 0 |
| shutdown | 1 | 1 | 0 | 0 |
| connections | 3 | 3 | 0 | 0 |
| total | 49 | 49 | 0 | 0 |

## Case results

| Case | Group | Result | Evidence |
|---|---|---|---|
| `dist_health_ok` | protocol | PASS | health 200 canonical, protocol themis-dist/1.0, node node-a |
| `dist_exports_list_sorted_no_leak` | protocol | PASS | exports sorted, kind-tagged, and leak no tokens or executable paths |
| `dist_check_config_ok` | config | PASS | check-config accepts both node configs |
| `dist_invalid_configs_rejected` | config | PASS | 22 invalid configs rejected: root grant without audit=DIST-ERR-CAPABILITY-POLICY; derived grant of root-grant class=DIST-ERR-CAPABILITY-POLICY; attenuation parent without requested right=DIST-ERR-CAPABILITY-POLICY; attention rights widening=DIST-ERR-CAPABILITY-POLICY; derived grant with audit marker=DIST-ERR-CAPABILITY-POLICY; grant for caller not in allowed_callers=DIST-ERR-CAPABILITY-POLICY; ... |
| `dist_loopback_bind_refused` | authority | PASS | non-loopback bind refused with DIST-ERR-BIND |
| `dist_usage_errors` | protocol | PASS | usage errors exit 2 with DIST-ERR-USAGE (10 variants) |
| `dist_unknown_path_and_method` | protocol | PASS | unknown path 404 DIST-ERR-NOT-FOUND; wrong methods 405 DIST-ERR-METHOD |
| `dist_malformed_dispatch_bodies` | protocol | PASS | malformed, closed-record and field-validation dispatch bodies are 400 DIST-ERR-SCHEMA |
| `dist_body_limit` | limits | PASS | dispatch body above --max-body-bytes is 413 DIST-ERR-BODY-LIMIT |
| `dist_request_read_timeout` | timeouts | PASS | server request-read deadline expired -> 408 DIST-ERR-REQUEST-TIMEOUT |
| `dist_dispatch_add` | dispatch | PASS | math.add(2,3)=5 over real loopback; CLI and raw HTTP agree |
| `dist_dispatch_typed_values` | dispatch | PASS | text and value-typed parameters bind and evaluate deterministically |
| `dist_dispatch_deterministic` | dispatch | PASS | identical dispatch produced byte-identical response, sha256=25fac89a28b6efea |
| `dist_export_not_found` | dispatch | PASS | unknown export is 404 DIST-ERR-EXPORT-NOT-FOUND for an authorized caller |
| `dist_args_errors` | dispatch | PASS | arity and declared-type violations are DIST-ERR-ARGS with deterministic messages |
| `dist_remote_failure_deterministic` | dispatch | PASS | division by zero is 422 DIST-ERR-REMOTE with a deterministic message |
| `dist_invocation_timeout` | timeouts | PASS | invocation timeout fired at 120 ms (DIST-ERR-TIMEOUT); timeout_ms clamps to node max |
| `dist_cancel_cli` | cancellation | PASS | scheduled cancel-after-ms cancelled the in-flight dispatch (DIST-ERR-CANCELLED) |
| `dist_cancel_raw_authority_and_unknown` | cancellation | PASS | out-of-band cancel: wrong capability/caller AUTHORITY, matching capability cancels, dispatch CANCELLED, re-cancel UNKNOWN-REQUEST |
| `dist_duplicate_request_id` | dispatch | PASS | duplicate in-flight request id is 409 DIST-ERR-DUPLICATE-REQUEST; id reusable after completion |
| `dist_capability_missing` | authority | PASS | missing capability is 401 DIST-ERR-UNAUTHORIZED; omitted field is SCHEMA |
| `dist_capability_unknown` | authority | PASS | unknown capability is 403 DIST-ERR-CAPABILITY-DENIED without echoing the token |
| `dist_capability_policy_denials` | authority | PASS | rights and class mismatches are DIST-ERR-CAPABILITY-DENIED; matching network grant passes |
| `dist_authority_caller_checks` | authority | PASS | unlisted caller and capability/caller mismatch are DIST-ERR-AUTHORITY; allowed other caller passes |
| `dist_exec_themis_bridge` | exec | PASS | process-isolated themis-build executable (themis_main -> 42) dispatched; exit status mapped to 42 |
| `dist_exec_capability_required` | exec | PASS | exec export requires an audited process_control capability; generic/absent grants are denied |
| `dist_exec_timeout` | exec | PASS | exec child killed at the invocation deadline (DIST-ERR-TIMEOUT) |
| `dist_exec_cancellation` | exec | PASS | exec child killed on out-of-band cancellation (DIST-ERR-CANCELLED) |
| `dist_exec_signal_failure` | exec | PASS | child terminated by a signal has no exit status -> 422 DIST-ERR-EXEC |
| `dist_exec_spawn_failure` | exec | PASS | missing executable at spawn time is 422 DIST-ERR-EXEC (spawn failed: executable not found) |
| `dist_cluster_routing_deterministic` | cluster | PASS | 8 request ids routed to both nodes by SHA-256(request_id) mod 2, deterministically |
| `dist_client_transport_timeout` | timeouts | PASS | client transport deadline -> DIST-ERR-CLIENT-TIMEOUT for a non-responding node |
| `dist_client_connection_refused` | timeouts | PASS | connection refused -> DIST-ERR-CONNECTION; non-loopback URL -> DIST-ERR-USAGE |
| `dist_client_protocol_error` | protocol | PASS | non-JSON 200 response -> DIST-ERR-PROTOCOL |
| `dist_segmented_requests_and_expect` | transport | PASS | delayed connect, segmented head, segmented body, Expect: 100-continue and a streamed dispatch body all served |
| `dist_request_read_trickle_deadline` | timeouts | PASS | idle connection timed out at the 400 ms deadline; a trickled head did not extend it |
| `dist_host_origin_policy` | authority | PASS | hostile Host/Origin reads and dispatch are 403 DIST-ERR-AUTHORITY; missing Host is DIST-ERR-SCHEMA; localhost Host and same-port loopback Origin are accepted |
| `dist_content_type_policy` | authority | PASS | dispatch/cancel bodies require application/json (charset parameters accepted); text/plain and missing types are 400 DIST-ERR-SCHEMA |
| `dist_deep_json_rejected` | limits | PASS | 30000-deep JSON is 400 DIST-ERR-SCHEMA (nesting depth), depth 257 is rejected, nodes survive; deep config is DIST-ERR-CONFIG |
| `dist_cluster_cancel_after_ms` | cancellation | PASS | cluster --cancel-after-ms cancels an in-flight dispatch and a long delay does not slow a successful call |
| `dist_duration_bounds` | limits | PASS | timeouts above 3,600,000 ms and drain above i64::MAX are usage errors; i64::MAX drain echoes exactly and exits |
| `dist_oversized_config_rejected` | limits | PASS | 5 MiB sparse node config is rejected by the length bound with DIST-ERR-CONFIG before announcement |
| `dist_client_closed_envelope_rejection` | protocol | PASS | dispatch and health responses with extra record members are rejected as DIST-ERR-PROTOCOL |
| `dist_header_strictness` | limits | PASS | signed/duplicate/space-before-colon Content-Length and an oversized head are 400 DIST-ERR-SCHEMA |
| `dist_shutdown_drain_expiry_kills_exec` | shutdown | PASS | at drain expiry the node cancels in-flight dispatches, returns DIST-ERR-CANCELLED, kills and reaps the exec child and exits 0 quickly |
| `dist_connection_limit_overload` | connections | PASS | with --max-connections 2 and two slow dispatches in flight, a third request receives 503 DIST-ERR-OVERLOADED with Retry-After: 1 and a canonical error record, deterministically; both in-flight dispatches complete and the node shuts down cleanly |
| `dist_connection_limit_burst` | connections | PASS | 16 concurrent over-limit clients were all rejected 503 DIST-ERR-OVERLOADED with Retry-After: 1 while both handler slots were held; the node recovered after the slots were released |
| `dist_connection_limit_bounds` | connections | PASS | --max-connections 0, 4097 and a non-integer are usage errors; a limit of 1 starts, serves health and shuts down |
| `dist_graceful_shutdown_drains` | protocol | PASS | shutdown drains in-flight dispatch to completion, exits 0; later requests fail DIST-ERR-CONNECTION |

## Numerical notes

- Deterministic dispatch: two identical `math.add` calls returned byte-identical canonical responses; the recorded response SHA-256 was `25fac89a28b6efea...` (first 16 hex characters in the case evidence).
- Invocation timeout: `slow.wait` with a 120 ms timeout returned `DIST-ERR-TIMEOUT` well under 1 s; a `timeout_ms` of 100000 clamped to the node maximum of 10000 ms in the response.
- Cancellation: CLI `--cancel-after-ms 150` (call and cluster) and raw out-of-band cancel both returned `DIST-ERR-CANCELLED` well under 1.2 s; executable children were killed and reaped at the deadline, on cancel and at shutdown drain expiry.
- Drain expiry: with `--drain-timeout-ms 150` an in-flight `exec.slow` child (a 5 s `sleep`) was killed and reaped; the node exited 0 in under 3 s and the recorded child pid no longer existed.
- Config validation: 22 invalid node configurations were rejected with the expected `DIST-ERR-CAPABILITY-POLICY` or `DIST-ERR-CONFIG` code; the positive config had 9 exports and 7 capability grants; a 30000-deep config and a 5 MiB sparse config are `DIST-ERR-CONFIG`.
- Cluster routing: for request ids `route-0` to `route-7`, Python computed the first eight bytes of SHA-256 as a big-endian integer modulo 2 independently and the node selected by the CLI matched every time; both nodes were selected and produced the node-specific results 5 and 1005.
- Deep JSON and headers: 30000 nested arrays (60000 bytes) and depth 257 are deterministic 400 `DIST-ERR-SCHEMA`; signed/duplicate/space-before-colon `Content-Length` and an 8196-byte head are 400 `DIST-ERR-SCHEMA`; nodes remain responsive.
- Error determinism: repeated malformed bodies, repeated div-by-zero failures and repeated deep-JSON failures produced byte-identical canonical error records. Response records contain no elapsed time, clock time or random value.

- Connection limits: with `--max-connections 2`, two `slow.wait` dispatches held both handler slots and every over-limit request received the same canonical 503 `DIST-ERR-OVERLOADED` body with `Retry-After: 1`; both in-flight dispatches completed with their results. The burst case used 16 concurrent over-limit clients and all 16 were rejected while only the two admitted dispatches ran. After the slots were released, health returned 200 again. Overload responses are transport-level admissions: no request is read or parsed, so the Host/Origin/media-type policy does not apply to them, and the response write is bounded to 250 ms followed by a bounded drain (at most 65536 bytes or 25 ms) so a normal client can read the 503 before close.
- Handler threads: connection admission is checked before a thread is spawned; at most `--max-connections` handler threads plus the accept loop exist. Over-limit connections are rejected inline on the accept loop, and the 16-client burst did not start handler threads for the rejected clients. No OS thread-count assertion is made by the suite (the environment does not permit `ps`), so bounding is verified by the limiter unit test, the acceptance loop structure and the burst case.

- Runtime resource contract: `THEMIS_RESOURCE_CPU_BUDGET_US=0` made `serve` exit 2 with `error[DIST-ERR-USAGE]` and `RES-E-CPU-BUDGET-FORMAT` before announcement; with a 1 us budget the in-process `math.add` dispatch `req-cpu-budget` returned 422 `DIST-ERR-RESOURCE` with `dispatch 'req-cpu-budget' exceeded the CPU budget of 1 us at an evaluation checkpoint`; health, a second dispatch and shutdown then succeeded. The 100000-step budget remains a separate `DIST-ERR-RESOURCE` path. This evidence is from `cargo test -p themis-dist` on 2 January 2027, not from a new Python case.
- Exec-bridge adaptive poll and spawn floor: with 60 timed repeats after 8 warmups (three alternating runs per binary) on an Apple M4 arm64 host, direct spawn floor medians were 3.84 ms (baseline `2cda6c5`) and 3.83 ms (adaptive), immediate-exit dispatch medians 9.01 ms -> 6.02 ms (-3.0 ms, 1.50x), dispatch p95 10.8 ms -> 7.5 ms, and dispatch-minus-spawn medians 5.12 ms -> 2.18 ms. The fixed baseline loop checked every 5 ms; the adaptive loop checks at 1 ms for the first four sleeps then at the 5 ms bound, so the steady-state bound and worst-case cancel/deadline observation (~5 ms) are unchanged. Measurements are single-host snapshots; absolute values vary with host load.
- Exec-bridge path validation: relative/missing/directory/non-executable paths are rejected at config load (`DIST-ERR-CONFIG`); absolute and symlink paths are accepted without canonicalization. No metadata or resolved symlink target is cached: repointing a symlink after load changed the result from 7 to 9, chmod/removal produced `DIST-ERR-EXEC` spawn failures with the node healthy, restoring/recreating the executable worked again, and shutdown was clean.
## Recorded limitations

The normative list is THEMIS-DIST-001 section 10. In particular: nodes execute the declared expression language and process-isolated host executables, not compiled Themis modules, TIR, bytecode or stdlib units; there is no scheduler, discovery, replication, retry, failover, persistence or consensus; cluster routing is a deterministic client hash only; the executable bridge is nullary, inherits environment and working directory, captures no output, applies no memory or CPU quota itself and kills only the direct child (children inherit `THEMIS_RESOURCE_*`; any enforcement is the child runtime's or wrapper's own); it polls the child at 1 ms for the first four checks then the steady 5 ms bound (maximum cancellation/deadline observation still about 5 ms), and validates the executable path only at config load without canonicalizing or caching a resolved target/metadata (each spawn resolves the path afresh; a post-load removal, chmod or symlink repoint is observed as 422 `DIST-ERR-EXEC` or a new result with the node remaining healthy); capability tokens are literal configuration with no issuance, rotation, expiry, revocation or audit log; no TLS and no non-loopback networking; no chunked transfer or response streaming; thread per connection bounded by `--max-connections` (default 128, range 1 to 4096): at most that many handler threads run, an over-limit connection receives 503 `DIST-ERR-OVERLOADED` with `Retry-After: 1` without starting a handler, and a shutdown request needs a handler slot so admin shutdown can receive 503 until a slot is released; overload responses bypass Host/Origin/media-type validation because no request is parsed, and the accept loop spends at most 250 ms writing one and at most 25 ms / 65536 bytes draining the over-limit request; at the drain deadline remaining in-flight dispatches are cancelled and up to 500 ms of grace is allowed for child kill/reap before remaining threads are detached; SHA-256 only for routing; JSON nesting is capped at 256; no published JSON Schema or fixture directory; and the runtime resource contract is a partial slice: the node validates ambient `THEMIS_RESOURCE_*` at startup (invalid -> `DIST-ERR-USAGE`, exit 2), enforces the process CPU budget for in-process expressions (first evaluated step and every 64 steps; overrun -> 422 `DIST-ERR-RESOURCE` with the deterministic CPU-budget message, active request removed, node alive) with explicit-rate cooperative checkpoint throttling and the independent 100000-step `DIST-ERR-RESOURCE` budget, and when a memory limit is explicitly configured charges estimated request-payload bytes before admission and result-value bytes after evaluation through `InvocationMemory` (released on every path; overrun -> 422 `DIST-ERR-RESOURCE` memory message; node alive); temporary expression values and parsed JSON/HTTP buffers, jobs/task/thread caps and per-invocation overrides are not accounted/enforced and in-process overruns map to 422 rather than fail-fast exit 70/71. The Host/Origin and JSON media-type policy is a browser/DNS-rebinding boundary, not authentication against other local processes; caller authority and capability values remain required.
