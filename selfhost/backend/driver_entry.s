.data
.globl _drv_state
.p2align 3
_drv_state:
  .quad 0
  .quad 0
.text
.globl _main
_main:
  adrp x9, _drv_state@PAGE
  add x9, x9, _drv_state@PAGEOFF
  str x0, [x9]
  str x1, [x9, #8]
  mov x0, #0
  bl _themis_std_x2eos_x2eprocess__driver_x5fmain
  mov x16, #1
  svc #0x80
  udf #0
