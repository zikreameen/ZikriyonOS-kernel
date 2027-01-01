# Zikriyon Kernel — stage2: real mode -> protected mode -> long mode, jump to kernel
.code16
.intel_syntax noprefix
.global _start
_start:
    cli
    mov [bdrive], dl        # boot drive bachao (DX debug ke liye use hoga)
    mov dx, 0x3F8
    mov al, 'S'
    out dx, al
    # A20 on (fast A20)
    in al, 0x92
    or al, 2
    out 0x92, al
    # load kernel from disk: LBA 65, 128 sectors (64 KB) -> 0x8000:0x0000
    mov si, offset kdap
    mov ah, 0x42
    mov dl, [bdrive]
    int 0x13
    jc fail
    mov dx, 0x3F8
    mov al, 'A'
    out dx, al
    # E820 memory map -> entries at 0x5000 (24 bytes each), count at 0x4FFC
    mov dword ptr [0x4FFC], 0
    mov di, 0x5000
    xor ebx, ebx
1:
    mov eax, 0xE820
    mov edx, 0x534D4150
    mov ecx, 24
    mov dword ptr [di + 20], 1
    int 0x15
    jc 2f
    cmp eax, 0x534D4150
    jne 2f
    inc dword ptr [0x4FFC]
    add di, 24
    test ebx, ebx
    jnz 1b
2:
    # VBE: mode 0x118 (1024x768x32), mode info -> 0x5200, framebuffer addr -> 0x4FF8
    mov dword ptr [0x4FF8], 0
    xor ax, ax
    mov es, ax
    mov di, 0x5200
    mov ax, 0x4F01
    mov cx, 0x118
    int 0x10
    mov word ptr [0x4FF0], ax       # 4F01 result
    mov ax, 0x4F02
    mov bx, 0x4118
    int 0x10
    mov word ptr [0x4FF2], ax       # 4F02 result
    mov ax, word ptr [0x5212]       # XResolution
    mov word ptr [0x4FF4], ax
    mov ax, word ptr [0x5214]       # YResolution
    mov word ptr [0x4FF6], ax
    mov eax, dword ptr [0x5228]     # PhysBasePtr
    mov dword ptr [0x4FF8], eax

    # VGA 8x16 font -> copy 4096 bytes to 0x5400 (int 10h 1130, BH=3)
    mov ax, 0x1130
    mov bh, 0x03
    int 0x10
    push ds
    push es
    mov ax, es
    mov ds, ax
    mov si, bp
    xor ax, ax
    mov es, ax
    mov di, 0x5400
    mov cx, 2048
    rep movsw
    pop es
    pop ds

    # enable PAE
    mov eax, 0x80000001
    cpuid
    test edx, 0x20000000
    jz fail
    mov eax, cr4
    or eax, 0x20
    mov cr4, eax
    # page tables: PML4=0x1000, PDPT=0x2000, PD=0x3000 (1 GB identity, 2 MB pages)
    mov edi, 0x1000
    mov ecx, 0xC00          # 0x3000 bytes = 0xC00 dwords (0x1000..0x4000) — stage2 ko wipe na kare
    xor eax, eax
    rep stosd
    mov dword ptr [0x1000], 0x2003
    mov dword ptr [0x2000], 0x3003
    mov ecx, 0
    mov eax, 0x83
1:  mov [0x3000 + ecx*8], eax
    mov dword ptr [0x3000 + ecx*8 + 4], 0
    add eax, 0x200000
    inc ecx
    cmp ecx, 512
    jne 1b
    mov eax, 0x1000
    mov cr3, eax
    # long mode enable
    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr
    # protected mode + paging
    mov eax, cr0
    or eax, 0x80000001
    mov cr0, eax
    lgdt [gdt_desc]
    .byte 0x66, 0xEA      # operand-size prefix: 32-bit far offset in 16-bit mode
    .long pm64
    .word 0x08
fail:
    mov dx, 0x3F8
    mov al, '2'
    out dx, al
    hlt
    jmp fail

.code64
pm64:
    mov dx, 0x3F8
    mov al, 'L'
    out dx, al
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov esp, 0x90000
    # copy kernel from 0x80000 to 0x100000 (64 KB = 16384 dwords)
    mov esi, 0x80000
    mov edi, 0x100000
    mov ecx, 16384
    rep movsd
    mov dx, 0x3F8
    mov al, 'K'
    out dx, al
    mov rax, 0x100000
    jmp rax

bdrive: .byte 0
.align 4
kdap:
    .byte 16, 0
    .word 128           # sectors
    .word 0x0000
    .word 0x8000        # 0x80000
    .quad 65
.align 8
gdt:
    .quad 0
    .quad 0x00AF9A000000FFFF    # 0x08: 64-bit code
    .quad 0x00CF92000000FFFF    # 0x10: data
gdt_desc:
    .word gdt_desc - gdt - 1
    .long gdt
