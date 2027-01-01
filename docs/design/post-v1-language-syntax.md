# Post-V1 language syntax surface (grammar v1.3 / artifact 0.0.40)

Status: implemented syntax/AST/canonical surface with conservative V1 semantics
Task: task-5 (post-V1 language syntax surface)
Grammar artifact: `spec/grammar/themis-grammar-v1.ebnf`, `themis-grammar-v1.md`,
`lexer-allowlist.json`, `canonical-format.md`, `conformance.json`, `grammar-reference.md`
(version 0.0.40, grammar v1.3, release set 0.2.1).

This note is the exact reference for the post-V1 syntax surface accepted by
`themis-lexer`, `themis-parser` and the canonical printer. It records the AST
names, the canonical spelling, the diagnostic behaviour for malformed forms,
and what the V1 type checker and TIR lowering do with each construct.

## 1. Summary of the surface

| # | Construct | Syntax | Parser AST |
|---|---|---|---|
| 1 | IFC type prefix | `secret T` | `Type::Secret { inner, span }` |
| 2 | IFC declassification | `declassify expr` | `ExprKind::Declassify { expr }` |
| 3 | Refinement type | `refine T where <expr>` (`it` is the refined value) | `Type::Refined { base, predicate, span }` |
| 4 | Indexed array | `array T IDENT` (size is an identifier or an integer literal) | `Type::Array { elem, size, span }` (existing; `size` is an `Ident`) |
| 5 | Dependent function marker | `dependent fn` on declarations, trait/effect signatures and function types | `FnDecl.dependent`, `TraitSig.dependent`, `Type::Fn.dependent` |
| 6 | Trait specialization | `impl special [generics] Trait for Type do ... end` | `ImplDecl.special` |
| 7 | Detached task | `detached task NAME do ... end` | `Stmt::DetachedTask { name, body, span }` |
| 8 | User effect declaration | `effect NAME do fn OP(params) -> T effects ... end ... end` | `Item::Effect(EffectDecl { name, ops: Vec<TraitSig>, span })` |
| 9 | Handler expression | `handler EXPR with { return IDENT -> EXPR, OP(params) -> EXPR }` | `ExprKind::Handler { body, clauses: Vec<HandlerClause> }` |
| 10 | Effect operation | `perform OP(args)` or `perform EFFECT.OP(args)` | `ExprKind::Perform { effect: Option<Ident>, op: Ident, args }` |
| 11 | Handler resumption | `resume(EXPR)` | `ExprKind::Resume { value }` |
| 12 | User effect names in `effects` lists | `effects state, memory_mutate` where `state` is declared by `effect state do ... end` | `Effects::Set { refs }` (`refs` are `Ident`) |

Grammar v1.2 source remains accepted unchanged. The only compatibility change
is that the seven words moved out of the reserved excluded list no longer
report `SYN-EXCLUDED-CONSTRUCT`; they are keywords, so using one as an
identifier reports `SYN-RESERVED-KEYWORD`, and source that matches a new
production parses as that production.

### 1.1 Keyword changes

Added 13 keywords (112 -> 125):

`refine`, `where`, `secret`, `dependent`, `special`, `detached`, `handler`,
`declassify`, `effect`, `with`, `perform`, `resume`, `return`

Removed from the reserved excluded list (18 -> 11):

`handler`, `detached`, `special`, `refine`, `dependent`, `where`, `secret`

Remaining reserved excluded words (11), still rejected with
`SYN-EXCLUDED-CONSTRUCT`:

`macro`, `implicit`, `operator`, `overload`, `negative`, `typelevel`, `label`,
`taint`, `spawn`, `convert`, `abbrev`

The punctuation allowlist stays at 13 tokens (`( ) { } , : = -> . [ ] < >`) and
the 41 `SYN-*` diagnostic templates are unchanged. No new diagnostic template
is introduced; malformed new syntax reuses existing `SYN-*` codes listed in
section 5.

## 2. Exact grammar

The normative EBNF is `spec/grammar/themis-grammar-v1.ebnf`; this section
repeats the new and changed productions. `_sep` is one or more newlines;
`%ignore` strips spaces/tabs/form feed and comments as in grammar v1.2.

```ebnf
// module items (also accepted inside a low_level block)
module_item: ... | effect_decl _sep | ...
low_level_item: ... | effect_decl _sep | ...

// declarations
fn_decl: "dependent"? "fn" IDENT generic_params? lifetime_params?
         "(" params? ")" "->" type effects_clause "do" _sep stmt* "end"
trait_sig: "dependent"? "fn" IDENT generic_params? lifetime_params?
           "(" params? ")" "->" type effects_clause _sep
impl_decl: "impl" "special"? generic_params? lifetime_params?
           IDENT "for" type "do" _sep fn_item* "end"
effect_decl: "effect" IDENT "do" _sep trait_sig* "end"

// effects list: closed keyword set or a declared user effect name
effects_list: "none" | effect_name ("," effect_name)*
effect_name: "memory_mutate" | "filesystem" | "network" | "process_control"
           | "clock" | "random" | "logging" | "device" | "environment"
           | "task_control" | "cancel"
           | IDENT   // must be declared by `effect IDENT do ... end` (pre-scan)

// types
type: base_type
    | "linear" base_type
    | "atomic" base_type
    | "secret" type
    | "refine" type "where" expr
    | "borrow" lifetime_ref "mut"? type
    | "dependent"? "fn" "(" type_list? ")" "->" type
    | capability_type
array_type: "array" type (INT | IDENT)

// statements
stmt: ... | detached_task_stmt _sep | ...
detached_task_stmt: "detached" "task" IDENT "do" _sep stmt* "end"

// expressions
unary: "not" unary | "move" unary | "borrow" lifetime_ref "mut"? unary
     | "declassify" unary
     | postfix
atom: ... | handler_expr | perform_expr | resume_expr
handler_expr: "handler" expr "with" "{" handler_clause ("," handler_clause)* "}"
handler_clause: "return" IDENT "->" expr
              | IDENT "(" ident_list? ")" "->" expr
ident_list: IDENT ("," IDENT)*
perform_expr: "perform" IDENT ("." IDENT)? "(" args? ")"
resume_expr: "resume" "(" expr ")"
```

Notes and precedence:

- `secret T` and `refine T where <expr>` take a full `type` as their base, so
  `secret linear T`, `secret array T n`, `refine array Int n where ...` parse.
  `secret` is right-associative. `linear`/`atomic` continue to take only a
  base type as in V1 (`linear secret T` is not accepted; write `secret linear T`).
- `declassify expr` is a unary prefix at the same precedence as `not`, `move`
  and `borrow`: `declassify x add 1` parses as `(declassify x) add 1`, and
  `declassify f(x)` is accepted. Its operand is parsed at unary precedence.
- `dependent fn ...` is accepted on function declarations (module, export and
  impl items), trait signatures, effect-operation signatures, and function
  types. `dependent fn` is printed with one space between the keywords.
- `impl special` places `special` immediately after `impl`, before the optional
  generic/lifetime parameter lists. `impl [t] special ...` is rejected with
  `SYN-RESERVED-KEYWORD` (`special` is a keyword, not an identifier); negative
  impls (`impl !Trait ...`) keep the V1 `SYN-DISALLOWED-TOKEN` rejection.
- `detached task NAME do ... end` is accepted in any statement position,
  including inside a structured scope body. `detached` followed by anything
  other than `task` is `SYN-EXPECTED-TOKEN` (expected `task`). This surface
  adds no await, handle or named-join form: `join` remains the structured
  scope exit marker. A detached task may be fire-and-forget at runtime; the
  runtime semantics are owned by the post-V1 runtime task and are not fixed by
  this grammar.
- Handler clauses: at least one clause; at most one `return` clause; clauses
  are separated by commas with no trailing comma; operation parameters are bare
  identifier bindings (no type annotations); `return` binds exactly one
  identifier. `handler` operand is a full expression; `with` is a keyword that
  terminates the operand parse.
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

## 3. AST mapping

All parser AST is public from `themis_parser` (`compiler/crates/parser/src/ast.rs`).

- `Item::Effect(EffectDecl { name: Ident, ops: Vec<TraitSig>, span: Span })`.
  Operations reuse `TraitSig` (name, generic/lifetime params, params, return
  type, effects, `dependent`, span). `EffectDecl` is also a module-level item
  in `low_level` blocks. The structural symbol table adds
  `SymbolKind::Effect` (`"effect"`) with child `fn` symbols for each operation
  and `param` symbols under those operations; `symbols_to_json` emits the same
  shape as other declarations. `SymbolKind::Effect` is a new kind string and is
  mapped to `"type"` by the agent query projection.
- `Type::Secret { inner: Box<Type>, span }` and
  `Type::Refined { base: Box<Type>, predicate: Box<Expr>, span }`.
- `Type::Array.size` remains an `Ident`; the parser now accepts an `INT` token
  or an `IDENT` token in that position. An integer literal is still stored as
  its raw token text in `size.name`.
- `Type::Fn.dependent: bool`, `FnDecl.dependent: bool`,
  `TraitSig.dependent: bool`. `dependent` is canonicalized before `fn`.
- `ImplDecl.special: bool`.
- `Stmt::DetachedTask { name: Ident, body: Vec<Stmt>, span: Span }`.
- `ExprKind` additions at the end of the enum:
  - `ExprKind::Declassify { expr: Box<Expr> }`
  - `ExprKind::Handler { body: Box<Expr>, clauses: Vec<HandlerClause> }`
  - `ExprKind::Perform { effect: Option<Ident>, op: Ident, args: Vec<Expr> }`
  - `ExprKind::Resume { value: Box<Expr> }`
- `HandlerClause`:
  - `HandlerClause::Return { binding: Ident, body: Expr, span: Span }` for
    `return IDENT -> EXPR`
  - `HandlerClause::Op { op: Ident, params: Vec<Ident>, body: Expr, span: Span }`
    for `OP(params) -> EXPR`
  - `HandlerClause::span()` returns the clause span.

V1 nodes such as `ExprExt` are unchanged; the new expression forms are
first-class `ExprKind` variants (not `ExprExt`), so downstream matches are
exhaustive over real constructs.

## 4. Canonical printing

`canonical_text` prints the new forms exactly as accepted, with the C2 glue
rules (two-space indent; one space between tokens; no space after `(`, `[`,
`<`; no space before `)`, `]`, `>`, `,`, `.`, `:`; `{ ... }` record spacing):

- `secret T`; `refine T where <expr>` (for example
  `refine Int where it ge 0`); `refine` always prints `where`.
- `array Int n`; `dependent fn keep (n: Int, xs: array Int n) -> array Int n effects none do`;
  `dependent fn (Int) -> Int`.
- `impl special [t] Show for t do` and ordinary `impl Show for Int do`.
- `detached task bg do` / body / `end`.
- `effect state do`, then each operation like a trait signature
  (`  fn get () -> Int effects none`), then `end`.
- `handler EXPR with { return v -> v, get() -> resume(42) }`; clauses are
  separated by `, `, no trailing comma, and braces keep `{ ` / ` }`.
- `perform state.get()`, `perform get()`; `resume(42)` with no space between
  `resume` and `(`.
- User effect names in effects lists print by identifier spelling in declared
  order (`effects state, memory_mutate`).

All new keywords are in the canonical printer's reserved-word set, so the
spacing rule for `(` after a non-keyword name is not applied to `resume`.
Canonical text for the grammar v1.3 positive samples round-trips and is
idempotent (GX-CON-RT-01 / GX-CON-CAN-01).

## 5. Malformed forms and diagnostics

No new `SYN-*` template is introduced. The parser reuses:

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
| `perform get` (missing argument parens) | `SYN-EXPECTED-TOKEN` | expected `["("]`, actual `"newline"` |
| `resume 1` (missing parens) | `SYN-EXPECTED-TOKEN` | expected `["("]`, actual `"1"` |
| `array Int)` (missing size) | `SYN-EXPECTED-TOKEN` | expected `["INT", "IDENT"]`, actual `")"` |
| new keyword used as identifier, e.g. `let handler = 1` | `SYN-RESERVED-KEYWORD` | actual `"handler"` |
| bare module-level `handler h = 1` (former excluded witness) | `SYN-UNEXPECTED-TOKEN` | actual `"handler"` |

All codes above are existing rows of `spec/grammar/diagnostics.md`, so the
tracked negative suite accepts the new fixtures without a template bump.

## 6. V1 semantic handling (conservative)

The syntax surface is stable independently of the post-V1 semantic tasks.
At the time of writing:

- **Lexer / parser / canonical / symbols**: fully implemented for all forms
  above. V1 input is parsed and canonicalized byte-identically (all existing
  golden, conformance, round-trip and determinism suites pass).
- **V1 type resolution (`typeck`)**: `secret T` and `refine T where ...`
  resolve to the base type (`T`), so simple programs using them can be checked
  with the base type. Post-V1 static semantics live in `ifc.rs` (task-7) and
  `specialization.rs` (task-7): `ifc.rs` tracks secret labels per value and
  rejects secret flows into public sinks and secret control flow at public
  sinks with `TYP-MISMATCH`; `declassify expr` is the explicit lowering to a
  public value. `declassify` is a runtime identity. Handler expressions are
  checked conservatively (body first, return clause determines the handler
  type, operation clauses bind fresh opaque variables); `perform` and `resume`
  check their operands and leave the result type open (`Ty::Error`), and the
  IFC pass checks effect-operation arguments and handler clauses. Effect
  declarations are parsed and skipped by the typed declaration stream;
  declared effect names in `effects` lists flow through as effect strings. An
  identifier-indexed array size is rejected with `TYP-ARRAY-SIZE` by the V1
  checker (positive integer literals only). `impl special` is handled by the
  coherence/specialization pass: a special impl is coherent with an impl it
  overlaps only when strictly more specific, and selection prefers the unique
  most specific special impl; otherwise `COH-OVERLAP` is reported. A
  `detached task` is carried as a task in the typed model and may be rejected
  by the V1 structured-scope checker when outside a scope.
- **V1 TIR lowering (`tir-lower`)**: `secret`/`refine` type wrappers erase to
  the base type (matching type resolution) and `declassify` lowers as its
  operand (identity). Any construct whose runtime/TIR semantics are not
  implemented is rejected **before** lowering with a clear
  `unsupported post-V1 construct in V1 TIR lowering: ...` error:
  handler expressions, `perform`, `resume`, detached tasks, user effect
  declarations and user effect names in `effects` lists, `dependent fn`
  declarations/types, identifier-indexed array sizes, and `impl special`.
  This guard exists because the conservative typed stream carries handlers as
  their body and `perform` arguments as tuples; without the guard a handler's
  clauses would be silently dropped. A program using only `secret`/`refine`
  types and `declassify` (and no post-V1 control-flow construct) still lowers,
  with the labels erased and the IFC check already done by `typeck`.
  `tir-lower` tests assert both the erasure path and the clear rejection
  messages.
- **Agent query/analysis crate**: new AST nodes are visited/ignored
  conservatively so query/inspect operations compile; `secret`/`refine` erase
  to base in type text, and `SymbolKind::Effect` maps to `"type"`.
- **Post-V1 runtime**: owned by the post-V1 runtime task (`compiler/crates/post`
  consuming the parser AST directly); this document only fixes the surface.

Other post-V1 semantic tasks own the real semantics for IFC label flow,
refinement checking, dependent/indexed arrays, specialization dispatch, detached
task scheduling and effect handlers; they can extend the typed model and TIR
lowering without changing the parser AST or canonical forms.

## 7. Compatibility and fixtures

- Every grammar v1.2 fixture parses and canonicalizes unchanged.
- The seven promoted words are no longer excluded. The tracked C2 reject
  `handler h = 1` is still rejected, now with `SYN-UNEXPECTED-TOKEN`;
  `tests/ownership/concurrency/cc_out_of_subset_detached` keeps its malformed
  `detached do` source and now expects `SYN-EXPECTED-TOKEN` (expected `task`).
- Grammar v1.3 conformance fixtures (in `tests/grammar/cases/`, listed in
  `make_cases.py` `POST_V1_POSITIVE` / `POST_V1_NEGATIVE`):
  - positive: `post_v1_ifc_refinement.themis`,
    `post_v1_indexed_arrays_dependent_fn.themis`,
    `post_v1_special_impl.themis` (normal blanket impl plus a more specific
    `impl special Show for Int`), `post_v1_detached_task.themis`,
    `post_v1_effect_handler.themis` (lower_snake_case `effect state`);
  - negative: `post_v1_neg_missing_where.themis`,
    `post_v1_neg_missing_with.themis`,
    `post_v1_neg_unknown_effect.themis`,
    `post_v1_neg_handler_clause_shape.themis`,
    `post_v1_neg_handler_missing_binding.themis`,
    `post_v1_neg_detached_missing_task.themis`,
    `post_v1_neg_dependent_missing_fn.themis`.
- The grammar spec companion files were updated to artifact 0.0.40 / grammar
  v1.3: `themis-grammar-v1.md`, `themis-grammar-v1.ebnf`, `lexer-allowlist.json`
  (125 keywords, 11 excluded words), `conformance.json` (keyword counts and the
  `grammar_v1_3_post_v1_syntax_plan` block), `canonical-format.md`,
  `grammar-reference.md`, and `diagnostics.md` (wording/count/expected-set text
  only; the 41 template ids are unchanged). `tests/grammar/FEATURE-MAP.md`,
  `README.md` and `RESULTS.md` were updated minimally.
- `make_cases.py` gained the `POST_V1_POSITIVE` / `POST_V1_NEGATIVE` dicts.
  Note: a wholesale `make_cases.py` run also rewrites pre-existing tracked
  corpus cases from the stale `experiments/grammar-v1` sources (legacy effect
  names such as `io`/`state`) and does not emit the previously-tracked
  `stage_b_grant_requires` fixtures; this drift predates task-5. The tracked
  cases were restored with `git checkout` and only the 12 new post-V1 fixture
  files were kept.

### 7.1 Verification commands and results (task-5)

Run from `compiler/` unless noted; `export PATH="$HOME/.cargo/bin:$PATH"` is
required for cargo in this environment.

- `cargo test -p themis-parser -p themis-lexer` — all suites pass, 0 failures.
  Includes 12 new post-V1 parser unit tests (positive AST assertions, canonical
  round-trip for all constructs, declared-effect acceptance/unknown rejection,
  missing `where`/`with`, handler clause shapes, new-keyword misuse, malformed
  detached/effect/dependent/perform/resume/array forms, dependent export/trait
  signature) and the lexer self-test for the 13 promoted keywords.
- `cargo test -p themis-parser -p themis-lexer -p themis-tir-lower -p themis-tir -p themis-agent --quiet`
  — all suites pass, including 6 new `tir-lower` post-V1 tests (erasure and
  clear unsupported errors).
- `cargo test -p themis-tir-lower --quiet` — 128 unit tests + 8 CLI tests pass.
- `cargo check --workspace` — clean after typeck compile arms landed.
- `cargo fmt --all` — applied across the workspace.
- `cargo test --quiet` (from `compiler/`) — exit code 0; all 140 test
  binaries/suites report `test result: ok`; no failures. (An earlier run
  transiently failed 31 tests in `themis-typeck`, `themis-tir-lower` and
  `themis-llvm` while the concurrent post-V1 IFC pass in `typeck` was being
  landed; those failures were not caused by the syntax surface and are gone
  in the final run.)
- `python3 tests/grammar/run_conformance.py` (from repository root) — all 5
  suites pass:
  - GX-CON-POS-01: 146/146
  - GX-CON-NEG-01: 151/151 rejected, 28/41 diagnostic templates observed
  - GX-CON-AMB-01: 2/2
  - GX-CON-RT-01: 146/146
  - GX-CON-CAN-01: 146/146
- Targeted `cargo test -p themis-parser -p themis-lexer -p themis-tir-lower -p themis-tir -p themis-agent --quiet`
  passes with 0 failures in the final run.

## 8. Deviations and limitations

1. **Semantics not implemented here.** IFC label flow, refinement predicate
   checking, dependent/indexed array sizes, specialization dispatch, detached
   task scheduling and effect handler runtime are post-V1 semantic/runtime
   tasks. This task fixes syntax, AST, canonical form, conservative compile
   handling and clear unsupported lowering errors.
2. **No await/join surface for detached tasks.** The planned surface only
   specified `detached task NAME do ... end`; `join` remains the scope-exit
   marker. No named join or await syntax was invented. Runtime task ownership
   and completion semantics are left to the post-V1 runtime task and must be
   documented there.
3. **Refinement predicate is not enforced yet.** `refine T where <expr>`
   preserves the predicate in the AST/canonical text and erases to `T` in V1
   type resolution/lowering. At this revision the post-V1 `typeck` has
   `ifc.rs` and `specialization.rs` but no refinement-predicate checker, so a
   program with `refine Int where it ge 0` is accepted at the base type; the
   post-V1 semantic task owns predicate enforcement.
4. **`dependent` marker accepted in three places.** The plan named
   `FnDecl.dependent`; `TraitSig.dependent` and `Type::Fn.dependent` were also
   added so `dependent fn` is uniform on declarations, signatures and function
   types. The V1 checker ignores the marker for typing; TIR lowering rejects
   it with a clear unsupported error.
5. **`declassify` is a runtime identity in V1.** The V1 checker treats the
   operand's base type as the result; no secrecy flow analysis exists yet.
6. **Effect declarations are not in the V1 typed/TIR model.** The typed model
   skips `Item::Effect`; TIR lowering rejects effect declarations and user
   effect names. This is intentional: there is no V1 TIR representation for
   user effects and silently dropping them would miscompile.
7. **Spec keyword counts in older historical notes.** Grammar v1.1/v1.2 notes
   in `themis-grammar-v1.md` and `lexer-allowlist.json` retain their historical
   counts (e.g. 112 keywords / 18 excluded words at v1.2); the current counts
   are 125 keywords / 11 excluded words at artifact 0.0.40. `conformance.json`
   `grammar_v1_1_part2_plan` now reports the current counts with a note.
8. **No new diagnostic codes.** All malformed new forms reuse existing
   `SYN-*` rows (`SYN-EXPECTED-TOKEN`, `SYN-EXPECTED-IDENT`,
   `SYN-EXPECTED-KEYWORD`, `SYN-UNEXPECTED-TOKEN`, `SYN-UNKNOWN-EFFECT`,
   `SYN-RESERVED-KEYWORD`); `spec/grammar/diagnostics.md` keeps the same 41
   template ids (only wording/count/expected-set text was aligned for grammar
   v1.3) and the diagnostics registry is unchanged.
