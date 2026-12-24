# Copyright (c) 2026, Finn O'Brien
# SPDX-License-Identifier: BSD-2-Clause

# 32-bit C calling convention in real mode. The stack and all pointers
# stay inside the first 64 KiB. The destination MBR owns 0x7c00.
.include "bios/disk.inc"
.code16
.section .entry,"ax"
.global _start
_start:
    jmp init
    .ascii "PBS1"
init:
    cld
    movzbl %dl, %edx
    movzbl 0x475, %eax        # BIOS data area: number of hard disks
    subl $8, %esp
    pushl %eax
    pushl %edx
    calll menu

.text
.global text_mode, write_at, read_key, read_sector, chainload
text_mode:
    pushal
    movw $3, %ax
    int $0x10
    movw $0x0100, %ax
    movw $0x2000, %cx
    int $0x10
    popal
    retl

write_at:
    pushl %ebp
    pushl %ebx
    movw 12(%esp), %dx
    movzbw 16(%esp), %bx
    movw 20(%esp), %bp
    movw 24(%esp), %cx
    movw $0x1300, %ax
    int $0x10
    popl %ebx
    popl %ebp
    retl

read_key:
    xorw %ax, %ax
    int $0x16
    movzwl %ax, %eax
    retl

# Keep LBA 0 at 0x7c00 for handoff. Read partition hints separately.
.balign 4
packet:
    .byte 16, 0
    .word 1, 0x7c00, 0
    .quad 0
read_sector:
    pushal
    movb 36(%esp), %dl
    check_edd chs
    movl 40(%esp), %eax
    movl %eax, packet+8
    movw $0x7c00, %bx
    testl %eax, %eax
    jz transfer
    movw $0x9000, %bx
transfer:
    movw %bx, packet+4
    movw $1, packet+2
    movw $packet, %si
    movb 36(%esp), %dl
    movw $0x4200, %ax
    stc
    int $0x13
    jnc ok
chs:
    cmpl $0, 40(%esp)
    jne failed
    movb 36(%esp), %dl
    xorb %dh, %dh
    movw $0x7c00, %bx
    movw $1, %cx
    movw $0x0201, %ax
    stc
    int $0x13
    jnc ok
    movb 36(%esp), %dl
    xorw %ax, %ax
    int $0x13
failed:
    popal
    xorl %eax, %eax
    retl
ok:
    popal
    movl $1, %eax
    retl

chainload:
    movw $3, %ax
    int $0x10
    movzbl 4(%esp), %edx
    cli
    xorw %ax, %ax
    movw %ax, %ss
    movl $0x7c00, %esp
    movw %ax, %ds
    movw %ax, %es
    xorw %si, %si
    cld
    sti
    ljmp $0, $0x7c00

# Freestanding Rust may emit these helpers. All lengths here fit in CX.
.global memcpy, memset, bcmp
memcpy:
    pushl %esi
    pushl %edi
    movl 12(%esp), %edi
    movl 16(%esp), %esi
    movl 20(%esp), %ecx
    movl %edi, %eax
    rep movsb
    popl %edi
    popl %esi
    retl
memset:
    pushl %edi
    movl 8(%esp), %edi
    movl 12(%esp), %eax
    movl 16(%esp), %ecx
    rep stosb
    movl 8(%esp), %eax
    popl %edi
    retl
bcmp:
    pushl %esi
    pushl %edi
    movl 12(%esp), %esi
    movl 16(%esp), %edi
    movl 20(%esp), %ecx
    xorl %eax, %eax
    repe cmpsb
    setne %al
    popl %edi
    popl %esi
    retl
