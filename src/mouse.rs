//! Zikriyon Kernel — K6: PS/2 mouse (IRQ12, 3-byte packets).
use crate::serial_hex;

static mut PKT: [u8; 3] = [0; 3];
static mut IDX: usize = 0;
static mut MX: i32 = 0;
static mut MY: i32 = 0;

unsafe fn inb(p: u16) -> u8 {
    let v: u8;
    core::arch::asm!("in al, dx", out("al") v, in("dx") p, options(nomem, nostack, preserves_flags));
    v
}
unsafe fn outb(p: u16, v: u8) {
    core::arch::asm!("out dx, al", in("dx") p, in("al") v, options(nomem, nostack, preserves_flags));
}
unsafe fn wait_write() {
    let mut i = 0;
    while i < 100000 && (inb(0x64) & 2) != 0 { i += 1; }
}
unsafe fn wait_read() {
    let mut i = 0;
    while i < 100000 && (inb(0x64) & 1) == 0 { i += 1; }
}
unsafe fn cmd(c: u8) {
    wait_write();
    outb(0x64, c);
}

pub unsafe fn init() {
    // enable aux port (mouse)
    cmd(0xA8);
    // enable IRQ12: read config byte, set bit 1, write back
    cmd(0x20);
    wait_read();
    let mut cfg = inb(0x60);
    cfg |= 0x02;
    cfg &= !0x20; // clear mouse clock disable
    cmd(0x60);
    wait_write();
    outb(0x60, cfg);
    // set defaults + enable data reporting
    cmd(0xD4); wait_write(); outb(0x60, 0xF6);
    cmd(0xD4); wait_write(); outb(0x60, 0xF4);
    // unmask IRQ2 (cascade) on master and IRQ12 on slave
    let m = inb(0x21);
    outb(0x21, m & !0x04);
    let sl = inb(0xA1);
    outb(0xA1, sl & !0x10);
}

pub unsafe fn on_irq() {
    let b = inb(0x60);
    if IDX == 0 && (b & 0x08) == 0 {
        return; // sync byte missing
    }
    PKT[IDX] = b;
    IDX += 1;
    if IDX < 3 {
        return;
    }
    IDX = 0;
    let flags = PKT[0];
    let dx = PKT[1] as i32 - if flags & 0x10 != 0 { 256 } else { 0 };
    let dy = PKT[2] as i32 - if flags & 0x20 != 0 { 256 } else { 0 };
    MX += dx;
    MY -= dy;
    if (flags & 0x07) != 0 {
        serial_hex(MX as u64);
        crate::serial_write(",");
        serial_hex(MY as u64);
        crate::serial_write("\r\n");
    }
}
