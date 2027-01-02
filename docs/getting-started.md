# Getting started with Themis Lang

**Status:** Draft - 0.0.1  
**Version:** 0.0.1  
**Date:** 1 January 2027  
**Authority:** Non-normative guide for a reader who builds and runs the compiler on a workstation. Language semantics, the native ABI and the diagnostics registry belong to the specifications linked in [Where to read next](#6-where-to-read-next); where this guide and a specification differ, the specification governs.

> **Release set 0.10.0 (experimental candidate). This guide describes release set 0.10.0 (2 January 2027), an experimental/candidate MINOR release-set milestone under THEMIS-VERSION-001 §5.1 for the Option A S38 rich compiler candidate and refreshed S38 selfhost records at release baseline HEAD `d5637c46` (S38 implementation `8536f7a4`; `release_evidence=false`; not full V1 and not production-ready; TIR backend still stage0/LLVM). The pipeline, benchmark and verifier outputs below retain the v0.7.0 refresh with published TIR schema 0.0.10 (54 instruction kinds; 96 spec fixture files; no-import V1 emission 0.0.9; import-using per-module TIR 0.0.10), grammar artifact 0.0.40 (grammar v1.3), verifier ruleset `themis-verify.obligations.v3` 0.2.0, `themis-build` `-O0`/`-O1`/`-O2` and ABI 0.6.0; release 0.10.0 adds the S38 Option A quick tour in section 5. No full conformance, cargo or E14 mutation rerun was performed for 0.8.0, 0.9.0 or 0.10.0; the v0.7.0 full records are historical. Release 0.9.0 and earlier remain history in the [CHANGELOG](../CHANGELOG.md); release notes: [v0.10.0](releases/v0.10.0.md). The independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared). Release set 0.10.0 is finalized as an experimental candidate at this commit; the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit.

## 0. Purpose and scope

This guide takes you from a clone of the repository to a native macOS Apple
Silicon ARM64 executable built from a Themis source program, and then through
the compiler pipeline that produces it.

Themis Lang is at an early design stage. The specification set is at version
0.9.0; the V1 gates GATE-01 to GATE-15 remain `Passed` and GATE-16 records the
bounded post-V1 expansion with declared limitations at release set 0.3.0;
release set 0.9.0 is an experimental/candidate MINOR release-set milestone for
the Option A C1 subset compiler candidate at S31 (source code `417d5665`; release baseline `20041874`) and adds no gate. The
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
Release set 0.10.0 (with the retained v0.7.0 toolchain) supports `-O0` (default), `-O1` and `-O2`; the 0.1.0 release recorded `-O0` only.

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

### Release set 0.10.0 experimental candidate quick tour

Release set 0.10.0 is an experimental/candidate release-set milestone for the **Option A S38 rich compiler candidate** and refreshed S38 selfhost records at release baseline HEAD `d5637c46` (S38 implementation `8536f7a4`; `release_evidence=false`; not a full V1 or full self-hosted compiler and not production-ready; TIR backend remains stage0/LLVM). It is finalized as an experimental candidate at this commit; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit. Final S38 pins: C0' 1,478,560 B sha256 `fd56ac70...`; S 149,358 B / 2,502 lines / 280 functions sha256 `ff7b8701...`; C1 = C2 = C3 4,767,744 B sha256 `be2d7e7a...`; rich source 406,185 B / 6,257 lines / 860 declarations sha256 `c2f1f595...`; assembled rich source 410,700 B sha256 `af444311...`; rich target 15,007,744 B sha256 `33084585...`; output_sink 1,064,960 B sha256 `cf8f1512...`. Patch A makes rich `check_program` safe on malformed input (clean SYN JSON, exit 0, no SIGSEGV) while `compile_program`/valid-module TIR are unchanged; full-source compile reaches TIR 26,397,790 B sha256 `aea6d736...` for the recorded R6.7 source and 26,433,726 B sha256 `52484409...` for the patched S38 source. S32-S37 added the 12-register ABI, derived 280/512/640/900 tiers, 4 GiB reserve, SHA/seed-allocator memory cuts, the runner host-memory preflight (`--memory-preflight off|warn|refuse`, default off) and `rt_output_*` runtime sinks/TIR path. Refreshed S38 selfhost records at `d5637c46`: canonical 447/447 at `8536f7a4`/`RESULTS` `27b7f361`; corpus 340/340 at `3fe125aa`/`RESULTS` `0afbae6f`; workspace 16/16 at `400394e4`/`RESULTS` `c06713de`; typecheck 81/81 on stage0 and stage1/stage2; span 860 rows/149,416 B sha256 `d0d68caf...`; stage1==stage2 TIR 26,433,726 B sha256 `52484409...`; stage2==stage3 object 15,058,168 B sha256 `437bbb17...`; launcher 5/5. The rich compiler is SB-0.1 + R1-R6.6 (no imports/stdlib/full V1 checker); `coverage.obligations` Patch B not landed; compile mirrors compile_program (no typecheck); exports internal; `out_span=0`; no atomic rename; wrapper source <=1 MiB and streams <=32 MiB; 128 MiB stack out+wide only. R7 external sign-off and R8 clean VM remain pending; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. No full conformance, cargo or E14 mutation rerun was performed for 0.8.0, 0.9.0 or 0.10.0; the v0.7.0 full records remain historical. `cargo fmt --all --check` is not clean on several files (formatting residual declared; no formatting-clean claim); TCB manifests are unchanged.

```text
# Validate the rich selfhost aggregate (406,185 B; SHA-256 c2f1f595...) and assemble the rich wrapper
python3 scripts/build_selfhost.py --check
python3 scripts/build_rich_option_a.py --out /tmp/rich-assembled.themis --report /tmp/rich-assembly.json

# S38 focused fixture/audit and guarded chain tests (build C0'/chain as in the 0.9.0 tour with S38 pins)
python3 tests/selfcontained/run_option_a_s38_test.py
python3 tests/selfcontained/run_option_a_s38_guarded.py

# Guarded rich compile and full self-source TIR (one heavy run at a time)
compiler/target/release/themis-run --memory-preflight refuse --memory-metric rss \
  --memory-limit 3072MiB --resource-report /tmp/rich-compile.resources.json \
  /tmp/C1.macho compile /tmp/rich-assembled.themis -o /tmp/rich-compiler.macho
compiler/target/release/themis-run --memory-preflight refuse --memory-metric rss \
  --memory-limit 3072MiB --resource-report /tmp/self-source.resources.json \
  /tmp/rich-compiler.macho compile selfhost/compiler.themis -o /tmp/s38-self.tir

# Refreshed S38 selfhost suites
python3 tests/selfhost/run_selfhost_suite.py
python3 tests/selfhost/corpus/run_full_corpus.py
python3 tests/selfhost/run_workspace_suite.py
```

The 0.9.0, 0.8.0 and 0.7.0 quick tours below remain retained as history; the 0.9.0 release notes, S31 candidate and historical audit sections are not rewritten.

### Release set 0.9.0 experimental candidate quick tour

Release set 0.9.0 is an experimental/candidate release-set milestone for the **Option A C1 subset compiler at S31** (source code `417d5665`; release baseline `20041874`; `release_evidence=false`; not a full V1 or full self-hosted compiler and not production-ready). It is finalized as an experimental candidate at this commit; the independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](design/post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; the annotated tag `v0.9.0` and GitHub release are created by the maintainer from this release commit. C0' is a stage0-built seed (1,329,872 B, sha256 `3ae1d5f5...`); S is 133,096 B / 2,304 lines / 280 functions; C1 = C2 = C3 are 4,767,744 B sha256 `ceb7860c...`; the real chain reports `complete=True fixed_point=True` with `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`. S31 records Tier A0 PASS for C1/C2/C3, 28 fixture stage runs (7 fixtures x 4 stages) and 59 clean-env checks; the four narrow fixtures plus `string_escapes` (`948db529...`), `backslash_literal` (`4f4e1685...`) and `unicode_escapes` (`feca7e5f...`) pass. S31 adds spec-conformant `u{HEX}` string escapes (uppercase hex, 1-6 digits, no leading zeros, non-surrogate Unicode scalar, UTF-8; backslash literal, no backslash escapes; malformed/raw input fails closed exit 1) and corrects S30's non-conformant backslash escapes. Guarded serial RSS with `themis-run --memory-metric rss`: C0'->C1 2,126,938,112 B / 7.95 s under 2560MiB, C1->C2 1,210,499,072 B / 3.37 s and C2->C3 1,237,286,912 B / 3.16 s under 3072MiB; swap unchanged; watchdog not triggered; the C0'->C1 margin is still tight (S30 natural peak 2,755,330,048 B, sampled above the cap). S29/S30 memory work and S31 do not reclaim fallback mmaps; narrow record/`byte_text`/`rt_alloc` inline mmap remain unchecked. The rich `selfhost/compiler.themis` (404,716 B; 860 function declarations) is not compiled by C1; the gap analysis is static planning only. R7 external sign-off and R8 clean VM remain pending. No full conformance, cargo or E14 mutation rerun was performed for 0.8.0 or 0.9.0; the v0.7.0 full records (39/39, 1054.1 s at `20decc6`; cargo 2253/0/176 at `9830f5c`; E14 129/129 at `20decc6`, report `1c86268`) remain historical. `cargo fmt --all --check` is not clean on several files (formatting residual declared; no formatting-clean claim); TCB manifests are unchanged.

```text
# Build the stage0 seed C0' (stage0/clang-built; non-gating; allowed only to produce C1)
python3 scripts/build_option_a_compiler.py --out-dir /tmp/option-a-s31

# Run the candidate Option A chain; expect release_evidence=false and C1=C2=C3
python3 scripts/run_selfcontained_chain.py option-a \
  --c0 /tmp/option-a-s31/option-a-compiler \
  --source selfhost/selfcontained/option_a/compiler.themis \
  --fixture examples/hello.themis \
  --output-dir /tmp/option-a-s31-chain --report /tmp/option-a-s31-chain.json

# S31 escape/fixture suite (34 cases); use --c0 to reuse the built seed
python3 tests/selfcontained/run_option_a_s31_test.py --c0 /tmp/option-a-s31/option-a-compiler

# Guarded RSS example, one heavy run at a time (see manual section 3.18)
compiler/target/release/themis-run --memory-metric rss --memory-limit 2560MiB \
  --resource-report /tmp/c0-to-c1.resources.json \
  /tmp/option-a-s31/option-a-compiler compile \
  selfhost/selfcontained/option_a/compiler.themis -o /tmp/C1.macho
```

The chain compiles S three times and is memory-heavy. Recorded guarded RSS: C0'->C1 2,126,938,112 B / 7.95 s at 2560MiB; C1->C2 1,210,499,072 B / 3.37 s and C2->C3 1,237,286,912 B / 3.16 s at 3072MiB; swap unchanged and watchdog not triggered, but the C0'->C1 margin remains tight because S30's natural peak was 2,755,330,048 B. Use `--fixture-manifest` for the seven S31 audit fixtures; the manifest format is in [`tests/selfcontained-audit/README.md`](../tests/selfcontained-audit/README.md). Emitted targets are mode `0644`; direct execution requires `chmod 0755`. The 0.8.0 and 0.7.0 quick tours below remain retained as history; the 0.8.0 release notes and S28 audit record are not rewritten.

### Release set 0.8.0 experimental candidate quick tour

Release set 0.8.0 is an experimental/candidate release-set milestone for the **Option A C1 subset compiler** (`release_evidence=false`; not a full V1 or full self-hosted compiler and not production-ready). It was finalized as an experimental candidate at the 0.8.0 release commit; the annotated tag `v0.8.0` and GitHub release were created by the maintainer from that release commit. C0' is a stage0-built seed (1,180,544 B, sha256 `53a9a77d...`); S is 122,507 B / 2,203 lines / 272 functions; C1 = C2 = C3 are 4,767,744 B sha256 `c695bc46...`; the real chain reports `complete=True fixed_point=True` with `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`. First independent audit `7433c64f` and second review `60f0727a` record Tier A0 PASS, 35 clean-env checks and four fixtures at all four stages; R7 external sign-off and R8 clean VM remain pending. C1 compile-S is O(n²) and peaks at ~2.62 GB RSS; S29 memory work was not landed/reverted and the `themis-run` footprint guard currently blocks the C0'->C1 regression run. No full conformance, cargo or E14 mutation rerun was performed for 0.8.0; the v0.7.0 full records (39/39, 1054.1 s at `20decc6`; cargo 2253/0/176 at `9830f5c`; E14 129/129 at `20decc6`, report `1c86268`) remain historical. `cargo fmt --all --check` is not clean on several files (formatting residual declared; no formatting-clean claim).

```
# Build the stage0 seed C0' (stage0/clang-built; non-gating; allowed only to produce C1)
python3 scripts/build_option_a_compiler.py --out-dir /tmp/option-a-c0

# Run the candidate Option A chain; expect release_evidence=false and C1=C2=C3
python3 scripts/run_selfcontained_chain.py option-a \
  --c0 /tmp/option-a-c0/option-a-compiler \
  --source selfhost/selfcontained/option_a/compiler.themis \
  --fixture examples/hello.themis \
  --output-dir /tmp/option-a-chain --report /tmp/option-a-chain.json
```

The chain compiles S three times and is memory-heavy (recorded audit: C0'->C1 7.08 s / 2.08 GB, C1->C2 21.59 s / 2.62 GB, C2->C3 21.43 s / 2.35 GB; reviewer independent C1 compile 23.64 s / 2.21 GB). Expect the artifacts above and `RESULT: PASS`, `MODE: chain`, `BOOTSTRAP: option-a`, `CHAIN: complete=True fixed_point=True`. Use `--fixture-manifest` for the four audit fixtures (`hello_write`, `text_concat`, `call_record_arg`, `argv_fs`); the manifest format is in [`tests/selfcontained-audit/README.md`](../tests/selfcontained-audit/README.md). Emitted targets are mode `0644`; direct execution requires `chmod 0755`. The Option A subset supports Int/Bool/Text, functions/recursion, let/assignment, expression if/match, records and record-literal call arguments, field access/assignment, `text_concat`/`text_len`/`text_byte_at`/`text_slice`/`byte_text`, bitwise builtins, Text content equality/ABI, argv/fs runtime calls, region/allocator heap and S. Loops, imports, traits, generics, enums, arrays, bytes, closures, full match forms, string escapes and a bump heap are unsupported; the full V1 language, standard library, package/module system, full diagnostics and TIR 0.0.10 parity are not claimed. The 0.7.0 quick tour below remains retained as history and as the last full-record tool tour.

### Release set 0.7.0 quick tour

These commands exercise the increments included in release set 0.7.0. Release set 0.7.0 is final at this commit; the annotated tag `v0.7.0` and GitHub release are created by the maintainer from this release commit. Final release-engine verification at source revision `20decc6` records 39 of 39 suites passed, 0 failed, 1054.1 s total and `cargo test --workspace --no-fail-fast` 2253 passed, 0 failed, 0 ignored across 176 test binaries at `9830f5c`; the E14 mutation campaign is clean at `20decc6` (report commit `1c86268`: 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 278008 ms: verifier 109994, TCTL 99783, claim mapping 68199; report SHA-256 `9c3769698672474f5a7e0d36e9e1b36087550af0e3f1e48da37ff078f0102256`); `cargo fmt --all --check` is not clean on several new files (formatting residual declared; no formatting-clean claim).

```
# Selfhost 0.8.0 R6.7: 81/81 typecheck corpus, 19 exact parity + 5 span parity; --span-table sidecar
python3 scripts/build_selfhost.py --check
python3 tests/selfhost/run_selfhost_suite.py

# R9 C0 extended source subset: 22 source cases (21 audited targets + fail-closed), clean-env compile/run
python3 tests/selfcontained/run_source_test.py --work-dir /tmp/themis-source-test --write-results
python3 tests/selfcontained-audit/run_selfcontained_audit.py

# Packages and consumer build-record verification: 81 cases (7 build-record + 8 verification); imports 54 cases
python3 tests/packages/run_packages_suite.py
python3 tests/imports/run_imports_suite.py

# Compiler build memory admission (task-66): 28/28 deterministic checks; non-normative baseline in BASELINE.*
python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline

# Network/TLS readiness (task-67): 13/13 checks; TLS session reuse rejected
python3 tests/stdlib/network-perf/run_network_perf_suite.py
```

Selfhost 0.8.0's R6.7 slice adds stage0-shaped diagnostic fields and rendered text, exact diagnostic parity for 19 marked fixtures across 10 codes, per-file multi-module spans for 5 span-parity negatives, and the return-position match-arm mismatch fix. The launcher accepts `--span-table PATH` in compile mode and writes the `themis.selfhost_span_table.v1` function-span sidecar (860 rows, 149,416 bytes, sha256 `e356442d...`; stage1==stage2; TIR unchanged), validated by `check_span_sidecar.py`; the worker stack is 128 MiB. The typecheck corpus is 81 cases (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 built+ran, 11 check-only); Option A aggregate is 7 fragments, 404,716 bytes sha256 `145363b0...`; fixed point TIR is 26,397,790 bytes sha256 `aea6d736...` and object 15,025,832 bytes sha256 `581d83e0...`. Clean records: canonical 447/447 at `9830f5c` (`RESULTS` `6c64aa8`), corpus 340/340 at `1daf7a2` (`RESULTS` `20decc6`), workspace 16/16 at `6c64aa8` (`RESULTS` `1daf7a2`). Limits: exact parity covers the 19 marked fixtures/10 codes and span parity the 5 multi-module negatives; the remaining 62 cases keep default fields/code/category/registry/span-presence checks; diagnostic order is not sorted; the sidecar maps functions only (`fn`..`end`), not blocks, instructions, declarations, exports, runtime checks, ECMA-426 lines or DWARF. No full V1 self-hosting claim.

The extended R9 C0 source-subset compiler adds records, `div`/`rem`, boolean and bitwise operations, `Text` byte/slice operations, observed `Option` match forms and an extended ABI. `run_source_test.py` records 22 cases (21 audited targets + fail-closed `unsupported_while`), 22 audited artifacts including chain C1, and 0 source findings; the driver is 1,288,640 bytes sha256 `b449acff...`. `run_selfcontained_chain.py --compile-only` records C0→C1 compile and audit PASS with `chain.complete=false`; the full chain exits 1 at C1→C2 `COMPILE-FAIL` because C1 is the hello application; chain mock self-test 25/25. No C1/C2/C3 fixed point, clean-env compiler self-compile or clean VM is claimed; the current compiler source (377 functions, 2,559 blocks, 3,012,388 bytes TIR) exceeds the front-end and 6-function/16-block caps.

THEMIS-PKG-001 0.2.1 adds `themis-pkg verify-build-record`, which recomputes the record hash, root manifest/lock, module table, graph/interfaces, plan hash, TIR hashes and hashes existing artifact/object/plan/TIR evidence without rebuilding or network; new error `PKG-ERR-BUILD-RECORD` and conformance `PKG-VERIFY-01`; the TIR hash record correction distinguishes TIR canonical-form 0.0.9/0.0.10 SHA-256 records from D-01 digest records. Packages record 81/81 (7 build-record + 8 verification cases), `themis-pkg` 59 crate tests, 12 seed records/68 probes. Limits: existing artifacts are hashed, not rebuilt; the record remains an unsigned sidecar not embedded in existing provenance, and toolchain identity is not bound.

Imports record 54/54 cases (13 positive, 37 negative check, 1 TIR-build, 3 legacy); external enum references use the real external `module_id` type form when the imported enum name is unique across direct providers and collision-free, with a validated local layout witness and prefixed fallback on collision; `themis-modules` records 32 tests and `themis-llvm` lib 132 tests. Limits: external record-alias `module_id` references, enum/record layout in `module.imports`, third-module provider types, cross-module function values, generic exports, traits/impls, `--lib --separate` and runtime loading remain unimplemented; the default build remains merged.

Task-66 adds conservative parallel `--separate` memory admission: per-module estimate `32 MiB + 80*TIR bytes + 32*source bytes`, capacity `memory_limit - driver_reserve`, deterministic `RES-W-MEMORY-PRESSURE` on reduced concurrency and pre-clang refusal `RES-E-UNIT-TOO-LARGE` (exit 1, no output paths). `tests/runtime-perf` records 28/28 deterministic checks; clean capture at `f83bf78` records stage0 `--lib --tir` 22.307 s / 1,899,266,048 B RSS with unchanged outputs, 10-module chain jobs8/256MiB 0.480 s vs 0.201 s (2.38x) with identical objects/executable, and a 2000-function module refused at 256MiB. Timings are non-normative; the link step and clang/linker children are not sampled.

Task-67 adds `poll(2)` accept readiness in 2 ms slices and `TCP_NODELAY` without ABI change (69 symbols) or new capability. `tests/stdlib/network-perf` records 13/13 checks; HTTP connection-per-request close 0.299→0.0142 s (21.0x; p50 2.95 ms→39 µs), TLS accept 0.632→0.270 s (2.34x), TLS connection-per-request 0.235→0.120 s (1.95x); four-worker TLS 1,075 handshakes/s. TLS session reuse is rejected and disabled because a resumed SecureTransport session crossed a certificate rotation (`tls-rotate`: first=5, second=-7); blocking calls remain and non-blocking event-loop I/O is design-only. Host-runtime records 152 tests and stdlib 367/367 fixtures.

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
  (THEMIS-STDLIB-001 0.0.9 in release set 0.10.0; the 0.3.0 release recorded 0.0.8) with fixtures under
  [`tests/stdlib/`](../tests/stdlib/RESULTS.md): 367 of 367 fixtures pass, 27 of
  27 modules and 53 of 53 conformance IDs at the current tracked run. The examples
  in this guide use only the core subset and none of the standard library.
- **Design stage.** The specification set is at version 0.10.0; the project is an early design with the V1 gates GATE-01 to GATE-15 and the post-V1 gate GATE-16 recorded, and it sets no 1.0.0 version. Release set 0.10.0 is an experimental/candidate MINOR release-set milestone for the Option A S38 rich compiler candidate and refreshed S38 selfhost records at release baseline HEAD `d5637c46` (S38 implementation `8536f7a4`) and adds no gate; release set 0.10.0 is finalized as an experimental candidate at this commit, the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit. Do not treat the compiler as production-ready. The TIR backend remains **stage0/LLVM**; the rich compiler is SB-0.1 + R1-R6.6 (no imports/stdlib/full V1 checker); `coverage.obligations` Patch B not landed; compile mirrors compile_program (no typecheck); exports internal; `out_span=0`; no atomic rename; wrapper source <=1 MiB and streams <=32 MiB; 128 MiB stack out+wide only. S38 adds Patch A checker safety and full-source TIR match; S32-S37 added the 12-register ABI, derived 280/512/640/900 tiers, 4 GiB reserve, SHA/seed-allocator memory cuts, the runner host-memory preflight and `rt_output_*` runtime sinks/TIR path. Refreshed S38 selfhost records at `d5637c46`: canonical 447/447, corpus 340/340, workspace 16/16, typecheck 81/81 on stage0 and stage1/stage2, span 860 rows/149,416 B `d0d68caf...`, TIR 26,433,726 B `52484409...`, object 15,058,168 B `437bbb17...`; pre-Patch-A values remain history. R7 external sign-off and R8 clean VM remain pending; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; no blocking finding; limits declared); no pending audit addendum remains. No full conformance/cargo/mutation rerun was performed for 0.8.0, 0.9.0 or 0.10.0; last full records remain v0.7.0 (39/39 at 1054.1 s at `20decc6`; cargo 2253/0/176 at `9830f5c`; E14 129/129 at `20decc6`, report `1c86268`). TCB manifests and companion artifacts are unchanged; formatting residual declared. The independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](design/post-v1-audit.md) and remains history; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; no blocking finding; limits declared); no pending audit addendum remains.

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
| [Feature roadmap](feature-roadmap.md) and [landing page](landing.md) | What release set 0.10.0 delivers as an experimental candidate, and its declared limits. |
| [Documentation style standard](documentation-style.md) | Conventions for documentation changes. |
