#!/usr/bin/env bash
# Zikriyon Kernel — K1 build: bootloader + kernel -> raw disk image -> ISO
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
mkdir -p build

# 1) bootloader stages (GNU as, 16-bit)
as --32 -o build/stage1.o boot/bios/stage1.S
ld -m elf_i386 -Ttext 0x7C00 --oformat binary -o build/stage1.bin build/stage1.o
as --32 -o build/stage2.o boot/bios/stage2.S
ld -m elf_i386 -Ttext 0x7E00 --oformat binary -o build/stage2.bin build/stage2.o

# 2) kernel (Rust no_std -> obj -> ld -> flat binary at 1 MiB)
rustc --edition 2021 --crate-type bin --emit obj -C panic=abort -C opt-level=2 \
      -C relocation-model=static -C code-model=kernel \
      -o build/kernel.o src/main.rs
# core ke panicking symbols ko apne stub pe alias karo (obj-only link me core ka object nahi aata)
DEFS=""
for sym in $(nm -u build/kernel.o | awk '{print $2}' | grep '^_ZN4core.*panicking' || true); do
    DEFS="$DEFS --defsym=$sym=zikos_panic_stub"
done
ld -T linker.ld $DEFS -o build/kernel.elf build/kernel.o
objcopy -O binary build/kernel.elf build/kernel.bin

# 3) disk image: stage1 (1 sector) + stage2 (64 sectors) + kernel (128 sectors)
dd if=/dev/zero of=build/zikriyon.img bs=512 count=300 status=none
dd if=build/stage1.bin of=build/zikriyon.img bs=512 seek=0 conv=notrunc status=none
dd if=build/stage2.bin of=build/zikriyon.img bs=512 seek=1 conv=notrunc status=none
dd if=build/kernel.bin of=build/zikriyon.img bs=512 seek=65 conv=notrunc status=none
ls -l build/zikriyon.img build/kernel.bin
echo "OK: build/zikriyon.img"
