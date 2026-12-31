//! Zikriyon Kernel — K6: PS/2 keyboard driver (IRQ1, scancode set 1).
use crate::{serial_putc, serial_write};

static mut SHIFT: bool = false;
static mut KBUF: [u8; 64] = [0; 64];
static mut KHEAD: usize = 0;
static mut KTAIL: usize = 0;

pub unsafe fn pop() -> u8 {
    if KHEAD == KTAIL {
        return 0;
    }
    let c = KBUF[KHEAD];
    KHEAD = (KHEAD + 1) % 64;
    c
}

const MAP: [u8; 0x3A] = *b"\0\x1b1234567890-=\x08\tqwertyuiop[]\n\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";

pub unsafe fn on_irq() {
    let sc = inb(0x60);
    if sc == 0x2A || sc == 0x36 {
        SHIFT = true;
        return;
    }
    if sc == 0xAA || sc == 0xB6 {
        SHIFT = false;
        return;
    }
    if sc & 0x80 != 0 {
        return;
    }
    let idx = sc as usize;
    if idx < MAP.len() {
        let mut c = MAP[idx];
        if c == 0 {
            return;
        }
        if SHIFT && c >= b'a' && c <= b'z' {
            c -= 32;
        }
        if c == b'\n' {
            serial_write("\r\n");
        } else {
            serial_putc(c);
        }
        let next = (KTAIL + 1) % 64;
        if next != KHEAD {
            KBUF[KTAIL] = c;
            KTAIL = next;
        }
    }
}

unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    core::arch::asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    v
}
unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags));
}

/// Unmask IRQ1 (keyboard) on the master PIC.
pub unsafe fn init() {
    let m = inb(0x21);
    outb(0x21, m & !0x02);
}
