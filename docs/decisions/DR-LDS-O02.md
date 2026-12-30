# DR-LDS-O02 — Canonical identifier naming policy: flat lower_snake_case for every identifier

```text
Record ID: DR-LDS-O02
Decision ID: O-02
Owning specification: THEMIS-LANG-LDS-001 §3.2, §3.3, §19.1
Status: DECIDED
Gate: GATE-00
Date: 2026-12-30
Approver: maintainer
Revisit condition: Reopen if Stage A parser or name-resolution evidence shows that the flat lower_snake_case policy raises first-pass parse or repair failure on the O-15 corpus, if a semantic verification study under O-15 shows a kind-based spelling (PascalCase types, lower_snake_case values) materially lowers end-to-end verified task cost, if a later grammar change reopens O-01, or if the published grammar artifact under spec/grammar/ changes the IDENT terminal or this policy.
```

## Decision

Status change: OPEN -> DECIDED for **O-02** (canonical identifier naming policy).

- **Policy.** Canonical V1 source writes every identifier in `lower_snake_case`
  (`N1_flat_snake`), for every identifier kind: module, function, field, parameter, local,
  variant, capability, record, enum, trait, generic parameter and const. The canonical
  spelling is lowercase ASCII letters and digits with single underscores between words,
  starting with a lowercase letter, regex `[a-z][a-z0-9]*(_[a-z0-9]+)*`.
- **Scope: Stage A lexer and parser.** The lexical `IDENT` terminal keeps the case-sensitive
  regex `[A-Za-z][A-Za-z0-9_]*` with the keyword and reserved excluded word exclusions; the
  naming policy does not narrow the lexical terminal, so existing source still parses and
  the change is additive in the canonical form. The policy is fixed for canonical source and
  is recorded in `spec/grammar/lexer-allowlist.json` (`identifier_naming_policy`), in
  [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) §4 and in
  [canonical-format.md](../../spec/grammar/canonical-format.md) §3. A spelled name that would
  equal a keyword or a reserved excluded word is suffixed until it is a legal `IDENT` in the
  canonical form. Name-resolution enforcement and its diagnostic in Stage A are implementation
  work; this record fixes the policy value.
- **Fallback.** If later evidence rejects the flat policy, the fallback is `N2_kind_case`
  (PascalCase types, lower_snake_case values), not `N3` or `N4`.
- **Values fixed.** Identifier style = flat `lower_snake_case` for all kinds; lexical `IDENT`
  terminal unchanged; the 71 keywords, 18 reserved excluded words, 13-token punctuation
  allowlist, selected grammar candidate C2 `kw-record-delimited` and the grammar ranking and
  selection of [DR-LDS-O01](DR-LDS-O01.md) are unchanged.

The owning specification [THEMIS-LANG-LDS-001 §3.2, §3.3, §19.1](../../spec/language/themis-language-design-spec.md),
the [Documentation Index](../../spec/documentation-index.md) §3 row O-02 and §7, the
[open decisions plan](../plan/open-decisions.md) row O-02 and its count tables, and the
grammar artifact under `spec/grammar/` are updated in the same change record.

## Alternatives

- **A1 — `N1_flat_snake` (one scheme for every kind).** Trade-off: shortest rule, matches the
  existing frozen corpus spelling and avoids a type/value case boundary; measured rename
  diff 594 changed tokens of 44,499 (0.013349, lowest of the four policies) and program
  prompt cost 45,683 tokens (+2.52 percent against the cheapest policy). Selected.
- **A2 — `N2_kind_case` (PascalCase types, lower_snake_case values).** Trade-off:
  Rust/Go-style type/value distinction with a strong model prior, but rename diff 617 of
  44,527 (0.013857, +0.000508 absolute against `N1_flat_snake`) and 28 more program tokens
  (45,711); two spelling rules to keep consistent across renames. Rejected as primary;
  retained as fallback.
- **A3 — `N3_kind_case_const_caps` (kind case plus SCREAMING_SNAKE_CASE constants).** Trade-off:
  marks constants visually, but the highest program prompt cost of the four policies
  (46,017 tokens, 295 more than `N4`, 334 more than `N1`) and rename diff 617 of 44,833
  (0.013762). Rejected for higher cost and a third case scheme.
- **A4 — `N4_kind_case_lower_camel` (PascalCase types, lowerCamelCase values).** Trade-off:
  lowest program prompt cost (44,558 tokens, 1,125 fewer than `N1`; identifier list 6,021
  against 6,862), but the highest rename diff (617 of 43,374 = 0.014225) and a JS/Java prior
  weaker for a Rust-like systems surface. Rejected for the worst rename stability and a
  second case scheme.
- **A5 — Kind-prefixed names (`type_booking`, `fn_fee`) or no policy (free casing).** Trade-off:
  kind prefixes are redundant and increase token cost and rename churn; no policy gives up
  deterministic canonical diff and repair stability. Rejected without measurement.
- **A6 — Kebab-case, dotted or Unicode identifiers.** Rejected because `-` is only part of
  `->`, `.` is field access and non-ASCII is rejected by L-03; the grammar forbids them.

## Test corpus

- **Benchmark sample.** All 32 patch and refactor golden programs of the frozen 96-task
  corpus (`experiments/grammar-v1/tasks/full/T*-P*.json` and `T*-R*.json`, 8 per tier T1 to
  T4; experiment directory outside this repository). Corpus content hash
  `36443791535e75424e6c7390a8cc895c56c7a884f9771972ecbec47d9b71d55c` is recorded by
  [DR-LDS-O01](DR-LDS-O01.md).
- **Transformation and validation.** Each golden C1 program was transformed to the candidate
  policy, parsed and canonical-round-trip validated with the local C1 harness; every
  transformed text passed validation (0 failures). For the rename check the most frequent
  declared type identifier (else the function, else the module) was renamed by appending the
  word `v2` under the same policy, and the before and after texts were re-validated.
- **Conformance fixtures.** `GX-CON-ID-01` (identifier naming policy fixture: canonical names
  accepted by the policy regex and non-canonical spellings flagged; lexical `IDENT` still
  accepts the full `[A-Za-z][A-Za-z0-9_]*` regex), recorded in
  [conformance.md](../../spec/grammar/conformance.md) §3 and
  [conformance.json](../../spec/grammar/conformance.json) `revision_0_0_23_check`. The Stage A
  `tests/grammar/` suite remains to be implemented.
- **Fixtures for this record.** 6 canonical names and 7 non-canonical names in the local
  revision check (30 December 2026): 6 of 6 canonical names accepted by
  `[a-z][a-z0-9]*(_[a-z0-9]+)*`, 7 of 7 non-canonical names flagged, lexical `IDENT` accepted
  8 of 8 test names including 2 non-canonical spellings.

## Agent task benchmark

- **Model and protocol.** OpenRouter `deepseek/deepseek-v4.1-flash-1214`, `max_tokens=1`,
  temperature 0, provider `usage.prompt_tokens`; 4 identifier-list prompts plus 32 program
  prompts per policy = 132 of the 136 API calls of the O-02/O-03 experiment (the other 4 calls
  belong to O-03); no failed call; total experiment cost estimate USD 0.00629435 across both
  decisions. Raw call log `experiments/grammar-v1/o02-o03/api_log.jsonl` (experiment
  directory, outside this repository).
- **Token cost** (prompt tokens; identifier list / program total / program mean / program
  chars / DeepSeek-V3 tokenizer proxy):

| Policy | Identifier list | Program total | Program mean | Program chars | DeepSeek-V3 proxy |
|---|---:|---:|---:|---:|---:|
| N1_flat_snake | 6,862 | 45,683 | 1,427.594 | 130,443 | 44,723 |
| N2_kind_case | 6,855 | 45,711 | 1,428.469 | 129,980 | 44,751 |
| N3_kind_case_const_caps | 6,904 | 46,017 | 1,438.031 | 129,980 | 45,057 |
| N4_kind_case_lower_camel | 6,021 | 44,558 | 1,392.438 | 127,532 | 43,598 |

- **Rename stability in canonical diff** (32 tasks; difflib matching blocks on the DeepSeek-V3
  tokenizer proxy; lexical `canonical_tokens` is policy-invariant at 594/30,934 = 0.019202):

| Policy | Total tokens | Changed tokens | Changed / total | Mean per-task ratio |
|---|---:|---:|---:|---:|
| N1_flat_snake | 44,499 | 594 | 0.013349 | 0.034728 |
| N2_kind_case | 44,527 | 617 | 0.013857 | 0.036026 |
| N3_kind_case_const_caps | 44,833 | 617 | 0.013762 | 0.035808 |
| N4_kind_case_lower_camel | 43,374 | 617 | 0.014225 | 0.036475 |

- **Outcome.** `N1_flat_snake` has the lowest measured rename diff (0.013349); its program
  prompt cost is 2.52 percent above the cheapest policy (N4, 44,558 tokens against 45,683).
  No threshold is fixed here; the AC-12 metric set and pass thresholds remain OPEN under
  O-15.

## Implementation cost

- **Parser.** No parser change beyond recording the policy in the lexer allowlist and the
  canonical-format rules: the `IDENT` terminal regex and the keyword exclusion list are
  unchanged. Name-resolution check in Stage A is one regular-expression check per declared
  identifier (rule `[a-z][a-z0-9]*(_[a-z0-9]+)*`); estimated low, no measured line count yet.
- **Compiler.** No type-checker or lowering change: identifiers remain labels and lookup keys,
  and stable symbol IDs (not names) remain the semantic identity. Estimated low.
- **Verifier.** No verifier change: TIR carries symbol identities and identifier spellings as
  data; no obligation depends on the naming policy. Cost is zero.
- **Existing conformance suites.** The revision check adds one identifier fixture row to the
  local check and one fixture set `GX-CON-ID-01`; the Stage 0 120/120 positive and 96/96
  malformed results are unchanged by the policy because the lexical terminal is unchanged.
  Person-day estimates are not recorded; no person-day figure is claimed.

## Correctness and safety analysis

- **Type of evidence.** Test observation (measurement) plus static argument for the policy
  rule; not a proof.
- **Scope.** ASCII identifiers in the V1 supported subset at Stage A lexer and parser scope,
  measured on the 32 patch/refactor golden programs; semantic verification under O-15 is not
  covered. Assumptions: the frozen corpus and the grammar candidate C2 `kw-record-delimited`
  of [DR-LDS-O01](DR-LDS-O01.md) are in force; the tokenizer proxy is same-family as the
  pinned model; the policy is applied to canonical source only and not enforced by the lexer.
- **Observation.** All 32 transformed and all 32 renamed texts parsed and canonical
  round-tripped with 0 validation failures. `N1_flat_snake` has the lowest rename diff and is
  within 2.52 percent of the cheapest prompt cost; the policy regex accepts every canonical
  spelling of the fixture set and rejects the 7 non-canonical spellings; the lexical `IDENT`
  terminal accepts all 8 test spellings, so existing source keeps parsing.
- **Safety property.** The policy never renames identifiers silently (the canonical printer
  preserves token spelling), never weakens keyword or reserved-word exclusion, and uses no
  punctuation outside the 13-token allowlist (underscore is a word character inside `IDENT`,
  not a punctuation token). A name that spells a keyword or reserved excluded word is
  suffixed, not accepted as an identifier.
- **Failure mode controlled.** Divergent casing conventions between generated declarations
  and renamed references, which inflate token-level diffs and obscure semantic diffs, and
  accidental collision with a keyword or reserved excluded word.

## Evidence and conformance test IDs

The experiment artifacts cited below are files of the experiment directory
`experiments/grammar-v1/`, which is outside this repository; they are listed as plain paths,
not repository links (plan §9.2, plan §9.3 Artifact storage). The repository-tracked evidence
is the published `spec/grammar/` artifact and the related decision records.

- **Experiment results (experiment directory, outside this repository).**
  `experiments/grammar-v1/o02-o03/results.md`,
  `experiments/grammar-v1/o02-o03/results.json`,
  `experiments/grammar-v1/o02-o03/design.md`,
  `experiments/grammar-v1/o02-o03/measure.py`,
  `experiments/grammar-v1/o02-o03/verify.py` and
  `experiments/grammar-v1/o02-o03/api_log.jsonl` (136 calls, no key or secret stored).
  Independent QA verification `verify.py` passed for the record (corpus 1,172 unique strings,
  10 categories, 136 API calls, independent round-trip reimplementation, no key leak).
- **Frozen corpus (experiment directory, outside this repository).**
  `experiments/grammar-v1/tasks/full/manifest.json` and the task files under
  `experiments/grammar-v1/tasks/full/`.
- **Published artifact (tracked repository evidence).**
  [lexer-allowlist.json](../../spec/grammar/lexer-allowlist.json),
  [themis-grammar-v1.md](../../spec/grammar/themis-grammar-v1.md) §4,
  [themis-grammar-v1.ebnf](../../spec/grammar/themis-grammar-v1.ebnf),
  [canonical-format.md](../../spec/grammar/canonical-format.md) §3,
  [grammar-reference.md](../../spec/grammar/grammar-reference.md),
  [conformance.md](../../spec/grammar/conformance.md) §3 and
  [conformance.json](../../spec/grammar/conformance.json), Document ID `THEMIS-GRAMMAR-001`,
  version 0.0.23.
- **Conformance test IDs.** `GX-CON-ID-01`; Stage 0 suite results `GX-CON-POS-01`,
  `GX-CON-NEG-01`, `GX-CON-AMB-01`, `GX-CON-RT-01`, `GX-CON-CAN-01`.
- **Related decision records.** [DR-LDS-O01](DR-LDS-O01.md) (complete source grammar and
  punctuation allowlist), [DR-LDS-O03](DR-LDS-O03.md) (text literal escape form),
  [DR-LDS-O14](DR-LDS-O14.md) (V1 supported subset).

## Decision and tie-break

- **Selected policy:** `N1_flat_snake`, flat `lower_snake_case` for every identifier kind.
- **Tie-break rationale.** Rename stability is the primary metric (deterministic canonical
  diff and repair stability); `N1_flat_snake` is lowest (0.013349) and the other three
  policies differ from it by at most 0.000876 absolute. Prompt token cost separates the
  policies by at most 1,459 tokens on 45,683 (3.2 percent); `N1_flat_snake` is 2.52 percent
  above the cheapest. Because the cost differences are within the noise of a 32-program
  fixed prompt set and the rename differences are small, the simplest rule with a single case
  scheme and the best rename stability wins; the earlier prediction favoured `N2_kind_case`,
  and the measured rename result reverses that ordering by 23 tokens on the renames.
- **Fallback:** `N2_kind_case` (PascalCase types, lower_snake_case values). The lowerCamel
  alternative `N4` is not the fallback because it has the worst rename diff.
- **Approver role:** `maintainer`.
- **No reward for cheapest token count alone.** The cheapest policy (`N4`) is rejected on
  rename stability; cost is not the deciding metric.

## Residual open items

- **O-15 remains OPEN.** Semantic verification, end-to-end verified task cost and AC-12 pass
  thresholds are N/A at Stage 0 and carry to O-15 (Stage D). This selection is provisional on
  Stage 0 syntax-surface evidence.
- **Enforcement in Stage A.** The policy is fixed for canonical source; whether the Stage A
  name resolver rejects a non-canonical identifier with a hard error or an advisory check is
  a Stage A implementation detail that follows the additive diagnostic policy of
  [DR-LDS-D12](DR-LDS-D12.md). No new diagnostic template is added by this record.
- **Keyword collision suffix.** The exact suffix for a spelled name that equals a keyword or
  reserved excluded word (for example appending `_2`) is left to the naming aid in Stage A;
  the requirement is that the result is a legal `IDENT` in canonical form.
- **Model coverage.** The tokenizer proxy is DeepSeek-V3 for the local counts, and the API
  token-cost measurement is one flash-class model (`deepseek/deepseek-v4.1-flash-1214`);
  no large-model arm is measured for naming.

## Limitations

- The token-cost prompts are a fixed set of 32 canonical programs and one identifier list;
  they measure prompt tokenization, not full agent repair loops (no Stage A compiler).
- Rename stability uses one deterministic rename per task; token-level diff is on a
  DeepSeek-V3 tokenizer proxy, not the exact pinned model tokenizer (same model family).
- The sample is 32 of 96 tasks (patch and refactor tiers only); write and diagnostic-repair
  tasks are not in the O-02 rename sample.
- The measurement transforms golden C1 programs to the policy; it does not measure agents
  writing new code under the policy in a live repair loop.
- Word segmentation for spelling a name is derived from the semantic words of an identifier;
  the measurement does not cover adversarially ambiguous word splits or non-English
  identifiers beyond the existing corpus.
- The local fixture check is a test observation on 13 naming fixtures, not a proof; it does
  not establish semantic correctness.

## Blocked acceptance criteria

- Blocked by this decision: AC-01 (grammar deterministic with conformance tests) and AC-12
  (agent benchmark pass thresholds), and any acceptance criterion that depends on identifier
  spelling. AC-01 remains subject to the Stage A `tests/grammar/` suites; AC-12 thresholds
  remain OPEN under O-15.
- O-02 is closed; O-03 is closed by [DR-LDS-O03](DR-LDS-O03.md); O-15 remains OPEN.

## Owner approval

- Approver role: `maintainer`, recorded as `Approver: maintainer` in the header above. The
  project owner keeps the override and decides any change to a DECIDED value, a scope change,
  the 1.0.0 approval and legal matters ([DR-IDX-D27](DR-IDX-D27.md)).
- No owner answer to a question under this plan is newly required: the policy was measured
  under the Stage 0 grammar experiment approved by the owner answers GX-Q-01, GX-Q-02 and
  GX-Q-05 recorded in [grammar experiment plan](../plan/grammar-experiment-plan.md) §11.

## Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 30 December 2026 | Initial record: closes O-02 with the flat lower_snake_case naming policy for every identifier; records the Stage 0 measurement evidence, fallback, residual open items and revisit conditions. | DR-LDS-O02 |
