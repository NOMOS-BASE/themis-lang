# tests/selfhost -- self-hosted compiler bootstrap suite (SB-0.1)

This directory holds the bootstrap test suite for the Themis-authored compiler
in [`selfhost/compiler.themis`](../../selfhost/compiler.themis). The compiler
implements the declared bootstrap subset **SB-0.1** and emits canonical TIR
0.0.9 JSON; the design, the subset and its limits are stated in
[docs/design/selfhost-bootstrap.md](../../docs/design/selfhost-bootstrap.md).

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
  diagnostic and no output file.

The compiler's own build uses a raised declared recursion budget written to the
TIR metadata (4000000 frames instead of the default 1024) because the compiler
recursively parses a ~74 KB module. This is a declared bootstrap build setting;
programs emitted by the compiler keep the default budget.

## Files

| Path | Purpose |
|---|---|
| `run_selfhost_suite.py` | Suite runner and gate (exit 0 only when all checks pass). |
| `programs/*.themis` | Corpus programs in the SB-0.1 subset. |
| `RESULTS.json`, `RESULTS.md` | Deterministic recorded baseline from the last default run (no timestamp or elapsed time). |

The independent gate `scripts/selfhost-bootstrap.sh` builds stage1, stage2 and
stage3 only and checks the fixed-point equations; it is the shell counterpart
of the runner's bootstrap steps.
