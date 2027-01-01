.text
.globl _themis_rt_alloc
.globl _themis_rt_arena_create
.globl _themis_rt_arena_destroy
.globl _themis_rt_panic
.globl _themis_rt_process_arg_count
.globl _themis_rt_process_args
.globl _themis_rt_fs_read
.globl _themis_rt_fs_write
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
.p2align 2
_themis_rt_process_arg_count:
  adrp x9, _drv_state@PAGE
  add x9, x9, _drv_state@PAGEOFF
  ldr x0, [x9]
  ret
.p2align 2
_themis_rt_process_args:
  adrp x9, _drv_state@PAGE
  add x9, x9, _drv_state@PAGEOFF
  ldr x3, [x9]
  cmp x0, x3
  b.ge 2f
  ldr x4, [x9, #8]
  add x4, x4, x0, lsl #3
  ldr x5, [x4]
  mov x6, #0
1:
  cmp x6, x2
  b.ge 3f
  ldrb w7, [x5, x6]
  cbz w7, 3f
  strb w7, [x1, x6]
  add x6, x6, #1
  b 1b
2:
  mov x0, #0
  ret
3:
  mov x0, x6
  ret
.p2align 2
_themis_rt_fs_read:
  stp x29, x30, [sp, #-16]!
  stp x19, x20, [sp, #-16]!
  stp x21, x22, [sp, #-16]!
  stp x23, x24, [sp, #-16]!
  mov x19, x0
  mov x20, x1
  mov x21, x2
  mov x22, x3
  mov x0, #0
  mov x1, #4096
  mov x2, #3
  mov x3, #0x1002
  mov x4, #-1
  mov x5, #0
  mov x16, #197
  svc #0x80
  mov x23, x0
  mov x24, #0
Lr_copy:
  cmp x24, x20
  b.ge Lr_copydone
  ldrb w9, [x19, x24]
  strb w9, [x23, x24]
  add x24, x24, #1
  b Lr_copy
Lr_copydone:
  add x9, x23, x20
  strb wzr, [x9]
  mov x0, x23
  mov x1, #0
  mov x2, #0
  mov x16, #5
  svc #0x80
  mov x23, x0
  cmp x23, #0
  b.lt Lr_fail
  mov x24, #0
Lr_loop:
  cmp x24, x22
  b.ge Lr_done
  mov x0, x23
  add x1, x21, x24
  sub x2, x22, x24
  mov x16, #3
  svc #0x80
  cmp x0, #0
  b.le Lr_done
  add x24, x24, x0
  b Lr_loop
Lr_done:
  mov x0, x23
  mov x16, #6
  svc #0x80
  mov x0, x24
  b Lr_ret
Lr_fail:
  mov x0, #0
Lr_ret:
  ldp x23, x24, [sp], #16
  ldp x21, x22, [sp], #16
  ldp x19, x20, [sp], #16
  ldp x29, x30, [sp], #16
  ret
.p2align 2
_themis_rt_fs_write:
  stp x29, x30, [sp, #-16]!
  stp x19, x20, [sp, #-16]!
  stp x21, x22, [sp, #-16]!
  stp x23, x24, [sp, #-16]!
  stp x25, x26, [sp, #-16]!
  mov x19, x0
  mov x20, x1
  mov x21, x2
  mov x22, x3
  mov x0, #0
  mov x1, #4096
  mov x2, #3
  mov x3, #0x1002
  mov x4, #-1
  mov x5, #0
  mov x16, #197
  svc #0x80
  mov x23, x0
  mov x24, #0
Lw_copy:
  cmp x24, x20
  b.ge Lw_copydone
  ldrb w9, [x19, x24]
  strb w9, [x23, x24]
  add x24, x24, #1
  b Lw_copy
Lw_copydone:
  add x9, x23, x20
  strb wzr, [x9]
  mov x0, x23
  mov x1, #0x601
  mov x2, #0x1a4
  mov x16, #5
  svc #0x80
  mov x24, x0
  cmp x24, #0
  b.lt Lw_fail
  mov x25, #0
Lw_loop:
  cmp x25, x22
  b.ge Lw_done
  mov x0, x24
  add x1, x21, x25
  sub x2, x22, x25
  mov x16, #4
  svc #0x80
  cmp x0, #0
  b.le Lw_done
  add x25, x25, x0
  b Lw_loop
Lw_done:
  mov x0, x24
  mov x16, #6
  svc #0x80
  mov x0, x25
  b Lw_ret
Lw_fail:
  mov x0, #-1
Lw_ret:
  ldp x25, x26, [sp], #16
  ldp x23, x24, [sp], #16
  ldp x21, x22, [sp], #16
  ldp x19, x20, [sp], #16
  ldp x29, x30, [sp], #16
  ret
