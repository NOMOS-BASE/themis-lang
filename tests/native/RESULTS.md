# Native conformance suite results

## Recorded run

- Date: 2026-12-31 (Asia/Ho_Chi_Minh)
- Command: `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/native/run_native_suite.py --report tests/native/RESULTS.json`
- Host: macOS 27.3.1 (26C91), Apple Silicon arm64
- Toolchain pin verified: Apple clang 21.0.0 (clang-2100.5.3.3), target arm64-apple-macosx14.0.0
- Tools: `/usr/bin/file`, `/usr/bin/otool`, `/usr/bin/nm`, `/usr/bin/dwarfdump`
- Cases: 85 total, 78 passed, 7 failed
- Two consecutive runner invocations produced identical RESULTS.json bytes and identical summary counts.

## Group summary

| Group | Cases | Pass | Fail |
|---|---:|---:|---:|
| e2e | 15 | 15 | 0 |
| abi | 25 | 21 | 4 |
| debug | 10 | 7 | 3 |
| provenance | 3 | 3 | 0 |
| negative | 3 | 3 | 0 |
| wp12 | 29 | 29 | 0 |
| total | 85 | 78 | 7 |

## e2e group (native vs reference vs VM)

| Case | Native exit | Reference outcome | VM outcome | Status |
|---|---:|---|---|---|
| arith | 49 | value:i64:49 | value:i64:49 | pass |
| arith_negative_operand | 206 | value:i64:-50 | value:i64:-50 | pass |
| bool_eq_false | 1 | value:i64:1 | value:i64:1 | pass |
| bool_via_call | 55 | value:i64:55 | value:i64:55 | pass |
| call_chain3 | 13 | value:i64:13 | value:i64:13 | pass |
| call_helper | 14 | value:i64:14 | value:i64:14 | pass |
| cond_br | 11 | value:i64:11 | value:i64:11 | pass |
| const_ret | 42 | value:i64:42 | value:i64:42 | pass |
| exit_mask_300 | 44 | value:i64:300 | value:i64:300 | pass |
| exit_negative | 255 | value:i64:-1 | value:i64:-1 | pass |
| exit_zero | 0 | value:i64:0 | value:i64:0 | pass |
| export_ret | 42 | value:i64:42 | value:i64:42 | pass |
| let_alias | 20 | value:i64:20 | value:i64:20 | pass |
| recursive_factorial | 120 | value:i64:120 | value:i64:120 | pass |
| two_helpers | 18 | value:i64:18 | value:i64:18 | pass |

All 15 e2e cases agree three ways. Two builds per case produced byte-identical IR, span table, source map, provenance and object files; the linked executable hash differs between builds (Mach-O UUID), matching `reproducible_binary=false`.

## ABI suite table (CMP-ABI-01)

| Case | Status | Observed |
|---|---|---|
| ABI-01 8 integer-class arguments in registers | pass | runtime+static checks ok |
| ABI-02 9th integer-class argument on the stack | pass | runtime+static checks ok |
| ABI-03 8 f64 arguments in registers | pass | runtime+static checks ok |
| ABI-04 9th f64 argument on the stack | pass | runtime+static checks ok |
| ABI-05 independent integer and floating-point argument sequences | pass | runtime+static checks ok |
| ABI-06 small composite in x registers | pass | runtime+static checks ok |
| ABI-07 composite larger than 16 bytes passed by address | fail | probe.themis: asm missing /ldr\s+x\d+, \[x0\]/; asm missing /ldr\s+x\d+, \[x0, #8\]/ |
| ABI-08 HFA parameter in d registers | pass | runtime+static checks ok |
| ABI-09 non-HFA composite with mixed leaves in x registers | fail | probe.themis: asm missing /str\s+x1, \[sp, #8\]/; asm has forbidden /str\s+d0, \[sp, #8\]/ |
| ABI-10 scalar results in x0 and d0 | pass | runtime+static checks ok |
| ABI-11 composite results in x0/x1 and d0/d1 | pass | runtime+static checks ok |
| ABI-12 large composite result through x8 sret | fail | probe.themis: asm missing /\[x8\]/ |
| ABI-14 stack 16-byte alignment | pass | runtime+static checks ok; all 61 sp adjustments are 16-byte multiples |
| ABI-15 frame record x29 pair and incoming stack argument address | fail | probe.themis: asm missing /(add\s+x29, sp, #/mov\s+x29, sp)/; asm missing /ldr\s+x\d+, \[x29, #16\]/ |
| ABI-18 symbol naming and visibility | pass | runtime+static checks ok |
| ABI-19 no register/stack split of a composite argument | pass | runtime+static checks ok |
| ABI-20 sum type layout and tag values | pass | runtime+static checks ok |
| ABI-21 fat text value in two x registers | pass | runtime+static checks ok |
| ABI-22 atomic operations seq_cst and monotonic | pass | runtime+static checks ok |
| ABI-23 runtime-check and panic lowering | pass | abort+trap recorded |
| ABI-24 entry point, startup sequence and exit code | pass | runtime+static checks ok |
| ABI-25 varargs is outside the profile | pass | runtime+static checks ok |
| ABI-13 callee-saved registers | pass | 0 writes to x19-x28 across 23 assemblies (vacuous preservation); x29/x30 saved via stp/ldp pairs |
| ABI-16 x18 reserved | pass | no x18/w18 use across 23 assemblies |
| ABI-17 no red zone | pass | no access below sp across 23 assemblies |

## Debug / source map / DWARF table (CMP-MAP-01)

| Check | Status | Detail |
|---|---|---|
| CMP-MAP-01 source-map schema (single file) | pass | version=3 sources=[main.themis] mappings non-empty; byte/line/col coordinates match main.themis |
| CMP-MAP-01 source-map trace to span rows (single file) | pass | every segment resolves to the same span row (line/col/source) |
| DWARF5 compile unit metadata (app.o) | fail | DW_AT_comp_dir empty string not found |
| DWARF5 line rows equal non-generated span rows (app.o) | fail | min_inst_length 1 != 4; debug_line rows 1 != non-generated span rows 12; line row 0 (8,5) != span row ordinal 0 (2,20); line row 0 is_stmt True != False |
| CMP-MAP-01 multifile source-map schema | pass | sources=[a.themis, sub/b.themis] sorted; coordinates match both files |
| CMP-MAP-01 multifile trace (map and DWARF agree) | fail | min_inst_length 1 != 4; file_names ['a.themis'] != ['a.themis', 'sub/b.themis']; debug_line rows 1 != non-generated span rows 3; line row 0 (3,3) != span row ordinal 0 (1,1); line row 0 is_stmt True != False |
| CMP-MAP-01 negative mutated span row detected | pass | sha256(mutated span table) != provenance span_table_sha256 |
| CMP-MAP-01 negative corrupted source map detected | pass | segment 0 line 3 != 2 |
| CMP-MAP-01 negative dropped provenance hash detected | pass | span_table_sha256 binding mismatch detected |
| DWARF5 sections present in app.o (Apple ld strips exe DWARF) | pass | 8 __DWARF sections in app.o; exe has 0 (Apple ld strips DWARF) |

## Provenance table (CMP-PROV-01)

| Check | Status | Detail |
|---|---|---|
| CMP-PROV-01 pinned toolchain + digest record | pass | Apple clang 21.0.0 (clang-2100.5.3.3), rustc seed, tir_hash, span_table/source_map/output digests all bind |
| CMP-PROV-01 negative floating/minor/missing pin rejected | pass | latest, minor-only 21.0 and missing version all rejected |
| two builds: IR/provenance/object identical, exe reproducible flag | pass | IR/provenance/object byte-identical; exe bytes equal=False (Mach-O UUID differs; reproducible_binary=false) |

## Negative unsupported / panic

| Case | Status | Detail |
|---|---|---|
| panic_abort | pass | signal=-6 record ok |
| panic_trap | pass | signal=-5 record ok |
| unsupported_termination_unwind | pass | rejected rc=1 |

## WP-12 differential and bytecode rejection

Cases: 29, pass: 29, fail: 0. Reference-vs-VM corpus: 15/15 equal. Malformed decode cases: 4/4 rejected with the expected `BC-*` code. Unvalidated payload cases: 7/7 rejected with the expected `BV-*` code before execution. Unsupported instruction (`div`) reported as `BV-PAYLOAD-FORM`; unsupported TIR (`8 div 2`) reported as `unsupported` by the reference evaluator and `UnsupportedProjection` by the bytecode projection.


## Stable hashes

Full arith artifact tuple (stable across runs):

- `e2e/arith/ir_sha256`: `70c5c73bd4c02dc7734e6718898115c6df4214e34de1b0a567f9cc10e3d7d9b3`
- `e2e/arith/provenance_sha256`: `893c2b1942ef9a0bc7348434a48f5cb749a6d845d1935d16b43ea4f94a86ede6`
- `e2e/arith/source_map_sha256`: `ee879ecd9f9fa64ed2d5427166d05f16c189de28a9b60476b71839ed2cc8e131`
- `e2e/arith/span_table_sha256`: `401fd2fc85408fdc290acb2738008a35829986fec077293acc95ea0523fea199`

Span table SHA-256 for every e2e case:

| Case | span_table_sha256 |
|---|---|
| arith | `401fd2fc85408fdc290acb2738008a35829986fec077293acc95ea0523fea199` |
| arith_negative_operand | `cd1fd853fc412ead502e534c6872fe5043a3c777843be8a00f46b06f9bba9b9c` |
| bool_eq_false | `9ec6da69ec99e040d087b012dbd3f7f19f2b2987dc5bc210bc35b11fc64723ba` |
| bool_via_call | `3f0840aae0411e935b7d16645d0022f889cfc63cc20f7f17d8f8c92e1773de73` |
| call_chain3 | `abcbd5dfb5cfbd4508072af73f73ddef11cc41cc50113676b85cc4362bd3f060` |
| call_helper | `98c1bd4000c3580a584281933f61672a3ab8e7a853a4c19f1eb67f731d901009` |
| cond_br | `3c25d5ed4cd91547743d725f522c83fd20a34b738762e5074986a9fcb300b9dd` |
| const_ret | `f443fd101264f7c1f42bb0f9852656a73bed4eb207862750bee59a15bcb157da` |
| exit_mask_300 | `ce1718aa9f2cd42ce7f160ff125d9c3668998e45b7e985761289697fb9e0dc00` |
| exit_negative | `2950bbede84a562c7b82f15f58f8ca7bc2bc64da6778bb18640056078e2813fd` |
| exit_zero | `1bb5670f832e0903512d053da5c197defad3d4c835ceb837b379f74eb2e1e762` |
| export_ret | `8c04e554326dff27ad56201a58c9b4c75bc95b0dcad2992828b846a7cedd050e` |
| let_alias | `517513a27d57cc9bf9a64d24086bc5e579d4d68d8c6ca85559a26537d5d26b09` |
| recursive_factorial | `49041f1120f4a76602e6419b27b9f51c4c3ca79e792f2170691d7c011fe90474` |
| two_helpers | `e0f7c826a76ed0aafb8d0b3f02e9ef1455d137960d1d6868ac8b3eaa6b2dc56e` |

## Findings (runner exits non-zero until fixed)

1. ABI-07, ABI-09, ABI-12: aggregate ABI coercion is missing in the LLVM IR emitter. Function parameters, call arguments and returns pass raw aggregate LLVM types instead of the Apple ARM64 profile coercions (by-address pointer for composites > 16 bytes, integer-register coercion for non-HFA <= 16 bytes, `x8` sret for results > 16 bytes).
   - Source: `compiler/crates/llvm/src/emit.rs:521-533` (parameter list), `compiler/crates/llvm/src/emit.rs:1745-1760` (call arguments), `compiler/crates/llvm/src/emit.rs:2199-2209` (return terminator).
   - Reference: pinned clang 21.0.0 C equivalents pass 24-byte structs by pointer in `x0`, `{i64, f64}` in `x0`/`x1`, and return 24-byte structs through `x8`.
   - Spec: `spec/abi/themis-abi-arm64.md` sections 1.3 rule 5, 1.4, 8.2 ABI-07/ABI-09/ABI-12.
2. ABI-15: no frame record is established (`x29` is never set to the saved x29/x30 pair, incoming stack arguments are read from `[sp, #16]` instead of `[x29, #16]`).
   - Source: `compiler/crates/llvm/src/build.rs:40-47` (`IR_COMPILE_FLAGS` has no frame-pointer option) and the emitted prologue in `compiler/crates/llvm/src/emit.rs:686-700` (no frame-pointer attribute).
   - Spec: `spec/abi/themis-arm64.md` sections 1.6, 8.2 ABI-15.
3. DWARF 5 line table projection: `min_inst_length` is 1 (spec requires 4), only one line row is emitted for 12 non-generated span rows, the function row is missing, `is_stmt` is wrong for the first row, and in the two-file fixture the line table carries only the primary file while locations all report the primary file.
   - Source: `compiler/crates/llvm/src/debug.rs:254-275` skips function rows and emits `DILocation` without a per-row file; `compiler/crates/llvm/src/debug.rs:157-161` gives every file entry directory index 0.
   - Spec: `spec/abi/themis-arm64.md` sections 5.2, 5.4.
4. DWARF compile unit metadata: `DW_AT_comp_dir` empty string is absent (spec requires `DW_AT_comp_dir ("")`).
   - Source: `compiler/crates/llvm/src/debug.rs:157-161` and `compiler/crates/llvm/src/debug.rs:198-206` (`DIFile` directory empty, compile unit has no explicit `comp_dir`).
   - Spec: `spec/abi/themis-arm64.md` section 5.2.

