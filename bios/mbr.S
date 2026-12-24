# Copyright (c) 2026, Finn O'Brien
# SPDX-License-Identifier: BSD-2-Clause

# Loaded by the BIOS at physical address 0x7c00. Read the menu from the
# post-MBR gap of our own disk. The FAT partition starts at sector 2048.
.include "bios/disk.inc"
.code16
.text
.global _start
_start:
    ljmp $0, $init
init:
    cli
    xorw %ax, %ax
    movw %ax, %ss
    movl $0x7000, %esp
    movw %ax, %ds
    movw %ax, %es
    cld
    sti
    movb %dl, drive
    movb $3, attempts
retry:
    movb drive, %dl
    check_edd chs
    movb drive, %dl
    movw $packet, %si
    movw $12, packet+2
    movw $0x4200, %ax
    stc
    int $0x13
    jnc verify
chs:
    movw $0x1000, %bx
    movw $0x020c, %ax          # 12 sectors, cylinder 0, head 0, sectors 2-13
    movw $2, %cx
    xorb %dh, %dh
    movb drive, %dl
    stc
    int $0x13
    jc failed
verify:
    cmpl $0x31534250, 0x1002  # PBS1
    jne failed
    movb drive, %dl
    ljmp $0, $0x1000
failed:
    xorw %ax, %ax
    movb drive, %dl
    int $0x13
    decb attempts
    jnz retry
    movw $error, %si
print:
    lodsb
    testb %al, %al
    jz stop
    movw $7, %bx
    movb $0x0e, %ah
    int $0x10
    jmp print
stop:
    int $0x18
    jmp stop
.balign 4
packet:
    .byte 16, 0
    .word 12, 0x1000, 0
    .quad 1
drive: .byte 0
attempts: .byte 0
error: .asciz "PeaksBoot: cannot read menu\r\n"
.org 428
.ascii "PeaksBootMBR"
