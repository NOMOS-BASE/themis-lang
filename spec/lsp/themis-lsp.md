# Themis LSP Editor Protocol, version 0.1.0

## Companion artifact: JSON-RPC 2.0 server lifecycle, UTF-16 positions, symbol model, tolerant recovery, completion and navigation, workspace indexing and recorded limits

**Document ID:** THEMIS-LSP-001  
**Version:** 0.1.0  
**Status:** Normative companion artifact; additive post-V1 editor surface built on the diagnostics-only V0 server  
**Date:** 1 January 2027  
**Authority:** Editor protocol surface of the `themis-lsp` server: JSON-RPC framing and lifecycle, error responses, UTF-16 position mapping, the symbol model, lexical name resolution, the six editor requests, workspace indexing, and the conformance cases and limits of this version  
**Owner:** Themis LSP editor surface; the diagnostic projection it reuses is owned by [THEMIS-DIAG-REG-001 section 6.2](../diagnostics/themis-diagnostics-registry.md)  
**Implementation:** [`compiler/crates/lsp`](../../compiler/crates/lsp) (`themis-lsp` crate and binary, crate version `0.0.1`), [`tests/lsp`](../../tests/lsp)  
**Design record:** [`docs/design/lsp-symbols.md`](../../docs/design/lsp-symbols.md)  
**Conformance evidence:** [`tests/lsp/RESULTS.md`](../../tests/lsp/RESULTS.md), [`tests/lsp/RESULTS.json`](../../tests/lsp/RESULTS.json), [`tests/lsp/README.md`](../../tests/lsp/README.md)

## 0. Authority and scope

This document is the versioned normative companion artifact for the `themis-lsp`
editor protocol as extended beyond the diagnostics-only V0 server (LSP-1). Version
0.1.0 records what the server of this repository implements: the retained V0
lifecycle and diagnostics behaviour, plus six editor requests added on top. It does
not define a new Themis language rule, change any diagnostic code or diagnostic
projection, or claim compliance with LSP 3.17 beyond the subset stated here.

Authority boundaries:

- [THEMIS-DIAG-REG-001 section 6.2](../diagnostics/themis-diagnostics-registry.md)
  owns the diagnostics-to-LSP projection: range, severity, code, source, message,
  `data` envelope and `relatedInformation`. `publishDiagnostics` uses that
  projection unchanged (section 2.4). This artifact does not change the registry.
- `themis-parse --json` owns the compiler symbol list and is the independent oracle
  for `documentSymbol` parity on cleanly parsed documents (section 5.2).
- The crate is std-only Rust with the in-workspace path dependencies
  `themis-lexer`, `themis-parser`, `themis-tir` and `themis-typeck`; no external
  dependency is added. Every `.rs` file carries the SPDX header and
  `#![forbid(unsafe_code)]`.
- The server version reported in `serverInfo` and the crate version are both
  `0.0.1`; this document version is `0.1.0` (section 11).

Terminology used below:

- **Request**: a JSON-RPC message with an `id` member. Every request produces exactly
  one response frame.
- **Notification**: a JSON-RPC message without an `id` member. A recognised
  notification produces no response frame unless the server sends an unrelated
  `textDocument/publishDiagnostics` notification.
- **Open document**: a document currently stored by a `textDocument/didOpen`
  notification and not removed by `textDocument/didClose`.
- **Navigation range**: an LSP `Range` produced by the UTF-16 mapping of section 3.
- **Diagnostic range**: an LSP `Range` produced by the inherited section 6.2
  projection of section 2.4.

If this artifact and an owning specification differ, the owning specification wins.

## 1. Transport, framing and lifecycle

### 1.1 Transport and framing

The server MUST speak JSON-RPC 2.0 over standard input and standard output. Standard
output carries protocol messages only; log lines and frame errors go to standard
error. Each message is one frame:

```text
Content-Length: <N>\r\n
\r\n
<N UTF-8 bytes of one JSON value>
```

Frame rules observed by the implementation:

- Header lines end with `\n`; a preceding `\r` is removed. An empty line ends the
  header block.
- `Content-Length` is matched case-insensitively. It MUST appear exactly once and
  its value MUST be a non-empty run of ASCII digits.
- The header block is limited to 16384 bytes and 64 header lines.
- A request body is limited to 16777216 bytes (16 MiB). `Content-Length` above
  that limit is a frame error.
- Headers and body are read exactly; an EOF before the header terminator or before
  the declared body length is a frame error.
- A body MUST be accepted by the strict JSON parser
  (`themis_tir::parse_json_strict`). A body that is not valid JSON, or is valid JSON
  but outside the strict profile (for example a float number, duplicate object
  keys, or array/object nesting deeper than 256 levels), produces one `-32700`
  error response with `id: null`, and the server stays alive (cases C15, C23 and
  C36). The 256-level nesting bound is `parse_json_strict`'s `MAX_DEPTH`; it is
  enforced before recursion can overflow the stack, so a frame whose body is
  30000 opening brackets is answered with `-32700` and the process survives
  (case C36).
- A frame error (missing, duplicate or non-numeric `Content-Length`, header block
  too large, incomplete headers or body, body too large, invalid UTF-8 in headers,
  or I/O error) writes `themis-lsp: frame error: <reason>` to standard error and
  terminates the process with exit code 1. It does not produce a `-32700` response
  (case C16 locks a missing `Content-Length`).
- A clean EOF before the `exit` notification terminates the process with exit code
  0, including after a `shutdown` request.
- Responses are canonical JSON written in the order the requests are handled.
  Two pipelined frames produce two responses in that order (case C21).

### 1.2 Lifecycle

| Message | Shape | Required behaviour |
|---|---|---|
| `initialize` (request) | `id`; optional `params` | First initialize: mark the server initialized, fix workspace roots from `params` (section 6.1), and return `capabilities` and `serverInfo`. A second initialize request returns `-32600`. A second initialize notification is ignored. |
| `initialize` (notification) | no `id` | Marks the server initialized and fixes roots; no response. |
| `initialized` (notification) | no `id` | Ignored; no response. |
| `shutdown` (request) | `id` | Sets the shutdown flag and returns `result: null`. |
| `shutdown` (notification) | no `id` | Sets the shutdown flag; no response. |
| `exit` (notification) | no `id` | Terminates with exit code 0 when `shutdown` was received, otherwise exit code 1. `exit` is handled before the initialization check. |
| other request | `id` | Before `initialize`: `-32002`. After `initialize`: known methods are dispatched; an unknown method returns `-32601`. |
| other notification | no `id` | Ignored; no response. Unknown notifications never terminate the server. |

`textDocument/didOpen`, `textDocument/didChange` and `textDocument/didClose` are
notifications. Their missing or non-`file:` fields are logged to standard error and
ignored. A notification form of any editor request method (completion, definition,
references, documentSymbol, hover, or `workspace/symbol`) is ignored and produces no
response.

Lifecycle limits of this version:

- Requests other than `exit` received after `shutdown` are not gated: known methods
  are still dispatched and answered by the normal rules, and unknown requests return
  `-32601`. There is no `-32600` response for a request after shutdown.
- No `$/cancelRequest`, `workspace/didChangeConfiguration`,
  `workspace/didChangeWorkspaceFolders` or file-watching registration is handled.
  These are ignored as notifications or return `-32601` as requests.
- The server processes messages sequentially in arrival order. There is no
  concurrency, no request cancellation and no progress reporting.

### 1.3 JSON-RPC error responses

Errors use the JSON-RPC error object `{"code": <integer>, "message": <string>}`.
Messages are fixed ASCII strings as implemented; only the codes in this table are
emitted by this artifact.

| Code | Message | When |
|---|---|---|
| `-32700` | `Parse error` | The strict JSON parser rejects the body, including bodies outside the strict profile or deeper than 256 array/object levels. The response has `id: null` and the server stays alive. |
| `-32600` | `Invalid Request` | The message is not a JSON object, `jsonrpc` is not `"2.0"`, `method` is missing or not a string, or a second `initialize` request arrives. An invalid request echoes the request id when it is an integer or string, otherwise `id: null`; a second `initialize` echoes its id as received. |
| `-32601` | `Method not found` | A request with an `id` names a method that is not known or not applicable at that point. |
| `-32602` | `Invalid params` | A `textDocument/*` editor request is missing required parameters or has ill-typed ones (section 6). |
| `-32002` | `Server not initialized` | A request with an `id` arrives before `initialize`. `exit` is exempt. |

`workspace/symbol` never returns `-32602`: an absent or non-string `query`, or
absent `params`, is treated as an empty query (section 6.7). For
`textDocument/completion`, `textDocument/definition`,
`textDocument/references` and `textDocument/hover`, missing `params`, missing
`textDocument.uri`, missing `position`, a non-integer `line` or `character`, or a
negative `line` or `character` returns `-32602`. `textDocument/documentSymbol`
requires only a string `textDocument.uri`; other parameters are ignored. Extra
members and unknown fields are ignored everywhere.

### 1.4 Document synchronisation and diagnostics

Synchronisation is full text only (`capabilities.textDocumentSync = 1`).

- `textDocument/didOpen` requires `params.textDocument.uri` (string),
  `params.textDocument.version` (integer) and `params.textDocument.text` (string).
  The URI MUST decode to an absolute `file:` path: a `file://` prefix, an optional
  `localhost` authority, and a `/`-rooted path; percent escapes are decoded. A
  non-`file:` URI is ignored with a log line. The server stores the text in memory,
  recomputes diagnostics from that text, and sends one
  `textDocument/publishDiagnostics` notification with the document URI, the
  document version and the diagnostics array.
- `textDocument/didChange` requires `textDocument.uri`, `textDocument.version`
  (integer) and a non-empty `contentChanges` array whose entries are objects with a
  string `text`. The server processes the array as full-text changes: the last
  entry's text is stored, the version is updated and diagnostics are republished.
  A change object containing a `range` makes the server log
  `themis-lsp: incremental change unsupported; draft skipped` and skip the whole
  notification without storing or publishing. A `didChange` for a URI that is not
  open is logged and ignored.
- `textDocument/didClose` requires `textDocument.uri`. The server removes the open
  document and sends `textDocument/publishDiagnostics` with an empty diagnostics
  array and the removed document's version, or `null` when the URI was not open.
  Later `didChange` notifications for that URI are ignored.

Diagnostics are computed with
`themis_typeck::check_sources_with_profile(&[(path, text)], None)`. Each diagnostic
is projected to an LSP `Diagnostic` exactly as [THEMIS-DIAG-REG-001 section
6.2](../diagnostics/themis-diagnostics-registry.md) defines:

- `range`: zero-based projection of the one-based compiler span columns and lines
  (subtract one from line and column of start and end);
- `severity`: number 1 (error), 2 (warning), 3 (info) or 4 (hint), with unknown
  severities mapped to 1;
- `code`: the diagnostic code string;
- `source`: `"themis-lang"`;
- `message`: the rendered diagnostic text;
- `data`: the full diagnostic JSON envelope;
- `relatedInformation`: present only when `related` is non-empty; one entry per
  related span with `location: {uri, range}` and `message: "related: <code>"`.

The V0 parity contract with `themis-check --json` on this projection is unchanged
(cases C04, C05, C22, C24, and the projection check in C11). Diagnostics are
deliberately **not** routed through UTF-16 mapping (section 3.3).

## 2. General editor request behaviour

The six editor request methods are:

| Method | Result |
|---|---|
| `textDocument/completion` | `CompletionList` |
| `textDocument/definition` | one `Location` or `null` |
| `textDocument/references` | `Location[]` or `null` |
| `textDocument/documentSymbol` | `DocumentSymbol[]` or `null` |
| `textDocument/hover` | `Hover` or `null` |
| `workspace/symbol` | `SymbolInformation[]` |

Requests are served only after `initialize`; before it they receive `-32002`
(section 1.3). The notification form of each method is ignored.

A document is analysed as follows:

- An open document is analysed from its in-memory text. Its analysis and the
  typed enrichment of section 5 are cached per URI and invalidated on
  `didOpen`, `didChange` and `didClose`, so a document-sync change is always
  reflected on the next request (case C34).
- A `file:` URI that is not open is read from disk for a `textDocument/*` request
  when it names a regular file of at most 4194304 bytes (4 MiB) and the bytes are
  valid UTF-8. Such a document is analysed without the typed overlay.
- An unreadable, non-regular, oversized, non-UTF-8 or non-`file:` URI yields
  `null` for the `textDocument/*` methods without terminating the server. For
  `workspace/symbol`, unreadable files are skipped from the index instead
  (section 6.7).
- URI decoding accepts `file:///path`, `file://localhost/path` and percent-encoded
  bytes; an existing `file://` URI is preserved when it is already a URI, and a
  filesystem path is encoded to a `file:` URI by escaping bytes outside
  `A-Z a-z 0-9 - . _ ~ /`. `http:` and `untitled:` URIs are not supported.

A malformed request never panics the server: a wrong, missing or non-integer
position or URI returns `-32602`, an unreadable document returns `null` (or an empty
result), a body deeper than the 256-level JSON nesting bound returns `-32700` with
`id: null`, and the next request is still answered (cases C35 and C36). Unknown,
missing and non-integer positions are rejected at the protocol boundary; positions
that are non-negative integers but beyond the end of the document are clamped by the
position mapping of section 3.2.

All ranges returned by the six editor methods are UTF-16 navigation ranges computed
from byte offsets recorded by the lexer and AST. They do not use the one-based byte
columns carried by compiler `Span` values.

## 3. UTF-16 position mapping

### 3.1 Encoding and coordinates

LSP 3.17 positions are zero-based `{line, character}` pairs where `character` counts
UTF-16 code units from the start of the line. The server advertises
`capabilities.positionEncoding = "utf-16"`. Compiler spans are one-based columns
counted in bytes, and the lexer records byte offsets; the editor features therefore
convert through byte offsets and a `LineIndex` of line-start byte offsets.

### 3.2 Mapping rules

`LineIndex` stores the byte offset of the start of each line (after each `\n`).

- `offset_to_position(text, offset)`: a byte offset maps to `{line, character}`.
  Offsets inside a line terminator (`\n`, or the `\r` of CRLF) clamp to the end of
  that line's content. Offsets past the end of the text clamp to the end of the last
  line. A character outside the BMP contributes two UTF-16 code units.
- `position_to_offset(text, line, character)`: `{line, character}` maps to a byte
  offset. A `character` offset inside a surrogate pair clamps to the start of the
  character it falls in; a character offset past the end of the line clamps to the
  end of the line's content. A line number past the last line clamps to the last
  line. Negative lines and characters are rejected by request validation with
  `-32602`, not clamped.

### 3.3 Diagnostics remain on the inherited byte-column projection

`publishDiagnostics` keeps the V0 projection defined by [THEMIS-DIAG-REG-001 section
6.2](../diagnostics/themis-diagnostics-registry.md): `range` is the zero-based
projection of the one-based span columns and `data.span` carries the original span.
The registry states that source is ASCII-only, so byte and character columns coincide
there; the V0 suite locks parity with `themis-check --json` on that projection (C04,
C05, C22, C24 and the projection check in C11). Routing diagnostics through UTF-16
mapping would break that recorded contract. For non-ASCII source the two families of
ranges therefore differ from each other. This is a known inherited limit, recorded in
[`tests/lsp/README.md`](../../tests/lsp/README.md) and in section 10 item 1.

Case C31 locks the UTF-16 navigation ranges on a document whose non-ASCII text makes
the byte column differ from the UTF-16 column by 2.

## 4. Symbol model and tolerant recovery

### 4.1 Compiler origin (document parses cleanly)

When `themis_parser::parse_module` succeeds, the symbol list is exactly
`themis_parser::collect_symbols(&module)`: the same ids, kinds, names, spans, parent
links and order. That includes module items inside `export` and `low_level` wrappers,
trait signature functions, impl methods, generic parameters, parameters, record
fields, enum variants and `let` locals collected through nested `scope`, `task` and
`region` bodies. The analysis then walks the AST to attach:

- `full_range`: the declaration span (`FnDecl.span`, `RecordDecl.span`, field span,
  parameter span, and so on; the module span for the root; the `let` statement span
  for a local);
- `detail`: the whitespace-collapsed source slice of the declaration header or
  fragment, for example `fn combine (a: Int, b: Int) -> Int effects none`,
  `record point { x: Int, y: Int }`, `x: Int`, or `const limit: Int`, capped at 240
  characters;
- `type_name`: the declared type head for locals, parameters, fields and constants
  (`point`, `Int`, ...), peeling `borrow`, `linear`, `atomic`, array and slice
  wrappers, used to resolve member access.

When the parsed document also type checks cleanly,
`themis_typeck::check_module_typed` (the public typed model) is consulted for editor
enrichment only:

- an unannotated `let` gains its inferred type in `detail` (`let z: Int`);
  annotated bindings keep the source annotation text;
- pattern-bound names gain typed `detail` (`let v: Int`);
- typed `Ty::Record` values and parameters carry their structural field list
  (`record_fields`) so member completion works for record values even when the
  annotation names a type alias or record, or is absent.

The typed model is `None` whenever type checking produced any diagnostic, so
AST and token information remain the fallback for documents with type errors. The
symbol list itself never depends on the typed model.

### 4.2 Tolerant origin (parser rejects the document)

When `parse_module` fails (syntax error, missing `end` or `)`, lexical diagnostics
such as non-ASCII characters, truncated EOF), `tolerant.rs` scans the lexer token
stream. The lexer still emits surrounding tokens after a diagnostic, which makes
this recovery possible. The scanner:

- pairs every `do` with its matching `end` (a block with no `end` ends at EOF);
- treats `module`, `trait`, `impl`, `low_level` and block `fn` headers as
  containers; a `fn` inside a trait is a signature (no `do`) and other `fn` tokens
  open a function body;
- emits the same hierarchy as the compiler symbol list: module, module items
  (through `export` and `low_level` wrappers), records with generic parameters and
  comma-separated fields, enums with variants, traits with signatures, impls with
  generic parameters and methods, generic parameters, parameters (name before the
  first depth-zero `:`, or the first non-modifier name while a parameter is still
  being typed), and `let` locals (name after optional `mut`);
- derives `full_range` from the matching `end` or `}` or the logical line for
  header-only and statement fragments, and `detail` from the collapsed source slice
  (capped at 240 characters);
- marks every recovered symbol `symbol_id = None` and
  `data.origin = "tolerant"`.

Tolerant recovery is syntactic. It does not build types, has no typed overlay, and
does not recover pattern bindings inside a document the parser rejects. Items
outside the recovered grammar (for example a declaration form the scanner does not
recognise) are skipped; the document-symbol hierarchy stays valid for the
declarations it does recover.

### 4.3 Pattern bindings

`bindings` holds pattern-bound names (`match` arms). These are not document
symbols, matching `collect_symbols`, which excludes pattern bindings. They are still
hover, definition, references and completion targets within their match arm.

### 4.4 Symbol kind mapping

| Compiler kind | LSP `SymbolKind` | Number | `CompletionItemKind` |
|---|---|---|---|
| `module` | Module | 2 | 9 |
| `fn` | Function | 12 | 3 |
| `record` | Struct | 23 | 22 |
| `enum` | Enum | 10 | 13 |
| `trait` | Interface | 11 | 8 |
| `impl` | Class | 5 | 7 |
| `capability` | Object | 19 | 7 |
| `grant` | Property | 7 | 12 |
| `const` | Constant | 14 | 21 |
| `generic_param` | TypeParameter | 26 | 25 |
| `param` | Variable | 13 | 6 |
| `field` | Field | 8 | 5 |
| `variant` | EnumMember | 22 | 20 |
| `local` | Variable | 13 | 6 |

An unknown compiler kind maps to symbol kind 13 and completion kind 1 (Text); the
compiler emits only the kinds above. Builtin functions are completion kind 3
(Function) and hover kind `builtin`; keywords are completion kind 14 (Keyword).

## 5. Name resolution for definition, references and hover

Resolution is lexical over the analysis, in this order:

1. **Declaration name.** The token is a symbol's name span, or a pattern binding's
   name span. Two special cases:
   - the trait name in `impl TRAIT for T` is both the `impl` symbol's name and a
     reference to the trait. Resolution prefers the `trait` declaration of that
     name (the `impl` symbol itself when no trait declaration exists);
   - the capability in `grant CAP at ...` resolves to the `capability` declaration
     of that name when one exists, otherwise to the grant symbol.
2. **Pattern bindings.** A token equal to a binding name and inside that binding's
   match-arm range resolves to the binding; the innermost arm wins.
3. **Member access.** When the previous token is `.`, the base is the dotted
   identifier chain ending before the dot. The chain is resolved left to right: the
   first identifier by this same resolver, each following member through the declared
   type head or structural record fields of the previous target. A field resolves to
   the record field (or enum variant when the type head is an enum); when the base
   cannot be resolved, a field name that occurs in exactly one record of the document
   is used as a fallback.
4. **Enclosing function scope.** The smallest `fn` full range containing the token
   contributes its generic parameters, parameters and locals. A local is visible
   only at or after its declaration name; the candidate with the greatest start
   offset wins (closest preceding declaration).
5. **Enclosing declaration generics.** Generic parameters of the innermost enclosing
   `impl`, `trait`, `record` or `enum` (`impl [t] codec for t`, trait signatures
   using the trait's `[t]`).
6. **Module-level lookup**, in priority order: module-level `fn`; `const`; enum
   `variant`; `capability`; `record`; `enum`; `trait`; impl methods; trait signature
   functions; then the module symbol by name.

This is not a type-directed checker. The limits are:

- locals are resolved by closest preceding declaration in the enclosing function;
  block-exit visibility and shadowing after a nested block ends are approximated
  rather than tracked per block;
- same-named variants from different enums (or same-named members on different
  record shapes) resolve to the first candidate unless the base type head or a
  unique field disambiguates;
- record-pattern field labels, scope/task/region names, cancel tokens and
  `checkpoint` tokens are not declaration targets;
- references are document-local; cross-file identity is not inferred from module
  ids or `load` paths. `workspace/symbol` is the cross-file surface;
- builtin function names have no declaration: hover shows the mirrored builtin
  signature and references match name tokens by text;
- effect declarations are recovered only as a tolerant item boundary and are not
  indexed as navigation targets; type parameters in lifetime brackets
  `[region r]` are excluded from the compiler symbol table and are not navigation
  targets.

`themis_typeck` keeps its builtin lookup table private, so `tokens.rs` mirrors the
seventeen predeclared names and their display signatures for completion and hover
only. The keyword table for completion mirrors the lexer's closed keyword allowlist
(125 entries at the recorded run); the legacy keyword identifiers accepted by the
parser (`arena`, `task`, `timeout`, `seconds`, `audit`) are treated as name tokens.

Cursor selection: an identifier is selected when a name token contains the byte
offset of the UTF-16 position (`start <= offset < end`); when no token contains the
offset, the name token that ends exactly at the offset is selected. A position on
whitespace, punctuation or a keyword returns `null` for hover and definition, and
empty results or `null` for references as specified in section 6.

## 6. Method contracts

### 6.1 `initialize`

The result keeps `capabilities.textDocumentSync = 1` and
`serverInfo = {"name": "themis-lsp", "version": "0.0.1"}`, and adds:

```json
"completionProvider": {"triggerCharacters": [".", ":"], "resolveProvider": false},
"definitionProvider": true,
"referencesProvider": true,
"documentSymbolProvider": true,
"hoverProvider": true,
"workspaceSymbolProvider": true,
"positionEncoding": "utf-16"
```

`params.rootUri`, every `params.workspaceFolders[].uri` in array order, and
`params.rootPath` that decodes to a `file:` path become workspace roots,
deduplicated in that order. `params.rootPath` is accepted only when it starts with
`/`; a `file:` URI in `rootUri` or `workspaceFolders` is decoded as in section 2.
Roots are fixed at `initialize`; `workspace/didChangeWorkspaceFolders` is not
handled.

### 6.2 `textDocument/documentSymbol`

Returns one `DocumentSymbol` tree whose roots are the module symbol and any
declarations recovered outside a module. Each node has:

- `name`: symbol name;
- `detail`: normalized declaration or signature text, never omitted (may be an
  empty string when the collapsed slice is empty);
- `kind`: LSP `SymbolKind` number from the mapping of section 4.4;
- `range`: UTF-16 declaration extent (`full_range`);
- `selectionRange`: UTF-16 name range, contained in `range`;
- `children`: always an array;
- `data`: object `{symbolId: string|null, compilerKind: string, origin:
  "compiler"|"tolerant"}`.

On a cleanly parsed document, flattening the tree in pre-order reproduces
`themis-parse --json` symbols exactly: same `symbolId` order, `name`, compiler kind
(`data.compilerKind`), parent links by id, and `selectionRange` equal to the UTF-16
projection of the compiler symbol span. `themis-parse --json` is used as the
independent black-box oracle in case C26. An empty document returns `[]`. An
unreadable document returns `null`. Missing or non-string `textDocument.uri` returns
`-32602`; other parameters are ignored.

### 6.3 `textDocument/completion`

Returns `{"isIncomplete": false, "items": CompletionItem[]}` for the UTF-16
position. The identifier prefix is the run of `[A-Za-z0-9_]` immediately before the
cursor.

**Member context** (the non-whitespace byte before the prefix is `.`): only the
fields of the base's record type are returned, filtered by the prefix. The base
may be a dotted identifier chain; the base type comes from the declaration's type
head, typed `record_fields` when the document is clean, or the unique-field
fallback of section 5. When the base cannot be resolved the list is empty. Member
items use `CompletionItemKind` 5 (Field) with `detail` of the form `x: Int`,
`sortText` `"0<label>"`, and are sorted by `label`.

**Otherwise** candidates come from four priority groups:

0. locals, parameters, generic parameters and in-scope pattern bindings of the
   enclosing function (locals only at or after their declaration);
1. module-level declarations (module, module-level `fn`, record, enum, trait,
   capability, const) and all enum variants;
2. the seventeen builtin functions, with their signature as `detail`;
3. the 125 keywords.

Labels are deduplicated with the lowest priority group winning. Filtering is a
case-insensitive prefix match on the label. Items are sorted by `(priority, label)`
and carry `label`, `kind`, `detail`, `sortText` = `"<priority><label>"`,
`filterText`, and `insertText`. At most 512 items are returned. The result is
deterministic for identical text and position.

Completion item kinds used: module 9, function and builtin 3, record 22, enum 13,
trait 8, impl 7, capability 7, grant 12, const 21, generic parameter 25,
parameter and local 6, field 5, variant 20, keyword 14. The `detail` for a keyword
is `"keyword"`; other candidates carry their normalized declaration detail or the
builtin signature.

### 6.4 `textDocument/definition`

Returns a single `Location` `{"uri": <document uri>, "range": <UTF-16 name range>}`
whose `range` is the name range of the declaration resolved for the identifier under
(or ending at) the cursor, or `null` when the position is not on an identifier or
the identifier has no declaration (builtin names, unknown names, keywords,
whitespace). The URI is the URI used by the request for open documents and the
canonical `file:` URI of the read file for unopened documents.

### 6.5 `textDocument/references`

Resolves the identifier under the cursor, then returns `Location[]` for every name
token in the document that resolves to the same target, sorted by byte offset.
`context.includeDeclaration` is honoured when present and is a boolean; it defaults
to `true` when the `context` object is absent or the member is absent or not a
boolean. The declaration name token is included only when it is a declaration of
the resolved target: for the trait name in `impl TRAIT`, the trait declaration is
included and the `impl` header token counts as a use; the `grant` capability token
counts as a use of the capability declaration. `null` when the cursor is not on an
identifier; `[]` for an identifier that resolves to nothing. For a builtin name,
every name token with that text is returned (there is no declaration to omit).
References are document-local (section 5).

### 6.6 `textDocument/hover`

Returns `{"contents": {"kind": "markdown", "value": <string>}, "range": <UTF-16
identifier range>}`. The value is:

````text
```themis
<detail>
```

kind: <compiler kind>; symbol: <compiler symbol id>
````

For tolerant symbols and pattern bindings the meta line is `kind: <kind>`
(binding kind is `local`) with no `symbol:`. For builtin names the detail is the
builtin signature and the meta line is `kind: builtin`. `null` when the cursor is
not on an identifier with a declaration or builtin signature. A local with no
annotation shows the type inferred by the typed model when available
(`let z: Int`); annotated locals keep the annotation text. The `range` is the
identifier token's UTF-16 range.

### 6.7 `workspace/symbol`

`params.query` is a case-insensitive substring over symbol names. An empty string,
an absent `query`, a non-string `query` or absent `params` matches every symbol;
this method never returns `-32602`. Sources:

- every workspace root, walked recursively in sorted order, indexing `.themis`
  files up to 1 MiB; hidden directories and `target`, `node_modules`, `.git`, `.hg`
  are skipped; a root that is itself a `.themis` file is indexed when it is at most
  1 MiB;
- every open document, whose in-memory text overlays the disk file and which is
  included even outside the roots.

**Symlink and containment policy.** A symlink encountered inside a configured root
is never followed, whether it points at a directory or at a file; only real
directories and regular files are traversed or indexed. The configured root itself
may be a symlink (an explicitly selected workspace location): every root is
canonicalized, every candidate file is canonicalized and MUST stay under a canonical
root before it is indexed and again immediately before it is read, and a canonical
path is indexed at most once. Open documents are the client's explicit overlay and
are not subject to root containment (case C37 covers a symlinked directory, a
symlinked file and a symlinked configured root). Hard links are ordinary directory
entries and are indexed like any other regular file; the containment policy targets
symlinks.

**Budgets.** One `workspace/symbol` request indexes at most 2000 files, visits at
most 4096 directories, accepts files of at most 1 MiB each and at most 16777216
bytes (16 MiB) of text in total across all roots and open-document overlays, and
returns at most 512 results. Discovery stops adding files when the file, directory
or total-byte budget would be exceeded; candidates are visited in sorted path order,
so the cutoff is deterministic. Each disk file is size-checked from the opened
handle's metadata before allocation and read through a capped reader; a file that
exceeds the remaining budget, grows during the read, or is not valid UTF-8 is
skipped. The 17th one-MiB file is excluded by the 16 MiB budget and a file over
1 MiB is never read or parsed (case C38).

Indexed symbol kinds are all document-symbol declarations except `local`, `param`
and `generic_param` (so module, fn, record, enum, trait, impl, capability, grant,
const, field and variant). Each result is a `SymbolInformation` with `name`, `kind`
(the same mapping as document symbols), `location: {"uri", "range"}` with the UTF-16
name range, and `containerName` (the parent declaration's name) when there is a
parent.

Results are sorted by `(uri, start byte, name)` and capped at 512 entries. Parsed
analyses are cached per workspace path by a stable deterministic fingerprint of
the text: algorithm version 1, the exact UTF-8 byte length, and the in-tree
SHA-256 digest of the text bytes (`themis_tir::sha256`). The key never uses a
randomly seeded `std` hasher, so it is identical across runs, processes and
machines, and any content or length change produces a different key; a file is
re-analysed when its fingerprint changes and disappears from the index when it is
no longer found. Open-document analyses come from the same `DocumentStore` cache
that `didChange` invalidates. Unopened workspace files are indexed without the
typed overlay; open documents are analysed with it.

## 7. Determinism and failure behaviour

- Every result orders symbols, candidates, references and workspace entries
  deterministically; repeated requests on unchanged documents return equal JSON.
  The conformance suite sends pipelined and repeated requests and compares results
  (cases C21, C33, C34).
- Analysis and workspace caches never change the answer for a given text. The
  workspace cache key is deterministic (algorithm version, UTF-8 byte length and
  in-tree SHA-256 digest), so identical text always maps to the same key and a
  same-length content edit always re-analyses.
- A malformed request never panics the server: wrong, missing or non-integer
  positions and URIs return `-32602`; unreadable documents return `null` or an empty
  result; a body deeper than the 256-level JSON nesting bound returns `-32700` with
  `id: null` without overflowing the stack; the next request is still answered
  (case C36).
- Workspace discovery is confined to the canonical configured roots: symlinks
  inside a root are skipped and cannot pull files from outside the workspace into
  the index, and per-request directory, file, per-file-byte and total-byte budgets
  bound the work and memory a single `workspace/symbol` request can cause (cases
  C37 and C38).
- Standard output carries only protocol frames; the existing standard-error log
  lines for document-sync anomalies are unchanged.
- A server-level failure (frame error, I/O error or write error) logs to standard
  error and exits with code 1; the only clean exit through the protocol is `exit`
  after `shutdown`.

## 8. Conformance and recorded evidence

Commands run from the repository root (cargo is not on the default non-login
`PATH`; `~/.cargo/bin` is prepended):

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --manifest-path compiler/Cargo.toml -p themis-lsp
cargo test --manifest-path compiler/Cargo.toml -p themis-lsp
python3 tests/lsp/run_lsp_suite.py
```

The independent black-box suite
([`tests/lsp/run_lsp_suite.py`](../../tests/lsp/run_lsp_suite.py)) spawns the real
`themis-lsp` binary and speaks JSON-RPC 2.0 over its standard-input and
standard-output pipes with a hand-written `Content-Length` framer. It compares
published diagnostics with `themis-check --json` on the same file under the section
6.2 mapping and checks document symbols against `themis-parse --json` symbols. The
runner rebuilds `themis-lsp`, `themis-check` and `themis-parse` when a binary is
missing or older than the crate sources it depends on. It uses Python 3 standard
library only and temporary fixture files outside the repository.

Recorded results (see [`tests/lsp/RESULTS.md`](../../tests/lsp/RESULTS.md) and
[`tests/lsp/RESULTS.json`](../../tests/lsp/RESULTS.json)):

- `cargo fmt --manifest-path compiler/Cargo.toml -p themis-lsp -- --check`: clean.
- `cargo test --manifest-path compiler/Cargo.toml -p themis-lsp`: 71 tests passed,
  0 failed (20 unit tests, 13 diagnostics, 13 lifecycle, 8 navigation, 9 parity,
  8 transport, 0 doc-tests).
- `python3 tests/lsp/run_lsp_suite.py`: `ALL 38 CASES PASS` (C01-C24 preserved,
  C25-C38 new; 0 diagnostic spec deviations). Two consecutive runs produced
  byte-identical `RESULTS.json` and `RESULTS.md`.

Case coverage (mapping in [`tests/lsp/README.md`](../../tests/lsp/README.md) and
[`tests/lsp/FEATURE-MAP.md`](../../tests/lsp/FEATURE-MAP.md)):

| Cases | Checks |
|---|---|
| C01-C24 | Preserved V0 contract: initialize capabilities and server info, initialized silence, didOpen/didChange/didClose diagnostics, error codes `-32700`, `-32600`, `-32002`, `-32601`, Content-Length framing and pipelining, diagnostic projection and parity, independent documents, empty and non-ASCII text, percent-encoded URI, stable multi-error ordering, and strict-JSON float rejection. |
| C25 | Initialize advertises completion, definition, references, documentSymbol, hover and workspace symbol providers, and UTF-16 position encoding. |
| C26 | `documentSymbol` hierarchy, kinds, UTF-16 ranges and parity with `themis-parse --json`; empty document returns `[]`. |
| C27 | Completion scope, prefix filtering, member fields after `.`, builtins, keywords, item kinds and deterministic ordering. |
| C28 | Definition for fn, local, field, record type, const, enum variant, trait (via `impl` header) and capability (via `grant`), plus null cases. |
| C29 | References with and without the declaration for fn, local, field, parameter, variant, trait, pattern binding and impl-method parameter; builtin text matches; null and empty cases. |
| C30 | Hover for fn signature and symbol id, typed local, field, const, parameter, variant, typed pattern binding and builtin; null cases. |
| C31 | UTF-16 mapping across non-BMP characters for definition, hover, references and completion; navigation ranges use UTF-16 while diagnostics keep the section 6.2 projection. |
| C32 | Tolerant parsing of incomplete and truncated source for documentSymbol, scoped completion, definition, hover and references. |
| C33 | `workspace/symbol` with `rootUri`: recursive indexing, nested file, `target/` skipped, unsaved `didOpen` overlay visible, query filters, container names, UTF-16 ranges and deterministic ordering. |
| C34 | Full-sync `didChange` reindexes symbols and invalidates the analysis cache. |
| C35 | Invalid params `-32602`, missing files returning `null`, default `includeDeclaration`, `workspace/symbol` without params, open-document-only workspace symbols, and shutdown/exit after navigation requests. |
| C36 | Deep JSON nesting: a 200-deep array parses and returns `-32600`; a 300-deep array and a valid frame with a 30000-deep `[` body return `-32700` with `id: null`; the process stays alive, answers later requests, keeps the float rejection of C23, shuts down and exits 0 without a stack overflow. |
| C37 | Workspace symlink containment: a symlinked directory, a symlinked file and a nested symlink under a symlinked configured root never expose an outside `.themis` file or module; real in-root symbols stay indexed; a configured root that is itself a symlink is followed. |
| C38 | Workspace budgets: 16 one-MiB files are indexed and the 17th is excluded by the 16 MiB total-bytes budget; a file over 1 MiB is skipped; budget-limited results are ordered and deterministic across calls. |

The suite records 38 cases, 38 passed, 0 failed and 0 spec alignment deviations.
It does not establish full LSP 3.17 conformance; only the methods, message shapes and
limits in this document are claimed.

## 9. Implementation layout

| File | Role |
|---|---|
| `compiler/crates/lsp/src/position.rs` | UTF-16 `LineIndex`, position and offset mapping, LSP range projection |
| `compiler/crates/lsp/src/tokens.rs` | Lexer-backed token list, identifier classification, keyword and builtin tables, signature normalization |
| `compiler/crates/lsp/src/analysis.rs` | `DocumentAnalysis`: compiler symbols, AST-derived extents and signatures, typed overlay, pattern bindings, lexical resolution, occurrences, completion candidates |
| `compiler/crates/lsp/src/tolerant.rs` | Declaration scanner for source the parser rejects |
| `compiler/crates/lsp/src/features.rs` | JSON shapes for completion, definition, references, documentSymbol and hover |
| `compiler/crates/lsp/src/workspace.rs` | Workspace root walk, per-file cache keyed by a versioned SHA-256+length fingerprint, `workspace/symbol` |
| `compiler/crates/lsp/src/json.rs` | Small `themis_tir::Value` constructors |
| `compiler/crates/lsp/src/document.rs` | Open-document store and cached analyses, invalidated on `didOpen`, `didChange` and `didClose` |
| `compiler/crates/lsp/src/lifecycle.rs` | Capability advertisement, workspace roots from `initialize`, request dispatch |
| `compiler/crates/lsp/src/transport.rs` | `Content-Length` framing, strict JSON body parsing and canonical response writing |
| `compiler/crates/lsp/src/diagnostics.rs` | Inherited section 6.2 diagnostic projection and `publishDiagnostics` notification |

## 10. Limitations and out of scope

1. **Diagnostics remain on the section 6.2 byte-column projection.** The registry
   assumes ASCII source; navigation ranges are UTF-16. Non-ASCII documents therefore
   publish diagnostic ranges that can differ from the UTF-16 ranges of the same
   tokens (section 3.3).
2. **Lexical, not type-directed resolution.** Shadowing is closest-preceding within
   the function; block-exit scopes are approximated; same-named variants or fields
   need the base type head, typed record fields, or a unique-field fallback.
3. **References are document-local.** There is no cross-file definition or reference
   resolution through module ids or `load`; `workspace/symbol` is the cross-file
   surface.
4. **Tolerant source is syntactic.** No inferred types, no pattern bindings, no
   recovery for declaration forms outside the tolerant scanner; block extents from
   unmatched `do`/`end` end at EOF, and header-only fragments end at the logical
   line.
5. **Not indexed as navigation targets:** scope, task and region names, cancel
   tokens, checkpoint tokens, record-pattern field labels, effect declarations
   (recovered only as a tolerant item boundary), and type parameters in lifetime
   brackets `[region r]` (the compiler symbol table excludes them too).
6. **Workspace scope:** roots are fixed at `initialize`; no
   `workspace/didChangeWorkspaceFolders`; no file watching (changes are picked up on
   the next `workspace/symbol` request by its stable text fingerprint: algorithm
   version, UTF-8 byte length and SHA-256 digest). Symlinks inside a root
   are skipped; a configured root may itself be a symlink and is canonicalized.
   Containment is checked at discovery and again before each read; a local attacker
   able to replace a path between the check and the open is outside the threat model,
   and explicitly opened documents outside the roots are included by design.
   Per-request caps are listed in section 6.7: 2000 files, 4096 directories, 1 MiB
   per file, 16 MiB total text bytes across roots and overlays, 512 results; files
   over 1 MiB are skipped for workspace indexing, and unopened request documents
   over 4 MiB are not read. An unopened `file:` URI supplied directly to a
   `textDocument/*` request is a trusted-editor request and is not required to lie
   under a configured workspace root; the root-containment and symlink-skipping
   policy applies to `workspace/symbol` discovery.
7. **Incremental sync is unsupported.** `didChange` with a `range` is logged and
   skipped as in V0; clients must use full-text changes
   (`textDocumentSync = 1`).
8. **Completion is not semantic-insight based.** There is no type-directed member
   completion on arbitrary expressions, no snippet or auto-import edits, no
   `completionItem/resolve`, and member context is signalled only by a `.` before
   the cursor prefix.
9. **Builtin table duplication.** The seventeen builtin names and signatures and
   the keyword list are mirrored from the lexer and typeck private tables; they must
   be updated when those tables change. A unit test pins the keyword count (125) and
   checks builtin uniqueness.
10. **Strict JSON transport profile.** Requests with float numbers, duplicate keys
    or array/object nesting deeper than 256 levels (`parse_json_strict`'s
    `MAX_DEPTH`) are rejected as `-32700` with `id: null`; clients that need those
    shapes are not supported (cases C23 and C36).
11. **No post-shutdown request gating.** Requests other than `exit` after `shutdown`
    are still dispatched by the normal rules; this differs from strict LSP shutdown
    semantics and is deferred.
12. **No additional LSP features.** Semantic tokens, code actions, formatting,
    rename, signature help, folding ranges, inlay hints, diagnostics pull
    (`textDocument/diagnostic`), workspace file operations and multi-root changes are
    not implemented. The server does not claim compliance with LSP 3.17 beyond the
    advertised subset.
13. **No cross-file module graph.** Document symbols, completion and references are
    single-document analyses; workspace symbol indexing reads files independently and
    does not resolve `load` paths or module ids.

## 11. Versioning and revision history

### 11.1 Version fields

| Field | Value |
|---|---|
| Document ID | `THEMIS-LSP-001` |
| Artifact version | `0.1.0` |
| Server `serverInfo` version | `0.0.1` |
| Transport | JSON-RPC 2.0 over stdio, `Content-Length` framing, strict JSON body |
| Position encoding | UTF-16 for navigation ranges; diagnostics on the section 6.2 projection |
| Methods | `initialize`, `initialized`, `shutdown`, `exit`, `textDocument/didOpen`, `textDocument/didChange`, `textDocument/didClose`, `textDocument/completion`, `textDocument/definition`, `textDocument/references`, `textDocument/documentSymbol`, `textDocument/hover`, `workspace/symbol` |
| Server-to-client notification | `textDocument/publishDiagnostics` |
| Design record | [`docs/design/lsp-symbols.md`](../../docs/design/lsp-symbols.md) |
| Diagnostic projection owner | [THEMIS-DIAG-REG-001 section 6.2](../diagnostics/themis-diagnostics-registry.md) |
| Conformance suite | [`tests/lsp`](../../tests/lsp) (38 cases, C01-C38) |

### 11.2 Bump rules

- Changing a method name, a result shape, a JSON-RPC error code or message, a
  capability key, a workspace root rule, a limit in sections 1.2, 1.4, 2, 6 or 7, or
  the UTF-16 mapping rules bumps this artifact's version and requires updated
  conformance evidence.
- Adding a new editor method, a new symbol kind mapping, a new completion group or
  a new transport encoding is an additive change that bumps the minor version of
  this artifact and requires new cases in `tests/lsp`.
- Changing the diagnostic projection requires a change to THEMIS-DIAG-REG-001 and
  a new version of that registry; this artifact follows it.
- Changing the compiler symbol list or `themis-parse --json` shape requires
  re-checking the parity contract (section 6.2) and the corresponding parity tests.

### 11.3 Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.1.0 | 1 January 2027 | Initial publication of THEMIS-LSP-001: UTF-16 position mapping; compiler and tolerant symbol model; lexical name resolution; completion, definition, references, documentSymbol, hover and workspace/symbol; workspace root indexing with open-document overlay and cache invalidation keyed by a stable versioned SHA-256+length fingerprint; workspace symlink containment, canonical root checks and 16 MiB total-bytes budget; strict JSON transport limits including the 256-level nesting bound and lifecycle errors; recorded limits; conformance evidence for C01-C38 and the 71 Rust tests. | THEMIS-LSP-001 |
