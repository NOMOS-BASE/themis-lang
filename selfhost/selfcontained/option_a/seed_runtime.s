// SPDX-License-Identifier: Apache-2.0
// Option A seed runtime: allocator/arena/panic helpers for the stage0-built C0'
// seed executable only (same as the allocator subset of
// selfhost/backend/driver_runtime.s). The closed-ABI argv/fs symbols are
// implemented with correct Darwin error handling in seed_runtime.c.
.text
.globl _themis_rt_alloc
.globl _themis_rt_arena_create
.globl _themis_rt_arena_destroy
.globl _themis_rt_panic
.p2align 2
_themis_rt_alloc:
  add x1, x1, #4095
  lsr x1, x1, #12
  lsl x1, x1, #12
  cmp x1, #0
  b.ne 1f
  mov x1, #4096
1:
  mov x0, #0
  mov x2, #3
  mov x3, #0x1002
  mov x4, #-1
  mov x5, #0
  mov x16, #197
  svc #0x80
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
