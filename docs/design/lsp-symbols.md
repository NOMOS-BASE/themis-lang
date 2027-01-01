# themis-lsp symbol index, completion and navigation

Status: design record for the editor features added to the `themis-lsp` crate on
top of the diagnostics-only V0 server (LSP-1). It describes the symbol model,
position mapping, name resolution, the tolerant scanner for incomplete source,
the JSON shapes of each method, and the observed limits. It creates no
normative language rule and does not change diagnostics.

## 1. Scope

The server keeps every V0 behaviour: JSON-RPC 2.0 over stdio with
`Content-Length` framing, `textDocumentSync = 1` (full sync),
`textDocument/publishDiagnostics` with the section 6.2 projection, the same
lifecycle errors, and stdout reserved for protocol messages. On top of that it
serves six editor requests:

| Method | Result |
|---|---|
| `textDocument/completion` | `CompletionList` (`isIncomplete: false`) |
| `textDocument/definition` | one `Location` or `null` |
| `textDocument/references` | `Location[]` or `null` |
| `textDocument/documentSymbol` | `DocumentSymbol[]` or `null` |
| `textDocument/hover` | `Hover` or `null` |
| `workspace/symbol` | `SymbolInformation[]` |

Requests after `initialize` only; before `initialize` they receive `-32002`
like every other request. A notification form of these methods is ignored.
Missing or ill-typed parameters return `-32602` `Invalid params`. An open
document is analysed from its in-memory text; a `file:` URI that is not open is
read from disk (up to 4 MiB) so unopened workspace files can still be
inspected. A URI that cannot be read yields `null` (or `[]` for
`workspace/symbol`) without terminating the server.

No external dependency is added. The crate still uses only in-workspace path
crates (`themis-lexer`, `themis-parser`, `themis-tir`, `themis-typeck`), and
every `.rs` file keeps the SPDX header and `#![forbid(unsafe_code)]`.

## 2. Source layout

| File | Role |
|---|---|
| `compiler/crates/lsp/src/position.rs` | UTF-16 `LineIndex`, position/offset mapping, LSP range projection |
| `compiler/crates/lsp/src/tokens.rs` | lexer-backed token list, identifier classification, keyword and builtin tables, signature normalization |
| `compiler/crates/lsp/src/analysis.rs` | `DocumentAnalysis`: compiler symbols, AST-derived extents/signatures, typed overlay, pattern bindings, lexical resolution, occurrences, completion candidates |
| `compiler/crates/lsp/src/tolerant.rs` | declaration scanner for source the parser rejects |
| `compiler/crates/lsp/src/features.rs` | JSON shapes for completion, definition, references, documentSymbol, hover |
| `compiler/crates/lsp/src/workspace.rs` | workspace root walk with symlink containment and per-request budgets, per-file cache keyed by a versioned SHA-256+length fingerprint, `workspace/symbol` |
| `compiler/crates/lsp/src/json.rs` | small `themis_tir::Value` constructors |
| `compiler/crates/lsp/src/document.rs` | open-document store and cached analyses (invalidated on `didOpen`/`didChange`/`didClose`) |
| `compiler/crates/lsp/src/lifecycle.rs` | capability advertisement, workspace roots from `initialize`, request dispatch |

## 3. UTF-16 position mapping

LSP 3.17 positions are zero-based `{line, character}` pairs whose `character`
counts UTF-16 code units from the start of the line (the default `utf-16`
encoding; the server also advertises `capabilities.positionEncoding =
"utf-16"`). Compiler spans are one-based columns counted in bytes, and the
lexer records byte offsets.

`LineIndex` stores line-start byte offsets and maps:

- `offset_to_position(text, offset)`: byte offset to `{line, character}`.
  Offsets inside a line terminator (`\n`, or `\r` of CRLF) clamp to the end of
  that line's content; offsets past the end of the text clamp to the end of the
  last line. A character outside the BMP contributes two UTF-16 units.
- `position_to_offset(text, line, character)`: `{line, character}` to byte
  offset. A character offset inside a surrogate pair (or past the line end)
  clamps to the start of the character it falls in; out-of-range lines clamp
  to the last line.

All ranges produced by the six new methods are UTF-16 ranges computed from the
byte offsets recorded by the lexer/AST. They do not use the one-based byte
columns carried by `Span`.

**Diagnostics are deliberately excluded.** `publishDiagnostics` keeps the V0
projection defined by `spec/diagnostics/themis-diagnostics-registry.md` section
6.2: `range` is the zero-based projection of the one-based span columns, and
`data.span` carries the original span. The registry states that source is
ASCII-only, so byte and character columns coincide there; the V0 suite locks
parity with `themis-check --json` on that projection (C04, C05, C22, C24, and
the projection check in C11). Routing diagnostics through UTF-16 mapping would
break that recorded contract. For non-ASCII source the two families of ranges
therefore differ from each other; this is a known inherited limit, recorded in
`tests/lsp/README.md`.

## 4. Symbol model

`DocumentAnalysis` holds, per document:

- `symbols: Vec<SymbolEntry>` in declaration order, each with `name`,
  compiler `kind` string, `detail` (normalized signature/declaration text),
  `name_range` (also the document-symbol selection range), `full_range` (the
  declaration extent), `parent`/`children`, optional workspace-unique
  `symbol_id`, optional declared type head, and optional structural record
  fields.
- `bindings: Vec<BindingEntry>` for pattern-bound names (`match` arms). These
  are not document symbols, matching `collect_symbols`, which excludes pattern
  bindings; they are still hover/definition/references/completion targets
  within their arm.
- `tokens: Vec<Tok>` (lexer tokens without comments/newlines) used for cursor
  lookups, occurrence scanning and tolerant recovery.

### 4.1 Compiler origin (document parses cleanly)

When `themis_parser::parse_module` succeeds, the symbol list is exactly
`themis_parser::collect_symbols(&module)`: the same ids, kinds, names, spans,
parent links and order. That includes module items inside `export` and
`low_level` wrappers, trait signature functions, impl methods, generic
parameters, parameters, record fields, enum variants and `let` locals collected
through nested `scope`/`task`/`region` bodies. The analysis then walks the AST
to attach:

- `full_range`: declaration span (`FnDecl.span`, `RecordDecl.span`, field span,
  parameter span, ...; the module span for the root; the `let` statement span
  for a local);
- `detail`: whitespace-collapsed source slice of the declaration header or
  fragment (for example `fn combine (a: Int, b: Int) -> Int effects none`,
  `record point { x: Int, y: Int }`, `x: Int`, `const limit: Int`), capped at
  240 characters;
- `type_name`: declared type head for locals, parameters, fields and constants
  (`point`, `Int`, ...), peeling `borrow`/`linear`/`atomic`/array/slice
  wrappers, used to resolve member access.

When the parsed document also type checks cleanly, `themis_typeck::check_module_typed`
(the public typed model) is consulted for editor enrichment only:

- an unannotated `let` gains its inferred type in `detail` (`let z: Int`);
  annotated bindings keep the source annotation text;
- pattern-bound names gain typed `detail` (`let v: Int`);
- typed `Ty::Record` values and parameters carry their structural field list
  (`record_fields`) so member completion works for record values even when the
  annotation names a type alias/record or is absent.

The typed model is `None` whenever type checking produced any diagnostic, so
the AST/token information remains the fallback for documents with type errors.
The symbol list itself never depends on the typed model.

### 4.2 Tolerant origin (parser rejects the document)

When `parse_module` fails (syntax error, missing `end` or `)`, lexical
diagnostics such as non-ASCII characters, truncated EOF), `tolerant.rs` scans
the lexer token stream. The lexer still emits surrounding tokens after a
diagnostic, which makes this recovery possible. The scanner:

- pairs every `do` with its matching `end` (a block with no `end` ends at EOF);
- treats `module`, `trait`, `impl`, `low_level` and block `fn` headers as
  containers; a `fn` inside a trait is a signature (no `do`) and other `fn`
  tokens open a function body;
- emits the same hierarchy as the compiler symbol list: module, module items
  (through `export` and `low_level` wrappers), records with generic parameters
  and comma-separated fields, enums with variants, traits with signatures,
  impls with generic parameters and methods, generic parameters, parameters
  (name before the first depth-zero `:`, or the first non-modifier name while a
  parameter is still being typed), and `let` locals (name after optional
  `mut`);
- derives `full_range` from the matching `end`/`}` or the logical line for
  header-only and statement fragments, and `detail` from the collapsed source
  slice;
- marks every recovered symbol `symbol_id = None` and
  `data.origin = "tolerant"`.

Tolerant recovery is syntactic. It does not build types, has no typed overlay,
and does not recover pattern bindings inside a document the parser rejects.
Items outside the recovered grammar (for example a declaration form the
scanner does not recognise) are skipped; the document-symbol hierarchy stays
valid for the declarations it does recover.

## 5. Name resolution for definition, references and hover

Resolution is lexical over the analysis, in this order:

1. **Declaration name.** The token is a symbol's name span, or a pattern
   binding's name span. Two special cases:
   - the trait name in `impl TRAIT for T` is both the `impl` symbol's name and
     a reference to the trait. Resolution prefers the `trait` declaration of
     that name (the `impl` symbol itself when no trait declaration exists);
   - the capability in `grant CAP at ...` resolves to the `capability`
     declaration of that name when one exists, otherwise to the grant symbol.
2. **Pattern bindings.** A token equal to a binding name and inside that
   binding's match-arm range resolves to the binding; the innermost arm wins.
3. **Member access.** When the previous token is `.`, the base is the dotted
   identifier chain ending before the dot. The chain is resolved left to right:
   the first identifier by this same resolver, each following member through
   the declared type head/structural record fields of the previous target.
   A field resolves to the record field (or enum variant when the type head is
   an enum); when the base cannot be resolved, a field name that occurs in
   exactly one record of the document is used as a fallback.
4. **Enclosing function scope.** The smallest `fn` full range containing the
   token contributes its generic parameters, parameters and locals. A local is
   visible only at or after its declaration name; the candidate with the
   greatest start offset wins (closest preceding declaration).
5. **Enclosing declaration generics.** Generic parameters of the innermost
   enclosing `impl`, `trait`, `record` or `enum` (`impl [t] codec for t`,
   trait signatures using the trait's `[t]`).
6. **Module-level lookup**, in priority order: module-level `fn`; `const`;
   enum `variant`; `capability`; `record`; `enum`; `trait`; impl methods;
   trait signature functions; then the module symbol by name.

This is not a type-directed checker. Limits, all recorded in
`tests/lsp/README.md`:

- locals are resolved by closest preceding declaration in the enclosing
  function; block-exit visibility and shadowing after a nested block ends are
  approximated rather than tracked per block;
- same-named variants from different enums (or same-named members on different
  record shapes) resolve to the first candidate unless the base type head or a
  unique field disambiguates;
- record-pattern field labels, scope/task/region names, cancel tokens and
  `checkpoint` tokens are not declaration targets;
- references are document-local; cross-file identity is not inferred from
  module ids or `load` paths. `workspace/symbol` is the cross-file surface;
- builtin function names have no declaration: hover shows the mirrored
  builtin signature and references match name tokens by text.

`themis_typeck` keeps its builtin lookup table private, so `tokens.rs` mirrors
the seventeen predeclared names and their display signatures for
completion/hover only. The keyword table for completion mirrors the lexer's
closed keyword allowlist (125 entries after the v1.2 syntax extension); the
legacy keyword identifiers accepted by the parser (`arena`, `task`,
`timeout`, `seconds`, `audit`) are treated as name tokens.

## 6. Method contracts

### 6.1 `initialize`

The result keeps `capabilities.textDocumentSync = 1` and
`serverInfo = {name: "themis-lsp", version: "0.0.1"}`, and adds:

```json
"completionProvider": {"triggerCharacters": [".", ":"], "resolveProvider": false},
"definitionProvider": true,
"referencesProvider": true,
"documentSymbolProvider": true,
"hoverProvider": true,
"workspaceSymbolProvider": true,
"positionEncoding": "utf-16"
```

`params.rootUri`, `params.rootPath`, and every `params.workspaceFolders[].uri`
that decodes to a `file:` path become workspace roots (deduplicated, in that
order). Roots are fixed at `initialize`; `workspace/didChangeWorkspaceFolders`
is not handled.

### 6.2 `textDocument/documentSymbol`

Returns one `DocumentSymbol` tree (roots are the module symbol and any
declarations recovered outside a module). Each node:

- `name`, `detail` (normalized declaration/signature text, never omitted),
  `kind` (LSP `SymbolKind`), `range` (UTF-16 declaration extent),
  `selectionRange` (UTF-16 name range; contained in `range`), `children`
  (always an array), and
  `data: {symbolId: string|null, compilerKind: string, origin: "compiler"|"tolerant"}`.

Kind mapping:

| compiler kind | SymbolKind | number |
|---|---|---|
| `module` | Module | 2 |
| `fn` | Function | 12 |
| `record` | Struct | 23 |
| `enum` | Enum | 10 |
| `trait` | Interface | 11 |
| `impl` | Class | 5 |
| `capability` | Object | 19 |
| `grant` | Property | 7 |
| `const` | Constant | 14 |
| `generic_param` | TypeParameter | 26 |
| `param` | Variable | 13 |
| `field` | Field | 8 |
| `variant` | EnumMember | 22 |
| `local` | Variable | 13 |

On a cleanly parsed document, flattening the tree in pre-order reproduces
`themis-parse --json` symbols exactly: same `symbolId` order, `name`, compiler
kind (`data.compilerKind`), parent links by id, and `selectionRange` equal to
the UTF-16 projection of the compiler symbol span. `themis-parse --json` is
used as the independent black-box oracle in case C26. An empty document
returns `[]`.

### 6.3 `textDocument/completion`

Returns `{isIncomplete: false, items: CompletionItem[]}` for the UTF-16
position. The identifier prefix is the run of `[A-Za-z0-9_]` immediately
before the cursor.

**Member context** (the non-whitespace byte before the prefix is `.`): only
the fields of the base's record type are returned, in declaration order,
filtered by the prefix. The base may be a dotted identifier chain; `p ->`
type head from the declaration, typed `record_fields` when the document
cleaned, or the unique-field fallback. When the base cannot be resolved the
list is empty. Items are `CompletionItemKind` 5 (Field) with `detail` of the
form `x: Int`.

**Otherwise** candidates come from four priority groups:

0. locals, parameters, generic parameters and in-scope pattern bindings of
   the enclosing function (locals only at or after their declaration);
1. module-level declarations (module, module-level `fn`, record, enum, trait,
   capability, const) and all enum variants;
2. the seventeen builtin functions, with their signature as `detail`;
3. the 125 keywords.

Labels are deduplicated with the lowest priority group winning. Filtering is a
case-insensitive prefix match on the label. Items are sorted by
`(priority, label)` and carry `label`, `kind`, `detail`, `sortText` =
`"<priority><label>"`, `filterText`, and `insertText`. At most 512 items are
returned. The result is deterministic for identical text and position.

Completion item kinds used: module 9, function/builtin 3, record 22, enum 13,
trait 8, impl 7, capability 7, grant 12, const 21, generic parameter 25,
parameter/local 6, field 5, variant 20, keyword 14.

### 6.4 `textDocument/definition`

Returns a single `Location` `{uri, range}` whose `range` is the UTF-16 name
range of the declaration resolved for the identifier under (or ending at) the
cursor, or `null` when the position is not on an identifier or the identifier
has no declaration (builtin names, unknown names, keywords, whitespace).

### 6.5 `textDocument/references`

Resolves the identifier under the cursor, then returns `Location[]` for every
name token in the document that resolves to the same target, sorted by byte
offset. `context.includeDeclaration` is honoured when present and defaults to
`true` when the `context` object is absent. The declaration name token is
included only when it is a declaration of the resolved target: for the trait
name in `impl TRAIT`, the trait declaration is included and the `impl` header
token counts as a use; the `grant` capability token counts as a use of the
capability declaration. `null` when the cursor is not on an identifier; `[]`
for an identifier that resolves to nothing. For a builtin name, every name
token with that text is returned (there is no declaration to omit).

### 6.6 `textDocument/hover`

Returns `{contents: {kind: "markdown", value}, range}` where `range` is the
UTF-16 range of the identifier token and `value` is:

````text
```themis
<detail>
```

kind: <compiler kind>; symbol: <compiler symbol id>
````

For tolerant symbols and pattern bindings the meta line is `kind: <kind>`
(binding kind is `local`) with no `symbol:`. For builtin names the detail is
the builtin signature and the meta line is `kind: builtin`. `null` when the
cursor is not on an identifier with a declaration or builtin signature. A
local with no annotation shows the type inferred by the typed model when
available (`let z: Int`); annotated locals keep the annotation text.

### 6.7 `workspace/symbol`

`params.query` is a case-insensitive substring over symbol names (an empty or
absent query matches every symbol). Sources:

- every workspace root, walked recursively in sorted order, indexing
  `.themis` files up to 1 MiB; hidden directories and `target`, `node_modules`,
  `.git`, `.hg` are skipped; a root that is itself a `.themis` file is indexed
  when it is at most 1 MiB;
- every open document, whose in-memory text overlays the disk file and which
  is included even outside the roots (the client explicitly opened it).

**Symlink and containment policy.** A symlink encountered inside a configured
root is never followed, whether it points at a directory or at a file; only
real directories and regular files are traversed or indexed. The configured
root itself may be a symlink (an explicitly chosen workspace location): every
root is canonicalized, every candidate file is canonicalized and required to
stay under a canonical root before it is indexed and again immediately before
it is read, and a canonical path is indexed at most once (so a file reachable
through two names is not listed twice). Open documents are the client's
explicit overlay and are not subject to root containment. Case C37 covers a
symlinked directory, a symlinked file and a symlinked configured root; case
C38 covers the budgets. Hard links are ordinary directory entries and are
indexed like any other regular file; this policy targets symlinks.

**Budgets.** One `workspace/symbol` request indexes at most 2000 files, visits
at most 4096 directories, accepts files of at most 1 MiB each and at most
16777216 bytes (16 MiB) of text in total across all roots and open-document
overlays, and returns at most 512 results. Discovery stops adding files when
the file, directory or total-byte budget would be exceeded; candidates are
visited in sorted path order, so the cutoff is deterministic. Each disk file
is size-checked from the opened handle's metadata before allocation and read
through a capped reader (`limit + 1` bytes); a file that exceeds the
remaining budget, grows during the read, or is not valid UTF-8 is skipped
without being parsed. The 17th one-MiB file is excluded by the 16 MiB budget
and a file over 1 MiB is never read or parsed (case C38).

Indexed symbol kinds are all document-symbol declarations except `local`,
`param` and `generic_param` (so module, fn, record, enum, trait, impl,
capability, grant, const, field, variant). Each result is a
`SymbolInformation`: `name`, `kind` (the same mapping as document symbols),
`location: {uri, range}` with the UTF-16 name range, and `containerName` (the
parent declaration's name) when there is a parent.

Results are sorted by `(uri, start byte, name)` and capped at 512 entries.
Parsed analyses are cached per workspace path by a stable deterministic
fingerprint of the text: algorithm version 1, the exact UTF-8 byte length, and
the in-tree SHA-256 digest of the text bytes (`themis_tir::sha256`). The key
never uses a randomly seeded `std` hasher, so it is identical across runs,
processes and machines, and any content or length change produces a different
key; a file is re-analysed when its fingerprint changes and disappears from the
index when it is no longer found. Unit tests pin the digest to RFC 6234
SHA-256 vectors (empty string and `abc`) and check that a same-length content
edit re-analyses while unchanged text reuses the cached entry. Open-document
analyses come from the same `DocumentStore` cache that `didChange` invalidates.

## 7. Determinism and failure behaviour

- Every result orders symbols, candidates, references and workspace entries
  deterministically; repeated requests on unchanged documents return equal
  JSON (the suite sends pipelined/repeated requests and compares results).
- Analysis and workspace caches never change the answer for a given text. The
  workspace cache key is deterministic (algorithm version, UTF-8 byte length
  and in-tree SHA-256 digest), so identical text always maps to the same key
  and a same-length content edit always re-analyses.
- A malformed request never panics the server: wrong/missing/non-integer
  positions return `-32602`, unreadable documents return `null`/`[]`, and a
  body deeper than the 256-level JSON nesting bound returns `-32700` with
  `id: null` without overflowing the stack; the next request is still
  answered (case C36).
- Workspace discovery stays inside the canonical configured roots: symlinks
  inside a root cannot pull in outside files, and directory/file/per-file/
  total-byte budgets bound the work and memory one `workspace/symbol` request
  can cause (cases C37 and C38).
- stdout carries only protocol frames; the existing stderr log lines for
  document-sync anomalies are unchanged.

## 8. Verification

Commands run from the repository root (cargo is not on the default non-login
PATH; `~/.cargo/bin` is prepended):

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --manifest-path compiler/Cargo.toml -p themis-lsp
cargo test --manifest-path compiler/Cargo.toml -p themis-lsp
python3 tests/lsp/run_lsp_suite.py
```

The black-box suite (C01-C24 preserved, C25-C38 added) covers capabilities,
documentSymbol parity with `themis-parse --json`, completion scope/prefix/
member fields, definition, references, hover, UTF-16 mapping across surrogate
pairs, incomplete and truncated source, workspace indexing with an unsaved
overlay, `didChange` reindexing, parameter/lifecycle errors, workspace symlink
containment and budgets, and the deep-JSON nesting regression. Observed
results are recorded in `tests/lsp/RESULTS.json` and `tests/lsp/RESULTS.md`;
the runner rebuilds a stale binary when crate sources are newer than the
binary.

Observed results of the recorded run:

- `cargo fmt --manifest-path compiler/Cargo.toml -p themis-lsp -- --check`:
  clean.
- `cargo test --manifest-path compiler/Cargo.toml -p themis-lsp`: 71 tests
  passed, 0 failed (20 unit tests, 13 diagnostics, 13 lifecycle, 8 navigation,
  9 parity, 8 transport; 0 doc-tests).
- `python3 tests/lsp/run_lsp_suite.py`: `ALL 38 CASES PASS` (C01-C24 preserved,
  C25-C38 new; 0 diagnostic spec deviations). Two consecutive runs produced
  byte-identical `RESULTS.json` and `RESULTS.md`.

## 9. Remaining limits

1. **Diagnostics remain on the section 6.2 byte-column projection** (ASCII
   source assumption of the registry); navigation ranges are UTF-16. Non-ASCII
   documents therefore publish diagnostic ranges that can differ from the
   UTF-16 ranges of the same tokens.
2. **Lexical, not type-directed resolution.** Shadowing is closest-preceding
   within the function; block-exit scopes are approximated; same-named variants
   or fields need the base type head, typed record fields, or a unique field
   fallback.
3. **References are document-local.** There is no cross-file definition or
   reference resolution through module ids or `load`; `workspace/symbol` is
   the cross-file surface.
4. **Tolerant source is syntactic.** No inferred types, no pattern bindings,
   no recovery for declaration forms outside the tolerant scanner; block
   extents from unmatched `do`/`end` end at EOF, and header-only fragments end
   at the logical line.
5. **Not indexed as navigation targets:** scope/task/region names, cancel
   tokens, checkpoint tokens, record-pattern field labels, effect declarations
   (recovered only as a tolerant item boundary), and type parameters in
   lifetime brackets `[region r]` (the compiler symbol table excludes them
   too).
6. **Workspace scope:** roots fixed at `initialize`; no `workspace/didChangeWorkspaceFolders`;
   no file watching (changes are picked up on the next `workspace/symbol`
   request by its stable text fingerprint: algorithm version, UTF-8 byte length
   and SHA-256 digest). Symlinks inside a root are skipped; a
   configured root may itself be a symlink and is canonicalized. Containment
   is checked at discovery and again before each read; a local attacker able
   to replace a path between the check and the open is outside the threat
   model, and explicitly opened documents outside the roots are included by
   design. Per-request caps are listed in section 6.7: 2000 files, 4096
   directories, 1 MiB per file, 16 MiB total text bytes across roots and
   overlays, 512 results; files over 1 MiB are skipped for workspace indexing,
   and unopened request documents over 4 MiB are not read. An unopened `file:`
   URI supplied directly to a `textDocument/*` request is a trusted-editor
   request and is not required to lie under a configured root; root containment
   and symlink skipping apply to `workspace/symbol` discovery.
7. **Incremental sync is still unsupported.** `didChange` with a `range` is
   logged and skipped as in V0; clients must use full-text changes
   (`textDocumentSync = 1`).
8. **Completion is not semantic-insight based:** no type-directed member
   completion on arbitrary expressions, no snippet/auto-import edits, no
   `completionItem/resolve`, and member context is signalled only by a `.`
   before the cursor prefix.
9. **Builtin table duplication:** the seventeen builtin names/signatures and
   the keyword list are mirrored from the lexer/typeck private tables; they
   must be updated when those tables change (a unit test pins the keyword
   count and checks builtin uniqueness).
10. **Strict JSON transport profile:** body parsing uses
    `themis_tir::parse_json_strict`, which rejects floats, duplicate keys and
    array/object nesting deeper than `MAX_DEPTH = 256`. Such bodies return
    `-32700` with `id: null` and the server stays alive (cases C23 and C36).
