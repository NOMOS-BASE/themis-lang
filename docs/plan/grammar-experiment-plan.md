# Themis grammar experiment plan

**Status:** Draft — 0.0.4
**Version:** 0.0.4
**Date:** 29 December 2026
**Authority:** Plan for the ANS grammar and punctuation experiment required by THEMIS-LANG-LDS-001 §3.4 and §20 AC-12.
**Owner:** Language design (THEMIS-LANG-LDS-001).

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

THEMIS-LANG-LDS-001 §3.4 (lines 182-185) lists three candidate families and does not specify variants. This plan chooses two variants per family as a plan-level choice, giving six candidates C1–C6. Every variant is ASCII-only, defines one canonical form per operation, and is specified by a complete EBNF grammar plus a lexer specification. All variants cover the same V1 feature subset so that differences in results are attributable to surface syntax rather than to missing features.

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

In the Stage 0 run (the grammar experiment run executed before the Stage A compiler exists), First-pass semantic verification rate, End-to-end verified task cost, the behavioral part of Regression rate and the semantic part of Verification and build cost are recorded as `N/A — requires Stage A compiler`; Token cost is measured to the first parse/schema-verified result.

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
- Each tier's 24 tasks are allocated as 12 write + 4 patch + 4 refactor + 4 diagnostic repair, giving at least four tasks in each non-write class where the tier supports that class. This allocation is a plan-level choice, not derived from a power analysis or sample-size calculation.
- Tasks are unique to this experiment, not copied from public benchmarks, to avoid contamination; public benchmark structure is used for difficulty calibration only.

Golden and verifier oracle generation:

- Write tasks carry a hand-written specification and at least one accepted reference program per candidate, produced by the experiment author, reviewed by a second reviewer, and stored with its canonical hash.
- Each task has a deterministic verifier: a test suite or equivalent static check that returns pass or fail on output behavior, Type/ownership/effect checks, and verifier acceptance.
- For patch and refactor tasks, the oracle is the minimal semantic diff plus the existing passing test suite, so regression rate and patch locality are computed against that suite and diff.
- Diagnostic repair tasks carry the seeded defect, the expected diagnostic code class and a post-repair test suite; passing requires the triggering diagnostic to disappear and all post-repair tests to pass.
- Golden outputs are never shown to the model during evaluation. A subset of 12 tasks is solved manually by the experiment author to confirm each task is solvable within the iteration cap.

Until the Stage A compiler exists, the deterministic verifier is limited to parse success, canonical round-trip equality against the golden hash, structural assertions on canonical AST/JSON, static patch locality against the canonical-token minimal diff, and static regression on untouched declarations; behavioural test suites and diagnostic-repair tasks seeded with type/ownership/effect defects are deferred.

## 6. Experimental protocol

### 6.1 Models and versions

Run every candidate against two primary model configurations from different model families. In this revision both configurations are served through OpenRouter (`https://openrouter.ai/api/v1`), a provider outside the Ark endpoint used by the historical pilot and approved by the project owner on 29 December 2026 (plan 0.0.4, section 9.2). Identifiers, context window, maximum output and list prices are taken from the live OpenRouter model list of 29 December 2026 (`/api/v1/models`):

- Primary configuration A: OpenRouter `deepseek/deepseek-v4.1-flash-1214` (family deepseek), context 1,048,576 tokens, maximum output 393,216 tokens, list price USD 0.015 per million input tokens and USD 0.06 per million output tokens, cache-read USD 0.0003 per million input tokens.
- Primary configuration B: OpenRouter `z-ai/glm-5.3-flash` (family z-ai), context 1,048,576 tokens, maximum output 943,718 tokens, list price USD 0.075 per million input tokens and USD 0.25 per million output tokens, cache-read USD 0.015 per million input tokens.

Both pins are flash-class models. This revision replaces the earlier requirement that each primary configuration be a large general-purpose model: the project owner accepted on 29 December 2026 that the first version of Themis may be suited to flash-class models. The absence of a large general-purpose arm is a limitation of the evidence and must be stated in the future decision record (DR-GRAMMAR-001, residual open items). The economy configuration C (`deepseek-v4-1-flash-economy-261214` on Ark) is removed from the main run in this revision; the economy probe already ran on the pilot and stays supplementary evidence only (section 6.3).

Exact identifiers, provider, tokenizer identity, context window, sampling parameters and API version are recorded in every run manifest. A model upgrade starts a new run series; results from different versions are never pooled. Grammar-constrained decoding is disabled for the main run and tested only as an optional factor on a fixed subset so that the comparison measures the syntax itself.

### 6.2 Prompt template

Every task uses the same English prompt template. Only the bracketed fields change by candidate and task. The grammar reference is a deterministic extraction of at most 2,500 tokens generated from the candidate's EBNF grammar and diagnostic template list.

```text
You are writing Themis source in the syntax defined by the reference below.
Use only the grammar and constructs in the reference. Output only the requested
source or structured document, with no prose before or after it.

# Grammar reference
{GRAMMAR_REFERENCE}

# Task
{TASK_SPECIFICATION}

# Existing source
{EXISTING_SOURCE_OR_NONE}

# Build and diagnostic rules
- Submit the complete declaration or patch requested by the task.
- If compilation returns diagnostics, revise using the diagnostic fields only.
- The maximum number of repair turns is 5.
- Do not edit files or declarations outside the requested change.
```

For C5 and C6 the output section asks for a structured declaration document validated against the candidate schema instead of textual source; the rest of the template is identical. For diagnostic repair tasks, the last section is replaced by the structured diagnostic payload produced by the candidate compiler, with stable code, span, expected and actual value, and remediation field. A separate arm compares the short reference with a zero-exposure arm (no grammar reference) on the pilot subset to estimate cold-start effects.

### 6.3 Seeds, repeats and run count

- Three fixed seeds per cell: seeds 101, 202, 303.
- Two independent repeats per seed when the API does not accept an explicit seed; when it does, one run per seed per repeat slot with identical parameters.
- Each candidate, task and model configuration therefore has up to six runs.
- Main run size: 6 candidates x 96 tasks x 2 primary model configurations (A, B on OpenRouter) x 6 seeds-and-repeats = 6,912 runs. The secondary economy configuration arm (864 runs on the 24 T1 tasks) is removed from the main run in this revision: the economy probe on Ark (`deepseek-v4-1-flash-economy-261214`) already ran on the pilot and remains supplementary evidence only.
- Pilot run: the historical pilot is 12 tasks, one per class and tier, all 6 candidates, both primary configurations (Ark pins), 2 seeds = 288 runs. Pilot runs are excluded from final results and are not pooled with the main run.
- Pilot on the new OpenRouter pins: waived by the project owner on 29 December 2026 (plan 0.0.4). Once the two models were fixed for a full run, the owner decided the main run starts directly. The GX-Q-01 thresholds and prompts stay as calibrated on the Ark pilot; they are not recalibrated on the new pins. Accepted risk: prompts and thresholds may not transfer to the new model families (section 10).
- Economy configuration probe: the economy configuration arm (`deepseek-v4-1-flash-economy-261214`) may run as a supplementary probe on the 12 pilot tasks (GX-Q-03: additional models of the configured provider may be probed during GX-07). It is kept separate from the official 288-run pilot (primary configurations A and B) and is not pooled with it.

### 6.4 Blind scoring

Candidate identities are hidden from scoring in two layers:

1. Automated metrics are computed by the harness from run records using fixed scripts; no manual judgement enters the automated metric table.
2. For rubric items that need review (for example whether a patch stayed faithful to the task intent), reviewer-facing bundles replace candidate names with blind labels B1 to B6, strip grammar names from source files, and randomize task order. A second reviewer independently scores a 15 percent overlap sample. Disagreements above one point on a five-point scale are adjudicated by the experiment owner before unblinding.

The mapping from blind labels to candidates is stored separately and unblinded only after the rubric scores are frozen.

### 6.5 Environment

- Fixed container image, recorded by digest, with the compiler and verifier at a pinned commit.
- macOS host on ARM64 for smoke execution and Linux container for batch execution; either way every result records OS, architecture, CPU model, memory limit and tool versions.
- Tokenizer identity and version recorded per model configuration. Token counts are taken from the provider usage fields and cross-checked against the local tokenizer.
- Output cap removed in this revision: `max_tokens` is set to each model's maximum output (A 393,216, B 943,718 tokens; OpenRouter model list 29 December 2026) instead of the earlier 4,096 cap. Rationale: in the pilot the T4 tasks ended every turn with `finish_reason=length` under the 4,096 cap. If the endpoint accepts `reasoning.effort`, the harness sends `low`; `reasoning_tokens` is recorded per run.
- Context budget: the fixed 32,768-token budget and its truncation rule are replaced in this revision by no truncation. The prompt is sent whole and the real `prompt_tokens` is recorded; the pilot T4 prompt reached 147,747 tokens. Rationale: the new pins have a context window of 1,048,576 tokens, so the 32,768 budget only cut evidence, and the measured pilot failure was the output cap, not the context.
- Maximum of 5 repair iterations per task. A run that does not verify within the cap is a failure for solved-rate metrics and is still included in token, time and repair metrics at the cap.
- No network access during compilation or verification; model calls are logged with request and response token counts.

### 6.6 Tie-break rules

Rank candidates by the end-to-end verified task cost from §4. If two candidates differ by less than 5 percent on that headline score, apply the following rules in order:

1. Higher first-pass semantic verification rate.
2. Higher first-pass parse rate.
3. Lower token cost per solved task.
4. Fewer repair iterations per solved task.
5. Lower patch locality ratio and lower regression rate on edit and refactor tasks.
6. Lower parser, compiler and verifier implementation cost from GX-08.
7. Fewer distinct punctuation tokens in the allowlist when all measured differences are within noise.

If the top two candidates remain indistinguishable after all rules, the owner decides, and the decision record states what the tie means rather than claiming a measured winner.

### 6.7 Rate, retry and harness version

- Request pacing (owner directive, 29 December 2026): each request starts at least 0.1 s after the previous request start, about 600 requests per minute, below the 2,500 RPM stated by the project owner. The limiter is global across workers.
- Retry policy: HTTP 429, 5xx and timeout responses are retried with exponential backoff from a 1 s base, at most 7 retries (waits of 1, 2, 4, 8, 16, 32 and 64 s; each wait capped at 60 s). Other 4xx responses are not retried and are recorded as API errors. `api_retries` is recorded per turn.
- Harness version: `harness_version` is bumped from 0.1.0 to 0.2.0 for the OpenRouter pins, the rate and retry policy, the output cap removal and the 6,912-run main matrix.

## 7. Scoring rubric

Every rubric item is scored from 0 to 4 using fixed anchors, and the total is a weighted sum out of 100. Anchors are defined before the main run and attached to the plan version used for that run. Scores must cite a run identifier or aggregate table row.

| Dimension | Weight | Evidence used | Anchor for 4 | Anchor for 0 |
| --- | --- | --- | --- | --- |
| Verified correctness | 25 | first-pass semantic verification rate, solved-task rate | 95 percent or more verified first pass | under 50 percent verified |
| Parse reliability and determinism | 15 | first-pass parse rate, ambiguity and malformed-input suites | every valid input has one parse; malformed input rejected with structured diagnostic | ambiguous parses or silent recovery |
| Recovery behaviour | 15 | repair iterations, diagnostic recovery quality | first repair clears the diagnostic on 80 percent of turns | no improvement across repairs |
| Edit quality | 15 | patch locality, regression rate | change stays in target declaration with zero regression | unrelated edits or failing prior tests |
| Efficiency | 15 | token cost, wall-clock agent time, verification cost, end-to-end verified task cost | lowest cost quartile among candidates | more than twice the best candidate |
| Implementation cost | 10 | parser, compiler and verifier effort from GX-08 | small grammar, simple lexer, low checker complexity | large special-case handling required |
| Safety and round-trip | 5 | canonical serialization and round-trip suite | canonical text round-trips with identical TIR and hash | round-trip loses semantics |

In the Stage 0 syntax-only run, Verified correctness (25) and Edit quality (15) use anchors based on sealed semantic verification, so their scores are recorded through syntax proxies instead: first-pass parse rate for Verified correctness, and static patch locality plus static regression for Edit quality. Their weights stay as the provisional weights in the table and remain provisional until semantic verification is measured in Stage D under O-15.

Provisional pass thresholds for AC-12 are recorded as proposals for the owner under O-15: a candidate passes only if it reaches the top-ranked position on end-to-end verified task cost and clears the rubric floor of 70 out of 100, with no dimension at 0. The owner answered GX-Q-01 on 29 December 2026 in section 11: the proposal stands and the numeric thresholds are frozen after the pilot.

## 8. Decision record template

The selected candidate is recorded using the decision record requirements in THEMIS-LANG-LDS-001 §19.3. The template below is the required content.

```text
Decision record ID: DR-GRAMMAR-001
Owning specification: THEMIS-LANG-LDS-001
Blocked acceptance items: AC-01, AC-12 (and any item that depends on the grammar)
Opens or closes: L-05 (punctuation allowlist), O-01 (complete source grammar), O-15 (thresholds)

1. Alternatives
   List C1 to C6 with their families and the measured aggregate scores.

2. Test corpus
   Corpus version, content hash, task counts per tier and class, selection criteria,
   exclusion list, golden and oracle provenance.

3. Agent task benchmark
   Model configurations and versions, prompt template version, seeds, repeats,
   context budget, iteration cap, environment manifest, blind scoring protocol,
   and the aggregate metric table for all candidates.

4. Implementation cost
   Parser, compiler and verifier effort per candidate from GX-08, in estimated
   person-days and lines of grammar or schema definition. State whether the schema
   API path is required in the V1 product or experiment-only.

5. Correctness and safety analysis
   Proof, static argument or test observation with its scope: determinism of the
   grammar, ambiguity suite result, malformed-input rejection result, canonical
   serialization and round-trip result, and the failure modes observed during runs.
   State the limits: which model versions and task tiers the evidence covers.

6. Evidence and conformance test IDs
   Link to the frozen results bundle by version and content hash, the run manifest,
   the aggregation report, the blind scoring record, and the conformance suite IDs
   for positive, negative, ambiguity and round-trip tests.

7. Decision and tie-break
   Selected candidate, margin over the runner-up, tie-break rule applied if any,
   and the owner approval reference.

8. Residual open items
   Any remaining punctuation choices, model-version caveats, or thresholds not
   fixed by this record.
```

## 9. Execution plan, cost and artifacts

### 9.1 Work items and order

| Work item | Scope | Output | Depends on |
| --- | --- | --- | --- |
| GX-09 | Build EBNF grammars, lexer allowlists, canonical formatters, schema definitions and diagnostic templates for C1 to C6. | Candidate grammar bundle and grammar reference files. | This plan approved. |
| GX-10 | Build and freeze the 96-task corpus, golden references, verifier oracles and blind labels. | Corpus manifest with content hash and oracle suite. | GX-09. |
| GX-11 | Build the run harness, artifact schema and metric aggregation scripts; run the pilot on 12 tasks and calibrate prompts and thresholds. | Pilot report and harness version. | GX-09, GX-10. |
| GX-07 | Record model identifiers, versions, tokenizers and sampling settings; confirm version pins before the main run. | Environment and model manifest. | GX-11. |
| GX-12 | Run the main experiment across all candidates, tasks, models, seeds and repeats. | Raw run records and transcripts. | GX-11, GX-07. |
| GX-01 | Compute parse and semantic verification metrics and rank candidates. | Aggregation report, section 1. | GX-12. |
| GX-02 | Compute token, repair iteration, time and end-to-end cost metrics. | Aggregation report, section 2. | GX-12. |
| GX-03 | Compute patch locality and regression metrics on edit and refactor tasks. | Aggregation report, section 3. | GX-12. |
| GX-04 | Compare punctuation allowlist subsets and ambiguity and malformed-input suites. | Punctuation analysis and conformance suite results. | GX-12. |
| GX-05 | Compute diagnostic recovery quality and per-diagnostic-code recovery tables. | Diagnostic report. | GX-12. |
| GX-06 | Compare direct textual authoring against schema-first authoring with canonical serialization. | Family 3 comparison report. | GX-12. |
| GX-08 | Record implementation cost for parser, compiler, verifier and schema API per candidate. | Cost table. | GX-09. |
| GX-13 | Blind rubric scoring, overlap adjudication, conformance suites and final ranking. | Blind scoring record and ranked table. | GX-01 to GX-06, GX-12. |
| GX-14 | Write the decision record, obtain owner review and publish the selected grammar artifact. | DR-GRAMMAR-001 and grammar artifact under `spec/grammar/`. | GX-13. |

Order of execution: GX-09 and GX-10 in parallel, then GX-11, then GX-07, then GX-12, then GX-01 to GX-06 and GX-08 in parallel, then GX-13, then GX-14.

### 9.2 Estimated token and cost envelope

| Stage | Runs | Estimated tokens | Notes |
| --- | --- | --- | --- |
| Pilot (GX-11) | 288 | 1 to 2 million | Includes prompt calibration runs. |
| Main run (GX-12) | 6,912 (2 OpenRouter primary pins, no economy arm) | 15 to 30 million | Assumes 2,500 to 4,500 tokens per run including grammar reference, existing source and up to three average repair turns. The estimate predates the output cap removal in 0.0.4; the USD 30 hard stop covers the tail. |
| Repeat or repair reruns | up to 10 percent | 1 to 3 million | Reserved for harness defects or model version drift. |
| Conformance and ambiguity suites (GX-04) | no model calls | negligible | Local parser and verifier runs only. |

The project owner approved the budget for the whole Stage 0 run on 29 December 2026: the total estimated provider spend must stay below USD 10. The 40 million token total in the table is a reference estimate only. If the projection from the pilot is USD 10 or more, the run stops and the owner decides via GX-Q-02 before spending continues. Each run record stores provider usage, latency and a cost estimate from the provider usage fields. This USD 10 ceiling was superseded for the main run by the OpenRouter approval below (plan 0.0.4).

Owner decision of 29 December 2026 for pilot runs: the pilot pass is not subject to a cost ceiling, including pilots already running. The runtime cost guard (`experiments/grammar-v1/harness/cost_guard.py`) is lifted for pilots through the environment overrides `GX_PER_RUN_CAP_USD` / `GX_GLOBAL_STOP_USD` / `GX_GLOBAL_CEILING_USD`; `cost_estimate_usd` is still recorded and reported for every pilot run. The USD 10 ceiling applied to the main run until the owner answered GX-Q-02 again (see the OpenRouter approval below). The rates used in the harness until plan 0.0.3 (`experiments/grammar-v1/harness/model_client.py`) were a fixed conservative ceiling of USD 2 per million input tokens and USD 8 per million output tokens, not the actual per-model price; plan 0.0.4 replaces them with the real OpenRouter list prices below.

Owner approval of GX-Q-02 for the main run on OpenRouter, 29 December 2026 (owner directive section 11, 29 December 2026): the main run uses two OpenRouter primary pins with real list prices instead of the USD 2 / USD 8 ceiling: A `deepseek/deepseek-v4.1-flash-1214` at USD 0.015 per million input tokens and USD 0.06 per million output tokens, B `z-ai/glm-5.3-flash` at USD 0.075 per million input tokens and USD 0.25 per million output tokens (cache-read USD 0.0003 and USD 0.015 are recorded but not required for the estimate). The 6,912-run main run is projected at USD 5.17 (at the pilot A/B tokens per run) to USD 11.70 (at the economy pilot tokens per run), so the upper bound is USD 11.7. The hard stop is USD 30 (environment variable `GX_GLOBAL_STOP_USD=30`), about 2.5 times the upper bound, chosen by the tech lead so that one wasted side of the range cannot exhaust the budget before the main run ends. This USD 30 hard stop supersedes the USD 10 ceiling for the main run; pilot runs remain without a cost ceiling. The provider for the main run is OpenRouter, outside the Ark endpoint; approved by the project owner on 29 December 2026.

### 9.3 Artifact storage

All artifacts live under a versioned results directory, `experiments/grammar-v1/`, with content hashes recorded in a manifest:

- `manifest.json`: corpus, harness, model and environment versions.
- `grammars/`: candidate EBNF grammars, lexer allowlists and schema definitions.
- `tasks/`: task specifications, existing sources, verifier oracles and golden hashes.
- `prompts/`: prompt template version and generated grammar references.
- `raw/`: per-run JSONL records with prompts, outputs, diagnostics and token counts. Secrets and provider keys are never stored.
- `aggregates/`: metric tables, blind bundles, blind scoring records and unblinding map.
- `decision/`: DR-GRAMMAR-001 and owner approval notes.

Raw run records and the frozen corpus are retained in the experiment directory for reproducibility. Only the grammar artifact and the decision record are published to the repository specification tree.

### 9.4 Who runs the experiment

- Experiment owner: a maintainer responsible for the grammar experiment, harness, corpora and aggregation.
- Second reviewer: an independent maintainer for blind rubric scoring and overlap adjudication.
- Project owner: approves the plan, answers open items, approves the budget and signs the decision record.

### 9.5 Conclusion conditions

The experiment may conclude and issue a decision record only when all of the following hold:

- The corpus is frozen and all 96 tasks ran on all six candidates with both primary model configurations and the planned seeds and repeats.
- Harness failure rate is below 2 percent, and every failure is recorded with its cause.
- Every required metric in §4 is present for every candidate and task tier, unless the metric is recorded as `N/A — requires Stage A compiler`, in which case the decision record must state that the result covers syntax-surface metrics only and is not a final grammar selection; the semantic verification obligation carries to O-15.
- The ambiguity, malformed-input, positive, negative and round-trip conformance suites produce the recorded results for every candidate.
- Blind scoring is complete, overlap disagreements are adjudicated, and the unblinding map is frozen.
- Either a candidate clears the provisional rubric floor and is ranked first by end-to-end verified task cost, or the owner has been asked to decide through the open items in §11.

If no candidate meets the thresholds, the result is a documented no-decision with the gaps listed in the decision record, not an aesthetic selection.

## 10. Risks and mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Tokenizer dependence: keywords for a new language may split across token units, so ASCII-level token counts do not transfer. | Token cost rankings mislead. | Record tokenizer identity and version; report token counts from provider usage and a pinned tokenizer; include token-per-construct counts in GX-02. |
| Cold start: no candidate has prior model exposure, so in-context learning dominates. | Results measure reference quality, not syntax. | Run the zero-exposure arm on the pilot; keep the grammar reference identical in token budget across candidates; report both arms. |
| Contamination and benchmark staleness. | Scores drift or are inflated. | Use newly written tasks, freeze them by hash, exclude public benchmark items, and record corpus version for refresh rules. |
| Harness defects or inconsistent diagnostics across candidates. | False differences between candidates. | Pilot run, shared diagnostic schema and generator, unit tests on the harness, and a fixed diagnostic template list per candidate. |
| Budget overrun. | Run stops mid-way or favouring cheap candidates. | Pilot-based projection, per-run token caps, budget cap with owner checkpoint at GX-Q-02. |
| Model version drift during the run. | Pooled results mix versions. | Pin model identifiers and versions; record every run manifest; rerun affected cells instead of pooling. |
| Schema authoring path is unfamiliar to models. | Family 3 scores low for reasons unrelated to syntax. | Give C5 and C6 schema references of the same token budget; run the pilot before committing to the main run; report failure modes per family. |
| Grammar bias: a candidate grammar written loosely favours one family. | Selection is an artifact of grammar quality. | Independent grammar review before GX-09 closes; same feature coverage matrix for all six candidates; grammar review checklist attached to the manifest. |
| Punctuation allowlist not fully covered by the candidates. | L-05 remains partly open. | Explicit allowlist comparison in GX-04 and a punctuation subset table in the decision record. |
| Flash-class only: both primary pins in 0.0.4 are flash-class models, so there is no large general-purpose arm. | Evidence may not generalise to large general-purpose models. | Stated as a limitation in section 6.1 and in the decision record residual open items; any model upgrade starts a new series under section 6.1. |
| Pilot on the new pins waived: prompts and GX-Q-01 thresholds are kept from the Ark pilot and are not recalibrated on the OpenRouter pins. | Thresholds or prompts may fit the new families poorly. | Thresholds stay from the Ark pilot; every run records `finish_reason`, `api_retries`, `prompt_tokens` and `reasoning_tokens`; report any rise in length finishes or API errors in the decision record. |

## Open items for the project owner

- GX-Q-01: What pass thresholds and baseline should fix O-15 and AC-12 before the main run? The plan proposes the rubric floor of 70 out of 100 and rank-first on end-to-end verified task cost, with the numeric thresholds frozen after the pilot. - resolved 29 December 2026: thresholds freeze after the pilot; the rubric floor is 70 out of 100 with no zero dimension; candidates rank first by end-to-end verified task cost, as proposed.
- GX-Q-02: Is a 40 million token budget cap approved, and who authorises an increase if the pilot projects above it? - resolved 29 December 2026: the owner approved a provider cost ceiling of USD 10 for the whole Stage 0 run; any increase requires owner approval through GX-Q-02. The 40 million token total is a reference estimate only. Revised 29 December 2026 (plan 0.0.4): the owner approved the main run on OpenRouter with a projection of USD 5.2 to 11.7 and a hard stop of USD 30 (`GX_GLOBAL_STOP_USD=30`), which replaces the USD 10 ceiling for the main run.
- GX-Q-03: How many model families are required for a valid decision record: the two primary configurations proposed here, or more? - resolved 29 December 2026: two primary model families plus one economy configuration; additional models of the configured provider may be probed during GX-07. Revised 29 December 2026 (plan 0.0.4): the economy configuration arm C is removed from the main run, and the two primary configurations on OpenRouter are both flash-class models.
- GX-Q-04: Is the schema API authoring path (family 3, C5 and C6) required as a V1 product surface, or is it an experiment arm only that may be dropped after measurement? - resolved 29 December 2026: C5 and C6 are experiment arms; whether the schema API authoring path is a V1 requirement is decided from the measured results.
- GX-Q-05: Should the decision record be allowed to select a punctuation allowlist per task class, or must it fix a single global allowlist for V1? - resolved 29 December 2026: the decision record fixes a single global punctuation allowlist for V1; a per task class allowlist is not allowed.

## Revision history

| Version | Date | Change |
| --- | --- | --- |
| 0.0.1 | 29 December 2026 | Initial plan. |
| 0.0.2 | 29 December 2026 | Stage 0 syntax-only exception before the Stage A compiler exists (sections 4, 5, 7, 9.5); provider cost ceiling of USD 10 for Stage 0 (section 9.2); owner answers to the section 11 open items. |
| 0.0.3 | 29 December 2026 | Correct source attribution for the candidate variants (section 3); rewrite the per-tier task allocation as 12 write / 4 patch / 4 refactor / 4 diagnostic repair and mark it a plan-level choice (section 5); record the owner decision lifting the pilot cost ceiling with the harness pricing note (section 9.2); record the economy supplementary probe (section 6.3). |
| 0.0.4 | 29 December 2026 | Main run moves to two OpenRouter pins, `deepseek/deepseek-v4.1-flash-1214` and `z-ai/glm-5.3-flash`, both flash-class with real list prices (section 6.1); main run is 6,912 runs with the 864-run economy arm removed and the pilot on the new pins waived (section 6.3); output cap of 4,096 and the 32,768-token truncation budget removed, `reasoning.effort` low and `reasoning_tokens` recorded (section 6.5); request pacing of 0.1 s, exponential retry up to 7 times on HTTP 429 and 5xx with `api_retries`, harness version 0.2.0 (section 6.7); owner GX-Q-02 approval for the OpenRouter main run, projected USD 5.2 to 11.7, hard stop USD 30 (section 9.2); new risks for the flash-class pins and the waived pilot (section 10). |

