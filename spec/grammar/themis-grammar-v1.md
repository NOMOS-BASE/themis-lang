# Themis V1 Grammar Artifact

**Document ID:** THEMIS-GRAMMAR-001  
**Version:** 0.0.22  
**Release set:** 0.0.22  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §3.4  
**Date:** 30 December 2026  
**Language version:** Themis V1 supported subset, release set 0.0.22 (provisional Stage 0 syntax-only selection)  
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001 §3.2; §3.4](../language/themis-language-design-spec.md))  
**Decision record:** [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md)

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
  [THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md), at release set 0.0.22.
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
| `diagnostics.md` | Diagnostic envelope, span semantics and the 18 reference syntax diagnostic templates. |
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

## 4. Canonical form and diagnostics

The canonical serialization and formatting rule is published in `canonical-format.md`: one
construct has exactly one canonical form, the canonical text is ASCII-only with LF line
endings and ends with exactly one LF, and `parse` then `print` then `parse` is tree-identical
and text-idempotent. The diagnostic template list is published in `diagnostics.md` and
conforms to the versioned JSON diagnostics schema fixed by
[DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md). The grammar reference in
`grammar-reference.md` is a deterministic extract of at most 2,500 tokens.

## 5. Conformance suites

`conformance.md` and `conformance.json` define the positive, negative, ambiguity and
round-trip conformance suites and record the Stage 0 results for candidate C2:
positive parse 120/120, malformed rejection 96/96, seeded defect rejection 16/16 tasks,
ambiguity clean, round-trip 120/120, canonical match 120/120 and canonical hash match 96/96.
The suites under `tests/grammar/` required by
[THEMIS-LANG-LDS-001 §20 AC-01](../language/themis-language-design-spec.md) remain to be
implemented in Stage A and are not part of this publication.

## 6. Changes in this version

Version 0.0.22 publishes the initial V1 grammar artifact for candidate C2
`kw-record-delimited` and closes L-05 and O-01 (record
[DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md)).

## 7. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.22 | 30 December 2026 | Initial publication of the V1 grammar artifact (candidate C2 `kw-record-delimited`, 13-token punctuation allowlist, canonical format, diagnostic templates, conformance suites and grammar reference); closes L-05 and O-01. | THEMIS-GRAMMAR-001 |
