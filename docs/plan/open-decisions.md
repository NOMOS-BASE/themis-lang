# Themis Lang Open Decisions Plan

**Document ID:** THEMIS-PLAN-OD-001
**Version:** 0.0.7
**Status:** Draft — 0.0.7
**Date:** 1 January 2027
**Authority:** Planning companion to [THEMIS-INDEX-001 §3] and [THEMIS-LANG-LDS-001 §19]. It restates the open decisions, proposes their closing order and defines the decision record process. It does not change any decision value or status, and it does not define language semantics, the TIR schema, assurance statuses or translation rules.

The authoritative decision register is [THEMIS-INDEX-001 §3]; this file is a working-plan snapshot.

## 0. Scope and how to use this plan

This plan collects the 49 decision rows of the consolidated decision register into one working
register and assigns each row a research input, a required experiment or analysis, a proposed
blocking reference and a target gate. The authoritative register remains [THEMIS-INDEX-001 §3];
language-domain decision values remain owned by [THEMIS-LANG-LDS-001 §18]; owner sections named
in the register remain the decision owners.

Reading rules:

- A row marked `OPEN` or `DECIDED` in this plan has the status recorded by
  [THEMIS-INDEX-001 §3]. A `DECIDED` row names its decision record in `docs/decisions/`.
  Resolving an open decision MUST NOT change a `DECIDED` row in [THEMIS-INDEX-001 §3] or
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
`Blocks`; `Target gate`; `Status`. Of the 50 rows, none is `OPEN` and D-01, D-02, D-03, D-04, D-05, D-06, D-07, D-08, D-09, D-10, D-11, D-12, D-13, D-14, D-15, D-16, D-17, D-18, D-19, D-20, D-21, D-22, D-23, D-24, D-25, D-26, D-27, D-28, D-29, D-30, D-31, D-32, D-33, D-34, L-05, O-01, O-02, O-03, O-04, O-05, O-06, O-07, O-08, O-09, O-10, O-11, O-12, O-13, O-14 and O-15 are `DECIDED`; every row keeps the owner specification of [THEMIS-INDEX-001 §3].

| ID | Decision | Owner spec | Research input | Experiment or analysis needed | Blocks | Target gate | Status |
|---|---|---|---|---|---|---|---|
| L-05 | Exact punctuation allowlist: 13-token ASCII set `( ) { } , : = -> . [ ] < >` — record DR-LDS-O01 | THEMIS-LANG-LDS-001 | LLM code generation; prior-art languages | Stage 0 grammar experiment: compare candidate punctuation sets on first-pass parse rate, verification rate, token cost, repair iterations, patch locality, regression rate and diagnostic recovery | Stage 0 exit; Stage A start; O-01; AC-01; AC-12 | GATE-00 | DECIDED |
| O-01 | Complete source grammar: candidate C2 `kw-record-delimited`, published under `spec/grammar/` — record DR-LDS-O01 | THEMIS-LANG-LDS-001 | LLM code generation; prior-art languages | Prototype grammar candidates; run positive, negative, ambiguity and round-trip parse corpora from the Stage 0 experiment | Stage A; AC-01; O-02; O-03 | GATE-00 | DECIDED |
| O-02 | Canonical identifier naming policy: flat lower_snake_case for every identifier — record DR-LDS-O02 | THEMIS-LANG-LDS-001 | LLM code generation; prior-art languages | Token-cost and repair experiment on naming conventions; measure rename stability in semantic diff | Stage A lexer and parser; AC-01; AC-12 | GATE-00 | DECIDED |
| O-03 | Text literal escape form for non-ASCII content under the ASCII-only source policy: u{HEX} — record DR-LDS-O03 | THEMIS-LANG-LDS-001 | LLM code generation; prior-art languages | Round-trip encoding corpus over non-ASCII text literals; token-cost comparison of candidate escape forms | Stage A lexer; AC-01 | GATE-00 | DECIDED |
| O-04 | Trait/interface and coherence model — record DR-LDS-O04 | THEMIS-LANG-LDS-001 | Type systems and generics; prior-art languages | Coherence and overlap analysis; corpus of conflicting implementations; cost estimate for selection and specialization | Stage A type checker; O-08; O-11; O-12; AC-02; AC-05 | GATE-A | DECIDED |
| O-05 | Lifetime syntax — record DR-LDS-O05 | THEMIS-LANG-LDS-001 | Ownership, borrowing, lifetimes and regions; prior-art languages | Borrow-checker prototype and annotation corpus; agent benchmark for annotation burden | Stage B; AC-03; O-06 | GATE-B | DECIDED |
| O-06 | Region and allocator syntax — record DR-LDS-O06 | THEMIS-LANG-LDS-001 | Ownership, borrowing, lifetimes and regions; prior-art languages | Region inference prototype and corpus; compare explicit allocator forms for implementation cost | Stage B; AC-03; O-05 | GATE-B | DECIDED |
| O-07 | Result propagation syntax — record DR-LDS-O07 | THEMIS-LANG-LDS-001 | Error handling and diagnostics; prior-art languages | Propagation-form corpus; measure token cost and repair iterations; inspect TIR failure-path records | Stage B; AC-06; O-08 | GATE-B | DECIDED |
| O-08 | Error conversion mechanism (interface/trait constraint or explicit conversion table) — record DR-LDS-O08 | THEMIS-LANG-LDS-001 | Error handling and diagnostics; prior-art languages | Compare trait constraint and explicit conversion table for type-checker cost and diagnostic quality | Stage B; AC-06; O-04; O-07 | GATE-B | DECIDED |
| O-09 | Panic and termination semantics — record DR-LDS-O09 | THEMIS-LANG-LDS-001 | Error handling and diagnostics; prior-art languages | Termination analysis against the effect and concurrency rules; negative corpus for panic and termination cases | Stage B; AC-06; AC-09 | GATE-B | DECIDED |
| O-10 | Async and task syntax — record DR-LDS-O10 | THEMIS-LANG-LDS-001 | Concurrency and memory model; prior-art languages | Structured-concurrency prototype with cancellation and failure-propagation corpus | Stage B; D-04; AC-03; AC-04 | GATE-B | DECIDED |
| O-11 | Compile-time evaluation limits — record DR-LDS-O11 | THEMIS-LANG-LDS-001 | Type systems and generics | Budgeted evaluator prototype; measure compile-time cost and termination limits | Stage A; AC-05; O-12 | GATE-A | DECIDED |
| O-12 | Generic specialization limits and the numeric specialization or code-size cap — record DR-LDS-O12 | THEMIS-LANG-LDS-001 | Type systems and generics; prior-art languages | Monomorphization bloat measurement on a generic-heavy corpus; select the cap from measurements | Stage A; AC-05; O-11 | GATE-A | DECIDED |
| O-13 | Capability grant, attenuation and revocation model — record DR-LDS-O13 | THEMIS-LANG-LDS-001 | Effect systems and capability-based authority | Capability derivation and revocation corpus; effect-inclusion analysis across call paths | Stage B; AC-04; D-16 | GATE-B | DECIDED |
| O-14 | V1 supported subset feature list — record DR-LDS-O14 | THEMIS-LANG-LDS-001 | LLM code generation; ownership, borrowing, lifetimes and regions; type systems and generics; error handling and diagnostics; concurrency and memory model | Documentary gate: enumerate features and map each feature to at least one conformance suite | Stage A exit; Stage B exit; AC-03; AC-10; AC-14 | GATE-A | DECIDED |
| O-15 | Agent benchmark pass thresholds: metric set, corpus, seeds and baseline — record DR-LDS-O15 | THEMIS-LANG-LDS-001 | LLM code generation | Fixed-corpus benchmark run with fixed seeds and baselines; freeze metric thresholds in the decision record | Stage D exit; AC-12 | GATE-D | DECIDED |
| D-01 | TIR canonical serialization format and hash algorithm — record DR-ARCH-D01 | THEMIS-ARCH-LANG-001 | IR and bootstrap; assurance and evidence standards | Canonical round-trip and hash determinism corpus; hash input includes the canonicalization version and the schema version | Stage A; AC-11; AC-07; every claim and report field that records a `tir_hash` | GATE-A | DECIDED |
| D-02 | Themis VM bytecode format — record DR-ARCH-D02 | THEMIS-ARCH-LANG-001 | IR and bootstrap | Bytecode encoding draft; bounded decoder fuzz; cross-check VM results against the reference evaluator | AC-07; AC-09; AC-10; Stage C exit | GATE-C | DECIDED |
| D-03 | Division of static obligations between compiler checks and independent verifier checks — record DR-ASR-D03 | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards; IR and bootstrap | Negative corpus to measure rejection overlap between compiler and verifier; cost analysis of independent re-check | [THEMIS-ASSURANCE-SPEC-001 §5.2]; AC-10; Stage B exit | GATE-B | DECIDED |
| D-04 | V1 memory model, atomic ordering set and verified concurrency subset — record DR-LDS-D04 | THEMIS-LANG-LDS-001 | Concurrency and memory model; ownership, borrowing, lifetimes and regions | Litmus tests and model checking for the chosen ordering set; data-race-freedom contract analysis; concurrent corpus under the verifier | AC-03; AC-10; O-10; Stage B exit | GATE-B | DECIDED |
| D-05 | Preservation mechanism for critical compiler passes (translation validation or differential execution) and resulting TCB composition — record DR-ARCH-D05 | THEMIS-ARCH-LANG-001 | IR and bootstrap; assurance and evidence standards | Prototype translation validation and differential execution; TCB cost comparison against the fallback rule | Stage C exit; [THEMIS-ASSURANCE-SPEC-001 §11]; D-06; AC-07 | GATE-C | DECIDED |
| D-06 | Exact TCB composition for each assurance profile — record DR-ASR-D06 | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Per-profile TCB manifest analysis against the format fixed by [THEMIS-ASSURANCE-SPEC-001 §11] | [THEMIS-ASSURANCE-SPEC-001 §11]; D-05; D-07; Stage E exit | GATE-E | DECIDED |
| D-07 | Detailed promotion profiles for development, staging and production — record DR-ASR-D07 | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Draft profiles and negative policy matrix covering each fail-closed condition | [THEMIS-ASSURANCE-SPEC-001 §17.2]; Stage E exit; D-08 | GATE-E | DECIDED |
| D-08 | Machine-readable promotion policy schema, decision record schema and audit location — record DR-ASR-D08 | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards; documentation style and governance | Schema draft and policy-engine contract test; audit location proposal | [THEMIS-ASSURANCE-SPEC-001 §17.1]; Stage E exit; D-07; D-18 | GATE-E | DECIDED |
| D-09 | On-disk schema of the V1 package manifest and lock record — record DR-ARCH-D09 | THEMIS-ARCH-LANG-001 | Package management and reproducible builds | Manifest and lock record draft; deterministic resolution and reproducible build test | [THEMIS-ARCH-LANG-001 §13]; AC-07; build reproducibility | GATE-A | DECIDED |
| D-10 | Publication and version-bump procedure for the TIR schema companion artifact — record DR-ARCH-D10 | THEMIS-ARCH-LANG-001 | IR and bootstrap; documentation style and governance | Publication and bump procedure draft consistent with D-01 and D-26 | [THEMIS-ARCH-LANG-001 §7.1]; D-01; D-26; AC-11 | GATE-A | DECIDED |
| D-11 | Compiler host language, bootstrap strategy, pinned LLVM toolchain version, source-map emission and ARM64 macOS ABI details — record DR-ARCH-D11 | THEMIS-ARCH-LANG-001 | IR and bootstrap; prior-art languages | Host-language feasibility trial; toolchain pin and ABI conformance notes; source-map format analysis | Stage A; Stage C; AC-09 | GATE-A | DECIDED |
| D-12 | Diagnostic schema ownership, versioned diagnostic code registry and severity and category enumerations — record DR-LDS-D12 | THEMIS-LANG-LDS-001 | Error handling and diagnostics | Schema draft; golden snapshot test keyed by stable code; registry draft | AC-08; Stage A; Stage D | GATE-A | DECIDED |
| D-13 | Standard-library cluster delivery scope and runtime-evolution levels relative to the V1 implementation profile — record DR-ARCH-D13 (left GATE-F for the early batch) | THEMIS-ARCH-LANG-001 | Runtime evolution and recovery | Scope analysis of standard-library clusters and hot-load, hot-reload and hot-swap levels against the initial implementation profile | [THEMIS-ARCH-LANG-001 §18]; Stage A1; Stage F exit | GATE-A (moved from GATE-F, record DR-ARCH-D13) | DECIDED |
| D-14 | Rule IDs for `not_applicable` applicability rules and the registry that issues them — record DR-ASR-D14 | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Rule registry draft; check that every `not_applicable` claim cites a rule ID | [THEMIS-ASSURANCE-SPEC-001 §4.1]; Stage E exit | GATE-E | DECIDED |
| D-15 | Mutation-score pass threshold — record DR-ASR-D15 | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Mutation campaign on the V1 corpus; choose the threshold from observed scores and mutant-to-fault evidence | [THEMIS-ASSURANCE-SPEC-001 §15]; Stage E exit; AC-03 | GATE-E | DECIDED |
| D-16 | Definition of error-path coverage for assurance domain 9 — record DR-ASR-D16 | THEMIS-LANG-LDS-001 | Concurrency and memory model; error handling and diagnostics | Error-path corpus and coverage definition analysis against domain 9 of [THEMIS-ASSURANCE-SPEC-001 §6] | [THEMIS-ASSURANCE-SPEC-001 §6]; O-13; Stage E exit | GATE-E | DECIDED |
| D-17 | Formal proof logic and proof object format — record DR-ASR-D17 | THEMIS-ASSURANCE-SPEC-001 | Assurance and evidence standards | Proof-logic cost and format analysis for `proven_static` claims; prototype proof object check | [THEMIS-ASSURANCE-SPEC-001 §4]; `proven_static` status; Stage B | GATE-B | DECIDED |
| D-18 | Machine-readable format and storage location of decision records — record DR-IDX-D18 | THEMIS-INDEX-001 | Documentation style and governance; assurance and evidence standards | Format and storage analysis; adoption test of the decision record template in Section 3 | [THEMIS-LANG-LDS-001 §19.2]; D-27; D-28; every record in this register | GATE-DOC | DECIDED |
| D-19 | Serialization format and exact encoding of the claim, report, TCTL finding, diff and review schemas — record DR-TRL-D19 | THEMIS-TRANSLATION-SPEC-001 | Assurance and evidence standards; documentation style and governance | Schema serialization draft; round-trip and validator tests; bind to the D-01 hash input | [THEMIS-TRANSLATION-SPEC-001 §15]; Stage E exit; AC-13 | GATE-E | DECIDED |
| D-20 | TCTL terminology registry path, owner and versioning convention — record DR-TRL-D20 | THEMIS-TRANSLATION-SPEC-001 | Documentation style and governance | Registry location and versioning analysis with a TCTL validator test | [THEMIS-TRANSLATION-SPEC-001 §8.2]; Stage E exit | GATE-E | DECIDED |
| D-21 | Review granularity (per report or per claim) and reopening of prior review decisions on a new revision — record DR-TRL-D21 | THEMIS-TRANSLATION-SPEC-001 | Documentation style and governance | Review workflow corpus; compare per-report and per-claim review cost and auditability | [THEMIS-TRANSLATION-SPEC-001 §13]; Stage E exit | GATE-E | DECIDED |
| D-22 | Presentation of large reports: summary views, pagination and claim limits for reviewers — record DR-TRL-D22 | THEMIS-TRANSLATION-SPEC-001 | Documentation style and governance | Large-report prototype and reviewer task timing; claim limit analysis | [THEMIS-TRANSLATION-SPEC-001 §15]; Stage E exit | GATE-E | DECIDED |
| D-23 | Representation of evidence that cannot be retrieved versus evidence that does not exist — record DR-TRL-D23 | THEMIS-TRANSLATION-SPEC-001 | Assurance and evidence standards; documentation style and governance | Negative corpus for unavailable and nonexistent evidence; verify status mapping to `unknown` | [THEMIS-TRANSLATION-SPEC-001 §15]; [THEMIS-ASSURANCE-SPEC-001 §4]; Stage E exit | GATE-E | DECIDED |
| D-24 | Translator model selection and deterministic rendering strategy — record DR-TRL-D24 | THEMIS-TRANSLATION-SPEC-001 | LLM code generation; documentation style and governance | Deterministic rendering benchmark and comparison of model selection strategies on fixed evidence inputs | [THEMIS-TRANSLATION-SPEC-001 §3 and §12]; AC-13; Stage E exit | GATE-E | DECIDED |
| D-25 | Alignment of the definition of the eight assurance statuses in other documents with [THEMIS-INDEX-001 §4] — record DR-IDX-D25 | THEMIS-INDEX-001 | Assurance and evidence standards; documentation style and governance | Cross-document status alignment analysis; change record listing affected acceptance criteria and conformance test IDs | [THEMIS-INDEX-001 §4]; [THEMIS-ASSURANCE-SPEC-001 §4]; D-26 | GATE-DOC | DECIDED |
| D-26 | Version-bump and compatibility-record convention for the specification set — record DR-IDX-D26 | THEMIS-INDEX-001 | Documentation style and governance | Convention draft referencing Semantic Versioning 2.0.0 and the compatibility record; dry run on one change | [THEMIS-INDEX-001 §6]; D-10; D-25; all future specification amendments | GATE-DOC | DECIDED |
| D-27 | Acceptance criteria and approver for the documentation set itself — record DR-IDX-D27 | THEMIS-INDEX-001 | Documentation style and governance | Acceptance criteria draft and approver proposal; review against the current release set | [THEMIS-INDEX-001 §7]; D-28; documentation roadmap completion | GATE-DOC | DECIDED |
| D-28 | Automated manifest and consistency check for the specification set — record DR-IDX-D28 | THEMIS-INDEX-001 | Documentation style and governance | Prototype check for document inventory, document identifiers, cross-references and decision register counts | [THEMIS-INDEX-001 §6]; D-27; release consistency | GATE-DOC | DECIDED |
| D-29 | Two-tier execution at the change-frequency boundary: AOT native for L0–L3, validated bytecode on the verified VM interpreter (tier 0) for the dynamic tier L4 — record DR-ARCH-D29 | THEMIS-ARCH-LANG-001 | IR and bootstrap; runtime evolution and recovery | Tier fixtures and VM-DIFF-01 differential execution against the reference evaluator; bounded decoder fuzz | [THEMIS-ARCH-LANG-001 §8.1; §8.2; §8.3; §18; §19]; WP-12; AC-07; AC-09; AC-10; Stage C exit | GATE-A | DECIDED |
| D-30 | Generation-scoped arena lifetime: the reachability registry is the only release gate; no runtime ownership or reference-count promotion — record DR-ARCH-D30 | THEMIS-ARCH-LANG-001 | Ownership, borrowing, lifetimes and regions; runtime evolution and recovery | Generation-arena release corpus and reachability registry handle-class analysis; hot-swap rejection fixtures | [THEMIS-ARCH-LANG-001 §9; §11.3]; WP-07; WP-19; AC-03 | GATE-A | DECIDED |
| D-31 | Cryptographic digest and keyed message authentication of `std.crypto.digest`: SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) as the V1 algorithm suite, module stays pure source — record DR-LDS-D31 | THEMIS-STDLIB-001 | Cryptographic hash and keyed message authentication standards; IR and bootstrap | Published test-vector check (FIPS 180-4 SHA-256 examples and RFC 4231 HMAC-SHA-256 vectors) against the module fixtures of `STD-CRY-01` and `STD-CRY-02`; language prerequisite analysis for the pure-source implementation | [THEMIS-STDLIB-001 §10.2; §10.5]; WP-23; GATE-13; AC-03 | GATE-13 | DECIDED |
| D-32 | Standard-library delivery as normative V1 acceptance criteria: THEMIS-LANG-LDS-001 §20 AC-15 and THEMIS-ARCH-LANG-001 §20 criterion 11; GATE-13 normative — record DR-LDS-D32 | THEMIS-LANG-LDS-001 | Standard-library delivery; acceptance criteria | Standard-library suite evidence check against the new AC-15 and criterion 11; gate re-record | [THEMIS-LANG-LDS-001 §20 AC-15; THEMIS-ARCH-LANG-001 §20 criterion 11; THEMIS-STDLIB-001 §1]; WP-22 to WP-25; GATE-13, GATE-14 | GATE-13, GATE-14 | DECIDED |
| D-33 | Grammar-selection measurement scope: syntax metrics on all six candidate families; semantic metrics on the selected candidate C2 only; per-family semantic metrics for the rejected candidates retired — record DR-LDS-D33 | THEMIS-LANG-LDS-001 | Grammar experiment; measurement scope | GATE-02 re-record against the permanent measurement scope | [THEMIS-LANG-LDS-001 §3.4; §19.1; THEMIS-ARCH-LANG-001 §20]; WP-01; GATE-02 | GATE-02, GATE-15 | DECIDED |
| D-34 | Post-V1 expansion scope: bounded post-V1 language extensions, LSP completion and navigation, loopback remote package registry, loopback distributed runtime and bounded self-hosted bootstrap — record DR-IDX-D34 | THEMIS-INDEX-001 | Post-V1 expansion track; owner objective | GATE-16 evidence record against the bounded fragments and limitations | [THEMIS-INDEX-001 §3; THEMIS-LANG-LDS-001 §19.2; THEMIS-ARCH-LANG-001 §18]; WP-36 to WP-41; GATE-16 | GATE-16 | DECIDED |

## 2. Decided baseline summary

This plan records the statuses of [THEMIS-INDEX-001 §3] and changes no status. Counts are taken
from [THEMIS-INDEX-001 §3] and the language-domain register in [THEMIS-LANG-LDS-001 §18].

| Register | Rows | DECIDED | OPEN | Note |
|---|---|---|---|---|
| Language-domain decisions L-01 to L-20 | 20 | 20 | 0 | All decided; L-05 closed by record DR-LDS-O01 |
| Cross-domain decisions X-01 to X-13 | 13 | 13 | 0 | All decided; X-13 records the versioning policy (Semantic Versioning 2.0.0 and the 1.0.0 approval gate) |
| Open decisions O-01 to O-15 | 15 | 15 | 0 | Language domain, owned by [THEMIS-LANG-LDS-001]; O-01 to O-14 are DECIDED (records DR-LDS-O01 to DR-LDS-O14) and O-15 is DECIDED by record DR-LDS-O15 |
| Open decisions D-01 to D-34 | 34 | 34 | 0 | Architecture, assurance, translation, cross-document, standard library and post-V1 expansion; all 34 are DECIDED, including D-20 (record DR-TRL-D20), D-29 (record DR-ARCH-D29), D-30 (record DR-ARCH-D30), D-31 (record DR-LDS-D31), D-32 (record DR-LDS-D32), D-33 (record DR-LDS-D33) and D-34 (record DR-IDX-D34) |
| Total decision register | 82 | 82 | 0 | No open row remains in Section 1 |

Closed groups that MUST NOT be reopened by an open decision without a new specification version:
the locked direction in [THEMIS-INDEX-001 §2] and the `DECIDED` rows L-01 to L-20
and X-01 to X-13.

## 3. Decision record process

[THEMIS-LANG-LDS-001 §19.3] requires every open decision to close with a decision record. The
record is the evidence carrier for the status change, not a summary written after the fact. No row
in Section 1 becomes `DECIDED` until its record exists and the owning specification and
[THEMIS-INDEX-001 §3] are updated together. Records are stored in the decision registry
[docs/decisions/](../decisions/README.md) and follow its conventions (record DR-IDX-D18).

### 3.1 Six mandatory components

| Component | Required content | [THEMIS-LANG-LDS-001 §19.3] item |
|---|---|---|
| Alternatives | At least two competing alternatives, each with its tradeoffs and the reason it was rejected | 2 |
| Test corpus | The corpus, fixtures and conformance test IDs used to exercise the decision | 3, 7 |
| Agent task benchmark | The agent benchmark result for the alternative: corpus, seeds, baseline, metrics and measured values; not applicable only when the decision has no source-facing effect, and that exception is recorded with a reason | 4 |
| Parser, compiler and verifier implementation cost | Estimated and measured implementation cost in each affected component, including changes to existing conformance suites | 5 |
| Correctness and safety analysis | A proof, a static analysis or a test observation, each stated with its scope and assumptions; a test observation is never recorded as a proof | 6 |
| Decision record with evidence | A stable decision record ID, an evidence link, the owning specification, the blocked [THEMIS-LANG-LDS-001 §20] items, and the outcome | 1, 7, 8 |

### 3.2 Abbreviated decision record template

```text
Decision record ID: DR-<registry>-<nn>
Owning specification: <document ID and section>
Decision: <what is decided in one sentence>
Status change: OPEN -> DECIDED
Gate and date: <GATE code>; <date>

Alternatives:
  A1: <alternative>; tradeoff: <cost and benefit>; rejected because: <reason>
  A2: <alternative>; tradeoff: <cost and benefit>; rejected because: <reason>

Test corpus: <corpus and fixtures>; conformance test IDs: <IDs>
Agent task benchmark: corpus <name>; seeds <range>; baseline <reference>;
  measured <metric values against the threshold>
Implementation cost: parser <estimate>; compiler <estimate>; verifier <estimate>
Correctness and safety analysis: <proof, static analysis or test observation>;
  scope: <what is covered and what is not>; assumptions: <IDs or none>
Evidence link: <archived artifact or record reference>
Blocked acceptance criteria: <AC IDs or none>
Owner approval: <approver named by D-27>
```

### 3.3 Workflow

1. Draft the alternatives and the experiment from the row in Section 1.
2. Run the experiment or analysis and store the corpus, seeds and raw results as the evidence link.
3. Write the record against the template in Section 3.2 and check that all six components exist.
4. Review the record against the change-management rules of [THEMIS-INDEX-001 §6]: name affected
   acceptance criteria and conformance test IDs, update cross-references, and add a revision
   history entry to every changed document.
5. Update the owning specification and the `Status` column of [THEMIS-INDEX-001 §3] in the same
   change record; then update the corresponding row in Section 1.
6. A decision that changes a `DECIDED` value, or that falls outside the owning specification,
   requires a specification version bump under D-26 rather than an edit in place.

## 4. Open decisions grouped by domain

The grouping follows the owner specification of each row in [THEMIS-INDEX-001 §3].

| Domain | Owner spec | Open IDs | Count |
|---|---|---|---|
| Language | THEMIS-LANG-LDS-001 | none (O-15 closed by record DR-LDS-O15) | 0 |
| Architecture | THEMIS-ARCH-LANG-001 | none (D-05 closed by record DR-ARCH-D05) | 0 |
| Assurance | THEMIS-ASSURANCE-SPEC-001 | none (D-14 closed by record DR-ASR-D14; D-15 closed by record DR-ASR-D15) | 0 |
| Translation | THEMIS-TRANSLATION-SPEC-001 | none (D-20 closed by record DR-TRL-D20) | 0 |
| Cross-document | THEMIS-INDEX-001 | none | 0 |
| Total | All five documents | none | 0 |

Notes by domain:

- Language owns no open row: O-15 closed by record DR-LDS-O15, and no `GATE-00` row remains OPEN. L-05 and
  O-01 are DECIDED by record DR-LDS-O01; O-02 and O-03 are DECIDED by records DR-LDS-O02 and
  DR-LDS-O03; O-04, O-05, O-06, O-07,
  O-08, O-09, O-10, O-11, O-12, O-13, O-14, D-04 and
  D-12 are `DECIDED` and recorded in [docs/decisions/](../decisions/README.md), as is D-16
  (record DR-ASR-D16).
- Architecture rows D-05 (closed by record DR-ARCH-D05); D-01, D-09 and D-10 are
  `DECIDED` and recorded in [docs/decisions/](../decisions/README.md), as are D-02, D-11 and D-13.
- Assurance row D-03 closed by record DR-ASR-D03, D-06 by record DR-ASR-D06, D-07 by record DR-ASR-D07, D-08 by record DR-ASR-D08, D-14 by record DR-ASR-D14, D-15 by record DR-ASR-D15, D-16 by record DR-ASR-D16 and D-17 by record DR-ASR-D17; no assurance-owner row remains OPEN.
- Translation rows are all closed: D-20 (record DR-TRL-D20), D-19 (record DR-TRL-D19),
  D-21 (record DR-TRL-D21), D-22 (record DR-TRL-D22), D-23 (record DR-TRL-D23) and D-24
  (record DR-TRL-D24) are `DECIDED` and recorded in [docs/decisions/](../decisions/README.md).
- The cross-document rows D-18 and D-25 to D-28 are documentation-governance decisions tracked
  at `GATE-DOC` and do not block a language or compiler stage; D-18, D-25, D-26, D-27 and D-28
  are `DECIDED` and recorded in [docs/decisions/](../decisions/README.md).

## 5. Open decisions grouped by gate

Early gates are the gates whose exit criteria cannot be met while the decision is open: `GATE-00`,
`GATE-A` and `GATE-B`. Late gates are `GATE-C`, `GATE-D`, `GATE-E`, `GATE-F` and `GATE-DOC`.
Gate codes are proposed references as stated in Section 0.1.

| Phase | Gate | Stage of [THEMIS-ARCH-LANG-001 §19] | Open decisions | Count |
|---|---|---|---|---|
| Early | GATE-00 | Stage 0: grammar selection experiment | none (L-05 and O-01 closed by record DR-LDS-O01; O-02 by record DR-LDS-O02; O-03 by record DR-LDS-O03) | 0 |
| Early | GATE-A | Stage A: semantic foundation | none (O-04, O-11 and O-12 closed by records DR-LDS-O04, DR-LDS-O11 and DR-LDS-O12) | 0 |
| Early | GATE-B | Stage B: safety foundation | none (D-17 closed by record DR-ASR-D17; D-03 closed by record DR-ASR-D03; O-13 closed by record DR-LDS-O13) | 0 |
| Late | GATE-C | Stage C: native compiler | none (D-05 closed by record DR-ARCH-D05; D-02 closed by record DR-ARCH-D02) | 0 |
| Late | GATE-D | Stage D: agent toolchain | none (O-15 closed by record DR-LDS-O15) | 0 |
| Late | GATE-E | Stage E: assurance and translation | none (D-20 closed by record DR-TRL-D20) | 0 |
| Late | GATE-F | Stage F: runtime evolution | none (D-13 moved to the early batch and closed by record DR-ARCH-D13) | 0 |
| Late | GATE-DOC | Documentation release gate (proposed) | none (D-28 closed by record DR-IDX-D28) | 0 |
| Early total | - | - | 0 rows | 0 |
| Late total | - | - | 0 rows | 0 |

Sequencing rules:

- Stage A cannot exit on grammar grounds: the `GATE-00` rows are closed. L-05 and O-01
  were the same experiment and closed together by record DR-LDS-O01 (provisional Stage 0
  syntax-only selection; the semantic verification obligation remains with O-15, now
  DECIDED by record DR-LDS-O15 with fixed thresholds and an AC-12 outcome of `fail` on the
  recorded baseline); O-02 and
  O-03 closed by records DR-LDS-O02 and DR-LDS-O03. Stage A still needs the grammar artifact
  and its `tests/grammar/` suites.
- O-14 (V1 supported subset) blocked both the Stage A exit and the Stage B exit; it is
  listed at `GATE-A` and closed by record DR-LDS-O14 before the Stage B boundary is
  claimed. D-12 (diagnostics schema, registry and enumerations) closed at `GATE-A` by
  record DR-LDS-D12; its AC-08 suites and E17 remain to be implemented. O-04, O-11 and
  O-12 also closed at `GATE-A` by records DR-LDS-O04, DR-LDS-O11 and DR-LDS-O12; their
  E15/E16 suites and the E15 measurement of the provisional caps remain to be run. O-05 and
  O-06 closed at `GATE-B` by records DR-LDS-O05 and DR-LDS-O06; their E4/E5 suites and the
  E18 pilot measurement remain to be run. O-07, O-08 and O-09 closed at `GATE-B` by records
  DR-LDS-O07, DR-LDS-O08 and DR-LDS-O09; their AC-06 conformance suites, the E18 propagation
  and conversion arms and the O-09 stdlib API-count measurement remain to be run. O-10 and
  D-04 closed at `GATE-B` by records DR-LDS-O10 and DR-LDS-D04; their concurrency fixtures,
  the E6 litmus and aliasing-alignment suite, the optimizer pass map and the E18
  structured-concurrency prototype remain to be run. O-13 closed at `GATE-B` by record
  DR-LDS-O13; its capability derivation, attenuation, lexical-revocation and root-grant
  audit fixtures and the E18 obligation pilot with the authority-flow negative fixtures
  remain to be run. D-03 closed at `GATE-B` by record DR-ASR-D03; its E10 negative corpus (one fixture per obligation class, the 4-cell absent/partial/unsupported/unknown matrix and the compiler/verifier rejection overlap) remains to be run. D-02 closed at `GATE-C` by record DR-ARCH-D02; its E9 decoder fuzz, VM-versus-reference-evaluator cross-check and stack-versus-register measurement remain to be run. D-05 closed at `GATE-C` by record DR-ARCH-D05; its E11 injected pass-bug catch rate, frozen-corpus size, bounded translation-validation false negatives and TCB cost per pass remain to be run. D-06 closed at `GATE-E` by record DR-ASR-D06; its per-profile TCB manifest fixtures, the assumption-record fixtures and the E19/E20 measurements remain to be run. D-17 closed at `GATE-B` by record DR-ASR-D17; its E25 checker prototype trial, negative-proof suite and `PROOF-*` fixtures remain to be run. D-16 closed at `GATE-E` by record DR-ASR-D16; its E7 TIR path-ID fixtures, TIR-09/TIR-10 schema extension and `EPC-*` fixtures remain to be run. D-07 closed at `GATE-E` by record DR-ASR-D07; its per-profile rule table, the negative policy matrix and the `POL-*` fixtures remain to be run. D-08 closed at `GATE-E` by record DR-ASR-D08; its policy-engine contract tests, schema and canonicalization fixtures, append-only audit fixtures and signing fixtures remain to be run. D-19 closed at GATE-E by record DR-TRL-D19; its `CJS-*` canonicalization and round-trip fixtures remain to be run. D-23 closed at GATE-E by record DR-TRL-D23; its `EVS-*` negative retrieval fixtures and mapping table tests remain to be run. D-14 closed at `GATE-E` by record DR-ASR-D14; its `APR-*` registry-validator and negative `not_applicable` fixtures remain to be run. D-15 closed at `GATE-E` by record DR-ASR-D15; its `MUT-*` fixtures and the E14 mutation campaign calibration remain to be run. D-21 closed at GATE-E by record DR-TRL-D21; its `REV-*` review workflow fixtures remain to be run. D-22 closed at `GATE-E` by record DR-TRL-D22; its `RPT-*` large-report fixtures remain to be run. D-24 closed at `GATE-E` by record DR-TRL-D24; its `REN-*` renderer fixtures and the E21/E23 measurements remain to be run. D-20 closed at `GATE-E` by record DR-TRL-D20; its `TCTL-V*` registry-validator fixtures remain to be run.
- D-01 closed at `GATE-A` (record DR-ARCH-D01) and fixes the hash input and the version
  tuple for every evidence schema field that records a `tir_hash`; D-10 (record
  DR-ARCH-D10) and D-09 (record DR-ARCH-D09) closed with it.
- A late-gate decision MUST NOT be used to defer an early-gate exit criterion; when a late
  decision turns out to block an early gate, the gate mapping in this plan is corrected by a
  change to this document. D-11 and D-13 closed at `GATE-A` in the early batch; D-13 left
  `GATE-F` under its decision record DR-ARCH-D13.
- `GATE-DOC` rows can close at any time. D-18 (decision registry), D-26 (versioning
  convention) and D-28 (manifest and consistency check, record DR-IDX-D28) are `DECIDED`
  and constrain every decision record and every future specification amendment; no
  `GATE-DOC` row remains `OPEN`.

## 6. Open items for the project owner

The following items need an owner decision before the corresponding rows of this plan can be
treated as settled. Each item restates a gap that no owning specification closes.

| ID | Question | Recommendation | Affects |
|---|---|---|---|
| OD-Q-01 | Does a documentation-governance decision (D-18, D-25, D-26, D-27, D-28) need the full six-component record of [THEMIS-LANG-LDS-001 §19.3], or a lighter record with the alternatives, evidence link and approver only? | Use the full six-component record for all 47 rows; state "not applicable" with a reason for the agent task benchmark where the decision has no source-facing effect | Sections 1 and 3; [THEMIS-LANG-LDS-001 §19.3] |
| OD-Q-02 | This plan proposes the gate code `GATE-DOC`, which has no counterpart in [THEMIS-ARCH-LANG-001 §19]. Is a separate documentation gate accepted, or do D-18 and D-25 to D-28 fold into an existing stage? | Keep `GATE-DOC` as a planning label only; the build plan may fold the rows into Stage E | Section 5; D-18, D-25 to D-28 |
| OD-Q-03 | Is the proposed early-gate closure order (L-05, O-01, O-02, O-03 first; then O-14 and D-01; then the Stage B safety rows) the order to freeze before implementation starts? | Accept the order and freeze the first eight rows by GATE-00 and GATE-A exit | Section 5; [THEMIS-ARCH-LANG-001 §19 Stage 0 and Stage A] |
| OD-Q-04 | Who approves a decision record, and does the same approver close D-27 for the documentation set? | Name one approver role in D-27 and use it for all decision records, so D-18 and D-27 close together | D-18, D-27; Section 3.3 |
| OD-Q-05 | Should the record format of Section 3.2 be the starting schema for D-18, with records stored next to the owning specification? | Adopt the Section 3.2 template as the D-18 starting schema; store records in one registry location referenced from the owning specification | D-18; Section 3 |

## 7. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.4 | 30 December 2026 | Working-plan snapshot aligned to [THEMIS-INDEX-001 §3]: added the note that the authoritative decision register is the Index §3; raised the row count from 44 to 46; added the D-29 and D-30 rows and the D-01 to D-30 summary row (30 rows, all DECIDED); corrected the total register row to 78 rows (77 DECIDED, 1 OPEN: O-15). No decision value or status changed. | THEMIS-PLAN-OD-001 |
| 0.0.5 | 31 December 2026 | Working-plan snapshot aligned to [THEMIS-INDEX-001 §3] at release set 0.0.53: added the D-31 row (SHA-256 and HMAC-SHA-256 as the V1 algorithm suite of `std.crypto.digest`, record DR-LDS-D31), owner THEMIS-STDLIB-001, target gate GATE-13; raised the row count to 47 and the D-01 to D-31 summary row to 31 rows, all DECIDED; corrected the total register row to 79 rows (78 DECIDED, 1 OPEN: O-15). No decision value or status changed and no existing row changed. | THEMIS-PLAN-OD-001 |
| 0.0.6 | 31 December 2026 | Working-plan snapshot aligned to [THEMIS-INDEX-001 §3] at release set 0.0.62: closed the last open row O-15 with decision record DR-LDS-O15 (agent benchmark pass thresholds: metric set, fixed corpus `v1` with hash, fixed seeds, seed-1 baseline, eight numeric threshold rows, revisit condition; gate GATE-D; AC-12 outcome `fail` on the recorded baseline); the register now counts 47 rows, all DECIDED, and the total decision register 79 rows, 79 DECIDED and 0 OPEN; Section 2, Section 4 and Section 5 counts updated. No DECIDED value changed and no other row changed. | THEMIS-PLAN-OD-001 |
