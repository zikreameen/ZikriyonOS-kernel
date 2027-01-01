//! Zikriyon Kernel — K2: physical memory manager (E820 bitmap) + bump heap.
#![no_std]
#![no_main]
#![allow(dead_code)]

use core::panic::PanicInfo;

mod idt;
mod sched;
mod usermode;
mod kbd;
mod fb;
mod mouse;
mod ata;
mod fat32;
mod elfload;
mod pci;
mod e1000;
static mut ELF_ENTRY: u64 = 0;

const COM1: u16 = 0x3F8;

unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags));
}
unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    core::arch::asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    v
}
unsafe fn serial_init() {
    outb(COM1 + 1, 0x00);
    outb(COM1 + 3, 0x80);
    outb(COM1 + 0, 0x03);
    outb(COM1 + 1, 0x00);
    outb(COM1 + 3, 0x03);
    outb(COM1 + 2, 0xC7);
    outb(COM1 + 4, 0x0B);
}
pub unsafe fn serial_putc(c: u8) {
    while inb(COM1 + 5) & 0x20 == 0 {}
    outb(COM1, c);
}
static mut FB_ON: bool = false;
static mut FB_CX: u32 = 24;
static mut FB_CY: u32 = 100;

/// Framebuffer console: ek char draw karo (8x16 glyph) + cursor advance.
pub fn fb_disable() {
    unsafe { FB_ON = false; }
}

pub unsafe fn fb_putc(c: u8) {
    if !FB_ON {
        return; // framebuffer mapping se pehle mat likho
    }
    if c == b'\n' {
        FB_CX = 24;
        FB_CY += 16;
        if FB_CY > 740 {
            FB_CY = 100;
        }
        return;
    }
    if c == b'\r' || c < 0x20 {
        return;
    }
    let mut buf = [0u8; 1];
    buf[0] = c;
    let s = core::str::from_utf8_unchecked(&buf[..1]);
    fb_text_fb(FB_CX, FB_CY, s, 0x00181818, 0x00F5DDCB);
    FB_CX += 8;
    if FB_CX > 1000 {
        FB_CX = 24;
        FB_CY += 16;
        if FB_CY > 740 {
            FB_CY = 100;
        }
    }
}

pub fn serial_write(s: &str) {
    for &b in s.as_bytes() {
        unsafe {
            serial_putc(b);
            crate::fb::putc(b);
            fb_putc(b);
        }
    }
}
pub fn serial_hex(mut n: u64) {
    let hex = b"0123456789ABCDEF";
    let hp = hex.as_ptr();
    serial_write("0x");
    let mut shift = 60i32;
    let mut started = false;
    while shift >= 0 {
        let d = ((n >> shift) & 0xF) as usize;
        if d != 0 || started || shift == 0 {
            started = true;
            unsafe { serial_putc(*hp.add(d)) }
        }
        shift -= 4;
    }
    let _ = &mut n;
}

fn serial_num(mut n: u64) {
    let mut buf = [0u8; 20];
    let p = buf.as_mut_ptr();
    let mut i = 0usize;
    if n == 0 {
        serial_write("0");
        return;
    }
    while n > 0 && i < 20 {
        unsafe { *p.add(i) = b'0' + (n % 10) as u8 }
        n /= 10;
        i += 1;
    }
    while i > 0 {
        i -= 1;
        unsafe { serial_putc(*p.add(i)) }
    }
}

// ---------------- K2: physical memory manager ----------------

const PAGE: u64 = 4096;
const MAX_PAGES: usize = 262144; // 1 GiB / 4 KiB
static mut BITMAP: [u64; MAX_PAGES / 64] = [0xFFFF_FFFF_FFFF_FFFF; MAX_PAGES / 64];
static mut FREE_PAGES: u64 = 0;

unsafe fn bm_ptr(idx: usize) -> *mut u64 {
    (core::ptr::addr_of_mut!(BITMAP) as *mut u64).add(idx / 64)
}

#[repr(C)]
struct E820Entry {
    base: u64,
    len: u64,
    typ: u32,
    attr: u32,
}

fn pmm_mark_free(addr: u64, len: u64) {
    let mut a = (addr + PAGE - 1) / PAGE;
    let end = (addr + len) / PAGE;
    while a < end && (a as usize) < MAX_PAGES {
        unsafe {
            let idx = a as usize;
            let mask = 1u64 << (idx % 64);
            let p = bm_ptr(idx);
            if *p & mask != 0 {
                *p &= !mask;
                FREE_PAGES += 1;
            }
        }
        a += 1;
    }
}

fn pmm_mark_used(addr: u64, len: u64) {
    let mut a = addr / PAGE;
    let end = (addr + len + PAGE - 1) / PAGE;
    while a < end && (a as usize) < MAX_PAGES {
        unsafe {
            let idx = a as usize;
            let mask = 1u64 << (idx % 64);
            let p = bm_ptr(idx);
            if *p & mask == 0 {
                *p |= mask;
                FREE_PAGES -= 1;
            }
        }
        a += 1;
    }
}

unsafe fn pmm_init() {
    let raw = *(0x4FFC as *const u32) as u64;
    let count = if raw > 32 { 32 } else { raw as usize };
    serial_write("E820 entries: ");
    serial_hex(raw);
    serial_write(" ");
    serial_write("\r\n");
    let base = 0x5000 as *const E820Entry;
    let mut i = 0usize;
    while i < count && i < 32 {
        let e = &*base.add(i);
        if e.typ == 1 {
            pmm_mark_free(e.base, e.len);
        }
        i += 1;
    }
    // kernel (1 MiB..), bootloader, E820 buffer, low 1 MiB: reserved
    pmm_mark_used(0, 0x100000);
    pmm_mark_used(0x100000, 0x100000); // kernel + heap (1 MiB)
    serial_write("free pages: ");
    serial_hex(FREE_PAGES);
    serial_write(" pages\r\n");
}

pub unsafe fn free_pages() -> u64 {
    FREE_PAGES
}

pub unsafe fn alloc_page() -> u64 {
    let mut i = 0usize;
    while i < MAX_PAGES / 64 {
        let p = bm_ptr(i * 64);
        if *p != 0xFFFF_FFFF_FFFF_FFFF {
            let mut b = 0u32;
            while b < 64 {
                if *p & (1u64 << b) == 0 {
                    *p |= 1u64 << b;
                    FREE_PAGES -= 1;
                    return ((i * 64 + b as usize) as u64) * PAGE;
                }
                b += 1;
            }
        }
        i += 1;
    }
    0
}

// bump heap: 0x140000..0x200000
static mut HEAP_CUR: u64 = 0x140000;
const HEAP_END: u64 = 0x200000;

unsafe fn kmalloc(size: u64, align: u64) -> u64 {
    let a = (HEAP_CUR + align - 1) & !(align - 1);
    if a + size > HEAP_END {
        return 0;
    }
    HEAP_CUR = a + size;
    a
}

unsafe fn enable_sse() {
    let mut cr0: u64;
    core::arch::asm!("mov {}, cr0", out(reg) cr0);
    cr0 &= !(1u64 << 2); // clear EM
    cr0 |= 1u64 << 1; // set MP
    core::arch::asm!("mov cr0, {}", in(reg) cr0);
    let mut cr4: u64;
    core::arch::asm!("mov {}, cr4", out(reg) cr4);
    cr4 |= (1u64 << 9) | (1u64 << 10); // OSFXSR | OSXMMEXCPT
    core::arch::asm!("mov cr4, {}", in(reg) cr4);
    // EFER.NXE = 1: NX bit enable (non-executable pages)
    let mut lo: u32;
    let mut hi: u32;
    core::arch::asm!("rdmsr", in("ecx") 0xC0000080u32, out("eax") lo, out("edx") hi);
    lo |= 1 << 11;
    core::arch::asm!("wrmsr", in("ecx") 0xC0000080u32, in("eax") lo, in("edx") hi);
    let mut l2: u32;
    let mut h2: u32;
    core::arch::asm!("rdmsr", in("ecx") 0xC0000080u32, out("eax") l2, out("edx") h2);
    serial_write("efer=");
    serial_hex(l2 as u64);
    serial_write("\r\n");
    // CR0.WP = 1: supervisor bhi read-only pages me write nahi kar sakta
    let mut c0: u64;
    core::arch::asm!("mov {}, cr0", out(reg) c0);
    c0 |= 1u64 << 16;
    core::arch::asm!("mov cr0, {}", in(reg) c0);
}

#[no_mangle]
pub extern "C" fn kmain() -> ! {
    unsafe { serial_init() }
    unsafe { enable_sse() }   // SSE pehle: rustc ka vectorized loop (fb::clear) warna #UD deta hai
    unsafe { fb::clear() }
    serial_write("\r\n");
    serial_write("Zikriyon Kernel 0.3.0 - ZIKOS\r\n");
    serial_write("boot: BIOS | long mode | identity paging 1 GiB\r\n");

    unsafe {
        pmm_init();
        // test: allocate 3 pages, write to them, free one
        let p1 = alloc_page();
        let p2 = alloc_page();
        let p3 = alloc_page();
        serial_write("alloc: ");
        serial_hex(p1);
        serial_write(" ");
        serial_hex(p2);
        serial_write(" ");
        serial_hex(p3);
        serial_write("\r\n");
        if p1 != 0 && p2 != 0 && p3 != 0 {
            *(p1 as *mut u64) = 0x5A5A_1234_DEAD_BEEF;
            *(p2 as *mut u64) = 0x1122_3344_5566_7788;
            serial_write("page write/read: ");
            if *(p1 as *mut u64) == 0x5A5A_1234_DEAD_BEEF && *(p2 as *mut u64) == 0x1122_3344_5566_7788 {
                serial_write("ok");
            } else {
                serial_write("FAIL");
            }
            serial_write(" last=");
            serial_hex(ata::LAST_ST as u64);
            serial_write("\r\n");
        }
        // heap test
        serial_write("heap_cur: ");
        serial_hex(HEAP_CUR);
        serial_write("\r\n");
        let h = kmalloc(64, 16);
        serial_write("kmalloc(64): ");
        serial_hex(h);
        serial_write("\r\n");
        if h != 0 {
            *(h as *mut u32) = 0xC0FFEE;
            serial_write("heap write: ");
            if *(h as *mut u32) == 0xC0FFEE { serial_write("ok"); } else { serial_write("FAIL"); }
            serial_write("\r\n");
        }
        serial_write("K2: memory ok\r\n");


        // ---- K3: IDT + PIC + PIT ----
        idt::init();
        serial_write("K3: IDT + PIC + PIT (100 Hz)\r\n");
        fb_gfx_test(); // ab IDT set hai -> fault ho to print hoga
        core::arch::asm!("sti");
        // wait ~1.5 s of timer ticks
        while idt::ticks() < 150 {
            core::arch::asm!("hlt");
        }
        serial_write("K3: timer ticks ok = ");
        serial_hex(idt::ticks());
        serial_write("\r\n");
        // ---- K4: threads ----
        serial_write("acpi rsdp=");
        serial_hex(acpi_rsdp());
        serial_write(" pm1a=");
        serial_hex(acpi_pm1a() as u64);
        serial_write("\r\n");
        if let Some((b, d, f)) = pci::find(0x8086, 0x100E) {
            let bar0 = pci::read32(b, d, f, 0x10) & !0xF;
            serial_write("e1000 at ");
            serial_hex(b as u64);
            serial_write(":");
            serial_hex(d as u64);
            serial_write(" bar0=");
            serial_hex(bar0 as u64);
            serial_write("\r\n");
            // BAR0 ko map karo (fb PD me hi — same PDPT[3] region)
            let pdi = ((bar0 >> 21) & 0x1FF) as usize;
            let base = core::ptr::addr_of_mut!(FB_PD.0) as *mut u64;
            *base.add(pdi) = (bar0 as u64 & !0x1FFFFF) | 0x9B | (1u64 << 63);
            let cr3: u64;
            core::arch::asm!("mov {}, cr3", out(reg) cr3);
            core::arch::asm!("mov cr3, {}", in(reg) cr3);
            let mmio = bar0 as *const u32;
            let status = *mmio.add(0x0008 / 4);
            let ral = *mmio.add(0x5400 / 4);
            let rah = *mmio.add(0x5404 / 4);
            // PCI command register: memory space + bus master enable (DMA ke liye zaroori)
            let cmd = pci::read32(b, d, f, 0x04);
            let newcmd = (cmd & 0xFFFF) | 0x6;
            pci::write32(b, d, f, 0x04, (cmd & 0xFFFF_0000) | newcmd);
            serial_write("pci cmd=");
            serial_hex(pci::read32(b, d, f, 0x04) as u64);
            serial_write("\r\n");
            e1000::init(mmio as *mut u32);
            e1000::send_arp();
            serial_write("e1000 status=");
            serial_hex(status as u64);
            serial_write(" mac=");
            serial_hex(rah as u64);
            serial_write(":");
            serial_hex(ral as u64);
            serial_write("\r\n");
        }
        serial_write("K8: pci devices=");
        serial_hex(pci::enumerate() as u64);
        serial_write("\r\n");
        serial_write("K7: syscalls 1..=17, threads=");
        serial_hex(sched::thread_count());
        serial_write("\r\n");
        serial_write("K4: spawning threads\r\n");
        let a = sched::spawn(thread_a as u64, 1);
        let b = sched::spawn(thread_b as u64, 2);
        serial_write("thread idx a=");
        serial_hex(a as u64);
        serial_write(" b=");
        serial_hex(b as u64);
        serial_write("\r\n");
        let mut n = 0u64;
        while n < 40 {
            serial_write("M");
            n += 1;
            let mut k = 0u64;
            while k < 2000000 {
                core::arch::asm!("nop");
                k += 1;
            }
        }
        serial_write("\r\nK4: main done\r\n");

        mouse::init();
        serial_write("K6: PS/2 mouse IRQ12\r\n");
        // ---- K6: PS/2 keyboard ----
        kbd::init();
        serial_write("K6: PS/2 keyboard IRQ1 unmasked\r\n");

        // ---- K6: ATA PIO read test (boot disk, sector 0) ----
        {
            let buf = kmalloc(512, 16) as *mut u8;
            ata::set_slave(false);
            if ata::read_sector(0, buf) {
                serial_write("K6: ATA sector 0 = ");
                let mut i = 0usize;
                while i < 8 {
                    serial_hex(*buf.add(i) as u64);
                    serial_write(" ");
                    i += 1;
                }
                serial_write("\r\n");
            } else {
                serial_write("K6: ATA read FAIL\r\n");
            }
        }

        // ---- K6: FAT32 on secondary disk (slave) ----
        {
            // FAT32 disk: pehle primary slave, phir secondary master try karo
            let sec = kmalloc(512, 16) as *mut u8;
            ata::set_channel(0x1F0, true);
            serial_write("ata st(1F0,slave)=");
            serial_hex(ata::status() as u64);
            let mut ok = false;
            let mut tries = 0usize;
            while tries < 3 && !ok {
                ok = ata::read_sector(0, sec);
                tries += 1;
            }
            if !ok {
                serial_write("K6: LBA28 read fail, LBA48 try\r\n");
                ok = ata::read_sector48(0, sec);
            }
            if !ok {
                ata::set_channel(0x170, false);
                serial_write(" st(170,mas)=");
                serial_hex(ata::status() as u64);
                ok = ata::read_sector(0, sec);
            }
            serial_write("\r\n");
            serial_write(if ok { "K6: FAT disk found\r\n" } else { "K6: no FAT disk\r\n" });
            if !ok {
                // IDENTIFY (0xEC) se slave se baat karo
                let idb = kmalloc(512, 16) as *mut u8;
                ata::set_channel(0x1F0, true);
                if ata::identify(idb) {
                    serial_write("K6: IDENTIFY ok, model=");
                    let mut mi = 0usize;
                    while mi < 20 {
                        let c = *idb.add(54 + mi * 2);
                        if c == 0 { break; }
                        serial_putc(c);
                        mi += 1;
                    }
                    serial_write("\r\n");
                } else {
                    serial_write("K6: IDENTIFY fail st=");
                    serial_hex(ata::LAST_ST as u64);
                    serial_write("\r\n");
                }
            }
            match fat32::mount(sec) {
                Some(f) => {
                    serial_write("K6: FAT32 mounted, root cluster=");
                    serial_hex(f.root_cluster as u64);
                    serial_write("\r\n");
                    let n = fat32::list_root(&f, sec);
                    let eb = kmalloc(16384, 16) as *mut u8;
                    let esz = fat32::read_file_chain(&f, sec, "ZIKSH.ELF", eb, 16384);
                    serial_write("K7: ZIKSH.ELF size=");
                    serial_hex(esz as u64);
                    let ep = elfload::load(eb, esz as usize);
                    serial_write(" entry=");
                    serial_hex(ep);
                    serial_write("\r\n");
                    ELF_ENTRY = ep;
                    fat32::FAT_INFO = Some(fat32::Fat { bytes_per_sec: f.bytes_per_sec, sec_per_cluster: f.sec_per_cluster, data_start: f.data_start, root_cluster: f.root_cluster, fat_start: f.fat_start });
                    serial_write("K6: root entries=");
                    serial_hex(n as u64);
                    serial_write("\r\n");
                }
                None => {
                    serial_write("K6: FAT32 mount FAIL last_st=");
                    serial_hex(ata::LAST_ST as u64);
                    serial_write("\r\n");
                }
            }
            ata::set_channel(0x1F0, false);
        }

        // ---- K5: ring 3 + int 0x80 ----
        usermode::init();
        serial_write("K5: GDT+TSS+user segs, entering ring 3\r\n");
        usermode::enter_user_at(if ELF_ENTRY != 0 { ELF_ENTRY } else { 0x400000 });
    }
    loop {
        unsafe { core::arch::asm!("hlt") }
    }
}

#[repr(align(4096))]
struct Align4k([u64; 512]);
static mut FB_PD: Align4k = Align4k([0; 512]);

unsafe fn fb_gfx_test() {
    let r1 = *(0x4FF0 as *const u16) as u64;
    let r2 = *(0x4FF2 as *const u16) as u64;
    let xr = *(0x4FF4 as *const u16) as u64;
    let yr = *(0x4FF6 as *const u16) as u64;
    serial_write("vbe: 4f01=");
    serial_hex(r1);
    serial_write(" 4f02=");
    serial_hex(r2);
    serial_write(" res=");
    serial_hex(xr);
    serial_write("x");
    serial_hex(yr);
    serial_write("\r\n");
    let addr = *(0x4FF8 as *const u32) as u64;
    serial_write("vbe: fb addr=");
    serial_hex(addr);
    serial_write("\r\n");
    // framebuffer ko page tables me map karo (PDPT[3] -> naya PD, 2 MiB pages)
    // PD ke liye static array (PMM page reuse se clobber ho raha tha)
    let pd = core::ptr::addr_of_mut!(FB_PD.0) as u64;
    let mut z = 0usize;
    while z < 512 {
        *((pd as *mut u64).add(z)) = 0;
        z += 1;
    }
    let pml4 = 0x1000 as *mut u64;
    let pdpt = 0x2000 as *mut u64;
    let pml4i = (addr >> 39) & 0x1FF;
    let pdpti = (addr >> 30) & 0x1FF;
    *pdpt.add(pdpti as usize) = pd | 0x3;
    let _ = pml4;
    let _ = pml4i;
    let pdi = ((addr >> 21) & 0x1FF) as usize;
    let mut k = 0usize;
    while k < 4 {
        *((pd as *mut u64).add(pdi + k)) = (addr & !0x1FFFFF) + (k as u64) * 0x200000 | 0x9B | (1u64 << 63); // NX: framebuffer non-executable
        k += 1;
    }
    if addr == 0 {
        return;
    }
    // mapping ke baad CR3 reload (TLB flush)
    let cr3: u64;
    core::arch::asm!("mov {}, cr3", out(reg) cr3);
    core::arch::asm!("mov cr3, {}", in(reg) cr3);
    serial_write("vbe: pdpt3=");
    serial_hex(*(0x2000 as *const u64).add(3));
    serial_write(" pde=");
    serial_hex(*((pd as *const u64).add(pdi)));
    serial_write("\r\n");
    serial_write("vbe: mapped, pd=");
    serial_hex(pd);
    serial_write(" pdi=");
    serial_hex(pdi as u64);
    serial_write("\r\n");
    fb_text_fb(24, 24, "Zikriyon Kernel 0.3.0 - ZIKOS", 0x00FFFFFF, 0x00C06700);
    fb_text_fb(24, 60, "VBE 1024x768x32 framebuffer OK", 0x00181818, 0x00F8E8DC);
    FB_ON = true;
    // 1024x768x32: top band cobalt, rest sky blue
    let p = addr as *mut u32;
    let _ = &p;
    let mut y = 0u32;
    while y < 768 {
        let mut x = 0u32;
        while x < 1024 {
            let c: u32 = if y < 40 { 0x00C06700 } else if y < 80 { 0x00F8E8DC } else { 0x00F5DDCB };
            *p.add((y * 1024 + x) as usize) = c;
            x += 1;
        }
        y += 1;
    }
}

/// ACPI RSDP search in low memory (0xE0000..0x100000, 16-byte aligned) -> physical address.
pub unsafe fn acpi_rsdp() -> u64 {
    let mut p = 0xE0000u64;
    while p < 0x100000 {
        let q = p as *const u8;
        if *q == b'R' && *q.add(1) == b'S' && *q.add(2) == b'D' && *q.add(3) == b' ' && *q.add(4) == b'P' && *q.add(5) == b'T' && *q.add(6) == b'R' && *q.add(7) == b' ' {
            return p;
        }
        p += 16;
    }
    0
}

/// RSDP -> RSDT -> FADT: PM1a control block port (ACPI shutdown ke liye).
pub unsafe fn acpi_pm1a() -> u16 {
    let rsdp = acpi_rsdp();
    if rsdp == 0 {
        return 0;
    }
    let r = rsdp as *const u8;
    let rsdt = *(r.add(16) as *const u32) as u64; // rsdt physical address
    if rsdt == 0 {
        return 0;
    }
    let t = rsdt as *const u8;
    let len = *(t.add(4) as *const u32) as usize;
    let mut i = 36usize;
    while i + 4 <= len && i < 1024 {
        let ent = *(t.add(i) as *const u32) as u64;
        if ent != 0 {
            let h = ent as *const u8;
            if *h == b'F' && *h.add(1) == b'A' && *h.add(2) == b'C' && *h.add(3) == b'P' {
                return *(h.add(64) as *const u32) as u16; // PM1a_CNT_BLK
            }
        }
        i += 4;
    }
    0
}

/// ACPI/QEMU power off (PIIX4 0x604, Bochs 0xB004) + fallback keyboard reset.
/// FADT reset register (ACPI 2.0+): GAS @116, ResetValue @128.
pub unsafe fn acpi_reset() -> bool {
    let rsdp = acpi_rsdp();
    if rsdp == 0 {
        return false;
    }
    let r = rsdp as *const u8;
    let rsdt = *(r.add(16) as *const u32) as u64;
    let t = rsdt as *const u8;
    let len = *(t.add(4) as *const u32) as usize;
    let mut i = 36usize;
    while i + 4 <= len && i < 1024 {
        let ent = *(t.add(i) as *const u32) as u64;
        if ent != 0 {
            let h = ent as *const u8;
            if *h == b'F' && *h.add(1) == b'A' && *h.add(2) == b'C' && *h.add(3) == b'P' {
                let addr = *(h.add(116 + 4) as *const u64);
                let val = *h.add(128);
                if addr != 0 && val != 0 {
                    core::arch::asm!("out dx, al", in("dx") addr as u16, in("al") val, options(nomem, nostack));
                    return true;
                }
                return false;
            }
        }
        i += 4;
    }
    false
}

pub unsafe fn reboot() -> ! {
    acpi_reset();
    core::arch::asm!("out dx, al", in("dx") 0x64u16, in("al") 0xFEu8, options(nomem, nostack));
    loop { core::arch::asm!("hlt") }
}

pub unsafe fn power_off() -> ! {
    // ACPI PM1a control block (RSDT/FADT se) — SLP_TYP=0 (S5) + SLP_EN
    let pm1a = acpi_pm1a();
    if pm1a != 0 {
        core::arch::asm!("out dx, ax", in("dx") pm1a, in("ax") 0x2000u16, options(nomem, nostack));
    }
    core::arch::asm!("out dx, ax", in("dx") 0x604u16, in("ax") 0x2000u16, options(nomem, nostack));
    core::arch::asm!("out dx, ax", in("dx") 0xB004u16, in("ax") 0x2000u16, options(nomem, nostack));
    core::arch::asm!("out dx, al", in("dx") 0x64u16, in("al") 0xFEu8, options(nomem, nostack));
    loop { core::arch::asm!("hlt") }
}

/// Framebuffer text: 8x16 glyphs (VGA font copied by stage2 to 0x5400).
pub unsafe fn fb_text_fb(x0: u32, y0: u32, s: &str, fg: u32, bg: u32) {
    let addr = *(0x4FF8 as *const u32) as u64;
    if addr == 0 {
        return;
    }
    let fb = addr as *mut u32;
    let font = 0x5400 as *const u8;
    let mut cx = x0;
    for &ch in s.as_bytes() {
        let mut row = 0u32;
        while row < 16 {
            let bits = *font.add(ch as usize * 16 + row as usize);
            let mut col = 0u32;
            while col < 8 {
                let on = (bits >> (7 - col)) & 1 != 0;
                let px = cx + col;
                let py = y0 + row;
                if px < 1024 && py < 768 {
                    *fb.add((py * 1024 + px) as usize) = if on { fg } else { bg };
                }
                col += 1;
            }
            row += 1;
        }
        cx += 8;
    }
}

/// Graphical panic screen: framebuffer ko dark red + band paint karo (exception pe).
pub unsafe fn fb_panic() {
    let addr = *(0x4FF8 as *const u32) as u64;
    if addr == 0 {
        return;
    }
    let p = addr as *mut u32;
    let mut y = 0u32;
    while y < 768 {
        let c: u32 = if y < 120 { 0x002020C0 } else { 0x00101060 };
        let mut x = 0u32;
        while x < 1024 {
            *p.add((y * 1024 + x) as usize) = c;
            x += 1;
        }
        y += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8 {
    let mut i = 0usize;
    while i < n {
        *dst.add(i) = c as u8;
        i += 1;
    }
    dst
}

#[no_mangle]
pub unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let mut i = 0usize;
    while i < n {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
    dst
}

#[no_mangle]
pub unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    let mut i = 0usize;
    while i < n {
        let x = *a.add(i);
        let y = *b.add(i);
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        i += 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    memcmp(a, b, n)
}

#[no_mangle]
pub extern "C" fn zikos_panic_stub() -> ! {
    unsafe { outb(COM1, b'P') }
    serial_write("Zikriyon Kernel PANIC (stub)\r\n");
    loop {
        unsafe { core::arch::asm!("hlt") }
    }
}

extern "C" fn thread_a() -> ! {
    unsafe { core::arch::asm!("sti") }
    loop {
        serial_write("A");
        let mut k = 0u64;
        while k < 2000000 {
            unsafe { core::arch::asm!("nop") }
            k += 1;
        }
        unsafe { core::arch::asm!("hlt") }
    }
}

extern "C" fn thread_b() -> ! {
    unsafe { core::arch::asm!("sti") }
    loop {
        serial_write("B");
        let mut k = 0u64;
        while k < 2000000 {
            unsafe { core::arch::asm!("nop") }
            k += 1;
        }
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
