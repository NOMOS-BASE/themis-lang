# Preservation and TCB conformance results

## Recorded run

- Date: 2027-01-01 (Asia/Ho_Chi_Minh)
- Command (from the repository root):
  `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/preservation/run_preservation_suite.py`
- Cases: 22, all pass (`ALL 22 PRESERVATION CASES PASS`, exit 0)
- Repeat run: same 22 pass results.

## Group summary

| Group | Cases | Pass | Fail |
|---|---|---|---|
| corpus (frozen fixtures) | 4 | 4 | 0 |
| fuzz (2000 cases, seed 1) | 3 | 3 | 0 |
| inject-mismatch | 2 | 2 | 0 |
| TCB manifests and rules | 9 | 9 | 0 |
| preservation contract | 3 | 3 | 0 |
| negative preservation | 1 | 1 | 0 |
| total | 22 | 22 | 0 |

## Case results

| Case | Result | Evidence |
|---|---|---|
| `pres_corpus_cases49_zero_defects` | PASS | cases=49 defect_count=0 unsupported_count=44 result=no_disagreement |
| `pres_corpus_deterministic_report` | PASS | two reports equal after dropping `duration_ms` |
| `pres_corpus_record_shape` | PASS | closed `themis.preservation_run.v1` shape valid |
| `pres_corpus_matches_recorded_artifact` | PASS | equals `docs/design/preservation-report-tir-opt-corpus.json` apart from `duration_ms` |
| `pres_fuzz_2000_seed1_zero_defects` | PASS | cases=2000 seed=1 defect_count=0 generator identity present |
| `pres_fuzz_deterministic_report` | PASS | corpus_digest and output_digest stable across two runs |
| `pres_fuzz_matches_recorded_artifact` | PASS | equals `docs/design/preservation-report-tir-opt-fuzz-2000-s1.json` apart from `duration_ms` |
| `pres_inject_mismatch_corpus_detected` | PASS | exit 1, defect_count=5, result=disagreement |
| `pres_inject_mismatch_fuzz_detected` | PASS | 200 cases seed 1, exit 1, defect_count=43, result=disagreement |
| `tcb_development_manifest_valid` | PASS | manifest hash recomputed 8b1e55b2db64d55a8bb65c175d494341f066d6ba73e98bbec7e8a5c286989790 |
| `tcb_staging_manifest_valid` | PASS | manifest hash recomputed d3fb0db7f34d3a3b09b2ce36c541cb23f287a19b7250683d6ec37daf6f68f12a |
| `tcb_production_manifest_valid` | PASS | manifest hash recomputed 11d9dfc2f2282ab177f2147c51370a539ef63c1fbffd6086ee4c280782b6e4f9 |
| `tcb_base_members_present` | PASS | decoder, verifier+ruleset, policy, decision emitter, proof kernel, bytecode decoder, VM, five runtime-evolution entries in 3 profiles |
| `tcb_tir_opt_validated_evidence` | PASS | TCB-TIR-OPT coverage validated, acceptance validated, contract and report references in 3 profiles |
| `tcb_llvm_members_per_profile` | PASS | themis-llvm 0.0.1 source digest 786d4143e6ac bound to TCB-LLVM-LOWER/PASSES in 3 profiles; pinned LLVM 21.0.0 in TCB with profile rules (t15 asserts real version, non-null content_hash recomputed from `compiler/crates/llvm/src/**/*.rs`, coverage uncovered, development_only vs explicitly_accepted) |
| `tcb_assumption_records_complete` | PASS | six assumption classes with pins; production all accepted |
| `tcb_profile_rules` | PASS | profile delta partitions non-base entries; production package ref and distinct reviewer |
| `tcb_negative_probes_rejected` | PASS | 6 negative TCB probes rejected |
| `contract_schema_fields` | PASS | pass_id/version/contract/mechanisms/evidence valid |
| `contract_evidence_binding` | PASS | corpus report sha256 5ebc0c2778ae4d44a66dfadf95801c759076a639c3ecc2d2e518c45d62f50fb0; fuzz report sha256 0eb2cb9739bbad0e9b163b716e43dcdd1fffac0b4b3354acd15c6ac0d4b65e33 |
| `contract_negative_probes_rejected` | PASS | 6 negative contract probes rejected |
| `pres_negative_preserve_check_removal` | PASS | control defect_count=0; schema-valid removed-check mutant detected as `PRES-DEFECT-MANDATORY-CHECK-REMOVED rc.f0.b0.0`; dangling removal differential exit 1 defect_count=1 |

## Numerical notes

- Corpus: 49 inspected positive TIR fixtures, 5 executable in DB-0.1,
  44 unsupported, defect_count 0.
- Fuzz: 2000 generated DB-0.1 programs, seed 1, defect_count 0; `duration_ms`
  is recorded per run and excluded from the determinism comparison.
- Inject-mismatch: corpus defect_count 5 on 49 cases; fuzz (200 cases, seed 1)
  defect_count 43; both exit 1.
- Negative preservation: control fixture exits 0 with defect_count 0; the
  schema-valid removed-check mutant is flagged with defect
  `PRES-DEFECT-MANDATORY-CHECK-REMOVED rc.f0.b0.0`; the dangling-reference
  removal exits 1 with defect_count 1 and result `disagreement`.

## Replay

From any working directory:

```text
export PATH="$HOME/.cargo/bin:$PATH"
python3 /path/to/repo/tests/preservation/run_preservation_suite.py
```
