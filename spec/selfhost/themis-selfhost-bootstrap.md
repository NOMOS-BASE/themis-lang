# Themis Self-Hosted Compiler Bootstrap, version 0.8.0

## Companion artifact: the SB-0.1 subset compiler plus the R1/R2/R3 full-language extension written in Themis, the stage0/stage1/stage2/stage3 bootstrap protocol, fixed-point checks, launcher boundary and declared limits

**Document ID:** THEMIS-SELFHOST-001  
**Version:** 0.8.0  
**Status:** Normative companion artifact; additive post-V1 bounded self-hosted bootstrap path; the V1 non-self-hosted compiler is unchanged  
**Date:** 2 January 2027  
**Authority:** Themis-authored SB-0.1 subset compiler bootstrap path and additive R1-R4 full-language front-end extension, R5 post-V1 IFC/refinement subset and R6.0-R6.7 bounded checker acceptance (81/81 corpus; sections 8.4-8.6; 0.6.0 history in section 8.4, 0.7.0 continuation history in section 8.5, and 0.8.0 R6.7 publication in section 8.6): declared SB-0.1 fragment, R1-R4 extension (section 8.2-8.3), R5 post-V1 subset and R6 checker (sections 8.4-8.6), stage0/stage1/stage2/stage3 build protocol, fixed-point and differential checks, launcher I/O boundary, bootstrap recursion budget, limits and non-goals for [THEMIS-ARCH-LANG-001 section 6.1](../architecture/themis-architecture-spec.md)  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 section 6.1](../architecture/themis-architecture-spec.md)) bootstrap backend post-V1 track  
**Companion artifacts:** [THEMIS-ARCH-LANG-001](../architecture/themis-architecture-spec.md) (bootstrap backend and TIR), [THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md) (source language), [THEMIS-GRAMMAR-001 v1.3](../grammar/themis-grammar-v1.md) (source syntax), [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) (TIR schema and canonical form 0.0.9), [THEMIS-ABI-001](../abi/themis-abi-arm64.md) (fat `Text` value, default heap handle and host runtime symbols)  
**Decision records:** [DR-IDX-D34](../../docs/decisions/DR-IDX-D34.md) (post-V1 expansion scope), [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) (V1 compiler host and non-self-hosted V1 compiler)  
**Design record:** [`docs/design/selfhost-bootstrap.md`](../../docs/design/selfhost-bootstrap.md); coverage matrix [`docs/design/selfhost-full-language-coverage.md`](../../docs/design/selfhost-full-language-coverage.md)  
**Implementation:** [`selfhost/compiler.themis`](../../selfhost/compiler.themis), [`selfhost/launcher.c`](../../selfhost/launcher.c), [`scripts/selfhost-bootstrap.sh`](../../scripts/selfhost-bootstrap.sh)  
**Conformance evidence:** [`tests/selfhost/run_selfhost_suite.py`](../../tests/selfhost/run_selfhost_suite.py), [`tests/selfhost/RESULTS.md`](../../tests/selfhost/RESULTS.md), [`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json), [`tests/selfhost/README.md`](../../tests/selfhost/README.md)

## 0. Authority and scope

This document is the versioned normative companion artifact for the bounded
self-hosted compiler bootstrap path of the post-V1 expansion. Version 0.3.0
records the declared bootstrap subset SB-0.1 (sections 1-7 retain the SB-0.1
baseline specification published in 0.1.0) together with the additive
R1/R2/R3 full-language front-end extensions published in section 8: R1 (Result,
enums with payloads, general pattern matching, Float, general Option, Bytes),
R2 (const declarations and bounded evaluation, single-level record field
assignment, let/if inference, panic and runtime-check records, general
expression statements, multi-effect lists, arena/alloc, tuple/array
constructors), and R3 (capabilities/grants, grant parameters, capability
attenuation and lexical revocation, identity conversion relations with
propagate/convert_to, Region/linear/atomic/borrow/slice/fn/capability types,
move/borrow, atomic load/store/cas, function values with fn_ref/call_indirect,
simple scope regions, and the module termination clause), and R4 (bounded: export const,
`low_level` blocks/flags, `dispatch`, and `load`/`unload` TIR markers). Version 0.4.0 is a
MINOR additive extension: it adds front-end coverage and evidence without
changing the stage0/stage1/stage2/stage3 protocol, the launcher boundary, the
bootstrap recursion budget or any V1 decision. Version 0.5.0 adds the R5 post-V1
IFC/refinement subset and the R6.0-R6.5 bounded selfhost checker under the earlier
40-case acceptance corpus. Version 0.6.0 added the bounded R6.6 traits/impls/coherence
and generic-inference slice and published the clean R6.6 evidence (registered
diagnostics with spans; 59/59 bounded acceptance corpus on stage1 and stage2; canonical
447/447, full-language corpus 340/340 and workspace bridge 16/16 clean records).
Version 0.7.0 published the R6.6 continuation slice (section 8.5): multi-module bundle
mode with `COH-ORPHAN` and cross-module overlap/signature checks, trait/impl method-body
checks, generic nominal records/enums and type arguments, and the structural
field-unification fix; the bounded corpus is 81/81 (16 positive, 65 negative; 37 distinct
codes; 7 multi-module; 5 built+ran, 11 check-only) on stage0 and selfhost stage1/stage2.
Version 0.8.0 publishes the R6.7 slice (section 8.6): stage0-shaped diagnostic fields and
exact parity for 19 marked fixtures covering 10 codes plus 5 multi-module span parities,
`// @themis-file` per-file span mapping, and the selfhost `--span-table PATH` TIR
function-span sidecar (`themis.selfhost_span_table.v1`; 860 rows for the compiler
source, stage1==stage2, validated by `check_span_sidecar.py`); typecheck corpus
**81/81**, canonical **447/447** and full-language corpus **340/340** remain green.
S38 Patch A (`8536f7a4`) is a checker-safety fix recorded within version 0.8.0 (no
version bump): rich `check_program` now terminates on malformed input with clean SYN
diagnostics (`examples/invalid.themis` -> `SYN-EXPECTED-TOKEN`,
`neg_string_unterminated.themis` -> `SYN-UNTERMINATED-STRING`, `ret @` ->
`SYN-DISALLOWED-TOKEN`, `ret =` -> `SYN-EXPECTED-EXPR`; JSON exit 0, no SIGSEGV)
instead of recursing; `compile_program` (`ERROR: SYN`, exit 1) and valid-module TIR
are unchanged. The aggregate is now 406,185 bytes / 6,257 lines / 860 declarations
sha256 `c2f1f595...`. Current clean records: canonical 447/447 at `8536f7a4`
(`RESULTS` `27b7f361`), full-language corpus 340/340 at `3fe125aa` (`RESULTS`
`0afbae6f`), workspace 16/16 at `400394e4` (`RESULTS` `c06713de`) and typecheck
81/81 on stage0/stage1/stage2; current fixed point TIR `52484409...` (26,433,726
bytes), object `437bbb17...` (15,058,168 bytes), sidecar `d0d68caf...` (149,416
bytes, 860 rows). The pre-Patch-A 0.8.0 measurements (aggregate `145363b0...`,
404,716 bytes; TIR `aea6d736...`, 26,397,790 bytes; object `581d83e0...`,
15,025,832 bytes; sidecar `e356442d...`) remain the published R6.7 history and
reproduce only the old source.
Full V1 self-hosting, a full borrow/lifetime/effect/coherence checker, full
diagnostic-text/exact-span parity for the remaining cases, and complete source maps
remain outside this version (section 8 declared gaps). The plain-language
design record is [`docs/design/selfhost-bootstrap.md`](../../docs/design/selfhost-bootstrap.md)
and the construct-by-construct status is
[`docs/design/selfhost-full-language-coverage.md`](../../docs/design/selfhost-full-language-coverage.md).

It does not change the V1 compiler host or architecture. Under
[DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) and
[THEMIS-ARCH-LANG-001 section 6.1](../architecture/themis-architecture-spec.md),
the V1 compiler is hosted in Rust, is non-self-hosted, and remains the compiler
for the V1 language. [THEMIS-ARCH-LANG-001 section
6.1](../architecture/themis-architecture-spec.md) describes self-hosting as a
staged post-V1 step (stage0 seed to stage1, stage2 and stage3 with a same-result
comparison, and diverse double-compiling as a periodic audit). This artifact
implements a bounded post-V1 bootstrap path for the declared SB-0.1 subset and
the additive R1/R2/R3 extensions: it delivers stage0/stage1/stage2 with a stage3
object-identity check on the declared corpus. It does not claim full
self-hosting of the V1 language,
diagnostics, verifier, backend or standard library, and it does not implement
diverse double-compiling.

### 0.1 What is self-hosted and what remains

| Component | Language / implementation | Role in this bootstrap |
|---|---|---|
| `selfhost/compiler.themis` | Themis source (SB-0.1 subset plus R1/R2/R3 front-end extension) | Themis-authored compiler: module-header and item parsing, record/function signature pre-scan, expression/statement parsing, TIR emission and bootstrap diagnostics for SB-0.1 plus the R1/R2/R3 extensions of section 8. Exports `compile_program(Text, Allocator) -> Text`. |
| `selfhost/launcher.c` | C I/O shim | Only file I/O and process exit around `compile_program`: reads the source file, calls the exported function, writes the returned `Text` to the output path or prints a compiler diagnostic. It performs no lexing, parsing, checking or code generation. |
| `themis-lower`, `themis-build`, `tir-check` | Rust stage0 toolchain (existing release binaries) | Trusted seed: lower source to TIR (stage0), build objects/executables from TIR, and validate canonical TIR (`tir-check --document`). |
| `compiler/crates/host-runtime/src/lib.rs` | Rust host runtime | Built as a static library and linked into the launcher; supplies host runtime symbols used by generated code. Not self-hosted. |
| Clang / macOS toolchain | C compiler and linker | Links `launcher.c`, the generated object and the host runtime archive for ARM64 macOS. Not self-hosted. |
| V1 compiler, verifier, diagnostics registry, TIR validator, LLVM backend, standard library | Rust and other existing components | Unchanged. Not self-hosted by this artifact. |

The fixed point is a fixed point of the Themis-authored compiler at TIR level on
the declared corpus and on the compiler's own source. The trusted seed remains
the Rust toolchain; the host runtime and backend remain Rust/toolchain
components.

### 0.2 Declared non-goals

- Full self-hosting of the V1 language, V1 diagnostics, verifier, standard
  library, backend or host runtime; a stage3 full compiler binary; diverse
  double-compiling; or replacing the V1 Rust compiler.
- Bootstrapping any post-V1 language extension (IFC, refinement/dependent types,
  user effects, handlers, specialization, detached tasks) or any language
  construct outside the declared SB-0.1 subset plus the additive R1/R2/R3
  extensions of section 8.
- Any change to V1 decisions, V1 gates, V1 supported subset, TIR schema, ABI or
  diagnostics registry. The bootstrap writes only TIR documents and object/
  executable files under a temporary directory; the V1 release artifacts and
  gates are unchanged.
- Any claim that the self-hosted compiler is a full type checker or verifier, or that
  the fixed-point observation is a proof of compiler correctness.

If this artifact and an owning specification differ, the owning specification
wins. The source language is owned by THEMIS-LANG-LDS-001, source syntax by
THEMIS-GRAMMAR-001, TIR by THEMIS-TIR-SCHEMA-001, and the ABI and host runtime
symbols by THEMIS-ABI-001.

## 1. The declared SB-0.1 bootstrap subset

Section 1 defines the declared SB-0.1 bootstrap subset as published in version
0.1.0. Versions 0.2.0 and 0.3.0 retain this SB-0.1 baseline and add the R1/R2/R3
extensions published in section 8. SB-0.1 is the language fragment accepted by
`selfhost/compiler.themis` in the baseline; it is a declared subset of the
Themis source language and grammar. Source outside SB-0.1 plus the section 8
extension is rejected with a bootstrap diagnostic and no output TIR
(section 1.6). Where this section says "SB-0.1", it describes the baseline
fragment; the section 8 extensions are additive and do not remove SB-0.1
behaviour.

### 1.1 Module and items

| Form | SB-0.1 syntax | Notes |
|---|---|---|
| Module | `module NAME id "MODULE_ID" generation 1 aliasing tree_borrows do ... end` | One module per file; no imports. `generation 1` and `aliasing tree_borrows` are required by SB-0.1, and the emitted TIR uses `generation_id: 1` and `aliasing: tree_borrows`. |
| Record declaration | `record NAME { field: Type, ... }` | Non-generic record with comma-separated named fields, in declaration order. Records must be declared before use; record literals must list fields in declaration order (the emitter writes them in source order). Records are collected by the pre-scan so function signatures can name them. |
| Function | `fn NAME (params) -> Type effects (none\|memory_mutate) do stmts end` | Top-level function; may be recursive and mutually recursive. |
| Export | `export version 1 fn NAME (...) -> Type effects ... do ... end` | Only export version 1 is accepted; the function is also added to the export table. |

No other module item is accepted. In particular there are no `enum`, `trait`,
`impl`, `capability`, `grant`, `const`, user `effect`, `low_level`, nested
module or post-V1 item forms in SB-0.1. The pre-scan collects record fields and
function signatures before emission, so a function may call a function declared
later (including mutual recursion).

### 1.2 Functions, parameters and types

- A parameter is `NAME: Type`, optionally prefixed by the allocator modifier:
  `allocator NAME: Allocator`. No other parameter modifier (`move`, `borrow`,
  `region`, `grant`, `cancel`) is part of SB-0.1. The declared subset requires an
  allocator parameter to be named `heap`; a region is written
  `region <rb> alloc heap do ... end`, where any region name `<rb>` is accepted
  and the allocation uses the `heap` allocator handle passed in by the caller
  (`0` is the default heap).
- Types in SB-0.1 are: `Int`, `Bool`, `Text`, `Unit`, `Allocator`,
  `Option<Int>`, `Option<Text>`, and declared record names (including nested
  records). Integer literals are unsigned decimal digits; write `0 sub 5` for a
  negative value. There are no floats, `Bytes`, arrays, slices, tuples, enums,
  `Result`, other `Option` element types, generic parameters, lifetime/region
  parameters, function types, `linear`, `atomic`, borrow types or post-V1 type
  forms.
- Effects are exactly `none` or `memory_mutate`. A function with another
  effect list is rejected with a bootstrap diagnostic (`TYP: unsupported
  effects`). User-defined effect names, handlers and `perform`/`resume` are not
  in SB-0.1.
- A function's return type and parameter types are names from the type list;
  the compiler records them in the emitted TIR signature.
- For a standalone executable, `themis_main` must be `() -> Int effects none`
  under the ABI entry rule; it therefore cannot take an allocator parameter.
  Allocating programs are library modules, such as the compiler's own
  `compile_program(Text, Allocator) -> Text`.

### 1.3 Statements

| Statement | SB-0.1 syntax | Notes |
|---|---|---|
| Let | `let [mut] NAME: Type = EXPR` | The type annotation is mandatory. `let mut` marks a binding as mutable in source; the SB-0.1 compiler tracks names in its environment and does not implement the full V1 mutability, ownership or borrow check. |
| Assignment | `NAME = EXPR` | Single identifier target only; no field assignment or destructuring. |
| Return | `ret EXPR` | Returns from the enclosing function or task. |
| Region | `region NAME alloc heap do stmts end` | Declares a region over the allocator handle; the allocator-taking text operations of section 1.4 require an enclosing region and the allocator identifier `heap`. At most one region is allowed per function and it is terminal in the function body. |

There are no expression statements, `if` or `match` statements (they are
expressions), `scope`, `task`, `checkpoint`, `load`, `unload`, `dispatch`,
detached tasks, handlers or post-V1 statements in SB-0.1. There is no loop
statement (as in the V1 language); iteration is by recursion. Field assignment
is not supported; an assignment target is a single previously bound local name.

### 1.4 Expressions and builtins

Expressions, from lowest to highest precedence:

- `or`;
- `and`;
- comparisons `eq`, `ne`, `lt`, `le`, `gt`, `ge`;
- `add`, `sub`;
- `mul`, `div`, `rem`;
- prefix `not`;
- postfix field access `base.field`;
- atoms: integer literals, text string literals, `true`, `false`, `unit`,
  identifiers, parenthesized expressions, record literals `{ field: expr, ... }`,
  `if COND then EXPR else EXPR`, the Option `match` form below, calls of
  user-defined functions and calls of the builtins below.

There is no unary minus, float literal, array/tuple literal, `borrow`/`move`
expression, cast, `declassify`, handler, `perform` or `resume` in SB-0.1.
There is one non-chaining comparison per expression level; parentheses express
chaining. Text literals are printable ASCII, may contain a backslash as an
ordinary character, and may use Themis `u{HEX}` escapes (`u{22}` for quotes,
`u{1}` for the internal template sentinel); `//` line comments are skipped.

- **Call.** Direct calls only: a function name from the module or a builtin
  name, with a parenthesized argument list. Callee signatures come from the
  pre-scan; an unknown function, wrong argument count or unknown name is a
  bootstrap diagnostic.
- **Record literal and field access.** A record literal requires the expected
  record type from its context and must list fields in declaration order;
  fields are named and checked against the record's field table. `base.field`
  reads a record field. `if` expressions are supported in any context with a
  known expected type (let annotation, return type, call argument, record
  field, another branch or arithmetic).
- **Option match.** The only pattern form is

  ```text
  match EXPR { some(IDENT) -> EXPR, none -> EXPR }
  ```

  It matches an `Option<Int>` or `Option<Text>` value, binds the payload of
  `some` to `IDENT` and evaluates the matching arm. In the corpus it is used on
  the Option results of `text_byte_at`, `text_slice` and `byte_text`. There is no
  general pattern matching, no wildcard/identifier/int/string/bool arm, no enum
  match and no nested pattern in SB-0.1.
- **Builtins.** The declared SB-0.1 builtins are:

  | Builtin | SB-0.1 call shape | Result |
  |---|---|---|
  | `text_len` | `text_len(Text)` | `Int` |
  | `text_byte_at` | `text_byte_at(Text, Int)` | `Option<Int>` |
  | `text_slice` | `text_slice(Text, Int, Int, heap)` | `Option<Text>` |
  | `text_concat` | `text_concat(Text, Text, heap)` | `Text` |
  | `byte_text` | `byte_text(Int, heap)` | `Option<Text>` |
  | `int_and`, `int_or`, `int_xor`, `int_shl`, `int_shr` | `int_and(Int, Int)` and the corresponding two-argument forms | `Int` |
  | `int_not` | `int_not(Int)` | `Int` |

  The allocator-taking builtins (`text_slice`, `text_concat`, `byte_text`)
  require the allocator argument to be the identifier `heap` and require an
  enclosing `region` statement; otherwise the compiler reports
  `EFFECT: <builtin> requires region rb alloc heap`. No other builtin is part of
  SB-0.1.
- **Arithmetic.** Integer operations are lowered as `i64` TIR operations;
  arithmetic overflow checks are emitted for `add`, `sub` and `mul` (with
  `runtime_check_ids` entries) using the existing TIR runtime-check mechanism.

### 1.5 Explicitly outside SB-0.1

The following are explicitly outside the declared subset and are rejected or
not accepted as stated:

- enums, traits and `impl` (including `impl special`), generics,
  capabilities/grants, and every effect set other than `none` and
  `memory_mutate`;
- `Float`, `Bytes`, arrays, slices, tuples, `Result`, `Option` element types
  other than `Int` and `Text`, and `match` on records, enums or `Result`;
- `let` without a type annotation, multiple or non-terminal regions, field
  assignment, `const`, `arena`, `low_level` functions, `scope`/`task`,
  `checkpoint`, `load`/`unload`, `dispatch`, `propagate`, nested modules,
  multiple modules per file and imports;
- any use of an allocator name other than `heap` in the allocating builtins;
- `export` of anything other than a function, the standard library and
  packages;
- every post-V1 extension (`secret`, `declassify`, `refine ... where`,
  identifier-indexed arrays, `dependent fn`, user effects, handlers,
  `perform`/`resume`, `impl special`, detached tasks).

The selfhost compiler does not implement the V1 type checker or ownership,
borrow and effect checks. It uses the declared types to emit TIR and relies on
`tir-check` and the backend to reject malformed TIR; it is a compiler for a
well-typed declared subset, not a verifier. Badly typed input may be rejected
by the backend or produce TIR diagnostics rather than a registered `TYP-*`
diagnostic. Only the syntax-error path is exercised as a negative test.

### 1.6 Diagnostics and failure

The SB-0.1 compiler is not the V1 diagnostics registry front end. On a
malformed or unsupported input it returns a text beginning with `ERROR: ` from
`compile_program`. The launcher prints that text to standard error and exits
with status 1; no output file is created. The message carries a bootstrap
category prefix such as `SYN:`, `TYP:` or `EFFECT:` and a source position where
available (for example `ERROR: SYN: expected punctuation at 146`), but it is
not a `SYN-*`/`TYP-*` diagnostic registry record and is not JSON. The negative
fixture `examples/invalid.themis` is rejected with expected diagnostic byte
offset 146.

## 2. Build stages and protocol

### 2.1 Trusted tools and host setup

The bootstrap uses the existing stage0 release toolchain:

- `compiler/target/release/themis-lower` - lowers a SB-0.1 source file to a
  canonical TIR 0.0.9 JSON document (`--json`).
- `compiler/target/release/themis-build` - builds TIR into an object or
  executable (`--lib --tir <tir.json> -o <object>` for a library object;
  `--tir <tir.json> -o <exe>` for an executable).
- `compiler/target/release/tir-check` - validates a TIR document
  (`--document <tir.json>`): canonical JCS bytes and schema validation.
- Rust `rustc` builds `compiler/crates/host-runtime/src/lib.rs` as the static
  library `libthemis_host_runtime.a` (`--crate-name themis_host_runtime
  --edition 2021 --crate-type staticlib -C opt-level=0`).
- `/usr/bin/clang` links the launcher, generated object and host runtime
  archive for the macOS ARM64 target
  (`-target arm64-apple-macosx14.0.0 -O0 ... -framework Security -framework
  CoreFoundation`).

Host products, temporary TIR files and executable stages go to a fresh
temporary directory outside the repository. The only tracked files written by
the runner are `tests/selfhost/RESULTS.json` and `tests/selfhost/RESULTS.md`.

### 2.2 Stage0: trusted seed

Stage0 is the existing Rust `themis-lower` and `themis-build` toolchain. For
the bootstrap of the compiler itself:

1. `themis-lower --json selfhost/compiler.themis` produces
   `stage1_lowered.tir.json`.
2. The runner patches the compiler's own TIR metadata recursion budget (section
   4) into `stage1_boot.tir.json`.
3. `themis-build --lib --tir stage1_boot.tir.json -o stage1.o --source-root
   <repo-root>` produces the object file.
4. `clang` links `selfhost/launcher.c`, `stage1.o` and
   `libthemis_host_runtime.a` into the `stage1` executable.

Stage0 is the trusted seed. It also lowers, validates, builds and runs every
corpus program for the differential comparison against stage1.

### 2.3 Stage1: the selfhost compiler built by stage0

Stage1 is the `stage1` executable: the Themis-authored compiler binary built by
stage0 from the compiler's own source. It is invoked as:

```text
stage1 <source.themis> <out.tir.json>
```

Stage1 reads SB-0.1 source, applies the bootstrap checks and emits a canonical
TIR 0.0.9 JSON document to the output path. The runner validates this TIR with
`tir-check --document` and builds a native executable from it with
`themis-build --tir <tir.json> -o <exe>`. In the recorded run, stage1 compiles
its own `selfhost/compiler.themis` source to a 3,754,809-byte TIR document that
passes `tir-check` and is larger than the declared non-triviality threshold of
100,000 bytes.

### 2.4 Stage2: the same source compiled by stage1

Stage2 is built from stage1's TIR for `selfhost/compiler.themis`:

1. Patch the declared recursion budget into stage1's TIR for the compiler
   (`stage2_boot.tir.json`).
2. `themis-build --lib --tir stage2_boot.tir.json -o stage2.o --source-root
   <repo-root>` builds the object.
3. Link `stage2` with `launcher.c`, `stage2.o` and the host runtime archive.

Stage2 is the same Themis-authored compiler generated by stage1 instead of by
the Rust seed. It is invoked with the same `<source.themis> <out.tir.json>`
protocol.

### 2.5 Fixed-point equations and checks

The bootstrap fixed point is defined by these equations, all checked by the
runner and the shell counterpart `scripts/selfhost-bootstrap.sh`:

1. **Stage1/stage2 TIR equality on the corpus.** For every corpus program,
   stage1's emitted TIR and stage2's emitted TIR are byte-identical.
2. **Stage1/stage2 TIR equality on the compiler source.** Stage1's TIR for
   `selfhost/compiler.themis` and stage2's TIR for the same source are
   byte-identical (3,754,809 bytes, SHA-256
   `2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776` in the
   recorded run).
3. **Stage2/stage3 object identity.** The stage3 object is rebuilt by
   `themis-build --lib --tir` from the TIR emitted by stage2 for the compiler
   source (with the declared recursion budget patched in); it is byte-identical
   to the stage2 object (SHA-256
   `ccb82e02d08318cfa3880a5f662d36fdd59cae2deb3aa99ac404fa29f0d1709a` in the
   recorded run). Stage2 and stage3 are therefore the same compiler binary.
4. **TIR validation.** Every TIR document emitted by stage1 and stage2 (corpus
   and self-source) is accepted by `tir-check --document`, which validates
   canonical JCS bytes and the TIR 0.0.9 schema.
5. **Stage0/stage1 structural projection.** For every corpus program, a declared
   structural projection of stage0's TIR equals the projection of stage1's TIR:
   record fields, exports, function names, signatures, effects, visibility and
   ordered instruction summaries, with producer-chosen details normalised. This
   is a differential check against the trusted seed; it is not byte-identity of
   stage0 and stage1 TIR.
6. **Execution agreement.** Stage0-built, stage1-built and stage2-built
   executables for each corpus program exit with the same declared status.
7. **Negative input.** Stage1 rejects `examples/invalid.themis` with a
   diagnostic prefixed `ERROR: `, exit status 1 and no output file.

The recorded stage1 object (built from the Rust seed's TIR for the compiler
source) and stage2 object (built from stage1's TIR) have different hashes:
stage1 is the seed-built compiler and stage2 is the stage1-generated compiler.
The fixed point is the byte-identical TIR emitted by stage1 and stage2, plus the
byte-identical stage2 and stage3 objects. It is not a claim that the stage1 and
stage2 binaries or their TIR are byte-identical to the Rust seed's TIR.

### 2.6 Runner protocol

The suite is [`tests/selfhost/run_selfhost_suite.py`](../../tests/selfhost/run_selfhost_suite.py).
It is Python 3 standard-library only. Run from any directory:

```sh
python3 tests/selfhost/run_selfhost_suite.py
```

Options: `--no-write` (do not rewrite `RESULTS.json`/`RESULTS.md`), `--json`
(print the results document), `--keep-work` (keep the temporary build
directory), and binary overrides `--themis-build`, `--themis-lower`,
`--tir-check`, `--cargo-bin`, `--rustc`. It exits 0 only when every check
passes. The independent shell counterpart [`scripts/selfhost-bootstrap.sh`](../../scripts/selfhost-bootstrap.sh)
performs the same stage0/stage1/stage2/stage3 build and fixed-point equations
without the corpus driver.

### 2.7 Corpus

The declared corpus is nine programs: `examples/hello.themis`,
`examples/add2.themis`, `examples/counter.themis`,
`tests/selfhost/programs/cond_bool.themis`,
`tests/selfhost/programs/text_match.themis`,
`tests/selfhost/programs/text_ops.themis`,
`tests/selfhost/programs/record_update.themis`,
`tests/selfhost/programs/recursion.themis` and
`tests/selfhost/programs/mut_assign.themis`. The expected exit statuses are
42, 42, 42, 42, 42, 42, 40, 120 and 42 respectively. The corpus exercises
module headers, exports, arithmetic and comparisons, boolean logic, `let` and
`let mut`, assignment, records and field access, function calls and recursion,
`text_len`, `text_byte_at`, `text_slice`/`text_concat`/`byte_text` through
Option match, and `if` expressions. The negative input is
`examples/invalid.themis` with expected diagnostic byte offset 146.

## 3. SB-0.1 compiler behaviour and output

### 3.1 Pipeline

`selfhost/compiler.themis` implements, in Themis source:

1. a pre-scan that collects record field tables and function signatures
   (including functions declared later, supporting mutual recursion);
2. module-header parsing (`module`, `id`, `generation`, `aliasing`, `do`);
3. record declaration parsing and record field emission;
4. function and export parsing (parameters, allocator modifier, return type,
   effects, body statements);
5. expression parsing and TIR instruction emission for arithmetic, comparisons,
   boolean operators, `not`, calls, record literals, field access, `if` and the
   Option `match` form, plus the SB-0.1 builtins of section 1.4;
6. canonical TIR document assembly with declarations, exports, functions,
   regions, blocks, conversion relations/paths and runtime checks.

It does not invoke the V1 type checker, diagnostics registry, verifier or any
post-V1 tool. It performs the bootstrap checks visible in its diagnostics
(header/item shape, known types, known names and functions, argument counts,
record fields, effect restriction, region/allocator requirement for text
operations and syntax shape). Those checks are not the full V1 type system; it
has no ownership, borrow, region or effect-isolation check beyond the region
requirement for allocating builtins.

### 3.2 Emitted TIR

The compiler emits canonical TIR 0.0.9 JSON:

- `tir_schema_version` and `canonical_form_version` are `0.0.9`;
- `source_revision` is `selfhost-sb0.1:<module_id>`;
- the module carries `generation_id: 1`, `aliasing: tree_borrows`, the module
  name and id, declarations, exports, functions, conversion relations, optional
  runtime checks, and metadata budgets. The metadata mirrors the lowering
  defaults: `compile_time_budgets` (`recursion_depth` 128, `type_length`
  1048576, `const_eval_fuel` 1000000), `monomorphization_caps`
  (`instantiation_depth` 128, `specializations_per_item` 1024,
  `code_size_bytes` 67108864, `build_time_seconds` 300), `recursion_budget`
  `{"limit": 1024, "source": "default"}`, and `specializations: []`;
- symbol ids are `<module_id>/fn#<index>` and `<module_id>/record#<index>`;
  function ids are `fN`, blocks `bN`, regions `r0`/`r1` and values `vN`; exports
  carry the function signature and version;
- every function has a `function_body` region, and region-allocating text
  operations add region-allocator regions as the TIR schema requires. Each
  function also emits a `resource_quota` runtime check (call depth); `add`,
  `sub` and `mul` emit an `overflow` runtime check with the same condition and
  evidence text as the Rust lowerer, while `div` and `rem` are not guarded.
  Overflow checks are `trap`; call-depth checks are `panic_record`;
- `if` emits `cond_br` to then/else blocks that branch to a join block with a
  parameter; `match` emits a `switch` over the Option, a `payload` instruction
  in the `some` arm, and a `convert` failure-path node plus a
  `conversion_relations` entry in the `none` arm;
- record types are emitted as named record aliases (`{"args": [], "fields":
  [...], "kind": "record", "name": "..."}`) in signatures and body
  instructions, with field types normalized recursively;
- `source_revision` is `selfhost-sb0.1:<module_id>`; the Rust lowerer uses
  `sha256:<source bytes>`;
- selfhost TIR carries no source spans or span table. Builds from it with
  `themis-build --tir` therefore provide no source-mapped locations; source maps
  from source-path builds remain the stage0 path.

The emitted TIR is validated by `tir-check --document` and built by
`themis-build --tir`; both are stage0 Rust tools. The SB-0.1 compiler does not
emit bytecode, LLVM IR or native code; native code is produced by the existing
`themis-build` backend from the TIR.

The selfhost TIR is not byte-equal to stage0 TIR and the suite does not claim
it is. The declared non-semantic differences are: record type spelling
(stage0 inlines anonymous record types in body positions, selfhost uses named
aliases), `match` block order (selfhost appends the parent block after the arm
blocks), `convert` placement (selfhost emits it before the `none` arm
expression), path ids and conversion-relation ids (producer-chosen),
`lifetime_params`, runtime-check ids, value ids and `source_revision`
(producer-chosen, and metadata producer defaults). The declared structural
projection of section 2.5 normalizes these differences; stage1/stage2 TIR is
compared byte-for-byte, as are the stage2 and stage3 objects.

### 3.3 Compiler export and launcher boundary

`selfhost/compiler.themis` is a library module (module name
`selfhost_compiler`, module id `selfhost.compiler`) that exports:

```text
compile_program (source: Text, allocator heap: Allocator) -> Text effects memory_mutate
```

The export is mangled for the ABI as the symbol
`themis_selfhost_x2ecompiler__compile_x5fprogram`. `Text` is the ABI fat value
`{ptr, len}`. The launcher passes the default heap handle `0` as the allocator
argument (THEMIS-ABI-001 default heap).

`selfhost/launcher.c` is compiled and linked into the stage1/stage2 launcher
executables. It is a pure I/O shim:

- usage: `<launcher> <source.themis> <out.tir.json>`; wrong argument count exits
  2;
- reads the source file (`fopen`/`fseek`/`ftell`/`fread`, NUL-terminated),
  exiting 2 on failure;
- calls the exported `compile_program` with the source buffer and default heap
  handle 0;
- if the returned `Text` length is at least 7 and its bytes start with
  `ERROR: `, prints the returned text to standard error, frees the source
  buffer and exits 1 without writing the output file;
- otherwise writes the returned `Text` bytes to the output path and exits 0;
  an output open failure exits 2 (the `fwrite` return value is not checked, so
  a short or failed write is not reported).

The launcher performs no lexing, parsing, type checking or code generation. It
trusts the returned fat `Text` pointer and length, classifies diagnostics only
by the literal `ERROR: ` prefix, does not free the returned compiler text, does
not impose an input-size limit and reads only regular seekable files (it is not
a pipe or standard-input compiler driver). These are declared boundaries of the
bootstrap launcher, not features of the language.

## 4. Bootstrap recursion budget

TIR carries `module.metadata.recursion_budget` (default limit 1024 frames). The
SB-0.1 compiler is a recursive-descent compiler over the compiler source
module; compiling its own source exceeds the default 1024-frame budget.
At the default budget the compiler fails closed with a resource-quota panic
when it compiles itself. Stage1 is therefore built from stage0-lowered TIR with
the budget declared, not directly from source by `themis-build`;
`stage1_lowered.tir.json` and its hash are recorded in `RESULTS.json`.
For the compiler's own bootstrap build only, the runner and
`scripts/selfhost-bootstrap.sh` patch the TIR metadata:

- `module.metadata.recursion_budget.limit = 4000000` (frames);
- the matching `runtime_checks` `resource_quota` condition text is updated to
  `call depth stays at or below 4000000 nested frames` so the TIR stays
  truthful;
- the same declared budget patch is applied to the stage1, stage2 and stage3
  bootstrap TIR inputs.

This is a declared bootstrap build setting written into TIR metadata, not a
change to the TIR schema, the compiler's default budget or the language. Every
program emitted by the SB-0.1 compiler keeps the default 1024-frame budget in
its own metadata. A self-compile of the compiler under the default 1024 budget
is not claimed; the recorded fixed point is on the declared 4,000,000-frame
bootstrap build.

## 5. Conformance and recorded results

### 5.1 Commands

```sh
python3 tests/selfhost/run_selfhost_suite.py
```

The runner requires the stage0 release binaries under `compiler/target/release/`
(`themis-lower`, `themis-build`, `tir-check`), Rust (`rustc`) to build the host
runtime archive, the macOS ARM64 clang at `/usr/bin/clang`, and Python 3
standard library. It writes build products to a fresh temporary directory and
records `RESULTS.json` and `RESULTS.md` under `tests/selfhost/`. The tracked
records are deterministic: run metadata is limited to the repository revision
and working-tree dirty flag; no timestamp, elapsed time or absolute host path
is stored (elapsed time is printed to standard output only). A repeated run
from an identical clean checkout at the same revision yields byte-identical
files.

### 5.2 Recorded run (0.1.0 SB-0.1 baseline, historical)

Recorded in version 0.1.0 for the SB-0.1 baseline; superseded for current
records by the clean 0.2.0 results in section 8.1 (see [`tests/selfhost/RESULTS.md`](../../tests/selfhost/RESULTS.md)
and [`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json)):

- Suite status: **pass**, **105 of 105 checks passed**, 0 failed.
- Bootstrap tier: `SB-0.1 full self-compile fixed point: stage1 and stage2 TIR
  byte-identical`.
- Bootstrap recursion budget written to the compiler's own TIR metadata:
  4,000,000 frames (default 1024).
- Corpus: all nine programs exited with the expected status from the stage0-,
  stage1- and stage2-built executables (42, 42, 42, 42, 42, 42, 40, 120, 42).
- Stage0/stage1 structural projection equal for all nine corpus programs.
- Stage1 and stage2 TIR byte-identical for all nine corpus programs and for the
  compiler's own source.
- Stage1 and stage2 TIR documents accepted by `tir-check --document`; stage1's
  TIR for the compiler source is 3,754,809 bytes (above the declared 100,000-byte
  non-triviality threshold).
- Stage2 and stage3 objects byte-identical (SHA-256
  `ccb82e02d08318cfa3880a5f662d36fdd59cae2deb3aa99ac404fa29f0d1709a`).
- Stage1 and stage2 TIR for the compiler source byte-identical (3,754,809 bytes,
  SHA-256 `2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776`).
- Negative program `examples/invalid.themis`: stage1 exit 1, no output file,
  stderr `ERROR: SYN: expected punctuation at 146`.

Fixed-point artifact hashes in the recorded run:

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| `stage1_lowered_tir` (Rust seed lowering of the compiler source) | 3,604,596 | `5767690e5e1fbe9a7452dfc9fee5a5f662697dbabf5253840924e0a9e8878ff6` |
| `stage1_object` (built from the seed TIR) | - | `a0061d7e4db711b6720ed5b101e65046fbf4d976108eb8e41fb749561345e403` |
| `stage1_self_tir` (stage1 TIR for the compiler source) | 3,754,809 | `2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776` |
| `stage2_self_tir` (stage2 TIR for the compiler source) | 3,754,809 | `2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776` |
| `stage2_object` (built from stage1's TIR) | - | `ccb82e02d08318cfa3880a5f662d36fdd59cae2deb3aa99ac404fa29f0d1709a` |
| `stage3_object` (rebuilt from stage2's TIR) | - | `ccb82e02d08318cfa3880a5f662d36fdd59cae2deb3aa99ac404fa29f0d1709a` |

The stage1 object hash differs from the stage2/stage3 object hash; that is
expected because stage1 is built from the Rust seed's TIR for the compiler
source, while stage2 and stage3 are built from the TIR emitted by the
Themis-authored compiler. The fixed point is the equality of stage1 and stage2
TIR and of the stage2 and stage3 objects.

### 5.3 Check inventory

The 105 checks cover:

- presence of the stage0 binaries; build of the host runtime archive; stage1
  lowering by stage0, stage1 object build and link; stage1 self-compile and its
  non-trivial TIR size; stage2 object build and link;
- for each of the nine corpus programs: stage0 lower, stage0 `tir-check`,
  stage0 executable exit; stage1 compile, stage1 `tir-check`, stage1 executable
  exit; stage0/stage1 structural projection equality; stage2 compile,
  stage1/stage2 TIR byte-identity, stage2 executable exit;
- stage1 self-TIR `tir-check`, stage2 self-compile, stage1/stage2 self-TIR
  byte-identity, stage2 self-TIR `tir-check`, stage2/stage3 object byte-identity;
- rejection of the negative input by stage1 with the expected diagnostic offset.

The suite is a test observation of the recorded implementation on the declared
corpus and the compiler's own source. It is not a proof of compiler correctness,
of semantic preservation for all SB-0.1 programs, or of full self-hosting.

## 6. Limitations and declared non-goals

1. **SB-0.1 plus the R1/R2/R3 extension only.** The self-hosted compiler
   implements the declared SB-0.1 subset of section 1 plus the additive
   R1/R2/R3 full-language front-end extensions of section 8. It is not a full
   Themis compiler: it accepts no general traits/impls, specialization, user
   effects, handlers, generics, lifetimes, modules, `low_level`, `dispatch`,
   scope tasks/cancel/checkpoint, capability `entry_grants` metadata, or any
   post-V1 extension (`secret`, `declassify`, `refine`, `dependent fn`, indexed
   arrays, `impl special`, detached tasks). Coverage is limited to the
   constructs listed in section 8 (for example, flat patterns only,
   single-level field assignment, no tuple/array element read, simple scope
   regions without tasks, identity conversion relations executing natively,
   and capability attenuation/lexical revocation only for the landed subset).
   Source outside SB-0.1 plus R1/R2/R3 is rejected with a bootstrap diagnostic,
   not necessarily the full V1 diagnostics.
2. **Not a full checker or verifier.** The self-hosted compiler performs the
   lightweight checks of section 3.1 and emits TIR; it does not run the V1 type
   checker, the V1 diagnostics registry, the verifier, ownership/borrow/region
   analyses, capability analysis or the TIR validator. Validation of its output
   is delegated to `tir-check` and the existing backend/verifier toolchain.
3. **Diagnostics are bootstrap text.** Bootstrap diagnostics are returned as
   `ERROR: <category>: <message>` text, not `SYN-*`/`TYP-*` registry records or
   JSON. Byte offsets in messages refer to the input; the SB-0.1 negative
   fixture expects offset 146.
4. **Trusted Rust seed and host runtime.** Stage0, `tir-check`, the backend,
   the host runtime archive and the C launcher are not self-hosted. The bootstrap
   trusts them. `selfhost/launcher.c` performs only file I/O; it is not part of
   the self-hosted compiler logic. The launcher reads regular seekable files
   only (no pipes or standard input), has no input-size cap, classifies compiler
   errors by the literal `ERROR: ` prefix, does not free the returned compiler
   text and trusts the returned fat `Text` pointer and length.
5. **Bootstrap recursion budget.** The compiler's own bootstrap build requires
   a declared 4,000,000-frame recursion budget in TIR metadata instead of the
   default 1024. Programs emitted by the compiler keep the default 1024. A
   self-compile under the default budget is not claimed.
6. **Fixed point is test evidence on a declared corpus.** The recorded run
   covers the nine SB-0.1 corpus programs, the 21-program R1/R2/R3 corpus and
   the compiler's own source. Stage1/stage2 TIR byte-identity and stage2/stage3
   object identity are observed on that corpus; stage0/stage1 TIR are compared
   by a declared structural projection for the nine SB-0.1 programs (R1/R2/R3
   programs are verified by execution agreement, `tir-check` and stage1/stage2
   TIR byte-identity), not by byte identity. There is no exhaustive equivalence proof, no diverse
   double-compiling audit and no stage3 full compiler binary beyond the
   object-identity rebuild from stage2's TIR. Stage0 remains the trusted seed;
   the fixed point does not eliminate trust in the Rust backend, LLVM, clang or
   the launcher, and it is not an assurance claim. `themis-build` and
   `tir-check` are the same release binaries the rest of the repository uses.
7. **Platform.** The runner and shell gate use macOS Apple Silicon ARM64 with
   the pinned `/usr/bin/clang` target `arm64-apple-macosx14.0.0`, Rust and the
   existing release binaries. Other hosts, targets, cross-compilation and
   toolchain pins outside the recorded environment are not covered.
8. **No V1 or post-V1 closure change.** The V1 compiler remains the Rust
   non-self-hosted compiler under DR-ARCH-D11 and ARCH section 6.1. This
   artifact adds a bounded post-V1 bootstrap path for SB-0.1 plus the additive
   R1/R2/R3 extensions; it does not change V1 gates, the V1 supported subset, the TIR schema, the ABI, the
   diagnostics registry or any post-V1 language/runtime tier of
   [THEMIS-POST-LANG-001](../language/themis-post-v1-extensions.md).
9. **No source maps in selfhost TIR; hard-coded metadata defaults.** Selfhost
   TIR carries no source spans or span table, so `themis-build --tir` builds
   from it provide no source-mapped locations; source maps from source-path
   builds remain the stage0 path. The emitted metadata defaults (budgets, caps
   and evidence text) mirror the current `themis-lower` defaults; if those
   defaults change, the selfhost emitter must follow.
10. **No production or security claim.** The bootstrap path is early design
   tooling; it is not a production compiler, not a replacement for the V1
   toolchain and not an assurance evidence substitute.

## 7. Versioning and revision history

### 7.1 Version fields

| Field | Value |
|---|---|
| Document ID | `THEMIS-SELFHOST-001` |
| Artifact version | `0.8.0` |
| Bootstrap subset | SB-0.1 plus R1-R4 full-language extension, R5 post-V1 IFC/refinement subset, and R6.0-R6.7 checker acceptance (81/81 bounded corpus; stage1 and stage2; R6.6 continuation history in 0.7.0; R6.7 published in 0.8.0: stage0-shaped diagnostics with exact parity for 19 fixtures/10 codes, 5 multi-module span parities, `@themis-file` spans, and `--span-table` `themis.selfhost_span_table.v1` function-span sidecar) |
| Emitted TIR | TIR schema and canonical form `0.0.9` (the implementation also accepts TIR `0.0.10` per-module external references from imports stage 2b/2c; selfhost output remains canonical 0.0.9) |
| Compiler source module | `selfhost_compiler` (`selfhost.compiler`); exported `compile_program(Text, Allocator) -> Text` and `check_program(Text, Allocator) -> Text` |
| Launcher | `selfhost/launcher.c`; ABI fat `Text`; default heap handle 0; supports `--json --check FILE` (length-bounded output search), `--jobs`/`--memory-limit` resource flags (last value wins), and `--span-table PATH` in compile mode (fifth output sink; rejected with `--check`); runs the compiler on a 128 MiB worker stack (raised from 64 MiB in 0.8.0) |
| Host runtime / ABI | ABI 0.6.0; closed set of 69 `themis_rt_*` host runtime symbols; 149 bindings in `std/host-bindings.json` (the 69 include the three compiler-only bootstrap output-sink symbols) |
| Bootstrap recursion budget | 4,000,000 frames in the compiler's own TIR metadata; default 1024 for emitted programs |
| Stage tools | `themis-lower`, `themis-build`, `tir-check` (Rust, stage0) and `/usr/bin/clang` (macOS ARM64 link) |
| Corpus | 9 SB-0.1 programs under `examples/` and `tests/selfhost/programs/` plus 31 positive (28 native executables + 3 libraries), 16 negative and 4 `negative_postv1` R1-R5 programs under `tests/selfhost/corpus/` (340 corpus checks); 81-case R6 typecheck corpus (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 built+ran, 11 check-only positives; R6.7 adds 19 `parity: exact` fixtures covering 10 codes and 5 `span_parity` multi-module negatives); negative `examples/invalid.themis` |
| Suite status | **447 of 447 checks passed** (105 SB-0.1 + 340 corpus + 1 generator check + 1 gate; canonical suite also validates stage1/stage2 `--span-table` sidecars inside the existing self-compile checks); full-language corpus **340/340**; workspace bridge **16/16**; R6 checker **81/81** on stage1 and stage2 (`tests/selfhost/typecheck-corpus/RESULTS-selfhost.*`; 19 exact-parity + 5 span-parity cases; S38 stage1 binary sha256 `7c512a9c...`, stage2 `a58cb30b...`; 0.7.0 continuation evidence at `79a8e95`, R6.7 evidence at `cb43d78`). Current S38 Patch A clean records: canonical 447/447 at `8536f7a4a8938e895f3e9001cb9989f61b985b7b` (`RESULTS` committed `27b7f361`; 358.54 s; stage1 self-compile peak RSS 1,913,847,808 B / 29.627 s; runner max RSS 2,477,031,424 B; preflight free 62% / swap 1,414.06 MB / load1 2.71), workspace bridge 16/16 at `400394e4f70f82c59fadaff389039630ec464a55` (`RESULTS` committed `c06713de`; 77.25 s; max RSS 2,475,425,792 B; preflight free 59% / swap 1,390.06 MB / load1 3.51), full-language corpus 340/340 at `3fe125aad4cbd4e00e85a6f23886b7925b0afe6d` (`RESULTS` committed `0afbae6f`; 197.66 s; stage1 self-compile peak RSS 2,477,080,576 B / 28.728 s; runner max RSS 2,477,096,960 B; preflight free 57% / swap 1,390.06 MB / load1 3.14); swap never grew and no child was killed by a signal; the pre-Patch-A 0.7.0 records (canonical `9830f5c`/`RESULTS` `6c64aa8`, workspace `6c64aa8`/`RESULTS` `1daf7a2`, corpus `1daf7a2`/`RESULTS` `20decc6`) remain history |
| Option A aggregate | `selfhost/compiler.themis` generated from 7 `selfhost/src/` fragments (including `55_r66_traits.themis`) + `ORDER.txt` + `_template.themis`; `scripts/build_selfhost.py --check` ok; current S38 Patch A aggregate 406,185 bytes / 6,257 lines / 860 declarations, sha256 `c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679`; the pre-Patch-A 0.8.0 aggregate was 404,716 bytes sha256 `145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346`; the 0.7.0 aggregate was 385,620 bytes sha256 `368c66d81238aa7850672370659d8fcab7859246c78ab171ece3cf1cade7f45a`; the 0.6.0 aggregate was 369,295 bytes sha256 `7f3dba60deea1c365fef6dbd5774753bd35e8ce3aacf37b1aeddb5f9fb3308b5`; the pre-R6.6 aggregate was 321,855 bytes sha256 `12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7` |
| Fixed point (current) | S38 Patch A: stage1==stage2 TIR sha256 `524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f` (26,433,726 bytes; `tir-check` digest `227ced8d3a6f392ac9a7dff58f489dfebbaea57e3415b47cf8bf3d075121063d`); stage2==stage3 object sha256 `437bbb179380908f2791bdc435b0c956f98e229c1a7dcf5e444de34beffe7877` (15,058,168 bytes); stage1 lowered TIR `7989b7989d6f858f0cb605a1e79b28a9d0d553de52bafad069f845719c296b41` (25,692,732 bytes); stage1 object `dda1c8a7f7e856f7c4859c2d2b8935ad37b142a1ef74fa9572eca7290d62dbdf`; self-compile span sidecar 860 rows, 149,416 bytes sha256 `d0d68caf35a0f3ffc2ecf69093ece1d619970bc47cb4920fa8025e7343cb6453` (stage1==stage2 byte-identical; `check_span_sidecar.py` `ok: true`, 860 rows on both); the pre-Patch-A 0.8.0 fixed point was TIR `aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2` (26,397,790 bytes), object `581d83e0719f5a0058998e9ff9d69d6c730c111ddd2957a8374f27e0f9432e1f` (15,025,832 bytes), lowered TIR `7af9345881335be0864597cc256a8c9ebe0c5366d9eb8f76abf2a7a032c1581c` (25,657,894 bytes), stage1 object `1991c50d32a91fded2cfb414e36836b8b0e646eb4a6b3a93c5e263510b0efb1d`, sidecar `e356442d9fb465a5e2b12832179eae14264d6ce1cb1568bd86c5ade0d008e81c` (860 rows, 149,416 bytes), which reproduce only the old 404,716-byte aggregate; the 0.7.0 fixed point was TIR `4b6c87a6b02f1309f148966a378d87236eeacebe3e45c84b7742cafdf315dd7f` (25,480,539 bytes) and object `d14f5702762fb4fb3f5a22b4a8d73e3de3c69fe3ef29b2b7f95c0ae9866d430f` (14,476,520 bytes); the 0.6.0 fixed point was TIR `af024902272ea5813f1fe983f9d16c27e70cd1ebecd468d3de42c83c4e26b2de` (24,810,615 bytes) and object `dcbc015eef8aa4c8632b57dfb6cc964e4ed2836c7efdc0cbb8f1932d43e13ff8` |
| Design record | [`docs/design/selfhost-bootstrap.md`](../../docs/design/selfhost-bootstrap.md) |
| Coverage matrix | [`docs/design/selfhost-full-language-coverage.md`](../../docs/design/selfhost-full-language-coverage.md) |
| Decision records | DR-IDX-D34, DR-ARCH-D11 |

### 7.2 Bump rules

- Adding, removing or changing an SB-0.1 syntax form, builtin, type, effect,
  statement or diagnostic behaviour bumps this artifact's version and requires
  updated corpus and bootstrap evidence. A change to the surrounding language
  syntax is owned by THEMIS-GRAMMAR-001.
- Changing the stage0/stage1/stage2 protocol, the stage3 object check, the
  fixed-point equations, the launcher boundary, the bootstrap recursion budget
  or the TIR version consumed or emitted bumps this artifact's version and
  requires the runner and shell gate to be updated and re-recorded.
- Changing the trusted tools (`themis-lower`, `themis-build`, `tir-check`), the
  host runtime archive or the pin of the macOS ARM64 target is a toolchain
  change and must be recorded with the bootstrap evidence.
- Promoting SB-0.1 toward full self-hosting or bootstrapping new language
  features is a new capability and requires a new version of this artifact with
  an explicit compatibility note; it does not happen by relaxing the limits of
  section 6.
- Version 0.2.0 is the MINOR additive R1/R2 extension of the 0.1.0 SB-0.1
  baseline: it adds front-end language coverage and evidence under the rules
  above and explicitly retains the limits of section 6 for full V1
  self-hosting. Version 0.3.0 is the MINOR additive R3 extension (capabilities
  and conversion relations, move/borrow/atomic/fn values, simple scope
  regions, termination) under the same rules and with the declared partials of
  section 8.2.

### 7.3 Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.1.0 | 1 January 2027 | Initial publication of THEMIS-SELFHOST-001: the declared SB-0.1 subset; Themis-authored compiler `selfhost/compiler.themis`; C I/O launcher; stage0/stage1/stage2 bootstrap with stage3 object-identity check; fixed-point equations on a 9-program corpus and the compiler self-source; `tir-check` validation and execution agreement; bootstrap recursion budget 4,000,000 frames; recorded 105-of-105 pass; declared limits and non-goals. | THEMIS-SELFHOST-001 |
| 0.2.0 | 1 January 2027 | MINOR additive R1/R2 full-language extension for the v0.3.0 release: Result, enums with payloads, general pattern matching, Float, general Option, Bytes; const declarations with bounded evaluation, single-level record field assignment, let/if inference, panic expressions and runtime-check records, general expression statements, multi-effect lists and coverage, arena/alloc, tuple/array constructors; 14-positive (12 native + 2 libraries) / 8-negative corpus; clean evidence 156-of-156 full-language gate at `eb688c745bc1b2e98f20b610c0fa198e910485c8` and 262-of-262 canonical suite (105 SB-0.1 + 156 corpus + 1 gate) at `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588`; fixed-point hashes unchanged; sections 1-7 retained as the SB-0.1 baseline and section 8 published as the additive extension; no full V1 self-hosting claim. | THEMIS-SELFHOST-001 |
| 0.3.0 | 1 January 2027 | MINOR additive R3 full-language extension for the v0.4.0 release: capability/grant declarations and grant parameters, attenuation and lexical capability_revoke, identity conversion relations with propagate/convert_to, Region/linear/atomic/borrow/slice/fn/capability types, move/borrow, atomic load/store/cas, fn values with fn_ref/call_indirect, simple scope regions, and module termination abort; 7 new native positives / 5 negatives (21 positive / 13 negative total); declared partials remain for tasks/cancel/checkpoint, non-identity conversion execution (LLVM backend), general traits/impls, and capability entry_grants metadata; no full V1 self-hosting claim. | THEMIS-SELFHOST-001 |
| 0.4.0 | 1 January 2027 | MINOR additive bounded R4 extension for the next release: `export const`, `low_level` blocks/module flags, `dispatch` with exported-target validation, and `load`/`unload` `unsupported_construct` TIR markers (TIR-only); plus reviewer fixes for conservative capability revoke, grant boundary/audit propagation, exported capability runtime grant, coverage obligations absent and corrected negatives; 7 new positives / 2 negatives (28 positive / 15 negative total); declared gaps remain for general traits/impls/generics and monomorphization, forward refs/nested patterns, scope task/cancel/checkpoint, load/unload native execution, post-V1 syntax and R6 checks/diagnostics/spans; no full V1 self-hosting claim. | THEMIS-SELFHOST-001 |
| 0.5.0 | 1 January 2027 | MINOR additive R5/R6 working record for the next release: R5 post-V1 IFC/refinement parsing/erasure and honest rejection of handlers/dependent/detached/special forms; R6.0-R6.5 selfhost type/ownership/borrow/capability/scope/error checker with registered span-carrying diagnostics and `--json --check` launcher mode, **40/40** bounded typecheck corpus on stage1 and stage2; full-language corpus **340/340**, canonical suite **447/447**, Option A aggregate sha256 `12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`; ABI 0.6.0 / 69 host runtime symbols / 149 bindings; declared R6 limits (not a full borrow/lifetime/effect/coherence checker; no diagnostic-text/exact-span parity or source maps) and no full V1 self-hosting claim. | THEMIS-SELFHOST-001 |
| 0.6.0 | 2 January 2027 | MINOR additive R6.6 slice and clean evidence record for release set 0.5.0: traits/impls/coherence and generic-inference acceptance (`55_r66_traits.themis`) with `COH-*`/`TYP-*` diagnostics; typecheck corpus grows from 40 to **59/59** (9 positive, 50 negative; 36 distinct codes; 5 built+run, 4 check-only) on stage1 and stage2; clean canonical **447/447** at `f9b935e` (`RESULTS` committed `0ae29f0`), full-language corpus **340/340** at `b4e198f` (`RESULTS` committed `87dc24e`) and workspace bridge **16/16** at `0ae29f0` (`RESULTS` committed `b4e198f`); 7-fragment Option A aggregate 369,295 bytes sha256 `7f3dba60...`; fixed point TIR `af024902...` (24,810,615 bytes) and object `dcbc015e...`; declared R6 limits (`COH-ORPHAN`, `COH-GEN-OVERLAP`, trait/impl method bodies, generic record/enum types, diagnostic-text/span parity and compiler-source checker acceptance remain open); no full V1 self-hosting claim. | THEMIS-SELFHOST-001 |
| 0.7.0 | 2 January 2027 | MINOR additive R6.6 continuation slice for the post-0.5.0 workstream (commit `79a8e95`): multi-module source bundle mode and `COH-ORPHAN`, cross-module `COH-OVERLAP` and `TYP-IMPL-SIGNATURE-MISMATCH`, trait/impl method-body checks, generic record/enum declarations and nominal type arguments with arity/instantiation, structural record field-unification fix, and force-appended pattern/exhaustiveness accumulation; typecheck corpus **81/81** (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 built+run, 11 check-only) on stage0 and selfhost stage1 and stage2; 7-fragment Option A aggregate 385,620 bytes sha256 `368c66d8...`; fixed point stage1==stage2 TIR sha256 `4b6c87a6...` (25,480,539 bytes) and stage2==stage3 object sha256 `d14f5702...` (14,476,520 bytes); clean records: canonical **447/447** at `ab1bddb` (`RESULTS` committed `8c9c584`), full-language corpus **340/340** at `97067b4` (`RESULTS` committed `c9c4770`), workspace bridge **16/16** at `8c9c584` (`RESULTS` committed `97067b4`); declared limits (`COH-GEN-OVERLAP`, monomorphization caps and const-evaluation budgets, diagnostic text/exact spans, TIR spans/source maps, cross-module duplicate names/imports/interface tables, forward nominal declarations, match-arm context-dependent codes); 0.6.0 history retained; no full V1 self-hosting claim. | THEMIS-SELFHOST-001 |
| 0.8.0 | 2 January 2027 | MINOR additive R6.7 slice (commit `cb43d78`): stage0-shaped diagnostic fields/rendered text; exact diagnostic parity for 19 marked fixtures covering 10 codes (all fields, related/remediation/subject, rendered text, seven-field spans) and seven-field span parity for the 5 multi-module negatives via `// @themis-file` marker spans; duplicate bound-diagnostic fix and return-position match-arm mismatch code fix; `--span-table PATH` compile-mode launcher option and `themis.selfhost_span_table.v1` function-span sidecar (860 rows for compiler source, 149,416 bytes sha256 `e356442d...`, stage1==stage2, TIR bytes unchanged; validator `check_span_sidecar.py` and canonical self-compile validation); worker stack 64→128 MiB; typecheck corpus **81/81** (16 positive, 65 negative; 37 codes; 7 multi-module; 5 built+ran, 11 check-only; 19 exact + 5 span parity), canonical **447/447**, full-language corpus **340/340** (clean 0.7.0 records: canonical at `9830f5c`/`RESULTS` `6c64aa8`, workspace at `6c64aa8`/`1daf7a2`, corpus at `1daf7a2`/`20decc6`); 7-fragment Option A aggregate 404,716 bytes sha256 `145363b0...`; fixed point stage1==stage2 TIR `aea6d736...` (26,397,790 bytes) and stage2==stage3 object `581d83e0...` (15,025,832 bytes); declared limits (parity fields default for remaining 62 cases, diagnostic array ordering, function-only sidecar not ABI `themis.span_table.v1`/no ECMA-426/DWARF/stage0 integration, `COH-GEN-OVERLAP`, monomorphization caps/const budgets, forward nominal declarations, multi-module duplicate names/imports/interface tables, full checker acceptance on compiler source); 0.7.0 and earlier history retained; no full V1 self-hosting claim. | THEMIS-SELFHOST-001 |


**Working re-record note (no version change):** S38 Patch A (`8536f7a4`) is recorded
within version 0.8.0 as a checker-safety fix and clean re-record. It does not change
the declared language, subset, stage protocol or corpus contract; it fixes rich
`check_program` termination/diagnostics on malformed input and re-anchors the current
evidence after the aggregate grew from 404,716 to 406,185 bytes. The pre-Patch-A 0.8.0
measurements in the 0.8.0 row above remain the published R6.7 history; the current
measured records are in section 7.1 and section 8.6.


## 8. R1, R2 and R3 full-language extension (published in versions 0.2.0 and 0.3.0)

**Status:** R1 and R2 were published in version 0.2.0 and R3 in version 0.3.0 as MINOR
additive extensions. Sections 1-7 retain the SB-0.1 baseline specification published in
0.1.0; this section is the normative additive record of the R1/R2/R3 front-end extensions
accepted by versions 0.2.0 and 0.3.0. The extensions do not change the
stage0/stage1/stage2/stage3 protocol, the launcher boundary, the bootstrap recursion budget
or any V1 decision, and they do not claim full V1 self-hosting (declared gaps at the end of
sections 8.1 and 8.2). Construct-by-construct status:
[`docs/design/selfhost-full-language-coverage.md`](../../docs/design/selfhost-full-language-coverage.md).

**R1 scope added to the self-hosted front end** (the full construct matrix and remaining
gaps are tracked in [`docs/design/selfhost-full-language-coverage.md`](../../docs/design/selfhost-full-language-coverage.md);
the declared gaps are listed at the end of this section): `Float` (`f64`) decimal literals `d.d`, f64 arithmetic
and comparisons; `Bytes` type, `bytes_from_text`, `text_from_bytes`, `bytes_len`, `bytes_get`,
`bytes_slice`, `bytes_concat`, and `bytes_eq` for `eq`/`ne`; `Result<O, E>` with `ok`/`err`
constructors and general `Option<T>` with `some`/`none`; user `enum` declarations with payload
variants, variant constructors (`variant`), and `variant_payload` binders; a general pattern
matcher for wildcard `_`, identifier catch-all, integer, boolean and string (TIR-emission only)
literals, enum variants with binders/`_` payload wildcards, record patterns with ident/wildcard
fields (`scrutinee_field`), `ok`/`err`, and `some`/`none`, including conversion nodes,
conversion relations and failure-path records for `err`/`none`. Array/tuple type syntax and
type JSON are accepted but R1 has no array/tuple expression constructor or element access.
Match block ordering was corrected and the general matcher allocates its join block before arm
blocks (a producer-chosen block-id difference from stage0); R1 programs are verified by
execution agreement, `tir-check`, and byte-identical stage1/stage2 TIR rather than by the
SB-0.1 structural projection, which remains the nine-program SB-0.1 differential check.

**R1 evidence and recorded run (historical R1 landing, 1 January 2027):**

- R1 gate: `python3 tests/selfhost/corpus/run_full_corpus.py` -> pass, **83 of 83 checks**;
  seven positive programs (six native executables: `result_ok_err` 43, `enums` 44,
  `patterns_themis` 35, `patterns_catchall` 42, `float_arith` 42, `option_general` 42; one
  Bytes library `bytes_lib` 42 with a generated C driver) and three negative programs
  (`bad_enum_syntax`, `bad_pattern_syntax`, `unknown_type`) rejected by stage1 (`ERROR:` +
  exit 1, no output) and by the stage0 checker. Results:
  `tests/selfhost/corpus/RESULTS.json` and `RESULTS.md`.
- Canonical suite: `python3 tests/selfhost/run_selfhost_suite.py` invokes the R1 gate with
  `--no-write --json` and merges its checks (`full::` prefix and one
  `full_language_corpus_suite` gate check): at R1 landing (historical) this was pass,
  **189 of 189 checks** = 105 SB-0.1 checks + 83 R1 checks + 1 gate check, generated at
  revision `22e55cbcec079bb6d6bd910e8238a091a8652ee4` (189/189) and the R1 gate record at
  `e2fbb2136a12e33b59c5099ab42aa2b86fc931ac` (83/83). The clean R2 records in section 8.1
  supersede these counts. Results: `tests/selfhost/RESULTS.json` and `RESULTS.md`.
- Fixed-point artifacts at the R1 landing (historical; superseded by the R2 artifacts in section 8.1): stage0-lowered selfhost TIR 5,370,744 bytes
  sha256 `4048a4a337624563d7e56ea068efde0bb7ead6b913857a862d3366890caeb861`; stage1 object
  `7f41706a09a8df2fc8abd9fbb86e2b3acd6065ce3a920f93a20e19074ab33dba`; stage1 self TIR == stage2
  self TIR 5,596,306 bytes sha256
  `9798c614dcc01a996dda70f04a4850c32aeb9e2547f1032a6a6520d30d60718b`; stage2 object == stage3
  object `c68321d2362069ce58ec4dc0521190d3cea782b082bc31778f44e7dbfb35f91c`.
- The compiler source remains in SB-0.1 (so the Themis-authored compiler still compiles its
  own source); the R1 features are accepted from user source and emitted as TIR. The stage0
  Rust seed, LLVM backend, host runtime, `tir-check` and launcher remain unchanged and are not
  self-hosted.

**R1 declared gaps (not full V1 self-hosting):** `const` evaluation; `let` inference; `panic`
and expression statements; multi-effect lists; `arena`/`alloc`; array/tuple constructors and
element access; `move`/`borrow`/`linear`/`atomic`/`slice`/`Region`; capabilities, grants,
attenuation and `entry_grants`; `propagate`/`convert_to` with conversion relations;
traits/impls/generics and monomorphization; `low_level`; `scope`/`task`/`cancel`/`checkpoint`;
`dispatch`/`load`/`unload`; function values/`call_indirect`; `termination`; post-V1 syntax
(`secret`, `declassify`, `refine`, dependent arrays/fn, user effects/handlers/perform/resume,
`detached task`, `impl special`); type/borrow checking; registered diagnostics; source spans
and source maps. Full V1 language self-hosting is not claimed.

### 8.1 R2 full-language extension (published in version 0.2.0)

**Status:** Published in version 0.2.0 (landing commit `791d00d`; clean tracked records at
repository revisions `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` for the canonical suite and
`eb688c745bc1b2e98f20b610c0fa198e910485c8` for the full-language corpus, both with
`working_tree_dirty: false`). R1 and R2 are the additive MINOR promotion from 0.1.0 to
0.2.0 of the SB-0.1 baseline record. Construct-by-construct status:
[`docs/design/selfhost-full-language-coverage.md`](../../docs/design/selfhost-full-language-coverage.md).

**R2 scope added to the self-hosted front end:** `const NAME: type = expr budget N` with a
bounded constant evaluator (Int/Bool/Text literals, `not`/`and`/`or`, i64 arithmetic and
comparisons, text/bool `eq`/`ne`, parentheses; `const` declaration with `value` JSON and
`const_ref` expressions; Float const expressions are rejected); single-level record field
assignment (`obj.field = value`, lowered as field read + `record_literal` rebuild + base
rebind; nested paths are rejected); unannotated `let` inference from the expression type and
`if` inference from the then branch when no expected type is supplied; `panic CLASS expr`
expression/statement for the closed class set with a `panic` instruction and
`external_condition` runtime-check record (`panic_record`, `termination: abort`, program
point); general expression statements parsed with expected type `unit`; multi-effect lists
(`none` or comma-separated closed V1 effect names) with stage0-matching coverage; `arena NAME
alloc heap do ... end` region kind `arena` and `alloc heap T` instructions; tuple type
`(T, T)`/literal `(a, b)` and `array T N`/`array(e1, e2, ...)` constructors (no element read
or tuple destructuring exists in TIR/V1); and stack-depth batching in `parse_items`/`pre_loop`
so stage1 can compile the larger R2 compiler source without exhausting the native stack.

**R2 evidence and recorded run (clean tree, 1 January 2027):**

- Full-language gate: `python3 tests/selfhost/corpus/run_full_corpus.py` -> pass,
  **156 checks**; 14 positive programs (12 native executables: R1's
  `result_ok_err` 43, `enums` 44, `patterns_themis` 35, `patterns_catchall` 42,
  `float_arith` 42, `option_general` 42 and R2's `field_assign` 13, `const_eval` 42,
  `panic_expr` 42, `effects_clock` 42, `let_infer` 42, `tuple_array` 40; two library
  programs: `bytes_lib` 42 and `arena_alloc_lib` 42, each with a generated C driver) and
  eight negative programs (R1's `bad_enum_syntax`, `bad_pattern_syntax`, `unknown_type`;
  R2's `bad_array_size`, `bad_const_type`, `bad_effect`, `bad_field_assign`,
  `bad_panic_class`) rejected by stage1 (`ERROR:` + exit 1, no output) and by the stage0
  checker. Clean record at revision `eb688c745bc1b2e98f20b610c0fa198e910485c8` with
  `working_tree_dirty: false`. Results: `tests/selfhost/corpus/RESULTS.json` and `RESULTS.md`.
- Canonical suite: `python3 tests/selfhost/run_selfhost_suite.py` invokes the
  full-language gate with `--no-write --json` and merges its checks (`full::` prefix and one
  `full_language_corpus_suite` check): pass, **262 of 262 checks** = 105 SB-0.1
  checks + 156 corpus checks + 1 gate check; clean record at revision
  `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` with `working_tree_dirty: false`. Results:
  `tests/selfhost/RESULTS.json` and `RESULTS.md`.
- Fixed-point artifacts (unchanged by the clean re-anchor): stage0-lowered selfhost TIR
  6,882,429 bytes sha256 `dfbb1ae7b328330b43f40831fb484e7fc5528beb5d996c34a19a9b647bd79f37`; stage1 object
  `35b31412d0525390ac2653e73c59d8b59311556f6fefb8b0980505a2dd0678be`; stage1 self TIR == stage2 self TIR 7,162,329 bytes sha256
  `9abdb3504be77f1abb0915672d808634d442261eecaa40e9e9088d6d4a11369b`; stage2 object == stage3 object `6bd135c5f60114c8d2ff143d6faa6a5b1c3ceefd99aec939a8a264d71f2451cd`.
- The compiler source remains in SB-0.1 (so the Themis-authored compiler still compiles its
  own source); the R1/R2 features are accepted from user source and emitted as TIR. The
  stage0 Rust seed, LLVM backend, host runtime, `tir-check` and launcher remain unchanged and
  are not self-hosted.

**R2 declared gaps (not full V1 self-hosting):** `termination abort`; `Region` type/region
parameters; exported `const`; nested field assignment and nested record patterns; `move`,
`borrow`, `linear`, `atomic`, `slice`; capabilities, grants, attenuation and `entry_grants`;
`propagate`/`convert_to` with conversion relations; traits/impls/generics and
monomorphization; `low_level`; `scope`/`task`/`cancel`/`checkpoint`;
`dispatch`/`load`/`unload`; function values/`call_indirect`; post-V1 syntax (`secret`,
`declassify`, `refine`, dependent arrays/fn, user effects/handlers/perform/resume,
`detached task`, `impl special`); type/borrow checking; registered diagnostics; source spans
and source maps. Full V1 language self-hosting is not claimed.

### 8.2 R3 full-language extension (published in version 0.3.0)

**Status:** Published in version 0.3.0 as the MINOR additive R3 extension (landing commit
`27610f6`; R3 working record at repository revisions
`a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3` canonical and `a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3` full-language corpus).
Construct-by-construct status and declared gaps:
[`docs/design/selfhost-full-language-coverage.md`](../../docs/design/selfhost-full-language-coverage.md).

**R3 scope added to the self-hosted front end:** `capability NAME [class]`, exported
capability declarations and `grant NAME at boundary B [audit]` declarations;
plain/`move`/`grant`/`allocator` parameters with `requires` rights on grant parameters;
`capability_grant` at function entry and `capability_derive` for `attenuate NAME { rights }`
(closed rights set); conservative `capability_revoke` only for straight-line, non-composite,
never-referenced derived handles at `ret` of primitive-returning functions (R4 reviewer fix:
no revoke for composite returns, branch/scope-derived, moved/forwarded/accessed handles);
minimal `trait Convert [t]` / `impl Convert for TYPE`
conversion-relation declarations; `propagate` and `convert_to` with declared relations and
path ids; `Region`, `slice`, `linear`, `atomic`, `borrow r [mut]`, `capability`, and
`fn (T, ...) -> R` types; `move` and `borrow r [mut]` expressions; `[region r]` function
lifetime parameters; `atomic(expr)` and `load`/`store`/`cas` with `seq`/`relaxed` tier and
place expressions; function identifiers as `fn_ref` values and fn-typed parameter calls as
`call_indirect`; simple `scope NAME do ... end` regions (fail_fast, 1 ms timeout); and the
module header `termination abort` (and parse/emit of `termination unwind`, TIR-only because
the native backend rejects unwind).

**R3 evidence and recorded run (working tree, 1 January 2027):**

- Full-language gate: `python3 tests/selfhost/corpus/run_full_corpus.py` -> pass,
  **229 checks**; 21 positive programs (19 native executables + two library
  programs with generated C drivers) and 13 negative programs. R3 adds seven native
  positives: `capability_grant`, `conversion_identity`, `move_borrow_linear`, `atomic_ops`,
  `fn_values`, `scope_region`, `termination_clause` (all expected exit 42), and five
  negatives: `bad_capability_right`, `bad_conversion_missing`, `bad_attenuate_unbound`,
  `bad_atomic_place`, `bad_task_scope` (each rejected by stage1 with `ERROR:` + exit 1 and
  no output, and by the stage0 checker). Results:
  `tests/selfhost/corpus/RESULTS.json` and `RESULTS.md`.
- Canonical suite: `python3 tests/selfhost/run_selfhost_suite.py` invokes the
  full-language gate with `--no-write --json` and merges its checks (`full::` prefix and one
  `full_language_corpus_suite` check): pass, **335 of 335 checks** = 105 SB-0.1
  checks + 229 corpus checks + 1 gate check; working record at revision
  `a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3`. Results: `tests/selfhost/RESULTS.json` and `RESULTS.md`.
- Fixed-point artifacts at the R3 working record: stage0-lowered selfhost TIR
  11,326,508 bytes sha256 `8399d3b2c6db0c3897c837370d5eb8659c41656f216ddc2da8dbd810d5e91903`; stage1 object
  `c9866bc657260647cb5083bdd93de2ba88474b0f4edea7654a0f4aad189ba31e`; stage1 self TIR == stage2 self TIR 11,715,822 bytes sha256
  `d1500f84ac3f1603d06f2ccb086b83b78a1e4bada7f693576e8c30e4cc4d8d69`; stage2 object == stage3 object `cf408265a1bd37f79923bd7d163ba6384f7ebc40e59873e7bb88da1490cea634`.
- The compiler source remains in SB-0.1 (so the Themis-authored compiler still compiles its
  own source); the R1/R2/R3 features are accepted from user source and emitted as TIR. The
  stage0 Rust seed, LLVM backend, host runtime, `tir-check` and launcher remain unchanged
  and are not self-hosted.

**R3 declared gaps (not full V1 self-hosting):** scope `task` regions, cancel tokens,
`join` and `checkpoint` statements; non-identity conversion relation execution (the LLVM
backend reports `LLVM-E-CONVERT-UNSUPPORTED`; TIR emission is tested, identity relations
execute); general trait/impl declarations and method tables (only the minimal Convert
relation subset is accepted); capability `entry_grants` module metadata and `audit`
emission; general capability linearity/scope-escape checking; `Region` values and region
escape checks; slice operations; selfhost ownership/borrow/linearity checking; `termination
unwind` native execution; `export const`; `move`/`borrow` of composite/nested places;
`atomic` tiers beyond the tested `seq`; and all R4-R6 items (generics/traits/impls,
low_level, dispatch/load/unload, post-V1 syntax, type/borrow checker, registered
diagnostics, source spans/source maps). Full V1 language self-hosting is not claimed.

### 8.3 R4 bounded full-language extension (working record for version 0.4.0)

**Status:** Bounded R4 working record (landing commit `14f47db`; not yet released; version 0.4.0). R4 lands
`export version 1 const` declarations and export-table entries; `low_level do ... end`
blocks with module/function `low_level` flags and `sym.low_level.<name>` symbols;
`dispatch name(args)` with exported-target validation and incomplete coverage; and
`load`/`unload` statements emitting `unsupported_construct` TIR markers (TIR-checked; the
native backend does not execute them). R4 also folds in the R3 reviewer fixes: conservative
capability revoke (no revoke for composites, branch/scope-derived, moved/forwarded/accessed
handles; `composite_ret`, `branch_derive`), grant `audit:true` and declared-boundary
propagation into grant decl/`capability_grant` (`capability_audit`, audited `process_control`
at boundary `edge`), exported-capability runtime grant (`capability_runtime_lib` library +
C driver), coverage `obligations` emitted `absent` until a real checker, and corrected
`bad_task_scope`/`bad_atomic_place` fixtures. General traits/impls/generics and monomorphization,
forward type references, nested patterns/full match forms and the R3 scope task/cancel/
checkpoint gaps remain for follow-up R4 work; the concrete R4/R5/R6 plan and feasibility
estimates are in
[`docs/design/selfhost-full-language-coverage.md`](../../docs/design/selfhost-full-language-coverage.md)
section 12.2.

**R4 evidence and recorded run (working tree, 1 January 2027):**

- Full-language gate: `python3 tests/selfhost/corpus/run_full_corpus.py` -> pass,
  **296 checks** = 28 positive (25 native + 3 libraries) + 15 negatives; R4
  adds `export_const` (45), `low_level` (42), `dispatch_export` (42), `capability_audit`
  (42), `composite_ret` (42), `branch_derive` (42), `capability_runtime_lib` (library `probe`
  42 via C driver), and negatives `bad_export_const_type`, `bad_dispatch_non_exported`.
  Honest partials: runtime grant is exercised by the library probe; `capability_grant` /
  `capability_audit` exported probes are not invoked from their executables; `termination_clause`
  does not take an abort path at runtime; conversion relation ids are selfhost-local and no
  Convert trait/impl TIR declarations are emitted (no stage0 TIR parity claim); cap linearity
  is an R6 gap. Results:
  `tests/selfhost/corpus/RESULTS.json` and `RESULTS.md`.
- Canonical suite: `python3 tests/selfhost/run_selfhost_suite.py` -> pass,
  **402 of 402 checks** = 105 SB-0.1 + 296 corpus + 1 gate; working
  record at revision `7dcabe65c598a112e613fceb27febfe2c43d463b`. Results: `tests/selfhost/RESULTS.json` and
  `RESULTS.md`.
- Fixed-point artifacts: stage0-lowered selfhost TIR 13,046,965 bytes sha256
  `54eaf8d1bc9a6acd6147c9cc7d845d470cbcd8bfffb597b3a11d0d891b5cf285`; stage1 object `bdc086208fdd5bd3a5f8137add34f0b996cb701511d66c2fffc082799d4e2bab`; stage1 self TIR == stage2 self
  TIR 13,462,357 bytes sha256 `53c568e4864e7ceb22394887fd2405c585d7da12480e32a3802770dbd36180e8`; stage2 object == stage3 object
  `fe52624cee70e869ce8462a5bec1a0d09be2b9cc63479a16e9098cb2b59ea823`.

**R4 declared gaps (not full V1 self-hosting):** general traits/impls, method tables and
generics/monomorphization; forward type references; nested patterns and full match forms;
scope `task`/cancel/`join`/`checkpoint`; native `load`/`unload`; post-V1 syntax; and the R6
tier (selfhost type/borrow/linearity/effects/capabilities checks, registered diagnostics,
source spans/source maps). Full V1 language self-hosting is not claimed.

### 8.4 R5 post-V1 subset and R6.0-R6.6 bounded checker acceptance (published in version 0.6.0; continuation published in version 0.7.0 in section 8.5)

**Status:** Published in version 0.6.0; bounded acceptance evidence and not full V1 self-hosting or a full checker. The R6.6 continuation in section 8.5 is published in version 0.7.0.
R5 accepts `secret T`/`declassify`/`refine T where expr` and erases them to the underlying
TIR type (matching stage0; `post_v1_ifc_refinement` exits 42) and honestly rejects
user effects/handlers, dependent fn/arrays, detached task and `impl special` (stage1 exit 1
no output; stage0 `themis-lower` rejects; four `negative_postv1` fixtures). R6.0-R6.5 adds
`check_program` in `selfhost/compiler.themis` with a separate checker state, env-prefixed
declaration/type tables, span-carrying registered diagnostic JSON (schema 1.2), and a
`--json --check FILE` launcher mode; type/mutability/records/arrays/enums/tuples/patterns,
effect-set inclusion, capability attenuation/scope-escape, `CAP-RIGHT-ABSENT`, the
capability/linear parameter leak, propagation/conversion checks, R6.3 move/use-after-move,
move-of-borrowed, mutable/shared borrow alias and dangling-local-reference checks, R6.4
sibling task access/data-race analysis and R6.5 error-model propagation/conversion cases
are implemented.

**R6.6 bounded slice (added in version 0.6.0):** a new
fragment `selfhost/src/55_r66_traits.themis` adds generic function parameter binding and
call inference (pattern unification over the text type codes, `TYP-CONFLICTING-INFERENCE`
for conflicting bindings, `TYP-UNRESOLVED-INFERENCE` for unbound return parameters),
trait and impl declaration prescan, impl signature conformance after trait generic
substitution (`TYP-IMPL-SIGNATURE-MISMATCH`, including missing/extra methods and effect
mismatch, with the stage0 `Convert`/`convert_err` return exception), trait-bound existence
and satisfaction (`TYP-TRAIT-BOUND-NOT-SATISFIED`), same-module overlap coherence
(`COH-OVERLAP`) with strict `impl special` ordering and generic head unification, and
`TYP-UNKNOWN-TYPE` for impls naming undeclared traits or types. R6.6 diagnostics are
force-appended so independent errors accumulate; emitted codes are deduplicated. The
typecheck corpus is extended from 40 to **59 cases** (9 positive, 50 negative; 36 distinct
registered codes; 5 positive build/run checks and 4 check-only positives).

Acceptance gate: `run_typecheck_corpus.py --themis-check <selfhost-check>` passes **59 of
59** cases on both stage1 and the stage2 fixed-point compiler. Recorded on 2 January 2027
from the working tree at `3daf2d3` plus the R6.6 slice with aggregate source
`selfhost/compiler.themis` sha256
`7f3dba60deea1c365fef6dbd5774753bd35e8ce3aacf37b1aeddb5f9fb3308b5` (369,295 bytes;
seven fragments incl. `55_r66_traits.themis`): stage1 binary sha256
`8a11ab47a34e4c1335265ddf5e779e729ea61d9ba16d2c855ceee6d4742fcda9` (recorded in
`tests/selfhost/typecheck-corpus/RESULTS-selfhost.{json,md}`) and stage2 binary sha256
`63822c6d6fbec3be0e8e458a345886f1ef78d882664c64b2fb3b62d745db7a6f` (same runner with
`--no-build --no-write`, also 59/59 with the five declared positive build/run checks).
Stage1==stage2 TIR is byte-identical (`af024902272ea5813f1fe983f9d16c27e70cd1ebecd468d3de42c83c4e26b2de`,
24,810,615 bytes); stage2==stage3 object is byte-identical
(`dcbc015eef8aa4c8632b57dfb6cc964e4ed2836c7efdc0cbb8f1932d43e13ff8`). Generated
bootstrap binaries are not committed; the hashes identify the evidence run and are not a
reproducible-build promise. The stage0-oracle record is
`tests/selfhost/typecheck-corpus/RESULTS.{json,md}`.

**Declared R6 limits:** this is acceptance-corpus coverage, not a full checker claim.
General region/lifetime inference and escape, task/join escape, conversion
ambiguity/chains/blankets, panic classification, `COH-ORPHAN` (requires a multi-module
build; single-source selfhost check has no foreign module), `COH-GEN-OVERLAP` (stage0
generation-reload API, never emitted by single-source `themis-check`), trait/impl method
body checking, generic record/enum types, monomorphization caps, const-evaluation budgets,
diagnostic-text/exact-span parity and TIR spans/source maps remain open. The corpus
compares codes, categories, registry validity, span presence and positive build/run, not
diagnostic text or exact span byte/line values. Reviewer R4 fixes are recorded in the
public coverage matrix section 11A (scope_name injection with `scope_branch`, real runtime
grant init/class assertion in `capability_runtime_lib`, low_level call isolation,
corrected negatives, dispatch export pre-scan with `dispatch_forward`, executable
`composite_ret`/`branch_derive`, TIR-only revoke/load-unload fixtures, documented
conservative revoke and coverage heuristic).

**R5/R6 evidence (published in version 0.6.0; clean records, 2 January 2027):**
full-language gate **340/340** checks (clean at `b4e198f9a0e5fc9e96da701474076ecb307bbe16`,
`RESULTS` committed at `87dc24e`); canonical suite **447/447** checks = 105 SB-0.1 +
340 corpus + 1 generator check + 1 gate (clean at
`f9b935e987ca49cc007803231638bec5d066f997`, `RESULTS` committed at `0ae29f0`);
workspace bridge **16/16** checks (clean at `0ae29f0fdccd65ddac9710a2f91439831c91322a`,
`RESULTS` committed at `b4e198f`); R6 checker **59/59** on stage1 and stage2
(`tests/selfhost/typecheck-corpus/RESULTS-selfhost.*`).
Host runtime/ABI boundary is ABI **0.6.0** with **69** closed host runtime symbols and
149 bindings in `std/host-bindings.json`; TIR 0.0.10 acceptance for per-module external
references is stage0-only (selfhost output remains deterministic canonical 0.0.9). Full
R5/R6 details and remaining gaps are in the public matrix sections 11A and 12.2. Option A
source composition: `selfhost/src/` fragments + `ORDER.txt` + `_template.themis` generated
by `scripts/build_selfhost.py` (`--check` in both runners); aggregate sha256
`7f3dba60deea1c365fef6dbd5774753bd35e8ce3aacf37b1aeddb5f9fb3308b5` (369,295 bytes;
the pre-R6.6 record was `12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`,
321,855 bytes).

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
`THEMIS_RESOURCE_MEMORY_LIMIT_BYTES`; with no flags the runtime default policy is used:
jobs = min(usable cores, floor(0.85 * total online cores)), memory = min(available,
floor(0.85 * total RAM)). The launcher mirrors the effective memory limit in its local
watchdog (or 85% of total RAM when only the runtime policy is known) and defaults wall
time to 600 s; Linux sets `RLIMIT_AS` plus the watchdog, while macOS rejects finite
`RLIMIT_AS`/`RLIMIT_RSS` with `EINVAL` and uses a 20 ms `RUSAGE_SELF` watchdog (exit 125;
SIGALRM exit 124). `THEMIS_SELFHOST_MEMORY_LIMIT_MB` (0 disables only the local watchdog),
`THEMIS_SELFHOST_TIMEOUT_SEC`, `THEMIS_SELFHOST_REPORT=1` (peak RSS/elapsed) and
`THEMIS_SELFHOST_ALLOC_STATS=1` (allocator byte/bucket diagnostics) remain available.
The runtime allocation ledger is indexed by allocator so `release_allocator` is linear
rather than scanning every live record per arena destroy. Runner stage1/stage2/stage3
builds pass `--host-bindings std/host-bindings.json`; the gates were run with
`--memory-limit 3072 --jobs 2`. Clean first-slice R6.6 fixed point (0.6.0): stage1==stage2 TIR sha256
`af024902272ea5813f1fe983f9d16c27e70cd1ebecd468d3de42c83c4e26b2de` (24,810,615 bytes);
stage2==stage3 object sha256
`dcbc015eef8aa4c8632b57dfb6cc964e4ed2836c7efdc0cbb8f1932d43e13ff8`; stage1 lowered TIR
`9c2d0cf432cf77e0d14226fc96b5ed8e3265d318477a70d52ac128fdcb1ed0fd` (24,100,669 bytes);
stage1 object `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391`.
The pre-R6.6 fixed point was TIR `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d`
(22,917,571 bytes) and object `d78e17175dbe7a998b4875e5f7ad997af25f76c896e1011f919c5e59fcf050a6`,
with stage1 lowered TIR `232e51b13691d26ab54a168d68189fda536e1712395c23674ce6d781483d465d`
(22,259,585 bytes) and stage1 object `5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169`.

Memory and compile-time evidence: the earlier allocator-indexed re-measure (with the
allocator-indexed resource ledger, `--memory-limit 3072 --jobs 2`, pre-R6.6 TIR sha256
`adfd1b66...`) recorded stage1 **2,034,991,104 bytes peak RSS / 12.778 s** and stage2
**2,035,040,256 bytes / 12.602 s**. The optimized host-runtime archive baseline at clean
revision `a6963c1` (`tests/runtime-perf/BASELINE.md`) records stage1 self-compile
**11.85 s / 2.03 GB RSS** with the same pre-R6.6 TIR and byte-identical TIR between opt0 and
opt2 archives. The Option A aggregate is regenerated from `selfhost/src/`; real modules and
a self-contained backend plan are tracked in [the self-contained backend plan](../../docs/design/selfhost-self-contained-backend-plan.md).

**Workspace bridge (stage-5 preparation):** `tests/selfhost/run_workspace_suite.py`
uses stage0 `themis-build --workspace tests/selfhost/workspace --check --emit-merged-source`
to resolve the import graph and emit one canonical linked single module, then compiles
that module with stage1 and stage2. Clean recorded result: 16/16 checks at revision
`8c9c5846deee7bdcaa150274448385dbf29dbee4` (`RESULTS` committed at `97067b4`); stage0
emitted 999 bytes of merged source; workspace stage1==stage2 TIR sha256
`1931b3ddff92484e71846b1053e6d6be096c23c3e19944fdc6f140eca994e796` (9,238 bytes), native
exit 42. This is a bridge only: the selfhost parser does not yet consume `import`,
qualified names or interface records; stage0 remains the module resolver until the
per-module interface driver and selfhost import support land.

### 8.5 R6.6 continuation slice: multi-module orphan/coherence, impl bodies, generic nominal types (published in version 0.7.0, 2 January 2027)

**Status:** Published in version 0.7.0 (commit `79a8e95`); extends the bounded R6.6
slice without changing stage0, TIR, LLVM or the registry. It adds:

- multi-module source bundle mode: `check_program` prescans all concatenated module
  headers/items, then runs build-wide declaration/coherence checking and per-module
  checking; traits/records/enums carry ownership tags and impls store their owner module
  id. `COH-ORPHAN` is emitted at the impl span when the trait is declared, the `for`
  type is known, and neither the trait owner nor any `rec:`/`enum:` type named in the
  `for` type is owned by the impl module; cross-module `COH-OVERLAP` and
  `TYP-IMPL-SIGNATURE-MISMATCH` still run. The selfhost CLI still takes one source path;
  multi-module corpus cases concatenate the files into a temporary bundle for the
  selfhost checker while stage0 receives the original per-file inputs;
- trait/impl method-body checking in `ck66_check_impl_item` with impl and method
  generics in scope (return/effect and existing body diagnostics);
- generic record/enum declarations (`[t]` before the body), generic nominal type
  arguments (`box<Int>`, `opt<box<Int>>`, multi-argument forms) with
  `TYP-ARITY-MISMATCH`, instantiated field access/literals/assignment/placement,
  payload-driven and expected-type generic enum constructor inference, instantiated
  variant pattern payloads, nominal enum unification, structural record unification
  with substituted fields, and matching of generic impl heads such as
  `impl [t] stamp for box<t>` against `box<Int>`;
- structural record field-unification fix (all fields of both lists) and force-appended
  pattern/exhaustiveness accumulation so a wrong generic-enum variant pattern reports
  both `TYP-PATTERN-MISMATCH` and `TYP-NON-EXHAUSTIVE-MATCH` like stage0.

**Evidence (published in version 0.7.0; commit `79a8e95`):** the typecheck corpus is
**81 cases** (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 built+ran,
11 check-only positives). Stage0 oracle **81/81** (5 built and ran, 11 check-only);
selfhost stage1 **81/81** and stage2 **81/81** (5 built and ran, 11 check-only; stage2 run
with `--no-build --no-write`). Full-language corpus **340/340**; canonical suite
**447/447** (105 SB-0.1 + 340 corpus + 1 generator check + 1 gate) with
`--memory-limit 3072 --jobs 2`; clean records: canonical 447/447 at `ab1bddb` clean (`RESULTS` committed `8c9c584`), full-language corpus 340/340 at `97067b4` clean (`RESULTS` committed `c9c4770`), workspace bridge 16/16 at `8c9c584` clean (`RESULTS` committed `97067b4`).
Option A aggregate `selfhost/compiler.themis` sha256
`368c66d81238aa7850672370659d8fcab7859246c78ab171ece3cf1cade7f45a` (385,620 bytes; seven
fragments incl. `55_r66_traits.themis`); stage1 binary sha256
`5c4f423a6daf27f611ed0983ad9ca4b22174cdbf90f10f8141d26414c18cf33e`; stage2 binary sha256
`6820a7c0b646c98234b36ab94ba8c0f235376f30568ec53fb8ff56ab1dd35116`; stage1==stage2 TIR
sha256 `4b6c87a6b02f1309f148966a378d87236eeacebe3e45c84b7742cafdf315dd7f`
(25,480,539 bytes); stage2==stage3 object sha256
`d14f5702762fb4fb3f5a22b4a8d73e3de3c69fe3ef29b2b7f95c0ae9866d430f` (14,476,520 bytes);
stage1 lowered TIR `d1b3398e79aa684a8ff21717044c9cb5fb702babb5df74f0871b801ba685130b`
(24,752,691 bytes); stage1 object
`b40a2cea7920c6f67eb7ceaae83a7299b2037cbe23445f36854ddec2f57af2c6`. Generated binaries
are not committed; hashes identify the evidence run and are not a reproducible-build
promise. The tracked `tests/selfhost/RESULTS.*`, `tests/selfhost/corpus/RESULTS.*` and
`tests/selfhost/workspace/RESULTS.*` records were refreshed on clean trees and contain
the clean evidence: canonical **447/447** at `ab1bddb` (`RESULTS` committed `8c9c584`),
full-language corpus **340/340** at `97067b4` (`RESULTS` committed `c9c4770`), and
workspace bridge **16/16** at `8c9c584` (`RESULTS` committed `97067b4`). The typecheck
corpus `RESULTS*.json/md` records are committed with this slice at `79a8e95` (aggregate
sha256 `368c66d8...`). See `docs/design/selfhost-full-language-coverage.md` section 11C and
`docs/design/selfhost-typecheck-plan.md` section 3.6.

**Declared gaps:** R6.0-R6.5 and the expanded bounded R6.6 slice pass the 81-case
acceptance corpus (including R6.3 ownership/borrow, R6.4 data-race, R6.6
trait/impl/coherence/generic families, multi-module orphan/overlap, impl bodies and
generic record/enum types) and the stage1->stage2->stage3 fixed point, but
`COH-GEN-OVERLAP` (generation reload), monomorphization caps, const-evaluation budgets,
forward nominal type declarations, cross-module duplicate names/imports/interface tables,
match-arm context-dependent diagnostic codes, diagnostic text/exact-span parity, full
registered-diagnostics parity, TIR spans/source maps (stage0 Rust/LLVM changes), broader
borrow/region/atomic/task models beyond the bounded acceptance model, and full checker
acceptance on the compiler source itself remain open. General traits/impls/generics beyond the bounded model, native
load/unload, scope tasks/cancel/checkpoint and post-V1 runtime are not landed. Full V1
language self-hosting is not claimed.

### 8.6 R6.7 slice: diagnostic parity, per-file spans and TIR span-table sidecar (published in version 0.8.0, 2 January 2027)

**Status:** Published in version 0.8.0 (commit `cb43d78`); extends the bounded R6.6
record with the R6.7 slice. Section 8.5 retains the published 0.7.0 history and section
8.4 retains 0.6.0 history.

**Diagnostic parity and per-file spans**

- Diagnostics now carry the stage0 fields `actual`, `category`, `code`, `constraints`,
  `expected`, `related`, `remediation`, `rendered`, `schema_version`, `severity`, `span`
  and `subject` (the selfhost-only `message` field was removed). `ck_diag_add` emits
  default structured fields (`expected: []`, `constraints: []`, `related: []`,
  `remediation: null`, `subject: null`, `actual` = internal message) and stage0's
  `line L:C: CODE: found <actual>` rendering; `ck7_diag_rich` emits exact per-code
  `expected`/`actual`/`constraints`, stage0 rendering
  (`line L:C: CODE: expected <joined " or ">, found <actual>`) and exact spans.
- 19 single-file negative fixtures in `tests/selfhost/typecheck-corpus` are marked
  `"parity": "exact"` with full `expected_diagnostics` captured from stage0; the runner
  compares the whole diagnostic list (fields, related/remediation/subject, rendered text
  and seven-field spans) on stage0 and selfhost runs. They cover 10 codes: `TYP-MISMATCH`,
  `TYP-RETURN-MISMATCH`, `TYP-UNKNOWN-FIELD`, `TYP-PATTERN-MISMATCH`,
  `TYP-NON-EXHAUSTIVE-MATCH`, `TYP-TRAIT-BOUND-NOT-SATISFIED`, `TYP-UNKNOWN-TYPE`,
  `TYP-ARITY-MISMATCH`, `TYP-IMPL-SIGNATURE-MISMATCH` (extra method) and
  `TYP-CONFLICTING-INFERENCE`.
- Multi-module bundles use `// @themis-file <path>` comment markers. The checker maps
  bundle offsets to per-file byte/line/column and `file` (`@modmap` env key, bounded
  integer parsing, one entry per module); the corpus runner passes a marked bundle for
  every selfhost check and the matching repo-relative paths to stage0. All 5
  multi-module negative fixtures match stage0's seven-field spans exactly
  (`"span_parity": true`). Direct selfhost CLI commands without markers still use
  `file: <selfhost-check>` and raw offsets.
- The duplicate trait/impl bound-existence diagnostic was removed in favour of one
  `ck66_gparams_check` result at the bound span; impl bounds use `ck66_gparams_check`.
  Return-position match arm mismatches now report `TYP-RETURN-MISMATCH` (via the
  `@mcode` return context) with stage0 expected/actual/spans, closing the residual
  `TYP-MISMATCH` code gap for return matches; non-return contexts keep `TYP-MISMATCH`.
  The gap fix was verified against stage0 ad hoc; the corpus stays 81 cases (no new
  fixture was added).

**TIR function-span sidecar (`themis.selfhost_span_table.v1`)**

- `selfhost/launcher.c` accepts `--span-table PATH` in compile mode (rejected with
  `--check`), opens a fifth file-backed sink, passes its handle as the last
  `compile_program(..., out_checks, out_span)` argument, closes and atomically renames
  the sidecar with the TIR output, and cleans up on failure. The worker stack was raised
  from 64 MiB to 128 MiB for the larger R6.7 compiler state/code on the self-source; TIR
  bytes are unchanged with and without `--span-table`.
- Schema: `schema_version` `"1.0"`, `record_kind` `"selfhost_span_table"`, `producer`
  `"themis-selfhost"`, `tir_schema_version` `"0.0.9"`, `module_id`, `source_revision`
  (`selfhost-sb0.1:<module_id>`) and `rows`. Each row is
  `{tir_node_id, node_kind, display_name, byte_start, byte_end, line_start, line_end,
  col_start, col_end}`; `tir_node_id` is `fN` matching `module.functions[].id`,
  `node_kind` is `"function"`, and the span runs from the `fn` keyword through the
  closing `end`. TIR 0.0.9 remains span-free and canonical TIR hashes are unchanged.
- `tests/selfhost/typecheck-corpus/check_span_sidecar.py --tir TIR --sidecar SIDECAR
  [--source SOURCE]` validates exact record/row keys, metadata against the TIR, row
  count/order/ids/display names against `module.functions`, span bounds and line/column
  recomputation, and `fn`...`end` slices; it prints deterministic JSON and exits non-zero
  on failure. `tests/selfhost/run_selfhost_suite.py` passes `--span-table` for stage1
  and stage2 self-compiles and validates both sidecars inside the existing self-compile
  and TIR byte-identity checks (canonical check count stays 447).

**Evidence (S38 Patch A clean re-record; current, 2 January 2027):** S38 Patch A
(commit `8536f7a4`, `selfhost/src/50_checker.themis` 113,621 B sha256 `80c96fab...`)
fixed rich `check_program` safety on malformed input: a `ck_stmts` progress guard,
`ck_string` unterminated-string diagnostic plus advance past the line (no rewind),
`ck_atom` unknown-token diagnostic plus advance 1, and `ck_let` missing-`=` diagnostic.
`examples/invalid.themis` -> clean JSON `ok:false` `SYN-EXPECTED-TOKEN`;
`tests/selfcontained/option_a/neg_string_unterminated.themis` ->
`SYN-UNTERMINATED-STRING`; generated `ret @` -> `SYN-DISALLOWED-TOKEN`; `ret =` ->
`SYN-EXPECTED-EXPR` (exit 0, no SIGSEGV). The S37 root cause was infinite `ck_stmts`
recursion on the 8 MiB stack, not codegen. `compile_program` is unchanged
(`ERROR: SYN`, exit 1, no output) and valid-module TIR is unchanged. Typecheck corpus
**81/81** on stage0, stage1 and stage2 (16 positive, 65 negative; 5 built and ran, 11
check-only; 19 exact parity + 5 span parity; no manifest or expectation change);
full-language corpus **340/340**; canonical suite **447/447** (105 SB-0.1 + 340 corpus
+ 1 generator check + 1 gate) with `--memory-limit 3072 --jobs 2`. Current S38
artifacts: Option A aggregate `selfhost/compiler.themis` sha256
`c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679` (406,185 bytes /
6,257 lines / 860 declarations; seven fragments); stage1 binary sha256
`7c512a9c4fea374ee2f0351fefc38ad1d3ab5103c2d4ab544096376718d49793`; stage2 binary
sha256 `a58cb30b2413a99b5707ce586530dc2f8f8ca2aba4a4a96db88930e165568b83`;
stage1==stage2 TIR sha256
`524844096f8da46f92d762f7b1abc55e22c3ee58114a2bdeb7cbc58b10e8f63f` (26,433,726
bytes; `tir-check` digest
`227ced8d3a6f392ac9a7dff58f489dfebbaea57e3415b47cf8bf3d075121063d`);
stage2==stage3 object sha256
`437bbb179380908f2791bdc435b0c956f98e229c1a7dcf5e444de34beffe7877` (15,058,168
bytes); stage1 lowered TIR
`7989b7989d6f858f0cb605a1e79b28a9d0d553de52bafad069f845719c296b41` (25,692,732
bytes); stage1 object
`dda1c8a7f7e856f7c4859c2d2b8935ad37b142a1ef74fa9572eca7290d62dbdf`; self-compile
span sidecar 860 rows, 149,416 bytes sha256
`d0d68caf35a0f3ffc2ecf69093ece1d619970bc47cb4920fa8025e7343cb6453`
(stage1==stage2 byte-identical; `check_span_sidecar.py` `ok: true`, 860 rows on both).
Clean records: canonical **447/447** at `8536f7a4` (`RESULTS` committed `27b7f361`),
workspace bridge **16/16** at `400394e4` (`RESULTS` committed `c06713de`) and
full-language corpus **340/340** at `3fe125aa` (`RESULTS` committed `0afbae6f`); the
canonical/corpus/workspace records are clean-tree runs and the typecheck selfhost
evidence was measured with the S38 stage1/stage2 binaries built from the `8536f7a4`
source (stage1 run at clean `c06713de`, stage2 at clean `3fe125aa`). Clean S38 run
conditions: canonical 358.54 s, stage1 self-compile peak RSS 1,913,847,808 B / 29.627 s,
runner max RSS 2,477,031,424 B, preflight free 62% / swap 1,414.06 MB / load1 2.71;
corpus 197.66 s, stage1 self-compile peak RSS 2,477,080,576 B / 28.728 s, runner max
RSS 2,477,096,960 B, preflight free 57% / swap 1,390.06 MB / load1 3.14; workspace
77.25 s, max RSS 2,475,425,792 B, preflight free 59% / swap 1,390.06 MB / load1 3.51;
swap never grew and no child was killed by a signal. Generated binaries and sidecars
are not committed; hashes identify the evidence run and are not a reproducible-build
promise.

**Pre-Patch-A 0.8.0 published evidence (history; old 404,716-byte source):** typecheck
corpus **81/81** on stage0, stage1 and stage2 (16 positive, 65 negative; 5 built and
ran, 11 check-only; 19 exact parity + 5 span parity); full-language corpus **340/340**;
canonical suite **447/447** (105 SB-0.1 + 340 corpus + 1 generator check + 1 gate) with
`--memory-limit 3072 --jobs 2`. Option A aggregate `selfhost/compiler.themis` sha256
`145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346` (404,716 bytes; seven
fragments); stage1 binary sha256
`2c683d29dc16886c73b89079ed2b3cc08456df92d6f6b8b9e0ff5dcc6c5e8346`; stage2 binary sha256
`c1e2c57dbdf3165ded3c54248a11b710ade52663ee0eb578fa178e245aee6dd2`; stage1==stage2 TIR
sha256 `aea6d736b43050792df21fbdb1f76f632fcd06c81dc6cc9b7615806858d10bd2`
(26,397,790 bytes); stage2==stage3 object sha256
`581d83e0719f5a0058998e9ff9d69d6c730c111ddd2957a8374f27e0f9432e1f` (15,025,832 bytes);
stage1 lowered TIR `7af9345881335be0864597cc256a8c9ebe0c5366d9eb8f76abf2a7a032c1581c`
(25,657,894 bytes); stage1 object
`1991c50d32a91fded2cfb414e36836b8b0e646eb4a6b3a93c5e263510b0efb1d`; self-compile span
sidecar 860 rows, 149,416 bytes sha256
`e356442d9fb465a5e2b12832179eae14264d6ce1cb1568bd86c5ade0d008e81c`
(stage1==stage2 byte-identical). Clean 0.7.0 records: canonical **447/447** at
`9830f5c543e49dfe1272edea46907fc02239dbc0` (`RESULTS` committed `6c64aa8`), workspace
bridge **16/16** at `6c64aa8508908ef05c6eef267df72c22612d3807` (`RESULTS` committed
`1daf7a2`), and full-language corpus **340/340** at
`1daf7a299bf9af43d373a4963581f7795c9cc732` (`RESULTS` committed `20decc6`). The
pre-Patch-A TIR `aea6d736...` reproduces only the old 404,716-byte source; the S38
values above are the current measured records.

**Declared gaps of the R6.7 slice:** exact diagnostic parity covers the 19 marked
fixtures/10 codes and exact span parity the 5 multi-module negatives; the remaining 62
cases carry default structured fields and only code/category/registry/span-presence
checks, and diagnostic array ordering is not yet sorted by stage0's
`(file, start_byte, end_byte, code)` key. The sidecar maps functions only (`fn`..`end`),
not blocks, instructions, terminators, declarations, exports or runtime checks; it is a
separate selfhost record, not the ABI `themis.span_table.v1`, with no ECMA-426
generated-line map or DWARF projection and no stage0/LLVM tooling integration.
`COH-GEN-OVERLAP`, monomorphization caps and const-evaluation budgets, forward nominal
declarations, multi-module interface/import resolution and full checker acceptance on
the compiler source remain open. Full V1 self-hosting is not claimed.
