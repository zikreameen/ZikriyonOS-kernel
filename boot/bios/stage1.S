# Zikriyon Kernel — stage1 (MBR boot sector, 16-bit real mode)
.code16
.intel_syntax noprefix
.global _start
_start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [boot_drive], dl
    mov si, offset dap
    mov ah, 0x42
    mov dl, [boot_drive]
    int 0x13
    jc fail
    ljmp 0, 0x7E00
fail:
    mov dx, 0x3F8
    mov al, '1'
    out dx, al
    mov si, offset msg
1:  lodsb
    test al, al
    jz 2f
    mov ah, 0x0E
    int 0x10
    jmp 1b
2:  hlt
    jmp 2b
boot_drive: .byte 0
msg: .asciz "Zikriyon: stage1 disk read failed"
.align 4
dap:
    .byte 16, 0
    .word 64            # sectors to load (32 KB)
    .word 0x0000        # offset
    .word 0x07E0        # segment (0x7E00)
    .quad 1             # LBA 1
.org 510
    .word 0xAA55
