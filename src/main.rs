//! Zikriyon Kernel — K1: boot to serial output.
#![no_std]
#![no_main]
#![allow(dead_code)]

use core::panic::PanicInfo;

const COM1: u16 = 0x3F8;

unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags));
}

unsafe fn serial_init() {
    outb(COM1 + 1, 0x00); // disable interrupts
    outb(COM1 + 3, 0x80); // DLAB
    outb(COM1 + 0, 0x03); // divisor 3 = 38400 baud
    outb(COM1 + 1, 0x00);
    outb(COM1 + 3, 0x03); // 8N1
    outb(COM1 + 2, 0xC7); // FIFO
    outb(COM1 + 4, 0x0B);
}

unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    core::arch::asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    v
}

unsafe fn serial_putc(c: u8) {
    while inb(COM1 + 5) & 0x20 == 0 {}
    outb(COM1, c);
}

fn serial_write(s: &str) {
    for &b in s.as_bytes() {
        unsafe { serial_putc(b) }
    }
}

#[no_mangle]
pub extern "C" fn kmain() -> ! {
    unsafe { serial_init() }
    serial_write("\r\n");
    serial_write("Zikriyon Kernel 0.1.0 - ZIKOS\r\n");
    serial_write("boot: BIOS | long mode | identity paging 1 GiB\r\n");
    serial_write("K1: boot ok\r\n");
    loop {
        unsafe { core::arch::asm!("hlt") }
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    serial_write("Zikriyon Kernel PANIC\r\n");
    loop {
        unsafe { core::arch::asm!("hlt") }
    }
}
