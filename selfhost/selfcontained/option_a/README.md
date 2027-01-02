# Option A probes (Slice S1: runtime substrate)

See [`../OPTION-A.md`](../OPTION-A.md) for the plan. These probes are **not a
compiler** and make no C1/C2/C3 claim; they validate the exact target-runtime
primitives the compact compiler and the stage0-seeded C0' host bindings must
share.

| Probe | What it proves | Expected |
|-------|----------------|----------|
| `file_probe.themis` | `rt_argv`, whole-file `rt_read_file`/`rt_write_file`, Text content equality (`teq`) on a read-back | exit 42; output file `out.bin` = `hdr:` + input |
| `mem_probe.themis` | `rt_alloc`, `rt_store8` into a raw buffer, `rt_text_view`, `rt_write` stdout | exit 42; stdout `hi` |
| `mem_load_probe.themis` | `rt_store8`/`rt_load8` round trip at a non-zero offset | exit 42 |
| `text_eq_probe.themis` | Text `eq`/`ne` compare contents, not pointers/lengths (same content in distinct allocations, different content, different lengths) | exit 42 |

All probes are compiled by the stage0-seeded C0 driver in stripped
environments, compiled twice for determinism, audited by
`scripts/audit-selfcontained.py` (tamper-kill + source scan) and run in
stripped environments by `tests/selfcontained/run_option_a_test.py`.
Recorded in [`../../tests/selfcontained/OPTION-A-RESULTS.json`](../../../tests/selfcontained/OPTION-A-RESULTS.json).

Runtime primitives added by S1 (ext2 source mode only; legacy and ext1 target
bytes unchanged):

- `rt_read_file(path: Text) -> Text` (helper slot 10; whole file via mmap'd
  4 MiB buffer, empty on failure);
- `rt_write_file(path: Text, data: Text) -> Int` (helper slot 11; whole file
  O_WRONLY|O_CREAT|O_TRUNC 0644, returns bytes written);
- `rt_text_eq(a: Text, b: Text) -> Bool` (helper slot 12) and Text `eq`/`ne`
  lowering to `teq`/`tne` binops (content equality);
- `rt_load8(ptr, off) -> Int` (`ldrb`), `rt_store8(ptr, off, val) -> Int`
  (`strb`, returns val) and `rt_text_view(ptr, len) -> Text` (ptr/len view, no
  copy) are inline emitters special-cased by runtime name.

The four probes compile to 66,560-byte ext2 targets with the extended prefix
(slots 0-12: startup, write, alloc, concat, argc, argv, exit, text_byte_at,
text_slice, byte_text, read_file, write_file, text_eq; 3 zero slots to 16).

## S2: stage0-seeded C0' and minimal signed Mach-O CLI

Files:

- `compiler.themis` - Option A compiler source S (S2 skeleton): runtime stubs,
  ported SHA-256 and 16 KiB signed image builder, CLI. Built by stage0 as C0'.
- `seed_bindings.json` - closed ABI host-bindings manifest mapping S's
  `rt_argc`/`rt_argv_into`/`rt_read_file`/`rt_write_file` to the closed host
  symbols `themis_rt_process_arg_count`/`themis_rt_process_args`/
  `themis_rt_fs_read`/`themis_rt_fs_write` (Text-parameter I/O).
- `seed_runtime.c` - C0'-only host runtime for those closed symbols with
  correct Darwin open/read/write error handling (missing source -> -1).
- `seed_runtime.s` - allocator/arena/panic helpers for C0' only.
- `../../../scripts/build_option_a_compiler.py` - stage0 seed build:
  `python3 scripts/build_option_a_compiler.py --out-dir <dir>` produces
  `<dir>/option-a-compiler` (C0').
- `../../../tests/selfcontained/run_option_a_s2_test.py` - S2 tests and
  `../OPTION-A-S2-RESULTS.json` record.

CLI contract: `<C0'> compile <source> -o <output>` (argv[1]=="compile";
argv[2]=source; argv[3]=="-o"; argv[4]=output). Exit 0 on success; nonzero
with no artifact on failure. S2 reads argv and the source (non-empty required)
and emits a **fixed** 16,640 B Tier A0 signed target whose entry exits 42.
It is not yet a code generator; S3 replaces the fixed target with real
`ret <N>`/tiny-core codegen.

S2 artifacts: C0' 154,880 B sha256
`72cec2473279f1c6dc7205e4fa2688315cfe25bd1a22c2c3ef5bfdbde861fb7f`
(stage0/clang-built seed; links libSystem; non-gating audit); emitted target
`e3543a3d0dfa4bc796248fe2af21b7bb271c32fa0914aaf34f0ab8b3baec58e0`
(16,640 B; codesign strict valid; independent audit PASS, tamper killed).
`examples/hello.themis` and `tests/selfcontained/option_a/ret42.themis` compile
to exit 42; missing source, empty source and bad args exit 1 with no artifact.

C0' seed dependencies (allowed for C0' only): stage0 `themis-lower` /
`themis-build`, `/usr/bin/clang`, ld64/libSystem, `seed_runtime.c`/`.s`.
Targets emitted by C0' are Tier A0 clean (dyld + LC_MAIN + ad-hoc signature,
no LC_LOAD_DYLIB, no undefined symbols); C1/C2/C3 are not claimed until S5.
