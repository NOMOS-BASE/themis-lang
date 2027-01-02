# Self-hosted compiler bootstrap (SB-0.1 + R1-R4, R5 post-V1 subset, R6.0-R6.7 checker, S38 Patch A safety re-record; THEMIS-SELFHOST-001 0.8.0 working record)

**Status:** Implemented experiment and bootstrap gate; current companion artifact [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md) version 0.8.0 (R6.7 slice; versions 0.1.0-0.7.0 are history in the spec). This design record keeps the SB-0.1/R1-R4/R5/R6 history below and records the current S38 Patch A clean re-record in section 14. Not a full V1 self-hosted compiler.
**Date:** 2 January 2027
**Companion artifact:** [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md) version 0.8.0 working record (R6.0-R6.7 bounded checker acceptance; 0.4.0 was R1-R4; 0.3.0 was R1-R3; 0.2.0 was R1/R2; 0.1.0 covered the SB-0.1 baseline only).
**Scope:** Themis-authored compiler front end for the declared bootstrap subset SB-0.1 plus
the R1/R2/R3 full-language extensions (R1: Result, enums with payloads, general pattern
matching, Float, general Option, Bytes; R2: field assignment, const evaluation, panic,
effect lists, arena/alloc, let inference, tuple/array constructors; R3: capabilities/grants,
attenuation and lexical revocation, identity conversion relations with propagate/convert_to,
Region/linear/atomic/borrow/slice/fn types, move/borrow, atomic load/store/cas, fn values/
call_indirect, simple scope regions, termination abort), built and checked by the existing
Rust compiler (stage0), with a stage0 -> stage1 -> stage2 -> stage3 fixed point for the
compiler's own source. R1 is recorded in section 9, R2 in section 10 and R3 in section 11;
R1/R2 were published in THEMIS-SELFHOST-001 0.2.0 and R3 is the 0.3.0 working extension.
The full V1 language is not yet self-hosted. The construct-by-construct status is published in
[`docs/design/selfhost-full-language-coverage.md`](selfhost-full-language-coverage.md).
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

> **R1/R2/R3 note.** This section records the SB-0.1 baseline at revision `e4e4882` (105
> checks, 9-program corpus, the artifact hashes then current). It is kept as the recorded
> SB-0.1 baseline history. R1 is recorded in section 9 (at R1 landing the canonical suite was
> 189 checks = 105 SB-0.1 + 83 R1 + 1 gate and the compiler self-TIR was 5,596,306 bytes); R2
> is recorded in section 10; R3 is recorded in section 11 and is the current working record.
> The clean R2 records were at repository revisions
> `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` (canonical suite, 262/262) and
> `eb688c745bc1b2e98f20b610c0fa198e910485c8` (full-language corpus, 156/156); R3 working
> revisions are in section 11 and must be refreshed on the clean-tree re-anchor.

Command:

```text
python3 tests/selfhost/run_selfhost_suite.py
```

Result: **pass, 105 of 105 checks, 0 failed**, at repository revision
`e4e4882fb94f03b4a34de38bf8432ce48c7b6c78` on a clean working tree. Recorded artifacts:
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
| [`tests/selfhost/programs/`](../../tests/selfhost/programs) | SB-0.1 corpus programs (nine-program baseline with `examples/`). |
| [`tests/selfhost/corpus/`](../../tests/selfhost/corpus) | R1/R2/R3/R4 full-language corpus (28 positive, 15 negative) and deterministic full-language runner/results. |
| [`docs/design/selfhost-full-language-coverage.md`](selfhost-full-language-coverage.md) | Published construct-by-construct coverage matrix, staged plan and R1/R2 landing records. |
| [`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json), [`RESULTS.md`](../../tests/selfhost/RESULTS.md) | Recorded baseline and exact commands. |
| [`tests/selfhost/README.md`](../../tests/selfhost/README.md) | Suite usage and check list. |
| [`scripts/selfhost-bootstrap.sh`](../../scripts/selfhost-bootstrap.sh) | Standalone stage0->stage1->stage2->stage3 bootstrap and equality gate. |

Related: [DR-ARCH-D11](../decisions/DR-ARCH-D11.md) (V1 host language and staged bootstrap),
[build plan](../plan/build-plan.md) (non-goal: self-hosted compiler in V1),
[`spec/selfhost/themis-selfhost-bootstrap.md`](../../spec/selfhost/themis-selfhost-bootstrap.md)
(normative companion artifact version 0.3.0, owned separately; read with this note).


## 9. R1 full-language extension (landed 1 January 2027; published in THEMIS-SELFHOST-001 0.2.0)

**Status:** R1 landed and tested; this section is the historical R1 landing record of an
incremental extension of the declared bootstrap subset, not full V1 self-hosting. Commits
`58f0db8` (compiler, corpus, R1 runner, coverage matrix), `697d945` (R1 runner JSON fix) and
`12cd5c0` (R1 design/spec/README and canonical R1 integration). At R1 landing (historical) the
tracked records were generated at revision `22e55cbcec079bb6d6bd910e8238a091a8652ee4`
(canonical suite, 189/189) and `e2fbb2136a12e33b59c5099ab42aa2b86fc931ac` (R1 gate, 83/83);
the clean R2 records in section 10 (`8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` canonical, `eb688c745bc1b2e98f20b610c0fa198e910485c8`
corpus, both `working_tree_dirty: false`) supersede them. The full construct inventory and
every remaining gap are tracked in the selfhost full-language coverage matrix published in
[`docs/design/selfhost-full-language-coverage.md`](selfhost-full-language-coverage.md) (see
section 10 for the R2 record and the current matrix).

### 9.1 What R1 adds to the self-hosted front end

- **Types**: `Float` (`f64`), `Bytes`, `Result<O, E>`, general `Option<T>` (any element code,
  including `Bytes`, records and nested option/result), named enums in addition to named records.
  Array and tuple type syntax/type JSON is accepted, but there is no array/tuple expression
  constructor or element access in R1 (declared partial).
- **Enums**: `enum NAME { v1, v2(T1, T2), ... }` declarations (`symbol_id <module>/enum#N`),
  payload and zero-payload variant constructors, `variant` TIR instructions, and
  `variant_payload` binders in patterns. Enums and their variant tables are collected by the
  pre-scan so later functions can use them; declarations must still precede signatures that
  use them (forward type declarations are R4).
- **Result / Option constructors**: `ok(e)`, `err(e)`, `some(e)`, `none`, driven by the
  expected type; TIR `ok`/`err`/`some`/`none` instructions (the `none` constructor carries no
  value field).
- **General pattern matching**: wildcard `_`; identifier catch-all (binds the scrutinee);
  integer and boolean literals; string literal patterns (TIR only: the native backend rejects
  text switch arms, so R1 does not run-test them); enum variants with payload binders and `_`
  wildcards; record patterns with ident/wildcard fields (`scrutinee_field`); `ok`/`err`;
  `some`/`none` (`payload`, `variant_payload`, `convert` failure-path nodes, conversion
  relations and failure-path records). The exact Option `some(ident) ... none ...` shape keeps
  the SB-0.1 emitter path; all other Option shapes and all other scrutinee types use the
  general emitter. Nested patterns, literal subpatterns, nested record patterns and tuple
  patterns are not in R1.
- **Float**: decimal literals `d.d` (no exponent or underscore separator in R1), f64
  `add/sub/mul/div/rem`, and f64 comparisons; f64 const values are JSON strings as in stage0.
  Overflow runtime checks remain only for i64 `add/sub/mul`.
- **Bytes**: `Bytes` type; `bytes_from_text`, `text_from_bytes`, `bytes_len`, `bytes_get`,
  `bytes_slice`, `bytes_concat`; `eq`/`ne` on bytes emit `bytes_eq`. Bytes programs need an
  allocator, so they are library modules tested with a generated C driver that calls the export
  with heap handle 0 (the same I/O-only driver pattern as the compiler launcher).
- **Match block ordering**: the old emitter prepended the parent block before previously
  completed blocks in a region (wrong for two matches in one function); R1 inserts the parent
  block after prior blocks and before its own arm blocks. The general matcher allocates its
  join block before arm blocks, a producer-chosen block-id difference from stage0. R1 programs
  are therefore verified by execution agreement, `tir-check`, and byte-identical stage1/stage2
  TIR; the stage0-vs-stage1 structural projection remains the nine-program SB-0.1 differential
  check only.
- **Canonical TIR**: all R1 emitted TIR is canonical JCS bytes and passes
  `tir-check --document`; type codes are an internal encoding (`opt(T)`, `res(O)(E)`,
  `enum:NAME`, `f64`, `bytes`, `arr(T)(N)`, `tup(T)(U)`), while emitted TIR uses the schema
  types.

### 9.2 R1 corpus and gates

- [`tests/selfhost/corpus/run_full_corpus.py`](../../tests/selfhost/corpus/run_full_corpus.py)
  is the deterministic R1 gate (no timestamps/elapsed in tracked results; elapsed printed to
  stdout). It compiles the R1 corpus through the same stage0 -> stage1 -> stage2 -> stage3
  bootstrap and checks canonical TIR, execution exits, stage1/stage2 byte-identical TIR,
  stage1/stage2 self-TIR equality, stage2/stage3 object identity, and three negative programs.
- **R1 gate result at R1 landing (historical): pass, 83 of 83 checks**, recorded in
  [`tests/selfhost/corpus/RESULTS.json`](../../tests/selfhost/corpus/RESULTS.json) and
  [`tests/selfhost/corpus/RESULTS.md`](../../tests/selfhost/corpus/RESULTS.md).
- **Canonical suite** `python3 tests/selfhost/run_selfhost_suite.py` invokes the corpus runner
  with `--no-write --json` and merges its checks (currently with a `full::` prefix and one
  `full_language_corpus_suite` gate check; the R1 landing used `r1::`/`r1_full_corpus_suite`):
  at R1 landing (historical) **pass, 189 of 189 checks** = 105 SB-0.1 checks + 83 R1 checks +
  1 gate. Its tracked record is [`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json)
  / [`RESULTS.md`](../../tests/selfhost/RESULTS.md); the current clean R2 record is in
  section 10.2.
- **R1 corpus** (expected exits in parentheses): `result_ok_err` (43), `enums` (44),
  `patterns_themis` (35), `patterns_catchall` (42), `float_arith` (42), `option_general` (42)
  as native executables, and `bytes_lib` (42) as a Bytes library with a C driver; negatives
  `bad_enum_syntax`, `bad_pattern_syntax`, `unknown_type` are rejected by stage1
  (`ERROR:` + exit 1, no output) and by the stage0 checker.

### 9.3 Recorded artifact hashes at the R1 working record

| Artifact | Bytes | sha256 |
|---|---:|---|
| stage0-lowered selfhost TIR (`stage1_lowered.tir.json`) | 5,370,744 | `4048a4a337624563d7e56ea068efde0bb7ead6b913857a862d3366890caeb861` |
| stage1 object (`stage1.o`, seed TIR) | -- | `7f41706a09a8df2fc8abd9fbb86e2b3acd6065ce3a920f93a20e19074ab33dba` |
| stage1 TIR for `selfhost/compiler.themis` | 5,596,306 | `9798c614dcc01a996dda70f04a4850c32aeb9e2547f1032a6a6520d30d60718b` |
| stage2 TIR for `selfhost/compiler.themis` | 5,596,306 | `9798c614dcc01a996dda70f04a4850c32aeb9e2547f1032a6a6520d30d60718b` |
| stage2 object (`stage2.o`, from stage1 TIR) | -- | `c68321d2362069ce58ec4dc0521190d3cea782b082bc31778f44e7dbfb35f91c` |
| stage3 object (`stage3.o`, from stage2 TIR) | -- | `c68321d2362069ce58ec4dc0521190d3cea782b082bc31778f44e7dbfb35f91c` |

The hashes differ from the SB-0.1 record because the stage0 seed moved (reverse-postorder TIR
block emission `4b1c0b3`, `tir-lower` capability fix `f6bce6a`) and the selfhost compiler
source grew. Stage1/stage2 self-TIR equality and stage2/stage3 object equality still hold.

### 9.4 What R1 does not do (R2-R5 rows)

Still outside the self-hosted compiler after R1: `const` declarations/evaluation; `let` without
annotation; `panic` expressions/runtime-check records and general expression statements; effect
lists beyond `none`/`memory_mutate`; `arena` and `alloc`; array/tuple expression constructors
and element access; `move`/`borrow`/`linear`/`atomic`/`slice`/`Region`; capabilities, grants,
attenuation, `capability_grant`/`derive`/`revoke` and `entry_grants` metadata;
`propagate`/`convert_to` with declared conversion relations; traits/impls/generics and
monomorphization; `low_level`; `scope`/`task`/`cancel`/`checkpoint`; `dispatch`/`load`/`unload`;
function values and `call_indirect`; `termination`; and all post-V1 syntax (`secret`,
`declassify`, `refine`, dependent arrays/fn, user effects/handlers/perform/resume,
`detached task`, `impl special`). The self-hosted compiler also still has no type checker,
ownership/borrow checker, registered diagnostics (bootstrap `ERROR:` strings only) or source
spans/source maps. **Full V1 self-hosting is not claimed.**

## 10. R2 full-language extension (landed 1 January 2027; published in THEMIS-SELFHOST-001 0.2.0)

**Status:** R2 landed and tested (landing commit `791d00d`; clean tracked records at
repository revisions `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` for the canonical suite and `eb688c745bc1b2e98f20b610c0fa198e910485c8` for
the full-language corpus, both with `working_tree_dirty: false`); it extends the R1 record. It
remains an incremental extension of the declared bootstrap subset, not full V1 self-hosting. The full construct-by-construct matrix, staged plan and
R1/R2 landing records are published in
[`docs/design/selfhost-full-language-coverage.md`](selfhost-full-language-coverage.md).

### 10.1 What R2 adds to the self-hosted front end

- **`const` declarations and bounded evaluation**: `const NAME: type = expr budget N`; evaluator
  for Int/Bool/Text literals, `not`/`and`/`or`, i64 arithmetic/comparisons, text/bool `eq`/`ne`,
  parentheses; emits a `const` declaration (`<module>/const#N`, `value` JSON) and `const_ref`
  expressions. Float const expressions are rejected (stage0 rejects them too).
- **Field assignment (single-level)**: `obj.field = value` for a bound record parameter or
  local; reads the current field, rebuilds the record (`record_literal`), and rebinds the base;
  nested paths are rejected. Stage0 lowers record field assignment as immutable record rebuild
  (`22e55cb`); the selfhost front end supports the single-level form.
- **`let`/`if` inference**: unannotated `let` infers from the expression type; `if` without an
  expected type uses the then-branch type for else/join; uninferable `let` rejects with
  `TYP: cannot infer let type`.
- **Panic and expression statements**: `panic CLASS expr` is an expression/statement with the
  closed class set and emits `panic` TIR plus an `external_condition` runtime check
  (`panic_record`, termination `abort`, program point); general expression statements parse an
  expression with expected type `unit`.
- **Multi-effect lists and coverage**: `effects none` or a comma list of closed V1 effect names;
  coverage reports `effects: present` when effects are declared, `capabilities: present` when a capability is used, and `regions: present` with region/scope regions; `obligations` is `absent` (selfhost has no checker yet; stage0 emits `proven`, a declared difference until R6).
- **Arena and `alloc`**: `arena NAME alloc heap do ... end` emits region `kind: arena`; `alloc
  heap T` emits `alloc` with `allocator: heap`, region name and type. Arena programs are library
  modules linked with a generated C driver.
- **Tuple and array constructors**: tuple type `(T, U)` and literal `(a, b)` emit `tuple`;
  `array T N` and `array(e1, e2, ...)` emit `array_literal` with element type, element ids and
  size; wrong size/type is rejected; no element-read instruction exists in TIR/V1.
- **Self-compile robustness**: `parse_items` batch-parses 16 items per frame and `pre_loop` uses
  256-token batches, keeping stage1's recursive-descent stack bounded for the larger R2 source.

### 10.2 R2 corpus and gates

- [`tests/selfhost/corpus/run_full_corpus.py`](../../tests/selfhost/corpus/run_full_corpus.py)
  is the deterministic full-language (R1 + R2) gate.
- **R2 gate result: pass, 156 checks** (14 positive: 12 native executables + 2 library programs
  with generated C drivers; 8 negatives), clean record at revision
  `eb688c745bc1b2e98f20b610c0fa198e910485c8` with `working_tree_dirty: false`, recorded in
  [`tests/selfhost/corpus/RESULTS.json`](../../tests/selfhost/corpus/RESULTS.json) and
  [`tests/selfhost/corpus/RESULTS.md`](../../tests/selfhost/corpus/RESULTS.md).
- **Canonical suite** `python3 tests/selfhost/run_selfhost_suite.py` invokes the full-language
  runner with `--no-write --json` and merges its checks with a `full::` prefix:
  **pass, 262 of 262 checks** = 105 SB-0.1 checks + 156 corpus checks +
  1 `full_language_corpus_suite` gate; clean record at revision
  `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` with `working_tree_dirty: false`. Its tracked record is
  [`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json) /
  [`RESULTS.md`](../../tests/selfhost/RESULTS.md).
- **R2 corpus additions** (expected exits in parentheses): native executables `field_assign`
  (13), `const_eval` (42), `panic_expr` (42), `effects_clock` (42), `let_infer` (42),
  `tuple_array` (40); arena library `arena_alloc_lib` (42) with a generated C driver; negatives
  `bad_array_size`, `bad_const_type`, `bad_effect`, `bad_field_assign`, `bad_panic_class`,
  rejected by stage1 (`ERROR:` + exit 1, no output) and by the stage0 checker. The R1 corpus
  (`result_ok_err` 43, `enums` 44, `patterns_themis` 35, `patterns_catchall` 42, `float_arith`
  42, `option_general` 42, `bytes_lib` 42 library, negatives `bad_enum_syntax`,
  `bad_pattern_syntax`, `unknown_type`) remains in the same gate.
- **Recorded hashes** (clean R2 records; unchanged by the clean re-anchor): stage0-lowered selfhost
  TIR 6,882,429 bytes sha256 `dfbb1ae7b328330b43f40831fb484e7fc5528beb5d996c34a19a9b647bd79f37`; stage1 object
  `35b31412d0525390ac2653e73c59d8b59311556f6fefb8b0980505a2dd0678be`; stage1 self TIR == stage2 self TIR 7,162,329 bytes sha256
  `9abdb3504be77f1abb0915672d808634d442261eecaa40e9e9088d6d4a11369b`; stage2 object == stage3 object `6bd135c5f60114c8d2ff143d6faa6a5b1c3ceefd99aec939a8a264d71f2451cd`.

### 10.3 What R2 does not do (R3-R5 and R6 rows)

Still outside the self-hosted compiler after R2: `termination abort`; `Region` type and region
parameters; exported `const`; nested field assignment and nested record patterns;
`move`/`borrow`/`linear`/`atomic`/`slice`; capabilities, grants, attenuation,
`capability_grant`/`derive`/`revoke` and `entry_grants` metadata; `propagate`/`convert_to` with
declared conversion relations; traits/impls/generics and monomorphization; `low_level`;
`scope`/`task`/`cancel`/`checkpoint`; `dispatch`/`load`/`unload`; function values and
`call_indirect`; post-V1 syntax. The self-hosted compiler also still has **no type checker, no
ownership/borrow checker, no registered diagnostics (bootstrap `ERROR:` strings only) and no
source spans/source maps**; those are required (R6) before any full V1 self-hosting claim.

## 11. R3 full-language extension (landed 1 January 2027; THEMIS-SELFHOST-001 0.3.0 working record)

**Status:** R3 landed and tested as the next MINOR additive extension (landing commit
`27610f6`). It remains an incremental extension of the declared bootstrap subset, not full
V1 self-hosting.
Construct-by-construct status and declared gaps:
[`docs/design/selfhost-full-language-coverage.md`](selfhost-full-language-coverage.md).

### 11.1 What R3 adds to the self-hosted front end

- **Capabilities, grants, attenuation and revocation**: `capability NAME [class]` and
  exported capability declarations; `grant NAME at boundary B [audit]`; plain/`move`/`grant`/
  `allocator` parameters with `requires` rights on grant parameters; `capability_grant` at
  function entry; `capability_derive` for `attenuate NAME { rights }` with the closed rights
  set; conservative `capability_revoke` only for straight-line, non-composite,
  never-referenced derived handles at `ret` of primitive-returning functions (reviewer fix);
  capability coverage (`capabilities: present`) when relevant.
- **Conversion relations and propagation**: minimal `trait Convert [t]` /
  `impl Convert for TYPE` conversion-relation registration; `propagate` and `convert_to`
  emit conversion instructions with relation id and path id. Identity relations execute
  natively; non-identity relations emit TIR but the LLVM backend rejects them
  (`LLVM-E-CONVERT-UNSUPPORTED`).
- **Types and operations**: `Region`, `slice T`, `linear T`, `atomic T`, `borrow r [mut] T`,
  `capability NAME`, and `fn (T, ...) -> R` type codes/JSON; `[region r]` function lifetime
  parameters; `move` and `borrow r [mut]` expressions; `atomic(expr)` and `load`/`store`/`cas`
  with `seq`/`relaxed` tier and place expressions; fn identifiers as `fn_ref` values and
  fn-typed parameter calls as `call_indirect`.
- **Scope and termination**: simple `scope NAME do ... end` regions (`fail_fast`, 1 ms
  timeout) with `scope_name` on the first block; module header `termination abort` (and
  parse/emit of `termination unwind`, TIR-only because the native backend rejects unwind).
- **R3 corpus**: seven native positives (`capability_grant`, `conversion_identity`,
  `move_borrow_linear`, `atomic_ops`, `fn_values`, `scope_region`, `termination_clause`;
  expected exit 42) and five negatives (`bad_capability_right`, `bad_conversion_missing`,
  `bad_attenuate_unbound`, `bad_atomic_place`, `bad_task_scope`), rejected by stage1
  (`ERROR:` + exit 1, no output) and by the stage0 checker. R4 reviewer fixes correct the two
  negatives to exercise intended semantics and record honest partials: exported `probe`
  functions in `capability_grant`/`capability_audit` are not invoked by their executables
  (runtime grant is exercised by `capability_runtime_lib`), `termination_clause` does not
  take an abort path at runtime, conversion uses selfhost-only relation ids/omits Convert
  declarations (no stage0 TIR parity claim), and cap linearity is an R6 gap.

### 11.2 R3 corpus and gates

- **Full-language gate**: `python3 tests/selfhost/corpus/run_full_corpus.py` -> pass,
  **229 checks** = 21 positive (19 native + 2 libraries) + 13 negatives.
  Recorded in [`tests/selfhost/corpus/RESULTS.json`](../../tests/selfhost/corpus/RESULTS.json)
  and [`tests/selfhost/corpus/RESULTS.md`](../../tests/selfhost/corpus/RESULTS.md) at
  revision `a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3` (dirty working tree; clean-tree re-anchor pending).
- **Canonical suite**: `python3 tests/selfhost/run_selfhost_suite.py` -> pass,
  **335 of 335 checks** = 105 SB-0.1 + 229 corpus + 1 gate; recorded
  in [`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json) and
  [`RESULTS.md`](../../tests/selfhost/RESULTS.md) at revision `a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3`.
- **Recorded hashes** at the R3 working record: stage0-lowered selfhost TIR
  11,326,508 bytes sha256 `8399d3b2c6db0c3897c837370d5eb8659c41656f216ddc2da8dbd810d5e91903`; stage1 object
  `c9866bc657260647cb5083bdd93de2ba88474b0f4edea7654a0f4aad189ba31e`; stage1 self TIR == stage2 self TIR 11,715,822 bytes sha256
  `d1500f84ac3f1603d06f2ccb086b83b78a1e4bada7f693576e8c30e4cc4d8d69`; stage2 object == stage3 object `cf408265a1bd37f79923bd7d163ba6384f7ebc40e59873e7bb88da1490cea634`.

### 11.3 What R3 does not do (R4-R6 rows)

Still outside the self-hosted compiler after R3: scope `task` regions, cancel tokens, `join`
and `checkpoint`; non-identity conversion execution; general traits/impls/generics and
monomorphization; capability `entry_grants` metadata, `audit` emission, general capability
linearity/scope-escape checks; `Region` values and escape checks; slice operations;
selfhost ownership/borrow/linearity checks; `export const`; `low_level`; `dispatch`/`load`/
`unload`; post-V1 syntax; and the R6 tier: selfhost type/borrow checker, registered
diagnostics, source spans/source maps. Full V1 self-hosting is not claimed.

## 12. Bounded R4 extension (working record for THEMIS-SELFHOST-001 0.4.0)

**Status:** Bounded R4 working record (landing commit `14f47db`); not a release and not full V1 self-hosting. R4 lands
`export version 1 const`, `low_level do ... end` blocks/module flags, `dispatch name(args)`
with exported-target validation, and `load`/`unload` `unsupported_construct` TIR markers
(TIR-checked only). The concrete R4/R5/R6 plan, feasibility split between selfhost and
stage0 Rust changes, and estimates are in
[`docs/design/selfhost-full-language-coverage.md`](selfhost-full-language-coverage.md)
section 12.2. R4 also folds in reviewer fixes: conservative capability revoke (no revoke for composite
returns, branch/scope-derived, moved/forwarded/accessed handles; `composite_ret` and
`branch_derive` corpus), grant `audit:true`/declared-boundary propagation into grant decl and
`capability_grant` (`capability_audit`, `edge`, audited `process_control`), exported
capability runtime grant (`capability_runtime_lib` library + C driver `probe` 42), coverage
`obligations` emitted `absent` until a real checker, and corrected `bad_task_scope`/
`bad_atomic_place`. R4 adds seven positives and two negatives (corpus totals: 28 positive =
25 native + 3 libraries; 15 negatives). The working gate records are **296
checks** (corpus) and **402 of 402 checks** (canonical) at revisions
`38e320a20966902328220ef684ae89fc3dff1779` and `7dcabe65c598a112e613fceb27febfe2c43d463b` (dirty tree; clean-tree re-anchor pending). General traits/impls/generics, forward refs, nested patterns, scope tasks/cancel,
native load/unload and R6 checks/diagnostics/spans remain open.

## 13. R5 post-V1 subset and R6.0-R6.2 checker (working record for THEMIS-SELFHOST-001 0.5.0)

**Status:** Working record; not a release and not full V1 self-hosting or a full checker.
R5 accepts `secret`/`declassify`/`refine` (erased to the underlying TIR type; `post_v1_ifc_refinement`
exits 42) and honestly rejects user effects/handlers, dependent fn/arrays, detached task and
`impl special` (four `negative_postv1` fixtures; stage0 `themis-lower` rejects). R6.0-R6.2 adds
a separate `check_program` entry and `--json --check` launcher mode in `selfhost/compiler.themis`
(span-carrying registered diagnostic JSON, schema 1.2, env-prefixed declaration/type tables,
type/mutability/record/array/enum/tuple/pattern checks, effect-set/capability/propagation/
conversion checks). R6.2 adds capability/linear parameter leak and corrected CAP-RIGHT-ABSENT
scanning; R6.3 adds move/use-after-move, move-of-borrowed, mutable/shared borrow alias and
dangling-local-reference checks; R6.4 adds sibling-task access/data-race analysis; R6.5
propagation/conversion cases remain covered. The 40-case typecheck acceptance runner now
passes **40 of 40** (all 6 positives; 34/34 negatives) on stage1 and the stage2 fixed-point
compiler. This is acceptance-corpus coverage, not a full checker claim: R6.6
traits/impls/generics/coherence, full diagnostics parity and TIR spans/source maps remain
open. Reviewer R4 fixes (scope_name injection,
real runtime grant metadata init/class assertion, low_level isolation, corrected negatives,
forward dispatch export prescan, executable composite/branch cases, TIR-only revoke/load-unload
fixtures, conservative revoke/coverage wording) are recorded in the public matrix section 11A.
R5/R6 working gate: 340 corpus checks and 447 canonical checks at
revisions `86cbf8cf7f1a97929b8c59ee1e0d133205a09f12`/`c2818d63fd896131c14b44b5a0bb612e51291602` (dirty tree; refresh at freeze). Full V1
self-hosting is not claimed.

**Memory architecture and hard guards (Plan A):** the compiler no longer builds the full TIR
`Text` in memory. The host runtime provides file-backed buffered output sinks
(`themis_rt_output_open_path`/`themis_rt_output_append`/`themis_rt_output_close`, 64 KiB
buffer), bound only to `selfhost.compiler`; the bootstrap launcher opens four temporary
section files (head+conversion_relations, declarations+export_table, functions+module
fields, runtime_checks+tail), passes opaque handles to
`compile_program(source, heap, out_rel, out_decl, out_func, out_checks)`, flushes/closes
them, concatenates the sections in canonical sorted-key order and renames the result
atomically on success (temporary files are discarded on error). Functions, runtime checks,
declarations and conversion relations are streamed; exports, per-function blocks/
instructions and lookup tables stay bounded. Internal `u{22}` quotes make `q()` an
identity, removing whole-fragment sentinel conversion. Resource flags `--jobs N|auto` and
`--memory-limit SIZE|auto` map to `THEMIS_RESOURCE_JOBS` and
`THEMIS_RESOURCE_MEMORY_LIMIT_BYTES`; with no flags the runtime default policy is
jobs = min(usable cores, floor(0.85 * total online cores)) and memory = min(available,
floor(0.85 * total RAM)). The launcher mirrors the effective memory limit in its local
watchdog (or 85% of total RAM when only the runtime policy is known); default wall time is
600 s. Linux sets `RLIMIT_AS` plus the watchdog; macOS rejects finite `RLIMIT_AS`/
`RLIMIT_RSS` with `EINVAL` and uses a 20 ms `RUSAGE_SELF` watchdog (exit 125; SIGALRM exit
124). `THEMIS_SELFHOST_MEMORY_LIMIT_MB` (0 disables only the local watchdog),
`THEMIS_SELFHOST_TIMEOUT_SEC`, `THEMIS_SELFHOST_REPORT=1` and
`THEMIS_SELFHOST_ALLOC_STATS=1` remain diagnostic/override hooks. The runtime allocation
ledger is indexed by allocator so arena destroy is linear rather than scanning every live
record. Runner stage1/stage2/stage3 builds pass `--host-bindings`; gates were run with
`--memory-limit 3072 --jobs 2`. Measured: stage1 self-compile 1.75-2.04 GB peak RSS in
12-14 s (down from ~27 GB+swap before the streaming fix); stage2 self-compile ~2.04 GB /
12.6 s; stage1==stage2 TIR sha256 `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d` (22,917,571 bytes); stage2==stage3 object
sha256 `d78e17175dbe7a998b4875e5f7ad997af25f76c896e1011f919c5e59fcf050a6`; stage1 lowered TIR `232e51b13691d26ab54a168d68189fda536e1712395c23674ce6d781483d465d` (22,259,585 bytes); stage1 object `5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169`.
Option A: `selfhost/compiler.themis` is generated from `selfhost/src/_template.themis` +
six fragments listed in `selfhost/src/ORDER.txt` by `scripts/build_selfhost.py`; both
runners run `--check` (aggregate sha256 `12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`, 321,855 bytes).

Historical R6.0-R6.2 working re-measure (with the allocator-indexed resource ledger, `--memory-limit 3072 --jobs 2`, TIR sha256 `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d`): stage1 **2,034,991,104 bytes peak RSS / 12.778 s**; stage2 **2,035,040,256 bytes / 12.602 s**. This is superseded for the current tree by the S38 record in section 14. The Option A aggregate is regenerated from `selfhost/src/`; real modules and a self-contained backend plan are tracked in [the self-contained backend plan](selfhost-self-contained-backend-plan.md).

**Workspace bridge (stage-5 preparation, historical R6-era record; current S38 workspace record in section 14):** `tests/selfhost/run_workspace_suite.py`
runs stage0 `themis-build --workspace tests/selfhost/workspace --check
--emit-merged-source`, then stage1/stage2 compile the canonical linked single module.
Recorded: 16/16 checks at revision `591122a57a1b05c60284db15740dae198009ebae` (dirty
tree), 999 bytes merged source, stage1==stage2 TIR sha256
`1931b3ddff92484e71846b1053e6d6be096c23c3e19944fdc6f140eca994e796` (9,238 bytes), exit 42.
This is a bridge, not selfhost import syntax support; stage0 remains the resolver.

## 14. S38 Patch A checker-safety fix and current clean re-record (THEMIS-SELFHOST-001 0.8.0 working record, 2 January 2027)

**Patch A (S38, commit `8536f7a4`).** The rich `check_program` front end
(`selfhost/src/50_checker.themis`, 113,621 B, sha256 `80c96fab...`; aggregate
regenerated by `scripts/build_selfhost.py` to 406,185 B / 6,257 lines / 860
declarations, sha256
`c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679`) now
terminates on malformed input instead of recursing: `ck_stmts` progress guard
(`SYN-UNEXPECTED-TOKEN` + advance 1 on no progress), `ck_string` unterminated
string -> `SYN-UNTERMINATED-STRING` + advance past the line (no rewind),
`ck_atom` unknown token -> `SYN-DISALLOWED-TOKEN` (`@`) or `SYN-EXPECTED-EXPR`
+ advance 1, and `ck_let` missing `=` -> `SYN-EXPECTED-TOKEN`. `check` on
`examples/invalid.themis` returns clean JSON `ok:false` with
`SYN-EXPECTED-TOKEN`; `tests/selfcontained/option_a/neg_string_unterminated.themis`
with `SYN-UNTERMINATED-STRING`; generated `ret @` with `SYN-DISALLOWED-TOKEN`;
`ret =` gives `SYN-EXPECTED-EXPR` (exit 0, no SIGSEGV, no temp files). The S37
crash root cause was infinite `ck_stmts` recursion on the 8 MiB stack, not a
codegen bug. `compile_program` is unchanged (`ERROR: SYN`, exit 1, no output)
and valid-module TIR is unchanged (all nine SB-0.1 TIR outputs and the
340-check corpus TIR are byte-identical to the pre-Patch-A outputs). The
separate S38 Option A fix sets `LC_MAIN.stacksize = 128 MiB` for the rich
out+wide target and raises the wrapper stream copy buffer; it is recorded in
`tests/selfcontained-audit/RESULTS.md` and `selfhost/selfcontained/OPTION-A.md`
and is not a `selfhost/launcher.c` change (`selfhost/launcher.c` keeps its
128 MiB worker stack from R6.7).

**Current clean records (measured at the current tree).** All three suites
were run serially with `--memory-limit 3072 --jobs 2` and a memory preflight;
swap did not grow and no child was killed by a signal.

| Record | Result | Tested revision | `RESULTS` commit | Measured run |
|---|---|---|---|---|
| canonical suite (`tests/selfhost/RESULTS.*`) | **447/447** | `8536f7a4a8938e895f3e9001cb9989f61b985b7b` (clean) | `27b7f361` | 358.54 s; stage1 self-compile peak RSS 1,913,847,808 B / 29.627 s; runner max RSS 2,477,031,424 B; preflight free 62%, swap 1,414.06 MB, load1 2.71 |
| full-language corpus (`tests/selfhost/corpus/RESULTS.*`) | **340/340** | `3fe125aad4cbd4e00e85a6f23886b7925b0afe6d` (clean) | `0afbae6f` | 197.66 s; stage1 self-compile peak RSS 2,477,080,576 B / 28.728 s; runner max RSS 2,477,096,960 B; preflight free 57%, swap 1,390.06 MB, load1 3.14 |
| workspace bridge (`tests/selfhost/workspace/RESULTS.*`) | **16/16** | `400394e4f70f82c59fadaff389039630ec464a55` (clean) | `c06713de` | 77.25 s; max RSS 2,475,425,792 B; preflight free 59%, swap 1,390.06 MB, load1 3.51; merged source 999 B; workspace TIR unchanged 9,238 B sha256 `1931b3dd...` |
| typecheck corpus, stage0 oracle (`tests/selfhost/typecheck-corpus/RESULTS.*`) | **81/81** | clean tree after `c06713de` | unchanged (byte-identical) | 2.82 s; max RSS 60,473,344 B |
| typecheck corpus, selfhost stage1/stage2 (`RESULTS-selfhost.*`) | **81/81** on each | stage1 at clean `c06713de`, stage2 at clean `3fe125aa`; source `8536f7a4` | `3fe125aa` | stage1 2.36 s / max RSS 60,342,272 B; stage2 2.40 s / max RSS 60,522,496 B; stage1 binary sha256 `7c512a9c...`, stage2 `a58cb30b...` |

Current fixed-point artifacts: stage1 lowered TIR `7989b7989d6f858f0cb605a1e79b28a9d0d553de52bafad069f845719c296b41`
(25,692,732 bytes); stage1 object `dda1c8a7f7e856f7c4859c2d2b8935ad37b142a1ef74fa9572eca7290d62dbdf`;
stage1==stage2 self TIR
`524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f` (26,433,726
bytes; `tir-check` digest
`227ced8d3a6f392ac9a7dff58f489dfebbaea57e3415b47cf8bf3d075121063d`);
stage2==stage3 object
`437bbb179380908f2791bdc435b0c956f98e229c1a7dcf5e444de34beffe7877` (15,058,168
bytes); self-compile span sidecar 860 rows, 149,416 bytes sha256
`d0d68caf35a0f3ffc2ecf69093ece1d619970bc47cb4920fa8025e7343cb6453`
(stage1==stage2 byte-identical; validated by `check_span_sidecar.py` on both
stage1 and stage2 TIR/source with `ok: true`, 860 rows).

**History note.** The pre-Patch-A R6.7 published values (aggregate
`145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`, 404,716
bytes; TIR `aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2`,
26,397,790 bytes; object
`581d83e0719f5a0058998e9ff9d69d6c730c111ddd2957a8374f27e0f9432e1f`, 15,025,832
bytes; lowered TIR
`7af9345881335be0864597cc256a8c9ebe0c5366d9eb8f76abf2a7a032c1581c`, 25,657,894
bytes; stage1 object
`1991c50d32a91fded2cfb414e36836b8b0e646eb4a6b3a93c5e263510b0efb1d`; sidecar
`e356442d9fb465a5e2b12832179eae14264d6ce1cb1568bd86c5ade0d008e81c`; clean 0.7.0
records canonical `9830f5c`/`RESULTS` `6c64aa8`, corpus
`1daf7a2`/`RESULTS` `20decc6`, workspace `6c64aa8`/`RESULTS` `1daf7a2`) remain
history: that TIR reproduces only the old 404,716-byte source, not the current
S38 source. Audit, closure and release records that capture pre-Patch-A
evidence are historical and are not rewritten.
