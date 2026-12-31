# Native conformance suite results

## Recorded run

- Date: 2027-01-01 (Asia/Ho_Chi_Minh)
- Command: `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/native/run_native_suite.py --report tests/native/RESULTS.json`
- Host: macOS 27.3.1 (26C91), Apple Silicon arm64
- Toolchain pin verified: Apple clang 21.0.0 (clang-2100.5.3.3), target arm64-apple-macosx14.0.0
- Tools: `/usr/bin/file`, `/usr/bin/otool`, `/usr/bin/nm`, `/usr/bin/dwarfdump`
- Cases: 98 total, 98 passed, 0 failed
- TIR tuple: every `tests/native/cases/*/tir.json` and `tests/native/negative/*/tir.json` fixture and `tests/native/debug/multifile/span_table.json` is on TIR schema 0.0.8 (`tir_schema_version`, `canonical_form_version`, `module.export_table.schema_version`); the DWARF producer expectation in `run_native_suite.py` is `Themis TIR 0.0.8`; the `themis-llvm` crate pins `TIR_SCHEMA_VERSION = "0.0.8"` (`compiler/crates/llvm/src/lib.rs`).
- New in C9d: e2e overflow_add/overflow_mul/overflow_sub (VM-07), call_depth_ok/call_depth_exceed (VM-08), no_overflow_normal; `themis.abi_suite.v1` record in `tests/native/ABI_SUITE.json`; ABI-18 checks full escaped symbol names; ABI fixtures updated to the frame-record codegen introduced by the checked-arithmetic and call-depth traps.
- Two consecutive runner invocations produced identical RESULTS.json bytes and identical summary counts (`98 / 98 passed / 0 failed`).

## Group summary

| Group | Cases | Pass | Fail |
|---|---|---|---|
| e2e | 21 | 21 | 0 |
| abi | 26 | 26 | 0 |
| debug | 10 | 10 | 0 |
| provenance | 3 | 3 | 0 |
| negative | 3 | 3 | 0 |
| wp12 | 35 | 35 | 0 |

| total | 98 | 98 | 0 |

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
| DWARF5 compile unit metadata (app.o) | pass | version 0x0005, language 0x8000, pinned producer, span_table_sha256 match |
| DWARF5 line rows equal non-generated span rows (app.o) | pass | ok |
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

- `e2e/arith/ir_sha256`: `32d37a614653892270c6bd322d8648b132b91df6e35bbb382919e21b3c5dab3e`
- `e2e/arith/provenance_sha256`: `354164d1742e23580703a9dfeb7a8a078fbdf1500432dc3524623ad9994be070`
- `e2e/arith/source_map_sha256`: `b379449716f63ff58034e79b948365d8722b6a99a1f1243a47565b87f449feed`
- `e2e/arith/span_table_sha256`: `fa82ec8076720c0f1f8650f02d8e461d24dd472fe15c5725cdba60e2c3ef9650`
- `abi_suite/sha256`: `ebc6939a3b0beb16f52dc8795b47497537aff63f34bba296c8749de68aad2fb6`

Span table SHA-256 for every e2e case:

| Case | span_table_sha256 |
|---|---|
| arith | `fa82ec8076720c0f1f8650f02d8e461d24dd472fe15c5725cdba60e2c3ef9650` |
| arith_negative_operand | `6aaf488236b7b1ed6c6cb5f4ba51eb1cc5872b769dc9892cbd8d7bdd82f8c829` |
| bool_eq_false | `73dd092109706ea44c902b16b4cd0affa1912371fafa44be17d60665407911c2` |
| bool_via_call | `a9fdace70d08e65c1514f5d76556ac5ee3cc486b7d69997ae38a49c2a7318aab` |
| call_chain3 | `3dcab52351ccfae78e311a87f3fdaec1c0974051d8bca6532ff31249afe45c4b` |
| call_depth_exceed | `f840d7945e1ec57427154a0f7d790ce2370711c0c10aa44ea4705846aade579e` |
| call_depth_ok | `81eaaecd8f3f4b09153556d34e6bdbebd22fdede24d9db06891c648d7ad4e4db` |
| call_helper | `d3363e18d2995a1194989b980f478d11e3ca00ee77831bee07edff2939293c8b` |
| cond_br | `6a5326b12e28fe4edcd9d134e921ffc9fec9f004b556a00b10875077be5ce04e` |
| const_ret | `9405265ca55437593067de893f1b146ddfc030341bd4c19a19864e152bcc8aa5` |
| exit_mask_300 | `86b91cd820245fb3de43f852af3739374c0c86e2201a665c6a12c56a507fc7fd` |
| exit_negative | `e70eb86f55aecefbb4c2a2ae9efcdc6fff596bda0cf31873d4b65c8ebee1a17d` |
| exit_zero | `b28acc6f6ac107529f23536970040e1e0a8ab7ceda50bf6cb4b2905b239fddfd` |
| export_ret | `91868f82f0b8847251beb7540a44a2d8d1c8b384d9bf4d88eed1d3ee02171058` |
| let_alias | `011bc4a75603ec019ef3a6570d141d75afc1e7fece8a2ebe32e4780a39096829` |
| no_overflow_normal | `7dd136884837a58c9aff4432064cd11a477066bb07eae9edd0a7a6ee484463fe` |
| overflow_add | `215dbd39c656ddf2ca6bd82b0d2190b316738e40e5033ebc03d849ad60b04de0` |
| overflow_mul | `6a0170ee4ad78078314a312d9489a73884ddec396b27d47f815862632f140051` |
| overflow_sub | `77c0e87efe8e0ec0eae3ab54789dcc3a128f7ffec2d7d19304eb103c099427d6` |
| recursive_factorial | `c5e8440e46668487ef99c40b8142e9fc087b47c7888c38d95d010f73dc5765c1` |
| two_helpers | `9d4dd68c819806115e6bc88394d876824d5144ea7ad6a15bb293dfa6e2b1ec62` |

## Notes

- `RESULTS.json` carries `abi_cases` (25 entries keyed by ABI id) and `abi_suite_hash`; `ABI_SUITE.json` is the canonical `themis.abi_suite.v1` record.
- The checked arithmetic (VM-07) and call-depth (VM-08) lowering adds frame records and trap blocks at `-O0`; ABI fixtures assert the resulting valid shapes: incoming stack arguments are read through `[x29, #16]`, composite arguments stay in x0/x1, the sret result buffer address is formed in x8 with `sub x8, x29, #N` before `bl`, and callee-saved clamping matches the save/restore pairs.
- The runner exits zero on a clean tree; two consecutive runs produced byte-identical `RESULTS.json`. On this run the runner exits 0 (all 98 cases pass).
- Stable hashes were recomputed by the runner on this run; `ABI_SUITE.json` is unchanged (all 25 ABI cases pass, `suite_hash` unchanged and re-verified by the runner).
