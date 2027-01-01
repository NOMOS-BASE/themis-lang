# Themis Diagnostics Schema and Code Registry

**Document ID:** THEMIS-DIAG-REG-001  
**Version:** 0.0.8  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §13  
**Date:** 1 January 2027  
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
registry for all categories, the runtime-check diagnostic record shape, the
golden snapshot scheme and the lossless LSP 3.17 and SARIF 2.1.0 adapter mapping,
and the conformance-ID to code map.

This registry version publishes schema_version `1.2` and registry_version `0.0.8`:
140 codes across 14 categories (syntax 41, type 20, module 18, coherence 3,
budget 5, monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4,
effect 3, capability 7, error 12). Two fixtures under `spec/diagnostics/fixtures/`
carry schema_version `1.2` as well; the third fixture is the runtime-check record
of §5.

## 1. Schema

- **`schema_version`:** `1.2`. Every diagnostic carries `schema_version` and
  validates against this schema. The schema version moves under
  [THEMIS-VERSION-001](../compatibility/versioning-policy.md) separately from the
  release-set version and from `registry_version`. Schema `1.1` is a MINOR,
  additive change from `1.0` and schema `1.2` is a MINOR, additive change from
  `1.1`; §1.5 and §1.6 record the changes.
- **Envelope fields:** the syntax and span rules are in
  [spec/grammar/diagnostics.md §1 and §2](../grammar/diagnostics.md); the field
  list below is the registry-side summary for every category.

| Field | Type | Required | Rule |
|---|---|---|---|
| `schema_version` | string | mandatory | Diagnostics schema version; `1.2` in this registry version. |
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
`1.2` is rejected (`DIAG-SCHEMA-01`). The required key set is closed: the keys
above are the complete envelope, and no other key is valid. The fixture
`spec/diagnostics/fixtures/diagnostic-1.2.json` is one schema `1.2` envelope; its
exact content appears in §4.

### 1.1 Closed enumerations

- **`severity`** is the closed enumeration `{error, warning, info, hint}`. No other
  spelling is valid. Every code in this registry version has severity `error`; the
  other members stay reserved for future codes in an additive registry change.
- **`category`** is the closed enumeration
  `{syntax, type, coherence, budget, monomorphization, tir, ownership, borrow,
  region, scope, effect, capability, error, module}` (14 members). The member
  `tir` is added in registry version `0.0.2`; the seven members `ownership`,
  `borrow`, `region`, `scope`, `effect`, `capability` and `error` are added in
  registry version `0.0.4` under schema `1.2`; the member `module` is added in
  registry version `0.0.7` under schema `1.2`. A category addition is an additive
  registry change under §1.3 and does not require a new major schema version. A
  new member is added only by an additive registry change with a new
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
other short form is valid for schema `1.2`.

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

### 1.6 Schema version 1.2 (MINOR additive from 1.1)

Schema `1.2` is a MINOR, additive change from `1.1` under
[THEMIS-VERSION-001 §5.1](../compatibility/versioning-policy.md). No field is
removed or renamed, no code is removed or renamed and no meaning changes.

- **`category` members:** the closed enumeration gains seven members for the
  Stage B semantic code families: `ownership`, `borrow`, `region`, `scope`,
  `effect`, `capability` and `error`. The enumeration grows from six to 13
  members; the six previous members keep their meaning and every existing code
  keeps its category.
- **Category decision (option A):** the registry adds the seven categories
  rather than mapping the Stage B codes onto `type`. Reason: the closed
  `category` enumeration is the field an agent uses to locate the obligation
  area of a diagnostic, the additive rule of §1.3 admits a new member with a new
  `registry_version` without a new major schema version, and each of the seven
  families has its own obligation owner (ownership checker, borrow checker,
  region checker, concurrency/scope checker, effect checker, authority checker,
  error/type checker). Mapping them to `type` would have collapsed seven distinct
  obligation areas into one member, made `category` less useful for the agent
  repair loop and left the §2 family prefix (`OWN-`, `BRW-`, `RGN-`, `SCP-`,
  `EFX-`, `CAP-`, `ERR-`) disagreeing with the category field. Option B (keep
  six categories and map to `type`) was rejected.
- **No other change:** the envelope fields, the `severity` enumeration, the span
  shape, the remediation shape and grades and the `rendered` formula of §1.4 are
  unchanged from `1.1`.

### 1.7 Registry version 0.0.7 (additive `module` category under schema 1.2)

Registry version `0.0.7` adds the category member `module` and 16 `MOD-ERR-*`
codes for module/import resolution: workspace module tables, entry selection,
strict import visibility and import alias rewriting, plus the legacy-checker
refusal of an import declaration. The category enumeration grows from 13 to 14
members; `schema_version` stays `1.2`, the envelope fields, severity
enumeration, span shape, remediation shape and grades and the `rendered` formula
of §1.4 are unchanged, and no existing code changes category or meaning. The
codes are emitted by the `themis-modules` workspace driver through
`themis-build --workspace <dir> --check --diagnostics-json`, and
`MOD-ERR-WORKSPACE-REQUIRED` is emitted by `themis-check` when a legacy check
receives a source that contains an import declaration. The first module-import
slice links reachable modules into one merged module for the existing checker,
lowerer and backend; it is not separate compilation. The public description is
[module imports prototype](../../docs/module-imports.md); conformance coverage is
in §3.10.

### 1.8 Registry version 0.0.8 (interface codes under schema 1.2)

Registry version `0.0.8` adds two `module` codes, `MOD-ERR-INTERFACE-MISMATCH`
and `MOD-ERR-INTERFACE-VERSION`, for the stage 2a module interface record
(`themis.module_interface.v1`): a manifest `interface_hash` pin that differs
from the provider interface hash computed by the workspace driver fails closed
as an interface mismatch, and an unsupported interface record schema, hash
algorithm, canonicalization version or digest shape fails as an interface
version error. The category enumerations, envelope fields, severity, span shape,
remediation and rendered formula are unchanged from `0.0.7`; `schema_version`
stays `1.2`, no existing code changes meaning and the `module` category grows
from 16 to 18 codes.

## 2. Diagnostic code registry

The table below is the full registry for this version: 140 codes across 14
categories (syntax 41, type 20, module 18, coherence 3, budget 5,
monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4, effect 3,
capability 7, error 12). Every code has severity `error`. The syntax rows
summarize the 41 templates owned by
[spec/grammar/diagnostics.md §3](../grammar/diagnostics.md); the remaining rows
name codes used by the later stages. Registry version `0.0.6` added one
`capability` code, `CAP-RIGHT-ABSENT` (a call to a function whose
`grant ... requires RIGHT, ...` annotation names a right the caller's live
capability value does not hold; emitted by the authority checker for WP-27 static
capability rights); no existing row changed and no category member was added.
Registry version `0.0.7` added the `module` category member and 16 `MOD-ERR-*`
codes for module/import resolution (§1.7, §3.10); registry version `0.0.8` is
additive over `0.0.7` and adds two `module` codes, `MOD-ERR-INTERFACE-MISMATCH`
and `MOD-ERR-INTERFACE-VERSION`, for module interface pins and interface record
versions (§1.8, §3.10); no existing row changed. The machine-readable copy
[`registry.json`](registry.json) carries `registry_version` `0.0.8` and
`schema_version` `1.2` and lists the same 140 codes sorted by code.

| Code | Category | Severity | Title | Emitted by |
|---|---|---|---|---|
| `BRW-ALIASING-VIOLATION` | borrow | error | Access violates the declared Tree Borrows aliasing rules | borrow checker (aliasing model) |
| `BRW-DANGLING-REFERENCE` | borrow | error | Reference outlives the region of the borrowed value | borrow checker |
| `BRW-LIFETIME-MISMATCH` | borrow | error | Borrow lifetime exceeds the declared lifetime relation | borrow checker |
| `BRW-MUTABLE-ALIAS` | borrow | error | Mutable borrow overlaps another live reference | borrow checker |
| `BUDGET-CYCLE` | budget | error | Type or const evaluation cycle exceeds the budget | budget checker |
| `BUDGET-DEPTH-LIMIT` | budget | error | Type expansion depth exceeds the depth budget | budget checker |
| `BUDGET-FUEL-LIMIT` | budget | error | Const evaluation exceeds the fuel budget | budget checker (const evaluator) |
| `BUDGET-OVERRIDE-UNBOUNDED` | budget | error | Budget override is not a finite declared value | budget checker (build-profile validation) |
| `BUDGET-TYPE-LENGTH-LIMIT` | budget | error | Type length exceeds the type-length budget | budget checker |
| `CAP-ABSENT` | capability | error | Required capability is not present on the call path | authority checker |
| `CAP-ANALYSIS-PARTIAL` | capability | error | Capability analysis coverage is partial and reported as unknown, not absent | authority checker (coverage marker) |
| `CAP-DERIVED-NON-ATTENUABLE` | capability | error | Derived capability of a non-attenuable root grant | authority checker |
| `CAP-RIGHT-ABSENT` | capability | error | A required capability right is not held by the available capability value | authority checker |
| `CAP-RIGHTS-WIDEN` | capability | error | Attenuation requests a right the parent capability does not hold | authority checker |
| `CAP-SCOPE-ESCAPE` | capability | error | Capability escapes the lexical scope that granted it | authority checker |
| `CAP-UNTRACEABLE-PARENT` | capability | error | Capability derivation record does not trace to an origin grant | authority checker |
| `COH-GEN-OVERLAP` | coherence | error | Reload would overlap or orphan a live impl | coherence checker (load-time check) |
| `COH-ORPHAN` | coherence | error | Impl is neither for a local trait nor a local type | coherence checker |
| `COH-OVERLAP` | coherence | error | Two impls overlap for the same type and trait pair | coherence checker |
| `EFX-ANALYSIS-PARTIAL` | effect | error | Effect analysis coverage is partial and reported as unknown, not absent | effect checker (coverage marker) |
| `EFX-CANCEL-WITHOUT-TOKEN` | effect | error | Cancel effect is declared or used without a cancel token | effect checker |
| `EFX-OUTSIDE-SET` | effect | error | Callee or operation effect is outside the caller's declared effect set | effect checker |
| `ERR-CONVERSION-AMBIGUOUS` | error | error | Conversion relations for the error pair are overlapping or ambiguous | type checker (conversion lookup) |
| `ERR-CONVERSION-BLANKET` | error | error | Blanket conversion impl or implicit conversion is not allowed | coherence checker (conversion declaration) |
| `ERR-CONVERSION-CHAIN` | error | error | Implicit transitive conversion chain is not allowed | type checker (conversion lookup) |
| `ERR-CONVERSION-MISSING` | error | error | No declared conversion relation for the error type pair | type checker (conversion lookup) |
| `ERR-CONVERSION-NOT-FAILURE-PATH` | error | error | Conversion is applied outside the failure path | type checker (conversion check) |
| `ERR-PANIC-BOUNDARY-MIX` | error | error | Abort and unwind termination are mixed across a boundary | module load checker |
| `ERR-PANIC-IMPLICIT-UNWIND` | error | error | Unwind is not an explicit declared boundary opt-in | module load checker |
| `ERR-PANIC-LIVE-CAPABILITY` | error | error | Panic site is reachable while a capability is live | authority checker (panic-path check) |
| `ERR-PANIC-LIVE-LINEAR` | error | error | Panic site is reachable while a linear value is live | ownership checker (panic-path check) |
| `ERR-PROPAGATE-OPERAND` | error | error | Propagation operand type is not Result or Option | type checker (propagation check) |
| `ERR-PROPAGATE-RETURN-MISMATCH` | error | error | Enclosing declared return type does not match the propagated operand | type checker (propagation check) |
| `ERR-RUNTIME-CHECK-UNATTRIBUTED` | error | error | Runtime check lacks a failure result or termination behavior | runtime-check attribution check |
| `MOD-ERR-ALIAS-COLLISION` | module | error | Import alias collides with another alias, a top-level declaration or a local binding | module graph driver (import validation) |
| `MOD-ERR-CYCLE` | module | error | Module import graph contains a cycle | module graph driver (graph ordering) |
| `MOD-ERR-DUPLICATE-ID` | module | error | Module ID is declared more than once in the workspace | module graph driver (module table) |
| `MOD-ERR-DUPLICATE-IMPORT` | module | error | The same module ID is imported more than once in one module | module graph driver (import validation) |
| `MOD-ERR-ENTRY` | module | error | Program entry module is missing, ambiguous or does not export themis_main | workspace driver (entry selection) |
| `MOD-ERR-ID-MISMATCH` | module | error | Manifest module ID differs from the source header id | workspace driver (manifest loading) |
| `MOD-ERR-IMPORT-ID` | module | error | Module ID does not match the stable ASCII module ID pattern | workspace driver (module table or import validation) |
| `MOD-ERR-INTERFACE-MISMATCH` | module | error | Computed provider interface hash differs from the manifest-pinned interface hash | workspace driver (interface pin verification) |
| `MOD-ERR-INTERFACE-VERSION` | module | error | Interface record schema, hash algorithm, canonicalization version or digest shape is unsupported | interface tool or workspace driver (manifest pin) |
| `MOD-ERR-IO` | module | error | Workspace source or manifest cannot be read or decoded | workspace driver (file loading) |
| `MOD-ERR-MANIFEST` | module | error | Prototype workspace manifest is invalid, incomplete or escapes the manifest directory | workspace driver (manifest loading) |
| `MOD-ERR-MISSING` | module | error | Imported module ID is not in the workspace module table | module graph driver (import validation) |
| `MOD-ERR-PRIVATE` | module | error | Imported declaration is not exported by the target module | module linker (visibility check) |
| `MOD-ERR-SELF-IMPORT` | module | error | Module imports itself | module graph driver (import validation) |
| `MOD-ERR-UNKNOWN-ALIAS` | module | error | Qualified name uses an undeclared import alias | module linker (alias resolution) |
| `MOD-ERR-UNKNOWN-MEMBER` | module | error | Alias member does not exist or is not valid in that position | module linker (member resolution) |
| `MOD-ERR-UNSUPPORTED` | module | error | Construct is not supported by the merged multi-module build | module linker (non-entry dispatch) |
| `MOD-ERR-WORKSPACE-REQUIRED` | module | error | Import declaration given to the legacy checker without the workspace driver | legacy type checker (import refusal) |
| `MONO-CYCLE` | monomorphization | error | Generic instantiation cycle does not terminate | monomorphization pass |
| `MONO-DEPTH-LIMIT` | monomorphization | error | Instantiation depth exceeds the per-item cap | monomorphization pass |
| `MONO-OVERRIDE-UNBOUNDED` | monomorphization | error | Monomorphization cap override is not finite | monomorphization pass (cap validation) |
| `MONO-SIZE-LIMIT` | monomorphization | error | Generated code size or build time exceeds the cap | monomorphization pass |
| `MONO-SPEC-LIMIT` | monomorphization | error | Specializations per generic item exceed the cap | monomorphization pass |
| `OWN-LINEAR-DUPLICATE` | ownership | error | Linear value is used more than once | ownership checker (linear-resource check) |
| `OWN-LINEAR-LEAK` | ownership | error | Linear value is still live at normal return or branch merge | ownership checker (linear-resource check) |
| `OWN-MOVE-OF-BORROWED` | ownership | error | Value is moved while a borrow of it is live | ownership checker |
| `OWN-UNINITIALIZED-USE` | ownership | error | Value is used before it is initialized | ownership checker |
| `OWN-USE-AFTER-MOVE` | ownership | error | Value is used after it was moved | ownership checker |
| `RGN-ALLOCATOR-MISMATCH` | region | error | Allocated value is used with an allocator outside its region | region checker |
| `RGN-ESCAPE` | region | error | Value or reference escapes its region | region checker |
| `RGN-GENERATION-EXPIRED` | region | error | Region handle generation is released or not reachable | region checker (generation reachability) |
| `RGN-RELEASE-LIVE-VALUE` | region | error | Region is released while a borrowed handle is live | region checker |
| `SCP-CANCEL-MISUSE` | scope | error | Cancellation token is used outside the scope that owns it | scope checker |
| `SCP-DATA-RACE` | scope | error | Conflicting non-atomic accesses are not ordered by a synchronization edge | concurrency checker |
| `SCP-JOIN-ESCAPE` | scope | error | Child task handle or child value escapes its scope | scope checker |
| `SCP-TASK-ESCAPE` | scope | error | Child task outlives or runs outside its owning scope | scope checker |
| `SYN-AMBIGUOUS-LIFETIME` | syntax | error | Output reference lifetime is ambiguous under elision | parser (signature check) |
| `SYN-ATOMIC-TIER-INVALID` | syntax | error | Atomic ordering is not seq or relaxed | parser (parse-tree check) |
| `SYN-CANCEL-TOKEN-UNDECLARED` | syntax | error | Checkpoint names an undeclared cancel token | parser (scope check) |
| `SYN-CHILD-HANDLE-ESCAPE` | syntax | error | Child task handle is used outside its scope | parser (scope check) |
| `SYN-DISALLOWED-TOKEN` | syntax | error | Token is not allowed by the punctuation allowlist or its position | parser |
| `SYN-DUPLICATE-EFFECT` | syntax | error | Effects list repeats an effect name | parser (parse-tree check) |
| `SYN-DUPLICATE-FIELD` | syntax | error | Record declaration or literal repeats a field name | parser (parse-tree check) |
| `SYN-DUPLICATE-RIGHT` | syntax | error | Attenuation rights set repeats a right | parser (parse-tree check) |
| `SYN-EXCLUDED-CONSTRUCT` | syntax | error | Reserved excluded-V1 word appears in source | lexer |
| `SYN-EXPECTED-EXPR` | syntax | error | Expected an expression | parser |
| `SYN-EXPECTED-IDENT` | syntax | error | Expected an identifier | parser |
| `SYN-EXPECTED-KEYWORD` | syntax | error | Expected a required keyword | parser |
| `SYN-EXPECTED-TOKEN` | syntax | error | Expected a token from the allowed set | parser |
| `SYN-EXPECTED-TYPE` | syntax | error | Expected a type | parser |
| `SYN-INVALID-CAPABILITY-CLASS` | syntax | error | Capability class is not a member of the closed class set | parser (signature check) |
| `SYN-INVALID-CAPABILITY-RIGHT` | syntax | error | Attenuation right is not a member of the closed rights set | parser (parse-tree check) |
| `SYN-INVALID-ESCAPE` | syntax | error | String escape sequence is malformed | lexer |
| `SYN-INVALID-PANIC-CLASS` | syntax | error | Panic class is not one of the three admitted classes | parser (parse-tree check) |
| `SYN-LIFETIME-UNDECLARED` | syntax | error | Lifetime/region name is not a declared lifetime parameter | parser (signature check) |
| `SYN-LOW-LEVEL-MISPLACED` | syntax | error | low_level marker appears outside module top level | parser (placement check) |
| `SYN-MISSING-ALLOCATOR` | syntax | error | Allocating operation omits the explicit allocator argument | parser (region check) |
| `SYN-MISSING-AUDIT-MARKER` | syntax | error | Non-attenuable root grant omits the audit marker | parser (declaration check) |
| `SYN-MISSING-EFFECTS` | syntax | error | Function signature omits the effects clause | parser |
| `SYN-MISSING-LIFETIME-PARAM` | syntax | error | Reference signature omits a lifetime parameter and no elision case applies | parser (signature check) |
| `SYN-MISSING-SCOPE-JOIN` | syntax | error | Scope block has no join marker before end | parser (scope check) |
| `SYN-MISSING-SCOPE-POLICY` | syntax | error | Scope header omits the failure policy | parser (scope check) |
| `SYN-MISSING-SCOPE-TIMEOUT` | syntax | error | Scope header omits the timeout clause | parser (scope check) |
| `SYN-MISSING-TYPE-ANNOTATION` | syntax | error | Missing type annotation at a signature boundary | parser |
| `SYN-NESTING-DEPTH` | syntax | error | Nesting exceeds the parser depth limit | parser (nesting guard) |
| `SYN-NON-ASCII-CHARACTER` | syntax | error | Non-ASCII byte appears in source text | parser |
| `SYN-PROPAGATE-MISPLACED` | syntax | error | propagate appears without a preceding operand | parser (placement check) |
| `SYN-REGION-HANDLE-OUT-OF-SCOPE` | syntax | error | Region or arena handle is used outside its block | parser (region check) |
| `SYN-RESERVED-KEYWORD` | syntax | error | Keyword used where an identifier is required | parser |
| `SYN-SCOPE-TIMEOUT-INVALID` | syntax | error | Scope timeout unit or duration is invalid | parser (scope check) |
| `SYN-TASK-OUTSIDE-SCOPE` | syntax | error | Task block appears outside any scope block | parser (scope check) |
| `SYN-UNEXPECTED-EOF` | syntax | error | Input ends inside an unfinished construct | parser |
| `SYN-UNEXPECTED-TOKEN` | syntax | error | Token is not accepted in this context | parser |
| `SYN-UNKNOWN-EFFECT` | syntax | error | Effect name is not a member of the closed effect keyword set | parser (signature check) |
| `SYN-UNTERMINATED-BLOCK` | syntax | error | Block is not closed with end | parser |
| `SYN-UNTERMINATED-STRING` | syntax | error | String literal is not closed before end of line | parser |
| `SYN-UNWIND-MISPLACED` | syntax | error | unwind appears outside a module termination clause | parser (placement check) |
| `TIR-18` | tir | error | Document is not in canonical JSON (JCS) form | TIR pipeline (parse and canonical-form check) |
| `TIR-19` | tir | error | Block must have exactly one terminator | TIR validator |
| `TIR-20` | tir | error | Coverage marker pair is missing or invalid | TIR validator |
| `TIR-21` | tir | error | Document does not satisfy the closed-world schema | TIR validator (and verifier schema check) |
| `TIR-22` | tir | error | Reference, type or control-flow rule is not satisfied | TIR validator |
| `TIR-23` | tir | error | Hash digest record is invalid | TIR pipeline (digest record check) |
| `TIR-CBOR-01` | tir | error | Deterministic CBOR encoding or decoding defect | TIR pipeline (CBOR codec) |
| `TIR-CHANGE-CLASS-01` | tir | error | Two TIR documents of the same module_id differ in a layout, export or signature change class | verifier (module load-time change-class check) |
| `TIR-HASH-01` | tir | error | Computed digest does not match the expected digest record | TIR pipeline (hash record check) |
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
| `DIAG-SCHEMA-01` | Every diagnostic validates against schema `1.2` and every diagnostics document carries `schema_version` (§1, §1.5, §1.6, §4) |
| `DIAG-REG-01` | Every `code` is a member of `registry.json` (122 codes, §2); an unregistered code is rejected |
| `DIAG-ENUM-01` | `severity` and `category` are the closed enumerations of §1.1 (13 categories) |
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

The eight TIR-pipeline codes of §2 (TIR-18 to TIR-23, TIR-CBOR-01 and TIR-HASH-01)
carry the diagnostics of the TIR pipeline, the TIR
validator and the verifier schema check. Source:
[THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md). The ninth `tir` code,
`TIR-CHANGE-CLASS-01`, is mapped in §3.9.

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
| `EFF-SET-01` | `SYN-UNKNOWN-EFFECT`; `SYN-DUPLICATE-EFFECT`; `SYN-MISSING-EFFECTS` |
| `CAP-DECL-01` | `SYN-INVALID-CAPABILITY-CLASS`; `SYN-MISSING-AUDIT-MARKER` |
| `CAP-ATTEN-01` | `SYN-INVALID-CAPABILITY-RIGHT`; `SYN-DUPLICATE-RIGHT` |
| `PROP-RES-01` | `SYN-PROPAGATE-MISPLACED` |
| `CONV-DECL-01` | `SYN-EXCLUDED-CONSTRUCT` (`convert` stays a reserved excluded word); `SYN-EXPECTED-TOKEN` for a missing operand paren |
| `PAN-CLASS-01` | `SYN-INVALID-PANIC-CLASS`; `SYN-UNWIND-MISPLACED` |

The last six rows are the grammar v1.1 part 2 syntax templates; the semantic
codes of the same families are in §3.8.

### 3.8 Stage B semantic code families (DR-LDS-O07, DR-LDS-O08, DR-LDS-O09, DR-LDS-O13, DR-LDS-O14)

Source: [DR-LDS-O05](../../docs/decisions/DR-LDS-O05.md) to
[DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md) and
[spec/grammar/themis-grammar-v1.md §4.2](../grammar/themis-grammar-v1.md). The 38
semantic codes added in registry version `0.0.4` (categories `ownership`,
`borrow`, `region`, `scope`, `effect`, `capability`, `error`) cover the seven
Stage B prohibition and obligation groups below. The verification gate column
names the gate of [docs/plan/verification-and-test-plan.md](../../docs/plan/verification-and-test-plan.md)
that the suites for the group belong to.

| Group (category) | Obligation | Conformance test IDs | Registry codes | Gate |
|---|---|---|---|---|
| Ownership (`ownership`) | Every value has one owner; moves are explicit; a linear value is consumed exactly once | `SUB-OWN-01`, `SUB-LIN-01`; VT-09 and VT-10 | `OWN-USE-AFTER-MOVE`, `OWN-MOVE-OF-BORROWED`, `OWN-LINEAR-DUPLICATE`, `OWN-LINEAR-LEAK`, `OWN-UNINITIALIZED-USE` | VGATE-03, VGATE-04 |
| Borrow and lifetime (`borrow`) | Named-region borrows checked before execution; one declared aliasing model of the Tree Borrows family | `SUB-OWN-01`, `SUB-ALIAS-01`; VT-09 and VT-11 | `BRW-DANGLING-REFERENCE`, `BRW-LIFETIME-MISMATCH`, `BRW-MUTABLE-ALIAS`, `BRW-ALIASING-VIOLATION` | VGATE-03 |
| Region (`region`) | Lexical region and arena with an explicit allocator value; no value escapes its region | `REG-BLOCK-01`, `REG-ALLOC-01`; VT-11 | `RGN-ESCAPE`, `RGN-ALLOCATOR-MISMATCH`, `RGN-RELEASE-LIVE-VALUE`, `RGN-GENERATION-EXPIRED` | VGATE-03 |
| Scope and concurrency (`scope`) | One structured scope; two-tier atomics; no data race; cooperative cancellation only | `TASK-SCOPE-01`, `TASK-JOIN-01`, `TASK-POLICY-01`, `TASK-CANCEL-01`, `MM-TIER-01`; VT-13 | `SCP-DATA-RACE`, `SCP-JOIN-ESCAPE`, `SCP-TASK-ESCAPE`, `SCP-CANCEL-MISUSE` | VGATE-03 |
| Effects (`effect`) | Explicit effect sets with call-site inclusion; no handler; coverage marker never reports partial as absent | `SUB-EFF-01`, `EFX-OUTSIDE-SET-01` (VT-12) | `EFX-OUTSIDE-SET`, `EFX-CANCEL-WITHOUT-TOKEN`, `EFX-ANALYSIS-PARTIAL` | VGATE-03 |
| Capabilities and authority (`capability`) | Linear capabilities, no ambient authority, boundary grants, attenuation rights subset, non-attenuable root grants, lexical revocation, coverage marker | `CAP-GRANT-01`, `CAP-LINEAR-01`, `CAP-NO-AMBIENT-01`, `CAP-ATTEN-01`, `CAP-DERIV-01`, `CAP-REVOKE-01`, `CAP-ROOT-01`, `CAP-AUDIT-01`, `CAP-PANIC-01`, `CAP-COVERAGE-01`, `SUB-CAP-01`; VT-12 | `CAP-ABSENT`, `CAP-RIGHT-ABSENT`, `CAP-RIGHTS-WIDEN`, `CAP-UNTRACEABLE-PARENT`, `CAP-DERIVED-NON-ATTENUABLE`, `CAP-SCOPE-ESCAPE`, `CAP-ANALYSIS-PARTIAL` | VGATE-03, VGATE-04 |
| Error model and panic (`error`) | Result/Option only; postfix propagate operand and return match; one declared conversion relation, no blanket or chained conversion; three panic classes; abort default with declared unwind opt-in; live-linear panic rejected | `PROP-RES-01`, `PROP-TYPE-01`, `PROP-MATCH-01`, `PROP-DESUGAR-01`, `PROP-NODE-01`, `PROP-FAILPATH-01`, `PROP-SPAN-01`, `CONV-DECL-01`, `CONV-MISSING-01`, `CONV-AMBIG-01`, `CONV-NO-BLANKET-01`, `CONV-NO-CHAIN-01`, `CONV-NODE-01`, `CONV-SITE-01`, `PAN-CLASS-01`, `PAN-ABORT-01`, `PAN-UNWIND-01`, `PAN-NO-RESULT-01`, `PAN-LINEAR-01`, `PAN-CLEANUP-01`, `PAN-BOUNDARY-01`, `PAN-RTCHECK-01`; VT-14 | `ERR-PROPAGATE-OPERAND`, `ERR-PROPAGATE-RETURN-MISMATCH`, `ERR-CONVERSION-MISSING`, `ERR-CONVERSION-AMBIGUOUS`, `ERR-CONVERSION-BLANKET`, `ERR-CONVERSION-CHAIN`, `ERR-CONVERSION-NOT-FAILURE-PATH`, `ERR-PANIC-LIVE-LINEAR`, `ERR-PANIC-LIVE-CAPABILITY`, `ERR-PANIC-BOUNDARY-MIX`, `ERR-PANIC-IMPLICIT-UNWIND`, `ERR-RUNTIME-CHECK-UNATTRIBUTED` | VGATE-03 |

The syntax templates for the same families stay in the `syntax` category and are
mapped in §3.7 and [spec/grammar/diagnostics.md §3](../grammar/diagnostics.md):
`SYN-UNKNOWN-EFFECT`, `SYN-DUPLICATE-EFFECT`, `SYN-INVALID-CAPABILITY-CLASS`,
`SYN-MISSING-AUDIT-MARKER`, `SYN-INVALID-CAPABILITY-RIGHT`, `SYN-DUPLICATE-RIGHT`,
`SYN-INVALID-PANIC-CLASS`, `SYN-PROPAGATE-MISPLACED` and `SYN-UNWIND-MISPLACED`.

### 3.9 Module load-time change-class code (DR-ARCH-D13)

Source: [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) conformance ID `LOAD-05`
("body-only versus layout, export and signature change is rejected by the verifier
with a stable error code") and [spec/stdlib/themis-stdlib.md §1.5](../stdlib/themis-stdlib.md)
("a body-only change is reloadable in place; a layout, export or signature change
MUST be rejected with a stable error code by the verifier rather than hot-reloaded
in place").

| Code | Rule | Evidence |
|---|---|---|
| `TIR-CHANGE-CLASS-01` | Two TIR documents of the same `module_id` differ in a layout, export or signature change class; a body-only change is allowed and is not rejected. | [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) `LOAD-05`; [spec/stdlib/themis-stdlib.md §1.5](../stdlib/themis-stdlib.md); registry version `0.0.5` |

Template message in the TCTL form of §1.4: the verifier emits this code with
`actual` naming the differing change class (`layout`, `export` or `signature`) and
the `expected` list naming the class that the loaded generation holds.

Remediation: a layout, export or signature change is a new module generation, not
a source edit; a diagnostic with this code carries `remediation: null` when no fix
slot exists and at most `Unspecified` when a fix slot is recorded. It is never
`MachineApplicable`: the agent repair loop MUST NOT rewrite a signature, export
table or layout automatically.

Naming choice of registry version `0.0.5`: the code is placed in the existing
`category` member `tir` (the closed 13-member enumeration does not grow) because
the rule compares two TIR documents and the verifier already emits `tir` registry
codes (`TIR-18`, `TIR-21`, `TIR-22`, `compiler/crates/verify/src/verify.rs`); no
`VER-` prefix exists in the registry, so the code follows the named TIR sub-family
form of `TIR-CBOR-01` and `TIR-HASH-01`. Rejected alternative: a new `VER-`
family or a new category member, which would add a 14th category member against
the closed enumeration of §1.1.

### 3.10 Module resolution and import codes

The `module` category covers the prototype workspace module/import driver and
its stage 2a interface extraction. The driver builds a module table from a
prototype `themis.manifest.json` `modules` map or a deterministic directory
scan, checks duplicate IDs, missing imports, self imports, duplicate imports,
alias collisions, cycles and entry selection, extracts one canonical
`themis.module_interface.v1` record and hash per reachable module (independent
of private bodies), checks that every alias-qualified reference names a
declaration exported by the target interface, and verifies optional manifest
`interface_hash` pins by exact hash equality. It then links the reachable
modules into one merged module for the existing checker and lowerer; separate
compilation, TIR imports/external references and runtime loading are not part
of this registry version. The codes are emitted by `themis-modules` through
`themis-build --workspace <dir> --check --diagnostics-json` and the
`themis-interface` tool; `MOD-ERR-WORKSPACE-REQUIRED` is emitted by the legacy
`themis-check` path. The positive and negative fixtures are
`tests/imports/cases/**`, and each code has a golden snapshot under
`tests/diagnostics/snapshots/module/`.

| Code | Trigger | Conformance evidence |
|---|---|---|
| `MOD-ERR-ALIAS-COLLISION` | Duplicate import alias, alias equal to a top-level declaration, or alias equal to a local binding | `tests/imports/cases/negative/alias_collision_*` |
| `MOD-ERR-CYCLE` | Reachable module import graph has a cycle | `tests/imports/cases/negative/cycle` |
| `MOD-ERR-DUPLICATE-ID` | Same module ID in two files or twice in the manifest `modules` list | `tests/imports/cases/negative/duplicate_id`, `manifest_duplicate_id` |
| `MOD-ERR-DUPLICATE-IMPORT` | One module imports the same target module ID more than once | `tests/imports/cases/negative/duplicate_import` |
| `MOD-ERR-ENTRY` | No entry, several `themis_main` modules without `--entry`, missing `--entry`, or entry without `themis_main` | `tests/imports/cases/negative/entry_*` |
| `MOD-ERR-ID-MISMATCH` | Manifest `modules` entry ID differs from the file header `id` | `tests/imports/cases/negative/manifest_id_mismatch` |
| `MOD-ERR-IMPORT-ID` | Module ID fails `[A-Za-z0-9][A-Za-z0-9._-]*` in a header, import or manifest entry | `tests/diagnostics/fixtures/mod_import_id` |
| `MOD-ERR-INTERFACE-MISMATCH` | Manifest-pinned interface hash differs from the provider interface computed from the current source (including an export-version change), or a stored interface record is tampered | `tests/imports/cases/negative/interface_mismatch`, `interface_export_version` |
| `MOD-ERR-INTERFACE-VERSION` | Interface record schema, hash algorithm, canonicalization version or digest shape is unsupported in a record or manifest pin | `tests/imports/cases/negative/interface_pin_version` |
| `MOD-ERR-IO` | Source or manifest is unreadable or not valid UTF-8 | `tests/diagnostics/fixtures/mod_io` |
| `MOD-ERR-MANIFEST` | Invalid manifest JSON or shape, missing `modules`, or an invalid module path | `tests/imports/cases/negative/manifest_path_escape`, `manifest_missing_modules` |
| `MOD-ERR-MISSING` | Imported module ID is absent from the module table | `tests/imports/cases/negative/missing_module` |
| `MOD-ERR-PRIVATE` | Alias names an existing but non-exported function, type, capability or enum variant | `tests/imports/cases/negative/private_*` |
| `MOD-ERR-SELF-IMPORT` | A module imports its own ID | `tests/imports/cases/negative/self_import` |
| `MOD-ERR-UNKNOWN-ALIAS` | Dotted type or pattern name whose first segment is not a declared import alias | `tests/imports/cases/negative/unknown_alias` |
| `MOD-ERR-UNKNOWN-MEMBER` | Alias member does not exist, is in the wrong namespace, or an enum variant uses the rejected two-segment form | `tests/imports/cases/negative/unknown_member`, `two_segment_variant` |
| `MOD-ERR-UNSUPPORTED` | `dispatch` appears in a non-entry module of a merged workspace build | `tests/diagnostics/fixtures/mod_unsupported` |
| `MOD-ERR-WORKSPACE-REQUIRED` | Legacy `themis-check` receives a source containing an import declaration | `tests/imports/cases/negative/legacy_import_rejected` |

## 4. Diagnostics documents and fixtures

Every diagnostics document MUST carry `schema_version` `1.2` in its JSON: a
diagnostic envelope, a runtime-check record (§5) and a golden snapshot (§6.1). A
document without `schema_version` or with another value is rejected
(`DIAG-SCHEMA-01`). The registry file [`registry.json`](registry.json) carries
`registry_version` `0.0.8` and `schema_version` `1.2`.

The fixtures under `spec/diagnostics/fixtures/` are normative examples. Each file
parses as JSON and validates by hand against the section named below; the files
are examples, not a test suite.

| Fixture file | What it shows | Validates against |
|---|---|---|
| `spec/diagnostics/fixtures/diagnostic-1.2.json` | One schema `1.2` envelope for `SYN-ATOMIC-TIER-INVALID` with `subject: null`, the §1.4 rendered formula and a `MaybeIncorrect` remediation | §1, §1.1, §1.2, §1.4 |
| `spec/diagnostics/fixtures/remediation-grades.json` | One remediation object per applicability grade (four examples) | §1.2 |
| `spec/diagnostics/fixtures/runtime-check-record.json` | One `runtime_check` record with an embedded schema `1.2` diagnostic | §5, §1 |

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
  "schema_version": "1.2"
}
```

### 4.2 Remediation-grade fixture

```json
{
  "schema_version": "1.2",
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
invalid. Its `schema_version` is `1.2`, the diagnostics schema version of §1.

| Field | Type | Required | Rule |
|---|---|---|---|
| `schema_version` | string | mandatory | `"1.2"`, the diagnostics schema version of §1. |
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
| `diagnostic` | object | mandatory | A full schema `1.2` diagnostic object as defined in §1; its `code` MUST be a code of §2. A runtime-check failure diagnostic uses the `tir` category (`TIR-22`, reference, type or control-flow rule not satisfied) in this registry version, with severity `error`, `subject` set to the symbol ID of the function when known, and `rendered` by the formula of §1.4. |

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
`1.2`:

```json
{
  "schema_version": "1.2",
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
    "schema_version": "1.2",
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
- **File content:** exactly one diagnostic JSON object in schema `1.2` including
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

The LSP adapter projects one schema `1.2` diagnostic to one LSP 3.17 `Diagnostic`.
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
| full diagnostic | `data`: the complete internal schema `1.2` diagnostic JSON object |

Rules:

- LSP 3.17 `Diagnostic` has no fix field and no fields for `subject`, `expected`,
  `actual` or `constraints`. Those fields are never dropped because `data` carries
  the whole internal diagnostic JSON and unprojection reads `data` only.
  `codeDescription` is not set; `remediation` is not projected to
  `codeDescription`.
- Unproject (LSP to internal): internal := `data`. The adapter is lossless when
  `data` is the source diagnostic JSON and every projected field equals the
  deterministic projection of `data` in the table.

Illustrative projection of `diagnostic-1.2.json` (`data` elided):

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

The SARIF adapter projects a list of schema `1.2` diagnostics to one SARIF 2.1.0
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
| full diagnostic | `properties`: the complete internal schema `1.2` diagnostic JSON object |

Rules:

- Lossless: `properties` carries the whole internal diagnostic JSON and unproject
  reads `properties` only. `ruleId`, `level`, `message.text`, the location region,
  `relatedLocations` and `fixes` MUST equal the deterministic projection of
  `properties`; a mismatch is an adapter defect (`DIAG-SARIF-01`).
- `level` collapses `info` and `hint` to `note`, and the remediation grade is
  carried under `properties.applicability`; both are recovered from `properties`
  on unproject.

Illustrative result for `diagnostic-1.2.json` (`properties` elided):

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

For every schema `1.2` diagnostic `d`:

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
| `DIAG-SCHEMA-01` | `schema_version` `1.2` required in every diagnostics document (fields table, §1.5, §1.6, §4) |
| `DIAG-REG-01` | Every `code` is a row of `registry.json`: 140 codes (§2) |
| `DIAG-ENUM-01` | Closed `severity` and `category` enumerations of §1.1 (14 categories) |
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
| 0.0.4 | 31 December 2026 | Schema version 1.2 (MINOR additive from 1.1): the closed `category` enumeration gains `ownership`, `borrow`, `region`, `scope`, `effect`, `capability` and `error` (six to 13 members; option A recorded in §1.6, option B mapping to `type` rejected). Registry version 0.0.4 adds 47 codes: 9 `syntax` codes for grammar v1.1 part 2 (SYN-UNKNOWN-EFFECT, SYN-DUPLICATE-EFFECT, SYN-INVALID-CAPABILITY-CLASS, SYN-MISSING-AUDIT-MARKER, SYN-INVALID-CAPABILITY-RIGHT, SYN-DUPLICATE-RIGHT, SYN-INVALID-PANIC-CLASS, SYN-PROPAGATE-MISPLACED, SYN-UNWIND-MISPLACED) and 38 semantic Stage B codes (ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6, error 12), 120 codes in total (syntax 41, type 20, coherence 3, budget 5, monomorphization 5, tir 8, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6, error 12), sorted by code; adds §3.8 Stage B code map with VGATE-03 and VGATE-04; fixtures moved to schema 1.2 (`diagnostic-1.2.json`, `remediation-grades.json`, `runtime-check-record.json`); no existing code changed. | THEMIS-DIAG-REG-001 |
| 0.0.5 | 31 December 2026 | Additive registry change for the `LOAD-05` change-class rule of DR-ARCH-D13 (release set 0.0.50): adds one `tir` code, `TIR-CHANGE-CLASS-01` (two TIR documents of the same `module_id` differ in a layout, export or signature change class; a body-only change is allowed; emitted by the verifier module load-time change-class check; remediation never `MachineApplicable`), 121 codes in total (syntax 41, type 20, coherence 3, budget 5, monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6, error 12), sorted by code; adds §3.9 code map; schema_version stays `1.2` and the 13-member `category` enumeration is unchanged; no existing code changed. Naming choice: category `tir` rather than a new `VER-` family or a new category member because the verifier already emits `tir` registry codes (`TIR-18`, `TIR-21`, `TIR-22`) and no `VER-` prefix exists in the registry. | THEMIS-DIAG-REG-001 |
| 0.0.8 | 1 January 2027 | Additive registry change for stage 2a module interfaces: adds two `module` codes, `MOD-ERR-INTERFACE-MISMATCH` (manifest-pinned interface hash differs from the computed provider interface, or a tampered interface record) and `MOD-ERR-INTERFACE-VERSION` (unsupported interface record schema, hash algorithm, canonicalization version or digest shape); 140 codes in total (syntax 41, type 20, module 18, coherence 3, budget 5, monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 7, error 12), sorted by code; adds §1.8; extends §3.10; schema_version stays `1.2`; no existing code changed. The interface record `themis.module_interface.v1` is extracted by `themis-interface` and the workspace driver; merged lowering remains, not separate compilation. | THEMIS-DIAG-REG-001 |
| 0.0.7 | 1 January 2027 | Additive registry change for the module-import slice: adds the `module` category member (13 to 14 categories; §1.1, §1.7) and 16 `module` codes `MOD-ERR-ALIAS-COLLISION`, `MOD-ERR-CYCLE`, `MOD-ERR-DUPLICATE-ID`, `MOD-ERR-DUPLICATE-IMPORT`, `MOD-ERR-ENTRY`, `MOD-ERR-ID-MISMATCH`, `MOD-ERR-IMPORT-ID`, `MOD-ERR-IO`, `MOD-ERR-MANIFEST`, `MOD-ERR-MISSING`, `MOD-ERR-PRIVATE`, `MOD-ERR-SELF-IMPORT`, `MOD-ERR-UNKNOWN-ALIAS`, `MOD-ERR-UNKNOWN-MEMBER`, `MOD-ERR-UNSUPPORTED` and `MOD-ERR-WORKSPACE-REQUIRED`; 138 codes in total (syntax 41, type 20, module 16, coherence 3, budget 5, monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 7, error 12), sorted by code; adds §1.7 and §3.10; schema_version stays `1.2`; no existing code changed. Emitted by the `themis-modules` workspace driver through `themis-build --workspace` (`MOD-ERR-WORKSPACE-REQUIRED` by the legacy `themis-check`); the driver links reachable modules into one merged module for the existing checker and lowerer and is not separate compilation. | THEMIS-DIAG-REG-001 |
| 0.0.6 | 1 January 2027 | Additive registry change for WP-27 static capability rights (V1.1 closure): adds one `capability` code, `CAP-RIGHT-ABSENT` (a call to a function whose `grant ... requires RIGHT, ...` annotation names a right that the caller's live capability value does not hold; emitted by the authority checker; remediation never `MachineApplicable`), 122 codes in total (syntax 41, type 20, coherence 3, budget 5, monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 7, error 12), sorted by code; schema_version stays `1.2` and the 13-member `category` enumeration is unchanged; no existing code changed. | THEMIS-DIAG-REG-001 |
