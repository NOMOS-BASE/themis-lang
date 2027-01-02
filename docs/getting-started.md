# Getting started with Themis Lang

**Status:** Draft - 0.0.1  
**Version:** 0.0.1  
**Date:** 1 January 2027  
**Authority:** Non-normative guide for a reader who builds and runs the compiler on a workstation. Language semantics, the native ABI and the diagnostics registry belong to the specifications linked in [Where to read next](#6-where-to-read-next); where this guide and a specification differ, the specification governs.

> **Release set 0.6.0.** This guide describes release set 0.6.0 (2 January 2027), the MINOR release-set milestone under THEMIS-VERSION-001 §5.1 that consolidates the additive work after the 0.5.0 release. The pipeline, benchmark and verifier outputs below were refreshed with published TIR schema 0.0.10 (54 instruction kinds; 96 spec fixture files; no-import V1 emission 0.0.9; import-using per-module TIR 0.0.10), grammar artifact 0.0.40 (grammar v1.3), verifier ruleset `themis-verify.obligations.v3` 0.2.0, `themis-build` `-O0`/`-O1`/`-O2` and ABI 0.6.0. Release 0.6.0 adds selfhost 0.7.0 (R6.6 continuation; 81/81 typecheck corpus), the R9 C0 source-subset compiler CLI and compile-only chain, `themis-parallel-analyze` (Stage A report-only auto-parallel analysis), the package build record sidecar (`--emit-build-record`) and THEMIS-PKG-001 0.2.0, distributed runtime 0.1.4 adaptive exec-bridge poll, and task-56 compiler build performance (runtime-perf 25/25). Release 0.5.0 remains history in the [CHANGELOG](../CHANGELOG.md); release notes: [v0.6.0](releases/v0.6.0.md).

## 0. Purpose and scope

This guide takes you from a clone of the repository to a native macOS Apple
Silicon ARM64 executable built from a Themis source program, and then through
the compiler pipeline that produces it.

Themis Lang is at an early design stage. The specification set is at version
0.4.0; the V1 gates GATE-01 to GATE-15 remain `Passed` and GATE-16 records the
bounded post-V1 expansion with declared limitations at release set 0.3.0;
release set 0.4.0 is a MINOR release-set milestone that consolidates the
additive post-0.3.0 increments and adds no gate. The
V1.1/V1.2 closure work packages WP-26 to WP-35 are complete and WP-36 to WP-41
record the post-V1 expansion. The project claims no production readiness and sets no
1.0.0 version. The native path covers one target (macOS Apple Silicon ARM64)
and the defined-behaviour subset `DB-1.0` of TIR, described in [6. Scope and
limitations](#6-scope-and-limitations).

This guide covers:

- [1. Prerequisites](#1-prerequisites)
- [2. Build the compiler](#2-build-the-compiler)
- [3. Your first program and first binary](#3-your-first-program-and-first-binary)
- [4. The example programs](#4-the-example-programs)
- [5. Trace a program through the pipeline](#5-trace-a-program-through-the-pipeline)
- [6. Scope and limitations](#6-scope-and-limitations)
- [7. Where to read next](#7-where-to-read-next)

All commands in this guide were run on macOS 27.3.1 (26C91) on Apple Silicon
arm64, with Rust 1.101.0 and `/usr/bin/clang` Apple clang 21.0.0
(clang-2100.5.3.3). The output blocks show the recorded output of those runs.
Run every command from the repository root unless a step says otherwise.

## 1. Prerequisites

| Requirement | Verified value | Notes |
|---|---|---|
| Host platform | macOS on Apple Silicon, `arm64` | The native path targets `arm64-apple-macosx14.0.0`. No other target has a tracked build path. |
| Rust toolchain | `rustc 1.101.0 (4fe83d837 2026-12-22)`, `cargo 1.101.0` | `compiler/rust-toolchain.toml` pins channel `1.101.0` with the `rustfmt` component and the `minimal` profile. Install with `rustup` and add cargo to your path: `export PATH="$HOME/.cargo/bin:$PATH"`. |
| C compiler | `/usr/bin/clang`, `Apple clang version 21.0.0 (clang-2100.5.3.3)` | Installed with the Xcode Command Line Tools. The version is pinned: `themis-build` runs `/usr/bin/clang --version` and rejects any other version string with `BUILD-E-TOOLCHAIN-PIN`. |
| Python | `python3` | Runs `scripts/check-docs.py` and the conformance suite runners. |

Check the pinned toolchain before you build:

```
/usr/bin/clang --version
```

The first line must read `Apple clang version 21.0.0 (clang-2100.5.3.3)`. A
different Xcode Command Line Tools version fails the native build with:

```
themis-build: BUILD-E-TOOLCHAIN-PIN: clang version does not match the pinned toolchain: expected 'Apple clang version 21.0.0 (clang-2100.5.3.3)', got '<your version>'
```

You do not need `llc`, `llvm-as` or `opt`. The backend emits LLVM IR as text
(`themis-llc`, called by `themis-build`) and the pinned `/usr/bin/clang`
compiles and links that text. The driver accepts `-O0` (default), `-O1` and `-O2`;
each level's pass set is declared in the build record and in the TCB manifests
(`TCB-LLVM-PASSES`), and any other level fails with `BUILD-E-UNSUPPORTED-OPT`.
Release set 0.6.0 supports `-O0` (default), `-O1` and `-O2`; the 0.1.0 release recorded `-O0` only.

## 2. Build the compiler

Build the whole workspace in release mode:

```
export PATH="$HOME/.cargo/bin:$PATH"
cd compiler
cargo build --release
```

For only the tools of the first program, build the packages that provide the
lowerer, the parser, the type checker and the native driver:

```
cargo build --release -p themis-llvm -p themis-tir-lower -p themis-parser -p themis-typeck
```

The release binaries are written to `compiler/target/release/`. Return to the
repository root (`cd ..`) for the steps below. The workspace builds 29
executables:

| Binary | Package | Role |
|---|---|---|
| `themis-build` | `themis-llvm` | Build driver: source or TIR to LLVM IR, object, Mach-O arm64 executable and sidecar records. |
| `themis-llc` | `themis-llvm` | Emit the LLVM IR text listing and the module metadata record. |
| `themis-parse` | `themis-parser` | Parse a source file, optionally canonicalize or emit JSON. |
| `themis-check` | `themis-typeck` | Type-check and semantic analysis of source files; `--check` exits 1 on a diagnostic. |
| `themis-lower` | `themis-tir-lower` | Lower source to canonical TIR JSON and compute its hash. |
| `themis-print` | `themis-tir-lower` | Print canonical source from a TIR document. |
| `tir-check` | `themis-tir-check` | Validate a TIR document against the TIR schema and canonical hash. |
| `tir-verify` | `themis-verify` | Independent verifier: obligation claims, evidence and verdicts. |
| `tir-opt` | `themis-tir-opt` | TIR optimisation pass, differential corpus run and fuzzing. |
| `themis-parallel-analyze` | `themis-tir-opt` | Opt-in, report-only Stage A pure-total TIR analysis for automatic parallelization (`themis.auto_parallel_report.v1`; `auto_spawn=false`, `codegen_enabled=false`). |
| `themis-diag` | `themis-diag-adapt` | Diagnostics formatter with LSP and SARIF adapters. |
| `themis-fuzz` | `themis-parser` | Parser fuzz driver. |
| `themis-agent` | `themis-agent` | Typed agent interface: consumes a JSON request envelope and prints a JSON response envelope. |
| `themis-bench` | `themis-bench` | Agent benchmark harness over the sealed corpus and seeds. |
| `themis-lsp` | `themis-lsp` | Language server over standard input and output. |
| `themis-mutate` | `themis-mutate` | Mutation campaign driver. |
| `themis-pkg` | `themis-pkg` | Package manifest, lock record and reproducibility tools. |
| `themis-translate` | `themis-translator` | Translator report and TCTL checks. |
| `themis-policy` | `themis-policy` | Fail-closed promotion policy engine. |
| `themis-assurance` | `themis-assurance` | Evidence package engine. |
| `themis-runtime-demo` | `themis-runtime` | Runtime evolution fixtures `LOAD-01` to `LOAD-05` and `MIG-01`. |
| `themis-supervisor` | `themis-supervisor` | External supervisor with supervisor state and restart policy. |
| `themis-supervisor-stub` | `themis-supervisor` | Worker stub driven by the supervisor. |
| `themis-registry` | `themis-registry` | Loopback HTTP/1.1 remote package registry server and client (publish, fetch, verify, yank, list, info, health, shutdown). |
| `themis-dist` | `themis-dist` | Loopback distributed-runtime node server and client (remote dispatch, capability policy, deadlines, cancellation, exec bridge). |
| `themis-post-run` | `themis-post` | Post-V1 AST runtime for user-defined effect handlers and detached tasks. |

Run any binary with `--help` for its usage line, for example:

```
compiler/target/release/themis-build --help
```

```
usage: themis-build [--lib] <source.themis> -o <exe|object.o> [--tir <tir.json>] [--span-table <json>] [--source-root <dir>] [--opt O0] [--host-bindings <FILE>]
```

## 3. Your first program and first binary

The first program is [`examples/hello.themis`](../examples/hello.themis):

```
module m id "themis.examples.hello" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    ret 42
  end
end
```

The program has one exported function, `themis_main`, with no parameters and
result type `Int`. Under the Apple ARM64 ABI profile the program entry is the
export-table entry named `themis_main` with signature `() -> i64`
([THEMIS-ABI-001 §3.1](../spec/abi/themis-abi-arm64.md)). The exit status of
the process is the low 8 bits of the `Int` result, interpreted as an unsigned
value in 0 to 255; a result outside that range is reduced modulo 256 and does
not trap ([THEMIS-ABI-001 §3.2](../spec/abi/themis-abi-arm64.md)). The result
`42` therefore exits with status `42`.

Build the executable:

```
compiler/target/release/themis-build examples/hello.themis -o hello --source-root .
```

```
themis-build: ok exe=hello provenance=hello.provenance.json source_map=hello.sourcemap.json span_table=hello.span_table.json
```

The exit status of `themis-build` is `0` on success. `--source-root .` names the
repository root: source coordinates in the span table, source map and provenance
record are relative to it, and a source file outside the root fails with
`BUILD-E-SOURCE-PATH`. The option is optional; without it the current directory
is used.

Check the file format:

```
file hello
```

```
hello: Mach-O 64-bit executable arm64
```

Run the executable and print its exit status:

```
./hello; echo "exit=$?"
```

```
exit=42
```

`themis-build` writes these files into the current directory next to the
executable:

| File | Content |
|---|---|
| `hello` | Linked Mach-O 64-bit executable for arm64, with `_main` from the host startup object and the program entry `_themis_main`. |
| `hello.ll` | Emitted LLVM IR text. |
| `hello.o` | Object file compiled by `/usr/bin/clang`. |
| `themis.examples.hello.s` | Assembly listing named `<module_id>.s`, used for the source map. |
| `hello.provenance.json` | Closed `themis.build_provenance.v1` record with the pinned toolchain, digests and commands. |
| `hello.sourcemap.json` | ECMA-426 source map. |
| `hello.span_table.json` | Span table shared by the source map and the DWARF 5 information. |
| `hello.build.json` | Build recipe record with the flags passed to `/usr/bin/clang`. |

The files are not covered by the repository `.gitignore`. Delete them after
the exercise (`rm -f hello hello.* themis.examples.hello.s`) or pass an output
path outside the repository, for example `-o "$HOME/themis-out/hello"`.

Two builds of the same input produce byte-identical IR text, span table,
source map, provenance record and object file. The linked executable differs
in its Mach-O UUID, matching the recorded decision `reproducible_binary=false`
in `tests/native/RESULTS.md`.

### Common failures

| Message | Cause | Fix |
|---|---|---|
| `BUILD-E-TOOLCHAIN-PIN` | `/usr/bin/clang --version` does not contain the pinned string `Apple clang version 21.0.0 (clang-2100.5.3.3)`. | Install the Xcode Command Line Tools version that carries the pinned clang. |
| `BUILD-E-UNSUPPORTED-OPT` | `--opt` value other than `O0`. | Use the default or pass `--opt O0`. |
| `BUILD-E-SOURCE-PATH` | The source path is not under `--source-root`. | Run from the repository root and pass `--source-root .`. |
| `BUILD-E-LOWER: line 3:11: SYN-EXPECTED-TOKEN: expected =, found Int` | A syntax or lowering diagnostic, as produced by `examples/invalid.themis`. | Fix the source; see [4. The example programs](#4-the-example-programs). |
| `themis-build: ok ...` then the executable exits with a nonzero status | Expected for a program whose `themis_main` returns a nonzero value. | Read the status as the low 8 bits of the return value. |
| A module without `themis_main` | A module without the `themis_main` export is a library module: it produces an object file with exported symbols and no executable ([THEMIS-ABI-001 §3.1](../spec/abi/themis-abi-arm64.md)). | Add `export version 1 fn themis_main () -> Int effects none do ... end`, or pass `--lib` for an object. |

## 4. The example programs

The [`examples/`](../examples/README.md) directory holds three positive
programs and one negative program. All three positive programs return `42` so
that the commands and the expected output share one shape.

### `examples/add2.themis`

A helper function with 2 parameters and a call from `themis_main`:

```
module m id "themis.examples.add2" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    ret add2(19, 23)
  end

  fn add2 (a: Int, b: Int) -> Int effects none do
    ret a add b
  end
end
```

```
compiler/target/release/themis-build examples/add2.themis -o add2 --source-root .
```

```
themis-build: ok exe=add2 provenance=add2.provenance.json source_map=add2.sourcemap.json span_table=add2.span_table.json
```

```
file add2
```

```
add2: Mach-O 64-bit executable arm64
```

```
./add2; echo "exit=$?"
```

```
exit=42
```

### `examples/counter.themis`

`let` bindings and checked integer arithmetic with `add`, `sub` and `mul`:

```
module m id "themis.examples.counter" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    let start: Int = 50
    let step: Int = 7
    let after_add: Int = start add step
    let after_sub: Int = after_add sub 15
    let product: Int = after_sub mul 1
    ret product
  end
end
```

```
compiler/target/release/themis-build examples/counter.themis -o counter --source-root .
```

```
themis-build: ok exe=counter provenance=counter.provenance.json source_map=counter.sourcemap.json span_table=counter.span_table.json
```

```
file counter
```

```
counter: Mach-O 64-bit executable arm64
```

```
./counter; echo "exit=$?"
```

```
exit=42
```

The check commands and the executable agree. The three arithmetic operations
are checked for signed 64-bit overflow: an overflowing `add`, `sub` or `mul`
traps with `VM-07` instead of wrapping, as the cases `overflow_add`,
`overflow_sub` and `overflow_mul` in [`tests/native/`](../tests/native/FEATURE-MAP.md)
record.

### `examples/invalid.themis`

A negative program. The `let` binding omits the `=` sign:

```
module m id "themis.examples.invalid" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    let a Int = 1
    ret a
  end
end
```

Parse it:

```
compiler/target/release/themis-parse examples/invalid.themis; echo "exit=$?"
```

```
main: line 3:11: SYN-EXPECTED-TOKEN: expected =, found Int
error
exit=0
```

Without `--check`, `themis-parse` prints the rendered diagnostic and the summary
line `error` and exits with status `0`. Add `--check` to make the exit status
reflect the diagnostic:

```
compiler/target/release/themis-parse --check examples/invalid.themis; echo "exit=$?"
```

```
main: line 3:11: SYN-EXPECTED-TOKEN: expected =, found Int
error
exit=1
```

```
compiler/target/release/themis-check --check examples/invalid.themis; echo "exit=$?"
```

```
examples/invalid.themis: line 3:11: SYN-EXPECTED-TOKEN: expected =, found Int
error
exit=1
```

The build driver reports the same diagnostic as a lowering error and produces
no executable:

```
compiler/target/release/themis-build examples/invalid.themis -o invalid --source-root .; echo "exit=$?"
```

```
themis-build: BUILD-E-LOWER: line 3:11: SYN-EXPECTED-TOKEN: expected =, found Int
exit=1
```

The diagnostic code `SYN-EXPECTED-TOKEN` is registered in
[`spec/diagnostics/themis-diagnostics-registry.md`](../spec/diagnostics/themis-diagnostics-registry.md).
The grammar artifact [`spec/grammar/themis-grammar-v1.md`](../spec/grammar/themis-grammar-v1.md)
defines the accepted syntax. Write the diagnostic to a file for tooling:
`themis-parse --json examples/invalid.themis` prints one JSON document with the
diagnostic `code`, `span` and machine-applicable `remediation` (replace byte
offset 146 with `=`).

## 5. Trace a program through the pipeline

The native path runs these stages for `examples/hello.themis`:

1. Parse the source text with the lexer and the parser.
2. Type-check and analyse the source.
3. Lower the source to canonical TIR and compute the TIR hash.
4. Validate the TIR document against the schema and canonical form.
5. Emit LLVM IR text, compile and link with the pinned `/usr/bin/clang`, and
   write the provenance record, span table and source map.

Run the stages one at a time from the repository root:

### Step 1: parse

```
compiler/target/release/themis-parse examples/hello.themis
```

```
ok
```

### Step 2: type check

```
compiler/target/release/themis-check --check examples/hello.themis; echo "exit=$?"
```

```
ok
exit=0
```

### Step 3: lower to TIR

```
compiler/target/release/themis-lower --json examples/hello.themis > hello.tir.json; echo "exit=$?"
```

```
exit=0
```

The document starts with `{"canonical_form_version":"0.0.9","module":{"aliasing":"tree_borrows",...`
and records `module_id` `themis.examples.hello`, one function `themis_main`
and the export table.

### Step 4: validate the TIR document

```
compiler/target/release/tir-check --document hello.tir.json; echo "exit=$?"
```

```
{"canonicalization_version":"0.0.9","digest":"c990ffd07bdefa4e58cdfdc8729998580e5b5e9886e24cc77464d7f17f961344","hash_algorithm":"sha-256"}
exit=0
```

The `digest` value is the TIR hash. Any change to the canonical document changes
it.

### Step 5: verify the obligations

```
compiler/target/release/tir-verify --json hello.tir.json; echo "exit=$?"
```

`tir-verify` prints one JSON document and exits with status `0` when the verdict
is `pass`. For `hello.tir.json` the document reports `"verdict":"pass"`, the
verifier `themis-verify` 0.1.0, the ruleset `themis-verify.obligations.v3`
0.2.0, TIR schema `0.0.9`, canonical form `0.0.9` and one claim per obligation.
Eleven claims are reported (`VR-STRUCT`, `VR-OWN`, `VR-LIFE`, `VR-RGN`,
`VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`, `VR-ERR`, `VR-EXH`, `VR-ABI`) and all
are `proven_static` for the hello program. The V1-in-scope verifier unknown count
is 0; the remaining unknown conditions are out-of-subset or out-of-fragment
classifications, and an `unknown` claim never counts as `absent` or as a proven
obligation. The classification and accepted verification-depth limits are
documented in [`docs/design/verifier-release-record.md`](design/verifier-release-record.md).

### Step 6: print canonical source from the TIR document

```
compiler/target/release/themis-print hello.tir.json; echo "exit=$?"
```

```
module m id "themis.examples.hello" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    ret 42
  end
end
exit=0
```

### Step 7: build the executable

```
compiler/target/release/themis-build --tir hello.tir.json -o hello --source-root .
```

```
themis-build: ok exe=hello provenance=hello.provenance.json source_map=hello.sourcemap.json span_table=hello.span_table.json
```

`themis-build` accepts a source file as its first argument or, with
`--tir <tir.json>`, a TIR document. The `--tir` option skips parsing, type
checking and lowering. It emits the LLVM IR text, runs `/usr/bin/clang` to compile the
object and the assembly listing, links the host startup object and the host
runtime archive, and writes the executable and its records. Clean up the files
this exercise creates (`hello`, `hello.*`, `themis.examples.hello.s`,
`hello.tir.json`).

### The VM and bytecode path

The bytecode container, decoder, load-time validator and VM interpreter are
library crates (`themis-bytecode` 0.0.1 and `themis-vm` 0.0.1 in
`compiler/crates/bytecode/` and `compiler/crates/vm/`). The workspace builds no
standalone VM command. The conformance runner
[`tests/native/run_native_suite.py`](../tests/native/README.md) drives the
reference TIR evaluator and the validated VM over the shared corpus and records
the results in [`tests/native/RESULTS.md`](../tests/native/RESULTS.md). The
runtime evolution demo exercises the L4 bytecode tier:

```
compiler/target/release/themis-runtime-demo --list
```

```
LOAD-01
LOAD-02
LOAD-03
LOAD-04
LOAD-05
MIG-01
```

### The agent interface

`themis-agent` reads one request envelope (`themis.agent_request.v1`) and prints
one response envelope (`themis.agent_response.v1`):

```
compiler/target/release/themis-agent --request spec/agent/fixtures/request.parse_validate.json
```

The response line starts with
`{"canonicalization_version":"jcs-rfc8785-1","ok":true,"op":"parse_validate",...`
and carries a `result` object with `diagnostics`. The request schema, the
seventeen operations and the `AGENT-ERR-*` codes are defined in
[`spec/agent/themis-agent-api.md`](../spec/agent/themis-agent-api.md). For
example, the bundled fixture `request.apply_typed_patch.json` refers to a
source revision that the host does not have and answers with
`AGENT-ERR-NOT-FOUND`.

### The agent benchmark

`themis-bench` runs the sealed corpus `v1` and the seed manifests with the two
deterministic transcript arms (report schema 1.0). The benchmark artifact 0.0.5
adds report schema 2.0 and the model-backed `model_runner_arm` driven through an
external `--model-runner <cmd>` process; the recorded baseline is the built-in
deterministic stub (`--model-runner stub`), not a real language model:

```
compiler/target/release/themis-bench run --seed 1 --both
```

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

Both default arms are deterministic transcript arms that make no model call: the
benchmark measures the arm strategies, not a language model. Report schema 2.0
adds the `model_runner_arm` external runner protocol and a deterministic stub
(`--model-runner stub`); the stub baseline is protocol/schema evidence only and
a real-model baseline is **not measured** (declared limitation: no model
credentials; the gap is not closed by the stub). The metric set, the four
corpus strata and the thresholds of record [DR-LDS-O15](decisions/DR-LDS-O15.md)
revision 2 are defined in [`spec/benchmark/themis-benchmark.md`](../spec/benchmark/themis-benchmark.md).

### Post-V1 expansion quick tour (release set 0.3.0)

The post-V1 expansion is additive and bounded; each command below is described in
the [tool and command reference](manual.md) and its companion artifact.

```
# LSP completion and navigation (38 cases; 71 crate tests)
python3 tests/lsp/run_lsp_suite.py

# Loopback remote package registry (52 cases; 32 crate tests)
python3 tests/registry/run_registry_suite.py

# Loopback distributed runtime (46 cases; 37 crate tests)
python3 tests/distributed/run_distributed_suite.py

# Post-V1 AST runtime: user-defined effect handlers (42 cases) and detached tasks (28 cases; themis-post 13 tests)
python3 tests/effect-handlers/run_effect_handlers_suite.py
python3 tests/detached-tasks/run_detached_tasks_suite.py

# Post-V1 closure evidence audit (7 items, 99 checks)
python3 tests/post-v1/run_post_v1_suite.py

# Post-V1 language syntax and static semantics
python3 tests/grammar/run_conformance.py
python3 tests/ifc/run_ifc_suite.py
python3 tests/refinement/run_refinement_suite.py
python3 tests/specialization/run_specialization_suite.py

# Bounded self-hosted bootstrap (262 checks: 105 SB-0.1 + 156 R1/R2 + 1 gate; stage1/stage2 TIR fixed point)
python3 tests/selfhost/run_selfhost_suite.py
```

`themis-registry` and `themis-dist` bind loopback addresses only; the registry
has no TLS and the distributed runtime does not execute TIR, bytecode or
standard-library modules. Their response writes use a separate
`--response-timeout-ms` budget (default 5000 ms, range 1 to 3600000), and the
client transport deadlines (`--timeout-ms` for the registry and
`--client-timeout-ms` for the distributed runtime, default 10000 ms) start
before connect and bound connect and the response read, with each request
write phase bounded by a write timeout derived from the remaining budget.
User-defined effect handlers
execute in the post-V1 AST runtime and are not lowered to TIR. The self-hosted
bootstrap covers the declared SB-0.1 subset plus the R1/R2 full-language
extension (R1: Result, enums, general patterns, Float, general Option and
Bytes; R2: const, field assignment, panic, effect lists, arena/alloc, let
inference, tuple/array), with 262 of 262 checks (105 SB-0.1 + 156 R1/R2 corpus +
1 gate) and the full-language corpus at 156 of 156 (14 positive, 8 negative); it
is not full V1 self-hosting. See the
[feature roadmap](feature-roadmap.md) and the [build plan](plan/build-plan.md)
GATE-16 record for the full list of bounded slices and retained limits.

### Release set 0.6.0 quick tour

These commands exercise the increments included in release set 0.6.0. Release set 0.6.0 is final at this commit; the annotated tag `v0.6.0` and GitHub release are created by the maintainer from this release commit. Final release-engine verification at source revision `a46ea4c` records 39 of 39 conformance suites passed with 0 failures (949.2 s total) and `cargo test --workspace --no-fail-fast` 2235 passed, 0 failed, 0 ignored across 175 test binaries; the E14 mutation campaign is clean at `a46ea4c` (report commit `ab1bddb`; 129/129/0/0; 125/125 rules; 311207 ms; report SHA-256 `a75449db...`); `cargo fmt --all --check` is not clean on several new files (formatting residual declared; no formatting-clean claim). The suite records below are the tracked release-set 0.6.0 records; 0.5.0/0.4.0/0.3.0 pins remain historical. The independent 0.5.0 audit addendum is recorded in section 11 and the independent 0.6.0 audit addendum in section 12 of [post-v1-audit.md](design/post-v1-audit.md) (0.6.0 addendum: commit `d089ea5`; audited release commit `43649f0`; verification source `a46ea4c`; mutation `a46ea4c`; no blocking finding; limits declared).

```
# Selfhost 0.7.0 R6.6 continuation: 81/81 typecheck corpus, 7 fragments 385,620 B
python3 scripts/build_selfhost.py --check
python3 tests/selfhost/run_selfhost_suite.py

# R9 C0 source-subset compiler CLI: 15 source cases (14 audited targets + 1 fail-closed), clean-env compile/run
python3 tests/selfcontained/run_source_test.py --work-dir /tmp/themis-source-test --write-results
python3 tests/selfcontained-audit/run_selfcontained_audit.py

# Automatic-parallelization Stage A analysis: 11 fixtures + 7 CLI checks (report-only, auto_spawn=false)
python3 tests/auto-parallel/run_auto_parallel_suite.py

# Packages and package build record sidecar: 73 cases (including 7 build-record cases); imports 50 cases
python3 tests/packages/run_packages_suite.py
python3 tests/imports/run_imports_suite.py

# Distributed runtime 0.1.4 adaptive exec-bridge poll: 49 cases and 54 crate tests
python3 tests/distributed/run_distributed_suite.py
cargo test --manifest-path compiler/Cargo.toml -p themis-dist

# Compiler build performance (task-56): 25/25 deterministic checks; non-normative baseline in BASELINE.*
python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline
```

Selfhost 0.7.0's R6.6 continuation adds multi-module bundle mode/`COH-ORPHAN`, cross-module `COH-OVERLAP`/`TYP-IMPL-SIGNATURE-MISMATCH`, trait/impl method bodies, generic nominal records/enums with type arguments/arity/instantiation, and a structural field-unification fix. The typecheck corpus is 81 cases (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 built+ran, 11 check-only); Option A aggregate is 7 fragments, 385,620 bytes sha256 `368c66d8...`; fixed point TIR is 25,480,539 bytes sha256 `4b6c87a6...` and object 14,476,520 bytes sha256 `d14f5702...`; clean records are canonical 447/447 at `ab1bddb` (`RESULTS` `8c9c584`), corpus 340/340 at `97067b4` (`RESULTS` `c9c4770`) and workspace 16/16 at `8c9c584` (`RESULTS` `97067b4`). Limits: `COH-GEN-OVERLAP`, mono caps/const budgets, diagnostic-text/exact-span parity, TIR spans/source maps and cross-module duplicate names/imports/interface tables remain open; no full V1 self-hosting claim.

The R9 C0 source front end (`selfhost/selfcontained/frontend.themis`) and `themis-driver compile <source.themis> -o <output.macho>` emit 66,560-byte Tier A0 signed targets with no dylibs/undefined symbols; `run_source_test.py` records 15 source cases (14 audited targets + 1 fail-closed record), clean-env compile/run and 0 source findings. `run_selfcontained_chain.py --compile-only` records C0→C1 compile and audit PASS with `chain.complete=false`; the full chain stops at C1→C2 `COMPILE-FAIL` because C1 is the hello application; chain mock self-test 25/25. C0 is a stage0/clang-built `libSystem` bootstrap tool; no C1/C2/C3 fixed point, clean-env compiler self-compile or clean VM is claimed.

`themis-parallel-analyze` reports conservative pure-total TIR candidates for independent let RHS and call arguments with proof facts and `do_not_parallelize` reasons in `themis.auto_parallel_report.v1`; 11 fixtures + 7 CLI checks and 9 Rust integration tests. Every report records `auto_spawn: false` and `codegen_enabled: false`; no Stage B/auto-spawn/codegen, no bounded-loop/recursion proof or fixed-range reductions; not wired into `themis-build`; explicit tasks and scheduler defaults are unchanged.

The package build record sidecar (`themis-build --workspace ... --emit-build-record <file>`) is a canonical path-free `themis.package_build_record.v1` binding plan/root/lock/table/interface/TIR/object/artifact hashes and compiler identity, with `record_hash`; THEMIS-PKG-001 0.2.0 publishes it while manifest 1.0/1.1 and the module-table record are unchanged. Packages record 73/73 (including 7 build-record cases); imports 50/50. It is unsigned, not embedded in existing provenance, not re-verified after build, does not separately bind host bindings/toolchain, and the object artifact kind is unit-tested only.

Distributed runtime 0.1.4 polls executable children at 1 ms for the first four checks and then at most 5 ms, clamping sleeps to the remaining deadline; paths are validated at configuration load and re-resolved at spawn without metadata/symlink caching. It records 49 cases and 54 crate tests (44 unit + 10 integration); measured immediate-exit dispatch is 9.01 ms → 6.02 ms (1.50x; p95 10.8 → 7.5 ms) and direct spawn 3.84 → 3.83 ms against baseline `2cda6c5`. Record schema 1.0 and the 0.1.3 resource contract are unchanged; loopback only, no TIR/bytecode/stdlib execution, no TLS/non-loopback/FFI/`dlopen`.

Task-56 removes duplicate TIR validation/lowering and the redundant clang probe assembly pass with byte-identical object/IR/provenance/span/source-map outputs: on the same clean v0.5.0 selfhost source the stage0 build falls from 36.485 s to 19.759 s (1.85x; peak RSS 1.965 GB → 1.836 GB); the current `79a8e95` capture records 20.387 s / 1.909 GB and selfhost compile 15.777 s (1.10x with the opt2 archive, identical TIR). `tests/runtime-perf` records 25/25 deterministic checks; thin LTO was evaluated (19.78 s vs 19.72 s) and not adopted; PGO was not run; the baseline is non-normative and archive bytes are repeat-build identical only in the recorded environment. TIR/verifier/diagnostics/stdlib/zero-copy traces remain as recorded in the 0.5.0 tour (TIR 61 fixtures, verifier 39/39 cases and 352 checks, diagnostics 150 cases, stdlib 367/367, zero-copy 12/12); native 147/147, preservation 22/22, host-runtime 152, VM/post/dist 35/23/54 crate tests.

## 6. Scope and limitations

State your expectations against these recorded limits.

- **Defined-behaviour subset `DB-1.0`.** The native path, the reference TIR
  evaluator and the bytecode VM operate on the `DB-1.0` subset: `i64`, `bool`
  and `unit` values with `const`, `let`, `binop`, `call`, `return` and
  `cond_br`, plus the TIR 0.0.9 constructs `bytes_from_text`, `text_from_bytes`,
  `bytes_eq`, `byte_text`, `fn_ref` and `call_indirect`. TIR outside the subset
  is reported `unsupported` and is never approximated. `DB-0.1` is the older,
  narrower subset and is kept as history in
  [THEMIS-PRES-001 §5.1](../spec/preservation/themis-preservation-and-tcb.md).
- **One target.** Native execution targets macOS Apple Silicon ARM64 with
  `/usr/bin/clang` Apple clang 21.0.0. Release set 0.3.0 supports `-O0`
  (default), `-O1` and `-O2` with the pass sets declared in the build record and
  TCB manifests; the 0.1.0 release recorded `-O0` only. `DB-1.0` is reached: the
  native, reference-evaluator and VM paths agree on the WP-27 constructs in the
  2 WP-27 three-path cases of [`tests/native/RESULTS.md`](../tests/native/RESULTS.md).
- **No standalone VM command.** The bytecode and VM crates are reached through
  the conformance runner and through `themis-runtime` (L4 bytecode tier and the
  L0 to L3 `aot_native` path). THEMIS-REVEVO-001 0.1.0 adds the L0 to L3 native
  path through a process-isolated native executable bridge, with the DECIDED
  limit of §9.3 item 8: no in-process Mach-O loading, nullary `i64` entry points
  only. The 0.1.0 release record rejected L0 to L3 units with `REVO-ERR-TIER`.
- **Exit status carries the program result.** The three positive examples
  return a result through the exit status and print nothing to standard output.
  The ABI profile passes no `argv` to `themis_main`; module code reaches the
  process snapshot only through `std.os.process` symbols that require a
  `process_control` capability grant ([THEMIS-ABI-001 §3.2](../spec/abi/themis-abi-arm64.md)).
- **Varargs are outside the profile.** A variadic declaration is rejected at
  parse time with `SYN-EXPECTED-IDENT` (case `ABI-25` in
  [`tests/native/FEATURE-MAP.md`](../tests/native/FEATURE-MAP.md)).
- **Executable bytes.** Since release set 0.2.1 the linked executable is
  byte-reproducible (`provenance.reproducible` and
  `build.json.reproducible_binary` are `true`); the recorded run is in
  [`tests/native/RESULTS.md`](../tests/native/RESULTS.md). The 0.1.0 record was
  not byte-reproducible because the linked Mach-O executable differed in its
  UUID (`reproducible_binary=false`).
- **Verifier scope limits (not V1-in-scope unknowns).** `tir-verify` ruleset
  `themis-verify.obligations.v3` 0.2.0 reports all 11 obligation ids and
  `proven_static` for the hello program, and the **V1-in-scope unknown count is
  0**. The remaining conditions that produce `unknown` are explicitly
  out-of-subset or out-of-fragment: non-`tree_borrows` aliasing;
  `unsupported_construct` (the `load`/`unload` low-level boundary); an
  uninhabited `call_indirect` `fn` type matching zero module functions; and
  capability components carried through composite arguments or call results.
  `proof_rejected:<code>` is internal proof-checker consistency. `low_level`
  functions are analyzed and an unresolved `call`/`dispatch` is a structural
  TIR-22 failure. Accepted verification-depth and fragment limitations are RC11
  model-checking depth and the ABI `LOAD-01` object-file contract. `VR-SCP`,
  `VR-EXH` and `VR-ABI` have no unknown triggers; see
  [`docs/design/verifier-release-record.md`](design/verifier-release-record.md).
- **Agent interface limits.** `run_compiler` supports the `tir` and `tir-opt`
  targets and answers `AGENT-ERR-UNSUPPORTED` for the `bytecode` and
  `native-arm64` targets; the bridge operations `translator_report` and
  `runtime_state_trace` answer with `result.supported` `false`
  (`docs/plan/build-plan.md`, Declared limitations).
- **Standard library.** The 27 delivered standard-library modules under `std/`
  are specified in [`spec/stdlib/themis-stdlib.md`](../spec/stdlib/themis-stdlib.md)
  (THEMIS-STDLIB-001 0.0.9 in release set 0.6.0; the 0.3.0 release recorded 0.0.8) with fixtures under
  [`tests/stdlib/`](../tests/stdlib/RESULTS.md): 367 of 367 fixtures pass, 27 of
  27 modules and 53 of 53 conformance IDs at the current tracked run. The examples
  in this guide use only the core subset and none of the standard library.
- **Design stage.** The specification set is at version 0.6.0; the project is
  an early design with the V1 gates GATE-01 to GATE-15 and the post-V1 gate
  GATE-16 recorded, and it sets no 1.0.0 version. Release set 0.6.0 is a MINOR
  release-set milestone that adds no gate; release set 0.6.0 is final at this
  commit and the annotated tag `v0.6.0` and GitHub release are created by the
  maintainer from this release commit. Do not treat the compiler as
  production-ready. The post-V1 capabilities are bounded slices with declared
  limits: no general dependent types or theorem proving, no TIR lowering of
  user effects, loopback-only registry and distributed runtime with no TLS and
  no TIR/bytecode/stdlib execution, LSP subset limits and SB-0.1 + R1-R4/R5/R6.6
  self-hosting (not full V1 self-hosting). Release-set 0.6.0 increments are bounded:
  selfhost 0.7.0 limits (`COH-GEN-OVERLAP`, mono caps/const budgets, diagnostic-text/exact-span parity, TIR spans/source maps, cross-module duplicate names/imports/interface tables); R9 C0 is a stage0/clang-built `libSystem` bootstrap tool with compile-only partial chain and no C1/C2/C3 or clean-env compiler self-compile; auto-parallelization is Stage A report-only (`auto_spawn: false`, `codegen_enabled: false`) with no Stage B/auto-spawn/codegen, no bounded-loop/recursion proof or fixed-range reductions, constants-only i64 checked arithmetic and f64 total because TIR emits no check; the package build record is an unsigned sidecar with no post-build re-verification or provenance embedding, host bindings/toolchain not separately bound, object kind unit-tested only, `--emit-build-record` rejected with `--check`/prototype/single-file, no package fields in TIR/objects/link verifier and `--lib --separate` unsupported; distributed 0.1.4 is loopback-only with adaptive poll within the unchanged 5 ms steady bound; the performance baseline is non-normative with thin LTO evaluated/not adopted and PGO not run, archive determinism scoped to repeat builds in the recorded environment; zero-copy, verifier, benchmark and native limits are unchanged; `cargo fmt --all --check` is not clean on several new files (formatting residual declared; no formatting-clean claim).

## 7. Where to read next

| Document | Why read it |
|---|---|
| [README.md](../README.md) | Repository entry point and the document inventory. |
| [Themis Lang Documentation Index](../spec/documentation-index.md) | Authority map, document inventory and the decision register. |
| [Language Design Specification](../spec/language/themis-language-design-spec.md) | Source syntax, types, memory, effects and concurrency. |
| [Themis Grammar v1](../spec/grammar/themis-grammar-v1.md) | Accepted grammar and the closed supported subset. |
| [Apple ARM64 ABI Profile and Execution Model](../spec/abi/themis-abi-arm64.md) | Entry point, exit-status mapping, symbol naming, host runtime symbols and the defined-behaviour boundary. |
| [TIR Schema](../spec/tir/themis-tir-schema.md) and [VM Bytecode Format](../spec/bytecode/themis-bytecode.md) | Canonical TIR 0.0.10 (54 instruction kinds; V1 no-import emission stays 0.0.9) and the bytecode container and instruction set. |
| [Diagnostics Schema and Code Registry](../spec/diagnostics/themis-diagnostics-registry.md) | Stable diagnostic codes and their text. |
| [Native Conformance Suite](../tests/native/RESULTS.md) and its [feature map](../tests/native/FEATURE-MAP.md) | Recorded native, ABI, debug, provenance, VM and negative results. |
| [Build Plan](plan/build-plan.md) | Stage gates, work packages and the declared limitations. |
| [Examples](../examples/README.md) | The four example programs with their expected results. |
| [LSP editor protocol](../spec/lsp/themis-lsp.md), [remote registry](../spec/registry/themis-registry.md) and [distributed runtime](../spec/distributed/themis-distributed-runtime.md) | The post-V1 companion artifacts and their bounded contracts. |
| [Feature roadmap](feature-roadmap.md) and [landing page](landing.md) | What release set 0.6.0 delivers, its evidence and its declared limitations. |
| [Documentation style standard](documentation-style.md) | Conventions for documentation changes. |
