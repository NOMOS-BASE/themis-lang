# Themis Lang examples

Small source programs for the macOS Apple Silicon ARM64 native path. Each
program is inside the defined-behaviour TIR subset `DB-0.1` (see the
[getting started guide](../docs/getting-started.md) for the commands, the
recorded output and the subset limits).

| File | Purpose | Build and run | Expected result |
|---|---|---|---|
| [`hello.themis`](hello.themis) | First program: `themis_main` returns the constant `42`. | `compiler/target/release/themis-build examples/hello.themis -o hello --source-root .` | `file hello` reports `Mach-O 64-bit executable arm64`; `./hello` exits with status `42`. |
| [`add2.themis`](add2.themis) | Helper function with 2 `Int` parameters and a call from `themis_main`: `add2(19, 23)`. | `compiler/target/release/themis-build examples/add2.themis -o add2 --source-root .` | `./add2` exits with status `42`. |
| [`counter.themis`](counter.themis) | `let` bindings with checked `add`, `sub` and `mul`: `(50 add 7) sub 15`, then `mul 1`. | `compiler/target/release/themis-build examples/counter.themis -o counter --source-root .` | `./counter` exits with status `42`. |
| [`invalid.themis`](invalid.themis) | Negative example: `let a Int = 1` omits the `=` sign. | `compiler/target/release/themis-check --check examples/invalid.themis` | Diagnostic `SYN-EXPECTED-TOKEN: expected =, found Int`; exit status `1`. No executable is produced. |

## Notes

- Every example communicates its result through the process exit status. The
  exit status is the low 8 bits of the `Int` result of `themis_main`: `42` in
  all three positive examples.
- The negative example fails at parse time. `themis-parse` prints the
  diagnostic and exits with status `0`; pass `--check` to `themis-parse` or to
  `themis-check` to get exit status `1` on a diagnostic, or run `themis-build`,
  which reports the diagnostic as `BUILD-E-LOWER` and exits with status `1`.
- `themis-build` writes the executable and its sidecar records into the current
  directory: `<exe>`, `<exe>.ll`, `<exe>.o`, `<exe>.build.json`,
  `<exe>.provenance.json`, `<exe>.sourcemap.json`, `<exe>.span_table.json` and
  `<module_id>.s`. Remove them or build into a directory you do not track.
- The repository `.gitignore` does not ignore these outputs, so keep the
  working tree clean before you commit.
