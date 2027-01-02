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
Recorded in [`../../tests/selfcontained/OPTION-A-RESULTS.json`](../../tests/selfcontained/OPTION-A-RESULTS.json).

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
(slots 0–12: startup, write, alloc, concat, argc, argv, exit, text_byte_at,
text_slice, byte_text, read_file, write_file, text_eq; 3 zero slots to 16).
