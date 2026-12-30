# Themis Diagnostics Schema and Code Registry

**Document ID:** THEMIS-DIAG-REG-001  
**Version:** 0.0.1  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §13  
**Date:** 30 December 2026  
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001 §13](../language/themis-language-design-spec.md))  
**Decision record:** [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)

This is the versioned companion artifact required by [THEMIS-LANG-LDS-001 §13](../language/themis-language-design-spec.md)
and decided by [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md). It publishes the
versioned JSON diagnostics schema and the additive-only diagnostic code registry
that the compiler and the verifier use for every diagnostic. The machine-readable
copy of the registry is [`registry.json`](registry.json); this document is the
normative prose and the two files MUST agree.

The diagnostic envelope and span syntax are owned by
[spec/grammar/diagnostics.md §1 and §2](../grammar/diagnostics.md) and are not
restated here. The reference syntax templates are owned by
[spec/grammar/diagnostics.md §3](../grammar/diagnostics.md). This artifact adds
the closed enumerations, the remediation applicability grading, the full code
registry for all five categories and the conformance-ID to code map.

## 1. Schema

- **`schema_version`:** `1.0`. Every diagnostic carries `schema_version` and
  validates against this schema. The schema version moves under
  [THEMIS-VERSION-001](../compatibility/versioning-policy.md) separately from the
  release-set version and from `registry_version`.
- **Envelope fields:** the syntax and span rules are in
  [spec/grammar/diagnostics.md §1 and §2](../grammar/diagnostics.md); the field
  list below is the registry-side summary for every category.

| Field | Type | Required | Rule |
|---|---|---|---|
| `schema_version` | string | mandatory | Diagnostics schema version; `1.0` in this registry version. |
| `code` | string | mandatory | One code from the registry in §2; an unregistered code is rejected. |
| `severity` | string | mandatory | Member of the closed `severity` enumeration below. |
| `category` | string | mandatory | Member of the closed `category` enumeration below. |
| `span` | object | mandatory | Source range `{file, start_byte, end_byte, start_line, start_col, end_line, end_col}` per [spec/grammar/diagnostics.md §2](../grammar/diagnostics.md). |
| `subject` | object or null | mandatory key | Semantic subject symbol ID required by [THEMIS-LANG-LDS-001 §13](../language/themis-language-design-spec.md); null when the diagnostic has no symbol subject. |
| `expected` | list of strings | mandatory | The expected token set, type or form. |
| `actual` | string | mandatory | The offending spelling, type or observed value. |
| `constraints` | list of strings | mandatory | The rule, bound or limit that was violated. |
| `related` | list of spans or diagnostics | mandatory | Related occurrences, for example the first occurrence of a duplicate declaration; empty list when none. |
| `remediation` | object or null | mandatory key | Null when no fix exists; otherwise `{span, replacement, applicability}` with `applicability` from the closed enumeration below. |
| `rendered` | string | mandatory | Text view derived only from the structured fields and governed by TCTL ([THEMIS-TRANSLATION-SPEC-001 §8](../translation/themis-translation-spec.md)). |

### 1.1 Closed enumerations

- **`severity`** is the closed enumeration `{error, warning, info, hint}`. No other
  spelling is valid. Every code in this registry version has severity `error`; the
  other members stay reserved for future codes in an additive registry change.
- **`category`** is the closed enumeration
  `{syntax, type, coherence, budget, monomorphization}` (additive). A new member is
  added only by an additive registry change with a new `registry_version`; an
  existing member is never removed or renamed within `schema_version` `1.x`.

### 1.2 Remediation applicability

`remediation.applicability` is the closed enumeration of four grades defined by
[DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md):

| Grade | Meaning | Auto-applied? |
|---|---|---|
| `MachineApplicable` | The edit is mechanical and preserves intent. | Yes, by the agent repair loop. |
| `MaybeIncorrect` | The edit is a plausible repair that a reviewer must confirm. | No. |
| `HasPlaceholders` | The edit inserts a placeholder the author must fill. | No. |
| `Unspecified` | The diagnostic carries no structured fix. | No. |

Only a `MachineApplicable` edit may be applied automatically; every other grade is
surfaced for review. A model-generated hint is never the primary remediation
surface ([DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)).

### 1.3 Additive-only registry rule

Within `schema_version` `1.x` the code set is additive-only:

- **Add:** one or more new codes, or a new `category` member, with a new
  `registry_version` and a revision-history row in this document and in
  `registry.json`.
- **Remove or rename:** never within `schema_version` `1.x`; a removal or rename
  requires a new major `schema_version`.
- **Change of meaning:** a code keeps its meaning within `schema_version` `1.x`; a
  meaning change is treated as a rename and needs a new major `schema_version`.
- Every emitted `code` MUST exist in `registry.json`; a diagnostic with an
  unregistered code is rejected (`DIAG-REG-01`).

## 2. Diagnostic code registry

The table below is the full registry for this version: 52 codes across the five
categories (syntax 19, type 20, coherence 3, budget 5, monomorphization 5). Every
code has severity `error`. The syntax rows summarize the 19 templates owned by
[spec/grammar/diagnostics.md §3](../grammar/diagnostics.md); the remaining rows
name codes used by the later stages.

| Code | Category | Severity | Title | Emitted by |
|---|---|---|---|---|
| `SYN-ATOMIC-TIER-INVALID` | syntax | error | Atomic ordering is not seq or relaxed | parser (parse-tree check) |
| `SYN-DISALLOWED-TOKEN` | syntax | error | Token is not allowed by the punctuation allowlist or its position | parser |
| `SYN-DUPLICATE-FIELD` | syntax | error | Record declaration or literal repeats a field name | parser (parse-tree check) |
| `SYN-EXCLUDED-CONSTRUCT` | syntax | error | Reserved excluded-V1 word appears in source | lexer |
| `SYN-EXPECTED-EXPR` | syntax | error | Expected an expression | parser |
| `SYN-EXPECTED-IDENT` | syntax | error | Expected an identifier | parser |
| `SYN-EXPECTED-KEYWORD` | syntax | error | Expected a required keyword | parser |
| `SYN-EXPECTED-TOKEN` | syntax | error | Expected a token from the allowed set | parser |
| `SYN-EXPECTED-TYPE` | syntax | error | Expected a type | parser |
| `SYN-INVALID-ESCAPE` | syntax | error | String escape sequence is malformed | lexer |
| `SYN-MISSING-EFFECTS` | syntax | error | Function signature omits the effects clause | parser |
| `SYN-MISSING-TYPE-ANNOTATION` | syntax | error | Missing type annotation at a signature boundary | parser |
| `SYN-NESTING-DEPTH` | syntax | error | Nesting exceeds the parser depth limit | parser (nesting guard) |
| `SYN-NON-ASCII-CHARACTER` | syntax | error | Non-ASCII byte appears in source text | parser |
| `SYN-RESERVED-KEYWORD` | syntax | error | Keyword used where an identifier is required | parser |
| `SYN-UNEXPECTED-EOF` | syntax | error | Input ends inside an unfinished construct | parser |
| `SYN-UNEXPECTED-TOKEN` | syntax | error | Token is not accepted in this context | parser |
| `SYN-UNTERMINATED-BLOCK` | syntax | error | Block is not closed with end | parser |
| `SYN-UNTERMINATED-STRING` | syntax | error | String literal is not closed before end of line | parser |
| `TYP-ARITY-MISMATCH` | type | error | Type or call arity does not match the declaration | type checker |
| `TYP-ARRAY-SIZE` | type | error | Array size is not a valid constant | type checker |
| `TYP-CONFLICTING-INFERENCE` | type | error | Local inference yields conflicting types | type checker |
| `TYP-DUPLICATE-DECL` | type | error | Declaration name is already declared in scope | type checker |
| `TYP-EXPORT-INVALID` | type | error | Export entry does not match a declaration or version | type checker |
| `TYP-IMMUTABLE-ASSIGN` | type | error | Assignment targets an immutable binding | type checker |
| `TYP-IMPL-SIGNATURE-MISMATCH` | type | error | Impl signature does not match the trait declaration | type checker |
| `TYP-MISMATCH` | type | error | Value type does not match the expected type | type checker |
| `TYP-MISSING-FIELD` | type | error | Record or variant value misses a required field | type checker |
| `TYP-NON-EXHAUSTIVE-MATCH` | type | error | Match patterns do not cover all values | type checker |
| `TYP-NOT-CALLABLE` | type | error | Callee is not a function type | type checker |
| `TYP-NOT-CONSTANT` | type | error | Expression is not a compile-time constant | type checker |
| `TYP-OPERATOR-MISMATCH` | type | error | Operand types are not valid for the operator | type checker |
| `TYP-PATTERN-MISMATCH` | type | error | Pattern does not match the scrutinee type | type checker |
| `TYP-RETURN-MISMATCH` | type | error | Returned value does not match the declared return type | type checker |
| `TYP-TRAIT-BOUND-NOT-SATISFIED` | type | error | Type does not satisfy the required trait bound | type checker |
| `TYP-UNKNOWN-FIELD` | type | error | Field name does not exist on the record type | type checker |
| `TYP-UNKNOWN-NAME` | type | error | Name is not bound in scope | type checker |
| `TYP-UNKNOWN-TYPE` | type | error | Type name is not declared | type checker |
| `TYP-UNRESOLVED-INFERENCE` | type | error | Local inference cannot determine the type | type checker |
| `COH-GEN-OVERLAP` | coherence | error | Reload would overlap or orphan a live impl | coherence checker (load-time check) |
| `COH-ORPHAN` | coherence | error | Impl is neither for a local trait nor a local type | coherence checker |
| `COH-OVERLAP` | coherence | error | Two impls overlap for the same type and trait pair | coherence checker |
| `BUDGET-CYCLE` | budget | error | Type or const evaluation cycle exceeds the budget | budget checker |
| `BUDGET-DEPTH-LIMIT` | budget | error | Type expansion depth exceeds the depth budget | budget checker |
| `BUDGET-FUEL-LIMIT` | budget | error | Const evaluation exceeds the fuel budget | budget checker (const evaluator) |
| `BUDGET-OVERRIDE-UNBOUNDED` | budget | error | Budget override is not a finite declared value | budget checker (build-profile validation) |
| `BUDGET-TYPE-LENGTH-LIMIT` | budget | error | Type length exceeds the type-length budget | budget checker |
| `MONO-CYCLE` | monomorphization | error | Generic instantiation cycle does not terminate | monomorphization pass |
| `MONO-DEPTH-LIMIT` | monomorphization | error | Instantiation depth exceeds the per-item cap | monomorphization pass |
| `MONO-OVERRIDE-UNBOUNDED` | monomorphization | error | Monomorphization cap override is not finite | monomorphization pass (cap validation) |
| `MONO-SIZE-LIMIT` | monomorphization | error | Generated code size or build time exceeds the cap | monomorphization pass |
| `MONO-SPEC-LIMIT` | monomorphization | error | Specializations per generic item exceed the cap | monomorphization pass |

## 3. Conformance-ID to code map

The conformance test IDs of the related decision records map to the registry
codes below. A row without a diagnostic code asserts a schema, metadata or
adapter property and emits no diagnostic of its own.

### 3.1 DR-LDS-O04 (trait coherence and impl identity)

Source: [DR-LDS-O04](../../docs/decisions/DR-LDS-O04.md).

| Conformance test ID | Registry code or outcome |
|---|---|
| `COH-ORPHAN-01` | `COH-ORPHAN` |
| `COH-OVERLAP-01` | `COH-OVERLAP` |
| `COH-FUND-01` | `COH-ORPHAN` (the fundamental-type list is empty, so a wrapper never makes a foreign type local) |
| `COH-UNIQUE-01` | No diagnostic code; the test asserts the `impl_selection` table has one selected impl per (type, trait) pair and no silent selection |
| `COH-GEN-01` | `COH-GEN-OVERLAP` (load-time rejection of a reload that overlaps or orphans a live impl) |
| `COH-SPEC-NEG-01` | Parse-level `SYN-EXCLUDED-CONSTRUCT` (specialization marker is a reserved excluded-V1 word) |
| `COH-NEGIMPL-01` | Parse-level `SYN-EXCLUDED-CONSTRUCT` (negative impl is a reserved excluded-V1 word) |

### 3.2 DR-LDS-O11 (compile-time evaluation budgets)

Source: [DR-LDS-O11](../../docs/decisions/DR-LDS-O11.md).

| Conformance test ID | Registry code or outcome |
|---|---|
| `BUDGET-DEPTH-01` | `BUDGET-DEPTH-LIMIT` |
| `BUDGET-TYPE-01` | `BUDGET-TYPE-LENGTH-LIMIT` |
| `BUDGET-FUEL-01` | `BUDGET-FUEL-LIMIT` |
| `BUDGET-CYCLE-01` | `BUDGET-CYCLE` |
| `BUDGET-OVR-01` | `BUDGET-OVERRIDE-UNBOUNDED` for a rejected unbounded override; an accepted finite override emits no diagnostic and is recorded in TIR metadata |
| `BUDGET-META-01` | No diagnostic code; asserts the `compile_time_budgets` record in TIR metadata |
| `BUDGET-DET-01` | No dedicated code; asserts repeated runs emit the same `BUDGET-*` code |
| `E15` | Experiment; report-only, no diagnostic code |

### 3.3 DR-LDS-O12 (monomorphization caps)

Source: [DR-LDS-O12](../../docs/decisions/DR-LDS-O12.md).

| Conformance test ID | Registry code or outcome |
|---|---|
| `MONO-DEPTH-01` | `MONO-DEPTH-LIMIT` |
| `MONO-SPEC-01` | `MONO-SPEC-LIMIT` |
| `MONO-SIZE-01` | `MONO-SIZE-LIMIT` |
| `MONO-CYCLE-01` | `MONO-CYCLE` |
| `MONO-CAP-META-01` | No diagnostic code; asserts the `monomorphization_caps` record and the specialization identities in TIR metadata |
| `MONO-OVR-01` | `MONO-OVERRIDE-UNBOUNDED` for a rejected unbounded override; an accepted finite override emits no diagnostic and is recorded in TIR metadata |
| `MONO-SHARE-01` | No diagnostic code; asserts an explicit shared-code declaration with equivalence evidence and rejects silent deduplication |
| `MONO-NOFALLBACK-01` | The matching `MONO-*` cap code on a cap hit, with no fallback lowering |
| `E15` | Experiment; report-only, no diagnostic code |

### 3.4 DR-LDS-D12 (diagnostics schema, enums, remediation and adapters)

Source: [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md).

| Conformance test ID | Schema element |
|---|---|
| `DIAG-SCHEMA-01` | Every diagnostic validates against schema `1.0` and carries `schema_version` |
| `DIAG-REG-01` | Every `code` is a member of `registry.json`; an unregistered code is rejected |
| `DIAG-ENUM-01` | `severity` and `category` are the closed enumerations of §1.1 |
| `DIAG-REMED-01` | `remediation` uses `{span, replacement, applicability}` with the four grades of §1.2; only `MachineApplicable` is auto-applied |
| `DIAG-SNAP-01` | Golden snapshots keyed by stable `code` match across repeated runs |
| `DIAG-LSP-01` | Lossless LSP 3.17 adapter of the envelope |
| `DIAG-SARIF-01` | Lossless SARIF 2.1.0 adapter of the envelope |
| `DIAG-TEXT-01` | `rendered` is derived from the structured fields and governed by TCTL |
| `E17` | Experiment; report-only, no diagnostic code |

### 3.5 DR-LDS-O14 (V1 supported subset)

Source: [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md). A program that uses a
construct outside the closed V1 subset is rejected with a registered diagnostic
code. The 18 reserved excluded-V1 words (`macro`, `handler`, `detached`,
`implicit`, `operator`, `overload`, `special`, `negative`, `refine`, `dependent`,
`where`, `typelevel`, `label`, `secret`, `taint`, `spawn`, `convert`, `abbrev`)
are rejected at parse level with `SYN-EXCLUDED-CONSTRUCT`; other out-of-subset
forms map to the category code of the check that rejects them.

## 4. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 30 December 2026 | Initial publication of the diagnostics schema (schema_version 1.0), closed severity and category enumerations, four-grade remediation applicability, additive-only registry rule, 52-code registry (syntax 19, type 20, coherence 3, budget 5, monomorphization 5) and the conformance-ID to code map for DR-LDS-O04, DR-LDS-O11, DR-LDS-O12, DR-LDS-D12 and DR-LDS-O14. | THEMIS-DIAG-REG-001 |
