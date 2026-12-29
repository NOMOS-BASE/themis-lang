# Themis Lang Documentation Style Standard

**Document ID:** THEMIS-DOC-STYLE-001  
**Version:** 0.0.3  
**Status:** Draft — 0.0.3  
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

## 5. Terminology

- Use TCTL for all human-facing technical material, including specifications, diagnostics, reports and review messages. [THEMIS-TRANSLATION-SPEC-001 §8]
- Look up each technical term in the versioned terminology registry `spec/tctl/terminology-registry.json` before you use it. Write the registry path in a code span, because the registry is a separate artifact.
- Use the canonical term and the stable term ID from the registry. Do not use a synonym that the registry lists as a prohibited ambiguous term.
- Register a new term before you publish it. Add a registry entry with the canonical term, stable term ID, definition, allowed variants, prohibited ambiguous terms, related terms, example usage, version and deprecation state, as required by [THEMIS-TRANSLATION-SPEC-001 §8.2].
- Distinguish fact, estimate, assumption, test observation and proof in every statement. Do not collapse one of these categories into another.
- State the scope and boundary of every assurance claim. Do not convert an unknown into a negative claim.
- Keep an exception or failure path visible. Do not present a policy conclusion as a semantic fact.

## 6. Review checklist

Check each item before you request review of a documentation change:

- [ ] The metadata header has the five fields Document ID, Version, Status, Date and Authority.
- [ ] Top-level headings use sentence case, start at `## 0.` and increment by one.
- [ ] Every normative requirement uses an uppercase key word and names the actor.
- [ ] Sentences are short, use active voice, and use the second person or the imperative mood.
- [ ] Code, commands, file paths, identifiers and setting values are in code spans.
- [ ] The text contains no "please", "simply", "easily" or "obviously".
- [ ] The text contains no unsupported adjective ("safe", "secure", "fast", "complete") without a stated scope.
- [ ] Each abbreviation is defined at first use.
- [ ] Each technical term is the canonical term from `spec/tctl/terminology-registry.json`.
- [ ] Each cross-reference uses the form `[<Document ID> §<n>]` and points to an existing section.
- [ ] Each link has descriptive text and resolves to an existing file or an approved external source.
- [ ] A landing page, feature roadmap or technical roadmap under `docs/` carries a `**Release set:**` line that matches the release-set version of the six normative documents, and an `**Updated:**` line; both lines are updated in the same change that closes a decision, passes a stage gate or bumps the release set.
- [ ] Tables have a sentence-case header row, and lists follow §3.
- [ ] The text describes the specified state and contains no "now", "new", "currently" or "will" in a normative clause.
- [ ] The text uses inclusive language.
- [ ] A specification has a revision history entry that describes this revision.

## 7. Enforcement

- Run `python3 scripts/check-docs.py` from the repository root before you commit a documentation change. Exit code 0 means that the mechanical checks pass.
- The GitHub workflow `docs-check` runs the same checker on every pull request and reports one status check named `docs-check`.
- The checker implements six rules: `spec-metadata` (metadata fields of every file under `spec/`, including the `0.y.z` version), `spec-filename` (no version suffix in a specification file name), `banned-patterns` (internal and non-English text markers), `tracked-ignored` (no tracked file matched by the ignore rules), `relative-links` (every relative Markdown link resolves) and `documentation-index` (the Document inventory of the Documentation Index lists existing `spec/` paths).
- A reviewer verifies the rules that a script cannot decide: voice, actor, scope, accuracy, terminology fit and inclusive language.
- Checks that the script does not implement, such as heading order, code-span usage, terminology-registry coverage and cross-reference syntax, are reviewer checklist items in §6 and proposed extensions to the checker (decision D-28).
- A check that a script cannot decide is recorded as a warning or as an open question. It is not reported as an error, as required by [THEMIS-TRANSLATION-SPEC-001 §8.3].

## 8. Exceptions

- `LICENSE` keeps the upstream license text verbatim. Do not edit its wording or formatting.
- A quotation from an external source keeps its original wording and punctuation. Enclose it in quotation marks and cite the source.
- A code block, command output or diagnostic message keeps its literal content, including spelling and capitalization.
- A generated file follows the output of its generator. Do not hand-edit a generated file.
- A package lock file or a machine-readable schema keeps its required format instead of the prose conventions in this standard.

## 9. Open questions

- The path, owner and versioning convention of the terminology registry `spec/tctl/terminology-registry.json` are fixed by decision D-20 (record [DR-TRL-D20](decisions/DR-TRL-D20.md)) and stated in [THEMIS-TRANSLATION-SPEC-001 §8.2 and §15](../spec/translation/themis-translation-spec.md); this standard uses the path given above.
- Whether the `docs-check` status check becomes a required status check on the default branch, and which contributors it applies to, is OPEN.
- Whether this standard names the third-party references of the Google style guide (Merriam-Webster, The Chicago Manual of Style and the Microsoft Writing Style Guide) as fallback sources is OPEN.
- Whether generated files require an explicit generated-file header is OPEN.
- A numeric limit on sentence length is not set in this version. Whether to set one from the TCTL validator rules is OPEN.

## 10. Revision history

| Version | Date | Change |
| --- | --- | --- |
| 0.0.1 | 29 December 2026 | Initial draft of the documentation style standard: purpose, references, precedence, writing rules, specification conventions, terminology, review checklist, enforcement, exceptions and open questions. |
| 0.0.2 | 29 December 2026 | Add the §6 review checklist item for the `**Release set:**` and `**Updated:**` lines of the landing page and roadmap pages. |
| 0.0.3 | 29 December 2026 | §9: record the closure of D-20 for the terminology registry path, owner and versioning convention. |
