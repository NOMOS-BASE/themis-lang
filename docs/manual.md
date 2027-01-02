# Themis Lang tool and command reference

**Status:** Draft - 0.0.1  
**Version:** 0.0.1  
**Date:** 1 January 2027  
**Authority:** Non-normative reference for the command-line tools built from `compiler/crates/`. Where this reference and a specification differ, the specification governs.

> **Release set 0.10.0 (experimental candidate). The reference describes release set 0.10.0 (2 January 2027), an experimental/candidate MINOR release-set milestone under THEMIS-VERSION-001 §5.1 for the Option A S38 rich compiler candidate and refreshed S38 selfhost records at release baseline HEAD `d5637c46` (S38 implementation `8536f7a4`; `release_evidence=false`; not full V1; TIR backend still stage0/LLVM). The command and output blocks retain the v0.7.0 tool refresh with published TIR schema 0.0.10 (54 instruction kinds; no-import V1 emission 0.0.9; import-using per-module TIR 0.0.10), verifier ruleset `themis-verify.obligations.v3` 0.2.0, `themis-build` `-O0`/`-O1`/`-O2`, grammar artifact 0.0.40 (grammar v1.3) and ABI 0.6.0; release 0.10.0 adds the S38 Option A workflow and the `themis-run` host-memory preflight in section 3.19. No full conformance, cargo or E14 mutation rerun was performed for 0.8.0, 0.9.0 or 0.10.0; the v0.7.0 full records are historical. Release 0.9.0 and earlier remain history in the [CHANGELOG](../CHANGELOG.md); release notes: [v0.10.0](releases/v0.10.0.md). The independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared). Release set 0.10.0 is finalized as an experimental candidate at this commit; the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit.

## 0. Purpose and scope

This manual maps every executable that the compiler workspace builds to the crate that builds it, records the usage line and flags that each binary prints, and gives one runnable example per tool and per workflow.

The manual is generated from the actual behaviour of the release binaries in `compiler/target/release/` on macOS 27.3.1 on Apple Silicon arm64, with Rust 1.101.0 and `/usr/bin/clang` Apple clang 21.0.0. Every command and output block below was run against the tracked tree; the output is the recorded output of those runs. An unknown flag is rejected with the tool's usage or error line.

A binary that does not implement `--help` prints its usage line on an unknown or missing argument instead. This manual records that real behaviour; the "usage" line of such a binary is the string in its error output.

Read this manual together with:

- [Getting started](getting-started.md) for the first build, the example programs and the scope limits.
- [README.md](../README.md) for the document inventory.
- [Themis Lang Documentation Index](../spec/documentation-index.md) for the authority map.

## 1. Tool map

The workspace under `compiler/crates/` has 29 crates. Twenty-three of them build 29 executables; 6 are libraries only (`themis-lexer`, `themis-tir`, `themis-bytecode`, `themis-vm`, `themis-host-runtime` and `themis-diag`, whose command is built by `themis-diag-adapt`). `themis-post` builds `themis-post-run`; the post-0.3.0 additions are `themis-interface` (`themis-modules`), `themis-run` and `themis-run-probe` (`themis-runner`).

| Binary | Crate (`compiler/crates/`) | Purpose | Stage |
|---|---|---|---|
| `themis-parse` | `themis-parser` | Parse a `.themis` source file, optionally canonicalize it or emit diagnostics as JSON. | Front end |
| `themis-check` | `themis-typeck` | Type-check and analyse source files; `--check` sets the exit status on a diagnostic. | Front end |
| `themis-fuzz` | `themis-parser` | Fuzz the parser with a seeded, time-bounded input campaign. | Front end |
| `themis-lower` | `themis-tir-lower` | Lower source to canonical TIR (V1 no-import modules emit 0.0.9; import-using per-module TIR emits 0.0.10) and compute the TIR hash. | TIR |
| `themis-print` | `themis-tir-lower` | Print canonical source from a canonical TIR document. | TIR |
| `tir-check` | `themis-tir-check` | Validate a TIR document against the schema and canonical form; verify fixture hashes. | TIR |
| `tir-opt` | `themis-tir-opt` | TIR optimisation pass, differential corpus run and fuzz driver. | TIR |
| `themis-parallel-analyze` | `themis-tir-opt` | Opt-in, report-only Stage A pure-total TIR analysis for automatic parallelization (`themis.auto_parallel_report.v1`; `auto_spawn=false`, `codegen_enabled=false`). | TIR |
| `tir-verify` | `themis-verify` | Independent verifier: obligation claims, evidence and verdicts. | Verification |
| `themis-llc` | `themis-llvm` | Emit LLVM IR text or the module metadata record from a TIR document. | Native |
| `themis-build` | `themis-llvm` | Build driver: source or TIR to LLVM IR, object, Mach-O arm64 executable and sidecar records. | Native |
| `themis-diag` | `themis-diag-adapt` | Project, unproject and validate schema 1.2 diagnostics in LSP and SARIF form. | Diagnostics |
| `themis-agent` | `themis-agent` | Typed agent interface: JSON request envelope in, JSON response envelope out. | Agent |
| `themis-bench` | `themis-bench` | Agent benchmark harness over the sealed corpus and fixed seed manifests. | Benchmark |
| `themis-lsp` | `themis-lsp` | Language Server Protocol server over standard input and output. | Language server |
| `themis-translate` | `themis-translator` | Translator report generation and validation, TCTL checks and review records. | Translation |
| `themis-policy` | `themis-policy` | Fail-closed promotion policy engine and decision record verifier. | Policy |
| `themis-assurance` | `themis-assurance` | Evidence package validation, effective-status propagation, package hash and mutation reports. | Assurance |
| `themis-pkg` | `themis-pkg` | Package manifest (schema 1.0 and 1.1), deterministic lock, content-addressed store, provenance, reproducible build tools and the `module-table` command. | Packaging |
| `themis-mutate` | `themis-mutate` | E14 V1 mutation campaign runner. | Mutation |
| `themis-runtime-demo` | `themis-runtime` | Runtime evolution fixtures `LOAD-01` to `LOAD-05` and `MIG-01`. | Runtime |
| `themis-supervisor` | `themis-supervisor` | External supervisor: health probes, bounded restarts, retained rollback archives, durable state. | Supervisor |
| `themis-supervisor-stub` | `themis-supervisor` | Worker stub driven by `themis-supervisor` over child-process pipes. | Supervisor |
| `themis-registry` | `themis-registry` | Loopback HTTP/1.1 remote package registry server and client: publish, fetch, verify, yank, list, info, health and shutdown. | Post-V1 registry |
| `themis-dist` | `themis-dist` | Loopback distributed-runtime node server and client: dispatch, cluster, cancel, health, exports, shutdown and config check. | Post-V1 distributed runtime |
| `themis-post-run` | `themis-post` | Post-V1 AST runtime for user-defined effect handlers and detached tasks. | Post-V1 runtime |
| `themis-interface` | `themis-modules` | Extract, hash, workspace-compute and verify canonical `themis.module_interface.v1` records and manifest pins (module-import prototype; release set 0.4.0). | Module imports (0.4.0) |
| `themis-run` | `themis-runner` | Runtime resource wrapper: policy/detection, flags/env/config precedence, pass-through, exit mapping, watchdog and `themis.runtime_resources.v1` run record (release set 0.4.0); `--memory-metric` (rss/footprint) and dual reporting added in 0.9.0; host-memory preflight `--memory-preflight off\|warn\|refuse` (default off), ambient `THEMIS_RESOURCE_HOST_PREFLIGHT`, config `host_memory_preflight`, `--host-min-free-percent` (default 15), `--host-min-swap-free-mb` (default 256), `RES-W-HOST-MEMORY` and exit 73 `RES-E-HOST-MEMORY` added in 0.10.0; default footprint and child budgets unchanged. | Runtime resources (0.4.0; memory metric 0.9.0; host-memory preflight 0.10.0) |
| `themis-run-probe` | `themis-runner` | Probe fixture used by the runtime-resources conformance suite; not a general user tool. | Runtime resources (0.4.0) |

The workspace builds no standalone bytecode VM command; the `themis-bytecode` and `themis-vm` crates are libraries reached through the conformance runner and through `themis-runtime` (L4 bytecode tier).

## 2. Build and environment

### 2.1 Workspace layout

Run every command in this manual from the repository root unless a step says otherwise.

| Path | Content |
|---|---|
| `compiler/` | Cargo workspace. `compiler/Cargo.toml` lists the crates; `compiler/rust-toolchain.toml` pins the toolchain. |
| `compiler/crates/` | One directory per compiler crate; see the tool map in §1. |
| `compiler/target/release/` | The 29 release binaries after `cargo build --release`. |
| `spec/` | Normative specifications and companion artifacts, including `spec/diagnostics/registry.json`, `spec/diagnostics/fixtures/`, `spec/agent/fixtures/`, `spec/policy/fixtures/`, `spec/evidence/`, `spec/packaging/`, `spec/runtime/fixtures/` and `spec/tir/fixtures/`. |
| `tests/` | One conformance suite directory per subject, each with a `run_*.py` runner, `RESULTS.md` and fixtures. |
| `std/` | The 27 delivered standard-library modules. |
| `scripts/` | `check-docs.py` (documentation rules) and `check-dco.py` (sign-off check). |
| `examples/` | Four small source programs for the native path. |
| `docs/` | Non-normative documentation: guides, roadmaps, design notes, decision records and plans. |
| `policy/` | Project policies. |

The tracked layout of record is in [Repository organization](repo-organization.md) §1.1.

### 2.2 Toolchain and PATH

Install the Rust toolchain with `rustup` and put cargo on the path for the shell session:

```
export PATH="$HOME/.cargo/bin:$PATH"
```

Build all 29 binaries:

```
cd compiler
cargo build --release
cd ..
```

The toolchain is pinned by `compiler/rust-toolchain.toml` (channel `1.101.0`, `minimal` profile, `rustfmt` component) and the native path has a second pin: `themis-build` runs `/usr/bin/clang --version` and accepts only the string `Apple clang version 21.0.0 (clang-2100.5.3.3)`. A different value fails with `BUILD-E-TOOLCHAIN-PIN`. The native path accepts `-O0` (default), `-O1` and `-O2`; each level's pass set is declared in the build record and the TCB manifests (`TCB-LLVM-PASSES`), and any other level fails with `BUILD-E-UNSUPPORTED-OPT`.

Run a binary from the repository root with the path `compiler/target/release/<binary>`. The rest of this manual writes `B=compiler/target/release` once and uses `$B/<binary>`.

## 3. Per-tool reference

### 3.1 Front end

#### `themis-parse`

Usage:

```
themis-parse [--json] [--check] [--canonical] [FILE|-]
```

| Flag | Meaning |
|---|---|
| `--json` | Print one JSON document with `ok`, `schema_version` `1.2` and a `diagnostics[]` array. |
| `--check` | Make the exit status reflect the parse result. |
| `--canonical` | Print the canonical source text of the parsed module. |
| `FILE` or `-` | Input path, or standard input. |

Input: Themis source text. Output: the summary `ok` or the rendered diagnostic followed by `error`, the JSON document with `--json`, or the canonical source with `--canonical`. Exit status: `0` on success; without `--check` a diagnostic still exits `0`; with `--check` a diagnostic exits `1`; usage errors exit `2`.

```
$ $B/themis-parse --check examples/invalid.themis; echo "exit=$?"
main: line 3:11: SYN-EXPECTED-TOKEN: expected =, found Int
error
exit=1
```

```
$ $B/themis-parse --canonical examples/hello.themis
module m id "themis.examples.hello" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    ret 42
  end
end
```

#### `themis-check`

Usage:

```
themis-check [--json] [--check] [--profile FILE] FILE...
themis-check [--json] [--check] [--profile FILE] -
```

| Flag | Meaning |
|---|---|
| `--json` | Print one JSON document with `diagnostics[]`, `diagnostic_codes[]` and `compile_time_budgets`. |
| `--check` | Exit `1` when any diagnostic is reported. |
| `--profile FILE` | Read a resource profile with compile-time budget overrides (for example `tests/type/mono/depth_limit/profile.json`). |
| `FILE...` or `-` | One or more input paths, or standard input. |

Output: `ok`, or one rendered diagnostic per diagnostic followed by `error`. Exit status: `0` on success, `1` with `--check` on a diagnostic, `2` on usage or read errors.

```
$ $B/themis-check --check examples/hello.themis; echo "exit=$?"
ok
exit=0
```

```
$ $B/themis-check --json --check tests/type/negative/typ_arity_mismatch/main.themis > /dev/null; echo "exit=$?"
exit=1
```

#### `themis-fuzz`

Usage:

```
themis-fuzz --seed <u64> --seconds <u64> [--max-inputs <u64>] [--fail-dir DIR]
```

| Flag | Meaning |
|---|---|
| `--seed <u64>` | Required seed. |
| `--seconds <u64>` | Required time budget in seconds. |
| `--max-inputs <u64>` | Optional limit on the number of inputs. |
| `--fail-dir DIR` | Directory for inputs that crash or hang. |

Input: the parser corpus built into the binary. Output: one corpus line and one summary line (`themis-fuzz summary seed=... inputs=... parsed_ok=... crashes=... hangs=...`). Exit status: `0` without a crash or hang, `3` on the first crash or hang, `2` on usage errors.

```
$ $B/themis-fuzz --seed 1 --seconds 2 --max-inputs 50 --fail-dir fuzz-fail; echo "exit=$?"
corpus full_tasks=96 pilot_tasks=12 samples=4 modules=139 bytes=456190
themis-fuzz summary seed=1 inputs=146 parsed_ok=47 crashes=0 hangs=0 max_latency_us=1278 elapsed_ms=23
exit=0
```

### 3.2 TIR

#### `themis-lower`

Usage:

```
themis-lower [--json] [--hash] [--profile FILE] [--source-revision S] [FILE|-]
```

| Flag | Meaning |
|---|---|
| `--json` | Write the canonical TIR document to standard output. |
| `--hash` | Write the digest record `{"canonicalization_version","digest","hash_algorithm"}` instead of the document. |
| `--profile FILE` | Read a resource profile with budget overrides. |
| `--source-revision S` | Bind the lowered document to a non-empty source revision string. |
| `FILE` or `-` | Input path, or standard input. |

`--json` and `--hash` are mutually exclusive. Output: canonical TIR 0.0.9 JSON for V1 no-import modules (0.0.10 for import-using per-module TIR), or the digest record. The published schema artifact is 0.0.10 (schema and canonical form 0.0.10; 22 type kinds, 54 instruction kinds, 11 switch pattern kinds, 5 terminator kinds, 7 region kinds, 8 declaration kinds, 3 export kinds and 5 import-contract export kinds; 50 positive + 46 negative = 96 fixture files); validators accept 0.0.7-0.0.10, and `module.imports`, external `module_id` named types and `dispatch_external` require 0.0.10. Exit status: `0` on success, `1` when lowering reports a diagnostic (the line is printed and no document is written), `2` on usage or read errors.

```
$ $B/themis-lower --hash examples/hello.themis
{"canonicalization_version":"0.0.9","digest":"c990ffd07bdefa4e58cdfdc8729998580e5b5e9886e24cc77464d7f17f961344","hash_algorithm":"sha-256"}
```

```
$ $B/themis-lower examples/invalid.themis; echo "exit=$?"
SYN-EXPECTED-TOKEN: examples/invalid.themis: line 3:11: SYN-EXPECTED-TOKEN: expected =, found Int
exit=1
```

#### `themis-print`

Usage:

```
themis-print [FILE|-]
```

Input: one canonical TIR JSON document on the path or on standard input. Output: the canonical source text. Exit status: `0` on success, `2` on usage or conversion errors.

```
$ $B/themis-print hello.tir.json
module m id "themis.examples.hello" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    ret 42
  end
end
```

#### `tir-check`

Usage:

```
tir-check <fixtures-dir>
tir-check --document <file> [--json]
```

| Form | Meaning |
|---|---|
| `<fixtures-dir>` | Verify the positive fixtures in the directory against `expected-tir-hashes.json` and reject the `TIR-N*.json` negative fixtures. Reports `tir-check: <n> fixtures verified, <k> negative fixtures rejected, <f> failures`. |
| `--document <file>` | Validate one TIR document against the schema and canonical form. Prints the digest record on success or the diagnostic (`code` and rendered line) on failure. `--json` switches the failure output to one JSON document with `diagnostics[]` and `diagnostic_codes[]`. |

Exit status: `0` on success, `1` on a rejected document or fixture failure, `2` on usage errors.

```
$ $B/tir-check --document hello.tir.json; echo "exit=$?"
{"canonicalization_version":"0.0.9","digest":"c990ffd07bdefa4e58cdfdc8729998580e5b5e9886e24cc77464d7f17f961344","hash_algorithm":"sha-256"}
exit=0
```

```
$ $B/tir-check spec/tir/fixtures | tail -1
tir-check: 49 fixtures verified, 32 negative fixtures rejected, 0 failures
```

```
$ $B/tir-check --document spec/tir/fixtures/TIR-N30.json; echo "exit=$?"
TIR-22 TIR-22: reference, type or control-flow rule is not satisfied; expected document.module.functions[0].regions[0].blocks[0].terminator.arms[0]; actual TIR-22 some pattern requires a option scrutinee
exit=1
```

#### `tir-opt`

Usage:

```
tir-opt <input.json> [--out <out.json>]
tir-opt --diff-corpus <dir> [--out <report.json>] [--inject-mismatch]
tir-opt --fuzz --cases <N> --seed <S> [--out <report.json>] [--inject-mismatch]
tir-opt --version
```

| Form | Meaning |
|---|---|
| `<input.json>` | Run the `tir-opt` pass on one canonical TIR document. Prints the summary record (`changed`, `pass_id`, `pass_version`, `preservation_contract`, `defined_behaviour_subset`, counts). With `--out` it writes the post-pass document to the path. |
| `--diff-corpus <dir>` | Run the differential harness over a corpus directory and print `differential: corpus=<n> defect_count=<k> duration_ms=<t>`. |
| `--fuzz --cases <N> --seed <S>` | Run seeded differential fuzzing and print `fuzz: cases=<n> defect_count=<k> duration_ms=<t>`. |
| `--inject-mismatch` | Inject a deliberate mismatch to exercise the rejection path of the harness. |
| `--version` | Print `tir-opt 0.1.0`. |

Exit status: `0` when the pass or harness reports no defect, `1` on a defect or input error, `2` on usage errors.

```
$ $B/tir-opt hello.tir.json --out hello.opt.tir.json
{"changed":false,"contract_id":"PRES-CONTRACT-TIR-OPT-01","defined_behaviour_subset":"DB-1.0","eliminated_instructions":0,"folded_binops":0,"pass_id":"tir-opt","pass_version":"0.1.0","preservation_contract":"themis.preservation_contract.v1","supported_functions":1,"tir_schema_version":"0.0.9","unsupported_functions":0}
```

```
$ $B/tir-opt --diff-corpus spec/tir/fixtures
differential: corpus=49 defect_count=0 duration_ms=28
```

### 3.3 Verification

#### `tir-verify`

Usage:

```
tir-verify <fixtures-dir>
tir-verify --json FILE
tir-verify --claims FILE
tir-verify --pair FILE_A FILE_B
tir-verify --fuzz N --seed S [--fixtures DIR]
```

| Form | Meaning |
|---|---|
| `<fixtures-dir>` | Verify the fixture directory: positive fixtures must pass and negative fixtures must be rejected consistently by the compiler pipeline and the verifier. Prints one JSON line per fixture with `agree` and `obligations`. |
| `--json FILE` | Verify one canonical TIR document and print the full machine-readable result: `verdict`, `verifier`, `verifier_version`, `ruleset`, `ruleset_version`, `tir_schema_version`, `tir_hash`, `claims[]`, `evidence[]` and decoder bounds. |
| `--claims FILE` | Print the same verification result restricted to the claim list. |
| `--pair FILE_A FILE_B` | Compare two TIR documents and report the semantic change class (`change_class`, `changed_classes`, `documents[].tir_hash`). |
| `--fuzz N --seed S [--fixtures DIR]` | Run `N` seeded mutations of the fixtures and report `cases`, `crashes`, `hangs`, `mutations`. |

`tir-verify` does not implement `--help`; it prints `tir-verify: unknown option --help`. Exit status: `0` on `pass` or agreement, `1` on `fail` or disagreement, `2` on usage errors. The tracked independent verifier suite records 39 of 39 cases and 352 checks (150 crate tests); the report tuple stays TIR 0.0.9 while TIR 0.0.10 external fixtures are structurally validated through the `themis-tir` bridge (case V39).

```
$ $B/tir-verify --json hello.tir.json | head -c 120; echo
{"canonical_form_version":"0.0.9","claims":[{"claim_id":"clm_000001","domain":"abi","evidence_id"
```

```
$ $B/tir-verify --fuzz 4 --seed 1
{"cases":4,"corpus_fixtures":81,"crashes":0,"duration_ms":3,"hangs":0,"mutations":8,"random":1,"seed":1}
```

### 3.4 Native

#### `themis-llc`

Usage:

```
themis-llc [--meta] [--host-bindings <FILE>] [FILE|-]
```

| Flag | Meaning |
|---|---|
| `--meta` | Print the `module_meta` JSON record (ABI profile version, dispatch slots, export table, entry grants) instead of the IR text. |
| `--host-bindings <FILE>` | Read the host bindings file. |
| `FILE` or `-` | Canonical TIR JSON input, or standard input. |

Output: LLVM IR text for the Apple ARM64 target, or the module metadata JSON with `--meta`. Exit status: `0` on success, `1` on input errors (`themis-llc: LLVM-E-INPUT: ...`), `2` on usage errors.

```
$ $B/themis-llc hello.tir.json | head -4
; Themis LLVM IR emitted by themis-llvm 0.0.1
; ABI profile 0.0.1; TIR schema 0.0.9
target datalayout = "e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-n32:64-S128-Fn32"
target triple = "arm64-apple-macosx14.0.0"
```

#### `themis-build`

Usage:

```
themis-build [--lib] <source.themis> -o <exe|object.o> [--tir <tir.json>] [--span-table <json>] [--source-root <dir>] [--opt O0|O1|O2] [--host-bindings <FILE>]
```

| Flag | Meaning |
|---|---|
| `<source.themis>` | Source input, or the TIR document passed with `--tir`. |
| `-o <exe\|object.o>` | Output path: a Mach-O arm64 executable, or an object file with `--lib`. |
| `--lib` | Build a library module to an object file. A module that exports `themis_main` is rejected with `BUILD-E-LIB-ENTRY`. |
| `--tir <tir.json>` | Skip parse, type check and lowering and build from a canonical TIR document. |
| `--span-table <json>` | Read a span table. |
| `--source-root <dir>` | Root against which source coordinates are made relative. A source file outside the root fails with `BUILD-E-SOURCE-PATH`. |
| `--opt O0\|O1\|O2` | Optimisation level: `O0` (default), `O1` or `O2`; any other value fails with `BUILD-E-UNSUPPORTED-OPT`. The build record carries `opt_level`, `llvm_pass_flags` and the declared `llvm_passes`, and the pass set is declared in the TCB manifests (`TCB-LLVM-PASSES`). Release set 0.3.0 supports all three levels; the 0.1.0 release recorded `-O0` only. |
| `--host-bindings <FILE>` | Read the host bindings file. |

Output on success: one line `themis-build: ok exe=<path> provenance=<path>.provenance.json source_map=<path>.sourcemap.json span_table=<path>.span_table.json`, plus the sidecar files `.ll`, `.o`, `<module_id>.s`, `.provenance.json`, `.sourcemap.json`, `.span_table.json` and `.build.json` next to the output. Exit status: `0` on success, `1` on a build error (`themis-build: BUILD-E-...`), `2` on usage errors. Since release set 0.2.1 the linked executable is byte-reproducible (`provenance.reproducible` and `build.json.reproducible_binary` are `true`); the 0.1.0 release recorded `reproducible_binary=false` because the Mach-O UUID differed between builds.

```
$ $B/themis-build examples/hello.themis -o out/hello --source-root .; echo "exit=$?"
themis-build: ok exe=out/hello provenance=out/hello.provenance.json source_map=out/hello.sourcemap.json span_table=out/hello.span_table.json
exit=0
$ file out/hello
out/hello: Mach-O 64-bit executable arm64
$ ./out/hello; echo "exit=$?"
exit=42
```

### 3.5 Diagnostics

#### `themis-diag`

Usage:

```
themis-diag <project|unproject|validate|runtime-check> ...
```

`themis-diag` does not implement `--help`; it prints `unknown command "--help"` and exits `2`.

| Subcommand | Form | Meaning |
|---|---|---|
| `project` | `project --format lsp\|sarif [--registry FILE] FILE` | Project one schema 1.2 diagnostic, or a document with `diagnostics[]`, to an LSP 3.17 `Diagnostic` (one object or an array) or to a SARIF 2.1.0 log. The registry defaults to `spec/diagnostics/registry.json` in the current or the parent directory; pass `--registry FILE` to point elsewhere. |
| `unproject` | `unproject --format lsp\|sarif FILE` | Convert an LSP diagnostic or array, or a SARIF log or result, back to a `diagnostics` document with `schema_version` `1.2`. |
| `validate` | `validate [--registry FILE] FILE` | Validate one diagnostic, a `diagnostics` document, or a runtime-check record with `record_kind` `runtime_check`. Prints nothing on success and one message per error on failure. |
| `runtime-check` | `runtime-check --check FILE [--registry FILE]` | Validate one runtime-check diagnostic record. Takes no positional arguments. |

Exit status: `0` on success, `1` on validation or unprojection errors, `2` on usage or read errors.

```
$ $B/themis-diag project --format lsp --registry spec/diagnostics/registry.json tests/diagnostics/snapshots/type/TYP-ARITY-MISMATCH.json
{"code":"TYP-ARITY-MISMATCH","data":{...},"message":"line 6:9: TYP-ARITY-MISMATCH: expected 1 arguments, found 2 arguments","range":{"end":{"character":15,"line":5},"start":{"character":8,"line":5}},"severity":1,"source":"themis-lang"}
```

```
$ $B/themis-diag unproject --format lsp diag.lsp.json
{"diagnostics":[{...}],"schema_version":"1.2"}
```

### 3.6 Agent and benchmark

#### `themis-agent`

Usage:

```
themis-agent --request FILE | --ndjson [--source-root DIR]
```

| Flag | Meaning |
|---|---|
| `--request FILE` | Read one request envelope (`themis.agent_request.v1`) from the path and print one response envelope (`themis.agent_response.v1`). |
| `--ndjson` | Read one compact JSON request per line from standard input and print one response per line. Pretty-printed multi-line JSON is not a valid line. |
| `--source-root DIR` | Root directory for source revisions the host serves. |

The 17 operations, the closed parameter and result shapes and the nine `AGENT-ERR-*` codes are defined in [THEMIS-AGENT-001](../spec/agent/themis-agent-api.md). Exit status: `0` when every response has `ok` `true`, `1` when any response has `ok` `false`, `2` on usage, read or transport errors.

```
$ $B/themis-agent --request spec/agent/fixtures/request.parse_validate.json | head -c 110; echo
{"canonicalization_version":"jcs-rfc8785-1","ok":true,"op":"parse_validate","record_kind":"themis.agent_response.v1","re
```

```
$ $B/themis-agent --request spec/agent/fixtures/request.apply_typed_patch.json; echo "exit=$?"
{"canonicalization_version":"jcs-rfc8785-1","error":{"code":"AGENT-ERR-NOT-FOUND","details":{"kind":"source_revision","subject_id":"rev-0001"},"message":"Referenced subject does not exist in the agent host"},"ok":false,"op":"apply_typed_patch","record_kind":"themis.agent_response.v1","request_id":"req-patch-001","schema_version":"1.0"}
exit=1
```

#### `themis-bench`

Usage:

```
themis-bench 0.0.1
Usage:
  themis-bench run [--corpus DIR] [--seed N] [--arm NAME|--both] [--out FILE] [--deterministic-out FILE]
  themis-bench run [--corpus DIR] [--seed N] --model-runner <cmd> [--out FILE] [--deterministic-out FILE]
  themis-bench verify [--corpus DIR]
  themis-bench --help
```

| Form | Meaning |
|---|---|
| `run` | Run the corpus and seed manifests. Arms: `syntax_reference_arm`, `cold_start_arm`, `both` (default). `--seed N` selects the run seed; `--out FILE` writes the report; `--deterministic-out FILE` writes the determinism record. |
| `run ... --model-runner <cmd>` | Report schema 2.0: start an external model runner command once per run and speak `themis-bench-runner-v1` (one JSON request line on stdin, one JSON response line on stdout per candidate attempt). The report contains all three arms and evaluates thresholds on the candidate arm `model_runner_arm`. `--model-runner stub` uses the built-in deterministic stub, which is a protocol baseline and **not a language model**. `--arm` and `--both` cannot be combined with `--model-runner`. |
| `verify [--corpus DIR]` | Check the corpus and seed manifests and print `task_count`, `strata_counts`, `corpus_sha256` and `seed_manifest_sha256`. |
| `--help` | Print the usage block. |

Output of `run`: the corpus and seed manifest digests, `report_id`, `report_content_hash`, `threshold_state`, `solved_counts` and the eight-metric table. Both default arms are deterministic transcript arms that make no model call. A model-arm run requires the explicit `--model-runner` option; the recorded `--model-runner stub` baseline is a protocol/schema baseline, not a real-model baseline. The contract is in [THEMIS-BENCH-001](../spec/benchmark/themis-benchmark.md). Exit status: `0` on success, `2` on usage errors, `1` on runtime or corpus errors.

```
$ $B/themis-bench run --seed 1 --both | tail -9
solved_counts: syntax_reference_arm=24 cold_start_arm=24
metric                           syntax_reference_arm  cold_start_arm
first_pass_parse_rate            0.916667              1.0
first_pass_verification_success  0.791667              0.958333
generation_tokens                50.958333             43.333333
context_size                     798.125               105.125
repair_iterations                0.208333              0.041667
regression_rate                  0.0                   0.0
build_time                       0.833333              0.833333
verification_cost                0.041667              0.083333
```

### 3.7 Translation, policy and assurance

#### `themis-translate`

Usage:

```
themis-translate <generate|validate|tctl|review-validate|review-delta> ...
```

`themis-translate` does not implement `--help`; it prints `unknown subcommand: --help` and exits `2`.

| Subcommand | Form | Meaning |
|---|---|---|
| `generate` | `generate --tir FILE --profile P [--evidence FILE] [--registry FILE] [--baseline-tir FILE] [--out FILE]` | Generate a translator report (`themis.translation_report.v1`). `P` is one of `human_review`, `security`, `performance`, `architecture`, `compliance`, `debug`. The registry defaults to the TCTL terminology registry. `--baseline-tir` adds the semantic diff section. |
| `validate` | `validate --report FILE [--evidence FILE] [--registry FILE]` | Validate a report against `TRP-VR-01` to `TRP-VR-20`. Prints `{"findings":[],"invalid_reason":null,"report_id":...,"status":"valid","tctl_validation":{...},"validator_version":"0.1.0"}`. |
| `tctl` | `tctl --report FILE [--registry FILE]` | Run only the TCTL terminology check and print the validator result (`registry_id`, `registry_version`, `status`, `findings`). |
| `review-validate` | `review-validate --report FILE (--comment FILE... | --decision FILE... | --decisions DIR)` | Validate review comment and decision records (`themis.review_comment.v1`, `themis.review_decision.v1`) against a report. |
| `review-delta` | `review-delta --old FILE --new FILE [--decisions DIR] [--out FILE]` | Compute the review carry-forward state between two reports; prints a `claims[]` array with `outcome` values such as `carry_forward`. |

Exit status: `0` when `status` is `valid` (or the review state is `reviewed`), `1` when the record is invalid, `2` on usage or read errors. `generate` with `--out` writes the canonical report and prints nothing.

```
$ $B/themis-translate generate --tir hello.tir.json --profile human_review --out report.json; echo "exit=$?"
exit=0
$ $B/themis-translate tctl --report report.json
{"findings":[],"registry_id":"themis-tctl-terminology","registry_path":"spec/tctl/terminology-registry.json","registry_version":"0.0.2","status":"valid","validator_version":"0.1.0"}
```

#### `themis-policy`

Usage:

```
themis-policy evaluate --policy P --evidence E --tcb T --profiles X --out decision.json [--store-root DIR] [--now TS] [--decision-id ID]
themis-policy validate-policy --policy P [--profiles X]
themis-policy verify-decision --decision D --policy P --evidence E [--tcb T]
```

`themis-policy` does not implement `--help`; it prints the usage block and exits `2`.

| Subcommand | Standard input | Output |
|---|---|---|
| `validate-policy` | Policy record (`themis.promotion_policy.v1`) and optional profiles file. | `{"errors":[],"valid":true}`. |
| `evaluate` | Policy record, evaluation input (`themis.policy_evaluation_input.v1`), optional TCB manifest (`--tcb`) and optional profiles file (`--profiles`, with `assurance_profiles` and `target_profiles` arrays). `--now TS` fixes the evaluation time; `--decision-id ID` fixes the record id. | Writes the decision record (`themis.promotion_decision_record.v1`) to `--out`, appends it to the audit store under `--store-root` (default: the parent directory of `--out`) at `decisions/<date>/<id>.json` with `decisions/index.jsonl`, and prints a summary with `decision`, `decision_id`, `blocking[]`, `audit_path` and `record_content_hash`. |
| `verify-decision` | Decision record, policy record and evaluation input. | `{"errors":[],"valid":true}`. |

Exit status: `evaluate` exits `0` whenever it writes a decision record, including a `block` decision; read the `decision` and `blocking[]` fields. Only usage and store write errors exit non-zero. `validate-policy` and `verify-decision` exit `0` on a valid record and `1` on an invalid one. The contract is in [THEMIS-POLICY-001](../spec/policy/themis-promotion-policy.md).

```
$ $B/themis-policy evaluate --policy spec/policy/fixtures/policy.development.json --evidence spec/policy/fixtures/evaluation-input.development.json --out decision.json --store-root policy-store --now 2027-01-01T00:00:00Z | head -c 180; echo
{"audit_path":"decisions/2027-01-01/dec-b2a26a054b3798e5e990e25a.json","blocking":[],"decision":"allow","decision_id":"dec-b2a26a054b3798e5e990e25a","out":"decision.json",
```

```
$ $B/themis-policy verify-decision --decision decision.json --policy spec/policy/fixtures/policy.development.json --evidence spec/policy/fixtures/evaluation-input.development.json
{"errors":[],"valid":true}
```

#### `themis-assurance`

Usage:

```
themis-assurance verify-package <PACKAGE> [--source-revision R] [--tir-hash H]
themis-assurance validate-package <PACKAGE> [--source-revision R] [--tir-hash H]
themis-assurance mutation-report <FILE>...
```

`themis-assurance` does not implement `--help`; it prints the usage block and exits `2`.

| Subcommand | Meaning |
|---|---|
| `validate-package <PACKAGE>` | Validate an evidence package (`themis.evidence_package.v1`) and print a JSON object with `claims_status[]`, `errors[]`, `package_hash`, `stale` and `valid`. |
| `verify-package <PACKAGE>` | Verify a package with revision binding: `--source-revision R` and `--tir-hash H` bind the package to a revision and TIR hash and mark a mismatch stale. Prints the same result shape. |
| `mutation-report <FILE>...` | Validate one or more E0a mutation evidence reports and print `{"errors":[],"mutation_score":{"decimal","denominator","numerator"},"records":[...]}`. |

Exit status: `0` when `valid` is `true` (or `errors` is empty for `mutation-report`), `1` on a validation error, `2` on usage errors. The contract is in [THEMIS-EVIDENCE-001](../spec/evidence/themis-evidence-package.md).

```
$ $B/themis-assurance verify-package spec/evidence/example-evidence-package.json > verify.json; echo "exit=$?"
exit=0
$ python3 -c 'import json; d=json.load(open("verify.json")); print(sorted(d))'
['claims_status', 'errors', 'package_hash', 'stale', 'valid']
```

```
$ $B/themis-assurance mutation-report tests/assurance/fixtures/mutation-report.valid.json | head -c 150; echo
{"errors":[],"mutation_score":{"decimal":"0.8947368421052632","denominator":19,"numerator":17},"records":[
```

### 3.8 Packaging

#### `themis-pkg`

Usage:

```
themis-pkg <command> [options]

Commands:
  resolve [--manifest FILE] [--lock-out FILE] [--store DIR] [--offline]
          [--profile release|development] [--root-dir DIR] [--yanks FILE]
  verify-lock [--manifest FILE] [--lock FILE] [--store DIR] [--yanks FILE]
              [--profile release|development]
  add|put --package DIR [--store DIR] [--provenance FILE] [--manifest FILE]
  build-provenance --package DIR --out FILE [--build-id ID] [--manifest FILE]
                   [--lock FILE] [--artifact PATH]... [--profile release|development]
                   [--source-date-epoch N] [--recorded-at STRING]
  repro --package DIR [--out FILE] [--report-id ID] [--manifest FILE]
        [--lock FILE] [--profile release|development] [--source-date-epoch N]
  module-table [--manifest FILE] [--lock FILE] [--store DIR]
               [--profile release|development] [--root-dir DIR] [--out FILE] [--json]
```

`themis-pkg` with no arguments or `--help` prints the usage block and exits `0`.

| Subcommand | Meaning |
|---|---|
| `resolve` | Resolve the manifest dependencies with the deterministic MVS resolver. Prints `resolved <n> pin(s)` and one line per pin, and writes the lock record (`themis.package_lock.v1`) to `--lock-out`. The profile defaults to `development`; `--offline` forbids network location; `--yanks FILE` applies yank records. |
| `verify-lock` | Re-derive the lock from the manifest, the store and the profile and report drift, missing store entries (`PKG-ERR-HASH-MISMATCH`) or profile mismatch (`PKG-ERR-UNPINNED-DEP`). Prints `verify-lock: OK (<n> pin(s), profile <p>)`. |
| `add` (alias `put`) | Copy one package directory into the content-addressed store and print `stored sha-256:<digest> at sha-256/<xx>/<digest>`. An identical re-add is a no-op. |
| `build-provenance` | Write a `themis.package_provenance.v1` record for a package; at least one `--artifact PATH` is required. |
| `repro` | Build the package twice and compare the content hashes. Prints `content_hash ...`, `second build ...` and `result identical` or a difference report; writes the reproducibility report to `--out`. |
| `module-table` | Resolve the deterministic `themis.package_module_table.v1` record from the root manifest, lock and verified package set; `--json` prints the canonical record and `--out FILE` writes it. Requires a `modules` listing from the root and each selected package; missing or schema 1.0 packages fail closed (`PKG-ERR-MODULE-MISSING`). |

Exit status: `0` on success, `1` on a `PKG-ERR-*` error (for example an unknown command prints `error[PKG-ERR-SCHEMA]: unknown command ...`), `2` on argument errors. Manifest record schema `1.0` is accepted unchanged; schema `1.1` adds the optional sorted `modules` array of `{id, path}` entries, and a schema 1.0 manifest carrying `modules` is rejected. The contract is in [THEMIS-PKG-001](../spec/packaging/themis-package-manifest.md) 0.1.1 (PATCH; 0.1.0 manifest record schemas 1.0 and 1.1 and the module-table record are unchanged).

```
$ $B/themis-pkg resolve --manifest tests/packages/fixtures/root/themis.manifest.json --store store --profile release --lock-out lock.json
resolved 1 pin(s)
lib_c 1.2.0 sha-256:bec1feb67b1d6aa7ef1eee665fd9b6531134753577663b85dc1fb1d894623ba0 current
$ $B/themis-pkg verify-lock --manifest tests/packages/fixtures/root/themis.manifest.json --lock lock.json --store store --profile release
verify-lock: OK (1 pin(s), profile release)
```

```
$ $B/themis-pkg repro --package spec/packaging/example-package --out repro.json; echo "exit=$?"
content_hash sha-256:2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb
second build sha-256:2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb
result identical
exit=0
```

### 3.9 Mutation

#### `themis-mutate`

Usage:

```
themis-mutate [--repo <path>] [--out <path>] [--seed <text>]
```

| Flag | Default | Meaning |
|---|---|---|
| `--repo <path>` | `.` | Repository root that holds the declared mutation sites. |
| `--out <path>` | `docs/design/mutation-campaign-report.json` under the repo | Output path for the campaign report. |
| `--seed <text>` | The catalog seed | Seed text for the campaign. |
| `--help`, `-h` | | Print the usage line and exit `0`. |

Output: one summary block per target class (`generated`, `killed`, `survived`, `equivalent`, `score`, `duration_ms`), a line per non-killed mutant, a `totals:` line, and `report written to <path>`. The campaign applies mutants to declared sites and runs the per-class test commands, so a full run takes about 5 minutes. Exit status: `0` on success, `1` when the campaign or report validation fails, `2` on argument errors.

```
$ $B/themis-mutate --repo . --out mutation-report.json
campaign campaign:E14:V1
operator set ops-assurance-v1 v1.0
  verifier_rules: generated=57 killed=57 survived=0 equivalent=0 score=57/57 duration_ms=126636
  tctl_validator_rules: generated=42 killed=42 survived=0 equivalent=0 score=42/42 duration_ms=86095
  claim_mapping_rules: generated=30 killed=30 survived=0 equivalent=0 score=30/30 duration_ms=58320
totals: generated=129 killed=129 survived=0 equivalent=0
report written to mutation-report.json
```

The campaign modifies tracked source files while it runs and restores each one before moving to the next mutant; all 11 survivors of the 0.2.1 campaign are closed by strengthened tests, so the run reports no surviving or equivalent mutant. Duration values are measured and vary per run; the tracked report at measured revision `5e0b7e6370dbee59295868286e095ae80abc1324` (SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`) and [DR-ASR-D15](decisions/DR-ASR-D15.md) revision 3 carry the pinned run. The conformance suite that validates the `mutation-report` evidence format is `python3 tests/assurance/run_assurance_suite.py`.

### 3.10 Runtime and supervisor

#### `themis-runtime-demo`

Usage:

```
themis-runtime-demo [--all | --list | --fixture <ID>] (IDs: LOAD-01, LOAD-02, LOAD-03, LOAD-04, LOAD-05, MIG-01)
```

| Flag | Meaning |
|---|---|
| (no flag) or `--all` | Run all six fixtures and print one JSON line per fixture. |
| `--list` | Print the fixture ids, one per line. |
| `--fixture <ID>` | Run one fixture and print its JSON outcome. |

Output: one JSON object per fixture with `fixture_id`, `passed`, `details[]` and `records[]` (runtime evidence `themis.runtime_evidence.v1`, reachability reports, quiescence records, migration validations). Exit status: `0` when every run passed, `1` when a fixture failed, `2` on usage errors or an unknown fixture id. The fixtures are defined in [THEMIS-REVEVO-001 §6](../spec/runtime/themis-runtime-evolution.md).

```
$ $B/themis-runtime-demo --list
LOAD-01
LOAD-02
LOAD-03
LOAD-04
LOAD-05
MIG-01
```

```
$ $B/themis-runtime-demo --all | python3 -c 'import sys,json; [print(json.loads(l)["fixture_id"], json.loads(l)["passed"]) for l in sys.stdin]'
LOAD-01 True
LOAD-02 True
LOAD-03 True
LOAD-04 True
LOAD-05 True
MIG-01 True
```

#### `themis-supervisor`

Usage (printed on an unknown mode with the prefix `error REVO-ERR-PROTOCOL:`):

```
themis-supervisor <run|serve> [options]
```

`run` executes a scripted sequence against a worker child process; `serve` starts the worker and probes it at a fixed interval.

| Option | Meaning |
|---|---|
| `--worker <path>` | Worker executable; use `themis-supervisor-stub` for the tracked fixtures. |
| `--worker-args <text>` | Arguments passed to the worker. The placeholders `{durable_dir}`, `{generation}` and `{checkpoint}` are expanded by the supervisor. Repeat `--worker-arg <value>` to add single arguments. |
| `--durable-dir <dir>` | Durable state directory; it holds `state.json`, `state-store/`, `archives/` and the evidence record. |
| `--evidence-out <file>` | Write the `themis.runtime_evidence.v1` record, including `supervisor_events`, to the path. |
| `--module-id <id>` | Reloadable unit module id that the supervisor manages. |
| `--script <file>` (run) | Script file with one command per line, for example `probe`, `status`, `sigkill-worker`. |
| `--init-spec <file>` (run, serve) | Initial generation specification (`generation`, `tier`, `carrier`, `tir_hash`, `bytecode_version`, `artifacts[]`, `retained_for_rollback`). |
| `--retain <file>` (run, serve) | Retained rollback archive specification; repeatable. |
| `--deployment <file>` (run, serve) | Deployment record (`themis.deployment_record.v1`). |
| `--supervisor-id <id>` | Supervisor identity recorded in the evidence. |
| `--max-restarts <n>` (default `3`), `--period-seconds <s>` (default `60`) | Bounded restart policy. |
| `--probe-timeout-ms <ms>` (default `300`), `--worker-start-timeout-ms <ms>` (default `2000`) | Health probe and worker start timeouts. |
| `--backoff-base-ms <ms>`, `--backoff-cap-ms <ms>` | Restart backoff, default `0`. |
| `--policy <file>`, `--escalation <value>` | Restart policy record and escalation mode. |
| `--build-hash <hex>` | Override the build artifact hash in the evidence. |
| `--fake-clock-start <ts>` | Deterministic clock start. |
| `--probes <n>` (default `1000`), `--probe-interval-ms <ms>` (default `100`), `--ready-file <file>` (serve) | Probe count, interval and the readiness marker file. |

Output of `run`: one line per script command (`probe outcome=no_failure`, `status current_generation=... rollback_target=... write_seq=... durable_state_ref=...`). Exit status: `0` on a clean run, `3` when the escalation mode ends in a fail-closed stop, `2` on protocol or usage errors (`error REVO-ERR-PROTOCOL: ...`). The contract is in [THEMIS-REVEVO-001 §4](../spec/runtime/themis-runtime-evolution.md).

```
$ $B/themis-supervisor run --worker $B/themis-supervisor-stub \
    --worker-args "--module-id fixture.revevo.order --state-store-dir {durable_dir}/state-store --generation {generation} --checkpoint {checkpoint}" \
    --durable-dir sup/durable --evidence-out sup/evidence.json \
    --module-id fixture.revevo.order --script sup/script.txt \
    --init-spec sup/spec-fixture_revevo_order_g1.json \
    --deployment spec/runtime/fixtures/deployment-record.json; echo "exit=$?"
probe outcome=no_failure
status current_generation=fixture.revevo.order@g1 rollback_target=fixture.revevo.order@g1 write_seq=1 durable_state_ref=cp-0001
exit=0
```

#### `themis-supervisor-stub`

The worker stub takes no command of its own and prints nothing on standard input; `themis-supervisor` starts it as a child process and speaks the health-check protocol over its pipes. It accepts the arguments that the supervisor expands: `--module-id`, `--generation`, `--checkpoint`, `--state-store-dir`, `--mode`, `--side-effect-file`, `--pid-file` and `--start-delay-ms`. `--mode` injects worker faults (`unhealthy`, `degraded`, `no-response`, `kill-on-replace`, `kill-on-rollback`, `crash-on-start`, `timeout-once`); `--side-effect-file` simulates an external side effect that survives rollback; `--pid-file` records the worker process id. It exits on standard input end of file. Exit status: `0`.

```
$ $B/themis-supervisor-stub < /dev/null; echo "exit=$?"
exit=0
```

### 3.11 Language server

#### `themis-lsp`

Usage:

```
Usage: themis-lsp [--version | --help]

Runs the Themis language server over stdio.
```

The server speaks Language Server Protocol over standard input and output with `Content-Length` framing. `--version` prints `themis-lsp 0.0.1`. Exit status: `0` on end of input, `1` on a framing error (`themis-lsp: frame error: ...`), `2` on an unexpected argument. The retained V0 diagnostics surface is public work package WP-26 under gate GATE-14; release set 0.3.0 adds the six navigation requests (`textDocument/completion`, definition, references, documentSymbol, hover and workspace/symbol) with UTF-16 position mapping, a symbol index and tolerant recovery under WP-37 and GATE-16. The conformance suite in [`tests/lsp/`](../tests/lsp/README.md) records 38 of 38 cases (C01 to C38) and the crate tests 71 passing; full LSP 3.17 coverage, semantic tokens, code actions and formatting are not claimed. Bounded limits: JSON nesting depth 256, symlinks inside workspace roots are skipped and roots are canonicalized, and the workspace index enforces a 16 MiB total-bytes budget and a 1 MiB per-file budget.

```
$ printf '' | $B/themis-lsp; echo "exit=$?"
exit=0
```

```
$ $B/themis-lsp --version
themis-lsp 0.0.1
```

### 3.12 Remote package registry

#### `themis-registry`

Usage (printed by an unknown or missing command):

```
themis-registry <command> [options]

Commands:
  serve --root DIR [--bind 127.0.0.1:0] [--token TOKEN] [--admin-token TOKEN]
        [--read-only] [--max-body-bytes N] [--max-connections N]
        [--request-timeout-ms N] [--response-timeout-ms N] [--drain-timeout-ms N]
  publish --registry URL --package DIR [--token TOKEN] [--timeout-ms N]
  fetch --registry URL --name NAME --version VERSION --out DIR [--timeout-ms N]
  verify --registry URL --name NAME [--version VERSION] [--timeout-ms N]
  yank --registry URL --name NAME --version VERSION --reason TEXT
       [--source-revision REV] [--token TOKEN] [--timeout-ms N]
  list --registry URL [--timeout-ms N]
  info --registry URL --name NAME [--version VERSION] [--timeout-ms N]
  health --registry URL [--timeout-ms N]
  shutdown --registry URL --admin-token TOKEN [--timeout-ms N]
```

Exit codes: `0` success, `2` usage error (`REG-ERR-USAGE`), `1` every other error; each failure carries a closed `REG-ERR-*` code. The server binds loopback only and gates mutations with a bearer token; content is content-addressed and SHA-256 verified on both sides. Bounded protocol limits: 256-level JSON nesting, Host/Origin/Content-Type validation, path validation, non-blocking request handling and connection admission via `--max-connections` (default 128, range 1 to 4096). An over-limit connection is answered on the accept path with HTTP 503 `REG-ERR-OVERLOADED` and `Retry-After: 1` without starting a handler thread or parsing a request; overload write/drain is bounded (at most 250 ms write and 25 ms / 65536 bytes drain). Response writes use a separate `--response-timeout-ms` budget (default 5000 ms, range 1 to 3600000) from the request-read and client transport deadlines; the client transport deadline (`--timeout-ms`, default 10000 ms) starts before connect and bounds connect and the response read, with each request write phase bounded by a write timeout derived from the remaining budget. TLS, non-loopback networking, replication and remote dependency resolution are out of scope for THEMIS-REG-001 0.1.2. The suite is `python3 tests/registry/run_registry_suite.py` (55 cases; 36 crate tests: 33 unit, 2 roundtrip integration and 1 write_timeout).

### 3.13 Distributed runtime

#### `themis-dist`

Usage (printed by an unknown or missing command):

```
themis-dist <command> [options]

Commands:
  serve --config FILE [--bind 127.0.0.1:0] [--admin-token TOKEN]
        [--max-body-bytes N] [--max-connections N] [--max-timeout-ms N]
        [--request-timeout-ms N] [--response-timeout-ms N] [--drain-timeout-ms N]
  call --node URL --export NAME [--args JSON] [--caller ID] [--capability TOKEN]
       [--request-id ID] [--timeout-ms N] [--cancel-after-ms N] [--client-timeout-ms N]
  cluster --node URL [--node URL]... --export NAME [--args JSON] [--caller ID]
          [--capability TOKEN] [--request-id ID] [--timeout-ms N]
          [--cancel-after-ms N] [--client-timeout-ms N]
  cancel --node URL --request-id ID [--caller ID] [--capability TOKEN]
         [--client-timeout-ms N]
  health --node URL [--client-timeout-ms N]
  exports --node URL [--client-timeout-ms N]
  shutdown --node URL --admin-token TOKEN [--client-timeout-ms N]
  check-config --config FILE
```

Exit codes: `0` success, `2` usage error (`DIST-ERR-USAGE`), `1` every other error; deterministic failures carry `DIST-ERR-*` codes. Nodes bind loopback only and enforce allowlisted callers, caller-bound capability tokens, class and rights policy, deadlines and cancellation. Two export kinds execute: the deterministic expression evaluator and the process-isolated native executable bridge (`themis-build` executables). The runtime does not execute TIR, bytecode or standard-library modules and is not a cluster scheduler. Bounded protocol limits: 256-level JSON nesting, Host/Origin/Content-Type validation, child-process kill on exec cancellation and connection admission via `--max-connections` (default 128, range 1 to 4096). An over-limit connection is answered on the accept path with HTTP 503 `DIST-ERR-OVERLOADED` and `Retry-After: 1` without starting a handler thread or parsing a request; overload write/drain is bounded. Response writes use a separate `--response-timeout-ms` budget (default 5000 ms, range 1 to 3600000) from the request-read and client transport deadlines; the client transport deadline (`--client-timeout-ms`, default 10000 ms) starts before connect and bounds connect and the response read, with each request write phase bounded by a write timeout derived from the remaining budget. THEMIS-DIST-001 is 0.1.3 and adds the runtime resource contract slice: the node validates ambient `THEMIS_RESOURCE_*` at startup (invalid values -> `DIST-ERR-USAGE`, exit 2, with the `RES-E-*` code; config errors remain `DIST-ERR-CONFIG`, exit 1); in-process evaluator CPU-budget checkpoints run at the first step and every 64 steps, with overrun mapped to 422 `DIST-ERR-RESOURCE` (deterministic CPU-budget message, active request removed, node stays alive; the independent 100000-step `DIST-ERR-RESOURCE` budget remains); explicit CPU rate is cooperatively throttled at checkpoints and exec-bridge children inherit the node environment. Memory quota/value accounting, jobs/task/thread caps and per-invocation overrides are not enforced, and in-process overruns map to 422 rather than exit 70/71. The suite is `python3 tests/distributed/run_distributed_suite.py` (49 cases, 0 skipped; 47 crate tests: 41 unit and 6 integration, including 2 `resource_contract` tests).

### 3.14 Post-V1 runtime: effect handlers and detached tasks

#### `themis-post-run`

Usage:

```
usage: themis-post-run [--json] [--entry NAME] [--max-steps N] [--max-tasks N]
                       [--max-call-depth N] [--max-handler-depth N]
                       [--max-trace N] [--max-resumes N] [--max-sleep-ms N]
                       FILE|-
```

The runtime executes the post-V1 AST subset for user-defined effect handlers (`effect`, `perform`, `handler ... with`, `resume`) and detached tasks (`detached task`). Detached tasks run as real independent workers and join at program exit. With `--json` one JSON run report is printed; exit status is `0` on success, `1` on a parse or runtime failure (a JSON report is still printed), and `2` on usage or I/O errors. User-defined effects are not lowered to TIR and structured-scope V1 tasks remain the only TIR task form. The suites are `python3 tests/effect-handlers/run_effect_handlers_suite.py` (42 cases: 20 positive, 22 negative) and `python3 tests/detached-tasks/run_detached_tasks_suite.py` (28 cases: 14 positive, 14 negative; `themis-post` 13 tests).

### 3.15 Self-hosted bootstrap

The bounded self-hosted bootstrap is driven by `scripts/selfhost-bootstrap.sh` and the conformance runner `python3 tests/selfhost/run_selfhost_suite.py`. It uses the existing `themis-lower`, `themis-build` and `tir-check` binaries as stage0 and builds the Themis-authored SB-0.1 + R1-R4 compiler front end (`selfhost/compiler.themis`, generated by Option A from `selfhost/src/` fragments through `scripts/build_selfhost.py`) through stage1, stage2 and stage3. R5 accepts and erases the bounded post-V1 `secret T`/`declassify`/`refine` subset while honestly rejecting the remaining post-V1 surface, and R6.0-R6.7 adds the self-host checker acceptance corpus (`--json --check FILE` in the launcher), including the R6.7 slice in 0.8.0: stage0-shaped diagnostic fields/rendered text with exact parity for 19 marked fixtures across 10 codes, per-file multi-module spans with 5 span-parity negatives, the return-position match-arm mismatch fix, and the `--span-table PATH` compile-mode option that writes the `themis.selfhost_span_table.v1` TIR function-span sidecar (860 rows, 149,416 bytes, sha256 `d0d68caf35a0f3ffc2ecf69093ece1d619970bc47cb4920fa8025e7343cb6453`; stage1 and stage2 byte-identical; TIR unchanged), validated by `tests/selfhost/typecheck-corpus/check_span_sidecar.py`; the worker stack is 128 MiB. S38 Patch A (commit `8536f7a4`; current records refreshed at `d5637c46`) adds rich-source checker safety in `selfhost/src/50_checker.themis` (`ck_stmts` progress guard, `ck_string` unterminated-string diagnostic + advance past line, `ck_atom` unknown-token diagnostic, `ck_let` missing-`=` diagnostic; aggregate 406,185 B / 6,257 lines / 860 declarations, sha256 `c2f1f595...`): `check_program` now returns clean SYN JSON (`SYN-EXPECTED-TOKEN`, `SYN-UNTERMINATED-STRING`, `SYN-DISALLOWED-TOKEN`, `SYN-EXPECTED-EXPR`) with exit 0 and no SIGSEGV on malformed input; `compile_program` (`ERROR: SYN`, exit 1) and valid-module TIR are unchanged. The clean canonical suite records **447/447** checks at `8536f7a4` (`RESULTS` committed `27b7f361`; 358.54 s, stage1 self-compile 1,913,847,808 B / 29.627 s, runner max RSS 2,477,031,424 B): 105 SB-0.1 checks, 340 full-language corpus checks, one generator check and one gate check; the full-language corpus records **340/340** at `3fe125aa` (`RESULTS` committed `0afbae6f`; 197.66 s, stage1 self-compile 2,477,080,576 B / 28.728 s, runner max RSS 2,477,096,960 B; 31 positive programs: 28 native executables and 3 libraries, and 20 negatives); the workspace bridge records **16/16** at `400394e4` (`RESULTS` committed `c06713de`; 77.25 s, max RSS 2,475,425,792 B). R6.7 checker acceptance is **81/81** (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 positives built and run, 11 check-only; 19 exact diagnostic-parity + 5 multi-module span-parity fixtures) on stage0 and on selfhost stage1/stage2 (stage1 2.36 s / 60,342,272 B; stage2 2.40 s / 60,522,496 B; stage1 binary `7c512a9c...`; stage2 binary `a58cb30b...`); typecheck expectations are unchanged. Stage1 and stage2 emit byte-identical TIR for the compiler source (26,433,726 bytes, sha256 `524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f`; `tir-check` digest `227ced8d...`), stage2 and stage3 object files are byte-identical (15,058,168 bytes, sha256 `437bbb179380908f2791bdc435b0c956f98e229c1a7dcf5e444de34beffe7877`), stage1 lowered TIR is 25,692,732 bytes (sha256 `7989b7989d6f858f0cb605a1e79b28a9d0d553de52bafad069f845719c296b41`), stage1 object sha256 is `dda1c8a7...`; the launcher regression is 5/5. The pre-Patch-A values (rich aggregate `145363b0...` / 404,716 B, TIR `aea6d736...` / 26,397,790 B, object `581d83e0...` / 15,025,832 B, lowered TIR `7af93458...` / 25,657,894 B, stage1 object `1991c50d...`, span `e356442d...`, and the 0.7.0 clean records at `9830f5c`/`6c64aa8`, `1daf7a2`/`20decc6`, `6c64aa8`/`1daf7a2`) remain history and describe the earlier source. Stage0-to-stage1 is a declared structural projection for the SB-0.1 corpus, not byte equality; R1-R6 programs are verified by execution agreement, `tir-check` and byte-identical stage1/stage2 TIR. The launcher accepts `--jobs N|auto` and `--memory-limit SIZE|auto`, mapping to `THEMIS_RESOURCE_JOBS` and `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES`, and `--span-table PATH` in compile mode; the gates run with `--memory-limit 3072 --jobs 2`. The compiler self-build declares a recursion budget of 4,000,000 frames versus the default 1024 for user programs. Only the SB-0.1 + R1-R4/R5/R6.7 compiler front end is self-hosted; the backend, LLVM, linker, verifier, diagnostics, block/instruction TIR spans/source maps and full V1 language are not; parity for the remaining 62 cases, diagnostic ordering, function-only sidecar maps, `COH-GEN-OVERLAP`, mono caps/const budgets and compiler-source checker acceptance remain open, and the V1 compiler remains Rust and non-self-hosted. THEMIS-SELFHOST-001 is 0.8.0 (S38 Patch A is a safety re-record within 0.8.0). The coverage matrix is [`docs/design/selfhost-full-language-coverage.md`](design/selfhost-full-language-coverage.md).

### 3.16 Release set 0.7.0 tools and workflows

The following tools and workflows are included in release set 0.7.0 (2 January 2027) and recorded in [CHANGELOG 0.7.0](../CHANGELOG.md#070---2027-01-02) and the [release notes](releases/v0.7.0.md). Release 0.6.0 and earlier items remain part of the tool set and are recorded in their changelog sections.

**Selfhost 0.8.0 and R6.7 diagnostic parity/spans.** THEMIS-SELFHOST-001 0.8.0 adds stage0-shaped diagnostic fields and rendered text, exact diagnostic parity for 19 marked fixtures across 10 codes (including related/remediation/subject and seven-field spans), per-file multi-module spans for 5 span-parity negatives, and the return-position match-arm mismatch fix. `selfhost/launcher.c` accepts `--span-table PATH` in compile mode and writes the `themis.selfhost_span_table.v1` function-span sidecar (860 rows, 149,416 bytes, sha256 `e356442d...`; stage1==stage2; TIR unchanged), validated by `tests/selfhost/typecheck-corpus/check_span_sidecar.py`; the worker stack is 128 MiB. Typecheck corpus 81/81 (16 positive, 65 negative; 37 codes; 7 multi-module; 5 built+ran, 11 check-only); Option A 7 fragments, 404,716 bytes, sha256 `145363b0...`; fixed point TIR 26,397,790 bytes (`aea6d736...`) and object 15,025,832 bytes (`581d83e0...`). Clean canonical 447/447 at `9830f5c` (`RESULTS` `6c64aa8`), workspace 16/16 at `6c64aa8` (`RESULTS` `1daf7a2`), corpus 340/340 at `1daf7a2` (`RESULTS` `20decc6`). Limits: parity for the remaining 62 cases, diagnostic ordering, function-only sidecar without block/instruction/ECMA-426/DWARF maps, `COH-GEN-OVERLAP`, mono caps/budgets and compiler-source checker acceptance remain open; no full V1 self-hosting claim.

**R9 C0 extended source-subset compiler.** `tests/selfcontained/run_source_test.py` records 22 cases (21 audited targets + fail-closed `unsupported_while`); independent audit PASS over 21 targets and 22 artifacts including chain C1, 0 source findings. The opt-in extended TIR/codegen path adds records (nested fields, literals, field access/assignment, record parameters/returns), `div`/`rem`, boolean `and`/`or`, bitwise builtins `int_and`/`int_or`/`int_xor`/`int_shl`/`int_shr`, `Text` `text_slice`/`text_byte_at`/`byte_text`, observed identity `Option` match forms, and an extended ABI (12,288-byte frames, `Text` arguments/results, more than eight arguments via spill areas, 16-byte branch parameter copies, 256 MiB extended startup map). Driver 1,288,640 bytes sha256 `b449acff...`; targets remain 66,560-byte Tier A0 Mach-O; legacy TIR targets (13) and backend/driver 13/13 suites remain byte-identical. `run_selfcontained_chain.py --compile-only` records C0→C1 compile/audit PASS with `complete=false`; the full chain exits 1 at C1→C2 `COMPILE-FAIL` because C1 is the hello application; chain mock self-test 25/25. Limits: C0 is a stage0/clang-built `libSystem` bootstrap tool; the front end rejects the 167,498-byte combined driver source; the current compiler source (377 functions, 2,559 blocks, max 46 blocks, 3,012,388 bytes TIR, 14 records, max 14 parameters) exceeds the front end and 6-function/16-block backend caps; `Text` `eq`/`ne` is a word compare; no file I/O helpers/`themis_main` shim; string building is quadratic and allocates via `mmap`; no C1/C2/C3 fixed point or clean-env compiler self-compile.

**Consumer build-record verification and THEMIS-PKG-001 0.2.1.** `themis-pkg verify-build-record <RECORD> [--record FILE] [--manifest FILE] [--lock FILE] [--store DIR] [--root-dir DIR] --artifact PATH [--module-objects DIR] [--plan FILE] [--tir FILE] [--module-tir DIR]` checks canonical JCS bytes of the closed record and recomputes `record_hash`, root manifest/lock, module table, module graph/interfaces, `themis.build_plan.v2` hash, per-module or merged TIR hashes and SHA-256 of existing executable/object, module objects and optional plan/TIR evidence. It writes nothing, needs no network and never rebuilds native artifacts; missing/unreadable evidence is `PKG-ERR-BUILD-RECORD`, digest mismatches are `PKG-ERR-HASH-MISMATCH`, and non-canonical/malformed records are `PKG-ERR-SCHEMA`. The TIR hash record correction distinguishes the TIR canonical-form 0.0.9/0.0.10 SHA-256 hash record from the D-01 `jcs-rfc8785-1` digest records; the seed build record uses 0.0.10 TIR hashes. Packages record 81/81 (7 build-record + 8 verification cases), `themis-pkg` 59 crate tests, 12 seed records/68 probes; manifest 1.0/1.1, the module-table record and the build-record record kinds are unchanged. Limits: existing artifacts are hashed, not rebuilt; two-build reproducibility is a consumer procedure; toolchain identity is not bound and the record is unsigned; recomputation uses current compiler sources.

**Import external enum references and layout witnesses.** `948885d` lets `--emit-module-tir`/`--separate` use the real external `module_id` enum type form when the imported enum name is unique across direct providers and does not collide with a target-local top-level name, with a local layout-witness declaration validated by the link verifier and prefixed local materialization on collision; tampered/removed witnesses are rejected with `MOD-ERR-INTERFACE-MISMATCH`, and a hand-written external enum TIR without a witness fails `LLVM-E-ABI`. Imports 54/54 (13 positive, 37 negative, 1 TIR-build, 3 legacy); `themis-modules` 32 tests; `themis-llvm` lib 132 tests. Limits: external record aliases, enum/record layout in `module.imports`, third-module provider types, cross-module function values, generic exports, traits/impls, `--lib --separate` and runtime loading remain unimplemented; the default build remains merged.

**Compiler build memory admission (task-66).** `themis-build --workspace --separate` admits per-module estimates `32 MiB + 80*TIR bytes + 32*source bytes` against `memory_limit - driver_reserve`, lowers concurrency with deterministic `RES-W-MEMORY-PRESSURE` and refuses an inadmissible unit before clang with `RES-E-UNIT-TOO-LARGE`, exit 1, no output paths. `tests/runtime-perf` records 28/28 checks. Clean capture at `f83bf78`: stage0 `--lib --tir` 22.307 s / 1,899,266,048 B RSS with unchanged outputs; 3-module jobs3/64MiB serializes with warning and identical outputs; 10-module chain jobs8/256MiB 0.480 s vs 0.201 s (2.38x) with identical objects/executable; 2000-function module refused at 256MiB; selfhost compile 16.174 s opt2 vs 18.001 s opt0. Tracked baseline at `6d0a60f` is a dirty capture (22.5326 s; 0.5843 vs 0.2130 s; 0.7539 s refusal). Limits: link step and clang/linker children not sampled; RLIMIT/measured feedback remain R2/R3; timings non-normative.

**Network/TLS readiness (task-67).** `poll(2)` accept readiness with slices of at most 2 ms and `TCP_NODELAY` on connected and accepted TCP streams, with no ABI symbol change (69) or new capability. `tests/stdlib/network-perf` records 13/13 checks: HTTP connection-per-request close 0.299→0.0142 s (21.0x; p50 2.95 ms→39 µs), TLS accept 0.632→0.270 s (2.34x), TLS connection-per-request 0.235→0.120 s (1.95x); keep-alive 400 HTTP in 0.0138 s; four-worker TLS 1,075 handshakes/s. TLS session reuse is rejected and disabled because a resumed SecureTransport session crossed a certificate rotation (`tls-rotate`: first=5, second=-7); the worker-blocking workload records a CPU task queued behind four blocking workers. Host-runtime 152, `host_bindings` 13/13 tests, stdlib 367; the design note is [`docs/design/network-io-performance.md`](design/network-io-performance.md). Limits: blocking calls remain; TLS session reuse is disabled; non-blocking event-loop I/O is design-only; loopback timings are non-normative.

### 3.17 Release set 0.8.0 experimental candidate — Option A C1 subset compiler

Release set 0.8.0 adds the **Option A C1 subset compiler candidate** (S28; code `01209e9a`), recorded in [CHANGELOG 0.8.0](../CHANGELOG.md#080---2027-01-02) and the [release notes](releases/v0.8.0.md). It is an experimental/candidate artifact only: `release_evidence=false`; it is not a full V1 compiler, not a full self-hosted compiler, not a clean-VM or externally signed-off release and not production-ready. It is the self-contained Option A C1 subset compiler, distinct from the older R6 "Option A" fragment-composition generator. The 0.7.0 and earlier workflows in section 3.16 and the other recipes remain retained; no new release binary is added.

**Build the stage0 seed C0'.** The seed is built by stage0 `themis-lower`/`themis-build` plus `clang`/ld64; it is allowed only to produce C1 and its audit is non-gating.

```text
python3 scripts/build_option_a_compiler.py --out-dir /tmp/option-a-c0
# produces /tmp/option-a-c0/option-a-compiler:
#   1,180,544 B, SHA-256 53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77
```

**Run the candidate chain.** S is `selfhost/selfcontained/option_a/compiler.themis` (122,507 B / 2,203 lines / 272 functions; source SHA-256 `aae5cc83...`). The real `option-a` chain compiles S with C0' to C1, C1 to C2 and C2 to C3; require C1 = C2 = C3.

```text
python3 scripts/run_selfcontained_chain.py option-a \
  --c0 /tmp/option-a-c0/option-a-compiler \
  --source selfhost/selfcontained/option_a/compiler.themis \
  --fixture examples/hello.themis \
  --output-dir /tmp/option-a-chain --report /tmp/option-a-chain.json
```

Expected candidate result: `RESULT: PASS`, `MODE: chain`, `BOOTSTRAP: option-a`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, `CHAIN: complete=True fixed_point=True`, C0' `53a9a77d...`, C1/C2/C3 each **4,767,744 B**, SHA-256 `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613`. `--fixture-manifest` can supply the four audit fixtures (`hello_write`, `text_concat`, `call_record_arg`, `argv_fs`); the manifest format is documented in [`tests/selfcontained-audit/README.md`](../tests/selfcontained-audit/README.md). Compiling S three times is memory-heavy: recorded audit timings are 7.08 s / 2.08 GB (C0'→C1), 21.59 s / 2.62 GB (C1→C2) and 21.43 s / 2.35 GB (C2→C3); the reviewer's independent C1 compile was 23.64 s / 2.21 GB.

**Audit and fixtures.** The independent audit (first audit commit `7433c64f`, second independent review `60f0727a`) records Tier A0 PASS for C1/C2/C3: `codesign --verify --strict`, tamper execution killed (`-9`), no `LC_LOAD_DYLIB`, no undefined symbols and no tool-string findings; 7 source files scanned with 0 source findings. The chain report records 35 clean-env checks with `all_path_isolated: true` and `forbidden_tools_resolvable: false`; the four fixtures pass at all four stages (hello_write exit 12 stdout `hello themis`; text_concat exit 4 stdout `abcd`; call_record_arg exit 42; argv_fs arg `hello` exit 42 stdout `hello`). See [`docs/design/option-a-c1-audit.md`](design/option-a-c1-audit.md) and [`tests/selfcontained-audit/RESULTS.md`](../tests/selfcontained-audit/RESULTS.md) for commands, pins and limits.

**Candidate limits.** The supported subset is Int/Bool/Text, functions/recursion, let/assignment, expression if/match, records and record-literal call arguments, field access/assignment, `text_concat`/`text_len`/`text_byte_at`/`text_slice`/`byte_text`, bitwise builtins, Text content equality/ABI, argv/fs runtime calls, region/allocator heap and the compiler's own source S. Loops, imports, traits, generics, enums, arrays, bytes, closures, full match forms, string escapes and a bump heap are unsupported; the full V1 language, standard library, package/module system, full diagnostics and TIR 0.0.10 parity are not claimed. Emitted targets are mode `0644`; direct execution requires `chmod 0755`. C1 compile-S is O(n²) and peaks at ~2.62 GB RSS; S29 memory/scalability work was not landed and was reverted; the `themis-run` footprint guard (~2–3x RSS; hard ceiling ~3.67 GB on the recorded host, clamping a 4096 MB request) currently blocks the C0'->C1 regression run. R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure remain pending. the C0' build-report limit text and OPTION-A/option_a README top status were refreshed in `dc181b7d` (C0' hash unchanged; the S28 audit observation remains historical). No full conformance/cargo/mutation rerun was performed for 0.8.0; the v0.7.0 records remain historical; the independent 0.8.0 audit addendum is recorded in section 14 of [post-v1-audit.md](design/post-v1-audit.md) (commit `f98d4fa`; audited release commit `8b323e8`; code/source `01209e9`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains.

### 3.18 Release set 0.9.0 experimental candidate — Option A C1 S31, memory metric and guarded RSS

Release set 0.9.0 adds the **Option A C1 subset compiler candidate at S31** (source code `417d5665`; release baseline `20041874`), recorded in [CHANGELOG 0.9.0](../CHANGELOG.md#090---2027-01-02) and the [release notes](releases/v0.9.0.md). It is candidate/experimental evidence only: `release_evidence=false`; not a full V1 compiler, not a full self-hosted compiler, not a clean-VM or externally signed-off release and not production-ready. The 0.8.0 S28 workflow in section 3.17 and the 0.7.0 tool section remain history. No new release binary is added; `themis-run` gains a memory-metric option.

**Build the stage0 seed C0' and run the S31 chain.** The seed is built by stage0 `themis-lower`/`themis-build` plus `clang`/ld64; it is allowed only to produce C1 and its audit is non-gating.

```text
python3 scripts/build_option_a_compiler.py --out-dir /tmp/option-a-s31
# produces /tmp/option-a-s31/option-a-compiler:
#   1,329,872 B, SHA-256 3ae1d5f514b09a2a50747680eae8431d5fbc5494207f454f0975e9c9a1c7754e

python3 scripts/run_selfcontained_chain.py option-a \
  --c0 /tmp/option-a-s31/option-a-compiler \
  --source selfhost/selfcontained/option_a/compiler.themis \
  --fixture examples/hello.themis \
  --output-dir /tmp/option-a-s31-chain --report /tmp/option-a-s31-chain.json
```

S is 133,096 B / 2,304 lines / 280 functions (source SHA-256 `52965603...`); C1 = C2 = C3 = 4,767,744 B (SHA-256 `ceb7860c...`). Expected: `RESULT: PASS`, `MODE: chain`, `BOOTSTRAP: option-a`, `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`, `CHAIN: complete=True fixed_point=True`.

**S31 escapes, fixtures and tests.** S31 implements `u{HEX}` string escapes only: uppercase hex, 1-6 digits, no leading zeros, Unicode scalar 0..10FFFF non-surrogate, UTF-8; printable ASCII and backslash literal; no backslash escapes; malformed escapes and raw control/non-ASCII exit 1 with no artifact. S30's initial backslash escapes were non-conformant and are corrected. Run the S31 conformance runner with `python3 tests/selfcontained/run_option_a_s31_test.py` (34 cases: 3 positive, 26 fail-closed negatives and 5 narrow hash pins). S31 fixtures are `string_escapes` (target SHA-256 `948db529...`), `backslash_literal` (`4f4e1685...`) and `unicode_escapes` (`feca7e5f...`), all 1,064,960 B and exit 42; the four narrow fixtures remain `hello_write`, `text_concat`, `call_record_arg` and `argv_fs`. The recorded chain has 28 fixture stage runs (7 fixtures x 4 stages) and 59 clean-env checks. Suites: S31 34/34, S30 13/13, S2 5/5, S3 17/17, S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20, S11 14/14. S28 independent audits `7433c64f` and `60f0727a` remain history; the independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](design/post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains.

**Memory metric and guarded RSS.** `themis-run` now accepts `--memory-metric rss|footprint` (or `=METRIC`), reads ambient `THEMIS_RESOURCE_MEMORY_METRIC` as wrapper-only input, and accepts config key `memory_metric`; precedence is flags > ambient environment > config > default `footprint`. The selected metric is compared with the unchanged `B + max(32 MiB, B/10)` watchdog threshold; it does not change the budget, clamp or ABI. Invalid CLI/env values exit 2 (`RES-E-USAGE`); invalid config values exit 2 (`RES-E-CONFIG`). The run record adds requested/effective metric and `child.resident_bytes`/`child.footprint_bytes`; `child.peak_rss_bytes` remains the selected-metric peak. Use RSS for the guarded Option A runs, serial, one heavy run at a time:

```text
# C0' -> C1, cap 2560MiB
compiler/target/release/themis-run --memory-metric rss --memory-limit 2560MiB \
  --resource-report /tmp/c0-to-c1.resources.json \
  /tmp/option-a-s31/option-a-compiler compile \
  selfhost/selfcontained/option_a/compiler.themis -o /tmp/C1.macho
chmod 0755 /tmp/C1.macho
# C1 -> C2 and C2 -> C3, each at cap 3072MiB
compiler/target/release/themis-run --memory-metric rss --memory-limit 3072MiB \
  --resource-report /tmp/c1-to-c2.resources.json \
  /tmp/C1.macho compile selfhost/selfcontained/option_a/compiler.themis -o /tmp/C2.macho
chmod 0755 /tmp/C2.macho
compiler/target/release/themis-run --memory-metric rss --memory-limit 3072MiB \
  --resource-report /tmp/c2-to-c3.resources.json \
  /tmp/C2.macho compile selfhost/selfcontained/option_a/compiler.themis -o /tmp/C3.macho
```

Recorded S31 guarded serial RSS: C0'->C1 exit 0, child peak **2,126,938,112 B / 7.95 s** (free 53% -> 48%); C1->C2 exit 0 **1,210,499,072 B / 3.37 s**; C2->C3 exit 0 **1,237,286,912 B / 3.16 s**; swap unchanged; watchdog not triggered. The C0'->C1 margin is still tight: S30's natural peak was 2,755,330,048 B, sampled above the 2560MiB cap between watchdog samples. S29-RSS/S30 memory work and S31 guarded success do not fix memory or reclaim fallback mmaps.

**Candidate limits.** The subset is Int/Bool/Text, functions/recursion, let/assignment, expression if/match, records and record-literal call arguments, field access/assignment, `text_concat`/`text_len`/`text_byte_at`/`text_slice`/`byte_text`, bitwise builtins, Text content equality/ABI, argv/fs runtime calls, region/allocator heap, wide bump-heap allocation and S; loops, imports, traits, generics, enums, arrays, bytes, closures, full match forms and full V1 language/stdlib/package-module/toolchain support are not claimed. The rich `selfhost/compiler.themis` (404,716 B; 860 function declarations) is not compiled by C1; the gap analysis is static planning only. S31 fail-closed escape handling has no `SYN-INVALID-ESCAPE` diagnostics registry entry. Fallback mmaps are per-allocation and not reclaimed; narrow record/`byte_text` and `rt_alloc` inline mmap remain unchecked; the page-granular seed allocator and O(n²) emitter remain. Emitted targets are mode `0644` and require `chmod 0755`. R7 external/third-party sign-off, R8 clean-VM/hidden-dependency closure and the independent 0.9.0 audit addendum remain pending. No full conformance/cargo/mutation rerun was performed for 0.8.0 or 0.9.0; the v0.7.0 records remain historical. TCB manifests are unchanged; formatting residual declared.

### 3.19 Release set 0.10.0 experimental candidate — Option A S38 rich compiler, Patch A and refreshed selfhost records

Release set 0.10.0 adds the **Option A S38 rich compiler candidate** and refreshed S38 selfhost records at release baseline HEAD `d5637c46` (S38 implementation `8536f7a4`), recorded in [CHANGELOG 0.10.0](../CHANGELOG.md#0100---2027-01-02) and the [release notes](releases/v0.10.0.md). It is candidate/experimental evidence only: `release_evidence=false`; not a full V1 compiler, not a full self-hosted compiler, not a clean-VM or externally signed-off release, not production-ready; the TIR backend remains **stage0/LLVM**. Release 0.9.0 and its workflow in section 3.18 remain history. No new release binary is added; `themis-run` gains the host-memory preflight.

**Final S38 pins.** C0' `1,478,560 B` `fd56ac70...`; S `selfhost/selfcontained/option_a/compiler.themis` `149,358 B / 2,502 lines / 280 functions` `ff7b8701...`; C1=C2=C3 `4,767,744 B` `be2d7e7a...`; rich source `406,185 B / 6,257 lines / 860 declarations` `c2f1f595...` (aggregate) and assembled `410,700 B / 6,330 lines / 865 declarations` `af444311...`; rich target `15,007,744 B` `33084585...`; output_sink `1,064,960 B` `cf8f1512...` (stacksize 0). Rich target compiles the recorded R6.7 source to TIR `26,397,790 B` `aea6d736...` (recorded fixed point) and the patched S38 source to `26,433,726 B` `52484409...`.

**Check the aggregate and assemble the rich wrapper.** `scripts/build_selfhost.py --check` validates the rich aggregate; `scripts/build_rich_option_a.py` inserts the five-function `themis_main` wrapper (check/compile modes, 32 MiB stream copy buffer) before the final module `end`.

```text
python3 scripts/build_selfhost.py --check
python3 scripts/build_rich_option_a.py --out /tmp/rich-assembled.themis --report /tmp/rich-assembly.json
# /tmp/rich-assembled.themis: 410,700 B, SHA-256 af444311c249febe3a1d29c73abcfa37f02a356ebb30abdb89adcb2e85e20c61
```

**Run the S38 focused/guarded tests.** Build C0' and the S31-style chain as in section 3.18 with the S38 pins; then run the S38 focused fixture/audit test and the guarded runner. The recorded guarded run compiles C1 via C0' and C2/C3 via C1 with a 3072 MiB RSS cap and `--memory-preflight refuse`, and compiles the assembled rich source twice at 3072 MiB.

```text
python3 tests/selfcontained/run_option_a_s38_test.py
python3 tests/selfcontained/run_option_a_s38_guarded.py
```

**Compile the rich target and full self-source TIR.** The C1 chain target is compiled from the assembled rich source; the rich target then compiles `selfhost/compiler.themis` into TIR. Use `--memory-preflight refuse --memory-metric rss --memory-limit 3072MiB` and a resource report, one heavy run at a time.

```text
compiler/target/release/themis-run --memory-preflight refuse --memory-metric rss \
  --memory-limit 3072MiB --resource-report /tmp/rich-compile.resources.json \
  /tmp/C1.macho compile /tmp/rich-assembled.themis -o /tmp/rich-compiler.macho
# /tmp/rich-compiler.macho: 15,007,744 B, SHA-256 33084585b0d2bf959408b60463b7a2c3c6ede7ad2ac8c71281f26914464ed914

compiler/target/release/themis-run --memory-preflight refuse --memory-metric rss \
  --memory-limit 3072MiB --resource-report /tmp/self-source.resources.json \
  /tmp/rich-compiler.macho compile selfhost/compiler.themis -o /tmp/s38-self.tir
# /tmp/s38-self.tir: 26,433,726 B, SHA-256 524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f
tir-check --document --json /tmp/s38-self.tir
```

Compiling the recorded R6.7 source (`git show 48176bf9:selfhost/compiler.themis`, 404,716 B, SHA-256 `145363b0...`) with the same rich target yields 26,397,790 B, SHA-256 `aea6d736...`, exactly the recorded stage1==stage2 fixed-point TIR. Patch A safety checks: `check examples/invalid.themis` -> `SYN-EXPECTED-TOKEN`, `check tests/selfcontained/option_a/neg_string_unterminated.themis` -> `SYN-UNTERMINATED-STRING`, `check` a generated `ret @` -> `SYN-DISALLOWED-TOKEN`, all JSON exit 0, no SIGSEGV; `compile` on those inputs exits 1 with `ERROR: SYN`, no output. TIR parity is strict-equal for six pure modules, normalized for `text_concat`/`hello_write`, and shape-only for stage0-rejected `records_simple`; `coverage.obligations` Patch B is not landed.

**Host-memory preflight.** `themis-run` accepts `--memory-preflight off|warn|refuse` (or `=MODE`; default `off`), ambient `THEMIS_RESOURCE_HOST_PREFLIGHT` (wrapper-only), and config key `host_memory_preflight`; precedence is flags > ambient environment > config > default `off`. `--host-min-free-percent` (default 15) and `--host-min-swap-free-mb` (default 256) are CLI-only. In `refuse` mode the wrapper exits 73 `RES-E-HOST-MEMORY` before spawning when an explicit memory limit plus max(512 MiB, limit/4) reserve does not fit available host memory, available host memory is below the floor, or swap is nearly exhausted while host memory is below 25% available; `warn` prints `RES-W-HOST-MEMORY` and continues. The preflight is a launch-time guard, not a resource guarantee; it does not change child budgets or the contract. Runner tests: 77 library + 27 integration; the `tests/runtime-resources` Python suite was not rerun for this slice (26 recorded checks remain historical). The recorded guarded S38 runs were serial and observed host free 64-65% and stable swap.

**Refreshed S38 selfhost records at `d5637c46`.** Run the selfhost suites serially with the recorded preflight: canonical **447/447** at `8536f7a4` (`RESULTS` `27b7f361`; 358.54 s, stage1 self-compile 1,913,847,808 B / 29.627 s), corpus **340/340** at `3fe125aa` (`RESULTS` `0afbae6f`; 197.66 s, stage1 self-compile 2,477,080,576 B / 28.728 s), workspace **16/16** at `400394e4` (`RESULTS` `c06713de`; 77.25 s), typecheck **81/81** on stage0 and stage1/stage2 (16 positive, 65 negative; 19 exact + 5 span parity; stage1 2.36 s / 60,342,272 B; stage2 2.40 s / 60,522,496 B), span sidecar 860 rows / 149,416 B sha256 `d0d68caf...`, stage1==stage2 TIR 26,433,726 B sha256 `52484409...`, stage2==stage3 object 15,058,168 B sha256 `437bbb17...`, launcher 5/5. Pre-Patch-A values remain history.

```text
python3 tests/selfhost/run_selfhost_suite.py
python3 tests/selfhost/corpus/run_full_corpus.py
python3 tests/selfhost/run_workspace_suite.py
```

**Candidate limits.** The rich compiler is SB-0.1 + R1-R6.6 with no imports, standard library or full V1 checker; TIR backend remains **stage0/LLVM**. `compile` mirrors `compile_program` (syntax -> TIR, no typecheck); stage0 runs the V1 checker. `coverage.obligations` rich `absent` vs stage0 `proven` is a known gap (Patch B not landed); exports stay internal; `out_span=0`; there is no atomic output rename; wrapper source is <= 1 MiB and each stream buffer <= 32 MiB; the 128 MiB stack applies only to out+wide targets. S36/S37 runner pins are historical; the S37 fixture checks still pass while the nine changed S/rich/assembled pins are superseded by S38. R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure remain pending; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. No full conformance/cargo/mutation rerun was performed for 0.8.0, 0.9.0 or 0.10.0; the v0.7.0 records remain historical. TCB manifests are unchanged; formatting residual declared.

## 4. Workflow recipes

Each recipe is a sequence of commands that was run against the tracked tree. The recipes share one shell variable:

```
B=compiler/target/release
```

### 4.1 Check, lower and verify a source program

```
$ $B/themis-parse examples/hello.themis
ok
$ $B/themis-check --check examples/hello.themis; echo "exit=$?"
ok
exit=0
$ $B/themis-lower --json examples/hello.themis > hello.tir.json; echo "exit=$?"
exit=0
$ $B/tir-check --document hello.tir.json; echo "exit=$?"
{"canonicalization_version":"0.0.9","digest":"c990ffd07bdefa4e58cdfdc8729998580e5b5e9886e24cc77464d7f17f961344","hash_algorithm":"sha-256"}
exit=0
$ $B/tir-verify --json hello.tir.json | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d["verdict"], d["verifier"], d["verifier_version"], d["ruleset"], d["tir_schema_version"], len(d["claims"]))'
pass themis-verify 0.1.0 themis-verify.obligations.v3 0.0.9 11
```

`tir-verify` reports `pass` when no claim is `fail`; a claim whose analysis is outside the declared fragment is `unknown` with a rule such as `CAP-ANALYSIS-INCOMPLETE`, and an `unknown` claim does not count as `proven_static`. The hello program reports all 11 obligation ids as `proven_static` under ruleset v3. Under the WP-32 pass-3 closure the V1-in-scope unknown count is 0; the remaining conditions that produce `unknown` are out-of-subset or out-of-fragment classifications (with `proof_rejected` internal proof-checker consistency), and the accepted verification-depth limits are RC11 model-checking depth and the ABI `LOAD-01` object-file contract; see [`docs/design/verifier-release-record.md`](design/verifier-release-record.md).

### 4.2 Build and run a native executable

```
$ $B/themis-build examples/hello.themis -o out/hello --source-root .; echo "exit=$?"
themis-build: ok exe=out/hello provenance=out/hello.provenance.json source_map=out/hello.sourcemap.json span_table=out/hello.span_table.json
exit=0
$ file out/hello
out/hello: Mach-O 64-bit executable arm64
$ ./out/hello; echo "exit=$?"
exit=42
```

The same build from a TIR document:

```
$ $B/themis-build --tir hello.tir.json -o out/hello2 --source-root .; echo "exit=$?"
themis-build: ok exe=out/hello2 provenance=out/hello2.provenance.json source_map=out/hello2.sourcemap.json span_table=out/hello2.span_table.json
exit=0
$ ./out/hello2; echo "exit=$?"
exit=42
```

The exit status is the low 8 bits of the `Int` result of `themis_main`.

### 4.3 Agent request over the JSON envelope

```
$ $B/themis-agent --request spec/agent/fixtures/request.parse_validate.json | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d["op"], d["ok"], [x["code"] for x in d["result"]["diagnostics"]])'
parse_validate True ['SYN-EXPECTED-TOKEN']
```

```
$ $B/themis-agent --request spec/agent/fixtures/request.tir_validate_canonicalize.json; echo "exit=$?"
{"canonicalization_version":"jcs-rfc8785-1","error":{"code":"AGENT-ERR-NOT-FOUND","details":{"kind":"source_revision","subject_id":"rev-0002"},"message":"Referenced subject does not exist in the agent host"},"ok":false,"op":"tir_validate_canonicalize","record_kind":"themis.agent_response.v1","request_id":"req-tir-001","schema_version":"1.0"}
exit=1
```

The bundled `request.tir_validate_canonicalize.json` and `request.apply_typed_patch.json` name source revisions the host does not hold, so they answer `AGENT-ERR-NOT-FOUND` and exit `1`. The fixtures under `spec/agent/fixtures/response.*.json` record the expected response shapes; the conformance suite is `python3 tests/agent/run_agent_suite.py` (52 cases).

### 4.4 Run the agent benchmark

```
$ $B/themis-bench run --seed 1 --both
```

The output is the block recorded in §3.6 and in [Getting started](getting-started.md#the-agent-benchmark). The header lines are:

```
corpus_version: v1
corpus_sha256: 0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d
seed_manifest_version: v1
seed_manifest_sha256: 5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22
seeds: 1
report_id: report-seed-1-arm-both
report_content_hash: b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4
threshold_state: fixed
solved_counts: syntax_reference_arm=24 cold_start_arm=24
```

Check the corpus before a run with:

```
$ $B/themis-bench verify
task_count: 24
strata_counts: unit_level=8 repository_level=6 contamination_free_contest=5 terminal_agentic=5
corpus_sha256: 0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d
seed_manifest_sha256: 5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22
```

### 4.5 Translator report, TCTL check, policy evaluation and assurance verification

```
$ $B/themis-translate generate --tir hello.tir.json --profile human_review --out report.json; echo "exit=$?"
exit=0
$ $B/themis-translate validate --report report.json --evidence tests/translator/fixtures/evidence-mock.json
{"findings":[],"invalid_reason":null,"report_id":"rpt_human_review_c990ffd07bde","status":"valid","tctl_validation":{"findings":[],"registry_id":"themis-tctl-terminology","registry_path":"spec/tctl/terminology-registry.json","registry_version":"0.0.2","status":"valid","validator_version":"0.1.0"},"validator_version":"0.1.0"}
$ $B/themis-translate tctl --report report.json; echo "exit=$?"
{"findings":[],"registry_id":"themis-tctl-terminology","registry_path":"spec/tctl/terminology-registry.json","registry_version":"0.0.2","status":"valid","validator_version":"0.1.0"}
exit=0
```

The policy engine reads an evaluation input, not a raw report: a translator report presented as evidence is rejected by the rule `POL-TRANSLATOR-NOT-EVIDENCE`.

```
$ $B/themis-policy validate-policy --policy spec/policy/fixtures/policy.development.json
{"errors":[],"valid":true}
$ $B/themis-policy evaluate --policy spec/policy/fixtures/policy.development.json --evidence spec/policy/fixtures/evaluation-input.development.json --out decision.json --store-root policy-store --now 2027-01-01T00:00:00Z; echo "exit=$?"
{"audit_path":"decisions/2027-01-01/dec-b2a26a054b3798e5e990e25a.json","blocking":[],"decision":"allow","decision_id":"dec-b2a26a054b3798e5e990e25a","out":"decision.json","policy_errors":[],"record_content_hash":{"canonicalization_version":"jcs-rfc8785-1","digest":"b3ed2acbb7b3734ac73b691ec2f829beeb079ea0694d2809622604b4d7b5cc3c","hash_algorithm":"sha-256"}}
exit=0
$ $B/themis-policy verify-decision --decision decision.json --policy spec/policy/fixtures/policy.development.json --evidence spec/policy/fixtures/evaluation-input.development.json
{"errors":[],"valid":true}
```

The block fixture `spec/policy/fixtures/evaluation-input.development.block.json` yields `"decision":"block"` with two blocking rules (`POL-STALE-BLOCK` and `POL-TRANSLATOR-NOT-EVIDENCE`) and still exits `0`.

The assurance engine validates the evidence package that policy input refers to:

```
$ $B/themis-assurance verify-package spec/evidence/example-evidence-package.json > verify.json; echo "exit=$?"
exit=0
$ python3 -c 'import json; d=json.load(open("verify.json")); print(sorted(d), d["valid"], d["stale"])'
['claims_status', 'errors', 'package_hash', 'stale', 'valid'] True []
```

The conformance suites for the three tools are `python3 tests/translator/run_translator_suite.py`, `python3 tests/policy/run_policy_suite.py` and `python3 tests/assurance/run_assurance_suite.py`.

### 4.6 Package resolve, verify-lock and reproducible build

Populate a store from the fixture packages, resolve the root manifest and verify the lock:

```
$ for p in tests/packages/fixtures/packages/*/; do $B/themis-pkg add --package "$p" --store store > /dev/null; done
$ $B/themis-pkg resolve --manifest tests/packages/fixtures/root/themis.manifest.json --store store --profile release --lock-out lock.json
resolved 1 pin(s)
lib_c 1.2.0 sha-256:bec1feb67b1d6aa7ef1eee665fd9b6531134753577663b85dc1fb1d894623ba0 current
$ $B/themis-pkg verify-lock --manifest tests/packages/fixtures/root/themis.manifest.json --lock lock.json --store store --profile release
verify-lock: OK (1 pin(s), profile release)
```

Without `--profile release`, `resolve` writes a `development` lock and `verify-lock` (default profile `release`) fails with `error[PKG-ERR-UNPINNED-DEP]: release build requires a lock with build_profile release`. Pass the same profile to both commands.

A reproducible build over a package directory:

```
$ $B/themis-pkg repro --package spec/packaging/example-package --out repro.json; echo "exit=$?"
content_hash sha-256:2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb
second build sha-256:2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb
result identical
exit=0
```

### 4.7 Mutation campaign

```
$ $B/themis-mutate --repo . --out mutation-report.json
campaign campaign:E14:V1
operator set ops-assurance-v1 v1.0
  verifier_rules: generated=57 killed=57 survived=0 equivalent=0 score=57/57 duration_ms=126636
  tctl_validator_rules: generated=42 killed=42 survived=0 equivalent=0 score=42/42 duration_ms=86095
  claim_mapping_rules: generated=30 killed=30 survived=0 equivalent=0 score=30/30 duration_ms=58320
totals: generated=129 killed=129 survived=0 equivalent=0
report written to mutation-report.json
```

All 11 survivors of the 0.2.1 run are now killed, so the report lists no surviving or equivalent mutant; the recorded run is the same as §3.9. Durations are measured and vary per run; the tracked report at measured revision `5e0b7e6370dbee59295868286e095ae80abc1324` (SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`) and [DR-ASR-D15](decisions/DR-ASR-D15.md) revision 3 carry the pinned run. The campaign uses the three V1 target classes and restores every mutated file.

### 4.8 Runtime evolution fixtures and the supervisor

```
$ $B/themis-runtime-demo --all | python3 -c 'import sys,json; [print(json.loads(l)["fixture_id"], json.loads(l)["passed"]) for l in sys.stdin]'
LOAD-01 True
LOAD-02 True
LOAD-03 True
LOAD-04 True
LOAD-05 True
MIG-01 True
```

A scripted supervisor run needs four inputs: a generation specification, a payload file that the specification names, a script file and the deployment record. Write them under a scratch directory:

```python
import hashlib, json, pathlib
d = pathlib.Path("sup"); d.mkdir(parents=True, exist_ok=True)
generation = "fixture.revevo.order@g1"
(d / "spec-fixture_revevo_order_g1.payload").write_bytes(b"bytecode-v1")
spec = {"generation": generation, "tier": "L4", "carrier": "bytecode",
        "tir_hash": hashlib.sha256(generation.encode()).hexdigest(),
        "bytecode_version": "0.0.1",
        "artifacts": [{"artifact_kind": "bytecode_container",
                       "path": "spec-fixture_revevo_order_g1.payload"}],
        "retained_for_rollback": True}
(d / "spec-fixture_revevo_order_g1.json").write_text(json.dumps(spec))
(d / "script.txt").write_text("probe\nstatus\n")
```

Then run the supervisor:

```
$ $B/themis-supervisor run --worker $B/themis-supervisor-stub \
    --worker-args "--module-id fixture.revevo.order --state-store-dir {durable_dir}/state-store --generation {generation} --checkpoint {checkpoint}" \
    --durable-dir sup/durable --evidence-out sup/evidence.json \
    --module-id fixture.revevo.order --script sup/script.txt \
    --init-spec sup/spec-fixture_revevo_order_g1.json \
    --deployment spec/runtime/fixtures/deployment-record.json; echo "exit=$?"
probe outcome=no_failure
status current_generation=fixture.revevo.order@g1 rollback_target=fixture.revevo.order@g1 write_seq=1 durable_state_ref=cp-0001
exit=0
```

The run writes `sup/durable/state.json`, `sup/durable/state-store/`, `sup/durable/archives/` and the evidence record `sup/evidence.json` (`themis.runtime_evidence.v1` with `supervisor_events`). The full conformance suite with restart, escalation, rollback and serve cases is `python3 tests/runtime-evolution/run_runtime_evolution_suite.py`.

### 4.9 Language server over stdio

The client sends `Content-Length`-framed JSON-RPC messages. Send one `initialize` request and read the response:

```python
import json, subprocess
body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                   "params": {"processId": None, "rootUri": None, "capabilities": {}}}).encode()
message = b"Content-Length: %d\r\n\r\n" % len(body) + body
done = subprocess.run(["compiler/target/release/themis-lsp"], input=message,
                      capture_output=True, timeout=10)
print(done.returncode)
header, payload = done.stdout.decode().split("\r\n\r\n", 1)
print(header)
print(payload)
```

The recorded response is:

```
0
Content-Length: 126
{"id":1,"jsonrpc":"2.0","result":{"capabilities":{"textDocumentSync":1},"serverInfo":{"name":"themis-lsp","version":"0.0.1"}}}
```

A frame without a `Content-Length` header exits `1` with `themis-lsp: frame error: missing Content-Length header`. The suite is `python3 tests/lsp/run_lsp_suite.py`.

### 4.10 Diagnostics projection, validation and unprojection

Take a schema 1.2 diagnostic snapshot, validate it, project it to LSP 3.17 and back to the internal form:

```
$ $B/themis-diag validate --registry spec/diagnostics/registry.json tests/diagnostics/snapshots/type/TYP-ARITY-MISMATCH.json; echo "exit=$?"
exit=0
$ $B/themis-diag project --format lsp --registry spec/diagnostics/registry.json tests/diagnostics/snapshots/type/TYP-ARITY-MISMATCH.json > diag.lsp.json; echo "exit=$?"
exit=0
$ $B/themis-diag unproject --format lsp diag.lsp.json > diag.internal.json; echo "exit=$?"
exit=0
$ $B/themis-diag project --format sarif --registry spec/diagnostics/registry.json tests/diagnostics/snapshots/type/TYP-ARITY-MISMATCH.json | head -c 120; echo
{"$schema":"https://docs.oasis-open.org/sarif/sarif/v2.1.0/cs01/schemas/sarif-schema-2.1.0.json","runs":[{"results":[{"level":"error",
```

The unprojected document equals the snapshot, because `project` carries the whole internal diagnostic in the LSP `data` field and `unproject` reads `data` only. Validate a runtime-check record the same way:

```
$ $B/themis-diag runtime-check --check spec/diagnostics/fixtures/runtime-check-record.json --registry spec/diagnostics/registry.json; echo "exit=$?"
exit=0
```

The suite is `python3 tests/diagnostics/run_diagnostics_suite.py` (150 cases; diagnostics registry 0.0.8 carries 140 codes, with 122 tracked snapshots plus 18 library-only codes).

### 4.11 Self-hosted bootstrap gate

Run the bootstrap suite (the gate is the same `--check` path as the Option A generator):

```
$ python3 scripts/build_selfhost.py --check
$ python3 tests/selfhost/run_selfhost_suite.py; echo "exit=$?"
...
exit=0
```

The suite records 447 of 447 checks in [`tests/selfhost/RESULTS.md`](../tests/selfhost/RESULTS.md): 105 SB-0.1 checks, 340 full-language corpus checks, one generator check and one gate check (S38 refreshed records at `d5637c46`: canonical 447/447 at `8536f7a4`, `RESULTS` `27b7f361`; full-language corpus 340/340 at `3fe125aa`, `RESULTS` `0afbae6f`; workspace bridge 16/16 at `400394e4`, `RESULTS` `c06713de`; R6.7 checker acceptance 81/81 with 19 exact diagnostic-parity and 5 multi-module span-parity fixtures on stage0 and stage1/stage2; stage1==stage2 TIR 26,433,726 B sha256 `52484409...`, stage2==stage3 object 15,058,168 B sha256 `437bbb17...`; `--span-table` sidecar 860 rows, 149,416 B sha256 `d0d68caf...`; Option A aggregate 406,185 B / 6,257 lines / 860 declarations sha256 `c2f1f595...`; pre-Patch-A values remain history).

## 5. Experimental, demo-only and limited scope

State expectations against the recorded limits:

- **Early design, no production claim.** The specification set is at version 0.10.0; the V1 gates GATE-01 to GATE-15 remain `Passed`, GATE-16 records the bounded post-V1 expansion at release set 0.3.0, and release set 0.10.0 is a finalized experimental/candidate MINOR release-set milestone for the Option A S38 rich compiler candidate and refreshed S38 selfhost records at release baseline HEAD `d5637c46` (S38 implementation `8536f7a4`) without adding a gate. The project sets no 1.0.0 version; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit. Do not treat the compiler as production-ready; `release_evidence=false`, not full V1 self-hosting; TIR backend remains stage0/LLVM; the rich compiler is SB-0.1 + R1-R6.6 (no imports/stdlib/full V1 checker); S38 Patch A fixes malformed-input `check_program` safety; the independent 0.9.0 audit addendum remains recorded in section 15 of [post-v1-audit.md](design/post-v1-audit.md) and is history.
- **`themis-runtime-demo` is a fixture demo.** It runs the six tracked fixtures over an in-memory L4 bytecode-tier model and prints records. It accepts no input files and talks to no real host runtime. THEMIS-REVEVO-001 0.1.0 adds the L0 to L3 native path through a process-isolated native executable bridge, with the DECIDED limit of §9.3 item 8 (no in-process Mach-O loading, nullary `i64` entry points only); the 0.1.0 release record rejected L0 to L3 `aot_native` units with `REVO-ERR-TIER`. The tracked runtime-evolution suite and the crate integration test `compiler/crates/runtime/tests/native_exec.rs` exercise the native bridge; the demo itself remains the six-fixture L4 demo.
- **The supervisor is exercised with a stub worker.** `themis-supervisor` is driven with `themis-supervisor-stub` in the tracked suite because the runtime host adapter is not integrated yet (`tests/runtime-evolution/README.md`). Behaviour of the `themis-runtime` and `themis-supervisor` libraries that the demo does not show is defined in [THEMIS-REVEVO-001](../spec/runtime/themis-runtime-evolution.md) and covered by the suite.
- **No standalone VM command.** `themis-bytecode` and `themis-vm` are libraries. The conformance runner `tests/native/run_native_suite.py` drives the reference TIR evaluator and the validated VM.
- **One native target.** The native path targets macOS Apple Silicon ARM64 with `/usr/bin/clang` Apple clang 21.0.0. Release set 0.2.1 supports `-O0` (default), `-O1` and `-O2`; the 0.1.0 release recorded `-O0` only. The shared native, reference-evaluator and VM paths cover the defined-behaviour subset `DB-1.0`, including the WP-27 bytes and function-value constructs.
- **The benchmark makes no model call by default.** The two default arms are deterministic transcript arms that measure the arm strategies, not a language model. Report schema 2.0 adds the `model_runner_arm` external runner protocol; the recorded model-arm baseline is the built-in deterministic stub, **not a real language-model baseline**. A real-model baseline is not measured (no model credentials); the evidence gap is declared and not closed by the stub (see [THEMIS-BENCH-001](../spec/benchmark/themis-benchmark.md)).
- **Verifier scope limits (not V1-in-scope unknowns).** `tir-verify` reports all 11 obligation ids and `proven_static` for the hello program under ruleset `themis-verify.obligations.v3` 0.2.0, and the **V1-in-scope unknown count is 0**. The remaining conditions that produce `unknown` are explicitly out-of-subset or out-of-fragment: non-`tree_borrows` aliasing; `unsupported_construct` (the `load`/`unload` low-level boundary); an uninhabited `call_indirect` `fn` type matching zero module functions; and capability components carried through composite arguments or call results. `proof_rejected:<code>` is internal proof-checker consistency, never a semantic unknown. `low_level` functions are analyzed and an unresolved `call`/`dispatch` is a structural TIR-22 failure. Accepted verification-depth and fragment limitations are RC11 model-checking depth and the ABI `LOAD-01` object-file contract; `VR-SCP`, `VR-EXH` and `VR-ABI` have no unknown triggers. An `unknown` claim never counts as proven. The classification table is in [`docs/design/verifier-release-record.md`](design/verifier-release-record.md).
- **Agent limits.** `run_compiler` supports the `tir` and `tir-opt` targets, and the bridge operations `translator_report` and `runtime_state_trace` answer `result.supported` `false` ([Build plan](plan/build-plan.md), Declared limitations).
- **Success is not the exit status of every tool.** `themis-parse` without `--check` exits `0` on a diagnostic, and `themis-policy evaluate` exits `0` for a `block` decision. Read the printed record.
- **Executable bytes.** Since release set 0.2.1 two native builds produce byte-identical IR text, span table, source map, provenance, object file and linked executable (`reproducible_binary=true`); see [`tests/native/RESULTS.md`](../tests/native/RESULTS.md). The 0.1.0 record was not byte-reproducible (the linked Mach-O executable differed in its UUID).
- **Post-V1 expansion, 0.9.0 history and 0.10.0 candidate limits.** The post-V1 language and runtime capabilities are bounded slices: no general dependent types (Pi types, arbitrary term indices, theorem proving); user-defined effect handlers execute in `themis-post-run` and are not lowered to TIR; the refinement/dependent fragment and trait specialization cover the declared cases only. `themis-registry` and `themis-dist` are loopback-only with no TLS, non-loopback access or remote dependency resolution, and the distributed runtime does not execute TIR, bytecode or standard-library modules. The LSP surface implements the six declared navigation requests and retained diagnostics; it does not claim full LSP 3.17, semantic tokens, code actions or formatting. The self-hosted bootstrap covers only the declared SB-0.1 subset plus the R1-R4 full-language extension, the R5 post-V1 IFC/refinement subset and R6.0-R6.7, not full V1 self-hosting; parity for the remaining 62 cases, diagnostic ordering, function-only sidecar maps, `COH-GEN-OVERLAP`, mono caps/const budgets and compiler-source checker acceptance remain open. Release-set 0.9.0 and 0.8.0 increments and full verification records remain history; they were not rerun for 0.10.0. Release-set 0.10.0 is an experimental/candidate release set for the Option A S38 rich compiler candidate and refreshed S38 selfhost records: `release_evidence=false`; C0' is a stage0/clang-built non-gating seed with 5 expected findings; S38 rich source 406,185 B / 6,257 lines / 860 declarations sha256 `c2f1f595...`; C1=C2=C3 are byte-identical 4,767,744 B subset artifacts sha256 `be2d7e7a...`; rich target 15,007,744 B sha256 `33084585...`; recorded R6.7 source -> TIR 26,397,790 B `aea6d736...`; patched S38 source -> TIR 26,433,726 B `52484409...`; TIR backend remains stage0/LLVM; rich compiler is SB-0.1 + R1-R6.6 (no imports/stdlib/full V1 checker); `coverage.obligations` Patch B not landed; compile mirrors compile_program (no typecheck); exports internal; `out_span=0`; no atomic rename; wrapper source <=1 MiB and streams <=32 MiB; 128 MiB stack out+wide only; the candidate is not a full V1 compiler, full self-hosted compiler, clean-VM or externally signed-off release, or production release. Memory: S32-S38 substrate and host-memory preflight added; S38 guarded RSS C0'->C1 261,505,024 B / 3.608 s, C1->C2 371,376,128 B / 2.812 s and C2->C3 350,109,696 B / 2.794 s; rich target twice at 1,355,366,400 B; full-source TIR 2.198 GB / 2.203 GB; host free 64-65%, swap stable. Refreshed S38 selfhost records at `d5637c46`: canonical 447/447, corpus 340/340, workspace 16/16, typecheck 81/81 on stage0 and stage1/stage2, span 860 rows/149,416 B `d0d68caf...`, TIR 26,433,726 B `52484409...`, object 15,058,168 B `437bbb17...`; pre-Patch-A values remain history. R7 external sign-off and R8 clean VM remain pending; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. No full conformance, cargo or mutation rerun was performed for 0.8.0, 0.9.0 or 0.10.0; last full records remain v0.7.0 (39/39 at 1054.1 s at `20decc6`; cargo 2253/0/176 at `9830f5c`; E14 129/129 at `20decc6`, report `1c86268`, SHA-256 `9c376969...`). TCB manifests and companion artifact versions are unchanged; no new E14/TCB refresh. No 1.0.0 version is set; release set 0.10.0 is finalized as an experimental candidate at this commit; the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit. `cargo fmt --all --check` is not clean on several files (formatting residual declared; no formatting-clean claim). The independent 0.7.0, 0.8.0 and 0.9.0 audit addenda are recorded in sections 13, 14 and 15 of [post-v1-audit.md](design/post-v1-audit.md) and remain history; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; no blocking finding; limits declared); no pending audit addendum remains.
- **No `--help` on some tools.** `themis-diag`, `themis-translate`, `themis-supervisor`, `themis-policy`, `themis-assurance`, `themis-agent`, `themis-llc`, `themis-runtime-demo`, `tir-opt`, `tir-verify` and `themis-parallel-analyze` print a usage block on a bad argument instead of implementing `--help`. `themis-diag`, `themis-translate`, `tir-verify` and `themis-supervisor` print an error for `--help` itself and exit `2`.

## 6. Where to read next

| Document | Why read it |
|---|---|
| [Getting started](getting-started.md) | First build, example programs, pipeline trace and limitations. |
| [README.md](../README.md) | Repository entry point and the document inventory. |
| [Themis Lang Documentation Index](../spec/documentation-index.md) | Authority map, document inventory and the decision register. |
| [Agent interface companion artifact](../spec/agent/themis-agent-api.md) | Request and response envelopes, the seventeen operations and the error codes. |
| [Benchmark companion artifact](../spec/benchmark/themis-benchmark.md) | Corpus, seeds, arms, metrics and thresholds. |
| [Translator report companion artifact](../spec/translation/themis-report.md) | Report, review records, TCTL rule ids and review workflow. |
| [Promotion policy companion artifact](../spec/policy/themis-promotion-policy.md) | Policy record, rule set, evaluation input and decision record. |
| [Evidence package companion artifact](../spec/evidence/themis-evidence-package.md) | Claim, evidence, assumption and package records, statuses and package hash. |
| [Package manifest companion artifact](../spec/packaging/themis-package-manifest.md) | Manifest, lock, resolver, store, provenance and reproducibility. |
| [Runtime evolution companion artifact](../spec/runtime/themis-runtime-evolution.md) | Reloadable units, reachability registry, migration, supervisor contract and LOAD fixtures. |
| [Apple ARM64 ABI profile](../spec/abi/themis-abi-arm64.md) | Entry point, exit-status mapping, host boundary and provenance. |
| [Diagnostics schema and code registry](../spec/diagnostics/themis-diagnostics-registry.md) | Diagnostic codes, snapshot scheme and the LSP and SARIF adapters. |
| [Repository organization](repo-organization.md) | Tracked layout of record and workflow rules. |
| [Documentation style standard](documentation-style.md) | Conventions for documentation changes. |
