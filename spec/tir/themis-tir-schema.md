# Themis Intermediate Representation (TIR) Schema Companion Artifact

**Document ID:** THEMIS-TIR-SCHEMA-001  
**Version:** 0.0.2  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §7.1, §7.2, §7.3  
**Date:** 30 December 2026  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md))  
**Schema version:** 0.0.2  
**Canonical form version:** 0.0.2

## 0. Authority and scope

This document is the versioned TIR schema companion normative artifact required by
[THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md) and published
under `spec/tir/` by [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md). Canonical TIR is
a control-flow graph with typed SSA values and explicit regions and blocks, and it is
kept separate from every optimizer normal form
([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)).

The owning specification remains the single normative definition of the TIR schema and
its canonicalization; this artifact publishes the concrete v0.0.2 schema surface, the
canonical form, the hashed encoding, the hash input, the digest record and the golden
fixture corpus. If this artifact and the owning specification differ, the owning
specification wins.

Authority boundaries:

- [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) owns the canonical TIR shape, the
  deterministic CBOR hashed form, the hash-input field order, the digest record and the
  reserved generation and export fields.
- [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md) owns publication, the two version
  fields, immutability, bump rules and the mandatory hash re-baseline.
- [THEMIS-VERSION-001 §5](../compatibility/versioning-policy.md) owns the house bump
  rule applied to every versioned artifact.
- The Language Design Specification owns the language semantics that TIR must preserve
  ([THEMIS-LANG-LDS-001 §15](../language/themis-language-design-spec.md), §4 to §6).
- [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md) owns the closed V1 supported subset,
  [DR-LDS-O11](../../docs/decisions/DR-LDS-O11.md) the compile-time budgets and
  [DR-LDS-O12](../../docs/decisions/DR-LDS-O12.md) the monomorphization caps and
  specialization identities.

Scope of v0.0.2. This version is the additive MINOR extension of v0.0.1 that covers the
V1 closed subset of DR-LDS-O14 so that an ANS to TIR to ANS round trip over the subset is
representable. The model has 17 type kinds (7 scalar kinds plus record, enum, tuple,
array, slice, linear, atomic, borrow, fn and param), 8 declaration kinds, the required
module metadata block, 21 instruction kinds, 5 terminator kinds, 5 region kinds and
block parameters for value-producing `if` and `match` joins. v0.0.2 does **not** include a
parser, a compiler or a type checker, and does not include fresh type variables,
inference constraints or diagnostics: those belong to the compiler and the diagnostic
record, never to TIR.

Normative keywords MUST, MUST NOT, SHOULD, SHOULD NOT and MAY have the meanings defined
in [THEMIS-LANG-LDS-001 §0.1](../language/themis-language-design-spec.md). The schema
is ASCII-only and written in English.

## 1. Model

The model is the closed-world data model of schema v0.0.2. The JSON Schema in
[`themis-tir-schema.schema.json`](themis-tir-schema.schema.json) and the structural
validation in [`scripts/tir_ref.py`](../../scripts/tir_ref.py) enforce the same
constraints: every object rejects unknown fields.

### 1.1 Document envelope

| Field | Type | Rule |
|---|---|---|
| `tir_schema_version` | string | MUST be `"0.0.2"`; any other required version, including `"0.0.1"`, is rejected (TIR-21). |
| `canonical_form_version` | string | MUST be `"0.0.2"`; see §4 for its independent bump rule. |
| `source_revision` | string | Non-empty shared source-revision identifier; the same identifier is used by the package manifest and lock record ([DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md)). |
| `module` | object | One module, defined in §1.2. |

No timestamp, host path, locale-dependent formatting, random identifier, fresh type
variable, diagnostic or producer local name may appear in a TIR document.

### 1.2 Module

| Field | Type | Rule |
|---|---|---|
| `module_id` | string | Stable module identifier, non-empty. |
| `generation_id` | string | Reserved generation ID placeholder from the first schema version (D-01, D-13); carried opaquely as a non-empty string. |
| `module_name` | string | Module name, non-empty; kept so the canonical module header is reconstructable. |
| `aliasing` | string | The single declared aliasing model name (V1: `tree_borrows`), non-empty. |
| `export_table` | object | `{schema_version, exports}`; `schema_version` MUST be `"0.0.2"`; `exports` is an array of entries defined below. The table MAY be empty. |
| `declarations` | array | Source-order declaration records (may be empty only in a module with no declarations; every function requires a `fn` declaration, so a module with functions has at least those). |
| `metadata` | object | Required metadata block (§1.2.3). |
| `functions` | array | Non-empty array of functions, defined in §1.4. |

#### 1.2.1 Export table

An export entry is `{version, kind, symbol_id, export_name, signature?}`:

- `version` is an integer >= 1.
- `kind` is from the closed set `fn`, `capability`, `const`.
- `export_name` values are unique in the table.
- For `kind: "fn"`, `signature` MUST be present, `symbol_id` MUST resolve to a function
  in the module, and `signature` MUST equal that function's `signature`.
- For `kind: "capability"` or `kind: "const"`, `signature` MUST be absent and
  `symbol_id` MUST resolve to a declaration of that kind in `declarations`.

#### 1.2.2 Declarations

Every declaration carries `kind`, `symbol_id` and `name`; `symbol_id` is unique across
the module and every declaration kind has its own additional closed key set:

| `kind` | Additional fields | Rule |
|---|---|---|
| `record` | `generic_params`, `fields` | `fields` is a non-empty ordered array of `{name, type}` with unique field names. Record declarations define structural record types. |
| `enum` | `generic_params`, `variants` | `variants` is a non-empty array of `{name, payload}`; `payload` is an array of type objects (possibly empty). |
| `trait` | `generic_params`, `methods` | `methods` is an array of `{name, signature, effects}`; each `signature` is `{params, result}` and `effects` is the declared effect set. |
| `impl` | `generic_params`, `trait_name`, `for_type`, `methods` | `trait_name` resolves to a `trait` declaration name; `for_type` is a type object; `methods` is an array of function ids (`f<n>`) resolving to `functions`. |
| `capability` | none | `{}` plus the common fields. |
| `grant` | `capability`, `boundary` | `capability` resolves to a `capability` declaration name; `boundary` is an identifier. |
| `const` | `type`, `value`, `budget` | `type` is a type object; `value` is a constant literal validated by §1.6.1; `budget` is an integer in `[0, 2^64 - 1]` (the declared per-const step budget). |
| `fn` | `function_id` | `function_id` (`f<n>`) resolves to a function in `functions`; the declaration `symbol_id` MUST equal the function `symbol_id` and `name` MUST equal `display_name`. Every function has exactly one `fn` declaration. |

#### 1.2.3 Metadata

`metadata` is a required closed object `{compile_time_budgets, monomorphization_caps,
specializations}`:

- `compile_time_budgets` has exactly `recursion_depth`, `type_length`,
  `const_eval_fuel`. Each value is `{limit, source}` where `limit` is an integer in
  `[0, 2^64 - 1]` and `source` is from the closed set `default` or `build_profile`.
  Provisional defaults: 128, 1048576 and 1000000
  ([DR-LDS-O11](../../docs/decisions/DR-LDS-O11.md)). Effective const-eval fuel for one
  const declaration is `min(declared const budget, compile_time_budgets.const_eval_fuel)`.
- `monomorphization_caps` has exactly `instantiation_depth`, `specializations_per_item`,
  `code_size_bytes`, `build_time_seconds`, each `{limit, source}` with the same shape
  and source closed set. Provisional defaults: 128, 1024, 67108864 and 300
  ([DR-LDS-O12](../../docs/decisions/DR-LDS-O12.md)). **`build_time_seconds` is recorded
  only and is never enforced**: enforcement would make the accepted build depend on
  machine speed and break determinism. The recorded values are the ones the build used.
- `specializations` is an array of `{identity, symbol_id, type_args}` sorted in strict
  ascending order of `identity`. `identity` MUST equal the canonical text
  `<symbol_id>[<arg1>,<arg2>,...]` of §1.10; `symbol_id` MUST resolve to a declaration or
  function symbol; `type_args` is a non-empty array of type objects and binds the target
  function generic parameters in declared order.

### 1.3 Types

Types are closed objects with `kind` from the 17-kind closed set:

| `kind` | JSON form | Rule |
|---|---|---|
| `i64` | `{"kind":"i64"}` | The `Int` scalar type. |
| `bool` | `{"kind":"bool"}` | The `Bool` scalar type. |
| `unit` | `{"kind":"unit"}` | The `Unit` type. |
| `f64` | `{"kind":"f64"}` | The `Float` scalar type. A Float literal value is a canonical decimal string (never a JSON number), see §1.6.1. |
| `text` | `{"kind":"text"}` | The `Text` scalar type. |
| `bytes` | `{"kind":"bytes"}` | The `Bytes` scalar type. A Bytes literal value is a lowercase hex string with an even number of digits. |
| `allocator` | `{"kind":"allocator"}` | The explicit allocator value type. |
| `record` | `{"kind":"record","fields":[{"name":<ident>,"type":<ty>}]}` | Structural record type: `fields` is non-empty with unique names; record types are structural and a record pattern name does not impose a nominal constraint. |
| `enum` | `{"kind":"enum","name":"<Name>","args":[<ty>]}` | Nominal enum type application; `args` is empty for a non-generic enum and binds the enum generic parameters in declared order otherwise. |
| `tuple` | `{"kind":"tuple","elements":[<ty>]}` | Non-empty ordered element list. |
| `array` | `{"kind":"array","element":<ty>,"size":u64}` | Fixed-size array; `size` is an integer in `[1, 2^64 - 1]`. |
| `slice` | `{"kind":"slice","element":<ty>}` | Slice of an element type. |
| `linear` | `{"kind":"linear","element":<ty>}` | Linear resource wrapper type. |
| `atomic` | `{"kind":"atomic","element":<ty>}` | Atomic cell of an element type (two-tier atomics, §1.6). |
| `borrow` | `{"kind":"borrow","region":<ident>,"mutable":bool,"target":<ty>}` | Named-region borrow of `target`. |
| `fn` | `{"kind":"fn","params":[<ty>],"result":<ty>}` | Function type value. |
| `param` | `{"kind":"param","name":"<Name>"}` | Generic parameter reference; the name MUST be declared in the enclosing `generic_params`. |

Type equality is structural on the JSON value: two types are equal when their closed
objects are equal (lists ordered, object keys by name).

### 1.4 Functions

| Field | Type | Rule |
|---|---|---|
| `id` | string | Function identifier matching `^f[0-9]+$`, unique in the module. |
| `symbol_id` | string | Stable symbol identifier, non-empty, unique in the module. |
| `display_name` | string | Display name, non-empty. |
| `visibility` | string | Closed set: `public`, `private`. |
| `signature` | object | `{params, result}`; `params` is an array of type objects and `result` is a type object. |
| `arguments` | array | Entry typed SSA values `{id, type}`; value ids match `^v[0-9]+$`; count and types MUST equal `signature.params` in order. |
| `entry_block` | string | Block id of the entry block; MUST resolve within the function and that block MUST declare `params: []`. |
| `regions` | array | Non-empty array of regions (§1.5). |
| `coverage` | object | Coverage marker pair (§1.8); MUST be present on every function. |
| `effects` | array | Declared effect set: unique identifier strings; empty for no effects. |
| `generic_params` | array | Generic parameters `{name, bound?}`; `bound` is an identifier when present; names unique. |

Function ids, value ids, block ids and region ids are assigned deterministically by the
compiler in source order; the schema fixes only their canonical form (§1.9). Fresh type
variables, inference constraints and diagnostics are compiler-internal and MUST NOT
appear in TIR.

### 1.5 Regions and blocks

A region groups blocks and carries a coverage marker pair. Regions are explicit; region
membership does not restrict CFG edges. Nested regions are an additive extension point
under D-10.

| Field | Type | Rule |
|---|---|---|
| `id` | string | Region identifier matching `^r[0-9]+$`, unique in the function. |
| `kind` | string | Closed set: `function_body`, `loop_body`, `branch`, `scope`, `region_alloc`. |
| `name` | string | Identifier; MUST be present exactly when `kind` is `region_alloc`, and absent otherwise. It is the region name of `region NAME alloc ALLOC do`. |
| `allocator` | string | Identifier; MUST be present exactly when `kind` is `region_alloc`, and absent otherwise. |
| `blocks` | array | Non-empty array of blocks; block ids match `^b[0-9]+$` and are unique across all regions of one function. |
| `coverage` | object | Coverage marker pair (§1.8); MUST be present on every region. |

A block is `{id, params?, scope_name?, instructions, terminator}`:

- `params` is an optional array of block parameters `{id, type}`; when absent it is
  empty. Each `id` matches `^v[0-9]+$` and is defined exactly once in the function (it
  MUST NOT collide with an argument, another block parameter or an instruction id).
  Block parameters are the SSA values at block entry and carry join values for
  value-producing `if` and `match` expressions.
- `scope_name` is an optional identifier allowed only on the first block of a region
  of kind `scope`; the first block of a `scope` region MUST carry it. It is the name of
  `scope NAME`.
- `instructions` is an array of instructions in program order.
- `terminator` is exactly one terminator; every block MUST have exactly one terminator
  (TIR-19).

Edge rule for every control-flow edge (`br`, `cond_br` `then` and `else`, every `switch`
arm and `switch` `default`): the edge is `{target, args}` where `target` resolves to a
block of the same function and `args` is an array of value ids; `len(args)` MUST equal
`len(target.params)` and `args[i]` type MUST equal `target.params[i].type`. The entry
block MUST declare `params: []` (`params` absent or empty).

Canonical join conventions: an `if` expression joins at one block with exactly one
parameter that receives the branch result; a `match` expression uses one shared join
block with exactly one parameter that receives the selected arm result; a loop carries
loop state through block parameters and passes the next state as the back-edge `args`.
Parameter order is fixed by the order blocks are created during lowering. Dominance and
def-use ordering checks belong to the compiler and the verifier; the schema checks
definition-once, reference resolution and edge type agreement only.

### 1.6 Typed SSA values and instructions

Every value is typed and defined exactly once in its function: as a function argument,
as a block parameter or as the `id` of an instruction. A use site is the bare value id
string, for example `"v2"`. Every instruction carries `kind`, `id` and `type`; `type`
is the instruction result type.

#### 1.6.1 Literal values

`const` instructions and `const` declarations carry `value` typed by `type`:

| `type.kind` | `value` |
|---|---|
| `i64` | JSON integer in `[-9223372036854775808, 9223372036854775807]`. |
| `bool` | JSON `true` or `false`. |
| `unit` | JSON `null`. |
| `f64` | Canonical decimal string matching `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`; a JSON number is rejected so no binary floating-point round trip occurs. |
| `text` | JSON string. |
| `bytes` | Lowercase hex string with an even number of digits. |

Const values are restricted to these scalar kinds; `const` instructions and `const`
declarations with any other type kind are rejected.

#### 1.6.2 Instructions (21 kinds)

| `kind` | Fields | Typing rule |
|---|---|---|
| `const` | `id`, `type`, `value` | Literal value per §1.6.1. |
| `let` | `id`, `name`, `type`, `value` | `name` matches `^[A-Za-z_][A-Za-z0-9_]*$`; `value` resolves and its type equals `type`. Binds a display name to an SSA value. |
| `binop` | `id`, `op`, `operands`, `type` | `op` closed set and two operand values per §1.6.3. |
| `call` | `id`, `callee`, `arguments`, `type` | `callee` is a function id `f<n>` for a non-generic function, or a specialization identity recorded in `metadata.specializations`. `arguments` types equal the callee instantiated `signature.params` (for a specialization identity the type arguments bind the generic parameters in order); `type` equals the instantiated `signature.result`. A generic function MUST be called through its specialization identity. |
| `const_ref` | `id`, `symbol`, `type` | `symbol` resolves to a `const` declaration symbol; `type` equals that declaration `type`. |
| `unary` | `id`, `op`, `operand`, `type` | `op` is `not`; `operand` is `bool`; `type` is `bool`. |
| `tuple` | `id`, `elements`, `type` | `type` is a tuple type; `elements` count and types equal `type.elements` in order. |
| `record_literal` | `id`, `fields`, `type` | `fields` is an ordered array of `{name, value}`; `type` is a record type; field names and value types equal `type.fields` in order. |
| `variant` | `id`, `enum`, `variant`, `payload`, `type` | `enum` names an enum declaration, `variant` names one of its variants; `type` is the matching enum type application; `payload` values match the variant payload types after binding the enum generic parameters with `type.args`, in order. |
| `field` | `id`, `base`, `field`, `type` | `base` is a value of a record type; `field` names one of its fields; `type` equals that field's type. |
| `array_literal` | `id`, `elements`, `element_type`, `size`, `type` | `type` is an array type; `size` equals `len(elements)` (>= 1) and `type.size`; `element_type` equals `type.element`; each element value has the element type. |
| `borrow` | `id`, `region`, `mutable`, `value`, `type` | `type` is a borrow type whose `region` and `mutable` equal the fields and whose `target` equals the borrowed value's type. |
| `atomic` | `id`, `value`, `type` | `type` is an atomic type whose `element` equals the wrapped value's type. |
| `move` | `id`, `value`, `type` | `type` equals the moved value's type. |
| `load_atomic` | `id`, `tier`, `place`, `type` | `tier` in `seq`, `relaxed`; `place` is a value id of atomic type `atomic<T>`; `type` equals `T`. |
| `store_atomic` | `id`, `tier`, `place`, `value`, `type` | `tier` in `seq`, `relaxed`; `place` is a value id of atomic type `atomic<T>`; `value` has type `T`; `type` is `unit`. |
| `cas` | `id`, `tier`, `place`, `expected`, `desired`, `type` | `tier` in `seq`, `relaxed`; `place` is a value id of atomic type `atomic<T>`; `expected` and `desired` have type `T`; `type` is `bool`. |
| `dispatch` | `id`, `callee`, `arguments`, `type` | `callee` is an identifier that MUST equal an `export_name` of an export entry with `kind: "fn"`; `arguments` count and types equal that export `signature.params`; `type` equals its `signature.result`. Dispatch indirection is recorded as its own instruction. |
| `region_alloc` | `id`, `region`, `allocator`, `type` | `region` and `allocator` MUST match a region of kind `region_alloc` with the same `name` and `allocator` in the function; `type` is `unit`. Represents `region REGION alloc ALLOC do`. |
| `variant_payload` | `id`, `scrutinee`, `variant`, `index`, `type` | `scrutinee` is a value of an enum type; `variant` names one of its variants; `index` is an integer within the variant payload arity; `type` equals the bound payload type at `index`. Reading a payload after a `match` variant arm uses this instruction with the scrutinee value. |
| `unsupported_construct` | `id`, `construct`, `source_text`, `type` | `construct` is from the closed set of exactly two values: `load` and `unload`; `source_text` is canonical text and MUST match `^load "[^"\n]+"$` for `load` and `^unload [A-Za-z_][A-Za-z0-9_]*$` for `unload`; `type` is `unit`. Any other construct value is rejected. |

#### 1.6.3 `binop` operator typing rules

The closed operator set is `add sub mul div rem eq ne lt le gt ge and or` (13 ops):

| Group | `op` | Operands | Result |
|---|---|---|---|
| Numeric arithmetic | `add`, `sub`, `mul`, `div` | two values of the same scalar type `i64` or `f64` | that same type |
| Integer remainder | `rem` | two `i64` values | `i64` |
| Equality | `eq`, `ne` | two values of the same type in `i64`, `f64`, `bool`, `text` | `bool` |
| Order | `lt`, `le`, `gt`, `ge` | two values of the same type in `i64`, `f64` | `bool` |
| Logical | `and`, `or` | two `bool` values | `bool` |

No other operator is in the closed set.

### 1.7 Terminators (5 kinds)

| `kind` | Fields | Rule |
|---|---|---|
| `return` | `value` | `value` resolves and its type equals the function `signature.result`. |
| `br` | `target`, `args` | Edge rule of §1.5. |
| `cond_br` | `cond`, `then`, `else` | `cond` resolves to `bool`; `then` and `else` are edges `{target, args}` matching §1.5. |
| `switch` | `scrutinee`, `arms`, `default?` | Terminator for `match`; rules below. |
| `unreachable` | none | Marks unreachable termination of control flow. |

#### 1.7.1 `switch` for `match`

`switch` is `{kind: "switch", scrutinee, arms, default?}`. `scrutinee` resolves to a
value. `arms` is a non-empty array; each arm has `pattern_kind` from the closed set
`variant`, `int`, `text`, `bool`, `wildcard`, `ident`, the pattern fields of its kind,
and a terminator edge `{target, args}`:

| `pattern_kind` | Extra fields | Rule |
|---|---|---|
| `variant` | `variant`, `payload_count` | Scrutinee type is `enum`; `variant` names a declared variant of the enum declaration; `payload_count` equals that variant payload arity. |
| `int` | `value` (i64 integer) | Scrutinee type is `i64`. |
| `text` | `value` (string) | Scrutinee type is `text`. |
| `bool` | `value` (boolean) | Scrutinee type is `bool`. |
| `wildcard` | none | Catch-all `_` pattern. |
| `ident` | `value` (identifier) | Catch-all binding pattern `name`. |

Closed rules for `switch`:

- Arms have distinct patterns: variant arms name distinct variants, literal arms carry
  distinct values, and at most one catch-all arm (`wildcard` or `ident`) is allowed.
- A `match` on an enum uses variant arms. `default` MUST be present when the arms are
  not exhaustive and MUST be absent when they are exhaustive or a catch-all arm is
  present. The enum arms are exhaustive when every declared variant is covered; a `bool`
  scrutinee is exhaustive when both `true` and `false` are covered; an `i64` or `text`
  scrutinee is exhaustive only through a catch-all arm or `default`.
- `default` is an edge `{target, args}` matching §1.5. When a catch-all arm is present,
  `default` MUST be absent.
- Reconstructing `match`: variant arms print their variant pattern with the payload
  binder positions counted by `payload_count`; literal arms print their literal value;
  `wildcard` prints `_`; `ident` prints its name; `default` is printed only for a
  non-exhaustive match with no catch-all arm. Payload values are read by
  `variant_payload` instructions on the scrutinee value with the arm variant and payload
  index.

### 1.8 Analysis coverage markers

Every function and every region carries `coverage`: `{effects, capabilities}`. Each
value is from the closed set `absent`, `present`, `incomplete`. A missing marker is
rejected and is never defaulted to `absent` (TIR-20): `absent` states that the analysis
ran and found nothing, while `incomplete` states that the analysis did not cover the
entity. The vocabulary is fixed; new marker values are an additive extension point under
D-10 that is not used by any previous valid TIR.

### 1.9 Canonical identifier discipline

Value ids, block ids, region ids and function ids are explicit decimal sequences
(`v0`, `v1`, ...; `b0`, ...; `r0`, ...; `f0`, ...). The compiler assigns them
deterministically in source order; the schema fixes only their format. General
dominance, def-use ordering checks and deterministic assignment belong to the compiler
and the verifier; the schema-aware validate operation of
[THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) accepts only
canonical TIR. Fixtures in §5 carry their ids directly.

### 1.10 Specialization identity and type text rendering

A specialization identity is `<symbol_id>[<arg1>,<arg2>,...]`, where each `<arg>` is the
deterministic type text of the corresponding `type_args` entry. The text rendering is:

| Type | Text form |
|---|---|
| scalar kinds | the kind name (`i64`, `bool`, `unit`, `f64`, `text`, `bytes`, `allocator`) |
| `record` | `record{name:type,...}` in field order |
| `enum` | `Name` when `args` is empty, `Name<arg1,arg2>` otherwise |
| `tuple` | `(type,...)` |
| `array` | `[element;size]` |
| `slice` | `[element]` |
| `linear` | `linear<element>` |
| `atomic` | `atomic<element>` |
| `borrow` | `&region target` or `&mut region target` when mutable |
| `fn` | `fn(param,...)->result` |
| `param` | the parameter name |

The `identity` field of `metadata.specializations` MUST equal this rendering, and the
array MUST be strictly ascending by identity (bytewise string order).

### 1.11 Entity coverage matrix of v0.0.2

The entity labels `TIR-01` to `TIR-16` follow the TIR schema draft
([`docs/design/tir-schema-draft.md`](../../docs/design/tir-schema-draft.md)); the draft
is design input only.

| Entity | v0.0.2 status | Notes |
|---|---|---|
| TIR-01 module and symbol identity | Core | `module_id`, `module_name`, `symbol_id`, `display_name`, `visibility`, source-order declarations and export table. |
| TIR-02 types and generic instances | Core | 17 type kinds, generic parameters and bounds, structural records, nominal enums, specialization identities. |
| TIR-03 control-flow graph | Core | Blocks, block parameters, all five terminators, explicit regions, call, dispatch and return edges. |
| TIR-04 data-flow relationships | Core | Typed SSA ids, deterministic definition-once, block parameters for joins. |
| TIR-05 ownership and borrowing | Core | `borrow` type and borrow instruction with region and mutability; `move` instruction; `linear` type. |
| TIR-06 lifetimes and regions | Core | Lexical regions with `region_alloc` regions carrying `name` and `allocator`; explicit allocator type. |
| TIR-07 effects and capabilities | Core | Declared `effects` sets, capability and grant declarations, export kind `capability`. |
| TIR-08 contracts and invariants | Not represented | Out of the V1 closed subset; additive extension point under D-10. |
| TIR-09 error and termination paths | Partial | `return`, `unreachable` and `switch`; `Result` and `Option` are ordinary enum types. |
| TIR-10 concurrency and synchronization | Partial | `scope_name` on a `scope` region and the two-tier atomic instructions `load_atomic`, `store_atomic`, `cas`. |
| TIR-11 resource acquisition and release | Partial | Linear types and capability grants; acquisition/release path facts are additive under D-10. |
| TIR-12 source maps and provenance | Partial | `source_revision` and `unsupported_construct` canonical source text only. |
| TIR-13 build and dependency provenance | Partial | `source_revision`, `generation_id`, `export_table`, and the `metadata` budget and cap records with their `source`. |
| TIR-14 verification claims and evidence references | Not represented | Reference fields are additive under D-10. |
| TIR-15 platform and ABI assumptions | Not represented | Additive extension point under D-10. |
| TIR-16 analysis coverage markers | Core | Required marker pair on every function and region (§1.8). |

## 2. Canonical JSON review projection

Canonical JSON under [RFC 8785 (JCS)](https://www.rfc-editor.org/rfc/rfc8785) is the
**review projection** of canonical TIR (D-01). It is never hashed and never accepted as
canonical TIR. The review projection serializes the model of §1 directly:

- Object keys are sorted by UTF-16 code units of the key string; arrays keep their
  model order (which is fixed by the model, not by discovery order).
- Strings use JCS escaping: short escapes for control characters, `\u00xx` with
  lowercase hex for the remaining control characters, literal UTF-8 for all other
  characters, no lone surrogates.
- Numbers: v0.0.2 has JSON integers only (i64 values, array sizes, const budgets,
  export versions and similar). Integers serialize as plain decimal digits. Float
  values are canonical decimal strings, so a JSON floating-point literal or a non-finite
  literal is rejected; there is no `1.0` or exponent form in a TIR projection.
- No insignificant whitespace. A projection file MUST consist of the exact JCS bytes
  of the document with no trailing bytes; the schema-aware validate operation rejects a
  non-canonical projection (TIR-18) rather than normalizing it.

The closed-world JSON Schema for this projection is
[`spec/tir/themis-tir-schema.schema.json`](themis-tir-schema.schema.json) (JSON Schema
draft 2020-12, `$id` `urn:themis:tir-schema:0.0.2`, `additionalProperties: false` at
every object; 17 type kinds, 21 instruction kinds, 5 terminator kinds, 5 region kinds,
8 declaration kinds and 3 export kinds). Structural rules that JSON Schema cannot
express (unique ids, reference resolution, type agreement, generic parameter binding,
specialization sort and identity rendering, `switch` exhaustiveness, `scope_name`
placement, region allocator matching, canonical bytes) are stated in §1 and enforced by
[`scripts/tir_ref.py`](../../scripts/tir_ref.py).

## 3. Deterministic CBOR hashed form and `tir_hash`

### 3.1 Encoding

The hashed form of canonical TIR is deterministic CBOR: the core deterministic encoding
of [RFC 8949 §4.2.1](https://www.rfc-editor.org/rfc/rfc8949). The encoder MUST use
preferred serialization (shortest integer and length forms), definite lengths only,
no indefinite-length items, and map keys sorted in bytewise lexicographic order of
their deterministic encodings. A decoder MUST reject a non-preferred form, an
indefinite-length item, an unsorted or duplicate map key, a tag, or a floating-point
item (TIR-CBOR-01).

### 3.2 Mapping from the review projection to the CBOR data model

The CBOR data model is exactly the JSON projection data model of §1: JSON objects
become CBOR maps keyed by text strings, JSON arrays become CBOR arrays, JSON strings
become CBOR text strings, JSON integers become CBOR integers (major type 0 or 1),
JSON booleans become `true`/`false`, and JSON `null` becomes `null`. Float and Bytes
values are text strings in the model and therefore CBOR text strings. Byte strings and
tags are not produced. The CBOR bytes are a function of the semantic TIR value only;
the JSON formatting of a projection never reaches the hashed form.

### 3.3 Hash input formula

The `tir_hash` input is the byte concatenation, in this fixed order, of
[DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md):

```text
domain_separation_tag
||| length_prefix(tir_schema_version)
||| length_prefix(canonicalization_version)
||| length_prefix(source_revision)
||| canonical_cbor_bytes
```

Byte-exact definitions for v0.0.2:

- `domain_separation_tag`: the fixed 18-byte ASCII string `themis-tir-hash-v0`
  (hex `7468656d69732d7469722d686173682d7630`). It prevents substitution of this
  digest with any other hash of the project.
- `length_prefix(s)`: `u32be(len(utf8(s))) || utf8(s)`, a four-byte big-endian
  unsigned byte length of the UTF-8 encoded string followed by the UTF-8 bytes.
- `tir_schema_version`: the `tir_schema_version` field of the document (`"0.0.2"`).
- `canonicalization_version`: the `canonical_form_version` field of the document
  (`"0.0.2"`). The hash input field name of D-01 and the `canonical_form_version` field
  of D-10 name the same version value.
- `source_revision`: the shared source-revision identifier of §1.1.
- `canonical_cbor_bytes`: the deterministic CBOR encoding of §3.1.

The digest is computed over this complete concatenation, not over the CBOR bytes alone
(TIR-HASH-01). Two documents that differ only in schema version, canonical form
version or source revision produce different inputs and never compare equal
(TIR-HASH-02).

### 3.4 Digest record

Every recorded `tir_hash` is the object
`{canonicalization_version, hash_algorithm, digest}` (keys in JCS order:
`canonicalization_version`, `digest`, `hash_algorithm`):

| Field | Rule |
|---|---|
| `canonicalization_version` | Equals the `canonical_form_version` used to hash; `"0.0.2"` for this publication. |
| `hash_algorithm` | Closed set: `sha-256` (default, FIPS 180-4) or `blake3` (allowed alternative). The selected algorithm is named in the record. |
| `digest` | Lowercase hexadecimal digest of the §3.3 hash input under `hash_algorithm`. SHA-256 digests are 64 lowercase hex characters. |

A bare digest with no version tuple, a record with an unknown `hash_algorithm`, or a
comparison across different version tuples MUST be rejected (TIR-23). The reference
tool in [`scripts/tir_ref.py`](../../scripts/tir_ref.py) implements `sha-256` and
recognizes `blake3` as an allowed algorithm name that it does not compute (standard
library only).

## 4. Version fields and bump rules

Two independent version fields follow
[DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md) and
[THEMIS-VERSION-001 §5](../compatibility/versioning-policy.md):

- `schema_version` (carried in a TIR document as `tir_schema_version`) versions the
  schema surface. An **additive** change - a new optional field, a new entity, a new
  closed-set value that no previous valid TIR used - is a MINOR bump of
  `schema_version`.
- A **semantic** change - the meaning or guarantee of an existing field, rule or
  canonical byte changes - is a MAJOR-class change recorded as a MINOR bump under the
  `0.y.z` house rule, resetting PATCH to zero.
- `canonical_form_version` changes only with a canonical-form change and never silently
  with a `schema_version` bump. It is recorded as `canonicalization_version` in the
  digest record and participates in the hash input.
- A published canonical form is **immutable**: a correction is a new version, never an
  in-place edit.
- Every `schema_version` bump forces a hash **re-baseline**: every fixture digest in §5
  is recomputed under the new version tuple and recorded before publication. Hashes from
  different version tuples are never compared.

Migration from 0.0.1 to 0.0.2. v0.0.2 is an additive MINOR bump of the schema surface:
it adds type kinds, declarations, required `metadata`, `effects`, `generic_params`,
instructions, the `switch` terminator, the `region_alloc` region kind, block parameters
and `scope_name`. Because the canonical node shapes and required document fields
changed, `canonical_form_version` is bumped to `0.0.2` in the same publication and every
positive fixture digest is re-baselined under the tuple (`0.0.2`, `0.0.2`). A document
with `tir_schema_version` or `canonical_form_version` `"0.0.1"` MUST be rejected
(TIR-21); hashes from the 0.0.1 tuple are never compared with 0.0.2 hashes. The owning
specification text for this model is recorded in the specification set in the same
change record.

## 5. Fixtures and expected hashes

Fixtures live under `spec/tir/fixtures/` and are canonical JSON review projection files
in the exact JCS bytes of §2 (no trailing newline). Each positive fixture has a digest
record under `tir_schema_version` `0.0.2`, `canonical_form_version` `0.0.2`,
`hash_algorithm` `sha-256` in
[`expected-tir-hashes.json`](fixtures/expected-tir-hashes.json). Source revisions in the
fixtures are synthetic strings of the form `fixture:tir-NN`.

### 5.1 Positive fixtures (28)

| Fixture | Subject | `hash_algorithm` | `digest` |
|---|---|---|---|
| [`TIR-01.json`](fixtures/TIR-01.json) | hello with `let` and `binop`: `let x = arg + 1; return x` | `sha-256` | `c83e96e253f726638975bee3da7fd72747693ca498a2299716276bde0f1cb2e9` |
| [`TIR-02.json`](fixtures/TIR-02.json) | `if`/`else` as `cond_br` over two return blocks with booleans | `sha-256` | `278ec373ee21686e30659d07e5a203ad7e6be81de033e6944fa2469bc2cb8cf5` |
| [`TIR-03.json`](fixtures/TIR-03.json) | `call` from a public function to a private callee with matching signature | `sha-256` | `eefe2d3087d1a6a8d4f8bbf9cae26c5fb6a916f0c8ab6d648d1fad02ad18a00e` |
| [`TIR-04.json`](fixtures/TIR-04.json) | block and region skeleton: two regions, `br`, `unreachable`, `unit` | `sha-256` | `8906f50c42df00d8685fa97f0d19d630b79341183268e79b91e1f38ef26e4492` |
| [`TIR-05.json`](fixtures/TIR-05.json) | module identity with versioned export table (`kind: fn`, `version: 1`) and `generation_id` | `sha-256` | `8d9923250848224316c3b5902497e4b269b814d63de14a3e091ff74b01acf0a4` |
| [`TIR-06.json`](fixtures/TIR-06.json) | analysis coverage markers separating `absent`, `present` and `incomplete`; `bool` result | `sha-256` | `653ac7b3cd8b87fe227eab69008e904588ebdb74aa1e330a3382311ba94bf1c6` |
| [`TIR-07.json`](fixtures/TIR-07.json) | record type (structural), record literal and `field` access; record declaration | `sha-256` | `64edd1c21d32bb66aa87b0953757fde1e9156a24536a34e18752fb99ebea7433` |
| [`TIR-08.json`](fixtures/TIR-08.json) | enum declaration, `variant`, `switch` with variant arms and `variant_payload` | `sha-256` | `ae97d4f549e630fd4ffd50a0fd7a373dad6f07fe6aeb73e78cb581ebe9804960` |
| [`TIR-09.json`](fixtures/TIR-09.json) | tuple type and tuple literal | `sha-256` | `b5247089debfafeea488dac13ae57202c2a5b9c5f21c1f543ea1f1f1527f1a0d` |
| [`TIR-10.json`](fixtures/TIR-10.json) | array type and `array_literal` with element type and size | `sha-256` | `401c8fb0d5a9e2ee9699fe01138f1d45fc058c940bfb407979ca990e8c1ebf6f` |
| [`TIR-11.json`](fixtures/TIR-11.json) | slice type parameter and let pass-through | `sha-256` | `3cc5fd7b7f030f814f9229e2ae8b68e396a7b192591736ffc857360291b5d09a` |
| [`TIR-12.json`](fixtures/TIR-12.json) | shared and mutable borrows in one named region | `sha-256` | `8c2e0234e2f148ecbcc0d0f1c2db1cf6eafb1b192e60958dd14ae7531340da44` |
| [`TIR-13.json`](fixtures/TIR-13.json) | linear type pass-through and atomic wrap instruction | `sha-256` | `e799c631164322905ea62f80f03f646344b0f94ffc828de24f2c035fae1144b2` |
| [`TIR-14.json`](fixtures/TIR-14.json) | function type value in signature and let | `sha-256` | `1135744dee38d77709a986027e7831ccfcf1b2d52d8dd2c46b17e23492b564aa` |
| [`TIR-15.json`](fixtures/TIR-15.json) | generic function with param type and bound, specialization identity call, build-profile budget and cap sources | `sha-256` | `8f07489b87995749ad46d691844153f140dd0fc986afe714390396fa9e8842e0` |
| [`TIR-16.json`](fixtures/TIR-16.json) | const declarations, `const_ref`, Float/Text/Bytes literals | `sha-256` | `7f799d15f5dd440d7851a13a73ff90986c8b78babbc2a459c17bb9e6fd8fdc0f` |
| [`TIR-17.json`](fixtures/TIR-17.json) | `load_atomic`, `store_atomic` and `cas` on the `seq` tier | `sha-256` | `ccb3d598ef2ca1876ca76759890e24758c430addb4279c45cb368969e655b4f0` |
| [`TIR-18.json`](fixtures/TIR-18.json) | `load_atomic`, `store_atomic` and `cas` on the `relaxed` tier | `sha-256` | `b86a68c2d9669a43ef024107c98aacb2b3d0e2e8ea7f6f6fdf1ec2e8025bb6b2` |
| [`TIR-19.json`](fixtures/TIR-19.json) | `dispatch` to an `export_name` fn export with signature agreement | `sha-256` | `18fb0a2ed733d7656215b0d7f262e5e484d7e03c79f69a701853e4e219f3a5d6` |
| [`TIR-20.json`](fixtures/TIR-20.json) | `region_alloc` region with `name` and `allocator` and the matching instruction | `sha-256` | `3a572e85bf10d63803fe5e3daf2dfd5d79666b81c7ee1b26eae14356a5f6ffa8` |
| [`TIR-21.json`](fixtures/TIR-21.json) | `scope` region with `scope_name` on its first block | `sha-256` | `1771cc79349ca57555d624d9de65e905dd00f88a820ba76ca2eba48029d32bcc` |
| [`TIR-22.json`](fixtures/TIR-22.json) | module with record, enum, trait, impl, capability, grant, const, fn declarations and fn/capability/const exports | `sha-256` | `51c6981c67f692bece41a5b6ad8aa092ae0e09521b936a002fc15b62ed5cf8c1` |
| [`TIR-23.json`](fixtures/TIR-23.json) | `unsupported_construct` for module-level `load "mod/path"` | `sha-256` | `734e9179b9dc5e8eede2331d56ccec240b64562b2bde912dc959fb78bc3c781b` |
| [`TIR-24.json`](fixtures/TIR-24.json) | `unsupported_construct` for module-level `unload some_mod` | `sha-256` | `166a1d7619f75357b882aef6e7aded796d6ec25a1de2bb1aa2917ba4516ceb74` |
| [`TIR-25.json`](fixtures/TIR-25.json) | `if` expression join: `cond_br` to branch blocks with `args` into one join block parameter | `sha-256` | `71fea1dbb450956ff25fb4ea9799656f4a1fb852ec4aa0b682d29c31f024b228` |
| [`TIR-26.json`](fixtures/TIR-26.json) | `match` expression join: `switch` arms pass `args` into one shared join block parameter | `sha-256` | `d38672a1c05c7caa6ce9878a3dcdc60a2a60207d3ef2c67815ba8d7e5b9e203c` |
| [`TIR-27.json`](fixtures/TIR-27.json) | loop body with a block parameter accumulator and a back-edge `br` with `args` | `sha-256` | `54532ba1da4f2db8eb6d71d7c3438e2ecaf33517f1a16fd59d3f5b9c892a721a` |
| [`TIR-28.json`](fixtures/TIR-28.json) | all 13 `binop` operators plus `unary not` over one function | `sha-256` | `d1889b8667dc210c143a514d242a0b5447efe18e93199bb3ded01badf75231f7` |

### 5.2 Negative fixtures (14)

| Fixture | Defect | Expected rejection |
|---|---|---|
| [`TIR-N01.json`](fixtures/TIR-N01.json) | Missing required `tir_schema_version` field | Structural rejection (TIR-21). |
| [`TIR-N02.json`](fixtures/TIR-N02.json) | Structurally valid document serialized with indentation and unsorted keys, not JCS | Canonical-form rejection (TIR-18); never silently normalized. |
| [`TIR-N03.json`](fixtures/TIR-N03.json) | Function without a `coverage` marker pair | Coverage marker presence rejection (TIR-20); never defaulted to `absent`. |
| [`TIR-N04.json`](fixtures/TIR-N04.json) | Type kind `i32` outside the 17-kind closed set | Structural rejection. |
| [`TIR-N05.json`](fixtures/TIR-N05.json) | `binop` operator `pow` outside the 13-operator closed set | Structural rejection. |
| [`TIR-N06.json`](fixtures/TIR-N06.json) | `switch` on an enum missing a variant arm and without `default` | Non-exhaustive match rejection. |
| [`TIR-N07.json`](fixtures/TIR-N07.json) | `unsupported_construct` for `macro`, which is not one of the two permitted constructs | Structural rejection. |
| [`TIR-N08.json`](fixtures/TIR-N08.json) | Missing required `metadata` object | Structural rejection. |
| [`TIR-N09.json`](fixtures/TIR-N09.json) | `monomorphization_caps.build_time_seconds` missing its `source` field | Structural rejection. |
| [`TIR-N10.json`](fixtures/TIR-N10.json) | Edge `args` count does not equal the target block parameter count | Block parameter edge rejection. |
| [`TIR-N11.json`](fixtures/TIR-N11.json) | `f64` const value written as a JSON number instead of a canonical decimal string | Canonical JSON float rejection. |
| [`TIR-N12.json`](fixtures/TIR-N12.json) | `metadata.specializations` not sorted in strict ascending identity order | Specialization ordering rejection. |
| [`TIR-N13.json`](fixtures/TIR-N13.json) | Edge `args` type does not equal the target block parameter type | Block parameter edge rejection. |
| [`TIR-N14.json`](fixtures/TIR-N14.json) | Specialization `identity` does not match the canonical text of `symbol_id` and `type_args` | Specialization identity rejection. |

The expected file is a canonical JCS document:

```json
{"canonicalization_version":"0.0.2","fixtures":{"TIR-01.json":{"canonicalization_version":"0.0.2","digest":"c83e96e253f726638975bee3da7fd72747693ca498a2299716276bde0f1cb2e9","hash_algorithm":"sha-256"}},"hash_algorithm":"sha-256","tir_schema_version":"0.0.2"}
```

The digest values in the tables and in the expected file MUST be the exact output of
`scripts/tir_ref.py`; a fixture change is a schema change that requires the version and
re-baseline rules of §4.

## 6. Conformance and compatibility fixtures

Golden fixture matrix of v0.0.2:

- **Same-version round trip.** For every positive fixture, the reference tool decodes
  the canonical CBOR bytes, re-encodes them, and compares bytes; any difference fails
  (TIR-18, TIR-CBOR-01). The canonical JSON projection is checked byte-for-byte against
  the JCS encoding of the parsed document.
- **Hash stability.** For every positive fixture, the recomputed digest record equals
  the record in `expected-tir-hashes.json` under the same version tuple
  (TIR-HASH-01, TIR-HASH-02).
- **Negative fixtures.** Every negative fixture MUST be rejected by the schema-aware
  validate operation and MUST NOT appear in the expected hash map.
- **Version gate.** A document that is structurally v0.0.2 but declares
  `tir_schema_version` or `canonical_form_version` `"0.0.1"` is rejected (TIR-21).

The fixture set exercises conformance test IDs `TIR-HASH-01`, `TIR-HASH-02`,
`TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-SCHEMA-02`, `TIR-18`, `TIR-19`,
`TIR-20`, `TIR-21`, `TIR-23`, `LOAD-01` (module ID, generation ID and versioned export
table), `BUDGET-META-01` (`compile_time_budgets`), `MONO-CAP-META-01`
(`monomorphization_caps` and specialization identities), `SUB-KW-01` (closed operator
set), `SUB-OWN-01` and `SUB-REG-01` (borrow, move, region, allocator), `SUB-LIN-01`,
`SUB-SCOPE-01`, `SUB-ATOM-01`, `SUB-EFF-01`, `SUB-CAP-01`, `SUB-GEN-01`,
`SUB-CONST-01`, `SUB-MOD-01` and `SUB-EXCL-01`.

Commands, run from the repository root:

```text
python3 scripts/tir_ref.py --self-test
python3 scripts/tir_ref.py verify-dir spec/tir/fixtures
python3 scripts/tir_ref.py hash spec/tir/fixtures/TIR-01.json
python3 scripts/tir_ref.py validate spec/tir/fixtures/TIR-N01.json
python3 scripts/check-docs.py
python3 scripts/check-docs.py --self-test
```

`verify-dir` exits 0 only when every positive fixture matches its expected digest
record and every negative fixture is rejected; otherwise it exits 1.

## 7. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 29 December 2026 | Initial publication of the TIR schema companion artifact under DR-ARCH-D01 and DR-ARCH-D10: minimal core model (`i64`, `bool`, `unit`; 4 instructions; 4 terminators), canonical JSON review projection, JSON Schema draft 2020-12, deterministic CBOR mapping, `tir_hash` input formula, digest record, bump rules, golden fixtures TIR-01 to TIR-06, negative fixtures TIR-N01 to TIR-N03 and the reference tool. | THEMIS-TIR-SCHEMA-001 |
| 0.0.2 | 30 December 2026 | Additive MINOR extension to the V1 closed subset of DR-LDS-O14: 17 type kinds (Float canonical decimal strings, Text, Bytes, allocator, structural record, nominal enum, tuple, array, slice, linear, atomic, borrow, fn, generic param); 8 declaration kinds and required module metadata (`compile_time_budgets`, `monomorphization_caps`, sorted `specializations`); `effects` and `generic_params` on functions; 21 instruction kinds (const_ref, unary, tuple, record_literal, variant, field, array_literal, borrow, atomic, move, load_atomic, store_atomic, cas, dispatch, region_alloc, variant_payload, unsupported_construct for load and unload only); `switch` terminator for `match`; `region_alloc` region kind; block parameters for value-producing `if` and `match` joins and `scope_name` on blocks; canonical form version 0.0.2; fixtures TIR-01 to TIR-28 and TIR-N01 to TIR-N14 re-baselined under the 0.0.2 version tuple. | THEMIS-TIR-SCHEMA-001 |
