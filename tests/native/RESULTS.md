# Native conformance suite results

## Recorded run

- Date: 2027-01-01 (Asia/Ho_Chi_Minh)
- Command: `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/native/run_native_suite.py --report tests/native/RESULTS.json`
- Host: macOS 27.3.1 (26C91), Apple Silicon arm64
- Toolchain pin verified: Apple clang 21.0.0 (clang-2100.5.3.3), target arm64-apple-macosx14.0.0
- Tools: `/usr/bin/file`, `/usr/bin/otool`, `/usr/bin/nm`, `/usr/bin/dwarfdump`, `/usr/bin/codesign`
- Cases: 147 total, 147 passed, 0 failed
- TIR tuple: every `tests/native/cases/*/tir.json`, `tests/native/negative/*/tir.json` and `tests/native/wp27/*/tir.json` fixture is on TIR schema 0.0.9 (`tir_schema_version`, `canonical_form_version`, `module.export_table.schema_version`) and its raw bytes equal the canonical JCS projection (compact, sorted keys, no trailing newline; 12 fixtures); `tests/native/debug/multifile/span_table.json` is on TIR schema 0.0.9; the DWARF producer expectation in `run_native_suite.py` is `Themis TIR 0.0.9`; the `themis-llvm` crate pins `TIR_SCHEMA_VERSION = "0.0.9"` (`compiler/crates/llvm/src/lib.rs`). The `wp27` fixtures pass `tir-verify --json` (verdict pass, ruleset `themis-verify.obligations.v3` 0.2.0).
- New in WP-31: `--opt O0|O1|O2` (`-O0` default); the build record records `opt_level`, `llvm_pass_flags` and the declared `llvm_passes`; the linked executable is byte-reproducible (`-Wl,-S` debug-map strip, `-Wl,-reproducible`, fixed-basename `<tmp>/themis_out` link intermediate, `-framework Security -framework CoreFoundation` for the host-runtime TLS provider); `provenance.reproducible` and `build.json.reproducible_binary` are `true`; new `opt` group (45 cases).
- DB-1.0 three-path slice: the `wp27` group (2 cases) builds hand-authored TIR 0.0.9 documents for `bytes_from_text`/`text_from_bytes`/`bytes_eq` (exit 16) and `fn_ref`/`call_indirect` (exit 42) and runs them natively at `-O0`, `-O1` and `-O2`; the reference evaluator (`themis-tir-opt.eval` over `themis-vm`) and the projected bytecode 0.0.2 container executed by the validated VM return the same outcomes (`value:i64:16` and `value:i64:42`). The e2e group also checks that every `tir.json` fixture is canonical JCS bytes with no trailing newline, so the independent verifier's TIR-18 check passes on the tracked fixtures.
- Two consecutive runner invocations produced identical RESULTS.json bytes and identical summary counts (`147 / 147 passed / 0 failed`).

## Group summary

| Group | Cases | Pass | Fail |
|---|---|---|---|
| e2e | 22 | 22 | 0 |
| opt | 45 | 45 | 0 |
| abi | 26 | 26 | 0 |
| debug | 10 | 10 | 0 |
| provenance | 4 | 4 | 0 |
| negative | 3 | 3 | 0 |
| wp12 | 35 | 35 | 0 |
| wp27 | 2 | 2 | 0 |

| total | 147 | 147 | 0 |

## e2e group (native vs reference vs VM)

| Case | Native result | Reference outcome | VM outcome | Two builds byte-identical | Status |
|---|---|---|---|---|---|
| TIR fixtures are canonical JCS bytes (no trailing newline) | 12 tir.json fixtures byte-equal their canonical projection | — | — | — | pass |
| arith | exit 49 | value:i64:49 | value:i64:49 | True | pass |
| arith_negative_operand | exit 206 | value:i64:-50 | value:i64:-50 | True | pass |
| bool_eq_false | exit 1 | value:i64:1 | value:i64:1 | True | pass |
| bool_via_call | exit 55 | value:i64:55 | value:i64:55 | True | pass |
| call_chain3 | exit 13 | value:i64:13 | value:i64:13 | True | pass |
| call_depth_exceed | signal -5 (trap:VM-08) | trap:VM-08 | trap:VM-08 | True | pass |
| call_depth_ok | exit 42 | value:i64:42 | value:i64:42 | True | pass |
| call_helper | exit 14 | value:i64:14 | value:i64:14 | True | pass |
| cond_br | exit 11 | value:i64:11 | value:i64:11 | True | pass |
| const_ret | exit 42 | value:i64:42 | value:i64:42 | True | pass |
| exit_mask_300 | exit 44 | value:i64:300 | value:i64:300 | True | pass |
| exit_negative | exit 255 | value:i64:-1 | value:i64:-1 | True | pass |
| exit_zero | exit 0 | value:i64:0 | value:i64:0 | True | pass |
| export_ret | exit 42 | value:i64:42 | value:i64:42 | True | pass |
| let_alias | exit 20 | value:i64:20 | value:i64:20 | True | pass |
| no_overflow_normal | exit 37 | value:i64:37 | value:i64:37 | True | pass |
| overflow_add | signal -5 (trap:VM-07) | trap:VM-07 | trap:VM-07 | True | pass |
| overflow_mul | signal -5 (trap:VM-07) | trap:VM-07 | trap:VM-07 | True | pass |
| overflow_sub | signal -5 (trap:VM-07) | trap:VM-07 | trap:VM-07 | True | pass |
| recursive_factorial | exit 120 | value:i64:120 | value:i64:120 | True | pass |
| two_helpers | exit 18 | value:i64:18 | value:i64:18 | True | pass |

All 21 e2e cases agree three ways. Trap cases assert native SIGTRAP (-5) with a `themis.runtime_check.v1` record mapping to the VM code (`overflow` -> VM-07, `resource_quota` -> VM-08), reference outcome `trap:VM-0N` and VM error code `VM-0N`. Two builds per case (`app`, `app2`) produced byte-identical IR, span table, source map, provenance, object and linked executable; the executable runs and returns the expected exit/trap. The 12 tracked `tir.json` fixtures are byte-equal to their canonical JCS projection (no trailing newline), so the independent verifier's canonical-byte check (TIR-18) accepts them: `tir-verify --json tests/native/wp27/{bytes_conversion,call_indirect}/tir.json` returns verdict `pass` (ruleset `themis-verify.obligations.v3` 0.2.0).

## Optimisation levels `-O1` / `-O2` (WP-31)

| Case | O1 native | O2 native | Reference | VM | Two builds byte-identical (O1/O2) | Status |
|---|---|---|---|---|---|---|
| arith | exit:49 | exit:49 | value:i64:49 | value:i64:49 | True | pass |
| arith_negative_operand | exit:206 | exit:206 | value:i64:-50 | value:i64:-50 | True | pass |
| bool_eq_false | exit:1 | exit:1 | value:i64:1 | value:i64:1 | True | pass |
| bool_via_call | exit:55 | exit:55 | value:i64:55 | value:i64:55 | True | pass |
| call_chain3 | exit:13 | exit:13 | value:i64:13 | value:i64:13 | True | pass |
| call_depth_exceed | trap:VM-08 | trap:VM-08 | trap:VM-08 | trap:VM-08 | True | pass |
| call_depth_ok | exit:42 | exit:42 | value:i64:42 | value:i64:42 | True | pass |
| call_helper | exit:14 | exit:14 | value:i64:14 | value:i64:14 | True | pass |
| cond_br | exit:11 | exit:11 | value:i64:11 | value:i64:11 | True | pass |
| const_ret | exit:42 | exit:42 | value:i64:42 | value:i64:42 | True | pass |
| exit_mask_300 | exit:44 | exit:44 | value:i64:300 | value:i64:300 | True | pass |
| exit_negative | exit:255 | exit:255 | value:i64:-1 | value:i64:-1 | True | pass |
| exit_zero | exit:0 | exit:0 | value:i64:0 | value:i64:0 | True | pass |
| export_ret | exit:42 | exit:42 | value:i64:42 | value:i64:42 | True | pass |
| let_alias | exit:20 | exit:20 | value:i64:20 | value:i64:20 | True | pass |
| no_overflow_normal | exit:37 | exit:37 | value:i64:37 | value:i64:37 | True | pass |
| overflow_add | trap:VM-07 | trap:VM-07 | trap:VM-07 | trap:VM-07 | True | pass |
| overflow_mul | trap:VM-07 | trap:VM-07 | trap:VM-07 | trap:VM-07 | True | pass |
| overflow_sub | trap:VM-07 | trap:VM-07 | trap:VM-07 | trap:VM-07 | True | pass |
| recursive_factorial | exit:120 | exit:120 | value:i64:120 | value:i64:120 | True | pass |
| two_helpers | exit:18 | exit:18 | value:i64:18 | value:i64:18 | True | pass |

Every `-O1` and `-O2` case-level build (21 cases x 2 levels; each built twice under `app` and `app2`, 84 builds total) records `opt_level`, `llvm_pass_flags` (`['-O1']`/`['-O2']`) and the declared `llvm_passes`, binds the level in `provenance.recipe_version` (`themis.native_build.v1+O1`/`+O2`) with `reproducible=true`, and produces byte-identical IR, span table, source map, provenance, object and linked executable across the two builds. Native exit/trap equals the reference evaluator and the VM on the same TIR.

| Opt-level aggregate check | Status | Detail |
|---|---|---|
| pinned clang optimisation pipeline changes code (O1) | pass | 21/21 e2e executables differ from the -O0 build |
| pinned clang optimisation pipeline changes code (O2) | pass | 21/21 e2e executables differ from the -O0 build |
| themis-build --opt O3 rejected (BUILD-E-UNSUPPORTED-OPT) | pass | rc=1 stderr='themis-build: BUILD-E-UNSUPPORTED-OPT: optimisation level O3 is not supported by themis-build (supported: -O0 (default),'; no artifacts written=True |

## WP-27 TIR 0.0.9 constructs under DB-1.0 (three-path differential)

| Case | Status | Detail |
|---|---|---|
| bytes_conversion [3-path DB-1.0: native O0/O1/O2 = reference = VM] | pass | native exit=16 at O0/O1/O2; two -O0 builds byte-identical=True; ref=value:i64:16; vm=value:i64:16; bytecode 0.0.2 container validated (sha256=be76c494d777) |
| call_indirect [3-path DB-1.0: native O0/O1/O2 = reference = VM] | pass | native exit=42 at O0/O1/O2; two -O0 builds byte-identical=True; ref=value:i64:42; vm=value:i64:42; bytecode 0.0.2 container validated (sha256=626d9e612146) |

The native path lowers and executes the TIR 0.0.9 bytes conversion/equality instructions and `fn_ref`/`call_indirect` at `-O0`, `-O1` and `-O2`, and two `-O0` builds are byte-identical. The reference evaluator (`themis-tir-opt.eval` over `themis-vm`) and the projected THEMIS-BYTECODE-001 0.0.2 container executed by `themis-vm` both return the same outcome (`value:i64:16` and `value:i64:42`), so all three paths agree on the DB-1.0 WP-27 constructs (`bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect`). DB-1.0 is reached; `byte_text` and the other 0.0.8 text/bytes primitives remain outside DB-1.0 (see `spec/preservation/themis-preservation-and-tcb.md` section 5.1 and 5.3). Both TIR documents are canonical JCS bytes and pass `tir-verify --json` with verdict `pass`.

## ABI suite table (CMP-ABI-01)

| Case | Status | Observed |
|---|---|---|
| ABI-01 8 integer-class arguments in registers | pass | runtime+static checks ok |
| ABI-02 9th integer-class argument on the stack | pass | runtime+static checks ok |
| ABI-03 8 f64 arguments in registers | pass | runtime+static checks ok |
| ABI-04 9th f64 argument on the stack | pass | runtime+static checks ok |
| ABI-05 independent integer and floating-point argument sequences | pass | runtime+static checks ok |
| ABI-06 small composite in x registers | pass | runtime+static checks ok |
| ABI-07 composite larger than 16 bytes passed by address | pass | runtime+static checks ok |
| ABI-08 HFA parameter in d registers | pass | runtime+static checks ok |
| ABI-09 non-HFA composite with mixed leaves in x registers | pass | runtime+static checks ok |
| ABI-10 scalar results in x0 and d0 | pass | runtime+static checks ok |
| ABI-11 composite results in x0/x1 and d0/d1 | pass | runtime+static checks ok |
| ABI-12 large composite result through x8 sret | pass | runtime+static checks ok |
| ABI-13 callee-saved registers | pass | 0 uses of x19-x28 outside save/restore, all covered by 2 stp/str save pairs across 23 assemblies; x29/x30 saved via stp/ldp pairs |
| ABI-14 stack 16-byte alignment | pass | runtime+static checks ok; all 80 sp adjustments are 16-byte multiples |
| ABI-15 frame record x29 pair and incoming stack argument address | pass | runtime+static checks ok |
| ABI-16 x18 reserved | pass | no x18/w18 use across 23 assemblies |
| ABI-17 no red zone | pass | no access below sp across 23 assemblies |
| ABI-18 symbol naming and visibility | pass | runtime+static checks ok |
| ABI-19 no register/stack split of a composite argument | pass | runtime+static checks ok |
| ABI-20 sum type layout and tag values | pass | runtime+static checks ok |
| ABI-21 fat text value in two x registers | pass | runtime+static checks ok |
| ABI-22 atomic operations seq_cst and monotonic | pass | runtime+static checks ok |
| ABI-23 runtime-check and panic lowering | pass | abort+trap recorded |
| ABI-24 entry point, startup sequence and exit code | pass | runtime+static checks ok |
| ABI-25 varargs is outside the profile | pass | runtime+static checks ok |

ABI-13, ABI-16 and ABI-17 are aggregate checks computed across every probe assembly and recorded in ascending ABI id order. ABI-13 ignores save (`stp`/`str`), restore (`ldp`/`ldr`) and DWARF `.cfi` lines, and requires a matching save pair for any other use of x19-x28 in the same assembly. The ABI suite runs on the default `-O0` build.

### `themis.abi_suite.v1` record

- File: `tests/native/ABI_SUITE.json` (canonical JSON; written by the runner and tracked).
- `record_kind`: `abi_suite`; `suite_id`: `CMP-ABI-01`; `abi_profile_version`: `0.0.1`; `target_triple`: `arm64-apple-macosx14.0.0`.
- `cases`: 25 (ABI-01..ABI-25 ascending), each with `id`, `title`, `status`, `expected`, `observed`, `evidence_ref`.
- `evidence_ref`: `tests/native/RESULTS.json#/abi_cases/<id>`; each locator resolves to the recorded case object in `tests/native/RESULTS.json` (`abi_cases` map).
- `summary`: total 25, passed 25, failed 0.
- `suite_hash`: `ebc6939a3b0beb16f52dc8795b47497537aff63f34bba296c8749de68aad2fb6` (sha-256 over the canonical JSON of the record without `suite_hash`; the runner recomputes and verifies it; unchanged from the previous record).
- For the whole-name check in ABI-18, the expected `nm -m` lines are exact symbol lines ending at the symbol name, using the C9c escaping rule (`qa_abi_names` -> `qa_x5fabi_x5fnames`).

## Debug / source map / DWARF table (CMP-MAP-01)

| Check | Status | Detail |
|---|---|---|
| CMP-MAP-01 source-map schema (single file) | pass | version=3 sources=[main.themis] mappings non-empty; byte/line/col coordinates match main.themis |
| CMP-MAP-01 source-map trace to span rows (single file) | pass | every segment resolves to the same span row (line/col/source) |
| DWARF5 compile unit metadata (app.o) | pass | version 0x0005, language 0x8000, pinned producer, span_table_sha256 match |
| DWARF5 line rows equal non-generated span rows (app.o) | pass |  |
| CMP-MAP-01 multifile source-map schema | pass | sources=[a.themis, sub/b.themis] sorted; coordinates match both files |
| CMP-MAP-01 multifile trace (map and DWARF agree) | pass | both projections resolve to the same span rows across two files |
| CMP-MAP-01 negative mutated span row detected | pass | sha256(mutated span table) != provenance span_table_sha256 |
| CMP-MAP-01 negative corrupted source map detected | pass | segment 0 line 3 != 2 |
| CMP-MAP-01 negative dropped provenance hash detected | pass | span_table_sha256 binding mismatch detected |
| DWARF5 sections present in app.o (Apple ld strips exe DWARF) | pass | 7 __DWARF sections in app.o; exe has 0 (Apple ld strips DWARF) |

## Provenance table (CMP-PROV-01)

| Check | Status | Detail |
|---|---|---|
| CMP-PROV-01 pinned toolchain + digest record | pass | Apple clang 21.0.0 (clang-2100.5.3.3), rustc seed, tir_hash, span_table/source_map/output digests all bind |
| CMP-PROV-01 negative floating/minor/missing pin rejected | pass | latest, minor-only 21.0 and missing version all rejected |
| two builds (app, app2): every artifact incl. linked exe byte-identical | pass | IR/span_table/sourcemap/provenance/object/exe byte-identical=True; build record output digests equal and hash exe=True; reproducible_binary=true |
| linked exe: runs, LC_UUID + ad-hoc signature, no debug map/temp path | pass | runs rc=49; LC_UUID=True; LC_CODE_SIGNATURE=True; adhoc=True; Identifier=themis_out; N_OSO entries=0; temp path absent=True |

## Negative unsupported / panic

| Case | Status | Detail |
|---|---|---|
| panic_abort | pass | signal=-6 record ok |
| panic_trap | pass | signal=-5 record ok |
| unsupported_termination_unwind | pass | rejected rc=1 |

## WP-12 differential and bytecode rejection

Cases: 35, pass: 35, fail: 0. Reference-vs-VM corpus: 21/21 equal (includes overflow and call-depth traps). Malformed decode cases: 4/4 rejected with the expected `BC-*` code. Unvalidated payload cases: 7/7 rejected with the expected `BV-*` code before execution. Unsupported instruction (`div`) reported as `BV-PAYLOAD-FORM`; unsupported TIR (`8 div 2`) reported as `unsupported` by the reference evaluator and `UnsupportedProjection` by the bytecode projection.

## Stable hashes

Full arith artifact tuple (stable across runs, including the linked executable):

- `e2e/arith/exe_sha256`: `06b8ceb5c7f4a53af05d833d2cb8a08bd9864ad149f8109e4f0a8c73a54a7590`
- `e2e/arith/ir_sha256`: `2bb84245cb8c64d3857bdf23fe8f53a89704aa351048c8fc94186e714be47661`
- `e2e/arith/provenance_sha256`: `3aa378863ad36d1df5aa171b2fbd8efd3dc674fa7b29abdad1d41644f707ab44`
- `e2e/arith/source_map_sha256`: `b379449716f63ff58034e79b948365d8722b6a99a1f1243a47565b87f449feed`
- `e2e/arith/span_table_sha256`: `64f99a0ed7e37a8d0b0b6e56ac3e9728cfd614442f16c7748e1238a1b1529adb`
- `abi_suite/sha256`: `ebc6939a3b0beb16f52dc8795b47497537aff63f34bba296c8749de68aad2fb6`

Span table SHA-256 for every e2e case:

| Case | span_table_sha256 |
|---|---|
| arith | `64f99a0ed7e37a8d0b0b6e56ac3e9728cfd614442f16c7748e1238a1b1529adb` |
| arith_negative_operand | `80ed894c6ccfaa9d9add74fde497f1cc2160b7dafb167b51d314b2c033d337c5` |
| bool_eq_false | `6ab3a800b8c2b352da26b6c9e5a48e0edb71dd056d62cbacf2b72c5a54f075f6` |
| bool_via_call | `b2ff0d94ad3ef894a77539bce3928f7c989a607645927180d415ba5a192938ee` |
| call_chain3 | `0e483731183d4e17a04df65fdd47fdfa194b1b90bb5b66673e7ec087a1f0428c` |
| call_depth_exceed | `f83ebd7e89c62190ddf6b6ea577227e094e02ab9f0b3278783270ddaebf45b48` |
| call_depth_ok | `d3baff0da83a920e0fc512057611dd6106204f551d0247e80f2db480856984fe` |
| call_helper | `798d1b98562adfb356fd354eae9233f6bfdcb35d4bbf7354fa4d9c8fd54474c7` |
| cond_br | `46c47af704bbb2b240d4472caef5b48534cba5746fc4a3f5bd0fc4e0a6f7a456` |
| const_ret | `c5cd647a0bcb6cdcb9636557aae238c063a6d57da3160add513b457086550d9a` |
| exit_mask_300 | `ca4eb61b0236b2cf0ab6ba585e9309a9362ce5be306bdcf28fe92da5b13a9418` |
| exit_negative | `f14d5e339ed6503e13ddccfa978043aea092da34d375ec733e961cdd30aebad5` |
| exit_zero | `a11b59d07b629d045263e57414ff30c0d9e0a0d1f93bf8433fe6138f5a020f73` |
| export_ret | `48d7567ec660c198bad47fbf6d121818aebbde2fb1198a6caf36341077f14b87` |
| let_alias | `f5ef0b98a28675c3d2ea5ed16bbce20a42770e723336e641cd279b2f20a75a34` |
| no_overflow_normal | `4dcab182f0c77587c3a20bf4742161ae21fff29f405238f477456dc7b93c810c` |
| overflow_add | `d9abf741536ab9657c1a97677cbd6432bd897a4c42884e015147cbcedc36c2be` |
| overflow_mul | `9aae115a28b0ec62ab6613a2cf8cff404a078bd0a667b9d3bd270c2109d52f45` |
| overflow_sub | `aa524920fa91633edee505fe83e807c0060af0ef7b41bfbda4c65d9d43bc2f12` |
| recursive_factorial | `456e510f4e2ec36513ba317eb2869954d9e2b05ab49fbad9528edec5c88f17bd` |
| two_helpers | `24ba1e43b6a477b35190cc81b5cee62022ec38a85d9a98d3c8f1aec7585eaef4` |

Linked executable SHA-256 by optimisation level (each hash is reproduced by the second build of the same input; the two builds byte-compare equal):

| Case | -O0 exe_sha256 | -O1 exe_sha256 | -O2 exe_sha256 |
|---|---|---|---|
| arith | `06b8ceb5c7f4a53af05d833d2cb8a08bd9864ad149f8109e4f0a8c73a54a7590` | `6490b832cc6e8465d40eaf7003391cdb332764108af44dff8fe72752dbc05ef4` | `6490b832cc6e8465d40eaf7003391cdb332764108af44dff8fe72752dbc05ef4` |
| arith_negative_operand | `6e84607db50f5aa8eb7b19aa0638b57536093b6c8e0d1fba00ad099aa585a407` | `3bb6401fd89b28b05800d8ba9c9c710dff21d0f2964f98fcb0816e2ecdb87034` | `3bb6401fd89b28b05800d8ba9c9c710dff21d0f2964f98fcb0816e2ecdb87034` |
| bool_eq_false | `7ad41ebe734cd170fb342260e000c390cc57bfd53fcfffb73f4d37a7440e07a9` | `0629e80141bd7319f6f313f32d1be366764bd93abd8c38845d6cf306bc40fe6a` | `0629e80141bd7319f6f313f32d1be366764bd93abd8c38845d6cf306bc40fe6a` |
| bool_via_call | `f87e5674b9a449509e05bea902d5c0cc507c15a28eee6f0de6f7e436563ecc23` | `867cd58b0240128846b680fb3f8b0d5a7120f071fd682465c3defa2a040555bc` | `867cd58b0240128846b680fb3f8b0d5a7120f071fd682465c3defa2a040555bc` |
| call_chain3 | `a78d21a1f15c11bcf3def68ef1bcf2aa349ffc9fd96466246804a00753a104cb` | `1c7cb301920d3cbac4c912e767ba9edf85298fdcde89c7cafcfe5bb5307d63cc` | `1c7cb301920d3cbac4c912e767ba9edf85298fdcde89c7cafcfe5bb5307d63cc` |
| call_depth_exceed | `ab3fc7ef6e07f4f53c04e3e1520cb5802de2a6256caa2dcd2826b72148e80b04` | `3bb812a4ccd3015e5759c06ae0a9daa46d7e37669565ce17970f3924f0b05398` | `3bb812a4ccd3015e5759c06ae0a9daa46d7e37669565ce17970f3924f0b05398` |
| call_depth_ok | `f5a55707450ff69000e1a2c46ac2516fc780390f689b92ab8ca35fe1a4db65db` | `f6127ebfb0f5c3f120337204c34700be22cd747dbbb327f64b15de60ba75d07d` | `f6127ebfb0f5c3f120337204c34700be22cd747dbbb327f64b15de60ba75d07d` |
| call_helper | `9169f7d4c9cdd05b5af340519f79542c9e17be537173e490703e1f10a8dc196a` | `f3d62d02225e7910d9ee5348f519e57186c01dcb8bf1fc19580768c303c2061e` | `f3d62d02225e7910d9ee5348f519e57186c01dcb8bf1fc19580768c303c2061e` |
| cond_br | `6fe8b646fbfd89d3e38b4ecbc074a8edf9ea0e34214fa3f87050337c010acc05` | `33d6e987fced6c640243af4383269086acbce90d5d1fdcf83f6a1f33fcebc00f` | `33d6e987fced6c640243af4383269086acbce90d5d1fdcf83f6a1f33fcebc00f` |
| const_ret | `a86a5be2feeba132fed6c656c2be15af254b4bca7ad60b45dd67c3e304b8dd17` | `2f23961086f208ac935abf0f89566787f0c127a9b219dcc2d2b27e0939acd835` | `2f23961086f208ac935abf0f89566787f0c127a9b219dcc2d2b27e0939acd835` |
| exit_mask_300 | `acfcdd183a71ef6f37e1088fe4f5d25677dc1c47de0c145c3823b11a6c5446e5` | `9f7ee90bc91118b08e9dacd77bb409de664f19adb5d8431d07fb485ac5b0d929` | `9f7ee90bc91118b08e9dacd77bb409de664f19adb5d8431d07fb485ac5b0d929` |
| exit_negative | `1b043af3f9b0ab7029112e904b4f9428b4ef13d04cb6ad994f8a60d7d1271db4` | `77adac512b666d62466a89079cb1985ebbc9ad46d40d4e175b04eeeafb7d871a` | `77adac512b666d62466a89079cb1985ebbc9ad46d40d4e175b04eeeafb7d871a` |
| exit_zero | `7e5a093e15698825a527fc9622f6e036597958704f8a91a2070e13fb92684d5c` | `81e1e7d27ef82dc0722f302c8ab423aa35e06ae3d66a3fb8d77151044088d3ca` | `81e1e7d27ef82dc0722f302c8ab423aa35e06ae3d66a3fb8d77151044088d3ca` |
| export_ret | `a89dce456a0378cf4ba483591d769bc39223a1b066b9471e53d3b7e7e72b3ce0` | `6798f6308923d8d38e90e467fc4301716058b7049da5d9cb24e4447b0010823f` | `6798f6308923d8d38e90e467fc4301716058b7049da5d9cb24e4447b0010823f` |
| let_alias | `6815860b74fa43d8440abdf147d436bda9c889247c8408a601ab567a056a7194` | `1d5f8803a7a416106c93e21cd3b3f4396c219a9603b895d0d5f991844581192e` | `1d5f8803a7a416106c93e21cd3b3f4396c219a9603b895d0d5f991844581192e` |
| no_overflow_normal | `0acb3b5eb3f639e61ec25a40d6175f8a3e9fb4bb13966b2a5fee7de7d7df2471` | `b9803ee93df6735c49aac30c93251e3494195f6fa3f5e530867a274b54aac5df` | `b9803ee93df6735c49aac30c93251e3494195f6fa3f5e530867a274b54aac5df` |
| overflow_add | `8800839f450dbbb6ce2025e7e5d42e64208796a1d58332c3d6814f33f3ab4e65` | `b3b8aeb6ad0eb11e7e2388edadde1828751d7ede503ec9d793e1918a1549efbb` | `b3b8aeb6ad0eb11e7e2388edadde1828751d7ede503ec9d793e1918a1549efbb` |
| overflow_mul | `6f618e09ed532009d4936f4ee9148e1fe84a36b0d5de1a85137607ec92c53a3f` | `6fd048d5421b0ee4375ebbbf489a1af7ea385d8707700ce9101b7087367b8570` | `6fd048d5421b0ee4375ebbbf489a1af7ea385d8707700ce9101b7087367b8570` |
| overflow_sub | `067b0ae3734c60321e6cbc8af02abdd02d92c79e0d29d936e8fbd8a3628cb4c5` | `4684ea00f6728b7500d1c7f293c3e1dc86339b9f7c7beac1521a7c786c923797` | `4684ea00f6728b7500d1c7f293c3e1dc86339b9f7c7beac1521a7c786c923797` |
| recursive_factorial | `89044073e48f2d4c199c0409aab1a890428f8164a1e0be103909977ecbe8df70` | `11172ddf89393bf0efe6ef8fc85e45fee35ad5771fa436dec4c1bd0f3b3892b1` | `11172ddf89393bf0efe6ef8fc85e45fee35ad5771fa436dec4c1bd0f3b3892b1` |
| two_helpers | `d87559b2b828251b44bd2ece87ef3c8c7b7268f61d48449ed7ba47a074a683a3` | `be92b13d2ff6cef19fb3a7181b05acac0570cdd47bb811f4702f76bef65a0dff` | `be92b13d2ff6cef19fb3a7181b05acac0570cdd47bb811f4702f76bef65a0dff` |

DB-1.0 `wp27` linked executable SHA-256 (`-O0`; two builds byte-compare equal):

| Case | exe_sha256 |
|---|---|
| bytes_conversion | `ee6147486d22ece26419ed5182aaf1a5d005eae4a2af22eaa1c47cd0928fd242` |
| call_indirect | `d93c8eae9cd3b5780d8dec24244089e9b9869ed97cafb4253a2cb18cf7706f54` |

## Notes

- `RESULTS.json` carries `abi_cases` (25 entries keyed by ABI id), `abi_suite_hash` and `stable_hashes` (including per-case `e2e/<case>/exe_sha256`, `opt/<case>/O1|O2/exe_sha256` and `wp27/<case>/exe_sha256`); `ABI_SUITE.json` is the canonical `themis.abi_suite.v1` record.
- The checked arithmetic (VM-07) and call-depth (VM-08) lowering adds frame records and trap blocks at `-O0`; ABI fixtures assert the resulting valid shapes: incoming stack arguments are read through `[x29, #16]`, composite arguments stay in x0/x1, the sret result buffer address is formed in x8 with `sub x8, x29, #N` before `bl`, and callee-saved clamping matches the save/restore pairs.
- The linked executable is byte-reproducible: the link writes `<tmp>/themis_out` with `-Wl,-S -Wl,-reproducible` and the Security/CoreFoundation frameworks, then copies it to `-o`; `LC_UUID` is content-derived and the ad-hoc signature identifier is the fixed `themis_out`; `N_OSO` debug-map entries are 0 and no temp build path appears in the image. The executable runs (arith exits 49).
- `-O1`/`-O2` optimise the assembly listing (arith listing 353 -> 263 lines); the source map and DWARF projections are verified on the default `-O0` build in the `debug` group. Rows folded by the optimiser fall back to the previous emitted line in the source-map projection.
- The runner exits zero on a clean tree; two consecutive runs produced byte-identical `RESULTS.json`. On this run the runner exits 0 (all 147 cases pass).
- Stable hashes were recomputed by the runner on this run; `ABI_SUITE.json` is unchanged (all 25 ABI cases pass, `suite_hash` unchanged and re-verified by the runner).
- DB-1.0 is reached: the reference evaluator, the VM and the bytecode 0.0.2 projection admit the five WP-27 constructs and `const` text/bytes; the `wp27` group records three-path agreement. `byte_text` and the other 0.0.8 text/bytes primitives remain outside DB-1.0. See `spec/preservation/themis-preservation-and-tcb.md` sections 5.1/5.3 and `README.md`.
