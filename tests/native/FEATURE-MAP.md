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
| Two builds from identical inputs produce equal content hashes | `e2e`, `opt` and `provenance` groups: IR, span table, source map, provenance, object and the linked executable are byte-identical across two builds under different output names (`app`, `app2`) at `-O0`, `-O1` and `-O2`; `reproducible_binary=true`; two runner invocations write identical `RESULTS.json` | pass: every artifact incl. the linked executable is byte-identical and runs |

## WP-31 exit criteria (native execution closure)

| Exit criterion | Suite evidence | Status |
|---|---|---|
| `-O0` (default), `-O1`, `-O2` supported; other levels rejected | `opt` group: 42 case-level `-O1`/`-O2` builds (21 cases x 2 levels), each built twice (84 builds total; `app` and `app2`) + negative `--opt O3` -> `BUILD-E-UNSUPPORTED-OPT`, no artifacts; `build_tests.rs` unit tests | pass |
| Optimisation level recorded in the build record and bound in provenance | `opt` and `provenance` groups: `build.json.opt_level`, `llvm_pass_flags` (`[]`, `['-O1']`, `['-O2']`), `llvm_passes` (declared pinned clang pipeline), `ir_compile_flags`; `provenance.recipe_version` = `themis.native_build.v1` (`-O0`) / `+O1` / `+O2`; `reproducible=true` | pass |
| Optimisation passes declared in the TCB | `build.rs` `LLVM_PASSES_O0/O1/O2` (deduplicated `-print-pipeline-passes` names for the pinned clang 21.0.0); `docs/design/tcb-manifest.*.json` `TCB-LLVM-PASSES` justification; `spec/preservation/themis-preservation-and-tcb.md` section 3.8 | pass |
| Differential results still agree at `-O1`/`-O2` | `opt` group: native exit/trap equals reference and VM outcome on the same TIR for all 21 cases at each level; the pinned clang optimisation pipeline changes the executable for 21/21 cases per level | pass |
| TIR fixtures accepted by the independent verifier (TIR-18 canonical bytes) | `e2e` row: 12 `tir.json` fixtures are byte-equal to their canonical JCS projection (compact, sorted keys, no trailing newline); the two `wp27` fixtures pass `tir-verify --json` with verdict `pass` (ruleset `themis-verify.obligations.v3` 0.2.0) | pass |
| Linked executable byte-reproducible and executable | `e2e`/`opt`/`provenance` groups: two builds byte-compare equal and both run; `LC_UUID` present (content-derived), ad-hoc `LC_CODE_SIGNATURE` present, `Identifier=themis_out`, no `N_OSO` debug-map entries, no temp build path in the image; `link_flags` records `-Wl,-S`, `-Wl,-reproducible`, `-framework Security`, `-framework CoreFoundation` | pass |
| DB-1.0: reference, VM and native agree on the expanded TIR 0.0.9 subset | `wp27` group: `bytes_from_text`/`text_from_bytes`/`bytes_eq` (exit 16) and `fn_ref`/`call_indirect` (exit 42) agree on three paths — native at `-O0` (two builds byte-identical)/`-O1`/`-O2`, the reference evaluator (`value:i64:16`/`value:i64:42`) and the validated bytecode 0.0.2 VM (`value:i64:16`/`value:i64:42`); the `wp27` TIR documents are canonical JCS bytes and pass `tir-verify`. TIR 0.0.9 `requires` argument metadata is accepted by the validator/lowerer (no runtime value). | **pass**: DB-1.0 reached; `byte_text` and the other 0.0.8 text/bytes primitives stay outside DB-1.0 (declared boundary) |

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
| ABI-14 | 16-byte stack alignment | `abi/abi14_stack_alignment` plus aggregate sp adjustment scan (80 adjustments) | pass |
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
| CMP-PROV-01 | Two builds under different output names are byte-identical incl. the linked executable | `e2e`/`opt`/`provenance` two-build checks | pass |
| CMP-PROV-01 | Linked image runs with `LC_UUID` + ad-hoc signature, no debug map / temp path | `provenance` linked-exe check | pass |
| WP-31 opt levels | `-O1`/`-O2` build record, provenance recipe binding, pass declaration, three-path agreement | `opt` group (45 cases) | pass |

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
- DB-1.0 beyond the WP-27 constructs: `byte_text` and the other 0.0.8
  text/bytes primitives, `option`/`result` aggregates and region/allocator
  runtime semantics remain outside DB-1.0 (`UnsupportedProjection` /
  `unsupported`, never approximated); the `wp27` group records the promoted
  five constructs and `const` text/bytes.
