# Themis Remote Package Registry, version 0.1.2

## Companion artifact: loopback HTTP/1.1 registry server and client, content-addressed package blobs, publish, fetch, verify, yank and deterministic errors

**Document ID:** THEMIS-REG-001  
**Version:** 0.1.2  
**Status:** Normative companion artifact; additive post-V1 extension that implements the deferred remote package registry of THEMIS-ARCH-LANG-001 section 13 and section 18  
**Date:** 1 January 2027  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001](../architecture/themis-architecture-spec.md))  
**Companion artifacts:** [THEMIS-PKG-001](../packaging/themis-package-manifest.md) (manifest, digest record, content hash, store and yank records), [THEMIS-STDLIB-001](../stdlib/themis-stdlib.md) sections 11 to 13 (network timeouts, body limits and graceful shutdown conventions)  
**Decision records:** [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md), [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md), [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md), [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md)  
**Implementation:** [`compiler/crates/registry`](../../compiler/crates/registry) (`themis-registry` library and binary), [`tests/registry`](../../tests/registry)  
**Record kinds:** `themis.registry_package_blob.v1`, `themis.registry_index.v1`, `themis.registry_package.v1`, `themis.registry_package_list.v1`, `themis.registry_listing.v1`, `themis.registry_publish_result.v1`, `themis.registry_yank_request.v1`, `themis.registry_yank_result.v1`, `themis.registry_health.v1`, `themis.registry_shutdown.v1`, `themis.registry_error.v1`; reuses `themis.package_yank_index.v1` and `themis.package_yank.v1` of THEMIS-PKG-001  
**Record schema version:** `1.0` for every record kind of this version  
**Examples:** none published as standalone fixture records in version 0.1.2; the conformance suite builds and checks every record on the wire and on disk. See section 9.

## 0. Authority and scope

This document is the versioned normative companion artifact for the deferred capability "remote package registry". The V1 architecture profile defers a remote package registry and resolves local packages only ([THEMIS-ARCH-LANG-001 section 13 and section 18](../architecture/themis-architecture-spec.md); build-plan non-goal). Version 0.1.2 of this artifact defines an additive implementation of that deferred capability. It does not change any V1 decision, lock record, resolver rule or release-gate requirement: the V1 trust root remains the local manifest, lock record and content-addressed store of THEMIS-PKG-001.

In scope:

- one loopback HTTP/1.1 registry server (`themis-registry serve`) that stores published package versions under a registry root;
- one loopback HTTP/1.1 client and CLI (`publish`, `fetch`, `verify`, `yank`, `list`, `info`, `health`, `shutdown`);
- the content-addressed package blob record `themis.registry_package_blob.v1`, with a blob digest over its canonical bytes and the THEMIS-PKG-001 package content hash over its files;
- SHA-256 integrity verification on both server and client, with tamper detection for blobs, content, manifests, provenance, the index and the yank index;
- publish, idempotent re-publish, version immutability, fetch into a package directory, verify without writing, and yank without deleting;
- a bearer-token gate for mutations, an optional read-only mode, an admin token for shutdown, loopback-only bind and dial; a loopback `Host` authority check, cross-origin `Origin` refusal and a JSON media-type requirement on mutation bodies (section 3.2); bounded body and header sizes, strict header parsing, a total wall-clock request-read deadline over head and body, bounded client transport timeouts and a bounded drain; a configurable concurrent-connection limit with accept-path backpressure and a deterministic 503 overload response;
- the closed `REG-ERR-*` error table and the `REG-WARN-YANKED` warning of section 7.

Out of scope for version 0.1.2, and recorded as limitations in section 9:

- dependency resolution, lock generation, `fetch` of transitive dependencies and an MVS resolver over remote versions;
- signing, attestation, transparency logs, a publisher identity or a trust root beyond the shared bearer token;
- TLS, non-loopback network access, replication, high availability, garbage collection, un-yank and storage quota;
- any change to the V1 resolver or lock format of THEMIS-PKG-001.

Authority boundaries:

- [THEMIS-PKG-001](../packaging/themis-package-manifest.md) owns the package manifest record, the digest record `{canonicalization_version, hash_algorithm, digest}`, the package content hash rule (section 2.3), the content-addressed store layout and immutability rule (section 7), the yank records and behaviour (section 6) and the closed `PKG-*` codes. This artifact reuses those definitions through the `themis-pkg` crate and does not redefine them.
- [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) owns the digest record; [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) owns the canonical JSON profile `jcs-rfc8785-1`; [DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md) owns the manifest, lock, store and yank rules consumed here.
- [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) and [THEMIS-GRAMMAR-001 v1.2](../grammar/themis-grammar-v1.md) own the capability vocabulary. This artifact uses the network-layer conventions only as transport conventions for a host tool; it does not define a Themis language capability, effect or stdlib module.
- [THEMIS-STDLIB-001 sections 11 to 13](../stdlib/themis-stdlib.md) own the network API conventions (explicit timeouts, body limits, cancellation, graceful shutdown). This artifact is a Rust host tool, not a stdlib module; it follows the same parameter-explicit conventions and records them in section 6.
- The implementation is std-only Rust with the in-repository `themis-tir` and `themis-pkg` path dependencies. It adds no external crate and contains no `unsafe` code.

If this artifact and an owning specification differ, the owning specification wins.

## 1. Registry model and on-disk layout

A registry root is a directory owned by one server process that performs mutations. A second server started with `--read-only` may read the same root; the conformance suite uses this to test read-only mode against a populated root. Two servers that both mutate one root are outside the scope and are a recorded limitation.

The layout under the registry root is:

| Path | Content | Encoding |
|---|---|---|
| `blobs/sha-256/<digest[0..2]>/<digest>` | Canonical package blob bytes, keyed by the SHA-256 digest of those bytes | Raw bytes; the canonical JSON form of `themis.registry_package_blob.v1` |
| `index.json` | The registry index record `themis.registry_index.v1` | Canonical JSON bytes of the record |
| `yanks.json` | The yank index record `themis.package_yank_index.v1` of THEMIS-PKG-001 section 6.2 | Canonical JSON bytes of the record |

Rules:

1. **Blob addressing.** The blob digest is the SHA-256 digest record of the exact canonical blob bytes: `blob_hash = {canonicalization_version: "jcs-rfc8785-1", hash_algorithm: "sha-256", digest: sha256(blob_bytes)}`. A reader recomputes the digest of the bytes it reads and rejects a mismatch (`REG-ERR-HASH-MISMATCH`). Two different byte strings never share a path.
2. **Package identity.** The package identity is `name@version`, with the package name and numeric SemVer of the manifest. Its content identity is the manifest `content_hash` (THEMIS-PKG-001 section 2.3). Its transport identity is `blob_hash`. The index binds `name@version` to both.
3. **Write-once blobs.** A blob path is never overwritten. If a path already exists with identical bytes the write is a no-op; a differing payload for an existing path is `REG-ERR-BLOB-IMMUTABLE`. Because the path is the SHA-256 digest of the bytes, a differing payload at an existing digest is either a corrupted store or a hash collision; the registry fails closed in both cases.
4. **Publish order.** A publish writes the blob first and then commits the index entry through a temporary file and a rename. A crash between the two steps leaves at most an unreferenced blob; it never leaves an index entry without a blob. A startup check rejects an index entry whose blob file is missing (`REG-ERR-STORE`).
5. **Canonical state files.** `index.json` and `yanks.json` are canonical JSON bytes. A startup that reads a non-canonical or malformed state file fails closed with `REG-ERR-STORE` before announcing a listener.
6. **Yank state.** A yank appends an entry to `yanks.json` and never deletes a blob, an index entry or a manifest. `index.json` has no yank member; yank state is derived from `yanks.json` at read time.
7. **No ambient path in records.** No record contains a clock time, a random value, a local path or a host name. The blob, index and yank records are pure functions of their inputs. The registry root path is configuration and is never a record member.

## 2. Records

Every record of this artifact is a closed ASCII JSON object: an unknown member is `REG-ERR-SCHEMA`. Every record carries `schema_version` `"1.0"` and `record_kind`. Wire and on-disk records are written as the canonical JSON bytes of `jcs-rfc8785-1` (sorted object members, no insignificant whitespace). The record shapes below are normative; a JSON Schema file is not published for version 0.1.2 (section 9).

### 2.1 Package blob (`themis.registry_package_blob.v1`)

The blob is the transport and storage form of one package version. It embeds the canonical package manifest record of THEMIS-PKG-001, the content tree as lowercase hex and the optional package provenance record bound by the manifest.

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"registry_package_blob"`. |
| `name` | string | Package name; MUST equal the manifest `name`. |
| `version` | string | Exact numeric SemVer; MUST equal the manifest `version`. |
| `content_hash` | object | Digest record of the package content tree; MUST equal the manifest `content_hash` and MUST be `sha-256` in version 0.1.2. |
| `manifest` | object | The closed package manifest record `themis.package_manifest.v1` of THEMIS-PKG-001. |
| `files` | array | Content-tree entries, sorted strictly ascending by UTF-8 byte order of `path`; no duplicates; zero or more. |
| `files[].path` | string | Repository-relative ASCII path with `/` separators matching THEMIS-PKG-001 section 2.2. A top-level member named by the THEMIS-PKG-001 content-tree exclusion list, a top-level name starting with `.`, or a `.themis` segment is rejected (`REG-ERR-SCHEMA`). |
| `files[].content_hex` | string | Lowercase hexadecimal encoding of the file bytes; empty string for an empty file. Uppercase or odd-length hex is rejected (`REG-ERR-SCHEMA`). |
| `provenance` | object or null | The canonical `themis.package_provenance.v1` record when `manifest.provenance` is not null, otherwise `null`. |

Blob rules:

1. The manifest is validated with the THEMIS-PKG-001 record rules (`themis-pkg`). The manifest body hash is recomputed during validation.
2. When `manifest.provenance` is null, blob `provenance` MUST be null. When `manifest.provenance` is a digest record, blob `provenance` MUST be an object that passes the THEMIS-PKG-001 provenance validation and whose SHA-256 digest over its canonical bytes equals `manifest.provenance`; a missing or differing record is `REG-ERR-HASH-MISMATCH`.
3. The package content hash is recomputed from `files` under the THEMIS-PKG-001 section 2.3 rule and MUST equal `content_hash`; a mismatch is `REG-ERR-HASH-MISMATCH`. The content hash binds the path, byte length and SHA-256 of every file, not the hex encoding.
4. A publish request body MUST be the exact canonical JCS bytes of the blob; a non-canonical body is `REG-ERR-SCHEMA`. This makes the blob digest a stable function of the record.
5. The `blob_hash` is not a blob member. It is computed by the server over the request body and reported in the index and in package records.
6. Only `sha-256` content and provenance digests are computed by version 0.1.2. A well-formed `blake3` digest record of THEMIS-PKG-001 is refused with `REG-ERR-ALGORITHM`.

### 2.2 Registry index (`themis.registry_index.v1`)

Machine-maintained index stored at `index.json`.

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"registry_index"`. |
| `packages` | array | Published packages, sorted strictly ascending by `name` (UTF-8 byte order); no duplicate name; `versions` non-empty. |
| `packages[].name` | string | Package name of THEMIS-PKG-001. |
| `packages[].versions` | array | Published versions of the package, sorted strictly ascending by numeric SemVer; no duplicate version. |
| `packages[].versions[].version` | string | Exact numeric SemVer. |
| `packages[].versions[].content_hash` | object | Digest record of the package content tree. |
| `packages[].versions[].blob_hash` | object | Digest record of the canonical blob bytes. |

The index does not carry `blob_hash` values for two different packages that share content; each version entry has its own pair. Every yank entry MUST reference an index entry with the same `name`, `version` and `content_hash`; a startup that finds a dangling or mismatched yank entry fails closed with `REG-ERR-STORE`.

### 2.3 Package record (`themis.registry_package.v1`)

The verified view of one package version, returned by `GET /v1/packages/{name}/{version}` and used as the nested `package` member of publish and yank results.

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"registry_package"`. |
| `name` | string | Package name. |
| `version` | string | Exact numeric SemVer. |
| `content_hash` | object | Digest record from the index and manifest. |
| `blob_hash` | object | Digest record from the index. |
| `yanked` | boolean | True when `yanks.json` has an entry for this version. |
| `yank_reason` | string or null | The recorded yank reason when yanked, otherwise null. |
| `manifest` | object | The canonical manifest embedded in the blob. |

A server builds this record only after reading the blob, verifying its SHA-256 blob digest, parsing and validating the blob (including content hash and provenance) and checking that the blob name, version and content hash equal the index entry. A failure of any check is `REG-ERR-HASH-MISMATCH` (server) or `REG-ERR-HASH-MISMATCH`/`REG-ERR-PROTOCOL` (client). The client re-verifies the blob bytes, the content hash and the manifest equality before accepting a fetched record.

### 2.4 Listing and package-list records

`GET /v1/packages` and `themis-registry list` return `themis.registry_listing.v1`:

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"registry_listing"`. |
| `packages` | array | Sorted strictly ascending by `name`; every entry has `name` and `versions`. |
| `packages[].versions[]` | object | `{version, content_hash, blob_hash, yanked, yank_reason}`, sorted strictly ascending by SemVer. |

`GET /v1/packages/{name}` and `themis-registry info --name NAME` (without `--version`) return `themis.registry_package_list.v1`:

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"registry_package_list"`. |
| `name` | string | Package name. |
| `versions` | array | The same version summary entries as the listing, sorted strictly ascending by SemVer; non-empty. |

### 2.5 Publish, yank and shutdown records

| Record kind | Fields | Rule |
|---|---|---|
| `themis.registry_publish_result.v1` | `schema_version`, `record_kind`, `created` (boolean), `package` (`themis.registry_package.v1`) | `created` is true when the publish created a version, false for an identical idempotent re-publish. HTTP status is 201 when created and 200 otherwise. |
| `themis.registry_yank_request.v1` | `schema_version`, `record_kind`, `reason` (non-empty ASCII, at most 1024 bytes), `source_revision` (non-empty ASCII string or null) | Request body of `POST /v1/packages/{name}/{version}/yank`. A null `source_revision` resolves to the manifest `source_revision` of the stored package. |
| `themis.registry_yank_result.v1` | `schema_version`, `record_kind`, `already_yanked` (boolean), `package` (`themis.registry_package.v1`) | `already_yanked` is true for an identical repeated yank; `package.yanked` is true. |
| `themis.registry_health.v1` | `schema_version`, `record_kind`, `status` (`"ok"`), `protocol` (`"themis-registry/1.0"`), `read_only` (boolean) | Unauthenticated liveness record. |
| `themis.registry_shutdown.v1` | `schema_version`, `record_kind`, `status` (`"draining"`), `drain_timeout_ms` (integer) | Response of an authorized shutdown request. |
| `themis.registry_error.v1` | `schema_version`, `record_kind`, `code`, `message` | Error body for every non-2xx response. `code` is a closed `REG-ERR-*` code of section 7. |

### 2.6 Yank index (`themis.package_yank_index.v1`)

The yank index is the record of THEMIS-PKG-001 section 6.2, reused unchanged as `yanks.json`:

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"package_yank_index"`. |
| `entries` | array | `themis.package_yank.v1` records sorted strictly ascending by `(name, version)`; no duplicate. |

A `themis.package_yank.v1` entry carries `schema_version` `"1.0"`, `record_kind` `"package_yank"`, `name`, `version`, the `content_hash` digest record of the yanked version, `yanked` `true` (a `false` value is rejected; un-yank is not supported), `reason` and `source_revision`. The server validates the record with the THEMIS-PKG-001 yank index rules on load; the yank test in the conformance suite asserts the exact record shape and canonical bytes.

## 3. HTTP API

Version 0.1.2 is loopback HTTP/1.1 with one request per connection:

- The server binds a loopback address only (`127.0.0.1` or `::1`). A non-loopback `--bind` is refused before binding with `REG-ERR-BIND`.
- The client dials a loopback `http://` URL only; a non-loopback host, an `https://` URL, a URL with a path or a port of 0 is a usage error (`REG-ERR-USAGE`).
- Requests and responses use `Content-Length`; `Transfer-Encoding` is rejected (`REG-ERR-SCHEMA`). `Expect: 100-continue` is answered with an interim `100 Continue` before the body is read, and the body is then read under the same request deadline.
- Every response carries `Connection: close`, `Cache-Control: no-store`, `Content-Type` and `Content-Length`. JSON records use `application/json`; blob bytes use `application/octet-stream`.
- Request heads are bounded to 8192 bytes and response heads to 16384 bytes. The head reader never buffers more than the limit plus the four terminator bytes; a larger head is 400 `REG-ERR-SCHEMA` and is not read further. A request body above the configured maximum is `REG-ERR-BODY-LIMIT` (413). The default maximum is 4194304 bytes; the CLI accepts `--max-body-bytes N` (at least 1). Response bodies are bounded to 67108864 bytes on the client.
- Header parsing is strict. A header name MUST be an HTTP token with no whitespace before the colon; a header value MUST NOT contain control characters other than horizontal tab; `Content-Length` MUST be a non-empty decimal digit string with no sign and MUST appear at most once; `Transfer-Encoding` is rejected. A violation is 400 `REG-ERR-SCHEMA`.
- Accepted sockets are explicitly switched to blocking mode before I/O. On macOS a socket accepted from a non-blocking listener inherits `O_NONBLOCK`; the server MUST NOT treat the resulting immediate `WouldBlock` as an expired deadline. Reads are bounded by one wall-clock deadline for the whole request head and body rather than by a per-read timeout, so segmented heads, bodies written in several parts, streamed uploads and `Expect: 100-continue` are served, and a slow trickle cannot extend `--request-timeout-ms`. A request that does not deliver a complete head and body within `--request-timeout-ms` (default 5000 ms) is answered with 408 `REG-ERR-TIMEOUT` and the connection is closed.
- Connection admission is bounded by `--max-connections` (default 128, range 1 to 4096; the server records at most that many active handler threads plus the accept loop). A connection accepted while no handler slot is free is answered on the accept path with HTTP 503 `Service Unavailable`, `Retry-After: 1` and a canonical `themis.registry_error.v1` body whose code is `REG-ERR-OVERLOADED`; the request is not read or parsed, no handler thread is created and the connection is closed after a bounded drain (at most 65536 bytes or 25 ms) so a normal client can read the 503 without a reset. A handler thread that cannot be started is reported as the same 503 code with a deterministic message. The accept loop is single-threaded, so while it writes an overload response further connections wait in the OS listen backlog; this is the accept-path backpressure. Overload rejections are transport-level admissions: the Host/Origin/media-type policy of section 3.2 does not apply to them because no request is parsed. The overload response write shares the response-write error reporting of the next bullet and is bounded to 250 ms.
- Response writes have their own wall-clock deadline from `--response-timeout-ms` (default 5000 ms, range 1 to 3600000), separate from the request-read deadline and the client transport deadline. The response head, body and final flush must all fit in that budget; the writer switches the socket to blocking mode and derives each write timeout from the remaining budget. A timeout or I/O error closes the connection and is reported on standard error as `themis-registry: response write failed: <reason>`; the server does not discard a failed write silently and does not retry it. A failed response write does not affect the listener or other requests.
- JSON bodies are parsed with the bounded strict parser of `themis-tir` (maximum array/object nesting depth 256). A deeper document is 400 `REG-ERR-SCHEMA` with a message that names the nesting-depth limit; it MUST NOT abort or crash the process. The same bound applies to `index.json` and `yanks.json`, where a deeper or malformed document is `REG-ERR-STORE` at startup.
- The server accepts one request per connection and closes it. It is thread-per-connection and serializes store mutations under one mutex.

### 3.1 Endpoints

| Method and path | Auth | Request body | Success | Error statuses | Records |
|---|---|---|---|---|---|
| `GET /v1/health` | none | none | 200 | 405 | `registry_health` |
| `GET /v1/packages` | none | none | 200 | 405 | `registry_listing` |
| `GET /v1/packages/{name}` | none | none | 200 | 400, 404, 405 | `registry_package_list` |
| `GET /v1/packages/{name}/{version}` | none | none | 200 | 400, 404, 405, 422 | `registry_package` |
| `PUT /v1/packages/{name}/{version}` | mutation | blob | 201 or 200 | 400, 401, 403, 409, 413, 422, 500 | blob request; `registry_publish_result` |
| `POST /v1/packages/{name}/{version}/yank` | mutation | `registry_yank_request` | 200 | 400, 401, 403, 404, 409, 413, 500 | `registry_yank_result` |
| `GET /v1/blobs/sha-256/{digest}` | none | none | 200 | 400, 404, 405, 422 | raw blob bytes |
| `POST /v1/shutdown` | admin | none | 200 | 401, 403, 405 | `registry_shutdown` |

Rules:

1. A known path with an unlisted method returns 405 `REG-ERR-METHOD`. An unknown path returns 404 `REG-ERR-NOT-FOUND`. Both are deterministic error records.
2. `name` and `version` path segments are validated before use. An invalid package name, version or 64-character lowercase hex digest is 400 `REG-ERR-SCHEMA`.
3. On publish, the blob `name` and `version` MUST equal the path segments; a disagreement is 400 `REG-ERR-PATH-MISMATCH` and nothing is stored.
4. A blob route with a well-formed digest whose blob file is absent is 404 `REG-ERR-NOT-FOUND`. A present blob whose bytes do not hash to the requested digest is 422 `REG-ERR-HASH-MISMATCH`.
5. A `GET /v1/packages/{name}/{version}` whose referenced blob is missing or corrupt is 422 `REG-ERR-HASH-MISMATCH` (a dangling index entry is an integrity failure, never a silent fallback).
6. A yank of a missing version is 404 `REG-ERR-NOT-FOUND`. A yank with the same reason and source revision as the recorded entry is idempotent (200, `already_yanked: true`); a differing reason or source revision is 409 `REG-ERR-YANK-CONFLICT`.
7. A publish of an existing `name@version` with the same `content_hash` and `blob_hash` is idempotent (200, `created: false`) after re-verifying the stored blob. A differing content hash or blob hash is 409 `REG-ERR-VERSION-EXISTS`.
8. An unknown implementation detail in a request body member, a wrong `schema_version`, a wrong `record_kind` or a missing required member is 400 `REG-ERR-SCHEMA`.
9. An internal store I/O failure is 500 `REG-ERR-STORE`. The response never includes the bearer token.

### 3.2 Request authority: Host, Origin and Content-Type

A loopback listener is reachable by every local process and, in a browser on the same machine, by cross-origin pages and DNS-rebinding attacks. Version 0.1.2 therefore applies the following request-authority policy before routing, to reads as well as mutations:

1. **Loopback `Host` authority.** Every request MUST carry a `Host` header whose value is a loopback authority for the port this listener is bound to: `127.0.0.1:<port>`, `localhost:<port>`, `[::1]:<port>` or another loopback IP literal with the same port. The port MUST be present and MUST equal the listener port. A missing or malformed `Host` is 400 `REG-ERR-SCHEMA`; a syntactically valid `Host` that is not this loopback endpoint (for example `evil.example` or `127.0.0.1:<other-port>`) is 403 `REG-ERR-FORBIDDEN`.
2. **Cross-origin refusal.** A request MAY omit `Origin`. If `Origin` is present it MUST be exactly the loopback origin `http://<loopback>:<port>` of this listener (`http://127.0.0.1:<port>`, `http://localhost:<port>` or `http://[::1]:<port>`). Every other value, including `null`, an `https://` origin and a cross-origin page origin, is 403 `REG-ERR-FORBIDDEN`. Same-loopback-origin requests are accepted for local tooling.
3. **JSON media type on mutation bodies.** A publish (`PUT`) or yank (`POST`) body MUST declare `Content-Type: application/json` (case-insensitive media type, optional parameters such as `charset=utf-8`). A missing or different media type, including the CORS-simple `text/plain`, is 400 `REG-ERR-SCHEMA` and the body is not parsed. The media-type check runs after the mutation authority check and read-only check and before any JSON parse. The shutdown request has no body and requires no media type; the Host and Origin checks still apply.

This policy is a browser and DNS-rebinding boundary, not an authentication mechanism against other local processes. A local process can set any `Host`, `Origin` and `Content-Type` it likes. Operators that do not trust every local user or process MUST configure `--token` (and `--admin-token`) and SHOULD treat loopback without a token as a development-only mode. The conformance suite verifies hostile `Host` and `Origin` values on reads and mutations, missing `Host`, wrong port, `localhost` acceptance, same-origin acceptance and non-JSON mutation bodies.

### 3.3 Authorization headers

Mutation endpoints (`PUT` and the yank `POST`) take `Authorization: Bearer <token>` when the server was started with `--token <token>`. A token is 1 to 128 printable ASCII characters without whitespace, double quote or backslash. The expected and provided tokens are each hashed with SHA-256 and the 32 digest bytes are compared in a fixed-length XOR loop with no content early exit and no length-dependent loop. Hashing takes time proportional to the input length, so this is not a formal constant-time guarantee against every scheduler or cache side channel. A missing or wrong token is 401 `REG-ERR-UNAUTHORIZED` without disclosing the expected token. When no `--token` is configured, mutations are permitted only because the listener is loopback and the Host/Origin policy of section 3.2 holds; a deployment that shares a registry root or exposes a loopback port to untrusted local users MUST configure `--token`.

`--read-only` denies every mutation with 403 `REG-ERR-FORBIDDEN` after the token check. With no token configured, a read-only server returns 403 for any mutation. Reads remain available.

`POST /v1/shutdown` takes `Authorization: Bearer <admin-token>` and requires `--admin-token` on the server. A server without an admin token returns 403 `REG-ERR-FORBIDDEN`; a missing header returns 401 `REG-ERR-UNAUTHORIZED`; a wrong token returns 403 `REG-ERR-FORBIDDEN`. The admin token comparison uses the same fixed-length digest comparison.

### 3.4 Shutdown and drain

An authorized shutdown sets the stop flag, answers 200 `themis.registry_shutdown.v1` and stops accepting new connections. The server waits for in-flight connection threads up to `--drain-timeout-ms` (default 5000 ms), then returns. Threads still running at the drain deadline are detached and the process exits; Rust std has no safe thread kill and this artifact does not use `unsafe`. The process exit status is 0 after a successful shutdown. The suite verifies the shutdown response, the exit status and that a later request fails with `REG-ERR-CONNECTION`.

## 4. Publish, fetch and verify semantics

### 4.1 Local package validation (publish)

`themis-registry publish --registry URL --package DIR` validates the package directory locally with `themis-pkg` before any network request:

1. `DIR/themis.manifest.json` MUST parse as a closed `themis.package_manifest.v1` record under THEMIS-PKG-001; schema failures surface the owning `PKG-ERR-SCHEMA` or `PKG-ERR-BARE-DIGEST` code unchanged.
2. `manifest.content_hash.hash_algorithm` MUST be `sha-256` (`REG-ERR-ALGORITHM`).
3. The content tree of THEMIS-PKG-001 section 2.3 (regular files excluding the reserved top-level files and `.themis/`, top-level hidden entries excluded) is read; its content hash MUST equal the manifest `content_hash` (`PKG-ERR-HASH-MISMATCH`).
4. If `manifest.provenance` is not null, `DIR/themis.provenance.json` MUST exist, parse, pass the THEMIS-PKG-001 provenance validation and hash to the recorded digest over its canonical bytes (`PKG-ERR-HASH-MISMATCH`). If `manifest.provenance` is null, no provenance record is sent.
5. The canonical blob record is built and its canonical JCS bytes are sent as the `PUT` body. The blob hash is computed locally and checked against the publish response.

A publish failure before the request leaves the registry unchanged. A publish failure whose error body is a `REG-ERR-*` record is printed with that code.

### 4.2 Server publish validation

The server performs steps 1 to 5 of section 2.1 on the request body and maps package-schema failures to `REG-ERR-SCHEMA`, provenance/content integrity failures to `REG-ERR-HASH-MISMATCH` and an unsupported hash algorithm to `REG-ERR-ALGORITHM`. It then applies the path-equality rule (section 3.1 item 3), the version immutability rule (item 7) and the write-once blob rule (section 1 item 3).

### 4.3 Fetch

`themis-registry fetch --registry URL --name NAME --version VERSION --out DIR`:

1. `GET /v1/packages/{NAME}/{VERSION}` and validate the `themis.registry_package.v1` record: closed members, identity echo, `content_hash` and `blob_hash` digest records with `sha-256`, manifest validity.
2. `GET /v1/blobs/sha-256/{blob_digest}` and verify `sha256(body)` equals `blob_digest` (`REG-ERR-HASH-MISMATCH` otherwise).
3. Parse and validate the blob (section 2.1), including the content hash, the provenance binding and the equality of the blob name, version, content hash and manifest with the package record. Blob bytes MUST be canonical (`REG-ERR-HASH-MISMATCH`).
4. `DIR` MUST be absent or an empty directory; otherwise `REG-ERR-IO`. Write `themis.manifest.json` as the canonical manifest bytes, every content file at its relative path and `themis.provenance.json` as canonical bytes when present. Recompute the content hash of the written directory and compare it with the blob `content_hash` (`REG-ERR-HASH-MISMATCH`).
5. A yanked version is still fetched (yank hides a version from new resolutions; it does not delete the artifact). The CLI writes `warning[REG-WARN-YANKED]: ...` to standard error and the record carries `yanked: true` and the reason. The suite verifies the warning, the blob retention and the successful fetch.

`themis-registry verify` performs steps 1 to 3 for one version or, without `--version`, for every version of the package in the order of the package list, and prints the verified package records without writing files.

The client validates every name and version before it is interpolated into a request target: a package name MUST pass the THEMIS-PKG-001 name pattern and a version MUST parse as numeric SemVer, otherwise `REG-ERR-SCHEMA` is returned locally and no connection is made. `verify` without `--version` re-validates every version string of the package-list response before issuing a follow-up request; a non-SemVer version string is `REG-ERR-PROTOCOL` and no request for that version is sent. The client also validates the digest form of a blob locator before building the blob path.

### 4.4 Command output and exit codes

Every successful command prints one canonical JSON line on standard output: the response record (`registry_publish_result`, `registry_package`, `registry_yank_result`, `registry_listing`, `registry_package_list`, `registry_health` or `registry_shutdown`). Errors print one line `error[CODE]: message` on standard error and nothing on standard output. Exit codes are 0 for success, 2 for a usage error (`REG-ERR-USAGE`) and 1 for every other error.

## 5. Yank

1. A yank record is appended to `yanks.json` with the content hash of the stored version, the reason and the resolved source revision. `yanked` is always `true`; un-yank is not offered by version 0.1.2.
2. A yank never deletes a blob, an index entry or a manifest. The suite checks that the blob file remains and that a fetch of the yanked version succeeds with the warning.
3. A repeated yank with identical reason and source revision is idempotent (`already_yanked: true`, 200). A repeated yank with a different reason or source revision is 409 `REG-ERR-YANK-CONFLICT`; the first entry is kept.
4. A yank of a missing version is 404 `REG-ERR-NOT-FOUND`.
5. `list`, `info` and `fetch` report the yank state and reason. Listing packages and versions is sorted and deterministic.
6. Version 0.1.2 does not run a resolver, so it does not implement the "hidden from new resolutions" rule itself; it exposes the yank state a future remote resolver would consume. This is a recorded limitation of the deferred integration with THEMIS-PKG-001 section 6.

## 6. Limits, timeouts and transport behaviour

| Parameter | Where | Default | Rule |
|---|---|---|---|
| `--bind ADDR` | `serve` | `127.0.0.1:0` | Loopback only; non-loopback is `REG-ERR-BIND`; port 0 chooses an ephemeral port announced on standard output. |
| `--root DIR` | `serve` | `.themis/registry` | Registry root. |
| `--token TOKEN` | `serve`, `publish`, `yank` | none | Bearer token gate for mutations; 1 to 128 printable ASCII characters without whitespace, double quote or backslash. |
| `--admin-token TOKEN` | `serve`, `shutdown` | none | Bearer token gate for shutdown; same form as `--token`. |
| `--read-only` | `serve` | off | Deny mutations with 403 `REG-ERR-FORBIDDEN`. |
| `--max-body-bytes N` | `serve` | 4194304 | Request body limit; 413 `REG-ERR-BODY-LIMIT`. At least 1. |
| `--max-connections N` | `serve` | 128 | Maximum number of concurrently served connections (handler threads). Range 1 to 4096; zero, larger values and non-integers are usage errors (`REG-ERR-USAGE`). A connection accepted above the limit receives 503 `REG-ERR-OVERLOADED` with `Retry-After: 1` and no handler thread is started. |
| `--request-timeout-ms N` | `serve` | 5000 | Total wall-clock deadline for one request head and body; 408 `REG-ERR-TIMEOUT`. Range 1 to 3600000; a larger value is a usage error (`REG-ERR-USAGE`). |
| `--response-timeout-ms N` | `serve` | 5000 | Total wall-clock deadline for writing one response head, body and flush, separate from the request-read deadline. On expiry or I/O failure the connection is closed and the failure is reported on standard error. Range 1 to 3600000; a larger value is a usage error (`REG-ERR-USAGE`). |
| `--drain-timeout-ms N` | `serve` | 5000 | Maximum wait for in-flight connections at shutdown. Range 0 to `i64::MAX` (9223372036854775807); the value is echoed as a non-negative 64-bit integer; a larger value is a usage error (`REG-ERR-USAGE`). |
| `--timeout-ms N` | client commands | 10000 | Client transport deadline for connect, write and read; local `REG-ERR-TIMEOUT`. Range 1 to 3600000; a larger value is a usage error (`REG-ERR-USAGE`). |

The server announces readiness as one line `listening http://<addr>` on standard output and flushes it. It emits no request log lines. Diagnostics go to standard error.

Timeout and cancellation behaviour of version 0.1.2:

- **Request-read timeout (server):** a connection that does not deliver a complete head and body within `--request-timeout-ms` gets 408 `REG-ERR-TIMEOUT` and is closed. The budget is one wall-clock deadline over the whole request; it is not reset by a mid-request write. Accepted sockets are switched to blocking mode and each read timeout is derived from the remaining budget.
- **Connection admission (server):** at most `--max-connections` handler slots exist. With no free slot, an accepted connection receives the deterministic 503 `REG-ERR-OVERLOADED` response (`Retry-After: 1`) and is closed without a thread or a request read; at most 64 KiB of the client's request is drained for at most 25 ms after the response so the 503 is not reset. The admin shutdown request uses a handler slot like any other request and may receive 503 while all slots are occupied; it is processed once a slot frees.
- **Response-write timeout (server):** writing a response is bounded by `--response-timeout-ms`, independently of the request-read budget. A client that stops reading can delay only its own connection thread until that deadline; the server closes the connection and logs `themis-registry: response write failed: timed out after <N> ms` (or an I/O reason) on standard error. No response is retried.
- **Transport timeout (client):** `--timeout-ms` starts a wall-clock deadline before the connect and bounds the connect and the response read; expiry is `REG-ERR-TIMEOUT`. The connect uses the remaining budget, each request write phase (head and body) sets its blocking socket timeout from the remaining budget, and the response read is bounded by the absolute deadline. A blocking write phase can still overshoot the absolute deadline by up to one write timeout when the peer stops reading a large body. A refused connection is `REG-ERR-CONNECTION`. A response write that fails while a complete error response was already read (for example a 413 before the server consumed the body) does not mask the response.
- **Drain (server):** see section 3.4.
- **Bounded local reads:** the on-disk `index.json` and `yanks.json` are limited to 16777216 bytes and a stored blob is limited to 268435456 bytes; both lengths are checked with file metadata and a capped reader before allocation, so an oversized state or blob file is rejected rather than loaded into memory. The limits are declared constants of the store.
- **Cancellation:** version 0.1.2 does not offer a client cancellation command; terminating the client process closes the connection and the server discards the request when it notices the closed socket during a read or write. A completed fetch or publish is atomic at the record level; a partial fetch directory is not removed on error (documented limitation).

## 7. Error and warning codes

Closed server and client code table of version 0.1.2:

| Code | HTTP status | Class | Condition |
|---|---|---|---|
| `REG-ERR-USAGE` | none | CLI | Unknown command, unknown or malformed flag, missing required flag, non-loopback or non-http URL, malformed bind address, invalid or over-limit timeout, drain or max-connections value. Exit code 2. |
| `REG-ERR-SCHEMA` | 400 | request or client | Malformed or over-deep JSON (nesting depth above 256), non-closed record, wrong `schema_version` or `record_kind`, missing or wrong-typed member, non-canonical blob body, invalid name/version/digest path, reserved or malformed file path, missing or malformed `Host`, non-JSON mutation media type, malformed or over-long HTTP request/header, or non-JSON response. |
| `REG-ERR-PATH-MISMATCH` | 400 | server | Publish path `name@version` differs from the blob identity. |
| `REG-ERR-ALGORITHM` | 400 | client or server | A digest or locator uses a hash algorithm other than `sha-256`. |
| `REG-ERR-HASH-MISMATCH` | 422 | integrity | A recomputed blob digest, content hash, manifest hash, provenance hash, index or yank binding, or fetched blob digest differs from the recorded value; a referenced blob is missing or corrupt. |
| `REG-ERR-VERSION-EXISTS` | 409 | server | A publish of an existing `name@version` with a different content hash or blob hash. |
| `REG-ERR-BLOB-IMMUTABLE` | 409 | server store | An attempt to store different bytes at an existing blob path. |
| `REG-ERR-NOT-FOUND` | 404 | server | Unknown endpoint, unknown package or version, unknown blob, yank of a missing version. |
| `REG-ERR-METHOD` | 405 | server | A known path used with an unlisted method. |
| `REG-ERR-BODY-LIMIT` | 413 | server | A request body above `--max-body-bytes`. |
| `REG-ERR-TIMEOUT` | 408 or local | transport | A server request-read deadline or a client transport deadline expired. |
| `REG-ERR-UNAUTHORIZED` | 401 | authority | A mutation or shutdown lacks a bearer token or presents a wrong one. |
| `REG-ERR-FORBIDDEN` | 403 | authority | A `Host` value that is not this loopback registry, a non-loopback or cross-origin `Origin`, a mutation on a read-only server, or shutdown without configured admin authority or with a wrong admin token. |
| `REG-ERR-YANK-CONFLICT` | 409 | server | A repeated yank with a different reason or source revision. |
| `REG-ERR-CONNECTION` | local | transport | The client could not connect to or read from the registry. |
| `REG-ERR-PROTOCOL` | local | transport | A malformed status line, head, header set or non-JSON success body. |
| `REG-ERR-OVERLOADED` | 503 | admission | The concurrent-connection limit (`--max-connections`) is reached, or a handler thread cannot be started. The response carries `Retry-After: 1`; no handler runs and the request is not parsed. |
| `REG-ERR-STORE` | 500 or startup | store | A corrupt, non-canonical, oversized or unreadable index or yank file, a missing referenced blob at startup, a yank entry inconsistent with the index, or a store I/O failure. |
| `REG-ERR-BIND` | startup | server | The listener cannot bind, or `--bind` names a non-loopback address. |
| `REG-ERR-IO` | local | client | A local file or directory operation failed, for example a non-empty fetch output directory. |
| `REG-WARN-YANKED` | warning | client | A fetched version is yanked; printed on standard error, command still exits 0. |

Rules:

1. Local package validation before a publish request reuses the owning THEMIS-PKG-001 codes unchanged (`PKG-ERR-SCHEMA`, `PKG-ERR-BARE-DIGEST`, `PKG-ERR-HASH-MISMATCH`, `PKG-ERR-PATH-ABSOLUTE` and the other `PKG-*` codes `themis-pkg` raises). These are not restated in the `REG-ERR-*` table and the server never returns a `PKG-*` code.
2. The server maps package-schema failures during publish or stored-blob validation to `REG-ERR-SCHEMA` and integrity failures to `REG-ERR-HASH-MISMATCH`.
3. An unknown code received from a registry is surfaced unchanged by the client with its status; the client does not invent a code for it.
4. A code and message are deterministic for a given input and configured state. Messages contain no wall-clock time, random value, process identifier or bearer token. Internal store I/O failures may include the configured store path and the operating-system error text; only the code is part of the stable contract for those failures. Local validation messages may include a local package path.
5. Error responses are canonical `themis.registry_error.v1` records; repeating the same failing request against the same state returns the same bytes.

## 8. Conformance and tests

The conformance suite [`tests/registry/run_registry_suite.py`](../../tests/registry/run_registry_suite.py) builds the released `themis-registry` binary and drives real loopback servers and clients over real sockets. It also cross-checks records independently in Python (content hash, blob reconstruction, canonical JSON, index and yank records, seed provenance package). Recording: [`tests/registry/RESULTS.md`](../../tests/registry/RESULTS.md) and [`tests/registry/RESULTS.json`](../../tests/registry/RESULTS.json). Requirement mapping: [`tests/registry/FEATURE-MAP.md`](../../tests/registry/FEATURE-MAP.md).

| Test ID | Checks |
|---|---|
| `REG-HTTP-01` | Health, listing, package metadata, blob route, 404/405 routing, canonical error bodies, loopback-only bind and URL rules, usage exit codes. |
| `REG-TRANSPORT-01` | A delayed full request, a segmented head, a segmented upload body, `Expect: 100-continue` with an interim `100 Continue`, a 20 KiB body streamed over several writes and a large blob response are all served; a trickled head does not extend the total request-read deadline. |
| `REG-ORIGIN-01` | Hostile `Host` and `Origin` on reads and mutations are 403 `REG-ERR-FORBIDDEN` with no state change; missing or wrong `Host` port is refused; `localhost` Host and same-port loopback `Origin` are accepted; mutation bodies require `application/json` (charset accepted) and `text/plain` or missing `Content-Type` is 400 `REG-ERR-SCHEMA`. |
| `REG-PUBLISH-01` | First publish, identical idempotent re-publish, path mismatch, non-canonical body, version immutability, manifest schema and algorithm refusals, provenance publish. |
| `REG-FETCH-01` | Fetch round trip, canonical manifest materialization, content hash recomputation, non-empty output refusal, unknown package, verify one version and all versions, deterministic listing. |
| `REG-INTEGRITY-01` | Independent blob reconstruction and content-addressed path, on-disk blob tamper detection at blob, metadata and fetch layers with restore, local content hash mismatch, raw tampered content, provenance tamper and missing provenance, tampered index startup refusal. |
| `REG-YANK-01` | Yank hides nothing from fetch, blob retained, canonical yank index matching `themis.package_yank_index.v1`, warning on fetch, listing state, idempotent yank, reason/source-revision conflict, unauthorized and missing-version yank. |
| `REG-AUTH-01` | Mutation token requirement, wrong token, read-only refusal, admin token requirement and wrong admin token, loopback bind refusal. |
| `REG-LIMITS-01` | Body limit above `--max-body-bytes`, malformed raw bodies, unsupported transfer encoding, request-read timeout, 30000-deep JSON (400 `REG-ERR-SCHEMA`, node survives), depth-257 rejection and depth-256 boundary, deep on-disk state (`REG-ERR-STORE`), oversized sparse state and blob files, strict `Content-Length` and header parsing, oversized head, and duration-flag bounds including an `i64::MAX` drain echo. |
| `REG-CLIENT-01` | Client transport timeout against a non-responding listener, connection refused, malformed response protocol error. |
| `REG-SHUTDOWN-01` | Admin shutdown drains, exits 0 and refuses later requests with `REG-ERR-CONNECTION`. |
| `REG-CLIENT-02` | The client rejects invalid package names and versions before connecting; a malicious package-list version is rejected without a follow-up request. |
| `REG-OVERLOAD-01` | Concurrent-connection cap and overload: with `--max-connections 2` and both handler slots occupied, a third request receives 503 `REG-ERR-OVERLOADED`, `Retry-After: 1` and a canonical error record deterministically; 16 concurrent over-limit clients are all rejected while only the two handler slots are admitted; the server recovers when slots are released; `--max-connections` 0, 4097 and non-integer values are usage errors and a limit of 1 serves health and shuts down; Rust tests cover the limiter permit accounting and the 503 overload response. |
| `REG-RESPONSE-01` | Separate response-write deadline and failure observation: Rust tests cover successful writes, write timeout against a non-reading peer, I/O error on a closed peer and the deterministic `response write failed: ...` diagnostic; the black-box `tests/write_timeout.rs` test requests a multi-megabyte blob without reading, observes the timeout diagnostic on standard error and then verifies that health and shutdown still succeed. |

Rust crate tests in [`compiler/crates/registry`](../../compiler/crates/registry) cover digest and hex encoding, blob validation and tamper checks, index and yank record round trips, store idempotency, immutability, yank semantics and reload, strict HTTP header parsing, loopback URL and authority/origin parsing, fixed-length digest token comparison, response-write success/timeout/I/O-error behaviour and its deterministic diagnostics, connection-limiter permit accounting and overload diagnostics, the 503 `Retry-After: 1` overload response, CLI `--max-connections` bounds, an in-process publish/fetch/yank round trip over loopback, read-only and admin behaviour, and a black-box response-write timeout/log integration test.

## 9. Limitations and out of scope

- **No dependency resolution.** The registry stores and serves package versions; it does not resolve dependencies, generate or validate a lock record, fetch transitive dependencies, or apply MVS. `themis-pkg` continues to own resolution; a future integration remains deferred.
- **Yank is visibility metadata only.** Because no resolver consumes the registry in version 0.1.2, "hidden from new resolutions" is not enforced here; the yank record, state and warning are implemented and tested.
- **No un-yank, deletion or garbage collection.** Blobs and index entries are retained; storage grows without bound.
- **No publisher identity, signing, attestation or transparency.** A single shared bearer token gates mutations; tokens are not per publisher, expire, rotate or revoke. The admin token is also a shared bearer token. There is no request audit log.
- **No TLS and no non-loopback networking.** Transport confidentiality and remote-host operation are out of scope; the server refuses non-loopback binds and the client refuses non-loopback URLs. Peer identity is not authenticated. The Host/Origin policy of section 3.2 mitigates browser cross-origin and DNS-rebinding access; it is not authentication against other local processes and does not replace `--token`.
- **Single mutating server per root.** There is no file locking across processes, replication, quorum, backup or migration between roots; two mutating servers on one root may race. A read-only server shares a root only while no other server mutates it.
- **Full-buffer transport.** Request and response bodies are buffered in memory and bounded by the body and response limits; there is no chunked transfer or response streaming (a request body may arrive in several writes and an `Expect: 100-continue` handshake is supported). Response bodies are bounded to 64 MiB. Stored state is capped at 16 MiB per file and a stored blob at 256 MiB; larger files are refused before allocation. No `HEAD`, `Range`, conditional requests, query parameters, keep-alive pooling or redirects are supported.
- **Thread per connection, bounded by `--max-connections`.** Connections are served by one thread each; at most `--max-connections` handler threads exist (default 128, maximum 4096) plus the single accept loop. A connection accepted above the cap is rejected on the accept path with 503 `REG-ERR-OVERLOADED` and `Retry-After: 1`; no accepted-socket queue and no extra handler thread exists, and further connections wait in the OS listen backlog while the accept loop writes rejections. The admin shutdown request uses a handler slot like any other request, so under complete saturation it may receive 503 until a slot frees. Shutdown detaches handler threads that outlive the drain deadline. Slow over-limit clients can hold the accept loop for at most the 250 ms overload write budget plus the bounded drain; normal over-limit clients are rejected promptly.
- **Partial fetch directory.** A failed fetch does not remove a partially written output directory; the caller sees `REG-ERR-*` and the incomplete directory. A successful fetch verifies the written content hash before returning.
- **No client cancellation command.** The client timeout bounds a call; an explicit cancel operation against a running server request is not implemented in version 0.1.2.
- **SHA-256 only.** A well-formed `blake3` content hash of THEMIS-PKG-001 is refused, not computed.
- **JSON depth limit.** The strict JSON parser accepts at most 256 nested arrays/objects; a deeper request body is a deterministic 400 `REG-ERR-SCHEMA` and cannot overflow the stack. The limit is owned by `themis-tir` and applies to every record parser of this artifact.
- **Record validation is implemented in code, not published as JSON Schema.** The closed record shapes of section 2 are exercised by the Rust and Python suites; no schema file or standalone fixture directory is shipped with version 0.1.2. The suite constructs seed records independently rather than validating tracked fixture files.
- **V1 release gates are unchanged.** This artifact implements a deferred post-V1 capability and does not alter the V1 scope, decisions, gates or roadmap truth of THEMIS-ARCH-LANG-001 section 18.

## 10. Versioning and revision history

### 10.1 Version fields

| Field | Value |
|---|---|
| Document ID | `THEMIS-REG-001` |
| Artifact version | `0.1.2` |
| Record schema version | `1.0` |
| Record kinds | section 0 header list |
| Hash algorithms | `sha-256` (record shape admits `blake3` of THEMIS-PKG-001; version 0.1.2 computes and accepts `sha-256` only) |
| Canonical JSON profile | `jcs-rfc8785-1` |
| HTTP profile | Loopback HTTP/1.1, `Content-Length` only, `Connection: close` |
| THEMIS-PKG-001 consumed | 0.1.1 (manifest record schemas 1.0 and 1.1; yank records 1.0; current pin updated from 0.0.1 at release set 0.5.0, no registry record change) |
| THEMIS-STDLIB-001 conventions consumed | 0.0.6 sections 11 to 13 |

### 10.2 Bump rules

- Adding, removing or changing a member of a record kind of this artifact, an endpoint, a status mapping, an error code row or a canonical encoding rule bumps the artifact version and the record schema version when the record shape changes.
- Changing the blob digest or content hash input formula is owned by THEMIS-PKG-001 and requires its schema bump; this artifact follows it.
- Removing or renaming a published endpoint or record kind requires a new version with a compatibility note.

### 10.3 Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.1.2 | 1 January 2027 | Connection admission and overload hardening, additive to record schema 1.0: add the `REG-ERR-OVERLOADED` 503 row, the `--max-connections` server option (default 128, range 1 to 4096) with CLI and server validation, a bounded concurrent-handler limiter (one thread per admitted connection, none for rejected connections), deterministic accept-path 503 `Service Unavailable` responses with `Retry-After: 1` and a canonical `themis.registry_error.v1` body, bounded overload request drain (64 KiB / 25 ms) and an overload write budget (250 ms), and accept-path backpressure through the single accept loop and OS backlog. Sections 3, 6, 7, 8, 9 and the conformance suite updated; `tests/registry` grows from 52 to 55 cases and the crate gains connection-limiter/overload/CLI-bound unit tests. | THEMIS-REG-001 |
| 0.1.1 | 1 January 2027 | Review-hardening revision of the same record schema 1.0 (no record member, endpoint or error code row added or removed). Section 3: accepted sockets are switched to blocking mode and reads use one wall-clock deadline for the whole head and body, so delayed, segmented and streamed requests and `Expect: 100-continue` are served and a trickle cannot extend the request-read timeout; strict header parsing (token names, no signed or duplicate `Content-Length`, no whitespace before the colon, no control characters) and an exact 8192-byte head bound; the bounded strict JSON parser of `themis-tir` caps nesting at 256 with a deterministic 400 `REG-ERR-SCHEMA`. Section 3.2: loopback `Host` authority, cross-origin `Origin` refusal and `Content-Type: application/json` for mutation bodies, with the browser/DNS-rebinding threat model and the rule that this is not authentication against local processes. Section 3.3: fixed-length SHA-256 digest comparison for tokens with no length-dependent loop. Section 4: client validates package names and versions before building request targets and re-validates package-list versions. Section 6: timeout range 1 to 3600000 ms, drain range 0 to `i64::MAX`, bounded state (16 MiB) and blob (256 MiB) reads before allocation. Sections 8 and 9 and the conformance suite updated; `tests/registry` grows from 42 to 52 cases. Further hardening in the same version: response writes use a separate `--response-timeout-ms` deadline and failures are reported on standard error instead of being discarded, covered by unit tests and a black-box `tests/write_timeout.rs` integration test. | THEMIS-REG-001 |
| 0.1.0 | 1 January 2027 | Initial publication of THEMIS-REG-001: loopback HTTP/1.1 registry server and client; content-addressed package blob record with SHA-256 blob digest and THEMIS-PKG-001 content hash; registry index, package, package-list, listing, publish-result, yank-request, yank-result, health, shutdown and error records; publish, fetch, verify, yank, list, info, health and shutdown commands; bearer-token mutation gate, read-only mode and admin shutdown; body, header, timeout and drain limits; closed `REG-ERR-*` table and `REG-WARN-YANKED`; conformance suite and implementation under `compiler/crates/registry` and `tests/registry`. | THEMIS-REG-001 |
