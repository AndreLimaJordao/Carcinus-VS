.option norvc
.text
.globl _start
_start:
    addi x5, x0, 32
    lw   x6, 0(x5)
    add  a0, x6, x6
    ebreak
    .org 32
    .word 21
