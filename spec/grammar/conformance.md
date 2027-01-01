# Conformance suites — Themis V1 grammar (C2 kw-record-delimited)

**Document ID:** THEMIS-GRAMMAR-CONF-001  
**Version:** 0.0.40  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §3.4  
**Date:** 1 January 2027  
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001 §3.4; §20 AC-01](../language/themis-language-design-spec.md))  
**Decision record:** [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); identifier naming policy [DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md); string literal escape form [DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md)

Reference artifact for the selected V1 grammar (Stage 0 candidate C2 `kw-record-delimited`).
English, ASCII-only. This file defines the positive, negative, ambiguity and round-trip
conformance suites for the grammar and records the Stage 0 results for candidate C2 from the
frozen experiment bundle under `experiments/grammar-v1/runs/main/aggregates/`. The suites
under `tests/grammar/` required by [THEMIS-LANG-LDS-001 §20 AC-01](../language/themis-language-design-spec.md)
are implemented and tracked; their recorded results for grammar v1.3 are in section 7 and
`tests/grammar/RESULTS.md`.

## 1. Suite definitions

| Suite ID | Class | Fixture set | Pass condition |
|---|---|---|---|
| `GX-CON-POS-01` | Positive | 120 module inputs from the 96-task corpus (T4 tasks contribute a main and a lib module) plus the 4 C2 samples of `experiments/grammar-v1/tools/samples.json`. | Every input parses with zero syntax diagnostics and yields one parse tree. |
| `GX-CON-NEG-01` | Negative and malformed | 96 malformed mutation inputs derived from the corpus plus the 7 rejection cases for C2 in `experiments/grammar-v1/tools/rejects.json`; 20 module pairs from the 16 diagnostic-repair tasks carry a seeded defect. | Every malformed input is rejected with a structured diagnostic whose code is a template in `diagnostics.md`; no silent recovery or normalisation; every seeded defect is rejected. |
| `GX-CON-AMB-01` | Ambiguity | Earley ambiguity probes for the store and cas operand forms; LALR conflict check over the full grammar. | Zero ambiguity reports (`_ambig` absent) and zero LALR conflicts. |
| `GX-CON-RT-01` | Round-trip | 120 module inputs parsed, printed by the canonical printer and re-parsed. | Round-trip parse equal, canonical text equal, canonical hash equal. |
| `GX-CON-CAN-01` | Canonical determinism | Two parses of the same input and the idempotence check of `canonical-format.md` section 5. | Identical parse tree, identical canonical text, text idempotent, ASCII-only, one trailing LF, no trailing space. |

## 2. Stage 0 results for candidate C2

Source: `experiments/grammar-v1/runs/main/aggregates/conformance_local.json`
(`per_candidate.C2.local_conformance`) and `metrics.md` sections 3 and 6; grammar check log
in the same bundle.

| Check | Result |
|---|---|
| Positive parse rate | 1.000 (120 of 120 module inputs) |
| Parse tree determinism | 120 of 120 |
| Canonical match | 120 of 120 |
| Round-trip rate | 1.000 (120 of 120) |
| Canonical hash match | 96 of 96 tasks |
| Malformed rejection | 96 of 96 |
| Seeded defect rejection | 16 of 16 diagnostic-repair tasks (16 of 20 module pairs; the T4 lib module is a valid baseline) |
| Ambiguity clean | true; 2 store and cas Earley probes clean; LALR clean |
| Grammar checker line | `OK C2: 71 keywords, 13 punctuation, 18 templates, ref 2416 bytes, 4 samples passed, 7 rejections confirmed, earley+lalr clean` |

Command used in Stage 0: `python3 experiments/grammar-v1/tools/check_grammars.py` and the
local conformance harness `experiments/grammar-v1/runs/main/aggregates/run_local_conformance.py`.
Both are tracked in this repository.

## 3. Artifact revision 0.0.23 local re-check

The revision fixes the identifier naming policy (DR-LDS-O02) and the string literal escape
form (DR-LDS-O03) and changes the `STRING` terminal of `themis-grammar-v1.ebnf`. The revised
artifact was re-checked locally on 30 December 2026 with Lark (Earley and LALR) against the
same Stage 0 fixtures and the O-03 corpus:

| Check | Result |
|---|---|
| Grammar compiles under Earley and LALR | yes |
| Positive samples `experiments/grammar-v1/tools/samples.json` C2 | 4 of 4 parsed under Earley and LALR |
| Rejection samples `experiments/grammar-v1/tools/rejects.json` C2 | 7 of 7 rejected under Earley and LALR |
| Positive golden C2 modules of the frozen 96-task corpus | 120 of 120 parsed |
| Ambiguity probes (store and cas operands, Earley explicit) | 2 of 2 clean, no `_ambig` |
| O-03 round-trip corpus `experiments/grammar-v1/o02-o03/corpus_o03.jsonl` (`GX-CON-STR-01`) | 1172 of 1172 encoded strings parse as one `STRING` token and decode to the original text |
| Invalid escape shapes rejected by the `STRING` terminal (`u{0041}`, `u{`, `u{G}`, `u{FFFFFFFF}`, `u{}`) | 5 of 5 rejected |
| O-02 naming policy regex `[a-z][a-z0-9]*(_[a-z0-9]+)*` fixtures (`GX-CON-ID-01`) | 6 of 6 canonical names accepted, 7 of 7 non-canonical names flagged; lexical `IDENT` accepts 8 of 8 test names including 2 non-canonical spellings |
| Grammar reference | 3,376 bytes (proxy 844 tokens, 443 whitespace tokens), below the 2,500-token limit |
| Diagnostic templates and reference coverage | 18 templates, all ids present in `grammar-reference.md` |
| Keyword and punctuation counts | 71 keywords, 13 punctuation tokens, unchanged |

The check command was a local Lark script reading `spec/grammar/themis-grammar-v1.ebnf`,
`spec/grammar/lexer-allowlist.json`, `spec/grammar/grammar-reference.md`,
`spec/grammar/diagnostics.md` and the Stage 0 fixtures; it is not tracked in this repository.
The Stage 0 numbers in Section 2 are retained as the record of the original experiment on the
0.0.22 artifact body; the 120 of 120 positive count above was re-measured on the 0.0.23
`STRING` terminal. Semantic checks, the `tests/grammar/` suites and the TIR round trip remain
Stage A and O-15 work.

## 4. Limits

- The Stage 0 results are syntax-surface results only. Semantic verification, TIR identity
  and the TIR hash round-trip are N/A — requires Stage A compiler, and carry to O-15.
- Sections 2 and 3 record the external Stage 0 experiment fixtures under
  `experiments/grammar-v1/`. The tracked `tests/grammar/` suites required by AC-01 are
  implemented; the grammar v1.3 recorded results are in section 7 and
  `tests/grammar/RESULTS.md`. The Stage 0 results remain the record of the original
  experiment and are not a claim about the tracked suite.
- The 0.0.23 re-check is a local syntax check on the published artifact and the Stage 0
  fixtures; it is test observation, not a proof, and it does not establish semantic
  correctness.

## 5. Fixture plan for grammar v1.1 part 1 (release set 0.0.37)

The grammar v1.1 part 1 productions publish the syntax families fixed by DR-LDS-O05,
DR-LDS-O06, DR-LDS-O10 and DR-LDS-D04 and the `low_level` marker of
THEMIS-LANG-LDS-001 §6.3. The fixture files for these features are created by the
implementation and QA work that follows; this section fixes the planned fixture
inventory, one positive, one negative and one round-trip fixture per family. The
fixtures run under the existing suites `GX-CON-POS-01`, `GX-CON-NEG-01` and
`GX-CON-RT-01`; no new suite id is added.

| Feature | Positive fixture | Negative fixture | Round-trip fixture |
|---|---|---|---|
| Named lifetime/region parameters and references (DR-LDS-O05) | `LIF-NAMED-01`: declaration with `[region r]`, `borrow r T`, `borrow r mut T`, `borrow static T`, and each restricted elision case | `LIF-ELIDE-02`: output reference with two input lifetimes (SYN-AMBIGUOUS-LIFETIME); undeclared lifetime name (SYN-LIFETIME-UNDECLARED); missing lifetime with no elision case (SYN-MISSING-LIFETIME-PARAM) | Canonical named form is printed unchanged and re-parses to the same tree; `LIF-EXPAND-01` records the elided form expanding to the same named TIR obligation |
| Region and arena blocks, region parameter, `alloc` expression (DR-LDS-O06) | `REG-BLOCK-01`: `region r alloc a do ... end`, `arena ar alloc a do ... end`, a callee with `region r: Region`, and `alloc a T` | `REG-ALLOC-01`: allocating operation without an allocator argument (SYN-MISSING-ALLOCATOR); handle used outside its block (SYN-REGION-HANDLE-OUT-OF-SCOPE) | Region/arena blocks and the `alloc` expression print and re-parse identically |
| Structured scope, failure policy, timeout, task, join, cancel token, checkpoint (DR-LDS-O10) | `TASK-SCOPE-01`, `TASK-POLICY-01`, `TASK-CANCEL-01`: scope with each policy value, both time units, two child tasks, `checkpoint` and `join` | `TASK-POLICY-01`: missing policy (SYN-MISSING-SCOPE-POLICY), missing timeout (SYN-MISSING-SCOPE-TIMEOUT), invalid unit or non-positive duration (SYN-SCOPE-TIMEOUT-INVALID), missing join (SYN-MISSING-SCOPE-JOIN); `TASK-SCOPE-01`: task outside a scope (SYN-TASK-OUTSIDE-SCOPE); `TASK-JOIN-01`: child handle escaping its scope (SYN-CHILD-HANDLE-ESCAPE); checkpoint naming an undeclared token (SYN-CANCEL-TOKEN-UNDECLARED) | Scope header clause order, task blocks and the `join` marker print and re-parse identically |
| Two-tier atomic operations (DR-LDS-D04) | `MM-TIER-01`: `atomic seq load`, `atomic relaxed store ... = ...`, `atomic seq cas` and `atomic relaxed cas` | `MM-TIER-01`: tier other than seq or relaxed (SYN-ATOMIC-TIER-INVALID) | The three atomic operation forms print and re-parse identically |
| `low_level` marker (THEMIS-LANG-LDS-001 §6.3) | Module-level `low_level do ... end` block holding a function | `low_level` inside a function body or nested (`SYN-LOW-LEVEL-MISPLACED`) | The `low_level` block prints and re-parses identically |

The stated negative fixtures assert the registered template id from
`spec/grammar/diagnostics.md` §3 and the registry `spec/diagnostics/registry.json`
version 0.0.3. The semantic obligations that are not syntax (region escape, child
handle escape semantics, the non-atomic conflicting access data race, cancellation
cooperativity) carry the compiler and verifier codes added in the later Stage B
work and are not asserted by these grammar fixtures.

## 6. Fixture plan for grammar v1.1 part 2 (release set 0.0.38)

The grammar v1.1 part 2 productions publish the syntax families fixed by DR-LDS-O07,
DR-LDS-O08, DR-LDS-O09, DR-LDS-O13 and DR-LDS-O14. The fixture files for these
features are created by the implementation and QA work that follows; this section
fixes the planned fixture inventory, one positive, one negative and one round-trip
fixture per family. The fixtures run under the existing suites `GX-CON-POS-01`,
`GX-CON-NEG-01` and `GX-CON-RT-01`; no new suite id is added.

| Feature | Positive fixture | Negative fixture | Round-trip fixture |
|---|---|---|---|
| Explicit effect sets over the closed effect keyword set (DR-LDS-O14, DR-LDS-O13) | `EFF-SET-01`: `effects none` and a set of two or more closed effect names (`effects filesystem, logging`, `effects cancel, task_control`) | `EFF-SET-01`: an effect name outside the closed set (SYN-UNKNOWN-EFFECT); a repeated effect name (SYN-DUPLICATE-EFFECT); a missing effects clause (SYN-MISSING-EFFECTS) | Effect sets print in declared order and re-parse identically |
| Capability type, class, grant and audit marker (DR-LDS-O13) | `CAP-DECL-01`: `capability fs_cap filesystem`, a classless default capability, `grant fs_cap at boundary fs_root audit`, `grant log_cap at boundary log_root`, a parameter `c: capability fs_cap` | `CAP-DECL-01`: a class token outside the closed set (SYN-INVALID-CAPABILITY-CLASS); a grant of the process_control, ffi or device class without the audit marker (SYN-MISSING-AUDIT-MARKER) | Capability declarations, grants and the capability type print and re-parse identically |
| Capability attenuation and rights set (DR-LDS-O13) | `CAP-ATTEN-01`: `attenuate c { read }` and `attenuate c { read, write, call, attenuate }` | `CAP-ATTEN-01`: a right token outside the closed set (SYN-INVALID-CAPABILITY-RIGHT); a repeated right (SYN-DUPLICATE-RIGHT); an empty rights set (SYN-EXPECTED-TOKEN) | The attenuation expression prints and re-parses identically |
| Result and Option builtin types, constructors and postfix propagate (DR-LDS-O07) | `PROP-RES-01`: `Result <Unit, LogError>` and `Option <Bytes>` return types, `ok(unit)`, `err(e)`, `some(v)`, the `none` atom and pattern, and `expr propagate` in a function with a matching declared return | `PROP-RES-01`: `propagate` with no operand (SYN-PROPAGATE-MISPLACED); the semantic wrong-operand and return-mismatch cases are `ERR-PROPAGATE-OPERAND` and `ERR-PROPAGATE-RETURN-MISMATCH` in the registry | `Result`/`Option` types, constructors, `none` and postfix `propagate` print and re-parse identically |
| Explicit error conversion (DR-LDS-O08) | `CONV-DECL-01`: `convert_to OuterError (e)` on the failure path | `CONV-DECL-01`: the word `convert` remains a reserved excluded word (SYN-EXCLUDED-CONSTRUCT); a missing operand paren is SYN-EXPECTED-TOKEN | The conversion expression prints and re-parses identically |
| Panic classes and boundary termination (DR-LDS-O09) | `PAN-CLASS-01`: `panic invariant_violation "msg"`, `panic resource_exhaustion "msg"`, `panic explicit_abort unit`, and the module headers `termination abort` and `termination unwind` | `PAN-CLASS-01`: a token in panic class position outside the three classes (SYN-INVALID-PANIC-CLASS); `unwind` outside the module termination clause (SYN-UNWIND-MISPLACED) | The panic expression and the termination clause print and re-parse identically |

The stated negative fixtures assert the registered template id from
`spec/grammar/diagnostics.md` §3 and the registry `spec/diagnostics/registry.json`
version 0.0.4. The semantic obligations that are not syntax (effect outside the
caller's declared set, rights widening, absent capability, propagation operand or
return mismatch, missing or chained conversion, panic with a live linear value or
capability, abort/unwind boundary mixing) carry the `EFX-*`, `CAP-*`, `ERR-*`,
`OWN-*`, `BRW-*`, `RGN-*` and `SCP-*` registry codes and are not asserted by these
grammar fixtures.

## 7. Fixture plan and recorded results for grammar v1.3 (artifact 0.0.40)

Grammar v1.3 (artifact version 0.0.40, release set 0.3.0) publishes the post-V1
language syntax surface described in `docs/design/post-v1-language-syntax.md`:
IFC `secret T` / `declassify expr`, refinement `refine T where <expr>`, indexed
and dependent arrays `array T IDENT` with `dependent fn`, trait specialization
`impl special [generics] Trait for Type do ... end`, detached tasks
`detached task NAME do ... end`, and user effects with
`effect NAME do ... end`, `handler EXPR with { ... }`, `perform` and `resume`.
The 13 new keywords (`refine`, `where`, `secret`, `dependent`, `special`,
`detached`, `handler`, `declassify`, `effect`, `with`, `perform`, `resume`,
`return`) take the keyword count from 112 to 125; seven words leave the
reserved excluded list (18 to 11). The 13 punctuation tokens and the 41
diagnostic templates are unchanged. Grammar v1.2 source remains accepted
unchanged.

Fixture plan: the existing suite ids `GX-CON-POS-01`, `GX-CON-NEG-01`,
`GX-CON-AMB-01`, `GX-CON-RT-01` and `GX-CON-CAN-01` are reused; no new suite id
is added. Five positive samples are added:
`post_v1_ifc_refinement.themis`,
`post_v1_indexed_arrays_dependent_fn.themis`,
`post_v1_special_impl.themis`, `post_v1_detached_task.themis` and
`post_v1_effect_handler.themis`. Seven negative rejects are added:
`post_v1_neg_missing_where`, `post_v1_neg_missing_with`,
`post_v1_neg_unknown_effect`, `post_v1_neg_handler_clause_shape`,
`post_v1_neg_handler_missing_binding`, `post_v1_neg_detached_missing_task` and
`post_v1_neg_dependent_missing_fn`. The negative fixtures assert existing
`SYN-*` templates only; no new diagnostic template is added. The old C2 reject
`handler h = 1` remains rejected, now as `SYN-UNEXPECTED-TOKEN` because
`handler` is a keyword.

Recorded results for the tracked suites with
`python3 tests/grammar/run_conformance.py` (see `tests/grammar/RESULTS.md`):

| Suite | Result |
|---|---|
| `GX-CON-POS-01` | 146/146 inputs parsed |
| `GX-CON-NEG-01` | 151/151 inputs rejected; 28 of 41 diagnostic templates observed |
| `GX-CON-AMB-01` | 2/2 probes clean |
| `GX-CON-RT-01` | 146/146 inputs round-trip |
| `GX-CON-CAN-01` | 146/146 inputs canonical-deterministic |

All five suites pass; two consecutive runs produced identical output and exit
code 0. The positive set of 146 includes the five grammar v1.3 samples; the
negative set of 151 includes the seven grammar v1.3 malformed-form rejects.

## 8. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.22 | 30 December 2026 | Initial publication of the conformance suite definitions and C2 Stage 0 results as part of THEMIS-GRAMMAR-001. | THEMIS-GRAMMAR-CONF-001 |
| 0.0.23 | 30 December 2026 | Added the local re-check of the revised `IDENT`/`STRING` terminals (DR-LDS-O02, DR-LDS-O03) and the O-03 round-trip result; suite definitions unchanged. | THEMIS-GRAMMAR-CONF-001 |
| 0.0.24 | 30 December 2026 | Added the SYN-NESTING-DEPTH template to the diagnostics registry (19 templates) and to the grammar reference id list; no grammar production, terminal or suite definition changed; the 0.0.23 local re-check remains the recorded local observation. | THEMIS-GRAMMAR-CONF-001 |
| 0.0.25 | 30 December 2026 | Version header aligned to the 0.0.25 release set; no content change (canonical-format.md errata for generic spacing and top-level item layout; no grammar production, terminal or suite definition changed). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.27 | 30 December 2026 | Version header aligned to the 0.0.27 release set; no content change (TIR schema companion artifact published at schema version 0.0.2 and canonical form version 0.0.2 under `spec/tir/`; no grammar production, terminal or suite definition changed). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.26 | 30 December 2026 | Version header aligned to the 0.0.26 release set; no content change (diagnostics schema and code registry companion artifact published under `spec/diagnostics/`, record DR-LDS-D12; no grammar production, terminal or suite definition changed). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.28 | 30 December 2026 | Version header aligned to the 0.0.28 release set; no content change (TIR schema companion artifact republished at schema version 0.0.3 and canonical form version 0.0.3 under `spec/tir/`; no grammar production, terminal or suite definition changed). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.29 | 30 December 2026 | Version header aligned to the 0.0.29 release set; no suite definition changed (TIR schema companion artifact republished at schema version 0.0.4 and canonical form version 0.0.4 under `spec/tir/`). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.30 | 30 December 2026 | Version header aligned to the 0.0.30 release set; no suite definition changed (TIR schema companion artifact republished at schema version 0.0.5 and canonical form version 0.0.5 under `spec/tir/`). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.31 | 30 December 2026 | Version header aligned to the 0.0.31 release set; no suite definition changed (the Architecture Specification closes OD-03, OD-05, OD-09, OD-10 and OD-11). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.32 | 30 December 2026 | Version header aligned to the 0.0.32 release set; no suite definition changed (the Architecture Specification closes D-29, record DR-ARCH-D29). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.33 | 30 December 2026 | Version header aligned to the 0.0.33 release set; no suite definition changed (the Architecture Specification closes D-30, record DR-ARCH-D30). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.34 | 30 December 2026 | Version header aligned to the 0.0.34 release set; no suite definition changed (the Architecture Specification §8.2 links the published bytecode companion artifact THEMIS-BYTECODE-001 under `spec/bytecode/`). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.35 | 30 December 2026 | Version header aligned to the 0.0.35 release set; no suite definition changed (diagnostics schema 1.1 and diagnostics code registry version 0.0.2 are published under `spec/diagnostics/`). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.36 | 30 December 2026 | Version header aligned to the 0.0.36 release set; no suite definition changed (the owning specifications replace the remaining OPEN wording for decided items; no decision value or status changed). | THEMIS-GRAMMAR-CONF-001 |
| 0.0.37 | 31 December 2026 | Added the fixture plan for grammar v1.1 part 1 (§5): positive, negative and round-trip fixtures for lifetime/region parameters and references (DR-LDS-O05), region and arena blocks with explicit allocator argument (DR-LDS-O06), structured scope with policy, timeout, cancel token, task and join (DR-LDS-O10), two-tier atomic operations (DR-LDS-D04) and the `low_level` marker; suite definitions and recorded Stage 0 results unchanged. | THEMIS-GRAMMAR-CONF-001 |
| 0.0.38 | 31 December 2026 | Added the fixture plan for grammar v1.1 part 2 (§6): positive, negative and round-trip fixtures for explicit effect sets (DR-LDS-O14, DR-LDS-O13), capability type, class, grant audit marker and attenuation (DR-LDS-O13), `Result`/`Option` and postfix `propagate` (DR-LDS-O07), `convert_to` (DR-LDS-O08) and panic classes with the boundary termination clause (DR-LDS-O09); suite definitions and recorded Stage 0 results unchanged. | THEMIS-GRAMMAR-CONF-001 |
| 0.0.39 | 1 January 2027 | Grammar v1.2 (`requires` keyword and `grant_requires` grant capability parameter annotation): recorded the tracked v1.2 fixture additions under the existing suites, one positive sample (`stage_b_grant_requires.themis`) and three negative rejects (`stage_b_neg_requires_right_invalid`, `stage_b_neg_requires_duplicate`, `stage_b_neg_requires_non_grant`) asserting `SYN-INVALID-CAPABILITY-RIGHT`, `SYN-DUPLICATE-RIGHT` and `SYN-UNEXPECTED-TOKEN`; no new suite id. | THEMIS-GRAMMAR-CONF-001 |
| 0.0.40 | 1 January 2027 | Version aligned to the 0.0.40 / grammar v1.3 artifact and release set 0.3.0; added section 7 fixture plan and recorded results for the five post-V1 positive samples and seven post-V1 negative rejects under the existing five suites (`GX-CON-POS-01` 146/146, `GX-CON-NEG-01` 151/151 with 28/41 templates observed, `GX-CON-AMB-01` 2/2, `GX-CON-RT-01` 146/146, `GX-CON-CAN-01` 146/146); suite definitions unchanged. | THEMIS-GRAMMAR-CONF-001 |
