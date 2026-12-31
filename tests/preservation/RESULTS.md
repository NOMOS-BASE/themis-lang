# Preservation and TCB conformance results

## Recorded run

- Date: 2026-12-31 (Asia/Ho_Chi_Minh)
- Command (from the repository root):
  `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/preservation/run_preservation_suite.py`
- Cases: 21, all pass (`ALL 21 PRESERVATION CASES PASS`, exit 0)
- Repeat run: same 21 pass results.

## Group summary

| Group | Cases | Pass | Fail |
|---|---|---|---|
| corpus (frozen fixtures) | 4 | 4 | 0 |
| fuzz (2000 cases, seed 1) | 3 | 3 | 0 |
| inject-mismatch | 2 | 2 | 0 |
| TCB manifests and rules | 9 | 9 | 0 |
| preservation contract | 3 | 3 | 0 |
| total | 21 | 21 | 0 |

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
| `tcb_development_manifest_valid` | PASS | manifest hash recomputed 27a630cab71fb82c1f432851006e5799f31b2f5ad70010f1dba4c388c7b31d86 |
| `tcb_staging_manifest_valid` | PASS | manifest hash recomputed 4ec822293994f4f28adaccab9adc36dc22f0538b0ac028615ab702fc2c727a0b |
| `tcb_production_manifest_valid` | PASS | manifest hash recomputed dfcf26037a13114c387cd6418f36a8f81ef21e1a8aacd0ca7a78a62b6cf79bbb |
| `tcb_base_members_present` | PASS | decoder, verifier+ruleset, policy, decision emitter, proof kernel, bytecode decoder, VM, five runtime-evolution entries in 3 profiles |
| `tcb_tir_opt_validated_evidence` | PASS | TCB-TIR-OPT coverage validated, acceptance validated, contract and report references in 3 profiles |
| `tcb_llvm_members_per_profile` | PASS | TCB-LLVM-LOWER, TCB-LLVM-PASSES, TCB-LLVM-TOOLCHAIN (21.0.0, Apple clang 21.0.0, clang-2100.5.3.3) |
| `tcb_assumption_records_complete` | PASS | six assumption classes with pins; production all accepted |
| `tcb_profile_rules` | PASS | profile delta partitions non-base entries; production package ref and distinct reviewer |
| `tcb_negative_probes_rejected` | PASS | 6 negative TCB probes rejected |
| `contract_schema_fields` | PASS | pass_id/version/contract/mechanisms/evidence valid |
| `contract_evidence_binding` | PASS | corpus report sha256 45bb337b92a13f6f29870753397a430738d55b777a480317efdc731da02ed0f2; fuzz report sha256 7af78f0f4182f4e87e8d1ba2135910badd7b68df2a997d2973cf40160a729241 |
| `contract_negative_probes_rejected` | PASS | 6 negative contract probes rejected |

## Numerical notes

- Corpus: 49 inspected positive TIR fixtures, 5 executable in DB-0.1,
  44 unsupported, defect_count 0.
- Fuzz: 2000 generated DB-0.1 programs, seed 1, defect_count 0; `duration_ms`
  is recorded per run and excluded from the determinism comparison.
- Inject-mismatch: corpus defect_count 5 on 49 cases; fuzz (200 cases, seed 1)
  defect_count 43; both exit 1.

## Replay

From any working directory:

```text
export PATH="$HOME/.cargo/bin:$PATH"
python3 /path/to/repo/tests/preservation/run_preservation_suite.py
```
