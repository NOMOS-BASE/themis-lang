# Agent API v1 conformance suite results

Deterministic record of the last run; no timestamps, paths or process ids.

- Total: 52
- Passed: 52
- Failed: 0

| Case | Title | Result | Checks | Spec |
|---|---|---|---|---|
| AG01 | parse_validate valid source returns canonical revision and envelope | PASS | 15 | THEMIS-AGENT-001 2, 5, 7; AG-VR-01, 06 |
| AG02 | parse_validate invalid source returns ok=true with valid=false and diagnostics | PASS | 35 | THEMIS-AGENT-001 3, 5.2, 15.3; AG-VR-17 |
| AG03 | parse_validate remediation projection has nullable span.file | PASS | 13 | THEMIS-AGENT-001 1, 15; AG-VR-16 |
| AG04 | query_symbols returns sorted closed symbols and module filter | PASS | 52 | THEMIS-AGENT-001 5, 5.2; AG-VR-18 |
| AG05 | query_symbols missing revision returns AGENT-ERR-NOT-FOUND | PASS | 17 | THEMIS-AGENT-001 3, 4, 5.2 |
| AG06 | query_references outgoing/incoming with call and declaration kinds | PASS | 55 | THEMIS-AGENT-001 5; AG-VR-18 |
| AG07 | query_call_graph directions, nodes, edges and missing root | PASS | 66 | THEMIS-AGENT-001 5 |
| AG08 | query_dependencies call, capability, effect and type kinds | PASS | 44 | THEMIS-AGENT-001 5 |
| AG09 | inspect_types functions plus record, enum and const declarations | PASS | 25 | THEMIS-AGENT-001 5 |
| AG10 | inspect_effects_capabilities lists effects, capabilities and regions | PASS | 21 | THEMIS-AGENT-001 5 |
| AG11 | inspect_ownership_lifetimes owned, borrowed and moved entries | PASS | 46 | THEMIS-AGENT-001 5 |
| AG12 | apply_typed_patch symbol replace roundtrip with old/new hashes and new revision | PASS | 28 | THEMIS-AGENT-001 6.2, 9; AG-VR-08, 09, 10 |
| AG13 | apply_typed_patch span replace with matching expected_old_hash | PASS | 11 | THEMIS-AGENT-001 6.2, 9; AG-VR-09 |
| AG14 | apply_typed_patch expected_old_hash mismatch rejected atomically | PASS | 26 | THEMIS-AGENT-001 9; AG-VR-10 |
| AG15 | apply_typed_patch invalid patch records rejected at schema stage 4 | PASS | 75 | THEMIS-AGENT-001 3, 9; AG-VR-09 |
| AG16 | apply_typed_patch revalidate failure rejected atomically with diagnostics | PASS | 46 | THEMIS-AGENT-001 9; AG-VR-10 |
| AG17 | apply_typed_patch unknown relative path and out-of-range span rejected | PASS | 28 | THEMIS-AGENT-001 6.2, 9; AG-VR-08 |
| AG18 | semantic_diff wording-only change stays textual and semantically equivalent | PASS | 19 | THEMIS-AGENT-001 8; AG-VR-11 |
| AG19 | semantic_diff separates semantic and textual sections with closed classes | PASS | 26 | THEMIS-AGENT-001 8; AG-VR-11 |
| AG20 | semantic_diff detects retype signature and type facts as contract_change | PASS | 13 | THEMIS-AGENT-001 8; AG-VR-11 |
| AG21 | run_compiler target tir none and tir-opt return digest record and 0.0.9 | PASS | 38 | THEMIS-AGENT-001 5.2; AG-VR-15 |
| AG23 | run_compiler type failure returns ok=true success=false with diagnostics | PASS | 35 | THEMIS-AGENT-001 3, 5.2; AG-VR-17 |
| AG24 | run_compiler bytecode and native-arm64 return AGENT-ERR-UNSUPPORTED | PASS | 34 | THEMIS-AGENT-001 4, 5 |
| AG25 | run_verifier canonical TIR returns verifier, sorted claims and evidence refs | PASS | 50 | THEMIS-AGENT-001 5, 5.2; AG-VR-17 |
| AG26 | run_verifier rejects non-canonical and invalid canonical TIR | PASS | 47 | THEMIS-AGENT-001 5.2; AG-VR-13 |
| AG28 | run_tests returns totals and no failures on valid source | PASS | 15 | THEMIS-AGENT-001 5; AG-VR-17 |
| AG30 | run_tests filter and invalid source failure rows | PASS | 42 | THEMIS-AGENT-001 5; AG-VR-17 |
| AG31 | query_diagnostics_remediation pins schema 1.2, registry 0.0.8 and four grades | PASS | 54 | THEMIS-AGENT-001 1, 12; AG-VR-16 |
| AG32 | query_diagnostics_remediation unregistered code rejected at stage 7 | PASS | 16 | THEMIS-AGENT-001 12; AG-VR-16 |
| AG33 | tir_validate_canonicalize canonical TIR returns hash, canonical_tir and provenance | PASS | 22 | THEMIS-AGENT-001 10; AG-VR-13, 15 |
| AG34 | tir_validate_canonicalize rejects non-canonical and invalid TIR | PASS | 33 | THEMIS-AGENT-001 10; AG-VR-13 |
| AG36 | tir_validate_canonicalize rejects TIR text at stage 4 and missing revision | PASS | 33 | THEMIS-AGENT-001 1, 10; AG-VR-13 |
| AG38 | translator_report and runtime_state_trace bridges return supported false | PASS | 36 | THEMIS-AGENT-001 11; AG-VR-12 |
| AG39 | unknown op returns AGENT-ERR-UNKNOWN-OP with received_op | PASS | 16 | THEMIS-AGENT-001 3, 4; AG-VR-02 |
| AG40 | schema_version and canonicalization_version mismatch rejected at stage 2 | PASS | 32 | THEMIS-AGENT-001 1, 3; AG-VR-01 |
| AG41 | missing or malformed request_id rejected at stage 2 | PASS | 23 | THEMIS-AGENT-001 2, 3; AG-VR-01, 06 |
| AG42 | unknown envelope member rejected at stage 2 | PASS | 16 | THEMIS-AGENT-001 1, 3; AG-VR-01 |
| AG43 | unknown, missing, mistyped or out-of-enum parameters rejected at stage 4 | PASS | 80 | THEMIS-AGENT-001 3, 5; AG-VR-03 |
| AG44 | malformed JSON and duplicate members rejected at stage 1 | PASS | 80 | THEMIS-AGENT-001 3; AG-VR-01 |
| AG45 | error object is closed with three keys and a closed code enum | PASS | 64 | THEMIS-AGENT-001 4; AG-VR-05 |
| AUTH-01 | authority negative N-02: apply_typed_patch target.path rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AUTH-02 | authority negative N-03: apply_typed_patch target.path rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AUTH-03 | authority negative N-04: apply_typed_patch target.path rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AUTH-04 | authority negative N-05: apply_typed_patch target.path rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AUTH-05 | authority negative N-06: apply_typed_patch target.path rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AUTH-06 | authority negative N-07: apply_typed_patch target.path rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AUTH-07 | authority negative N-01: apply_typed_patch target.path whole-file rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AUTH-08 | authority negative N-01: apply_typed_patch target.path absolute rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AUTH-09 | authority negative N-01: apply_typed_patch target.path traversal rejected with AGENT-ERR-UNAUTHORIZED | PASS | 17 | THEMIS-AGENT-001 6.1; AG-VR-14 |
| AG46 | identical requests produce byte-identical responses with no varying members | PASS | 40 | THEMIS-AGENT-001 7; AG-VR-06, 07 |
| AG48 | NDJSON loop handles two requests and an error line with exit codes | PASS | 37 | THEMIS-AGENT-001 7; AG-VR-06 |
| AG49 | CLI usage errors exit 2 and source-root responses carry no host path | PASS | 9 | THEMIS-AGENT-001 1, 7; AG-VR-07 |
