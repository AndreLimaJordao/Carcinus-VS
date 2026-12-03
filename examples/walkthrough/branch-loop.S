.option norvc
.text
.globl _start
_start:
    addi a0, x0, 3
loop:
    addi a0, a0, -1
    bne  a0, x0, loop
    ebreak
