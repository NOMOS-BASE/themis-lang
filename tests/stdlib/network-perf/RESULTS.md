# tests/stdlib/network-perf -- run results

**Non-normative measurement snapshot.** Wall times, throughput and
latency depend on this host, page cache and scheduler load; no pass/fail
depends on a timing value. Deterministic checks assert counters, exit
statuses and the TLS rotation refusal.

## Source state

- Repository HEAD: `8faff0c2d4be34a1b9fd8cec20fe94a4253ab164`
- Working tree dirty at measurement: `True` (17 changed paths)
- Host: Darwin arm64, 10 CPUs, 27.3.0
- Date (UTC): 2027-01-02

## Replay

```
python3 tests/stdlib/network-perf/run_network_perf_suite.py --baseline-bin <baseline-network-bench>
```

## Checks

| Check | Result | Detail |
|---|---|---|
| `workload-tls-loopback-1` | PASS | 5/5 valid samples; handshakes=128/128 errors=0 |
| `workload-tls-loopback-4` | PASS | 5/5 valid samples; handshakes=256/256 errors=0 |
| `workload-tls-loopback-8` | PASS | 5/5 valid samples; handshakes=256/256 errors=0 |
| `workload-tls-accept-1` | PASS | 5/5 valid samples; handshakes=128/128 errors=0 |
| `workload-tls-roundtrips` | PASS | 5/5 valid samples; completed=2000/2000 echoed=8192000/8192000 bytes=16384000/16384000 errors=0 |
| `workload-http-keepalive-1` | PASS | 5/5 valid samples; completed=400/400 server_requests=400/400 server_connections=1/1 errors=0 |
| `workload-http-close-1` | PASS | 5/5 valid samples; completed=100/100 server_requests=100/100 server_connections=100/100 errors=0 |
| `workload-http-keepalive-4` | PASS | 5/5 valid samples; completed=400/400 server_requests=400/400 server_connections=4/4 errors=0 |
| `workload-http-close-4` | PASS | 5/5 valid samples; completed=100/100 server_requests=100/100 server_connections=100/100 errors=0 |
| `workload-http-tls-keepalive-1` | PASS | 5/5 valid samples; completed=200/200 server_requests=200/200 server_connections=1/1 errors=0 |
| `workload-http-tls-close-1` | PASS | 5/5 valid samples; completed=50/50 server_requests=50/50 server_connections=50/50 errors=0 |
| `workload-worker-blocking` | PASS | 3/3 valid samples; workers=4 blockers=4 running=4 blocked_completed=0 blocked_queued=1 probe_status=0 |
| `workload-tls-rotate` | PASS | 1/1 valid samples; first=5 second=-7 (expected >0, -7; resumed session must not bypass verification) |

## Measurements (medians; non-normative)

| Workload | Median s | Throughput/s | p50 us | p99 us |
|---|---:|---:|---:|---:|
| `tls-loopback-1` | 0.2665 | 480.2 | - | - |
| `tls-loopback-4` | 0.2381 | 1075.2 | - | - |
| `tls-loopback-8` | 0.2419 | 1058.2 | - | - |
| `tls-accept-1` | 0.2702 | 473.8 | - | - |
| `tls-roundtrips` | 0.0677 | 29547.8 | 23.0 | 54.0 |
| `http-keepalive-1` | 0.0138 | 28996.0 | 14.0 | 46.0 |
| `http-close-1` | 0.0142 | 7028.4 | 39.0 | 64.0 |
| `http-keepalive-4` | 0.0117 | 34132.6 | 49.0 | 106.0 |
| `http-close-4` | 0.0087 | 11465.3 | 76.0 | 148.0 |
| `http-tls-keepalive-1` | 0.0168 | 11880.7 | 18.0 | 39.0 |
| `http-tls-close-1` | 0.1203 | 415.7 | 48.0 | 86.0 |
| `worker-blocking` | 0.1660 | - | - | - |
| `tls-rotate` | 0.0151 | - | - | - |

## Baseline comparison (d119ac1 baseline binary; non-normative)

| Workload | Baseline s | Current s | Wall speedup | p50 baseline -> current (us) |
|---|---:|---:|---:|---|
| `tls-loopback-1` | 0.2863 | 0.2665 | 1.07x | - |
| `tls-loopback-4` | 0.2424 | 0.2381 | 1.02x | - |
| `tls-loopback-8` | 0.2452 | 0.2419 | 1.01x | - |
| `tls-accept-1` | 0.6318 | 0.2702 | 2.34x | - |
| `tls-roundtrips` | 0.0651 | 0.0677 | 0.96x | 22.0 -> 23.0 |
| `http-keepalive-1` | 0.0161 | 0.0138 | 1.17x | 19.0 -> 14.0 |
| `http-close-1` | 0.2990 | 0.0142 | 21.01x | 2946.0 -> 39.0 |
| `http-keepalive-4` | 0.0119 | 0.0117 | 1.01x | 40.0 -> 49.0 |
| `http-close-4` | 0.0787 | 0.0087 | 9.02x | 2924.0 -> 76.0 |
| `http-tls-keepalive-1` | 0.0207 | 0.0168 | 1.23x | 42.0 -> 18.0 |
| `http-tls-close-1` | 0.2349 | 0.1203 | 1.95x | 50.0 -> 48.0 |
| `worker-blocking` | 0.1630 | 0.1660 | 0.98x | - |
| `tls-rotate` | 0.0196 | 0.0151 | 1.30x | - |

## Notes

- `tls-loopback-*` is an in-process loopback pair (server thread spawned by
  `themis_rt_tls_loopback`); `tls-accept-1` uses a persistent listener plus
  `tls_accept`/`tls_handshake`. Both remain blocking calls; the task pool
  executes `connections` tasks up to the pinned 4 workers.
- `http-*` runs real HTTP/1.1 request/response wire bytes over TCP (or TLS
  with `--tls`). Keepalive reuses one connection for all requests; close
  opens and closes a connection per request. The stdlib HTTP server serves
  one request per connection, so its current behaviour is the `close` shape.
- `worker-blocking` fills all 4 workers with blocking receives, submits one
  CPU task, and observes that it stays queued (`blocked_completed == 0`)
  until the sockets are unblocked.
- `tls-rotate` is a security regression probe: the same endpoint serves the
  trusted certificate, then an untrusted certificate. A resumed session must
  not make the second verified handshake succeed. This is the reason the
  SecureTransport session-reuse prototype is not enabled.
