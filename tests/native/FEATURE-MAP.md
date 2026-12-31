# Native conformance suite feature map

Coverage map from the ABI profile ([spec ABI](../../spec/abi/themis-abi-arm64.md)),
the WP-11 and WP-12 exit criteria ([build plan](../../docs/plan/build-plan.md)) and
the bytecode artifact ([bytecode spec](../../spec/bytecode/themis-bytecode.md))
to the tests in this directory.

## WP-11 exit criteria

| Exit criterion | Suite evidence | Status |
|---|---|---|
| Representative programs compile and execute with results equal to the reference evaluator on the shared corpus | `e2e` group, 21 cases, three-way equality native = reference = VM (normal exits and VM-07/VM-08 traps) | pass |
| End-to-end native execution passes on macOS Apple Silicon ARM64 | `e2e` group: `file` reports Mach-O 64-bit executable arm64; each exe runs and exits with the expected low 8 bits | pass |
| ABI conformance suite passes | `abi` group, 25 cases (ABI-01..ABI-25) plus the `themis.abi_suite.v1` record check | pass (25/25; ABI-18 full escaped symbol names, ABI fixtures match frame-record codegen) |
| Trace from artifact to source map to TIR to source resolves; negative broken link is detected | `debug` group: ECMA-426 map schema, map-to-span trace, DWARF 5 info/line projection, multifile fixture, three negative cases | pass (10/10) |
| Every artifact records the pinned toolchain version | `provenance` group: closed `themis.build_provenance.v1` record, pin values and negative pin cases | pass |
| Two builds from identical inputs produce equal content hashes | `e2e` and `provenance` groups: IR, span table, source map, provenance and object are byte-identical across two builds; linked executable hash differs (Mach-O UUID), matching upstream `reproducible_binary=false` | partial: sidecars and object equal, executable bytes differ |

## WP-12 exit criteria

| Exit criterion | Suite evidence | Status |
|---|---|---|
| Same corpus on the reference evaluator and on the VM yields equal results | `wp12` group: 21 corpus cases, reference outcome equals VM outcome (including trap:VM-07 and trap:VM-08) | pass |
| Malformed or unvalidated bytecode is rejected before execution | `wp12` group: 4 decode codes (`BC-MAGIC`, `BC-FORMAT-VERSION`, `BC-SECTION-LENGTH`, `BC-SCHEMA-FIELD`) and 7 validation codes (`BV-PAYLOAD-FORM`, `BV-UNDECLARED-VALUE`, `BV-TYPE-MISMATCH`, `BV-FACT-COVERAGE`, `BV-IDENTITY-MISMATCH`, `BV-CF-MISSING-TERMINATOR`, `BV-UNKNOWN-CALLEE`) | pass |
| Differential execution of the shared corpus passes | `wp12` group and `e2e` group | pass |
| Unsupported bytecode constructs are reported rather than approximated | `wp12` group: unknown bytecode instruction `div` rejected as `BV-PAYLOAD-FORM`; TIR with `div` reported as `unsupported` by the reference evaluator and `UnsupportedProjection` by the projection | pass |

## ABI case map (CMP-ABI-01)

| Case | Spec property | Probe / check | Status |
|---|---|---|---|
| ABI-01 | 8 integer arguments in x0..x7 | `abi/abi01_sum8` | pass |
| ABI-02 | 9th integer argument on the stack | `abi/abi02_sum9` | pass |
| ABI-03 | 8 f64 arguments in d0..d7 | `abi/abi03_sum8f` | pass |
| ABI-04 | 9th f64 argument on the stack | `abi/abi04_sum9f` | pass |
| ABI-05 | independent x and d sequences | `abi/abi05_independent` | pass |
| ABI-06 | composite <= 16 bytes in x registers | `abi/abi06_record16` | pass |
| ABI-07 | composite > 16 bytes by address | `abi/abi07_record24` | pass |
| ABI-08 | HFA parameter in d registers | `abi/abi08_hfa2` | pass |
| ABI-09 | non-HFA mixed composite in x0/x1 | `abi/abi09_mixed_record` | pass |
| ABI-10 | scalar results x0 / d0 | `abi/abi10_scalar_results` | pass |
| ABI-11 | composite results x0/x1 and d0/d1 | `abi/abi11_composite_results` | pass |
| ABI-12 | large composite result through x8 sret | `abi/abi12_sret` (caller `add x8, sp, #N` + `bl`; callee `mov xN, x8` + store through `xN`; IR `ptr sret({ i64, i64, i64 })`) | pass |
| ABI-13 | callee-saved x19..x28 preservation | aggregate across 23 probe listings (0 writes, vacuous) | pass (vacuous) |
| ABI-14 | 16-byte stack alignment | `abi/abi14_stack_alignment` plus aggregate sp adjustment scan (59 adjustments) | pass |
| ABI-15 | frame record and incoming stack argument address | `abi/abi15_frame_record` | pass |
| ABI-16 | x18 reserved | aggregate across 23 probe listings | pass |
| ABI-17 | no red zone | aggregate across 23 probe listings | pass |
| ABI-18 | symbol naming and visibility | `abi/abi18_symbols` (`nm -m` sections/bindings) | pass |
| ABI-19 | no register/stack split of an argument | `abi/abi19_no_split` | pass |
| ABI-20 | sum type layout and tag | `abi/abi20_sum_layout` (runtime match + IR switch tags) | pass |
| ABI-21 | fat text value in two x registers | `abi/abi21_fat_text` | pass |
| ABI-22 | atomic seq_cst and monotonic lowering | `abi/abi22_atomic` (seq and relaxed probes, IR and assembly) | pass |
| ABI-23 | runtime-check and panic lowering | `abi/abi23_panic` reuses the panic abort/trap TIR cases; exact record, SIGABRT/SIGTRAP, `bl _themis_rt_panic` | pass |
| ABI-24 | entry point and startup sequence | `abi/abi24_entry` (`_main` and `_themis_main` symbols, startup call order _themis_rt_init / _themis_rt_process_init / _themis_main / _themis_rt_fini, exit 44 for 300) | pass |
| ABI-25 | varargs outside the profile | `abi/abi25_varargs` (source rejected `SYN-EXPECTED-IDENT`, no exe) | pass |

## Debug and provenance map

| Conformance ID | Requirement | Suite check | Status |
|---|---|---|---|
| CMP-MAP-01 | ECMA-426 version 3, no sourceRoot/sourcesContent, sources repo-relative, mappings valid | `debug` source-map schema single-file and multifile | pass |
| CMP-MAP-01 | Map segment resolves to the same span row (line, col, source) | `debug` source-map trace | pass |
| CMP-MAP-01 | DWARF 5 compiled from the same span table: producer, language 0x8000, name, comp_dir, line rows | `debug` DWARF5 compile unit metadata and line rows | pass: comp_dir present, min_inst_length 4, one row per non-generated span row, multifile file table and locations agree |
| CMP-MAP-01 | Negative: mutated span row or dropped hash binding detected | `debug` three negative cases | pass |
| CMP-PROV-01 | Provenance record shape, exact toolchain pin, seed, inputs, digests | `provenance` record check | pass |
| CMP-PROV-01 | Negative: floating, minor-only or missing toolchain pin rejected | `provenance` negative pin check | pass |

## Negative cases

| Case | Requirement | Result |
|---|---|---|
| `negative/unsupported_termination_unwind` | Unsupported TIR (`termination: unwind`) rejected with deterministic code | pass: rc 1, `LLVM-E-UNSUPPORTED` |
| `negative/panic_abort` | Panic lowers to `_themis_rt_panic`, exact record, SIGABRT | pass: signal -6, exact stderr record |
| `negative/panic_trap` | Trap runtime check writes exact record and executes `brk #0` | pass: signal -5, exact stderr record |

## ABI suite record (CMP-ABI-01, section 8.3)

| Requirement | Evidence | Status |
|---|---|---|
| `themis.abi_suite.v1` closed record with `record_kind: abi_suite`, `suite_id: CMP-ABI-01`, 25 cases ABI-01..ABI-25 ascending, each with `id`, `title`, `status`, `expected`, `observed`, `evidence_ref` | `tests/native/ABI_SUITE.json` generated and verified by `run_native_suite.py` | pass |
| `evidence_ref` points to tracked evidence (`tests/native/RESULTS.json#/abi_cases/<id>`) | `abi_cases` map in `tests/native/RESULTS.json` | pass |
| `suite_hash` is sha-256 over canonical JSON without `suite_hash` and recomputes | runner check `CMP-ABI-01 suite record (themis.abi_suite.v1)` | pass |

## Trap and corpus cases (C9a/C9d)

| Case | Requirement | Result |
|---|---|---|
| `overflow_add`, `overflow_mul`, `overflow_sub` | checked i64 add/mul/sub traps `VM-07` on native, reference and VM | pass (SIGTRAP -5, record `check_kind=overflow`, ref `trap:VM-07`, VM `VM-07`) |
| `call_depth_ok` | 250 nested frames return 42 on native, reference and VM | pass |
| `call_depth_exceed` | 300 nested frames trap `VM-08` on native, reference and VM | pass (SIGTRAP -5, record `check_kind=resource_quota`, ref `trap:VM-08`, VM `VM-08`) |
| `no_overflow_normal` | normal arithmetic still exits with the value low 8 bits | pass |

## Not covered

- Register-buffer capture by an assembly probe callee (the suite uses static
  listing assertions plus runtime exit values instead).
- DWARF record-type, variant-part and local-location DIEs (upstream records
  these as ABI section 9.3 limitation 4).
