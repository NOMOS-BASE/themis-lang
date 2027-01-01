# Diagnostic templates — Themis V1 grammar (C2 kw-record-delimited)

**Document ID:** THEMIS-GRAMMAR-DIAG-001  
**Version:** 0.0.40  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §3.4  
**Date:** 1 January 2027  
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

- `schema_version`: string, diagnostics schema version (`1.2`).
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
  "schema_version": "1.2",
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
| SYN-EXPECTED-TYPE | A token that cannot start a type appears in a type position. | Int, Float, Bool, Text, Bytes, Unit, Allocator, Region, Result, Option, IDENT, "(", "record", "array", "slice", "linear", "atomic", "secret", "refine", "borrow", "capability", "dependent", or "fn" | spelling of the offending token | Unspecified | none |
| SYN-EXPECTED-EXPR | An expression is required but the next token cannot start one, including end of line or terminator. | INT, FLOAT, STRING, true, false, unit, none, IDENT, "(", "{", "array", "if", "match", "atomic", "alloc", "dispatch", "attenuate", "convert_to", "panic", "handler", "perform", "resume", "not", "move", "borrow", or "declassify" | spelling of the offending token or newline | MaybeIncorrect | supply a placeholder expression |
| SYN-EXPECTED-KEYWORD | A mandatory structural keyword is missing at the point the production requires it. | the one required keyword | spelling of the offending token or end of input | MachineApplicable when the keyword is fixed by the production; else Unspecified | insert the required keyword |
| SYN-UNTERMINATED-BLOCK | Input ends with a block still open: its closing delimiter was never seen. | the keyword "end" on its own line | EOF | MachineApplicable | append the closing delimiter at end of input |
| SYN-UNTERMINATED-STRING | A string literal starts with double quote and reaches end of line without the closing quote. | closing double quote before end of line | end of line inside string | MaybeIncorrect | close the string with a double quote |
| SYN-INVALID-ESCAPE | A string literal contains a u{...} escape sequence that is not a valid escape: the closing } is missing, the hex part is empty, contains a non-hex character, has more than 6 digits or a leading zero, or encodes a code point outside 0 to 10FFFF or a surrogate; or a raw u{ sequence appears where an escape or encoded u{75}{ is required. | a valid u{HEX} escape (uppercase hex, 1-6 digits, no leading zeros, Unicode scalar value) or the encoded literal u{75}{ | the escape text as written | MachineApplicable when the intended code point was written and the text is a known typo; else Unspecified | replace with a valid u{HEX} escape or u{75}{ |
| SYN-EXCLUDED-CONSTRUCT | A reserved excluded word (one of the 11 reserved excluded words) appears; no terminal or production accepts it. | no production accepts this word; identifiers cannot use it | the reserved excluded word | Unspecified | none; the construct is outside the closed V1 subset |
| SYN-RESERVED-KEYWORD | A language keyword appears in an identifier position. | [IDENT] | the keyword spelling | MaybeIncorrect | rename the identifier to a non-reserved name |
| SYN-NON-ASCII-CHARACTER | A byte outside 0x00 to 0x7F appears in source text. | ASCII character (0x00 to 0x7F) | first non-ASCII byte shown as U+XXXX and hex bytes | Unspecified | none; source is ASCII-only |
| SYN-MISSING-TYPE-ANNOTATION | A module or signature boundary position (fn parameter, return type, record field, const type) has no type annotation. | colon and type annotation at a module or signature boundary | the parameter or field name without annotation | HasPlaceholders | insert colon and a placeholder type |
| SYN-MISSING-EFFECTS | A function signature omits the mandatory explicit effect set. | effects clause (effects none for the empty set) | token after the return type | MachineApplicable | insert effects none |
| SYN-DUPLICATE-FIELD | A record declaration or record literal repeats a field name. | unique field names inside one record | the repeated field name and its first span in related | Unspecified | none; related diagnostic points at the first field |
| SYN-ATOMIC-TIER-INVALID | An atomic load, store or cas names an ordering other than the two-tier closed set. | [seq, relaxed] | the identifier written in tier position | MaybeIncorrect | replace the tier with seq or relaxed |
| SYN-DISALLOWED-TOKEN | A character or token outside this variant's punctuation allowlist or outside its legal position appears. | the 13-token allowlist ( ) { } , : = -> . [ ] < >; angle brackets only in type position | the disallowed token | Unspecified | none |
| SYN-NESTING-DEPTH | Expression, type, pattern or block nesting exceeds the parser's declared maximum nesting depth. | nesting depth at most 128 | the depth reached and the offending token spelling | Unspecified | reduce nesting below the limit; split into a helper declaration or a named record/const |
| SYN-MISSING-LIFETIME-PARAM | A reference type in a declaration signature has no lifetime name and no restricted elision case of DR-LDS-O05 applies: the declaration has no input reference lifetime (or the output reference is not tied to a single total input lifetime) and the reference is not in the module/static region. | a declared lifetime parameter name from the declaration's lifetime list, or "static" | the type as written without a lifetime name | HasPlaceholders | add a named lifetime parameter to the declaration's lifetime list and write "borrow NAME T" |
| SYN-AMBIGUOUS-LIFETIME | An output reference lifetime would be elided while the signature has two or more input reference lifetimes, so no single total elision case applies. | an explicit named lifetime parameter on the output reference | the elided output reference type | Unspecified | none; name the output lifetime explicitly |
| SYN-LIFETIME-UNDECLARED | A borrow type or borrow expression names a lifetime/region that is not a declared lifetime parameter of the enclosing declaration and is not "static". | a declared lifetime parameter of the enclosing declaration, or "static" | the lifetime identifier written in lifetime position | Unspecified | none; declare the lifetime parameter or use a declared name |
| SYN-MISSING-ALLOCATOR | An allocating operation is written without its explicit allocator argument (DR-LDS-O06: no implicit default allocator). | "alloc" followed by an allocator value and a type: alloc ALLOCATOR Type | the token found where the allocator argument is required | HasPlaceholders | insert an explicit allocator value before the allocated type |
| SYN-REGION-HANDLE-OUT-OF-SCOPE | A region or arena handle name is used outside the block that introduces it or outside a declared "region NAME: Region" parameter position. | a region handle in scope: the handle of the enclosing region/arena block or a declared region parameter | the out-of-scope handle name | Unspecified | none; the handle is local to its block or must be declared as a region parameter |
| SYN-MISSING-SCOPE-POLICY | A scope header omits the failure policy (DR-LDS-O10: no default failure policy). | "fail_fast" or "collect_all" | the token found after the scope name | MachineApplicable when the token is "timeout" and a policy is the only missing element; else HasPlaceholders | insert "fail_fast" before the timeout clause |
| SYN-MISSING-SCOPE-TIMEOUT | A scope header omits the timeout clause (DR-LDS-O10: no unbounded timeout). | "timeout" followed by a positive decimal integer and "milliseconds" or "seconds" | the token found after the failure policy | HasPlaceholders | insert "timeout N UNIT" with a positive integer and a closed unit |
| SYN-SCOPE-TIMEOUT-INVALID | A scope timeout clause names a time unit outside the closed set or a duration that is not a positive decimal integer. | "milliseconds" or "seconds"; a positive decimal integer duration | the unit or duration token as written | MaybeIncorrect | replace with a positive integer and milliseconds or seconds |
| SYN-MISSING-SCOPE-JOIN | A scope block has no join marker before its closing "end" (DR-LDS-O10: scope exit joins every child). | the keyword "join" on its own line before "end" | the token found where "join" is required, typically "end" | MachineApplicable | insert "join" on its own line before "end" |
| SYN-TASK-OUTSIDE-SCOPE | A task block appears outside any scope block (DR-LDS-O10: the scope is the only task-creation form; no detached task exists). | a "scope ... do ... join ... end" block enclosing the task | the keyword "task" at the offending position | Unspecified | none; move the task into a scope block |
| SYN-CHILD-HANDLE-ESCAPE | A child task handle name is used outside the scope block that owns it. | a child handle inside the scope block that spawned it | the child handle name used outside the scope | Unspecified | none; the child handle is owned by the scope and cannot escape it |
| SYN-LOW-LEVEL-MISPLACED | The "low_level" marker appears anywhere other than module top level (inside a function body, nested inside another low_level block, or in a declaration position). | "low_level do ... end" as a module item at module top level | the keyword "low_level" at the offending position | Unspecified | none; place the low_level block at module top level |
| SYN-CANCEL-TOKEN-UNDECLARED | A checkpoint names a cancel token that is neither the enclosing scope's declared token nor a parameter with the "cancel" modifier in scope. | the enclosing scope's declared cancel token name or a "cancel" parameter name in scope | the token identifier written at the checkpoint | Unspecified | none; name the declared cancel token |
| SYN-UNKNOWN-EFFECT | An effect name in an effects list is neither a member of the closed effect keyword set nor a user effect declared by `effect NAME do ... end` in the module (grammar v1.3; DR-LDS-O14, DR-LDS-O13). | a closed effect name: memory_mutate, filesystem, network, process_control, clock, random, logging, device, environment, task_control, or cancel; or a declared user effect name | the identifier or keyword written in effect position | MaybeIncorrect | replace with a member of the closed effect keyword set or declare the user effect with `effect NAME do ... end` |
| SYN-DUPLICATE-EFFECT | One effects list repeats an effect name. | each effect name at most once in one effects list | the repeated effect name with its first span in related | MachineApplicable when the repeated entry is the only defect; else Unspecified | remove the repeated effect name |
| SYN-INVALID-CAPABILITY-CLASS | The token after a capability declaration name is not a member of the closed capability class set (DR-LDS-O13). | a closed class: filesystem, network, process_control, ffi, or device; or an omitted class for the default attenuable generic class | the token written in class position | MaybeIncorrect | replace with a closed class or remove the class token for the generic class |
| SYN-MISSING-AUDIT-MARKER | A grant declaration for a non-attenuable capability class (process_control, ffi or device) has no audit marker (DR-LDS-O13). | the keyword "audit" after the boundary name | the token found where "audit" is required, typically the end of the declaration line | MachineApplicable | append " audit" to the grant declaration |
| SYN-INVALID-CAPABILITY-RIGHT | A token in an attenuation rights set is not a member of the closed rights set (DR-LDS-O13). | a closed right: read, write, call, or attenuate | the token written in rights position | MaybeIncorrect | replace with a member of the closed rights set |
| SYN-DUPLICATE-RIGHT | One attenuation rights set repeats a right. | each right at most once in one rights set | the repeated right with its first span in related | MachineApplicable when the repeated entry is the only defect; else Unspecified | remove the repeated right |
| SYN-INVALID-PANIC-CLASS | The token in panic class position is not a member of the closed three-member panic classification (DR-LDS-O09). | invariant_violation, resource_exhaustion, or explicit_abort | the token written in panic class position | MaybeIncorrect | replace with one of the three admitted panic classes |
| SYN-PROPAGATE-MISPLACED | "propagate" appears where no operand precedes it (DR-LDS-O07: propagation is postfix only). | an expression before "propagate": expr propagate | the keyword "propagate" at the offending position | Unspecified | none; write the propagated operand before "propagate" |
| SYN-UNWIND-MISPLACED | "unwind" appears anywhere other than a module boundary termination clause (DR-LDS-O09: unwind is only an explicit opt-in boundary contract). | "termination unwind" in the module header after "aliasing tree_borrows" and before "do" | the keyword "unwind" at the offending position | Unspecified | none; declare the module boundary termination clause or remove "unwind" |

## 4. Variant-specific notes

- Block open delimiter: "do" at the end of a block header line; block close delimiter: "end" on its own line.
- Statement or declaration boundary: newline; there is no statement terminator punctuation.
- Missing effect set fix insertion form: effects none.
- Mandatory keywords checked by SYN-EXPECTED-KEYWORD: aliasing tree_borrows in the module header, do at the end of every block header, effects after a return type, then and else in an if expression, end at a block close, and invariant_violation, resource_exhaustion or explicit_abort after panic.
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
- Grammar v1.1 part 1 templates (release set 0.0.37): the 13 templates from
  SYN-MISSING-LIFETIME-PARAM to SYN-CANCEL-TOKEN-UNDECLARED cover the new productions.
  SYN-MISSING-LIFETIME-PARAM, SYN-AMBIGUOUS-LIFETIME and SYN-LIFETIME-UNDECLARED are
  signature checks over the declared lifetime parameter list (DR-LDS-O05).
  SYN-MISSING-ALLOCATOR and SYN-REGION-HANDLE-OUT-OF-SCOPE are region/arena checks
  (DR-LDS-O06). SYN-MISSING-SCOPE-POLICY, SYN-MISSING-SCOPE-TIMEOUT,
  SYN-SCOPE-TIMEOUT-INVALID, SYN-MISSING-SCOPE-JOIN, SYN-TASK-OUTSIDE-SCOPE,
  SYN-CHILD-HANDLE-ESCAPE and SYN-CANCEL-TOKEN-UNDECLARED are structured-scope checks
  (DR-LDS-O10). SYN-LOW-LEVEL-MISPLACED guards the module-level marker (THEMIS-LANG-LDS-001
  section 6.3). SYN-ATOMIC-TIER-INVALID keeps its meaning and now applies to the
  "atomic seq|relaxed load|store|cas" forms; the non-atomic conflicting access rule of
  DR-LDS-D04 is a data-race rejection with a compiler diagnostic and does not add a syntax
  template.
- Grammar v1.1 part 2 templates (release set 0.0.38): the 9 templates from
  SYN-UNKNOWN-EFFECT to SYN-UNWIND-MISPLACED cover the new productions.
  SYN-UNKNOWN-EFFECT, SYN-DUPLICATE-EFFECT and SYN-MISSING-EFFECTS are effect-set
  checks (DR-LDS-O14, DR-LDS-O13); SYN-INVALID-CAPABILITY-CLASS,
  SYN-MISSING-AUDIT-MARKER, SYN-INVALID-CAPABILITY-RIGHT and SYN-DUPLICATE-RIGHT
  are capability declaration and attenuation checks (DR-LDS-O13);
  SYN-INVALID-PANIC-CLASS, SYN-PROPAGATE-MISPLACED and SYN-UNWIND-MISPLACED are
  error-model and boundary checks (DR-LDS-O07, DR-LDS-O08, DR-LDS-O09). The
  semantic obligations of the same family are registry codes in the `effect`,
  `capability` and `error` categories (`EFX-*`, `CAP-*`, `ERR-*`) and are not
  syntax templates: an effect outside the caller's declared set is
  `EFX-OUTSIDE-SET`, a rights superset at attenuation is `CAP-RIGHTS-WIDEN`, a
  required capability absent from the call path is `CAP-ABSENT`, propagation on
  a non-Result/Option type is `ERR-PROPAGATE-OPERAND`, a missing conversion
  relation is `ERR-CONVERSION-MISSING` and a panic site with a live linear
  value or capability is `ERR-PANIC-LIVE-LINEAR` or `ERR-PANIC-LIVE-CAPABILITY`.
- Missing scope policy example: `scope s timeout 5 seconds cancel tok do ... join ... end`;
  expected [fail_fast, collect_all]. Missing lifetime example: `fn f (b: borrow Image) -> borrow Image`
  with no lifetime parameter and one input reference expands by the restricted elision case
  and is accepted; `fn g (a: borrow r1 Image, b: borrow r2 Image) -> borrow Image` is rejected
  with SYN-AMBIGUOUS-LIFETIME. Undeclared lifetime example: `fn h (x: Item) -> borrow q Item`
  without a `[region q]` list is rejected with SYN-LIFETIME-UNDECLARED.

## 5. Coverage cross-check

41 templates are defined. All templates are reachable from the C2 grammar except
SYN-DUPLICATE-FIELD and SYN-ATOMIC-TIER-INVALID which are parse-tree checks at a single
production point, SYN-DUPLICATE-EFFECT, SYN-DUPLICATE-RIGHT, SYN-INVALID-CAPABILITY-CLASS,
SYN-MISSING-AUDIT-MARKER, SYN-INVALID-PANIC-CLASS, SYN-PROPAGATE-MISPLACED and
SYN-UNWIND-MISPLACED which are parse-tree or signature checks over one production point or
one declaration, SYN-NESTING-DEPTH which is a parser nesting guard, and SYN-INVALID-ESCAPE
and SYN-EXCLUDED-CONSTRUCT which are lexer checks (string escapes and reserved excluded
words). The 13 templates added in release set 0.0.37 are parse-tree or signature checks
over the grammar v1.1 part 1 productions and the 9 templates added in release set 0.0.38
are parse-tree or signature checks over the grammar v1.1 part 2 productions.

## 6. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.40 | 1 January 2027 | Version header aligned to the 0.0.40 grammar v1.3 post-V1 language syntax surface; SYN-EXCLUDED-CONSTRUCT wording count aligned to 11 reserved excluded words; SYN-EXPECTED-TYPE extended with secret, refine, dependent; SYN-EXPECTED-EXPR extended with handler, perform, resume, declassify; SYN-UNKNOWN-EFFECT accepts declared user effect names while keeping the closed effect keyword set. No template id added or removed; the 41 templates are unchanged. | THEMIS-GRAMMAR-DIAG-001 |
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
| 0.0.37 | 31 December 2026 | Added the 13 grammar v1.1 part 1 syntax templates (SYN-MISSING-LIFETIME-PARAM, SYN-AMBIGUOUS-LIFETIME, SYN-LIFETIME-UNDECLARED, SYN-MISSING-ALLOCATOR, SYN-REGION-HANDLE-OUT-OF-SCOPE, SYN-MISSING-SCOPE-POLICY, SYN-MISSING-SCOPE-TIMEOUT, SYN-SCOPE-TIMEOUT-INVALID, SYN-MISSING-SCOPE-JOIN, SYN-TASK-OUTSIDE-SCOPE, SYN-CHILD-HANDLE-ESCAPE, SYN-LOW-LEVEL-MISPLACED, SYN-CANCEL-TOKEN-UNDECLARED), 19 to 32 templates; extended the SYN-EXPECTED-TYPE and SYN-EXPECTED-EXPR expected sets for the new type and expression forms; no existing template id changed. | THEMIS-GRAMMAR-DIAG-001 |
| 0.0.38 | 31 December 2026 | Added the 9 grammar v1.1 part 2 syntax templates (SYN-UNKNOWN-EFFECT, SYN-DUPLICATE-EFFECT, SYN-INVALID-CAPABILITY-CLASS, SYN-MISSING-AUDIT-MARKER, SYN-INVALID-CAPABILITY-RIGHT, SYN-DUPLICATE-RIGHT, SYN-INVALID-PANIC-CLASS, SYN-PROPAGATE-MISPLACED, SYN-UNWIND-MISPLACED), 32 to 41 templates; extended the SYN-EXPECTED-TYPE and SYN-EXPECTED-EXPR expected sets and the SYN-EXPECTED-KEYWORD note for the new type, expression and panic forms; aligned the envelope `schema_version` to 1.2; no existing template id changed. | THEMIS-GRAMMAR-DIAG-001 |
