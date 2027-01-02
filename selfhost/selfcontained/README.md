# Self-contained subset compiler and C0 bootstrap (R9 C1 milestone)

**Status:** R9 C0 extended-subset milestone landed; **not C1/C2/C3**. The
stage0-built Themis driver compiles a documented `.themis` source subset —
now including records, bitwise/div-rem operators, Text byte/slice builtins,
simple `match` forms, Text parameters/returns and more than eight arguments —
to standalone, audited arm64 Mach-O targets through `compile <source> -o
<output>`. It still does not compile its own source, so the chain stops at
`C1 -> C2` (recorded honestly below). Legacy source targets and the TIR-mode
subset remain byte-identical (an opt-in extended program mode is selected only
when extended features are used).

**Option A (compact self-compiling C1 compiler):** plan in
[`OPTION-A.md`](OPTION-A.md); Slice S1 (runtime substrate: whole-file read/
write, mutable byte buffer, Text content equality) landed with probes in
[`option_a/`](option_a/README.md) and `tests/selfcontained/run_option_a_test.py`
(4/4 pass, audited, deterministic; `OPTION-A-RESULTS.json`). Slice S2 landed:
stage0-seeded C0' (`option-a-compiler`, built by
`scripts/build_option_a_compiler.py`) and a minimal signed Mach-O CLI
(`compile <source> -o <output>`); Slice S3 added the tiny-core codegen G
(`run_option_a_s3_test.py` 17/17); Slice S4 added Text literals/text_len/
text_concat/rt_write/rt_alloc, a 1 MiB signed big layout (478 x 2048 B
function slots, 8 args, 64 KiB string pool; 16,640 B small layout preserved)
and `run_option_a_s4_test.py` 23/23 (`OPTION-A-S4-RESULTS.json`; C0'
529,408 B sha256 `2430c98e...`). Slice S5 added records (nested and Text
fields, params/returns, copy semantics), scalar and field assignment with type
tracking, `region`/`arena` body lines, and a clean exit-1 failure when C0'
compiles S (scanner recursion crash fix); `run_option_a_s5_test.py` 16/16
(`OPTION-A-S5-RESULTS.json`; C0' 814,400 B sha256 `c91e0db7...`). Slice S6
added Text content equality (`eq`/`ne`, with Text ordering failing closed),
Text params/returns ABI in local calls (including Text-typed `if` and record
fields) and bitwise builtins (`int_and`/`int_or`/`int_xor`/`int_shl`/
`int_shr`); `run_option_a_s6_test.py` 18/18 (`OPTION-A-S6-RESULTS.json`; C0'
914,144 B sha256 `b1e5a98b...`). Slice S7 added `match` lowering for
`text_byte_at`/`text_slice`/`byte_text` with inline ARM64 (optional `heap`
arg ignored), in `let` and Text-returning `if` positions;
`run_option_a_s7_test.py` 21/21 (`OPTION-A-S7-RESULTS.json`; C0' 1,013,824 B
sha256 `cbe1f0e4...`). Slice S8 added argv/fs runtime calls
(`rt_argc`/`rt_argv_into`/`rt_read_file`/`rt_write_file`; ext startup with
x19=argv and raw-syscall helpers at code offset 982,016, only for sources
using those names so prior targets stay byte-identical);
`run_option_a_s8_test.py` 20/20 (`OPTION-A-S8-RESULTS.json`; C0' 1,113,328 B
sha256 `9ac2ffd8...`). C0' compiling S still exits 1 cleanly (~0.1 s):
S helper functions with >8 parameters (`g_assign_one` 12, `g_assign_rebuild`
13) exceed the 8-arg ABI; nested field assignment, bump-heap allocation,
string escapes and self-compilation remain. S1-S8 are not a self-compiling
compiler and no C1/C2/C3 claim is made. The legacy C0 source front end now fails closed for
source inputs above 128 KiB instead of crashing on much larger combined
sources; Option A's C0' is the stage0-built compact compiler.

## Files

- `frontend.themis` — Themis source front end (line-oriented parser, typed
  expression parser with record layout table, TIR JSON generator) appended to
  the driver module by `scripts/build_backend_driver.py`.
- `../backend/macho_emit.themis` — Themis emitter (legacy TIR subset plus
  opt-in extended TIR dialect -> signed Mach-O with syscall-only runtime and a
  bump allocator).
- `../backend/driver_fragment.themis` — Themis driver CLI (`compile`,
  `compile-tir` diagnostic, legacy TIR mode) and file/argv I/O.
- `../backend/driver_runtime.s`, `driver_entry.s`, `driver_bindings.json` —
  syscall-only bootstrap runtime and bindings used by the stage0-built driver.
- `../../scripts/build_backend_driver.py` — builds the driver executable.
- `../../tests/selfcontained/run_source_test.py` — clean-env source compile/run
  tests, independent audit and chain-progress record.
- `../../tests/selfcontained/SOURCE-RESULTS.json` — recorded source test run.

## Driver CLI

```
themis-driver compile <source.themis> -o <output.macho>   # source front end
themis-driver compile-tir <source.themis> -o <file.tir>   # diagnostic TIR only
themis-driver <input.tir> <output.macho>                  # legacy TIR mode
```

`compile` reads up to 1 MiB of source, runs the Themis front end and emitter,
and writes no output on failure (exit 1). The driver executable is a
stage0/clang-built bootstrap tool; ld64 links libSystem into it by policy, but
allocation/file/argv operations run on the syscall-only runtime assembly
(`nm -u` empty). Generated targets remain Tier A0 clean (66,560 bytes, dyld +
LC_MAIN + 16-page in-process ad-hoc signature, no `LC_LOAD_DYLIB`, no undefined
symbols).

## Supported source subset (`themis.selfcontained_source.v2`)

The front end is line-oriented: one statement per line, function headers and
`record` declarations on one line, `end` on its own line.

- Module header: any `module ... do` line is ignored. Comments are `//` lines.
- Functions: `[export version 1] fn name (params) -> Type effects ... do` ...
  `end`; forward and recursive calls are supported. Parameters:
  `name: Int|Bool|Text|RecordName` or `allocator name: Allocator`; `grant`
  parameters are unsupported. Up to any practical number of parameters is
  accepted (extended ABI spills arguments 9+).
- Records: `record Name { f: Type, ... }` single-line declarations. Fields may
  be `Int`/`Bool` (8 bytes), `Text` (16 bytes `{ptr,len}`) or another record
  (8-byte pointer). Record values are immutable heap pointers; field access
  `x.f`, chained `x.a.b`, record literals `{ f: expr, ... }` in `let`, `ret`,
  call-argument and `if`/`match` branch positions (the expected type comes from
  the binding/parameter/return type), field assignment `x.f = expr` (lowered to
  field reads plus a fresh record literal, stage0-style), and copies
  `let mut y: R = x` are supported. Records are never mutated in place.
- Statements: `let [mut] name: Type = expr`, `ret expr`,
  `name = expr` (scalar rebinding), `name.field = expr` (record field
  assignment); `region ... do` / `arena ... do` lines and their `end` are
  tracked as structural nesting.
- Expressions:
  - integer literals, `true`, `false`, string literals with `u{HEX}` escapes,
    identifiers, `(expr)`, record literals `{ ... }`;
  - `not`, `add`, `sub`, `mul`, `div`, `rem`, comparisons
    `eq`/`ne`/`lt`/`le`/`gt`/`ge`, and short-circuit-free boolean `and`/`or`
    (`or` lower precedence than `and`, both lower than comparisons);
  - bitwise builtins `int_and`, `int_or`, `int_xor`, `int_shl`, `int_shr`;
  - `if cond then expr else expr` (expression form, join block/param);
  - `match scrutinee { some(x) -> expr, none -> expr }` for the observed
    `text_byte_at`/`text_slice`/`byte_text` result forms (failure sentinel:
    `-1` for a byte, `""` for text; the `some` arm may use the bound name);
  - calls `name(args...)`; local functions and runtime names declared as stub
    functions in the module; Text arguments/returns and records use the
    extended calling convention;
  - builtins `text_len(expr)`, `text_concat(a, b[, allocator])`,
    `text_slice(t, start, end[, allocator])`, `text_byte_at(t, index)`,
    `byte_text(n[, allocator])`, `alloc <allocator> <Type>`;
  - reserved runtime calls (declare stubs in source): `rt_write(fd, Text)`,
    `rt_alloc(size)`, `rt_text_concat(a, b)`, `rt_argc()`, `rt_argv(i)`,
    `rt_exit(code)`.
- Values: `Int`/`Bool` as machine integers; `Text` as `{ptr,len}`; records as
  heap pointers allocated by the bump allocator (state page at `x19`, bump
  pointer at `[x19+16]`; the extended startup mmaps 256 MiB). Text/records
  copied by `let` and branch arguments carry both words.
- Target semantics: process exit status is the low 8 bits of the returned
  `i64`; `themis_main` must return `Int`; `rt_write` uses Darwin write,
  `rt_alloc`/`rt_text_concat` use mmap-backed allocation, `rt_argc`/`rt_argv`
  use the startup-captured `argc`/`argv`.

### Opt-in extended TIR mode

Legacy source programs (and legacy TIR mode) compile exactly as before. When
source uses records, `and`/`or`, `div`/`rem`, bitwise builtins, Text
byte/slice builtins, `match`, Text parameters/returns or more than eight
arguments, the front end emits `{"ext":1,...}` and the emitter selects the
extended ABI: 12,288-byte frames, 16-byte branch parameter copy, Text
arguments passed by slot address, Text results in `x0`/`x1`, arguments 9+ in a
spill area at `[caller sp+8192]`/`[callee x29+8208]`, runtime helper slots 7–9
(`text_byte_at`, `text_slice`, `byte_text`) and the heap-initialising startup
slot 0. Record/field instructions carry front-end layout annotations (`rsize`,
`foff`, `fsz`); calls carry `atext` (`t`/`i` per argument) and `rt:1` for Text
results. The extended emitter fails closed on malformed annotations.

### Explicitly unsupported in this milestone

`while`/loops; statement `if ... end`; enums, arrays, tuples, bytes, generic
matches/switch/payloads; arbitrary `while`/assignment forms; other `match`
shapes; closures/fn values; generics/traits/impls; `grant`/capabilities/effects
beyond ignored syntax; imports and cross-module resolution; Text content
equality (`eq`/`ne` on Text currently compile as the legacy word comparison —
not content equality); non-ASCII escapes beyond single-byte `u{HEX}`; multiple
statements per line; line continuations; allocator free/reuse; TIR-mode records
(extended constructs are available through the source front end only).
Unsupported source fails closed (compile exit 1, no artifact).

## Recorded source targets (2 January 2027)

`tests/selfcontained/run_source_test.py` compiles every fixture **twice in
stripped environments** (empty `PATH`, isolated HOME/TMPDIR), runs every
application in a stripped environment, audits all 21 target artifacts with
`scripts/audit-selfcontained.py audit --tamper-exec --scan-source
selfhost/selfcontained --json`, and records `SOURCE-RESULTS.json`.

- Driver: `themis-driver` 1,372,224 bytes sha256
  `95cd0fd5aba891329d11259984f52064d031e2c5f10f8917d8bca454ad34845b`;
  front end sha256
  `64492f7f474406733d2202357a5c8d80efa4cfe9d1d2a043cd93d941d4fd984e`;
  emitter sha256
  `95ca2dfb28b11df0be7ed0e873178022cbd46cf715b2051690bd89187b80847c`.
  (The 21 source target hashes below are unchanged from the previous driver;
  the driver gained the opt-in ext2 runtime helpers for the Option A Slice S1
  probes and a 128 KiB source-input cap so oversized legacy-front-end inputs
  fail closed cleanly; see `OPTION-A.md` and `option_a/README.md`.)
- All 21 source targets are 66,560 B; independent audit **PASS**, 0 source
  findings; all applications match expected exit/stdout. Legacy targets are
  byte-identical to the previous milestone:
  `ret42` 42 `647353c1…`; `arith` 40 `a24d730b…`; `cmp` 42 `fb573742…`;
  `if` 10 `daf9417c…`; `call2` 26 `0668d4cc…`; `fib` 55 `3f4dda39…`;
  `negative` 251 `8d1dfcc2…`; `text_len` 2 `32b578ce…`; `hello_write` 12
  stdout `hello themis` `eafa4744…`; `text_concat` 4 stdout `abcd` `6ce858d3…`;
  `alloc_arena` 4 stdout `abcd` `1d30cd3f…`; `argv` 2 stdout `hello-arg`
  `536347e7…`; `examples/hello.themis` 42 `647353c1…`; `examples/add2.themis`
  42 `a9fb8375…`.
- New extended targets (`ext` mode): `bitwise` 42
  `fa5e2ade81011f18cf859a16fb090e5703513d2a49aba3ae4d738a557c832c2e`;
  `divrem` 42 `156df064189dc8c17ade6bfeb4902dcad4923ea2ad589e19871693920cbb380a`;
  `text_bytes` 42 stdout `hi bc!`
  `cbdfb58cc5f98e5a6abbb4cb1399ab515a8164d8538c4503b9d36c5675a43eb0`;
  `text_abi` 42 stdout `ok!`
  `0dc931960085da98b20a56053109674a7ed457c6cd4f11bfd01feb5d878a5957`;
  `records` 42 `2f392730c9225b39ad8961b40797d5fd5229117e896d3a584920849c776b0f68`;
  `records_text` 42 stdout `ok!`
  `3b563361173013b5538e0434d662399d8e66ab7821f674e96d617fc8517af09c`;
  `records_rec` 42 `8e902fde4442adb89d4c7727a81c42273e7fd5c36ddf194140bdaedbe091b28f`.
- `unsupported_while` fails closed (compile exit 1, no artifact). The legacy
  `unsupported_record` fixture is still unsupported in TIR mode
  (`run_backend_subset.py`/`run_driver_test.py`) but records are supported in
  source mode.
- Source targets for arith/cmp/if/calls/Text/runtime differ from TIR-mode
  hashes because the front end binds `let` names directly to SSA values instead
  of emitting `let` copy instructions (code bytes/slot layout differ; behavior
  and audit are identical); `ret42` and `negative` are byte-identical.

## Compiler-size limits of the current backend

These are measured against the current compiler source and drive the next C1
slice:

- 48,128 B code area with a fixed 384 B slot per block and 16 slots reserved
  per function → at most **6 functions** per target and **16 blocks per
  function**; **384 B per basic block**. The compiler source has **377
  functions**, **2,631 blocks**, **46 blocks in one function**, **14 record
  declarations** and **max 14 parameters**, with 3,130,876 B of stage0 TIR
  (`themis-lower --json` on the current 179,320 B combined source; independently
  reproduced by the audit stream). An earlier pre-records snapshot measured
  fewer functions/blocks; these are the current-source figures.
- Value slots: 500 x 16 B per frame (`x19+` state page plus 12 KiB frame).
- Input buffer: 1 MiB source or TIR; string pool 16 KiB; no allocator free or
  reuse (records/interned Text use the bump allocator and are never reclaimed).
- Source inputs above 128 KiB fail closed in the legacy C0 driver's source
  front end (exit 1, no artifact); the current combined driver source is
  179,320 B, so `compile-tir` on it now exits 1 cleanly instead of the
  previous SIGSEGV. Option A's C0' is the stage0-built compact compiler rather
  than this driver.
- Front end/emitter string building is repeated `text_concat` (quadratic) and
  the bootstrap driver's `text_concat`/`rt_alloc` use mmap per result; compiling
  the compiler source at this size is not yet practical without buffer-based
  building and a bump allocator for Text concatenation.

## Clean-env chain progress (honest)

`python3 scripts/run_selfcontained_chain.py run --c0 <driver> --source
examples/hello.themis --fixture examples/hello.themis` records:

- **C0 is a transitional bootstrap tool:** its own audit is non-gating and
  fails (libSystem linked into the driver by ld64 policy; 1 forbidden dylib +
  embedded tool strings; `nm -u` empty; codesign valid). C0 is not claimed as
  Tier A0.
- **C0 -> C1 compiles in a stripped environment and passes:** C1 is the hello
  target, 66,560 B sha256
  `647353c155905573958bbcdc1ef1103161c73a16cb9f51f407609d9c4cfce278`; its
  independent target audit passes (gating).
- **C1 -> C2 fails (`COMPILE-FAIL`):** C1 is the hello application, not a
  compiler; it cannot compile a source file. Therefore `C1 == C2 == C3` is not
  reached and **no C1/C2/C3 claim is made**.

### What remains for C1/C2/C3

1. **Front end still rejects the compiler source.** Running
   `compile-tir` over the combined compiler source (emitter + front end +
   driver fragment, 179,320 B) exits 1 with no TIR; so the front end does not
   yet accept everything that source uses (constructs or parsing limits). Next
   slice: add failure-position diagnostics and close the first unsupported
   construct(s); expect a short list, then iterate.
2. **Backend capacity/layout.** The compiler source needs dynamic/variable-size
   code layout (no fixed 384 B slot per block, no 16 slots per function), a
   larger code region (the stage0 TIR alone is ~1.6 MB), more than 16 blocks
   per function, a larger value-slot budget and an input buffer above 1 MiB.
   The current fixed layout caps targets at 6 functions and is the immediate
   blocker after the front end accepts the source.
3. **Text content semantics.** `eq`/`ne` on `Text` currently compile as the
   legacy word compare (pointer identity), not content equality; the compiler
   source compares Text extensively (names, keys, syntax). A runtime
   content-compare helper and front-end/backend lowering are required.
4. **Target runtime I/O and entry.** Compiled targets provide only
   write/exit/mmap/concat/argc/argv helpers. The compiler's `drv_argc`,
   `drv_argv_into`, `drv_read_into`, `drv_write_file` are placeholders bound
   only in the bootstrap driver; C1 needs syscall-only open/read/write/close
   helpers in the target runtime, a `themis_main` entry shim (the combined
   driver source defines `driver_main`, not `themis_main`), and argv-into-buffer
   support.
5. **Performance/memory of self-compilation.** Buffer-based TIR/code building
   (or a bump allocator for Text concat) is needed before compiling a 167 KB
   source (~1.6 MB TIR) is practical; the current emitter copies whole
   accumulated code strings per instruction and the bootstrap runtime mmaps per
   allocation.
6. **Match/other syntax.** The front end supports only the observed
   `some(x) -> x` / `none -> const` forms around the three Text builtins; any
   other compiler-source `match`, Option use or `and`/`or`/record corner case
   found by the diagnostic scan must be added.
7. Only claim C1/C2/C3 when the real chain reports `ok: true` with
   byte-identical C1/C2/C3 and a clean-environment audit. This milestone does
   not.
