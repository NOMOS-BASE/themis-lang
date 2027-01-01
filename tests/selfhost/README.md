# tests/selfhost -- self-hosted compiler bootstrap suite (SB-0.1 + R1 extension)

This directory holds the bootstrap test suite for the Themis-authored compiler
in [`selfhost/compiler.themis`](../../selfhost/compiler.themis). The compiler
implements the declared bootstrap subset **SB-0.1** plus the **R1 full-language
extension** (Result, enums with payloads, general pattern matching, Float,
general Option, Bytes) and emits canonical TIR 0.0.9 JSON; the design, the
subsets and their limits are stated in
[docs/design/selfhost-bootstrap.md](../../docs/design/selfhost-bootstrap.md); the
construct-by-construct status and remaining gaps are tracked in the working
selfhost full-language coverage matrix (outside the published docs). It is not a
full V1 self-hosted compiler yet.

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

The canonical run currently records **189 of 189 checks**: 105 SB-0.1 checks, the 83 R1
full-corpus checks, and the R1 gate. The R1 gate alone records **83 of 83** in
`tests/selfhost/corpus/RESULTS.*`. Tracked records are deterministic (no timestamps or
elapsed times); elapsed time is printed to stdout only. A clean-tree re-anchor is required
after all tasks' commits land because other tasks' uncommitted changes make the working-tree
dirty flag true.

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
  corpus program (record fields, exports, function names, signatures, effects,
  visibility and ordered instruction summaries, with producer-chosen details
  normalised; see the runner docstring);
- the compiler compiles its own source: stage1's TIR for
  `selfhost/compiler.themis` passes `tir-check`, stage2 compiles the same
  source to byte-identical TIR, and the stage3 object rebuilt from stage2's
  TIR is byte-identical to the stage2 object;
- the negative program `examples/invalid.themis` is rejected by stage1 with a
  diagnostic and no output file;
- the **R1 full corpus** is invoked from this suite via
  `tests/selfhost/corpus/run_full_corpus.py --no-write --json` and its checks are
  merged with an `r1::` prefix (plus one `r1_full_corpus_suite` gate check). The
  R1 corpus has seven positive programs (six native executables and one Bytes
  library linked with a generated C driver) and three negative programs; the R1
  gate and its tracked record live under `tests/selfhost/corpus/`.

The compiler's own build uses a raised declared recursion budget written to the
TIR metadata (4000000 frames instead of the default 1024) because the compiler
recursively parses a ~74 KB module. This is a declared bootstrap build setting;
programs emitted by the compiler keep the default budget.

## Files

| Path | Purpose |
|---|---|
| `run_selfhost_suite.py` | Suite runner and gate (exit 0 only when all checks pass). |
| `programs/*.themis` | Corpus programs in the SB-0.1 subset (nine-program baseline with `examples/`). |
| `corpus/*.themis`, `corpus/negative/*.themis` | R1 full-language corpus: six native programs, one Bytes library, three negatives. |
| `corpus/run_full_corpus.py` | Deterministic R1 gate; builds its own stage0 -> stage1 -> stage2 -> stage3 and checks canonical TIR, exits, byte-identical stage1/stage2 TIR and stage2/stage3 object identity. |
| `corpus/RESULTS.json`, `corpus/RESULTS.md` | Recorded R1 baseline (83 of 83 checks). |
| `RESULTS.json`, `RESULTS.md` | Deterministic canonical record from the last default run: 189 of 189 checks (105 SB-0.1 + 83 R1 + 1 R1 gate); no timestamp or elapsed time in tracked bytes. |

The independent gate `scripts/selfhost-bootstrap.sh` builds stage1, stage2 and
stage3 only and checks the fixed-point equations; it is the shell counterpart
of the runner's bootstrap steps.
