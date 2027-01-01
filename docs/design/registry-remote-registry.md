# Remote package registry report: `themis-registry` (THEMIS-REG-001)

Status: implementation report for artifact [THEMIS-REG-001](../../spec/registry/themis-registry.md) version 0.1.2. Non-normative; the owning specification remains the single normative definition. This report records what was built, the decisions taken, the measured evidence and the remaining limits.

## 1. What landed

Crate `themis-registry` at `compiler/crates/registry/`: library `themis_registry` and binary `themis-registry`. The crate is std-only Rust with the in-repository `themis-tir` and `themis-pkg` path dependencies; it adds no external crate, declares `#![forbid(unsafe_code)]` in the library and binary roots and carries an `SPDX-License-Identifier: Apache-2.0` line in every source and test file. Workspace member `crates/registry` is registered in `compiler/Cargo.toml`.

| Module | Responsibility |
|---|---|
| `error.rs` | Closed `REG-ERR-*` table and `REG-WARN-YANKED`; HTTP status mapping; local `PKG-*` pass-through for `themis-pkg` validation and server mapping to `REG-ERR-SCHEMA` / `REG-ERR-HASH-MISMATCH`. |
| `json.rs` | Closed-object checks, strict JSON parse, canonical string helper, token and hex form checks. |
| `digest.rs` | Lowercase hex transport encoding for file content, SHA-256-only rule, `sha-256:<digest>` locator parsing. |
| `blob.rs` | `themis.registry_package_blob.v1`: build from a package directory, parse and verify a received blob, content hash recomputation, provenance binding, reserved-path and sort rules, manifest and provenance bytes. |
| `index.rs` | `themis.registry_index.v1` and the `themis.package_yank_index.v1` state (validated with `themis-pkg`'s yank record parser), canonical bytes, sort rules. |
| `records.rs` | Closed wire records: health, error, package, listing, package list, publish result, yank result, shutdown. |
| `store.rs` | Content-addressed blob store under `<root>/blobs/sha-256/<shard>/<digest>`, canonical `index.json` and `yanks.json`, write-once blobs, idempotent publish, version immutability, yank state, full verification on read, and bounded metadata-checked reads (16 MiB state, 256 MiB blob). |
| `http.rs` | Bounded loopback HTTP/1.1 request reader and client (`Content-Length` only, strict headers, exact head bound, blocking accepted sockets with one wall-clock deadline over head and body, a client wall-clock deadline that starts before connect with remaining-budget connect and per-phase write timeouts and an absolute response-read deadline, `100-continue`, loopback URL parser, canonical error bodies). |
| `server.rs` | Loopback listener, Host/Origin/Content-Type request-authority policy, routing, bearer-token mutation gate with fixed-length digest comparison, read-only mode, admin shutdown, elapsed-bounded drain, bounded connection admission with a concurrent-handler limiter and deterministic 503 overload responses, thread-per-connection loop and readiness announcement. |
| `client.rs` | Verified fetch (blob digest, content hash, manifest equality, provenance), publish response validation, yank response validation, local validation of names/versions and blob digests before building request targets, error mapping, loopback-only URLs. |
| `cli.rs` | `serve`, `publish`, `fetch`, `verify`, `yank`, `list`, `info`, `health`, `shutdown`; flag parsing; deterministic stdout and exit codes. |

Test code: unit tests in `src/`, an in-process loopback integration test in `tests/roundtrip.rs` and a black-box response-write test in `tests/write_timeout.rs`. End-to-end suite: `tests/registry/run_registry_suite.py` (55 cases), recorded in `tests/registry/RESULTS.md` and `RESULTS.json`.

## 2. Scope versus V1

The V1 architecture profile defers a remote package registry and resolves local packages only ([THEMIS-ARCH-LANG-001 section 13 and section 18](../../spec/architecture/themis-architecture-spec.md); build-plan non-goal). This crate implements the deferred capability additively and changes no V1 rule. Specifically:

- The package manifest, digest record, package content hash, store immutability rule and yank records are those of [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md); the crate calls `themis-pkg` for manifest parsing, content-tree collection, content hash computation, provenance validation and yank record validation rather than reimplementing them.
- The registry does not resolve dependencies, generate a lock record or validate a lock; `themis-pkg` remains the V1 resolver and lock owner. The registry stores and serves whole package versions and exposes yank state that a future remote resolver would consume.
- The transport follows the network conventions of [THEMIS-STDLIB-001 sections 11 to 13](../../spec/stdlib/themis-stdlib.md) as a host tool: explicit timeout, body limit, bounded head and drain parameters; no ambient configuration, no TLS, loopback only. It is not a stdlib module and defines no Themis language capability.
- No existing crate was modified. The only change to shared build configuration is the two workspace member entries in `compiler/Cargo.toml` (owned by this work item).

## 3. Decisions and tradeoffs

| Decision | Value | Reason and cost |
|---|---|---|
| Package blob | Canonical `themis.registry_package_blob.v1` embedding the manifest, hex content files and optional provenance | Deterministic bytes, one self-contained transport object, independent reconstruction in tests. Cost: hex doubles file size and the whole body is buffered, bounded by `--max-body-bytes` (default 4 MiB). |
| Blob address vs package identity | Path keyed by `blob_hash = sha256(canonical blob bytes)`; package identity `content_hash` per THEMIS-PKG-001 | Content addressing of exact bytes plus package content identity. Cost: two digest records per version; a manifest-only change with identical content is a different blob and is refused for an existing version. |
| Version immutability | Existing `name@version` accepted only when `content_hash` and `blob_hash` both match | Deterministic conflict (`REG-ERR-VERSION-EXISTS`) instead of an overwrite; identical re-publish is an idempotent 200. |
| Blob write order | Write blob, then commit index via temp file and rename | A crash leaves at most an unreferenced blob. Startup rejects an index entry with a missing blob. Cost: no garbage collection. |
| State files | Canonical `index.json` and `yanks.json`; non-canonical startup state fails closed with `REG-ERR-STORE` | Byte-deterministic state and tamper detection. Cost: full rewrite on each mutation and no multi-process locking. |
| Yank state | Separate `yanks.json` (THEMIS-PKG-001 record); blob retained; identical repeat idempotent; differing reason or source revision conflicts | Matches the owning yank rules. Cost: no un-yank, no deletion and no resolver-side hiding in this version. |
| Server framing | Loopback HTTP/1.1, one request per connection, `Content-Length` only, strict header parsing, exact head bound, blocking accepted sockets with one wall-clock read deadline | Small std-only surface, no keep-alive or chunked state; delayed, segmented and streamed requests and `Expect: 100-continue` work on macOS. Cost: no pooling, no chunked transfer or response streaming, no `HEAD`/`Range`. |
| Request authority | Every request needs a loopback `Host` for the listener port; `Origin`, when present, must be the same loopback http origin; publish/yank bodies need `Content-Type: application/json` | Defends against cross-origin page requests and DNS rebinding on a developer desktop. Cost: raw clients must send Host and a JSON content type; this is not authentication against other local processes, so `--token` remains required for untrusted local users. |
| JSON nesting bound | `themis-tir` strict parser caps array/object nesting at 256; deeper request bodies are 400 `REG-ERR-SCHEMA`, deeper state files `REG-ERR-STORE` | One unauthenticated 60 KB request can no longer overflow the stack and abort the process. Cost: deeply nested legitimate values above 256 are rejected; nested packages cannot exceed nonzero bounds. |
| Concurrency | Thread per connection bounded by `--max-connections` (default 128, maximum 4096); store mutations under one mutex; blobs verified per read | Simple deterministic store with a hard bound on handler threads. Cost: over-limit connections get 503 rather than waiting for a slot; serialized mutations and full re-verification on each metadata read. |
| Connection admission and overload | An atomic permit limiter admits at most `--max-connections` handler threads; an accepted connection with no free permit is answered on the accept path with 503 `REG-ERR-OVERLOADED`, `Retry-After: 1` and a canonical error body, without reading the request or spawning a thread. The accept loop is single-threaded, so the OS listen backlog adds backpressure; after the 503 a bounded drain (64 KiB / 25 ms) avoids a reset discarding the response, and the overload write itself is bounded to 250 ms. | Bounded thread and connection growth under overload with a deterministic, testable result. Cost: over-limit requests are not parsed, so Host/Origin/media-type checks do not apply to them; a handler that cannot be spawned also returns 503; the admin shutdown request needs a free handler slot under saturation; slow over-limit clients can stall the accept loop for up to the write budget plus drain. |
| Mutation authority | Optional `--token` bearer gate; Host/Origin policy plus loopback bind when no token is configured; `--read-only` denies mutations with 403; `--admin-token` for shutdown; SHA-256 digest comparison in a fixed 32-byte loop | Explicit authority at the boundary without a user database or signing. Cost: one shared token, no publisher identity, expiry, rotation or audit log; hashing time depends on input length so no formal constant-time claim is made. |
| Integrity on read | Server verifies blob SHA-256 on blob route and full blob validation on package route; client re-verifies everything it fetches | Tamper at the blob, metadata or fetch layer is `REG-ERR-HASH-MISMATCH`; the tamper test restores the blob and verifies again. Cost: repeated hashing. |
| Timeouts | Server request-read `--request-timeout-ms` (default 5000, total wall-clock budget over head and body); response-write `--response-timeout-ms` (default 5000, separate total budget over head, body and flush); client transport `--timeout-ms` (default 10000); drain `--drain-timeout-ms` (default 5000); ranges 1..=3600000 ms for timeouts and 0..=i64::MAX for drain | Explicit finite parameters; a slow or wedged peer cannot hold a thread indefinitely and a trickle cannot reset the read budget. Cost: no client cancel command and detached threads after the drain deadline. |
| Response writes | Each response head, body and flush is written under its own response-write deadline, separate from the request-read deadline; a timed-out or failed write is reported on standard error and the connection is closed | A client that stops reading cannot pin a handler thread to the request-read budget, and write failures become visible diagnostics instead of discarded results. Cost: a slow reader may lose the response after the write deadline; no retry is attempted. |
| Bounded reads | State files and blobs are length-checked with metadata and read through a capped reader before allocation (16 MiB state, 256 MiB blob) | A huge or sparse local file is rejected rather than allocated. Cost: fixed upper bounds; a legitimate blob above 256 MiB is unsupported. |
| Version support | `sha-256` only; `blake3` digest records are refused with `REG-ERR-ALGORITHM` | The `themis-pkg` implementation does not compute `blake3` either. |
| No external crates | Only `std`, `themis-tir` and `themis-pkg` | Matches repository convention; the HTTP parser, hex codec and token comparison are in-crate and tested. |
| Output format | One canonical JSON line per successful command; `error[CODE]: message` on standard error; exit 0 / 2 usage / 1 other | Machine-readable and deterministic; stdout is empty on error. |

## 4. Review-driven hardening

An independent post-V1 review identified two blockers and several majors/minors in the registry. This section records the fixes and a regression for each:

| Area | Fix landed | Regression |
|---|---|---|
| B1 accepted sockets inherit `O_NONBLOCK` on macOS and immediate `WouldBlock` was reported as a 408 | `http::read_request` switches the accepted socket back to blocking mode, applies one wall-clock deadline to the whole head and body, derives each read timeout from the remaining budget, writes the `100 Continue` interim response before reading the body, and writes all response bytes on the blocking socket | `registry_segmented_requests_and_expect` (delayed connect, segmented head, segmented body, Expect, 20 KiB streamed upload, large blob response), `registry_request_read_trickle_deadline` (a write at 250 ms of a 400 ms budget does not extend the deadline), `registry_request_read_timeout` |
| B2 unbounded JSON nesting aborted the process (core fix landed by the lead in `themis-tir` at depth 256) | Server JSON parses are bounded through `themis-tir`; the store and yank state also parse through it | `registry_deep_json_rejected`: 30000-deep body 400 `REG-ERR-SCHEMA`, depth 257 rejected, depth 256 boundary parses then fails schema, server survives, deep index fails startup with `REG-ERR-STORE` |
| M1 no Host/Origin/Content-Type policy | Loopback `Host` authority for the listener port, cross-origin `Origin` refusal, `Content-Type: application/json` required on publish/yank before parsing, applied before routing | `registry_host_origin_policy`, `registry_content_type_policy` |
| m1 "constant-time" token claim overclaimed | SHA-256 digest of both tokens compared in a fixed 32-byte XOR loop; claim narrowed in the spec and here; the test name no longer says constant-time | Rust `server::tests::tokens_compare_without_length_dependent_loop` and `authority_and_origin_parsing`; the spec wording was changed |
| m2 client built request paths from unvalidated strings | Client validates the package name, numeric SemVer and blob digest before building a request target; `verify` re-validates package-list versions and stops without a follow-up request | `registry_client_validates_name_version` (including a fake registry returning a CRLF-injected version; exactly one request observed) |
| m4 u64 to i64 duration casts | Timeouts bounded to 1..=3600000 ms and drain to 0..=i64::MAX in the CLI and server builder; shutdown record clamps defensively; drain wait is elapsed-based instead of adding to an `Instant` | `registry_duration_bounds` (over-limit flags are usage errors; `i64::MAX` drain echoes exactly and exits) |
| m5 read-before-size-bound | Metadata length check plus capped reader for state files (16 MiB) and blobs (256 MiB); oversized files refuse before allocation | `registry_oversized_state_rejected`, `registry_oversized_blob_rejected`, `registry_tampered_index_store_error` |
| n1/n2 lenient headers and head off-by-chunk | Token-only header names (no whitespace before `:`), control characters rejected, decimal-only single `Content-Length` with no sign, head reader capped at limit plus four bytes and rejection checked exactly at 8192 | `registry_header_strictness` (signed, duplicate and spaced Content-Length; an exact 8196-byte head) |
| Connection admission and overload | Bounded concurrent-handler limiter with `--max-connections` (default 128, range 1 to 4096); accept-path 503 `REG-ERR-OVERLOADED` with `Retry-After: 1`, canonical error body, no handler thread and no request parse; bounded overload drain and write budget; OS backlog backpressure | Python `registry_connection_limit_overload`, `registry_connection_limit_burst`, `registry_connection_limit_bounds`; Rust `server::tests::connection_limiter_enforces_cap_and_releases_permits`, `overload_messages_are_deterministic`, `http::tests::overload_response_is_503_with_retry_after`, `cli::tests::max_connections_flag_is_bounded` |
| Response-write deadline and error observation | Each response is written under a separate `--response-timeout-ms` budget with per-write timeouts derived from the remaining budget; a timed-out or failed write is reported on standard error (`response write failed: ...`) and the connection is closed | Rust `http::tests::response_write_times_out_against_a_non_reading_peer`, `response_write_reports_io_error_when_the_peer_is_gone`, `response_write_succeeds_within_its_deadline`; `server::tests::response_write_failure_messages_are_deterministic`; black-box `tests/write_timeout.rs` (server logs the timeout on a 3 MiB blob response, then health and shutdown still succeed) |

No record member or endpoint was added or removed; version 0.1.2 adds the `REG-ERR-OVERLOADED` 503 error-code row and the `--max-connections` option. Normative text is THEMIS-REG-001 version 0.1.2.

## 5. Scenario to result table

Recorded run: 1 January 2027 (Asia/Ho_Chi_Minh), command `python3 tests/registry/run_registry_suite.py --results-json tests/registry/RESULTS.json` from the repository root. 55 cases, 55 pass, 0 fail. Full case-level evidence is in `tests/registry/RESULTS.md` and `RESULTS.json`.

| Group | Cases | Result | Representative evidence |
|---|---|---|---|
| protocol | 7 | pass | health 200 canonical (`themis-registry/1.0`), empty listing, 404 `REG-ERR-NOT-FOUND`, 405 `REG-ERR-METHOD`, usage exit 2, non-loopback URL `REG-ERR-USAGE`, graceful shutdown exit 0. |
| transport | 1 | pass | delayed connect, segmented head, segmented body, `Expect: 100-continue` interim, 20 KiB streamed upload and large blob response all served over loopback. |
| publish | 8 | pass | first publish `created: true`, independent blob reconstruction and content-addressed path, canonical index, idempotent re-publish, token requirement, path mismatch, non-canonical body, BLAKE3 refusal, version immutability, manifest schema, provenance publish. |
| fetch | 5 | pass | fetch writes canonical manifest and content, Python recomputes the content hash, non-empty output refused, unknown package 404, verify one/all versions, `list` byte-identical across runs. |
| integrity | 5 | pass | raw tampered content, local content-hash mismatch, on-disk blob tamper at fetch/blob/metadata routes with restore, tampered `index.json` startup `REG-ERR-STORE`. |
| provenance | 2 | pass | tampered/missing provenance rejected before publish; the seed example package published and fetched with canonical bound provenance. |
| yank | 6 | pass | yank leaves blob readable, canonical yank index equals `themis.package_yank_index.v1`, fetch warns `REG-WARN-YANKED`, listing state, idempotent repeat, conflict, unauthorized/missing version. |
| authority | 6 | pass | hostile Host/Origin and non-JSON media types refused; `localhost`/same-origin accepted; non-loopback bind; token gate; read-only fetch works while publish/yank are 403; admin shutdown tokens. |
| limits | 7 | pass | body limit 413; malformed/chunked requests 400; 30000-deep JSON 400 with server survival; depth 257 rejected and 256 boundary; deep state `REG-ERR-STORE`; sparse 17 MiB state and 300 MiB blob refused; strict headers and exact 8196-byte head; duration bounds and `i64::MAX` drain. |
| timeouts | 4 | pass | idle 400 ms deadline actually waits and fires; a mid-budget write does not extend it; client transport deadline and connection refused. |
| security | 1 | pass | invalid name/version rejected before connecting; malicious package-list version rejected without a follow-up request. |
| connections | 3 | pass | with `--max-connections 2` both handlers occupied, a third request gets 503 `REG-ERR-OVERLOADED` with `Retry-After: 1` and a canonical error record deterministically; 16 concurrent over-limit clients all get 503 with only two handler slots admitted; the server recovers after slots free; `--max-connections` 0, 4097 and non-integer are usage errors and a limit of 1 serves health and shuts down. |

Measured records: the first published `demo_lib` 1.0.0 blob hash in the recorded run was `sha-256:e5b0f80f09c3472c...`; the deterministic `list` output hash was `b0420207e6c6d565...` (case evidence in `RESULTS.json`). The seed package content hash recomputed in Python from the fetched directory matched the manifest (`2275ed63...` from THEMIS-PKG-001's seed).

## 6. Rust crate tests

Command: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --manifest-path compiler/Cargo.toml -p themis-registry`.

- 33 unit tests pass: digest and hex codec, SHA-256-only locator, blob parse/round trip, tampered content, unsorted files, reserved paths, bare digest, index round trip and unsorted versions, yank round trip against the `themis-pkg` parser, store publish/idempotency/version conflict, blob immutability and tamper detection, yank idempotency/conflict/reload, listing and unknown package, HTTP head parsing, strict header parsing (signed/duplicate/spaced Content-Length, invalid names, control characters), loopback URL rules, authority/origin parsing, fixed-length digest token comparison, response-write success/timeout/I/O-error behaviour, deterministic response-write diagnostics, 503 overload response headers, connection-limiter permit accounting and release, overload diagnostics, loopback bind rule and known paths, CLI flags (including response-timeout and max-connections bounds) and usage exit codes.
- 3 integration tests pass: two in-process loopback tests in `tests/roundtrip.rs` (publish/fetch/yank round trip, read-only/admin refusal) and one black-box response-write deadline test in `tests/write_timeout.rs`. The Python suite adds the socket-level segmented, `Expect`, deep-JSON, drain-expiry, sparse-file and connection-limit overload/backpressure regressions; bounded handler growth follows from the permit limiter and is exercised by the 16-client over-limit burst case and the limiter unit test.

## 7. Verification commands

```text
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --manifest-path compiler/Cargo.toml -p themis-registry -p themis-dist
cargo test --manifest-path compiler/Cargo.toml -p themis-registry
cargo build --manifest-path compiler/Cargo.toml --release -p themis-registry -p themis-dist
python3 tests/registry/run_registry_suite.py --results-json tests/registry/RESULTS.json
```

`cargo fmt` is recorded in the final run below. The suite builds the release binary itself with the same `cargo build --release -p themis-registry` command.

## 8. Limitations

The normative list is THEMIS-REG-001 section 9. The material limits for a reader of this report:

- no dependency resolution, lock generation or transitive fetch; the registry does not hide yanked versions from a resolver because it contains no resolver;
- no signing, attestation, publisher identity, token lifecycle or audit log; one shared mutation token and one shared admin token;
- no TLS and no non-loopback networking; loopback HTTP/1.1 only. The Host/Origin policy is a browser and DNS-rebinding boundary, not authentication against other local processes; `--token` remains required where local users are not trusted;
- one mutating server process per root with no cross-process locking, replication or garbage collection (a read-only server may share a root for inspection while no mutation is in flight); no un-yank or deletion;
- full-buffer bodies bounded by 4 MiB by default and 64 MiB client response limit; a request body may arrive in several writes and `Expect: 100-continue` is supported, but there is no chunked transfer or response streaming, no keep-alive, `HEAD`, `Range`, query parameters or redirects;
- JSON nesting is capped at 256 by the `themis-tir` parser; deeper documents are deterministic schema errors, not crashes;
- stored state is limited to 16 MiB per file and a stored blob to 256 MiB, checked before allocation;
- thread per connection bounded by `--max-connections` (default 128, range 1 to 4096; at most that many handler threads plus the accept loop). Over-limit connections receive 503 `REG-ERR-OVERLOADED` with `Retry-After: 1` on the accept path without a thread or request parse; the OS listen backlog and the single accept loop provide backpressure, and slow over-limit clients can hold the accept loop for at most the 250 ms write budget plus the 64 KiB / 25 ms drain. The admin shutdown request needs a handler slot and can receive 503 under complete saturation. Threads still running at the drain deadline are detached. A response is written under its own `--response-timeout-ms` budget (default 5000 ms); a client that does not read may lose the response once that budget expires and the server reports the failed write on standard error; no response is retried;
- a failed fetch does not clean a partial output directory; a successful fetch verifies the written content hash;
- no client cancellation command beyond the transport timeout;
- `sha-256` only; `blake3` digest records are refused;
- record shapes are validated in code and by the two suites; no JSON Schema file or tracked fixture directory is published with version 0.1.2;
- V1 scope, decisions and gates are unchanged; the V1 trust root remains the local manifest, lock record and content-addressed store.
