# Blocking network/TLS I/O measurement and readiness optimization

**Status:** Implemented low-risk optimization (poll-based accept readiness plus
TCP_NODELAY); TLS session reuse evaluated and deliberately not enabled;
non-blocking event-loop path evaluated as a design with a recommendation and
no ABI change.
**Date:** 2 January 2027.
**Scope:** `compiler/crates/host-runtime/src/macos.rs`,
`tests/stdlib/network-perf/`, `docs/design/runtime-performance-plan.md`
section 5.1. No change to `std/net`, `std/proto` or `std/http` source, no ABI
symbol change (still 69 published symbols), no new capability.
**Evidence:** [`tests/stdlib/network-perf/RESULTS.md`](../../tests/stdlib/network-perf/RESULTS.md)
and [`RESULTS.json`](../../tests/stdlib/network-perf/RESULTS.json); the
fixture is `tests/stdlib/network-perf/fixtures/network_bench/` and the runner
is `tests/stdlib/network-perf/run_network_perf_suite.py`.

## 1. Question and method

The remaining network question after the zero-copy and scheduler work was
whether blocking host calls (`net_recv_into`, `net_send`, `tls_handshake`,
`tls_accept`, `net_accept`) actually hurt application latency and throughput,
and whether the runtime should invest in TLS session reuse, connection
pooling, HTTP copy reduction, or a non-blocking event loop.

The benchmark fixture is a standalone Rust binary linking the public
`themis-host-runtime` crate. It drives the same host calls that the
standard-library modules bind, and prints one JSON counter line per run. The
Python runner runs each workload several times, validates the counters, and
measures wall time and latency. All timings below are **non-normative**
single-host loopback observations, not thresholds.

Workloads (all with `THEMIS_RESOURCE_JOBS=4` unless noted):

| Workload | What it drives |
|---|---|
| `tls-loopback-1` | 128 sequential `themis_rt_tls_loopback` handshakes (in-process server thread) |
| `tls-loopback-4` | 256 loopback handshakes as four scheduler tasks |
| `tls-loopback-8` | 256 loopback handshakes as eight scheduler tasks on four workers |
| `tls-accept-1` | 128 repeated `net_connect` + `tls_handshake` against a persistent listener whose server thread calls `tls_accept` |
| `tls-roundtrips` | 2,000 x 4 KiB echo roundtrips over one established TLS loopback pair |
| `http-keepalive-1` | 400 HTTP/1.1 request/response exchanges over one TCP connection |
| `http-close-1` | 100 HTTP/1.1 exchanges, one connection per exchange |
| `http-keepalive-4` | 4 concurrent task clients, 100 requests each, one connection each |
| `http-close-4` | 4 concurrent task clients, 25 requests each, one connection per request |
| `http-tls-keepalive-1` | 200 HTTP/1.1 exchanges over one TLS connection |
| `http-tls-close-1` | 50 HTTP/1.1 exchanges, one TLS connection per exchange |
| `worker-blocking` | four pool workers blocked in `net_recv_into` while a CPU task is submitted |
| `tls-rotate` | security probe: same endpoint serves the trusted certificate, then an untrusted certificate |

The baseline binary was built from the clean v0.6.0 release revision
`d119ac1`; the comparison binary was built from the optimized tree. Both use
the same benchmark source and host, so the baseline/current delta is
attributable to the host-runtime changes below.

## 2. What the measurements show

Medians from the recorded run (see `RESULTS.md` for all samples and the full
comparison table):

| Workload | Baseline wall s | Current wall s | Speedup | Baseline p50 -> current p50 |
|---|---:|---:|---:|---|
| `http-close-1` (100 req) | 0.2990 | 0.0142 | **21.0x** | 2946 us -> 39 us |
| `http-close-4` (100 req) | 0.0787 | 0.0087 | **9.0x** | 2924 us -> 76 us |
| `http-keepalive-1` (400 req) | 0.0161 | 0.0138 | 1.17x | 19 us -> 14 us |
| `http-keepalive-4` (400 req) | 0.0119 | 0.0117 | 1.01x | 40 us -> 49 us |
| `http-tls-keepalive-1` (200 req) | 0.0207 | 0.0168 | 1.23x | 42 us -> 18 us |
| `http-tls-close-1` (50 req) | 0.2349 | 0.1203 | **1.95x** | 50 us -> 48 us |
| `tls-accept-1` (128 handshakes) | 0.6318 | 0.2702 | **2.34x** | n/a |
| `tls-loopback-1` (128 handshakes) | 0.2863 | 0.2665 | 1.07x | n/a |
| `tls-loopback-4` (256 handshakes) | 0.2424 | 0.2381 | 1.02x | n/a |
| `tls-loopback-8` (256 handshakes) | 0.2452 | 0.2419 | 1.01x | n/a |
| `tls-roundtrips` (2,000 x 4 KiB) | 0.0651 | 0.0677 | 0.96x | 22 us -> 23 us |
| `worker-blocking` | 0.1630 | 0.1660 | 0.98x | n/a |

Interpretation:

- **Connection establishment, not steady-state I/O, was the blocking-path
  hot spot.** `accept_one` waited for incoming connections with a fixed
  `sleep(rem.min(2 ms))` loop. A request/response peer that connects and
  immediately writes therefore paid up to 2 ms of artificial latency before
  the server even accepted. The close-per-request HTTP workload paid this on
  every request: p50 2.95 ms, 100 requests in 0.299 s. A readiness `poll(2)`
  wait removes the sleep delay while preserving the same timeout and
  cancellation checks.
- **Steady-state keep-alive is already fast.** One connection sustains about
  29k HTTP/1.1 request/response exchanges per second on this loopback host
  with 14 us p50 in the recorded capture (about 44k/s in a quieter earlier
  capture). TLS keep-alive reaches about 11.9k exchanges/s and 18 us p50
  after the accept change. HTTP parsing/serialization does not appear as a
  dominant cost at this scale (see section 4).
- **TLS accept/handshake is still the largest per-connection cost.**
  `tls-accept-1` is about 474 handshakes/s after the accept fix in the
  recorded capture; TLS connection-per-request remains about 2.4 ms per
  exchange (`http-tls-close-1`) versus about 60-80 us per request over one
  reused TLS connection (`http-tls-keepalive-1`). The accept poll change
  improves the handshake path, but a full handshake still costs far more than
  a request on an established connection.
- **Blocking calls scale with workers and then saturate.** `tls-loopback-1`
  does about 480 handshakes/s; four scheduler tasks reach about 1,075/s
  (roughly 2.2x). Eight tasks on four workers (256 handshakes in 0.242 s)
  do not improve per-handshake throughput over four tasks, because the extra
  blocking calls wait for workers. This is the expected shape of blocking
  calls on a bounded pool: enough workers hide I/O latency; beyond that,
  queued work waits.
- **Blocking workers starve CPU work.** In `worker-blocking`, all four
  workers wait in `net_recv_into`; a CPU task submitted afterwards stays
  queued for the 150 ms observation window (`blocked_completed=0`,
  `blocked_queued=1`), while the same task completes in about 156 us with
  idle workers (about 119 us immediately after unblocking in the recorded
  capture; earlier captures were 61-84 us). When all workers are blocked on idle sockets, even a trivial
  CPU task cannot run until a socket becomes ready or a worker is freed.

## 3. Implemented optimization: poll-based accept readiness + TCP_NODELAY

Implemented in `compiler/crates/host-runtime/src/macos.rs`:

1. **`accept_one` uses `poll(2)` for readiness instead of a sleep loop.**
   The listener is non-blocking; `poll(POLLIN)` waits for readability in
   slices of at most 2 ms, then `accept()` returns the waiting stream. Timeout
   still maps to `-3`; cancellation is still checked before each wait and
   between slices and maps to `-4`; `EINTR` is retried. The 2 ms slice cap
   keeps cancellation responsiveness at the previous 2 ms sleep granularity,
   while a connection arriving wakes `poll` immediately rather than waiting
   for the end of a sleep.
2. **`TCP_NODELAY` on connected and accepted TCP streams.** Both
   request/response directions write small records alternately; disabling
   Nagle avoids extra delayed-ACK latency on loopback. A/B measurement on an
   otherwise identical poll-only build showed the 100-request close workload
   p50 falling from roughly 54-62 us to roughly 36-40 us, and keep-alive p50
   from about 33 us to about 30 us; the recorded suite shows the combined
   effect. Bulk stream writes are unaffected (Nagle only delays small
   partial segments).

The combined recorded result is a **21.0x** wall-time improvement for
`http-close-1`, **9.0x** for `http-close-4`, **2.34x** for TLS accept
handshakes and **1.95x** for TLS connection-per-request. The ready-to-use
loopback pair path (`tls-loopback-*`, `tls-roundtrips`) is unchanged in code;
the observed 0.96x-1.07x values are measurement variation, not a claimed
speedup. Run-to-run wall times drift with host load (for example the earlier
capture measured 33.6x / 2.51x for the same two workloads), so the qualitative
result and the deterministic counters are the claims; exact medians belong to
the recorded capture only.

There is **no ABI, capability, error-code or wire-format change**: the same
69 published host symbols, the same `net_accept`/`tls_accept` statuses and the
same verification policy are used. Timeouts, cancellation, capability checks,
TLS verification defaults and zero-copy read counters are unchanged; the
existing host-runtime tests and the full standard-library suite remain the
regression gate. The only TCB-visible effect is that the host-runtime source
changed, so the production archive bytes and hashes of statically linked
executables change; no TCB manifest rule adds a new file or symbol. Downstream
hash pins should be refreshed by the release owner as for any host-runtime
source change.

## 4. TLS session reuse, pooling and HTTP-proto copies

### 4.1 TLS session reuse (prototyped, rejected on safety)

SecureTransport supports session resumption through `SSLSetPeerID`; the
prototype set a client peer ID scoped by verification mode, server name, trust
anchors, remote endpoint and the loopback certificate, and a server peer ID
scoped by the served certificate. On the prototype binary:

- 64 loopback handshakes took about 17.5 ms (0.27 ms each) versus about 110 ms
  for 64 full handshakes (1.8 ms each), roughly 6x per handshake.
- 64 accept handshakes took about 186 ms (2.9 ms each) versus about 337 ms for
  64 full handshakes on the baseline (5.3 ms each).

It was **not enabled** because the rotation probe (`tls-rotate`) showed a
verification bypass. The same listener first served the trusted certificate
and then the untrusted certificate on the same endpoint; the second verified
handshake should return `-7` (untrusted chain) with no session reuse, but the
prototype returned a positive handle for both (`first=5`, `second=7`), and a
loopback untrusted-chain test likewise failed. SecureTransport's in-process
server session cache resumed the earlier session across the certificate
change despite the different server peer ID. We could not find a public
SecureTransport API that isolates the server cache per certificate or forces
re-verification on a resumed session; re-enabling this would require a
per-identity process boundary or a platform API with explicit session/ticket
key scoping, plus cache bounds, eviction and rotation tests. The
`tls-rotate` workload remains in the benchmark as a regression guard: session
reuse must stay off unless a future implementation makes it pass. TLS 1.3 and
Network.framework also do not expose the same peer-ID cache control, so a
future design should not assume this mechanism is portable.

### 4.2 Connection pooling / keep-alive

The standard-library HTTP client already takes a caller-supplied `conn`
handle in `http_client_send` and returns it on success for reuse; the module
is intentionally stateless (`http_pool` is an explicit caller parameter).
The standard-library HTTP server serves one request per connection. The
measurements quantify the remaining gap: TCP connection-per-request is now
cheap after the accept fix (about 89 us per request for 100 exchanges versus
about 21 us per request for 400 keep-alive exchanges), but TLS
connection-per-request remains about 2.0 ms per request versus about 60 us on
a reused TLS connection. **Recommendation:** if TLS connection-per-request
becomes representative, add an explicit keep-alive/connection-pool loop to
the server/header path (bounded idle timeout and cancellation on reuse)
rather than enabling process-global TLS session resumption. No pooling API is
changed in this slice.

### 4.3 HTTP-proto copy reduction

`std/proto/http` already represents parsed request lines and headers as
zero-copy `byte_view` records; `http_parse_request` and `http_header_view` do
not allocate Text slices for the header fields. Remaining candidates are
serializer concatenation chains (`http_serialize_request` builds a request
with nested `text_concat` calls), the server's per-request 1296-byte scratch
Text construction (a chain of doubling `text_concat` calls) and the
`text_slice` copy of the received head in `server_serve_drain`. These are
small (tens to a few kilobytes per request) and the current measurements do
not show HTTP parsing/serialization dominating keep-alive request latency.
They are recorded as future candidates; changing them would touch the
standard-library modules and reloadable export fixtures without a measured
win in this slice.

## 5. Non-blocking readiness/event-loop evaluation

### 5.1 What is implemented now

- Blocking host calls with explicit timeout and cancellation parameters.
- A bounded worker pool (`THEMIS_RESOURCE_JOBS`); the joiner helps execute
  queued jobs so nested spawn/join does not deadlock.
- Zero-copy direct-into reads on file, TCP, TLS and UDP where available.
- Readiness `poll(2)` for listener accept (this slice), which removes
  polling-sleep latency without changing the blocking API.

### 5.2 Event-loop design if it becomes necessary

A non-blocking path would need, at minimum:

1. A readiness API (poll/kqueue on macOS) that waits for one or more socket
   handles with a deadline and observes `task_checkpoint`/scope cancellation.
2. A non-blocking socket mode for send/receive where a would-block result is
   distinct from EOF, timeout and error, and a per-connection user-space
   buffer so partial reads/writes are not lost between readiness waits.
3. Scheduler integration: a reactor owner (per worker or a dedicated poller)
   must not itself block workers, and wakeups must be bounded so one busy
   connection cannot starve others.
4. TLS parity: SecureTransport's `SSLRead`/`SSLWrite` callbacks currently
   accumulate a full requested byte count (this was fixed in task-23). A
   non-blocking TLS path would need a state machine that returns
   `errSSLWouldBlock` with correct partial-buffer accounting for handshake
   and application data; SecureTransport is deprecated, and a future
   platform move would need a new provider decision.
5. Timeout/cancellation parity tests for every new wait point, plus
   verification-default, rotation and failure-path tests.

Adding such a path should be a **new additive capability/ABI increment**, not
a silent change to the existing blocking calls: existing callers rely on
blocking completion, `-3` timeout and `-4` cancellation semantics, and a
non-blocking handle type or readiness-wait symbol is a new authority surface.
A separate capability class (or an explicit `wait` right on the network
capability) keeps fail-closed grants, TCB review and ABI versioning honest;
the published symbol count would change and the TCB manifest/release pins
would need refresh.

### 5.3 Recommendation

**Do not add a separate non-blocking capability/ABI in this slice.** The
measured evidence shows that:

- the artificial accept/sleep latency was the largest avoidable blocking cost
  and is fixed without an ABI change;
- steady-state keep-alive and one-connection TLS are already fast;
- blocking calls scale with the worker count for the tested concurrent
  connections;
- CPU starvation occurs only when all workers are simultaneously blocked on
  idle I/O (`worker-blocking`), and the measured workloads do not show that
  as the common case.

Keep blocking calls, the bounded pool, zero-copy reads and the poll-based
accept path. Revisit an evented readiness path only when an application
profile shows worker saturation by idle sockets (for example, many
long-lived connections beyond the worker count), and then implement it as an
additive capability/ABI behind timeout, cancellation, verification and
rotation parity tests.

## 6. Limits

- Loopback only; no physical network, packet loss, congestion or cross-host
  RTT is measured.
- Client and server run in the same process (and often the same machine);
  scheduler/worker behaviour under production network blocking may differ.
- Timing values are single-host snapshots and are excluded from pass/fail
  decisions; deterministic checks validate counters and the rotation refusal
  only.
- The TLS session-reuse numbers are prototype measurements, not a committed
  implementation; the prototype is preserved for review in the task-67
  internal notes, not in the shipped host runtime.
- `TCP_NODELAY` can increase packet count for workloads that write many tiny
  segments; the measured workloads are request/response and bulk loopback,
  where the latency benefit is clear. A future throughput-only workload
  should re-check this choice.
