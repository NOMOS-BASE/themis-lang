# Selfhost native backend prototype (Mach-O spike)

This directory contains the S2/S3 self-contained backend prototype: a
Themis-authored emitter and driver that produce and write a standalone arm64
macOS Mach-O executable with **no LLVM, clang, C harness, Rust host runtime,
stage0 or libSystem dependency in the generated artifact**. The generated
program uses only raw Darwin syscalls and the unavoidable OS loader
`/usr/lib/dyld`.

**Status:** prototype implemented with honest limits. The target runtime core
(write/exit/mmap, startup/argv, Text/allocator/output), a Themis-owned
bootstrap driver and a source front end for a documented subset now exist; the
driver CLI `compile <source.themis> -o <output.macho>` compiles real `.themis`
source in a stripped environment to audited standalone Mach-O targets (see
`../selfcontained/README.md`). The source subset now includes records,
bitwise/div-rem operators, Text byte/slice builtins, simple `match` forms, Text
parameters/returns and more than eight arguments; these select an opt-in
extended TIR/codegen mode while legacy TIR and legacy source targets remain
byte-identical. This is still **not** a self-contained compiler:
there is no `C1 -> C2 -> C3` fixed point and no clean-environment compiler
self-compile path (stage0 still builds the bootstrap driver/emitter objects and
clang links the bootstrap driver tool; the chain stops at `C1 -> C2`). R9.1-R9.3
are in progress, not complete.

## Files

- `macho_emit.themis` — Themis emitter (`module selfhost.backend.macho`),
  exports `emit_program(exit_code, message, heap)` (template mode) and
  `emit_tir_program(tir, heap)` (TIR subset mode, current image). It builds the
  Mach-O header/segments, ARM64 code, string pool, in-process SHA-256
  CodeDirectory/SuperBlob signature, and the syscall runtime helpers.
- `driver_fragment.themis` — Themis source for the bootstrap driver CLI
  (`compile`, diagnostic `compile-tir`, legacy TIR mode, argv/file read/write).
  Appended to the emitter module by the driver build script.
- `../selfcontained/frontend.themis` — Themis line-oriented source front end
  for the documented subset (`../selfcontained/README.md`); generates TIR JSON
  consumed by `emit_tir_program`.
- `driver_bindings.json` — bootstrap host-bindings manifest mapping the
  driver's four `drv_*` functions to syscall-runtime symbols (module id
  `std.os.process` is used only to satisfy the closed ABI's seed-build
  validation; see “Themis-owned driver” below).
- `driver_runtime.s` — syscall-only runtime for the bootstrap driver
  (`themis_rt_alloc`, arena create/destroy, panic, argv count/bytes, file
  read/write). No C harness or Rust host runtime is linked into the driver.
- `driver_entry.s` — tiny `_main(argc, argv)` entry hook for the bootstrap
  driver executable.
- `macho_driver.c` — older bootstrap seed harness for the C-harness path; it
  only writes the bytes returned by the emitter. The Themis driver replaces it
  for emitting targets; the C harness remains only as a test comparison path.
- `../../scripts/run_macho_backend.py` — C-harness build/emit/audit runner.
- `../../scripts/build_backend_driver.py` — builds the Themis-owned bootstrap
  driver executable (`themis-driver`) from the Themis sources and runtime
  assembly, then prints/records hashes.
- `../../tests/selfcontained/` — fixtures, manifest, `run_backend_subset.py`
  (C-harness path), `run_driver_test.py` (TIR-mode driver path),
  `run_source_test.py` (source `compile` CLI, clean-env compile/run, chain
  progress), and recorded `RESULTS.json` / `DRIVER-RESULTS.json` /
  `SOURCE-RESULTS.json`.

Generated binaries and build directories are not committed.

## TIR subset (current)

The emitter parses canonical stage0 TIR 0.0.9 (`themis-lower --json`) for
`themis_main() -> Int` (or `themis_main(allocator): Allocator -> Int`; the
startup passes allocator handle 0) and emits an executable whose process exit
status is the low 8 bits of the returned `i64`.

Supported TIR instructions/terminators:

- `const` (`i64`, `bool`, and `text` string constants via the string pool),
  `let` (copies 16-byte slots), `binop` `add`/`sub`/`mul` and comparisons
  `eq`/`ne`/`lt`/`le`/`gt`/`ge`, `unary` `not`;
- `text_len`, `text_concat` (runtime alloc+copy), `alloc` (runtime mmap
  allocation; allocator handle ignored), `region_alloc` (accepted no-op marker
  for lexical regions);
- local `call` (up to 8 integer args, recursive calls supported);
- runtime calls resolved by callee display name: `rt_write(fd, Text) -> Int`,
  `rt_alloc(size) -> Int`, `rt_text_concat(a, b) -> Text`,
  `rt_argc() -> Int`, `rt_argv(i) -> Text`, `rt_exit(code) -> Unit`. These
  names are reserved by the backend; declare them in the Themis module (their
  bodies are stubs) to use the built-in syscall helpers. See
  `tests/selfcontained/programs/*.themis`.
- terminators `return`, `br`, `cond_br` with block args/params, and
  `unreachable` (emits a trap word; used by region CFG blocks);
- functions: multiple regions, blocks emitted in numeric `b0,b1,...` order,
  entry block `b0`, ≤16 blocks/function, ≤384 bytes code/block, ≤48,128 bytes
  of code total, value ids ≤500. Because every function reserves 16 slots
  (6,144 B) and slot 0-15 are the runtime prefix, the current fixed layout
  allows at most 6 functions per target; the current compiler source (377
  functions, 2,559 blocks, 46 blocks in one function, 3,012,388 B of stage0
  TIR) needs the dynamic layout listed as remaining work in
  `../selfcontained/README.md`.

### Extended mode (opt-in, `{"ext":1,...}`)

When the front end uses records, `and`/`or`, `div`/`rem`, bitwise builtins,
`text_byte_at`/`text_slice`/`byte_text`, `match`, Text parameters/returns or
more than eight arguments, it emits `"ext":1` and the emitter switches to the
extended dialect. Legacy TIR without the marker keeps the legacy encoding
exactly (all legacy target hashes are unchanged).

- New instructions: `int_bitwise` (`and`/`or`/`xor`/`shl`/`shr`), `binop`
  `div`/`rem`/`and`/`or`/`shl`/`shr`, `text_byte_at` (returns `-1` on
  out-of-range), `text_slice` (returns `{ptr,len}`, empty on failure),
  `byte_text` (1-byte Text), `record_literal` (`rsize` plus fields with
  `off`/`sz` annotations), `field` (`foff`/`fsz` annotations). The front end
  computes record layouts; malformed/missing annotations fail closed.
- Records are heap pointers from a bump allocator whose state lives in the
  runtime state page at `x19` (bump pointer at `[x19+16]`). Field layout is
  8 bytes for `Int`/`Bool`/record pointer, 16 bytes for `Text`; record literals
  copy field words into a fresh block; field access reads at the annotated
  offset; `let`/branch arguments copy both words (16 bytes) in ext mode.
- Extended startup (slot 0) mmaps a 256 MiB heap and stores its base at
  `[x19+16]` (slots 1-6 are the legacy helpers; slots 7-9 are
  `text_byte_at`, `text_slice`, `byte_text`). Extended frames are 12,288 bytes:
  value slots at `[sp+0..8000)`, argument spill area for arguments 9+ at
  `[sp+8192 + (k-8)*16]` (callee reads `[x29+8208 + (k-8)*16]`).
- Extended ABI: non-Text arguments pass by value/pointer in `x0..x7`; Text
  arguments pass the address of the caller's 16-byte slot; Text results return
  in `x0`/`x1`; records and scalars return in `x0`. Calls carry `atext`
  (`t` for Text, `i` otherwise) and `rt:1` for Text results. Runtime `rt_*`
  calls keep their special lowering from the legacy path.
- Runtime helper slots 7–9 are assembled as static ARM64 words in
  `macho_emit.themis` (source asm documented in the backend plan).

Code/layout:

- slot 0 startup; slots 1-6 runtime helpers (write, alloc, concat, argc, argv,
  exit); functions start at slot `16 + fid*16 + bnum`, 384 bytes per slot;
- value slots are 16 bytes (`v*16`), stack frame 8192 bytes (`v` up to 500);
- calls/branches are PC-relative (`bl`/`b`/`cbz`), string pointers use
  PC-relative `adr`; targets are `MH_PIE`/ASLR-safe;
- target image is **66,560 bytes**: 64 KiB `__TEXT` (code at `0x400` up to
  `0xBC00`, string pool at `0xC000`), `__LINKEDIT` at `0x10000`
  (`filesize=1024`), `LC_CODE_SIGNATURE` at `0x10000` (`datasize=1024`, 16
  SHA-256 pages, CodeDirectory v2.0.4 `CS_ADHOC`, SuperBlob). Template mode
  keeps the older 16,640-byte 4-page image (hash unchanged).
- startup captures `argc`/`argv` from the LC_MAIN entry (`x0`/`x1`), stores
  them in a 4 KiB stack state area, calls `themis_main`, then exits via raw
  syscall; helper `rt_write` loops on Darwin `write` (x16=4), `rt_alloc` uses
  `mmap` (x16=197, MAP_PRIVATE|MAP_ANON, RW, page-rounded), `rt_text_concat`
  allocates and copies bytes, `rt_argv` scans argv strings for length and
  returns their bytes (no NUL in Text length).

Not supported (fails closed: emitter returns empty Text; driver exits 1 and
does not write an artifact): bytes, records/enums/arrays/tuples/`match`/
`switch`/`payload`, `text_slice`/`text_byte_at`, host/external calls beyond
the reserved `rt_*` names, `themis_main` with other signatures, >16 blocks,
code/string-pool overflow, normal functions with Text parameters (Text flows
through runtime calls/values), and any TIR outside the listed subset. The
parser assumes canonical TIR key ordering/`fN`/`bK`/`vN` ids for this subset.

## Themis-owned driver

`scripts/build_backend_driver.py` produces a bootstrap driver executable whose
compiler logic is Themis: emitter source plus `driver_fragment.themis`. It
reads TIR from `argv[1]`, calls `emit_tir_program`, and writes the Mach-O to
`argv[2]`; unsupported TIR or an empty image leaves no output and exits 1.

Build path (bootstrap seed only):

1. combine emitter + driver fragment into one module (module id
   `std.os.process` for the seed host-bindings validation);
2. stage0 `themis-lower` lowers it; the script patches the emitter module's
   bootstrap recursion budget to 4,000,000 frames (the emitter's TIR scanners
   recurse over the input document);
3. stage0 `themis-build --lib --tir ... --host-bindings driver_bindings.json`
   builds `driver.o`;
4. clang assembles `driver_entry.s` and `driver_runtime.s` and links the
   driver executable.

The driver executable is a **bootstrap build tool**: ld64 links libSystem into
it by policy, but its allocation/file/argv work runs in the syscall-only
runtime assembly (`nm -u` shows no libSystem calls). It is not a target
artifact and does not weaken the Tier A0 target audit. Driver outputs are
byte-identical to the C-harness outputs for all supported fixtures in
`tests/selfcontained/DRIVER-RESULTS.json`.

Residual driver limits: reads TIR into a 1 MiB Themis-allocated buffer
(`drv_pow2_text(20)`), still needs stage0/clang at build time, and is not
C1/C2/C3 evidence.

## Build, emit and audit

```sh
# C-harness path (test comparison / older harness; builds emitter + C writer)
python3 scripts/run_macho_backend.py --out-dir /tmp/themis-selfhost-backend
python3 scripts/run_macho_backend.py --tir <tir.json> --exit-code 42 \
  --out-dir /tmp/themis-selfhost-backend-tir

# Themis-owned bootstrap driver (builds the driver executable + runs tests)
python3 scripts/build_backend_driver.py --out-dir /tmp/themis-backend-driver
/tmp/themis-backend-driver/themis-driver compile <source.themis> -o <out.macho>
/tmp/themis-backend-driver/themis-driver <tir.json> <out.macho>   # legacy TIR mode

# Acceptance suites
python3 tests/selfcontained/run_backend_subset.py \
  --work-dir /tmp/themis-backend-subset --write-results
python3 tests/selfcontained/run_driver_test.py \
  --work-dir /tmp/themis-driver-test --write-results
python3 tests/selfcontained/run_source_test.py \
  --work-dir /tmp/themis-source-test --write-results
```

The driver build records `driver_sha256`, emitter/fragment/bindings/entry/runtime
hashes in `build.json`. Current recorded run (working tree, 2 January 2027): driver `themis-driver`
751,328 bytes sha256
`1f45392f024da798144571ab58bbf1205b893ac2ce151881b0d48a683be869bd`, built
from emitter `c0bd2452…` and front end `af1ffc5c…`; 15 source cases (14 target
artifacts + one fail-closed record) pass clean-env compile/run, hash
determinism and independent audit (`SOURCE-RESULTS.json`). The driver build is
generated, not committed.

## Generator dependencies (honest boundary)

- The **emitter and driver source are Themis** (`macho_emit.themis`,
  `driver_fragment.themis`). The generated target contains only
  emitter-produced code, Mach-O headers/string pool and the in-process
  signature.
- The **bootstrap build** uses the stage0 seed: `themis-lower` lower +
  `themis-build --lib --tir` object + clang/ld for the driver. The older
  C-harness path also links the Rust host runtime archive into the bootstrap
  harness; the **target never uses it**.
- `macho_driver.c` only writes emitter bytes for the comparison path; the
  Themis driver replaces it as the owning path (while still being a
  stage0-built bootstrap executable).
- `themis-lower`/`themis-build`/clang are not invoked by emitted targets.

## Observed artifacts (1 January 2027, working tree)

Current TIR-mode targets are **66,560 bytes** arm64 `MH_EXECUTE` (`0xfeedfacf`,
cputype `0x0100000c`, flags `0x200085`): `__PAGEZERO`, `__TEXT` (vmsize/filesize
65536, `__text` at 0x400 size 48128, string pool at 0xC000), `__LINKEDIT`
(vmaddr 0x100010000, fileoff 65536, filesize 1024), `LC_BUILD_VERSION` 14.0,
`LC_LOAD_DYLINKER /usr/lib/dyld`, `LC_MAIN` entryoff 0x400,
`LC_CODE_SIGNATURE` dataoff 0x10000 datasize 1024; no `LC_LOAD_DYLIB`.

`tests/selfcontained/RESULTS.json` (C-harness path) and
`DRIVER-RESULTS.json` (Themis-driver path) record the same target hashes:

| Mode / fixture | Expected exit | Observed exit | stdout | sha256 |
|---|---:|---:|---|---|
| template (default message, exit 42; 16,640 B) | 42 | 42 | `themis selfhost backend\n` | `54b6982b366bb507173d7c13d698c9c01110d3a5c81f4c1ee75e57e08723c934` |
| TIR `ret 42` | 42 | 42 | empty | `647353c155905573958bbcdc1ef1103161c73a16cb9f51f407609d9c4cfce278` |
| TIR `arith` | 40 | 40 | empty | `c933f5b02ff8dc381cb9703fc8da1f778edcd122d2361430096f2c1de1194885` |
| TIR `cmp` | 42 | 42 | empty | `97914ccd73c37cef4d57c2f2871551a393f15db3b55757502fdb29e5e8909478` |
| TIR `if` | 10 | 10 | empty | `d1bee0ac930b9178b8072d343b789474ccd7b2d0576b363127535a4569f2e64d` |
| TIR `call2` | 26 | 26 | empty | `44fe4a54dbb0aa88cb3f662191cee2417fd4d49aec8ed9abfb0fba1e91ad5a90` |
| TIR `fib` | 55 | 55 | empty | `da7f60e6932f40806909cccff382d8b8fe6e84edcce4281040f277beba3dcba3` |
| TIR `negative` (`0-5`) | 251 | 251 | empty | `8d1dfcc22ab4712f027639a92d93d74e12b88dd5a552c6db1a26f0740d6a4877` |
| TIR `text_len` | 2 | 2 | empty | `b2509d1f90eeb09c7256c1f4823d385139b349d75971922bde4df6ecac0e683b` |
| TIR `hello_write` (`rt_write`) | 12 | 12 | `hello themis` | `5ad2657c7831c5c111ae504aec9a91b5e0f4f20c6dfd934aeb6b4acf9bcfa5a8` |
| TIR `text_concat` (`rt_text_concat`+`text_len`+`rt_write`) | 4 | 4 | `abcd` | `cd73e6bfe65899718376f833a6fa4c42e540a0557787f28ddbb2d070567c84fd` |
| TIR `alloc_arena` (`alloc`+`text_concat`+`rt_write`) | 4 | 4 | `abcd` | `25e0bfb329f1b27195a257497c4e286e3d491eb9a114f230c3a445b1bc3bed6e` |
| TIR `argv` (`rt_argc`+`rt_argv(1)`+`rt_write`, run with `hello-arg`) | 2 | 2 | `hello-arg` | `2c81bba8feffc7a02251828c7969f74237d5b1af212035ec051b81dd5fd8f0a7` |

`unsupported_record` fails closed: emitter returns no bytes, C harness exits 1
and writes no artifact, driver exits 1 and writes no artifact.

Every current target passes: `otool -L` empty (no `LC_LOAD_DYLIB`), `nm -u` no
symbols, `codesign --verify --strict` valid, deterministic re-emission,
tamper one byte rejected by codesign and killed by the kernel (137/-9), no
forbidden exec/spawn/system strings, and independent audit
`python3 scripts/audit-selfcontained.py audit --artifact <out> --scan-source selfhost/backend --tamper-exec --json`
(0 source findings). Template mode is still 16,640 bytes with the earlier
4-page signature; TIR mode uses 16-page signature (1024-byte blob).

## Source subset compiler and chain progress (2 January 2027)

`selfhost/selfcontained/README.md` documents the supported source subset and
limits. The driver compiles `examples/hello.themis`, `examples/add2.themis` and
the 12 subset fixtures to 66,560-byte audited targets (hashes in
`tests/selfcontained/SOURCE-RESULTS.json`). Clean-env chain progress with
`scripts/run_selfcontained_chain.py`:

- C0 -> C1 compile succeeds in a stripped environment; C1 is the hello target
  (sha256 `647353c155905573958bbcdc1ef1103161c73a16cb9f51f407609d9c4cfce278`)
  and passes the gating independent audit;
- C1 -> C2 fails with `COMPILE-FAIL` because C1 is an application, not a
  source compiler. No C1/C2/C3 fixed point is claimed. The front end/emitter
  themselves are stage0-language code (records/`match`/text slicing/recursive
  Text) outside the target backend's compiled subset, so self-compilation is
  the remaining C1 blocker.

## Next milestones (C1/C2/C3 path; not yet done)

1. **C1:** Build a self-contained Themis compiler/emitter executable with the
   new runtime—eliminate the stage0-built bootstrap driver dependency: link the
   emitter object against the syscall runtime without the host runtime, or
   port the remaining emitter Text/record features to the self-contained
   backend, and write output files via syscalls. Keep the stage0 seed allowed
   only for the first bootstrap artifact.
2. **C2/C3:** `C1` compiles the same source to `C2`; `C2` to `C3`; require
   byte-identical fixed point and a clean-environment compile/run path (no
   stage0/prebuilt driver). Record hashes and audit via
   `scripts/audit-selfcontained.py compile-run`.
3. Grow TIR subset toward the selfhost corpus and imports stage-3 per-module
   TIR 0.0.10 (`dispatch_external`, materialized declarations, imports),
   including `text_slice`, `text_byte_at`, bytes/records/enums/arrays/match
   where required, and a real allocator/free policy.
4. Do not claim R9.1-R9.3 complete before C1/C2/C3 and clean-env audit pass.
