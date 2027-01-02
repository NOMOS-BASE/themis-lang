# Option A — compact self-compiling C1 compiler (plan)

**Status:** plan + **Slice S1 landed** (runtime substrate: file I/O, mutable
byte buffer, Text content equality; probes passed and audited). S2 (stage0-
seeded C0' harness) is next. **No C1/C2/C3 claim.**
**Date:** 2 January 2027. Owner-approved direction after v0.7.0.
This note is about the new *self-contained* compact compiler ("Option A (C1)").
It is unrelated to the older R6 build-time fragment composition that is also
called "Option A" in `selfhost/src/ORDER.txt` (that compiler emits TIR for the
legacy backend; it is not self-contained and is far too large for C1).

## 1. Goal

Reach a real `C0 -> C1 -> C2 -> C3` fixed point where `C1`, `C2`, `C3` are
byte-identical, Tier A0 clean (dyld + LC_MAIN + ad-hoc signature; no
`LC_LOAD_DYLIB`, no undefined symbols, no stage0/LLVM/clang/libSystem/host
runtime) and pass `scripts/audit-selfcontained.py` and
`scripts/run_selfcontained_chain.py` in stripped environments. Then use the
self-hosted `C1` as the bootstrap for the full compiler.

Non-goals for C1: the full Themis language, full diagnostics, TIR 0.0.10
parity, package/import support, optimisations, generics/traits. The C1 compiler
needs to compile its own source (the Option A subset) correctly and
deterministically; the full compiler is developed *with* C1 afterwards.

## 2. Bootstrap loop (the key decision)

The starting seed `C0` is the **stage0-built executable of the Option A
compiler source itself** (stage0 `themis-build` + clang + a small host runtime
binding for the source's runtime stubs; exactly the allowed "C0 may be
stage0/clang-built seed" role). The seed build links libSystem because
stage0/clang links the host runtime; `C0`'s audit is non-gating in the chain.

```
Option A source S (Themis, subset)
        | stage0 themis-build + host-runtime bindings   (bootstrap only)
        v
C0'  (stage0/clang-built Option A compiler; non-gating)
        | C0' runs its own Option A codegen G on S
        v
C1 = G(S)  (self-contained Tier A0; C1 contains G, compiled by G)
        | C1 runs G on S
        v
C2 = G(S)  -> C3 = G(S)   ; require C1 == C2 == C3
```

Why this loop:

- The existing b15b8fd driver C0 cannot compile any real compiler: its fixed
  layout allows **6 functions, 16 blocks/function, 384 B/block, 48,128 B code,
  500 value ids/function, 16 KiB string pool**. The current compiler source
  alone measures 377 functions / 2,559 blocks / max 46 blocks per function /
  max 850 value ids in a function / 3,012,388 B TIR. Raising those caps in the
  old generic TIR emitter is possible but is not required for Option A: the
  compact compiler emits its own layout with its own codegen.
- `C0'` and `C1` are the same source S with the same deterministic codegen G.
  The fixed point is then a determinism check, not a "two different codegens
  must agree byte-for-byte" problem. The only cross-implementation obligation
  is that the **host runtime bindings used by C0'** and the **target runtime
  helpers emitted by G** have the same observable semantics (read/write file,
  memory load/store, Text equality, allocation, argv, Text concatenation,
  exit). Conformance is tested by running C0' and C1 on the same inputs and
  comparing outputs, then by C1 == C2 == C3.
- The current C0 driver, the b15b8fd tests, the TIR-mode subset and the
  extended source subset stay green and unchanged; they remain the reference
  implementation for target layout, runtime helper words, SHA-256 and the
  Mach-O/CodeDirectory writer. Nothing in this plan requires changing their
  caps.

The chain is invoked with `--c0 <stage0-built option_a compiler>` and
`--source <Option A source>`; `--stage0` records the stage0 tools used to build
C0'. Only real chain output with `ok: true`, C1/C2/C3 byte-identical and
gating audits passing is claimed as C1/C2/C3.

## 3. Option A source subset (A-0)

The compiler source S and the language S accepts are the same subset, grown
in slices. Start from the current extended C0 subset and add two things that a
compact compiler actually needs:

- **Loops:** `while cond do ... end` (statement form; `break` optional later).
  Rationale: the extended frame is 12 KiB; per-byte recursion over a 64–100 KiB
  source would exhaust an 8 MiB stack. Loops keep recursion depth proportional
  to expression nesting, not source length. (The compact codegen also uses
  small per-function frames; see §4.)
- **Runtime primitives as declared `rt_*` stubs** (semantics fixed, both in the
  host bindings for C0' and in the target runtime helpers emitted by G):
  - `rt_read_file(path: Text) -> Text` — read whole file (empty on failure);
  - `rt_write_file(path: Text, data: Text) -> Int` — write whole file, return
    bytes written (0 on failure);
  - `rt_text_view(ptr: Int, len: Int) -> Text` — view raw memory as Text
    (no copy) so the compiler can build an image in a byte buffer and write it;
  - `rt_load8(ptr: Int, off: Int) -> Int`, `rt_store8(ptr: Int, off: Int, val: Int) -> Int`
    — mutable byte buffer access (the generated image/code buffer);
  - `rt_text_eq(a: Text, b: Text) -> Bool` — Text content equality;
  - existing `rt_alloc`, `rt_write`, `rt_argc`, `rt_argv`, `rt_exit` and
    `text_len`/`text_concat`/`text_slice`/`text_byte_at`/`byte_text`
    builtins; Text `eq`/`ne` lower to content equality (`teq`/`tne`).
- Records, Int/Bool/Text, `let`/assignment, expression `if`, `and`/`or`,
  `add`/`sub`/`mul`/`div`/`rem`, comparisons, bitwise builtins, simple `match`
  forms and Text params/returns are already in the extended C0 subset and are
  kept. Not in A-0: enums/arrays/bytes/tuples, generics/traits, imports,
  closures, full match, arbitrary statement `if`, `break`/`continue`,
  non-ASCII identifiers, multiple statements per line.
- A-0's **accepted** language starts as a small core (`module`/`fn`/records,
  Int/Bool/Text, let/assign/while, if, arithmetic/comparison, calls, text
  builtins, runtime primitives) and grows until it accepts S itself. S is
  written in A-0 only; no construct is added to S until the compiler accepts it.

## 4. Compiler architecture (single source, stage0-seedable)

1. **CLI (`themis_main`)**: `compile <source> -o <output>`; argv from
   `rt_argc`/`rt_argv`, source via `rt_read_file`, output via `rt_write_file`.
2. **Buffer layer**: `rt_alloc` a byte buffer (image sized by layout), write
   bytes/words with `rt_store8` (plus small `put32le`/`put64le` helpers built
   from `rt_store8` and bitwise ops); no per-instruction Text concatenation.
3. **Front end**: byte scan over the source Text (`text_byte_at`/`text_len`)
   with a recursive-descent parser. Two passes over the function declarations:
   pre-scan builds a function table (name, parameter count/types, result type),
   record table (field names/types/offsets/sizes) and assigns function ids;
   then parse each function body and emit code immediately (single pass over
   the body with backpatching of branch/frame values). Parse state is carried
   in records (`sf_st`-style) — the same technique as the current front end,
   reduced.
4. **Codegen G (direct AST -> ARM64, fixed-slot layout reused from b15b8fd)**:
   - code area: fixed 384 B block slots; function `fid` occupies
     `STRIDE = 32` slots at `16 + fid*32`, block `b` at `16 + fid*32 + b`;
     runtime slots 0–15; `MAX_FUNCS = 128` → `16 + 128*32 = 4112` slots
     (1,579,008 B code area); image ≈ 1.6 MiB (plus 32 KiB pool and signature);
   - branch/call offsets are computed from slot numbers
     (`slot*384 + offset_in_block - current_pc`), so forward calls need only
     the pre-scanned function id; branches within a function use the fixed
     block slots (each block padded to 384 B);
   - values: 16-byte slots (`v*16`) in a per-function frame; Int/Bool 8 B,
     Text `{ptr,len}`, records as heap pointers (bump allocator in the `x19`
     state page, 256 MiB mmap at startup, as in ext mode); `let`/branch
     arguments copy both words;
   - ABI: arguments in `x0..x7` (A-0 functions keep ≤8 parameters — records can
     bundle more), Text arguments by slot address, Text results in `x0`/`x1`,
     records/scalars in `x0`; no spill area needed if ≤8 params;
   - **per-function frame size** = round16(16 × (max value id + 1)) computed by
     backpatching the prologue after the body (or a safe fixed 2–4 KiB frame in
     the first slices); loops keep recursion shallow. (The old 12 KiB fixed
     frame is not used by G.)
   - statement/expression codegen is deliberately simple (load operands, operate,
     store result; no optimisation). The same rules are what C1's G executes.
5. **Image builder**: port the proven Mach-O/segment/CodeDirectory/SuperBlob
   logic from `macho_emit.themis` (parameterised: image size ~1.6–2 MiB,
   pages = image_size/4096, signature size = 88 + pages*32 etc.), with
   SHA-256 over the image pages computed from the byte buffer (`rt_load8`).
   Header/cmds and runtime helper code are fixed byte blobs written into the
   buffer at fixed offsets; runtime slots: startup, write, read_file,
   write_file, alloc, concat, argc, argv, exit, text_byte_at, text_slice,
   byte_text, text_eq, etc. Startup initialises `x19` state and the 256 MiB
   bump heap, then calls `themis_main`.
6. **Self-hosting closure**: S contains G, SHA-256, the image builder, the
   parser and the runtime blobs. C0' = stage0-built S. `C0' compile S -o C1`,
   then `C1 compile S -o C2`, `C2 compile S -o C3`; require C1 == C2 == C3.

### Budget vs current caps

| Item | Current b15b8fd C0 driver | Current compiler source | Option A target |
|------|---------------------------|--------------------------|-----------------|
| functions | 6 | 377 | ≤128 (design cap; start smaller) |
| blocks/function | 16 | max 46 (36 fns >16, 4 >32) | ≤32 (design cap) |
| block size | 384 B | — | 384 B |
| code area | 48,128 B | — | ~1.58 MB (16+128*32 slots × 384 B) |
| max value id/function | 500 | max 850; p99 266; 2 fns >500 | ≤500 (each function written small) |
| pool / input | 16 KiB / 1 MiB | source 167,498 B | 32 KiB / 1 MiB |
| frame | 8 KiB / 12 KiB fixed | — | per-function few hundred B–4 KiB (backpatched) |
| recursion | stack-limited by 12 KiB frames | — | loops in A-0 + small frames |

Measured on the current 167,498 B combined driver source (stage0
`themis-lower --json`): 3,012,388 B TIR, 377 functions, 2,559 blocks, max 46
blocks/function, 14 records, max 14 parameters, per-function max value id
p50 19 / p90 77 / p99 266 / max 850. The current source is therefore far
outside the old driver's caps, and even the compact compiler is expected to be
well above 6 functions/48 KiB — hence C0' is the stage0-built compact compiler
(§2), not the old driver, and G owns the compact layout.

## 5. Reuse vs port/reduce

Reuse (port/adapt into S or into the small host-binding seed):

- runtime helper instruction words and semantics from `macho_emit.themis`
  (slots 1–9: write, alloc, concat, argc, argv, exit, text_byte_at,
  text_slice, byte_text), plus the new read/write-file, text_eq and memory
  primitives;
- Mach-O header/load-command bytes, segment/section layout, CodeDirectory /
  SuperBlob structure and `sha_*` SHA-256 from `macho_emit.themis` (adapted to
  the larger image and byte-buffer source);
- fixed-slot layout, branch/call offset arithmetic and extended value/ABI
  conventions from the current emitter;
- line/byte scanning, Text slicing/quoting and state-record techniques from
  `selfhost/selfcontained/frontend.themis`;
- `.themis` source front end behaviour (records, assignments, Text ABI,
  `text_slice`/`text_byte_at`/`byte_text`, `match` identity forms) as the
  reference for A-0 semantics.

Must not be reused as-is:

- the TIR JSON intermediate layer and its string-based parser — G compiles the
  AST directly; dropping TIR removes most of the 377 functions;
- whole-code string accumulation (`text_concat` per instruction) — replaced by
  a mutable byte buffer via `rt_alloc`/`rt_store8`;
- the 12 KiB fixed frame and >8-argument spill area — replaced by compact
  per-function frames and ≤8-parameter A-0 functions;
- the old driver's fixed 6-function/16-block/48 KiB layout — not used by G;
  the old driver stays as the b15b8fd baseline;
- the R6 selfhost compiler (`selfhost/src`, 6,241 lines, full language → TIR):
  too large/full-language; only a semantics reference.

## 6. Milestones and slices

- **S1 (landed this round): runtime substrate.** Added the Option A
  primitives to the extended C0 subset: `rt_read_file`/`rt_write_file`,
  `rt_text_view`, `rt_load8`/`rt_store8`, `rt_text_eq`, and Text `eq`/`ne`
  content equality (`teq`/`tne`). Probes in `selfhost/selfcontained/option_a/`
  are compiled by the C0 driver, run in stripped environments and audited:
  `file_probe` (whole-file read/write + argv + Text eq read-back),
  `mem_probe` (mutable byte buffer + text view + stdout), `mem_load_probe`
  (store/load round trip), `text_eq_probe` (Text content eq/ne on distinct
  allocations). All four pass (exit 42; `file_probe` output `hdr:hello-oa\n`,
  `mem_probe` stdout `hi`), compile deterministically, and audit clean
  (`tests/selfcontained/OPTION-A-RESULTS.json`). New primitives use a new
  `{"ext":2,...}` marker; legacy and ext1 target bytes are unchanged. These
  validate the exact primitives C0' host bindings and G's emitted runtime
  helpers will share.
  S1 artifacts: driver 1,372,224 B sha256
  `479345e6314638b54a6146e22c4cc26f4b9edfe927f945ed713b91ab25a40dd1`, emitter
  `95ca2dfb…`, front end `64492f7f…`; probe targets 66,560 B
  (`text_eq_probe` 73ebc27f…, `mem_probe` c84c7c13…, `mem_load_probe`
  529d3731…, `file_probe` 3162b54e…).
- **S2: stage0-seeded C0' harness.** Host runtime bindings (C/asm) for the
  `rt_*` names, `scripts/build_option_a_compiler.py` (stage0 `themis-build` +
  clang) and a `option_a` CLI skeleton that reads argv/source and writes a
  fixed minimal Mach-O; prove stage0 builds S and C0' runs in a stripped env.
- **S3: G for the tiny core.** `while`, assignment and the compact codegen for
  the A-0 core (Int/Bool/Text, functions, if, arithmetic); image + SHA-256 +
  signature from the byte buffer; C0' compiles tiny sources to audited targets.
  Probes: `ret 42`-class programs and small calls/loops.
- **S4: A-0 grows to S.** Records, Text params/returns, text builtins, the
  runtime primitives, parser/codegen tables; port runtime helper blobs, image
  builder and SHA-256 into S. Keep S's functions ≤32 blocks/≤500 value ids.
- **S5: self-compile.** C0' compiles S to C1; C1 compiles S to C2; iterate
  until C1 == C2 == C3; run the real chain with `--c0 <C0'>` and full gating
  audits in stripped environments. Only then claim C1/C2/C3.
- **S6: full compiler on C1.** Use C1 to develop the full compiler, keeping
  this fixed point as the bootstrap.

## 7. S1 design notes (what this round implements)

- Target runtime gets three new helper slots in ext mode only:
  slot 10 `rt_read_file(x0=path ptr, x1=path len) -> x0=data ptr, x1=len`
  (mmap path copy + open + 16 MiB mmap read buffer + read loop + close;
  returns {0,0} on open failure);
  slot 11 `rt_write_file(x0=path ptr, x1=path len, x2=data ptr, x3=data len) -> x0=written`
  (path copy + open O_WRONLY|O_CREAT|O_TRUNC 0644 + write loop + close);
  slot 12 `rt_text_eq(x0=a ptr, x1=a len, x2=b ptr, x3=b len) -> x0=1/0`.
- `rt_load8` (`ldrb w0,[x0,x1]`), `rt_store8` (`strb w2,[x0,x1]`, returns the
  value) and `rt_text_view` (stores ptr/len as Text) are inline emitters
  special-cased by callee name; no helper slot.
- Front end: `teq`/`tne` binop ops are emitted for `eq`/`ne` when either
  operand type is `Text`; they set ext mode and the ext emitter calls slot 12
  (inverting for `tne`). Calls to the new `rt_*` names force ext mode; the
  existing `rt_*` runtime calls keep their legacy lowering and legacy targets
  are unchanged. A-0 source can declare the runtime stubs like today.
- Tests: `tests/selfcontained/run_option_a_test.py` builds the b15b8fd driver,
  compiles each probe twice in stripped environments, audits every target,
  runs the probe in a stripped environment (with a temp cwd for file output),
  checks file contents/stdout/exit, and records `OPTION-A-RESULTS.json`.
  Existing `run_source_test.py` (22 cases), `run_driver_test.py` (13) and
  `run_backend_subset.py` (13) must stay green with legacy/ext1 target hashes
  unchanged.

## 8. Open questions / risks

- S2 seed build: stage0 themis-build needs host bindings for the new `rt_*`
  names; semantics must match target helpers (conformance tests: C0' vs C1
  outputs on probes before self-compile).
- Image geometry: ~1.6 MiB image implies ~400-page CodeDirectory and SHA-256
  over ~1.6 MB per compile; target SHA-256 must be fast enough (naive loops
  are fine at this size; measure).
- 32 blocks/function × 384 B is a hard style constraint on G and S; every
  function must be written small and control flow kept explicit. If a function
  overflows, split it or add a block-slot size/codegen convention change before
  freezing the layout.
- Codegen determinism must hold across C0' (LLVM-compiled) and C1 (self-hosted):
  avoid hash-ordered structures, environment reads, timestamps; fixed iteration
  order; fixed image size (zeros for unused slots).
- A-0 accepted language and S must converge; S may only use constructs the
  compiler already accepts. Add constructs one at a time with the probe corpus.
