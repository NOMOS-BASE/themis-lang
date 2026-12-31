# Preservation and TCB feature map

## Requirement to case

| Requirement (THEMIS-PRES-001 / WP-13) | Case(s) |
|---|---|
| Frozen-corpus differential execution: cases 49, defect_count 0 (PRES-02) | `pres_corpus_cases49_zero_defects`, `pres_corpus_record_shape` |
| Deterministic corpus report apart from duration (PRES-10) | `pres_corpus_deterministic_report`, `pres_corpus_matches_recorded_artifact` |
| Deterministic subset-generator fuzz run, cases 2000 seed 1, defect_count 0 (PRES-02, PRES-15) | `pres_fuzz_2000_seed1_zero_defects`, `pres_fuzz_deterministic_report`, `pres_fuzz_matches_recorded_artifact` |
| Harness detects an injected pass disagreement (PRES-08) | `pres_inject_mismatch_corpus_detected`, `pres_inject_mismatch_fuzz_detected` |
| TCB manifest closed schema and manifest content hash recompute (PRES-11, PRES-14) | `tcb_development_manifest_valid`, `tcb_staging_manifest_valid`, `tcb_production_manifest_valid` |
| Base members: TIR decoder, verifier with rule set and version, policy engine, decision emitter, proof kernel, bytecode decoder, VM, runtime-evolution components (PRES-11) | `tcb_base_members_present` |
| P-02 tir-opt validated with evidence reference, not a trusted base member (PRES-01, PRES-07) | `tcb_tir_opt_validated_evidence` |
| P-03/P-04 themis-llvm, LLVM passes and pinned LLVM 21.0.0 in the TCB; development justification, staging/production validated or explicitly accepted (PRES-05, PRES-12) | `tcb_llvm_members_per_profile` |
| Assumption records: host toolchain, LLVM pin, seed compiler, OS, hardware, crypto; pins and production acceptance (PRES-13) | `tcb_assumption_records_complete` |
| Per-profile rules: profile delta partition, planned forbidden in staging/production, production assurance package ref and distinct reviewer | `tcb_profile_rules` |
| Negative preservation: removing a mandatory `runtime_checks` record (overflow) must be detected while the unremoved control passes (PRES-02, GATE-11 item 4) | `pres_negative_preserve_check_removal` |
| Negative TCB probes: planned production entry, missing independent approval, assumption without trigger/expiry, validated coverage mismatch, unknown field, hash mismatch | `tcb_negative_probes_rejected` |
| Preservation contract fields: pass id, version, contract, mechanism, evidence (PRES-01) | `contract_schema_fields` |
| Contract evidence bound to recorded corpus report and TCB justification bound to corpus/fuzz reports | `contract_evidence_binding` |
| Negative contract probes: defect_count, mechanisms, validator, promotion_eligible, unknown field, missing evidence field | `contract_negative_probes_rejected` |

## Evidence artifacts read

- `docs/design/preservation-report-tir-opt-contract.json`
- `docs/design/preservation-report-tir-opt-corpus.json`
- `docs/design/preservation-report-tir-opt-fuzz-2000-s1.json`
- `docs/design/tcb-manifest.development.json`
- `docs/design/tcb-manifest.staging.json`
- `docs/design/tcb-manifest.production.json`
- `spec/tir/fixtures/` (frozen TIR corpus)
- `tests/preservation/cases/negative-preserve-check-removal/` (control and removed-check TIR fixtures)
- `spec/preservation/themis-preservation-and-tcb.md` (presence check)
