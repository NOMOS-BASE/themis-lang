# Selfhost native backend prototype (Mach-O spike)

This directory contains the first S2/S3 self-contained backend spike: a
Themis-authored emitter that produces a standalone arm64 macOS Mach-O executable
with **no LLVM, clang, C launcher, host runtime, stage0 or libSystem dependency
in the generated artifact**. The generated program uses only raw Darwin
`write`/`exit` syscalls and the unavoidable OS loader `/usr/lib/dyld`.

## Files

- `macho_emit.themis` — Themis emitter (`module selfhost.backend.macho`, export
  `emit_program(exit_code: Int, message: Text, allocator heap: Allocator) -> Text`).
  It builds the Mach-O header, segments, `LC_BUILD_VERSION`,
  `LC_LOAD_DYLINKER`, `LC_MAIN`, `LC_SEGMENT_64 __LINKEDIT`,
  `LC_CODE_SIGNATURE`, the ARM64 code bytes, an in-process SHA-256, the
  CodeDirectory (v2.0.4, ad-hoc `CS_ADHOC`) and SuperBlob, and returns the
  signed bytes. `sha_test` is a diagnostic export for the SHA-256 routine.
- `macho_driver.c` — bootstrap seed harness only; it writes the bytes returned
  by the emitter to a path. It performs no code generation or signing and is
  not used by the generated executable at runtime.
- `../../scripts/run_macho_backend.py` — builds the emitter/harness in a
  temporary directory, emits the target, runs the independent audit and a
  tamper check, and prints/records the artifact hash.

Generated binaries are not committed.

## Build, emit and audit

```sh
python3 scripts/run_macho_backend.py --out-dir /tmp/themis-selfhost-backend
```

The runner writes:

- `/tmp/themis-selfhost-backend/macho_emit` — seed harness + Themis emitter
  (bootstrap build only; not a runtime dependency of the target);
- `/tmp/themis-selfhost-backend/out.macho` — the signed target;
- `/tmp/themis-selfhost-backend/audit.json` — audit record.

Emitter CLI modes:

- `macho_emit <out.macho> [message] [exit-code]` — template mode (default
  message `themis selfhost backend\n`, exit code 42);
- `macho_emit --tir <tir.json> <out.macho>` — ingest a stage0 TIR document for
  the current subset (`themis_main() -> Int` returning an `i64` constant) and
  emit the Mach-O whose entry returns that constant. The TIR parser and code
  emission are in Themis; stage0 is used only to produce the TIR input in the
  test.

`python3 scripts/run_macho_backend.py --tir <tir.json> --out-dir <dir>` audits
the TIR mode. Observed TIR-mode artifacts: `ret 42` -> 16,640 bytes, sha256
`833e293dd40aaa79cd79aead66736be888e7ec2d35f7e5f20b4db50eef2bee11`; `ret 7` ->
sha256 `99e12e3fd9bbb0e41ed7bfb7df298f51e6a8e956c71cd95556d4e860163e99e6`.
It is still not a general source compiler; a basic syscall-only runtime
(allocator/Text) and broader TIR selection are the next milestones.

Audit commands (also run by the runner):

```sh
otool -L <out.macho>                  # empty: no LC_LOAD_DYLIB
nm -u <out.macho>                     # no undefined symbols
codesign --verify --strict --verbose <out.macho>
otool -l <out.macho>                  # load-command shape
<out.macho>                           # prints message, exits 42
```

## Observed PoC (1 January 2027)

- Artifact: 16,640 bytes, sha256
  `54b6982b366bb507173d7c13d698c9c01110d3a5c81f4c1ee75e57e08723c934`
  (message `themis selfhost backend\n`, exit 42; deterministic across two
  emissions).
- Shape: arm64 `MH_EXECUTE` (`0xfeedfacf`, cputype `0x0100000c`), flags
  `0x200085`; `__PAGEZERO`, `__TEXT` (one `__text` section, code at file offset
  `0x400`), `__LINKEDIT` (fileoff `0x4000`, filesize 256, vmsize `0x4000`);
  `LC_BUILD_VERSION` 14.0; `LC_LOAD_DYLINKER` `/usr/lib/dyld`;
  `LC_MAIN` entryoff `0x400`; `LC_CODE_SIGNATURE` dataoff `0x4000`, datasize 256;
  no `LC_LOAD_DYLIB`.
- `codesign --verify --strict` passes; tampering one code byte makes codesign
  reject and the kernel kill the process (exit 137). A static `LC_UNIXTHREAD`
  image is rejected by this arm64 macOS (SIGKILL 137), so dyld + `LC_MAIN` is
  required; `/usr/lib/dyld` is treated as the unavoidable OS loader.
- The code signature is emitted entirely in Themis: SHA-256 page hashes over
  `[0, 0x4000)` (four 4096-byte pages), CodeDirectory v2.0.4 with
  `CS_ADHOC`, identifier `themis_out`, SuperBlob `0xfade0cc0`; no `codesign`
  invocation is used by the emitter/runner audit path.

## Next milestones

1. TIR constant-return ingestion is implemented (`emit_tir_program`); next add
   arithmetic/control-flow selection, then allocator/Text runtime intrinsics.
2. Grow the emitted runtime with direct syscalls: allocator/arena basics, Text
   storage and length/index/slice/concat, then a basic subset of the TIR.
3. Keep the target generator independent of LLVM/clang/C/host-runtime; the
   bootstrap seed is only used to build the emitter until the Themis backend
   can build itself. Coordinate with `docs/design/self-contained-compiler.md`
   and [selfhost-self-contained-backend-plan.md](../../docs/design/selfhost-self-contained-backend-plan.md).
