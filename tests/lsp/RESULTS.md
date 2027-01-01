# themis-lsp conformance results

## Recorded run

- Command: `python3 tests/lsp/run_lsp_suite.py`
- Server under test: `themis-lsp` version `0.0.1`
- Diagnostic mapping reference: `spec/diagnostics/themis-diagnostics-registry.md` section 6.2
- Editor features under test: completion, definition, references, documentSymbol, hover, workspace/symbol (C25-C38)
- Workspace policy: symlinks inside roots skipped, canonical root containment, 16 MiB total-bytes budget, 1 MiB per-file cap (C37, C38)
- JSON nesting bound: 256 levels in `themis_tir::parse_json_strict`; deeper bodies return -32700 with id null (C36)
- Position encoding for navigation ranges: UTF-16 code units; diagnostics keep the section 6.2 zero-based span projection
- Document symbol parity reference: `themis-parse --json` symbols

## Summary

- Total cases: 38
- Passed: 38
- Failed: 0
- Spec alignment deviations: 0
- Verdict: ALL 38 CASES PASS

## Case results

| Case | Description | Result | Checks | Evidence |
|---|---|---|---|---|
| C01 | initialize capabilities textDocumentSync and serverInfo | PASS | 5/5 | serverInfo={"name":"themis-lsp","version":"0.0.1"} |
| C02 | initialized notification emits no frame | PASS | 2/2 |  |
| C03 | didOpen valid program publishes empty diagnostics with version | PASS | 3/3 |  |
| C04 | didOpen syntax error publishes SYN-* with zero-based range and themis-check parity | PASS | 7/7 | syntax codes=[["SYN-EXPECTED-EXPR", 1]] |
| C05 | didOpen type error publishes TYP-* with range parity | PASS | 5/5 | type codes=[["TYP-MISMATCH", 1]] |
| C06 | didChange fixing source clears diagnostics | PASS | 3/3 |  |
| C07 | didChange introducing error republishes diagnostics | PASS | 3/3 |  |
| C08 | didClose publishes empty array, didChange after didClose is silent | PASS | 5/5 | didClose publish version observed=1 |
| C09 | two open uris stay independent | PASS | 5/5 |  |
| C10 | empty text does not crash and publishes a valid envelope | PASS | 3/3 | empty text codes=[["SYN-UNEXPECTED-EOF", 1]] |
| C11 | non-ASCII text keeps server alive with valid envelope | PASS | 3/3 | non-ASCII diagnostic count=2 codes=[["SYN-NON-ASCII-CHARACTER", 1], ["SYN-NON-ASCII-CHARACTER", 1]] |
| C12 | percent-encoded space uri round-trips through publishDiagnostics | PASS | 3/3 |  |
| C13 | unknown request method returns -32601 | PASS | 2/2 |  |
| C14 | unknown notification is ignored and next request is answered | PASS | 2/2 |  |
| C15 | malformed JSON body returns -32700 id null and server stays alive | PASS | 4/4 |  |
| C16 | frame without Content-Length exits rc 1 instead of hanging | PASS | 4/4 | missing Content-Length: exit code 1, stderr logs frame error |
| C17 | request before initialize returns -32002 | PASS | 2/2 |  |
| C18 | second initialize returns -32600 | PASS | 2/2 |  |
| C19 | shutdown returns null then exit returns rc 0 | PASS | 2/2 |  |
| C20 | exit without shutdown returns rc 1 | PASS | 2/2 |  |
| C21 | two pipelined frames produce two responses in order | PASS | 4/4 |  |
| C22 | multi-error file keeps diagnostic count and order stable across runs | PASS | 5/5 | ordered diagnostics=[["TYP-MISMATCH",2,17],["TYP-MISMATCH",3,18],["TYP-MISMATCH",4,18]] |
| C23 | valid JSON with float number returns -32700 id null and server stays alive | PASS | 4/4 | valid JSON with float number id 1.5 rejected as -32700 with id null |
| C24 | relatedInformation projects related span per section 6.2 | PASS | 8/8 | relatedInformation codes=[["TYP-DUPLICATE-DECL", 1]] |
| C25 | initialize advertises completion/navigation providers and UTF-16 position encoding | PASS | 9/9 | capability keys=completionProvider,definitionProvider,documentSymbolProvider,hoverProvider,positionEncoding,referencesProvider,textDocumentSync,workspaceSymbolProvider |
| C26 | documentSymbol hierarchy and ranges match themis-parse --json symbols | PASS | 13/13 | documentSymbol symbols=37; ids/order equal themis-parse --json symbols |
| C27 | completion scope, prefix filtering, member fields, builtins and keywords | PASS | 26/26 | completion kinds n=6 combine=3 point=22 green=20 text_len=3 ret=14; member fields x/y |
| C28 | definition resolves fn, local, field, type, const, variant, trait and capability | PASS | 10/10 | definition resolved fn, local, field, record type, const, variant, trait (impl header), capability (grant) |
| C29 | references cover declarations and uses with includeDeclaration control | PASS | 16/16 | references checked fn, local, field, param, variant, trait, binding, impl method param and builtin |
| C30 | hover shows signatures, typed locals, bindings, builtins and symbol ids | PASS | 14/14 | hover checked fn, local, field, const, param, variant, typed pattern binding and builtin |
| C31 | UTF-16 position mapping across surrogate pairs for definition/hover/references/completion | PASS | 8/8 | UTF-16: inner combine starts at character 32 (byte column 34); ranges use UTF-16 |
| C32 | tolerant parsing of incomplete and truncated source keeps editor features alive | PASS | 14/14 | tolerant fixture documentSymbol names=Broken,combine,a,b,sum,main,ready,tail,only_here |
| C33 | workspace/symbol indexes rootUri recursively, skips target/, and overlays open documents | PASS | 18/18 | workspace symbols under rootUri; target/ skipped; didOpen overlay visible |
| C34 | didChange reindexes symbols and invalidates the analysis cache | PASS | 9/9 | analysis cache invalidated on full-sync didChange: old_fn/x -> new_fn/y |
| C35 | invalid params, missing files, default reference context and lifecycle remain intact | PASS | 15/15 | invalid params -32602; missing file null results; default includeDeclaration; shutdown/exit intact |
| C36 | deep JSON nesting returns -32700 without crashing and keeps existing strict-JSON behaviour | PASS | 10/10 | deep JSON: 200-deep -> -32600; 300-deep and 30000-deep -> -32700 id null; process alive |
| C37 | workspace/symbol never follows symlinked dirs or files outside the root; configured root symlink is allowed | PASS | 11/11 | symlink policy: links inside roots skipped; configured root may be a symlink; outside symbols never indexed |
| C38 | workspace/symbol enforces the 16 MiB total-bytes budget and the 1 MiB per-file cap | PASS | 8/8 | workspace budget: 16 MiB total bytes (16 x 1 MiB indexed, 17th excluded); files over 1 MiB skipped |

## Editor feature coverage

| Feature | Cases |
|---|---|
| initialize capabilities and UTF-16 position encoding | C25 |
| `textDocument/documentSymbol` (hierarchy, ranges, compiler symbol parity) | C26, C32, C34 |
| `textDocument/completion` (scope, prefix, member fields, builtins, keywords) | C27, C31, C32, C34 |
| `textDocument/definition` | C28, C31, C32, C34 |
| `textDocument/references` | C29, C31, C32, C34, C35 |
| `textDocument/hover` | C30, C32, C34 |
| `workspace/symbol` and rootUri workspace index | C33, C35 |
| tolerant parsing of incomplete/truncated source | C31, C32 |
| didChange reindex and cache invalidation | C34 |
| error handling and lifecycle with navigation methods | C35 |
| deep JSON nesting limit (256 levels) -> -32700, process survives | C36 |
| workspace symlink containment (dir/file escape, configured root symlink) | C37 |
| workspace total-bytes and per-file budgets | C38 |

## Spec alignment

Every diagnostic observed by the suite is validated against section 6.2 of the diagnostics registry:
zero-based range, severity number, code, source, message, data, and relatedInformation.

Deviations: none.
