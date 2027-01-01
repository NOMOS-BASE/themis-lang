# tests/zero-copy -- direct host-read (zero-copy) evidence

Task-23 evidence harness. `run_zero_copy_suite.py` is in place as the
scaffolding for the lead-GO implementation; the host-runtime counters and the
direct-into symbols it parses land with the implementation after the
selfhost-dev output-sink commit. The authoritative design, ABI rows, lifetime
rules and test matrix are in
[`docs/design/zero-copy-host-buffers.md`](../../docs/design/zero-copy-host-buffers.md).

Contents:

- `run_zero_copy_suite.py` -- builds the stdlib QA harness, runs
  `cargo test -p themis-host-runtime --test zero_copy -- --test-threads=1`,
  runs the selected stdlib fixtures through the harness with
  `THEMIS_RT_STATS=1`, parses the `themis-rt-stats:` line from the harness JSON
  `stderr` field and asserts `host_buf_allocations == 0`,
  `buf_copy_calls == 0`, `buf_copy_bytes == 0`, at least one direct read call
  and the case's expected direct-read bytes. It writes deterministic
  `RESULTS.json` and `RESULTS.md` (revision and counters, no timestamps or
  elapsed times). `--no-write` and `--json` are supported.
- `RESULTS.json`, `RESULTS.md` -- recorded counters and pass/fail per case
  after implementation.

Pin list for the ABI 0.6.0 / stdlib 0.0.9 update (lead updates the release,
post-v1 and documentation-index pins at freeze): `spec/abi/themis-abi-arm64.md`
(0.6.0, 69 published rows) and `spec/stdlib/themis-stdlib.md` (0.0.9) are updated here;
`compiler/crates/llvm/src/host_bindings.rs` (`BINDINGS_ABI_ARTIFACT_VERSION`,
`HOST_SYMBOLS`), `std/host-bindings.json` (`abi_artifact_version`, new
bindings), `tests/stdlib/harness/tests/harness_integration.rs` (ABI count 69
when the three output-sink rows land, synthetic manifest version 0.6.0),
`tests/post-v1/run_post_v1_suite.py` and `tests/post-v1/RESULTS.*`,
`tests/stdlib/RESULTS.*`, `docs/README.md`, `docs/technical-roadmap.md`,
`docs/plan/build-plan.md`, `docs/feature-roadmap.md`, `spec/documentation-index.md`
and release docs are the remaining pins.

Required host-runtime evidence (in `compiler/crates/host-runtime/tests/zero_copy.rs`):
direct-into file/socket/TLS/UDP/DNS/dir tests with payload and counter
assertions, negative/refusal cases, and `host_buffer_fallback_counters`
proving the old `*_bytes` + `buf_copy` path increments
`host_buf_allocations`/`buf_copy_bytes` while the direct path leaves them at
zero.

Planned proof matrix (once implemented):

| Path | Direct host symbol | Fixture/evidence | Required counters |
|---|---|---|---|
| file | `_themis_rt_fs_read` (new text-buffer binding) | `std.fs.file/positive/large_zero_copy_read` | host buffers 0, buf_copy 0, direct calls/bytes > 0 |
| TCP socket | `_themis_rt_net_recv_into` | `std.net.socket/positive/large_zero_copy_recv` | as above |
| TLS | `_themis_rt_net_recv_into` on TLS handles | `std.net.tls/positive/large_zero_copy_recv` | as above |
| UDP socket | `_themis_rt_net_udp_recv_into` | existing `std.net.socket/positive/recv_bytes_loopback` UDP segment | as above |
| DNS | `_themis_rt_net_resolve_addr_into` | `std.net.dns/positive/address_formatting`, `negative/resolve_addr_buffer_too_small` | as above |
| directory name | `_themis_rt_fs_dir_name_into` | `std.fs.dir/positive/dir_lifecycle` | host buffers 0, buf_copy 0 |
| protocols/server | `_themis_rt_net_recv_into` | existing `std.proto.{http,websocket}`, `std.http.server` receive fixtures | host buffers 0, buf_copy 0 |
| fallback (old path) | `_themis_rt_*_bytes` + `_themis_rt_buf_copy` | host-runtime fallback counter test | host buffers > 0, buf_copy bytes > 0 |

The full stdlib suite (`python3 tests/stdlib/run_stdlib_suite.py`) remains the
regression gate for all existing fixtures and APIs. The spec pins this change
touches are ABI 0.6.0 (69 published symbols: four direct-into + `_themis_rt_alloc_checked` + three output-sink; `tests/post-v1` and release docs
are updated by the lead at freeze) and THEMIS-STDLIB-001 0.0.9.
