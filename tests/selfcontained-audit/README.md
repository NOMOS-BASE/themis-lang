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

Current 2279360 status (Option A S5): C0' is the stage0-built Option A compiler executable at `<dir>/option-a-compiler`, now **814,400 B**, SHA-256 `c91e0db774da506fc1d4cf9c924dffa8c0b5e84d44828d2288f8b8a773d60ade` (source S `selfhost/selfcontained/option_a/compiler.themis`, 94,955 B / 1,770 lines / 238 functions; stage0/clang seed, non-gating). S5 adds records/assignment/type tracking and fixes the S4 SIGSEGV on source S: `C0' compile S` now exits **1 cleanly with no artifact** (`self_source_clean_fail` regression). Layout/startup are untouched: small 16,640 B targets keep the S3/S4 hashes (ret42/hello `d1ef766a...`), and big 1,064,960 B targets keep `hello_write 0b9da892...`, `text_concat 23c75066...` plus new record targets. New big hashes: records_simple `6e6a30ce2380ae06...`, records_mut `c2e4743f0909bdf1...`, records_text `b639fb0d4b65e1a4...` (exit 42, stdout `ok!`), records_nested `16b8218e19ab27a4...`, records_copy `59ebf1fd4c96119a...`. Independent audit: **8/8 S5 positive targets PASS** (5 new record targets + ret42/hello_write/text_concat), 0 source findings, all Tier A0, tamper killed (`-9`). `run_option_a_s5_test.py` **16/16** (8 positive + 8 fail-closed negatives incl. `neg_record_missing` and clean source-S failure); S4 **23/23**, S3 **17/17**, S2 **5/5**. C0' audit remains non-gating (5 expected seed findings: 1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols). Real `option-a --compile-only` with the new C0' and a manifest of records_text/hello_write/text_concat **passes**: C1 `b639fb0d...` for records_text plus unchanged `0b9da892...`/`23c75066...`, C0' apps audit PASS with exit 42/stdout `ok!`, 12/`hello themis`, 4/`abcd`. Compile-only with source S now fails at C0' -> C1 cleanly (`COMPILE-FAIL`, compiler exited 1, no artifact). Full `option-a` with records_text source: C1 audit PASS, then `COMPILE-FAIL` at C1 -> C2 (C1 exits 42). The old driver pin remains 1,372,224 B, SHA-256 `95cd0fd5aba891329d11259984f52064d031e2c5f10f8917d8bca454ad34845b`; driver-source figures unchanged; S5 changes only the Option A compiler source. S5 is still not self-compile: G lacks match lowering, Text content equality (currently pointer compare and not yet fail-closed), Text params/returns ABI, bitwise builtins, argv/fs runtime, string escapes, nested field assignment and a bump-heap record allocator. No C1/C2/C3 claim exists.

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

## Bootstrap chain verifier

[`scripts/run_selfcontained_chain.py`](../../scripts/run_selfcontained_chain.py) is the independent chain harness for R9.3. It takes a starting compiler (`--c0`), compiler source (`--source`), optional stage0 provenance (`--stage0`) and optional prebuilt expectations (`--c1`, `--c2`, `--c3`), then:

1. hashes stage0 and audits it non-gating, audits C0 non-gating as the seed compiler, and scans the compiler source for external tool invocation tokens;
2. runs C0 -> C1, C1 -> C2 and C2 -> C3 through the compile contract below, auditing C1, C2 and C3 strictly with `scripts/audit-selfcontained.py`;
3. compares produced bytes with expected hashes and requires C1 == C2 == C3 (the fixed point);
4. compiles each fixture with C0, C1, C2 and C3, audits every produced application, executes it directly in a stripped environment and compares exit status, stdout and stderr;
5. records provenance (tool hashes, git revision and dirty flag, host, input and artifact hashes), graph nodes/edges, audits, clean-env facts and errors; fails closed on a compile failure, audit failure, forbidden dependency, external tool token, hash mismatch, fixed-point mismatch or application output mismatch.

### Compiler CLI contract expected from selfhost-dev

```text
<compiler> compile <source> -o <output>
```

- `<source>` is exactly one path: a Themis source file or a source directory. The chain copies it into a clean work directory as `source.themis` or `source/`; the output must not depend on the original path.
- `<output>` is a native arm64 Mach-O executable: the next compiler for compiler-source input, or the application for fixture input.
- Exit 0 means success; stdout is not required on success; stderr is for diagnostics only. Do not create the output on failure.
- The compiler must not invoke clang, ld, as, codesign, Python, stage0, LLVM, the host runtime or any other subprocess. It must not require repository files, environment variables or network access.
- Tier A0 applies: no `LC_LOAD_DYLIB`. C1, C2, C3 and applications are strict. Stage0 and C0 are seed inputs: their audits are recorded but non-gating, because a transitional seed compiler may still run on the legacy host runtime.
- `--compile-arg` appends optional extra arguments after `-o <output>`; the default contract uses none. Values beginning with `-` need `--compile-arg=...`.

Current prototype status: 2279360 S5 provides the stage0-built Option A C0' (`<dir>/option-a-compiler`, 814,400 B, `c91e0db7...`) with records/assignment/type tracking; small targets stay 16,640 B and big targets are 1,064,960 B. `run_option_a_s5_test.py` is 16/16 (8 positive + 8 fail-closed negatives), S4 23/23, S3 17/17, S2 5/5; the S4 SIGSEGV on source S is fixed (`compile S` exits 1 with no artifact). `option-a --compile-only` with the new C0' and records_text/hello_write/text_concat via a fixture manifest passes with unchanged C1 `b639fb0d...`/`0b9da892...`/`23c75066...`; compile-only with source S fails cleanly (`COMPILE-FAIL`, exit 1, no artifact). Full `option-a` with records_text source: C1 audit PASS, then `COMPILE-FAIL` at C1 -> C2 (C1 exits 42) because C1 is a record app, not a compiler. S5 still cannot compile S: match lowering, Text content equality (not yet fail-closed), Text params/returns ABI, bitwise builtins, argv/fs runtime, string escapes, nested field assignment and bump-heap record allocation remain; S6 is the next self-compile attempt. C0' remains stage0/clang-built seed, non-gating (5 seed findings). Old C0 driver path also remains: hello 66,560 B `647353c1...`; old full chain stops at C1 -> C2. No C1/C2/C3 claim; limits in [the self-contained C0 README](../../selfhost/selfcontained/README.md) and [`OPTION-A.md`](../../selfhost/selfcontained/OPTION-A.md).

### Chain commands

```sh
python3 scripts/run_selfcontained_chain.py self-test
python3 scripts/run_selfcontained_chain.py run \
  --stage0 <stage0-path> \
  --c0 <candidate-c0> \
  --source <compiler-source-file-or-dir> \
  --fixture examples/hello.themis \
  --output-dir <dir> \
  [--c1 <expected-c1> --c2 <expected-c2> --c3 <expected-c3>] \
  [--report chain.json] [--json]
```

- `--c1`/`--c2`/`--c3` compare generated bytes with prebuilt artifacts. When they are absent, C1/C2/C3 equality is the fixed-point check.
- `--fixture-manifest` accepts `{"schema": "themis.selfcontained_chain.fixtures.v1", "fixtures": [{"name", "source", "expect_exit", "expect_stdout", "expect_stderr", "args"}]}`; fixture source paths are relative to the manifest. Without `--fixture` or a manifest, the default is `examples/hello.themis` with exit 42 and empty output.
- `--allow-dylib`, `--allow-undefined` and `--allow-string` apply to applications only; compilers never get an allowlist.
- `--report` writes deterministic JSON. The report's `evidence_class` is `candidate-chain` and `release_evidence` is always false: a green chain is not a release claim.
- `--output-dir` keeps `C1.macho`, `C2.macho`, `C3.macho` and `apps/<fixture>.<stage>.macho`. Without it, artifacts are temporary and only hashes and audits are recorded.
- No arguments runs `self-test` (mock compilers) for convenience; it is not a chain run.
- `--compile-only` stops after C0 -> C1 and its strict audit; it compiles and runs fixtures with C0 only, sets `mode: compile-only`, `evidence_class: c0-compile-only`, `chain.complete: false` and `chain.fixed_point: null`, and is a partial R9.1/R9.2 record only. It is not a chain result and does not execute C1 as a compiler.

Current 274f6d5 partial record (old C0 driver, source and fixture `examples/hello.themis`):

```sh
python3 scripts/run_selfcontained_chain.py run --compile-only \
  --c0 <driver-dir>/themis-driver \
  --source examples/hello.themis \
  --fixture examples/hello.themis \
  --output-dir <dir> --report compile-only.json
```

Result at this record: `RESULT: PASS`, `MODE: compile-only`, `EVIDENCE: c0-compile-only (mock=False, release_evidence=False)`, `CHAIN: complete=False fixed_point=None stop_reason=compile-only`; C0 -> C1 compile exit 0, C1 SHA-256 `647353c1...`, C1 audit PASS, C0 fixture app audit PASS and exit 42; no C2/C3 files. The full `run` without `--compile-only` returns exit 1 at C1 -> C2 (`COMPILE-FAIL`, C1 exits 42), which is the correct fail-closed result. Neither run is C1/C2/C3 evidence.

### Option A chain mode (`option-a`)

`OPTION-A.md` defines the owner-approved Option A bootstrap loop: C0' is the stage0-built executable of the compact Option A compiler source S itself; C0' runs its own deterministic codegen G on S to produce C1; C1 runs G on S to produce C2, then C3. C1/C2/C3 must be byte-identical, Tier A0 clean and pass strict audits. The old b15b8fd driver remains a reference/baseline and is not C0'.

```sh
python3 scripts/run_selfcontained_chain.py option-a \
  --stage0 <stage0-tools> \
  --c0 <stage0-built-option-a-compiler> \
  --source <Option-A-source-S> \
  --fixture examples/hello.themis \
  --output-dir <dir> [--report option-a-chain.json]
```

Expected CLI contract for C0' and C1/C2/C3:

```text
<C0'> compile <source> -o <output>
```

argv[1] is literally `compile`; `<source>` is one Option A source file or source directory (`--source` is S for self-compile, or a fixture); `<output>` is a native arm64 Mach-O executable. Exit 0 on success; stdout not required; stderr diagnostics only. C0' is a stage0/clang-built seed: its audit is recorded but non-gating. C1, C2, C3 and every produced application are strict Tier A0; C1/C2/C3 never receive a dependency allowlist. The fixed point requires C1 == C2 == C3; expected `--c1/--c2/--c3` may be compared. Report values: `bootstrap.kind: option-a`, `evidence_class: option-a-candidate-chain`, `release_evidence: false`; `--compile-only` yields `evidence_class: option-a-c0-compile-only` and `chain.complete: false`. The verifier's `self-test` covers this mode with mock compilers only (`evidence_class: option-a-mock`); `option-a` CLI output is candidate-chain evidence and is not a C1/C2/C3 claim.

S5 (2279360) has landed: C0' is `<dir>/option-a-compiler` (814,400 B, `c91e0db7...`) from `scripts/build_option_a_compiler.py`; argv[1] is literally `compile`, no subcommand word or flags. It adds records/assignment/type tracking; small targets stay 16,640 B and big targets 1,064,960 B (hello_write `0b9da892...`, text_concat `23c75066...`; new record targets records_simple `6e6a30ce...`, records_mut `c2e4743f...`, records_text `b639fb0d...`, records_nested `16b8218e...`, records_copy `59ebf1fd...`). The chain accepts any audited size and does not hardcode 16,640. Real `option-a --compile-only` with C0' and a manifest of records_text/hello_write/text_concat: PASS, `MODE: compile-only`, `BOOTSTRAP: option-a`, `EVIDENCE: option-a-c0-compile-only (mock=False, release_evidence=False)`, `CHAIN: complete=False fixed_point=None stop_reason=compile-only`; C1 `b639fb0d...`/`0b9da892...`/`23c75066...` strict audit PASS; C0' apps audit PASS with exit 42/stdout `ok!`, 12/`hello themis`, 4/`abcd`; no C2/C3. The S4 SIGSEGV on source S is fixed: `C0' compile S` exits 1 with no artifact, and compile-only with source S reports `COMPILE-FAIL` (compiler exited 1). Full `option-a` with records_text source: exit 1 at C1 -> C2 (`COMPILE-FAIL`, C1 exits 42); `chain.complete=false`, `produced=["c1"]`. C0' audit is non-gating (5 expected seed findings: 1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols). Option A A-0 uses recursion only (no loops); the seed runtime API is raw-pointer based. No C1/C2/C3 claim.

### Chain mock self-test (not C1/C2/C3 evidence)

```sh
python3 scripts/run_selfcontained_chain.py self-test
```

Result at this record: 26 passed, 0 failed. The mock compiler is a self-contained signed arm64 Mach-O built by stdlib code in the verifier: with no arguments it exits 42; with `compile <source> -o <out>` it copies itself to the output using raw open/read/write/close syscalls. A shell C0 copies that mock; C1, C2 and C3 are the mock and are audited strictly; applications produced by every stage are the mock and exit 42. The self-test covers the green chain, fixed point, C0/stage0 non-gating seed audits, expected-hash mismatch, unsigned C1, forbidden-dylib C1, source-scan token, clang-by-PATH seed failure, fixture output mismatch, no-stage0 self-reproduction shape, compile-only partial mode, option-a bootstrap labelling and deterministic reports. **Mock/self-test output is plumbing evidence only and must never be cited as C1/C2/C3 or release evidence.**

## How R9.1 and later use it

| Stage | Use |
|---|---|
| R9.1 direct backend | `audit --artifact <backend-output>` and `scan --source <compiler-source>` for the template and TIR artifacts; `--tamper-exec` records kernel rejection. This is the current prototype milestone. |
| R9.2 runtime/CLI | `compile-run --compiler <C0 or stage0-built driver>` once a source compiler CLI exists; audit the produced application and its output. Until then, the seed emitter can only be exercised in TIR/template mode. |
| R9.3 first self-contained compiler | `run_selfcontained_chain.py run --c0 <C0> --stage0 <seed> --source <compiler-source> --c1/--c2/--c3 <prebuilt>` runs C0 -> C1 -> C2 -> C3, audits every compiler and application, executes apps and checks the fixed point; `compile-run --compiler <C1>` remains the single-fixture clean-env check. |
| R9.4-R9.6 capabilities/imports/full V1 | `audit` with the declared Tier B allowlist; `compile-run` on fixtures from the corpus; `--scan-source` on the released compiler's source tree (exclude stage0, tests, build scripts and generated files). |
| R9.7 release audit | Self-tests plus artifact audits plus clean-VM execution. The clean VM and independent review are still required; PATH stripping alone is not the gate. |

The self-test suite covers the audit's own positive and negative behavior with synthetic fixtures: signed/unsigned, missing or wrong dylinker, missing `LC_MAIN` or build version, static `LC_UNIXTHREAD`, wrong CPU/filetype, missing pagezero, unaligned text, RWX text, missing linkedit, forbidden or allowlisted dylib, undefined symbol, tool string, tampered code, source tokens, comment stripping, clean `PATH`, harness compile/run, clang-by-PATH rejection and output mismatch. It does not validate a real compiler.

## Clean-VM and clean-env recipe

The chain runs every compiler and application in a clean work directory with `PATH` set to one empty directory and only `PATH`, `HOME`, `TMPDIR`, `LANG`, `LC_ALL` and `TZ` in the environment; it records this per step. `PATH` stripping is not isolation: absolute paths, shebang interpreters, direct syscalls and tools in other directories can bypass it. A release claim needs the following.

**What must be absent from the compiler/application environment**

- stage0 binaries and directories (`themis-lower`, `themis-build`, `tir-check`, `themis-llc`, `tir-verify` and the Stage 0 tree), `compiler/target`, `compiler/crates`, the Rust host-runtime archive, the C launcher and the C startup object;
- clang, ld, as and Xcode/Command Line Tools (or any other assembler, linker or compiler), Rust/cargo, LLVM, Python/ruby/node/perl and other interpreters as compiler dependencies;
- any installed Themis compiler/runtime, Themis standard library, LLVM libraries, `libSystem`/`Security`/`CoreFoundation` for Tier A, network services and repository checkout paths.
- The audit host or audit VM needs Python 3 and `codesign` to run this verifier and `codesign --verify`. Those are audit tools, not compiler dependencies. For the strongest check, execute the produced compiler/application on a second VM with no Python or codesign and orchestrate/audit from the audit host.

**Recipe (not yet run)**

1. On the build host, run the full chain and keep its report and artifacts:

   ```sh
   python3 scripts/run_selfcontained_chain.py run \
     --stage0 <stage0> --c0 <C0> --source <compiler-source> \
     --fixture examples/hello.themis --output-dir <chain-dir> --report chain.json
   ```

   Record C1/C2/C3 hashes and check that C1 == C2 == C3.
2. Provision clean VM A with the minimum supported macOS 14.x and current macOS (arm64), no Xcode/Command Line Tools, no Rust, no stage0, no Themis installation and no repository checkout. Copy only the verifier scripts, the self-contained compiler (use C1 as the starting compiler), the compiler source and the fixture.
3. In VM A run self-reproduction from the self-contained compiler, with no stage0:

   ```sh
   python3 scripts/run_selfcontained_chain.py run \
     --c0 <C1> --source <compiler-source> --fixture examples/hello.themis \
     --output-dir <vm-dir> --report vm-chain.json
   ```

   Require `ok: true`, C1/C2/C3 equality, strict audits on every produced compiler and application, application output matches, and clean-env facts all false.
4. Verify absence explicitly: `command -v clang ld as rustc cargo themis-build themis-lower` must produce no hits; `xcrun --find clang` must fail; no `compiler/` or stage0 path is present; `otool -L` on produced binaries is empty; `codesign --verify --strict` passes.
5. Provision clean VM B with no Python and no `codesign` (or no developer tools at all). Copy only a produced compiler and application, run them directly there and compare exit/stdout/stderr with the audit-host record. Use the audit host for dependency and signature evidence. This closes the gap that `PATH` stripping alone cannot.
6. Record OS versions, artifact hashes, chain report, absence-check output and audit results. Passing this recipe is required before a R9 release claim; no clean VM has been run at this record.

## Honest limits and non-claims

- **No clean VM yet.** `PATH` stripping and a clean work directory are not an isolation boundary. Absolute paths (`/usr/bin/clang`, `/bin/cp`), shebang interpreters (`#!/usr/bin/python3`), statically linked or embedded tools, direct syscalls and tools in other directories remain possible. The harness's own fake-compiler self-test deliberately uses `/bin/cp` and shows this limit. A clean macOS VM with no stage0, Rust, Python, LLVM, clang or Themis installation is required for the release claim.
- **No syscall tracing or proof.** The tool cannot prove that a compiler never calls `execve` or another syscall. Source and artifact string scans are lexical heuristics with false positives and false negatives; they supplement, not replace, review and clean-VM evidence.
- **No full language or R9 acceptance.** This toolkit validates artifact shape, dependency declarations, signature/tamper behavior, source tokens, one compile+run fixture and, in the chain verifier, a synthetic mock chain. It does not run the language corpus, the real self-compile fixed point, the stdlib suite or the import suite. Passing it is necessary, not sufficient, for R9.
- **Mock chain self-tests are not C1/C2/C3 evidence.** The chain self-test uses self-contained mock compilers and a shell C0. Its green chain proves the verifier's plumbing and fail-closed checks; it must never be cited as evidence that C0/C1/C2/C3 exist or that a compiler reproduces itself. The report labels it `evidence_class: mock-self-test`, `mock: true`, `release_evidence: false`.
- **The real chains are blocked on compiler self-compile.** The old driver implements `compile` for a subset, but C1 is the hello application; the Option A S5 C0' implements records/assignment/type tracking and a 1 MiB layout, but `compile S` exits 1 with no artifact because G still lacks match lowering, Text content equality, Text params/returns ABI, bitwise builtins, argv/fs runtime, string escapes, nested field assignment and a bump-heap record allocator; even records_text produces an app, not a compiler. Both full chains fail closed at C1 -> C2 with `COMPILE-FAIL`. Option A `--compile-only` is a labelled partial pass only. S6 must complete G and self-compile; C1==C2==C3 remains required before any C1/C2/C3 claim. No real C1/C2/C3 artifacts exist.
- **Prototype status.** Template and TIR target artifacts pass the independent audit (16,640 bytes; hashes in `RESULTS.md`); the emitter seed does not. The generator path still uses `macho_driver.c`, the Rust host-runtime archive, stage0 `themis-build` and clang to build the emitter; the emitter is not yet a source compiler; TIR input is produced by stage0 during this spike. R9.3 has not been reached.
- **`codesign` is an audit tool.** It is used only for `--verify --strict` and tamper checking; it is not linked or invoked by a candidate compiler. The tool requires a macOS host for signature verification; `--skip-codesign` is available for parser-only development but is not acceptance evidence.
- **Tier B is not the strict target.** Allowing `Security`, `CoreFoundation` or `libSystem` records an OS-service dependency; the compiler itself remains Tier A0 and is never allowlisted. Tier B does not establish the Tier A claim for those capabilities.
- **No independent audit.** The tool and fixture builder are part of the implementation evidence, not an independent reviewer. Final R9.7 evidence still needs the TCB manifest, provenance, clean-VM runs and independent review.

## Self-test output

`python3 scripts/audit-selfcontained.py self-test` prints one `PASS` or `FAIL` line per check and a `SUMMARY: N passed, M failed` line. On the recorded host (macOS 27.3.1 arm64) the suite is 45 passed, 0 failed. The no-argument wrapper default prints the same suite and exits 0; `scripts/run-conformance.py --only selfcontained-audit` reports one of one suites passed. `python3 scripts/run_selfcontained_chain.py self-test` is a separate mock-chain suite and prints its own summary (26 passed, 0 failed at this record) with the warning `MOCK SELF-TEST ONLY: not C1/C2/C3 or release evidence.` The recorded run and current prototype gaps are in [`RESULTS.md`](RESULTS.md).
