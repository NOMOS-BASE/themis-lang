# tests/selfhost -- self-hosted compiler bootstrap suite (SB-0.1 + R1-R4, R5 post-V1 subset, R6.0-R6.2 checker; THEMIS-SELFHOST-001 0.5.0 working record)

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
0.5.0 working record; the construct-by-construct status and remaining gaps are published in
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
`--rustc`, `--keep-work` (keep the temporary build directory), `--no-write`
(do not rewrite `RESULTS.json` / `RESULTS.md`).

The tracked records are deterministic: they carry the repository revision and
working-tree dirty flag of the tested tree (run metadata identifying the
revision) but no timestamp, elapsed time or absolute host path. The elapsed
wall-clock time is printed to standard output only. A repeated run from an
identical clean checkout yields byte-identical `RESULTS.json` and `RESULTS.md`
files; `--json` prints the same deterministic record on stdout.

The working R5 records are **445 checks** in the canonical run at revision
`0bba555bb9225666086d01c07152e8907d940758` (105 SB-0.1 checks + 339 R1-R5 corpus checks + one gate) and
**339 checks** in the full-language gate at revision `4b14953dac0bcaacf14deffb2a93f909018a3542` in
`tests/selfhost/corpus/RESULTS.*`. R6 selfhost checker acceptance: 32 of 40 typecheck corpus
cases pass (all 6 positives; 26/34 negatives); R6.3-R6.5 gaps are recorded in the coverage
matrix section 11A. The previous working R4 records were 402/402 at `7dcabe6` and 296/296 at
`38e320a`.

Plan A memory guards: the compiler streams TIR sections to host-runtime file-backed
sinks opened by the launcher, and the launcher enforces a default 3072 MiB peak-RSS
watchdog and 600 s wall timeout (`THEMIS_SELFHOST_MEMORY_LIMIT_MB` /
`THEMIS_SELFHOST_TIMEOUT_SEC` override; `THEMIS_SELFHOST_REPORT=1` prints peak RSS and
elapsed). The recorded stage1 self-compile peaks at 1.65-1.93 GB RSS in 11-12 s; the
stage1==stage2 TIR digest is `e7026fc7e4c04fac2a33199dd9d5bb0e5037db2cd1f38f58053a3b8b7aa46439`
and the stage2==stage3 object digest is
`475692b7e4e94b2ce4c6023686023c1778bd64a4f40a7f6b96fe51d218244c12`.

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
