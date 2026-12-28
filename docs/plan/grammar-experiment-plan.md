# Themis grammar experiment plan

Status: Draft — 0.0.1
Date: 29 December 2026
Authority: Plan for the ANS grammar and punctuation experiment required by THEMIS-LANG-LDS-001 §3.4 and §20 AC-12.
Owner: Language design (THEMIS-LANG-LDS-001).

## 1. Purpose and success criterion

This plan selects the Agent-Native Source (ANS) surface form for Themis V1 by measurement on agent tasks, not by human aesthetic preference. ANS is ASCII-only and uses no decorative glyphs, Unicode operators, typographic punctuation or emoji (THEMIS-LANG-LDS-001 §3.2). The open question is which ASCII surface grammar, punctuation allowlist and authoring path produce the best end-to-end agent performance.

A candidate is considered better when an agent, using only the published grammar and the compiler, produces verified programs with fewer failed attempts, fewer repair iterations, fewer tokens and less regression across edits. Documents that read more naturally to humans are not preferred for that reason alone.

This plan closes two open items from the decision register in `spec/documentation-index.md`:

- L-05: exact punctuation allowlist (OPEN; measure parser and agent performance).
- O-01: complete source grammar (OPEN; grammar artifact under `spec/grammar/` is required by §3.4).

It also supplies the metric set, corpus, seeds and baseline inputs needed by O-15 (agent benchmark pass thresholds) and by THEMIS-LANG-LDS-001 §20 AC-12, and it follows the decision record format required by §19.3.

Out of scope: the final grammar text, parser implementation, type checker, TIR schema, and any human-facing syntax summary. The experiment produces evidence only; the owning decision record selects the grammar.

## 2. Experimental questions

- GX-01: Which candidate syntax family gives the highest first-pass parse rate and first-pass semantic verification rate on the shared corpus?
- GX-02: Which candidate minimises end-to-end token cost and repair iterations to the first verified program or patch?
- GX-03: Which candidate produces the most local, least regressing patches on edit and refactor tasks?
- GX-04: Which punctuation allowlist subset is sufficient for unambiguous parsing without increasing error rates?
- GX-05: How well do compiler diagnostics drive recovery for each candidate, measured by diagnostic recovery quality?
- GX-06: Does schema-first authoring followed by canonical textual serialization beat direct textual authoring on the same tasks?
- GX-07: How sensitive are results to model family, model version and seed variation?
- GX-08: What are the measured parser, compiler and verifier implementation costs for each candidate?

Each work item above maps to a section of the execution plan in §9 and to an evidence artifact in the results directory.

## 3. Candidate syntax families

THEMIS-LANG-LDS-001 §3.4 requires three candidate families with at least two concrete variants each. Every variant is ASCII-only, defines one canonical form per operation, and is specified by a complete EBNF grammar plus a lexer specification. All variants cover the same V1 feature subset so that differences in results are attributable to surface syntax rather than to missing features.

### 3.1 Family 1: keyword-and-record oriented syntax with minimal punctuation

- C1 `kw-record-plain`: declarations begin with reserved words (`fn`, `type`, `record`, `let`, `match`, `effect`, `capability`), records use named fields inside `{ }`, statements end at newline or at an explicit `end` keyword. Punctuation allowlist: `( ) { } , : = ->` plus `.` for field access. No semicolons, no brackets for blocks.
- C2 `kw-record-delimited`: the same keyword-and-record structure with mandatory block delimiters (`do` / `end`) and an allowlist that additionally includes `[ ]` for generic parameters and `< >` only in type positions. This variant tests whether explicit closing keywords reduce repair iterations compared with C1.

### 3.2 Family 2: compact ASCII expression and statement syntax

- C3 `compact-braces`: C-like ASCII grammar with `{ }` blocks, `;` statement terminators, `( )` and `[ ]`, infix operators, and dotted field access. Reserved words are short (`fn`, `let`, `if`, `else`, `match`, `ret`). This is the low-token variant.
- C4 `compact-prefix`: compact ASCII grammar with prefix form for control and binding constructs (`(if cond then expr else expr)`, `(let name value body)`), `{ }` only for records and `[ ]` for sequences, no semicolons. This variant tests whether a single parenthesised form per construct improves parse determinism while retaining low token count.

### 3.3 Family 3: structured schema API generation followed by canonical textual serialization

- C5 `schema-api-ast`: the agent submits a structured declaration tree through the typed schema API (the TIR-adjacent authoring surface described in THEMIS-LANG-LDS-001 §3.1), the implementation validates it against the schema, then serializes it to canonical ANS text. The agent reads diagnostics against the schema fields.
- C6 `schema-api-dsl`: the agent emits a restricted JSON-shaped structured document (`{"kind": ..., "fields": ...}`) validated against the same schema, then the implementation serializes it to canonical ANS text. This variant measures whether a generic JSON-shaped authoring form is easier for agents than a dedicated typed API while producing the same canonical textual output.

Each candidate ships with: an EBNF grammar file, a lexer allowlist, a canonical formatting rule, and a reference set of diagnostic templates. C1–C4 are parsed directly from text; C5–C6 are authored structurally and round-tripped to canonical text before parsing.

## 4. Metric set

All metrics are computed per run and aggregated per candidate and task tier. Every run records raw counts so aggregates can be recomputed.

| Metric | Definition | Primary unit |
| --- | --- | --- |
| First-pass parse rate | Fraction of generation attempts that parse with zero syntax diagnostics on the first attempt, before any repair turn. | per attempt |
| First-pass semantic verification rate | Fraction of first attempts that pass parsing, type checking, ownership and effect checks, and verifier checks with zero diagnostics. | per attempt |
| Token cost | Total input and output tokens consumed from the first prompt through the first verified result, including grammar reference, diagnostics and repair turns. Report generation tokens and context tokens separately. | tokens per solved task |
| Repair iterations | Number of repair turns needed after the first attempt until the task is verified or the iteration cap (5) is reached. Unsolved tasks are recorded at the cap with a failure flag. | count |
| Patch locality | For edit and refactor tasks, the ratio of changed lines in the final patch to the minimal semantic diff known to the oracle; lower is more local. Also record whether the change stayed inside the target declaration. | ratio |
| Regression rate | Fraction of previously passing tests in the task's existing suite that fail after the submitted change, plus fraction of patch tasks that alter unrelated declarations. | fraction |
| Diagnostic recovery quality | Fraction of repair turns that clear the diagnostic that triggered the turn without introducing a new diagnostic of the same or higher severity; averaged over repair dialogue length. | fraction |
| Wall-clock agent time | End-to-end seconds from task start to verified result, separating model latency from compile and verify time. | seconds |
| Verification and build cost | Compiler and verifier CPU time and peak memory per run. | seconds, MB |
| End-to-end verified task cost | Headline score: tokens plus weighted wall-clock time plus repair iterations for a verified result. Failures count as the full budget with no credit. | composite |

Metric definitions are fixed before the pilot run. Any later change creates a new plan version and is recorded in the decision record.

## 5. Corpus and task suite

The corpus is stratified from small programs to larger multi-declaration programs and covers four task classes. It is built once, frozen by content hash, and reused across all candidates.

Task classes:

1. Write tasks: generate a program or declaration from a natural-language specification plus the candidate's grammar reference.
2. Patch tasks: modify an existing valid program to meet a changed requirement.
3. Refactor tasks: rename, extract or restructure declarations without changing observable behavior.
4. Diagnostic repair tasks: start from a program seeded with a known defect and a compiler diagnostic digest, and ask the agent to clear the diagnostic without regressions.

Tier structure (target 96 tasks, 24 per tier):

| Tier | Size | Example content |
| --- | --- | --- |
| T1 | under 30 lines | pure functions, records, Result and Option handling, explicit effects |
| T2 | 30 to 120 lines | modules, generics with monomorphization, ownership transfer, match exhaustiveness |
| T3 | 120 to 400 lines | multiple modules, explicit allocators and regions, error conversion tables |
| T4 | over 400 lines or multi-file | cross-module refactor and patch tasks, capability-gated calls |

Task selection criteria:

- Every task states an unambiguous observable outcome that can be checked by a deterministic verifier.
- Every task is expressible in all six candidates without feature loss; tasks that need an undecided syntax feature (for example async syntax, O-10) are excluded from V1 of the suite and listed for the next round.
- Each task has a specification written in English only, frozen before the experiment, and uses the same wording across candidates after candidate-specific grammar reference insertion.
- Each tier includes at least four patch tasks, four refactor tasks and four diagnostic repair tasks per quarter of the tier where the tier supports that class.
- Tasks are unique to this experiment, not copied from public benchmarks, to avoid contamination; public benchmark structure is used for difficulty calibration only.

Golden and verifier oracle generation:

- Write tasks carry a hand-written specification and at least one accepted reference program per candidate, produced by the experiment author, reviewed by a second reviewer, and stored with its canonical hash.
- Each task has a deterministic verifier: a test suite or equivalent static check that returns pass or fail on output behavior, Type/ownership/effect checks, and verifier acceptance.
- For patch and refactor tasks, the oracle is the minimal semantic diff plus the existing passing test suite, so regression rate and patch locality are computed against that suite and diff.
- Diagnostic repair tasks carry the seeded defect, the expected diagnostic code class and a post-repair test suite; passing requires the triggering diagnostic to disappear and all post-repair tests to pass.
- Golden outputs are never shown to the model during evaluation. A subset of 12 tasks is solved manually by the experiment author to confirm each task is solvable within the iteration cap.
