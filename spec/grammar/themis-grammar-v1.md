# Themis V1 Grammar Artifact

**Document ID:** THEMIS-GRAMMAR-001  
**Version:** 0.0.36  
**Release set:** 0.0.36  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §3.4  
**Date:** 30 December 2026  
**Language version:** Themis V1 supported subset, release set 0.0.36 (provisional Stage 0 syntax-only selection)  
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
  [THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md), at release set 0.0.36.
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
| `diagnostics.md` | Diagnostic envelope, span semantics and the 19 reference syntax diagnostic templates. |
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
