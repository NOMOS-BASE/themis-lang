# DR-LDS-O01 — Complete V1 source grammar and exact punctuation allowlist: candidate C2 `kw-record-delimited`

```text
Record ID: DR-LDS-O01
Decision ID: O-01
Owning specification: THEMIS-LANG-LDS-001 §3.2, §3.4, §18, §19.1
Status: DECIDED
Gate: GATE-00
Date: 2026-12-30
Approver: maintainer
Revisit condition: Reopen if semantic verification under O-15 (Stage D) does not confirm the provisional Stage 0 ranking, if the second reviewer or the project owner rejects the sensitivity caveat on the Efficiency score, if a large-model arm shows a different ranking, if a later grammar change is needed for an excluded V1 construct, or if the published grammar artifact under spec/grammar/ is changed.
```

## Decision

Status change: OPEN -> DECIDED for **O-01** (complete source grammar) and **L-05** (exact
punctuation allowlist). Both rows are closed by this single record because, as recorded in
the [open decisions plan](../plan/open-decisions.md), L-05 and O-01 are the same Stage 0
experiment and close together.

- **Selected grammar.** The V1 source grammar is candidate **C2 `kw-record-delimited`** of
  Family 1 (keyword-and-record oriented syntax with mandatory block delimiters), the top
  ranked candidate of the Stage 0 grammar experiment
  (`experiments/grammar-v1/runs/main/aggregates/ranking.md`, an experiment artifact
  outside this repository; plan §9.3). The selected
  grammar is published as the normative companion artifact `spec/grammar/` (Document ID
  `THEMIS-GRAMMAR-001`, version 0.0.22, language version Themis V1 supported subset):
  [themis-grammar-v1.md](../../spec/grammar/themis-grammar-v1.md) with
  [themis-grammar-v1.ebnf](../../spec/grammar/themis-grammar-v1.ebnf),
  [lexer-allowlist.json](../../spec/grammar/lexer-allowlist.json),
  [canonical-format.md](../../spec/grammar/canonical-format.md),
  [diagnostics.md](../../spec/grammar/diagnostics.md),
  [grammar-reference.md](../../spec/grammar/grammar-reference.md),
  [conformance.md](../../spec/grammar/conformance.md) and
  [conformance.json](../../spec/grammar/conformance.json).
- **Selected punctuation allowlist (L-05).** One global ASCII punctuation allowlist of 13
  tokens: `(`, `)`, `{`, `}`, `,`, `:`, `=`, `->`, `.`, `[`, `]`, `<`, `>`. The angle brackets
  `<` and `>` are accepted only in type position; brackets `[` and `]` are used for generic
  parameters. Operators are reserved words (`not`, `and`, `or`, `add`, `sub`, `mul`, `div`,
  `rem`, `eq`, `ne`, `lt`, `le`, `gt`, `ge`); there are no semicolons and no block brackets;
  every block header ends with `do` and every block closes with `end`. Any other ASCII
  punctuation character and every non-ASCII byte is rejected with a syntax diagnostic. The
  allowlist is fixed globally for V1 as required by the owner answer to GX-Q-05
  ([grammar experiment plan](../plan/grammar-experiment-plan.md) §11).
- **Selection status is provisional (Stage 0 syntax-only).** The Stage 0 run measured
  syntax-surface metrics only. The grammar decision is recorded with the conclusion
  conditions of
  [grammar experiment plan](../plan/grammar-experiment-plan.md) §9.5: the decision covers
  syntax-surface metrics only and is not a final grammar selection; the semantic verification
  obligation carries to O-15 (Stage D). O-15 remains OPEN.
- **Decision values fixed.** Grammar = C2 `kw-record-delimited`; punctuation allowlist = the
  13-token set above; canonical form, diagnostic template set, grammar reference and
  conformance suites of `spec/grammar/` are the published artifact. Leading and trailing
  detail of the grammar (71 keywords, 18 reserved excluded-V1 words, 18 syntax diagnostic
  templates) is recorded in the artifact.

The owning specification [THEMIS-LANG-LDS-001 §§3.2, 3.4, 18, 19.1, 20](../../spec/language/themis-language-design-spec.md),
[THEMIS-ARCH-LANG-001 §3.1](../../spec/architecture/themis-architecture-spec.md),
[THEMIS-VERSION-001 §0, §4, §10](../../spec/compatibility/versioning-policy.md),
the [Documentation Index](../../spec/documentation-index.md) §1.1, §3 and §7, the
[open decisions plan](../plan/open-decisions.md) row O-01, row L-05 and its count tables,
and the published artifact `spec/grammar/` are updated in the same change record.

## Alternatives

- **A1 — C1 `kw-record-plain` (Family 1).** Trade-off: smallest textual allowlist (9
  tokens) and the lowest syntax-proxy cost per verified task (USD 0.010295, 1.0351x of the
  best), but first-pass parse rate 0.493 lower than C2, rubric total 62.50 out of 100 below
  the floor 70, and a zero Verified correctness dimension. Rejected because it fails the
  rubric floor and carries a zero dimension.
- **A2 — C2 `kw-record-delimited` (Family 1).** Trade-off: allowlist of 13 tokens (four
  more than C1) for mandatory `do`/`end` delimiters and `[ ]`/`< >` in type positions; rubric
  total 72.50 out of 100 (floor 70, margin 2.50), no zero dimension, first-pass parse rate
  0.549, syntax-proxy cost per verified task USD 0.010656 (rank 1 after tie-break). Selected.
- **A3 — C3 `compact-braces` (Family 2).** Trade-off: low token count, but the largest
  textual allowlist (27 tokens), rubric total 61.25 out of 100 below the floor and a 31.0
  percent higher syntax-proxy cost. Rejected because it fails the rubric floor.
- **A4 — C4 `compact-prefix` (Family 2).** Trade-off: a single parenthesised form per
  construct, but allowlist of 23 tokens; rubric total 51.25 out of 100, zero Verified
  correctness dimension and the second highest cost per verified task (USD 0.019317).
  Rejected because it fails the rubric floor with a zero dimension.
- **A5 — C5 `schema-api-ast` (Family 3).** Trade-off: schema-first authoring with canonical
  serialization; rubric total 40.00 out of 100 with zero Verified correctness and zero
  Efficiency dimensions, 1,915 core definition lines and 2.7093x the headline cost. Rejected
  because it fails the rubric floor and costs 2.71 times the selected candidate per verified
  task. Family 3 is experiment-only and not a required V1 product surface.
- **A6 — C6 `schema-api-dsl` (Family 3).** Trade-off: JSON-shaped structured authoring; rubric
  total 40.00 out of 100 with zero dimensions, 2,593 core definition lines and 2.7194x the
  headline cost. Rejected for the same reasons as C5.
- **A7 — Record a documented no-decision because the strict quartile reading of the
  Efficiency score gives C2 68.75 out of 100.** Trade-off: avoids a provisional selection on
  syntax-only evidence, but the recorded ranking verdict is DECISION with C2 clearing the
  floor at 72.50, and a no-decision would leave L-05 and O-01 open with no grammar artifact
  to start Stage A. Rejected as the primary outcome; the sensitivity caveat is kept in
  Residual open items for the second reviewer and the project owner.

## Test corpus

- **Corpus.** Frozen 96-task corpus at `experiments/grammar-v1/tasks/full/`, content hash
  `36443791535e75424e6c7390a8cc895c56c7a884f9771972ecbec47d9b71d55c` (sha256 over sorted
  lines `<file_sha256>  <basename>\n`), frozen at 2026-12-29T20:04:54Z, recorded at
  `experiments/grammar-v1/tasks/full/manifest.json` (experiment directory outside this
  repository).
- **Tiers and classes.** Four tiers T1 to T4, 24 tasks per tier, each tier split 12 write,
  4 patch, 4 refactor and 4 diagnostic repair (quota in the task manifest), for 96 tasks
  total. Selection criteria, golden and oracle provenance are fixed by the
  [grammar experiment plan](../plan/grammar-experiment-plan.md) §5; the Stage 0 syntax-only
  oracle uses parse success, canonical round-trip equality, structural assertions, static
  patch locality and static regression.
- **Conformance suites.** The published suite definitions and C2 results are in
  [conformance.md](../../spec/grammar/conformance.md) and
  [conformance.json](../../spec/grammar/conformance.json): `GX-CON-POS-01` positive
  (120/120 module inputs parsed), `GX-CON-NEG-01` negative and malformed (96/96 malformed
  rejected; 16/16 seeded-defect tasks rejected; 7/7 rejection cases), `GX-CON-AMB-01`
  ambiguity (2 Earley store/cas probes clean, LALR clean), `GX-CON-RT-01` round-trip
  (120/120, canonical match 120/120, hash match 96/96 tasks) and `GX-CON-CAN-01` canonical
  determinism (120/120).
- **Stage 0 local conformance source.** `experiments/grammar-v1/runs/main/aggregates/conformance_local.json`
  and `punctuation_allowlist.json` (no model calls, no network); grammar checker
  `experiments/grammar-v1/tools/check_grammars.py`.

## Agent task benchmark

- **Models and versions.** Two primary configurations served through OpenRouter
  (`https://openrouter.ai/api/v1`), both flash-class: A `deepseek/deepseek-v4.1-flash-1214`
  (family deepseek, max output 393,216), B `z-ai/glm-5.3-flash` (family z-ai, max output
  943,718). No large general-purpose arm. Recorded at
  `experiments/grammar-v1/runs/main/main_manifest.json` (experiment directory outside this
  repository).
- **Protocol.** Prompt template sha256 `013ac4e4a806ec0065ad7d709fac39ebdc501533ca78c1f88e9c21f80a8fec35`;
  harness version 0.2.0; seeds 101, 202, 303; repeats 0 and 1; generation dropped from the
  main run; temperature 0, reasoning effort low; no output cap (max_tokens at the model
  ceiling); request pacing 0.1 s and exponential retry up to 7 times; repair turn cap 5;
  6,912 matrix cells (96 tasks x 6 candidates x 2 configs x 3 seeds x 2 repeats), 6,912
  runs completed.
- **Blind scoring.** Blind labels B1 to B6 in `blind_bundle/`, unblinded after the rubric
  scores were frozen with `unblind_map.json`; single reviewer (qa); second reviewer and
  15 percent overlap adjudication pending.
- **Aggregate table for all candidates** (from the experiment-directory aggregates
  `experiments/grammar-v1/runs/main/aggregates/ranking.md`,
  `experiments/grammar-v1/runs/main/aggregates/rubric.md` and
  `experiments/grammar-v1/runs/main/aggregates/metrics.md`):

| Rank | Candidate | Syntax-proxy cost per verified task USD | First-pass parse | Verified rate | Repair mean | Rubric total 0..100 | Floor 70 | Core definition lines | Allowlist tokens |
|---:|---|---:|---:|---:|---:|---:|---|---:|---:|
| 1 | C2 | 0.010656 | 0.549 | 0.493 | 2.16 | 72.50 | yes | 346 | 13 |
| 2 | C1 | 0.010295 | 0.493 | 0.494 | 2.20 | 62.50 | no | 345 | 9 |
| 3 | C3 | 0.013487 | 0.519 | 0.450 | 2.34 | 61.25 | no | 341 | 27 |
| 4 | C4 | 0.019317 | 0.477 | 0.339 | 2.84 | 51.25 | no | 349 | 23 |
| 5 | C5 | 0.027893 | 0.487 | 0.462 | 2.20 | 40.00 | no | 1915 | 7 |
| 6 | C6 | 0.027997 | 0.466 | 0.450 | 2.09 | 40.00 | no | 2593 | 7 |

- **Metric note.** Plan §4 end-to-end verified task cost is N/A — requires Stage A compiler;
  the Stage 0 headline is the syntax-proxy cost per verified task (total cost USD divided by
  verified count, failures count the full budget). Rubric scores: C2 D1 1, D2 3, D3 3, D4 4,
  D5 4, D6 4, D7 3; no dimension at 0.

## Implementation cost

- **Measured definition lines from GX-08** (`implementation_cost.json`, candidate C2):
  EBNF grammar 209 lines / 7,456 bytes; lexer allowlist 61 lines / 3,884 bytes; canonical
  serializer spec 76 lines / 4,155 bytes; diagnostics file 103 lines / 9,208 bytes; grammar
  reference 36 lines / 2,416 bytes. Core definition lines 346; extended definition lines
  485.
- **Parser.** One LALR-parseable EBNF grammar of 209 lines plus a 61-line declarative lexer
  allowlist; no special-case handling and no schema validator is needed for the textual
  grammar.
- **Compiler and verifier.** No compiler or verifier change in Stage 0; both remain Stage A
  deliverables. Person-day estimates are not recorded by GX-08; the measured line counts
  above are the recorded evidence and no person-day figure is claimed here.
- **Schema API path.** Family 3 (C5, C6) authoring through a typed schema API or a JSON-shaped
  document is experiment-only and is not required in the V1 product; the selected C2 is a
  textual grammar.

## Correctness and safety analysis

- **Type of evidence.** Test observation, not a proof. Scope: Stage 0 syntax-surface checks
  on the 96-task corpus and the local conformance harness for candidate C2, under the two
  flash-class model configurations A and B.
- **Determinism and ambiguity.** LALR conflict check clean; Earley ambiguity probes for the
  store and cas operand forms clean (2 probes, no `_ambig`); grammar checker line
  `OK C2: 71 keywords, 13 punctuation, 18 templates, ref 2416 bytes, 4 samples passed, 7
  rejections confirmed, earley+lalr clean`. Every valid input has one parse.
- **Malformed input rejection.** 96 of 96 malformed mutation inputs rejected with a
  structured diagnostic; 16 of 16 diagnostic-repair tasks have the seeded defect rejected
  (16 of 20 module pairs, because the T4 lib module is a valid baseline); 7 of 7 rejection
  cases confirmed. No silent recovery or normalisation.
- **Canonical serialization and round-trip.** 120 of 120 module inputs round-trip; canonical
  match 120 of 120; canonical hash match 96 of 96 tasks; canonical text is ASCII-only, uses
  LF and ends with one LF. The TIR identity and TIR hash round-trip part of the canonical
  check is N/A — requires Stage A compiler and is deferred to Stage A and O-15.
- **Failure modes observed in the Stage 0 runs.** Large T4 write tasks fail first-pass parse
  often for C2 (T4 write first-pass parse 0.000-0.014); repair turns are used heavily on
  write tasks; length finishes occur after the output cap removal; one cell was aborted and
  one cell stopped at provider error code 402; both verified=false and count in the failure
  budget. Static patch locality and static regression are syntax-level proxies only.
- **Limits.** Evidence covers two flash-class model pins only and task tiers T1 to T4; it
  does not cover a large general-purpose model, semantic verification, behavioural
  regression or a second independent reviewer. The selection is provisional on Stage 0
  syntax-surface metrics.

## Evidence and conformance test IDs

The experiment artifacts cited below are files of the experiment directory
`experiments/grammar-v1/`, which is outside this repository: raw run records and the frozen
corpus are retained in the experiment directory (plan §9.3 Artifact storage); only the
grammar artifact and this decision record are published to the repository specification
tree. They are therefore listed as plain paths, not repository links. The repository-tracked
evidence is the published `spec/grammar/` artifact and the related decision records.

- **Frozen results bundle (experiment directory, outside this repository).** Ranking
  `experiments/grammar-v1/runs/main/aggregates/ranking.md` (sha256
  `b591a2dbb1108d5408ca059c9bdaab4c7a6b8d6ab0539469b057dcc7ef3f4c56`), rubric
  `experiments/grammar-v1/runs/main/aggregates/rubric.md`, metrics
  `experiments/grammar-v1/runs/main/aggregates/metrics.md`, limitations
  `experiments/grammar-v1/runs/main/aggregates/limitations.md`,
  implementation cost
  `experiments/grammar-v1/runs/main/aggregates/implementation_cost.json`,
  punctuation allowlist
  `experiments/grammar-v1/runs/main/aggregates/punctuation_allowlist.md`,
  local conformance
  `experiments/grammar-v1/runs/main/aggregates/conformance_local.json`,
  blind bundle `experiments/grammar-v1/runs/main/aggregates/blind_bundle/README.md`
  and `experiments/grammar-v1/runs/main/aggregates/unblind_map.json`.
- **Run and task manifests (experiment directory, outside this repository).**
  `experiments/grammar-v1/runs/main/main_manifest.json`
  (harness 0.2.0, 6,912 cells) and
  `experiments/grammar-v1/tasks/full/manifest.json`
  (corpus content hash above).
- **Published artifact (tracked repository evidence).** `spec/grammar/` files listed in the
  Decision section, Document ID `THEMIS-GRAMMAR-001`, version 0.0.22,
  language-version compatibility statement in
  [themis-grammar-v1.md](../../spec/grammar/themis-grammar-v1.md) §1.
- **Conformance test IDs.** `GX-CON-POS-01`, `GX-CON-NEG-01`, `GX-CON-AMB-01`,
  `GX-CON-RT-01`, `GX-CON-CAN-01`; results in
  [conformance.json](../../spec/grammar/conformance.json).
- **Related decision records.** [DR-LDS-O14](DR-LDS-O14.md) (V1 supported subset),
  [DR-LDS-D12](DR-LDS-D12.md) (diagnostics schema).

## Decision and tie-break

- **Selected candidate:** C2 `kw-record-delimited`, rank 1.
- **Margin and tie-break.** C2 and C1 cost gap is 3.505 percent, below the 5 percent band of
  plan §6.6, so the order is decided by tie-break rule 2 (higher first-pass parse rate):
  C2 0.549479 against C1 0.493056, winner C2. Tie-break rule 1 (higher first-pass semantic
  verification rate) is N/A — requires Stage A compiler in Stage 0 and is skipped. The
  headline cost gap between rank 1 and rank 2 is -3.39 percent (C2 USD 0.010656 against C1
  USD 0.010295); the order is decided by the tie-break and not by headline cost.
- **Rubric floor.** C2 rubric total 72.50 out of 100 clears the floor 70 by 2.50 points with
  no dimension at 0 (provisional threshold from GX-Q-01, frozen after the pilot).
- **Owner approval reference.** Owner answers GX-Q-01 (rubric floor 70, no zero dimension,
  rank first by headline cost) and GX-Q-05 (single global punctuation allowlist for V1) in
  [grammar experiment plan](../plan/grammar-experiment-plan.md) §11, 29 December 2026;
  main-run budget and model approval GX-Q-02 for the OpenRouter main run in plan 0.0.4.
- **Approver role:** `maintainer`.

## Residual open items

- **O-15 remains OPEN.** First-pass semantic verification rate, behavioural regression,
  semantic verification cost and end-to-end verified task cost are N/A — requires Stage A
  compiler. The semantic verification obligation for final grammar acceptance carries to
  O-15 (Stage D). The selection recorded here is provisional Stage 0 syntax-only.
- **Rubric sensitivity caveat — adjudicated by the second reviewer.** C2 Efficiency 4 was
  awarded as the top-two cost group (rank <= 2, ratio <= 1.25) for n = 6 where a quartile is
  1.5 candidates; under a strict rank-1-only quartile reading C2 would score 68.75 and the
  verdict would be no-decision. The second reviewer (profile `docs`, 30 December 2026) scored
  the six blind candidates independently, froze `second_review_scores.json` with sha256
  `d433e0142227653aaa96fe80c3bf514432c7b039e43f8665908dbf87448be7f6` before unblinding, and
  found 0 of 42 dimension cells and 0 of 6 totals different from the first reviewer. The
  reviewer accepted the top-two operationalisation (rank <= 2 of 6 and ratio <= 1.25 to best)
  because the n = 6 quartile boundary is rank 2 and the 3.5 percent cost gap is within the
  5 percent tie-break band, rejected strict rank-1 as sensitivity, and returned
  `VERDICT: CONFIRM C2` (72.50, floor met, rank 1). Evidence: plain paths
  `experiments/grammar-v1/runs/main/aggregates/second_review.md` and
  `experiments/grammar-v1/runs/main/aggregates/second_review_scores.json` (experiment
  directory outside this repository). Overlap was 6 of 6 blind labels (100 percent), a
  superset of the 15 percent sample described by plan §6.4.
- **Review coverage.** The second reviewer (profile `docs`) completed the independent blind
  re-score on 30 December 2026: 6 of 6 blind labels, 0 of 42 dimension cells different from
  the first reviewer, 0 of 6 totals different, verdict CONFIRM C2. Recorded limits: a single
  second reviewer, not fully blind because `rubric.md` and `metrics.md` carried the unblinded
  QA table and candidate names, Stage 0 syntax-only evidence, and 100 percent overlap rather
  than a 15 percent sample. Blind control remains procedural, and a third independent reviewer
  is not recorded.
- **Model coverage.** Two flash-class OpenRouter pins only; no large general-purpose arm; the
  economy configuration C arm did not run in the main run (the pilot-c economy probe on Ark
  is supplementary evidence and is not pooled); the pilot on the new pins was waived and the
  thresholds come from the historical Ark pilot.
- **Open language decisions.** O-02 (canonical identifier naming policy) and O-03 (text
  literal escape form) were OPEN when this record was written and are DECIDED by
  [DR-LDS-O02](DR-LDS-O02.md) and [DR-LDS-O03](DR-LDS-O03.md), which refine the `IDENT` and
  `STRING` terminals of the published artifact without changing the selected grammar family,
  the 13-token punctuation allowlist, the ranking or the selection. O-15 remains OPEN.
- **Conformance suite placement.** The `tests/grammar/` suites required by AC-01 are
  implemented in Stage A; the Stage 0 conformance results are external experiment fixtures
  under `experiments/grammar-v1/`.

## Limitations

- Two flash-class OpenRouter pins only (`deepseek/deepseek-v4.1-flash-1214` and
  `z-ai/glm-5.3-flash`); no large general-purpose arm (§6.1 of the plan).
- Economy configuration C (`deepseek-v4-1-flash-economy-261214` on Ark) is not in the main
  run; the pilot-c economy probe is supplementary evidence only and is not pooled.
- Pilot on the new OpenRouter pins was waived by the owner; prompts and GX-Q-01 thresholds
  are calibrated on the historical Ark pilot and are not recalibrated here.
- Stage 0 is syntax-only: no Stage A compiler. First-pass semantic verification rate,
  behavioural regression, semantic verification cost and end-to-end verified task cost are
  N/A — requires Stage A compiler; syntax proxies are used and provisional, and the semantic
  verification obligation carries to O-15 / Stage D.
- Output is not capped: `max_tokens` is the model ceiling (A 393,216, B 943,718; length turns
  still occur and are reported). Request pacing is 0.1 s and retries are up to 7 times on
  HTTP 429, 5xx and timeout.
- Single reviewer (qa) produced the aggregation and rubric scores, the same worker built the
  blind bundle and the mapping, and one second reviewer (profile `docs`) re-scored all six
  blind labels on 30 December 2026 with 0 of 42 dimension cells different; the second review
  was not fully blind because `rubric.md` and `metrics.md` carried the unblinded QA table and
  candidate names, overlap was 100 percent rather than 15 percent, and no third reviewer is
  recorded.
- Static patch locality and static regression are syntax-level proxies on patch and refactor
  runs; behavioural test regression is not available in Stage 0.
- Metrics cover 96 tasks x 6 candidates x 2 configs x 3 seeds x 2 repeats = 6,912 cells; one
  cell was aborted and one cell stopped at provider error code 402; both verified=false and
  count in the failure budget. Run records and run details are joined by the 5-tuple key
  (line order differs on 52 rows); the turn-level retry sum is used (one cell mismatch).
- `main_manifest.json` cost_guard numeric fields are authoritative (per-run cap USD 100,000,
  global stop and ceiling USD 54, total cost USD 55.79132524); the manifest note text and
  summary Limits text still show an older USD 30 stop and USD 0.50 per-run cap.
- T4 tasks were truncated by `finish_reason=length` in the pilot under the old 4,096 output
  cap; the main run removed the cap.

## Blocked acceptance criteria

- Blocked by this decision: AC-01 (grammar deterministic with conformance tests) and AC-12
  (agent benchmark pass thresholds) and any acceptance criterion that depends on the
  grammar. AC-01 is unblocked for the published artifact and grammar determinism evidence;
  the tracked `tests/grammar/` suites remain Stage A work. AC-12 thresholds remain OPEN under
  O-15.
- L-05 and O-01 are closed; O-02 and O-03 are closed by records [DR-LDS-O02](DR-LDS-O02.md)
  and [DR-LDS-O03](DR-LDS-O03.md); O-15 remains OPEN.

## Owner approval

- Approver role: `maintainer`, recorded as `Approver: maintainer` in the header above. The
  project owner keeps the override and decides any change to a DECIDED value, a scope change,
  the 1.0.0 approval and legal matters ([DR-IDX-D27](DR-IDX-D27.md)).
- Owner answers referenced: GX-Q-01 (provisional rubric floor 70 and no zero dimension,
  frozen after the pilot), GX-Q-05 (single global punctuation allowlist for V1), and GX-Q-02
  (main run on OpenRouter with the approved pins), all recorded in
  [grammar experiment plan](../plan/grammar-experiment-plan.md) §11.

## Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 30 December 2026 | Initial record: closes O-01 and L-05 with the provisional Stage 0 selection of candidate C2 `kw-record-delimited` and the 13-token punctuation allowlist; publishes the grammar artifact under `spec/grammar/`. | DR-LDS-O01 |
| 0.0.2 | 30 December 2026 | Evidence links for experiment artifacts corrected: paths stay as untracked experiment-directory references (plan §9.2); tracked spec/grammar and DR evidence unchanged. | DR-LDS-O01 |
| 0.0.3 | 30 December 2026 | Second reviewer result recorded (verdict CONFIRM C2; 0/42 cells different; Efficiency top-two operationalisation accepted; overlap 100 percent); pending review lines removed; artifact refinement interpretation recorded: the 0.0.23 publication refines the `IDENT` and `STRING` terminals by DR-LDS-O02 and DR-LDS-O03 without changing the grammar family, the 13-token allowlist, the ranking or the selection, so this revisit condition is not triggered and O-01 stays DECIDED; Decision, numbers and selection unchanged. | DR-LDS-O01 |
