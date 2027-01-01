# Themis Post-V1 Language Extensions, version 0.1.0

## Companion artifact: bounded information-flow control, refinement and dependent fragment, user-defined effects and handlers, trait specialization, detached tasks, execution tiers and declared non-goals

**Document ID:** THEMIS-POST-LANG-001  
**Version:** 0.1.0  
**Status:** Normative companion artifact; additive post-V1 bounded language extensions; V1 supported subset unchanged  
**Date:** 1 January 2027  
**Authority:** Bounded post-V1 language fragments: syntax acceptance, static checks, execution tiers, TIR lowering limits and declared non-goals for information-flow control, refinement and dependent types, user-defined effects and handlers, trait specialization, and detached tasks  
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md)) post-V1 extension track  
**Companion artifacts:** [THEMIS-GRAMMAR-001 v1.3](../grammar/themis-grammar-v1.md) and its [EBNF](../grammar/themis-grammar-v1.ebnf); [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md) (diagnostic envelope and code registry); [THEMIS-ARCH-LANG-001](../architecture/themis-architecture-spec.md) (architecture and execution tiers)  
**Design records:** [`docs/design/post-v1-language-syntax.md`](../../docs/design/post-v1-language-syntax.md), [`docs/design/post-v1-static-semantics.md`](../../docs/design/post-v1-static-semantics.md), [`docs/design/post-v1-runtime-semantics.md`](../../docs/design/post-v1-runtime-semantics.md)  
**Implementation:** [`compiler/crates/lexer`](../../compiler/crates/lexer), [`compiler/crates/parser`](../../compiler/crates/parser), [`compiler/crates/typeck`](../../compiler/crates/typeck), [`compiler/crates/tir-lower`](../../compiler/crates/tir-lower), [`compiler/crates/post`](../../compiler/crates/post)  
**Conformance evidence:** [`tests/grammar`](../../tests/grammar), [`tests/ifc`](../../tests/ifc), [`tests/refinement`](../../tests/refinement), [`tests/specialization`](../../tests/specialization), [`tests/effect-handlers`](../../tests/effect-handlers), [`tests/detached-tasks`](../../tests/detached-tasks)

## 0. Authority and scope

This document is the versioned normative companion artifact for the bounded
post-V1 language extensions accepted by the repository in release set 0.3.0. It
records exactly the supported syntax fragments, the static checks performed by
`themis-check`, the execution tier for effect declarations and handlers and for
detached tasks (`themis-post-run`), the limits of V1 TIR lowering, and the
declared non-goals. It creates an additive post-V1 track; it does not change the
V1 supported subset, any V1 decision, the V1 preservation contract, the
diagnostics registry, the TIR schema, or any release gate.

Within this artifact, "supported" means supported at the tier named in the
feature table of section 2.1. A construct being accepted by the lexer and parser
does not imply that it is executable, lowerable to TIR or checked by the
verifier. The three feature-level tiers are:

- **Static tier:** `themis-check` (the `themis-typeck` crate) checks a bounded
  fragment and reports diagnostics using existing codes.
- **Execution tier:** `themis-post-run` (the `themis-post` crate) interprets the
  parser AST directly for the declared post-V1 runtime subset. It is not a V1
  compiler tier and does not lower to TIR.
- **TIR lowering tier:** `themis-lower` and `themis-build` either erase a
  construct to its V1 representation or reject it before lowering
  (section 2.4).

If this artifact and an owning specification differ, the owning specification
wins. The grammar surface is owned by THEMIS-GRAMMAR-001 v1.3; the diagnostic
envelope, severity, categories and code strings are owned by
[THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md).

## 1. Syntax surface

### 1.1 Version context and keyword changes

The post-V1 surface is grammar v1.3 (grammar artifact version `0.0.40`). It is
additive over grammar v1.2: existing V1 source remains accepted and
canonicalizes unchanged. The implementation is in the lexer, parser, canonical
printer and symbol table; the normative EBNF is
[`spec/grammar/themis-grammar-v1.ebnf`](../grammar/themis-grammar-v1.ebnf).

- 13 keywords were added (112 -> 125): `refine`, `where`, `secret`, `dependent`,
  `special`, `detached`, `handler`, `declassify`, `effect`, `with`, `perform`,
  `resume`, `return`.
- 7 words were removed from the reserved excluded list (18 -> 11):
  `handler`, `detached`, `special`, `refine`, `dependent`, `where`, `secret`.
  They are now keywords. Using one as an identifier reports
  `SYN-RESERVED-KEYWORD`; `SYN-EXCLUDED-CONSTRUCT` is no longer reported for
  them.
- The remaining reserved excluded words (11), still rejected with
  `SYN-EXCLUDED-CONSTRUCT`: `macro`, `implicit`, `operator`, `overload`,
  `negative`, `typelevel`, `label`, `taint`, `spawn`, `convert`, `abbrev`.
- The punctuation allowlist stays at 13 tokens (`( ) { } , : = -> . [ ] < >`)
  and the 41 `SYN-*` diagnostic templates are unchanged. No new `SYN-*` template
  is introduced; malformed new forms reuse existing codes (section 1.5).

### 1.2 Supported fragments

| # | Construct | Syntax | Parser AST |
|---|---|---|---|
| 1 | IFC type prefix | `secret T` | `Type::Secret { inner, span }` |
| 2 | IFC declassification | `declassify expr` | `ExprKind::Declassify { expr }` |
| 3 | Refinement type | `refine T where <expr>` (`it` is the refined value) | `Type::Refined { base, predicate, span }` |
| 4 | Indexed array | `array T IDENT` (size is an identifier or an integer literal) | `Type::Array { elem, size, span }` (`size` is an `Ident`) |
| 5 | Dependent function marker | `dependent fn` on declarations, trait/effect signatures and function types | `FnDecl.dependent`, `TraitSig.dependent`, `Type::Fn.dependent` |
| 6 | Trait specialization | `impl special [generics] Trait for Type do ... end` | `ImplDecl.special` |
| 7 | Detached task | `detached task NAME do ... end` | `Stmt::DetachedTask { name, body, span }` |
| 8 | User effect declaration | `effect NAME do fn OP(params) -> T effects ... end ... end` | `Item::Effect(EffectDecl { name, ops: Vec<TraitSig>, span })` |
| 9 | Handler expression | `handler EXPR with { return IDENT -> EXPR, OP(params) -> EXPR }` | `ExprKind::Handler { body, clauses: Vec<HandlerClause> }` |
| 10 | Effect operation | `perform OP(args)` or `perform EFFECT.OP(args)` | `ExprKind::Perform { effect: Option<Ident>, op: Ident, args }` |
| 11 | Handler resumption | `resume(EXPR)` | `ExprKind::Resume { value }` |
| 12 | User effect names in `effects` lists | `effects state, memory_mutate` where `state` is declared by `effect state do ... end` | `Effects::Set { refs }` (`refs` are `Ident`) |

The relevant EBNF productions (newlines separate items; `_sep` is one or more
newlines) are:

```ebnf
module_item: ... | effect_decl _sep | ...
low_level_item: ... | effect_decl _sep | ...

fn_decl: "dependent"? "fn" IDENT generic_params? lifetime_params?
         "(" params? ")" "->" type effects_clause "do" _sep stmt* "end"
trait_sig: "dependent"? "fn" IDENT generic_params? lifetime_params?
           "(" params? ")" "->" type effects_clause _sep
impl_decl: "impl" "special"? generic_params? lifetime_params?
           IDENT "for" type "do" _sep fn_item* "end"
effect_decl: "effect" IDENT "do" _sep trait_sig* "end"

effects_list: "none" | effect_name ("," effect_name)*
effect_name: "memory_mutate" | "filesystem" | "network" | "process_control"
           | "clock" | "random" | "logging" | "device" | "environment"
           | "task_control" | "cancel"
           | IDENT   // must be declared by `effect IDENT do ... end` (pre-scan)

type: base_type | "linear" base_type | "atomic" base_type
    | "secret" type | "refine" type "where" expr
    | "borrow" lifetime_ref "mut"? type
    | "dependent"? "fn" "(" type_list? ")" "->" type
    | capability_type
array_type: "array" type (INT | IDENT)

detached_task_stmt: "detached" "task" IDENT "do" _sep stmt* "end"

unary: "not" unary | "move" unary | "borrow" lifetime_ref "mut"? unary
     | "declassify" unary | postfix
handler_expr: "handler" expr "with" "{" handler_clause ("," handler_clause)* "}"
handler_clause: "return" IDENT "->" expr
              | IDENT "(" ident_list? ")" "->" expr
perform_expr: "perform" IDENT ("." IDENT)? "(" args? ")"
resume_expr: "resume" "(" expr ")"
```

### 1.3 Precedence, shape and canonical spelling

- `secret T` and `refine T where <expr>` take a full `type` as their base, so
  `secret linear T`, `secret array T n` and `refine array Int n where ...`
  parse. `secret` is right-associative. `linear` and `atomic` continue to take
  only a base type as in V1, so `linear secret T` is not accepted; write
  `secret linear T`.
- `declassify expr` is a unary prefix at the same precedence as `not`, `move`
  and `borrow`: `declassify x add 1` parses as `(declassify x) add 1`, and
  `declassify f(x)` is accepted. Its operand is parsed at unary precedence.
- `dependent fn` is accepted on function declarations (module, export and impl
  items), trait signatures, effect-operation signatures and function types.
  `dependent fn` is printed with one space between the keywords.
- `impl special` places `special` immediately after `impl`, before the optional
  generic and lifetime parameter lists. `impl [t] special ...` is rejected with
  `SYN-RESERVED-KEYWORD` (`special` is a keyword, not an identifier); negative
  impls (`impl !Trait ...`) keep the V1 `SYN-DISALLOWED-TOKEN` rejection.
- `detached task NAME do ... end` is accepted in any statement position,
  including inside a structured scope body. `detached` followed by anything
  other than `task` is `SYN-EXPECTED-TOKEN` (expected `task`). This surface
  adds no await, handle or named-join form; `join` remains the structured scope
  exit marker.
- Handler clauses: at least one clause; at most one `return` clause; clauses
  are separated by commas with no trailing comma; operation parameters are bare
  identifier bindings (no type annotations); `return` binds exactly one
  identifier. The `handler` operand is a full expression; `with` is a keyword
  that terminates the operand parse.
- `perform`: the operation name is an identifier; the optional effect qualifier
  is `EFFECT.` before the operation; the parenthesized argument list is
  mandatory (`perform get()` for zero arguments). `resume` also requires its
  parentheses (`resume(x)`).
- Effect names in `effects` lists: the parser pre-scans the token stream for
  `effect IDENT` pairs before parsing. Any such pair anywhere in the module
  makes `IDENT` a legal effect name in `effects` lists and `perform`
  qualifiers, including uses before the declaration. A name that is neither a
  closed effect keyword nor pre-scanned is `SYN-UNKNOWN-EFFECT`; its expected
  list contains the 11 closed effect keywords plus the declared user effect
  names in first-seen order. The `effects` list syntax is otherwise unchanged
  and still rejects duplicate names (`SYN-DUPLICATE-EFFECT`).

Canonical printing (`themis-parse` and canonical text) prints the new forms as
accepted, with the existing C2 glue rules:

- `secret T`; `refine T where <expr>` (for example `refine Int where it ge 0`);
  `refine` always prints `where`.
- `array Int n`; `dependent fn keep (n: Int, xs: array Int n) -> array Int n
  effects none do`; `dependent fn (Int) -> Int`.
- `impl special [t] Show for t do` and ordinary `impl Show for Int do`.
- `detached task bg do` / body / `end`.
- `effect state do`, then each operation like a trait signature
  (`  fn get () -> Int effects none`), then `end`.
- `handler EXPR with { return v -> v, get() -> resume(42) }`; clauses are
  separated by `, `, no trailing comma, and braces keep `{ ` / ` }`.
- `perform state.get()`, `perform get()`; `resume(42)` with no space between
  `resume` and `(`.
- User effect names in `effects` lists print by identifier spelling in declared
  order (`effects state, memory_mutate`).
- All new keywords are in the canonical printer's reserved-word set, so the
  spacing rule for `(` after a non-keyword name is not applied to `resume`.
  Canonical text for grammar v1.3 positive samples round-trips and is
  idempotent.

### 1.4 AST mapping

All parser AST is public from `themis_parser` in
[`compiler/crates/parser/src/ast.rs`](../../compiler/crates/parser/src/ast.rs).

- `Item::Effect(EffectDecl { name: Ident, ops: Vec<TraitSig>, span: Span })`.
  Operations reuse `TraitSig` (name, generic and lifetime parameters, parameters,
  return type, effects, `dependent`, span). `EffectDecl` is also a module-level
  item inside `low_level` blocks. The structural symbol table adds
  `SymbolKind::Effect` (`"effect"`) with child `fn` symbols for each operation
  and `param` symbols under those operations; `symbols_to_json` emits the same
  shape as other declarations. `SymbolKind::Effect` is a new kind string and is
  mapped to `"type"` by the agent query projection.
- `Type::Secret { inner, span }` and `Type::Refined { base, predicate, span }`.
- `Type::Array.size` remains an `Ident`; the parser accepts an `INT` token or an
  `IDENT` token in that position. An integer literal is stored as its raw token
  text in `size.name`.
- `Type::Fn.dependent`, `FnDecl.dependent` and `TraitSig.dependent` are booleans;
  `dependent` is canonicalized before `fn`.
- `ImplDecl.special` is a boolean.
- `Stmt::DetachedTask { name: Ident, body: Vec<Stmt>, span: Span }`.
- `ExprKind` additions: `Declassify { expr }`, `Handler { body, clauses }`,
  `Perform { effect: Option<Ident>, op: Ident, args }`,
  `Resume { value }`.
- `HandlerClause::Return { binding, body, span }` for `return IDENT -> EXPR` and
  `HandlerClause::Op { op, params, body, span }` for `OP(params) -> EXPR`.

The new expression forms are first-class `ExprKind` variants (not `ExprExt`),
so downstream matches are exhaustive over real constructs. V1 nodes are
unchanged.

### 1.5 Malformed forms and syntax diagnostics

No new `SYN-*` template is introduced. The parser reuses these existing rows:

| Malformed input | Diagnostic | Expected / actual example |
|---|---|---|
| `refine Int)` (missing `where`) | `SYN-EXPECTED-TOKEN` | expected `["where"]`, actual `")"` |
| `handler 1 { ... }` (missing `with`) | `SYN-EXPECTED-TOKEN` | expected `["with"]`, actual `"{"` |
| `handler 1 with { get -> 1 }` (missing `(`) | `SYN-EXPECTED-TOKEN` | expected `["("]`, actual `"->"` |
| `handler 1 with { return -> 1 }` (missing binding) | `SYN-EXPECTED-IDENT` | expected `["IDENT"]`, actual `"->"` |
| `handler 1 with { get() 1 }` (missing `->`) | `SYN-EXPECTED-TOKEN` | expected `["->"]`, actual `"1"` |
| `handler 1 with { }` (empty clause list) | `SYN-EXPECTED-TOKEN` | expected `["handler clause"]`, actual `"}"` |
| `handler 1 with { get() -> 1, }` (trailing comma) | `SYN-EXPECTED-IDENT` | expected `["IDENT"]`, actual `"}"` |
| two `return` clauses | `SYN-UNEXPECTED-TOKEN` | expected `["at most one return clause in one handler"]`, actual `"return"` |
| `effects Unknown` (undeclared) | `SYN-UNKNOWN-EFFECT` | expected effect keywords + declared effects, actual `Unknown` |
| `detached do ... end` (missing `task`) | `SYN-EXPECTED-TOKEN` | expected `["task"]`, actual `"do"` |
| `effect state fn ...` (missing `do`) | `SYN-EXPECTED-KEYWORD` | expected `["do"]`, actual `"fn"` |
| `dependent Int` in type position (missing `fn`) | `SYN-EXPECTED-TOKEN` | expected `["fn"]`, actual `"Int"` |
| `impl [t] special ...` (misplaced `special`) | `SYN-RESERVED-KEYWORD` | actual `"special"` |
| `perform get` (missing argument parentheses) | `SYN-EXPECTED-TOKEN` | expected `["("]`, actual `"newline"` |
| `resume 1` (missing parentheses) | `SYN-EXPECTED-TOKEN` | expected `["("]`, actual `"1"` |
| `array Int)` (missing size) | `SYN-EXPECTED-TOKEN` | expected `["INT", "IDENT"]`, actual `")"` |
| a new keyword used as identifier, e.g. `let handler = 1` | `SYN-RESERVED-KEYWORD` | actual `"handler"` |
| bare module-level `handler h = 1` (former excluded witness) | `SYN-UNEXPECTED-TOKEN` | actual `"handler"` |

All codes above are existing rows of
[`spec/grammar/diagnostics.md`](../grammar/diagnostics.md). Grammar v1.2
fixtures continue to parse and canonicalize unchanged. The seven promoted words
are no longer excluded; the tracked C2 reject `handler h = 1` is still rejected,
now with `SYN-UNEXPECTED-TOKEN`, and
`tests/ownership/concurrency/cc_out_of_subset_detached` keeps its malformed
`detached do` source and now expects `SYN-EXPECTED-TOKEN` (expected `task`).

## 2. Execution tiers and TIR lowering limits

### 2.1 Feature-to-tier table

| Construct | Syntax tier (lexer/parser/canonical/symbols) | Static tier (`themis-check`) | Execution tier (`themis-post-run`) | V1 TIR lowering (`themis-lower` / `themis-build`) |
|---|---|---|---|---|
| `secret T` | Accepted, canonical, symbol table unchanged | Label flow checked (section 3) | No label enforcement; type annotations have no runtime effect | Erases to base type `T` |
| `declassify expr` | Accepted, canonical | Explicit label lowering; checked as the only declassification (section 3) | Outside the runtime subset: `POST-RUN-UNSUPPORTED` when reached | Lowers as its operand (identity) |
| `refine T where <expr>` | Accepted, canonical | Bounded refinement check (`TYP-MISMATCH`) (section 4) | No refinement enforcement; the predicate is not evaluated | Erases to base type after static acceptance; predicate not lowered, but unsupported constructs inside it are still rejected by the guard |
| `array T n` with identifier `n` | Accepted, canonical | Enforced by the refinement/dependent pass (`TYP-ARRAY-SIZE`) (section 4) | No size enforcement | Rejected: identifier-indexed array size |
| `dependent fn` | Accepted, canonical | Enforced by the refinement/dependent pass (`TYP-ARRAY-SIZE`) (section 4) | Marker accepted with the declaration shape of section 5.3.1; no dependent typing | Rejected: dependent fn declaration, signature or type |
| `effect NAME do ... end` | Accepted, canonical, `effect` symbols | Declarations accepted and skipped by the V1 typed declaration stream; user effect names flow through as effect strings | Declarations validated and used for operation resolution (section 5.3); executed | Rejected: user effect declaration; user effect names in `effects` lists also rejected |
| `handler`, `perform`, `resume` | Accepted, canonical | Conservative, partial checks (section 5.2); not a full effect-type check | Executed: deep, replay-based handlers (section 5.3); declared subset only | Rejected |
| `impl special ...` | Accepted, canonical | Coherence and selection checked (section 6) | Trait and impl items are outside the runtime subset: `POST-RUN-UNSUPPORTED` at module build | Rejected: `impl special` |
| `detached task NAME do ... end` | Accepted, canonical | Body checked as a task body returning `Unit` (non-unit `ret` is `TYP-RETURN-MISMATCH`); explicit scope escape (section 7.2) | Executed: a real OS thread per task with real joins (section 7.3); body must return `Unit` | Rejected: detached task |

A construct's execution support is limited to the tier named in the table. In
particular:

- IFC and refinement/dependent checks are front-end static checks over the build
  AST. The resolved typed/TIR stream erases the labels and predicates, and the
  verifier does not re-check them.
- Trait specialization is a static coherence and selection feature. It has no
  TIR representation and no runtime dispatch tier in this artifact.
- Effect declarations, handler expressions, `perform`, `resume` and detached
  tasks have an execution path only through `themis-post-run`, which consumes
  the parser AST directly. They have no TIR, VM, LLVM or native executable
  path, and no verifier obligation coverage.
- A program that passes `themis-check` can still be rejected by TIR lowering
  (for example any program using `impl special`, `dependent fn`,
  identifier-indexed arrays, handlers or detached tasks) or rejected by
  `themis-post-run` (for example a construct outside its declared runtime
  subset).

### 2.2 Syntax tier

The lexer, parser, canonical printer and structural symbol table implement the
complete surface of section 1. V1 source continues to parse and canonicalize
byte-identically; all existing golden, conformance, round-trip and determinism
suites pass.

### 2.3 Static tier: `themis-check`

`themis-check` is the command-line entry point of `themis-typeck`. In this
artifact it performs:

- the V1 checks, unchanged, over all modules of the build;
- the post-V1 information-flow check of section 3 (`TYP-MISMATCH`);
- the post-V1 refinement and bounded dependent check of section 4;
- the post-V1 trait specialization coherence and selection rules of section 6
  (`COH-OVERLAP`, with selection recorded in `impl_selection`);
- conservative, partial typing of handler, `perform`, `resume` and detached-task
  forms (sections 5.2 and 7.2), which is not a full static effect or scheduling
  semantics. Operation-clause parameters are opaque inference variables in the
  static tier, and a detached-task body is checked with return type `Unit`.

`themis-check` does not validate the runtime structure of effect declarations
and handler clauses (declared operation names, arities, duplicate clauses,
effect uniqueness) and does not schedule or execute anything; those belong to
the runtime tier of section 5.3. The V1 TIR lowering guard of section 2.4 runs
after `themis-check` in the lowering command path.

The runtime host builtins of section 5.3.1 (`join_tasks`, `sleep_ms`,
`thread_id`, `yield_now`) are not in the static value namespace of
`themis-check`; a program that calls them is parse-valid and runtime-valid but
draws `TYP-UNKNOWN-NAME` from `themis-check`. The runtime suites therefore gate
on `themis-parse` acceptance plus `themis-post-run` behaviour, not on a
`themis-check`-clean module (section 9.3).

### 2.4 TIR lowering limits

V1 TIR lowering (`themis-lower` and `themis-build`) has no representation for
most post-V1 constructs. It applies these rules:

1. **Erasure.** `secret T` and `refine T where <expr>` type wrappers erase to
   their base type `T` (matching V1 type resolution). `declassify expr` lowers
   as its operand (runtime identity).
2. **Guarded rejection.** The lowering command (`themis-lower` / `themis-build`)
   runs a post-V1 construct guard over the parsed module before lowering. If a
   construct with no V1 TIR semantics is present, lowering fails with an error
   message beginning with:

   ```text
   unsupported post-V1 construct in V1 TIR lowering: <construct>
   ```

   The guarded constructs are: user effect declarations `effect NAME do ...`;
   user-defined effect names in `effects` lists (only the closed V1 effect
   keyword set is lowerable); `impl special ...`; `dependent fn` declarations,
   trait signatures and function types; identifier-indexed array sizes
   `array ... n`; detached tasks; handler expressions; `perform` expressions;
   and `resume` expressions.
3. **Scope of the guard.** The guard scans module items, types, function
   signatures and bodies, expressions, statements, const initializers, low-level
   blocks and refinement predicates. It reports the first unsupported construct
   in source order. An unsupported expression inside a refinement predicate is
   still rejected even though the predicate itself is not lowered. An array
   size whose text is non-empty and consists only of ASCII digits and
   underscores is not rejected by this guard; any other size identifier is
   rejected as identifier-indexed.
4. **Why rejection rather than dropping.** The conservative typed stream
   carries a handler as its body and a `perform` argument as a tuple (for
   example); without the guard, clauses, effect declarations, specialization
   markers or detached-task boundaries would be silently dropped and the program
   would be miscompiled. The guard therefore fails closed.

A program that uses only lowerable post-V1 constructs (`secret`, `refine`,
`declassify` and otherwise V1 code) lowers to V1 TIR with labels and predicates
erased. A program using any guarded construct has no V1 TIR, bytecode, LLVM or
native lowering in this artifact. `tir-lower` unit tests assert both the erasure
path and the rejection messages.

### 2.5 Declared non-execution tiers

- There is no separate post-V1 bytecode, TIR schema extension, verifier pass,
  LLVM lowering or native executable path for effects, handlers, detached
  tasks, specialization, refinement predicates or IFC labels.
- The post-V1 runtime `themis-post-run` is not a V1 compiler tier and does not
  lower to TIR. V1 suites and gates do not depend on it.
- The V1 supported subset is unchanged. A post-V1 construct is not a V1
  conformance feature merely because `themis-parse` accepts it.

## 3. Information-flow control

### 3.1 Syntax and AST

- `secret T` is a type prefix (`Type::Secret { inner, span }`). It takes a full
  `type` as its base (section 1.3). It is right-associative.
- `declassify expr` is a unary prefix expression
  (`ExprKind::Declassify { expr }`). It is the only explicit declassification
  form.
- The type layer treats `secret T` as its base type `T` for ordinary V1 typing;
  the IFC pass is a separate build-wide check over the parsed AST
  (`compiler/crates/typeck/src/ifc.rs`).

### 3.2 Labels

A label is `Public` or `Secret`.

- A value type is secret-labelled when it is `secret T`, is a refinement over a
  secret type, or contains a `secret` anywhere in its value shape: record
  fields, enum payloads, tuple/array/slice/linear/atomic/borrow elements or
  generic type arguments. Function types are not secret data: a function value
  is public even when it accepts or returns secret values. The build index
  resolves named record and enum declarations (cycle-guarded), so
  `record vault { hidden: secret Int, shown: Int }` is secret-labelled.
- Expressions are labelled by the two-point lattice `Public < Secret`:
  literals, `unit` and function names are public; an identifier takes its
  binding label (or the declared const type label); `add`/`sub` and the other
  operators, tuples, array and record literals, `field`, `borrow`, `move`,
  `atomic`, `if` and `match` join their operand labels. `if` and `match`
  results also join the condition/scrutinee label, so a value selected by a
  secret condition is secret. `declassify expr` is the only explicit lowering:
  the operand is still analyzed (nested calls are checked) and the result is
  public.
- The control label (program counter, PC) starts public in every function body.
  It becomes secret while evaluating the branches of an `if` whose condition is
  secret, the arms of a `match` whose scrutinee is secret, and the clauses of a
  `handler` installed under a secret PC. Region and scope blocks propagate the
  PC to their body.

### 3.3 Sinks and flow rules

Sinks are: an annotated `let`; assignment (whole local or field); `ret`; atomic
store and CAS; call, effect-operation and panic arguments; the result and
arguments of unknown or indirect callees; and const initializers. A flow into a
sink of label `target` is allowed when both the source label and the PC are at
most `target` (`Public < Secret`):

- source secret at a public sink -> explicit-flow `TYP-MISMATCH`;
- secret PC at a public sink -> implicit-flow `TYP-MISMATCH`;
- `secret` sinks accept public and secret values;
- unannotated `let` bindings infer their label from the initializer and the PC
  and are not rejected at the binding; using them at a public sink is rejected.

### 3.4 Calls and fail-closed rules

- Named calls: a secret argument is allowed only when the corresponding
  declared parameter type is secret-labelled, for every candidate signature of
  that arity. The result label is the callee's declared return label (joined
  over candidate signatures).
- Builtins, unresolved callees and indirect calls through function values
  reject secret arguments (fail-closed). The result of a builtin or unresolved
  call is tainted by its arguments; the result of an indirect call uses the
  local's declared function return label, or `Secret` when the function type is
  unknown.
- Enum variants (`just(x)`, `ok`/`err`/`some`/`none`) are pure constructors:
  their result is labelled by payload labels and declared payload types, not
  treated as a call sink. `ok(secret)` stays secret; returning it where a
  public `Result` is expected is rejected.
- Effect operations: `perform OP(args)` checks arguments against the declared
  operation parameter types from `effect` declarations (all matching signatures
  must accept the argument); the result label is the declared operation return
  label, or the join of arguments when no signature matches. Handler `return`
  clauses bind the body's result label; operation clauses bind parameters with
  labels from the declared operation signatures (any candidate that marks the
  parameter secret taints it).
- Fail-closed observable operations under a secret PC are rejected with an
  implicit-flow diagnostic: calls, `dispatch`, indirect calls, `perform`,
  `resume`, handler installation, allocation, atomic store/CAS, panic, module
  load/unload/checkpoint, and task creation (`task` and `detached task`).
- Task bodies run with a public PC and the enclosing binding labels. A task
  write to a public target from a secret source is rejected, and outer labels
  are unchanged because accepted task writes cannot downgrade a label. A
  detached-task body has return type `Unit`; `ret` inside it is checked against
  that public target.
- A secret PC is never cleared except by `declassify` on the value feeding a
  sink.

### 3.5 Diagnostics

The IFC check emits `TYP-MISMATCH` (category `type`) for every flow not allowed
by the fragment. No new diagnostic code is introduced. The check is
conservative and fail-closed: an unresolved or unsupported case is rejected
rather than accepted.

### 3.6 Tier boundaries and limits

- The IFC check is a source front-end check over the build AST. The resolved
  TIR/typed stream erases secret labels, and the verifier does not re-check
  them.
- Labels are per-value, not per-field: reading any field of a secret record
  yields a secret value, and writing one secret field of a public record is
  rejected (no field-level declassification). In
  `record vault { hidden: secret Int, shown: Int }`, reading `v.shown` is
  conservatively rejected as secret.
- Generic parameters are not secret-polymorphic: a `secret` argument to a
  generic parameter `x` is rejected; write an explicit `secret T` signature.
- There is no flow-sensitive branch refinement or path sensitivity beyond the
  PC join, and no implicit-flow label for call return values based on the
  call-site PC (a public callee under a secret PC is already rejected as an
  observable call).
- Label flow is not interprocedural for effects: an effect performed inside a
  callee is checked at the callee's `perform` sites.
- Secret labels on function values are tracked only from the local's declared
  type (`secret fn ...`); the result of an indirect call whose function type has
  no local annotation is treated as secret (fail-closed).
- Calls through a local annotated with a non-function type do not poison the
  result; the type checker reports `TYP-NOT-CALLABLE` for such a call.
- Secret labels are not propagated through `resume` or handler frames beyond
  the declared operation parameter and return labels; handlers installed under
  a secret PC are rejected.
- `declassify` is outside the `themis-post-run` runtime subset and fails with
  `POST-RUN-UNSUPPORTED` when execution reaches it. Type annotations carrying
  `secret` have no runtime effect; the runtime does not enforce IFC labels.
- In V1 TIR lowering, `secret T` erases to `T` and `declassify` is the identity
  on its operand after the static check.

## 4. Refinement and bounded dependent fragment

### 4.1 Syntax and AST

- `refine T where <expr>` is `Type::Refined { base, predicate, span }`. The
  predicate is a full expression in which `it` is bound to the refined value.
  The predicate is preserved in the AST and canonical text (section 1.3).
- `array T n` is `Type::Array { elem, size, span }`, where `size` is the
  identifier `n` (symbolic) or an integer literal. Integer-literal sizes are
  the V1 form; identifier-indexed sizes are the post-V1 dependent slice.
- `dependent fn` marks a module-level function declaration (including an
  exported function) whose signature or body may use a symbolic size; the
  marker is also accepted on trait and effect-operation signatures and on
  function types (section 1.2), where dependent typing is not implemented.
- Both features are checked by a dedicated post-V1 pass over the parsed AST
  (`compiler/crates/typeck/src/refinement.rs`). In the V1 `Ty` model,
  `refine T where P` erases to `T` and an identifier-indexed array size is
  erased to the sentinel size `0`; validity and equality are enforced over the
  AST by the pass, not by `Ty` unification.

### 4.2 Refinement fragment

A refinement predicate is checked only in the following bounded fragment;
anything else is rejected fail-closed.

**Base type.** `T` MUST be `Int`, possibly written through `secret`
(`secret refine Int where P` and `refine (secret Int) where P` are accepted
chains of the same base). A refinement whose base is not `Int` is rejected with
`TYP-MISMATCH`.

**Predicate.** `P` MUST be a boolean combination (`and`, `or`, `not`) of
comparisons (`eq`, `ne`, `lt`, `le`, `gt`, `ge`) between affine integer
expressions over `it` and integer constants. The affine expressions are: `it`,
integer literals, `add`, `sub`, multiplication by a constant, and constant
`div` or `rem`. Any other identifier (including locals and consts), calls,
non-linear `it * it`, division by `it`, or non-integer operators are outside
the fragment and rejected with `TYP-MISMATCH`.

**Proving.** A predicate is compiled to a finite union of inclusive `i64`
intervals (`IntSet`): comparisons become half-lines or singleton intervals,
`and` is intersection, `or` is union, and `not` is complement in
`[i64::MIN, i64::MAX]`. A value expression is abstracted to an interval set:
literals are singletons, local bindings carry their current set, arithmetic
uses interval arithmetic (overflow, non-constant division or remainder widen to
unconstrained), `if` and `match` union branches, and a call whose declared
return type is refined yields the callee's predicate set (intersection over
candidates if all candidates are refined, otherwise unconstrained). An
obligation `actual <= expected` holds iff the actual interval set is a subset
of the expected predicate set. Anything unproven is rejected with
`TYP-MISMATCH`; there is no warning-only mode.

**Where refinements are accepted.** A refined type is accepted only as a
top-level value type in: module-level function parameters and returns, `let`
annotations (and assignment targets via those), `const` declarations and
record field declarations. Refined types in nested positions (array, slice,
tuple, record type, function type or type arguments), trait and effect
signatures, impl method signatures, impl heads, enum payloads and allocation
types are rejected as outside the fragment (`TYP-MISMATCH`).

**Proof obligations.** The checker enforces a refinement at:

- `let` annotations (the initializer must satisfy the declared refinement);
- assignment to a refined local and assignment to a refined record field;
- `ret` against the declared return type;
- call arguments against refined declared parameter types (all candidate
  signatures of that arity);
- record-literal fields whose declared field type is refined;
- `const` initializers;
- `convert_to` targets.

Flow sensitivity: immutable `let` bindings and parameters keep their value
sets; a refined binding uses its predicate set; a mutable unrefined `Int`
binding accumulates the union of written values; task bodies widen all visible
bindings before continuing (refined to predicate set, otherwise unconstrained)
so concurrent writes cannot be used to prove a false refinement.

### 4.3 Bounded dependent/indexed-array fragment

`array T IDENT` introduces a symbolic array length and `dependent fn` marks a
module-level function whose signature or body may use it. The fragment is:

- **Where symbolic sizes are allowed.** Symbolic sizes are allowed only at
  top-level value positions of a module-level `dependent fn` (including an
  exported function): parameters, the return type and `let` annotations in its
  body. Nested symbolic sizes (array element, slice, tuple, record type,
  function type or type arguments), record fields, enum payloads, `const`
  declarations, impl heads, trait and effect signatures, impl methods and
  non-dependent functions reject identifier-indexed sizes with
  `TYP-ARRAY-SIZE`.
- **Legal size identifiers.** A symbolic size identifier MUST name an earlier
  `Int` parameter of the same declaration (parameters are processed in
  declaration order) or, in the body, an in-scope immutable `Int` binding (an
  immutable `let`, or an `Int` parameter that is never reassigned anywhere in
  the body). Unknown identifiers, non-`Int` bindings, mutable `let` bindings and
  reassigned size parameters (including through an immutable alias such as
  `let k = n`) are rejected with `TYP-ARRAY-SIZE`. `dependent` without any
  symbolic size is accepted vacuously.
- **Size-parameter immutability.** A size parameter is immutable in this
  fragment: assigning to a parameter that is used as a size parameter (directly
  or through an alias) is rejected with `TYP-ARRAY-SIZE`.
- **Size obligations.** Size obligations are checked at `let` annotations
  (`let a: array Int n = value`: the declared symbolic size must equal the
  value's length), `ret` against the declared return type, assignment to an
  array-typed local (including unannotated locals whose inferred array length
  is tracked), and call arguments of dependent functions: the caller's argument
  for the callee's size parameter is compared with the argument array's length.
- **Bounded equality.** Two lengths are equal when both are the same exact
  singleton (`3` and `3 add 0`), or when both have the same symbolic identity
  (`n` and an alias `k = n`, or a parameter `array Int n` forwarded to
  `first(n, xs)`). Different symbols (`m` vs `n`), a symbol versus an unknown or
  constant, an unannotated, field or call length for a symbolic size, and an
  arithmetic size expression are unproven and rejected with `TYP-ARRAY-SIZE`.
- **Dependent call results.** The return value of a dependent call whose return
  type is `array Int n` gets the caller-side length from the corresponding size
  argument, so `identity(2, array(1, 2))` can be returned as `array Int 2`.
- **Literal sizes.** Literal-versus-literal length mismatches keep the V1 `Ty`
  unification diagnostic (`TYP-MISMATCH`); this pass only adds
  `TYP-ARRAY-SIZE` for symbolic relations, non-dependent contexts and invalid
  size bindings.
- **Erased `Ty` representation.** The V1 `Ty` model has no symbolic array size.
  An identifier-indexed size is erased to the sentinel size `0` when resolving
  types, and `unify` treats a `0` size as a wildcard. Validity and equality are
  enforced over the AST by this pass; `Ty`-only consumers do not re-derive them
  and type error text for such types may show `array T 0`.

Integer-literal array sizes remain the V1 form and are not affected by this
fragment.

### 4.4 Diagnostics

- Refinement failures (base not `Int`, predicate outside the fragment, an
  unproven obligation) emit `TYP-MISMATCH`.
- Dependent/indexed-array failures (symbolic size outside a `dependent fn`,
  unknown or non-`Int` size binding, mutable or reassigned size parameter,
  unproven or mismatched symbolic size) emit `TYP-ARRAY-SIZE`; literal size
  mismatches keep V1 `TYP-MISMATCH`.
- No new diagnostic code is introduced. Both are existing registry codes owned
  by [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md).

### 4.5 Tier boundaries and limits

- The refinement and dependent checks are bounded affine-interval and symbolic
  identity analyses over the source AST. The proof engine is not an SMT solver:
  disjunctions that are not interval unions or that need relational reasoning
  (`x + y <= 10`) are not proven and are rejected, never accepted unsoundly.
  `div`/`rem` with a non-constant divisor or on non-singleton intervals, and
  overflowing arithmetic, widen to unconstrained.
- There are no function summaries beyond declared refined return types and no
  loop or recursion invariants (the language has no loops; recursion is not
  summarized). A refined function return contract is trusted at call sites
  because the callee body is checked against the same contract; there is no
  separate summary checking for recursive calls.
- Refinement predicates are not compared for trait or impl signature
  conformance, because refined types are rejected in trait and impl
  signatures. Generic parameters, records with generic refinement fields and
  enum payload refinements are outside the fragment.
- The dependent layer is a declared bounded indexed-array slice, not general
  dependent types: there is no indexed-array element type family (`array T n`
  element type is fixed), no vector concatenation or slice type arithmetic, no
  length-indexed pattern matching, no `n + 1` in result types, no dependent
  records, enums or traits, and no dependent indexing expressions (symbolic
  sizes are checked at bind, return, assignment and call boundaries, not at
  array reads). There are no refinements on array lengths other than symbolic
  equality with a parameter or local identity, no interval reasoning about
  sizes, and no trait, impl or effect dependent conformance (symbolic sizes are
  rejected in trait and effect signatures and impl methods; dependent functions
  are module-level only).
- Size identity is symbolic only for a single identifier or an immutable alias
  of an identifier (`let k = n`); arithmetic size expressions such as `n add 1`
  have no symbolic identity and are unproven as sizes.
- Refinements and symbolic sizes are erased in the V1 `Ty` model and in TIR.
  This is a source front-end check and is not re-derived by the verifier.
- Programs that use only `refine` and lowerable constructs lower to V1 TIR with
  the refinement erased to its base type. V1 TIR lowering rejects
  `dependent fn` declarations, signatures and types, and identifier-indexed
  array sizes, with `unsupported post-V1 construct in V1 TIR lowering: ...`
  (section 2.4), even when the static pass has accepted the program.
  Therefore the bounded dependent/indexed-array slice has a static tier but no
  V1 TIR, `themis-post-run`, VM, LLVM or native tier.
- `themis-post-run` does not enforce refinement or size semantics; type
  annotations are ignored and predicates are not evaluated. Only `themis-check`
  enforces this fragment.

## 5. User-defined effects and effect handlers

### 5.1 Syntax and AST

- Effect declaration: `Item::Effect(EffectDecl)` -
  `effect NAME do fn OP(params) -> T effects ... end ... end`. Operations have
  the trait-signature shape (name, generic and lifetime parameters, parameters,
  return type, effects, `dependent` flag, span).
- Handler expression: `ExprKind::Handler { body, clauses }` -
  `handler EXPR with { return IDENT -> EXPR, OP(params) -> EXPR }`. There is at
  least one clause, at most one `return` clause, no trailing comma, and
  operation parameters are bare identifiers.
- Operation invocation: `ExprKind::Perform { effect, op, args }` -
  `perform OP(args)` or `perform EFFECT.OP(args)`; parentheses are mandatory.
- Resumption: `ExprKind::Resume { value }` - `resume(EXPR)`.
- Declared effect names may appear in `effects` lists (section 1.3).
- The structural symbol table records `SymbolKind::Effect` and child symbols
  for operations and their parameters (section 1.4).

### 5.2 Static tier: `themis-check`

`themis-check` accepts these forms and gives them conservative, partial static
support; it does not implement a full static effect system and does not reject
these forms with `TYP-UNSUPPORTED`. Its behavior is:

- Effect declarations (`effect NAME do ... end`) are accepted; they are skipped
  by the V1 typed declaration stream, and declared effect names in `effects`
  lists flow through as effect strings.
- Handler expressions (`handler ... with { ... }`): the handled body is
  checked; the `return` clause determines the type of the handler expression
  (without a `return` clause the body type is used); each operation clause is
  checked with its parameters bound to fresh opaque inference variables and
  its body checked without an expected type. The operation signature is not
  resolved at the clause, so arithmetic or other typed operators on a clause
  parameter can draw `TYP-OPERATOR-MISMATCH` even though `themis-post-run`
  executes the program.
- `perform`: arguments are checked; the result type is left open (`Ty::Error`,
  which unifies with any expected type) because operation signatures live in
  post-V1 effect declarations used by the handler runtime.
- `resume(expr)`: the argument is checked; the result type is left open.
- Not checked statically by the current tier: whether a `perform` or a handler
  clause names a declared effect or operation, operation arity agreement,
  handler presence for an operation (an unhandled `perform`) and the
  replay-purity precondition. Those are runtime validations in section 5.3
  (`POST-RUN-UNKNOWN-EFFECT*`, `POST-RUN-*-ARITY`,
  `POST-RUN-AMBIGUOUS-EFFECT-OP`, `POST-RUN-UNHANDLED-PERFORM`,
  `POST-RUN-REPLAY-UNSAFE`).
- The runtime host builtins (`join_tasks`, `sleep_ms`, `thread_id`,
  `yield_now`) are not in the static value namespace and are reported as
  `TYP-UNKNOWN-NAME` by `themis-check`. A fixture that uses them is parse-valid
  and runtime-valid but not `themis-check`-clean.
- IFC (section 3) is enforced in `themis-check` and walks handler, `perform`,
  `resume` and detached-task forms. The IFC pass is a separate concern from
  effect-structure validation.

No new diagnostic code is introduced by the handler surface. A program that
passes `themis-check` may still fail `themis-post-run` with a `POST-RUN-*`
code, and a program that passes both cannot be lowered to V1 TIR if it uses
these forms (section 2.4). Conversely a runtime-valid program can draw the
conservative static diagnostics above.

### 5.3 Execution tier: `themis-post-run`

`themis-post-run` is the command-line entry point of the `themis-post` crate
(package version `0.0.1`; report schema version `0.1.0`). It is std-only Rust,
carries `#![forbid(unsafe_code)]`, has no third-party dependency and no FFI, and
consumes the `themis_parser` AST directly. It does not depend on TIR, the VM,
LLVM or the type checker. It is not a V1 compiler tier.

#### 5.3.1 Declared executable subset

| Area | Supported | Notes |
|---|---|---|
| Items | `fn` (top level and inside `low_level`), `export version N fn ...`, `effect NAME do fn OP(...) -> T effects ... end end` | Other items (`record`, `enum`, `trait`, `impl`, `capability`, `grant`, `const`, non-fn `low_level`) are rejected with `POST-RUN-UNSUPPORTED` when the module is built. |
| Statements | `let`, `let mut`, `x = expr` (single identifier), `ret expr`, `expr` statements, `detached task NAME do ... end` | `scope`, `task`, `region`, `checkpoint`, `load`, `unload` and field assignment are rejected with `POST-RUN-UNSUPPORTED`. A detached task body must return `Unit`: `ret expr` there must yield `Unit`, otherwise `POST-RUN-TASK-RET`. A second `let` of the same name in one block is `POST-RUN-DUPLICATE-DECL`; shadowing a parameter or a name from an enclosing environment is allowed. Function parameters are assignable; a local `let` binding needs `let mut` to be assigned (`POST-RUN-ASSIGN-IMMUTABLE` otherwise). |
| Expressions | `Int`, `Bool`, `Text`, `Unit`, identifiers, `( ... )`, `move`, tuples, infix `add/sub/mul/div/rem/eq/ne/lt/le/gt/ge/and/or`, `not`, `if ... then ... else ...`, `match` over wildcard/identifier/int/string/bool patterns, calls, function values, `panic CLASS expr`, `handler`, `perform`, `resume` | `Float`, records, arrays, borrow, atomics/alloc/load/store/cas, `dispatch`, field access, `propagate`, `attenuate`, `convert_to`, `declassify` are rejected when reached (`POST-RUN-UNSUPPORTED`). |
| Host builtins | `join_tasks() -> Int`, `sleep_ms(Int) -> Unit`, `thread_id() -> Int`, `yield_now() -> Unit` | Declared runtime surface (section 5.3.5 and section 7.3). |
| Entry | `fn main() -> T` (or `--entry NAME`), no parameters | A module without the entry function fails with `POST-RUN-NO-ENTRY` before executing anything; parameters fail with `POST-RUN-ENTRY-ARITY`. |

Types are dynamic at runtime: the checks the runtime itself performs before or
during execution are effect-structure validation (section 5.3.2), the
replay-safety check (section 5.3.4), dynamic type checks and the block-scope
and task rules above. The runtime is the execution tier, not a typechecker, and
does not invoke `themis-typeck`; a module does not have to be
`themis-check`-clean to execute. The runtime rejects unsupported constructs
when execution reaches them, so an unreached unsupported branch does not fail a
run. Effect-structure errors are checked over every function body at module
load. Type annotations are ignored by the dynamic runtime: `let`, parameter and
return types (including `secret T` and `refine T where ...`) do not affect
execution, a refinement predicate is never evaluated, IFC is not enforced and a
`dependent fn` marker has no effect. `declassify` is outside the subset and
fails with `POST-RUN-UNSUPPORTED` when reached, as do value-level constructs
outside the subset (records, enums, arrays, allocators/regions, `dispatch`,
borrows, atomics). Capability, grant, const, record, enum, trait and impl
module items (including `impl special`) are rejected when the module is built
with `POST-RUN-UNSUPPORTED`. The runtime does not enforce the static checks of
sections 3, 4 and 6.

#### 5.3.2 Effect structure validation

An effect is declared as
`effect E do fn OP(p1: T1, ...) -> R effects ... end ... end`. Before executing
any function, the runtime records each effect's declared operation names and
arities and validates:

- effect names and function names are unique in a module
  (`POST-RUN-DUPLICATE-EFFECT`, `POST-RUN-DUPLICATE-FN`);
- operation names are unique within one effect (`POST-RUN-DUPLICATE-EFFECT-OP`);
- every `perform OP(args)` or `perform E.OP(args)` names a declared effect (when
  qualified) and a declared operation (`POST-RUN-UNKNOWN-EFFECT`,
  `POST-RUN-UNKNOWN-EFFECT-OP`);
- a qualified perform's effect must declare that operation; an unqualified
  perform is ambiguous when several effects declare the same operation name and
  must be qualified (`POST-RUN-AMBIGUOUS-EFFECT-OP`);
- the argument count of `perform` equals the declared operation arity
  (`POST-RUN-EFFECT-ARITY`);
- every handler clause names a declared operation
  (`POST-RUN-UNKNOWN-EFFECT-OP`), binds exactly the declared arity
  (`POST-RUN-HANDLER-ARITY`), and no operation clause is duplicated in one
  handler (`POST-RUN-DUPLICATE-HANDLER-CLAUSE`);
- a handler has at least one clause and at most one `return` clause; the parser
  enforces the upper bound and the lower bound, and the runtime checks the
  clause shape (`POST-RUN-HANDLER-SHAPE`).

Operation matching is **by operation name**: handler clauses have no effect
qualifier in the surface syntax. A qualified `perform E.OP(args)` matches a
clause `OP(...)` regardless of which effect declared `OP`; the effect qualifier
is checked against the declarations, not against the clause. For an unqualified
perform, the operation name must be declared by exactly one effect. Declared
result types and effect sets of operations are recorded by the parser but are
not statically checked against handler clauses; handler results are typed
dynamically at runtime. Region handling, capability parameters and effect-row
subtyping are not implemented.

#### 5.3.3 Handler semantics: deep and replay-based

`handler BODY with { return x -> R, OP(p...) -> C, ... }` evaluates `BODY` under
a fresh handler frame. The implementation is a **deep handler** (an operation's
continuation includes the handler itself) with **multi-shot resumption** by
**replay**:

1. `BODY` is evaluated normally. A `perform OP(args)` that reaches this frame
   records a trace entry `(effect?, OP, args)` at the next trace index and is
   dispatched to the frame's matching clause. The clause is evaluated in the
   handler's lexical environment (captured at the `handler` expression) with the
   operation arguments bound to the clause parameters. The handler frame is not
   on the dynamic handler stack while the clause runs: operations the clause
   performs are handled by enclosing handlers, as in standard deep handler
   semantics.
2. If the clause calls `resume(v)`, the runtime pushes a replay level
   `{ prefix_len = idx, value = v }` and re-evaluates `BODY` from its start. For
   each operation at trace index `i`:
   - `i < idx`: the recorded result for index `i` is returned without running
     the handler clause (a recorded return); the runtime verifies the operation
     name, effect qualifier and arguments match the trace, otherwise
     `POST-RUN-REPLAY-DIVERGED` is raised;
   - `i == idx`: `v` is returned;
   - `i > idx`: the operation is dispatched live, appending a new trace entry,
     and its clause may itself call `resume` (a nested replay level with its own
     prefix).
3. When a replayed `BODY` returns normally with value `r`, the frame's `return`
   clause is applied (`return x -> R` evaluates `R` with `x = r`) and the result
   is what `resume` returns to the clause that called it. A body without a
   `return` clause returns `r` unchanged.
4. The value of the handler expression is the value of the last clause that
   handled an operation: after `resume(v)` returns, the clause continues and its
   final value is the result of the handled expression. A clause that never
   calls `resume` aborts the handled computation; its own value is the result of
   the handled expression and the `return` clause is not applied (an abort is
   counted in `stats.handler_aborts`). Because a nested non-resuming clause
   simply produces the value of the enclosing `resume`, deep-handler abort
   composes as in the formal deep-handler semantics: it is not an exception that
   skips enclosing clauses.

Trace management: entering `resume` at index `idx` truncates the trace to
`idx + 1` and records `result[idx] = v`; subsequent live operations append at
`idx + 1, idx + 2, ...`. A second `resume` from the same clause truncates back
to `idx + 1` and re-runs the continuation from the captured operation, so a
clause may resume any number of times and each resumption is an independent
multi-shot invocation. Resumptions of the same handler nested inside one
another use nested replay levels and are independent.

Worked examples (all covered by `tests/effect-handlers`):

- `handler (10 add perform ask()) with { return x -> x, ask() -> resume(5) }`
  evaluates to `15`.
- `handler (perform flip() add perform flip() mul 2) with { return x -> x,
  flip() -> resume(0) add resume(1) }` enumerates all four branches `0, 2, 1, 3`
  and returns `6`; trace entries recorded before the second resumption are
  returned without re-running clauses (`stats.replay_recorded_returns > 0`).
- `handler (10 add perform fail()) with { return x -> x, fail() -> 99 }`
  evaluates to `99` without resuming.
- `handler (if perform ask() eq 0 then 1 else 10) with { return x -> x add 100,
  ask() -> resume(0) add resume(5) }` returns `211`, showing that replay
  re-executes control flow, not a cached suffix.
- An operation performed by a clause is handled by the enclosing handler, and
  `resume` inside a clause returns the final handled result including the
  `return` clause.

Nested handlers, helper functions and threads:

- A handler body may contain nested `handler` expressions, calls to functions
  containing handlers, and `perform` for operations handled by an enclosing or
  nested handler. The dynamic handler stack resolves each operation to the
  innermost frame with a matching clause.
- An operation performed by a handled body that the frame itself does not claim
  is forwarded to the innermost enclosing handler with a matching clause.
  Replaying the body re-executes that forwarded dispatch, so forwarding is
  accepted only through replay-pure enclosing clauses (section 5.3.4). A
  replay-pure enclosing clause is re-dispatched and preserves the deep-handler
  value (`e20_forwarded_outer_pure_clause`: `outer_op` resumes 7, `inner_op`
  resumes 10 and 20, result 44). An enclosing clause that spawns or joins
  tasks, directly or through a helper, makes the inner handler raise
  `POST-RUN-REPLAY-UNSAFE` before its body runs
  (`n21_forwarded_outer_impure_clause`; zero tasks, dispatches and resumes); a
  replay-pure clause that forwards further out to an impure clause is caught
  transitively (`n22_forwarded_chain_impure_clause`).
- A handler frame is per-thread and per-evaluation. A `perform` or `resume`
  cannot cross a thread: a detached task starts with an empty handler stack and
  an empty resume stack. A task that performs an operation with no handler in
  the task fails with `POST-RUN-UNHANDLED-PERFORM`; `resume` in a task fails
  with `POST-RUN-RESUME-OUTSIDE-HANDLER`. Effect operations are thread-local.
- `resume` resolves to the innermost active operation-clause context. A
  `return` clause and a handled body never see a clause's `resume` context (the
  runtime clears the resume stack while evaluating them), so `resume` at those
  positions is `POST-RUN-RESUME-OUTSIDE-HANDLER`. `resume` may be called from a
  helper function invoked by a clause, because the context is dynamic within
  the clause evaluation.

#### 5.3.4 Replay-purity precondition

Replay is a valid implementation of deep multi-shot handlers only if
re-executing `BODY` is observationally pure with respect to state outside the
replay. Before a handler expression runs, the runtime checks its body and its
`return` clause against a conservative static predicate (`replay_safe`):

- A handled body is replay-safe when it contains no `detached task`, no
  structured `scope`/`task`/`region` statement, no `join_tasks()` call, no
  indirect call and no use of a function value.
- Every function it calls directly must itself be replay-safe, checked
  transitively over the module call graph with recursion handled.
- Any nested `handler` expression inside the body must have a replay-safe body
  and replay-safe clauses.
- The handler's own operation clauses are **not** required to be replay-safe:
  they run once per live operation and are not re-executed by a replay (though a
  clause may itself call `resume`, which replays the body).
- The handler's `return` clause **is** required to be replay-safe because it
  runs on every completion of the body, including replay completions.

**Forwarded operations**: an operation performed in the handled body or the
`return` clause that the handler itself does not claim is forwarded to an
enclosing handler. The runtime resolves every such `perform` to its dynamic
handler: through direct calls to module functions transitively (recursion cut by
an in-progress set) and through nested `handler` expressions (a nested
handler's clause names are in scope only while its body is evaluated, not while
its own clauses run); a `return` clause is resolved with the frame's own
clauses excluded, because the frame is off the handler stack while it runs. The
enclosing clause that claims a forwarded operation must itself be replay-pure,
and every operation that clause forwards further out must be claimed by a
replay-pure clause (transitive, with a visited set; a cycle of replay-pure
clauses is safe and any impure clause is caught on its own visit). An operation
claimed by the frame itself stays exempt; an operation claimed by a nested
handler is already covered because the nested handler's clauses must be
replay-pure.

If the check fails, the handler raises `POST-RUN-REPLAY-UNSAFE` before
evaluating its body; this covers both a non-replay-pure body or `return` clause
and a forwarded operation claimed by an enclosing clause that is not
replay-pure. In the forwarded case the refusal happens before any body code
runs, so the enclosing side effect cannot repeat. This is an enforced
precondition, not a warning. The consequence is that a handled body may read the
enclosing function's bindings (including mutable cells), call pure helpers,
perform operations, and contain nested pure handlers, but may not spawn or join
tasks, call `join_tasks`, or pass or call function values. Handler clauses may
spawn and join tasks (they are not replayed) and may read enclosing bindings,
except that an enclosing clause that claims a forwarded operation must itself
be replay-pure as stated above; handler clauses cannot assign because clause
bodies are expressions and the subset has no expression-level assignment.

This is a conservative refusal: there is no continuation-capture or
outer-frame replay-window implementation that would run an impure forwarded
clause exactly once; the unsafe case is refused instead of being silently
re-dispatched.

Because the body is deterministic under this predicate, replay cannot diverge.
The `POST-RUN-REPLAY-DIVERGED` check (trace entry name/effect/argument mismatch
or a missing recorded result) and the trace-order guard are defensive
invariants that remain in the interpreter so a future change cannot silently
return a wrong replay result; they are not reachable for an accepted module in
the current subset.

The runtime chooses replay rather than heap-captured continuations: a
one-shot continuation-capture machine would need a full CPS rewrite and would
not give multi-shot resumption without a persistent machine or copied store;
threads-as-continuations would give only one-shot semantics. Replay keeps a
direct tree-walking evaluator, supports multi-shot resumption, and has the
declared cost of the enforced replay-purity precondition and re-execution work
(bounded by `max_steps`, `max_trace` and `max_resumes`).

#### 5.3.5 Runtime protocol, report, limits and error codes

Command line:

```text
themis-post-run [--json] [--entry NAME] [--max-steps N] [--max-tasks N]
                [--max-call-depth N] [--max-handler-depth N] [--max-trace N]
                [--max-resumes N] [--max-sleep-ms N] FILE|-
```

- `FILE|-` reads a Themis source file or standard input; exactly one input is
  accepted.
- `--json` prints one canonical JSON run report on standard output; otherwise a
  human summary line with the same facts is printed.
- Exit codes: `0` success (`ok: true`); `1` parse or runtime failure (a JSON
  report is still printed with `--json`); `2` usage or I/O error (for example an
  unknown option, missing input, unreadable file or non-numeric limit).
- A parse failure is reported with `phase: "parse"`, `parse_diagnostics`
  holding the parser's own `SYN-*` diagnostics, and no runtime error. Runtime
  and validation failures use `phase: "validate"` or `phase: "run"` with one
  `POST-RUN-*` error.

JSON run report (`schema_version: "0.1.0"`, `runtime: "themis-post-run"`):

| Field | Meaning |
|---|---|
| `ok` | Boolean run outcome. |
| `phase` | `"parse"`, `"validate"` or `"run"`. |
| `schema_version` | `"0.1.0"`. |
| `runtime` | `"themis-post-run"`. |
| `module` | `{name, id}` or `null`. |
| `entry` | Entry function name (default `main`). |
| `result` | Native JSON value of the entry result, or `null` when no result is produced. |
| `error` | `null` or the single run error object with `code`, `message`, and optional `span` (`file`, `start_byte`, `end_byte`, `start_line`, `start_col`, `end_line`, `end_col`) and `panic_class`. |
| `diagnostics` | Array containing the single run error (when any) with its span; `parse_diagnostics` carries parse-phase diagnostics instead. |
| `main_thread` | Real `ThreadId` debug form of the entry thread; empty when no entry thread ran. |
| `tasks` | Per-task records (section 7.3). |
| `stats` | Evidence counters: `steps`, `tasks_spawned`, `tasks_joined`, `handler_frames`, `handler_dispatches`, `handler_aborts`, `resumes`, `replay_runs`, `replay_recorded_returns`, `task_joins_called`. |
| `limits` | Effective limits (`max_steps`, `max_tasks`, `max_call_depth`, `max_handler_depth`, `max_trace`, `max_resumes`, `max_sleep_ms`). |
| `elapsed_us` | Elapsed microseconds since run start (evidence field; not deterministic). |

The handler evidence counters are real interpreter actions, not estimates:
`handler_frames` counts handler expressions entered; `handler_dispatches`
counts operation clauses dispatched live; `handler_aborts` counts clauses that
completed without resuming; `resumes` counts `resume` calls executed;
`replay_runs` counts body re-executions started by a `resume`;
`replay_recorded_returns` counts operations answered from the trace during
replay (no clause run).

Declared limits (reported in every run report and overridable per invocation):

| Limit | Default | Flag | Exceeded error |
|---|---|---|---|
| Steps per thread (expression/statement evaluations, replay included) | 5,000,000 | `--max-steps` | `POST-RUN-STEP-LIMIT` |
| Detached tasks spawned per run | 64 | `--max-tasks` | `POST-RUN-TASK-LIMIT` |
| Call depth per thread | 256 | `--max-call-depth` | `POST-RUN-CALL-DEPTH` |
| Nested handler frames per thread | 64 | `--max-handler-depth` | `POST-RUN-HANDLER-DEPTH` |
| Trace entries per handler frame | 100,000 | `--max-trace` | `POST-RUN-TRACE-LIMIT` |
| Total `resume` executions per run | 65,536 | `--max-resumes` | `POST-RUN-RESUME-LIMIT` |
| `sleep_ms` argument | 10,000 ms | `--max-sleep-ms` | `POST-RUN-SLEEP-LIMIT` |

Limits are checked at the point of use. There is no global wall-clock timeout;
a `join_tasks` or program-exit join blocks until the joined thread finishes, and
tasks that deadlock by user construction block forever (as with any real thread
join).

`POST-RUN-*` error code families:

- Structure and validation: `POST-RUN-DUPLICATE-FN`,
  `POST-RUN-DUPLICATE-EFFECT`, `POST-RUN-DUPLICATE-EFFECT-OP`,
  `POST-RUN-UNKNOWN-EFFECT`, `POST-RUN-UNKNOWN-EFFECT-OP`,
  `POST-RUN-AMBIGUOUS-EFFECT-OP`, `POST-RUN-EFFECT-ARITY`,
  `POST-RUN-HANDLER-ARITY`, `POST-RUN-DUPLICATE-HANDLER-CLAUSE`,
  `POST-RUN-HANDLER-SHAPE`, `POST-RUN-NO-ENTRY`, `POST-RUN-ENTRY-ARITY`,
  `POST-RUN-UNSUPPORTED`.
- Handlers: `POST-RUN-UNHANDLED-PERFORM`, `POST-RUN-RESUME-OUTSIDE-HANDLER`,
  `POST-RUN-REPLAY-UNSAFE`, `POST-RUN-REPLAY-DIVERGED`, `POST-RUN-RESUME-LIMIT`,
  `POST-RUN-TRACE-LIMIT`, `POST-RUN-HANDLER-DEPTH`.
- Tasks: `POST-RUN-TASK-LIMIT`, `POST-RUN-TASK-SPAWN`, `POST-RUN-TASK-PANIC`,
  `POST-RUN-TASK-RET`, `POST-RUN-JOIN-FAILED`.
- Evaluation: `POST-RUN-UNBOUND-IDENT`, `POST-RUN-DUPLICATE-DECL`,
  `POST-RUN-CALL-ARITY`, `POST-RUN-TYPE`, `POST-RUN-ASSIGN-IMMUTABLE`,
  `POST-RUN-DIV-ZERO`, `POST-RUN-OVERFLOW`, `POST-RUN-MISSING-RETURN`,
  `POST-RUN-NON-EXHAUSTIVE-MATCH`, `POST-RUN-LITERAL`, `POST-RUN-PANIC`,
  `POST-RUN-STEP-LIMIT`, `POST-RUN-CALL-DEPTH`, `POST-RUN-SLEEP-LIMIT`,
  `POST-RUN-BAD-ARGUMENT`, `POST-RUN-INTERNAL` (defensive invariant, expected
  never to be observed).

`POST-RUN-REPLAY-UNSAFE` covers a non-replay-pure handled body or `return`
clause and forwarding an operation to an enclosing clause that is not
replay-pure.

`error.code` is the machine-checked field in the suites; `error.message` is
prose and may change.

The runtime conformance suites gate on `themis-parse` acceptance plus
`themis-post-run` behaviour, not on `themis-check` diagnostics. Some
runtime-valid fixtures draw conservative static diagnostics (runtime builtins
as `TYP-UNKNOWN-NAME`; arithmetic on opaque handler-clause parameters as
`TYP-OPERATOR-MISMATCH`), and the runtime does not prove static type or IFC
properties. See section 9.3.

### 5.4 TIR lowering limits

Handler expressions, `perform`, `resume`, user effect declarations and
user-defined effect names in `effects` lists are rejected by the post-V1 guard
of section 2.4 with `unsupported post-V1 construct in V1 TIR lowering: ...`
before lowering. There is no V1 TIR representation for user effects, handler
clauses or continuation semantics, and clause bodies are never silently
dropped.

### 5.5 Limitations

- No static typing of effect declarations, operation result types, handler
  clause typing, effect-row inclusion or `perform` under an absent handler.
  Unhandled operations are runtime errors; the runtime performs dynamic type
  checks and effect-structure validation only.
- No TIR lowering, VM, LLVM or native execution and no verifier obligation
  coverage for effect handlers.
- Handled bodies must pass the replay-purity precondition (section 5.3.4). A
  body that spawns or joins tasks, or uses function values or indirect calls,
  is refused for any handler, even a handler whose clauses never resume. There
  is no continuation-capture implementation that would lift this restriction.
- An operation forwarded from a handled body to an enclosing handler is
  accepted only when that enclosing clause is replay-pure (transitively over
  operations it forwards). An enclosing clause that spawns or joins tasks,
  directly or through a helper, makes the inner handler
  `POST-RUN-REPLAY-UNSAFE` before its body runs; there is no
  continuation-capture or outer-frame replay-window implementation that would
  run an impure forwarded clause exactly once. Replay-pure forwarded clauses
  remain supported.
- Handler clause bodies are expressions: they cannot assign variables, and
  there are no local `let` blocks inside clauses. Cross-operation state in the
  subset is expressed through the enclosing function's bindings or nested
  handlers; clauses cannot update those directly (a helper function cannot
  capture caller bindings). Consequently stateful handlers (for example a
  mutable state cell mutated by `put`) are not expressible in the current
  subset; multi-shot, nondeterminism, abort and reader-style handlers are.
- Effect operations are thread-local; a task cannot perform into or resume from
  a handler on another thread. Tasks cannot be cancelled, time-limited or
  interrupted at checkpoints; there is no scope or cancel-token integration.
- The declared subset excludes records, enums, arrays, allocators, regions,
  dispatch, capability and grant semantics in the runtime. Record, enum,
  trait, impl, capability, grant and const module items (including
  `impl special`) are rejected when the module is built with
  `POST-RUN-UNSUPPORTED`; value-level constructs outside the subset (records,
  arrays, borrow, atomics, `dispatch`, field access, `declassify` and so on)
  fail with `POST-RUN-UNSUPPORTED` when execution reaches them.
- Region handling, capability parameters and effect-row subtyping are not
  implemented.

## 6. Trait specialization

### 6.1 Syntax and AST

`impl special [generics] Trait for Type do ... end` is an `ImplDecl` with
`special = true`. The marker comes immediately after `impl` and before optional
generic and lifetime parameters (section 1.3). Specialization is additive over
V1 impls: non-special impls and their coherence rules are unchanged.

### 6.2 Static tier: coherence

Coherence is checked by `themis-typeck` over the resolved V1 impl heads in a
build (one module or several modules). Let `covers(general, special)` mean that
every instance of `special` is an instance of `general`: the generic parameters
of `general` are bindable pattern variables while the generic parameters of
`special` are rigid atoms. Strict specificity is:

```text
strictly_more_specific(specific, general)
  = covers(general.for_type, specific.for_type)
    && !covers(specific.for_type, general.for_type)
```

The rules for two impls of the same trait whose heads unify (overlap) are:

- two non-special impls: `COH-OVERLAP`, unchanged from V1;
- one special and one non-special: coherent only when the special impl is
  strictly more specific than the non-special impl; otherwise `COH-OVERLAP`
  (for example a special impl with the same head as its base, or a special impl
  broader than a non-special impl);
- two special impls: coherent only when one is strictly more specific than the
  other (a specialization chain); two incomparable special impls are
  `COH-OVERLAP`;
- a non-special impl that is narrower than a special impl does not make the
  special impl more specific; the pair is `COH-OVERLAP`.

A lone `impl special` with no base is accepted and behaves as an ordinary single
impl (vacuous specialization). A special impl that is not strictly narrower than
an overlapping impl (same head, broader head, or non-special narrower than
special) is `COH-OVERLAP`, with specialization-specific expected/actual
constraints, and the diagnostic points at the special impl.

`covers` is structural over the resolved V1 types: primitive types, enum/record
names and fields, tuples, arrays (element and size must match), slices,
`linear`, `atomic`, `borrow` (region and mutability must match), function types,
`Result` and `Option`. A generic parameter of the general head must bind to the
same rigid special subtree at every occurrence. Unresolved types do not
participate in selection.

### 6.3 Static tier: selection

When a trait use site resolves a concrete type, selection is:

- zero matching impls: no impl (the existing V1 diagnostic applies);
- exactly one matching impl: select it (V1 behavior preserved);
- several matching impls: pick the unique impl that is strictly more specific
  than every other matching impl, provided it is marked `special`; if there is
  no unique maximum, selection is ambiguous and the use site reports
  `COH-OVERLAP`.

Selection therefore prefers the unique most specific special impl. A non-special
impl is never chosen over a special impl by this rule; the selected impl is the
one that wins the strict specificity relation.

### 6.4 Diagnostics and recorded selection

- Overlap and ambiguous selection use `COH-OVERLAP` (category `coherence`).
  The diagnostic constraints distinguish a special impl that is not strictly
  more specific than a base impl from two special impls that are not strictly
  ordered. Non-special overlap keeps the V1 diagnostic text.
- Impl signature mismatch against the trait remains
  `TYP-IMPL-SIGNATURE-MISMATCH`, including for `impl special`.
- No new diagnostic code is introduced.
- `themis-check --json --check` exposes `impl_selection[]`. Static coherence
  lists every concrete resolved impl in that array with entries `{for_type,
  generation_id, impl, module_id, trait}`; the bound-instantiation entry
  records the selected impl. The specialization suite compares the
  `trait for_type -> impl` map for the resolved heads of each fixture.

### 6.5 Tier boundaries and limits

- Trait specialization is a static coherence and selection feature only. V1
  TIR lowering rejects `impl special` with
  `unsupported post-V1 construct in V1 TIR lowering: ...` (section 2.4), so
  there is no TIR, VM, LLVM or native execution of specialized dispatch in this
  artifact.
- `themis-post-run` rejects trait and impl module items as outside its runtime
  subset (`POST-RUN-UNSUPPORTED` at module build); it has no trait dispatch tier.
- Specialization is decided on the erased V1 type heads: `secret` and `refine`
  erase to their base, so a refined or secret head is seen as its base (and a
  refined special head and a base `impl T for Int` collide as equal heads,
  `COH-OVERLAP`). Refined- or secret-specific dispatch is not supported.
- Cross-generation reload coherence is intentionally unchanged: any live or
  incoming overlap is `COH-GEN-OVERLAP`, including specializations. A reload
  cannot introduce or change a specialization.
- Orphan rules, trait method signature conformance and method-body checking
  apply to special impls exactly as to ordinary impls; missing or mismatched
  methods are `TYP-IMPL-SIGNATURE-MISMATCH`. Specialization only affects
  coherence and the bound-selection record; it does not change code generation
  or the `specializations` generic monomorphization field.
- The specificity order is the strict instantiation relation over the resolved
  V1 heads; multiple specialization levels are chains, not arbitrary lattices,
  and the unique-maximum rule decides selection. There is no general partial
  order beyond strict coverage, no negative impls, no intersection types and no
  specialization of generic parameters beyond the head relation.
- Specialization does not change the V1 coherence rule for non-special impls.

## 7. Detached tasks

### 7.1 Syntax and AST

`detached task NAME do ... end` is `Stmt::DetachedTask { name, body, span }`. It
is accepted in any statement position (section 1.3). No await, handle or
named-join form is added; `join` remains the structured scope exit marker.

### 7.2 Static tier: `themis-check`

`themis-check` carries a detached task as a task in the typed model:

- the body is checked with return type `Unit`, like a structured `task` body, so
  a non-unit `ret` inside the body is `TYP-RETURN-MISMATCH`; an explicit `ret`
  inside the body returns from the task;
- the body is walked by the V1 effect, capability, ownership and region passes
  like other task bodies, and the IFC check of section 3 walks it; a detached
  task is an explicit unstructured escape from the structured scope tree (its
  body is still checked);
- `themis-check` does not schedule, spawn or join anything, and it does not
  enforce a join discipline for detached tasks;
- there is no static error specific to detached tasks and no new diagnostic
  code.

### 7.3 Execution tier: `themis-post-run`

`detached task NAME do ... end` executes as a real concurrency step:

1. **Spawn.** At the statement, the runtime allocates a task sequence number,
   checks the task budget (`max_tasks` total spawns per run), creates a task
   record and calls `std::thread::Builder::new().name("themis-task-N").spawn(...)`.
   The task runs on a new OS thread with a fresh interpreter state (empty
   handler and resume stacks, its own call depth and step budget) and a logical
   thread id allocated at spawn time in spawn order: main is 1 and the first
   spawned task is 2, the next 3, and so on (the id is deterministic even when
   thread start order varies). A failed spawn is `POST-RUN-TASK-SPAWN`.
2. **Environment.** The task receives the spawner's lexical environment at the
   spawn point: an immutable chain of scopes whose bindings are
   `Arc<Mutex<Value>>` cells. Bindings present at spawn are shared by cell, so
   the task and the spawner observe and mutate the same variables. Bindings
   introduced by the spawner after the spawn (including `let` shadowing) are not
   visible to the task, matching lexical capture: a task that names a binding
   declared only after its spawn fails with `POST-RUN-UNBOUND-IDENT` (not
   dynamic lookup). Bindings introduced inside the task are local to it.
3. **No join at scope exit.** The detached task outlives the statement and the
   spawning function; `detached` is not a structured scope. There is no
   `join NAME` surface form. A task is joined only by a real
   `JoinHandle::join`:
   - `join_tasks()` joins every task the calling thread spawned and returns
     the number joined; a failed task makes it fail with
     `POST-RUN-JOIN-FAILED` after every handle has been joined;
   - a task thread joins its own children before its body is recorded as
     finished, so a completed task implies its descendants are joined;
   - when the entry function returns, the runtime joins every outstanding task
     spawned by the entry thread before producing the report (program exit is
     the detached lifetime boundary). A failed task then makes the run fail with
     `POST-RUN-JOIN-FAILED` even if the entry returned a value normally; the
     reported result is `null` in that case.
4. **Result.** A detached task body returns `Unit`: `ret expr` there must yield
   `Unit` (`POST-RUN-TASK-RET` otherwise), and falling off the end yields
   `Unit`. `detached task` is a statement with no value, and there is no
   join/await surface, so a task result is not readable by the program. The
   report's task record has `result: null` for a completed task; `state`,
   `joined`, thread identity and timings are the recorded evidence. The main
   program communicates with a task through shared mutable captured variables
   and `join_tasks()`, and observes task records in the report.
5. **Failure.** A runtime error inside a task (unhandled `perform`, panic,
   assignment to an immutable binding, step or call-depth limit, resume outside
   a handler, non-unit return, unbound identifier, duplicate `let`, and so on)
   marks the task failed with its error code and message.
   The failure is propagated by the next real join of that task: by
   `join_tasks()`, by the parent task's join at its exit, or by the entry
   thread's join at program exit. A failed task is never silently dropped. A
   Rust panic inside the interpreter thread is caught (`catch_unwind` with
   `AssertUnwindSafe`) and recorded as `POST-RUN-TASK-PANIC`.
6. **No fake join.** Every count in `stats.tasks_joined`, every `joined: true`
   record and every `join_tasks()` return value comes from executing
   `JoinHandle::join` on the real handle; `stats.task_joins_called` counts
   `join_tasks()` invocations. The conformance runner additionally asserts
   distinct real thread identities between the entry thread and each task and
   overlapping start/finish intervals for concurrent tasks.

Per-task records (`tasks[]`): `seq`, `name`, `parent` (`main` or the spawner
task label `name#seq`), `logical_thread`, `thread` (real `ThreadId` debug form),
`state` (`completed` or `failed`), `result`, `error` (`{code, message}` or
`null`), `joined`, `started_us`, `finished_us` (microseconds since run start).
The report also carries `main_thread` (real `ThreadId` of the entry thread),
`stats` and `elapsed_us`. The `join_tasks()` builtin returns `0` on a second
call in the same thread; `thread_id()` returns the logical thread id; `sleep_ms`
uses a real `std::thread::sleep` with `0 <= n <= max_sleep_ms`; `yield_now()`
uses `std::thread::yield_now`. `join_tasks` is replay-unsafe; `sleep_ms`,
`thread_id` and `yield_now` are replay-safe.

The memory model of the subset is **mutual exclusion per variable**: every
shared cell read and write takes its mutex. There is no data race in the
runtime, and there is no weak-memory or atomic-ordering surface. A compound
read-modify-write such as `x = x add 1` is not atomic across threads. This is a
runtime-level model for the post-V1 subset, not the V1 `atomic`/aliasing model;
no Send/Sync, ownership, linearity or capability check is performed on task
boundaries.

### 7.4 TIR lowering limits

Detached tasks are rejected by the post-V1 guard of section 2.4 with
`unsupported post-V1 construct in V1 TIR lowering: ...` before lowering. The V1
structured task form remains the only task form with TIR/VM/LLVM/native
lowering; detached tasks have no TIR representation, no scheduler and no
verifier obligation coverage.

### 7.5 Limitations

- Detached tasks have no await, handle or named-join surface. They are
  fire-and-forget; they are joined only by `join_tasks()`, a parent task's exit
  or program exit.
- No structured concurrency: `scope`/`task`/`join` statements, cancellation and
  timeout are outside the runtime subset. Detached-task lifetime is not tied to
  a lexical scope.
- Thread-local effects: a task has its own handler and resume stacks and cannot
  perform into or resume from a handler on another thread.
- No cancellation, time limit or checkpoint interruption for tasks; no scope or
  cancel-token integration.
- Sharing is per-cell mutex mutual exclusion. There is no atomic ordering
  surface, no cross-task Send/Sync, ownership, linearity or capability check,
  no protection against user-constructed deadlocks, and no determinism
  guarantee for programs that race on read/write ordering (the conformance
  suite uses explicit sleeps and joins).
- Task records are in-memory only. A run spawns at most `max_tasks` OS threads;
  task threads are not daemonized and program-exit join waits for them.
- `themis-check` does not enforce a join discipline or a static scheduling
  semantics for detached tasks.

## 8. Diagnostics and error codes

This artifact introduces no new diagnostic code in the diagnostics registry. It
uses existing `SYN-*` codes, existing type/coherence codes, the TIR lowering
error prefix and the runtime `POST-RUN-*` namespace:

| Source | Code or prefix | Meaning in this artifact |
|---|---|---|
| Parser | `SYN-EXPECTED-TOKEN`, `SYN-EXPECTED-IDENT`, `SYN-EXPECTED-KEYWORD`, `SYN-UNEXPECTED-TOKEN`, `SYN-UNKNOWN-EFFECT`, `SYN-RESERVED-KEYWORD`, `SYN-DUPLICATE-EFFECT`, `SYN-DISALLOWED-TOKEN`, `SYN-EXCLUDED-CONSTRUCT` | Malformed post-V1 forms reuse existing `SYN-*` templates (section 1.5). |
| `themis-check` IFC | `TYP-MISMATCH` | Explicit or implicit secret flow not allowed by section 3. |
| `themis-check` refinement/dependent | `TYP-MISMATCH`, `TYP-ARRAY-SIZE` | Unproven or unsupported refinement obligations (`TYP-MISMATCH`); invalid, unproven or mismatched symbolic sizes (`TYP-ARRAY-SIZE`) (section 4). |
| `themis-check` specialization | `COH-OVERLAP`, `TYP-IMPL-SIGNATURE-MISMATCH` | Specialization overlap/ambiguity and impl signature mismatch (section 6.4). |
| TIR lowering | `unsupported post-V1 construct in V1 TIR lowering: <construct>` | Guarded post-V1 construct that has no V1 TIR representation (section 2.4). |
| `themis-post-run` validation/structure | `POST-RUN-DUPLICATE-FN`, `POST-RUN-DUPLICATE-EFFECT`, `POST-RUN-DUPLICATE-EFFECT-OP`, `POST-RUN-UNKNOWN-EFFECT`, `POST-RUN-UNKNOWN-EFFECT-OP`, `POST-RUN-AMBIGUOUS-EFFECT-OP`, `POST-RUN-EFFECT-ARITY`, `POST-RUN-HANDLER-ARITY`, `POST-RUN-DUPLICATE-HANDLER-CLAUSE`, `POST-RUN-HANDLER-SHAPE`, `POST-RUN-NO-ENTRY`, `POST-RUN-ENTRY-ARITY`, `POST-RUN-UNSUPPORTED` | Effect structure and module-shape validation; unsupported subset constructs. |
| `themis-post-run` handlers | `POST-RUN-UNHANDLED-PERFORM`, `POST-RUN-RESUME-OUTSIDE-HANDLER`, `POST-RUN-REPLAY-UNSAFE`, `POST-RUN-REPLAY-DIVERGED`, `POST-RUN-RESUME-LIMIT`, `POST-RUN-TRACE-LIMIT`, `POST-RUN-HANDLER-DEPTH` | Handler execution and replay limits; `POST-RUN-REPLAY-UNSAFE` covers a non-replay-pure body or `return` clause and forwarding an operation to an enclosing clause that is not replay-pure. |
| `themis-post-run` tasks | `POST-RUN-TASK-LIMIT`, `POST-RUN-TASK-SPAWN`, `POST-RUN-TASK-PANIC`, `POST-RUN-TASK-RET`, `POST-RUN-JOIN-FAILED` | Detached-task spawn, non-unit task return, failure and join. |
| `themis-post-run` evaluation | `POST-RUN-UNBOUND-IDENT`, `POST-RUN-DUPLICATE-DECL`, `POST-RUN-CALL-ARITY`, `POST-RUN-TYPE`, `POST-RUN-ASSIGN-IMMUTABLE`, `POST-RUN-DIV-ZERO`, `POST-RUN-OVERFLOW`, `POST-RUN-MISSING-RETURN`, `POST-RUN-NON-EXHAUSTIVE-MATCH`, `POST-RUN-LITERAL`, `POST-RUN-PANIC`, `POST-RUN-STEP-LIMIT`, `POST-RUN-CALL-DEPTH`, `POST-RUN-SLEEP-LIMIT`, `POST-RUN-BAD-ARGUMENT`, `POST-RUN-INTERNAL` | Dynamic evaluation errors and limits. |

The diagnostic envelope, severity, category and messages for `SYN-*`, `TYP-*`
and `COH-*` codes are owned by
[THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md). The
`POST-RUN-*` codes are runtime error codes of this artifact's execution tier;
they are not diagnostics-registry codes.

## 9. Conformance and tests

All commands are run from the repository root with `~/.cargo/bin` on `PATH`
unless noted. Results below are the recorded runs of the implementation in this
repository.

### 9.1 Syntax and grammar

| Suite or command | Scope | Recorded result |
|---|---|---|
| `python3 tests/grammar/run_conformance.py` | Grammar v1.3 conformance: positive, negative, ambiguity, round-trip and canonicalization suites, including the 5 post-V1 positive samples and 7 post-V1 negative fixtures | 5 suites pass: GX-CON-POS-01 146/146; GX-CON-NEG-01 151/151 rejected, 28/41 diagnostic templates observed; GX-CON-AMB-01 2/2; GX-CON-RT-01 146/146; GX-CON-CAN-01 146/146 |
| `cargo test -p themis-parser -p themis-lexer` | Parser/lexer unit tests including 11 new post-V1 parser tests and the lexer self-test for the 13 promoted keywords | All pass, 0 failures |
| `cargo test -p themis-parser -p themis-lexer -p themis-tir-lower -p themis-tir -p themis-agent --quiet` | Parser, lexer, TIR lowering guard/erasure, TIR and agent projection compile and tests | All pass, including 6 new `tir-lower` post-V1 tests |
| `cargo test -p themis-tir-lower --quiet` | TIR lowering and CLI tests | 128 unit tests + 8 CLI tests pass |

Post-V1 grammar fixtures: positive
`post_v1_ifc_refinement.themis`, `post_v1_indexed_arrays_dependent_fn.themis`,
`post_v1_special_impl.themis`, `post_v1_detached_task.themis` and
`post_v1_effect_handler.themis` under
`tests/grammar/cases/positive/samples/`; negative fixtures cover missing
`where`, missing `with`, unknown effect, handler clause shape, handler missing
binding, detached missing `task` and dependent missing `fn` under
`tests/grammar/cases/negative/rejects/`. Existing grammar v1.2 fixtures parse
and canonicalize unchanged.

### 9.2 Static semantics

All three runners build `themis-check` in release
(`cargo build --release --manifest-path compiler/Cargo.toml -p themis-typeck`),
run each fixture twice with `themis-check --json --check`, and require
deterministic stdout and exit code, the schema version from
`spec/diagnostics/registry.json`, the expected `ok`, and the exact sorted
`diagnostic_codes`. The specialization runner additionally compares the full
`impl_selection` map when the fixture declares a `selection` expectation.

| Suite and command | Scope | Recorded result |
|---|---|---|
| `python3 tests/ifc/run_ifc_suite.py` | 19 cases (7 accept, 12 reject, including 2 detached-task label fixtures): explicit and implicit flows, declassification, public-to-secret, secret arguments and returns, arrays, records, assignments, unannotated lets, and detached-task label propagation | 19 passed, 0 failed, 19 total; deterministic on a repeated run |
| `python3 tests/refinement/run_refinement_suite.py` | 41 cases (25 refinement and 16 dependent/indexed-array accept/reject fixtures): interval predicates, let/assignment/return/call/record/const/convert_to obligations, parametrised base rejection, nested-position rejection; dependent size bindings, aliases, forwarding, return lengths, literal sizes, unproven/mismatched/reassigned sizes, unknown and non-Int bindings | 41 passed, 0 failed, 41 total; deterministic on a repeated run |
| `python3 tests/specialization/run_specialization_suite.py` | 10 cases (4 accept with selection expectations, 6 reject): special over blanket, specialization chain, special without base, cross-module specialization, same-head and broader/narrower overlaps, incomparable specials, method signature mismatch, and V1 non-special overlap unchanged | 10 passed, 0 failed, 10 total; deterministic on a repeated run |
| V1 regression: `python3 tests/type/run_type_suite.py` | Existing V1 type suite | `ALL 104 FIXTURES PASS` |
| V1 regression: `cargo test --manifest-path compiler/Cargo.toml -p themis-typeck` | Type checker unit and binary tests | 326 lib tests + 16 binary tests pass, 0 failed |
| Workspace check: `cargo check --workspace` | Compilation after the post-V1 changes | Clean |

Recorded transcripts are in `tests/ifc/RESULTS.md`,
`tests/refinement/RESULTS.md` and `tests/specialization/RESULTS.md` (with the
corresponding `RESULTS.json` files). Each fixture directory under
`tests/<suite>/cases/<name>/` has `main.themis` and `expected.json`; the
expected file contains `ok`, sorted `codes`, and for specialization an optional
`selection` map `"trait for_type" -> impl identity`. The fixture run also
requires `themis-check` to report `ok: false` and exit code 1 for every reject
fixture.

### 9.3 Runtime semantics

Two std-library-only Python runners build the release binaries
(`cargo build --release -p themis-parser -p themis-post`), verify each fixture
with `themis-parse --json --check`, execute `themis-post-run --json`, and check
the JSON report against the fixture's `expected.json` (result, error code,
stats lower bounds, task records, distinct real thread identities, overlapping
task intervals and minimum task durations):

| Command | Scope | Recorded result |
|---|---|---|
| `python3 tests/effect-handlers/run_effect_handlers_suite.py` | 42 cases (20 positive, 22 negative): resume transforms, multi-shot nondeterminism, abortive clauses, return clauses, nested handlers, operation arguments, recorded-return replay, repeated-operation traces, conditional replay, qualified effects, clause lexical capture and helpers, outer-handler dispatch from clauses, forwarded operations to enclosing handlers (replay-pure clause `e20`; impure enclosing clause `n21` and transitive impure chain `n22` refused with `POST-RUN-REPLAY-UNSAFE` and zero tasks), handler inside task, handler-inside-task and negative effect-structure/replay-safety/limit/resume cases | `ALL 42 CASES PASS`; deterministic on a repeated run |
| `python3 tests/detached-tasks/run_detached_tasks_suite.py` | 28 cases (14 positive, 14 negative): real concurrent execution on overlapping OS threads, shared captured state, `join_tasks`, exit-time join, nested tasks, spawn-environment capture (including a late binding unbound in the task), cross-thread visibility, task failure and panic propagation through join, task bodies that must return `Unit`, same-block redeclaration, per-thread limits and handler use inside a task | `ALL 28 CASES PASS`; deterministic on a repeated run |
| `cargo test -p themis-post` | Runtime crate tests (including `forwarded_operation_replay_safety`) | 13 passed, 0 failed |
| `cargo check --workspace` | Workspace compilation after the post-V1 changes | Passes |
| `cargo fmt --check -p themis-post` | Formatting | Clean |

Recorded results are in `tests/effect-handlers/RESULTS.md` and
`tests/effect-handlers/RESULTS.json`; `tests/detached-tasks/RESULTS.md` and
`tests/detached-tasks/RESULTS.json`. Positive cases assert native JSON results
and lower bounds on real handler evidence counters; negative cases assert exit
code, `ok: false`, the exact `POST-RUN-*` code, message fragments, `null`
result and the parser diagnostic for parse-negative cases.
`tests/effect-handlers/FEATURE-MAP.md` maps the section 5 requirements of this
artifact to cases and crate tests, and `tests/detached-tasks/FEATURE-MAP.md`
maps the section 7 requirements; each runner fails when a case is missing from
its map.

The runtime suites gate on `themis-parse --json --check` acceptance plus
`themis-post-run --json` behaviour; they deliberately do not require a
`themis-check`-clean module. On the recorded tree `themis-check --json` is clean
on 33 of the 70 runtime fixtures. The other 37 are: 30 fixtures using runtime
builtins (`TYP-UNKNOWN-NAME`, including the forwarded-operation negatives
`n21`/`n22`, whose helper spawns a task); 5 pure-effect fixtures drawing
`TYP-OPERATOR-MISMATCH` from arithmetic on opaque handler-clause parameters; the
`n13` duplicate-`let` negative; and the `n19` parse-negative (`n08`, `n12` and
`n14` also use builtins). This is an informational survey, not a suite gate.

### 9.4 Verification limits

The suites are test observations of the recorded implementation on the fixtures
in this repository. They are not proofs of language soundness, of handler
equivalence to a formal deep-handler calculus, or of universal correctness of
the erased/checked fragments. IFC and refinement checks are conservative
front-end analyses within their declared fragments; a program rejected by them
is not evidence about the full language, and a program accepted by them is not a
proof of noninterference or of a refinement theorem beyond the checked
obligations.

## 10. Limitations and declared non-goals

The following are explicitly outside this artifact and are not claimed:

1. **Full dependent types.** General dependent type families (Pi types,
   arbitrary term indices, type-level computation and theorem proving) are out
   of fragment and are not claimed. Only the bounded refinement predicate and
   indexed-array/dependent-function slice of section 4 is supported, at the tier
   stated there.
2. **Full effect system.** The static tier does not implement effect-row
   polymorphism, effect subtyping, effect inference or a full handler typing
   theory; the runtime handles effect declarations and operations on a declared
   pure/structured subset only. There is no TIR representation, verifier
   obligation, VM/LLVM/native lowering or scheduling for user effects.
3. **Continuation capture and general handlers.** Handler continuation semantics
   are implemented by replay with an enforced replay-purity precondition. There
   is no heap-captured continuation implementation; stateful handlers requiring
   mutable handler-local state are not expressible in the current subset. There
   is no cancellation, timeout or structured concurrency integration for
   handlers or tasks.
4. **Specialization dispatch at runtime or in TIR.** Trait specialization is
   static coherence and selection only. `impl special` has no TIR or runtime
   dispatch tier. A general partial order over impl heads, negative impls and
   intersection types are not provided.
5. **IFC beyond value labels.** Labels are per-value, not per-field; generic
   parameters are not secret-polymorphic; effect labels are not interprocedural;
   labels are erased before TIR and are not rechecked by the verifier. There is
   no runtime information-flow monitor.
6. **Refinement beyond the bounded fragment.** No arbitrary theorem proving or
   SMT solving; disjunctions that are not interval unions and relational
   reasoning are not proven. There are no function summaries beyond declared
   refined return types, no loop or recursion invariants, no refinement in
   trait, impl, enum, nested or generic positions, no array-length refinement
   beyond symbolic size equality, no runtime assertion lowering of predicates
   and no verifier obligation for refinement predicates. (See section 4 for the
   exact tested fragment.)
7. **Full self-hosting or execution of post-V1 forms in TIR.** Self-hosted
   compilation is a separate bounded bootstrap artifact
   ([`spec/selfhost/themis-selfhost-bootstrap.md`](../selfhost/themis-selfhost-bootstrap.md));
   it does not change this artifact's TIR limits. Post-V1 handlers, detached
   tasks, specialization, dependent functions and identifier-indexed arrays are
   rejected by V1 TIR lowering.
8. **V1 changes.** No V1 language rule, V1 supported-subset membership, V1
   decision, diagnostics registry entry, TIR schema version or release gate is
   changed. V1 source remains accepted and canonicalized unchanged.
9. **Production readiness and universal properties.** The static checks and
   runtime are test-observed implementations with declared fragments and limits;
   no production, security-certification or universal soundness claim is made.
   The runtime's memory model is per-cell mutex mutual exclusion with no
   determinism guarantee for racing programs, and user-constructed deadlocks are
   not prevented.
10. **Other execution tiers.** There is no bytecode, TIR-validator, verifier,
    LLVM, native executable or distributed execution path for the post-V1
    extensions described here. The LSP and distributed runtime companions are
    separate artifacts with their own scopes.

## 11. Versioning and revision history

### 11.1 Version fields

| Field | Value |
|---|---|
| Document ID | `THEMIS-POST-LANG-001` |
| Artifact version | `0.1.0` |
| Grammar consumed | THEMIS-GRAMMAR-001 v1.3, grammar artifact `0.0.40` (125 keywords, 11 excluded words, 13 punctuation tokens, 41 `SYN-*` templates) |
| Keywords added | 13 (`refine`, `where`, `secret`, `dependent`, `special`, `detached`, `handler`, `declassify`, `effect`, `with`, `perform`, `resume`, `return`) |
| Static tier | `themis-check` (`themis-typeck`): IFC, refinement/dependent, specialization; conservative handler and detached-task typing |
| Runtime tier | `themis-post-run` (`themis-post` 0.0.1, report schema `0.1.0`), parser AST direct, declared pure/structured subset; 42 effect-handler cases, 28 detached-task cases, 13 crate tests |
| TIR tier | V1 TIR lowering: erasure for `secret`/`refine`/`declassify`; guarded rejection for effect declarations, user effect names, handlers, `perform`, `resume`, detached tasks, specialization, dependent functions and identifier-indexed array sizes |
| Diagnostic codes | Existing `SYN-*`, `TYP-MISMATCH`, `COH-OVERLAP`, `TYP-IMPL-SIGNATURE-MISMATCH`, `TYP-ARRAY-SIZE` (as used by section 4), existing V1 codes; runtime `POST-RUN-*` namespace |
| Design records | [`post-v1-language-syntax.md`](../../docs/design/post-v1-language-syntax.md), [`post-v1-static-semantics.md`](../../docs/design/post-v1-static-semantics.md), [`post-v1-runtime-semantics.md`](../../docs/design/post-v1-runtime-semantics.md) |

### 11.2 Bump rules

- Adding, removing or changing a syntax production, keyword set, canonical
  spelling, AST node or diagnostic mapping bumps this artifact's version and
  requires updated grammar and conformance evidence. A change to the grammar
  artifact itself is owned by THEMIS-GRAMMAR-001.
- Changing a static fragment, a checked obligation, an error code, a coherence or
  selection rule, or the replay-purity predicate bumps this artifact's version
  and requires updated suites under `tests/ifc`, `tests/refinement`,
  `tests/specialization`, `tests/effect-handlers` or `tests/detached-tasks`.
- Changing the runtime subset, handler semantics, task join model, report
  schema, limits or `POST-RUN-*` codes bumps this artifact's version and the
  runtime report schema where the report shape changes.
- Removing a guarded TIR rejection or adding a new execution tier for a
  construct is a new capability and requires a new version of this artifact with
  an explicit compatibility note; it does not happen by relaxing the guard.

### 11.3 Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.1.0 | 1 January 2027 | Initial publication of THEMIS-POST-LANG-001: grammar v1.3 post-V1 syntax surface for `secret`/`declassify`, `refine ... where`, indexed arrays and `dependent fn`, `impl special`, `detached task`, effects/handlers/`perform`/`resume`; execution tier matrix; IFC static check; refinement and bounded dependent fragment; trait specialization coherence and selection; deep replay-based handler semantics and replay-purity precondition; real-thread detached-task runtime; runtime report/limits/error codes; TIR lowering erasure and guarded rejection; conformance evidence and declared non-goals. | THEMIS-POST-LANG-001 |
