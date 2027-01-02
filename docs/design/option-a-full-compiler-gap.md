# Option A C1 vs the rich self-hosted compiler: gap analysis and S32-S36 roadmap

**Status:** Static analysis and planning record. No product code, test or
specification change is made by this note. No heavy build was run for this
analysis: no C0'/C1 compile of Option A source or of `selfhost/compiler.themis`,
no cargo or clang build, and no selfhost corpus run. All failure statements are
derived from source inspection and existing recorded results; they are not a
failed-compile transcript.
**Date:** 2 January 2027
**Baseline:** HEAD `d8a78702` (S30) plus the validated S31 working-tree state
for `selfhost/selfcontained/option_a/compiler.themis` (S31 was not yet committed
when this note was written; its validated runner recorded 34 cases, 0
failures). `selfhost/compiler.themis` is unchanged at SHA-256
`145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`.
**Scope:** What blocks Option A C1 (the self-contained A-0 subset compiler) from
compiling the rich `selfhost/compiler.themis`, and what still separates either
compiler from a full self-hosted/self-contained Themis compiler.

## 1. Bottom line

1. **The rich compiler is almost A-0-syntax-compatible.** It has no statement
   `if`, no loops, no enums/traits/imports, no multiple statements per line and
   no trailing comments; its 4 real `match` forms are exactly the three
   A-0-supported matchers; all 70 record literals use declaration field order;
   the only non-local call names are `text_len`, `text_concat`, `text_byte_at`,
   `text_slice`, `byte_text` (the last three only in supported `match` forms).
   So the blockers are mostly **limits, ABI, entry and runtime**, not a missing
   general-purpose parser feature.
2. **Hard blockers found:** 860 function declarations vs `maxf = 280` (wide) or
   `478` (big); 14 functions with more than 8 parameters and 67 real call sites
   with 9-12 arguments vs the 8-register user ABI; no `themis_main` entry and no
   export/dispatch mechanism; the five `rt_output_append_raw` calls are
   host-bound stubs that A-0 would compile as silent no-ops; and the 16 KiB
   per-function slot is likely exceeded by the largest rich functions.
3. **Not blockers:** the string pool (16,019 B decoded unique, well under
   65,536 B), record field count/size (42 fields, 528 B for `mstate`), source
   input size (404,716 B under the 1 MiB `ibuf`), record literal order,
   `and`/`or` evaluation order (stage0 also lowers both operands eagerly), and
   `export version 1 fn` syntax (A-0 already accepts it in `g_is_header`).
4. **Compiling the rich compiler is necessary but not sufficient.** The rich
   compiler emits canonical TIR JSON; it has no native backend. A
   stage0/LLVM-free release needs either (a) Option A to accept full V1 source
   and emit native directly, or (b) a self-contained TIR-to-native backend and
   runtime plus the full V1 front end/checker/imports/stdlib that the rich
   compiler still lacks. The rich compiler today is an SB-0.1 + R1-R6 subset
   compiler, not a full V1 compiler.
5. **Recommended order (S32-S36):** (S32) 12-register user ABI plus a second
   large-target geometry tier and memory work; (S33) standalone entry, syscall
   output sinks, and compiling the rich source to a native TIR-emitting
   compiler; (S34) self-contained TIR-to-native backend/runtime; (S35) full V1
   front end/checker plus imports/modules/stdlib; (S36) clean-environment fixed
   point, release gate and independent audit. S32 and S33 are enabling; S34 is
   the first slice that removes stage0/LLVM from the compile path; S35 is the
   long pole for "full V1".

## 2. Rich compiler profile (measured statically)

| Property | Value | Evidence |
|---|---|---|
| Source size | 404,716 B, 6,242 lines, SHA-256 `145363b0...` | `wc`, `selfhost/compiler.themis` |
| Function declarations | **860 total** = 858 `fn` + 2 `export version 1 fn` | header scan; docs say "858 functions, 2 exports" |
| Exports | `check_program` (2 params) at line 5132; `compile_program` (7 params) at line 6228 | `selfhost/compiler.themis` |
| Records | 4: `pstate` 3, `estate` 15, `mstate` **42**, `st` 3 fields | lines 9-12 |
| Parameter counts (total, incl. `allocator heap`) | max 12; >8: 14 functions; 8: 8 functions; 7: 35; 6: 32; 5: 57; 4: 110; 3: 147; 2: 258; 1: 199; 0: 2 | header scan |
| String literals | 3,818 occurrences, 830 unique raw, 2,720 `u{22}`, no malformed `u{...}`, all source ASCII | literal scan |
| Spec-decoded unique pool | 16,019 B (26,486 B with no dedup); S30-style pool 22,899 B | DR-LDS-O03 decode |
| Largest source functions | `parse_fn` 5,259 B/80 lines; `emit_option_match_body` 4,078 B/64 lines; `parse_param_main` 2,816 B/32 lines; `ck_let` 1,982 B; `ck66_tunify_struct` 1,896 B in 3 lines | body scan |
| Very long lines | 60 functions contain a >500-char line; 5 have a >1,300-char single line; max 1,742 chars | body scan |
| TIR path | emits canonical TIR 0.0.9; stage0/LLVM builds it. Recorded TIR 26,397,790 B, object 15,025,832 B | `selfhost/compiler.themis` header; `docs/design/selfhost-full-language-coverage.md` lines 756-767 |

## 3. What already fits A-0 (non-gaps)

- **Statement grammar.** Every body line is `let [mut] ...: T = expr`,
  `ret expr`, `region rb alloc heap do`, `end`, or a scalar assignment; 0
  statement `if`, 0 statement `match`, 0 `while`/`for`/`loop`, 0 lines with
  `;` outside strings. A-0's `g_fn_lines` handles exactly this
  (`selfhost/selfcontained/option_a/compiler.themis` at HEAD, line 2067).
- **Expressions.** `if/then/else` expressions (892 `if`), `ret if` (420),
  `not`/`and`/`or`, arithmetic/comparisons, Text `eq`/`ne`, `let mut` (314),
  scalar assignment (816), record read chains (`s.m.err`, `s.p.heap`), record
  literal as let/call argument/return. No nested field assignment and no field
  assignment at all (0); the only assignments are scalar `s = ...`.
- **Match.** 4 real forms: `match text_byte_at(s, i) { some(b) -> b, none -> 0 }`
  (line 16), `match text_slice(t, a, b, heap) { some(x) -> x, none -> "" }`
  (line 35), `match byte_text(34, heap)` (line 147), `match byte_text(v, heap)`
  (line 476). All are arities accepted by A-0 `g_match_scrut`.
- **Builtins.** Calls outside local functions are only `text_len` (388),
  `text_concat` (68), and the three match-only matchers; `int_text`,
  `hex_digit_text`, `digit_text`, `nat_text`, `env_bind`, `env_lookup`,
  `rt_output_*` are locally defined. `text_concat` calls pass an ignored
  `heap` third argument, which A-0 accepts (`ap.n ge 2`).
- **Records.** 70 record-literal sites: 36 `st_m`, 18 `st_e`, 1 `st_p`, 9 typed
  lets, 6 `ret { p: ..., e: ..., m: ... }`. All field lists match declaration
  order. `mstate` is 42 fields = 24 Text (384 B) + 18 Int (144 B) = 528 B,
  inside A-0's 12-bit scaled-by-8 field offset range (max 32,760 B).
- **`export version 1 fn`.** A-0 `g_is_header` (HEAD line 594) accepts
  `export ... fn` headers; this is not a syntax gap, only an ABI/semantics gap
  (section 6.3).
- **Boolean operators.** A-0 evaluates both `and`/`or` operands; stage0's
  `BinOp` lowering also lowers both operands before `binop`
  (`compiler/crates/tir-lower/src/lower.rs:604-628`), so rich-source tests were
  written under eager semantics. This is not a rich-source blocker.

## 4. Ranked gap matrix

| Rank | Blocker | Evidence | Effort / risk | Slice |
|---|---|---|---|---|
| 1 | Function count 860 > `maxf` 280/478; fixed wide geometry and image constants; memory at 3x target | section 6.1; `g_compile_source` HEAD 2237-2242; `emit_image_wide` 1122-1165 | L / high (RSS, bootstrap geometry) | S32 |
| 2 | 14 functions with 9-12 params; 67 call sites with 9-12 args vs 8-register ABI | section 6.2; `g_args` maxk=8 (HEAD 1931); prologue stores x0-x7 | M / medium | S32 |
| 3 | No `themis_main`; exports only syntactic; no export table/symbols; C launcher/C ABI is the stage0 path | section 6.3; `g_prescan_add` mainfid; `launcher.c` extern symbols | M / medium | S33 |
| 4 | Output sinks are host-bound stubs; A-0 compiles them as silent no-ops; no syscall open/append/close helpers | section 6.3; rich lines 93-101 and 5 calls; A-0 g_call whitelist | M / medium | S33 |
| 5 | Per-function 16 KiB slot likely exceeded by `parse_fn`, `emit_option_match_body`, `parse_param_main`; dense single-line functions at risk | section 6.6; S21 measurement `g_match_branch` 24,008 B from 3,688 B source | M-L / high (needs measurement) | S32/S33 |
| 6 | Escapes were non-conformant in S30; S31 fixes them | section 6.4; DR-LDS-O03; rich strings rely on no-backslash rule; S31 working tree 34/34 | already in progress | S31 |
| 7 | Memory/RSS at 14-28 MB targets; C0' 2.755 GB at 4.77 MB already over nominal 2560 MiB cap; C1 1.24 GB | section 6.1; OPTION-A.md section 33 | L / high | S32 |
| 8 | Rich compiler is SB-0.1 + R1-R6, not full V1: no imports/real modules, no stdlib, incomplete full checker/coverage | section 6.7; `docs/design/selfhost-bootstrap.md` section 1, 9.4; module-import-resolution stage 5 future | XL / very high (long pole) | S35 |
| 9 | Rich compiler emits TIR; no self-contained TIR-to-native backend/runtime; stage0/LLVM/C launcher/host runtime are external | section 6.7; `self-contained-compiler.md`; R9 status | XL / very high | S34 |
| 10 | Clean-VM/clean-env fixed point, TCB revision, independent audit, release evidence | `self-contained-compiler.md` R9.3-R9.7; OPTION-A candidate status | L / high | S36 |
| - | String pool 64 KiB | 16,019 B decoded unique; fits | none | - |
| - | Record fields / order / size | 42 fields, 528 B; all literals ordered | none | - |
| - | Source input 1 MiB | 404,716 B fits in 1,048,576 B `ibuf`; 2.6x headroom | none for rich source | - |

## 5. Detail: function count, geometry and memory

### 5.1 Selection logic (HEAD `g_compile_source`, lines 2237-2242)

`ext` is true only if the source text contains one of `rt_argc`,
`rt_argv_into`, `rt_read_file`, `rt_write_file`. The rich source contains none
of those (it has `rt_output_*`), so currently `ext = false`,
`widestride = false`, `big = true` (because `hasrt`/`hasrec` are true), and the
selected limits are `stride = 2048`, `maxf = 478`, `hbase = 980,992`, big
geometry target 1,064,960 B. With a new driver wrapper using the four I/O
names, `ext` becomes true and `widestride = (count > 250)` selects
`stride = 16384`, `maxf = 280`, `hbase = 4,587,536`. Either way 860 functions
fail `ft.count le maxf`; the big target is also far too small.

### 5.2 Current wide geometry and the scale formula

Current wide values (S30; unchanged by the S31 working-tree diff):

- `maxf = 280`, `stride = 16384`, `hbase = 4,587,536 = 16 + maxf*stride`.
- Code region passed to `emit_image_wide` is `1024 + hbase + 1024 =
  4,589,584`; `hbase` is the helper base (raw function bytes = `16 + count*stride`).
- `__TEXT` = 4,718,592 B; 1,152 SHA-256 pages; `__LINKEDIT` 49,152 B;
  CodeDirectory 36,963 B = 99 + 1,152*32; SuperBlob 36,983 B = 20 + CD;
  signature 49,152 B; target 4,767,744 B.
- Pool is at absolute `1024 + hbase + 2048` and is capped at 65,536 B.

For `N` functions at stride `S`, with the same layout:

```text
hbase        = 16 + N*S                       (helper base; N = maxf)
code_region  = 1024 + hbase + 1024            (function area + helper block)
__TEXT       = round_up_64KiB(code_region + 65,536)
pages        = __TEXT / 4096
CD           = 99 + 32*pages
SB           = 20 + CD
sig          = round_up_16KiB(SB)
target       = __TEXT + sig
__LINKEDIT   = vmaddr 4,294,967,296 + __TEXT, vmsize/filesize = sig (multiple of 0x4000)
```

For `N = 860`, stride 16,384:

```text
hbase = 14,090,256; code_region = 14,092,304
__TEXT = round_up_64KiB(14,157,840) = 14,221,312
pages = 3,472; CD = 111,203; SB = 111,223; sig = 114,688
target = 14,336,000 B (about 3.0x the current 4,767,744 B)
```

With `maxf = 900` headroom at stride 16,384, `__TEXT = 14,876,672`, sig =
131,072, target = 15,007,744 B. If the largest functions need stride 32,768
for 860 functions, `__TEXT = 28,311,552`, sig = 229,376, target = 28,540,928 B
(about 6x current).

All of these are hardcoded today: `emit_image_wide` (HEAD lines 1122-1165)
embeds 4,718,592, 4,589,584, 4,587,536, 49,152, 1,152 pages, CD 36,963,
SB 36,983 and the __LINKEDIT vmaddr; `g_compile_source` embeds 16,384 / 280 /
4,587,536; `g_attach_helper` assumes the helper block at `hbase` and pool at
`hbase + 2048`. They must be derived from one geometry parameter set, not
edited as independent literals.

Encoding ranges are not the problem at 14-28 MB: ADRP reaches +/-4 GiB (string
pool addressing in `g_string_code` uses ADRP + ADD page deltas), BL/B reach
+/-128 MiB, and CBZ reaches +/-1 MiB (branch distances are inside a 16-32 KiB
function slot). The pool's 16,019 B is under both the 64 KiB cap and the old
small pool limit. Watch the frame LDR/STR immediate: `g_ldr_word` encodes
`slot*2` in 12 bits (slot <= 2047); no rich function is expected to exceed
that, but a frame-size report should confirm it.

### 5.3 Memory and cap risk

Recorded S30: C0' -> C1 peak RSS 2,755,330,048 B (about 2.6% over the nominal
2560 MiB guard, 8.34 s); C1 -> C2 1,236,156,416 B (3.39 s); C2 -> C3
1,226,850,304 B (2.98 s). If cost scales with target size, a 14.3 MB target
(3.0x) puts C0' near 8 GB and C1 near 3.7 GB; a 28.5 MB target is about 6x.
The current 2560/3072 MiB guards would kill the compile. C1's target heap is a
2 GB mmap reserve with per-allocation mmap fallback, and the image builder
builds the full target `Text` plus page hashes in memory; O(n^2) code
accumulation and the page-granular C0' seed allocator remain. Scaling needs
allocation reduction or streaming, not only bigger caps.

## 6. Detail: parameters

Total parameter counts include the trailing `allocator heap: Allocator`. A-0
currently stores user arguments in x0-x7 only: `g_emit_arg` maps argument k to
register k, `g_prologue`/`g_prologue2` store x0-x7 into slots 0-7, and
`g_args` rejects `k ge 8` in big mode (HEAD line 1931). A-0's own S has max 8
parameters (six functions at 8), so the existing chain cannot exceed 8.

The 14 rich functions above 8 total parameters:

| Function | Total params | Line |
|---|---|---|
| `c8` | 9 | 69 |
| `c9` | 10 | 74 |
| `c10` | 11 | 79 |
| `c11` | 12 | 84 |
| `gm_arm` | 11 | 1871 |
| `gm_arm_body` | 11 | 1875 |
| `gm_finish` | 9 | 1889 |
| `rebuild_record` | 10 | 2679 |
| `rebuild_record_item` | 10 | 2684 |
| `ck7_diag_rich` | 11 | 3569 |
| `ck7_diag_build` | 11 | 3574 |
| `ck66_conform_tmethods` | 10 | 5565 |
| `ck66_conform_tmethod` | 10 | 5569 |
| `ck66_tunify_fields_typ` | 9 | 5837 |

There are **81 call sites with 9-12 arguments** if the 14 headers are counted,
or **67 real call sites** excluding them: `c8` 8, `c9` 20, `c10` 3, `c11` 8,
`ck7_diag_rich` 15, `gm_arm` 3, `rebuild_record` 2, `ck66_conform_tmethods` 2,
`rebuild_record_item`, `gm_arm_body`, `gm_finish`, `ck7_diag_build`,
`ck66_conform_tmethod`, `ck66_tunify_fields_typ` 1 each. The earliest real
>8-arg call in source order is `c9(...)` at line 637.

Two ways to close it:

- **Extend the user ABI to 12 registers (recommended for S32).** A-0 already
  treats the parameter count as `< 16` in its function-table encoding
  (`count*16 + h.count`, rem 16). Passing user arguments in x0-x11, storing
  x0-x11 in the prologue, and raising `maxk` to 12 is contained in G and
  avoids editing the 404 KB rich source and revalidating stage0/stage1/stage2
  hashes. Text arguments already pass slot addresses and the callee copies
  them, so x8-x11 work the same way; runtime/ext helpers still use x0-x7.
  S is at 280 functions, so this should be done without adding S functions
  (or after a constant-only maxf headroom bump) to keep the old seed able to
  compile the new S.
- **Refactor the rich source.** Collapse `c8..c11` into nested `c2` calls (most
  call sites) and bundle the 11-parameter helpers into records or curried
  stages. This is source churn across 14 functions/67 sites and forces a new
  stage0/stage1/stage2 TIR/object record and corpus rerun; use only if the ABI
  extension is rejected.

## 7. Detail: entry, exports and output

- `g_prescan_add` sets `mainfid` only for a function named `themis_main`;
  `g_compile_source` requires `ft.mainfid ge 0`. The rich source has no
  `themis_main`, so it fails closed before codegen even if `maxf` is raised.
- A-0's target startup calls `themis_main` directly. It emits no symbol table,
  export trie, export table or dispatch slots; `g_emit_fn` ignores the
  `export` marker. The two rich exports are therefore ordinary internal
  functions from A-0's point of view and are unreachable from outside.
- The stage0 path exports mangled C symbols for
  `themis_selfhost_x2ecompiler__compile_x5fprogram` and
  `...check_x5fprogram` (`selfhost/launcher.c` lines 43-44) and dispatches
  through the ABI export table. The C launcher opens the five section files,
  passes opaque handles, concatenates sections and renames the output. Option A
  has none of that.
- `compile_program` takes 7 parameters (source, heap, five handles) and
  `check_program` takes 2; both fit a 12-arg ABI. The missing pieces are entry
  and output, not export arity.
- The rich source's `rt_output_open_path_raw`, `rt_output_append_raw` and
  `rt_output_close_raw` are declared at lines 93-101 as `ret 0` stubs. Stage0's
  host-binding manifest maps the first two of the `selfhost.compiler` module to
  `themis_rt_output_open_path/append/close` in the Rust host runtime. A-0's
  `g_call` whitelist does not include them and has no host-binding rewrite; a
  name starting `rt_` is treated as a runtime stub (`isrtstub`), so
  `rt_output_append_raw` is compiled as a local call to the stub returning 0.
  `emit_rel`/`emit_decl`/`emit_func`/`emit_checks`/`emit_span` treat rc == 0 as
  success: compilation would report "OK" and write no TIR. This is a silent
  correctness gap, not a clean failure.
- A standalone compiler under Option A needs: (a) a Themis `themis_main`/
  driver wrapper that reads argv, reads source, opens/creates output, calls
  `compile_program` or `check_program`, closes and concatenates/renames, and
  handles `--check`/`--json` if parity is required; (b) syscall-only target
  helpers for open/append/close (or a changed output contract); and (c) the
  wrapper added to the rich source or generated without disturbing the
  existing exports used by the stage0 tests. Adding a wrapper raises the
  function count above 860, so the large-tier headroom must cover it.

## 8. Detail: string escapes (S31 prerequisite)

DR-LDS-O03 decides there is **no backslash escape**: only `u{HEX}` (uppercase,
1-6 digits, no leading zeros, scalar) is an escape; backslash is an ordinary
printable byte; a raw `u{` is invalid or is written `u{75}{`. Stage0's lexer
matches this (`compiler/crates/lexer/src/lexer.rs`; 2,720 `u{22}` in the rich
source). The rich source's JSON-escaping helpers depend on that rule:
`"\u{22}"` (line 158) must decode to backslash + quote (`\"`), `"\\"` to two
backslashes, `"\b"`, `"\t"`, `"\n"`, `"\f"`, `"\r"` to backslash + letter, and
`"\u00"` (line 158) to backslash + `u00`, with hex digits appended. S30's
backslash decoding was non-conformant: it decoded `"\u{22}"` to `\u{22}` and
`"\\"` to one backslash, and left raw `u{22}` as five characters. S30 therefore
could not produce correct TIR from the rich source even if the limits were
raised.

S31's validated working tree replaces this with spec decoding in both the
scanner and emitter, adds `g_dec` and fixtures (`backslash_literal`,
`unicode_escapes`), and records 34 cases, 0 failures. Its state at analysis
time: S 133,096 B / 2,304 lines / 280 functions; C0' 1,329,872 B. S31 must land
before any rich-source compile; the S30 pins and hashes are not the baseline
for rich source. After S31, the spec-decoded unique pool is 16,019 B, so the
64 KiB pool is not a blocker.

## 9. Detail: input, pool and records (for completeness)

- **Input:** `driver_main` allocates `ibuf = oa_pow2_text(20)` = 1,048,576 B
  (HEAD line 2280) and calls `rt_read_file` (HEAD 2281); the seed runtime
  `themis_rt_fs_read` fails closed when the file exceeds the buffer. The rich
  source (404,716 B) fits with 643,860 B headroom. The legacy C0 driver's
  128 KiB fail-closed guard is a different driver and is not the C0'/Option A
  contract. argv buffers are 1 KiB each (`oa_pow2_text(10)`), enough for normal
  paths. If the release compiles larger full-V1/stdlib sources, raise the
  input buffer together with the geometry.
- **Pool:** 16,019 B unique decoded (26,486 B if every occurrence were kept;
  22,899 B under S30-style decoding); 830 unique literals, longest 470 B; all
  under 64 KiB. The dedup key is the raw source slice; even without dedup it
  fits.
- **Records:** 42 fields/528 B is within A-0 limits and the 70 literal sites
  are ordered. A-0's `x.field = rhs` rebuilds a whole record; the rich source
  never uses field assignment (only scalar `s = ...`), so this is not a
  rich-source blocker. Nested field assignment remains an A-0 gap for other
  V1 sources.

## 10. Detail: per-function 16 KiB slot

`g_fn_finish` fails when total emitted bytes exceed the slot stride.
Measured S21/S30 data gives the expansion range:

- pre-split `g_match_branch`: 3,688 B source -> 24,008 B emitted (about 6.5x)
  in the S21 batch marker;
- `g_fn_let`: 1,351 B -> 9,384 B (6.95x);
- `g_assign_done`: 388 B -> 4,124 B (10.6x); `g_assign_scalar_done`: 597 B ->
  6,008 B (10.1x);
- constant-heavy `emit_image_wide`: 3,300 B -> 5,168 B (1.57x); `emit_image_big`
  1,984 B -> 2,948 B; `emit_image16k` 1,819 B -> 2,808 B.

At about 6.5x, `parse_fn` (5,259 B source) is about 34 KB,
`emit_option_match_body` (4,078 B) about 26.5 KB, and `parse_param_main`
(2,816 B) about 18 KB, all over 16,384 B. At about 10x, roughly the 12
functions over 1,500 B source come into range. This is an estimate, not a
compile result: the ratio varies with construct mix, and a code-size report or
a compile attempt is required. The 60 functions with >500-char lines are the
highest risk; `ck66_tunify_struct` (1,896 B, 1,742-char line), `parse_type`
(1,710 B, 1,580-char line), `ck_type` (1,668 B, 1,541-char line) and
`ck66_tsub_struct` (1,613 B, 1,489-char line) resemble the dense boolean/if
chains that produced the `g_match_branch` anomaly. Mitigations: measure and
report sizes per function; split the top functions in rich source (or in the
fragment generator) or raise stride; a second large-target tier with stride
32 KiB may be needed, which doubles target/RSS. A large stride should apply
only to the large-source tier, not to S's own chain.

## 11. What "full self-hosted" still requires beyond compiling the rich source

The owner's target is defined in `docs/design/self-contained-compiler.md`:
Tier A0 released compiler, no `LC_LOAD_DYLIB`, no C/Rust/Themis host runtime
archive, no C launcher, no stage0/LLVM/clang/ld/codesign on the compile path,
C1 == C2 == C3, clean-machine evidence; R9.1-R9.7. Option A's C1 is a candidate
subset compiler: `release_evidence=false`, C0' is stage0/clang-built, external
sign-off and clean-VM closure are pending, and C1 only emits native for A-0
source. The rich compiler emits canonical TIR; its recorded build path is
stage0 `themis-lower`/`themis-build` + LLVM + host runtime + C launcher. Its
own front end is the SB-0.1 + R1-R6.6 subset, not full V1: missing imports and
real modules (`selfhost/src/ORDER.txt` is build-time concatenation, and the
module-import design places "selfhost real imports and split source" at stage
5, future work), missing standard library, and incomplete full V1
checker/coverage (generics/traits/coherence limits, full diagnostics/spans,
post-V1, etc.). R6.7/R6.6 records and the corpus are stage0-oracle evidence,
not A-0 evidence. The rich compiler's TIR is 26.4 MB for this source and stage0
LLVM builds it; the R9 TIR-mode backend remains a limited prototype (66,560 B
targets, subset; no C1/C2/C3 fixed point), and the old C0 driver's 6-function
layout is superseded by Option A, not usable for rich TIR.

Two routes, with a recommendation:

- **Route A - Option A grows to full V1 source and native output.** A-0 would
  need the full V1 front end/checker, enums/arrays/bytes/tuples, generics and
  traits, capabilities/effects, imports/modules/packages, stdlib and full
  diagnostics/spans. This duplicates the rich compiler and is the largest
  front-end effort. Not recommended as the immediate path.
- **Route B - rich compiler as front end, self-contained native backend.**
  First make Option A compile the rich compiler to a native, standalone
  TIR-emitting compiler (S32/S33). Then replace the stage0/LLVM backend and
  host runtime with an in-process self-contained TIR-to-native backend and
  compiler-emitted runtime (S34), either by teaching Option A's backend to
  consume the rich TIR subset or by porting the R9 backend to it. Then extend
  the rich front end/checker to full V1 and real imports/modules/stdlib (S35),
  and close clean-VM/release (S36). This reuses the existing rich front end
  and the working Option A bootstrap/native substrate; it is the shorter path
  to the owner's definition.

Even after S33, a native rich compiler that still needs stage0/LLVM to turn its
TIR into machine code is **not** a full self-hosted compiler. Conversely, an
A-0 compiler that can compile only A-0 sources is **not** a full V1 compiler.
Both S34 and S35 are required for the released compiler to compile full V1
source to native by itself.

## 12. Evidence not rerun and limits of this analysis

- Not run: C0'/C1 compile of S or rich source, fixed point, cargo, clang,
  `tests/selfhost`, `tests/typecheck-corpus`, Option A S30/S31 runners. The
  existing records cited here are the basis for test claims: selfhost
  canonical suite 447/447 at the recorded clean commit, full-language corpus
  340/340, typecheck corpus 81/81 (working-tree R6.7 record); Option A S31
  working-tree runner 34/34; S30 chain candidate PASS with
  `release_evidence=false`. Those records are stage0-oracle or A-0-subset
  evidence; none validates A-0 compiling the rich source.
- No failure transcript exists for rich source under A-0. The predicted first
  failures are ordered: (1) no `themis_main`; (2) `count=860 > maxf`; (3)
  first >8-arg call (`c9` at line 637); (4) per-function slot overflow if any;
  (5) silent no-op output sink. A future slice should record the actual
  fail-closed exit and diagnostic on a bounded attempt rather than treating
  this prediction as a result.
- Line numbers for `selfhost/compiler.themis` are stable at the baseline hash.
  Line numbers for the Option A compiler are HEAD S30 numbers; S31 shifts them
  and changes `g_decode`; use function names and the constants above.

## 13. Staged roadmap S32-S36

| Slice | Scope | Exit criteria (measurable) | Size / risk | Depends |
|---|---|---|---|---|
| **S32** | Scaled substrate: 12-register user ABI (x0-x11, `maxk=12`, prologue/Text-arg handling, args12 fixture) and a large-target geometry tier (`maxf >= 900`) with derived image constants; add a per-function code-size report; remove the `ext`/`widestride` accident by explicit tier selection; plan memory reduction (streaming image/SHA, allocation reuse) | C0' -> C1 -> C2 -> C3 byte-identical on S itself; S target unchanged or small delta; synthetic >280-function target and `args12` target audited; code-size report for the top rich functions (measured or bounded); no rich-source compile claim yet; no new S functions beyond available maxf headroom | L / high (geometry, RSS, bootstrap) | S31 |
| **S33** | Standalone rich compiler: add a Themis `themis_main`/driver wrapper and syscall-only output sinks (open/append/close, concat/rename; or equivalent), keep `check_program`/`compile_program` exports for existing tests; split any rich functions over the slot limit; compile `selfhost/compiler.themis` with the new C0'/C1 to a native compiler; differential TIR/checker output against the stage0-built rich compiler on fixtures and a small corpus; record RSS/time | Native compiler binary produced by C1; it emits byte-identical TIR to the stage0-oracle compiler on the recorded fixtures; compiles check/compile without stage0/LLVM at run time; audit has no host-runtime/launcher dependency; honest report of any split source changes, new function count and RSS; no full-V1 claim | L-XL / high (function splits, TIR equivalence, memory) | S32 |
| **S34** | Self-contained TIR-to-native backend and runtime: make the native rich compiler's TIR executable without stage0/LLVM; start with the rich compiler's own TIR subset and Option A's native emitter/runtime; add the missing TIR instruction/type coverage and entry/CLI; fixed point of the native compiler through its own backend | Native compiler + in-process backend emits audited Tier A0 targets; no stage0/LLVM/clang/ld/codesign in the compile path; native compiler compiles its own TIR to an identical compiler (C1' -> C2' fixed point); runtime/entry behavior matches the oracle on the declared subset; no full-V1 claim yet | XL / very high (backend + runtime; R9.1-R9.3) | S33 |
| **S35** | Full V1 language coverage and modules: close the front end/checker gaps (enums, arrays, bytes, tuples, generics/traits/coherence, capabilities/grants/effects, const, low_level/dispatch/load markers, post-V1 as scoped, registered diagnostics/spans), then real imports/modules (module-import design stage 5), stdlib 27 modules, package-aware build; raise A-0 syntax/limits only where the source needs it | Full V1 native corpus, import fixtures and declared stdlib suite pass through the self-contained native compiler; oracle differences zero or declared; no stage0 on the release path; selfhost real imports/split source fixed point; honest record of unsupported post-V1/V1 items | XL / very high (long pole; R9.6) | S34 |
| **S36** | Release closure: clean-VM/clean-env fixed point, dependency/TCB manifest revision, ABI/spec updates, independent audit, release-set docs; remove stage0/legacy runtime from the release path | Clean-environment C0 -> C1 -> C2 -> C3 with C1=C2=C3, audited Tier A0/A1 artifacts, no external tool invocation, no host runtime; independent audit accepts; specification/ABI/TCB revised; release evidence (not candidate) | L / high | S35 |

S32 and S33 make the rich compiler self-compiled by the A-0 native path and
give a native TIR emitter, but the compile path still needs a TIR-to-native
backend. S34 is the first slice that makes the compile path self-contained;
S35 is the first slice that can claim full V1 source coverage. If the owner
prefers to prioritize full-V1 coverage before compiling the rich source with
A-0, S35 front-end/import work can run against the stage0-built rich compiler
in parallel, but S32-S34 remain the critical path to removing stage0/LLVM from
the released compiler.

**Recommended next slice:** S32, as a single bounded slice beginning with the
12-register ABI and the large-target geometry tier, gated on keeping the
current S fixed point green and on a measured per-function code-size report.
It directly removes the first two hard blockers (params and count/geometry),
produces the data needed to choose stride and splits, and makes the S33 rich
compile attempt possible without risking the existing 4.77 MB C1 chain.
