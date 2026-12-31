/* Zikriyon Kernel linker script: load at 1 MiB, flat binary */
ENTRY(kmain)
SECTIONS
{
    . = 0x100000;
    .text : {
        KEEP(*(.text.entry))
        *(.text .text.*)
    }
    .rodata : { *(.rodata .rodata.*) }
    .data : { *(.data .data.*) }
    .bss : { *(.bss .bss.*) *(COMMON) }
}
