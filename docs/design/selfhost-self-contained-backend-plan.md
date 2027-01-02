# Self-hosted compiler self-contained backend plan

**Status:** Prototype implemented (S2/S3 spike) with a syscall-only target runtime, a Themis-owned bootstrap driver and a Themis source front end for a documented subset (now with records, bitwise/div-rem, Text byte/slice and extended ABI — C0 extended-subset milestone); S1/S4/S5 and C1/C2/C3 remain open. **Date:** 2 January 2027.
Themis emitter `selfhost/backend/macho_emit.themis` emits signed arm64 Mach-O (`LC_MAIN` + ad-hoc signature, no `LC_LOAD_DYLIB`). Targets carry direct Darwin syscall helpers (write/exit/mmap + startup/argv + Text allocator/output) and the TIR subset includes text string pools, `text_len`, `text_concat`, `alloc`/`region_alloc`, `unreachable`, multi-region blocks, and runtime `rt_write`/`rt_alloc`/`rt_text_concat`/`rt_argc`/`rt_argv`/`rt_exit` calls. `scripts/build_backend_driver.py` builds a Themis-owned bootstrap driver linked against syscall-only runtime assembly; `selfhost/selfcontained/frontend.themis` adds a Themis source front end so the driver CLI `compile <source.themis> -o <output.macho>` compiles real `.themis` source in stripped environments to audited 66,560-byte targets. Clean-env chain progress: C0 -> C1 compiles and C1 passes the gating audit, but C1 -> C2 fails (`COMPILE-FAIL`) because the compiler source itself is not yet within the backend-compilable subset. Stage0 themis-lower/themis-build + clang still build the driver/emitter bootstrap objects and ld64 links libSystem into the bootstrap driver tool; targets remain clean. There is no `C1 -> C2 -> C3` fixed point; R9.1-R9.3 are not complete.
**Related:** [selfhost bootstrap](selfhost-bootstrap.md),
[module import resolution](module-import-resolution.md),
[selfhost typecheck plan](selfhost-typecheck-plan.md),
[THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md).

## 1. Current dependency boundary

The released compiler is not yet self-contained. Today:

- `selfhost/compiler.themis` (generated from `selfhost/src/` Option A fragments)
  is Themis source, but stage1 is lowered and compiled by stage0 Rust
  (`themis-lower`/`themis-build` + LLVM + clang).
- The bootstrap launcher is C (`selfhost/launcher.c`), and the host runtime is
  Rust (`compiler/crates/host-runtime`). The launcher supplies argv/files/output
  sinks and the runtime supplies allocation, capabilities, I/O and startup.
- Multi-file graph resolution and interface extraction are stage0 Rust
  (`themis-build --workspace`, `themis-interface`); the selfhost compiler still
  consumes one source module. The merged-source path is a bridge only.

The stricter target is: the released compiler must compile and run Themis source
by itself with no other implementation language, launcher, stage0 compiler,
external backend or external runtime at run time. The bootstrap seed may only
produce the first self-contained artifact; a self-contained compiler must then
build the next compiler generation without the seed.

## 2. Required replacements (explicit flags)

| Today | Replacement required | Why it is required |
|---|---|---|
| LLVM + clang + `themis-build` backend | Themis-written code generator/backend and object or executable writer (or a self-contained Themis VM/bytecode loader with an ABI) | No external backend/linker at run time |
| Rust host runtime | Themis runtime covering allocation/quota, text/bytes, output, capabilities, I/O, process startup, loading | No other implementation language/runtime |
| C `selfhost/launcher.c` | Native entry/driver written in Themis (argv, files, output frames, check mode) | No C launcher |
| Stage0 Rust import/workspace driver | Selfhost import/interface resolution and multi-module driver (per imports-dev stage 5 contract) | No stage0 compiler at run time |
| Stage0 Rust `themis-check` as oracle | Selfhost checker parity for the claimed subset (R6.6 and beyond) with registered diagnostics/spans | Independent assurance and replacement |
| Option A generated aggregate | Real modules under `selfhost/src/` using explicit imports, once stage 5 contract exists | Maintainable source layout and real module boundaries |

The closed ABI/TIR surface (ABI 0.6.0, TIR 0.0.9/0.0.10) remains the contract
between generations; any new host/runtime symbol is an additive ABI decision,
not a private exception.

## 3. Staged plan

### S0. Freeze current evidence and contracts
Record the R6/Option A fixed point (`stage1==stage2` TIR, `stage2==stage3`
object), workspace bridge, resource policy (85% defaults, `--jobs`,
`--memory-limit`) and R6 acceptance. Keep stage0 as the trusted seed and oracle.

### S1. Per-module interface contract (with imports-dev)
Consume the stage 2c contract: stage0 resolves the graph, extracts
`themis.module_interface.v1` records, and either invokes stage1 per module with
provider records or links per-module TIR 0.0.10. Add selfhost parsing for
`import "ID" as alias`, qualified references (functions, constants, capabilities,
types, enum variants, record patterns), exported records/enums, and TIR 0.0.10
`module.imports`/`dispatch_external`/external named types. Exit evidence:
per-module TIR passes the 0.0.10 validator and fixtures; multi-file selfhost
workspace compiles per module and links/runs; per-module + linked fixed point.

### S2. Self-contained memory/runtime core
Port the required host runtime surface into Themis: allocator and resource
accounting, text/bytes, output sink, capability checks/derivation/revocation,
basic process/file/network entries actually used by the claimed subset. Start
by replacing the launcher-owned file I/O and allocator/arena path while stage0
still supplies the backend; keep a compatibility harness that runs old and new
runtime against the same fixtures. Exit evidence: differential tests for
allocation/quota/output/capability semantics; no behavior change in the selfhost
corpus.

### S2/S3 PoC status (1 January 2027)

A first Themis-authored native emitter is in `selfhost/backend/`:
`macho_emit.themis` builds an arm64 `MH_EXECUTE` with `__PAGEZERO`, `__TEXT`
(one `__text` section), `__LINKEDIT`, `LC_BUILD_VERSION` 14.0,
`LC_LOAD_DYLINKER /usr/lib/dyld`, `LC_MAIN`, and an in-process ad-hoc
`LC_CODE_SIGNATURE` (SHA-256 over four 4096-byte pages; CodeDirectory v2.0.4
`CS_ADHOC`; SuperBlob `0xfade0cc0`). `scripts/run_macho_backend.py` builds the
emitter with the stage0 seed, emits and audits the target, and includes the
independent toolkit audit. Template mode target: 16,640 bytes, sha256
`54b6982b366bb507173d7c13d698c9c01110d3a5c81f4c1ee75e57e08723c934`;
`otool -L` empty, `nm -u` no symbols, `codesign --verify --strict` valid,
target runs with raw `write`/`exit` syscalls and exits 42, deterministic across
two emissions; tampering a code byte is rejected by codesign and killed by the
kernel (exit 137). Static `LC_UNIXTHREAD` images are rejected on this arm64
macOS, so `/usr/lib/dyld` is the unavoidable OS loader; no `LC_LOAD_DYLIB` is
present. The bootstrap C harness (`macho_driver.c`) only writes the emitter's
returned bytes; the target has no dependency on it or on stage0/LLVM/clang/
host-runtime.

**Current TIR subset implemented in Themis:** `const` (i64/bool), `let`,
`binop` `add`/`sub`/`mul` and comparisons `eq`/`ne`/`lt`/`le`/`gt`/`ge`, `unary`
`not`, local `call` (≤8 args, recursive okay), `br`/`cond_br` with block
arguments/params, and `return`; fixed-slot code (384 bytes/block, 16 blocks per
function, 15,360 bytes total, value ids ≤500), PC-relative `bl`/`b`/`cbz` for
`MH_PIE`, startup slot calling `themis_main`. Unsupported TIR (Text/allocator/
records/enums/arrays/match/switch/imports/host calls, etc.) fails closed with
no artifact. `tests/selfcontained/run_backend_subset.py` runs 7 TIR cases
(`ret42`→42, `arith`→40, `cmp`→42, `if`→10, `call2`→26, `fib`→55, `negative`
→251), 1 fail-closed unsupported Text case, and template mode; all pass
`otool -L`/`nm -u`/`codesign`/determinism/independent audit. `ret 42` TIR sha256
`1510157bac5118d37c029a25a35e5d2bf1d8ec292094aa40320c17f67e388fc0`; `call2`
`9f35c0a539477405963666aba95bf83aac84dfb4317377c1232d314d1a11bd15`; full table in
`tests/selfcontained/RESULTS.json` and `selfhost/backend/README.md`.

**Not yet done:** the emitter library is built from stage0-lowered TIR with a
raised bootstrap recursion budget (the emitter's TIR scanners recurse over the
input; target output is unaffected), and the C seed harness + host runtime
archive + clang are still used to build/link the bootstrap emitter. There is no
Themis source CLI writing the output file, no syscall-only allocator/Text
runtime or real stdout in TIR mode, and no `C1 -> C2 -> C3` fixed point or
clean-environment compile-path evidence. Next: runtime core (allocator/Text/
write), then a Themis driver and C1-C3. See `selfhost/backend/README.md`.

### S2/S3 runtime and driver milestone (2 January 2027)

**Target runtime core (in target image, syscall-only):** slot 0 startup captures
`argc`/`argv` from the LC_MAIN entry (`x0`/`x1`) into a 4 KiB stack state page,
calls `themis_main`, and exits with raw syscall; slots 1-6 are ARM64 helpers:
`rt_write` (Darwin write x16=4, looping), `rt_alloc` (mmap x16=197,
MAP_PRIVATE|MAP_ANON RW page-rounded), `rt_text_concat` (mmap+byte copy),
`rt_argc`, `rt_argv` (scan argv bytes for length), `rt_exit` (x16=1). No
libSystem/host-runtime symbol is referenced. TIR-mode image is 66,560 bytes
(64 KiB `__TEXT`: code at 0x400..0xBC00, string pool at 0xC000; `__LINKEDIT`
at 0x10000; 16-page SHA-256 ad-hoc signature, 1024-byte SuperBlob).

**TIR subset grown:** string constants/string pool, `text_len`,
`text_concat`, `alloc` (mmap; allocator handle ignored), `region_alloc`
(accepted marker), `unreachable` (trap word), multiple regions/blocks emitted
in numeric order, and reserved runtime calls `rt_write(fd, Text)`,
`rt_alloc(size)`, `rt_text_concat(a,b)`, `rt_argc()`, `rt_argv(i)`,
`rt_exit(code)`. Value slots are 16 bytes (`v*16`), frame 8192; functions start
at slot 16. Unsupported TIR fails closed (no artifact).

**Themis-owned driver:** `selfhost/backend/driver_fragment.themis` (Themis)
implements argv/file I/O and calls `emit_tir_program`; `driver_entry.s` is the
`_main` hook; `driver_bindings.json` maps four `drv_*` names to runtime symbols
using the seed's closed ABI validation; `driver_runtime.s` implements
`themis_rt_alloc`, arena create/destroy, panic, argv count/bytes and file
read/write via syscalls. `scripts/build_backend_driver.py` combines emitter +
fragment, lowers via stage0, patches the emitter bootstrap recursion budget to
4,000,000, builds the object, assembles entry/runtime and links
`themis-driver`. The driver executable is a bootstrap tool linked with
libSystem by ld64 policy (not called by the driver; `nm -u` empty); targets are
unaffected. Observed driver `themis-driver` 477,088 bytes sha256
`8ad11e3c7f3d8c2fca676ba9ea6acde7d8de85e3695dd64478833a9bded256ca`; emitted
target hashes are identical to the C-harness path for all 12 supported
fixtures (`tests/selfcontained/DRIVER-RESULTS.json`).

**Recorded artifacts/tests:** `tests/selfcontained/run_backend_subset.py`
(13 cases: 12 supported + 1 fail-closed record; 8 output/argv/alloc cases;
template mode; independent audit over 13 artifacts) and
`tests/selfcontained/run_driver_test.py` (builds driver, 13 cases, compares
target hashes with C-harness RESULTS, independent audit over 12 artifacts) both
pass. Current TIR hashes: ret42 `647353c155905573958bbcdc1ef1103161c73a16cb9f51f407609d9c4cfce278`;
text_len `b2509d1f90eeb09c7256c1f4823d385139b349d75971922bde4df6ecac0e683b`;
hello_write `5ad2657c7831c5c111ae504aec9a91b5e0f4f20c6dfd934aeb6b4acf9bcfa5a8`;
text_concat `cd73e6bfe65899718376f833a6fa4c42e540a0557787f28ddbb2d070567c84fd`;
alloc_arena `25e0bfb329f1b27195a257497c4e286e3d491eb9a114f230c3a445b1bc3bed6e`;
argv `2c81bba8feffc7a02251828c7969f74237d5b1af212035ec051b81dd5fd8f0a7`.
Template mode remains 16,640 bytes sha256
`54b6982b366bb507173d7c13d698c9c01110d3a5c81f4c1ee75e57e08723c934` at exit 42.
All targets pass `otool -L` empty, `nm -u` no symbols, `codesign --verify
--strict`, determinism, tamper kill (137/-9), and independent audit with 0
source findings.

**Residual / not yet done:** no Themis source→file driver built without stage0
and clang (driver is stage0-built); no C1/C2/C3 fixed point or clean-env
compile path; TIR mode lacks `text_slice`/`text_byte_at`, bytes, records,
enums, arrays, match/switch, imports and external calls; allocator is
mmap-per-allocation (no free/reuse); driver reads up to 1 MiB TIR; normal
functions accept integer args only (Text flows through runtime calls/values).
Next: port remaining emitter features to the self-contained runtime, build C1
from the stage0 seed, then C2/C3 and clean-environment audit. See
`selfhost/backend/README.md`.

### C0 source-compiler milestone (2 January 2027)

`selfhost/selfcontained/frontend.themis` is a Themis, line-oriented source
front end for the subset documented in `selfhost/selfcontained/README.md`
(module/fn, Int/Bool/Text, let/ret, arithmetic/comparisons/`not`, expression
`if`, local/runtime calls, `text_len`, `text_concat`, `alloc`, structural
`region`/`arena` lines). `scripts/build_backend_driver.py` now combines
emitter + front end + driver fragment and builds `themis-driver` with the
stage0 seed; driver CLI: `compile <source.themis> -o <out.macho>`,
`compile-tir` diagnostic, and legacy TIR mode. Source targets are 66,560-byte
Tier A0 artifacts with no `LC_LOAD_DYLIB`/undefined symbols, valid ad-hoc
signature and tamper kill.

Recorded by `tests/selfcontained/run_source_test.py` (extended-subset
milestone): driver 1,288,640 B sha256
`b449acff0e134ee434353c1b8e929ae212939391af5201518a90b4199ea5c44d`, front end
sha256 `bcefcbf201d6c113c939c78d44c46190540d6725bac9eb4ed493724128a0b8a5`,
emitter sha256
`368f8c86a50d5dde453cad3c26bc4ae18b54acf83e3a15046f6b69d7b2cd53e4`; 22 cases
(21 audited targets + fail-closed `while`) compile twice in stripped
environments, run in stripped environments with expected exits/stdout, and pass
independent audit with 0 source findings (`SOURCE-RESULTS.json`). Legacy source
targets are byte-identical to the previous milestone (`examples/hello.themis`
-> 42 `647353c1…`; `examples/add2.themis` -> 42 `a9fb8375…`; `hello_write` ->
12 stdout `hello themis` `eafa4744…`; `text_concat`/`alloc_arena` -> 4 stdout
`abcd`; `argv` -> 2 stdout `hello-arg`). New extended targets (all 66,560 B,
audited): `bitwise` 42 `fa5e2ade…`; `divrem` 42 `156df064…`; `text_bytes` 42
stdout `hi bc!` `cbdfb58c…`; `text_abi` 42 stdout `ok!` `0dc93196…`;
`records` 42 `2f392730…`; `records_text` 42 stdout `ok!` `3b563361…`;
`records_rec` 42 `8e902fde…`; `unsupported_while` fails closed. The source
subset v2 adds records (single-line declarations, literals, field access,
field/scalar assignment, nested record fields, record params/returns), `div`/
`rem`, boolean `and`/`or`, bitwise builtins `int_and`/`int_or`/`int_xor`/
`int_shl`/`int_shr`, `text_slice`/`text_byte_at`/`byte_text` with simple
`match { some(x) -> ..., none -> ... }`, Text parameters/returns and >8
arguments. Extended source programs emit `{"ext":1,...}` and use the extended
emitter (12,288 B frames, 16-byte branch parameter copy, Text argument slot
addresses, Text results in `x0`/`x1`, argument spill area at `sp+8192`,
bump-heap records in the `x19` state page with a 256 MiB startup mmap, runtime
helper slots 7–9 for Text byte/slice/char). Legacy TIR and legacy source
targets are unchanged.

**Clean-env chain progress:** `run_selfcontained_chain.py` with the C0 driver
and `examples/hello.themis` compiles C0 -> C1 in a stripped environment and C1
passes the gating audit (66,560 B sha256 `647353c1…`); C1 -> C2 fails
`COMPILE-FAIL` because C1 is the hello application, not a compiler. C0's own
audit is non-gating and fails as expected for the libSystem-linked bootstrap
tool (`nm -u` empty). **No C1/C2/C3 fixed point is claimed.**

**C1 blockers (updated after the extended-subset milestone):**

1. The front end still rejects the current compiler source: `compile-tir` on
   the combined emitter + front end + driver source (179,320 B) exits 1 with no
   TIR. A failure-position diagnostic scan is the next slice; expected
   remaining syntax gaps are additional `match`/Option shapes, `while`/loops,
   and any record/`and`/`or` corner case the scan reports.
2. Backend capacity/layout: the current compiler source (179,320 B combined
   source) has 389 functions, 2,631 blocks, 46 blocks in one function, 14 record
   declarations, max 14 parameters and 3,130,876 B of stage0 TIR (independently
   reproduced by the audit stream). The current
   fixed layout (48,128 B code, 384 B/slot, 16 slots per function, 16 blocks
   per function, 500 value slots, 1 MiB input) allows at most 6 functions per
   target. Dynamic/variable-size code layout, a larger code region, more
   blocks/function and a larger input buffer are required.
3. Text content equality: `eq`/`ne` on Text lower to the legacy word compare
   (pointer identity), not content equality; the compiler source compares Text
   heavily. A runtime content-compare helper and lowering are required.
4. Target runtime I/O/entry: compiled targets provide only
   write/exit/mmap/concat/argc/argv helpers. `drv_argc`/`drv_argv_into`/
   `drv_read_into`/`drv_write_file` are placeholders bound only in the
   bootstrap driver; C1 needs syscall-only file open/read/write/close helpers,
   an argv-into-buffer helper, and a `themis_main` entry shim (the combined
   driver source defines `driver_main`, not `themis_main`).
5. Self-compilation performance/memory: the front end/emitter build strings by
   repeated `text_concat` (quadratic) and the bootstrap `rt_alloc`/`text_concat`
   mmap per allocation; compiling 167 KB of source (~1.6 MB TIR) needs
   buffer-based building and a bump allocator for Text concatenation.
6. `while`/loops, statement `if`, enums/arrays/bytes, full Option/`match`, and
   allocator reuse remain outside the source subset; TIR-mode remains the
   legacy subset (extended constructs are source-mode only).

Driver limits: 1 MiB source/TIR buffer, 48,128 B code (max 6 functions at the
current 16-slots-per-function layout), 384 B per basic block, 16 blocks per
function, 16 KiB string pool, 500 value slots; no allocator free/reuse.

### S3. Themis backend and loader
Choose and prototype one self-contained execution path:

- **Native path:** Themis-written lowering from TIR to a documented target
  object/executable format (ARM64 Mach-O first, matching the pinned ABI), with
  symbol/relocation/entry tables and no clang/LLVM/linker subprocess; or
- **Bytecode/VM path:** Themis-written bytecode emitter and VM/loader exposing
  the same ABI entry and runtime contract, with native bridges only where the
  claimed subset requires them.

Prototype on a tiny subset (`examples/hello` + one record/function program),
then the full selfhost corpus. Exit evidence: TIR -> self-contained artifact ->
run without stage0/LLVM/clang/Rust/C launcher in the environment.

### S4. Self-contained bootstrap chain
Define the bootstrap seed rule: stage0 may build the first self-contained
compiler (`SC1`) only. `SC1` must compile `selfhost/src` (real modules) to
`SC2` with no stage0/LLVM/clang/host runtime/C launcher; compare deterministic
outputs (`SC2` vs `SC3`). Report any remaining seed use as a blocker, not a
success. Exit evidence: environment-isolated `SC1 -> SC2 -> SC3` build and run
on a machine without the seed toolchain; fixed-point hashes recorded.

### S5. Release gate and claims
Update bootstrap/spec/release docs and recorded results at freeze. Retire the
Option A bridge only after real modules/imports replace it. No full V1 or fully
self-contained claim before S4 green.

**S36 status note (2027-01-02, candidate only).** Option A's S36 C1 compiled the
unmodified rich `selfhost/compiler.themis` (with a generated `themis_main`
wrapper; 864 functions, 641..900 tier) to a 15,007,744 B Tier A0 target
(SHA-256 `067db319...`), 25.907 s / 1,351,106,560 B RSS under the guarded
3072 MiB protocol, and its clean-env `check_program` smoke returned real JSON.
This retires the "rich source not compiled" blocker for the Option A bridge
only: `compile_program` TIR production is still not claimed because the rich
`rt_output_*` sinks are local `ret 0` stubs, a real four-stream output
contract/CLI and export table/dispatch ABI are open, Option A remains an
A-0-subset compiler (not full V1/imports/stdlib), and the TIR-to-native
backend, real modules and clean-VM (R8) closure remain S3/S4 work. See
`selfhost/selfcontained/OPTION-A.md` section 40 and
`tests/selfcontained/OPTION-A-S36-GUARDED-RESULTS.json`.

**S38 status note (2027-01-02, candidate only).** S38 completes the S37 rich
TIR path and closes the SYN-check crash: the approved checker-safety Patch A in
`selfhost/src/50_checker.themis` (aggregate `406,185 B / 6,257 lines / 860
declarations`, SHA-256 `c2f1f595...`) gives clean `check_program` JSON on
malformed input (`SYN-EXPECTED-TOKEN`, `SYN-UNTERMINATED-STRING`,
`SYN-DISALLOWED-TOKEN`) with unchanged valid-module TIR. Option A-side, out+wide
targets (C1/C2/C3 and the rich target) request a 128 MiB `LC_MAIN` main-thread
stack (the rich launcher used 128 MiB; the default 8 MiB stack exhausted at
~27k frames in `ck_line` on the full self-source) and the wrapper copies TIR
streams through a 32 MiB buffer. The new rich target (`15,007,744 B`, SHA-256
`33084585...`, LC_MAIN stacksize 128 MiB) compiles the recorded R6.7
`selfhost/compiler.themis` to 26,397,790 B TIR SHA-256 `aea6d736...`, matching
the recorded stage1==stage2 fixed-point TIR digest, and the patched S38 source
to 26,433,726 B SHA-256 `52484409...`. **Still open:** the TIR backend is
stage0/LLVM (the rich target emits TIR only); compile/check separation is
documented (rich `compile_program` does not typecheck; stage0
`themis-lower`/`themis-build` run the V1 checker; no check gate because R6 has
false positives on stage0-accepted modules such as text_concat); rich
`coverage.obligations` semantics are unchanged; exports are internal; full
V1/imports/stdlib, real modules, clean-VM (R8) closure and R7 sign-off remain
open; selfhost records on the pre-Patch-A source are stale pending re-record.
See `selfhost/selfcontained/OPTION-A.md` section 42,
`tests/selfcontained/OPTION-A-S38-GUARDED-RESULTS.json` and
`tests/selfcontained-audit/RESULTS.md` section 40. `release_evidence=false`.

## 4. Multi-file selfhost build readiness (bridge now, imports later)

Implemented now: `tests/selfhost/run_workspace_suite.py` + fixture. Stage0
`themis-build --workspace ... --check --emit-merged-source` resolves the graph
and emits one canonical linked module; stage1/stage2 compile it. Recorded 16/16
checks, 999-byte merged source, stage1==stage2 TIR
`1931b3ddff92484e71846b1053e6d6be096c23c3e19944fdc6f140eca994e796` (9,238 B),
exit 42. This is a regression bridge, not selfhost import syntax support.

Deferred until imports-dev's 2c contract: selfhost parser/qualified-name support
and per-module TIR/object emission. Do not add import parsing against a guessed
contract; stage0 remains the module resolver until the per-module interface
driver and object/link slice land. The 15 `tests/tir/external` fixtures and
`--emit-module-tir` output define the TIR 0.0.10 surface the selfhost emitter
must match.

## 5. Risks and invariants

- Bootstrap fixed point: any source-layout change (Option A or real modules)
  re-records TIR/object hashes and memory evidence; never silently lower the
  recursion budget.
- Memory: keep the 3 GB–class guarded runs and default 85% resource policy; the
  allocator-indexed resource ledger is required for linear arena destroy.
- ABI: output sinks and any self-contained runtime entries are published,
  closed-set decisions; no private language-module file write.
- Honesty: stage0 remains the seed and oracle until S4; bridge results do not
  claim real module support.
