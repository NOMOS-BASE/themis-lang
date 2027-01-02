// SPDX-License-Identifier: Apache-2.0
// Option A seed runtime: allocator/arena/panic helpers for the stage0-built C0'
// seed executable only (same as the allocator subset of
// selfhost/backend/driver_runtime.s). The closed-ABI argv/fs symbols are
// implemented with correct Darwin error handling in seed_runtime.c.
//
// S34 seed allocator fix: `_themis_rt_alloc` used to issue one 4 KiB mmap per
// allocation. On arm64 macOS each such mapping occupies a 16 KiB page, so the
// 2.36M small allocations made while C0' compiles S ended up as a 38.8 GB
// physical footprint and a 2.6-3.5 GB resident peak (OS-reclaim dependent)
// even though only ~231 MB were requested. The allocator now bump-allocates
// from one lazily-mapped 4 GiB anonymous reserve (the same geometry the
// targets use for their wide heap), with 16-byte alignment; if the reserve is
// exhausted it falls back to the previous page-rounded per-allocation mmap.
// Allocations are still never freed and still return fresh zeroed memory;
// only address layout/alignment changed (16 B instead of 4 KiB).
.data
.p2align 3
_themis_rt_bump_cur:
  .quad 0
_themis_rt_bump_end:
  .quad 0
.text
.globl _themis_rt_alloc
.globl _themis_rt_arena_create
.globl _themis_rt_arena_destroy
.globl _themis_rt_panic
.p2align 2
_themis_rt_alloc:
  stp x6, x7, [sp, #-16]!
  stp x8, x9, [sp, #-16]!
  add x1, x1, #15
  lsr x1, x1, #4
  lsl x1, x1, #4
  cmp x1, #0
  b.ne 1f
  mov x1, #16
1:
  adrp x6, _themis_rt_bump_cur@PAGE
  add x6, x6, _themis_rt_bump_cur@PAGEOFF
  ldr x7, [x6]
  cbnz x7, 2f
  // First allocation: mmap(0, 4 GiB, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANON, -1, 0).
  mov x0, #0
  movz x1, #1, lsl #32
  mov x2, #3
  mov x3, #0x1002
  mov x4, #-1
  mov x5, #0
  mov x16, #197
  svc #0x80
  cmp x0, #0
  b.le 3f
  mov x7, x0
  movz x8, #1, lsl #32
  add x8, x7, x8
  str x7, [x6]
  str x8, [x6, #8]
2:
  ldr x8, [x6, #8]
  add x9, x7, x1
  cmp x9, x8
  b.hi 3f
  str x9, [x6]
  mov x0, x7
  b 4f
3:
  // Reserve exhausted or mmap failed: fall back to a fresh page-rounded mmap.
  add x1, x1, #4095
  lsr x1, x1, #12
  lsl x1, x1, #12
  cmp x1, #0
  b.ne 5f
  mov x1, #4096
5:
  mov x0, #0
  mov x2, #3
  mov x3, #0x1002
  mov x4, #-1
  mov x5, #0
  mov x16, #197
  svc #0x80
4:
  ldp x8, x9, [sp], #16
  ldp x6, x7, [sp], #16
  ret
.p2align 2
_themis_rt_arena_create:
  mov x0, #0
  ret
.p2align 2
_themis_rt_arena_destroy:
  ret
.p2align 2
_themis_rt_panic:
  mov x0, #1
  mov x16, #1
  svc #0x80
  udf #0
