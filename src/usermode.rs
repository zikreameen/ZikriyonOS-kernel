//! Zikriyon Kernel — K5: GDT (kernel+user+TSS), ring 3 entry, int 0x80 syscalls.
use core::arch::global_asm;
use crate::{serial_hex, serial_write};

#[repr(C, packed)]
struct Tss {
    _r: [u32; 1],
    rsp0: u64,
    rsp1: u64,
    rsp2: u64,
    _r2: u64,
    ist: [u64; 7],
    _r3: u64,
    _r4: u16,
    iomap: u16,
}

static mut TSS: Tss = Tss { _r: [0; 1], rsp0: 0, rsp1: 0, rsp2: 0, _r2: 0, ist: [0; 7], _r3: 0, _r4: 0, iomap: 0 };
static mut GDT: [u64; 7] = [0; 7];

global_asm!(r#"
.att_syntax prefix
.section .text
.global syscall_stub
syscall_stub:
    pushq $0
    pushq $0x80
    jmp isr_common

.global user_entry
user_entry:
    movq $1, %rax
    leaq user_msg(%rip), %rdi
    movq $18, %rsi
    int $0x80
    movq $2, %rax
    int $0x80
1:  jmp 1b

.section .rodata
user_msg:
    .ascii "hello from ring 3\n"
"#);

extern "C" {
    fn syscall_stub();
    fn user_entry();
}

pub unsafe fn init() {
    // GDT: null, kcode 0x08, kdata 0x10, udata 0x18, ucode 0x20, TSS 0x28
    let tss_base = core::ptr::addr_of!(TSS) as u64;
    let tss_limit = (core::mem::size_of::<Tss>() - 1) as u64;
    let g = core::ptr::addr_of_mut!(GDT) as *mut u64;
    *g = 0;
    *g.add(1) = 0x00AF9A000000FFFF; // kernel code
    *g.add(2) = 0x00CF92000000FFFF; // kernel data
    *g.add(3) = 0x00CFF2000000FFFF; // user data (DPL3)
    *g.add(4) = 0x00AFFA000000FFFF; // user code (DPL3)
    *g.add(5) = (tss_limit & 0xFFFF) | ((tss_base & 0xFFFFFF) << 16) | (0x89u64 << 40) | (((tss_base >> 24) & 0xFF) << 56);
    *g.add(6) = tss_base >> 32;

    #[repr(C, packed)]
    struct GdtPtr { limit: u16, base: u64 }
    let gp = GdtPtr { limit: (7 * 8 - 1) as u16, base: g as u64 };
    core::arch::asm!("lgdt [{}]", in(reg) &gp, options(readonly, nostack));
    // reload CS (far return), then data segs
    core::arch::asm!(
        "push 0x08",
        "lea {tmp}, [rip + 2f]",
        "push {tmp}",
        "retfq",
        "2:",
        "mov ax, 0x10",
        "mov ds, ax",
        "mov es, ax",
        "mov ss, ax",
        tmp = out(reg) _,
        options(nostack)
    );
    core::arch::asm!("ltr ax", in("ax") 0x28u16, options(nostack));

    // mark page-table entries user-accessible (PD at 0x3000, 512 x 2 MiB)
    // PML4 + PDPT entries bhi user-accessible hone chahiye
    *(0x1000 as *mut u64) |= 0x4;
    *(0x2000 as *mut u64) |= 0x4;
    // sirf user region (0x400000..0x800000) ko USER-accessible karo — kernel memory nahi
    let pd = 0x3000 as *mut u64;
    let mut i = 2usize;
    while i < 4 {
        *pd.add(i) |= 0x4; // USER (PD index 2..3 = 0x400000..0x7FFFFF)
        i += 1;
    }
    // IDT 0x80 -> syscall_stub, DPL3 interrupt gate
    crate::idt::set_gate(0x80, syscall_stub as u64, 0xEE);
}

pub unsafe fn enter_user_at(entry: u64) -> ! {
    let kstack = crate::alloc_page() + 4096;
    TSS.rsp0 = kstack;
    // user stack user region ke andar (0x600000..0x7FFFFF)
    let usp = 0x7FF000u64;
    core::arch::asm!(
        "push {ss}",
        "push {sp}",
        "push {fl}",
        "push {cs}",
        "push {ip}",
        "iretq",
        ss = in(reg) 0x1Bu64,
        sp = in(reg) usp,
        fl = in(reg) 0x202u64,
        cs = in(reg) 0x23u64,
        ip = in(reg) entry,
        options(noreturn)
    );
}

pub unsafe fn enter_user() -> ! {
    // TSS.rsp0: ring 3 -> ring 0 switch pe CPU yahi stack use karta hai
    let kstack = crate::alloc_page() + 4096;
    TSS.rsp0 = kstack;
    // user stack user region ke andar (0x600000..0x7FFFFF)
    let usp = 0x7FF000u64;
    let entry = user_entry as u64;
    let rflags: u64 = 0x202;
    core::arch::asm!(
        "push {ss}",
        "push {sp}",
        "push {fl}",
        "push {cs}",
        "push {ip}",
        "iretq",
        ss = in(reg) 0x1Bu64,
        sp = in(reg) usp,
        fl = in(reg) rflags,
        cs = in(reg) 0x23u64,
        ip = in(reg) entry,
        options(noreturn)
    );
}

static mut USER_BRK: u64 = 0x600000;

#[repr(C)]
struct Fd {
    used: bool,
    buf: *mut u8,
    size: u32,
    pos: u32,
}
static mut FDS: [Fd; 8] = [
    Fd { used: false, buf: core::ptr::null_mut(), size: 0, pos: 0 },
    Fd { used: false, buf: core::ptr::null_mut(), size: 0, pos: 0 },
    Fd { used: false, buf: core::ptr::null_mut(), size: 0, pos: 0 },
    Fd { used: false, buf: core::ptr::null_mut(), size: 0, pos: 0 },
    Fd { used: false, buf: core::ptr::null_mut(), size: 0, pos: 0 },
    Fd { used: false, buf: core::ptr::null_mut(), size: 0, pos: 0 },
    Fd { used: false, buf: core::ptr::null_mut(), size: 0, pos: 0 },
    Fd { used: false, buf: core::ptr::null_mut(), size: 0, pos: 0 },
];

unsafe fn do_open(name: &str) -> u64 {
    let mut i = 0usize;
    while i < 8 {
        if !FDS[i].used {
            let kb = crate::kmalloc(4096, 16) as *mut u8;
            if kb.is_null() {
                return u64::MAX;
            }
            crate::ata::set_channel(0x1F0, true);
            let fp = core::ptr::addr_of!(crate::fat32::FAT_INFO);
            let mut n = 0u32;
            if let Some(f) = &*fp {
                let sec = core::ptr::addr_of_mut!(crate::fat32::FAT_SEC) as *mut u8;
                n = crate::fat32::read_file_chain(f, sec, name, kb, 4096);
            }
            crate::ata::set_channel(0x1F0, false);
            if n == 0 {
                return u64::MAX;
            }
            FDS[i].used = true;
            FDS[i].buf = kb;
            FDS[i].size = n;
            FDS[i].pos = 0;
            return i as u64;
        }
        i += 1;
    }
    u64::MAX
}

/// User-space pointer validation (0x400000..0x80000000, len <= 64 KiB, overflow-safe).
fn valid_user_ptr(p: u64, len: u64) -> bool {
    p >= 0x400000 && p < 0x8000_0000 && len <= 0x10000 && p.checked_add(len).map_or(false, |e| e < 0x8000_0000)
}

#[no_mangle]
pub extern "C" fn syscall_dispatch(regs: *mut u64) {
    unsafe {
        let rax = *regs.add(14);
        // fast reject: valid syscall numbers 1..=9
        if rax == 0 || rax > 17 {
            serial_write("syscall: unknown ");
            serial_hex(rax);
            serial_write("\r\n");
            *regs.add(14) = u64::MAX;
            return;
        }
        if rax == 1 {
            // sys_write(buf, len) — user pointer validate karo (kernel memory leak se bachav)
            let p0 = *regs.add(9);
            let n0 = *regs.add(10);
            if !valid_user_ptr(p0, n0) {
                *regs.add(14) = 0;
                return;
            }
            // sys_write(buf, len)
            let p = *regs.add(9) as *const u8;   // rdi
            let n = *regs.add(10);                // rsi
            let mut i = 0usize;
            while i < n as usize && i < 200 {
                crate::serial_putc(*p.add(i));
                i += 1;
            }
        } else if rax == 6 {
            // sys_kbd_read() -> next char (0 = none)
            *regs.add(14) = crate::kbd::pop() as u64;
            return;
        } else if rax == 17 {
            // sys_rtc() -> seconds since midnight (CMOS RTC, BCD -> binary)
            unsafe fn cmos(reg: u8) -> u8 {
                core::arch::asm!("out dx, al", in("dx") 0x70u16, in("al") reg, options(nomem, nostack));
                let v: u8;
                core::arch::asm!("in al, dx", out("al") v, in("dx") 0x71u16, options(nomem, nostack));
                v
            }
            let bcd = |v: u8| -> u64 { ((v >> 4) * 10 + (v & 0xF)) as u64 };
            let s = bcd(cmos(0x00));
            let m = bcd(cmos(0x02));
            let h = bcd(cmos(0x04));
            *regs.add(14) = h * 3600 + m * 60 + s;
            return;
        } else if rax == 16 {
            // sys_close(fd)
            let fd = *regs.add(9) as usize;
            if fd < 8 && FDS[fd].used {
                FDS[fd].used = false;
                FDS[fd].size = 0;
                FDS[fd].pos = 0;
                *regs.add(14) = 0;
            } else {
                *regs.add(14) = u64::MAX;
            }
            return;
        } else if rax == 15 {
            // sys_sleep(ticks)
            crate::sched::sleep(*regs.add(9));
            return;
        } else if rax == 14 {
            // sys_gettid() -> current thread id
            *regs.add(14) = crate::sched::current_id();
            return;
        } else if rax == 13 {
            // sys_reboot()
            crate::reboot();
        } else if rax == 12 {
            // sys_threads() -> thread count
            *regs.add(14) = crate::sched::thread_count();
            return;
        } else if rax == 11 {
            // sys_yield() — scheduler ko mauka do
            crate::sched::schedule();
            return;
        } else if rax == 10 {
            // sys_getmem() -> free pages (4 KiB each)
            *regs.add(14) = crate::free_pages();
            return;
        } else if rax == 9 {
            // sys_getticks() -> timer ticks (100 Hz)
            *regs.add(14) = crate::idt::ticks();
            return;
        } else if rax == 8 {
            // sys_poweroff()
            crate::power_off();
        } else if rax == 7 {
            // sys_brk(inc) -> new heap pointer (user heap 0x600000+)
            let inc = *regs.add(9);
            if inc > 0x10000 || USER_BRK + inc > 0x7F0000 {
                *regs.add(14) = 0; // user heap user region se bahar nahi jayega
                return;
            }
            let old = USER_BRK;
            USER_BRK += inc;
            *regs.add(14) = old;
            return;
        } else if rax == 4 {
            // sys_open(name_ptr, name_len) -> fd
            let np = *regs.add(9) as *const u8;
            let nl = *regs.add(10) as usize;
            let mut nm = [0u8; 16];
            let mut i = 0usize;
            while i < nl && i < 15 {
                nm[i] = *np.add(i);
                i += 1;
            }
            let fd = do_open(core::str::from_utf8_unchecked(&nm[..i]));
            *regs.add(14) = fd;
            return;
        } else if rax == 5 {
            // sys_read(fd, buf, len) -> bytes
            let fd = *regs.add(9) as usize;
            let bp = *regs.add(10) as *mut u8;
            let len = *regs.add(11) as u32;
            let mut n = 0u64;
            if fd < 8 && FDS[fd].used {
                let f = &mut FDS[fd];
                let mut k = 0u32;
                while k < len && f.pos < f.size {
                    *bp.add(k as usize) = *f.buf.add(f.pos as usize);
                    f.pos += 1;
                    k += 1;
                }
                n = k as u64;
            }
            *regs.add(14) = n;
            return;
        } else if rax == 3 {
            // sys_read(name_ptr, name_len, buf, max) -> bytes
            let np = *regs.add(9);
            let nl = *regs.add(10);
            let bp = *regs.add(11);
            let max = *regs.add(5);
            if !valid_user_ptr(np, nl) || !valid_user_ptr(bp, max) {
                *regs.add(14) = 0;
                return;
            }
            let np = np as *const u8;
            let nl = nl as usize;
            let bp = bp as *mut u8;
            let max = max as usize;
            let mut nm = [0u8; 16];
            let mut i = 0usize;
            while i < nl && i < 15 {
                nm[i] = *np.add(i);
                i += 1;
            }
            let name = core::str::from_utf8_unchecked(&nm[..i]);
            let mut n = 0u32;
            // FAT disk primary slave pe hai — syscall ke waqt channel select karo
            crate::ata::set_channel(0x1F0, true);
            let fp = core::ptr::addr_of!(crate::fat32::FAT_INFO);
            if let Some(f) = &*fp {
                let sec = core::ptr::addr_of_mut!(crate::fat32::FAT_SEC) as *mut u8;
                n = crate::fat32::read_file_chain(f, sec, name, bp, max);
            }
            crate::ata::set_channel(0x1F0, false);
            *regs.add(14) = n as u64; // return value -> rax
            return;
        } else if rax == 2 {
            serial_write("\r\nK5: sys_exit from ring 3 ok\r\n");
            core::arch::asm!("sti");
            loop { core::arch::asm!("hlt") }
        } else {
            // unknown syscall -> -1 (ENOSYS), userland ko safe error
            serial_write("syscall: unknown ");
            serial_hex(rax);
            serial_write("\r\n");
            *regs.add(14) = u64::MAX;
        }
        let _ = serial_hex;
    }
}
