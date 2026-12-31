//! Zikriyon Kernel — K3: IDT, exceptions, PIC + PIT timer.
use core::arch::global_asm;
use crate::{serial_hex, serial_write};

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    off_lo: u16,
    sel: u16,
    ist: u8,
    attr: u8,
    off_mid: u16,
    off_hi: u32,
    zero: u32,
}

#[repr(C, align(16))]
struct Idt([IdtEntry; 256]);

#[repr(C, packed)]
struct DescrPtr {
    limit: u16,
    base: u64,
}

static mut IDT: Idt = Idt([IdtEntry { off_lo: 0, sel: 0, ist: 0, attr: 0, off_mid: 0, off_hi: 0, zero: 0 }; 256]);
static mut TICKS: u64 = 0;

global_asm!(r#"
.att_syntax prefix
.section .text.entry, "ax"
.global _entry
_entry:
    call kmain
1:  hlt
    jmp 1b

.section .text
.macro ISR n
.global isr_\n
isr_\n:
    .if (\n != 8 && \n != 10 && \n != 11 && \n != 12 && \n != 13 && \n != 14 && \n != 17 && \n != 21)
    pushq $0
    .endif
    pushq $\n
    jmp isr_common
.endm
ISR 0
ISR 1
ISR 2
ISR 3
ISR 4
ISR 5
ISR 6
ISR 7
ISR 8
ISR 9
ISR 10
ISR 11
ISR 12
ISR 13
ISR 14
ISR 15
ISR 16
ISR 17
ISR 18
ISR 19
ISR 20
ISR 21
ISR 22
ISR 23
ISR 24
ISR 25
ISR 26
ISR 27
ISR 28
ISR 29
ISR 30
ISR 31
ISR 32
ISR 33
ISR 34
ISR 35
ISR 36
ISR 37
ISR 38
ISR 39
ISR 40
ISR 41
ISR 42
ISR 43
ISR 44
ISR 45
ISR 46
ISR 47

isr_common:
    pushq %rax
    pushq %rbx
    pushq %rcx
    pushq %rdx
    pushq %rsi
    pushq %rdi
    pushq %rbp
    pushq %r8
    pushq %r9
    pushq %r10
    pushq %r11
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    movq %rsp, %rdi
    call isr_dispatch
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %r11
    popq %r10
    popq %r9
    popq %r8
    popq %rbp
    popq %rdi
    popq %rsi
    popq %rdx
    popq %rcx
    popq %rbx
    popq %rax
    addq $16, %rsp
    iretq

.section .rodata
.global isr_table
isr_table:
.quad isr_0, isr_1, isr_2, isr_3, isr_4, isr_5, isr_6, isr_7
.quad isr_8, isr_9, isr_10, isr_11, isr_12, isr_13, isr_14, isr_15
.quad isr_16, isr_17, isr_18, isr_19, isr_20, isr_21, isr_22, isr_23
.quad isr_24, isr_25, isr_26, isr_27, isr_28, isr_29, isr_30, isr_31
.quad isr_32, isr_33, isr_34, isr_35, isr_36, isr_37, isr_38, isr_39
.quad isr_40, isr_41, isr_42, isr_43, isr_44, isr_45, isr_46, isr_47
"#);

extern "C" {
    static isr_table: [u64; 48];
}

unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags));
}
unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    core::arch::asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    v
}
unsafe fn io_wait() { outb(0x80, 0); }

pub unsafe fn init() {
    // IDT entries 0..47 -> isr stubs (sel 0x08, attr 0x8E = interrupt gate)
    let tbl = core::ptr::addr_of!(isr_table) as *const u64;
    let mut i = 0usize;
    while i < 48 {
        let addr = *tbl.add(i);
        let e = &mut IDT.0[i];
        e.off_lo = (addr & 0xFFFF) as u16;
        e.sel = 0x08;
        e.ist = 0;
        e.attr = 0x8E;
        e.off_mid = ((addr >> 16) & 0xFFFF) as u16;
        e.off_hi = ((addr >> 32) & 0xFFFF_FFFF) as u32;
        e.zero = 0;
        i += 1;
    }
    let idt_ptr = DescrPtr { limit: (core::mem::size_of::<Idt>() - 1) as u16, base: core::ptr::addr_of!(IDT) as u64 };
    core::arch::asm!("lidt [{}]", in(reg) &idt_ptr, options(readonly, nostack));

    // PIC 8259 remap: master -> 32..39, slave -> 40..47
    outb(0x20, 0x11); io_wait();
    outb(0xA0, 0x11); io_wait();
    outb(0x21, 0x20); io_wait();
    outb(0xA1, 0x28); io_wait();
    outb(0x21, 0x04); io_wait();
    outb(0xA1, 0x02); io_wait();
    outb(0x21, 0x01); io_wait();
    outb(0xA1, 0x01); io_wait();
    // mask all except IRQ0 (timer)
    outb(0x21, 0xFE);
    outb(0xA1, 0xFF);

    // PIT channel 0, mode 2, 100 Hz (1193182 / 100 = 11932)
    let div: u16 = 11932;
    outb(0x43, 0x34);
    outb(0x40, (div & 0xFF) as u8);
    outb(0x40, (div >> 8) as u8);
}

#[no_mangle]
pub extern "C" fn isr_dispatch(regs: *mut u64) {
    unsafe {
        let vector = *regs.add(15);
        if vector < 32 {
            crate::fb_disable();
            serial_write("\r\n!! EXCEPTION ");
            serial_hex(vector);
            serial_write(" err=");
            serial_hex(*regs.add(16));
            serial_write(" rip=");
            serial_hex(*regs.add(17));
            serial_write("\r\n");
            if vector == 14 {
                let cr2: u64;
                core::arch::asm!("mov {}, cr2", out(reg) cr2);
                serial_write("page fault addr=");
                serial_hex(cr2);
                serial_write("\r\n");
                let pdpt3 = *(0x2000 as *const u64).add(3);
                serial_write("pdpt3=");
                serial_hex(pdpt3);
                let pdv = (pdpt3 & !0xFFF) as *const u64;
                serial_write(" pde488=");
                serial_hex(*pdv.add(488));
                serial_write(" pde489=");
                serial_hex(*pdv.add(489));
                serial_write("\r\n");
            }
            // user-mode fault (CS.RPL == 3) -> sirf wo thread band, kernel zinda rahe
            let cs = *regs.add(18);
            if cs & 3 == 3 {
                serial_write("user fault -> thread killed, kernel alive\r\n");
                core::arch::asm!("sti");
                loop { core::arch::asm!("hlt") }
            }
            serial_write("Zikriyon Kernel PANIC\r\n");
            crate::fb_panic();
            loop { core::arch::asm!("hlt") }
        }
        if vector == 32 {
            TICKS += 1;
            outb(0x20, 0x20);
            if TICKS % 50 == 0 {
                serial_write("tick ");
                serial_hex(TICKS);
                serial_write("\r\n");
            }
            crate::sched::on_tick(TICKS);
            return;
        }
        if vector == 44 {
            crate::mouse::on_irq();
            outb(0xA0, 0x20);
            outb(0x20, 0x20);
            return;
        }
        if vector == 33 {
            crate::kbd::on_irq();
            outb(0x20, 0x20);
            return;
        }
        if vector == 0x80 {
            crate::usermode::syscall_dispatch(regs);
            return;
        }
        if vector >= 32 && vector < 48 {
            if vector >= 40 { outb(0xA0, 0x20); }
            outb(0x20, 0x20);
        }
    }
}

/// Set an IDT gate (used for the int 0x80 syscall gate, DPL 3).
pub unsafe fn set_gate(vec: usize, addr: u64, attr: u8) {
    let e = &mut IDT.0[vec];
    e.off_lo = (addr & 0xFFFF) as u16;
    e.sel = 0x08;
    e.ist = 0;
    e.attr = attr;
    e.off_mid = ((addr >> 16) & 0xFFFF) as u16;
    e.off_hi = ((addr >> 32) & 0xFFFF_FFFF) as u32;
    e.zero = 0;
}

pub fn ticks() -> u64 {
    unsafe { TICKS }
}
