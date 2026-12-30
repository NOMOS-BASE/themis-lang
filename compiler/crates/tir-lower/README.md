# themis-tir-lower

`themis-tir-lower` lowers a checked THEMIS module (source -> parser -> type
checker typed model) to a TIR v0.0.6 document. It never re-checks types and
never re-parses the typed model; all lowering reads public fields of the
`themis_typeck` typed model. The document is validated with
`themis_tir::validate_document` and hashed with `themis_tir::tir_hash_record`.

## Pipeline

1. `lower_source(file, source, source_revision)` parses the source with
   `themis_parser::parse_module`. Parse failure returns the parser diagnostics
   and no TIR.
2. `themis_typeck::check_module_typed(module)` runs the type checker. When the
   check fails, the checker diagnostics are returned verbatim and `tir` is
   `None`.
3. The typed model is lowered deterministically to a TIR document.
4. `validate_document` must accept the document. Failure is an internal error
   (exit code 2 in the CLI, no document printed).
5. `canonical_json` produces `tir_json` and `tir_hash_record` produces the
   digest record.

`lower_module(module)` has no source bytes; its default `source_revision` is
`sha256:` + sha256 of `themis_parser::canonical_text(module)` bytes.
`lower_source` uses the exact source bytes when no revision is supplied.

`--profile FILE` is accepted by the CLI and `lower_source_with_profile`. The
typed-model API of `themis-typeck` only checks with the default build profile,
so with a profile the checker is also run via `check_sources_with_profile` for
diagnostics, budgets, caps and specialization metadata; both checks must pass
and the typed model from the default-profile check supplies functions and
declarations. A profile parse error is reported as a usage error (exit 2).

## Document envelope

| Field | Value |
|---|---|
| `tir_schema_version` | `"0.0.6"` |
| `canonical_form_version` | `"0.0.6"` |
| `source_revision` | `--source-revision S` when given (non-empty), otherwise `sha256:` + sha256 hex of the source bytes |
| `module` | schema 0.0.6 module object |

## Module

- `module_id`, `generation_id`, `module_name`, `aliasing` come from the typed
  module (`module_id` is the decoded string literal).
- `export_table.schema_version` is `"0.0.6"`; `export_table.exports` entries come
  from source-order `export` declarations (`version` parsed as an integer).
  `fn` exports carry the function signature.
- `declarations` are emitted in source order. An `export` declaration emits the
  inner declaration (`fn`, `capability` or `const`) in its source position plus
  one export table entry. An `impl` declaration is followed by one `fn`
  declaration for each impl method. Every function has exactly one `fn`
  declaration.
- `metadata.compile_time_budgets` and `metadata.monomorphization_caps` are the
  limit/source records from the typed model (build profile overrides included).
- `metadata.specializations`: each T4 specialization entry (`symbol_id`,
  language type arguments) is converted to TIR type objects and its identity is
  recomputed with the TIR schema 1.10 canonical type text
  (`<symbol_id>[<arg>,...]`). The array is sorted strictly ascending by
  identity. Calls to generic functions use the same identity string.
- `functions` are in source order: module `fn`, exported `fn`, then impl methods
  as they appear in the source. Function ids are `f0`, `f1`, ... in that order.

## Symbol IDs

Every declaration and function carries the parser symbol scheme
`<module_id>/<kind>#<ordinal>` taken from the typed model, which in turn comes
from `themis_parser::collect_symbols`. Exported declarations keep the symbol id
of their inner declaration.

## IDs and deterministic creation order

- Function ids: `f0..` in function source order (exported functions and impl
  methods included).
- Value ids are per function: arguments are `v0..v{params-1}` in parameter
  order; every later value id is allocated in instruction creation order during
  the deterministic walk.
- Instruction ids: one new id per instruction, in lowering walk order.
- Block ids `b0..` and region ids `r0..` are allocated when the block/region is
  created. `r0`/`b0` are always the `function_body` region and the entry block.
- An `if` expression reserves `then`, `else`, `join` blocks in that order
  before lowering either branch; the join block parameter id is allocated after
  both branch expressions have been lowered.
- A `match` expression reserves one arm block per arm in arm order and then the
  join block; payload binding instructions run at the start of each arm block;
  the join parameter id is allocated after all arm bodies have been lowered.
- `scope`/`region` regions create their first block, then all blocks created
  while lowering the body belong to that region; a continuation block in the
  enclosing region follows the body.
- Dead statements after a terminator start a new block in the current region
  (its terminator is filled with `unreachable` if nothing follows).

## Type mapping

`Int` -> `i64`, `Float` -> `f64`, `Bool` -> `bool`, `Text` -> `text`,
`Bytes` -> `bytes`, `Unit` -> `unit`, `Allocator` -> `allocator`, structural
`record` -> record type, nominal `enum` -> enum type, `tuple`, `array`,
`slice`, `linear`, `atomic`, `borrow`, `fn`, `param` map one-to-one to the
v0.0.6 type objects. Unresolved fresh variables or error types fail lowering.

Record alias rule: when an AST type annotation is a named record type and the
type checker recorded a concrete record instantiation at that span, the emitted
variant carries both `name` and `args` (empty `args` for non-generic records)
alongside the structural `fields`; the annotation is paired recursively through
tuples, arrays, slices, linear/atomic wrappers, borrow targets, fn params/result
and enum arguments, and through inline `record { ... }` fields matched by name.
The same annotation pairing is used for function `signature.params`,
`signature.result`, `arguments[].type`, record declaration fields, enum variant
payloads, trait method signatures, impl `for_type`, const declaration types and
annotated `let` instruction types. Inferred positions stay structural (no alias),
and generic record aliases whose arguments still contain a `Ty::Param` have no
recorded instantiation, so they fall back to structural `fields`.

`arguments[]` entries are `{id, name, type}` plus an optional `modifier` when
the parameter carries one: `move`, `allocator` or `grant` (plain parameters
omit the key). `name` is the source parameter name from the typed model;
duplicate parameter names are an internal lowering error. Structural
declaration/function/AST alignment is checked before lowering and any count,
span or name mismatch is an internal error rather than a guess.

Trait method signatures carry named parameters: `signature.params` is an array
of `{name, type}` objects in source order (the name comes from the typed trait
method). Impl method `functions[].generic_params` contains the method's own
generic parameters only (empty for a plain impl method); the impl generic
parameters live on the `impl` declaration and are in scope for the referenced
methods per schema section 1.4.1. One `impl` declaration emits its
`generic_params`, its method fn declarations, and then the matching functions
with their own `generic_params` only.

## CFG shapes

| Construct | Lowering shape |
|---|---|
| `let x: T = e` | lower `e`, then `let` instruction `{name: x, type: T, value}`; `T` uses the AST annotation when present, otherwise structural; binding map `x -> result` |
| assignment `x = e` | lower `e`, then `let` instruction with name `x` (SSA rename of the display name; schema 0.0.6 has no assign instruction) |
| statement expression | lower the expression; the value is discarded; bare local references emit no instruction |
| `ret e` | lower `e`; current block terminator `return {value}` |
| `if c then a else b` | lower `c`; current block terminator `cond_br` to two fresh blocks; each branch lowers into its block and ends with `br join [value]`; one join block with one parameter receiving the branch result; result value is the join parameter |
| `match s { arms }` | lower `s`; current block terminator `switch {scrutinee: s, arms}`; one block per arm; variant arm -> `variant_payload` instructions at the start of the arm block for each payload position, with `name` present only when that payload sub-pattern is a local binder (`stop(n)` names `n`, `stop(_)` omits `name`); literal arms use `int`/`text`/`bool` switch arms; `_` -> `wildcard`; binding ident -> `ident`; record pattern -> `record` arm `{record_name, fields:[{name, pattern}], target, args}` with recursive nested patterns (`wildcard`/`ident`/`int`/`text`/`bool`/`variant`/`record`). Record binders emit `scrutinee_field {scrutinee, path, type}` with the full path from the record root (nested records accumulate the path; a record inside a variant payload restarts at the payload value), and a nested variant emits `scrutinee_field` for the field value then `variant_payload` on it; no `field` instruction is emitted for record patterns. Each arm ends with `br join [value]`; one join block with one parameter. Type checking guarantees exhaustiveness, so `default` is never emitted |
| `scope NAME do body end` | new region kind `scope` whose first block carries `scope_name: NAME`; current block `br`s to it; body lowered in the region; a continuation block in the enclosing region follows |
| `region NAME alloc ALLOC do body end` | `region_alloc` instruction `{region: NAME, allocator: ALLOC, type: unit}` in the current block, then a new region kind `region_alloc` with `name`/`allocator` and first block; current block `br`s to it; body lowered in the region; continuation block in the enclosing region follows |
| `load "path"` / `unload NAME` | `unsupported_construct` instruction: `construct: "load"` with `source_text` = `load "` + decoded path + `"`, or `construct: "unload"` with `source_text` = `unload ` + identifier; type `unit`. These two constructs are the only users of the marker |
| block without a natural terminator | `unreachable` |

Match pattern literals: a zero-payload enum variant written as an ident pattern
becomes a `variant` arm with `payload_count: 0`.

Nested payload patterns inside a `record` arm bind recursively; literal
subpatterns are checked by the type checker and are not re-tested at runtime.
Top-level variant arms only carry `payload_count`, so a record subpattern or
nested variant subpattern inside a top-level variant arm is rejected with an
internal error (see limitations). An irrefutable record arm may be followed by
trailing arms; schema 0.0.6 allows them and lowering emits every arm as written.

## Expression shapes

`Int`/`Float`/`Text`/`Bool`/`Unit` -> `const`; `Ident` local -> its SSA value;
const -> `const_ref`; zero-payload variant -> `variant`; binop -> `binop`;
`not` -> `unary`; `move` -> `move`; `borrow` -> `borrow`;
`atomic e` -> `atomic`; tuple -> `tuple`; record literal -> `record_literal`
(fields emitted in declared record field order); array literal ->
`array_literal`; `field` -> `field`; load/store/cas -> `load_atomic` /
`store_atomic` / `cas` with the tier (`seq` or `relaxed`); call -> `call`
(function id for non-generic functions, specialization identity for generic
functions) or `variant` (variant construction); `dispatch` -> `dispatch`.

## Stage B constructs (schema 0.0.6)

| Source construct | TIR node / field |
|---|---|
| `Result <T, E>`, `Option <T>` | type kinds `result {ok,error}` / `option {element}`; `capability NAME` -> `capability {name}`, `Region` -> `region`, `Arena` -> `arena` |
| `ok(x)`, `err(e)`, `some(x)`, `none` | instructions `ok`/`err`/`some` `{value}` and `none`; type is the carrier type |
| `e propagate` | `propagate {operand, conversion_relation_id, type}`; Result uses the declared Convert relation; Option has no error payload, so lowering synthesizes the deterministic identity relation `rel_option_<tir-type-text>` in `module.conversion_relations` |
| `convert_to T (e)` | `convert {operand, conversion_relation_id, type: T}` |
| `panic CLASS e` | `panic {class, operand, termination, runtime_check_id, path_id}` + one `module.runtime_checks` record (`check_kind` `resource_quota` for `resource_exhaustion`, `external_condition` otherwise) + `functions[].runtime_check_ids` |
| `capability NAME CLASS`, `grant NAME at boundary B [audit]` | capability declaration `{class}` (optional), grant declaration `{audit: true}` when present |
| `attenuate PARENT { rights }` | `capability_derive {parent, capability, rights, type}` |
| `grant`-modifier capability argument | `capability_grant {capability, boundary}` at function entry (boundary from the matching module grant, `entry` fallback) |
| `region R alloc A do` / `arena R alloc A do` | region kind `region_alloc`/`arena` with `name`/`allocator`; `region_alloc {region, allocator}` instruction only for `region_alloc` |
| `alloc A T` | `alloc {allocator, region, type}`; allocator must match the enclosing region allocator |
| `scope S POLICY timeout N UNIT cancel TOK do ... join end` | region kind `scope` with `policy`/`timeout`/`cancel_token` and `scope_name` on its first block; `scope_join {scope}` before the continuation branch |
| `scope S do ... end` legacy | region kind `scope` with the default `fail_fast`, `timeout 1 milliseconds`, `cancel_token = S` and no `scope_join`, printed back as the legacy form |
| `task T do ... end` | region kind `task` with `name`/`parent_scope`; `task_spawn {task}` before the branch and `task_join {task}` in the continuation |
| `checkpoint TOK` | `cancel {token, path_id}` with `path_id` `p.<fn>.<block>.checkpoint<k>` |
| `atomic seq|relaxed ...` | `load_atomic`/`store_atomic`/`cas` `{tier, ...}`; the printer keeps the legacy `load TIER place` spelling so the existing corpus fixtures round-trip |
| `effects E, ...`, named lifetimes, modifiers | `functions[].effects`, `lifetime_params`, `arguments[].modifier` (`move`/`allocator`/`grant`/`region`/`cancel`) |
| `module ... termination abort|unwind` | `module.termination` (absent when the clause is absent) |
| `low_level do ... end` | `module.low_level: true`; the typed declaration stream skips the block marker and the printer emits an empty `low_level do end` block after the declarations (TIR 0.0.6 carries only the boolean, so inner item positions are not recoverable; the checker does not type inner items either) |
| `module` coverage | `functions[].coverage` carries the typed `effects`/`capabilities` markers and the optional `obligations` marker; region coverage stays `{effects: "incomplete", capabilities: "incomplete"}` |

`Result`/`Option` match patterns are not representable in TIR 0.0.6 (the switch `variant`
pattern requires an enum scrutinee and the schema has no result/option pattern kind), so
lowering a `match` on a `Result`/`Option` fails with an explicit internal error; use
`propagate` or `convert_to`. `switch` arms carry `failure_path` when the typed arm has a
D-16 failure record, but the typed model only records failure paths for failure branches of
Result/Option matches, which this same limitation blocks from lowering.

## Deliberate limitations (v0.0.6 schema)

- Region coverage is `{effects: "incomplete", capabilities: "incomplete"}`; function
  coverage uses the typed markers. `low_level` inner items are not represented.
- Field-path assignment (`base.field = e`) is lowered as a `let` rename of the
  base binding name because v0.0.6 has no place-store instruction.
- First-class function references and indirect calls have no v0.0.6
  instruction and fail with an internal lowering error.
- `dispatch` requires the callee to be an exported non-generic function, as
  required by the TIR validator.
- Equality `binop` on `Bytes`/`Unit` is accepted by the type checker but absent
  from the TIR `binop` closed set, so it fails with an internal lowering error.
- A module without any function cannot satisfy `module.functions` non-empty.
- Inferred types (including `let` without an annotation and record literal
  expression types) are structural and carry no record alias.
- A record subpattern or nested variant subpattern inside a top-level variant
  arm is rejected with an internal error because a top-level variant arm only
  carries `payload_count`, not recursive payload patterns.
- `switch` `default` edges are not emitted by lowering; the printer renders an
  existing `default` as `_`, which cannot reproduce the original default edge.
- Const declarations can only carry scalar types per TIR 0.0.6, so a record
  alias annotation on a `const` fails validation even though the annotation is
  threaded into the lowered const type.

## Printer (TIR -> ANS)

`themis-print [FILE|-]` reads a canonical TIR v0.0.6 JSON document from `FILE`
or stdin (`-`), parses it with `themis_tir::parse_json_strict`, validates it
with `themis_tir::validate_document`, and prints canonical ANS source to stdout.

- Exit 0: the document is valid and printable; stdout is canonical ANS source
  ending with exactly one LF.
- Exit 1: invalid JSON, invalid TIR document, or an unprintable/unreconstructable
  document; stderr is `themis-print: <message>` and stdout is empty.
- Exit 2: usage error (missing/extra argument, unknown option) or unreadable
  input file; stderr has the message and the usage line.
- `-h` / `--help` prints `usage: themis-print [FILE|-]` and exits 0.

The library API is `themis_tir_lower::tir_to_ans(&Value) -> Result<String, String>`.
It validates the document, reconstructs the source, checks that the result
parses, and returns `themis_parser::canonical_text` of the parsed module (so
`canonical_text(&parse_module(printed)) == printed`). Every reconstruction
failure after validation starts with `unrecognized TIR shape: `; invalid
documents return an `invalid TIR document ...` error from validation first.

Reconstruction inverts the shapes documented above:

- Module header from `module_name`, `module_id`, `generation_id`, `aliasing`.
- Declarations in document order: `record`, `enum`, `trait`, `impl` (with the
  following method `fn` declarations grouped into its body), `capability`,
  `grant`, `const`, `fn`. Export table entries wrap the matching `fn`,
  `capability`, or `const` declaration as `export version N ...`; export table
  order must match declaration order.
- Declarations: trait method signatures print each named parameter as
  `name: type` in source order (the name is validated as an identifier and
  duplicates within one method are rejected); an `impl` header prints the impl
  `generic_params`, while each method function header prints only the method's
  own `generic_params` (no duplicated impl parameters).
- Functions: parameters come from `arguments[].name` (validated identifiers;
  duplicate or missing names are hard errors); a present `arguments[].modifier`
  must be `move`, `allocator` or `grant` and is printed before the parameter
  name; `let` instructions become
  `let name: T = expr` statements (or
  `let mut name: T = expr` when the same name is bound more than once in the
  function, i.e. reassigned; a repeated binding of the same name in the same
  scope, or a type-preserving binding used by the enclosing region, becomes
  `name = expr`); `const`,
  `binop`, `unary`, `call`, `dispatch`, `field`, `tuple`, `record_literal`,
  `array_literal`, `variant`, `const_ref`, `borrow`, `atomic`, `move`,
  `load_atomic`, `store_atomic`, and `cas` become expressions inlined at their
  use sites; `cond_br` becomes `if cond then a else b`; `switch` becomes
  `match scrutinee { pat -> body, ... }` (variant arms print their
  `payload_count` positions using `variant_payload.name` for named binders and
  `_` for unnamed or absent instructions, literal arms print literals,
  `wildcard` prints `_`, `ident` prints its name, `record` arms print
  `record_name { f: p, ... }` with recursive nested patterns and binders read
  from `scrutinee_field` by `(scrutinee, path)` and from `variant_payload` by
  `(value, variant, index)`, and `default` prints `_` only when no catch-all
  arm exists); record alias types print as `name` or `name<args>` and
  structural records as `record { ... }`; `scope` and `region_alloc` regions become `scope NAME do ... end`
  and `region NAME alloc ALLOC do ... end`; `unsupported_construct` emits its
  `source_text` as a statement. The join block parameter of an `if`/`match` is
  replaced by the structured expression at its use site. Parentheses are
  emitted only where precedence requires them (binary operator precedence
  `or` < `and` < comparison < `add`/`sub` < `mul`/`div`/`rem` < unary <
  field/call < atom), so a canonical input without redundant parentheses
  round-trips byte-identically.
- Synthesized names: none. Trait method parameter names come from
  `signature.params[].name`, function parameters come from `arguments[].name`,
  and record and variant payload binders come from the pattern binder names and
  `variant_payload.name`. Let names come from the TIR `let` instruction names;
  match `ident` binder names come from the switch arm value.

Round-trip guarantee: for a document produced by `themis-tir-lower`, printing
it and re-lowering the printed source with the same `source_revision` yields
byte-identical `tir_json`, the same `tir_hash` digest and the same declaration
and function symbol ids. The type checker accepts the printed source.
Build-profile budget/cap metadata is not present in ANS source, so a document
lowered with a non-default profile must be re-lowered with the same profile.
For a canonical source with no redundant parentheses or unnecessary
`let mut`, `tir_to_ans` is the identity on canonical text.

Deliberate limitations:

- Record alias printing depends on the `name`/`args` fields; a structural record
  type without them prints as `record { ... }`, and inferred types are
  structural.
- A record subpattern or nested variant subpattern inside a top-level variant
  arm, and missing or duplicate binding instructions in a record/variant arm,
  are rejected with an error rather than guessed.
- Blocks ending in `unreachable` that carry instructions, dead/unvisited blocks,
  reports of `loop_body`/`branch` regions, and `control-flow` shapes not listed
  above are rejected with an error; an empty trailing continuation block after a
  `scope`/`region` whose body already returned is printed as an empty tail.
- Field-path assignment (`base.field = e`) lowers to a type-changing `let`; the
  printer rejects it because no valid canonical ANS assignment reproduces that
  shape.
- Matches containing a `default` edge are printed with `_`, which cannot
  reproduce the original `default` edge; lowering never emits `default`.
- Comments are not stored in TIR and are not preserved. Function parameter
  names and modifiers, trait method parameter names, `let mut` and match binder
  names are preserved.
- A document without any functions, with non-`tree_borrows` aliasing, or with
  export table ordering inconsistent with declarations is rejected.
- Public functions without a matching export entry are rejected (including
  fixtures TIR-29 to TIR-32, whose export table is empty).
