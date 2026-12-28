# Themis Lang Open Decisions Plan

**Document ID:** THEMIS-PLAN-OD-001
**Version:** 0.0.1
**Status:** Draft — 0.0.1
**Date:** 29 December 2026
**Authority:** Planning companion to [THEMIS-INDEX-001 §3] and [THEMIS-LANG-LDS-001 §19]. It restates the open decisions, proposes their closing order and defines the decision record process. It does not change any decision value or status, and it does not define language semantics, the TIR schema, assurance statuses or translation rules.

## 0. Scope and how to use this plan

This plan collects the 44 `OPEN` rows of the consolidated decision register into one working
register and assigns each row a research input, a required experiment or analysis, a proposed
blocking reference and a target gate. The authoritative register remains [THEMIS-INDEX-001 §3];
language-domain decision values remain owned by [THEMIS-LANG-LDS-001 §18]; owner sections named
in the register remain the decision owners.

Reading rules:

- A row marked `OPEN` in this plan has the status recorded by [THEMIS-INDEX-001 §3]. Resolving
  an open decision MUST NOT change a `DECIDED` row in [THEMIS-INDEX-001 §3] or
  [THEMIS-LANG-LDS-001 §18].
- The `Blocks` and `Target gate` columns are **proposed references** for sequencing. They map to
  the stages of [THEMIS-ARCH-LANG-001 §19] and to acceptance criteria in
  [THEMIS-LANG-LDS-001 §20]. A build plan may rename or reorder them; the mapping is not
  normative.
- `Research input` names the research topic, not a repository path. Research material that is not
  published in this repository is non-normative ([THEMIS-INDEX-001 §2 lock and §1]).
- Each resolved decision produces one decision record, as defined in Section 3.

### 0.1 Proposed gate codes

The gate codes below follow the stages of [THEMIS-ARCH-LANG-001 §19]. `GATE-DOC` is proposed by
this plan for documentation-only decisions that no architecture stage covers.

| Code | Meaning | Source |
|---|---|---|
| `GATE-00` | Grammar selection experiment | [THEMIS-ARCH-LANG-001 §19 Stage 0] |
| `GATE-A` | Semantic foundation | [THEMIS-ARCH-LANG-001 §19 Stage A] |
| `GATE-B` | Safety foundation | [THEMIS-ARCH-LANG-001 §19 Stage B] |
| `GATE-C` | Native compiler | [THEMIS-ARCH-LANG-001 §19 Stage C] |
| `GATE-D` | Agent toolchain | [THEMIS-ARCH-LANG-001 §19 Stage D] |
| `GATE-E` | Assurance and translation | [THEMIS-ARCH-LANG-001 §19 Stage E] |
| `GATE-F` | Runtime evolution | [THEMIS-ARCH-LANG-001 §19 Stage F] |
| `GATE-DOC` | Documentation release gate (proposed; no architecture stage counterpart) | This plan, Section 5 |

## 1. Open decision register

Columns: `ID`; `Decision`; `Owner spec`; `Research input`; `Experiment or analysis needed`;
`Blocks`; `Target gate`; `Status`. All 44 rows are `OPEN` and keep the owner specification of
[THEMIS-INDEX-001 §3].

| ID | Decision | Owner spec | Research input | Experiment or analysis needed | Blocks | Target gate | Status |
|---|---|---|---|---|---|---|---|
| L-05 | Exact punctuation allowlist: measure parser and agent performance | THEMIS-LANG-LDS-001 | LLM code generation; prior-art languages | Stage 0 grammar experiment: compare candidate punctuation sets on first-pass parse rate, verification rate, token cost, repair iterations, patch locality, regression rate and diagnostic recovery | Stage 0 exit; Stage A start; O-01; AC-01; AC-12 | GATE-00 | OPEN |
| O-01 | Complete source grammar | THEMIS-LANG-LDS-001 | LLM code generation; prior-art languages | Prototype grammar candidates; run positive, negative, ambiguity and round-trip parse corpora from the Stage 0 experiment | Stage A; AC-01; O-02; O-03 | GATE-00 | OPEN |
| O-02 | Canonical identifier naming policy | THEMIS-LANG-LDS-001 | LLM code generation; prior-art languages | Token-cost and repair experiment on naming conventions; measure rename stability in semantic diff | Stage A lexer and parser; AC-01; AC-12 | GATE-00 | OPEN |
| O-03 | Text literal escape form for non-ASCII content under the ASCII-only source policy | THEMIS-LANG-LDS-001 | LLM code generation; prior-art languages | Round-trip encoding corpus over non-ASCII text literals; token-cost comparison of candidate escape forms | Stage A lexer; AC-01 | GATE-00 | OPEN |
| O-04 | Trait/interface and coherence model | THEMIS-LANG-LDS-001 | Type systems and generics; prior-art languages | Coherence and overlap analysis; corpus of conflicting implementations; cost estimate for selection and specialization | Stage A type checker; O-08; O-11; O-12; AC-02; AC-05 | GATE-A | OPEN |
| O-05 | Lifetime syntax | THEMIS-LANG-LDS-001 | Ownership, borrowing, lifetimes and regions; prior-art languages | Borrow-checker prototype and annotation corpus; agent benchmark for annotation burden | Stage B; AC-03; O-06 | GATE-B | OPEN |
| O-06 | Region and allocator syntax | THEMIS-LANG-LDS-001 | Ownership, borrowing, lifetimes and regions; prior-art languages | Region inference prototype and corpus; compare explicit allocator forms for implementation cost | Stage B; AC-03; O-05 | GATE-B | OPEN |
| O-07 | Result propagation syntax | THEMIS-LANG-LDS-001 | Error handling and diagnostics; prior-art languages | Propagation-form corpus; measure token cost and repair iterations; inspect TIR failure-path records | Stage B; AC-06; O-08 | GATE-B | OPEN |
| O-08 | Error conversion mechanism (interface/trait constraint or explicit conversion table) | THEMIS-LANG-LDS-001 | Error handling and diagnostics; prior-art languages | Compare trait constraint and explicit conversion table for type-checker cost and diagnostic quality | Stage B; AC-06; O-04; O-07 | GATE-B | OPEN |
| O-09 | Panic and termination semantics | THEMIS-LANG-LDS-001 | Error handling and diagnostics; prior-art languages | Termination analysis against the effect and concurrency rules; negative corpus for panic and termination cases | Stage B; AC-06; AC-09 | GATE-B | OPEN |
| O-10 | Async and task syntax | THEMIS-LANG-LDS-001 | Concurrency and memory model; prior-art languages | Structured-concurrency prototype with cancellation and failure-propagation corpus | Stage B; D-04; AC-03; AC-04 | GATE-B | OPEN |
| O-11 | Compile-time evaluation limits | THEMIS-LANG-LDS-001 | Type systems and generics | Budgeted evaluator prototype; measure compile-time cost and termination limits | Stage A; AC-05; O-12 | GATE-A | OPEN |
| O-12 | Generic specialization limits and the numeric specialization or code-size cap | THEMIS-LANG-LDS-001 | Type systems and generics; prior-art languages | Monomorphization bloat measurement on a generic-heavy corpus; select the cap from measurements | Stage A; AC-05; O-11 | GATE-A | OPEN |
| O-13 | Capability grant, attenuation and revocation model | THEMIS-LANG-LDS-001 | Effect systems and capability-based authority | Capability derivation and revocation corpus; effect-inclusion analysis across call paths | Stage B; AC-04; D-16 | GATE-B | OPEN |
| O-14 | V1 supported subset feature list | THEMIS-LANG-LDS-001 | LLM code generation; ownership, borrowing, lifetimes and regions; type systems and generics; error handling and diagnostics; concurrency and memory model | Documentary gate: enumerate features and map each feature to at least one conformance suite | Stage A exit; Stage B exit; AC-03; AC-10; AC-14 | GATE-A | OPEN |
| O-15 | Agent benchmark pass thresholds: metric set, corpus, seeds and baseline | THEMIS-LANG-LDS-001 | LLM code generation | Fixed-corpus benchmark run with fixed seeds and baselines; freeze metric thresholds in the decision record | Stage D exit; AC-12 | GATE-D | OPEN |
| D-01 | TIR canonical serialization format and hash algorithm | THEMIS-ARCH-LANG-001 | IR and bootstrap; assurance and evidence standards | Canonical round-trip and hash determinism corpus; hash input includes the canonicalization version and the schema version | Stage A; AC-11; AC-07; every claim and report field that records a `tir_hash` | GATE-A | OPEN |
| D-02 | Themis VM bytecode format | THEMIS-ARCH-LANG-001 | IR and bootstrap | Bytecode encoding draft; bounded decoder fuzz; cross-check VM results against the reference evaluator | AC-07; AC-09; AC-10; Stage C exit | GATE-C | OPEN |
| D-03 | Division of static obligations between compiler checks and independent verifier checks | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards; IR and bootstrap | Negative corpus to measure rejection overlap between compiler and verifier; cost analysis of independent re-check | [THEMIS-ASSURANCE-SPEC-001 §5.2]; AC-10; Stage B exit | GATE-B | OPEN |
| D-04 | V1 memory model, atomic ordering set and verified concurrency subset | THEMIS-LANG-LDS-001 | Concurrency and memory model; ownership, borrowing, lifetimes and regions | Litmus tests and model checking for the chosen ordering set; data-race-freedom contract analysis; concurrent corpus under the verifier | AC-03; AC-10; O-10; Stage B exit | GATE-B | OPEN |
| D-05 | Preservation mechanism for critical compiler passes (translation validation or differential execution) and resulting TCB composition | THEMIS-ARCH-LANG-001 | IR and bootstrap; assurance and evidence standards | Prototype translation validation and differential execution; TCB cost comparison against the fallback rule | Stage C exit; [THEMIS-ASSURANCE-SPEC-001 §11]; D-06; AC-07 | GATE-C | OPEN |
| D-06 | Exact TCB composition for each assurance profile | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Per-profile TCB manifest analysis against the format fixed by [THEMIS-ASSURANCE-SPEC-001 §11] | [THEMIS-ASSURANCE-SPEC-001 §11]; D-05; D-07; Stage E exit | GATE-E | OPEN |
| D-07 | Detailed promotion profiles for development, staging and production | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Draft profiles and negative policy matrix covering each fail-closed condition | [THEMIS-ASSURANCE-SPEC-001 §17.2]; Stage E exit; D-08 | GATE-E | OPEN |
| D-08 | Machine-readable promotion policy schema, decision record schema and audit location | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards; documentation style and governance | Schema draft and policy-engine contract test; audit location proposal | [THEMIS-ASSURANCE-SPEC-001 §17.1]; Stage E exit; D-07; D-18 | GATE-E | OPEN |
| D-09 | On-disk schema of the V1 package manifest and lock record | THEMIS-ARCH-LANG-001 | Package management and reproducible builds | Manifest and lock record draft; deterministic resolution and reproducible build test | [THEMIS-ARCH-LANG-001 §13]; AC-07; build reproducibility | GATE-A | OPEN |
| D-10 | Publication and version-bump procedure for the TIR schema companion artifact | THEMIS-ARCH-LANG-001 | IR and bootstrap; documentation style and governance | Publication and bump procedure draft consistent with D-01 and D-26 | [THEMIS-ARCH-LANG-001 §7.1]; D-01; D-26; AC-11 | GATE-A | OPEN |
| D-11 | Compiler host language, bootstrap strategy, pinned LLVM toolchain version, source-map emission and ARM64 macOS ABI details | THEMIS-ARCH-LANG-001 | IR and bootstrap; prior-art languages | Host-language feasibility trial; toolchain pin and ABI conformance notes; source-map format analysis | Stage A; Stage C; AC-09 | GATE-A | OPEN |
| D-12 | Diagnostic schema ownership, versioned diagnostic code registry and severity and category enumerations | THEMIS-LANG-LDS-001 | Error handling and diagnostics | Schema draft; golden snapshot test keyed by stable code; registry draft | AC-08; Stage A; Stage D | GATE-A | OPEN |
| D-13 | Standard-library cluster delivery scope and runtime-evolution levels relative to the V1 implementation profile | THEMIS-ARCH-LANG-001 | Runtime evolution and recovery | Scope analysis of standard-library clusters and hot-load, hot-reload and hot-swap levels against the initial implementation profile | [THEMIS-ARCH-LANG-001 §18]; Stage F exit | GATE-F | OPEN |
| D-14 | Rule IDs for `not_applicable` applicability rules and the registry that issues them | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Rule registry draft; check that every `not_applicable` claim cites a rule ID | [THEMIS-ASSURANCE-SPEC-001 §4.1]; Stage E exit | GATE-E | OPEN |
| D-15 | Mutation-score pass threshold | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Mutation campaign on the V1 corpus; choose the threshold from observed scores and mutant-to-fault evidence | [THEMIS-ASSURANCE-SPEC-001 §15]; Stage E exit; AC-03 | GATE-E | OPEN |
| D-16 | Definition of error-path coverage for assurance domain 9 | THEMIS-LANG-LDS-001 | Concurrency and memory model; error handling and diagnostics | Error-path corpus and coverage definition analysis against domain 9 of [THEMIS-ASSURANCE-SPEC-001 §6] | [THEMIS-ASSURANCE-SPEC-001 §6]; O-13; Stage E exit | GATE-E | OPEN |
| D-17 | Formal proof logic and proof object format | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Proof-logic cost and format analysis for `proven_static` claims; prototype proof object check | [THEMIS-ASSURANCE-SPEC-001 §4]; `proven_static` status; Stage B | GATE-B | OPEN |
| D-18 | Machine-readable format and storage location of decision records | THEMIS-INDEX-001 | Documentation style and governance; assurance and evidence standards | Format and storage analysis; adoption test of the decision record template in Section 3 | [THEMIS-LANG-LDS-001 §19.2]; D-27; D-28; every record in this register | GATE-DOC | OPEN |
| D-19 | Serialization format and exact encoding of the claim, report, TCTL finding, diff and review schemas | THEMIS-TRANSLATION-SPEC-001 | Assurance and evidence standards; documentation style and governance | Schema serialization draft; round-trip and validator tests; bind to the D-01 hash input | [THEMIS-TRANSLATION-SPEC-001 §15]; Stage E exit; AC-13 | GATE-E | OPEN |
| D-20 | TCTL terminology registry path, owner and versioning convention | THEMIS-TRANSLATION-SPEC-001 | Documentation style and governance | Registry location and versioning analysis with a TCTL validator test | [THEMIS-TRANSLATION-SPEC-001 §8.2]; Stage E exit | GATE-E | OPEN |
| D-21 | Review granularity (per report or per claim) and reopening of prior review decisions on a new revision | THEMIS-TRANSLATION-SPEC-001 | Documentation style and governance | Review workflow corpus; compare per-report and per-claim review cost and auditability | [THEMIS-TRANSLATION-SPEC-001 §13]; Stage E exit | GATE-E | OPEN |
| D-22 | Presentation of large reports: summary views, pagination and claim limits for reviewers | THEMIS-TRANSLATION-SPEC-001 | Documentation style and governance | Large-report prototype and reviewer task timing; claim limit analysis | [THEMIS-TRANSLATION-SPEC-001 §15]; Stage E exit | GATE-E | OPEN |
| D-23 | Representation of evidence that cannot be retrieved versus evidence that does not exist | THEMIS-TRANSLATION-SPEC-001 | Assurance and evidence standards; documentation style and governance | Negative corpus for unavailable and nonexistent evidence; verify status mapping to `unknown` | [THEMIS-TRANSLATION-SPEC-001 §15]; [THEMIS-ASSURANCE-SPEC-001 §4]; Stage E exit | GATE-E | OPEN |
| D-24 | Translator model selection and deterministic rendering strategy | THEMIS-TRANSLATION-SPEC-001 | LLM code generation; documentation style and governance | Deterministic rendering benchmark and comparison of model selection strategies on fixed evidence inputs | [THEMIS-TRANSLATION-SPEC-001 §3 and §12]; AC-13; Stage E exit | GATE-E | OPEN |
| D-25 | Alignment of the definition of the eight assurance statuses in other documents with [THEMIS-INDEX-001 §4] | THEMIS-INDEX-001 | Assurance and evidence standards; documentation style and governance | Cross-document status alignment analysis; change record listing affected acceptance criteria and conformance test IDs | [THEMIS-INDEX-001 §4]; [THEMIS-ASSURANCE-SPEC-001 §4]; D-26 | GATE-DOC | OPEN |
| D-26 | Version-bump and compatibility-record convention for the specification set | THEMIS-INDEX-001 | Documentation style and governance | Convention draft referencing Semantic Versioning 2.0.0 and the compatibility record; dry run on one change | [THEMIS-INDEX-001 §6]; D-10; D-25; all future specification amendments | GATE-DOC | OPEN |
| D-27 | Acceptance criteria and approver for the documentation set itself | THEMIS-INDEX-001 | Documentation style and governance | Acceptance criteria draft and approver proposal; review against the current release set | [THEMIS-INDEX-001 §7]; D-28; documentation roadmap completion | GATE-DOC | OPEN |
| D-28 | Automated manifest and consistency check for the specification set | THEMIS-INDEX-001 | Documentation style and governance | Prototype check for document inventory, document identifiers, cross-references and decision register counts | [THEMIS-INDEX-001 §6]; D-27; release consistency | GATE-DOC | OPEN |

## 2. Decided baseline summary

This plan changes no status. Counts are taken from [THEMIS-INDEX-001 §3] and the language-domain
register in [THEMIS-LANG-LDS-001 §18].

| Register | Rows | DECIDED | OPEN | Note |
|---|---|---|---|---|
| Language-domain decisions L-01 to L-20 | 20 | 19 | 1 | The single open row is L-05 |
| Cross-domain decisions X-01 to X-12 | 12 | 12 | 0 | All decided |
| Open decisions O-01 to O-15 | 15 | 0 | 15 | Language domain, owned by [THEMIS-LANG-LDS-001] |
| Open decisions D-01 to D-28 | 28 | 0 | 28 | Architecture, assurance, translation and cross-document |
| Total decision register | 75 | 31 | 44 | 44 open rows tracked in Section 1 |

Closed groups that MUST NOT be reopened by an open decision without a new specification version:
the locked direction in [THEMIS-INDEX-001 §2] and the `DECIDED` rows L-01 to L-04, L-06 to L-20
and X-01 to X-12.
