# DR-LDS-O03 — Text literal escape form: u{HEX} braced hex escape inside double-quoted strings

```text
Record ID: DR-LDS-O03
Decision ID: O-03
Owning specification: THEMIS-LANG-LDS-001 §3.2, §3.3, §19.1
Status: DECIDED
Gate: GATE-00
Date: 2026-12-30
Approver: maintainer
Revisit condition: Reopen if Stage A parser or conformance evidence shows a string literal cannot be round-tripped losslessly under the u{HEX} form, if the O-15 semantic verification corpus shows a materially cheaper or safer escape form, if a later grammar change reopens O-01, or if the published grammar artifact under spec/grammar/ changes the STRING terminal or this escape form.
```

## Decision

Status change: OPEN -> DECIDED for **O-03** (text literal escape form for non-ASCII content
under the ASCII-only source policy).

- **Escape form.** Text literals (`STRING`, double quoted, no newline inside) use `u{HEX}`
  (`E2_u_brace`): uppercase hex digits, 1 to 6 digits, no leading zeros, and a Unicode scalar
  value in `0` to `10FFFF` excluding surrogates.
- **Literal rule.** A character is written literally only when it is printable ASCII `0x20`
  to `0x7E`, is not the double quote, and is not the letter `u` immediately followed by `{`.
  Every other character (non-ASCII, NUL and control characters, DEL and C1, the double quote)
  is written `u{HEX}`. The literal trigger `u{` is written `u{75}{`; a literal double quote is
  written `u{22}`.
- **No backslash escape.** Backslash is an ordinary printable ASCII content byte and is never
  an escape. The form uses only characters already in the 13-token punctuation allowlist
  (`{`, `}`) plus ASCII letters and digits; the punctuation allowlist of L-05 and the grammar
  family C2 `kw-record-delimited` of [DR-LDS-O01](DR-LDS-O01.md) are unchanged.
- **Scope: Stage A lexer and parser.** The `STRING` terminal of
  `spec/grammar/themis-grammar-v1.ebnf` becomes
  `/"(?:u\{(?:0|[1-9A-F][0-9A-F]{0,5})\}|(?!u\{)[ !#-~])*"/`; a raw `u{` sequence and a
  malformed `u{...}` sequence are rejected. `SYN-INVALID-ESCAPE` in
  `spec/grammar/diagnostics.md` is reconciled from the old backslash list to this form. The
  canonical string form in `spec/grammar/canonical-format.md` uses the same escape form.
- **Values fixed.** Escape form = `u{HEX}` with uppercase hex, 1 to 6 digits, no leading
  zeros; literal `u{` = `u{75}{`; literal double quote = `u{22}`; no backslash escape;
  malformed escape rejected with `SYN-INVALID-ESCAPE`.
- **Fallback.** If later evidence rejects `u{HEX}`, the fallback is `E3_u_angle`
  (`u<HEX>`), not `E1_u_bracket`.

The owning specification [THEMIS-LANG-LDS-001 §3.2, §3.3, §19.1](../../spec/language/themis-language-design-spec.md),
the [Documentation Index](../../spec/documentation-index.md) §3 row O-03 and §7, the
[open decisions plan](../plan/open-decisions.md) row O-03 and its count tables, and the
grammar artifact under `spec/grammar/` are updated in the same change record.

## Alternatives

- **A1 — `E0_none` (no escape, current STRING terminal `"[^"\n]*"`).** Trade-off: no grammar
  change, but only printable ASCII other than the double quote is representable; 958 of 1,172
  corpus strings fail round-trip (214 of 1,172 pass, 0.182594) and 22 of 118 ambiguity
  strings fail. Rejected because it cannot represent non-ASCII, control characters or the
  double quote under the ASCII-only source policy.
- **A2 — `E1_u_bracket` (`u[HEX]`).** Trade-off: 1,172 of 1,172 lossless, 118 of 118
  ambiguity-clean, same bracket style as generics; sample prompt tokens 66,682 (14.1 percent
  above `E2_u_brace`) and full-corpus DeepSeek-V3 tokens 204,088 (14.1 percent above
  `E2_u_brace`). Rejected on encoded token cost.
- **A3 — `E2_u_brace` (`u{HEX}`).** Trade-off: 1,172 of 1,172 lossless, 118 of 118
  ambiguity-clean, no raw quote or newline in the encoded form, strict decoder errors on
  malformed escapes; lowest measured encoded token cost: sample prompt tokens 58,434 against
  66,108 (`E3`) and 66,682 (`E1`), full-corpus DeepSeek-V3 tokens 178,906 against 204,424
  (`E3`) and 204,088 (`E1`). The gain comes from the `}` close delimiter merging with the
  next escape's `u` token in the tokenizer. Selected.
- **A4 — `E3_u_angle` (`u<HEX>`).** Trade-off: 1,172 of 1,172 lossless, 118 of 118
  ambiguity-clean, sample prompt tokens 66,108 (13.1 percent above `E2_u_brace`), full-corpus
  DeepSeek-V3 tokens 204,424. Rejected on token cost; retained as fallback because it is the
  next-cheapest eligible form.
- **A5 — Backslash forms (`\u1EC7`, `\xHH`, JSON `\uHHHH`).** Rejected because backslash is
  not in the 13-token punctuation allowlist fixed by L-05 and the source is ASCII-only under
  L-03; a backslash escape would also contradict the existing punctuation parity check.
- **A6 — Percent encoding (`%XX`) or underscore-prefixed escape (`u_1EC7`).** Rejected
  because `%` is not in the allowlist and `_` is a word character inside `IDENT`, not a
  punctuation token; the escape would visually merge with identifiers.
- **A7 — Doubling the quote (`""`) or named-only ASCII escapes or plain decimal (`u(769)`).**
  Rejected because doubling cannot carry non-ASCII, named-only needs a fixed name table plus
  numeric fallback with a larger repair surface, and decimal code points are longer and
  harder to scan than hex.

## Test corpus

- **Round-trip corpus.** `experiments/grammar-v1/o02-o03/corpus_o03.jsonl`: 1,172 unique
  strings (seed 20261230, maximum-length bound 4,096 code points; experiment directory outside
  this repository): ascii 80, cjk 72, combining 61, control_nul 77, emoji 87, marker 130,
  max_length 24, mixed 142, random_unicode 180, vietnamese 319.
- **Round-trip result per form** (encode, check the encoded payload is printable ASCII with
  no double quote or newline, decode, compare): `E0_none` 214 of 1,172 (0.182594);
  `E1_u_bracket`, `E2_u_brace`, `E3_u_angle` each 1,172 of 1,172 (1.0), encoded literal safe
  1,172 of 1,172.
- **Ambiguity and delimiter test.** 118 marker-heavy strings: `E0_none` 96 of 118 passed;
  `E1_u_bracket`, `E2_u_brace`, `E3_u_angle` each 118 of 118 passed, 0 raw double quote,
  0 raw newline, 0 non-ASCII or control byte in the encoded form, 0 re-encode mismatch, and
  4 of 4 strict invalid-marker decodes rejected per form.
- **Artifact fixtures.** The revised `STRING` terminal was checked locally on 30 December
  2026: the 1,172 corpus strings encode, parse as one `STRING` token and decode to the
  original text (1,172 of 1,172); 5 of 5 invalid escape shapes (`u{0041}`, `u{`, `u{G}`,
  `u{FFFFFFFF}`, `u{}`) are rejected by the terminal; the 4 C2 positive samples and 7 C2
  rejection samples still pass; the 120 positive golden C2 modules still parse. Fixture
  identifier `GX-CON-STR-01`, recorded in
  [conformance.md](../../spec/grammar/conformance.md) §3 and
  [conformance.json](../../spec/grammar/conformance.json) `revision_0_0_23_check`. The Stage A
  `tests/grammar/` suite remains to be implemented.
- **Commands.** Local Lark check script (Earley and LALR) reading
  `spec/grammar/themis-grammar-v1.ebnf`, `spec/grammar/lexer-allowlist.json`,
  `spec/grammar/grammar-reference.md`, `spec/grammar/diagnostics.md`, the C2 samples and
  rejects and `corpus_o03.jsonl`; `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface.

## Agent task benchmark

- **Model and protocol.** OpenRouter `deepseek/deepseek-v4.1-flash-1214`, `max_tokens=1`,
  temperature 0, provider `usage.prompt_tokens`; 4 encoded-sample prompts (200 corpus strings
  per form) out of the 136 API calls of the O-02/O-03 experiment; 0 failed calls; total
  experiment cost estimate USD 0.00629435 across both decisions. Raw call log
  `experiments/grammar-v1/o02-o03/api_log.jsonl` (experiment directory, outside this
  repository).
- **Token cost comparison** (200-string sample per form; API prompt tokens; local
  DeepSeek-V3 tokenizer proxy; local chars/4; full-corpus encoded chars and DeepSeek-V3
  tokens):

| Form | Encodable in sample | Sample prompt chars | Sample prompt tokens | Sample DeepSeek-V3 | Sample chars/4 | Full corpus encoded chars | Full corpus DeepSeek-V3 |
|---|---:|---:|---:|---:|---:|---:|---:|
| E0_none (reference) | 42 | 31,834 | 19,256 | 19,226 | 7,959 | 19,482 | 8,167 |
| E1_u_bracket | 200 | 95,377 | 66,682 | 66,652 | 23,845 | 302,160 | 204,088 |
| E2_u_brace | 200 | 95,261 | 58,434 | 58,404 | 23,816 | 299,476 | 178,906 |
| E3_u_angle | 200 | 95,261 | 66,108 | 66,078 | 23,816 | 299,428 | 204,424 |

- **Outcome.** `E2_u_brace` is 100 percent lossless, ambiguity-clean and has the lowest
  measured encoded token cost (58,434 sample prompt tokens; 11.6 percent below `E3_u_angle`;
  full-corpus DeepSeek-V3 tokens 178,906 against 204,424 for `E3_u_angle` and 204,088 for
  `E1_u_bracket`). The `E0_none` row is the raw UTF-8 sample, which is invalid ASCII-only
  source, kept only as a lower reference and not eligible. No threshold is fixed here; the
  AC-12 pass thresholds remain OPEN under O-15.

## Implementation cost

- **Parser.** One terminal regex change (`STRING`) and one diagnostic template wording change
  (`SYN-INVALID-ESCAPE`); the escape uses `{`, `}` already in the allowlist and needs no new
  keyword, operator or punctuation token. Encoding and decoding are one left-to-right pass
  over code points. Estimated low; no measured line count yet.
- **Compiler.** No lowering or type-checker change: a `STRING` token decodes to a text value
  before TIR. Estimated low.
- **Verifier.** No verifier change: text literal values are TIR data. Cost is zero.
- **Existing conformance suites.** The revision check adds one string fixture set
  `GX-CON-STR-01` and a 1,172-string round-trip re-run; the Stage 0 120/120 positive and
  96/96 malformed results were re-measured on the revised terminal (120 of 120 positive).
  Person-day estimates are not recorded; no person-day figure is claimed.

## Correctness and safety analysis

- **Type of evidence.** Test observation (round-trip, ambiguity and grammar checks) plus a
  static argument for losslessness; not a proof.
- **Scope.** ASCII `STRING` literals in the V1 supported subset at Stage A lexer and parser
  scope, measured on the 1,172-string synthetic corpus and 118 marker strings; semantic
  verification and natural-language frequency coverage are not covered. Assumptions: the
  source is ASCII-only (L-03); the 13-token punctuation allowlist (L-05) and candidate C2
  grammar of [DR-LDS-O01](DR-LDS-O01.md) are in force; the tokenizer proxy is same-family as
  the pinned model.
- **Observation.** `E2_u_brace` round-trips 1,172 of 1,172 corpus strings; 118 of 118
  ambiguity strings pass; encoded payload contains 0 raw double quote, 0 raw newline and 0
  non-ASCII or control byte; re-encode is idempotent; 4 of 4 strict invalid-marker decodes
  raise per form; the revised terminal parses all 1,172 encoded literals, rejects 5 of 5
  invalid escape shapes, and keeps the 4 samples, 7 rejection samples and 120 positive golden
  modules passing.
- **Losslessness argument.** Encoding emits a literal character only when it is printable
  ASCII other than `"` and is not the trigger `u{`; every other character is emitted as
  `u{HEX}`. A decoder that reads `u{` must find a valid 1 to 6 digit uppercase hex sequence
  and `}`; a raw `u{` cannot appear in an encoded payload, so the parse is unique. The
  encoding never emits a raw double quote or newline, so the payload stays inside the
  `STRING` token. The escape uses only `{`, `}` from the allowlist plus ASCII letters and
  digits; it adds no punctuation outside the allowlist.
- **Safety property.** No silent replacement or normalisation of malformed escape text; a
  malformed `u{...}` or raw `u{` is rejected with `SYN-INVALID-ESCAPE`, never repaired
  silently. No backslash escape exists, so a backslash in a string is ordinary data and
  cannot be confused with an escape.
- **Failure mode controlled.** Unrepresentable non-ASCII or control text, ambiguous marker
  text that could decode two ways, and the earlier inconsistency where
  `SYN-INVALID-ESCAPE` described backslash escapes that the allowlist and `STRING` terminal
  did not have.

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
  `experiments/grammar-v1/o02-o03/verify.py`,
  `experiments/grammar-v1/o02-o03/corpus_o03.jsonl` and
  `experiments/grammar-v1/o02-o03/api_log.jsonl` (136 calls, no key or secret stored).
  Independent QA verification `verify.py` passed for the record (independent round-trip
  reimplementation, 1,172 unique strings, 136 API calls, no key leak).
- **Published artifact (tracked repository evidence).**
  [lexer-allowlist.json](../../spec/grammar/lexer-allowlist.json),
  [themis-grammar-v1.md](../../spec/grammar/themis-grammar-v1.md) §4,
  [themis-grammar-v1.ebnf](../../spec/grammar/themis-grammar-v1.ebnf),
  [canonical-format.md](../../spec/grammar/canonical-format.md) §3,
  [diagnostics.md](../../spec/grammar/diagnostics.md) (`SYN-INVALID-ESCAPE`),
  [grammar-reference.md](../../spec/grammar/grammar-reference.md),
  [conformance.md](../../spec/grammar/conformance.md) §3 and
  [conformance.json](../../spec/grammar/conformance.json), Document ID `THEMIS-GRAMMAR-001`,
  version 0.0.23.
- **Conformance test IDs.** `GX-CON-STR-01`; Stage 0 suite results `GX-CON-POS-01`,
  `GX-CON-NEG-01`, `GX-CON-AMB-01`, `GX-CON-RT-01`, `GX-CON-CAN-01`.
- **Related decision records.** [DR-LDS-O01](DR-LDS-O01.md) (complete source grammar and
  punctuation allowlist), [DR-LDS-O02](DR-LDS-O02.md) (canonical identifier naming policy),
  [DR-LDS-D12](DR-LDS-D12.md) (diagnostics schema), [DR-LDS-O14](DR-LDS-O14.md) (V1 supported
  subset).

## Decision and tie-break

- **Selected form:** `E2_u_brace` (`u{HEX}`).
- **Tie-break rationale.** All three eligible forms (`E1`, `E2`, `E3`) are 100 percent
  lossless, ambiguity-clean and use only allowlisted punctuation; they tie on correctness and
  safety, so encoded token cost decides. `E2_u_brace` is lowest on API sample prompt tokens
  (58,434 against 66,108 for `E3_u_angle` and 66,682 for `E1_u_bracket`) and lowest on the
  full-corpus DeepSeek-V3 proxy (178,906 against 204,424 and 204,088). The design note's
  pre-measurement preference for `E1_u_bracket` is reversed by the measured token cost; the
  margin is 11.6 percent against the next-cheapest eligible form.
- **Fallback:** `E3_u_angle` (`u<HEX>`), the next-cheapest eligible form.
- **Approver role:** `maintainer`.

## Residual open items

- **O-15 remains OPEN.** Semantic verification, end-to-end verified task cost and AC-12 pass
  thresholds are N/A at Stage 0 and carry to O-15 (Stage D). This selection is provisional on
  Stage 0 syntax-surface evidence.
- **Code-point range check.** The grammar terminal accepts the `u{HEX}` shape; the Unicode
  scalar range check (at most `10FFFF`, non-surrogate) and the rejection of a raw `u{` are
  lexical checks reported with `SYN-INVALID-ESCAPE`, implemented in Stage A. The terminal
  fixture check covers 5 invalid shapes; the stage A lexer must also reject out-of-range and
  surrogate code points.
- **Byte literals.** This decision fixes `STRING` text literals only; this artifact has no
  separate byte literal terminal. Byte literal encoding, if added, follows the same escape
  form under a later additive decision.
- **Diagnostic count.** `SYN-INVALID-ESCAPE` keeps its id and the template count stays 18;
  remediation grading is unchanged.
- **Model coverage.** The token-cost measurement is one flash-class model
  (`deepseek/deepseek-v4.1-flash-1214`) plus a DeepSeek-V3 tokenizer proxy; no large-model
  arm is measured for the escape form.

## Limitations

- The O-03 corpus is synthetic and deterministic; it covers Vietnamese, emoji, CJK,
  combining, control and NUL, 4,096-code-point maximum, marker text and random code points,
  but not a natural-language frequency sample.
- Token cost is measured on a 200-string sample through the API and on the full corpus
  through a DeepSeek-V3 tokenizer proxy and chars/4; it measures prompt tokenization, not
  full agent repair loops (no Stage A compiler).
- The `E0_none` token cost row is the raw UTF-8 sample and is invalid ASCII-only source; it
  is retained only as a lower reference.
- The escape form makes non-ASCII text longer in source than a UTF-8 source would be; the
  token cost of that expansion is measured above, but human readability is not a V1 design
  objective (L-02).
- The local revision check is a test observation on the 1,172-string corpus and 13 fixture
  cases; it is not a proof and does not establish semantic correctness of the decoded text.

## Blocked acceptance criteria

- Blocked by this decision: AC-01 (grammar deterministic with conformance tests) and AC-12
  (agent benchmark pass thresholds), and any acceptance criterion that depends on string
  literal encoding. AC-01 remains subject to the Stage A `tests/grammar/` suites; AC-12
  thresholds remain OPEN under O-15.
- O-03 is closed; O-02 is closed by [DR-LDS-O02](DR-LDS-O02.md); O-15 remains OPEN.

## Owner approval

- Approver role: `maintainer`, recorded as `Approver: maintainer` in the header above. The
  project owner keeps the override and decides any change to a DECIDED value, a scope change,
  the 1.0.0 approval and legal matters ([DR-IDX-D27](DR-IDX-D27.md)).
- No owner answer to a question under this plan is newly required: the escape form was
  measured under the Stage 0 grammar experiment approved by the owner answers GX-Q-01,
  GX-Q-02 and GX-Q-05 recorded in [grammar experiment plan](../plan/grammar-experiment-plan.md)
  §11.

## Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 30 December 2026 | Initial record: closes O-03 with the u{HEX} braced hex escape form for text literals; records the round-trip, ambiguity and token-cost evidence, fallback, reconciled SYN-INVALID-ESCAPE, residual open items and revisit conditions. | DR-LDS-O03 |
