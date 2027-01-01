# Preservation and TCB conformance results

## Recorded run

- Date: 2027-01-01 (Asia/Ho_Chi_Minh)
- Command (from the repository root):
  `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/preservation/run_preservation_suite.py`
- Cases: 22, all pass (`ALL 22 PRESERVATION CASES PASS`, exit 0)
- TIR tuple: TIR schema 0.0.9 (frozen fixtures, corpus report, fuzz report and contract all carry `tir_schema_version` 0.0.9); THEMIS-PRES-001 artifact version 0.0.5; defined-behaviour subset DB-1.0 (bytecode 0.0.2); TCB manifests `tir_schema_version` 0.0.9.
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
| `pres_corpus_cases49_zero_defects` | PASS | cases=49 defect_count=0 unsupported_count=43 result=no_disagreement |
| `pres_corpus_deterministic_report` | PASS | two reports equal after dropping `duration_ms` |
| `pres_corpus_record_shape` | PASS | closed `themis.preservation_run.v1` shape valid |
| `pres_corpus_matches_recorded_artifact` | PASS | equals `docs/design/preservation-report-tir-opt-corpus.json` apart from `duration_ms` |
| `pres_fuzz_2000_seed1_zero_defects` | PASS | cases=2000 seed=1 defect_count=0 generator identity present |
| `pres_fuzz_deterministic_report` | PASS | corpus_digest and output_digest stable across two runs |
| `pres_fuzz_matches_recorded_artifact` | PASS | equals `docs/design/preservation-report-tir-opt-fuzz-2000-s1.json` apart from `duration_ms` |
| `pres_inject_mismatch_corpus_detected` | PASS | exit 1, defect_count=5, result=disagreement |
| `pres_inject_mismatch_fuzz_detected` | PASS | 200 cases seed 1, exit 1, defect_count=43, result=disagreement |
| `tcb_development_manifest_valid` | PASS | manifest hash recomputed 25efb0a5f30581992706726d047adbd1b30f3b4564b73e509f6b5ff32462dca4 |
| `tcb_staging_manifest_valid` | PASS | manifest hash recomputed d121aac5c2ad2e88518e2d78532356f776fab028d1679111c7912b036f8c004c |
| `tcb_production_manifest_valid` | PASS | manifest hash recomputed f6ebef3dbad3cae41982418273c421112c971d4fdc61bba3cff633e14c2562ba |
| `tcb_base_members_present` | PASS | decoder, verifier+ruleset, policy, decision emitter, proof kernel, bytecode decoder, VM, five runtime-evolution entries in 3 profiles |
| `tcb_tir_opt_validated_evidence` | PASS | TCB-TIR-OPT coverage validated, acceptance validated, contract and report references in 3 profiles (DB-1.0, 6 executable, 43 unsupported) |
| `tcb_llvm_members_per_profile` | PASS | themis-llvm 0.0.1 source digest 95b3502a46b3 bound to TCB-LLVM-LOWER/PASSES in 3 profiles; pinned LLVM 21.0.0 in TCB with profile rules (t15 asserts real version, non-null content_hash recomputed from `compiler/crates/llvm/src/**/*.rs`, coverage uncovered, development_only vs explicitly_accepted) |
| `tcb_assumption_records_complete` | PASS | six assumption classes with pins; production all accepted |
| `tcb_profile_rules` | PASS | profile delta partitions non-base entries; production package ref and distinct reviewer |
| `tcb_negative_probes_rejected` | PASS | 6 negative TCB probes rejected |
| `contract_schema_fields` | PASS | pass_id/version/contract/mechanisms/evidence valid |
| `contract_evidence_binding` | PASS | corpus report sha256 a9e0c74366c9199a5e9138bc0f98e499a1b4086f465864f7582aa1a983a55424; fuzz report sha256 df9480e3efffa3ea5e52d9218189df0e523e9388656872db8b7cb3bd0e79dd5f |
| `contract_negative_probes_rejected` | PASS | 6 negative contract probes rejected |
| `pres_negative_preserve_check_removal` | PASS | control defect_count=0; schema-valid removed-check mutant detected as `PRES-DEFECT-MANDATORY-CHECK-REMOVED rc.f0.b0.0`; dangling removal differential exit 1 defect_count=1 |

## Numerical notes

- Corpus: 49 inspected positive TIR fixtures, 6 executable in DB-1.0
  (DB-1.0 adds the `const` text/bytes form; every DB-0.1 program is inside
  DB-1.0), 43 unsupported, defect_count 0.
- Fuzz: 2000 generated DB-0.1 programs (inside DB-1.0), seed 1, defect_count 0; `duration_ms`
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
