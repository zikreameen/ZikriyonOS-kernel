//! Zikriyon Kernel — K8 step 3: e1000 TX descriptor ring (send one ARP frame).
use crate::{alloc_page, serial_hex, serial_write};

pub static mut MMIO: *mut u32 = core::ptr::null_mut();
pub static mut MAC: [u8; 6] = [0; 6];

#[inline(always)]
unsafe fn reg(off: u32) -> u32 {
    *MMIO.add((off / 4) as usize)
}
#[inline(always)]
unsafe fn wreg(off: u32, v: u32) {
    *MMIO.add((off / 4) as usize) = v;
}

pub unsafe fn init(mmio: *mut u32) {
    MMIO = mmio;
    let ral = reg(0x5400);
    let rah = reg(0x5404);
    MAC[0] = (ral & 0xFF) as u8;
    MAC[1] = ((ral >> 8) & 0xFF) as u8;
    MAC[2] = ((ral >> 16) & 0xFF) as u8;
    MAC[3] = ((ral >> 24) & 0xFF) as u8;
    MAC[4] = (rah & 0xFF) as u8;
    MAC[5] = ((rah >> 8) & 0xFF) as u8;
    // reset + enable
    wreg(0x0000, reg(0x0000) | (1 << 26)); // CTRL.RST
    let mut t = 0u32;
    while t < 1000000 && reg(0x0000) & (1 << 26) != 0 { t += 1; }
    wreg(0x0000, reg(0x0000) | (1 << 6)); // CTRL.SLU (set link up)
    wreg(0x0000, reg(0x0000) | (1 << 5)); // CTRL.ASDE
}

/// Send one 42-byte ARP request (broadcast) through the TX ring.
pub unsafe fn send_arp() -> u32 {
    let ring = alloc_page();
    let buf = alloc_page();
    if ring == 0 || buf == 0 {
        return 0;
    }
    let f = buf as *mut u8;
    // ethernet header: dst broadcast
    let mut i = 0usize;
    while i < 6 { *f.add(i) = 0xFF; i += 1; }
    let mut i = 0usize;
    while i < 6 { *f.add(6 + i) = MAC[i]; i += 1; }
    *f.add(12) = 0x08; *f.add(13) = 0x06; // ARP
    *f.add(14) = 0x00; *f.add(15) = 0x01; // htype ethernet
    *f.add(16) = 0x08; *f.add(17) = 0x00; // ptype IPv4
    *f.add(18) = 6; *f.add(19) = 4;
    *f.add(20) = 0x00; *f.add(21) = 0x01; // request
    let mut i = 0usize;
    while i < 6 { *f.add(22 + i) = MAC[i]; i += 1; }
    let mut i = 0usize;
    while i < 4 { *f.add(28 + i) = 0; i += 1; }      // sender IP 0.0.0.0
    let mut i = 0usize;
    while i < 6 { *f.add(32 + i) = 0; i += 1; }      // target MAC 0
    *f.add(38) = 10; *f.add(39) = 0; *f.add(40) = 2; *f.add(41) = 2; // target IP 10.0.2.2

    // TX descriptor 0 (legacy 16-byte layout)
    let db = ring as *mut u8;
    *(db as *mut u64) = buf;                    // buffer address
    *(db.add(8) as *mut u16) = 42;              // length
    *db.add(10) = 0;                            // cso
    *db.add(11) = 0x0B;                         // cmd: EOP | IFCS | RS
    *db.add(12) = 0;                            // status (DD set by NIC)
    *db.add(13) = 0;                            // css
    *(db.add(14) as *mut u16) = 0;              // special

    wreg(0x3800, ring as u32); // TDBAL
    wreg(0x3804, 0);           // TDBAH
    wreg(0x3808, 128);         // TDLEN (8 descriptors)
    wreg(0x3810, 0);           // TDH
    wreg(0x3818, 1);           // TDT
    wreg(0x0410, 0x0060200A);  // TIPG
    wreg(0x0400, 0x4010A);     // TCTL: EN | PSP | CT=0x10 | COLD=0x40
    wreg(0x3818, 1);           // TDT dobara (TCTL ke baad)
    serial_write("e1000 status2=");
    serial_hex(reg(0x0008) as u64);
    serial_write(" tctl=");
    serial_hex(reg(0x0400) as u64);
    serial_write(" tdbal=");
    serial_hex(reg(0x3800) as u64);
    serial_write(" tdt=");
    serial_hex(reg(0x3818) as u64);
    serial_write("\r\n");
    let mut t = 0u32;
    while t < 2000000 && reg(0x3810) == 0 { t += 1; }
    let head = reg(0x3810);
    serial_write("e1000 tx head=");
    serial_hex(head as u64);
    serial_write(" status=");
    serial_hex(*db.add(12) as u64);
    serial_write("\r\n");
    head
}
