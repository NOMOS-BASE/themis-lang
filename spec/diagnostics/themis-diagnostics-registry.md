# Themis Diagnostics Schema and Code Registry

**Document ID:** THEMIS-DIAG-REG-001  
**Version:** 0.0.3  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §13  
**Date:** 31 December 2026  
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
registry for all six categories, the runtime-check diagnostic record shape, the
golden snapshot scheme and the lossless LSP 3.17 and SARIF 2.1.0 adapter mapping,
and the conformance-ID to code map.

This registry version publishes schema_version `1.1` and registry_version `0.0.3`:
73 codes across six categories (syntax 32, type 20, coherence 3, budget 5,
monomorphization 5, tir 8). Two fixtures under `spec/diagnostics/fixtures/` carry
schema_version `1.1` as well; the third fixture is the runtime-check record of §5.

## 1. Schema

- **`schema_version`:** `1.1`. Every diagnostic carries `schema_version` and
  validates against this schema. The schema version moves under
  [THEMIS-VERSION-001](../compatibility/versioning-policy.md) separately from the
  release-set version and from `registry_version`. Schema `1.1` is a MINOR,
  additive change from `1.0`; §1.5 records the change.
- **Envelope fields:** the syntax and span rules are in
  [spec/grammar/diagnostics.md §1 and §2](../grammar/diagnostics.md); the field
  list below is the registry-side summary for every category.

| Field | Type | Required | Rule |
|---|---|---|---|
| `schema_version` | string | mandatory | Diagnostics schema version; `1.1` in this registry version. |
| `code` | string | mandatory | One code from the registry in §2; an unregistered code is rejected. |
| `severity` | string | mandatory | Member of the closed `severity` enumeration below. |
| `category` | string | mandatory | Member of the closed `category` enumeration below. |
| `span` | object | mandatory | Source range `{file, start_byte, end_byte, start_line, start_col, end_line, end_col}` per [spec/grammar/diagnostics.md §2](../grammar/diagnostics.md). |
| `subject` | string or null | mandatory key | Stable symbol ID of the semantic subject required by [THEMIS-LANG-LDS-001 §13](../language/themis-language-design-spec.md); null when the diagnostic has no symbol subject. |
| `expected` | list of strings | mandatory | The expected token set, type or form; empty list when the diagnostic has no expected value. |
| `actual` | string | mandatory | The offending spelling, type or observed value. |
| `constraints` | list of strings | mandatory | The rule, bound or limit that was violated; empty list when none. |
| `related` | list of spans or diagnostics | mandatory | Related occurrences, for example the first occurrence of a duplicate declaration; empty list when none. |
| `remediation` | object or null | mandatory key | Null when no fix exists; otherwise `{span, replacement, applicability}` with `applicability` from the closed enumeration below (§1.2). |
| `rendered` | string | mandatory | Text view derived only from the structured fields by the formula of §1.4 (TCTL, [THEMIS-TRANSLATION-SPEC-001 §8](../translation/themis-translation-spec.md)). |

A diagnostics document that lacks `schema_version` or carries a value other than
`1.1` is rejected (`DIAG-SCHEMA-01`). The required key set is closed: the keys
above are the complete envelope, and no other key is valid. The fixture
`spec/diagnostics/fixtures/diagnostic-1.1.json` is one schema `1.1` envelope; its
exact content appears in §4.

### 1.1 Closed enumerations

- **`severity`** is the closed enumeration `{error, warning, info, hint}`. No other
  spelling is valid. Every code in this registry version has severity `error`; the
  other members stay reserved for future codes in an additive registry change.
- **`category`** is the closed enumeration
  `{syntax, type, coherence, budget, monomorphization, tir}` (six members). The
  member `tir` is added in registry version `0.0.2`; a category addition is an
  additive registry change under §1.3 and does not require a new major schema
  version. A new member is added only by an additive registry change with a new
  `registry_version`; an existing member is never removed or renamed within
  `schema_version` `1.x`.
- **`span`** keeps the shape of [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md):
  `{file, start_byte, end_byte, start_line, start_col, end_line, end_col}`.
  `start_byte` and `end_byte` are zero-based byte offsets with `end_byte`
  exclusive; lines and columns are one-based; source is ASCII-only, so one byte is
  one character and one column ([spec/grammar/diagnostics.md §2](../grammar/diagnostics.md)).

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

A `remediation` object has exactly the keys `span`, `replacement` and
`applicability`:

- `span` has `start_byte` and `end_byte` and MAY carry `file`; when `file` is
  absent, the remediation span is in the diagnostic `span.file`.
- `replacement` is an ASCII string. For `HasPlaceholders` it contains a placeholder
  the author must fill and is not expected to parse until the author fills it.
- `Unspecified` is the grade of a remediation object that records the fix slot
  without a usable edit: `replacement` is the empty string and `span` is zero-width
  (`start_byte` equals `end_byte`). A diagnostic with no fix at all carries
  `remediation: null`.

The fixture `spec/diagnostics/fixtures/remediation-grades.json` has one example of
each applicability grade; its exact content appears in §4.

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

### 1.4 Rendered text rule

Every emitter -- compiler, verifier and runtime-check -- MUST derive `rendered`
from the structured fields by exactly one formula (TCTL,
[THEMIS-TRANSLATION-SPEC-001 §8](../translation/themis-translation-spec.md)). No
other short form is valid for schema `1.1`.

When `expected` is a non-empty list:

```text
line <start_line>:<start_col>: <code>: expected <expected joined by " or ">, found <actual>
```

When `expected` is the empty list:

```text
line <start_line>:<start_col>: <code>: found <actual>
```

Rules:

1. `<start_line>` and `<start_col>` are the one-based `start_line` and `start_col`
   of `span`; the formula uses the start position only.
2. `<code>` is the `code` string exactly.
3. When `expected` is non-empty, its entries are joined by the literal ` or ` in
   list order and the clause is `expected <joined>, found <actual>`.
4. When `expected` is empty, the `expected ... ,` clause is dropped and the text
   after `<code>: ` is `found <actual>` as in the second form.
5. `<actual>` is the `actual` string exactly.
6. `rendered` carries no other field of the diagnostic; `subject`, `constraints`,
   `related` and `remediation` are not rendered. All ingredients are ASCII by the
   schema, so `rendered` is ASCII.
7. Every existing emitter that uses another text form, including the earlier short
   syntax form `line <L>:<C>: expected ..., found ...` without the code, MUST be
   migrated to this formula. The short form is retired for schema `1.1`; the
   emitter migration is an implementation change tracked separately and does not
   change this formula.

Examples:

- `expected` `["seq", "relaxed"]`, `actual` `acquire`, span start `7:13`, code
  `SYN-ATOMIC-TIER-INVALID`:
  `line 7:13: SYN-ATOMIC-TIER-INVALID: expected seq or relaxed, found acquire`.
- `expected` `[]`, `actual` `EOF`, span start `9:1`, code
  `SYN-UNTERMINATED-BLOCK`:
  `line 9:1: SYN-UNTERMINATED-BLOCK: found EOF`.
- `expected` `["0.0.5"]`, `actual` `missing`, span start `1:1`, code `TIR-21`:
  `line 1:1: TIR-21: expected 0.0.5, found missing`.

### 1.5 Schema version 1.1 (MINOR additive from 1.0)

Schema `1.1` is a MINOR, additive change from `1.0` under
[THEMIS-VERSION-001 §5.1](../compatibility/versioning-policy.md). No field is
removed or renamed, no code is removed or renamed and no meaning changes.

- **`subject` key:** the envelope carries the mandatory key `subject` of type
  string or null: the stable symbol ID of the semantic subject when one exists,
  null when the diagnostic has no symbol subject. A `1.0`-style record without
  `subject` validates under `1.1` after adding `subject: null`.
- **`category` member `tir`:** the closed enumeration gains `tir` for the eight
  TIR diagnostic codes of §2.
- **`rendered` formula:** the formula of §1.4 is fixed for `1.1`. A record that
  renders in the earlier short form is not a valid `1.1` document.
- **Span shape:** unchanged from `1.0`: `file`, `start_byte`, `end_byte`,
  `start_line`, `start_col`, `end_line`, `end_col`.
- **Remediation:** unchanged from `1.0`: null or `{span, replacement,
  applicability}` with the four grades of §1.2.

## 2. Diagnostic code registry

The table below is the full registry for this version: 73 codes across the six
categories (syntax 32, type 20, coherence 3, budget 5, monomorphization 5, tir 8).
Every code has severity `error`. The syntax rows summarize the 32 templates owned
by [spec/grammar/diagnostics.md §3](../grammar/diagnostics.md); the remaining rows
name codes used by the later stages. Registry version `0.0.3` is additive over
`0.0.2`: it adds 13 `syntax` codes for the grammar v1.1 part 1 productions; no
existing row changed. The machine-readable copy [`registry.json`](registry.json)
carries `registry_version` `0.0.3` and `schema_version` `1.1` and lists the same 73
codes sorted by code.

| Code | Category | Severity | Title | Emitted by |
|---|---|---|---|---|
| `SYN-AMBIGUOUS-LIFETIME` | syntax | error | Output reference lifetime is ambiguous under elision | parser (signature check) |
| `SYN-ATOMIC-TIER-INVALID` | syntax | error | Atomic ordering is not seq or relaxed | parser (parse-tree check) |
| `SYN-CANCEL-TOKEN-UNDECLARED` | syntax | error | Checkpoint names an undeclared cancel token | parser (scope check) |
| `SYN-CHILD-HANDLE-ESCAPE` | syntax | error | Child task handle is used outside its scope | parser (scope check) |
| `SYN-DISALLOWED-TOKEN` | syntax | error | Token is not allowed by the punctuation allowlist or its position | parser |
| `SYN-DUPLICATE-FIELD` | syntax | error | Record declaration or literal repeats a field name | parser (parse-tree check) |
| `SYN-EXCLUDED-CONSTRUCT` | syntax | error | Reserved excluded-V1 word appears in source | lexer |
| `SYN-EXPECTED-EXPR` | syntax | error | Expected an expression | parser |
| `SYN-EXPECTED-IDENT` | syntax | error | Expected an identifier | parser |
| `SYN-EXPECTED-KEYWORD` | syntax | error | Expected a required keyword | parser |
| `SYN-EXPECTED-TOKEN` | syntax | error | Expected a token from the allowed set | parser |
| `SYN-EXPECTED-TYPE` | syntax | error | Expected a type | parser |
| `SYN-INVALID-ESCAPE` | syntax | error | String escape sequence is malformed | lexer |
| `SYN-LIFETIME-UNDECLARED` | syntax | error | Lifetime/region name is not a declared lifetime parameter | parser (signature check) |
| `SYN-LOW-LEVEL-MISPLACED` | syntax | error | low_level marker appears outside module top level | parser (placement check) |
| `SYN-MISSING-ALLOCATOR` | syntax | error | Allocating operation omits the explicit allocator argument | parser (region check) |
| `SYN-MISSING-EFFECTS` | syntax | error | Function signature omits the effects clause | parser |
| `SYN-MISSING-LIFETIME-PARAM` | syntax | error | Reference signature omits a lifetime parameter and no elision case applies | parser (signature check) |
| `SYN-MISSING-SCOPE-JOIN` | syntax | error | Scope block has no join marker before end | parser (scope check) |
| `SYN-MISSING-SCOPE-POLICY` | syntax | error | Scope header omits the failure policy | parser (scope check) |
| `SYN-MISSING-SCOPE-TIMEOUT` | syntax | error | Scope header omits the timeout clause | parser (scope check) |
| `SYN-MISSING-TYPE-ANNOTATION` | syntax | error | Missing type annotation at a signature boundary | parser |
| `SYN-NESTING-DEPTH` | syntax | error | Nesting exceeds the parser depth limit | parser (nesting guard) |
| `SYN-NON-ASCII-CHARACTER` | syntax | error | Non-ASCII byte appears in source text | parser |
| `SYN-REGION-HANDLE-OUT-OF-SCOPE` | syntax | error | Region or arena handle is used outside its block | parser (region check) |
| `SYN-RESERVED-KEYWORD` | syntax | error | Keyword used where an identifier is required | parser |
| `SYN-SCOPE-TIMEOUT-INVALID` | syntax | error | Scope timeout unit or duration is invalid | parser (scope check) |
| `SYN-TASK-OUTSIDE-SCOPE` | syntax | error | Task block appears outside any scope block | parser (scope check) |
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
| `TIR-18` | tir | error | Document is not in canonical JSON (JCS) form | TIR pipeline (parse and canonical-form check) |
| `TIR-19` | tir | error | Block must have exactly one terminator | TIR validator |
| `TIR-20` | tir | error | Coverage marker pair is missing or invalid | TIR validator |
| `TIR-21` | tir | error | Document does not satisfy the closed-world schema | TIR validator (and verifier schema check) |
| `TIR-22` | tir | error | Reference, type or control-flow rule is not satisfied | TIR validator |
| `TIR-23` | tir | error | Hash digest record is invalid | TIR pipeline (digest record check) |
| `TIR-CBOR-01` | tir | error | Deterministic CBOR encoding or decoding defect | TIR pipeline (CBOR codec) |
| `TIR-HASH-01` | tir | error | Computed digest does not match the expected digest record | TIR pipeline (hash record check) |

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
| `DIAG-SCHEMA-01` | Every diagnostic validates against schema `1.1` and every diagnostics document carries `schema_version` (§1, §1.5, §4) |
| `DIAG-REG-01` | Every `code` is a member of `registry.json` (73 codes, §2); an unregistered code is rejected |
| `DIAG-ENUM-01` | `severity` and `category` are the closed enumerations of §1.1 (six categories including `tir`) |
| `DIAG-REMED-01` | `remediation` uses `{span, replacement, applicability}` with the four grades of §1.2; only `MachineApplicable` is auto-applied |
| `DIAG-SNAP-01` | Golden snapshots keyed by stable `code` match across repeated runs (§6.1) |
| `DIAG-LSP-01` | Lossless LSP 3.17 adapter of the envelope (§6.2 and §6.4) |
| `DIAG-SARIF-01` | Lossless SARIF 2.1.0 adapter of the envelope (§6.3 and §6.4) |
| `DIAG-TEXT-01` | `rendered` follows the formula of §1.4 (TCTL) |
| `E17` | Experiment; report-only, no diagnostic code |

### 3.5 DR-LDS-O14 (V1 supported subset)

Source: [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md). A program that uses a
construct outside the closed V1 subset is rejected with a registered diagnostic
code. The 18 reserved excluded-V1 words (`macro`, `handler`, `detached`,
`implicit`, `operator`, `overload`, `special`, `negative`, `refine`, `dependent`,
`where`, `typelevel`, `label`, `secret`, `taint`, `spawn`, `convert`, `abbrev`)
are rejected at parse level with `SYN-EXCLUDED-CONSTRUCT`; other out-of-subset
forms map to the category code of the check that rejects them.

### 3.6 TIR diagnostic codes (THEMIS-TIR-SCHEMA-001)

The eight `tir` codes of §2 carry the diagnostics of the TIR pipeline, the TIR
validator and the verifier schema check. Source:
[THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md).

| Code | TIR rule | TIR schema evidence |
|---|---|---|
| `TIR-18` | Canonical JSON (JCS) form; a non-canonical projection is rejected, never normalized | [THEMIS-TIR-SCHEMA-001 §2](../tir/themis-tir-schema.md); negative fixture TIR-N02 |
| `TIR-19` | A block has exactly one terminator | [THEMIS-TIR-SCHEMA-001 §1.7](../tir/themis-tir-schema.md) |
| `TIR-20` | Obligation coverage marker pair is present and valid | [THEMIS-TIR-SCHEMA-001 §1.8](../tir/themis-tir-schema.md) |
| `TIR-21` | Closed-world schema and version tuple (`tir_schema_version`, `canonical_form_version`) | [THEMIS-TIR-SCHEMA-001 §4](../tir/themis-tir-schema.md); negative fixture TIR-N01 |
| `TIR-22` | Reference, type and control-flow rule of the validated document | [THEMIS-TIR-SCHEMA-001 §1.2 to §1.6](../tir/themis-tir-schema.md) |
| `TIR-23` | Hash digest record shape `{canonicalization_version, hash_algorithm, digest}` | [THEMIS-TIR-SCHEMA-001 §3.4](../tir/themis-tir-schema.md) |
| `TIR-CBOR-01` | Deterministic CBOR encoding and decoding | [THEMIS-TIR-SCHEMA-001 §3.1](../tir/themis-tir-schema.md) |
| `TIR-HASH-01` | Computed digest equals the expected digest record | [THEMIS-TIR-SCHEMA-001 §3.3](../tir/themis-tir-schema.md) |

### 3.7 Grammar v1.1 part 1 (DR-LDS-O05, DR-LDS-O06, DR-LDS-O10, DR-LDS-D04)

Source: [spec/grammar/diagnostics.md §3](../grammar/diagnostics.md). The 13 syntax
codes added in registry version `0.0.3` cover the grammar v1.1 part 1 productions.

| Conformance test ID | Registry code or outcome |
|---|---|
| `LIF-NAMED-01` | `SYN-LIFETIME-UNDECLARED` for an undeclared lifetime name; `SYN-MISSING-LIFETIME-PARAM` for a missing lifetime with no elision case |
| `LIF-ELIDE-01` | No diagnostic; the restricted elision cases expand to the named form |
| `LIF-ELIDE-02` | `SYN-AMBIGUOUS-LIFETIME` |
| `REG-BLOCK-01` | `SYN-REGION-HANDLE-OUT-OF-SCOPE` for a handle used outside its block |
| `REG-ALLOC-01` | `SYN-MISSING-ALLOCATOR` |
| `TASK-SCOPE-01` | `SYN-TASK-OUTSIDE-SCOPE` |
| `TASK-JOIN-01` | `SYN-MISSING-SCOPE-JOIN`; `SYN-CHILD-HANDLE-ESCAPE` |
| `TASK-POLICY-01` | `SYN-MISSING-SCOPE-POLICY`; `SYN-MISSING-SCOPE-TIMEOUT`; `SYN-SCOPE-TIMEOUT-INVALID` |
| `TASK-CANCEL-01` | `SYN-CANCEL-TOKEN-UNDECLARED` |
| `TASK-NO-DETACH-01` | Parse-level `SYN-EXCLUDED-CONSTRUCT` (`spawn` remains a reserved excluded word) |
| `MM-TIER-01` | `SYN-ATOMIC-TIER-INVALID` |
| `low_level` placement | `SYN-LOW-LEVEL-MISPLACED` |

## 4. Diagnostics documents and fixtures

Every diagnostics document MUST carry `schema_version` `1.1` in its JSON: a
diagnostic envelope, a runtime-check record (§5) and a golden snapshot (§6.1). A
document without `schema_version` or with another value is rejected
(`DIAG-SCHEMA-01`). The registry file [`registry.json`](registry.json) carries
`registry_version` `0.0.3` and `schema_version` `1.1`.

The fixtures under `spec/diagnostics/fixtures/` are normative examples. Each file
parses as JSON and validates by hand against the section named below; the files
are examples, not a test suite.

| Fixture file | What it shows | Validates against |
|---|---|---|
| `spec/diagnostics/fixtures/diagnostic-1.1.json` | One schema `1.1` envelope for `SYN-ATOMIC-TIER-INVALID` with `subject: null`, the §1.4 rendered formula and a `MaybeIncorrect` remediation | §1, §1.1, §1.2, §1.4 |
| `spec/diagnostics/fixtures/remediation-grades.json` | One remediation object per applicability grade (four examples) | §1.2 |
| `spec/diagnostics/fixtures/runtime-check-record.json` | One `runtime_check` record with an embedded schema `1.1` diagnostic | §5, §1 |

### 4.1 Envelope fixture

```json
{
  "code": "SYN-ATOMIC-TIER-INVALID",
  "severity": "error",
  "category": "syntax",
  "span": {
    "file": "main.themis",
    "start_byte": 142,
    "end_byte": 149,
    "start_line": 7,
    "start_col": 13,
    "end_line": 7,
    "end_col": 20
  },
  "subject": null,
  "expected": ["seq", "relaxed"],
  "actual": "acquire",
  "constraints": ["two-tier atomics: seq or relaxed only"],
  "related": [],
  "remediation": {
    "span": {"start_byte": 142, "end_byte": 149},
    "replacement": "relaxed",
    "applicability": "MaybeIncorrect"
  },
  "rendered": "line 7:13: SYN-ATOMIC-TIER-INVALID: expected seq or relaxed, found acquire",
  "schema_version": "1.1"
}
```

### 4.2 Remediation-grade fixture

```json
{
  "schema_version": "1.1",
  "fixture": "remediation-grades",
  "examples": [
    {
      "grade": "MachineApplicable",
      "code": "SYN-MISSING-EFFECTS",
      "remediation": {
        "span": {"start_byte": 210, "end_byte": 210},
        "replacement": " effects none",
        "applicability": "MachineApplicable"
      }
    },
    {
      "grade": "MaybeIncorrect",
      "code": "SYN-ATOMIC-TIER-INVALID",
      "remediation": {
        "span": {"start_byte": 142, "end_byte": 149},
        "replacement": "relaxed",
        "applicability": "MaybeIncorrect"
      }
    },
    {
      "grade": "HasPlaceholders",
      "code": "SYN-MISSING-TYPE-ANNOTATION",
      "remediation": {
        "span": {"start_byte": 88, "end_byte": 88},
        "replacement": ": <type>",
        "applicability": "HasPlaceholders"
      }
    },
    {
      "grade": "Unspecified",
      "code": "SYN-UNEXPECTED-TOKEN",
      "remediation": {
        "span": {"start_byte": 64, "end_byte": 64},
        "replacement": "",
        "applicability": "Unspecified"
      }
    }
  ]
}
```

## 5. Runtime-check diagnostic record shape

A runtime check carries one record shared by the verifier and the runtime. The
record is the machine-readable form of the eight items required by
[THEMIS-ASSURANCE-SPEC-001 §14](../assurance/themis-assurance-spec.md); each item
maps to one field or field pair below. A claim that reports `status =
checked_runtime` references the record through `runtime_check_ids` and an
unresolved `check_id` makes the package invalid and fail-closed
([THEMIS-ASSURANCE-SPEC-001 §7 and §14](../assurance/themis-assurance-spec.md)).
A runtime check is not a static proof and MUST NOT be described as one.

The record is a closed object with exactly the keys below; any other key is
invalid. Its `schema_version` is `1.1`, the diagnostics schema version of §1.

| Field | Type | Required | Rule |
|---|---|---|---|
| `schema_version` | string | mandatory | `"1.1"`, the diagnostics schema version of §1. |
| `record_kind` | string | mandatory | `"runtime_check"`; a record with another value is not this shape. |
| `check_id` | string | mandatory | Stable identifier unique within the artifact; ASCII matching `^rc\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+\.[0-9]+$` (recommended form `rc.<function_id>.<block_id>.<ordinal>`). |
| `check_kind` | string | mandatory | Member of the closed enumeration of §5.1 (one level, no subtypes). |
| `condition` | string | mandatory | Non-empty ASCII description of the boolean condition that MUST hold at `program_point`; the check fails when the condition is false. |
| `program_point` | object | mandatory | Closed object `{"function": <f id>, "block": <b id>}` with optional `"instruction": <v id>`; `function` matches `^f[0-9]+$`, `block` matches `^b[0-9]+$`, `instruction` matches `^v[0-9]+$`; `instruction` is omitted for a block-level check. |
| `inputs` | array | mandatory | Array of closed objects `{"value": <v id>, "role": <role>}`; `value` matches `^v[0-9]+$`; `role` is a member of the closed enumeration of §5.2; an empty array is allowed when the condition reads no value. |
| `failure_behavior` | string | mandatory | Member of the closed enumeration of §5.3. |
| `mandatory` | boolean | mandatory | True when a language rule makes the check mandatory. |
| `policy_selected` | boolean | mandatory | True when a policy selects the check. Exactly one of `mandatory` and `policy_selected` MUST be true; both true or both false is invalid. |
| `removable_under` | string or null | mandatory key | Null when the check is not removable; otherwise the stable identifier of the static fact whose proof permits removal. A check with `mandatory: true` and `removable_under: null` MUST NOT be removed by an optimizer. |
| `evidence_ref` | object | mandatory | Closed object `{"artifact": <string>, "section": <string>}`; both non-empty ASCII; identifies where the check is present in the final artifact. |
| `diagnostic` | object | mandatory | A full schema `1.1` diagnostic object as defined in §1; its `code` MUST be a code of §2. A runtime-check failure diagnostic uses the `tir` category (`TIR-22`, reference, type or control-flow rule not satisfied) in this registry version, with severity `error`, `subject` set to the symbol ID of the function when known, and `rendered` by the formula of §1.4. |

### 5.1 Closed `check_kind` enumeration

| Member | Meaning |
|---|---|
| `bounds` | An index is within an array or slice extent. |
| `range` | A runtime integer is within a declared range. |
| `divide_by_zero` | The divisor of a division or remainder is non-zero. |
| `overflow` | An arithmetic result is within the declared integer range. |
| `atomic_alignment` | An atomic access target satisfies the declared alignment. |
| `region_escape` | A value does not escape its region scope at runtime. |
| `generation_reachability` | A handle generation is reachable and its generation is not released. |
| `capability_rights` | A capability use stays within its granted rights and lifetime. |
| `external_condition` | An external state condition (network, file, service response) holds. |
| `resource_quota` | A resource quota derived from current system state holds. |

### 5.2 Closed `inputs[].role` enumeration

| Member | Meaning |
|---|---|
| `operand` | Value consumed by the checked operation. |
| `index` | Index value checked against an extent. |
| `extent` | Extent or bound the index or offset is checked against. |
| `divisor` | Divisor of a division or remainder. |
| `base` | Base value or base address of an access. |
| `capacity` | Declared capacity of a buffer or quota. |
| `generation` | Generation identifier compared for reachability. |
| `handle` | Handle or reference value whose validity is checked. |

### 5.3 Closed `failure_behavior` enumeration

| Member | Meaning |
|---|---|
| `trap` | Machine trap of the execution tier; no unwinding. |
| `panic_record` | Recorded panic with a declared panic class ([DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md)). |
| `return_error` | The operation returns a typed error value (`Result` or `Option`); no process termination. |
| `abort` | Process abort; the default termination behavior of [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md), with no destructor run and no linear value or capability released. |

### 5.4 Assurance item to field map

| [THEMIS-ASSURANCE-SPEC-001 §14](../assurance/themis-assurance-spec.md) item | Record field |
|---|---|
| Check ID and kind | `check_id`, `check_kind` |
| Condition | `condition` |
| Program point | `program_point` |
| Inputs and dependencies | `inputs` |
| Failure result or termination behavior | `failure_behavior` |
| Mandatory or policy-selected | `mandatory`, `policy_selected` (exactly one true) |
| Removable under a proven static fact | `removable_under` |
| Evidence that the check is present in the final artifact | `evidence_ref` |

### 5.5 Runtime-check record fixture

`spec/diagnostics/fixtures/runtime-check-record.json` is one record for a
`bounds` check selected by policy, with the failure diagnostic embedded in schema
`1.1`:

```json
{
  "schema_version": "1.1",
  "record_kind": "runtime_check",
  "check_id": "rc.f0.b0.0",
  "check_kind": "bounds",
  "condition": "index v2 is less than extent v1",
  "program_point": {
    "function": "f0",
    "block": "b0",
    "instruction": "v2"
  },
  "inputs": [
    {"value": "v2", "role": "index"},
    {"value": "v1", "role": "extent"}
  ],
  "failure_behavior": "abort",
  "mandatory": false,
  "policy_selected": true,
  "removable_under": null,
  "evidence_ref": {
    "artifact": "artifact:hello.bytecode",
    "section": "function f0 block b0 instruction v2"
  },
  "diagnostic": {
    "schema_version": "1.1",
    "code": "TIR-22",
    "severity": "error",
    "category": "tir",
    "span": {
      "file": "hello.tir.json",
      "start_byte": 0,
      "end_byte": 384,
      "start_line": 1,
      "start_col": 1,
      "end_line": 1,
      "end_col": 385
    },
    "subject": "sym.hello.main",
    "expected": ["index in 0..3"],
    "actual": "7",
    "constraints": ["index value must be less than the array extent 4"],
    "related": [],
    "remediation": null,
    "rendered": "line 1:1: TIR-22: expected index in 0..3, found 7"
  }
}
```

## 6. Golden snapshots and lossless adapters

### 6.1 Golden snapshot scheme

- **Path:** `tests/diagnostics/snapshots/<category>/<code>.json`.
- **File content:** exactly one diagnostic JSON object in schema `1.1` including
  `rendered`; no wrapper object, ASCII, keys sorted by UTF-16 code units.
- **Key:** the `code` string and the `<category>` directory. The snapshot is keyed
  by the stable code, not by line number or by rendered text alone
  ([DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)).
- **Comparison:** deep-equal on every structured field and on `rendered`. The
  comparison operates on parsed JSON values, not raw bytes, so key order and
  whitespace do not fail a snapshot.
- **`DIAG-SNAP-01`:** regenerating the diagnostic twice from the same input yields
  byte-identical JSON, and the regenerated document is deep-equal to the committed
  snapshot.
- **Snapshot set:** at least three real diagnostics per
  [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md) (a type mismatch, a coherence
  overlap and a capability denial), each keyed by its registry code; for example
  `tests/diagnostics/snapshots/type/TYP-MISMATCH.json` and
  `tests/diagnostics/snapshots/coherence/COH-OVERLAP.json`.
- The snapshot files and the harness are test artifacts; this artifact fixes the
  path, the file shape, the key and the comparison rule only.

### 6.2 LSP 3.17 adapter

The LSP adapter projects one schema `1.1` diagnostic to one LSP 3.17 `Diagnostic`.
Lines and columns are converted from one-based (D-12) to zero-based (LSP); source
is ASCII-only, so one byte is one character; LSP end positions are exclusive, as
are D-12 end positions.

| Internal field | LSP 3.17 `Diagnostic` field |
|---|---|
| `span` | `range`: `{"start": {"line": start_line - 1, "character": start_col - 1}, "end": {"line": end_line - 1, "character": end_col - 1}}` |
| `severity` | `1` = error, `2` = warning, `3` = info, `4` = hint |
| `code` | `code`: the code string |
| (constant) | `source`: `"themis-lang"` |
| `rendered` | `message`: the rendered string |
| `related` | `relatedInformation`: one item per related entry; `location.uri` is the related file and `location.range` is the related span in the same zero-based conversion; `message` is `"related: <code>"`, where `<code>` is the code of the related entry when the entry is a diagnostic with a code, and the owning diagnostic code when the entry is a bare span. Omit `relatedInformation` when `related` is empty. |
| `subject`, `expected`, `actual`, `constraints`, `remediation` | carried inside `data` only |
| full diagnostic | `data`: the complete internal schema `1.1` diagnostic JSON object |

Rules:

- LSP 3.17 `Diagnostic` has no fix field and no fields for `subject`, `expected`,
  `actual` or `constraints`. Those fields are never dropped because `data` carries
  the whole internal diagnostic JSON and unprojection reads `data` only.
  `codeDescription` is not set; `remediation` is not projected to
  `codeDescription`.
- Unproject (LSP to internal): internal := `data`. The adapter is lossless when
  `data` is the source diagnostic JSON and every projected field equals the
  deterministic projection of `data` in the table.

Illustrative projection of `diagnostic-1.1.json` (`data` elided):

```json
{
  "code": "SYN-ATOMIC-TIER-INVALID",
  "data": "<the complete internal diagnostic JSON object>",
  "message": "line 7:13: SYN-ATOMIC-TIER-INVALID: expected seq or relaxed, found acquire",
  "range": {"start": {"line": 6, "character": 12}, "end": {"line": 6, "character": 19}},
  "severity": 1,
  "source": "themis-lang"
}
```

### 6.3 SARIF 2.1.0 adapter

The SARIF adapter projects a list of schema `1.1` diagnostics to one SARIF 2.1.0
log with one run:

```json
{
  "$schema": "https://docs.oasis-open.org/sarif/sarif/v2.1.0/cs01/schemas/sarif-schema-2.1.0.json",
  "version": "2.1.0",
  "runs": [
    {
      "tool": {
        "driver": {
          "name": "themis-lang",
          "rules": [
            {"id": "<code>", "shortDescription": {"text": "<registry title from section 2>"}}
          ]
        }
      },
      "results": []
    }
  ]
}
```

Rules:

- `runs[0].tool.driver.rules` contains one entry per distinct `code` that appears
  in `results`, sorted by code; `shortDescription.text` is the registry Title of §2
  for that code; no rule is emitted for a code that does not appear in `results`.
- `runs[0].results` has one result per diagnostic, in input order.

| Internal field | SARIF 2.1.0 result field |
|---|---|
| `code` | `ruleId` |
| `severity` `error` / `warning` / `info` / `hint` | `level` `error` / `warning` / `note` / `note` (`info` and `hint` both project to `note`) |
| `rendered` | `message.text` |
| `span` | `locations[0].physicalLocation`: `artifactLocation.uri` = `span.file`; `region` = `{"startLine": start_line, "startColumn": start_col, "endLine": end_line, "endColumn": end_col}`. SARIF lines and columns are one-based and `endColumn` is exclusive, so the D-12 values project unchanged. |
| `related` | `relatedLocations`: one entry `{"id": <1-based ordinal>, "physicalLocation": {"artifactLocation": {"uri": <related file>}, "region": <converted related span>}, "message": {"text": "related: <code>"}}`; `<code>` follows the LSP rule of §6.2. Omit `relatedLocations` when `related` is empty. |
| `remediation` | `fixes`: when `remediation` is not null, one fix `{"artifactChanges": [{"artifactLocation": {"uri": <remediation file>}, "replacements": [{"deletedRegion": {"charOffset": span.start_byte, "charLength": span.end_byte - span.start_byte}, "insertedContent": {"text": replacement}}]}], "properties": {"applicability": <grade>}}`. `<remediation file>` is the `file` of the remediation span, or the diagnostic `span.file` when the remediation span has no `file`. Omit `fixes` when `remediation` is null. D-12 remediation spans carry byte offsets; source is ASCII-only, so one byte is one character and `charOffset` and `charLength` are exact. |
| full diagnostic | `properties`: the complete internal schema `1.1` diagnostic JSON object |

Rules:

- Lossless: `properties` carries the whole internal diagnostic JSON and unproject
  reads `properties` only. `ruleId`, `level`, `message.text`, the location region,
  `relatedLocations` and `fixes` MUST equal the deterministic projection of
  `properties`; a mismatch is an adapter defect (`DIAG-SARIF-01`).
- `level` collapses `info` and `hint` to `note`, and the remediation grade is
  carried under `properties.applicability`; both are recovered from `properties`
  on unproject.

Illustrative result for `diagnostic-1.1.json` (`properties` elided):

```json
{
  "ruleId": "SYN-ATOMIC-TIER-INVALID",
  "level": "error",
  "message": {"text": "line 7:13: SYN-ATOMIC-TIER-INVALID: expected seq or relaxed, found acquire"},
  "locations": [
    {
      "physicalLocation": {
        "artifactLocation": {"uri": "main.themis"},
        "region": {"startLine": 7, "startColumn": 13, "endLine": 7, "endColumn": 20}
      }
    }
  ],
  "fixes": [
    {
      "artifactChanges": [
        {
          "artifactLocation": {"uri": "main.themis"},
          "replacements": [
            {"deletedRegion": {"charOffset": 142, "charLength": 7}, "insertedContent": {"text": "relaxed"}}
          ]
        }
      ],
      "properties": {"applicability": "MaybeIncorrect"}
    }
  ],
  "properties": "<the complete internal diagnostic JSON object>"
}
```

### 6.4 Lossless round-trip rule

For every schema `1.1` diagnostic `d`:

1. LSP: `projectLsp(d) = L`; `unprojectLsp(L) := L.data`; require deep-equal
   `unprojectLsp(L)` and `d`, and require every projected field of `L` to equal
   the §6.2 projection of `d`.
2. SARIF: `projectSarif(d) = R`; `unprojectSarif(R) := R.properties`; require
   deep-equal `unprojectSarif(R)` and `d`, and require every projected field of
   `R` to equal the §6.3 projection of `d`.
3. The round trip compares parsed JSON values, not bytes; key order and whitespace
   do not change the comparison.
4. `DIAG-LSP-01` and `DIAG-SARIF-01` pass when rules 1 to 3 hold for the envelope
   fixture of §4.1 and the golden snapshots of §6.1.

The adapters add no field that the internal schema cannot carry and drop no
internal field that the target can express
([DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)).

### 6.5 Conformance ID map

| Conformance test ID | Fixed by this artifact |
|---|---|
| `DIAG-SCHEMA-01` | `schema_version` `1.1` required in every diagnostics document (fields table, §1.5, §4) |
| `DIAG-REG-01` | Every `code` is a row of `registry.json`: 73 codes (§2) |
| `DIAG-ENUM-01` | Closed `severity` and `category` enumerations of §1.1 (six categories including `tir`) |
| `DIAG-REMED-01` | Remediation shape and four grades of §1.2; only `MachineApplicable` auto-applied |
| `DIAG-TEXT-01` | Rendered formula of §1.4 |
| `DIAG-SNAP-01` | Snapshot path, key and comparison of §6.1; regeneration twice is identical |
| `DIAG-LSP-01` | LSP 3.17 projection of §6.2 and round-trip of §6.4 |
| `DIAG-SARIF-01` | SARIF 2.1.0 projection of §6.3 and round-trip of §6.4 |

## 7. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 30 December 2026 | Initial publication of the diagnostics schema (schema_version 1.0), closed severity and category enumerations, four-grade remediation applicability, additive-only registry rule, 52-code registry (syntax 19, type 20, coherence 3, budget 5, monomorphization 5) and the conformance-ID to code map for DR-LDS-O04, DR-LDS-O11, DR-LDS-O12, DR-LDS-D12 and DR-LDS-O14. | THEMIS-DIAG-REG-001 |
| 0.0.2 | 30 December 2026 | Schema version 1.1 (MINOR additive from 1.0): mandatory `subject` key of type string or null, `category` gains `tir`, and the rendered formula of §1.4 is fixed. Registry version 0.0.2 adds the `tir` category and eight codes (TIR-18, TIR-19, TIR-20, TIR-21, TIR-22, TIR-23, TIR-CBOR-01, TIR-HASH-01), 60 codes in total (syntax 19, type 20, coherence 3, budget 5, monomorphization 5, tir 8), sorted by code. Adds the runtime-check diagnostic record shape (§5), the golden snapshot scheme, the lossless LSP 3.17 and SARIF 2.1.0 adapter mapping and round-trip rule (§6) and the fixtures under `spec/diagnostics/fixtures/` (§4). | THEMIS-DIAG-REG-001 |
| 0.0.3 | 31 December 2026 | Additive registry change for grammar v1.1 part 1 (release set 0.0.37): adds 13 `syntax` codes (SYN-AMBIGUOUS-LIFETIME, SYN-CANCEL-TOKEN-UNDECLARED, SYN-CHILD-HANDLE-ESCAPE, SYN-LIFETIME-UNDECLARED, SYN-LOW-LEVEL-MISPLACED, SYN-MISSING-ALLOCATOR, SYN-MISSING-LIFETIME-PARAM, SYN-MISSING-SCOPE-JOIN, SYN-MISSING-SCOPE-POLICY, SYN-MISSING-SCOPE-TIMEOUT, SYN-REGION-HANDLE-OUT-OF-SCOPE, SYN-SCOPE-TIMEOUT-INVALID, SYN-TASK-OUTSIDE-SCOPE), 73 codes in total (syntax 32, type 20, coherence 3, budget 5, monomorphization 5, tir 8), sorted by code; adds §3.7 conformance-ID map; schema_version stays `1.1`, no existing code changed. | THEMIS-DIAG-REG-001 |
