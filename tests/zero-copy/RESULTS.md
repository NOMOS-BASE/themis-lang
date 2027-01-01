# tests/zero-copy -- run results

## Source state

- Repository HEAD at the recorded run: `86cbf8cf7f1a97929b8c59ee1e0d133205a09f12`.
- Standard-library artifact: `spec/stdlib/themis-stdlib.md`, version 0.0.9 (parsed at run time).
- ABI artifact: `spec/abi/themis-abi-arm64.md`, version 0.6.0, 69 host runtime symbols (parsed at run time).
- Date: 2027-01-01 (Asia/Ho_Chi_Minh).

## Replay

```
python3 tests/zero-copy/run_zero_copy_suite.py
```

## Summary

- Status: `complete`
- Host-runtime zero-copy test target: `pass`
- Fixture cases: total 12, passed 12, failed 0, error 0

## Fixture cases

| Fixture | Outcome | host_buf_allocations | buf_copy_calls | buf_copy_bytes | direct_read_calls | direct_read_bytes | Detail |
|---|---|---:|---:|---:|---:|---:|---|
| `std.fs.file/positive/large_zero_copy_read` | pass | 0 | 0 | 0 | 2 | 1048576 | ok |
| `std.fs.file/positive/file_lifecycle` | pass | 0 | 0 | 0 | 3 | 12 | ok |
| `std.net.socket/positive/large_zero_copy_recv` | pass | 0 | 0 | 0 | 32 | 262144 | ok |
| `std.net.socket/positive/recv_bytes_loopback` | pass | 0 | 0 | 0 | 4 | 18 | ok |
| `std.net.tls/positive/large_zero_copy_recv` | pass | 0 | 0 | 0 | 32 | 262144 | ok |
| `std.net.tls/positive/verify_by_default_handshake` | pass | 0 | 0 | 0 | 2 | 8 | ok |
| `std.fs.dir/positive/dir_lifecycle` | pass | 0 | 0 | 0 | 1 | 9 | ok |
| `std.net.dns/positive/address_formatting` | pass | 0 | 0 | 0 | 6 | 15 | ok |
| `std.net.dns/negative/resolve_addr_buffer_too_small` | pass | 0 | 0 | 0 | 1 | 0 | ok |
| `std.proto.http/positive/loopback_exchange` | pass | 0 | 0 | 0 | 2 | 89 | ok |
| `std.proto.websocket/positive/upgrade_frame_loopback` | pass | 0 | 0 | 0 | 6 | 311 | ok |
| `std.http.server/positive/drain_dynamic_body` | pass | 0 | 0 | 0 | 6 | 239 | ok |

## Host-runtime zero-copy tests

```
test fs_read_into_direct_large_no_host_buffer ... ok
test host_buffer_fallback_counters ... ok
test net_recv_into_loopback_tcp_no_host_buffer ... ok
test net_recv_into_loopback_tls_no_host_buffer ... ok
test net_resolve_addr_into_formats_and_refuses_small_buffer ... ok
test net_udp_recv_into_no_host_buffer ... ok
test stats_reset_and_capability_release_are_clean ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.01s
     Running tests/zero_copy.rs (target/debug/build/themis-host-runtime/31d0aef2ac9a3904/out/zero_copy-31d0aef2ac9a3904)
```

