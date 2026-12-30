# Canonical format — Themis V1 grammar (C2 kw-record-delimited)

**Document ID:** THEMIS-GRAMMAR-CANON-001  
**Version:** 0.0.36  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §3.4  
**Date:** 30 December 2026  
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
- If expression and match expression are single line; match arms use ", " and "p -> e".
- Generics: declaration parameters use "[T: Bound]" with one space before "[" after the declared name; type application uses "Name <A, B>" with one space before "<" only in type position.
- Captures and borrows: "move x", "borrow r x" and "borrow r mut x" with single spaces.
- Atomic operations: "load seq place", "store relaxed place expr", "cas seq place expr expr".
- Dispatch: "dispatch f(args)" with no space before the opening paren.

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
