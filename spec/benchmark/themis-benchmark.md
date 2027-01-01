# Themis Agent Benchmark Companion Artifact

**Document ID:** THEMIS-BENCH-001
**Version:** 0.0.5
**Record schema version:** 1.0 (task, corpus, seed manifest, schema 1.0 report) and 2.0 (schema 2.0 report with the model-backed arm)
**Release set:** 0.0.66
**Date:** 1 January 2027
**Status:** Normative companion artifact
**Authority:** Agent benchmark corpus strata, task and report record schemas, fixed seed manifest, the eight-metric set, the two deterministic arms and the model-backed arm, the external model runner protocol, report templates, the fixed pass thresholds of DR-LDS-O15, reproducibility rules and the report seed rule for [THEMIS-LANG-LDS-001 §1 and §20 AC-12](../language/themis-language-design-spec.md); WP-15, WP-33
**Owner:** Language Design Specification ([THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md))
**Decision records:** O-15 DECIDED by [`DR-LDS-O15`](../../docs/decisions/DR-LDS-O15.md) (fixed thresholds, corpus and seeds); shared canonical JSON serialization [DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md) (D-19); digest record [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) (D-01); diagnostics schema [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md) (D-12)
**Schema file:** [`spec/benchmark/themis-benchmark.schema.json`](themis-benchmark.schema.json)
**Fixtures:** `spec/benchmark/fixtures/`
**Check tool:** [`spec/benchmark/check-benchmark.py`](check-benchmark.py)
**Record kinds:** `themis.benchmark_corpus.v1`, `themis.benchmark_task.v1`, `themis.benchmark_seed_manifest.v1`, `themis.benchmark_report.v1`, `themis.benchmark_report.v2`

This document is written in English and is ASCII-only. It is the companion artifact that WP-15 of the build plan and [THEMIS-LANG-LDS-001 §1 and §20 AC-12](../language/themis-language-design-spec.md) require for the agent benchmark: a versioned corpus with fixed strata, a task record, a sealed corpus manifest, a fixed seed manifest, the eight-metric set with formulas and oracles, two deterministic arms that need no model call, the model-backed arm driven through an external runner process, the report templates, the thresholds shape with the fixed threshold table of [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md), the reproducibility rules and the report seed rule. It is the benchmark surface of WP-15 (Stage D) and WP-33 (V1.1/V1.2 closure): the thresholds are fixed by the decision record and restated in §6.2; the formulas and the oracle definitions are owned by §3.2, §5 and §6.3.

## 0. Purpose

[THEMIS-LANG-LDS-001 §20 AC-12](../language/themis-language-design-spec.md) requires a fixed corpus, seeds and baseline and reports `first-pass parse rate`, `first-pass verification success`, `generation tokens`, `context size`, `repair iterations`, `regression rate`, `build time` and `verification cost`, and states that pass thresholds are fixed by a decision record before the criterion can pass. [THEMIS-LANG-LDS-001 §1](../language/themis-language-design-spec.md) states the same measurement obligation as a SHOULD over the same metrics. WP-15 requires the fixed, versioned corpus across four strata, the fixed seeds and baseline, the metric set, a syntax-reference arm and a cold-start arm, the decision record closing O-15 and the benchmark report template; its exit criteria state that a changed corpus or seed without a new decision record is the GATE-06 fail condition.

O-15 is DECIDED by [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md). The decision record fixes the eight metric thresholds, the sealed harness corpus `v1`, the fixed seeds `1`, `2` and `3` and the seed-1 baseline; §6.2 of this artifact publishes the shape of the evaluated thresholds table, restates the eight fixed rows and fixes the evaluation rule of the candidate arm. The recorded baseline evaluation of AC-12 in DR-LDS-O15 revision 1 is `pass` on the candidate arm (`cold_start_arm`): the candidate arm meets all eight rows on the recorded seed-1 report. The gate verdict is recorded by the gate process of the build plan and is not defined here.

This artifact publishes the record layer for that obligation:

| Record kind | Record | Section |
|---|---|---|
| `themis.benchmark_task.v1` | One benchmark task: stratum, prompt, seed program, expected checks, repair cap | §2, §3 |
| `themis.benchmark_corpus.v1` | Sealed corpus manifest: corpus version, strata counts, task references and task hashes | §3 |
| `themis.benchmark_seed_manifest.v1` | Fixed seed manifest: seeds, task-seed derivation and PRNG rule | §4 |
| `themis.benchmark_report.v1` | Benchmark report of the two deterministic arms: corpus and seed binding, run record, fixed thresholds table, per-arm metrics and per-task rows, content hash | §6, §7 |
| `themis.benchmark_report.v2` | Benchmark report of the two deterministic arms plus the model-backed arm: corpus and seed binding, run record, `model_run` identity and transcript hash, fixed thresholds table evaluated on the model arm, per-arm metrics and per-task rows, content hash | §6, §7 |

What this artifact does not do: it does not write a decision record and it does not change a value fixed by [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md) (a change to a threshold row, a seed, the corpus or a metric definition needs a new decision record and a revision of this artifact); it does not itself call a language model and publishes no real-model baseline (the model-backed arm is an external runner protocol and a deterministic stub for CI, not a model, and a real-model report is a separate publication), and it does not redefine the compiler or verifier oracle (that oracle is the agent interface of [THEMIS-AGENT-001](../agent/themis-agent-api.md) and the components it delegates to). The owning specification (Language Design) remains the normative definition of §1 and AC-12. If this artifact and an owning specification differ, the owning specification wins.

## 1. Normative terms, ownership and mapping

The normative terms MUST, MUST NOT, SHOULD, SHOULD NOT, MAY and MAY NOT have the meanings of [THEMIS-LANG-LDS-001 §0.1](../language/themis-language-design-spec.md). A record that violates a MUST rule of this artifact or of an owning specification is invalid under §8.

1. Every record is canonical JSON under `jcs-rfc8785-1` with UTF-8 without BOM ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)). Numbers are serialized with the ECMAScript `Number::toString` rules of RFC 8785 (an integral value carries no fractional part, negative zero serializes as `0`, and an exponent form is used only outside the RFC 8785 range; non-finite numbers have no canonical form and are rejected). Every object in the schema is closed-world: an unknown member MUST be rejected at validation, never ignored.
2. Every record carries `record_kind`, `schema_version` and `canonicalization_version`. For benchmark record schema version `1.0` the value of `canonicalization_version` is `jcs-rfc8785-1`. A record missing a version member, or naming an unsupported value, is invalid.
3. `schema_version` is the version of this record schema (`1.0`), not the release-set version and not the artifact version. A change to any field of a record bumps `schema_version` under [THEMIS-VERSION-001](../compatibility/versioning-policy.md); the artifact version (0.0.5) follows the release-set PATCH/MINOR rules separately.
4. Source text, prompts and human-readable strings are ASCII-only (`\t`, `\n`, `\r`, `\x20` to `\x7E`); a non-ASCII character in `prompt`, `seed_program`, `seed_files[].source` or `expected_stdout` is invalid.
5. Every hash is computed with `sha-256` over the canonical bytes of the named input. `corpus_sha256` and `seed_manifest_sha256` are bare 64-hex strings over the JCS bytes of the corpus manifest record and of the seed manifest record; `report_content_hash` is the versioned digest record `{canonicalization_version, hash_algorithm, digest}` of [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md) ([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)). §7 fixes both rules, including the members excluded from the hashed body.
6. The oracle of every check kind is an operation of [THEMIS-AGENT-001](../agent/themis-agent-api.md) and the diagnostics it returns are the diagnostics envelope of schema `1.2` of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md) ([DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)). This artifact defines no oracle of its own.
7. The harness itself makes no model call and no network request. The two deterministic arms of §5.1 to §5.3 are template generators; the model-backed arm `model_runner_arm` added by report schema version 2.0 (§5.5) is generated by an external runner process the operator starts with `--model-runner <cmd>` (§5.6). The built-in `--model-runner stub` is a deterministic protocol baseline and is not a language model; the corpus and seed manifest are unchanged by the arm.
8. O-15 is DECIDED by [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md). A report published under this artifact carries `thresholds.threshold_state` `fixed`, `thresholds.decision_record` `DR-LDS-O15`, the eight evaluated rows of §6.2 with their candidate-arm `value` and `outcome`, and `thresholds.ac12_outcome` `pass` or `fail`. `thresholds.threshold_state` `open_report_only` (decision record `null`, empty rows, `ac12_outcome` `report_only`) remains a valid record shape for a report produced before the decision record and is not the shape of a report evaluated under the fixed thresholds; a report that claims `pass` or `fail` while `threshold_state` is `open_report_only` is invalid.

### 1.1 Mapping from the work item sketch to owning-specification names

Where the work item sketch and an owning document use different names, the owning document wins and this artifact records the mapping below.

| Sketch term | Field, name or location in this artifact | Authority |
|---|---|---|
| "8 metric set" | The eight keys of `arms[].metrics` in §4: `first_pass_parse_rate`, `first_pass_verification_success`, `generation_tokens`, `context_size`, `repair_iterations`, `regression_rate`, `build_time`, `verification_cost` | [THEMIS-LANG-LDS-001 §20 AC-12](../language/themis-language-design-spec.md) names the eight; §1 names `first-pass parse success` as a SHOULD, AC-12 names `first-pass parse rate`, so the AC-12 name is used |
| "first-pass verification success" | `first_pass_verification_success`: candidate 1 passes the whole check chain of the task, not only parse and type check | [THEMIS-LANG-LDS-001 §20 AC-12](../language/themis-language-design-spec.md) |
| "fixed seeds manifest" | `themis.benchmark_seed_manifest.v1` with seeds `101`, `202`, `303` | Seed values are the fixed seed set of [the grammar experiment plan §6.3](../../docs/plan/grammar-experiment-plan.md) taken as a plan-level choice of this artifact; a change requires a decision record and a new `seed_manifest_version` (§4) |
| "held-out seeds never reused in training" | `contamination_free_contest` stratum with `held_out: true` on every task of that stratum (§2, rule `BR-VR-10`) | WP-15 deliverables of [the build plan](../../docs/plan/build-plan.md); [grammar experiment plan §5](../../docs/plan/grammar-experiment-plan.md) |
| "corpus sealed theo version" | `corpus_version` with `sealed: true` and the `decision_record` rule `BR-VR-09` | WP-15; GATE-06 fail condition of [the build plan](../../docs/plan/build-plan.md) |
| "decision record DR-LDS-O15" | `thresholds.decision_record` and the `decision_record` member of the corpus and seed manifests | O-15 row of [Documentation Index §3.3](../documentation-index.md); record naming convention of [`docs/decisions/README.md`](../../docs/decisions/README.md). The record exists: [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md) is DECIDED and fixes the eight threshold rows |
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

The stratum rules above are schema-enforced (`if`/`then` over `stratum`). The task fixture set of this artifact is a seed corpus with one task per stratum: `spec/benchmark/fixtures/task-contest-0001.json`, `task-repo-0001.json`, `task-terminal-0001.json` and `task-unit-0001.json`. The corpus manifest `spec/benchmark/fixtures/corpus.v0.0.1.json` seals exactly those four tasks under `corpus_version` `0.0.1`. The `corpus_version` `0.0.1` seed corpus fixes the corpus structure and the record shape; the decision record that closed O-15 ([DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md)) fixes the baseline and the thresholds measured on this corpus.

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

The arm set is closed at two arm ids for report schema version `1.0`. A report MUST contain exactly one arm row for each id, and the two `arm_definition` booleans are fixed per arm. Only a two-arm run produces a `themis.benchmark_report.v1` record: a single-arm run of the harness CLI (`themis-bench run --arm <arm_id>`) emits a partial run artifact with one arm row, it is not a report record, it fails report schema version `1.0` validation and `BR-VR-14`, and it MUST NOT be published as an AC-12 report.

| `arm_id` | `context_contains_syntax_reference` | `diagnostics_available_for_repair` |
|---|---|---|
| `syntax_reference_arm` | `true` | `true` |
| `cold_start_arm` | `false` | `false` |

Both arms are deterministic template generators. Neither arm calls a model, a network endpoint or any source of randomness other than the seed manifest and the PRNG rule of §4.3.

Report schema version 2.0 (§6.1.1) extends the arm set with one model-backed arm id, `model_runner_arm` (§5.5), and keeps the two deterministic arms as reference baselines. A schema 2.0 report MUST carry exactly three arm rows, one per id of `{syntax_reference_arm, cold_start_arm, model_runner_arm}`; a two-arm run remains a `themis.benchmark_report.v1` record. `--arm` and `--both` cannot be combined with `--model-runner`: the schema 2.0 record is always a three-arm record, and there is no single-arm partial schema 2.0 artifact.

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

### 5.5 `model_runner_arm` (report schema 2.0)

- **Inputs (context).** The same rendered context string as `syntax_reference_arm` (§5.2): `prompt`, the grammar reference text, then the seed source in path order, joined by a single newline in that order. The runner also receives the structured diagnostics of the previous candidate attempt: the harness sends the sorted `attempt1`-style diagnostic codes and the previous candidate text on attempt `k > 0`.
- **Candidate generation.** Candidate `k` is the candidate object returned by the external runner for request `k` (§5.6): a full replacement source for the entry module and for each seed file in path order. The harness does not edit the candidate: it evaluates the returned sources with the oracle of §3.2 and counts `generation_tokens` with `ws-token-1` over the returned candidate text (§6.3). A runner that returns a differently named, missing or extra file is a protocol error and the run fails.
- **Repair.** The runner decides candidate `k` from its own state and from the request fields `attempt`, `diagnostic_codes` and `previous_candidate`. The harness never draws a PRNG value for this arm; the PRNG rule of §4.3 is not used by the model arm.
- **Termination.** As §5.2: the first candidate whose check chain passes ends the task, otherwise the arm stops at the task's `max_repair_iterations`.
- **Model identity.** Every runner response carries `model_identity {model_id, model_version, provider}`; the identity MUST be identical in every response of one run. The report records the identity of the first response in `model_run.model_identity`; a changed identity fails the run.
- **Deterministic stub.** `--model-runner stub` uses the built-in deterministic stub runner, which answers the same protocol in process with the recipe expansion of the seeded task sources. Its report is a protocol, schema and threshold baseline recorded in the report `summary.limitations[]`; it is not a real language-model baseline and MUST NOT be cited as one. The external fixture `spec/benchmark/model-runner-stub.py` implements the same stub strategy as a separate process for CI protocol tests.

### 5.6 External model runner protocol `themis-bench-runner-v1`

The harness starts `--model-runner <cmd>` once per run as `sh -c <cmd>`, with the runner's stdin and stdout connected and its stderr discarded. For each candidate attempt `k` of each task, in corpus manifest order, the harness writes one canonical JSON request line (RFC 8785, `\n` terminated) to the runner's stdin and reads one JSON response line from the runner's stdout. The runner MUST answer exactly one response per request, in order, and exit with status 0 after its stdin reaches EOF. The harness closes stdin after the last request and fails the run on a closed stdout, an empty line, invalid JSON, a protocol violation or a non-zero exit status.

Request members (all required):

| Member | Type | Meaning |
|---|---|---|
| `protocol` | string | `themis-bench-runner-v1` |
| `kind` | string | `generate` |
| `task_id` | string | The corpus task id |
| `attempt` | integer | 0-based candidate index of the task |
| `max_repair_iterations` | integer | The task repair cap |
| `prompt` | string | Task prompt |
| `seed_program` | string | Seed entry-module source |
| `seed_files` | array | `{path, source}` of every seed file in path order (possibly empty) |
| `context` | string | Rendered context string of §5.5 |
| `diagnostic_codes` | array | Sorted diagnostic codes of the previous candidate for `attempt > 0`; empty on attempt 0 |
| `previous_candidate` | object or null | `{entry, files}` of the previous candidate for `attempt > 0`; `null` on attempt 0 |

Response members (all required, object closed):

| Member | Type | Meaning |
|---|---|---|
| `protocol` | string | `themis-bench-runner-v1` |
| `model_identity` | object | Closed `{model_id, model_version, provider}`, non-empty printable ASCII strings |
| `candidate` | object | Closed `{entry, files}`: ASCII entry source and `files[] {path, source}` in the same path order as the task `seed_files` (empty when the task has none) |
| `transcript` | array | Zero or more strings recording the model-visible transcript text of this exchange |

The harness hashes the canonical JSON of each request and each parsed response (`request_sha256`, `response_sha256`) and records one transcript entry per exchange in `model_run.transcript[]` in exchange order. `model_run.transcript_sha256` is the SHA-256 of the canonical JSON of that transcript array. A runner that adds an unknown member, changes the identity between responses or returns non-ASCII candidate source is a protocol error and fails the run with exit status 1.

## 6. Report template and thresholds shape

### 6.1 Report record (`themis.benchmark_report.v1`)

| Member | Type | Rule |
|---|---|---|
| `record_kind`, `schema_version`, `canonicalization_version` | string | `themis.benchmark_report.v1`, `1.0`, `jcs-rfc8785-1` |
| `report_id` | string | Pattern `^report-[a-z0-9]+(-[a-z0-9]+)*$` |
| `corpus_version`, `corpus_sha256` | string | Bound to the sealed corpus manifest; `corpus_sha256` is recomputed by `check-benchmark.py` |
| `seed_manifest_version`, `seed_manifest_sha256` | string | Bound to the fixed seed manifest; `seed_manifest_sha256` is recomputed by `check-benchmark.py` |
| `seeds` | array | Exactly one integer: the run seed of the report, and a member of the fixed `seeds` of the seed manifest. One report measures one run seed; the three manifest seeds are the fixed replication seeds of the manifest, not a set a single report averages (§4.1, §7.8) |
| `run_record` | object | Closed: `harness_version` (ASCII), `harness_sha256` (64-hex or `null`), `oracle` (closed: `compiler_revision`, `tir_schema_version`, `verifier_ruleset`, `diagnostics_schema_version`, `agent_api_schema_version`), `measured` (closed: `recorded_at_utc`, `host`) |
| `thresholds` | object | The thresholds shape of §6.2 |
| `arms` | array | Exactly two rows, one per arm id of §5.1; order is not significant (each row is identified by `arm_id`). A single-arm harness run (`--arm <arm_id>`) is a partial run artifact, not a report record (§5.1) |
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

#### 6.1.1 Report record schema version 2.0 (`themis.benchmark_report.v2`)

Report schema version 2.0 is the record of a run that adds the model-backed arm `model_runner_arm` (§5.5) to the two deterministic reference arms. It carries every member of the schema 1.0 report (§6.1) with the same shapes and bindings, plus `model_run`, and changes only the following:

| Member | Rule in schema version 2.0 |
|---|---|
| `record_kind`, `schema_version` | `themis.benchmark_report.v2`, `2.0`; `canonicalization_version` stays `jcs-rfc8785-1` |
| `report_id` | `report-seed-<seed>-arm-model` |
| `run_record` | Closed as §6.1; `harness_version` is `0.1.0` and `harness_sha256` is the schema 2.0 definition digest of §7.6 |
| `model_run` | Required closed object: `protocol_version` (`themis-bench-runner-v1`), `runner` (ASCII: the built-in label `stub` or the external command string), `model_identity` (closed `{model_id, model_version, provider}` of the first runner response), `transcript[]` (one `{task_id, attempt, request_sha256, response_sha256}` entry per exchange in exchange order), `transcript_sha256` (SHA-256 of the JCS bytes of `transcript[]`) |
| `arms` | Exactly three rows, one per id of `{syntax_reference_arm, cold_start_arm, model_runner_arm}`; the `arm_definition` pair is `{true, true}` for `syntax_reference_arm` and `model_runner_arm` and `{false, false}` for `cold_start_arm` |
| `thresholds` | Same closed shape, DR-LDS-O15 rows and operators; evaluated on the candidate arm `model_runner_arm` (§6.2) |
| `summary.solved_counts` | One count per each of the three arm ids; `corpus_task_count`, `strata_task_counts` and `limitations` as §6.1 |
| `report_content_hash` | The digest record of §7 over the schema 2.0 body; `model_run` and its transcript hashes are deterministic members and stay in the hashed body |

The task rows of `model_runner_arm` use the same closed row shape of §6.1; `attempt1` is the check-chain outcome of candidate 1 returned by the runner, and `repair_iterations` counts the runner candidates after candidate 1. `generation_tokens` is the `ws-token-1` count of every candidate text the runner returned for the task, and `context_size` is the `ws-token-1` count of the §5.5 context string. The measured metrics are measured around the same oracle calls. A schema 2.0 report records exactly one run of one runner at one run seed; a nondeterministic model therefore produces a different `transcript_sha256` and `report_content_hash` per run, and two-run reproducibility is claimed only for the deterministic stub runner.

### 6.2 Thresholds shape

`thresholds` is a closed object `{threshold_state, decision_record, ac12_outcome, rows}`; a row is `{metric, operator, threshold, value, outcome}` with `metric` one of the eight names of §6.3, `operator` in the closed set `ge`, `le`, `lt`, `gt`, `eq`, `threshold` a number, `value` a number or `null`, and `outcome` `pass` or `fail`.

| `threshold_state` | `decision_record` | `rows` | `ac12_outcome` |
|---|---|---|---|
| `open_report_only` | `null` | empty | `report_only` |
| `fixed` | a decision-record identifier `DR-<DOMAIN>-<ID>`; for the fixed table published here, `DR-LDS-O15` | exactly eight rows, one per metric, distinct `metric` values, each an evaluated row | `pass` or `fail` |

The fixed threshold table of [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md) ("Thresholds table (fixed)") is:

| `metric` | `operator` | `threshold` |
|---|---|---:|
| `first_pass_parse_rate` | `ge` | 0.875 |
| `first_pass_verification_success` | `ge` | 0.75 |
| `generation_tokens` | `le` | 60.0 |
| `context_size` | `le` | 800.0 |
| `repair_iterations` | `le` | 0.25 |
| `regression_rate` | `le` | 0.0 |
| `build_time` | `le` | 5.0 |
| `verification_cost` | `le` | 5.0 |

Evaluation rule (`BR-VR-16`, `BR-VR-23`): each row of a `fixed` thresholds record is evaluated on the **candidate arm** of the same report. In the closed two-arm report schema version `1.0` the candidate arm is `cold_start_arm` (`syntax_reference_arm` is the reference baseline reported alongside and is not the subject of the pass rule). In report schema version `2.0` the candidate arm is `model_runner_arm`; both deterministic arms are reference baselines only. A row is:

- `metric`: one of the eight metric names, each appearing once.
- `operator` and `threshold`: equal to the DR-LDS-O15 table above; a different table is the table of a different decision record and needs a revision of this artifact. Report schema version 2.0 carries the same eight rows and operators: the model arm changes the candidate arm, not the fixed table.
- `value`: the candidate arm's value of that metric in the same report: the `aggregate.value` of `arms[candidate].metrics[metric]` for a deterministic-class metric, and the `value` of `arms[candidate].measured.metrics[metric]` for a measured-class metric. In the closed two-arm report schema version `1.0` every report contains the candidate arm `cold_start_arm`, and in report schema version `2.0` every report contains the candidate arm `model_runner_arm`, so no threshold row of a valid `1.0` or `2.0` report has `value` `null`; a `1.0` or `2.0` report carrying a `null` row `value` is invalid. A `value` of `null` records that no candidate arm was measured and has `outcome` `fail`; it describes the evaluation of a partial run artifact that carries no candidate arm (a single-arm `syntax_reference_arm` run, §5.1), which is not a report record and is not a valid `themis.benchmark_report.v1` record.
- `outcome`: `pass` when the `value` satisfies the operator comparison against `threshold` (`ge` means `value >= threshold`, `le` means `value <= threshold`, and likewise for `gt`, `lt`, `eq`), else `fail`.

`ac12_outcome` is `pass` exactly when all eight row outcomes are `pass`; any `fail` row makes `ac12_outcome` `fail`. A report with `threshold_state` `open_report_only` that names a decision record, carries a threshold row or claims a `pass` or `fail` outcome is invalid. A `fixed` report without a decision record, with other than eight rows over the eight distinct metric names, or whose rows disagree with the table, the candidate-arm values or the `ac12_outcome` is invalid (`BR-VR-16`). The thresholds table has evaluated values only after the decision record that closes O-15 is written; O-15 is DECIDED by `DR-LDS-O15`, and a report evaluated for AC-12 under this artifact carries the `fixed` state. The evaluation is per report and per run seed: the recorded baseline evaluation is the seed-1 report named by DR-LDS-O15 and the seed-2 and seed-3 reports are replication observations evaluated by the same rule, never averaged.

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

Determinism classes: the six deterministic metrics MUST be identical across two runs on the same corpus, seeds, oracle identity and harness version; their values live in the hashed body of the report. The two measured metrics (`build_time`, `verification_cost`) are wall-clock and CPU measurements; their aggregates live under a member literally named `measured` and are excluded from `report_content_hash` (§7). No measured value may be written outside a `measured` object other than the `value` member of a threshold row for a measured-class metric, which is an evaluation cell of the thresholds table and carries its own exclusion rule (§7.3).

The report template examples are template records, not benchmark results: `spec/benchmark/fixtures/report.template.fixed.json` (schema 1.0) has `run_record.harness_version` `0.0.0-template` and the DR-LDS-O15 rows evaluated on its `cold_start_arm` row, and `spec/benchmark/fixtures/report.template.model.json` (schema 2.0) has `run_record.harness_version` `0.0.0-template`, a `model_run` object with the stub strategy identity and a four-entry template transcript, and the DR-LDS-O15 rows evaluated on its `model_runner_arm` row; both carry `summary.limitations[]` stating that no benchmark run has been executed at THEMIS-BENCH-001 v0.0.5. A measured benchmark report with real values is produced by the harness; the recorded baseline and the thresholds are fixed by DR-LDS-O15.

### 6.4 Per-arm aggregate derivation (what a consumer can recompute)

The eight arm-level `metrics` values and the two `measured.metrics` values are derived from the arm's `tasks[]` rows by the formulas of §6.3; `check-benchmark.py` recomputes every aggregate from the rows. A row set whose aggregates do not match its rows is invalid (`BR-VR-15`). `summary.corpus_task_count`, `summary.strata_task_counts` and `summary.solved_counts` are derived from the corpus manifest and the task rows.

## 7. Reproducibility and run record

1. **Fixed inputs.** A report is a function of: the corpus manifest (`corpus_version`, `corpus_sha256`), the seed manifest (`seed_manifest_version`, `seed_manifest_sha256`), the oracle identity (`run_record.oracle`), the harness (`run_record.harness_version`, `run_record.harness_sha256`) and the arm set of §5.1. It is a function of nothing else.
2. **Identical content.** Two runs over the same fixed inputs produce an identical report body and an identical `report_content_hash`. Every member whose key is `measured` (the arm `measured`, the task row `measured` and `run_record.measured`) is excluded from the hash; so is the `value` member of every threshold row whose `metric` is a measured-class metric (`build_time`, `verification_cost`), because that cell is a wall-clock value. In a schema 2.0 report the `model_run.model_identity`, `model_run.transcript` and `model_run.transcript_sha256` are deterministic members of the hashed body: for the deterministic stub runner two runs repeat the same report body and hash, while for a nondeterministic external model the transcript and therefore `report_content_hash` identify one run and are expected to differ between runs. Wall-clock type members (`build_time_ms`, `verifier_cpu_ms`, `verifier_peak_rss_bytes`, `recorded_at_utc`) MUST appear only inside a `measured` object; the measured-class threshold row `value` is the single evaluated cell that carries a wall-clock value outside a `measured` object and it is excluded from the hash.
3. **Hash rule.** `report_content_hash` is the digest record over the SHA-256 of the JCS canonical bytes (RFC 8785, including the ECMAScript number serialization of §1 rule 1) of the report with `report_content_hash` removed, with every member named `measured` removed at every depth, and with the `value` member of every threshold row for a measured-class metric removed. The same rule is implemented in `check-benchmark.py`, which recomputes the hash of every report fixture with an RFC 8785 serializer (UTF-16 key order, ECMAScript `Number::toString` numbers), checks that serializer against the RFC 8785 number vectors and against the pinned digest of the report template fixture `7100fdf6e9f2967a56eed6b64588af732302646ae91a44191fd1418fc9eea421`, and rejects a report that carries the superseded Python `json.dumps` digest `08e74c13597795341171dd83ecfa9773e1113ada311f47965dfc8938056cba4d`. The JSON examples of §9 are canonical RFC 8785: an integral number carries no fractional part (`1.0` is written `1`, `0.0` is written `0`).
4. **Ordering.** Task rows follow the corpus manifest `tasks[]` order; `diagnostic_codes` are sorted ascending; arms are identified by `arm_id` (the array order is not significant and is not part of any comparison). Threshold rows are identified by `metric` (the array order is not significant and is not part of any comparison; the eight rows are a set over the eight metric names). No other ordering may depend on a run.
5. **No wall-clock outside `measured`.** `recorded_at_utc` and `host` live in `run_record.measured`. A deterministic member that differs between two runs on the same inputs is a harness defect and the report is invalid; the harness version is bumped. The measured-class threshold row `value` is excluded from the hash for the same reason.
6. **Run record.** `run_record` binds the harness and the oracle to the report: `harness_version` and `harness_sha256` identify the executable definition of the arms, and `oracle` pins the compiler revision, TIR schema version, verifier ruleset, diagnostics schema version and agent API schema version the report was measured with. `harness_sha256` is a definition digest, not a build-artifact hash: it is the SHA-256 over the harness version string and the harness definition sources (the arm, oracle, metric, PRNG, corpus-loading and runner definitions), so a change to the harness version or to one of those definition sources changes the digest; a report names the digest of the harness that produced it (the exact byte layout is recorded in the annex of [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md)). A change of any oracle member starts a new report series; results from different oracle identities are never pooled. For report schema version `2.0` the harness version is `0.1.0` and the definition sources are the six schema 1.0 sources plus `model.rs`, `model_run.rs` and `report_v2.rs`; the byte layout of the definition digest is the same `themis-bench-harness` layout of the annex of [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md), with `version=0.1.0` and the nine files in that order. The schema 1.0 report keeps harness version `0.0.3` and the six-source digest unchanged.
7. **Seal and change.** The seal rule of §3.3 applies to reports too: a report whose `corpus_sha256`, `seed_manifest_sha256`, `corpus_version` or `seed_manifest_version` does not match the sealed inputs is invalid (`BR-VR-13`).
8. **Report seed rule.** A report measures exactly one run seed, recorded as the single element of `seeds`, and that seed is a member of the fixed `seeds` of the seed manifest. The thresholds evaluation of §6.2 belongs to that run seed: a report is never an average over seeds. DR-LDS-O15 fixes the thresholds against the seed-1 baseline and records the seed-2 and seed-3 runs as replication observations under the same rule.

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
| `BR-VR-12` | A report names the sealed inputs: `corpus_version`, `corpus_sha256`, `seed_manifest_version` and `seed_manifest_sha256` equal the corpus and seed manifest publication; `seeds` is exactly one integer and that run seed is a member of the fixed `seeds` of the seed manifest |
| `BR-VR-13` | A report binds to the sealed inputs by hash: `corpus_sha256` equals the SHA-256 of the JCS bytes of the corpus manifest; `seed_manifest_sha256` equals the SHA-256 of the JCS bytes of the seed manifest |
| `BR-VR-14` | A report has exactly two arms, one per arm id of §5.1, with the fixed `arm_definition` pair; a single-arm harness run (`--arm <arm_id>`) is a partial run artifact and is not a report record (§5.1) |
| `BR-VR-15` | Each arm has one task row per corpus task in corpus manifest order, with the task's `stratum`; the eight arm aggregates and the two measured aggregates equal the formulas of §6.3 applied to the rows; `attempt1.verified` true implies `repair_iterations` `0` and `solved` true; `solved` false implies `repair_iterations` equals the task's `max_repair_iterations`; `solved` true implies `regressed_checks` `0` |
| `BR-VR-16` | `thresholds.threshold_state` `open_report_only` has `decision_record` `null`, empty `rows` and `ac12_outcome` `report_only`; `fixed` has a decision-record identifier (the identifier of the eight-row table published here is `DR-LDS-O15`), exactly eight rows over the eight distinct metric names, each row `{metric, operator, threshold, value, outcome}`; every row `operator` and `threshold` equal the fixed table of §6.2; every row `value` equals the candidate arm's value of that metric in the same report (`cold_start_arm` for report schema version 1.0; a row `value` `null` is permitted only for a report record whose schema version admits an arm set with no candidate arm and such a row has `outcome` `fail`; in report schema version `1.0` every valid report carries its candidate arm `cold_start_arm`, so no row of a valid `1.0` report has `value` `null` and the `null` form arises only in a partial single-arm run artifact, which is not a report record (§5.1)); every row `outcome` equals the operator comparison of `value` against `threshold`; `ac12_outcome` is `pass` exactly when every row outcome is `pass`. O-15 is DECIDED by DR-LDS-O15, so a report evaluated for AC-12 under this artifact carries the `fixed` state. The check tool `check-benchmark.py` parses the fixed table live from `docs/decisions/DR-LDS-O15.md` rather than holding a copy, so a decision-record edit cannot leave the checker stale |
| `BR-VR-17` | `report_content_hash` equals the digest record over the JCS bytes (RFC 8785, ECMAScript numbers) of the report body with `report_content_hash` removed, every member named `measured` removed at every depth and the `value` member of every threshold row for a measured-class metric removed; it is invariant under member order of the input object |
| `BR-VR-18` | Wall-clock type members (`*_ms`, `*_bytes`, `*_utc`) appear only inside a `measured` object; the single exception is the `value` member of a threshold row for a measured-class metric, an evaluation cell of the thresholds table that is excluded from the hashed body; no other measured value appears in the hashed body |
| `BR-VR-19` | `summary.corpus_task_count`, `summary.strata_task_counts` and `summary.solved_counts` equal the values derived from the corpus manifest and the arm task rows; `summary.limitations` is a non-empty array of ASCII strings |
| `BR-VR-20` | `run_record` carries a non-empty `harness_version`, a 64-hex `harness_sha256` or `null`, the closed `oracle` object and the closed `measured` object; `harness_sha256` is a definition digest of the harness (harness version and harness definition sources; byte layout in the annex of DR-LDS-O15) and not a build-artifact hash; `oracle.agent_api_schema_version` is `1.0` and `oracle.diagnostics_schema_version` is `1.2` for the published interface |
| `BR-VR-21` | A schema 2.0 report has `record_kind` `themis.benchmark_report.v2`, `schema_version` `2.0`, exactly three arm rows `syntax_reference_arm`, `cold_start_arm` and `model_runner_arm` with the fixed `arm_definition` pairs (model arm `{true, true}`), binds the sealed corpus and seed manifest as `BR-VR-12`/`BR-VR-13`, and carries one run seed member of the fixed seed manifest |
| `BR-VR-22` | A schema 2.0 report has a closed `model_run {protocol_version, runner, model_identity, transcript, transcript_sha256}` with `protocol_version` `themis-bench-runner-v1`; `model_identity` is closed non-empty ASCII `{model_id, model_version, provider}`; `transcript[]` holds one closed `{task_id, attempt, request_sha256, response_sha256}` entry per exchange for every corpus task in corpus manifest order with consecutive attempts starting at 0 and 64-hex request and response digests; `transcript_sha256` equals the SHA-256 of the JCS bytes of `transcript[]` |
| `BR-VR-23` | In a schema 2.0 report the `fixed` thresholds rows have the DR-LDS-O15 `operator` and `threshold` values, each row `value` equals the `model_runner_arm` candidate value of that metric in the same report, each `outcome` equals the operator comparison, and `ac12_outcome` is `pass` exactly when all eight rows pass |
| `BR-VR-24` | In a schema 2.0 report each arm has one task row per corpus task in manifest order with the task stratum, the eight deterministic and two measured aggregates recompute from the rows as `BR-VR-15`, `run_record` obeys `BR-VR-20` with harness version `0.1.0`, and `report_content_hash` obeys `BR-VR-17` with `model_run` in the hashed body |
| `BR-VR-25` | In a schema 2.0 report `summary.corpus_task_count`, `summary.strata_task_counts` and the three-arm `summary.solved_counts` derive from the corpus and the arm rows; `summary.limitations` is 1 to 16 ASCII strings and names the DR-LDS-O15 candidate arm `model_runner_arm`; the stub baseline limitation is present when `model_run.runner` is `stub` |

### 8.2 Conformance IDs

| ID | Demonstration |
|---|---|
| `BR-01` | Schema check: the JSON Schema validates under draft 2020-12 and every object is closed |
| `BR-02` | Task fixtures for all four strata validate; every stratum rule of §2 is enforced by a negative probe |
| `BR-03` | Corpus manifest `0.0.1` validates; `task_sha256` equals the SHA-256 of every task record; `corpus_sha256` recomputes |
| `BR-04` | Seed manifest validates; `seed_manifest_sha256` recomputes; the derivation samples of §4.2 recompute from the `formula` member and the PRNG draws are deterministic |
| `BR-05` | Report template validates; `corpus_sha256` and `seed_manifest_sha256` equal the recomputed hashes of the fixtures |
| `BR-06` | Thresholds shape: a `fixed` report carries the eight DR-LDS-O15 rows with their candidate-arm `value` and `outcome` and an `ac12_outcome` that matches the row outcomes; the `open_report_only` shape is accepted and is rejected when it names a decision record, carries a row or claims a `pass` or `fail` outcome; every fixed-shape negative probe is rejected |
| `BR-07` | Report arms: exactly the two arm ids with the fixed `arm_definition` pair; a missing, duplicated or mismatched arm is rejected |
| `BR-08` | Task rows: one per corpus task in manifest order; every aggregate of §6.3 recomputes from the rows |
| `BR-09` | Reproducibility: `report_content_hash` recomputes from the report body under the RFC 8785 number rules and the exclusion rule (every `measured` member and the measured-class threshold row `value`), is invariant under member reordering, and changes when a deterministic member changes |
| `BR-10` | Measured separation: every measured value lives under a `measured` member; the hash does not cover it; a measured-named member outside `measured` is rejected |
| `BR-11` | Summary derivation: `corpus_task_count`, `strata_task_counts` and `solved_counts` recompute from the corpus and the rows |
| `BR-12` | Negative probes: one probe for every MUST rule of §8.1, all rejected by schema or by a semantic check |
| `BR-13` | Model runner protocol: the external stub `spec/benchmark/model-runner-stub.py` and `--model-runner stub` produce the same `model_runner_arm` metrics and transcript hash for the same seed; a runner that closes stdout, writes invalid JSON, violates the response shape, changes identity or returns mismatched candidate files fails the run with exit 1 |
| `BR-14` | Schema 2.0 report: a stub model report validates against the schema, carries three arms, `model_run` identity and `transcript_sha256`, evaluates the eight DR-LDS-O15 rows on `model_runner_arm`, recomputes `report_content_hash`, and is byte-reproducible across two stub runs |
| `BR-15` | Schema 2.0 negatives: a schema 2.0 report with a missing/unknown `model_run` member, wrong protocol version, bad transcript hash, empty transcript, false model arm definition, two arms or duplicated arm is rejected by the schema; a tampered transcript hash, row value, outcome, arm definition or solved count is rejected by `check-benchmark.py` semantics |
| `BR-16` | Schema 1.0 compatibility: the two-arm schema 1.0 report, fixtures, probes and `report.template.fixed.json` digest still validate and the harness keeps producing the schema 1.0 record when `--model-runner` is absent |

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

### 9.7 Report template (fixed thresholds, DR-LDS-O15)

This record is the template shape with `threshold_state` `fixed` and the eight DR-LDS-O15 threshold rows evaluated on its `cold_start_arm` row. Its values illustrate the report shape only; the `summary.limitations[]` of the record states that no benchmark run has been executed at THEMIS-BENCH-001 v0.0.5. The template's candidate arm meets 1 of 8 rows (`context_size`); the other seven rows are `fail`, so its `ac12_outcome` is `fail`. The recorded baseline report at seed 1 meets 8 of 8 rows and is recorded in [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md), not here.

```json
{
  "arms": [
    {
      "arm_definition": {
        "context_contains_syntax_reference": true,
        "diagnostics_available_for_repair": true
      },
      "arm_id": "syntax_reference_arm",
      "measured": {
        "metrics": {
          "build_time": {
            "denominator": 4,
            "numerator": 34,
            "value": 8.5
          },
          "verification_cost": {
            "denominator": 4,
            "numerator": 38,
            "value": 9.5
          }
        }
      },
      "metrics": {
        "build_time": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        },
        "context_size": {
          "aggregate": {
            "denominator": 4,
            "numerator": 1006,
            "value": 251.5
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "first_pass_parse_rate": {
          "aggregate": {
            "denominator": 4,
            "numerator": 4,
            "value": 1
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "first_pass_verification_success": {
          "aggregate": {
            "denominator": 4,
            "numerator": 2,
            "value": 0.5
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "generation_tokens": {
          "aggregate": {
            "denominator": 4,
            "numerator": 198,
            "value": 49.5
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "regression_rate": {
          "aggregate": {
            "denominator": 9,
            "numerator": 0,
            "value": 0
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "repair_iterations": {
          "aggregate": {
            "denominator": 4,
            "numerator": 3,
            "value": 0.75
          },
          "class": "deterministic",
          "unit": "count"
        },
        "verification_cost": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        }
      },
      "tasks": [
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": true
          },
          "baseline_checks": 2,
          "context_size": 214,
          "generation_tokens": 26,
          "measured": {
            "build_time_ms": 0,
            "verifier_calls": 1,
            "verifier_cpu_ms": 3,
            "verifier_peak_rss_bytes": 12582912
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 2,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 0,
          "solved": true,
          "stratum": "contamination_free_contest",
          "task_id": "task-contest-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [
              "TYP-MISMATCH"
            ],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 2,
          "context_size": 318,
          "generation_tokens": 112,
          "measured": {
            "build_time_ms": 14,
            "verifier_calls": 3,
            "verifier_cpu_ms": 22,
            "verifier_peak_rss_bytes": 20971520
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 2,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 2,
          "solved": true,
          "stratum": "repository_level",
          "task_id": "task-repo-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 1,
          "context_size": 268,
          "generation_tokens": 41,
          "measured": {
            "build_time_ms": 11,
            "verifier_calls": 1,
            "verifier_cpu_ms": 9,
            "verifier_peak_rss_bytes": 16777216
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 1,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 1,
          "solved": true,
          "stratum": "terminal_agentic",
          "task_id": "task-terminal-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": true
          },
          "baseline_checks": 4,
          "context_size": 206,
          "generation_tokens": 19,
          "measured": {
            "build_time_ms": 9,
            "verifier_calls": 1,
            "verifier_cpu_ms": 4,
            "verifier_peak_rss_bytes": 10485760
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 4,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 0,
          "solved": true,
          "stratum": "unit_level",
          "task_id": "task-unit-0001"
        }
      ]
    },
    {
      "arm_definition": {
        "context_contains_syntax_reference": false,
        "diagnostics_available_for_repair": false
      },
      "arm_id": "cold_start_arm",
      "measured": {
        "metrics": {
          "build_time": {
            "denominator": 4,
            "numerator": 42,
            "value": 10.5
          },
          "verification_cost": {
            "denominator": 4,
            "numerator": 91,
            "value": 22.75
          }
        }
      },
      "metrics": {
        "build_time": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        },
        "context_size": {
          "aggregate": {
            "denominator": 4,
            "numerator": 447,
            "value": 111.75
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "first_pass_parse_rate": {
          "aggregate": {
            "denominator": 4,
            "numerator": 2,
            "value": 0.5
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "first_pass_verification_success": {
          "aggregate": {
            "denominator": 4,
            "numerator": 0,
            "value": 0
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "generation_tokens": {
          "aggregate": {
            "denominator": 4,
            "numerator": 512,
            "value": 128
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "regression_rate": {
          "aggregate": {
            "denominator": 9,
            "numerator": 2,
            "value": 0.222222
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "repair_iterations": {
          "aggregate": {
            "denominator": 4,
            "numerator": 15,
            "value": 3.75
          },
          "class": "deterministic",
          "unit": "count"
        },
        "verification_cost": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        }
      },
      "tasks": [
        {
          "attempt1": {
            "diagnostic_codes": [
              "SYN-EXPECTED-TOKEN"
            ],
            "parsed": false,
            "verified": false
          },
          "baseline_checks": 2,
          "context_size": 98,
          "generation_tokens": 186,
          "measured": {
            "build_time_ms": 0,
            "verifier_calls": 6,
            "verifier_cpu_ms": 21,
            "verifier_peak_rss_bytes": 12582912
          },
          "regressed_checks": 1,
          "regression_rate": {
            "denominator": 2,
            "numerator": 1,
            "value": 0.5
          },
          "repair_iterations": 5,
          "solved": false,
          "stratum": "contamination_free_contest",
          "task_id": "task-contest-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [
              "TYP-MISMATCH"
            ],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 2,
          "context_size": 142,
          "generation_tokens": 168,
          "measured": {
            "build_time_ms": 19,
            "verifier_calls": 6,
            "verifier_cpu_ms": 41,
            "verifier_peak_rss_bytes": 20971520
          },
          "regressed_checks": 1,
          "regression_rate": {
            "denominator": 2,
            "numerator": 1,
            "value": 0.5
          },
          "repair_iterations": 5,
          "solved": false,
          "stratum": "repository_level",
          "task_id": "task-repo-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 1,
          "context_size": 121,
          "generation_tokens": 84,
          "measured": {
            "build_time_ms": 13,
            "verifier_calls": 3,
            "verifier_cpu_ms": 17,
            "verifier_peak_rss_bytes": 16777216
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 1,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 2,
          "solved": true,
          "stratum": "terminal_agentic",
          "task_id": "task-terminal-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [
              "SYN-EXPECTED-TOKEN"
            ],
            "parsed": false,
            "verified": false
          },
          "baseline_checks": 4,
          "context_size": 86,
          "generation_tokens": 74,
          "measured": {
            "build_time_ms": 10,
            "verifier_calls": 4,
            "verifier_cpu_ms": 12,
            "verifier_peak_rss_bytes": 10485760
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 4,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 3,
          "solved": true,
          "stratum": "unit_level",
          "task_id": "task-unit-0001"
        }
      ]
    }
  ],
  "canonicalization_version": "jcs-rfc8785-1",
  "corpus_sha256": "982fbe9a2aacd2c4a74d72e73ed36afdde9247dd67d9a255f683a61d430e4261",
  "corpus_version": "0.0.1",
  "record_kind": "themis.benchmark_report.v1",
  "report_content_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "7100fdf6e9f2967a56eed6b64588af732302646ae91a44191fd1418fc9eea421",
    "hash_algorithm": "sha-256"
  },
  "report_id": "report-template-001",
  "run_record": {
    "harness_sha256": null,
    "harness_version": "0.0.0-template",
    "measured": {
      "host": "template",
      "recorded_at_utc": "2026-12-31T00:00:00Z"
    },
    "oracle": {
      "agent_api_schema_version": "1.0",
      "compiler_revision": "template",
      "diagnostics_schema_version": "1.2",
      "tir_schema_version": "0.0.9",
      "verifier_ruleset": "themis-verify.obligations.v3 0.2.0"
    }
  },
  "schema_version": "1.0",
  "seed_manifest_sha256": "5a4ffb8072a842df0d1c85b0ef02a3a3fcab8b0e1c229827f4e42cb89b2c08a8",
  "seed_manifest_version": "0.0.1",
  "seeds": [
    101
  ],
  "summary": {
    "corpus_task_count": 4,
    "limitations": [
      "Template example only: no benchmark run has been executed at THEMIS-BENCH-001 v0.0.5; the values illustrate the report shape and are not measurements.",
      "Thresholds are fixed by decision record DR-LDS-O15 and evaluated against the candidate arm (cold_start_arm in report schema version 1.0); syntax_reference_arm is the reference baseline only."
    ],
    "solved_counts": {
      "cold_start_arm": 2,
      "syntax_reference_arm": 4
    },
    "strata_task_counts": {
      "contamination_free_contest": 1,
      "repository_level": 1,
      "terminal_agentic": 1,
      "unit_level": 1
    }
  },
  "thresholds": {
    "ac12_outcome": "fail",
    "decision_record": "DR-LDS-O15",
    "rows": [
      {
        "metric": "first_pass_parse_rate",
        "operator": "ge",
        "outcome": "fail",
        "threshold": 0.875,
        "value": 0.5
      },
      {
        "metric": "first_pass_verification_success",
        "operator": "ge",
        "outcome": "fail",
        "threshold": 0.75,
        "value": 0
      },
      {
        "metric": "generation_tokens",
        "operator": "le",
        "outcome": "fail",
        "threshold": 60,
        "value": 128
      },
      {
        "metric": "context_size",
        "operator": "le",
        "outcome": "pass",
        "threshold": 800,
        "value": 111.75
      },
      {
        "metric": "repair_iterations",
        "operator": "le",
        "outcome": "fail",
        "threshold": 0.25,
        "value": 3.75
      },
      {
        "metric": "regression_rate",
        "operator": "le",
        "outcome": "fail",
        "threshold": 0,
        "value": 0.222222
      },
      {
        "metric": "build_time",
        "operator": "le",
        "outcome": "fail",
        "threshold": 5,
        "value": 10.5
      },
      {
        "metric": "verification_cost",
        "operator": "le",
        "outcome": "fail",
        "threshold": 5,
        "value": 22.75
      }
    ],
    "threshold_state": "fixed"
  }
}
```

### 9.8 Report template (schema 2.0, model-backed arm, DR-LDS-O15)

This record is the schema 2.0 template shape with `threshold_state` `fixed` and the eight DR-LDS-O15 threshold rows evaluated on its `model_runner_arm` row. Its values illustrate the shape only; the model arm row is a copy of the reference row and the `summary.limitations[]` of the record states that no benchmark run has been executed at THEMIS-BENCH-001 v0.0.5. The template's model arm meets 4 of 8 rows (the others fail), so its `ac12_outcome` is `fail`. The schema 2.0 template is `spec/benchmark/fixtures/report.template.model.json`; the schema 1.0 template remains `spec/benchmark/fixtures/report.template.fixed.json` (§9.7). A measured model baseline is produced by running `themis-bench run --model-runner <cmd>` against a real model runner and is a separate publication; no real-model baseline is recorded in this artifact.

```json
{
  "arms": [
    {
      "arm_definition": {
        "context_contains_syntax_reference": true,
        "diagnostics_available_for_repair": true
      },
      "arm_id": "syntax_reference_arm",
      "measured": {
        "metrics": {
          "build_time": {
            "denominator": 4,
            "numerator": 34,
            "value": 8.5
          },
          "verification_cost": {
            "denominator": 4,
            "numerator": 38,
            "value": 9.5
          }
        }
      },
      "metrics": {
        "build_time": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        },
        "context_size": {
          "aggregate": {
            "denominator": 4,
            "numerator": 1006,
            "value": 251.5
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "first_pass_parse_rate": {
          "aggregate": {
            "denominator": 4,
            "numerator": 4,
            "value": 1
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "first_pass_verification_success": {
          "aggregate": {
            "denominator": 4,
            "numerator": 2,
            "value": 0.5
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "generation_tokens": {
          "aggregate": {
            "denominator": 4,
            "numerator": 198,
            "value": 49.5
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "regression_rate": {
          "aggregate": {
            "denominator": 9,
            "numerator": 0,
            "value": 0
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "repair_iterations": {
          "aggregate": {
            "denominator": 4,
            "numerator": 3,
            "value": 0.75
          },
          "class": "deterministic",
          "unit": "count"
        },
        "verification_cost": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        }
      },
      "tasks": [
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": true
          },
          "baseline_checks": 2,
          "context_size": 214,
          "generation_tokens": 26,
          "measured": {
            "build_time_ms": 0,
            "verifier_calls": 1,
            "verifier_cpu_ms": 3,
            "verifier_peak_rss_bytes": 12582912
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 2,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 0,
          "solved": true,
          "stratum": "contamination_free_contest",
          "task_id": "task-contest-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [
              "TYP-MISMATCH"
            ],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 2,
          "context_size": 318,
          "generation_tokens": 112,
          "measured": {
            "build_time_ms": 14,
            "verifier_calls": 3,
            "verifier_cpu_ms": 22,
            "verifier_peak_rss_bytes": 20971520
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 2,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 2,
          "solved": true,
          "stratum": "repository_level",
          "task_id": "task-repo-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 1,
          "context_size": 268,
          "generation_tokens": 41,
          "measured": {
            "build_time_ms": 11,
            "verifier_calls": 1,
            "verifier_cpu_ms": 9,
            "verifier_peak_rss_bytes": 16777216
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 1,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 1,
          "solved": true,
          "stratum": "terminal_agentic",
          "task_id": "task-terminal-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": true
          },
          "baseline_checks": 4,
          "context_size": 206,
          "generation_tokens": 19,
          "measured": {
            "build_time_ms": 9,
            "verifier_calls": 1,
            "verifier_cpu_ms": 4,
            "verifier_peak_rss_bytes": 10485760
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 4,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 0,
          "solved": true,
          "stratum": "unit_level",
          "task_id": "task-unit-0001"
        }
      ]
    },
    {
      "arm_definition": {
        "context_contains_syntax_reference": false,
        "diagnostics_available_for_repair": false
      },
      "arm_id": "cold_start_arm",
      "measured": {
        "metrics": {
          "build_time": {
            "denominator": 4,
            "numerator": 42,
            "value": 10.5
          },
          "verification_cost": {
            "denominator": 4,
            "numerator": 91,
            "value": 22.75
          }
        }
      },
      "metrics": {
        "build_time": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        },
        "context_size": {
          "aggregate": {
            "denominator": 4,
            "numerator": 447,
            "value": 111.75
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "first_pass_parse_rate": {
          "aggregate": {
            "denominator": 4,
            "numerator": 2,
            "value": 0.5
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "first_pass_verification_success": {
          "aggregate": {
            "denominator": 4,
            "numerator": 0,
            "value": 0
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "generation_tokens": {
          "aggregate": {
            "denominator": 4,
            "numerator": 512,
            "value": 128
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "regression_rate": {
          "aggregate": {
            "denominator": 9,
            "numerator": 2,
            "value": 0.222222
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "repair_iterations": {
          "aggregate": {
            "denominator": 4,
            "numerator": 15,
            "value": 3.75
          },
          "class": "deterministic",
          "unit": "count"
        },
        "verification_cost": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        }
      },
      "tasks": [
        {
          "attempt1": {
            "diagnostic_codes": [
              "SYN-EXPECTED-TOKEN"
            ],
            "parsed": false,
            "verified": false
          },
          "baseline_checks": 2,
          "context_size": 98,
          "generation_tokens": 186,
          "measured": {
            "build_time_ms": 0,
            "verifier_calls": 6,
            "verifier_cpu_ms": 21,
            "verifier_peak_rss_bytes": 12582912
          },
          "regressed_checks": 1,
          "regression_rate": {
            "denominator": 2,
            "numerator": 1,
            "value": 0.5
          },
          "repair_iterations": 5,
          "solved": false,
          "stratum": "contamination_free_contest",
          "task_id": "task-contest-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [
              "TYP-MISMATCH"
            ],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 2,
          "context_size": 142,
          "generation_tokens": 168,
          "measured": {
            "build_time_ms": 19,
            "verifier_calls": 6,
            "verifier_cpu_ms": 41,
            "verifier_peak_rss_bytes": 20971520
          },
          "regressed_checks": 1,
          "regression_rate": {
            "denominator": 2,
            "numerator": 1,
            "value": 0.5
          },
          "repair_iterations": 5,
          "solved": false,
          "stratum": "repository_level",
          "task_id": "task-repo-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 1,
          "context_size": 121,
          "generation_tokens": 84,
          "measured": {
            "build_time_ms": 13,
            "verifier_calls": 3,
            "verifier_cpu_ms": 17,
            "verifier_peak_rss_bytes": 16777216
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 1,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 2,
          "solved": true,
          "stratum": "terminal_agentic",
          "task_id": "task-terminal-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [
              "SYN-EXPECTED-TOKEN"
            ],
            "parsed": false,
            "verified": false
          },
          "baseline_checks": 4,
          "context_size": 86,
          "generation_tokens": 74,
          "measured": {
            "build_time_ms": 10,
            "verifier_calls": 4,
            "verifier_cpu_ms": 12,
            "verifier_peak_rss_bytes": 10485760
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 4,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 3,
          "solved": true,
          "stratum": "unit_level",
          "task_id": "task-unit-0001"
        }
      ]
    },
    {
      "arm_definition": {
        "context_contains_syntax_reference": true,
        "diagnostics_available_for_repair": true
      },
      "arm_id": "model_runner_arm",
      "measured": {
        "metrics": {
          "build_time": {
            "denominator": 4,
            "numerator": 34,
            "value": 8.5
          },
          "verification_cost": {
            "denominator": 4,
            "numerator": 38,
            "value": 9.5
          }
        }
      },
      "metrics": {
        "build_time": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        },
        "context_size": {
          "aggregate": {
            "denominator": 4,
            "numerator": 1006,
            "value": 251.5
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "first_pass_parse_rate": {
          "aggregate": {
            "denominator": 4,
            "numerator": 4,
            "value": 1
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "first_pass_verification_success": {
          "aggregate": {
            "denominator": 4,
            "numerator": 2,
            "value": 0.5
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "generation_tokens": {
          "aggregate": {
            "denominator": 4,
            "numerator": 198,
            "value": 49.5
          },
          "class": "deterministic",
          "unit": "tokens"
        },
        "regression_rate": {
          "aggregate": {
            "denominator": 9,
            "numerator": 0,
            "value": 0
          },
          "class": "deterministic",
          "unit": "fraction"
        },
        "repair_iterations": {
          "aggregate": {
            "denominator": 4,
            "numerator": 3,
            "value": 0.75
          },
          "class": "deterministic",
          "unit": "count"
        },
        "verification_cost": {
          "aggregate": null,
          "class": "measured",
          "unit": "milliseconds"
        }
      },
      "tasks": [
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": true
          },
          "baseline_checks": 2,
          "context_size": 214,
          "generation_tokens": 26,
          "measured": {
            "build_time_ms": 0,
            "verifier_calls": 1,
            "verifier_cpu_ms": 3,
            "verifier_peak_rss_bytes": 12582912
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 2,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 0,
          "solved": true,
          "stratum": "contamination_free_contest",
          "task_id": "task-contest-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [
              "TYP-MISMATCH"
            ],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 2,
          "context_size": 318,
          "generation_tokens": 112,
          "measured": {
            "build_time_ms": 14,
            "verifier_calls": 3,
            "verifier_cpu_ms": 22,
            "verifier_peak_rss_bytes": 20971520
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 2,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 2,
          "solved": true,
          "stratum": "repository_level",
          "task_id": "task-repo-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": false
          },
          "baseline_checks": 1,
          "context_size": 268,
          "generation_tokens": 41,
          "measured": {
            "build_time_ms": 11,
            "verifier_calls": 1,
            "verifier_cpu_ms": 9,
            "verifier_peak_rss_bytes": 16777216
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 1,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 1,
          "solved": true,
          "stratum": "terminal_agentic",
          "task_id": "task-terminal-0001"
        },
        {
          "attempt1": {
            "diagnostic_codes": [],
            "parsed": true,
            "verified": true
          },
          "baseline_checks": 4,
          "context_size": 206,
          "generation_tokens": 19,
          "measured": {
            "build_time_ms": 9,
            "verifier_calls": 1,
            "verifier_cpu_ms": 4,
            "verifier_peak_rss_bytes": 10485760
          },
          "regressed_checks": 0,
          "regression_rate": {
            "denominator": 4,
            "numerator": 0,
            "value": 0
          },
          "repair_iterations": 0,
          "solved": true,
          "stratum": "unit_level",
          "task_id": "task-unit-0001"
        }
      ]
    }
  ],
  "canonicalization_version": "jcs-rfc8785-1",
  "corpus_sha256": "982fbe9a2aacd2c4a74d72e73ed36afdde9247dd67d9a255f683a61d430e4261",
  "corpus_version": "0.0.1",
  "model_run": {
    "model_identity": {
      "model_id": "themis-bench-stub",
      "model_version": "1.0-template",
      "provider": "themis-bench"
    },
    "protocol_version": "themis-bench-runner-v1",
    "runner": "stub",
    "transcript": [
      {
        "attempt": 0,
        "request_sha256": "340d8aabfaf30585af3837a5b49e3319bdfc2cedba4c0195f2185530afdbd6c1",
        "response_sha256": "8afc336a1b597a1f376d319067cbd34dda94fe7de7030be6d1e14bab7d34782a",
        "task_id": "task-contest-0001"
      },
      {
        "attempt": 0,
        "request_sha256": "220d103ddd2f2da823a23c25c26f472a06a33e9052b9d8af5f37371e4524c9cf",
        "response_sha256": "6a075ce5d18d722731e6318e20f5a2743da3599f3c95104f4d2316ef4ce7e637",
        "task_id": "task-repo-0001"
      },
      {
        "attempt": 0,
        "request_sha256": "3a7f73d0aa916d303c1dbfcebb2d0fb6b1aa60a185e4b4ad7a67874b0341e087",
        "response_sha256": "6a1c134109a9c7964ace4e4a3c8f69de2d111ff85b1fa6f52631f7709db83395",
        "task_id": "task-terminal-0001"
      },
      {
        "attempt": 0,
        "request_sha256": "2c950e90d3d1735895ace11fded8ace30df8c6437fa141c661427218cc8b5092",
        "response_sha256": "7f1125efac2b2ed0cd4cdd3813d43239b68f3404f13a4b927219d87760d9b4da",
        "task_id": "task-unit-0001"
      }
    ],
    "transcript_sha256": "638520cb61c5807cf6f8a2685e31778c01d6fd6761cbada267df020bf91327c6"
  },
  "record_kind": "themis.benchmark_report.v2",
  "report_content_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "digest": "5793c1ba77bee81caefdb8c05e20d8c2c4a8e0f54567cb135085f5a09f4fdfd3",
    "hash_algorithm": "sha-256"
  },
  "report_id": "report-template-model-001",
  "run_record": {
    "harness_sha256": null,
    "harness_version": "0.0.0-template",
    "measured": {
      "host": "template",
      "recorded_at_utc": "2026-12-31T00:00:00Z"
    },
    "oracle": {
      "agent_api_schema_version": "1.0",
      "compiler_revision": "template",
      "diagnostics_schema_version": "1.2",
      "tir_schema_version": "0.0.9",
      "verifier_ruleset": "themis-verify.obligations.v3 0.2.0"
    }
  },
  "schema_version": "2.0",
  "seed_manifest_sha256": "5a4ffb8072a842df0d1c85b0ef02a3a3fcab8b0e1c229827f4e42cb89b2c08a8",
  "seed_manifest_version": "0.0.1",
  "seeds": [
    101
  ],
  "summary": {
    "corpus_task_count": 4,
    "limitations": [
      "Template example only: no benchmark run has been executed at THEMIS-BENCH-001 v0.0.5; the values illustrate the report shape and are not measurements.",
      "Thresholds are fixed by decision record DR-LDS-O15 and evaluated against the candidate arm (model_runner_arm in report schema version 2.0); syntax_reference_arm and cold_start_arm are reference baselines only.",
      "The model arm row is a copied reference row used only to illustrate the report shape; a schema 2.0 report records the runner protocol version, model identity and transcript hash in model_run."
    ],
    "solved_counts": {
      "cold_start_arm": 2,
      "model_runner_arm": 4,
      "syntax_reference_arm": 4
    },
    "strata_task_counts": {
      "contamination_free_contest": 1,
      "repository_level": 1,
      "terminal_agentic": 1,
      "unit_level": 1
    }
  },
  "thresholds": {
    "ac12_outcome": "fail",
    "decision_record": "DR-LDS-O15",
    "rows": [
      {
        "metric": "first_pass_parse_rate",
        "operator": "ge",
        "outcome": "pass",
        "threshold": 0.875,
        "value": 1
      },
      {
        "metric": "first_pass_verification_success",
        "operator": "ge",
        "outcome": "fail",
        "threshold": 0.75,
        "value": 0.5
      },
      {
        "metric": "generation_tokens",
        "operator": "le",
        "outcome": "pass",
        "threshold": 60,
        "value": 49.5
      },
      {
        "metric": "context_size",
        "operator": "le",
        "outcome": "pass",
        "threshold": 800,
        "value": 251.5
      },
      {
        "metric": "repair_iterations",
        "operator": "le",
        "outcome": "fail",
        "threshold": 0.25,
        "value": 0.75
      },
      {
        "metric": "regression_rate",
        "operator": "le",
        "outcome": "pass",
        "threshold": 0,
        "value": 0
      },
      {
        "metric": "build_time",
        "operator": "le",
        "outcome": "fail",
        "threshold": 5,
        "value": 8.5
      },
      {
        "metric": "verification_cost",
        "operator": "le",
        "outcome": "fail",
        "threshold": 5,
        "value": 9.5
      }
    ],
    "threshold_state": "fixed"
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
11. **The thresholds table carries evaluated rows once O-15 is closed.** O-15 is DECIDED by DR-LDS-O15; the template and every report evaluated for AC-12 carries `threshold_state` `fixed`, the `DR-LDS-O15` identifier, the eight rows of the fixed table with the candidate-arm `value` and `outcome`, and the derived `ac12_outcome`. The `open_report_only` state stays a valid record shape for a report produced before the decision record; it is not the shape of an evaluated report and cannot claim `pass` or `fail`.
12. **No benchmark result is published in this artifact.** The report fixture is a template; its `harness_version` is `0.0.0-template` and its limitations state that no run has executed. The recorded baseline report at seed 1 is named by DR-LDS-O15 revision 2 (harness `0.0.3`, `harness_sha256` `f4f60026d94140a6ad0cdc7a75a0078fdde67c4a61c43afe06b887f60f3fae7d`, oracle pins TIR `0.0.9` and verifier ruleset `themis-verify.obligations.v3 0.2.0`, `report_content_hash` `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4`) and is a separate publication; the model stub baseline of §9.8 is likewise a separate template-shaped protocol baseline, not a real-model baseline.
13. **RFC 8785 number serialization and the evaluated thresholds table.** Numbers are serialized under the ECMAScript `Number::toString` rules of RFC 8785 so that the canonical bytes of a report match a conformant RFC 8785 implementation; the evaluated `value` of a threshold row for a measured-class metric is a wall-clock cell, carried in the thresholds table for the evaluation and excluded from the hashed body together with every member named `measured`. That is the single wall-clock exception of `BR-VR-18`.
14. **The `seeds` member is the run seed of the report, and `harness_sha256` is a definition digest.** One report measures one run seed (a member of the fixed `seeds` of the seed manifest), so a thresholds evaluation belongs to one seed and the three manifest seeds are replication seeds. The member name, the array type and the record kinds are unchanged, so the record schema version stays `1.0`. `harness_sha256` digests the harness version and the harness definition sources rather than a build artifact, so it changes whenever an arm definition, an oracle proxy, the metric code, the PRNG, the corpus loader or the runner changes.
15. **The check tool reads its two external references live and pins its serializer.** The fixed threshold table of `BR-VR-16` is parsed live from the `### Thresholds table` section of `docs/decisions/DR-LDS-O15.md`, so editing the decision record moves the checker with it. The RFC 8785 serializer of the checker is checked against the RFC 8785 number vectors and against the pinned digest of the report template fixture, and the superseded Python `json.dumps` digest of that fixture is kept as a negative vector so that it can never be recorded again.
16. **A single-arm harness run is a partial run artifact, not a report record.** The report record `themis.benchmark_report.v1` of schema version `1.0` is the closed two-arm record of §5.1: it carries one row per closed arm id and its thresholds table is evaluated on the candidate arm `cold_start_arm` of the same report. The `--arm <arm_id>` mode of the harness CLI exists to run one arm for development and diagnostics; its output carries one arm row, fails report schema version `1.0` validation and `BR-VR-14`, and MUST NOT be published as an AC-12 report. The `value` `null` clause of `BR-VR-16` records that the evaluation of a no-candidate partial artifact has no candidate value and is `fail`; it cannot occur in a valid schema version `1.0` report and does not widen the arm set. No record shape, schema version, threshold row, operator, corpus manifest, seed manifest or metric definition changed, so the record schema version stays `1.0` and the artifact version moves by PATCH.
17. **The model-backed arm is an external runner process, not a model in this repository.** Report schema version 2.0 adds `model_runner_arm`; the harness starts `--model-runner <cmd>` and speaks the line-delimited JSON `themis-bench-runner-v1` protocol of §5.6, so the repository remains standard-library only and no model credential, SDK or network dependency enters the benchmark. What is measured is the candidate text the runner returns, with the same oracle, token rule and row shape as the deterministic arms.
18. **The thresholds table is unchanged by the model arm; only the candidate arm is.** DR-LDS-O15 fixes the eight rows and operators for the deterministic baseline. Report schema version 2.0 keeps the same eight rows and evaluates them on `model_runner_arm`; the deterministic arms remain reference baselines. A real-model baseline is a separate publication and no report in this artifact claims one: the built-in `stub` runner is a protocol, schema and threshold baseline, and its report says so in `summary.limitations[]`.
19. **Model identity and transcript hash are deterministic members of `model_run`.** `model_run.model_identity` records the runner-reported `{model_id, model_version, provider}` and `model_run.transcript[]` records the request/response hash chain of every exchange; `transcript_sha256` is the SHA-256 of the JCS bytes of that array. Both are in the hashed body, so a schema 2.0 report identifies the runner and commits to the exact exchange sequence; for a nondeterministic model the hash is a per-run record, not a reproducibility claim.
20. **Schema 1.0 reports stay valid and reproducible.** The two deterministic arms, their harness version `0.0.3`, their six-source definition digest and every schema 1.0 fixture, probe and recorded baseline are unchanged. The model arm is a schema 2.0 addition; the v1 report record remains the record of a two-arm run and `--model-runner` is the only switch that selects the schema 2.0 path.

## 11. Compatibility and revision history

| Artifact version | Date | Change |
|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication: task record `themis.benchmark_task.v1` with the four-strata enumeration, sealed corpus manifest `themis.benchmark_corpus.v1` at `corpus_version` `0.0.1`, fixed seed manifest `themis.benchmark_seed_manifest.v1` at `seed_manifest_version` `0.0.1` (seeds `101`, `202`, `303`, derivation `task-seed-v1`, PRNG `xorshift32-v1`), the eight-metric set with formulas and oracles, the two deterministic arms `syntax_reference_arm` and `cold_start_arm`, report template `themis.benchmark_report.v1` with the open thresholds shape and report-only rule, the reproducibility and content-hash rules, validation rules `BR-VR-01` to `BR-VR-20`, conformance IDs `BR-01` to `BR-12`, the JSON Schema `spec/benchmark/themis-benchmark.schema.json`, seven fixture records and the check tool `spec/benchmark/check-benchmark.py`. |
| 0.0.2 | 31 December 2026 | Fixed thresholds published with O-15 DECIDED by [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md): the thresholds shape of §6.2 now carries evaluated rows `{metric, operator, threshold, value, outcome}` and the eight-row fixed table of DR-LDS-O15, the candidate arm is `cold_start_arm` for report schema version `1.0`, `ac12_outcome` `pass` or `fail` is derived from the row outcomes, and rule `BR-VR-16` no longer forbids the `fixed` state; the JSON Schema requires the `value` and `outcome` members of a threshold row and exactly one run seed in `seeds`; `BR-VR-12` states the report seed rule (one run seed drawn from the fixed seed manifest); `BR-VR-17` and `BR-VR-18` add the exclusion of the measured-class threshold row `value` from the hashed body, and §1 rule 1 and §7 state the RFC 8785 ECMAScript number serialization and the `harness_sha256` definition digest; the report template fixture is replaced by `report.template.fixed.json`; §10 design decisions 11 to 14 updated; no threshold row, operator, corpus manifest, seed manifest or metric definition changed. |
| 0.0.3 | 31 December 2026 | RFC 8785 artifact side: the report template fixture `report.template.fixed.json` and the JSON example of §9.7 are canonical RFC 8785 (integral numbers written without a fractional part: `1`, `0`, `128`, `60`, `800`, `5`); the recorded `report_content_hash.digest` is the RFC 8785 digest `49b4a38ef9ffaf18976f21457f0d9205af0996dcf55f4f9957373d8341916877` and the superseded Python `json.dumps` digest `08e74c13597795341171dd83ecfa9773e1113ada311f47965dfc8938056cba4d` is rejected; `check-benchmark.py` serializes numbers under ECMAScript `Number::toString` (`jcs()` / `report_content_hash()`), parses the BR-VR-16 fixed threshold table live from `docs/decisions/DR-LDS-O15.md`, and adds canonicalization probes (RFC 8785 number vectors including `1e-7`, the pinned template digest and the superseded digest as a negative vector); §7.3, `BR-VR-16` and §10 decision 15 updated; no record shape, schema version, threshold row, operator, corpus manifest, seed manifest or metric definition changed. |
| 0.0.4 | 31 December 2026 | Single-arm run clarification: a single-arm harness run (`themis-bench run --arm <arm_id>`) is a partial run artifact and not a `themis.benchmark_report.v1` record; it carries one arm row and fails report schema version `1.0` validation and `BR-VR-14`, while `BR-VR-16` permits no `null` threshold row `value` in a valid `1.0` report (the `null` clause describes the evaluation of a no-candidate partial artifact); §5.1, §6.1, §6.2, `BR-VR-14`, `BR-VR-16` and §10 decision 16 updated, and `check-benchmark.py` adds the negative probe rejecting a `null` threshold row `value` (123 checks); no record shape, schema version, threshold row, operator, corpus manifest, seed manifest, metric definition or fixture changed. |
| 0.0.5 | 1 January 2027 | Model-backed arm, external runner protocol and oracle re-baseline (WP-33): report record schema version 2.0 (`themis.benchmark_report.v2`) adds the third arm `model_runner_arm`, the closed `model_run {protocol_version, runner, model_identity, transcript, transcript_sha256}` object, the `themis-bench-runner-v1` line-delimited JSON stdin/stdout protocol of §5.5/§5.6, and evaluates the unchanged eight DR-LDS-O15 rows on the candidate arm `model_runner_arm`; `run_record.harness_version` is `0.1.0` with the schema 2.0 nine-source definition digest of §7.6; the new template fixture `report.template.model.json` and its §9.8 example are added; the built-in deterministic `--model-runner stub` and the external stub `spec/benchmark/model-runner-stub.py` are CI protocol/schema baselines, not a real-model baseline; `check-benchmark.py` validates schema 2.0 reports, transcripts and thresholds and adds `BR-VR-21` to `BR-VR-25` with new negative probes; `BR-13` to `BR-16` added; §10 decisions 17 to 20 added. The report oracle pins are re-baselined to the closure compiler series (`tir_schema_version` `0.0.9`, `verifier_ruleset` `themis-verify.obligations.v3 0.2.0`); the template fixtures and their pinned digests are updated (`report.template.fixed.json` `7100fdf6e9f2967a56eed6b64588af732302646ae91a44191fd1418fc9eea421`, `report.template.model.json` `5793c1ba77bee81caefdb8c05e20d8c2c4a8e0f54567cb135085f5a09f4fdfd3`); the schema 1.0 record shape, probes and validation rules are unchanged. No threshold row, operator, corpus manifest, seed manifest or metric definition changed. |

The artifact is version 0.0.5; its record schema versions are 1.0 (task, corpus, seed manifest and two-arm report) and 2.0 (model-backed report). A future change to a record follows [THEMIS-VERSION-001](../compatibility/versioning-policy.md); any field addition or removal bumps `schema_version` ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)). O-15 is DECIDED by [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md): the thresholds are fixed, the candidate arm is `cold_start_arm`, and the recorded seed-1 baseline meets all eight rows (AC-12 outcome `pass` in DR-LDS-O15 revision 1). A change to a threshold row, an operator, a seed, the corpus manifest or a metric definition needs a new decision record and a revision of this artifact.
