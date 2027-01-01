# Registry conformance results

Conformance evidence for [THEMIS-REG-001](../../spec/registry/themis-registry.md) version 0.1.2 and the `themis-registry` crate. The runner drives real loopback HTTP/1.1 server processes and clients over real sockets; it neither mocks nor patches the transport.

## Recorded run

- Date: 1 January 2027 (Asia/Ho_Chi_Minh)
- Command (from the repository root): `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/registry/run_registry_suite.py --results-json tests/registry/RESULTS.json`
- Cases: 55, all pass (`ALL 55 REGISTRY CASES PASS`, exit 0)
- Repeat runs: the recorded run and repeats passed 55/55, including a run concurrent with the distributed suite.
- Suite duration in the recorded run: about 4 s with the release binary rebuilt by the runner's `cargo build --release -p themis-registry` step.
- Rust crate tests: 36 pass (33 unit tests, 2 in-process loopback integration tests in `tests/roundtrip.rs` and 1 black-box response-write deadline test in `tests/write_timeout.rs`) with `cargo test --manifest-path compiler/Cargo.toml -p themis-registry`.
- Machine-readable results: [RESULTS.json](RESULTS.json)
- Requirement mapping: [FEATURE-MAP.md](FEATURE-MAP.md); suite description: [README.md](README.md); implementation report: [docs/design/registry-remote-registry.md](../../docs/design/registry-remote-registry.md)

## Review-hardening regressions

An independent post-V1 review found blockers B1 (non-blocking accepted sockets causing immediate 408 on segmented requests) and B2 (unbounded JSON nesting aborting the process), major M1 (no Host/Origin/Content-Type policy) and minors m1, m2, m4, m5, n1 and n2 in the registry. The following cases are the black-box regressions added for them; all pass in the recorded run:

| Finding | Regression cases | Result |
|---|---|---|
| B1 non-blocking accepted sockets, segmented and Expect requests | `registry_segmented_requests_and_expect`, `registry_request_read_trickle_deadline`, `registry_request_read_timeout` | pass: delayed connect, segmented head, segmented body, interim `100 Continue`, 20 KiB streamed upload and large blob response; a trickled head does not extend the 400 ms total deadline |
| B2 unbounded JSON nesting | `registry_deep_json_rejected` | pass: 30000-deep body is 400 `REG-ERR-SCHEMA` (nesting depth) and deterministic, depth 257 rejected, depth 256 parses and fails the record schema, server survives and answers health, deep `index.json` fails startup with `REG-ERR-STORE`; no SIGABRT |
| M1 hostile Host/Origin and non-JSON mutation bodies | `registry_host_origin_policy`, `registry_content_type_policy` | pass: hostile Host/Origin reads and yanks are 403 `REG-ERR-FORBIDDEN` with no state change, missing Host is 400 `REG-ERR-SCHEMA`, `localhost` and same-port loopback Origin accepted, `text/plain`/missing Content-Type refused before parse, JSON with charset accepted |
| m1 token comparison claim | Rust tests `tokens_compare_without_length_dependent_loop`, `authority_and_origin_parsing`; spec section 3.3 | pass: SHA-256 digest compare in a fixed 32-byte loop; the formal constant-time claim was removed |
| m2 unvalidated client names/versions | `registry_client_validates_name_version` | pass: invalid name/version rejected `REG-ERR-SCHEMA` with no connection; malicious package-list version rejected `REG-ERR-PROTOCOL` with a single request observed |
| m4 u64 to i64 duration casts | `registry_duration_bounds` | pass: over-limit timeout/drain flags are usage errors; `i64::MAX` drain echoes exactly and exits |
| m5 read-before-size-bound | `registry_oversized_state_rejected`, `registry_oversized_blob_rejected`, `registry_tampered_index_store_error` | pass: 17 MiB sparse state rejected `REG-ERR-STORE` before announcement, 300 MiB sparse blob refused as `REG-ERR-HASH-MISMATCH`, restore verifies |
| n1/n2 header leniency and head bound | `registry_header_strictness` | pass: signed/duplicate/space-before-colon `Content-Length` and an oversized head are 400 `REG-ERR-SCHEMA`, server survives |

## Connection-limit hardening

Connection admission is bounded by `--max-connections` (default 128; range 1 to 4096). A connection accepted while every handler slot is occupied is answered on the accept path with HTTP 503 `Service Unavailable`, `Retry-After: 1` and a canonical error record; no handler thread is created for it. The accept loop is single-threaded, so while it writes an overload response further connections wait in the OS listen backlog (accept-path backpressure). The following black-box cases and Rust tests cover the limit; all pass in the recorded run:

| Check | Cases / tests | Result |
|---|---|---|
| Deterministic overload response under saturation | `registry_connection_limit_overload`, `registry_connection_limit_burst` | pass: with `--max-connections 2` and both handler slots held by incomplete requests, a third request receives 503 `REG-ERR-OVERLOADED` with `Retry-After: 1` and a canonical `themis.registry_error.v1` body, deterministically; 16 concurrent over-limit clients all receive the same 503 and no handler is started for them; the server recovers when the slots are released and shuts down cleanly |
| Config validation and bounds | `registry_connection_limit_bounds` | pass: `--max-connections 0`, `4097` and non-integers are usage errors (`REG-ERR-USAGE`, exit 2); a limit of 1 starts, serves health and shuts down |
| Bounded handler growth and permit accounting | Rust tests `connection_limiter_enforces_cap_and_releases_permits`, `overload_messages_are_deterministic`, `overload_response_is_503_with_retry_after`; 16-client over-limit burst | pass: the limiter admits exactly the cap, rejects further acquisitions without blocking and releases permits through RAII on drop; spawned handler threads are named and bounded by the cap; over-limit connections are rejected inline on the accept loop without a thread |
| Graceful shutdown with admission | `registry_graceful_shutdown`, `registry_connection_limit_bounds` | pass: admin shutdown still drains in-flight handlers and exits 0; a shutdown request needs a handler slot, so a completely saturated server may answer it with 503 until a slot is released |

## Group summary

| Group | Cases | Pass | Fail |
|---|---|---|---|
| protocol | 7 | 7 | 0 |
| transport | 1 | 1 | 0 |
| publish | 8 | 8 | 0 |
| fetch | 5 | 5 | 0 |
| integrity | 5 | 5 | 0 |
| provenance | 2 | 2 | 0 |
| yank | 6 | 6 | 0 |
| authority | 6 | 6 | 0 |
| limits | 7 | 7 | 0 |
| timeouts | 4 | 4 | 0 |
| security | 1 | 1 | 0 |
| connections | 3 | 3 | 0 |
| total | 55 | 55 | 0 |

## Case results

| Case | Group | Result | Evidence |
|---|---|---|---|
| `registry_health_ok` | protocol | PASS | health 200 canonical, protocol themis-registry/1.0 |
| `registry_list_empty` | protocol | PASS | fresh registry lists no packages |
| `registry_unknown_path_404` | protocol | PASS | unknown path 404 REG-ERR-NOT-FOUND deterministic |
| `registry_method_not_allowed` | protocol | PASS | known paths with wrong methods return 405 REG-ERR-METHOD |
| `registry_loopback_bind_refused` | authority | PASS | non-loopback bind refused with REG-ERR-BIND |
| `registry_non_loopback_url_rejected` | authority | PASS | client refuses non-loopback and https registry URLs with REG-ERR-USAGE |
| `registry_usage_errors` | protocol | PASS | usage errors exit 2 with REG-ERR-USAGE |
| `registry_publish_creates_version` | publish | PASS | published demo_lib 1.0.0, blob content-addressed sha-256:e5b0f80f09c3472c |
| `registry_publish_idempotent` | publish | PASS | identical re-publish is an idempotent no-op (created false) |
| `registry_publish_requires_token` | authority | PASS | publish without/with wrong bearer token is 401 REG-ERR-UNAUTHORIZED |
| `registry_publish_path_mismatch` | publish | PASS | PUT path name@version disagreeing with blob is 400 REG-ERR-PATH-MISMATCH |
| `registry_publish_noncanonical_blob_rejected` | integrity | PASS | non-canonical publish body is 400 REG-ERR-SCHEMA (blob bytes must be canonical JCS) |
| `registry_publish_tampered_content_raw` | integrity | PASS | server recomputes the content hash and refuses tampered files with REG-ERR-HASH-MISMATCH |
| `registry_publish_content_hash_mismatch_local` | integrity | PASS | local manifest content hash mismatch is PKG-ERR-HASH-MISMATCH and publishes nothing |
| `registry_publish_manifest_schema_invalid` | publish | PASS | manifest with unknown member is PKG-ERR-SCHEMA |
| `registry_publish_blake3_rejected` | publish | PASS | blake3 content hash is refused with REG-ERR-ALGORITHM (sha-256 only) |
| `registry_publish_second_version` | publish | PASS | published demo_lib 1.2.0 |
| `registry_publish_version_immutable` | publish | PASS | same name@version with different content is REG-ERR-VERSION-EXISTS |
| `registry_fetch_roundtrip` | fetch | PASS | fetch wrote manifest+content, recomputed content hash 0026d11b517ce078 |
| `registry_fetch_nonempty_out_rejected` | fetch | PASS | fetch into a non-empty directory fails REG-ERR-IO |
| `registry_fetch_unknown_package` | fetch | PASS | missing package returns 404 REG-ERR-NOT-FOUND deterministically |
| `registry_provenance_tamper_rejected` | provenance | PASS | provenance mismatch or missing file is PKG-ERR-HASH-MISMATCH and publishes nothing |
| `registry_publish_provenance_roundtrip` | provenance | PASS | published and fetched the seed package with bound provenance record |
| `registry_blob_tamper_detected` | integrity | PASS | tampered on-disk blob is REG-ERR-HASH-MISMATCH on fetch, blob and metadata routes; restore verifies |
| `registry_verify_versions` | fetch | PASS | verify checked one version and all versions in semver order |
| `registry_publish_more_packages` | publish | PASS | published alpha 0.1.0 for deterministic listing order |
| `registry_yank_hides_and_preserves_blob` | yank | PASS | yanked demo_lib 1.0.0 with reason and source revision |
| `registry_yank_index_record_conformance` | yank | PASS | yanks.json is canonical and matches the THEMIS-PKG-001 yank index record |
| `registry_yank_fetch_warns_and_succeeds` | yank | PASS | fetch of a yanked version succeeds with REG-WARN-YANKED and does not delete the blob |
| `registry_yank_listing_state` | yank | PASS | listing is sorted by package name and semver and reports yank state deterministically |
| `registry_yank_idempotent_and_conflict` | yank | PASS | identical yank is idempotent; differing reason or source revision is REG-ERR-YANK-CONFLICT |
| `registry_yank_errors` | yank | PASS | yank without token is 401; yank of a missing version is 404 REG-ERR-NOT-FOUND |
| `registry_list_deterministic` | fetch | PASS | list output byte-identical across runs, sha256=b0420207e6c6d565 |
| `registry_read_only_mode` | authority | PASS | read-only server fetches but refuses publish/yank with 403 REG-ERR-FORBIDDEN |
| `registry_body_limit` | limits | PASS | declared Content-Length above --max-body-bytes is 413 REG-ERR-BODY-LIMIT |
| `registry_malformed_raw_request` | limits | PASS | malformed JSON and unsupported Transfer-Encoding are 400 REG-ERR-SCHEMA |
| `registry_request_read_timeout` | timeouts | PASS | server request-read deadline expired -> 408 REG-ERR-TIMEOUT |
| `registry_client_transport_timeout` | timeouts | PASS | client transport deadline -> REG-ERR-TIMEOUT for a non-responding listener |
| `registry_client_connection_refused` | timeouts | PASS | connection refused -> REG-ERR-CONNECTION |
| `registry_client_protocol_error` | protocol | PASS | non-JSON 200 response -> REG-ERR-PROTOCOL |
| `registry_tampered_index_store_error` | integrity | PASS | non-canonical index.json fails closed at startup with REG-ERR-STORE |
| `registry_segmented_requests_and_expect` | transport | PASS | delayed connect, segmented head, segmented body, Expect: 100-continue, 20 KiB streamed upload and large blob response all served |
| `registry_request_read_trickle_deadline` | timeouts | PASS | idle connection timed out at the 300 ms deadline; a trickled head did not extend it |
| `registry_host_origin_policy` | authority | PASS | hostile Host/Origin reads and mutations are 403 REG-ERR-FORBIDDEN; missing Host is REG-ERR-SCHEMA; localhost Host and same-port loopback Origin are accepted |
| `registry_content_type_policy` | authority | PASS | mutation bodies require application/json (charset parameters accepted); text/plain and missing types are 400 REG-ERR-SCHEMA |
| `registry_deep_json_rejected` | limits | PASS | 30000-deep JSON is 400 REG-ERR-SCHEMA (nesting depth), depth 257 is rejected, depth 256 parses and fails the record schema, the server survives, deep index state fails startup with REG-ERR-STORE |
| `registry_client_validates_name_version` | security | PASS | client rejects invalid names/versions before connecting; a malicious package-list version is rejected without a follow-up request |
| `registry_duration_bounds` | limits | PASS | timeouts above 3,600,000 ms and drain above i64::MAX are usage errors; i64::MAX drain echoes exactly and exits |
| `registry_oversized_state_rejected` | limits | PASS | 17 MiB sparse index.json is rejected by the length bound with REG-ERR-STORE before announcement |
| `registry_oversized_blob_rejected` | limits | PASS | 300 MiB sparse blob is refused by the read bound as REG-ERR-HASH-MISMATCH; restore verifies |
| `registry_header_strictness` | limits | PASS | signed/duplicate/space-before-colon Content-Length and an oversized head are 400 REG-ERR-SCHEMA |
| `registry_connection_limit_overload` | connections | PASS | with --max-connections 2 and both handlers occupied, a third request receives 503 REG-ERR-OVERLOADED with Retry-After: 1 and a canonical error record, deterministically; the server recovers when slots are released and shuts down cleanly |
| `registry_connection_limit_burst` | connections | PASS | 16 concurrent over-limit clients were all rejected 503 REG-ERR-OVERLOADED with Retry-After: 1 while both handler slots were held; the server recovered after the slots were released |
| `registry_connection_limit_bounds` | connections | PASS | --max-connections 0, 4097 and a non-integer are usage errors; a limit of 1 starts, serves health and shuts down |
| `registry_graceful_shutdown` | protocol | PASS | admin shutdown drains and exits 0; later requests fail REG-ERR-CONNECTION |

## Numerical notes

- Blob addressing: the first published `demo_lib` 1.0.0 blob was reconstructed independently in Python (manifest, sorted hex files, null provenance), its canonical bytes were SHA-256 hashed and the registry served exactly those bytes at `/v1/blobs/sha-256/<digest>` and on disk at `blobs/sha-256/<shard>/<digest>`.
- Deterministic listing: two `list` runs produced byte-identical canonical JSON; the recorded output SHA-256 was `b0420207e6c6d565...` (first 16 hex characters in the case evidence).
- Seed provenance package: the tracked `spec/packaging/example-package` was published and fetched; the fetched provenance bytes equal the canonical seed provenance record and the recomputed package content hash equals the seed manifest hash `2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb`.
- Timing cases assert codes and upper bounds, not exact instants: a 400 ms request-read deadline answered an idle connection at about 400 ms and a head trickled at 250 ms no later than 580 ms; a 150 ms client transport deadline fired well under 3 s.
- Deep JSON: 30000 nested arrays (60000 bytes) is a deterministic 400 `REG-ERR-SCHEMA` with a nesting-depth message; the server remains responsive. Depth 256 is the parser boundary owned by `themis-tir` and depth 257 is rejected.
- Drain bounds: `--drain-timeout-ms 9223372036854775807` is accepted and echoed exactly, so the shutdown record never wraps to a negative integer.
- Full-buffer bounds exercised without large allocation: 17 MiB sparse `index.json` rejected by the 16 MiB state limit; 300 MiB sparse blob rejected by the 256 MiB read limit.

- Connection limits: with `--max-connections 2`, both handler slots were held by incomplete raw requests and every over-limit request received the same canonical 503 `REG-ERR-OVERLOADED` body with `Retry-After: 1`; the burst case used 16 concurrent over-limit clients and all 16 were rejected while only the two admitted handlers ran. After the slots were released, health returned 200 again. Overload responses are transport-level admissions: no request is read or parsed, so the Host/Origin/media-type policy does not apply to them, and the response write is bounded to 250 ms followed by a bounded drain (at most 65536 bytes or 25 ms) so a normal client can read the 503 before close.
- Handler threads: connection admission is checked before a thread is spawned; at most `--max-connections` handler threads plus the accept loop exist. Over-limit connections are rejected inline on the accept loop, and the 16-client burst did not start handler threads for the rejected clients. No OS thread-count assertion is made by the suite (the environment does not permit `ps`), so bounding is verified by the limiter unit test, the acceptance loop structure and the burst case.

## Recorded limitations

The normative list is THEMIS-REG-001 section 9. In particular: no dependency resolution or remote MVS, no signature or publisher identity, no TLS or non-loopback networking, one mutating server per root (a read-only server may share a root for inspection), no un-yank or deletion, full-buffer HTTP with no chunked transfer, no client cancellation command, SHA-256 only, and no published JSON Schema or fixture directory. The loopback Host/Origin and JSON media-type policy is a browser/DNS-rebinding boundary and not authentication against other local processes; `--token` remains the mutation gate. JSON nesting is capped at 256; stored state is capped at 16 MiB per file and a stored blob at 256 MiB. A failed fetch can leave a partial output directory. Connections are admitted against `--max-connections` (default 128, range 1 to 4096): at most that many handler threads run, and an over-limit connection receives 503 `REG-ERR-OVERLOADED` with `Retry-After: 1` without starting a handler. A shutdown request needs a handler slot, so admin shutdown can receive 503 until a slot is released. Over-load responses bypass Host/Origin/media-type validation because no request is parsed; the accept loop spends at most 250 ms writing one and at most 25 ms / 65536 bytes draining the over-limit request, so a non-reading or slow over-limit client can delay acceptance of other connections by that bounded amount. Threads still running at the drain deadline are detached. V1 gates and the V1 local trust root are unchanged.
