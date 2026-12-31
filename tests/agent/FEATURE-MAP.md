# Agent suite: requirement to case map

Sources: `spec/agent/themis-agent-api.md` (THEMIS-AGENT-001),
`spec/agent/themis-agent-api.schema.json`, `spec/tir/themis-tir-schema.md`
(section 3.4 digest record) and the Stage D QA acceptance criteria.

| Requirement | Case ids |
|---|---|
| Envelope members, `schema_version` 1.0, `canonicalization_version`, `request_id` echo (`AG-VR-01`, `AG-VR-06`) | AG01, AG02, AG40, AG41 |
| Closed operation enum and `AGENT-ERR-UNKNOWN-OP` (`AG-VR-02`) | AG39 |
| Closed per-operation parameters; unknown, missing, mistyped, out-of-enum member rejected at stage 4 (`AG-VR-03`) | AG15, AG43 |
| Closed response forms: `result` only on `ok: true`, `error` only on `ok: false` (`AG-VR-04`) | AG01, AG05, AG45 |
| Closed error code enum and three-key error shape (`AG-VR-05`) | AG05, AG14, AG24, AG26, AG34, AG39, AG42, AG45 |
| Determinism, no varying member, no host path (`AG-VR-06`, `AG-VR-07`) | AG46, AG48, AG49 |
| `parse_validate` result shape, invalid source `ok: true` with diagnostics, nullable remediation file (`AG-VR-16`, `AG-VR-17`) | AG01, AG02, AG03 |
| `query_symbols` sorted closed entries and module filter (`AG-VR-18`) | AG04, AG12 |
| `query_references` outgoing/incoming references and spans | AG06 |
| `query_call_graph` directions, nodes, edges, site spans | AG07 |
| `query_dependencies` call, capability, effect, type kinds | AG08 |
| `inspect_types` function, record, enum, const entries | AG09 |
| `inspect_effects_capabilities` effects, capabilities, regions | AG10 |
| `inspect_ownership_lifetimes` owned, shared borrow, moved entries | AG11 |
| `apply_typed_patch` symbol replace roundtrip and new revision (`AG-VR-08`, `AG-VR-09`, `AG-VR-10`) | AG12, AG17 |
| `apply_typed_patch` span replace with `expected_old_hash` | AG13 |
| `apply_typed_patch` expected_old_hash mismatch rejected atomically | AG14 |
| `apply_typed_patch` invalid patch record rejected at stage 4 | AG15 |
| `apply_typed_patch` revalidate failure rejected atomically | AG16 |
| `semantic_diff` wording-only change textual and equivalent (`AG-VR-11`) | AG18 |
| `semantic_diff` semantic vs textual separation, closed classes, six fact arrays | AG19 |
| `semantic_diff` retype detection as `contract_change` with signature and type facts | AG20 |
| `run_compiler` target `tir`, `none` and `tir-opt`, digest record (`AG-VR-15`) | AG21 |
| `run_compiler` subject failure `ok: true` with diagnostics (`AG-VR-17`) | AG23 |
| `run_compiler` unsupported targets return `AGENT-ERR-UNSUPPORTED` | AG24 |
| `run_verifier` canonical TIR, verifier record, sorted claims, closed domain/status | AG25 |
| `run_verifier` rejects non-canonical TIR; invalid canonical TIR returns failure diagnostics (`AG-VR-13`) | AG26 |
| `run_tests` totals, filter, invalid source failures | AG28, AG30 |
| `query_diagnostics_remediation` 1.2, 0.0.5, four grades, filters (`AG-VR-16`) | AG31 |
| `query_diagnostics_remediation` unregistered code rejected at stage 7 | AG32 |
| `tir_validate_canonicalize` canonical success, hash record, provenance, revision (`AG-VR-13`) | AG33 |
| `tir_validate_canonicalize` non-canonical and invalid TIR rejected (`AG-VR-13`) | AG34 |
| `tir_validate_canonicalize` TIR text rejected at stage 4 and missing revision | AG36 |
| Bridge operations `supported: false` shape (`AG-VR-12`) | AG38 |
| Authority negative list N-01 to N-07 rejected with `AGENT-ERR-UNAUTHORIZED` (`AG-VR-14`) | AUTH-01, AUTH-02, AUTH-03, AUTH-04, AUTH-05, AUTH-06, AUTH-07, AUTH-08, AUTH-09 |
| Stage order: stage 1 JSON, stage 2 envelope, stage 4 parameters, stage 7 registry | AG40, AG41, AG42, AG43, AG44, AG32 |
| NDJSON loop and CLI exit codes | AG48, AG49 |
| ASCII/English tracked, python3 stdlib runner | suite files are ASCII; runner imports stdlib only |
