# themis-lsp conformance results

## Recorded run

- Command: `python3 tests/lsp/run_lsp_suite.py`
- Server under test: `themis-lsp` version `0.0.1`
- Diagnostic mapping reference: `spec/diagnostics/themis-diagnostics-registry.md` section 6.2

## Summary

- Total cases: 24
- Passed: 24
- Failed: 0
- Spec alignment deviations: 0
- Verdict: ALL 24 CASES PASS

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

## Spec alignment

Every diagnostic observed by the suite is validated against section 6.2 of the diagnostics registry:
zero-based range, severity number, code, source, message, data, and relatedInformation.

Deviations: none.
