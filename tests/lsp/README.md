# themis-lsp conformance suite

Independent black-box test suite for the `themis-lsp` binary. The runner
spawns the server as a real editor would, speaks JSON-RPC 2.0 over its stdio
pipes with a hand-written `Content-Length` framer, and compares published
diagnostics with `themis-check --json` on the same file (mapping per
`spec/diagnostics/themis-diagnostics-registry.md` section 6.2). It exercises
the editor features added on top of diagnostics: `textDocument/completion`,
`textDocument/definition`, `textDocument/references`,
`textDocument/documentSymbol`, `textDocument/hover` and `workspace/symbol`,
including UTF-16 positions across surrogate pairs and tolerant parsing of
incomplete source. Document-symbol parity is checked against
`themis-parse --json` symbols. Security regressions cover deep JSON nesting
(the 256-level parser bound), workspace symlink containment and the workspace
total-bytes budget.

## Run

```sh
python3 tests/lsp/run_lsp_suite.py
```

No third-party packages, no network. Python 3 standard library only. The
runner builds `compiler/target/debug/themis-lsp`,
`compiler/target/debug/themis-check` and `compiler/target/debug/themis-parse`
with `cargo build` when a binary is missing or older than the crate sources it
depends on (in-workspace `.rs`/`.toml` files); cargo is looked up on `PATH`
and then in `~/.cargo/bin`. Temporary fixture files are created in a fresh
temporary directory outside the repository and removed when the run ends.

Each case has a bounded frame timeout of 3 seconds and negative "no frame"
checks wait 2 seconds (one cross-uri leak check waits 1 second). A passing run
prints one line per case and `ALL N CASES PASS`; any failure prints
`N/M CASES PASS, K FAILED` and exits 1.

## Files

```text
tests/lsp/run_lsp_suite.py   runner and stdlib JSON-RPC client
tests/lsp/RESULTS.json       per-case checks, notes, spec deviations
tests/lsp/RESULTS.md         recorded run summary and case table
tests/lsp/FEATURE-MAP.md     V0 contract lines mapped to case ids
tests/lsp/README.md          this file
```

`RESULTS.json` and `RESULTS.md` are deterministic: no timestamps, durations,
random paths, or process ids. Two consecutive runs produce byte-identical
files.

## Cases

38 cases, C01-C38. C01-C24 (unchanged) cover initialize/initialized,
shutdown/exit, request and notification errors, Content-Length framing and
pipelining, document sync didOpen/didChange/didClose, diagnostic projection
and parity, two independent documents, empty and non-ASCII text, a
percent-encoded space uri, a multi-error document with stable ordering, and
known parser limits. C25-C38 cover:

- C25: initialize advertises the six editor providers and UTF-16 encoding.
- C26: `documentSymbol` hierarchy, kinds, UTF-16 ranges and compiler symbol
  parity (ids, names, order, parents, selection ranges) with
  `themis-parse --json`; empty document returns `[]`.
- C27: completion scope, prefix filtering, member fields after `.`, builtins,
  keywords, item kinds and deterministic ordering.
- C28: definition for fn, local, field, record type, const, enum variant,
  trait (via `impl` header) and capability (via `grant`), plus null cases.
- C29: references with/without declaration for fn, local, field, parameter,
  variant, trait, pattern binding and impl-method parameter; builtin text
  matches; null/empty cases.
- C30: hover for fn signature + symbol id, typed local, field, const,
  parameter, variant, typed pattern binding and builtin; null cases.
- C31: UTF-16 mapping across non-BMP characters for definition, hover,
  references and a completion position after two surrogate pairs.
- C32: tolerant parsing of incomplete and truncated source for
  documentSymbol, scoped completion, definition, hover and references.
- C33: `workspace/symbol` with `rootUri`: recursive indexing, nested file,
  `target/` skipped, unsaved `didOpen` overlay visible, query filters,
  container names, UTF-16 ranges, deterministic ordering.
- C34: full-sync `didChange` reindexes symbols and invalidates the analysis
  cache.
- C35: invalid params `-32602`, missing files return `null`/`[]`, default
  `includeDeclaration`, open-document-only workspace symbols, and
  shutdown/exit after navigation requests.
- C36: deep JSON nesting. A 200-deep array (within the 256-level limit of
  `themis_tir::parse_json_strict`) parses and returns `-32600`; a 300-deep
  array and a valid `Content-Length` frame whose body is 30000 opening
  brackets return `-32700` with `id: null`; the process stays alive, answers
  a later request, keeps the float rejection of C23, shuts down and exits 0
  without a stack overflow.
- C37: workspace symlink containment. The fixture root contains a symlinked
  directory and a symlinked file that point at an outside `.themis` file; the
  outside function and module must never be indexed or returned, while real
  in-root symbols stay indexed. A configured root that is itself a symlink is
  followed and canonicalized, and symlinks nested under it are still skipped.
- C38: workspace budgets. Seventeen one-MiB files are created; the 16 MiB
  total-bytes budget indexes the first sixteen and excludes the seventeenth,
  deterministically ordered and repeatable; a file over the 1 MiB per-file cap
  is skipped without being read or parsed.

See `tests/lsp/FEATURE-MAP.md` for the contract-to-case mapping and
`docs/design/lsp-symbols.md` for the symbol model and method contracts.

## Known limitations

Observed and locked by this suite:

- Strict JSON parsing: a JSON body with a float number (for example
  `{"jsonrpc":"2.0","id":1.5,"method":"shutdown"}`) or with duplicate keys is
  rejected by `themis_tir::parse_json_strict`, so the server returns error
  `-32700` with `id: null` and stays alive. Source:
  `compiler/crates/lsp/src/transport.rs:118`. Case C23 locks this behavior.
  The strict parser also enforces `MAX_DEPTH = 256` array/object nesting
  levels: a 300-deep array and a frame with a 30000-deep `[` body return
  `-32700` with `id: null` and the server survives (case C36); a 200-deep
  array still parses and is rejected as `-32600`. An editor that sends
  non-integer ids, float fields or bodies nested more than 256 levels hits
  this limit; fixing it requires a parser change, not a test change.
- A frame without a `Content-Length` header terminates the server with exit
  code 1 and stderr `themis-lsp: frame error: missing Content-Length header`
  (it does not hang and does not emit a `-32700` response). Case C16 locks
  this behavior.
- Diagnostics keep the section 6.2 projection (zero-based span columns, which
  the registry defines for ASCII-only source); they are not remapped to UTF-16
  for non-ASCII text. C11 only checks the publish envelope and projection.
  Navigation ranges (`documentSymbol`, `definition`, `references`, `hover`,
  `workspace/symbol`, member/completion positions) are UTF-16; C31 locks that
  on a document with a non-ASCII word (`h` + U+00E9 + `llo`) and non-BMP emoji
  where the byte column differs from the UTF-16 column by 2.
- Name resolution for definition/references/hover is lexical, not
  type-directed. Locals resolve to the closest preceding declaration in the
  enclosing function (block-exit shadowing is approximated); same-named
  variants/fields resolve through the declared base type head, typed record
  fields, or a unique-field fallback. References are document-local; there is
  no cross-file identity through module ids or `load`. Scope/task/region
  names, cancel/checkpoint tokens and record-pattern field labels are not
  declaration targets. Pattern bindings are scoped to their match arm.
- Tolerant recovery (documents the parser rejects) is syntactic: it recovers
  declarations for documentSymbol and lexical resolution, but has no inferred
  types and does not recover pattern bindings. Unmatched `do` blocks end at
  EOF; header-only fragments end at the logical line.
- Workspace roots are taken from `initialize` only (`rootUri`, `rootPath`,
  `workspaceFolders`); `workspace/didChangeWorkspaceFolders` is not handled.
  The walk skips hidden directories and `target`/`node_modules`/`.git`/`.hg`,
  and never follows symlinks inside a root (directory or file); a configured
  root may itself be a symlink and is canonicalized. Every candidate file
  must canonicalize under a canonical root at discovery and again before it
  is read, and a canonical path is indexed at most once. Hard links are
  ordinary directory entries and are indexed like regular files; the policy
  targets symlinks. One request caps at
  2000 files, 4096 directories, 1 MiB per file, 16 MiB total text bytes
  across roots and open-document overlays, and 512 results; disk files are
  metadata-checked and read through a capped reader before parsing. File
  changes are noticed on the next `workspace/symbol` request by text
  fingerprint (no file watching). Containment is checked before the open; a
  local attacker able to replace a path between check and open is outside the
  threat model, and explicitly opened documents outside the roots are
  included by design. Cases C37 and C38 lock the symlink policy and budgets.
- Incremental `didChange` (with `range`) is still logged and skipped; clients
  must send full text (`textDocumentSync = 1`).
- The completion keyword table (125 entries) and the 17 builtin
  names/signatures are mirrored from the lexer and typeck private tables; a
  unit test pins the keyword count and builtin uniqueness.

Observed manually, not asserted as contract cases:

- A header line that is not valid UTF-8 terminates the server with exit code
  1 and stderr `themis-lsp: frame error: headers exceed size limit`. The
  source variant is named `HeaderTooLong`; the label is only a name, the
  trigger here is the failed UTF-8 header decode in
  `compiler/crates/lsp/src/transport.rs:88`.
- A `shutdown` notification without an `id` sent before `initialize` still
  sets the shutdown flag, so a following `exit` exits with code 0.
- `didClose` publishes the last opened document version (or null when the uri
  was not open); the contract only requires the empty diagnostics array, so
  C08 records the observed version without failing on it.
