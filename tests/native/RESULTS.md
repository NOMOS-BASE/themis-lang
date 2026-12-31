# Native conformance suite results

## Recorded run

- Date: 2027-01-01 (Asia/Ho_Chi_Minh)
- Command: `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/native/run_native_suite.py --report tests/native/RESULTS.json`
- Host: macOS 27.3.1 (26C91), Apple Silicon arm64
- Toolchain pin verified: Apple clang 21.0.0 (clang-2100.5.3.3), target arm64-apple-macosx14.0.0
- Tools: `/usr/bin/file`, `/usr/bin/otool`, `/usr/bin/nm`, `/usr/bin/dwarfdump`
- Cases: 98 total, 95 passed, 3 failed (see "Recorded gap" below)
- TIR tuple: every `tests/native/cases/*/tir.json` and `tests/native/negative/*/tir.json` fixture and `tests/native/debug/multifile/span_table.json` is re-baselined to TIR schema 0.0.8 (`tir_schema_version`, `canonical_form_version`, `module.export_table.schema_version`); the DWARF producer expectation in `run_native_suite.py` is `Themis TIR 0.0.8`.
- New in C9d: e2e overflow_add/overflow_mul/overflow_sub (VM-07), call_depth_ok/call_depth_exceed (VM-08), no_overflow_normal; `themis.abi_suite.v1` record in `tests/native/ABI_SUITE.json`; ABI-18 checks full escaped symbol names; ABI fixtures updated to the frame-record codegen introduced by the checked-arithmetic and call-depth traps.
- Two consecutive runner invocations produced identical RESULTS.json bytes and identical summary counts (`98 / 95 passed / 3 failed`).

## Recorded gap (3 failing debug checks)

The compiler crate `themis-llvm` still pins `TIR_SCHEMA_VERSION = "0.0.7"`
(`compiler/crates/llvm/src/lib.rs`), so it still emits `Themis TIR 0.0.7` in
`DW_AT_producer`/`module_meta`/span tables and rejects a 0.0.8 external span
table. That crate is outside this card's scope (the native suite is read-only
against compiler sources), so the re-baselined fixtures expose the drift:

- `DWARF5 compile unit metadata (app.o)`: the emitted producer string carries
  `Themis TIR 0.0.7` while the ABI 0.4.1 §5.2 expectation is `Themis TIR 0.0.8`.
- `CMP-MAP-01 multifile trace` and `CMP-MAP-01 multifile source-map schema`:
  `themis-build` rejects the re-baselined 0.0.8 external span table with
  `LLVM-E-INPUT: span_table tir_schema_version mismatch` because its crate
  constant is still 0.0.7.

Follow-up card `STD-LLVM-TIRPIN` tracks the `themis-llvm` constant bump; once it
lands, these three checks pass with no further fixture edits. All other 95
checks (e2e 21, abi 26, provenance 3, negative 3, wp12 35, debug 7) pass.

## Group summary

| Group | Cases | Pass | Fail |
|---|---|---|---|
| e2e | 21 | 21 | 0 |
| abi | 26 | 26 | 0 |
| debug | 10 | 7 | 3 |
| provenance | 3 | 3 | 0 |
| negative | 3 | 3 | 0 |
| wp12 | 35 | 35 | 0 |

| total | 98 | 95 | 3 |

## e2e group (native vs reference vs VM)

| Case | Native result | Reference outcome | VM outcome | Status |
|---|---|---|---|---|
| arith | exit 49 | value:i64:49 | value:i64:49 | pass |
| arith_negative_operand | exit 206 | value:i64:-50 | value:i64:-50 | pass |
| bool_eq_false | exit 1 | value:i64:1 | value:i64:1 | pass |
| bool_via_call | exit 55 | value:i64:55 | value:i64:55 | pass |
| call_chain3 | exit 13 | value:i64:13 | value:i64:13 | pass |
| call_depth_exceed | signal -5 (trap:VM-08) | trap:VM-08 | trap:VM-08 | pass |
| call_depth_ok | exit 42 | value:i64:42 | value:i64:42 | pass |
| call_helper | exit 14 | value:i64:14 | value:i64:14 | pass |
| cond_br | exit 11 | value:i64:11 | value:i64:11 | pass |
| const_ret | exit 42 | value:i64:42 | value:i64:42 | pass |
| exit_mask_300 | exit 44 | value:i64:300 | value:i64:300 | pass |
| exit_negative | exit 255 | value:i64:-1 | value:i64:-1 | pass |
| exit_zero | exit 0 | value:i64:0 | value:i64:0 | pass |
| export_ret | exit 42 | value:i64:42 | value:i64:42 | pass |
| let_alias | exit 20 | value:i64:20 | value:i64:20 | pass |
| no_overflow_normal | exit 37 | value:i64:37 | value:i64:37 | pass |
| overflow_add | signal -5 (trap:VM-07) | trap:VM-07 | trap:VM-07 | pass |
| overflow_mul | signal -5 (trap:VM-07) | trap:VM-07 | trap:VM-07 | pass |
| overflow_sub | signal -5 (trap:VM-07) | trap:VM-07 | trap:VM-07 | pass |
| recursive_factorial | exit 120 | value:i64:120 | value:i64:120 | pass |
| two_helpers | exit 18 | value:i64:18 | value:i64:18 | pass |

All 21 e2e cases agree three ways. Trap cases assert native SIGTRAP (-5) with a `themis.runtime_check.v1` record mapping to the VM code (`overflow` -> VM-07, `resource_quota` -> VM-08), reference outcome `trap:VM-0N` and VM error code `VM-0N`. Two builds per case produced byte-identical IR, span table, source map, provenance and object files; the linked executable hash differs between builds (Mach-O UUID), matching `reproducible_binary=false`.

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

ABI-13, ABI-16 and ABI-17 are aggregate checks computed across every probe assembly and recorded in ascending ABI id order. ABI-13 ignores save (`stp`/`str`), restore (`ldp`/`ldr`) and DWARF `.cfi` lines, and requires a matching save pair for any other use of x19-x28 in the same assembly.

### `themis.abi_suite.v1` record

- File: `tests/native/ABI_SUITE.json` (canonical JSON; written by the runner and tracked).
- `record_kind`: `abi_suite`; `suite_id`: `CMP-ABI-01`; `abi_profile_version`: `0.0.1`; `target_triple`: `arm64-apple-macosx14.0.0`.
- `cases`: 25 (ABI-01..ABI-25 ascending), each with `id`, `title`, `status`, `expected`, `observed`, `evidence_ref`.
- `evidence_ref`: `tests/native/RESULTS.json#/abi_cases/<id>`; each locator resolves to the recorded case object in `tests/native/RESULTS.json` (`abi_cases` map).
- `summary`: total 25, passed 25, failed 0.
- `suite_hash`: `770866912b59d34297bf7bdf41c78a0a17441c1c11b7cf20a1fa3e55a4069538` (sha-256 over the canonical JSON of the record without `suite_hash`; the runner recomputes and verifies it).
- ABI-24 expected observation re-derived for startup step 1b: the startup sequence is `_themis_rt_init`, `_themis_rt_process_init`, `_themis_main`, `_themis_rt_fini` (startup object and harness launcher both carry `int main(int argc, char **argv)`).
- For the whole-name check in ABI-18, the expected `nm -m` lines are exact symbol lines ending at the symbol name, using the C9c escaping rule (`qa_abi_names` -> `qa_x5fabi_x5fnames`).

## Debug / source map / DWARF table (CMP-MAP-01)

| Check | Status | Detail |
|---|---|---|
| CMP-MAP-01 source-map schema (single file) | pass | version=3 sources=[main.themis] mappings non-empty; byte/line/col coordinates match main.themis |
| CMP-MAP-01 source-map trace to span rows (single file) | pass | every segment resolves to the same span row (line/col/source) |
| DWARF5 compile unit metadata (app.o) | fail | DW_AT_producer does not match expected pinned producer string (themis-llvm still emits Themis TIR 0.0.7; gap recorded above) |
| DWARF5 line rows equal non-generated span rows (app.o) | pass | ok |
| CMP-MAP-01 multifile source-map schema | fail | build failed: themis-build: LLVM-E-INPUT: span_table tir_schema_version mismatch (themis-llvm crate constant is 0.0.7; gap recorded above) |
| CMP-MAP-01 multifile trace (map and DWARF agree) | fail | build failed (same themis-llvm 0.0.7 span-table pin) |
| CMP-MAP-01 negative mutated span row detected | pass | sha256(mutated span table) != provenance span_table_sha256 |
| CMP-MAP-01 negative corrupted source map detected | pass | segment 0 line 3 != 2 |
| CMP-MAP-01 negative dropped provenance hash detected | pass | span_table_sha256 binding mismatch detected |
| DWARF5 sections present in app.o (Apple ld strips exe DWARF) | pass | 7 __DWARF sections in app.o; exe has 0 (Apple ld strips DWARF) |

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

Cases: 35, pass: 35, fail: 0. Reference-vs-VM corpus: 21/21 equal (includes overflow and call-depth traps). Malformed decode cases: 4/4 rejected with the expected `BC-*` code. Unvalidated payload cases: 7/7 rejected with the expected `BV-*` code before execution. Unsupported instruction (`div`) reported as `BV-PAYLOAD-FORM`; unsupported TIR (`8 div 2`) reported as `unsupported` by the reference evaluator and `UnsupportedProjection` by the bytecode projection.

## Stable hashes

Full arith artifact tuple (stable across runs):

- `e2e/arith/ir_sha256`: `562782647112df7812f949529b1f501ae1701b883ff7073c6e2b7a0c3f17eca5`
- `e2e/arith/provenance_sha256`: `48173a188dd7d8db3fe9c10a29e44747c0d01885a50e8d0da9516458f5006f9d`
- `e2e/arith/source_map_sha256`: `b379449716f63ff58034e79b948365d8722b6a99a1f1243a47565b87f449feed`
- `e2e/arith/span_table_sha256`: `401fd2fc85408fdc290acb2738008a35829986fec077293acc95ea0523fea199`
- `abi_suite/sha256`: `ebc6939a3b0beb16f52dc8795b47497537aff63f34bba296c8749de68aad2fb6`

Span table SHA-256 for every e2e case:

| Case | span_table_sha256 |
|---|---|
| arith | `401fd2fc85408fdc290acb2738008a35829986fec077293acc95ea0523fea199` |
| arith_negative_operand | `cd1fd853fc412ead502e534c6872fe5043a3c777843be8a00f46b06f9bba9b9c` |
| bool_eq_false | `9ec6da69ec99e040d087b012dbd3f7f19f2b2987dc5bc210bc35b11fc64723ba` |
| bool_via_call | `3f0840aae0411e935b7d16645d0022f889cfc63cc20f7f17d8f8c92e1773de73` |
| call_chain3 | `abcbd5dfb5cfbd4508072af73f73ddef11cc41cc50113676b85cc4362bd3f060` |
| call_depth_exceed | `1ee54ad9ba95b62f664f332617d844e1ead9ae3a022d925eda8dfaf461f81427` |
| call_depth_ok | `1db9c2b71413b441b6d44513f8b39052c2c2388b84d3059a0b2a4d27c62bbade` |
| call_helper | `98c1bd4000c3580a584281933f61672a3ab8e7a853a4c19f1eb67f731d901009` |
| cond_br | `3c25d5ed4cd91547743d725f522c83fd20a34b738762e5074986a9fcb300b9dd` |
| const_ret | `f443fd101264f7c1f42bb0f9852656a73bed4eb207862750bee59a15bcb157da` |
| exit_mask_300 | `ce1718aa9f2cd42ce7f160ff125d9c3668998e45b7e985761289697fb9e0dc00` |
| exit_negative | `2950bbede84a562c7b82f15f58f8ca7bc2bc64da6778bb18640056078e2813fd` |
| exit_zero | `1bb5670f832e0903512d053da5c197defad3d4c835ceb837b379f74eb2e1e762` |
| export_ret | `8c04e554326dff27ad56201a58c9b4c75bc95b0dcad2992828b846a7cedd050e` |
| let_alias | `517513a27d57cc9bf9a64d24086bc5e579d4d68d8c6ca85559a26537d5d26b09` |
| no_overflow_normal | `7fad9094672feac2ce57654fea415e1b25c186392433270b15afc4b3d0196816` |
| overflow_add | `06e10cd9b80d6925751c3b655467d1e5afe5580c7381777a0f5619da5b7a3236` |
| overflow_mul | `0a79c3c31c2428b08da8086915c251e90be14e81da8e49f834d357ef92679e81` |
| overflow_sub | `98d288a0ee606d2d3142e771e6a44d2062b4cf9e944c08066e8f3c06a9ad8936` |
| recursive_factorial | `49041f1120f4a76602e6419b27b9f51c4c3ca79e792f2170691d7c011fe90474` |
| two_helpers | `e0f7c826a76ed0aafb8d0b3f02e9ef1455d137960d1d6868ac8b3eaa6b2dc56e` |

## Notes

- `RESULTS.json` carries `abi_cases` (25 entries keyed by ABI id) and `abi_suite_hash`; `ABI_SUITE.json` is the canonical `themis.abi_suite.v1` record.
- The checked arithmetic (VM-07) and call-depth (VM-08) lowering adds frame records and trap blocks at `-O0`; ABI fixtures assert the resulting valid shapes: incoming stack arguments are read through `[x29, #16]`, composite arguments stay in x0/x1, the sret result buffer address is formed in x8 with `sub x8, x29, #N` before `bl`, and callee-saved clamping matches the save/restore pairs.
- The runner exits zero on a clean tree; two consecutive runs produced byte-identical `RESULTS.json`. On this re-baselined run the runner exits 1 because of the 3 recorded gap checks in the debug group.
- Stable hashes were recomputed by the runner on this run; `ABI_SUITE.json` is unchanged (all 25 ABI cases pass, `suite_hash` unchanged and re-verified by the runner).
