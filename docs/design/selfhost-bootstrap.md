# Self-hosted compiler bootstrap (declared subset SB-0.1)

**Status:** Implemented experiment and bootstrap gate, not a V1 self-hosted compiler.
**Date:** 1 January 2027
**Scope:** Themis-authored compiler front end for the declared bootstrap subset SB-0.1,
built and checked by the existing Rust compiler (stage0), with a stage0 -> stage1 ->
stage2 -> stage3 fixed point for the compiler's own source.
**Decision context:** DR-ARCH-D11 fixes the V1 compiler as Rust and non-self-hosted; self-hosting
is a post-V1 step under a written gate. This document records a bounded bootstrap experiment.
It changes no decision, gate, specification or V1 claim.

## 1. What is actually self-hosted, and what is not

The compiler **front end for SB-0.1** is written in Themis source:

| Component | Language | Notes |
|---|---|---|
| Source text scanner (whitespace, comments, strings, identifiers, integers) | Themis (`selfhost/compiler.themis`) | Reads `Text` bytes through `text_byte_at`. |
| Pre-scan of record and function signatures | Themis | Allows forward calls and self/mutual recursion in compiled programs. |
| Recursive-descent parser and TIR emission for SB-0.1 | Themis | Emits canonical TIR 0.0.9 JSON as `Text`. |
| TIR document assembly and canonical JSON escaping | Themis | `~`-free: structural quotes use a U+0001 sentinel converted by `q()`; `esc()` writes JCS escapes. |
| Host runtime, `themis-build` backend, LLVM lowering, linker, `tir-check`, `tir-verify` | Rust / clang (unchanged) | Not self-hosted. |
| File I/O around the compiler call | C (`selfhost/launcher.c`) | Tiny I/O shim only: reads the source path, calls the exported Themis function, writes the returned `Text`, maps `ERROR:` to exit 1. |

The Themis compiler module exports:

```text
export version 1 fn compile_program (source: Text, allocator heap: Allocator) -> Text effects memory_mutate
```

`Text` is the Themis ABI fat value `{ptr, len}`; the function returns either canonical TIR
JSON or an `ERROR: ...` diagnostic text. The C launcher does no lexing, parsing, checking or
code generation. It exists because an SB-0.1 program has no argv, stdin or stdout; the alternative
would be an unverified I/O library, and the bootstrap deliberately avoids that.

What is **not** self-hosted:

- the backend, LLVM emitter, object writer, linker, host runtime and provenance/source-map records;
- the TIR verifier (`tir-check`/`tir-verify`) and the bytecode VM;
- the full Themis language (see §3): the self-hosted compiler accepts only SB-0.1;
- the standard library, packages, effects/capabilities, traits, generics, enums, floats, arrays,
  slices, bytes, multiple modules/imports, `const`, `scope`/`task`, `dispatch`, `propagate`,
  traits/impls, and the canonical formatter;
- the diagnostic registry: the self-hosted compiler emits its own `ERROR: ...` strings with a
  byte offset, not registered `SYN-*`/`TYP-*` diagnostics. It is not a conformant diagnostic
  producer. `examples/invalid.themis` is rejected with `ERROR: SYN: expected punctuation at 146`,
  exit status 1 and no output file.

This is **not full language self-hosting** and no such claim is made.

## 2. Bootstrap tiers and trust boundary

```text
stage0  existing Rust seed: compiler/target/release/themis-lower + themis-build + tir-check
stage1  selfhost/compiler.themis lowered by stage0 (themis-lower), its TIR metadata recursion
        budget raised for the bootstrap build (see §5), built by themis-build --tir --lib and
        linked with selfhost/launcher.c + host runtime archive
stage2  the TIR emitted by stage1 for selfhost/compiler.themis, budget metadata raised for the
        bootstrap build, built by themis-build --tir --lib and linked with the launcher
stage3  the TIR emitted by stage2 for selfhost/compiler.themis, likewise built; stage3's object
        is compared with stage2's object
```

Fixed-point equations checked by `tests/selfhost/run_selfhost_suite.py`:

1. `stage1(selfhost/compiler.themis)` and `stage2(selfhost/compiler.themis)` are **byte-identical**
   TIR files (3,754,809 bytes, sha256 `2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776`).
2. `stage2`'s object and `stage3`'s object are **byte-identical** (sha256
   `ccb82e02d08318cfa3880a5f662d36fdd59cae2deb3aa99ac404fa29f0d1709a`), so stage2 and stage3 are the
   same compiler binary. Because stage3's TIR is rebuilt from `stage2(selfhost/compiler.themis)`
   and stage2 was built from `stage1(selfhost/compiler.themis)`, this is the same-result
   comparison of DR-ARCH-D11's staged bootstrap shape.
3. For every corpus program, stage1 and stage2 emit byte-identical TIR and the native
   executables built from stage0 source, stage1 TIR and stage2 TIR all exit with the declared
   status (table in §6 and `tests/selfhost/RESULTS.md`).

Trust: stage0 remains the trusted seed (as in DR-ARCH-D11). The fixed point shows that the
Themis compiler can reproduce itself from its own emitted TIR; it does **not** eliminate trust in
the Rust backend, LLVM, clang or the launcher, and it is not diverse double-compiling and not an
assurance claim. `themis-build` and `tir-check` are the same binaries the rest of the repository
uses.

## 3. The declared subset SB-0.1

SB-0.1 is the language the self-hosted compiler accepts. The compiler's own source is written in
SB-0.1, which is why the self-compile step works.

### 3.1 Module structure

```text
module <name> id "<module_id>" generation 1 aliasing tree_borrows do
  record <name> { <field>: <type>, ... }
  fn <name> (<param>: <type>, ...) -> <type> effects <none|memory_mutate> do ... end
  export version 1 fn <name> (...) -> <type> effects <none|memory_mutate> do ... end
end
```

- One module per file; no imports. `generation 1` and `aliasing tree_borrows` are required.
- Records must be declared before use. Record fields are written in declaration order; record
  literals must list fields in declaration order (the emitter writes them in source order).
- Function names may be called before their declaration; mutual recursion is supported through the
  pre-scan. A function call is `name(args)`; function values and indirect calls are not supported.
- `themis_main` for a standalone executable must be `() -> Int effects none` (the ABI entry rule);
  it therefore cannot allocate with an allocator parameter. Allocating programs are library
  modules such as `compile_program(Text, Allocator) -> Text`.
- An allocator parameter uses the existing syntax `allocator <name>: Allocator`; the declared
  subset requires the allocator to be named `heap` and a region block to be written
  `region <rb> alloc heap do ... end` (any region name is accepted; allocations use the `heap`
  allocator handle passed in by the caller, `0` = default heap).

### 3.2 Types

`Int`, `Bool`, `Text`, `Unit`, `Allocator`, `Option<Int>`, `Option<Text>`, and named records
(including nested records, e.g. `estate` inside `st`). `Bool` is `true`/`false`; `Unit` is `unit`.
Integer literals are unsigned decimal digits (write `0 sub 5` for negative values). There are no
floats, `Bytes`, arrays, slices, tuples, enums, `Result`, `Option` other than the two element
types above, generics, traits or capabilities.

### 3.3 Statements

- `let name: Type = expr` (type annotation required) and `let mut name: Type = expr`;
- `name = expr` for a previously bound local; field assignment is not supported;
- `ret expr`; `ret` terminates its block;
- `region rb alloc heap do` statements `end` — at most one region per function, terminal in the
  function body. `region` blocks are needed only by the allocating builtins.
- There is no loop statement (as in the V1 language); iteration is by recursion.

### 3.4 Expressions and builtins

- atoms: Int, `true`/`false`, `unit`, Text literals, identifiers, `( expr )`, record literal
  `{ f: e, ... }`, `if c then a else b`, `match e { some(x) -> a, none -> b }`;
- postfix `.field` chains;
- prefix `not`; binary `or`, `and`; one non-chaining comparison
  (`eq ne lt le gt ge`); `add sub mul div rem`; calls and `(expr)`/precedence follow the V1
  grammar;
- `match` is supported only on `Option` values with the exact arm shape
  `some(<ident>) -> expr, none -> expr` (the order is fixed); `if` expressions are supported in any
  context with a known expected type (let annotation, return type, call argument, record field,
  another branch, or arithmetic);
- predeclared builtins: `text_len`, `text_byte_at`, `text_slice`, `text_concat`, `byte_text`,
  `int_and`, `int_or`, `int_xor`, `int_shl`, `int_shr`, `int_not`. `text_slice`, `text_concat` and
  `byte_text` require being inside a `region` and require their allocator argument to be `heap`;
- Text literals are printable ASCII, may contain a backslash as an ordinary character, and may
  use Themis `u{HEX}` escapes (`u{22}` for quotes, `u{1}` for the internal template sentinel).
  `//` line comments are skipped.

### 3.5 Explicitly outside SB-0.1

Enums, traits and `impl`, generics, capabilities/grants and all effect sets other than `none` and
`memory_mutate`, `Float`/`Bytes`/arrays/slices/tuples, `Result`, `match` on records/enums/Result,
`let` without an annotation, multiple or non-terminal regions, field assignment, `const`,
`scope`/`task`, `checkpoint`, `load`/`unload`, `dispatch`, `propagate`, `arena`, `low_level`
functions, `export` of anything other than a function, multiple modules, the standard library,
and any use of an allocator name other than `heap` in allocating builtins.

The selfhost compiler does not implement the V1 type checker or ownership/borrow/effect checks.
It uses the declared types to emit TIR and relies on `tir-check` and the backend to reject
malformed TIR; it is a compiler for a well-typed declared subset, not a verifier. Badly typed
input may be rejected by the backend or produce TIR diagnostics rather than a registered
`TYP-*` diagnostic. Only the syntax-error path is exercised as a negative test.

## 4. TIR emission contract

`compile_program` emits one canonical TIR 0.0.9 document (RFC 8785/JCS bytes: sorted keys, compact
separators, JCS string escapes). Artifacts are checked with
`compiler/target/release/tir-check --document <file> --json`; every corpus and self-compile TIR
passes (`ok: true`, empty diagnostic codes).

- Module metadata uses the lowering defaults: `compile_time_budgets` (recursion_depth 128,
  type_length 1048576, const_eval_fuel 1000000), `monomorphization_caps` (instantiation_depth 128,
  specializations_per_item 1024, code_size_bytes 67108864, build_time_seconds 300),
  `recursion_budget` `{"limit":1024,"source":"default"}`, `specializations: []`.
- Symbol ids are `<module_id>/fn#<index>` and `<module_id>/record#<index>`; function ids `fN`,
  blocks `bN`, regions `r0`/`r1`, values `vN`. Exports carry the function signature and version.
- Every function gets a `resource_quota` runtime check (call depth) and every `add`/`sub`/`mul`
  gets an `overflow` runtime check with the same condition and evidence text as the Rust lowerer;
  `div`/`rem` are not guarded. Overflow checks are `trap`; call-depth checks are `panic_record`.
- `if` emits `cond_br` to then/else blocks that branch to a join block with a parameter; `match`
  emits a `switch` over the Option, a `payload` instruction in the `some` arm, and a `convert`
  failure-path node plus `conversion_relations` entry in the `none` arm.
- Record types are emitted as named record aliases (`{"args":[],"fields":[...],"kind":"record",
  "name":"..."}`) in signatures and body instructions, with field types normalized recursively.
- `source_revision` is `selfhost-sb0.1:<module_id>`; the Rust lowerer uses `sha256:<source bytes>`.

The selfhost TIR is **not byte-equal to stage0 TIR** and the suite does not claim it is. Declared
non-semantic differences (all accepted by `tir-check` and executed by the backend):

| Area | stage0 (Rust) | selfhost | Handling |
|---|---|---|---|
| Record type spelling | inlined anonymous record types in body positions; named alias in signatures | named aliases everywhere | projection strips record alias names/`args` |
| Match block order | parent switch block first (`b0`, `b1`, `b2`, `b3`) | parent block appended after arm blocks (`b1`, `b2`, `b0`, `b3`) | projection orders blocks by numeric id |
| `convert` placement | arm value instructions, then `convert` | `convert` emitted before the none arm expression in the none block | projection moves `convert` markers to end of block |
| Path ids | `p.arm.<global counter>` (e.g. `p.arm.175`) | `p.arm.<global counter>` from the selfhost counter | ignored (producer-chosen) |
| `lifetime_params`, runtime-check ids, conversion-relation ids, value ids | present/producer-chosen | producer-chosen | ignored by projection |
| `source_revision` | `sha256:...` | `selfhost-sb0.1:<module_id>` | ignored by projection |

The projection compared by the suite (`stage0_stage1_projection_equal`) covers record declarations
(fields and normalized types), exports, and per-function name, normalized signature, effects,
visibility and ordered instruction summaries (const type/value, binop/unary op, call target by
display name, field name, record-literal field names, text/int builtin ops, let names).
stage1 vs stage2 TIR is compared byte-for-byte, as are the stage2 and stage3 objects.

Selfhost TIR carries no source spans or span table; `themis-build --tir` builds from it therefore
provide no source-mapped locations (the sidecar files are produced but have no selfhost span
rows). Source maps from source-path builds remain the stage0 path.

## 5. The raised bootstrap recursion budget (declared build setting)

The compiler is a recursive-descent compiler over its own 80,583-byte source module (201 fn/export declarations).
Stage0 lowers that source with `themis-lower --json`. The default `resource_quota` call-depth
budget is 1024 nested frames, which the compiler exceeds when it compiles itself (it fails closed
with a resource-quota panic). For the compiler's own build only, the bootstrap build rewrites the
declared TIR metadata fields:

- `module.metadata.recursion_budget.limit`: 1024 -> **4,000,000**;
- the `condition` text of the `resource_quota` runtime checks: "call depth stays at or below
  4000000 nested frames" (so the record stays truthful).

This happens in the bootstrap runner and `scripts/selfhost-bootstrap.sh` with a small JSON edit
after lowering and before `themis-build --lib --tir`. It is a resource-budget metadata setting
that the backend already honours (`emit_depth_enter` reads it), not a semantic change. Programs
emitted by the selfhost compiler keep the default 1024 budget. Stage1 is therefore built from
stage0-lowered TIR with the budget declared, not directly from source by `themis-build`;
`stage1_lowered.tir.json` and its hash are recorded in `RESULTS.json` (sha256
`5767690e5e1fbe9a7452dfc9fee5a5f662697dbabf5253840924e0a9e8878ff6`, 3,604,596 bytes).

No other build profile setting, compiler flag or env override is used. The C launcher is compiled
with the pinned `/usr/bin/clang -target arm64-apple-macosx14.0.0 -O0`; host runtime archive is
built once from `compiler/crates/host-runtime/src/lib.rs` with `rustc --crate-type staticlib`.

## 6. Recorded results (1 January 2027)

Command:

```text
python3 tests/selfhost/run_selfhost_suite.py
```

Result: **pass, 105 of 105 checks, 0 failed**, at repository revision
`b363053e8f367dd9fef5c0c03f2a838203be0663` on a clean working tree. Recorded artifacts:
[`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json) and
[`tests/selfhost/RESULTS.md`](../../tests/selfhost/RESULTS.md). Every corpus program was compiled
by stage0, stage1 and stage2, each TIR checked with `tir-check --document`, each native executable
built with `themis-build` / `themis-build --tir` and run:

`RESULTS.json` and `RESULTS.md` are deterministic records. Run metadata is limited to the
repository revision and working-tree dirty flag (they identify the tested tree); no
timestamp, elapsed time or absolute host path is stored. Elapsed wall-clock time is
printed to standard output only. The check results, the fixed-point hashes and the
artifact identities are the deterministic evidence, and a repeated run from an identical
clean checkout at the same revision yields byte-identical files.

| Program | Declared exit | stage0 | stage1 | stage2 | stage1 TIR bytes |
|---|---:|---:|---:|---:|---:|
| `examples/hello.themis` | 42 | 42 | 42 | 42 | 2092 |
| `examples/add2.themis` | 42 | 42 | 42 | 42 | 3908 |
| `examples/counter.themis` | 42 | 42 | 42 | 42 | 4292 |
| `tests/selfhost/programs/cond_bool.themis` | 42 | 42 | 42 | 42 | 3429 |
| `tests/selfhost/programs/text_match.themis` | 42 | 42 | 42 | 42 | 5203 |
| `tests/selfhost/programs/text_ops.themis` | 42 | 42 | 42 | 42 | 6036 |
| `tests/selfhost/programs/record_update.themis` | 40 | 40 | 40 | 40 | 7569 |
| `tests/selfhost/programs/recursion.themis` | 120 | 120 | 120 | 120 | 5662 |
| `tests/selfhost/programs/mut_assign.themis` | 42 | 42 | 42 | 42 | 2849 |

Fixed-point artifacts from the same run:

| Artifact | Bytes | sha256 |
|---|---:|---|
| stage0-lowered selfhost source (`stage1_lowered.tir.json`) | 3,604,596 | `5767690e5e1fbe9a7452dfc9fee5a5f662697dbabf5253840924e0a9e8878ff6` |
| stage1 object (`stage1.o`) | -- | `a0061d7e4db711b6720ed5b101e65046fbf4d976108eb8e41fb749561345e403` |
| stage1 TIR for `selfhost/compiler.themis` (`stage1_self_tir`) | 3,754,809 | `2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776` |
| stage2 TIR for `selfhost/compiler.themis` (`stage2_self_tir`) | 3,754,809 | `2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776` |
| stage2 object (`stage2.o`) | -- | `ccb82e02d08318cfa3880a5f662d36fdd59cae2deb3aa99ac404fa29f0d1709a` |
| stage3 object (`stage3.o`) | -- | `ccb82e02d08318cfa3880a5f662d36fdd59cae2deb3aa99ac404fa29f0d1709a` |

`stage1_self_tir == stage2_self_tir` byte-for-byte; `stage2.o == stage3.o` byte-for-byte (the
stage3 object is rebuilt from stage2's TIR by `themis-build --tir`). `tir-check --document` passes
on both self TIR files. The negative program `examples/invalid.themis` exits 1 with
`ERROR: SYN: expected punctuation at 146` and produces no output file.

The independent shell gate `scripts/selfhost-bootstrap.sh [output-dir]` performs the same stage0
-> stage1 -> stage2 -> stage3 build and prints the same equality result without the corpus.

## 7. Declared limitations and reopening conditions

- **Not full self-hosting.** Only SB-0.1 is accepted; the V1 language is much larger. Full
  self-hosting remains post-V1 under DR-ARCH-D11.
- **Compiler self-compile needs a raised recursion budget.** 4,000,000 frames declared in the
  compiler's TIR metadata; the default 1024 fails closed. The selfhost compiler has no loop
  construct, so scanning and emission are recursive.
- **I/O is a C launcher shim.** `selfhost/launcher.c` is the only non-Themis code in the
  compiler path besides the unchanged stage0 backend/runtime; it performs no compilation logic.
  It is built for macOS arm64 only with the pinned clang.
- **No type checker, ownership/borrow checker or effect isolation.** Declared types drive TIR
  emission; malformed input is caught only syntactically by the selfhost compiler, otherwise by
  `tir-check`/the backend.
- **No registered diagnostics.** Errors are `ERROR: <message> at <byte offset>`; they are not
  `themis-diag`/registry diagnostics and have no spans/source files.
- **No source maps/spans in selfhost TIR.** `themis-build --tir` builds from it carry no
  source-mapped locations.
- **Output differs from stage0 TIR in non-semantic details** (record alias spelling, match block
  order, `convert` placement, path ids, `lifetime_params`, `source_revision`, metadata). The
  declared projection in §4 is the equivalence claim; byte equality holds between stage1 and
  stage2 and between stage2 and stage3 objects.
- **Hard-coded metadata defaults** (budgets, caps, evidence text) mirror the current `themis-lower`
  defaults; if those change the selfhost emitter must follow.
- **Subset syntax limits** listed in §3 (allocator named `heap`, record literal field order,
  `themis_main` cannot allocate, single region, Option-only match, `u{HEX}` only in strings).
- **Not an assurance artifact.** No preservation proof, no diverse double-compiling, no change to
  the TCB manifest, GATE-15, or the V1 claims.

Reopening: advancing to a larger subset (enums, Result, capabilities, full diag codes), removing
the C launcher in favour of a declared I/O capability, and eventually full-language self-hosting
each require a new record/gate; this experiment only closes the bounded SB-0.1 bootstrap gate.

## 8. Files

| Path | Role |
|---|---|
| [`selfhost/compiler.themis`](../../selfhost/compiler.themis) | Themis source of the SB-0.1 compiler (`compile_program`). |
| [`selfhost/launcher.c`](../../selfhost/launcher.c) | C I/O shim: source file -> exported `Text` call -> TIR file. |
| [`tests/selfhost/run_selfhost_suite.py`](../../tests/selfhost/run_selfhost_suite.py) | Bootstrap gate and corpus runner; writes `RESULTS.json`/`RESULTS.md`. |
| [`tests/selfhost/programs/`](../../tests/selfhost/programs) | SB-0.1 corpus programs. |
| [`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json), [`RESULTS.md`](../../tests/selfhost/RESULTS.md) | Recorded baseline and exact commands. |
| [`tests/selfhost/README.md`](../../tests/selfhost/README.md) | Suite usage and check list. |
| [`scripts/selfhost-bootstrap.sh`](../../scripts/selfhost-bootstrap.sh) | Standalone stage0->stage1->stage2->stage3 bootstrap and equality gate. |

Related: [DR-ARCH-D11](../decisions/DR-ARCH-D11.md) (V1 host language and staged bootstrap),
[build plan](../plan/build-plan.md) (non-goal: self-hosted compiler in V1),
[`spec/selfhost/themis-selfhost-bootstrap.md`](../../spec/selfhost/themis-selfhost-bootstrap.md)
(normative companion artifact, owned separately; read with this note).
