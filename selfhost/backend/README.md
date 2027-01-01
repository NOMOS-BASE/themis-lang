# Selfhost native backend prototype (Mach-O spike)

This directory contains the first S2/S3 self-contained backend spike: a
Themis-authored emitter that produces a standalone arm64 macOS Mach-O executable
with **no LLVM, clang, C launcher, host runtime, stage0 or libSystem dependency
in the generated artifact**. The generated program uses only raw Darwin
syscalls and the unavoidable OS loader `/usr/lib/dyld`.

**Status:** prototype implemented with honest limits; this is not yet a
self-contained compiler. There is no Themis source→Mach-O driver, no
allocator/Text runtime, no `C1 -> C2 -> C3` fixed point and no clean-environment
compile path yet. R9.1-R9.3 are in progress, not complete.

## Files

- `macho_emit.themis` — Themis emitter (`module selfhost.backend.macho`),
  exports:
  - `emit_program(exit_code: Int, message: Text, allocator heap: Allocator) -> Text`
    (template mode: emits a target that writes `message` with Darwin `write`
    and exits with `exit_code`);
  - `emit_tir_program(tir: Text, allocator heap: Allocator) -> Text` (TIR
    subset mode; see below).
  It builds the Mach-O header, segments, `LC_BUILD_VERSION`,
  `LC_LOAD_DYLINKER`, `LC_MAIN`, `LC_SEGMENT_64 __LINKEDIT`,
  `LC_CODE_SIGNATURE`, the ARM64 code bytes, an in-process SHA-256, the
  CodeDirectory (v2.0.4, ad-hoc `CS_ADHOC`) and SuperBlob, and returns the
  signed bytes. `sha_test` is a diagnostic export for the SHA-256 routine.
- `macho_driver.c` — bootstrap seed harness only; it reads/writes files and
  writes the bytes returned by the emitter to a path. It performs no code
  generation or signing and is not used by the generated executable at runtime.
- `../../scripts/run_macho_backend.py` — builds the emitter/harness in a
  temporary directory, emits the target, runs the audit suite, the independent
  R9 toolkit and a tamper check, and prints/records the artifact hash.
- `../../tests/selfcontained/` — subset fixtures, manifest and
  `run_backend_subset.py` (7 supported TIR cases + 1 fail-closed unsupported
  case + template mode + independent audit).

Generated binaries are not committed.

## TIR subset (current)

The emitter parses a stage0 canonical TIR 0.0.9 document (`themis-lower --json`)
for `themis_main() -> Int` and emits a standalone executable whose process exit
status is the low 8 bits of the returned `i64` (values outside 0..255 are
reduced modulo 256).

Supported TIR:

- instructions: `const` (i64 and bool), `let`, `binop` `add`/`sub`/`mul` and
  comparisons `eq`/`ne`/`lt`/`le`/`gt`/`ge`, `unary` `not`, local `call`
  (up to 8 arguments, including recursive calls);
- terminators: `return`, `br`, `cond_br` with block arguments and block
  parameters;
- functions: single region, entry block `b0`, block ids increasing, ≤16 blocks
  per function, ≤384 bytes of code per block, ≤15,360 bytes of code total,
  value ids ≤500;
- code layout is fixed-slot: startup slot 0, function `fN` block `bK` at slot
  `1 + N*16 + K`, 384 bytes per slot; calls/branches are PC-relative (`bl`/`b`/
  `cbz`) so targets run under `MH_PIE`/ASLR; functions reserve a 4096-byte
  stack frame for value slots. Frame size allows value ids up to 500;
- startup slot calls `themis_main` with `bl`, then exit syscall (`x16=1`).
  TIR mode has no output yet; template mode uses raw Darwin `write`/`exit`.

Not supported (fails closed: `tir_image_code` returns `ok=false`, emitter
returns empty Text, harness exits 1 and writes no artifact): Text/bytes,
allocator/arena, `alloc`/`store`/`load`, records/enums/arrays/tuples/match/
`switch`, imports and host/external calls, conversions/effects/checks beyond
plain integer ops, `themis_main` signatures other than `() -> Int`, non-`b0`
entry blocks, and any TIR outside the limits above. The parser assumes TIR
canonical key ordering/`fN`/`bK`/`vN` ids for this subset.

## Build, emit and audit

```sh
python3 scripts/run_macho_backend.py --out-dir /tmp/themis-selfhost-backend
python3 scripts/run_macho_backend.py --tir <tir.json> --exit-code 42 \
  --out-dir /tmp/themis-selfhost-backend-tir
python3 tests/selfcontained/run_backend_subset.py \
  --work-dir /tmp/themis-backend-subset --write-results
```

The runner writes:

- `/tmp/themis-selfhost-backend/macho_emit` — seed harness + Themis emitter
  (bootstrap build only; not a runtime dependency of the target);
- `/tmp/themis-selfhost-backend/out.macho` — the signed target;
- `/tmp/themis-selfhost-backend/audit.json` — audit record (including
  `independent_audit`).

Emitter CLI modes:

- `macho_emit <out.macho> [message] [exit-code]` — template mode (default
  message `themis selfhost backend\n`, exit code 42);
- `macho_emit --tir <tir.json> <out.macho>` — ingest a stage0 TIR document for
  the supported subset and emit the target.

## Generator dependencies (honest boundary)

- The **emitter is Themis source** (`selfhost/backend/macho_emit.themis`). The
  generated target contains only emitter-produced code, Mach-O headers, strings
  and the in-process signature.
- The **bootstrap build** of the emitter currently uses the stage0 seed:
  `themis-lower` lowers the emitter to TIR, the runner patches the emitter
  module's own recursion budget to 4,000,000 frames (the TIR scanners recurse
  over the input document; this affects only building the emitter library, not
  the emitted target), `themis-build --lib --tir` compiles it with the seed
  backend, and clang links the bootstrap C writer + emitter object + Rust host
  runtime archive. The host runtime and C writer are **not** required by the
  generated executable.
- The **C harness** (`macho_driver.c`) only reads the TIR file and writes the
  emitter's returned bytes; it is a bootstrap seed and is not counted as the
  final Themis-driven driver. No Themis CLI that reads source/TIR and writes an
  output file exists yet (C1 blocker).
- `themis-lower` is used only to produce test TIR inputs; the emitter does not
  invoke stage0, LLVM, clang, linker, codesign, or the host runtime.

## Observed artifacts (1 January 2027, working tree at `d70d32e`)

All targets are 16,640-byte arm64 `MH_EXECUTE` (`0xfeedfacf`, cputype
`0x0100000c`, flags `0x200085`): `__PAGEZERO`, `__TEXT` (one `__text` section
at file offset `0x400`), `__LINKEDIT` (fileoff `0x4000`, filesize 256, vmsize
`0x4000`); `LC_BUILD_VERSION` 14.0; `LC_LOAD_DYLINKER` `/usr/lib/dyld`;
`LC_MAIN` entryoff `0x400`; `LC_CODE_SIGNATURE` dataoff `0x4000`, datasize 256;
no `LC_LOAD_DYLIB`.

`tests/selfcontained/RESULTS.json` records the current run:

| Mode / fixture | Expected exit | Observed exit | sha256 |
|---|---:|---:|---|
| template (default message, exit 42) | 42 | 42 | `54b6982b366bb507173d7c13d698c9c01110d3a5c81f4c1ee75e57e08723c934` |
| TIR `ret 42` | 42 | 42 | `1510157bac5118d37c029a25a35e5d2bf1d8ec292094aa40320c17f67e388fc0` |
| TIR `arith` (`6*7-2`) | 40 | 40 | `126d0ab7da8dd46e522e2fc52b5a432784807a47a3b5562de40e4e7a2e980069` |
| TIR `cmp` (bool/not, returns 42) | 42 | 42 | `e864f73d470e61766fbe421e6e05621f8267eb26d25ec95fc7a0379de1276285` |
| TIR `if` (`5 gt 3 ? 5*2 : 5-10`) | 10 | 10 | `9d879692ae28e0629a65351d244d199f7e7b9746beeaeca0c830c8e172d6b189` |
| TIR `call2` (`sum2(20, fact(3))`) | 26 | 26 | `9f35c0a539477405963666aba95bf83aac84dfb4317377c1232d314d1a11bd15` |
| TIR `fib` (`fib(10)`) | 55 | 55 | `9d005b0e44db2b3559164ded67535dad8c5415abf33a8af42c976b97b09b4c9b` |
| TIR negative (`0-5`) | 251 | 251 | `f3e8bf7429362f15f9b2e79810231fddec481908b638552063b2f316a5d6bd1a` |

Other observed TIR-mode hashes: `ret 7` -> 16,640 bytes, sha256
`51d3bbed10d6fdade6582f3ffa664888ca99caf485b3d16d5b1daee33c0e9403`, exit 7.
Template mode with `<message>` and exit 7 (the subset suite's template case)
has sha256 `63b79cc28cfea22e7d4af2ee9e789f64d11af054085c66e7df240a6b6d0c2584`
(stdout `themis selfhost backend\n`).

Every current artifact passes:

- `otool -L` empty (no `LC_LOAD_DYLIB`); `nm -u` reports no symbols;
- `codesign --verify --strict --verbose` valid; tampering one code byte makes
  codesign reject and the kernel kill the process (exit 137/`-9`);
- deterministic re-emission (byte-identical);
- no forbidden exec/spawn/system strings;
- the independent toolkit:
  `python3 scripts/audit-selfcontained.py audit --artifact <out.macho> --scan-source selfhost/backend --tamper-exec --json`
  (target and source scan pass; 0 source findings; see `tests/selfcontained/RESULTS.json`
  for the 8-artifact run including template, plus the fail-closed unsupported
  Text case which writes no artifact).

The code signature is emitted entirely in Themis: SHA-256 page hashes over
`[0, 0x4000)` (four 4096-byte pages), CodeDirectory v2.0.4 with `CS_ADHOC`,
identifier `themis_out`, SuperBlob `0xfade0cc0`; no `codesign` invocation is
used by the emitter. A static `LC_UNIXTHREAD` image is rejected by this arm64
macOS (SIGKILL 137), so dyld + `LC_MAIN` is required; `/usr/lib/dyld` is treated
as the unavoidable OS loader.

## Next milestones (not yet done)

1. Grow the syscall-only runtime core: allocator/arena, Text storage and
   length/index/slice/concat, write/print, and startup/argv, with TIR
   instructions for alloc/Text and host/external calls mapped to the Themis
   runtime.
2. Build a Themis-driver source→TIR→Mach-O path that writes the output file
   itself (the C seed harness becomes unnecessary for the released compiler),
   then establish `C1 -> C2 -> C3` and a clean-environment compile path.
3. Extend TIR selection to the broader selfhost corpus and the imports stage-3
   per-module TIR 0.0.10 contract (materialized local declarations,
   `dispatch_external`, imports). Coordinate with
   [self-contained-compiler.md](../../docs/design/self-contained-compiler.md)
   and [selfhost-self-contained-backend-plan.md](../../docs/design/selfhost-self-contained-backend-plan.md).
4. Do not claim R9.1-R9.3 complete before C1/C2/C3 and the independent audit
   pass in a clean environment.
