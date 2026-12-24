OUTPUT_FORMAT(binary)
ENTRY(_start)
SECTIONS {
    . = 0x1000;
    .menu : { KEEP(*(.entry)) *(.text*) *(.rodata*) *(.data*) }
    ASSERT(. <= 0x2800, "BIOS menu exceeds 12 sectors")
    /DISCARD/ : { *(.note*) *(.comment) *(.eh_frame*) }
}
