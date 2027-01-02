# Self-contained compiler: strict target semantics, dependency audit and R9 migration plan

**Status:** Design proposal and feasibility spike. No specification, ABI, gate, release artifact or claim is changed by this note. Prototype progress (S2/S3 signed Mach-O emitter, syscall-only target runtime core, stage0-built Themis bootstrap driver, and a C0 source-subset compiler front end with records, bitwise/div-rem, Text byte/slice and an extended calling convention) is recorded in the [self-contained backend plan](selfhost-self-contained-backend-plan.md); clean-env chain compiles C0 -> C1 and audits C1, but C1 -> C2 fails because the compiler source is not yet self-compilable (front end still rejects the combined compiler source; backend fixed layout caps targets at 6 functions; Text content equality and target file I/O/entry remain). C1/C2/C3 and R9.1-R9.3 are not complete.
**Date:** 1 January 2027
**Scope:** Define the strict meaning of a self-contained Themis compiler and its produced applications, audit the current toolchain and runtime dependencies, compare architecture options, and stage the migration as R9.x with measurable exit criteria and a first proof of concept.
**Companion artifacts:** [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) (Apple ARM64 ABI, host boundary and 0.6.0 symbol set), [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md) (current SB-0.1 plus R1-R6 bootstrap record), [THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md) (TIR 0.0.9), [THEMIS-PRES-001](../../spec/preservation/themis-preservation-and-tcb.md) (preservation contract and TCB), [THEMIS-STDLIB-001](../../spec/stdlib/themis-stdlib.md) (27 modules), [THEMIS-BYTECODE-001](../../spec/bytecode/themis-bytecode.md) (VM bytecode).
**Design records:** [self-hosted bootstrap](selfhost-bootstrap.md), [self-hosted full-language coverage](selfhost-full-language-coverage.md), [self-hosted typecheck plan](selfhost-typecheck-plan.md), [module import resolution](module-import-resolution.md), [runtime resource manager](runtime-resource-manager.md), [runtime task scheduler](runtime-task-scheduler.md), [zero-copy host buffers](zero-copy-host-buffers.md), [production TCB manifest](tcb-manifest.production.json).

## 0. Summary and claim boundary

The owner requirement is stronger than the current bootstrap: the released compiler must run and compile Themis source with no other implementation language, no host runtime, no C launcher, no stage0 compiler and no external backend. A bootstrap seed may produce the first self-contained artifact; the released compiler must not need it.

This note recommends the following target.

1. The released compiler and the default applications it produces are native `arm64` Mach-O executables compiled by Themis code in process. They depend only on the CPU, Darwin kernel syscalls, the macOS dynamic loader `/usr/lib/dyld` and a compiler-emitted ad-hoc code signature. They do not link `libSystem`, do not link a C, Rust or Themis host runtime archive, and do not invoke `clang`, `as`, `ld`, `codesign`, stage0, LLVM or a TIR verifier.
2. The AArch64 instruction encoder, Mach-O writer, ad-hoc signer, startup code and runtime are part of the self-contained compiler. The runtime is Themis source compiled together with the program, not an external archive.
3. Applications that need parallel tasks or TLS may link a closed allowlist of OS service libraries (`Security`/`CoreFoundation` for TLS, and `libSystem` only if a required thread or resolver service has no stable syscall interface). Each use is declared per artifact. The compiler binary itself never links them. The full V1 claim is therefore bounded by the capability profile; a zero-dylib TLS and task implementation is a separate, larger work item.
4. Stage0 is used only to build a transitional seed compiler `C0`. `C0` uses the legacy runtime only to execute; it produces the first self-contained compiler `C1`. `C1` produces `C2`; the release candidate is `C2` (or `C1` when `C1 == C2`). Stage0 and `C0` never appear in the release, run or build path of a released artifact. The fixed point is `C1 == C2 == C3` byte-for-byte, plus behavioral and dependency evidence.
5. Invoking system `as` or `ld` from the released compiler is a violation. They are external toolchain implementations and would make the compiler depend on another backend, in another language, even when those tools ship with the OS. They remain allowed only in the stage0 seed. `codesign` is also not invoked: the compiler emits the ad-hoc signature itself, which the feasibility spike demonstrates.

The claim tiers used throughout this note are:

| Tier | Artifact | Allowed dependencies | Status of the claim |
|---|---|---|---|
| A0 | Released compiler binary | `arm64` CPU, Darwin syscalls, `/usr/lib/dyld`, Mach-O metadata, compiler-emitted ad-hoc signature | The strict target. No `LC_LOAD_DYLIB`; no frameworks; no stage0; no external process invocation on the compile path. |
| A1 | Default produced application | Same as A0, with the embedded runtime and any statically merged modules | The strict target for app execution. Executed directly by the OS; no launcher or installed runtime. |
| B | Capability application | A1 plus a declared OS service library allowlist, for example `Security` and `CoreFoundation` for TLS; `libSystem` only for a named thread or resolver service that cannot be met by a stable syscall interface | A weaker, explicit OS-service claim. The compiler remains A0. Each linked library and capability is listed in the artifact manifest. |
| C | Pure Themis capability runtime | A1 with TLS, certificate verification, cryptographic primitives and parallel tasks implemented in Themis over syscalls and low-level intrinsics | Required only if the owner requires Tier A for every V1 capability. Not scheduled in R9.0 to R9.7; see section 5.3. |

The current tree does not meet Tier A0, A1 or B. It is an R6 front end plus a stage0 backend, a C launcher, a Rust host runtime and LLVM/clang. Sections 2 and 7 state that boundary explicitly.

The term "OS dependency" in this note means the kernel ABI, the platform loader and OS-shipped system services. The term "language or toolchain dependency" means any component that implements, compiles, assembles, links, signs, verifies or executes Themis or another programming language. The two are different: the first is unavoidable for a native executable; the second is what this migration removes. A C runtime is an OS-shipped library but is deliberately excluded from Tier A because it is still a language runtime and because the compiler and the core runtime do not need it.

## 1. Target semantics of "self-contained"

### 1.1 Allowed and forbidden dependencies

| Dependency | Released compiler (A0) | Produced application (A1/B) | Rationale |
|---|---|---|---|
| `arm64` instruction set and Apple silicon hardware | Allowed | Allowed | Platform; no software runtime is implied. Linux `aarch64` is a later port. |
| Darwin kernel syscalls | Allowed | Allowed | The only stable interface to files, memory, time, processes, sockets and exit that does not require a language runtime. |
| `/usr/lib/dyld` via `LC_LOAD_DYLINKER` | Required on this platform | Required on this platform | The macOS `arm64` kernel rejects executable images without the dynamic loader. The spike confirms this for a hand-built no-dyld image and an `ld -static` image, both with a valid signature. Treating dyld as forbidden would make macOS `arm64` an invalid target. |
| Mach-O headers, load commands, 16 KiB segment page size, ad-hoc signature | Allowed | Allowed | Format and OS execution requirement, not a runtime. The signature is emitted by the compiler; `codesign` is not invoked. |
| `LC_LOAD_DYLIB` to `libSystem` | Forbidden | Forbidden in Tier A; Tier B only for a declared capability where no stable syscall path exists | `libSystem` is an OS-shipped C runtime. The compiler and core runtime do not need it. Allowing it by default would blur the claim. |
| `Security` / `CoreFoundation` | Forbidden | Tier B only, for TLS and certificate verification, declared per artifact | An OS service, not a language runtime. It is still an additional dependency and is counted as such. |
| Other OS frameworks | Forbidden unless added to the allowlist by review | Forbidden unless added to the allowlist by review | No current requirement. |
| `clang`, `ld`, `as`, `codesign`, LLVM libraries | Forbidden in the released compiler | Forbidden | External toolchain, assembler, linker, signer or backend. Stage0 seed only. |
| Stage0 `themis-lower`, `themis-build`, `tir-check` | Forbidden at run time and in the release build path | Forbidden | Bootstrap seed and oracle only. |
| Rust/C/C++ host runtime archive, C launcher, C startup object | Forbidden | Forbidden | The runtime and startup are reimplemented in Themis and emitted. |
| TIR verifier or VM | Forbidden at run time | Forbidden | Audit and oracle tools; not part of compiled program execution. |
| `/usr/bin/python3`, shell tools | Forbidden at run time | Forbidden | Development and evidence only. |
| Themis standard library and runtime source | Allowed | Allowed | These are Themis source compiled into the artifact, not an external runtime. If the compiler embeds them or reads them as inputs, the artifact has no separate runtime dependency. |

The compiler may read source files and write output files. It may not execute an external compiler, assembler, linker, signer, text generator, package manager or runtime. A `run` convenience command is optional: if present, it may create a process for the produced executable, but that is execution of the program, not a toolchain dependency. The normative path tested by R9 is: compile to a Mach-O, execute that Mach-O directly.

### 1.2 Released compiler binary contract

The released compiler binary is a thin `arm64` Mach-O `MH_EXECUTE` image with:

- a 4 GiB `__PAGEZERO`, a read/execute `__TEXT` segment containing the compiler code and read-only data, a writable `__DATA`/`__DATA_CONST` region as needed, and a read-only `__LINKEDIT` segment containing the code signature;
- `LC_BUILD_VERSION` for macOS, `LC_LOAD_DYLINKER` naming `/usr/lib/dyld`, `LC_MAIN` naming the compiler startup entry, and `LC_CODE_SIGNATURE`;
- no `LC_LOAD_DYLIB` in Tier A0; therefore `otool -L` prints no libraries; and
- machine code for the front end, checker, module loader, backend, encoder, Mach-O writer, signer, startup and runtime, all generated by Themis code.

Its command line, diagnostics and exit status are part of its own Themis implementation. It must not require environment variables for correctness. Resource flags may be accepted, but the memory limit is enforced by the Themis allocator. The legacy launcher's RSS watchdog and `SIGALRM` timeout are replaced by allocator quotas and, optionally, an external supervisor; the compiler does not need `pthreads` for them.

The compiler source may use a small, compiler-private low-level intrinsic surface (section 3.2) for syscalls, raw memory, atomics and traps. That surface is not a public language extension and does not introduce an FFI or another runtime. The TCB includes its lowering.

### 1.3 How produced applications execute

A produced application is a Mach-O executable with the same loader metadata and embedded runtime. Execution is:

1. `dyld` maps the image and transfers control through `LC_MAIN` to compiler-emitted startup code. The spike observed `argc` in `x0`; the startup contract expects `argv` and the environment vector in the following argument registers and must verify them in R9.1. The compiler does not rely on a C `main` or on a C startup object.
2. Startup records arguments and environment, initializes the embedded runtime and its root capability grants, and calls the module entry `themis_main`. The ABI entry rule still applies: the result is an `i64` and the process status is its low 8 bits, reduced modulo 256 without trapping.
3. The runtime runs from the same image. Allocation, `Text`, `Bytes`, capability handles, panics, traps, file/process/network services and task scheduling are in the embedded runtime or in compiled standard-library code. There is no archive to install and no launcher to invoke.
4. On return, the runtime finalizes and exits through the exit syscall. Traps write the runtime-check record to standard error and terminate with the declared signal or status.

For the R9 native tier, imports are resolved statically and all reachable modules are compiled into one executable (section 3.3). Dynamic module replacement (`load`/`unload` and D-13 reload) is not part of the R9 native claim: the build plan identifies the validated bytecode VM as the L4 carrier for in-process replacement, and the AOT native tier is outside that loader. A produced app may optionally be executed by a `themis run` command; tests execute the app directly so that no launcher is in the evidence chain.

### 1.4 Bootstrap seed boundary

The bootstrap terms are:

| Name | Produced by | Self-contained? | Role |
|---|---|---|---|
| `stage0` | Existing pinned Rust/LLVM toolchain | No | Seed used only to build `C0`. Also used as an oracle during transition. Never released as the self-contained compiler and never invoked by a released compiler. |
| `C0` | `stage0` from the new compiler source (front end, checker, new backend, and the embedded runtime source as data) | No; `C0` may still execute on the legacy Rust runtime | Transitional seed compiler. Its only allowed product is `C1`. `C0` is not shipped as the self-contained compiler. |
| `C1` | `C0` from the compiler, runtime and standard-library source using the new backend | Yes, Tier A0 | The first self-contained compiler artifact. It must run and compile without stage0, the legacy host runtime or an external backend. |
| `C2` | `C1` from the same source | Yes, Tier A0 | Self-compiled candidate. The release artifact is `C2` when `C2` equals `C1`; otherwise the difference is investigated before release. |
| `C3` | `C2` from the same source | Yes, Tier A0 | Fixed-point and reproducibility check. `C1`, `C2` and `C3` must be byte-identical on the declared source set. |

This boundary is deliberate. `C0` does not need stage0 to know about the new runtime: stage0 compiles the new compiler and backend, which run on the legacy runtime; `C0` then uses its own backend to compile the compiler, embedded runtime and standard library into `C1`. After `C1`, stage0, `C0` and the legacy host runtime are removed from the path. A future source rebuild may start from a published self-contained compiler or from a pinned self-contained seed; any seed is recorded in provenance and produces only the first artifact. Stage0 may remain in the tree as a frozen oracle and for comparison, but not as a build or run dependency of a release.

### 1.5 What must be proven and tested

| Obligation | Method | Pass condition |
|---|---|---|
| Language and behavior | Port and run the R9 corpus, the existing R6 typecheck corpus, the native DB-1.0 corpus and the V1 suites; run `C1` and `C2` on the same inputs | Declared corpus compiles and exits with expected status; traps and diagnostics match the declared contract. |
| Self-hosting | `C0` builds `C1`; `C1` builds `C2`; `C2` builds `C3`; compare artifacts and behavior | `C1 == C2 == C3` byte-identical; `C1` and `C2` produce byte-identical outputs on the corpus; no stage0 in the loop. |
| Dependency audit | Parse the Mach-O and audit with `otool -L`, `otool -l`, `nm`, `file`, `codesign --verify`; list every load command and symbol | Compiler: no `LC_LOAD_DYLIB`; only dyld, Mach-O, signature and syscalls. Apps: only the declared Tier A1 or B allowlist. No `themis_rt_*` undefined symbols in the compiler binary. |
| No external execution in the compile path | Static review of the compiler and backend for process-launch use; run in a clean VM with stage0, clang, ld, as and codesign unavailable; compare behavior | The compiler produces the same output with the tools absent and with no stage0 directory. The compile path has no `execve`/`posix_spawn` for tools. |
| Clean-machine execution | Copy only the compiler binary and source inputs to a clean macOS VM of the minimum supported version and the current version; execute produced apps there | Compiler works with no Themis installation, Rust, Python, LLVM or stage0; produced apps run with no toolchain. |
| Signature and integrity | `codesign --verify --strict`; tamper one page and observe kernel rejection; check every artifact is ad-hoc signed | Valid signature for all executables; an invalid or unsigned variant is killed by the kernel; no unsigned artifact is released. |
| Bootstrap boundary | Record hashes of `stage0`, `C0`, `C1`, `C2`; ensure release is `C2`/`C3`; delete stage0 and `C0` before final validation | The release artifact has no stage0, no legacy runtime and no legacy seed dependency; provenance names the seed chain. |
| Differential oracle | Compare stage0 TIR and native behavior with the new front end/backend over the corpus during transition; triage every difference | No unexplained difference in exit status, trap, stderr record or accepted language. TIR text may differ where the selfhost and Rust front ends have not reached parity; those differences are tracked, not hidden. |
| Independent audit | Publish the TCB manifest, source, build recipe and artifact hashes; independent reviewer reruns the evidence and inspects for hidden dependencies | Audit accepts the dependency claim and the fixed point; unresolved gaps are declared. |

The fixed point is evidence of self-reproduction, not a proof of correctness. Diverse double-compiling and independent review remain required for a compiler-correctness claim. The current stage0 path and the new path are different front ends and backends and can provide a useful independent comparison during transition; they are not a substitute for an independent audit.

### 1.6 Non-goals of this target

- A formal proof that the compiler, backend, runtime or generated code is correct. The fixed point and corpus tests do not provide one.
- Linux, x86_64, iOS or any non-macOS target in R9. Section 3.5 records the portability boundary.
- Dynamic native module replacement, D-13 generation migration or the L4 bytecode loader. Those are a different runtime tier.
- Post-V1 syntax and runtime features outside the declared V1 and R9 corpus.
- Changing the language semantics, TIR schema or published ABI by this note. Specification changes are proposed where needed; this note itself is non-normative.
- Pure-Themis TLS or parallel tasks in R9.0 to R9.7. Tier B declares OS services instead; Tier C is a separate decision.

## 2. Dependency audit of the current tree

### 2.1 The current compile and run path

For an ordinary program, the current path is:

```text
source.themis
  -> themis-lower        (Rust: themis-parser + themis-typeck + themis-tir-lower) -> TIR JSON
  -> tir-check           (Rust: themis-tir validate)                         [selfhost gates]
  -> themis-build        (Rust: themis-modules + themis-llvm)
       -> generated LLVM IR text -> pinned clang -S -> assembly text
       -> clang -c (debug-line two-pass) -> Mach-O object
       -> generated C startup object (clang -c)
       -> embedded Rust host-runtime archive (libthemis_host_runtime.a)
       -> clang link (-Wl,-S -Wl,-reproducible -framework Security -framework CoreFoundation)
       -> executable Mach-O
```

For the selfhost compiler, the current fixed point is a TIR fixed point, not a backend fixed point:

```text
selfhost/compiler.themis (Themis front end only, emits TIR JSON)
  --stage0--> themis-lower -> TIR -> themis-build --lib -> stage1.o
  --link----> clang + selfhost/launcher.c + libthemis_host_runtime.a + frameworks -> stage1
stage1 compiles selfhost/compiler.themis -> TIR -> themis-build --lib -> stage2.o -> stage2
stage2 compiles the same source -> TIR -> themis-build --lib -> stage3.o
checks: stage1 TIR == stage2 TIR; stage2.o == stage3.o
```

All code generation, linking, startup, runtime and code signing in that chain are outside Themis. The Themis compiler does not emit machine code and cannot run without the C launcher and the Rust runtime.

### 2.2 Component audit

| Component | Location | Implementation | Role in the current path | Classification | Disposition under R9 |
|---|---|---|---|---|---|
| Selfhost front end | [`selfhost/compiler.themis`](../../selfhost/compiler.themis), generated from [`selfhost/src`](../../selfhost/src/ORDER.txt) by [`scripts/build_selfhost.py`](../../scripts/build_selfhost.py) | Themis; 321,855 bytes, about 4,900 lines at the audit snapshot | Scans, parses, checks the declared subset, emits canonical TIR JSON as text | Compiler front end | Retain and extend to imports and full V1; add a structured IR and backend; not yet full language |
| C launcher | [`selfhost/launcher.c`](../../selfhost/launcher.c) | C, 600 lines | CLI, argument and resource flags, file read, temp section sinks, output concatenation and rename, RSS watchdog, wall timeout | Compiler glue, not language runtime | Remove in R9.2: Themis CLI, syscalls, allocator quotas, optional external supervisor |
| Stage0 `themis-lower` | [`themis_lower.rs`](../../compiler/crates/tir-lower/src/bin/themis_lower.rs), `themis-parser`, `themis-typeck`, `themis-tir-lower`, `themis-tir` | Rust | Source to TIR JSON and validation | Seed/oracle | Keep as oracle during transition; remove from release path |
| Stage0 `themis-build` | [`themis_build.rs`](../../compiler/crates/llvm/src/bin/themis_build.rs), [`themis-llvm`](../../compiler/crates/llvm/src/build.rs) | Rust; embeds the host-runtime archive; invokes clang | TIR to LLVM IR text to assembly/object; links executable or library object | Seed backend | Keep as seed/oracle; no released artifact uses it |
| Stage0 `tir-check` | [`tir-check`](../../compiler/crates/tir-check/src/main.rs) | Rust; `themis-tir` validation | Validates canonical TIR in bootstrap gates | Assurance/compiler tooling | Optional offline audit; not required at run time |
| Stage0 `tir-verify` | `compiler/crates/verify` | Rust independent verifier | Independent obligation checks on TIR | Assurance tooling | Audit only; not a compiler or run-time dependency |
| `themis-llc` | [`themis_llc.rs`](../../compiler/crates/llvm/src/bin/themis_llc.rs) | Rust | TIR to LLVM IR text | Seed/debug tool | Oracle only |
| LLVM and clang | `/usr/bin/clang` pinned as Apple clang 21.0.0; `themis-llvm` emits LLVM IR text, not LLVM libraries | External toolchain | Compiles startup C, lowers IR to assembly, builds objects, links with frameworks | External backend and toolchain | Remove from released compiler; stage0 seed may use it |
| C startup object | Generated by `startup_c_source` in [`build.rs`](../../compiler/crates/llvm/src/build.rs) | C, compiled by clang | `_main` calls `themis_rt_init(meta)`, `themis_rt_process_init(argc, argv)`, `themis_main`, `themis_rt_fini` | Runtime/startup glue | Replaced by compiler-emitted startup in Themis code generation |
| Host runtime archive | [`compiler/crates/host-runtime/src/lib.rs`](../../compiler/crates/host-runtime/src/lib.rs), `macos.rs`, `resources.rs`, `scheduler.rs`, `tls.rs` | Rust static archive; 69 exported `themis_rt_*` symbols; about 10,000 lines at the snapshot | Allocation, arenas, text buffers, capabilities, filesystem, process, clocks, log, random, network, TLS, tasks, module metadata, bootstrap output sinks | Language runtime plus three compiler-only I/O symbols | Reimplement in Themis embedded runtime; retain the 69-symbol boundary as an internal compatibility interface during migration; remove output sinks from the compiler path |
| TIR 0.0.9 and validator | [`spec/tir/themis-tir-schema.md`](../../spec/tir/themis-tir-schema.md), [`validate.rs`](../../compiler/crates/tir/src/validate.rs) | Specification and Rust validator | Intermediate representation between front end and backend; gate input | Compiler/internal IR | May remain internal and optional audit; no external verifier at compile or run time in the release |
| Module imports (stage 2a) | [`compiler/crates/modules/src/lib.rs`](../../compiler/crates/modules/src/lib.rs) | Rust graph, interface extraction, merge, split | Resolution and merged lowering for `themis-build --workspace` | Compiler module tooling | Port resolution, visibility, interface checks and merge to Themis; whole-program merge first; no linker |
| Standard library | [`std/`](../../std) and [`std/host-bindings.json`](../../std/host-bindings.json) | 27 Themis modules; 149 host bindings at ABI 0.6.0 | Library source; calls the host runtime through bindings | Language library (Themis source) plus runtime bindings | Keep as Themis source; rebind to the embedded runtime; 8 modules are pure Themis and 19 have host bindings |
| Bootstrap scripts and tests | [`scripts/selfhost-bootstrap.sh`](../../scripts/selfhost-bootstrap.sh), [`tests/selfhost`](../../tests/selfhost/README.md), [`tests/native`](../../tests/native/README.md) | Shell/Python; stage0 binaries, clang, oracles | Evidence and reproduction | Development and assurance tooling | Add R9 suites and artifact audits; freeze stage0 oracle; no toolchain in released-app tests |

The working record reports R6 typecheck acceptance at 40 of 40 cases and the overall selfhost suite at 447 checks at its recorded revision. That is acceptance-corpus coverage of the Themis front end. R6.6 traits, impls, generics and coherence, full registered-diagnostics parity, TIR spans/source maps and the module backend remain open in the [selfhost README](../../tests/selfhost/README.md), the [typecheck plan](selfhost-typecheck-plan.md) and the [coverage matrix](selfhost-full-language-coverage.md). Those gaps matter for R9.6, not for the first self-contained subset compiler.

### 2.3 Stage0 crate and binary mapping

| Seed artifact | Crate or source | Role |
|---|---|---|
| `themis-lower` | `compiler/crates/tir-lower` binary; libraries `themis-parser`, `themis-typeck`, `themis-tir-lower`, `themis-tir` | Parse, type-check, lower to TIR 0.0.9, validate and hash |
| `themis-build` | `compiler/crates/llvm` binary; libraries `themis-llvm`, `themis-modules`, `themis-tir-lower`, `themis-parser`, `themis-tir` | Source or TIR to object/executable through LLVM IR and clang; module workspace handling; startup and runtime archive |
| `themis-llc` | `compiler/crates/llvm` binary | TIR to LLVM IR only |
| `tir-check` | `compiler/crates/tir-check` binary; library `themis-tir` | Canonical TIR validation |
| `tir-verify` | `compiler/crates/verify` binary | Independent verifier for assurance |
| `themis-modules` | `compiler/crates/modules` library | Import graph, module interfaces and stage 2a merged lowering |
| `themis-host-runtime` | `compiler/crates/host-runtime` staticlib | 69 `themis_rt_*` symbols embedded in `themis-build` and linked into executables |
| C launcher and C startup | `selfhost/launcher.c`; generated in `themis-llvm` | Process entry and legacy bootstrap I/O |

`themis-llvm` emits textual LLVM IR; it does not link the LLVM libraries. LLVM is reached through the pinned `clang` binary. This matters for the dependency claim: removing the `clang` invocation and replacing the IR emitter with the Themis backend removes LLVM from the released path. It also means the current stage0 backend is not reusable as a library from Themis.

### 2.4 The 69-symbol runtime set

The closed set at ABI 0.6.0 is 69 symbols. At the audit snapshot, 149 bindings in `std/host-bindings.json` map them to 19 standard-library module IDs; the remaining bindings are the three bootstrap output sinks on `selfhost.compiler`. The groups are:

| Group | Count | Symbols (without the `themis_rt_` prefix) | Classification |
|---|---:|---|---|
| Bootstrap output sinks | 3 | `output_open_path`, `output_append`, `output_close` | Compiler-only bootstrap I/O; bound only to `selfhost.compiler`; not a language capability |
| Init, exit, panic, module metadata | 6 | `init`, `fini`, `panic`, `module_meta`, `module_meta_self`, `module_meta_value` | ABI/startup/runtime |
| Memory and text buffers | 8 | `alloc`, `alloc_checked`, `free`, `arena_create`, `arena_destroy`, `buf_copy`, `buf_len`, `buf_release` | Language runtime: allocator/arena and host-buffer bridge |
| Capabilities | 5 | `capability_check`, `capability_class`, `capability_derive`, `capability_grant`, `capability_revoke` | Language runtime: capability handles and checks |
| Clock and log | 3 | `clock_monotonic`, `clock_wall`, `log_write` | Language runtime: time and logging |
| Tasks | 5 | `task_spawn`, `task_join`, `task_cancel`, `task_checkpoint`, `task_set_deadline` | Language runtime: scheduler, cancellation and deadlines |
| Filesystem | 13 | `fs_open`, `fs_read`, `fs_write`, `fs_seek`, `fs_stat`, `fs_close`, `fs_dir_open`, `fs_dir_next`, `fs_dir_create`, `fs_dir_remove`, `fs_read_bytes`, `fs_dir_name_bytes`, `fs_dir_name_into` | Language runtime: filesystem capability |
| Process | 6 | `process_init`, `process_arg_count`, `process_args`, `process_env`, `process_identity`, `process_terminate` | Startup and language runtime: process capability |
| Random | 1 | `random` | Language runtime: OS entropy |
| Network | 16 | `net_bind`, `net_listen`, `net_accept`, `net_connect`, `net_send`, `net_recv`, `net_recv_bytes`, `net_recv_into`, `net_close`, `net_resolve`, `net_resolve_addr`, `net_resolve_addr_into`, `net_udp_send`, `net_udp_recv`, `net_udp_recv_bytes`, `net_udp_recv_into` | Language runtime: sockets and resolution |
| TLS | 3 | `tls_handshake`, `tls_accept`, `tls_loopback` | Language runtime: TLS capability |
| **Total** | **69** | | 66 language/runtime/ABI symbols plus 3 compiler-only output sinks |

Of the 69, 58 are bound to standard-library modules and 3 output sinks are bound only to `selfhost.compiler`. The eight not bound to any module are emitted or used by generated code and startup: `init`, `fini`, `panic`, `alloc`, `capability_derive`, `capability_grant`, `capability_revoke` and `process_init`. The module metadata symbols are used by `std.test.introspect` and the backend. The three output sinks exist only because the current compiler streams TIR sections to launcher-owned files; they are not used by normal applications.

The host runtime is not an ABI-only shim. `lib.rs` contains the capability and module-metadata layer, `macos.rs` the POSIX/socket calls, `resources.rs` the allocator quotas, `scheduler.rs` the task worker pool, and `tls.rs` the macOS SecureTransport/SecTrust provider. All of those are language-runtime components with a current implementation in Rust.

### 2.5 What TIR and the verifier are, and are not

TIR 0.0.9 has 53 instruction kinds, 5 terminator kinds and 22 type kinds. It is the contract between the front end and the backend and the input to the independent verifier. It is not a run-time dependency.

At the audit snapshot, the selfhost compiler's own lowered TIR (`themis-lower --json selfhost/compiler.themis`, 22,259,585 bytes) has:

- 683 functions and 4,298 blocks;
- 21,739 instructions using 15 instruction kinds (`field`, `const`, `call`, `let`, `binop`, `text_len`, `record_literal`, `text_concat`, `region_alloc`, `unary`, `payload`, `convert`, `byte_text`, `text_byte_at`, `text_slice`);
- 7 type kinds (`text`, `i64`, `record`, `allocator`, `bool`, `unit`, `option`); and
- all 5 terminators (`br`, `cond_br`, `return`, `switch`, `unreachable`).

The source-level native DB-1.0 corpus is smaller still: 14 of the 21 native e2e cases have `main.themis` sources, and their lowered TIR uses only `binop`, `call`, `const` and `let` with a `return` terminator and `i64`. The WP-27 TIR fixtures add text/bytes conversion and function values. This is useful feasibility evidence: a backend for the self-compile subset is bounded, while a full V1 backend must cover 53 kinds and 22 types.

Under R9, TIR may remain the internal compiler IR and an optional audit output. The released compiler does not need to write TIR JSON, invoke `tir-check` or `tir-verify` to compile. The independent verifier stays valuable as an offline assurance tool and as a differential oracle; it is not part of the executed artifact. If a future release contract requires an independently verified TIR before code generation, that would be an explicit in-process Themis checking obligation, not an external verifier dependency, and would need its own design.

### 2.6 What disappears and what must be reimplemented

| Removed from the released path | Replaced by |
|---|---|
| `selfhost/launcher.c` CLI, file I/O, temp sinks, watchdog | Themis CLI and syscalls; allocator quota; optional external supervisor; direct output write/rename |
| C startup object | Compiler-emitted startup code and module metadata |
| Rust host runtime archive and its 69 symbols | Themis embedded runtime implementing the same internal contracts, then a versioned reduced surface |
| Three bootstrap output sinks | Direct compiler file output; not a language capability |
| LLVM, clang, as, ld, codesign invocation | Direct AArch64 encoder, branch/call patching, Mach-O writer and ad-hoc signer |
| Stage0 `themis-lower`/`themis-build`/`tir-check` | Themis front end, checker, TIR-to-machine backend and optional in-process checks |
| Stage0 `themis-modules` import merge | Themis module loader and whole-program merge |
| Rust `pthread` watchdog and `SIGALRM` wall clock | Single-threaded compiler with allocator quota; timeout via an external supervisor if required |
| `Security`/`CoreFoundation` for TLS | Tier B allowlisted OS services, or Tier C pure-Themis TLS |
| TIR verifier at compile time | Optional offline audit; self-contained compiler's own internal consistency checks |
| Runtime task worker pool in `scheduler.rs` | Tier B OS thread service or Tier C cooperative/OS-thread scheduler in Themis |
| Runtime filesystem, process and network code in `macos.rs` | Themis syscall layer and capability checks |

The standard library does not disappear: it is Themis source. What disappears is its dependency on a Rust host runtime. The output sinks are a special case: they are compiler tooling that accidentally sits in the published host-symbol set; the self-contained compiler should not need them, and their removal from the published ABI is a separate versioning decision.

### 2.7 Audit snapshot and uncertainty

The audit was performed on the working tree at revision `8c32f23` with uncommitted work from other stream agents in `selfhost/`, `compiler/crates/{parser,typeck,tir,tir-lower,modules,llvm/bin}`, `host-runtime`, `std` and tests. The counts above are a snapshot for planning; they can move while those streams land. The design does not depend on a particular count except:

- the 69-symbol boundary is the ABI 0.6.0 set and must be reconciled with any new symbols added before R9.2;
- the self-compile TIR instruction/type subset is expected to grow as the front end completes R6.6 and imports;
- R6 acceptance is a working-record figure, not a completed release claim.

The stage0 binaries used for the TIR count were the build at that snapshot. R9 tests must pin their own oracle revision and record it; the current tracked result files are not a frozen oracle.

## 3. Architecture options and tradeoffs

### 3.1 AArch64 code generation and Mach-O emission

| Option | How it works | Allowed in released compiler? | Assessment |
|---|---|---|---|
| A. Direct in-process encoder and Mach-O writer | TIR is lowered to a machine IR, selected to AArch64 instructions, laid out, encoded and written as a Mach-O; internal calls are patched in process; the signature is computed in process | Yes; recommended | No external toolchain; full control of TCB, determinism and signing; the main implementation cost is the backend itself. |
| B. Emit assembly and invoke system `as` and `ld` | Text assembly is assembled and linked by Apple tools | No | Violates the rule: the released compiler would depend on external assembler and linker implementations in another language. `as`/`ld` also hide object layout, relocation and signature decisions. Seed only. |
| C. Emit LLVM IR and bundle LLVM libraries | Compile the LLVM library into the compiler | No | Makes LLVM part of the compiler TCB and runtime; large binary and build complexity; still an external backend in another language. |
| D. Transpile to C and invoke clang | Emit C and compile it | No | Depends on a C compiler and C runtime; not self-contained. |
| E. Emit bytecode and embed a VM | Compile to a bytecode and bundle an interpreter | Not for the native V1 target | Keeps a run-time interpreter and does not satisfy the native ABI profile or native conformance suites. Could be a debug/transitional artifact, not the R9 end state. |
| F. Emit relocatable objects and invoke system `ld` | Separate compilation with platform linker | No for external `ld` | A whole-program direct image avoids a linker. An in-process linker for future separate compilation is possible, but not required for self-containment. |

**Recommendation:** Option A, with the following shape.

1. Keep the typed front end and TIR target-independent. Add a structured in-memory TIR and lower it to a small machine IR with virtual registers, basic blocks, explicit stack slots and ABI-aware call lowering.
2. Select AArch64 instructions from the machine IR. Start with a correctness-first stack-slot allocator; add linear-scan register allocation after the ABI and trap behavior are stable. The ABI contract is [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md): AAPCS64 with Apple's divergences, 16-byte stack alignment, `x0`-`x7` integer arguments, `x0`/`x1` results, fat `Text` `{ptr,len}`, record and sum layouts, and the declared trap behavior.
3. Encode instructions directly as 32-bit words. The first backend needs integer arithmetic, comparisons, branches, calls and returns, stack frames, loads/stores, `adrp`/`add` page addressing, `svc` for syscalls, and trap instructions. Floating point, atomics and vector operations follow the corpus order. Unsupported operations are rejected with a diagnostic; they never fall back to stage0.
4. Lay out and write the executable directly: Mach-O header, segments and sections, load commands, code and data, entry point and signature. Whole-program lowering resolves internal calls and data references before emission; there are no external symbols and no dynamic fixups. The compiler does not call `ld`.
5. Emit the ad-hoc code signature in process. The compiler must not call `codesign`. The spike shows the required bytes are small and deterministic; section 5.1 lists the observed fields.

**Backend scope by stage:**

| Scope | Instruction kinds | Type kinds | Evidence target |
|---|---:|---:|---|
| DB-1.0/native source corpus | 4 (`binop`, `call`, `const`, `let`) plus `return` | `i64` | 14 source cases, WP-27 TIR fixtures, exit/status agreement with stage0 |
| Selfhost TIR subset (self-compile) | 15 plus 5 terminators | 7 (`text`, `i64`, `record`, `allocator`, `bool`, `unit`, `option`) | `C1` compiles its own source; `C1 == C2` |
| Full V1 native tier | 53 plus 5 terminators | 22 | Full native corpus, ABI suite, stdlib and V1 acceptance subset |

The self-compile subset includes records, `Text`, allocator parameters, options and calls; those are the hard ABI pieces in the small subset. The full V1 set adds enums, patterns, bytes, function values, atomics, capabilities and regions, and should be staged by corpus coverage rather than implemented speculatively.

**Why invoking `as`/`ld` violates the rule.** The owner requirement is about the implementation and execution chain, not only about whether a binary is statically linked. An in-process front end that shells out to an assembler, linker or compiler still needs another implementation language to finish a program. It also needs a toolchain installed, makes the compile path sensitive to tool versions and paths, and moves code layout and relocation decisions outside the Themis TCB. The system tools are an OS-shipped toolchain, not an OS runtime service; the [production TCB manifest](tcb-manifest.production.json) models LLVM as an explicit member. For the released compiler, `as`, `ld`, `clang` and `codesign` must therefore be absent. The stage0 seed is different: it is allowed to use them once to produce `C0`; it is not allowed to be part of the released compiler.

**Observed macOS Mach-O requirements (details in section 5.1):**

| Requirement | Observation on macOS 27.3.1, arm64 |
|---|---|
| Executable type | `MH_EXECUTE`, CPU `arm64`, flags `MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE` (`0x200085`) |
| Loader | `LC_LOAD_DYLINKER` naming `/usr/lib/dyld` and `LC_MAIN` with an entry offset are required. No-dyld static images, including `LC_UNIXTHREAD` and `ld -static` output, are rejected even with a valid signature. An unsigned image is rejected. |
| Segments | `__PAGEZERO` of 4 GiB; `__TEXT` at `0x100000000`, read/execute, file offset 0, file size and virtual size aligned to 16 KiB, `__text` section flags `0x80000400`; `__LINKEDIT` read-only containing the signature. |
| Load commands | `LC_BUILD_VERSION` (platform macOS; kept for policy and forward compatibility), `LC_LOAD_DYLINKER`, `LC_MAIN`, `LC_CODE_SIGNATURE`. No `LC_LOAD_DYLIB` for a Tier A0/A1 binary. |
| Signature | `LC_CODE_SIGNATURE` pointing into `__LINKEDIT`; `CSMAGIC_EMBEDDED_SIGNATURE` SuperBlob with a CodeDirectory v`0x20400`, ad-hoc flags `0x2`, SHA-256, 4096-byte hash pages, identifier, code limit, code hashes and `execSeg` fields. `codesign --verify` reports `valid on disk`. |
| Kernel behavior | An unsigned dyld image is killed with status 137. A no-dyld static image with a self-emitted valid ad-hoc signature is killed with status 137. `ld -static` output re-signed with `codesign` is also killed with status 137. |
| Entry | `dyld` calls the `LC_MAIN` entry with `argc` in `x0`; a probe with three arguments exited with 4. The startup must verify `argv` and the environment argument registers before relying on them. |

The Mach-O writer must therefore emit loader metadata even though no library is imported. "No other runtime" does not mean "no dynamic loader": it means no runtime other than the OS loader and kernel. The loader is not a language runtime and does not implement Themis semantics.

**Code signing and entitlements on macOS.**

- Every `arm64` executable must carry at least an ad-hoc signature. The compiler emits it; `codesign` is not invoked. The identifier and the hashed pages are deterministic; there is no timestamp or path in the signature. The spike's two builds are byte-identical.
- Tier A0/A1 needs no entitlements: syscalls, files, sockets and process exit do not require them. It also does not need the hardened runtime. It does not use JIT, so no JIT entitlement is required.
- Tier B apps that link OS frameworks remain ad-hoc signed. Library validation and OS frameworks need no team entitlement for ad-hoc local execution. If a future capability used JIT, the hardened runtime and `com.apple.security.cs.allow-jit` would become a separate, explicit profile; neither is in scope.
- Ad-hoc signing is not notarization and has no team identity. A downloaded artifact that carries a quarantine attribute may be blocked by Gatekeeper; notarization is a distribution step, not a compiler runtime dependency. The self-contained claim is about execution after the artifact is present on the machine, not about bypassing distribution policy.
- Signature errors are fatal: a modified page or an unsigned artifact is killed before user code runs. Tests must include a tamper case and a check that every release artifact has a valid signature.

### 3.2 Self-contained minimal runtime

The runtime is Themis source compiled with the program. It is not a separate archive and is not loaded from the filesystem. It has two parts: code emitted by the compiler for startup and low-level operations, and Themis library code that implements the language services.

**Compiler-private low-level surface.** The public language does not gain a syscall syntax. The runtime is written against a closed set of compiler intrinsics: `syscall` (number and integer arguments to the Darwin syscall ABI), raw memory load/store with explicit width and alignment (including volatile and atomic forms), a trap instruction and a frame or stack primitive if needed. These intrinsics are available only to the privileged runtime module, checked by the front end and lowered directly by the backend. The TCB includes their lowering. User code reaches the OS only through declared capabilities and the standard library. This keeps the runtime in Themis while avoiding a hidden C shim.

**Startup.** The compiler emits a `_start`-equivalent entry at `LC_MAIN`. It receives `argc` in `x0` (verified) and expects `argv` and the environment vector in the following registers (to verify). It records the process snapshot, calls runtime initialization and the root grant provisioning, calls the module's `themis_main`, calls finalization and exits through the exit syscall. The C startup object and `_main` are not required. The module metadata record (`entry_grants`, provenance, module data) is emitted as read-only data in the image and passed to initialization by the startup code. The ABI entry and exit rules remain unchanged; the ABI's startup-object wording needs an additive update for a compiler-emitted startup (section 6).

**System calls.** The minimal Darwin syscall set for the compiler and core runtime is shown below. Numbers are from the macOS SDK header for `arm64`; a target layer must validate them for the minimum OS version. They are examples of the OS dependency, not a new specification.

| Service | Darwin syscalls (number) | Used for |
|---|---|---|
| Process exit and identity | `exit` (1), `getpid` (20), `getuid` (24), `geteuid` (25), `kill` (37) | Exit status, process identity and terminate capability |
| File I/O | `open` (5), `read` (3), `write` (4), `close` (6), `lseek` (199), `stat` (188), `fstat` (189), `getdirentries64` (344), `mkdir` (136), `unlink` (10), `rename` (128), `ftruncate` (201) | Compiler source/output I/O and filesystem capability |
| Memory | `mmap` (197), `munmap` (73), `mprotect` (74) | Heap, arena and stack growth; no `malloc` |
| Time and entropy | `gettimeofday` (116), `getentropy` (500) | Clocks, log timestamps and random |
| Sockets | `socket` (97), `bind` (104), `listen` (106), `accept` (30), `connect` (98), `sendto` (133), `recvfrom` (29), `shutdown` (134), `poll` (230) | Network capability; DNS and TLS on top |
| Process creation | `fork` (2), `execve` (59), `wait4` (7) | Only for a `run` convenience or process capability; never for the compile path |

The emitted target prototype now exercises `write` (4), `exit` (1) and `mmap` (197); the bootstrap driver runtime additionally exercises `open` (5), `read` (3) and `close` (6) for file I/O. Error-return handling remains minimal (the prototype does not yet define a complete carry/error convention or negative-errno mapping); R9.2 must make syscall error returns and tests complete before the compiler can run fully on the runtime.

**Memory and allocation.** The runtime replaces `std::alloc` and the Rust allocator ledger with a Themis allocator. The first version can use `mmap` for large blocks, a bump/arena path for region allocations and a simple free list for general allocations. It must implement explicit allocator handles, arena scoping, alignment, checked allocation with the declared status codes, memory quotas and the fail-fast path. The compiler's self-compile peaked at 1.75-2.04 GB RSS with the Rust runtime and a 12-14 s wall time at the recorded revision; a Themis allocator and Themis `Text` operations must be measured against that budget. The first target is not "as fast as Rust"; it is to complete self-compile under the declared memory limit and timeout with stable, reproducible results. Arena allocation and streaming output are the main mitigations.

**Text and Bytes.** `Text` remains the ABI fat value `{ptr,len}`. Literals can live in the read-only image; concatenation, slicing and integer-to-text conversion allocate through the allocator; `text_byte_at` and length are runtime operations; `Bytes` conversions and equality follow the TIR and stdlib contracts. The host-buffer symbols (`buf_*`) become the embedded runtime's zero-copy bridge; the callers, lifetimes and fallbacks in [zero-copy host buffers](zero-copy-host-buffers.md) still apply. The compiler's own subset needs `text_len`, `text_concat`, `text_byte_at`, `text_slice`, `byte_text` and record operations; these are the first runtime paths to implement.

**Panics and traps.** `themis_rt_panic` is implemented in Themis: it formats the runtime-check record, writes it to standard error with the `write` syscall and terminates by the declared mechanism. The native tests expect trap cases to die with `SIGTRAP` and print one runtime-check line; the backend must emit a trap instruction (for example an AArch64 breakpoint) and the runtime must not rely on `abort` or `SIGABRT` from libSystem. Panic paths must be tested under the same signal and stderr contract as stage0.

**Capabilities.** The embedded runtime owns the handle table, root grants, attenuation/derivation and revocation. The compiler emits the checks at the declared boundaries and embeds the entry grants in module metadata. No ambient authority is introduced: the startup provisions only the declared root grants, and a missing capability returns the declared error before any OS call. The capability behavior in the current Rust runtime is the reference for the Themis implementation.

**Filesystem, process, clocks, log and random.** These are thin Themis layers over syscalls plus capability checks. `process_init` captures `argc`/`argv`/environment from startup; `process_args`, `process_env`, `process_identity` and `process_terminate` follow the stdlib contract. `random` uses `getentropy`; clocks use the OS time syscalls; `log_write` writes to the declared sink with the declared severity format. The compiler's own CLI only needs file read/write, process arguments, a clock and exit; it does not need network, TLS, tasks or capabilities beyond its own entry.

**Tasks.** The current scheduler uses a Rust worker pool with work stealing, cancellation, deadlines, quotas and join semantics. A self-contained implementation has three options:

1. **Tier B OS thread service:** allow `libSystem` for `pthread`-style threads in apps that declare the task capability. This is an OS service, not a language runtime, but it is a dylib dependency and weakens the Tier A claim for those apps.
2. **Raw thread creation:** Darwin exposes `bsdthread_create` (360) and related private interfaces. They are not a documented stable public ABI; using them makes the runtime fragile across OS versions and adds low-level risk.
3. **Tier C scheduler in Themis:** a cooperative scheduler with explicit yields is implementable over a single thread, but does not provide the current parallel worker-pool semantics; a parallel scheduler still needs an OS thread primitive. A pure-Themis parallel scheduler over documented syscalls is not available on macOS.

Recommendation: keep the compiler single-threaded; for V1 applications, declare tasks as Tier B with a named OS thread service, while R9.5 evaluates whether the cooperative subset is sufficient for the declared V1 task semantics. Do not promise a zero-dylib parallel scheduler until a stable thread primitive or an accepted cooperative contract exists. The ABI's five task symbols can keep their signatures over either implementation.

**Network, DNS and TLS.** Sockets can be implemented over the syscalls in the table. DNS can be implemented as a pure Themis resolver client (UDP/TCP to the configured resolver, `/etc/hosts` parsing) or through the OS resolver; the current `std.net.dns` bindings use the host resolver. TLS and certificate verification are the difficult case: the current implementation uses macOS `Security`/`CoreFoundation` (SecureTransport and SecTrust) with the declared verification mode. Tier B keeps that OS service for TLS apps. Tier C would require a TLS 1.2/1.3 implementation, X.509 path validation and the cryptographic primitives in Themis; that is a substantial, security-sensitive project and is not in R9.0 to R9.7. The compiler binary itself never uses TLS or the network.

**Standard library.** The 27 modules stay Themis source. The 19 modules with host bindings are rebound to the embedded runtime through the same internal symbols initially. The eight pure-Themis modules need no change. The three output-sink symbols are removed from the compiler's path and become a compatibility question for the published ABI. If the internal runtime surface is reduced or renamed, the ABI and `std/host-bindings.json` need a versioned update; keeping the 0.6.0 signature set as an embedded compatibility layer is the lower-risk transition.

**Minimum runtime for the first fixed point:** startup, exit, write (stderr), `mmap`/`munmap`, a general allocator and arenas, `Text` length/concat/byte/slice/byte-to-text, record payloads, panic/trap, module metadata, `process_init` and the capability handle stubs needed by the compiler. The compiler's own TIR does not use tasks, TLS, network or filesystem symbols directly if its CLI is rewritten around the new I/O layer; the legacy stage0 seed still uses the old runtime. R9.2 builds this minimum, then R9.4 and R9.5 grow it.

### 3.3 Module loader and linking

| Option | Description | Assessment |
|---|---|---|
| Whole-program merge | Resolve all imports, verify visibility and interfaces, merge reachable modules into one Themis program with unique symbols, compile one executable | Recommended first. No linker, no object format, no dynamic loader. Matches the current stage 2a merged-lowering model. |
| Separate compilation with an in-process linker | Emit relocatable objects or an internal object format, resolve external references and patch a final image in process | Later optimization for incremental builds and package caching. More work; not required for self-contained compilation or full V1 semantics. No external `ld`. |
| External `ld` | Link objects with the system linker | Rejected for the released compiler for the same reason as the assembler. |
| Native dynamic loader | Load and replace modules at run time with generation IDs and dispatch slots | A different runtime tier. The build plan places in-process replacement on the validated bytecode VM (L4); the AOT native tier does not implement it. Keep out of R9 unless separately scoped. |

**Recommendation:** whole-program static modules first. The current Rust stage 2a implementation in [`themis-modules`](../../compiler/crates/modules/src/lib.rs) already defines the semantic model: explicit imports, strict visibility, deterministic graph resolution with duplicate/missing/self/cycle diagnostics, canonical `themis.module_interface.v1` records with hashes, and merged lowering. R9.6 ports that model to Themis and resolves all reachable modules before code generation. The compiler's own source can remain a single composed aggregate (the existing build_selfhost composition) until the Themis front end itself supports imports; user programs need the module loader earlier.

For the compiler backend, whole-program means all functions, data, string literals and capability grants are in one image. Internal calls are direct branches or patched PC-relative calls; there are no unresolved symbols and no GOT/PLT. If separate compilation is added later, the object format and linker must be defined and tested as part of the compiler; they cannot be delegated to `ld`.

Dynamic module loading, D-13 generation migration, `load`/`unload` markers and the supervisor are not part of the native AOT V1 claim. The current selfhost front end emits those markers only as unsupported/structured TIR and the stage0 native backend does not execute them. The self-contained compiler should either keep the same declared boundary or include a separate, funded native-loader design. It must not silently claim D-13 reload support because the embedded runtime is present.

### 3.4 Bootstrap chicken and egg

The bootstrapping problem is that a Themis compiler must produce itself before it can be trusted without stage0. The staged answer is:

```text
stage0 (Rust + LLVM + host runtime + clang)
   |  builds the new compiler source, which includes the new backend and the
   |  embedded runtime source as data; stage0 uses the legacy runtime only to run C0
   v
C0  (transitional seed compiler; not self-contained; not released)
   |  compiles compiler + runtime + std with its own new backend
   v
C1  (first self-contained compiler; Tier A0)
   |  compiles the same source with its own backend and embedded runtime
   v
C2  (self-compiled; must equal C1)
   |  compiles the same source again
   v
C3  (fixed point check)
release: C2 (or C1 when C1 == C2); stage0 and C0 are removed
```

Why this shape:

- Stage0 does not need to learn the new runtime or emit the new startup. It only has to compile `C0` from the new Themis source. The new backend is ordinary Themis code; the runtime source is data for `C0`, not code that stage0 must execute. This keeps the seed boundary small and avoids teaching the Rust/LLVM backend about syscalls or embedded runtimes.
- `C0` must be able to compile itself? No. It must compile the compiler source (front end, checker, backend) plus the runtime source into `C1`. Its own execution still uses the legacy runtime. That is enough for the first self-contained artifact.
- `C1` is the first artifact that must satisfy Tier A0: it contains its own backend and runtime and does not link the legacy runtime, launcher or stage0. `C1` then compiles the same source to `C2`; byte-identical `C1 == C2` is the self-hosting fixed point.
- `C0` is in the TCB for `C1`. Its build from stage0 and its hash must be recorded. The fixed point does not remove trust in `C0` or `C1`; it only shows that the Themis compiler can reproduce itself from source once the first self-contained binary exists.
- A future rebuild from source may start from a published self-contained compiler or a pinned self-contained seed. That seed produces only the first artifact, exactly as `C0` did. Stage0 can remain as an optional oracle but is not part of the release build.

The main bootstrap risk is that `C0` must be buildable by the unmodified stage0 toolchain. The current selfhost compiler is already built by stage0 with a raised recursion budget; the new compiler source will be larger. If stage0 cannot compile `C0` without changes, the allowed fix is a seed-only build change; it must not become a run-time dependency. The seed build is allowed to be slow and memory-heavy; `C1` is the artifact whose self-contained behavior is claimed.

### 3.5 Architecture portability

macOS `arm64` is first because the ABI profile, native corpus, stage0 and current test evidence target it. Portability is a target-layer problem, not a reason to weaken the architecture:

- Keep the front end, typed IR, TIR and module semantics target-independent.
- Isolate target-specific code behind a target interface: instruction encoder, ABI lowering, object/image writer, startup convention, syscall layer, loader metadata and signing.
- macOS `arm64`: Mach-O, dyld and `LC_MAIN`, ad-hoc signature, 16 KiB segments, Darwin syscalls, AAPCS64 with Apple divergences. This is R9.
- Linux `aarch64` later: ELF64 with a static entry point (the kernel starts `_start` with `argc`/`argv` on the stack), no dyld and no code-signing requirement, Linux syscall numbers and ABI conventions, `clone`/futex or a declared libc service for threads. This needs a separate ABI profile and runtime target layer; it is not an R9 exit criterion.
- x86_64 and other targets are later still. Do not add them to the backlog until the `arm64` backend is proven by the fixed point.

The compiler's IR and backend should not bake in Mach-O page constants, dyld or Darwin syscall numbers outside the target layer. A portability review at R9.7 should be able to point to exactly one target module per platform.

### 3.6 Trust, verification and TCB consequences

The current TCB is recorded in [tcb-manifest.production.json](tcb-manifest.production.json): 18 members at the snapshot, including `themis-llvm`, the pinned LLVM toolchain and passes, `themis-tir-lower`, `themis-tir-opt`, `themis-verify`, `themis-vm` and the module loader. Its assumption records include seed compiler, host toolchain, OS, hardware and cryptography. The native build path also relies on the host-runtime archive, the C launcher and the C startup object described in the ABI and `build.rs`.

The self-contained target changes both the member list and the trust story:

| Area | Current | Self-contained target |
|---|---|---|
| Code generation | `themis-llvm`, pinned LLVM/clang | New Themis AArch64 backend, encoder, Mach-O writer and signer; no LLVM for released artifacts |
| Runtime | Rust host-runtime archive plus `Security`/`CoreFoundation` | Themis embedded runtime, syscalls for core; Tier B OS services for TLS/tasks only if declared |
| Startup | C startup object compiled by clang | Compiler-emitted startup and metadata |
| Front end | Selfhost Themis front end for a subset; stage0 Rust full front end | Themis front end for the declared language; stage0 remains oracle during transition |
| Module linking | Rust stage 2a merge; selfhost no imports | Themis whole-program module loader and merge |
| TIR verification | `tir-check`/`tir-verify` in gates | Optional offline audit; not a run-time or release dependency |
| Seed | Stage0 is trusted and pinned | `stage0` builds `C0`; `C0` builds `C1`; both are recorded and then removed; release is `C2`/`C3` |
| OS services | Frameworks linked for executable builds | Tier A needs none; Tier B allowlist is explicit and per capability |
| TCB manifest | Includes LLVM and verifier members for the current path | New members: Themis front end, checker, backend, encoder, Mach-O writer, signer, embedded runtime, startup, module loader, and the `C0` seed chain; LLVM, clang, host runtime and launcher retired from the release path but retained for the oracle |

Consequences:

- The fixed point and the R9 corpus are evidence about behavior, not a proof of compiler correctness. The new backend, allocator, runtime and signer become trust-critical and must be reviewed and tested as such.
- `C0` is in the TCB for `C1`; its build recipe, hashes and the stage0 revision must be recorded. A reproducible `C0` is desirable but not a prerequisite for proving that `C1` is self-contained.
- Diverse double-compiling is still needed for a compiler-correctness claim. During transition, the stage0 path (Rust front end, LLVM backend) and the new path (Themis front end, Themis backend) can compile the same corpus and be compared; that is a useful independent check, not full DDC. After the release, the TCB review should include an independent rebuild and comparison.
- Loss of the TIR verifier from the compile path reduces one assurance layer unless the compiler performs equivalent internal checks. R9.6 should decide which TIR obligations the Themis compiler re-checks in process and which remain declared runtime checks. The independent verifier can still audit optional TIR output, but it must not be required for a release compile.
- Tier B libraries are part of the TCB for the capabilities that use them. The cryptographic assumption record continues to apply to TLS. Tier A avoids that addition for the compiler and for core apps.
- The ad-hoc signature protects against accidental corruption through the kernel's hash checks; it does not establish a developer identity or notarization. The compiler's `--version`/provenance and release hashes are the identity mechanism for the toolchain.

## 4. R9 staged migration

R9 is a new track; existing R1-R6 labels remain front-end coverage labels. The stages below are ordered for evidence, but R9.1 and R9.2 can run in parallel, and R9.4/R9.5 runtime work can begin as soon as the internal runtime interface is frozen. R9.6 depends on the module import design and on R6 full-language coverage; it is the long pole for a full V1 claim, not for the first self-contained subset compiler.

| Stage | Scope | Depends on | Measurable exit criteria | Can start before/parallel to R6/imports? |
|---|---|---|---|---|
| R9.0 | This design, dependency contract and Mach-O feasibility spike | None | Design accepted; spike evidence in section 5.1 reproduced: an emitted Mach-O with no `LC_LOAD_DYLIB`, raw write/exit, valid ad-hoc signature, exit 42, deterministic bytes. This note adds no tracked implementation code; a prototype may live under `selfhost/backend/` in a separate task. | Yes; complete as a spike. |
| R9.1 | Direct AArch64 encoder, machine-IR lowering and Mach-O writer for DB-1.0 and the selfhost TIR subset; no external assembler/linker/signer | R9.0; current selfhost front end and TIR schema | 14 DB-1.0 source cases and the WP-27 TIR fixtures compile from TIR and run with the same exit/status as the stage0 oracle; two builds are byte-identical; emitted binaries have no `LC_LOAD_DYLIB` and no undefined symbols; compile path invokes no external tools. | Yes. Independent of R6.6 and imports; uses the current subset. |
| R9.2 | Themis runtime core, compiler-emitted startup and self-I/O: syscalls, `mmap` allocator/arenas, `Text`/`Bytes`, panic/trap, module metadata, argv/env, file read/write and output rename; compiler CLI ported off the C launcher; C startup replaced in produced artifacts | R9.1 backend; ABI 0.6.0 contracts | Runtime tests pass for alloc/Text/bytes/panic/startup/argv/file I/O; a stage0-built `C0` (still executing on the legacy runtime) emits raw Mach-O apps that run with the embedded runtime and without `libthemis_host_runtime.a`; the compiler CLI runs with the embedded runtime and has no launcher; compiler memory quota and wall behavior are documented. | Yes; core runtime and CLI I/O can proceed in parallel with R6/imports. |
| R9.3 | First self-contained compiler and fixed point | R9.1, R9.2 | `C0` (built by stage0) compiles compiler + embedded runtime to `C1`; `C1` runs with stage0, clang, ld and `C0` removed; `C1` compiles itself to `C2`; `C1 == C2` byte-identical and `C2` builds `C3` with the same hash; self-compile completes under the declared memory/time budget; `C1` has no `LC_LOAD_DYLIB` and no host-runtime symbols. | Yes for the subset. R6.6/imports are not prerequisites. |
| R9.4 | Core capability runtime: filesystem, process, capabilities, clocks, log, random, module metadata; standard-library rebinding | R9.2, R9.3 | The declared standard-library fixtures for memory, fs, process, capability, clock, trace, random and introspection pass on self-contained binaries; no Tier B dylib is needed for these; ABI/internal-symbol compatibility is recorded. | Yes; can run in parallel with R6/imports; no network/TLS dependency. |
| R9.5 | Tasks, network, DNS and TLS capabilities; choose Tier B OS services or Tier C pure Themis; compiler remains A0 | R9.2, R9.4; owner decision on OS-service allowlist and TLS/task claim | Task/network/HTTP/TLS fixtures pass on produced binaries; dependency manifest lists exactly the allowed OS services; the compiler binary remains no-dylib; if Tier C is required, the pure TLS/crypto and scheduler plan has its own milestones and review. | Partly now: design and syscall/socket layer can start; full exit waits on Tier/TLS decision and R6/imports only where the corpus uses them. |
| R9.6 | Imports, whole-program module merge, full V1 front end/checker, diagnostics and spans; compile the V1 native corpus and stdlib | R9.1-R9.5; imports design and stage 2a model; R6.6 and remaining front-end coverage | The V1 native corpus, import fixtures and the declared standard-library suite pass with the Themis front end, checker, module loader and backend; stage0 oracle differences are zero or declared; diagnostics and exit classes match the declared corpus; no external TIR verifier or stage0 in the release loop. | Module resolution and import parsing can start from the stage 2a design now, but the full exit waits on R6.6 and the V1 corpus. |
| R9.7 | Full self-contained V1 release, post-V1 boundary, TCB revision and independent audit | R9.6 | `C2`/`C3` release; clean-VM test; artifact audits; fixed point; pure or declared Tier B capability profile; TCB manifest, provenance, docs and independent audit accepted; stage0 and legacy runtime removed from the release path; declared non-claims recorded. | Final stage after R6/imports. |

**Oracle and differential testing during transition.**

- Pin a stage0 binary set and record its revision and hashes. The current tracked `RESULTS.*` files are not a frozen oracle; the R9 suite must carry its own oracle record.
- For every corpus input, compare: accepted/rejected status and diagnostic class; TIR canonical hash where both front ends support the input; native exit status or trap signal and the runtime-check record; and, once the new backend is stable, behavior of `C0`/`C1` outputs against the stage0-built app under the same ABI.
- Differences caused by known front-end gaps (R6.6, imports, diagnostics parity, spans) are tracked as open items, not suppressed. A difference in acceptance or exit status for a feature claimed by R9 must fail the stage gate.
- Stage0 is used as a build oracle and for differential behavior, not as a runtime in the release loop. Tests that require stage0 are marked as oracle tests; release tests run without it.
- Keep the old suite runnable for the transition, but add an R9 suite that builds and executes self-contained artifacts and audits their Mach-O and dependency properties. The R9 gate must not pass by falling back to stage0 when the new backend cannot compile a construct.

**Artifact audits.** The R9 suite should parse the produced Mach-O itself or use `otool` only as an audit tool (not inside the compiler). It records: load commands, `LC_LOAD_DYLINKER` path, `LC_LOAD_DYLIB` absence or allowlist, `LC_CODE_SIGNATURE` presence and validity, undefined symbols, segment sizes/page alignment, entry point, and whether the compile path launched any process. The audit is evidence about the artifact, not a runtime dependency.

**Acceptance toolkit.** The independent stdlib-only audit tool is [`scripts/audit-selfcontained.py`](../../scripts/audit-selfcontained.py); usage, checks and limits are in [`tests/selfcontained-audit/README.md`](../../tests/selfcontained-audit/README.md). It parses Mach-O without third-party dependencies, checks the required load commands and segment layout, verifies the embedded ad-hoc signature and `codesign --verify --strict`, checks tamper rejection, scans source and artifact strings for external tool invocation, and runs a clean-environment compile+run harness. R9.1 uses `audit` on backend outputs; R9.3 uses `compile-run` on `C1`/`C2`; the toolkit `self-test` builds its own synthetic signed fixtures. Its limits are recorded in that README: `PATH` stripping is not a clean VM, the scans are lexical heuristics, and passing the toolkit is not full R9 acceptance.

**Bootstrap chain verifier.** [`scripts/run_selfcontained_chain.py`](../../scripts/run_selfcontained_chain.py) implements the R9.3 chain protocol. Given a starting compiler (`--c0`), compiler source (`--source`), optional stage0 provenance (`--stage0`) and optional prebuilt `--c1`/`--c2`/`--c3` artifacts, it runs C0 -> C1 -> C2 -> C3 through the contract `<compiler> compile <source> -o <output>`, audits C1, C2, C3 and every produced application with the audit tool, executes applications in a stripped environment, compares expected hashes and application output, and requires C1, C2 and C3 to be byte-identical. It records provenance (tool hashes, git revision and dirty flag, host, input and artifact hashes), graph edges, audits, clean-environment facts and errors, and fails closed on a compile failure, audit failure, forbidden dependency, external tool token, hash mismatch, fixed-point mismatch or output mismatch. Stage0 and C0 audits are seed inputs and non-gating; C1, C2, C3 and applications are strict, and compilers never receive a dependency allowlist. The expected CLI, output and no-tool rules, the clean-VM/clean-env recipe, and the self-test limits are in [`tests/selfcontained-audit/README.md`](../../tests/selfcontained-audit/README.md). The verifier `self-test` uses self-contained mock compilers and a shell C0: it is plumbing evidence only and must not be cited as C1/C2/C3 or release evidence. At this record (274f6d5) the stage0-built Themis C0 driver implements `compile <source.themis> -o <output.macho>` for the extended documented source subset plus the Option A S1 ext2 runtime substrate (file I/O, mutable byte buffer, Text content equality): it produces the same 66,560-byte C1 from `examples/hello.themis` (SHA-256 `647353c1...`), C1 passes the strict audit, and the old chain correctly fails closed at C1 -> C2 because C1 is that hello program, not a compiler. The verifier's `--compile-only` mode records C0 -> C1 and its audit as a green partial result with `mode: compile-only`, `evidence_class: c0-compile-only`, `chain.complete: false`; it never implies a chain. The full chain still has no real C1/C2/C3, no fixed point and no clean VM. The remaining C1 blockers are listed in the selfhost C0 README: the front end rejects the 167 KB combined driver source (independently confirmed: `compile-tir` exits 1 with no TIR), the backend layout caps targets at 6 functions and 16 blocks per function, Text equality is a word compare rather than content equality, the target runtime lacks file I/O and a `themis_main` entry, string building is quadratic, and some match/record corner cases remain. For currency at 0f01a5c (S2) the combined driver source is 179,320 B and stage0 `themis-lower --json` gives 3,130,876 B TIR, 389 functions, 2,631 blocks, a maximum of 46 blocks in one function, 14 record declarations and a maximum of 14 parameters; the 274f6d5 pre-guard source was 178,956 B / 3,129,770 B / 2,628 blocks, b15b8fd's 167,498 B source gave 3,012,388 B / 377 functions / 2,559 blocks / max 46, and the older 111,713 B pre-records snapshot gave 273 / 1,765 / max 36 / 1,594,142 B. All far exceed the 6-function/16-block caps. On 274f6d5 the old driver's `compile-tir` on the 178,956 B source exited 139 (SIGSEGV); S2's >128 KiB guard (driver pin `95cd0fd5...`) now makes the current 179,320 B source exit 1 cleanly with no TIR. The chain report labels its evidence class and always sets `release_evidence` to false; it is an input to the R9.7 audit, not the audit.

**Option A readiness (task-75).** The verifier's `option-a` subcommand implements the owner-approved Option A bootstrap loop: C0' is the stage0-built Option A compiler executable; it runs its own deterministic codegen G on Option A source S to produce C1; C1 -> C2 -> C3 must be byte-identical, strict Tier A0 and audited; C0' is a non-gating seed; `evidence_class` is `option-a-candidate-chain` (or `option-a-c0-compile-only`) and `release_evidence` is false. The expected CLI is `<C0'> compile <source> -o <output>` with argv[1] literally `compile`; target size is not fixed by the chain (S2 emits 16,640-byte fixed `ret 42` targets; later slices may differ). 274f6d5 S1 adds the ext2 runtime substrate and four probes that pass the independent audit (66,560-byte targets, tamper killed, 0 source findings); the 274f6d5 C0 driver pin is 1,372,224 B, SHA-256 `479345e6...`. At S28 (based on ce5982a plus the S28 fix commit) the Option A C0' is the stage0-built `<dir>/option-a-compiler` (1,180,544 B, SHA-256 `53a9a77d...`); source S is 122,507 B / 2,203 lines / 272 functions. S28 fixes three G bugs: `g_if_build` now loads a bare Bool condition slot (`ldr x0,[cs.rv]`) before `cbz` (with g_if_then/g_if_else bases shifted +4), `g_emit_arg`'s large-slot Text fallback uses `add xk, sp, xk` instead of `add xk, xzr, xk`, and the wide layout is shrunk to stride 16384 / maxf 280 (hbase 4,587,536; `__TEXT` 4,718,592; `__LINKEDIT` vmaddr 4,299,685,888 fileoff 4,718,592 vmsize/filesize 49,152; CD 36,963; SB 36,983; sig 49,152; 1,152 SHA pages; target 4,767,744) with `g_match_branch` split into `g_match_branch` + `g_match_branch_mid`. C0' compiles S to C1 4,767,744 B, SHA-256 `c695bc46...`; C1 compiles S to an identical C2 and C2 to an identical C3; C1/C2/C3 pass independent Tier A0 audit (codesign strict, tamper killed -9, 0 findings). The real `option-a` full chain reports PASS, `CHAIN: complete=True fixed_point=True`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, C0 `53a9a77d...`, C1=C2=C3 `c695bc46...`; hello_write/text_concat/call_record_arg/argv_fs fixtures pass. C1 in a stripped env compiles ret42/hello_write/text_concat to audited targets; ret42 `d1ef766a...`, hello_write `0b9da892...`, text_concat `23c75066...`, call_record_arg `60fc232b...` are unchanged, while Bool-variable-if sources changed (argv_fs `695a235c...`, match_slice `4294649e...`, text_abi `42a6b34d...`, match_if_expr `83a73311...`, text_eq `27e52b88...`). S2-S8 suites are green (5/17/23/16/18/21/20), S11 is 14/14. C0' audit is non-gating with 5 expected seed findings. This is candidate-chain evidence only: C0' is stage0/clang-built and `release_evidence` is false. The independent S28 release-grade audit and clean-env qualification (fresh C0' build, real chain, independent Tier A0/codesign/tamper/source-scan audits of C1/C2/C3, stripped-env reproduction with empty PATH and isolated HOME/TMPDIR, 35 clean-env checks, and fixture behavior across all stages) is recorded in [option-a-c1-audit.md](option-a-c1-audit.md) and [RESULTS section 30](../../tests/selfcontained-audit/RESULTS.md). R1-R6 pass; external independent sign-off (R7) and clean-VM/hidden-dependency closure (R8) remain pending; C1 compile-S still peaks at ~2.5-2.7 GB RSS (bump-heap record allocation and string escapes remain). Recommendation: candidate/experimental C1 subset release only, not stable/production/full V1.

**What can start now, before R6/imports finish.**

- The Mach-O writer/signer, startup, syscall layer and a minimal runtime (R9.1/R9.2) against the current selfhost TIR and native corpus.
- The AArch64 encoder and machine-IR lowering for the 15-instruction self-compile subset and the 14 source-level DB-1.0 cases.
- Runtime allocator/`Text`/`Bytes`/panic/startup work, capability handle stubs, file/process services and the compiler's own CLI/syscall I/O.
- The artifact audit, clean-VM harness, fixed-point harness and oracle-pinning infrastructure.
- The module loader design and import parser can be prototyped from the stage 2a model, but full import/MOD semantics and the full V1 front end wait on R6.6 and the import work.

## 5. Feasibility, risks and first proof of concept

### 5.1 Spike results

A throwaway spike was built in `/tmp/selfhost-spike` (not tracked; no repository files were changed) on macOS 27.3.1 (Darwin 27.3.0), Apple silicon (`arm64`). It writes a Mach-O image with `struct.pack`, emits fixed arm64 instructions and an in-process ad-hoc signature, and uses only the `write` and `exit` syscalls. It is not a compiler and does not read Themis source; it proves the publication and loader path only.

Observed result for the dyld variant:

```text
file:      Mach-O 64-bit executable arm64
otool -L:  (no libraries)
nm -u:     (no symbols)
codesign:  valid on disk; satisfies its Designated Requirement
execute:   prints "themis: raw mach-o"; exit status 42
argv probe: invoked with three arguments, exit status 4 (argc in x0)
```

The emitted image is 32,768 bytes in the spike because of conservative padding; the reference pattern can be smaller. Two generations are byte-identical (`sha256 b6a452925428c6e38e94c938c3ab9da7cc0012fb4903f4c7a3a7bad6933ee363` for the hello image at the snapshot). No `codesign`, `clang`, `ld` or `as` was invoked to produce the working binary.

The image uses `MH_EXECUTE` with flags `0x200085`, `__PAGEZERO`, a 16 KiB `__TEXT` with a `__text` section, a 16 KiB `__LINKEDIT`, `LC_BUILD_VERSION` (macOS, minos 14.0), `LC_LOAD_DYLINKER` to `/usr/lib/dyld`, `LC_MAIN` and `LC_CODE_SIGNATURE`. It has no `LC_LOAD_DYLIB`. The signature is an embedded SuperBlob with a CodeDirectory v`0x20400`, flags `0x2` (ad-hoc), SHA-256, 4096-byte hash pages, identifier `themis_out`, code limit and page hashes, and `execSeg` base/limit/flags. `codesign -dvvv` reports `CodeDirectory v=20400 flags=0x2(adhoc)`.

Rejected variants on the same host:

- unsigned dyld image: killed with status 137;
- hand-built no-dyld `LC_UNIXTHREAD` image with a valid self-emitted ad-hoc signature: killed with status 137;
- `ld -static` image whose ad-hoc signature was produced by `codesign` and validates: killed with status 137.

The last two are the important platform constraint: the kernel loader rejects no-dyld/static `MH_EXECUTE` on this `arm64` macOS version even when the signature is valid. The design therefore treats `/usr/lib/dyld` as an unavoidable OS loader dependency. A target that forbids dyld would have to be Linux or another platform, not macOS `arm64`. An `LC_BUILD_VERSION`-free variant also ran on the current host, but the design keeps `LC_BUILD_VERSION` for platform policy and forward compatibility.

A first attempt at the ad-hoc signature used a malformed SuperBlob header and was rejected by `codesign` and the kernel. The corrected structure validates. This is a reminder that the signer is small but exact; it needs its own tests and a tamper case, and it must not be debugged only by running the binary.

### 5.2 Feasibility estimate

The estimates are rough order-of-magnitude planning figures for an experienced compiler engineer, not commitments. They assume the current front end remains the starting point and that the self-compile subset is delivered before full V1 parity.

| Workstream | Estimate (engineer-weeks) | Confidence and notes |
|---|---:|---|
| Mach-O writer, ad-hoc signer, startup, syscall/exit/write proof | 1-3 | High; spike covers the loader path; production hardening and minimum-OS testing remain. |
| AArch64 encoder, machine IR, instruction selection, calling convention and register allocation for DB-1.0 and the self-compile TIR subset | 8-14 | Medium; the 15-instruction/7-type subset is bounded, but records, `Text`, allocator parameters and traps are ABI-heavy. |
| Runtime core in Themis: allocator/arenas, `Text`/`Bytes`, panic, startup, argv/env, file/process capabilities, module metadata | 6-10 | Medium; allocator performance and self-compile memory are the main unknowns. |
| Bootstrap machinery, self-I/O CLI, fixed point, artifact audits, clean-VM tests | 4-6 | Medium; depends on the first two; stage0 seed build needs resource tuning. |
| Filesystem/process/capability/clock/log/random full services and stdlib rebinding | 4-6 | Medium; mostly syscall plumbing once the runtime exists. |
| Import/module loader and whole-program merge in Themis | 6-10 | Medium; stage 2a semantics exist in Rust; the port and interface tests are the work. |
| Tasks/network/TLS: Tier B OS services; plus Tier C pure TLS/crypto and scheduler if required | 6-10 for Tier B; add 15-30 for Tier C | Low for Tier C; TLS 1.2/1.3 and X.509 in Themis is security-sensitive and should be a separate funded track. |
| Full V1 front-end/checker parity (R6.6 traits/impls/generics/coherence, diagnostics, spans, imports) | 12-24+ | Low; depends on the remaining R6 work and the full V1 corpus; this is the long pole for R9.6. |
| **First self-contained subset compiler (R9.0-R9.3)** | **about 20-30** | One engineer, sequential; 3-5 months. Parallel backend/runtime work can shorten the calendar. |
| **Full V1 self-contained with Tier B OS services (R9.4-R9.7)** | **about 45-75** | One engineer, 10-17 months; a small team can compress calendar time, not total work. |
| **Tier C pure TLS/parallel tasks** | **add 15-30** | Not in R9; separate risk and review. |

The key feasibility evidence is that the first fixed point does not require the full V1 language. The selfhost compiler's own TIR subset is 15 instruction kinds and 7 type kinds, and the DB-1.0 source corpus is much smaller. A full V1 backend/checker is a larger, parallel track; the program should schedule the fixed point before full parity and let R9.6 close the language gap.

### 5.3 Risks and mitigations

| Risk | Likelihood / impact | Mitigation |
|---|---|---|
| Backend correctness and ABI coverage (records, `Text`, enum payloads, calls, traps, stack alignment) | High / High | Stage by corpus; use the ABI suite and stage0 oracle; keep a stack-slot fallback until register allocation is stable; differential exit/status tests; trap tests. |
| Runtime performance and memory on self-compile (Rust peaks 1.75-2.04 GB, 12-14 s) | High / High | Arena/bump allocation, direct text operations, streaming output, avoid TIR JSON round-trip; measure and set explicit budgets; optimize only measured paths. |
| Claim ambiguity around OS services (dyld, libSystem, Security) | Medium / High | Tier table in section 0; artifact manifest; no `LC_LOAD_DYLIB` in compiler; owner decision on Tier B; `otool -L` audit; Tier C only if required. |
| TLS/crypto if Tier C is demanded | High effort / High | Keep Tier B OS service for V1; separate Tier C plan; do not write custom crypto without review; declared assumption record. |
| Parallel tasks without a stable raw thread API | High / Medium | Compiler stays single-threaded; Tier B OS thread service for apps or a declared cooperative subset; no promise of zero-dylib parallel tasks. |
| Front-end parity and imports delay R9.6 | High / High | Start backend/runtime/R9.1-R9.3 now; track R6.6/imports as separate workstreams; stage0 oracle; do not make the subset compiler wait for full V1. |
| Fixed point mistaken for correctness; trusting-trust seed | Medium / High | Record seed chain and `C0` hash; DDC/independent rebuild; independent audit; do not claim correctness from fixed point; TCB manifest revision. |
| Dynamic module/D-13 reload semantics | Medium / High if claimed | Keep out of R9 native claim; whole-program static modules; separate native-loader design if required; do not claim reload from the embedded runtime alone. |
| Diagnostics parity and acceptance differences | High / Medium | Differential text/exit tests; registered codes; track known gaps; R9.6 gate requires zero unexplained differences in claimed language. |
| Minimum macOS version differences | Medium / Medium | Test on macOS 14.x and current; LC_BUILD_VERSION; avoid private thread syscalls; record OS assumptions; dyld behavior may vary. |
| Gatekeeper/notarization confusion | Low / Medium | Ad-hoc signature is enough for execution; notarization is distribution; document; no external `codesign` needed for local artifacts. |
| Oracle drift, dirty tree, moving result files | Medium / Medium | Pin stage0 binaries and revision; R9 suite carries oracle record; avoid depending on current tracked RESULTS at runtime. |
| Scope creep to Linux/x86_64 or post-V1 | Medium / Medium | Target-layer boundary; R9 exits only on macOS arm64; defer other targets. |

### 5.4 First proof-of-concept scope (next step after this note)

The spike in section 5.1 proves the executable container, signature and loader path. The next bounded PoC is:

1. Replace fixed instruction words with a table-driven encoder and a tiny machine-IR emitter for a `themis_main() -> Int { return 42 }` program; emit startup, call `exit(42)` and verify the produced binary.
2. Add `open`, `read`, `write`, `close`, `mmap` and `munmap` syscalls; add a bump allocator and a `Text` literal; emit a diagnostic to stderr and a file output.
3. Feed the 14 native DB-1.0 source cases through the existing selfhost front end and a new TIR-to-machine path; compare exit status/traps against stage0.
4. Extend to the self-compile TIR subset (records, `Text`, allocator, option, calls); then integrate into `C0` and attempt the first `C0 -> C1 -> C2` fixed point.

Exit for the PoC is not "the compiler works"; it is: the new backend produces a Tier A1 executable for the declared tiny corpus, with no `LC_LOAD_DYLIB`, no external tool invocation, deterministic bytes and an audit record. That evidence selects the backend design before the larger R9.1 build-out.

## 6. Changes required in stage0 and selfhost

### 6.1 Stage0 (Rust seed)

The design deliberately minimizes stage0 changes:

- **Required:** keep the pinned stage0 binaries available to build `C0` from the new compiler source. Stage0 already parses/lowers the full V1 language, including constructs the new compiler source needs. The build may require the existing recursion-budget adjustment and a longer seed build; it may need a seed-only flag or build script change.
- **Not required:** teaching stage0 about the new runtime, syscalls, Mach-O writer or embedded startup. `C0` uses the legacy runtime; the new backend emits the self-contained `C1`.
- **Oracle:** freeze a stage0 binary set/revision, store hashes, and keep the differential tests. Stage0 remains in the tree as an oracle and a fallback for analysis, not in the released compiler's run or build path.
- **No release use:** no released artifact may be built by stage0. The build gate must reject a release built through the stage0 path.

If `C0` cannot be built by stage0 without a language change, that is a seed-only exception and must be documented; it must not add a runtime dependency. The likely issue is resource budgets or LLVM compile time, not language coverage, because stage0 supports more language than the current selfhost front end.

### 6.2 Selfhost compiler and runtime

The following changes are required in `selfhost/` and the compiler's Themis source (not in this note):

1. **Structured front end output and backend interface.** The current compiler represents TIR as JSON text built with `Text` concatenation. Add an in-memory representation that the backend consumes; keep optional TIR JSON emission for audit. The machine IR can be built directly from the typed IR; the exact split is a design choice.
2. **Imports and whole-program module loading.** Add import parsing, module graph resolution, visibility, interface extraction/hash checks and merged lowering in Themis. Until the compiler's own source uses imports, keep the existing single-file aggregate composition; user programs still need the loader.
3. **Full V1 front end/checker.** Complete R6.6 traits/impls/generics/coherence, the remaining R6/R4 gaps, registered-diagnostics parity and TIR spans/source maps before claiming R9.6. The native backend can be built against the current subset in parallel.
4. **Backend.** Add the AArch64 encoder, machine IR, instruction selection, register allocation, ABI lowering, code and data layout, Mach-O writer, ad-hoc signer, whole-program call patching and trap emission.
5. **Startup and low-level intrinsics.** Emit the startup entry, module metadata, entry grants and the closed intrinsic surface for syscalls, raw memory, atomics and traps. The runtime is Themis code compiled with the program; the compiler embeds or reads the runtime source as Themis source, not a binary archive.
6. **Runtime.** Implement the minimum core first (allocator/arenas, `Text`/`Bytes`, panic/trap, metadata, argv/env, file I/O), then capabilities, process, clocks/log/random, tasks, network and TLS according to the Tier decision. Rebind `std/` host bindings to the embedded runtime; keep signatures stable during transition.
7. **CLI and self-I/O.** Replace the C launcher: parse arguments, read source, write output, rename atomically, print diagnostics and return the declared status using syscalls and the embedded runtime. Remove the dependency on the launcher's watchdog; enforce memory quota in the Themis allocator and optionally use an external supervisor for wall time. `--jobs` may be accepted as a compatibility flag; the compiler can be single-threaded.
8. **Self-host build and test.** Add a build mode that compiles the compiler with its own backend, embeds runtime/std sources as appropriate, records provenance, and runs the fixed point. Add the R9 suite, artifact audit, clean-VM test and oracle comparison.
9. **No hidden fallbacks.** The released compiler must not fall back to stage0, clang or the legacy runtime when a construct or a syscall is unsupported. It must reject with a diagnostic or be declared out of scope.

### 6.3 Standard library and specifications

- **Standard library:** keep the 27 modules in Themis. Update `std/host-bindings.json` only if the internal runtime surface changes; the 19 bound modules should keep their contracts. The eight pure-Themis modules are unaffected. The three output sinks leave the compiler path and should be retired from the published ABI through the normal versioning process.
- **ABI:** THEMIS-ABI-001 needs an additive revision for compiler-emitted startup, `LC_MAIN`/dyld metadata, the embedded runtime as the implementation of the host symbol set, and the eventual removal/reclassification of the bootstrap output sinks. The entry and exit rules and the 69 signatures can remain. Do not change the ABI silently in implementation.
- **Selfhost specification:** THEMIS-SELFHOST-001 should gain the R9 stages, the `C0`/`C1`/`C2` protocol, the artifact dependency contract and the Tier A/B/C claim boundary. The current specification explicitly excludes the backend, host runtime and full language from self-hosting; that exclusion must be revised only when R9 evidence exists.
- **Preservation/TCB:** update the TCB manifest and preservation contract for the new backend, runtime, startup, signer and seed chain; retire LLVM/clang/host-runtime/launcher entries from the released path while retaining them for the oracle. The assumption records for seed compiler, OS, hardware and crypto need review.
- **Documentation:** this note is the design record; link it from the documentation hub when the lead adds the row. No `docs/README.md` edit is made here.

## 7. Non-claims and current status

- No self-contained compiler exists in the tree. The current `selfhost/compiler.themis` is a Themis-authored **front end** for the declared subset (SB-0.1 plus R1-R6); it emits TIR and depends on stage0, LLVM/clang, the C launcher and the Rust host runtime for execution and code generation.
- The current self-hosted fixed point is a TIR fixed point and an object fixed point through stage0. It is not a backend fixed point and does not show that Themis compiles itself to machine code.
- The R9.0 spike in `/tmp` is a hand-emitted Mach-O with fixed instructions and only `write`/`exit`. It is not compiler output, does not read Themis source, does not implement a runtime and is not tracked code.
- The full claim in this note requires R9.1 to R9.7: a Themis backend, a Themis runtime, imports/modules, front-end parity, the fixed point, clean-machine and dependency evidence, and an independent audit. None of that is claimed as delivered.
- No claim is made for Linux, x86_64, iOS, D-13 dynamic module replacement, post-V1 language/runtime coverage, Tier C pure TLS or a zero-dylib parallel scheduler.
- The fixed point and the corpus are not a proof of compiler correctness and not a substitute for an independent audit and diverse double-compiling.
- The counts, timings and existence of files in this note are an audit snapshot of a working tree with concurrent edits; they can change. The dependencies and decisions are the intended record.
- **S36 status note (2027-01-02, candidate evidence only).** The Option A bridge reached its first rich-selfhost milestone: the S36 C1 compiled the **unmodified** `selfhost/compiler.themis` (assembled with a generated 4-function `themis_main` wrapper before the final module `end`) under the guarded 3072 MiB protocol - 15,007,744 B target, SHA-256 `067db3191c81178870aa1eec8db3c165bdd0a6f3bbe8701c13d73aaed5f797c7`, 25.907 s, peak RSS 1,351,106,560 B - and the target passed a Tier A0 audit and a clean-env `check_program` smoke (73 B ok JSON; 548 B `TYP-RETURN-MISMATCH` JSON). This is still **not** a self-contained compiler: the rich compiler's `rt_output_*` sinks are `ret 0` stubs under Option A so `compile_program` TIR production is not claimed; it emits TIR at all only through the stage0/LLVM path; the entry is a generated wrapper; Option A remains an A-0-subset compiler; no C1->C2->C3 rich fixed point (only the 280-tier S fixed point), no clean-VM/external audit. Details: `selfhost/selfcontained/OPTION-A.md` section 40, `tests/selfcontained/OPTION-A-S36-GUARDED-RESULTS.json`, `tests/selfcontained-audit/RESULTS.md` section 39. `release_evidence=false`; R7/R8 remain pending.
- **S38 status note (2027-01-02, candidate evidence only).** S38 lands the approved rich-source checker-safety Patch A (`selfhost/src/50_checker.themis`, aggregate `406,185 B / 6,257 lines / 860 declarations` SHA-256 `c2f1f595...`) so `check_program` is clean on malformed input (`examples/invalid.themis` -> `SYN-EXPECTED-TOKEN`, `neg_string_unterminated.themis` -> `SYN-UNTERMINATED-STRING`, `ret @` -> `SYN-DISALLOWED-TOKEN`; JSON, exit 0, no SIGSEGV; `compile` still `ERROR: SYN` exit 1). The S37 SYN crash was infinite recursion in `ck_stmts` (crash report `recursionInfoArray depth=9003` on an 8 MiB stack); a separate full-source stack limit (depth 27,210 in `ck_line`, "Thread stack size exceeded due to excessive recursion") is fixed Option A-side by `LC_MAIN.stacksize = 128 MiB` for out+wide targets only (`g_out.stack`; non-out+wide targets byte-identical) and a 32 MiB wrapper stream buffer. The new rich target (`15,007,744 B`, SHA-256 `33084585...`, 128 MiB stack) compiles the recorded R6.7 source (`404,716 B` `145363b0...`) to **26,397,790 B** TIR SHA-256 `aea6d736...` = the recorded stage1==stage2 fixed-point TIR digest, and the patched S38 source to `26,433,726 B` SHA-256 `52484409...`; both pass `tir-check --document`. This is still **not** a self-contained compiler: the TIR backend is stage0/LLVM, Option A is an A-0-subset compiler, exports are internal, full V1/imports/stdlib and R7/R8 remain open, rich `coverage.obligations` semantics are unchanged (text_concat/hello_write normalized), compile/check separation is documented (compile mirrors rich `compile_program`, not gated on check), and selfhost records built on the pre-Patch-A source (`145363b0...`, fixed-point TIR `aea6d736...`, object `581d83e0...`, span sidecar `e356442d...`, 447/447, 340/340) are stale pending re-record. Details: `selfhost/selfcontained/OPTION-A.md` section 42, `tests/selfcontained/OPTION-A-S38-GUARDED-RESULTS.json`, `tests/selfcontained-audit/RESULTS.md` section 40. `release_evidence=false`.

## 8. References

- [Themis self-hosted bootstrap, THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md) and the [bootstrap design record](selfhost-bootstrap.md)
- [Self-hosted full-language coverage](selfhost-full-language-coverage.md), [typecheck plan and R6 corpus](selfhost-typecheck-plan.md), [selfhost suite](../../tests/selfhost/README.md)
- [Apple ARM64 ABI profile, THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md)
- [TIR schema, THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md)
- [Preservation contract and TCB, THEMIS-PRES-001](../../spec/preservation/themis-preservation-and-tcb.md) and [production TCB manifest](tcb-manifest.production.json)
- [Standard library, THEMIS-STDLIB-001](../../spec/stdlib/themis-stdlib.md) and [host bindings](../../std/host-bindings.json)
- [Module import resolution](module-import-resolution.md) and [module imports prototype](../module-imports.md)
- [Runtime resource manager](runtime-resource-manager.md), [task scheduler](runtime-task-scheduler.md), [zero-copy host buffers](zero-copy-host-buffers.md)
- [Build plan](../plan/build-plan.md), [documentation hub](../README.md), [DR-ARCH-D11](../decisions/DR-ARCH-D11.md)
- [Selfhost compiler source](../../selfhost/compiler.themis), [launcher](../../selfhost/launcher.c), [bootstrap script](../../scripts/selfhost-bootstrap.sh), [stage0 build driver](../../compiler/crates/llvm/src/build.rs), [host runtime](../../compiler/crates/host-runtime/src/lib.rs), [native suite](../../tests/native/README.md)
