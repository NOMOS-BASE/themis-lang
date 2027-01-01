# Remote package registry conformance suite (THEMIS-REG-001)

End-to-end suite (55 cases) for the `themis-registry` crate and the remote package registry
of [`spec/registry/themis-registry.md`](../../spec/registry/themis-registry.md)
(THEMIS-REG-001 version 0.1.2).

The suite builds the released `themis-registry` binary and drives real loopback
HTTP/1.1 server processes and clients over real sockets. It independently
recomputes package content hashes, canonical blob bytes, SHA-256 blob digests and
canonical JSON in Python; it does not trust the tool's own echo.

## Layout

```text
tests/registry/run_registry_suite.py          runner (Python 3 standard library)
tests/registry/RESULTS.md                     recorded run results
tests/registry/RESULTS.json                   machine-readable recorded results
tests/registry/FEATURE-MAP.md                 requirement to case map
tests/registry/README.md                      this file
```

The implementation is at `compiler/crates/registry/`; the design report is
`docs/design/registry-remote-registry.md`.

## Runner

```text
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/registry/run_registry_suite.py --results-json tests/registry/RESULTS.json
```

The runner builds `themis-registry` with
`cargo build --release --manifest-path compiler/Cargo.toml -p themis-registry`
and works from any working directory. It needs no cargo network access and no
external Python package. Temporary registry roots, package fixtures, fetched
directories and server processes live in a scratch directory removed at exit;
the runner removes temporary server processes even on failure.

The suite starts a main registry on an ephemeral loopback port with a mutation
token, an admin token, an explicit 64 KiB body limit and a 5 s request-read
timeout. It then starts short-lived secondary servers for read-only mode,
request-read timeout and tampered-index startup tests.

## What it checks

- **Transport regressions:** a delayed full request, a segmented head, a segmented upload body, `Expect: 100-continue` with an interim `100 Continue`, a 20 KiB body streamed over several writes and a large blob response are served on loopback; a head trickled part-way through the budget does not extend the total request-read deadline.
- **Protocol:** health (`themis.registry_health.v1`, protocol
  `themis-registry/1.0`), empty and populated listings, package metadata,
  canonical JSON response bodies, 404 `REG-ERR-NOT-FOUND`, 405
  `REG-ERR-METHOD`, loopback-only bind and URL rules, usage errors with exit 2
  and deterministic error bytes for repeated failures.
- **Publish:** first publish, independent reconstruction of the canonical
  `themis.registry_package_blob.v1` and byte-for-byte comparison with the blob
  route and the on-disk content-addressed path
  `blobs/sha-256/<shard>/<digest>`, canonical `index.json`, identical
  re-publish (`created: false`), version immutability
  (`REG-ERR-VERSION-EXISTS`), path mismatch, non-canonical body, raw tampered
  content (`REG-ERR-HASH-MISMATCH`), local content hash mismatch, manifest
  schema rejection, BLAKE3 refusal and the seed package with bound provenance.
- **Fetch and verify:** fetch round trip with canonical manifest bytes and
  content hash recomputation in Python, non-empty output refusal, unknown
  package, verify one version and all versions in semver order, deterministic
  `list` output, yanked fetch warning.
- **Integrity:** independent blob reconstruction, on-disk blob tamper detected at
  the blob route, metadata route and fetch (`REG-ERR-HASH-MISMATCH`) followed by
  restore and re-verify, provenance tamper and missing provenance file,
  tampered start-up state rejected with `REG-ERR-STORE`.
- **Yank:** yank hides nothing from fetch, blob retained, `yanks.json` canonical
  and equal to the expected `themis.package_yank_index.v1`, fetch warning
  `REG-WARN-YANKED`, listing state, idempotent repeated yank, differing reason
  or source revision `REG-ERR-YANK-CONFLICT`, unauthorized yank and missing
  version.
- **Authority:** mutation token requirement, wrong token, read-only mode
  (fetch works; publish and yank are 403), admin token for shutdown, wrong admin
  token, non-loopback bind refused with `REG-ERR-BIND`; hostile `Host`/`Origin`
  reads and yanks are 403 `REG-ERR-FORBIDDEN` with no state change, missing or
  wrong-port `Host` is refused, `localhost` and same-port loopback `Origin` are
  accepted, and publish/yank bodies require `Content-Type: application/json`
  (charset parameters accepted; `text/plain` and missing types are 400).
- **Limits and hardening:** 30,000-deep JSON is a deterministic 400
  `REG-ERR-SCHEMA` (nesting depth) and the server survives; depth 257 is
  rejected and depth 256 is the parser boundary; a deep `index.json` is
  `REG-ERR-STORE`; sparse 17 MiB state and 300 MiB blob files are refused by
  the read bounds; signed, duplicate and space-before-colon `Content-Length`
  and an 8196-byte head are 400; over-limit timeout/drain flags are usage
  errors and an `i64::MAX` drain is echoed exactly.
- **Client hardening:** invalid names and versions are rejected locally before
  any connection; a fake registry returning a CRLF-injected package-list
  version is rejected `REG-ERR-PROTOCOL` without a follow-up request.
- **Limits and transport:** body above `--max-body-bytes` is 413, malformed raw
  requests and unsupported `Transfer-Encoding` are 400, request-read timeout is
  408 `REG-ERR-TIMEOUT`, a non-responding listener gives a client
  `REG-ERR-TIMEOUT`, a refused port gives `REG-ERR-CONNECTION`, a non-JSON
  success response gives `REG-ERR-PROTOCOL`, and an authorized shutdown drains,
  exits 0 and refuses later requests.
- **Connection admission and overload:** with `--max-connections 2` and both
  handler slots occupied (two incomplete requests), a third request receives a
  deterministic 503 with `Retry-After: 1` and a canonical `REG-ERR-OVERLOADED`
  error record, without a handler being started; 16 concurrent over-limit
  clients are all rejected 503 while only the two handler slots are admitted;
  the server recovers when the slots are released; `--max-connections` 0, 4097
  and non-integer values are usage errors and a limit of 1 starts, serves health
  and shuts down.
- **Rust crate tests:** `cargo test --manifest-path compiler/Cargo.toml -p
  themis-registry` runs 33 unit tests and 3 integration tests (two loopback
  round-trip/read-only tests in `tests/roundtrip.rs` and one black-box
  response-write deadline test in `tests/write_timeout.rs`).

See `RESULTS.md` for the recorded run (55/55 pass) and `FEATURE-MAP.md` for the
requirement mapping. The normative scope limits remain THEMIS-REG-001 section 9:
this is a store, fetch, verify and yank registry, not a resolver, a signing
system or a TLS service. The Host/Origin policy is a browser and DNS-rebinding
boundary, not authentication against other local processes; `--token` remains
the mutation gate.
