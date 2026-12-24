# Copyright (c) 2026, Finn O'Brien
# SPDX-License-Identifier: BSD-2-Clause

# Check for INT 13h extensions on DL before using a disk address packet.
.macro check_edd fallback
    movw $0x4100, %ax
    movw $0x55aa, %bx
    stc
    int $0x13
    jc \fallback
    cmpw $0xaa55, %bx
    jne \fallback
    testw $1, %cx
    jz \fallback
.endm
