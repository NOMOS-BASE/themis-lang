# Themis Agent Benchmark Companion Artifact

**Document ID:** THEMIS-BENCH-001
**Version:** 0.0.1
**Record schema version:** 1.0
**Release set:** 0.0.61
**Date:** 31 December 2026
**Status:** Normative companion artifact
**Authority:** Agent benchmark corpus strata, task and report record schemas, fixed seed manifest, the eight-metric set, the two deterministic arms, report template, thresholds shape and reproducibility rules for [THEMIS-LANG-LDS-001 §1 and §20 AC-12](../language/themis-language-design-spec.md); WP-15
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md))
**Decision records:** O-15 remains OPEN; the decision record that closes it is `DR-LDS-O15` (not yet written). Shared canonical JSON serialization [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) (D-19); digest record [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) (D-01); diagnostics schema [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md) (D-12)
**Schema file:** [`spec/benchmark/themis-benchmark.schema.json`](themis-benchmark.schema.json)
**Fixtures:** `spec/benchmark/fixtures/`
**Check tool:** [`spec/benchmark/check-benchmark.py`](check-benchmark.py)
**Record kinds:** `themis.benchmark_corpus.v1`, `themis.benchmark_task.v1`, `themis.benchmark_seed_manifest.v1`, `themis.benchmark_report.v1`

This document is written in English and is ASCII-only. It is the companion artifact that WP-15 of the build plan and [THEMIS-LANG-LDS-001 §1 and §20 AC-12](../language/themis-language-design-spec.md) require for the agent benchmark: a versioned corpus with fixed strata, a task record, a sealed corpus manifest, a fixed seed manifest, the eight-metric set with formulas and oracles, two deterministic arms that need no model call, the report template, the thresholds shape and the reproducibility rules. It is the benchmark surface of WP-15 (Stage D) and defines no pass threshold of its own.

## 0. Purpose

[THEMIS-LANG-LDS-001 §20 AC-12](../language/themis-language-design-spec.md) requires a fixed corpus, seeds and baseline and reports `first-pass parse rate`, `first-pass verification success`, `generation tokens`, `context size`, `repair iterations`, `regression rate`, `build time` and `verification cost`, and states that pass thresholds are OPEN and MUST be fixed in a decision record before the criterion can pass. [THEMIS-LANG-LDS-001 §1](../language/themis-language-design-spec.md) states the same measurement obligation as a SHOULD over the same metrics. WP-15 requires the fixed, versioned corpus across four strata, the fixed seeds and baseline, the metric set, a syntax-reference arm and a cold-start arm, the decision record closing O-15 and the benchmark report template; its exit criteria state that before O-15 closes the benchmark is report-only and AC-12 cannot pass (GATE-06 fail condition: a changed corpus or seed without a new decision record).

This artifact publishes the record layer for that obligation:

| Record kind | Record | Section |
|---|---|---|
| `themis.benchmark_task.v1` | One benchmark task: stratum, prompt, seed program, expected checks, repair cap | §2, §3 |
| `themis.benchmark_corpus.v1` | Sealed corpus manifest: corpus version, strata counts, task references and task hashes | §3 |
| `themis.benchmark_seed_manifest.v1` | Fixed seed manifest: seeds, task-seed derivation and PRNG rule | §4 |
| `themis.benchmark_report.v1` | Benchmark report: corpus and seed binding, run record, thresholds shape, per-arm metrics and per-task rows, content hash | §6, §7 |

What this artifact does not do: it does not fix a pass threshold, it does not write a decision record, it does not change the OPEN status of O-15, it does not define an LLM arm, and it does not redefine the compiler or verifier oracle (that oracle is the agent interface of [THEMIS-AGENT-001](../agent/themis-agent-api.md) and the components it delegates to). The owning specification (Language Design) remains the normative definition of §1 and AC-12. If this artifact and an owning specification differ, the owning specification wins.

## 1. Normative terms, ownership and mapping

The normative terms MUST, MUST NOT, SHOULD, SHOULD NOT, MAY and MAY NOT have the meanings of [THEMIS-LANG-LDS-001 §0.1](../language/themis-language-design-spec.md). A record that violates a MUST rule of this artifact or of an owning specification is invalid under §8.

1. Every record is canonical JSON under `jcs-rfc8785-1` with UTF-8 without BOM ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)). Every object in the schema is closed-world: an unknown member MUST be rejected at validation, never ignored.
2. Every record carries `record_kind`, `schema_version` and `canonicalization_version`. For benchmark record schema version `1.0` the value of `canonicalization_version` is `jcs-rfc8785-1`. A record missing a version member, or naming an unsupported value, is invalid.
3. `schema_version` is the version of this record schema (`1.0`), not the release-set version and not the artifact version. A change to any field of a record bumps `schema_version` under [THEMIS-VERSION-001](../compatibility/versioning-policy.md); the artifact version (0.0.1) follows the release-set PATCH/MINOR rules separately.
4. Source text, prompts and human-readable strings are ASCII-only (`\t`, `\n`, `\r`, `\x20` to `\x7E`); a non-ASCII character in `prompt`, `seed_program`, `seed_files[].source` or `expected_stdout` is invalid.
5. Every hash is computed with `sha-256` over the canonical bytes of the named input. `corpus_sha256` and `seed_manifest_sha256` are bare 64-hex strings over the JCS bytes of the corpus manifest record and of the seed manifest record; `report_content_hash` is the versioned digest record `{canonicalization_version, hash_algorithm, digest}` of [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md) ([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)). §7 fixes both rules.
6. The oracle of every check kind is an operation of [THEMIS-AGENT-001](../agent/themis-agent-api.md) and the diagnostics it returns are the diagnostics envelope of schema `1.2` of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md) ([DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)). This artifact defines no oracle of its own.
7. The benchmark runs without any model call. Both arms of §5 are deterministic generators; an LLM arm, if added later, is a new arm id with the same corpus and seed manifest unchanged (§5.4).
8. While O-15 is OPEN, a report MUST be report-only: `thresholds.threshold_state` is `open_report_only`, `thresholds.decision_record` is `null`, `thresholds.rows` is empty and `thresholds.ac12_outcome` is `report_only`. A report that claims `ac12_outcome` `pass` or `fail` while O-15 is OPEN is invalid.

### 1.1 Mapping from the work item sketch to owning-specification names

Where the work item sketch and an owning document use different names, the owning document wins and this artifact records the mapping below.

| Sketch term | Field, name or location in this artifact | Authority |
|---|---|---|
| "8 metric set" | The eight keys of `arms[].metrics` in §4: `first_pass_parse_rate`, `first_pass_verification_success`, `generation_tokens`, `context_size`, `repair_iterations`, `regression_rate`, `build_time`, `verification_cost` | [THEMIS-LANG-LDS-001 §20 AC-12](../language/themis-language-design-spec.md) names the eight; §1 names `first-pass parse success` as a SHOULD, AC-12 names `first-pass parse rate`, so the AC-12 name is used |
| "first-pass verification success" | `first_pass_verification_success`: candidate 1 passes the whole check chain of the task, not only parse and type check | [THEMIS-LANG-LDS-001 §20 AC-12](../language/themis-language-design-spec.md) |
| "fixed seeds manifest" | `themis.benchmark_seed_manifest.v1` with seeds `101`, `202`, `303` | Seed values are the fixed seed set of [the grammar experiment plan §6.3](../../docs/plan/grammar-experiment-plan.md) taken as a plan-level choice of this artifact; a change requires a decision record and a new `seed_manifest_version` (§4) |
| "held-out seeds never reused in training" | `contamination_free_contest` stratum with `held_out: true` on every task of that stratum (§2, rule `BR-VR-10`) | WP-15 deliverables of [the build plan](../../docs/plan/build-plan.md); [grammar experiment plan §5](../../docs/plan/grammar-experiment-plan.md) |
| "corpus sealed theo version" | `corpus_version` with `sealed: true` and the `decision_record` rule `BR-VR-09` | WP-15; GATE-06 fail condition of [the build plan](../../docs/plan/build-plan.md) |
| "decision record DR-LDS-O15" | `thresholds.decision_record` and the `decision_record` member of the corpus and seed manifests | O-15 row of [Documentation Index §3.3](../documentation-index.md); record naming convention of [`docs/decisions/README.md`](../../docs/decisions/README.md). No such record exists yet; O-15 is OPEN |
| "baseline recorded after measurement (D4)" | No baseline constant is published here. A baseline is recorded as a report once measured: the fixed thresholds and the baseline report are named by the decision record that closes O-15 | WP-15 exit criteria; [THEMIS-LANG-LDS-001 §20 AC-12](../language/themis-language-design-spec.md) |
| "run record (`corpus_sha256`)" | `corpus_sha256` on the report plus `run_record {harness_version, harness_sha256, oracle, measured}` | §7 of this artifact |
| "an LLM arm that cannot run is recorded in limitations" | `summary.limitations[]`, a required non-empty array of ASCII strings | §6.3; WP-15 deliverables |

## 2. Corpus strata

The corpus is stratified into four closed strata. `stratum` is a closed enumeration of four names; a task belongs to exactly one stratum.

| `stratum` | Definition | Required shape of the task record |
|---|---|---|
| `unit_level` | Single-module tasks over small functions and mutations: the prompt names a small change to one function or one declaration of the module in `seed_program`. | `seed_files` absent; `expected_checks` contains a `parse`, a `typecheck`, a `tir_verify`, a `build` and a `run` check |
| `repository_level` | Multi-module compile and fix tasks: the task spans more than one module file and the module set must compile and run. | `seed_files` non-empty (1 to 8 module files); `seed_program` is the entry module file; `expected_checks` contains a `build` and a `run` check |
| `contamination_free_contest` | Held-out contest tasks: the task text and the seed program are written for this corpus version, appear in no other corpus version and MUST NOT be reused in training material or in a later corpus version. | `held_out: true` required; `expected_checks` contains a `parse` check |
| `terminal_agentic` | Terminal and agentic tasks performed as a multi-step session of edit, check and repair: the agent edits source, runs the task check chain, reads the diagnostic and repairs, and the task is solved when the check chain passes. | `max_repair_iterations` at least 1; `expected_checks` has at least two checks |

The stratum rules above are schema-enforced (`if`/`then` over `stratum`). The task fixture set of this artifact is a seed corpus with one task per stratum: `spec/benchmark/fixtures/task-contest-0001.json`, `task-repo-0001.json`, `task-terminal-0001.json` and `task-unit-0001.json`. The corpus manifest `spec/benchmark/fixtures/corpus.v0.0.1.json` seals exactly those four tasks under `corpus_version` `0.0.1`. The `corpus_version` `0.0.1` seed corpus fixes the corpus structure and the record shape; the decision record that closes O-15 fixes the baseline and the thresholds measured on this corpus.

## 3. Task record and sealed corpus manifest

### 3.1 Task record (`themis.benchmark_task.v1`)

| Member | Type | Rule |
|---|---|---|
| `record_kind` | string | `themis.benchmark_task.v1` |
| `schema_version` | string | `1.0` |
| `canonicalization_version` | string | `jcs-rfc8785-1` |
| `task_id` | string | Pattern `^task-[a-z0-9]+(-[a-z0-9]+)*$`; unique inside a corpus manifest |
| `stratum` | string | Closed enum of the four strata of §2 |
| `prompt` | string | ASCII, at least one character: the task specification in English |
| `seed_program` | string | ASCII; the starting ANS source of the task; empty string permitted for a write-from-scratch task |
| `seed_files` | array | Optional; permitted only in `repository_level` and required there; 1 to 8 members `{path, source}`; `path` is a relative `.themis` path with no leading slash and no `..` segment |
| `held_out` | boolean | Permitted only in `contamination_free_contest` and required there; its value is the constant `true` |
| `expected_checks` | array | One or more check records of §3.2; at least one check with `expect: pass` |
| `max_repair_iterations` | integer | `0` to `5`; `5` is the iteration cap of the benchmark (the cap of [the grammar experiment plan §6.5](../../docs/plan/grammar-experiment-plan.md)); `terminal_agentic` requires at least `1` |

A task record is identified by `task_sha256`, the SHA-256 of the JCS canonical bytes of the task record, recorded in the corpus manifest.

### 3.2 Check record and oracle mapping

`expected_checks[]` is the oracle of the task: each member states one check of the check chain and the expected outcome.

| Member | Type | Rule |
|---|---|---|
| `check_id` | string | Pattern `^chk-[a-z0-9]+(-[a-z0-9]+)*$`; unique inside a task |
| `kind` | string | Closed enum `parse`, `typecheck`, `tir_verify`, `build`, `run` |
| `expect` | string | Closed enum `pass`, `fail` |
| `expected_exit_code` | integer or null | Integer on a `run` check; `null` on every other kind |
| `expected_stdout` | string or null | ASCII or `null`; only a `run` check may carry a string |

The oracle operation of each kind is an operation of [THEMIS-AGENT-001](../agent/themis-agent-api.md):

| `kind` | Oracle operation | Pass condition |
|---|---|---|
| `parse` | `parse_validate` | `result.valid` is `true` and `result.diagnostics` is empty |
| `typecheck` | `run_compiler` with `target` `tir` | `result.success` is `true`: the pipeline (parse, type check, ownership, borrow, region, scope, effect, capability, error model, lowering) emits no diagnostic |
| `tir_verify` | `run_verifier` over the canonical TIR of the candidate | `result.success` is `true`; a non-canonical TIR is rejected before verification |
| `build` | `run_compiler` with `target` `native-arm64` | `result.success` is `true` and `result.artifact_hash` is not `null` |
| `run` | execution of the built artifact by the harness (`run_tests` where the task carries a test suite, otherwise the harness run oracle) | exit code equals `expected_exit_code` and stdout equals `expected_stdout` when `expected_stdout` is not `null` |

A check with `expect: fail` passes when its pass condition is false. A task is solved for an arm when every check of `expected_checks` passes for the arm's final candidate.

### 3.3 Corpus manifest (`themis.benchmark_corpus.v1`)

| Member | Type | Rule |
|---|---|---|
| `record_kind`, `schema_version`, `canonicalization_version` | string | `themis.benchmark_corpus.v1`, `1.0`, `jcs-rfc8785-1` |
| `corpus_version` | string | `0.<minor>.<patch>`; this artifact publishes `0.0.1` |
| `sealed` | boolean | Constant `true` |
| `decision_record` | string or null | `null` only for `corpus_version` `0.0.1`; a decision-record identifier `DR-<DOMAIN>-<ID>` for every other version |
| `strata_counts` | object | Closed object over the four stratum names, each an integer count equal to the number of tasks of that stratum |
| `task_count` | integer | Equal to the length of `tasks` |
| `tasks` | array | Members `{task_id, task_sha256}`, ordered by `task_id` ascending; `task_sha256` is the SHA-256 of the JCS canonical bytes of the task record |

`corpus_sha256` of a report is the SHA-256 of the JCS canonical bytes of the corpus manifest record.

The seal rule (GATE-06 fail condition, WP-15 exit criteria): the corpus is sealed under its `corpus_version`. A change to any task record, to the corpus manifest or to the seed manifest creates a new `corpus_version` (or `seed_manifest_version`) and MUST carry a decision record that names it; a corpus or seed manifest other than `0.0.1` without a `decision_record` is invalid (`BR-VR-09`, `BR-VR-11`). A changed corpus or seed without a new decision record fails GATE-06.

## 4. Seed manifest and deterministic derivation

### 4.1 Seed manifest (`themis.benchmark_seed_manifest.v1`)

| Member | Type | Rule |
|---|---|---|
| `record_kind`, `schema_version`, `canonicalization_version` | string | `themis.benchmark_seed_manifest.v1`, `1.0`, `jcs-rfc8785-1` |
| `seed_manifest_version` | string | `0.<minor>.<patch>`; this artifact publishes `0.0.1` |
| `decision_record` | string or null | `null` only for `seed_manifest_version` `0.0.1`; a decision-record identifier for every other version |
| `seeds` | array | Three distinct integers, each `1` to `65535`; this artifact fixes `[101, 202, 303]` |
| `derivation` | object | Closed: `rule_id` `task-seed-v1`, `task_index_base` `0`, `formula` `task_seed = 1 + ((seed * 2654435761 + task_index) mod 2147483647)` |
| `prng` | object | Closed: `rule_id` `xorshift32-v1`, `state_bits` `32`, `shifts` `[13, 17, 5]` |

`seed_manifest_sha256` of a report is the SHA-256 of the JCS canonical bytes of the seed manifest record.

### 4.2 Derivation rule `task-seed-v1`

For a corpus with tasks in the manifest order of `tasks[]` (index `task_index` starting at `0`), the per-task seed of a run for seed `s` is

    task_seed = 1 + ((s * 2654435761 + task_index) mod 2147483647)

The result lies in `[1, 2147483647]` and is never `0`, so the PRNG state is never the absorbing state of xorshift. Sample values fixed by the rule:

| `seed` | `task_index` | `task_seed` |
|---:|---:|---:|
| 101 | 0 | 1810039634 |
| 101 | 1 | 1810039635 |
| 202 | 0 | 1472595620 |
| 303 | 0 | 1135151606 |

### 4.3 PRNG rule `xorshift32-v1`

State is an unsigned 32-bit integer initialised to `task_seed`. One draw applies, in order, `state ^= state << 13`, `state ^= state >> 17`, `state ^= state << 5` over 32-bit unsigned arithmetic and returns `state`. A draw is consumed in a fixed order: candidate index first, then the draw slots of the candidate in the order fixed by the arm (§5). No other source of randomness is permitted in an arm, and no wall-clock value may seed, select or order a candidate.

The seed manifest is fixed: a change to `seeds`, `derivation` or `prng` creates a new `seed_manifest_version` with a decision record, and the corpus stays unchanged.

## 5. Arms

### 5.1 Closed arm set

The arm set is closed at two arm ids for report schema version `1.0`. A report MUST contain exactly one arm row for each id, and the two `arm_definition` booleans are fixed per arm:

| `arm_id` | `context_contains_syntax_reference` | `diagnostics_available_for_repair` |
|---|---|---|
| `syntax_reference_arm` | `true` | `true` |
| `cold_start_arm` | `false` | `false` |

Both arms are deterministic template generators. Neither arm calls a model, a network endpoint or any source of randomness other than the seed manifest and the PRNG rule of §4.3.

### 5.2 `syntax_reference_arm`

- **Inputs (context).** `prompt`, `seed_program`, `seed_files` in path order, the grammar reference text of [THEMIS-GRAMMAR-REF-001](../grammar/grammar-reference.md) (the deterministic grammar reference of the V1 grammar artifact), the diagnostic template id list of that reference and the closed diagnostic code catalogue with remediation grades of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md) schema `1.2`. The rendered context string is the prompt, then the grammar reference text, then the seed source in path order, joined by a single newline in that order.
- **Candidate generation.** Candidate 1 is produced by instantiating candidate text from the grammar-reference template lines of the reference (the `Module`, `Fn`, `Types`, `Expr`, `Stmt`, `Scope`, `Pattern` lines and the special-case lines of the reference); the generator is a pure function of the task and `task_seed` and MUST be identical across two runs on the same inputs.
- **Repair.** Repair candidate `k` is selected from the structured diagnostics of candidate `k-1` only: the diagnostic `code` (schema `1.2`), `span`, `expected`, `actual` and `remediation` grade select the rewrite, and a repair MUST NOT be selected by a blind draw. A repair that clears the triggering diagnostic without introducing a diagnostic of the same or higher severity is counted as a recovered repair.
- **Termination.** The first candidate whose check chain of §3.2 passes ends the task; otherwise the arm stops at the task's `max_repair_iterations`.

### 5.3 `cold_start_arm`

- **Inputs (context).** `prompt`, `seed_program` and `seed_files` in path order only. The grammar reference text, the diagnostic template id list and the diagnostic catalogue are NOT part of the context; the rendered context string is the prompt, then the seed source in path order, joined by a single newline.
- **Candidate generation.** Candidate 1 is produced by a deterministic generator seeded from `task_seed` over seed templates extracted from the task's own `seed_program` and `seed_files`; it is a pure function of the task and `task_seed` and MUST be identical across two runs on the same inputs.
- **Repair.** Repair candidate `k` is a blind reseed of the generator: the PRNG is advanced by the rule of §4.3 and a new candidate is produced. Diagnostics may be recorded in the task row (for the metrics) but MUST NOT select the next candidate.
- **Termination.** As §5.2.

### 5.4 Adding an arm

An LLM arm or any other arm is added as a new arm id and a new record schema version (`schema_version` bumps). The corpus manifest (`corpus_version`, `corpus_sha256`) and the seed manifest (`seed_manifest_version`, `seed_manifest_sha256`) stay unchanged: an arm NEVER changes the corpus or the seeds, and a changed corpus or seed with a new arm still requires the decision record of §3.3.

## 6. Report template and thresholds shape

### 6.1 Report record (`themis.benchmark_report.v1`)

| Member | Type | Rule |
|---|---|---|
| `record_kind`, `schema_version`, `canonicalization_version` | string | `themis.benchmark_report.v1`, `1.0`, `jcs-rfc8785-1` |
| `report_id` | string | Pattern `^report-[a-z0-9]+(-[a-z0-9]+)*$` |
| `corpus_version`, `corpus_sha256` | string | Bound to the sealed corpus manifest; `corpus_sha256` is recomputed by `check-benchmark.py` |
| `seed_manifest_version`, `seed_manifest_sha256` | string | Bound to the fixed seed manifest; `seed_manifest_sha256` is recomputed by `check-benchmark.py` |
| `seeds` | array | Equal to the `seeds` of the seed manifest |
| `run_record` | object | Closed: `harness_version` (ASCII), `harness_sha256` (64-hex or `null`), `oracle` (closed: `compiler_revision`, `tir_schema_version`, `verifier_ruleset`, `diagnostics_schema_version`, `agent_api_schema_version`), `measured` (closed: `recorded_at_utc`, `host`) |
| `thresholds` | object | The thresholds shape of §6.2 |
| `arms` | array | Exactly two rows, one per arm id of §5.1; order is not significant (each row is identified by `arm_id`) |
| `summary` | object | Closed: `corpus_task_count`, `strata_task_counts`, `solved_counts` (one count per arm id), `limitations[]` (1 to 16 ASCII strings) |
| `report_content_hash` | object | The digest record of §7 |

Each arm row (`arms[]`) has exactly five members:

- `arm_id` - closed enum of §5.1.
- `arm_definition` - `{context_contains_syntax_reference, diagnostics_available_for_repair}`, the fixed pair of §5.1.
- `metrics` - object with exactly the eight metric keys of §4; each value `{unit, class, aggregate}`.
- `measured` - `{metrics: {build_time, verification_cost}}`, each a metric aggregate; the arm-level values of the two measured-class metrics.
- `tasks[]` - one row per corpus task, in the corpus manifest order of `tasks[]`:

| Task row member | Type | Rule |
|---|---|---|
| `task_id` | string | Equals the corpus manifest task at the same index |
| `stratum` | string | Equals that task's `stratum` |
| `attempt1` | object | `{parsed, verified, diagnostic_codes[]}`: outcome of candidate 1; `diagnostic_codes[]` are the codes of the diagnostics emitted by the check chain of candidate 1, in ascending code order |
| `repair_iterations` | integer | `0` to `5`; `0` when candidate 1 verified; equals the task's `max_repair_iterations` when the task is not solved |
| `solved` | boolean | Every check of `expected_checks` passes for the final candidate |
| `generation_tokens` | integer | ws-token count of every candidate text the arm submitted for the task (§6.3) |
| `context_size` | integer | ws-token count of the arm context string of §5 (§6.3) |
| `baseline_checks`, `regressed_checks` | integer | The task's baseline check count and the number of those checks the final candidate breaks (§6.3, `regression_rate`) |
| `regression_rate` | object | `{numerator, denominator, value}` with numerator `regressed_checks`, denominator `baseline_checks`, value rounded to six decimal places |
| `measured` | object | Closed: `build_time_ms`, `verifier_calls`, `verifier_cpu_ms`, `verifier_peak_rss_bytes` |

### 6.2 Thresholds shape

`thresholds` is a closed object `{threshold_state, decision_record, ac12_outcome, rows}`; a row is `{metric, operator, threshold}` with `metric` one of the eight names of §4, `operator` in the closed set `ge`, `le`, `lt`, `gt`, `eq`, and `threshold` a number.

| `threshold_state` | `decision_record` | `rows` | `ac12_outcome` |
|---|---|---|---|
| `open_report_only` | `null` | empty | `report_only` |
| `fixed` | a decision-record identifier `DR-<DOMAIN>-<ID>`, expected to be the record that closes O-15 | exactly eight rows, one per metric, distinct `metric` values | `pass` or `fail` |

The rule published by WP-15 and GATE-06: **the thresholds table has values only after the decision record that closes O-15 is written (`DR-LDS-O15`). Until then the benchmark is report-only and AC-12 cannot pass.** A report with `threshold_state` `open_report_only` that names a decision record, carries a threshold row or claims a pass or fail outcome is invalid (`BR-VR-16`); a report with `threshold_state` `fixed` without a decision record or with fewer than eight rows is invalid. An evaluation of a `fixed` thresholds record MUST name the decision record that fixed it, and the threshold row for a measured-class metric (`build_time`, `verification_cost`) is evaluated against the arm's `measured.metrics` value.

### 6.3 Metric definitions, formulas and measurement

Notation: `N` is the corpus task count. Per task `i`: `p_i` is `attempt1.parsed`, `v_i` is `attempt1.verified`, `g_i` is `generation_tokens`, `c_i` is `context_size`, `r_i` is `repair_iterations`, `b_i` is `baseline_checks`, `x_i` is `regressed_checks`, `B_i` is `measured.build_time_ms`, `C_i` is `measured.verifier_cpu_ms`, `K_i` is `measured.verifier_calls`. Every arm-level metric is the exact rational `numerator / denominator` over the corpus, and `value` is `k / n` rounded to six decimal places (round half to even).

The token counting rule `ws-token-1`: one token is a maximal run of non-whitespace ASCII characters (`\t`, `\n`, `\r`, `\x20` are whitespace); the count of a text is the number of such runs. The count is defined on the candidate text and the context string, not on a provider usage field.

| Metric | Formula | Measure and oracle | Unit | Class |
|---|---|---|---|---|
| `first_pass_parse_rate` | `|{i: p_i}| / N` | `p_i` is `true` when the `parse` oracle of §3.2 passes on candidate 1 with zero diagnostics | fraction | deterministic |
| `first_pass_verification_success` | `|{i: v_i}| / N` | `v_i` is `true` when every check of `expected_checks` passes on candidate 1 | fraction | deterministic |
| `generation_tokens` | `sum_i g_i / N` | `g_i` is the `ws-token-1` count of candidate 1 and of every repair candidate the arm submitted for task `i`, summed; tokens are counted from the candidate text, not from a provider usage record | tokens | deterministic |
| `context_size` | `sum_i c_i / N` | `c_i` is the `ws-token-1` count of the arm context string of §5.2 or §5.3 | tokens | deterministic |
| `repair_iterations` | `sum_i r_i / N` | `r_i` is `0` when candidate 1 passes the check chain, the index of the first passing candidate minus one otherwise, and equals the task's `max_repair_iterations` when no candidate passes (`solved` false) | count | deterministic |
| `regression_rate` | `sum_i x_i / sum_i b_i` | `b_i` is the number of baseline checks of task `i`: the checks of `expected_checks` with `expect: pass` that pass on the task's seed program and seed files; `x_i` is the number of those baseline checks that fail on the final candidate of the arm. A solved task has `x_i` `0` | fraction | deterministic |
| `build_time` | `sum_i B_i / N` | `B_i` is the wall-clock milliseconds spent in the `build` oracle (`run_compiler` with `target` `native-arm64`) for task `i` over candidate 1 and the repair candidates submitted; `B_i` is `0` when the task has no `build` check | milliseconds | measured |
| `verification_cost` | `sum_i C_i / N` | `C_i` is the CPU milliseconds spent in the `run_verifier` oracle for task `i` over candidate 1 and the repair candidates submitted; the verifier call count `K_i` is recorded per task row and is not mixed into this metric | milliseconds | measured |

Determinism classes: the six deterministic metrics MUST be identical across two runs on the same corpus, seeds, oracle identity and harness version; their values live in the hashed body of the report. The two measured metrics (`build_time`, `verification_cost`) are wall-clock and CPU measurements; their aggregates live under a member literally named `measured` and are excluded from `report_content_hash` (§7). No measured value may be written outside a `measured` object.

The report template example `spec/benchmark/fixtures/report.template.open.json` is a template record, not a benchmark result: its `run_record.harness_version` is `0.0.0-template`, its thresholds state is `open_report_only`, and its `summary.limitations[]` states that no benchmark run has been executed at THEMIS-BENCH-001 v0.0.1. A measured benchmark report with real values is produced by WP-15 when the benchmark is run; the baseline and the thresholds are fixed by the decision record that closes O-15.

### 6.4 Per-arm aggregate derivation (what a consumer can recompute)

The eight arm-level `metrics` values and the two `measured.metrics` values are derived from the arm's `tasks[]` rows by the formulas of §6.3; `check-benchmark.py` recomputes every aggregate from the rows. A row set whose aggregates do not match its rows is invalid (`BR-VR-15`). `summary.corpus_task_count`, `summary.strata_task_counts` and `summary.solved_counts` are derived from the corpus manifest and the task rows.

## 7. Reproducibility and run record

1. **Fixed inputs.** A report is a function of: the corpus manifest (`corpus_version`, `corpus_sha256`), the seed manifest (`seed_manifest_version`, `seed_manifest_sha256`), the oracle identity (`run_record.oracle`), the harness (`run_record.harness_version`, `run_record.harness_sha256`) and the arm set of §5.1. It is a function of nothing else.
2. **Identical content.** Two runs over the same fixed inputs produce an identical report body and an identical `report_content_hash`. Every member whose key is `measured` (the arm `measured`, the task row `measured` and `run_record.measured`) is excluded from the hash; wall-clock type members (`build_time_ms`, `verifier_cpu_ms`, `verifier_peak_rss_bytes`, `recorded_at_utc`) MUST appear only inside a `measured` object.
3. **Hash rule.** `report_content_hash` is the digest record over the SHA-256 of the JCS canonical bytes of the report with `report_content_hash` removed and with every member named `measured` removed at every depth. The same rule is implemented in `check-benchmark.py`, which recomputes the hash of every report fixture.
4. **Ordering.** Task rows follow the corpus manifest `tasks[]` order; `diagnostic_codes` are sorted ascending; arms are identified by `arm_id` (the array order is not significant and is not part of any comparison). No other ordering may depend on a run.
5. **No wall-clock outside `measured`.** `recorded_at_utc` and `host` live in `run_record.measured`. A deterministic member that differs between two runs on the same inputs is a harness defect and the report is invalid; the harness version is bumped.
6. **Run record.** `run_record` binds the harness and the oracle to the report: `harness_version` and `harness_sha256` identify the executable definition of the arms, and `oracle` pins the compiler revision, TIR schema version, verifier ruleset, diagnostics schema version and agent API schema version the report was measured with. A change of any oracle member starts a new report series; results from different oracle identities are never pooled.
7. **Seal and change.** The seal rule of §3.3 applies to reports too: a report whose `corpus_sha256`, `seed_manifest_sha256`, `corpus_version` or `seed_manifest_version` does not match the sealed inputs is invalid (`BR-VR-13`).

## 8. Validation rules and conformance IDs

### 8.1 Validation rules

| Rule | Statement |
|---|---|
| `BR-VR-01` | Every object is closed-world; an unknown member is rejected at validation |
| `BR-VR-02` | Every record carries `record_kind`, `schema_version` `1.0` and `canonicalization_version` `jcs-rfc8785-1`; a record kind outside the closed set of four is rejected |
| `BR-VR-03` | `task_id` matches the task pattern; `stratum` is a member of the closed four-name enum |
| `BR-VR-04` | `prompt`, `seed_program`, `seed_files[].source`, `expected_stdout`, `limitations[]` are ASCII-only; `prompt` is non-empty |
| `BR-VR-05` | `expected_checks` is non-empty; `kind` and `expect` are closed enums; a `run` check carries an integer `expected_exit_code`; a non-`run` check carries `expected_exit_code` `null` and `expected_stdout` `null` |
| `BR-VR-06` | `seed_files` is permitted only in `repository_level` and required there; 1 to 8 members; `path` is relative and ends in `.themis` |
| `BR-VR-07` | `held_out` is permitted only in `contamination_free_contest` and required there; its value is `true` |
| `BR-VR-08` | `max_repair_iterations` is an integer `0` to `5`; `terminal_agentic` requires at least `1`; `terminal_agentic` carries at least two checks; `unit_level` carries a `parse`, `typecheck`, `tir_verify`, `build` and `run` check; `repository_level` carries a `build` and a `run` check; `contamination_free_contest` carries a `parse` check |
| `BR-VR-09` | A corpus manifest has `sealed: true`; `decision_record` is `null` only for `corpus_version` `0.0.1` and a decision-record identifier `DR-<DOMAIN>-<ID>` for every other version; `task_count` equals the length of `tasks`; `strata_counts` equal the counted strata of the tasks; `tasks` is ordered by `task_id` ascending; `task_sha256` equals the SHA-256 of the JCS canonical bytes of the task record |
| `BR-VR-10` | A `contamination_free_contest` task is held out: its `prompt` and `seed_program` are unique to its corpus version and MUST NOT be reused in a later corpus version or in training material; `held_out` is `true` |
| `BR-VR-11` | A seed manifest has three distinct seeds in `1` to `65535`, the fixed `derivation` and `prng` members, and the same `decision_record` rule as the corpus manifest (`null` only for version `0.0.1`) |
| `BR-VR-12` | A report names the sealed inputs: `corpus_version`, `corpus_sha256`, `seed_manifest_version`, `seed_manifest_sha256` and `seeds` equal the corpus and seed manifest publication |
| `BR-VR-13` | A report binds to the sealed inputs by hash: `corpus_sha256` equals the SHA-256 of the JCS bytes of the corpus manifest; `seed_manifest_sha256` equals the SHA-256 of the JCS bytes of the seed manifest |
| `BR-VR-14` | A report has exactly two arms, one per arm id of §5.1, with the fixed `arm_definition` pair |
| `BR-VR-15` | Each arm has one task row per corpus task in corpus manifest order, with the task's `stratum`; the eight arm aggregates and the two measured aggregates equal the formulas of §6.3 applied to the rows; `attempt1.verified` true implies `repair_iterations` `0` and `solved` true; `solved` false implies `repair_iterations` equals the task's `max_repair_iterations`; `solved` true implies `regressed_checks` `0` |
| `BR-VR-16` | `thresholds.threshold_state` `open_report_only` has `decision_record` `null`, empty `rows` and `ac12_outcome` `report_only`; `fixed` has a decision-record identifier, exactly eight rows over the eight distinct metric names and `ac12_outcome` `pass` or `fail`; while O-15 is OPEN a `fixed` thresholds record MUST NOT be published |
| `BR-VR-17` | `report_content_hash` equals the digest record over the JCS bytes of the report body with `report_content_hash` and every member named `measured` removed; it is invariant under member order of the input object |
| `BR-VR-18` | Wall-clock type members (`*_ms`, `*_bytes`, `*_utc`) appear only inside a `measured` object; no measured value appears in the hashed body |
| `BR-VR-19` | `summary.corpus_task_count`, `summary.strata_task_counts` and `summary.solved_counts` equal the values derived from the corpus manifest and the arm task rows; `summary.limitations` is a non-empty array of ASCII strings |
| `BR-VR-20` | `run_record` carries a non-empty `harness_version`, a 64-hex `harness_sha256` or `null`, the closed `oracle` object and the closed `measured` object; `oracle.agent_api_schema_version` is `1.0` and `oracle.diagnostics_schema_version` is `1.2` for the published interface |

### 8.2 Conformance IDs

| ID | Demonstration |
|---|---|
| `BR-01` | Schema check: the JSON Schema validates under draft 2020-12 and every object is closed |
| `BR-02` | Task fixtures for all four strata validate; every stratum rule of §2 is enforced by a negative probe |
| `BR-03` | Corpus manifest `0.0.1` validates; `task_sha256` equals the SHA-256 of every task record; `corpus_sha256` recomputes |
| `BR-04` | Seed manifest validates; `seed_manifest_sha256` recomputes; the derivation samples of §4.2 recompute from the `formula` member and the PRNG draws are deterministic |
| `BR-05` | Report template validates; `corpus_sha256` and `seed_manifest_sha256` equal the recomputed hashes of the fixtures |
| `BR-06` | Thresholds shape: an open report is `report_only` with empty rows and a null decision record; every fixed-shape negative probe is rejected |
| `BR-07` | Report arms: exactly the two arm ids with the fixed `arm_definition` pair; a missing, duplicated or mismatched arm is rejected |
| `BR-08` | Task rows: one per corpus task in manifest order; every aggregate of §6.3 recomputes from the rows |
| `BR-09` | Reproducibility: `report_content_hash` recomputes from the report body, is invariant under member reordering, and changes when a deterministic member changes |
| `BR-10` | Measured separation: every measured value lives under a `measured` member; the hash does not cover it; a measured-named member outside `measured` is rejected |
| `BR-11` | Summary derivation: `corpus_task_count`, `strata_task_counts` and `solved_counts` recompute from the corpus and the rows |
| `BR-12` | Negative probes: one probe for every MUST rule of §8.1, all rejected by schema or by a semantic check |

## 9. Examples

### 9.1 Task record, `unit_level` stratum

```json
{
  "record_kind": "themis.benchmark_task.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "task_id": "task-unit-0001",
  "stratum": "unit_level",
  "prompt": "Unit task: change the body of add_two so that it returns the sum of its two Int parameters. The module must parse, type check, pass TIR verification, build natively and run with the expected output 3.",
  "seed_program": "module bench_unit_0001 id \"bench.unit.0001\" generation 1 aliasing tree_borrows termination abort do\n  fn add_two(a: Int, b: Int) -> Int effects none do\n    ret 0\n  end\n  fn main() -> Int effects none do\n    ret add_two(1, 2)\n  end\nend\n",
  "expected_checks": [
    {
      "check_id": "chk-parse-01",
      "kind": "parse",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    },
    {
      "check_id": "chk-type-01",
      "kind": "typecheck",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    },
    {
      "check_id": "chk-tir-01",
      "kind": "tir_verify",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    },
    {
      "check_id": "chk-build-01",
      "kind": "build",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    },
    {
      "check_id": "chk-run-01",
      "kind": "run",
      "expect": "pass",
      "expected_exit_code": 0,
      "expected_stdout": "3"
    }
  ],
  "max_repair_iterations": 5
}
```

### 9.2 Task record, `repository_level` stratum

```json
{
  "record_kind": "themis.benchmark_task.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "task_id": "task-repo-0001",
  "stratum": "repository_level",
  "prompt": "Two-module task: the entry module must compute the scaled total of its two Int parameters by calling scale in the helper module. The helper module is complete. Fix the entry module so that the module set type checks, builds and runs with the expected output 12.",
  "seed_program": "module bench_repo_0001_entry id \"bench.repo.0001.entry\" generation 1 aliasing tree_borrows termination abort do\n  fn compute_total(a: Int, b: Int) -> Int effects none do\n    ret 0\n  end\nend\n",
  "seed_files": [
    {
      "path": "bench_repo_0001_helper.themis",
      "source": "module bench_repo_0001_helper id \"bench.repo.0001.helper\" generation 1 aliasing tree_borrows termination abort do\n  fn scale(a: Int) -> Int effects none do\n    ret a mul 2\n  end\nend\n"
    }
  ],
  "expected_checks": [
    {
      "check_id": "chk-type-01",
      "kind": "typecheck",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    },
    {
      "check_id": "chk-build-01",
      "kind": "build",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    },
    {
      "check_id": "chk-run-01",
      "kind": "run",
      "expect": "pass",
      "expected_exit_code": 0,
      "expected_stdout": "12"
    }
  ],
  "max_repair_iterations": 5
}
```

### 9.3 Task record, `contamination_free_contest` stratum

```json
{
  "record_kind": "themis.benchmark_task.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "task_id": "task-contest-0001",
  "stratum": "contamination_free_contest",
  "prompt": "Held-out contest task: change the body of scale_value so that it returns three times its Int parameter. The module must parse and type check with zero diagnostics. The task text and the seed program are unique to this corpus version and are never reused in a later corpus version or in training material.",
  "seed_program": "module bench_contest_0001 id \"bench.contest.0001\" generation 1 aliasing tree_borrows termination abort do\n  fn scale_value(a: Int) -> Int effects none do\n    ret a\n  end\nend\n",
  "held_out": true,
  "expected_checks": [
    {
      "check_id": "chk-parse-01",
      "kind": "parse",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    },
    {
      "check_id": "chk-type-01",
      "kind": "typecheck",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    }
  ],
  "max_repair_iterations": 5
}
```

### 9.4 Task record, `terminal_agentic` stratum

```json
{
  "record_kind": "themis.benchmark_task.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "task_id": "task-terminal-0001",
  "stratum": "terminal_agentic",
  "prompt": "Terminal agentic task: in a terminal session, edit the module so that add_one returns its argument plus one and main returns 3. After every edit run the check command, read the diagnostic and repair. Edit, check and repair are separate steps; the task is solved when the check command exits zero with output 3, and at most three repair steps are allowed.",
  "seed_program": "module bench_terminal_0001 id \"bench.terminal.0001\" generation 1 aliasing tree_borrows termination abort do\n  fn add_one(a: Int) -> Int effects none do\n    ret a\n  end\n  fn main() -> Int effects none do\n    ret 0\n  end\nend\n",
  "expected_checks": [
    {
      "check_id": "chk-type-01",
      "kind": "typecheck",
      "expect": "pass",
      "expected_exit_code": null,
      "expected_stdout": null
    },
    {
      "check_id": "chk-run-01",
      "kind": "run",
      "expect": "pass",
      "expected_exit_code": 0,
      "expected_stdout": "3"
    }
  ],
  "max_repair_iterations": 3
}
```

### 9.5 Sealed corpus manifest, `corpus_version` `0.0.1`

```json
{
  "record_kind": "themis.benchmark_corpus.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "corpus_version": "0.0.1",
  "sealed": true,
  "decision_record": null,
  "strata_counts": {
    "unit_level": 1,
    "repository_level": 1,
    "contamination_free_contest": 1,
    "terminal_agentic": 1
  },
  "task_count": 4,
  "tasks": [
    {
      "task_id": "task-contest-0001",
      "task_sha256": "0bbe7fb6a8f2bc0d16fd7633730b840d18da022e3b668cd0446ba7f20dff1213"
    },
    {
      "task_id": "task-repo-0001",
      "task_sha256": "96ae591ab3f418103e799b6a1dceb0b8d7a53dd040cb8bc0058eeda61dd16bbc"
    },
    {
      "task_id": "task-terminal-0001",
      "task_sha256": "07657c9ff09d6fbbd89c0ebad10042b60c5677e832514514e7d0029be0b23494"
    },
    {
      "task_id": "task-unit-0001",
      "task_sha256": "6a804986388421e503c339464bcc5e1868dabd499d6be611baa099f9d11d8c0f"
    }
  ]
}
```

### 9.6 Fixed seed manifest, `seed_manifest_version` `0.0.1`

```json
{
  "record_kind": "themis.benchmark_seed_manifest.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "seed_manifest_version": "0.0.1",
  "decision_record": null,
  "seeds": [
    101,
    202,
    303
  ],
  "derivation": {
    "rule_id": "task-seed-v1",
    "task_index_base": 0,
    "formula": "task_seed = 1 + ((seed * 2654435761 + task_index) mod 2147483647)"
  },
  "prng": {
    "rule_id": "xorshift32-v1",
    "state_bits": 32,
    "shifts": [
      13,
      17,
      5
    ]
  }
}
```

### 9.7 Report template (open thresholds, report-only)

This record is the template shape with `threshold_state` `open_report_only`. Its values illustrate the report shape only; the `summary.limitations[]` of the record states that no benchmark run has been executed at THEMIS-BENCH-001 v0.0.1.

```json
{
  "record_kind": "themis.benchmark_report.v1",
  "schema_version": "1.0",
  "canonicalization_version": "jcs-rfc8785-1",
  "report_id": "report-template-001",
  "corpus_version": "0.0.1",
  "corpus_sha256": "982fbe9a2aacd2c4a74d72e73ed36afdde9247dd67d9a255f683a61d430e4261",
  "seed_manifest_version": "0.0.1",
  "seed_manifest_sha256": "5a4ffb8072a842df0d1c85b0ef02a3a3fcab8b0e1c229827f4e42cb89b2c08a8",
  "seeds": [
    101,
    202,
    303
  ],
  "run_record": {
    "harness_version": "0.0.0-template",
    "harness_sha256": null,
    "oracle": {
      "compiler_revision": "template",
      "tir_schema_version": "0.0.8",
      "verifier_ruleset": "themis-verify.obligations.v2 0.1.0",
      "diagnostics_schema_version": "1.2",
      "agent_api_schema_version": "1.0"
    },
    "measured": {
      "recorded_at_utc": "2026-12-31T00:00:00Z",
      "host": "template"
    }
  },
  "thresholds": {
    "threshold_state": "open_report_only",
    "decision_record": null,
    "ac12_outcome": "report_only",
    "rows": []
  },
  "arms": [
    {
      "arm_id": "syntax_reference_arm",
      "arm_definition": {
        "context_contains_syntax_reference": true,
        "diagnostics_available_for_repair": true
      },
      "metrics": {
        "first_pass_parse_rate": {
          "unit": "fraction",
          "class": "deterministic",
          "aggregate": {
            "numerator": 4,
            "denominator": 4,
            "value": 1.0
          }
        },
        "first_pass_verification_success": {
          "unit": "fraction",
          "class": "deterministic",
          "aggregate": {
            "numerator": 2,
            "denominator": 4,
            "value": 0.5
          }
        },
        "generation_tokens": {
          "unit": "tokens",
          "class": "deterministic",
          "aggregate": {
            "numerator": 198,
            "denominator": 4,
            "value": 49.5
          }
        },
        "context_size": {
          "unit": "tokens",
          "class": "deterministic",
          "aggregate": {
            "numerator": 1006,
            "denominator": 4,
            "value": 251.5
          }
        },
        "repair_iterations": {
          "unit": "count",
          "class": "deterministic",
          "aggregate": {
            "numerator": 3,
            "denominator": 4,
            "value": 0.75
          }
        },
        "regression_rate": {
          "unit": "fraction",
          "class": "deterministic",
          "aggregate": {
            "numerator": 0,
            "denominator": 9,
            "value": 0.0
          }
        },
        "build_time": {
          "unit": "milliseconds",
          "class": "measured",
          "aggregate": null
        },
        "verification_cost": {
          "unit": "milliseconds",
          "class": "measured",
          "aggregate": null
        }
      },
      "measured": {
        "metrics": {
          "build_time": {
            "numerator": 34,
            "denominator": 4,
            "value": 8.5
          },
          "verification_cost": {
            "numerator": 38,
            "denominator": 4,
            "value": 9.5
          }
        }
      },
      "tasks": [
        {
          "task_id": "task-contest-0001",
          "stratum": "contamination_free_contest",
          "attempt1": {
            "parsed": true,
            "verified": true,
            "diagnostic_codes": []
          },
          "repair_iterations": 0,
          "solved": true,
          "generation_tokens": 26,
          "context_size": 214,
          "baseline_checks": 2,
          "regressed_checks": 0,
          "regression_rate": {
            "numerator": 0,
            "denominator": 2,
            "value": 0.0
          },
          "measured": {
            "build_time_ms": 0,
            "verifier_calls": 1,
            "verifier_cpu_ms": 3,
            "verifier_peak_rss_bytes": 12582912
          }
        },
        {
          "task_id": "task-repo-0001",
          "stratum": "repository_level",
          "attempt1": {
            "parsed": true,
            "verified": false,
            "diagnostic_codes": [
              "TYP-MISMATCH"
            ]
          },
          "repair_iterations": 2,
          "solved": true,
          "generation_tokens": 112,
          "context_size": 318,
          "baseline_checks": 2,
          "regressed_checks": 0,
          "regression_rate": {
            "numerator": 0,
            "denominator": 2,
            "value": 0.0
          },
          "measured": {
            "build_time_ms": 14,
            "verifier_calls": 3,
            "verifier_cpu_ms": 22,
            "verifier_peak_rss_bytes": 20971520
          }
        },
        {
          "task_id": "task-terminal-0001",
          "stratum": "terminal_agentic",
          "attempt1": {
            "parsed": true,
            "verified": false,
            "diagnostic_codes": []
          },
          "repair_iterations": 1,
          "solved": true,
          "generation_tokens": 41,
          "context_size": 268,
          "baseline_checks": 1,
          "regressed_checks": 0,
          "regression_rate": {
            "numerator": 0,
            "denominator": 1,
            "value": 0.0
          },
          "measured": {
            "build_time_ms": 11,
            "verifier_calls": 1,
            "verifier_cpu_ms": 9,
            "verifier_peak_rss_bytes": 16777216
          }
        },
        {
          "task_id": "task-unit-0001",
          "stratum": "unit_level",
          "attempt1": {
            "parsed": true,
            "verified": true,
            "diagnostic_codes": []
          },
          "repair_iterations": 0,
          "solved": true,
          "generation_tokens": 19,
          "context_size": 206,
          "baseline_checks": 4,
          "regressed_checks": 0,
          "regression_rate": {
            "numerator": 0,
            "denominator": 4,
            "value": 0.0
          },
          "measured": {
            "build_time_ms": 9,
            "verifier_calls": 1,
            "verifier_cpu_ms": 4,
            "verifier_peak_rss_bytes": 10485760
          }
        }
      ]
    },
    {
      "arm_id": "cold_start_arm",
      "arm_definition": {
        "context_contains_syntax_reference": false,
        "diagnostics_available_for_repair": false
      },
      "metrics": {
        "first_pass_parse_rate": {
          "unit": "fraction",
          "class": "deterministic",
          "aggregate": {
            "numerator": 2,
            "denominator": 4,
            "value": 0.5
          }
        },
        "first_pass_verification_success": {
          "unit": "fraction",
          "class": "deterministic",
          "aggregate": {
            "numerator": 0,
            "denominator": 4,
            "value": 0.0
          }
        },
        "generation_tokens": {
          "unit": "tokens",
          "class": "deterministic",
          "aggregate": {
            "numerator": 512,
            "denominator": 4,
            "value": 128.0
          }
        },
        "context_size": {
          "unit": "tokens",
          "class": "deterministic",
          "aggregate": {
            "numerator": 447,
            "denominator": 4,
            "value": 111.75
          }
        },
        "repair_iterations": {
          "unit": "count",
          "class": "deterministic",
          "aggregate": {
            "numerator": 15,
            "denominator": 4,
            "value": 3.75
          }
        },
        "regression_rate": {
          "unit": "fraction",
          "class": "deterministic",
          "aggregate": {
            "numerator": 2,
            "denominator": 9,
            "value": 0.222222
          }
        },
        "build_time": {
          "unit": "milliseconds",
          "class": "measured",
          "aggregate": null
        },
        "verification_cost": {
          "unit": "milliseconds",
          "class": "measured",
          "aggregate": null
        }
      },
      "measured": {
        "metrics": {
          "build_time": {
            "numerator": 42,
            "denominator": 4,
            "value": 10.5
          },
          "verification_cost": {
            "numerator": 91,
            "denominator": 4,
            "value": 22.75
          }
        }
      },
      "tasks": [
        {
          "task_id": "task-contest-0001",
          "stratum": "contamination_free_contest",
          "attempt1": {
            "parsed": false,
            "verified": false,
            "diagnostic_codes": [
              "SYN-EXPECTED-TOKEN"
            ]
          },
          "repair_iterations": 5,
          "solved": false,
          "generation_tokens": 186,
          "context_size": 98,
          "baseline_checks": 2,
          "regressed_checks": 1,
          "regression_rate": {
            "numerator": 1,
            "denominator": 2,
            "value": 0.5
          },
          "measured": {
            "build_time_ms": 0,
            "verifier_calls": 6,
            "verifier_cpu_ms": 21,
            "verifier_peak_rss_bytes": 12582912
          }
        },
        {
          "task_id": "task-repo-0001",
          "stratum": "repository_level",
          "attempt1": {
            "parsed": true,
            "verified": false,
            "diagnostic_codes": [
              "TYP-MISMATCH"
            ]
          },
          "repair_iterations": 5,
          "solved": false,
          "generation_tokens": 168,
          "context_size": 142,
          "baseline_checks": 2,
          "regressed_checks": 1,
          "regression_rate": {
            "numerator": 1,
            "denominator": 2,
            "value": 0.5
          },
          "measured": {
            "build_time_ms": 19,
            "verifier_calls": 6,
            "verifier_cpu_ms": 41,
            "verifier_peak_rss_bytes": 20971520
          }
        },
        {
          "task_id": "task-terminal-0001",
          "stratum": "terminal_agentic",
          "attempt1": {
            "parsed": true,
            "verified": false,
            "diagnostic_codes": []
          },
          "repair_iterations": 2,
          "solved": true,
          "generation_tokens": 84,
          "context_size": 121,
          "baseline_checks": 1,
          "regressed_checks": 0,
          "regression_rate": {
            "numerator": 0,
            "denominator": 1,
            "value": 0.0
          },
          "measured": {
            "build_time_ms": 13,
            "verifier_calls": 3,
            "verifier_cpu_ms": 17,
            "verifier_peak_rss_bytes": 16777216
          }
        },
        {
          "task_id": "task-unit-0001",
          "stratum": "unit_level",
          "attempt1": {
            "parsed": false,
            "verified": false,
            "diagnostic_codes": [
              "SYN-EXPECTED-TOKEN"
            ]
          },
          "repair_iterations": 3,
          "solved": true,
          "generation_tokens": 74,
          "context_size": 86,
          "baseline_checks": 4,
          "regressed_checks": 0,
          "regression_rate": {
            "numerator": 0,
            "denominator": 4,
            "value": 0.0
          },
          "measured": {
            "build_time_ms": 10,
            "verifier_calls": 4,
            "verifier_cpu_ms": 12,
            "verifier_peak_rss_bytes": 10485760
          }
        }
      ]
    }
  ],
  "summary": {
    "corpus_task_count": 4,
    "strata_task_counts": {
      "unit_level": 1,
      "repository_level": 1,
      "contamination_free_contest": 1,
      "terminal_agentic": 1
    },
    "solved_counts": {
      "syntax_reference_arm": 4,
      "cold_start_arm": 2
    },
    "limitations": [
      "Template example only: no benchmark run has been executed at THEMIS-BENCH-001 v0.0.1; the values illustrate the report shape and are not measurements.",
      "Thresholds are OPEN under O-15: the report is report-only and AC-12 cannot pass until the decision record closing O-15 is written."
    ]
  },
  "report_content_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "hash_algorithm": "sha-256",
    "digest": "91216403138d27842fa16d6d9eeaf662440842279eafd300f068d0cf27f0f915"
  }
}
```

## 10. Recorded design decisions

The following decisions are recorded here so that a later reader does not take them for borrowed rules:

1. **Four record kinds, one schema version.** Task, corpus manifest, seed manifest and report are one family under record schema version `1.0`, selected by the root `oneOf` of the schema. A change to any record shape bumps `schema_version`; the artifact version follows the release-set PATCH/MINOR rules separately.
2. **Corpus manifest references task records by hash.** The manifest carries `{task_id, task_sha256}` rather than copies of the tasks, so a task record is a standalone record and the seal is one hash over the manifest plus one hash per task.
3. **`corpus_sha256` and `seed_manifest_sha256` are bare SHA-256 hex strings**, kept from the work item sketch; `report_content_hash` uses the versioned digest record of D-01. Both hashes are computed over the JCS canonical bytes of the named record ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)).
4. **The `decision_record` member is `null` only for version `0.0.1`.** Version `0.0.1` is the initial publication of this artifact, which is itself the act that publishes the corpus and the seeds; every later corpus or seed version needs a decision record, which encodes the GATE-06 fail condition without inventing a decision record that does not exist yet.
5. **Seeds `101`, `202`, `303`** are the fixed seed set of the grammar experiment plan, reused as a plan-level choice; the derivation formula and the PRNG rule are fixed by this artifact so that two harness implementations produce the same per-task seeds. The PRNG is xorshift32 because it is three shifts over 32-bit state with no library dependency and no hidden state.
6. **`first_pass_verification_success` is the whole check chain**, matching the AC-12 name `first-pass verification success`; the §1 SHOULD wording `first-pass parse success` is covered by `first_pass_parse_rate`.
7. **Six deterministic metrics and two measured metrics.** `build_time` and `verification_cost` are wall-clock and CPU measurements and are the only metric values excluded from `report_content_hash`; they live under `measured` members so that one rule - remove every member named `measured` - defines the deterministic body. The deterministic report is identical across two runs; the measured values are recorded, not hashed.
8. **`regression_rate` baseline is the seed state.** A task's baseline checks are the `expect: pass` checks that pass on its seed program and seed files; a regression is a baseline check the final candidate breaks. A solved task cannot regress, so `x_i` is `0` when `solved` is `true`.
9. **Arms are deterministic template generators, not models.** The contrast measured is the two-arm contrast of WP-15: the reference arm sees the grammar reference and the diagnostic catalogue and repairs from structured diagnostics; the cold-start arm sees neither and reseeds blindly from the seed manifest PRNG. An LLM arm is a later arm id; the corpus and seed manifest do not change.
10. **The oracle is the agent interface.** Every check kind names an operation of THEMIS-AGENT-001 rather than a private benchmark harness operation, so the benchmark measures the same surface the agent sees; the diagnostics are schema `1.2` of THEMIS-DIAG-REG-001.
11. **The thresholds table has replacement values only after O-15 closes.** The `fixed` state is schema-valid so that the report that closes O-15 can be validated, but rule `BR-VR-16` forbids publishing a `fixed` thresholds record while O-15 is OPEN; the artifact version that first carries a `fixed` report is the one published with the decision record.
12. **No benchmark result is published here.** The report fixture is a template; its `harness_version` is `0.0.0-template` and its limitations state that no run has executed. A measured report requires the harness of WP-15 and is a separate publication.

## 11. Compatibility and revision history

| Artifact version | Date | Change |
|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication: task record `themis.benchmark_task.v1` with the four-strata enumeration, sealed corpus manifest `themis.benchmark_corpus.v1` at `corpus_version` `0.0.1`, fixed seed manifest `themis.benchmark_seed_manifest.v1` at `seed_manifest_version` `0.0.1` (seeds `101`, `202`, `303`, derivation `task-seed-v1`, PRNG `xorshift32-v1`), the eight-metric set with formulas and oracles, the two deterministic arms `syntax_reference_arm` and `cold_start_arm`, report template `themis.benchmark_report.v1` with the open thresholds shape and report-only rule, the reproducibility and content-hash rules, validation rules `BR-VR-01` to `BR-VR-20`, conformance IDs `BR-01` to `BR-12`, the JSON Schema `spec/benchmark/themis-benchmark.schema.json`, seven fixture records and the check tool `spec/benchmark/check-benchmark.py`. |

The artifact is version 0.0.1 and its record schema version is 1.0. A future change to a record follows [THEMIS-VERSION-001](../compatibility/versioning-policy.md); any field addition or removal bumps `schema_version` ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)). O-15 remains OPEN: this artifact fixes no threshold and AC-12 cannot pass until the decision record that closes O-15 is written.
