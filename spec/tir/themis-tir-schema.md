# Themis Intermediate Representation (TIR) Schema Companion Artifact

**Document ID:** THEMIS-TIR-SCHEMA-001  
**Version:** 0.0.10  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §7.1, §7.2, §7.3  
**Date:** 2 January 2027  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md))  
**Schema version:** 0.0.10  
**Canonical form version:** 0.0.10  
**No-import V1 emission:** 0.0.9  
**Import-using emission:** 0.0.10

## 0. Authority and scope

This document is the versioned TIR schema companion normative artifact required by
[THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md) and published
under `spec/tir/` by [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md). Canonical TIR is
a control-flow graph with typed SSA values and explicit regions and blocks, and it is
kept separate from every optimizer normal form
([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)).

The owning specification remains the single normative definition of the TIR schema and
its canonicalization; this artifact publishes the concrete v0.0.10 schema surface, the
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

Scope of v0.0.8. This version is the additive MINOR extension of v0.0.7 that carries the
V1 language prerequisites of the pure-source standard-library modules `std.fs.path` and
`std.crypto.digest` (build plan item BP-Q-11; WP-23 language-gap measurement, design note
section 4) into canonical TIR, together with the bounded-iteration recursion budget. It
keeps every v0.0.7 rule and adds: nine instruction kinds that implement the predeclared
functions of [THEMIS-LANG-LDS-001 §4.5](../language/themis-language-design-spec.md) —
`text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`,
`bytes_slice`, `bytes_concat` and `int_bitwise` (closed `op` set `xor`, `and`, `or`, `not`,
`shl`, `shr` over 64-bit two's-complement wrapping patterns, with a shift count reduced
modulo 64) — and the optional module metadata field `recursion_budget` `{limit, source}`
that records the recursion depth budget of [THEMIS-LANG-LDS-001 §4.6](../language/themis-language-design-spec.md).
The closed instruction kind set grew from 38 to 47 kinds in 0.0.8 and grows to 53 in 0.0.9. The model has 22 type kinds,
53 instruction kinds, 11 switch pattern kinds, 5 terminator kinds, 7 region kinds,
8 declaration kinds and 3 export kinds. The grammar artifact THEMIS-GRAMMAR-001
(version 0.0.38) is unchanged by this version: the nine instruction kinds lower
predeclared functions written with the existing call syntax, and the recursion budget adds
no loop construct. v0.0.8 does **not** include a parser, a compiler or a type checker, and
does not include fresh type variables, inference constraints or diagnostics: those belong
to the compiler and the diagnostic record, never to TIR.

Scope of v0.0.9. This version is the additive MINOR extension of v0.0.8 for the V1.1/V1.2
closure prerequisites (work package WP-27: static capability rights, Bytes conversion
primitives, first-class function values and indirect calls). It keeps every v0.0.8 rule and
adds: the optional `requires` right list on a `grant` capability argument; two allocating
bytes conversion instructions `bytes_from_text` and `text_from_bytes`; the bytes equality
instruction `bytes_eq`; the function reference instruction `fn_ref`; the indirect call
instruction `call_indirect`; and the allocating one-byte constructor `byte_text`. The closed instruction kind set grows from 47 to 53 kinds. The
model has 22 type kinds, 53 instruction kinds, 11 switch pattern kinds, 5 terminator kinds,
7 region kinds, 8 declaration kinds and 3 export kinds. The grammar artifact THEMIS-GRAMMAR-001
(version 0.0.39, grammar v1.2) adds the keyword `requires` and the grant parameter
requirement annotation that this version records in TIR arguments. v0.0.9 does **not**
include a parser, a compiler or a type checker, and does not include fresh type variables,
inference constraints or diagnostics: those belong to the compiler and the diagnostic
record, never to TIR.

Scope of v0.0.10. This version is the additive MINOR extension of v0.0.9 for the
module-import prototype (stages 2b/2c/3a; see `docs/module-imports.md`). It keeps every
v0.0.9 rule and adds: the optional module `imports` contract table (one entry per direct
import with `module_id`, provider `interface_hash`, `abi_profile_version` and sorted
contract `exports` of kind `fn`, `const`, `capability`, `record` or `enum`); optional
external `module_id` on named `enum`, `record` and `capability` types; and the
`dispatch_external` instruction. The closed instruction kind set grows from 53 to 54
kinds. The model has 22 type kinds, 54 instruction kinds, 11 switch pattern kinds,
5 terminator kinds, 7 region kinds, 8 declaration kinds, 3 export kinds and 5
import-contract export kinds. Compatibility and emission policy: the producer and the
validators accept the additive window `"0.0.7"`, `"0.0.8"`, `"0.0.9"` and `"0.0.10"`;
`module.imports`, external `module_id` and `dispatch_external` require `"0.0.10"` and are
rejected in `"0.0.7"`-`"0.0.9"` documents (TIR-21). V1 documents without imports keep
emitting the `"0.0.9"` tuple with unchanged bytes and hashes; only import-using per-module
TIR emits the `"0.0.10"` tuple. This version does **not** include a parser, a compiler or
a type checker, and does not include fresh type variables, inference constraints or
diagnostics: those belong to the compiler and the diagnostic record, never to TIR.

Normative keywords MUST, MUST NOT, SHOULD, SHOULD NOT and MAY have the meanings defined
in [THEMIS-LANG-LDS-001 §0.1](../language/themis-language-design-spec.md). The schema
is ASCII-only and written in English.

## 1. Model

The model is the closed-world data model of schema v0.0.10. The JSON Schema in
[`themis-tir-schema.schema.json`](themis-tir-schema.schema.json) and the structural
validation in [`scripts/tir_ref.py`](../../scripts/tir_ref.py) enforce the same
constraints: every object rejects unknown fields.

### 1.1 Document envelope

| Field | Type | Rule |
|---|---|---|
| `tir_schema_version` | string | MUST be `"0.0.10"` for a 0.0.10 document. The producer and the reference validators accept the additive compatibility window `"0.0.7"`, `"0.0.8"`, `"0.0.9"` and `"0.0.10"`; a document declaring `"0.0.7"`, `"0.0.8"` or `"0.0.9"` that carries `module.imports`, an external `module_id` type or `dispatch_external` is rejected (TIR-21); every other version, including `"0.0.6"`, `"0.0.5"`, `"0.0.4"`, `"0.0.3"`, `"0.0.2"` and `"0.0.1"`, is rejected (TIR-21). V1 documents without imports keep emitting the `"0.0.9"` tuple; only import-using per-module TIR emits `"0.0.10"`. |
| `canonical_form_version` | string | MUST be `"0.0.10"` for a 0.0.10 document (the same compatibility window as `tir_schema_version` applies, and it equals `tir_schema_version` in every published tuple); see §4 for its independent bump rule. |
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
| `export_table` | object | `{schema_version, exports}`; `schema_version` MUST be `"0.0.10"` for a 0.0.10 document (same compatibility window); `exports` is an array of entries defined below. The table MAY be empty. |
| `declarations` | array | Source-order declaration records (may be empty only in a module with no declarations; every function requires a `fn` declaration, so a module with functions has at least those). |
| `metadata` | object | Required metadata block (§1.2.3). |
| `functions` | array | Non-empty array of functions, defined in §1.4. |
| `termination` | string | Optional module boundary termination clause: closed set `abort`, `unwind`; absent means `abort` (the default, DR-LDS-O09). |
| `low_level` | boolean | Optional; `true` declares that the module contains a `low_level` block that crosses the checked-code boundary (THEMIS-LANG-LDS-001 §6.3). Every function of that block stays in `module.functions` with its own `low_level` marker (`true`); `module.low_level` `true` requires at least one function with `low_level` `true`. |
| `runtime_checks` | array | Optional array of runtime-check records (§1.2.4). |
| `conversion_relations` | array | Optional array of declared error-conversion relations (§1.2.5); unique identifiers. |
| `imports` | array | Optional (schema 0.0.10) sorted provider contract table (§1.12); absent in V1 documents and rejected in 0.0.7-0.0.9 documents (TIR-21). |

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
| `record` | `generic_params`, `fields`; optional `lifetime_params` | `fields` is a non-empty ordered array of `{name, type}` with unique field names. Record declarations define structural record types. `lifetime_params` is an optional array of unique identifiers (named lifetime/region parameters in declared order); every borrow region in a field type MUST be `static` or one of them (DR-LDS-O05). |
| `enum` | `generic_params`, `variants`; optional `lifetime_params` | `variants` is a non-empty array of `{name, payload}`; `payload` is an array of type objects (possibly empty). `lifetime_params` follows the record rule. |
| `trait` | `generic_params`, `methods`; optional `lifetime_params` | `methods` is an array of `{name, signature, effects}` plus optional `lifetime_params`; each `signature` is `{params, result}` where `params` is an array of `{name, type}` objects: `name` is required, matches the identifier regex and is unique within the method (TIR-N21, TIR-N24); `effects` is the declared effect set over the closed effect keyword set. Every borrow region in a method signature MUST be `static` or declared in the trait `lifetime_params` or the method `lifetime_params`. |
| `impl` | `generic_params`, `trait_name`, `for_type`, `methods`; optional `lifetime_params` | `trait_name` resolves to a `trait` declaration name; `for_type` is a type object; `methods` is an array of function ids (`f<n>`) resolving to `functions`; the referenced method functions share the impl generic parameter scope and the impl lifetime parameter scope (§1.4.1). |
| `capability` | optional `class` | `{}` plus the common fields and an optional `class` from the closed capability class set `filesystem`, `network`, `process_control`, `ffi`, `device`; an omitted class is the default attenuable generic class. |
| `grant` | `capability`, `boundary`; optional `audit` | `capability` resolves to a `capability` declaration name; `boundary` is an identifier; `audit` is an optional boolean that MUST be `true` when the capability class is one of the non-attenuable classes `process_control`, `ffi` and `device` (DR-LDS-O13). |
| `const` | `type`, `value`, `budget` | `type` is a type object; `value` is a constant literal validated by §1.6.1; `budget` is an integer in `[0, 2^64 - 1]` (the declared per-const step budget). |
| `fn` | `function_id` | `function_id` (`f<n>`) resolves to a function in `functions`; the declaration `symbol_id` MUST equal the function `symbol_id` and `name` MUST equal `display_name`. Every function has exactly one `fn` declaration. |

#### 1.2.3 Metadata

`metadata` is a required closed object `{compile_time_budgets, monomorphization_caps,
specializations}` with one optional field `recursion_budget`:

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
- `recursion_budget` is optional and has the shape `{limit, source}` of the budget records
  above: `limit` is an integer in `[0, 2^64 - 1]` and `source` is from the closed set
  `default` or `build_profile`. It records the runtime recursion depth budget in force for
  the module ([THEMIS-LANG-LDS-001 §4.6](../language/themis-language-design-spec.md));
  when it is absent the declared default applies. Exhaustion of the budget is a
  `resource_exhaustion` panic of DR-LDS-O09 reported through a `runtime_checks` record
  with `check_kind` `resource_quota` and `failure_behavior` `panic_record`, and the
  `runtime_check_id` of that check MUST resolve in `runtime_checks`.
- `specializations` is an array of `{identity, symbol_id, type_args}` sorted in strict
  ascending order of `identity`. `identity` MUST equal the canonical text
  `<symbol_id>[<arg1>,<arg2>,...]` of §1.10; `symbol_id` MUST resolve to a declaration or
  function symbol; `type_args` is a non-empty array of type objects and binds the target
  function generic parameters in declared order.

#### 1.2.4 Runtime-check records

Each entry of `runtime_checks` is the closed object `{check_id, check_kind, condition,
program_point, inputs, failure_behavior, mandatory, policy_selected, removable_under,
evidence_ref}` of the diagnostics registry schema 1.2 §5 record, minus the embedded failure
diagnostic and the `schema_version`/`record_kind` envelope fields (a TIR document never
carries a diagnostic). `check_id` matches
`^rc\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+\.[0-9]+$` and is unique in the module; `check_kind` is one
of `bounds`, `range`, `divide_by_zero`, `overflow`, `atomic_alignment`, `region_escape`,
`generation_reachability`, `capability_rights`, `external_condition`, `resource_quota`;
`condition` is a non-empty string; `program_point` is `{function, block, instruction?}` with
`function` resolving to a function of the module; `inputs` is an array of `{value, role}`
with `role` in `operand`, `index`, `extent`, `divisor`, `base`, `capacity`, `generation`,
`handle`; `failure_behavior` is one of `trap`, `panic_record`, `return_error`, `abort`;
`mandatory` and `policy_selected` are booleans and exactly one is true; `removable_under` is
null or a non-empty string; `evidence_ref` is `{artifact, section}` with non-empty strings.
A function `runtime_check_ids` entry or an instruction `runtime_check_id` MUST resolve in this
table and name a check whose `program_point.function` equals the function id.

#### 1.2.5 Conversion relations

Each entry of `conversion_relations` is `{id, from, to}`: `id` is an identifier unique in the
module, `from` and `to` are type objects. `propagate`, `convert` and a `failure_path`
`conversion_relation_id` MUST resolve to one entry of this table (DR-LDS-O08).

### 1.3 Types

Types are closed objects with `kind` from the 22-kind closed set:

| `kind` | JSON form | Rule |
|---|---|---|
| `i64` | `{"kind":"i64"}` | The `Int` scalar type. |
| `bool` | `{"kind":"bool"}` | The `Bool` scalar type. |
| `unit` | `{"kind":"unit"}` | The `Unit` type. |
| `f64` | `{"kind":"f64"}` | The `Float` scalar type. A Float literal value is a canonical decimal string (never a JSON number), see §1.6.1. |
| `text` | `{"kind":"text"}` | The `Text` scalar type. |
| `bytes` | `{"kind":"bytes"}` | The `Bytes` scalar type. A Bytes literal value is a lowercase hex string with an even number of digits. |
| `allocator` | `{"kind":"allocator"}` | The explicit allocator value type. |
| `region` | `{"kind":"region"}` | Region handle type (grammar keyword `Region`); a region or arena block handle has this type and a `region`-modifier argument carries it. |
| `arena` | `{"kind":"arena"}` | Arena handle type of an `arena` block. |
| `capability` | `{"kind":"capability","name":"<Name>","module_id":"<ModuleID>"?}` | Capability type `capability NAME`; without `module_id`, `name` MUST resolve a `capability` declaration in the module; with `module_id` (schema 0.0.10), the type is an external named capability and `name` MUST be a `capability` export contract of that imported module (§1.12). A capability value is linear by construction and has no `linear` wrapper (DR-LDS-O13). |
| `result` | `{"kind":"result","ok":<ty>,"error":<ty>}` | Builtin `Result <T, E>` nominal type. |
| `option` | `{"kind":"option","element":<ty>}` | Builtin `Option <T>` nominal type. |
| `record` | `{"kind":"record","fields":[{"name":<ident>,"type":<ty>}],"name":"<Name>","args":[<ty>]?,"module_id":"<ModuleID>"?}` | Structural record type: `fields` is non-empty with unique names; record types are structural and a record pattern name does not impose a nominal constraint. Optional `name` and `args` preserve a record alias (§1.3.1). With `module_id` (schema 0.0.10) the alias refers to an imported record; `module_id` MUST name a module in `module.imports` whose contract exports `name` with kind `record` (§1.12); `fields` remains the structural form. |
| `enum` | `{"kind":"enum","name":"<Name>","args":[<ty>],"module_id":"<ModuleID>"?}` | Nominal enum type application; `args` is empty for a non-generic enum and binds the enum generic parameters in declared order otherwise. With `module_id` (schema 0.0.10) the type is an external named enum and `module_id` MUST name a module in `module.imports` whose contract exports `name` with kind `enum` (§1.12). |
| `tuple` | `{"kind":"tuple","elements":[<ty>]}` | Non-empty ordered element list. |
| `array` | `{"kind":"array","element":<ty>,"size":u64}` | Fixed-size array; `size` is an integer in `[1, 2^64 - 1]`. |
| `slice` | `{"kind":"slice","element":<ty>}` | Slice of an element type. |
| `linear` | `{"kind":"linear","element":<ty>}` | Linear resource wrapper type. |
| `atomic` | `{"kind":"atomic","element":<ty>}` | Atomic cell of an element type (two-tier atomics, §1.6). |
| `borrow` | `{"kind":"borrow","region":<ident>,"mutable":bool,"target":<ty>}` | Named-region borrow of `target`; `region` is the named form of DR-LDS-O05 and MUST be `static`, a declared lifetime/region parameter of the enclosing function or impl (or of the enclosing record, enum, trait or trait method declaration), or, inside a function body, the name of a `region_alloc` or `arena` region of the same function (the region block handle visible inside the block, DR-LDS-O06; the rule also applies to the `borrow` instruction `region`). |
| `fn` | `{"kind":"fn","params":[<ty>],"result":<ty>}` | Function type value. |
| `param` | `{"kind":"param","name":"<Name>"}` | Generic parameter reference; the name MUST be declared in the enclosing `generic_params` or, for a function referenced by an `impl` declaration, in that `impl` declaration `generic_params` (§1.4.1). |

Type equality is structural: two types are equal when their structural form is equal
(lists ordered, object keys by name). For a record type the structural authority is
`fields`; the optional alias `name` and `args` are printing annotations and do not
participate in type equality.

#### 1.3.1 Record type alias

A `record` type object MAY carry two optional fields `name` (identifier) and `args`
(array of type objects):

- `name` and `args` MUST be present together or absent together. One present without the
  other is rejected (TIR-N15).
- When present, `name` MUST resolve to a declared `record` declaration; `len(args)` MUST
  equal the number of `generic_params` of that declaration; and `fields` MUST equal the
  declaration `fields` after substituting the declaration `generic_params` with `args`
  in order (TIR-N15). `fields` remains the authority of structural equality; `name` and
  `args` exist only so the canonical printer can reproduce the alias and so
  specialization identities keep the alias form of §1.10.
- Canonical/pretty printing rule: when the alias is present the printer emits
  `name<args>` (or `name` when `args` is empty); when the alias is absent it emits the
  structural form `record { ... }` in field order.

### 1.4 Functions

| Field | Type | Rule |
|---|---|---|
| `id` | string | Function identifier matching `^f[0-9]+$`, unique in the module. |
| `symbol_id` | string | Stable symbol identifier, non-empty, unique in the module. |
| `display_name` | string | Display name, non-empty. |
| `visibility` | string | Closed set: `public`, `private`. |
| `signature` | object | `{params, result}`; `params` is an array of type objects and `result` is a type object. |
| `arguments` | array | Entry typed SSA values `{id, name, type, modifier?, requires?}`; `id` matches `^v[0-9]+$`; `name` is the source parameter name, matching `^[A-Za-z_][A-Za-z0-9_]*$`, unique within `arguments`; optional `modifier` is a closed set value `move`, `allocator`, `grant`, `region` or `cancel` (absent for a plain parameter; any other value is rejected, TIR-21); optional `requires` (schema 0.0.9) is a non-empty, duplicate-free array of rights from the closed set `read`, `write`, `call`, `attenuate` in canonical order, allowed only when `modifier` is `grant` and `type` is a `capability` type; count and types MUST equal `signature.params` in order. |
| `entry_block` | string | Block id of the entry block; MUST resolve within the function and that block MUST declare `params: []`. |
| `regions` | array | Non-empty array of regions (§1.5). |
| `coverage` | object | Per-function coverage marker triple plus optional obligation marker (§1.8); MUST be present on every function and carries `effects`, `capabilities` and `regions`. |
| `effects` | array | Declared effect set: unique strings over the closed effect keyword set `memory_mutate`, `filesystem`, `network`, `process_control`, `clock`, `random`, `logging`, `device`, `environment`, `task_control` and `cancel`; empty for `effects none`. TIR never accepts a legacy effect name: the grammar v1.1 parser rejects `io`, `state` and `heap` with `SYN-UNKNOWN-EFFECT` and the TIR closed set rejects them independently. |
| `generic_params` | array | Generic parameters `{name, bound?}`; `bound` is an identifier when present; names unique. The generic parameter scope of an `impl` method function is defined in §1.4.1. |
| `lifetime_params` | array | Optional array of unique identifiers: the named lifetime/region parameters in declared order (DR-LDS-O05). Every borrow region in the function signature and bodies MUST be `static`, a function lifetime parameter, an impl lifetime parameter of the referencing impl, or the name of a `region_alloc` or `arena` region of the function (DR-LDS-O06). |
| `runtime_check_ids` | array | Optional array of unique runtime-check ids matching `^rc\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+\.[0-9]+$`; each MUST resolve to a module `runtime_checks` record whose `program_point.function` equals the function id, and every instruction `runtime_check_id` used in the function MUST be listed here. |
| `low_level` | boolean | Optional; `true` marks a function lowered from a `low_level` block. A `low_level` function stays in `module.functions` (it is never dropped), MUST be matched by a `fn` declaration, requires `module.low_level` `true`, and requires `coverage.effects`, `coverage.capabilities` and `coverage.regions` all `incomplete`. |

Function ids, value ids, block ids and region ids are assigned deterministically by the
compiler in source order; the schema fixes only their canonical form (§1.9). Fresh type
variables, inference constraints and diagnostics are compiler-internal and MUST NOT
appear in TIR.

#### 1.4.1 Generic parameter scope and impl method printing

The generic parameter scope of a function is:

- **Not an impl method.** A function not referenced by any `impl` declaration `methods`
  list has the scope of its own `generic_params` only, exactly as in v0.0.3.
- **Impl method.** A function referenced by an `impl` declaration `methods` list has the
  scope `impl.generic_params ++ function.generic_params`: a `param` type in its
  signature, arguments, block parameters, instruction types or terminators MAY reference
  an impl generic parameter or one of the function's own generic parameters. The
  function's own generic parameter names MUST NOT duplicate any generic parameter name of
  the referencing `impl` declaration; a duplicate is rejected (TIR-21, duplicate generic
  parameter, TIR-N22). A function may be referenced by more than one `impl` declaration
  only when the parameter names stay distinct.

Canonical printer rule: the `impl` header prints its `generic_params` as
`[<impl params>]`; a method function prints `[<own params>]` only when its own
`generic_params` is non-empty. An impl method function therefore carries
`generic_params: []` and takes the impl parameters from the impl header, so the round
trip does not emit a duplicated `[t]` on the method and re-lowering does not fail with a
duplicate generic parameter (TIR-33). A method function with its own generic parameter
`u` distinct from the impl parameter `t` prints `[u]` on the method and is valid
(TIR-35).

### 1.5 Regions and blocks

A region groups blocks and carries a coverage marker pair. Regions are explicit; region
membership does not restrict CFG edges. Nested regions are an additive extension point
under D-10. A `region_alloc` or `arena` region declares the region or arena block handle
(`name`) that is visible inside its block; that name is a permitted borrow region of the
same function (DR-LDS-O06, §1.3).

| Field | Type | Rule |
|---|---|---|
| `id` | string | Region identifier matching `^r[0-9]+$`, unique in the function. |
| `kind` | string | Closed set: `function_body`, `loop_body`, `branch`, `scope`, `region_alloc`, `arena`, `task`. |
| `name` | string | Identifier; MUST be present exactly when `kind` is `region_alloc`, `arena` or `task`, and absent otherwise. For `region_alloc` and `arena` it is the region name of `region NAME alloc ALLOC do` or `arena NAME alloc ALLOC do`; for `task` it is the task name of `task NAME do`. Task region names are unique in the function. |
| `allocator` | string | Identifier; MUST be present exactly when `kind` is `region_alloc` or `arena`, and absent otherwise. |
| `policy` | string | Closed set `fail_fast`, `collect_all`; MUST be present exactly when `kind` is `scope`, and absent otherwise (DR-LDS-O10). |
| `timeout` | object | `{value, unit}`: `value` is an integer in `[1, 2^64 - 1]`, `unit` is from the closed set `milliseconds`, `seconds`; MUST be present exactly when `kind` is `scope`, and absent otherwise. It is the declared timeout literal. |
| `cancel_token` | string | Identifier; MUST be present exactly when `kind` is `scope`, and absent otherwise; unique among the scope regions of the function. |
| `parent_scope` | string | Identifier; MUST be present exactly when `kind` is `task`, and absent otherwise; it MUST equal the `scope_name` of a scope region of the same function. |
| `blocks` | array | Non-empty array of blocks; block ids match `^b[0-9]+$` and are unique across all regions of one function. |
| `coverage` | object | Coverage marker pair plus optional obligation marker (§1.8); MUST be present on every region. |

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
block MUST declare `params: []` (`params` absent or empty). Block parameter types and
edge argument types resolve generic parameters against the function's generic parameter
scope (§1.4.1).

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

#### 1.6.2 Instructions (54 kinds)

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
| `borrow` | `id`, `region`, `mutable`, `value`, `type` | `type` is a borrow type whose `region` and `mutable` equal the fields and whose `target` equals the borrowed value's type. `region` MUST be `static`, a declared lifetime/region parameter, or the name of a `region_alloc` or `arena` region of the function (the region block handle of DR-LDS-O06). |
| `atomic` | `id`, `value`, `type` | `type` is an atomic type whose `element` equals the wrapped value's type. |
| `move` | `id`, `value`, `type` | `type` equals the moved value's type. |
| `load_atomic` | `id`, `tier`, `place`, `type` | `tier` in `seq`, `relaxed`; `place` is a value id of atomic type `atomic<T>`; `type` equals `T`. |
| `store_atomic` | `id`, `tier`, `place`, `value`, `type` | `tier` in `seq`, `relaxed`; `place` is a value id of atomic type `atomic<T>`; `value` has type `T`; `type` is `unit`. |
| `cas` | `id`, `tier`, `place`, `expected`, `desired`, `type` | `tier` in `seq`, `relaxed`; `place` is a value id of atomic type `atomic<T>`; `expected` and `desired` have type `T`; `type` is `bool`. |
| `dispatch` | `id`, `callee`, `arguments`, `type` | `callee` is an identifier that MUST equal an `export_name` of an export entry with `kind: "fn"`; `arguments` count and types equal that export `signature.params`; `type` equals its `signature.result`. Dispatch indirection is recorded as its own instruction. |
| `dispatch_external` | `id`, `module_id`, `export_name`, `export_version`, `arguments`, `type` | External call edge of schema 0.0.10 (§1.12): `module_id` MUST name a `module.imports` entry, `export_name` MUST name a `fn` export contract of that entry, `export_version` MUST equal its contract version, `arguments` count and types equal the contract signature `params`, and `type` equals its `result`. The instruction has no local target and is rejected in 0.0.7-0.0.9 documents (TIR-21). |
| `region_alloc` | `id`, `region`, `allocator`, `type` | `region` and `allocator` MUST match a region of kind `region_alloc` with the same `name` and `allocator` in the function; `type` is `unit`. Represents `region REGION alloc ALLOC do`. |
| `variant_payload` | `id`, `scrutinee`, `variant`, `index`, `type`, `name?` | `scrutinee` is a value of an enum type; `variant` names one of its variants; `index` is an integer within the variant payload arity; `type` equals the bound payload type at `index`. Optional `name` (identifier) is the source binder name of that payload position (`stop(n)` carries `n`; `stop(_)` has no `name`); when `name` is present the arm block may reference the id of this instruction. Reading a payload after a `match` variant arm uses this instruction with the scrutinee value. |
| `scrutinee_field` | `id`, `scrutinee`, `path`, `type` | `scrutinee` is a value of a record type; `path` is a non-empty array of field identifiers; each step MUST select an existing field of the current record type and each non-final step MUST yield a record type (TIR-N19); `type` equals the type of the field selected by the final path step. The arm block uses it for binders of a record pattern. |
| `payload` | `id`, `scrutinee`, `case`, `type`, `name?` | `scrutinee` is a value of `result` or `option` type; `case` is from the closed set `ok`, `err`, `some`. `ok` and `err` require a `result` scrutinee and `type` equal to its `ok` or `error` type; `some` requires an `option` scrutinee and `type` equal to its `element` type. Optional `name` (identifier) is the source binder name of the payload position and matches the `binding` of the switch arm (`ok(binding)`, `err(binding)`, `some(binding)`); when the arm carries `binding`, a `payload` instruction of the function with that `name` and the matching `case` MUST exist. Reading a payload of a Result/Option match arm uses this instruction with the scrutinee value. |
| `unsupported_construct` | `id`, `construct`, `source_text`, `type` | `construct` is from the closed set of exactly two values: `load` and `unload`; `source_text` is canonical text and MUST match `^load "[^"\n]+"$` for `load` and `^unload [A-Za-z_][A-Za-z0-9_]*$` for `unload`; `type` is `unit`. Any other construct value is rejected. |
| `alloc` | `id`, `allocator`, `region`, `type` | `allocator` is an identifier; `region` is the name of a `region_alloc` or `arena` region of the function; `type` is the allocated value type. Represents `alloc ALLOC do` with the mandatory explicit allocator argument (DR-LDS-O06). |
| `task_spawn` | `id`, `task`, `type` | `task` names a `task` region of the function; `type` is `unit`. |
| `task_join` | `id`, `task`, `type` | `task` names a `task` region of the function; `type` is `unit`. |
| `scope_join` | `id`, `scope`, `type` | `scope` equals the `scope_name` of a `scope` region of the function; `type` is `unit`. Represents the declared `join` marker at scope exit (DR-LDS-O10). |
| `cancel` | `id`, `token`, `type`, `path_id?` | `token` equals a scope `cancel_token` or the name of a `cancel`-modifier argument; `type` is `unit`; optional `path_id` is the D-16 cancellation-checkpoint path id and is unique in the function. Represents `checkpoint TOKEN`. |
| `propagate` | `id`, `operand`, `conversion_relation_id`, `path_id`, `type` | `operand` is a value of `result` or `option` type; `type` is the `ok` or `element` type. `conversion_relation_id` MUST resolve a module `conversion_relations` entry and `path_id` MUST match `^p\.[A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)+$` and is unique in the function across arm records and `cancel`/`panic`/`propagate`/`convert` path ids. For a `result` operand of type `Result<T, E>`, the enclosing function return type MUST be a `result` type `Result<T', E'>` with `T'` equal to `T`, and the relation `from` MUST equal `E` and its `to` MUST equal `E'`; `E'` therefore either equals `E` (an identity relation is still named) or is produced by the declared conversion relation `E -> E'` (DR-LDS-O07, DR-LDS-O08). For an `option` operand of type `Option<T>`, the enclosing return type MUST be `Option<T>` and the relation MUST have `from` and `to` equal to `T`. The `path_id` is the D-16 `result_failure_return` path id of the propagation failure branch. |
| `convert` | `id`, `operand`, `conversion_relation_id`, `path_id`, `type` | `conversion_relation_id` MUST resolve a module `conversion_relations` entry whose `from` type equals the operand type; `type` equals the relation `to` type. `path_id` MUST match the D-16 path-id syntax and is unique in the function across arm records and `cancel`/`panic`/`propagate`/`convert` path ids; it is the path id of the conversion failure branch (DR-LDS-O08). |
| `ok` | `id`, `value`, `type` | `type` is a `result` type and `value` has the `ok` type. |
| `err` | `id`, `value`, `type` | `type` is a `result` type and `value` has the `error` type. |
| `some` | `id`, `value`, `type` | `type` is an `option` type and `value` has the `element` type. |
| `none` | `id`, `type` | `type` is an `option` type. |
| `capability_grant` | `id`, `capability`, `boundary`, `type` | `capability` resolves a `capability` declaration; `boundary` is an identifier; `type` is the matching `capability` type. Represents the root grant at a declared boundary (DR-LDS-O13). |
| `capability_derive` | `id`, `parent`, `capability`, `rights`, `type` | `parent` is a value of the same capability type; `rights` is a non-empty array of unique values from the closed set `read`, `write`, `call`, `attenuate`; `capability` resolves a capability declaration and `type` is that capability type. Represents `attenuate NAME { rights }`; the derivation record names its parent (DR-LDS-O13). |
| `capability_revoke` | `id`, `value`, `type` | `value` has a capability type; `type` is `unit`. It is the lexical revocation marker emitted at region or scope exit; there is no source `revoke` operator (DR-LDS-O13). |
| `panic` | `id`, `class`, `operand`, `termination`, `runtime_check_id`, `type`, `path_id?` | `class` is from the closed set `invariant_violation`, `resource_exhaustion`, `explicit_abort`; `operand` resolves a value; `termination` is `abort` or `unwind` and MUST equal the module termination clause (`abort` when absent); `runtime_check_id` MUST resolve a module `runtime_checks` record attributed to this function and listed in the function `runtime_check_ids`; `type` is `unit`; optional `path_id` is the D-16 abnormal-termination path id and is unique in the function (DR-LDS-O09). |
| `text_len` | `id`, `text`, `type` | `text` resolves to a `text` value; `type` is `i64`; the result is the byte length of `text` ([THEMIS-LANG-LDS-001 §4.5](../language/themis-language-design-spec.md)). |
| `text_byte_at` | `id`, `text`, `index`, `type` | `text` resolves to a `text` value and `index` resolves to an `i64` value; `type` is an `option` type whose `element` is `i64`; the result is `some(b)` with byte value `b` in `[0, 255]` for `0 <= index < text_len(text)` and `none` otherwise (§1.6.4). |
| `text_slice` | `id`, `text`, `start`, `end`, `allocator`, `region`, `type` | `text` resolves to a `text` value; `start` and `end` resolve to `i64` values; `allocator` is the source identifier of the allocator value; `region` names a `region_alloc` or `arena` region of the function (the `alloc` rule); `type` is an `option` type whose `element` is `text`; the result is `some(s)` with the bytes `[start, end)` for `0 <= start <= end <= text_len(text)` and `none` otherwise (§1.6.4). |
| `text_concat` | `id`, `left`, `right`, `allocator`, `region`, `type` | `left` and `right` resolve to `text` values; `allocator` and `region` follow the `text_slice` rule; `type` is `text`; the result is a fresh value with the bytes of `left` followed by the bytes of `right`. |
| `bytes_len` | `id`, `bytes`, `type` | `bytes` resolves to a `bytes` value; `type` is `i64`; the result is the byte length of `bytes`. |
| `bytes_get` | `id`, `bytes`, `index`, `type` | `bytes` resolves to a `bytes` value and `index` resolves to an `i64` value; `type` is an `option` type whose `element` is `i64`; the result is `some(b)` with byte value `b` in `[0, 255]` for `0 <= index < bytes_len(bytes)` and `none` otherwise (§1.6.4). |
| `bytes_slice` | `id`, `bytes`, `start`, `end`, `allocator`, `region`, `type` | `bytes` resolves to a `bytes` value; `start` and `end` resolve to `i64` values; `allocator` and `region` follow the `text_slice` rule; `type` is an `option` type whose `element` is `bytes`; the result is `some(s)` with the bytes `[start, end)` for `0 <= start <= end <= bytes_len(bytes)` and `none` otherwise (§1.6.4). |
| `bytes_concat` | `id`, `left`, `right`, `allocator`, `region`, `type` | `left` and `right` resolve to `bytes` values; `allocator` and `region` follow the `text_slice` rule; `type` is `bytes`; the result is a fresh value with the bytes of `left` followed by the bytes of `right`. |
| `int_bitwise` | `id`, `op`, `operands`, `type` | `op` is from the closed set `xor`, `and`, `or`, `not`, `shl`, `shr`; `operands` is an array of value ids: exactly two `i64` values for `xor`, `and`, `or`, `shl` and `shr`, exactly one `i64` value for `not`; `type` is `i64`; wrapping two's-complement rules in §1.6.4. |
| `bytes_from_text` | `id`, `text`, `allocator`, `region`, `type` | `text` resolves to a `text` value; `allocator` and `region` follow the `text_slice` rule; `type` is `bytes`; the result is a fresh `Bytes` of the bytes of `text` copied unchanged (§1.6.5). |
| `text_from_bytes` | `id`, `bytes`, `allocator`, `region`, `type` | `bytes` resolves to a `bytes` value; `allocator` and `region` follow the `text_slice` rule; `type` is `text`; the result is a fresh `Text` of the bytes of `bytes` copied unchanged with no UTF-8 validation (§1.6.5). |
| `bytes_eq` | `id`, `op`, `operands`, `type` | `operands` is an array of exactly two `bytes` values; `op` is `eq` or `ne`; `type` is `bool`; the result is byte-wise equality (`eq`) or its negation (`ne`) of the two byte sequences (§1.6.5). |
| `fn_ref` | `id`, `symbol`, `type` | `symbol` is the function id `f<n>` of a non-generic module function; `type` is an `fn` type that equals the referenced function's `signature` (params and result) and the referenced function MUST NOT be generic (§1.6.6). |
| `call_indirect` | `id`, `callee`, `arguments`, `type` | `callee` resolves to a value of `fn` type; `arguments` count and types equal the callee `fn` type `params` in order; `type` equals the callee `fn` type `result`; no effects are carried (§1.6.6). |
| `byte_text` | `id`, `n`, `allocator`, `region`, `type` | `n` resolves to an `i64` value; `allocator` and `region` follow the `text_slice` rule; `type` is an `option` type whose `element` is `text`; the result is `some(t)` with `t` a fresh one-byte `text` whose single byte is `n` for `0 <= n <= 255` and `none` otherwise (§1.6.5). |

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

#### 1.6.4 Primitive instruction typing rules

The nine primitive instruction kinds of §1.6.2 implement the predeclared functions of
[THEMIS-LANG-LDS-001 §4.5](../language/themis-language-design-spec.md). Every primitive
instruction is total on its declared operand types, has no effect, reads no state and
returns a deterministic function of its operand values; failure is carried in the result
`option` type and no primitive instruction traps, panics or wraps an index.

- **Index reads.** `text_byte_at` and `bytes_get` return `some(b)` with `b` an `i64` in
  `[0, 255]` when `0 <= index < len(value)`, and `none` for every other `index` value,
  including negative values. The result option type is `{kind: "option", element:
  {kind: "i64"}}`.
- **Slices.** `text_slice` and `bytes_slice` return `some(s)` when
  `0 <= start <= end <= len(value)`; `s` is a fresh value whose bytes are the input bytes
  `[start, end)`, and an empty range `start == end` yields the empty value. Every other
  `(start, end)` pair, including a negative bound and `start > end`, yields `none`. The
  result option type is `{kind: "option", element: {kind: "text"}}` for `text_slice` and
  `{kind: "option", element: {kind: "bytes"}}` for `bytes_slice`.
- **Concatenation and allocation.** `text_concat` and `bytes_concat` yield a fresh value of
  their operand type. The four allocating primitive instructions carry `allocator` and
  `region` under the same rules as the `alloc` instruction: `allocator` is the source
  identifier of the allocator value in scope and `region` names a `region_alloc` or
  `arena` region of the function; there is no implicit allocator (DR-LDS-O06).
- **Int bitwise.** `int_bitwise` operates on the 64-bit two's-complement pattern of its
  `i64` operands and yields the 64-bit pattern interpreted as `i64`. `xor`, `and`, `or`
  and `not` are the bitwise exclusive-or, and, or and complement. `shl` is the left shift
  with zero fill where bits shifted out are discarded (wrapping); `shr` is the arithmetic
  (sign-propagating) right shift. The shift count of `shl` and `shr` is `operands[1]`
  reduced modulo 64, the low 6 bits of its two's-complement 64-bit pattern, so every `i64`
  shift count is defined and no shift traps or is undefined. Results wrap and no overflow
  check is performed ([THEMIS-LANG-LDS-001 §4.5](../language/themis-language-design-spec.md)).
- **Operand arity.** `not` is the only one-operand `int_bitwise` operation; a two-operand
  `not` and a one-operand `xor`, `and`, `or`, `shl` or `shr` are rejected by the
  closed-world structural validation.

### 1.6.5 Bytes conversion and equality instruction typing rules

The three conversion and equality instructions of schema 0.0.9 carry the V1.1 closure
primitives of [THEMIS-LANG-LDS-001 §4.5](../language/themis-language-design-spec.md)
(`bytes_from_text`, `text_from_bytes`, and `Bytes` equality lowered to `bytes_eq`). They
are total on their declared operand types and have no effect; the two allocating
conversions also allocate a fresh value.

- **`bytes_from_text`.** Copies the `text_len(text)` bytes of `text` unchanged into a
  fresh `bytes` value allocated through the explicit allocator in the named region. The
  result has `bytes_len` equal to `text_len(text)`; no encoding validation is performed.
- **`text_from_bytes`.** Copies the `bytes_len(bytes)` bytes of `bytes` unchanged into a
  fresh `text` value allocated through the explicit allocator in the named region. The
  conversion is total and byte-oriented: no UTF-8 validation, replacement or rejection is
  performed, mirroring the byte-indexed `text_slice` rule.
- **Allocation.** `bytes_from_text` and `text_from_bytes` carry `allocator` and `region`
  under the same rules as `text_concat`/`bytes_concat` and the `alloc` instruction:
  `allocator` is the source identifier of the allocator value in scope and `region` names a
  `region_alloc` or `arena` region of the function; there is no implicit allocator
  (DR-LDS-O06).
- **`byte_text`.** For `0 <= n <= 255` the result is `some(t)` where `t` is a fresh
  one-byte `text` whose single byte value is `n`; for every other `n` (including a
  negative value) the result is `none`. The one-byte text is allocated through the
  explicit allocator in the named region under the same rule as `text_slice`, so a
  pure-source program can construct any byte value (including byte values that never
  occur in valid UTF-8) and then convert it to `Bytes` with `bytes_from_text`.
- **`bytes_eq`.** Both operands resolve to `bytes` values; `op` is from the closed set
  `eq`, `ne`; `type` is `bool`; `eq` holds exactly when the two byte sequences have equal
  length and equal bytes at every offset and `ne` is its negation. The instruction is
  total, allocates nothing and has no effect.

### 1.6.6 Function values and indirect calls

`fn_ref` and `call_indirect` of schema 0.0.9 carry first-class function values of the
`fn` type kind of §1.2 (`{"kind":"fn","params":[...],"result":...}`).

- **`fn_ref`.** `symbol` is the function id `f<n>` of a non-generic function in
  `module.functions`. `type` MUST equal the referenced function's signature rendered as
  an `fn` type, with `params` equal to the signature parameter types in order and `result`
  equal to the signature result type. A `fn_ref` to an unknown function, to a generic
  function, or with a mismatched `fn` type is rejected (TIR-22).
- **`call_indirect`.** `callee` resolves to a value of `fn` type. `arguments` is an array
  of value ids whose count and types MUST equal the callee `fn` type `params` in order,
  and `type` MUST equal the callee `fn` type `result`. The callee value is produced by
  `fn_ref`, by a function parameter of `fn` type, or by a `let`/control-flow join over
  values of the same `fn` type. `call_indirect` carries no effects, no export name and no
  separate target signature field: the `fn` type on the callee value is the signature.
- **Function-value passing.** A function value is an ordinary typed SSA value: it may be
  passed as a function argument of `fn` type, stored in a `let`, returned and selected by
  control flow under the normal type-agreement rules.

### 1.7 Terminators (5 kinds)

| `kind` | Fields | Rule |
|---|---|---|
| `return` | `value` | `value` resolves and its type equals the function `signature.result`. |
| `br` | `target`, `args` | Edge rule of §1.5. |
| `cond_br` | `cond`, `then`, `else` | `cond` resolves to `bool`; `then` and `else` are edges `{target, args}` matching §1.5. |
| `switch` | `scrutinee`, `arms`, `default?` | Terminator for `match`; rules below. |
| `unreachable` | none | Marks unreachable termination of control flow. |

Terminator value and edge types resolve generic parameters against the function's
generic parameter scope (§1.4.1).

#### 1.7.1 `switch` for `match`

`switch` is `{kind: "switch", scrutinee, arms, default?}`. `scrutinee` resolves to a
value. `arms` is a non-empty array; each arm has `pattern_kind` from the closed set
`variant`, `int`, `text`, `bool`, `wildcard`, `ident`, `record`, `ok`, `err`, `some`, `none`, the pattern fields of its kind,
and a terminator edge `{target, args}`:

| `pattern_kind` | Extra fields | Rule |
|---|---|---|
| `variant` | `variant`, `payload_count` | Scrutinee type is `enum`; `variant` names a declared variant of the enum declaration; `payload_count` equals that variant payload arity. |
| `int` | `value` (i64 integer) | Scrutinee type is `i64`. |
| `text` | `value` (string) | Scrutinee type is `text`. |
| `bool` | `value` (boolean) | Scrutinee type is `bool`. |
| `wildcard` | none | Catch-all `_` pattern. |
| `ident` | `value` (identifier) | Catch-all binding pattern `name`. |
| `record` | `record_name` (identifier), `fields` (non-empty array) | Record pattern arm `{pattern_kind:"record", record_name, fields:[{name:<field ident>, pattern:<pattern>}], target, args}`; rules below. |
| `ok` | `binding?` (identifier) | Result success arm `ok(binding)`; scrutinee type MUST be `result`; the payload binder reads the `ok` type through a `payload` instruction with `case: "ok"` (TIR-22, §1.6.2). |
| `err` | `binding?` (identifier), `failure_path` (required) | Result failure arm `err(binding)`; scrutinee type MUST be `result`; the payload binder reads the `error` type through a `payload` instruction with `case: "err"`; the arm requires a `failure_path` record (rules below, TIR-22). |
| `some` | `binding?` (identifier) | Option success arm `some(binding)`; scrutinee type MUST be `option`; the payload binder reads the `element` type through a `payload` instruction with `case: "some"`. |
| `none` | `failure_path` (required) | Option failure arm `none`; scrutinee type MUST be `option`; the arm requires a `failure_path` record (rules below, TIR-22). |

A nested `pattern` is a closed recursive object with `kind` from the closed set
`wildcard`, `ident`, `int`, `text`, `bool`, `variant`, `record`, `ok`, `err`, `some`, `none`:

- `{kind:"wildcard"}`; `{kind:"ident", name}`; `{kind:"int", value}`;
  `{kind:"text", value}`; `{kind:"bool", value}`.
- `{kind:"variant", variant, payload_count, payload:[pattern]}`: the value type is an
  `enum`; `variant` names a declared variant; `payload_count` equals the variant payload
  arity and `len(payload)` equals it; each payload sub-pattern is checked against the
  substituted variant payload type.
- `{kind:"record", record_name, fields:[{name, pattern}]}`: the value type is a record;
  `record_name` resolves a declared `record` declaration; every `fields[].name` is a
  field of the value record type and each sub-pattern is checked against that field
  type.
- `{kind:"ok", payload:<pattern>}` and `{kind:"err", payload:<pattern>}`: the value type
  is a `result`; the sub-pattern is checked against the `ok` or `error` type.
  `{kind:"some", payload:<pattern>}`: the value type is an `option`; the sub-pattern is
  checked against the `element` type. `{kind:"none"}`: the value type is an `option`.

Closed rules for `record` patterns and nested sub-patterns:

- `record_name` MUST resolve to a declared `record` declaration; it does not impose a
  nominal constraint, because record types are structural.
- Every `fields[].name` MUST be a field of the scrutinee record type (record arm) or of
  the value record type (nested record pattern), and sub-pattern type checks follow the
  field types.
- Irrefutability: `wildcard`, `ident` and a `record` pattern whose every sub-pattern is
  irrefutable are irrefutable; `int`, `text`, `bool`, `variant`, `ok`, `err`, `some` and
  `none` are refutable, and a `record` pattern containing any refutable sub-pattern is
  refutable. An arm is irrefutable when its pattern is `wildcard`, `ident` or an
  irrefutable `record` pattern, and refutable otherwise.
- Result and Option arms (TIR-22, closed-world type agreement): an arm with
  `pattern_kind` `ok` or `err` requires a `result` scrutinee; an arm with `pattern_kind`
  `some` or `none` requires an `option` scrutinee; any other scrutinee type is rejected.
  `ok`/`err`/`some` arms carry an optional `binding` identifier (the source payload
  binder name of `ok(binding)`, `err(binding)`, `some(binding)`); when `binding` is
  present the function MUST contain a `payload` instruction whose `name` equals the
  binding and whose `case` equals the arm `pattern_kind` (`ok`, `err` or `some`). Two
  arms of the same `ok`/`err`/`some`/`none` kind are rejected. A `result` scrutinee is
  exhaustive when both `ok` and `err` arms are present; an `option` scrutinee is
  exhaustive when both `some` and `none` arms are present.
- An irrefutable record arm MAY be followed by other arms of the `switch` and admits no
  `default` (TIR-36). The arms after an irrefutable record arm are unreachable, but they
  MUST still be well-formed: every pattern is checked against the scrutinee and field
  types like any other arm, variant arms do not duplicate an earlier variant, literal
  arms do not duplicate an earlier literal value, and the catch-all limits below hold. A
  refutable record arm requires `default` or a catch-all arm, like any other refutable
  arm (TIR-N18).
- Arms have distinct patterns: variant arms name distinct variants, literal arms carry
  distinct values, at most one catch-all arm of kind `wildcard` or `ident` is allowed in
  a `switch`, and at most one irrefutable record arm is allowed. Two catch-all
  `wildcard`/`ident` arms in one `switch` are rejected (TIR-N20). A catch-all arm is
  `wildcard`, `ident` or an irrefutable record arm.
- A `match` on an enum uses variant arms. `default` MUST be present when the arms are
  not exhaustive and MUST be absent when they are exhaustive or a catch-all arm is
  present. The arms are exhaustive when every declared variant of the enum is covered,
  or a `bool` scrutinee covers both `true` and `false`, or the `switch` has a catch-all
  arm (`wildcard`, `ident` or an irrefutable record arm); an `i64` or `text` scrutinee is
  exhaustive only through a catch-all arm or `default`.
- `default` is an edge `{target, args}` matching §1.5. When a catch-all arm is present,
  `default` MUST be absent.
- `failure_path` is an optional per-arm failure-path record (WP-09, DR-ASR-D16):
  `{path_id, category, exit_kind, node?, conversion_relation_id?}`. `path_id` matches
  `^p\.[A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)+$` and is unique within the function across arms and
  `cancel`/`panic`/`propagate`/`convert` instruction path ids; `category` is from the closed six-member D-16 domain 9
  set `result_failure_return`, `cancellation_checkpoint`, `sibling_cancellation`,
  `timeout_failure`, `cleanup_failure`, `abnormal_termination`; `exit_kind` is from the closed
  set `return_error`, `cancel_return`, `cleanup_failure`, `panic_abort`, `panic_unwind`;
  `node` is the value id of the `propagate` or `convert` instruction on the branch;
  `conversion_relation_id` resolves a module `conversion_relations` entry and is REQUIRED when
  `exit_kind` is `return_error`. The independent verifier re-derives the path universe from
  canonical TIR and compares it with any emitted list.
- Failure-branch records (TIR-22, gap 2 of the Stage B suites): every `err` and `none`
  switch arm is a failure branch of a Result/Option value and MUST carry a `failure_path`
  record. Such a record MUST have `category` `result_failure_return`, `exit_kind`
  `return_error`, `node` present and naming a `propagate` or `convert` instruction of the
  same function, and `conversion_relation_id` present. One D-16 path id names one branch:
  the record `path_id` MUST equal the `path_id` of that node instruction and the record
  `conversion_relation_id` MUST equal the node `conversion_relation_id`. The arm-record
  and its node instruction therefore share one path id, and that pairing is the only
  permitted reuse of a path id; any other duplicate path id in the function is rejected.
  The same equality rules apply to a `failure_path` on any other arm kind whose `node`
  names a `propagate` or `convert` instruction. `ok` and `some` arms MAY carry a
  `failure_path` when the branch has a failure path of another D-16 category.
- Reconstructing `match`: variant arms print their variant pattern with the payload
  binder positions counted by `payload_count`; literal arms print their literal value;
  `wildcard` prints `_`; `ident` prints its name; `record` prints `record_name { f: p,
  ... }` recursively; `ok`, `err` and `some` arms print `ok(<binding>)`,
  `err(<binding>)` and `some(<binding>)` (with `_` when `binding` is absent); `none`
  prints `none`; all arms are printed in order, including arms after an irrefutable
  record arm; `default` is printed only for a non-exhaustive match with no catch-all
  arm. Payload values are read by `variant_payload` instructions on the
  scrutinee value with the arm variant and payload index; a payload binder name is
  carried by `variant_payload.name`. Result and Option arm payloads are read by
  `payload` instructions on the scrutinee value with the arm `case`; the payload binder
  name is carried by `payload.name` and equals the arm `binding`. Record field binders
  are read by `scrutinee_field` instructions on the scrutinee value with the field path
  of the pattern.

### 1.8 Analysis coverage markers

Every function carries `coverage`: the required triple `{effects, capabilities, regions}` plus
an optional `obligations` marker. Every region carries the required pair
`{effects, capabilities}` plus the optional `obligations` marker (a region coverage never
carries `regions`). `effects`, `capabilities` and `regions` are each from the closed set
`absent`, `present`, `incomplete`, with these meanings:

| Value | Meaning |
|---|---|
| `absent` | The analysis ran over the entity and found nothing to report (no effect, no capability, no region obligation). It is never the default for a missing marker. |
| `present` | The analysis ran over the entity and its result covers the entity completely. |
| `incomplete` | The analysis did not cover the entity, so the marker cannot be read as a negative result. |

`obligations` is from the closed set `proven`, `absent`, `partial` and distinguishes an
obligation proven statically, an obligation absent because the analysis ran and found none,
and a partial coverage result; it serves the WP-08 capability coverage exit and the D-17 claim
discipline (a `proven_static` claim requires a checked proof object and MUST NOT be inferred
from a coverage marker). A missing `effects`, `capabilities` or function `regions` marker is
rejected and is never defaulted to `absent` (TIR-20): `absent` states that the analysis ran
and found nothing, while `incomplete` states that the analysis did not cover the entity. The
vocabulary is fixed; new marker values are an additive extension point under D-10 that is not
used by any previous valid TIR.

Compiler emission rules (what the typed model can emit, the gap 3 closure of the Stage B
suites): the compiler emits the markers from the typed analysis result. A function that is
marked `low_level` `true` MUST carry `effects`, `capabilities` and `regions` all
`incomplete`, because the checked analysis does not cover the low-level block (THEMIS-LANG-LDS-001
§6.3). A function that contains an indirect `dispatch` instruction MUST carry `effects` and
`capabilities` `incomplete`, because the dynamic target's effect set and capability use are
not known statically; its `regions` marker stays independent. `present` is emitted when the
typed analysis covered the entity and produced a complete result; `absent` when it ran and
found nothing. A marker is never invented by the verifier: the independent verifier re-derives
every obligation from canonical TIR and never treats an `incomplete` marker as proven.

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
| `record` | `record{name:type,...}` in field order when no alias is present; `Name` when an alias has empty `args`, `Name<arg1,arg2>` when an alias has arguments (§1.3.1) |
| `enum` | `Name` when `args` is empty, `Name<arg1,arg2>` otherwise |
| `tuple` | `(type,...)` |
| `array` | `[element;size]` |
| `slice` | `[element]` |
| `linear` | `linear<element>` |
| `atomic` | `atomic<element>` |
| `borrow` | `&region target` or `&mut region target` when mutable |
| `region` | `Region` |
| `arena` | `Arena` |
| `capability` | `capability<name>` |
| `result` | `Result<ok,error>` |
| `option` | `Option<element>` |
| `fn` | `fn(param,...)->result` |
| `param` | the parameter name |

The `identity` field of `metadata.specializations` MUST equal this rendering, and the
array MUST be strictly ascending by identity (bytewise string order). Because a record
alias participates in this text rendering (`record#0[i64]` for an aliased generic
record), re-baselining a record alias preserves the specialization identity text.

### 1.11 Entity coverage matrix of v0.0.10

The entity labels `TIR-01` to `TIR-16` follow the TIR schema draft
([`docs/design/tir-schema-draft.md`](../../docs/design/tir-schema-draft.md)); the draft
is design input only.

| Entity | v0.0.10 status | Notes |
|---|---|---|
| TIR-01 module and symbol identity | Core | `module_id`, `module_name`, `symbol_id`, `display_name`, `visibility`, source-order declarations and export table. |
| TIR-02 types and generic instances | Core | 22 type kinds including `region`, `arena`, `capability`, `result` and `option`, generic parameters and bounds, lifetime/region parameter lists, structural records with optional record alias, nominal enums, specialization identities. |
| TIR-03 control-flow graph | Core | Blocks, block parameters, all five terminators, explicit regions, call, dispatch and return edges. |
| TIR-04 data-flow relationships | Core | Typed SSA ids, deterministic definition-once, block parameters for joins. |
| TIR-05 ownership and borrowing | Core | Named-region borrow type resolved against `lifetime_params`, `static`, or the `region_alloc`/`arena` region handle of the function (DR-LDS-O05, DR-LDS-O06), borrow instruction, `move`, `allocator`, `grant`, `region` and `cancel` argument modifiers, `linear` type. |
| TIR-06 lifetimes and regions | Core | Lexical regions with `region_alloc` and `arena` regions carrying `name` and `allocator`, the `alloc` instruction, explicit allocator and region handle types; the region handle is a permitted borrow region of the same function. |
| TIR-07 effects and capabilities | Core | Closed effect keyword set on `effects` (no legacy `io`, `state` or `heap`); capability declarations with classes, grant declarations with the audit marker, capability type, `capability_grant`, `capability_derive` and `capability_revoke`, export kind `capability`; per-function `coverage.capabilities` `incomplete` for `low_level` and `dispatch` functions. |
| TIR-08 contracts and invariants | Not represented | Out of the V1 closed subset; additive extension point under D-10. |
| TIR-09 error and termination paths | Core | `Result`/`Option` types and constructors, `ok`/`err`/`some`/`none` switch patterns with `payload` bindings, `propagate` and `convert` with `conversion_relation_id` and `path_id`, `panic` with closed classes and declared termination, `runtime_check_ids`, and per-branch `failure_path` path-id records (D-16 domain 9 universe); every `err`/`none` arm carries a `failure_path` record paired with its `propagate`/`convert` node. |
| TIR-10 concurrency and synchronization | Core | Structured `scope` region with `policy`, `timeout` and `cancel_token`, `task` regions with `parent_scope`, `task_spawn`, `task_join`, `scope_join`, `cancel` checkpoints with path ids, and the two-tier atomic instructions over `seq` and `relaxed`. |
| TIR-11 resource acquisition and release | Partial | Linear types, capability grants and lexical `capability_revoke` markers, `alloc`; acquisition/release path facts are additive under D-10. |
| TIR-12 source maps and provenance | Partial | `source_revision` and `unsupported_construct` canonical source text only. |
| TIR-13 build and dependency provenance | Partial | `source_revision`, `generation_id`, `export_table`, and the `metadata` budget and cap records with their `source`, including the optional `recursion_budget` record of the recursion depth budget. In 0.0.10 the optional `module.imports` table records provider module IDs, provider interface hashes and export contracts; `dispatch_external` records an external call edge (there is no runtime loader in the current prototype). |
| TIR-14 verification claims and evidence references | Partial | `runtime_checks` records and `runtime_check_ids`; obligation coverage markers; claim records stay in the assurance claim schema. |
| TIR-15 platform and ABI assumptions | Not represented | Additive extension point under D-10. |
| TIR-16 analysis coverage markers | Core | Required per-function marker triple `{effects, capabilities, regions}` and required per-region marker pair `{effects, capabilities}`, plus the optional `obligations` marker; `incomplete` for `low_level` and `dispatch` functions (§1.8). |

### 1.12 External-reference surface and per-module TIR limits (0.0.10)

`module.imports` (schema 0.0.10, optional) is an array of direct-import contract entries
sorted by `module_id` in strict ascending bytewise order with no duplicate `module_id`.
Each entry is exactly `{module_id, interface_hash, abi_profile_version, exports}`:

- `module_id` is a module ID (first character ASCII alphanumeric; remaining characters
  ASCII alphanumeric, `.`, `_` or `-`).
- `interface_hash` is exactly `{canonicalization_version: "jcs-rfc8785-1",
  hash_algorithm: "sha-256", digest}` with a 64-character lowercase hexadecimal digest;
  it is the provider `themis.module_interface.v1` digest.
- `abi_profile_version` is a non-empty string.
- `exports` is an array sorted by `(export_name, kind)` in strict ascending order without
  duplicates. Each entry has `kind` in the closed set `fn`, `const`, `capability`,
  `record`, `enum`; `export_name` an identifier; `export_version` an integer `>= 1`.
  - `fn`: required `signature` (`{params, result}` with type objects) and optional
    `effects` (closed effect keyword set).
  - `const`: required `type` (type object).
  - `capability`: optional `class` from the closed capability class set.
  - `record` and `enum`: no additional fields.

External named types (schema 0.0.10): a type object of kind `enum`, `record` or
`capability` MAY carry `module_id`. The record alias `name`/`args` both-or-neither rule of
§1.3.1 still applies to an external record. An external type requires
`tir_schema_version` `"0.0.10"` (TIR-21); its `module_id` MUST differ from the current
module, MUST name a `module.imports` entry, and its `name` MUST appear in that entry's
`exports` with the same `kind` (TIR-22). External `module_id` is not permitted on other
type kinds.

`dispatch_external` (schema 0.0.10) is the external call edge:
`{kind: "dispatch_external", id, module_id, export_name, export_version, arguments, type}`.
It requires `tir_schema_version` `"0.0.10"` (TIR-21); `module_id` MUST name a
`module.imports` entry, `export_name` MUST name a `fn` export contract in that entry,
`export_version` MUST equal the contract `export_version`, the `arguments` count and value
types MUST equal the contract signature `params` in order, and `type` MUST equal the
contract signature `result` (TIR-22). The instruction has no local target and does not
require the `dispatch` coverage-incomplete marker; it is an external call edge only.

Per-module TIR and separate-build limits. The current producer emits a 0.0.10 document
only for per-module TIR (`themis-build --workspace ... --emit-module-tir <dir>` and
`--separate`; see `docs/module-imports.md`). The per-module lowerer materializes imported
records, enums, constants and capabilities as local declarations under deterministic link
prefixes and rewrites direct cross-module calls to `dispatch_external`; it does not
currently emit external `module_id` type references, which are nevertheless part of the
validated 0.0.10 surface for other producers. The supported per-module export surface is
non-generic exported functions, records, enums, constants and capabilities (including
imported capability grants and cross-module record/enum values); generic exported
functions, traits/impls, conversion relations, cross-module function values and provider
signatures referencing third-module types are rejected with `MOD-ERR-UNSUPPORTED`. The
LLVM backend materializes imported enum/record declarations locally and rejects an
external enum layout with `LLVM-E-ABI`. Merged lowering remains the default, `--separate`
is opt-in, type checking for the per-module path reads only provider interface records,
and there is no runtime loader or full separate-compilation claim.


## 2. Canonical JSON review projection

Canonical JSON under [RFC 8785 (JCS)](https://www.rfc-editor.org/rfc/rfc8785) is the
**review projection** of canonical TIR (D-01). It is never hashed and never accepted as
canonical TIR. The review projection serializes the model of §1 directly:

- Object keys are sorted by UTF-16 code units of the key string; arrays keep their
  model order (which is fixed by the model, not by discovery order).
- Strings use JCS escaping: short escapes for control characters, `\u00xx` with
  lowercase hex for the remaining control characters, literal UTF-8 for all other
  characters, no lone surrogates.
- Numbers: v0.0.10 has JSON integers only (i64 values, array sizes, const budgets,
  export versions and similar). Integers serialize as plain decimal digits. Float
  values are canonical decimal strings, so a JSON floating-point literal or a non-finite
  literal is rejected; there is no `1.0` or exponent form in a TIR projection.
- No insignificant whitespace. A projection file MUST consist of the exact JCS bytes
  of the document with no trailing bytes; the schema-aware validate operation rejects a
  non-canonical projection (TIR-18) rather than normalizing it.

The closed-world JSON Schema for this projection is
[`spec/tir/themis-tir-schema.schema.json`](themis-tir-schema.schema.json) (JSON Schema
draft 2020-12, `$id` `urn:themis:tir-schema:0.0.10`, `additionalProperties: false` at
every object; 22 type kinds, 54 instruction kinds, 11 switch pattern kinds with recursive
nested patterns, 5 terminator kinds, 7 region kinds,
8 declaration kinds, 3 export kinds and 5 import-contract export kinds; trait method signatures carry named parameters,
arguments carry an optional `modifier`, switch arms carry the Result/Option pattern kinds
`ok`, `err`, `some` and `none` with an optional `binding`, every `err`/`none` arm carries a
`failure_path`, `propagate` and `convert` carry a required `path_id`, function coverage
carries `effects`, `capabilities` and `regions`, and a function carries an optional
`low_level` marker, the nine primitive instruction kinds `text_len`, `text_byte_at`,
`text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat` and
`int_bitwise` with their `option` result types, the six schema 0.0.9 instruction kinds
`bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect` and `byte_text`, the
single schema 0.0.10 instruction kind `dispatch_external`, the optional `requires` right
list on a grant capability argument, the optional `recursion_budget` metadata record, the
optional `module.imports` contract table, and optional external `module_id` on named
`record`, `enum` and `capability` types). The JSON Schema accepts the `0.0.7`-`0.0.10`
version window; documents declaring `0.0.7`-`0.0.9` that use `module.imports`, an external
`module_id` or `dispatch_external` are rejected by the structural validators (TIR-21). Structural rules that JSON Schema cannot express (unique ids, unique argument names, unique
lifetime parameter names, unique cancel tokens and task names, unique runtime check ids and
path ids with the arm-record/node pairing, unique trait method parameter names, impl generic and lifetime parameter scope,
record alias resolution and structural field agreement, reference resolution, borrow region
resolution against declared lifetime parameters and region/arena block handles, capability class/declaration resolution, the `module.imports` ordering/uniqueness and interface-hash shape, external `module_id` resolution against the import contracts, and `dispatch_external` contract/version/arity/type agreement and
the grant audit rule, closed effect keyword set, type agreement, generic parameter binding,
specialization sort and identity rendering, `switch` exhaustiveness (including the Result
and Option arm agreement) and record pattern
irrefutability, `binding`/`payload` agreement, failure-branch path-id and relation agreement,
`scope_name` placement and scope/task region fields, region allocator and
arena matching, allocator and region handle resolution, conversion relation resolution,
panic termination agreement, `low_level` and `dispatch` coverage marker rules, canonical bytes) are
stated in §1 and enforced by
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

Byte-exact definitions for v0.0.10:

- `domain_separation_tag`: the fixed 18-byte ASCII string `themis-tir-hash-v0`
  (hex `7468656d69732d7469722d686173682d7630`). It prevents substitution of this
  digest with any other hash of the project.
- `length_prefix(s)`: `u32be(len(utf8(s))) || utf8(s)`, a four-byte big-endian
  unsigned byte length of the UTF-8 encoded string followed by the UTF-8 bytes.
- `tir_schema_version`: the `tir_schema_version` field of the document (`"0.0.10"` for a
  0.0.10 document; a frozen V1 document carries `"0.0.9"` and is hashed under that tuple).
- `canonicalization_version`: the `canonical_form_version` field of the document
  (`"0.0.10"` for a 0.0.10 document; `"0.0.9"` for a frozen V1 document). The hash input
  field name of D-01 and the `canonical_form_version` field of D-10 name the same version
  value.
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
| `canonicalization_version` | Equals the `canonical_form_version` used to hash; `"0.0.10"` for this publication and for 0.0.10 documents, `"0.0.9"` for the frozen V1 corpus documents. |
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
- Every `schema_version` bump defines a new hash **tuple**: fixtures authored for the new
  tuple are hashed under it and recorded before publication, and hashes from different
  version tuples are never compared. The 0.0.10 publication deliberately keeps the frozen
  V1 0.0.9 corpus at its 0.0.9 bytes and hashes and adds external-reference fixtures
  under the 0.0.10 tuple; see the migration from 0.0.9 to 0.0.10.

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

Migration from 0.0.2 to 0.0.3. v0.0.3 is an additive MINOR bump of the schema surface: it
adds required `arguments[].name`, optional record alias `name` + `args` on `record`
types, optional `variant_payload.name`, the `record` switch pattern kind with recursive
nested patterns and the `scrutinee_field` instruction, closing the four information
losses of v0.0.2 that broke lossless ANS to TIR to ANS round trips (parameter names,
record aliases and specialization identity text, payload binder names and record
patterns). Because the canonical node shapes and required document fields changed,
`canonical_form_version` is bumped to `0.0.3` in the same publication and every positive
fixture digest is re-baselined under the tuple (`0.0.3`, `0.0.3`). A document with
`tir_schema_version` or `canonical_form_version` `"0.0.2"` or `"0.0.1"` MUST be rejected
(TIR-21); hashes from earlier tuples are never compared with 0.0.3 hashes. The ruling
that `dispatch.callee` equals the `export_name` of an export entry with `kind: "fn"`
is unchanged from 0.0.2.

Migration from 0.0.3 to 0.0.4. v0.0.4 is an additive MINOR bump of the schema surface: it
adds required parameter names (`{name, type}`) to trait method signatures, an optional
`modifier` closed set (`move`, `allocator`, `grant`) on `functions[].arguments[]`, and
the impl method generic parameter scope with its duplicate-name rejection and printer
rule, closing the three remaining information losses of the round trip (trait method
parameter names, impl method generic parameters and parameter modifiers). Because the
canonical node shapes of trait method signatures changed, `canonical_form_version` is
bumped to `0.0.4` in the same publication and every positive fixture digest is
re-baselined under the tuple (`0.0.4`, `0.0.4`). A document with `tir_schema_version` or
`canonical_form_version` `"0.0.3"`, `"0.0.2"` or `"0.0.1"` MUST be rejected (TIR-21);
hashes from earlier tuples are never compared with 0.0.4 hashes. Every rule of v0.0.3
other than the three additions above is unchanged.

Migration from 0.0.4 to 0.0.5. v0.0.5 is a MINOR bump of the schema surface that aligns
the `switch` rules with the type checker record-match semantics: an arm is irrefutable
when its pattern is `wildcard`, `ident` or a `record` pattern whose every sub-pattern is
irrefutable; an irrefutable record arm MAY be followed by other arms (unreachable but
well-formed), and the v0.0.4 rule that an irrefutable record arm must be the only arm is
removed; at most one catch-all `wildcard`/`ident` arm and at most one irrefutable record
arm are allowed in a `switch` (two catch-all `wildcard`/`ident` arms are rejected,
TIR-N20); a switch is exhaustive when every declared enum variant is covered, both
`bool` values are covered, or a catch-all arm (`wildcard`, `ident` or an irrefutable
record arm) is present. Because the switch rule set changed, `canonical_form_version` is
bumped to `0.0.5` in the same publication and every positive fixture digest is
re-baselined under the tuple (`0.0.5`, `0.0.5`). A document with `tir_schema_version` or
`canonical_form_version` `"0.0.4"`, `"0.0.3"`, `"0.0.2"` or `"0.0.1"` MUST be rejected
(TIR-21); hashes from earlier tuples are never compared with 0.0.5 hashes. Every rule of
v0.0.4 other than the switch record-arm alignment is unchanged.

Migration from 0.0.5 to 0.0.6. v0.0.6 is an additive MINOR bump of the schema surface that
carries the Stage B constructs of grammar v1.1 into canonical TIR under DR-LDS-O05, O06,
O07, O08, O09, O10, O13, O14, DR-LDS-D04, DR-ASR-D16 and DR-ARCH-D03/D-16/D-17: five new
type kinds (`region`, `arena`, `capability`, `result`, `option`), optional `lifetime_params`
on function, record, enum, trait, trait method and impl declarations, optional module
`termination`, `low_level`, `runtime_checks` and `conversion_relations`, optional capability
`class` and grant `audit`, optional function `runtime_check_ids`, optional coverage
`obligations`, optional switch-arm `failure_path` and optional `path_id` on `cancel` and
`panic`, two new region kinds (`arena`, `task`), the required scope region fields `policy`,
`timeout` and `cancel_token`, two new argument modifiers (`region`, `cancel`) and fifteen
new instruction kinds (`alloc`, `task_spawn`, `task_join`, `scope_join`, `cancel`,
`propagate`, `convert`, `ok`, `err`, `some`, `none`, `capability_grant`,
`capability_derive`, `capability_revoke`, `panic`). Because the canonical node shapes and
optional fields changed and the fixtures are re-baselined, `canonical_form_version` is
bumped to `0.0.6` in the same publication and every positive fixture digest is re-baselined
under the tuple (`0.0.6`, `0.0.6`). A document with `tir_schema_version` or
`canonical_form_version` `"0.0.5"`, `"0.0.4"`, `"0.0.3"`, `"0.0.2"` or `"0.0.1"` MUST be
rejected (TIR-21); hashes from earlier tuples are never compared with 0.0.6 hashes. Four
rules are tightened to match the grammar v1.1 closed sets and are documented compatibility
notes: the function and trait method `effects` list is restricted to the closed effect
keyword set of eleven names; a borrow `region` MUST be `static` or a declared lifetime
parameter; a `scope` region MUST carry `policy`, `timeout` and `cancel_token`; and the JSON
Schema `const_value` disjunction was corrected from an overlapping `oneOf` to `anyOf` so the
per-type form is enforced by the structural validator. TIR-12 now declares the lifetime
parameter `r_a` and TIR-21 carries the scope `policy`, `timeout` and `cancel_token`. Every
rule of v0.0.5 other than these additions and tightenings is unchanged.

Migration from 0.0.6 to 0.0.7. v0.0.7 is a MINOR bump of the schema surface that closes the
seven representation gaps measured by the Stage B conformance suites (WP-07, WP-08, WP-09
exit criteria): (1) four Result/Option switch pattern kinds `ok`, `err`, `some` and `none`
with an optional `binding` on `ok`/`err`/`some`, recursive nested Result/Option sub-patterns
and the new `payload` instruction (38 instruction kinds, 11 switch pattern kinds), with the
closed-world rule that the pattern kind must match the scrutinee type and that a `binding`
names a `payload` instruction of the same case; (2) a mandatory `path_id` on the `propagate`
and `convert` instructions and a mandatory `failure_path` record on every `err` and `none`
switch arm, with the arm record and its `propagate` or `convert` node sharing one D-16 path
id, one `conversion_relation_id` and the node value id, and the arm-record/node pairing
being the only permitted path-id reuse; (3) the per-function `coverage` triple
`{effects, capabilities, regions}` plus optional `obligations` (region coverage keeps the
required pair `{effects, capabilities}`), with `incomplete` required for a `low_level`
function (`effects`, `capabilities`, `regions`) and for a function that contains an indirect
`dispatch` call (`effects`, `capabilities`); (4) the `propagate` return rule aligned with
DR-LDS-O07 and DR-LDS-O08: a `Result<T, E>` operand needs an enclosing `Result<T', E'>` with
`T'` equal to `T` and `E'` equal to `E` or produced by the declared conversion relation
`E -> E'` named by `conversion_relation_id` (`from` equal to `E`, `to` equal to `E'`), and
an `Option<T>` operand needs an `Option<T>` return with a relation whose `from` and `to`
equal `T`; (5) the borrow region rule of DR-LDS-O05 and DR-LDS-O06 admitting the name of a
`region_alloc` or `arena` region of the same function as a borrow region for a borrow type
and the `borrow` instruction; (6) the per-function `low_level` marker for functions of a
`low_level` block, which stay in `module.functions` with `module.low_level` true and
`module.low_level` `true` requiring at least one such function; and (7) the clarifying note
that TIR accepts only the eleven-name closed effect keyword set and no legacy `io`, `state`
or `heap` effect name (the grammar v1.1 parser rejects them with `SYN-UNKNOWN-EFFECT`).
Because the canonical node shapes and required fields changed, `canonical_form_version` is
bumped to `0.0.7` in the same publication and every positive fixture digest is re-baselined
under the tuple (`0.0.7`, `0.0.7`). A document with `tir_schema_version` or
`canonical_form_version` `"0.0.6"`, `"0.0.5"`, `"0.0.4"`, `"0.0.3"`, `"0.0.2"` or `"0.0.1"`
MUST be rejected (TIR-21); hashes from earlier tuples are never compared with 0.0.7 hashes.
Compatibility notes: `path_id` becomes required on `propagate` and `convert`, `regions`
becomes required in the function `coverage` object, `failure_path` becomes required on `err`
and `none` arms, and `coverage.effects`/`coverage.capabilities` must be `incomplete` on a
`dispatch` function (TIR-19 carries the incomplete markers); every v0.0.6 fixture was
re-baselined under the new tuple and the new fixtures TIR-45 to TIR-49 and TIR-N29 to TIR-N32
were added. Every rule of v0.0.6 other than these additions and tightenings is unchanged.

Migration from 0.0.7 to 0.0.8. v0.0.8 is an additive MINOR bump of the schema surface: it
adds nine primitive instruction kinds (`text_len`, `text_byte_at`, `text_slice`,
`text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat` and `int_bitwise`;
47 instruction kinds) that lower the predeclared functions of
[THEMIS-LANG-LDS-001 §4.5](../language/themis-language-design-spec.md), and the optional
module metadata field `recursion_budget` `{limit, source}` recording the recursion depth
budget of [THEMIS-LANG-LDS-001 §4.6](../language/themis-language-design-spec.md). The
change is additive: no existing field, rule, canonical byte or closed-set member changes,
and no v0.0.7 document other than its two version fields is rejected. Because the version
tuple is bound into the hash input and the published version fields changed,
`canonical_form_version` is bumped to `0.0.8` in the same publication and every positive
fixture digest is re-baselined under the tuple (`0.0.8`, `0.0.8`). A document with
`tir_schema_version` or `canonical_form_version` `"0.0.7"`, `"0.0.6"`, `"0.0.5"`,
`"0.0.4"`, `"0.0.3"`, `"0.0.2"` or `"0.0.1"` MUST be rejected (TIR-21); hashes from earlier
tuples are never compared with 0.0.8 hashes. No OPEN decision is modified or resolved by
this bump; consistent with the seven prior publications 0.0.2 to 0.0.7 under DR-ARCH-D10,
the change record is this section, the §7 revision-history row, the compatibility record
in `CHANGELOG.md` and the Documentation Index update. Every rule of v0.0.7 other than
these additions is unchanged.

Migration from 0.0.8 to 0.0.9. v0.0.9 is an additive MINOR bump of the schema surface for
the V1.1/V1.2 closure prerequisites (WP-27). It adds the optional `requires` right list on
a `grant` capability argument (the rights a boundary supplies to the function, recorded
from the grammar v1.2 grant parameter annotation), two allocating bytes conversion
instruction kinds (`bytes_from_text`, `text_from_bytes`), the bytes equality instruction
kind `bytes_eq`, the function reference instruction kind `fn_ref`, and the indirect call
instruction kind `call_indirect`, and the one-byte constructor `byte_text` (53 instruction kinds). The change is additive: no
existing field, rule, canonical byte or closed-set member changes, and every v0.0.8
document whose two version fields are updated validates unchanged. Because the version
tuple is bound into the hash input and the published version fields changed,
`canonical_form_version` is bumped to `0.0.9` in the same publication and every positive
fixture digest is re-baselined under the tuple (`0.0.9`, `0.0.9`); the producer and the
reference validators accept the additive compatibility window `"0.0.7"`, `"0.0.8"` and
`"0.0.9"` and reject every other version tuple (TIR-21). Hashes from earlier tuples are
never compared with 0.0.9 hashes. No OPEN decision is modified or resolved by this bump;
consistent with the prior publications 0.0.2 to 0.0.8 under DR-ARCH-D10, the change
record is this section, the §7 revision-history row and the language specification
revision record. Every rule of v0.0.8 other than these additions is unchanged.

Migration from 0.0.9 to 0.0.10. v0.0.10 is an additive MINOR bump of the schema surface
for the module-import prototype (stages 2b/2c/3a; see `docs/module-imports.md`). It adds
the optional module `imports` contract table, optional external `module_id` on named
`enum`, `record` and `capability` types, and the `dispatch_external` instruction
(54 instruction kinds). It does not change any v0.0.9 rule, field meaning, canonical byte
or closed-set member for documents that do not use the new surface. Because the version
tuple is bound into the hash input, the publication version fields are `0.0.10` and new
0.0.10 documents hash under the tuple (`0.0.10`, `0.0.10`). Compatibility and emission
policy: the producer and reference validators accept the additive window `"0.0.7"`,
`"0.0.8"`, `"0.0.9"` and `"0.0.10"`; `module.imports`, external `module_id` and
`dispatch_external` are rejected in `"0.0.7"`-`"0.0.9"` documents (TIR-21) and unresolved
import/type/export references are rejected (TIR-22). The producer keeps emitting the
`"0.0.9"` tuple unchanged for V1 documents without imports: the bytes and digests of the
frozen TIR-01 to TIR-49 positive and TIR-N01 to TIR-N32 negative corpus are unchanged
from the 0.0.9 publication. It emits `"0.0.10"` only for import-using per-module TIR
documents (`--emit-module-tir` / `--separate`). The 0.0.10 corpus adds TIR-EXT-01
(positive) and TIR-EXT-N01 to TIR-EXT-N14 (negative), hashed/rejected under the 0.0.10
tuple; see §5. The per-module TIR limits of §1.12 apply: materialized imported
declarations, no emitted external `module_id` type references by the current lowerer,
`LLVM-E-ABI` for external enum layout, the bounded export surface and the opt-in
`--separate` path with merged lowering still the default. No OPEN decision is modified or
resolved by this bump; the change record is this section, the §7 revision-history row and
the module-imports documentation.


## 5. Fixtures and expected hashes

Fixtures live under `spec/tir/fixtures/` and are canonical JSON review projection files
in the exact JCS bytes of §2 (no trailing newline). The corpus contains two tuples. The
49 V1 positive fixtures TIR-01 to TIR-49 are frozen at the `0.0.9` tuple
(`tir_schema_version` `0.0.9`, `canonical_form_version` `0.0.9`); their bytes and digest
records are unchanged from the 0.0.9 publication. The 0.0.10 external-reference fixture
TIR-EXT-01 uses the `0.0.10` tuple. All positive fixtures are recorded in
[`expected-tir-hashes.json`](fixtures/expected-tir-hashes.json) with top-level publication
tuple `0.0.10` and a per-fixture `canonicalization_version` (`0.0.9` for TIR-01 to TIR-49, `0.0.10` for TIR-EXT-01); `hash_algorithm` is `sha-256`. Source
revisions in the fixtures are synthetic strings of the form `fixture:tir-NN` or
`fixture:tir-ext-NN`.

### 5.1 Positive fixtures (50: 49 V1 on 0.0.9 and 1 external-reference on 0.0.10)

| Fixture | Subject | `hash_algorithm` | `digest` |
|---|---|---|---|
| [`TIR-01.json`](fixtures/TIR-01.json) | hello with `let` and `binop`: `let x = arg + 1; return x` | `sha-256` | `1b37d2f543474b988798781d0bbe6a319c8660ef62926e91cef194f09a767faf` |
| [`TIR-02.json`](fixtures/TIR-02.json) | `if`/`else` as `cond_br` over two return blocks with booleans | `sha-256` | `e33c679714febe4f4b624b88af5173028d8646e74754afd37ec9494e20da793e` |
| [`TIR-03.json`](fixtures/TIR-03.json) | `call` from a public function to a private callee with matching signature | `sha-256` | `df86575548885cd8ff10975f9be2fb69a8f3ad92721b8e3b3bcd7be3d7e255b2` |
| [`TIR-04.json`](fixtures/TIR-04.json) | block and region skeleton: two regions, `br`, `unreachable`, `unit` | `sha-256` | `bff643d7463e65dd0a441924ed1bf65d03a8695ff54f3d81a52340708ba54efb` |
| [`TIR-05.json`](fixtures/TIR-05.json) | module identity with versioned export table (`kind: fn`, `version: 1`) and `generation_id` | `sha-256` | `797c749881021cb1590dfd051ce6f7126308700e0ca3aa042a67a3c88a95664c` |
| [`TIR-06.json`](fixtures/TIR-06.json) | analysis coverage markers separating `absent`, `present` and `incomplete`; `bool` result | `sha-256` | `e8dab7bf099dff127c12c049f0347951a9c4337e9834d74af710406ced4afac2` |
| [`TIR-07.json`](fixtures/TIR-07.json) | record type (structural), record literal and `field` access; record declaration | `sha-256` | `b9c964b1de3d0c86d9bb7a349e1175531d79602a4f21be6addd56905a8198782` |
| [`TIR-08.json`](fixtures/TIR-08.json) | enum declaration, `variant`, `switch` with variant arms and `variant_payload` | `sha-256` | `1f54f423191ec409985c6d905d64cb6d070f70400c6c5fe4c0b0a1377a2dd954` |
| [`TIR-09.json`](fixtures/TIR-09.json) | tuple type and tuple literal | `sha-256` | `c18b4fb538e0e3d7a5330d4aa53912b07d0aa9fc09f4bfd3d260f9c781602966` |
| [`TIR-10.json`](fixtures/TIR-10.json) | array type and `array_literal` with element type and size | `sha-256` | `1f96a443549a5218808fc49a7a8cbbfb972d8a4ccb9785815c90186932db65f9` |
| [`TIR-11.json`](fixtures/TIR-11.json) | slice type parameter and let pass-through | `sha-256` | `562606e3d08efe8934fbe52da7c9353a9e1aea0068160499f36ddd959932ac15` |
| [`TIR-12.json`](fixtures/TIR-12.json) | shared and mutable borrows in one named region | `sha-256` | `bc0bf3f67b4e3a82e02d8d3b52c241d6cceced24ea92093a37f3270bd99d6599` |
| [`TIR-13.json`](fixtures/TIR-13.json) | linear type pass-through and atomic wrap instruction | `sha-256` | `44f72c7cb445224a9228c5cd21cf5a908abab037b6c8d9973fab9041c64a52ac` |
| [`TIR-14.json`](fixtures/TIR-14.json) | function type value in signature and let | `sha-256` | `5f32f29cbe91325eb32deee073a7722479606a0a80dc4b32c6eff2a41c3688a0` |
| [`TIR-15.json`](fixtures/TIR-15.json) | generic function with param type and bound, specialization identity call, build-profile budget and cap sources | `sha-256` | `c60eec036232223dd98ee0b4da689d91c0392868bf3df6ae191cef65fcdbb817` |
| [`TIR-16.json`](fixtures/TIR-16.json) | const declarations, `const_ref`, Float/Text/Bytes literals | `sha-256` | `e383448dd6e8087a2cdbd1a4bed898bf8d2c8e3fd61543c35fe5a9fcf9f21fd9` |
| [`TIR-17.json`](fixtures/TIR-17.json) | `load_atomic`, `store_atomic` and `cas` on the `seq` tier | `sha-256` | `8f10c8fa28b522ffaf28a86d74f3f63e731a33d24b7fb89fc130b0fb140695ef` |
| [`TIR-18.json`](fixtures/TIR-18.json) | `load_atomic`, `store_atomic` and `cas` on the `relaxed` tier | `sha-256` | `6b278f43a4710f957985e1aa3262a12ac3a5637b4a1aaddc61674dec13f6a66e` |
| [`TIR-19.json`](fixtures/TIR-19.json) | `dispatch` to an `export_name` fn export with signature agreement | `sha-256` | `eb5eb34e15c5ade391654d9064ea1b66d0f26a4bf7bf573b8c066a38eceb0255` |
| [`TIR-20.json`](fixtures/TIR-20.json) | `region_alloc` region with `name` and `allocator` and the matching instruction | `sha-256` | `8fc47e62e0cece4ee1083e936053cb7e5b0e0a712923f9ffd0242db57e9b0dbe` |
| [`TIR-21.json`](fixtures/TIR-21.json) | `scope` region with `scope_name` on its first block | `sha-256` | `ca49c6990244e0b6a59a192eb83cec32dd15178d1f534e24656230be5f21e188` |
| [`TIR-22.json`](fixtures/TIR-22.json) | module with record, enum, trait, impl, capability, grant, const, fn declarations and fn/capability/const exports | `sha-256` | `1734fe7d6dd0badfe00e72affa7552d0a631c5b6b959d1ce8096cb9279c1747d` |
| [`TIR-23.json`](fixtures/TIR-23.json) | `unsupported_construct` for module-level `load "mod/path"` | `sha-256` | `758c8c53ec4121146b96beeb265471d9f20a4e5657840abb6d2c98b85781118c` |
| [`TIR-24.json`](fixtures/TIR-24.json) | `unsupported_construct` for module-level `unload some_mod` | `sha-256` | `7c062c72e48d9d32c7c7b0e00791a4b7a5ab09545f9440315a0ac42f667c9886` |
| [`TIR-25.json`](fixtures/TIR-25.json) | `if` expression join: `cond_br` to branch blocks with `args` into one join block parameter | `sha-256` | `bb50234f60ccf5da40c67c634ff009c5396fb4509e6ee14d3e9529e7e0edca37` |
| [`TIR-26.json`](fixtures/TIR-26.json) | `match` expression join: `switch` arms pass `args` into one shared join block parameter | `sha-256` | `e56ba70bc0604836bf46faa82467214789f33cb873438c94b1e2ff007f16af2a` |
| [`TIR-27.json`](fixtures/TIR-27.json) | loop body with a block parameter accumulator and a back-edge `br` with `args` | `sha-256` | `9910132321fbaa714b768615500b1e907bb509d77c4856f2df209f36c0261761` |
| [`TIR-28.json`](fixtures/TIR-28.json) | all 13 `binop` operators plus `unary not` over one function | `sha-256` | `568a9ef0d5fbdc49a6e76d13bbdc489d49463e05af0c0cf840e056f394af8940` |
| [`TIR-29.json`](fixtures/TIR-29.json) | named record alias `box<Int>` in signature with structural `fields` matching the declaration; `field` read | `sha-256` | `10af0193be413da7dc2c01ff696f7034e8b3d59fe9026d629034176dfb922460` |
| [`TIR-30.json`](fixtures/TIR-30.json) | record pattern arm `card { num: k, tag: _ }` plus `scrutinee_field` for `k` | `sha-256` | `d46108b4221caccddd763906f18f570e0e2d1fe49c4acb931b303f6e78f909ca` |
| [`TIR-31.json`](fixtures/TIR-31.json) | nested record/variant pattern with a nested record pattern and `variant_payload.name`; refutable record arm with `default` | `sha-256` | `eda2d960c26ba12a2891fe629980f9fc2b6acf6d342f8315cdec1ea1a9572de8` |
| [`TIR-32.json`](fixtures/TIR-32.json) | variant payload binder `name` `n` on `variant_payload` in a variant arm | `sha-256` | `e23017a11875f4ad7ee3bac4436366a757fcfbe11a130350705358eb8d9c4aa0` |
| [`TIR-33.json`](fixtures/TIR-33.json) | trait method signature with named parameter `item` over trait parameter `t`; generic `impl [t] stamp for t` whose method function carries `generic_params` `[]` and uses `param t` in its signature and arguments | `sha-256` | `5e32b764f4bf389b2d08eb1f1b05a790f18a8265ca359ae19a34e5c5b5573783` |
| [`TIR-34.json`](fixtures/TIR-34.json) | function `take` with `move`, `allocator` and `grant` argument modifiers | `sha-256` | `4e497b94709fc3f03cb5aff768fd00ac8ce35822f0ec020f40d8ec8e29d87412` |
| [`TIR-35.json`](fixtures/TIR-35.json) | impl method function with its own generic parameter `u` distinct from the impl generic parameter `t`; scope covers both | `sha-256` | `f4ab0978b4478a60a0bda3c0119b09d814c0120f9446fb41861aa5e845a8374e` |
| [`TIR-36.json`](fixtures/TIR-36.json) | irrefutable record pattern arm `card { num: k, tag: _ }` followed by an unreachable `wildcard` arm (TIR-36) | `sha-256` | `66ba647318d8d36a8f202c8787c1af2c593e8c1529c0416146b6fdb2fb5a1513` |
| [`TIR-37.json`](fixtures/TIR-37.json) | reference with named lifetime/region parameter `r_a` and a borrow in that region | `sha-256` | `3546c478630607463b8487b056a27c8bad6138eadf71f5746922e19253c3bdaa` |
| [`TIR-38.json`](fixtures/TIR-38.json) | `region_alloc` and `arena` regions with explicit allocator `al0` and the `alloc` instruction | `sha-256` | `7c852087e797505a8bb54442b3eec3596c169f962468e11924fb5b71f942708f` |
| [`TIR-39.json`](fixtures/TIR-39.json) | structured `scope` region with `collect_all` policy, timeout literal and cancel token, `task` region, `task_spawn`, `task_join`, `scope_join` and `cancel` checkpoint with path id | `sha-256` | `3ca6bf1fb7ce8e1541ce9fe85c5301c6289547213a3253de6483f78ecbf248fa` |
| [`TIR-40.json`](fixtures/TIR-40.json) | atomic `load_atomic`, `store_atomic` and `cas` over both the `seq` and `relaxed` tiers | `sha-256` | `9f8dd7188f29dd291a9d55dcd4e243e037243e731af62481a534ded209c3c832` |
| [`TIR-41.json`](fixtures/TIR-41.json) | `Result` `ok`/`err`/`convert` and `propagate` with `conversion_relation_id` resolved against module `conversion_relations` | `sha-256` | `d653797b1c5d566721c43a8e4ea2621b884999dfc9b95e683798dc7ec4cf87d7` |
| [`TIR-42.json`](fixtures/TIR-42.json) | capability class `network`, grant `audit`, `capability_grant`, `capability_derive` rights subset and `capability_revoke` | `sha-256` | `6d644ef5a31dcf0132a98e1edeaa924f1447c0871d8869f300195560469b8639` |
| [`TIR-43.json`](fixtures/TIR-43.json) | `panic` site with `resource_exhaustion` class, `abort` termination, traceable `runtime_check_id`, runtime check record and `obligations` marker `partial` | `sha-256` | `acea4c917b59fa30009d35770a8cec2053d09b14ff053f1ab4c6363252918b9f` |
| [`TIR-44.json`](fixtures/TIR-44.json) | `switch` arm with a `failure_path` record (`result_failure_return`, `return_error`, node value and conversion relation id) | `sha-256` | `b2b8dc8e0738fe65112224b32e388a66034b411457c971d3d88db8ea332ac2f0` |
| [`TIR-45.json`](fixtures/TIR-45.json) | `Result` switch with `ok(binding)` and `err(binding)` arms, `payload` bindings and a `failure_path` record paired with the `propagate` node | `sha-256` | `54f87272631e6bdfb6defce3152b246e23be2efbf7202616bdc169138a26590e` |
| [`TIR-46.json`](fixtures/TIR-46.json) | `Option` switch with `some(binding)` and `none` arms, a `payload` binding and a `failure_path` record paired with the `propagate` node | `sha-256` | `4b290b5e17704867daeecc1d51a02c139da0d5c93f5ed484b3fa5c19db3c4788` |
| [`TIR-47.json`](fixtures/TIR-47.json) | `propagate` and `convert` with a declared conversion relation `text -> bytes` whose target error type differs from the operand error type | `sha-256` | `8d4dc47ac2830c06000b8da2e2ebea677909c82ab464462b20aeca48de4b4fbf` |
| [`TIR-48.json`](fixtures/TIR-48.json) | `arena` region block handle `rr` used as the borrow region of a borrow type and a `borrow` instruction (no lifetime parameters) | `sha-256` | `0540efed39dbd0b0bfe9fdce52ed697afc435a7a6e2f0dc456e565468d70e33f` |
| [`TIR-49.json`](fixtures/TIR-49.json) | `low_level` function stays in `module.functions` with `low_level` true and `incomplete` coverage markers; a `dispatch` function carries `incomplete` effects and capabilities | `sha-256` | `ccf42eb773806dbfbd9f0c3fe8f998476aa897f599a384f6f0edfd424f623ee5` |
| [`TIR-EXT-01.json`](fixtures/TIR-EXT-01.json) | 0.0.10 external references: `module.imports` contract with fn/const/capability/record/enum exports, external `module_id` record/enum/capability types, and `dispatch_external` with contract version/argument/result agreement | `sha-256` | `88ff4ee4a86ab46df40c0c2ba229469c96731c804d051bfcd37c892755fc291c` |

### 5.2 Negative fixtures (46: 32 V1 on 0.0.9 and 14 external-reference on 0.0.10)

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
| [`TIR-N15.json`](fixtures/TIR-N15.json) | Record alias `name`+`args` whose `fields` do not equal the declaration fields after substituting `args` | Record alias structural rejection. |
| [`TIR-N16.json`](fixtures/TIR-N16.json) | Function argument missing required `name` | Argument name rejection. |
| [`TIR-N17.json`](fixtures/TIR-N17.json) | Duplicate argument `name` in `arguments` | Argument name uniqueness rejection. |
| [`TIR-N18.json`](fixtures/TIR-N18.json) | Refutable record arm without `default` or catch-all | Non-exhaustive match rejection. |
| [`TIR-N19.json`](fixtures/TIR-N19.json) | `scrutinee_field` path naming a field that does not exist | Scrutinee field path rejection. |
| [`TIR-N20.json`](fixtures/TIR-N20.json) | Two catch-all `wildcard`/`ident` arms in one `switch` | Catch-all uniqueness rejection. |
| [`TIR-N21.json`](fixtures/TIR-N21.json) | Trait method signature parameter missing required `name` | Structural rejection (TIR-21). |
| [`TIR-N22.json`](fixtures/TIR-N22.json) | Impl method function declaring its own generic parameter with the same name as an impl generic parameter | Duplicate generic parameter rejection (TIR-21). |
| [`TIR-N23.json`](fixtures/TIR-N23.json) | Function argument `modifier` value `borrow` outside the closed set | Structural rejection (TIR-21). |
| [`TIR-N24.json`](fixtures/TIR-N24.json) | Duplicate parameter name `item` in a trait method signature | Trait method parameter name uniqueness rejection (TIR-21). |
| [`TIR-N25.json`](fixtures/TIR-N25.json) | Function `effects` entry `io` outside the closed effect keyword set | Closed effect set rejection. |
| [`TIR-N26.json`](fixtures/TIR-N26.json) | `convert` instruction missing required `conversion_relation_id` | Structural rejection (TIR-21). |
| [`TIR-N27.json`](fixtures/TIR-N27.json) | `load_atomic` tier `acquire` outside the two-tier set `seq`, `relaxed` | Structural rejection (TIR-21). |
| [`TIR-N28.json`](fixtures/TIR-N28.json) | `scope` region missing required `timeout` and `policy` | Scope region field rejection. |
| [`TIR-N29.json`](fixtures/TIR-N29.json) | `propagate` on `Result<Int, Text>` into a `Result<Int, Bytes>` return whose named relation converts `Text -> Text` (no relation to the return error type) | Propagate return-rule rejection (TIR-22). |
| [`TIR-N30.json`](fixtures/TIR-N30.json) | `some` pattern arm on a `result` scrutinee | Result/Option pattern type-agreement rejection (TIR-22). |
| [`TIR-N31.json`](fixtures/TIR-N31.json) | `err` switch arm without a `failure_path` record | Failure-branch record rejection (TIR-22). |
| [`TIR-N32.json`](fixtures/TIR-N32.json) | `dispatch` function with `present` effects and capabilities coverage markers | Coverage incomplete-marker rejection (§1.8). |
| [`TIR-EXT-N01.json`](fixtures/TIR-EXT-N01.json) | `dispatch_external` result `type` differs from the imported export contract result | External result-type rejection (TIR-22). |
| [`TIR-EXT-N02.json`](fixtures/TIR-EXT-N02.json) | `dispatch_external` in a document declaring `0.0.9` | Version-gate rejection (TIR-21). |
| [`TIR-EXT-N03.json`](fixtures/TIR-EXT-N03.json) | `module.imports` `exports` not sorted by `(export_name, kind)` | Import-contract ordering rejection (TIR-21). |
| [`TIR-EXT-N04.json`](fixtures/TIR-EXT-N04.json) | External `module_id` type and `dispatch_external` without a `module.imports` table | External-reference resolution rejection (TIR-22). |
| [`TIR-EXT-N05.json`](fixtures/TIR-EXT-N05.json) | External record type not exported by the imported contract | External type export-contract rejection (TIR-22). |
| [`TIR-EXT-N06.json`](fixtures/TIR-EXT-N06.json) | External `module_id` type in a document declaring `0.0.9` | Version-gate rejection (TIR-21). |
| [`TIR-EXT-N07.json`](fixtures/TIR-EXT-N07.json) | External type `module_id` naming a module not in `module.imports` | External module-resolution rejection (TIR-22). |
| [`TIR-EXT-N08.json`](fixtures/TIR-EXT-N08.json) | `module.imports` in a document declaring `0.0.9` | Version-gate rejection (TIR-21). |
| [`TIR-EXT-N09.json`](fixtures/TIR-EXT-N09.json) | `module.imports` entries not sorted by module ID | Import-table ordering rejection (TIR-21). |
| [`TIR-EXT-N10.json`](fixtures/TIR-EXT-N10.json) | `interface_hash.hash_algorithm` not `sha-256` | Interface-hash shape rejection (TIR-21). |
| [`TIR-EXT-N11.json`](fixtures/TIR-EXT-N11.json) | `dispatch_external` export name not in the imported fn contracts | External export-resolution rejection (TIR-22). |
| [`TIR-EXT-N12.json`](fixtures/TIR-EXT-N12.json) | `dispatch_external` result `type` differs from the imported export contract result | External result-type rejection (TIR-22). |
| [`TIR-EXT-N13.json`](fixtures/TIR-EXT-N13.json) | `dispatch_external` `module_id` naming a module not in `module.imports` | External module-resolution rejection (TIR-22). |
| [`TIR-EXT-N14.json`](fixtures/TIR-EXT-N14.json) | `dispatch_external` `export_version` differs from the imported contract version | External version-mismatch rejection (TIR-22). |

The expected file is a canonical JCS document:

```json
{"canonicalization_version":"0.0.10","fixtures":{"TIR-01.json":{"canonicalization_version":"0.0.9","digest":"1b37d2f543474b988798781d0bbe6a319c8660ef62926e91cef194f09a767faf","hash_algorithm":"sha-256"},"TIR-EXT-01.json":{"canonicalization_version":"0.0.10","digest":"88ff4ee4a86ab46df40c0c2ba229469c96731c804d051bfcd37c892755fc291c","hash_algorithm":"sha-256"}},"hash_algorithm":"sha-256","tir_schema_version":"0.0.10"}
```

The digest values in the tables and in the expected file MUST be the exact output of
`scripts/tir_ref.py`; a fixture change is a schema change that requires the version and
re-baseline rules of §4.

## 6. Conformance and compatibility fixtures

Golden fixture matrix of v0.0.10:

- **Same-version round trip.** For every positive fixture, the reference tool decodes
  the canonical CBOR bytes, re-encodes them, and compares bytes; any difference fails
  (TIR-18, TIR-CBOR-01). The canonical JSON projection is checked byte-for-byte against
  the JCS encoding of the parsed document.
- **Hash stability.** For every positive fixture, the recomputed digest record equals
  the record in `expected-tir-hashes.json` under the fixture's own version tuple
  (TIR-HASH-01, TIR-HASH-02): TIR-01 to TIR-49 under `0.0.9`/`0.0.9`, TIR-EXT-01 under
  `0.0.10`/`0.0.10`.
- **Negative fixtures.** Every negative fixture MUST be rejected by the schema-aware
  validate operation and MUST NOT appear in the expected hash map. The V1 negatives
  TIR-N01 to TIR-N32 are rejected under the 0.0.9 rules; the 0.0.10 negatives
  TIR-EXT-N01 to TIR-EXT-N14 exercise import-contract shape/ordering, external
  `module_id` resolution and `dispatch_external` version/arity/type rules.
- **External-reference fixtures (0.0.10).** TIR-EXT-01 is a positive canonical 0.0.10
  document; TIR-EXT-N01 to TIR-EXT-N14 are rejected under the 0.0.10 structural rules and
  version gates. The V1 0.0.9 corpus bytes and digests are unchanged.
- **Version gate.** A document that declares `tir_schema_version` or
  `canonical_form_version` `"0.0.6"`, `"0.0.5"`, `"0.0.4"`, `"0.0.3"`, `"0.0.2"` or
  `"0.0.1"` is rejected (TIR-21); the additive compatibility window accepts `"0.0.7"`,
  `"0.0.8"`, `"0.0.9"` and `"0.0.10"`, 0.0.10-only constructs (`module.imports`,
  external `module_id`, `dispatch_external`) are rejected in `"0.0.7"`-`"0.0.9"` documents,
  and hashes are compared only within the tuple that produced them.

The fixture set exercises conformance test IDs `TIR-HASH-01`, `TIR-HASH-02`,
`TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-SCHEMA-02`, `TIR-18`, `TIR-19`,
`TIR-20`, `TIR-21`, `TIR-23`, `LOAD-01` (module ID, generation ID and versioned export
table), `BUDGET-META-01` (`compile_time_budgets`), `MONO-CAP-META-01`
(`monomorphization_caps` and specialization identities), `SUB-KW-01` (closed operator
set), `SUB-OWN-01` and `SUB-REG-01` (borrow, move, region, allocator), `SUB-LIN-01`,
`SUB-SCOPE-01`, `SUB-ATOM-01`, `SUB-EFF-01`, `SUB-CAP-01`, `SUB-GEN-01`,
`SUB-CONST-01`, `SUB-MOD-01` and `SUB-EXCL-01`, and the Stage B domain 9 fixture set of
DR-ASR-D16 (`EPC-01` to `EPC-12`: TIR-41, TIR-44 and TIR-45 to TIR-47 carry the
Result/Option failure-return and propagation conversion failure edges with path ids,
TIR-39 and TIR-42 carry the cancellation checkpoint edge and the capability derivation
chain, TIR-40 carries the two-tier atomic tier surface, TIR-43 carries an
abnormal-termination path and its runtime check record, TIR-37, TIR-38 and TIR-48 carry
the named lifetime and region/arena/allocator forms including the region handle as a
borrow region, TIR-49 carries the low_level function and the incomplete coverage markers,
and TIR-N25 to TIR-N32 are the negative fixtures for the closed sets, required fields,
the Result/Option switch patterns, the failure-branch records and the coverage
incomplete-marker rules).

Commands, run from the repository root:

```text
python3 scripts/tir_ref.py --self-test
python3 scripts/tir_ref.py verify-dir spec/tir/fixtures
python3 scripts/tir_ref.py hash spec/tir/fixtures/TIR-01.json
python3 scripts/tir_ref.py hash spec/tir/fixtures/TIR-EXT-01.json
python3 scripts/tir_ref.py validate spec/tir/fixtures/TIR-N01.json
python3 scripts/tir_ref.py validate spec/tir/fixtures/TIR-EXT-01.json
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
| 0.0.3 | 30 December 2026 | Additive MINOR extension for lossless round-trip and record patterns: required `functions[].arguments[].name` (unique source parameter name); optional record type alias `name` + `args` (both-or-neither, record declaration resolution, generic arity, structural `fields` equality after substitution, alias text rendering in specialization identities, alias printing rule); optional `variant_payload.name` payload binder; `switch` pattern kind `record` with closed recursive nested patterns (wildcard, ident, int, text, bool, variant, record) and irrefutability rules; new `scrutinee_field` instruction (22 instruction kinds, 7 switch pattern kinds); canonical form version 0.0.3; fixtures TIR-01 to TIR-32 re-baselined and TIR-N01 to TIR-N20 under the 0.0.3 version tuple; `dispatch` keeps `export_name` of export kind fn. | THEMIS-TIR-SCHEMA-001 |
| 0.0.4 | 30 December 2026 | Additive MINOR extension for the remaining lossless round-trip gaps: trait method signatures carry required named parameters (`{name, type}`, identifier, unique within the method, TIR-N21 and TIR-N24); optional `functions[].arguments[].modifier` closed set `move`, `allocator`, `grant` (any other value rejected, TIR-N23); impl method function generic parameter scope = `impl.generic_params ++ own generic_params` with own names that MUST NOT duplicate the impl names (duplicate rejected, TIR-N22) and the printer rule that the impl header prints the impl parameters while the method prints only its own parameters; canonical form version 0.0.4; fixtures TIR-01 to TIR-35 re-baselined and TIR-N01 to TIR-N24 under the 0.0.4 version tuple. | THEMIS-TIR-SCHEMA-001 |
| 0.0.5 | 30 December 2026 | Aligned the `switch` rules with the type checker record-match semantics: an arm is irrefutable when its pattern is `wildcard`, `ident` or a `record` pattern whose every sub-pattern is irrefutable; an irrefutable record arm MAY be followed by other well-formed arms (the v0.0.4 single-arm and no-`default` rule for irrefutable record arms is removed, TIR-36); at most one catch-all `wildcard`/`ident` arm and at most one irrefutable record arm are allowed per `switch` (two catch-all `wildcard`/`ident` arms rejected, TIR-N20); exhaustive when every enum variant is covered, both `bool` values are covered, or a catch-all arm is present; canonical form version 0.0.5; fixtures TIR-01 to TIR-36 re-baselined and TIR-N01 to TIR-N24 under the 0.0.5 version tuple. | THEMIS-TIR-SCHEMA-001 |
| 0.0.6 | 31 December 2026 | Additive MINOR Stage B extension for grammar v1.1 (DR-LDS-O05, O06, O07, O08, O09, O10, O13, O14, DR-LDS-D04, DR-ASR-D16, DR-ASR-D17): five new type kinds (`region`, `arena`, `capability`, `result`, `option`; 22 type kinds); optional `lifetime_params` on function, record, enum, trait, trait method and impl declarations with the named-region borrow rule; optional module `termination`, `low_level`, `runtime_checks` and `conversion_relations`; optional capability `class` and grant `audit`; optional function `runtime_check_ids`; optional coverage `obligations` (`proven`, `absent`, `partial`); optional switch-arm `failure_path` with unique D-16 `path_id` and optional `path_id` on `cancel` and `panic`; `arena` and `task` region kinds (7 region kinds); required scope `policy`, `timeout` and `cancel_token`; argument modifiers `region` and `cancel`; fifteen new instruction kinds (`alloc`, `task_spawn`, `task_join`, `scope_join`, `cancel`, `propagate`, `convert`, `ok`, `err`, `some`, `none`, `capability_grant`, `capability_derive`, `capability_revoke`, `panic`; 37 instruction kinds); closed effect keyword set; const_value JSON Schema disjunction corrected to `anyOf`; canonical form version 0.0.6; fixtures TIR-01 to TIR-44 re-baselined and TIR-N01 to TIR-N28 under the 0.0.6 version tuple (new TIR-37 to TIR-44 and TIR-N25 to TIR-N28). | THEMIS-TIR-SCHEMA-001 |
| 0.0.7 | 31 December 2026 | MINOR extension closing the seven TIR representation gaps of the Stage B conformance suites (WP-07, WP-08, WP-09 exit criteria): four Result/Option switch pattern kinds (`ok`, `err`, `some`, `none`; 11 switch pattern kinds) with optional `binding` on `ok`/`err`/`some`, recursive nested Result/Option sub-patterns, scrutinee-type agreement and the `payload` instruction (38 instruction kinds); required `path_id` on `propagate` and `convert` and a required `failure_path` on every `err` and `none` arm, with the arm record and its propagate/convert node sharing one D-16 path id, one `conversion_relation_id` and the node value id; the per-function `coverage` triple `{effects, capabilities, regions}` (region coverage keeps the pair) with `incomplete` required for `low_level` functions (all three markers) and `dispatch` functions (`effects`, `capabilities`); per-function `low_level` marker with `module.low_level` consistency; the `propagate` return rule aligned with DR-LDS-O07/O-08 (`T'` equals `T`, `E'` equals `E` or the declared conversion relation `E -> E'`); borrow region rule admitting the `region_alloc`/`arena` region handle of the same function (DR-LDS-O06); clarifying note that only the closed eleven-name effect set is accepted (no legacy `io`, `state`, `heap`); canonical form version 0.0.7; fixtures TIR-01 to TIR-49 re-baselined and TIR-N01 to TIR-N32 under the 0.0.7 version tuple (new TIR-45 to TIR-49 and TIR-N29 to TIR-N32). | THEMIS-TIR-SCHEMA-001 |
| 0.0.8 | 31 December 2026 | Additive MINOR extension carrying the V1 language prerequisites of BP-Q-11 into canonical TIR: nine primitive instruction kinds (`text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat`, `int_bitwise` with closed `op` set `xor`, `and`, `or`, `not`, `shl`, `shr` over 64-bit two's-complement wrapping patterns and a modulo-64 shift count; 47 instruction kinds) typed by the new §1.6.4; the optional metadata field `recursion_budget` `{limit, source}` for the recursion depth budget of [THEMIS-LANG-LDS-001 §4.6] with the depth-exhaustion `resource_quota`/`panic_record` runtime check rule; canonical form version 0.0.8; fixtures TIR-01 to TIR-49 re-baselined and TIR-N01 to TIR-N32 under the 0.0.8 version tuple; the grammar artifact is unchanged. | THEMIS-TIR-SCHEMA-001 |
| 0.0.9 | 1 January 2027 | Additive MINOR extension for the V1.1/V1.2 closure prerequisites (WP-27): optional `requires` right list on a `grant` capability argument (schema 0.0.8+ reader compatibility window `0.0.7`/`0.0.8`/`0.0.9`); six new instruction kinds `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect` and `byte_text` (53 instruction kinds); `fn` values and indirect calls; canonical form version 0.0.9; all 49 positive fixtures and 32 negative fixtures re-baselined under the 0.0.9 tuple with `expected-tir-hashes.json` recomputed; grammar v1.2 `requires` annotation and LDS section 4.5/8.2 recorded. | THEMIS-TIR-SCHEMA-001 |
| 0.0.10 | 2 January 2027 | Additive MINOR extension for the module-import prototype (stages 2b/2c/3a): optional `module.imports` provider contract table (`module_id`, `interface_hash` `jcs-rfc8785-1`/`sha-256`, `abi_profile_version`, sorted `exports` of kind `fn`/`const`/`capability`/`record`/`enum`); optional external `module_id` on named `enum`/`record`/`capability` types resolving to an import contract; `dispatch_external` instruction (54 instruction kinds); compatibility window `0.0.7`-`0.0.10` with 0.0.10-only constructs rejected in older tuples; V1 no-import emission stays `0.0.9` with the frozen TIR-01 to TIR-49 and TIR-N01 to TIR-N32 bytes/digests unchanged; new external-reference fixtures TIR-EXT-01 (positive) and TIR-EXT-N01 to TIR-EXT-N14 (negative) under the 0.0.10 tuple with `expected-tir-hashes.json` updated; documented per-module TIR/separate limits (materialized imported declarations, no emitted external `module_id` types, external enum layout `LLVM-E-ABI`, bounded export surface, opt-in `--separate`, merged default). | THEMIS-TIR-SCHEMA-001 |
