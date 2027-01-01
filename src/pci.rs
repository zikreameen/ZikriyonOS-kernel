//! Zikriyon Kernel — K8 step 1: PCI config space enumeration (ports 0xCF8/0xCFC).
use crate::{serial_hex, serial_write};

unsafe fn outl(port: u16, v: u32) {
    core::arch::asm!("out dx, eax", in("dx") port, in("eax") v, options(nomem, nostack));
}
unsafe fn inl(port: u16) -> u32 {
    let v: u32;
    core::arch::asm!("in eax, dx", out("eax") v, in("dx") port, options(nomem, nostack));
    v
}

pub unsafe fn write32(bus: u8, dev: u8, func: u8, off: u8, v: u32) {
    let addr = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | (off as u32 & 0xFC);
    outl(0xCF8, addr);
    outl(0xCFC, v);
}

pub unsafe fn read32(bus: u8, dev: u8, func: u8, off: u8) -> u32 {
    let addr = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | (off as u32 & 0xFC);
    outl(0xCF8, addr);
    inl(0xCFC)
}

/// Scan bus 0..4: print vendor:device + class for each present function.
pub unsafe fn enumerate() -> u32 {
    let mut found = 0u32;
    let mut bus = 0u32;
    while bus < 5 {
        let mut dev = 0u32;
        while dev < 32 {
            let mut func = 0u32;
            while func < 8 {
                let id = read32(bus as u8, dev as u8, func as u8, 0);
                if id != 0xFFFF_FFFF && id != 0 {
                    let class = read32(bus as u8, dev as u8, func as u8, 0x08) >> 24;
                    serial_write("pci ");
                    serial_hex(bus as u64);
                    serial_write(":");
                    serial_hex(dev as u64);
                    serial_write(".");
                    serial_hex(func as u64);
                    serial_write(" id=");
                    serial_hex(id as u64);
                    serial_write(" class=");
                    serial_hex(class as u64);
                    serial_write("\r\n");
                    found += 1;
                }
                func += 1;
            }
            dev += 1;
        }
        bus += 1;
    }
    found
}

/// Find device by vendor:device id; returns (bus, dev, func) or None.
pub unsafe fn find(vendor: u16, device: u16) -> Option<(u8, u8, u8)> {
    let mut bus = 0u8;
    while bus < 5 {
        let mut dev = 0u8;
        while dev < 32 {
            let mut func = 0u8;
            while func < 8 {
                let id = read32(bus, dev, func, 0);
                if id != 0xFFFF_FFFF && (id & 0xFFFF) as u16 == vendor && (id >> 16) as u16 == device {
                    return Some((bus, dev, func));
                }
                func += 1;
            }
            dev += 1;
        }
        bus += 1;
    }
    None
}
