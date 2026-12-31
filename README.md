# Zikriyon Kernel

ZikriyonOS ka apna kernel — **100% scratch**, koi Linux code nahi. Rust `no_std`.

## Status: K1 (in progress)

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

## Known issue (K1)

Boot abhi "Booting from Hard Disk.." pe hang hota hai — serial pe banner nahi aata.
Debug next: stage1 DAP read (int 13h AH=42h) result, stage2 16->64 bit transition.

## Roadmap

K1 boot -> serial print | K2 memory (PMM/paging/heap) | K3 interrupts+timer |
K4 threads/scheduler | K5 syscalls + ring 3 + ELF | K6 drivers (fb, kb, mouse, blk, FAT32) |
K7 userland (zik-sh, ZikD/ZikWM) | K8 net | K9 ZikriyonOS stack | K10 polish
