# tests/selfhost -- self-hosted compiler bootstrap suite (SB-0.1 + R1-R4, R5 post-V1 subset, R6.0-R6.7 bounded checker acceptance, S38 Patch A safety re-record; THEMIS-SELFHOST-001 0.8.0 working record)

This directory holds the bootstrap test suite for the Themis-authored compiler
in [`selfhost/compiler.themis`](../../selfhost/compiler.themis). The compiler
implements the declared bootstrap subset **SB-0.1** plus the **R1/R2/R3
full-language extensions** (Result, enums, patterns, Float, Option, Bytes, const,
field assignment, panic, effect lists, arena/alloc, inference, tuple/array;
capabilities/grants/attenuation/revocation, conversion relations with
propagate/convert_to, Region/linear/atomic/borrow/slice/fn types, move/borrow,
atomic load/store/cas, fn values/call_indirect, simple scope regions and the
module termination clause) and emits canonical TIR 0.0.9 JSON. The design,
subsets and limits are stated in
[docs/design/selfhost-bootstrap.md](../../docs/design/selfhost-bootstrap.md) and
the normative companion artifact
[THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md) version
0.8.0 working record; the construct-by-construct status and remaining gaps are published in
[docs/design/selfhost-full-language-coverage.md](../../docs/design/selfhost-full-language-coverage.md).
It is not a full V1 self-hosted compiler yet.

## Run

From any working directory (the runner resolves the repository root from its
own path):

```
python3 tests/selfhost/run_selfhost_suite.py
python3 tests/selfhost/run_selfhost_suite.py --no-write
python3 tests/selfhost/run_selfhost_suite.py --json
```

Options: `--themis-build`, `--themis-lower`, `--tir-check` (binary overrides),
`--rustc`, `--jobs N|auto`, `--memory-limit SIZE|auto`, `--keep-work` (keep the
temporary build directory), `--no-write` (do not rewrite `RESULTS.json` /
`RESULTS.md`). The resource flags are passed to the selfhost launcher and map to
the runtime `THEMIS_RESOURCE_JOBS` / `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES`
contract; with no flags the runtime default policy is used: jobs =
min(usable cores, floor(0.85 * total online cores)) and memory =
min(available, floor(0.85 * total RAM)). `SIZE` is a bare integer MiB or a
number with `MiB`/`MB`/`GiB`/`GB`. Compilation is currently single-threaded;
`--jobs` sets the resource contract for the scheduler/parallel build work.
The local launcher watchdog mirrors the effective memory limit when known and
otherwise uses 85% of total RAM; the gates below were run with
`--memory-limit 3072 --jobs 2`.

Workspace bridge: `tests/selfhost/run_workspace_suite.py` builds stage1/stage2, runs
`themis-build --workspace tests/selfhost/workspace --check --emit-merged-source` (stage0
resolves the import graph and emits one canonical linked single module), then compiles
that merged module with stage1 and stage2 and checks TIR validity, native exit 42 and
stage1==stage2 TIR identity. The tracked record in `tests/selfhost/workspace/RESULTS.*`
is 16/16 checks at clean revision `400394e4f70f82c59fadaff389039630ec464a55` (`RESULTS`
committed `c06713de`); workspace stage1/stage2 TIR sha256
`1931b3ddff92484e71846b1053e6d6be096c23c3e19944fdc6f140eca994e796` (9,238 bytes,
unchanged by S38); stage0 emitted 999 bytes of merged source. This is a stage-5 bridge only:
the selfhost parser still does not consume `import`/qualified names/interface records;
stage0 remains the graph resolver until the per-module interface driver and selfhost
import support land.

Option A source layout: `selfhost/src/_template.themis` holds the module header and
record preamble; `selfhost/src/ORDER.txt` lists the six fragments
(`10_core_text_state`, `20_scan_types`, `30_tir_emit`, `40_parser_items`,
`50_checker`, `60_driver`); `scripts/build_selfhost.py` concatenates them with the
module footer and writes `selfhost/compiler.themis`. Fragments are ASCII-only, ordered,
relative and have no module header/footer; `--check` rejects missing/duplicate/malformed
entries and byte drift. The generated aggregate remains the only compiler input consumed
by stage0, the selfhost suite and the launcher.

The tracked records are deterministic: they carry the repository revision and
working-tree dirty flag of the tested tree (run metadata identifying the
revision) but no timestamp, elapsed time or absolute host path. The elapsed
wall-clock time is printed to standard output only. A repeated run from an
identical clean checkout yields byte-identical `RESULTS.json` and `RESULTS.md`
files; `--json` prints the same deterministic record on stdout.

The current S38 re-record is **447 checks** in the canonical run (105 SB-0.1 checks + 340
R1-R6 corpus checks + one generator check + one gate) and **340 checks** in the
full-language gate: canonical **447/447** at clean revision
`8536f7a4a8938e895f3e9001cb9989f61b985b7b` (`RESULTS` committed `27b7f361`),
full-language corpus **340/340** at clean revision
`3fe125aad4cbd4e00e85a6f23886b7925b0afe6d` (`RESULTS` committed `0afbae6f`), and
workspace bridge **16/16** at clean revision
`400394e4f70f82c59fadaff389039630ec464a55` (`RESULTS` committed `c06713de`). The
pre-Patch-A 0.7.0 clean records (canonical `9830f5c`/`RESULTS` `6c64aa8`, corpus
`1daf7a2`/`RESULTS` `20decc6`, workspace `6c64aa8`/`RESULTS` `1daf7a2`) and the earlier
pre-R6.6 tracked revisions (`c2818d63...` canonical, `86cbf8cf...` corpus) remain
history. Clean S38 run conditions: canonical preflight free 62% / swap 1,414.06 MB /
load1 2.71 (stage1 self-compile peak RSS 1,913,847,808 B / 29.627 s; runner max RSS
2,477,031,424 B; 358.54 s); corpus preflight free 57% / swap 1,390.06 MB / load1 3.14
(stage1 self-compile peak RSS 2,477,080,576 B / 28.728 s; runner max RSS 2,477,096,960 B;
197.66 s); workspace preflight free 59% / swap 1,390.06 MB / load1 3.51 (77.25 s; max RSS
2,475,425,792 B); swap never grew and no child was killed by a signal.
R6 selfhost checker acceptance: **81 of 81** typecheck corpus cases pass (all 16 positives;
65/65 negatives; 5 positive build/run checks, 11 check-only), on both stage1 and the stage2
fixed-point compiler. The current S38 stage1 checker (sha256 `7c512a9c...`) and stage2
checker (sha256 `a58cb30b...`) both pass **81/81** with no manifest or expectation change;
the stage0 oracle record is byte-identical 81/81.
S38 Patch A (commit `8536f7a4`, `selfhost/src/50_checker.themis` 113,621 B sha256
`80c96fab...`; aggregate 406,185 B / 6,257 lines / 860 declarations sha256
`c2f1f595...`) fixed the rich `check_program` crash on malformed input: a `ck_stmts`
progress guard, `ck_string` unterminated-string diagnostic plus advance past the line (no
rewind), `ck_atom` unknown-token diagnostic plus advance 1, and `ck_let` missing-`=`
diagnostic. `examples/invalid.themis` now returns clean JSON exit 0 with
`SYN-EXPECTED-TOKEN`; `tests/selfcontained/option_a/neg_string_unterminated.themis` with
`SYN-UNTERMINATED-STRING`; generated `ret @` with `SYN-DISALLOWED-TOKEN`; `ret =` gives
`SYN-EXPECTED-EXPR`, and none SIGSEGV. `compile_program` is unchanged (`ERROR: SYN`, exit 1,
no output), and valid-module TIR is unchanged (the nine SB-0.1 TIR outputs and the
340-check corpus TIR stay byte-identical). The S37 crash root cause was infinite `ck_stmts`
recursion on the 8 MiB stack, not codegen. The separate S38 Option A fix sets
`LC_MAIN.stacksize = 128 MiB` for the rich out+wide target and raises the wrapper stream
copy buffer; it is recorded in `tests/selfcontained-audit/RESULTS.md` and is not a
`selfhost/launcher.c` change.
R6.0-R6.5 plus the bounded R6.6 slices (generic function
parameters/inference, trait and impl declaration and method-body checks, impl signature
conformance, trait-bound checks, same-module and multi-module bundle coherence including
`COH-ORPHAN` with strict `impl special` ordering, and generic record/enum declarations and
nominal type arguments) are implemented for the expanded acceptance corpus. The R6.7 slice
adds exact stage0 diagnostic fields/rendered text/seven-field spans for 19 marked fixtures
covering 10 codes, per-file `// @themis-file` span mapping (exact seven-field spans for the
5 multi-module negatives), the return-position match-arm mismatch code fix, and the
`--span-table PATH` selfhost TIR function-span sidecar (`themis.selfhost_span_table.v1`):
860 rows for the compiler source, stage1==stage2 sidecars byte-identical (S38: 149,416
bytes sha256 `d0d68caf...`; pre-Patch-A `e356442d...`), TIR bytes unchanged by the flag,
validated by `tests/selfhost/typecheck-corpus/check_span_sidecar.py`
inside the canonical suite's existing self-compile checks. `COH-GEN-OVERLAP`
(generation-reload API), monomorphization caps, const-evaluation budgets, forward type
declarations, multi-module interface/import resolution, diagnostic parity for the
remaining 62 cases, multi-diagnostic ordering, and block/instruction/ECMA-426/DWARF TIR
spans/source maps remain open, and this is not a full type/borrow checker claim. The
previous working R4 records were 402/402 at `7dcabe6` and 296/296 at `38e320a`.

Plan A memory guards: the compiler streams TIR sections to host-runtime file-backed
sinks opened by the launcher; the launcher enforces the runtime resource contract
(`--jobs`, `--memory-limit`, default 85% policy) plus a mirrored peak-RSS watchdog and a
600 s wall timeout (`THEMIS_SELFHOST_MEMORY_LIMIT_MB` / `THEMIS_SELFHOST_TIMEOUT_SEC`
override the local watchdog/timeout; `THEMIS_SELFHOST_REPORT=1` prints peak RSS and
elapsed; `THEMIS_SELFHOST_ALLOC_STATS=1` reports allocator diagnostics). The runtime
allocation ledger is indexed by allocator so arena destroy is linear. The recorded
stage1 self-compile peaked at 1.75-2.04 GB RSS in 12-14 s before R6.6; the S38 re-record
measured 1,913,847,808 B / 29.627 s (canonical) and 2,477,080,576 B / 28.728 s (corpus),
with runner max RSS 2,477,031,424 B and 2,477,096,960 B. For the current S38 re-record the
stage1==stage2 TIR digest is
`524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f` (26,433,726 bytes;
`tir-check` digest `227ced8d3a6f392ac9a7dff58f489dfebbaea57e3415b47cf8bf3d075121063d`)
and the stage2==stage3 object digest is
`437bbb179380908f2791bdc435b0c956f98e229c1a7dcf5e444de34beffe7877` (15,058,168 bytes);
the stage1 lowered TIR is
`7989b7989d6f858f0cb605a1e79b28a9d0d553de52bafad069f845719c296b41` (25,692,732 bytes)
and stage1 object `dda1c8a7f7e856f7c4859c2d2b8935ad37b142a1ef74fa9572eca7290d62dbdf`;
the self-compile span sidecar is 149,416 bytes sha256
`d0d68caf35a0f3ffc2ecf69093ece1d619970bc47cb4920fa8025e7343cb6453` (860 function rows,
stage1==stage2 byte-identical). The pre-Patch-A R6.7 digests were TIR
`aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2` (26,397,790 bytes),
object `581d83e0719f5a0058998e9ff9d69d6c730c111ddd2957a8374f27e0f9432e1f` (15,025,832
bytes), lowered TIR `7af9345881335be0864597cc256a8c9ebe0c5366d9eb8f76abf2a7a032c1581c`
(25,657,894 bytes), stage1 object
`1991c50d32a91fded2cfb414e36836b8b0e646eb4a6b3a93c5e263510b0efb1d`, sidecar
`e356442d9fb465a5e2b12832179eae14264d6ce1cb1568bd86c5ade0d008e81c` and aggregate
`145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346` (404,716 bytes); they
reproduce only the old pre-Patch-A source. Earlier history: R6.6 continuation digests
`4b6c87a6b02f1309f148966a378d87236eeacebe3e45c84b7742cafdf315dd7f` (25,480,539 bytes) and
`d14f5702762fb4fb3f5a22b4a8d73e3de3c69fe3ef29b2b7f95c0ae9866d430f` (14,476,520 bytes);
first R6.6 slice `af024902272ea5813f1fe983f9d16c27e70cd1ebecd468d3de42c83c4e26b2de`
(24,810,615 bytes) and `dcbc015eef8aa4c8632b57dfb6cc964e4ed2836c7efdc0cbb8f1932d43e13ff8`;
pre-R6.6 `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d` (22,917,571
bytes) and `d78e17175dbe7a998b4875e5f7ad997af25f76c896e1011f919c5e59fcf050a6`.
The Option A aggregate is `selfhost/compiler.themis` generated from `selfhost/src/`
(`ORDER.txt` + `_template.themis` + seven ordered fragments, including `55_r66_traits.themis`)
by `scripts/build_selfhost.py`; both runners execute `scripts/build_selfhost.py --check`
and fail on drift. The current aggregate digest is
`c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679` (406,185 bytes; 6,257
lines; 860 declarations; the pre-Patch-A 0.8.0 aggregate was
`145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`, 404,716 bytes; the
R6.6 continuation aggregate was `368c66d81238aa7850672370659d8fcab7859246c78ab171ece3cf1cade7f45a`,
385,620 bytes; the first R6.6 aggregate was `7f3dba60deea1c365fef6dbd5774753bd35e8ce3aacf37b1aeddb5f9fb3308b5`,
369,295 bytes; the pre-R6.6 aggregate was
`12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`, 321,855 bytes).
`selfhost/launcher.c` runs the compiler on a 128 MiB worker stack (raised from 64 MiB for
the R6.7 state/code growth) and accepts `--span-table PATH` in compile mode (rejected with
`--check`) to write the TIR function-span sidecar; see the R6 plan section 3.7 and
`tests/selfhost/typecheck-corpus/check_span_sidecar.py`.

Tracked records are deterministic
(no timestamps or elapsed times); elapsed time is printed to stdout only. A clean-tree
re-anchor is required at the release freeze; refresh the recorded revisions whenever the
compiler, corpus or runners change. The previous clean R2 records were 262/262 at
`8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` and 156/156 at
`eb688c745bc1b2e98f20b610c0fa198e910485c8`.

The runner uses the Python 3 standard library only, macOS Apple Silicon arm64
with the pinned `/usr/bin/clang`, Rust (to build the host runtime static
library for the launcher) and the stage0 release binaries under
`compiler/target/release/`. Build products go to a fresh temporary directory
that is removed at the end; no tracked file other than `RESULTS.json` /
`RESULTS.md` is written.

## What is checked

- stage0 lowers each corpus program to TIR; `tir-check --document` accepts it;
  the stage0-built executable exits with the declared status;
- stage1 (the selfhost source built by stage0) compiles each corpus program to
  canonical TIR accepted by `tir-check`, builds a native executable from that
  TIR with `themis-build --tir`, and the executable exits with the declared
  status;
- stage2 (the same source compiled by stage1 to TIR and built by
  `themis-build --tir`) emits **byte-identical** TIR to stage1 for every
  corpus program and its executable also exits with the declared status;
- a declared structural projection of stage0 TIR equals stage1 TIR for every
  SB-0.1 corpus program (record fields, exports, function names, signatures,
  effects, visibility and ordered instruction summaries, with producer-chosen
  details normalised; see the runner docstring);
- the compiler compiles its own source: stage1's TIR for
  `selfhost/compiler.themis` passes `tir-check`, stage2 compiles the same
  source to byte-identical TIR, and the stage3 object rebuilt from stage2's
  TIR is byte-identical to the stage2 object;
- the R6.7 span sidecar: stage1 and stage2 self-compiles run with
  `--span-table`; `check_span_sidecar.py` validates each
  `themis.selfhost_span_table.v1` record against its TIR document and source
  (row ids/names/order, byte/line/column spans, `fn`..`end` slices), and the
  stage1 and stage2 sidecars are byte-identical;
- the negative program `examples/invalid.themis` is rejected by stage1 with a
  diagnostic and no output file;
- the **full-language corpus (R1 + R2 + R3)** is invoked from this suite via
  `tests/selfhost/corpus/run_full_corpus.py --no-write --json` and its checks are
  merged with a `full::` prefix (plus one `full_language_corpus_suite` gate
  check). The corpus has 28 positive programs (25 native executables and three
  library programs linked with generated C drivers: `bytes_lib`,
  `arena_alloc_lib` and `capability_runtime_lib`) and 15 negative programs; the gate and its tracked record
  live under `tests/selfhost/corpus/`.

The compiler's own build uses a raised declared recursion budget written to the
TIR metadata (4000000 frames instead of the default 1024) because the compiler
recursively parses a ~200 KB module. This is a declared bootstrap build setting;
programs emitted by the compiler keep the default budget.

## Files

| Path | Purpose |
|---|---|
| `run_selfhost_suite.py` | Suite runner and gate (exit 0 only when all checks pass). |
| `programs/*.themis` | Corpus programs in the SB-0.1 subset (nine-program baseline with `examples/`). |
| `corpus/*.themis`, `corpus/negative/*.themis` | R1 + R2 + R3 + R4 full-language corpus: 25 native programs, three library programs (`bytes_lib`, `arena_alloc_lib`, `capability_runtime_lib`), fifteen negatives. |
| `corpus/run_full_corpus.py` | Deterministic full-language gate; builds its own stage0 -> stage1 -> stage2 -> stage3 and checks canonical TIR, exits, byte-identical stage1/stage2 TIR and stage2/stage3 object identity. |
| `corpus/RESULTS.json`, `corpus/RESULTS.md` | Recorded R1 + R2 baseline (see the file for the current check count). |
| `RESULTS.json`, `RESULTS.md` | Deterministic canonical record from the last default run: 105 SB-0.1 checks + full-language corpus checks + one gate check (see the file for the current count); no timestamp or elapsed time in tracked bytes. |

The independent gate `scripts/selfhost-bootstrap.sh` builds stage1, stage2 and
stage3 only and checks the fixed-point equations; it is the shell counterpart
of the runner's bootstrap steps.
