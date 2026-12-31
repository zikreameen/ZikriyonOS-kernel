//! Zikriyon Kernel — K6: ATA PIO (LBA28) sector read.
static mut SLAVE: bool = false;
static mut BASE: u16 = 0x1F0;
pub static mut LAST_ST: u8 = 0;

unsafe fn inb(p: u16) -> u8 { let v: u8; core::arch::asm!("in al, dx", out("al") v, in("dx") p, options(nomem, nostack, preserves_flags)); v }
unsafe fn outb(p: u16, v: u8) { core::arch::asm!("out dx, al", in("dx") p, in("al") v, options(nomem, nostack, preserves_flags)); }
unsafe fn inw(p: u16) -> u16 { let v: u16; core::arch::asm!("in ax, dx", out("ax") v, in("dx") p, options(nomem, nostack, preserves_flags)); v }

pub unsafe fn set_slave(s: bool) { SLAVE = s; }
pub unsafe fn status() -> u8 { inb(BASE + 7) }
pub unsafe fn set_channel(base: u16, slave: bool) { BASE = base; SLAVE = slave; }

pub unsafe fn read_sector(lba: u32, buf: *mut u8) -> bool {
    let base: u16 = BASE;
    let sel: u8 = if SLAVE { 0xB0 } else { 0xE0 };
    outb(base + 6, sel | ((lba >> 24) & 0x0F) as u8);
    // drive select ke baad 400 ns delay + BSY clear hone tak wait
    let mut d = 0usize;
    while d < 4 { let _ = inb(base + 7); d += 1; }
    let mut w = 0u32;
    while w < 1000000 && (inb(base + 7) & 0x80) != 0 { w += 1; }
    outb(base + 2, 1);
    outb(base + 3, (lba & 0xFF) as u8);
    outb(base + 4, ((lba >> 8) & 0xFF) as u8);
    outb(base + 5, ((lba >> 16) & 0xFF) as u8);
    outb(base + 7, 0x20);
    let mut t = 0u32;
    while t < 1000000 {
        let st = inb(base + 7);
        if st & 0x80 == 0 { break; }
        t += 1;
    }
    let mut t = 0u32;
    loop {
        let st = inb(base + 7);
        if st & 0x08 != 0 { break; }
        if st & 0x01 != 0 {
            LAST_ST = st;
            return false;
        }
        t += 1;
        if t > 1000000 {
            LAST_ST = inb(base + 7);
            return false;
        }
    }
    let mut i = 0usize;
    while i < 256 {
        let w = inw(base + 0);
        *buf.add(i * 2) = (w & 0xFF) as u8;
        *buf.add(i * 2 + 1) = (w >> 8) as u8;
        i += 1;
    }
    true
}

/// IDENTIFY DEVICE (0xEC): 512-byte identify data into buf. Returns true on success.
pub unsafe fn identify(buf: *mut u8) -> bool {
    let base = BASE;
    let sel: u8 = if SLAVE { 0xB0 } else { 0xE0 };
    outb(base + 6, sel);
    let mut d = 0usize;
    while d < 4 { let _ = inb(base + 7); d += 1; }
    let mut w = 0u32;
    while w < 1000000 && (inb(base + 7) & 0x80) != 0 { w += 1; }
    outb(base + 2, 0);
    outb(base + 3, 0);
    outb(base + 4, 0);
    outb(base + 5, 0);
    outb(base + 7, 0xEC);
    let mut t = 0u32;
    while t < 1000000 && (inb(base + 7) & 0x80) != 0 { t += 1; }
    let st = inb(base + 7);
    if st & 0x01 != 0 {
        LAST_ST = st;
        return false;
    }
    let mut k = 0u32;
    while k < 1000000 && (inb(base + 7) & 0x08) == 0 {
        if inb(base + 7) & 0x01 != 0 { LAST_ST = inb(base + 7); return false; }
        k += 1;
    }
    let mut i = 0usize;
    while i < 256 {
        let wv = inw(base + 0);
        *buf.add(i * 2) = (wv >> 8) as u8;
        *buf.add(i * 2 + 1) = (wv & 0xFF) as u8;
        i += 1;
    }
    true
}

/// LBA48 read (command 0x24) — kuch devices LBA28 pe ERR dete hain.
pub unsafe fn read_sector48(lba: u64, buf: *mut u8) -> bool {
    let base = BASE;
    let sel: u8 = if SLAVE { 0xB0 } else { 0xE0 };
    outb(base + 6, sel | 0x40);
    let mut d = 0usize;
    while d < 4 { let _ = inb(base + 7); d += 1; }
    let mut w = 0u32;
    while w < 1000000 && (inb(base + 7) & 0x80) != 0 { w += 1; }
    // high bytes
    outb(base + 2, 0);
    outb(base + 3, ((lba >> 24) & 0xFF) as u8);
    outb(base + 4, ((lba >> 32) & 0xFF) as u8);
    outb(base + 5, ((lba >> 40) & 0xFF) as u8);
    // low bytes
    outb(base + 2, 1);
    outb(base + 3, (lba & 0xFF) as u8);
    outb(base + 4, ((lba >> 8) & 0xFF) as u8);
    outb(base + 5, ((lba >> 16) & 0xFF) as u8);
    outb(base + 7, 0x24);
    let mut t = 0u32;
    while t < 1000000 && (inb(base + 7) & 0x80) != 0 { t += 1; }
    let mut k = 0u32;
    while k < 1000000 {
        let st = inb(base + 7);
        if st & 0x08 != 0 { break; }
        if st & 0x01 != 0 { LAST_ST = st; return false; }
        k += 1;
    }
    let mut i = 0usize;
    while i < 256 {
        let wv = inw(base + 0);
        *buf.add(i * 2) = (wv & 0xFF) as u8;
        *buf.add(i * 2 + 1) = (wv >> 8) as u8;
        i += 1;
    }
    true
}
