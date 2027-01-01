# Distributed runtime conformance suite (THEMIS-DIST-001)

End-to-end suite (49 cases) for the `themis-dist` crate and the distributed runtime of
[`spec/distributed/themis-distributed-runtime.md`](../../spec/distributed/themis-distributed-runtime.md)
(THEMIS-DIST-001 version 0.1.3).

The suite starts two real node processes on ephemeral loopback ports, drives the
`themis-dist` CLI and raw HTTP/1.1 over real sockets, and builds a real Themis
executable with `themis-build` for the process-isolated executable-bridge
cases.

## Exactly what executes

- **Expression exports** (`kind: "expr"`) evaluate the closed deterministic
  expression language of THEMIS-DIST-001 section 4. This is a fixture and wiring
  language for testing dispatch, authority, timeout and cancellation; it is not
  Themis source, TIR, bytecode or a compiled module.
- **Executable exports** (`kind: "exec"`) spawn a host executable as a child
  process (no shell) and map the exit status to the integer result. The suite
  builds a Themis program whose `themis_main () -> Int` returns 42 with
  `themis-build` and dispatches it with an audited `process_control` root
  capability; the expected result is 42. The deadline-kill, cancel-kill and
  drain-expiry-kill cases use a host shell probe (`exec sleep 5`, writing its
  pid) because the suite does not ship a long-running Themis program.
- The suite and the crate do **not** execute TIR, bytecode, `themis-vm`
  modules, `themis-runtime` reloadable units or standard-library modules. See
  THEMIS-DIST-001 section 0.1 and section 10.

## Layout

```text
tests/distributed/run_distributed_suite.py    runner (Python 3 standard library)
tests/distributed/RESULTS.md                  recorded run results
tests/distributed/RESULTS.json                machine-readable recorded results
tests/distributed/FEATURE-MAP.md              requirement to case map
tests/distributed/README.md                   this file
```

The implementation is at `compiler/crates/dist/`; the design report is
`docs/design/distributed-runtime.md`.

## Runner

```text
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/distributed/run_distributed_suite.py --results-json tests/distributed/RESULTS.json
```

The runner builds `themis-dist` with
`cargo build --release --manifest-path compiler/Cargo.toml -p themis-dist`. It
uses `compiler/target/release/themis-build` when present and otherwise attempts
`cargo build --release -p themis-build`. If the tool is still unavailable, the
six `exec` bridge cases are recorded as SKIP with that reason and the remaining
cases still run; the recorded run had the tool present, built the Themis
program and reported 49/49 pass with 0 skipped.

Temporary node configurations, probe scripts, the built Themis program and
server processes live in a scratch directory removed at exit; the runner stops
temporary processes even on failure.

## What it checks

- **Protocol and config:** health, sorted export list with `expr`/`exec` kind
  tags and no token or executable-path disclosure, `check-config` on two valid
  nodes, 22 invalid configuration variants (root audit, derived root grant,
  rights widening, unlisted caller, parent cycle, duplicate token or export,
  policy without `call`, unknown class or right, exec policy/params/path rules,
  bad generation, unknown kind and others), unknown path, wrong method,
  malformed and non-closed dispatch bodies, body limit, request-read timeout,
  loopback bind refusal and usage errors; a 30000-deep config and a 5 MiB
  sparse config are `DIST-ERR-CONFIG`.
- **Transport regressions:** delayed connect, segmented head, segmented body,
  `Expect: 100-continue` with an interim `100 Continue`, a streamed larger
  dispatch body and a trickled head that does not extend the 400 ms total
  request-read deadline.
- **Request authority:** hostile `Host`/`Origin` reads and dispatch are 403
  `DIST-ERR-AUTHORITY`, missing `Host` is 400 `DIST-ERR-SCHEMA`, `localhost`
  and same-port loopback `Origin` are accepted, dispatch/cancel bodies require
  `Content-Type: application/json` (charset accepted; `text/plain` and missing
  types refused before parse).
- **Deep JSON and limits:** 30000-deep dispatch/cancel bodies are deterministic
  400 `DIST-ERR-SCHEMA` and nodes survive; depth 257 rejected; signed, duplicate
  and space-before-colon `Content-Length` and an 8196-byte head are 400;
  over-limit timeout/drain flags are usage errors and an `i64::MAX` drain is
  echoed exactly.
- **Client hardening:** dispatch and health responses with extra record
  members are rejected as `DIST-ERR-PROTOCOL`; export-list entries and the
  closed error record are validated.
- **Dispatch:** `math.add`, `text.greet`, value-typed argument binding,
  byte-identical repeat responses, raw HTTP and CLI agreement, unknown export,
  arity and type errors, deterministic division-by-zero `DIST-ERR-REMOTE`, and
  duplicate in-flight request identifiers with reuse after completion.
- **Capability and authority:** missing capability 401, unknown token 403
  without echo, wrong rights 403 naming the missing right, wrong class 403,
  matching network grant accepted, unlisted caller and caller/token binding
  mismatch 403, allowed second caller accepted, and the exec export requiring an
  audited `process_control` root grant.
- **Timeout and cancellation:** 120 ms invocation timeout, effective timeout
  clamping to the node maximum, CLI `--cancel-after-ms`, raw out-of-band cancel
  with wrong capability and cross-caller refusals, cancel for an unknown request,
  cancellation of expression and executable exports, deadline kill of a child
  process and client transport timeout.
- **Executable bridge:** real `themis-build` executable dispatched (result 42),
  capability policy applied, deadline and cancel kill, signal termination
  `DIST-ERR-EXEC`, and missing executable at spawn `DIST-ERR-EXEC`.
- **Cluster routing and cancellation:** eight request identifiers routed by the
  first eight bytes of `SHA-256(request_id)` as a big-endian integer modulo the
  node count in option order, cross-checked independently in Python, with
  node-specific results and identical repeated responses; `cluster
  --cancel-after-ms` cancels an in-flight dispatch and a 5000 ms cancel delay
  does not slow a fast successful call.
- **Shutdown:** wrong and missing admin credentials, an in-flight dispatch that
  completes during drain, exit status 0, later requests failing
  `DIST-ERR-CONNECTION`, and shutdown of the second node; with a 150 ms drain
  and a 5 s in-flight executable child, the dispatch returns
  `DIST-ERR-CANCELLED`, the child pid is killed and reaped and the node exits 0
  well under the child duration.
- **Connection admission and overload:** with `--max-connections 2` and two slow
  dispatches in flight, a third request receives a deterministic 503 with
  `Retry-After: 1` and a canonical `DIST-ERR-OVERLOADED` error record while both
  in-flight dispatches still complete; 16 concurrent over-limit clients are all
  rejected 503 while only the two handler slots are admitted; the node recovers
  when the slots are released; `--max-connections` 0, 4097 and non-integer
  values are usage errors and a limit of 1 starts, serves health and shuts down.
- **Runtime resource contract (Rust tests, not Python cases):** at node startup
  an invalid ambient `THEMIS_RESOURCE_*` contract (for example
  `THEMIS_RESOURCE_CPU_BUDGET_US=0`) makes `themis-dist serve` exit 2 with
  `DIST-ERR-USAGE` and the `RES-E-*` code in the message; node configuration
  file errors remain `DIST-ERR-CONFIG` exit 1. With a 1 us CPU budget an
  in-process dispatch returns 422 `DIST-ERR-RESOURCE` with the deterministic
  CPU-budget message (the 100000-step `DIST-ERR-RESOURCE` error remains
  independently), while health, a second dispatch and shutdown still succeed.
  Memory quota and value/heap accounting, jobs/task/thread caps and
  per-invocation overrides are not enforced; exec bridge children inherit the
  node environment including `THEMIS_RESOURCE_*`. The Python suite adds no
  case for this slice; the evidence is `tests/resource_contract.rs` and the
  `resource`/`eval` unit tests.
- **Rust crate tests:** `cargo test --manifest-path compiler/Cargo.toml -p
  themis-dist` runs 41 unit tests and 6 integration tests (two in-process
  loopback tests in `tests/engine.rs`, two runtime-resource contract tests in
  `tests/resource_contract.rs`, a response-write deadline test in
  `tests/write_timeout.rs` and a prompt-return cancel test in
  `tests/cancel_helper.rs`).

See `RESULTS.md` for the recorded run (49/49 pass) and `FEATURE-MAP.md` for the
requirement mapping. The normative scope limits remain THEMIS-DIST-001 section
10. The Host/Origin policy is a browser and DNS-rebinding boundary, not
authentication against other local processes; caller authority and capability
values remain required.
