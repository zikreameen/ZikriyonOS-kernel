# Zikriyon Kernel

ZikriyonOS ka apna kernel — **100% scratch**, koi Linux code nahi. Rust `no_std`.

## Status: K7 (kernel 0.3.0) — hardening + framebuffer

- CR0.WP = 1 (supervisor writes to read-only pages blocked)
- syscall user-pointer validation (0x400000..0x80000000, len <= 64 KiB, overflow-safe)
- PD entry index off-by-one fix (k*8 double count) -> second 2 MiB fb page (0xFD200000) mapped

### VBE graphics WORKS (1024x768x32)

- screendump: 1024x768 PPM (2,359,296 bytes), top band RGB(192,103,0) = cobalt,
  body RGB(245,221,203) = sky -> framebuffer draw visible
- fixes: PDE PS bit (0x80) + PWT/PCD -> 0x9B; CR3 reload after map; PD page zeroed;
  fb_gfx_test called after IDT init (so faults print)

### VBE graphics (old WIP note)

**Hang finding**: framebuffer (0xFD000000) me likhne se boot hang hota hai (page-table
mapping + draw loop); mapping/draw disabled karke boot theek hai. Next: mapping debug
(PDPT index, PD entries, CR3 reload, PD page zero) — ya framebuffer ko baad ke liye chhod do.

### VBE graphics

- stage2: VBE 4F01/4F02 -> 4F success, res 1024x768, **fb addr 0xFD000000** (0x4FF8)
- kernel: framebuffer PDPT[3] -> naya PD, 2 MiB pages (0x83) map kiye, gradient draw kiya
  (koi #PF nahi)
- **Open**: screendump abhi 640x480/black dikha raha hai -> draw visible surface pe nahi
  pahunch raha (next: VBE mode ko LFB + QEMU display ke saath verify karna)

### zik-sh shell in userland

- `user/ziksh.rs` -> `build/ziksh.elf` (ZIKSH.ELF in FAT32) — prompt, line editing (backspace),
  commands: `echo <text>`, `help`, `clear`
- `kbd::pop()` ring buffer (IRQ1 -> KBUF), syscall 6 = `sys_kbd_read()`, 7 = `sys_brk(inc)`
- test: `tools/test_sh.py` (sendkey help + ret) -> `zik-sh: echo <text>, help, clear`

### fd table: sys_open + sys_read(fd)

- syscall 4 = `sys_open(name) -> fd` (file ka pura content kernel buffer me, fd table 8 slots)
- syscall 5 = `sys_read(fd, buf, len) -> bytes` (fd ke offset se copy, offset advance)
- syscall 3 = `sys_read(name, ...)` (purana direct path bhi hai)
- user program: open -> read -> write -> exit  (`userland: HELLO.TXT = hello zikriyon`)

### sys_read works (FAT32 file -> user buffer)

- `sys_read(name_ptr, name_len, buf, max)` (rax=3) -> FAT32 se file padh ke user buffer me
- bug jo mila: syscall handler me ATA channel **slave** select nahi tha -> wrong disk se read
  -> n=0. Fix: `ata::set_channel(0x1F0, true)` around the read.
- `bcmp` bhi provide kiya (string compare -> core ka bcmp)
- output: `userland: HELLO.TXT = hello zikriyon`

### ELF64 loader (userland ELF from FAT32 -> ring 3)

- `src/elfload.rs`: ELF64 header + PT_LOAD segments (filesz copy, memsz zero), entry point
- `fat32::read_file_chain` + `fat_next`: multi-cluster file (cluster chain FAT se follow)
- `memset/memcpy/memcmp` provide kiye (rustc generated calls)
- output: `K7: HELLO.ELF size=0x1250 entry=0x400000` -> `hello from zikriyon userland!`

### First step (flat binary)

- `user/hello.rs` + `user/link.ld` -> flat binary at 0x400000 (`build/hello.bin`, 80 bytes)
- `tools/mkfat32.py`: HELLO.BIN entry (cluster 4) image me
- `fat32::read_file(name, dest)` — root dir me 8.3 name dhoondh ke cluster padhta hai
- `usermode::enter_user_at(entry)` — ring 3 entry kisi bhi address pe
- output: `K7: loaded HELLO.BIN size=0x50` -> `hello from zikriyon userland!`

### K6 DONE + ATA PIO

- `src/ata.rs`: ATA PIO LBA28 sector read (primary master/slave), 256-word reads
- test: boot disk sector 0 read -> `0xFA 0x31 0xC0 0x8E 0xD8 ...` (stage1 ke pehle bytes)
- `src/fat32.rs`: BPB parse (bytes/sector, sec/cluster, data start, root cluster), root dir
  listing (8.3 names, cluster, size) — `tools/mkfat32.py` se FAT32 image banti hai
  (HELLO.TXT = "hello zikriyon")
- `ata::set_channel(base, slave)`: primary 0x1F0 / secondary 0x170, master/slave + 400ns delay
- **Fix**: slave pe LBA28 (0x20) ERR deta tha -> **LBA48 (0x24)** read kaam kiya
  (`ata::read_sector48`), FAT32 mount + root listing:
  `ZIKRIYON.OS (volume label)`, `HELLO.TXT (cluster 0x3, 0xD bytes)`, `root entries=0x2`
- cluster = (rd16(e,20)<<16) | rd16(e,26) (high/low word) fix

### keyboard + VGA console + mouse

**Boot hang ka reason mil gaya**: `fb::clear()` ka loop rustc ne SSE me vectorize kiya,
aur `enable_sse()` usse baad me call hota tha -> #UD (exception 6) -> IDT bhi abhi set nahi
tha -> triple fault. Fix: `enable_sse()` sabse pehle (serial_init ke baad).
VGA text console ab ON: screendump me 18217 bright pixels. Mouse IRQ12 bhi kaam kar raha
hai (mouse_move test: coords 0xFA,0xD8 -> 0xE6,0x1B0 -> 0x1D2,0x288).

### Keyboard

**Open issue**: `fb::clear()` (VGA 0xB8000 writes) ya serial mirror on karte hi kernel
banner se pehle hang ho jata hai — isliye abhi `fb::clear()` aur mirror comment out hain
(kernel boots, keyboard + threads chalte hain). Next: isi crash ko debug karna.
`src/mouse.rs` bhi likha hua hai (IRQ12) par abhi wire nahi kiya.

### VGA text console

- `src/fb.rs`: VGA text console (0xB8000, 80x25, scroll, cursor), serial output mirror hota hai
- `tools/test_fb.py`: QEMU `screendump` -> bright pixels count (1044) -> FB OK

### PS/2 keyboard driver

- `src/kbd.rs`: IRQ1 (vector 33) handler, scancode set 1 -> ASCII, Shift support,
  master PIC me IRQ1 unmask
- `tools/test_kbd.py`: QEMU monitor `sendkey` se test (h i space z i -> serial pe dikhte hain)
- fix: `sys_exit` path me `sti` (warna IF=0 reh jata tha, keyboard IRQ fire nahi hota)
- baki K6: framebuffer (VBE/GOP), PS/2 mouse, virtio-blk/AHCI + FAT32

## K5 DONE — ring 3 + int 0x80 syscalls

- `src/usermode.rs`: naya GDT (null, kcode 0x08, kdata 0x10, udata 0x18, ucode 0x20, TSS 0x28),
  TSS + `ltr`, page tables pe USER bit (PML4/PDPT/PD), IDT gate 0x80 (DPL3, attr 0xEE)
- `enter_user()`: `iretq` -> ring 3 (CS 0x23, SS 0x1B, RFLAGS 0x202), TSS.rsp0 = kernel stack
- syscalls: `rax=1` sys_write(buf,len) -> serial, `rax=2` sys_exit
- output: `hello from ring 3` + `K5: sys_exit from ring 3 ok`

## K4 DONE — kernel threads + round-robin scheduler

- `src/sched.rs`: `Thread { rsp, id, state }`, 4 slots, `spawn(entry, id)` (stack PMM page se,
  fake frame: r15..rbx + ret address), `schedule()` (round-robin), `ctx_switch(prev_rsp_ptr, next_rsp)`
  asm (push rbx/rbp/r12-r15 -> swap rsp -> pop -> ret)
- timer IRQ0 se preempt: har 10 tick pe `sched::on_tick(TICKS)`
- SSE enable (CR0.EM clear, CR4.OSFXSR|OSXMMEXCPT) — warna rustc ka `xorps` #UD deta tha
- test: thread A/B print karte hain, timer se alternate hote hain:
  `AAAAAAAAAABBBBBBBBBBAAAAAAAAAA...`

## K3 DONE — IDT + exceptions + PIC + PIT timer

- `src/idt.rs`: IDT (256 entries), 48 ISR stubs (asm, AT&T syntax via `.att_syntax prefix`),
  exception handler (vector, err, rip, CR2 for #PF), PIC 8259 remap (32..47), PIT 100 Hz
- `_entry` in `.text.entry` (linker.ld me sabse pehle -> 0x100000 pe, stage2 isi pe jump karta hai)
- test: 150 timer ticks (0x32/0x64/0x96 print) + `int3` exception catch

```
K3: IDT + PIC + PIT (100 Hz)
tick 0x32 / tick 0x64 / tick 0x96
K3: timer ticks ok = 0x96
K3: test exception (int3)
!! EXCEPTION 0x3 err=0x0 rip=0x1018FA
Zikriyon Kernel PANIC
```

## K2 DONE — memory (E820 + bitmap PMM + bump heap)

- stage2 E820 map collect karta hai (entries @0x5000, count @0x4FFC)
- kernel: bitmap PMM (1 GiB / 4 KiB pages), `alloc_page()`, `pmm_mark_free/used`
- bump heap 0x140000..0x200000, `kmalloc(size, align)`
- serial output: hex printer (shift-based; decimal `n /= 10` path hang kar raha tha)
- fixes: stage2 kernel copy 32KB -> 64KB (`.data` ka hissa cut ho raha tha -> HEAP_CUR 0)

```
Zikriyon Kernel 0.2.0 - ZIKOS
boot: BIOS | long mode | identity paging 1 GiB
E820 entries: 0x7
free pages: 0x7DE0 pages
alloc: 0x200000 0x201000 0x202000
page write/read: ok
heap_cur: 0x140000
kmalloc(64): 0x140000
heap write: ok
K2: memory ok
```

## K1 DONE — boot -> long mode -> serial banner

- `boot/bios/stage1.S` — MBR boot sector (512 B): stage2 disk se load karta hai
- `boot/bios/stage2.S` — real mode -> protected mode -> long mode, 1 GiB identity paging
  (2 MiB pages), kernel ko 1 MiB pe copy, jump
- `src/main.rs` — `kmain`: COM1 serial init + banner "Zikriyon Kernel 0.1.0 - ZIKOS"
- `linker.ld` — kernel load at 0x100000
- `tools/build.sh` — as/ld/rustc/objcopy -> build/zikriyon.img (raw disk, 300 sectors)

```
as --32 stage1.S -> ld -Ttext 0x7C00 --oformat binary  -> build/stage1.bin  (sector 0)
as --32 stage2.S -> ld -Ttext 0x7E00 --oformat binary  -> build/stage2.bin  (sectors 1..64)
rustc --emit obj src/main.rs -> ld -T linker.ld -> objcopy -O binary -> build/kernel.bin (LBA 65)
```

## Build

```bash
. /scratch/work/env.sh
bash tools/build.sh
qemu-system-x86_64 -drive file=build/zikriyon.img,format=raw,if=ide -m 128M -nographic -no-reboot
```

## K1 verify

```
qemu-system-x86_64 -drive file=build/zikriyon.img,format=raw,if=ide -m 128M -nographic -no-reboot
-> Zikriyon Kernel 0.1.0 - ZIKOS
   boot: BIOS | long mode | identity paging 1 GiB
   K1: boot ok
```

Fixes jo K1 me lage: stage2 ka far jump (0x66 EA + 32-bit offset), boot drive DL ko
variable me save (DX debug se clobber hota tha), page-table zeroing range
(0x3000 dwords se stage2 wipe ho raha tha -> 0xC00 dwords).

## Roadmap

K1 boot -> serial print | K2 memory (PMM/paging/heap) | K3 interrupts+timer |
K4 threads/scheduler | K5 syscalls + ring 3 + ELF | K6 drivers (fb, kb, mouse, blk, FAT32) |
K7 userland (zik-sh, ZikD/ZikWM) | K8 net | K9 ZikriyonOS stack | K10 polish
