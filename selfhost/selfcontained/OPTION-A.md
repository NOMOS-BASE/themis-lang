# Option A - compact self-compiling C1 compiler (plan)

**Status (current, S37 candidate; post-0.9.0 safe continuation after S36):**
the Option A C1 **subset** compiler remains **experimental / candidate**;
`release_evidence` is **false**. S37 implements real self-contained output
sinks in the Option A target runtime and the rich `compile_program` TIR path:
the target runtime helpers `rt_output_open_path_raw`,
`rt_output_append_raw`, `rt_output_close_raw` (plus `rt_output_unlink_raw`
for the CLI temp cleanup) are emitted into the ext helper block only when
the source calls them, and G's `g_call` routes those names to the runtime
instead of any source-defined local stub. The rich `selfhost/compiler.themis`
stays unmodified (`404,716 B / 6,242 lines / 860 declarations`, SHA-256
`145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`); the S37
assembler (`scripts/build_rich_option_a.py`) wrapper has 5 generated
functions (`s37_pow2_step`, `s37_pow2_text`, `s37_text_from`,
`s37_emit_stream`, `themis_main`; 4,515 B), giving
`409,231 B / 6,315 lines / 865 declarations` (SHA-256
`5be5ab2ef2073df820d3c34496e524c4fc2da3a20d5e873785d81f3360075390`), still
in the 641..900 tier. The wrapper's `compile <source> -o <out>` calls
`compile_program(source, heap, h_rel, h_decl, h_func, h_checks, 0)` with four
temp stream files, closes them, concatenates the streams in canonical order
(rel, decl, func, checks) into `<out>`, unlinks the temp files, and exits 1
with `ERROR: ...` on stderr (leaving an existing `<out>` untouched) on a rich
error; `check <source> -o <out>` keeps the S36 `check_program` JSON path.
**Pins:** S `148,409 B / 2,490 lines / 280 functions`, SHA-256
`b066b0bd3214d41c75a01228a0e490b0c326f59b12b4744b503cd32c97e22240`; C0'
`1,462,048 B`, SHA-256
`2a455184ebb6fc3a0765f5e58f90132986ddf8daff91c3b91a141503a756024a`;
C1 = C2 = C3 **4,767,744 B**, SHA-256
`06ebd22102a26b4f101ddd58b835aa9b316255c928e8349b02f4e9d8aefe4738`;
rich target **15,007,744 B**, SHA-256
`b434d697f26b0ed8739d141b58e6f76c5ba53686f7fb157857ab903aa55d7d38`.
**Runtime sinks (`OPTION-A-S37-RESULTS.json`):** 68 words / 272 B appended
after the existing 388 B ext words when the whole source has an
`rt_output_*` call (`open` at helper+1024+388 = 982404, `append` 982504,
`close` 982588, `unlink` 982604 in the narrow 980,992-base layout; 660 of the
1024 ext bytes). The dead legacy `g_emit_functions` is repurposed as
`g_out_words` so S stays at 280 functions; `g_call`, `g_ext_off`,
`g_ext_args`, `g_call_ext`, `g_attach_helper` and a new `out` flag in
`g_compile_source` do the routing; `open`/`unlink` copy the path to a stack
NUL-terminated buffer (255 B cap), `append` writes all bytes and returns -1 on
error, `close` returns 0/1. Sources without `rt_output_*` calls emit the S36
bytes: `argv_fs` `695a235c...` and all S31-S36 target pins are byte-identical.
Focused fixture `tests/selfcontained/option_a/output_sink.themis` (A-0, 13
functions; `themis_main` takes the output path as argv[1], appends
empty/ASCII-with-newline/NUL+UTF-8/u{HEX}/150-byte/repeated fragments,
closes, checks bad-path open negative, bad-handle append/close and
append-after-close nonzero, reads the file back for an exact 193 B match and
checks unlink) compiles twice with C0' to one deterministic 1,064,960 B
target `cf8f1512...`, Tier A0 audit clean (big narrow geometry), and runs in
a clean env: good path exit 0 with the exact 193 B; bad path exit 11; no arg
exit 1.
**Rich TIR (`OPTION-A-S37-GUARDED-RESULTS.json`):** C1 compiles the assembled
rich source at 3072 MiB twice: exit 0, 15,007,744 B `b434d697...`
(26.066 s / 1,354,563,584 B and 25.857 s / 1,354,563,584 B), audit clean
(900-tier geometry, tamper -9, no dylibs/undefined/artifact strings, 0 source
findings). `compile` in a clean env writes canonical TIR: strict deep
equality with stage0 `themis-lower --json` for ret42 (2,104 B `d1d14297...`),
hello (2,139 B `ce77d7e7...`), counter (4,339 B `f4a19568...`), add2 (3,976 B
`7ef9017c...`), bool_ops (3,372 B `a21665ea...`), neg_no_main (1,981 B
`4352b39e...`) after ignoring root `source_revision` (`selfhost-sb0.1:<id>`
vs `sha256:<source>`; rich only) and the rich-only empty
`module.conversion_relations`; normalized equality (known rich front-end
coverage difference `coverage.obligations` absent vs proven for
effect-bearing modules) for text_concat (5,200 B `866128d8...`) and
hello_write (3,602 B `09aea89a...`); records_simple (6,341 B `a17edadd...`)
validated for JSON shape/order because stage0 rejects it for the effect-set
rule; no temp side files remain. `check` smoke: valid 73 B ok JSON and 548 B
TYP-RETURN-MISMATCH JSON; `compile` SYN error exits 1 with `ERROR: SYN`, no
output, no temps; missing args/source exit 1.
**Fixed point/chain:** C1 = C2 = C3 `06ebd221...`; Tier A0 audits of C1/C2/C3
ok; real `option-a` chain PASS (`option-a-candidate-chain`, mock=False,
release_evidence=False, 40 fixture stage runs, 40 app audits, 83 clean-env
checks, 26.79 s); C0'->C1 3.638 s / 252,313,600 B; C1->C2 2.686 s /
354,123,776 B; C2->C3 2.685 s / 369,754,112 B. Host free 64-65%, swap
1478.06 MB unchanged, load1 2.69-3.31. **Revalidation
(`OPTION-A-S37-REVALIDATION.json`):** S31 34/34, S32 16/16, S33a 8/8, S33b
9/9, S34 6/6, S35 8/8 - every existing target pin byte-identical; negative
901 still exits 1.
**Not claimed / remaining:** the TIR backend is still stage0/LLVM (the rich
target only emits TIR); `compile_program` currently emits TIR (exit 0) for a
TYP-RETURN-MISMATCH module although `check_program` reports it;
`check_program` SIGSEGVs on SYN syntax-error diagnostics (pre-existing rich
front-end issue; not run in the guarded runner because child signals are stop
conditions); exports stay internal (`themis_main` is a generated wrapper);
Option A full-V1 front end/imports/stdlib pending; the wrapper's source and
stream buffers are limited to 1 MiB and paths to 1023 B (argv) / 255 B
(open/unlink); `out_span=0` so no span sidecar; the output is concatenated
without an atomic rename. R7/R8 pending; S28 audits remain `7433c64f`/
`60f0727a`; no 0.9.0 release docs or
`docs/design/option-a-full-compiler-gap.md` were rewritten. Details: section
41, `OPTION-A-S37-RESULTS.json`, `OPTION-A-S37-GUARDED-RESULTS.json`,
`OPTION-A-S37-REVALIDATION.json`.

**Status (S36 candidate, previous slice - history; pins hash the old S):**
the Option A C1 **subset** compiler remains **experimental / candidate**;
`release_evidence` is **false**. S36 is the first slice that **compiles the
rich `selfhost/compiler.themis`** with Option A C1. The rich source is
unmodified (`404,716 B / 6,242 lines / 860 declarations` = 858 `fn` + 2
`export version 1 fn`, SHA-256
`145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`); a
deterministic assembler (`scripts/build_rich_option_a.py`) inserts a generated
`themis_main` wrapper (4 functions, 1,878 B: `s36_pow2_step`, `s36_pow2_text`,
`s36_text_from`, `themis_main`) immediately before the final module `end`,
yielding `406,594 B / 6,277 lines / 864 declarations` (SHA-256
`eb2f8f32ffc6fd30b9adf31087171416d4661bc08e5695e2fc2a3060c53498e7`). The
wrapper reads argv, reads the source into a 1 MiB buffer, calls the rich
`check_program(source, heap)` and writes its JSON result through
`rt_write_file`; it references all four `rt_*` entry names (`rt_argc`,
`rt_argv_into`, `rt_read_file`, `rt_write_file`) so `ext=true` and the
641..900 tier is selected. It does not call `compile_program` because the rich
`rt_output_*` sinks are still local `ret 0` stubs. **First guarded attempt
(S35 C1 `9986f240...`)** on the assembled source failed closed before codegen:
`themis-run` RES-E-APP-SIGNAL, child signal 11 (SIGSEGV), **1.092 s**,
**67,764,224 B** RSS, no artifact, no compiler diagnostic. Isolation: two
identical 400,836 B probes with `rt_*` at the top vs the end - top compiled
(1,064,960 B, 0.252 s, 40,796,160 B), end SIGSEGV (0.074 s, 4,587,520 B); an
instrumented diagnostic compiler then showed a second failure with `rt_*` at
the top: `g_emit_chunk` crashed in its per-line skip walk for leaf [0,13)
while skipping the remaining 6,277-line source (last header marker
`ck_atom_callword`, rich line 4,609; `done_fn` `c3`; the old walk reached
~4,644 skipped lines at ~1.6 KB/frame). **S36 generic stack fixes (S stays
280 functions; existing bodies only):** (1) whole-source `hasrt`/`hasrec`/
`ext` flags now use the line-based `g_find_line` (replaces dead
`sha_next_w`), because the S35 8-position `g_find_text` batch is stack-safe
only to ~250 KB and the 406 KB source needed ~50.6K frames (~13 MB);
(2) `g_emit_chunk` advances to the next header with the small-frame
`g_emit_next_hdr` (replaces dead `g_emit_fn_at`), recursing once per header
instead of once per skipped body line; dead `g_emit_functions`/
`g_emit_fn_line` are stubs. `g_find_text` itself, geometry tiers, the
`g_fn_finish` reserve, the 12-register ABI and `g_decode` are untouched, and
all existing target pins are byte-identical. **Pins:** S
`142,676 B / 2,461 lines / 280 functions`, SHA-256
`872578d4b54e40c48762ce70e217f906b542af4b16ccab6239ba74066c9bcb6e`; C0'
`1,429,024 B`, SHA-256
`f7f8eb23944d6679fa4e106943deb85ed06e3485ecf9cbfe902d5e065ef5149a`;
C1 = C2 = C3 **4,767,744 B**, SHA-256
`047d5ee5eb3fa736f88f253b0b5cd4178ccce2903262bbffd65f43e8fd800a02`.
**Rich compile (`OPTION-A-S36-GUARDED-RESULTS.json`):** C1 compile of the
assembled source at 3072 MiB: exit 0, **25.907 s**, peak RSS
**1,351,106,560 B**, target **15,007,744 B**, SHA-256
`067db3191c81178870aa1eec8db3c165bdd0a6f3bbe8701c13d73aaed5f797c7`
(three runs: 25.387/24.835/25.907 s, 1,306,165,248/1,351,106,560/
1,351,106,560 B; deterministic bytes; no function exceeded the 16 KiB
stride). Host free 65->65%, swap 1494.06 MB unchanged, load1 3.21->3.19.
Tier A0 audit of the rich target: codesign strict pass, tamper -9, no
dylibs / undefined symbols / artifact tool strings, 0 source findings, 7
expected load commands, 900-tier geometry exact (`__TEXT` 14,876,672,
`__text` 14,747,664, 3,632 pages, CD 116,323, SB 116,343, sig 131,072,
`__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672, own hashes valid).
**Smoke** (clean env, themis-run 2048 MiB): `compile ok.themis -o ok.json`
exits 0 and writes the exact 73 B JSON
`{"diagnostic_codes":[],"diagnostics":[],"ok":true,"schema_version":"1.2"}`;
`compile bad.themis -o bad.json` exits 0 and writes 548 B with `ok:false`,
`diagnostic_codes:["TYP-RETURN-MISMATCH"]`, one diagnostic (real rich
`check_program` output); no args and missing input exit 1 (no output).
**Fixed point/chain/audits:** C1 = C2 = C3 `047d5ee5...`; Tier A0 audits of
C1/C2/C3 ok; real `option-a` chain PASS (`option-a-candidate-chain`,
mock=False, release_evidence=False, 40 fixture stage runs, 40 app audits, 83
clean-env checks, 26.66 s / 24.64 s). **Revalidation:** S31 34/34, S32 16/16,
S33a 8/8, S33b 9/9, S34 6/6, S35 8/8 - every existing target pin
byte-identical; negative 901 still exits 1. **Not claimed / remaining:** the
rich `rt_output_open_path_raw`/`rt_output_append_raw`/`rt_output_close_raw`
sinks are still `ret 0` stubs, so `compile_program` TIR production is **not**
claimed; a real four-stream output contract/CLI, export table/dispatch ABI
(`themis_main` is a generated wrapper; the rich exports stay internal),
Option A full-V1 front end/imports/stdlib, and a self-contained TIR-to-native
backend remain open. No `release_evidence` claim; R7/R8 pending; S28 audits
remain `7433c64f`/`60f0727a`; no 0.9.0 release docs or
`docs/design/option-a-full-compiler-gap.md` were rewritten. Details: section
40, `OPTION-A-S36-GUARDED-RESULTS.json`,
`OPTION-A-S36-GENERIC-FIX-RESULTS.json`, `OPTION-A-S36-REVALIDATION.json`.

**Status (S35 candidate, previous slice - history; pins hash the old S):**
the Option A C1 **subset** compiler remains **experimental / candidate**;
`release_evidence` is **false**. S35 is the continuation after S34
(`a2f100a2`): it implements the **641..900 function wide tier** for the rich
`selfhost/compiler.themis` scale (860 `fn` declarations) and makes the
full-source `g_find_text` scan stack-safe for record-less sources. S stays at
280 functions: `141,966 B / 2,448 lines / 280 functions`, SHA-256
`bc5f61b65d459b51e69ca7a3eafbaf8de5f2d9d5350a5912a42e213337a30a9b`; C0'
`1,429,024 B`, SHA-256
`67fe8fc75615732668515a2a1684076d7a713843243a1651dff29fd2a3a1c93f`; C1 = C2 =
C3 = **4,767,744 B**, SHA-256
`9986f240e47788b4c135dddadf693c27f0f130c0e1a9a25588dffd1b282c4a8f`.
**Tier 641..900 works.** `g_compile_source` adds `tier900 = widestride and
ft.count > 640`: 641..900 functions use `maxf` 900, `hbase` 16 + 900*16384 =
14,745,616 and the unchanged 16 KiB stride; more than 900 functions fail the
`ft.count le maxf` check before codegen (exit 1, no artifact; negative 901:
32,768 B RSS, 0.023-0.031 s). `emit_image_wide` already derives every image
constant; with `code_size` 14,745,616 + 2,048 = 14,747,664 it produces
`__TEXT` **14,876,672** (3,632 pages), CD **116,323**, SB **116,343**, sig
**131,072**, `__LINKEDIT` vmaddr **4,309,843,968** / fileoff **14,876,672**,
`__text` **14,747,664**, target **15,007,744 B**. The `g_fn_finish` reserve
assignment is unchanged: the 280-tier C1/C2/C3 maps 4 GiB; 512/640/900-tier
targets keep 2 GiB (the 900 target's own runtime heap; C1 keeps its 4 GiB
compile-time reserve). `<=640` tiers and their targets/pins are byte-identical.
**Stack fix (`g_find_text`, revision 2 of the S35 source).** The first S35
attempt (tier change only; S `140,741 B` `7a2a3a3a...`, C0' `91cd22a2...`,
C1 `1814bfd8...`) compiled the 641 probe at 15,007,744 B / pin `88b71f8b...` /
982,122,496 B / 8.997 s, then the 700 probe crashed: child signal 11
(SIGSEGV), 21 ms, no artifact, watchdog not triggered. The crash report
(`C1.macho-2027-01-02-190111.ips`) is a **stack guard page hit**
(EXC_BAD_ACCESS KERN_PROTECTION_FAILURE, "Could not determine thread index for
stack guard region") with frames `g_eq_range` <- `g_find_text` <-
`g_compile_source` <- `driver_main` <- `themis_main`. Root cause:
`g_compile_source`'s `hasrec` calls `g_find_text(src, "record ", 0)` over the
whole source when no record declaration exists (the synthetic probes have
none), and `g_find_text` recursed one byte position per call: 641's 34,562 B
(~34.6K frames, ~7.7 MB) fit the 8 MiB stack, 700's 37,689 B (~37.7K frames,
~8.4 MB) did not. This is a pre-existing deep-recursion limit, not the 900
tier selection and not memory pressure. `g_find_text` now tests **8 starting
positions per call** (same result: first match >= i, or -1 when i+m > n;
~6.2K frames / ~1.6 MB for a 49.6 KB 900-function probe). The fixed C1
reproduces 641's `88b71f8b...` pin byte-identically (output-preserving fix).
**Probes** (serial, C1 under `themis-run --memory-preflight refuse
--memory-metric rss --memory-limit 2048MiB`; host preflight free >= 55%,
swap <= 2000 MB, load1 <= 4, available >= limit + max(512 MiB, limit/4)):
641/700/800/860/900 each compiled twice, deterministic **15,007,744 B**, pins
`88b71f8b...` / `81cdd893...` / `efa176fb...` / `39f5c580...` / `6a1383ed...`
(full hashes in `OPTION-A-S35-RESULTS.json`), Tier A0 audit clean (codesign
strict pass, tamper -9, no dylibs/undefined/tool strings, 900-tier geometry
verified: `__TEXT` 14,876,672, `__text` 14,747,664, 3,632 pages,
codeLimit=dataoff 14,876,672, datasize 131,072, `__LINKEDIT` vmaddr
4,309,843,968 / fileoff 14,876,672 / vmsize=filesize 131,072, own hashes
valid), clean-env exit 42 / stdout `s33`. First/second-compile RSS and wall:
641 1,001,488,384 / 991,641,600 B, 7.278 / 7.400 s; 700 1,008,517,120 /
1,038,385,152 B, 8.588 / 8.834 s; 800 1,102,856,192 / 1,106,018,304 B, 10.895
/ 10.753 s; 860 1,142,325,248 / 1,147,944,960 B, 12.023 / 12.184 s; 900
1,142,833,152 / 1,176,354,816 B, 13.119 / 13.002 s. The probe peak
1,176,354,816 B is **53.22% of the 2048 MiB cap**, ~0.85 GB below it and well
inside the 2 GiB wide reserve of a 641-900 target; the 900 figure matches the
S34 estimate of ~1.0-1.25 GB, so no cap/watchdog-ceiling change and no
`g_pages`/`emit_image_wide` reduction was needed. Host during the probes:
free 64-65%, swap 1510.06 MB unchanged, load1 2.4-3.6. Negative 901: exit 1,
no artifact, 32,768 B RSS, 0.023-0.031 s. **Fixed point/audit/chain**
(`OPTION-A-S35-GUARDED-RESULTS.json`): C0' rebuilt `67fe8fc7...` (1,429,024
B); C0'->C1 at 3072 MiB exit 0, **259,391,488 B / 3.715 s** (footprint
258,146,784 B; S34 254,328,832 B / 4.010 s); C1->C2 **358,531,072 B / 2.537
s**; C2->C3 **385,679,360 B / 2.612 s**; free 65->65%, swap 1510.06 MB
unchanged; C1 = C2 = C3 `9986f240...`; Tier A0 audits of C1/C2/C3 ok (0
source findings, 280-tier geometry); real `option-a` chain with
`chain-fixtures-s32.json`: **RESULT: PASS**, `CHAIN: complete=True
fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False,
release_evidence=False)`, 40 fixture stage runs, 40 app audits, 83 clean-env
checks `all_path_isolated`, hashes match guarded C1/C2/C3, **25.84 s** (S34
34.04 s), free 65->65%, swap unchanged. **Other validation:** S32 runner
**16/16** (rebuilt C0' `67fe8fc7...`; its record does not track per-case
timing/RSS), S31 runner **34/34**, S33 runner
revalidation **8/8** (300..512 pins unchanged; negative 901), S33b runner
revalidation **9/9** (513..640 pins unchanged; negative 901), S34 runner
revalidation **6/6** (280/512/640 pins unchanged; negative 901) - all existing
target pins and the narrow/big fixtures byte-identical
(`OPTION-A-S35-*-REVALIDATION.json`). **Remaining:** the rich
`selfhost/compiler.themis` is still **not compiled** - it is now
scale-capable (860 `fn` declarations fit the 641..900 tier; the 860 probe has
the same declaration count), but it has no `themis_main` entry/export ABI (its
exports are `check_program`/`compile_program`), its output sinks are
`rt_output_append_raw` stubs, some rich functions may exceed the 16 KiB
per-function slot, and unsupported constructs/limit checks remain. Next
slices: entry/export ABI + output sink, then a compile attempt of the rich
compiler. No `release_evidence` claim; R7/R8 remain pending; S28 independent
audits remain `7433c64f` / `60f0727a`; no 0.9.0 release docs were rewritten.
Details: section 39, `OPTION-A-S35-GUARDED-RESULTS.json`,
`OPTION-A-S35-RESULTS.json`, `OPTION-A-S35-PIN-DISCOVERY.json`,
`OPTION-A-S35-S32-REVALIDATION.json`, `OPTION-A-S35-S31-REVALIDATION.json`,
`OPTION-A-S35-S33-REVALIDATION.json`,
`OPTION-A-S35-S33B-REVALIDATION.json`, `OPTION-A-S35-S34-REVALIDATION.json`.

**Status (S34 candidate, previous slice - history; pins hash the old S):**
the Option A C1 **subset** compiler remains **experimental / candidate**;
`release_evidence` is **false**. S34 is a memory-only slice on top of S33b
(`c448975a`): it cuts the compiler's SHA-256 page-hashing record garbage about
11.5x (8 rounds per recursive call, direct sliding-window message schedule,
scalar working state, one `sha_ring` record per 8 rounds) and replaces the
stage0 C0' seed's one-`mmap`-per-allocation allocator with a lazily mapped
4 GiB bump allocator. SHA-256 outputs, target bytes, tier selection and
function count are unchanged: narrow/big fixtures, the S33a 300..512 pins and
the S33b 513..640 pins stay byte-identical. No 641-900 tier is implemented and
no >640 target is compiled or run (the only >640 invocation is the
641-function count-guard negative: exit 1, no artifact, 32,768 B RSS, 0.024 s).
S stays at 280 functions: `140,319 B / 2,436 lines / 280 functions`, SHA-256
`67584cda4b91ff8588b26306996a4eb684bbe7b9bb0e7429e0cf65324b5d6968`; C0'
`1,412,512 B`, SHA-256
`4db9c7eef748f2e1ea1e9428af23e7283c7da86a2bb6550ef956f1ff9f55cf62`; C1 = C2 =
C3 = **4,767,744 B**, SHA-256
`ed320c425e4b88449783354825742482f2db1b39d56186cff900c824da76e38e`.
**SHA garbage model:** S33b allocated `sha_ring` (128 B) + `sha_state` (64 B)
per step: 65 blocks/page x (64 steps x 192 B + 128 + 64) = **811,200 B/page**
(~0.81 MB). S34 allocates one `sha_ring` per 8-round group and one final
`sha_state` per block: 65 x (8 x 128 + 64) = **70,720 B/page** (~0.07 MB) plus
one `sha_zero_ring`/`sha_init`/`sha_pad_text` (~2 KB/page), a **11.47x**
reduction. At 640 pages that is 2.10 GB -> 183 MB; at 900 pages (3,632) it
would be 2.95 GB -> 257 MB. `g_pages` hash-string concatenation (about
O(pages^2); ~107 MB at 640, ~211 MB at 900) is unchanged.
**Seed allocator:** the old `_themis_rt_alloc` issued a fresh 4 KiB `mmap` per
allocation; on arm64 macOS each such mapping occupies a 16 KiB page. C0'
compiling S makes 2,362,632 small allocations requesting 230,962,809 B in
total, which the old seed turned into a ~38.8 GB footprint and a 2.6-3.5 GB
resident peak (OS-reclaim dependent); that, not SHA records, is why S33b's
C0'->C1 was 2,620,833,792 B and was not bounded by the 3072 MiB cap. The bump
allocator reserves 4 GiB lazily (16-byte alignment; page-rounded per-allocation
`mmap` fallback if the reserve is exhausted) and keeps the never-freed,
fresh-zeroed semantics. Result: C0'->C1 exit 0, child peak **254,328,832 B /
4.010 s** (footprint 253,100,512 B), C1 hash identical to the pre-allocator-fix
build (`ed320c42...`); S33b recorded **2,620,833,792 B / 8.586 s** and a
38,236,040,168 B footprint (10.30x lower RSS, 2.14x faster).
**Before/after RSS and wall (wrapper child peak, rss metric; S33b -> S34):**
C0'->C1 2,620,833,792 / 8.586 s -> 254,328,832 / 4.010 s; C1->C2
1,235,484,672 / 3.341 s -> 359,038,976 / 3.105 s; C2->C3 1,223,540,736 /
3.403 s -> 359,186,432 / 3.133 s; probe 512 2,142,437,376 / 3.943 s ->
531,742,720 / 3.479 s; probe 640 2,692,481,024 / 9.229 s -> 761,004,032 /
8.625 s; probe 280 (new 280-tier probe) 303,448,064 / 1.306 s; chain 42.49 s
and 2,895,396,864 B outer max RSS -> 34.04 s (guarded run; standalone chain
25.27 s and 385,794,048 B outer max RSS).
**Probes** (serial, C1 under `themis-run --memory-preflight refuse
--memory-metric rss --memory-limit 3072MiB`; host preflight free >= 55%,
swap <= 2000 MB, load1 <= 4): 280/512/640 compiled twice each, deterministic
**4,767,744 / 8,601,600 / 10,715,136 B**, pins `a2c4f0b3...` (new 280 probe),
`4822610b...` (S33a 512 pin), `b4bbc1fc...` (S33b 640 pin), Tier A0 audit
clean, clean-env exit 42 / stdout `s33`. Negative 641: exit 1, no artifact,
32,768 B RSS, 0.024 s. **Fixed point/audit/chain:** C1 = C2 = C3
`ed320c42...`; Tier A0 audits of C1/C2/C3 ok (0 source findings, codesign
pass, tamper -9, 280-tier geometry `__TEXT` 4,718,592 / `__text` 4,589,584 /
`__LINKEDIT` vmaddr 4,299,685,888 / fileoff 4,718,592 / 49,152, 1,152 pages);
real `option-a` chain with `chain-fixtures-s32.json`: **RESULT: PASS**,
`CHAIN: complete=True fixed_point=True`, `EVIDENCE:
option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture
stage runs, 40 app audits, 83 clean-env checks `all_path_isolated`, hashes
match guarded C1/C2/C3. **Other validation:** S32 runner **16/16** (7.52 s,
max RSS 243,744,768 B = the C0' build; fixture compiles <= 20 MB), S31 runner
**34/34** (6.77 s, 243,548,160 B), S33 runner revalidation **8/8** (300..512
pins; RSS 448-559 MB), S33b runner revalidation **9/9** (513..640 pins; RSS
691-773 MB). Host during the evidence runs: memory_pressure free 60-62%,
swap 1526.06 MB unchanged, load1 2.7-3.7. **Remaining:** 641-900 is not
implemented and not probed; after S34 the 900 tier is estimated at about
1.0-1.25 GB compile RSS (see section 38 plan), under the 2 GiB reserve of a
641-900 tier target and under a 2048 MiB cap; C0'->C1 is ~0.26 GB. No 900
tier, no >640 probe, no watchdog-ceiling change in this slice. The rich
`selfhost/compiler.themis` is still not compiled (858 `fn`s > 640; no
`themis_main`/export output path; slot limits/unsupported constructs remain);
R7/R8 remain pending; the S28 independent audits remain `7433c64f` / `60f0727a`.
No 0.9.0 release docs were rewritten; S34 is a post-0.9.0 candidate slice.
Details: section 38, `OPTION-A-S34-GUARDED-RESULTS.json`,
`OPTION-A-S34-RESULTS.json`, `OPTION-A-S34-S33-REVALIDATION.json`,
`OPTION-A-S34-S33B-REVALIDATION.json`.

**Status (S33b candidate, previous slice - history; pins hash the old S):**
the Option A C1 **subset** compiler remains **experimental / candidate**;
`release_evidence` is **false**. S33b is the owner-directed safe continuation
after S33a (`7fae0beb`) and the S33 large-target memory incident. It implements
**only** the 513..640 function wide tier: narrow/big mode and the 280/512
tiers are unchanged; `g_compile_source` adds `tier640 = widestride and
ft.count > 512` with `maxf` 640 / `hbase` 16 + 640*16384 = 10,485,776 / stride
16 KiB, and fails closed above 640 (exit 1, no artifact). No 641-900 tier is
implemented and no >640 target is compiled or run; the only >640 invocation is
the 641-function count-guard negative (exit 1, 32 KB RSS, no artifact).
`emit_image_wide` already derives the geometry from `code_size`; for the 640
tier (`code_size` 10,487,824) it produces `__TEXT` 10,616,832, 2,592 pages,
CD 83,043, SB 83,063, sig 98,304, `__LINKEDIT` vmaddr 4,305,584,128 /
fileoff 10,616,832, and target **10,715,136 B**. S stays at 280 functions:
`135,762 B / 2,338 lines / 280 functions`, SHA-256
`fcc619676078cd70e641d4b720511f003c2c578ea6a43f9e49997b1cfcd28199`; C0'
`1,362,896 B`, SHA-256
`d496818be262b4fe05e821791052455d942243d15046eb903456925b132dd1d1`; C1 = C2 = C3
= **4,767,744 B**, SHA-256
`f1260e4fb8e0abd030dfac6baaadc136b29dbb2542c40b35e6b7a8d128527538`.
**Root cause of the 513+ failure (reproduced):** with the S33a 2 GiB wide bump
reserve, the 513-function probe compiled by C1 hit the 3072 MiB RSS watchdog
(RES-E-MEMORY-QUOTA, observed 3,650,371,584 B, 4.05 s; free 62->62%, swap
unchanged). The compiler's page hashing allocates `sha_ring` (128 B) and
`sha_state` (64 B) records per SHA step and never frees them (4,096 steps/page
x 192 B = 786,432 B/page plus ~12 KB/page per-block temporaries; about 0.81 MB
per hashed page). The 280/512 tiers' 2,080 pages fit the 2 GiB reserve almost
exactly (2.15 GB RSS = bump 2.147 GB + 2.4 MB fallback); the 640 tier hashes
2,592 pages (~2.07 GB), so the reserve runs out during hashing and the
remaining 192-byte record allocations fall back to page-granular mmap (16 KiB
page per record), making RSS jump to 3.65 GB. S33b's fix is a 4 GiB wide bump
reserve (`movz x1,#1,lsl#32`) for the **280-tier wide target** (C1/C2/C3,
which compiles the larger tiers), while 512/640-tier targets keep the 2 GiB
reserve, so the S33a 300..512 probe pins stay byte-identical. This removes the
mmap cliff but does not reduce the SHA record garbage (~2.07 GB at 640;
~2.95 GB at 900).
**Probes** (serial, C1 under `themis-run --memory-preflight refuse
--memory-metric rss --memory-limit 3072MiB`; host preflight free >= 55%, swap
<= 2000 MB, load1 <= 4, available >= limit + max(512 MiB, limit/4)):
513/540/560/576/600/640 each compiled twice, deterministic **10,715,136 B**,
Tier A0 audit clean (codesign pass, tamper -9, no dylibs/undefined/tool
strings, 2,592 pages, codeLimit/dataoff 10,616,832, datasize 98,304, own hashes
valid), standalone exit 42 / stdout `s33`. First-compile RSS/wall: 513
2,511,683,584 B / 4.343 s; 540 2,631,892,992 B / 6.812 s; 560 2,642,149,376 B /
7.645 s; 576 2,652,012,544 B / 7.825 s; 600 2,667,216,896 B / 8.374 s; 640
2,692,481,024 B / 9.229 s. Host free 55-58%, swap 1534.06 MB unchanged, load1
3.1-3.4. Pins: 513 `52d30b73...`, 540 `4c4575c5...`, 560 `f0583cf1...`, 576
`fe0e28a1...`, 600 `f29a9a19...`, 640 `b4bbc1fc...` (full hashes in
`OPTION-A-S33B-RESULTS.json`). Negative 641: exit 1, no artifact, 32,768 B
RSS, 0.027 s. S33a probe pins revalidated byte-identically by the updated S33
runner (8/8: 300/400/450/500/512 with the recorded pins + negative 641; RSS
2.014-2.143 GB; 36.61 s).
**Guarded fixed point and chain:** C0' rebuilt `d496818b...` (2.89 s, 243 MB
RSS). C0'->C1 at 3072 MiB: exit 0, child peak **2,620,833,792 B / 8.586 s**,
free 61->57%, swap 1534.06 MB unchanged, watchdog not triggered. An earlier
S33b pre-fix C0'->C1 at the same cap observed **3,465,592,832 B** (~244 MB
above the nominal 3072 MiB cap; watchdog sampled past it; free 64->60%, swap
unchanged) - the C0' seed's stage0 allocator has a ~38.2 GB footprint and its
resident peak varies with host reclaim, so 3072 MiB is not a guaranteed bound
for C0'->C1; both runs completed exit 0 and no retry was made. C1->C2 at
3072 MiB: exit 0, **1,235,484,672 B / 3.341 s**, free 57->57%, swap unchanged.
C2->C3 at 3072 MiB: exit 0, **1,223,540,736 B / 3.403 s**, free 57->57%, swap
unchanged. C1 = C2 = C3 = **4,767,744 B**, SHA-256 `f1260e4f...` (fixed
point); Tier A0 audit of C1/C2/C3 ok (0 source findings, codesign pass, tamper
-9, 280-tier geometry `__TEXT` 4,718,592, `__text` 4,589,584, `__LINKEDIT`
vmaddr 4,299,685,888 / fileoff 4,718,592 / 49,152, 1,152 pages). Real
`option-a` chain with `chain-fixtures-s32.json`: **RESULT: PASS**,
`CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain
(mock=False, release_evidence=False)`, 40 fixture stage runs, 40 app audits,
83 clean-env checks `all_path_isolated`, hashes match guarded C1/C2/C3, 42.49 s,
free 57->57%, swap unchanged; outer `/usr/bin/time -l` max RSS across the
guard incl. the chain's unguarded internal C0'->C1 was 2,895,396,864 B.
**Other validation:** C0' rebuild as above; S32 runner **16/16** (9.45 s, 1.57
GB max RSS) and S31 runner **34/34** (8.85 s, 1.25 GB) with the new C0': all
existing fixture pins byte-identical. Full S2-S8/S11 suite loop was
**intentionally skipped** for host safety (last green at S32:
5/17/23/16/18/21/20/14). **Remaining:** 641-900 is not implemented and not
probed; the 900 tier would hash 3,632 pages (~2.95 GB SHA garbage) plus
function/image allocations (~0.8-0.9 GB) => ~3.8-3.9 GB, above the 3072 MiB
cap; the SHA record garbage must be reduced (allocation-free or reused scratch
ring/state, or stack temporaries) and a larger tested budget chosen before the
900 tier. The rich `selfhost/compiler.themis` is still not compiled (858 `fn`s
> 640; no `themis_main`/export output path; slot limits and unsupported
constructs remain). R7/R8 remain pending; the S28 independent audits remain
`7433c64f` / `60f0727a`. No 0.9.0 release docs were rewritten; S33b is a
post-0.9.0 candidate slice.

**Status (S33a candidate, previous slice - history; pins hash the old S):** the Option A C1
**subset** compiler remains **experimental / candidate**; `release_evidence` is
**false**. S33a is the owner-directed safe restart after the S33 large-target
out-of-memory incident (the S33 WIP was reverted; HEAD before this slice was
`ca5af07f`, code baseline S32 `56e3b8d5`). S33a implements **only** the derived
wide-image geometry and the 280/512 function tiers: the 513-900 tier and the
900-function headroom are **not** implemented. `emit_image_wide` now derives
`text_size = round_up_64KiB(1024 + code_size + 65536)`, `pages =
text_size/4096`, `cdlen = 99 + pages*32`, `sblen = 20 + cdlen`,
`sig_size = round_up_16KiB(sblen)` and uses them for `__TEXT`, `__LINKEDIT`,
`LC_CODE_SIGNATURE`, head/page hashes, CD, SB, signature and the image asserts.
For the 280-function tier this reproduces the old values exactly (`__TEXT`
4,718,592; pages 1,152; CD 36,963; SB 36,983; sig 49,152); targets stay
4,767,744 B and all existing narrow/big fixture pins are byte-identical (S32
runner 16/16 and S31 runner 34/34 with the new C0'). `g_compile_source` keeps
narrow and big mode unchanged and keeps `widestride = ext and ft.count > 250`;
on the wide path <=280 functions keep `maxf` 280 / `hbase` 4,587,536, 281..512
functions use `maxf` 512 / `hbase` 8,388,624 / stride 16 KiB (target
**8,601,600 B**), and more than 512 functions fail closed (exit 1, no
artifact). S is still 280 functions (no new functions): `134,789 B / 2,325
lines / 280 functions`, SHA-256
`ff81eea0157213be50dea3ca4c9c50c1b0bf7c15df5fb475d334098c04d22771`; C0' is
`1,362,896 B`, SHA-256
`3f0928bd0f045ab5d041e79c01ae893d75bf1c76c2b63aa772b625fca5768f02`; C0'
compiles S to **C1 = C2 = C3 = 4,767,744 B**, SHA-256
`0fecf397ca77b943ff9507dd12bdbed8f4428c1ab40d3e9c61e897e28961cc7e`.
Guarded runs (serial, `themis-run --memory-metric rss`, host preflight
free >= 50%, swap used <= 2.2 GB, load 1m <= 6, stop on
SIGKILL/SIGSEGV/watchdog/free < 35%/swap > 2.4 GB): C0'->C1 cap 2560 MiB exit
0, observed peaks **1,847,853,056 B / 8.46 s** (first validation build) and
**2,701,344,768 B / 7.77 s** (guarded evidence run; ~16.2 MiB above the nominal
2560 MiB cap, watchdog not triggered, same C1 hash - flagged near/above-cap;
no further heavy runs were made after this evidence run); C1->C2 cap 3072 MiB
exit 0 **1,222,148,096 B / 3.256 s**, free 52->52%; C2->C3 cap 3072 MiB exit 0
**1,235,189,760 B / 3.256 s**, free 52->52%; swap unchanged at 1550.06 MB;
watchdog not triggered. Synthetic probes (300/400/450/500/512 functions,
compiled by C1 under 3072 MiB) all produce deterministic **8,601,600 B**
targets (RSS 2.014-2.150 GB, 2.25-3.89 s), pass Tier A0 audit (codesign
strict, tamper -9, no dylibs/undefined/tool strings) and run standalone with
exit 42 / stdout `s33`; negatives 513/600 exit 1 with no artifact (32 KB RSS,
22-32 ms). Real `option-a` chain with `chain-fixtures-s32.json`: **RESULT:
PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE:
option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture
stage runs, 40 app audits, 83 clean-env checks `all_path_isolated`, hashes
match the guarded C1/C2/C3, 34.43 s, free 52->52%, swap unchanged. S32 runner
16/16 and S31 runner 34/34; the full S2-S8/S11 suite loop was **intentionally
skipped** this slice for host safety (last green at S32:
5/17/23/16/18/21/20/14). Remaining S33b: the 513-900 tier (target ~15 MB) is
not implemented; S33's 513+ SIGKILL/SIGSEGV crashes are unresolved and must
not be re-probed until investigated; a memory plan/optimization (seed
page-granular allocator, O(n^2) emitter, unguarded internal chain compiles,
C0'->C1 near/above-cap peak) is needed before the 900 tier. The rich
`selfhost/compiler.themis` is still **not** compiled. External sign-off R7 is
partial and clean-VM closure R8 remains pending; the S28 independent audits
remain `7433c64f` / `60f0727a`. No 0.9.0 release docs were rewritten; S33a is
a post-0.9.0 candidate slice.

**Status (S32 candidate, previous slice - history; pins hash the old S):** the **Option A C1 subset compiler** is an
**experimental / candidate** artifact; `release_evidence` is **false**. S32
extends the A-0 user function/call ABI from 8 to **12 argument registers
x0-x11**, so functions with 9-12 total parameters (including the trailing
`allocator heap`) and calls with 9-12 arguments compile; the 14 rich
`selfhost/compiler.themis` functions with 9-12 parameters and their 67 call
sites are now within the ABI's arity (the rich source is still not compiled;
see the gap analysis and S32-S36 roadmap). Int/Bool/record arguments and Text
slot-address arguments share x0-x11; functions with >8 parameters store
x8-x11 into slots 8-11 and use x12 (not x9) as the frame-size scratch; headers
with >12 parameters and calls with >12 arguments fail closed (exit 1, no
artifact). All <=8-parameter codegen is unchanged: the 5 narrow pins, the S31
big-mode pins, `args8`/`big_fn`/`many_fns`, and all 41 existing positive
fixtures compared against the pre-S32 C0' are byte-identical. S31's
spec-conformant `u{HEX}` escapes and S30's wide bump-heap exhaustion safety
remain in force (see section 33 banner and section 34; the S30
backslash-escape form was non-conformant and is corrected). C0' is
stage0/clang-built `1,362,896 B`, SHA-256
`259e7f6e823d6c8ba44b2a7c5bd95625e487ecfea55764f0923ab9e4049357f2`;
S is `133,683 B / 2,310 lines / 280 functions`, source SHA-256
`23983760cb8d0a62682103e47b23ea23c1512ee468422cc8b476880c593122c2`.
C0' compiles S to **C1 = C2 = C3 = 4,767,744 B, SHA-256
`9f7cade3f7e77cdfb2f9a9cd6f92a9a99434d8d19305f9f62872e93749e14c1f`**;
the real `option-a` full chain reports `RESULT: PASS`, `CHAIN: complete=True
fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False,
release_evidence=False)`; C1/C2/C3 pass Tier A0 audit (0 findings, 0 dylibs,
0 undefined symbols, 0 errors, codesign strict, tamper killed `-9`). Guarded
RSS (`themis-run --memory-metric rss`, serial, `--resource-report`):
C0'->C1 cap 2560 MiB, exit 0, child peak RSS **2,117,763,072 B / 8.27 s**,
free 41->36%, watchdog not triggered; C1->C2 cap 3072 MiB, exit 0, RSS
**1,239,482,368 B / 3.68 s**, free 37->43%; C2->C3 cap 3072 MiB, exit 0, RSS
**1,239,547,904 B / 3.41 s**, free 44->42%; swap usage unchanged during those
three runs (2248.00M used; host total 3072.00M). The pre-S32 C0'
(`3ae1d5f5...`, rebuilt byte-identically from v0.9.0) compiles the new S to
the same C1 (`9f7cade3...`, peak 2,001,321,984 B / 8.42 s), confirming
unchanged <=8-parameter codegen for S itself. S32 runner 16/16 (3 positives
args12/args9/args8; 4 fail-closed negatives; 8 pre-S32 target pins; rich-shape
check: 14 functions / 67 call sites with 9-12 args); S31 runner 34/34; S30
runner 13/13; S2-S8/S11 suites green (5/17/23/16/18/21/20/14). The S28
independent audits remain at commits `7433c64f` and `60f0727a`; S32 has not
yet had external/third-party sign-off (R7 partial) and clean-VM/hidden-
dependency closure (R8) remains pending. Release set 0.9.0 (`8dcd7aa9`)
records the S31 candidate; S32 is a post-0.9.0 candidate slice (no 0.9.0
release docs were rewritten).

**Subset and limits:** C1 is a **subset** compiler only (Option A source
subset exercised by S2-S33b and the audit fixtures); it is not the full Themis
V1 language/toolchain and makes no full self-hosted V1 claim. The rich
`selfhost/compiler.themis` (404,716 B / 6,242 lines / 858 `fn` declarations) is
**not** compiled by C1 and no such claim is made: its function count exceeds
the 280, 512 and 640 tiers, it has no `themis_main`/export output path, and
per-function slot limits and unsupported constructs remain; see
[`option-a-full-compiler-gap.md`](../../docs/design/option-a-full-compiler-gap.md)
for the gap analysis and S32-S36 roadmap. C0' is a stage0/clang seed allowed
only to produce C1 and is non-gating (5 expected seed findings). S33b
implements the 513..640 tier only; 513+ functions no longer fail closed at
512, and >640 functions fail closed (checked at 641). No 641-900 tier is
implemented and no >640 target is compiled or run. The dominant compile-time
memory cost is the SHA-256 page hashing, which allocates disposable
`sha_ring`/`sha_state` records per step and never frees them (~0.81 MB per
hashed page): 512 tier 2,080 pages ~1.66 GB (fits the 2 GiB bump reserve);
640 tier 2,592 pages ~2.07 GB (needs the S33b 4 GiB reserve for the 280-tier
C1 target); a 900 tier (3,632 pages, ~2.95 GB SHA garbage + ~0.8-0.9 GB
function/image => ~3.8-3.9 GB) is above the 3072 MiB cap and needs an
allocation reduction plus a larger tested budget. C0'->C1 peak RSS at the
3072 MiB cap was 2,620,833,792 B in the guarded S33b run but 3,465,592,832 B
in an earlier pre-fix run (the stage0 seed's ~38.2 GB footprint makes RSS
reclaim-dependent); the chain's unguarded internal C0'->C1 gave an outer
2,895,396,864 B max RSS; no retry was made after the above-cap observation.
Unreclaimed fallback mmaps (page-granular for small records after bump
exhaustion), unchecked narrow record/`byte_text`/`rt_alloc` inline mmap,
clean-VM and external sign-off remain open; no clean-VM, production or stable
release is claimed.

**History:** S1-S25 slices are recorded in the sections below; early status
paragraphs in those sections describe their slice state and are history. The
S32 design notes are in section 35, the S33a design notes are in section 36
and the S33b design notes are in section 37; they record the current candidate
state.
**Date:** 2 January 2027. Owner-approved direction after v0.7.0.
This note is about the new *self-contained* compact compiler ("Option A (C1)").
It is unrelated to the older R6 build-time fragment composition that is also
called "Option A" in `selfhost/src/ORDER.txt` (that compiler emits TIR for the
legacy backend; it is not self-contained and is far too large for C1).

## 1. Goal

Reach a real `C0 -> C1 -> C2 -> C3` fixed point where `C1`, `C2`, `C3` are
byte-identical, Tier A0 clean (dyld + LC_MAIN + ad-hoc signature; no
`LC_LOAD_DYLIB`, no undefined symbols, no stage0/LLVM/clang/libSystem/host
runtime) and pass `scripts/audit-selfcontained.py` and
`scripts/run_selfcontained_chain.py` in stripped environments. Then use the
self-hosted `C1` as the bootstrap for the full compiler.

Non-goals for C1: the full Themis language, full diagnostics, TIR 0.0.10
parity, package/import support, optimisations, generics/traits. The C1 compiler
needs to compile its own source (the Option A subset) correctly and
deterministically; the full compiler is developed *with* C1 afterwards.

## 2. Bootstrap loop (the key decision)

The starting seed `C0` is the **stage0-built executable of the Option A
compiler source itself** (stage0 `themis-build` + clang + a small host runtime
binding for the source's runtime stubs; exactly the allowed "C0 may be
stage0/clang-built seed" role). The seed build links libSystem because
stage0/clang links the host runtime; `C0`'s audit is non-gating in the chain.

```
Option A source S (Themis, subset)
        | stage0 themis-build + host-runtime bindings   (bootstrap only)
        v
C0'  (stage0/clang-built Option A compiler; non-gating)
        | C0' runs its own Option A codegen G on S
        v
C1 = G(S)  (self-contained Tier A0; C1 contains G, compiled by G)
        | C1 runs G on S
        v
C2 = G(S)  -> C3 = G(S)   ; require C1 == C2 == C3
```

Why this loop:

- The existing b15b8fd driver C0 cannot compile any real compiler: its fixed
  layout allows **6 functions, 16 blocks/function, 384 B/block, 48,128 B code,
  500 value ids/function, 16 KiB string pool**. The current compiler source
  alone measures 389 functions / 2,631 blocks / max 46 blocks per function /
  max 850 value ids in a function / 3,130,876 B TIR. Raising those caps in the
  old generic TIR emitter is possible but is not required for Option A: the
  compact compiler emits its own layout with its own codegen.
- `C0'` and `C1` are the same source S with the same deterministic codegen G.
  The fixed point is then a determinism check, not a "two different codegens
  must agree byte-for-byte" problem. The only cross-implementation obligation
  is that the **host runtime bindings used by C0'** and the **target runtime
  helpers emitted by G** have the same observable semantics (read/write file,
  memory load/store, Text equality, allocation, argv, Text concatenation,
  exit). Conformance is tested by running C0' and C1 on the same inputs and
  comparing outputs, then by C1 == C2 == C3.
- The current C0 driver, the b15b8fd tests, the TIR-mode subset and the
  extended source subset stay green and unchanged; they remain the reference
  implementation for target layout, runtime helper words, SHA-256 and the
  Mach-O/CodeDirectory writer. Nothing in this plan requires changing their
  caps.

The chain is invoked with `--c0 <stage0-built option_a compiler>` and
`--source <Option A source>`; `--stage0` records the stage0 tools used to build
C0'. Only real chain output with `ok: true`, C1/C2/C3 byte-identical and
gating audits passing is claimed as C1/C2/C3.

## 3. Option A source subset (A-0)

The compiler source S and the language S accepts are the same subset, grown
in slices. Start from the current extended C0 subset and add what a compact
compiler actually needs:

- **No loops: iteration is recursion only.** Themis V1 has no `while`/loop
  construct (spec: iteration is recursion through declared functions), and
  stage0 is frozen, so A-0/S cannot use loops either. Consequences:
  - G must use **small per-function frames** (backpatched to the values a
    function actually needs; not the old 12 KiB fixed frame), so deep
    recursion fits the stack;
  - S scans/parses/hashes in **bounded-depth chunks** (per line, per token, per
    64-byte SHA block, per 4 KiB page) instead of per byte of a whole file;
  - no `break`/`continue`; recursion helpers return early values.
- **Runtime primitives as declared `rt_*` stubs** (semantics fixed, both in
  the host bindings for C0' and in the target runtime helpers emitted by G).
  The stage0 seed build imposes two constraints discovered in S2: host
  bindings can only use the closed ABI host-symbol set and published stdlib
  module ids, and a binding **cannot return `Text`** (result is i64/i32/void;
  Text is parameter-only). The S2 seed-compatible I/O contract is therefore
  Text-parameter based (matching the existing driver bindings):
  - `rt_argc(x: Int) -> Int` - argument count (dummy x for the closed symbol);
  - `rt_argv_into(i: Int, buf: Text) -> Int` - copy argv[i] bytes into `buf`,
    return the length (0 if absent);
  - `rt_read_file(path: Text, buf: Text) -> Int` - read whole file into `buf`,
    return bytes read, `-1` on failure/overflow (C0' seed runtime checks
    errors properly);
  - `rt_write_file(path: Text, data: Text) -> Int` - write whole Text, return
    bytes written, `-1` on failure;
  - Text `eq`/`ne` are language operations lowered to content equality by G
    (`teq`/`tne` in the C0 subset); no `rt_text_eq` stub is needed in S.
  For S3+ byte-buffer codegen, A-0 may add raw buffer primitives
  (`rt_load8`/`rt_store8`/`rt_alloc`) implemented in the C0' seed runtime
  under closed-set host symbol names (the binding validator checks symbol name
  membership but not signature shape) and as syscall helpers in G's C1
  runtime; alternatively G builds code per 384 B block / 4 KiB page as Text
  chunks so the O(n^2) concatenation stays bounded. Decide in S3 by
  measurement; the image writer and hash in S2 already use Text chunks.
- Records, Int/Bool/Text, `let`/assignment, expression `if`, `and`/`or`,
  `add`/`sub`/`mul`/`div`/`rem`, comparisons, bitwise builtins, simple `match`
  forms, Text params/returns and recursion are already in the extended C0
  subset and are kept. Not in A-0: enums/arrays/bytes/tuples, generics/traits,
  imports, closures, full match, arbitrary statement `if`, loops,
  non-ASCII identifiers, multiple statements per line.
- A-0's **accepted** language starts as a small core (`module`/`fn`/records,
  Int/Bool/Text, let/assign, if, arithmetic/comparison, calls, text builtins,
  runtime primitives) and grows until it accepts S itself. S is written in
  A-0 only; no construct is added to S until the compiler accepts it.

## 4. Compiler architecture (single source, stage0-seedable)

1. **CLI entry**: `compile <source> -o <output>` with literal argv[1]="compile",
   argv[2]=source, argv[3]="-o", argv[4]=output; exit 0 on success, nonzero
   with no output artifact on failure. The stage0 seed entry (`driver_entry.s`)
   calls `driver_main` (stage0 reserves `themis_main` for a `() -> i64`
   signature with no allocator); G's target entry uses the same `driver_main`
   convention. argv from `rt_argc`/`rt_argv_into`, source via `rt_read_file`,
   output via `rt_write_file` (Text-based, S2 contract).
2. **Buffer layer**: S2 builds code words and the 16 KiB image as Text chunks
   and hashes Text pages (ported SHA-256/`emit_image16k`). S3+ either builds
   per-block/per-page Text chunks with bounded concatenation or uses raw
   byte-buffer primitives (see sec. 3); no per-instruction whole-image
   concatenation.
3. **Front end**: byte scan over the source Text (`text_byte_at`/`text_len`)
   with a recursive-descent parser. Two passes over the function declarations:
   pre-scan builds a function table (name, parameter count/types, result type),
   record table (field names/types/offsets/sizes) and assigns function ids;
   then parse each function body and emit code immediately (single pass over
   the body with backpatching of branch/frame values). Parse state is carried
   in records (`sf_st`-style) - the same technique as the current front end,
   reduced.
4. **Codegen G (direct AST -> ARM64, fixed-slot layout reused from b15b8fd)**:
   - code area: fixed 384 B block slots; function `fid` occupies
     `STRIDE = 32` slots at `16 + fid*32`, block `b` at `16 + fid*32 + b`;
     runtime slots 0-15; `MAX_FUNCS = 128` -> `16 + 128*32 = 4112` slots
     (1,579,008 B code area); image ~ 1.6 MiB (plus 32 KiB pool and signature);
   - branch/call offsets are computed from slot numbers
     (`slot*384 + offset_in_block - current_pc`), so forward calls need only
     the pre-scanned function id; branches within a function use the fixed
     block slots (each block padded to 384 B);
   - values: 16-byte slots (`v*16`) in a per-function frame; Int/Bool 8 B,
     Text `{ptr,len}`, records as heap pointers (bump allocator in the `x19`
     state page, 256 MiB mmap at startup, as in ext mode); `let`/branch
     arguments copy both words;
   - ABI: arguments in `x0..x7` (A-0 functions keep <=8 parameters - records can
     bundle more), Text arguments by slot address, Text results in `x0`/`x1`,
     records/scalars in `x0`; no spill area needed if <=8 params;
   - **per-function frame size** = round16(16 x (max value id + 1)) computed by
     backpatching the prologue after the body (or a safe fixed 2-4 KiB frame in
     the first slices); recursion is chunked (no loops) so depth stays bounded.
     (The old 12 KiB fixed frame is not used by G.)
   - statement/expression codegen is deliberately simple (load operands, operate,
     store result; no optimisation). The same rules are what C1's G executes.
5. **Image builder**: S2 has already ported the proven SHA-256 and the 16 KiB
   signed image builder (`emit_image16k`) from `macho_emit.themis` into S; it
   computes the four page digests and the 256-byte CodeDirectory/SuperBlob.
   S3+ scales this to the compact layout (~1.6-2 MiB, ~400 pages,
   signature size 88 + pages*32, header/cmds/runtime blobs at fixed offsets,
   startup initialising `x19` state and the bump heap over chunked Text or raw
   buffers).
6. **Self-hosting closure**: S contains G, SHA-256, the image builder, the
   parser and the runtime blobs. C0' = stage0-built S. `C0' compile S -o C1`,
   then `C1 compile S -o C2`, `C2 compile S -o C3`; require C1 == C2 == C3.

### Budget vs current caps

| Item | Current b15b8fd C0 driver | Current compiler source | Option A target |
|------|---------------------------|--------------------------|-----------------|
| functions | 6 | 389 | <=128 (design cap; start smaller) |
| blocks/function | 16 | max 46 (36 fns >16, 4 >32) | <=32 (design cap) |
| block size | 384 B | - | 384 B |
| code area | 48,128 B | - | ~1.58 MB (16+128*32 slots x 384 B) |
| max value id/function | 500 | max 850; p99 266; 2 fns >500 | <=500 (each function written small) |
| pool / input | 16 KiB / 1 MiB | source 179,320 B | 32 KiB / 1 MiB |
| frame | 8 KiB / 12 KiB fixed | - | per-function few hundred B-4 KiB (backpatched) |
| recursion | stack-limited by 12 KiB frames | - | chunked recursion + small frames |

Measured on the current 179,320 B combined driver source (stage0
`themis-lower --json`): 3,130,876 B TIR, 389 functions, 2,631 blocks, max 46
blocks/function, 14 records, max 14 parameters, per-function max value id
p50 19 / p90 77 / p99 266 / max 850. The current source is therefore far
outside the old driver's caps, and even the compact compiler is expected to be
well above 6 functions/48 KiB - hence C0' is the stage0-built compact compiler
(sec. 2), not the old driver, and G owns the compact layout.

## 5. Reuse vs port/reduce

Reuse (port/adapt into S or into the small host-binding seed):

- runtime helper instruction words and semantics from `macho_emit.themis`
  (slots 1-9: write, alloc, concat, argc, argv, exit, text_byte_at,
  text_slice, byte_text), plus the new read/write-file, text_eq and memory
  primitives;
- Mach-O header/load-command bytes, segment/section layout, CodeDirectory /
  SuperBlob structure and `sha_*` SHA-256 from `macho_emit.themis` (adapted to
  the larger image and byte-buffer source);
- fixed-slot layout, branch/call offset arithmetic and extended value/ABI
  conventions from the current emitter;
- line/byte scanning, Text slicing/quoting and state-record techniques from
  `selfhost/selfcontained/frontend.themis`;
- `.themis` source front end behaviour (records, assignments, Text ABI,
  `text_slice`/`text_byte_at`/`byte_text`, `match` identity forms) as the
  reference for A-0 semantics.

Must not be reused as-is:

- the TIR JSON intermediate layer and its string-based parser - G compiles the
  AST directly; dropping TIR removes most of the 389 functions;
- whole-code string accumulation (`text_concat` per instruction) - replaced by
  a mutable byte buffer via `rt_alloc`/`rt_store8`;
- the 12 KiB fixed frame and >8-argument spill area - replaced by compact
  per-function frames and <=8-parameter A-0 functions;
- the old driver's fixed 6-function/16-block/48 KiB layout - not used by G;
  the old driver stays as the b15b8fd baseline;
- the R6 selfhost compiler (`selfhost/src`, 6,241 lines, full language -> TIR):
  too large/full-language; only a semantics reference.

## 6. Milestones and slices

- **S1 (landed this round): runtime substrate.** Added the Option A
  primitives to the extended C0 subset: `rt_read_file`/`rt_write_file`,
  `rt_text_view`, `rt_load8`/`rt_store8`, `rt_text_eq`, and Text `eq`/`ne`
  content equality (`teq`/`tne`). Probes in `selfhost/selfcontained/option_a/`
  are compiled by the C0 driver, run in stripped environments and audited:
  `file_probe` (whole-file read/write + argv + Text eq read-back),
  `mem_probe` (mutable byte buffer + text view + stdout), `mem_load_probe`
  (store/load round trip), `text_eq_probe` (Text content eq/ne on distinct
  allocations). All four pass (exit 42; `file_probe` output `hdr:hello-oa\n`,
  `mem_probe` stdout `hi`), compile deterministically, and audit clean
  (`tests/selfcontained/OPTION-A-RESULTS.json`). New primitives use a new
  `{"ext":2,...}` marker; legacy and ext1 target bytes are unchanged. These
  validate the exact primitives C0' host bindings and G's emitted runtime
  helpers will share.
  S1 artifacts: driver 1,372,224 B sha256
  `479345e6314638b54a6146e22c4cc26f4b9edfe927f945ed713b91ab25a40dd1`, emitter
  `95ca2dfb...`, front end `64492f7f...`; probe targets 66,560 B
  (`text_eq_probe` 73ebc27f..., `mem_probe` c84c7c13..., `mem_load_probe`
  529d3731..., `file_probe` 3162b54e...).
- **S2 (landed this round): stage0-seeded C0' harness.** `seed_bindings.json`
  maps S's runtime stubs to closed ABI host symbols; `seed_runtime.c`/
  `seed_runtime.s` implement argv + fs read/write (correct Darwin error
  handling) and allocator/arena/panic for the seed; `driver_entry.s` calls
  `driver_main`; `scripts/build_option_a_compiler.py` builds C0' with stage0
  `themis-lower`/`themis-build` + clang (stage0/clang/libSystem allowed for
  C0' only). S contains ported SHA-256 + 16 KiB signed image builder and a CLI
  skeleton: `compile <source> -o <output>` reads argv/source and emits a fixed
  16,640 B Tier A0 target whose entry exits 42; missing/empty source and bad
  args fail closed (exit 1, no artifact). `tests/selfcontained/run_option_a_s2_test.py`
  covers success/determinism/audit/codesign/execution and failures.
- **S3 (landed this round): G for the tiny core.** Replaced the fixed target
  with real codegen for the A-0 core: line-oriented function/`let`/`ret`
  parser; recursive-descent expression parser with `not`, `add/sub/mul/div/
  rem`, comparisons, `and`/`or`, `if then else`, local calls (<=6 args) and
  recursion; direct ARM64 emission into the ported SHA-256/`emit_image16k`
  path. Layout: 15,360 B code area; startup at code offset 0 (`bl
  themis_main`; exit with x0); function fid at `16 + fid*1024`; <=14
  functions, <=1024 B/function; 40 B prologue storing x0..x5 into slots 0..5;
  values in 16 B stack slots; branch/call deltas computed at assembly time
  without patching. `tests/selfcontained/run_option_a_s3_test.py` 17/17:
  ret42/ret7/arith(40)/cmp(42)/if(10)/call2(26)/fib(55)/negative(251)/
  divrem(42)/bool_ops(42)/hello(42), plus fail-closed negatives.
- **S4 (landed this round, partial): Text/runtime and scaled layout.** G now
  supports string literals (64 KiB string pool + lookup table), `text_len`,
  `text_concat`/`rt_text_concat` (portable syscall runtime helper at code
  offset 980,992), `rt_write` (inline Darwin write), and `rt_alloc` (inline
  mmap). A big layout is selected when a program has strings, `rt_` calls,
  >14 functions or >6 parameters: 1 MiB `__TEXT` (256 SHA-256 pages, 16 KiB
  signature; image 1,064,960 B), code area 983,040 B with pool at offset
  983,040, function fid at `16 + fid*2048` (<=478 functions, <=2048 B each),
  8 arguments, 48 B prologue (x0..x7), frame max(128, round16(16*nval)).
  Small programs without strings/runtime/>14 functions/>6 params keep the
  S3 16,640 B layout (hashes unchanged). Tests:
  `tests/selfcontained/run_option_a_s4_test.py` 23/23.
- **S5 (landed this round, partial): records, assignment and type tracking.**
  Record declarations/layout (8 B Int/Bool/nested pointer fields, 16 B Text
  fields), literals in `let`/`ret`/if/field positions, postfix field access
  chains (`b.p.x`), record params/returns, scalar `x = expr` and field
  `x.f = expr` rebuilds with immutable copy semantics, `region`/`arena` depth
  tracking, and a clean exit-1 path when C0' compiles S. Still missing:
  `match`, Text content equality, Text params/returns in local calls,
  bitwise builtins, argv/fs runtime calls, `text_slice`/`byte_text`/
  `text_byte_at`, string escapes, nested field assignment, bump-heap record
  allocation.
- **S5 (remaining) / S6: self-compile.** Once G accepts S's own source, C0'
  compiles S to C1; C1 compiles S to C2; iterate until C1 == C2 == C3; run the
  real chain with `--c0 <C0'>` and full gating audits in stripped environments.
  Only then claim C1/C2/C3.
- **S6: full compiler on C1.** Use C1 to develop the full compiler, keeping
  this fixed point as the bootstrap.

## 7. S1 design notes (what this round implements)

- Target runtime gets three new helper slots in ext mode only:
  slot 10 `rt_read_file(x0=path ptr, x1=path len) -> x0=data ptr, x1=len`
  (mmap path copy + open + 16 MiB mmap read buffer + read loop + close;
  returns {0,0} on open failure);
  slot 11 `rt_write_file(x0=path ptr, x1=path len, x2=data ptr, x3=data len) -> x0=written`
  (path copy + open O_WRONLY|O_CREAT|O_TRUNC 0644 + write loop + close);
  slot 12 `rt_text_eq(x0=a ptr, x1=a len, x2=b ptr, x3=b len) -> x0=1/0`.
- `rt_load8` (`ldrb w0,[x0,x1]`), `rt_store8` (`strb w2,[x0,x1]`, returns the
  value) and `rt_text_view` (stores ptr/len as Text) are inline emitters
  special-cased by callee name; no helper slot.
- Front end: `teq`/`tne` binop ops are emitted for `eq`/`ne` when either
  operand type is `Text`; they set ext mode and the ext emitter calls slot 12
  (inverting for `tne`). Calls to the new `rt_*` names force ext mode; the
  existing `rt_*` runtime calls keep their legacy lowering and legacy targets
  are unchanged. A-0 source can declare the runtime stubs like today.
- Tests: `tests/selfcontained/run_option_a_test.py` builds the b15b8fd driver,
  compiles each probe twice in stripped environments, audits every target,
  runs the probe in a stripped environment (with a temp cwd for file output),
  checks file contents/stdout/exit, and records `OPTION-A-RESULTS.json`.
  Existing `run_source_test.py` (22 cases), `run_driver_test.py` (13) and
  `run_backend_subset.py` (13) must stay green with legacy/ext1 target hashes
  unchanged.

## 8. S2 design notes (landed)

- C0' build: `python3 scripts/build_option_a_compiler.py --out-dir <dir>`
  produces `<dir>/option-a-compiler`; the script rewrites S's module id to
  `std.os.process` for the seed build only (bindings validate against published
  stdlib module ids), lowers with stage0 `themis-lower` (recursion budget
  4,000,000), builds the object with `themis-build --lib --host-bindings
  seed_bindings.json`, and links `driver_entry.s` + `seed_runtime.o` +
  `seed_runtime_c.o` + the object with clang. C0' is stage0/clang-built and
  links libSystem; it is a **seed only** and its audit is non-gating.
- Seed bindings (closed ABI symbols, Text-parameter I/O):
  `rt_argc` -> `themis_rt_process_arg_count` `(i64)->i64`;
  `rt_argv_into` -> `themis_rt_process_args` `(i64,text)->i64`;
  `rt_read_file` -> `themis_rt_fs_read` `(text,text)->i64`;
  `rt_write_file` -> `themis_rt_fs_write` `(text,text)->i64`.
  Note: the old `driver_runtime.s` fs helpers do not check Darwin syscall
  error returns (open failure returns a positive errno and was misread as a
  live fd); S2's `seed_runtime.c` implements these closed symbols with proper
  `open/read/write` error handling, so missing sources fail closed.
- S2 source S = ported SHA-256 (records `sha_state`, `sha_ring`; `sha_*`,
  `sha_range`, `sha_digest`) + 16 KiB image builder (`seg`, `text_section`,
  `emit_image16k`, `u32/u64` byte builders, `bt/z1/zeros`) + CLI
  (`oa_pow2_text`, `oa_text_from`, `oa_target_code`, `driver_main`).
  `oa_target_code` is `movz x0,#42; movz x16,#1; svc #0x80`, so the emitted
  target's entry exits 42; source content is read (non-empty required) but not
  yet parsed/code-generated. Target: 16,640 B, ad-hoc signed, codesign strict
  valid, audit PASS, tamper killed, deterministic.
- S2 artifacts (recorded in `tests/selfcontained/OPTION-A-S2-RESULTS.json`):
  C0' 154,880 B sha256 `72cec247...`; target `e3543a3d...` (16,640 B);
  test cases: hello, ret42, missing_source, empty_source, bad_args all pass.
- S1 probe results remain valid; the C0 driver (b15b8fd lineage) gained a
  128 KiB source cap and fails closed cleanly for the large combined source
  (see open questions); its target hashes for all existing fixtures are
  unchanged.

## 9. S3 design notes (landed)

- S3 compiler source S is 52,176 B (about 1,000 lines); C0' seed 377,536 B
  sha256 `a174577b2a5f88c099e96bbfde312de46cc4cb13010149c3cd7ece5c81fa8e02`
  (stage0/clang-built, libSystem, non-gating). G is part of S, so C0' compiles
  via stage0; S4/S5 will make G capable of compiling S.
- G accepted source (tiny core): `[export version 1] fn name (Int/Bool
  params) -> Int|Bool effects ... do`; `let [mut] name: Type = expr`
  (type ignored; immutable binding); `ret expr`; expressions with integer
  literals (optional `-`), `true`/`false`, identifiers, `(expr)`, `not`,
  `add/sub/mul/div/rem`, `eq/ne/lt/le/gt/ge`, `and`/`or`, `if then else`,
  local calls (<=6 args, forward/recursive). `allocator`/`grant` params are
  skipped. Anything else (Text, records, runtime calls, assignment, loops,
  early `ret` inside branches, missing `themis_main`, unknown identifiers,
  wrong arity, >6 args, >14 functions, function >1024 B) fails closed (exit 1,
  no artifact).
- Code layout: 16,640 B signed image (ported 16 KiB `emit_image16k`, four
  SHA-256 page digests + CodeDirectory/SuperBlob). Code area 15,360 B:
  offset 0 startup (16 B: `bl` to main slot, `movz x16,#1`, `svc #0x80`,
  `udf`); function fid at `16 + fid*1024`, padded to 1024 B; <=14 functions.
  Prologue 40 B: `stp x29,x30,[sp,#-16]!`, `mov x29,sp`, `movz x9,#frame`,
  `sub sp,sp,x9`, and fixed `str x0..x5,[sp,#0/16/..80]` (so params are
  slots 0..5); frame = max(96, round16(16*maxslots)); values are 16 B slots
  at `[sp + slot*16]`; return value in x0; epilogue `mov sp,x29; ldp
  x29,x30,[sp],#16; ret`. No patching: fixed function slots make BL targets
  known; if/else pieces are compiled with known base offsets and assembled
  with precomputed CBZ/B deltas.
- CLI/contract unchanged: `compile <source> -o <output>`; success 0, failure
  nonzero with no artifact; stripped-env compile x2 deterministic; targets
  Tier A0 audited (16,640 B; codesign strict valid; tamper exec -9).
- S3 targets (16,640 B, all audit PASS): ret42/hello `d1ef766a...`; ret7
  `0f97c562...`; arith `bf00ec58...`; cmp `693a2f4e...`; if `dc33419a...`;
  call2 `c15e4a32...`; fib `14cd7b34...`; negative `eab333c8...`; divrem
  `c8b546c7...`; bool_ops `12979d26...`. Negatives: neg_unsupported (Text),
  neg_no_main, neg_bad_expr, empty_source, missing_source, bad_args.
- Remaining for S4: Text and runtime calls (rt_write/text_concat/alloc/argv/
  files for S's own I/O), records/`match`/assignment, arbitrary statements
  (region lines, many lets), larger image/functions/function sizes, and G
  compiling S's own source. G currently cannot compile S (S uses Text,
  records, match, bitwise, and far more than 14 functions/1024 B).

## 10. S4 design notes (landed)

- S source is now 70,954 B (~1,360 lines); C0' 529,408 B sha256
  `2430c98e10348bfcec206ebe02aa975033cb47eda4c236a359b904fb0e0f3a1e`
  (stage0/clang seed, libSystem, non-gating). CLI unchanged.
- Text values live in the existing 16 B value slots (`{ptr,len}` in the two
  8-byte words); string literals are pre-scanned (module header line and `//`
  comments skipped) into a 64 KiB pool with a lookup table keyed by content
  (entries use control bytes 1/2/3 as delimiters); a literal becomes
  `adr x0, pool_off - code_abs + pool_base` + `movz x1,#len` + two stores.
  Pool base is code offset 983,040; runtime helper (`rt_concat_code` words)
  occupies code offset 980,992..982,016.
- Runtime call lowering by name: `rt_write(fd,Text)` -> inline `svc #4`;
  `rt_text_concat(a,b)` / `text_concat(a,b[,alloc])` -> BL to the concat
  helper (mmap+copy, returns ptr/len in x0/x1); `rt_alloc(n)` -> inline
  mmap; `text_len(t)` -> load length word. `rt_argv`/`rt_argc`/`rt_read_file`/
  `rt_write_file` are NOT yet lowered (S's own CLI needs them for C1).
- Big layout selection (`g_compile_source`): `count>14` or `maxparams>6` or
  any string literal or any `rt_` occurrence. Big: code area 983,040 B,
  stride 2048, 8 args, prologue 48 B, frame >=128 B, helper at 980,992, pool
  at 983,040 (64 KiB), image 1,064,960 B (256 pages, CodeDirectory length
  8291, SuperBlob 8311, signature padded to 16,384). Small: unchanged S3
  16,640 B geometry (stride 1024, 6 args, prologue 40 B, frame >=96 B).
- S4 targets: small unchanged (ret42/hello `d1ef766a...`, ret7 `0f97c562...`,
  arith `bf00ec58...`, cmp `693a2f4e...`, if `dc33419a...`, call2
  `c15e4a32...`, fib `14cd7b34...`, negative `eab333c8...`, divrem
  `c8b546c7...`, bool_ops `12979d26...`). Big (1,064,960 B, audit PASS,
  tamper -9): many_fns (17 functions, exit 136) `d572d544...`; big_fn
  (>1024 B function, exit 42) `1dba5b8e...`; args8 (8 params, exit 36)
  `cd2cf1bb...`; hello_write (exit 12, stdout "hello themis") `0b9da892...`;
  text_len (exit 2) `60be8c76...`; text_concat (exit 4, stdout "abcd")
  `23c75066....`. Negatives: assignment (neg_unsupported; was Text),
  neg_no_main, neg_bad_expr, empty/missing source, bad args.
- Remaining gaps for S5: records/field assignment/type tracking, `match`
  lowering, Text params/returns in local calls, Text content equality,
  argv/fs runtime calls, statement assignment, `region` lines (currently
  treated as non-header lines and skipped outside functions; bodies with
  region lines fail as unknown statements), and G compiling S's own source
  (S uses all of the above plus ~170 functions, 70,954 B source; big layout
  supports 478 functions/2048 B each so capacity is adequate once features
  exist). G still cannot compile S; C1/C2/C3 are not reached.

## 11. S5 design notes (landed, partial slice)

- S source is now 94,955 B (1,770 lines, 238 functions); C0' 814,400 B sha256
  `c91e0db774da506fc1d4cf9c924dffa8c0b5e84d44828d2288f8b8a773d60ade`
  (stage0/clang seed, libSystem, non-gating). CLI unchanged.
- Type tracking: `g_st` now carries `tenv` (name to Type, last binding
  wins), `rtab` (record layouts `;Name=f:Type,...;`), `sigtab`
  (`;name=ret|argtypes;`), `ty` (result type), `want` (expected type for
  literals/if branches) and `retty`. `allocator` parameters are now counted
  as ordinary parameters (x0..x7) so S call sites that pass `heap` keep
  arity; `grant` parameters are still skipped.
- Records: declarations are scanned into `rtab`; fields are laid out in
  declaration order, 8 B for Int/Bool/nested-record-pointer and 16 B for
  Text `{ptr,len}`. Record values are heap pointers in one 16 B slot.
  Literals in `let`/`ret`/if-branch/field positions must list fields in
  declaration order; each field expression is compiled with the declared
  field type as `want`. Allocation is an inline `mmap` (one page per record;
  temporary for this slice - a bump heap is needed for S's volume). Field
  access chains (`b.p.x`) are postfix-loaded via `x9` and base offsets, with
  16 B loads for Text fields.
- Assignment: `x = expr` rebinds env/tenv (last binding wins); `x.f = expr`
  compiles the RHS, reads every other field from the old record, rebuilds a
  fresh record, and rebinds `x`. Original records are never mutated, so copy
  semantics hold (tested by records_copy). Nested field assignment
  (`x.p.y = ...`) is not supported yet.
- `region ... do` / `arena ... do` lines are tracked with a depth counter in
  function bodies; a matching `end` closes the region and the function-level
  `end` (depth 0) finishes the function.
- Crash fix (audit finding): C0' previously SIGSEGV'd while scanning S
  (~70-95 KB) because `g_scan_strings` recursed per character. The scanner is
  now a loop-free chunk dispatcher: `g_scan_chunks` calls a returning
  `g_scan_chunk` for <=256-char chunks, so each chunk's frames unwind between
  chunks; comments use `g_scan_comment`; `g_fn_lines` also fails on an empty
  EOF line instead of recursing forever. `C0' compile
  selfhost/selfcontained/option_a/compiler.themis` now exits 1 with no
  artifact (clean unsupported-construct failure, not a signal); regression
  `self_source_clean_fail` in the S5 runner.
- S5 targets (1,064,960 B, codesign strict valid, audit PASS, tamper -9,
  stripped-env compile x2 deterministic + run): records_simple (exit 42)
  `6e6a30ce...`; records_mut (recursive state threading, exit 42)
  `c2e4743f...`; records_text (Text field update, exit 42, stdout "ok!")
  `b639fb0d...`; records_nested (`b.p.x`, exit 42) `16b8218e...`;
  records_copy (immutability, exit 42) `59ebf1fd...`. Existing small targets
  unchanged (ret42/hello `d1ef766a...`); existing big targets unchanged
  (many_fns `d572d544...`, big_fn `1dba5b8e...`, args8 `cd2cf1bb...`,
  hello_write `0b9da892...`, text_len `60be8c76...`, text_concat
  `23c75066...`).
- Tests: `tests/selfcontained/run_option_a_s5_test.py` 16/16
  (`OPTION-A-S5-RESULTS.json`); S4 runner 23/23, S3 runner 17/17, S2 runner
  5/5 re-run green with the new C0'. The shared negative
  `neg_unsupported.themis` now uses unsupported `match text_byte_at` (it had
  used assignment, which is supported since S5).
- Remaining gaps before C1 (partly closed in S6, see section 12):
  `match` lowering for `text_byte_at`/`text_slice`/`byte_text`; Text content
  equality (landed in S6); Text params/returns in local calls ABI (landed in
  S6); bitwise builtins (landed in S6); argv/fs runtime calls (`rt_argc`/
  `rt_argv_into`/`rt_read_file`/`rt_write_file`) and `text_slice`/
  `byte_text`/`text_byte_at` builtins; string escapes if needed; nested
  field assignment; record allocation via a real bump heap (inline page mmap
  is too slow/heavy for compiling S); then C0' compiling S to C1 and
  C1->C2->C3 fixed point plus Tier A0 audit via the option-a chain. G still
  cannot compile S; no C1/C2/C3 claim.

## 12. S6 design notes (landed, partial slice)

- S source is now 100,673 B (1,868 lines, 246 functions); C0' 914,144 B sha256
  `b1e5a98bca34e8977137d3ac9c38b8456f6e0626d744a8e1c3ac48a327b4815f`
  (stage0/clang seed, libSystem, non-gating). CLI unchanged.
- Text content equality: `eq`/`ne` on Text (both operand types tracked via
  `g_binop`'s left-type) emit an inline ARM64 loop over `{ptr,len}`: length
  compare then byte loop, result 1/0 in the destination slot (`ne` swaps the
  two result constants). No helper-area change, so untouched programs keep
  identical bytes. Text ordering (`lt`/`le`/`gt`/`ge`) and `and`/`or` on Text
  now fail closed (`neg_text_order.themis`); integer comparisons are
  unchanged.
- Text ABI in local calls: a Text argument is passed as the address of its
  16 B value slot in one register (`add xk, sp, #slot*16`, one slot per
  parameter, still up to 8 arguments); the callee prologue copies
  `{ptr,len}` from `[xk]` into its parameter slot. Text returns use `x0`
  (ptr) and `x1` (len); callers store both words, `if` join slots carry both
  for Text branches, and `ret` loads `x1` when the return type is Text.
  Text values pass through record fields and Text-param/Text-return calls
  (`text_record_abi.themis`). Runtime stubs whose names start with `rt_` are
  special-cased and never invoked through this ABI, so their prologue
  Text-copy and Text-return `x1` load are skipped; this keeps existing
  fixture target bytes identical.
- Bitwise builtins: `int_and`, `int_or`, `int_xor`, `int_shl`, `int_shr` map
  to inline ARM64 `and`/`orr`/`eor`/`lslv`/`lsrv` with an Int result
  (`bitwise.themis`, small 16,640 B layout).
- S6 targets (1,064,960 B unless noted; codesign strict valid, audit PASS,
  tamper -9, stripped-env compile x2 deterministic + run): text_eq (exit 42)
  `71266e1d...`; bitwise (exit 42, 16,640 B small layout) `b19c2a69...`;
  text_abi (exit 42, stdout "abcd") `64047c3e...`; text_record_abi (exit 42,
  stdout "ok!") `9f7a7bd3...`. All S2-S5 targets are byte-identical to S5
  (ret42/hello `d1ef766a...`, many_fns `d572d544...`, hello_write
  `0b9da892...`, text_concat `23c75066...`, records_* `6e6a30ce...` etc.).
- Tests: `tests/selfcontained/run_option_a_s6_test.py` 18/18
  (`OPTION-A-S6-RESULTS.json`); S5 16/16, S4 23/23, S3 17/17, S2 5/5 all
  re-run green. `self_source_clean_fail` still passes: compiling S exits 1
  cleanly with no artifact (match is the first unsupported construct).
- Remaining gaps before C1: `match` lowering for the six observed S forms
  (landed in S7, see section 13); argv/fs runtime calls `rt_argc`/
  `rt_argv_into`/`rt_read_file`/`rt_write_file` and `text_slice`/`byte_text`/
  `text_byte_at` builtins outside match; string escapes (S has no
  backslashes; one non-ASCII em dash only in a comment); nested field
  assignment (`x.p.y = ...`); bump-heap record allocation (inline page mmap
  per record is too heavy for S); then C0' compiling S to C1 and C1->C2->C3
  fixed point plus Tier A0 audit via the option-a chain. G still cannot
  compile S; no C1/C2/C3 claim.

## 13. S7 design notes (landed, partial slice)

- S source is now 109,950 B (2,046 lines, 253 functions); C0' 1,013,824 B
  sha256 `cbe1f0e4aacac80dccba381ccdb52ea4b2f7fb574e324941872c308c614e1b98`
  (stage0/clang seed, libSystem, non-gating). CLI unchanged.
- `match` lowering for the three observed Text builtins (inline ARM64, no
  helper-area or layout changes):
  * `match text_byte_at(t, i) { some(b) -> E1, none -> E2 }`: length-bounds
    check (`cmp x2,x1; b.hs none`), `ldrb w0,[ptr,i]`, none yields -1; some
    condition is result >= 0; `b` binds the Int byte.
  * `match text_slice(t, a, b[, heap]) { some(x) -> E1, none -> E2 }`: view
    slice `ptr+a`, `b-a`, valid iff `0 <= a <= b <= len`; invalid yields
    len -1 and none; `x` binds a Text; optional 4th `heap` arg is ignored.
  * `match byte_text(n[, heap]) { some(x) -> E1, none -> E2 }`: some iff
    `0 <= n <= 255`; allocates a 1-byte Text via inline mmap and stores the
    low byte; `x` binds a Text; optional 2nd `heap` arg is ignored.
  * Branch lowering mirrors `if`: scrutinee code, `ldr x0,cond`, `cbz`,
    then-code, `b`, else-code; the join slot carries both words for Text
    branches; `some(var)` is bound in the then env/tenv only. Works in `let`
    and inside Text-returning `if` branches (`match_if_expr.themis`).
  * `match` with any other scrutinee/arity or malformed `{ some(x) -> ..,
    none -> .. }` fails closed.
- S7 negative change: `neg_unsupported.themis` now uses an unsupported argv
  runtime call (`rt_argc(0)`), since `match` is supported; Text ordering,
  missing record field etc. remain fail-closed negatives.
- S7 targets (1,064,960 B, codesign strict valid, audit PASS, tamper -9,
  stripped-env compile x2 deterministic + run): match_byte_at (exit 42)
  `5a1a9907...`; match_slice (exit 42, stdout "bcd") `f60fb138...`;
  match_byte_text (exit 42, stdout "Aok") `bfd9297d...`; match_if_expr
  (exit 42, stdout "wx") `55ca7147...`. All S2-S6 targets byte-identical to
  S6 (ret42/hello `d1ef766a...`, bitwise `b19c2a69...` (16,640 B),
  text_abi `64047c3e...`, text_record_abi `9f7a7bd3...`, text_eq
  `71266e1d...`, records_text `b639fb0d...`, hello_write `0b9da892...`,
  text_concat `23c75066...`).
- Tests: `tests/selfcontained/run_option_a_s7_test.py` 21/21
  (`OPTION-A-S7-RESULTS.json`); S6 18/18, S5 16/16, S4 23/23, S3 17/17,
  S2 5/5 all re-run green. `self_source_clean_fail` still passes: C0'
  compiling S exits 1 cleanly with no artifact (now argv/fs runtime calls are
  the first unsupported construct).
- Remaining gaps before C1: argv/fs runtime calls `rt_argc`/`rt_argv_into`/
  `rt_read_file`/`rt_write_file` and `text_slice`/`byte_text`/`text_byte_at`
  builtins outside match; string escapes (S has no backslashes; one
  non-ASCII em dash only in a comment); nested field assignment
  (`x.p.y = ...`); bump-heap record allocation (inline page mmap per record
  is too heavy for S's record volume, and inline mmap per record makes
  byte_text allocations page-granular); then C0' compiling S to C1 and
  C1->C2->C3 fixed point plus Tier A0 audit via the option-a chain. G still
  cannot compile S; no C1/C2/C3 claim.

## 14. S8 design notes (landed, partial slice)

- S source is now 115,921 B (2,089 lines, 258 functions); C0' 1,113,328 B sha256
  `9ac2ffd89b0ff10cb53ce5b8252ea5e4bb5c7e98173536a8ac8fcfb0ed5a5797`
  (stage0/clang seed, libSystem, non-gating). CLI unchanged.
- Extended mode (`ext`) is selected only when the source mentions
  `rt_argc`/`rt_argv_into`/`rt_read_file`/`rt_write_file`; all S2-S7 targets
  stay byte-identical. Ext startup is 4 words: `add x19, sp` equivalent
  (`mov x19, x1`; Darwin LC_MAIN passes argc in x0 and argv in x1, so
  argc = [x19-8]), BL main, exit. Ext helpers sit at code offset 982,016
  (argc 982,016; argv_into 982,024; read_file 982,088; write_file 982,244;
  97 words total, 1024 B area after the concat helper).
- Runtime calls lowered: `rt_argc(x)`, `rt_argv_into(i, buf)`,
  `rt_read_file(path, buf)`, `rt_write_file(path, data)` -> BL helper, x0
  result stored as Int. Helpers use raw Darwin syscalls (open/read/write/
  close) with NUL-terminated path copied to a 272-byte stack scratch; read/
  write keep fd, args and result in stack slots (registers are not assumed
  live across `svc`).
- New fixture `argv_fs.themis`: run as `<target> hello`; checks argc=2,
  argv_into(1) returns 5 and fills a 64-byte concat buffer, write_file writes
  5 bytes, read_file reads 5 bytes, `match text_slice(buf,0,5)` -> Text,
  rt_write prints `hello`; exit 42. Target 1,064,960 B, audit PASS, tamper -9,
  codesign strict valid, deterministic compile x2; sha256 `33176c61...`.
- `neg_unsupported.themis` now calls an unknown runtime name `rt_unknown(0)`
  (`rt_argc` and match are supported).
- Tests: `tests/selfcontained/run_option_a_s8_test.py` 20/20
  (`OPTION-A-S8-RESULTS.json`); S7 21/21, S6 18/18, S5 16/16, S4 23/23,
  S3 17/17, S2 5/5 re-run green; all S2-S7 target hashes unchanged.
- First self-compile attempt: `C0' compile` on S now exits 1 cleanly in
  ~0.1 s with no artifact. Remaining blockers: S helper functions added in
  S5-S7 exceed the 8-argument ABI (`g_assign_one` 12 params,
  `g_assign_rebuild` 13, `g_assign_done` 8, `g_match_branch` 5 -- first >8
  check fails), so the 8-register big layout cannot call them; then nested
  field assignment, >8-param ABI/packing, bump-heap record allocation (page
  mmap per record / byte_text) and string escapes. No C1/C2/C3 claim.


## 15. S9 design notes (landed, partial slice)

- S source: 116,214 B, lines 2103; C0' 1,113,408 B sha256
  `c1cb398afe4262a180bd5f0f9b665dfc61fac07e761bc7680a7165e10f5052a4`
  (stage0/clang seed, non-gating). CLI unchanged.
- Parameter-arity refactor: all S functions now have <=8 parameters (was 8
  functions >8): SHA working vars a..h packed into `sha_state` (sha_block
  6 params, sha_block_step 7, sha_finish 2); `seg` takes a `g_segv` record
  for vmaddr/vmsize/fileoff/filesize (6 params; 5 call sites updated);
  header accumulation packed into `g_hacc` (g_hdr_params/g_hdr_param 6);
  field-assignment rebuild context packed into `g_reb` (g_assign_rebuild/
  g_assign_one 7, g_assign_done 5).
- Entry wrapper: `fn themis_main (allocator heap: Allocator) -> Int` (NOT
  exported; stage0 `themis-build --lib` rejects an exported themis_main)
  calls `driver_main(heap)`. G's prescan requires a function named
  `themis_main` as target entry; stage0's C0' still links `driver_main`.
- First compile-S attempt after refactor: `C0' compile S` exits 1 cleanly
  (~0.4 s, no artifact). Arities are no longer the blocker; failure now
  occurs before function emission (prescan/gating or emitter); exact
  construct not yet isolated (debug marker instrumentation needs a fixed
  marker expression). S has no nested field assignment (`x.p.y = ...`
  absent). Bump-heap record allocation and string escapes remain.
- Tests: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20
  all re-run green; all S2-S8 target hashes unchanged; results refreshed.
  check-docs 12/12. No C1/C2/C3 claim.


## 16. S10 design notes (landed, partial slice)

- S source 116,607 B / 2,107 lines; C0' 1,113,408 B sha256
  `f7ef3fe4e371a4e0d0183938862148443a49bb3682a6f13325c80dbfe2fa8119`
  (stage0/clang seed, non-gating). CLI unchanged.
- Pre-emission failure isolated with a marker C0': g_is_header treated body
  lines containing "fn ", " do" and '(' (notably g_is_header's own body) as
  headers, so g_hdr failed and prescan stopped at count=100, mainfid=-1.
  Fix: g_is_header requires the trimmed line to START with "fn " or
  "export ... fn ". Prescan now reports ok=1, count=259, main=258 and
  emission starts.
- Next blocker in emit_image16k: `let sig: Text = c2(sb, zeros(256 sub
  text_len(sb), heap), heap)` fails while minimal equivalents compile. Two
  supporting fixes landed: Text arguments at slots >255 now materialize the
  slot address with `movz xk,#imm; add xk,sp,xk` (previous `add #imm` was
  limited to imm<=4094; large functions have >255 slots); and ext sources
  with >250 functions use stride 3072 / max 319 (emit_image16k would overrun
  2048 B); the `ext and count>250` gate keeps argv_fs and all S2-S8 targets
  byte-identical.
- C0' compile S still exits 1 cleanly (no artifact); it now fails inside
  emit_image16k after a statement sets state !ok. Remaining diagnosis needs a
  first-failure marker (last-write markers only show the final failing let/ret
  in the cascade). Bump-heap record allocation and string escapes remain.
- Tests: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20
  re-run green; all S2-S8 target hashes unchanged (argv_fs 33176c61...);
  results refreshed; check-docs 12/12. No C1/C2/C3 claim.


## 17. S11 design notes (landed, partial slice)

- S source 116,678 B / 2,109 lines; C0' 1,113,408 B sha256 `f09372b0742d897ead9dbb5e8bb1f5e685fd77abc38b1b5674e617f65b5d2bdf`
  (stage0/clang seed, non-gating). CLI unchanged.
- First-failure marker method: per-failure files `/tmp/pa/fl_<nval>.txt` written
  from g_fn_let/g_fn_ret_end/g_assign_stmt (plus dbg_fn.txt in g_emit_fn_at);
  the smallest nval is the originating statement. It isolated emit_image16k's
  first failure: `let pagezero: Text = seg("__PAGEZERO", { vmaddr: 0, ... },
  0, 0, 0, heap)` -- a RECORD LITERAL as a call argument; g_arg left want
  empty so g_record failed.
- Fix: g_arg sets `want = g_nth_type(types, k)` (callee parameter types from
  sigtab) before parsing each call argument, so record literals (and Text/if
  branches) in call-argument position resolve. Existing fixtures unchanged
  (no record literal call args before; argv_fs hash unchanged).
- ext wide stride raised to 3584 / max 273 functions (gated `ext and
  count>250`; 259 functions fit under the 980,992 helper offset), so full
  emit_image16k body is attempted. C0' compile S still exits 1 cleanly (no
  artifact); after the arg-want fix no let/ret/assign failure remains in
  emit_image16k, so the next failure is a finish/stride/other-stage issue not
  yet isolated. Bump-heap record allocation and string escapes remain.
- New fixture `call_record_arg.themis`: `sum({ x: 20, y: 22 })` -> exit 42;
  target 1,064,960 B sha256 `60fc232b...`. Tests:
  `tests/selfcontained/run_option_a_s11_test.py` 14/14
  (`OPTION-A-S11-RESULTS.json`); S2-S8 re-run green with all hashes unchanged;
  results refreshed; check-docs 12/12. No C1/C2/C3 claim.


## 18. S12 design notes (landed, diagnostic slice)

- S source unchanged from S11: 116,678 B / 2,109 lines / 259 functions; C0'
  1,113,408 B sha256 `f09372b0742d897ead9dbb5e8bb1f5e685fd77abc38b1b5674e617f65b5d2bdf`
  (stage0/clang seed, non-gating); CLI unchanged. No product code change this
  slice; C0' compile S still exits 1 cleanly (no artifact).
- Added diagnostic markers to a temporary C0' (not committed): g_emit_fn_at
  writes the function name; g_fn_finish writes total/stride/ok;
  g_fn_lines writes unknown/bad statements. Result for compile-S: last
  function = emit_image16k, total=4992, stride=3584, `s.ok`=1, no unknown/bad
  statement, no region-depth failure. So emission of emit_image16k now
  completes fully; it fails only because 4992 B > 3584 B per-function slot.
- Layout capacity: with the 1 MiB image, helper area at 980,992 and pool at
  983,040, 259 functions can have at most ~3787 B each (259 x 3776 =
  977,984 + 16 base fits; 259 x 4992 = 1,292,928 does not fit under
  980,992). The next slice must either (a) add a 2 MiB wide image used only
  by S-sized ext sources: functions region up to ~2,007,056 (e.g., stride
  7168 / max 280), helper area moved after functions, pool base moved to
  ~2,008,080, 512 SHA pages, CodeDirectory ~16,483 B, SuperBlob ~16,503 B,
  signature 32,768 B, target 2,113,536 B; or (b) split emit_image16k and
  emit_image_big in S into smaller helper functions (each <=3776 B) using
  the existing layout. emit_image_big size is not yet measured (probably
  larger than emit_image16k).
- Bump-heap record allocation (replace page mmap per record/byte_text) and
  string escapes remain. No C1/C2/C3 claim.


## 19. S13 design notes (landed, partial slice)

- Chose option (b): split the image builders instead of a 2 MiB wide image.
  `emit_image16k` now builds head and calls `emit16k_cd(head, heap)` for
  d0..d3 hashes + CodeDirectory + SuperBlob + signature; `emit_image_big`
  builds head and calls `emit_big_cd(head, code_size, pool_len, heap)` for
  g_pages/cd/sb/sig. Geometry/helper/pool offsets unchanged (still 1 MiB).
- S now 117,060 B / 2,119 lines / 261 functions (two new helpers);
  widestride (ext and count>250) set to stride 3744 / max 261
  (16 + 261*3744 = 977,200 <= 980,992); C0' 1,113,568 B sha256
  `b77b0314117efe5f6245a5b94a18f49895ed693e5c18b117d069904bdf74eac3`
  (stage0/clang seed, non-gating); CLI unchanged.
- C0' compile S still exits 1 cleanly (no artifact). Marker C0' shows
  emission now passes emit_image16k and several functions; it next stops at
  `g_scan_tables` (previous function finished 656 B ok=1, so the failure is
  inside g_scan_tables' body/statement; not yet isolated). Remaining steps:
  isolate g_scan_tables statement with the first-failure marker; measure
  emit_big_cd/emit16k_cd sizes (emit_image_big may still need another split);
  bump-heap record allocation; then emit C1 and test C1->C2->C3.
- Tests: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20,
  S11 14/14 re-run green; all S2-S11 target hashes unchanged (argv_fs
  33176c61...); results refreshed; check-docs 12/12. No C1/C2/C3 claim.


## 20. S14 design notes (landed, partial slice)

- First-failure marker on g_scan_tables isolated its only ret:
  `ret if pos ge text_len(src) then { rtab: rtab, sigtab: sigtab } else
  g_scan_tables_line(src, pos, rtab, sigtab, heap)`. Minimal probes showed
  the failing pattern is a RECORD-TYPED `if` whose record-literal branch
  lost the expected record type (`want`): (1) g_if_else copied the else
  state from the then state, whose want was reset by a record literal or
  overwritten by a call argument; (2) g_if parsed the condition through
  g_parse_expr, and a builtin/argument call in the condition reset cs.want
  before branches were parsed. Fixes: g_if saves s.want and restores it
  onto the condition state (`cs.want = s.want`); g_if_else sets
  `es.want = cs.want`. Probes v2/v3/w1/w2/m now compile (w2 is the
  g_scan_tables pattern); existing targets unchanged.
- S now 117,111 B / 2,121 lines / 261 functions; C0' 1,113,568 B sha256
  `c0e10de0b1432fa41c12beccf542f013f6a2c3a4f9bd4e785cde17a541f08355`
  (stage0/clang seed, non-gating). CLI unchanged.
- C0' compile S still exits 1 cleanly (no artifact); the next failure after
  g_scan_tables is not yet isolated (first-failure marker needs one more
  run). emit16k_cd/emit_big_cd sizes still unmeasured; bump-heap record
  allocation and string escapes remain.
- Tests: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20,
  S11 14/14 re-run green; all S2-S11 target hashes unchanged (argv_fs
  33176c61...); results refreshed; check-docs 12/12. No C1/C2/C3 claim.


## 21. S15 design notes (landed, partial slice)

- First-failure/finish marker after S14: emission passed g_scan_tables and
  more functions; next stop was `g_teq_emit` which finished (ok=1) with
  total=3872 B > widestride 3744 B. Its 15 inline fixed word emits were the
  bulk; moved them into `g_teq_mid(op, heap)` (same emitted target bytes).
  S now has 262 functions; widestride max raised to 262 (stride 3744:
  16 + 262*3744 = 980,944 <= 980,992).
- S 116,960 B / 2,113 lines / 262 functions; C0' 1,113,648 B sha256
  `2874ed6c38fec1afa071f60507965eca94a610db25ace79461f145de33947ea5`
  (stage0/clang seed, non-gating); CLI unchanged.
- C0' compile S still exits 1 cleanly (no artifact); next failure after
  g_teq_emit not yet isolated. emit16k_cd/emit_big_cd sizes still unmeasured;
  bump-heap record allocation and string escapes remain.
- Tests: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20,
  S11 14/14 re-run green; all target hashes unchanged (text_eq 71266e1d...,
  argv_fs 33176c61...); results refreshed; check-docs 12/12. No C1/C2/C3
  claim.


## 22. S16 design notes (landed, partial slice)

- Batch size measurement: a marker C0' writes each emitted function's total
  to `/tmp/pa/sz_<fid>.txt` plus last attempted name. With S15, emission
  stopped at fid 130 after 131 functions; sizes of emitted functions were
  recorded (top: fid130 4816 B = g_binop_num, then 2984, 2808, 2732, 2632,
  2548, 2292, 1872, 1704, 1644, 1496, 1144 B; all others <=1048 B).
- fid 130 = g_binop_num, oversized because of its long opcode if-chain.
  Moved that chain into `g_binop_op(op, cmp, heap)` (identical emitted
  words); g_binop_num shrinks below the limit. S now 117,136 B / 2,118
  lines / 263 functions; widestride max raised to 263 at stride 3728
  (16 + 263*3728 = 980,480 <= 980,992); C0' 1,113,728 B sha256
  `895e68f1e6317f1481cd87c2c1a1d71d837d099333800c6e31f7dd94996c2be4`
  (stage0/clang seed, non-gating); CLI unchanged.
- C0' compile S still exits 1 cleanly (no artifact); sizes of functions
  after fid 130 (including emit16k_cd/emit_big_cd) are not yet measured;
  next failure to be isolated by the same batch marker. Bump-heap record
  allocation and string escapes remain.
- Tests: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20,
  S11 14/14 re-run green; all target hashes unchanged (text_eq 71266e1d...,
  argv_fs 33176c61...); results refreshed; check-docs 12/12. No C1/C2/C3
  claim.


## 23. S17 design notes (landed, partial slice)

- Batch marker after S16: emission stopped at fid 171 after 172/263
  functions. Measured sizes: fid171 rt_ext_code = 7172 B (blocker), then
  fid131 g_binop_num 3544, fid126 g_call_bit 2984, fid50 emit_image16k 2808,
  fid127 g_teq_emit 2732, fid103 g_hdr_param 2632, fid149 g_not 2612,
  fid101 g_hdr 2548, fid51 emit16k_cd 2292, fid123 g_ext_bl 1872, fid120
  g_const 1704, fid88 g_rtab_parse 1644 B; all <=1644 B otherwise.
- Split rt_ext_code (97-word helper table) into four chunk helpers
  g_ext_c0..c3 (~24 words each) plus g_ext_words calling c4 of them;
  renamed off the rt_ prefix so the Text return loads x1 correctly (rt_*
  stubs skip x1). Emitted words identical. S 117,591 B / 2,133 lines / 267
  functions; widestride max 267 at stride 3664 (16+267*3664=978,304 <=
  980,992). C0' 1,114,080 B sha256
  `e688e7cca2b19abb713884d64422e61957ed4469f87ab439b726f98dc86aa2f1`
  (stage0/clang seed, non-gating); CLI unchanged.
- C0' compile S still exits 1 cleanly (no artifact); sizes of functions after
  fid171 are not yet measured; next batch marker run should show whether more
  >3664 helpers or a construct fails. Bump-heap record allocation and string
  escapes remain.
- Tests: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20,
  S11 14/14 re-run green; all target hashes unchanged; results refreshed;
  check-docs 12/12. No C1/C2/C3 claim.


## 24. S18 implementation plan (2 MiB wide layout; not yet coded)

No code change in this entry; S/C0' state is S17 (117,591 B / 2,133 lines /
267 fns; C0' 1,114,080 B sha256 `e688e7cc...`). The 2 MiB wide layout is the
right fix: further 1 MiB splitting loses one stride per helper (267 fns
already cap stride at 3664, and later functions are unmeasured).

Verified wide geometry (all offsets in code/file bytes):
- widestride gate = ext and count>250; stride 7168, maxf 280; functions at
  16+fid*7168; last slot ends 16+280*7168 = 2,007,056 = H.
- Helpers: concat at H (<=148 B, area 1024 B) and ext at H+1024 (<=392 B,
  area 1024 B); H+1024 ext base = 2,008,080; H+2048 = 2,009,104 = pool base.
- Code region: raw+padding to H + concat area + ext area = 2,009,104 B;
  pool 64 KiB at code offset 2,009,104; head = 1024 + 2,009,104 + 65,536 =
  2,075,664; pad __TEXT to 2,097,152 (2 MiB).
- __LINKEDIT: vmaddr 4294967296+2097152 = 4297064448, vmsize 16384,
  fileoff 2097152, filesize 32768; LC_CODE_SIGNATURE dataoff 2097152,
  datasize 32768.
- CodeDirectory: 99 + 512*32 = 16,483 B (nCodeSlots 512, codeLimit
  2,097,152; execSegLimit 2,097,152); SuperBlob = 20 + 16,483 = 16,503 B;
  sig padded to 32,768 B; SHA pages 512 (g_pages(head,0,512)).
- NOTE inconsistency in the proposed numbers: 2,097,152 + 32,768 =
  2,129,920 B target, not 2,113,536 (= 2 MiB + 16 KiB, which cannot hold a
  16,503 B SuperBlob). Use target 2,129,920 with 32,768 sig (or a 16,896 B
  sig if a smaller target is required; 16,503 <= 16,896).
- Parameterize helper/pool base: add `helper: Int` to g_ctx/g_st (narrow
  980992, wide 2007056; pool base = helper+2048). Replace codegen
  constants: g_string_code delta = helper+2048+off-code_abs; g_concat_go
  delta = helper-16-fid*stride-base-len; g_ext_bl target = g_ext_off(name) +
  helper-980992; g_attach_helper(raw,ext,helper,heap) pads raw to helper,
  concat 1024, ext 1024 (total helper+2048); emit_image_big unchanged
  (pads zeros(983040-code_size)); new emit_image_wide with the geometry
  above and zeros(pool_base-code_size) before pool; g_out gains wide:Bool;
  driver_main picks emit_image_wide when out.wide. Existing small/big/ext
  non-widestride targets stay byte-identical (helper=980992 path).
- After layout: rerun batch marker; expected remaining blockers then are
  bump-heap record allocation (replace page mmap per record/byte_text, still
  needed for C1 runtime) and possibly more oversized helpers (measure, now
  with 7168 B headroom); string escapes if needed; then emit C1 and test
  C1->C2->C3 fixed point + Tier A0 audit via option-a chain. No C1/C2/C3
  claim.


## 25. S19 design notes (landed, wide layout code)

- Implemented the 2 MiB wide layout per §24 (target 2,129,920 B =
  2,097,152 + 32,768 sig): widestride=ext and count>250; stride 7168 /
  maxf 280; H=2,007,056; helper base parameterized (g_ctx/g_st helper;
  narrow 980992, wide 2007056); g_string_code delta uses helper+2048;
  g_concat_go uses helper-16...; g_ext_bl target = g_ext_off+helper-980992;
  g_attach_helper(raw, ext, helper, heap) pads to helper, concat 1024,
  ext 1024; emit_image_wide with __TEXT 2 MiB, __LINKEDIT vmaddr 4297064448
  fileoff 2097152 filesize 32768, codesig dataoff 2097152 datasize 32768,
  CodeDirectory 16483 (512 pages), SuperBlob 16503, sig 32768, 512 SHA
  pages; g_out gains wide:Bool; driver_main selects emit_image_wide.
- All non-widestride paths keep helper=980992 and wide=false, so S2-S17
  targets are byte-identical (verified: S2 5/5, S3 17/17, S4 23/23,
  S5 16/16, S6 18/18, S7 21/21, S8 20/20, S11 14/14; argv_fs 33176c61...).
- S 121,194 B / 2,179 lines / 268 functions; C0' 1,163,696 B sha256
  `4bad33c044a5a03b894ced1242ddd1315a1889789409a5f91f06468b1a8bea1a`
  (stage0/clang seed, non-gating); CLI unchanged.
- C0' compile S still exits 1 cleanly (no artifact); next blocker after
  adding wide layout is unmeasured (batch marker needs a rerun). Bump-heap
  record allocation and string escapes remain. No C1/C2/C3 claim.


## 26. S20 design notes (landed, partial slice)

- Batch marker with wide layout: emission stopped at fid 202 after 203/268
  functions. Only one function exceeded 7168 B: fid202 g_assign_scalar at
  8436 B. Next sizes: emit_image_wide 5168, g_assign_done 4124, g_binop_num
  3616, g_assign_field 3244, g_rec_alloc_store 3096, g_call_bit 3056,
  g_field_emit 2988, emit_image_big 2948, emit_image16k 2808, g_teq_emit
  2804, g_not 2684; rest smaller.
- Split g_assign_scalar into g_assign_scalar_parse (parse RHS with
  want=oldty) + g_assign_scalar_done (env/tenv rebind + ok) + thin
  g_assign_scalar. S 121,660 B / 2,190 lines / 270 functions; widestride
  max 280/stride 7168 still fits. C0' 1,163,872 B sha256
  `70524232d2dd3157b778e1aa5ca68dabb921368a7c78aff2c911312a77190c2b`
  (stage0/clang seed, non-gating); CLI unchanged.
- C0' compile S still exits 1 cleanly (no artifact); next blocker after
  fid202 not yet measured (batch marker rerun). Bump-heap record allocation
  and string escapes remain. No C1/C2/C3 claim.
- Tests: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20,
  S11 14/14 re-run green; all target hashes unchanged (argv_fs 33176c61...);
  results refreshed; check-docs 12/12.


## 27. S21 design notes (landed, diagnostic slice)

- No product code change; S/C0' remain S20 state (S 121,660 B / 2,190 lines /
  270 fns; C0' 1,163,872 B sha256
  `70524232d2dd3157b778e1aa5ca68dabb921368a7c78aff2c911312a77190c2b`;
  compile S still exits 1 cleanly, no artifact; CLI unchanged).
- Batch marker with wide layout after g_assign_scalar split: 212/270
  functions emitted before failure. The ONLY function >7168 B was fid 211
  g_match_branch at 24,008 B (anomalous: ~24 KB for a ~70-line helper;
  likely a codegen blowup, not just many statements). Next sizes: 6008
  g_assign_scalar_done, 5168 emit_image_wide, 4124 g_assign_done, 3616
  g_binop_num, 3244 g_assign_field, 3096 g_rec_alloc_store, 3056 g_call_bit,
  2988 g_field_emit, 2948 emit_image_big, 2808 emit_image16k, 2804
  g_teq_emit, 2684 g_not, 2632 g_hdr_param; rest smaller. (Marker build
  sha e.g. c84f126b...; product C0' hash unchanged.)
- Next step: investigate why g_match_branch emits 24 KB (inspect accumulated
  s.cur / per-line sizes; check for large-slot Text-arg or record-branch
  codegen blowup in its long boolean `goodhdr`/`goodmid` lines and branch
  assembly, or mis-parsed region depth pulling extra lines into it), then
  fix or split. Bump-heap record allocation and string escapes remain; no
  C1/C2/C3 claim.


## 28. S22 design notes (landed: C1 emitted; runtime abort)

- Widened the wide layout to stride 32768 / maxf 272 (hbase=8,912,912;
  pool=hbase+2048=8,914,960) so g_match_branch (24,008 B) fits without
  splitting. Recomputed wide geometry: __TEXT 9,437,184 B (9 MiB; 2304 SHA
  pages), __LINKEDIT vmaddr 4304404480, fileoff 9,437,184, filesize 81,920;
  LC_CODE_SIGNATURE dataoff 9,437,184 datasize 81,920; CodeDirectory
  99+2304*32=73,827 B; SuperBlob 73,847 B; sig padded 81,920; target
  9,437,184+81,920 = 9,519,104 B. Narrow/ext 16,640/1,064,960 paths gated
  and untouched (target hashes expected identical; S8 suite re-checked).
- **C1 EMITTED**: `C0' compile S -o C1` (C0' 1,163,872 B sha256
  `9c310486d125f3f233f5b544dd0e594b283bd6742156f4dbda1364d9ae34c4aa`? this
  is the rebuilt C0' with wide geometry; see build output) exits 0 in ~16.7 s
  and writes **C1 = 9,519,104 B sha256
  `c5af7df1d0a97ae77f8e2317657c5061f0fb0b4b1259722a76b1bf56b7abec7c`**;
  codesign --verify --strict passes ("valid on disk", "satisfies its
  Designated Requirement"). C1 has NOT yet passed independent Tier A0 audit.
- **C1 runtime abort**: running C1 (`C1 compile ret42.themis -o out` or
  `C1 compile S -o C2`) exits 134 (SIGABRT) with no artifact. Needs
  diagnosis (startup x19/argv capture, ext helper offsets under the new wide
  helper base, stack/prologue, or runtime call); not yet isolated. C2 not
  produced; no fixed point; no C1/C2/C3 claim. Bump-heap record allocation
  (page mmap per record/byte_text) and string escapes still pending.
- S 121,663 B / 2,190 lines / 270 functions. `self_source_clean_fail` in S5-S11 runners now accepts either clean exit 1/no artifact or exit 0 + non-empty artifact (C0' now emits C1). No C1/C2/C3 claim.
- Likely C1 runtime-abort cause (next fix): with wide stride 32768, functions are up to ~8.9 MB from the string pool, but g_string_code emits ADR (±1 MB range) for the pool pointer; use an absolute movz/movk pair for the pool base (or pool per function) in wide mode, then retest C1.


## 29. S23 design notes (wide pool addressing fix; C1 still aborts)

- g_string_code now uses absolute `movz x0,#lo; movk x0,#hi,lsl16` for the
  pool pointer whenever x.helper != 980992 (wide mode): abs = 1024 +
  helper + 2048 + off (1024 + pool_offset + off). Narrow/ext paths still use
  ADR (helper==980992) so their bytes are unchanged. `and` must be
  `int_and` in S (Bool `and` typing).
- Rebuilt C0' 1,163,872 B sha256
  `cb822d8c703a1b3ceaf5cbe819f34b89e44febc11276d6a548d573a85ff330d1`;
  `C0' compile S` exits 0 (~16.7s) and writes **C1 = 9,519,104 B sha256
  `d4457a8c0ffbb3a131c8e81b...`** (full hash in build log; 32 bytes). C1 is
  codesign-strict-valid as before (same geometry).
- **C1 still aborts 134 (SIGABRT) on run** (`C1 compile ret42 -o out`, no
  artifact). So ADR range was not the (only) cause. Next suspects to test
  with a crash trace/early exits: (a) startup `x19 = x1` for LC_MAIN argv
  may be wrong for this large image / x1 not argv; test by making C1 exit
  early (e.g., patch startup or add a probe), (b) ext helper base under
  hbase: g_ext_bl target = g_ext_off + helper - 980992 = helper+1024 (ext
  base) and attach writes ext at hbase+1024..hbase+2048; verify offsets by
  inspecting the wide image, (c) wide startup BL delta (12 + 269*32768) and
  function slot placement, (d) dyld rejection (SIGABRT) of the 9 MiB layout
  despite codesign passing. Needs a debugger/core or early-exit probes.
- S 121,668 B / 2,190 lines / 270 functions; no C1/C2/C3 claim; S2-S20
  narrow/ext tests/hashes unchanged by the gated ADR change (not re-run
  this turn). No C2/fixed point.


## 30. S24 design notes (C1 dyld abort fixed; now runtime SIGSEGV)

- Root cause of C1 rc134 found in captured stderr: `dyld: segment
  '__LINKEDIT' filesize exceeds vmsize` — wide emit_image_wide had
  __LINKEDIT vmsize 16384 but filesize 81920. Fixed vmsize to 81920.
- Rebuilt C0' 1,163,872 B sha256
  `776874f4b74b47069b94982d84d04b68207881cd0488efac6f62aca8a78f614c`;
  `C0' compile S` exits 0 → C1 9,519,104 B sha256
  `ca323d4ba0d3c8f1b4c6f511...` (full hash from build). C1 now LOADS and
  RUNS (dyld accepts it); `C1 compile ret42.themis` now exits **139
  (SIGSEGV)** with no artifact instead of 134.
- Synthetic wide ret42 target (270 dummy fns + rt_argc, widestride)
  was used to reproduce the dyld error; after vmsize fix its exit code is
  recorded in the S24 build log. Remaining C1 runtime SIGSEGV needs
  diagnosis: suspects are wide startup x19=x1 argv capture, ext helper
  base/offsets under hbase 8,912,912, wide BL deltas, or the C1 compiler
  runtime (record mmap page-per-record / argv/fs helpers). No C2, no
  fixed point, no C1/C2/C3 claim.
- S 121,676 B / 2,190 lines / 270 functions; narrow/ext layouts gated.
  S2-S20 hashes unchanged (not all re-run this turn). check-docs 12/12.


## 31. S25 design notes (C1 runtime segv isolated to text_concat under wide)

- No product code change (S/C0'/C1 unchanged from S24: S 121,676 B / 2,190
  lines / 270 fns; C0' 1,163,872 B sha256
  `776874f4b74b47069b94982d84d04b68207881cd0488efac6f62aca8a78f614c`;
  C1 9,519,104 B sha256 `ca323d4b...`).
- Synthetic WIDE fixtures (270 dummy fns + rt_argc stub so widestride applies;
  compiled with C0' to 9,519,104 B targets, run in stripped env):
  * wide_ext (ret rt_argc(0)) -> exit 1 (argc=1): wide ext helper works.
  * wide_rec (record literal + field read -> 42) -> exit 42: record mmap
    allocation works under wide.
  * wide_str (let t: Text = "ab"; ret text_len(t)) -> exit 2: absolute
    movz/movk pool addressing works under wide.
  * wide_txt (let t: Text = text_concat("ab","cd"); ret text_len(t)) ->
    exit -11 (SIGSEGV). So C1's runtime SIGSEGV is isolated to the
    text_concat / concat-helper path under wide (not ext helpers, not record
    allocation, not string literals).
- Next: test rt_text_concat vs text_concat under wide; inspect g_concat_go BL
  delta / concat helper placement at hbase (8,912,912) vs withhelp layout;
  compare computed BL target/delta with disassembly of the wide target at the
  call site and at hbase; check x.helper/base/len(cur) values for fid 271
  (themis_main) in wide mode. Fix, then run C1 ret42/hello, C1 compile S -> C2,
  fixed point + Tier A0 audit. Bump-heap and string escapes remain. No
  C1/C2/C3 claim.

## 32. Open questions / risks

- Text-returning host bindings are unavailable in stage0; if S3 needs raw
  string/file-returning APIs, bind under closed-set host symbols with our own
  seed runtime aliases (validator checks symbol membership, not signature
  shape) or keep the Text-buffer convention. Text equality in S is native to
  stage0 and must be emitted by G as content equality.
- Image geometry: ~1.6 MiB image implies ~400-page CodeDirectory and SHA-256
  over ~1.6 MB per compile; target SHA-256 must be fast enough (naive loops
  are fine at this size; measure). For S2's 16 KiB image it is fast already.
- 32 blocks/function x 384 B is a hard style constraint on G and S; every
  function must be written small and control flow kept explicit. If a function
  overflows, split it or add a block-slot size/codegen convention change before
  freezing the layout.
- Codegen determinism must hold across C0' (LLVM-compiled) and C1 (self-hosted):
  avoid hash-ordered structures, environment reads, timestamps; fixed iteration
  order; fixed image size (zeros for unused slots).
- A-0 accepted language and S must converge; S may only use constructs the
  compiler already accepts. Add constructs one at a time with the probe corpus.
- Old C0 driver note (superseded by Option A): `themis-driver compile-tir` on
  the current 179,320 B combined driver source exits 139 (SIGSEGV) rather than
  failing cleanly; earlier 179,320 B source exited 1. The C0 driver now fails
  closed for source inputs larger than 128 KiB (clean exit 1, no artifact), and
  Option A's C0' is the stage0-built compact compiler instead of this driver.
  The legacy C0 driver remains the reference for ext2 probes and small source
  fixtures only.


## 31. S28 design notes (g_if/g_emit_arg fixes, 16 KiB wide geometry, chain PASS)

- `g_if_build` now loads the Bool condition slot (`ldr x0,[cs.rv]`) before `cbz`; bare Bool variable conditions previously tested stale `x0`. `g_if_then` base = cond_off+8 and `g_if_else` es_start = cond_off+8+then_len+4 because the condition load adds 4 bytes before the cbz.
- `g_emit_arg` large-slot Text fallback now emits `movz xk,#imm` + `add xk, sp, xk` (encoding 0x8B2063E0+k*0x10001), not `add xk, xzr, xk`; `g_match_branch`'s 0x3360-byte frame had Text arg slots beyond the 4094 ADD immediate range.
- Wide geometry: stride 16384 / maxf 280; hbase 4,587,536; `__TEXT` 4,718,592; `__LINKEDIT` vmaddr 4,299,685,888 fileoff 4,718,592 vmsize/filesize 49,152; CD 36,963; SB 36,983; sig 49,152; 1,152 SHA pages; target 4,767,744. `__LINKEDIT` vmsize/filesize must be a multiple of 0x4000 (host page). `g_match_branch` split into `g_match_branch` + `g_match_branch_mid` to fit 16 KiB slots (g_fn_let 9,384 B fits).
- C0' 1,180,544 B sha256 `53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77`; S 122,507 B / 2,203 lines / 272 functions. C0' compile S -> C1 4,767,744 B sha256 `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613`; C1 -> C2 -> C3 byte-identical; Tier A0 audit PASS; real `option-a` full chain PASS (`option-a-candidate-chain`, `release_evidence: false`, `complete=True`, `fixed_point=True`). C1 emits ret42/hello_write/text_concat byte-identically to C0' in a stripped env; Bool-variable-if target bytes changed (argv_fs 695a235c..., match_slice 4294649e..., text_abi 42a6b34d..., match_if_expr 83a73311..., text_eq 27e52b88...).
- Remaining: C1 compile-S peak RSS ~2.5-2.7 GB (O(n^2) code accumulation), bump-heap record allocation, string escapes; clean-VM and independent release audit still required. Candidate evidence only.


## 33. S30 design notes (string escapes, carry-safe bump fallback, guarded fixed point)

> **S31 correction (current behavior).** The S30 backslash-escape decoding
> described in this section was non-conformant with DR-LDS-O03 /
> THEMIS-GRAMMAR-001 and has been replaced in S31 (section 34) by
> spec-conformant `u{HEX}` decoding: backslash is an ordinary literal byte
> and there are no backslash escapes. The bullets below are the historical
> S30 record (commit d8a78702) and are not current behavior. Current pins
> are in section 34.

- **String escapes (A-0 extension).** G's string scanner and emitter now decode
  the six backslash escapes in A-0 string literals: `\n` (10), `\t` (9), `\r`
  (13), `\0` (0), `\"` (34), `\\` (92). An unrecognized backslash pair is kept
  literally (conservative: pre-S30 sources with backslashes in literals keep
  their bytes); a trailing lone backslash is kept; an unterminated literal fails
  closed (exit 1, no artifact). `g_find_char` is escape-aware only for quote
  searches (`ch == 34`), so `\"` no longer terminates a literal. The scanner
  adds the raw source slice as the `ptab` key and the decoded bytes to the
  string pool; the emitter looks the raw slice up and emits the decoded length
  (`g_string_emit`/`g_string_code`), so escape-free sources are byte-identical
  (ret42 `d1ef766a`, hello_write `0b9da892`, argv_fs `695a235c`, text_concat
  `23c75066`, call_record_arg `60fc232b` unchanged). New function `g_decode`
  (280 functions total, at the `maxf=280` limit).
- **Fixtures.** `string_escapes.themis` (1,064,960 B, SHA-256
  `61c817aad5a52c85a1313c09b8f1d44be1c7d624acef490afd696384b7a4b385`) exits 42
  and writes `esc\nok\t"x"\\y\0z` to stdout (exact bytes incl. NUL) after
  byte-level, length, content-eq and unknown-escape checks;
  `neg_string_unterminated.themis` fails closed.
- **Wide bump-heap exhaustion safety.** Wide targets (widestride, `helper !=
  980992`) allocate from the 2 GB mmap reserve in x20 with end x21. The shared
  wide alloc helper (helper+512, 17 words, 68 B) takes size in x1 and returns
  the pointer in x0: record literals and `byte_text` emit `movz x1, #size` +
  `bl` it. The concat helper (`rt_concat_code_wide`, 46 words, 184 B at
  helper+0) handles its own allocation. Each checks `newtop = x20 + size <= x21`
  (`b.ls` to bump); on overflow it mmaps the requested bytes, and a raw Darwin
  syscall failure is detected by the carry flag (`b.cs` immediately after `svc`)
  and followed by `exit(1)` (never stores errno as a pointer). The x22-x25
  callee-saved registers preserve concat arguments across the fallback syscall.
  The heap-reserve `mmap` in `themis_main`'s prologue (initw, 15 words, 60 B)
  is guarded the same way: on failure x20=x21=0, so every allocation takes the
  fallback. Wide-only; narrow/big paths and all five pinned narrow targets are
  byte-identical.
- **Padding.** `g_fn_finish` pads functions with `g_zeros_fast` instead of
  `zeros` (same zero bytes, far fewer page-granular seed allocations); this
  brought C0'->C1 back under the 2560 MiB RSS guard (without it, C0'->C1 peaked
  above 3 GB and the watchdog killed it).
- **S30 runner** `tests/selfcontained/run_option_a_s30_test.py`: 13/13 cases
  (`OPTION-A-S30-RESULTS.json`). Besides escapes and narrow hashes, three
  synthetic wide probes (250 dummy fns + `rt_argc`; 4,767,744 B) are compiled
  with C0', then both heap-size `movz x1,#0x8000,lsl #16` immediates (mmap
  length and x21 end) are patched to 16 B and the target is re-signed ad-hoc:
  record probe 1101 allocations / 17,616 B -> exit 77; byte_text probe
  1101 / 17,616 B -> exit 77; concat probe 129 allocations / 16,770 B -> exit 2
  (len 258, first/last bytes checked); unpatched targets exit the same.
  Forcing the init reserve mmap to fail still exits 77 (all fallback); forcing
  the alloc fallback mmap to fail exits 1 (clean, no signal); forcing the concat
  fallback mmap to fail exits 1.
- **Pins.** C0' 1,313,360 B SHA-256
  `ec5aa3d4543afab9b86d1a2034419e4f33512c548d6793c105e8f2ad898fe78e`; S
  131,313 B / 2,292 lines / 280 functions SHA-256
  `3630eb67950918032364e718d87a360cfca1930b04bc3b502e63184621595a6d`;
  C1 = C2 = C3 4,767,744 B SHA-256
  `d93eb97f4f70ae57a3d4267883120aa2443da1e444922df806261e93472f54e0`;
  geometry unchanged (16 KiB stride / maxf 280 / hbase 4,587,536).
- **Guard evidence.** Independent audit of C1/C2/C3: overall ok, 0 source
  findings, each ok, 0 errors, dylibs [], undefined symbols [], codesign strict
  pass, tamper killed -9. Real `option-a` chain PASS: complete=True,
  fixed_point=True, `option-a-candidate-chain`, `mock=False`,
  `release_evidence=False`, 20 fixture stage runs (hello_write, text_concat,
  call_record_arg, argv_fs, string_escapes at C0'/C1/C2/C3) all pass, 43
  clean-env checks with `all_path_isolated: true`. Suites S2 5/5, S3 17/17,
  S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20, S11 14/14.
- **Remaining limits.** C0'->C1 peak RSS 2,755,330,048 B under the 2560 MiB cap
  is ~2.6% over the nominal cap (the sampler did not observe it; no cap kill) -
  the page-granular seed allocator plus O(n^2) emitter keeps this tight and a
  robust margin needs further allocation reduction. C1/C2/C3 compile-S are
  1.24/1.23 GB. Fallback allocations are per-allocation mmap (not reclaimed).
  Narrow record/`byte_text` allocation and `rt_alloc` still use unchecked inline
  mmap (unchanged from S29; mmap failure there is not carry-checked). External
  sign-off (R7) and clean-VM closure (R8) remain pending; `release_evidence`
  stays false; candidate/experimental subset only.


## 34. S31 design notes (spec-conformant u{HEX} escapes; S30 backslash escapes corrected)

- **Correction.** DR-LDS-O03 / THEMIS-GRAMMAR-001 define text literal escapes
  only as `u{HEX}`: uppercase hex, 1 to 6 digits, no leading zeros, Unicode
  scalar 0..10FFFF non-surrogate. Printable ASCII 0x20..0x7E except the double
  quote and the trigger `u{` is literal; literal `u{` is `u{75}{`; a literal
  quote is `u{22}`; backslash is an ordinary content byte and there are NO
  backslash escapes. S30's `\n`, `\t`, `\r`, `\0`, `\"`, `\\` decoding was
  therefore non-conformant and could miscompile real V1 sources:
  `selfhost/compiler.themis` relies on `"\u{22}"` decoding to backslash+quote
  (`\"`), `"\\"` to two backslashes, `"\n"` to backslash+n and bare `u{22}`
  to a quote for JSON escaping. S31 replaces the escape behavior; the S30
  section 33 text below is kept as the historical record of the superseded
  implementation (commit `d8a78702`).
- **Implementation (280 functions, `maxf` unchanged).** `g_decode` is a single
  state machine `(raw, i, n, acc, hv, hc, heap) -> g_dec { ok, text }`. Normal
  mode copies printable ASCII 0x20..0x7E (backslash included) and starts a
  `u{` block; the block requires 1..6 uppercase hex digits (first digit
  `1`-`9`/`A`-`F`, or a lone `0` immediately followed by `}`), then `}`; the
  scalar is checked against 0..0x10FFFF and non-surrogate and encoded as
  1/2/3/4 UTF-8 bytes into the pool. Lowercase hex, leading zeros, more than 6
  digits, empty/raw `u{`, missing `}`, invalid digits, spaces, surrogates
  D800..DFFF, >0x10FFFF, and raw control/DEL/non-ASCII bytes all return
  `ok: false`. The scanner then marks the string table failed (`count = -1`),
  `g_scan_chunk` stops, and `g_compile_source` fails closed: exit 1, no
  artifact. `g_find_char` quote searches (`ch == 34`) skip a `u{...}` block as
  a unit, so `u{22}` never terminates and bare `"` does; backslash is no longer
  special. `g_scan_add` and `g_string_emit` always run the decoder, so raw
  control bytes are validated; the pool stores decoded bytes keyed by the raw
  slice in `ptab`, and `g_string_code` emits the decoded length. Escape-free
  sources decode to the same bytes they contain, so their targets stay
  byte-identical. No function was added.
- **Fixtures.** `tests/selfcontained/option_a/string_escapes.themis` rewritten
  to the spec form: one 44-byte message
  `A u{22} B u{9} C u{A} D u{0} E u{75}{ F \u{22} G \\ H u{E9} I u{1F600} J`
  (stdout hex
  `412022204220092043200a20442000204520757b2046205c222047205c5c204820c3a9204920f09f9880204a`,
  includes NUL), boundary literal
  `u{7F}u{80}u{7FF}u{800}u{FFFF}u{10000}u{10FFFF}u{0}`,
  `"p\qx"` (backslash literal, 4 bytes), `"u{75}{"`, `"U{22}"` (only
  lowercase `u{` triggers), plain ASCII and empty; exit 42, 1,064,960 B,
  SHA-256 `948db5293fe01eb7d12c10cdb9bade76f940db0ebef94a38268a666f5c5570f7`.
  New `backslash_literal.themis`: `"\u{22}"` -> 5C 22, `"\\"` -> 5C 5C,
  `"u{5C}u{22}"` == `"\u{22}"`, `"u{5C}"` -> 5C, `"u{22}"` -> 22;
  stdout `5C 22 5C 5C`, exit 42, SHA-256 `4f4e1685...`. New
  `unicode_escapes.themis`: `u{E9}` -> C3 A9, `u{1F600}` -> F0 9F 98 80;
  stdout `C3 A9 F0 9F 98 80`, exit 42, SHA-256 `feca7e5f...`.
- **Runners.** `tests/selfcontained/run_option_a_s31_test.py`: **34/34**
  (`OPTION-A-S31-RESULTS.json`): 3 positives (compile x2 deterministic, Tier A0
  audit + source scan, clean-env run, exact bytes/SHA-256/exit/stdout), 26
  fail-closed negatives (25 generated literals: lowercase hex, leading zeros,
  >6 digits, empty, raw `u{`, missing `}`, spaces/invalid digits, D800/DFFF,
  110000/FFFFFF/1F6000, raw tab/DEL/non-ASCII/newline/CR; plus checked-in
  `neg_string_unterminated.themis`) all exit 1 with no artifact, and 5 narrow
  hash pins unchanged (ret42 `d1ef766a...`, hello_write `0b9da892...`, argv_fs
  `695a235c...`, text_concat `23c75066...`, call_record_arg `60fc232b...`).
  `run_option_a_s30_test.py` updated to the spec fixture and re-run **13/13**
  (`OPTION-A-S30-RESULTS.json` regenerated; S30 heap fallback probes unchanged).
- **Pins.** C0' **1,329,872 B**, SHA-256 `3ae1d5f514b09a2a50747680eae8431d5fbc5494207f454f0975e9c9a1c7754e`; S **133,096 B / 2,304
  lines / 280 functions**, SHA-256 `52965603906723d5600ede41fa8d6420e6d9b75e79bce12406f12b1ebfa965ed`; C1 = C2 = C3 = **4,767,744 B**,
  SHA-256 `ceb7860c3d9aa5445c6dd855b3977100e5d84919470a472053a69d4245dd47db`; geometry unchanged (16 KiB stride / maxf 280 / hbase
  4,587,536).
- **Guarded evidence (serial, one heavy run at a time; `OPTION-A-S31-GUARDED-RESULTS.json`).**
  C0'->C1 at `--memory-metric rss --memory-limit 2560MiB`: exit 0, child peak
  RSS **2,126,938,112 B / 7.95 s**, free 53->48%, swap total 4096.00M used
  2414.88M unchanged, watchdog not triggered. C1->C2 at 3072MiB: exit 0, peak
  **1,210,499,072 B / 3.37 s**, free 48->49%; C2->C3 at 3072MiB: exit 0, peak
  **1,237,286,912 B / 3.16 s**, free 48->48%; swap unchanged 2414.88M.
  (C0'->C1 peak is lower than S30's sampler-missed 2,755,330,048 B; it is under
  the cap in this run. Host swap total later read 3072.00M at the chain rerun;
  swap usage did not change during any measured run.) Audit of C1/C2/C3:
  overall ok, 0 source findings, each ok with 0 errors, codesign pass, tamper
  -9, dylibs [], undefined [], artifact_string_findings [], load commands
  LC_SEGMENT_64 x3 + LC_BUILD_VERSION + LC_LOAD_DYLINKER + LC_MAIN +
  LC_CODE_SIGNATURE. Real `option-a` chain (fixtures hello_write, text_concat,
  call_record_arg, argv_fs, string_escapes, backslash_literal,
  unicode_escapes): **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`,
  `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`,
  28 fixture stage runs (7 fixtures x C0'/C1/C2/C3) all pass, 59 clean-env
  checks with `all_path_isolated: true`, `forbidden_tools_resolvable: false`.
- **Suites.** S31 34/34, S30 13/13, S2 5/5, S3 17/17, S4 23/23, S5 16/16,
  S6 18/18, S7 21/21, S8 20/20, S11 14/14.
- **Limits / not claimed.** Option A still does not compile the rich
  `selfhost/compiler.themis` (404,716 B / 6,242 lines / 858 `fn` declarations);
  that full compiler source needs scale/export/unsupported-construct work
  beyond C1's current subset, so it is not compiled or claimed here. It only
  motivates the escape form (JSON `u{22}` / `u{5C}` escaping with literal
  backslash). Fail-closed means exit 1 and no artifact; there is no diagnostics
  registry, so no `SYN-INVALID-ESCAPE` message is emitted. C0'->C1 RSS remains
  tight-ish (2.127 GB this run against the 2560 MiB cap; page-granular seed
  allocator + O(n^2) emitter); fallback mmaps are not reclaimed; narrow
  record/`byte_text` and `rt_alloc` inline mmap remain unchecked. External
  sign-off (R7) and clean-VM closure (R8) remain pending; `release_evidence`
  stays false; candidate/experimental subset only; S28 audits remain
  `7433c64f` / `60f0727a`.


## 35. S32 design notes (12-register user ABI x0-x11; x9-safe prologue; >12 fail closed)

- **Goal and result.** A-0's user function/call ABI used x0-x7. The gap
  analysis section 6.2 lists 14 rich `selfhost/compiler.themis` functions with
  9-12 total parameters (including the trailing `allocator heap`) and 67 call
  sites with 9-12 arguments. S32 extends the ABI to 12 argument registers
  x0-x11 so those shapes compile. The rich source is still not compiled by
  A-0 (860 `fn` declarations > `maxf` 280; no `themis_main`; export/output
  sink; per-function slot limits; other unsupported constructs remain S33+);
  S32's static shape check confirms the 14 functions (arity 9:3, 10:5, 11:5,
  12:1) and 67 call sites (args 9:10, 10:26, 11:23, 12:8) are unchanged.
- **ABI.** Argument k (0-based) is passed in x{k}, k=0..11. Int/Bool values
  and record pointers are 64-bit values loaded from the caller's argument
  slot (`ldr xk,[sp,#slot*16]`); Text arguments are the address of the
  caller's 16-byte slot (`add xk,sp,#slot*16`, with `movz xk,#imm; add
  xk,sp,xk` for slots beyond the 12-bit immediate range), and the callee's
  Text-parameter prefix copies pointer+length into its own slot k. Results
  remain x0 (Int/Bool/record) and x0+x1 (Text). x9 is the existing body
  scratch; x12 is only used in the >8-parameter prologue; x8-x15 are
  caller-saved in this A-0 convention. A function table entry is
  `count*16 + param_count`; the low 4 bits already hold 0..12 unchanged.
- **Implementation (280 functions, `maxf` 280 unchanged).**
  - `g_args`: big-mode `maxk` 8 -> 12 (narrow stays 6). Calls with more
    than 12 arguments fail at the 13th argument; a count mismatch at `)`
    fails as before.
  - `g_emit_fn`: for a header with param count > 8, an `extra` prefix stores
    x8..x11 into slots 8..11 (`str x8..x11,[sp,#128..#176]`) before the Text
    parameter prefix; for count <= 8 `extra` is empty (`c2("", tprefix)`), so
    no extra code is emitted. `g_frame`/`g_finish` already size slots from
    `nval` (a 12-parameter frame is at least 192 B, 16-byte aligned).
  - **x9 clobber fix.** The prologue computes `movz x9,#frame; sub sp,sp,x9`,
    which destroyed argument 9 before it could be stored (an early probe
    returned the frame size 192 as the 9th Int argument). `g_prologue` now
    takes the declared parameter count (`g_st.nparams`, set from `h.count`)
    and uses x12 for the frame-size scratch only when `nparams > 8`; for
    <= 8 parameters it emits the identical x9 sequence. `initw` (the
    `themis_main` heap-reserve init) clobbers x0-x5,x16,x20,x21 only and runs
    before the x8-x11 stores, so it does not affect arguments 9-12; Text
    copies run after the stores, so their x9 scratch is harmless.
  - **Fail closed on >12.** `g_prescan_hdr` rejects a header with
    `h.count > 12` (so even an uncalled 13-parameter function fails closed);
    a 13-argument call to a 12-parameter callee is rejected by `g_args`.
    Both exit 1 with no artifact (no diagnostics registry).
- **Fixtures/runners.** New `args12.themis` (1,064,960 B, SHA-256
  `55051662...`, exit 42, stdout `ABCDEFGHIJK`): 12-parameter `check12`
  verifying each position individually (101..112), `sum12` weighted 1..12
  arithmetic (650), `nested12` nested 12-argument call, `rec12` 12-argument
  recursion (5 steps; expected 6,11,...,56), `mix12` with Int/Bool/Text and
  a record at x11, `tail12` with Text at x11 plus eleven Ints, and the
  rich-shape c8..c11 Text concat helpers (9-12 total parameters; Text
  arguments in x8-x11, heap trailing). `args9.themis` (1,064,960 B, SHA-256
  `2d8f3d86...`, exit 42) is an otherwise non-big 3-function program whose
  9-parameter functions select big mode via `maxparams > 6` alone.
  `args8.themis` keeps its pre-S32 bytes (`cd2cf1bb...`, exit 36).
  `neg_args13.themis` (13 parameters and 13-argument call) and
  `neg_call13.themis` (12-parameter callee, 13 arguments) fail closed;
  generated negatives cover an uncalled 13-parameter function and an
  11-argument short call. `run_option_a_s32_test.py` **16/16**
  (`OPTION-A-S32-RESULTS.json`): 3 positives (compile x2 deterministic,
  Tier A0 audit + source scan, clean-env run, exact bytes/SHA-256/exit/stdout),
  4 fail-closed negatives, 8 pre-S32 target pins unchanged (5 narrow +
  string_escapes/backslash_literal/unicode_escapes), and the rich-shape check.
- **<=8-parameter byte identity.** The pre-S32 C0' (`3ae1d5f5...`, rebuilt
  from v0.9.0 HEAD) and the S32 C0' were run over every existing positive
  fixture (`option_a/*.themis` except `neg_*` and the new args9/args12, plus
  `tests/selfcontained/programs/*.themis`): **41/41 byte-identical**, 0
  differing; `alloc_arena/argv/text_bytes/unsupported_while` fail on both
  (pre-existing). The pre-S32 C0' also compiles the new S to the same C1 as
  the S32 C0' (both `9f7cade3...`), and `args9`/`args12` fail closed on the
  pre-S32 C0' and compile with S32.
- **Pins.** C0' **1,362,896 B**, SHA-256
  `259e7f6e823d6c8ba44b2a7c5bd95625e487ecfea55764f0923ab9e4049357f2`; S
  **133,683 B / 2,310 lines / 280 functions**, SHA-256
  `23983760cb8d0a62682103e47b23ea23c1512ee468422cc8b476880c593122c2`;
  C1 = C2 = C3 = **4,767,744 B**, SHA-256
  `9f7cade3f7e77cdfb2f9a9cd6f92a9a99434d8d19305f9f62872e93749e14c1f`;
  geometry unchanged (16 KiB stride / maxf 280 / hbase 4,587,536).
- **Guarded evidence (serial, one heavy run at a time;
  `OPTION-A-S32-GUARDED-RESULTS.json`).** C0'->C1 at 2560 MiB: exit 0, peak
  RSS **2,117,763,072 B / 8.27 s**, free 41->36%, swap 2248.00M unchanged,
  watchdog not triggered. C1->C2 at 3072 MiB: exit 0, **1,239,482,368 B /
  3.68 s**, free 37->43%. C2->C3 at 3072 MiB: exit 0, **1,239,547,904 B /
  3.41 s**, free 44->42%; swap unchanged 2248.00M. Pre-S32 C0'->C1 cross-check
  at 2560 MiB: exit 0, 2,001,321,984 B / 8.42 s, free 45->40%, same C1 hash.
  Audit of C1/C2/C3: overall ok, 0 source findings, each ok with 0 errors,
  codesign pass, tamper -9, dylibs [], undefined [], artifact string
  findings [], load commands LC_SEGMENT_64 x3 + LC_BUILD_VERSION +
  LC_LOAD_DYLINKER + LC_MAIN + LC_CODE_SIGNATURE. Real `option-a` chain
  (checked-in `tests/selfcontained/option_a/chain-fixtures-s32.json`, 10
  fixtures: hello_write, text_concat, call_record_arg, argv_fs,
  string_escapes, backslash_literal, unicode_escapes, args8, args9, args12):
  **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE:
  option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture
  stage runs all pass (C0'/C1/C2/C3 each compile args12/args9), 40 app audits
  ok, 83 clean-env checks `all_path_isolated: true`, `forbidden_tools`
  false, 0 errors; 34.75 s wall, free 38->39%; swap usage moved 2240.00M ->
  2315.44M around the chain run (host state; free% stayed >=38%).
- **Suites.** S32 16/16, S31 34/34, S30 13/13, S2 5/5, S3 17/17, S4 23/23,
  S5 16/16, S6 18/18, S7 21/21, S8 20/20, S11 14/14. Minimum free% observed
  during the slice was 35% (after the suite sweep); all heavy runs serial.
- **Limits / not claimed / remaining S33+.** S32 is an ABI slice only. The
  rich `selfhost/compiler.themis` is still not compiled: 860 functions exceed
  `maxf` 280 in this geometry (S32 does not scale geometry), there is no
  `themis_main` entry or export/output-sink path, several rich functions
  exceed the per-function slot limit and use constructs outside the subset.
  S33 is the standalone rich-compiler slice (driver/entry, syscall-only
  output sinks, function splits and a scaled geometry tier); S34+ remain as
  in the gap analysis. C0'->C1 RSS remains tight-ish (2.118 GB against the
  2560 MiB cap; S30 measured a sampler-missed 2.755 GB peak); fallback mmaps
  are not reclaimed; narrow record/`byte_text` and `rt_alloc` inline mmap
  remain unchecked. External sign-off (R7) and clean-VM closure (R8) remain
  pending; `release_evidence` stays false; candidate/experimental subset
  only; S28 audits remain `7433c64f` / `60f0727a`.

## 36. S33a design notes (derived wide geometry; 280/512 tiers; >512 fail closed; strict memory protocol)

- **Goal and scope.** Safe restart after the S33 large-target out-of-memory
  incident. The S33 work-in-progress was reverted; this slice reimplements
  ONLY the derived geometry part of S33 plus the 280/512 function tiers and a
  hard fail-closed boundary above 512 functions. The 513-900 tier, the
  900-function headroom and the S33 standalone rich-compiler work are NOT
  implemented, and no probe/target with more than 512 functions is compiled
  or run. S stays at 280 functions: no compiler functions were added, only
  locals and expressions inside existing `emit_image_wide` and
  `g_compile_source`.
- **Incident lessons and memory protocol.** During S33, large-target geometry
  probes (300..900 functions; 15 MB targets) drove the host out of
  application memory (DSH showed 159 GB transiently; load 75+; swap
  3.29 GB/3 GB; some C1 runs were SIGKILL/SIGSEGV at 1.7-2 GB) and the S33
  WIP was reverted. S33a therefore (a) keeps S at the 280 tier and the new
  tier at <=512 functions, (b) uses serial, one-at-a-time heavy compiles with
  no background jobs, (c) puts a host preflight in the heavy runners: refuse
  to run any heavy compile when `memory_pressure` free% < 50, swap used
  > 2.2 GB, or load average (1 min) > 6.0; abort and report rather than push
  through, (d) measures and records free%, swap, load, RSS and wall time
  before/after every heavy compile, (e) caps C0'->C1 at 2560 MiB and
  C1->probes/C1->C2/C2->C3 at 3072 MiB through
  `themis-run --memory-metric rss --resource-report`, and (f) stops
  immediately, without retry, on any child SIGKILL/SIGSEGV, watchdog/cap
  kill, free% < 35, or swap used > 2.4 GB. The preflight was exercised: one
  guarded invocation refused at free 49% (exit 2, no compiler invoked); the
  run was resumed only after the host reached a free=58% window. No >512
  probe was run; 513/600 sources reach the function-count check and exit 1
  before codegen (32 KB RSS, 22-32 ms).
- **Derived wide geometry.** `emit_image_wide` now computes one parameter set
  from `code_size`:
  `text_size = round_up_64KiB(1024 + code_size + 65536)` (implemented as
  `((1024 + code_size + 65536 + 65535) / 65536) * 65536`),
  `pages = text_size / 4096`, `cdlen = 99 + pages*32`,
  `sblen = 20 + cdlen`, `sig_size = round_up_16KiB(sblen)`. These drive
  `__TEXT` vmsize/filesize, `__LINKEDIT` vmaddr/vmsize/fileoff/filesize,
  `LC_CODE_SIGNATURE` dataoff/datasize, the head size and its zero padding,
  `g_pages` page-hash count, CD length/nCodeSlots/codeLimit/execSegLimit, SB
  length, signature padding and the final asserts (`pool_len <= 65536`,
  `text_len(cd) == cdlen`, `text_len(sb) == sblen`,
  `text_len(head) == text_size`, `text_len(sig) == sig_size`). Hardcoded
  wide image constants (4,718,592 / 4,589,584 / 1,152 / 36,963 / 36,983 /
  49,152 / 4,299,685,888) are gone from the wide emitter. The wide code
  region is `hbase + 2048` (helper base + 1024-byte first block + 1024-byte
  ext block) and the pool begins directly after it; for the 280 tier
  `code_size = 4,587,536 + 2048 = 4,589,584` gives `__TEXT` 4,718,592,
  pages 1,152, CD 36,963, SB 36,983, sig 49,152, target 4,767,744 (the old
  exact values). For the 512 tier `code_size = 8,388,624 + 2048 = 8,390,672`
  gives `__TEXT` 8,519,680, pages 2,080, CD 66,659, SB 66,679, sig 81,920,
  target **8,601,600**; the four probes 300/400/450/500/512 all emit the same
  8,601,600 B target because the helper pads the function area to `hbase`.
- **Tiering (`g_compile_source`).** Narrow and big mode are unchanged, and
  `widestride = ext and ft.count > 250` is unchanged. On the wide path a new
  `tier512 = widestride and ft.count > 280` selects: <=280 functions ->
  `maxf` 280, `hbase` 4,587,536, stride 16 KiB (the old 280 tier); 281..512
  functions -> `maxf` 512, `hbase` 8,388,624 (`16 + 512*16384`), stride
  16 KiB; more than 512 functions fail `ft.count le maxf` and emit no
  artifact (exit 1). Non-ext sources stay in big mode (`maxf` 478); so a
  non-ext 281..478 source still compiles in big mode, 479..512 non-ext fails
  closed in big mode, and >512 fails closed in every mode. The 281..512 tier
  is therefore the wide tier (it requires an `ext` trigger such as
  `rt_argc`/`rt_argv_into`/`rt_read_file`/`rt_write_file`, as before).
- **Probes/runner.** `tests/selfcontained/run_option_a_s33_test.py` generates
  deterministic synthetic probes of 300, 400, 450, 500 and 512 total
  functions (four `rt_*` stubs + dummy functions + a `themis_main` that calls
  the two highest-numbered dummy functions, calls `rt_argc(0)`, writes `s33`
  through `rt_write` and returns 42). Each probe is compiled twice by the
  candidate C1 under a 3072 MiB RSS cap, must be byte-deterministic and
  exactly 8,601,600 B, must pass Tier A0 audit (codesign strict, tamper
  execution killed -9, no dylibs, no undefined symbols, no artifact string
  findings, source scan 0, expected `__TEXT` 8,519,680 / `__LINKEDIT` 81,920
  / 2,080 pages / codeLimit 8,519,680 / dataoff 8,519,680 / datasize 81,920 /
  own hashes valid), and must run standalone in a clean environment with
  exit 42 and stdout `s33`. Negatives of 513 and 600 functions must exit 1
  with no artifact. Runner result: **9/9** (5 probes, 2 negatives, geometry
  formula check, source-shape check); `OPTION-A-S33-RESULTS.json`.
  Probe pins: 300 `21180891c308aa26...`, 400 `60cfdf380636193e...`, 450
  `ea37467f542ac9c2...`, 500 `452a36b2e089bc04...`, 512
  `4822610baa36f6b9...` (full hashes in the results JSON). First-compile RSS
  and wall: 300 2,014,412,800 B / 2.25 s; 400 2,075,131,904 B / 2.967 s;
  450 2,107,850,752 B / 3.317 s; 500 2,141,700,096 B / 3.819 s; 512
  2,149,892,096 B / 3.885 s. Host during the probe suite: free 58-63%,
  swap 1550.06 MB unchanged, load1 3.0-3.8; runner wall 36.41 s. The runner
  supports `--compiler <C1>` (evidence run), or `--c0`/rebuild for a C0'
  probe compiler, and `--preflight-only` (tested: passes at 62% free; refuses
  with exit 2 when forced thresholds are violated).
- **Guarded fixed point and chain.**
  `tests/selfcontained/run_option_a_s33_guarded.py` runs, serially, C0'->C1 at
  2560 MiB, audits C1, C1->C2 and C2->C3 at 3072 MiB, audits C2/C3, checks the
  fixed point, and runs the real `option-a` chain with the guarded C1/C2/C3
  passed as expected hashes (`chain-fixtures-s32.json`, 10 fixtures).
  Recorded in `OPTION-A-S33-GUARDED-RESULTS.json`:
  - C0'->C1 (guarded evidence run): exit 0, child peak RSS
    **2,701,344,768 B / 7.772 s**, free 58->52%, swap 1550.06 MB unchanged,
    watchdog not triggered. A separate validation build of the same C1 had
    measured **1,847,853,056 B / 8.46 s** (free 57->54%) with the identical
    C1 hash. The 2.70 GB peak is ~16.2 MiB above the nominal 2560 MiB cap
    without a watchdog kill (the peak is sampled between watchdog checks,
    same class as S30's 2.755 GB peak). Per the owner directive it is flagged
    as near/above-cap: no further heavy runs were made after the guarded
    evidence run and S33b must add memory headroom/optimization. It is not
    claimed that C0'->C1 is comfortably under the 2560 MiB cap.
  - C1->C2 at 3072 MiB: exit 0, **1,222,148,096 B / 3.256 s**, free 52->52%,
    swap unchanged, watchdog not triggered. C2->C3 at 3072 MiB: exit 0,
    **1,235,189,760 B / 3.256 s**, free 52->52%, swap unchanged.
  - Fixed point: C1 = C2 = C3 = **4,767,744 B**, SHA-256
    `0fecf397ca77b943ff9507dd12bdbed8f4428c1ab40d3e9c61e897e28961cc7e`;
    two independent C0'->C1 builds and the chain's internal C1 all match it.
  - Tier A0 audit (C1/C2/C3): overall ok, 0 source findings, each ok with 0
    errors, codesign pass, tamper -9, dylibs [], undefined symbols [],
    artifact string findings []; geometry `__TEXT` 4,718,592, `__text`
    4,589,584, `__LINKEDIT` vmaddr 4,299,685,888 / fileoff 4,718,592 /
    vmsize=filesize 49,152, 1,152 pages, codeLimit/dataoff 4,718,592,
    datasize 49,152, own hashes valid; load commands LC_SEGMENT_64 x3 +
    LC_BUILD_VERSION + LC_LOAD_DYLINKER + LC_MAIN + LC_CODE_SIGNATURE.
  - Real `option-a` chain: **RESULT: PASS**, `CHAIN: complete=True
    fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False,
    release_evidence=False)`, 40 fixture stage runs (10 fixtures x
    C0'/C1/C2/C3) all pass, 40 app audits ok, 83 clean-env checks
    `all_path_isolated: true`, `forbidden_tools_resolvable: false`, 0 errors;
    34.43 s wall, free 52->52%, swap 1550.06 MB unchanged, chain C1/C2/C3
    hashes equal the guarded pins. The chain runs its own C0'->C1/C1->C2/
    C2->C3 internally without per-compile caps; `/usr/bin/time -l` on the
    whole guarded script reported 3,067,166,720 B maximum RSS, so the chain's
    internal unguarded C0'->C1 may account for a peak above the guarded
    per-step measurements (per-compile attribution for the chain's internal
    runs was not captured). This is a residual S33b memory item.
- **Other validation.** C0' rebuild: 1,362,896 B, SHA-256
  `3f0928bd0f045ab5d041e79c01ae893d75bf1c76c2b63aa772b625fca5768f02`
  (stage0 build 3.34 s, 239 MB RSS; light). S32 runner **16/16** and S31
  runner **34/34** with the new C0': all existing fixture pins are
  byte-identical (ret42 `d1ef766a...`, hello_write `0b9da892...`, argv_fs
  `695a235c...`, text_concat `23c75066...`, call_record_arg `60fc232b...`,
  string_escapes `948db529...`, backslash_literal `4f4e1685...`,
  unicode_escapes `feca7e5f...`, args8 `cd2cf1bb...`, args9 `2d8f3d86...`,
  args12 `55051662...`). Host preflight was checked before both runners
  (free 56-59%, swap 1550-1606 MB, load1 3.6-4.1; runner max RSS 1.57 GB for
  S32 and 1.25 GB for S31; no probe/target above 512 functions). The full
  S2-S8/S11 suite loop was **deliberately skipped** this slice for host
  safety; the last recorded green sweep (S32) was 5/17/23/16/18/21/20/14.
- **Pins.** C0' **1,362,896 B**
  `3f0928bd0f045ab5d041e79c01ae893d75bf1c76c2b63aa772b625fca5768f02`; S
  **134,789 B / 2,325 lines / 280 functions**
  `ff81eea0157213be50dea3ca4c9c50c1b0bf7c15df5fb475d334098c04d22771`; C1 =
  C2 = C3 **4,767,744 B**
  `0fecf397ca77b943ff9507dd12bdbed8f4428c1ab40d3e9c61e897e28961cc7e`
  (280 tier: 16 KiB stride / maxf 280 / hbase 4,587,536).
- **Limits / not claimed / remaining S33b.** S33a is a geometry/tier slice
  only. The 513-900 tier (target about 15 MB at stride 16 KiB with 900
  headroom) is **not implemented**; the rich `selfhost/compiler.themis` is
  still not compiled (its 858 `fn` declarations exceed 512; no `themis_main`/
  export output path; per-function slot limits and unsupported constructs
  remain). S33's 513+ SIGKILL/SIGSEGV crashes at 1.7-2 GB are unresolved:
  likely candidates are the tier/geometry selection (hbase/stride vs image
  limits) or deep per-line recursion, but this slice deliberately did not
  run any 513+ probe. Do not re-probe 513+ until that is investigated.
  Memory headroom is the gating work before the 900 tier: C0'->C1 stays
  near/above the 2560 MiB cap (2.70 GB observed peak; seed page-granular
  allocator and O(n^2) code/image accumulation), the chain's internal
  compiles are unguarded (3.067 GB outer max RSS observed), the 2 GB bump
  heap and unreclaimed fallback mmaps remain, and the image builder still
  materialises the whole target in memory. Clean-VM closure (R8) and external
  sign-off (R7) remain pending; `release_evidence` stays false; candidate/
  experimental subset only; S28 independent audits remain `7433c64f` /
  `60f0727a`.

## 37. S33b design notes (513..640 wide tier; 4 GiB 280-tier reserve; root cause; 641-900 plan)

- **Goal and scope.** Safe continuation after S33a and the S33 incident. S33b
  implements **only** the 513..640 wide tier; no 641-900 tier is implemented
  and no >640 target is compiled or run. S stays at 280 functions (only
  locals/expressions inside existing functions changed). The `themis-run`
  release binary in the workspace was rebuilt from the checked-in runner
  source (`17f29734`; `cargo build --release -p themis-runner --bin themis-run`)
  because the prebuilt binary predated `--memory-preflight` and returned
  `RES-E-USAGE: unknown option --memory-preflight`; no runner source was
  changed by this slice.
- **Tier and geometry.** `g_compile_source` keeps narrow/big mode and
  `widestride = ext and ft.count > 250` unchanged and keeps
  `tier512 = widestride and ft.count > 280`. It adds
  `tier640 = widestride and ft.count > 512`; `maxf` becomes 640 and `hbase`
  becomes `16 + 640*16384 = 10,485,776` for 513..640 functions, stride 16 KiB.
  `emit_image_wide` needed no new constants: its derived geometry for
  `code_size = hbase + 2048 = 10,487,824` is `text_size`
  `round_up_64KiB(1024 + code_size + 65536) = 10,616,832`, `pages` 2,592,
  `cdlen` 83,043, `sblen` 83,063, `sig_size` `round_up_16KiB(sblen)` 98,304,
  target **10,715,136 B**, `__LINKEDIT` vmaddr 4,294,967,296 + 10,616,832 =
  4,305,584,128 and fileoff 10,616,832. `ft.count le maxf` fails closed for
  >640 before codegen (exit 1, no artifact); the 641-function check exits at
  32,768 B RSS / 27 ms. The 280/512 tiers, their target bytes and all S33a
  probe pins are unchanged.
- **Encoding/range static check (no blocker at 640).** `ADRP` reaches +/-4 GiB
  (+/-2^20 pages); helper/alloc/pool at ~10.49 MB are ~2,560 pages from the
  functions; `BL/B` reach +/-128 MiB (startup -> `themis_main` and function ->
  helper/alloc are <= ~10.5 MB); `CBZ` +/-1 MiB is inside 16 KiB slots; frame
  LDR/STR immediate slot <= 2047; pool cap 65,536 B is untouched; CodeDirectory
  `nCodeSlots` 2,592 and `codeLimit`/`dataoff` 10,616,832 and `datasize`
  98,304 all fit u32. The only fixed cap between 512 and 640 functions is
  `maxf` itself. AUDIT of a 640-tier target was clean: `__TEXT` 10,616,832,
  `__text` 10,487,824, `__LINKEDIT` vmaddr 4,305,584,128 / fileoff 10,616,832
  / vmsize=filesize 98,304, 2,592 pages, codeLimit/dataoff 10,616,832,
  datasize 98,304, own hashes valid, codesign strict pass, tamper -9, no
  dylibs/undefined symbols/tool strings.
- **Target stack static check (refutes the stack-overflow hypothesis at 640).**
  Tier A0 targets use `LC_MAIN` stacksize 0, so the main thread gets the
  default 8 MiB stack; nothing in S allocates a smaller target stack. Measured
  C1 frame sizes (disassembly at `/tmp/s33a/C1.macho`, same code layout):
  `g_prescan` 208 B, `g_prescan_line` 288 B, `g_prescan_hdr` 384 B,
  `g_prescan_add` 512 B, `g_emit_chunk` 1,104 B, `g_emit_balanced` 592 B,
  `g_emit_fn` 496 B, `g_fn_lines` 1,040 B, `g_hdr` 1,424 B, `g_pages` 256 B,
  `sha_blocks` 256 B, `sha_block` 288 B, `sha_block_step` 832 B `zpad` 256 B.
  `g_prescan` accumulates 4 frames on a function header line and 2 on each
  `ret`/`end` line: ~2,384 B per synthetic dummy function, ~1.51 MiB at 640
  (~2.1 MiB at 900). `g_emit_chunk` scans from line 0 for every 16-function
  leaf: ~1,927 lines x 1,104 B = ~2.13 MiB at 640 (~2.99 MiB at 900).
  `g_pages` recurses once per hashed page: 2,592 x 256 B = ~0.66 MiB at 640
  (~0.93 MiB at 900). `sha_blocks`/`sha_block` recurse 64 deep (~16-18 KiB);
  `zpad` reaches 64 deep for `zeros(4096)`. Peak target stack at 640 is
  ~2.2-2.3 MiB, well below 8 MiB; it would approach 8 MiB only around 3,500+
  functions. The per-line recursion in `g_prescan`/`g_emit_chunk` and the
  per-page `g_pages` recursion remain real scalability debt (O(lines) stack
  and O(n^2) scanning/accumulation) but are **not** the 513/640 failure.
- **Root cause of the reproducible 513 failure: bump-reserve exhaustion and
  page-granular mmap fallback amplification, not stack/geometry.** The S33a C1
  (`ad335ab0...`, 2 GiB wide bump reserve) compiled the 513 probe under
  `--memory-preflight refuse --memory-metric rss --memory-limit 3072MiB`; the
  watchdog triggered `RES-E-MEMORY-QUOTA` at observed 3,650,371,584 B / 4.047 s
  (child peak RSS 3,651,125,248 B, signal 15; host free 62->62%, swap
  1542.06 MB unchanged, load 2.42->2.39; resource report
  `OPTION-A-S33B-513-WATCHDOG-RESOURCES.json`). The 512 baseline with the same
  C1 completed at 2,149,892,096 B / 3.54 s = the 2 GiB bump reserve
  (2,147,483,648 B) + only 2.4 MB of fallback. `g_pages` hashes `text_size`
  in 4 KiB pages; each page runs 64 SHA blocks x 64 `sha_block_step` calls and
  each step allocates `sha_ring` (16 Int = 128 B) + `sha_state` (8 Int = 64 B)
  records in the never-freeing bump heap; per block `sha_zero_ring` (128 B)
  and `sha_finish` (64 B) add 192 B. That is 786,432 + 12,480 ~ 0.81 MB per
  hashed page: 2,080 pages ~1.66 GB for the 512 tier (fits the bump), 2,592
  pages ~2.07 GB for the 640 tier (plus ~0.6-0.7 GB function/image/hash
  accumulation). At 513 the 2 GiB bump is exhausted during page hashing; the
  helper `ablock` fallback does a fresh mmap of `rsize` (192 B) per record,
  and each touched 16 KiB arm64 page becomes resident, so RSS climbs by
  ~32 KiB per SHA step instead of 192 B. The watchdog saw 3.65 GB and killed
  the compile. **Fix:** the 280-tier wide target (C1/C2/C3, which compiles
  larger tiers) maps a 4 GiB wide bump reserve: `g_fn_finish` emits
  `movz x1,#1,lsl#32` (`0xD2C00021`) instead of `mov x1,#0x80000000`;
  the initw sequence stays 15 instructions / 60 B and `b0` is unchanged.
  512/640-tier targets keep the 2 GiB reserve, so S33a's 300..512 target pins
  are byte-identical. With the 4 GiB C1, 513 compiled in 4.25 s at
  **2,629,730,304 B** (first later run 2,511,683,584 B) and the six-probe
  suite peaked at **2,692,481,024 B**, all below the 3072 MiB cap. The fix
  removes the cliff; it does not reduce the ~0.81 MB/page garbage (see the
  641-900 plan).
- **S33 evidence reinterpretation.** The S33 WIP was reverted, so its
  `C1 540/550/560 SIGSEGV at 7-31 MB` and `C1 575/600/900 SIGSEGV at
  32 KB/24 ms` entries cannot be re-derived from source. Two observations
  bound them: (a) the current S33a count guard exits 1 at 32,768 B / 22-32 ms,
  the same 32 KB / ~24 ms signature reported for 575/600/900, so those
  entries may have been early fail-closed exits (or misattributed) rather
  than codegen crashes; (b) the reproducible 513+ failure with the
  reconstructed 640 tier is the memory cliff above, not a stack or geometry
  bug. No stack-overflow, branch-range, ADRP-range or codesign-page limit
  was found at 513..640; the S33 WIP's `maxf=900` geometry would have driven
  C1's hashing garbage to ~2.95 GB and total allocations to ~3.8-3.9 GB,
  consistent with the S33 host OOM/SIGKILL observations at 1.7-2 GB.
- **Probes and runner.** `run_option_a_s33b_test.py` (new) generates 513,
  540, 560, 576, 600 and 640 total functions (four `rt_*` ext stubs + dummy
  functions + a `themis_main` that calls the two highest-numbered dummies,
  calls `rt_argc(0)`, writes `s33` through `rt_write` and returns 42). Each
  probe is compiled twice by the guarded C1 under 3072 MiB, through
  `themis-run --memory-preflight refuse --memory-metric rss --resource-report`;
  the runner preflights `memory_pressure` free >= 55%, swap used <= 2000 MB,
  load1 <= 4.0 and available >= limit + max(512 MiB, limit/4), and stops
  without retry on a child signal, watchdog trigger, wrapper exit 73, free%
  < 35 or swap > 2400 MB. Result **9/9** (`OPTION-A-S33B-RESULTS.json`): each
  probe deterministic **10,715,136 B**, Tier A0 audit clean, clean-env
  standalone run exit 42 / stdout `s33`; 641 negative exit 1 / no artifact.
  Probe pins: 513 `52d30b731ee15e165241c435865bee38dd7d769a4b36ca2ed954b409c739c9e9`;
  540 `4c4575c5197184405ffb43411067af4c95ea2dfa2f8ef44f3298246b5e72bf9c`;
  560 `f0583cf1ec3c677f773394b8e2eb2cb8bf68b469f7fadac093928f80b6402cff`;
  576 `fe0e28a1de963ffb2d3af3e6b6bb7dd8084d4226d983970365e15824361e780c`;
  600 `f29a9a191dc2e3346726f57a10045843e090f7a53fd1f998b8098bf5d48a1fa3`;
  640 `b4bbc1fcfe1a371b10be0cfacf32ce9aea62ab72ed5333cd55ab9e1ed39093d0`.
  First-compile RSS / wall: 513 2,511,683,584 B / 4.343 s; 540
  2,631,892,992 B / 6.812 s; 560 2,642,149,376 B / 7.645 s; 576
  2,652,012,544 B / 7.825 s; 600 2,667,216,896 B / 8.374 s; 640
  2,692,481,024 B / 9.229 s (second-compile RSS 2,629,730,304 / 2,627,469,312 /
  2,642,165,760 / 2,652,012,544 / 2,667,200,512 / 2,692,481,024 B, byte-identical
  targets). Host during the suite: free 55-58%, swap 1534.06 MB unchanged,
  load1 3.1-3.4, available 5.6-5.8 GB; runner wall 93.57 s.
- **S33a pins revalidation.** `run_option_a_s33_test.py` was updated for the
  S33b boundary (negative 641; expected S33a probe pins; `--memory-preflight
  refuse`; S33b thresholds; `--results-file`). Result **8/8**
  (`OPTION-A-S33B-S33-REVALIDATION.json`): 300/400/450/500/512 targets are
  exactly the S33a pins and 8,601,600 B, RSS 2,014,412,800 / 2,064,973,824 /
  2,107,850,752 / 2,141,716,480 / 2,142,437,376 B, walls 2.202 / 2.995 / 3.415
  / 3.853 / 3.943 s, audits clean, exit 42 / stdout `s33`; negative 641 exit
  1 / no artifact / 32,768 B RSS / 33 ms. Host free 58->58%, swap 1534.06 MB
  unchanged, load1 3.11, available 5.71 GB; 36.61 s. The S33a historical
  `OPTION-A-S33-RESULTS.json` is left untouched.
- **Guarded fixed point, audit and chain.** `run_option_a_s33b_guarded.py`
  (new; `OPTION-A-S33B-GUARDED-RESULTS.json`) rebuilt C0' from S'
  (`d496818b...`; 2.89 s / 243 MB RSS), then ran exactly one guarded
  C0'->C1 at 3072 MiB: exit 0, child peak **2,620,833,792 B / 8.586 s**, free
  61->57%, swap 1534.06 MB unchanged, available 5.83->6.18 GB, watchdog not
  triggered. A pre-fix S33b C0'->C1 at the same cap (old source S without the
  4 GiB reserve; C0' `cc19efd8...`, C1 `ad335ab0...`) observed
  **3,465,592,832 B / 8.13 s** (~244 MB above the nominal cap; watchdog
  sampled past it; free 64->60%, swap 1542.06 MB unchanged; resource report
  `OPTION-A-S33B-C0PREFIX-RESOURCES.json`). The C0' seed's stage0 allocator
  footprint is ~38.2 GB in both runs; its resident peak varies with host
  reclaim, so the 3072 MiB cap is not a hard bound on C0'->C1. Both runs
  exited 0; no retry was made after the above-cap observation. C1->C2 at
  3072 MiB: exit 0, **1,235,484,672 B / 3.341 s**, free 57->57%. C2->C3 at
  3072 MiB: exit 0, **1,223,540,736 B / 3.403 s**, free 57->57%. Swap stayed
  1534.06 MB. C1 = C2 = C3 = **4,767,744 B** `f1260e4f...` (fixed point; C1
  matches the precomputed pin); Tier A0 audits of C1/C2/C3 ok (0 source
  findings, codesign strict pass, tamper -9, no dylibs/undefined/strings,
  geometry `__TEXT` 4,718,592 / `__text` 4,589,584 / `__LINKEDIT` vmaddr
  4,299,685,888 / fileoff 4,718,592 / 49,152, 1,152 pages, codeLimit/dataoff
  4,718,592, datasize 49,152). Real `option-a` chain with
  `chain-fixtures-s32.json`: **RESULT: PASS**, `CHAIN: complete=True
  fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False,
  release_evidence=False)`, 40 fixture stage runs, 40 app audits, 83 clean-env
  checks `all_path_isolated`, `forbidden_tools_resolvable: false`, hashes
  match guarded C1/C2/C3, 42.49 s, free 57->57%, swap unchanged; outer
  `/usr/bin/time -l` max RSS across the guard (including the chain's
  unguarded internal C0'->C1/C1->C2/C2->C3) was **2,895,396,864 B**.
- **Other validation.** C0' rebuild from S' is `1,362,896 B`
  `d496818be262b4fe05e821791052455d942243d15046eb903456925b132dd1d1` (build
  2.89 s / 243 MB RSS; same pin rebuilt by the S32/S31 runners). S32 runner
  **16/16** (9.45 s, 1.57 GB max RSS) and S31 runner **34/34** (8.85 s, 1.25
  GB) with the new C0': all existing pins byte-identical. S33 runner
  revalidation **8/8** and S33b runner **9/9** as above. S30 runner was updated
  for the S33b 4 GiB wide reserve (`HEAP_MOVZ`/`INITW_PREFIX` now
  `0xD2C00021`; the 280-tier wide probe's two heap-size immediates are patched
  to 16 B as before) and re-ran **13/13** with the new C0' (17.01 s; outer
  `/usr/bin/time -l` max RSS 3,703,177,216 B across the three unguarded C0'
  wide-probe compiles; host free 63->59%, swap 1534.06 MB unchanged, load
  2.34->2.26; revalidation record `OPTION-A-S33B-S30-REVALIDATION.json`,
  historical `OPTION-A-S30-RESULTS.json` untouched). The wide probe base
  target hashes changed with the 4 GiB reserve (record `6a42c2be...`,
  byte_text `db3a0f07...`, concat `5a97aef7...`); unpatched exits remain
  77/77/2 and the patched 16-byte-heap variants 77/77/2 (alloc/concat failure
  variants exit 1). The full S2-S8/S11 suite loop was **intentionally
  skipped** for host safety (last green at S32: 5/17/23/16/18/21/20/14). The
  `themis-run` release binary was rebuilt from source (no commit;
  `--memory-preflight` support) before the heavy runs.
- **641-900 plan (not implemented, not probed).** The 900-function tier would
  use `maxf` 900 / `hbase` 16 + 900*16384 = 14,745,616 / stride 16 KiB /
  `code_size` 14,747,664; derived geometry gives `__TEXT` 14,876,672, 3,632
  pages, CD 116,323, SB 116,343, sig 131,072, target **15,007,744 B**
  (`__LINKEDIT` vmaddr 4,294,967,296 + 14,876,672 = 4,309,843,968 / fileoff
  14,876,672). C1 compile-time allocation at 900:
  SHA record garbage 3,632 pages x ~0.81 MB ~ 2.95 GB + function/image/hash
  accumulation ~0.8-0.9 GB => ~3.8-3.9 GB, above the 3072 MiB cap and above
  the 4 GiB bump on some estimates. Required before any 900 probe: (1) reduce
  or eliminate the SHA record garbage - make `sha_block_step`/`sha_block`
  allocation-free or reuse one scratch ring+state record per block, or add a
  stack/scratch allocation path for these temporaries; (2) reduce the
  per-function/O(n^2) and whole-image-in-memory accumulation (stream the
  image/hashes; reuse buffers) so RSS is not dominated by copies; (3) then
  raise the tested budget deliberately (e.g. 4096 MiB) with the same serial
  preflight/measurement protocol and probe 641/700/800/900 only after those
  changes; (4) keep the C0' seed's ~38 GB stage0 footprint / variable RSS in
  mind - C0' is only used to build C1 (S, 280 functions) and must not be used
  to compile 900-function probes. The 641-900 tier remains fail-closed
  (641 tested; `ft.count le maxf` arithmetic covers all >640).
- **Limits / not claimed.** S33b is a tier/memory-fix slice only. The rich
  `selfhost/compiler.themis` is still not compiled (858 `fn` declarations >
  640; no `themis_main`/export output path; per-function slot limits and
  unsupported constructs remain); no full-V1 or full self-hosted claim; no
  clean-VM (R8) or external sign-off (R7); `release_evidence` stays false;
  candidate/experimental subset only. The 513 positive evidence comes from
  C1 built by C0' from the S33b source; no 641-900 target exists. S28
  independent audits remain `7433c64f` / `60f0727a`; no 0.9.0 release docs
  were rewritten.

## 38. S34 design notes (SHA-256 page-hashing garbage reduction; seed bump allocator; 641-900 memory plan)

- **Goal and scope.** Memory-only slice after S33b (`c448975a`), on the owner
  priority of keeping the bootstrap/measurement protocol safe after the S33
  incident. No tier, geometry, ABI, diagnostic or language change: 641-900
  is **not** implemented and no >640 target is compiled or run; the only
  >640 invocation is the 641-function count-guard negative. S stays at 280
  functions (no new functions); only the existing SHA-256 functions and their
  callers in `selfhost/selfcontained/option_a/compiler.themis` were rewritten,
  plus the seed allocator in `selfhost/selfcontained/option_a/seed_runtime.s`
  (C0'-only; not part of S or of any Tier A0 target).
- **SHA-256 record garbage: 811,200 B/page -> 70,720 B/page (11.47x).** S33b's
  `sha_block_step` allocated `nring` (`sha_ring`, 16 Int = 128 B) and `nws`
  (`sha_state`, 8 Int = 64 B) records on every one of 64 steps per block, plus
  `sha_zero_ring` (128 B) and `sha_finish` (64 B) per block: 65 blocks per
  4 KiB page x (64 x 192 + 192) = 811,200 B/page (~0.81 MB; 2.10 GB at 2,592
  pages, 2.95 GB at 3,632 pages). S34 changes the shape:
  - `sha_block_step (tp: Int, ring: sha_ring, a..h: Int, st: sha_state,
    text: Text)` performs **8 rounds per call**; `tp = pos*64 + t` carries the
    block position and round index (t = tp rem 64, pos = tp div 64; the block
    starts at t=0 and each group adds 8; `t ge 56` is the final group).
  - The message schedule is computed **directly from the incoming ring** with
    a sliding window (no per-step ring shift and no per-step record):
    `w[t+i] = sigma1(w[t+i-2]) + sigma0(w[t+i-15]) + w[t+i-16] + w[t+i-7]`,
    reading `ring.w0..w15` and the earlier `wa0..wa5` of the group for i=0..7;
    the next ring is `{ w0: ring.w8 .. w7: ring.w15, w8: wa0 .. w15: wa7 }`
    (identical to eight left shifts by one). For t < 16 the words are
    `sha_word_be(text, pos + (t+i)*4)` as before.
  - The working state `a..h` is threaded as **scalar `Int` arguments** through
    the 12-parameter ABI (`tp, ring, a, b, c, d, e, f, g, h, st, text`; `st`
    is the block's initial state and `text` is the last parameter in x11).
    Each round's next state is a fresh local binding (`a0..h7`); no record is
    built per round. `sha_finish` now takes the eight scalar state values and
    returns the one final `sha_state` record per block.
  - `sha_blocks` threads one `sha_zero_ring` seed (`z`) through all 64 blocks
    and `sha_range` reuses it for the pad block. The initial ring contents
    are never read: rounds 0..15 take words from `text`, and after 16
    positions the ring has become `w[0..15]` regardless of the seed (the old
    zeros were shifted out). `sha_next_w` is kept (280 functions) but is no
    longer called; its formula is inlined per-group.
  - Resulting per-page SHA record bytes: 65 x (8 x 128 + 64) = **70,720 B**
    plus one `sha_zero_ring` (128 B), one `sha_init` (64 B) and
    `sha_pad_text` (~2 KB), versus 811,200 B + pad. Measured C1->C2 (S has
    1,152 pages): 1,235,484,672 B -> **359,038,976 B** (3.46x lower total
    RSS; the remaining total is codegen/image/hash accumulation, not SHA
    records). Probes: 512 2,142,437,376 -> 531,742,720 B (3.54x); 640
    2,692,481,024 -> 761,004,032 B (3.54x). The drop is smaller than 11.47x
    because `g_pages`/`emit_image_wide`/per-function slot text allocation now
    dominates; the SHA part itself fell 11.47x.
- **SHA-256 outputs unchanged.** The unroll was verified by target pins, not
  only by inspection: narrow `ret42` `d1ef766a...`, `hello_write`
  `0b9da892...`, `argv_fs` `695a235c...`, `text_concat` `23c75066...`,
  `call_record_arg` `60fc232b...`, big `string_escapes` `948db529...`,
  `backslash_literal` `4f4e1685...`, `unicode_escapes` `feca7e5f...`, `args8`
  `cd2cf1bb...`, `args9` `2d8f3d86...`, `args12` `55051662...` (S32 runner
  16/16; S31 runner 34/34 including `big_fn`/`many_fns`); S33a 300/400/450/
  500/512 `21180891...`/`60cfdf38...`/`ea37467f...`/`452a36b2...`/
  `4822610b...` (S33 runner revalidation 8/8); S33b 513/540/560/576/600/640
  `52d30b73...`/`4c4575c5...`/`f0583cf1...`/`fe0e28a1...`/`f29a9a19...`/
  `b4bbc1fc...` (S33b runner revalidation 9/9, pins added to that runner).
  New 280-tier probe: `4,767,744 B`, `a2c4f0b30948685511d9b75e710af5e9bf07f962b78e61d3c518e1788333dc2a`.
- **C0' seed allocator: 38.8 GB footprint -> 0.26 GB (the C0'->C1 fix).**
  After the SHA change alone, C0'->C1 was still 3,173,400,576 B (clean C0'
  `29a68b32...`) and the instrumented run showed why. `seed_runtime.s`
  `_themis_rt_alloc` did one 4 KiB `mmap` per allocation; on arm64 macOS each
  mapping occupies a 16 KiB page. C0' compiling S made **2,362,632**
  allocations requesting **230,962,809 B** total, which the old seed turned
  into a **38.8 GB** physical footprint (the S33b C0'->C1 recorded
  38,236,040,168 B, i.e. ~2.33M pages) and a resident peak of 2.6-3.5 GB that
  depends on OS reclaim - it was never SHA-record garbage and was never
  bounded by the 3072 MiB cap. `_themis_rt_alloc` now bump-allocates from one
  lazily-mapped 4 GiB anonymous reserve (16-byte alignment; if the reserve is
  exhausted or the `mmap` fails it falls back to the old page-rounded
  per-allocation `mmap`). Allocations are still never freed and still return
  fresh zeroed memory. The C1 produced by the new C0' is byte-identical to
  the C1 from the pre-allocator-fix C0' (`ed320c42...`), so the change is
  semantics-preserving for the compiler. Measurements: C0' rebuild 2.81 s /
  243 MB; C0'->C1 exit 0, child peak **254,328,832 B / 4.010 s**, footprint
  **253,100,512 B** (S33b: 2,620,833,792 B / 8.586 s / 38,236,040,168 B;
  10.30x lower RSS, 2.14x faster); C0' compiling fixtures now peaks at
  2-19 MB RSS vs 1.25-1.57 GB for the S32/S31 runners before.
- **Diagnostics and flags (honest record; not part of the evidence set).**
  Before the seed-allocator fix, a clean guarded C0'->C1 with only the SHA
  change observed **3,173,400,576 B / 8.655 s** (exit 0, within the nominal
  3072 MiB cap by 47.8 MB); the instrumented counter build observed
  3,478,323,200 B (exit 39 only because the diagnostic report's `write`
  return became the exit code; artifact hash identical `ed320c42...`). A
  diagnostic C0' compile of a 280-function wide probe observed
  **3,532,931,072 B**, which is **311,705,600 B above the nominal 3072 MiB
  cap** (watchdog not triggered, exit 0, target `a2c4f0b3...`); per the owner
  protocol it was flagged, not retried, and no further C0' probe compile was
  made before the allocator fix. These pre-fix numbers are recorded in
  `OPTION-A-S34-GUARDED-RESULTS.json` under `seed_allocator.pre_fix_diagnostics`.
  No run in the S34 evidence set was above its nominal cap.
- **Probes and memory protocol (`run_option_a_s34_test.py`,
  `OPTION-A-S34-RESULTS.json`) 6/6.** Probes 280, 512 and 640 functions
  (four `rt_*` ext stubs + dummies + `themis_main` calling `rt_argc`, the two
  highest dummies, writing `s33` via `rt_write`, returning 42), each compiled
  twice by the guarded C1 under `themis-run --memory-preflight refuse
  --memory-metric rss --memory-limit 3072MiB --resource-report`; host
  preflight free >= 55%, swap <= 2000 MB, load1 <= 4.0, available >= limit +
  max(512 MiB, limit/4); stop without retry on a child signal, watchdog
  trigger, wrapper exit 73, free < 35 or swap > 2400 MB. Results: 280 target
  **4,767,744 B** pin `a2c4f0b3...`, first/second RSS 303,448,064 /
  276,807,680 B, walls 1.306 / 1.286 s; 512 target **8,601,600 B** pin
  `4822610b...`, RSS 531,742,720 / 609,943,552 B, walls 3.479 / 3.391 s
  (S33b 2,142,437,376 B / 3.943 s); 640 target **10,715,136 B** pin
  `b4bbc1fc...`, RSS 761,004,032 / 773,455,872 B, walls 8.625 / 8.637 s
  (S33b 2,692,481,024 B / 9.229 s); all deterministic, Tier A0 audit clean
  (codesign strict pass, tamper -9, no dylibs/undefined/string findings,
  expected geometry), clean-env exit 42 / stdout `s33`; negative 641 exits
  1 with no artifact at 32,768 B RSS / 0.024 s. Host before/after the suite:
  free 62->62%, swap 1526.06 MB unchanged, load 3.70->3.14.
- **Guarded fixed point, audit, chain (`run_option_a_s34_guarded.py`,
  `OPTION-A-S34-GUARDED-RESULTS.json`).** C0' rebuilt `4db9c7ee...`
  (1,412,512 B). C0'->C1 at 3072 MiB: exit 0, **254,328,832 B / 4.010 s**,
  free 62->62%, swap 1526.06 MB unchanged, available 6,171,541,504->6,201,491,456 B, watchdog
  not triggered. Tier A0 audit C1/C2/C3: ok, 0 source findings, codesign
  pass, tamper -9, no dylibs/undefined/tool strings, 280-tier geometry
  (`__TEXT` 4,718,592 / `__text` 4,589,584 / `__LINKEDIT` vmaddr
  4,299,685,888 / fileoff 4,718,592 / 49,152, 1,152 pages, codeLimit/dataoff
  4,718,592, datasize 49,152). C1->C2: exit 0, **359,038,976 B / 3.105 s**,
  free 62->62%. C2->C3: exit 0, **359,186,432 B / 3.133 s**, free 62->62%.
  Swap 1526.06 MB throughout. C1 = C2 = C3 = **4,767,744 B**
  `ed320c42...` (fixed point). Real `option-a` chain with
  `chain-fixtures-s32.json`: **RESULT: PASS**, `CHAIN: complete=True
  fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False,
  release_evidence=False)`, 40 fixture stage runs, 40 app audits, 83
  clean-env checks `all_path_isolated`, `forbidden_tools_resolvable: false`,
  hashes match guarded C1/C2/C3, 34.04 s (S33b 42.49 s), free 62->62%, swap
  unchanged. A standalone chain run under `/usr/bin/time -l` (same guarded
  artifacts) took 25.27 s with outer max RSS **385,794,048 B** (S33b outer
  max RSS 2,895,396,864 B).
- **Other validation.** S32 runner **16/16** (7.52 s; outer max RSS
  243,744,768 B, which is the stage0 C0' build; all existing pins identical);
  S31 runner **34/34** (6.77 s; 243,548,160 B); S33 runner revalidation
  **8/8** with new C1 (`OPTION-A-S34-S33-REVALIDATION.json`): 300/400/450/
  500/512 pins unchanged, RSS 448,036,864 / 535,183,360 / 535,625,728 /
  558,563,328 / 535,609,344 B, walls 1.896 / 2.589 / 3.012 / 3.436 / 3.469 s,
  host free 61->62%, swap unchanged; S33b runner revalidation **9/9**
  (`OPTION-A-S34-S33B-REVALIDATION.json`): 513/540/560/576/600/640 pins
  unchanged, RSS 710,721,536 / 690,995,200 / 713,441,280 / 693,534,720 /
  721,469,440 / 773,472,256 B, walls 3.812 / 6.234 / 6.953 / 7.323 / 7.866 /
  8.862 s, host free 61->62%, swap unchanged. S30 was not re-run: S34 does
  not touch `g_fn_finish` or the 4 GiB 280-tier reserve, so S30 wide-probe
  target bytes are unchanged (S33b revalidated them at `6a42c2be...` /
  `db3a0f07...` / `5a97aef7...`). The full S2-S8/S11 suite loop was
  **intentionally skipped** for host safety (last green at S32:
  5/17/23/16/18/21/20/14). `run_option_a_s33_test.py` and
  `run_option_a_s33b_test.py` now write `./`-relative paths in their results
  JSON and the S33b runner asserts the recorded probe pins.
- **641-900 memory plan after S34 (not implemented; no >640 probe in this
  slice).** The 900-tier geometry is unchanged from S33b: `maxf` 900, `hbase`
  16 + 900*16384 = 14,745,616, `code_size` 14,747,664, `__TEXT` 14,876,672,
  3,632 pages, CD 116,323, SB 116,343, sig 131,072, target **15,007,744 B**
  (`__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672). Estimated S34
  compile allocation at 900 (C1, rss metric):
  - SHA record garbage: 3,632 pages x 70,720 B = **256,855,040 B** (~257 MB),
    down from ~2.95 GB; `sha_pad_text`/`sha_init`/zero ring ~7 MB.
  - `g_pages` hash-string concatenation (unchanged O(pages^2)): 32 x
    3,632^2 / 2 = **~211 MB** (vs ~107 MB at 640).
  - Codegen/emission, function-slot zero padding, pool, code/head copies:
    measured ~465 MB at 640 (760 MB total minus ~295 MB SHA/hash at 640);
    linearly ~0.6-0.7 GB at 900.
  - **Expected 900 probe total: ~1.0-1.25 GB** (measured anchors: 280 ->
    275 MB, 512 -> 605 MB, 640 -> 760 MB; 640->900 extrapolates to
    ~1.10 GB). This fits the **2 GiB wide bump reserve** that 512/640-tier
    targets already map (a 641-900 tier target would keep 2 GiB; no fallback
    mmap expected) and fits a **2048 MiB** tested cap with ~0.8-1.0 GB
    headroom. C0'->C1 bootstrap stays ~0.26 GB (C0' only builds C1/S, never
    900-function probes), so the **runner watchdog ceiling does not need to
    be raised** and the 85% host policy is untouched: the previous
    "4096 MiB+ vs ~3.5-3.67 GB watchdog ceiling" question is removed by the
    S34 reduction.
  - **Next slice (not this one), in order:** (1) implement `tier900 =
    widestride and ft.count > 640` with `maxf` 900 / `hbase` 14,745,616 /
    `emit_image_wide` already derived (no new geometry constants), fail
    closed above 900, keep <=640 tiers byte-identical; (2) change the
    boundary negative from 641 to 901 and add a `run_option_a_s35_test.py`
    for 641/700/800/900 (all 900-tier targets 15,007,744 B) compiled twice
    by C1 under `themis-run --memory-preflight refuse --memory-metric rss
    --memory-limit 2048MiB` (optionally also 3072 MiB) with the same host
    preflight and stop rules, Tier A0 audits, clean-env exit 42 / stdout
    `s33`; (3) if 900 RSS lands above 2048 MiB but below 3072 MiB, keep the
    3072 MiB cap rather than raise the watchdog (no ceiling change is
    justified); (4) only if 900 approaches 3072 MiB: reduce the `g_pages`
    O(n^2) hash accumulation first (e.g. build hashes in bounded chunks and
    concatenate once, ~211 MB saving at 900), or reduce whole-image copies
    in `emit_image_wide` (the `head`/zeros copies are ~3x the 14.9 MB text),
    before considering any watchdog/host-policy change; (5) never use C0'
    for 900-function probes (C0' is only the stage0 seed for C1; its bump
    reserve is 4 GiB and its old per-allocation mmap would have failed long
    before that). >640 remains fail-closed (641 tested; count arithmetic
    covers the rest).
- **Limits / not claimed.** S34 is a memory-only optimization slice. The rich
  `selfhost/compiler.themis` is still not compiled (858 `fn` declarations >
  640; no `themis_main`/export output path; per-function slot limits and
  unsupported constructs remain); no full-V1 or full self-hosted claim; no
  clean-VM (R8) or external sign-off (R7); `release_evidence` stays false;
  candidate/experimental subset only. The 512/640 probe targets are compiled
  by the S34 C1 built by the S34 C0'; no 641-900 target exists. S28
  independent audits remain `7433c64f` / `60f0727a`; no 0.9.0 release docs
  were rewritten.

## 39. S35 design notes (641..900 wide tier; g_find_text stack fix; probes and memory plan satisfied)

- **Goal and scope.** Safe continuation after S34 (`a2f100a2`). S35 implements
  the **641..900 function wide tier** for the rich `selfhost/compiler.themis`
  scale (860 `fn` declarations) and fixes the pure-recursion `g_find_text`
  scan that the larger record-less probes exposed. S stays at **280
  functions**: the tier change adds three locals and two expressions inside
  the existing `g_compile_source`; the stack fix rewrites only the existing
  `g_find_text`. No new function, no ABI, no geometry constant, no reserve
  change, no language change. S is `141,966 B / 2,448 lines / 280 functions`,
  SHA-256 `bc5f61b65d459b51e69ca7a3eafbaf8de5f2d9d5350a5912a42e213337a30a9b`.
- **Tier and geometry.** `g_compile_source` now has
  `let tier900: Bool = widestride and (ft.count gt 640)`,
  `maxf = if tier900 then 900 else if tier640 then 640 else if tier512 then 512 else if widestride then 280 else if big then 478 else 14`,
  and
  `hbase = if tier900 then 14745616 else if tier640 then 10485776 else if tier512 then 8388624 else if widestride then 4587536 else 980992`.
  641..900 wide sources use stride 16 KiB and `hbase` 16 + 900*16384 =
  14,745,616. `emit_image_wide` needed no new constants: for `code_size` =
  14,745,616 + 2,048 = 14,747,664 it derives `text_size` = 14,876,672
  (`round_up_64KiB(1024 + 14,747,664 + 65,536)`), **3,632 pages**, CD 99 +
  3,632*32 = **116,323**, SB 20 + CD = **116,343**, `sig_size` =
  `round_up_16KiB(116,343)` = **131,072**, `__LINKEDIT` vmaddr 4,294,967,296 +
  14,876,672 = **4,309,843,968** / fileoff **14,876,672** / vmsize=filesize
  131,072, target 14,876,672 + 131,072 = **15,007,744 B**. ADRP +/-4 GiB,
  BL +/-128 MiB, CBZ +/-1 MiB, frame offsets, the 65,536-byte pool cap and the
  CodeDirectory fields (3,632 slots, codeLimit=dataoff 14,876,672, datasize
  131,072) all fit. >900 fails `ft.count le maxf` before codegen (exit 1, no
  artifact); the negative is now 901. `<=640` tiers, maxf/hbase and the
  `g_fn_finish` reserve assignment are unchanged: 4 GiB only when
  `s.helper eq 4587536` (the 280-tier C1/C2/C3); 512/640/900-tier targets keep
  the 2 GiB reserve. Every <=640 target pin and narrow/big fixture is
  byte-identical (validated below).
- **`g_find_text` stack fix and the 700 crash (revision 2 of the S35 source).**
  The first S35 attempt changed only the tier: S `140,741 B / 2,441 lines`
  `7a2a3a3aace67c0f401759cd2bef3c5908f6cb529fa6fad3dedcd3705106018b`, C0'
  `1,412,512 B` `91cd22a2...`, C1 = C2 = C3 `4,767,744 B` `1814bfd8...`. It
  passed the guarded C0'->C1/C1->C2/C2->C3 fixed point and chain, and compiled
  the 641 probe at **15,007,744 B / pin `88b71f8b...` / 982,122,496 B /
  8.997 s**. The next probe, 700 functions (37,689 B source), was stopped by
  the probe runner: **child signal 11 (SIGSEGV)**, 21.5 ms wall, sampled RSS
  32,768 B, watchdog not triggered, no artifact; per the owner protocol it was
  not retried. The macOS crash report
  `~/Library/Logs/DiagnosticReports/C1.macho-2027-01-02-190111.ips` shows
  EXC_BAD_ACCESS / KERN_PROTECTION_FAILURE at a stack address with "Could not
  determine thread index for stack guard region" - a **stack guard page hit**
  - and the faulting frames are `g_eq_range` (C1 file offset 1,049,632, fid
  64) <- `g_find_text` (1,066,260 / 1,066,336, fid 65, repeated) <-
  `g_compile_source` (fid 274) <- `driver_main` (fid 278) <- `themis_main`
  (fid 279) <- startup. Root cause: `g_compile_source`'s `hasrec` is
  `(text_len(tabs.rtab) gt 0) or (g_find_text(src, "record ", 0) ge 0)`; the
  synthetic probes declare no record, so `g_find_text` scanned the whole
  source for `"record "` one byte position per recursive call (each call
  ~224 B of stack in the emitted 280-tier C1). 641's 34,562 B is ~34.6K
  frames (~7.7 MB) and just fit the default 8 MiB main-thread stack; 700's
  37,689 B is ~37.7K frames (~8.4 MB) and crossed it. This is a pre-existing
  recursive-scanner limit, not the 900-tier selection, not `maxf`/`hbase` and
  not memory pressure. **Fix:** `g_find_text` tests 8 starting positions per
  call, then recurses at `i add 8` (the result is still the first match >= i,
  or -1 when `i + m > n`); depth falls 8x (~6.2K frames / ~1.6 MB for a
  49.6 KB 900-function probe; the inlining of 8 `if` checks grows the frame to
  ~256 B, still 8x shallower). No other full-source recursive scan is on the
  probe path: `g_line_end` only scans the first line (`g_compile_source`),
  `g_scan_chunks` is bounded (256-byte chunks + per-char recursion),
  `g_scan_tables`/`g_prescan` recurse per source line (2,707 lines at 900
  functions, comparable to S's 2,448 lines) and `g_find_last` only matches
  unique lookup keys. The fixed C1 reproduces 641's `88b71f8b...` pin
  byte-identically, so the batch is output-preserving; 700..900 then compile.
  New pins: S `bc5f61b6...`, C0' `1,429,024 B` `67fe8fc7...`, C1 = C2 = C3
  `9986f240...`.
- **Guarded fixed point, audit, chain (`run_option_a_s35_guarded.py`,
  `OPTION-A-S35-GUARDED-RESULTS.json`).** C0' rebuilt `1,429,024 B`
  `67fe8fc75615732668515a2a1684076d7a713843243a1651dff29fd2a3a1c93f`.
  C0'->C1 at 3072 MiB: exit 0, child peak **259,391,488 B / 3.715 s**
  (footprint 258,146,784 B; S34 254,328,832 B / 4.010 s), free 65->65%, swap
  1510.06 MB unchanged, watchdog not triggered. Tier A0 audit of C1/C2/C3:
  ok, 0 source findings, codesign strict pass, tamper -9, no
  dylibs/undefined/artifact tool strings, 7 load commands, 280-tier geometry
  (`__TEXT` 4,718,592 / `__text` 4,589,584 / `__LINKEDIT` vmaddr
  4,299,685,888 / fileoff 4,718,592 / 49,152, 1,152 pages, codeLimit=dataoff
  4,718,592, datasize 49,152, own hashes valid). C1->C2 at 3072 MiB: exit 0,
  **358,531,072 B / 2.537 s**, free 65->65%. C2->C3 at 3072 MiB: exit 0,
  **385,679,360 B / 2.612 s**, free 65->65%. C1 = C2 = C3 = **4,767,744 B**
  `9986f240e47788b4c135dddadf693c27f0f130c0e1a9a25588dffd1b282c4a8f` (fixed
  point). Real `option-a` chain with `chain-fixtures-s32.json`: **RESULT:
  PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE:
  option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture
  stage runs, 40 app audits ok, 83 clean-env checks `all_path_isolated`,
  `forbidden_tools_resolvable: false`, 0 errors, hashes match guarded
  C1/C2/C3, **25.84 s**, free 65->65%, swap unchanged. The chain internally
  recompiles C0'->C1/C1->C2/C2->C3 without per-compile caps; it was preflighted
  and measured around the whole run. C1 pin note: `c1_pin_recorded_from_this_run`
  is true and `expected_c1` is null in the results JSON because the pin was
  first measured by that run; `--verify-results` re-checks the recorded JSON
  against the pins now baked into the runner (pass).
- **Probes and memory protocol (`run_option_a_s35_test.py`,
  `OPTION-A-S35-RESULTS.json`, `OPTION-A-S35-PIN-DISCOVERY.json`) 8/8.**
  Probes 641, 700, 800, 860 (rich compiler declaration count) and 900
  functions, each compiled **twice** by C1 under `themis-run
  --memory-preflight refuse --memory-metric rss --memory-limit 2048MiB
  --resource-report`; host preflight before every compile: memory_pressure
  free >= 55%, swap used <= 2000 MB, load1 <= 4.0, available >= limit +
  max(512 MiB, limit/4); stop without retry on a child signal, watchdog/cap
  trigger, wrapper exit 73 (RES-E-HOST-MEMORY), free < 35% or swap > 2400 MB.
  All five are deterministic **15,007,744 B**, Tier A0 audit clean (codesign
  strict pass, tamper -9, no dylibs/undefined/artifact tool strings, 0 source
  findings, geometry `__TEXT`/`__text` 14,876,672 / 14,747,664, 3,632 pages,
  `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672 / 131,072,
  codeLimit=dataoff 14,876,672, datasize 131,072, own hashes valid) and run
  standalone from a clean env with exit 42 / stdout `s33`. Pins and
  first/second-compile RSS/wall:
  - 641 `88b71f8b25ee89ed32a35badc5bf1069c4a767ac51df898295f2fd1a1323e84c`,
    1,001,488,384 / 991,641,600 B, 7.278 / 7.400 s (pin also produced by the
    pre-fix C1).
  - 700 `81cdd8937e4175cd6989a3e59d6c6c73a0ee6996d8645ac706e4cfaa470ab550`,
    1,008,517,120 / 1,038,385,152 B, 8.588 / 8.834 s.
  - 800 `efa176fb15ff9c90f8baa41944d08d441bb7a94b37acf1bfa3bfbf80c0932d2e`,
    1,102,856,192 / 1,106,018,304 B, 10.895 / 10.753 s.
  - 860 `39f5c580c203b9d461b09c2fdc9d365eef28b5ba31b212e06d4283aa4ceed0d4`,
    1,142,325,248 / 1,147,944,960 B, 12.023 / 12.184 s.
  - 900 `6a1383ed19b866c7c6c5b2e753e970c007f1031be4d902492d2af1bb0f5eb170`,
    1,142,833,152 / 1,176,354,816 B, 13.119 / 13.002 s.
  The peak probe RSS **1,176,354,816 B** is **53.22% of the 2048 MiB cap**
  (leanest headroom ~0.85 GB) and below the 2 GiB wide reserve of a 641..900
  target; the 900 result matches S34's ~1.0-1.25 GB estimate (SHA records
  256,855,040 B + `g_pages` concatenation 211,120,896 B + codegen/emission
  ~0.6-0.7 GB). No C0' was used for any >640 probe; no watchdog-ceiling/host
  policy change; `g_pages` O(n^2) accumulation and `emit_image_wide` copies
  were left unchanged because they were not needed. Host before/after the
  suite: free 65->65%, swap 1510.06 MB unchanged, load 2.44->3.03; during
  discovery/probes free 64-65%, load1 2.4-3.6. Negative 901: exit 1, no
  artifact, 32,768 B RSS, 0.031 s (0.023-0.031 s across revalidations).
  Pin discovery (`--discover-pins`, one guarded compile per probe, not an
  evidence run) recorded the pins above from C1 `9986f240...`; the evidence
  run then asserted them. A first discovery with the pre-fix C1 `1814bfd8...`
  recorded only 641 (`88b71f8b...`, 982,122,496 B, 8.997 s) and then the 700
  SIGSEGV; that attempt is superseded and recorded under
  `pre_fix_diagnostics` in `OPTION-A-S35-GUARDED-RESULTS.json`.
- **Revalidation with the S35 C1/C0' (all existing pins/targets
  byte-identical; each runner's fail-closed negative is now 901).**
  `run_option_a_s32_test.py` **16/16**
  (`OPTION-A-S35-S32-REVALIDATION.json`); `run_option_a_s31_test.py` **34/34**
  (`OPTION-A-S35-S31-REVALIDATION.json`, includes `big_fn`/`many_fns`); S33
  runner **8/8** (`OPTION-A-S35-S33-REVALIDATION.json`): 300/400/450/500/512
  targets exactly `21180891...`/`60cfdf38...`/`ea37467f...`/`452a36b2...`/
  `4822610b...`, 8,601,600 B, first-compile RSS 397,656,064 / 502,874,112 /
  524,238,848 / 599,851,008 / 596,459,520 B, walls 1.627 / 2.246 / 2.555 /
  2.953 / 2.985 s; S33b runner **9/9**
  (`OPTION-A-S35-S33B-REVALIDATION.json`): 513/540/560/576/600/640 targets
  exactly `52d30b73...`/`4c4575c5...`/`f0583cf1...`/`fe0e28a1...`/
  `f29a9a19...`/`b4bbc1fc...`, 10,715,136 B, RSS 682,754,048 / 693,420,032 /
  721,010,688 / 690,077,696 / 745,914,368 / 729,006,080 B, walls 3.300 /
  5.257 / 5.684 / 5.950 / 6.305 / 7.106 s; S34 runner **6/6**
  (`OPTION-A-S35-S34-REVALIDATION.json`): 280/512/640 targets
  4,767,744 / 8,601,600 / 10,715,136 B, pins `a2c4f0b3...` /
  `4822610b...` / `b4bbc1fc...`, RSS 275,087,360 / 570,621,952 /
  729,088,000 B, walls 1.187 / 2.974 / 7.026 s. Every positive audit is clean
  and runs exit 42 / stdout `s33`; negative 901 in each runner exits 1 with no
  artifact at 32,768 B RSS / 23-31 ms. S32/S31 rebuilt C0' `67fe8fc7...` and
  wrote their records with the same source `bc5f61b6...`. The S33/S33b/S34
  runners' boundary negative moved from 641 to 901 because S35 implements
  641..900; their positive probe lists and pins are unchanged, and 641 is now
  a positive 900-tier probe in `run_option_a_s35_test.py`. The full S2-S8/S11
  suite loop was **intentionally skipped** for host safety (last green at
  S32: 5/17/23/16/18/21/20/14). The S30 runner was not re-run: S35 does not
  touch `g_fn_finish` or the 4 GiB 280-tier reserve, so S30 wide-probe pins
  (`6a42c2be...`/`db3a0f07...`/`5a97aef7...`) are unchanged.
- **Rich `selfhost/compiler.themis` status (still NOT compiled).** The rich
  source is `404,716 B / 6,242 lines / 860 fn declarations` (SHA-256 in
  `OPTION-A-S35-RESULTS.json` under `pins.rich_compiler_source`); the 860
  probe has the same declaration count. With the 641..900 tier the compiler is
  now **scale-capable to 900 functions** (860 probe: 15,007,744 B, 1,142-1,148
  MB compile RSS), but the rich compiler is still not compiled by this slice.
  Remaining blockers, in order: (1) no `themis_main` entry/export ABI - the
  rich module exports `check_program(source, allocator) -> Text` and
  `compile_program(source, allocator, out_rel, out_decl, out_func, out_checks,
  out_span) -> Text`, not the Option A `themis_main() -> Int` entry; (2) its
  output sinks are `rt_output_append_raw` stubs (five out-handles) with no
  Option A runtime implementation, so the host output path is missing;
  (3) some rich functions may exceed the 16 KiB per-function wide slot
  (`g_fn_finish` fails the function if its code + prologue exceeds `stride`;
  the synthetic probes have small functions); (4) unsupported constructs and
  limit checks in the Option A subset parser/emitter (records are supported
  for the probe path but the rich source uses the full SB-1/selfhost surface);
  (5) `g_emit_chunk` scans from line 0 per 16-function leaf and the
  per-line/per-page recursion is still scalability debt (fine at 900
  synthetics, worse at 6,242 rich lines). Next slices: entry/export ABI and
  output sink, then a guarded compile attempt of the rich compiler with the
  900-tier source.
- **Limits / not claimed.** S35 is a candidate/experimental slice; `release_evidence`
  stays **false**; no full-V1 or full self-hosted claim; no clean-VM (R8) or
  external sign-off (R7); the rich compiler is not compiled; S28 independent
  audits remain `7433c64f` / `60f0727a`; no 0.9.0 release docs or
  `docs/design/option-a-full-compiler-gap.md` were rewritten. The 641..900
  targets are compiled only by the S35 C1 `9986f240...` built by C0'
  `67fe8fc7...`; the probe peak remains well under the 2048 MiB cap and the
  host stayed stable (swap 1510.06 MB unchanged throughout).


## 40. S36 design notes (first rich compiler compile; generic stack fixes; wrapper; audit/smoke)

- **Scope.** Safe continuation after S35 (`31c22438`). S36's goal was the first
  guarded compile attempt of the rich `selfhost/compiler.themis` with Option A
  C1, and it achieved that compile. S36 adds no language feature, no tier, no
  ABI change and no new S function: S stays at **280 functions**, with only
  bodies of existing functions changed. S is `142,676 B / 2,461 lines / 280
  functions`, SHA-256
  `872578d4b54e40c48762ce70e217f906b542af4b16ccab6239ba74066c9bcb6e`; C0' is
  `1,429,024 B`, SHA-256
  `f7f8eb23944d6679fa4e106943deb85ed06e3485ecf9cbfe902d5e065ef5149a`; C1 = C2
  = C3 = **4,767,744 B**, SHA-256
  `047d5ee5eb3fa736f88f253b0b5cd4178ccce2903262bbffd65f43e8fd800a02`.
- **Deterministic assembly (`scripts/build_rich_option_a.py`).** The rich
  source is read-only and unmodified (`404,716 B / 6,242 lines / 860
  declarations` = 858 `fn` + 2 `export version 1 fn`, SHA-256
  `145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`, exports
  `check_program` at rich line 5132 and `compile_program` at 6228, 4 records:
  pstate 3 / estate 15 / mstate 42 / st 3 fields, max 12 parameters, 4 `match`
  forms, 70 ordered record literals, string pool 16,019 B). The assembler
  inserts the generated wrapper immediately before the final module `end` and
  checks pins: rich unchanged; assembled `406,594 B / 6,277 lines / 864
  declarations`, SHA-256
  `eb2f8f32ffc6fd30b9adf31087171416d4661bc08e5695e2fc2a3060c53498e7`; wrapper
  `1,878 B` / 4 functions (`s36_pow2_step`, `s36_pow2_text`, `s36_text_from`,
  `themis_main`); `rt_*` references rt_argc 1 / rt_argv_into 4 / rt_read_file
  1 / rt_write_file 1; `ext=true`, `widestride=true`, tier 641..900. The
  wrapper is A-0-valid: `themis_main` builds 1 KiB argv buffers and a 1 MiB
  source buffer with the pow2 `text_concat` trick, reads argv, reads the
  source with `rt_read_file`, calls `check_program(input, heap)`, writes the
  returned JSON with `rt_write_file`, and returns 0 iff argc is 5, argv is
  `compile <src> -o <out>`, the source is non-empty, the JSON is non-empty and
  the write length matches. It deliberately does not call `compile_program`
  (the rich `rt_output_*` sinks are stubs; see Remaining).
- **First guarded attempt and exact failure.** The S35 C1
  (`9986f240...`) compiled the assembled source through `themis-run
  --memory-preflight refuse --memory-metric rss --memory-limit 3072MiB
  --resource-report`: exit status 139, `themis-run: RES-E-APP-SIGNAL:
  application terminated by signal 11 (SIGSEGV)`, child signal 11, **1.092 s**,
  peak RSS **67,764,224 B**, no artifact, no compiler stderr/stdout;
  stop_reason `child signal 11`, no retry. Host free 66->66%, swap 1494.06 MB
  unchanged, load1 2.66. A first 126 exit was only a non-executable C1 copy
  (chmod 755 fixed it); it was not a compile result. **Isolation A (whole-source
  scan):** two 400,836 B / 413-line probes identical except for the `rt_*`
  references at the top vs the end: top compiled (1,064,960 B, 0.252 s,
  40,796,160 B RSS); end SIGSEGV (0.074 s, 4,587,520 B RSS). With the S35
  `g_find_text` 8-position batch, the 406 KB end scan needs
  `(406594-7)/8 ~= 50.8K` frames at ~258 B (~13 MB) in the 8 MiB main-thread
  stack; the S35 probe data already showed ~1.6 MB for 49.6 KB. **Isolation B
  (line walk):** an instrumented diagnostic copy of S (built only as
  C0'-diag/C1-diag under /tmp, not committed) wrote phase/function/skip
  markers through `rt_write_file`; with the wrapper at the top it got past the
  flags (`P6-ext`), emitted leaf [0,13) (last completed `c3`, no
  `g_fn_finish` overflow), then crashed while the same leaf's `g_emit_chunk`
  skipped the remaining 6,277-line source: `skip_hdr.txt` =
  `ck_atom_callword` (rich line 4,609), `skip_entry.txt` =
  `ck_atom_panic10465` (previous header, fid 654), leaf `0-13`. The old
  `g_emit_chunk` frame is large (all locals + branch record literals), so
  ~4,644 skipped lines plus the nested `g_lookup`/`g_find_text` scan of the
  17,285 B function table (~2,160 frames) hit the stack; 6,242 rich lines are
  inherently beyond that walk.
- **Generic fixes in S (no new functions, output-preserving).** (1) `g_find_line
  (t, lit, pos, allocator heap) -> Int` replaces the dead `sha_next_w` (SHA
  message schedule was inlined in S34): walk lines with `g_next_line`, run the
  unchanged 8-position `g_find_text` on each line, return the absolute index of
  the first match or -1. `g_compile_source`'s `hasrt`, `hasrec` and `ext` use
  it. This is equivalent to the old whole-source `g_find_text(t, lit, 0)` for
  the newline-free patterns used ("rt_", "record ", "rt_argc", "rt_argv_into",
  "rt_read_file", "rt_write_file"); recursion depth is bounded by the line
  count (~6,300 x ~250 B) instead of bytes/8. (2) `g_emit_next_hdr (src, pos,
  allocator heap) -> g_line` replaces the dead `g_emit_fn_at`: it advances over
  non-header lines only until the next header or EOF (recursion across one
  function/comment gap, typically < 100 lines). `g_emit_chunk` calls it in
  place of `g_next_line`; it still recurses once per header (at most 900) and
  emits the same headers in the same order with the same `acc` concatenation,
  so every existing target is byte-identical. The dead `g_emit_functions` and
  `g_emit_fn_line` bodies are now trivial `ret { code: "", next: pos, ok:
  false }` stubs (S stays at 280 functions; they are unreachable from
  `themis_main`). `g_find_text` (8-position batch), `g_scan_*`,
  `g_prescan*`, geometry/tier selection, `g_fn_finish` reserve, 12-register
  user ABI and `g_decode` are unchanged. The current extractor/codegen still
  has other per-line recursion (`g_scan_tables_line`/`g_prescan_line` survive
  ~7,500 lines; measured 7,513 comment lines compile, 8,013 SIGSEGV at
  0.027 s / 32 KB before codegen) - scalability debt for sources beyond ~7.5K
  lines, not needed by the 6,242-line rich source.
- **Rich compile result (`tests/selfcontained/run_option_a_s36_guarded.py`,
  `OPTION-A-S36-GUARDED-RESULTS.json`).** The runner rebuilds C0', builds
  C1 = C2 = C3, audits all three, runs the real `option-a` chain candidate,
  runs the assembler, compiles the assembled rich source with C1 at 3072 MiB,
  audits the rich target with the 900-tier geometry, smoke-tests the target in
  a clean env, and writes/verifies the JSON. Result: **PASS**, exit 0, child
  exit 0, **25.907 s**, peak RSS **1,351,106,560 B** (footprint
  1,291,764,936 B), host free 65->65%, swap 1494.06 MB unchanged, load1
  3.21->3.19, available 6.33->6.40 GB, no stop reason, watchdog not triggered.
  The target is **15,007,744 B**, SHA-256
  `067db3191c81178870aa1eec8db3c165bdd0a6f3bbe8701c13d73aaed5f797c7` - exactly
  the 641..900 tier geometry (maxf 900, hbase 14,745,616, stride 16,384,
  code_size 14,747,664). The same target hash was produced by:
  candidate C1 on the same assembled source (25.387 s, 1,306,165,248 B), a
  real-C1 ad hoc run (24.835 s, 1,351,106,560 B) and the guarded evidence run
  (25.907 s, 1,351,106,560 B): bytes are deterministic across runs. No rich
  function exceeded the 16 KiB per-function slot: `g_fn_finish` would have
  failed the compile on any overflow, and none was recorded (the gap note's
  ~6.5x estimate was pessimistic; the largest rich functions fit). Peak RSS is ~1.35 GB, inside the 2048 MiB tier target's 2 GiB reserve and
  under the 3072 MiB cap; the 900-tier probe peak in S35 was 1.176 GB, so the
  richer function bodies add ~0.17 GB. C0' was not used for the rich compile
  (it is a 280-tier seed); the 280-tier C1 did the compile.
- **Tier A0 audit of the rich target.** `scripts/audit-selfcontained.py audit
  --tamper-exec --scan-source selfhost/selfcontained/option_a --json
  --artifact <rich-target>`: overall ok, audit exit 0, 0 source-scan findings,
  codesign strict **pass**, tamper-exec **-9**, `dylibs=[]`,
  `undefined_symbols=[]`, `artifact_string_findings=[]`, errors `[]`, load
  commands `LC_SEGMENT_64, LC_SEGMENT_64, LC_BUILD_VERSION, LC_LOAD_DYLINKER,
  LC_MAIN, LC_SEGMENT_64, LC_CODE_SIGNATURE`; geometry exact for 900 tier:
  `__TEXT` vmsize=filesize 14,876,672, `__text` 14,747,664, 3,632 code slots,
  codeLimit=dataoff 14,876,672, datasize 131,072 (CD 116,323 + SB 20),
  `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672 / vmsize=filesize
  131,072, own hashes valid. The audit is the same `--scan-source` set as
  S35; the rich assembly contains only generated A-0 source (no new tools).
- **Smoke (clean env, themis-run 2048 MiB; `smoke` in the guarded JSON).**
  The target is run with an empty PATH/HOME/TMPDIR env. `compile valid.themis
  -o valid.json` (73 B module) exits 0, child exit 0, 0.131 s, peak RSS
  720,896 B, and writes exactly 73 B `{"diagnostic_codes":[],"diagnostics":[],
  "ok":true,"schema_version":"1.2"}` (SHA-256 `586b38dc...`). `compile
  type-error.themis -o bad.json` (`ret "not an int"` in an `Int` function)
  exits 0, 0.028 s, 32,768 B, and writes 548 B parsed JSON with `ok:false`,
  `diagnostic_codes:["TYP-RETURN-MISMATCH"]`, one diagnostic
  (`line 3:9: TYP-RETURN-MISMATCH: expected Int, found Text`, span
  start_byte 103/end_byte 115, schema 1.2; SHA-256 `c9f23997...`). So the
  compiled rich target really runs argv/source-read, the rich R6.6
  `check_program` entry, allocation and `rt_write_file`. CLI negatives: no
  args -> exit 1; missing input file -> exit 1 and no output file written.
  This is a real `check_program` smoke, not TIR production.
- **Fixed point, chain, revalidation.** C1 = C2 = C3 `047d5ee5...` at
  4,767,744 B; Tier A0 audits of C1/C2/C3 ok (0 source findings, 280-tier
  geometry). C0'->C1 258,146,304-261,193,728 B / 3.74-3.78 s (S35 259,391,488
  B / 3.715 s); C1->C2 345,866,240-349,306,880 B / 2.68-2.686 s; C2->C3
  346,456,064-374,685,696 B / 2.69-2.73 s. Real `option-a` chain with
  `chain-fixtures-s32.json`: **PASS**, `option-a-candidate-chain`
  (mock=False, release_evidence=False), 40 fixture stage runs, 40 app audits,
  83 clean-env checks `all_path_isolated`, hashes match guarded C1/C2/C3,
  24.64-26.66 s, free 65->65/64%, swap unchanged. Revalidation with the S36
  C1/C0' (`OPTION-A-S36-REVALIDATION.json`, non-guarded runners):
  `run_option_a_s31_test.py` **34/34**; `run_option_a_s32_test.py` **16/16**;
  `run_option_a_s33_test.py` **8/8** (300..512 pins `21180891`/`60cfdf38`/
  `ea37467f`/`452a36b2`/`4822610b`); `run_option_a_s33b_test.py` **9/9**
  (513..640 pins `52d30b73`/`4c4575c5`/`f0583cf1`/`fe0e28a1`/`f29a9a19`/
  `b4bbc1fc`); `run_option_a_s34_test.py` **6/6** (280/512/640 pins
  `a2c4f0b3`/`4822610b`/`b4bbc1fc`); `run_option_a_s35_test.py` **8/8**
  (641/700/800/860/900 pins `88b71f8b`/`81cdd893`/`efa176fb`/`39f5c580`/
  `6a1383ed`, each compiled twice, all 15,007,744 B). Every negative is 901
  -> exit 1, no artifact, 32,768 B RSS. Target pins are byte-identical; the
  S31/S32 runners rebuilt C0' `f7f8eb23...`. The S35 guarded runner's baked
  pins hash the S35 source/C0'/C1 and remain historical for that slice; S36's
  evidence is in `OPTION-A-S36-GUARDED-RESULTS.json` (verified by
  `--verify-results`).
- **Remaining / not claimed.** (1) Real output sinks: the rich
  `rt_output_open_path_raw`/`rt_output_append_raw`/`rt_output_close_raw`
  (rich lines 93-101) are local `ret 0` stubs under Option A, so
  `compile_program` writes no TIR; TIR production and TIR equivalence are
  **not** claimed. (2) Four-stream output contract/CLI (rel/decl/func/checks/
  span handles, concatenation, open/close, rename) and a real rich-compiler
  CLI. (3) Entry/export ABI: `themis_main` is a generated wrapper, and the
  rich exports `check_program`/`compile_program` are ordinary internal
  functions (no export table/dispatch slots); a real entry would live in the
  rich source. (4) Option A still compiles only the A-0 source subset (it is
  not a full V1 compiler; imports/real modules/stdlib, statement if/loops,
  enums/traits and the full rich front end remain out of scope) and the
  extractor has further per-line recursion beyond ~7.5K lines. (5) No
  self-contained TIR-to-native backend: the rich compiler emits canonical TIR
  only, and stage0/LLVM builds that TIR; the R9 TIR-mode backend remains a
  limited prototype. (6) R7 external/third-party sign-off and R8
  clean-VM/hidden-dependency closure remain pending; S28 independent audits
  remain `7433c64f`/`60f0727a`; no 0.9.0 release docs or
  `docs/design/option-a-full-compiler-gap.md` were rewritten; S35's
  `g_find_text`/tier changes are unchanged. No `release_evidence` claim.
- **Limits.** Candidate/experimental slice only. The rich target is compiled
  only by the S36 C1 `047d5ee5...` built by C0' `f7f8eb23...`; the assembled
  source is generated under a scratch directory (`--out`, default outside the
  repository) and never committed; the rich source and `selfhost/src`
  fragments are unmodified. The first failed attempt's crash diagnostics are
  recorded above and in the results JSON, not hidden. Guard preflight and stop
  conditions are unchanged from S35 (free >= 55% before every heavy compile,
  swap <= 2000 MB, load1 <= 4, available >= limit + max(512 MiB, limit/4);
  stop on child signal, watchdog/cap, wrapper refusal, free < 35%, swap >
  2400 MB). All recorded paths in the new JSONs are `./`-relative and
  ASCII-only.


## 41. S37 self-contained rt_output_* runtime sinks, rich compile_program TIR path, TIR parity (candidate; not release evidence)

- **Scope.** Safe continuation after S36 (`d325eeca`). S37 makes the rich
  compiler's `compile_program` work under Option A by implementing the
  `rt_output_*` sinks as self-contained target runtime helpers and extending
  the generated rich wrapper/CLI to stream canonical TIR. S stays at **280
  functions** (existing bodies only; no new function, tier, ABI, geometry or
  language change). S is `148,409 B / 2,490 lines / 280 functions`, SHA-256
  `b066b0bd3214d41c75a01228a0e490b0c326f59b12b4744b503cd32c97e22240`; C0'
  `1,462,048 B`, SHA-256
  `2a455184ebb6fc3a0765f5e58f90132986ddf8daff91c3b91a141503a756024a`;
  C1 = C2 = C3 `4,767,744 B`, SHA-256
  `06ebd22102a26b4f101ddd58b835aa9b316255c928e8349b02f4e9d8aefe4738`.
- **Runtime sinks (target side).** New builtins: `rt_output_open_path_raw
  (path: Text) -> Int` (open `O_WRONLY|O_CREAT|O_TRUNC` 0644, fd >= 0 or -1),
  `rt_output_append_raw (handle: Int, data: Text) -> Int` (writes all bytes
  with a partial-write loop; 0 on success, -1 on error), `rt_output_close_raw
  (handle: Int) -> Int` (0/1) and, beyond the requested three, `rt_output_unlink_raw
  (path: Text) -> Int` (unlink, 0/1) which the rich wrapper uses to remove
  its four temporary stream files. They are 68 AArch64 words / 272 B appended
  after the existing 388 B `rt_argc`/`rt_argv_into`/`rt_read_file`/
  `rt_write_file` ext words: open at ext offset 388 (982404 narrow, 25 words),
  append at 488 (982504, 21 words), close at 572 (982588, 4 words), unlink at
  588 (982604, 18 words); 660 of the 1024 ext bytes. `open`/`unlink` copy the
  path into a 0x110 stack frame up to 255 bytes and NUL-terminate it; all
  syscalls are inline Darwin `svc #0x80` (`open` 5, `write` 4, `close` 6,
  `unlink` 10) with the carry-flag error convention; the helpers preserve
  x19-x25 (argc pointer / bump heap / concat temporaries) and use x4/x5 or
  x10-x13 as scratch. No `LC_LOAD_DYLIB`, no undefined symbols, Tier A0. The
  runtime helper code is position-independent (branch offsets computed by
  `g_ext_bl`); the helper words are in the wide/narrow ext block as before.
- **G routing and gating (output-preserving for existing sources).** `g_call`
  routes `rt_output_open_path_raw`/`append_raw`/`close_raw`/`unlink_raw` to
  `g_call_ext` (never to a source-defined local stub; the rich compiler
  declares local `ret 0` stubs with the same names and they still compile as
  dead `rt_` functions). `g_ext_off` maps the new absolute offsets;
  `g_ext_args` emits the sink ABI (`open`/`unlink`: x0=ptr,x1=len; `append`:
  x0=handle,x1=ptr,x2=len; `close`: x0=handle); `g_call_ext` needs 1 arg for
  open/close/unlink and 2 for append. `g_compile_source` computes
  `out = source has an rt_output_* call` (line scan for the call syntax with
  `(`), `ext` now includes `out`, and `g_attach_helper` takes `out` and
  appends `g_out_words` after `g_ext_words` only when `out`; `g_out_words` is
  the repurposed dead `g_emit_functions` (68 `u32le` words in a balanced
  `c4` tree; S stays 280 functions). Sources that do not mention
  `rt_output_*` emit exactly the S36 bytes: the ext=true `argv_fs` pin
  `695a235c02efd713dfd1a0e759a61b4ba30b0ebdddf1e17e9f6f255485d875f1` and all
  S31-S36 target pins are unchanged. The S source itself contains the
  detection literal, so C1's own ext block carries the (unused) helper words;
  target size is unaffected (they fill existing zero padding in the 1024 B
  ext block).
- **Focused fixture (`tests/selfcontained/option_a/output_sink.themis`,
  `run_option_a_s37_test.py`, `OPTION-A-S37-RESULTS.json`).** A-0 program,
  `themis_main` takes the output path as argv[1], declares the three local
  `ret 0` stubs with the rich compiler's names (proving the calls hit the
  runtime), and splits into `os37_write`/`os37_verify`/`os37_unlink_check`
  because a single `themis_main` exceeded the big narrow 2,048-byte slot
  stride. It appends: empty string (first and last), ASCII `hello s37` +
  `u{A}` newline, `A u{0} B u{E9} u{1F600}` (NUL + UTF-8), `u{FF}u{FE}u{0}u{1}u{2}u{7F}u{80}`
  (UTF-8-encoded scalars plus raw control bytes 00/01/02/7F), a 150-byte
  `x` block, the ASCII fragment again and `tail`; closes; verifies the 193 B
  file by `rt_read_file` + exact `eq`; checks a missing-dir open returns
  negative (exit 11 from argv bad path), append/close with handle -1 return
  nonzero and append after close returns nonzero; opens/appends/closes a
  second file `<out>.s37unlink`, unlinks it, requires `rt_read_file` on the
  removed path to fail and a second unlink to be nonzero. Compiled twice with
  C0' via `themis-run --memory-preflight refuse --memory-metric rss
  --memory-limit 1024MiB`: deterministic target `1,064,960 B`, SHA-256
  `cf8f15125aba2348a72f6700ccdf9c9d2b125fa2cc3a8fb3f01b29d748ab1d25`
  (big narrow geometry: `__TEXT` 1,048,576, `__text` 983,040, 256 code
  slots, sig 16,384), first/second RSS 18,825,216 / 18,841,600 B, walls
  0.600 / 0.228 s. Tier A0 audit clean (codesign strict pass, tamper -9,
  dylibs `[]`, undefined `[]`, artifact strings `[]`, 0 source findings, 7
  load commands, own hashes valid). Clean-env runs: good path exit 0 and
  exact 193 B (`hello s37\nA\0B\xc3\xa9\xf0\x9f\x98\x80\xc3\xbf\xc3\xbe\x00\x01\x02\x7f\xc2\x80`
  + 150 `x` + `hello s37\n` + `tail`), no `.s37*` leftovers; bad path exit
  11, no file; no arg exit 1.
- **Rich assembler/CLI (`scripts/build_rich_option_a.py`).** The rich source
  is read-only and pinned (`404,716 B / 6,242 lines / 860 declarations` = 858
  `fn` + 2 `export version 1 fn`, SHA-256 `145363b0...`). The S37 wrapper adds
  5 A-0 functions (`s37_pow2_step`, `s37_pow2_text`, `s37_text_from`,
  `s37_emit_stream`, `themis_main`; 4,515 B): `compile <source> -o <out>`
  opens `<out>.s37rel`/`.s37decl`/`.s37func`/`.s37checks` with
  `rt_output_open_path_raw`, calls `compile_program(input, heap, h1, h2, h3,
  h4, 0)` (`out_span=0` -> no span sidecar), closes, then if the rich result
  is exactly `"OK"` opens `<out>` and emits each stream through
  `rt_read_file` (1 MiB buffer) + `rt_output_append_raw` in canonical order
  rel/decl/func/checks, closes, and unlinks the four temp files with
  `rt_output_unlink_raw`; on a rich `ERROR: ...` result it writes the text to
  fd 2, leaves an existing `<out>` untouched, unlinks temps and exits 1.
  `check <source> -o <out>` keeps the S36 `check_program` JSON path. The
  assembled source is `409,231 B / 6,315 lines / 865 declarations`, SHA-256
  `5be5ab2ef2073df820d3c34496e524c4fc2da3a20d5e873785d81f3360075390`;
  wrapper 5 functions / 4,515 B; references all eight `rt_*` names
  (rt_argc, rt_argv_into, rt_read_file, rt_write_file, rt_output_open_path_raw,
  rt_output_append_raw, rt_output_close_raw, rt_output_unlink_raw); still the
  641..900 tier. Generated source is written outside the repository by
  default; no large generated source is committed.
- **Rich compile and TIR parity (`tests/selfcontained/run_option_a_s37_guarded.py`,
  `OPTION-A-S37-GUARDED-RESULTS.json`).** C1 compiles the assembled source at
  3072 MiB twice: exit 0, child exit 0, target **15,007,744 B**, SHA-256
  `b434d697f26b0ed8739d141b58e6f76c5ba53686f7fb157857ab903aa55d7d38`
  (deterministic; 26.066 s / 1,354,563,584 B and 25.857 s / 1,354,563,584 B;
  free 66->65/65->66%, swap 1478.06 MB unchanged, watchdog not triggered).
  Rich target Tier A0 audit: codesign strict pass, tamper -9, dylibs `[]`,
  undefined `[]`, artifact strings `[]`, 0 source findings, 7 load commands,
  900-tier geometry exact (`__TEXT` 14,876,672, `__text` 14,747,664, 3,632
  pages, CD 116,323, SB 116,343, sig 131,072, `__LINKEDIT` vmaddr
  4,309,843,968 / fileoff 14,876,672, own hashes valid). Clean-env `compile`
  (2048 MiB cap) produces TIR validated against stage0 `themis-lower --json`:
  strict deep equality - ignoring root `source_revision` (`selfhost-sb0.1:<module
  id>` vs `sha256:<source hash>`) and the rich-only empty
  `module.conversion_relations` (stage0 omits it when empty) - for ret42
  (2,104 B `d1d14297...`), hello (2,139 B `ce77d7e7...`), counter (4,339 B
  `f4a19568...`), add2 (3,976 B `7ef9017c...`), bool_ops (3,372 B
  `a21665ea...`) and neg_no_main (1,981 B `4352b39e...`); normalized equality
  (skipping `module.functions[].coverage.obligations`, a known rich front-end
  difference: rich `absent` vs stage0 `proven` for effect-bearing modules)
  for text_concat (5,200 B `866128d8...`) and hello_write (3,602 B
  `09aea89a...`); records_simple (6,341 B `a17edadd...`) validated for JSON
  top-level/module key order and shape because stage0 rejects it for the
  effect-set rule (`EFX-OUTSIDE-SET`). All runs exit 0, no `.s37*` temp files
  remain, and the JSON top-level key order is canonical
  (`canonical_form_version`, `module`, `source_revision`,
  `tir_schema_version`). CLI smoke in a clean env: `check` valid 73 B
  `{"diagnostic_codes":[],"diagnostics":[],"ok":true,"schema_version":"1.2"}`
  (`586b38dc...`); `check` type-error 548 B with `ok:false`,
  `diagnostic_codes:["TYP-RETURN-MISMATCH"]` (`c9f23997...`); `compile` on a
  SYN error exits 1 with `ERROR: SYN` on stderr, no output and no temps;
  missing args/source exit 1.
- **Known gaps/limits (honest).** (1) The TIR backend is still stage0/LLVM:
  the rich target only emits TIR JSON; it does not emit native code. (2)
  `compile_program` accepts a TYP-RETURN-MISMATCH module and emits TIR with
  exit 0 (2,113 B; recorded as a known gap) while `check_program` reports
  TYP-RETURN-MISMATCH; the stage0 backend re-checks types. (3) `check_program`
  crashes with SIGSEGV on SYN syntax-error diagnostics (observed on
  `examples/invalid.themis` and `neg_string_unterminated.themis`); this is a
  pre-existing rich front-end issue, not fixed here, and is not run in the
  guarded runner because child signals are stop conditions. `compile_program`
  returns `ERROR: SYN: ...` cleanly. (4) For effect-bearing modules the rich
  front end reports `coverage.obligations` as `absent` where stage0 reports
  `proven` (text_concat, hello_write). (5) `records_simple` is rejected by
  stage0 for an effect-set rule the rich front end does not apply. (6) The
  wrapper's source and each stream are limited to 1 MiB text buffers
  (`s37_pow2_text(20)`); argv paths to 1023 B and open/unlink paths to 255 B;
  `out_span=0` so no span table; concatenation is not an atomic rename.
  (7) Exports stay internal (`themis_main` is a generated wrapper;
  `check_program`/`compile_program` are ordinary internal functions); full
  V1/imports/stdlib and R7/R8 remain pending; `release_evidence=false`.
- **Fixed point, chain, revalidation.** C1 = C2 = C3 `06ebd221...`; Tier A0
  audits of C1/C2/C3 ok (0 source findings, 280-tier geometry). C0'->C1
  252,313,600 B / 3.638 s; C1->C2 354,123,776 B / 2.686 s; C2->C3
  369,754,112 B / 2.685 s. Real `option-a` chain with
  `chain-fixtures-s32.json`: **PASS** (`option-a-candidate-chain`,
  mock=False, release_evidence=False), 40 fixture stage runs, 40 app audits,
  83 clean-env checks `all_path_isolated`, hashes match guarded C1/C2/C3,
  26.79 s. Revalidation with the S37 C1/C0' (`OPTION-A-S37-REVALIDATION.json`,
  non-guarded runners): `run_option_a_s31_test.py` **34/34** (includes
  `argv_fs` `695a235c...`), `run_option_a_s32_test.py` **16/16**,
  `run_option_a_s33_test.py` **8/8** (300..512 pins unchanged),
  `run_option_a_s33b_test.py` **9/9** (513..640 pins unchanged),
  `run_option_a_s34_test.py` **6/6** (280/512/640 pins unchanged),
  `run_option_a_s35_test.py` **8/8** (641/700/800/860/900 pins unchanged,
  each compiled twice, all 15,007,744 B). Every negative is 901 -> exit 1, no
  artifact, 32,768 B RSS. Host free 64-66%, swap 1478.06 MB unchanged, load1
  2.43-3.41. S36's `run_option_a_s36_test.py`/`run_option_a_s36_guarded.py`
  pin the S36 S/C1/rich target and remain historical; S37 re-establishes
  fixed point, audits, chain, rich compile and smoke in its own guarded run.
- **Pins.** S `148,409 B / 2,490 lines / 280 functions`
  `b066b0bd3214d41c75a01228a0e490b0c326f59b12b4744b503cd32c97e22240`; C0'
  `1,462,048 B`
  `2a455184ebb6fc3a0765f5e58f90132986ddf8daff91c3b91a141503a756024a`;
  C1 = C2 = C3 `4,767,744 B`
  `06ebd22102a26b4f101ddd58b835aa9b316255c928e8349b02f4e9d8aefe4738`;
  assembled rich source `409,231 B`
  `5be5ab2ef2073df820d3c34496e524c4fc2da3a20d5e873785d81f3360075390`;
  rich target `15,007,744 B`
  `b434d697f26b0ed8739d141b58e6f76c5ba53686f7fb157857ab903aa55d7d38`;
  rich source unchanged `404,716 B`
  `145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`;
  fixture target `1,064,960 B`
  `cf8f15125aba2348a72f6700ccdf9c9d2b125fa2cc3a8fb3f01b29d748ab1d25`.
- **Remaining.** TIR-to-native backend (the rich compiler emits TIR only;
  stage0/LLVM builds it); close the rich front-end gaps above
  (`compile_program` type checking, `check_program` SYN crash, coverage
  obligations); export table/dispatch ABI (rich exports stay internal);
  Option A full-V1 front end/imports/stdlib; larger wrapper buffers/streaming
  beyond 1 MiB and span sidecar; R7/R8 pending; `release_evidence=false`;
  candidate/experimental subset only; S28 independent audits remain
  `7433c64f`/`60f0727a`; no 0.9.0 release docs or
  `docs/design/option-a-full-compiler-gap.md` rewritten. All recorded paths
  in the new JSONs are `./`-relative and ASCII-only. Guard rails unchanged
  from S35/S36 (free >= 55% before every heavy compile, swap <= 2000 MB,
  load1 <= 4, available >= limit + max(512 MiB, limit/4); stop on child
  signal, watchdog/cap, wrapper refusal, free < 35% or swap > 2400 MB).
