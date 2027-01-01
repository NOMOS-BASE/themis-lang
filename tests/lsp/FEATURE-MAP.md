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

## Editor features (C25-C38)

The design record is `docs/design/lsp-symbols.md`. These cases are additive:
C01-C24 above keep their V0 contract and assertions.

| Contract line | Expected behavior | Case ids |
|---|---|---|
| `initialize` advertises editor features | `textDocumentSync` stays `1` and `serverInfo` unchanged; `completionProvider` (`triggerCharacters = [".", ":"]`, `resolveProvider = false`), `definitionProvider`, `referencesProvider`, `documentSymbolProvider`, `hoverProvider`, `workspaceSymbolProvider` are true; `positionEncoding = "utf-16"` | C25 |
| `textDocument/documentSymbol` parity | clean document flattens in pre-order to `themis-parse --json` symbols: same `data.symbolId` order, names, compiler kinds, parents; `selectionRange` equals the UTF-16 mapping of the compiler symbol span; `data.origin = "compiler"`; empty document returns `[]` | C26 |
| `documentSymbol` shape and kinds | `DocumentSymbol[]` with `name`, `detail`, `kind`, `range`, `selectionRange`, `children`, `data`; `range` contains `selectionRange`; kind mapping module 2, fn 12, record 23, enum 10, trait 11, impl 5, capability 19, grant 7, const 14, generic param 26, param/local 13, field 8, variant 22 | C26, C32, C34 |
| `textDocument/completion` scope and ordering | `CompletionList` `isIncomplete = false`; enclosing fn locals/params/generic params and in-scope bindings first, then module declarations and variants, builtins, keywords; dedupe by label; sort by `(priority, label)`; `sortText` carries the priority; item kinds n=6, combine=3, point=22, green=20, text_len=3, ret=14 | C27, C32, C34 |
| `textDocument/completion` prefix and member context | identifier prefix filters case-insensitively (`combine` -> only `combine`); after `.` only fields of the resolved base record in declaration order with detail `x: Int` and kind 5; unresolved base -> empty list; deterministic across requests | C27 |
| completion with non-ASCII text | cursor position after two surrogate pairs still derives prefix `t`, excluding `combine` | C31 |
| `textDocument/definition` | single `Location {uri, range}` with UTF-16 name range of the declaration: fn, local, record field (through base type), record type annotation, const, enum variant, trait via `impl` header, capability via `grant`; whitespace/unknown/builtin -> `null` | C28, C31, C32, C34 |
| `textDocument/references` | `Location[]` for every name token resolving to the target, sorted by offset, each with the document uri and UTF-16 range; `context.includeDeclaration` true includes the declaration, false omits it; default true when `context` is absent; scope isolation across trait signature, impl method and match-arm binding; pattern binding scoped to arm; trait includes `impl` header as a use; builtin matches by text; whitespace -> `null`; unknown -> `[]` | C29, C31, C32, C34, C35 |
| `textDocument/hover` | markdown `contents` with ` ```themis ` code fence: normalized signature/declaration (`fn combine (a: Int, b: Int) -> Int effects none`, `let n: Int`, `x: Int`, `const limit: Int`, `a: Int`, variant name, typed `let v: Int`, builtin signature); meta `kind: <kind>; symbol: <compiler id>` for compiler symbols, `kind: local` for bindings/tolerant locals, `kind: builtin`; `range` is the token UTF-16 range; whitespace/unknown -> `null` | C30, C31, C32, C34 |
| UTF-16 position mapping | navigation ranges and request positions count UTF-16 code units: non-BMP emoji advances 2 units while occupying 4 UTF-8 bytes; definition/hover/reference ranges and completion positions match the UTF-16 projection, not the byte column | C31 |
| tolerant parsing of incomplete source | parser-rejected source (missing `)`) still publishes `SYN-*` diagnostics and `documentSymbol` recovers module, functions, params and locals with `data.origin = "tolerant"` and `data.symbolId = null`; scope-aware completion, definition, hover and references work; truncated source without `end` recovers module/fn/param/local and resolves at EOF | C32 |
| `workspace/symbol` and workspace index | `rootUri` roots walked recursively in sorted order; nested `.themis` files indexed; `target/` skipped; open `didOpen` overlay and its unsaved declarations are visible; query is a case-insensitive substring (`""` returns all, miss returns `[]`); `SymbolInformation` carries `kind`, `location {uri, range}` (UTF-16), `containerName`; results sorted by `(uri, start)` and deterministic; modules and record fields included | C33, C37, C38 |
| workspace symlink containment | symlinks encountered inside a configured root (directory or file) are never followed; a symlinked directory and a symlinked file pointing at an outside `.themis` file never expose its function or module; no returned location points outside the root; a configured root that is itself a symlink is followed and canonicalized, with nested symlinks still skipped | C37 |
| workspace budgets | 17 one-MiB files: the 16 MiB total-bytes budget indexes the first 16 in sorted path order and excludes the 17th; a file over the 1 MiB per-file cap is skipped; budget-limited results stay ordered and deterministic across calls; server still answers afterwards | C38 |
| workspace/symbol without roots | open documents still indexed; missing `params` returns an array | C35 |
| `didChange` reindexing | full-sync `didChange` publishes version 2 clean diagnostics, invalidates the cached analysis and replaces old symbols/completion/definition/references/hover with the new text | C34 |
| request error handling | missing/negative/non-integer position or missing `textDocument` -> `-32602`; unreadable/unopened missing file uri -> `null` (or `[]`); unknown method still `-32601`; `shutdown` still `null`; `exit` after a navigation session returns rc 0 | C35 |
| strict JSON nesting bound | 200-deep array parses and returns `-32600`; 300-deep array and a valid `Content-Length` frame with a 30000-deep `[` body return `-32700` with `id: null`; process stays alive, answers a later request, keeps C23 float rejection, shuts down and exits 0 with no stack overflow on stderr | C36 |

## Coverage summary

All cases: C01-C38 (38 cases). V0 contract coverage groups (C01-C24):

- Lifecycle and errors: C01, C02, C13, C14, C17, C18, C19, C20.
- Transport: C15, C16, C21, C23.
- Sync and diagnostics: C03, C04, C05, C06, C07, C08, C09, C10, C11, C12, C22, C24.
- Spec section 6.2 field mapping: C04, C05, C10, C11, C22, C24.

Editor feature coverage groups (C25-C38):

- Capabilities and UTF-16 encoding: C25.
- Symbols and compiler parity: C26, C32, C34.
- Completion: C27, C31, C32, C34.
- Definition and references: C28, C29, C31, C32, C34, C35.
- Hover: C30, C32, C34.
- UTF-16 mapping with surrogate pairs: C31.
- Tolerant incomplete/truncated source: C31, C32.
- Workspace index, symlink containment and budgets: C33, C35, C37, C38.
- Error handling and lifecycle: C35.
- Deep JSON nesting bound and process survival: C36 (with C15, C23).

Static build and source constraints of the V0 contract (no external
dependency, SPDX header and `#![forbid(unsafe_code)]` on every `.rs` file) are
not observable over a stdio JSON-RPC client; they are verified by the crate
build and diff review, not by the runtime cases above.
