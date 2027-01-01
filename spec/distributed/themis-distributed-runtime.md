# Themis Distributed Runtime, version 0.1.4

## Companion artifact: loopback node server, remote dispatch protocol, capability and authority checks, deterministic failures, timeouts and cancellation, and the process-isolated executable bridge

**Document ID:** THEMIS-DIST-001  
**Version:** 0.1.4  
**Status:** Normative companion artifact; additive post-V1 extension that implements the deferred distributed runtime of THEMIS-ARCH-LANG-001 section 18  
**Date:** 2 January 2027  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001](../architecture/themis-architecture-spec.md))  
**Companion artifacts:** [THEMIS-REVEVO-001](../runtime/themis-runtime-evolution.md) (process-isolated native executable bridge convention), [THEMIS-STDLIB-001](../stdlib/themis-stdlib.md) sections 11 to 14 (network MUST conventions and capability policy vocabulary), [THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md) v1.2 (capability classes and rights)  
**Decision records:** [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md), [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md), [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md), [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md)  
**Implementation:** [`compiler/crates/dist`](../../compiler/crates/dist) (`themis-dist` library and binary), [`tests/distributed`](../../tests/distributed)  
**Record kinds:** `themis.dist_node_config.v1`, `themis.dist_node_health.v1`, `themis.dist_export_list.v1`, `themis.dist_dispatch_request.v1`, `themis.dist_dispatch_response.v1`, `themis.dist_cancel_request.v1`, `themis.dist_cancel_response.v1`, `themis.dist_shutdown_response.v1`, `themis.dist_error.v1`  
**Record schema version:** `1.0` for every record kind of this version  
**Examples:** none published as standalone fixture records in version 0.1.4; the conformance suite builds and checks every record on the wire. See section 9.

## 0. Authority and scope

This document is the versioned normative companion artifact for the deferred capability "distributed runtime". The V1 architecture profile defers distributed execution ([THEMIS-ARCH-LANG-001 section 18](../architecture/themis-architecture-spec.md); build-plan non-goal). Version 0.1.4 of this artifact defines an additive implementation of that deferred capability as loopback nodes with a remote dispatch protocol. It does not change any V1 decision, gate, runtime-evolution contract, guarantee or roadmap truth.

### 0.1 What executes in version 0.1.4

This section states exactly what a node can execute. A reader must not extend the claim beyond this list.

1. **Expression exports (`kind: "expr"`, the default).** A node evaluates a closed deterministic expression language over JSON values, defined in section 4. This is a small total functional expression evaluator (integer arithmetic, text and array operations, conditionals, indexing, sequencing and a cancellable `sleep`) configured in the node file. It is **not** Themis source code, canonical TIR, bytecode or a compiled Themis module; it is a deterministic fixture and wiring language for local testing of the dispatch protocol and authority model. Its operations and limits are stated in section 4 and it has no host effect other than timing, cancellation and the node-applied runtime resource-contract checkpoint.
2. **Executable exports (`kind: "exec"`).** A node spawns a host executable configured by the node operator in a separate child process, with no shell, and maps the process exit status to the integer result. This is the process-isolated native executable bridge of THEMIS-REVEVO-001 section 1.1 and section 9.3 item 8, realised as a declared subprocess adapter: a Themis executable produced by `themis-build` executable mode carries the nullary `themis_main () -> i64` entry point, the OS exposes the result as the exit status and the runtime spawns it as a child process. The bridge does not load code into the node's address space. The conformance suite builds a real Themis program with `themis-build` and dispatches it through this path (result 42).
3. **What is not executed.** Version 0.1.4 does **not** load or execute Themis bytecode, canonical TIR, `themis-vm` modules, `themis-runtime` reloadable units or standard-library modules. It has no scheduler, placement service, service discovery, work stealing, distributed transactions, shared state, message queue, retry policy, circuit breaker or consensus protocol. It has no cross-node state and no multi-hop call. "Distributed runtime" in this artifact means: several loopback node processes with independent configuration and failure domains, reachable through one HTTP/1.1 dispatch protocol, with a deterministic client-side route selection across nodes (section 7).

In scope:

- one loopback HTTP/1.1 node server (`themis-dist serve`) that loads a closed node configuration, binds a loopback address and serves the endpoints of section 3;
- a client and CLI (`call`, `cluster`, `cancel`, `health`, `exports`, `shutdown`, `check-config`);
- capability and authority checks: allowlisted callers, caller-bound opaque capability tokens, class and rights policy satisfaction, audited non-attenuable root grants and subset-only attenuation parent links (section 2);
- typed export parameters and argument validation;
- deterministic failures through the closed `DIST-ERR-*` table, a checked deterministic expression evaluator, an invocation deadline and cooperative cancellation at every step and during `sleep` or child-process polling;
- the runtime resource contract: the node validates the ambient `THEMIS_RESOURCE_*` environment at startup and enforces the effective process CPU budget (with explicit-rate checkpoint throttling) for in-process expression evaluation, mapping an overrun to the closed `DIST-ERR-RESOURCE` invocation error without exiting the node (sections 1.5 and 4);
- the process-isolated executable bridge with capability policy, timeout and cancellation applied (section 6);
- bounded HTTP: request and response header limits, request body limit, request-read timeout, client transport timeout and a bounded drain on shutdown;
- a loopback `Host` authority check, cross-origin `Origin` refusal and a JSON media-type requirement on dispatch and cancel bodies (section 3.2), strict header parsing, an exact head bound, one wall-clock request-read deadline over head and body, a bounded strict JSON parser (nesting depth at most 256) and duration bounds on CLI flags; a configurable concurrent-connection limit with accept-path backpressure and a deterministic 503 overload response;
- shutdown that cancels remaining in-flight dispatches at the drain deadline, waits a short grace period for executable children to be killed and reaped, and only then detaches remaining threads.

Out of scope for version 0.1.4, and recorded as limitations in section 10:

- executing compiled Themis modules or any Themis bytecode or TIR in a node;
- TLS, non-loopback networking, node authentication beyond opaque bearer tokens, capability issuance, expiry, revocation or rotation;
- distributed state, persistence, replication, failover, retries, discovery, consensus, health-aware routing or multi-hop dispatch;
- streaming responses, keep-alive pooling, HTTP/2, chunked transfer, redirects, query parameters and `HEAD`;
- argument passing, environment or working-directory override, standard-output capture, process-group kill or node-imposed memory or CPU limits on child processes;
- any change to THEMIS-REVEVO-001, the `themis-runtime` crate or any V1 runtime contract.

Authority boundaries:

- [THEMIS-REVEVO-001 section 1.1 and section 9.3 item 8](../runtime/themis-runtime-evolution.md) own the native executable bridge convention that section 6 of this artifact consumes (nullary `themis_main () -> i64`, exit status as result, process isolation, no in-process Mach-O loading in a safe std-only runtime).
- [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), [THEMIS-LANG-LDS-001 section 8.2](../language/themis-language-design-spec.md) and [THEMIS-GRAMMAR-001 v1.2](../grammar/themis-grammar-v1.md) own the closed capability classes, the closed rights set, the non-attenuable root-grant classes and the attenuation/audit rules. This artifact evaluates those rules over a node configuration; it does not define language syntax or semantics.
- [THEMIS-STDLIB-001 section 14](../stdlib/themis-stdlib.md) owns the Agent SDK capability-policy vocabulary and the runtime dispatch refusal pattern (`STD-E-AGT-08`). This artifact applies the same vocabulary at a process boundary with its own `DIST-ERR-*` result codes; the stdlib codes are not returned.
- [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) owns structured cancellation and cooperative cancellation at declared checkpoints. This artifact declares its checkpoints in section 5 and does not change the language cancellation model.
- [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md) owns the `Result` error model and the prohibition of panic as ordinary control flow. Every operation of this artifact returns a deterministic error record or a typed error; no input is allowed to panic a node.
- [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) and [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md) own the runtime-evolution and tier decisions. This artifact is a separate host tool and does not implement hot-swap or a reloadable-unit replacement.

If this artifact and an owning specification differ, the owning specification wins.

## 1. Node model and configuration

### 1.1 Node identifier and configuration file

A node is one server process loading one `themis.dist_node_config.v1` record from an ASCII JSON file of at most 4194304 bytes. The file length is checked with file metadata and a capped reader before allocation, so an oversized or growing file is `DIST-ERR-CONFIG` without being loaded into memory. The record is parsed with the bounded strict JSON parser of `themis-tir` (maximum nesting depth 256); a deeper document is `DIST-ERR-CONFIG`. The record is closed: an unknown member is `DIST-ERR-CONFIG`.

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"dist_node_config"`. |
| `node_id` | string | `^[a-z][a-z0-9-]{0,31}$`; echoed in every node response. |
| `allowed_callers` | array | Zero or more unique caller identifiers matching `^[a-z][a-z0-9_-]{0,31}$`; at most 64. An empty list denies every dispatch (`DIST-ERR-AUTHORITY`). |
| `exports` | array | Zero or more unique export declarations; at most 256; sorted by `name` in every response. |
| `capabilities` | array | Zero or more unique capability grants; at most 256. |

### 1.2 Export declaration

| Field | Type | Rule |
|---|---|---|
| `name` | string | Unique export name matching `^[a-z][a-z0-9_.-]{0,63}$`. |
| `module_id` | string | Module identity matching the same pattern; used for provenance and labels only. |
| `generation` | string | Must equal `<module_id>@g<n>` where `<n>` is one or more digits; the generation-ID shape of THEMIS-REVEVO-001. The node does not load a generation from the manifest; the field is a declared identity label. |
| `kind` | string | Optional; `"expr"` (default) or `"exec"`. Any other value is `DIST-ERR-CONFIG`. |
| `params` | array | Zero or more typed parameters; at most 8; unique names matching `^[a-z][a-z0-9_]{0,31}$`. Each entry is the closed object `{name, type}`. |
| `params[].type` | string | Closed set `int`, `bool`, `text`, `value`. |
| `policy` | object | Closed capability policy `{class, rights, audit}`; see section 2. |
| `body` | object | Required for `kind: "expr"` and forbidden for `kind: "exec"`; a closed expression of section 4. |
| `executable` | string | Required for `kind: "exec"` and forbidden for `kind: "expr"`; absolute ASCII path to a regular executable file. The path is validated at configuration load and is never disclosed by `/v1/exports`. |

Rules for `kind: "exec"` exports:

1. `params` MUST be empty; the executable bridge entry point is nullary (`themis_main () -> i64`). A non-empty `params` is `DIST-ERR-CONFIG`.
2. The policy MUST use the non-attenuable root-grant class `process_control` and MUST carry `audit: true`; otherwise `DIST-ERR-CAPABILITY-POLICY`.
3. The `executable` path MUST be absolute, MUST exist, MUST be a regular file and, on Unix, MUST have an execute permission bit; otherwise `DIST-ERR-CONFIG`. The file is checked at configuration load, not on every dispatch.
4. The node does not verify that the executable was produced by the Themis toolchain. The operator's configuration is the trust decision for what a node runs.

### 1.3 Parameter binding

At dispatch, the argument array length MUST equal `params` length and each argument value MUST match its declared type: `int` accepts a JSON integer, `bool` a JSON boolean, `text` a JSON string, `value` any JSON value of the value model (null, boolean, integer, string, array, object). A count or type mismatch is `DIST-ERR-ARGS` with a deterministic message and the handler MUST NOT run. Arguments are bound positionally by parameter name.

### 1.4 Node configuration errors

`themis-dist check-config --config FILE` loads and validates a configuration without binding. Configuration failures exit 1 and print `error[DIST-ERR-CONFIG]` or `error[DIST-ERR-CAPABILITY-POLICY]`:

- `DIST-ERR-CONFIG`: unreadable, oversized, malformed or over-deep JSON file (nesting depth above 256), non-closed record, wrong schema or kind, invalid node/caller/export/parameter name or pattern, duplicate export, invalid generation, unknown or `kind`-inconsistent members, unknown expression operator or malformed expression, unknown parameter reference, expression nesting depth above the limit of 64 (the root is depth 0), missing or non-executable executable path, exec parameters, or over-limit counts.
- `DIST-ERR-CAPABILITY-POLICY`: unknown capability class or right, duplicate right, empty rights, duplicate capability token, a grant for a caller not in `allowed_callers`, a policy without the `call` right, a policy naming a non-attenuable root-grant class without `audit: true`, a root grant of a non-attenuable class without `audit: true`, a derived grant of a non-attenuable root-grant class, a derived grant carrying `audit: true`, a grant whose class, caller or rights differ from its parent (rights widening), a missing parent or a parent cycle.

### 1.5 Runtime resource contract

`themis-dist serve` (and the in-process `serve_on` path) reads and validates the ambient `THEMIS_RESOURCE_*` environment once at node startup, before readiness is announced and before any connection is accepted, using the shared `themis-runner` contract parser. Absent or `auto` values mean unset for that knob; an invalid value is a startup usage error: `DIST-ERR-USAGE` on standard error (the message names the `RES-E-*` configuration code) and exit 2, with no listener announced. Node configuration-file errors remain `DIST-ERR-CONFIG` (or `DIST-ERR-CAPABILITY-POLICY`) and exit 1; the two error classes are distinct. `check-config` validates only the node configuration file and does not run the startup environment check.

The validated effective CPU budget (`THEMIS_RESOURCE_CPU_BUDGET_US`; `auto` or absent means no absolute cap) and an explicitly configured CPU rate (`THEMIS_RESOURCE_CPU_RATE_PERCENT`) apply to in-process expression evaluation as described in section 4 rule 3. The node does not enforce the memory limit, jobs, maximum tasks or maximum threads from the contract on itself or on its evaluator, and the dispatch request has no per-invocation resource override; those are limitations of section 10. Executable exports inherit the node's environment, including the `THEMIS_RESOURCE_*` variables, through the existing child spawn; the node does not charge the child's memory or CPU to the node's own budget, and any limit on the child is the child runtime's or wrapper's own contract.

This startup read does not give expressions access to the environment: expressions remain closed as stated in section 4, and the contract is consulted by the node, not by the expression language.

## 2. Capability and authority model

### 2.1 Vocabulary

The capability vocabulary is the closed set of THEMIS-GRAMMAR-001 v1.2 and DR-LDS-O13:

| Kind | Closed set |
|---|---|
| Capability class | `generic` (the default attenuable generic class), `filesystem`, `network`, `process_control`, `ffi`, `device` |
| Capability right | `read`, `write`, `call`, `attenuate` |
| Non-attenuable root-grant classes | `process_control`, `ffi`, `device` |

Rights are duplicate-free, non-empty and written in the canonical order `read`, `write`, `call`, `attenuate`.

### 2.2 Capability grants

A node configuration carries a table of capability grants. A grant is the closed object:

| Field | Type | Rule |
|---|---|---|
| `caller_id` | string | Caller identifier of section 1.1; MUST be in `allowed_callers`. |
| `token` | string | Opaque capability token; 1 to 128 printable ASCII characters without whitespace, double quote or backslash; unique within the table. |
| `class` | string | One of the closed classes. |
| `rights` | array | Non-empty duplicate-free rights list. |
| `parent` | string or null | Optional; the token of the parent grant. A grant without a parent is a root grant. |
| `audit` | boolean | Optional, default false. Mandatory true on a root grant of a non-attenuable class; forbidden true on a derived grant. |

Derivation rules (all checked at configuration load):

1. A parent token MUST name an existing grant in the same table.
2. Parent links MUST be acyclic; the chain terminates at a root grant.
3. A derived grant MUST have the same `class` and `caller_id` as its parent.
4. The derived grant `rights` MUST be a subset of the parent `rights`; a superset or an added right is rejected. Attenuation mints a new capability with a rights subset and never widens authority.
5. A derived grant of a non-attenuable root-grant class (`process_control`, `ffi`, `device`) is rejected; those three classes are non-attenuable root grants of DR-LDS-O13.
6. A root grant of a non-attenuable class MUST carry `audit: true`; a root grant of an attenuable class may carry either value.

The configuration file is the authority root. Version 0.1.4 issues no tokens dynamically, has no token expiry or revocation, and has no per-export token list: the grant table plus each export's policy decide authorization.

### 2.3 Export capability policy

An export declares `policy = {class, rights, audit}`:

- `class` is one of the closed classes and `rights` is a non-empty duplicate-free subset of the closed rights and MUST include `call` (a dispatch is a call boundary).
- For the three non-attenuable root-grant classes, `audit` MUST be true.
- A policy restricts; it grants nothing. The caller supplies the capability at dispatch.

### 2.4 Dispatch authorization order

A node evaluates authorization in this fixed order; the first failing check determines the error, and a denial never invokes the handler and never discloses a token:

1. Parse and validate the dispatch request record (section 3.4): `DIST-ERR-SCHEMA`, or `DIST-ERR-ARGS` when the argument array has more than 32 entries.
2. Caller authority: `caller` MUST be in `allowed_callers`; otherwise `DIST-ERR-AUTHORITY`.
3. Capability presence: an empty `capability` string is the "no capability presented" value and returns `DIST-ERR-UNAUTHORIZED`.
4. Capability authentication: the token MUST exist in the grant table; otherwise `DIST-ERR-CAPABILITY-DENIED` with the message `capability token is not recognized`. The grant table is scanned in full (at most 256 grants) without an early exit on a match, and each comparison hashes the configured token and the provided token with SHA-256 and XORs the 32 digest bytes in a fixed-length loop with no content early exit and no length-dependent loop. Hashing takes time proportional to the input length, so this is not a formal constant-time guarantee against every scheduler or cache side channel. The message never echoes the token.
5. Capability/caller binding: the grant `caller_id` MUST equal the request `caller`; otherwise `DIST-ERR-AUTHORITY`.
6. Export lookup: the export MUST exist; otherwise `DIST-ERR-EXPORT-NOT-FOUND`. Authority is checked before export lookup, so an unauthorized caller cannot probe the export table.
7. Capability policy: the grant `class` MUST equal the policy `class`, and the grant `rights` MUST cover every policy right; otherwise `DIST-ERR-CAPABILITY-DENIED`. The message names the mismatching class or the missing rights (in canonical right order), never the token.
8. Argument binding (section 1.3): `DIST-ERR-ARGS`.
9. Duplicate in-flight request identifier: `DIST-ERR-DUPLICATE-REQUEST` (section 5.4).
10. Register the active request, run the export, remove the registration and return the result or a failure record.

A capability value is therefore an explicit opaque bearer value bound to one caller, with one class and a rights set. There is no ambient authority: a dispatch without a capability value is refused, even on loopback. A policy refusal is an additional closed gate at the node boundary; there is no compile-time capability analysis in this host tool and this artifact does not claim the static authority obligations of DR-LDS-O13.

### 2.5 Cancel and shutdown authority

- A cancel request authenticates with the same steps 2 to 5 of section 2.4. It then requires an in-flight request with the given identifier (`DIST-ERR-UNKNOWN-REQUEST`) and requires the cancel caller and capability to equal the in-flight dispatch caller and capability (`DIST-ERR-AUTHORITY` otherwise). A different valid capability of the same caller, or a valid capability of another caller, cannot cancel someone else's dispatch. A successful cancel returns 200 and sets the dispatch cancellation flag.
- Shutdown requires `Authorization: Bearer <admin-token>` and a server started with `--admin-token`. No configured admin token is 403 `DIST-ERR-AUTHORITY`; a missing header is 401 `DIST-ERR-UNAUTHORIZED`; a wrong token is 403 `DIST-ERR-AUTHORITY`. The admin token uses the same fixed-length SHA-256 digest comparison and is never echoed.
- The health and export-list endpoints require no capability. They disclose the node identifier, protocol version, export names, module and generation labels, parameter names and types, kinds and policies; they never disclose capability tokens or executable paths.

## 3. Remote dispatch protocol

### 3.1 HTTP transport

Version 0.1.4 is loopback HTTP/1.1 with one request per connection and `Content-Length` bodies:

- The node binds a loopback address only (`127.0.0.1` or `::1`); a non-loopback `--bind` is refused before binding with `DIST-ERR-BIND`. The client dials loopback `http://` URLs only; any other URL is a usage error (`DIST-ERR-USAGE`).
- `Transfer-Encoding` is rejected (`DIST-ERR-SCHEMA`); `Expect: 100-continue` is answered with an interim `100 Continue` before the body is read, and the body is then read under the same request deadline.
- Every response carries `Connection: close`, `Cache-Control: no-store`, `Content-Type: application/json` and `Content-Length`. Response bodies are canonical JSON bytes of the response record.
- Request heads are bounded to 8192 bytes and response heads to 16384 bytes. The head reader never buffers more than the limit plus the four terminator bytes; a larger head is 400 `DIST-ERR-SCHEMA` and is not read further. A request body above `--max-body-bytes` (default 65536) is 413 `DIST-ERR-BODY-LIMIT`. Client responses are bounded to 67108864 bytes.
- Header parsing is strict. A header name MUST be an HTTP token with no whitespace before the colon; a header value MUST NOT contain control characters other than horizontal tab; `Content-Length` MUST be a non-empty decimal digit string with no sign and MUST appear at most once; `Transfer-Encoding` is rejected. A violation is 400 `DIST-ERR-SCHEMA`.
- Accepted sockets are explicitly switched to blocking mode before I/O. On macOS a socket accepted from a non-blocking listener inherits `O_NONBLOCK`; the node MUST NOT treat the resulting immediate `WouldBlock` as an expired deadline. Reads are bounded by one wall-clock deadline for the whole request head and body rather than by a per-read timeout, so segmented heads, bodies written in several parts, streamed uploads and `Expect: 100-continue` are served, and a slow trickle cannot extend `--request-timeout-ms`. A request that does not deliver a complete head and body within `--request-timeout-ms` (default 5000 ms) is answered with 408 `DIST-ERR-REQUEST-TIMEOUT` and closed.
- Connection admission is bounded by `--max-connections` (default 128, range 1 to 4096; the node records at most that many active handler threads plus the accept loop). A connection accepted while no handler slot is free is answered on the accept path with HTTP 503 `Service Unavailable`, `Retry-After: 1` and a canonical `themis.dist_error.v1` body whose code is `DIST-ERR-OVERLOADED`; the request is not read or parsed, no handler thread is created and the connection is closed after a bounded drain (at most 65536 bytes or 25 ms) so a normal client can read the 503 without a reset. A handler thread that cannot be started is reported as the same 503 code with a deterministic message. The accept loop is single-threaded, so while it writes an overload response further connections wait in the OS listen backlog; this is the accept-path backpressure. Overload rejections are transport-level admissions: the Host/Origin/media-type policy of section 3.2 does not apply to them because no request is parsed. The overload response write shares the response-write error reporting of the next bullet and is bounded to 250 ms.
- Response writes have their own wall-clock deadline from `--response-timeout-ms` (default 5000 ms, range 1 to 3600000), separate from the request-read deadline and the client transport deadline. The response body, head and final flush must all fit in that budget; the writer switches the socket to blocking mode and derives each write timeout from the remaining budget. A timeout or I/O error closes the connection and is reported on standard error as `themis-dist: response write failed: <reason>`; the node does not discard a failed write silently and does not retry it. A failed response write does not affect the listener or other requests.
- JSON bodies are parsed with the bounded strict parser of `themis-tir` (maximum array/object nesting depth 256). A deeper dispatch, cancel or config document is a deterministic `DIST-ERR-SCHEMA` (request) or `DIST-ERR-CONFIG` (configuration) with a message naming the nesting-depth limit; it MUST NOT abort or crash the node.
- The node is thread-per-connection; dispatch runs on the connection thread while the cancel endpoint runs on another connection thread and shares only the active-request map and the cancellation flag.

### 3.2 Request authority: Host, Origin and Content-Type

A loopback node is reachable by every local process and, in a browser on the same machine, by cross-origin pages and DNS-rebinding attacks. Version 0.1.4 therefore applies the following request-authority policy before routing, to reads as well as dispatch and cancel:

1. **Loopback `Host` authority.** Every request MUST carry a `Host` header whose value is a loopback authority for the port this listener is bound to: `127.0.0.1:<port>`, `localhost:<port>`, `[::1]:<port>` or another loopback IP literal with the same port. The port MUST be present and MUST equal the listener port. A missing or malformed `Host` is 400 `DIST-ERR-SCHEMA`; a syntactically valid `Host` that is not this loopback endpoint (for example `evil.example` or `127.0.0.1:<other-port>`) is 403 `DIST-ERR-AUTHORITY`.
2. **Cross-origin refusal.** A request MAY omit `Origin`. If `Origin` is present it MUST be exactly the loopback origin `http://<loopback>:<port>` of this listener. Every other value, including `null`, an `https://` origin and a cross-origin page origin, is 403 `DIST-ERR-AUTHORITY`. Same-loopback-origin requests are accepted for local tooling.
3. **JSON media type on body-bearing endpoints.** `POST /v1/dispatch` and `POST /v1/cancel` bodies MUST declare `Content-Type: application/json` (case-insensitive media type, optional parameters such as `charset=utf-8`). A missing or different media type, including the CORS-simple `text/plain`, is 400 `DIST-ERR-SCHEMA` and the body is not parsed. The media-type check runs before JSON parsing; Host and Origin are checked before the route, so a cross-origin dispatch is refused with `DIST-ERR-AUTHORITY` even when its capability is absent. The shutdown request has no body and requires no media type; Host and Origin still apply.

This policy is a browser and DNS-rebinding boundary, not an authentication mechanism against other local processes. A local process can set any `Host`, `Origin` and `Content-Type` it likes. Authority over dispatch and cancel still comes from the caller allowlist and the capability value; operators that do not trust every local user or process MUST configure tokens and treat loopback without capability tokens as a development-only mode. The conformance suite verifies hostile `Host` and `Origin` values on reads and dispatch, missing `Host`, wrong port, `localhost` acceptance, same-origin acceptance and non-JSON dispatch/cancel bodies.

### 3.3 Endpoints

| Method and path | Auth | Request body | Success | Error statuses | Records |
|---|---|---|---|---|---|
| `GET /v1/health` | none | none | 200 | 405 | `dist_node_health` |
| `GET /v1/exports` | none | none | 200 | 405 | `dist_export_list` |
| `POST /v1/dispatch` | capability in body | `dist_dispatch_request` | 200 | 400, 401, 403, 404, 408, 409, 413, 422 | `dist_dispatch_response` |
| `POST /v1/cancel` | capability in body | `dist_cancel_request` | 200 | 400, 401, 403, 404, 408, 409, 413 | `dist_cancel_response` |
| `POST /v1/shutdown` | admin bearer header | ignored | 200 | 401, 403, 405 | `dist_shutdown_response` |

A known path with an unlisted method returns 405 `DIST-ERR-METHOD`; an unknown path returns 404 `DIST-ERR-NOT-FOUND`. Every non-2xx response body is the canonical `themis.dist_error.v1` record `{schema_version, record_kind, code, message}`.

### 3.4 Dispatch request (`themis.dist_dispatch_request.v1`)

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"dist_dispatch_request"`. |
| `request_id` | string | `^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$`; identifies the in-flight request for duplicate and cancel checks. |
| `caller` | string | `^[a-z][a-z0-9_-]{0,31}$`. |
| `capability` | string | Opaque capability token; the empty string means no capability was presented and yields `DIST-ERR-UNAUTHORIZED`. The member is required; omitting it is `DIST-ERR-SCHEMA`. |
| `export` | string | Export name matching `^[a-z][a-z0-9_.-]{0,63}$`. |
| `args` | array | Zero or more JSON values; more than 32 entries is `DIST-ERR-ARGS`. |
| `timeout_ms` | integer | Requested invocation timeout in milliseconds, `1` to `3600000`. Zero, negative or non-integer is `DIST-ERR-SCHEMA`. |

### 3.5 Dispatch response (`themis.dist_dispatch_response.v1`)

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"`. |
| `record_kind` | string | `"dist_dispatch_response"`. |
| `request_id` | string | Echo of the request. |
| `node_id` | string | Node that executed the export. |
| `export` | string | Echo of the requested export. |
| `caller` | string | Echo of the caller. |
| `status` | string | `"ok"`. |
| `result` | any JSON value | Expression result or integer exit status of an executable export. |
| `timeout_ms` | integer | The effective invocation timeout used by the node: the minimum of the requested `timeout_ms` and the node `--max-timeout-ms`. |

The response contains no elapsed time, clock time, random value, token or host path. Two identical requests against the same node state and executable behaviour produce byte-identical responses. The client validates the exact closed member set of the specific record kind (never a union of members of several kinds), schema and kind, identifier forms, echo of `request_id`, `export` and `caller`, `status: "ok"`, presence of `result` and an effective `timeout_ms` in `1..=requested`. It validates health, export-list (including each export entry's closed shape, parameter types, policy vocabulary, generation form and name order), cancel, shutdown and error records against their own closed shapes.

### 3.6 Cancel request and response records

`themis.dist_cancel_request.v1`: `{schema_version, record_kind, request_id, caller, capability}` with the identifiers validated as in section 3.4. `themis.dist_cancel_response.v1`: `{schema_version, record_kind, request_id, node_id, status: "cancelled"}`.

### 3.7 Health, export list, shutdown and error records

- `themis.dist_node_health.v1`: `{schema_version, record_kind, status: "ok", node_id, protocol: "themis-dist/1.0"}`.
- `themis.dist_export_list.v1`: `{schema_version, record_kind, node_id, exports}`; each export is `{name, module_id, generation, kind, params, policy}`, sorted ascending by name, with rights in canonical order. Executable paths and capability tokens are not members.
- `themis.dist_shutdown_response.v1`: `{schema_version, record_kind, node_id, status: "draining", drain_timeout_ms}`.
- `themis.dist_error.v1`: `{schema_version, record_kind, code, message}`; `code` is a closed `DIST-ERR-*` code of section 8.

### 3.8 Shutdown and drain

An authorized shutdown sets the stop flag, answers 200 and stops accepting new connections. The node waits for in-flight connection threads up to `--drain-timeout-ms` (default 5000 ms). A dispatch in flight at shutdown completes within that budget and its caller receives the normal response.

If connection threads are still running when the drain deadline expires, the node sets the cancellation flag of every remaining in-flight dispatch and waits up to 500 ms of grace (`SHUTDOWN_GRACE_MS`) for those dispatches to observe cancellation, kill and reap any executable child and answer. A cancelled expression or executable dispatch returns 409 `DIST-ERR-CANCELLED`. The node then returns with exit status 0; threads still running after the grace period are detached and the process exits (Rust std offers no safe thread kill and this artifact does not use `unsafe`). The suite verifies that an in-flight dispatch within the drain completes normally, that at drain expiry an in-flight executable dispatch returns `DIST-ERR-CANCELLED`, that its child process is killed and reaped (no surviving pid), that the node exits 0 quickly rather than waiting for a 5 s child, and that later requests fail with `DIST-ERR-CONNECTION`.

## 4. Expression exports and the deterministic evaluator

Version 0.1.4 defines a closed expression language for `kind: "expr"`. A value is one of the JSON value kinds of `themis-tir`: null, boolean, integer (signed 64-bit), string, array or object. There are no floating-point values, random values, wall-clock reads, environment reads, file accesses or network operations. The node reads the ambient runtime resource contract at startup (section 1.5); expressions themselves cannot read it.

An expression is a closed JSON object with exactly one of:

- `{"const": <JSON value>}`: a constant value;
- `{"var": "<parameter name>"}`: a parameter bound at dispatch; an undeclared name is `DIST-ERR-CONFIG` at load;
- `{"op": "<operator>", "args": [<expression>, ...]}`: one operator of the table below, with an arity checked at load.

| Operator | Arity | Semantics and failure |
|---|---|---|
| `add`, `sub`, `mul`, `div`, `mod` | 2 | Integer operands; checked arithmetic. Division or modulo by zero and overflow are `DIST-ERR-REMOTE` with a deterministic message. |
| `neg` | 1 | Integer negation; overflow is `DIST-ERR-REMOTE`. |
| `concat` | 2 | Two texts concatenated, or two arrays concatenated; a mixed or other pair is `DIST-ERR-REMOTE`. |
| `len` | 1 | Text byte length or array length as an integer; other value is `DIST-ERR-REMOTE`. |
| `eq` | 2 | Structural equality of two values as a boolean. |
| `lt` | 2 | Less-than on two integers or two texts; other pair is `DIST-ERR-REMOTE`. |
| `and`, `or` | 2 | Boolean operands (evaluated eagerly); `not` (1) negates a boolean. |
| `if` | 3 | Boolean condition, then branch, else branch; only the selected branch is evaluated. |
| `do` | 1 to 32 | Evaluate arguments left to right; return the last value. |
| `sleep` | 1 | Non-negative integer milliseconds, at most 30000; observe cancellation and the invocation deadline while waiting; return null. |
| `get` | 2 | Object and text key, or array and integer index; missing key or out-of-range index is `DIST-ERR-REMOTE`. |
| `array` | 0 to 32 | Evaluate arguments and return an array value. |

Evaluation rules:

1. The expression tree nesting depth MUST be at most 64 with the root at depth 0 (65 nested expression objects are allowed); a deeper tree is `DIST-ERR-CONFIG` at load.
2. At dispatch the evaluator increments a step counter on each evaluated node. More than 100000 steps is `DIST-ERR-RESOURCE` with the deterministic step-budget message. This is a deterministic budget, not wall-clock based, and it remains in force independently of the CPU budget.
3. The node carries the validated ambient runtime resource contract of section 1.5 into every in-process expression evaluation. At the first evaluated step of an invocation and every 64 steps after that, the evaluator checks the effective process CPU budget (`THEMIS_RESOURCE_CPU_BUDGET_US`; absent or `auto` means no absolute cap) against process CPU time. An overrun is `DIST-ERR-RESOURCE` (HTTP 422) with the deterministic message `dispatch '<id>' exceeded the CPU budget of <N> us at an evaluation checkpoint`, where `<N>` is the effective configured budget in microseconds. As on any other dispatch failure, the active-request entry is removed and the node continues serving: the overrun does not exit the node and produces no fail-fast status. When `THEMIS_RESOURCE_CPU_RATE_PERCENT` is explicitly configured below 100, the same checkpoints cooperatively throttle the evaluator to the configured CPU rate; throttling is a bounded sleep at a checkpoint, not a preemptive cap. If no CPU budget is configured and no rate is explicitly configured, the checkpoint does no CPU read. The overrun message contains the configured budget only, never a measured CPU time.
4. Before each step and during each `sleep` poll the evaluator checks the cancellation flag and then the monotonic invocation deadline. A set flag produces `DIST-ERR-CANCELLED`; an elapsed deadline produces `DIST-ERR-TIMEOUT`. Cancellation is observed before the deadline when both hold.
5. A type or operation failure produces `DIST-ERR-REMOTE` with the message `export '<name>' failed: <detail>`; the detail is a pure function of the operator and value kinds, for example `op 'div': division by zero` or `op 'add': argument 1 must be int, found text`.
6. No expression can read a clock, a random source, the environment, the filesystem or the network. The only observable effects are the returned value, the use of the invocation time budget, the observation of cancellation and a runtime resource-contract overrun or throttle applied by the node at a checkpoint.
7. The evaluator is not the Themis language. It has no types beyond the closed value kinds, no functions, no references, no capabilities and no host bindings. It exists to make the dispatch, authority, timeout and cancellation paths exercisable and deterministic without a compiler.

## 5. Timeouts and cancellation

### 5.1 Invocation timeout

Each dispatch request declares `timeout_ms` in `1..=3600000`. The effective invocation timeout is `effective = min(timeout_ms, --max-timeout-ms)`; the node default maximum is 30000 ms and the CLI accepts `--max-timeout-ms N` in `1..=3600000` (a larger value is a usage error). The node records the deadline as a monotonic instant when it starts the export, reports the effective value in the response `timeout_ms` member and uses it in the timeout error message. The CLI also bounds `--timeout-ms`, `--client-timeout-ms`, `--request-timeout-ms` and `--response-timeout-ms` to `1..=3600000` and `--drain-timeout-ms` to `0..=i64::MAX`; over-limit flags are `DIST-ERR-USAGE` and exit 2, and the shutdown record never wraps to a negative integer.

- An expression checks the deadline at every evaluated node and inside `sleep` every 10 ms at most.
- An executable export checks the deadline while polling the child process with an adaptive interval: 1 ms for the first four checks after spawn, then at most 5 ms (the steady bound). Every sleep is clamped to the remaining deadline. On expiry the runtime kills and reaps the child and returns `DIST-ERR-TIMEOUT`.
- A dispatch that exceeds its effective timeout returns 408 `DIST-ERR-TIMEOUT` with the message `dispatch '<request_id>' exceeded its <effective> ms invocation timeout`.

The timeout is deterministic in condition: a handler that needs longer than the effective timeout is stopped at the deadline. The exact wall-clock instant of the response depends on scheduling and is not part of the response record.

### 5.2 Cooperative cancellation

The node keeps a map of in-flight requests keyed by `request_id`. Each entry holds the caller, the capability token and a shared cancellation flag. `POST /v1/cancel` with a matching caller and capability sets the flag and returns 200. The dispatch then observes the flag at its next checkpoint:

- for an expression: the next evaluated node or the next `sleep` poll, at most about 10 ms;
- for an executable export: the next child poll, at most about 5 ms; the child is killed and reaped before the error is returned.

The dispatch answers 409 `DIST-ERR-CANCELLED` with the message `dispatch '<request_id>' was cancelled at a cancellation checkpoint`. Cancellation is cooperative and delivered only at these declared checkpoints. A dispatch that has already completed or timed out has removed its entry; a later cancel is 404 `DIST-ERR-UNKNOWN-REQUEST`.

The `call` and `cluster` CLI commands accept `--cancel-after-ms N`. After N milliseconds a helper thread sends a cancel request with the same caller and capability until the node accepts it or the dispatch completes. The helper retries `DIST-ERR-UNKNOWN-REQUEST` (the dispatch may not have registered yet) and retryable connection or client-timeout transport failures every 20 ms. Each helper cancel request uses a client timeout of at most 500 ms. When the dispatch completes (success, timeout, cancellation or any other outcome) the CLI sets the done flag and returns without joining the helper; the helper is detached and exits after its in-flight cancel request or retry sleep. The helper may therefore send one late cancel for a request that has already completed, which the node answers with `DIST-ERR-UNKNOWN-REQUEST` and which has no effect. This makes timer-helper latency on the call path independent of the helper's own request budget. This is a client convenience over the same cancel endpoint; it does not change the server semantics. The conformance suite verifies `--cancel-after-ms` on both `call` and `cluster`, that a long cancel delay does not delay a fast successful call, and a Rust black-box test verifies prompt return while the helper is blocked in a slow cancel request.

### 5.3 Client transport timeout

`--client-timeout-ms N` (default 10000) starts a wall-clock deadline before the connect and bounds the client connect and response read, independently of the invocation timeout sent to the node. The connect uses the remaining budget, each request write phase (head and body) sets its blocking socket timeout from the remaining budget, and the response read is bounded by the absolute deadline. A blocking write phase can still overshoot the absolute deadline by up to one write timeout when the peer stops reading a large body. Expiry is `DIST-ERR-CLIENT-TIMEOUT`, including while reading a response. A refused or failed connection is `DIST-ERR-CONNECTION`; a malformed status line, header set or non-JSON 2xx body is `DIST-ERR-PROTOCOL`. A node that is slow to answer the TCP connect is `DIST-ERR-CLIENT-TIMEOUT`.

### 5.4 Request identifiers and duplicates

A dispatch request registers its identifier before the export starts. A second dispatch with the same identifier while the first is in flight is 409 `DIST-ERR-DUPLICATE-REQUEST` (checked after authority, capability, export and argument checks so unauthorized callers cannot probe the map). The identifier is removed when the first dispatch completes, times out or is cancelled; it is reusable afterwards. Request identifiers are not persisted and are not global across nodes.

### 5.5 Ordering of outcome checks for an executable child

At each poll of a child process the runtime observes, in order: the cancellation flag, the child exit status, the invocation deadline. A child that has already terminated reports its exit status even if the deadline elapsed by the same poll; a still-running child is killed on cancellation first and at the deadline otherwise.

## 6. Process-isolated executable bridge

A `kind: "exec"` export runs a host executable in a child process. The runtime spawns the executable directly with `std::process::Command::new(path)`; no shell is invoked. The child is a separate failure domain: a crash, signal or exit does not terminate or corrupt the node. The node never loads native code into its own address space: there is no FFI or `dlopen`, and the crate forbids unsafe code.

Rules:

1. **Entry point and result.** The executable follows the `themis-runtime` executable bridge convention of THEMIS-REVEVO-001 section 1.1: a Themis executable produced by `themis-build` executable mode carries the nullary `themis_main () -> i64` entry point. The runtime maps the process exit status to the integer result: exit status `c` (the OS range 0 to 255 on Unix) becomes the JSON integer `c`. A process terminated by a signal has no exit status and is 422 `DIST-ERR-EXEC` with the message `exec export '<name>' failed: terminated without an exit status`.
2. **No arguments.** The export takes no parameters and the runtime passes no arguments. The child inherits the node process environment and working directory; version 0.1.4 has no environment or working-directory override and passes no standard input.
3. **Standard streams.** Standard input, output and error are redirected to the null device. The runtime does not capture or return program output; only the exit status is the result. A Themis executable communicates its result through `themis_main` return value and the process exit status.
4. **Spawn failure and path resolution.** The executable path is validated at configuration load (section 1.2) and retained exactly as configured: it is not canonicalized and no metadata or resolved symlink target is cached for dispatch. Every spawn resolves the current path through the OS, so removing the file, changing its execute permission or repointing a symlink after load is observed at spawn. If the executable cannot be spawned (for example it was removed after configuration load), the dispatch returns 422 `DIST-ERR-EXEC` with the message `exec export '<name>' failed: spawn failed: <reason>`, where `<reason>` is one of `executable not found`, `permission denied`, `interrupted` or `I/O error`. Restoring or repointing a valid executable is observed by the next dispatch without restarting the node.
5. **Timeout and cancellation.** The runtime polls the child with an adaptive interval: 1 ms for the first four checks after spawn, then at most 5 ms (the steady bound); every sleep is clamped to the remaining deadline. On the invocation deadline, a cancellation request, or the drain-expiry cancellation of section 3.8 it kills and reaps the child before answering `DIST-ERR-TIMEOUT` or `DIST-ERR-CANCELLED`. Cancellation and deadline expiry are observed at the next poll, at most about 5 ms after the event. The kill targets the direct child; grandchildren it may have spawned are not signalled (recorded limitation). A node that shuts down while an executable export is in flight cancels the dispatch at the drain deadline and waits the shutdown grace period for the child to be killed and reaped.
6. **Capability policy.** An exec export requires the `process_control` root-grant class with `audit: true` in its policy, and the caller must present a matching audited root grant. The attenuable classes cannot authorize an exec export, and a derived grant of `process_control` is rejected at configuration load.
7. **Trust.** The node operator configures the executable path. The runtime does not verify that the binary came from the Themis toolchain, does not parse its metadata and does not itself impose a memory or CPU quota on the child beyond the invocation timeout and the process isolation. The child inherits the node environment, including any ambient `THEMIS_RESOURCE_*` contract; the child's own runtime or wrapper may enforce it, and the node does not charge the child's memory or CPU to the node's own contract.
8. **Evidence.** The conformance suite builds a Themis program with `themis-build` (`themis_main` returns 42), dispatches it with the audited `process_control` capability and asserts the result 42. It also exercises deadline kill, cancel kill, signal termination and spawn failure with host probe scripts. The suite reports the bridge fixture and marks the bridge cases SKIP when `themis-build` is unavailable; the recorded run has zero skips.

## 7. Multi-node routing

The `themis-dist cluster` client command takes two or more `--node URL` options and selects one node deterministically:

```text
index = u64_be(SHA-256(request_id)[0..8]) mod number_of_nodes
```

where `number_of_nodes` is the number of `--node` options in the order given. The client sends the dispatch request to the selected node; the response carries the executing `node_id`. The same `request_id` and node list select the same node and produce the same response for the same node state and export behaviour. Routing is a deterministic client-side mapping, not a cluster membership protocol: there is no health check, no failover, no retry on another node, no load feedback, no discovery and no consistency guarantee between nodes. Nodes are independent processes with their own configuration and may expose different exports or results for the same export name.

## 8. Error codes, warnings and exit codes

| Code | HTTP status | Condition |
|---|---|---|
| `DIST-ERR-USAGE` | none | CLI usage error: unknown command, unknown or malformed flag, missing required flag, invalid caller/export/request-id/capability/token form, non-array or malformed `--args`, non-loopback or non-http URL, malformed bind address, zero timeout, timeout above 3600000 ms, drain above `i64::MAX`, or `--max-connections` outside 1 to 4096; also an invalid ambient `THEMIS_RESOURCE_*` runtime resource contract at node startup, whose message names the `RES-E-*` configuration code (section 1.5). Exit code 2. |
| `DIST-ERR-SCHEMA` | 400 | Malformed or over-deep JSON (nesting depth above 256), non-closed or wrong record, unsupported `schema_version`, invalid field form or bound, missing or malformed `Host`, missing or non-JSON `Content-Type` on a dispatch or cancel body, request body errors, malformed or over-long HTTP request/header, or non-JSON success response. |
| `DIST-ERR-ARGS` | 400 | Argument count above 32 at record level, argument length not equal to the export parameter count, or an argument value not of the declared parameter type. |
| `DIST-ERR-NOT-FOUND` | 404 | Unknown endpoint. |
| `DIST-ERR-METHOD` | 405 | A known path used with an unlisted method. |
| `DIST-ERR-EXPORT-NOT-FOUND` | 404 | The requested export is not registered at the node. |
| `DIST-ERR-UNAUTHORIZED` | 401 | A dispatch presents an empty capability string, or a shutdown lacks the admin bearer header. |
| `DIST-ERR-AUTHORITY` | 403 | A `Host` value that is not this loopback node; a non-loopback or cross-origin `Origin`; caller not in `allowed_callers`; capability token bound to a different caller; cancel capability/caller differs from the in-flight dispatch; shutdown without configured admin authority or with a wrong admin token. |
| `DIST-ERR-CAPABILITY-DENIED` | 403 | Capability token not recognized; grant class differs from the policy class; grant lacks one or more policy rights. The message never echoes the token and the handler does not run. |
| `DIST-ERR-CAPABILITY-POLICY` | config only | Invalid capability policy or grant table at `check-config` or `serve` startup (section 1.4). Exit code 1. |
| `DIST-ERR-CONFIG` | config only | Invalid node configuration at `check-config` or `serve` startup (section 1.4). Exit code 1. |
| `DIST-ERR-BIND` | startup only | Non-loopback bind address or listener bind failure. Exit code 1. |
| `DIST-ERR-DUPLICATE-REQUEST` | 409 | A dispatch with the same `request_id` is already in flight at the node. |
| `DIST-ERR-UNKNOWN-REQUEST` | 404 | A cancel names a request identifier with no in-flight dispatch. |
| `DIST-ERR-TIMEOUT` | 408 | A dispatch exceeded its effective invocation timeout. |
| `DIST-ERR-REQUEST-TIMEOUT` | 408 | A request head and body were not complete within the one wall-clock `--request-timeout-ms` deadline (it is not reset by a mid-request write). |
| `DIST-ERR-CLIENT-TIMEOUT` | local | The client transport deadline expired (connect, write or response read). |
| `DIST-ERR-CANCELLED` | 409 | A dispatch observed a cancelled flag at a checkpoint, including the drain-expiry cancellation of section 3.8; an executable child was killed and reaped. |
| `DIST-ERR-BODY-LIMIT` | 413 | A request body is above `--max-body-bytes`. |
| `DIST-ERR-REMOTE` | 422 | Expression evaluation failed (type mismatch, missing key or index, division by zero, overflow, unsupported sleep duration). |
| `DIST-ERR-RESOURCE` | 422 | Expression evaluation exceeded the step budget of 100000 steps (message `dispatch '<id>' exceeded the evaluation step budget of 100000 steps`), or exceeded the effective process CPU budget at an evaluation checkpoint (message `dispatch '<id>' exceeded the CPU budget of <N> us at an evaluation checkpoint`, section 4 rule 3). |
| `DIST-ERR-EXEC` | 422 | Executable export failure: spawn failure, wait failure or termination without an exit status. |
| `DIST-ERR-CONNECTION` | local | The client could not connect to or read from the node. |
| `DIST-ERR-PROTOCOL` | local | A malformed status line, header set or non-JSON success body from the node. |
| `DIST-ERR-OVERLOADED` | 503 | The concurrent-connection limit (`--max-connections`) is reached, or a handler thread cannot be started. The response carries `Retry-After: 1`; no handler runs and the request is not parsed. |
| `DIST-ERR-INTERNAL` | 500 | Node internal failure, for example an accept loop or lock failure. |

Rules:

1. Error responses are canonical `themis.dist_error.v1` records. A code and message are deterministic for a given request and node state; messages contain no wall-clock time, random value, process identifier or capability token. The node never includes a host path or executable path in an error message; it includes the export name, caller, request identifier or effective timeout where the message format shows them. Local client errors may include the loopback address in a connection message.
2. An unknown code received from a node is surfaced unchanged with its HTTP status; the client does not invent a code for it.
3. CLI success prints one canonical JSON line on standard output and nothing on standard error. Errors print `error[CODE]: message` on standard error and nothing on standard output. Exit codes are 0 success, 2 usage (`DIST-ERR-USAGE`) and 1 for every other error. Server diagnostics for failed response writes are emitted on standard error with the fixed prefix `themis-dist: response write failed: `; they are not part of the JSON record stream.
4. Node configuration-file and capability-policy errors and bind failures exit 1 before a listener is announced. An invalid ambient `THEMIS_RESOURCE_*` contract is the distinct startup `DIST-ERR-USAGE` error and exits 2 before a listener is announced (section 1.5).

## 9. Conformance and tests

The conformance suite [`tests/distributed/run_distributed_suite.py`](../../tests/distributed/run_distributed_suite.py) builds the released `themis-dist` binary, starts two real node processes on ephemeral loopback ports (node-a and node-b) and drives the CLI and raw HTTP/1.1 over real sockets. It builds a real Themis executable with `themis-build` for the bridge cases. Recording: [`tests/distributed/RESULTS.md`](../../tests/distributed/RESULTS.md) and [`tests/distributed/RESULTS.json`](../../tests/distributed/RESULTS.json). Requirement mapping: [`tests/distributed/FEATURE-MAP.md`](../../tests/distributed/FEATURE-MAP.md).

| Test ID | Checks |
|---|---|
| `DIST-HEALTH-01` | Health and export-list records, canonical bodies, sorted exports with kind tags, no token or executable-path disclosure. |
| `DIST-CONFIG-01` | `check-config` accepts valid node files; 22 invalid configurations are rejected with `DIST-ERR-CONFIG` or `DIST-ERR-CAPABILITY-POLICY` (unknown class or right, root audit marker, derived root grant, rights widening, caller binding, parent cycle, duplicate token or export, unknown member, exec policy and path rules and others); a 30000-deep config is `DIST-ERR-CONFIG`; a 5 MiB sparse config is rejected by the length bound before announcement. |
| `DIST-HTTP-01` | Unknown path 404, wrong method 405, malformed and non-closed dispatch bodies 400, body limit 413, request-read timeout 408, loopback-only bind, non-loopback URL usage error, CLI usage errors, strict `Content-Length`/header parsing, oversized head, signed/duplicate/space-before-colon `Content-Length`, and duration-flag bounds including an `i64::MAX` drain echo. |
| `DIST-TRANSPORT-01` | A delayed full dispatch, a segmented head, a segmented body, `Expect: 100-continue` with an interim `100 Continue`, a streamed larger dispatch body and a trickled head that does not extend the 400 ms total request-read deadline. |
| `DIST-ORIGIN-01` | Hostile `Host` and `Origin` on health, exports and dispatch are 403 `DIST-ERR-AUTHORITY`; missing `Host` is `DIST-ERR-SCHEMA`; `localhost` Host and same-port loopback `Origin` are accepted; dispatch/cancel bodies require `application/json` (charset accepted) and `text/plain` or missing `Content-Type` is 400 `DIST-ERR-SCHEMA`. |
| `DIST-DEEPJSON-01` | A 30000-deep dispatch/cancel body is 400 `DIST-ERR-SCHEMA` (nesting depth), deterministic and the node survives; depth 257 is rejected; a deeply nested config is `DIST-ERR-CONFIG`. |
| `DIST-DISPATCH-01` | `math.add`, `text.greet`, value-typed argument binding, deterministic identical responses, raw HTTP and CLI agreement, unknown export 404, arity and type errors with deterministic messages, division-by-zero remote failure. |
| `DIST-CAP-01` | Missing capability 401, unknown token 403 without echo, wrong rights and wrong class 403 with missing right or class in the message, matching network grant accepted, generic capability refused on an exec export. |
| `DIST-AUTH-01` | Unlisted caller 403, caller/token binding mismatch 403, allowed second caller accepted, cancel caller/capability mismatch 403, admin shutdown authority. |
| `DIST-TIMEOUT-01` | Invocation timeout at 120 ms for an expression, effective timeout clamped to the node maximum, client transport timeout, server request-read timeout. |
| `DIST-CANCEL-01` | CLI `--cancel-after-ms` on an expression and on `cluster`; a long cancel delay does not slow a successful call; raw out-of-band cancel for expression and executable; wrong capability and cross-caller cancel refused; dispatch returns `DIST-ERR-CANCELLED`; re-cancel returns `DIST-ERR-UNKNOWN-REQUEST`; duplicate in-flight id 409 and id reuse after completion; Rust `tests/cancel_helper.rs` verifies a successful call returns promptly while the helper is blocked in a slow cancel request. |
| `DIST-OVERLOAD-01` | Concurrent-connection cap and overload: with `--max-connections 2` and two slow dispatches in flight, a third request receives 503 `DIST-ERR-OVERLOADED`, `Retry-After: 1` and a canonical error record deterministically while both in-flight dispatches still complete; 16 concurrent over-limit clients are all rejected while only the two handler slots are admitted; the node recovers when slots are released; `--max-connections` 0, 4097 and non-integer values are usage errors and a limit of 1 serves health and shuts down; Rust tests cover the limiter permit accounting and the 503 overload response. |
| `DIST-RESOURCE-01` | Runtime resource contract: Rust `tests/resource_contract.rs` verifies that an invalid ambient `THEMIS_RESOURCE_*` value (`THEMIS_RESOURCE_CPU_BUDGET_US=0`) makes `serve` exit 2 with `DIST-ERR-USAGE` and the `RES-E-CPU-BUDGET-FORMAT` code in the message, and that with a 1 us CPU budget an in-process dispatch returns 422 `DIST-ERR-RESOURCE` with the deterministic CPU-budget message (never the step-budget message); health and a second dispatch then succeed and shutdown works. Unit tests cover contract validation and error mapping, deterministic CPU-budget message text and the evaluator checkpoint mapping; the 100000-step budget remains `DIST-ERR-RESOURCE` with its own message. |
| `DIST-RESPONSE-01` | Separate response-write deadline and failure observation: Rust tests cover successful writes, write timeout against a non-reading peer, I/O error on a closed peer and the deterministic `response write failed: ...` diagnostic; the black-box `tests/write_timeout.rs` test dispatches a multi-megabyte echo result without reading, observes the timeout diagnostic on standard error and then verifies that health and shutdown still succeed. |
| `DIST-EXEC-01` | Real `themis-build` executable (`themis_main` returns 42) dispatched with an audited `process_control` capability; absent and generic capabilities denied; deadline kill, cancel kill, signal termination `DIST-ERR-EXEC`, spawn failure `DIST-ERR-EXEC`. |
| `DIST-CLUSTER-01` | Eight request identifiers route to both nodes by `SHA-256(request_id)` first-eight-bytes mod two in node option order, with node-specific results and deterministic repeated responses. |
| `DIST-SHUTDOWN-01` | Admin shutdown drains an in-flight dispatch to completion, exits 0 and later requests fail `DIST-ERR-CONNECTION`; raw missing/wrong bearer and wrong admin token behaviour; second node shutdown; at drain expiry an in-flight executable dispatch returns `DIST-ERR-CANCELLED` and its child pid is killed and reaped before the node exits. |

Rust crate tests in [`compiler/crates/dist`](../../compiler/crates/dist) cover configuration and capability-grant validation (widening, audit, derivation, cycles, closed vocabulary, duplicates), ambient runtime resource-contract validation and error mapping (invalid ambient values -> `DIST-ERR-USAGE`, deterministic CPU-budget message), expression parsing and evaluation (checked arithmetic, lazy conditional, indexing, depth, step budget, CPU-budget checkpoint, deadline and cancellation), executable bridge exit/timeout/cancel/spawn failure, strict HTTP header parsing, response-write success/timeout/I/O-error behaviour and its deterministic diagnostics, connection-limiter permit accounting and overload diagnostics, the 503 `Retry-After: 1` overload response, CLI `--max-connections` bounds, loopback URL and authority/origin parsing, fixed-length digest token comparison, per-record closed response validation (including rejection of members of other record kinds and malformed export entries), cluster routing determinism, an in-process loopback integration test that covers dispatch, all authority and capability denials, types, remote failure, timeout, cancellation, duplicate identifiers, the executable bridge and graceful drain, a black-box response-write timeout/log test, a black-box prompt-return test for `call --cancel-after-ms` while the helper is blocked in a slow cancel request, and the Unix `tests/resource_contract.rs` binary tests (invalid ambient startup exit 2; CPU-budget overrun mapping with the node staying alive, health and a second dispatch succeeding and clean shutdown). The Python conformance suite remains 49 cases; the resource-contract evidence is in the Rust crate tests.

## 10. Limitations and out of scope

- **Compiled Themis modules are not executed.** Version 0.1.4 executes the deterministic expression language of section 4 and process-isolated host executables of section 6. It does not load canonical TIR, bytecode containers, `themis-vm` modules, `themis-runtime` reloadable units or standard-library modules. The expression language is a fixture and wiring layer, not a Themis execution tier. A node does not host a Themis VM.
- **The executable bridge is a declared subprocess adapter.** It spawns a direct child with no shell and maps exit status to an integer. It does not pass arguments, override the environment or working directory, capture output, verify Themis provenance of the binary, itself set memory or CPU limits, or signal a process group beyond the direct child. The child inherits the node environment, including any ambient `THEMIS_RESOURCE_*` contract; any enforcement on the child is the child runtime's or wrapper's own contract, and the node does not charge the child's memory or CPU to its own budget.
- **Runtime resource contract is a partial slice.** At startup the node validates the ambient `THEMIS_RESOURCE_*` contract (invalid values are `DIST-ERR-USAGE`, exit 2; node configuration-file errors remain `DIST-ERR-CONFIG`, exit 1) and in-process expression evaluation enforces the effective process CPU budget and explicit-rate cooperative checkpoint throttling of section 4 rule 3; an overrun is `DIST-ERR-RESOURCE` (422) with the deterministic CPU-budget message, the active request is removed and the node stays alive. The 100000-step `DIST-ERR-RESOURCE` budget remains independently in force. Memory quota and accounting, jobs, maximum tasks and maximum threads are validated as part of the contract but are not enforced by the node on itself or the evaluator; value and heap allocations are uncharged; there is no per-invocation override in the dispatch envelope and no resource member in the dispatch response record; rate throttling is cooperative at checkpoints only; and in-process CPU-budget overruns map to `DIST-ERR-RESOURCE` rather than the fail-fast exit 70/71 statuses.
- **No distributed coordination.** There is no scheduler, placement service, discovery, replication, shared state, message queue, retry, failover, circuit breaker, consensus or multi-hop dispatch. Cluster routing is a deterministic hash of `request_id` over the node order supplied on the command line.
- **No persistence.** Node state is the in-memory active-request map and the loaded configuration; a restart loses nothing else because nothing else is stored. Node identifiers do not need to be unique in the protocol, but operators are expected to give distinct nodes distinct identifiers for readable responses.
- **No TLS and no non-loopback networking.** Nodes bind and clients dial loopback only. Capability tokens travel in plaintext JSON on loopback; there is no peer authentication of the transport. The Host/Origin policy of section 3.2 mitigates browser cross-origin and DNS-rebinding access; it is not authentication against other local processes and does not replace caller authority and capability values.
- **Static capability rights are not analysed.** The static compile-time obligations of DR-LDS-O13 (absent capability, rights widening, scope escape) are not implemented by this host tool. The runtime dispatch gate and the configuration-time grant checks of section 2 are implemented; no claim is made about a Themis program's static capability safety.
- **No token lifecycle.** Tokens are configured literals; there is no issuance, rotation, expiry, revocation or audit log. The admin token is a shared bearer secret. Tokens are not scoped to an export; a grant authorizes any export whose policy it satisfies. A capability of the matching class may be presented for any export of that class at the node.
- **No state or lifetime across requests.** Evaluations have no memory; every dispatch starts from the bound arguments and an empty expression environment, while the node-level ambient resource contract is read once at startup (section 1.5). The only per-request state is the active-request map for duplicate and cancel checks.
- **Detached cancel helper.** The client-side `--cancel-after-ms` helper is detached when the dispatch completes; it exits after its in-flight bounded cancel request or retry sleep, and may send one late cancel for an already completed request, which the node answers `DIST-ERR-UNKNOWN-REQUEST` with no effect. No cancel is retried on another node, and a handler that does not reach a declared cancellation checkpoint is not interrupted.
- **No streaming.** Request and response bodies are buffered and bounded; a request body may arrive in several writes and an `Expect: 100-continue` handshake is supported, but there is no chunked transfer or server-sent stream, WebSocket, bidirectional streaming, keep-alive pooling, `HEAD`, `Range`, query parameters or redirect support. A deeply nested JSON document is a deterministic parse error at depth above 256 (owned by `themis-tir`), never a stack overflow.
- **Thread per connection, bounded by `--max-connections`.** Connections are served by one thread each; at most `--max-connections` handler threads exist (default 128, maximum 4096) plus the single accept loop. A connection accepted above the cap is rejected on the accept path with 503 `DIST-ERR-OVERLOADED` and `Retry-After: 1`; no accepted-socket queue and no extra handler thread exists, and further connections wait in the OS listen backlog while the accept loop writes rejections. The admin shutdown request uses a handler slot like any other request, so under complete saturation it may receive 503 until a slot frees; at the drain deadline shutdown cancels remaining in-flight dispatches, waits up to 500 ms of grace for executable children to be killed and reaped, then detaches any thread still running. A response is written under its own `--response-timeout-ms` budget (default 5000 ms); a client that does not read may lose the response once that budget expires and the node reports the failed write on standard error; no response is retried. Slow over-limit clients can hold the accept loop for at most the 250 ms overload write budget plus the bounded drain; normal over-limit clients are rejected promptly. A child process that ignores termination cannot be hard-killed beyond the direct-child kill; killed children are reaped before the response.
- **Single invocation per request.** There is no fan-out, scatter-gather, pipelining or batch dispatch. Each dispatch targets one node and one export.
- **Record validation is implemented in code, not published as JSON Schema.** The closed record shapes of section 3 are exercised by the Rust and Python suites; no schema file or standalone fixture directory is shipped with version 0.1.4. The node configuration is read with its length checked before allocation (4 MiB cap) and the client parses every response record against its own closed member set.
- **V1 and runtime-evolution contracts are unchanged.** This artifact implements a deferred post-V1 capability and does not alter THEMIS-ARCH-LANG-001 section 18, THEMIS-REVEVO-001, the `themis-runtime` crate, the build plan or the feature roadmap.

## 11. Versioning and revision history

### 11.1 Version fields

| Field | Value |
|---|---|
| Document ID | `THEMIS-DIST-001` |
| Artifact version | `0.1.4` |
| Record schema version | `1.0` |
| Record kinds | section 0 header list |
| Hash algorithms | `sha-256` for cluster routing (`SHA-256(request_id)` first eight bytes) |
| Canonical JSON profile | `jcs-rfc8785-1` |
| HTTP profile | Loopback HTTP/1.1, `Content-Length` only, `Connection: close` |
| Value model | JSON values of `themis-tir` (null, boolean, signed 64-bit integer, string, array, object) |
| Capability vocabulary consumed | THEMIS-GRAMMAR-001 v1.2 / DR-LDS-O13 |
| Executable bridge convention consumed | THEMIS-REVEVO-001 section 1.1 and section 9.3 item 8 |

### 11.2 Bump rules

- Adding, removing or changing a member of a record kind of this artifact, an endpoint, a status mapping, an error code row, an expression operator, a limit or a canonical encoding rule bumps the artifact version and the record schema version when the record shape changes.
- Changing the routing formula, the exit-status mapping or the capability policy evaluation requires a new version with a compatibility note.

### 11.3 Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.1.4 | 2 January 2027 | PATCH: exec-bridge adaptive poll wording and path-resolution clarification, with no record member, endpoint, error code, timeout or cancellation-bound change and the resource contract of 0.1.3 unchanged. Sections 5.1 and 6 (rule 5) replace the fixed "every 5 ms" poll with an adaptive interval: 1 ms for the first four checks after spawn, then at most 5 ms, with every sleep clamped to the remaining deadline; cancellation and deadline observation remain at most about 5 ms (section 5.2 unchanged). Section 6 states that the executable path is validated at configuration load and retained without canonicalization or metadata/symlink-target caching; each spawn re-resolves it through the OS, so removal, chmod or symlink repoint is observed as `DIST-ERR-EXEC` or the new target's result. The bridge remains a separate child process with no FFI, `dlopen` or in-process native loading. Design report, conformance notes and measurement helper reference the 0.1.4 wording; the Python suite remains 49 cases and the crate has 54 tests (44 unit and 10 integration, including 3 `exec_bridge` tests). | THEMIS-DIST-001 |
| 0.1.3 | 2 January 2027 | Runtime resource contract alignment, additive to record schema 1.0 with no new record member, endpoint or error-code row: document node startup validation of the ambient `THEMIS_RESOURCE_*` contract through the in-repository `themis-runner` dependency (invalid values are `DIST-ERR-USAGE`, exit 2, message names the `RES-E-*` code; node configuration-file errors remain `DIST-ERR-CONFIG`, exit 1); document the evaluator CPU-budget checkpoints at the first step and every 64 steps (overrun is `DIST-ERR-RESOURCE`, 422, with the deterministic CPU-budget message; the active request is removed and the node stays alive) and explicit-rate cooperative checkpoint throttling; keep the 100000-step `DIST-ERR-RESOURCE` budget; record that memory quota, task/thread limits and per-invocation overrides are not enforced and that exec children inherit the node environment. Sections 0.1, 1.5, 4, 6, 8, 9, 10 and the Rust resource-contract tests updated; the Python conformance suite remains 49 cases. | THEMIS-DIST-001 |
| 0.1.2 | 1 January 2027 | Connection admission and overload hardening, additive to record schema 1.0: add the `DIST-ERR-OVERLOADED` 503 row, the `--max-connections` node option (default 128, range 1 to 4096) with CLI and node validation, a bounded concurrent-handler limiter (one thread per admitted connection, none for rejected connections), deterministic accept-path 503 `Service Unavailable` responses with `Retry-After: 1` and a canonical `themis.dist_error.v1` body, bounded overload request drain (64 KiB / 25 ms) and an overload write budget (250 ms), and accept-path backpressure through the single accept loop and OS backlog. Sections 3, 8, 9, 10 and the conformance suite updated; `tests/distributed` grows from 46 to 49 cases and the crate gains connection-limiter/overload/CLI-bound unit tests. | THEMIS-DIST-001 |
| 0.1.1 | 1 January 2027 | Review-hardening revision of the same record schema 1.0 (no record member, endpoint or error code row added or removed). Section 1: config file length checked before allocation and JSON nesting depth capped at 256. Section 2: grant-table scan without early exit and fixed-length SHA-256 digest token comparison, with the constant-time claim narrowed accordingly. Section 3: accepted sockets switched to blocking mode with one wall-clock request-read deadline over head and body, so delayed, segmented and streamed requests and `Expect: 100-continue` are served and a trickle cannot extend the timeout; strict header parsing and exact 8192-byte head bound; JSON depth 256 with deterministic 400 `DIST-ERR-SCHEMA`; new section 3.2 loopback `Host` authority, cross-origin `Origin` refusal and `Content-Type: application/json` for dispatch/cancel bodies; client validates each response record against its own closed member set, validates export-list entries and the closed error record. Section 3.8: at drain expiry the node cancels remaining in-flight dispatches, waits up to 500 ms for executable children to be killed and reaped, and in-flight executable dispatches return `DIST-ERR-CANCELLED`. Section 5: `call` and `cluster` both accept `--cancel-after-ms` (the helper is detached when a dispatch completes; the call returns without joining it); timeout flags are bounded to 1 to 3600000 ms and drain to 0 to `i64::MAX`. Sections 8 to 10 and the conformance suite updated; `tests/distributed` grows from 35 to 46 cases. Further hardening in the same version: response writes use a separate `--response-timeout-ms` deadline and failures are reported on standard error instead of being discarded; the `--cancel-after-ms` CLI helper is not joined when a dispatch completes and may send at most one late cancel for a completed request. Covered by unit tests, a black-box response-write timeout/log test and a black-box prompt-return cancel-helper test. | THEMIS-DIST-001 |
| 0.1.0 | 1 January 2027 | Initial publication of THEMIS-DIST-001: loopback HTTP/1.1 node server and client; closed `themis.dist_node_config.v1` with typed exports and capability grants; capability classes and rights of THEMIS-GRAMMAR-001 v1.2 with audited non-attenuable root grants and subset-only attenuation; caller allowlist and caller-bound opaque capability tokens; dispatch, cancel, health, exports and shutdown endpoints and records; deterministic `themis.dist_*` records; deterministic expression exports with checked arithmetic, conditions, indexing and cancellable `sleep`; process-isolated executable exports following the `themis-runtime` executable bridge convention; invocation timeout, cooperative cancellation, duplicate in-flight request identifiers and client transport timeout; deterministic `SHA-256(request_id)` cluster routing; closed `DIST-ERR-*` table; conformance suite and implementation under `compiler/crates/dist` and `tests/distributed`. | THEMIS-DIST-001 |
