# Themis Agent API Companion Artifact

**Document ID:** THEMIS-AGENT-001
**Version:** 0.0.1
**Record schema version:** 1.0
**Release set:** 0.0.60
**Date:** 31 December 2026
**Status:** Normative companion artifact
**Authority:** Typed agent interface: request and response envelope, closed operation set, per-operation parameters and result shapes, error codes, authority boundaries and typed TIR canonicalization contract for [THEMIS-ARCH-LANG-001 §5.1 and §5.10](../architecture/themis-architecture-spec.md); WP-14
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001](../architecture/themis-architecture-spec.md))
**Decision records:** [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) (D-19), [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md) (D-12), [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) (D-01), [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) (D-13), [DR-TRL-D20](../../docs/decisions/DR-TRL-D20.md) (D-20)
**Schema file:** [`spec/agent/themis-agent-api.schema.json`](themis-agent-api.schema.json)
**Fixtures:** `spec/agent/fixtures/`
**Check tool:** [`spec/agent/check-agent-api.py`](check-agent-api.py)
**Record kinds:** `themis.agent_request.v1`, `themis.agent_response.v1`

This document is written in English and is ASCII-only. It is the companion artifact that [THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) requires for the agent interface: typed operations, stable identifiers and versioned schemas, with a schema version and a request identifier on every request and every response. It is the interface contract of WP-14 (Stage D) and defines no compiler behaviour of its own; the operations delegate to the components of [THEMIS-ARCH-LANG-001 §5.2 to §5.9](../architecture/themis-architecture-spec.md) and this artifact fixes only the wire envelope, the closed vocabulary and the authority rules that the agent observes.

## 0. Purpose

[THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) lists the required operations of the agent interface and states that the API MUST expose stable IDs and versioned schemas and that each request and response MUST carry a schema version and a request ID. [THEMIS-ARCH-LANG-001 §5.10](../architecture/themis-architecture-spec.md) fixes the read and write authority of the agent over the principal resources. This artifact publishes the concrete record layer for both:

| Record kind | Record | Section |
|---|---|---|
| `themis.agent_request.v1` | Request envelope | §3, §5 |
| `themis.agent_response.v1` | Response envelope, success or error | §3, §4 |

The owning specification remains the normative definition of the required operations (§5.1), the resource authority matrix (§5.10) and the component responsibilities (§5.2 to §5.9). If this artifact and an owning specification differ, the owning specification wins. This artifact does not change a MUST rule of the owning specification, does not grant the agent authority that §5.10 withholds and does not change the canonical TIR rules of [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md).

## 1. Normative terms, ownership and mapping

The normative terms MUST, MUST NOT, SHOULD, SHOULD NOT, MAY and MAY NOT have the meanings of [THEMIS-LANG-LDS-001 §0.1](../language/themis-language-design-spec.md). A record that violates a MUST rule of this artifact or of the owning specification is invalid under §13.

1. Every request and every response is canonical JSON under `jcs-rfc8785-1` with UTF-8 without BOM ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)). Every object in the schema is closed-world: an unknown field MUST be rejected at validation, never ignored. The single deliberate open object is the `error.details` member of §4 and the foreign records named in rule 5; everything else is closed.
2. Every request and every response carries `record_kind`, `schema_version` and `canonicalization_version`. For envelope schema version `1.0` the value of `canonicalization_version` is `jcs-rfc8785-1`. A record missing a version member, or naming an unsupported value, is invalid.
3. `schema_version` is the version of this envelope schema (`1.0`), not the release-set version and not the version of a delegated artifact. A change to any field of this envelope or of an operation schema bumps the envelope schema version under [THEMIS-VERSION-001](../compatibility/versioning-policy.md) and [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md); a response schema change also follows the compatibility rules of [THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md).
4. Stable identifiers are carried in every result: `symbol_id`, `source_revision`, `span` and the `digest_record` shape `{canonicalization_version, hash_algorithm, digest}` of [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md) ([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)). A bare digest string is never accepted.
5. Foreign records are validated against their owning schemas and are not re-declared here: the `tir` object of `run_verifier` and `tir_validate_canonicalize` against [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) schema 0.0.8 and canonical form 0.0.8; the `report` object of `translator_report` against `themis.translation_report.v1` of [THEMIS-REPORT-001](../translation/themis-report.md); the `trace` object of `runtime_state_trace` against the runtime records of [THEMIS-REVEVO-001](../runtime/themis-runtime-evolution.md).
6. The diagnostics projection of `query_diagnostics_remediation`, `apply_typed_patch`, `parse_validate` and the `run_*` operations is the diagnostics envelope of schema `1.2` of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md) ([DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)): the twelve envelope keys `schema_version`, `code`, `severity`, `category`, `span`, `subject`, `expected`, `actual`, `constraints`, `related`, `remediation`, `rendered`, the closed severity and category enumerations and the four remediation grades `MachineApplicable`, `MaybeIncorrect`, `HasPlaceholders`, `Unspecified`. One projection decision is recorded in §15: `remediation.span.file` is nullable here, with `null` meaning the `file` of the diagnostic `span`.
7. No operation of this envelope edits, creates or deletes a file on the host filesystem. The `path` target of a typed patch is a relative source path inside the module (rule `AG-VR-08`), never a host path.

### 1.1 Mapping from the work item sketch to owning-specification names

Where the work item sketch and the owning specification use different names, or where the sketch cites a decision record that owns a different subject, the owning specification wins and this artifact records the mapping below.

| Sketch term | Field, code or location in this artifact | Authority |
|---|---|---|
| "semantic vs textual diff D-19" | Partition of the nine change classes of [THEMIS-TRANSLATION-SPEC-001 §10](../translation/themis-translation-spec.md) between the `semantic` and `textual` sections of `semantic_diff` (§8). D-19 (record [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)) owns the shared `jcs-rfc8785-1` serialization of every structured JSON artifact and the `{canonicalization_version, hash_algorithm, digest}` hash record; it does not own the partition. The partition is owned by [THEMIS-TRANSLATION-SPEC-001 §10 and §14 item 9](../translation/themis-translation-spec.md) and mirrored in [THEMIS-REPORT-001 §7](../translation/themis-report.md) | [THEMIS-TRANSLATION-SPEC-001 §10](../translation/themis-translation-spec.md); [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) |
| TIR schema version `0.0.7` | TIR schema version `0.0.8` and canonical form version `0.0.8` (the live version of [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md), including the nine primitive instruction kinds and `recursion_budget`) | [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) |
| `translator_report` parameter `report_kind` | `source_revision` plus nullable `report_ref`; the report record itself is a foreign record of [THEMIS-REPORT-001](../translation/themis-report.md) | [THEMIS-TRANSLATION-SPEC-001 §5](../translation/themis-translation-spec.md) |
| `runtime_state_trace` input `trace_id` | `source_revision` plus nullable `module_id`; the trace object is a foreign record of [THEMIS-REVEVO-001](../runtime/themis-runtime-evolution.md) | [THEMIS-ARCH-LANG-001 §5.1, §5.9](../architecture/themis-architecture-spec.md) |
| `allow_invalid` on typed patch | Not present in schema version `1.0`. A typed patch that does not re-validate is rejected atomically with `AGENT-ERR-INVALID-PATCH` (§9) | [THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) |
| `duration_ms` in response | Not present in any response; responses are deterministic (§7) | [THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) |
| error code family `AGENT-ERR-*` | Closed enumeration of nine codes in §4 | §4 of this artifact |
| documented grammar state | Grammar v1.1 part 2 of [THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md): predeclared functions of §4.5 and the recursion depth budget of §4.6; there is no loop construct | [THEMIS-LANG-LDS-001 §4.5, §4.6](../language/themis-language-design-spec.md) |

## 2. Envelope structure

A request has exactly six members:

```json
{
  "record_kind": "themis.agent_request.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-parse-001",
  "op": "parse_validate",
  "parameters": { "source": "fn main() -> Int {\n  return 42\n}\n" }
}
```

A response has exactly the same header members plus `ok`, and then exactly one of `result` (when `ok` is `true`) or `error` (when `ok` is `false`):

| Member | Type | Requests | Responses | Rule |
|---|---|---|---|---|
| `record_kind` | string | mandatory | mandatory | `themis.agent_request.v1` or `themis.agent_response.v1` |
| `schema_version` | string | mandatory | mandatory | `1.0` |
| `canonicalization_version` | string | mandatory | mandatory | `jcs-rfc8785-1` |
| `request_id` | string | mandatory | mandatory | Pattern `^req-[A-Za-z0-9._-]{1,63}$`; echoed verbatim in the response (§7) |
| `op` | string | mandatory | mandatory | Closed enum of §5; `null` is permitted in an error response only when the request was not parseable |
| `parameters` | object | mandatory | absent | Closed per-operation object of §5 |
| `ok` | boolean | absent | mandatory | `true` with `result`; `false` with `error` |
| `result` | object | absent | conditional | Present if and only if `ok` is `true`; closed per-operation shape of §5 |
| `error` | object | absent | conditional | Present if and only if `ok` is `false`; shape and closed code enum of §4 |

## 3. Request validation order

Validation of a request is deterministic and proceeds in a fixed order. The first failing stage produces the error response for that code and no later stage runs:

| Stage | Check | Failure code |
|---:|---|---|
| 1 | Canonical JSON parse of the request bytes (I-JSON subset, duplicate members rejected) | `AGENT-ERR-SCHEMA` |
| 2 | Envelope members, `record_kind`, `schema_version`, `canonicalization_version`, `request_id` pattern | `AGENT-ERR-SCHEMA` |
| 3 | `op` membership in the closed enum of seventeen names | `AGENT-ERR-UNKNOWN-OP` |
| 4 | `parameters` against the closed per-operation schema | `AGENT-ERR-SCHEMA` |
| 5 | Authority check of §6 against the operation and its targets | `AGENT-ERR-UNAUTHORIZED` |
| 6 | Operation preconditions: existence of the revision, symbol or module | `AGENT-ERR-NOT-FOUND` |
| 7 | Operation execution; a patch or TIR precondition failure returns the specific code of §4 | `AGENT-ERR-INVALID-PATCH`, `AGENT-ERR-NON-CANONICAL-TIR` |

An operation that completes, including one whose subject fails to parse, type-check, verify or pass tests, returns `ok: true` with `result.success` or `result.valid` set to `false` and the diagnostics in `result`. The `ok: false` form is reserved for protocol failures that prevented the operation from producing its result.

## 4. Error codes

`error` has exactly the keys `code`, `message` and `details`. `code` is a closed enumeration of nine `AGENT-ERR-*` values:

| Code | Meaning | `details` keys (documented, open object) |
|---|---|---|
| `AGENT-ERR-SCHEMA` | Request fails canonical JSON parse or envelope/schema validation | `stage`, `violations[]` |
| `AGENT-ERR-UNKNOWN-OP` | `op` is not a member of the closed enum of §5 | `received_op` |
| `AGENT-ERR-UNAUTHORIZED` | The operation attempts a write outside the agent authority matrix (§6) | `negative_list_entry`, `resource` |
| `AGENT-ERR-INVALID-PATCH` | Patch is malformed, its target does not resolve, `expected_old_hash` mismatches, or apply-then-revalidate fails; the patch list is applied atomically and nothing is written | `patch_index`, `diagnostics[]` |
| `AGENT-ERR-NON-CANONICAL-TIR` | TIR supplied to `tir_validate_canonicalize` or `run_verifier` is not in canonical form (canonical form 0.0.8) | `canonical_form_version`, `violations[]` |
| `AGENT-ERR-NOT-FOUND` | The referenced `source_revision`, `symbol_id`, `module_id` or `path` does not exist | `kind`, `subject_id` |
| `AGENT-ERR-UNSUPPORTED` | The operation is a member of schema version `1.0` but this implementation build does not implement it | `op` |
| `AGENT-ERR-INTERNAL` | Unrecoverable failure inside the agent host process | `component` |
| `AGENT-ERR-TIMEOUT` | The operation exceeded the host operation budget | `op`, `budget_ms` |

`error.details` is the only open object of the envelope: it is an object or `null`, and the keys above are documented per code. It MUST NOT carry source text, secrets or host paths. The two bridge operations of §11 do not use `AGENT-ERR-UNSUPPORTED` when the bridge is absent; they return `ok: true` with `result.supported: false` (§11).

## 5. Operations v1

The `op` member is a closed enumeration of seventeen operations. The table below is the index; §5.1 records the coverage of the required operations of [THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md), and each operation's closed `parameters` and `result` shapes are in the schema file and summarised here.

| # | `op` | `parameters` (closed) | `result` (closed) | Authority (§6) |
|---:|---|---|---|---|
| 1 | `parse_validate` | `source` (string, ANS text) | `valid`, `source_revision`, `diagnostics[]`, `canonical_source` (string or null) | R source |
| 2 | `query_symbols` | `source_revision`, `module` (string or null) | `source_revision`, `symbols[] {symbol_id, name, kind, signature, span}` | R source, TIR |
| 3 | `query_references` | `source_revision`, `symbol_id`, `direction` (`incoming` or `outgoing`) | `source_revision`, `symbol_id`, `references[] {from_symbol_id, to_symbol_id, kind, span}` | R source, TIR |
| 4 | `query_call_graph` | `source_revision`, `root_symbol_id` (or null), `direction` (`incoming`, `outgoing`, `both`) | `source_revision`, `root_symbol_id`, `nodes[]`, `edges[] {caller_symbol_id, callee_symbol_id, site_span}` | R source, TIR |
| 5 | `query_dependencies` | `source_revision`, `symbol_id` (or null) | `source_revision`, `dependencies[] {dependent_symbol_id, dependency_symbol_id, kind}` | R source, TIR |
| 6 | `inspect_types` | `source_revision`, `symbol_id` (or null) | `source_revision`, `entries[] {symbol_id, subject_kind, type_text, type_kind}` | R source, TIR |
| 7 | `inspect_effects_capabilities` | `source_revision`, `symbol_id` (or null) | `source_revision`, `entries[] {symbol_id, effects[], capabilities[], regions[]}` | R source, TIR |
| 8 | `inspect_ownership_lifetimes` | `source_revision`, `symbol_id` (or null) | `source_revision`, `entries[] {symbol_id, ownership_state, scope, region, borrows[]}` | R source, TIR |
| 9 | `apply_typed_patch` | `source_revision`, `patches[]` (§9) | `source_revision` (new), `applied_patches[] {patch_index, target, old_hash, new_hash}`, `diagnostics[]` | W source via typed patch only |
| 10 | `semantic_diff` | `base_source_revision`, `target_source_revision` | `base_source_revision`, `target_source_revision`, `semantic {…}`, `textual {…}` (§8) | R source, TIR, evidence, report |
| 11 | `run_compiler` | `source_revision`, `target` (`tir`, `bytecode`, `native-arm64`), `optimization` (`none`, `tir-opt`) | `success`, `source_revision`, `target`, `tir_schema_version`, `tir_hash`, `artifact_hash`, `diagnostics[]` | R source; emits TIR through the pipeline, never through a write operation |
| 12 | `run_verifier` | `tir` (foreign canonical TIR 0.0.8), `source_revision` | `success`, `source_revision`, `verifier {verifier_version, ruleset}`, `claims[] {claim_id, domain, status}`, `evidence_refs[]`, `diagnostics[]` | R TIR, evidence |
| 13 | `run_tests` | `source_revision`, `filter` (or null) | `success`, `source_revision`, `totals {passed, failed, skipped}`, `failures[] {test_id, diagnostic_code}` | R source, evidence |
| 14 | `query_diagnostics_remediation` | `source_revision`, `codes[]`, `severity_min` (`info`, `warning`, `error` or null) | `source_revision`, `diagnostics_schema_version` (`1.2`), `registry_version` (`0.0.5`), `diagnostics[]`, `remediation_grades[]` | R source, TIR |
| 15 | `tir_validate_canonicalize` | `tir` (foreign TIR 0.0.8), `source_revision`, `provenance {producer, producer_version}` | `tir_schema_version` (`0.0.8`), `canonical_form_version` (`0.0.8`), `source_revision`, `tir_hash`, `canonical_tir`, `provenance {producer, producer_version, source_revision}` | W canonical TIR only through this operation |
| 16 | `translator_report` | `source_revision`, `report_ref` (or null) | `supported` (boolean), `reason` (or null), `report` (foreign record or null) | R translator report |
| 17 | `runtime_state_trace` | `source_revision`, `module_id` (or null) | `supported` (boolean), `reason` (or null), `trace` (foreign runtime record or null) | R runtime generation metadata |

### 5.1 Coverage of the required operations of Architecture §5.1

| Required operation, [THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) | Operations of this artifact |
|---|---|
| Parse and validate source | `parse_validate` |
| Query symbols and references | `query_symbols`, `query_references` |
| Query call graphs and dependencies | `query_call_graph`, `query_dependencies` |
| Inspect types, effects and capabilities | `inspect_types`, `inspect_effects_capabilities` |
| Inspect ownership and lifetime relationships | `inspect_ownership_lifetimes` |
| Apply typed patches | `apply_typed_patch` (§9) |
| Request semantic diffs | `semantic_diff` (§8) |
| Run compiler, verifier and tests | `run_compiler`, `run_verifier`, `run_tests` |
| Query diagnostics and remediation hints | `query_diagnostics_remediation` |
| Request translator reports | `translator_report` (§11) |
| Inspect runtime state and traces | `runtime_state_trace` (§11) |
| Validate and canonicalize TIR through a schema-aware API with provenance and source revision, rejecting non-canonical TIR; no direct textual TIR editing | `tir_validate_canonicalize` (§10) |

### 5.2 Operation result rules

1. Every `result` echoes `source_revision` (or `base_source_revision` and `target_source_revision` for `semantic_diff`) so that a consumer can bind a result to the revision it was computed over.
2. Every list in a result is ordered by the stable identifier of its entries, ascending by UTF-16 code unit order, and no list contains a duplicate entry key. A response is byte-identical for the same request and the same input state (§7).
3. An operation that cannot resolve the `source_revision`, `symbol_id`, `module_id` or `path` returns `AGENT-ERR-NOT-FOUND`. An operation whose subject is a valid revision but fails to parse, type-check, verify or pass tests returns `ok: true` with `result.success` or `result.valid` false and structured diagnostics.
4. `run_compiler` `target` `tir` returns the canonical TIR hash and no artifact hash; `bytecode` and `native-arm64` return the artifact hash and the TIR hash of the lowered TIR. `optimization` `tir-opt` is the designated critical TIR-to-TIR pass of [THEMIS-PRES-001](../preservation/themis-preservation-and-tcb.md); when it runs, the returned `tir_hash` is the hash of the post-pass TIR.
5. `run_verifier` verifies only canonical TIR; a non-canonical TIR object is rejected with `AGENT-ERR-NON-CANONICAL-TIR` before verification. Claim `domain` is the closed fourteen-code set of [THEMIS-ASSURANCE-SPEC-001 §6](../assurance/themis-assurance-spec.md) and claim `status` is the eight-status set of [THEMIS-ASSURANCE-SPEC-001 §4](../assurance/themis-assurance-spec.md); the agent interface never derives one status from another.

## 6. Authority boundaries

This section restates the agent column of the authority matrix of [THEMIS-ARCH-LANG-001 §5.10](../architecture/themis-architecture-spec.md) as interface rules. Where the matrix and the clause text of the owning specification differ, the clause text governs.

| Resource | Agent authority per §5.10 | Interface rule of this artifact |
|---|---|---|
| ANS source | R; W via typed operations (§5.1) | Read by `parse_validate`, the `query_*` and `inspect_*` operations, `run_compiler`, `run_tests` and `query_diagnostics_remediation`. Written only by `apply_typed_patch`: a typed patch operation that re-validates, with no whole-file replacement operation and no host file write |
| Canonical TIR | W only through the schema-aware validate operation (§5.1); R otherwise | Written only by `tir_validate_canonicalize`, which accepts a structured TIR object in already-canonical form (the operation validates and canonicalizes, it never repairs a non-canonical input) and records provenance and source revision. Read by `run_verifier` and the query operations. Direct textual TIR editing is not an agent interface: no operation accepts TIR as text |
| Assurance evidence | R | Read by `run_verifier` (`evidence_refs`), `run_tests` and `semantic_diff` (`assurance_status_change`, `test_evidence_change`). No operation creates, edits or deletes an evidence record |
| Promotion policy and decision record | none | No operation reads or writes a policy or a decision record; an attempt to patch or write one is rejected (§6.1) |
| Runtime generation | none | No operation writes a generation; `runtime_state_trace` reads runtime state and traces only (§11) |
| Translator report | R | `translator_report` reads a report and delegates to the translator system of [THEMIS-ARCH-LANG-001 §5.7](../architecture/themis-architecture-spec.md); the agent never writes a report |
| Governance review record | none | Written by the human reviewer only, as the matrix states; no operation of this artifact addresses it |

### 6.1 Negative list (writes rejected with `AGENT-ERR-UNAUTHORIZED`)

The agent has no write authority over the resources below. Any operation or parameter that names one of them as a write target MUST be rejected with `AGENT-ERR-UNAUTHORIZED` before the operation runs, in validation stage 5 of §3. The negative list is closed for schema version `1.0`:

| Entry | Rejected write | Rejection code | Why |
|---|---|---|---|
| `N-01` | Write ANS source outside `apply_typed_patch` (whole-file source replacement, create/delete a source file, any host filesystem write) | `AGENT-ERR-UNAUTHORIZED` | §5.1 grants ANS write authority only via typed operations |
| `N-02` | Write promotion policy or promotion decision record | `AGENT-ERR-UNAUTHORIZED` | §5.10 grants policy engine W only; the agent column is a dash |
| `N-03` | Write assurance evidence record | `AGENT-ERR-UNAUTHORIZED` | §5.10 grants evidence W to the compiler, verifier, test system and runtime supervisor only; the agent column is R |
| `N-04` | Write TIR file text or edit TIR textually | `AGENT-ERR-UNAUTHORIZED` | §5.1: direct textual TIR editing is not an agent interface; TIR write is only through `tir_validate_canonicalize` with a structured canonical object |
| `N-05` | Write translator report | `AGENT-ERR-UNAUTHORIZED` | §5.10 grants translator report W to the translator system only; the agent column is R |
| `N-06` | Write runtime generation | `AGENT-ERR-UNAUTHORIZED` | §5.10 grants runtime generation W to the runtime supervisor only; the agent column is a dash |
| `N-07` | Write governance review record | `AGENT-ERR-UNAUTHORIZED` | §5.10: a governance review record is written by the human reviewer only |

Read access is the complement: an operation may read every resource over which the §5.10 agent column carries R or R/W, and must not read one over which the matrix gives the agent a dash (`N-02`, `N-06`, `N-07` resources).

### 6.2 Targets permitted to `apply_typed_patch`

The only write operation of this artifact is `apply_typed_patch`. Its permitted target space is the ANS source of the current revision. A `path` target MUST resolve inside the ANS source tree of the module and MUST NOT resolve to a resource on the negative list of §6.1; the implementation MUST reject any `path` outside the module source tree, any absolute path, any path traversal above the module root and every negative-list resource with `AGENT-ERR-UNAUTHORIZED`.

## 7. Determinism

The interface is deterministic so that two identical requests over the same input revision produce byte-identical canonical response bytes:

1. No response carries a wall-clock time, a duration, a random identifier, a host name, a process identifier or any other member that varies between runs. `duration_ms` is not a member of any response.
2. `request_id` is echoed verbatim; it is the only member the response copies from the request without recomputation.
3. Ordering of every list is fixed by §5.2 rule 2 and object member order is the canonical `jcs-rfc8785-1` order; a conforming response MUST be byte-identical under JCS for the same request and input state.
4. The response depends only on the request, the addressed revision and the operation results; two runs of an operation over the same revision produce the same `result` or the same `error` code.
5. `ok: true` responses carry `result` and no `error`; `ok: false` responses carry `error` and no `result`. Both forms are closed.

## 8. Semantic diff and textual diff

`semantic_diff` implements the revision-to-revision change report of [THEMIS-TRANSLATION-SPEC-001 §10](../translation/themis-translation-spec.md) as an agent-facing operation, under the shared `jcs-rfc8785-1` serialization of [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md). The result carries two separate top-level sections, and a value from one section is a schema error in the other:

- `semantic`: `{semantic_equivalent, change_kinds[], facts}`. `change_kinds` is drawn from the six semantic classes of [THEMIS-TRANSLATION-SPEC-001 §10](../translation/themis-translation-spec.md): `observable_semantic_change`, `contract_change`, `capability_effect_change`, `resource_behavior_change`, `assurance_status_change`, `test_evidence_change`. `facts` has the six closed fact arrays of the sketch: `symbols`, `signatures`, `types`, `effects`, `capabilities`, `ownership_lifetimes`; each fact is `{subject_id, before, after, changed, semantic_equivalent}`.
- `textual`: `{change_kinds[], entries[]}`. `change_kinds` is drawn from the three textual or structural classes of [THEMIS-TRANSLATION-SPEC-001 §10](../translation/themis-translation-spec.md): `textual_source_change`, `tir_structural_change`, `wording_only_change`. `entries` is `[{entry_id, change_kind, subject_id, semantic_equivalent}]`.

A `wording_only_change` entry MUST set `semantic_equivalent: true` and MUST NOT make the semantic section claim a behaviour change (`AG-VR-11`).

## 9. Typed patch

`apply_typed_patch` applies a non-empty list of typed patches to one `source_revision` and re-validates the result. The patch record is closed:

| Member | Type | Rule |
|---|---|---|
| `op` | string | Closed enum `replace`, `insert`, `delete` |
| `target` | object | Exactly one of `{symbol_id}` (stable symbol ID), `{span}` (the seven-field source span of §1 rule 6), `{path}` (relative ANS source path inside the module) |
| `text` | string or null | Required string for `replace` and `insert`; MUST be `null` for `delete` (`AG-VR-09`) |
| `expected_old_hash` | string or null | When present, the 64-hex SHA-256 of the addressed bytes before the patch; a mismatch rejects the whole application with `AGENT-ERR-INVALID-PATCH` without writing |

Rules:

1. **Atomic unit.** The patch list is applied as one atomic unit: either every patch applies and the result re-validates, or nothing is written and `ok` is `false` with `AGENT-ERR-INVALID-PATCH`.
2. **Re-validate after apply.** After the last patch the implementation parses and validates the resulting source under grammar v1.1 and the checks of [THEMIS-ARCH-LANG-001 §5.2 and §5.3](../architecture/themis-architecture-spec.md). If the result does not parse or does not type-check, the application is rejected and the diagnostics are returned in `error.details.diagnostics`.
3. **No invalid state in v1.** Schema version `1.0` defines no `allow_invalid` parameter. A patch that would leave invalid source is rejected, never persisted.
4. **Result.** On success `result` carries the new `source_revision`, the `applied_patches` records with each patch's resolved `target`, `old_hash` and `new_hash`, and `diagnostics` (which may carry warnings, information and hints but no `error`-severity diagnostic: `AG-VR-10`).
5. **Only source target.** The permitted target space and the negative list are §6.2 and §6.1.

## 10. TIR validate and canonicalize

`tir_validate_canonicalize` is the only write path to canonical TIR of §5.10. It accepts a structured TIR object, a `source_revision` and a `provenance` record `{producer, producer_version}`. A `tir` that is a text string is rejected by the schema; a structured TIR object that is not already in canonical form (canonical form 0.0.8 of [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md)) is rejected with `AGENT-ERR-NON-CANONICAL-TIR`. On success the result carries the canonical TIR object, the versioned `tir_hash` record over the deterministic CBOR canonical bytes of [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md) ([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)), `tir_schema_version` and `canonical_form_version` `0.0.8`, the `source_revision`, and the `provenance` record extended with the `source_revision`. The operation never synthesizes TIR from source text; lowering is `run_compiler` with target `tir`. Direct textual TIR editing is not an agent interface ([THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md)).

## 11. Bridge operations

Two operations are bridges to later stages and are members of the closed operation enum from schema version `1.0` so that a consumer codes against one stable set:

- `translator_report` bridges the translator system of [THEMIS-ARCH-LANG-001 §5.7](../architecture/themis-architecture-spec.md) and the report records of [THEMIS-REPORT-001](../translation/themis-report.md). When the translator implementation is not present, the operation returns `ok: true` with `result {supported: false, reason: "<non-empty string>", report: null}`. It is never an `AGENT-ERR-UNSUPPORTED` error and it never writes a report.
- `runtime_state_trace` bridges the runtime supervisor of [THEMIS-ARCH-LANG-001 §5.9](../architecture/themis-architecture-spec.md) and the runtime records of [THEMIS-REVEVO-001](../runtime/themis-runtime-evolution.md). When the runtime implementation is not present, the operation returns `ok: true` with `result {supported: false, reason: "<non-empty string>", trace: null}`. It reads state and traces only and never writes a generation.

A `supported: true` result carries a non-null foreign record in `report` or `trace` and a `null` reason; a `supported: false` result carries a non-null reason and a `null` object (`AG-VR-12`).

## 12. Diagnostics projection

The diagnostic object of §1 rule 6 is the closed diagnostics envelope of schema `1.2`; the `query_diagnostics_remediation` result pins `diagnostics_schema_version` `1.2` and `registry_version` `0.0.5` and lists the four remediation grades. The agent repair loop may auto-apply only a `MachineApplicable` remediation, and only through `apply_typed_patch` ([DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)); every other grade is returned for review. A diagnostic `code` MUST be a member of the registry of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md); an unregistered code is rejected.

## 13. Validation rules and conformance IDs

### 13.1 Validation rules

| Rule | MUST |
|---|---|
| `AG-VR-01` | Every request and response carries `record_kind`, `schema_version` `1.0` and `canonicalization_version` `jcs-rfc8785-1` |
| `AG-VR-02` | `op` is a member of the closed enum of seventeen operations; an unknown value yields `AGENT-ERR-UNKNOWN-OP` |
| `AG-VR-03` | `parameters` matches the closed schema of its operation; an unknown member is rejected with `AGENT-ERR-SCHEMA` |
| `AG-VR-04` | A response is closed: `ok: true` carries `result` and no `error`, `ok: false` carries `error` and no `result` |
| `AG-VR-05` | `error.code` is a member of the closed enumeration of nine codes; `error` has exactly `code`, `message`, `details` |
| `AG-VR-06` | `request_id` is echoed verbatim in the response |
| `AG-VR-07` | No response carries a time, duration, random identifier or host path |
| `AG-VR-08` | A `path` patch target is a relative ANS source path inside the module and never a host path or a negative-list resource |
| `AG-VR-09` | A patch `text` is a string for `replace` and `insert` and `null` for `delete`; `target` has exactly one of `symbol_id`, `span`, `path` |
| `AG-VR-10` | A typed patch list is atomic, re-validated after apply and succeeds only with no `error`-severity diagnostic in the result |
| `AG-VR-11` | The semantic section admits only the six semantic change classes, the textual section only the three textual classes; `wording_only_change` sets `semantic_equivalent` true |
| `AG-VR-12` | A bridge operation returns `supported: false` with a non-null reason and a null foreign object, or `supported: true` with a non-null object and a null reason |
| `AG-VR-13` | `tir_validate_canonicalize` accepts a structured TIR object only, rejects a non-canonical TIR with `AGENT-ERR-NON-CANONICAL-TIR`, and returns the versioned `tir_hash`, `source_revision` and `provenance` |
| `AG-VR-14` | An attempt to write a negative-list resource is rejected with `AGENT-ERR-UNAUTHORIZED` before the operation runs |
| `AG-VR-15` | Every `digest_record` is the versioned record of [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md); a bare digest string is rejected |
| `AG-VR-16` | A diagnostics object is the closed schema `1.2` envelope and its `code` is a registry member; `remediation.applicability` is one of the four grades |
| `AG-VR-17` | Operations with `ok: true` whose subject fails to parse, type-check, verify or pass tests set `success` or `valid` false and return diagnostics |
| `AG-VR-18` | Every list in a result has a deterministic order and no duplicate entry key; any `result` echoing a revision names it |

### 13.2 Conformance IDs

| Conformance ID | Covers |
|---|---|
| `AG-01` | Envelope members and version members of request and response (`AG-VR-01`) |
| `AG-02` | Closed operation enum and `AGENT-ERR-UNKNOWN-OP` (`AG-VR-02`) |
| `AG-03` | Closed per-operation parameters; unknown member rejected (`AG-VR-03`) |
| `AG-04` | Closed response forms: `result` only on `ok: true`, `error` only on `ok: false` (`AG-VR-04`) |
| `AG-05` | Closed error code enum and error shape (`AG-VR-05`) |
| `AG-06` | `request_id` verbatim echo and determinism, no varying member (`AG-VR-06`, `AG-VR-07`) |
| `AG-07` | Typed patch target space, negative list rejection and host-path rejection (`AG-VR-08`, `AG-VR-14`) |
| `AG-08` | Typed patch record shape, atomic apply and re-validate (`AG-VR-09`, `AG-VR-10`) |
| `AG-09` | Semantic and textual diff sections, partition and wording-only rule (`AG-VR-11`) |
| `AG-10` | Bridge operations `supported: false` shape (`AG-VR-12`) |
| `AG-11` | TIR validate and canonicalize: structured object only, non-canonical rejection, provenance and hash (`AG-VR-13`) |
| `AG-12` | Digest record shape, diagnostics projection and remediation grades (`AG-VR-15`, `AG-VR-16`) |
| `AG-13` | `run_*` operations return `ok: true` with failure diagnostics and `success` or `valid` false (`AG-VR-17`) |
| `AG-14` | Deterministic ordering and revision echo (`AG-VR-18`) |

## 14. Examples

The examples below validate against [spec/agent/themis-agent-api.schema.json](themis-agent-api.schema.json) with draft 2020-12. The same records are the fixture files under `spec/agent/fixtures/`; the check tool validates both and checks that each fixture equals its block here.

### 14.1 `parse_validate` request and response

```json
{
  "record_kind": "themis.agent_request.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-parse-001",
  "op": "parse_validate",
  "parameters": {
    "source": "fn main() -> Int {\n  return 42\n}\n"
  }
}
```

```json
{
  "record_kind": "themis.agent_response.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-parse-001",
  "op": "parse_validate",
  "ok": true,
  "result": {
    "valid": true,
    "source_revision": "rev-0001",
    "diagnostics": [],
    "canonical_source": "fn main() -> Int {\n  return 42\n}\n"
  }
}
```

### 14.2 `apply_typed_patch` request and response

```json
{
  "record_kind": "themis.agent_request.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-patch-001",
  "op": "apply_typed_patch",
  "parameters": {
    "source_revision": "rev-0001",
    "patches": [
      {
        "op": "replace",
        "target": { "symbol_id": "sym:main" },
        "text": "return 7",
        "expected_old_hash": null
      }
    ]
  }
}
```

```json
{
  "record_kind": "themis.agent_response.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-patch-001",
  "op": "apply_typed_patch",
  "ok": true,
  "result": {
    "source_revision": "rev-0002",
    "applied_patches": [
      {
        "patch_index": 0,
        "target": { "symbol_id": "sym:main" },
        "old_hash": "1111111111111111111111111111111111111111111111111111111111111111",
        "new_hash": "2222222222222222222222222222222222222222222222222222222222222222"
      }
    ],
    "diagnostics": []
  }
}
```

### 14.3 `semantic_diff` request and response

```json
{
  "record_kind": "themis.agent_request.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-diff-001",
  "op": "semantic_diff",
  "parameters": {
    "base_source_revision": "rev-0001",
    "target_source_revision": "rev-0002"
  }
}
```

```json
{
  "record_kind": "themis.agent_response.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-diff-001",
  "op": "semantic_diff",
  "ok": true,
  "result": {
    "base_source_revision": "rev-0001",
    "target_source_revision": "rev-0002",
    "semantic": {
      "semantic_equivalent": false,
      "change_kinds": ["observable_semantic_change"],
      "facts": {
        "symbols": [],
        "signatures": [],
        "types": [
          {
            "subject_id": "sym:main",
            "before": "Int",
            "after": "Int",
            "changed": false,
            "semantic_equivalent": true
          }
        ],
        "effects": [],
        "capabilities": [],
        "ownership_lifetimes": []
      }
    },
    "textual": {
      "change_kinds": ["textual_source_change"],
      "entries": [
        {
          "entry_id": "e1",
          "change_kind": "textual_source_change",
          "subject_id": "sym:main",
          "semantic_equivalent": false
        }
      ]
    }
  }
}
```

### 14.4 `tir_validate_canonicalize` request and non-canonical error response

```json
{
  "record_kind": "themis.agent_request.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-tir-001",
  "op": "tir_validate_canonicalize",
  "parameters": {
    "tir": { "tir_schema_version": "0.0.8", "functions": [] },
    "source_revision": "rev-0002",
    "provenance": {
      "producer": "themis-tir-lower",
      "producer_version": "0.0.1"
    }
  }
}
```

```json
{
  "record_kind": "themis.agent_response.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-tir-001",
  "op": "tir_validate_canonicalize",
  "ok": false,
  "error": {
    "code": "AGENT-ERR-NON-CANONICAL-TIR",
    "message": "TIR supplied is not in canonical form and was rejected",
    "details": {
      "canonical_form_version": "0.0.8"
    }
  }
}
```

### 14.5 Negative authority: a patch targeting a policy file is rejected

```json
{
  "record_kind": "themis.agent_request.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-patch-002",
  "op": "apply_typed_patch",
  "parameters": {
    "source_revision": "rev-0001",
    "patches": [
      {
        "op": "replace",
        "target": { "path": "policy/THEMIS-GOVERNANCE-POLICY.md" },
        "text": "updated policy text",
        "expected_old_hash": null
      }
    ]
  }
}
```

```json
{
  "record_kind": "themis.agent_response.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "request_id": "req-patch-002",
  "op": "apply_typed_patch",
  "ok": false,
  "error": {
    "code": "AGENT-ERR-UNAUTHORIZED",
    "message": "Write outside the agent authority matrix was rejected",
    "details": {
      "negative_list_entry": "N-02",
      "resource": "promotion policy"
    }
  }
}
```

## 15. Recorded design decisions

The following decisions are recorded here so that a later reader does not take them for borrowed rules:

1. **Two record kinds, one schema version.** Requests and responses are one family under one schema version `1.0`, closed per operation through `oneOf` branches. A change to any branch bumps the envelope schema version; the artifact version (0.0.1) follows the release-set PATCH/MINOR rules separately.
2. **Validation stage order.** Sections 3 and 4 fix a single order so that an invalid request has one deterministic error code instead of a choice between schema, unknown-op and authority failures.
3. **`ok: true` for subject failures.** Parse, type, verify and test failures are results with diagnostics, not protocol errors. This keeps `AGENT-ERR-*` for the protocol layer only and lets the agent repair loop consume diagnostics from one place.
4. **No `allow_invalid`, no whole-file write, no host path.** The typed patch list is the only ANS write, is atomic, is re-validated after apply, and resolves only inside the module ANS source tree. `path` targets are relative source paths; an absolute or traversing path is rejected (`AG-VR-08`).
5. **TIR is structured, canonical and versioned.** The TIR object is a foreign record of THEMIS-TIR-SCHEMA-001 0.0.8; the operation refuses text and refuses non-canonical input; the canonical form and schema versions are pinned in the result.
6. **`error.details` is the only open object**, documented per code; the diagnostic `remediation.span.file` is nullable with `null` meaning the diagnostic `span.file`, which is the one projection deviation from [THEMIS-DIAG-REG-001 §1.2](../diagnostics/themis-diagnostics-registry.md) where the member is optional and recorded as closed-world here.
7. **Determinism.** Responses carry no time, duration or host data; the versioned digest record is the only hash form; list order is fixed.
8. **Bridge operations.** `translator_report` and `runtime_state_trace` are in the closed enum from `1.0` and return `supported: false` until Stage E and Stage F implementations exist.
9. **Mapping.** Section 1.1 records that the semantic-versus-textual partition is [THEMIS-TRANSLATION-SPEC-001 §10](../translation/themis-translation-spec.md) and not [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md), which owns the shared canonical serialization.

## 16. Compatibility and revision history

| Artifact version | Date | Change |
|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication: envelope `themis.agent_request.v1` and `themis.agent_response.v1` (schema version `1.0`, canonicalization `jcs-rfc8785-1`), closed operation enum of seventeen operations covering every required operation of [THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md), closed error code enum of nine `AGENT-ERR-*` codes, the agent authority rules and negative list `N-01` to `N-07` of [THEMIS-ARCH-LANG-001 §5.10](../architecture/themis-architecture-spec.md), typed patch contract, TIR validate and canonicalize contract, semantic and textual diff partition of [THEMIS-TRANSLATION-SPEC-001 §10](../translation/themis-translation-spec.md), diagnostics projection of schema `1.2`, bridge operations, validation rules `AG-VR-01` to `AG-VR-18`, conformance IDs `AG-01` to `AG-14`, JSON Schema and ten fixture records. |

The artifact is version 0.0.1 and its envelope schema version is 1.0. A future change to a response schema follows [THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md) and the versioning rules of [THEMIS-VERSION-001](../compatibility/versioning-policy.md); any field addition or removal bumps `schema_version` ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)).
