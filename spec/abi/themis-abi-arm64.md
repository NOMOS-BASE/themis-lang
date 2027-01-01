# Themis Apple ARM64 ABI Profile and Execution Model, version 0.6.0

## Companion artifact: type-to-ABI mapping, entry and host boundary, trap boundary, single-span debug and source maps, pinned toolchain provenance, module metadata and assembly conformance suite

**Document ID:** THEMIS-ABI-001  
**Version:** 0.6.0  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §6.1, §6.2, §18; §19 Stage C  
**Date:** 1 January 2027  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 §6.1](../architecture/themis-architecture-spec.md))  
**Decision record:** [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md)  
**ABI profile version:** 0.0.1  
**Schema file:** [`spec/abi/themis-abi-arm64.schema.json`](themis-abi-arm64.schema.json)  
**Machine-readable records:** `themis.build_provenance.v1`, `themis.module_meta.v1`, `themis.span_table.v1`, `themis.transform_record.v1`, `themis.abi_suite.v1`, `themis.runtime_check.v1`

## 0. Authority and scope

This document is the versioned normative companion artifact for the Apple ARM64 ABI profile required by [THEMIS-ARCH-LANG-001 §6.1](../architecture/themis-architecture-spec.md) and fixed by [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md). DR-ARCH-D11 states: "The Apple ARM64 ABI profile (AAPCS64 with the Apple platform divergences) is a normative companion artifact with an assembly-level conformance suite that also gates any later backend." It is published under `spec/abi/` as THEMIS-ABI-001 and fixes the boundary between canonical TIR ([THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md), current publication 0.0.10) and native ARM64 execution on macOS Apple Silicon. The TIR validators accept the additive compatibility window `0.0.7`-`0.0.10`; V1 no-import documents keep emitting the `0.0.9` tuple and only import-using per-module TIR emits `0.0.10`. The record literals fixed by this ABI profile use the `0.0.9` V1 no-import emission tuple; the additive `0.0.10` external-reference constructs (`module.imports`, external `module_id` named types and `dispatch_external`) are outside the record literals pinned by this profile and change no ABI layout, register rule or record shape. The profile fixes:

- **§1** the platform ABI profile: register roles, parameter passing, result passing, stack and frame rules, composite classification, Apple platform divergences, symbol naming and the varargs position.
- **§2** the Themis value-to-ABI mapping for every kind of the 22-kind TIR type set ([THEMIS-TIR-SCHEMA-001 §1.3](../tir/themis-tir-schema.md)): size, alignment, class, passing rule, bit patterns and null semantics.
- **§3** the entry point and host boundary: entry signature and exit-code mapping, the host startup `main`, module symbol naming, the closed host runtime symbol set and the capability/entry-grant boundary.
- **§4** the trap and undefined-behaviour boundary: the UB list, the runtime-check and panic lowering rules and the traceable runtime-check record embedded in the native artifact.
- **§5** debug information and source maps: one `themis.span_table.v1` source-span table, the DWARF 5 projection, the ECMA-426 source map projection, and the artifact-to-map-to-TIR-to-source trace.
- **§6** the pinned toolchain and build provenance record (`themis.build_provenance.v1`).
- **§7** module metadata (`themis.module_meta.v1`), Mach-O symbol visibility, dispatch slots and transformation records (`themis.transform_record.v1`).
- **§8** the assembly-level conformance suite (`CMP-ABI-01`): cases, observation method, output record (`themis.abi_suite.v1`) and gating rule.
- **§9** version, compatibility, out-of-scope items and recorded limitations.

The owning specification remains the single normative definition of the compiler pipeline and the execution architecture. This artifact publishes the concrete Apple ARM64 profile on top of it. If this artifact and the owning specification differ, the owning specification wins.

Authority boundaries:

- [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) owns the pinned-toolchain rule (exact `major.minor.patch` pin, no floating latest, reviewed pin update with a rebuild-and-compare test), the Apple ARM64 ABI profile as a normative companion artifact with an assembly-level conformance suite, the single TIR span table feeding DWARF 5 and ECMA-426, and the conformance test IDs `CMP-ABI-01`, `CMP-PROV-01`, `CMP-MAP-01` and `LOAD-01`.
- [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) owns the TIR model, the 22 type kinds, the 54 instruction kinds of the current published 0.0.10 schema surface (53 in the 0.0.9 V1 no-import emission tuple consumed by this profile; `dispatch_external` is the additive 0.0.10 kind), the 5 terminator kinds, the runtime-check record shape of the module, the export table, the `generation_id` placeholder and the `source_revision` field. This artifact does not change any TIR field.
- [THEMIS-DIAG-REG-001 §5](../diagnostics/themis-diagnostics-registry.md) owns the runtime-check diagnostic record shape (the closed `check_kind`, `inputs[].role` and `failure_behavior` enumerations). §4 of this document reuses that vocabulary and adds the native artifact encoding only.
- [THEMIS-ASSURANCE-SPEC-001 §14](../assurance/themis-assurance-spec.md) owns the runtime-check classification; a runtime check is never a static proof.
- [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md) owns the preservation mechanism for critical passes and the rule that TIR-to-LLVM lowering and LLVM passes are TCB members. §7 records transformation records; the preservation and TCB companion artifact (THEMIS-PRES-001, WP-13 of the [build plan](../../docs/plan/build-plan.md)) owns the TCB manifest and the per-pass preservation evidence.
- [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md) and [THEMIS-BYTECODE-001](../bytecode/themis-bytecode.md) own the verified VM path. This artifact does not shape the bytecode format; bytecode and native execution consume the same canonical TIR.
- [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md) owns the generation-scoped arena lifetime and the prohibition of runtime ownership and reference counting. §3 and §4 of this document carry no runtime reference-count or ownership tag.
- [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) owns the `tir_hash` record `{canonicalization_version, hash_algorithm, digest}` and the canonical serialization; §6 and §7 reuse that record shape and do not define a second hash convention.

Scope limits of version 0.6.0 are stated in §9.

## 1. Apple ARM64 ABI profile (AAPCS64 with Apple platform divergences)

The profile target is 64-bit ARM (AArch64 / ARMv8) on Apple Silicon under macOS, ELF-free Mach-O object format. The base document is AAPCS64; this section fixes the profile and the Apple platform divergence rows that the emitted native artifact, the assembly conformance suite and any later backend MUST satisfy.

### 1.1 Target identity

| Field | Value |
|---|---|
| Target triple | `arm64-apple-macosx14.0.0` (LLVM canonical spelling for macOS deployment target 14.0.0 on arm64) |
| LLVM data layout string | `e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-n32:64-S128-Fn32` |
| Object format | Mach-O 64-bit object (`MH_MAGIC_64`, `CPU_TYPE_ARM64`) |
| Endianness | Little-endian |
| Pointer size | 8 bytes |
| C language type equivalent for pointers | `void *` / function pointer; all Themis pointers and handles are 64-bit |

The triple and the data layout string are fixed for ABI profile 0.0.1. A module compiled for a different triple or with a different data layout is outside this profile.

### 1.2 Register roles

| Register | Role in this profile |
|---|---|
| `x0`–`x7` | Argument and result registers for integer, pointer, handle, tag-by-value and small composite values; `x0` is the first result register; caller-saved. |
| `x8` | Indirect result register (sret): holds the address of the caller-allocated result buffer for a return value larger than 16 bytes; the callee writes the result there and returns the same address in `x8`. Caller-saved; not an argument register. |
| `x9`–`x15` | Temporary registers; caller-saved. |
| `x16`, `x17` | Intra-procedure-call temporaries (IP0, IP1); caller-saved; the platform linker may clobber them across a call. |
| `x18` | Platform register; **reserved on Apple platforms**. Generated code MUST NOT write `x18` and MUST NOT rely on its value. |
| `x19`–`x28` | Callee-saved general registers. A callee that writes one MUST save it on entry and restore it before return. |
| `x29` | Frame pointer (`fp`). Points to the frame record when a frame record is present (§1.6). Callee-saved. |
| `x30` | Link register (`lr`). Holds the return address of the current function; callee-saved in effect (the callee MUST preserve it for non-leaf paths, by saving it in the frame record). |
| `sp` | Stack pointer; MUST stay 16-byte aligned. `sp` MUST NOT be used as a general-purpose register. |
| `xzr` / `wzr` | Zero register; reads zero, writes discarded. |
| `v0`–`v7` / `d0`–`d7` | Floating-point and vector argument/result registers (`d` = 64-bit lanes). Used for `f64` scalars and homogeneous floating-point aggregates (HFA). Caller-saved. Consumed independently of the `x` register sequence (§1.3). |
| `v8`–`v15` | Callee-saved low 64 bits (`d8`–`d15`) per AAPCS64; generated code MAY use them only after saving. |
| `v16`–`v31` | Caller-saved; temporaries. |

### 1.3 Parameter passing

Parameter passing has two independent register sequences and one stack sequence:

- **Integer sequence:** `x0`, `x1`, ..., `x7` (8 registers).
- **Floating-point sequence:** `d0`, `d1`, ..., `d7` (8 registers; `s` views for narrower values are not used because the only floating-point scalar of this profile is `f64`).
- **Stack sequence:** 8-byte slots starting at `sp` at the call site, allocated in parameter order, each slot 8-byte aligned.

Rules, applied to the parameters in declared order:

1. **Zero-sized value** (size 0, §2): consumes no register and no stack slot; no memory is allocated for it and no code is emitted to materialise it.
2. **Scalar or pointer class** (`i64`, `f64`, `bool`, all 8-byte handles, pointers and borrows, `fn` values, §2): an `f64` consumes the next free `d` register; `bool` and the 8-byte classes consume the next free `x` register; `bool` occupies a full `x` register with the value in bits 0..7 and bits 8..63 zero.
3. **HFA composite** (size > 0 and not zero-sized; flattened leaf sequence of 1 to 4 `f64` leaves and no other leaf, §2.4): consumes N consecutive `d` registers starting at the next free `d` slot. If fewer than N `d` registers remain, the whole HFA is passed on the stack in `8 * N` bytes (8-byte aligned), and no `d` register is consumed.
4. **Non-HFA composite of size 1..16 bytes** (record, tuple, array, slice, result, option, enum, linear/atomic over a composite): consumes `ceil(size / 8)` consecutive `x` registers (1 or 2) starting at the next free `x` slot, laid out little-endian in register order: the first 8 bytes in the first register, the remaining bytes (zero-padded to 8) in the second. If fewer `x` registers remain than needed, the whole composite is passed on the stack in `round_up(size, 8)` bytes, and no `x` register is consumed. **An argument is never split between a register and the stack.**
5. **Non-HFA composite of size > 16 bytes**: the caller makes a copy of the value in memory, 8-byte aligned, in the outgoing argument area or a caller-owned temporary that lives for the duration of the call, and passes the **address** of that copy as one integer-class argument (one `x` register, or one stack slot if no `x` register remains). The callee reads the value through that pointer and MUST NOT retain the pointer after return.
6. **Stack placement:** stack arguments are placed in parameter order in 8-byte slots; a 16-byte on-stack composite occupies two consecutive slots; a >16-byte composite occupies one 8-byte slot holding its address. The total outgoing argument area is rounded up to a multiple of 16 bytes. The stack pointer at the call site points to the lowest address of the outgoing argument area.
7. **Exhaustion is independent per sequence.** Integers and floating-point values consume their own sequences in parameter order. A ninth integer-class argument goes to the stack even when `d` registers remain free; a ninth `f64` goes to the stack even when `x` registers remain free. Register allocation for later parameters never reuses a skipped slot.

### 1.4 Result passing

| Result class | Where the result is returned |
|---|---|
| Zero-sized (size 0) | Nowhere; no result register is written. |
| `f64` | `d0`. |
| `bool` | `x0`, bits 0..7 = 0 or 1, bits 8..63 zero. |
| 8-byte integer, pointer, handle, `fn`, borrow | `x0`. |
| Composite, HFA, 1 to 4 `f64` leaves | `d0` .. `d(N-1)` in memory order. |
| Composite, non-HFA, size 1..8 | `x0`, little-endian, bytes above size zero. |
| Composite, non-HFA, size 9..16 | `x0` (first 8 bytes) and `x1` (remaining bytes, zero-padded to 8). |
| Composite, non-HFA, size > 16 | Indirect result (`sret`): the caller allocates a result buffer of `size` bytes aligned to `align`, passes its address in `x8` on entry; the callee writes the result into that buffer and MUST return the same address in `x8` on every return path. `x0` is not the result. |

When a function returns a zero-sized value the `return` terminator writes no result register.

### 1.5 Stack rules

- `sp` is 16-byte aligned at every instruction whose address is observable across a call boundary and at every call site; a function entry reaches its first instruction with `sp` 16-byte aligned.
- Every adjustment of `sp` is a multiple of 16 bytes.
- **No red zone.** There is no red zone in this profile (AAPCS64 defines no red zone and Apple ARM64 defines none). Generated code MUST NOT write below `sp` at any point, including in leaf functions.
- The stack grows downward (towards lower addresses).
- A leaf function that writes neither `x29` nor `x30` and allocates no stack frame MAY omit the frame record; every other function establishes one.

### 1.6 Frame record and frame layout

A function that establishes a frame record uses the canonical layout:

```text
higher addresses
  [x29 + 16 + 8*j]   incoming stack argument j (j = 0, 1, ...), 8-byte slots
  [x29 + 8]          saved x30 (link register)
  [x29 + 0]          saved x29 (previous frame pointer)   <-- x29 points here
  [x29 - 8 ... ]     callee-saved x19-x28 save area, locals (if any)
  sp                 lowest address; 16-byte aligned; outgoing argument area at [sp + 0 ..)
lower addresses
```

Required frame prologue, in this order: (1) subtract the frame size (a multiple of 16) from `sp`; (2) store `x29` at `[sp + 0]` and `x30` at `[sp + 8]` (or at the frame-record offset chosen inside the frame, with `x29` set to the address of the pair); (3) set `x29` to the address of the frame record; (4) save any callee-saved registers the body writes. The epilogue restores in reverse order, restores `x29`/`x30` from the frame record, adds the frame size back to `sp` and returns through `x30`.

Consequences fixed by this layout: at function entry after the frame record is established, incoming stack argument `j` is at `[x29 + 16 + 8*j]`; the caller's `sp` at the call site equals `x29 + 16`; `x29` is 16-byte aligned because `sp` at entry was 16-byte aligned and the frame record is at a 16-byte aligned offset.

### 1.7 Apple platform divergences (normative rows)

| Item | AAPCS64 baseline | Apple ARM64 profile rule fixed here |
|---|---|---|
| `x18` | Platform register, may be reserved by the platform | Reserved on Apple platforms: generated code MUST NOT write `x18` or depend on it. |
| Frame pointer | Frame pointer optional; `x29` usable as a general callee-saved register in a frameless function | A frame record with `x29`/`x30` is required for every function that calls another function, writes `x29` or `x30`, or allocates a frame (§1.6); a stack-free leaf function that touches neither register MAY omit it. |
| Red zone | No red zone defined | No red zone; no access below `sp`. |
| Stack alignment | 16-byte aligned at public interfaces | 16-byte aligned `sp` at every call boundary and every `sp` adjustment; outgoing area rounded to 16. |
| Variadic calls | Variadic arguments follow the parameter rules and the `va_list` layout | On Apple ARM64 the variadic part of a call is passed on the stack. **Themis V1 has no variadic boundary** (§1.8): Themis functions are never variadic, and a Themis module cannot express a variadic call. |
| Symbol naming | Platform-defined | Mach-O leading underscore convention; name grammar in §3.3. |
| Object format | Platform-defined | Mach-O 64-bit; no ELF section names in the artifact rules of this document. |
| Deployment target | Platform-defined | Fixed at macOS 14.0.0 in target triple `arm64-apple-macosx14.0.0`. |

### 1.8 Varargs position

Variadic functions, `va_list`, and foreign variadic calls are **outside** ABI profile 0.0.1. The TIR schema has no variadic function form, so no Themis module can declare or call a variadic function. A native artifact MUST NOT expose a variadic symbol under this profile. This is a closed exclusion, not an unimplemented gap.

## 2. Themis value-to-ABI mapping

The TIR type set of [THEMIS-TIR-SCHEMA-001 §1.3](../tir/themis-tir-schema.md) has 22 kinds. §2.1 maps every kind. Sizes and alignments in this section are normative for ABI profile 0.0.1.

### 2.1 Kind-to-ABI table

| TIR `kind` | Size (bytes) | Align | ABI class | Passing rule | Bit pattern and validity |
|---|---:|---:|---|---|---|
| `i64` | 8 | 8 | Integer | `x` register sequence / stack slot | Two's complement 64-bit little-endian; every bit pattern is a valid value. |
| `bool` | 1 | 1 | Integer (scalar) | `x` register (bits 0..7) or 1-byte stack slot | Only `0x00` (false) and `0x01` (true) are valid; `0x02..0xFF` is UB. In an `x` register bits 8..63 are zero. |
| `unit` | 0 | 1 | Zero-sized | Consumes no register and no slot | No bit pattern; never stored; a `unit` value is not observable. |
| `f64` | 8 | 8 | Floating point | `d` register sequence / stack slot | IEEE 754 binary64 little-endian. All bit patterns are valid values (NaN payloads preserved; arithmetic follows IEEE 754 default rounding, round-to-nearest ties-to-even). |
| `text` | 16 | 8 | Composite (fat value) | Non-HFA composite rule (§1.3 rule 4) | `{ptr: i64 at offset 0, len: i64 at offset 8}`; `len >= 0`; `len == 0` requires `ptr == 0` (the single canonical empty value); `len > 0` requires `ptr != 0`; `len < 0` is UB. Bytes at `ptr`..`ptr+len` are immutable UTF-8 and `len` is a byte count. Owned value; by-value passing is a move (§2.5). |
| `bytes` | 16 | 8 | Composite (fat value) | Non-HFA composite rule | Same fat layout as `text`; bytes are arbitrary; `ptr` alignment 1. Owned value; move semantics. |
| `allocator` | 8 | 8 | Handle (integer class) | `x` register / stack slot | Opaque 64-bit handle; `0` is never a valid allocator (using `0` is UB); allocated by the host runtime (§3.4). |
| `region` | 8 | 8 | Handle (integer class) | `x` register / stack slot | Opaque 64-bit handle of the live `region` block; nonzero while the block is active; `0` is UB when passed as a region argument. |
| `arena` | 8 | 8 | Handle (integer class) | `x` register / stack slot | Opaque 64-bit handle of the live `arena` block (§3.4); nonzero while active; `0` is UB. |
| `capability` | 8 | 8 | Handle (integer class) | `x` register / stack slot | Opaque 64-bit handle, linear by construction; nonzero for a live grant, `0` is the absent/revoked handle and is UB to use unless guarded by a `capability_rights` runtime check (§4). Rights are carried by the handle value bits 0..7 and the host capability table, not by the ABI class. |
| `result<T, E>` | §2.3 | 8 | Sum type | Composite rule (§1.3 rules 2, 4, 5) | Tag `i32` at offset 0: `0 = ok`, `1 = err`; payload at offset 8 (§2.3). |
| `option<T>` | §2.3 | 8 | Sum type | Composite rule | Tag `i32` at offset 0: `0 = none`, `1 = some`; payload at offset 8 (§2.3). |
| `record` | §2.2 | §2.2 | Composite | Zero-sized / HFA / non-HFA rules of §1.3 | Fields in declared order at natural alignment offsets (§2.2); padding is unspecified and MUST NOT be read. |
| `enum` | §2.3 | 8 | Sum type | Composite rule | Tag `i32` at offset 0 = variant index in declaration order (0-based); payload at offset 8 (§2.3). |
| `tuple` | §2.2 | §2.2 | Composite | Same rule as `record` | Elements in order at natural alignment offsets; padding unspecified. |
| `array<T, size>` | `size(T) * n`, 0 if `size(T) == 0` | `align(T)`, 1 if size 0 | Composite | Composite rule | `n` contiguous elements in index order; no per-element padding beyond `size(T)`. `n >= 1` per TIR. |
| `slice<T>` | 16 | 8 | Composite (fat value) | Non-HFA composite rule | `{ptr: i64 at offset 0, len: i64 at offset 8}`; `ptr` MUST be aligned to `align(T)`; canonical empty slice is `{ptr: 0, len: 0}`; `len < 0` or (`len > 0` and `ptr == 0`) is UB. Non-owning view: the pointed-to storage is owned by the region or owner it borrows from. |
| `linear<T>` | size of `T` | align of `T` | Same class as `T` | Same rule as `T` | No ABI wrapper and no runtime tag: linearity is a static TIR property verified before lowering. There is no runtime ownership flag, no reference count and no destructor tag (DR-ARCH-D30). |
| `atomic<T>` | size of `T` | align of `T` | Composite or scalar as `T` | Same rule as `T` | Stored in memory only, aligned to `align(T)`. `T` MUST be one of `i64`, `f64`, `bool` for the native profile (atomic sizes 8 or 1); any other `T` is rejected as unsupported (not approximated). Atomic operations are §2.6. |
| `borrow<T>` | 8 | 8 | Pointer (integer class) | `x` register / stack slot | Pointer to the borrowed place; non-null for a live borrow; a null borrow or a borrow past its region is UB. `mutable` changes no bit. |
| `fn` | 8 | 8 | Code pointer (integer class) | `x` register / stack slot | Address of the function entry; no closure environment; value `0` is UB. Indirect call uses the callee parameter/result rules of §1.3-§1.4. |
| `param` | n/a | n/a | Not a runtime type | Must not reach the ABI boundary | A generic parameter resolved by monomorphization; a `param` type at a native function boundary is a lowering error (unsupported). |

### 2.2 Composite layout algorithm (record, tuple)

```text
offset = 0; max_align = 1
for each field (or element) in declared order:
    a = align(field_type)
    offset = round_up(offset, a)
    place the field at offset
    offset = offset + size(field_type)
    max_align = max(max_align, a)
size = round_up(offset, max_align)
align = max_align
```

- Fields are laid out in declared order, never reordered.
- A zero-sized field (`unit`, or a composite of size 0) occupies no bytes and does not move `offset`; its alignment contributes to `max_align` only through its own `align` (1), so it never adds padding.
- Padding bytes exist only where the algorithm inserts them. Padding bytes are **unspecified**: a program that reads them is UB; a value comparison or byte copy of a composite MUST be field-wise or must ignore padding. The `memcpy` of a composite to external memory is allowed only when the destination is later read field-wise or compared field-wise.
- A composite containing only `unit` fields or `unit` elements has size 0 and align 1.
- The maximum alignment of any Themis value in this profile is 8; no value requires 16-byte alignment.

### 2.3 Sum type layout (enum, result, option)

One rule for all three sum kinds:

```text
offset 0:      tag, i32, little-endian, 4 bytes (bits of the tag word: bit 0..31; bits 4..7 of byte 4 are padding)
offset 4..7:   padding (unspecified; MUST be written as zero by generated code, MUST NOT be read as value)
offset 8:      payload area, aligned to 8
payload_size = max over alternatives of payload size
size = round_up(8 + payload_size, 8);  align = 8
```

- **`enum` tag** = 0-based index of the variant in the declared `variants` order of the enum declaration (`declarations[].variants` order of the TIR module). A tag value outside `0..variant_count-1` is UB.
- **`result<T, E>` tag**: `0 = ok`, `1 = err`. Payload area holds `T` for tag 0 (at offset 8, laid out by §2.2 with alignment `align(T)`) or `E` for tag 1. `payload_size = max(size(T), size(E))`.
- **`option<T>` tag**: `0 = none`, `1 = some`. Payload area holds `T` for tag 1; `payload_size = size(T)`.
- Payload bytes beyond the active alternative's payload size are unspecified and MUST NOT be read.
- Generated code writes padding (bytes 4..7) as zero so that byte-identical objects are reproducible; a program MUST NOT depend on padding being zero.
- Variant payloads are tuples of the payload types in declared order laid out by §2.2.
- Sum types with all zero-sized payloads still have size 8 (the tag).

### 2.4 HFA classification

A composite value is a **homogeneous floating-point aggregate (HFA)** when:

1. its flattened leaf sequence (recursively expanding record fields, tuple elements and array elements in order) contains between 1 and 4 leaves, ignoring zero-sized `unit` leaves and zero-sized aggregates;
2. every non-ignored leaf is an `f64` (a `linear<f64>` leaf counts as `f64`; no `i64`, `bool`, handle, pointer or sum type leaf is allowed);
3. the layout of §2.2 or the array rule places those `f64` leaves contiguously with no padding (which holds automatically when all non-ignored leaves are `f64`, because every offset is a multiple of 8).

An `enum`, `result` or `option` is never an HFA (it has a tag). A `slice` and a `text` or `bytes` value are never HFAs (they contain integer leaves). An array of `f64` with 1 to 4 elements is an HFA.

HFA and non-HFA composites of the same byte size differ in the register file they use (`d` versus `x`), so the classification MUST be computed from the TIR type, never from the bytes.

### 2.5 Ownership and copies at the boundary

- Themis has no tracing GC, no reference counting and no runtime ownership tag ([THEMIS-LANG-LDS-001 §6](../language/themis-language-design-spec.md); DR-ARCH-D30).
- A by-value pass of an owned value (`text`, `bytes`) is a **move**: the caller's value is dead after the call in TIR terms; the callee receives the same `{ptr, len}`. No runtime count is changed.
- A by-value pass of a composite copies its bytes into the register/stack slots or into the caller's argument copy; the copy is a plain copy of the bytes, with padding written zero by generated code.
- A `borrow` passes an address; the callee MUST NOT keep it beyond the region lifetime enforced statically in TIR.
- Nothing in the ABI depends on an allocator for ordinary value passing: no implicit heap allocation occurs at a call boundary.

### 2.6 Atomic operations

TIR `atomic<T>` with `T` in `{i64, f64, bool}` maps to LLVM atomic operations at the natural alignment of `T`:

| TIR instruction | `tier: "seq"` | `tier: "relaxed"` |
|---|---|---|
| `load_atomic` | LLVM `load atomic iN, ptr, align A seq_cst` | LLVM `load atomic iN, ptr, align A monotonic` |
| `store_atomic` | LLVM `store atomic iN, ptr, align A seq_cst` | LLVM `store atomic iN, ptr, align A monotonic` |
| `cas` | LLVM `cmpxchg ptr, iN expected, iN desired, align A seq_cst seq_cst`; result `bool` is `(loaded old value == expected)` | Same with `monotonic monotonic` |

Where `iN` is `i64` for `i64`/`f64` (the `f64` payload is bit-cast to `i64` for the atomic access and bit-cast back on load; no floating-point hardware atomic is assumed) and `i8` for `bool`. `A` is `align(T)`. `relaxed` MUST map to `monotonic`, never to LLVM `unordered`. An atomic on a `T` outside `{i64, f64, bool}` is unsupported in this profile and MUST be reported as an unsupported construct, not approximated by a non-atomic access. Any non-atomic access to the storage of an `atomic<T>` while another thread may access it atomically is UB.

## 3. Entry point and host boundary

### 3.1 Program entry

- A native program is an executable built from exactly one Themis module that declares a program entry. The program entry is the `export_table` entry with `kind: "fn"` and `export_name: "themis_main"`.
- The entry signature MUST be `params: []`, `result: i64` (an `i64` exit status expression produced by the module). A module whose `themis_main` has another signature is a lowering error under this profile; no implicit coercion exists.
- The entry function is emitted with the Mach-O symbol `_themis_main`, external, global, in `__TEXT,__text`. The module's TIR `export_table` entry MUST resolve to a function whose `signature` matches `() -> i64`.
- A module without a `themis_main` export is a **library module**: it produces an object file with its exported symbols and no `_main` bootstrap.
- Themis-emitted objects never define `_main`. The linked executable gets `_main` from the host startup object supplied by the pinned toolchain (§3.4), which executes the fixed sequence below.

### 3.2 Host startup object and exit-status mapping

The host startup object defines `_main` with the C signature `i32 main(i32 argc, char **argv)` and performs, in order:

1. read the module identity recorded in the object (§7.1) and call `_themis_rt_init(meta_ptr, meta_len)`; a nonzero return means runtime initialisation failed: write `themis-runtime-check: init failed\n` to stderr and exit with status 125;
1b. call `_themis_rt_process_init(argc: i64, argv: i64) -> i32`, where `argc` is the C `int` widened to `i64` and `argv` is the C `char **` pointer value as an integer, to capture the argument vector and the environment snapshot for the current generation; a nonzero return is an initialisation failure handled like step 1: write `themis-runtime-check: init failed\n` to stderr and exit with status 125; `0` is success. `_themis_rt_init` provisions the root capability grants recorded in `entry_grants` on behalf of the startup object (§3.5), so the startup object carries no per-grant code;
2. call `_themis_main()` and capture its `i64` result in `result`;
3. call `_themis_rt_fini(result)` which releases the generation-scoped arena and flushes runtime output; it returns the process code in `code`;
4. call the C `exit(code & 0xFF)` with the value returned by step 3.

Exit status rule: the process exit status is the low 8 bits of the `i64` result of `_themis_main`, interpreted as an unsigned 0..255 value; values outside 0..255 are reduced modulo 256 and MUST NOT trap. Status 0 means success; any nonzero status is a program-defined failure status. `argc` and `argv` are not passed into the Themis entry in ABI profile 0.0.1: the startup object hands them only to the host runtime through `_themis_rt_process_init` (step 1b), and the captured snapshot is reachable from module code only through the `std.os.process` host symbols of §3.4 that require a `process_control` capability (entry grant and environment, if any, are host-boundary records of §3.5; no ambient `argv` authority is exposed).

### 3.3 Symbol naming and visibility

| TIR origin | Mach-O symbol | Binding |
|---|---|---|
| Export table entry `kind: "fn"`, `export_name: "themis_main"` (program entry in the entry module) | `_themis_main` | External, global |
| Export table entry `kind: "fn"`, other `export_name` | `_themis_<esc(module_id)>__<esc(export_name)>` | External, global |
| Export table entry `kind: "const"` | `_themis_<esc(module_id)>__<esc(export_name)>` (read-only data, `__TEXT,__const`) | External, global |
| Export table entry `kind: "capability"` | no symbol; the grant is a host-boundary record (§3.5) | n/a |
| Function with `visibility: "public"` and no export-table entry | `_themis_<esc(module_id)>__<esc(display_name)>` | External, global |
| Function with `visibility: "private"` | local symbol `themis_fn_<esc(module_id)>__<esc(symbol_id)>` | Local (`STB_LOCAL`), not visible to the linker |
| Dispatch slot for export entry `kind: "fn"` | `_themis_slot_<esc(module_id)>__<esc(export_name)>` (8-byte pointer in `__DATA,__data`, initial value = address of the implementing symbol) | External, global |
| Runtime-check record string (§4.4) | local symbol `themis_rc_<esc(module_id)>__<ordinal>` (`__TEXT,__const`); `ordinal` is the decimal check ordinal, which the escaping rule leaves unchanged | Local |
| Provenance record (§6.2) | local symbol `themis_pv_<esc(module_id)>` (`__TEXT,__const`) | Local |
| Module metadata record (§7.1) | local symbol `themis_meta_<esc(module_id)>` (`__TEXT,__const`) | Local |
| Local constant global of a `const` declaration that has no export-table entry | local symbol `themis_const_<esc(symbol_id)>` (`__TEXT,__const`) | Local |

Identifier escaping rule. `esc` is a total function from a TIR identifier (a Unicode string, encoded as its UTF-8 bytes) to a symbol segment, defined byte by byte:

1. A byte in `A-Z`, `a-z` or `0-9` is emitted as that character.
2. Every other byte `b` is emitted as `_x` followed by the two lowercase hexadecimal digits of `b`: `.` is `_x2e`, `/` is `_x2f`, `#` is `_x23`, `_` is `_x5f`, and a non-ASCII character is emitted as one `_xHH` group per UTF-8 byte.
3. Two encoded segments are joined by the two-character separator `__`. The literal prefix of a symbol (`_themis_`, `themis_fn_`, `themis_slot_`, `themis_rc_`, `themis_pv_`, `themis_meta_`, `themis_const_`) is not a segment and is not escaped.

Properties of the rule:

- `esc` is total: `module_id`, `export_name`, `display_name` and `symbol_id` are accepted whatever characters the TIR identifier discipline admits, including `.`, `/` and `#`. No identifier is rejected for its characters. An empty identifier segment is rejected at lowering with a deterministic error.
- In the output of `esc`, `_` appears only as the first character of an `_xHH` group, so `__` never occurs inside an encoded segment. A decoder therefore reads `__` as the segment boundary and `_xHH` as one byte; the encoding is injective and two different `(module_id, export_name)` or `(module_id, symbol_id)` pairs never produce the same symbol. No collision prefix, lookup table or length field is needed.
- An emitted symbol consists only of `[A-Za-z0-9_]`; no `.`, `/`, `#` or other character reaches the assembler, the object symbol table or `nm`. The rule depends on bytes only and is locale-independent and stable across rebuilds (§7.2).
- The metadata record values `native_symbol`, `slot_symbol`, `target_symbol`, `provenance_symbol` and `record_symbol` of `themis.module_meta.v1` (§7.1) are the assembler symbol names of the table above without the Darwin leading underscore of an external symbol (for example `themis_main`, `themis_pkg_x2ec1__main`, `themis_fn_pkg_x2ec1__pkg_x2ec1_x2ffn_x232`); they match the `symbol_native` pattern `^[A-Za-z_][A-Za-z0-9_]*$` of `spec/abi/themis-abi-arm64.schema.json`.

Examples:

| TIR identifiers | Mach-O symbol |
|---|---|
| `module_id` `pkg.c1`, `export_name` `main` | `_themis_pkg_x2ec1__main` |
| `module_id` `pkg.c1`, `export_name` `run_one` | `_themis_pkg_x2ec1__run_x5fone` |
| `module_id` `m.themis.fixture.hello`, `export_name` `themis_main` | `_themis_main` (reserved entry name; not escaped) |
| `module_id` `pkg.c1`, private function `symbol_id` `pkg.c1/fn#2` | `themis_fn_pkg_x2ec1__pkg_x2ec1_x2ffn_x232` |
| `module_id` `pkg.c1`, `export_name` `run`, dispatch slot | `_themis_slot_pkg_x2ec1__run` |
| `module_id` `pkg.c1`, runtime-check `ordinal` `3` | `themis_rc_pkg_x2ec1__3` |
| `module_id` `pkg.c1`, provenance record and module metadata record | `themis_pv_pkg_x2ec1`, `themis_meta_pkg_x2ec1` |

`dispatch` instruction lowering: load the 8-byte dispatch slot `_themis_slot_<esc(module_id)>__<esc(export_name)>`, then perform an indirect call with the export entry's signature under §1.3-§1.4. A generation switch replaces the slot value; the call site code is not patched (DR-ARCH-D13).

### 3.4 Closed host runtime symbol set (v0.0.1)

The host runtime provides exactly the following external symbols to native code. Their signatures are fixed in this profile; a native artifact MUST NOT reference any other host-provided symbol, and the set may only grow by a MINOR version of this artifact.

| Symbol | Signature (AAPCS64) | Contract |
|---|---|---|
| `_themis_rt_init` | `(meta_ptr: i64, meta_len: i64) -> i32` | Initialise runtime state for a module from its `themis.module_meta.v1` bytes; returns 0 on success, nonzero on failure. Called once by `_main`. |
| `_themis_rt_fini` | `(status: i64) -> i32` | Release the generation-scoped arena (D-30 wholesale release), flush runtime output, return the process status. Called once by `_main`. |
| `_themis_rt_alloc` | `(allocator: i64, size: i64, align: i64) -> i64` | Allocate `size` bytes at `align` (power of two, `<= 8`) through the allocator handle. In the 0.6.0 runtime-resource contract this is the implicit/generated allocation path: it returns a valid pointer or performs the implicit fail-fast (diagnostic `themis-runtime: RES-E-MEMORY-QUOTA: ...` and exit 70); generated code never receives 0. Explicit callers use `_themis_rt_alloc_checked`. The default allocator is backed by libc `malloc`; an arena or region allocator is backed by the runtime arena. |
| `_themis_rt_alloc_checked` | `(allocator: i64, size: i64, align: i64) -> i64` | Explicit checked allocation used by `std.mem.allocator`, `std.mem.region`, host-buffer producers and explicit runtime callers (ABI 0.6.0, app runtime resource manager). Same three-i64 parameter shape and i64 result as `_themis_rt_alloc`: returns a positive pointer on success, or a negative closed status: `-1` invalid arguments (non-positive size, unsupported alignment/layout), `-2` quota refused or OS allocation failed, `-3` unknown or dead allocator handle. `0` is never returned; the call never terminates the process. The existing `_themis_rt_alloc` is the implicit/generated fail-fast path. `std.mem.allocator` maps any non-positive result to `STD-E-MEM-01`; `std.mem.region` maps `-3` to `STD-E-MEM-03` and any other non-positive result to `STD-E-MEM-01`. |
| `_themis_rt_free` | `(allocator: i64, ptr: i64, size: i64, align: i64) -> void` | Free a block previously returned by `_themis_rt_alloc` with the same `(allocator, size, align)`. For arena/region allocators a free is a no-op (release happens wholesale at region or generation exit, D-30). |
| `_themis_rt_arena_create` | `(scope: i64, size_hint: i64) -> i64` | Create an arena handle for a live `arena` block (scope 1 = region block, 2 = generation); returns a nonzero handle. Arena lifetime is the generation lifetime (D-30); the reachability registry is the only release gate. |
| `_themis_rt_arena_destroy` | `(handle: i64) -> void` | Wholesale release of an arena. |
| `_themis_rt_capability_check` | `(handle: i64, rights_mask: i64) -> i32` | Return 1 when the capability handle is live and carries every right in `rights_mask`, 0 otherwise. Used only by a `capability_rights` runtime check. |
| `_themis_rt_capability_class` | `(handle: i64) -> i64` | Returns the closed class tag of a live capability handle: `0` generic default (any class outside the named set), `1` filesystem, `2` network, `3` process_control, `4` ffi, `5` device; returns `-1` when `handle` is `0`, unknown or not a live capability. Supplies the capability class-identity observation of `std.agent.policy` and `std.agent.tool` (bound as `rt_capability_class_raw`); a policy class that differs from the observed class tag is refused closed with `STD-E-AGT-08`. |
| `_themis_rt_capability_derive` | `(parent: i64, rights_mask: i64) -> i64` | Compiler-emitted `capability_derive` lowering of the `attenuate` expression: returns a fresh positive capability handle of the same class and audit marker whose rights are exactly `rights_mask`, or `0` when `parent` is not a live capability, `rights_mask` is empty or carries bits outside the closed rights set (`read` = 1, `write` = 2, `call` = 4, `attenuate` = 8), the parent class is non-attenuable (`process_control`, `ffi`, `device`), or the parent does not hold every requested right (widening is refused, fail closed). The parent handle stays live. |
| `_themis_rt_capability_revoke` | `(handle: i64) -> i32` | Compiler-emitted `capability_revoke` lowering: marks a live capability handle dead by removing it from the host handle table; returns `0` when the handle was a live capability and is now revoked and `1` when it is `0`, unknown or not a capability. A revoked handle fails `_themis_rt_capability_check` (0), `_themis_rt_capability_class` (-1), every capability-gated host operation and `_themis_rt_capability_grant` lookup for a root grant. |
| `_themis_rt_panic` | `(record_ptr: i64, record_len: i64) -> void` (noreturn) | Same format as §4.4. Write one line `themis-runtime-check: <record>\n` to stderr, then for `failure_behavior=trap` execute `brk #0` (SIGTRAP; shell exit status 133) and for `panic_record` or `abort` call libc `abort()` (SIGABRT; shell exit status 134). |
| `_themis_rt_clock_monotonic` | `() -> i64` | Monotonic nanoseconds since an arbitrary host epoch; never goes backward. Supplies the monotonic clock reading of `std.time.clock` ([THEMIS-STDLIB-001 §5.2](../stdlib/themis-stdlib.md)). |
| `_themis_rt_clock_wall` | `() -> i64` | Wall-clock nanoseconds since the Unix epoch; a failing host clock returns 0 and the module reports `STD-E-TIM-01` ([THEMIS-STDLIB-001 §5.2](../stdlib/themis-stdlib.md), §5.3). |
| `_themis_rt_log_write` | `(sink: i64, severity: i64, ptr: i64, len: i64) -> i32` | Write one canonical log or span record to the explicit sink handle; sink 0 is the host stderr sink; a nonzero return is a sink rejection (`STD-E-LOG-01`). Supplies the caller-supplied sink of `std.log.trace` ([THEMIS-STDLIB-001 §6.2](../stdlib/themis-stdlib.md)). |
| `_themis_rt_task_spawn` | `(scope: i64, fn_ptr: i64, env_ptr: i64) -> i64` | Register one child task in the current structured scope; returns a task handle, or 0 on refusal. Supplies the structured task scope of `std.sync.task` ([THEMIS-STDLIB-001 §4.2](../stdlib/themis-stdlib.md)). |
| `_themis_rt_task_join` | `(handle: i64) -> i64` | Join a child task; returns its status code. |
| `_themis_rt_task_cancel` | `(scope: i64) -> i32` | Cancel the scope's cancel token; subsequent checkpoints observe cancellation. |
| `_themis_rt_task_checkpoint` | `(scope: i64) -> i32` | Cancellation and deadline checkpoint: 0 normal, 1 cancelled, 2 deadline expired. |
| `_themis_rt_module_meta` | `(module_ptr: i64, module_len: i64, out_ptr: i64, out_cap: i64) -> i64` | Copy the loaded `themis.module_meta.v1` bytes of a module into the caller buffer; returns the byte length, or 0 on an unknown or unreachable module (`STD-E-TST-03`). Supplies the read-only module metadata introspection of `std.test.introspect` ([THEMIS-STDLIB-001 §7.2](../stdlib/themis-stdlib.md)). |
| `_themis_rt_module_meta_self` | `(out_ptr: i64, out_cap: i64) -> i64` | Copy the `themis.module_meta.v1` bytes of the module registered by the most recent `_themis_rt_init` call into `out_ptr`; returns the byte length, or 0 when no module is registered, `out_ptr` is 0, or `out_cap` is smaller than the record. Supplies `std.test.introspect` (THEMIS-STDLIB-001 §7.2). |
| `_themis_rt_module_meta_value` | `(field: i64) -> i64` | Scalar field of the registered module's metadata record: field `1` is the FNV-1a-64 hash (offset basis `0xcbf29ce484222325`, prime `0x100000001b3`) of the UTF-8 `module_id` string; field `2` is the same hash of the UTF-8 `generation_id` string; field `3` is the export count (`export_table.exports` length); field `4` is the metadata record byte length; returns `-1` for an unknown field or when no module is registered. Supplies `std.test.introspect` (THEMIS-STDLIB-001 §7.2). |
| `_themis_rt_fs_open` | `(cap: i64, path_ptr: i64, path_len: i64, flags: i64) -> i64` | Requires a live capability of class `filesystem`; `path` is a `Text` argument passed as `(ptr, len)` (text argument convention below); `flags` is a closed bit set: 1 read, 2 write, 4 create, 8 truncate; returns a file handle `> 0` on success, else a negative status (FS-01..06). Supplies `std.fs.file` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_read` | `(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64` | Requires the `read` right and a live file handle; reads up to `buf_len` bytes directly into the caller buffer at `buf_ptr` (the 0.6.0 direct-into path for `std.fs.file/file_read_into`, bound with a `text` buffer argument); returns bytes read `>= 0`, or a negative status (FS-03/05/06/04). Supplies `std.fs.file` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_write` | `(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64` | Requires the `write` right and a live file handle; writes `buf_len` bytes from `buf_ptr`; returns bytes written `>= 0`, or a negative status. Supplies `std.fs.file` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_seek` | `(cap: i64, handle: i64, offset: i64, whence: i64) -> i64` | Requires a live file handle; `whence` is closed: 0 start, 1 current, 2 end; returns the new absolute offset `>= 0`, or a negative status (a `whence` outside the closed set, or a negative resulting offset, maps to `-4`, the closest listed code FS-04). Supplies `std.fs.file` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_stat` | `(cap: i64, handle: i64, selector: i64) -> i64` | `handle` may be a file handle or a directory-entry token; `selector` is closed: 1 kind (1 file, 2 dir, 0 other), 2 size in bytes (entry size for a token), 3 mtime in nanoseconds since the Unix epoch, 4 mode bits, 5 name length in bytes (directory-entry token only); returns the scalar value or a negative status. Supplies `std.fs.file` and `std.fs.dir` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_close` | `(cap: i64, handle: i64) -> i64` | Requires a live capability of class `filesystem` with a right matching the handle; closes a file handle, directory handle or directory-entry token; returns `0` on success, `-5` (FS-05) for a second close or an unknown handle, `-3` for a refused capability. Supplies `std.fs.file` and `std.fs.dir` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_dir_open` | `(cap: i64, path_ptr: i64, path_len: i64) -> i64` | Requires class `filesystem` with the `read` right; `path` is a `Text` argument passed as `(ptr, len)`; opens a directory and returns a directory handle `> 0`; a file path returns `-6` (FS-06), an absent path `-2`. Supplies `std.fs.dir` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_dir_next` | `(cap: i64, handle: i64) -> i64` | Requires the `read` right and a live directory handle; advances the directory cursor; returns a directory-entry token `> 0`, `0` when the directory is exhausted, or a negative status (FS-03/05); the token is usable with `_themis_rt_fs_stat` selectors 1 to 5 and with `_themis_rt_fs_close`. Supplies `std.fs.dir` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_dir_create` | `(cap: i64, path_ptr: i64, path_len: i64) -> i64` | Requires the `write` right; `path` is a `Text` argument passed as `(ptr, len)`; creates one directory (not recursive); returns `0` on success, or a negative status (FS-01/03/04; an existing path maps to `-4`, the closest listed code FS-04). Supplies `std.fs.dir` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_dir_remove` | `(cap: i64, path_ptr: i64, path_len: i64, mode: i64) -> i64` | Requires the `write` right; `path` is a `Text` argument passed as `(ptr, len)`; `mode` is closed: 0 remove an empty directory, 1 remove a file; returns `0` on success, `-4` (FS-04, non-empty directory), `-6` (FS-06, kind mismatch) or `-2` (absent). Supplies `std.fs.dir` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_process_init` | `(argc: i64, argv: i64) -> i32` | Called only by the startup object (no module binding): captures the argument vector and the environment snapshot for the current generation; `0` success; `1` refused (negative `argc`, or `argc > 0` with a null `argv`). Step 1b of ABI 3.2. Supplies the argument and environment snapshot of `std.os.process` ([THEMIS-STDLIB-001 §9](../stdlib/themis-stdlib.md)). |
| `_themis_rt_process_arg_count` | `(cap: i64) -> i64` | Requires a live `process_control` root grant with the audit marker; returns the captured argument count `>= 0` (`0` when no arguments were captured), or `-4` (OS-04) when the capability is refused. Supplies `std.os.process` ([THEMIS-STDLIB-001 §9](../stdlib/themis-stdlib.md)). |
| `_themis_rt_process_args` | `(cap: i64, index: i64, out_ptr: i64, out_cap: i64) -> i64` | Requires a live `process_control` root grant with the audit marker; returns the UTF-8 byte length of argument `index` `>= 0`; copies into `(out_ptr, out_cap)` only when `out_ptr != 0` and the whole value fits (no partial copy; `out_ptr == 0, out_cap == 0` is the length query); an out-of-range `index` returns `-2` (OS-02), a refused capability `-4` (OS-04). Supplies `std.os.process` ([THEMIS-STDLIB-001 §9](../stdlib/themis-stdlib.md)). |
| `_themis_rt_process_env` | `(cap: i64, name_ptr: i64, name_len: i64, out_ptr: i64, out_cap: i64) -> i64` | Requires a live `process_control` root grant with the audit marker; `name` is a `Text` argument passed as `(ptr, len)`; returns the value byte length `>= 0` with the same copy rule as `_themis_rt_process_args`; an absent variable returns `-1` (OS-01), an invalid name (empty, contains `=`, contains NUL) `-3` (OS-03), a refused capability `-4` (OS-04). Supplies `std.os.process` ([THEMIS-STDLIB-001 §9](../stdlib/themis-stdlib.md)). |
| `_themis_rt_process_identity` | `(cap: i64, selector: i64) -> i64` | Requires a live `process_control` root grant with the audit marker; `selector` is closed: 1 pid, 2 ppid, 3 uid, 4 euid; returns the scalar value `>= 0`, or `-4` (OS-04) for a refused capability or a selector outside the closed set. Supplies `std.os.process` ([THEMIS-STDLIB-001 §9](../stdlib/themis-stdlib.md)). |
| `_themis_rt_process_terminate` | `(cap: i64, target: i64, signal: i64) -> i32` | Requires a live `process_control` root grant with the audit marker; V1 profile scope: `target == 0` records a self termination request and `signal` is closed `{15}` (SIGTERM); returns `0` success, `1` capability refused or missing audit (OS-04), `2` signal or selector outside the closed V1 set, `3` target refused (any `target != 0` is outside the V1 profile), `4` host failure. Supplies `std.os.process` ([THEMIS-STDLIB-001 §9](../stdlib/themis-stdlib.md)). |
| `_themis_rt_random` | `(source: i64, ptr: i64, len: i64) -> i64` | No capability (the entropy source is an explicit parameter); `source` is closed: 0 = platform OS entropy, any other value returns `-1` (CRY-04); `len <= 0`, or `ptr == 0` with `len > 0`, returns `-2` (CRY-03); returns `len` filled bytes on success. Supplies `std.crypto.random` ([THEMIS-STDLIB-001 §10](../stdlib/themis-stdlib.md)). |
| `_themis_rt_capability_grant` | `(symbol_ptr: i64, symbol_len: i64, boundary_ptr: i64, boundary_len: i64) -> i64` | Fetch the provisioned handle for the exact `(capability_symbol_id, boundary)` pair declared in the object's `entry_grants` record (§7.1), both identifiers passed as a string pair `(ptr, len)` per the text argument convention below; returns the provisioned `capability` handle (live and accepted by `_themis_rt_capability_check`), or `0` when the pair is not provisioned or the grant is non-attenuable and lacks the audit marker. Traced to the compiler-emitted `capability_grant` instruction of §3.5, not to a manifest host binding. |
| `_themis_rt_net_bind` | `(cap: i64, host_ptr: i64, host_len: i64, port: i64, transport: i64) -> i64` | Requires a live capability of class `network` with the `call` right. `host` is a `Text` argument (text argument convention below) holding an address literal (an IPv4 dotted quad in the V1 profile); `port` is 0..65535 (0 = ephemeral); `transport` is closed: 1 = TCP stream, 2 = UDP datagram. Creates a bound socket handle in the host runtime handle table. Success returns the packed positive value `(bound_port << 32) \| handle`, where `bound_port` is 1..65535 and `handle < 2^32` (the module unpacks it with `int_shr`/`int_and`); listen returns 0 because the bound port already came from bind. Failures: invalid address or port `-5` (NET-05), address in use `-2` (NET-02), unsupported transport `-10` (NET-10), refused capability `-10`. Supplies `std.net.socket` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_net_listen` | `(cap: i64, handle: i64, backlog: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `call` right and a bound TCP socket handle; `backlog` is closed 1..128 (outside returns `-10`, NET-10). Timeout and cancellation checkpoint as in the common rules below (`-3`, `-4`). Returns `0` on success, else a negative ordinal (`-5`, `-10`, `-1`). Supplies `std.net.socket` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_net_accept` | `(cap: i64, listener: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `call` right and a listening handle. Returns a connection handle `> 0`; timeout `-3`; cancelled `-4`; listening socket not ready or failed `-1` (NET-01); bad handle `-1`. Supplies `std.net.socket` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_net_connect` | `(cap: i64, host_ptr: i64, host_len: i64, port: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `call` right. `host` is a `Text` argument holding an address literal (V1 profile); returns a connected stream handle `> 0`; refused or unreachable `-1` (NET-01); invalid address or port `-5` (NET-05); timeout `-3`; cancelled `-4`; refused capability `-10`. Supplies `std.net.socket` and the protocol modules for their own client connections ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md), §12). |
| `_themis_rt_net_send` | `(cap: i64, handle: i64, data_ptr: i64, data_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `write` right and a live connection handle. `data` is a `Text` argument (manifest parameter kind `text`, expanded to `(ptr, len)`); returns the number of bytes written `>= 0`; closed or broken stream `-1` (NET-01); timeout `-3`; cancelled `-4`. Supplies `std.net.socket` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_net_recv` | `(cap: i64, handle: i64, heap: i64, max_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `read` right and a live connection handle. Allocates a bounded internal buffer through `_themis_rt_alloc(heap, max_len, 1)` (`heap` is the explicit allocator handle, 0 = default heap), reads up to `max_len` bytes (bound 1..65536; outside returns `-10`), frees the buffer and returns the byte count `>= 0` (0 = orderly EOF/close); `-1` stream closed or reset (NET-01); `-3` timeout; `-4` cancelled; `-10` refused. Kept count-only for compatibility; the received bytes are observable through `_themis_rt_net_recv_bytes` (0.5.0 host-buffer fallback) or directly through `_themis_rt_net_recv_into` (0.6.0 zero-copy path). Supplies `std.net.socket` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_net_close` | `(cap: i64, handle: i64) -> i64` | Requires a live `network` handle (any right); closes a connection, listener or UDP socket handle, removing it from the host runtime handle table; returns `0` on success; an unknown or already-closed handle returns `-1` (NET-01, closest listed code); refused capability `-10`. Supplies `std.net.socket` and the protocol and server modules for their own handles ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md), §12, §13). |
| `_themis_rt_net_udp_send` | `(cap: i64, handle: i64, host_ptr: i64, host_len: i64, port: i64, payload_ptr: i64, payload_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `write` right on a bound UDP socket handle. `host` and `payload` are `Text` arguments (manifest parameter kinds `text`, expanded to `(ptr, len)`); sends one datagram to `(host, port)`; returns the number of bytes sent `>= 0`; invalid address or port `-5` (NET-05); timeout `-3`; cancelled `-4`. Supplies `std.net.socket` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_net_udp_recv` | `(cap: i64, handle: i64, heap: i64, max_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `read` right on a bound UDP socket handle; same buffer and allocator rule as `_themis_rt_net_recv` (`max_len` bound 1..65536); returns the datagram byte count `>= 0`; `-1` (NET-01); `-3` timeout; `-4` cancelled; `-10` refused. The sender address is not exposed (recorded gap). Supplies `std.net.socket` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_tls_handshake` | `(cap: i64, conn: i64, server_name_ptr: i64, server_name_len: i64, anchors_ptr: i64, anchors_len: i64, verify_mode: i64, opt_in: i64, entropy_source: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `call` right and a live raw connection handle from `_themis_rt_net_connect`. `server_name` is a `Text` argument; `anchors` is a `Text` argument holding PEM `CERTIFICATE` blocks (the explicit trust anchor parameter value); `verify_mode` is closed: 1 = verify (default), 2 = explicit opt-in disable, any other value returns `-10`; `opt_in` MUST be 1 when `verify_mode` is 2 (otherwise `-10`), the only path that disables verification; `entropy_source` is closed: 0 = platform OS entropy, any other value returns `-10`. 0.5.0 real provider contract (macOS Security.framework SecureTransport + SecTrust, TLS 1.2): `verify_mode` 1 evaluates the peer chain against the supplied anchors only (system roots disabled) with an SSL server-name policy, so a rejected chain or server-name mismatch returns `-7` (NET-07) and an anchor blob that does not parse as at least one certificate returns `-9` (NET-09; an empty or guard-less blob is `-9` before any I/O); any other handshake failure returns `-8` (NET-08); an invalid server name returns `-5` (NET-05); an unsupported parameter returns `-10`; timeout `-3`; cancelled `-4`; bad connection handle `-1`. On success returns the positive handle of a TLS connection usable by `_themis_rt_net_send`, `_themis_rt_net_recv`, `_themis_rt_net_recv_bytes`, `_themis_rt_net_recv_into` and `_themis_rt_net_close`; a failed handshake never returns a positive handle. Supplies `std.net.tls` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_net_resolve` | `(cap: i64, name_ptr: i64, name_len: i64, family: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `call` right. `name` is a `Text` argument holding a host name or numeric literal (name lexical bound 253 bytes); `family` is closed: 0 = default (IPv4 and IPv6), 1 = IPv4 only, 2 = IPv6 only (outside returns `-10`, NET-10). Timeout and cancellation checkpoint as in the common rules below. Returns the bounded address count `>= 1` (cap 8; a resolver result of more than 8 addresses is reported as 8) on success; invalid host name `-5` (NET-05); no address `-6` (NET-06); timeout `-3`; cancelled `-4`; refused capability `-10`. Kept count-only for compatibility (0.5.0); the formatted address elements are returned by `_themis_rt_net_resolve_addr`. Supplies `std.net.dns` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |

| `_themis_rt_net_recv_bytes` | `(cap: i64, handle: i64, heap: i64, max_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `read` right and a live connection handle (raw TCP or TLS). Compatibility host-buffer fallback (0.6.0): the direct-into zero-copy path for receives is `_themis_rt_net_recv_into`. Allocates a host buffer of `max_len` bytes from the explicit allocator handle `heap` (0 = default heap; `max_len` bound 1..65536, outside returns `-10`), reads up to `max_len` bytes and returns the positive **host-buffer handle** whose `_themis_rt_buf_len` is the byte count read (`0` = orderly EOF); the bytes are observable through `_themis_rt_buf_len`/`_themis_rt_buf_copy` and the buffer is released with `_themis_rt_buf_release` (or at `_themis_rt_fini`). Failures: `-1` stream closed or reset (NET-01), `-3` timeout, `-4` cancelled, `-10` bad `max_len` or refused capability. Supplies `std.net.socket`, `std.net.tls` and the protocol modules ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md), §12). |
| `_themis_rt_net_udp_recv_bytes` | `(cap: i64, handle: i64, heap: i64, max_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Compatibility host-buffer fallback (0.6.0; the direct-into path for UDP is `_themis_rt_net_udp_recv_into`). Same buffer/allocator/error contract as `_themis_rt_net_recv_bytes` for a bound UDP socket handle; returns a host-buffer handle whose length is the datagram byte count; the sender address is still not exposed. Supplies `std.net.socket` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_tls_accept` | `(cap: i64, listener: i64, cert_ptr: i64, cert_len: i64, key_ptr: i64, key_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `call` right and a live listening TCP handle. Accepts one raw connection (bounded by `timeout_ms` with the cancellation checkpoint) and completes a server-side TLS 1.2 handshake with the PEM certificate chain `cert` (`CERTIFICATE` blocks, leaf first) and PEM private key `key` (PKCS#1 `RSA PRIVATE KEY`, SEC1 `EC PRIVATE KEY`, or PKCS#8 `PRIVATE KEY` with RSA or P-256 EC); the in-process TLS server peer for loopback tests. Returns a positive TLS connection handle usable by `_themis_rt_net_send`/`_themis_rt_net_recv`/`_themis_rt_net_recv_bytes`/`_themis_rt_net_close`; a malformed or guard-less identity returns `-10` (NET-10); handshake failure `-8` (NET-08); timeout `-3`; cancelled `-4`; bad listener handle `-1`. Supplies `std.net.tls` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_net_resolve_addr` | `(cap: i64, name_ptr: i64, name_len: i64, family: i64, index: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Compatibility host-buffer fallback (0.6.0; the direct-into path is `_themis_rt_net_resolve_addr_into`). Requires the `call` right. Resolves `name` under the closed `family` set 0/1/2 exactly like `_themis_rt_net_resolve` (bounded to the eight-address cap) and returns a positive **host-buffer handle** holding the formatted address text of the 0-based element `index` — an IPv4 dotted quad for an IPv4 element or the canonical compressed form for an IPv6 element (ASCII, no terminator); the bytes are read through `_themis_rt_buf_len`/`_themis_rt_buf_copy` and released with `_themis_rt_buf_release`. A negative `index` returns `-5` (NET-05); an index at or above the resolved count returns `-6` (NET-06); invalid host name `-5`; no address `-6`; timeout `-3`; cancelled `-4`; refused capability or family outside 0..2 `-10`. Supplies `std.net.dns` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_read_bytes` | `(cap: i64, handle: i64, heap: i64, max_len: i64) -> i64` | Requires the `read` right and a live file handle; reads up to `max_len` bytes (bound 1..65536) into a host buffer allocated from the explicit allocator handle `heap` (0 = default heap) and returns the positive **host-buffer handle** whose length is the byte count read (`0` at EOF); the bytes are observable through `_themis_rt_buf_len`/`_themis_rt_buf_copy` and released with `_themis_rt_buf_release`. Failures: `-3` capability refused (FS-03), `-4` bad length/allocation/I/O (FS-04), `-5` unknown handle (FS-05), `-6` non-file handle (FS-06). Supplies `std.fs.file` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_fs_dir_name_bytes` | `(cap: i64, token: i64, heap: i64) -> i64` | Compatibility host-buffer fallback (0.6.0; the direct-into path is `_themis_rt_fs_dir_name_into`). Requires the `read` right and a live directory-entry token; returns a positive **host-buffer handle** holding the UTF-8 name bytes of the entry (no terminator), allocated from the explicit allocator handle `heap` (0 = default heap); observed through `_themis_rt_buf_len`/`_themis_rt_buf_copy` and released with `_themis_rt_buf_release`. Failures: `-3` capability refused (FS-03), `-4` allocation failure (FS-04), `-5` unknown token (FS-05), `-6` non-token handle (FS-06). Supplies `std.fs.dir` ([THEMIS-STDLIB-001 §8](../stdlib/themis-stdlib.md)). |
| `_themis_rt_buf_len` | `(handle: i64) -> i64` | Host-buffer accessor: returns the byte length `>= 0` of a live host buffer, or `-1` for an unknown or released handle (including handles of any other kind). Portable across targets. Supplies `std.fs.file`, `std.fs.dir`, `std.net.socket`, `std.net.tls`, `std.net.dns` and the protocol modules. |
| `_themis_rt_buf_copy` | `(handle: i64, buf_ptr: i64, buf_len: i64) -> i64` | Host-buffer accessor: copies the whole buffer into the module-provided `(buf_ptr, buf_len)` buffer only when `buf_ptr > 0` and `buf_len >= length` (no partial copy); returns the full byte length in every case (a length query when `buf_ptr == 0`, and `buf_len` may be 0), or `-1` for an unknown or released handle. The module buffer is supplied by the text argument convention `(ptr, len)` and must be a heap-allocated (writable) value; the host never retains the pointer. Portable across targets. Supplies the same modules as `_themis_rt_buf_len`. |
| `_themis_rt_buf_release` | `(handle: i64) -> i64` | Host-buffer accessor: releases a live host buffer and its allocation; returns `0` on success and `-1` for an unknown, already-released or non-buffer handle. A buffer still live at `_themis_rt_fini` is released by the runtime. Portable across targets. Supplies the same modules as `_themis_rt_buf_len`. |
| `_themis_rt_net_recv_into` | `(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `read` right and a live TCP or TLS connection handle. `buf_len` is closed 1..1048576 and `buf_ptr > 0`; reads up to `buf_len` bytes **directly into the caller-owned module buffer** `(buf_ptr, buf_len)` and returns the byte count `0..=buf_len` (`0` = orderly EOF), or `-1` closed/reset (NET-01), `-3` timeout, `-4` cancelled, `-10` bad buffer/parameter or refused read right/capability. No host allocation, no host-buffer handle and no pointer retention; the host borrows the buffer only for the call. Supplies `std.net.socket`, `std.net.tls` and the protocol modules (THEMIS-STDLIB-001 §11, §12, §13). |
| `_themis_rt_net_udp_recv_into` | `(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `read` right on a bound UDP socket handle. Same direct-into buffer rule and `buf_len` bound 1..1048576 as `_themis_rt_net_recv_into`; reads one datagram up to `buf_len` directly into the caller buffer and returns the datagram byte count (excess datagram bytes are discarded exactly as in the bounded `_themis_rt_net_udp_recv`); sender address is not exposed. Failures `-1`, `-3`, `-4`, `-10`. No host allocation or host-buffer handle. Supplies `std.net.socket` (THEMIS-STDLIB-001 §11). |
| `_themis_rt_net_resolve_addr_into` | `(cap: i64, name_ptr: i64, name_len: i64, family: i64, index: i64, timeout_ms: i64, cancel_scope: i64, buf_ptr: i64, buf_len: i64) -> i64` | Requires the `call` right. Resolves `name` under the closed `family` set 0/1/2 exactly like `_themis_rt_net_resolve_addr` and formats the 0-based element `index` directly into the caller buffer `(buf_ptr, buf_len)`. `buf_len` must be positive (no upper bound; the formatted IPv4/IPv6 text is at most 45 bytes and only those bytes are written); returns the formatted length 1..45 on success. `-10` when `buf_len` is smaller than the formatted text (nothing written), family outside 0..2, bad capability or bad parameter; `-5` invalid name or negative index; `-6` index at/above the count or no address; `-3` timeout; `-4` cancelled. No host allocation and no host-buffer handle. Supplies `std.net.dns` (THEMIS-STDLIB-001 §11). |
| `_themis_rt_fs_dir_name_into` | `(cap: i64, token: i64, buf_ptr: i64, buf_len: i64) -> i64` | Requires the `read` right and a live directory-entry token. `buf_len` must be positive (no upper bound); copies the entry-name UTF-8 bytes directly into the caller buffer and returns the byte length, or `-4` when the name does not fit (nothing written), `-3` refused capability, `-5` unknown token, `-6` non-token handle. No host allocation and no host-buffer handle. The entry name is owned by the host directory snapshot, so one copy from that snapshot into the caller buffer is unavoidable; this path removes the host allocation, handle and `buf_copy` round trip. Supplies `std.fs.dir` (THEMIS-STDLIB-001 §8). |
| `_themis_rt_output_open_path` | `(ptr: i64, len: i64) -> i64` | Bootstrap output sink (ABI 0.6.0): `path` follows the text argument convention `(ptr, len)`; opens or truncates the file at `path` and returns a positive buffered output-sink handle (`1 <= handle < 2^32`), or `-1` when the path is empty or invalid, contains NUL, or cannot be opened. The host runtime buffers writes (64 KiB buffered writer) and never returns the accumulated bytes as a module value. Bound only to the bootstrap module `selfhost.compiler` through `std/host-bindings.json`; not available to any published stdlib or language module, so no generic file-write access is exposed. The bootstrap launcher creates the temporary path and owns the file lifecycle; the compiler receives only the opaque handle. No capability argument: this is a bootstrap trust-boundary primitive, not a general filesystem capability path. |
| `_themis_rt_output_append` | `(handle: i64, ptr: i64, len: i64) -> i32` | Bootstrap output sink (ABI 0.6.0): appends `data` (`Text` convention `(ptr, len)`) to the live output sink `handle`; returns `0` on success and `1` for an unknown or non-output handle, invalid `(ptr, len)`, or write failure. The host copies the bytes into the buffered sink during the call and retains no module pointer; bound only to `selfhost.compiler`. |
| `_themis_rt_output_close` | `(handle: i64) -> i32` | Bootstrap output sink (ABI 0.6.0): flushes and closes the output sink `handle` and removes it from the host handle table; returns `0` on success and `1` for an unknown or non-output handle or a flush failure. The bootstrap launcher calls it before assembling the output; bound only to `selfhost.compiler`. |

| `_themis_rt_task_set_deadline` | `(scope: i64, deadline_ns: i64) -> i32` | Sets an absolute monotonic deadline in nanoseconds (same basis as `_themis_rt_clock_monotonic`) on a structured task scope; a non-positive scope is auto-created like `_themis_rt_task_cancel`. Returns `0` on success and `1` for a non-positive scope. `_themis_rt_task_checkpoint` returns `1` when cancelled, else `2` when a deadline is set and the monotonic clock is at or past it, else `0`. Supplies the structured task scope deadline of `std.sync.task` ([THEMIS-STDLIB-001 §4](../stdlib/themis-stdlib.md)). |
| `_themis_rt_tls_loopback` | `(cap: i64, cert_ptr: i64, cert_len: i64, key_ptr: i64, key_len: i64, server_name_ptr: i64, server_name_len: i64, anchors_ptr: i64, anchors_len: i64, verify_mode: i64, opt_in: i64, entropy_source: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `call` right. Runs a client TLS 1.2 handshake against an in-process server TLS 1.2 handshake over a fresh loopback TCP pair with the PEM certificate chain `cert` and PEM private key `key`, applying the same closed policy checks and verification rules as `_themis_rt_tls_handshake` (`server_name`, `anchors`, `verify_mode`, `opt_in`, `entropy_source`, timeout and cancel checkpoints). On success returns the packed value `(server_handle << 32) \| client_handle`, where both are positive TLS connection handles usable by `_themis_rt_net_send`, `_themis_rt_net_recv`, `_themis_rt_net_recv_bytes`, `_themis_rt_net_recv_into` and `_themis_rt_net_close`; the module unpacks it with `int_shr`/`int_and`. Failures: `-10` unsupported parameter or malformed identity, `-5` invalid server name, `-9` anchors missing or malformed, `-7` certificate verification or server-name failure, `-8` other handshake failure, `-3` timeout, `-4` cancelled. This is the local loopback TLS peer for single-threaded fixtures (`std.net.tls`); it never fabricates a handshake. Supplies `std.net.tls` ([THEMIS-STDLIB-001 §11](../stdlib/themis-stdlib.md)). |
Common rules for the eighteen rows added at 0.3.0: they use the AAPCS64 integer class only, with no struct return and no floating point; a negative `i64` return encodes a library failure code ordinal `-(NN)`, where `NN` is the two-digit ordinal of the matching `STD-E-<AREA>-NN` code (FS 1..6, OS 1..6, CRY 1..5), and `>= 0` is success; `_themis_rt_process_init` and `_themis_rt_process_terminate` return non-negative `i32` status values instead; the capability rights mask bits are `read` = 1, `write` = 2, `call` = 4 and `attenuate` = 8 (§3.5); a capability that is not live, has the wrong class, lacks the required right or lacks the audit marker is refused with `-3` for `filesystem` (FS-03) and `-4` for `process_control` (OS-04); file handles, directory handles and directory-entry tokens are allocated from the host runtime handle table and are positive, with `0` never a valid handle; the host copies path, name and identifier bytes during the call and never retains the pointer.

Common rules for the eleven rows added at 0.4.0: they use the AAPCS64 integer class only, with no struct return and no floating point; a negative `i64` return encodes the library failure code ordinal `-(NN)` matching `STD-E-NET-NN` for NET 1..10 (`-1` to `-10`), and `>= 0` is success; the first argument is the capability handle `cap`, checked as a live capability of class `network` with the operation right mask (`call` = 4 for bind, listen, accept, connect, resolve and handshake; `write` = 2 for send and udp_send; `read` = 1 for recv and udp_recv; no right beyond a live `network` handle for close), and a capability that is not live, has the wrong class or lacks the required right is refused with `-10` (NET-10, the closest listed code); `Text` arguments follow the text argument convention below and the host copies the bytes during the call and never retains the pointer; every blocking symbol takes `timeout_ms: i64` and `cancel_scope: i64` (0 = no cancel token), and the host checks in the order capability, argument validation, cancellation checkpoint (`_themis_rt_task_checkpoint(cancel_scope)` returning 1 gives `-4`), timeout (`timeout_ms <= 0` means the declared timeout is already expired and gives `-3`; a positive timeout bounds the blocking wait and expiry gives `-3`); connection, listener and UDP socket handles are allocated from the host runtime handle table and are positive integers below 2^32, with `0` never a valid handle, and `_themis_rt_net_close` removes the handle and drops the socket. The 0.4.0 TLS row was policy-only and is superseded by 0.5.0: `_themis_rt_tls_handshake` performs a real handshake and returns a TLS connection handle (see its row and the 0.5.0 common rules below).

Text argument convention (0.3.0): a `Text` argument of a host symbol is passed as two i64 integer-class argument registers `(ptr, len)` in that order (pointer first, byte length second), and the host-binding manifest `signature.params` entry `text` expands to those two ABI arguments (manifest `schema_version` 0.0.2). UTF-8 path and environment-name arguments follow the source policy of ASCII; the runtime treats the bytes as opaque. This is an implementation convention of this section, not a new symbol.

Common rules for the eleven rows added at 0.5.0: they use the AAPCS64 integer class only (no struct return, no floating point); `Text` arguments follow the text argument convention `(ptr, len)` and the host copies the bytes during the call and never retains the pointer; a negative `i64` return is a NET or FS ordinal matching the producing symbol's row or a host-buffer accessor failure `-1`; a positive return from a producer is a host-buffer handle (`1 <= handle < 2^32`), a positive return from `_themis_rt_tls_accept`/`_themis_rt_tls_handshake` is a TLS connection handle, and `0` is never a valid handle.

Host-buffer convention (0.5.0): a host buffer is a host-owned byte buffer addressed by a positive handle in the host runtime handle table, allocated by the producing symbol from its explicit allocator handle argument (`heap`; `0` = default heap) or, where the row has no `heap` argument, from the default heap. The producer returns the handle; the byte length is read with `_themis_rt_buf_len`, the bytes are copied into a module-provided writable buffer with `_themis_rt_buf_copy(handle, buf_ptr, buf_len)` — where `(buf_ptr, buf_len)` is the text argument convention expansion of a heap-allocated `Text` value of the declared capacity — and the buffer is released with `_themis_rt_buf_release(handle)`. No partial copy is made: a target buffer smaller than the host buffer returns the full length and copies nothing. The host never retains the module pointer and `_themis_rt_buf_copy` returns the length so a caller can size a buffer first. A host buffer still live at `_themis_rt_fini` is released by the runtime; accessing a released handle is `-1`, never a fault. The convention is the replacement for the pre-0.5.0 "received bytes are not observable" gap (Q7): receive, file-read and directory-name bytes are observable in module code through it.

Common rules for the five rows added at 0.6.0 (the four direct-into read rows and `_themis_rt_alloc_checked`): they use the AAPCS64 integer class only (no struct return, no floating point); `Text` arguments follow the text argument convention `(ptr, len)` and the host copies the bytes during the call and never retains the pointer; a negative `i64` return from a direct-into row is the NET, DNS or FS ordinal named in the row; the capability checks and right masks are the same as the host-buffer sibling row (`read` for receive, file and directory name; `call` for resolve), with a refused capability returning `-10` for the network/DNS rows and `-3` for the directory-name row. The direct-into rows create no host-buffer handle, call no host allocator and consume no runtime resource budget. Host status `-11` (`HOST-E-RESOURCE`) is the resource/quota-failure status of host-buffer producers and allocation-backed host reads; a direct-into read does not allocate on its direct path and normally returns only its row ordinals, but a provider or host resource failure returns `-11`, which the standard-library read mappings map to `STD-E-MEM-01` (allocation failed). The `-11` status does not collide with any direct-into row ordinal (the direct-into rows use `-1`, `-3`, `-4`, `-5`, `-6`, `-10`); `_themis_rt_alloc_checked` uses its own `-1`/`-2`/`-3` statuses and is not a read operation.

Direct-into convention (0.6.0): a direct-into host symbol borrows the caller-owned module buffer `(buf_ptr, buf_len)` for the duration of the call and writes the read bytes directly into it; it never retains the pointer, creates no host-buffer handle, calls no allocator and needs no `_themis_rt_buf_len`/`_themis_rt_buf_copy`/`_themis_rt_buf_release` accessor. The caller buffer is a module `Text` value whose `(ptr, len)` is its text argument expansion; `len` is the capacity, not the initialized length. On success only bytes `[0, n)` are defined and bytes `[n, len)` are unchanged; on a negative result the buffer contents are unspecified and must not be used. Stream reads are bounded reads returning the bytes delivered up to `len` and writing nothing beyond `len`; DNS and directory-name reads write nothing and return `-10`/`-4` when the whole value does not fit. The caller must pass a freshly allocated or quiescent buffer that is not read or written through another live alias while the call runs; after a successful call the initialized prefix is treated as immutable. The V1 type system does not enforce uniqueness of `Text` values, so this is a caller obligation (the same initialization convention the 0.5.0 `_themis_rt_buf_copy`/read-into path already relies on). A `buf_ptr <= 0` or a zero/out-of-range `buf_len` is rejected before any memory access; the caller-supplied pointer is trusted under the same ABI caller contract as `_themis_rt_fs_read`, `_themis_rt_fs_write` and `_themis_rt_buf_copy`. `_themis_rt_fs_read` is already a direct-into read for a caller buffer and is reused by `std.fs.file/file_read_into` through a `text`-buffer binding; the four symbols above extend the same convention to network/TLS, UDP, DNS and directory names. The 0.5.0 host-buffer producers and accessors remain the length-query and fallback path; they are not zero-copy.

Bootstrap output-sink convention (0.6.0): the three output-sink symbols are published rows of the closed 0.6.0 host symbol set solely so the bootstrap self-host compiler can stream TIR to a launcher-owned file without accumulating the full document in memory; they are bound only to `selfhost.compiler` in `std/host-bindings.json` and MUST NOT be bound to any stdlib module. The launcher opens the temporary section files and passes the handles to the compiler, closes/flushes the sinks, concatenates the sections in canonical order and renames the result; the compiler writes only opaque handles. No capability argument is used because this is a bootstrap trust-boundary interface, not a language filesystem operation.

The set remains closed after this MINOR extension: a native artifact MUST NOT reference any host-provided symbol outside the sixty-nine rows of this table, and the set may grow only by a further MINOR version of this artifact.

Runtime allocation rule: an operation that allocates (`alloc`, `region_alloc`, a `text`/`bytes` value whose storage is created) passes its allocator handle explicitly (DR-LDS-O06: there is no implicit default allocator); the ABI shows the handle as an 8-byte integer-class value and the runtime call carries it as the first argument. A `0` allocator handle is UB before the call.

### 3.5 Capability and entry-grant boundary

- Capabilities originate only at a declared boundary (DR-LDS-O13). The native program boundary is the module export table plus the host boundary record: an export-table entry `kind: "capability"` names a capability `symbol_id` and a `declaration.boundary` identifier; the host provisions the root grant handles for exactly those boundary identifiers before `_themis_main` runs and stores them in the module metadata's grant table (§7.1, `entry_grants`). `_themis_rt_init` performs this provisioning on behalf of the startup object, so the startup object carries no per-grant code. Provisioning applies to any object that declares an exported capability grant — a program object or a library object — and `entry_grants` is empty only when the object declares no exported capability grant. No ambient authority is provided: there is no host call that grants a capability not listed in `entry_grants`.
- Each `entry_grants` item is the closed record `{capability_symbol_id, boundary, class, audit}`: `capability_symbol_id` is the capability export's `symbol_id`; `boundary` is the declared boundary identifier (`declaration.boundary`); `class` is the capability class identifier of the declaration; `audit` is the audit-marker boolean of the `grant` declaration. `audit` MUST be `true` for the non-attenuable classes, and provisioning MUST refuse a non-attenuable grant whose `audit` flag is not `true`. The root-grant default rights are: class `filesystem` read|write = 3; class `process_control` all four rights = 15. Module code obtains a provisioned handle only through the `capability_grant` lowering, which lowers to `_themis_rt_capability_grant` (§3.4) with the constant `(capability_symbol_id, boundary)` strings and returns the handle provisioned from `entry_grants`, or `0` when the pair is not provisioned.
- A capability value in ABI profile 0.0.1 is an 8-byte handle (§2.1). A `capability_grant` instruction at a declared boundary receives the provisioned handle from the grant table through `_themis_rt_capability_grant`; `capability_derive` computes a narrowed handle whose rights are a subset of the parent rights through `_themis_rt_capability_derive(parent, rights_mask)` (rights bits read = 1, write = 2, call = 4, attenuate = 8; a widening request, a non-attenuable parent class or an empty or out-of-set mask returns `0`); `capability_revoke` marks the handle dead in the host capability table through `_themis_rt_capability_revoke(handle)` at lexical region or scope exit; `_themis_rt_capability_class(handle)` reports the closed class tag (`0` generic default, `1` filesystem, `2` network, `3` process_control, `4` ffi, `5` device, `-1` not live) so policy evaluation can observe a missing or mismatched capability class. Using a `0` handle or a revoked handle without a `capability_rights` check is UB; with a check the failure takes the record's `failure_behavior` (§4).
- Effects declared in TIR do not change the ABI: an effect set is not passed at run time. The runtime authority for a capability-gated operation is the capability handle, not an effect tag.

## 4. Trap and undefined-behaviour boundary

### 4.1 Defined behaviour and the agreement rule

For a program whose execution stays inside the defined-behaviour boundary of this section, native execution MUST produce the same observable behaviour (result value, exit status, runtime-check behaviour) as the reference TIR evaluator. Behaviour outside the boundary is **undefined**; the compiler may assume it never occurs and the artifact makes no promise about it.

### 4.2 Undefined-behaviour list (closed for ABI profile 0.0.1)

| ID | Undefined behaviour |
|---|---|
| UB-01 | Reading a padding byte of a composite (record, tuple, enum, result, option, array) as value data, or depending on padding being a particular byte. |
| UB-02 | An invalid tag or discriminator value of an `enum`, `result` or `option` (outside the valid tag set of §2.3). |
| UB-03 | A `bool` with a byte outside `{0x00, 0x01}`. |
| UB-04 | Reading payload bytes beyond the active alternative's payload size of a sum type. |
| UB-05 | Reaching an `unreachable` terminator. |
| UB-06 | Integer division or remainder by zero, and `div` of `INT64_MIN` by `-1`, unless the operation is guarded by a `divide_by_zero` or `overflow` runtime check (§4.3). |
| UB-07 | An array or slice index outside `0..len-1` (or a negative index) when the access is not guarded by a `bounds` or `range` runtime check. |
| UB-08 | Dereferencing a `borrow` that is null or past its region lifetime; reading a `slice` with `len < 0`, or with `len > 0` and `ptr == 0`, or with `ptr` misaligned to `align(T)`. |
| UB-09 | Using a `0` `allocator`, `region`, `arena` or `capability` handle; using a revoked capability handle when no `capability_rights` check guards the use. |
| UB-10 | Calling a `fn` value that is `0`, or calling with parameters that do not match the `fn` type. |
| UB-11 | Retaining a `borrow` past its region lifetime or a large-composite by-address argument pointer past the call. |
| UB-12 | A data race: a non-atomic read or write concurrent with a write (atomic or not) to the same location, or two conflicting accesses where at least one is non-atomic (the DRF-SC subset of DR-LDS-D04). |
| UB-13 | A misaligned access to `i64`, `f64`, an 8-byte handle, or the `ptr` field of a fat value (align 8); an atomic access whose address is not aligned to `align(T)`. |
| UB-14 | A value of an `atomic<T>` accessed atomically with a `T` outside `{i64, f64, bool}` (that construct is rejected earlier as unsupported, never lowered non-atomically). |
| UB-15 | Passing a non-16-byte-aligned `sp` into a call or relying on a red zone below `sp`. |
| UB-16 | Signed overflow of `i64` arithmetic when no `overflow` runtime check guards the operation (wrapping is defined only where the semantics of the operator says so; the check, when present, decides the failure behaviour). |

Where the language specification defines a wrapping result for an operator, that operator is defined as two's-complement wrapping and is not UB; the ABI profile defers to the language specification on the operator semantics and only fixes how the guarded check of UB-06 and UB-16 is lowered.

### 4.3 Runtime-check lowering and panic

A runtime check is recorded in the TIR module `runtime_checks` array with the closed record of [THEMIS-TIR-SCHEMA-001 §1.2.4](../tir/themis-tir-schema.md) and [THEMIS-DIAG-REG-001 §5](../diagnostics/themis-diagnostics-registry.md): `check_id` matching `^rc\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+\.[0-9]+$`, `check_kind` in the closed 10-member set, `program_point`, `inputs`, `failure_behavior` in `{trap, panic_record, return_error, abort}`, `mandatory`/`policy_selected` (exactly one true), `removable_under`, `evidence_ref`.

Lowering rule per check kind:

| `failure_behavior` | Lowering |
|---|---|
| `trap` | Evaluate the condition; when it is false, call `_themis_rt_panic(record_ptr, record_len)` with a record whose `failure_behavior=trap`; host writes the line and executes `brk #0`. |
| `panic_record` | Same call with `failure_behavior=panic_record`; host writes the line and calls `abort()`. |
| `abort` | Same call with `failure_behavior=abort`; host writes the line and calls `abort()`. |
| `return_error` | No `_themis_rt_panic` call. The failure branch returns or propagates the typed error value on the `Result`/`Option` path defined by TIR (`propagate`, `convert`, `failure_path`); no process termination occurs. |

- The check is emitted at the `program_point` (`function`, `block`, optional `instruction`) it names, before the checked operation.
- The TIR `panic` instruction (closed classes `invariant_violation`, `resource_exhaustion`, `explicit_abort`) lowers to `_themis_rt_panic` with the record of its `runtime_check_id`; the module `termination` clause was already checked against `abort`/`unwind`. In ABI profile 0.0.1 the native profile supports `abort` only (DR-LDS-O09 default); a module that declares `termination: "unwind"` is rejected by the native backend as an unsupported construct (no unwinding tables, no destructor run, no linear-value release are promised). Mixing abort and unwind is already rejected at load time.
- Mandatory checks (`mandatory: true`, `removable_under: null`) MUST NOT be removed by any pass; a check with `removable_under` naming a proven static fact MAY be removed only by the pass that owns that proof, and the removal is recorded in the transformation record (§7.3).
- A runtime check is never promoted to a static proof and the artifact never presents it as one ([THEMIS-ASSURANCE-SPEC-001 §14](../assurance/themis-assurance-spec.md)).

### 4.4 Native runtime-check record (`themis.runtime_check.v1`)

Every check site that can call `_themis_rt_panic` carries one ASCII record string, emitted once per check site in `__TEXT,__const` under a local symbol (§3.3), passed as `(ptr, len)` in `x0`, `x1`:

```text
themis.runtime_check.v1;check_id=<check_id>;check_kind=<check_kind>;failure_behavior=<failure_behavior>;program_point=<function>.<block>[.<instruction>];mandatory=<0|1>
```

- Field order is fixed; separators are `;` and field `=`; no spaces; no trailing separator; ASCII only; no newline inside the record.
- `<check_id>`, `<check_kind>` and `<failure_behavior>` are copied verbatim from the TIR `runtime_checks` record; `<program_point>` is `<function>.<block>` or `<function>.<block>.<instruction>` when `program_point.instruction` is present; `<mandatory>` is `1` when `mandatory` is true and `0` when the check is policy-selected.
- The host line on stderr is exactly `themis-runtime-check: <record>\n` written once; no other runtime text is written by `_themis_rt_panic`.
- The record string is the traceable identifier that links a native failure back to the TIR runtime-check record (`check_id`) and so to the assurance item that declared the check.

## 5. Debug information and source maps from one TIR source-span table

DR-ARCH-D11: "Source maps are emitted as DWARF 5 debug information and an ECMA-426 source map from one TIR source-span table, with no second span source." This section fixes the table and both projections.

### 5.1 The single TIR source-span table (`themis.span_table.v1`)

The TIR schema consumed by this profile (0.0.9; the additive 0.0.10 external-reference surface adds no per-instruction spans) carries `source_revision` and the canonical `source_text` of `unsupported_construct` only; instruction-level source spans are not TIR fields in 0.0.9 or 0.0.10 ([THEMIS-TIR-SCHEMA-001 §1.11](../tir/themis-tir-schema.md), coverage row TIR-12: partial). The span table is therefore a companion build record produced by the TIR-lowering pass (`themis-tir-lower`) when it bridges ANS source to canonical TIR, bound to TIR node identifiers of the document it describes:

```text
{
  "schema_version": "1.0",
  "record_kind": "span_table",
  "abi_profile_version": "0.0.1",
  "tir_schema_version": "0.0.9",
  "source_revision": "<TIR source_revision>",
  "module_id": "<TIR module.module_id>",
  "rows": [
    {"ordinal": 0, "tir_node_id": "f0.b0.v3", "node_kind": "instruction",
     "source_file": "src/main.ans", "byte_start": 120, "byte_end": 135,
     "line_start": 4, "col_start": 3, "line_end": 4, "col_end": 18,
     "generated": false}
  ]
}
```

Rules:

1. **One table per module build.** The table is written once per build to `span_table.json`; its SHA-256 (over the canonical JSON of the record, RFC 8785) is `span_table_sha256`, recorded in the build provenance (§6.1) and in the DWARF compile-unit producer string (§5.2). There is no other span source: DWARF and ECMA-426 are pure projections of these rows and MUST NOT consult ANS source or TIR independently for a span.
2. **Row order** is strict ascending `ordinal`, assigned by a TIR walk that is deterministic: functions in `module.functions` order; for each function the blocks in declared order; within a block the instructions in declared order and then the terminator; function-level rows (if present) precede block rows. `ordinal` is 0-based and contiguous.
3. **`tir_node_id`** grammar: function `f<n>`; block `f<n>.b<m>`; instruction `f<n>.b<m>.v<k>` (the instruction `id`); terminator `f<n>.b<m>.term`. `node_kind` is from the closed set `function`, `block`, `instruction`, `terminator`.
4. **Source coordinates:** `source_file` is a path relative to the source root using `/` separators, no leading `/`, no `..`, no host path, no absolute path; `byte_start < byte_end` are 0-based byte offsets into the source file; `line_start`, `col_start`, `line_end`, `col_end` are 1-based; because the canonical source is ASCII-only ([THEMIS-LANG-LDS-001 §3](../language/themis-language-design-spec.md), L-03), a column equals a byte offset within the line plus one.
5. **`generated: true`** marks a node with no source span (synthetic or compiler-introduced code). Such a row MUST have `source_file: ""` and every offset and coordinate `0`. A `generated: false` row MUST have a non-empty `source_file` and positive coordinates.
6. **Uniqueness.** Each `tir_node_id` appears at most once. A module build with a duplicate, a missing coordinate or a non-ASCII path is rejected.
7. **Stability.** Rebuilding the same inputs yields a byte-identical `span_table.json` and the same `span_table_sha256`.

### 5.2 DWARF 5 projection

The native object carries DWARF 5 debug sections: `.debug_info`, `.debug_line`, `.debug_str`, `.debug_line_str`, `.debug_abbrev` (DWARF version field 5 everywhere). Required content:

| DWARF item | Required value |
|---|---|
| `DW_TAG_compile_unit` `DW_AT_producer` | `themis-llvm <driver_version>; Themis TIR 0.0.9; Themis ABI 0.0.1; clang <clang_version>; span_table_sha256=<hex>` where `<clang_version>` is the pinned `major.minor.patch` plus build identifier of §6.3 and `<driver_version>` is the lowering driver version |
| `DW_AT_language` | `0x8000` (the low user-defined DWARF language code; registered by this artifact for Themis ANS) |
| `DW_AT_name` | the `source_file` of the module primary source (the source file of the first `function` row), relative, `/` separator |
| `DW_AT_comp_dir` | empty string `""` (no host path; reproducible builds, WP-20) |
| `DW_AT_stmt_list` | offset of the `.debug_line` program |
| `DW_AT_low_pc` / `DW_AT_high_pc` | address range of the emitted code for the module |
| `.debug_line` header | DWARF version 5; address size 8; minimum instruction length 4; `maximum_operations_per_instruction = 1`; `line_base = -5`; `line_range = 14`; `opcode_base = 13`; standard opcode lengths as DWARF 5; directory entry 0 = `""` (comp dir) and no other directory; file table: file index 0 = primary source file, files 1..n = the remaining distinct `source_file` values of the span table sorted in strict lexicographic byte order; each file entry carries `DW_LNCT_path` only (no `DW_LNCT_timestamp`, no `DW_LNCT_size`, no MD5) |
| Line rows | Exactly one line row per span-table row with `generated: false`, in ascending `ordinal` order, each carrying `address`, `file`, `line = line_start`, `column = col_start`, `is_stmt` true for instruction and terminator rows and false for function and block rows. `address` is the address of the first machine instruction emitted for the `tir_node_id`; the row covers `[address, next row address)` when addresses differ, and when several rows share one address the later rows are emitted without advancing the address (DWARF multi-row sequence) |
| `.debug_info` subprograms | one `DW_TAG_subprogram` per TIR function: `DW_AT_name` = `symbol_id`, `DW_AT_linkage_name` = the Mach-O symbol without the leading underscore (the bare name), `DW_AT_low_pc`/`DW_AT_high_pc` = function code range, `DW_AT_decl_file`/`DW_AT_decl_line` from the function row when it is not generated |
| Base types | `DW_TAG_base_type` for `i64` (`DW_ATE_signed`, byte size 8, name `i64`), `bool` (`DW_ATE_boolean`, byte size 1, name `bool`), `f64` (`DW_ATE_float`, byte size 8, name `f64`) |
| Record types | `DW_TAG_structure_type` per structural record type used in a function signature or body, with `DW_TAG_member` offset `DW_AT_data_member_location` equal to the §2.2 byte offset and `DW_AT_type` equal to the mapped field type; `DW_AT_byte_size` equal to the §2.2 size |
| Sum types | `DW_TAG_variant_part` per enum/result/option type used, with the `i32` discriminator member at offset 0 and one `DW_TAG_variant` per tag value pointing at the payload member at offset 8 |

Prohibitions: no absolute host path, no timestamp, no `DW_AT_producer` version other than the pinned toolchain version, no location for a `generated: true` row, no second file table order, no line row for a node absent from the span table.

### 5.3 ECMA-426 source map projection

The build emits one ECMA-426 source map JSON version 3 for the generated assembly listing `<module>.s`:

| Field | Value |
|---|---|
| `version` | `3` (JSON number) |
| `file` | basename of the generated assembly listing, `<module>.s` |
| `sourceRoot` | MUST be absent |
| `sources` | the DWARF file-table order: index 0 is the primary source file, index 1..n the remaining `source_file` values sorted lexicographically; paths relative with `/` separators |
| `sourcesContent` | MUST be absent (the map never embeds source; a trace resolves to the source file on disk by `source_revision`) |
| `names` | array of source-level names: `display_name` of functions in `module.functions` order followed by `let` instruction `name` values in span-table order, deduplicated by first occurrence |
| `mappings` | VLQ mappings, one generated line per span-table row with `generated: false`, ordered by ascending `ordinal`; see rules below |
| sidecar record | `source_map_sha256` (SHA-256 of the map file bytes) and `span_table_sha256` recorded in the build provenance (§6.1) |

Mapping rules:

1. The generated coordinate of a span-table row is the line, 1-based, in the emitted `<module>.s` text on which the first machine instruction emitted for that `tir_node_id` begins, and a generated column that is a synthetic ordinal: the first row that maps to a generated line gets generated column 0, the second row mapping to the same generated line gets column 1, and so on in `ordinal` order. Generated columns do not address bytes of the assembly text; they disambiguate several TIR nodes that share one assembly line. The emitted assembly listing MUST place at most 8 mapped TIR instruction nodes on one assembled line (so the synthetic column stays small).
2. A row maps to `(source index of its source_file, line_start, col_start - 1)` (ECMA-426 original column is 0-based; the span table column is 1-based, so the map emits `col_start - 1`), and optionally the `names` index of the enclosing function `display_name` for instruction rows in a named function.
3. Rows with `generated: true` emit no mapping.
4. Segments are sorted by generated line then generated column; only the first segment of a line may carry generated column 0; relative VLQ fields follow ECMA-426: generated column (absolute reset per line), source index, original line, original column, optional name index.
5. The map file is deterministic: key order as above, two-space JSON indentation is not required (the canonical form is compact JSON, keys in the order of the table), `mappings` has no trailing semicolon.

### 5.4 The single-table trace chain

The trace contract `CMP-MAP-01`:

```text
native artifact address
  -> DWARF line row (address range) -> span-table row (by ordinal == row index)
  -> tir_node_id -> TIR keyed fact -> source_file + byte range (source_revision)
```

and

```text
source-map (file line, generated column) -> generated segment (row ordinal)
  -> span_table row -> tir_node_id -> source_file + line + col
```

- Both directions resolve to the same span-table row and therefore to the same `(source_file, line, col)` and byte range; the two projections never disagree because they are index projections of the same `rows` array.
- `span_table_sha256` is recorded in the DWARF producer string and in the build provenance alongside `source_map_sha256`; a trace whose artifact's `span_table_sha256` differs from the provenance record is broken.
- **Negative test:** mutate one row (`line_start` changed) or drop one `span_table_sha256` binding: the trace MUST fail (hash mismatch or coordinate mismatch at the mutated row), not silently resolve.
- **Trace coverage corpus** for `CMP-MAP-01`: every positive span-table row resolves in both projections; every `generated: true` row resolves in neither projection; one fixture with an inlined or synthetic site (`generated: true`) and one fixture with several files. All three items are required evidence for the `CMP-MAP-01` conformance ID.
- A source map that resolves a location differently from DWARF for the same span-table row is a conformance failure: there is no second span source.

## 6. Pinned toolchain and build provenance

### 6.1 `themis.build_provenance.v1` record

Every native artifact records a build provenance record; the record is a closed JSON object embedded in the object file and written as a sidecar `build_provenance.json` with identical bytes (canonical JSON, RFC 8785; hash = SHA-256 of those bytes).

| Field | Type | Rule |
|---|---|---|
| `schema_version` | string | `"1.0"` |
| `record_kind` | string | `"build_provenance"` |
| `abi_profile_version` | string | `"0.0.1"` |
| `builder` | object | `{name, version}` of the Themis build driver (ASCII, non-empty) |
| `recipe_version` | string | Non-empty identifier of the build recipe of WP-20 |
| `seed_compiler` | object | `{language: "Rust", identity: "rustc", version, minimum_version, build}`: the compiler that built the Themis compiler (seed identity and exact version) and the minimum seed compiler version accepted for the release (DR-ARCH-D11) |
| `toolchain` | object | `{bundle, version, build, triple, data_layout, sdk_version, os_version, pin_form}`: the pinned LLVM/clang toolchain of §6.3 |
| `target` | object | `{triple: "arm64-apple-macosx14.0.0", cpu: "generic", features: []}` |
| `inputs` | object | `{tir_hash, span_table_sha256, module_meta_sha256}`; `tir_hash` is the D-01 record `{canonicalization_version, hash_algorithm, digest}` of the input TIR document |
| `lock` | object or null | `{manifest_sha256, lock_sha256}` when the module was built as a package; `null` when built standalone (WP-20) |
| `reproducible` | boolean | `true` when the build was produced under the hermetic rules of WP-20 (normalized timestamps, stable ordering, no host paths) |
| `attestation` | object or null | Reserved versioned field for later signing; `null` in v1.0 |

Embedded form: the canonical JSON bytes are placed in `__TEXT,__const` under the local symbol `themis_pv_<esc(module_id)>`; the host startup object reads the module metadata record (§7.1) which carries `provenance_len` and the record address, so no NUL terminator is required.

### 6.2 Pinned values recorded for ABI profile 0.0.1

The pin values below were read from the build machine on 31 December 2026 with the pinned tools themselves (`/usr/bin/clang --version`, `/usr/bin/clang -dumpmachine`, `rustc --version`, `sw_vers`), and are the values the build provenance record MUST carry for an artifact produced under this release:

| Field | Pinned value |
|---|---|
| `toolchain.bundle` | `Apple clang` |
| `toolchain.version` | `21.0.0` |
| `toolchain.build` | `clang-2100.5.3.3` |
| `toolchain.triple` | `arm64-apple-macosx14.0.0` (the LLVM canonical spelling; the same machine reports its default machine triple `arm64-apple-darwin27.3.0`, which the profile does not use) |
| `toolchain.data_layout` | `e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-n32:64-S128-Fn32` |
| `toolchain.sdk_version` | `27.3` |
| `toolchain.os_version` | `27.3.1 (26C91)` |
| `toolchain.pin_form` | `major.minor.patch` |
| `seed_compiler.language` | `Rust` |
| `seed_compiler.identity` | `rustc` |
| `seed_compiler.version` | `1.101.0 (4fe83d837 2026-12-22)` |
| `seed_compiler.minimum_version` | `1.101.0` |
| `seed_compiler.build` | `cargo 1.101.0 (6b5fa4792 2026-12-16)` |

### 6.3 Pin rules

1. The LLVM/clang pin is an exact `major.minor.patch` release (with the clang build identifier recorded). A floating `latest`, a minor-only pin, a range, or an unpinned environment lookup MUST NOT be accepted: a build whose provenance record lacks an exact pin fails the build (DR-ARCH-D11 alternative A5 rejected).
2. A pin update is a reviewed change with a rebuild-and-compare test; the provenance record of the rebuild names the new pin. The ABI profile version records the pin values in force for the profile publication; a toolchain pin change does not by itself change the profile version, but the recorded values change and the rebuild-and-compare evidence is required.
3. Every artifact records the pinned toolchain version in its provenance record; the record is required evidence for `CMP-PROV-01`: a build artifact without a provenance record, or with a provenance record whose `toolchain.version` is not an exact `major.minor.patch`, fails the conformance check.
4. No build input may be mutable between the two reproducible builds: the target triple, data layout, clang version, SDK version and seed version are part of the provenance input hash set.

## 7. Module metadata and transformation records

### 7.1 `themis.module_meta.v1` record

The native object carries one module metadata record in `__TEXT,__const` under the local symbol `themis_meta_<esc(module_id)>`; the host startup object receives its address and length and `_themis_rt_init` reads it.

| Field | Rule |
|---|---|
| `schema_version` | `"1.0"` |
| `record_kind` | `"module_meta"` |
| `abi_profile_version` | `"0.0.1"` |
| `module_id` | TIR `module.module_id`, verbatim |
| `generation_id` | TIR `module.generation_id`, verbatim (carried opaquely; used by the reachability registry, DR-ARCH-D13) |
| `module_name` | TIR `module.module_name` |
| `tir_schema_version` | TIR `tir_schema_version` (`"0.0.9"` for the V1 no-import emission tuple consumed by this profile) |
| `tir_hash` | the D-01 record of the input TIR document |
| `export_table` | `{schema_version, exports}` mirror of TIR `module.export_table`; each export adds `native_symbol` (§3.3) and `visibility` (`global` for fn/const exports, `none` for capability exports) |
| `symbol_bindings` | array of `{symbol_id, display_name, native_symbol, binding}` for every function: binding `global` for public functions and `local` for private functions; sorted by `symbol_id` |
| `dispatch_slots` | array of `{export_name, slot_symbol, target_symbol}` for every export entry `kind: "fn"`; sorted by `export_name` |
| `entry_grants` | array of `{capability_symbol_id, boundary, class, audit}` (closed record, as reconciled at revision 0.3.0): the root capability grants provisioned at the program or library boundary (§3.5); `capability_symbol_id` is the capability export's `symbol_id`, `boundary` the declared boundary identifier, `class` the capability class identifier and `audit` the audit-marker boolean; populated for any object that declares an exported capability grant, empty only when the object declares no exported capability grant |
| `runtime_checks` | array of `{check_id, record_symbol, record_len, record_sha256}` sorted by `check_id`: one entry per emitted `themis.runtime_check.v1` string (§4.4) |
| `span_table_sha256` | SHA-256 of the span table record (§5.1) |
| `provenance_symbol` / `provenance_len` | local symbol name and byte length of the embedded provenance record (§6.1) |
| `meta_sha256` | SHA-256 of this record without the `meta_sha256` field (canonical JSON) |

Object metadata mapping. The export table and visibility map onto Mach-O symbol bindings as fixed in §3.3. A `LOAD-01` conformance check reads the metadata record of an object and re-derives: stable `module_id`; `generation_id`; the versioned export table with one entry per export and its `native_symbol` present in the object symbol table with binding `global`; every private function symbol with binding `local`; every dispatch slot present in `__DATA,__data` as an 8-byte pointer; every `runtime_checks` entry present as a local symbol; the `span_table_sha256` and `provenance_symbol` resolvable. A missing entry, a binding mismatch or a symbol absent from the object is a `LOAD-01` failure.

### 7.2 Determinism rules for the object metadata surface

- All arrays in `themis.module_meta.v1` are in the fixed order stated above (TIR declaration order, or sorted by the stated key).
- No timestamp, host path, locale-dependent formatting, random identifier or temporary symbol name may appear in the record or in an emitted symbol name.
- The record JSON is canonical (RFC 8785) so that `meta_sha256` is stable across rebuilds.

### 7.3 Transformation records (`themis.transform_record.v1`)

Every compiler pass that transforms TIR or the optimization IR emits one transformation record; the set is written as a sidecar `transforms.json` (array of records) and the TIR-to-LLVM lowering pass also stamps its record into the LLVM IR metadata node `!themis.transform`.

| Field | Rule |
|---|---|
| `schema_version` | `"1.0"` |
| `record_kind` | `"transform_record"` |
| `pass_id` | Stable pass identifier from the closed inventory of the pipeline: `themis-tir-lower`, `themis-llvm`, and each TIR-to-TIR or LLVM pass that runs (named by its own pass id) |
| `pass_version` | Exact `major.minor.patch` version of the pass |
| `contract` | `preserves-observable-behaviour-on-defined-tir-subset` (the contract string fixed by D-05) |
| `mechanism` | Closed set: `differential-execution`, `bounded-translation-validation`, `none` |
| `input_hash` / `output_hash` | D-01 record `{canonicalization_version, hash_algorithm, digest}` for the pass input and output (for the LLVM lowering pass the input is the TIR document and the output is the emitted LLVM IR text bytes, recorded as `{canonicalization_version: "ir-text", hash_algorithm, digest}`) |
| `evidence_ref` | `{artifact, section}` of the preservation evidence for the pass, or `null` |
| `tcb_member` | Boolean: `true` when the pass is a TCB member under D-05 (TIR-to-LLVM lowering and LLVM passes are `true`); the TCB manifest of THEMIS-PRES-001 owns the final per-profile member list |
| `runtime_checks_removed` | Array of `check_id` values removed by the pass (empty unless the pass owns the proof named in `removable_under` of that check, §4.3) |
| `span_table_sha256` | SHA-256 of the span table the pass consumed (unchanged by a preserving pass) |

Rules: a pass with `mechanism: "none"` MUST have `tcb_member: true` and a `tcb_justification` string; a pass without a preservation record MUST NOT be promoted (D-05); a pass record MUST NOT be minted without a run, and the per-pass preservation report of THEMIS-PRES-001 (WP-13) is the artifact that owns the corpus, seeds, duration and defect-count evidence. This document fixes the record shape and its binding to the build; it does not fix the TCB manifest schema.

## 8. Assembly-level conformance suite (`CMP-ABI-01`)

### 8.1 Suite contract

The suite is the gating evidence of DR-ARCH-D11 for the Apple ARM64 ABI profile; **any case failure blocks the release and gates any later backend** ([THEMIS-ARCH-LANG-001 §6.4](../architecture/themis-architecture-spec.md)). Each case is a pair: a small Themis probe module that forces one ABI property, and an assembly probe callee that observes the machine state. The observation method is always two-part and both parts MUST pass:

1. **Assembly assertion (static):** the emitted `<module>.s` contains the expected instruction/memory shape for the case (for example the expected argument load `ldr x8, [sp]` for a ninth argument, or `ret` with the result left in `d0`, or the `str` into `[x8]` for `sret`); the suite records the matched line range.
2. **Native execution assertion:** the probe executes on macOS Apple Silicon ARM64 and compares the observed register/stack contents (recorded by the assembly probe callee into a probe buffer) with the expected placement; the observed values are recorded in `observed`.

Suite cases request deterministic captured evidence: assembler listing excerpt, exit status, runtime-check stderr line for the panic case.

Reference check of the expectations: on 31 December 2026 the placement expectations of ABI-01 to ABI-12 and ABI-19 were confirmed against the pinned Apple clang 21.0.0 by compiling equivalent C probes for `arm64-apple-macosx14.0.0` and reading the emitted assembly: the ninth integer argument is read from `[sp]`; the ninth `f64` from `[sp]` with `d0`-`d7` for the first eight; integer and floating-point argument sequences are independent; a 16-byte record arrives in `x0`/`x1`; a record of 24 bytes arrives by address in one `x` register; a two-`f64` record arrives in `d0`/`d1`; a record larger than 16 bytes is returned through `x8`; and stack arguments sit in parameter order in 8-byte slots with no register/stack split. The clang triple for the profile is `arm64-apple-macosx14.0.0` with the data layout string of §1.1.

### 8.2 Case list

| Case | Property under test | Expected observation (ABI profile 0.0.1) |
|---|---|---|
| ABI-01 | 8 integer-class arguments in registers | args 1..8 arrive in `x0`..`x7`; no read of `[sp]` for them |
| ABI-02 | 9th integer-class argument on the stack | arg 9 read from `[sp]` at the callee after its frame record; `x0`..`x7` hold args 1..8 |
| ABI-03 | 8 `f64` arguments in registers | args 1..8 arrive in `d0`..`d7`; no stack read |
| ABI-04 | 9th `f64` on the stack | arg 9 read from `[sp]`; `d0`..`d7` hold 1..8 |
| ABI-05 | Independent sequences | 8 integer args fill `x0`..`x7` while 8 `f64` args fill `d0`..`d7`; the 9th integer goes to the stack even with a free `d` slot and the reverse |
| ABI-06 | Small composite in registers | a 1..8 byte composite in one `x` register; a 9..16 byte composite in two `x` registers (first 8 bytes in `x0`, rest in `x1`), no stack copy |
| ABI-07 | Composite larger than 16 bytes | caller passes the address of a copy in one `x` register; the callee reads through it; the value is not inlined in registers |
| ABI-08 | HFA parameter | a record, tuple or array of 1..4 `f64` arrives in `d0`..`d(N-1)`; a 5-element `f64` array is NOT an HFA and uses the composite rule |
| ABI-09 | Non-HFA composite containing `f64` | a record `{i64, f64}` arrives in `x0`, `x1`, not in `d` registers (mixed leaves are not an HFA) |
| ABI-10 | Scalar results | `i64` in `x0`; `f64` in `d0`; `bool` in `x0` with bits 8..63 zero; `unit` writes no result register |
| ABI-11 | Composite results in registers | non-HFA 1..8 bytes in `x0`; non-HFA 9..16 bytes in `x0`/`x1`; HFA 1..4 `f64` in `d0`..`d(N-1)` |
| ABI-12 | Large composite result (`sret`) | caller passes the result buffer address in `x8`; the callee writes to it and returns the same address in `x8`; `x0` is not the result |
| ABI-13 | Callee-saved registers | a callee that writes `x19`..`x28`, `x29`, `x30` restores all of them; the caller observes the same values after the call |
| ABI-14 | Stack alignment | `sp` is 16-byte aligned at every call boundary; the outgoing argument area is a 16-byte multiple; a call with an odd number of stack arguments still has a 16-byte aligned `sp` |
| ABI-15 | Frame record and incoming stack argument address | `x29` points to the saved `{x29, x30}` pair; incoming stack argument `j` is at `[x29 + 16 + 8*j]` |
| ABI-16 | `x18` reserved | the emitted assembly contains no write to `x18`; the probe `x18` value is unchanged across the call |
| ABI-17 | No red zone | the emitted assembly writes no address below `sp`; a probe fills the 128 bytes below `sp` with a sentinel and observes them unchanged after the call |
| ABI-18 | Symbol naming and visibility | program entry symbol `_themis_main`; exported fn `_themis_<esc(module_id)>__<esc(export_name)>` global; exported const data symbol in `__TEXT,__const`; private functions local (`themis_fn_<esc(module_id)>__<esc(symbol_id)>`); dispatch slot `_themis_slot_<esc(module_id)>__<esc(export_name)>` in `__DATA,__data`; every emitted symbol matches the escaping rule of §3.3 in full (only `[A-Za-z0-9_]`, no `.`, `/` or `#`) and the complete name, not only a prefix, equals the expected escaped name |
| ABI-19 | No register/stack split of an argument | a composite that does not fit the remaining `x` registers is passed entirely on the stack in 8-byte slots; stack arguments appear in parameter order; every slot is 8-byte aligned |
| ABI-20 | Sum type layout | `result`, `option` and `enum` values: tag `i32` at offset 0 (`result` 0 = ok, 1 = err; `option` 0 = none, 1 = some; `enum` = variant index), payload at offset 8, size = `round_up(8 + payload_size, 8)`, align 8; padding bytes 4..7 written zero |
| ABI-21 | Fat values and empty bit patterns | `text`, `bytes`, `slice` are 16-byte `{ptr, len}` passed in two `x` registers; the canonical empty value is `{0, 0}`; a non-empty `text` has nonzero `ptr` and `len` = byte count |
| ABI-22 | Atomic operations | `load_atomic` / `store_atomic` / `cas` with tier `seq` lower to `seq_cst` and with tier `relaxed` to `monotonic` instructions at the natural alignment; a `cas` returns a `bool` equal to `(old == expected)` |
| ABI-23 | Runtime-check and panic lowering | a failing check calls `_themis_rt_panic(record_ptr, record_len)` (no inlined `abort`); stderr carries exactly `themis-runtime-check: <record>\n`; `abort`/`panic_record` exits with SIGABRT (shell status 134), `trap` with SIGTRAP (shell status 133); `return_error` returns the error value with no abort |
| ABI-24 | Entry and exit code | the linked executable defines `_main` (startup object) and `_themis_main` (module); `main`'s status is the low 8 bits of the `i64` result of `_themis_main`; the startup sequence is `_themis_rt_init`, `_themis_rt_process_init`, `_themis_main`, `_themis_rt_fini` |
| ABI-25 | Varargs is not in the profile | a module that attempts to declare or call a variadic function is rejected at lowering with a deterministic error; no variadic symbol is emitted |

Additional suite records (not ABI placement cases):

| Conformance ID | Evidence |
|---|---|
| `CMP-PROV-01` | A build artifact carries `themis.build_provenance.v1` with an exact `major.minor.patch` toolchain pin, the seed identity and version, the minimum seed version, the `tir_hash` record, `span_table_sha256` and `source_map_sha256`; a build with a missing pin or a floating version fails. |
| `CMP-MAP-01` | §5.4 trace: artifact address -> DWARF row -> span-table row -> TIR node -> source (and the source-map inverse), plus the negative fixture (mutated row or dropped hash) detected. |
| `LOAD-01` | §7.1 metadata check: `module_id`, `generation_id`, export table with native symbols, bindings and dispatch slots present in the object. |

### 8.3 Suite output record (`themis.abi_suite.v1`)

```text
{
  "schema_version": "1.0",
  "record_kind": "abi_suite",
  "suite_id": "CMP-ABI-01",
  "abi_profile_version": "0.0.1",
  "target_triple": "arm64-apple-macosx14.0.0",
  "toolchain": {"bundle": "Apple clang", "version": "21.0.0", "build": "clang-2100.5.3.3"},
  "cases": [
    {"id": "ABI-02", "title": "...", "status": "pass", "expected": "...",
     "observed": "...", "evidence_ref": "abi/ABI-02/listing-line-12"}
  ],
  "summary": {"total": 25, "passed": 25, "failed": 0},
  "suite_hash": "<sha-256 of the canonical JSON without suite_hash>"
}
```

Rules: `cases` covers every case of §8.2 in ascending `id` order; each `id` is `ABI-NN` with two digits (`ABI-01` to `ABI-25`); `status` is `pass` or `fail`; `expected` and `observed` are non-empty strings; `summary` counts match `cases` (`total` = 25, `passed` + `failed` = `total`).

- `evidence_ref` is a non-empty pointer to tracked evidence for the case, in the form `<artifact-path>#<locator>`: the repository-relative path of the artifact that carries the captured evidence (assembly listing excerpt, exit status, probe output or runtime-check stderr line), `#`, and a locator inside it (`abi/ABI-02/listing-line-12`, or `tests/native/RESULTS.json#/cases/ABI-02`). An empty string, a placeholder or a locator that resolves to no recorded evidence is a missing evidence reference.
- The record MUST validate against the `abi_suite` definition of `spec/abi/themis-abi-arm64.schema.json`; the members are the closed set shown above and no other member is added.
- `suite_hash` is the SHA-256 digest (64 lowercase hexadecimal digits) over the `jcs-rfc8785-1` canonical JSON bytes ([DR-TRL-D19](../../docs/decisions/DR-TRL-D19.md)) of the complete record with the `suite_hash` member omitted. The suite record is written as canonical JSON so the hash recomputes from the tracked record; a record whose `suite_hash` does not recompute is not a suite record of this artifact.
- The suite passes only when `failed == 0`, the record is complete and `suite_hash` recomputes. A missing case, a missing evidence reference or a `fail` status fails `CMP-ABI-01` and blocks the release. A case that could not be executed is recorded as `fail` with `observed` naming the gap; a case is never dropped, merged or marked skipped.

## 9. Version, compatibility and out-of-scope items

### 9.1 Version fields of this artifact

| Field | Value in this publication |
|---|---|
| Document ID | `THEMIS-ABI-001` |
| Artifact version | `0.6.0` |
| ABI profile version | `0.0.1` |
| Machine-readable record schema version | `1.0` for `themis.build_provenance.v1`, `themis.module_meta.v1`, `themis.span_table.v1`, `themis.transform_record.v1`, `themis.abi_suite.v1` |
| TIR schema version consumed | `0.0.9` (V1 no-import emission tuple within the accepted `0.0.7`-`0.0.10` compatibility window; the additive `0.0.10` external-reference constructs are outside the literals fixed by this profile) |
| Target triple | `arm64-apple-macosx14.0.0` |

Bump rules under [THEMIS-VERSION-001](../compatibility/versioning-policy.md) and [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md): an additive change to a record, a new runtime symbol, a new suite case or a new ABI mapping row that does not change an existing layout or passing rule is a MINOR bump; a change to a size, alignment, register rule, tag value, symbol grammar or the entry/exit contract is an incompatible MAJOR-class change and resets the ABI profile version; the artifact document version follows the same class. A pin value update changes the recorded provenance value and requires the rebuild-and-compare evidence, and does not change layout rules. A correction that replaces a rule clause which the consumed TIR schema makes unimplementable (for example a name grammar that rejects the TIR `module_id` characters) with the deterministic rule the clause lacked, changes no layout, passing rule, tag value or entry/exit contract, and invalidates no recorded evidence, is a compatible PATCH correction of the artifact text: the artifact document version increments PATCH and the ABI profile version is not reset. A correction of a consumed-version pin — the recorded TIR schema version and every literal the artifact binds to it (the `module_meta` `tir_schema_version` and `export_table` schema version, the `span_table` `tir_schema_version` and the `DW_AT_producer` compile-unit version) — is a compatible PATCH correction of the artifact text when the live V1 no-import emission tuple changes within the accepted compatibility window of [THEMIS-TIR-SCHEMA-001 §1.1](../tir/themis-tir-schema.md) (`0.0.7`-`0.0.10`; `0.0.9` at this publication, with `0.0.10` adding external-reference constructs only) and the earlier literal would be rejected by the TIR validator (TIR-21); it changes no layout, passing rule, tag value or entry/exit contract, invalidates no layout evidence, and does not reset the ABI profile version. The artifact document version increments PATCH for a correction outside the current publication cycle.

### 9.2 Out of scope for ABI profile 0.0.1

- Variadic functions and foreign variadic calls (§1.8).
- Unwinding / `termination: "unwind"` native support (rejected as unsupported; abort is the only native termination).
- Foreign ABI interop beyond the closed host runtime symbol set of §3.4; no direct libc call from a Themis module except through the host runtime symbols.
- Any target other than `arm64-apple-macosx14.0.0` (later backends MUST pass the same assembly suite, [`THEMIS-ARCH-LANG-001 §6.4`](../architecture/themis-architecture-spec.md)).
- JIT and runtime code generation (D-29: no JIT in V1).
- Ownership or reference-count representation at run time (DR-ARCH-D30 prohibits it).
- Atomic composites and atomics outside `{i64, f64, bool}`.
- TCB manifest schema, preservation evidence corpus and assumption records (owned by THEMIS-PRES-001, WP-13).
- Package manifest and lock record schema (D-09, WP-20); the provenance `lock` field is reserved and null in standalone builds.

### 9.3 Recorded limitations of this publication

1. The TIR schema consumed by this profile (0.0.9; 0.0.10 adds external-reference constructs only) does not store per-instruction source spans (TIR-12 coverage fact: partial). The span table is therefore a companion build record of the TIR-lowering pass bound by `tir_node_id` and `source_revision`, not a field of the TIR document; a future TIR schema that carries spans MUST keep the same row semantics and the same single-table rule.
2. The suite of §8.2 is executed by the tracked native conformance suite `tests/native`: the recorded run at this publication passes 147/147 cases, including ABI-01 to ABI-25 (`CMP-ABI-01`) and the provenance and source-map cases. The suite is empirical assembly and runtime evidence, not a formal proof; the pinned-toolchain assumption remains an explicit assumption record.
3. The `themis_main` signature is fixed to `() -> i64`; no argument or environment parameter is passed into `_themis_main` in ABI profile 0.0.1. The `argc`/`argv` vector and the environment snapshot reach the host runtime only through `_themis_rt_process_init(argc, argv)` (step 1b of §3.2) and module code reaches them only through the `std.os.process` host symbols under a `process_control` capability (§3.4, §3.5).
4. DWARF subprogram coverage is limited to functions, base types, records and sum types; local-variable location lists and inlined-subroutine DIEs are not required by this profile.
5. Generated source-map columns are synthetic ordinals (§5.3 rule 1) and do not address bytes of the assembly listing.
6. The `themis.runtime_check.v1` text record is a subset of the full diagnostics schema 1.2 runtime-check record (it carries the check identity, kind, failure behaviour, program point and mandatory flag; the condition string, inputs, evidence reference and embedded diagnostic stay in the TIR and diagnostics records).
7. The identifier escaping rule of §3.3 was introduced in artifact version 0.0.2; the current tracked native emitter implements it and the `ABI-18` record of §8.3 passes in the tracked native suite. The earlier pre-0.0.2 divergence is retained in the revision history only.
8. ABI 0.5.0 closes the V1 policy-only TLS boundary and the DNS address-formatting gap of 0.4.1: `_themis_rt_tls_handshake` performs a real TLS 1.2 handshake through macOS Security.framework SecureTransport with certificate verification by default against the explicit trust anchors only (SecTrust with system roots disabled and an SSL server-name policy), `_themis_rt_tls_accept` provides an in-process TLS 1.2 server peer built from a PEM certificate chain and PEM private key, and `_themis_rt_net_resolve_addr` returns the formatted address text. Recorded limits of the 0.5.0 provider: TLS 1.2 is fixed for both sides (no TLS 1.3 or ALPN/session-resumption parameter is exposed); the server identity accepts RSA (PKCS#1 or PKCS#8) and P-256 EC (SEC1 or PKCS#8) PEM keys; verification uses the supplied anchors only, so a chain that requires a system root is rejected with `STD-E-NET-07`; the resolver and address formatter return at most the eight-address cap and no sender address for UDP; host-buffer handles are table handles below 2^32 with no partial copy.
9. The tracked native conformance evidence of §8 (`tests/native/`) is produced on the TIR 0.0.9 V1 no-import emission tuple: its hand-authored `tir.json` documents and its `DW_AT_producer` string record `Themis TIR 0.0.9`. The 0.0.8/0.0.9 additive publications changed no ABI layout, passing rule, record shape or span-table rule, and the 0.0.10 external-reference surface is additive and outside the record literals fixed by this profile; the native suite is re-baselined to the 0.0.9 tuple and passes 147/147 cases including ABI-01 to ABI-25, the provenance producer-string case and the debug/source-map cases. Earlier 0.0.7/0.0.8 evidence narratives are retained in the revision history only.

10. ABI 0.6.0 adds the direct-into zero-copy read family (`_themis_rt_net_recv_into`, `_themis_rt_net_udp_recv_into`, `_themis_rt_net_resolve_addr_into`, `_themis_rt_fs_dir_name_into`; `_themis_rt_fs_read` is reused through a text-buffer binding). The direct path borrows the caller-owned module `Text` buffer for the call only and writes `[0, n)` directly; it creates no host buffer and performs no host-to-module copy. Recorded limits: host status `-11` (`HOST-E-RESOURCE`) maps to `STD-E-MEM-01` in the standard-library read mappings and direct reads do not allocate on their direct path; the V1 type system does not enforce that the caller buffer is fresh and unaliased while the call runs (caller obligation; `Text` is nominally immutable); direct-into is implemented for the macOS arm64 V1 profile and returns the existing refusal ordinals on other targets; the file and network buffer-capacity bound is 1 MiB, while DNS and directory names accept any positive capacity; directory names and DNS strings still incur the unavoidable copy/format from the host's own value into the caller buffer; TLS 1.2 directives of limitation 8 are unchanged.

## 10. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 31 December 2026 | First publication of THEMIS-ABI-001 under `spec/abi/`: Apple ARM64 ABI profile (register roles, parameter/result passing, stack and frame layout, Apple divergences, varargs exclusion); 22-kind type-to-ABI mapping with composite and sum-type layout and atomic mapping; entry point, host startup, symbol naming, closed host runtime symbol set and capability/entry-grant boundary; trap and UB boundary with runtime-check lowering and the native `themis.runtime_check.v1` record; single `themis.span_table.v1` with the DWARF 5 and ECMA-426 projections and the trace chain; `themis.build_provenance.v1` with the pinned toolchain values of the current machine and the pin rules; `themis.module_meta.v1`, symbol visibility, dispatch slots and `themis.transform_record.v1`; assembly conformance suite `CMP-ABI-01` (ABI-01 to ABI-25) with the `themis.abi_suite.v1` output record and conformance IDs `CMP-PROV-01`, `CMP-MAP-01` and `LOAD-01`; JSON schema `spec/abi/themis-abi-arm64.schema.json`. | THEMIS-ABI-001 |
| 0.0.2 | 31 December 2026 | PATCH correction, compatible: replaced the §3.3 name grammar (identifiers had to consist only of `[A-Za-z0-9_]`, otherwise the module was rejected at lowering; the TIR `module_id` contains `.`, so the clause was unimplementable) with the total deterministic identifier escaping rule `esc` (bytes outside `[A-Za-z0-9]` emitted as `_xHH` lowercase hex, segments joined by `__`, literal prefixes unescaped), its properties (injective, no symbol outside `[A-Za-z0-9_]`, no rejected identifier), the examples table, the `themis_const` local constant row and the note that `themis.module_meta.v1` records the assembler symbol names; aligned every §3.3 symbol template, §5.1, §6.2, §7.1 and the `ABI-18` expected observation to the escaped names; fixed `symbol_native` in `spec/abi/themis-abi-arm64.schema.json` to `^[A-Za-z_][A-Za-z0-9_]*$` (it admitted `.` and required a leading underscore that local and metadata symbol names do not carry); completed the §8.3 suite record rules (id format, evidence_ref `<artifact-path>#<locator>`, schema validation, `suite_hash` over `jcs-rfc8785-1` canonical bytes without `suite_hash`, no dropped case); added §9.3 item 7 recording the `themis-llvm` 0.0.1 divergence from the escaping rule; added the PATCH-correction sentence to §9.1. ABI profile version remains 0.0.1. | THEMIS-ABI-001 |
| 0.1.0 | 31 December 2026 | MINOR, compatible: extended the closed host runtime symbol set of §3.4 from eight to sixteen symbols with the eight host runtime symbols required by the V1 standard library — `_themis_rt_clock_monotonic` and `_themis_rt_clock_wall` for `std.time.clock` (THEMIS-STDLIB-001 §5), `_themis_rt_log_write` for `std.log.trace` (THEMIS-STDLIB-001 §6), `_themis_rt_task_spawn`, `_themis_rt_task_join`, `_themis_rt_task_cancel` and `_themis_rt_task_checkpoint` for `std.sync.task` (THEMIS-STDLIB-001 §4) and `_themis_rt_module_meta` for `std.test.introspect` (THEMIS-STDLIB-001 §7), each with its AAPCS64 integer-class signature and contract; restated the closed-set discipline for the extended table. A new runtime symbol is a MINOR bump under §9.1; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed, the ABI profile version remains 0.0.1 and no new decision record is opened. | THEMIS-ABI-001 |
| 0.2.0 | 31 December 2026 | MINOR, compatible: extended the closed host runtime symbol set of §3.4 from sixteen to eighteen symbols with `_themis_rt_module_meta_self` (copy the `themis.module_meta.v1` bytes of the module registered by the most recent `_themis_rt_init` call into a caller buffer; returns the byte length, or 0 when no module is registered, `out_ptr` is 0, or `out_cap` is smaller than the record) and `_themis_rt_module_meta_value` (scalar field accessor: field 1 is the FNV-1a-64 hash of the UTF-8 `module_id` string, field 2 the same hash of the UTF-8 `generation_id` string, field 3 the export count, field 4 the metadata record byte length, `-1` for an unknown field or when no module is registered), each with its AAPCS64 integer-class signature and contract traced to `std.test.introspect` (THEMIS-STDLIB-001 §7.2); the extended table keeps the closed-set discipline. A new runtime symbol is a MINOR bump under §9.1; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed, the ABI profile version remains 0.0.1 and no new decision record is opened. | THEMIS-ABI-001 |
| 0.3.0 | 31 December 2026 | MINOR, compatible: extended the closed host runtime symbol set of §3.4 from eighteen to thirty-six symbols with the seventeen system-layer host runtime symbols of WP-23 and one enabling symbol — `_themis_rt_fs_open`, `_themis_rt_fs_read`, `_themis_rt_fs_write`, `_themis_rt_fs_seek`, `_themis_rt_fs_stat`, `_themis_rt_fs_close`, `_themis_rt_fs_dir_open`, `_themis_rt_fs_dir_next`, `_themis_rt_fs_dir_create` and `_themis_rt_fs_dir_remove` for `std.fs.file` and `std.fs.dir` (class `filesystem`), `_themis_rt_process_init` (startup object, step 1b), `_themis_rt_process_arg_count`, `_themis_rt_process_args`, `_themis_rt_process_env`, `_themis_rt_process_identity` and `_themis_rt_process_terminate` for `std.os.process` (class `process_control`, V1 scope `target == 0`, `signal` `{15}`), `_themis_rt_random` for `std.crypto.random` (no capability, explicit source), and `_themis_rt_capability_grant` (compiler-emitted `capability_grant` lowering) — all traced to THEMIS-STDLIB-001 §8, §9 and §10 and given in AAPCS64 integer-class signatures with their contracts and common failure-code, rights-mask and handle rules; added startup step 1b to §3.2 (`_themis_rt_process_init(argc: i64, argv: i64) -> i32`, nonzero return handled like step 1 with exit status 125, `_themis_main` and the exit-status rule unchanged); reconciled `entry_grants` to the closed record `{capability_symbol_id, boundary, class, audit}` (dropped `handle_register`), stated that `_themis_rt_init` provisions the root grants on behalf of the startup object for any object — program or library — that declares an exported capability grant, that `audit` MUST be `true` for non-attenuable classes with default rights `filesystem` 3 and `process_control` 15, and that module code obtains a handle only through the `_themis_rt_capability_grant` lowering; added the text argument convention (a `Text` host-symbol argument is passed as two i64 registers `(ptr, len)`; manifest `schema_version` 0.0.2); aligned the `ABI-24` expected observation of §8.2 and recorded limitation 3 of §9.3 to step 1b. A new runtime symbol and additive boundary record change are a MINOR bump under §9.1; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed, the ABI profile version remains 0.0.1 and no new decision record is opened. | THEMIS-ABI-001 |
| 0.4.0 | 31 December 2026 | MINOR, compatible: extended the closed host runtime symbol set of §3.4 from thirty-six to forty-seven symbols with the eleven network-layer host runtime symbols of WP-24 traced to THEMIS-STDLIB-001 §11, §12 and §13 — `_themis_rt_net_bind` (packed success return `(bound_port << 32) \| handle`, `transport` closed 1 = TCP stream and 2 = UDP datagram), `_themis_rt_net_listen`, `_themis_rt_net_accept`, `_themis_rt_net_connect`, `_themis_rt_net_send`, `_themis_rt_net_recv`, `_themis_rt_net_close`, `_themis_rt_net_udp_send`, `_themis_rt_net_udp_recv`, `_themis_rt_tls_handshake` and `_themis_rt_net_resolve` for `std.net.socket`, `std.net.tls` and `std.net.dns`, each with its AAPCS64 integer-class signature and contract, the `network` capability right-mask rule (`call` for bind, listen, accept, connect, resolve and handshake; `write` for send and udp_send; `read` for recv and udp_recv; a refused capability gives `-10`), the failure ordinals `-1` to `-10` matching `STD-E-NET-01` to `STD-E-NET-10`, the text argument convention `(ptr, len)`, the timeout and cancellation parameter pair (`timeout_ms`, `cancel_scope`; zero timeout gives `-3`, cancelled gives `-4`) and the host runtime handle-table rule (positive handles below 2^32, `0` never valid); added the common rules paragraph for the eleven rows; recorded the V1 TLS policy-only caveat (closed `verify_mode` 1 = verify default and 2 = explicit opt-in disable, `opt_in` must be 1 to disable verification, `entropy_source` closed 0 = platform OS entropy, anchors guarded by `-----BEGIN CERTIFICATE-----` and `-----END CERTIFICATE-----`, and the host returns `-8` for any real handshake attempt because no TLS provider exists, with a fabricated handshake forbidden) and the bounded DNS address-count response (cap 8, address elements not returned) as recorded limitation 8 of §9.3; schema title 0.4.0. A new runtime symbol is a MINOR bump under §9.1; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed, the ABI profile version remains 0.0.1 and no new decision record is opened. | THEMIS-ABI-001 |
| 0.4.1 | 31 December 2026 | PATCH correction, compatible: corrected the consumed-version pin of §9.1 from TIR schema version 0.0.7 to the live TIR schema version 0.0.8 and every literal this artifact binds to it — the §0 boundary statement, the §5.1 span-table narrative and the `themis.span_table.v1` example `tir_schema_version`, the §5.2 `DW_AT_producer` compile-unit version (`Themis TIR 0.0.8`), the §7.1 `module_meta` `tir_schema_version` and recorded limitation 1 of §9.3 — because [THEMIS-TIR-SCHEMA-001 §1.1](../tir/themis-tir-schema.md) requires `tir_schema_version` `"0.0.8"` and rejects every earlier version tuple (TIR-21); corrected the instruction-kind count of the §0 ownership line to 47 (the TIR schema 0.0.8 instruction set); added the consumed-version-pin correction sentence to §9.1 and recorded limitation 9 of §9.3 (the tracked native conformance evidence of §8 was captured on the TIR 0.0.7 tuple and its fixtures and producer expectation are re-baselined to 0.0.8 under the Stage C work packages). No layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed; the ABI profile version remains 0.0.1 and no new decision record is opened. | THEMIS-ABI-001 |
| 0.5.0 | 1 January 2027 | MINOR, compatible: extended the closed host runtime symbol set of §3.4 from forty-seven to sixty-one symbols with the fourteen 0.5.0 symbols — `_themis_rt_tls_loopback` (in-process loopback TLS client/server handshake pair returning `(server_handle << 32) \| client_handle`; the local TLS peer for single-threaded fixtures), `_themis_rt_task_set_deadline` (set an absolute monotonic deadline on a structured task scope; `_themis_rt_task_checkpoint` returns 2 at expiry), `_themis_rt_net_recv_bytes` and `_themis_rt_net_udp_recv_bytes` (socket receive bytes into a host buffer allocated from the explicit allocator handle; returns a host-buffer handle), `_themis_rt_tls_accept` (in-process TLS 1.2 server peer: accept one raw connection from a listener and complete a server handshake with a PEM certificate chain and PEM private key; returns a TLS connection handle), `_themis_rt_net_resolve_addr` (formatted address text of a 0-based resolved element as a host buffer), `_themis_rt_fs_read_bytes` and `_themis_rt_fs_dir_name_bytes` (file read bytes and directory-entry name bytes as host buffers), the portable host-buffer accessors `_themis_rt_buf_len`, `_themis_rt_buf_copy` and `_themis_rt_buf_release`, and the three capability-closure symbols `_themis_rt_capability_class` (closed class-tag query of a live capability), `_themis_rt_capability_derive` (narrow a live attenuable capability to a rights subset; widening and non-attenuable classes are refused) and `_themis_rt_capability_revoke` (mark a capability handle dead) — each with its AAPCS64 integer-class signature and contract; added the host-buffer convention paragraph and the 0.5.0 common rules; replaced the policy-only 0.4.0 TLS contract with the real SecureTransport/SecTrust TLS 1.2 provider contract (`_themis_rt_tls_handshake` returns a TLS connection handle usable by `net_send`/`net_recv`/`net_recv_bytes`/`net_close`; `STD-E-NET-07` verification failure, `STD-E-NET-08` other handshake failure, `STD-E-NET-09` anchors missing or malformed, verification by default against explicit anchors only, explicit opt-in disable as the only disable path); kept `_themis_rt_net_recv` and `_themis_rt_net_resolve` count-only for compatibility; rewrote recorded limitation 8 of §9.3 for the 0.5.0 provider and address formatting. `_themis_rt_process_terminate` now delivers `SIGTERM` to the calling process on macOS (`kill(getpid(), SIGTERM)`; `0` on a successful delivery request, `4` on a host kill failure; existing refusal codes unchanged) — its signature is unchanged. A new runtime symbol and additive convention are a MINOR bump under §9.1; no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed, the ABI profile version remains 0.0.1 and no new decision record is opened. | THEMIS-ABI-001 |
| 0.6.0 | 1 January 2027 | MINOR, compatible: extended the closed host runtime symbol set of §3.4 from sixty-one to sixty-nine symbols with eight additive symbols: the four direct-into zero-copy read symbols — `_themis_rt_net_recv_into` (TCP/TLS receive directly into a caller-owned module buffer), `_themis_rt_net_udp_recv_into` (one datagram directly into a caller buffer), `_themis_rt_net_resolve_addr_into` (formatted address text directly into a caller buffer) and `_themis_rt_fs_dir_name_into` (directory-entry name bytes directly into a caller buffer) — plus the explicit checked-allocation symbol `_themis_rt_alloc_checked(allocator, size, align) -> i64` of the app runtime resource manager (positive pointer on success or negative status -1 invalid arguments, -2 quota refused/OS allocation failed, -3 unknown/dead allocator; 0 never returned; never terminates; the existing `_themis_rt_alloc` becomes the implicit fail-fast path); the three bootstrap output-sink symbols `_themis_rt_output_open_path`, `_themis_rt_output_append` and `_themis_rt_output_close` bound only to `selfhost.compiler` with no generic language-module file-write exposure; each with its AAPCS64 integer-class signature and contract; added the common rules for the five rows, the new bootstrap output-sink convention, the `-11` resource status mapping to `STD-E-MEM-01`, and the direct-into convention paragraph (caller-owned buffer, host borrows `(buf_ptr, buf_len)` for the call only, no host allocation, no host-buffer handle, no pointer retention, `[0, n)` initialized on success or no partial write for DNS/directory names, closed 1..1048576 capacity for network/file, any positive capacity for DNS/directory names, the documented caller-uniqueness obligation for the nominally immutable `Text` buffer, and `_themis_rt_fs_read` reuse by `std.fs.file/file_read_into` through a `text` buffer binding); marked the 0.5.0 host-buffer producers and accessors as the compatibility/length-query fallback and the TLS connection handle rows usable by `_themis_rt_net_recv_into`; kept all 0.5.0 symbols, layouts, register rules, passing rules, tags and entry/exit contracts unchanged; added recorded limitation 10 of §9.3. A new runtime symbol and additive convention are a MINOR bump under §9.1; the ABI profile version remains 0.0.1 and no new decision record is opened. This publication also corrects the consumed TIR pin to the V1 no-import emission tuple `0.0.9` within the accepted `0.0.7`-`0.0.10` compatibility window (current published TIR schema 0.0.10: 54 instruction kinds; consumed 0.0.9 tuple: 53; the 0.0.10 external-reference constructs `module.imports`, external `module_id` named types and `dispatch_external` are outside the literals fixed here), updates every literal bound to the pin (the boundary statement, the span-table narrative and example, the `DW_AT_producer` string, the `module_meta` field and the instruction-kind count), and records the current native conformance evidence (147/147 cases, ABI-01 to ABI-25 pass on the 0.0.9 tuple) in §9.3. No layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed. | THEMIS-ABI-001 |
