# Option A probes and C1 subset compiler slices (S1-S38)

See [`../OPTION-A.md`](../OPTION-A.md) for the plan and current status.

**Current status (S38 candidate/experimental):** the Option A C1 **subset**
compiler is a candidate/experimental artifact; `release_evidence` is **false**.
S38 lands the approved rich-source checker-safety **Patch A**
(`selfhost/src/50_checker.themis`: `ck_stmts` progress guard, `ck_string`
unterminated-string diagnostic + advance past line, `ck_atom` unknown-token
diagnostic + advance 1, `ck_let` missing-`=` diagnostic; aggregate `406,185 B
/ 6,257 lines / 860 declarations`, sha `c2f1f595...`). `check_program` is now
clean on malformed input: `examples/invalid.themis` -> 469 B JSON
`SYN-EXPECTED-TOKEN`, `neg_string_unterminated.themis` -> 518 B
`SYN-UNTERMINATED-STRING`, `ret @` -> 513 B `SYN-DISALLOWED-TOKEN` (exit 0,
no SIGSEGV, no temps); `compile` still exits 1 with `ERROR: SYN`, no output.
Valid-module TIR is byte-identical to S37 for all nine TIR cases. Option A S
adds `LC_MAIN.stacksize = 128 MiB` for **out+wide** targets (`g_out.stack`;
`emit_image_wide` 4th word; C1/C2/C3 and the rich target; non-out+wide targets
byte-identical, including the S37 `output_sink` target `cf8f1512...` with
stacksize 0), and the wrapper copies each TIR stream through a 32 MiB buffer
(`s37_pow2_text(25)`; source input still 1 MiB). **Key result:** the new rich
target (`15,007,744 B`, sha `33084585...`, LC_MAIN stacksize 128 MiB) compiles
the recorded R6.7 rich source (`404,716 B`, sha `145363b0...`, from `48176bf9`)
to **26,397,790 B** TIR sha
`aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2` = the
recorded stage1==stage2 fixed-point TIR digest (22.567 s / 2,198,732,800 B;
`tir-check` digest `df354ce4...`); the patched S38 source compiles to
26,433,726 B sha `52484409...` (22.535 s / 2,203,107,328 B; digest
`227ced8d...`). **Pins:** S `149,358 B / 2,502 lines / 280 functions`
`ff7b8701...`; C0' `1,478,560 B` `fd56ac70...`; C1 = C2 = C3 `4,767,744 B`
`be2d7e7a...`; rich source `406,185 B` `c2f1f595...`; assembled rich source
`410,700 B` `af444311...`; rich target `15,007,744 B` `33084585...`; fixture
target `1,064,960 B` `cf8f1512...` (unchanged). **Contract:** compile mirrors
rich `compile_program` (syntax -> TIR, no typecheck): `TYP-RETURN-MISMATCH` is
accepted by compile and reported by check, while stage0
`themis-lower`/`themis-build` run the V1 typechecker and reject it; compile is
deliberately not gated on check because R6 has false positives on
stage0-accepted modules (text_concat). Rich `coverage.obligations` semantics
are unchanged (text_concat/hello_write normalized; Patch B not landed);
records_simple is stage0-rejected (shape/order only). **Stale selfhost
records:** records keyed to the pre-Patch-A aggregate `145363b0...` (README /
RESULTS fixed-point TIR/object/span digests, 447/447 canonical, 340/340 corpus)
are stale pending re-record; the new self-compile TIR digest is 26,433,726 B
sha `52484409...`. **Not claimed / remaining:** TIR backend still stage0/LLVM;
compile/check pipeline parity; coverage.obligations conformance; exports stay
internal; full V1/imports/stdlib; wrapper source <= 1 MiB / streams <= 32 MiB;
`out_span=0`, no atomic rename; R7/R8 pending; no 0.9.0 release docs or gap
doc rewritten. Details: `../OPTION-A.md` section 42,
`OPTION-A-S38-RESULTS.json`, `OPTION-A-S38-GUARDED-RESULTS.json`,
`OPTION-A-S38-REVALIDATION.json`.

**Previous status (S37 candidate/experimental - history; pins hash the old S):** the Option A C1 **subset**
compiler is a candidate/experimental artifact; `release_evidence` is **false**.
S37 implements real self-contained output sinks in the Option A target runtime
and the rich `compile_program` TIR path. New target runtime builtins
`rt_output_open_path_raw`/`rt_output_append_raw`/`rt_output_close_raw` (plus
`rt_output_unlink_raw` used by the CLI wrapper to remove temp streams) are 68
AArch64 words / 272 B appended after the existing 388 B ext helper words when
the whole source has an `rt_output_*` call (`open` 982404, `append` 982504,
`close` 982588, `unlink` 982604 narrow layout; 660 of the 1024 ext bytes); G's
`g_call` routes the names to the runtime instead of any local `ret 0` stub,
and the dead `g_emit_functions` is repurposed as `g_out_words` so S stays at
280 functions. Sources without `rt_output_*` calls keep their S36 bytes
(`argv_fs` `695a235c...` and every S31-S36 target pin byte-identical). The
rich `selfhost/compiler.themis` is unmodified (`404,716 B / 6,242 lines / 860
declarations`, sha `145363b0...`); the S37 assembler
(`scripts/build_rich_option_a.py`) wrapper has 5 functions / 4,515 B
(`s37_pow2_step`, `s37_pow2_text`, `s37_text_from`, `s37_emit_stream`,
`themis_main`) giving `409,231 B / 6,315 lines / 865 declarations`, sha
`5be5ab2e...`, still the 641..900 tier. `compile <source> -o <out>` opens four
temp streams, calls `compile_program(source, heap, h_rel, h_decl, h_func,
h_checks, 0)`, closes, concatenates rel/decl/func/checks in canonical order
into `<out>`, removes the temp files and exits 1 with `ERROR: ...` on stderr
(leaving `<out>` untouched) on a rich error; `check <source> -o <out>` keeps
the S36 `check_program` JSON path. **Focused fixture:** `output_sink.themis`
compiles twice to a deterministic 1,064,960 B target `cf8f1512...` (Tier A0
audit clean) and in a clean env writes the exact 193 B (empty/ASCII/NUL/UTF-8/
u{HEX}/150-byte/repeated fragments; bad path exit 11, no arg exit 1; bad
handles/append-after-close nonzero; unlink checked via re-read). **Rich
compile:** C1 at 3072 MiB twice -> 15,007,744 B `b434d697...` (26.066 s /
1,354,563,584 B; 25.857 s / 1,354,563,584 B; host free 64-65%, swap 1478.06
MB unchanged); Tier A0 audit clean (900-tier geometry, tamper -9). **TIR
parity:** `compile` output is strictly deep-equal to stage0 `themis-lower
--json` (ignoring root `source_revision` and rich-only empty
`module.conversion_relations`) for ret42, hello, counter, add2, bool_ops and
neg_no_main; normalized for text_concat/hello_write (rich `coverage.
obligations` absent vs stage0 proven on effect-bearing modules); records_simple
validated for JSON shape/order (stage0 rejects its effect set). `check` smoke:
73 B ok JSON and 548 B TYP-RETURN-MISMATCH JSON; `compile` SYN error exits 1
with `ERROR: SYN`, no output, no temps. **Fixed point/chain:** C1 = C2 = C3
`06ebd221...`; Tier A0 audits of C1/C2/C3 ok; real `option-a` chain PASS
(`option-a-candidate-chain`, mock=False, release_evidence=False, 40 fixture
stage runs, 40 app audits, 83 clean-env checks, 26.79 s). **Revalidation:**
S31 34/34, S32 16/16, S33a 8/8, S33b 9/9, S34 6/6, S35 8/8 (all existing
target pins byte-identical; negative 901 still exit 1, no artifact).
**Pins:** S `148,409 B / 2,490 lines / 280 functions` `a5123bc2...`; C0'
`1,462,048 B` `441914a6...`; C1 = C2 = C3 `4,767,744 B` `06ebd221...`;
assembled rich source `409,231 B` `5be5ab2e...`; rich target `15,007,744 B`
`b434d697...`; rich source unchanged `404,716 B` `145363b0...`.
**Not claimed / remaining:** the TIR backend is still stage0/LLVM (the rich
target emits TIR only); `compile_program` emits TIR (exit 0) for a
TYP-RETURN-MISMATCH module although `check_program` reports it; `check_program`
SIGSEGVs on SYN syntax errors (pre-existing rich front-end issue, not run in
the guarded runner); exports stay internal (`themis_main` is a generated
wrapper); Option A full-V1 front end/imports/stdlib; wrapper source/stream
buffers limited to 1 MiB and paths to 1023/255 B; `out_span=0` (no span
sidecar); no atomic rename; R7/R8 pending; S28 audits remain `7433c64f`/
`60f0727a`; no 0.9.0 release docs or gap doc rewritten. Details:
`../OPTION-A.md` section 41, `OPTION-A-S37-RESULTS.json`,
`OPTION-A-S37-GUARDED-RESULTS.json`, `OPTION-A-S37-REVALIDATION.json`.

**S36 status (previous slice - history; pins hash the old S):** the Option A C1 **subset**
compiler is a candidate/experimental artifact; `release_evidence` is **false**.
S36 is the first slice that **compiles the rich `selfhost/compiler.themis`**
with Option A C1. The rich source is unmodified (`404,716 B / 6,242 lines / 860
declarations` = 858 `fn` + 2 `export version 1 fn`, SHA-256 `145363b0...`); a
deterministic assembler (`scripts/build_rich_option_a.py`) inserts a generated
`themis_main` wrapper before the final module `end` - 4 functions / 1,878 B
(`s36_pow2_step`, `s36_pow2_text`, `s36_text_from`, `themis_main`) - giving
`406,594 B / 6,277 lines / 864 declarations`, SHA-256 `eb2f8f32...`. The
wrapper reads argv and the source, calls the rich `check_program(source, heap)`
and writes its JSON result through `rt_write_file`; it references all four
`rt_*` names so `ext=true` and the 641..900 tier is selected. It does not call
`compile_program` because the rich `rt_output_*` sinks are still `ret 0` stubs.
**First guarded attempt** (S35 C1 `9986f240...`): exit 139 / child signal 11
(SIGSEGV), **1.092 s**, **67,764,224 B** RSS, no artifact, no compiler
diagnostic - isolated to (1) the whole-source `g_find_text` flag scan
(400,836 B top vs end probes: top compiled 0.252 s / 40,796,160 B, end
SIGSEGV 0.074 s / 4,587,520 B) and (2) `g_emit_chunk`'s per-line skip walk
over the 6,277-line source (instrumented diagnostic: leaf [0,13) crashed
after `done_fn c3` while skipping; last header marker `ck_atom_callword`, rich
line 4,609). **S36 generic fixes (S stays 280 functions, bodies only):**
whole-source `hasrt`/`hasrec`/`ext` use the line-based `g_find_line` (replaces
dead `sha_next_w`); `g_emit_chunk` uses the small-frame `g_emit_next_hdr`
(replaces dead `g_emit_fn_at`) and recurses per header instead of per skipped
line; dead `g_emit_functions`/`g_emit_fn_line` are stubs. `g_find_text`,
geometry tiers, `g_fn_finish` reserve, ABI and `g_decode` are untouched and
all existing target pins are byte-identical. **Pins:** S `142,676 B / 2,461
lines / 280 functions`, SHA-256 `872578d4...`; C0' `1,429,024 B` `f7f8eb23...`;
C1 = C2 = C3 **4,767,744 B** `047d5ee5...`. **Rich compile:** C1 on the
assembled source at 3072 MiB -> exit 0, **25.907 s**, peak RSS
**1,351,106,560 B**, target **15,007,744 B**, SHA-256 `067db319...`
(deterministic across three runs: 25.387/24.835/25.907 s, 1.306/1.351/1.351
GB; no function exceeded the 16 KiB stride). Host free 65->65%, swap 1494.06
MB unchanged, load1 3.21->3.19. **Tier A0 audit of the rich target:** codesign
strict pass, tamper -9, no dylibs / undefined symbols / artifact tool strings,
0 source findings, 900-tier geometry exact (`__TEXT` 14,876,672, `__text`
14,747,664, 3,632 pages, CD 116,323, SB 116,343, sig 131,072, `__LINKEDIT`
vmaddr 4,309,843,968 / fileoff 14,876,672). **Smoke** (clean env, themis-run
2048 MiB): valid tiny module -> exit 0, exact 73 B JSON
`{"diagnostic_codes":[],"diagnostics":[],"ok":true,"schema_version":"1.2"}`;
type-error module -> exit 0, 548 B JSON `ok:false` with
`TYP-RETURN-MISMATCH` (real rich `check_program` output); no args / missing
input -> exit 1, no output. **Fixed point/chain:** C1 = C2 = C3 `047d5ee5...`;
Tier A0 audits of C1/C2/C3 ok; real `option-a` chain PASS
(`option-a-candidate-chain`, mock=False, release_evidence=False, 40 fixture
stage runs, 40 app audits, 83 clean-env checks, 26.66 s / 24.64 s).
**Revalidation:** S31 34/34, S32 16/16, S33a 8/8, S33b 9/9, S34 6/6, S35 8/8
(all existing target pins byte-identical; negative 901 still exit 1, no
artifact). **Not claimed / remaining:** rich `rt_output_*` sinks are stubs so
`compile_program` TIR production is **not** claimed; four-stream output
contract/CLI; export table/dispatch ABI (`themis_main` is a generated wrapper);
Option A full-V1 front end/imports/stdlib; self-contained TIR-to-native
backend; R7/R8 pending; S28 audits remain `7433c64f`/`60f0727a`; no 0.9.0
release docs or gap doc rewritten. Details: `../OPTION-A.md` section 40,
`OPTION-A-S36-GUARDED-RESULTS.json`, `OPTION-A-S36-GENERIC-FIX-RESULTS.json`,
`OPTION-A-S36-REVALIDATION.json`.

**S35 status (previous slice - history; pins hash the old S):** the Option A C1 **subset**
compiler is a candidate/experimental artifact; `release_evidence` is **false**.
S35 is the continuation after S34: it implements the **641..900 function wide
tier** (for the rich `selfhost/compiler.themis` scale, 860 `fn` declarations)
and fixes a stack overflow in the pure-recursion `g_find_text` scan that the
larger record-less probes exposed. S stays at 280 functions:
`141,966 B / 2,448 lines / 280 functions`, SHA-256
`bc5f61b65d459b51e69ca7a3eafbaf8de5f2d9d5350a5912a42e213337a30a9b`; C0'
`1,429,024 B`, SHA-256
`67fe8fc75615732668515a2a1684076d7a713843243a1651dff29fd2a3a1c93f`; C1 = C2 =
C3 = **4,767,744 B**, SHA-256
`9986f240e47788b4c135dddadf693c27f0f130c0e1a9a25588dffd1b282c4a8f`.
`g_compile_source` adds `tier900 = widestride and ft.count > 640`: `maxf` 900,
`hbase` 16 + 900*16384 = 14,745,616, stride 16 KiB; >900 fails closed (exit 1,
no artifact; negative 901: 32,768 B RSS, 0.023-0.031 s). `emit_image_wide`
already derives the geometry: `code_size` 14,747,664 -> `__TEXT` 14,876,672 /
3,632 pages / CD 116,323 / SB 116,343 / sig 131,072 / `__LINKEDIT` vmaddr
4,309,843,968 / fileoff 14,876,672, target **15,007,744 B**. The
`g_fn_finish` reserve assignment is unchanged (4 GiB only for the 280-tier
C1/C2/C3; 512/640/900-tier targets keep 2 GiB), and all <=640 targets/pins
are byte-identical. **Stack fix:** the first S35 attempt (tier only; C1
`1814bfd8...`) compiled 641 at 15,007,744 B / pin `88b71f8b...` /
982,122,496 B / 8.997 s, then the 700 probe hit a **stack guard page**
(SIGSEGV, child signal 11, 21 ms, no artifact): `g_compile_source`'s `hasrec`
runs `g_find_text(src, "record ", 0)` over the whole source when no record
exists, and the one-position-per-call recursion needed ~34.6K frames (~7.7
MB) for 641's 34,562 B - just inside the 8 MiB stack - but ~37.7K frames
(~8.4 MB) for 700's 37,689 B. `g_find_text` now tests 8 positions per call
(same result, 8x shallower); the fixed C1 reproduces 641's `88b71f8b...` pin
byte-identically. **Probes:** 641/700/800/860/900 compiled twice by C1 under
2048 MiB, all deterministic **15,007,744 B**, pins `88b71f8b...` /
`81cdd893...` / `efa176fb...` / `39f5c580...` / `6a1383ed...`, Tier A0 audit
clean (900-tier geometry verified) and clean-env exit 42 / stdout `s33`;
first/second RSS and wall: 641 1,001,488,384 / 991,641,600 B, 7.278 / 7.400 s;
700 1,008,517,120 / 1,038,385,152 B, 8.588 / 8.834 s; 800 1,102,856,192 /
1,106,018,304 B, 10.895 / 10.753 s; 860 1,142,325,248 / 1,147,944,960 B,
12.023 / 12.184 s; 900 1,142,833,152 / 1,176,354,816 B, 13.119 / 13.002 s.
The probe peak 1,176,354,816 B is **53.22% of the 2048 MiB cap** (~0.85 GB
headroom) and inside the 2 GiB wide reserve; it matches S34's ~1.0-1.25 GB
estimate, so no cap/watchdog change and no `g_pages`/image-copy reduction was
needed. Host during probes: free 64-65%, swap 1510.06 MB unchanged, load1
2.4-3.6. **Guarded fixed point/chain:** C0'->C1 at 3072 MiB
**259,391,488 B / 3.715 s**; C1->C2 **358,531,072 B / 2.537 s**; C2->C3
**385,679,360 B / 2.612 s**; C1 = C2 = C3 `9986f240...`; Tier A0 audits of
C1/C2/C3 ok; real `option-a` chain with `chain-fixtures-s32.json`: **PASS**,
`option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture
stage runs, 40 app audits, 83 clean-env checks, hashes match, **25.84 s**,
free 65->65%, swap unchanged. **Revalidation:** S32 **16/16**, S31 **34/34**,
S33 **8/8** (300..512 pins unchanged), S33b **9/9** (513..640 pins unchanged),
S34 **6/6** (280/512/640 pins unchanged); every runner's fail-closed negative
is now 901 (exit 1, no artifact, 32 KB RSS). The full S2-S8/S11 loop was
skipped for host safety. Remaining: the rich `selfhost/compiler.themis` is
still **not** compiled - now scale-capable to 900 functions, but it has no
`themis_main` entry/export ABI (exports are `check_program`/`compile_program`),
its output sinks are `rt_output_append_raw` stubs, some rich functions may
exceed the 16 KiB per-function slot and unsupported constructs/limit checks
remain; next slices are entry/export ABI + output sink, then a compile
attempt. R7/R8 pending; S28 audits remain `7433c64f`/`60f0727a`; no 0.9.0
release docs rewritten. Details: `../OPTION-A.md` section 39,
`OPTION-A-S35-GUARDED-RESULTS.json`, `OPTION-A-S35-RESULTS.json`,
`OPTION-A-S35-PIN-DISCOVERY.json`, and `OPTION-A-S35-*-REVALIDATION.json`.

**S34 status (previous slice - history; pins hash the old S):** the Option A C1 **subset**
compiler is a candidate/experimental artifact; `release_evidence` is **false**.
S34 is a memory-only slice after S33b: it cuts the compiler's SHA-256
page-hashing record garbage **11.47x** (8 rounds per recursive call, direct
sliding-window message schedule, scalar working state, one `sha_ring` record
per 8 rounds: 811,200 -> 70,720 B per 4 KiB page) and replaces the stage0
C0' seed's one-`mmap`-per-allocation allocator with a lazily mapped 4 GiB
bump allocator, without changing SHA-256 outputs, target bytes, tier
selection or the 280-function source count. S stays at 280 functions:
`140,319 B / 2,436 lines / 280 functions`, SHA-256
`67584cda4b91ff8588b26306996a4eb684bbe7b9bb0e7429e0cf65324b5d6968`; C0'
`1,412,512 B`, SHA-256
`4db9c7eef748f2e1ea1e9428af23e7283c7da86a2bb6550ef956f1ff9f55cf62`; C1 = C2 =
C3 = **4,767,744 B**, SHA-256
`ed320c425e4b88449783354825742482f2db1b39d56186cff900c824da76e38e`.
Memory/time before (S33b) -> after (S34), wrapper child peak RSS:
C0'->C1 **2,620,833,792 B / 8.586 s -> 254,328,832 B / 4.010 s** (footprint
38.24 GB -> 0.253 GB; the old C0'->C1 peak was the seed allocator's
16 KiB-page-per-allocation overhead, not SHA garbage); C1->C2
**1,235,484,672 B / 3.341 s -> 359,038,976 B / 3.105 s**; C2->C3
**1,223,540,736 B / 3.403 s -> 359,186,432 B / 3.133 s**; probe 512
**2,142,437,376 B / 3.943 s -> 531,742,720 B / 3.479 s**; probe 640
**2,692,481,024 B / 9.229 s -> 761,004,032 B / 8.625 s**; new 280-tier probe
**303,448,064 B / 1.306 s**; real chain **42.49 s / 2,895,396,864 B outer max
RSS -> 34.04 s** (standalone 25.27 s / 385,794,048 B outer max RSS). C1 = C2
= C3 fixed point, Tier A0 audits of C1/C2/C3 ok, real `option-a` chain PASS
(40 fixture stage runs, 40 app audits, 83 clean-env checks, hashes match).
Probes 280/512/640 compiled twice by C1 under 3072 MiB are deterministic
**4,767,744 / 8,601,600 / 10,715,136 B** with pins `a2c4f0b3...` (new 280
probe), `4822610b...` (S33a 512 pin) and `b4bbc1fc...` (S33b 640 pin), audit
clean and run exit 42 / stdout `s33`; 641 negative exits 1 at 32 KB RSS. S32
runner **16/16**, S31 runner **34/34**, S33 runner revalidation **8/8**
(300..512 pins) and S33b runner revalidation **9/9** (513..640 pins) with the
new C0'/C1: all existing target pins byte-identical. Host during evidence
runs: free 60-62%, swap 1526.06 MB unchanged, load1 2.7-3.7. Details:
`../OPTION-A.md` section 38, `OPTION-A-S34-RESULTS.json`,
`OPTION-A-S34-GUARDED-RESULTS.json`, `OPTION-A-S34-S33-REVALIDATION.json`,
`OPTION-A-S34-S33B-REVALIDATION.json`. Remaining: 641-900 is not implemented
and not probed; after S34 the 900 tier is estimated at ~1.0-1.25 GB compile
RSS (SHA ~257 MB + hash concat ~211 MB + codegen ~0.6-0.7 GB), which fits
the 2 GiB bump reserve and a 2048 MiB cap, so no watchdog-ceiling change is
needed (concrete next steps in `../OPTION-A.md` section 38). The rich
`selfhost/compiler.themis` is still **not** compiled (858 `fn`s > 640; no
`themis_main`/export output path; slot limits/unsupported constructs); R7/R8
remain pending; the full S2-S8/S11 loop was skipped for host safety (last
green at S32: 5/17/23/16/18/21/20/14).

**S33b status (previous slice - history; pins hash the old S):** the Option A C1 **subset**
compiler is a candidate/experimental artifact; `release_evidence` is **false**.
S33b is the safe continuation after S33a and the S33 large-target memory
incident. It implements **only** the 513..640 function wide tier (maxf 640,
hbase 16 + 640*16384 = 10,485,776, stride 16 KiB; derived geometry gives
`__TEXT` 10,616,832 / 2,592 pages / CD 83,043 / SB 83,063 / sig 98,304 /
target **10,715,136 B**); <=512 tiers and the S33a 300..512 probe pins are
byte-identical, and >640 functions fail closed (exit 1, no artifact; checked
at 641 as a count-guard check, 32 KB RSS). No 641-900 tier is implemented and
no >640 target is compiled or run. Root cause of the reproducible 513 failure
with S33a's 2 GiB C1 reserve: the compiler's SHA-256 page hashing allocates
`sha_ring` (128 B) + `sha_state` (64 B) records per step and never frees them
(~0.81 MB per hashed page; 2,080 pages ~1.66 GB fits the 2 GiB bump, 2,592
pages ~2.07 GB does not), so 192-byte records fell back to page-granular mmap
after bump exhaustion and RSS blew up to 3,650,371,584 B (RES-E-MEMORY-QUOTA
at 4.05 s). S33b maps a 4 GiB wide bump reserve (`movz x1,#1,lsl#32`) for the
280-tier wide target (C1/C2/C3) and keeps 2 GiB for 512/640-tier targets, so
the <=512 pins stay identical. S stays at 280 functions: `135,762 B / 2,338
lines / 280 functions`, SHA-256
`fcc619676078cd70e641d4b720511f003c2c578ea6a43f9e49997b1cfcd28199`; C0'
`1,362,896 B`, SHA-256
`d496818be262b4fe05e821791052455d942243d15046eb903456925b132dd1d1`; C1 = C2 =
C3 = **4,767,744 B**, SHA-256
`f1260e4fb8e0abd030dfac6baaadc136b29dbb2542c40b35e6b7a8d128527538`.
Guarded runs (serial; host preflight free >= 55%, swap used <= 2000 MB, load1
<= 4.0, available >= limit + max(512 MiB, limit/4); `themis-run
--memory-preflight refuse --memory-metric rss`): C0'->C1 at 3072 MiB exit 0,
child peak **2,620,833,792 B / 8.586 s**, free 61->57%, swap 1534.06 MB
unchanged, watchdog not triggered (an earlier pre-fix C0'->C1 at the same cap
observed **3,465,592,832 B**, above the nominal cap, free 64->60%; the C0'
seed peak is variable and not guaranteed bounded by 3072 MiB); C1->C2
**1,235,484,672 B / 3.341 s**; C2->C3 **1,223,540,736 B / 3.403 s**; swap
1534.06 MB unchanged; C1 = C2 = C3 fixed point and Tier A0 audits ok. Real
`option-a` chain with `chain-fixtures-s32.json`: PASS, 40 fixture stage runs,
40 app audits, 83 clean-env checks, hashes match, 42.49 s, free 57->57%, swap
unchanged; outer max RSS 2,895,396,864 B. Probes 513/540/560/576/600/640
(compiled twice by C1 under 3072 MiB) are deterministic 10,715,136 B, audit
clean and run exit 42 / stdout `s33`; first-compile RSS 2.512-2.692 GB, wall
4.343-9.229 s; 641 negative exits 1 at 32 KB RSS. S32 runner **16/16** and S31
runner **34/34** with the new C0' (existing pins identical); S30 runner
(updated for the 4 GiB wide reserve) **13/13**; S33 runner revalidation
**8/8**; S33b runner **9/9**. Details: `../OPTION-A.md` section
37, `OPTION-A-S33B-RESULTS.json`, `OPTION-A-S33B-GUARDED-RESULTS.json`,
`OPTION-A-S33B-S33-REVALIDATION.json`, plus the two incident resource reports
`OPTION-A-S33B-513-WATCHDOG-RESOURCES.json` and
`OPTION-A-S33B-C0PREFIX-RESOURCES.json`. Remaining: 641-900 is not
implemented and not probed; the 900 tier would hash 3,632 pages (~2.95 GB SHA
garbage) plus ~0.8-0.9 GB function/image => ~3.8-3.9 GB, above the 3072 MiB
cap; the SHA record garbage must be reduced (allocation-free/reused scratch
or stack temporaries) and a larger tested budget chosen first. The rich
`selfhost/compiler.themis` is still **not** compiled (858 `fn`s > 640; no
`themis_main`/export output path; slot limits/unsupported constructs); R7/R8
remain pending; full S2-S8/S11 loop skipped for host safety (last green at
S32: 5/17/23/16/18/21/20/14).

**S33a status (previous slice - history; pins hash the old S):** S33a
(`7fae0beb`) added the derived wide-image geometry and the 280/512 tiers with
>512 fail-closed, C0' `3f0928bd...`, S `134,789 B / 2,325 lines / 280
functions` `ff81eea0...`, C1 = C2 = C3 `4,767,744 B` `0fecf397...`; S33a
design notes are in `../OPTION-A.md` section 36 and the historical record is
`OPTION-A-S33-RESULTS.json` / `OPTION-A-S33-GUARDED-RESULTS.json`. Its 513-900
tier and the S33 513+ crashes were left unresolved for S33b.

**S32 status (previous slice; history; pins hash the old S):** the Option A C1 **subset**
compiler is a candidate/experimental artifact; `release_evidence` is **false**.
S32 extends the A-0 user function/call ABI from 8 to 12 argument registers
x0-x11, so functions with 9-12 total parameters (including the trailing
`allocator heap`) and calls with 9-12 arguments compile; Int/Bool/record and
Text slot-address arguments share x0-x11. Functions with more than 8
parameters store x8-x11 into slots 8-11 and use x12 (not x9) as the
frame-size scratch; <=8-parameter codegen is byte-identical (41/41 existing
positive fixtures match the pre-S32 C0', and the pre-S32 C0' compiles the new
S to the same C1). Headers with >12 parameters and calls with >12 arguments
fail closed (exit 1, no artifact). New `args12.themis` (12-param
Int/Bool/Text/record checks, nested 12-arg call, 12-arg recursion, Text in
x8-x11, rich-shape c8..c11) exits 42 with stdout `ABCDEFGHIJK`; `args9.themis`
covers 9 parameters with big mode selected by `maxparams > 6` alone; `args8`
keeps its bytes. S31's spec-conformant `u{HEX}` escapes and S30's wide
bump-heap fallback remain. The rich `selfhost/compiler.themis` is still not
compiled: S32 only clears the 9-12 parameter arity blocker for the 14
functions and 67 call sites checked statically. C0' is stage0/clang-built
`1,362,896 B`, SHA-256 `259e7f6e823d6c8ba44b2a7c5bd95625e487ecfea55764f0923ab9e4049357f2`; S is
`133,683 B / 2,310 lines / 280 functions`, source SHA-256 `23983760cb8d0a62682103e47b23ea23c1512ee468422cc8b476880c593122c2`. C0'
compiles S to **C1 = C2 = C3 = 4,767,744 B, SHA-256 `9f7cade3f7e77cdfb2f9a9cd6f92a9a99434d8d19305f9f62872e93749e14c1f`**; the real
`option-a` full chain reports `RESULT: PASS`, `CHAIN: complete=True
fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False,
release_evidence=False)`; C1/C2/C3 pass Tier A0 audit (0 findings, 0 dylibs,
0 undefined symbols; codesign strict; tamper killed `-9`). Guarded RSS
(`themis-run --memory-metric rss`, serial): C0'->C1 cap 2560 MiB exit 0, child
peak RSS **2,117,763,072 B / 8.27 s**, free 41->36%, swap 2248.00 MB unchanged
(watchdog not triggered); C1->C2 cap 3072 MiB exit 0, RSS **1,239,482,368 B /
3.68 s**, free 37->43%; C2->C3 cap 3072 MiB exit 0, RSS **1,239,547,904 B /
3.41 s**, free 44->42%. Real chain: 10 fixtures x C0'/C1/C2/C3 = 40 fixture
stage runs pass, 40 app audits ok, 83 clean-env checks `all_path_isolated`;
34.75 s wall, free 38->39%. S32 runner 16/16; S31 runner 34/34; S30 runner
13/13; S2-S8/S11 suites green (5/17/23/16/18/21/20/14). S28 independent
audits remain at `7433c64f` and `60f0727a`; S32 external sign-off (R7) and
clean-VM closure (R8) are pending. Subset only: not full Themis V1 and not a
full self-hosted compiler; the rich `selfhost/compiler.themis` is not
compiled by C1. No clean-VM, production or stable release claim.

The S1-S8 probe and early-slice descriptions below are history; S9-S31 are
recorded in later sections and in `../OPTION-A.md`; S32 is recorded in section
35; S33a is recorded in section 36; S33b is recorded at the end and in section
37.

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

## S3: tiny-core codegen G (landed)

`compiler.themis` now contains G: a line-oriented parser for `fn`/`let`/`ret`
and expressions (`not`, `add/sub/mul/div/rem`, comparisons, `and`/`or`,
`if then else`, local calls, recursion), plus direct ARM64 codegen into the
ported SHA-256 + `emit_image16k` path. Layout: 16,640 B signed target; entry
startup at code offset 0; function fid at `16 + fid*1024`; <=14 functions,
<=1024 B/function; 40 B prologue; 16 B value slots; fixed-slot call/branch
deltas with no patching. Accepted source is the Int/Bool tiny core only:
Text, records, runtime calls, assignments, loops and imports fail closed.

Fixtures under `tests/selfcontained/option_a/`: `ret42.themis`, `ret7.themis`,
`bool_ops.themis`, and negatives `neg_unsupported.themis` (Text),
`neg_no_main.themis`, `neg_bad_expr.themis`; C0 fixtures
`tests/selfcontained/programs/{arith,cmp,if,call2,fib,negative,divrem}.themis`
and `examples/hello.themis` are compiled by C0' as real codegen tests.

Tests: `tests/selfcontained/run_option_a_s3_test.py` 17/17 pass
(`OPTION-A-S3-RESULTS.json`), and `run_option_a_s2_test.py` 5/5 still passes
with the S3-produced targets (targets are 16,640 B; exit 42 for hello/ret42).

S3 artifacts: C0' 377,536 B sha256
`a174577b2a5f88c099e96bbfde312de46cc4cb13010149c3cd7ece5c81fa8e02`
(stage0/clang seed, non-gating); targets: ret42/hello `d1ef766a...`, ret7
`0f97c562...`, arith `bf00ec58...`, cmp `693a2f4e...`, if `dc33419a...`,
call2 `c15e4a32...`, fib `14cd7b34...`, negative `eab333c8...`, divrem
`c8b546c7...`, bool_ops `12979d26...` (all 16,640 B, Tier A0 audit PASS,
tamper killed). S3 does not support Text/runtime calls/records and does not
compile its own source; S4 grows G and scales the layout, S5 reaches C1/C2/C3.

## S4: Text/runtime support and scaled layout (landed, partial)

`compiler.themis` now also supports string literals (64 KiB pool + lookup
table), `text_len`, `text_concat`/`rt_text_concat` (ported syscall concat
helper at code offset 980,992), `rt_write` (inline Darwin write) and `rt_alloc`
(inline mmap). A big layout is chosen when a program has strings, `rt_` calls,
>14 functions or >6 parameters: 1 MiB `__TEXT` (256 SHA-256 pages, 16 KiB
signature, image **1,064,960 B**), 983,040 B code area, 478 function slots of
2048 B, 8 arguments, 48 B prologue, frames >=128 B, 64 KiB string pool at code
offset 983,040. Small programs keep the S3 16,640 B layout and hashes.

New fixtures under `tests/selfcontained/option_a/`: `many_fns.themis` (17
functions, exit 136), `big_fn.themis` (>1024 B function, exit 42),
`args8.themis` (8-parameter call, exit 36); `neg_unsupported.themis` now uses
an assignment statement (Text is supported by S4). C0 fixtures
`hello_write`, `text_len`, `text_concat` compile to big-layout targets and are
run with stdout checks.

Tests: `tests/selfcontained/run_option_a_s4_test.py` 23/23 pass
(`OPTION-A-S4-RESULTS.json`); `run_option_a_s3_test.py` 17/17 and
`run_option_a_s2_test.py` 5/5 still pass (small target hashes unchanged).

S4 artifacts: C0' 529,408 B sha256
`2430c98e10348bfcec206ebe02aa975033cb47eda4c236a359b904fb0e0f3a1e`
(stage0/clang seed, non-gating). Big targets (1,064,960 B, codesign strict
valid, audit PASS, tamper -9): many_fns `d572d544...`; big_fn `1dba5b8e...`;
args8 `cd2cf1bb...`; hello_write `0b9da892...`; text_len `60be8c76...`;
text_concat `23c75066...`.

Records, field/scalar assignment and region lines landed in S5 (below).
Still unsupported: `match` lowering, Text params/returns in local calls, Text
content equality, bitwise builtins, argv/fs runtime calls (`rt_argc`/
`rt_argv_into`/`rt_read_file`/`rt_write_file`), `text_slice`/`byte_text`/
`text_byte_at`, string escapes, nested field assignment, and compiling S's
own source.

## S5: records, assignment and type tracking (landed, partial slice)

`compiler.themis` is now 94,955 B (1,770 lines, 238 functions); C0' 814,400 B
sha256 `c91e0db774da506fc1d4cf9c924dffa8c0b5e84d44828d2288f8b8a773d60ade`
(stage0/clang seed, non-gating). CLI unchanged (`compile <source> -o
<output>`).

- Records: declarations are laid out in field order (8 B Int/Bool/nested
  record pointer, 16 B Text); record literals in `let`/`ret`/if/field
  positions use the expected type (`want`) and fields must be in declaration
  order; postfix field access chains (`b.p.x`), record params/returns (one
  pointer slot), Text fields, and immutable copy semantics are supported.
  Record allocation is an inline `mmap` per record for now (a bump heap is a
  later requirement for S's allocation volume).
- Assignment: scalar `x = expr` and field `x.f = expr` (RHS compiled, other
  fields read from the old record, fresh record allocated and `x` rebound).
  Type tracking covers local env, record table (`rtab`) and function
  signatures (`sigtab`); `allocator` params are counted as ordinary
  parameters so S call sites passing `heap` keep arity.
- Function bodies: `region ... do` and `arena ... do` lines are depth-counted;
  the matching `end` closes the region, and `end` at depth 0 finishes the
  function.
- Crash fix: C0' compiling S now exits 1 cleanly with no artifact (previously
  SIGSEGV / exit 139 while scanning S due to per-character recursion in
  `g_scan_strings`; the scanner is now a chunk dispatcher whose chunk frames
  unwind, and `g_fn_lines` fails on an empty EOF line). Regression
  `self_source_clean_fail` is in the S5 runner.

New fixtures under `tests/selfcontained/option_a/`: `records_simple.themis`
(exit 42), `records_mut.themis` (recursive state threading, exit 42),
`records_text.themis` (Text field update, exit 42, stdout `ok!`),
`records_nested.themis` (`b.p.x`, exit 42), `records_copy.themis`
(immutability, exit 42), `neg_record_missing.themis` (fail closed).
`neg_unsupported.themis` now uses unsupported `match text_byte_at`.

Tests: `tests/selfcontained/run_option_a_s5_test.py` 16/16 pass
(`OPTION-A-S5-RESULTS.json`); `run_option_a_s4_test.py` 23/23,
`run_option_a_s3_test.py` 17/17 and `run_option_a_s2_test.py` 5/5 re-run
green with the new C0' (existing small/big target hashes unchanged).

S5 artifacts (1,064,960 B, codesign strict valid, audit PASS, tamper -9):
records_simple `6e6a30ce...`; records_mut `c2e4743f...`; records_text
`b639fb0d...`; records_nested `16b8218e...`; records_copy `59ebf1fd...`.

Remaining before C1: `match` for `text_byte_at`/`text_slice`/`byte_text`,
Text content equality, Text params/returns in local calls, bitwise builtins,
argv/fs runtime calls, `text_slice`/`byte_text`/`text_byte_at`, string
escapes, nested field assignment, bump-heap allocation, and C0' compiling S
to C1 with a C1==C2==C3 fixed point and Tier A0 audits. G still cannot
compile S; no C1/C2/C3 claim.

## S6: Text content equality, Text ABI and bitwise builtins (landed, partial)

`compiler.themis` is now 100,673 B (1,868 lines, 246 functions); C0' 914,144 B
sha256 `b1e5a98bca34e8977137d3ac9c38b8456f6e0626d744a8e1c3ac48a327b4815f`
(stage0/clang seed, non-gating). CLI unchanged.

- Text content equality: `eq`/`ne` on Text lowers to an inline ARM64 loop over
  the two `{ptr,len}` slots (length compare, byte loop, 1/0 result; `ne`
  swaps the result constants). Text `<`/`<=`/`>`/`>=` and `and`/`or` on Text
  fail closed (`neg_text_order.themis`).
- Text params/returns in local calls: Text arguments are passed by 16 B slot
  address (one register per parameter); the callee prologue copies
  `{ptr,len}`; Text returns use x0/x1, including Text-typed `if` joins and
  Text values through record fields. `rt_*` runtime stubs (special-cased,
  never invoked through the local ABI) skip the prologue copy and the
  Text-return x1 load, keeping all pre-S6 fixture target bytes identical.
- Bitwise builtins: `int_and`/`int_or`/`int_xor`/`int_shl`/`int_shr` emit
  inline ARM64 and/orr/eor/lslv/lsrv (Int result); `bitwise.themis` stays in
  the 16,640 B small layout.
- New fixtures: `text_eq.themis`, `text_abi.themis`, `text_record_abi.themis`
  (all exit 42; text_abi stdout `abcd`, text_record_abi stdout `ok!`),
  `bitwise.themis` (exit 42), `neg_text_order.themis` (fail closed).

Tests: `tests/selfcontained/run_option_a_s6_test.py` 18/18 pass
(`OPTION-A-S6-RESULTS.json`); `run_option_a_s5_test.py` 16/16,
`run_option_a_s4_test.py` 23/23, `run_option_a_s3_test.py` 17/17 and
`run_option_a_s2_test.py` 5/5 re-run green with all S2-S5 target hashes
unchanged. `self_source_clean_fail` still passes (C0' compiling S exits 1 with
no artifact).

S6 artifacts (1,064,960 B unless noted; codesign strict valid, audit PASS,
tamper -9): text_eq `71266e1d...`; bitwise (16,640 B) `b19c2a69...`;
text_abi `64047c3e...`; text_record_abi `9f7a7bd3...`.

Remaining before C1: `match` lowering for text_byte_at/text_slice/byte_text,
argv/fs runtime calls, `text_slice`/`byte_text`/`text_byte_at` builtins,
string escapes, nested field assignment, bump-heap allocation, and the
C0' -> C1 -> C2 -> C3 fixed point with Tier A0 audits. G still cannot compile
S; no C1/C2/C3 claim.

## S7: match lowering for text_byte_at / text_slice / byte_text (landed, partial)

`compiler.themis` is now 109,950 B (2,046 lines, 253 functions); C0' 1,013,824 B
sha256 `cbe1f0e4aacac80dccba381ccdb52ea4b2f7fb574e324941872c308c614e1b98`
(stage0/clang seed, non-gating). CLI unchanged.

- `match` lowering for the three observed builtins with inline ARM64:
  - `text_byte_at(t, i)`: bounds-checked byte load (none -> -1), `some(b)`
    binds the Int byte;
  - `text_slice(t, a, b[, heap])`: view slice `ptr+a`, `b-a`, valid iff
    `0 <= a <= b <= len`; optional `heap` arg ignored; `some(x)` binds Text;
  - `byte_text(n[, heap])`: some iff `0 <= n <= 255`; 1-byte Text allocated
    with inline mmap; optional `heap` arg ignored; `some(x)` binds Text.
  Branch lowering mirrors `if` (scrutinee, `ldr x0,cond`, `cbz`, then, `b`,
  else; join slot stores both words for Text). Works in `let` and nested in
  a Text-returning `if` branch. Other match forms/arities fail closed.
- New fixtures: `match_byte_at.themis` (exit 42), `match_slice.themis` (exit
  42, stdout `bcd`), `match_byte_text.themis` (exit 42, stdout `Aok`),
  `match_if_expr.themis` (exit 42, stdout `wx`).
- `neg_unsupported.themis` now uses an unsupported argv runtime call
  (`rt_argc(0)`), since `match` is supported.

Tests: `tests/selfcontained/run_option_a_s7_test.py` 21/21 pass
(`OPTION-A-S7-RESULTS.json`); S6 18/18, S5 16/16, S4 23/23, S3 17/17 and
S2 5/5 re-run green with all S2-S6 target hashes unchanged.
`self_source_clean_fail` still passes (C0' compiling S exits 1 with no
artifact; argv/fs runtime calls are the first unsupported construct).

S7 artifacts (1,064,960 B; codesign strict valid, audit PASS, tamper -9):
match_byte_at `5a1a9907...`; match_slice `f60fb138...`; match_byte_text
`bfd9297d...`; match_if_expr `55ca7147...`.

Remaining before C1: argv/fs runtime calls (`rt_argc`/`rt_argv_into`/
`rt_read_file`/`rt_write_file`), text builtins outside match, string escapes,
nested field assignment, bump-heap allocation (and text_byte_at/byte_text
allocation), then the C0' -> C1 -> C2 -> C3 fixed point with Tier A0 audits.
G still cannot compile S; no C1/C2/C3 claim.

## S8: argv/fs runtime calls (landed, partial)

`compiler.themis` is now 115,921 B (2,089 lines, 258 functions); C0' 1,113,328 B
sha256 `9ac2ffd89b0ff10cb53ce5b8252ea5e4bb5c7e98173536a8ac8fcfb0ed5a5797`
(stage0/clang seed, non-gating). CLI unchanged.

- Extended mode (only when the source mentions `rt_argc`/`rt_argv_into`/
  `rt_read_file`/`rt_write_file`) uses an ext startup (`x19 = argv` from
  Darwin LC_MAIN x1; argc = `[x19-8]`) and four raw-syscall helpers at code
  offset 982,016 (argc, argv_into, read_file, write_file; 97 words, 1024 B
  after the concat helper). Existing targets are byte-identical.
- Calls `rt_argc(x)`, `rt_argv_into(i, buf)`, `rt_read_file(path, buf)`,
  `rt_write_file(path, data)` lower to those helpers; read/write use
  NUL-terminated paths in a 272-byte stack scratch and keep fd/args/results
  in stack slots across `svc`.
- New fixture `argv_fs.themis` run as `<target> hello`: argc=2, argv_into
  len 5, write_file 5, read_file 5, `match text_slice(buf,0,5)` -> `hello`
  on stdout; exit 42. Target 1,064,960 B, audit PASS, tamper -9; sha256
  `33176c61...`. `neg_unsupported.themis` now calls unknown `rt_unknown(0)`.

Tests: `run_option_a_s8_test.py` 20/20 (`OPTION-A-S8-RESULTS.json`);
S7 21/21, S6 18/18, S5 16/16, S4 23/23, S3 17/17, S2 5/5 re-run green;
S2-S7 target hashes unchanged.

First self-compile attempt: C0' compiling S exits 1 cleanly (~0.1 s, no
artifact). Blockers: S helper functions added in S5-S7 exceed the 8-argument
ABI (`g_assign_one` 12 params, `g_assign_rebuild` 13), then nested field
assignment, bump-heap allocation and string escapes. G still cannot compile
S; no C1/C2/C3 claim.

## S9: parameter-arity refactor and themis_main entry wrapper (landed, partial)

`compiler.themis` now 116,214 B / 2,103 lines; C0' 1,113,408 B sha256
`c1cb398afe4262a180bd5f0f9b665dfc61fac07e761bc7680a7165e10f5052a4`
(stage0/clang seed, non-gating). All S functions now have <=8 parameters:
SHA working vars packed into `sha_state`; `seg` takes a `g_segv` record;
header accumulators packed into `g_hacc`; assignment rebuild context packed
into `g_reb`. A non-exported `themis_main(heap)` wrapper calls
`driver_main(heap)` (stage0 --lib rejects exported themis_main; G prescan
needs a function named themis_main as target entry).

`C0' compile S` still exits 1 cleanly (~0.4 s, no artifact); arities are no
longer the blocker, and failure now occurs before function emission
(prescan/gating or emitter) not yet isolated. S has no nested field
assignment; bump-heap allocation and string escapes remain. All S2-S8
suites re-run green with unchanged target hashes; no C1/C2/C3 claim.

## S10: pre-emission fix, large-slot Text args, ext stride (landed, partial)

S 116,607 B / 2,107 lines; C0' 1,113,408 B sha256
`f7ef3fe4e371a4e0d0183938862148443a49bb3682a6f13325c80dbfe2fa8119`
(stage0/clang seed, non-gating). Marker C0' showed g_is_header misclassified
body lines containing `"fn "`/`" do"`/`(` (including g_is_header's own body)
as headers, so prescan stopped at count=100, mainfid=-1. Fixed: headers must
START with `fn ` or `export ... fn `. Prescan now ok=1, count=259,
main=258. Also: Text args at slots >255 materialize the slot address with
movz+add (the old add #imm limit was 4094); ext sources with >250 functions
use stride 3072 / max 319 (emit_image16k overruns 2048 B); the
`ext and count>250` gate keeps argv_fs and all S2-S8 targets byte-identical.
C0' compile S still exits 1 cleanly inside emit_image16k after a statement
sets state !ok; a first-failure marker is needed. Bump-heap allocation and
string escapes remain. S2-S8 suites re-run green with unchanged hashes; no
C1/C2/C3 claim.

## S11: record-literal call args + first-failure marker (landed, partial)

S source {sb} B / {ln} lines; C0' 1,113,408 B sha256
`{c0}` (stage0/clang seed, non-gating). Per-failure files keyed by slot
isolated emit_image16k's first failure: a record literal passed as a call
argument (`seg("__PAGEZERO", {{ vmaddr: ... }}, ...)`); g_arg now sets
`want` from the callee parameter types (sigtab) before parsing each argument,
so record literals (and Text/if branches) work in call-argument position.
ext wide stride raised to 3584 / max 273 (gated ext and count>250).
`call_record_arg.themis` (sum({{x:20,y:22}}) -> 42) target 1,064,960 B sha256
`60fc232b...`; run_option_a_s11_test.py 14/14; S2-S8 re-run green with all
hashes unchanged. C0' compile S still exits 1 cleanly; after the arg-want fix
no let/ret/assign failure remains in emit_image16k, so the next failure is a
finish/stride/other-stage issue not yet isolated. Bump heap and string escapes
remain; no C1/C2/C3 claim.

## S12: finish/stride diagnostic (landed, diagnostic slice)

Temporary markers (function name, g_fn_finish total/stride/ok, unknown/bad
statement) on compile-S show: last function `emit_image16k`, total=4992,
stride=3584, s.ok=1, no unknown/bad/region failure. Emission now completes
for emit_image16k; it fails only because 4992 B > 3584 B per-function slot.
Under the 1 MiB layout, 259 functions allow at most ~3787 B each, so next
work is either a 2 MiB wide image (helper/pool moved after functions, 512
SHA pages, CodeDirectory ~16,483 B, signature 32,768 B, target 2,113,536 B)
or splitting emit_image16k/emit_image_big into <=3776 B helpers. emit_image_big
size not yet measured. Bump-heap allocation and string escapes remain.
S unchanged from S11 (116,678 B / 2,109 lines, 259 fns; C0' 1,113,408 B sha256
`f09372b0...`); S2-S11 suites/hashes unchanged. No C1/C2/C3 claim.

## S13: image-builder split + widestride 3744/261 (landed, partial)

Chose option (b): `emit_image16k` builds head then calls `emit16k_cd` (hashes
+ CodeDirectory + SuperBlob + signature); `emit_image_big` builds head then
calls `emit_big_cd` (g_pages + cd + sb + sig). Geometry/helper/pool offsets
unchanged (1 MiB). S now 117,060 B / 2,119 lines / 261 functions; widestride
(ext and count>250) = stride 3744 / max 261; C0' 1,113,568 B sha256
`b77b0314117efe5f6245a5b94a18f49895ed693e5c18b117d069904bdf74eac3`
(stage0/clang seed, non-gating). C0' compile S still exits 1 cleanly; marker
C0' shows emission now passes emit_image16k and several functions and next
stops at `g_scan_tables` (previous function finished 656 B ok=1; failure is
inside g_scan_tables' body/statement, not yet isolated). emit_big_cd/
emit16k_cd sizes to measure; bump-heap allocation and string escapes remain.
S2-S11 suites re-run green with all target hashes unchanged (argv_fs
33176c61...); no C1/C2/C3 claim.

## S14: record-typed if `want` restoration (landed, partial)

First-failure marker on g_scan_tables isolated its ret with a record-typed
`if` (`then { rtab: rtab, sigtab: sigtab } else <5-arg call>`). Probes showed
`want` was lost for record-literal branches: g_if_else copied the else state
from the then state (want reset/overwritten), and a builtin call in the
condition reset cs.want. Fixed: g_if restores `cs.want = s.want`; g_if_else
sets `es.want = cs.want`. w2/m probes now compile; existing targets
unchanged. S 117,111 B / 2,121 lines / 261 fns; C0' 1,113,568 B sha256
`c0e10de0b1432fa41c12beccf542f013f6a2c3a4f9bd4e785cde17a541f08355`
(stage0/clang seed, non-gating). C0' compile S still exits 1 cleanly; next
failure after g_scan_tables not yet isolated. emit16k_cd/emit_big_cd sizes
unmeasured; bump-heap and string escapes remain. S2-S11 suites green with
unchanged hashes; no C1/C2/C3 claim.

## S15: g_teq_emit word-table split + maxf 262 (landed, partial)

Marker: after g_scan_tables, g_teq_emit finished (ok=1) at 3872 B > 3744 B;
moved its 15 inline Text-equality word emits into `g_teq_mid(op, heap)`
(identical target bytes). S 116,960 B / 2,113 lines / 262 fns; widestride
max 262 at stride 3744 (16+262*3744=980,944 <= 980,992); C0' 1,113,648 B
sha256 `2874ed6c38fec1afa071f60507965eca94a610db25ace79461f145de33947ea5`
(stage0/clang seed, non-gating). C0' compile S still exits 1 cleanly; next
failure after g_teq_emit not yet isolated. emit16k_cd/emit_big_cd sizes
unmeasured; bump-heap and string escapes remain. S2-S11 suites green with
unchanged hashes; no C1/C2/C3 claim.

## S16: batch function-size measurement + g_binop_op split (landed, partial)

Batch marker wrote each emitted function's size: with S15 emission stopped at
fid 130 after 131 functions; fid130 = g_binop_num at 4816 B (next largest
2984 B). Moved its opcode if-chain into g_binop_op(op, cmp, heap) (same
emitted words). S 117,136 B / 2,118 lines / 263 fns; widestride max 263 at
stride 3728 (16+263*3728=980,480 <= 980,992); C0' 1,113,728 B sha256
`895e68f1e6317f1481cd87c2c1a1d71d837d099333800c6e31f7dd94996c2be4`
(stage0/clang seed, non-gating). C0' compile S still exits 1 cleanly; sizes
of functions after fid130 (emit16k_cd/emit_big_cd) not yet measured; next
failure to isolate with the batch marker. Bump-heap and string escapes
remain. S2-S11 suites green with unchanged hashes; no C1/C2/C3 claim.

## S17: ext helper table split + batch sizes (landed, partial)

Batch marker after S16: emission stopped at fid171 after 172/263 functions;
fid171 rt_ext_code = 7172 B (blocker), then g_binop_num 3544, g_call_bit
2984, emit_image16k 2808, g_teq_emit 2732, g_hdr_param 2632, g_not 2612,
g_hdr 2548, emit16k_cd 2292, g_ext_bl 1872, g_const 1704, g_rtab_parse 1644,
rest <=1644. Split rt_ext_code's 97-word table into g_ext_c0..c3 (~24 words
each) + g_ext_words (c4 of the four), renamed off rt_ so Text return loads
x1; words identical. S 117,591 B / 2,133 lines / 267 fns; widestride 3664/267
(16+267*3664=978,304 <= 980,992); C0' 1,114,080 B sha256
`e688e7cca2b19abb713884d64422e61957ed4469f87ab439b726f98dc86aa2f1`
(stage0/clang seed, non-gating). C0' compile S still exits 1 cleanly; next
functions beyond fid171 unmeasured; bump-heap and string escapes remain.
S2-S11 suites green with unchanged hashes; no C1/C2/C3 claim.

## S18: 2 MiB wide-layout implementation plan (no code change yet)

S17 state unchanged (S 117,591 B / 2,133 lines / 267 fns; C0' 1,114,080 B
sha256 `e688e7cc...`; compile S exit 1 cleanly). OPTION-A.md section 24
records the exact 2 MiB wide geometry: H=2,007,056 (stride 7168/max 280),
concat at H, ext at H+1024=2,008,080, pool at H+2048=2,009,104, head
2,075,664 padded to 2,097,152, __LINKEDIT vmaddr 4297064448/fileoff 2097152/
filesize 32768, CodeDirectory 16,483, SuperBlob 16,503, sig 32,768, 512 SHA
pages; target 2,129,920 (2,097,152 + 32,768), noting the proposed 2,113,536
cannot hold a 16,503 B SuperBlob. Parameterization map for helper/pool base
(g_ctx/g_st helper; g_string_code/g_concat_go/g_ext_bl/g_attach_helper),
emit_image_wide + g_out.wide + driver_main selection, then batch marker and
bump-heap. No code changed this slice; no C1/C2/C3 claim.

## S19: 2 MiB wide layout implemented (landed, partial)

Wide layout code per §24: widestride=ext and count>250; stride 7168/maxf 280;
H=2,007,056; helper/pool bases parameterized via g_ctx/g_st helper (narrow
980992, wide 2007056; pool=helper+2048); g_string_code/g_concat_go/g_ext_bl/
g_attach_helper updated; emit_image_wide (2 MiB __TEXT, linkedit vmaddr
4297064448 fileoff 2097152 filesize 32768, CD 16483, SB 16503, sig 32768,
512 SHA pages; target 2,129,920 B); g_out.wide + driver_main selection. All
non-widestride paths byte-identical (S2-S11 suites green, hashes unchanged).
S 121,194 B / 2,179 lines / 268 fns; C0' 1,163,696 B sha256
`4bad33c044a5a03b894ced1242ddd1315a1889789409a5f91f06468b1a8bea1a`
(stage0/clang seed, non-gating). C0' compile S still exits 1 cleanly; next
blocker after wide layout unmeasured (rerun batch marker). Bump-heap and
string escapes remain; no C1/C2/C3 claim.

## S20: batch marker wide; g_assign_scalar split (landed, partial)

Batch marker with wide layout: 203/268 functions emitted; only fid202
g_assign_scalar (8436 B) exceeded 7168 B; next sizes emit_image_wide 5168,
g_assign_done 4124, g_binop_num 3616, g_assign_field 3244, rest smaller.
Split g_assign_scalar into g_assign_scalar_parse + g_assign_scalar_done +
thin wrapper. S 121,660 B / 2,190 lines / 270 fns; C0' 1,163,872 B sha256
`70524232d2dd3157b778e1aa5ca68dabb921368a7c78aff2c911312a77190c2b`
(stage0/clang seed, non-gating). C0' compile S still exits 1 cleanly; next
blocker after fid202 unmeasured; bump-heap and string escapes remain.
S2-S11 suites green with unchanged hashes; no C1/C2/C3 claim.

## S21: wide batch marker — g_match_branch anomaly (diagnostic slice)

No code change; S/C0' at S20 state (S 121,660 B / 2,190 lines / 270 fns;
C0' 1,163,872 B sha256 `70524232...`; compile S exits 1 cleanly). Batch
marker: 212/270 functions emitted; only fid211 g_match_branch exceeded 7168
B, at 24,008 B (anomalous for a ~70-line helper; likely a codegen blowup —
next largest 6008 B). Next step: inspect how g_match_branch accumulates
24 KB (per-line s.cur growth / branch assembly / slot or region mis-parse)
and fix or split; then bump-heap and string escapes. S2-S20 suites/hashes
unchanged; no C1/C2/C3 claim.

## S22: wide stride 32768/272 + 9 MiB geometry — C1 emitted, runtime abort

Wide layout widened to stride 32768 / maxf 272, hbase 8,912,912, pool
8,914,960; recomputed 9 MiB geometry (__TEXT 9,437,184; 2304 SHA pages;
__LINKEDIT vmaddr 4304404480 fileoff 9,437,184 filesize 81,920; CD 73,827;
SB 73,847; sig 81,920; target 9,519,104). Narrow/ext paths gated.
C1 EMITTED: `C0' compile S` exits 0 in ~16.7 s, C1 = 9,519,104 B sha256
`c5af7df1d0a97ae77f8e2317657c5061f0fb0b4b1259722a76b1bf56b7abec7c`,
codesign strict valid. Running C1 exits 134 (SIGABRT) with no artifact
(ret42 or S), so no C2/fixed point yet; runtime abort cause not isolated.
Bump-heap allocation and string escapes pending. S 121,663 B / 2,190 lines /
270 fns. No C1/C2/C3 claim.

## S23: wide pool absolute addressing; C1 still aborts

g_string_code uses movz/movk absolute pool address (1024+helper+2048+off)
when helper != 980992; narrow/ext keep ADR. C0' 1,163,872 B sha256
`cb822d8c703a1b3ceaf5cbe819f34b89e44febc11276d6a548d573a85ff330d1`;
C1 still 9,519,104 B sha256 `d4457a8c...`; C1 still aborts 134 on run
(ret42 or S), no artifact. Next: debug C1 startup/argv/helper offsets or
dyld rejection with early-exit probes/trace. No C1/C2/C3 claim.

## S24: C1 dyld abort fixed (__LINKEDIT vmsize 16384 -> 81920); now SIGSEGV

Captured dyld stderr: `segment '__LINKEDIT' filesize exceeds vmsize`.
Wide emit_image_wide had LINKEDIT vmsize 16384 / filesize 81920; fixed
vmsize 81920. C0' 1,163,872 B sha256 `776874f4...`; C1 9,519,104 B sha256
`ca323d4b...`. C1 now loads and runs, but `C1 compile ret42` exits 139
SIGSEGV (was 134); no artifact. Next: bisect wide startup/argv/ext-helper
offsets or C1 runtime (record mmap/argv-fs helpers). No C2/fixed point; no
C1/C2/C3 claim.

## S25: C1 runtime segv isolated to text_concat under wide

Synthetic wide probes (270 dummy fns + rt_argc stub, compiled with C0' to
9,519,104 B, run stripped): wide_ext (rt_argc) exit 1; wide_rec (record
literal) exit 42; wide_str (text_len("ab")) exit 2; wide_txt
(text_concat("ab","cd")) exit -11 SIGSEGV. So ext helpers, record
allocation and string pool addressing work under wide; the C1 runtime
segfault is in the text_concat/concat-helper path. No code change this
slice; S/C0'/C1 unchanged from S24. Next: compare rt_text_concat vs
text_concat, inspect g_concat_go BL delta and concat-helper placement at
hbase 8,912,912 for fid271 wide. No C1/C2/C3 claim.


## S28 status (candidate chain PASS)

- C0' 1,180,544 B sha256 `53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77`; S 122,507 B / 2,203 lines / 272 functions.
- Fixes: `g_if_build` loads a bare Bool condition before `cbz` (branch bases shifted +4); `g_emit_arg` large-slot Text fallback uses `add xk, sp, xk`; wide stride 16384/maxf 280, H=4,587,536, `__TEXT` 4,718,592, `__LINKEDIT` 49,152, target 4,767,744; `g_match_branch` split into two helpers.
- C0' compiles S -> C1 4,767,744 B sha256 `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613`; C1 -> C2 -> C3 byte-identical; Tier A0 audit PASS on C1/C2/C3; real `option-a` full chain PASS (`complete=True`, `fixed_point=True`, `option-a-candidate-chain`, `release_evidence: false`).
- C1 compiles ret42/hello_write/text_concat in a stripped env to audited targets. ret42/hello_write/text_concat/call_record_arg targets unchanged; Bool-variable-if targets changed (argv_fs 695a235c..., match_slice 4294649e..., text_abi 42a6b34d..., match_if_expr 83a73311...).
- Remaining: C1 compile-S peak RSS ~2.5-2.7 GB (O(n^2) code accumulation); bump-heap record allocation and string escapes; clean-VM and independent release audit. Candidate evidence only; C0' non-gating seed.


## S30: string escapes + wide bump-heap exhaustion fallback (candidate)

> **S31 correction (current behavior).** The S30 escape description in this
> section (backslash escapes) was non-conformant with DR-LDS-O03 and is
> superseded by S31 `u{HEX}` decoding; see the S31 section at the end and
> `../OPTION-A.md` section 34. The S30 bullets and pins below are the
> historical S30 record (commit d8a78702).

- **Files.** `compiler.themis` adds `g_decode` (A-0 escapes in the scanner/pool
  and emitter; `g_find_char` quote scan skips backslash pairs), carry-safe wide
  alloc/concat helpers (alloc helper at helper+512; `b.cs` after `svc`, exit(1)
  on mmap failure), a guarded 2 GB heap-reserve init (x20=x21=0 on failure) and
  `g_zeros_fast` function padding. New fixtures
  `tests/selfcontained/option_a/string_escapes.themis` (exit 42; exact stdout
  `esc\nok\t"x"\\y\0z`, 1,064,960 B, SHA-256 `61c817aa...`) and
  `neg_string_unterminated.themis` (clean fail).
- **Runner.** `tests/selfcontained/run_option_a_s30_test.py` 13/13
  (`OPTION-A-S30-RESULTS.json`): escapes compile-x2/audit/run; unterminated
  literal; five narrow hash pins (ret42 `d1ef766a...`, hello_write `0b9da892...`,
  argv_fs `695a235c...`, text_concat `23c75066...`, call_record_arg
  `60fc232b...`); synthetic wide probes (250 dummy fns + `rt_argc`, 4,767,744 B)
  with both heap-size movz immediates patched to 16 B and re-signed ad-hoc:
  1101 record allocs -> 77, 1101 byte_text allocs -> 77, 129 concats -> 2;
  init-mmap-failure -> 77; alloc-fallback-mmap-failure -> 1; concat-fallback-
  mmap-failure -> 1.
- **Pins.** C0' 1,313,360 B SHA-256 `ec5aa3d4543afab9b86d1a2034419e4f33512c548d6793c105e8f2ad898fe78e`;
  S 131,313 B / 2,292 lines / 280 functions SHA-256
  `3630eb67950918032364e718d87a360cfca1930b04bc3b502e63184621595a6d`;
  C1=C2=C3 4,767,744 B SHA-256
  `d93eb97f4f70ae57a3d4267883120aa2443da1e444922df806261e93472f54e0`.
- **Guard/chain/audit.** Guarded RSS (serial, one at a time): C0'->C1 cap
  2560 MiB exit 0 RSS 2,755,330,048 B / 8.34 s free 52->51% (peak ~2.6% above
  nominal cap between samples; watchdog not triggered); C1->C2 cap 3072 MiB
  exit 0 RSS 1,236,156,416 B / 3.39 s free 57->57%; C2->C3 cap 3072 MiB exit 0
  RSS 1,226,850,304 B / 2.98 s free 57->58%; swap 2702.88 MB unchanged. Audit
  C1/C2/C3: ok, 0 findings, 0 errors, dylibs [], undefined [], codesign strict,
  tamper -9. Real `option-a` chain PASS: complete=True fixed_point=True,
  `option-a-candidate-chain` (`release_evidence=False`), 20 fixture stage runs
  (incl. string_escapes) pass, 43 clean-env checks. Suites S2-S8/S11 green.
- **Limits.** C0'->C1 RSS is tight against the 2560 MiB cap (page-granular seed
  allocator + O(n^2) emitter); fallback mmaps are not reclaimed; narrow
  record/byte_text and `rt_alloc` inline mmap remain unchecked; external
  sign-off (R7) and clean-VM closure (R8) pending; `release_evidence=false`.


## S31: spec-conformant u{HEX} string escapes (candidate)

- **Correction.** S30's backslash escapes (`\n \t \r \0 \" \\`) were
  non-conformant with DR-LDS-O03 / THEMIS-GRAMMAR-001; S31 replaces them with
  `u{HEX}` (uppercase hex, 1-6 digits, no leading zeros, scalar 0..10FFFF
  non-surrogate) decoded to UTF-8 bytes. Printable ASCII 0x20..0x7E (backslash
  included) is literal, `u{22}` is a quote, `u{75}{` is `u{`, and there are
  no backslash escapes. `selfhost/compiler.themis` relies on this for JSON
  escaping (`"\u{22}"` -> backslash+quote, `"\\"` -> two backslashes) but is
  not compiled by C1 (scale/exports/unsupported limits); no such claim is made.
- **Implementation.** `g_decode` state machine in the scanner/pool and emitter,
  UTF-8 encoding for 1/2/3/4-byte scalars, `g_find_char` quote scan skips
  `u{...}` blocks, raw control/DEL/non-ASCII bytes and all malformed/raw
  escapes fail closed (exit 1, no artifact; no diagnostics registry). 280
  functions / `maxf` 280 unchanged. Escape-free targets byte-identical.
- **Fixtures/runners.** `string_escapes.themis` (44-byte message incl. NUL,
  boundaries `u{7F}`..`u{10FFFF}`, `"p\qx"`, `"U{22}"`; exit 42; SHA-256
  `948db529...`), `backslash_literal.themis` (`"\u{22}"` -> 5C 22, `"\\"` ->
  5C 5C, `u{5C}`; stdout `5C 22 5C 5C`; SHA-256 `4f4e1685...`),
  `unicode_escapes.themis` (`u{E9}` -> C3 A9, `u{1F600}` -> F0 9F 98 80;
  SHA-256 `feca7e5f...`). `run_option_a_s31_test.py` **34/34**
  (`OPTION-A-S31-RESULTS.json`): 3 positives, 26 malformed/raw/unterminated
  fail-closed negatives, 5 narrow hash pins unchanged. `run_option_a_s30_test.py`
  updated and re-run **13/13** (heap fallback probes unchanged).
- **Pins/guard/chain.** C0' `1,329,872 B` `3ae1d5f514b09a2a50747680eae8431d5fbc5494207f454f0975e9c9a1c7754e`; S `133,096 B /
  2,304 lines / 280 functions` `52965603906723d5600ede41fa8d6420e6d9b75e79bce12406f12b1ebfa965ed`; C1=C2=C3 `4,767,744 B`
  `ceb7860c3d9aa5445c6dd855b3977100e5d84919470a472053a69d4245dd47db`. Guarded RSS: C0'->C1 cap 2560 MiB exit 0 peak
  2,126,938,112 B / 7.95 s free 53->48%; C1->C2 cap 3072 MiB exit 0
  1,210,499,072 B / 3.37 s; C2->C3 cap 3072 MiB exit 0 1,237,286,912 B /
  3.16 s; swap 2414.88 MB unchanged, watchdog not triggered. Tier A0 audit
  C1/C2/C3 ok (0 findings/errors, dylibs [], undefined [], codesign pass,
  tamper -9). Real `option-a` chain PASS: complete=True fixed_point=True,
  `option-a-candidate-chain` (`release_evidence=False`), 28 fixture stage runs
  (7 fixtures), 59 clean-env checks `all_path_isolated`. S2-S8/S11 green
  (5/17/23/16/18/21/20/14). Evidence: `OPTION-A-S31-GUARDED-RESULTS.json`.
- **Limits.** Fail-closed only (no `SYN-INVALID-ESCAPE` diagnostics); subset
  only, rich compiler not compiled; C0'->C1 RSS 2.127 GB vs 2560 MiB cap (still
  tight; allocator/emitter O(n^2)/page-granular); fallback mmaps not reclaimed;
  narrow record/byte_text and `rt_alloc` inline mmap unchecked; R7/R8 pending;
  `release_evidence=false`; S28 audits remain `7433c64f`/`60f0727a`.

## S32: 12-register user ABI x0-x11 (candidate)

- **ABI extension.** A-0 user functions now take arguments in x0-x11 instead
  of x0-x7 (`g_args` big-mode `maxk` 8 -> 12; narrow stays 6), so the 14 rich
  `selfhost/compiler.themis` functions with 9-12 total parameters (including
  the trailing `allocator heap`) and their 67 call sites are within the ABI
  arity. Int/Bool/record arguments are 64-bit values loaded from the caller's
  16-byte argument slot; Text arguments are the address of that slot and are
  copied into the callee's own slot by the Text-parameter prefix (so Text in
  x8-x11 works). Results stay in x0 (x0+x1 for Text); x9 remains the body
  scratch. Function-table entries (`count*16 + param_count`) already encode
  0..12 in the low 4 bits.
- **Implementation.** 280 functions / `maxf` 280 unchanged. For a header with
  more than 8 parameters, `g_emit_fn` emits an extra prefix storing x8..x11
  into slots 8..11; for <= 8 parameters the prefix is empty (no extra code).
  `g_frame` already sizes slots from `nval` (12 parameters -> at least 192 B).
  The prologue's `movz x9,#frame; sub sp,sp,x9` would destroy argument 9, so
  `g_prologue` now takes the declared parameter count (`g_st.nparams`) and
  uses x12 as the frame-size scratch only when `nparams > 8`; <= 8 parameter
  functions emit the identical old x9 sequence. `g_prescan_hdr` rejects any
  header with > 12 parameters (even uncalled) and `g_args` rejects > 12
  arguments or a count mismatch; both exit 1 with no artifact.
- **Fixtures/runners.** `args12.themis` (`1,064,960 B`, SHA-256
  `55051662948dbf1a1f76ab9d261601aa7df098c4b4794bf215769dec91b59acc`,
  exit 42, stdout `ABCDEFGHIJK`): `check12` verifies each of 12 Int positions
  with distinct expected values, `sum12` weights 1..12 arithmetically (650),
  `nested12` makes a nested 12-argument call, `rec12` recurses 5 steps with
  12 arguments (expected payload 6,11,...,56), `mix12` covers Int/Bool/Text
  and a record at x11, `tail12` puts Text at x11, and `c8..c11` reproduce the
  rich 9-12-parameter Text concat shapes (Text in x8-x11, heap trailing).
  `args9.themis` (`1,064,960 B`, `2d8f3d86...`, exit 42) has 9-parameter
  functions in an otherwise non-big program, so big mode comes from
  `maxparams > 6` alone; `args8` keeps `cd2cf1bb...` / exit 36.
  `neg_args13.themis` (13 parameters + 13-argument call) and
  `neg_call13.themis` (12-parameter callee, 13 arguments) fail closed with
  exit 1 and no artifact. `run_option_a_s32_test.py` **16/16**
  (`OPTION-A-S32-RESULTS.json`): 3 positives (compile x2 deterministic, Tier
  A0 audit + source scan, clean-env run, exact bytes/SHA-256/exit/stdout),
  4 fail-closed negatives (2 checked-in + generated uncalled 13-param and
  short 11-arg call), 8 pre-S32 target pins and the rich-shape check
  (14 functions: arity 9:3, 10:5, 11:5, 12:1; 67 call sites: args 9:10,
  10:26, 11:23, 12:8; no bad call args).
- **<=8-parameter byte identity.** The pre-S32 C0' (`3ae1d5f5...`, rebuilt
  from v0.9.0 HEAD) and S32 C0' produce byte-identical targets for 41/41
  existing positive fixtures; `alloc_arena`/`argv`/`text_bytes`/
  `unsupported_while` fail on both. The pre-S32 C0' compiles the new S to the
  same C1 (`9f7cade3...`, peak 2,001,321,984 B / 8.42 s); `args9`/`args12`
  fail closed on the pre-S32 C0' and compile with S32.
- **Pins/guard/chain.** C0' `1,362,896 B`
  `259e7f6e823d6c8ba44b2a7c5bd95625e487ecfea55764f0923ab9e4049357f2`; S
  `133,683 B / 2,310 lines / 280 functions`
  `23983760cb8d0a62682103e47b23ea23c1512ee468422cc8b476880c593122c2`;
  C1=C2=C3 `4,767,744 B`
  `9f7cade3f7e77cdfb2f9a9cd6f92a9a99434d8d19305f9f62872e93749e14c1f`.
  Guarded RSS: C0'->C1 cap 2560 MiB exit 0 peak 2,117,763,072 B / 8.27 s
  free 41->36%; C1->C2 cap 3072 MiB exit 0 1,239,482,368 B / 3.68 s
  free 37->43%; C2->C3 cap 3072 MiB exit 0 1,239,547,904 B / 3.41 s
  free 44->42%; swap 2248.00 MB unchanged, watchdog not triggered. Tier A0
  audit C1/C2/C3 ok (0 findings/errors, dylibs [], undefined [], codesign pass,
  tamper -9). Real `option-a` chain PASS with checked-in
  `chain-fixtures-s32.json`: 10 fixtures x C0'/C1/C2/C3 = 40 fixture stage
  runs, 40 app audits ok, 83 clean-env checks `all_path_isolated`, 0 errors,
  34.75 s, free 38->39%. S2-S8/S11/S30/S31/S32 green
  (5/17/23/16/18/21/20/14/13/34/16). Evidence:
  `OPTION-A-S32-GUARDED-RESULTS.json`.
- **Limits.** ABI slice only: the rich `selfhost/compiler.themis` is still not
  compiled (860 `fn` declarations > `maxf` 280; no `themis_main`/export
  output path; per-function slot limits; unsupported constructs remain
  S33+). S32 does not scale geometry. C0'->C1 RSS 2.118 GB vs 2560 MiB cap
  (still tight; S30 observed a sampler-missed 2.755 GB peak); fallback mmaps
  not reclaimed; narrow record/`byte_text` and `rt_alloc` inline mmap
  unchecked; R7/R8 pending; `release_evidence=false`; S28 audits remain
  `7433c64f`/`60f0727a`.

## S33a: derived wide geometry + 280/512 tiers, fail closed >512 (candidate; not release evidence)

- **Scope and result.** Safe restart after the S33 large-target memory
  incident (S33 WIP reverted; baseline `ca5af07f` with S32 code at `56e3b8d5`).
  Only the derived wide-image geometry and the 280/512 tiers are implemented;
  the 513-900 tier, 900 headroom and the S33 rich-compiler work are not. S is
  still **280 functions** (no new functions; only locals/expressions changed
  in `emit_image_wide` and `g_compile_source`). The 280 tier reproduces the
  old exact geometry; the 281..512 wide tier emits 8,601,600 B targets; >512
  functions fail closed with exit 1 and no artifact. No probe or target with
  more than 512 functions is compiled or run.
- **Derived geometry.** `emit_image_wide` derives
  `text_size = round_up_64KiB(1024 + code_size + 65536)`,
  `pages = text_size/4096`, `cdlen = 99 + pages*32`,
  `sblen = 20 + cdlen`, `sig_size = round_up_16KiB(sblen)` and uses them for
  `__TEXT`, `__LINKEDIT`, `LC_CODE_SIGNATURE`, the head and its padding,
  `g_pages`, CD, SB, signature and the final asserts (`pool_len <= 65536`,
  `text_len(cd) == cdlen`, `text_len(sb) == sblen`,
  `text_len(head) == text_size`, `text_len(sig) == sig_size`). The old
  hardcoded wide image constants are gone. 280 tier (`code_size =
  4,589,584`): `__TEXT` 4,718,592, pages 1,152, CD 36,963, SB 36,983, sig
  49,152, target 4,767,744. 281..512 tier (`code_size = 8,390,672`):
  `__TEXT` 8,519,680, pages 2,080, CD 66,659, SB 66,679, sig 81,920, target
  **8,601,600**; 300/400/450/500/512 probes all emit that same size because
  `g_attach_helper` pads the function area to `hbase`.
- **Tiering.** Narrow/big mode and `widestride = ext and ft.count > 250` are
  unchanged. On the wide path, `tier512 = widestride and ft.count > 280`:
  <=280 -> `maxf` 280 / `hbase` 4,587,536 / stride 16 KiB; 281..512 ->
  `maxf` 512 / `hbase` 8,388,624 (`16 + 512*16384`) / stride 16 KiB; >512
  fails `ft.count le maxf` before codegen. Non-ext sources stay in big mode
  (`maxf` 478): a non-ext 281..478 source still compiles in big mode,
  non-ext 479..512 fails closed in big mode, and >512 fails closed in every
  mode.
- **Probes/runner.** `run_option_a_s33_test.py` generates 300/400/450/500/512
  function probes (four `rt_*` stubs + dummy functions + a `themis_main` that
  calls the two highest-numbered dummy functions, `rt_argc(0)` and
  `rt_write(1,"s33")`, returning 42). Each is compiled twice by C1 under a
  3072 MiB cap (byte-deterministic), audited (codesign strict, tamper -9, no
  dylibs/undefined/tool strings, 8,519,680/81,920/2,080 geometry, source scan
  0) and run standalone in a clean environment (exit 42, stdout `s33`).
  Negatives 513 and 600 must exit 1 with no artifact. Result **9/9**
  (`OPTION-A-S33-RESULTS.json`). Probe SHA-256: 300
  `21180891c308aa26...`, 400 `60cfdf380636193e...`, 450
  `ea37467f542ac9c2...`, 500 `452a36b2e089bc04...`, 512
  `4822610baa36f6b9...` (full hashes in the JSON). First-compile RSS/wall:
  300 2,014,412,800 B / 2.25 s; 400 2,075,131,904 B / 2.967 s; 450
  2,107,850,752 B / 3.317 s; 500 2,141,700,096 B / 3.819 s; 512
  2,149,892,096 B / 3.885 s. Host during probes: free 58-63%, swap 1550.06 MB
  unchanged, load1 3.0-3.8; suite wall 36.41 s. Negatives: 32 KB RSS,
  27/32 ms. `--preflight-only` tested: passes at 62% free and refuses with
  exit 2 when forced thresholds are violated.
- **Memory protocol (incident lessons).** S33 ran 300..900-function /
  15 MB targets; the host hit an out-of-memory alert (DSH showed 159 GB
  transiently; load 75+; swap 3.29/3 GB; some C1 runs SIGKILL/SIGSEGV at
  1.7-2 GB) and the WIP was reverted. S33a is serial, one heavy compile at a
  time, no background jobs. Before EVERY heavy compile the host preflight
  requires `memory_pressure` free% >= 50, swap used <= 2.2 GB and load
  average (1 min) <= 6.0; otherwise the runner refuses and exits 2 without
  invoking the compiler (observed once: refusal at free 49%; resumed only in
  a free=58% window). Free%, swap, load, child RSS and wall time are measured
  before/after each heavy compile through `themis-run --memory-metric rss
  --resource-report`. Caps: C0'->C1 2560 MiB; C1->probes/C1->C2/C2->C3
  3072 MiB. Stop immediately (no retry) on child SIGKILL/SIGSEGV,
  watchdog/cap kill, free% < 35, or swap used > 2.4 GB.
- **Guarded fixed point and chain.** `run_option_a_s33_guarded.py`
  (`OPTION-A-S33-GUARDED-RESULTS.json`): C0'->C1 cap 2560 MiB exit 0, observed
  peak **2,701,344,768 B / 7.772 s**, free 58->52%, swap 1550.06 MB
  unchanged, watchdog not triggered; a prior validation build of the same C1
  measured **1,847,853,056 B / 8.46 s**. The 2.70 GB peak is ~16.2 MiB above
  the nominal 2560 MiB cap without a watchdog kill (sampler race, same class
  as S30's 2.755 GB); flagged near/above-cap per owner directive, with no
  further heavy runs after the evidence run. C1->C2 **1,222,148,096 B /
  3.256 s**, free 52->52%; C2->C3 **1,235,189,760 B / 3.256 s**, free 52->52%;
  swap unchanged, watchdog not triggered. C1 = C2 = C3 = **4,767,744 B**,
  SHA-256 `0fecf397ca77b943ff9507dd12bdbed8f4428c1ab40d3e9c61e897e28961cc7e`.
  Tier A0 audit C1/C2/C3: overall ok, 0 source findings, each ok with 0
  errors, codesign pass, tamper -9, dylibs [], undefined [], artifact string
  findings []; 280 geometry (`__TEXT` 4,718,592, `__text` 4,589,584,
  `__LINKEDIT` 49,152, 1,152 pages, codeLimit 4,718,592) verified. Real
  `option-a` chain with `chain-fixtures-s32.json` and guarded C1/C2/C3 as
  `--c1/--c2/--c3` expected hashes: **RESULT: PASS**, `CHAIN: complete=True
  fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False,
  release_evidence=False)`, 40 fixture stage runs, 40 app audits ok, 83
  clean-env checks `all_path_isolated`, hashes match, 34.43 s, free 52->52%,
  swap unchanged. The chain internally recompiles C0'->C1/C1->C2/C2->C3
  without per-compile caps; outer `/usr/bin/time -l` max RSS across the
  guarded script was 3,067,166,720 B (attribution to the chain's internal
  C0'->C1 not captured) - residual S33b item.
- **Other validation.** C0' rebuild: `1,362,896 B`, SHA-256
  `3f0928bd0f045ab5d041e79c01ae893d75bf1c76c2b63aa772b625fca5768f02`
  (3.34 s, 239 MB RSS). S32 runner **16/16** and S31 runner **34/34** with
  the new C0': existing pins byte-identical (ret42 `d1ef766a...`, hello_write
  `0b9da892...`, argv_fs `695a235c...`, text_concat `23c75066...`,
  call_record_arg `60fc232b...`, string_escapes `948db529...`,
  backslash_literal `4f4e1685...`, unicode_escapes `feca7e5f...`, args8
  `cd2cf1bb...`, args9 `2d8f3d86...`, args12 `55051662...`). Host preflight
  checked before both runners (free 56-59%, swap 1550-1606 MB, load1 3.6-4.1;
  runner max RSS 1.57 GB for S32 and 1.25 GB for S31). Full S2-S8/S11 suite
  loop deliberately skipped this slice for host safety (last green at S32:
  5/17/23/16/18/21/20/14).
- **Pins.** C0' `1,362,896 B`
  `3f0928bd0f045ab5d041e79c01ae893d75bf1c76c2b63aa772b625fca5768f02`; S
  `134,789 B / 2,325 lines / 280 functions`
  `ff81eea0157213be50dea3ca4c9c50c1b0bf7c15df5fb475d334098c04d22771`; C1 =
  C2 = C3 `4,767,744 B`
  `0fecf397ca77b943ff9507dd12bdbed8f4428c1ab40d3e9c61e897e28961cc7e`.
- **Limits / S33b remaining.** Geometry/tier slice only. 513-900 tier (target
  ~15 MB at stride 16 KiB with 900 headroom) is **not implemented**; the
  rich `selfhost/compiler.themis` is not compiled; S33's 513+ SIGKILL/SIGSEGV
  crashes (1.7-2 GB) are unresolved (candidates: tier/geometry selection or
  deep per-line recursion) and must not be re-probed until investigated.
  Memory headroom is the gating work before 900: C0'->C1 near/above cap
  (2.70 GB observed), unguarded chain internal compiles (3.067 GB outer max
  RSS), seed page-granular allocator + O(n^2) code/image accumulation, 2 GB
  bump heap, unreclaimed fallback mmaps, whole-target image in memory. R7
  external sign-off and R8 clean-VM closure remain pending;
  `release_evidence=false`; candidate/experimental subset only; S28 audits
  remain `7433c64f`/`60f0727a`.

## S33b: 513..640 wide tier, 4 GiB 280-tier reserve, root cause and 641-900 plan (candidate; not release evidence)

- **Scope.** Safe continuation after S33a and the S33 incident. S33b implements
  **only** the 513..640 wide tier; no 641-900 tier is implemented and no >640
  target is compiled or run (the only >640 invocation is the 641-function
  count-guard negative: exit 1, no artifact, 32,768 B RSS, 0.027 s). S stays
  at 280 functions; only locals/expressions in existing functions changed
  (`g_compile_source` 640 tier; `g_fn_finish` 4 GiB reserve for the 280-tier
  wide target).
- **Tier/geometry.** `tier640 = widestride and ft.count > 512` selects `maxf`
  640 / `hbase` 16 + 640*16384 = 10,485,776 / stride 16 KiB. `emit_image_wide`
  needed no new constants: `code_size` 10,487,824 -> `__TEXT` 10,616,832,
  2,592 pages, CD 83,043, SB 83,063, sig 98,304, target **10,715,136 B**,
  `__LINKEDIT` vmaddr 4,305,584,128 / fileoff 10,616,832. Encoding ranges
  (ADRP +/-4 GiB, BL +/-128 MiB, CBZ +/-1 MiB), frame offsets, pool cap 65,536
  and CodeDirectory fields (2,592 slots, codeLimit/dataoff 10,616,832,
  datasize 98,304) all fit; the only fixed cap between 512 and 640 is `maxf`.
  Tier A0 audit of 640 targets was clean (codesign strict pass, tamper -9, no
  dylibs/undefined/tool strings, geometry verified, own hashes valid).
- **Stack static check.** Tier A0 targets use the default 8 MiB main-thread
  stack (`LC_MAIN` stacksize 0). Measured C1 frame sizes: `g_prescan` 208 B,
  `g_prescan_line` 288 B, `g_prescan_hdr` 384 B, `g_prescan_add` 512 B,
  `g_emit_chunk` 1,104 B, `g_emit_balanced` 592 B, `g_emit_fn` 496 B,
  `g_fn_lines` 1,040 B, `g_hdr` 1,424 B, `g_pages` 256 B, `sha_blocks` 256 B,
  `sha_block` 288 B, `sha_block_step` 832 B, `zpad` 256 B. `g_prescan` costs
  ~2,384 B per synthetic function (~1.51 MiB at 640); `g_emit_chunk` scans
  from line 0 per 16-function leaf (~1,927 lines x 1,104 B = ~2.13 MiB at
  640); `g_pages` recurses 2,592 deep x 256 B = ~0.66 MiB. Peak target stack
  at 640 is ~2.2-2.3 MiB, far below 8 MiB (would approach it around 3,500+
  functions); the per-line/per-page recursion is scalability debt, not the
  513 failure.
- **Root cause (reproduced).** The S33a C1 `ad335ab0...` (2 GiB wide bump
  reserve) compiling the 513-function probe under 3072 MiB triggered the RSS
  watchdog: `RES-E-MEMORY-QUOTA`, observed 3,650,371,584 B at 4.047 s, child
  peak 3,651,125,248 B, signal 15; free 62->62%, swap 1542.06 MB unchanged
  (`OPTION-A-S33B-513-WATCHDOG-RESOURCES.json`). The 512 baseline with the
  same C1 completed at 2,149,892,096 B = 2 GiB bump (2,147,483,648 B) + only
  2.4 MB fallback. Page hashing allocates `sha_ring` (128 B) + `sha_state`
  (64 B) records per SHA step plus `sha_zero_ring` (128 B) and `sha_finish`
  (64 B) per block, never freed: 4,096 steps x 192 B + 64 x 192 B = 798,720 B
  plus pad (~12.5 KB) ~ 0.81 MB per 4 KiB page. 2,080 pages ~1.66 GB; 2,592
  pages ~2.07 GB. At 513 the 2 GiB bump is exhausted during hashing; the
  `ablock` fallback mmaps each 192-byte record (one 16 KiB arm64 page becomes
  resident per touched record), so RSS jumps ~32 KiB per SHA step; the
  watchdog saw 3.65 GB and killed it. **Fix:** 4 GiB wide bump reserve
  (`movz x1,#1,lsl#32`, `0xD2C00021`) for the 280-tier wide target
  (C1/C2/C3); 512/640-tier targets keep 2 GiB, so S33a's 300..512 pins are
  byte-identical. The initw sequence stays 15 instructions (60 B), `b0`
  unchanged. With the 4 GiB C1, 513 compiled at 2,511,683,584 / 2,629,730,304 B
  and the suite peaked at 2,692,481,024 B, below 3072 MiB. The fix removes the
  mmap cliff; it does not reduce the ~0.81 MB/page garbage.
- **S33 evidence reinterpretation.** The S33 WIP was reverted; its
  `C1 540/550/560 SIGSEGV at 7-31 MB` and `C1 575/600/900 SIGSEGV at 32 KB/24
  ms` entries cannot be re-derived. Current S33a count-guard exits occur at
  32,768 B / 22-32 ms (the same 32 KB / ~24 ms signature), so some may have
  been early fail-closed exits; the reproducible 513+ failure with the
  reconstructed 640 tier is the memory cliff above. No stack/branch/ADRP/
  codesign-page bug was found at 513..640. The unreconstructed 900 geometry
  would drive SHA garbage to ~2.95 GB and total allocations to ~3.8-3.9 GB,
  consistent with the S33 host OOM/SIGKILL at 1.7-2 GB.
- **Probes (`run_option_a_s33b_test.py`, `OPTION-A-S33B-RESULTS.json`) 9/9.**
  513/540/560/576/600/640 each compiled twice by the guarded C1 under
  3072 MiB, deterministic **10,715,136 B**, Tier A0 audit clean, standalone
  exit 42 / stdout `s33`; 641 negative exit 1 / no artifact. First-compile
  RSS/wall: 2,511,683,584 B / 4.343 s; 2,631,892,992 B / 6.812 s;
  2,642,149,376 B / 7.645 s; 2,652,012,544 B / 7.825 s; 2,667,216,896 B /
  8.374 s; 2,692,481,024 B / 9.229 s. Host free 55-58%, swap 1534.06 MB
  unchanged, load1 3.1-3.4, available 5.6-5.8 GB; 93.57 s wall. Pins: 513
  `52d30b731ee15e165241c435865bee38dd7d769a4b36ca2ed954b409c739c9e9`; 540
  `4c4575c5197184405ffb43411067af4c95ea2dfa2f8ef44f3298246b5e72bf9c`; 560
  `f0583cf1ec3c677f773394b8e2eb2cb8bf68b469f7fadac093928f80b6402cff`; 576
  `fe0e28a1de963ffb2d3af3e6b6bb7dd8084d4226d983970365e15824361e780c`; 600
  `f29a9a191dc2e3346726f57a10045843e090f7a53fd1f998b8098bf5d48a1fa3`; 640
  `b4bbc1fcfe1a371b10be0cfacf32ce9aea62ab72ed5333cd55ab9e1ed39093d0`.
- **S33a revalidation (`run_option_a_s33_test.py`, `OPTION-A-S33B-S33-REVALIDATION.json`) 8/8.**
  300/400/450/500/512 targets are exactly the S33a pins and 8,601,600 B
  (RSS 2,014,412,800 / 2,064,973,824 / 2,107,850,752 / 2,141,716,480 /
  2,142,437,376 B; walls 2.202 / 2.995 / 3.415 / 3.853 / 3.943 s), audits
  clean, exit 42 / stdout `s33`; negative 641 exit 1, 32,768 B RSS, 33 ms;
  host free 58->58%, swap 1534.06 MB unchanged, load1 3.11; 36.61 s. S33a's
  historical `OPTION-A-S33-RESULTS.json` is untouched.
- **Guarded fixed point, audit, chain (`run_option_a_s33b_guarded.py`,
  `OPTION-A-S33B-GUARDED-RESULTS.json`).** C0' rebuilt `d496818b...` (2.89 s,
  243 MB RSS); one guarded C0'->C1 at 3072 MiB: exit 0, child peak
  **2,620,833,792 B / 8.586 s**, free 61->57%, swap 1534.06 MB unchanged,
  watchdog not triggered. Earlier pre-fix C0'->C1 at the same cap:
  **3,465,592,832 B / 8.13 s** (above nominal cap, watchdog missed; free
  64->60%, swap 1542.06 MB unchanged; `OPTION-A-S33B-C0PREFIX-RESOURCES.json`);
  the C0' seed's ~38.2 GB stage0 footprint makes its resident peak
  reclaim-dependent, so 3072 MiB is not a guaranteed bound on C0'->C1; both
  runs exited 0 and no retry was made. C1->C2 **1,235,484,672 B / 3.341 s**,
  free 57->57%; C2->C3 **1,223,540,736 B / 3.403 s**, free 57->57%; swap
  unchanged. C1 = C2 = C3 = **4,767,744 B** `f1260e4f...`; Tier A0 audits of
  C1/C2/C3 ok (0 source findings, codesign pass, tamper -9, 280 geometry
  `__TEXT` 4,718,592 / `__text` 4,589,584 / `__LINKEDIT` vmaddr 4,299,685,888
  / fileoff 4,718,592 / 49,152 / 1,152 pages). Real `option-a` chain with
  `chain-fixtures-s32.json`: **PASS**, `complete=True fixed_point=True`,
  `option-a-candidate-chain` (mock=False, release_evidence=False), 40 fixture
  stage runs, 40 app audits, 83 clean-env checks `all_path_isolated`, hashes
  match guarded, 42.49 s, free 57->57%, swap unchanged; outer max RSS across
  the guard incl. the chain's unguarded internal compiles 2,895,396,864 B.
- **Other validation.** C0' rebuild `1,362,896 B` `d496818b...`; S32 runner
  **16/16** (9.45 s, 1.57 GB max RSS) and S31 runner **34/34** (8.85 s, 1.25
  GB) with the new C0': all existing fixture pins byte-identical. S30 runner
  updated for the 4 GiB wide reserve (`HEAP_MOVZ`/`INITW_PREFIX` `0xD2C00021`;
  wide heap-size immediates still patched to 16 B) and re-ran **13/13**
  (`OPTION-A-S33B-S30-REVALIDATION.json`; 17.01 s; outer max RSS
  3,703,177,216 B across three unguarded C0' wide-probe compiles; host free
  63->59%, swap unchanged). The wide probe base target hashes changed with the
  4 GiB reserve (record `6a42c2be...`, byte_text `db3a0f07...`, concat
  `5a97aef7...`); unpatched exits remain 77/77/2 and the 16-byte-heap variants
  77/77/2 (forced-failure variants exit 1). Full S2-S8/S11 loop skipped for
  host safety (last green at S32: 5/17/23/16/18/21/20/14). The `themis-run`
  release binary was rebuilt from the checked-in runner source to include
  `--memory-preflight` (the prebuilt binary predated `17f29734` and returned
  `RES-E-USAGE`); no runner source change in this slice.
- **Pins.** C0' `1,362,896 B`
  `d496818be262b4fe05e821791052455d942243d15046eb903456925b132dd1d1`; S
  `135,762 B / 2,338 lines / 280 functions`
  `fcc619676078cd70e641d4b720511f003c2c578ea6a43f9e49997b1cfcd28199`; C1 = C2
  = C3 `4,767,744 B`
  `f1260e4fb8e0abd030dfac6baaadc136b29dbb2542c40b35e6b7a8d128527538`;
  640-tier target `10,715,136 B` (`__TEXT` 10,616,832 / 2,592 pages / CD
  83,043 / SB 83,063 / sig 98,304).
- **Remaining / 641-900 plan (not implemented, not probed).** 900 geometry:
  maxf 900 / hbase 14,745,616 / code_size 14,747,664 -> `__TEXT` 14,876,672 /
  3,632 pages / CD 116,323 / SB 116,343 / sig 131,072 / target 15,007,744 B /
  `__LINKEDIT` vmaddr 4,309,843,968. SHA garbage at 3,632 pages ~2.95 GB plus
  ~0.8-0.9 GB function/image => ~3.8-3.9 GB, above 3072 MiB and at/above the
  4 GiB bump. Before any 900 probe: (1) make SHA temporaries allocation-free
  or reuse scratch ring/state per block, or add stack/scratch allocation;
  (2) reduce O(n^2)/whole-image-in-memory accumulation and stream or reuse
  buffers; (3) then choose a larger tested budget (e.g. 4096 MiB) with the
  same serial preflight/measurement protocol and probe 641/700/800/900 only
  after those changes; (4) never use C0' (stage0, ~38.2 GB footprint,
  variable 2.62-3.46 GB RSS at S compile) for 900-function probes.
  >640 remains fail-closed (641 tested; count arithmetic covers the rest).
  Rich `selfhost/compiler.themis` still not compiled; R7/R8 pending;
  `release_evidence=false`; candidate/experimental subset only; S28 audits
  remain `7433c64f`/`60f0727a`; no 0.9.0 release docs rewritten.

## S34: SHA-256 page-hashing garbage reduction + seed bump allocator (candidate; not release evidence)

- **Scope.** Memory-only slice after S33b; no tier/geometry/ABI change, no new
  functions, S stays at 280. Only the existing SHA-256 functions/callers in
  `../option_a/compiler.themis` and the C0'-only seed allocator in
  `../option_a/seed_runtime.s` changed. No 641-900 tier is implemented and no
  >640 target is compiled or run (only the 641 count-guard negative).
- **SHA change.** `sha_block_step` does 8 rounds per call with a direct
  sliding-window message schedule computed from the incoming ring, scalar
  `a..h` state parameters (12-parameter ABI; `tp = pos*64 + t`, `text` in x11)
  and fresh per-round locals; one `sha_ring` record per 8 rounds and one
  `sha_state` from `sha_finish` per block; `sha_blocks` threads one zero-ring
  seed. `sha_next_w` stays in the 280-function source but is no longer called.
  SHA record garbage: 811,200 -> **70,720 B/page** (65 blocks x (8 x 128 + 64)
  vs 65 x (64 x 192 + 192)); 11.47x. `g_pages` hash-string accumulation is
  unchanged (~107 MB at 640, ~211 MB at 900).
- **Seed allocator.** Old C0' `_themis_rt_alloc` = one 4 KiB `mmap` per
  allocation (16 KiB arm64 page each): C0' compiling S made 2,362,632
  allocations requesting 230,962,809 B, a 38.8 GB footprint and a 2.6-3.5 GB
  resident peak (measured 3,173,400,576 B clean, 3,478,323,200 B
  instrumented; an instrumented C0' 280-probe compile hit 3,532,931,072 B,
  311,705,600 B above the nominal 3072 MiB cap - flagged, not retried). New:
  lazy 4 GiB bump reserve, 16-byte alignment, page-rounded mmap fallback when
  exhausted; never-freed/fresh-zeroed semantics unchanged. New C0' produces
  the identical C1 (`ed320c42...`).
- **Fixed point/audit/chain (`run_option_a_s34_guarded.py`,
  `OPTION-A-S34-GUARDED-RESULTS.json`).** C0' `1,412,512 B` `4db9c7ee...`
  (rebuild 2.81 s / 243 MB); C0'->C1 exit 0 **254,328,832 B / 4.010 s**
  (footprint 253,100,512 B), free 62->62%, swap 1526.06 MB unchanged; C1/C2/C3
  Tier A0 audits ok (0 source findings, codesign pass, tamper -9, 280-tier
  geometry); C1->C2 **359,038,976 B / 3.105 s**; C2->C3 **359,186,432 B /
  3.133 s**; C1 = C2 = C3 = `ed320c42...`; real `option-a` chain PASS
  (40 stage runs / 40 app audits / 83 clean-env checks, hashes match, 34.04 s;
  standalone `/usr/bin/time -l` 25.27 s, outer max RSS 385,794,048 B; S33b
  outer was 2,895,396,864 B / 42.49 s).
- **Probes (`run_option_a_s34_test.py`, `OPTION-A-S34-RESULTS.json`) 6/6.**
  280/512/640 each compiled twice by C1 under 3072 MiB, deterministic:
  280 **4,767,744 B** `a2c4f0b3...`, RSS 303,448,064 / 276,807,680 B, wall
  1.306 / 1.286 s; 512 **8,601,600 B** `4822610b...`, RSS 531,742,720 /
  609,943,552 B, wall 3.479 / 3.391 s (S33b 2,142,437,376 B / 3.943 s); 640
  **10,715,136 B** `b4bbc1fc...`, RSS 761,004,032 / 773,455,872 B, wall 8.625
  / 8.637 s (S33b 2,692,481,024 B / 9.229 s); all Tier A0 audit clean, run
  exit 42 / stdout `s33`; negative 641 exit 1 / no artifact / 32,768 B /
  0.024 s. Host 62->62%, swap unchanged, load 3.70->3.14.
- **Existing pins/codegen unchanged.** S32 runner **16/16** (7.52 s; outer max
  RSS 243,744,768 B = C0' build), S31 runner **34/34** (6.77 s; 243,548,160 B);
  S33a 300..512 revalidated **8/8** (`OPTION-A-S34-S33-REVALIDATION.json`;
  RSS 448-559 MB); S33b 513..640 revalidated **9/9**
  (`OPTION-A-S34-S33B-REVALIDATION.json`; RSS 691-773 MB; pins asserted by
  the updated S33b runner). S30 not re-run: `g_fn_finish`/4 GiB reserve
  unchanged, so S30 wide-probe pins `6a42c2be...`/`db3a0f07...`/`5a97aef7...`
  are untouched. Full S2-S8/S11 loop skipped for host safety (last green at
  S32: 5/17/23/16/18/21/20/14).
- **Pins.** S `140,319 B / 2,436 lines / 280 functions`
  `67584cda...`; C0' `1,412,512 B` `4db9c7ee...`; C1 = C2 = C3 `4,767,744 B`
  `ed320c42...`; 280 probe `4,767,744 B` `a2c4f0b3...`.
- **Remaining / 641-900 plan (not implemented, not probed).** Estimated 900
  compile: SHA ~257 MB + `g_pages` hash concat ~211 MB + codegen/emission
  ~0.6-0.7 GB = **~1.0-1.25 GB**, under the 2 GiB bump reserve of a 641-900
  target and a 2048 MiB cap; no watchdog-ceiling change needed. Next:
  implement `tier900` (maxf 900, hbase 14,745,616; target 15,007,744 B, 3,632
  pages) with fail-closed >900, boundary negative 901, and probe 641/700/
  800/900 twice under `themis-run --memory-preflight refuse --memory-metric
  rss --memory-limit 2048MiB` (or 3072 MiB) with the same host preflight;
  only if 900 approaches 3072 MiB, reduce `g_pages` O(n^2) hash accumulation
  and whole-image copies before any watchdog/policy change. Never use C0'
  for 900-function probes. Rich `selfhost/compiler.themis` still not compiled
  (858 `fn` > 640); R7/R8 pending; `release_evidence=false`;
  candidate/experimental subset only; S28 audits remain `7433c64f`/
  `60f0727a`; no 0.9.0 release docs rewritten.

## S35: 641..900 wide tier + g_find_text stack fix (candidate; not release evidence)

- **Goal and scope.** Safe continuation after S34 (`a2f100a2`): implement the
  **641..900 function wide tier** for the rich `selfhost/compiler.themis` scale
  (860 `fn` declarations) and make the full-source `g_find_text` scan
  stack-safe for record-less sources. S stays at 280 functions; only locals in
  the existing `g_compile_source` and the existing `g_find_text` changed. No
  new function, ABI, geometry constant, reserve change or language change.
- **Tier/geometry.** `g_compile_source` adds `tier900 = widestride and
  ft.count > 640`: 641..900 wide sources use maxf 900, hbase 16 + 900*16384 =
  14,745,616, stride 16 KiB; >900 fails `ft.count le maxf` before codegen
  (exit 1, no artifact). `emit_image_wide` needs no new constants:
  `code_size` 14,747,664 (`hbase + 2048`) -> `__TEXT` 14,876,672, 3,632 pages,
  CD 116,323, SB 116,343, sig 131,072, `__LINKEDIT` vmaddr 4,309,843,968 /
  fileoff 14,876,672, `__text` 14,747,664, target **15,007,744 B**. The
  `g_fn_finish` reserve is unchanged (4 GiB for helper 4,587,536 only; 2 GiB
  for 512/640/900-tier targets); <=640 targets/pins are byte-identical.
- **Stack fix and the 700 crash.** The first S35 source (tier only; S 140,741
  B / sha `7a2a3a3a...`, C0' `91cd22a2...`, C1 `1814bfd8...`) compiled 641 at
  15,007,744 B / pin `88b71f8b...` / 982,122,496 B / 8.997 s; the 700 probe
  (37,689 B source) then crashed: child signal 11 (SIGSEGV), 21.5 ms, sampled
  RSS 32,768 B, no artifact, watchdog not triggered, no retry. The macOS crash
  report `C1.macho-2027-01-02-190111.ips` is an EXC_BAD_ACCESS
  KERN_PROTECTION_FAILURE at a stack address ("Could not determine thread
  index for stack guard region") with frames `g_eq_range` <- `g_find_text` <-
  `g_compile_source` <- `driver_main` <- `themis_main` - a stack guard page
  hit. Cause: `hasrec` calls `g_find_text(src, "record ", 0)` over the whole
  source when there is no record declaration (probes have none), and
  `g_find_text` recursed one byte position per call; 641's 34,562 B (~34.6K
  frames x ~224 B ~ 7.7 MB) fit the 8 MiB stack, 700's 37,689 B (~8.4 MB) did
  not. This is a pre-existing recursive-scanner limit, not the tier selection
  and not memory pressure. Fix: `g_find_text` tests 8 starting positions per
  call then recurses at `i add 8` (same first-match/`-1` result; ~6.2K frames
  / ~1.6 MB for a 49.6 KB 900-function probe). The fixed C1 reproduces 641's
  `88b71f8b...` pin byte-identically. New pins: S `141,966 B / 2,448 lines /
  280 functions` `bc5f61b6...`; C0' `1,429,024 B` `67fe8fc7...`; C1 = C2 = C3
  `4,767,744 B` `9986f240...`.
- **Probes (`run_option_a_s35_test.py`, `OPTION-A-S35-RESULTS.json`,
  `OPTION-A-S35-PIN-DISCOVERY.json`) 8/8.** 641/700/800/860/900 functions,
  each compiled twice by C1 under `themis-run --memory-preflight refuse
  --memory-metric rss --memory-limit 2048MiB --resource-report` with host
  preflight free >= 55%, swap <= 2000 MB, load1 <= 4, available >= limit +
  max(512 MiB, limit/4); stop rules as S34. All deterministic **15,007,744
  B**, Tier A0 audit clean (codesign strict pass, tamper -9, no
  dylibs/undefined/tool strings, 0 source findings, 900-tier geometry
  verified, own hashes valid), clean-env exit 42 / stdout `s33`. Pins and
  first/second RSS/wall: 641 `88b71f8b...`, 1,001,488,384 / 991,641,600 B,
  7.278 / 7.400 s; 700 `81cdd893...`, 1,008,517,120 / 1,038,385,152 B, 8.588
  / 8.834 s; 800 `efa176fb...`, 1,102,856,192 / 1,106,018,304 B, 10.895 /
  10.753 s; 860 `39f5c580...`, 1,142,325,248 / 1,147,944,960 B, 12.023 /
  12.184 s; 900 `6a1383ed...`, 1,142,833,152 / 1,176,354,816 B, 13.119 /
  13.002 s. The peak 1,176,354,816 B is 53.22% of the 2048 MiB cap and inside
  the 2 GiB target reserve; it matches S34's ~1.0-1.25 GB estimate, so no
  watchdog/cap change and no `g_pages`/image-copy reduction was needed. Host
  free 64-65%, swap 1510.06 MB unchanged, load1 2.4-3.6. Negative 901: exit 1,
  no artifact, 32,768 B RSS, 0.023-0.031 s. The pin-discovery pass (one guarded
  compile per probe, not evidence) recorded the pins; the pre-fix discovery
  (C1 `1814bfd8...`) got only 641 and the 700 SIGSEGV and is recorded in the
  guarded JSON under `pre_fix_diagnostics`.
- **Guarded fixed point/audit/chain (`run_option_a_s35_guarded.py`,
  `OPTION-A-S35-GUARDED-RESULTS.json`).** C0' rebuilt `67fe8fc7...`
  (1,429,024 B). C0'->C1 at 3072 MiB: exit 0, **259,391,488 B / 3.715 s**
  (footprint 258,146,784 B), free 65->65%, swap 1510.06 MB unchanged. Tier A0
  audits C1/C2/C3 ok (0 source findings, 280-tier geometry). C1->C2
  **358,531,072 B / 2.537 s**; C2->C3 **385,679,360 B / 2.612 s**; C1 = C2 =
  C3 `9986f240...`. Real `option-a` chain with `chain-fixtures-s32.json`:
  **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE:
  option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture
  stage runs, 40 app audits, 83 clean-env checks `all_path_isolated`,
  `forbidden_tools_resolvable: false`, hashes match guarded, **25.84 s**, free
  65->65%, swap unchanged.
- **Revalidation.** S32 **16/16** (`OPTION-A-S35-S32-REVALIDATION.json`),
  S31 **34/34** (`OPTION-A-S35-S31-REVALIDATION.json`), S33 **8/8**
  (`OPTION-A-S35-S33-REVALIDATION.json`; 300..512 pins `21180891...`/
  `60cfdf38...`/`ea37467f...`/`452a36b2...`/`4822610b...`, RSS 397-600 MB,
  walls 1.627-2.985 s), S33b **9/9** (`OPTION-A-S35-S33B-REVALIDATION.json`;
  513..640 pins `52d30b73...`/`4c4575c5...`/`f0583cf1...`/`fe0e28a1...`/
  `f29a9a19...`/`b4bbc1fc...`, RSS 683-746 MB, walls 3.300-7.106 s), S34
  **6/6** (`OPTION-A-S35-S34-REVALIDATION.json`; 280/512/640 pins
  `a2c4f0b3...`/`4822610b...`/`b4bbc1fc...`, RSS 275-729 MB, walls
  1.187-7.026 s). Negative 901 in every runner exits 1 with no artifact at
  32,768 B RSS / 23-31 ms. The S33/S33b/S34 runners' boundary negative moved
  from 641 to 901 because S35 implements 641..900; positive probes/pins are
  unchanged. Full S2-S8/S11 loop skipped for host safety (last green at S32:
  5/17/23/16/18/21/20/14).
- **Rich status and next steps.** `selfhost/compiler.themis` is still NOT
  compiled: it is now scale-capable (860 `fn` declarations fit the 641..900
  tier; the 860 probe matches that count), but it has no `themis_main`
  entry/export ABI (exports are `check_program`/`compile_program`), its output
  sinks are `rt_output_append_raw` stubs, some rich functions may exceed the
  16 KiB per-function slot, and unsupported constructs/limit checks remain
  (plus `g_emit_chunk`'s per-leaf rescan and per-line recursion debt at 6,242
  rich lines). Next: entry/export ABI + output sink, then a guarded compile
  attempt of the rich compiler.
- **Pins.** S `141,966 B / 2,448 lines / 280 functions` `bc5f61b6...`; C0'
  `1,429,024 B` `67fe8fc7...`; C1 = C2 = C3 `4,767,744 B` `9986f240...`; 900
  tier target `15,007,744 B` (all 641..900 probes).
- **Limits.** Candidate/experimental subset only; `release_evidence=false`;
  R7/R8 pending; S28 audits remain `7433c64f`/`60f0727a`; no 0.9.0 release docs
  rewritten.


## S36: first rich compiler compile, generic stack fixes, wrapper, audit and smoke (candidate; not release evidence)

- **Scope.** Safe continuation after S35 (`31c22438`). Goal: first guarded
  compile of the rich `selfhost/compiler.themis` with C1. S36 achieved it and
  kept S at **280 functions** (existing bodies only) with all existing target
  pins byte-identical. S is `142,676 B / 2,461 lines / 280 functions`, SHA-256
  `872578d4b54e40c48762ce70e217f906b542af4b16ccab6239ba74066c9bcb6e`; C0'
  `1,429,024 B` `f7f8eb23944d6679fa4e106943deb85ed06e3485ecf9cbfe902d5e065ef5149a`;
  C1 = C2 = C3 `4,767,744 B`
  `047d5ee5eb3fa736f88f253b0b5cd4178ccce2903262bbffd65f43e8fd800a02`.
- **Assembler (`scripts/build_rich_option_a.py`).** Reads the unmodified rich
  source (`404,716 B / 6,242 lines / 860 declarations`, SHA-256 `145363b0...`,
  read-only) and inserts the generated wrapper before the final module `end`:
  assembled `406,594 B / 6,277 lines / 864 declarations`, SHA-256
  `eb2f8f32ffc6fd30b9adf31087171416d4661bc08e5695e2fc2a3060c53498e7`; wrapper
  4 functions / 1,878 B (`s36_pow2_step`, `s36_pow2_text`, `s36_text_from`,
  `themis_main`); references rt_argc 1 / rt_argv_into 4 / rt_read_file 1 /
  rt_write_file 1; calls `check_program(input, heap)`; no `compile_program`
  call. Default output is outside the repository (no generated 406 KB source
  committed).
- **First guarded attempt (S35 C1 `9986f240...`, 3072 MiB).** Exit 139 / child
  signal 11 (SIGSEGV), 1.092 s, 67,764,224 B RSS, no artifact, no compiler
  diagnostic (RES-E-APP-SIGNAL). Isolation: (A) two 400,836 B probes with
  `rt_*` at top vs end: top compiled (1,064,960 B, 0.252 s, 40,796,160 B),
  end SIGSEGV (0.074 s, 4,587,520 B) - the 8-position `g_find_text` batch
  needs ~50.8K frames (~13 MB) for the 406 KB source; (B) instrumented
  diagnostic compiler: with `rt_*` at the top, leaf [0,13) completed
  (`done_fn c3`, no `g_fn_finish` overflow) and the crash moved to
  `g_emit_chunk`'s skip walk over the remaining 6,277 lines (last header
  marker `ck_atom_callword`, rich line 4,609; `skip_entry` `ck_atom_panic10465`,
  fid 654; ~4,644 skipped lines at ~1.6 KB/frame plus nested `g_lookup` over
  the 17,285 B function table).
- **Generic fixes.** `g_find_line` (replaces dead `sha_next_w`) checks the
  whole-source `hasrt`/`hasrec`/`ext` flags line by line (equivalent for the
  newline-free patterns; depth = line count, ~6,300 x ~250 B).
  `g_emit_next_hdr` (replaces dead `g_emit_fn_at`) is a small-frame helper
  that advances over non-header lines to the next header; `g_emit_chunk`
  recurses once per header instead of once per skipped body line. Dead
  `g_emit_functions`/`g_emit_fn_line` are stubs. `g_find_text` (8-position
  batch), geometry tiers, `g_fn_finish` reserve, 12-register ABI and
  `g_decode` are unchanged. Residual debt: `g_scan_tables_line`/`g_prescan_line`
  survive ~7,500 lines (7,513 comment lines compile, 8,013 SIGSEGV at 0.027 s /
  32 KB before codegen), and per-line recursion remains for sources beyond
  that.
- **Rich compile result (`run_option_a_s36_guarded.py`,
  `OPTION-A-S36-GUARDED-RESULTS.json`).** C1 compiling the assembled source
  at 3072 MiB: **exit 0**, **25.907 s**, peak RSS **1,351,106,560 B**
  (footprint 1,291,764,936 B), target **15,007,744 B**, SHA-256
  `067db3191c81178870aa1eec8db3c165bdd0a6f3bbe8701c13d73aaed5f797c7`; host
  free 65->65%, swap 1494.06 MB unchanged, load1 3.21->3.19. Three runs
  produced the same bytes: 25.387 s / 1,306,165,248 B (candidate C1), 24.835 s
  / 1,351,106,560 B (real C1), 25.907 s / 1,351,106,560 B (guarded run). No
  rich function exceeded the 16 KiB per-function stride (a `g_fn_finish`
  overflow would have failed the compile; none occurred). Target geometry is
  the 641..900 tier: `__TEXT` 14,876,672, `__text` 14,747,664, 3,632 pages,
  CD 116,323, SB 116,343, sig 131,072, `__LINKEDIT` vmaddr 4,309,843,968 /
  fileoff 14,876,672.
- **Tier A0 audit of the rich target.** codesign strict pass, tamper-exec -9,
  `dylibs=[]`, `undefined_symbols=[]`, `artifact_string_findings=[]`, 0
  source findings, errors `[]`, 7 expected load commands, 900-tier geometry
  exact (`__TEXT`/`__text` 14,876,672/14,747,664, 3,632 slots, codeLimit=
  dataoff 14,876,672, datasize 131,072, `__LINKEDIT` 4,309,843,968 /
  14,876,672 / 131,072, own hashes valid).
- **Smoke (clean env, themis-run 2048 MiB).** Valid 73 B module: exit 0,
  0.131 s, RSS 720,896 B, writes exact 73 B
  `{"diagnostic_codes":[],"diagnostics":[],"ok":true,"schema_version":"1.2"}`
  (SHA-256 `586b38dc...`). Type-error module (`ret "not an int"` in an `Int`
  function): exit 0, 0.028 s, 32,768 B, writes 548 B JSON `ok:false` with
  `diagnostic_codes:["TYP-RETURN-MISMATCH"]` and one diagnostic
  (`line 3:9: TYP-RETURN-MISMATCH: expected Int, found Text`; SHA-256
  `c9f23997...`). CLI negatives: no args -> exit 1; missing input -> exit 1
  with no output. This exercises argv/source-read/`check_program`/allocation/
  `rt_write_file`; it is not TIR production.
- **Fixed point, chain, revalidation.** C1 = C2 = C3 `047d5ee5...`; Tier A0
  audits of C1/C2/C3 ok. C0'->C1 3.74-3.78 s / 258-261 MB; C1->C2 2.68-2.686 s
  / 346-349 MB; C2->C3 2.69-2.73 s / 346-375 MB. Real `option-a` chain PASS
  (`option-a-candidate-chain`, mock=False, release_evidence=False), 40
  fixture stage runs, 40 app audits, 83 clean-env checks, hashes match,
  24.64-26.66 s. Revalidation (`OPTION-A-S36-REVALIDATION.json`): S31 34/34,
  S32 16/16, S33a 8/8 (300..512 pins unchanged), S33b 9/9 (513..640 pins
  unchanged), S34 6/6 (280/512/640 pins unchanged), S35 8/8 (641/700/800/860/
  900 pins unchanged, all 15,007,744 B, compiled twice each); every negative
  901 exit 1, no artifact, 32,768 B RSS. The S35 guarded runner's baked pins
  hash the S35 source/C0'/C1 and remain historical for that slice.
- **Pins.** S `142,676 B / 2,461 lines / 280 functions` `872578d4...`; C0'
  `1,429,024 B` `f7f8eb23...`; C1 = C2 = C3 `4,767,744 B` `047d5ee5...`;
  assembled rich source `406,594 B` `eb2f8f32...`; rich target `15,007,744 B`
  `067db319...`; rich source unchanged `404,716 B` `145363b0...`.
- **Remaining / not claimed.** Rich `rt_output_open_path_raw`/
  `rt_output_append_raw`/`rt_output_close_raw` are local `ret 0` stubs, so
  `compile_program` writes no TIR and TIR production/equivalence is **not**
  claimed; real four-stream output contract/CLI and rename; export table/
  dispatch ABI (`themis_main` is a generated wrapper; rich exports stay
  internal); Option A full-V1 front end/imports/stdlib; self-contained
  TIR-to-native backend (the rich compiler emits TIR only; stage0/LLVM builds
  it); R7/R8 pending; S28 audits remain `7433c64f`/`60f0727a`; no 0.9.0
  release docs or gap doc rewritten; `release_evidence=false`.


## S37: self-contained rt_output_* runtime sinks, rich compile_program TIR path, TIR parity (candidate; not release evidence)

- **Scope.** Safe continuation after S36 (`d325eeca`). S stays at **280
  functions** (existing bodies only; no new function, tier, ABI or language
  change). S `148,409 B / 2,490 lines / 280 functions`, sha
  `b066b0bd3214d41c75a01228a0e490b0c326f59b12b4744b503cd32c97e22240`; C0'
  `1,462,048 B`, sha
  `2a455184ebb6fc3a0765f5e58f90132986ddf8daff91c3b91a141503a756024a`;
  C1 = C2 = C3 `4,767,744 B`, sha
  `06ebd22102a26b4f101ddd58b835aa9b316255c928e8349b02f4e9d8aefe4738`.
- **Runtime sinks.** `rt_output_open_path_raw(path)` -> fd or -1 (open
  WONLY|CREAT|TRUNC 0644, path copied to a 0x110 stack frame, max 255 B,
  NUL-terminated); `rt_output_append_raw(handle, data)` -> 0/-1 (partial-write
  loop, writes all bytes including NULs); `rt_output_close_raw(handle)` ->
  0/1; `rt_output_unlink_raw(path)` -> 0/1 (S37 CLI temp cleanup). 68 words /
  272 B appended at ext offsets 388/488/572/588 after the existing 388 B
  rt_argc/rt_argv_into/rt_read_file/rt_write_file words (660 of the 1024 ext
  bytes; narrow absolute 982404/982504/982588/982604; wide tiers shift by
  helper-980992). Inline Darwin `svc #0x80` syscalls (open 5, write 4, close
  6, unlink 10) with the carry-flag error convention; x19-x25 preserved; no
  dylibs/undefined symbols; Tier A0.
- **G routing/gating.** `g_call` routes open/append/close/unlink to
  `g_call_ext` before `g_call_local`, so the rich compiler's local `ret 0`
  stubs with the same names are bypassed (and still compile as dead `rt_*`
  functions). `g_ext_off`/`g_ext_args`/`g_call_ext` implement the sink ABI
  and arities (1 for open/close/unlink, 2 for append). `g_compile_source`
  adds `out = source contains an rt_output_* call` (`ext` now includes `out`)
  and passes it to `g_attach_helper`, which appends `g_out_words` after
  `g_ext_words` only when `out`; `g_out_words` is the repurposed dead
  `g_emit_functions` (68 `u32le` words in a balanced `c4` tree). Existing
  sources emit the S36 bytes: `argv_fs` (ext=true, no rt_output_* call) stays
  `695a235c02efd713dfd1a0e759a61b4ba30b0ebdddf1e17e9f6f255485d875f1`, and all
  S31-S36 target pins are unchanged. C1's own ext block carries the unused
  helper words because S's detection literals are in its source; the target
  size is unchanged (they fill existing zero padding).
- **Fixture (`run_option_a_s37_test.py`, `OPTION-A-S37-RESULTS.json`)** is
  `option_a/output_sink.themis`: `themis_main` reads the output path from
  argv[1], appends empty/ASCII+`u{A}`/NUL+UTF-8/u{FF}u{FE}u{0}u{1}u{2}u{7F}u{80}/150-byte
  `x`/repeat/`tail`, closes, checks the 193 B content with `rt_read_file` +
  `eq`, checks bad-path exit 11 and bad-handle/post-close nonzero results, and
  checks `rt_output_unlink_raw` by re-reading the removed path. Local `ret 0`
  stubs with the rich names are declared so the result proves runtime
  routing. Split into `os37_write`/`os37_verify`/`os37_unlink_check` for the
  2,048-byte big narrow slot stride. Compiled twice with C0' at 1024 MiB:
  deterministic `1,064,960 B`, sha
  `cf8f15125aba2348a72f6700ccdf9c9d2b125fa2cc3a8fb3f01b29d748ab1d25`, RSS
  18,825,216/18,841,600 B, walls 0.600/0.228 s; Tier A0 audit clean; clean-env
  runs: good path exit 0 with exact 193 B and no `.s37*` leftovers, bad path
  exit 11, no arg exit 1.
- **Rich wrapper/CLI (`scripts/build_rich_option_a.py`).** Wrapper 5 functions
  / 4,515 B: `s37_pow2_step`, `s37_pow2_text`, `s37_text_from`,
  `s37_emit_stream`, `themis_main`; assembled `409,231 B / 6,315 lines / 865
  declarations` sha
  `5be5ab2ef2073df820d3c34496e524c4fc2da3a20d5e873785d81f3360075390`; rich
  source unchanged `404,716 B / 6,242 lines / 860 declarations` sha
  `145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`.
  `compile <source> -o <out>`: open 4 temp streams (`<out>.s37rel`,
  `.s37decl`, `.s37func`, `.s37checks`), call `compile_program(input, heap,
  h1, h2, h3, h4, 0)`, close, if result == `"OK"` open `<out>` and append
  each stream in canonical order (via `rt_read_file` 1 MiB buffer +
  `s37_emit_stream`), close and unlink the temps; on `ERROR: ...` write to
  fd 2, leave `<out>`, unlink temps, exit 1. `check <source> -o <out>` keeps
  the S36 `check_program` JSON path.
- **Rich compile (`run_option_a_s37_guarded.py`, `OPTION-A-S37-GUARDED-RESULTS.json`).**
  C1 compiles the assembled source at 3072 MiB twice: exit 0, target
  **15,007,744 B** sha
  `b434d697f26b0ed8739d141b58e6f76c5ba53686f7fb157857ab903aa55d7d38`
  (deterministic; 26.066 s / 1,354,563,584 B, 25.857 s / 1,354,563,584 B; free
  64-65%, swap 1478.06 MB unchanged). Rich target Tier A0 audit clean
  (codesign pass, tamper -9, dylibs/undefined/artifact strings empty, 0 source
  findings, 900-tier geometry exact). **TIR parity** (clean env, 2048 MiB):
  strict deep equality with stage0 after ignoring root `source_revision` and
  rich-only empty `module.conversion_relations` for ret42 (2,104 B
  `d1d14297...`), hello (2,139 B `ce77d7e7...`), counter (4,339 B
  `f4a19568...`), add2 (3,976 B `7ef9017c...`), bool_ops (3,372 B
  `a21665ea...`), neg_no_main (1,981 B `4352b39e...`); normalized for
  text_concat (5,200 B `866128d8...`) and hello_write (3,602 B `09aea89a...`)
  because rich reports `coverage.obligations` absent where stage0 reports
  proven on effect-bearing modules; records_simple (6,341 B `a17edadd...`)
  JSON-shape/order only (stage0 rejects its effect set). All exit 0, no temp
  files remain. `check` smoke: valid 73 B ok JSON (`586b38dc...`), type-error
  548 B TYP-RETURN-MISMATCH JSON (`c9f23997...`); `compile` SYN error exits 1
  with `ERROR: SYN`, no output/temps; missing args/source exit 1.
- **Known gaps/limits.** TIR backend still stage0/LLVM (rich target emits TIR
  only); `compile_program` emits TIR (exit 0) for a TYP-RETURN-MISMATCH
  module (2,113 B, recorded known gap) although `check_program` reports it;
  `check_program` SIGSEGVs on SYN syntax-error diagnostics (pre-existing rich
  front-end issue, not fixed here, not run in the guarded runner because
  child signals are stop conditions; `compile_program` returns ERROR: SYN
  cleanly); effect-bearing coverage.obligations difference; records_simple
  effect-set rule; wrapper source/stream buffers 1 MiB, argv paths 1023 B,
  open/unlink paths 255 B; `out_span=0` (no span table); concatenation is not
  an atomic rename; exports internal (`themis_main` is a generated wrapper);
  full V1/imports/stdlib pending; R7/R8 pending; `release_evidence=false`.
- **Fixed point/chain/revalidation.** C1 = C2 = C3 `06ebd221...`; Tier A0
  audits C1/C2/C3 ok; C0'->C1 252,313,600 B / 3.638 s; C1->C2 354,123,776 B /
  2.686 s; C2->C3 369,754,112 B / 2.685 s; real `option-a` chain PASS
  (`option-a-candidate-chain`, mock=False, release_evidence=False), 40 fixture
  stage runs, 40 app audits, 83 clean-env checks, hashes match, 26.79 s.
  Revalidation (`OPTION-A-S37-REVALIDATION.json`): S31 34/34, S32 16/16, S33a
  8/8, S33b 9/9, S34 6/6, S35 8/8; every existing target pin byte-identical;
  negative 901 -> exit 1, no artifact, 32,768 B RSS; host free 64-66%, swap
  1478.06 MB unchanged, load1 2.43-3.41. S36's runners pin the S36 S/C1/rich
  target and remain historical.
- **Remaining.** TIR-to-native backend; close the rich front-end gaps above;
  export table/dispatch ABI; full V1/imports/stdlib; streaming/larger buffers
  and span sidecar; R7/R8 pending; `release_evidence=false`; candidate/
  experimental subset only; no 0.9.0 release docs or gap doc rewritten.

## S38: checker-safety Patch A, out+wide 128 MiB LC_MAIN stack, 32 MiB wrapper stream buffer, full-source TIR match (candidate; not release evidence)

- **Scope.** Safe continuation after S37 (`48176bf9`); `release_evidence`
  remains false. S changes (280 functions, no tier/geometry/ABI/reserve/
  language change): `g_out` gains `stack: Int`; `emit_image_wide` takes
  `stack` and writes it as the LC_MAIN 4th word; `g_compile_source` sets
  `stackv = if out and widestride then 134217728 else 0`; `driver_main`
  passes `out.stack` and constructs `g_out` with `stack: 0`. S is `149,358 B /
  2,502 lines / 280 functions`, sha
  `ff7b8701a0a263abb8b248a502cfa514656b918c17e6f16ac2ca67e13f47b276`; C0'
  `1,478,560 B`, sha
  `fd56ac70bda1d226f959c858758e9e7d795e3edc1baa3d317ee435e311cfad53`;
  C1 = C2 = C3 `4,767,744 B`, sha
  `be2d7e7aff0b0c35a9f377eeeaa1ffd73a62dff72eced6a3923edda13fadcc87`.
- **SYN SIGSEGV root cause and Patch A.** The S37 rich target on
  `examples/invalid.themis` (2048 MiB guard): child signal 11, 50 ms, 6.8 MB
  RSS; crash report `rich-compiler.macho-2027-01-02-203157.ips`:
  EXC_BAD_ACCESS / KERN_PROTECTION_FAILURE at the stack guard, stack 8 MiB,
  `recursionInfoArray depth=9003`, keyFrame `0xb0899c` = `ck_stmts`, chain
  `check_program -> ck66_check_all -> ... -> ck_check_fn_ctx -> ck_stmts
  (x9003) -> ck_stmt_assign_or_expr -> ck_expr -> ... -> is_space_b`. It is
  infinite recursion: on `let a Int = 1`, `ck_expect('=')` leaves the position
  at `Int`; at `=` `ck_atom` returns `"?"` at the same position and `ck_stmts`
  recurses unchanged. On `neg_string_unterminated.themis`, `ck_string` sets
  pos to `str_end add 1 = 0` (rewind to byte 0), re-scanning the header to the
  same line forever. Approved Patch A (`selfhost/src/50_checker.themis`,
  113,621 B sha `80c96fab...`; aggregate `406,185 B / 6,257 lines / 860
  declarations`, sha `c2f1f595...`): `ck_stmts` progress guard (+
  `SYN-UNEXPECTED-TOKEN`, advance 1), `ck_string` unterminated ->
  `SYN-UNTERMINATED-STRING` + advance past line, `ck_atom` unknown token ->
  `SYN-DISALLOWED-TOKEN` (`@`) or `SYN-EXPECTED-EXPR` + advance 1, `ck_let`
  missing `=` -> `SYN-EXPECTED-TOKEN`. No new functions; valid-module TIR
  byte-identical to S37 for all nine TIR outputs.
- **SYN smoke (`OPTION-A-S38-GUARDED-RESULTS.json`).** Clean-env `check`:
  `examples/invalid.themis` -> 469 B JSON `ok:false`
  `diagnostic_codes:["SYN-EXPECTED-TOKEN"]`; `neg_string_unterminated.themis`
  -> 518 B `["SYN-UNTERMINATED-STRING"]`; generated `ret @` -> 513 B
  `["SYN-DISALLOWED-TOKEN"]`; all exit 0, 32,768 B RSS, no SIGSEGV, no temps.
  `compile` on all three: exit 1, `ERROR: SYN: ...`, no output, no temps.
- **Full-source stack limit and Option A-side fix.** The rich launcher uses a
  128 MiB worker stack; the target `LC_MAIN.stacksize` was 0 (8 MiB). Full
  compile of `selfhost/compiler.themis` with the S37 rich target crashed at
  0.93 s / 221 MB RSS; crash report `...-203939.ips`: "Thread stack size
  exceeded due to excessive recursion", 8 MiB stack, depth 27,210, keyFrame
  `ck_line` (per-byte recursion). S38 sets LC_MAIN stacksize = 128 MiB for
  out+wide targets only; all non-out+wide targets keep stacksize 0 and
  identical bytes (S31-S36 pins and `output_sink` target `cf8f1512...`
  unchanged). Wrapper stream copy buffer raised from 1 MiB to 32 MiB
  (`s37_pow2_text(25)`; source input still 1 MiB); wrapper still 5 functions /
  4,515 B; assembled rich source `410,700 B / 6,330 lines / 865 declarations`
  sha `af444311...`; rich target `15,007,744 B` sha
  `33084585b0d2bf959408b60463b7a2c3c6ede7ad2ac8c71281f26914464ed914`
  (LC_MAIN stacksize 134,217,728; 900-tier geometry; Tier A0 audit clean).
- **Key S38 result - full-source TIR.** Rich target `compile` under 3072 MiB,
  clean env: recorded R6.7 source (`git show 48176bf9:selfhost/compiler.themis`,
  404,716 B sha `145363b0...`) -> **26,397,790 B** sha
  `aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2` = recorded
  stage1==stage2 fixed-point TIR digest (exit 0, child 0, 22.567 s, RSS
  2,198,732,800 B; `tir-check` digest `df354ce4...`); patched S38 source
  (406,185 B) -> 26,433,726 B sha
  `524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f`
  (22.535 s, RSS 2,203,107,328 B; `tir-check` digest `227ced8d...`); no temps.
- **Contract.** compile mirrors rich `compile_program` (syntax -> TIR, no
  typecheck; TYP-RETURN-MISMATCH accepted, check reports it; stage0
  `themis-lower`/`themis-build` run the V1 checker and reject it). Option A
  compile is not gated on `check_program` because R6 has false positives on
  stage0-accepted modules (text_concat -> `TYP-MISMATCH` expected Int found
  `<error>`; stage0 `themis-check` ok). Rich `coverage.obligations` semantics
  are unchanged (Patch B not landed; text_concat/hello_write normalized);
  records_simple stage0-rejected (shape/order only).
- **Fixed point, audit, chain, fixture.** C0'->C1 261,505,024 B / 3.608 s;
  C1->C2 371,376,128 B / 2.812 s; C2->C3 350,109,696 B / 2.794 s; Tier A0
  audits of C1/C2/C3 clean; chain PASS 26.61 s (40 fixture stage runs, 40 app
  audits, 83 clean-env checks, hashes match); free 64-64%, swap 1478.06 MB
  unchanged, load1 2.44-3.59. `run_option_a_s38_test.py` PASS: output_sink
  target 1,064,960 B sha `cf8f1512...` unchanged, LC_MAIN stacksize 0, Tier A0
  clean, clean-env runs (193 B, exit 11 bad path, exit 1 no arg).
- **Revalidation.** With S38 C0'/C1: S31 34/34, S32 16/16, S33a 8/8, S33b
  9/9, S34 6/6, S35 8/8; every existing target pin byte-identical; negative
  901 exit 1, no artifact.
- **Stale selfhost records.** Patch A changes the rich source from `404,716 B /
  6,242 lines` `145363b0...` to `406,185 B / 6,257 lines` `c2f1f595...`;
  selfhost README/RESULTS fixed-point TIR (`aea6d736...`), object
  (`581d83e0...`), span sidecar (`e356442d...`), aggregate and 447/447,
  340/340 working records are stale pending re-record (not claimed current).
  The recorded `aea6d736...` is still reproduced by compiling the recorded
  pre-Patch-A source; the patched self-compile TIR is 26,433,726 B
  `52484409...`.
- **Remaining.** TIR backend stage0/LLVM; compile/check pipeline parity;
  coverage.obligations conformance; exports internal; full V1/imports/stdlib;
  wrapper source <= 1 MiB / streams <= 32 MiB; `out_span=0`, no atomic rename;
  R7/R8 pending; `release_evidence=false`.
