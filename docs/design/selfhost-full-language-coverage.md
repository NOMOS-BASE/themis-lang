# Self-hosted compiler: full-language coverage matrix and staged plan

**Status:** Coverage record after R1-R4, R5 post-V1 parse/TIR subset and R6.0-R6.7 checker acceptance, published in THEMIS-SELFHOST-001 version 0.8.0 (R1-R4 were 0.4.0 working records; R6.7 is published in 0.8.0). The R6 selfhost checker passes the 81/81 bounded acceptance corpus on stage1 and stage2, including R6.7 exact parity on the marked 19-fixture subset and multi-module span parity (see §11A-§11D). Current S38 Patch A clean records: canonical 447/447 at `8536f7a4` (`RESULTS` `27b7f361`), workspace 16/16 at `400394e4` (`RESULTS` `c06713de`) and corpus 340/340 at `3fe125aa` (`RESULTS` `0afbae6f`); the pre-Patch-A 0.7.0 records (canonical `9830f5c`/`6c64aa8`, workspace `6c64aa8`/`1daf7a2`, corpus `1daf7a2`/`20decc6`) remain history in §11D and the release notes. This is not a full V1 self-hosted compiler or a full borrow/lifetime/effect checker claim.
**Date:** 2 January 2027
**Baseline:** the SB-0.1 compiler in [`selfhost/compiler.themis`](../../selfhost/compiler.themis)
(105/105 checks on the 9-program SB-0.1 corpus). R1 added the first full-language corpus; R2 adds
const, field assignment, panic, effect lists, arena/alloc, let inference, tuple/array constructors
and more corpus/negatives; R3 adds capabilities/grants/attenuation, conversion relations with
propagate/convert_to, move/borrow/linear/atomic/slice/Region types and operations, fn values/
call_indirect, simple scope regions and the module termination clause; bounded R4 adds
`export const`, `low_level` blocks/module flags and `dispatch`, with `load`/`unload` TIR
markers (native backend does not execute them); see the R1-R4 landing records below and the
R4/R5/R6 plan in section 12.
**Authority for "full V1 language":** `spec/language/themis-language-design-spec.md` section 19.1
(DR-LDS-O14 closed V1 supported subset), `spec/grammar/themis-grammar-v1.ebnf` (grammar v1.3,
including the post-V1 syntax surface), `spec/tir/themis-tir-schema.md` (TIR 0.0.9) and
`spec/architecture/themis-architecture-spec.md` section 6.1/18.
**Stage0 stays:** Rust `themis-lower` / `themis-build` / `tir-check` / LLVM / host runtime remain
the trusted seed and the backend; this record tracks only the Themis-authored front end and its
corpus. Self-compilation keeps working by writing all new compiler code inside the current SB-0.1
fragment until a richer fragment can itself be self-compiled.
**Related records:** [selfhost bootstrap design](selfhost-bootstrap.md),
[THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md),
[tests/selfhost/RESULTS.md](../../tests/selfhost/RESULTS.md) and
[tests/selfhost/corpus/RESULTS.md](../../tests/selfhost/corpus/RESULTS.md).

Status legend: **yes** = implemented and exercised by tests; **partial** = implemented for a
declared fragment, gap stated; **no** = rejected or not implemented; **blocked** = stage0
lowering/typeck/backend cannot currently accept or execute it, so selfhost support would be
TIR-only or impossible until stage0 changes (out of this task's write scope).

## 0. Baseline snapshot (SB-0.1, before R1)

`selfhost/compiler.themis` is a single Themis module (SB-0.1) exporting
`compile_program(Text, Allocator) -> Text`, wrapped by the C I/O shim `selfhost/launcher.c`.
SB-0.1 supports: module header with fixed generation/aliasing; `record` declarations; `fn` with
`Int/Bool/Text/Unit/Allocator/Option<Int|Text>` and record types; `allocator` parameter modifier;
`effects none|memory_mutate`; `let`/`let mut`/whole-variable assignment/`ret`/terminal `region`;
Int/Bool/Text/Unit literals; identifiers; parentheses; `not`; `or`/`and`; one comparison;
`add/sub/mul/div/rem`; calls; `if`; Option-only `match some/none`; record literals/field access;
`text_len/text_byte_at/text_slice/text_concat/byte_text/int_and/or/xor/shl/shr/not`; `//`
comments; `u{HEX}` string escapes. TIR is canonical 0.0.9 and passes `tir-check`; stage1 and
stage2 TIR for the compiler source are byte-identical. No type/borrow checker; syntax errors use
`ERROR: <msg> at <offset>`, not registered diagnostics.

## 1. Module, items and declarations

| Construct | Source | Status after R3 | Evidence and remaining work | Stage0 notes |
|---|---|---|---|---|
| `module NAME id "ID" generation N aliasing tree_borrows do ... end` | grammar `module_decl` | yes | keep; test module ids | stage0 accepts only tree_borrows aliasing |
| `termination abort` | `termination_clause` | yes (R3) | module header `termination abort` emitted as module `termination`; tested `termination_clause`. | `unwind` is rejected by native backend (`LLVM-E-UNSUPPORTED`) |
| `termination unwind` | same | partial (R3) | parsed/emitted as module `termination: unwind`; native backend still rejects unwind (`LLVM-E-UNSUPPORTED`), so TIR-only. | backend rejects |
| `fn` (private) | `fn_decl` | yes (R1/R2/R3) | general types, effect lists, record/capability/linear/borrow/atomic/fn params; R2 multi-effect lists/const refs/tuple-array expressions; R3 lifetime params `[region r]`, `move`/`grant` modifiers, capability coverage. Params remain value/record/allocator/capability; no effect polymorphism. |  |
| `export version N fn` | `export_decl` | yes | version 1 only; exports verified by tests/selfhost corpus. | version other than 1 rejected by stage0 typeck |
| `export version N const` | `export_decl` | yes (R4) | exported const declaration + export_table entry kind const (symbol `<module>/const#N`); tested `export_const` (45); wrong type rejected (`bad_export_const_type`). |  |
| `export version N capability` | `export_decl` | yes (R3/R4) | `export version 1 capability NAME [class]` emits capability declaration and export_table entry kind capability; `parse_export` skips whitespace before the keyword (R4 fix); executed runtime grant via `capability_runtime_lib` and `capability_audit`. | entry grants metadata not emitted |
| `record` | `record_decl` | yes (R1) | record declarations without generics/lifetimes; field assignment R2 single-level. |  |
| `enum` + variants with payload types | `enum_decl` | yes (R1) | enum declaration, symbol `enum#N`, enum type, variant constructors, `variant` instruction, `variant_payload` binders in match. | stage0 builds/runs enums with payload |
| `const NAME: type = expr budget N` | `const_decl` | yes (R2, bounded) | bounded const evaluator: Int/Bool/Text literals; `not`/`and`/`or`; i64 add/sub/mul/div/rem; i64 comparisons; text/bool eq/ne; parentheses. Emits declaration (`<module>/const#N`, value JSON) and `const_ref`; const names usable as expressions. Float const expressions rejected (stage0 also rejects them). | stage0 evaluates and emits `const_ref`; native builds/runs |
| `low_level do ... end` (low-level module items) | `low_level_decl` | partial (R4) | `low_level do fn ... end end` emits module `low_level:true` and function `low_level:true` with `sym.low_level.<name>` symbols and incomplete coverage; low-level functions are not callable from normal code (stage0 boundary); tested `low_level` (42). | stage0 supports low_level TIR |
| `capability NAME CLASS?` | `capability_decl` | yes (R3) | capability declarations with closed class set (`filesystem/network/process_control/ffi/device`), optional class, export capability, symbol `<module>/capability#N`, capability table; tested `capability_grant`. | stdlib modules use capabilities |
| `grant NAME at boundary B audit?` | `grant_decl` | partial (R3/R4) | grant declaration emitted with declared `boundary` and `audit:true` when audited; grant parameters emit `capability_grant` using the declared grant boundary and `requires` rights; exported capability + runtime grant path exercised by `capability_runtime_lib` (C driver `probe` 42) and `capability_audit` (`edge` boundary, audited `process_control`, TIR-valid). Module `entry_grants` metadata is not emitted (stage0 uses export_table); general grant/attenuable semantics remain R6 gaps. | stage0 supports; exported capability/grant runtime verified |
| `trait NAME do ... end` signatures | `trait_decl` | no (planned R4) | parse; TIR trait declaration; checking boundary. | typeck/coherence stays stage0-owned |
| `impl [special] [generics] Trait for Type do ... end` | `impl_decl` | no (planned R4) | parse; TIR impl methods; monomorphization needed for call selection. |  |
| `effect NAME do ... end` (post-V1) | `effect_decl` | no (planned R5) | syntax only; TIR/lowering unsupported in stage0 for user effects. | post-V1 extension, not V1 |
| `dependent fn` (post-V1) | `fn_decl` | no (planned R5) | parse marker; lowering unsupported. | out of V1 |
| `dependent` array size IDENT (post-V1) | `array_type` | no (planned R5) | parse alias only. | out of V1 |
| `refine T where expr` (post-V1) | `type` | no (planned R5) | parse; stage0 lowering likely rejects. | out of V1 |
| `secret T` / `declassify` (post-V1) | `type`/`unary` | no (planned R5) | parse; stage0 lowering likely rejects. | out of V1 |
| `handler`/`perform`/`resume` (post-V1) | atoms | no (planned R5) | out of V1; separate post runtime. | out of V1 |
| `detached task` (post-V1) | stmt | no (planned R5) | parse; not V1. | out of V1 |
| `impl special` (post-V1) | `impl_decl` | no (planned R5) | parse; out of V1. | out of V1 |

## 2. Types

| Construct | Source | Status after R3 | Evidence and remaining work | Stage0 notes |
|---|---|---|---|---|
| `Int` | base | yes | keep | i64 |
| `Bool` | base | yes | keep |  |
| `Text` | base | yes | keep |  |
| `Unit` | base | yes | keep |  |
| `Allocator` | base | yes | keep |  |
| `Float` | base | yes (R1) | parse, f64 const literal, f64 binops/comparisons | stage0 builds/runs Float (probe) |
| `Bytes` | base | yes (R1) | type + bytes builtins + `bytes_eq` | stage0 builds library (probe) |
| `Region` | base | partial (R3) | type JSON `{"kind":"region"}`; region lifetime params `[region r]` are emitted; no Region values or selfhost region checks. |  |
| `Result<O,E>` | base generic | yes (R1) | `res(O)(E)` code; ok/err constructors; ok/err match. | stage0 builds/runs Result |
| `Option<T>` | base generic | yes (R1) | general `opt(T)` for any element type (old exact Int/Text path retained for SB-0.1 projection). | general `opt(T)`; any element type |
| named record | IDENT | yes | named record types; fields must be given in declaration order in record literals. |  |
| named enum | IDENT | yes (R1) | code `enum:NAME`; enum type JSON. |  |
| `tuple_type` `(T,T,...)` | base | partial (R1/R2) | tuple type `(T,T)` and literal `(a,b)` emit `tuple`; no tuple destructuring/pattern (stage0 grammar rejects) and no element-read instruction. | tuple TIR type/instruction |
| `record { ... }` anonymous | base | no (planned R4) | parse/TIR structural record. | rare |
| `array T N` | base | partial (R1/R2) | type `arr(T)(N)`; `array(...)` literal emits `array_literal` with element type and fixed size, size mismatch rejected; no index/read instruction exists in TIR/V1, so elements cannot be read. | array TIR literal supported natively; elements not readable |
| `array T IDENT` dependent (post-V1) | base | no (planned R5) | parse only. | out of V1 |
| `slice T` | base | partial (R3) | type code/JSON `{"element":T,"kind":"slice"}`; no slice operations or borrow checks. |  |
| `linear T` | type prefix | partial (R3) | type code/JSON `{"element":T,"kind":"linear"}` and `move`; linearity checks stay stage0. |  |
| `atomic T` | type prefix | yes (R3) | type code/JSON, `atomic(expr)`, `load`/`store`/`cas` TIR; tested `atomic_ops` (42). |  |
| `borrow r [mut] T` | type | partial (R3) | type code/JSON with region/mutability and target; `borrow r [mut] e` expression; lifetime params emitted; borrow checker stays stage0. |  |
| `fn (T) -> T` | type | partial (R3) | fn type code/JSON, function identifiers emit `fn_ref`, fn-typed parameters emit `call_indirect`; tested `fn_values` (42). No closures or effect annotations on fn types. | stage0 backend supports fn_ref/call_indirect |
| `capability NAME` | type | yes (R3) | type JSON `{"kind":"capability","name":"NAME"}`; plain/move/grant params and `attenuate`; tested `capability_grant`. |  |
| `Result`/`Option` propagation types | — | partial (R3) | conversion relations declared by the minimal Convert trait/impl subset; `propagate`/`convert_to` emit conversion instructions; identity relations execute natively (`conversion_identity` 42); non-identity relations emit TIR but the LLVM backend rejects them (`LLVM-E-CONVERT-UNSUPPORTED`). |  |
| `secret T`, `refine`, dependent fn (post-V1) | type | no (planned R5) | parse only. | out of V1 |

## 3. Statements

| Construct | Source | Status after R3 | Evidence and remaining work | Stage0 notes |
|---|---|---|---|---|
| `let name: T = e` | `let_stmt` | partial (R2) | annotation optional: unannotated `let` infers from the expression type; an expression without an inferred type is rejected (`TYP: cannot infer let type`). `if` without expected type infers from the then branch. `let mut` works; unannotated `let mut` not covered by a corpus test. | stage0 infers unannotated lets |
| `let mut name: T = e` | `let_stmt` | yes | mutable binding; assignment (whole variable and single-level field) supported. |  |
| `name = e` (whole variable) | `assign_stmt` | yes | whole-variable assignment. |  |
| `obj.field = e` | `assign_stmt` lvalue | partial (R2, single-level) | record rebuild: read field, emit `record_literal`, rebind base. Single-level record paths only; nested paths are rejected by the selfhost front end. Tested: `field_assign` exit 13 (`bump` + local record mutation). | stage0 fixed in 22e55cb (recursive field rebuild); selfhost single-level |
| `ret e` | `ret_stmt` | yes | return with expected type; main/export semantics via stage0. |  |
| `region r alloc a do ... end` | `region_stmt` | yes | generalise allocator name R2; multiple/non-terminal regions R2 | native region/arena supported |
| `arena r alloc a do ... end` | `arena_stmt` | partial (R2) | parses as region `kind: arena`, allocator `heap` only; `tests/selfhost/corpus/arena_alloc_lib.themis` builds/runs via library export + C driver (`probe` 42). | backend supports arena destroy |
| `scope NAME fail_fast | collect_all timeout N unit cancel TOKEN do task ... join end` | partial (R3) | simple `scope NAME do ... end` emits region kind `scope` (`fail_fast`, 1 ms timeout) and executes (`scope_region` 42); scope headers with tasks, cancel tokens, checkpoints or `join` are not supported. | verify stage0 native support for task_spawn/task_join |
| `task NAME do ... end` | `task_stmt` | no (R3 partial) | not implemented; task regions/task_spawn/task_join are not emitted. |  |
| `detached task` (post-V1) | stmt | no (planned R5) | parse; not V1. | out of V1 |
| `load "path"` | `load_stmt` | partial (R4) | emits `unsupported_construct` TIR construct `load` with `source_text` and unit type; TIR-checked only (native backend does not execute unsupported_construct). | backend rejects unsupported_construct |
| `unload NAME` | `unload_stmt` | partial (R4) | emits `unsupported_construct` TIR construct `unload` with `source_text` and unit type; TIR-checked only. | backend rejects unsupported_construct |
| `checkpoint TOKEN` | `checkpoint_stmt` | no (R3 partial) | not implemented; task/cancel scopes are not supported. |  |
| expression statement (e.g. `panic ...`, calls) | `expr_stmt` | yes (R2) | general expression statement: parse expression with expected `unit`; `panic`, calls and `if` statements supported. Tested: `panic_expr` exit 42. | panic probe via tests/errors |
| `move x`, `borrow r x`, `borrow r mut x` expressions | unary | partial (R3) | `move` and `borrow r [mut]` expressions emit move/borrow TIR; no selfhost ownership or borrow checking. |  |
| `declassify` (post-V1) | unary | no (planned R5) | parse only. | out of V1 |

## 4. Expressions and operators

| Construct | Source | Status after R3 | Evidence and remaining work | Stage0 notes |
|---|---|---|---|---|
| `INT` | atom | yes (R1) | `pattern_kind: int`, `value: N`. | native supported |
| `FLOAT` `d.d` | atom | yes (R1) | decimal `d.d` literal, f64 arithmetic/comparisons; f64 const JSON strings. | stage0 builds/runs |
| `STRING` | atom | partial (R1, TIR only) | `pattern_kind: text`; native backend rejects text switch arms, so executable tests avoid it. | blocked native |
| `true`, `false`, `unit` | atoms | yes | bool/unit literals. |  |
| `none` | atom | yes (R1) | with failure path + convert. | probe shape |
| `IDENT` | atom | yes (R1/R2) | locals/params, enum zero-payload variants, const refs (R2), record fields, nullary builtins. |  |
| `( expr )` | atom | yes (R1/R2) | parenthesized expression; tuple-aware in R2 (tuple literal when expected tuple type). |  |
| tuple literal `(a, b)` | atom | yes (R2 construction) | tuple type `(T,T)`, literal `(a, b)` emits `tuple`; no destructuring or element access (stage0 grammar/TIR limit). | no destructuring, so limited |
| record literal `{ f: e }` | atom | yes | fields must be declaration order; no spread; R2 field assignment uses record rebuild. |  |
| `array(e1, e2, ...)` | atom | yes (R2 construction) | `array T N` type; `array(...)` literal emits `array_literal` with `element_type`, `elements`, `size`; wrong count rejected (`TYP: array literal type or size mismatch`); no index/read instruction. | no index/read instruction |
| `if c then a else b` | atom | partial (R2) | expected type may be supplied (from annotation/parameter) or omitted: the then-branch type is used for the else branch and join block. `if` is also usable as an expression statement. |  |
| `match e { arms }` | atom | partial (R1/R2) | general matcher: wildcard, ident catch-all, INT, bool, STRING (TIR only), enum variants with payload binders/`_`, record fields, ok/err, some/none; err/none failure paths + conversion relation. Flat patterns only (no nested/literal subpatterns, no tuple patterns). | text match arms unsupported by native backend (TIR valid) |
| `not e` | unary | yes | unary not on Bool; also in const eval. |  |
| `move e` | unary | partial (R3) | emits `move` TIR (structural record type for named records); no ownership checking. |  |
| `borrow r [mut] e` | unary | partial (R3) | emits `borrow` TIR with region/mutability and target type; borrow checker stays stage0. |  |
| `e propagate` | postfix | partial (R3) | postfix propagate emits `propagate` with declared conversion relation and path id; identity relations execute; non-identity backend limitation; tested `conversion_identity`. | probe: ERR-CONVERSION-MISSING without relation |
| `.field` | postfix | yes | record fields; field assignment R2 (single-level). |  |
| `f(args)` | postfix | yes (R1/R2) | functions, builtins, constructors (`ok/err/some`, enum variants), tuple-aware parenthesized args. |  |
| `ok(e)`, `err(e)`, `some(e)` | call form | yes (R1) | result/option constructors with expected type. | TIR ok/err/some |
| OR / AND | binary | yes | Bool only; also const eval. |  |
| comparisons `eq ne lt le gt ge` | binary | yes (R1/R2) | Int/Text/Bool via binop; f64 comparisons; Bytes `eq/ne` emits `bytes_eq`; const evaluator supports i64 comparisons and text/bool eq/ne. |  |
| `add sub mul div rem` | binary | yes (R1/R2) | Int, f64 arithmetic, i64 const folding; i64 overflow checks only add/sub/mul. |  |
| `alloc IDENT type` | atom | yes (R2, heap) | `alloc heap T` inside arena/region: TIR `alloc` with `allocator: heap`, region name, type; tested by `arena_alloc_lib` (TIR + C driver export `probe` 42). Allocation region binding and non-heap allocators not supported. |  |
| `attenuate NAME { rights }` | atom | partial (R3/R4) | emits `capability_derive` with closed rights (`bad_capability_right` rejected; unbound parent rejected). Conservative `capability_revoke` policy (reviewer fix): auto-revoke only straight-line, non-composite, never-referenced derived handles at `ret` of primitive-returning functions; no revoke for composites (`composite_ret`), branch/scope-derived handles (`branch_derive`), moved/forwarded/accessed handles. Straight-line unused-handle revoke probe is TIR-valid; `capability_grant`/`composite_ret`/`branch_derive` execute 42 with no unsound revoke. Capability linearity checks are an R6 gap. |  |
| `convert_to TYPE (expr)` | atom | partial (R3) | emits `convert` with declared conversion relation; identity relations execute; non-identity backend limitation. |  |
| `panic CLASS expr` | atom | yes (R2) | panic expression/statement; closed classes invariant_violation/resource_exhaustion/explicit_abort; emits `panic` TIR and `external_condition` runtime check (`panic_record`, termination abort, program point); tested invariant_violation (`panic_expr` 42); stage0 native builds/runs dead-branch explicit_abort/resource_exhaustion probes. | backend supports panic |
| `atomic(expr)` | atom | yes (R3) | emits `atomic` instruction with atomic type; tested `atomic_ops`. |  |
| `atomic TIER load/store/cas place` | atom | yes (R3) | `load`, `store`, `cas` with tier/place; tested `atomic_ops` (42). |  |
| `dispatch IDENT(args)` | atom | partial (R4) | `dispatch name(args)` emits `dispatch` TIR with export name callee, argument conversion and incomplete coverage; target must be exported (`bad_dispatch_non_exported`); tested `dispatch_export` (42). | native backend supports dispatch |
| `handler`/`perform`/`resume` (post-V1) | atom | no (planned R5) | out of V1; separate post runtime. | out of V1 |

## 5. Patterns

| Construct | Source | Status after R3 | Evidence and remaining work | Stage0 notes |
|---|---|---|---|---|
| `_` wildcard | pattern | yes (R1) | arm `pattern_kind: wildcard`. | native supported |
| `IDENT` catch-all | pattern | yes (R1) | arm `pattern_kind: ident`, `value: name`; binds scrutinee. |  |
| `INT` | pattern | yes (R1) | `pattern_kind: int`, `value: N`. | native supported |
| `STRING` | pattern | partial (R1, TIR only) | `pattern_kind: text`; native backend rejects text switch arms, so executable tests avoid it. | blocked native |
| `true`/`false` | pattern | yes (R1) | `pattern_kind: bool`, `value`. | native supported |
| `none` | pattern | yes (R1) | with failure path + convert. |  |
| `Variant(pat, ...)` / zero-payload `Variant` | pattern | yes (R1) | `pattern_kind: variant`, `payload_count`, `variant`; binders via `variant_payload`; wildcard payloads omitted. | native supported |
| `Record { field: pat, ... }` | pattern | partial (R1) | flat record patterns with ident/wildcard fields via `scrutinee_field`; nested patterns/subpatterns not implemented. | native supported |
| `ok(pat)` / `err(pat)` | pattern | yes (R1) | `pattern_kind: ok/err`, binding; err arm failure path + convert + conversion relation. | native supported |
| `some(pat)` | pattern | yes (R1) | general path supports same arms and wildcard fallback; exact two-arm shape keeps SB-0.1 path. |  |
| tuple pattern `(a, b)` | grammar has no tuple pattern; stage0 rejects | blocked | stage0 grammar/parser rejects tuple patterns; out of V1 grammar despite tuple type. | out of V1 grammar (despite tuple type) |

## 6. TIR, backend and non-self-hosted boundary

- Backend (`compiler/crates/llvm/src/emit.rs`) handles: `const`, `const_ref`, `let`, `binop`, `unary`,
  `call`, `fn_ref`, `call_indirect`, `dispatch`, `tuple`, `record_literal`, `array_literal`,
  `variant`, `field`, `borrow`, `atomic`, `load_atomic`, `store_atomic`, `cas`, `none`, `ok`, `err`,
  `some`, `payload`, `variant_payload`, `scrutinee_field`, `region_alloc`, `alloc`, text/bytes ops,
  `bytes_eq`, `int_bitwise`, capability ops, `convert`, `propagate`, `panic`. Terminators:
  `return`, `br`, `cond_br`, `switch`, `unreachable`.
- R2 front-end additions emit: `const` declarations and `const_ref`; field-assignment record
  rebuilds (`field` + `record_literal` + `let`); `panic` with an `external_condition` runtime-check
  record and `termination: abort`; multi-effect lists and matching coverage; `region kind: arena`
  and `alloc` (`allocator: heap`); unannotated `let`/`if` inferred types; `tuple` and
  `array_literal` instructions; general expression statements.
- Known native backend limits found by probes: text match arms (`text match arms: no host string
  compare in closed runtime set`), param-typed functions, termination `unwind`; tuple/array values
  have no element-read instruction; `propagate`/`convert_to` need a declared conversion relation
  (trait/impl) in stage0. Field assignment is now lowered by stage0 as immutable record rebuild
  (`22e55cb`); the selfhost front end supports single-level record paths.
- Not self-hosted (unchanged): Rust `themis-lower`/`themis-build`/`tir-check`/LLVM/host runtime/
  linker; the C launcher performs file I/O only. The self-hosted front end targets TIR 0.0.9;
  stage0 backend turns TIR into native code. Diagnostics remain bootstrap `ERROR:` strings until
  later stages.

## 7. Staged plan

| Stage | Scope (target) | Status | Exit evidence |
|---|---|---|---|
| **R0** (baseline) | SB-0.1 compiler; 9-program corpus; stage1==stage2 TIR; stage2==stage3 object; 105/105 runner checks | complete | `tests/selfhost/RESULTS.*` baseline |
| **R1** | General type encoding; enums with payloads; Result/Option constructors; Float; Bytes; general patterns; match block ordering | complete; see §9 | 7 positive + 3 negative corpus; `run_full_corpus.py` 83/83 at R1; canonical suite 189/189 at R1 |
| **R2** | `const` bounded evaluation; `let`/`if` inference; multi-effect lists + coverage; `arena`/`alloc`; field assignment (single-level); panic + runtime-check record; general expression statements; tuple/array constructors; negatives | complete; see §10 | 14 positive (12 native executables + 2 library programs with C drivers) + 8 negatives; self-compile fixed point; see R2 record |
| **R3** | Capabilities/grants (`capability`, `grant`, grant params, `attenuate`, `capability_derive`/`capability_grant`, lexical `capability_revoke`); `propagate`/`convert_to` with identity conversion relations; `linear`/`atomic`/`borrow`/`slice`/`Region`/`fn`/capability types; `move`/`borrow` expressions; atomic load/store/cas; fn values/`call_indirect`; simple `scope` regions; module `termination abort` | complete (declared partials); see §11 | 7 new native corpus programs + 5 negatives; clean gate and canonical records in §11; self-compile fixed point |
| **R4** | Bounded R4 landed: `export const`, `low_level` blocks/flags, `dispatch` with exported-target validation, `load`/`unload` TIR markers; reviewer fixes for conservative capability revoke, grant boundary/audit propagation, exported capability runtime grant, coverage obligations `absent`, corrected negatives. Still planned: general traits/impls/generics + monomorphization, forward refs, nested patterns/full match forms, scope task/cancel/checkpoint, native load/unload | bounded complete (declared partials); see §12 | 7 new positives (including `capability_runtime_lib` + C driver) + 2 negatives; corpus 296 checks, canonical 402 checks; R4 working records in §12.1 |
| **R5** | Post-V1 syntax surface (`secret`/`declassify`, `refine`, dependent arrays/fn, user effects/handlers/perform/resume, `detached task`, `impl special`) to the extent stage0 typeck/TIR/backend supports; else parse-only with honest rejection; full stdlib compile attempt and gap report | planned | separate post-V1 rows; no full-language claim until complete |
| **R6** (beyond R5) | Type/borrow checker for the selfhost front end; registered diagnostics with codes and spans; source spans/source maps; then a genuine full-language self-compile and fixed point | partial (R6.0-R6.7 bounded slices: 81/81 typecheck corpus; see sections 11A-11D) | `COH-GEN-OVERLAP` (generation reload), monomorphization/const budgets, forward type declarations, multi-module interface/import resolution, diagnostic parity for the remaining 62 cases and multi-diagnostic ordering, block/instruction TIR spans and ECMA-426/DWARF source maps, and full checker acceptance on the compiler source remain open; bounded R6.7 diagnostic parity (19 exact fixtures/10 codes), per-file multi-module spans and function-level TIR span sidecar are landed; no full compiler claim |

**Non-goals / unchanged boundary for all stages:** stage0 Rust backend/LLVM/host runtime/linker;
TIR schema/validator; diagnostics registry (bootstrap `ERROR:` until R6); full-language claim
until R5/R6 exit with every row yes/partial-with-declared-boundary and the self-hosted compiler
can compile itself through its own richer front end (requires SB-0.1 self-compile to keep working
meanwhile).

## 8. Round log

- **R0 (baseline, commit `dab85a7`):** SB-0.1 compiler, 9-program corpus, 105/105, deterministic
  RESULTS, stage1==stage2 TIR 3,754,809 bytes, stage2==stage3 object.
- **R1 (complete; see §9):** Result/ok/err + match, enums with payloads, Float, general Option,
  Bytes library, general patterns, match block ordering; 7 positive + 3 negative corpus; R1
  runner and canonical integration; 189/189 canonical suite, 83/83 R1 at landing.
- **R2 (complete; see §10):** const declarations + bounded evaluator; let/if inference;
  multi-effect lists + coverage; arena/alloc; single-level field assignment; panic + runtime-check
  record; general expression statements; tuple/array constructors; 7 new positive corpus programs
  + 5 new negatives; R2 record in §10.
- **R3 (complete with declared partials; see §11):** capabilities/grants/attenuate/capability_revoke,
  identity conversion relations with propagate/convert_to, Region/linear/atomic/borrow/slice/fn
  types, move/borrow, atomic load/store/cas, fn values/call_indirect, simple scope regions,
  termination abort; 7 new native positives + 5 negatives; R3 record in §11. Task/cancel/checkpoint,
  non-identity conversion execution, general traits/impls and capability `entry_grants` remain open.

## 9. R1 landing record (1 January 2027; historical R1 landing, published in 0.2.0)

**Commits:** `58f0db8` (compiler extension, corpus, R1 runner, matrix) and `697d945` (R1 runner
prints JSON with `--no-write`); R1 landing evidence is historical: canonical suite integration
and RESULTS were recorded at `697d945` (189/189 canonical; 83/83 R1 gate at `e2fbb21`). The
clean R2 records in §10 supersede these counts.

**Landed and tested in R1 (historical R1 landing; verified then by
`tests/selfhost/corpus/run_full_corpus.py` 83/83 and the canonical
`tests/selfhost/run_selfhost_suite.py` 189/189, which invokes the R1 runner):**

- **General type encoding** in the selfhost front end: `opt(T)`, `res(O)(E)`, `enum:NAME`,
  `f64`, `bytes`, `arr(T)(N)`, `tup(T)(U)` internal codes; TIR type JSON for option, result,
  f64, bytes, arrays, tuples and named enums. Records keep named aliases.
- **Enums**: `enum NAME { variants with optional payload type lists }`; declarations with
  `symbol_id <module>/enum#N`; variant constructors `Variant(args...)` and zero-payload bare
  variants; `variant` TIR instruction; `variant_payload` binders in matches. Pre-scan registers
  enums and variant tables so later functions can use them (declarations must still precede
  signatures in R1; forward type declarations are R4).
- **Result and Option constructors**: `ok(e)`, `err(e)`, `some(e)`, `none` with expected-type
  driven emission (`ok`/`err`/`some`/`none` TIR instructions; `none` has no value field).
- **General pattern matching** in a new general emitter: wildcard `_`; identifier catch-all
  (binds the scrutinee value); `INT`; `true`/`false`; `STRING` (TIR emission only — native
  backend rejects text switch arms); enum variants with payload binders and `_` wildcards;
  record patterns with ident/wildcard fields (`scrutinee_field`); `ok`/`err`; `some`/`none`.
  `err`/`none` arms emit the conversion node, conversion relation and failure-path record.
  Exact Option `some(ident) ... none ...` shape keeps the SB-0.1 emitter path; other Option
  shapes use the general emitter. Nested patterns, literal subpatterns, record-pattern nesting
  and tuple patterns are not in R1.
- **Float**: `Float` type (`f64`), decimal literals `d.d` (no exponent, no underscores in R1),
  f64 add/sub/mul/div/rem and comparisons; f64 const values are JSON strings as in stage0.
  Overflow checks remain only for i64 add/sub/mul.
- **Bytes**: `Bytes` type; `bytes_from_text`, `text_from_bytes`, `bytes_len`, `bytes_get`,
  `bytes_slice`, `bytes_concat`; `eq`/`ne` on bytes emit `bytes_eq`; `Option<Bytes>` matching
  works through the general Option type. Bytes programs are library modules (allocator
  parameter), tested with a generated C driver that calls the export with heap handle 0.
- **Match block ordering fix**: parent/arm blocks are inserted after previously completed
  blocks; the general matcher allocates the join block before arm blocks, so its block-id
  order is a declared producer-chosen difference from stage0. R1 programs are verified by
  behavior, `tir-check`, and byte-identical stage1/stage2 TIR — not by the SB-0.1 structural
  projection, which remains the nine-program SB-0.1 differential check.
- **R1 corpus**: six native executable programs (`result_ok_err` 43, `enums` 44,
  `patterns_themis` 35, `patterns_catchall` 42, `float_arith` 42, `option_general` 42), one
  Bytes library program (`bytes_lib` 42, C driver), and three negative programs
  (`bad_enum_syntax`, `bad_pattern_syntax`, `unknown_type`) rejected by stage1 and by the
  stage0 checker. Canonical suite check count: 189 = 105 SB-0.1 checks + 83 R1 checks + 1 R1
  gate check.
- **Recorded hashes at the R1 landing (historical; superseded by the R2 hashes in §10):**
  stage0-lowered selfhost TIR 5,370,744 bytes sha256 `4048a4a337624563d7e56ea068efde0bb7ead6b913857a862d3366890caeb861`;
  stage1 object `7f41706a09a8df2fc8abd9fbb86e2b3acd6065ce3a920f93a20e19074ab33dba`;
  stage1 self TIR == stage2 self TIR 5,596,306 bytes sha256
  `9798c614dcc01a996dda70f04a4850c32aeb9e2547f1032a6a6520d30d60718b`;
  stage2 object == stage3 object `c68321d2362069ce58ec4dc0521190d3cea782b082bc31778f44e7dbfb35f91c`.
  These hashes differ from the SB-0.1 record because stage0 moved (`4b1c0b3` reverse-postorder
  block emission, `f6bce6a` tir-lower capability fix) and the selfhost compiler source grew.

**Not landed in R1 (next rounds; rows above remain no/partial):** `const` declarations and
evaluation; `let` without annotation; `panic` expression/runtime-check record and general
expression statements; effects lists beyond `none`/`memory_mutate`; `arena`, `alloc`; tuple and
array expression literals (type syntax/type JSON only in R1 — no constructor, no element read);
`move`/`borrow`/`linear`/`atomic`/`slice`/`Region`; capabilities, grants, attenuation,
`capability_grant`/`derive`/`revoke` and `entry_grants` metadata; `propagate`/`convert_to` and
declared conversion relations; traits/impls/generics/monomorphization; `low_level`; `scope`,
`task`, `cancel`, `checkpoint`; `dispatch`, `load`, `unload`; function values/call_indirect;
`termination`; post-V1 syntax (`secret`/`declassify`, `refine`, dependent arrays/fn, user
effects/handlers/perform/resume, `detached task`, `impl special`). The compiler also still has no
type checker, no registered diagnostics (bootstrap `ERROR:` strings only), no ownership/borrow
checking and no source spans/source maps. Full V1 self-hosting is **not** claimed.

## 10. R2 landing record (1 January 2027; published in 0.2.0)

**Commits:** R2 landing commit `791d00d` adds `selfhost/compiler.themis` R2 support, the R1/R2
corpus, the full-language runner and this public matrix; `6219404`, `5941bee` and `e898c4f`
record results, cross-references and the corpus count. Clean-tree evidence: the corpus record
was generated at `eb688c745bc1b2e98f20b610c0fa198e910485c8` (`working_tree_dirty: false`, 156/156, committed at `8814a86`), and the
canonical suite record at `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` (`working_tree_dirty: false`, 262/262, committed
at `72bedd8`). Results:
[`tests/selfhost/corpus/RESULTS.md`](../../tests/selfhost/corpus/RESULTS.md) (**156 of 156**
checks = 14 positive [12 native + 2 libraries] + 8 negatives) and
[`tests/selfhost/RESULTS.md`](../../tests/selfhost/RESULTS.md) (**262 of 262** checks = 105
SB-0.1 + 156 corpus + 1 gate).

**R2 fixed-point artifacts (unchanged by the clean re-anchor):** stage0-lowered selfhost TIR 6,882,429 bytes sha256
`dfbb1ae7b328330b43f40831fb484e7fc5528beb5d996c34a19a9b647bd79f37`; stage1 object
`35b31412d0525390ac2653e73c59d8b59311556f6fefb8b0980505a2dd0678be`; stage1 self TIR == stage2
self TIR 7,162,329 bytes sha256
`9abdb3504be77f1abb0915672d808634d442261eecaa40e9e9088d6d4a11369b`; stage2 object == stage3
object `6bd135c5f60114c8d2ff143d6faa6a5b1c3ceefd99aec939a8a264d71f2451cd`.

**Landed and tested in R2:**

- **`const` declarations and bounded evaluation**: `const NAME: type = expr budget N`; evaluator
  for Int/Bool/Text literals, `not`/`and`/`or`, i64 arithmetic and comparisons, text/bool `eq`/`ne`,
  parentheses; emits a `const` declaration (`<module>/const#N`, `value` JSON) and `const_ref`
  expressions; const names resolve through the environment table. Float const expressions are
  rejected (stage0 rejects them too).
- **Field assignment (single-level)**: `obj.field = value` for a bound record parameter or local;
  reads the current field, rebuilds the record (`record_literal`), and rebinds the base; nested
  paths are rejected. `tests/selfhost/corpus/field_assign.themis` covers parameter and local
  mutation (stage0/stage1 exit 13).
- **`let`/`if` type inference**: unannotated `let` infers from the expression type; `if` without
  an expected type uses the then-branch type for the else branch and join; uninferable `let`
  rejects with `TYP: cannot infer let type`.
- **Panic and expression statements**: `panic CLASS expr` is an expression/statement with the
  closed class set and emits `panic` TIR plus an `external_condition` runtime check
  (`panic_record`, termination `abort`, program point); general expression statements parse an
  expression with expected `unit`; `panic_expr.themis` exits 42.
- **Multi-effect lists and coverage**: `effects none` or a comma list of closed V1 effect names;
  coverage reports `effects: present` when effects are declared, `capabilities: present` when a
  capability is used, and `regions: present` with region/scope regions; after the R4 reviewer
  fix `obligations` is emitted `absent` because the selfhost has no checker yet (stage0 emits
  `proven`; declared difference until R6); `effects_clock.themis` exits 42.
- **Arena and `alloc`**: `arena NAME alloc heap do ... end` emits region `kind: arena`; `alloc
  heap T` emits `alloc` with `allocator: heap`, region name and type; `arena_alloc_lib.themis` is a
  library export `probe` tested with a generated C driver (exit 42).
- **Tuple and array constructors**: tuple type `(T, U)` and literal `(a, b)` emit `tuple`;
  `array T N` and `array(e1, e2, ...)` emit `array_literal` with element type, element ids and
  size; wrong size/type is rejected (`bad_array_size`); no element-read instruction exists in
  TIR/V1.
- **Self-compile robustness**: `parse_items` batch-parses 16 items per frame and `pre_loop` uses
  256-token batches, keeping stage1's recursive-descent stack bounded for the larger R2 compiler
  source. Stage1 and stage2 TIR remain byte-identical; stage2 and stage3 objects are byte-identical.
- **Corpus**: R2 adds six native executables (`field_assign` 13, `const_eval` 42, `panic_expr` 42,
  `effects_clock` 42, `let_infer` 42, `tuple_array` 40), one arena library (`arena_alloc_lib` 42,
  C driver) and five negatives (`bad_array_size`, `bad_const_type`, `bad_effect`,
  `bad_field_assign`, `bad_panic_class`). Totals: 14 positive (12 native executables + 2 library
  programs with generated C drivers: `bytes_lib`, `arena_alloc_lib`) and 8 negatives; the
  full-language corpus runner invokes all of them, including the R1 programs.

**Not landed in R2 (next rounds; rows above remain no/partial):** `termination abort`; `Region`
type/region parameters; exported `const`; nested field assignment and nested record patterns;
`move`/`borrow`/`linear`/`atomic`/`slice`; capabilities, grants, attenuation and
`entry_grants`; `propagate`/`convert_to` and conversion relations; traits/impls/generics;
`low_level`; `scope`/`task`/`cancel`/`checkpoint`; `dispatch`/`load`/`unload`; function
values/`call_indirect`; post-V1 syntax. The selfhost compiler still has **no type checker, no
borrow checker, no registered diagnostics (bootstrap `ERROR:` strings only) and no spans/source
maps**; those are required (R6) before any full V1 self-hosting claim.

## 11. R3 landing record (1 January 2027; THEMIS-SELFHOST-001 0.3.0 working record)

**Status:** R3 landed and tested as the next MINOR additive extension. It remains an
incremental extension of the declared bootstrap subset, not full V1 self-hosting. The
construct-by-construct status and declared gaps are in the tables above and in section 11.3
of the design note. **Commits:** R3 landing commit `27610f6` adds the R3 compiler, corpus,
runners, coverage matrix and THEMIS-SELFHOST-001 0.3.0 docs; the follow-up results commit
records the tracked RESULTS at revision `a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3`
(working tree dirty because other tasks' work remained; a clean-tree re-anchor is required
at release freeze).

**R3 scope landed:**

- **Capabilities/grants/attenuation/revocation**: `capability NAME [class]` and exported
  capability declarations; `grant NAME at boundary B [audit]`; `grant`/`move`/`allocator`
  parameters with `requires` rights; `capability_grant` at function entry for grant params;
  `capability_derive` for `attenuate NAME { rights }` with the closed rights set; conservative
  `capability_revoke` only for straight-line, non-composite, never-referenced derived handles
  at `ret` of primitive-returning functions (reviewer fix: no revoke for composites, branch/
  scope-derived, or moved/forwarded/accessed handles); capability coverage.
- **Conversion relations and propagation**: minimal `trait Convert [t]` / `impl Convert for
  TYPE` relation registration; `propagate` and `convert_to` emit conversion instructions with
  relation id and path id. Identity relations execute natively; non-identity relations emit
  TIR but the LLVM backend rejects them (`LLVM-E-CONVERT-UNSUPPORTED`).
- **Types and operations**: `Region`, `slice T`, `linear T`, `atomic T`, `borrow r [mut] T`,
  `capability NAME`, `fn (T, ...) -> R`; `[region r]` lifetime params; `move` and `borrow`
  expressions; `atomic(expr)` and `load`/`store`/`cas`; fn identifiers as `fn_ref` values and
  fn-typed parameter calls as `call_indirect`.
- **Scope and termination**: simple `scope NAME do ... end` regions (`fail_fast`, 1 ms
  timeout); module `termination abort` (and parse/emit of `termination unwind`, TIR-only).
- **R3 corpus**: seven native positives (`capability_grant`, `conversion_identity`,
  `move_borrow_linear`, `atomic_ops`, `fn_values`, `scope_region`, `termination_clause`,
  each expected exit 42) and five negatives (`bad_capability_right`, `bad_conversion_missing`,
  `bad_attenuate_unbound`, `bad_atomic_place`, `bad_task_scope`), rejected by stage1
  (`ERROR:` + exit 1, no output) and by the stage0 checker. R4 reviewer fixes update the two
  negatives to exercise intended semantics: `bad_task_scope` rejects `task` inside a simple
  scope (stage0 `SYN-TASK-OUTSIDE-SCOPE`; stage1 `TYP: unknown name task`) and
  `bad_atomic_place` rejects an unbound atomic place `missing` (stage0 `TYP-UNKNOWN-NAME`;
  stage1 `TYP: unknown place`). Honest boundaries: `capability_grant`/`capability_audit`
  exported `probe` functions are not called from their executables (the runtime path is
  exercised by `capability_runtime_lib` via C driver); `termination_clause` emits the module
  clause but does not take an abort path at runtime; conversion uses selfhost-only relation
  ids and does not emit Convert trait/impl declarations (stage0 TIR parity is not claimed);
  cap linearity is not checked (R6 gap). Totals: 21 positive (19 native executables + 2
  libraries with generated C drivers) and 13 negatives at R3 landing.

**R3 evidence and recorded run (working tree, 1 January 2027):**

- Full-language gate: `python3 tests/selfhost/corpus/run_full_corpus.py` -> pass,
  **229 checks**; recorded in
  [`tests/selfhost/corpus/RESULTS.json`](../../tests/selfhost/corpus/RESULTS.json) and
  [`tests/selfhost/corpus/RESULTS.md`](../../tests/selfhost/corpus/RESULTS.md) at revision
  `a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3` (dirty working tree; clean-tree re-anchor pending).
- Canonical suite: `python3 tests/selfhost/run_selfhost_suite.py` -> pass,
  **335 of 335 checks** = 105 SB-0.1 + 229 corpus + 1 gate; recorded
  in [`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json) and
  [`tests/selfhost/RESULTS.md`](../../tests/selfhost/RESULTS.md) at revision
  `a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3`.
- Fixed-point artifacts at the R3 working record: stage0-lowered selfhost TIR
  11,326,508 bytes sha256 `8399d3b2c6db0c3897c837370d5eb8659c41656f216ddc2da8dbd810d5e91903`; stage1 object
  `c9866bc657260647cb5083bdd93de2ba88474b0f4edea7654a0f4aad189ba31e`; stage1 self TIR == stage2 self TIR 11,715,822 bytes sha256
  `d1500f84ac3f1603d06f2ccb086b83b78a1e4bada7f693576e8c30e4cc4d8d69`; stage2 object == stage3 object `cf408265a1bd37f79923bd7d163ba6384f7ebc40e59873e7bb88da1490cea634`.

**Not landed in R3 (next rounds; rows above remain no/partial):** scope `task` regions,
cancel tokens, `join` and `checkpoint`; non-identity conversion execution; general
traits/impls/generics and monomorphization; capability `entry_grants` metadata, `audit`
emission, general capability linearity/scope-escape checks; `Region` values/escape checks;
slice operations; selfhost ownership/borrow/linearity checks; `export const`; `low_level`;
`dispatch`/`load`/`unload`; post-V1 syntax; and the R6 tier: selfhost type/borrow checker,
registered diagnostics, source spans/source maps. Full V1 self-hosting is **not** claimed.

## 11A. R5 post-V1 subset and R6.0-R6.5 checker acceptance (landed working record; R6.6 in 11B)

**R5 landed (bounded, honest rejection):** `secret T`/`declassify e`/`refine T where expr`
are accepted and erased to the underlying type in TIR, matching stage0, with
`tests/selfhost/corpus/post_v1_ifc_refinement.themis` (TIR-check + native exit 42). The
remaining post-V1 surface is honestly rejected in the selfhost front end and by the stage0
lowerer:
`negative_postv1/post_v1_effect_handler.themis`, `post_v1_dependent_fn.themis`,
`post_v1_detached_task.themis`, `post_v1_special_impl.themis` (stage1 `ERROR:` + exit 1, no
output; stage0 `themis-lower` exit != 0; stage0 `themis-check` accepts the post-V1 syntax).
No handlers/perform/resume, dependent fn/arrays, detached-task or `impl special` TIR is
claimed.

**Gate and memory record (Plan A + R6 + Option A):** full-language corpus **340/340**
checks at revision `86cbf8cf7f1a97929b8c59ee1e0d133205a09f12` (dirty tree;
`tests/selfhost/corpus/RESULTS.*`), canonical suite **447/447** checks at
`c2818d63fd896131c14b44b5a0bb612e51291602` (dirty tree; 105 SB-0.1 + 340 corpus + 1 generator check + 1 gate;
`tests/selfhost/RESULTS.*`), both with the generator `--check` gate and
`--memory-limit 3072 --jobs 2`. Stage1 self-compile peaks at 1.75-2.04 GB RSS in
12-14 s; stage2 self-compile ~2.04 GB / 12.6 s; stage1==stage2 TIR sha256
`adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d` (22,917,571 bytes); stage2==stage3 object sha256 `d78e17175dbe7a998b4875e5f7ad997af25f76c896e1011f919c5e59fcf050a6`; stage1
lowered TIR `232e51b13691d26ab54a168d68189fda536e1712395c23674ce6d781483d465d` (22,259,585 bytes); stage1 object `5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169`. R6 checker
acceptance was **40/40** (all 6 positives; 34/34 negatives) before the R6.6 slice;
the expanded R6.6 record is **81/81** in section 11C (first slice 59/59 in section
11B). Option A aggregate
`selfhost/compiler.themis` is generated from `selfhost/src/` fragments and `ORDER.txt` by
`scripts/build_selfhost.py` (`--check` in both runners; pre-R6.6 aggregate sha256
`12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`, 321,855 bytes;
current aggregate in 11B).

**Workspace bridge (stage-5 preparation):** `tests/selfhost/run_workspace_suite.py`
runs stage0 `themis-build --workspace tests/selfhost/workspace --check
--emit-merged-source`, then stage1/stage2 compile the canonical linked single module.
Recorded: 16/16 checks at revision `591122a57a1b05c60284db15740dae198009ebae` (dirty
tree), 999 bytes merged source, stage1==stage2 TIR sha256
`1931b3ddff92484e71846b1053e6d6be096c23c3e19944fdc6f140eca994e796` (9,238 bytes), exit 42.
This is a bridge, not selfhost import syntax support; stage0 remains the resolver.

**R6.0-R6.5 in `selfhost/compiler.themis`:** added a separate `check_program` entry (the TIR
`compile_program` path is unchanged), an env-prefixed declaration/type table pre-scan,
span-carrying registered diagnostic JSON (`schema_version` 1.2, `diagnostic_codes`,
`diagnostics` with code/category/severity and byte+line/col spans), and a JSON/CLI mode in
`selfhost/launcher.c` (`--json --check FILE`). Type/mutability/record/array/enum/tuple/
pattern/control checks, effect-set inclusion, `CAP-ABSENT`/`CAP-RIGHTS-WIDEN`/
`CAP-RIGHT-ABSENT`/`CAP-SCOPE-ESCAPE`+`OWN-LINEAR-LEAK` scope-escape pair, R6.3 ownership and
borrow rules (`OWN-USE-AFTER-MOVE`, `OWN-MOVE-OF-BORROWED`, `OWN-LINEAR-LEAK`,
`BRW-MUTABLE-ALIAS`, `BRW-ALIASING-VIOLATION`, `BRW-DANGLING-REFERENCE`, non-atomic place
`TYP-MISMATCH`), R6.4 structured-scope/sibling-task rules (`SCP-DATA-RACE`,
`SCP-CANCEL-MISUSE`, `SYN-TASK-OUTSIDE-SCOPE`), and R6.5 propagation/conversion
diagnostics (`ERR-PROPAGATE-OPERAND`, `ERR-PROPAGATE-RETURN-MISMATCH`,
`ERR-CONVERSION-MISSING`, `ERR-CONVERSION-NOT-FAILURE-PATH`) are implemented.

The acceptance runner
`tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --themis-check <selfhost-check>`
recorded **40 of 40 passing** for the R6.0-R6.5 epoch (all 6 positives; 34 of 34 negatives;
5 positive build/run checks plus 1 check-only) on both stage1 and the stage2 fixed-point
compiler. Recorded on 1 January 2027 from the working tree at `d70d32e` with aggregate
source `selfhost/compiler.themis` sha256
`12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7` (321,855 bytes):
stage1 binary sha256 `3e291be65b811d8aa46da3f1931698037bc3b0187578cb0853b6c7382067b86d`
(`tests/selfhost/typecheck-corpus/RESULTS-selfhost.{json,md}`) and stage2 binary sha256
`5057852f45805dc876bc01cafac23c67facde994d7a5006b28165caecfa19ca6` (same runner,
`--no-write`). The binaries are generated bootstrap artifacts, not committed. The
stage0-oracle record is `tests/selfhost/typecheck-corpus/RESULTS.{json,md}`. The R6.6
slices re-ran the same runner on the expanded 81-case corpus; see sections 11B and
11C.

**Declared R6 limits:** the acceptance result is coverage of the bounded corpus, not a
general borrow/lifetime/effect/coherence checker. R6.3-R6.5 cover the local move, borrow,
linear/capability, structured-scope/sibling-task and propagation/conversion rules exercised
by the corpus. The R6.6 slices (sections 11B and 11C) add generic function inference,
trait/impl declaration and method-body checks, impl signature conformance, trait-bound
checks, same-module and multi-module overlap coherence (`COH-ORPHAN` in 11C), and generic
record/enum declarations and nominal type arguments; `COH-GEN-OVERLAP` (generation
reload), monomorphization caps, const-evaluation budgets, forward type declarations,
multi-module interface/import resolution, general region/lifetime inference and escape,
task/join escape, conversion ambiguity/chains/blankets and panic classification remain
open. Diagnostics' text and exact
span byte/line values are not compared by the corpus (codes, categories, registry validity,
span presence and positive build/run are). The stage0 Rust checker remains the oracle for
the full registry and effect/coherence analysis; no full V1 self-hosting claim is made.

**Reviewer R4 fixes folded into this round:** (1) `scope_name` is now injected into the
first block of every `scope` region regardless of control flow (`inject_scope_name`), with
`scope_branch.themis` (if inside scope first and later) TIR-checked and executed at exit 42;
(2) `capability_runtime_lib` returns a capability and the runner-generated C driver now
embeds the object's `themis.module_meta.v1` bytes (extracted from the object), calls
`themis_rt_init`/`themis_rt_process_init`, asserts the grant handle is non-zero and
`themis_rt_capability_class(handle)==1`, and only then exits 42 — real runtime grant
verification; (3) low_level call isolation is enforced (normal call rejected with
`bad_low_level_call`, stage0 also rejects); (4) `bad_task_scope` rewritten to
`scope s fail_fast do` hitting the unsupported-scope-header branch (stage0
`SYN-MISSING-SCOPE-TIMEOUT`); (5) dispatch uses an export pre-scan, so forward-declared
exported targets work (`dispatch_forward` exit 42); (6) coverage capabilities are documented
as syntactic, obligations `absent` pending R6; `composite_ret`/`branch_derive` are now called
from `themis_main` and execute 42; tracked TIR-only fixtures cover straight-line
`capability_derive`+`capability_revoke` and `load`/`unload` markers; the conservative revoke
policy is documented as "no control construct earlier".

## 11B. R6.6 first slice: traits, impls, coherence and generic functions (historical first-slice working record, 2 January 2027)

**Scope landed (bounded single-module slice; superseded in part by §11C):** new Option A fragment
`selfhost/src/55_r66_traits.themis` (order 7, between `50_checker` and `60_driver`)
with hunk-level hooks in `50_checker.themis` and one state setter in
`10_core_text_state.themis`.

- Generic function parameters are parsed for functions, trait methods, impls and
  impl methods, including a separate lifetime-parameter list (`[region a, ...]`);
  generic names bind as `gvar:` type codes. Calls match arguments against type
  patterns with a bounded text-type unifier; bindings are inferred left to right;
  conflicting reuse emits `TYP-CONFLICTING-INFERENCE`; an unbound callee return
  parameter emits `TYP-UNRESOLVED-INFERENCE`; generic forwarding through a caller's
  generic parameter is supported.
- `trait NAME [generics] do fn ... end` is prescanned with method list and method
  signatures. `impl [special] [generics] TRAIT for TYPE do fn ... end` is prescanned
  with trait, `for` type, generics, `special` marker and method signatures/spans.
- Impl signature conformance compares every trait method after substituting the
  trait generic parameter with the impl `for` type (parameters, return type with the
  `Convert`/`convert_err` exception, effect-set equality), and emits
  `TYP-IMPL-SIGNATURE-MISMATCH` for missing methods, extra methods, and
  parameter/return/effect mismatches. Impls for undeclared traits or types emit
  `TYP-UNKNOWN-TYPE` and are excluded from coherence.
- Trait bounds on generic parameters are checked for declared-trait existence
  (`TYP-TRAIT-BOUND-NOT-SATISFIED`) and, at calls, for satisfaction by at least one
  impl head after inference (`TYP-TRAIT-BOUND-NOT-SATISFIED`); generic/unknown
  argument types skip the concrete check, matching stage0.
- Same-module coherence: impl heads of the same declared trait are unified
  (generic parameters flexible, occurs guard, repeated-variable consistency;
  records structurally by field); non-special pairs emit `COH-OVERLAP`; pairs with
  a `special` impl are allowed only when one head is strictly more specific
  (one-way coverage) and the more specific impl is the `special` one.
- R6.6 diagnostics are force-appended so independent diagnostics accumulate;
  `check_program` deduplicates codes; `COH-*` maps to category `coherence`.

**Corpus and results:** `tests/selfhost/typecheck-corpus` grew from 40 to **59 cases**
(9 positive, 50 negative; 36 distinct registered codes; R6.6 adds 3 positive and
16 negative cases). Results:

- stage0 oracle: **59/59** (5 positive built and ran, 4 check-only) —
  `tests/selfhost/typecheck-corpus/RESULTS.{json,md}`;
- selfhost stage1 checker: **59/59** (5 built and ran, 4 check-only) —
  `RESULTS-selfhost.{json,md}`; stage2 fixed-point checker: **59/59** (5 built and
  ran, 4 check-only; `--no-write`);
- full-language corpus: **340/340** checks; canonical all-suite run: **447/447**
  checks (105 SB-0.1 + 340 corpus + 1 generator + 1 gate) with
  `--memory-limit 3072 --jobs 2`;
- Option A `scripts/build_selfhost.py --check`: ok, 7 fragments, 369,295 bytes,
  sha256 `7f3dba60deea1c365fef6dbd5774753bd35e8ce3aacf37b1aeddb5f9fb3308b5`;
- stage1==stage2 TIR byte-identical:
  `af024902272ea5813f1fe983f9d16c27e70cd1ebecd468d3de42c83c4e26b2de`
  (24,810,615 bytes); stage2==stage3 object byte-identical:
  `dcbc015eef8aa4c8632b57dfb6cc964e4ed2836c7efdc0cbb8f1932d43e13ff8`;
- stage1 checker binary sha256
  `8a11ab47a34e4c1335265ddf5e779e729ea61d9ba16d2c855ceee6d4742fcda9`;
  stage2 checker binary sha256
  `63822c6d6fbec3be0e8e458a345886f1ef78d882664c64b2fb3b62d745db7a6f`.

Binaries are generated bootstrap artifacts (not committed); hashes identify the
evidence run and are not a reproducible-build promise. At the time of the first
slice, the tracked `tests/selfhost/RESULTS.*` and `tests/selfhost/corpus/RESULTS.*`
revision/hash records had not been rewritten by that slice; the clean-tree re-anchor
was completed for the 0.6.0 release set (canonical 447/447 at `ab1bddb`, `RESULTS`
`8c9c584`; full-language corpus 340/340 at `97067b4`, `RESULTS` `c9c4770`; workspace
bridge 16/16 at `8c9c584`, `RESULTS` `97067b4`); see §11C.

**Declared limits of the first R6.6 slice (the continuation in §11C removes
some of these):** `COH-ORPHAN` is not emitted by this single-module slice;
`COH-GEN-OVERLAP` is a stage0 generation-coherence API check and is never emitted
by single-source `themis-check`; trait/impl method bodies are not type-checked by
the first slice; generic record/enum declarations and generic type arguments on
user-defined nominal types are not parsed; trait signature conformance is skipped
for traits with more than one generic parameter (matching stage0's current
boundary); monomorphization caps, const-evaluation budgets,
export-version/duplicate/unknown-name families beyond the corpus, diagnostic-text
and exact-span parity, and TIR spans/source maps remain open. Spans for some
declaration-level R6.6 diagnostics are approximate (impl span for missing
methods/impl bounds; call position for bound failures). The stage0 Rust checker
remains the oracle; no full V1 self-hosting or full checker claim is made.

## 11C. R6.6 continuation slice: multi-module orphan/coherence, impl bodies, generic nominal types (published in THEMIS-SELFHOST-001 0.7.0, 2 January 2027)

**Scope landed (continuation after v0.5.0):** hooks in
`selfhost/src/50_checker.themis` and
`selfhost/src/55_r66_traits.themis` (aggregate `selfhost/compiler.themis`
regenerated; Option A 7 fragments, 385,620 bytes, sha256
`368c66d81238aa7850672370659d8fcab7859246c78ab171ece3cf1cade7f45a`).

- Multi-module source bundle mode: `check_program` prescans all concatenated
  module headers/items then runs build-wide declaration/coherence checking and
  per-module checking; records, enums and traits carry ownership tags and impls
  store their owner module id. `COH-ORPHAN` is emitted at the impl span when a
  declared trait/known `for` type has no trait or `rec:`/`enum:` type owned by the
  impl module; cross-module `COH-OVERLAP` and `TYP-IMPL-SIGNATURE-MISMATCH` still
  run. Selfhost CLI still accepts one source path; multi-module corpus cases
  concatenate sources into a temporary bundle for the selfhost checker while
  stage0 receives the original files (per-file spans).
- Trait/impl method bodies are checked with `ck_check_fn_ctx` and impl/method
  generics in scope (`TYP-RETURN-MISMATCH`, `EFX-OUTSIDE-SET` and existing body
  checks), while header/signature conformance is unchanged.
- Generic nominal records/enums: declarations parse `[t]` parameters before the
  body; uses parse `box<Int>`/`opt<box<Int>>`/multi-argument forms into
  `rec:NAME<args>`/`enum:NAME<args>` with `TYP-ARITY-MISMATCH`; record fields
  are instantiated for access/literals/assignment/placement; generic enum
  constructors infer type arguments from payloads and/or expected type and
  patterns instantiate payload types; record unification stays structural with
  substituted fields, enum unification is nominal with argument-wise unification;
  generic impl heads such as `impl [t] stamp for box<t>` match `box<Int>`.
- Fixed structural record field unification (all fields of both lists are now
  checked) and force-appended pattern/exhaustiveness diagnostics so a wrong
  variant pattern in a non-exhaustive match reports both `TYP-PATTERN-MISMATCH`
  and `TYP-NON-EXHAUSTIVE-MATCH` like stage0.

**Corpus and results:** `tests/selfhost/typecheck-corpus` grew from 59 to **81 cases**
(16 positive, 65 negative; 37 distinct registered codes; the continuation adds 22
cases: 7 positive and 15 negative, including 7 multi-module cases and 2 impl-body
negatives). Results:

- stage0 oracle: **81/81** (5 positive built and ran, 11 check-only) —
  `tests/selfhost/typecheck-corpus/RESULTS.{json,md}`;
- selfhost stage1 checker: **81/81** (5 built and ran, 11 check-only) —
  `RESULTS-selfhost.{json,md}`; stage2 fixed-point checker: **81/81** (5 built and
  ran, 11 check-only; `--no-write`);
- full-language corpus: **340/340** checks (clean at `97067b4`, `RESULTS` committed
  `c9c4770`); canonical all-suite run: **447/447** checks (105 SB-0.1 + 340 corpus +
  1 generator + 1 gate) with `--memory-limit 3072 --jobs 2` (clean at `ab1bddb`,
  `RESULTS` committed `8c9c584`); workspace bridge **16/16** (clean at `8c9c584`,
  `RESULTS` committed `97067b4`);
- Option A `scripts/build_selfhost.py --check`: ok, 7 fragments, 385,620 bytes,
  sha256 `368c66d81238aa7850672370659d8fcab7859246c78ab171ece3cf1cade7f45a`;
- stage1==stage2 TIR byte-identical: `4b6c87a6b02f1309f148966a378d87236eeacebe3e45c84b7742cafdf315dd7f`
  (25,480,539 bytes); stage2==stage3 object byte-identical:
  `d14f5702762fb4fb3f5a22b4a8d73e3de3c69fe3ef29b2b7f95c0ae9866d430f`;
- stage1 checker binary sha256 `5c4f423a6daf27f611ed0983ad9ca4b22174cdbf90f10f8141d26414c18cf33e`; stage2 checker binary
  sha256 `6820a7c0b646c98234b36ab94ba8c0f235376f30568ec53fb8ff56ab1dd35116`.

Binaries are generated bootstrap artifacts (not committed); hashes identify the
evidence run and are not a reproducible-build promise. The tracked
`tests/selfhost/RESULTS.*`, `tests/selfhost/corpus/RESULTS.*` and
`tests/selfhost/workspace/RESULTS.*` records were refreshed on clean trees and contain
the clean evidence above; the typecheck corpus `RESULTS*.json/md` records are committed
with the continuation slice at `79a8e95`.

**Declared limits of the continuation (prior to the R6.7 slice in §11D):** `COH-GEN-OVERLAP` is a stage0
generation-coherence API check never emitted by single-source `themis-check`
(no generation-pair/reload mode in selfhost); trait conformance is skipped for
traits with more than one generic parameter (stage0's current boundary);
record/enum/trait declarations must precede uses in source (single-pass prescan,
unlike stage0 module-wide resolution); cross-module duplicate names, imports and
an interface table are not resolved (multi-module input is a concatenated bundle
with bundle-relative spans and `file: <selfhost-check>`); generic nominal support
has no monomorphization/specialization/const evaluation; monomorphization caps,
`TYP-NOT-CONSTANT`/`BUDGET-*`, export-version and unknown-name/duplicate families
beyond the corpus remain open; match-arm body mismatches may report `TYP-MISMATCH`
where stage0 reports a context-dependent `TYP-RETURN-MISMATCH` in return
position; diagnostic text/exact spans are not compared; TIR spans/source maps
remain open (TIR 0.0.10 is span-free per TIR-12; sidecar design in the R6 plan
section 6, but emitting a second artifact needs a launcher/driver change outside
this task's scope). The stage0 Rust checker remains the oracle; no full V1
self-hosting or full checker claim is made.

## 11D. R6.7 slice: diagnostic parity, per-file spans and TIR span-table sidecar (published in 0.8.0, 2 January 2027)

**Scope landed and published in THEMIS-SELFHOST-001 0.8.0 (bounded R6.7 slice):**

- **Stage0-shaped diagnostics.** `ck_diag_add` and `ck7_diag_rich` emit the
  stage0 fields `actual`, `category`, `code`, `constraints`, `expected`,
  `related`, `remediation`, `rendered`, `schema_version`, `severity`, `span`
  and `subject`; the selfhost-only `message` field was removed. Non-rich
  diagnostics carry default arrays/null fields and stage0's `found <actual>`
  rendering; rich diagnostics carry exact code-specific expected/actual/
  constraints and stage0's `expected <...>, found <...>` rendering.
- **Exact parity subset.** 19 single-file negative fixtures are marked
  `parity: exact` with full stage0 `expected_diagnostics`; the corpus runner
  compares the entire diagnostic list (fields, rendered text and seven-field
  spans) on stage0 and selfhost runs. They cover 10 codes: `TYP-MISMATCH`,
  `TYP-RETURN-MISMATCH`, `TYP-UNKNOWN-FIELD`, `TYP-PATTERN-MISMATCH`,
  `TYP-NON-EXHAUSTIVE-MATCH`, `TYP-TRAIT-BOUND-NOT-SATISFIED`,
  `TYP-UNKNOWN-TYPE`, `TYP-ARITY-MISMATCH`, `TYP-IMPL-SIGNATURE-MISMATCH`
  (extra method) and `TYP-CONFLICTING-INFERENCE`. The corpus stays 81 cases.
- **Per-file spans for multi-module bundles.** Selfhost checks accept
  `// @themis-file <path>` markers; the checker maps bundle offsets back to
  per-file `file`/byte/line/column using an `@modmap` env table and a bounded
  integer parser. The runner passes a marked bundle for every selfhost run and
  matching repo-relative paths to stage0. All 5 multi-module negative fixtures
  match stage0's seven-field spans exactly (`span_parity: true`). Direct CLI
  runs without markers keep `<selfhost-check>`/raw offsets.
- **Gap fixes.** Trait/impl bound checks now emit once from
  `ck66_gparams_check` at the bound span (duplicate removal); impl bounds use
  `ck66_gparams_check`; unknown trait/type, extra method, generic arity and
  conflicting inference use rich diagnostics with exact spans. Return-position
  match arm mismatches use `TYP-RETURN-MISMATCH` via the `@mcode` return
  context and stage0 expected/actual/spans, closing the residual code gap;
  verified against stage0 ad hoc (no new fixture; corpus stays 81).
- **TIR function-span sidecar.** `selfhost/launcher.c` accepts `--span-table
  PATH` in compile mode (rejected with `--check`), opens a fifth sink and
  passes `out_span` as the last `compile_program` argument; it closes/renames
  the sidecar atomically with the TIR output and cleans up on failure. The
  compiler emits `themis.selfhost_span_table.v1` rows for each `parse_fn`
  function (`tir_node_id` `fN`, `node_kind` `function`, display name and
  `fn`..`end` byte/line/col span). TIR 0.0.9 remains span-free and TIR bytes
  are identical with and without the flag. The worker stack was raised 64→128
  MiB for R6.7 state/code growth on the self-source (bus error at 64 MiB).
  `check_span_sidecar.py` validates keys, metadata, row order/ids/names,
  span bounds/line-col math and `fn`..`end` slices; `run_selfhost_suite.py`
  passes `--span-table` for stage1/stage2 self-compiles and validates both
  sidecars inside the existing self-compile/byte-identity checks (canonical
  count stays 447).

**Evidence (S38 Patch A clean re-record; current, 2 January 2027):** S38 Patch A
(commit `8536f7a4`, `selfhost/src/50_checker.themis` 113,621 B sha256
`80c96fab...`) fixed rich `check_program` safety: `ck_stmts` progress guard,
`ck_string` unterminated-string diagnostic without rewind, `ck_atom`
unknown-token diagnostic plus advance 1, and `ck_let` missing-`=` diagnostic.
`examples/invalid.themis` -> clean JSON `ok:false` `SYN-EXPECTED-TOKEN`;
`tests/selfcontained/option_a/neg_string_unterminated.themis` ->
`SYN-UNTERMINATED-STRING`; generated `ret @` -> `SYN-DISALLOWED-TOKEN`; `ret =` ->
`SYN-EXPECTED-EXPR` (exit 0, no SIGSEGV). `compile_program` is unchanged
(`ERROR: SYN`, exit 1, no output) and valid-module TIR is unchanged. Typecheck
corpus **81/81** on stage0, stage1 and stage2 (16 positive, 65 negative; 5 built
and ran, 11 check-only; 19 exact-parity + 5 span-parity cases; no manifest or
expectation change); full-language corpus **340/340**; canonical suite
**447/447** (105 SB-0.1 + 340 corpus + 1 generator check + 1 gate) with
`--memory-limit 3072 --jobs 2`; `check-docs` 12/12. Option A aggregate
`selfhost/compiler.themis` sha256
`c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679` (406,185
bytes / 6,257 lines / 860 declarations; seven fragments); stage1 binary sha256
`7c512a9c4fea374ee2f0351fefc38ad1d3ab5103c2d4ab544096376718d49793`; stage2
binary sha256
`a58cb30b2413a99b5707ce586530dc2f8f8ca2aba4a4a96db88930e165568b83`;
stage1==stage2 TIR sha256
`524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f`
(26,433,726 bytes; `tir-check` digest `227ced8d...`); stage2==stage3 object
sha256 `437bbb179380908f2791bdc435b0c956f98e229c1a7dcf5e444de34beffe7877`
(15,058,168 bytes); stage1 lowered TIR
`7989b7989d6f858f0cb605a1e79b28a9d0d553de52bafad069f845719c296b41`
(25,692,732 bytes); stage1 object
`dda1c8a7f7e856f7c4859c2d2b8935ad37b142a1ef74fa9572eca7290d62dbdf`;
self-compile sidecar 860 rows, 149,416 bytes sha256
`d0d68caf35a0f3ffc2ecf69093ece1d619970bc47cb4920fa8025e7343cb6453`
(stage1==stage2 byte-identical; `check_span_sidecar.py` `ok: true`, 860 rows on
both). Clean records: canonical 447/447 at `8536f7a4` (`RESULTS` committed
`27b7f361`), workspace 16/16 at `400394e4` (`RESULTS` committed `c06713de`) and
corpus 340/340 at `3fe125aa` (`RESULTS` committed `0afbae6f`). Clean S38 run
conditions: canonical 358.54 s, stage1 self-compile peak RSS 1,913,847,808 B /
29.627 s, runner max RSS 2,477,031,424 B, preflight free 62% / swap 1,414.06 MB
/ load1 2.71; corpus 197.66 s, stage1 self-compile peak RSS 2,477,080,576 B /
28.728 s, runner max RSS 2,477,096,960 B, preflight free 57% / swap 1,390.06 MB
/ load1 3.14; workspace 77.25 s, max RSS 2,475,425,792 B, preflight free 59% /
swap 1,390.06 MB / load1 3.51; swap never grew and no child was killed by a
signal. The typecheck selfhost evidence was measured with the S38 stage1/stage2
binaries built from the `8536f7a4` source (stage1 run at clean `c06713de`,
stage2 at clean `3fe125aa`). Generated binaries and sidecars are not committed.

**Pre-Patch-A 0.8.0 published evidence (history; old 404,716-byte source):**
Option A aggregate `selfhost/compiler.themis` sha256
`145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346` (404,716
bytes; seven fragments); stage1 binary sha256
`2c683d29dc16886c73b89079ed2b3cc08456df92d6f6b8b9e0ff5dcc6c5e8346`; stage2
binary sha256
`c1e2c57dbdf3165ded3c54248a11b710ade52663ee0eb578fa178e245aee6dd2`;
stage1==stage2 TIR sha256
`aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2`
(26,397,790 bytes); stage2==stage3 object sha256
`581d83e0719f5a0058998e9ff9d69d6c730c111ddd2957a8374f27e0f9432e1f`
(15,025,832 bytes); stage1 lowered TIR
`7af9345881335be0864597cc256a8c9ebe0c5366d9eb8f76abf2a7a032c1581c`
(25,657,894 bytes); stage1 object
`1991c50d32a91fded2cfb414e36836b8b0e646eb4a6b3a93c5e263510b0efb1d`;
self-compile sidecar 860 rows, 149,416 bytes sha256
`e356442d9fb465a5e2b12832179eae14264d6ce1cb1568bd86c5ade0d008e81c`
(stage1==stage2 byte-identical). Clean 0.7.0 records: canonical 447/447 at
`9830f5c` (`RESULTS` committed `6c64aa8`), workspace 16/16 at `6c64aa8` (`RESULTS`
committed `1daf7a2`) and corpus 340/340 at `1daf7a2` (`RESULTS` committed
`20decc6`). The pre-Patch-A TIR `aea6d736...` reproduces only the old source;
the S38 values above are the current measured records.

**Declared limits of the R6.7 slice:** exact field/text/span parity covers the
19 marked fixtures (10 codes) and exact span parity the 5 multi-module
negatives; the other 62 cases carry default structured fields and only
code/category/registry/span-presence checks, and diagnostic array order is not
yet stage0-sorted. The sidecar maps functions only (`fn`..`end`), not blocks,
instructions, terminators, declarations, exports or runtime checks; it is a
separate selfhost record (not the ABI `themis.span_table.v1`), has no ECMA-426
generated-line map or DWARF projection, and is not yet consumed by stage0/LLVM
tooling. `COH-GEN-OVERLAP`, monomorphization caps/const-evaluation budgets,
forward nominal declarations, multi-module duplicate names/imports/interface
tables and full checker acceptance on the compiler source remain open. Full V1
self-hosting is not claimed.

## 12. R4 landing record and R4/R5/R6 plan and estimates

### 12.1 R4 bounded landing record (1 January 2027)

**Commits:** R4 landing commit `14f47db` adds the bounded R4 compiler/launcher changes, corpus,
runners, coverage matrix and THEMIS-SELFHOST-001 0.4.0 working docs; the follow-up results
commit records the tracked RESULTS (corpus revision `38e320a20966902328220ef684ae89fc3dff1779`,
canonical revision `7dcabe65c598a112e613fceb27febfe2c43d463b`, both dirty working tree; refresh
at release freeze). R6 typecheck corpus/plan work by another task is in
[`docs/design/selfhost-typecheck-plan.md`](selfhost-typecheck-plan.md) and should be folded
into R6 planning.

**Scope landed:** `export version 1 const` (declaration + export_table entry, tested
`export_const` exit 45; `bad_export_const_type` rejected by stage1 and stage0); `low_level
do fn ... end end` module/function flags with `sym.low_level.<name>` symbols (tested
`low_level` exit 42); `dispatch IDENT(args)` with exported-target validation and incomplete
coverage (tested `dispatch_export` exit 42; `bad_dispatch_non_exported` rejected); and
`load`/`unload` statements emitting `unsupported_construct` TIR markers (TIR-checked;
native backend rejects/does not execute them).

**R4 reviewer fixes folded in:** conservative capability revoke policy (no revoke for
composite returns, branch/scope-derived handles, moved/forwarded/accessed handles; straight-
line unused-handle revoke probe TIR-valid) with `composite_ret` and `branch_derive` corpus;
grant declaration `audit:true`/declared-boundary propagation into `capability_grant` (fixed
hardcoded `main`) with `capability_audit` (`edge`, audited `process_control`); exported
capability parse whitespace fix + executed runtime grant via `capability_runtime_lib`
(library + C driver `probe` 42); coverage `obligations` now emitted `absent` until a real
checker; corrected `bad_task_scope` and `bad_atomic_place` to exercise intended semantics.
R4 adds seven positives (`export_const`, `low_level`, `dispatch_export`, `capability_audit`,
`composite_ret`, `branch_derive`, `capability_runtime_lib` library) and two negatives
(`bad_export_const_type`, `bad_dispatch_non_exported`); corpus totals: 28 positive (25
native + 3 libraries) and 15 negatives. R4 working evidence below.

**R4 working evidence (revision `38e320a20966902328220ef684ae89fc3dff1779`/`7dcabe65c598a112e613fceb27febfe2c43d463b`, dirty tree):**
full-language gate **296 checks**; canonical suite **402 of 402
checks** = 105 SB-0.1 + 296 corpus + 1 gate; stage1_lowered 13,046,965
bytes sha256 `54eaf8d1bc9a6acd6147c9cc7d845d470cbcd8bfffb597b3a11d0d891b5cf285`; stage1 object `bdc086208fdd5bd3a5f8137add34f0b996cb701511d66c2fffc082799d4e2bab`; stage1==stage2 self TIR
13,462,357 bytes sha256 `53c568e4864e7ceb22394887fd2405c585d7da12480e32a3802770dbd36180e8`; stage2==stage3 object `fe52624cee70e869ce8462a5bec1a0d09be2b9cc63479a16e9098cb2b59ea823`.

### 12.2 R4/R5/R6 concrete plan and feasibility

Estimates are implementation effort after this landing; "stage0 change" means a Rust
change in the trusted stage0 toolchain/backend/runtime, which is in scope for the objective
and must be flagged rather than treated as permanently blocked.

| Item | Feasible in selfhost alone? | Requires stage0 Rust change? | Estimate / exit |
|---|---|---|---|
| R4 general traits/impls + method tables | Partial: selfhost can parse/emit trait/impl declarations and simple method functions; coherence, method resolution and generics need type information | No for parse/emit; yes for full typechecking/monomorphization (`themis-lower` typeck/monomorphizer currently owns it) | 2-3 days selfhost parse/emit + corpus; full semantics needs stage0 typeck interface |
| R4 generics/monomorphization (bounded explicit params) | Partial: selfhost can emit `generic_params` and specialized call callee syntax `fn#N[type]`; full instantiation is stage0 monomorphizer work | Yes for end-to-end monomorphization if selfhost must select/instantiate; stage0 already emits specialized callees | 2-4 days; start with generic `fn same [t]`/generic record TIR passthrough + tests |
| R4 forward type refs / nested patterns / full match forms | Yes: two-pass pre-scan for record/enum declarations and nested pattern emitter in selfhost | No (stage0 grammar/validator already support nested record/enum patterns) | 1-2 days each; no stage0 change required |
| R4 R3 scope gaps: task regions/cancel/checkpoint/join | Partial: selfhost can emit `scope`/`task` regions, `task_spawn`, `task_join`, `scope_join`, `cancel` (`checkpoint`) TIR; host runtime already has task/cancel support | Verify native support; likely no stage0 change for TIR emission, may need host-runtime/LLVM fixes for execution | 2-3 days; emitted TIR + TIR-check first, native where runtime supports |
| R4 load/unload native execution | No: TIR emits `unsupported_construct` markers by design | Yes: backend/loader support to execute dynamic modules; out of current V1 boundary | TIR-only until stage0 decision; flag as stage0/architecture item |
| R5 post-V1 syntax (`secret`/`declassify`, `refine`, dependent arrays/fn, user effects/handlers/perform/resume, detached task, impl special) | Partial: selfhost can parse and emit TIR only where stage0 grammar/typeck/TIR already supports; handlers/perform/resume and detached tasks run on the separate post-V1 runtime, not TIR native | Yes for full typecheck/TIR/runtime support; stage0 already supports some post-V1 syntax in grammar/typeck/TIR (`secret`/`declassify`, refinement, dependent) | 3-5 days for parse/TIR subset where stage0 supports; honest rejection elsewhere; no full V1/post-V1 claim |
| R6 selfhost type checker (types, mutability, field kinds, effect sets, capability requirements; see [`docs/design/selfhost-typecheck-plan.md`](selfhost-typecheck-plan.md)) | Yes: implement a checking pass before TIR emission in `selfhost/compiler.themis`; stage0 `themis-check` remains reference | No for selfhost checks; shared diagnostics registry (below) needs stage0 integration | 4-6 days for a sound subset covering the corpus + negative fixtures |
| R6 ownership/borrow/linearity/atomic/slice/capability-scope checking | Partial: selfhost can check local move/borrow/linearity/capability-rights rules; full region/borrow analysis is large | No for local checks; full analysis parity with stage0 may need stage0 analysis APIs | 4-7 days; start with linear/capability/borrow-local checks |
| R6 registered diagnostics (codes/categories/spans) | Partial: selfhost can emit registered `SYN-*`/`TYP-*` style codes; registry itself is shared | Yes: diagnostics registry/schema and span representation in TIR/CLI are stage0 toolchain changes | 2-4 days once registry/span contract is agreed |
| R6 source spans/source maps | No: current selfhost TIR has no span table; TIR schema/validator and build metadata need span fields | Yes: TIR span table/backend/source-map emission (stage0 Rust/LLVM/toolchain) | 3-5 days; cannot be real from selfhost alone |
| R6 full self-compile through richer front end | Yes after the above front-end features/checkers are implemented in the selfhost source fragment | Possibly stage0 for richer self-host bootstrap grammar if self-source uses new features | 3-5 days after R4/R5/R6 front-end coverage |

**Ordering/exit criteria:** finish R4 remaining items (forward refs/nested patterns, general
trait/impl/generic bounded subset, scope task/cancel) → continue R5 parse/TIR subset with
honest rejection → implement R6 selfhost checker/diagnostics pass, then stage0 registries and
spans (flag Rust changes) → only then claim full-language self-hosting and a full stdlib
front-end result. Every round keeps the previous clean gates green and adds corpus/negatives.

## 13. Beyond R5: what a full compiler claim requires

1. **Selfhost type and borrow checker.** The stage0 Rust type/borrow checker remains authoritative
   for the trusted seed; a selfhost front end that claims full-language coverage must check the
   constructs it accepts (types, mutability, field assignment bases, effects, capability grants,
   linear/atomic/borrow rules) rather than emitting TIR unchecked.
2. **Registered diagnostics.** Errors must carry registered diagnostic codes and spans
   (source spans/source maps), not only bootstrap `ERROR:` strings; the diagnostics registry and
   emitter must be shared with the rest of the toolchain.
3. **Full self-compile.** The richer front end must compile its own source (not only the SB-0.1
   fragment) with stage1==stage2 TIR and stage2==stage3 object byte-identical.
4. **Clean-tree evidence.** Keep clean-tree records for the canonical selfhost suite and the
   full-language corpus runner current with any compiler, corpus or runner change, updating
   recorded revisions, hashes and counts. R2 clean records were corpus
   `eb688c745bc1b2e98f20b610c0fa198e910485c8` (156/156) and canonical
   `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` (262/262); R3 is in §11 and R4 working records
   are in §12.1; later R4-R6 rounds and the final freeze must refresh them.

Until all four are real, this record claims only the declared SB-0.1 subset plus the landed
R1/R2 extensions, verified by the corpus and fixed-point checks.
