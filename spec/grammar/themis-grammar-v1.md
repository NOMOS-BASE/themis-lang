# Themis V1 Grammar Artifact

**Document ID:** THEMIS-GRAMMAR-001  
**Version:** 0.0.39  
**Release set:** 0.2.0  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §3.4  
**Date:** 1 January 2027  
**Language version:** Themis V1 supported subset, release set 0.2.0 (provisional Stage 0 syntax-only selection; grammar v1.2)  
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001 §3.2; §3.4](../language/themis-language-design-spec.md))  
**Decision record:** [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); identifier naming policy [DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md); string literal escape form [DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md)

## 0. Authority and scope

This document is the versioned V1 grammar companion artifact required by
[THEMIS-LANG-LDS-001 §3.4](../language/themis-language-design-spec.md) and published under
`spec/grammar/` by decision record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md), which
closes decision O-01 (complete source grammar) and L-05 (exact punctuation allowlist).

The owning specification remains the single normative definition of the language semantics,
the canonical grammar requirements and the ASCII-only source policy. This artifact publishes
the concrete V1 grammar selected by the Stage 0 grammar experiment: candidate C2
`kw-record-delimited` of Family 1 (keyword-and-record oriented syntax with mandatory block
delimiters), as measured in the experiment record
[DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md) and the frozen results bundle under
`experiments/grammar-v1/runs/main/`. If this artifact and the owning specification differ,
the owning specification wins.

The grammar is a LALR-parseable, ASCII-only EBNF grammar with a closed keyword set, a closed
operator set of reserved words and a closed 13-token punctuation allowlist. There is no
macro, abbreviation, sugar, user-defined operator or implicit conversion. Errors are rejected
with a structured diagnostic from `diagnostics.md`; the parser never infers intent from
incomplete syntax or probabilistic context.

## 1. Language-version compatibility statement

- **Language version covered:** the Themis V1 supported subset fixed by
  [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md), as specified by
  [THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md), at release set 0.1.0.
- **Selection status:** provisional Stage 0 selection. The Stage 0 experiment measured
  syntax-surface metrics only; final grammar selection carries to the semantic verification
  obligation under decision O-15 (Stage D). A change to the selected grammar opens a new
  decision record and follows [THEMIS-VERSION-001 §5](../compatibility/versioning-policy.md).
- **Excluded constructs:** the 18 reserved excluded-V1 words of the grammar (`macro`,
  `handler`, `detached`, `implicit`, `operator`, `overload`, `special`, `negative`, `refine`,
  `dependent`, `where`, `typelevel`, `label`, `secret`, `taint`, `spawn`, `convert`, `abbrev`)
  have no production and are excluded from `IDENT`; the lexer rejects them with diagnostic
  template `SYN-EXCLUDED-CONSTRUCT`.
- **Version compatibility rule:** this artifact MUST be read with the governing specification
  release set named in its header and with a compatible parser. A source text accepted by this
  grammar version is not promised to be accepted by a later grammar version without a
  compatibility record in [CHANGELOG.md](../../CHANGELOG.md).

## 2. Published files

| File | Content |
|---|---|
| `themis-grammar-v1.ebnf` | Complete V1 EBNF grammar for candidate C2 `kw-record-delimited`. |
| `lexer-allowlist.json` | Keyword list, reserved excluded words, the 13-token punctuation allowlist and token classes. |
| `canonical-format.md` | Canonical serialization and formatting rules and the canonical form per construct. |
| `diagnostics.md` | Diagnostic envelope, span semantics and the 41 reference syntax diagnostic templates. |
| `grammar-reference.md` | Deterministic grammar reference extract, at most 2,500 tokens. |
| `conformance.md` | Conformance suite IDs, results and fixture provenance for positive, negative, ambiguity and round-trip suites. |
| `conformance.json` | Machine-readable conformance summary for candidate C2. |

## 3. Punctuation allowlist (closes L-05)

The V1 punctuation allowlist is one global ASCII list of 13 tokens:

```text
( ) { } , : = -> . [ ] < >
```

Rules:

- `<` and `>` are accepted only in type position, for generic type application such as
  `Map<Text, Int>`; a `<` or `>` in expression position is rejected with
  `SYN-DISALLOWED-TOKEN`.
- `[` and `]` are accepted for generic parameter lists and declarations (`[T: Bound]`).
- Operators are reserved words (`not`, `and`, `or`, `add`, `sub`, `mul`, `div`, `rem`, `eq`,
  `ne`, `lt`, `le`, `gt`, `ge`); no symbolic arithmetic or comparison punctuation exists.
- No semicolons and no block brackets exist. Every block header ends with `do` and every
  block closes with `end` on its own line.
- Any other ASCII punctuation character, and every non-ASCII byte, is rejected. The source is
  ASCII-only in V1 ([THEMIS-LANG-LDS-001 §3.2](../language/themis-language-design-spec.md)).
- Grammar v1.1 part 1 adds no punctuation token: the allowlist stays at 13. The new constructs
  are keyword-form: lifetime/region parameters use a separate bracketed list with the `region`
  keyword inside the brackets (`[region r]`, disjoint from the generic parameter list
  `[T: Bound]`); region/arena/scope/task/low-level blocks use the `do`/`end` delimiters; the
  atomic operations reuse the existing `=`, `(` and `)` tokens; and the `alloc` form is
  keyword and space separated.
- Grammar v1.1 part 2 adds no punctuation token either: the allowlist stays at 13. The
  effect set, `capability NAME CLASS?`, `grant NAME at boundary BOUNDARY audit?`,
  `attenuate NAME { rights }`, `expr propagate`, `convert_to TYPE (expr)`,
  `panic CLASS expr` and the module `termination abort|unwind?` clause are all
  keyword-form; the attenuation rights set reuses the existing `{ }` and `,` tokens and
  `convert_to` reuses `(` and `)`. No question-mark propagation token exists.

## 4. Identifier naming policy and string literal escape form

**Identifier naming policy (DR-LDS-O02).** Canonical V1 source writes every identifier in
`lower_snake_case`, whatever the identifier kind (module, function, field, parameter, local,
variant, capability, record, enum, trait, generic parameter, const): lowercase ASCII letters
and digits with single underscores between words, starting with a lowercase letter, regex
`[a-z][a-z0-9]*(_[a-z0-9]+)*`. The lexical `IDENT` terminal keeps the case-sensitive regex
`[A-Za-z][A-Za-z0-9_]*` with the keyword and reserved excluded word exclusions, so the
policy does not narrow the lexical terminal and existing source still parses; conforming
source uses only the canonical spelling. A spelled name that would equal a keyword or a
reserved excluded word is suffixed until it is a legal `IDENT` in the canonical form.

**String literal escape form (DR-LDS-O03).** A `STRING` literal is double quoted and contains
no newline. A character is written literally only when it is printable ASCII `0x20` to
`0x7E`, is not the double quote, and is not the letter `u` immediately followed by `{`. Every
other character (non-ASCII, NUL and control characters, DEL and C1, the double quote) is
written `u{HEX}` with uppercase hex digits, 1 to 6 digits, no leading zeros, and a Unicode
scalar value in `0` to `10FFFF` excluding surrogates. The literal trigger `u{` is written
`u{75}{`, and a literal double quote is written `u{22}`. The lexical `STRING` terminal is
`/"(?:u\{(?:0|[1-9A-F][0-9A-F]{0,5})\}|(?!u\{)[ !#-~])*"/`. A `u{...}` sequence that is not a
valid escape, and a raw `u{` sequence, are rejected; there is no backslash escape (backslash
is an ordinary printable ASCII content byte). There is no silent repair or replacement.

## 4.1 Grammar v1.1 part 1 construct summary

The Stage B grammar extension (v1.1 part 1) adds the productions below; the
EBNF in `themis-grammar-v1.ebnf` is normative and the canonical spelling of each
form is fixed in `canonical-format.md` §3.

- **Lifetime and region parameters (DR-LDS-O05, DR-LDS-O06).** Every function,
  record, enum, trait and impl declaration accepts an optional lifetime parameter
  list `[region r, region s]` after `generic_params`. The list is disjoint from
  the generic parameter list because each entry starts with the `region` keyword.
  A reference type is `borrow r T`, `borrow r mut T`, or `borrow static T`; `r` is
  a declared lifetime/region parameter of the enclosing declaration and `static`
  is the module-region lifetime that needs no parameter. Named parameters are the
  baseline. Mechanical elision is admitted only in the three total cases of
  DR-LDS-O05 (one input reference lifetime and at most one output reference; the
  receiver-only input lifetime; the `static`/module region); any other missing
  output lifetime is rejected (`SYN-MISSING-LIFETIME-PARAM`), an output lifetime
  with two candidate input lifetimes is rejected (`SYN-AMBIGUOUS-LIFETIME`), and
  an undeclared lifetime name is rejected (`SYN-LIFETIME-UNDECLARED`). Elision is
  expanded to the named form before checking; TIR records the named form.
- **Region and arena blocks (DR-LDS-O06).** `region r alloc a do ... end` and
  `arena r alloc a do ... end` introduce a region/arena handle `r` local to the
  block; a signature that borrows from or allocates into a region declares a
  region parameter `region r: Region`. An allocating operation is
  `alloc a T`, with the allocator value `a` as a mandatory explicit argument
  before the allocated type (`SYN-MISSING-ALLOCATOR` when omitted). A handle used
  outside its block or without a declaration is rejected
  (`SYN-REGION-HANDLE-OUT-OF-SCOPE`); region escape is a semantic obligation
  recorded for TIR and the verifier.
- **Structured scope (DR-LDS-O10).** One task-creation form:
  `scope NAME fail_fast|collect_all timeout N milliseconds|seconds cancel TOKEN do`
  ... `join` ... `end`. The failure policy is the closed keyword set
  `{fail_fast, collect_all}`, the timeout is a positive decimal integer and the
  closed time unit `{milliseconds, seconds}`, and `cancel TOKEN` names the scope's
  cancellation token. The body holds statements and child task blocks
  `task NAME do ... end`; the `join` marker on its own line before `end` is the
  declared join point at scope exit. A missing policy, timeout or join marker is
  rejected (`SYN-MISSING-SCOPE-POLICY`, `SYN-MISSING-SCOPE-TIMEOUT`,
  `SYN-MISSING-SCOPE-JOIN`); an invalid unit or non-positive duration is rejected
  (`SYN-SCOPE-TIMEOUT-INVALID`); a task outside a scope is rejected
  (`SYN-TASK-OUTSIDE-SCOPE`); a child handle named outside its scope is rejected
  (`SYN-CHILD-HANDLE-ESCAPE`); a checkpoint naming a token that is neither the
  enclosing scope's token nor a `cancel` parameter is rejected
  (`SYN-CANCEL-TOKEN-UNDECLARED`). Cancellation is declared through the `cancel`
  effect value in `effects_list` and a `cancel` parameter modifier; there is no
  implicit cancellation and no detached task (`spawn` stays a reserved excluded
  word).
- **Two-tier atomic operations (DR-LDS-D04).** The operation forms are
  `atomic seq load place`, `atomic relaxed store place = atom` and
  `atomic seq cas place atom atom`. The tier is exactly `seq` or `relaxed`; any
  other ordering word is rejected (`SYN-ATOMIC-TIER-INVALID`). A conflicting pair
  of non-atomic evaluations with at least one write is a data race and is
  rejected with a semantic diagnostic (owned by the compiler and verifier; the
  grammar fixes only the two-tier surface).
- **Low-level marker (THEMIS-LANG-LDS-001 §6.3).** A module-level block
  `low_level do ... end` declares items that cross the checked-code boundary.
  `low_level` anywhere else is rejected (`SYN-LOW-LEVEL-MISPLACED`).

## 4.2 Grammar v1.1 part 2 construct summary

The Stage B grammar extension (v1.1 part 2) adds the productions below; the EBNF
in `themis-grammar-v1.ebnf` is normative and the canonical spelling of each form
is fixed in `canonical-format.md` §3. The stage adds 27 keywords (84 to 111),
adds no punctuation token (the allowlist stays at 13) and keeps the 18 reserved
excluded words unchanged.

- **Explicit effect sets (DR-LDS-O14, DR-LDS-O13).** `effects none` is the empty
  set; otherwise the set is `effects E, ...` over the closed effect keyword set
  of 11 members: `memory_mutate`, `filesystem`, `network`, `process_control`,
  `clock`, `random`, `logging`, `device`, `environment`, `task_control` and
  `cancel`. There is no user-defined effect name, no effect handler, no
  row-polymorphic or Boolean effect inference. Effect signature: each effect
  names the operation category of [THEMIS-LANG-LDS-001 §8.1](../language/themis-language-design-spec.md)
  and the authority class that authorizes it: `memory_mutate` (ownership-checked,
  no capability required), `filesystem` (class `filesystem`), `network` (class
  `network`), `process_control` (class `process_control`), `clock`, `random`,
  `logging` (no capability class in V1), `device` (class `device`), `environment`
  (no capability class in V1), `task_control` (structured scope only) and
  `cancel` (the scope cancellation token of DR-LDS-O10). A repeated effect name
  is rejected (`SYN-DUPLICATE-EFFECT`); a token in effect position outside the
  closed set is rejected (`SYN-UNKNOWN-EFFECT`); a missing `effects` clause
  keeps `SYN-MISSING-EFFECTS`. A call or operation whose required effect is
  outside the caller's declared effect set is rejected with the semantic code
  `EFX-OUTSIDE-SET`; that is not a syntax diagnostic.
- **Linear capabilities and authority (DR-LDS-O13).** A capability declaration
  is `capability NAME CLASS?`, where `CLASS` is the closed keyword set
  `filesystem`, `network`, `process_control`, `ffi`, `device`; an omitted class
  is the default attenuable generic class. The class `process_control`, `ffi`
  and `device` are the three non-attenuable root-grant classes. The capability
  type is `capability NAME`; a capability value is linear by construction and
  has no `linear` wrapper. A grant is always a root grant at a declared
  boundary: `grant NAME at boundary BOUNDARY audit?`, where `BOUNDARY` is the
  boundary name of a module boundary, an entry point, an FFI boundary or a
  declared panic-safety boundary. The `audit` marker is mandatory for the three
  non-attenuable classes (`SYN-MISSING-AUDIT-MARKER` when absent). Attenuation
  is `attenuate NAME { rights }`, where `rights` is a non-empty closed keyword
  list from `read`, `write`, `call`, `attenuate`: it mints a new capability
  whose rights must be a subset of the parent's rights and whose derivation
  record names its parent. A repeated right is rejected (`SYN-DUPLICATE-RIGHT`)
  and a token in rights position outside the closed set is rejected
  (`SYN-INVALID-CAPABILITY-RIGHT`); a rights superset or a right the parent does
  not hold is the semantic code `CAP-RIGHTS-WIDEN`, a derivation record that
  does not trace to an origin grant is `CAP-UNTRACEABLE-PARENT`, a derived
  capability of a non-attenuable root grant is `CAP-DERIVED-NON-ATTENUABLE`, a
  required capability not present on the call path is `CAP-ABSENT`, and a
  capability that escapes the scope that granted it is `CAP-SCOPE-ESCAPE`.
  **Revocation is lexical in V1:** leaving the region or scope that granted the
  capability revokes it with its derived capabilities; there is no `revoke`
  operator and no runtime revocation on the derivation tree (both are post-V1
  under DR-LDS-O13). The identifier `revoke` is an ordinary identifier with no
  language meaning.
- **Result, Option and propagation (DR-LDS-O07).** `Result <T, E>` and
  `Option <T>` are builtin nominal types of the prelude and are written with
  the existing generic type application. The predeclared constructors are `ok`
  and `err` for `Result` and `some` and the `none` keyword atom for `Option`;
  they use the existing variant-pattern form `ok(x)`, `err(e)`, `some(v)` and
  the `none` pattern. Propagation is the postfix keyword
  `expr propagate`; there is no question-mark punctuation token. It is
  accepted only on a `Result<T, E>` or `Option<T>` operand inside a function
  whose declared return type matches the operand: a wrong operand type is
  rejected with `ERR-PROPAGATE-OPERAND` and a return-type mismatch with
  `ERR-PROPAGATE-RETURN-MISMATCH`. `propagate` used without an operand is
  rejected with `SYN-PROPAGATE-MISPLACED`. The desugaring is the fixed `match`
  with exactly one explicit conversion node on the failure path
  (DR-LDS-O07); the operator form and the equivalent explicit `match` lower to
  the same canonical TIR apart from source span.
- **Explicit error conversion (DR-LDS-O08).** The conversion expression is
  `convert_to TARGET (expr)`: the target is the error type and the parenthesised
  operand is the source error value. The word `convert` stays a reserved
  excluded word; the conversion keyword is `convert_to`. Exactly one declared
  conversion relation must exist for the exact source and target error type
  pair; there is no blanket conversion and no implicit transitive chain.
  Missing, ambiguous, blanket and chained conversion are rejected with
  `ERR-CONVERSION-MISSING`, `ERR-CONVERSION-AMBIGUOUS`, `ERR-CONVERSION-BLANKET`
  and `ERR-CONVERSION-CHAIN`; applying a conversion outside the failure path is
  `ERR-CONVERSION-NOT-FAILURE-PATH`.
- **Panic classification and boundary termination (DR-LDS-O09).** The panic
  expression is `panic CLASS expr` where `CLASS` is the closed three-member
  enumeration `invariant_violation`, `resource_exhaustion`, `explicit_abort`.
  There is no fourth panic class, no separate `abort` operator and no panic on
  the `Result`/`Option` channel; a token in class position outside the closed
  set is rejected (`SYN-INVALID-PANIC-CLASS`). Abort is the default termination
  behavior. The module header accepts the optional clause
  `termination abort|unwind` before `do`: `termination unwind` is the explicit
  opt-in boundary contract and `termination abort` (equivalently an absent
  clause) is the default. `unwind` anywhere other than the module termination
  clause is rejected (`SYN-UNWIND-MISPLACED`); mixing abort and unwind across a
  boundary is the semantic code `ERR-PANIC-BOUNDARY-MIX`, and an unwind that is
  not a declared boundary opt-in is `ERR-PANIC-IMPLICIT-UNWIND`. A panic site
  reachable while a linear value or a capability is live is rejected at compile
  time with `ERR-PANIC-LIVE-LINEAR` or `ERR-PANIC-LIVE-CAPABILITY`. A runtime
  check without a failure result or termination behavior is
  `ERR-RUNTIME-CHECK-UNATTRIBUTED`.

## 5. Canonical form and diagnostics

The canonical serialization and formatting rule is published in `canonical-format.md`: one
construct has exactly one canonical form, the canonical text is ASCII-only with LF line
endings and ends with exactly one LF, and `parse` then `print` then `parse` is tree-identical
and text-idempotent. The diagnostic template list is published in `diagnostics.md` and
conforms to the versioned JSON diagnostics schema fixed by
[DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md). The grammar reference in
`grammar-reference.md` is a deterministic extract of at most 2,500 tokens.

## 6. Conformance suites

`conformance.md` and `conformance.json` define the positive, negative, ambiguity and
round-trip conformance suites and record the Stage 0 results for candidate C2:
positive parse 120/120, malformed rejection 96/96, seeded defect rejection 16/16 tasks,
ambiguity clean, round-trip 120/120, canonical match 120/120 and canonical hash match 96/96.
The suites under `tests/grammar/` required by
[THEMIS-LANG-LDS-001 §20 AC-01](../language/themis-language-design-spec.md) remain to be
implemented in Stage A and are not part of this publication.

## 7. Changes in this version

Version 0.0.39 publishes grammar v1.2: it adds the keyword `requires` (keyword count 111 to 112) and the optional `grant_requires` annotation on a `grant` capability parameter of a function or trait signature, `grant NAME: capability CAP requires RIGHT (, RIGHT)*`, where each RIGHT is a unique member of the closed rights set `read`, `write`, `call`, `attenuate` and the canonical form prints the rights in that fixed order. The annotation declares the rights the boundary grants to that function; a call to the function is statically rejected with `CAP-RIGHT-ABSENT` when the caller's live capability value does not hold every required right (THEMIS-LANG-LDS-001 §8.2). The annotation is rejected with `SYN-UNEXPECTED-TOKEN` on a parameter that is not a grant capability parameter; invalid rights keep `SYN-INVALID-CAPABILITY-RIGHT` and duplicates keep `SYN-DUPLICATE-RIGHT`. The 13 punctuation tokens and the 18 reserved excluded words are unchanged; the 41 diagnostic templates are unchanged; the grammar/v1.1 part 2 content below is retained. Version 0.0.38 published grammar v1.1 part 2: it adds productions for explicit effect sets over the closed effect keyword set (DR-LDS-O14, DR-LDS-O13), the capability type, capability classes, the root-grant audit marker and capability attenuation (DR-LDS-O13), the `Result` and `Option` builtin types, the postfix `propagate` keyword, the `convert_to` conversion expression and the three panic classes (DR-LDS-O07, DR-LDS-O08, DR-LDS-O09), and the module-level `termination abort|unwind?` boundary clause (DR-LDS-O09). The 27 new keywords are `memory_mutate`, `filesystem`, `network`, `process_control`, `clock`, `random`, `logging`, `device`, `environment`, `task_control`, `attenuate`, `audit`, `read`, `write`, `call`, `ffi`, `propagate`, `convert_to`, `panic`, `invariant_violation`, `resource_exhaustion`, `explicit_abort`, `termination`, `abort`, `unwind`, `Result` and `Option` (keyword count 84 to 111); the punctuation allowlist stays at 13 tokens and the 18 reserved excluded words are unchanged. The diagnostic templates in `diagnostics.md` grow from 32 to 41 with 9 new SYN templates, and `spec/diagnostics/registry.json` moves to registry version 0.0.4 with 120 codes and schema version 1.2. Canonical rules for every new production are added in `canonical-format.md` §3 and the conformance fixture plan for the new features is added in `conformance.md` §6 and `conformance.json`.

Version 0.0.37 publishes grammar v1.1 part 1: it adds productions for named lifetime/region parameters and lifetime references (DR-LDS-O05), lexical region and arena blocks with the explicit allocator argument form (DR-LDS-O06), the structured scope with failure policy, timeout, cancel token, child task and join marker (DR-LDS-O10), the two-tier atomic operations with the `atomic` keyword prefix (DR-LDS-D04) and the module-level `low_level` marker (THEMIS-LANG-LDS-001 §6.3). The 13 new keywords are `low_level`, `arena`, `task`, `join`, `cancel`, `checkpoint`, `timeout`, `milliseconds`, `seconds`, `fail_fast`, `collect_all`, `static` and `Region` (keyword count 71 to 84); the punctuation allowlist stays at 13 tokens and the 18 reserved excluded words are unchanged. The diagnostic templates in `diagnostics.md` grow from 19 to 32 with 13 new SYN templates, and `spec/diagnostics/registry.json` moves to registry version 0.0.3 with 73 codes (schema version 1.1 unchanged). Canonical rules for every new production are added in `canonical-format.md` §3 and the conformance fixture plan for the new features is added in `conformance.md` §5 and `conformance.json`.

Version 0.0.36 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.36 release set and the owning specifications replace the remaining OPEN wording for decided items. No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.35 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.35 release set and the diagnostics schema companion artifact is published at schema 1.1 and registry version 0.0.2 under `spec/diagnostics/`. No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.34 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.34 release set and the Architecture Specification §8.2 links the published normative companion artifact THEMIS-BYTECODE-001 under `spec/bytecode/`, recorded as a companion artifact row in the Documentation Index §1.1. No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.33 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.33 release set and the Architecture Specification closes D-30 (record DR-ARCH-D30) with the generation-scoped arena lifetime rule and the reachability registry as the only release gate. No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.32 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.32 release set and the Architecture Specification closes D-29 (record DR-ARCH-D29) with the two-tier execution model at the change-frequency boundary. No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.31 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.31 release set and the Architecture Specification closes OD-03, OD-05, OD-09, OD-10 and OD-11 to match records DR-LDS-D04, DR-LDS-O14, DR-ARCH-D11, DR-LDS-O13 and DR-LDS-D12 (THEMIS-ARCH-LANG-001). No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.30 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.30 release set and the TIR schema companion artifact is republished under `spec/tir/` at schema version 0.0.5 and canonical form version 0.0.5 (THEMIS-TIR-SCHEMA-001, records DR-ARCH-D01 and DR-ARCH-D10). No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.29 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.29 release set and the TIR schema companion artifact is republished under `spec/tir/` at schema version 0.0.4 and canonical form version 0.0.4 (THEMIS-TIR-SCHEMA-001, records DR-ARCH-D01 and DR-ARCH-D10). No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.28 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.28 release set and the TIR schema companion artifact is republished under `spec/tir/` at schema version 0.0.3 and canonical form version 0.0.3 (THEMIS-TIR-SCHEMA-001, records DR-ARCH-D01 and DR-ARCH-D10). No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.27 publishes no grammar change: the version header and release-set lines are aligned to the 0.0.27 release set and the TIR schema companion artifact is published under `spec/tir/` at schema version 0.0.2 and canonical form version 0.0.2 (THEMIS-TIR-SCHEMA-001, records DR-ARCH-D01 and DR-ARCH-D10). No grammar production, terminal, keyword, punctuation token, canonical rule or conformance suite changed.

Version 0.0.26 publishes no grammar change: the version header is aligned to the 0.0.26
release set and the diagnostics schema and code registry companion artifact is published under
`spec/diagnostics/` (THEMIS-DIAG-REG-001, version 0.0.1), which carries the 19 syntax
templates of `diagnostics.md` as registry rows. No grammar production, terminal, keyword,
punctuation token, canonical rule or conformance suite changed.

Version 0.0.25 corrects the whitespace and layout prose of `canonical-format.md` section 2
to match the canonical printer and the golden corpus: a generic parameter list follows the
declared name with one space before `[` (`fn NAME [T]`, `record NAME [T]`, `trait NAME [T]`,
`impl [T] NAME for T`), a generic argument attaches to the type name with one space before
`<` (`Map <Text, Int>`-style, measured `duo <t>`, `holder <t>`, `couple <t>`), and no blank
line separates top-level items. The section 3 generics bullet is aligned to the same rule.
No canonical rule changed, no grammar production, terminal, keyword or punctuation token
changed, and no golden corpus text or hash changed.

Version 0.0.24 adds the `SYN-NESTING-DEPTH` diagnostic template to the additive diagnostics
registry (`diagnostics.md`, 19 templates) for the parser nesting depth guard of 128 and
lists it in `grammar-reference.md`; no grammar production, terminal, keyword or punctuation
token changed.

Version 0.0.23 refines the `IDENT` and `STRING` terminals of the published V1 grammar
artifact: the canonical identifier naming policy is fixed by
[DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md), and the text literal escape form is fixed by
[DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md). The selected grammar family C2
`kw-record-delimited`, the 13-token punctuation allowlist and the grammar ranking and
selection are unchanged.

Version 0.0.22 publishes the initial V1 grammar artifact for candidate C2
`kw-record-delimited` and closes L-05 and O-01 (record
[DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md)).

## 8. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.22 | 30 December 2026 | Initial publication of the V1 grammar artifact (candidate C2 `kw-record-delimited`, 13-token punctuation allowlist, canonical format, diagnostic templates, conformance suites and grammar reference); closes L-05 and O-01. | THEMIS-GRAMMAR-001 |
| 0.0.23 | 30 December 2026 | Refined the `IDENT` and `STRING` terminals: canonical identifier naming policy lower_snake_case (DR-LDS-O02) and the `u{HEX}` string literal escape form (DR-LDS-O03); SYN-INVALID-ESCAPE reconciled; grammar family C2, punctuation allowlist, ranking and selection unchanged. | THEMIS-GRAMMAR-001 |
| 0.0.24 | 30 December 2026 | Added the `SYN-NESTING-DEPTH` diagnostic template (19 templates) for the parser nesting depth guard of 128 and listed it in the grammar reference; no grammar production, terminal, keyword, punctuation token or selection changed. | THEMIS-GRAMMAR-001 |
| 0.0.25 | 30 December 2026 | Errata in `canonical-format.md` section 2: one space before `[` for generic parameters and before `<` for generic arguments, and no blank line between top-level items, matching the canonical printer and the golden corpus; section 3 generics bullet aligned; no canonical rule, grammar production, terminal, punctuation token, corpus text or hash changed. | THEMIS-GRAMMAR-001 |
| 0.0.26 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.26 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (diagnostics schema and code registry companion artifact published under `spec/diagnostics/`, THEMIS-DIAG-REG-001 version 0.0.1, record DR-LDS-D12). | THEMIS-GRAMMAR-001 |
| 0.0.27 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.27 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (TIR schema companion artifact published at schema version 0.0.2 and canonical form version 0.0.2 under `spec/tir/`, THEMIS-TIR-SCHEMA-001). | THEMIS-GRAMMAR-001 |
| 0.0.28 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.28 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (TIR schema companion artifact republished at schema version 0.0.3 and canonical form version 0.0.3 under `spec/tir/`, THEMIS-TIR-SCHEMA-001). | THEMIS-GRAMMAR-001 |
| 0.0.29 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.29 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (TIR schema companion artifact republished at schema version 0.0.4 and canonical form version 0.0.4 under `spec/tir/`, THEMIS-TIR-SCHEMA-001). | THEMIS-GRAMMAR-001 |
| 0.0.30 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.30 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (TIR schema companion artifact republished at schema version 0.0.5 and canonical form version 0.0.5 under `spec/tir/`, THEMIS-TIR-SCHEMA-001). | THEMIS-GRAMMAR-001 |
| 0.0.31 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.31 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (the Architecture Specification closes OD-03, OD-05, OD-09, OD-10 and OD-11). | THEMIS-GRAMMAR-001 |
| 0.0.32 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.32 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (the Architecture Specification closes D-29, record DR-ARCH-D29). | THEMIS-GRAMMAR-001 |
| 0.0.33 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.33 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (the Architecture Specification closes D-30, record DR-ARCH-D30). | THEMIS-GRAMMAR-001 |
| 0.0.34 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.34 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (the Architecture Specification §8.2 links the published bytecode companion artifact THEMIS-BYTECODE-001 under `spec/bytecode/`). | THEMIS-GRAMMAR-001 |
| 0.0.35 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.35 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (diagnostics schema 1.1 and diagnostics code registry version 0.0.2 are published under `spec/diagnostics/`). | THEMIS-GRAMMAR-001 |
| 0.0.36 | 30 December 2026 | Version header and release-set lines aligned to the 0.0.36 release set; no grammar production, terminal, keyword, punctuation token or canonical rule changed (the owning specifications replace the remaining OPEN wording for decided items; no decision value or status changed). | THEMIS-GRAMMAR-001 |
| 0.0.37 | 31 December 2026 | Grammar v1.1 part 1: named lifetime/region parameters and lifetime references (DR-LDS-O05), region and arena blocks with explicit allocator argument (DR-LDS-O06), structured scope with failure policy, timeout, cancel token, child task and join marker (DR-LDS-O10), two-tier atomic operations with the `atomic` prefix (DR-LDS-D04) and the module-level `low_level` marker; 13 keywords added (84 total), 13 punctuation tokens unchanged, 18 excluded words unchanged, diagnostic templates 19 to 32, registry 0.0.3 with 73 codes. | THEMIS-GRAMMAR-001 |
| 0.0.39 | 1 January 2027 | Grammar v1.2 (WP-27 static capability rights): adds the keyword `requires` (111 to 112 keywords) and the optional `grant_requires` annotation `requires RIGHT (, RIGHT)*` on a grant capability parameter; `SYN-UNEXPECTED-TOKEN` outside a grant capability parameter, `SYN-INVALID-CAPABILITY-RIGHT` for an invalid right and `SYN-DUPLICATE-RIGHT` for a duplicate right; 13 punctuation tokens, 18 excluded words, 41 diagnostic templates and the canonical rules unchanged. | THEMIS-GRAMMAR-001 |
| 0.0.38 | 31 December 2026 | Grammar v1.1 part 2: explicit effect sets over the closed effect keyword set (DR-LDS-O14, DR-LDS-O13), capability type, capability classes, grant audit marker and attenuation (DR-LDS-O13), `Result`/`Option` builtin types, postfix `propagate`, `convert_to` and the three panic classes (DR-LDS-O07, DR-LDS-O08, DR-LDS-O09), module `termination abort` or `termination unwind` boundary clause; 27 keywords added (111 total), 13 punctuation tokens unchanged, 18 excluded words unchanged, diagnostic templates 32 to 41, registry 0.0.4 with 120 codes and schema 1.2. | THEMIS-GRAMMAR-001 |

Clarifying note (revision history, release set 0.0.40, no grammar production, terminal, keyword, punctuation token or canonical rule changed): the effect keyword set of grammar v1.1 is closed. The legacy effect names `io`, `state` and `heap` are not members of the closed set and are rejected by the parser with `SYN-UNKNOWN-EFFECT` from grammar v1.1 onward; no shim exists, and TIR accepts only the same eleven-name closed set ([THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) section 1.4). The parser change that retires the last legacy shim is implementation work tracked outside this artifact (F13).
