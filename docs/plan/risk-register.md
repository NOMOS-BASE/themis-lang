# Themis Lang Risk Register

**Status:** Draft — 0.0.1  
**Version:** 0.0.1  
**Date:** 29 December 2026  
**Authority:** Planning analysis. This register does not define language semantics, architecture, assurance status, translator profiles or TCTL rules; those authorities belong to the specifications named below.

This register records the risks that threaten the Themis Lang design, its assurance claims, its documentation set and its delivery plan. It is derived from the specification set:

- [THEMIS-LANG-LDS-001] Language Design Specification
- [THEMIS-ARCH-LANG-001] Architecture Specification
- [THEMIS-ASSURANCE-SPEC-001] Assurance Specification
- [THEMIS-TRANSLATION-SPEC-001] Translation Specification
- [THEMIS-INDEX-001] Documentation Index

## Purpose and scope

The register gives each risk a stable identifier so that a mitigation, a gate or a review finding can refer to it without restating the risk. It covers four areas: technical correctness, process, product and users, and legal or security exposure.

In scope:

- Risks to the static-first assurance model and its claims.
- Risks to the compiler, verifier and runtime implementation plan.
- Risks to the documentation set and its coherence across releases.
- Risks to agent-facing usability, benchmark validity and report truthfulness.
- Legal, supply-chain and adversarial risks that affect release decisions.

Out of scope:

- Risks specific to a single implementation task or a single file change; those belong to the task record that owns the change.
- Risk acceptance decisions. The register proposes treatment; the project owner accepts or rejects residual risk.

A risk row is not a requirement. A mitigation that needs normative force must be recorded in the specification that owns the affected area, following [THEMIS-INDEX-001 §6].

## Method and risk matrix

Each risk is rated on two axes:

| Level | Probability | Impact |
|---|---|---|
| Low | Unlikely within the current release cycle, or no plausible path observed yet. | Contained: a local defect, workaround available, no claim affected. |
| Medium | Plausible within one or two release cycles; a known precedent exists. | Material: a stage slips or a claim needs narrowing, but the model still holds. |
| High | Expected unless a mitigation lands; already observed in review or research. | Severe: an assurance claim is invalidated, a user relies on a false statement, or a release must stop. |

The combined rating uses the matrix below.

| Probability \\ Impact | Low | Medium | High |
|---|---|---|---|
| Low | Low | Low | Medium |
| Medium | Low | Medium | High |
| High | Medium | High | Critical |

Rating rules:

- A `Critical` cell is treated as a release blocker until a mitigation reduces probability or impact.
- A risk rated `High` or `Critical` gets a named owner role and a defined response trigger.
- Probability and impact are reviewed with the risk; they are not static labels.
- Lowering a rating requires evidence, not only an argument. The evidence goes in the review record.

Columns used by the register table:

| Column | Meaning |
|---|---|
| ID | Stable identifier `RISK-nn`. Identifiers are never reused. |
| Risk | One-sentence statement of the event, not the cause. |
| Area | One of: Verification, Compiler, Concurrency, Language usability, Runtime, Plan, Documentation, Supply chain, Product, Verification process, Translation, Legal, Security. |
| Probability | Low, Medium or High on the scale above. |
| Impact | Low, Medium or High on the scale above. |
| Early signal | A concrete, observable event that shows the risk is materializing. |
| Mitigation | The planned control or the control already present in the specifications. |
| Owner role | The role accountable for tracking and treatment; a role, not a person. |
| Trigger / response | The event that forces action and the response it forces. |
| Status | Open, Monitored, Mitigating, Accepted or Retired. |

## Risk register

| ID | Risk | Area | Probability | Impact | Early signal | Mitigation | Owner role | Trigger / response | Status |
|---|---|---|---|---|---|---|---|---|---|
| RISK-01 | The verifier accepts an invalid program (unsoundness) | Verification | Low | High | A negative corpus case is accepted; placing the verifier verdict beside an independent check finds a disagreement | Independent verifier re-derives obligations from canonical TIR; verifier fuzzing and mutation testing; fail-closed status model | Assurance | Any false accept opens a defect record and blocks promotion until fixed | Open |
| RISK-02 | The verifier rejects valid programs or is too conservative (incompleteness) | Verification | Medium | Medium | Low first-pass verification rate; repeated `unknown` verdicts on common patterns | Declare exact verifier scope (D-03); keep `unknown` distinct from absent; review rejection reasons with the supported subset bounded | Assurance / Language Design | A rejection cluster in the agent benchmark triggers a subset or rule review | Open |
| RISK-03 | The trusted computing base grows too large to support the claimed assurance level | Assurance | Medium | High | TCB manifest gains entries without justification; a claim depends on an unverified host, OS or solver assumption | Fix TCB composition per profile (D-06); hash-bound TCB manifest; assumption records with expiry or review trigger; reject unjustified additions | Assurance | Any proposed TCB addition requires justification and independent approval before the claim is reported | Open |
| RISK-04 | A compiler pass changes program semantics (miscompilation) | Compiler | Medium | High | Differential execution diverges; translation validation finds a counterexample; an optimizer removes a required runtime check | Enumerate critical passes under D-05; translation validation or differential execution; explicit runtime-check records; make preservation mandatory for critical passes | Architecture / Assurance | A divergence or a removed check blocks release and invalidates affected evidence | Open |
| RISK-05 | The TIR-to-LLVM lowering or LLVM backend diverges, especially on the Apple Silicon ARM64 macOS ABI | Compiler | Medium | High | ABI conformance tests fail; FFI results differ; a LLVM version change alters optimization output without a note | Pin the LLVM version (D-11); assembly-level ABI conformance suite; record LLVM passes as TCB; include lowering in preservation scope | Architecture | A toolchain pin change or an ABI failure freezes the bump until the suite passes | Open |
| RISK-06 | Data races or undefined concurrency behaviour survive verification | Concurrency | Medium | High | A race in the verified subset; a model check or stress test finds an ordering that breaks the contract | Close memory model and atomic ordering set (D-04); reject races in the verified subset; declare the trusted boundary for low-level synchronization code | Language Design / Architecture | Any verified-subset race blocks that subset and forces a model review | Open |
| RISK-07 | Ownership, lifetime or region rules are too hard for agents | Language usability | High | Medium | First-pass verification rate stalls; repair loops exceed budget; annotations dominate the source | Measure lifetime and region options (O-05, O-06) against agent tasks; allow explicit annotations; keep the V1 subset narrow | Language Design | The syntax-choice benchmark arm falls below threshold and the decision returns to the register | Open |
| RISK-08 | Runtime evolution leaves stale handles or mismatched ABI between generations | Runtime | Medium | High | Use-after-free after a reload; an old callback runs across a generation change | Register external handles with the runtime; versioned ABI contract; forbid unload while threads remain; threat model for in-process loading | Architecture | A stale-handle report stops generation replacement deployment | Open |
| RISK-09 | Scope creep expands V1 past the supported subset | Plan | High | Medium | New features enter specification text without a decision record; stage exit criteria keep moving | Freeze the V1 subset (O-14); require a decision record and a conformance test for any feature; reject unscheduled changes in review | Project owner / Language Design | An unscheduled feature request routes to the decision register before any specification edit | Open |
| RISK-10 | Open decisions stay OPEN and block dependent work | Plan | High | Medium | The same OPEN row is cited by several blocked tasks; no review date is recorded | Assign an owner, a review trigger and a closure plan to each OPEN row; group dependent decisions by stage | Project owner | An OPEN row that outlives one review cycle escalates to the project owner | Open |
| RISK-11 | Documentation drift and lost coherence across research and specification rounds | Documentation | High | Medium | Two documents state different values, terms or authority for the same item; a decision row contradicts its owning specification | Maintain the single decision register in [THEMIS-INDEX-001 §3]; use the document index for inventory and paths; run a check-docs script for paths, identifiers and cross-references; perform a coherence review before every release | Documentation | A coherence review finding blocks the release until the owning specification is corrected | Open |
| RISK-12 | Branch and worktree churn causes conflicts and stale merges | Plan | Medium | Medium | Repeated conflicts in one file; a stale branch diverges from main; duplicate edits to the same section | One workstream per file scope; rebase before integration; a single integration owner sequences merges; flag contested files as hotspots | Integration / Documentation | Two changes collide in one file and the integration owner sequences them | Open |
| RISK-13 | Dependency or toolchain supply-chain compromise | Supply chain | Medium | High | Lock record hash mismatch; unexpected toolchain or package source; an unsigned artifact is accepted | Local deterministic resolution in V1; lock records with content hashes; signature and hash validation; record provenance in the TCB manifest or the assumption list | Architecture / Assurance | A hash mismatch rejects the build and opens a security review | Open |
| RISK-14 | An unverified or uncited claim enters normative text | Documentation | Medium | Medium | A requirement appears with no source, no test, or an unverified figure | Require a citation to the owning specification for every normative statement; research figures carry source and verification status; review checks source status before merge | Documentation | An uncited normative claim is sent back before merge | Open |
| RISK-15 | Agent first-pass reliability is low for a new language | Product | High | High | Agents fail basic tasks without a syntax reference; repair turns exceed budget | Add a cold-start benchmark arm with a syntax reference; run the grammar constrained-decoding experiment; measure before fixing thresholds | Language Design | A threshold miss returns grammar and syntax decisions to experiment | Open |
| RISK-16 | Token and context cost outweigh the syntax savings | Product | Medium | Medium | Tokens per solved task higher than the baseline; diagnostics dominate context; monomorphization inflates output | Record tokenizer identity; compact diagnostic default with a verbose mode; bound compile-time evaluation and generic specialization; report token cost per arm | Language Design / Architecture | A cost regression against baseline reopens the grammar decision | Open |
| RISK-17 | Benchmarks cannot measure agent performance reliably | Verification process | High | Medium | A contaminated corpus; a score change caused by task wording or model version | Freeze corpus versions with a refresh rule; include syntax-reference and cold-start arms; record model, prompt language and tokenizer; report feedback arms separately | Language Design / Assurance | A contaminated or non-reproducible run is discarded and the corpus refreshed | Open |
| RISK-18 | A translation report overstates assurance claims | Translation | Medium | High | Report text implies verified behaviour where the status is `tested`, `assumption` or `unknown` | Typed claim schema bound to semantic facts and assurance identifiers; preserve all eight statuses; TCTL validation; reject a claim without evidence | Translation | An overstated report is withdrawn and the translator profile is revalidated | Open |
| RISK-19 | A translator coverage omission is read as completeness | Translation | Medium | Medium | A report omits coverage or unknown areas | Mandatory coverage and omission declaration; explicit `unknown` for missing evidence; staleness marking bound to the package hash | Translation | A missing coverage declaration fails report validation | Open |
| RISK-20 | License or copyright contamination in specification and style material | Legal | Medium | Medium | Text copied from a restricted style guide; an incompatible license in a dependency or borrowed artifact | Link to external guides instead of copying text; record the license of every borrowed artifact; add attribution where a license requires it; legal review for substantial excerpts | Documentation | A copied excerpt is removed pending license review | Open |
| RISK-21 | A vulnerability in the verifier, runtime or toolchain is mishandled | Security | Medium | High | A report arrives with no acknowledgement, or no fix timeline is recorded | Use the disclosure process in `SECURITY.md`; private channel to maintainers; severity triage; advisory after the fix | Security owner | A confirmed high-severity issue freezes the release and starts the disclosure timeline | Open |
| RISK-22 | Prompt injection through untrusted source, metadata or dependencies | Security | High | High | An agent follows instructions embedded in a comment, dependency metadata or diagnostic text | Treat source, metadata, tests and dependencies as adversarial; bounded decoding and resource limits; isolated execution for untrusted code; capability checks; no implicit trust in fields consumed by agents | Architecture / Security | Any instruction-like content in inputs opens an incident record and a review | Open |
| RISK-23 | A compromised translator alters status or reuses stale evidence | Security | Low | High | A translator write attempt; a report cites evidence that is not fresh | Translator is read-only and isolated from policy authority; the report records the package hash and staleness state; the policy engine rejects a report as evidence | Assurance / Translation | A write attempt or stale reuse blocks promotion and opens a security record | Open |
