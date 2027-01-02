# Self-containment audit toolkit: recorded run

- Date: 2 January 2027 (chain verifier added; sections 1-5 recorded on 1 January 2027)
- Host: macOS 27.3.1 (Darwin 27.3.0), Apple silicon `arm64`; Python 3; `/usr/bin/codesign`
- Commands are run from the repository root. Artifacts are generated and are not committed; `<out-dir>` is a temporary output directory.
- No timestamps, elapsed times or temporary host paths are recorded. The artifact hashes are content hashes and are reproducible from the commands below.

## 1. Self-tests

```sh
python3 scripts/audit-selfcontained.py self-test
```

Result: `SUMMARY: 45 passed, 0 failed`.

The suite builds its own signed arm64 Mach-O fixture with stdlib code in `scripts/audit-selfcontained.py`; it does not use `/tmp/selfhost-spike`, clang, ld or otool. It covers parsing, embedded signature verification, `codesign --verify --strict`, tamper rejection (own hashes, `codesign` and kernel execution), 17 negative artifact mutations, Tier B and string allowlists, source scanning, comment stripping, missing paths, clean `PATH`, the compile+run harness and output mismatch detection. See [`README.md`](README.md) for the coverage list.

No-argument default (the form `scripts/run-conformance.py` invokes):

```sh
python3 tests/selfcontained-audit/run_selfcontained_audit.py
```

Result: `SUMMARY: 45 passed, 0 failed`; exit 0. `python3 scripts/run-conformance.py --only selfcontained-audit` reports `CONFORMANCE SUMMARY: 1/1 suites passed, 0 failed`. Explicit subcommands are forwarded unchanged: `run_selfcontained_audit.py audit --artifact <path> --no-tamper --json` returned exit 0 with `ok: true` for the template target at this record; `run_selfcontained_audit.py scan --source selfhost/backend` returned exit 0 with 2 files and 0 findings. The no-argument default runs the self-test only; generated prototype artifacts are audited explicitly with `audit --artifact` or the selfhost backend subset suite.

## 2. Prototype target artifacts (independent audit)

Prototype commits: `38c032b` (template Mach-O emitter) and `377bae8` (TIR constant-return mode). Build/emit with the backend stream's runner:

```sh
python3 scripts/run_macho_backend.py --out-dir <out-dir>
# and, for TIR mode:
compiler/target/release/themis-lower --json <source.themis> > <out-dir>/input.tir.json
python3 scripts/run_macho_backend.py --tir <out-dir>/input.tir.json --out-dir <out-dir>
```

Then audit with the independent tool:

```sh
python3 scripts/audit-selfcontained.py audit \
  --artifact <template-out-dir>/out.macho \
  --artifact <tir-out-dir>/out.macho \
  --scan-source selfhost/backend \
  --tamper-exec --json
```

| Target | Size | SHA-256 | Audit | `codesign --verify --strict` | Tamper (codesign) | Tamper (execution) |
|---|---:|---|---|---|---|---|
| Template mode | 16,640 | `54b6982b366bb507173d7c13d698c9c01110d3a5c81f4c1ee75e57e08723c934` | PASS | pass | rejected | killed (`-9`) |
| TIR mode (`themis_main` returns 42) | 16,640 | `833e293dd40aaa79cd79aead66736be888e7ec2d35f7e5f20b4db50eef2bee11` | PASS | pass | rejected | killed (`-9`) |

Both targets have: arm64 `MH_EXECUTE`, flags `0x200085`, `__PAGEZERO` / `__TEXT` (one `__text`, code at `0x400`) / `__LINKEDIT`, `LC_BUILD_VERSION` 14.0, `LC_LOAD_DYLINKER` exactly `/usr/lib/dyld`, `LC_MAIN` entryoff `0x400`, `LC_CODE_SIGNATURE` dataoff `0x4000` datasize 256, no `LC_LOAD_DYLIB`, no undefined symbols, and no tool/runtime strings found. The template target prints its message and exits 42; the TIR target prints nothing and exits 42. The independent parser agrees with `otool -L` (no libraries) and `nm -u` (no symbols) for the TIR target.

Source scan:

```sh
python3 scripts/audit-selfcontained.py scan \
  --source selfhost/backend --source selfhost/src --source selfhost/compiler.themis --json
```

Result: 10 files scanned, 0 findings. `selfhost/backend` contains the Themis emitter and the C bootstrap writer; the writer performs file output only. This is a lexical scan, not proof of no tool invocation.

## 3. Seed emitter and clean-environment gap

The generator path is not self-contained yet. `scripts/run_macho_backend.py` builds `macho_emit` with `themis-build --lib`, clang, the C driver `selfhost/backend/macho_driver.c` and the Rust host-runtime archive. `macho_emit` runs on the host runtime and writes the target bytes returned by the Themis emitter. Auditing it is expected to fail:

```sh
python3 scripts/audit-selfcontained.py audit \
  --artifact <out-dir>/macho_emit --no-tamper --json
```

Result: FAIL with 32 errors at the recorded run: 3 forbidden `LC_LOAD_DYLIB` entries (`Security`, `CoreFoundation`, `libSystem`), 1 aggregated undefined-symbol error covering 254 undefined symbols, 14 undefined process/tool symbols (for example `pthread_create`), and 14 artifact tool/runtime strings (including `libthemis_host_runtime` and framework paths). This is the expected seed boundary: the seed may build the first self-contained artifact, but it is not the released compiler.

The clean-environment harness can still run the seed emitter in TIR mode because the emitter invokes no external tool at run time:

```sh
python3 scripts/audit-selfcontained.py compile-run \
  --compiler <out-dir>/macho_emit \
  --fixture <tir.json> \
  --compile-arg=--tir --compile-arg='{source}' --compile-arg='{output}' \
  --expect-exit 42 --no-tamper --json
```

Recorded result:

- `harness.ok = true`; compile exit 0; produced TIR target SHA-256 `833e293d...`; produced-artifact audit PASS; run exit 42; stdout empty.
- `clean_env.path_is_empty_directory = true`; `clean_env.path_contains_forbidden_tools = false`; none of `clang`, `ld`, `as`, `codesign`, `python*`, `themis-*`, `tir-*` resolve through `PATH`.
- `compiler_audit.ok = false` with the same 32 seed errors above; overall exit is 1.
- `source_scan.ok = true` for `selfhost/backend`.

This validates the harness path against a real generated target. It does not validate a self-contained compiler.

## 4. Gaps and non-claims at this record

- The emitter is not a source compiler: it accepts a template or a stage0-produced TIR document for `themis_main() -> Int` constant return. `macho_emit --tir <tir.json>` is not the `themis` source-compile CLI; the clean-env harness therefore cannot compile `examples/hello.themis` through it.
- Stage0 `themis-lower` is still used to produce the TIR input for the TIR-mode target. The target generation itself uses no LLVM/clang/C/host-runtime/stage0.
- The generator still depends on the C bootstrap driver, the Rust host runtime, stage0 `themis-build` and clang. The first self-contained artifact (`C1`) has not been produced; `C1`/`C2`/`C3` fixed-point evidence does not exist.
- No clean VM has been run. `PATH` stripping is not isolation; absolute paths, shebang interpreters (the harness self-test's fake compiler deliberately uses `/bin/cp` and `/bin/sh`) and direct syscalls can bypass it.
- This record is not full R9 acceptance and not an independent audit. The language corpus, self-compile, standard-library and import suites are out of scope here.
- The chain verifier's real run is blocked on the source-compile CLI: `macho_emit` does not implement `compile <source> -o <output>`; a probe run fails closed with `COMPILE-FAIL`. No real C1/C2/C3 artifacts or fixed point exist.

## 5. Reproduce

```sh
python3 scripts/audit-selfcontained.py self-test
python3 scripts/audit-selfcontained.py audit --artifact <artifact> --scan-source <compiler-source> --tamper-exec --json
python3 scripts/audit-selfcontained.py scan --source selfhost/backend --json
python3 scripts/audit-selfcontained.py compile-run --compiler <candidate> --fixture <tir-or-source> --expect-exit 42 --json
python3 scripts/run_selfcontained_chain.py self-test
python3 scripts/run_selfcontained_chain.py run --stage0 <stage0> --c0 <C0> --source <compiler-source> --fixture examples/hello.themis --output-dir <dir> --report chain.json
```

See [`README.md`](README.md) for the full command reference, allowlists and limits, and [`docs/design/self-contained-compiler.md`](../../docs/design/self-contained-compiler.md) for the R9 plan that consumes this evidence.


## 6. Chain verifier: mock self-test (not C1/C2/C3 evidence)

```sh
python3 scripts/run_selfcontained_chain.py self-test
```

Result at the 274f6d5 record: `SUMMARY: 26 passed, 0 failed`; exit 0; final line `MOCK SELF-TEST ONLY: not C1/C2/C3 or release evidence.`

The self-test builds a self-contained signed arm64 Mach-O mock compiler from stdlib bytes in the verifier. It exits 42 with no arguments; with exactly `compile <source> -o <out>` it copies its own file to the output using raw open/read/write/close syscalls. A shell C0 copies that mock, so the green chain is C0 (script, non-gating seed audit) -> C1 mock -> C2 mock -> C3 mock. C1/C2/C3 have SHA-256 `52b095ec1a1bef0e3366654cd859e5bcfb5b3f8ac6f7fe90d1ece20c5b4f5221` (16,640 bytes each) and are byte-identical. C0's audit is recorded non-gating and fails (it is a shell seed); stage0's audit is likewise non-gating. Fixtures compiled by all four stages are the mock executable, audited strictly, run with exit 42 and empty output, and kept under `apps/`. The report labels `evidence_class: mock-self-test`, `mock: true`, `release_evidence: false`. The self-test also covers expected-hash mismatch, unsigned C1, forbidden-dylib C1, source-scan token, clang-by-PATH seed failure, fixture output mismatch, no-stage0 self-reproduction shape, compile-only partial mode, Option A bootstrap labelling (`evidence_class: option-a-mock`) and report determinism.

The real chain probe with the current prototype emitter (`macho_emit`) produced `COMPILE-FAIL`: the emitter exits 0 for the argument form but does not create the chain's `out.bin`. The emitter CLI is `<out.macho> [message] [exit-code]` / `--tir <tir.json> <out.macho>`, not the compile contract. No real C0/C1/C2/C3 chain has been run.

**This section is plumbing evidence only. It is not evidence that C1/C2/C3 exist, that a Themis compiler reproduces itself, or that the self-contained compiler target is met. A clean VM has not been run; see the clean-VM recipe in the README.**


## 7. ca00452 target runtime core and Themis driver (independent audit)

Commands (artifacts generated, not committed):

```sh
python3 tests/selfcontained/run_backend_subset.py --work-dir <work-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/backend --tamper-exec --json --artifact <target> ...
python3 tests/selfcontained/run_driver_test.py --work-dir <driver-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --artifact <driver-dir>/driver-build/themis-driver --no-tamper --json
```

Recorded result:

- `run_backend_subset.py`: 13 cases pass (12 supported TIR targets + 1 fail-closed unsupported case); independent audit PASS over 13 artifacts and 0 source findings. TIR targets are 66,560 bytes: 64 KiB `__TEXT`, string pool at `0xC000`, `__LINKEDIT` at `0x10000` (filesize 1,024), `LC_CODE_SIGNATURE` at `0x10000` (datasize 1,024, 16 SHA-256 pages); template target is 16,640 bytes. Both shapes: dyld + `LC_MAIN` + `LC_CODE_SIGNATURE`, no `LC_LOAD_DYLIB`, no undefined symbols; `codesign --verify --strict` passes; tampered execution is killed (`-9`).
- TIR target hashes observed: `ret42` `647353c15590...`, `hello_write` `5ad2657c7831...`, `text_concat` `cd73e6bfe658...`, `alloc_arena` `25e0bfb329f1...`, `argv` `2c81bba8feff...`; all 12 TIR targets and the template target pass.
- `run_driver_test.py`: 13 cases pass (12 targets + one fail-closed case); the 12 Themis-driver outputs are byte-identical to the C-harness outputs; their independent audit passes (12 artifacts, 0 source findings). Driver CLI is `themis-driver <input.tir> <output.macho>`.
- Driver tool itself (bootstrap seed, not a target): audit reports 4 findings: 1 forbidden `LC_LOAD_DYLIB` (`/usr/lib/libSystem.B.dylib`) and 3 artifact tool strings (`clang`, `themis-build`, `libSystem`); 0 undefined symbols; `codesign --verify --strict` passes. This is the expected stage0/clang-built bootstrap boundary, not a Tier A0 target.
- Clean-env harness with the current C-harness seed emitter and `ret42` TIR: harness PASS (compile exit 0, produced target 66,560 bytes SHA-256 `647353c1...`, audit PASS, app exit 42, stdout empty); clean path empty, no forbidden tools resolvable; compiler audit still fails with 32 seed errors; overall exit 1.
- The chain verifier's real run with `macho_emit` still fails closed with `COMPILE-FAIL`; the Themis driver is not the `compile <source> -o <output>` CLI. No C1/C2/C3 chain, no clean-env compile path and no clean VM exist. These are target/audit results, not R9.3 evidence.


## 8. c8cfb59 C0 source CLI and compile-only partial record (not C1/C2/C3 evidence)

Commands and artifacts:

```sh
python3 tests/selfcontained/run_source_test.py --work-dir <work-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained --scan-source selfhost/backend --tamper-exec --json --artifact <targets> ... --artifact <chain-out>/C1.macho
python3 scripts/run_selfcontained_chain.py run --compile-only \
  --c0 <driver-dir>/themis-driver --source examples/hello.themis \
  --fixture examples/hello.themis --output-dir <dir> --report compile-only.json
python3 scripts/run_selfcontained_chain.py run \
  --c0 <driver-dir>/themis-driver --source examples/hello.themis \
  --fixture examples/hello.themis --output-dir <dir> --report chain.json
```

Recorded result:

- `run_source_test.py`: 15 cases pass (14 source targets + fail-closed unsupported case); independent audit PASS (14 artifacts, 0 source findings); clean-env compile and run both pass for the supported cases. The driver compiles `examples/hello.themis` to C1 at 66,560 bytes, SHA-256 `647353c155905573958bbcdc1ef1103161c73a16cb9f51f407609d9c4cfce278`; `example_hello` and the chain C1 have the same hash.
- Independent audit of the 14 source targets plus the chain C1: 15 artifacts PASS; `codesign --verify --strict` pass; tampered execution killed (`-9`); 0 source findings over `selfhost/selfcontained` and `selfhost/backend`.
- C0 is the stage0/clang-built Themis driver, SHA-256 `1f45392f024da798144571ab58bbf1205b893ac2ce151881b0d48a683be869bd` (751,328 bytes). Its audit is recorded non-gating and fails as the expected bootstrap boundary (`libSystem` + embedded tool strings, 0 undefined symbols).
- `--compile-only` with C0, source and fixture `examples/hello.themis`: `RESULT: PASS`, `MODE: compile-only`, `EVIDENCE: c0-compile-only (mock=False, release_evidence=False)`, `CHAIN: complete=False fixed_point=None stop_reason=compile-only`. C0 -> C1 compile exit 0; C1 audit PASS; C1 SHA-256 `647353c1...`; the C0 fixture application audit passes and exits 42; only `C1.macho` and `apps/hello.c0.macho` are produced; no C2/C3 files.
- The full chain (without `--compile-only`) exits 1 at C1 -> C2: C0 -> C1 compile exit 0, C1 audit PASS, then C1 -> C2 `COMPILE-FAIL` (C1 exits 42 because C1 is the hello program, not a compiler). Report: `chain.complete=false`, `chain.produced=["c1"]`, no fixed-point claim.
- The driver CLI now implements `compile <source.themis> -o <output.macho>` for the documented `themis.selfcontained_source.v1` subset (front end `selfhost/selfcontained/frontend.themis`); C1 is the hello application, not a compiler. Full compiler self-compile remains the C1 blocker. No C1/C2/C3 chain, clean-env compile path or clean VM exists; none of this is R9.3 evidence.


## 9. b15b8fd extended C0 source subset (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_source_test.py --work-dir <work-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained --scan-source selfhost/backend --tamper-exec --json --artifact <targets> ... --artifact <chain-out>/C1.macho
python3 tests/selfcontained/run_backend_subset.py --work-dir <backend-dir> --keep-work
python3 tests/selfcontained/run_driver_test.py --work-dir <driver-dir> --keep-work
python3 scripts/run_selfcontained_chain.py run --compile-only --c0 <driver> --source examples/hello.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py run --c0 <driver> --source examples/hello.themis --fixture examples/hello.themis --output-dir <dir>
```

Recorded result:

- `run_source_test.py`: 22 cases pass (21 audited source targets + fail-closed `unsupported_while`); independent audit PASS over 21 targets, 0 source findings; clean-env compile and run pass.
- Independent audit of the 21 source targets plus the chain C1: 22 artifacts PASS; `codesign --verify --strict` pass; tampered execution killed (`-9`); 0 source findings over `selfhost/selfcontained` and `selfhost/backend`. All are 66,560 bytes and keep the same Tier A0 shape.
- New source target hashes at this record: `records` `2f392730c922...`, `records_text` `3b5633611730...`, `records_rec` `8e902fde4442...`, `text_bytes` `cbdfb58cc5f9...`, `text_abi` `0dc931960085...`, `bitwise` `fa5e2ade8101...`, `divrem` `156df064189d...`; `ret42` and `example_hello` remain `647353c1...`.
- Legacy stability: legacy TIR-mode targets (13, including template) are byte-identical to ca00452; the previously recorded source targets are byte-identical; `run_backend_subset.py` 13 cases pass and `run_driver_test.py` 13 cases pass; the 12 driver outputs are byte-identical to the C-harness outputs. The b15b8fd C0 driver is 1,288,640 bytes SHA-256 `b449acff0e134ee434353c1b8e929ae212939391af5201518a90b4199ea5c44d`; its audit is non-gating and fails as the expected bootstrap boundary.
- `--compile-only` with the b15b8fd C0, source/fixture `examples/hello.themis`: PASS, `MODE: compile-only`, `EVIDENCE: c0-compile-only (mock=False, release_evidence=False)`, `CHAIN: complete=False fixed_point=None stop_reason=compile-only`; C0 -> C1 compile exit 0, C1 SHA-256 `647353c1...`, C1 audit PASS; C0 fixture app audit PASS and exit 42; no C2/C3 files.
- Full chain with the same inputs: exit 1 at C1 -> C2 (`COMPILE-FAIL`, C1 exits 42 because C1 is the hello application); `chain.complete=false`, `chain.produced=["c1"]`; C0 -> C1 compile and C1 audit pass. No C1/C2/C3 chain, fixed point, clean-env compiler compile path or clean VM exists.
- Remaining C1 blockers reported by the backend stream (details in [the self-contained C0 README](../../selfhost/selfcontained/README.md) and `selfhost/backend/README.md`): the front end rejects the 167 KB combined driver source; the fixed backend layout caps targets at 6 functions and 16 blocks per function; Text `eq`/`ne` is a word compare rather than content equality; the target runtime lacks file I/O helpers and a `themis_main` entry shim; Text/string building is quadratic in the current emitter and allocates via mmap per allocation; match/Option and record corner cases remain.
- Independent confirmation and reconciled measurement: `themis-driver compile-tir <driver-build>/driver_combined.themis -o <out>` (combined source 167,498 B) exited 1 with no TIR output, confirming the front-end gap. Running the current stage0 `themis-lower --json` on that same 167,498 B combined source produced **3,012,388 B TIR, 377 functions, 2,559 blocks, a maximum of 46 blocks in one function, 14 record declarations and a maximum of 14 parameters**. The backend stream independently reproduced these current figures and corrected its docs in 6d0a60f. The older figures (273 functions, 1,765 blocks, max 36 blocks/function, 1,594,142 B TIR) belong to the earlier 111,713-byte pre-records snapshot, not the current source; they should not be quoted as current. Both sets far exceed the 6-function/16-block caps. (The C0 README's leftover "273 functions" wording was corrected to 377 in ca24173; the current-source figures now agree across the selfhost docs.) None of this is R9.3 evidence.


## 10. 274f6d5 Option A S1 runtime substrate and option-a chain mode (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_test.py --work-dir <option-a-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --scan-source selfhost/selfcontained --scan-source selfhost/backend --tamper-exec --json --artifact <probe targets>
python3 tests/selfcontained/run_source_test.py --work-dir <source-dir> --keep-work
python3 tests/selfcontained/run_backend_subset.py --work-dir <backend-dir> --keep-work
python3 tests/selfcontained/run_driver_test.py --work-dir <driver-dir> --keep-work
python3 scripts/run_selfcontained_chain.py self-test
python3 scripts/run_selfcontained_chain.py option-a --stage0 <stage0> --c0 <mock-only-demonstration> --source <source> --fixture examples/hello.themis --output-dir <dir> --json
```

Recorded result:

- `run_option_a_test.py`: **4/4 probes pass** (`text_eq_probe`, `mem_probe`, `mem_load_probe`, `file_probe`); clean-env compile twice deterministic, stripped-env run, independent audit tamper-killed and 0 source findings. Independent audit of the four ext2 probe targets: **4/4 PASS**, 66,560 B each, tamper killed (`-9`), 0 source findings over `option_a`, `selfcontained` and `backend`.
- Ext2 probe hashes: `text_eq_probe` `73ebc27f29f1...`, `mem_probe` `c84c7c133c36...`, `mem_load_probe` `529d3731e001...`, `file_probe` `3162b54e5405...`.
- Driver pin at 274f6d5: 1,372,224 bytes, SHA-256 `479345e6314638b54a6146e22c4cc26f4b9edfe927f945ed713b91ab25a40dd1`; audit non-gating, expected bootstrap boundary (`libSystem` + embedded tool strings, 0 undefined symbols).
- Legacy/ext1 stability: source suite **22/22**, 21 source targets audited PASS; all b15b8fd source targets byte-identical (hello `647353c1...`, bitwise `fa5e2ade...`, text_bytes `cbdfb58c...`, records `2f392730...`); backend subset **13/13** and driver **13/13** pass; 12 driver outputs byte-identical to C-harness outputs; TIR targets unchanged to the extent rechecked by the suites.
- Old chain with the 274f6d5 driver and source/fixture `examples/hello.themis`: compile-only PASS (`mode: compile-only`, `evidence_class: c0-compile-only`, C1 `647353c1...`); full chain FAIL at C1 -> C2 (`COMPILE-FAIL`, C1 exits 42); `chain.complete=false`, `produced=["c1"]`.
- Option A chain mode: `run_selfcontained_chain.py` now has an `option-a` subcommand with the OPTION-A.md contract `<C0'> compile <source> -o <output>`, `bootstrap.kind: option-a`, C0' non-gating seed, C1/C2/C3 strict, C1==C2==C3 fixed point, `evidence_class: option-a-candidate-chain` (full) or `option-a-c0-compile-only` (compile-only), `release_evidence: false`. Mock self-test verifies the labels (`evidence_class: option-a-mock`); a mock CLI demonstration produced `RESULT: PASS`, `BOOTSTRAP: option-a`, `CHAIN: complete=True fixed_point=True`. Mock output is not C1/C2/C3 evidence.
- **S2 has not landed at this record**: no Option A C0' compiler executable, no Option A source S, no real Option A C1/C2/C3, no fixed point, no clean-env compiler compile path and no clean VM. S1 is runtime substrate only; the old driver remains the reference/baseline. The `option-a` mode's real run awaits S2 and confirmation of the C0' CLI/path from the backend stream.
- Current-source gap measurement at 274f6d5 (supersedes the b15b8fd section 9 numbers for currency): the combined driver source is now **178,956 B**; stage0 `themis-lower --json` gives **3,129,770 B TIR, 389 functions, 2,628 blocks, max 46 blocks/function, 14 record declarations, max 14 parameters**. `themis-driver compile-tir` on this current 178,956 B source exits **139 (SIGSEGV)** with no TIR output, whereas b15b8fd's 167,498 B source exited 1 cleanly; the crash-versus-clean-exit regression is reported to the backend stream. At this measurement the Option A plan's working tree was being refreshed toward the current 178,956 B / 389 / 2,628 figures and now records the SIGSEGV; the committed 274f6d5 plan still had older 167,498 B / 377 entries in its budget table. No C1/C2/C3 evidence.


## 11. 0f01a5c Option A S2 C0' and option-a compile-only (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s2_test.py --work-dir <s2-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --artifact <s2-dir>/c0-seed/option-a-compiler --no-tamper --json
python3 scripts/audit-selfcontained.py audit --artifact <s2-dir>/compile-hello/out1.macho --scan-source selfhost/selfcontained/option_a --tamper-exec --json
python3 scripts/build_option_a_compiler.py --out-dir <c0-dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir> --report option-a-s2.json
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir> --report option-a-s2-full.json
python3 scripts/build_backend_driver.py --out-dir <driver-dir>
<driver-dir>/themis-driver compile-tir <driver-dir>/driver_combined.themis -o <out.tir>
```

Recorded result:

- `run_option_a_s2_test.py`: **5/5 pass** (`hello`, `ret42`, `missing_source`, `empty_source`, `bad_args`); missing/empty/bad-args exit 1 with no artifact; stripped-env compile/run; target deterministic.
- C0' (`<c0-dir>/option-a-compiler`): 154,880 B, SHA-256 `72cec2473279f1c6dc7205e4fa2688315cfe25bd1a22c2c3ef5bfdbde861fb7f`. Non-gating audit: 5 expected seed findings — 1 `LC_LOAD_DYLIB` (`/usr/lib/libSystem.B.dylib`), 3 artifact strings (`clang`, `libsystem`, `themis-build`) and 1 aggregate of 8 undefined symbols (`___chkstk_darwin`, `___memcpy_chk`, `___stack_chk_fail`, `___stack_chk_guard`, `_close`, `_open`, `_read`, `_write`); `codesign --verify --strict` passes; `nm -u` is not empty on this seed. C0' is not Tier A0 and is not claimed as such.
- S2 target from `examples/hello.themis` and `tests/selfcontained/option_a/ret42.themis`: 16,640 B, SHA-256 `e3543a3d0dfa4bc796248fe2af21b7bb271c32fa0914aaf34f0ab8b3baec58e0`; independent audit PASS (Tier A0, no dylib/undefined/tool strings), tamper execution killed (`-9`), stripped-env run exit 42. S2 is a fixed minimal `ret 42` target, not codegen G.
- Real `option-a --compile-only` with C0', source `selfhost/selfcontained/option_a/compiler.themis` and fixture `examples/hello.themis`: **PASS**; `MODE: compile-only`, `BOOTSTRAP: option-a`, `EVIDENCE: option-a-c0-compile-only (mock=False, release_evidence=False)`, `CHAIN: complete=False fixed_point=None stop_reason=compile-only`; C0' -> C1 compile exit 0, C1 SHA-256 `e3543a3d...`, C1 strict audit PASS; C0' fixture app compiles to `e3543a3d...`, audit PASS, exit 42; only `C1.macho` and `apps/hello.c0.macho`; no C2/C3.
- Real full `option-a`: exit 1 at C1 -> C2 (`COMPILE-FAIL`, C1 exits 42 because C1 is the fixed `ret 42` target, not a compiler); C0' -> C1 compile exit 0 and C1 audit PASS; `chain.complete=false`, `chain.produced=["c1"]`; C0' audit non-gating with the 5 seed findings above. No C1/C2/C3 claim.
- Driver guard: `scripts/build_backend_driver.py` builds driver 1,372,224 B, SHA-256 `95cd0fd5aba891329d11259984f52064d031e2c5f10f8917d8bca454ad34845b`; current combined source 179,320 B -> `compile-tir` exits **1** cleanly with no TIR (the 274f6d5 SIGSEGV is fixed by the >128 KiB guard); hello `compile-tir` still succeeds (364 B TIR). `run_source_test.py` 22/22 with 21 audited and source targets byte-identical to b15b8fd; `run_backend_subset.py` 13/13; `run_driver_test.py` 13/13; 12 driver outputs byte-identical to C-harness outputs.
- Current S2 combined source gap figures: 179,320 B -> stage0 `themis-lower` 3,130,876 B TIR, 389 functions, 2,631 blocks, max 46 blocks/function, 14 record declarations, max 14 parameters. (The 274f6d5 pre-guard figures were 178,956 B / 3,129,770 B / 2,628 blocks; selfhost docs at S2 message used those.) Both far exceed the old 6-function/16-block caps; Option A S3 codegen is the next step.
- S2 is the seed C0' + fixed minimal signed Mach-O CLI; it is not self-compile and no C1/C2/C3, fixed point, clean-env compiler compile path or clean VM exists. `option-a` mode needed no target-size or exit assumptions beyond the generic fixture expectations; the 16,640 B target passed.


## 12. 58e59ed Option A S3 tiny-core codegen G and option-a compile-only (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s3_test.py --work-dir <s3-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <11 positive targets>
python3 scripts/audit-selfcontained.py audit --artifact <s3-dir>/c0-seed/option-a-compiler --no-tamper --json
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source examples/hello.themis --fixture examples/hello.themis --output-dir <dir> --report option-a-s3-hello.json
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir> --report option-a-s3-source.json
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source examples/hello.themis --fixture examples/hello.themis --output-dir <dir> --report option-a-s3-full.json
```

Recorded result:

- `run_option_a_s3_test.py`: **17/17 pass** (11 positive targets + 6 fail-closed negatives). Every positive target is 16,640 B, Tier A0 strict-audit PASS, `codesign --verify --strict` pass, tamper execution killed (`-9`), deterministic in stripped environments and runnable in stripped environments. Negatives (`neg_unsupported`, `neg_no_main`, `neg_bad_expr`, empty_source, missing_source, bad_args) exit 1 with no artifact; independent spot checks of missing/empty/Text/bad-args against C0' also exited 1 with no artifact.
- Independent audit of the 11 positive targets: **11/11 PASS**, 0 source findings over `selfhost/selfcontained/option_a`.
- S3 target hashes: hello and ret42 `d1ef766ab2c0c9aa...` (exit 42); ret7 `0f97c562f88afe8f...` (7); arith `bf00ec586f58e765...` (40); cmp `693a2f4e73fe9d74...` (42); if `dc33419a6d4f06d2...` (10); call2 `c15e4a3235f740e9...` (26); fib `14cd7b3404df540d...` (55); negative `eab333c806537128...` (251); divrem `c8b546c7273b7c06...` (42); bool_ops `12979d2663c6817e...` (42).
- C0' at S3: **377,536 B**, SHA-256 `a174577b2a5f88c099e96bbfde312de46cc4cb13010149c3cd7ece5c81fa8e02`; source S `selfhost/selfcontained/option_a/compiler.themis` is 52,176 B. C0' audit is non-gating and reports the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes. C0' is a stage0/clang-built seed, not Tier A0.
- Real `option-a --compile-only` with C0', source/fixture `examples/hello.themis`: **PASS**, `MODE: compile-only`, `BOOTSTRAP: option-a`, `EVIDENCE: option-a-c0-compile-only (mock=False, release_evidence=False)`, `CHAIN: complete=False fixed_point=None stop_reason=compile-only`; C0' -> C1 compile exit 0, C1 SHA-256 `d1ef766a...` strict audit PASS; C0' fixture app `d1ef766a...` audit PASS and exit 42; no C2/C3.
- Real `option-a --compile-only` with source S (`compiler.themis`): **FAIL** at C0' -> C1 (`COMPILE-FAIL`, compiler exited 1, no artifact). S3's tiny-core G accepts only Int/Bool functions and does not accept records/Text/runtime calls; this is the S4 gap, not a chain defect.
- Full `option-a` with source/fixture `examples/hello.themis`: exit 1 at C1 -> C2 (`COMPILE-FAIL`, C1 exits 42 because it is a hello target, not a compiler); C0' -> C1 compile and C1 strict audit pass; `chain.complete=false`, `chain.produced=["c1"]`; no C1/C2/C3 claim.
- Old driver/emitter path unchanged: driver pin 1,372,224 B, SHA-256 `95cd0fd5aba891329d11259984f52064d031e2c5f10f8917d8bca454ad34845b`; legacy target suites were green at that pin and S3 changes only the Option A compiler source; source/backend/driver 13/13/22/22 status from S2 record remains. Current driver source figures remain 179,320 B / 3,130,876 B TIR / 389 functions / 2,631 blocks / max 46 / 14 records / 14 params.
- S3 limits reported by the backend stream: G accepts only the Int/Bool tiny core; Text literals/ops, runtime calls (`rt_write`, `text_concat`, `alloc`), records, match, assignments, loops and imports fail closed. S4 must grow G and scale the layout beyond 14 functions / 1 KiB per function; S5 is C1/C2/C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists.


## 13. defb12b Option A S4 Text/runtime and scaled layout (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s4_test.py --work-dir <s4-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <17 positive targets>
python3 scripts/audit-selfcontained.py audit --artifact <s4-dir>/c0-seed/option-a-compiler --no-tamper --json
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/programs/hello_write.themis --fixture-manifest <manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/programs/hello_write.themis --fixture-manifest <manifest> --output-dir <dir>
```

Recorded result:

- `run_option_a_s4_test.py`: **23/23 pass** (17 positive targets + 6 fail-closed negatives); `run_option_a_s2_test.py` 5/5 and `run_option_a_s3_test.py` 17/17 pass with S4; negatives exit 1 with no artifact.
- Independent audit of the **17 positive targets: 17/17 PASS**, 0 source findings: 11 small targets 16,640 B, 6 big targets 1,064,960 B; all Tier A0, `codesign --verify --strict` pass, tamper execution killed (`-9`), deterministic and runnable in stripped environments.
- Small target hashes unchanged from S3 (hello/ret42 `d1ef766a...`, ret7 `0f97c562...`, etc.). Big target hashes: many_fns `d572d544a7f9845b...` (17 fns, exit 136), big_fn `1dba5b8ef4dba266...` (exit 42), args8 `cd2cf1bb3b22a39a...` (8 args, exit 36), hello_write `0b9da89265ad0be9...` (exit 12, stdout `hello themis`), text_len `60be8c764252176f...` (exit 2), text_concat `23c750662a44724f...` (exit 4, stdout `abcd`).
- C0' at S4: **529,408 B**, SHA-256 `2430c98e10348bfcec206ebe02aa975033cb47eda4c236a359b904fb0e0f3a1e`; source S `selfhost/selfcontained/option_a/compiler.themis` is 70,954 B. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes. C0' is not Tier A0.
- Real `option-a --compile-only` with C0', source/fixture `tests/selfcontained/programs/hello_write.themis`, expected exit 12/stdout `hello themis`: **PASS**, C1 is 1,064,960 B SHA-256 `0b9da892...`, strict audit PASS; C0' fixture app audit PASS, exit 12, stdout `hello themis`. Same for text_concat: C1 `23c75066...`, exit 4, stdout `abcd`. The chain accepts 16,640 B and 1,064,960 B targets with no size hardcode.
- Real `option-a --compile-only` with source S (`selfhost/selfcontained/option_a/compiler.themis`): **FAIL** at C0' -> C1; `compile S` exits **139 (SIGSEGV)** with no artifact (reported; S4's G cannot compile S because records/assignment/match/Text params-returns/argv+fs are unsupported). A clean exit 1 is preferable to the crash; this is an S5 gap, not a chain defect.
- Full `option-a` with source `tests/selfcontained/programs/hello_write.themis`: C0' -> C1 compile exit 0; C1 1,064,960 B `0b9da892...` strict audit PASS; then C1 -> C2 `COMPILE-FAIL` (C1 exits 12); `chain.complete=false`, `produced=["c1"]`; no fixed point.
- Driver/emitter untouched at S4: pin `95cd0fd5...` (1,372,224 B); current driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S4 changes only the Option A compiler source. No C1/C2/C3 claim.


## 14. 2279360 Option A S5 records/assignment and clean source-S failure (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s5_test.py --work-dir <s5-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <8 positive targets>
python3 scripts/audit-selfcontained.py audit --artifact <s5-dir>/c0-seed/option-a-compiler --no-tamper --json
<option-a-compiler> compile selfhost/selfcontained/option_a/compiler.themis -o <out>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/records_text.themis --fixture-manifest <manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/records_text.themis --fixture-manifest <manifest> --output-dir <dir>
```

Recorded result:

- `run_option_a_s5_test.py`: **16/16 pass** (8 positive + 8 fail-closed negatives, including `neg_record_missing` and `self_source_clean_fail`); S4 **23/23**, S3 **17/17**, S2 **5/5** re-run with the S5 C0'.
- Independent audit of the 8 S5 positive targets: **8/8 PASS**, 0 source findings, Tier A0, codesign strict, tamper execution killed (`-9`): records_simple, records_mut, records_text, records_nested, records_copy (all 1,064,960 B) plus ret42 (16,640 B), hello_write and text_concat (1,064,960 B).
- New record target hashes: records_simple `6e6a30ce2380ae06...`, records_mut `c2e4743f0909bdf1...`, records_text `b639fb0d4b65e1a4...` (exit 42, stdout `ok!`), records_nested `16b8218e19ab27a4...`, records_copy `59ebf1fd4c96119a...`. S4 small/big hashes unchanged (ret42/hello `d1ef766a...`; hello_write `0b9da892...`, text_concat `23c75066...`).
- C0' at S5: **814,400 B**, SHA-256 `c91e0db774da506fc1d4cf9c924dffa8c0b5e84d44828d2288f8b8a773d60ade`; source S `selfhost/selfcontained/option_a/compiler.themis` is 94,955 B / 1,770 lines / 238 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- Crash fix verified: `option-a-compiler compile selfhost/selfcontained/option_a/compiler.themis -o <out>` exits **1** with **no artifact** (direct run and S5 `self_source_clean_fail`), replacing S4's 139 SIGSEGV. Chain `option-a --compile-only` with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S5 C0' and a manifest of records_text/hello_write/text_concat: **PASS**; C1 `b639fb0d...` (1,064,960 B) from records_text, unchanged `0b9da892...`/`23c75066...` from hello_write/text_concat; C0' apps audit PASS, exit 42/stdout `ok!`, exit 12/stdout `hello themis`, exit 4/stdout `abcd`; C0' audit non-gating; no C2/C3.
- Full `option-a` with records_text source: C0' -> C1 compile exit 0; C1 `b639fb0d...` strict audit PASS; C1 -> C2 `COMPILE-FAIL` (C1 exits 42); `chain.complete=false`, `produced=["c1"]`; no fixed point.
- Driver/emitter untouched at S5: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S5 changes only the Option A compiler source.
- Remaining before C1 (reported and consistent with the above): match lowering for `text_byte_at`/`text_slice`/`byte_text`; Text content equality (currently pointer compare and not yet fail-closed); Text params/returns in local calls ABI; bitwise builtins `int_and/or/xor/shl/shr`; `rt_argc`/`rt_argv_into`/`rt_read_file`/`rt_write_file` plus text builtins; string escapes; nested field assignment; bump-heap record allocation (currently inline page mmap per record). No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 15. 9d1d7d9 Option A S6 Text equality/ABI and bitwise (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s6_test.py --work-dir <s6-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <9 positive targets>
python3 scripts/audit-selfcontained.py audit --artifact <s6-dir>/c0-seed/option-a-compiler --no-tamper --json
<option-a-compiler> compile selfhost/selfcontained/option_a/compiler.themis -o <out>
<option-a-compiler> compile tests/selfcontained/option_a/neg_text_order.themis -o <out>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/text_abi.themis --fixture-manifest <manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/text_abi.themis --fixture-manifest <manifest> --output-dir <dir>
```

Recorded result:

- `run_option_a_s6_test.py`: **18/18 pass** (9 positive + 9 fail-closed negatives incl. `neg_text_order` and `self_source_clean_fail`); S5 16/16, S4 23/23, S3 17/17, S2 5/5 re-run with S6 C0'.
- Independent audit of the 9 S6 positive targets: **9/9 PASS**, 0 source findings, Tier A0, codesign strict, tamper execution killed (`-9`): text_eq, bitwise, text_abi, text_record_abi, records_text, records_mut, ret42, hello_write, text_concat.
- New S6 target hashes: text_eq `71266e1dd6a80d2f...` (1,064,960 B, exit 42), bitwise `b19c2a69b6766c11...` (16,640 B small, exit 42), text_abi `64047c3e1a37c233...` (1,064,960 B, exit 42, stdout `abcd`), text_record_abi `9f7a7bd3a5d80c09...` (1,064,960 B, exit 42, stdout `ok!`). Existing S2-S5 hashes unchanged (ret42 `d1ef766a...`; hello_write `0b9da892...`; text_concat `23c75066...`; records_* unchanged).
- C0' at S6: **914,144 B**, SHA-256 `b1e5a98bca34e8977137d3ac9c38b8456f6e0626d744a8e1c3ac48a327b4815f`; source S `selfhost/selfcontained/option_a/compiler.themis` is 100,673 B / 1,868 lines / 246 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- Clean fail-closed checks: `C0' compile selfhost/selfcontained/option_a/compiler.themis -o <out>` exits **1** with no artifact; `C0' compile tests/selfcontained/option_a/neg_text_order.themis -o <out>` exits **1** with no artifact (Text ordering fails closed); chain compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S6 C0' and a manifest of text_abi/text_record_abi/hello_write/text_concat: **PASS**; C1 `64047c3e...` (text_abi), `9f7a7bd3...` (text_record_abi), unchanged `0b9da892...`/`23c75066...`; C0' apps audit PASS with exit 42/stdout `abcd`, 42/`ok!`, 12/`hello themis`, 4/`abcd`; C0' audit non-gating; no C2/C3.
- Full `option-a` with text_abi source: C0' -> C1 compile 0; C1 `64047c3e...` strict audit PASS; C1 -> C2 `COMPILE-FAIL` (C1 exits 42); `chain.complete=false`, `produced=["c1"]`; no fixed point.
- Driver/emitter untouched at S6: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S6 changes only the Option A compiler source.
- Remaining before C1 (reported and consistent with the above): match lowering for the six observed S forms (`text_byte_at`/`text_slice`/`byte_text`), argv/fs runtime (`rt_argc`/`rt_argv_into`/`rt_read_file`/`rt_write_file`) plus text builtins, string escapes, nested field assignment, bump-heap record allocation (inline page mmap per record too heavy for S); then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 16. 7fc3b70 Option A S7 match lowering (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s7_test.py --work-dir <s7-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <12 positive targets>
python3 scripts/audit-selfcontained.py audit --artifact <s7-dir>/c0-seed/option-a-compiler --no-tamper --json
<option-a-compiler> compile selfhost/selfcontained/option_a/compiler.themis -o <out>
<option-a-compiler> compile tests/selfcontained/option_a/neg_unsupported.themis -o <out>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/match_slice.themis --fixture-manifest <manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/match_slice.themis --fixture-manifest <manifest> --output-dir <dir>
```

Recorded result:

- `run_option_a_s7_test.py`: **21/21 pass** (12 positive + 9 fail-closed negatives incl. `neg_unsupported` argv runtime call, `neg_text_order`, `neg_record_missing`, `self_source_clean_fail`); S6 18/18, S5 16/16, S4 23/23, S3 17/17, S2 5/5 re-run with S7 C0'.
- Independent audit of the 12 S7 positive targets: **12/12 PASS**, 0 source findings, Tier A0, codesign strict, tamper execution killed (`-9`).
- New S7 target hashes (all 1,064,960 B): match_byte_at `5a1a99074a0d2089...` (exit 42), match_slice `f60fb13833c50c3f...` (exit 42, stdout `bcd`), match_byte_text `bfd9297d27a3c3ce...` (exit 42, stdout `Aok`), match_if_expr `55ca71473f214472...` (exit 42, stdout `wx`). Existing S2-S6 hashes unchanged.
- C0' at S7: **1,013,824 B**, SHA-256 `cbe1f0e4aacac80dccba381ccdb52ea4b2f7fb574e324941872c308c614e1b98`; source S 109,950 B / 2,046 lines / 253 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- Clean fail-closed checks: `C0' compile selfhost/selfcontained/option_a/compiler.themis -o <out>` exits **1** with no artifact; `C0' compile tests/selfcontained/option_a/neg_unsupported.themis -o <out>` (argv runtime call) exits **1** with no artifact. S now progresses past match and fails at argv/fs runtime calls; chain compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S7 C0' and a manifest of the four match targets + hello_write/text_concat: **PASS**; C1 `f60fb138...` (match_slice), `5a1a9907...` (match_byte_at), `bfd9297d...` (match_byte_text), `55ca7147...` (match_if_expr), unchanged `0b9da892...`/`23c75066...`; C0' apps audit PASS with exit 42/stdout ``, `bcd`, `Aok`, `wx` and 12/`hello themis`, 4/`abcd`; C0' audit non-gating; no C2/C3.
- Full `option-a` with match_slice source: C0' -> C1 compile 0; C1 `f60fb138...` strict audit PASS; C1 -> C2 `COMPILE-FAIL` (C1 exits 42); `chain.complete=false`, `produced=["c1"]`; no fixed point.
- Driver/emitter untouched at S7: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S7 changes only the Option A compiler source.
- Remaining before C1 (reported and consistent with the above): argv/fs runtime calls (`rt_argc`/`rt_argv_into`/`rt_read_file`/`rt_write_file`) plus `text_slice`/`byte_text`/`text_byte_at` outside match, string escapes, nested field assignment, bump-heap record allocation (inline page mmap per record, and per-byte byte_text, too heavy for S); then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 17. 2789c03 Option A S8 argv/fs runtime calls (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s8_test.py --work-dir <s8-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <11 positive targets>
python3 scripts/audit-selfcontained.py audit --artifact <s8-dir>/c0-seed/option-a-compiler --no-tamper --json
<target> hello
<option-a-compiler> compile selfhost/selfcontained/option_a/compiler.themis -o <out>
<option-a-compiler> compile tests/selfcontained/option_a/neg_unsupported.themis -o <out>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/argv_fs.themis --fixture-manifest <manifest with args ["hello"]> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/argv_fs.themis --fixture-manifest <manifest with args ["hello"]> --output-dir <dir>
```

Recorded result:

- `run_option_a_s8_test.py`: **20/20 pass** (11 positive + 9 fail-closed negatives incl. `neg_unsupported` unknown runtime, `neg_text_order`, `neg_record_missing`, `self_source_clean_fail`); S7 21/21, S6 18/18, S5 16/16, S4 23/23, S3 17/17, S2 5/5 re-run with S8 C0'.
- Independent audit of the 11 S8 positive targets: **11/11 PASS**, 0 source findings, Tier A0, codesign strict, tamper execution killed (`-9`); S7 common targets byte-identical.
- `argv_fs` target: 1,064,960 B, SHA-256 `33176c610aed9c46796839e6c4fb8935b77405433c985fb94fbc6f58f955a3a6`; run as `<target> hello` in a clean directory -> exit 42, stdout `hello`, stderr empty, file `oafile` created with content `hello` (5 bytes; it is a file, not a directory `oafile/hello`). Deterministic compile x2; audit PASS.
- C0' at S8: **1,113,328 B**, SHA-256 `9ac2ffd89b0ff10cb53ce5b8252ea5e4bb5c7e98173536a8ac8fcfb0ed5a5797`; source S 115,921 B / 2,089 lines / 258 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- Clean fail-closed checks: `C0' compile selfhost/selfcontained/option_a/compiler.themis -o <out>` exits **1** with no artifact (~0.1 s); `C0' compile tests/selfcontained/option_a/neg_unsupported.themis -o <out>` (unknown runtime call) exits **1** with no artifact. S now progresses to its own helpers with >8 parameters (`g_assign_one` 12, `g_assign_rebuild` 13) and fails at the 8-arg ABI; compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S8 C0' and `argv_fs` fixture manifest (`args: ["hello"]`): **PASS**, `MODE: compile-only`, `BOOTSTRAP: option-a`, `EVIDENCE: option-a-c0-compile-only (mock=False, release_evidence=False)`, `CHAIN: complete=False fixed_point=None stop_reason=compile-only`; C1 1,064,960 B `33176c61...` strict audit PASS; C0' fixture app audit PASS, exit 42, stdout `hello`; no C2/C3. The chain supports fixture `args`; it does not compare produced files, so `oafile` content was verified by the independent run above.
- Full `option-a` with argv_fs source: C0' -> C1 compile 0; C1 `33176c61...` strict audit PASS; C1 -> C2 `COMPILE-FAIL` (C1 exits 0 and writes no artifact when invoked with compile args); `chain.complete=false`, `produced=["c1"]`; no fixed point.
- Driver/emitter untouched at S8: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S8 changes only the Option A compiler source.
- Remaining before C1 (reported and consistent with the above): >8-parameter helpers (`g_assign_one` 12, `g_assign_rebuild` 13) exceed the 8-arg ABI; nested field assignment; bump-heap record allocation (inline page mmap per record/byte_text too heavy for S); string escapes; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 18. cefaec3/29217b8 Option A S9 arity refactor and S10 pre-emission/stride fixes (not C1/C2/C3 evidence)

Commands:

```sh
python3 scripts/build_option_a_compiler.py --out-dir <c0-dir-a>
python3 scripts/build_option_a_compiler.py --out-dir <c0-dir-b>
python3 scripts/audit-selfcontained.py audit --artifact <c0-dir-a>/option-a-compiler --no-tamper --json
<option-a-compiler> compile selfhost/selfcontained/option_a/compiler.themis -o <out>
<option-a-compiler> compile tests/selfcontained/option_a/neg_unsupported.themis -o <out>
python3 tests/selfcontained/run_option_a_s8_test.py --work-dir <s8-dir> --keep-work   # and S2-S7 runners
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/programs/hello_write.themis --fixture-manifest <hello/text manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/argv_fs.themis --fixture-manifest <argv_fs manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/programs/hello_write.themis --fixture-manifest <hello/text manifest> --output-dir <dir>
```

Recorded result:

- S9 (cefaec3) refactored all S helpers to <=8 parameters and added a non-exported `themis_main(allocator)` wrapper; S10 (29217b8) fixed the pre-emission header detection (`g_is_header` now requires a line to start with `fn ` or `export ... fn `), large-slot Text-argument addressing (`movz+add` when slot >255) and ext stride (3072 / max 319 for ext sources >250 functions, gated by `ext and count>250`).
- C0' at S10: **1,113,408 B**, SHA-256 `f7ef3fe4e371a4e0d0183938862148443a49bb3682a6f13325c80dbfe2fa8119`; reproduced identically in two build dirs. S9's C0' was 1,113,408 B `c1cb398a...`; S10's build is `f7ef3fe4...`. Source S is 116,607 B / 2,107 lines. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- S2-S8 suites re-run with S10 C0': S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20. S8 targets are byte-identical to the S8 baseline (ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, argv_fs `33176c61...`); no S9/S10 target suite exists.
- `C0' compile S` passes pre-scan (ok=1, count=259, main=258), begins emission, and exits **1 cleanly with no artifact** (~0.5 s) inside `emit_image16k`; the exact failing statement is not yet isolated. `neg_unsupported` exits 1 with no artifact. Chain compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S10 C0' and hello_write/text_concat manifest: **PASS**, C1 `0b9da892...`/`23c75066...`, C0' apps audit PASS/exit 12/4 with expected stdout. argv_fs manifest: **PASS**, C1 `33176c61...`. All C1 hashes are unchanged from S8.
- Full `option-a` with hello_write source: C1 `0b9da892...` strict audit PASS; C1 -> C2 `COMPILE-FAIL` (C1 exits 12); `chain.complete=false`, `produced=["c1"]`; no fixed point.
- Driver/emitter untouched at S10: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S9/S10 change only the Option A compiler source.
- Remaining before C1 (reported and consistent with the above): isolate the `emit_image16k` failure and first-failure marker; bump-heap record allocation (page per record/byte_text); string escapes if needed; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 19. ae68d71/d309524 Option A S11 record-literal call args and S12 finish/stride diagnosis (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s11_test.py --work-dir <s11-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <8 positive targets>
python3 scripts/audit-selfcontained.py audit --artifact <s11-dir>/c0-seed/option-a-compiler --no-tamper --json
<option-a-compiler> compile selfhost/selfcontained/option_a/compiler.themis -o <out>
<option-a-compiler> compile tests/selfcontained/option_a/neg_unsupported.themis -o <out>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/call_record_arg.themis --fixture-manifest <manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/call_record_arg.themis --fixture-manifest <manifest> --output-dir <dir>
```

Recorded result:

- `run_option_a_s11_test.py`: **14/14 pass** (8 positive + 6 fail-closed negatives incl. `self_source_clean_fail`); S2-S8 suites all re-run green (5/17/23/16/18/21/20) with S8 target files byte-identical to the S8 baseline (ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, argv_fs `33176c61...`).
- Independent audit of the 8 S11 positive targets: **8/8 PASS**, 0 source findings, Tier A0, codesign strict, tamper execution killed (`-9`). New call_record_arg target: 1,064,960 B, SHA-256 `60fc232bc978452dcc16fc781f556aa35eb54c8d5264b2224d432a1bbbc91a83`; the other targets keep their S8/S10 hashes.
- C0' at S11: **1,113,408 B**, SHA-256 `f09372b0742d897ead9dbb5e8bb1f5e685fd77abc38b1b5674e617f65b5d2bdf`; S12 (d309524) is docs-only and keeps this pin. Source S is 116,678 B / 2,109 lines / 259 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- Clean fail-closed checks: `C0' compile selfhost/selfcontained/option_a/compiler.themis -o <out>` exits **1 cleanly with no artifact** (~0.3 s); `neg_unsupported` exits 1 with no artifact. S12's marker diagnosis reports that `emit_image16k` emission now completes (last fn=emit_image16k, total=4992 B, stride=3584 B, s.ok=1, no unknown/bad statement) but the 4992 B function exceeds the 3584 B per-function slot; 259 functions at 4992 B would need 1,292,928 B against a 980,992 B helper start. Next options are a 2 MiB wide image or splitting `emit_image16k` into <=~3776 B helpers.
- Real `option-a --compile-only` with S11 C0' and call_record_arg/hello_write/text_concat manifest: **PASS**, `MODE: compile-only`, `BOOTSTRAP: option-a`, `EVIDENCE: option-a-c0-compile-only (mock=False, release_evidence=False)`, `CHAIN: complete=False fixed_point=None stop_reason=compile-only`; C1 `60fc232b...` (call_record_arg), unchanged `0b9da892...`/`23c75066...`; C0' apps audit PASS, exit 42/empty stdout, 12/`hello themis`, 4/`abcd`; argv_fs manifest passes with C1 `33176c61...`; no C2/C3.
- Full `option-a` with call_record_arg source: C0' -> C1 compile 0; C1 `60fc232b...` strict audit PASS; C1 -> C2 `COMPILE-FAIL` (C1 exits 42); `chain.complete=false`, `produced=["c1"]`; no fixed point.
- Driver/emitter untouched at S11/S12: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S11 changes only the Option A compiler source; S12 is docs-only.
- Remaining before C1: resolve the 4992 B `emit_image16k` > 3584 B slot (2 MiB wide image or split); bump-heap record allocation (page per record/byte_text); string escapes if needed; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 20. f15dc04 Option A S13 split image builders (not C1/C2/C3 evidence)

Commands:

```sh
python3 tests/selfcontained/run_option_a_s11_test.py --work-dir <s13-dir> --keep-work
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <8 positive targets>
python3 scripts/audit-selfcontained.py audit --artifact <s13-dir>/c0-seed/option-a-compiler --no-tamper --json
<option-a-compiler> compile selfhost/selfcontained/option_a/compiler.themis -o <out>
<option-a-compiler> compile tests/selfcontained/option_a/neg_unsupported.themis -o <out>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/programs/hello_write.themis --fixture-manifest <manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/option_a/argv_fs.themis --fixture-manifest <argv manifest> --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --compile-only --c0 <c0-dir>/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture examples/hello.themis --output-dir <dir>
python3 scripts/run_selfcontained_chain.py option-a --c0 <c0-dir>/option-a-compiler --source tests/selfcontained/programs/hello_write.themis --fixture-manifest <manifest> --output-dir <dir>
```

Recorded result:

- C0' at S13: **1,113,568 B**, SHA-256 `b77b0314117efe5f6245a5b94a18f49895ed693e5c18b117d069904bdf74eac3`; source S is 117,060 B / 2,119 lines / 261 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- S13 splits the image builder into `emit_image16k` + `emit16k_cd` and `emit_image_big` + `emit_big_cd`; geometry/helper/pool offsets unchanged; ext wide stride is 3744 / max 261 (16+261*3744 = 977,200 <= 980,992).
- S2-S8 suites re-run green (5/17/23/16/18/21/20); S11 runner 14/14. S8 and S11 target files under S13 C0' are byte-identical to the prior baseline; independent audit of the 8 S11 positive targets: **8/8 PASS**, 0 source findings, Tier A0, codesign strict, tamper killed (`-9`). No S13 target suite exists.
- `C0' compile S` exits **1 cleanly with no artifact** (~0.5 s); marker diagnosis: emission passes `emit_image16k` and several functions (previous function finished 656 B ok=1), next failure inside `g_scan_tables` (statement not isolated). `neg_unsupported` exits 1 with no artifact; chain compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S13 C0': hello_write/text_concat manifest **PASS** with C1 `0b9da892...`/`23c75066...`; call_record_arg manifest **PASS** with C1 `60fc232b...`; argv_fs manifest **PASS** with C1 `33176c61...`; C0' apps audit PASS with expected exits/stdout; source S compile-only fails cleanly; no C2/C3.
- Full `option-a` with hello_write source: C1 audit PASS, then C1 -> C2 `COMPILE-FAIL` (C1 exits 12); `chain.complete=false`, `produced=["c1"]`; no fixed point.
- Driver/emitter untouched at S13: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S13 changes only the Option A compiler source.
- Remaining before C1: isolate `g_scan_tables` statement; measure `emit16k_cd`/`emit_big_cd` sizes (`emit_image_big` may need another split); bump-heap record allocation; string escapes if needed; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 21. 4b5a598 Option A S14 record-typed if want restoration (not C1/C2/C3 evidence)

Commands: same S14 pattern as prior sections (`run_option_a_s11_test.py`, S2-S8 runners, audit 8 positive targets, C0' audit, `compile S`, compile-only manifests, full option-a).

Recorded result:

- C0' at S14: **1,113,568 B**, SHA-256 `c0e10de0b1432fa41c12beccf542f013f6a2c3a4f9bd4e785cde17a541f08355`; source S 117,111 B / 2,121 lines / 261 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- S14 restores record-typed `if` branch `want` handling (`g_if` restores `cs.want = s.want`; `g_if_else` sets `es.want = cs.want`). Probe sources v2/v3/w1/w2/m compile; target hashes are byte-identical to S13 and prior baselines (S11-runner targets all match; call_record_arg `60fc232b...`, argv_fs `33176c61...`, ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`).
- S2-S8 suites re-run green (5/17/23/16/18/21/20); S11 runner 14/14; independent audit of 8 S11 positive targets: **8/8 PASS**, 0 source findings, Tier A0, tamper killed (`-9`). No S14 target suite.
- `C0' compile S` exits **1 cleanly with no artifact** (~0.8 s); the next failure after `g_scan_tables` is not yet isolated. `neg_unsupported` exits 1 with no artifact; compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S14 C0': hello_write/text_concat manifest PASS (C1 `0b9da892...`/`23c75066...`), call_record_arg manifest PASS (C1 `60fc232b...`), argv_fs manifest PASS (C1 `33176c61...`); C0' apps audit PASS with expected exits/stdout; no C2/C3. Full `option-a` with hello_write source: C1 strict audit PASS, then C1 -> C2 `COMPILE-FAIL` (C1 exits 12); `chain.complete=false`, `produced=["c1"]`.
- Driver/emitter untouched at S14: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S14 changes only the Option A compiler source.
- Remaining before C1: isolate the next failure after `g_scan_tables`; measure `emit16k_cd`/`emit_big_cd` sizes; bump-heap record allocation; string escapes if needed; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 22. 485b19b Option A S15 g_teq_emit split (not C1/C2/C3 evidence)

Commands: same S15 pattern (`run_option_a_s11_test.py`, S2-S8 runners, audit 8 S11 positive targets, C0' audit, `compile S`, compile-only manifests, full option-a).

Recorded result:

- C0' at S15: **1,113,648 B**, SHA-256 `2874ed6c38fec1afa071f60507965eca94a610db25ace79461f145de33947ea5`; source S 116,960 B / 2,113 lines / 262 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- S15 moves `g_teq_emit`'s 15 inline fixed Text-equality word emits into `g_teq_mid(op, heap)` (identical emitted target bytes) and raises widestride max to 262 (16+262*3744 = 980,944 <= 980,992). S11-runner targets under S15 C0' are byte-identical to S14 (call_record_arg `60fc232b...`, argv_fs `33176c61...`, text_eq `71266e1d...`, ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`).
- S2-S8 suites re-run green (5/17/23/16/18/21/20); S11 runner 14/14; independent audit of 8 S11 positive targets: **8/8 PASS**, 0 source findings, Tier A0, tamper killed (`-9`). No S15 target suite.
- `C0' compile S` passes `g_scan_tables` and `g_teq_emit`, then exits **1 cleanly with no artifact** (~0.9 s); the next failure after `g_teq_emit` is not yet isolated. `neg_unsupported` exits 1 with no artifact; compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S15 C0': hello_write/text_concat manifest PASS (C1 `0b9da892...`/`23c75066...`), call_record_arg manifest PASS (C1 `60fc232b...`), argv_fs manifest PASS (C1 `33176c61...`); C0' apps audit PASS with expected exits/stdout; no C2/C3. Full `option-a` with hello_write source: C1 strict audit PASS, then C1 -> C2 `COMPILE-FAIL` (C1 exits 12); `chain.complete=false`, `produced=["c1"]`.
- Driver/emitter untouched at S15: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S15 changes only the Option A compiler source.
- Remaining before C1: isolate the post-`g_teq_emit` failure; measure `emit16k_cd`/`emit_big_cd` sizes; bump-heap record allocation; string escapes if needed; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 23. 2da319d Option A S16 batch marker and g_binop_op split (not C1/C2/C3 evidence)

Commands: same S16 pattern (`run_option_a_s11_test.py`, S2-S8 runners, audit 8 S11 positive targets, C0' audit, `compile S`, compile-only manifests, full option-a).

Recorded result:

- C0' at S16: **1,113,728 B**, SHA-256 `895e68f1e6317f1481cd87c2c1a1d71d837d099333800c6e31f7dd94996c2be4`; source S 117,136 B / 2,118 lines / 263 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- S16 batch marker: S15 emission stopped at fid130 after 131 functions; `g_binop_num` was 4816 B > 3728 B; next largest were 2984, 2808, 2732, 2632, 2548, 2292, 1872, 1704, 1644, 1496, 1144 B (rest <=1048 B). S16 moves `g_binop_num`'s opcode if-chain into `g_binop_op(op, cmp, heap)` (identical emitted words) and sets widestride max 263 at stride 3728 (16+263*3728 = 980,480 <= 980,992).
- S11-runner targets under S16 C0' are byte-identical to S15 (call_record_arg `60fc232b...`, argv_fs `33176c61...`, text_eq `71266e1d...`, ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`). S2-S8 suites re-run green (5/17/23/16/18/21/20); S11 runner 14/14; independent audit of 8 S11 positive targets: **8/8 PASS**, 0 source findings, Tier A0, tamper killed (`-9`). No S16 target suite.
- `C0' compile S` exits **1 cleanly with no artifact** (~1.3 s); sizes of functions after fid130 (incl. `emit16k_cd`/`emit_big_cd`) are not yet measured and the next failure has not been isolated. `neg_unsupported` exits 1 with no artifact; compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S16 C0': hello_write/text_concat manifest PASS (C1 `0b9da892...`/`23c75066...`), call_record_arg manifest PASS (C1 `60fc232b...`), argv_fs manifest PASS (C1 `33176c61...`); C0' apps audit PASS with expected exits/stdout; no C2/C3. Full `option-a` with hello_write source: C1 strict audit PASS, then C1 -> C2 `COMPILE-FAIL` (C1 exits 12); `chain.complete=false`, `produced=["c1"]`.
- Driver/emitter untouched at S16: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S16 changes only the Option A compiler source.
- Remaining before C1: isolate the next function-size failure after fid130; measure `emit16k_cd`/`emit_big_cd` sizes; bump-heap record allocation; string escapes if needed; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.


## 24. 17655e8/a7f9ec7 Option A S17 ext helper table split and S18 2 MiB geometry plan (not C1/C2/C3 evidence)

Commands: same S17/S18 pattern (`run_option_a_s11_test.py`, S2-S8 runners, audit 8 S11 positive targets, C0' audit, `compile S`, compile-only manifests, full option-a).

Recorded result:

- C0' at S17/S18: **1,114,080 B**, SHA-256 `e688e7cca2b19abb713884d64422e61957ed4469f87ab439b726f98dc86aa2f1`; source S 117,591 B / 2,133 lines / 267 functions. S18 (a7f9ec7) is docs-only and keeps the pin. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- S17 batch marker: emission stopped at fid171 after 172/263 functions; `rt_ext_code` 7172 B > 3664 B was the blocker; next largest were g_binop_num 3544, g_call_bit 2984, emit_image16k 2808, g_teq_emit 2732, g_hdr_param 2632, g_not 2612, g_hdr 2548, emit16k_cd 2292, g_ext_bl 1872, g_const 1704, g_rtab_parse 1644, rest <=1644 B. S17 splits `rt_ext_code`'s 97-word table into `g_ext_c0..c3` + `g_ext_words` (identical words), S 267 functions, widestride max 267 at stride 3664 (16+267*3664 = 978,304 <= 980,992). S18 documents the exact 2 MiB geometry for the next round (H=2,007,056; stride 7168/max 280; pool 2,009,104; head 2,075,664; CD 16,483; SB 16,503; sig 32,768; target 2,129,920).
- S11-runner targets under S17 C0' are byte-identical to S16 (argv_fs `33176c61...`, ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, call_record_arg `60fc232b...`). S2-S8 suites re-run green (5/17/23/16/18/21/20); S11 runner 14/14; independent audit of 8 S11 positive targets: **8/8 PASS**, 0 source findings, Tier A0, tamper killed (`-9`). No S17 target suite.
- `C0' compile S` exits **1 cleanly with no artifact** (~1.5 s); sizes of functions after fid171 (incl. `emit16k_cd`/`emit_big_cd`) are not yet measured and the next failure has not been isolated. `neg_unsupported` exits 1 with no artifact; compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S17 C0': hello_write/text_concat manifest PASS (C1 `0b9da892...`/`23c75066...`), call_record_arg manifest PASS (C1 `60fc232b...`), argv_fs manifest PASS (C1 `33176c61...`); C0' apps audit PASS with expected exits/stdout; no C2/C3. Full `option-a` with hello_write source: C1 strict audit PASS, then C1 -> C2 `COMPILE-FAIL` (C1 exits 12); `chain.complete=false`, `produced=["c1"]`.
- Driver/emitter untouched at S17/S18: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S17 changes only the Option A compiler source; S18 is docs-only.
- Remaining before C1: isolate the next function-size failure after fid171; measure `emit16k_cd`/`emit_big_cd` sizes; bump-heap record allocation; string escapes if needed; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.



## 25. 0bf8a39 Option A S19 2 MiB wide-image layout code slice (not C1/C2/C3 evidence)

Commands: same S19 pattern (`run_option_a_s11_test.py`, S2-S8 runners, audit 8 S11 positive targets, C0' audit, `compile S`, compile-only manifests, full option-a). No wide target exists yet, so no wide-layout audit is possible.

Recorded result:

- C0' at S19: **1,163,696 B**, SHA-256 `4bad33c044a5a03b894ced1242ddd1315a1889789409a5f91f06468b1a8bea1a`; source S 121,194 B / 2,179 lines / 268 functions. C0' audit is non-gating with the same 5 expected seed findings (1 `libSystem`, 3 tool strings, 8 undefined libSystem/stack-protector symbols); codesign passes.
- S19 implements the 2 MiB wide-image layout: widestride = `ext and count>250`; stride 7168 / max 280; H=2,007,056; helper/pool bases parameterized (narrow 980,992; wide 2,007,056; pool = helper + 2048); g_string_code/g_concat_go/g_ext_bl/g_attach_helper updated; new `emit_image_wide` (2 MiB `__TEXT`; `__LINKEDIT` vmaddr 4,297,064,448 fileoff 2,097,152 filesize 32,768; codesig dataoff 2,097,152 datasize 32,768; CodeDirectory 16,483; SuperBlob 16,503; signature 32,768; 512 SHA pages; target 2,129,920 B); g_out.wide + driver_main selection.
- Non-widestride paths are byte-identical: S11-runner targets under S19 C0' match S17 (argv_fs `33176c61...`, ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, call_record_arg `60fc232b...`). S2-S8 suites re-run green (5/17/23/16/18/21/20); S11 runner 14/14; independent audit of 8 S11 positive targets: **8/8 PASS**, 0 source findings, Tier A0, tamper killed (`-9`). No S19 target suite and no wide target emitted yet.
- `C0' compile S` exits **1 cleanly with no artifact** (~2.2 s); the next blocker after adding the wide layout is unmeasured (batch marker needs a rerun). `neg_unsupported` exits 1 with no artifact; compile-only with source S reports `COMPILE-FAIL` (compiler exited 1, no artifact).
- Real `option-a --compile-only` with S19 C0': hello_write/text_concat manifest PASS (C1 `0b9da892...`/`23c75066...`), call_record_arg manifest PASS (C1 `60fc232b...`), argv_fs manifest PASS (C1 `33176c61...`); C0' apps audit PASS with expected exits/stdout; no C2/C3. Full `option-a` with hello_write source: C1 strict audit PASS, then C1 -> C2 `COMPILE-FAIL` (C1 exits 12); `chain.complete=false`, `produced=["c1"]`.
- Driver/emitter untouched at S19: pin `95cd0fd5...` (1,372,224 B); driver-source figures unchanged (179,320 B / 3,130,876 B TIR / 389 fn / 2,631 blocks / max 46 / 14 records / 14 params). S19 changes only the Option A compiler source.
- Remaining before C1: rerun the batch marker after the wide layout, isolate the next blocker (function-size or construct), emit and audit a wide target; bump-heap record allocation and string escapes remain; then C0' compiles S -> C1 and C1==C2==C3. No self-compile, fixed point, clean-env compiler compile path or clean VM exists; no C1/C2/C3 claim.



## 26. c77becb/b3adadb Option A S20/S21 audit (not C1/C2/C3 evidence)

Commands: S20 pattern (`run_option_a_s11_test.py`, S2-S8 runners, audit 8 S11 positive targets, C0' audit, `compile S`, compile-only manifests, full option-a); S21 is docs-only.

Recorded result:

- S20 C0' **1,163,872 B**, SHA-256 `70524232d2dd3157b778e1aa5ca68dabb921368a7c78aff2c911312a77190c2b`; source S 121,660 B / 2,190 lines / 270 functions. C0' audit non-gating with the same 5 expected seed findings; codesign passes. S21 (b3adadb) is docs-only and keeps the pin.
- S20 batch marker: emission stopped at fid202 after 203 functions with only `g_assign_scalar` exceeding 7168 B (8436 B); S20 splits it into `g_assign_scalar_parse` + `g_assign_scalar_done` + thin wrapper, widestride max 280 at stride 7168.
- S20 S11 runner **14/14**; S2-S7 green. S8 initially showed 19/20 only because its runner rebuilt C0' from the working tree while S22 was landing (source 121,663); rerunning S8 in a clean c77becb worktree with the exact S20 C0' (`70524232...`) gave **20/20**. S11-runner targets are byte-identical to S19 (ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, argv_fs `33176c61...`, call_record_arg `60fc232b...`); 8/8 positive targets pass audit.
- S20 `C0' compile S` exits 1 cleanly with no artifact; `neg_unsupported` exits 1; compile-only hello/call_record_arg/argv_fs manifests PASS; source S compile-only `COMPILE-FAIL`. Full option-a hello_write: C1 audit PASS, then C1 -> C2 `COMPILE-FAIL` (C1 exits 12). No wide target yet at S20/S21.
- S21 docs-only records the wide batch marker: 212/270 functions emitted; only `g_match_branch` exceeded 7168 B at 24,008 B (next largest g_assign_scalar_done 6008, emit_image_wide 5168, g_assign_done 4124); next step investigate/split.

## 27. cc2b866/8060592/f0dc0e8 Option A S22-S24 wide C1 emitted, dyld fixed, C1 audit pass, runtime SIGSEGV (not C1/C2/C3 evidence)

Commands: S22/S24 pattern plus `audit-selfcontained.py audit --artifact <C1> --tamper-exec`, `codesign --verify --strict`, direct C1 `compile ret42`, `compile S`, lldb crash trace, and `option-a` compile-only/full chain.

Recorded result:

- S22/S23: wide layout widened to stride 32768 / max 272 (hbase 8,912,912; pool 8,914,960; `__TEXT` 9,437,184; `__LINKEDIT` fileoff 9,437,184 filesize 81,920; CD 73,827; SB 73,847; sig 81,920; target 9,519,104). S22 C0' `9c310486...` (1,163,872 B), S 121,663 B / 2,190 lines / 270 functions; `C0' compile S` exits 0 (~16.7 s) and emitted **C1 9,519,104 B SHA-256 `c5af7df1d0a97ae77f8e2317657c5061f0fb0b4b1259722a76b1bf56b7abec7c`**; codesign --verify --strict passed but independent audit FAILED with `SEG-SIZE: segment __LINKEDIT filesize 0x14000 exceeds vmsize 0x4000`; running C1 exited 134 with dyld `segment '__LINKEDIT' filesize exceeds vmsize`. S22 S11 runner 14/14 and S8 20/20; targets unchanged. S23 (8060592) added absolute `movz/movk` wide pool addressing; selfhost-reported C0' `cb822d8c...` and C1 `d4457a8c...` were not independently rebuilt because S24 landed during the audit; C1 still exited 134.
- S24 (f0dc0e8): fixed wide `__LINKEDIT` vmsize to 81,920. C0' **1,163,872 B SHA-256 `776874f4b74b47069b94982d84d04b68207881cd0488efac6f62aca8a78f614c`**; source S 121,924 B / 2,190 lines / 270 functions (build source hash `1b7b556e...`). `C0' compile S` exits 0 (~19 s) and writes **C1 9,519,104 B SHA-256 `ca323d4ba0d3c8f1b4c6f51111e971420f6bfd089efeea521f4acdbc80653852`**; independent audit **PASS** (0 findings, codesign strict pass, tamper killed `-9`); `C0'` audit non-gating (5 expected seed findings). C1 now loads/runs but `C1 compile ret42` and `C1 compile S` exit **139 SIGSEGV** with no artifact; lldb showed `ldrb w27,[x20,x26]` at `0x100880468` with `x20=0x880d8d`, i.e. the concat-helper copy loop read a low pool address that omitted the image base. S24 S11 runner 14/14; targets unchanged.
- S24 `option-a --compile-only` with source S PASS as labelled partial evidence (C1 `ca323d4b...` audited, `chain.complete: false`); full `option-a` with source S fails at C1 -> C2 `COMPILE-FAIL` (compiler exited -11); full hello_write fails at C1 -> C2 (exit 12). No fixed point.
- S25 (46a05f2) is docs-only and keeps the S24 pin. Its synthetic wide probes: wide_ext ret rt_argc(0) -> exit 1; wide_rec -> 42; wide_str text_len -> 2; wide_txt text_concat -> -11 (SIGSEGV).

## 28. ff06805 Option A S27 PC-relative ADRP wide pool addressing (C1 audit PASS; C1 runtime still fails; not C1/C2/C3 evidence)

Commands: same S27 pattern plus wide probes (`wp_pool`, `wp_txt`, `wp_ext`, `wp_len`, `wp_argv`, `wp_fs`, `wp_eq`, `wp_slice`, `wp_big`), `audit-selfcontained.py audit --artifact <C1> --tamper-exec`, direct C1 `compile ret42`/`compile S`, and debug marker builds (not committed).

Recorded result:

- Diagnosis of S24 C1 SIGSEGV: wide `g_string_code` emitted `movz x0,#lo; movk x0,#hi,lsl #16` with offset only (`1024+helper+2048+off` = e.g. 0x880d8d), which is not a valid address in a PIE image and omits the image base/slide. Fixed in ff06805 by emitting PC-relative `ADRP x0, page` + `ADD x0, x0, #low12` for the wide path (`g_adrpword`); narrow `ADR` is untouched.
- S27 C0' **1,163,952 B SHA-256 `b1916b88de96cfc16949d6bc9b3891cca78e0eb3251388d9cac32c18004cb3a3`**; source S 122,132 B / 2,195 lines / 271 functions (new `g_adrpword`). C0' audit non-gating, same 5 expected seed findings; codesign passes.
- Wide probes with S27 C0': `wp_pool` prints `ab` exit 2; `wp_txt` prints `abcd` exit 4 (both were EFAULT/SIGSEGV before); `wp_ext` 1; `wp_len` 2; `wp_argv hello` -> `hello` exit 5; `wp_fs` -> `hello` exit 42; `wp_eq` 42; `wp_slice` 42; `wp_big` (1 MiB buffer, read mini, search) 7.
- `C0' compile S` exits 0 and writes **C1 9,519,104 B SHA-256 `ca5527505c4a4778ebc816bc5964aece10ed93119480e9bed8f26d06d06bac95`**; independent audit **PASS** (0 findings, codesign strict pass, tamper killed `-9`). No C0' geometry change beyond +80 B seed size.
- **C1 still fails at runtime**: `C1 compile ret42` and `C1 compile hello_write` exit **1** with no artifact; `C1 compile S` exits **139**; C2 is not produced. Debug marker builds (reverted before commit) showed C1 receives the correct 144-byte mini source, parses args/read correctly, but its `g_compile_source` computes `ext=true`, `big=true`, `wide=true` for mini where C0' computes `noext/small/narrow`; a marker build emitted a corrupted 34,072-byte image. The remaining bug is therefore in C1's generated compiler logic (wide G codegen/runtime, e.g. text search/record-return/field or boolean handling), not pool addressing. Bump-heap record allocation and string escapes also remain.
- S27 S2-S8 suites all green (5/17/23/16/18/21/20); S11 runner **14/14**; S8 and S11 targets are byte-identical to prior baselines (ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, argv_fs `33176c61...`, call_record_arg `60fc232b...`); 8/8 S11 positive targets audit PASS.
- Real `option-a --compile-only`: hello/text PASS (C1 `0b9da892...`/`23c75066...`); source S PASS as labelled partial evidence (`option-a-c0-compile-only`, C1 `ca552750...` audited, `chain.complete=false`, fixed_point=null). Full `option-a` source S: C1 audit PASS, then C1 -> C2 `COMPILE-FAIL` (compiler exited -11); full hello_write: C1 -> C2 `COMPILE-FAIL` (C1 exits 12). `chain.complete=false`; no fixed point.
- Remaining: diagnose/fix C1's wide compiler-logic misbehavior so C1 compiles ret42/hello/S cleanly; then C1 -> C2 -> C3 with C1==C2==C3 and Tier A0 audit; bump-heap record allocation and string escapes remain. No C1/C2/C3, self-compile, fixed point, clean-env compiler path or clean VM claim.



## 29. S28 g_if condition-load, g_emit_arg SP fallback, 16 KiB wide geometry; real option-a chain PASS (candidate evidence only)

Commands: S28 pattern (`run_option_a_s11_test.py`, S2-S8 runners, audit C0'/C1/C2/C3, direct C1 compiles, `option-a --c0 <h2> --source selfhost/selfcontained/option_a/compiler.themis --fixture-manifest <manifest>`), wide probes, lldb/crash-report diagnosis, and `/usr/bin/time -l` memory measurement.

Recorded result:

- Diagnosis chain: (a) C1's `g_compile_source` misread flags because `g_if_build` emitted `cbz x0` immediately after the condition code; bare Bool variable conditions (and some short-circuit states) emitted no load, so stale `x0` was tested (`if okall then` tested a previous value; a probe `if tctx_big then` tested `sg.helper`). Fix: `g_if_build` emits `g_ldr(0, cs.rv)` before `cbz`; `g_if_then` base moves from cond_off+4 to cond_off+8 and `g_if_else` es_start from cond_off+4+then_len+4 to cond_off+8+then_len+4. (b) C1 compiling S then crashed in `g_match_branch` calling `g_skip(cs.line, ...)` with `x0=0x14f0`: `g_emit_arg`'s large-slot Text fallback emitted `movz xk,#imm` + `add xk, xzr, xk` (absolute `0x14f0`) instead of `add xk, sp, xk`; fixed to `0x8B2063E0 + k*0x10001` (verified with clang encoding). (c) C1 compiling S then hit ~2.8 GB RSS and was OOM-killed: wide stride 32768 makes `g_emit_functions` code accumulation O(n^2) in memory. Wide geometry shrunk to stride 16384 / maxf 280 (hbase 4,587,536; `__TEXT` 4,718,592; `__LINKEDIT` vmaddr 4,299,685,888 fileoff 4,718,592 vmsize/filesize 49,152; CD 36,963; SB 36,983; sig 49,152; 1,152 SHA pages; target 4,767,744); `g_match_branch` split into `g_match_branch` + `g_match_branch_mid` to fit 16 KiB slots. (The audit first rejected `__LINKEDIT` vmsize 0xA000 as not a multiple of 0x4000; 0xC000 fixed it.)
- S28 pins: C0' **1,180,544 B**, SHA-256 `53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77`; source S **122,507 B / 2,203 lines / 272 functions** (build source SHA-256 `aae5cc83...`). C0' audit non-gating, same 5 expected seed findings.
- C0' compiles S to **C1 4,767,744 B SHA-256 `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613`**. C1 compiles S to **C2** and C2 compiles S to **C3**; `C1 == C2 == C3` byte-identical (same hash), each ~20 s and ~2.5-2.7 GB peak RSS. Independent Tier A0 audit on C1/C2/C3: **PASS** (codesign strict, tamper killed `-9`, 0 findings each).
- C1 in a stripped env (`env -i PATH=/usr/bin:/bin HOME=/tmp TMPDIR=/tmp`) compiles ret42 (16,640 B), hello_write (1,064,960 B), text_concat (1,064,960 B) exit 0; targets are audited and run (42/12 "hello themis"/4 "abcd"). ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, call_record_arg `60fc232b...`, records_simple are unchanged; sources exercising Bool-variable `if` changed as expected: argv_fs `695a235cd6e0...` (16 chars `695a235c02efd713`), match_slice `4294649e9e78a2b6`, text_abi `42a6b34d956fbf1d`, match_if_expr `83a73311f44e2fac`, text_eq `27e52b883915e7dc`.
- Real `option-a` full chain (C0' `53a9a77d...`, source S, fixtures hello_write/text_concat/call_record_arg/argv_fs): **`RESULT: PASS`**, `MODE: chain`, `BOOTSTRAP: option-a`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, **`CHAIN: complete=True fixed_point=True stop_reason=None`**, C0 `53a9a77d228991c4 size=1180544`, C1/C2/C3 `c695bc466ab57b6f size=4767744`; all fixtures pass with expected exits/stdout. This is candidate evidence only: C0' is stage0-built, `release_evidence` is false, and clean-VM plus independent release audit are still required.
- Suites: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20, S11 14/14 (15 S11 cases incl. self_source_clean_fail).
- Remaining limits: C1 compile-S peaks at ~2.5-2.7 GB RSS because code accumulation is still O(n^2); bump-heap record allocation and string escapes remain. No release-grade or clean-VM claim.



## 30. S28 independent release-grade audit and clean-env qualification (candidate evidence only; release_evidence false)

Audit revision: `01209e9a84f7b7bbc9a5ff0c0330423ec5246a64` (S28), clean tree, macOS 27.3.1 arm64; S29 was not present when this audit ran. Full record: docs/design/option-a-c1-audit.md.

Commands (fresh /tmp/sc-rel-s28, outside chain-held artifacts):

```sh
python3 scripts/build_option_a_compiler.py --out-dir /tmp/sc-rel-s28/c0-build
python3 scripts/run_selfcontained_chain.py option-a --c0 /tmp/sc-rel-s28/c0-build/option-a-compiler --source selfhost/selfcontained/option_a/compiler.themis --fixture-manifest <manifest> --output-dir /tmp/sc-rel-s28/chain --report /tmp/sc-rel-s28/chain-report.json
python3 scripts/audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec --json --artifact <chain>/C1.macho --artifact <chain>/C2.macho --artifact <chain>/C3.macho
codesign --verify --strict --verbose=2 <chain>/C1.macho
env -i PATH=<empty-bin> HOME=<home> TMPDIR=<tmp> LANG=C LC_ALL=C TZ=UTC /usr/bin/time -l <C0'/C1/C2> compile source.themis -o <out>
```

Recorded result:

- Fresh C0' build matches pin: **1,180,544 B SHA-256 `53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77`**; S 122,507 B / 2,203 lines / 272 functions, source SHA-256 `aae5cc83...`. Real `option-a` full chain: **PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, C1=C2=C3 **4,767,744 B SHA-256 `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613`**, 0 errors/warnings.
- Independent Tier A0 audit of C1/C2/C3 outside the chain: overall ok true, 7 source files scanned, 0 source findings; each artifact ok with 0 errors; codesign strict pass (valid on disk, satisfies Designated Requirement); tamper rejected, execution killed (-9); dylibs [], undefined symbols 0, artifact_string_findings []; load commands only LC_SEGMENT_64 x3, LC_BUILD_VERSION, LC_LOAD_DYLINKER, LC_MAIN, LC_CODE_SIGNATURE; code signature `themis_out`, adhoc, page 4096, n_code_slots 1152, code_limit 4,718,592, dataoff 4,718,592, datasize 49,152, own_hashes_valid true. C0' remains non-gating with 5 expected seed findings.
- Fixtures at all four stages (C0', C1, C2, C3): hello_write exit 12 stdout `hello themis`, text_concat exit 4 stdout `abcd`, call_record_arg exit 42, argv_fs (arg hello) exit 42 stdout `hello`; audit ok and clean env on compile and run; target hashes identical across stages: hello_write `0b9da89265ad0be9...`, text_concat `23c750662a44724f...`, call_record_arg `60fc232bc978452d...`, argv_fs `695a235c02efd713...`.
- Clean-env qualification: chain report 35 clean-env checks, `all_path_isolated: true`, `forbidden_tools_resolvable: false`; PATH is an empty directory and HOME/TMPDIR are under the fresh workdir for every C1/C2/C3 compile and app run; forbidden names (clang, clang++, ld, ld64, as, codesign, python3, python, themis-build, themis-lower, themis-llc, tir-check, tir-verify) resolve to nothing. Independent stripped-env reproduction outside the chain: C0'->C1 7.08 s / 2,079,113,216 B RSS; C1->C2 21.59 s / 2,618,523,648 B; C2->C3 21.43 s / 2,351,742,976 B; all outputs `c695bc46...`; fake-tool sentinel never invoked; empty bin stayed empty. C1 also compiled hello_write (0b9da892..., run 12 `hello themis`) and argv_fs (695a235c..., run 42 `hello`, oafile 5 bytes `hello`) in that stripped env, matching C0' targets.
- Isolation residual: same macOS host/kernel/dyld (no clean VM or network/syscall sandbox); dyld maps shared-cache system libraries for any process (observed via DYLD_PRINT_LIBRARIES even for a zero-LC_LOAD_DYLIB app), but C1 has no linked dylib, no undefined symbol and no bindings to them; C0' build still depends on pinned stage0 binaries + clang/ld64 (allowed seed, not re-derived); audit toolkit/source scan are project-authored; C1 compile-S peaks ~2.6 GB RSS (O(n^2) accumulation; no bump heap); string escapes remain unsupported; external/third-party sign-off pending.
- Release-evidence criteria (R1-R8) and status are in docs/design/option-a-c1-audit.md: R1-R6 PASS, R7 independent sign-off PARTIAL (in-project independent verifier; external sign-off pending), R8 clean-VM/hidden-dependency closure PENDING. Recommendation: **candidate/experimental** release of the C1 subset only; `release_evidence` remains **false**; not stable/production/full V1. Blockers to release_evidence true: clean-VM reproduction, external sign-off, memory/scalability (bump heap/O(n^2)/RSS), supported/unsupported construct matrix incl string escapes, stage0 seed provenance/trust boundary.


## 31. S29-RSS bump heap + 128B pending buffer + balanced emitter (candidate; not release evidence)

- S29 adds wide-only bump-heap allocation (x20 bump/x21 end, 2 GB mmap reserve, `rt_concat_code_wide`, wide record literals and byte_text bump; narrow helper/target bytes unchanged), a 128-byte `g_emit` pending buffer with flushes at branch boundaries, balanced function emission (`g_emit_chunk`/`g_emit_balanced`, chunks of 16), and `g_match_branch` split into `g_match_branch_mid` + `g_match_branch_finish` to fit 16 KiB slots. No bump-exhaustion fallback yet.
- Pins: C0' **1,280,240 B**, SHA-256 `1254e09e327ad27616c05bed87fe5d8ab67e5bf6a761fc813b6f6350be86c50e`; S **127,544 B / 2,260 lines / 279 functions**, source SHA-256 `16794db64f5322aa7b0a764fc5fa7395acc9d0c54867afe4b51ee01d091f3dbf`. C1 = C2 = C3 = **4,767,744 B**, SHA-256 `ecc2aa57384a6852ab48981ad32e76ca7fd2a073f03fbd994573da31a9666bbf` (geometry unchanged).
- Guarded RSS runs (`themis-run --memory-metric rss`, one at a time, `--resource-report`): C0'->C1 at 2560 MiB exit 0, RSS **1,923,284,992 B / 9.54 s**, free 50->36%, swap 2750.88 MB unchanged; C1->C2 at 3072 MiB exit 0, RSS **1,683,308,544 B / 3.44 s**, free 38%; C2->C3 at 3072 MiB exit 0, RSS **1,187,004,416 B / 3.38 s**, free 41%. Watchdog not triggered; no cap kills. S28 baseline C1 compile-S was 2,618,523,648 B / 21.59 s (C2 2,351,742,976 B / 21.43 s).
- Audit: independent `audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec` on C1/C2/C3 => overall ok, 0 source findings; each size 4,767,744, ok true, codesign pass, tamper pass (-9), dylibs [], undefined 0, errors 0.
- Real `option-a` full chain (C0' `1254e09e...`, source S, fixtures hello_write/text_concat/call_record_arg/argv_fs): **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, C1=C2=C3 `ecc2aa57...`; fixtures pass at all stages; 35 clean-env checks.
- Narrow paths verified unchanged: ret42 `d1ef766a...`, hello_write `0b9da892...`, argv_fs `695a235c...`, text_concat `23c75066...`, call_record_arg `60fc232b...`. S2-S8/S11 suites green.
- Remaining: S29 has no independent external/third-party sign-off yet (R7 partial; S28 audits at 7433c64f/60f0727a); R8 clean-VM closure pending; bump heap has no exhaustion fallback; string escapes remain. `release_evidence` stays false; candidate/experimental subset only. 0.8.0 release notes describe S28; S29 is a post-0.8.0 candidate slice.


## 32. S30 string escapes + wide bump-heap exhaustion fallback (candidate; not release evidence)

> **S31 correction (current behavior).** The S30 backslash-escape claim
> below was non-conformant with DR-LDS-O03 / THEMIS-GRAMMAR-001 and is
> superseded by S31 `u{HEX}` decoding (section 33). This section remains
> the historical S30 record (commit d8a78702), including its pins.

- S30 adds A-0 string escapes (`\n`, `\t`, `\r`, `\0`, `\"`, `\\`; unrecognized backslash pairs stay literal; escape-free targets byte-identical) and wide bump-heap exhaustion safety: record literals, `byte_text` and concat check `x20+size <= x21`, fall back to per-allocation mmap pages, and exit(1) cleanly on mmap failure (raw Darwin syscall carry flag checked immediately after `svc`; the 2 GB reserve mmap failure sets x20=x21=0 so all allocations fall back). Wide-only; narrow paths and ret42 `d1ef766a...`, hello_write `0b9da892...`, argv_fs `695a235c...`, text_concat `23c75066...`, call_record_arg `60fc232b...` are byte-identical. `g_zeros_fast` function padding keeps C0'->C1 under the guard.
- Pins: C0' **1,313,360 B**, SHA-256 `ec5aa3d4543afab9b86d1a2034419e4f33512c548d6793c105e8f2ad898fe78e`; S **131,313 B / 2,292 lines / 280 functions**, source SHA-256 `3630eb67950918032364e718d87a360cfca1930b04bc3b502e63184621595a6d`; C1 = C2 = C3 = **4,767,744 B**, SHA-256 `d93eb97f4f70ae57a3d4267883120aa2443da1e444922df806261e93472f54e0` (geometry unchanged: 16 KiB stride / maxf 280).
- Guarded RSS (`themis-run --memory-metric rss`, serial, `--resource-report`): C0'->C1 at 2560 MiB exit 0, child peak RSS **2,755,330,048 B / 8.34 s**, free 52->51%, watchdog not triggered (peak ~2.6% above the nominal 2560 MiB cap between watchdog samples; no cap kill); C1->C2 at 3072 MiB exit 0, RSS **1,236,156,416 B / 3.39 s**, free 57->57%; C2->C3 at 3072 MiB exit 0, RSS **1,226,850,304 B / 2.98 s**, free 57->58%; swap unchanged at 2702.88 MB across measured runs.
- Audit: independent `audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec` on C1/C2/C3 => overall ok, 0 source findings; each size 4,767,744, ok true, 0 errors, codesign pass, tamper pass (-9), dylibs [], undefined [], codesign strict valid.
- Real `option-a` full chain (C0' `ec5aa3d4...`, source S, fixtures hello_write/text_concat/call_record_arg/argv_fs/string_escapes): **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, C1=C2=C3 `d93eb97f...`; 20 fixture stage runs (5 fixtures x C0'/C1/C2/C3) pass, 43 clean-env checks with `all_path_isolated: true`.
- S30 runner `tests/selfcontained/run_option_a_s30_test.py`: **13/13** (`OPTION-A-S30-RESULTS.json`): escapes (compile x2 deterministic, audit, exit 42, exact stdout incl. NUL), unterminated string fail-closed, five narrow hash pins, and synthetic 16-byte-heap probes (250 dummy fns + `rt_argc`; target 4,767,744 B; both heap-size `movz` immediates patched to 16 B, re-signed ad-hoc): record 1101 allocs/17,616 B -> exit 77; byte_text 1101/17,616 -> 77; concat 129/16,770 -> 2; init-mmap forced fail -> 77; alloc-fallback forced fail -> exit 1; concat-fallback forced fail -> exit 1; unpatched exits match.
- Suites: S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20, S11 14/14.
- Remaining: C0'->C1 peak RSS is tight against the 2560 MiB cap (2.755 GB; page-granular seed allocator + O(n^2) emitter); fallback mmaps are per-allocation and not reclaimed; narrow record/byte_text allocation and `rt_alloc` still use unchecked inline mmap; S30 external/third-party sign-off (R7) and clean-VM closure (R8) pending; `release_evidence` remains false; candidate/experimental subset only.


## 33. S31 spec-conformant u{HEX} string escapes (candidate; not release evidence)

- **Correction.** S30 decoded backslash escapes (`\n`, `\t`, `\r`, `\0`, `\"`, `\\`); DR-LDS-O03 / THEMIS-GRAMMAR-001 define text literal escapes only as `u{HEX}` (uppercase hex, 1 to 6 digits, no leading zeros, Unicode scalar 0..10FFFF non-surrogate), with printable ASCII 0x20..0x7E (backslash included) literal, `u{22}` a quote and `u{75}{` the literal `u{`; there are no backslash escapes. S31 corrects G's scanner/pool/emitter (`g_decode` state machine emits 1-4 UTF-8 bytes; `g_find_char` skips `u{...}` on quote search; raw `u{`, malformed escapes and raw control/DEL/non-ASCII bytes fail closed with exit 1 and no artifact; no diagnostics registry, so no `SYN-INVALID-ESCAPE` text). 280 functions / `maxf` 280 unchanged; escape-free targets byte-identical.
- **Motivation.** Real V1 sources such as `selfhost/compiler.themis` use literal backslashes for JSON escaping (`"\u{22}"` must decode to backslash+quote 5C 22, `"\\"` to 5C 5C, bare `u{22}` to 22, `"\n"` to backslash+n). That rich compiler source (404,716 B / 6,242 lines / 858 `fn` declarations) is still **not** compiled by C1 and no such claim is made; only the escape semantics it depends on are now conformant.
- **Fixtures/runners.** `string_escapes.themis` rewritten (44-byte message with `u{22}`, `u{9}`, `u{A}`, `u{0}`, `u{75}{`, `"\u{22}"`, `"\\"`, `u{E9}`; boundaries `u{7F}`/`u{80}`/`u{7FF}`/`u{800}`/`u{FFFF}`/`u{10000}`/`u{10FFFF}`/`u{0}`; `"p\qx"`; `"U{22}"`; exact stdout hex, exit 42, SHA-256 `948db5293fe01eb7d12c10cdb9bade76f940db0ebef94a38268a666f5c5570f7`). New `backslash_literal.themis` (stdout `5C 22 5C 5C`, exit 42, SHA-256 `4f4e1685d96418535720a832304a663791def5f809f9d90a2e5e69449aa861ea`) and `unicode_escapes.themis` (stdout `C3 A9 F0 9F 98 80`, exit 42, SHA-256 `feca7e5fb54a1983bb9f6946026419e7705cf5e2432c48981719d81843838db4`). `run_option_a_s31_test.py` **34/34** (`OPTION-A-S31-RESULTS.json`): 3 positives (compile x2 deterministic, Tier A0 audit + source scan, clean-env run, exact bytes/sha/exit/stdout), 26 fail-closed negatives (25 malformed/raw literals: lowercase hex, leading zeros, >6 digits, empty/raw `u{`, missing `}`, spaces/invalid digits, D800/DFFF, 110000/FFFFFF/1F6000, raw tab/DEL/non-ASCII/newline/CR; plus `neg_string_unterminated.themis`), 5 narrow hash pins. `run_option_a_s30_test.py` updated to the spec fixture and re-run **13/13** (`OPTION-A-S30-RESULTS.json` regenerated; heap probes unchanged).
- **Pins.** C0' **1,329,872 B**, SHA-256 `3ae1d5f514b09a2a50747680eae8431d5fbc5494207f454f0975e9c9a1c7754e`; S **133,096 B / 2,304 lines / 280 functions**, SHA-256 `52965603906723d5600ede41fa8d6420e6d9b75e79bce12406f12b1ebfa965ed`; C1 = C2 = C3 = **4,767,744 B**, SHA-256 `ceb7860c3d9aa5445c6dd855b3977100e5d84919470a472053a69d4245dd47db` (geometry unchanged: 16 KiB stride / maxf 280 / hbase 4,587,536).
- **Guarded RSS** (`themis-run --memory-metric rss`, serial, `--resource-report`; `OPTION-A-S31-GUARDED-RESULTS.json`): C0'->C1 at 2560 MiB exit 0, child peak RSS **2,126,938,112 B / 7.95 s**, free 53->48%, swap 2414.88 MB unchanged, watchdog not triggered; C1->C2 at 3072 MiB exit 0, RSS **1,210,499,072 B / 3.37 s**, free 48->49%; C2->C3 at 3072 MiB exit 0, RSS **1,237,286,912 B / 3.16 s**, free 48->48%; swap unchanged across the three runs (host swap total read 3072.00M at the later chain rerun; usage 2151.56M, unchanged during that run).
- **Audit/chain.** `audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec` on C1/C2/C3 => overall ok, 0 source findings; each ok, 0 errors, codesign pass, tamper -9, dylibs [], undefined [], artifact_string_findings [], load commands LC_SEGMENT_64 x3 + LC_BUILD_VERSION + LC_LOAD_DYLINKER + LC_MAIN + LC_CODE_SIGNATURE. Real `option-a` full chain (C0' `3ae1d5f5...`, source S, fixtures hello_write/text_concat/call_record_arg/argv_fs/string_escapes/backslash_literal/unicode_escapes): **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, C1=C2=C3 `ceb7860c...`; 28 fixture stage runs (7 fixtures x C0'/C1/C2/C3) pass, 59 clean-env checks with `all_path_isolated: true`, `forbidden_tools_resolvable: false`.
- **Suites.** S31 34/34, S30 13/13, S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20, S11 14/14.
- **Remaining.** Fail-closed only (no diagnostics registry); Option A subset only and rich `selfhost/compiler.themis` not compiled; C0'->C1 RSS 2.127 GB vs 2560 MiB cap (still tight; page-granular seed allocator + O(n^2) emitter); fallback mmaps per-allocation and not reclaimed; narrow record/`byte_text` and `rt_alloc` inline mmap unchecked; S31 external/third-party sign-off (R7) and clean-VM closure (R8) pending; `release_evidence` remains false; candidate/experimental subset only; S28 independent audits remain `7433c64f`/`60f0727a`.

## 34. S32 12-register user ABI x0-x11 (candidate; not release evidence)

- **ABI.** A-0 user arguments move from x0-x7 to x0-x11 (`g_args` big-mode `maxk` 8 -> 12; narrow stays 6), covering the 14 rich `selfhost/compiler.themis` functions with 9-12 total parameters (allocator included) and their 67 call sites (static shape: arity 9:3, 10:5, 11:5, 12:1; call args 9:10, 10:26, 11:23, 12:8). Int/Bool/record values load from the caller's 16-byte slot; Text arguments pass the slot address and are copied by the callee's Text prefix (x8-x11 work). Results stay in x0/x1; x9 stays the body scratch. Function-table `count*16 + param_count` already encodes 12.
- **Implementation.** 280 functions / `maxf` 280 unchanged. `g_emit_fn` emits x8..x11 stores into slots 8..11 only when param count > 8 (no extra code for <=8). `g_prologue` uses x12 instead of x9 as the frame-size scratch only when `nparams > 8` (x9 was clobbered before argument 9 could be stored; an early probe returned the 192-byte frame size as arg 9), keeping the old x9 sequence for <=8. `g_prescan_hdr` rejects >12-parameter headers (even uncalled); `g_args` rejects >12 arguments or a count mismatch; both exit 1 with no artifact.
- **Fixtures/runners.** New `args12.themis` (1,064,960 B, SHA-256 `55051662948dbf1a1f76ab9d261601aa7df098c4b4794bf215769dec91b59acc`, exit 42, stdout `ABCDEFGHIJK`): `check12` per-position 101..112, `sum12` weighted 1..12 (650), `nested12` nested 12-arg call, `rec12` 12-arg recursion (payload 6,11,...,56), `mix12` Int/Bool/Text/record at x11, `tail12` Text at x11, `c8..c11` rich-shape Text concat helpers with 9-12 total parameters. `args9.themis` (1,064,960 B, `2d8f3d862375051008e7e08fcf3cc75a26a1f260950469144aeca21a1518f626`, exit 42) selects big mode via `maxparams > 6` alone; `args8` keeps `cd2cf1bb...`/exit 36. `neg_args13.themis` (13 parameters + 13 args) and `neg_call13.themis` (12-param callee, 13 args) fail closed; generated negatives cover an uncalled 13-param function and an 11-arg short call. `run_option_a_s32_test.py` **16/16** (`OPTION-A-S32-RESULTS.json`): 3 positives (compile x2 deterministic, Tier A0 audit + source scan, clean-env run, exact bytes/sha/exit/stdout), 4 fail-closed negatives, 8 pre-S32 target pins, rich-shape check.
- **<=8-parameter byte identity.** Pre-S32 C0' `3ae1d5f5...` (rebuilt byte-identically from v0.9.0 HEAD) vs S32 C0' `259e7f6e...`: 41/41 existing positive fixtures byte-identical, 0 differing; `alloc_arena`/`argv`/`text_bytes`/`unsupported_while` fail on both. Pre-S32 C0' compiles the new S to the same C1 (`9f7cade3...`, peak 2,001,321,984 B / 8.42 s); `args9`/`args12` fail closed on the pre-S32 C0' and compile with S32.
- **Pins.** C0' **1,362,896 B**, SHA-256 `259e7f6e823d6c8ba44b2a7c5bd95625e487ecfea55764f0923ab9e4049357f2`; S **133,683 B / 2,310 lines / 280 functions**, SHA-256 `23983760cb8d0a62682103e47b23ea23c1512ee468422cc8b476880c593122c2`; C1 = C2 = C3 = **4,767,744 B**, SHA-256 `9f7cade3f7e77cdfb2f9a9cd6f92a9a99434d8d19305f9f62872e93749e14c1f` (geometry unchanged: 16 KiB stride / maxf 280 / hbase 4,587,536).
- **Guarded RSS** (`themis-run --memory-metric rss`, serial, `--resource-report`; `OPTION-A-S32-GUARDED-RESULTS.json`): C0'->C1 at 2560 MiB exit 0, child peak RSS **2,117,763,072 B / 8.27 s**, free 41->36%, swap 2248.00 MB unchanged, watchdog not triggered; C1->C2 at 3072 MiB exit 0, RSS **1,239,482,368 B / 3.68 s**, free 37->43%; C2->C3 at 3072 MiB exit 0, RSS **1,239,547,904 B / 3.41 s**, free 44->42%; swap unchanged across the three runs. Minimum free% observed during the slice was 35% (after the suite sweep).
- **Audit/chain.** `audit-selfcontained.py audit --scan-source selfhost/selfcontained/option_a --tamper-exec` on C1/C2/C3 => overall ok, 0 source findings; each ok, 0 errors, codesign pass, tamper -9, dylibs [], undefined [], artifact_string_findings [], load commands LC_SEGMENT_64 x3 + LC_BUILD_VERSION + LC_LOAD_DYLINKER + LC_MAIN + LC_CODE_SIGNATURE. Real `option-a` full chain with checked-in `tests/selfcontained/option_a/chain-fixtures-s32.json` (10 fixtures: hello_write, text_concat, call_record_arg, argv_fs, string_escapes, backslash_literal, unicode_escapes, args8, args9, args12): **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, C1=C2=C3 `9f7cade3...`; 40 fixture stage runs pass (C0'/C1/C2/C3 each compile args12/args9), 40 app audits ok, 83 clean-env checks with `all_path_isolated: true`, `forbidden_tools_resolvable: false`, 0 errors; 34.75 s wall, free 38->39%; swap usage moved 2240.00M -> 2315.44M around the chain run (host state; free% stayed >=38%).
- **Suites.** S32 16/16, S31 34/34, S30 13/13, S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20, S11 14/14.
- **Remaining.** ABI slice only: the rich `selfhost/compiler.themis` is still not compiled (860 `fn` declarations > `maxf` 280; no `themis_main`/export output path; per-function slot limits; unsupported constructs remain S33+). S32 does not scale geometry. C0'->C1 RSS 2.118 GB vs 2560 MiB cap (still tight; S30 observed a sampler-missed 2.755 GB peak); fallback mmaps per-allocation and not reclaimed; narrow record/`byte_text` and `rt_alloc` inline mmap unchecked; S32 external/third-party sign-off (R7) and clean-VM closure (R8) pending; `release_evidence` remains false; candidate/experimental subset only; S28 independent audits remain `7433c64f`/`60f0727a`.

## 35. S33a derived wide geometry, 280/512 tiers, fail-closed >512 and strict memory protocol (candidate; not release evidence)

- **Scope (safe restart after the S33 memory incident).** S33's large-target probes and WIP were reverted; S33a implements only the derived wide-image geometry and the 280/512 function tiers. S stays at **280 functions** (no new compiler functions); the 513-900 tier, 900 headroom and the S33 rich-compiler work are **not** implemented, and no probe/target with more than 512 functions is compiled or run.
- **Derived geometry.** `emit_image_wide` derives `text_size = round_up_64KiB(1024 + code_size + 65536)`, `pages = text_size/4096`, `cdlen = 99 + pages*32`, `sblen = 20 + cdlen`, `sig_size = round_up_16KiB(sblen)`; these drive `__TEXT`, `__LINKEDIT`, `LC_CODE_SIGNATURE`, head/padding, `g_pages`, CD, SB, signature and asserts (`pool_len <= 65536`, `text_len(cd)==cdlen`, `text_len(sb)==sblen`, `text_len(head)==text_size`, `text_len(sig)==sig_size`). The old hardcoded wide image constants were removed. The 280 tier reproduces `__TEXT` 4,718,592 / pages 1,152 / CD 36,963 / SB 36,983 / sig 49,152 / target 4,767,744; the 281..512 tier gives `__TEXT` 8,519,680 / pages 2,080 / CD 66,659 / SB 66,679 / sig 81,920 / target **8,601,600** (`code_size` 8,390,672).
- **Tiering.** Narrow/big mode and `widestride = ext and ft.count > 250` are unchanged. Wide path: <=280 -> `maxf` 280 / `hbase` 4,587,536; 281..512 -> `tier512` -> `maxf` 512 / `hbase` 8,388,624 (`16 + 512*16384`) / stride 16 KiB; >512 fails `ft.count le maxf` before codegen and emits no artifact. Non-ext sources stay in big mode (`maxf` 478); >512 fails closed in every mode.
- **Probes/negatives (`run_option_a_s33_test.py`, `OPTION-A-S33-RESULTS.json`).** 9/9: generated probes 300/400/450/500/512 functions compiled twice by C1 under a 3072 MiB cap, byte-deterministic, each exactly 8,601,600 B, Tier A0 audit clean (codesign pass, tamper -9, dylibs [], undefined [], artifact string findings [], source scan 0, `__TEXT` 8,519,680 / `__LINKEDIT` 81,920 / 2,080 pages / codeLimit 8,519,680 / dataoff 8,519,680 / datasize 81,920), clean-env standalone run exit 42 stdout `s33`. Probe SHA-256: 300 `21180891c308aa26...`, 400 `60cfdf380636193e...`, 450 `ea37467f542ac9c2...`, 500 `452a36b2e089bc04...`, 512 `4822610baa36f6b9...` (full in JSON). First-compile RSS/wall: 2,014,412,800 B / 2.25 s (300), 2,075,131,904 B / 2.967 s (400), 2,107,850,752 B / 3.317 s (450), 2,141,700,096 B / 3.819 s (500), 2,149,892,096 B / 3.885 s (512); host free 58-63%, swap 1550.06 MB unchanged, load1 3.0-3.8; 36.41 s wall. Negatives 513 and 600: exit 1, no artifact, 32 KB RSS, 27/32 ms. `--preflight-only` passes at 62% free and refuses (exit 2) when forced thresholds are violated.
- **Memory protocol.** Serial, one heavy compile at a time, no background jobs. Host preflight before every heavy compile: `memory_pressure` free% >= 50, swap used <= 2.2 GB, load1 <= 6.0; otherwise refuse and exit 2 without invoking the compiler. One guarded invocation refused at free 49% (no compile); it was resumed only in a free=58% window. Free%/swap/load/RSS/wall are recorded before/after each heavy compile via `themis-run --memory-metric rss --resource-report`; caps 2560 MiB (C0'->C1) and 3072 MiB (C1->probes/C1->C2/C2->C3); stop without retry on SIGKILL/SIGSEGV, watchdog/cap kill, free% < 35, or swap used > 2.4 GB.
- **Guard/fixed point/chain (`run_option_a_s33_guarded.py`, `OPTION-A-S33-GUARDED-RESULTS.json`).** C0'->C1 cap 2560 MiB exit 0, observed peak **2,701,344,768 B / 7.772 s**, free 58->52%, swap 1550.06 MB unchanged, watchdog not triggered; a prior validation build of the same C1 measured **1,847,853,056 B / 8.46 s**. The 2.70 GB peak is ~16.2 MiB above the nominal 2560 MiB cap without a watchdog kill (sampler race, same class as S30's 2.755 GB); flagged near/above-cap per owner directive and no further heavy runs were made after the evidence run. C1->C2 exit 0 **1,222,148,096 B / 3.256 s**, free 52->52%; C2->C3 exit 0 **1,235,189,760 B / 3.256 s**, free 52->52%; swap unchanged, watchdog not triggered. C1 = C2 = C3 = **4,767,744 B**, SHA-256 `0fecf397ca77b943ff9507dd12bdbed8f4428c1ab40d3e9c61e897e28961cc7e`; two independent C0'->C1 builds and the chain's internal C1 match it.
- **Audit.** C1/C2/C3 Tier A0 audit overall ok, 0 source findings, each ok with 0 errors, codesign pass, tamper -9, dylibs [], undefined [], artifact_string_findings [], load commands LC_SEGMENT_64 x3 + LC_BUILD_VERSION + LC_LOAD_DYLINKER + LC_MAIN + LC_CODE_SIGNATURE; 280 geometry `__TEXT` 4,718,592, `__text` 4,589,584, `__LINKEDIT` vmaddr 4,299,685,888 / fileoff 4,718,592 / vmsize=filesize 49,152, 1,152 pages, codeLimit/dataoff 4,718,592, datasize 49,152, own hashes valid.
- **Real chain.** `option-a` with `chain-fixtures-s32.json` and guarded C1/C2/C3 passed as `--c1/--c2/--c3` expected hashes: **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture stage runs, 40 app audits ok, 83 clean-env checks `all_path_isolated: true`, `forbidden_tools_resolvable: false`, 0 errors, hashes match guarded; 34.43 s wall, free 52->52%, swap 1550.06 MB unchanged. The chain internally recompiles C0'->C1/C1->C2/C2->C3 without per-compile caps; outer `/usr/bin/time -l` max RSS across the guarded script was 3,067,166,720 B (attribution to the chain's internal C0'->C1 not captured) - residual S33b item.
- **Other validation.** C0' rebuild `1,362,896 B` SHA-256 `3f0928bd0f045ab5d041e79c01ae893d75bf1c76c2b63aa772b625fca5768f02` (3.34 s, 239 MB RSS). S32 runner **16/16**, S31 runner **34/34** with the new C0': existing pins byte-identical (ret42 `d1ef766a...`, hello_write `0b9da892...`, argv_fs `695a235c...`, text_concat `23c75066...`, call_record_arg `60fc232b...`, string_escapes `948db529...`, backslash_literal `4f4e1685...`, unicode_escapes `feca7e5f...`, args8 `cd2cf1bb...`, args9 `2d8f3d86...`, args12 `55051662...`). Full S2-S8/S11 suite loop deliberately skipped for host safety (last green at S32: 5/17/23/16/18/21/20/14).
- **Pins.** C0' `1,362,896 B` `3f0928bd...`; S `134,789 B / 2,325 lines / 280 functions` `ff81eea0157213be50dea3ca4c9c50c1b0bf7c15df5fb475d334098c04d22771`; C1 = C2 = C3 `4,767,744 B` `0fecf397ca77b943ff9507dd12bdbed8f4428c1ab40d3e9c61e897e28961cc7e`.
- **Remaining / S33b.** 513-900 tier (target ~15 MB at stride 16 KiB with 900 headroom) not implemented; rich `selfhost/compiler.themis` still not compiled; S33's 513+ SIGKILL/SIGSEGV crashes (1.7-2 GB) unresolved (candidates: tier/geometry selection or deep per-line recursion); do not re-probe 513+ until investigated; memory headroom is the gating work before 900 (C0'->C1 near/above 2560 MiB cap, unguarded chain internal compiles, seed page-granular allocator + O(n^2) accumulation, 2 GB bump heap, unreclaimed fallback mmaps, whole target image in memory). R7/R8 pending; `release_evidence` false; candidate/experimental subset only; S28 independent audits remain `7433c64f`/`60f0727a`.

## 36. S33b 513..640 wide tier, 4 GiB 280-tier reserve and root cause (candidate; not release evidence)

- **Scope.** Safe continuation after S33a and the S33 incident. S33b implements **only** the 513..640 wide tier; no 641-900 tier is implemented and no >640 target is compiled or run (the only >640 invocation is the 641-function count-guard negative: exit 1, no artifact, 32,768 B RSS, 0.027 s). S stays at 280 functions; only locals/expressions inside existing functions changed (`g_compile_source` 640 tier; `g_fn_finish` 4 GiB reserve for the 280-tier wide target). The `themis-run` release binary was rebuilt from the checked-in runner source (`17f29734`; `cargo build --release -p themis-runner --bin themis-run`) because the prebuilt binary predated `--memory-preflight` and returned `RES-E-USAGE`; no runner source changed in this slice.
- **Tier/geometry.** `tier640 = widestride and ft.count > 512` uses `maxf` 640 / `hbase` 16 + 640*16384 = 10,485,776 / stride 16 KiB. `emit_image_wide` needed no new constants: `code_size` 10,487,824 -> `__TEXT` 10,616,832, 2,592 pages, CD 83,043, SB 83,063, sig 98,304, target **10,715,136 B**, `__LINKEDIT` vmaddr 4,305,584,128 / fileoff 10,616,832. ADRP +/-4 GiB, BL +/-128 MiB, CBZ +/-1 MiB, frame offsets, pool cap 65,536 and CodeDirectory fields (2,592 slots, codeLimit/dataoff 10,616,832, datasize 98,304) all fit; the only fixed cap between 512 and 640 functions is `maxf`. 640-tier targets pass Tier A0 audit (codesign strict pass, tamper -9, no dylibs/undefined/tool strings, geometry verified, own hashes valid).
- **Stack static check.** Tier A0 targets keep the default 8 MiB main-thread stack (`LC_MAIN` stacksize 0). C1 frame sizes: `g_prescan` 208 B, `g_prescan_line` 288 B, `g_prescan_hdr` 384 B, `g_prescan_add` 512 B, `g_emit_chunk` 1,104 B, `g_emit_balanced` 592 B, `g_emit_fn` 496 B, `g_fn_lines` 1,040 B, `g_hdr` 1,424 B, `g_pages` 256 B, `sha_blocks` 256 B, `sha_block` 288 B, `sha_block_step` 832 B, `zpad` 256 B. `g_prescan` costs ~2,384 B per synthetic function (~1.51 MiB at 640); `g_emit_chunk` scans from line 0 per 16-function leaf (~1,927 lines x 1,104 B = ~2.13 MiB at 640); `g_pages` recurses 2,592 deep x 256 B = ~0.66 MiB; `sha_blocks`/`sha_block` 64 deep; `zpad` 64 deep. Peak target stack at 640 is ~2.2-2.3 MiB, far below 8 MiB (it would approach 8 MiB around 3,500+ functions); the per-line/per-page recursion is scalability debt, not the 513 failure.
- **Root cause (reproduced).** The S33a C1 `ad335ab0...` (2 GiB wide bump reserve) compiling the 513-function probe under the 3072 MiB cap triggered the RSS watchdog: `RES-E-MEMORY-QUOTA`, observed 3,650,371,584 B at 4.047 s, child peak 3,651,125,248 B, signal 15; free 62->62%, swap 1542.06 MB unchanged, load 2.42->2.39 (resource report `tests/selfcontained/OPTION-A-S33B-513-WATCHDOG-RESOURCES.json`). The 512 baseline with the same C1 completed at 2,149,892,096 B = the 2 GiB bump (2,147,483,648 B) + only 2.4 MB fallback. Page hashing allocates `sha_ring` (128 B) + `sha_state` (64 B) records per SHA step, plus `sha_zero_ring` (128 B) and `sha_finish` (64 B) per block, never freed: 4,096 steps x 192 B + 64 x 192 B = 798,720 B plus pad (~12.5 KB) ~ 0.81 MB per 4 KiB page. 2,080 pages ~1.66 GB; 2,592 pages ~2.07 GB. At 513 the 2 GiB bump is exhausted during hashing and the `ablock` fallback mmaps each 192-byte record (one 16 KiB arm64 page becomes resident per touched record), so RSS jumps ~32 KiB per SHA step; the watchdog saw 3.65 GB and killed it. **Fix:** 4 GiB wide bump reserve (`movz x1,#1,lsl#32`, `0xD2C00021`) for the 280-tier wide target (C1/C2/C3, which compiles larger tiers); 512/640-tier targets keep 2 GiB, so S33a's 300..512 pins stay byte-identical. The initw sequence stays 15 instructions (60 B), `b0` unchanged. With the 4 GiB C1, 513 compiled at 2,511,683,584 / 2,629,730,304 B and the suite peaked at 2,692,481,024 B, below 3072 MiB. The fix removes the mmap cliff; it does not reduce the ~0.81 MB/page garbage.
- **S33 evidence reinterpretation.** The S33 WIP was reverted; its `C1 540/550/560 SIGSEGV at 7-31 MB` and `C1 575/600/900 SIGSEGV at 32 KB/24 ms` entries cannot be re-derived. Current S33a count-guard exits occur at 32,768 B / 22-32 ms (the same 32 KB / ~24 ms signature), so some may have been early fail-closed exits; the reproducible 513+ failure with the reconstructed 640 tier is the memory cliff above. No stack/branch/ADRP/codesign-page bug was found at 513..640. The 900 geometry would drive SHA garbage to ~2.95 GB and total allocations to ~3.8-3.9 GB, consistent with the S33 host OOM/SIGKILL at 1.7-2 GB.
- **Probes/negative (`run_option_a_s33b_test.py`, `OPTION-A-S33B-RESULTS.json`) 9/9.** 513/540/560/576/600/640 functions each compiled twice by the guarded C1 under 3072 MiB, through `themis-run --memory-preflight refuse --memory-metric rss --resource-report`; host preflight free >= 55%, swap used <= 2000 MB, load1 <= 4.0, available >= limit + max(512 MiB, limit/4); stop on child signal/watchdog/wrapper exit 73/free < 35/swap > 2400 MB. Each probe is byte-deterministic **10,715,136 B**, passes Tier A0 audit (codesign strict pass, tamper -9, no dylibs/undefined/tool strings, geometry `__TEXT` 10,616,832 / `__text` 10,487,824 / `__LINKEDIT` vmaddr 4,305,584,128 / fileoff 10,616,832 / 98,304 / 2,592 pages / codeLimit=dataoff 10,616,832 / datasize 98,304 / own hashes valid) and runs standalone in a clean env with exit 42 / stdout `s33`. Probe pins: 513 `52d30b731ee15e165241c435865bee38dd7d769a4b36ca2ed954b409c739c9e9`; 540 `4c4575c5197184405ffb43411067af4c95ea2dfa2f8ef44f3298246b5e72bf9c`; 560 `f0583cf1ec3c677f773394b8e2eb2cb8bf68b469f7fadac093928f80b6402cff`; 576 `fe0e28a1de963ffb2d3af3e6b6bb7dd8084d4226d983970365e15824361e780c`; 600 `f29a9a191dc2e3346726f57a10045843e090f7a53fd1f998b8098bf5d48a1fa3`; 640 `b4bbc1fcfe1a371b10be0cfacf32ce9aea62ab72ed5333cd55ab9e1ed39093d0`. First-compile RSS/wall: 2,511,683,584 B / 4.343 s; 2,631,892,992 B / 6.812 s; 2,642,149,376 B / 7.645 s; 2,652,012,544 B / 7.825 s; 2,667,216,896 B / 8.374 s; 2,692,481,024 B / 9.229 s (second-compile RSS 2,629,730,304 / 2,627,469,312 / 2,642,165,760 / 2,652,012,544 / 2,667,200,512 / 2,692,481,024 B). Host free 55-58%, swap 1534.06 MB unchanged, load1 3.1-3.4, available 5.6-5.8 GB; runner 93.57 s. Negative 641: exit 1, no artifact, 32,768 B RSS, 0.027 s.
- **S33a revalidation (`run_option_a_s33_test.py`, `OPTION-A-S33B-S33-REVALIDATION.json`) 8/8.** With the S33b C1 `f1260e4f...`: 300/400/450/500/512 targets are exactly the recorded S33a pins and 8,601,600 B; first-compile RSS 2,014,412,800 / 2,064,973,824 / 2,107,850,752 / 2,141,716,480 / 2,142,437,376 B; walls 2.202 / 2.995 / 3.415 / 3.853 / 3.943 s; audits clean; exit 42 / stdout `s33`; negative 641 exit 1 / no artifact / 32,768 B / 33 ms. Host free 58->58%, swap 1534.06 MB unchanged, load1 3.11, available 5.71 GB; 36.61 s. The S33a historical `OPTION-A-S33-RESULTS.json` is untouched.
- **Guarded fixed point, audit, chain (`run_option_a_s33b_guarded.py`, `OPTION-A-S33B-GUARDED-RESULTS.json`).** C0' rebuilt `d496818b...` (2.89 s, 243 MB RSS); one guarded C0'->C1 at 3072 MiB: exit 0, child peak **2,620,833,792 B / 8.586 s**, free 61->57%, swap 1534.06 MB unchanged, available 5.83->6.18 GB, watchdog not triggered. An earlier pre-fix C0'->C1 at the same cap observed **3,465,592,832 B / 8.13 s** (above the nominal cap, watchdog sampled past it; free 64->60%, swap 1542.06 MB unchanged; `tests/selfcontained/OPTION-A-S33B-C0PREFIX-RESOURCES.json`); the C0' seed's ~38.2 GB stage0 footprint makes its resident peak reclaim-dependent, so 3072 MiB is not a guaranteed bound on C0'->C1; both runs exited 0 and no retry was made. C1->C2 at 3072 MiB: exit 0, **1,235,484,672 B / 3.341 s**, free 57->57%. C2->C3 at 3072 MiB: exit 0, **1,223,540,736 B / 3.403 s**, free 57->57%. Swap 1534.06 MB throughout. C1 = C2 = C3 = **4,767,744 B**, SHA-256 `f1260e4fb8e0abd030dfac6baaadc136b29dbb2542c40b35e6b7a8d128527538`; Tier A0 audits of C1/C2/C3 ok (0 source findings, each ok, 0 errors, codesign pass, tamper -9, dylibs [], undefined [], artifact string findings [], load commands LC_SEGMENT_64 x3 + LC_BUILD_VERSION + LC_LOAD_DYLINKER + LC_MAIN + LC_CODE_SIGNATURE; 280 geometry `__TEXT` 4,718,592 / `__text` 4,589,584 / `__LINKEDIT` vmaddr 4,299,685,888 / fileoff 4,718,592 / 49,152 / 1,152 pages / codeLimit=dataoff 4,718,592 / datasize 49,152). Real `option-a` chain with `chain-fixtures-s32.json`: **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture stage runs, 40 app audits ok, 83 clean-env checks `all_path_isolated: true`, `forbidden_tools_resolvable: false`, 0 errors, hashes match guarded; 42.49 s, free 57->57%, swap unchanged; outer `/usr/bin/time -l` max RSS across the guarded script (incl. the chain's unguarded internal C0'->C1/C1->C2/C2->C3) was 2,895,396,864 B.
- **Other validation.** C0' rebuild `1,362,896 B` `d496818be262b4fe05e821791052455d942243d15046eb903456925b132dd1d1` (2.89 s, 243 MB RSS; same pin rebuilt by the S32/S31 runners). S32 runner **16/16** (9.45 s, 1.57 GB max RSS) and S31 runner **34/34** (8.85 s, 1.25 GB) with the new C0': existing fixture pins byte-identical (ret42 `d1ef766a...`, hello_write `0b9da892...`, argv_fs `695a235c...`, text_concat `23c75066...`, call_record_arg `60fc232b...`, string_escapes `948db529...`, backslash_literal `4f4e1685...`, unicode_escapes `feca7e5f...`, args8 `cd2cf1bb...`, args9 `2d8f3d86...`, args12 `55051662...`). S30 runner was updated for the S33b 4 GiB wide reserve (`HEAP_MOVZ`/`INITW_PREFIX` `0xD2C00021`; the 280-tier wide probe's two heap-size immediates are patched to 16 B as before) and re-ran **13/13** with the new C0' (`OPTION-A-S33B-S30-REVALIDATION.json`): 17.01 s; outer `/usr/bin/time -l` max RSS 3,703,177,216 B across the three unguarded C0' wide-probe compiles; host free 63->59%, swap 1534.06 MB unchanged, load 2.34->2.26. The wide probe base target hashes changed with the 4 GiB reserve (record `6a42c2be...`, byte_text `db3a0f07...`, concat `5a97aef7...`); unpatched exits remain 77/77/2 and patched 16-byte-heap variants 77/77/2 (alloc/concat forced-failure variants exit 1). Historical `OPTION-A-S30-RESULTS.json` was not regenerated. Full S2-S8/S11 suite loop deliberately skipped for host safety (last green at S32: 5/17/23/16/18/21/20/14). Host free >= 55% and swap 1534.06 MB were checked before/after the runners.
- **Pins.** C0' `1,362,896 B` `d496818be262b4fe05e821791052455d942243d15046eb903456925b132dd1d1`; S `135,762 B / 2,338 lines / 280 functions` `fcc619676078cd70e641d4b720511f003c2c578ea6a43f9e49997b1cfcd28199`; C1 = C2 = C3 `4,767,744 B` `f1260e4fb8e0abd030dfac6baaadc136b29dbb2542c40b35e6b7a8d128527538`; 640-tier target `10,715,136 B` (`__TEXT` 10,616,832 / 2,592 pages / CD 83,043 / SB 83,063 / sig 98,304).
- **Remaining / 641-900 plan (not implemented, not probed).** 900 geometry: maxf 900 / hbase 14,745,616 / code_size 14,747,664 -> `__TEXT` 14,876,672 / 3,632 pages / CD 116,323 / SB 116,343 / sig 131,072 / target 15,007,744 B / `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672. SHA record garbage at 3,632 pages ~2.95 GB plus ~0.8-0.9 GB function/image/hash => ~3.8-3.9 GB, above 3072 MiB and at/above the 4 GiB bump. Before any 900 probe: (1) make SHA temporaries allocation-free or reuse scratch ring/state per block, or add stack/scratch allocation; (2) reduce O(n^2)/whole-image-in-memory accumulation and stream or reuse buffers; (3) then choose a larger tested budget (e.g. 4096 MiB) with the same serial preflight/measurement protocol and probe 641/700/800/900 only after those changes; (4) never use C0' (stage0, ~38.2 GB footprint, variable 2.62-3.46 GB RSS at S compile) for 900-function probes. >640 remains fail-closed (641 tested; count arithmetic covers the rest). Rich `selfhost/compiler.themis` still not compiled (858 `fn` declarations > 640; no `themis_main`/export output path; slot limits/unsupported constructs); R7/R8 pending; `release_evidence=false`; candidate/experimental subset only; S28 independent audits remain `7433c64f`/`60f0727a`.

## 37. S34 SHA-256 page-hashing garbage reduction, seed bump allocator and 280/512/640 memory measurement (candidate; not release evidence)

- **Scope.** Memory-only slice after S33b (`c448975a`); no tier, geometry, ABI or diagnostics change; no 641-900 tier and no >640 probe. S stays at **280 functions** (`140,319 B / 2,436 lines`, SHA-256 `67584cda4b91ff8588b26306996a4eb684bbe7b9bb0e7429e0cf65324b5d6968`); only the existing SHA-256 functions/callers in `selfhost/selfcontained/option_a/compiler.themis` and the C0'-only seed allocator in `selfhost/selfcontained/option_a/seed_runtime.s` changed.
- **SHA-256 garbage model.** S33b allocated `sha_ring` (128 B) + `sha_state` (64 B) per step: 65 blocks/page x (64 steps x 192 B + 128 B zero ring + 64 B finish) = **811,200 B/page**. S34's `sha_block_step` runs **8 rounds per call** with a direct sliding-window message schedule computed from the incoming ring, scalar `a..h` state parameters through the 12-parameter ABI (`tp = pos*64 + t`; `text` in x11), fresh per-round locals, one `sha_ring` record per 8-round group and one `sha_state` from `sha_finish` per block: 65 x (8 x 128 + 64) = **70,720 B/page** (11.47x lower; plus one `sha_zero_ring`/`sha_init`/`sha_pad_text` ~2 KB per page). `g_pages` hash-string accumulation is unchanged (O(pages^2): ~107 MB at 640, ~211 MB at 900). SHA-256 output is unchanged, verified by byte-identical target pins below.
- **Seed allocator (C0'->C1 fix).** Old `_themis_rt_alloc` = one 4 KiB `mmap` per allocation (16 KiB arm64 page). C0' compiling S made **2,362,632** allocations requesting **230,962,809 B** (diagnostic counter build; artifact hash identical `ed320c42...`), a **38.8 GB** footprint and a 2.6-3.5 GB resident peak; the S33b C0'->C1 recorded 38,236,040,168 B footprint / 2,620,833,792 B RSS, so the old C0'->C1 peak was the seed's page-granular allocator, not SHA records. New allocator: lazy 4 GiB bump reserve, 16-byte alignment, page-rounded per-allocation `mmap` fallback when exhausted, never-freed/fresh-zeroed semantics unchanged. Pre-fix S34 diagnostics (flagged, not evidence, not retried): clean C0'->C1 3,173,400,576 B / 8.655 s (within cap by 47.8 MB); instrumented 3,478,323,200 B; instrumented C0' compiling a 280-function wide probe **3,532,931,072 B**, **311,705,600 B above the nominal 3072 MiB cap** (watchdog not triggered, exit 0). No run in the S34 evidence set was above its nominal cap.
- **Guarded fixed point, audit, chain (`tests/selfcontained/run_option_a_s34_guarded.py`, `OPTION-A-S34-GUARDED-RESULTS.json`).** C0' rebuilt `1,412,512 B` `4db9c7eef748f2e1ea1e9428af23e7283c7da86a2bb6550ef956f1ff9f55cf62` (2.81 s / 243 MB). C0'->C1 at 3072 MiB: exit 0, child peak **254,328,832 B / 4.010 s** (footprint 253,100,512 B), free 62->62%, swap 1526.06 MB unchanged, available 6,171,541,504->6,201,491,456 B, watchdog not triggered (S33b: 2,620,833,792 B / 8.586 s; 10.30x lower RSS, 2.14x faster). Tier A0 audit of C1/C2/C3 ok (0 source findings, codesign strict pass, tamper -9, no dylibs/undefined/artifact tool strings, 280-tier geometry `__TEXT` 4,718,592 / `__text` 4,589,584 / `__LINKEDIT` vmaddr 4,299,685,888 / fileoff 4,718,592 / 49,152, 1,152 pages, codeLimit=dataoff 4,718,592, datasize 49,152, own hashes valid, 7 load commands). C1->C2 at 3072 MiB: exit 0, **359,038,976 B / 3.105 s**, free 62->62% (S33b 1,235,484,672 B / 3.341 s). C2->C3 at 3072 MiB: exit 0, **359,186,432 B / 3.133 s**, free 62->62% (S33b 1,223,540,736 B / 3.403 s). C1 = C2 = C3 = **4,767,744 B**, SHA-256 `ed320c425e4b88449783354825742482f2db1b39d56186cff900c824da76e38e` (fixed point). Real `option-a` chain with `chain-fixtures-s32.json`: **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture stage runs, 40 app audits, 83 clean-env checks `all_path_isolated: true`, `forbidden_tools_resolvable: false`, hashes match guarded C1/C2/C3, **34.04 s**, free 62->62%, swap unchanged. A standalone chain run under `/usr/bin/time -l` (same guarded artifacts) took **25.27 s**, outer max RSS **385,794,048 B** (S33b outer max RSS 2,895,396,864 B / 42.49 s).
- **Probes (`tests/selfcontained/run_option_a_s34_test.py`, `OPTION-A-S34-RESULTS.json`) 6/6.** 280/512/640 functions, each compiled twice by the guarded C1 under `themis-run --memory-preflight refuse --memory-metric rss --memory-limit 3072MiB` with host preflight free >= 55%, swap <= 2000 MB, load1 <= 4, available >= limit + max(512 MiB, limit/4); stop rules as S33b. 280: target **4,767,744 B**, pin `a2c4f0b30948685511d9b75e710af5e9bf07f962b78e61d3c518e1788333dc2a` (new 280-tier probe), RSS 303,448,064 / 276,807,680 B, wall 1.306 / 1.286 s. 512: target **8,601,600 B**, pin `4822610b...` (S33a pin unchanged), RSS 531,742,720 / 609,943,552 B, wall 3.479 / 3.391 s (S33b 2,142,437,376 B / 3.943 s; 3.54x lower RSS). 640: target **10,715,136 B**, pin `b4bbc1fc...` (S33b pin unchanged), RSS 761,004,032 / 773,455,872 B, wall 8.625 / 8.637 s (S33b 2,692,481,024 B / 9.229 s; 3.54x lower RSS). All deterministic, Tier A0 audit clean (codesign strict pass, tamper -9, no dylibs/undefined/string findings, expected geometry), clean-env exit 42 / stdout `s33`. Negative 641: exit 1, no artifact, 32,768 B RSS, 0.024 s. Host before/after suite: free 62->62%, swap 1526.06 MB unchanged, load 3.70->3.14.
- **Existing pins/codegen unchanged.** S32 runner **16/16** (7.52 s; outer max RSS 243,744,768 B = stage0 C0' build; fixture compiles <= 20 MB vs 1.57 GB before): ret42 `d1ef766a...`, hello_write `0b9da892...`, argv_fs `695a235c...`, text_concat `23c75066...`, call_record_arg `60fc232b...`, string_escapes `948db529...`, backslash_literal `4f4e1685...`, unicode_escapes `feca7e5f...`, args8 `cd2cf1bb...`, args9 `2d8f3d86...`, args12 `55051662...`. S31 runner **34/34** (6.77 s; 243,548,160 B), including `big_fn`/`many_fns`. S33a revalidation (`run_option_a_s33_test.py --compiler C1 --results-file OPTION-A-S34-S33-REVALIDATION.json`) **8/8**: 300/400/450/500/512 targets exactly `21180891...`/`60cfdf38...`/`ea37467f...`/`452a36b2...`/`4822610b...`, 8,601,600 B, RSS 448,036,864 / 535,183,360 / 535,625,728 / 558,563,328 / 535,609,344 B, walls 1.896 / 2.589 / 3.012 / 3.436 / 3.469 s, negative 641 exit 1 / no artifact; host free 61->62%, swap unchanged. S33b revalidation (`run_option_a_s33b_test.py --compiler C1 --results-file OPTION-A-S34-S33B-REVALIDATION.json`) **9/9**: 513/540/560/576/600/640 targets exactly `52d30b73...`/`4c4575c5...`/`f0583cf1...`/`fe0e28a1...`/`f29a9a19...`/`b4bbc1fc...`, 10,715,136 B, RSS 710,721,536 / 690,995,200 / 713,441,280 / 693,534,720 / 721,469,440 / 773,472,256 B, walls 3.812 / 6.234 / 6.953 / 7.323 / 7.866 / 8.862 s, negative 641 exit 1 / no artifact; host free 61->62%, swap unchanged. S30 was not re-run: S34 does not touch `g_fn_finish` or the 4 GiB 280-tier reserve, so the S33b S30 wide-probe pins (`6a42c2be...`/`db3a0f07...`/`5a97aef7...`) are unchanged. Full S2-S8/S11 loop intentionally skipped for host safety (last green at S32: 5/17/23/16/18/21/20/14). New results JSONs use `./`-relative recorded paths and ASCII only; the S33/S33b runners now normalize paths on write and the S33b runner asserts the recorded probe pins.
- **641-900 plan (not implemented, not probed).** 900 geometry unchanged: `maxf` 900 / `hbase` 14,745,616 / `code_size` 14,747,664 -> `__TEXT` 14,876,672 / 3,632 pages / CD 116,323 / SB 116,343 / sig 131,072 / target **15,007,744 B** / `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672. After S34 the 900 compile is estimated at **~1.0-1.25 GB** (SHA records ~257 MB, `g_pages` hash concat ~211 MB, codegen/emission ~0.6-0.7 GB extrapolated from 640's ~465 MB; measured anchors 280 -> 275 MB, 512 -> 605 MB, 640 -> 760 MB), which fits a 2 GiB bump reserve and a 2048 MiB tested cap; C0'->C1 stays ~0.26 GB and C0' never compiles 900 probes, so **no watchdog-ceiling change is needed**. Next slice: implement `tier900` with fail-closed >900 (boundary negative 901), probe 641/700/800/900 twice by C1 under `themis-run --memory-preflight refuse --memory-metric rss --memory-limit 2048MiB` (or 3072 MiB) with the same host preflight/stop rules, Tier A0 audits and clean-env runs; if 900 approaches 3072 MiB, reduce `g_pages` O(n^2) hash accumulation and whole-image copies before any watchdog/policy change. >640 remains fail-closed (641 tested; count arithmetic covers the rest). Rich `selfhost/compiler.themis` still not compiled (858 `fn` > 640); R7/R8 pending; `release_evidence=false`; candidate/experimental subset only; S28 audits remain `7433c64f`/`60f0727a`; no 0.9.0 release docs rewritten.

## 38. S35 641..900 wide tier, g_find_text stack fix, probes and memory measurement (candidate; not release evidence)

- **Scope.** Safe continuation after S34 (`a2f100a2`). S35 implements the **641..900 function wide tier** for the rich `selfhost/compiler.themis` scale (860 `fn` declarations) and fixes the pure-recursion `g_find_text` scan that the larger record-less probes exposed. S stays at **280 functions**; only locals in the existing `g_compile_source` and the existing `g_find_text` changed; no new function, ABI, geometry constant, reserve change or language change. S is `141,966 B / 2,448 lines / 280 functions`, SHA-256 `bc5f61b65d459b51e69ca7a3eafbaf8de5f2d9d5350a5912a42e213337a30a9b`.
- **Tier/geometry.** `g_compile_source` adds `tier900 = widestride and ft.count > 640`: 641..900 wide sources use `maxf` 900, `hbase` 16 + 900*16384 = 14,745,616, stride 16 KiB; >900 fails `ft.count le maxf` before codegen (exit 1, no artifact; negative 901: 32,768 B RSS, 0.023-0.031 s). `emit_image_wide` derives everything from `code_size` 14,745,616 + 2,048 = 14,747,664: `__TEXT` 14,876,672 / 3,632 pages / CD 116,323 / SB 116,343 / sig 131,072 / `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672 / vmsize=filesize 131,072 / `__text` 14,747,664 / target **15,007,744 B**. `g_fn_finish` reserve assignment unchanged: 4 GiB only for helper 4,587,536 (280-tier C1/C2/C3); 512/640/900-tier targets keep 2 GiB. `<=640` targets/pins byte-identical.
- **`g_find_text` stack fix and the 700 crash (revision 2 of the S35 source).** The first S35 attempt (tier only; S `140,741 B` `7a2a3a3a...`, C0' `91cd22a2...`, C1 `1814bfd8...`) compiled the 641 probe at 15,007,744 B / pin `88b71f8b...` / 982,122,496 B / 8.997 s, then the 700 probe (37,689 B source) crashed: child signal 11 (SIGSEGV), 21.5 ms, sampled RSS 32,768 B, no artifact, watchdog not triggered; stopped without retry. The macOS crash report `C1.macho-2027-01-02-190111.ips` shows EXC_BAD_ACCESS / KERN_PROTECTION_FAILURE at a stack address ("Could not determine thread index for stack guard region") - a stack guard page hit - with frames `g_eq_range` (C1 file offset 1,049,632, fid 64) <- `g_find_text` (1,066,260 / 1,066,336, fid 65, repeated) <- `g_compile_source` (fid 274) <- `driver_main` (fid 278) <- `themis_main` (fid 279) <- startup. Root cause: `g_compile_source`'s `hasrec` calls `g_find_text(src, "record ", 0)` over the whole source when no record declaration exists (the synthetic probes have none); `g_find_text` recursed one byte position per call at ~224 B/frame, so 641's 34,562 B (~34.6K frames, ~7.7 MB) fit the 8 MiB main-thread stack and 700's 37,689 B (~37.7K frames, ~8.4 MB) crossed it. This is a pre-existing recursive-scanner limit, not the 900-tier selection and not memory pressure. Fix: `g_find_text` tests 8 starting positions per call then recurses at `i add 8` (same result: first match >= i, or -1 when i+m > n; ~6.2K frames / ~1.6 MB for a 49.6 KB 900-function probe). No other full-source recursive scan is on the probe path (`g_line_end` scans only the first line in `g_compile_source`; `g_scan_chunks` is 256-byte chunked; `g_scan_tables`/`g_prescan` recurse per line, 2,707 lines at 900 functions vs S's 2,448; `g_find_last` matches unique lookup keys). The fixed C1 reproduces 641's `88b71f8b...` pin byte-identically (output-preserving fix). New pins: S `bc5f61b6...`; C0' `1,429,024 B` `67fe8fc7...`; C1 = C2 = C3 `4,767,744 B` `9986f240...`.
- **Guarded fixed point, audit, chain (`tests/selfcontained/run_option_a_s35_guarded.py`, `OPTION-A-S35-GUARDED-RESULTS.json`).** C0' rebuilt `1,429,024 B` `67fe8fc75615732668515a2a1684076d7a713843243a1651dff29fd2a3a1c93f`. C0'->C1 at 3072 MiB: exit 0, child peak **259,391,488 B / 3.715 s** (footprint 258,146,784 B; S34 254,328,832 B / 4.010 s), free 65->65%, swap 1510.06 MB unchanged, watchdog not triggered. Tier A0 audit of C1/C2/C3 ok (0 source findings, codesign strict pass, tamper -9, no dylibs/undefined/artifact tool strings, 7 load commands; 280-tier geometry `__TEXT` 4,718,592 / `__text` 4,589,584 / `__LINKEDIT` vmaddr 4,299,685,888 / fileoff 4,718,592 / 49,152 / 1,152 pages / codeLimit=dataoff 4,718,592 / datasize 49,152 / own hashes valid). C1->C2 at 3072 MiB: exit 0, **358,531,072 B / 2.537 s**, free 65->65%. C2->C3 at 3072 MiB: exit 0, **385,679,360 B / 2.612 s**, free 65->65%. C1 = C2 = C3 = **4,767,744 B** `9986f240e47788b4c135dddadf693c27f0f130c0e1a9a25588dffd1b282c4a8f` (fixed point). Real `option-a` chain with `chain-fixtures-s32.json`: **RESULT: PASS**, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, 40 fixture stage runs, 40 app audits ok, 83 clean-env checks `all_path_isolated: true`, `forbidden_tools_resolvable: false`, 0 errors, hashes match guarded C1/C2/C3, **25.84 s**, free 65->65%, swap unchanged. The chain runs its own C0'->C1/C1->C2/C2->C3 internally without per-compile caps; it was preflighted and measured around the whole run. The guarded JSON records `expected_c1: null` and `c1_pin_recorded_from_this_run: true` because the pin was first measured by that run; `--verify-results` re-checks the recorded JSON against the pins now baked into the runner (pass: schema, source, C0', C1, fixed point, Tier A0, chain, ok).
- **Probes and memory protocol (`tests/selfcontained/run_option_a_s35_test.py`, `OPTION-A-S35-RESULTS.json`, `OPTION-A-S35-PIN-DISCOVERY.json`) 8/8.** 641/700/800/860/900 functions, each compiled twice by C1 under `themis-run --memory-preflight refuse --memory-metric rss --memory-limit 2048MiB --resource-report`; host preflight before every compile: free >= 55%, swap <= 2000 MB, load1 <= 4.0, available >= limit + max(512 MiB, limit/4); stop without retry on a child signal, watchdog/cap trigger, wrapper exit 73, free < 35% or swap > 2400 MB. Never C0' for >640 probes. All five are deterministic **15,007,744 B**, Tier A0 audit clean (codesign strict pass, tamper -9, no dylibs/undefined/artifact tool strings, 0 source findings, geometry `__TEXT`/`__text` 14,876,672 / 14,747,664, 3,632 pages, `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672 / 131,072, codeLimit=dataoff 14,876,672, datasize 131,072, own hashes valid, 7 load commands) and run standalone from a clean env with exit 42 / stdout `s33`. Pins and first/second RSS/wall: 641 `88b71f8b25ee89ed32a35badc5bf1069c4a767ac51df898295f2fd1a1323e84c`, 1,001,488,384 / 991,641,600 B, 7.278 / 7.400 s (pin also produced by the pre-fix C1); 700 `81cdd8937e4175cd6989a3e59d6c6c73a0ee6996d8645ac706e4cfaa470ab550`, 1,008,517,120 / 1,038,385,152 B, 8.588 / 8.834 s; 800 `efa176fb15ff9c90f8baa41944d08d441bb7a94b37acf1bfa3bfbf80c0932d2e`, 1,102,856,192 / 1,106,018,304 B, 10.895 / 10.753 s; 860 `39f5c580c203b9d461b09c2fdc9d365eef28b5ba31b212e06d4283aa4ceed0d4`, 1,142,325,248 / 1,147,944,960 B, 12.023 / 12.184 s; 900 `6a1383ed19b866c7c6c5b2e753e970c007f1031be4d902492d2af1bb0f5eb170`, 1,142,833,152 / 1,176,354,816 B, 13.119 / 13.002 s. The peak probe RSS **1,176,354,816 B** is **53.22% of the 2048 MiB cap** (~0.85 GB headroom) and below the 2 GiB wide reserve of a 641..900 target; it matches S34's ~1.0-1.25 GB estimate (SHA records 256,855,040 B + `g_pages` concatenation 211,120,896 B + codegen/emission ~0.6-0.7 GB), so no watchdog-ceiling/host-policy change and no `g_pages`/`emit_image_wide` reduction was needed. Host before/after the suite: free 65->65%, swap 1510.06 MB unchanged, load 2.44->3.03; during discovery/probes free 64-65%, load1 2.4-3.6. Negative 901: exit 1, no artifact, 32,768 B RSS, 0.031 s. Pin discovery (`--discover-pins`, one guarded compile per probe, not evidence) recorded the pins from C1 `9986f240...`; the evidence run asserted them. The pre-fix discovery with C1 `1814bfd8...` recorded only 641 (`88b71f8b...`, 982,122,496 B, 8.997 s) and the 700 SIGSEGV; it is superseded and recorded under `pre_fix_diagnostics` in the guarded JSON.
- **Revalidation with the S35 C1/C0' (existing pins/targets byte-identical; each runner's fail-closed negative is now 901).** `run_option_a_s32_test.py` **16/16** (`OPTION-A-S35-S32-REVALIDATION.json`); `run_option_a_s31_test.py` **34/34** (`OPTION-A-S35-S31-REVALIDATION.json`, includes `big_fn`/`many_fns`); S33 runner **8/8** (`OPTION-A-S35-S33-REVALIDATION.json`): 300/400/450/500/512 pins `21180891...`/`60cfdf38...`/`ea37467f...`/`452a36b2...`/`4822610b...`, 8,601,600 B, RSS 397,656,064 / 502,874,112 / 524,238,848 / 599,851,008 / 596,459,520 B, walls 1.627 / 2.246 / 2.555 / 2.953 / 2.985 s; S33b runner **9/9** (`OPTION-A-S35-S33B-REVALIDATION.json`): 513/540/560/576/600/640 pins `52d30b73...`/`4c4575c5...`/`f0583cf1...`/`fe0e28a1...`/`f29a9a19...`/`b4bbc1fc...`, 10,715,136 B, RSS 682,754,048 / 693,420,032 / 721,010,688 / 690,077,696 / 745,914,368 / 729,006,080 B, walls 3.300 / 5.257 / 5.684 / 5.950 / 6.305 / 7.106 s; S34 runner **6/6** (`OPTION-A-S35-S34-REVALIDATION.json`): 280/512/640 pins `a2c4f0b3...`/`4822610b...`/`b4bbc1fc...`, 4,767,744 / 8,601,600 / 10,715,136 B, RSS 275,087,360 / 570,621,952 / 729,088,000 B, walls 1.187 / 2.974 / 7.026 s. Every positive audit is clean and runs exit 42 / stdout `s33`; negative 901 in each runner exits 1 with no artifact at 32,768 B RSS / 23-31 ms. S32/S31 rebuilt C0' `67fe8fc7...` and recorded source `bc5f61b6...`. The S33/S33b/S34 runners' boundary negative moved from 641 to 901 because S35 implements 641..900 (their positive probe lists and pins are unchanged; 641 is now a positive 900-tier probe in the S35 runner; the S33/S33b/S34 runner docstrings/slice/notes were updated accordingly). Full S2-S8/S11 loop deliberately skipped for host safety (last green at S32: 5/17/23/16/18/21/20/14). The S30 runner was not re-run: S35 does not touch `g_fn_finish` or the 4 GiB 280-tier reserve, so S30 wide-probe pins (`6a42c2be...`/`db3a0f07...`/`5a97aef7...`) are unchanged.
- **Rich `selfhost/compiler.themis` status (still NOT compiled).** Rich source is `404,716 B / 6,242 lines / 860 fn declarations` (SHA-256 in `OPTION-A-S35-RESULTS.json` under `pins.rich_compiler_source`); the 860 probe has the same declaration count. With the 641..900 tier the compiler is now **scale-capable to 900 functions** (860 probe: 15,007,744 B, 1,142-1,148 MB compile RSS), but the rich compiler is still not compiled. Remaining blockers, in order: (1) no `themis_main` entry/export ABI - the rich module exports `check_program(source, allocator) -> Text` and `compile_program(source, allocator, out_rel, out_decl, out_func, out_checks, out_span) -> Text`, not the Option A `themis_main() -> Int` entry; (2) its output sinks are `rt_output_append_raw` stubs (five out-handles) with no Option A runtime implementation; (3) some rich functions may exceed the 16 KiB per-function wide slot (`g_fn_finish` fails a function whose code + prologue exceeds `stride`; the synthetic probes have small functions); (4) unsupported constructs and limit checks in the Option A subset parser/emitter; (5) `g_emit_chunk` rescans from line 0 per 16-function leaf and the per-line/per-page recursion is scalability debt (fine at 900 synthetics, worse at 6,242 rich lines). Next slices: entry/export ABI + output sink, then a guarded compile attempt of the rich compiler.
- **Pins.** S `141,966 B / 2,448 lines / 280 functions` `bc5f61b65d459b51e69ca7a3eafbaf8de5f2d9d5350a5912a42e213337a30a9b`; C0' `1,429,024 B` `67fe8fc75615732668515a2a1684076d7a713843243a1651dff29fd2a3a1c93f`; C1 = C2 = C3 `4,767,744 B` `9986f240e47788b4c135dddadf693c27f0f130c0e1a9a25588dffd1b282c4a8f`; 900-tier probe target `15,007,744 B`; 900-tier geometry `__TEXT` 14,876,672 / 3,632 pages / CD 116,323 / SB 116,343 / sig 131,072 / `__text` 14,747,664 / `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672.
- **Remaining.** Rich `selfhost/compiler.themis` not compiled (extensions above); R7/R8 pending; `release_evidence=false`; candidate/experimental subset only; S28 independent audits remain `7433c64f`/`60f0727a`; no 0.9.0 release docs or `docs/design/option-a-full-compiler-gap.md` rewritten. All recorded paths in the new results JSONs are `./`-relative and ASCII-only.

## 39. S36 first rich compiler compile, generic stack fixes, audit and smoke (candidate; not release evidence)

- **Scope.** Safe continuation after S35 (`31c22438`). S36's goal was the first guarded compile attempt of the rich `selfhost/compiler.themis` with Option A C1; it achieved a clean compile and honest smoke evidence while keeping S at **280 functions** (existing bodies only; no new function, tier, ABI or language change). S is `142,676 B / 2,461 lines / 280 functions`, SHA-256 `872578d4b54e40c48762ce70e217f906b542af4b16ccab6239ba74066c9bcb6e`; C0' is `1,429,024 B`, SHA-256 `f7f8eb23944d6679fa4e106943deb85ed06e3485ecf9cbfe902d5e065ef5149a`; C1 = C2 = C3 = **4,767,744 B**, SHA-256 `047d5ee5eb3fa736f88f253b0b5cd4178ccce2903262bbffd65f43e8fd800a02`.
- **Assembler (`scripts/build_rich_option_a.py`).** Reads the unmodified rich `selfhost/compiler.themis` (read-only; `404,716 B / 6,242 lines / 860 declarations` = 858 `fn` + 2 `export version 1 fn`, SHA-256 `145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`) and inserts the generated `themis_main` wrapper immediately before the final module `end`. Assembled: `406,594 B / 6,277 lines / 864 declarations`, SHA-256 `eb2f8f32ffc6fd30b9adf31087171416d4661bc08e5695e2fc2a3060c53498e7`; wrapper 4 functions / 1,878 B (`s36_pow2_step`, `s36_pow2_text`, `s36_text_from`, `themis_main`); references rt_argc 1 / rt_argv_into 4 / rt_read_file 1 / rt_write_file 1 so `ext=true`; calls `check_program(input, heap)` and writes the returned JSON through `rt_write_file`; does not call `compile_program` (rich `rt_output_*` sinks are `ret 0` stubs). Default output is outside the repository; no generated large source is committed. Rich source and `selfhost/src` fragments are unmodified.
- **First guarded attempt and exact failure.** S35 C1 (`9986f240...`) compiling the assembled source through `themis-run --memory-preflight refuse --memory-metric rss --memory-limit 3072MiB --resource-report`: exit status 139, `RES-E-APP-SIGNAL: application terminated by signal 11 (SIGSEGV)`, child signal 11, **1.092 s**, peak RSS **67,764,224 B**, no artifact, no compiler stderr/stdout, stop_reason `child signal 11`, no retry; host free 66->66%, swap 1494.06 MB unchanged, load1 2.66. (A preceding 126 exit was only a non-executable C1 copy; chmod 755 fixed it and it is not a compile result.) Isolation A: two identical 400,836 B / 413-line probes with `rt_*` at the top vs the end - top compiled (1,064,960 B, 0.252 s, 40,796,160 B RSS), end SIGSEGV (0.074 s, 4,587,520 B); the S35 8-position `g_find_text` needs ~50.8K frames (~13 MB) for the 406 KB end scan in the 8 MiB stack. Isolation B: an instrumented diagnostic copy of S (C0'-diag/C1-diag only under a scratch dir, not committed) wrote phase/function/skip markers through `rt_write_file`; with `rt_*` at the top it passed the flags (`P6-ext`), completed leaf [0,13) (`done_fn c3`, no `g_fn_finish` overflow) and then crashed while the same leaf's `g_emit_chunk` skipped the remaining 6,277-line source: `skip_hdr.txt` = `ck_atom_callword` (rich line 4,609), `skip_entry.txt` = `ck_atom_panic10465` (previous header, fid 654), leaf `0-13`; the old walk reached ~4,644 skipped lines at ~1.6 KB/frame plus nested `g_lookup`/`g_find_text` over the 17,285 B function table (~2,160 frames).
- **Generic fixes (output-preserving).** (1) `g_find_line (t, lit, pos, allocator heap) -> Int` replaces the dead `sha_next_w`: it walks lines with `g_next_line`, runs the unchanged 8-position `g_find_text` per line, and returns the absolute index of the first match or -1; `g_compile_source`'s `hasrt`, `hasrec`, `ext` use it. Equivalent for the newline-free patterns used; depth = line count (~6,300 x ~250 B). (2) `g_emit_next_hdr (src, pos, allocator heap) -> g_line` replaces the dead `g_emit_fn_at`: it advances over non-header lines to the next header/EOF; `g_emit_chunk` calls it instead of `g_next_line` and recurses once per header (at most 900) with the same headers in the same order and the same `acc` concatenation, so existing targets are byte-identical. Dead `g_emit_functions`/`g_emit_fn_line` bodies are now trivial stubs. `g_find_text` itself, tiers/geometry, `g_fn_finish` reserve, 12-register ABI and `g_decode` are unchanged. Residual debt: `g_scan_tables_line`/`g_prescan_line` survive ~7,500 lines (7,513 comment lines compile; 8,013 SIGSEGV at 0.027 s / 32 KB before codegen).
- **Rich compile (`tests/selfcontained/run_option_a_s36_guarded.py`, `OPTION-A-S36-GUARDED-RESULTS.json`).** The runner rebuilds C0', builds C1 = C2 = C3, audits all three, runs the real `option-a` chain candidate with the new expected hashes, assembles the rich source, compiles it with C1 at 3072 MiB, audits the rich target with 900-tier geometry, smoke-tests it in a clean env, and writes/verifies the JSON (`--verify-results` PASS: 12 checks). Result: **PASS**, exit 0, child exit 0, **25.907 s**, peak RSS **1,351,106,560 B** (footprint 1,291,764,936 B), host free 65->65%, swap 1494.06 MB unchanged, load1 3.21->3.19, available 6.33->6.40 GB, watchdog not triggered. Target **15,007,744 B**, SHA-256 `067db3191c81178870aa1eec8db3c165bdd0a6f3bbe8701c13d73aaed5f797c7` - the 641..900 tier geometry. Same bytes in three runs: 25.387 s / 1,306,165,248 B (candidate C1), 24.835 s / 1,351,106,560 B (real C1), 25.907 s / 1,351,106,560 B (guarded). No function exceeded the 16 KiB per-function stride (none failed `g_fn_finish`); the gap note's ~6.5x code-size estimate was pessimistic.
- **Tier A0 audit of the rich target.** `audit-selfcontained.py audit --tamper-exec --scan-source selfhost/selfcontained/option_a --json --artifact <rich-target>`: audit exit 0, overall ok, 0 source-scan findings, codesign strict **pass**, tamper-exec **-9**, `dylibs=[]`, `undefined_symbols=[]`, `artifact_string_findings=[]`, errors `[]`, 7 expected load commands; 900-tier geometry exact: `__TEXT` vmsize=filesize 14,876,672, `__text` 14,747,664, 3,632 code slots, codeLimit=dataoff 14,876,672, datasize 131,072, `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672 / vmsize=filesize 131,072, own hashes valid.
- **Smoke (clean env, themis-run 2048 MiB).** Valid 73 B module: exit 0, child exit 0, 0.131 s, peak RSS 720,896 B, writes exactly 73 B `{"diagnostic_codes":[],"diagnostics":[],"ok":true,"schema_version":"1.2"}` (SHA-256 `586b38dc2fc0...`). Type-error module (`ret "not an int"` in an `Int` function): exit 0, 0.028 s, 32,768 B, writes 548 B parsed JSON with `ok:false`, `diagnostic_codes:["TYP-RETURN-MISMATCH"]`, one diagnostic (`line 3:9: TYP-RETURN-MISMATCH: expected Int, found Text`, span start_byte 103 / end_byte 115, schema 1.2; SHA-256 `c9f23997a55a...`). CLI negatives: no args -> exit 1; missing input -> exit 1 and no output file. This is a real `check_program` smoke (argv, source read into the 1 MiB buffer, rich R6.6 checker, allocation, `rt_write_file`); TIR production is not exercised or claimed.
- **Fixed point, chain, revalidation.** C1 = C2 = C3 `047d5ee5...`; Tier A0 audits of C1/C2/C3 ok (0 source findings, 280-tier geometry). C0'->C1 258,146,304-261,193,728 B / 3.74-3.78 s; C1->C2 345,866,240-349,306,880 B / 2.68-2.686 s; C2->C3 346,456,064-374,685,696 B / 2.69-2.73 s. Real `option-a` chain with `chain-fixtures-s32.json`: **PASS**, `option-a-candidate-chain` (mock=False, release_evidence=False), 40 fixture stage runs, 40 app audits, 83 clean-env checks `all_path_isolated`, hashes match guarded C1/C2/C3, 24.64-26.66 s, free 65->65/64%, swap unchanged. Revalidation with the S36 C1/C0' (`OPTION-A-S36-REVALIDATION.json`, non-guarded runners): `run_option_a_s31_test.py` **34/34**, `run_option_a_s32_test.py` **16/16**, `run_option_a_s33_test.py` **8/8** (300..512 pins `21180891`/`60cfdf38`/`ea37467f`/`452a36b2`/`4822610b`, targets 8,601,600 B), `run_option_a_s33b_test.py` **9/9** (513..640 pins `52d30b73`/`4c4575c5`/`f0583cf1`/`fe0e28a1`/`f29a9a19`/`b4bbc1fc`, targets 10,715,136 B), `run_option_a_s34_test.py` **6/6** (280/512/640 pins `a2c4f0b3`/`4822610b`/`b4bbc1fc`), `run_option_a_s35_test.py` **8/8** (641/700/800/860/900 pins `88b71f8b`/`81cdd893`/`efa176fb`/`39f5c580`/`6a1383ed`, each compiled twice, all 15,007,744 B, first/second RSS 982,761,472/987,234,304, 1,022,853,120/1,022,853,120, 1,053,343,744/1,040,285,696, 1,103,233,024/1,105,838,080, 1,156,415,488/1,156,415,488 B). Every negative is 901 -> exit 1, no artifact, 32,768 B RSS. All existing target pins are byte-identical; S31/S32 rebuilt C0' `f7f8eb23...`. The S35 guarded runner's baked pins hash the S35 source/C0'/C1 and remain historical for that slice.
- **Generic-fix test runner (`tests/selfcontained/run_option_a_s36_test.py`, `OPTION-A-S36-GENERIC-FIX-RESULTS.json`) PASS.** Static pins/markers/assembler plus three probes under 2048 MiB: `scan_end` (400,836 B / 413 lines, `rt_*` only at the end) twice -> 1,064,960 B, SHA-256 `d36099eb200ef13101b2fcc4f4e422f588eda2043860d97aaeaf2fd81f07162d`, 35,340,288/37,535,744 B RSS, 0.273/0.283 s; `lines_end` (43,836 B / 6,213 lines, `rt_*` only at the end) -> same pin `d36099eb...`, 45,744,128 B, 0.164 s; `scan_top` (control, `rt_*` at top) -> `da44691f7e3ed67b786b49d14dcb5742bba0bc30315010092b79bc0f5f250f31`, 33,964,032 B, 0.212 s. Generated probe sources are not committed.
- **Remaining / not claimed.** (1) Rich `rt_output_open_path_raw`/`rt_output_append_raw`/`rt_output_close_raw` (rich lines 93-101) are local `ret 0` stubs under Option A, so `compile_program` writes no TIR; TIR production and TIR equivalence are not claimed. (2) Real four-stream output contract/CLI (rel/decl/func/checks/span handles, concatenation, open/close, rename) and a rich-compiler CLI. (3) Export table/dispatch ABI (`themis_main` is a generated wrapper; `check_program`/`compile_program` are ordinary internal functions). (4) Option A is still an A-0-subset compiler, not full V1; imports/real modules/stdlib and unsupported constructs remain. (5) No self-contained TIR-to-native backend (the rich compiler emits canonical TIR; stage0/LLVM builds it; R9 TIR-mode backend remains a limited prototype). (6) R7/R8 pending; S28 audits remain `7433c64f`/`60f0727a`; no `release_evidence` claim; no 0.9.0 release docs or `docs/design/option-a-full-compiler-gap.md` rewritten. Guard rails unchanged from S35 (free >= 55%, swap <= 2000 MB, load1 <= 4, available >= limit + max(512 MiB, limit/4); stop on child signal, watchdog/cap, wrapper refusal, free < 35% or swap > 2400 MB). All new results JSONs are ASCII-only with `./`-relative paths.


## 39. S36 first rich compile and S37 self-contained rt_output_* runtime sinks + rich compile_program TIR path (candidate; not release evidence)

- **S36 context (first rich compile; full record in `selfhost/selfcontained/OPTION-A.md` section 40 and `OPTION-A-S36-GUARDED-RESULTS.json`).** S36 compiled the unmodified rich `selfhost/compiler.themis` (`404,716 B / 6,242 lines / 860 declarations`, sha `145363b0...`) for the first time with Option A C1 `047d5ee5...` after two generic stack fixes (line-based whole-source flags via `g_find_line`; per-header skip walk via `g_emit_next_hdr`): assembled source `406,594 B / 864 declarations` sha `eb2f8f32...`, rich target `15,007,744 B` sha `067db319...`, 25.907 s / 1,351,106,560 B, Tier A0 clean, `check_program` smoke 73 B ok JSON + 548 B TYP-RETURN-MISMATCH. `compile_program` was not functional because the rich `rt_output_*` sinks were local `ret 0` stubs.
- **S37 scope.** Safe continuation after S36 (`d325eeca`). S stays at 280 functions (existing bodies only; no new function, tier, ABI or language change): `148,409 B / 2,490 lines / 280 functions`, sha `b066b0bd3214d41c75a01228a0e490b0c326f59b12b4744b503cd32c97e22240`; C0' `1,462,048 B` sha `441914a6...`; C1 = C2 = C3 `4,767,744 B` sha `06ebd221...`. S37 implements self-contained target runtime sinks and routes G calls to them, and extends the generated rich wrapper/CLI to call `compile_program` with four stream handles, concatenate canonical TIR and clean up temp files.
- **Runtime sinks (target side).** `rt_output_open_path_raw(path: Text) -> Int` (open WONLY|CREAT|TRUNC 0644; fd >= 0 or -1), `rt_output_append_raw(handle: Int, data: Text) -> Int` (write-all partial-write loop; 0 success, -1 error), `rt_output_close_raw(handle: Int) -> Int` (0/1) and `rt_output_unlink_raw(path: Text) -> Int` (0/1; S37 CLI temp cleanup). 68 AArch64 words / 272 B appended to the ext helper block after the existing 388 B rt_argc/rt_argv_into/rt_read_file/rt_write_file words: ext offsets 388/488/572/588 (narrow absolute 982404/982504/982588/982604; wide tiers shift by helper-980992); 660 of the 1024 ext bytes. `open`/`unlink` copy the path into a 0x110 stack frame (255 B cap) and NUL-terminate; inline Darwin `svc #0x80` syscalls (open 5, write 4, close 6, unlink 10) with carry-flag errors; x19-x25 preserved; no dylibs/undefined symbols; Tier A0. G: `g_call` routes the four names to `g_call_ext` ahead of `g_call_local` (the rich compiler's local `ret 0` stubs are bypassed and still compile as dead `rt_*` functions); `g_ext_off`/`g_ext_args`/`g_call_ext` implement the sink ABI/arities; `g_compile_source` adds `out = source contains an rt_output_* call` (`ext` includes `out`); `g_attach_helper` appends `g_out_words` only when `out`; dead `g_emit_functions` is repurposed as `g_out_words` (68 words in a balanced `c4` tree) so S stays 280 functions. **Output-preserving for existing pins:** sources without `rt_output_*` calls emit the S36 bytes; `argv_fs` (ext=true, no rt_output_* call) keeps `695a235c...`; S31-S36 target pins are byte-identical (revalidated below). C1's own ext block carries the unused helper words because the detection literals are in S's source; target size is unchanged (fills existing zero padding).
- **Focused fixture (`tests/selfcontained/option_a/output_sink.themis`, `run_option_a_s37_test.py`, `OPTION-A-S37-RESULTS.json`) PASS.** A-0 `themis_main` takes the output path as argv[1]; declares the three local `ret 0` stubs with the rich names; split into `os37_write`/`os37_verify`/`os37_unlink_check` (a single `themis_main` exceeded the big narrow 2,048-byte slot stride). Appends empty / ASCII `hello s37` + `u{A}` newline / `A u{0} B u{E9} u{1F600}` / `u{FF}u{FE}u{0}u{1}u{2}u{7F}u{80}` / 150 `x` bytes / ASCII again / `tail`; closes; verifies exact 193 B via `rt_read_file` + `eq`; checks bad-path open negative, bad-handle append/close and append-after-close nonzero; unlink checked by `rt_read_file` on the removed path (open would recreate it because O_CREAT) and a second unlink nonzero. Compiled twice with C0' under 1024 MiB: deterministic `1,064,960 B` sha `cf8f15125aba2348a72f6700ccdf9c9d2b125fa2cc3a8fb3f01b29d748ab1d25`; RSS 18,825,216 / 18,841,600 B; walls 0.600 / 0.228 s; Tier A0 audit clean (codesign strict pass, tamper -9, dylibs `[]`, undefined `[]`, artifact strings `[]`, 0 source findings, 7 load commands, big narrow geometry `__TEXT` 1,048,576 / `__text` 983,040 / 256 pages / sig 16,384, own hashes valid). Clean-env runs: good path exit 0 exact 193 B, no `.s37*` leftovers; bad path exit 11, no file; no arg exit 1.
- **Rich wrapper/CLI (`scripts/build_rich_option_a.py`).** Rich source unmodified: `404,716 B / 6,242 lines / 860 declarations` (858 `fn` + 2 exports), sha `145363b0...`. Wrapper 5 A-0 functions / 4,515 B (`s37_pow2_step`, `s37_pow2_text`, `s37_text_from`, `s37_emit_stream`, `themis_main`); assembled `409,231 B / 6,315 lines / 865 declarations`, sha `5be5ab2ef2073df820d3c34496e524c4fc2da3a20d5e873785d81f3360075390`; still 641..900 tier. `compile <source> -o <out>` opens `<out>.s37rel`/`.s37decl`/`.s37func`/`.s37checks`, calls `compile_program(input, heap, h1, h2, h3, h4, 0)` (out_span=0 -> no span sidecar), closes; if the rich result is exactly `"OK"` opens `<out>` and appends each stream in canonical order (rel, decl, func, checks) via `rt_read_file` (1 MiB buffer) + `rt_output_append_raw`; closes and unlinks the four temps with `rt_output_unlink_raw`; on a rich `ERROR: ...` result writes it to fd 2, leaves an existing `<out>` untouched, unlinks temps and exits 1. `check <source> -o <out>` keeps the S36 `check_program` JSON path.
- **Rich compile and TIR parity (`run_option_a_s37_guarded.py`, `OPTION-A-S37-GUARDED-RESULTS.json`) PASS.** C1 compiles the assembled source at 3072 MiB twice: exit 0, target **15,007,744 B**, sha `b434d697f26b0ed8739d141b58e6f76c5ba53686f7fb157857ab903aa55d7d38` (deterministic; 26.066 s / 1,354,563,584 B and 25.857 s / 1,354,563,584 B; host free 64-65%, swap 1478.06 MB unchanged, load1 2.69-3.31). Rich target Tier A0 audit: codesign strict pass, tamper -9, dylibs `[]`, undefined `[]`, artifact strings `[]`, 0 source findings, 7 load commands, 900-tier geometry exact (`__TEXT` 14,876,672, `__text` 14,747,664, 3,632 pages, CD 116,323, SB 116,343, sig 131,072, `__LINKEDIT` vmaddr 4,309,843,968 / fileoff 14,876,672, own hashes valid). Clean-env `compile` at 2048 MiB produces canonical TIR validated against stage0 `themis-lower --json`: **strict deep equality** (ignoring root `source_revision` `selfhost-sb0.1:<module id>` vs `sha256:<source hash>` and rich-only empty `module.conversion_relations`) for ret42 (2,104 B sha `d1d14297...`), hello (2,139 B `ce77d7e7...`), counter (4,339 B `f4a19568...`), add2 (3,976 B `7ef9017c...`), bool_ops (3,372 B `a21665ea...`), neg_no_main (1,981 B `4352b39e...`); **normalized equality** (skipping `module.functions[].coverage.obligations`, a known rich front-end difference - rich `absent` vs stage0 `proven` for effect-bearing modules) for text_concat (5,200 B `866128d8...`) and hello_write (3,602 B `09aea89a...`); **JSON shape/order only** for records_simple (6,341 B `a17edadd...`) because stage0 rejects it for the effect-set rule (`EFX-OUTSIDE-SET`). All runs exit 0, JSON parses, ad-hoc key order is canonical (`canonical_form_version`, `module`, `source_revision`, `tir_schema_version`), no `.s37*` temp files remain. CLI smoke in a clean env: `check` valid 73 B ok JSON (`586b38dc...`), `check` type-error 548 B `ok:false` + `diagnostic_codes:["TYP-RETURN-MISMATCH"]` (`c9f23997...`); `compile` SYN error exits 1 with `ERROR: SYN` on stderr, no output/temps; missing args/source exit 1.
- **Known gaps/limits (honest).** (1) TIR backend is still stage0/LLVM: the rich target only emits TIR JSON. (2) `compile_program` emits TIR (exit 0; 2,113 B, recorded known gap) for a TYP-RETURN-MISMATCH module although `check_program` reports it. (3) `check_program` SIGSEGVs on SYN syntax-error diagnostics (observed on `examples/invalid.themis` and `neg_string_unterminated.themis`; pre-existing rich front-end issue, not fixed in S37 and not run in the guarded runner because child signals are stop conditions); `compile_program` returns `ERROR: SYN` cleanly. (4) effect-bearing `coverage.obligations` absent-vs-proven difference. (5) `records_simple` effect-set rule. (6) wrapper source/stream buffers limited to 1 MiB, argv paths to 1023 B and open/unlink paths to 255 B; `out_span=0` (no span table); concatenation is not an atomic rename. (7) exports stay internal (`themis_main` is a generated wrapper); Option A full-V1 front end/imports/stdlib pending; R7/R8 pending; `release_evidence=false`.
- **Fixed point, chain, revalidation.** C1 = C2 = C3 `06ebd221...`; Tier A0 audits of C1/C2/C3 ok (0 source findings, 280-tier geometry). C0'->C1 252,313,600 B / 3.638 s; C1->C2 354,123,776 B / 2.686 s; C2->C3 369,754,112 B / 2.685 s. Real `option-a` chain with `chain-fixtures-s32.json`: **PASS** (`option-a-candidate-chain`, mock=False, release_evidence=False), 40 fixture stage runs, 40 app audits, 83 clean-env checks `all_path_isolated`, hashes match guarded C1/C2/C3, 26.79 s. Revalidation with the S37 C1/C0' (`OPTION-A-S37-REVALIDATION.json`): S31 **34/34** (includes `argv_fs` `695a235c...`), S32 **16/16**, S33a **8/8**, S33b **9/9**, S34 **6/6**, S35 **8/8** - every existing target pin byte-identical; every negative 901 -> exit 1, no artifact, 32,768 B RSS; host free 64-66%, swap 1478.06 MB unchanged, load1 2.43-3.41. S36's runners pin the S36 S/C1/rich target and remain historical.
- **Pins.** S `148,409 B / 2,490 lines / 280 functions` `b066b0bd3214d41c75a01228a0e490b0c326f59b12b4744b503cd32c97e22240`; C0' `1,462,048 B` `2a455184ebb6fc3a0765f5e58f90132986ddf8daff91c3b91a141503a756024a`; C1 = C2 = C3 `4,767,744 B` `06ebd22102a26b4f101ddd58b835aa9b316255c928e8349b02f4e9d8aefe4738`; assembled rich source `409,231 B` `5be5ab2ef2073df820d3c34496e524c4fc2da3a20d5e873785d81f3360075390`; rich target `15,007,744 B` `b434d697f26b0ed8739d141b58e6f76c5ba53686f7fb157857ab903aa55d7d38`; rich source unchanged `404,716 B` `145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`; fixture target `1,064,960 B` `cf8f15125aba2348a72f6700ccdf9c9d2b125fa2cc3a8fb3f01b29d748ab1d25`.
- **Remaining.** TIR-to-native backend; rich front-end gaps above; export table/dispatch ABI; full V1/imports/stdlib; streaming/larger buffers and span sidecar; R7/R8 pending; `release_evidence=false`; candidate/experimental subset only; S28 independent audits remain `7433c64f`/`60f0727a`; no 0.9.0 release docs or `docs/design/option-a-full-compiler-gap.md` rewritten. All new results JSONs are ASCII-only with `./`-relative paths.

## 40. S38 checker-safety Patch A, out+wide 128 MiB LC_MAIN stack, 32 MiB wrapper stream buffer, full-source TIR match (candidate; not release evidence)

- **Scope.** Safe continuation after S37 (`48176bf9`); `release_evidence` remains
  false. S38 fixes the S37 findings. S changes are limited to the existing
  `g_out` record (`stack`), `emit_image_wide` (LC_MAIN 4th word) and
  `g_compile_source`/`driver_main` plumbing; S stays at 280 functions and
  `149,358 B / 2,502 lines`, SHA-256
  `ff7b8701a0a263abb8b248a502cfa514656b918c17e6f16ac2ca67e13f47b276`. No tier,
  geometry, ABI, reserve or language change.
- **SYN SIGSEGV root cause (reproduced).** S37 rich target `b434d697...` on
  `examples/invalid.themis` (themis-run 2048 MiB, preflight refuse): exit 139,
  child signal 11, 50 ms, 6.8 MB RSS, no output. Crash report
  `rich-compiler.macho-2027-01-02-203157.ips`: EXC_BAD_ACCESS /
  KERN_PROTECTION_FAILURE at the stack guard, stack 8 MiB, `recursionInfoArray
  depth=9003`, keyFrame imageOffset `0xb0899c` = `ck_stmts`; frames
  `themis_main -> check_program -> ck66_check_all -> ck66_check_one_module ->
  ck_check_items -> ck_check_export -> ck_check_fn -> ck_check_fn_ctx ->
  ck_stmts (x9003) -> ck_stmt_assign_or_expr -> ck_expr -> ck_or -> ck_and ->
  ck_cmp -> ck_add -> ck_mul -> ck_unary -> skip_ws -> is_space_b`. Infinite
  recursion in the rich checker: `ck_let`'s `ck_expect('=')` leaves pos at
  `Int`; `ck_atom` returns `"?"` at the same pos on `=`; `ck_stmts` recurses
  unchanged. `neg_string_unterminated.themis` rewinds pos to 0 because
  `ck_string` uses `str_end add 1` with `str_end = -1`, then re-scans the
  header back to the let line. `compile_program` is clean on all three SYN
  shapes (`ERROR: SYN: ...`, exit 1, no output/temps).
- **Approved rich-source Patch A.** `selfhost/src/50_checker.themis` (113,621 B,
  SHA-256 `80c96fab...`; aggregate regenerated by `scripts/build_selfhost.py`
  to `406,185 B / 6,257 lines / 860 declarations`, SHA-256
  `c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679`):
  `ck_stmts` progress guard (`SYN-UNEXPECTED-TOKEN` + advance 1 on no
  progress); `ck_string` unterminated -> `SYN-UNTERMINATED-STRING` + advance
  past line (no rewind); `ck_atom` unknown token -> `SYN-DISALLOWED-TOKEN`
  (`@`) / `SYN-EXPECTED-EXPR` + advance 1; `ck_let` missing `=` ->
  `SYN-EXPECTED-TOKEN`. No new functions; TIR emitter untouched.
- **Patch A evidence (clean env).** `check`: `examples/invalid.themis` -> 469 B
  JSON, `ok:false`, `diagnostic_codes:["SYN-EXPECTED-TOKEN"]`; `neg_string_
  unterminated.themis` -> 518 B, `["SYN-UNTERMINATED-STRING"]`; generated
  `ret @` -> 513 B, `["SYN-DISALLOWED-TOKEN"]`; all exit 0, 32,768 B RSS, no
  SIGSEGV, no temp files. `compile` on each -> exit 1, `ERROR: SYN: ...`, no
  output, no temps. Ad-hoc `ret =` -> `SYN-EXPECTED-EXPR`; `let x: Int = @` ->
  `SYN-DISALLOWED-TOKEN`; stray `}` -> `SYN-EXPECTED-EXPR`. The three named
  codes match stage0 `themis-check`. Valid-module TIR is unchanged: all nine
  TIR outputs are byte-identical to S37 (ret42 2,104 B `d1d14297...`, hello
  2,139 B `ce77d7e7...`, counter 4,339 B `f4a19568...`, add2 3,976 B
  `7ef9017c...`, bool_ops 3,372 B `a21665ea...`, neg_no_main 1,981 B
  `4352b39e...`, text_concat 5,200 B `866128d8...`, hello_write 3,602 B
  `09aea89a...`, records_simple 6,341 B `a17edadd...`).
- **Option A-side stack fix and wrapper buffer.** The rich launcher uses a
  128 MiB worker stack while the target `LC_MAIN.stacksize` was 0 (8 MiB
  default). Full-source `compile` of `selfhost/compiler.themis` with the S37
  rich target SIGSEGV'd at 0.93 s / 221 MB RSS; crash report
  `rich-compiler.macho-2027-01-02-203939.ips` says "Thread stack size exceeded
  due to excessive recursion", 8 MiB stack, depth 27,210, keyFrame `ck_line`
  (per-byte recursion). S38 sets `LC_MAIN.stacksize = 128 MiB` for out+wide
  targets only (`g_out.stack`; `emit_image_wide` 4th word; C1/C2/C3 and the
  rich target); non-out+wide targets keep stacksize 0 and identical bytes
  (S31-S36 pins, `output_sink` target `cf8f1512...`). The wrapper stream copy
  buffer is raised from 1 MiB to 32 MiB (`s37_pow2_text(25)`; input source
  stays 1 MiB; wrapper still 5 functions / 4,515 B).
- **Rich target and full-source TIR.** Assembled source `410,700 B / 6,330
  lines / 865 declarations`, SHA-256
  `af444311c249febe3a1d29c73abcfa37f02a356ebb30abdb89adcb2e85e20c61`; rich
  target `15,007,744 B`, SHA-256
  `33084585b0d2bf959408b60463b7a2c3c6ede7ad2ac8c71281f26914464ed914`
  (LC_MAIN stacksize 134,217,728; compiled twice at 3072 MiB: 25.954 s /
  1,355,366,400 B and 26.161 s / 1,355,366,400 B; Tier A0 audit clean:
  codesign strict pass, tamper -9, dylibs `[]`, undefined `[]`, artifact
  strings `[]`, 0 source findings, 7 load commands, 900-tier geometry exact).
  Full-source `compile` at 3072 MiB in a clean env: recorded R6.7 source
  (`git show 48176bf9:selfhost/compiler.themis`, 404,716 B, SHA-256
  `145363b0...`) -> **26,397,790 B**, SHA-256
  `aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2` = recorded
  stage1==stage2 fixed-point TIR digest; `tir-check --document --json` ok,
  digest `df354ce4...`; 22.567 s, peak RSS 2,198,732,800 B; no temps. Patched
  S38 source (406,185 B) -> 26,433,726 B, SHA-256
  `524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f`;
  `tir-check` digest `227ced8d...`; 22.535 s, peak RSS 2,203,107,328 B; no
  temps.
- **Fixed point, audits, chain, fixture.** C0' `1,478,560 B` `fd56ac70...`;
  C0'->C1 261,505,024 B / 3.608 s; C1->C2 371,376,128 B / 2.812 s; C2->C3
  350,109,696 B / 2.794 s; C1 = C2 = C3 `4,767,744 B`
  `be2d7e7aff0b0c35a9f377eeeaa1ffd73a62dff72eced6a3923edda13fadcc87`; Tier A0
  audits of C1/C2/C3 clean (280-tier geometry, LC_MAIN stacksize 134,217,728);
  real `option-a` chain PASS (`option-a-candidate-chain`, mock=False,
  release_evidence=False), 40 fixture stage runs, 40 app audits, 83 clean-env
  checks, hashes match guarded C1/C2/C3, 26.61 s; host free 64-64%, swap
  1478.06 MB unchanged, load1 2.44-3.59. `run_option_a_s38_test.py` PASS:
  output_sink compiled twice -> deterministic 1,064,960 B sha
  `cf8f1512...` (unchanged; LC_MAIN stacksize 0; RSS 18,776,064 / 18,726,912 B;
  walls 0.219 / 0.210 s), Tier A0 audit clean (big narrow geometry), clean-env
  runs (193 B exact content; bad path exit 11; no arg exit 1).
- **Revalidation.** With S38 C0'/C1: S31 34/34, S32 16/16, S33a 8/8, S33b 9/9,
  S34 6/6, S35 8/8; every existing target pin byte-identical; negative 901
  exit 1, no artifact. S36/S37 runners pin the old S/rich/assembled/target and
  are historical; S38's runners rerun their TIR parity/smoke scope with new
  pins.
- **Compile/check contract and TIR deltas.** stage0 `themis-lower --json` and
  `themis-build` run the V1 typechecker and reject TYP-RETURN-MISMATCH (exit
  1); rich `compile_program` is a syntax->TIR emitter with no typechecker
  (same as the rich launcher), so it emits TIR (2,113 B) for the type-error
  module while rich `check_program` reports `TYP-RETURN-MISMATCH`. Option A
  `compile` keeps mirroring `compile_program` and is deliberately not gated on
  `check_program`: rich `check` falsely rejects stage0-accepted
  `text_concat.themis` (`TYP-MISMATCH: expected Int, found <error>` at line
  10; builtin `text_len` unknown to R6) and correctly reports
  `EFX-OUTSIDE-SET` on records_simple (which stage0 also rejects; rich compile
  emits TIR anyway -> shape/order-only validation). `coverage.obligations`:
  rich hardcodes `absent`; stage0 proves `proven` when effects/capabilities
  are present (text_concat/hello_write remain normalized; Patch B not landed).
- **Stale selfhost records.** The rich source change (`404,716 B` `145363b0...`
  -> `406,185 B` `c2f1f595...`) makes selfhost README/RESULTS aggregate,
  fixed-point TIR `aea6d736...`, object `581d83e0...`, span sidecar
  `e356442d...`, 447/447 and 340/340 working records, corpus records and
  `docs/design/selfhost-*.md` stale pending re-record. The recorded
  `aea6d736...` (26,397,790 B) is still reproduced by compiling the recorded
  pre-Patch-A source; the patched self-compile TIR is 26,433,726 B sha
  `52484409...`.
- **Remaining.** TIR backend stage0/LLVM; compile/check pipeline parity;
  coverage.obligations conformance; exports internal; full V1/imports/stdlib;
  wrapper source <= 1 MiB / streams <= 32 MiB; `out_span=0`, no atomic rename;
  R7/R8 pending; `release_evidence=false`; candidate/experimental subset only;
  S28 independent audits remain `7433c64f`/`60f0727a`; no 0.9.0 release docs
  or `docs/design/option-a-full-compiler-gap.md` rewritten. Records:
  `tests/selfcontained/OPTION-A-S38-GUARDED-RESULTS.json`,
  `OPTION-A-S38-RESULTS.json`, `OPTION-A-S38-REVALIDATION.json`.
