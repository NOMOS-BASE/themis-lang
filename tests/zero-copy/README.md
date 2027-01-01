# tests/zero-copy -- direct host-read (zero-copy) evidence

Design-only placeholder for task-23; the implementation and this runner land
after the lead GO (and after the selfhost-dev output-sink commit). The
authoritative design, ABI rows, lifetime rules and test matrix are in
[`docs/design/zero-copy-host-buffers.md`](../../docs/design/zero-copy-host-buffers.md).

Planned contents:

- `run_zero_copy_suite.py` -- builds/uses the release `themis-build`, runs the
  host-runtime zero-copy tests, runs the selected stdlib large/zero-copy
  fixtures with `THEMIS_RT_STATS=1`, parses the `themis-rt-stats:` stderr line
  from the harness JSON report and asserts zero host-buffer allocations and
  zero `buf_copy` calls/bytes with nonzero direct-read calls/bytes. Writes
  deterministic `RESULTS.json` and `RESULTS.md`.
- `RESULTS.json`, `RESULTS.md` -- recorded counters and pass/fail per case
  after implementation.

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
regression gate for all existing fixtures and APIs.
