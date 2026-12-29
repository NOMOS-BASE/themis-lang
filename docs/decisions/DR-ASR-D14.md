# DR-ASR-D14 — Versioned applicability-rule registry with stable `NA-<domain>-<nnn>` IDs, claim-bound `registry_version`, fail-closed to `unknown`

```text
Record ID: DR-ASR-D14
Decision ID: D-14
Owning specification: THEMIS-ASSURANCE-SPEC-001 §4.1, §4.2, §7, §17.1, §20 item 5, §20 item 9, §21 O-11
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the registry validator rejects a valid rule or accepts a malformed one, if a verification domain needs an applicability condition that the rule fields cannot express, if a rule ID has to be renumbered or reused, if a `not_applicable` claim with an unresolvable rule is not treated as `unknown` by the claim validator or the policy engine, or if the registry versioning conflicts with the house rule of THEMIS-VERSION-001 §5.1.
```

## Decision

Status change: OPEN -> DECIDED.

- **One versioned applicability-rule registry.** The normative registry is the table of [THEMIS-ASSURANCE-SPEC-001 §4.2](../../spec/assurance/themis-assurance-spec.md). Its version is the `registry_version` value declared beside the table and is independent of the document version; the initial V1 value is `0.1.0`. A `not_applicable` claim is valid only by citing a rule of that registry at a stated registry version.
- **Stable rule IDs.** Every rule has a stable ID of the form `NA-<domain>-<nnn>`: the fixed prefix `NA-`, `<domain>` the lowercase code of the verification domain of §6 (`struct`, `type`, `mem`, `life`, `res`, `eff`, `cap`, `conc`, `errpath`, `abi`, `trans`, `target`, `dep`, `runtime`), and `<nnn>` a three-digit sequence within that domain. A rule ID is never reused, renumbered or reassigned to another rule, including after retirement.
- **Record fields.** Every registry entry MUST carry: `rule_id`; `owner` (the owning specification and section, `THEMIS-ASSURANCE-SPEC-001 §4.2`, with the `maintainer` role for change approval); `scope` (verification domain and obligation class, or the subject shape the rule applies to); `definition` (the normative condition under which the property does not apply, checkable by the verifier from canonical TIR); `rule_version` (integer, starts at `1`, incremented on a change of meaning); and `deprecation_state` (one of `active`, `deprecated`, `retired`, with `deprecated_since` and `superseded_by` where a successor exists). A retired entry stays in the registry and remains resolvable; it is never deleted.
- **Claim binding.** A `not_applicable` claim MUST carry `rule_id` and `registry_version` in both the claim record (§7) and its `status_basis` (§4.1). `registry_version` MUST be a published registry version in which the cited rule is `active`. Free-text rationale is not a substitute for the reference and may only accompany it.
- **Fail closed to `unknown`.** A `not_applicable` claim whose `rule_id` is missing, malformed, does not resolve at the cited `registry_version`, whose `registry_version` is missing or unknown, or whose cited rule is `deprecated` or `retired` at that version MUST fail closed to `status = unknown` with a `reason_code` naming the unresolved rule and MUST NOT be reported or evaluated as `not_applicable`. A missing or unresolvable reference therefore makes the package fail closed and blocks promotion under §17.
- **Validated like a public error-code index.** The registry is machine-checkable and the registry validator rejects: a duplicate `rule_id`; a malformed ID; a reused or renumbered retired ID; a missing required field; an `active` entry without a `definition` or `scope`; an unknown `deprecation_state`; a `deprecated_since` that is not a registry version; a `superseded_by` that does not resolve; a `rule_version` that regresses. A rule is cited by ID and its definition lives only in the registry; a claim MUST NOT copy the rule text in place of the reference.
- **Registry versioning.** Adding a new `active` rule is a compatible addition and bumps the PATCH component of `registry_version`; changing the meaning of an existing rule, or moving a rule to `deprecated` or `retired`, is an incompatible change and bumps the MINOR component under the house rule of [THEMIS-VERSION-001 §5.1]. Every bump records a revision note naming the added, changed, deprecated or retired rule IDs. A claim citing a version that predates or postdates the rule's state fails closed to `unknown` as stated above.
- **Initial V1 rule set.** `registry_version` `0.1.0` carries four active rules, one per genuine absence case that the verifier can re-derive from canonical TIR: `NA-mem-001` (domain 3, ownership and move obligation does not apply to a subject with only scalar values and no move or borrow operation), `NA-life-001` (domain 4, lifetime and region obligation does not apply to a subject with no borrowed or region-typed value and no region parameter), `NA-cap-001` (domain 7, capability and authority obligation does not apply to a subject declaring no capability parameter, holding no capability value and performing no authority operation) and `NA-conc-001` (domain 8, data-race obligation does not apply to a subject with no task or async scope, no shared mutable state and no atomic operation). Further rules are added only through a registry version bump and do not reopen this decision.

The owning specification THEMIS-ASSURANCE-SPEC-001 §4.1, §4.2, §7, §17.1, §20 and §21 O-11, the Index §3 row D-14, and the open decisions plan row D-14 are updated in the same change record.

## Alternatives

- **A1 — Free-text rationale for inapplicability.** Trade-off: no registry to maintain, but the same absence is justified in different words by different checkers, the policy engine cannot verify the claim and a permissive rationale silently removes a mandatory obligation. Rejected; every `not_applicable` claim cites a registry rule.
- **A2 — Rule IDs issued ad hoc by each checker.** Trade-off: checkers move fast, but IDs collide, cannot be audited and mean different things in different artifacts. Rejected; one registry with one stable `NA-<domain>-<nnn>` namespace.
- **A3 — Unversioned registry; claim carries only `rule_id`.** Trade-off: simpler claim schema, but a rule definition edited later would change the meaning of an already signed claim. Rejected; the claim carries `registry_version` and resolves the rule at that version.
- **A4 — Treat a missing or unresolvable rule as accepted `not_applicable` (warning only).** Trade-off: no blocked reports from typo'd IDs, but a dangling rule would remove a mandatory obligation on the strength of a typo. Rejected; the claim fails closed to `unknown` and blocks promotion.
- **A5 — Treat an unknown rule as a package validation error only, without a status mapping.** Trade-off: loud failure, but the package is rejected with no claim-level status and a report cannot state honestly which property is unestablished. Rejected; the claim becomes `unknown` with a `reason_code`, and the package still fails closed.
- **A6 — Copy the rule text into each claim.** Trade-off: a claim reads on its own, but copies drift from the registry and the same rule has many unverified versions. Rejected; the claim cites the rule by ID and version.
- **A7 — Renumber or delete retired rules.** Trade-off: a short registry, but an old signed claim would resolve to a different rule or to nothing. Rejected; IDs are never reused and retired entries stay resolvable.
- **A8 — Unvalidated registry document, maintained by review only.** Trade-off: no validator to build, but duplicate IDs, missing definitions and dangling successors would accumulate silently. Rejected; the registry is validated like a public error-code index.
- **A9 — Allow an arbitrary saturation percentage of `not_applicable` claims per domain.** Trade-off: no registry at all, but a percentage count does not establish that any particular property genuinely does not apply. Rejected; applicability is judged per claim against a rule definition.

## Test corpus

- Rule registry draft fixture for `registry_version` `0.1.0` with the four initial rules and all required fields populated.
- Registry validator negatives: duplicate `rule_id`, malformed ID (`NA-MEM-001`, `NA-mem-1`), reused retired ID, missing `scope`, missing `definition`, unknown `deprecation_state`, non-version `deprecated_since`, dangling `superseded_by`, regressing `rule_version`.
- Positive `not_applicable` claims: one per initial rule, citing `rule_id` and `registry_version` `0.1.0`, accepted with `status_basis` complete.
- Negative `not_applicable` claims: missing `rule_id`; missing `registry_version`; `rule_id` unknown; `rule_id` malformed; rule deprecated at the cited version; rule retired at the cited version; `registry_version` unknown; rule resolves only in a later registry version than the cited one. Every negative fixture yields `status = unknown` with a `reason_code`, never `not_applicable`, and blocks promotion.
- Free-text-only fixture: a claim with a rationale and no `rule_id` yields `unknown`.
- Registry version bump fixtures: adding a rule bumps PATCH; changing a definition or deprecating a rule bumps MINOR and records a revision note; an old claim citing the old version keeps its state.
- Policy fixtures: a per-rule outcome `not_applicable` with an unresolved rule id is evaluated `unknown`; a mandatory rule evaluated `unknown` yields `block`.
- Conformance test IDs: `APR-01` rule ID format, `APR-02` required registry fields, `APR-03` registry validator rejects malformed and duplicate entries, `APR-04` rule ID stability and no reuse, `APR-05` claim carries `rule_id` and `registry_version`, `APR-06` positive claim per initial rule, `APR-07` missing `rule_id` fails closed to `unknown`, `APR-08` unknown `rule_id` fails closed to `unknown`, `APR-09` missing or unknown `registry_version` fails closed to `unknown`, `APR-10` deprecated rule fails closed to `unknown`, `APR-11` retired rule fails closed to `unknown`, `APR-12` free-text rationale is not accepted, `APR-13` registry version bump and revision note, `APR-14` policy treats unresolved rule as `unknown` and blocks.
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the documentation surface; the `APR-*` fixture suite runs from the repository root once the assurance engine and policy engine exist.

## Agent task benchmark

`not_applicable`.

Reason: D-14 fixes internal assurance evidence rules for `not_applicable` claims and their registry; it has no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix section 3.2. The evidence used instead is the `APR-*` applicability-registry fixture suite, the negative `not_applicable` claim fixtures that fail closed to `unknown`, the E10 negative corpus, the E12 policy matrix and the E14 mutation campaign.

## Implementation cost

- Parser: none.
- Compiler: none; the compiler does not issue applicability rules.
- Verifier: resolves the cited rule at the cited registry version and re-derives the subject condition of the rule definition from canonical TIR; the condition is a bounded structural check over the TIR facts the verifier already computes.
- Assurance tooling: one registry table and a registry validator; `registry_version` added to the claim and `status_basis` schema; claim validator maps an unresolved reference to `unknown` with a `reason_code`.
- Policy engine: an unresolved applicability rule already evaluates to `unknown` from the fail-closed default; no new exemption path is added.
- Registry maintenance: the initial four rules; each later rule is a small review plus a PATCH bump of `registry_version`.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the applicability-rule registry of THEMIS-ASSURANCE-SPEC-001 §4.2, the claim binding of `rule_id` and `registry_version`, the fail-closed mapping to `unknown`, the registry versioning rule and the validator's rejection set.
- Observation: the registry validator rejects each malformed, duplicate, reused and dangling fixture; each positive claim resolves and is accepted; every negative `not_applicable` claim (missing, unknown, malformed, deprecated, retired or wrong version) yields `status = unknown` with a `reason_code` and never `not_applicable`; a policy outcome of `not_applicable` with an unresolved rule id is evaluated `unknown` and a mandatory `unknown` blocks.
- Static analysis: because the rule definition lives only in the registry and the claim cites the ID at a version, the meaning of a signed claim is fixed at its `registry_version`; because every unresolved, deprecated or retired reference maps to `unknown`, a dangling or stale rule cannot waive a mandatory obligation; because IDs are never reused and retired entries stay resolvable, an old claim can never resolve to a different rule; because the registry is validated with a closed field set, malformed entries are rejected before any claim can cite them.
- Assumptions: the registry table of §4.2 is the single registry; the verifier re-derives the subject condition of a rule from canonical TIR without trusting compiler metadata (D-03); claim and policy schemas are closed-world under the canonical JSON profile of D-19; policy evaluation is fail-closed under §17 and D-07.
- Failure modes controlled: a typo'd rule id silently removing a mandatory obligation; a claim whose rule meaning changed after signing; a rule text copied into a claim and drifting; a retired rule deleted so that old claims dangle; a free-text rationale accepted as `not_applicable`; a policy outcome `not_applicable` with an unresolved rule id not blocked.

## Evidence link

- [Rust error index](https://doc.rust-lang.org/error_codes/error-index.html) — stable error codes cited by ID and documented in one versioned index, the model for a cited, validated rule registry.
- [JSON Schema draft 2020-12](https://json-schema.org/draft/2020-12/release-notes) — closed-world structural validation of the rule record fields.
- [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119) — normative keyword usage for rule definitions.
- Decision records [DR-ASR-D03](DR-ASR-D03.md), [DR-ASR-D07](DR-ASR-D07.md), [DR-ASR-D08](DR-ASR-D08.md) and [DR-TRL-D19](DR-TRL-D19.md); the [Assurance Specification](../../spec/assurance/themis-assurance-spec.md) §4.1, §4.2 and §7; the [open decisions plan](../plan/open-decisions.md) §1; and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-14. The decision unblocks the Stage E exit criterion on applicability rules and conformance criterion 5 of [THEMIS-ASSURANCE-SPEC-001 §20](../../spec/assurance/themis-assurance-spec.md) for the `not_applicable` status basis. The `APR-*` fixtures and the registry validator remain to be run once the assurance engine exists.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.
