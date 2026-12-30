# Diagnostic templates — Themis V1 grammar (C2 kw-record-delimited)

**Document ID:** THEMIS-GRAMMAR-DIAG-001  
**Version:** 0.0.36  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §3.4  
**Date:** 30 December 2026  
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001 §3.4](../language/themis-language-design-spec.md))  
**Decision record:** [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); string literal escape form [DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md)

Reference artifact for the selected V1 grammar (Stage 0 candidate C2 `kw-record-delimited`).
English, ASCII-only. Every syntax diagnostic emitted by the C2 parser conforms to the
versioned JSON diagnostics schema decided by [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md).
This file lists the reference template set for syntax category diagnostics; compiler codes
from other categories (type, ownership, effect, coherence, const budget, module load) are
outside this artifact.

## 1. Diagnostic envelope and field schema

Required fields on every diagnostic:

- `schema_version`: string, diagnostics schema version (`1.1`).
- `code`: stable template id from the table in section 3; additive-only registry.
- `severity`: closed enum member; every syntax diagnostic is `error`.
- `category`: closed enum member; every syntax diagnostic is `syntax`.
- `span`: source range object, see section 2.
- `subject`: string or null; the stable symbol ID of the semantic subject when the
  diagnostic has one, null when it has no symbol subject.
- `expected`: list of ASCII strings; the expected token set or expected form.
- `actual`: ASCII string; the offending token spelling, newline marker, or `EOF`.
- `constraints`: list of ASCII strings; the rule that was violated.
- `related`: list of spans; for example the first occurrence of a duplicate field.
- `remediation`: null when no fix exists, otherwise an object with `span`, `replacement`
  and `applicability` from the closed enum {MachineApplicable, MaybeIncorrect,
  HasPlaceholders, Unspecified}. Only MachineApplicable is auto-applied.
- `rendered`: text view derived only from the structured fields by the formula of
  [THEMIS-DIAG-REG-001 §1.4](../diagnostics/themis-diagnostics-registry.md):
  `line <start_line>:<start_col>: <code>: expected <expected joined " or ">, found <actual>`,
  or `line <start_line>:<start_col>: <code>: found <actual>` when `expected` is empty.

Example envelope for one C2 diagnostic:

```json
{
  "schema_version": "1.1",
  "code": "SYN-ATOMIC-TIER-INVALID",
  "severity": "error",
  "category": "syntax",
  "span": {"file": "main.themis", "start_byte": 142, "end_byte": 149,
           "start_line": 7, "start_col": 13, "end_line": 7, "end_col": 20},
  "subject": null,
  "expected": ["seq", "relaxed"],
  "actual": "acquire",
  "constraints": ["two-tier atomics: seq or relaxed only"],
  "related": [],
  "remediation": {"span": {"start_byte": 142, "end_byte": 149},
                  "replacement": "relaxed",
                  "applicability": "MaybeIncorrect"},
  "rendered": "line 7:13: SYN-ATOMIC-TIER-INVALID: expected seq or relaxed, found acquire"
}
```

## 2. Span semantics

- `start_byte` and `end_byte` are zero-based byte offsets; `end_byte` is exclusive.
- Source is ASCII-only, so one byte equals one character and one column.
- `start_line`, `end_line` are one-based; `start_col`, `end_col` are one-based columns.
- A span covers a full token, or a zero-width position for a missing token.
- For end of input, `start_byte` = `end_byte` = source length, and the column is the
  length of the last line plus one.
- For a missing token, the span is zero-width at the insertion point.
- For an unterminated block, `start_byte` is the opening delimiter and `end_byte` is the
  source length, so the whole open region is highlighted.

## 3. Reference templates

| Template id | Trigger | expected | actual | remediation applicability | fix |
| --- | --- | --- | --- | --- | --- |
| SYN-EXPECTED-TOKEN | The next token is not one of the tokens a production allows at that position. | list of terminal spellings from the failing production | spelling of the offending token | MachineApplicable when exactly one expected token can be inserted or substituted; else Unspecified | insert or replace one token from expected |
| SYN-UNEXPECTED-TOKEN | A token is syntactically valid but no production accepts it in the current context. | the legal continuation set after the previous token | spelling of the offending token | Unspecified | none |
| SYN-UNEXPECTED-EOF | Input ends inside a construct that still requires tokens. | closing token or continuation set | end of input | HasPlaceholders | append the missing closing token |
| SYN-EXPECTED-IDENT | A non-keyword token appears where an identifier is required (for example an INT or STRING). | [IDENT] | spelling of the offending token | Unspecified | none |
| SYN-EXPECTED-TYPE | A token that cannot start a type appears in a type position. | Int, Float, Bool, Text, Bytes, Unit, Allocator, IDENT, "(", "record", "array", "slice", "linear", "atomic", "borrow", or "fn" | spelling of the offending token | Unspecified | none |
| SYN-EXPECTED-EXPR | An expression is required but the next token cannot start one, including end of line or terminator. | INT, FLOAT, STRING, true, false, unit, IDENT, "(", "{", "array", "if", "match", "atomic", "load", "store", "cas", "dispatch", "not", "move", or "borrow" | spelling of the offending token or newline | MaybeIncorrect | supply a placeholder expression |
| SYN-EXPECTED-KEYWORD | A mandatory structural keyword is missing at the point the production requires it. | the one required keyword | spelling of the offending token or end of input | MachineApplicable when the keyword is fixed by the production; else Unspecified | insert the required keyword |
| SYN-UNTERMINATED-BLOCK | Input ends with a block still open: its closing delimiter was never seen. | the keyword "end" on its own line | EOF | MachineApplicable | append the closing delimiter at end of input |
| SYN-UNTERMINATED-STRING | A string literal starts with double quote and reaches end of line without the closing quote. | closing double quote before end of line | end of line inside string | MaybeIncorrect | close the string with a double quote |
| SYN-INVALID-ESCAPE | A string literal contains a u{...} escape sequence that is not a valid escape: the closing } is missing, the hex part is empty, contains a non-hex character, has more than 6 digits or a leading zero, or encodes a code point outside 0 to 10FFFF or a surrogate; or a raw u{ sequence appears where an escape or encoded u{75}{ is required. | a valid u{HEX} escape (uppercase hex, 1-6 digits, no leading zeros, Unicode scalar value) or the encoded literal u{75}{ | the escape text as written | MachineApplicable when the intended code point was written and the text is a known typo; else Unspecified | replace with a valid u{HEX} escape or u{75}{ |
| SYN-EXCLUDED-CONSTRUCT | A reserved excluded-V1 word (one of the 18 reserved excluded words) appears; no terminal or production accepts it. | no production accepts this word; identifiers cannot use it | the reserved excluded word | Unspecified | none; the construct is outside the closed V1 subset |
| SYN-RESERVED-KEYWORD | A language keyword appears in an identifier position. | [IDENT] | the keyword spelling | MaybeIncorrect | rename the identifier to a non-reserved name |
| SYN-NON-ASCII-CHARACTER | A byte outside 0x00 to 0x7F appears in source text. | ASCII character (0x00 to 0x7F) | first non-ASCII byte shown as U+XXXX and hex bytes | Unspecified | none; source is ASCII-only |
| SYN-MISSING-TYPE-ANNOTATION | A module or signature boundary position (fn parameter, return type, record field, const type) has no type annotation. | colon and type annotation at a module or signature boundary | the parameter or field name without annotation | HasPlaceholders | insert colon and a placeholder type |
| SYN-MISSING-EFFECTS | A function signature omits the mandatory explicit effect set. | effects clause (effects none for the empty set) | token after the return type | MachineApplicable | insert effects none |
| SYN-DUPLICATE-FIELD | A record declaration or record literal repeats a field name. | unique field names inside one record | the repeated field name and its first span in related | Unspecified | none; related diagnostic points at the first field |
| SYN-ATOMIC-TIER-INVALID | An atomic load, store or cas names an ordering other than the two-tier closed set. | [seq, relaxed] | the identifier written in tier position | MaybeIncorrect | replace the tier with seq or relaxed |
| SYN-DISALLOWED-TOKEN | A character or token outside this variant's punctuation allowlist or outside its legal position appears. | the 13-token allowlist ( ) { } , : = -> . [ ] < >; angle brackets only in type position | the disallowed token | Unspecified | none |
| SYN-NESTING-DEPTH | Expression, type, pattern or block nesting exceeds the parser's declared maximum nesting depth. | nesting depth at most 128 | the depth reached and the offending token spelling | Unspecified | reduce nesting below the limit; split into a helper declaration or a named record/const |

## 4. Variant-specific notes

- Block open delimiter: "do" at the end of a block header line; block close delimiter: "end" on its own line.
- Statement or declaration boundary: newline; there is no statement terminator punctuation.
- Missing effect set fix insertion form: effects none.
- Mandatory keywords checked by SYN-EXPECTED-KEYWORD: aliasing tree_borrows in the module header, do at the end of every block header, effects after a return type, then and else in an if expression, end at a block close.
- Disallowed tokens checked by SYN-DISALLOWED-TOKEN: semicolon ";", angle bracket "<" or ">" in expression position, symbolic operators "+" "-" "*" "/" "==" "!=", and any character outside the allowlist.
- Invalid atomic tier example: `store acquire a 1`; expected is [seq, relaxed].
- Missing boundary annotation example: `fn f (x) -> Int`; expected is a
  type annotation at every fn parameter and return type, record field and const type;
  a local `let` type annotation stays optional (local HM inference).
- Duplicate record field spans the second occurrence and lists the first occurrence in `related`.
- Excluded-V1 words are excluded from IDENT and from every keyword and terminal;
  the lexer reports SYN-EXCLUDED-CONSTRUCT, never SYN-EXPECTED-IDENT.
- String escape form (DR-LDS-O03): a string literal writes printable ASCII 0x20 to 0x7E
  literally except the double quote and the trigger u{, and every other character as
  u{HEX} (uppercase hex, 1-6 digits, no leading zeros, Unicode scalar value); the literal
  u{ is written u{75}{. There is no backslash escape; backslash is an ordinary printable
  ASCII content byte. A malformed u{...} sequence or a raw u{ is reported with
  SYN-INVALID-ESCAPE.
- Nesting depth guard: the parser declares a maximum nesting depth of 128 for expressions,
  types, patterns and blocks. A source that nests deeper than 128 is rejected with
  SYN-NESTING-DEPTH; the diagnostic records the depth reached and the spelling of the
  offending token. The template is an additive registry entry; no existing code changed.

## 5. Coverage cross-check

19 templates are defined. All templates are reachable from the C2 grammar except
SYN-DUPLICATE-FIELD and SYN-ATOMIC-TIER-INVALID which are parse-tree checks at a single
production point, SYN-NESTING-DEPTH which is a parser nesting guard, and SYN-INVALID-ESCAPE
and SYN-EXCLUDED-CONSTRUCT which are lexer checks (string escapes and reserved excluded
words).

## 6. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.22 | 30 December 2026 | Initial publication as part of THEMIS-GRAMMAR-001 (candidate C2 `kw-record-delimited`, 18 syntax templates). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.23 | 30 December 2026 | SYN-INVALID-ESCAPE reconciled with the u{HEX} string literal escape form (DR-LDS-O03); the backslash escape list is removed; 18 templates unchanged. | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.24 | 30 December 2026 | Added SYN-NESTING-DEPTH for the parser nesting depth guard of 128 as an additive registry entry (19 templates); no existing template changed. | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.25 | 30 December 2026 | Version header aligned to the 0.0.25 release set; no content change (canonical-format.md errata for generic spacing and top-level item layout; no template changed). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.26 | 30 December 2026 | Version header aligned to the 0.0.26 release set; no template changed. The 19 syntax templates of §3 are registry rows of the diagnostics schema and code registry companion artifact under `spec/diagnostics/` (THEMIS-DIAG-REG-001, version 0.0.1, record DR-LDS-D12). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.27 | 30 December 2026 | Version header aligned to the 0.0.27 release set; no template changed (TIR schema companion artifact published at schema version 0.0.2 and canonical form version 0.0.2 under `spec/tir/`). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.28 | 30 December 2026 | Version header aligned to the 0.0.28 release set; no template changed (TIR schema companion artifact republished at schema version 0.0.3 and canonical form version 0.0.3 under `spec/tir/`). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.29 | 30 December 2026 | Version header aligned to the 0.0.29 release set; no template changed (TIR schema companion artifact republished at schema version 0.0.4 and canonical form version 0.0.4 under `spec/tir/`). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.30 | 30 December 2026 | Version header aligned to the 0.0.30 release set; no template changed (TIR schema companion artifact republished at schema version 0.0.5 and canonical form version 0.0.5 under `spec/tir/`). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.31 | 30 December 2026 | Version header aligned to the 0.0.31 release set; no template changed (the Architecture Specification closes OD-03, OD-05, OD-09, OD-10 and OD-11). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.32 | 30 December 2026 | Version header aligned to the 0.0.32 release set; no template changed (the Architecture Specification closes D-29, record DR-ARCH-D29). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.33 | 30 December 2026 | Version header aligned to the 0.0.33 release set; no template changed (the Architecture Specification closes D-30, record DR-ARCH-D30). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.34 | 30 December 2026 | Version header aligned to the 0.0.34 release set; no template changed (the Architecture Specification §8.2 links the published bytecode companion artifact THEMIS-BYTECODE-001 under `spec/bytecode/`). | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.35 | 30 December 2026 | Version header aligned to the 0.0.35 release set; §1 aligns the envelope to diagnostics schema 1.1 (adds the `subject` string-or-null field and the `rendered` formula of THEMIS-DIAG-REG-001 §1.4 with the code segment); no template of §3 changed. | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.36 | 30 December 2026 | Version header aligned to the 0.0.36 release set; no template changed (the owning specifications replace the remaining OPEN wording for decided items; no decision value or status changed). | THEMIS-GRAMMAR-DIAG-001 |
