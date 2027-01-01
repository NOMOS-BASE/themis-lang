# Registry suite feature map

Maps the requirements of THEMIS-REG-001 version 0.1.2 to suite cases and Rust
tests. Case names match `RESULTS.json` and `RESULTS.md`.

| Requirement | Spec | Suite cases | Rust tests |
|---|---|---|---|
| Loopback HTTP/1.1 server with bounded heads and bodies and one request per connection | sections 3 and 6 | `registry_health_ok`, `registry_body_limit`, `registry_malformed_raw_request`, `registry_unknown_path_404`, `registry_method_not_allowed` | `http::tests::*`, `server::tests::*` |
| Loopback-only bind and dial | sections 3 and 6 | `registry_loopback_bind_refused`, `registry_non_loopback_url_rejected` | `server::tests::bind_requires_loopback`, `http::tests::loopback_urls_only` |
| Canonical package blob record with embedded manifest, sorted hex files and optional provenance | sections 2.1 and 2.2 | `registry_publish_creates_version`, `registry_publish_noncanonical_blob_rejected` | `blob::tests::*` |
| SHA-256 blob digest and content-addressed path | sections 1 and 2.1 | `registry_publish_creates_version` (independent blob reconstruction and on-disk path), `registry_blob_tamper_detected` | `store::tests::blob_immutability_and_tamper_detection` |
| THEMIS-PKG-001 package content hash recomputation on server and client | sections 2.1 and 4 | `registry_publish_tampered_content_raw`, `registry_publish_content_hash_mismatch_local`, `registry_fetch_roundtrip`, `registry_blob_tamper_detected` | `blob::tests::tampered_content_is_hash_mismatch`, `store::tests::*` |
| Provenance binding and validation | sections 2.1 and 4.1 | `registry_publish_provenance_roundtrip`, `registry_provenance_tamper_rejected` | `blob::tests::*`, `store::tests::*` (provenance path through seed package in the Python suite) |
| Publish, idempotent re-publish and version immutability | sections 3.1, 4.1, 4.2 | `registry_publish_creates_version`, `registry_publish_idempotent`, `registry_publish_version_immutable` | `store::tests::publish_is_idempotent_and_version_is_immutable` |
| Publish path identity and manifest schema validation | sections 2.1, 3.1, 4.2 | `registry_publish_path_mismatch`, `registry_publish_manifest_schema_invalid`, `registry_publish_requires_token` | `blob::tests::*` |
| SHA-256-only algorithm rule | sections 2.1 and 7 | `registry_publish_blake3_rejected` | `digest::tests::locator_requires_sha256` |
| Fetch materialization, canonical manifest, verification, non-empty output and unknown package | sections 4.3 and 4.4 | `registry_fetch_roundtrip`, `registry_fetch_nonempty_out_rejected`, `registry_fetch_unknown_package`, `registry_verify_versions` | `client.rs` verified fetch; Python end-to-end |
| Canonical index and yank state files, sort rules and startup fail-closed | sections 1, 2.2, 2.6 | `registry_publish_creates_version` (canonical index), `registry_tampered_index_store_error` | `index::tests::*`, `store::tests::*` |
| Yank hides nothing from fetch, blob retained, index record conformance, warning | sections 2.6 and 5 | `registry_yank_hides_and_preserves_blob`, `registry_yank_index_record_conformance`, `registry_yank_fetch_warns_and_succeeds`, `registry_yank_listing_state` | `store::tests::yank_semantics_and_reload` |
| Yank idempotency, conflict, authorization and missing version | sections 3.1 item 6 and 5 | `registry_yank_idempotent_and_conflict`, `registry_yank_errors` | `store::tests::yank_semantics_and_reload` |
| Mutation bearer gate and read-only mode | section 3.2 | `registry_publish_requires_token`, `registry_read_only_mode` | `server::tests::tokens_compare_in_constant_time_style`, `tests/roundtrip.rs` |
| Admin shutdown authority, drain and exit status | section 3.3 | `registry_graceful_shutdown`, `registry_read_only_mode` | `tests/roundtrip.rs` |
| Deterministic error records and exit codes | sections 4.4 and 7 | `registry_unknown_path_404`, `registry_fetch_unknown_package`, `registry_usage_errors`, `registry_client_*`, plus repeated-error assertions in several cases | `cli::tests::*`, `blob::tests::*`, `index::tests::*` |
| Request-read and client transport timeouts | section 6 | `registry_request_read_timeout`, `registry_client_transport_timeout`, `registry_client_connection_refused`, `registry_client_protocol_error` | `http::tests::*` |
| Listing, info, health and verify commands | sections 2.3 to 2.5 and 4.4 | `registry_health_ok`, `registry_list_empty`, `registry_list_deterministic`, `registry_yank_listing_state`, `registry_verify_versions` | `cli::tests::*` |

Not covered because out of scope for version 0.1.2 (THEMIS-REG-001 section 9):
dependency resolution and remote MVS, lock generation or validation, signatures
and publisher identity, TLS, replication, un-yank and deletion, client
cancellation, and a published JSON Schema or fixture directory.

## Independent post-V1 review hardening regressions (version 0.1.1)

| Review finding | Requirement | Suite cases / Rust tests |
|---|---|---|
| B1 accepted sockets inherit `O_NONBLOCK`, immediate 408 on segmented requests | Section 3: blocking accepted sockets, one wall-clock head+body deadline, segmented/streamed bodies and `Expect: 100-continue` | `registry_segmented_requests_and_expect`, `registry_request_read_trickle_deadline`, `registry_request_read_timeout` |
| B2 unbounded JSON nesting aborts the process | Section 3: bounded strict JSON parser (nesting depth at most 256), deterministic 400/`REG-ERR-STORE` | `registry_deep_json_rejected`, `registry_tampered_index_store_error` |
| M1 hostile Host/Origin and non-JSON mutation bodies | Section 3.2: loopback Host authority, cross-origin Origin refusal, JSON media type on publish/yank | `registry_host_origin_policy`, `registry_content_type_policy` |
| m1 token comparison overclaim | Section 3.3: fixed-length SHA-256 digest comparison, claim narrowed | `server::tests::tokens_compare_without_length_dependent_loop`, spec text |
| m2 client request-target injection | Section 4: local name/version/digest validation, package-list version re-validation | `registry_client_validates_name_version` |
| m4 u64 to i64 duration casts | Section 6: timeout and drain ranges, defensive clamp | `registry_duration_bounds` |
| m5 read-before-size-bound | Section 6: bounded state (16 MiB) and blob (256 MiB) reads before allocation | `registry_oversized_state_rejected`, `registry_oversized_blob_rejected` |
| n1/n2 header leniency and head off-by-chunk | Section 3: strict header parsing and exact 8192-byte head bound | `registry_header_strictness`, `http::tests::header_parsing_is_strict` |

## Connection admission and overload hardening (version 0.1.2)

| Requirement | Requirement source | Suite cases / Rust tests |
|---|---|---|
| Configurable concurrent-connection limit (default 128, range 1 to 4096), CLI/server validation | Spec sections 3, 6; design section 3 | `registry_connection_limit_bounds`, `server::tests::connection_limiter_enforces_cap_and_releases_permits`, `cli::tests::max_connections_flag_is_bounded` |
| Deterministic overload result: 503 `REG-ERR-OVERLOADED`, `Retry-After: 1`, canonical error record, no handler run | Spec sections 3, 7, 9 | `registry_connection_limit_overload`, `registry_connection_limit_burst`, `http::tests::overload_response_is_503_with_retry_after`, `server::tests::overload_messages_are_deterministic` |
| Bounded handler/thread growth and accept-path backpressure without a thread per over-limit connection | Spec sections 3, 9; design section 3 | 16 concurrent over-limit clients all rejected in `registry_connection_limit_burst` while two handler slots are held; limiter permit accounting unit test; no accepted-socket queue |
| Recovery after slots are released and graceful shutdown still works | Spec sections 3, 6 | `registry_connection_limit_overload`, `registry_connection_limit_burst`, `registry_connection_limit_bounds`, `registry_graceful_shutdown` |
