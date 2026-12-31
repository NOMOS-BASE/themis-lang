# Preservation and TCB conformance results

## Recorded run

- Date: 2027-01-01 (Asia/Ho_Chi_Minh)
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
| `tcb_development_manifest_valid` | PASS | manifest hash recomputed 098b24f05a609996ea0ad453f000fc8dcccece123151e9633ec2ac7d4c502c65 |
| `tcb_staging_manifest_valid` | PASS | manifest hash recomputed 8cf71dbba0a2daa4355c95ca7ce971612dca7a0e7b0e97b8495250435610bd8f |
| `tcb_production_manifest_valid` | PASS | manifest hash recomputed 87a093a1725ded690db9e4c9e2e13e15b373bbe13a5ad9e72279d26cd38dfe1d |
| `tcb_base_members_present` | PASS | decoder, verifier+ruleset, policy, decision emitter, proof kernel, bytecode decoder, VM, five runtime-evolution entries in 3 profiles |
| `tcb_tir_opt_validated_evidence` | PASS | TCB-TIR-OPT coverage validated, acceptance validated, contract and report references in 3 profiles |
| `tcb_llvm_members_per_profile` | PASS | themis-llvm 0.0.1 source digest ae5e75bea122 bound to TCB-LLVM-LOWER/PASSES in 3 profiles; pinned LLVM 21.0.0 in TCB with profile rules (t15 asserts real version, non-null content_hash recomputed from `compiler/crates/llvm/src/**/*.rs`, coverage uncovered, development_only vs explicitly_accepted) |
| `tcb_assumption_records_complete` | PASS | six assumption classes with pins; production all accepted |
| `tcb_profile_rules` | PASS | profile delta partitions non-base entries; production package ref and distinct reviewer |
| `tcb_negative_probes_rejected` | PASS | 6 negative TCB probes rejected |
| `contract_schema_fields` | PASS | pass_id/version/contract/mechanisms/evidence valid |
| `contract_evidence_binding` | PASS | corpus report sha256 5ebc0c2778ae4d44a66dfadf95801c759076a639c3ecc2d2e518c45d62f50fb0; fuzz report sha256 0eb2cb9739bbad0e9b163b716e43dcdd1fffac0b4b3354acd15c6ac0d4b65e33 |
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
