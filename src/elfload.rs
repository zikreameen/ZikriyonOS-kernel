//! Zikriyon Kernel — K7: ELF64 loader (PT_LOAD segments, identity mapped).
use crate::serial_write;

fn rd16(b: *const u8, o: usize) -> u16 {
    unsafe { (*(b.add(o)) as u16) | ((*(b.add(o + 1)) as u16) << 8) }
}
fn rd32(b: *const u8, o: usize) -> u32 {
    unsafe {
        (*(b.add(o)) as u32) | ((*(b.add(o + 1)) as u32) << 8)
            | ((*(b.add(o + 2)) as u32) << 16) | ((*(b.add(o + 3)) as u32) << 24)
    }
}
fn rd64(b: *const u8, o: usize) -> u64 {
    rd32(b, o) as u64 | ((rd32(b, o + 4) as u64) << 32)
}

/// Load an ELF64 image from buf; returns entry point (0 on error).
pub unsafe fn load(buf: *const u8, size: usize) -> u64 {
    if size < 64 || *buf != 0x7F || *buf.add(1) != b'E' || *buf.add(2) != b'L' || *buf.add(3) != b'F' {
        return 0;
    }
    if *buf.add(4) != 2 {
        return 0; // ELF64 only
    }
    let entry = rd64(buf, 24);
    let phoff = rd64(buf, 32) as usize;
    let phentsize = rd16(buf, 54) as usize;
    let phnum = rd16(buf, 56) as usize;
    let mut i = 0usize;
    while i < phnum {
        let ph = buf.add(phoff + i * phentsize);
        let ptype = rd32(ph, 0);
        if ptype == 1 {
            // PT_LOAD
            let off = rd64(ph, 8) as usize;
            let vaddr = rd64(ph, 16) as *mut u8;
            let filesz = rd64(ph, 32) as usize;
            let memsz = rd64(ph, 40) as usize;
            let mut k = 0usize;
            while k < filesz && off + k < size {
                *vaddr.add(k) = *buf.add(off + k);
                k += 1;
            }
            while k < memsz {
                *vaddr.add(k) = 0;
                k += 1;
            }
        }
        i += 1;
    }
    let _ = serial_write;
    entry
}
