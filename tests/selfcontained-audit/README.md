# R9 self-contained compiler acceptance toolkit

**Status:** Independent audit tooling; the prototype backend exists, the self-contained compiler does not. **Date:** 1 January 2027.
**Tool:** [`scripts/audit-selfcontained.py`](../../scripts/audit-selfcontained.py). **Suite wrapper:** [`tests/selfcontained-audit/run_selfcontained_audit.py`](run_selfcontained_audit.py).
**Design context:** [self-contained compiler target and R9 plan](../../docs/design/self-contained-compiler.md), [selfhost self-contained backend plan](../../docs/design/selfhost-self-contained-backend-plan.md), [selfhost backend prototype](../../selfhost/backend/README.md).

This directory is the independent R9 audit toolkit. It does not share code with the prototype's own runner in [`scripts/run_macho_backend.py`](../../scripts/run_macho_backend.py) or `tests/selfcontained/` (owned by the selfhost backend stream). Use this toolkit to attack and verify that stream's artifacts, and later the C0/C1/C2/C3 chain.

The tool is a stdlib-only Python 3 script. It parses Mach-O itself and builds its own signed self-test fixtures. The only external command it uses is the OS `codesign` binary for the separate strict verification and tamper check; `codesign` is an audit tool, not part of a candidate compiler. It never invokes `otool`, `nm`, `file`, `clang` or `ld` itself.

### No-argument default

`scripts/run-conformance.py` invokes each suite with no arguments. The wrapper therefore treats a no-argument invocation as the toolkit `self-test`:

```sh
python3 tests/selfcontained-audit/run_selfcontained_audit.py
```

It prints the `self-test` check lines and `SUMMARY: N passed, M failed`, and exits with the self-test status (0 when all checks pass). Explicit subcommands (`self-test`, `audit`, `scan`, `compile-run`) are forwarded unchanged. Generated prototype artifacts have no stable tracked location and are not audited by the default; audit them with `audit --artifact <path>` or through the selfhost backend subset suite. This keeps the conformance default green and deterministic on a clean tree.

## Commands

From the repository root:

```sh
# 1. Self-tests: synthetic signed positive fixture, tamper, negative matrix,
#    source scan, clean-environment harness (45 checks).
python3 scripts/audit-selfcontained.py self-test
# No-argument wrapper default: same self-test (used by run-conformance.py).
python3 tests/selfcontained-audit/run_selfcontained_audit.py

# Same through the suite-style wrapper.
python3 tests/selfcontained-audit/run_selfcontained_audit.py self-test

# 2. Audit one or more Mach-O artifacts.
python3 scripts/audit-selfcontained.py audit \
  --artifact <path-to-macho> \
  --scan-source <compiler-source-dir> \
  --tamper-exec \
  --json

# 3. Source-only scan.
python3 scripts/audit-selfcontained.py scan --source selfhost/backend --json

# 4. Audit a candidate compiler, then compile and run a fixture in a stripped
#    environment, audit the produced application and compare its output.
python3 scripts/audit-selfcontained.py compile-run \
  --compiler <candidate-compiler-binary> \
  --fixture examples/hello.themis \
  --expect-exit 42 \
  --scan-source <compiler-source-dir> \
  --json
```

Exit status is `0` when all requested checks pass, `1` when a check fails, and `2` for usage or missing input. `--json` output is deterministic (sorted keys, no timestamps, no temporary paths).

### Prototype validation commands

The prototype's generator and artifacts are generated, not committed. Build them with the backend stream's runner, then audit the target with this independent tool:

```sh
# Template mode (message + exit code).
python3 scripts/run_macho_backend.py --out-dir <out-dir>
python3 scripts/audit-selfcontained.py audit \
  --artifact <out-dir>/out.macho \
  --scan-source selfhost/backend \
  --tamper-exec --json

# TIR mode (themis_main() -> Int constant return).
compiler/target/release/themis-lower --json <source.themis> > <out-dir>/input.tir.json
python3 scripts/run_macho_backend.py --tir <out-dir>/input.tir.json --out-dir <out-dir>
python3 scripts/audit-selfcontained.py audit \
  --artifact <out-dir>/out.macho \
  --scan-source selfhost/backend --json
```

The prototype's `macho_emit` is a bootstrap seed harness, not a self-contained compiler: it is built with the host-runtime archive and writes the target bytes returned by the Themis emitter. Auditing it with `--compiler` or `--artifact` is expected to fail until the backend can build itself; that failure is the documented R9.3 gap, not a defect in the audit.

The clean-environment harness can already exercise the seed emitter on TIR mode (no source compiler exists yet):

```sh
python3 scripts/audit-selfcontained.py compile-run \
  --compiler <out-dir>/macho_emit \
  --fixture <tir.json> \
  --compile-arg=--tir --compile-arg='{source}' --compile-arg='{output}' \
  --expect-exit 42 --no-tamper --json
```

The harness and the produced-artifact audit pass. The compiler audit fails because the seed links `Security`, `CoreFoundation` and `libSystem` and the Rust host runtime. Overall exit is therefore `1`; inspect `harness.ok` and `compiler_audit.errors` separately in JSON. `--compile-arg` values that begin with `-` require the `=` form (`--compile-arg=--tir`).

## What the audit checks

**Mach-O artifact** (stdlib parser in `scripts/audit-selfcontained.py`; no `otool`/`nm` dependency):

- arm64 `MH_EXECUTE`, `MH_NOUNDEFS|MH_DYLDLINK|MH_TWOLEVEL|MH_PIE`;
- `LC_LOAD_DYLINKER` exactly `/usr/lib/dyld`, `LC_MAIN`, `LC_BUILD_VERSION` with macOS platform, `LC_CODE_SIGNATURE`;
- no `LC_UNIXTHREAD` static image; no `LC_LOAD_DYLIB`, `LC_LOAD_WEAK_DYLIB`, `LC_REEXPORT_DYLIB`, `LC_LAZY_LOAD_DYLIB` or `LC_LOAD_UPWARD_DYLIB` unless explicitly allowlisted for a Tier B application;
- `__PAGEZERO` (4 GiB, no access), `__TEXT` at `0x100000000` with a `__text` section, read/execute protections, `filesize == vmsize`, 16 KiB alignment; `__LINKEDIT` read-only containing the signature; no write+execute segment; segments in file range; entry point inside an executable section;
- `LC_CODE_SIGNATURE`: 16-byte aligned, inside `__LINKEDIT`, CodeDirectory v2.0.4 or later, ad-hoc flag, SHA-256, 4096-byte hash pages, main-binary exec flag, code limit equal to the signature offset, and recomputed page hashes (final partial page hashed raw);
- undefined symbols from the Mach-O symbol table (`N_UNDF`); any undefined symbol fails unless Tier B `--allow-undefined` is given. No symbol table is accepted (a stripped zero-import image), as is the prototype target;
- static artifact string scan for tool/runtime markers (`clang`, `codesign`, `LLVM`, `stage0`, `themis-build`, `themis-lower`, `themis-llc`, `tir-check`, `tir-verify`, `/usr/bin/clang`, `/usr/bin/ld`, `/usr/bin/as`, `/usr/bin/codesign`, `/usr/bin/python*`, `libthemis_host_runtime`, `libSystem`, `Security.framework`, `CoreFoundation.framework`) and process-invocation markers (`execve(`, `posix_spawn(`, `system(`, `popen(`, `fork(`, `dlopen(`, `subprocess`, `Command::new`);
- `codesign --verify --strict --verbose=2` must pass; a tampered copy (one bit flipped in `__text`) must be rejected by `codesign`, and with `--tamper-exec` must also fail at execution.

**Source scan** (`scan` or `--scan-source`):

- scans `.themis`, `.c`, `.h`, `.cc`, `.cpp`, `.rs`, `.s`, `.S`, `.py`, `.sh` files; comments are stripped before matching;
- finds process/tool invocation tokens: `execve`/`execv*`, `posix_spawn*`, `system(`, `popen(`, `fork`/`vfork`, `dlopen`/`dlsym`, `subprocess`, `Command::new`, `os/exec`, `child_process`, `spawnSync`;
- finds tool/runtime markers: `clang`, `codesign`, `LLVM`, `stage0`, `themis-build`, `themis-lower`, `themis-llc`, `tir-check`, `tir-verify`, `libthemis_host_runtime`, `/usr/bin/clang`, `/usr/bin/ld`, `/usr/bin/as`, `/usr/bin/codesign`, `/usr/bin/python*`, `libSystem`, `Security.framework`, `CoreFoundation.framework`;
- `--exclude-source` removes generated/vendor/test paths; `--allow-source-token` accepts a named token. A missing path is a finding.

**Clean-environment compile and run** (`compile-run`):

- audits the compiler itself as Tier A0 (no dylib/undefined/string allowlist applies to the compiler);
- copies the fixture into a clean work directory, creates an empty `PATH` directory, and sets only `PATH`, `HOME`, `TMPDIR`, `LANG`, `LC_ALL` and `TZ`; stage0, clang, ld, as, codesign and Python are not resolvable through `PATH`;
- invokes the compiler with the template args (default `{source} -o {output}`; placeholders `{source}`, `{output}`, `{workdir}`, `{abs_source}`, `{abs_output}`);
- audits the produced Mach-O (with the Tier B allowlist), runs it directly with no launcher, and compares exit status, stdout and stderr exactly;
- reports the clean-environment facts and the compile/run outputs; temporary work-directory paths are normalized to `<workdir>`.

**Tier B allowlist example** (application artifacts only; the compiler is never allowlisted):

```sh
python3 scripts/audit-selfcontained.py audit \
  --artifact <app> \
  --allow-dylib Security --allow-dylib CoreFoundation --allow-dylib libSystem
```

## How R9.1 and later use it

| Stage | Use |
|---|---|
| R9.1 direct backend | `audit --artifact <backend-output>` and `scan --source <compiler-source>` for the template and TIR artifacts; `--tamper-exec` records kernel rejection. This is the current prototype milestone. |
| R9.2 runtime/CLI | `compile-run --compiler <C0 or stage0-built driver>` once a source compiler CLI exists; audit the produced application and its output. Until then, the seed emitter can only be exercised in TIR/template mode. |
| R9.3 first self-contained compiler | `compile-run --compiler <C1>` with `examples/hello.themis` and the declared corpus; `audit --artifact <C1>` must pass with no allowlist; a self-compile wrapper should then run C1 -> C2 -> C3 and compare hashes. This toolkit does not drive the self-compile loop itself. |
| R9.4-R9.6 capabilities/imports/full V1 | `audit` with the declared Tier B allowlist; `compile-run` on fixtures from the corpus; `--scan-source` on the released compiler's source tree (exclude stage0, tests, build scripts and generated files). |
| R9.7 release audit | Self-tests plus artifact audits plus clean-VM execution. The clean VM and independent review are still required; PATH stripping alone is not the gate. |

The self-test suite covers the audit's own positive and negative behavior with synthetic fixtures: signed/unsigned, missing or wrong dylinker, missing `LC_MAIN` or build version, static `LC_UNIXTHREAD`, wrong CPU/filetype, missing pagezero, unaligned text, RWX text, missing linkedit, forbidden or allowlisted dylib, undefined symbol, tool string, tampered code, source tokens, comment stripping, clean `PATH`, harness compile/run, clang-by-PATH rejection and output mismatch. It does not validate a real compiler.

## Honest limits and non-claims

- **No clean VM yet.** `PATH` stripping and a clean work directory are not an isolation boundary. Absolute paths (`/usr/bin/clang`, `/bin/cp`), shebang interpreters (`#!/usr/bin/python3`), statically linked or embedded tools, direct syscalls and tools in other directories remain possible. The harness's own fake-compiler self-test deliberately uses `/bin/cp` and shows this limit. A clean macOS VM with no stage0, Rust, Python, LLVM, clang or Themis installation is required for the release claim.
- **No syscall tracing or proof.** The tool cannot prove that a compiler never calls `execve` or another syscall. Source and artifact string scans are lexical heuristics with false positives and false negatives; they supplement, not replace, review and clean-VM evidence.
- **No full language or R9 acceptance.** This toolkit validates artifact shape, dependency declarations, signature/tamper behavior, source tokens and one compile+run fixture. It does not run the language corpus, the self-compile fixed point, the stdlib suite or the import suite. Passing it is necessary, not sufficient, for R9.
- **Prototype status.** Template and TIR target artifacts pass the independent audit (16,640 bytes; hashes in `RESULTS.md`); the emitter seed does not. The generator path still uses `macho_driver.c`, the Rust host-runtime archive, stage0 `themis-build` and clang to build the emitter; the emitter is not yet a source compiler; TIR input is produced by stage0 during this spike. R9.3 has not been reached.
- **`codesign` is an audit tool.** It is used only for `--verify --strict` and tamper checking; it is not linked or invoked by a candidate compiler. The tool requires a macOS host for signature verification; `--skip-codesign` is available for parser-only development but is not acceptance evidence.
- **Tier B is not the strict target.** Allowing `Security`, `CoreFoundation` or `libSystem` records an OS-service dependency; the compiler itself remains Tier A0 and is never allowlisted. Tier B does not establish the Tier A claim for those capabilities.
- **No independent audit.** The tool and fixture builder are part of the implementation evidence, not an independent reviewer. Final R9.7 evidence still needs the TCB manifest, provenance, clean-VM runs and independent review.

## Self-test output

`python3 scripts/audit-selfcontained.py self-test` prints one `PASS` or `FAIL` line per check and a `SUMMARY: N passed, M failed` line. On the recorded host (macOS 27.3.1 arm64) the suite is 45 passed, 0 failed. The no-argument wrapper default prints the same suite and exits 0; `scripts/run-conformance.py --only selfcontained-audit` reports one of one suites passed. The recorded run and current prototype gaps are in [`RESULTS.md`](RESULTS.md).
