# Themis Lang Documentation Style Standard

**Document ID:** THEMIS-DOC-STYLE-001  
**Version:** 0.0.1  
**Status:** Draft — 0.0.1  
**Date:** 29 December 2026  
**Authority:** Writing, formatting and review conventions for public Themis Lang documentation

## 0. Purpose and scope

This standard defines how public Themis Lang documentation is written, formatted and reviewed. It applies to every publicly tracked document in the repository: `README.md`, every file under `docs/`, and every file under `spec/`. All public documentation is written in English.

This standard defines style only. It does not define language semantics, assurance statuses, document authority or TCTL terminology. Those subjects are owned by the specifications listed in the [Documentation Index](../spec/documentation-index.md).

## 1. References

The standard uses these sources:

- [Google developer documentation style guide](https://developers.google.com/style): default reference for word choice, grammar, punctuation, tables, lists and link text.
- Themis Controlled Technical Language (TCTL): [Translation Specification](../spec/translation/themis-translation-spec.md) §8. Section 8.1 defines the writing rules, §8.2 defines the terminology registry, §8.3 defines validation and §8.4 defines the finding schema.
- Normative key words: [Language Design Specification](../spec/language/themis-language-design-spec.md) §0.1, RFC 2119 and RFC 8174 (BCP 14). Only the uppercase forms carry normative meaning.
- Assurance terminology: [Assurance Specification](../spec/assurance/themis-assurance-spec.md) §4 defines the assurance status model and §1 defines the normative terms used in assurance claims.
- Document authority and cross-document references: [Documentation Index](../spec/documentation-index.md) §0 and §5.

## 2. Precedence

When two sources give conflicting guidance, apply them in this order of precedence:

1. Normative key words and assurance status definitions keep their standard meaning. `MUST`, `MUST NOT`, `SHOULD`, `SHOULD NOT` and `MAY` follow [THEMIS-LANG-LDS-001 §0.1] and RFC 2119 with the clarification in RFC 8174. Assurance status terms keep the definitions in [THEMIS-ASSURANCE-SPEC-001 §4]. The Google guidance to avoid the word "should" applies to prose, not to uppercase normative key words.
2. TCTL terminology follows the terminology registry `spec/tctl/terminology-registry.json` and [THEMIS-TRANSLATION-SPEC-001 §8].
3. The [Google developer documentation style guide](https://developers.google.com/style) governs every other wording choice.

This order matches the reference hierarchy stated by the Google style guide: project-specific style first, then the Google guide, then third-party references.

## 3. Writing rules

Apply these rules to every public document:

- Use sentence-case headings. Capitalize the first word and proper nouns only.
- Write in the second person (`you`) or the imperative mood. Do not use first-person plural (`we`, `our`) in reference documentation.
- Use active voice and name the actor. Write "The verifier checks the claim", not "The claim is checked".
- Keep sentences short. Put the condition before the instruction.
- Put code, commands, file paths, identifiers and setting values in code spans (`like this`).
- Do not use "please", "simply", "easily" or "obviously".
- Do not use unsupported adjectives such as "safe", "secure", "fast" or "complete" without a stated scope. State the property and its scope instead.
- Define each abbreviation at first use in a document, then use the abbreviation consistently.
- Use the canonical term from the terminology registry for each concept. Do not introduce synonyms.
- Write link text that describes the destination. Do not use "click here", "read more" or the bare URL as link text.
- Use a numbered list for ordered steps, a bulleted list for unordered items and a table for repeated field sets. Keep table header rows in sentence case.
- Use numerals for quantities, write dates in the form `29 December 2026` and put a space between a number and its unit (`64 MB`).
- Use inclusive language. Avoid gendered job titles, culturally specific idioms and terms that describe ability as a requirement.
- In non-normative prose, express obligation with "must" or a direct instruction. Reserve uppercase `SHOULD` for normative statements.
- Do not use time-anchored wording ("now", "new", "currently", "will") in a normative clause. Record state in the metadata `Status` field or in the revision history.

## 4. Specification conventions

Every specification under `spec/` and every normative document under `docs/` follows these conventions:

- Include a metadata header directly after the title with five fields: **Document ID**, **Version**, **Status**, **Date** and **Authority**.
- Number the top-level sections from zero: `## 0. Purpose`, `## 1. References`, and so on. Number subsections `### 0.1` and `### 0.2`.
- Use one term for one concept in the whole document. Do not alternate between a term and its synonym.
- Write every cross-reference to another specification in the form `[<Document ID> §<n>]`, for example `[THEMIS-LANG-LDS-001 §0.1]`. Add the version when the target is not at the current release-set version.
- Write normative key words in uppercase. Only uppercase forms have the normative meaning defined in [THEMIS-LANG-LDS-001 §0.1].
- End every specification with a revision history table. The last section is `## <n>. Revision history` and has one row per revision with the version, the date and a short description of the change.
- Describe the system as specified. Do not pre-announce future features or planned behaviour in a normative clause.
