# Self-hosted compiler: full-language coverage matrix and staged plan

**Owner:** task-18 (selfhost-dev), single writer for `selfhost/compiler.themis`.
**Baseline:** 1 January 2027, commit `dab85a7`; baseline compiler is the SB-0.1 compiler
(`selfhost/compiler.themis`, sha256 `306c29e0...`, 105/105 checks on the 9-program SB-0.1 corpus).
**Authority for "full V1 language":** `spec/language/themis-language-design-spec.md` section 19.1
(DR-LDS-O14 closed V1 supported subset), `spec/grammar/themis-grammar-v1.ebnf` (grammar v1.3,
including the post-V1 syntax surface), `spec/tir/themis-tir-schema.md` (TIR 0.0.9) and
`spec/architecture/themis-architecture-spec.md` section 6.1/18.
**Stage0 stays:** Rust `themis-lower` / `themis-build` / `tir-check` / LLVM / host runtime remain
the trusted seed and the backend; this task extends only the Themis-authored front end and its
corpus. Self-compilation keeps working by writing all new compiler code inside the current
SB-0.1 fragment until a richer fragment can itself be self-compiled.

Status legend: **yes** = implemented and exercised by tests; **partial** = implemented for a
declared fragment, gap stated; **no** = rejected or not implemented; **blocked** = stage0
lowering/typeck/backend cannot currently accept or execute it, so selfhost support would be
TIR-only or impossible until stage0 changes (out of this task's write scope).

## 0. Snapshot of the baseline (SB-0.1)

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

| Grammar / V1 construct | Source | Baseline selfhost | Stage | Action / evidence | Stage0 notes |
|---|---|---|---|---|---|
| `module NAME id "ID" generation N aliasing tree_borrows do ... end` | grammar `module_decl` | yes (fixed gen `1`, aliasing `tree_borrows`) | R1 | keep; test module ids | stage0 accepts only tree_borrows aliasing |
| `termination abort` | `termination_clause` | no | R2 | parse/emit `termination` | `unwind` is rejected by native backend (`LLVM-E-UNSUPPORTED`) |
| `termination unwind` | same | no | R5 | TIR-only if backend stays; declare blocked for native | backend rejects |
| `fn` (private) | `fn_decl` | yes (`Int/Bool/Text/Unit/Allocator/records/Option`) | R1 | extend types/effects/params | |
| `export version N fn` | `export_decl` | yes (version 1 only) | R1 | keep | version other than 1 rejected by typeck? verify |
| `export version N const` | `export_decl` | no | R2 (const) | with const support | |
| `export version N capability` | `export_decl` | no | R3 | with capability support | entry grants metadata |
| `record` | `record_decl` | yes (no generics/lifetimes) | R1 | add generic/lifetime parse when generics land | |
| `enum` + variants with payload types | `enum_decl` | **R1 target** | R1 | parser, symbol `enum#N`, enum type, `variant` instruction, `variant_payload` in match | stage0 builds/runs enums with payload (probe) |
| `const NAME: type = expr budget N` | `const_decl` | no | R2 | needs const evaluation; start with literals/folding, then bounded evaluator | stage0 evaluates and emits `const_ref`; native builds/runs |
| `low_level do ... end` (low-level module items) | `low_level_decl` | no | R4 | module/function `low_level` flag; TIR `low_level`; unsupported boundary | stage0 supports low_level TIR |
| `capability NAME CLASS?` | `capability_decl` | no | R3 | parse; TIR declaration; classes closed set | stdlib modules use capabilities |
| `grant NAME at boundary B audit?` | `grant_decl` | no | R3 | entry_grants metadata + `capability_grant` lowering | stage0 supports; needs exact metadata shape |
| `trait NAME do ... end` signatures | `trait_decl` | no | R4 | parse; TIR trait declaration; checking boundary | typeck/coherence stays stage0-owned |
| `impl [special] [generics] Trait for Type do ... end` | `impl_decl` | no | R4 | parse; TIR impl methods; monomorphization needed for call selection | |
| `effect NAME do ... end` (post-V1) | `effect_decl` | no | R5 | syntax only; TIR/lowering unsupported in stage0 for user effects | post-V1 extension, not V1 |
| `dependent fn` (post-V1) | `fn_decl` | no | R5 | parse marker; lowering unsupported | out of V1 |
| `dependent` array size IDENT (post-V1) | `array_type` | no | R5 | parse alias only | out of V1 |
| `refine T where expr` (post-V1) | `type` | no | R5 | parse; stage0 lowering likely rejects | out of V1 |
| `secret T` / `declassify` (post-V1) | `type`/`unary` | no | R5 | parse; stage0 lowering likely rejects | out of V1 |
| `handler`/`perform`/`resume` (post-V1) | atoms | no | R5 | parse; execution is a separate post runtime, not TIR native | out of V1 |
| `detached task` (post-V1) | stmt | no | R5 | parse; not V1 | out of V1 |
| `impl special` (post-V1) | `impl_decl` | no | R5 | parse; out of V1 | out of V1 |

## 2. Types

| Type | Grammar | Baseline | Stage | Action | Stage0 notes |
|---|---|---|---|---|---|
| `Int` | base | yes | R1 | keep | i64 |
| `Bool` | base | yes | R1 | keep | |
| `Text` | base | yes | R1 | keep | |
| `Unit` | base | yes | R1 | keep | |
| `Allocator` | base | yes (param only) | R1 | keep | |
| `Float` | base | **R1 target** | R1 | parse, f64 const literal, f64 binops/comparisons | stage0 builds/runs Float (probe) |
| `Bytes` | base | **R1 target** | R1 | type + bytes builtins + `bytes_eq` | stage0 builds library (probe) |
| `Region` | base | no | R2 | type code, region params | |
| `Result<O,E>` | base generic | **R1 target** | R1 | `res(O)(E)` code; ok/err constructors; ok/err match | stage0 builds/runs Result (probe) |
| `Option<T>` | base generic | partial (`Option<Int|Text>` only, `opt_i64/opt_text`) | R1 | general `opt(T)`; any element type | |
| named record | IDENT | yes | R1 | keep | |
| named enum | IDENT | **R1 target** | R1 | code `enum:NAME`; enum type JSON | |
| `tuple_type` `(T,T,...)` | base | no | R1 (construction) | type/literal/return/pass; no destructuring in stage0 grammar (tuple pattern unsupported) | tuple TIR type/instruction |
| `record { ... }` anonymous | base | no | R4 | parse/TIR structural record | rare |
| `array T N` | base | **R1** (construct/pass) | R1 | type `arr(T)(N)`, literal `array(...)`; no index instruction exists in TIR/V1 | array TIR literal supported natively; elements not readable |
| `array T IDENT` dependent (post-V1) | base | no | R5 | parse only | out of V1 |
| `slice T` | base | no | R3 | borrow/slice semantics; stage0 typeck support | |
| `linear T` | type prefix | no | R3 | parse/emit linear flag; linearity checks stay stage0 | |
| `atomic T` | type prefix | no | R3 | parse/emit atomic type; atomic ops | |
| `borrow r [mut] T` | type | no | R3 | parse/emit borrow type; borrow checker stays stage0 | |
| `fn (T) -> T` | type | no | R4 | function values; `fn_ref`/`call_indirect` | stage0 backend supports fn_ref/call_indirect |
| `capability NAME` | type | no | R3 | capability type + grant params | |
| `Result`/`Option` propagation types | — | no | R3 | with propagate/convert_to and conversion relations | |
| `secret T`, `refine`, dependent fn (post-V1) | type | no | R5 | parse only | out of V1 |

## 3. Statements

| Statement | Grammar | Baseline | Stage | Action | Stage0 notes |
|---|---|---|---|---|---|
| `let name: T = e` | `let_stmt` | yes (annotation required) | R1 | keep; R2 add inference when omitted | stage0 infers unannotated lets |
| `let mut name: T = e` | `let_stmt` | yes | R1 | keep | |
| `name = e` (whole variable) | `assign_stmt` | yes | R1 | keep | |
| `obj.field = e` | `assign_stmt` lvalue | no | R2 | field assignment TIR lowering is currently broken in stage0 for records (`TIR-22` probe on `let mut s; s.pos = ...`); blocked until stage0 fix or verified sequence | blocked by stage0 lowering probe |
| `ret e` | `ret_stmt` | yes | R1 | keep | |
| `region r alloc a do ... end` | `region_stmt` | yes (one terminal region, allocator `heap`) | R1 | generalise allocator name R2; multiple/non-terminal regions R2 | native region/arena supported |
| `arena r alloc a do ... end` | `arena_stmt` | no | R2 | parse/emit arena region; TIR `kind: arena` | backend supports arena destroy |
| `scope NAME fail_fast|collect_all timeout N unit cancel TOKEN do task ... join end` | `scope_stmt` | no | R3 | parse/emit scope/task/join; TIR task ops | verify stage0 native support for task_spawn/task_join (`internal/post-v1` shows host task runtime) |
| `task NAME do ... end` | `task_stmt` | no | R3 | inside scope | |
| `detached task` (post-V1) | stmt | no | R5 | parse only | out of V1 |
| `load "path"` | `load_stmt` | no | R4 | TIR `unsupported_construct` fill or load? stage0 lowering produces `unsupported_construct` construct `load` for low_level? probe | |
| `unload NAME` | `unload_stmt` | no | R4 | TIR `unsupported_construct` marker; backend rejects unsupported TIR? probe | |
| `checkpoint TOKEN` | `checkpoint_stmt` | no | R3 | TIR checkpoint/cancel | |
| expression statement (e.g. `panic ...`, calls) | `expr_stmt` | no | R1 (panic) / R2 (general) | add panic statement; general expression statement later | panic probe via tests/errors |
| `move x`, `borrow r x`, `borrow r mut x` expressions | unary | no | R3 | TIR move/borrow | |
| `declassify` (post-V1) | unary | no | R5 | parse only | out of V1 |

## 4. Expressions and operators

| Expression | Grammar | Baseline | Stage | Action | Stage0 notes |
|---|---|---|---|---|---|
| `INT` | atom | yes | R1 | keep | |
| `FLOAT` `d.d` | atom | **R1 target** | R1 | lexer/emit f64 const with JSON string value | stage0 builds/runs |
| `STRING` | atom | yes (no raw `"`; `u{HEX}` decoded; backslash literal; no raw control/non-ASCII) | R1 | keep | |
| `true`, `false`, `unit` | atoms | yes | R1 | keep | |
| `none` | atom | no | R1 | emit `none` constructor with expected Option type | probe shape |
| `IDENT` | atom | yes (locals/params) | R1 | also enum zero-payload variants and const refs (R2) | |
| `( expr )` | atom | yes | R1 | keep | |
| tuple literal `(a, b)` | atom | no | R1 | emit `tuple` instruction | no destructuring, so limited |
| record literal `{ f: e }` | atom | yes (fields must be declaration order; no spread) | R1 | keep | |
| `array(e1, e2, ...)` | atom | no | R1 | emit `array_literal` | no index/read instruction |
| `if c then a else b` | atom | yes (expected type required) | R1 | keep | |
| `match e { arms }` | atom | partial (Option some/none only) | **R1 general** | general patterns: wildcard `_`, ident catch-all, `INT`, `true/false`, `"text"`, enum variant with payload binders/wildcards, record fields, `ok/err`, `some/none`; TIR switch/payload/variant_payload/scrutinee_field; err/none failure path + conversion relation | text match arms unsupported by native backend (TIR valid) |
| `not e` | unary | yes | R1 | keep | |
| `move e` | unary | no | R3 | TIR move | |
| `borrow r [mut] e` | unary | no | R3 | TIR borrow | |
| `e propagate` | postfix | no | R3 | TIR propagate + conversion relation; needs declared relation (trait/impl) | probe: ERR-CONVERSION-MISSING without relation |
| `.field` | postfix | yes (record fields only) | R1 | keep; tuple field access has no grammar `IDENT` numeric form | |
| `f(args)` | postfix | yes (functions, builtins) | R1 | add constructor calls (`ok/err/some`), enum variant calls | |
| `ok(e)`, `err(e)`, `some(e)` | call form | no | R1 | result/option constructors with expected type | TIR ok/err/some |
| OR / AND | binary | yes (Bool only) | R1 | keep | |
| comparisons `eq ne lt le gt ge` | binary | yes (Int/Text/Bool via binop) | R1 | add f64 comparisons; Bytes `eq/ne` emits `bytes_eq` | |
| `add sub mul div rem` | binary | yes (Int; no overflow check for div/rem) | R1 | add f64 arithmetic; i64 overflow checks only for add/sub/mul | |
| `alloc IDENT type` | atom | no | R2 | TIR alloc; requires region/allocator | |
| `attenuate NAME { rights }` | atom | no | R3 | TIR capability_derive | |
| `convert_to TYPE (expr)` | atom | no | R3 | TIR convert + conversion relation | |
| `panic CLASS expr` | atom | no | R1/R2 | TIR panic; class closed set; expr type Unit; supports expression/panic statement | backend supports panic; one class `explicit_abort` probe pending |
| `atomic(expr)` | atom | no | R3 | TIR atomic | |
| `atomic TIER load/store/cas place` | atom | no | R3 | TIR load_atomic/store_atomic/cas | |
| `dispatch IDENT(args)` | atom | no | R4 | TIR dispatch; needs export table/dispatch metadata | backend supports dispatch; probe needed |
| `handler`/`perform`/`resume` (post-V1) | atom | no | R5 | out of V1; separate post runtime | out of V1 |

## 5. Patterns

| Pattern | Grammar | Baseline | Stage | Action | Stage0 notes |
|---|---|---|---|---|---|
| `_` wildcard | pattern | partial (only none arm) | R1 | arm `pattern_kind: wildcard` | native supported |
| `IDENT` catch-all | pattern | no | R1 | arm `pattern_kind: ident`, `value: name`; binding semantics probe; emit as stage0 | |
| `INT` | pattern | no | R1 | `pattern_kind: int`, `value: N` | native supported |
| `STRING` | pattern | no | R1 (TIR emit) | `pattern_kind: text`; native backend rejects text switch arms so run tests must avoid | blocked native |
| `true`/`false` | pattern | no | R1 | `pattern_kind: bool`, `value` | native supported |
| `none` | pattern | yes (Option none arm) | R1 | with failure path + convert | |
| `Variant(pat, ...)` / zero-payload `Variant` | pattern | no | R1 | `pattern_kind: variant`, `payload_count`, `variant`; binders via `variant_payload`; wildcard payloads omitted | native supported |
| `Record { field: pat, ... }` | pattern | no | R1 | `pattern_kind: record`, `record_name`, `fields`; binders via `scrutinee_field`; nested patterns R2 | native supported |
| `ok(pat)` / `err(pat)` | pattern | no | R1 | `pattern_kind: ok/err`, binding; err arm failure path + convert + conversion relation | native supported |
| `some(pat)` | pattern | yes (exact two-arm shape) | R1 | general path supports same arms and wildcard fallback | |
| tuple pattern `(a, b)` | grammar has no tuple pattern; stage0 rejects | no | blocked | stage0 parser rejects | out of V1 grammar (despite tuple type) |

## 6. TIR, backend and non-self-hosted boundary

- Backend (`compiler/crates/llvm/src/emit.rs`) handles: `const`, `const_ref`, `let`, `binop`, `unary`,
  `call`, `fn_ref`, `call_indirect`, `dispatch`, `tuple`, `record_literal`, `array_literal`,
  `variant`, `field`, `borrow`, `atomic`, `load_atomic`, `store_atomic`, `cas`, `none`, `ok`, `err`,
  `some`, `payload`, `variant_payload`, `scrutinee_field`, `region_alloc`, `alloc`, text/bytes ops,
  `bytes_eq`, `int_bitwise`, capability ops, `convert`, `propagate`, `panic`. Terminators:
  `return`, `br`, `cond_br`, `switch`, `unreachable`.
- Known native backend limits found by probes: text match arms (`text match arms: no host string
  compare in closed runtime set`), param-typed functions, termination `unwind`; tuple/array values
  have no element-read instruction; field assignment currently lowers to invalid TIR in stage0;
  `propagate`/`convert_to` need a declared conversion relation (trait/impl) in stage0.
- Not self-hosted (unchanged): Rust `themis-lower`/`themis-build`/`tir-check`/LLVM/host runtime/
  linker; the C launcher performs file I/O only. The self-hosted front end targets TIR 0.0.9;
  stage0 backend turns TIR into native code. Diagnostics remain bootstrap `ERROR:` strings until
  later stages.

## 7. Staged plan

| Stage | Scope (target) | Exit evidence |
|---|---|---|
| **R0** (baseline) | SB-0.1 compiler; 9-program corpus; stage1==stage2 TIR; stage2==stage3 object; 105/105 runner checks | `tests/selfhost/RESULTS.*` at baseline revision |
| **R1** (this round) | General type encoding `opt(T)`/`res(O)(E)`/`enum:NAME`/`f64`/`bytes`/`arr(T)(N)`/`tup(...)`; enums with payloads + constructors; Result ok/err + match; Float literals/arith/cmp; Bytes type + byte builtins + bytes eq/ne; general patterns (wildcard, ident catch-all, int, bool, string TIR-only, variant, record, ok/err, some/none); tuple/array constructors; panic if time | New `tests/selfhost/corpus/` programs: stage0 build/run exit match, selfhost TIR passes `tir-check`, selfhost TIR builds/runs with same exit; selfhost compiler still self-compiles (stage1==stage2 TIR, stage2==stage3 object); existing 105 checks still pass; negative cases |
| **R2** | `const` with bounded constant evaluation; `let` without annotation (inference from expression, conservative); `termination abort`; effects lists (multiple effects) + coverage; `arena`; `alloc`; panic/expr_stmt; general record assignment if stage0 fixed; `move`/`borrow` parse; tuple/record nested patterns; string escapes full | corpus + negative tests; stage0 behaviour comparison |
| **R3** | Capabilities/grants (`capability`, `grant`, grant params, entry_grants metadata, `attenuate`, `capability_grant`/`derive`/`revoke`); `propagate`/`convert_to` with conversion relations (requires trait/impl declarations or a declared relation subset); `linear`/`atomic`/`borrow`/`slice`/`Region`; scope/task/cancel/checkpoint; `fn` values/call_indirect | corpus with stdlib-shaped modules; stage0 builds/runs where native supports |
| **R4** | Generics + traits/impls + monomorphization (bounded: explicit generic params, impl method selection for local types, no specialization); `low_level`; `dispatch`/`load`/`unload`; `fn` types; const forward refs; forward type declarations; nested record patterns; full match forms | corpus; matrix updated; gaps stated |
| **R5** | Post-V1 syntax surface (`secret`/`declassify`, `refine`, dependent arrays/fn, user effects/handlers/perform/resume, `detached task`, `impl special`) to the extent stage0 typeck/TIR/backend supports; else parse-only with honest rejection; full stdlib compile attempt and gap report | separate post-V1 matrix rows; no full-language claim until complete |

**Non-goals / unchanged boundary for all stages:** stage0 Rust backend/LLVM/host runtime/linker;
TIR schema/validator; diagnostics registry (bootstrap `ERROR:` until a diagnostics stage);
full-language claim until R5 exits with every row yes/partial-with-declared-boundary and the
self-hosted compiler can compile itself through its own richer front end (requires SB-0.1
self-compile to keep working meanwhile).

## 8. Round log

- **R0 (baseline, commit `dab85a7`):** SB-0.1 compiler, 9-program corpus, 105/105, deterministic
  RESULTS, stage1==stage2 TIR 3,754,809 bytes, stage2==stage3 object.
- **R1 (in progress):** matrix written; stage0 probes confirmed: Result ok/err + match builds/runs
  (exit 42); enum with payload + variant match builds/runs (exit 42); Float builds/runs (exit 42);
  general patterns int/bool/wildcard/ident/variant/record build/run (exit 45); Bytes library
  builds (requires C harness); `array` literal builds/runs; `const` builds/runs (exit 42); panic
  as statement compiles/lowers; text match arms rejected by native backend; tuple pattern rejected
  by stage0 parser; record literal call argument uses `{ ... }` (not `pt { ... }`).
  Implementation and new corpus runner follow in this round.
