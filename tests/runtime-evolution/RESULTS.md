# Runtime-evolution conformance suite results

Deterministic record of the last run; no timestamps, paths or process ids.

- Total: 58
- Passed: 58
- Failed: 0

| Case | Title | Result | Checks | Spec |
|---|---|---|---|---|
| C01 | LOAD-01 module load, generation identity, export table and evidence | PASS | 12 | THEMIS-REVEVO-001 6.2 LOAD-01; D-13 |
| C02 | LOAD-02 replace while stack frame active; live frame completes on old | PASS | 29 | THEMIS-REVEVO-001 6.2 LOAD-02; 6.3 |
| C03 | LOAD-03 third load while old reachable fails closed, no purge-kill | PASS | 23 | THEMIS-REVEVO-001 6.2 LOAD-03; D-13 |
| C04 | LOAD-04 unload gate over six handle categories in order | PASS | 57 | THEMIS-REVEVO-001 6.2 LOAD-04; 2.3 |
| C05 | LOAD-05 body-only accepted; export/signature TIR-CHANGE-CLASS-01; field-layout REVO-ERR-ABI | PASS | 15 | THEMIS-REVEVO-001 6.2 LOAD-05; 1.4 step 5; 1.4 step 6 |
| C06 | MIG-01 forward contract validates then commits and transforms state | PASS | 6 | THEMIS-REVEVO-001 6.2 MIG-01; 3.2 |
| C07 | MIG-01 invalid contract aborts, keeps old generation, traffic continues | PASS | 5 | THEMIS-REVEVO-001 6.2 MIG-01; 3.2 |
| C08 | MIG-01 state incompatibility reject_switch_rollback keeps old generation | PASS | 5 | THEMIS-REVEVO-001 6.2 MIG-01; 3.2 |
| C09 | MIG-01 irreversible rollback fail closed; reverse transform restores state | PASS | 6 | THEMIS-REVEVO-001 6.2 MIG-01; 3.2 |
| C10 | Quiesce D-29 tier L0 maps to process; L0 aot_native loads and executes | PASS | 6 | THEMIS-REVEVO-001 2.4; 1.1; D-29 |
| C11 | Quiesce D-29 tier L1 maps to process; L1 aot_native loads and executes | PASS | 6 | THEMIS-REVEVO-001 2.4; 1.1; D-29 |
| C12 | Quiesce D-29 tier L2 maps to version; L2 aot_native loads and executes | PASS | 6 | THEMIS-REVEVO-001 2.4; 1.1; D-29 |
| C13 | Quiesce D-29 tier L3 maps to version; L3 aot_native loads and executes | PASS | 6 | THEMIS-REVEVO-001 2.4; 1.1; D-29 |
| C14 | Quiesce D-29 tier L4 maps to generation; accepted record | PASS | 7 | THEMIS-REVEVO-001 2.4; 1.5 |
| C15 | Reachability stack_frame blocks unload with REV-E-REACHABLE, reclaim after release | PASS | 7 | THEMIS-REVEVO-001 2.1; 2.3 |
| C16 | Reachability callback outstanding blocks unload, reclaim after release | PASS | 7 | THEMIS-REVEVO-001 2.1; 2.3; 6.3 |
| C17 | Reachability thread blocks unload across threads, reclaim after release | PASS | 7 | THEMIS-REVEVO-001 2.1; 2.3; 6.3 |
| C18 | Reachability task blocks unload, reclaim after release | PASS | 7 | THEMIS-REVEVO-001 2.1; 2.3; 6.3 |
| C19 | Reachability function_reference blocks unload, reclaim after release | PASS | 7 | THEMIS-REVEVO-001 2.1; 2.3; 6.3 |
| C20 | Reachability external_handle blocks unload, reclaim after release | PASS | 7 | THEMIS-REVEVO-001 2.1; 2.3 |
| C21 | Negative: unknown generation rejected on report, register, unload and call | PASS | 5 | THEMIS-REVEVO-001 2.2; 2.3 |
| C22 | Negative: unload without accepted quiescence rejected REVO-ERR-QUIESCE | PASS | 6 | THEMIS-REVEVO-001 1.5; 2.3 |
| C23 | Negative: unload of current generation rejected REVO-ERR-INVALID-STATE | PASS | 4 | THEMIS-REVEVO-001 2.3 |
| C24 | Quiesce not accepted while reachable; accepted record is schema-valid | PASS | 7 | THEMIS-REVEVO-001 1.5; 2.4 |
| C25 | Rollback is a switch to retained generation, dispatch swapped, evidence valid | PASS | 8 | THEMIS-REVEVO-001 1.5; 4.4 |
| C26 | Negative: stale durable write_seq rejected REVO-ERR-STALE | PASS | 3 | THEMIS-REVEVO-001 4.5; 8 |
| C27 | Supervisor health probe, graceful stop, durable state and evidence | PASS | 8 | THEMIS-REVEVO-001 4.1; 4.2; 4.5 |
| C28 | Supervisor health timeout triggers one bounded restart and recovers | PASS | 7 | THEMIS-REVEVO-001 4.2; 4.3; 4.6 |
| C29 | Supervisor unhealthy worker exhausts max_restarts and fails closed | PASS | 7 | THEMIS-REVEVO-001 4.3; 8 REVO-ERR-RESTART-POLICY |
| C30 | Worker SIGKILL recovery restarts durable generation, state intact | PASS | 9 | THEMIS-REVEVO-001 4.6 |
| C31 | Supervisor SIGKILL then restart from same durable dir recovers state | PASS | 14 | THEMIS-REVEVO-001 4.5; 4.6 |
| C32 | Supervisor replace and rollback using verified retained archive | PASS | 16 | THEMIS-REVEVO-001 4.4; 3.3; SUP-01 |
| C33 | Rollback limitation: external side effect is not undone | PASS | 7 | THEMIS-REVEVO-001 4.7 |
| C34 | Negative: deployment record without documented limitation rejected | PASS | 4 | THEMIS-REVEVO-001 4.7; 8 REVO-ERR-DEPLOYMENT |
| C35 | Negative: mechanism none with compensated true rejected | PASS | 4 | THEMIS-REVEVO-001 4.7; 8 REVO-ERR-DEPLOYMENT |
| C36 | Supervisor irreversible migration rollback fails closed | PASS | 6 | THEMIS-REVEVO-001 3.2; 4.7 |
| C37 | Supervisor invalid migration validation aborts, keeps old generation | PASS | 6 | THEMIS-REVEVO-001 3.2; 3.3 |
| C38 | Supervisor third load rejected BC-GEN-THIRD-LOAD, no purge | PASS | 7 | THEMIS-REVEVO-001 1.2; 2.3 |
| C39 | Worker death during pending replacement aborts keep old generation | PASS | 9 | THEMIS-REVEVO-001 4.6 |
| C40 | Crash with pending replacement on disk aborts on recovery | PASS | 9 | THEMIS-REVEVO-001 4.5; 4.6 |
| C41 | Negative: tampered rollback archive fails closed REVO-ERR-ARCHIVE | PASS | 9 | THEMIS-REVEVO-001 4.4; 8 REVO-ERR-ARCHIVE |
| C42 | Negative: missing rollback archive fails closed REVO-ERR-ARCHIVE | PASS | 9 | THEMIS-REVEVO-001 4.4; 8 REVO-ERR-ARCHIVE |
| C43 | Identical supervisor sequence gives byte-identical stdout and evidence | PASS | 4 | THEMIS-REVEVO-001 5; F2 determinism |
| C44 | Runtime evidence schema: 13 examples and all emitted records valid | PASS | 6 | THEMIS-REVEVO-001 7; schema |
| C45 | POL-ROLLBACK-READINESS ready on succeeded rollback evidence | PASS | 3 | THEMIS-REVEVO-001 5; POL-ROLLBACK-READINESS |
| C46 | POL-ROLLBACK-READINESS ready on irreversible evidence | PASS | 2 | THEMIS-REVEVO-001 5; POL-ROLLBACK-READINESS |
| C47 | POL-ROLLBACK-READINESS fails closed on missing conditions | PASS | 5 | THEMIS-REVEVO-001 5; POL-ROLLBACK-READINESS |
| C48 | POL-ROLLBACK-READINESS fails closed on unsupported version or hash mismatch | PASS | 2 | THEMIS-REVEVO-001 5; POL-ROLLBACK-READINESS |
| C49 | Negative: migration direction outside the closed set rejected REVO-ERR-MIGRATION, no durable write | PASS | 13 | THEMIS-REVEVO-001 3.1; 8 REVO-ERR-MIGRATION |
| C50 | Crash window: state pending flag without pending.json aborts on recovery with evidence | PASS | 11 | THEMIS-REVEVO-001 4.5; 4.6; 7 |
| C51 | Crash window: pending.json without state flag aborts on recovery with evidence | PASS | 10 | THEMIS-REVEVO-001 4.5; 4.6; 7 |
| C52 | Supervisor slow-start readiness within worker_start_timeout_ms avoids restart loop | PASS | 10 | THEMIS-REVEVO-001 4.2; 4.3; 4.6 |
| C53 | LOAD-05 layout scope: field_layout schema member, spec and README updated | PASS | 13 | THEMIS-REVEVO-001 6.2 LOAD-05; 9.3 item 7 |
| C54 | Section 8 stable error code table closed over suite codes; REV-E-MIGRATION prefix only | PASS | 7 | THEMIS-REVEVO-001 8 |
| C55 | L0-L3 native lifecycle: load, dispatch, third load, reclaim, reload and rollback | PASS | 14 | THEMIS-REVEVO-001 1.1; 1.2; 1.5; 2.3; D-29 |
| C56 | LOAD-05 field-level layout: same-size swap, type/name change and omission rejected REVO-ERR-ABI | PASS | 10 | THEMIS-REVEVO-001 6.2 LOAD-05; 1.4 step 6 |
| C57 | Supervisor L2 aot_native generation archive retained, verified and rolled back | PASS | 15 | THEMIS-REVEVO-001 4.4; 3.3; 1.1 |
| C58 | Native machine-code bridge: LLVM-generated executables load, dispatch, replace, roll back and reclaim | PASS | 17 | THEMIS-REVEVO-001 1.1; 9.3 item 8; D-29 |

## Checks per case

### C01 - LOAD-01 module load, generation identity, export table and evidence

- ok: LOAD-01 emits 2 schema-valid JSON record(s)
- ok: LOAD-01 generation is fixture.revevo.order@g1
- ok: LOAD-01 generation 1 is current
- ok: LOAD-01 dispatch slot installed
- ok: LOAD-01 call executes generation 1
- ok: LOAD-01 emits runtime evidence
- ok: evidence class is test
- ok: evidence records current generation @g1
- ok: evidence records committed replacement event
- ok: manifest identity matches TIR module_id
- ok: manifest generation matches header
- ok: manifest tier L4 bytecode carrier

### C02 - LOAD-02 replace while stack frame active; live frame completes on old

- ok: LOAD-02 emits 6 schema-valid JSON record(s)
- ok: LOAD-02 vm path: hot-reload makes @g2 current while frame live
- ok: LOAD-02 vm path: new call enters @g2
- ok: LOAD-02 vm path: live frame completes on @g1
- ok: LOAD-02 vm path: registry report lists live stack_frame handle
- ok: LOAD-02 vm path: old generation not reclaimable while frame live
- ok: LOAD-02 vm path: unload rejected with REV-E-REACHABLE
- ok: LOAD-02 vm path: old generation retained after rejected unload
- ok: LOAD-02 vm path: empty report after frame release
- ok: LOAD-02 vm path: quiescence accepted after drain
- ok: LOAD-02 vm path: old generation reclaimed only after release and quiesce
- ok: LOAD-02 vm path: evidence records the expected carrier and tier
- ok: LOAD-02 native path: hot-reload makes @g2 current while frame live
- ok: LOAD-02 native path: new call enters @g2
- ok: LOAD-02 native path: live frame completes on @g1
- ok: LOAD-02 native path: registry report lists live stack_frame handle
- ok: LOAD-02 native path: old generation not reclaimable while frame live
- ok: LOAD-02 native path: unload rejected with REV-E-REACHABLE
- ok: LOAD-02 native path: old generation retained after rejected unload
- ok: LOAD-02 native path: empty report after frame release
- ok: LOAD-02 native path: quiescence accepted after drain
- ok: LOAD-02 native path: old generation reclaimed only after release and quiesce
- ok: LOAD-02 native path: evidence records the expected carrier and tier
- ok: reachability report record carries the stack_frame hold on both paths
- ok: VM path quiescence record accepted at generation level
- ok: native path quiescence record accepted at version level
- ok: LOAD-02 emits one runtime evidence record per execution path
- ok: evidence records committed replacement to @g2 on both paths
- ok: LOAD-02 executes on both the VM bytecode and native carriers

### C03 - LOAD-03 third load while old reachable fails closed, no purge-kill

- ok: LOAD-03 emits 2 schema-valid JSON record(s)
- ok: LOAD-03 vm path: third load fails closed with BC-GEN-THIRD-LOAD
- ok: LOAD-03 vm path: evidence records rejected_third_generation event
- ok: LOAD-03 vm path: rejected event carries BC-GEN-THIRD-LOAD
- ok: LOAD-03 vm path: no purge-and-kill, g1 not reclaimed
- ok: LOAD-03 vm path: live frame continues to completion on g1
- ok: LOAD-03 vm path: third generation not installed
- ok: LOAD-03 vm path: g1 reclaims after release and quiesce
- ok: LOAD-03 vm path: evidence records the expected carrier and tier
- ok: LOAD-03 native path: third load fails closed with BC-GEN-THIRD-LOAD
- ok: LOAD-03 native path: evidence records rejected_third_generation event
- ok: LOAD-03 native path: rejected event carries BC-GEN-THIRD-LOAD
- ok: LOAD-03 native path: no purge-and-kill, g1 not reclaimed
- ok: LOAD-03 native path: live frame continues to completion on g1
- ok: LOAD-03 native path: third generation not installed
- ok: LOAD-03 native path: g1 reclaims after release and quiesce
- ok: LOAD-03 native path: evidence records the expected carrier and tier
- ok: LOAD-03 emits one runtime evidence record per execution path
- ok: evidence event matches rejection
- ok: rejected event names @g3 as target
- ok: evidence event matches rejection
- ok: rejected event names @g3 as target
- ok: LOAD-03 executes on both the VM bytecode and native carriers

### C04 - LOAD-04 unload gate over six handle categories in order

- ok: LOAD-04 emits 6 schema-valid JSON record(s)
- ok: LOAD-04 vm path: report lists all six handle categories
- ok: LOAD-04 vm path: reachable resources in registration order
- ok: LOAD-04 vm path: unload rejected while six categories held
- ok: LOAD-04 vm path: removal step 1 observed
- ok: LOAD-04 vm path: unload rejected at removal step 1
- ok: LOAD-04 vm path: no reclamation at removal step 1
- ok: LOAD-04 vm path: removal step 2 observed
- ok: LOAD-04 vm path: unload rejected at removal step 2
- ok: LOAD-04 vm path: no reclamation at removal step 2
- ok: LOAD-04 vm path: removal step 3 observed
- ok: LOAD-04 vm path: unload rejected at removal step 3
- ok: LOAD-04 vm path: no reclamation at removal step 3
- ok: LOAD-04 vm path: removal step 4 observed
- ok: LOAD-04 vm path: unload rejected at removal step 4
- ok: LOAD-04 vm path: no reclamation at removal step 4
- ok: LOAD-04 vm path: removal step 5 observed
- ok: LOAD-04 vm path: unload rejected at removal step 5
- ok: LOAD-04 vm path: no reclamation at removal step 5
- ok: LOAD-04 vm path: report empty after last release
- ok: LOAD-04 vm path: quiescence accepted with accepted_after_seq
- ok: LOAD-04 vm path: quiescence record carries the tier-mapped level
- ok: LOAD-04 vm path: reclaim occurs only after registry empty and quiesce accepted
- ok: LOAD-04 vm path: evidence records the expected carrier
- ok: LOAD-04 native path: report lists all six handle categories
- ok: LOAD-04 native path: reachable resources in registration order
- ok: LOAD-04 native path: unload rejected while six categories held
- ok: LOAD-04 native path: removal step 1 observed
- ok: LOAD-04 native path: unload rejected at removal step 1
- ok: LOAD-04 native path: no reclamation at removal step 1
- ok: LOAD-04 native path: removal step 2 observed
- ok: LOAD-04 native path: unload rejected at removal step 2
- ok: LOAD-04 native path: no reclamation at removal step 2
- ok: LOAD-04 native path: removal step 3 observed
- ok: LOAD-04 native path: unload rejected at removal step 3
- ok: LOAD-04 native path: no reclamation at removal step 3
- ok: LOAD-04 native path: removal step 4 observed
- ok: LOAD-04 native path: unload rejected at removal step 4
- ok: LOAD-04 native path: no reclamation at removal step 4
- ok: LOAD-04 native path: removal step 5 observed
- ok: LOAD-04 native path: unload rejected at removal step 5
- ok: LOAD-04 native path: no reclamation at removal step 5
- ok: LOAD-04 native path: report empty after last release
- ok: LOAD-04 native path: quiescence accepted with accepted_after_seq
- ok: LOAD-04 native path: quiescence record carries the tier-mapped level
- ok: LOAD-04 native path: reclaim occurs only after registry empty and quiesce accepted
- ok: LOAD-04 native path: evidence records the expected carrier
- ok: one REV-E-REACHABLE unload error emitted per execution path
- ok: unload error lists six categories in registration order
- ok: unload error lists six categories in registration order
- ok: LOAD-04 emits a final reachability report per execution path
- ok: final reachability report is query 7
- ok: final report reclaimable with empty resources
- ok: final reachability report is query 7
- ok: final report reclaimable with empty resources
- ok: LOAD-04 accepted quiescence records carry generation (VM) and version (native) levels
- ok: LOAD-04 executes on both the VM bytecode and native carriers

### C05 - LOAD-05 body-only accepted; export/signature TIR-CHANGE-CLASS-01; field-layout REVO-ERR-ABI

- ok: LOAD-05 emits 1 schema-valid JSON record(s)
- ok: body-only pair A accepted and committed
- ok: export change rejected with TIR-CHANGE-CLASS-01
- ok: export change leaves current generation unchanged
- ok: signature change rejected with TIR-CHANGE-CLASS-01
- ok: signature rejection keeps old generation serving
- ok: same-size field-layout change rejected with REVO-ERR-ABI
- ok: field-layout rejection leaves current generation unchanged
- ok: field-layout rejection keeps old generation serving
- ok: LOAD-05 emits one runtime evidence record
- ok: only the body-only reload committed a replacement to @g2
- ok: no rejected replacement event emitted
- ok: evidence records the field-layout rejection with REVO-ERR-ABI
- ok: both rejected changes carry TIR-CHANGE-CLASS-01
- ok: the field-layout rejection carries REVO-ERR-ABI

### C06 - MIG-01 forward contract validates then commits and transforms state

- ok: MIG-01 emits 11 schema-valid JSON record(s)
- ok: forward contract validates before traffic shift
- ok: forward validation action proceed with no failing checks
- ok: forward migration commits with null rejection code
- ok: forward transform applied to state
- ok: traffic moves to @g2 after validation

### C07 - MIG-01 invalid contract aborts, keeps old generation, traffic continues

- ok: invalid contract yields validated false and action abort_keep_old_generation
- ok: failing check STATE_FIELDS_PRESENT recorded
- ok: aborted event carries REVO-ERR-MIGRATION-VALIDATION
- ok: old generation stays current after invalid migration
- ok: traffic continues on old generation

### C08 - MIG-01 state incompatibility reject_switch_rollback keeps old generation

- ok: state incompatibility records action reject_switch_rollback
- ok: state incompatibility replacement event rolled_back with REVO-ERR-MIGRATION
- ok: rollback event records failed_validation and state_migration none
- ok: old generation retained as current after incompatibility
- ok: traffic continues on old generation

### C09 - MIG-01 irreversible rollback fail closed; reverse transform restores state

- ok: irreversible contract validates before traffic shift
- ok: irreversible rollback records failed_not_available/irreversible_no_reverse
- ok: reverse migration rollback records succeeded/reverse_applied
- ok: irreversible rollback fails closed, current unchanged
- ok: declared reverse transform rolls state back
- ok: reverse transform restores before-state

### C10 - Quiesce D-29 tier L0 maps to process; L0 aot_native loads and executes

- ok: L0 native manifest validates
- ok: L0 maps to process quiescence level
- ok: L0 aot_native unit loads as @g1
- ok: L0 native dispatch returns the generation result
- ok: L0 quiescence record accepted at process level
- ok: accepted_after_seq is set

### C11 - Quiesce D-29 tier L1 maps to process; L1 aot_native loads and executes

- ok: L1 native manifest validates
- ok: L1 maps to process quiescence level
- ok: L1 aot_native unit loads as @g1
- ok: L1 native dispatch returns the generation result
- ok: L1 quiescence record accepted at process level
- ok: accepted_after_seq is set

### C12 - Quiesce D-29 tier L2 maps to version; L2 aot_native loads and executes

- ok: L2 native manifest validates
- ok: L2 maps to version quiescence level
- ok: L2 aot_native unit loads as @g1
- ok: L2 native dispatch returns the generation result
- ok: L2 quiescence record accepted at version level
- ok: accepted_after_seq is set

### C13 - Quiesce D-29 tier L3 maps to version; L3 aot_native loads and executes

- ok: L3 native manifest validates
- ok: L3 maps to version quiescence level
- ok: L3 aot_native unit loads as @g1
- ok: L3 native dispatch returns the generation result
- ok: L3 quiescence record accepted at version level
- ok: accepted_after_seq is set

### C14 - Quiesce D-29 tier L4 maps to generation; accepted record

- ok: L4 bytecode manifest validates
- ok: L4 bytecode unit loads as @g1
- ok: L4 VM dispatch returns the generation result
- ok: L4 maps to generation quiescence level
- ok: quiescence accepted with empty registry
- ok: quiescence record carries level generation
- ok: accepted_after_seq is set

### C15 - Reachability stack_frame blocks unload with REV-E-REACHABLE, reclaim after release

- ok: registry report lists stack_frame and reclaimable false
- ok: unload rejected with REV-E-REACHABLE while stack_frame held
- ok: unload error carries the stack_frame resource
- ok: no reclamation while stack_frame held
- ok: quiescence accepted after stack_frame released
- ok: generation reclaimed after stack_frame released and quiesced
- ok: current generation keeps serving after reclaim

### C16 - Reachability callback outstanding blocks unload, reclaim after release

- ok: registry report lists callback and reclaimable false
- ok: unload rejected with REV-E-REACHABLE while callback held
- ok: unload error carries the callback resource
- ok: no reclamation while callback held
- ok: quiescence accepted after callback released
- ok: generation reclaimed after callback released and quiesced
- ok: current generation keeps serving after reclaim

### C17 - Reachability thread blocks unload across threads, reclaim after release

- ok: registry report lists thread and reclaimable false
- ok: unload rejected with REV-E-REACHABLE while thread held
- ok: unload error carries the thread resource
- ok: no reclamation while thread held
- ok: quiescence accepted after thread released
- ok: generation reclaimed after thread released and quiesced
- ok: current generation keeps serving after reclaim

### C18 - Reachability task blocks unload, reclaim after release

- ok: registry report lists task and reclaimable false
- ok: unload rejected with REV-E-REACHABLE while task held
- ok: unload error carries the task resource
- ok: no reclamation while task held
- ok: quiescence accepted after task released
- ok: generation reclaimed after task released and quiesced
- ok: current generation keeps serving after reclaim

### C19 - Reachability function_reference blocks unload, reclaim after release

- ok: registry report lists function_reference and reclaimable false
- ok: unload rejected with REV-E-REACHABLE while function_reference held
- ok: unload error carries the function_reference resource
- ok: no reclamation while function_reference held
- ok: quiescence accepted after function_reference released
- ok: generation reclaimed after function_reference released and quiesced
- ok: current generation keeps serving after reclaim

### C20 - Reachability external_handle blocks unload, reclaim after release

- ok: registry report lists external_handle and reclaimable false
- ok: unload rejected with REV-E-REACHABLE while external_handle held
- ok: unload error carries the external_handle resource
- ok: no reclamation while external_handle held
- ok: quiescence accepted after external_handle released
- ok: generation reclaimed after external_handle released and quiesced
- ok: current generation keeps serving after reclaim

### C21 - Negative: unknown generation rejected on report, register, unload and call

- ok: report_code rejects unknown generation with REVO-ERR-UNKNOWN-GENERATION
- ok: register_code rejects unknown generation with REVO-ERR-UNKNOWN-GENERATION
- ok: unload_code rejects unknown generation with REVO-ERR-UNKNOWN-GENERATION
- ok: call_code rejects unknown generation with REVO-ERR-UNKNOWN-GENERATION
- ok: active generation unaffected by unknown-generation queries

### C22 - Negative: unload without accepted quiescence rejected REVO-ERR-QUIESCE

- ok: unload without quiescence rejected with REVO-ERR-QUIESCE
- ok: old generation retained after rejected unload
- ok: no reclamation without accepted quiescence
- ok: unload succeeds once quiescence accepted
- ok: reclaimed after gate opens; current still serves
- ok: no rejected replacement event produced by failed unload

### C23 - Negative: unload of current generation rejected REVO-ERR-INVALID-STATE

- ok: unload of current generation @g1 rejected
- ok: current generation unchanged after rejected unload
- ok: unload of new current generation @g2 rejected
- ok: current generation still serves

### C24 - Quiesce not accepted while reachable; accepted record is schema-valid

- ok: quiesce not accepted while a handle is held
- ok: blocked quiescence lists the held task handle
- ok: blocked quiescence record is schema-valid
- ok: quiesce accepted after release with accepted_after_seq
- ok: accepted quiescence at generation level
- ok: accepted quiescence record is schema-valid
- ok: accepted record has empty resources and sequence

### C25 - Rollback is a switch to retained generation, dispatch swapped, evidence valid

- ok: rollback swaps current back to @g1 with @g2 previous
- ok: rollback result succeeded with no state migration
- ok: runtime registry reports swapped generations
- ok: dispatch slot swapped to @g1 and call returns 1
- ok: rollback event record matches switch
- ok: runtime evidence emitted by rollback is schema-valid
- ok: evidence records @g1 current after rollback
- ok: evidence records @g2 old after rollback

### C26 - Negative: stale durable write_seq rejected REVO-ERR-STALE

- ok: equal write_seq rejected as stale
- ok: lower write_seq rejected as stale
- ok: higher write_seq accepted and persisted

### C27 - Supervisor health probe, graceful stop, durable state and evidence

- ok: supervisor run exits 0
- ok: health probe reports no_failure
- ok: status reports @g1 current and rollback target
- ok: durable state record is schema-valid
- ok: c27 evidence validates against schema
- ok: evidence records health_probe events
- ok: healthy run records no fault injection
- ok: running marker removed on clean shutdown

### C28 - Supervisor health timeout triggers one bounded restart and recovers

- ok: supervisor run recovers and exits 0
- ok: scripted probe after recovery reports no_failure
- ok: c28 evidence validates against schema
- ok: first probe recorded unreachable on timeout
- ok: exactly one bounded restart attempt
- ok: recovery event confirms durable state intact
- ok: restarted worker reports healthy

### C29 - Supervisor unhealthy worker exhausts max_restarts and fails closed

- ok: supervisor exits 3 on escalation fail_closed_stop
- ok: c29 evidence validates against schema
- ok: only one restart performed before intensity exceeded
- ok: escalation event recorded
- ok: escalation detail names max_restarts=1 and fail_closed_stop
- ok: no recovery event on fail-closed stop
- ok: no rollback event on fail-closed stop

### C30 - Worker SIGKILL recovery restarts durable generation, state intact

- ok: supervisor survives worker SIGKILL and exits 0
- ok: worker SIGKILL triggers recovery attempt 1
- ok: worker restarted on durable generation
- ok: durable state intact after recovery
- ok: write_seq and pending state intact
- ok: durable state store checkpoint readable
- ok: c30 evidence validates against schema
- ok: evidence records SIGKILL fault injection
- ok: evidence records recovery with intact state

### C31 - Supervisor SIGKILL then restart from same durable dir recovers state

- ok: first supervisor ready and worker started
- ok: worker process alive before fault injection
- ok: orphaned worker exits after supervisor SIGKILL
- ok: unclean running marker left by SIGKILL
- ok: restarted supervisor exits 0
- ok: restarted supervisor reports recovered=true on durable generation @g1
- ok: running marker removed after clean shutdown
- ok: durable metadata recovered current and rollback target
- ok: retained rollback artifact for @g2 survives supervisor restart
- ok: evidence after restart validates against schema
- ok: evidence records supervisor SIGKILL fault injection
- ok: evidence records recovery of current generation
- ok: evidence records durable state store verified readable
- ok: evidence continuity: archive-retained events preserved across crash

### C32 - Supervisor replace and rollback using verified retained archive

- ok: replace and rollback script exits 0
- ok: replacement commits
- ok: rollback via retained artifact succeeds
- ok: rollback switches current to @g1 with @g2 rollback target
- ok: durable state record is schema-valid
- ok: durable state current generation is @g1
- ok: durable rollback target is @g2
- ok: retained generation archive record is schema-valid
- ok: rollback target archive_digest matches sha-256 of archive.json
- ok: every retained archive payload matches its artifact digest
- ok: archive payload digest binds the deployed payload bytes
- ok: c32 evidence validates against schema
- ok: evidence records one committed replacement to @g2
- ok: evidence records succeeded rollback from @g2 to @g1
- ok: probe observed worker on @g2 after replacement
- ok: final probe observes worker back on @g1 after rollback

### C33 - Rollback limitation: external side effect is not undone

- ok: external side effect file still exists after rollback
- ok: side effect file records the effect from @g2 and that rollback did not reverse it
- ok: deployment record validates against schema
- ok: evidence recovery event records the rollback limitation
- ok: evidence quotes the deployment rollback_limitation statement
- ok: deployment documents the rollback limitation
- ok: uncompensated external side effect declared with compensating mechanism

### C34 - Negative: deployment record without documented limitation rejected

- ok: supervisor refuses undocumented deployment record with exit 2
- ok: error names REVO-ERR-DEPLOYMENT and the undocumented limitation
- ok: no --evidence-out written when deployment record rejected
- ok: rejected deployment record stops before worker start and traffic shift

### C35 - Negative: mechanism none with compensated true rejected

- ok: supervisor refuses none+compensated deployment record with exit 2
- ok: error names REVO-ERR-DEPLOYMENT and none+compensated
- ok: no --evidence-out written when deployment record rejected
- ok: rejected deployment record stops before worker start and traffic shift

### C36 - Supervisor irreversible migration rollback fails closed

- ok: irreversible rollback fails closed with exit 3
- ok: rollback result is failed_not_available
- ok: current generation remains @g2 after failed rollback
- ok: c36 evidence validates against schema
- ok: rollback event records failed_not_available with irreversible_no_reverse
- ok: worker keeps serving @g2 after failed rollback

### C37 - Supervisor invalid migration validation aborts, keeps old generation

- ok: invalid migration is an expected rejection; supervisor keeps running
- ok: invalid migration rejected with REVO-ERR-MIGRATION-VALIDATION
- ok: old generation stays current; traffic keeps running
- ok: c37 evidence validates against schema
- ok: replacement event aborted with REVO-ERR-MIGRATION-VALIDATION
- ok: probe after rejection still observes @g1

### C38 - Supervisor third load rejected BC-GEN-THIRD-LOAD, no purge

- ok: third load rejection keeps supervisor running
- ok: second generation commits
- ok: third generation rejected with BC-GEN-THIRD-LOAD
- ok: current remains @g2 with @g1 retained
- ok: old generation archive is not purged on rejected third load
- ok: c38 evidence validates against schema
- ok: evidence records rejected_third_generation for @g3

### C39 - Worker death during pending replacement aborts keep old generation

- ok: worker death during pending replacement aborts and exits 3
- ok: replacement outcome is aborted
- ok: old generation @g1 kept as current
- ok: pending replacement cleared and current kept
- ok: pending replacement file removed on abort
- ok: c39 evidence validates against schema
- ok: evidence records aborted replacement to @g2
- ok: evidence records abort_keep_old_generation fault
- ok: evidence records recovery keeping @g1

### C40 - Crash with pending replacement on disk aborts on recovery

- ok: first clean startup reports recovered=false
- ok: recovery from crash with pending replacement exits 0
- ok: recovery continues on current generation @g1
- ok: pending cleared, current kept as @g1
- ok: pending replacement file removed after recovery
- ok: c40 evidence validates against schema
- ok: evidence records aborted pending replacement repl-0099
- ok: evidence records fault injection abort_keep_old_generation
- ok: evidence records pending replacement discarded

### C41 - Negative: tampered rollback archive fails closed REVO-ERR-ARCHIVE

- ok: phase one replaces to @g2 with @g1 rollback target
- ok: rollback target archive exists before tampering
- ok: rollback fails closed with exit 3 on tampered archive
- ok: rollback rejected with REVO-ERR-ARCHIVE on tampered archive
- ok: current generation remains @g2 after archive rejection
- ok: one failed rollback event recorded for tampered archive
- ok: no succeeded rollback event when archive verification fails
- ok: rollback event result is failed_validation for tampered archive
- ok: evidence remains schema-valid after archive rejection

### C42 - Negative: missing rollback archive fails closed REVO-ERR-ARCHIVE

- ok: phase one replaces to @g2 with @g1 rollback target
- ok: rollback target archive directory exists before removal
- ok: rollback fails closed with exit 3 on missing archive
- ok: rollback rejected with REVO-ERR-ARCHIVE on missing archive
- ok: current generation remains @g2 after archive rejection
- ok: one failed rollback event recorded for missing archive
- ok: no succeeded rollback event when archive verification fails
- ok: rollback event result is failed_not_available for missing archive
- ok: evidence remains schema-valid after archive rejection

### C43 - Identical supervisor sequence gives byte-identical stdout and evidence

- ok: identical script sequence produces byte-identical stdout
- ok: identical script sequence produces byte-identical runtime evidence
- ok: evidence sha-256 equal across runs
- ok: evidence contains no absolute filesystem paths

### C44 - Runtime evidence schema: 13 examples and all emitted records valid

- ok: thirteen example records under spec/runtime/fixtures
- ok: all 13 example records validate against the schema
- ok: collected runtime evidence from 10 supervisor runs
- ok: every emitted runtime evidence record validates against schema
- ok: schema validator rejects incomplete runtime evidence
- ok: schema validator rejects unknown member (closed object)

### C45 - POL-ROLLBACK-READINESS ready on succeeded rollback evidence

- ok: POL-ROLLBACK-READINESS ready on succeeded rollback evidence
- ok: supported runtime_evidence_version observed
- ok: evidence_class is test

### C46 - POL-ROLLBACK-READINESS ready on irreversible evidence

- ok: irreversible evidence collected
- ok: POL-ROLLBACK-READINESS ready on irreversible rollback evidence via failed_not_available/irreversible_no_reverse

### C47 - POL-ROLLBACK-READINESS fails closed on missing conditions

- ok: missing evidence yields runtime_evidence_missing
- ok: missing rollback event yields rollback_not_observed
- ok: reclaimed rollback target yields rollback_target_not_retained
- ok: missing fault_injection event yields supervisor_evidence_incomplete
- ok: no replacement event for current generation yields no_replacement_event

### C48 - POL-ROLLBACK-READINESS fails closed on unsupported version or hash mismatch

- ok: unsupported runtime_evidence_version fails closed
- ok: build_artifact_hash mismatch fails closed

### C49 - Negative: migration direction outside the closed set rejected REVO-ERR-MIGRATION, no durable write

- ok: invalid direction is an expected rejection; supervisor keeps running
- ok: bogus and wrongly cased direction rejected with REVO-ERR-MIGRATION
- ok: invalid direction never commits a replacement
- ok: old generation @g1 stays current and rollback target
- ok: no pending replacement recorded after direction rejection
- ok: direction rejection performs no durable state write (write_seq stays 1)
- ok: no pending.json written for an invalid direction
- ok: c49 evidence validates against schema
- ok: evidence records two aborted replacement events
- ok: aborted events carry REVO-ERR-MIGRATION
- ok: aborted events name @g1 to @g2 and the rejected migration id
- ok: evidence contains no committed replacement
- ok: worker keeps serving @g1 after direction rejection

### C50 - Crash window: state pending flag without pending.json aborts on recovery with evidence

- ok: phase one wrote durable state
- ok: crash window row: state flag set, pending.json absent
- ok: recovery from state-flagged pending without pending.json exits 0
- ok: recovery keeps @g1 as current
- ok: pending flag cleared, current stays @g1
- ok: recovery advances write_seq past the crash record
- ok: no pending.json appears after recovery
- ok: c50 evidence validates against schema
- ok: evidence records aborted replacement repl-0099 from @g1
- ok: evidence records fault injection naming the missing pending.json
- ok: evidence records recovery discarding repl-0099

### C51 - Crash window: pending.json without state flag aborts on recovery with evidence

- ok: phase one state carries no pending flag
- ok: recovery from pending.json without state flag exits 0
- ok: recovery keeps @g1 as current
- ok: pending cleared, current stays @g1
- ok: recovery advances write_seq past the clean record
- ok: pending.json removed after recovery
- ok: c51 evidence validates against schema
- ok: evidence records aborted repl-0099 from @g1 to @g2
- ok: evidence records fault injection for the in-flight pending record
- ok: evidence records recovery discarding repl-0099

### C52 - Supervisor slow-start readiness within worker_start_timeout_ms avoids restart loop

- ok: slow-starting worker within worker_start_timeout_ms does not fail closed
- ok: scripted probe after slow start reports no_failure
- ok: worker runs on durable generation @g1
- ok: c52 evidence validates against schema
- ok: initial probe recorded unreachable on the short probe timeout
- ok: slow start costs exactly one bounded restart, not a restart loop
- ok: no escalation fail_closed_stop on slow start
- ok: readiness probe within worker_start_timeout_ms observes healthy
- ok: recovery event recorded after slow-start restart
- ok: no rollback event on slow-start recovery

### C53 - LOAD-05 layout scope: field_layout schema member, spec and README updated

- ok: default manifest abi_profile.structures observed
- ok: abi_profile.structures change rejected with REVO-ERR-ABI
- ok: structure-class change leaves @g1 current
- ok: aborted replacement event carries REVO-ERR-ABI
- ok: body-only candidate with unchanged manifest members commits under LOAD-02
- ok: spec LOAD-05 defines the field-level layout entries (record, field, offset, size, type)
- ok: spec LOAD-05 states that a same total size field-layout change is rejected
- ok: spec no longer records the field-level layout limitation
- ok: runtime crate README documents the LOAD-05 field_layout detection
- ok: manifest schema carries the optional field_layout member
- ok: abi_profile schema layout-bearing members are the structure classes
- ok: record schema_version is 1.1
- ok: schema defines the field_layout_entry record

### C54 - Section 8 stable error code table closed over suite codes; REV-E-MIGRATION prefix only

- ok: section 8 table has 26 code rows
- ok: section 8 code rows match the closed table of THEMIS-REVEVO-001 0.1.0
- ok: REV-E-MIGRATION is not a table code row
- ok: section 8 records REV-E-MIGRATION as a message prefix
- ok: section 8 names the reused codes owned by other artifacts
- ok: every code asserted by this suite is owned by section 8 or a reused artifact: none
- ok: README no longer claims expected codes are outside the artifact table

### C55 - L0-L3 native lifecycle: load, dispatch, third load, reclaim, reload and rollback

- ok: L2 aot_native generation @g1 loads and executes
- ok: live native frame completes on @g1 after replacement
- ok: native replacement makes @g2 current and a new call enters @g2
- ok: native registry report lists the live stack_frame and is not reclaimable
- ok: native unload blocked by the reachability registry
- ok: third native load fails closed with BC-GEN-THIRD-LOAD and records the rejection
- ok: no native generation reclaimed while the frame is held
- ok: native quiescence accepted at version level
- ok: native old generation reclaimed after release and accepted quiescence
- ok: rollback with no retained old generation rejected REVO-ERR-ROLLBACK-UNAVAILABLE
- ok: native third generation loads after reclaim and executes
- ok: native rollback switches dispatch back to @g2
- ok: native rollback dispatch slot and call observe @g2
- ok: native lifecycle evidence records the aot_native carrier for every generation

### C56 - LOAD-05 field-level layout: same-size swap, type/name change and omission rejected REVO-ERR-ABI

- ok: same-size field-layout swap rejected with REVO-ERR-ABI
- ok: field-layout change leaves @g1 current
- ok: aborted replacement event carries REVO-ERR-ABI for the layout change
- ok: REVO-ERR-ABI message names the changed field offset, size or type
- ok: incoming generation omitting field_layout while current carries one rejected with REVO-ERR-ABI
- ok: omitted-layout rejection leaves @g1 current
- ok: unchanged field_layout body-only candidate commits
- ok: crate test covers the same-size field-layout change
- ok: crate test covers REVO-ERR-TIER for genuinely unsupported assets
- ok: crate test covers tier/carrier stability across a reload

### C57 - Supervisor L2 aot_native generation archive retained, verified and rolled back

- ok: native replace and rollback script exits 0
- ok: native replacement commits
- ok: native rollback via retained native archive succeeds
- ok: native rollback switches current to @g1 with @g2 rollback target
- ok: durable state record is schema-valid
- ok: durable state records the native generations
- ok: retained native generation archive record is schema-valid
- ok: native archive records tier L2, carrier aot_native and null bytecode_version
- ok: native archive carries one native_object artifact
- ok: native archive digest binds the deployed native payload bytes
- ok: rollback target archive_digest matches sha-256 of archive.json
- ok: retained native payload is restorable
- ok: c57 evidence validates against schema
- ok: native evidence records one committed replacement to @g2
- ok: native evidence records succeeded rollback from @g2 to @g1

### C58 - Native machine-code bridge: LLVM-generated executables load, dispatch, replace, roll back and reclaim

- ok: LLVM-generated Mach-O executable for qa.native.exec@g1 exits with 1
- ok: LLVM-generated Mach-O executable for qa.native.exec@g2 exits with 2
- ok: LLVM-generated Mach-O executable for qa.native.exec@g3 exits with 3
- ok: real LLVM-built native generation @g1 loads and executes through the executable bridge
- ok: live frame completes on the @g1 native executable after replacement
- ok: replacement makes the @g2 native executable current and a new call enters it
- ok: registry report lists the live frame and is not reclaimable
- ok: unload of the executed @g1 native generation blocked by the registry
- ok: third native executable load fails closed with BC-GEN-THIRD-LOAD
- ok: quiescence accepted at version level after release
- ok: executed @g1 native generation reclaimed after release and accepted quiescence
- ok: third native executable loads after reclaim and executes
- ok: rollback switches dispatch to the @g2 native executable and executes it
- ok: evidence records the aot_native carrier for every executed generation
- ok: spec records the DECIDED in-process boundary and the native executable bridge
- ok: crate integration test covers LLVM-generated native execution
- ok: crate integration test decodes a real native library object's module_meta and export symbol
