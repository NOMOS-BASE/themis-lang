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

Current S28 status (working tree based on ce5982a + S28 fix): C0' is `1,180,544 B`, SHA-256 `53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77` (stage0/clang seed, non-gating); source S `selfhost/selfcontained/option_a/compiler.themis` is **122,507 B / 2,203 lines / 272 functions**. S28 fixes three G bugs found while auditing S27: (1) `g_if_build` never loaded a bare Bool condition variable before `cbz`, so `if okall then` / `if tctx_big then` tested stale `x0`; it now emits `ldr x0,[cs.rv]` and `g_if_then`/`g_if_else` bases are shifted by 4; (2) `g_emit_arg`'s large-slot Text fallback encoded `add xk, xzr, xk` (absolute offset, fault at `0x14f0` in `g_match_branch`) instead of `add xk, sp, xk`; (3) wide layout shrunk to stride 16384 / maxf 280 (hbase 4,587,536; `__TEXT` 4,718,592; `__LINKEDIT` vmaddr 4,299,685,888 fileoff 4,718,592 vmsize/filesize 49,152; CD 36,963; SB 36,983; sig 49,152; 1,152 SHA pages; target 4,767,744) and `g_match_branch` split into `g_match_branch` + `g_match_branch_mid` to fit 16 KiB slots, cutting C1's compile-S peak RSS from ~2.8 GB (OOM) to ~2.5-2.7 GB and runtime to ~20 s. **Real Option A chain now PASSES**: C0' compiles S to **C1 4,767,744 B SHA-256 `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613`**; C1 compiles S to C2 and C2 compiles S to C3, all **byte-identical**; independent Tier A0 audit passes on C1/C2/C3 (codesign strict, tamper killed `-9`, 0 findings). C1 in a stripped env compiles ret42/hello_write/text_concat to audited targets; ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, call_record_arg `60fc232b...`, records_simple unchanged; targets whose sources exercise Bool-variable `if` conditions changed as expected (argv_fs `695a235c...`, match_slice `4294649e...`, text_abi `42a6b34d...`, match_if_expr `83a73311...`, text_eq `27e52b88...`). All S2-S8 suites are green (5/17/23/16/18/21/20), S11 **14/14**; `option-a` full chain reports `RESULT: PASS`, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, C0 `53a9a77d...`, C1=C2=C3 `c695bc46...`, fixtures hello_write/text_concat/call_record_arg/argv_fs pass. C0' audit remains non-gating with 5 expected seed findings. This is candidate-chain evidence only: C0' is stage0-built and release_evidence is false. Independent release-grade audit and clean-env qualification at S28 are recorded in [docs/design/option-a-c1-audit.md](../../docs/design/option-a-c1-audit.md) and RESULTS section 30: fresh C0' build, real chain, independent Tier A0/codesign/tamper/source-scan audits, stripped-env reproduction (empty PATH, isolated HOME/TMPDIR; no clang/ld/codesign/Python/stage0 resolvable; C0'->C1 7.08 s, C1->C2 21.59 s, C2->C3 21.43 s; peak RSS 2.08/2.62/2.35 GB), and fixture behavior across C0'/C1/C2/C3. R1-R6 pass; independent external sign-off (R7) and clean-VM/hidden-dependency closure (R8) remain pending. Known limits: C1 compile-S still peaks at ~2.5-2.7 GB RSS (O(n^2) code accumulation; bump-heap allocation and string escapes remain). Recommendation: candidate/experimental C1 subset only; no full V1 or release_evidence claim.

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

Current prototype status: S28 emits a 4,767,744-byte wide C1 (`c695bc46...`) that passes Tier A0 audit; C1 compiles S to an identical C2 and C2 to an identical C3, and the real `option-a` chain reports `RESULT: PASS`, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`. S2-S8/S11 suites are green (S11 14/14); ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...` targets are unchanged; Bool-var-if targets changed (argv_fs `695a235c...`, match_slice `4294649e...`, text_abi `42a6b34d...`). C0' is stage0-built `53a9a77d...` (1,180,544 B); release_evidence is false and clean-VM/independent release audit remain outstanding. C1 compile-S still peaks ~2.5-2.7 GB RSS; bump-heap allocation and string escapes remain. Old C0 driver path also remains: hello 66,560 B `647353c1...`; old full chain stops at C1 -> C2. Limits in [the self-contained C0 README](../../selfhost/selfcontained/README.md) and [`OPTION-A.md`](../../selfhost/selfcontained/OPTION-A.md).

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

S28 has landed: C0' `53a9a77d...` (1,180,544 B); S 122,507 B / 2,203 lines / 272 functions. Fixes: g_if_build loads a bare Bool condition into x0 before cbz (branch bases shifted +4); g_emit_arg large-slot Text fallback uses `add xk, sp, xk` (0x8B2063E0+k*0x10001); wide geometry stride 16384 / maxf 280 / H 4,587,536 / target 4,767,744 and g_match_branch split into two helpers. C0' compiles S to C1 `c695bc46...` (4,767,744 B), C1 -> C2 -> C3 byte-identical; independent Tier A0 audit passes on C1/C2/C3 (codesign strict, tamper -9, 0 findings); real `option-a` full chain PASS, `CHAIN: complete=True fixed_point=True`, evidence `option-a-candidate-chain` (release_evidence false). C1 compiles ret42/hello_write/text_concat in a stripped env to audited targets; unchanged ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, call_record_arg `60fc232b...`; Bool-var-if targets changed (argv_fs `695a235c...`, match_slice `4294649e...`, text_abi `42a6b34d...`, match_if_expr `83a73311...`, text_eq `27e52b88...`). S2-S8 green, S11 14/14. C0' audit non-gating (5 seed findings). Remaining: C1 compile-S peak RSS ~2.5-2.7 GB; clean-VM/independent release audit; bump-heap/string escapes. No release claim.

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
- **The real chains now complete as a candidate bootstrap.** The old driver path still stops at C1 -> C2, but Option A S28 C0' compiles S to C1 `c695bc46...` (4,767,744 B), C1 compiles S to an identical C2, and C2 to an identical C3; all three pass Tier A0 audit and the real `option-a` chain reports PASS with `CHAIN: complete=True fixed_point=True`, evidence `option-a-candidate-chain`, `release_evidence: false`. C0' is stage0/clang-built and non-gating; clean-VM and independent release audit are still required. C1 compile-S still peaks at ~2.5-2.7 GB RSS (O(n^2) code accumulation); bump-heap allocation and string escapes remain. This is candidate-chain evidence, not a release grade or clean-VM claim.
- **Prototype status.** Template and TIR target artifacts pass the independent audit (16,640 bytes; hashes in `RESULTS.md`); the emitter seed does not. The generator path still uses `macho_driver.c`, the Rust host-runtime archive, stage0 `themis-build` and clang to build the emitter; the emitter is not yet a source compiler; TIR input is produced by stage0 during this spike. R9.3 has not been reached.
- **`codesign` is an audit tool.** It is used only for `--verify --strict` and tamper checking; it is not linked or invoked by a candidate compiler. The tool requires a macOS host for signature verification; `--skip-codesign` is available for parser-only development but is not acceptance evidence.
- **Tier B is not the strict target.** Allowing `Security`, `CoreFoundation` or `libSystem` records an OS-service dependency; the compiler itself remains Tier A0 and is never allowlisted. Tier B does not establish the Tier A claim for those capabilities.
- **No independent audit.** The tool and fixture builder are part of the implementation evidence, not an independent reviewer. Final R9.7 evidence still needs the TCB manifest, provenance, clean-VM runs and independent review.

## Self-test output

`python3 scripts/audit-selfcontained.py self-test` prints one `PASS` or `FAIL` line per check and a `SUMMARY: N passed, M failed` line. On the recorded host (macOS 27.3.1 arm64) the suite is 45 passed, 0 failed. The no-argument wrapper default prints the same suite and exits 0; `scripts/run-conformance.py --only selfcontained-audit` reports one of one suites passed. `python3 scripts/run_selfcontained_chain.py self-test` is a separate mock-chain suite and prints its own summary (26 passed, 0 failed at this record) with the warning `MOCK SELF-TEST ONLY: not C1/C2/C3 or release evidence.` The recorded run and current prototype gaps are in [`RESULTS.md`](RESULTS.md).
