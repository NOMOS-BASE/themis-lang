# Self-contained subset compiler and C0 bootstrap (R9 C1 milestone)

**Status:** R9 C0 seed milestone landed; **not C1/C2/C3**. The stage0-built
Themis driver now compiles a documented `.themis` source subset to standalone,
audited arm64 Mach-O targets through the CLI contract `compile <source> -o
<output>`. It does not yet compile its own source, so the chain stops at
`C1 -> C2` (recorded honestly below).

## Files

- `frontend.themis` — Themis source front end (line-oriented parser, expression
  parser, TIR JSON generator) appended to the driver module by
  `scripts/build_backend_driver.py`.
- `../backend/macho_emit.themis` — Themis emitter (TIR subset -> signed Mach-O
  with syscall-only runtime helpers).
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

## Supported source subset (`themis.selfcontained_source.v1`)

The front end is line-oriented: one statement per line, function headers on one
line, `end` on its own line.

- Module header: any `module ... do` line is ignored (module identity is not
  used by this subset compiler). Comments are `//` lines.
- Functions: `[export version 1] fn name (params) -> Type effects ... do` ...
  `end`; forward and recursive calls are supported. Parameters:
  `name: Int|Bool|Text` or `allocator name: Allocator`; `grant` parameters and
  generic/record/enum types are unsupported.
- Statements: `let [mut] name: Type = expr` (immutable binding; `mut` accepted
  syntactically, reassignment is not supported), `ret expr`. `region ... do` /
  `arena ... do` lines and their `end` are tracked as structural nesting; the
  allocator/region lifetime is flat (allocations come from the runtime mmap
  allocator), and `alloc` inside them uses that runtime allocator.
- Expressions:
  - integer literals (including unary minus before digits), `true`, `false`,
    string literals with `u{HEX}` escapes, identifiers, `(expr)`;
  - `not`, `add`, `sub`, `mul`, and one comparison `eq`/`ne`/`lt`/`le`/`gt`/`ge`;
  - `if cond then expr else expr` (expression form, yields a value through a
    join block/param);
  - calls `name(args...)`; local functions and runtime names declared as
    stub functions in the module;
  - builtins `text_len(expr)`, `text_concat(a, b[, allocator])`,
    `alloc <allocator> <Type>`;
  - reserved runtime calls (declare stubs in source): `rt_write(fd, Text)`,
    `rt_alloc(size)`, `rt_text_concat(a, b)`, `rt_argc()`, `rt_argv(i)`,
    `rt_exit(code)`.
- Values: `Int`/`Bool` as machine integers; `Text` as `{ptr,len}` via the
  emitter's string pool/runtime helpers. Normal function arguments are
  integer/allocator only; Text values flow through `text_len`/`text_concat`/
  runtime calls (runtime stub declarations may have Text parameters).
- Target semantics: process exit status is the low 8 bits of the returned
  `i64`; `themis_main` must return `Int`; `rt_write` uses Darwin write,
  `rt_alloc`/`rt_text_concat` use mmap-backed allocation, `rt_argc`/`rt_argv`
  use the startup-captured `argc`/`argv`.

### Explicitly unsupported in this milestone

`while`/loops and mutable reassignment; statement `if` with `end`; `and`/`or`;
`div`/`rem`; records, enums, arrays, tuples, `match`, `switch`, payloads;
closures/fn values; generics/traits/impls; `grant`/capabilities/effects beyond
ignored syntax; imports and cross-module resolution (`dispatch_external`);
`text_slice`/`text_byte_at`/bytes; non-ASCII string escapes beyond single-byte
`u{HEX}`; multiple statements on one line; line continuations; allocator
free/reuse. Unsupported source fails closed (compile exit 1, no artifact).

## Recorded source targets (2 January 2027)

`tests/selfcontained/run_source_test.py` compiles every fixture **twice in
stripped environments** (empty `PATH`, isolated HOME/TMPDIR), runs every
application in a stripped environment, audits all 14 target artifacts with
`scripts/audit-selfcontained.py audit --tamper-exec --scan-source
selfhost/selfcontained --json`, and records `SOURCE-RESULTS.json`.

- Driver: `themis-driver` 751,328 bytes sha256
  `1f45392f024da798144571ab58bbf1205b893ac2ce151881b0d48a683be869bd`;
  front end sha256
  `af1ffc5cd8ea84cab6175e97dfdd273c1cfaa7db8a70d76ccb76397187ba0e22`;
  emitter sha256
  `c0bd2452e2690714d35ebdfc9ccff6cd7a8741ef5c0c7c16350f27ad915b1779`.
- All 14 source targets are 66,560 B; independent audit **PASS**, 0 source
  findings; all applications match expected exit/stdout:
  `ret42` 42 `647353c1…`; `arith` 40 `a24d730b…`; `cmp` 42 `fb573742…`;
  `if` 10 `daf9417c…`; `call2` 26 `0668d4cc…`; `fib` 55 `3f4dda39…`;
  `negative` 251 `8d1dfcc2…`; `text_len` 2 `32b578ce…`; `hello_write` 12
  stdout `hello themis` `eafa4744…`; `text_concat` 4 stdout `abcd` `6ce858d3…`;
  `alloc_arena` 4 stdout `abcd` `1d30cd3f…`; `argv` 2 stdout `hello-arg`
  `536347e7…`; `examples/hello.themis` 42 `647353c1…`; `examples/add2.themis`
  42 `a9fb8375…`.
- `unsupported_record` fails closed (compile exit 1, no artifact).
- Source targets for arith/cmp/if/calls/Text/runtime differ from the TIR-mode
  hashes because the front end binds `let` names directly to SSA values instead
  of emitting `let` copy instructions (code bytes/slot layout differ, behavior
  and audit are identical); `ret42` and `negative` happen to be byte-identical.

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

1. **Self-compilable compiler source:** the compiler (front end + TIR codegen +
   Mach-O writer/signer + syscall runtime) must itself be written in a subset
   that the C0 compiler can compile. Today the driver/front end are stage0
   language code using records, `match`, `text_slice`/`text_byte_at`, recursive
   Text building and arbitrary-length Text — all outside the target backend's
   compiled subset. Either port the front end/emitter into the compiled subset
   (or extend the backend/TIR subset with records/match/text slicing/loops) so
   that the compiler source is within the language the compiler accepts.
2. **Themis source CLI without stage0/clang-built driver:** C1 must contain its
   own front end/emitter/driver and write files through its own runtime; then
   C1 compiles the compiler source to C2, C2 compiles to C3, with
   byte-identical fixed point and clean-environment audit via
   `scripts/run_selfcontained_chain.py` + `scripts/audit-selfcontained.py`.
3. **Runtime/feature growth:** allocator reuse/quota, larger TIR/source limits
   (current driver advisories: 1 MiB TIR/source buffer; 48,128 B code,
   16 KiB string pool, 500 value slots, 16 blocks/function), text slicing/
   byte access, bytes/records/enums/arrays/match, imports/TIR 0.0.10, loops and
   assignment, and syscall error handling.
4. Only claim C1/C2/C3 when the real chain reports `ok: true` with
   byte-identical C1/C2/C3 and a clean-environment audit. This milestone does
   not.
