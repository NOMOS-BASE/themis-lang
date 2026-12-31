# themis-lsp conformance feature map

Each V0 acceptance-contract line maps to at least one case id in
`tests/lsp/run_lsp_suite.py`. The reference contract is the V0 scope record
held outside the repository; the diagnostic projection rule is
`spec/diagnostics/themis-diagnostics-registry.md` section 6.2.

## Transport and framing

| Contract line | Case ids |
|---|---|
| JSON-RPC 2.0 over stdio with `Content-Length: <N>` framing and UTF-8 body | C01, C04, C05, C21 |
| stdout carries protocol messages only; logs go to stderr | C16, C20, C21 |
| Frame without `Content-Length` does not hang (crate behavior: rc 1, stderr frame error) | C16 |
| Pipelined frames in one write are decoded in order, one response each | C21 |
| Body that is not valid JSON returns error `-32700` with `id` null | C15 |
| Valid JSON containing a float number is rejected by the strict parser as `-32700` with `id` null | C23 |

## Methods and notifications

| Method / notification | Expected behavior | Case ids |
|---|---|---|
| `initialize` | result has `capabilities.textDocumentSync = 1` and `serverInfo = {name: themis-lsp, version: 0.0.1}` | C01 |
| `initialized` | notification, no frame returned | C02 |
| request before `initialize` (e.g. `textDocument/hover`) | error `-32002` | C17 |
| second `initialize` with id | error `-32600` | C18 |
| unknown request method with id | error `-32601` | C13 |
| unknown notification | no response; next request still answered | C14 |
| `shutdown` | result `null` | C19, C21 |
| `exit` after `shutdown` | process exit code 0 | C19, C21 |
| `exit` before `shutdown` | process exit code 1 | C20 |

## Document sync and diagnostics

| Contract line | Case ids |
|---|---|
| `textDocument/didOpen` valid source -> `textDocument/publishDiagnostics` empty array with uri and version | C03 |
| `textDocument/didOpen` syntax error -> `SYN-*`, severity 1, source `themis-lang`, zero-based range equal to `themis-check --json` | C04 |
| `textDocument/didOpen` type error -> `TYP-*` with same range and data parity | C05 |
| `textDocument/didChange` full sync fixing source -> publish empty array with new version | C06 |
| `textDocument/didChange` full sync introducing error -> republish diagnostics | C07 |
| `textDocument/didClose` -> publish empty array for that uri | C08 |
| `textDocument/didChange` after `didClose` -> no frame within 2s, server stays alive | C08 |
| Two open uris are independent; diagnostics of one never appear for the other | C09 |
| Empty document does not crash; publish envelope is valid | C10 |
| Non-ASCII document produces a valid publish envelope and server answers a later request | C11 |
| Percent-encoded space uri (`%20`) opens and publishes for the exact same uri | C12 |
| Multi-error file returns multiple diagnostics in stable order across two server runs | C22 |
| `textDocument/publishDiagnostics` server notification carries `{uri, version, diagnostics}` | C03, C04, C05, C06, C07, C08, C09, C10, C11, C12, C22, C24 |
| Diagnostics come from `themis_typeck::check_sources_with_profile` on the open text; observed output equals `themis-check --json` projection on the same file | C04, C05, C22, C24 |
| `publishDiagnostics` maps one diagnostic per section 6.2: zero-based range, severity number 1..4, code string, source `themis-lang`, message = rendered, data = complete internal diagnostic JSON | C04, C05, C10, C11, C22, C24 |
| `relatedInformation` carries one item per `related` entry with zero-based range and `related: <code>` message; omitted when `related` is empty | C04, C05, C22, C24 |

## Coverage summary

All cases: C01-C24 (24 cases). Contract coverage groups:

- Lifecycle and errors: C01, C02, C13, C14, C17, C18, C19, C20.
- Transport: C15, C16, C21, C23.
- Sync and diagnostics: C03, C04, C05, C06, C07, C08, C09, C10, C11, C12, C22, C24.
- Spec section 6.2 field mapping: C04, C05, C10, C11, C22, C24.

Static build and source constraints of the V0 contract (no external
dependency, SPDX header and `#![forbid(unsafe_code)]` on every `.rs` file) are
not observable over a stdio JSON-RPC client; they are verified by the crate
build and diff review, not by the runtime cases above.
