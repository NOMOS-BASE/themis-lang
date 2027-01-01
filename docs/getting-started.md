# Getting started with Themis Lang

**Status:** Draft - 0.0.1  
**Version:** 0.0.1  
**Date:** 1 January 2027  
**Authority:** Non-normative guide for a reader who builds and runs the compiler on a workstation. Language semantics, the native ABI and the diagnostics registry belong to the specifications linked in [Where to read next](#6-where-to-read-next); where this guide and a specification differ, the specification governs.

> **Release set 0.5.0.** This guide describes release set 0.5.0 (2 January 2027), the MINOR release-set milestone under THEMIS-VERSION-001 §5.1 that consolidates the additive work after the 0.4.0 release. The pipeline, benchmark and verifier outputs below were refreshed with published TIR schema 0.0.10 (54 instruction kinds; 96 spec fixture files; no-import V1 emission 0.0.9; import-using per-module TIR 0.0.10), grammar artifact 0.0.40 (grammar v1.3), verifier ruleset `themis-verify.obligations.v3` 0.2.0, `themis-build` `-O0`/`-O1`/`-O2` and ABI 0.6.0. Release 0.5.0 adds the package-aware build driver and `themis.build_plan.v2` (imports 50/50, packages 66/66), the R9 syscall target runtime and Themis-owned driver (13 target cases = 12 TIR + 1 fail-closed unsupported; 13 audited artifacts = 12 TIR-mode 66,560-byte images + 1 template 16,640-byte image; 13 driver cases with 12 audited byte-identical outputs; 24/24 chain-verifier mock self-tests), runtime R3 memory accounting (host-runtime 152, VM/post/dist 35/23/49), the optimized host-runtime archive (runtime-perf 24/24, native 147/147 with 65 refreshed executable hashes, selfhost compile 13.23 s → 11.85 s) and selfhost R6.6 (THEMIS-SELFHOST-001 0.6.0; 59/59 typecheck corpus; clean 447/447, 340/340 and 16/16 records). Release 0.4.0 remains history in the [CHANGELOG](../CHANGELOG.md); release notes: [v0.5.0](releases/v0.5.0.md).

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
Release set 0.5.0 supports `-O0` (default), `-O1` and `-O2`; the 0.1.0 release recorded `-O0` only.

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
repository root (`cd ..`) for the steps below. The workspace builds 25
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

### Release set 0.5.0 quick tour

These commands exercise the increments included in release set 0.5.0. Release set 0.5.0 is final at this commit; the annotated tag `v0.5.0` and GitHub release are created by the maintainer from this release commit. Final release-engine verification at source revision `a6a24bf` records 37 of 37 conformance suites passed with 0 failures (1028.8 s total) and `cargo test --workspace --no-fail-fast` 2217 passed, 0 failed, 0 ignored across 172 test binaries; the E14 mutation campaign is clean at `a6a24bf` (129/129/0/0; 125/125 rules; 275856 ms; report SHA-256 `f8dbebd3...`; report commit `f9b935e`); `cargo fmt --all --check` is not clean on several new files (formatting residual declared; no formatting-clean claim). The suite records below are the tracked release-set 0.5.0 records; 0.4.0 and 0.3.0 pins remain historical. The independent 0.4.0 audit addendum is recorded in section 10 and the independent 0.5.0 audit addendum in section 11 of [post-v1-audit.md](design/post-v1-audit.md) (commit `3b4bb4b`; audited release commit `1b28e63`; verification source `a6a24bf`; mutation `a6a24bf`; no blocking finding; limits declared).

```
# Package-aware module imports: 50 cases (11 positive, 37 negative, including 2 positive and 5 negative package cases)
python3 tests/imports/run_imports_suite.py

# Packages, module table and package-aware build driver: 66 cases (including 10 driver cases)
python3 tests/packages/run_packages_suite.py

# Zero-copy direct-into reads: 12 fixtures, zero host-buffer allocations/copies on the declared paths
python3 tests/zero-copy/run_zero_copy_suite.py

# Runtime resource wrapper, R1 memory quota and R3 memory accounting (host-runtime 152 tests)
python3 tests/runtime-resources/run_runtime_resources_suite.py
cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime

# Compiler resource flags, optimized host-runtime archive and deterministic checks (24/24; non-normative baseline in BASELINE.*)
python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline

# Self-hosted bootstrap: clean canonical 447 checks, corpus 340 checks, R6 checker 59/59, 7 fragments
python3 scripts/build_selfhost.py --check
python3 tests/selfhost/run_selfhost_suite.py

# R9 native backend target runtime (13 target cases = 12 TIR + 1 unsupported; 13 audited artifacts = 12 TIR-mode 66,560-byte + 1 template 16,640-byte), Themis-owned driver (13 cases, 12 audited artifacts) and audit toolkit (45 self-tests)
python3 tests/selfcontained/run_backend_subset.py --work-dir /tmp/themis-backend-subset --write-results
python3 tests/selfcontained/run_driver_test.py --work-dir /tmp/themis-driver
python3 tests/selfcontained-audit/run_selfcontained_audit.py

# R9 chain verifier mock self-test (24/24; not C1/C2/C3 evidence)
python3 scripts/run_selfcontained_chain.py self-test
```

Package-aware builds resolve canonical package manifests (`themis.manifest.json` schema 1.0 or 1.1) through the package module table with `themis-build --workspace ... --lock <file> --store <dir> --root-dir <dir>` and emit `themis.build_plan.v2` with root manifest/content hashes, lock and module-table hashes, package records, module bindings and extracted interface/import hashes; `themis.build_plan.v1` remains for prototype-manifest and directory-scan workspaces. The plan is not build provenance; object digests and per-artifact package fields are not bound; data-only packages are omitted from plan `packages`; canonical schema 1.1 module entries carry no interface pins; `themis-interface workspace` does not consume the table; merged lowering remains the default, `--separate` keeps its export subset and no runtime loader exists.

R9 records 13 target cases (12 TIR targets plus 1 fail-closed unsupported case) and 13 audited artifacts PASS (12 TIR-mode images at 66,560 bytes plus 1 template image at 16,640 bytes); the Themis-owned `themis-driver` is a 477,088-byte bootstrap tool built by `scripts/build_backend_driver.py` from `driver_fragment.themis` plus entry/runtime assembly, and its 13 driver cases include 12 audited artifacts whose 12 supported outputs match the C-harness bytes. The driver is stage0/clang-built and linked with `libSystem`; it is not a Tier A0 target. No `compile <source> -o` CLI exists, the chain verifier's real run fails closed with `COMPILE-FAIL`, and no C1/C2/C3 fixed point, clean-env compile path or clean VM exists; R9.0–R9.7 are unimplemented and no self-contained compiler claim is made.

Runtime R3 memory accounting makes the VM exit 70 (`RES-E-MEMORY-QUOTA`) on module/frame/environment/value budget overrun, post exit 70 on environment/frame/value overrun, and maps dist request/result payload overrun to `DIST-ERR-RESOURCE` while the node stays alive; host-runtime samples memory pressure/swap at task checkpoints and uses `try_reserve` for argument/environment copies and handle-table growth. Host-runtime records 152 passing tests; VM/post/dist record 35/23/49 crate tests. Exact per-allocation tracking, post replay/task/report records, dist parsed buffers and temporary expressions, per-invocation overrides, real pressure tests and low-cap soak remain open.

The production host-runtime archive uses `-C opt-level=2 -C codegen-units=1`; in the recorded environment it was repeat-build byte-identical for the fixed basename (archive bytes can vary across build environments; 19,663,496 vs 19,663,504 bytes observed; no absolute cross-environment identity claim), exports the same 69 ABI 0.6.0 symbols and shrank from 21,457,168 to 19,663,496 bytes in the recorded environment. The non-normative baseline at clean `a6963c1` records archive-linked scheduler 1.26x, fallback fs 1.56x, TCP 1.17x, TLS 1.05x, direct fs 1.07x (parity-bound), allocator churn 2.0x on small time, and selfhost stage1 compile 13.23 s → 11.85 s with byte-identical TIR `adfd1b66...`; `tests/native` records 147/147 with 65 executable hash pins refreshed at `a6a24bf`. `lto=fat` is measured but not adopted; PGO, SIMD, async I/O and exec-bridge changes are investigation only.

The selfhost bootstrap at 0.6.0 covers R1-R4, the R5 post-V1 IFC/refinement subset and R6.0-R6.6 checker acceptance (59/59 on stage1 and stage2; 9 positive, 50 negative; 36 distinct codes; 5 build/run, 4 check-only), with clean canonical 447/447 at `f9b935e` (`RESULTS` committed `0ae29f0`), corpus 340/340 at `b4e198f` (`RESULTS` committed `87dc24e`) and workspace 16/16 at `0ae29f0` (`RESULTS` committed `b4e198f`); the 7-fragment Option A aggregate is 369,295 bytes sha256 `7f3dba60...`; the fixed point is TIR `af024902...` (24,810,615 bytes) and object `dcbc015e...`. `COH-ORPHAN`, `COH-GEN-OVERLAP`, trait/impl method bodies, generic record/enum types, diagnostic-text/exact-span parity, full registered-diagnostics parity and TIR spans/source maps remain open; no full V1 self-hosting claim.

TIR schema 0.0.10 is published (schema and canonical form 0.0.10; 22 type kinds, 54 instruction kinds, 11 switch pattern kinds, 5 terminator kinds, 7 region kinds, 8 declaration kinds, 3 export kinds and 5 import-contract export kinds; 50 positive + 46 negative = 96 fixture files). Validators accept 0.0.7 to 0.0.10; `module.imports`, external `module_id` named types and `dispatch_external` require 0.0.10; V1 no-import modules keep emitting 0.0.9/0.0.9 with unchanged bytes and hashes and import-using per-module TIR emits 0.0.10. The TIR suite records 61 fixtures (28 roundtrip, 2 unsupported, 16 negative, 15 external); `tir_ref` reports 50 verified / 46 rejected and self-test 147. Diagnostics registry 0.0.8 carries 140 codes (150 diagnostics cases); ABI 0.6.0 has 69 host runtime symbols and 149 bindings; the standard library 0.0.9 records 367 of 367 fixtures; the registry and distributed suites record 55 of 55 and 49 of 49 cases at 0.1.2 and 0.1.3 respectively, with `--max-connections` (default 128, range 1 to 4096) and accept-path 503 overload. Zero-copy is limited to the declared direct-into paths with host-buffer fallback, and the performance baseline is non-normative and excluded from hashes/provenance.

TIR, verifier and diagnostics counts are unchanged from 0.4.0: the independent verifier records 39 of 39 cases and 352 checks (150 crate tests; V1-in-scope unknown count 0), TIR records 61 fixtures, diagnostics 150 cases at registry 0.0.8, stdlib 367 of 367 fixtures and zero-copy 12 of 12 fixtures. The 0.4.0 pins (conformance 36/36, 1017.2 s; cargo 2203/170; mutation `e2039a1`/`cc5e49a8...`/298859 ms) and 0.3.0 pins remain history.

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
  (THEMIS-STDLIB-001 0.0.9 in release set 0.5.0; the 0.3.0 release recorded 0.0.8) with fixtures under
  [`tests/stdlib/`](../tests/stdlib/RESULTS.md): 367 of 367 fixtures pass, 27 of
  27 modules and 53 of 53 conformance IDs at the current tracked run. The examples
  in this guide use only the core subset and none of the standard library.
- **Design stage.** The specification set is at version 0.5.0; the project is
  an early design with the V1 gates GATE-01 to GATE-15 and the post-V1 gate
  GATE-16 recorded, and it sets no 1.0.0 version. Release set 0.5.0 is a MINOR
  release-set milestone that adds no gate; release set 0.5.0 is final at this
  commit and the annotated tag `v0.5.0` and GitHub release are created by the
  maintainer from this release commit. The independent 0.4.0 audit addendum is
  recorded in section 10 and the independent 0.5.0 audit addendum in section 11 of
  [post-v1-audit.md](design/post-v1-audit.md) (commit `3b4bb4b`; audited release
  commit `1b28e63`; verification source `a6a24bf`; mutation `a6a24bf`; no blocking
  finding; limits declared). Do not treat the compiler as
  production-ready. The post-V1 capabilities are bounded slices with declared
  limits: no general dependent types or theorem proving, no TIR lowering of
  user effects, loopback-only registry and distributed runtime with no TLS and
  no TIR/bytecode/stdlib execution, LSP subset limits and SB-0.1 + R1-R4/R5/R6.6
  self-hosting (not full V1 self-hosting). Release-set 0.5.0 increments are bounded:
  the package-aware build driver consumes the module table and emits `themis.build_plan.v2` but the plan is not build provenance, object digests and per-artifact package fields are not bound, data-only packages are omitted from plan `packages`, schema 1.1 module entries carry no interface pins, `themis-interface workspace` does not consume the table, merged lowering remains the default and no runtime loader exists; the R9 syscall target runtime and Themis-owned driver are prototypes, the driver is stage0/clang-built with `libSystem`, no `compile <source> -o` CLI exists, the chain verifier's real run fails closed, no C1/C2/C3 fixed point, clean-env path or clean VM exists, and R9.0-R9.7 are unimplemented; runtime R3 memory accounting is partial (exact per-allocation tracking, post replay/task/report records, dist parsed buffers/temporary expressions, per-invocation overrides, real pressure tests and low-cap soak remain open); zero-copy is path-limited; the performance baseline is non-normative and `lto=fat` is a candidate only with PGO/SIMD/async/exec-bridge investigation only; stage0 `--memory-limit` is enforced on the driver process by the 50 ms RSS watchdog (exit 70 `RES-E-COMPILER-MEMORY`) while clang/linker children are not sampled and per-child admission remains future work; selfhost R6.6 limits (`COH-ORPHAN`, `COH-GEN-OVERLAP`, trait/impl method bodies, generic record/enum types, diagnostic-text/exact-span parity and compiler-source checker acceptance) remain open; `cargo fmt --all --check` is not clean on several new files (formatting residual declared; no formatting-clean claim); and the self-contained compiler is a design and native backend target-runtime/driver prototype with C1/C2/C3 fixed point and R9.0-R9.7 unimplemented.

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
| [Feature roadmap](feature-roadmap.md) and [landing page](landing.md) | What release set 0.5.0 delivers, its evidence and its declared limitations. |
| [Documentation style standard](documentation-style.md) | Conventions for documentation changes. |
