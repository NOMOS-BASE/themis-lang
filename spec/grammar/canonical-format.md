# Canonical format — Themis V1 grammar (C2 kw-record-delimited)

**Document ID:** THEMIS-GRAMMAR-CANON-001  
**Version:** 0.0.40  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §3.4  
**Date:** 1 January 2027  
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001 §3.4](../language/themis-language-design-spec.md))  
**Decision record:** [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); identifier naming policy [DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md); string literal escape form [DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md)

Reference artifact for the selected V1 grammar (Stage 0 candidate C2 `kw-record-delimited`).
English, ASCII-only.

## 1. Canonical form rule

One construct has exactly one canonical form. Let `parse` be the deterministic parser for
this variant and `print` the canonical printer defined below. For every accepted source
text `t`:

1. `t2 = print(parse(t))` is accepted by the same grammar.
2. `tree(parse(t2))` equals `tree(parse(t))` as an abstract syntax tree, including token
   spellings and literal values.
3. `parse` is total on the canonical output of every accepted tree, and `print(parse(t2))`
   equals `t2` byte for byte (text to parse to canonical text is idempotent).
4. The canonical text is ASCII-only, uses LF line endings and ends with exactly one LF.

The canonical printer never reorders constructs, never inserts implicit conversions,
never expands a macro or abbreviation, and never drops a construct; it is a total
function from the parse tree to text. A construct that has no canonical form is rejected
by the parser (SYN-EXCLUDED-CONSTRUCT, SYN-DISALLOWED-TOKEN, SYN-MISSING-EFFECTS,
SYN-MISSING-TYPE-ANNOTATION), not repaired by the printer.

## 2. Fixed whitespace and layout

- Indentation: two spaces per nesting level.
- Line endings and trailing whitespace: no trailing spaces; single LF ends every line; file ends with exactly one LF.
- One space between tokens unless a line start, line end or closing "end" attaches directly.
- No space after "(", "[" or "<"; no space before ")", "]" or ">"; comma is followed by one space inside brackets and braces. A generic parameter list or generic argument list keeps one space before "[" or "<".
- Function header: "fn NAME (params) -> Type effects ... do"; when the declaration has generic parameters, the list follows NAME with one space before "[": "fn NAME [T] (params) -> Type effects ... do" (measured: "fn musm_score_run [t] (p: duo <t>) -> t effects none do"). Record, enum, trait and impl declarations use the same one-space rule before "[": "record NAME [T] { ... }", "trait NAME [T] do", "impl [T] NAME for T do". Generic arguments attach to the type name with one space before "<": "Map <Text, Int>"-style (measured: "duo <t>", "holder <t>", "couple <t>"). Inside brackets there is no space after "[" or "<" and no space before "]" or ">": "[t]", "<t, u>".
- Parameter list: "name: Type" with ": " and ", " separators.
- Operators are words and always take one space on both sides: "a add b", "not x".
- Field access and call keep no space before "." or "(": "a.b", "f(x)".
- Record literal: "{ f: e, g: e }"; empty record is "{ }".
- Every block header line ends with " do"; "end" is alone on its own line at the block indent level.
- No blank line separates top-level items; each top-level item ends with its own end-of-line and the next item starts on the very next line.
- Grammar v1.3 keyword forms follow the same glue rules: `resume(EXPR)` attaches its mandatory parenthesis to the keyword (no space), `perform OP(args)` keeps one space after `perform` and attaches the argument list to the operation name, `handler EXPR with { ... }` and `refine T where <expr>` keep single spaces around keywords, `dependent fn` keeps one space between the two keywords, and `{ return x -> e, OP(p) -> e }` keeps the record-brace spacing with `, ` separators and no trailing comma.

## 3. Canonical form per construct

- Module header and module close: module keyword, id string, decimal generation, aliasing tree_borrows, do, newline, items, end.
- Identifiers: every identifier is written in `lower_snake_case` (DR-LDS-O02); the printer preserves the token spelling of the parse tree and never renames an identifier.
- String literals: printable ASCII 0x20 to 0x7E except the double quote and the trigger u{ is printed literally; every other character is printed as `u{HEX}` (uppercase hex, 1-6 digits, no leading zeros, Unicode scalar value); a literal `u{` is printed `u{75}{` and a literal double quote `u{22}` (DR-LDS-O03). No backslash escape exists.
- Function: header line ending in do, body statements each on one line, end on its own line.
- Record and enum declarations: one line inside { } with ", " separators; field as "name: Type".
- Trait and impl: header line ending in do, member signatures or functions indented one level, end on its own line.
- Const: one line "const NAME: Type = expr budget N".
- Export: one line "export version N" followed by the exported declaration; fn keeps its end on its own line.
- Statements: let, assignment, ret, load, unload, expression; each on one line; expressions never span lines.
- Scope and region: header line ending in do, body indented, end on its own line.
- Lifetime and region parameters: the lifetime list follows `generic_params` with one space before `[` and one space between the two lists: `fn NAME [T: Bound] [region r, region s] (p: borrow r T) -> borrow r T effects none do`. Inside the brackets there is no space after `[` or before `]`; entries are separated by `, ` and each entry is `region NAME` in the declared order (the printer preserves the declared order and never reorders parameters). The list is omitted when empty. Lifetime/region references keep the named form: "borrow r T", "borrow r mut T", "borrow static T"; the canonical printer never abbreviates a named lifetime and never inserts an elided lifetime (elision expands to the named form before printing canonical TIR, and canonical source written from a fully named tree is the named form).
- Region and arena blocks: header line "region NAME alloc ALLOCATOR do" or "arena NAME alloc ALLOCATOR do" ending in do, body statements indented one level, end on its own line; the handle NAME is written as declared and the allocator argument is the mandatory explicit identifier.
- Allocating expression: "alloc ALLOCATOR Type" with single spaces; the allocator identifier comes before the type, and a generic type argument keeps the existing one-space-before-< rule ("alloc a Map <Text, Int>").
- Structured scope: header line "scope NAME POLICY timeout N UNIT cancel TOKEN do", where POLICY is exactly "fail_fast" or "collect_all" and UNIT is exactly "milliseconds" or "seconds"; the clause order in the header is fixed as scope, NAME, POLICY, timeout, INT, UNIT, cancel, TOKEN, do. The body is indented one level: statements and child task blocks appear in source order; a child task block is "task NAME do" on its header line, its statements indented one more level, and "end" on its own line at the task indent. The scope body ends with "join" alone on its own line at the body indent level, followed by "end" alone on its own line at the scope indent level. The printer never moves, adds or removes a policy, timeout, cancel token or join marker.
- Cancellation: "checkpoint TOKEN" is one line with one space between the keyword and the token name; an effect set that contains cancellation writes the reserved effect value "cancel" inside the existing effects list ("effects cancel, io"), and a cancel-token parameter carries the modifier "cancel" ("cancel tok: CancelToken"); a region-handle parameter carries the modifier "region" ("region r: Region"); parameter modifiers keep the existing order rules and the declared parameter order.
- Two-tier atomic operations: "atomic seq load place", "atomic relaxed store place = atom" and "atomic seq cas place atom atom" with single spaces, "=" spaced on both sides, and exactly the tier "seq" or "relaxed"; no other ordering word is printed.
- Low-level marker: module-level block header "low_level do" at module item indent, its items indented one level using the normal item rules, "end" on its own line at the module item indent.
- If expression and match expression are single line; match arms use ", " and "p -> e".
- Generics: declaration parameters use "[T: Bound]" with one space before "[" after the declared name; type application uses "Name <A, B>" with one space before "<" only in type position.
- Captures and borrows: "move x", "borrow r x" and "borrow r mut x" with single spaces.
- Atomic operations: "atomic seq load place", "atomic relaxed store place = atom", "atomic seq cas place atom atom".
- Dispatch: "dispatch f(args)" with no space before the opening paren.
- Module boundary termination (DR-LDS-O09): the optional clause is written "termination abort" or "termination unwind" after "aliasing tree_borrows" and before "do" with single spaces; when the clause is absent the canonical printer omits it (default abort) and never adds an unwind clause.
- Explicit effect sets (DR-LDS-O14, DR-LDS-O13): the empty set is written "effects none"; a non-empty set is written "effects NAME, NAME" in the declared order with ", " separators and one space after "effects"; the effect names are the closed keyword set and are never reordered by the printer.
- Capability declaration and type (DR-LDS-O13): a declaration is "capability NAME" with the declared class when present ("capability NAME CLASS", single space, CLASS in the closed set); the type is "capability NAME" with single spaces.
- Grant declaration (DR-LDS-O13): "grant NAME at boundary BOUNDARY" with single spaces and the optional audit marker as one trailing " audit" when present; the printer never adds or drops the audit marker.
- Grant capability parameter requirement (grammar v1.2, WP-27): "requires r, s" follows the parameter type with single spaces and ", " between rights; the rights are printed in the fixed canonical order read, write, call, attenuate and an absent annotation prints nothing.
- Capability attenuation (DR-LDS-O13): "attenuate NAME { r, s }" with single spaces, "{ " after the opening brace and " }" before the closing brace, rights in declared order separated by ", "; the rights set is never empty.
- Result and Option (DR-LDS-O07): the types follow the generic type application spacing ("Result <T, E>", "Option <T>"); the constructors are the predeclared names "ok", "err", "some" in call form and the keyword atom "none".
- Propagation (DR-LDS-O07): "expr propagate" with single spaces; it is postfix only and never printed in prefix position.
- Error conversion (DR-LDS-O08): "convert_to TARGET (expr)" with one space after "convert_to" and one space before the opening paren of the parenthesised operand.
- Panic (DR-LDS-O09): "panic CLASS expr" with single spaces and CLASS exactly one of "invariant_violation", "resource_exhaustion" and "explicit_abort".
- Information-flow types and expressions (grammar v1.3): "secret T" with one space after the keyword and the inner type printed by the type rules (right-associative, so "secret secret T" keeps both prefixes); "declassify expr" with one space after the keyword and the operand printed by the expression rules (unary prefix form, never parenthesised implicitly).
- Refinement types (grammar v1.3): "refine T where expr" with single spaces; the base type is printed by the type rules and the predicate by the expression rules ("refine Int where it ge 0"); the keyword "where" is always printed. The identifier "it" is an ordinary identifier and is never renamed.
- Indexed arrays and dependent functions (grammar v1.3): the array size is printed as the declared integer literal or identifier ("array Int n", "array Int 4") with one space after "array" and before the size; a `dependent fn` declaration, trait/effect signature or function type prints "dependent" before "fn" ("dependent fn keep (n: Int, xs: array Int n) -> array Int n effects none do", "dependent fn (Int) -> Int").
- Trait specialization (grammar v1.3): "impl special [T] Trait for Type do" with "special" immediately after "impl" and before the optional generic/lifetime lists; an ordinary impl prints no "special".
- Detached tasks (grammar v1.3): "detached task NAME do" header line at statement indent, body statements indented one more level, "end" alone on its own line; "detached" and "task" are separated by one space.
- User effect declarations (grammar v1.3): "effect NAME do" at module item indent, each operation signature indented one level and printed exactly like a trait signature ("fn OP (p: T) -> R effects none"), "end" alone at the item indent; an effect with no operations prints the header and end with nothing between.
- Handler expressions (grammar v1.3): "handler EXPR with { clause, clause }" with single spaces around the operand and "with"; the operand expression is printed by the expression rules, clauses are comma-separated with ", " and no trailing comma, and the braces keep "{ " and " }". A return clause prints "return IDENT -> EXPR"; an operation clause prints "OP(name, name) -> EXPR" (empty parameter list prints "OP()"). The keyword "with" is always printed.
- Effect operations (grammar v1.3): "perform OP(args)" and "perform EFFECT.OP(args)" with one space after "perform", no spaces around ".", and no space before the opening parenthesis of the argument list; "resume(EXPR)" prints with no space between "resume" and the opening parenthesis and the operand printed by the expression rules.
- Effect lists with user effects (grammar v1.3): an `effects` list containing declared user effect names keeps the declared order and prints each name by its identifier spelling, exactly like the closed effect keywords ("effects State, memory_mutate").

## 4. Canonical sample

```text
module M id "pkg.demo" generation 2 aliasing tree_borrows do
  fn sum (a: Int, b: Int) -> Int effects none do
    ret a add b
  end
end
```

## 5. Idempotence check procedure

The GX-10 corpus and the round-trip conformance suite check, for each accepted sample:

1. `parse(t)` succeeds and produces tree A with zero syntax diagnostics.
2. `t2 = print(A)`; `parse(t2)` succeeds and produces tree A' equal to A.
3. `print(A')` equals `t2` byte for byte.
4. `t2` contains no non-ASCII byte and no trailing space; it ends with one LF.

A rejected sample must produce a structured diagnostic with a template id from
`diagnostics.md` and must not be silently normalized or recovered.

## 6. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.40 | 1 January 2027 | Added canonical rules for the grammar v1.3 post-V1 language syntax surface: `secret T` / `declassify expr`, `refine T where expr`, `array T IDENT` and `dependent fn`, `impl special`, `detached task`, `effect NAME do ... end`, `handler EXPR with { ... }`, `perform` and `resume`, and user effect names in `effects` lists. Existing canonical rules unchanged. | THEMIS-GRAMMAR-CANON-001 |
| 0.0.22 | 30 December 2026 | Initial publication as part of THEMIS-GRAMMAR-001 (candidate C2 `kw-record-delimited`). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.23 | 30 December 2026 | Added the canonical identifier spelling (lower_snake_case, DR-LDS-O02) and the canonical string literal escape form u{HEX} (DR-LDS-O03); no other canonical rule changed. | THEMIS-GRAMMAR-CANON-001 |
| 0.0.24 | 30 December 2026 | Version header aligned to the 0.0.24 release set; no content change (SYN-NESTING-DEPTH diagnostic template recorded in the grammar artifact diagnostics registry). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.25 | 30 December 2026 | Errata: corrected the whitespace and layout prose in section 2 to match the canonical printer and the golden corpus (one space before "[" after a declared name and before "<" for a generic argument; no blank line between top-level items), aligned the section 3 generics bullet, and noted the space-before rule in the token spacing bullet; no canonical rule changed. | THEMIS-GRAMMAR-CANON-001 |
| 0.0.26 | 30 December 2026 | Version header aligned to the 0.0.26 release set; no content change (diagnostics schema and code registry companion artifact published under `spec/diagnostics/`, record DR-LDS-D12). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.27 | 30 December 2026 | Version header aligned to the 0.0.27 release set; no content change (TIR schema companion artifact published at schema version 0.0.2 and canonical form version 0.0.2 under `spec/tir/`). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.28 | 30 December 2026 | Version header aligned to the 0.0.28 release set; no content change (TIR schema companion artifact republished at schema version 0.0.3 and canonical form version 0.0.3 under `spec/tir/`). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.29 | 30 December 2026 | Version header aligned to the 0.0.29 release set; no canonical rule changed (TIR schema companion artifact republished at schema version 0.0.4 and canonical form version 0.0.4 under `spec/tir/`). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.30 | 30 December 2026 | Version header aligned to the 0.0.30 release set; no canonical rule changed (TIR schema companion artifact republished at schema version 0.0.5 and canonical form version 0.0.5 under `spec/tir/`). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.31 | 30 December 2026 | Version header aligned to the 0.0.31 release set; no canonical rule changed (the Architecture Specification closes OD-03, OD-05, OD-09, OD-10 and OD-11). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.32 | 30 December 2026 | Version header aligned to the 0.0.32 release set; no canonical rule changed (the Architecture Specification closes D-29, record DR-ARCH-D29). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.33 | 30 December 2026 | Version header aligned to the 0.0.33 release set; no canonical rule changed (the Architecture Specification closes D-30, record DR-ARCH-D30). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.34 | 30 December 2026 | Version header aligned to the 0.0.34 release set; no canonical rule changed (the Architecture Specification §8.2 links the published bytecode companion artifact THEMIS-BYTECODE-001 under `spec/bytecode/`). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.35 | 30 December 2026 | Version header aligned to the 0.0.35 release set; no canonical rule changed (diagnostics schema 1.1 and diagnostics code registry version 0.0.2 are published under `spec/diagnostics/`). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.36 | 30 December 2026 | Version header aligned to the 0.0.36 release set; no canonical rule changed (the owning specifications replace the remaining OPEN wording for decided items; no decision value or status changed). | THEMIS-GRAMMAR-CANON-001 |
| 0.0.37 | 31 December 2026 | Added canonical rules for grammar v1.1 part 1: lifetime/region parameter order and named lifetime references (DR-LDS-O05), region and arena blocks and the `alloc` expression (DR-LDS-O06), the structured scope header order, child task block and `join` marker (DR-LDS-O10), the two-tier `atomic` operation forms (DR-LDS-D04), the `low_level` block and the `cancel`/`region` parameter modifiers and `cancel` effect value; the atomic operations bullet replaced the previous `load`/`store`/`cas` forms. | THEMIS-GRAMMAR-CANON-001 |
| 0.0.39 | 1 January 2027 | Added the canonical rule for the grammar v1.2 grant capability parameter requirement annotation: `requires r, s` after the parameter type, rights in the fixed canonical order read, write, call, attenuate, absent annotation omitted. No existing canonical rule changed. | THEMIS-GRAMMAR-CANON-001 |
| 0.0.38 | 31 December 2026 | Added canonical rules for grammar v1.1 part 2: the module boundary termination clause (DR-LDS-O09), effect sets and the closed effect names (DR-LDS-O14, DR-LDS-O13), capability declaration, type, grant and attenuation (DR-LDS-O13), `Result`/`Option` types and constructors (DR-LDS-O07), postfix `propagate`, `convert_to` and the panic classes (DR-LDS-O07, DR-LDS-O08, DR-LDS-O09). No existing canonical rule changed. | THEMIS-GRAMMAR-CANON-001 |
