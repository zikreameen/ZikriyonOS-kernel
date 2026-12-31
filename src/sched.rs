//! Zikriyon Kernel — K4: kernel threads + round-robin scheduler (timer preemption).
use core::arch::global_asm;
use crate::{alloc_page, serial_hex, serial_write};

global_asm!(r#"
.att_syntax prefix
.section .text
.global ctx_switch
ctx_switch:
    pushq %rbx
    pushq %rbp
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    movq %rsp, (%rdi)
    movq %rsi, %rsp
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbp
    popq %rbx
    ret
"#);

extern "C" {
    fn ctx_switch(prev_rsp: *mut u64, next_rsp: u64);
}

#[repr(C)]
pub struct Thread {
    pub rsp: u64,
    pub id: u64,
    pub state: u8, // 0 ready, 1 running
    pub prio: u8,  // 0 = low, 1 = normal (higher = zyada turns)
    pub wake: u64, // 0 = ready; >0 = sleeping until this tick
}

const MAX_THREADS: usize = 4;
static mut THREADS: [Thread; MAX_THREADS] = [
    Thread { rsp: 0, id: 0, state: 1, prio: 1, wake: 0 },
    Thread { rsp: 0, id: 0, state: 0, prio: 1, wake: 0 },
    Thread { rsp: 0, id: 0, state: 0, prio: 1, wake: 0 },
    Thread { rsp: 0, id: 0, state: 0, prio: 1, wake: 0 },
];
static mut NUM: usize = 1;
static mut CURRENT: usize = 0;

pub unsafe fn spawn(entry: u64, id: u64) -> usize {
    if NUM >= MAX_THREADS {
        return usize::MAX;
    }
    let stack = alloc_page();
    if stack == 0 {
        return usize::MAX;
    }
    let top = stack + 4096;
    let sp = top - 56;
    let p = sp as *mut u64;
    let mut i = 0usize;
    while i < 6 {
        *p.add(i) = 0;
        i += 1;
    }
    *p.add(6) = entry; // return address -> thread entry
    THREADS[NUM].rsp = sp;
    THREADS[NUM].id = id;
    THREADS[NUM].state = 0;
    THREADS[NUM].prio = 1;
    THREADS[NUM].wake = 0;
    let idx = NUM;
    NUM += 1;
    idx
}

pub unsafe fn schedule() {
    let n = NUM;
    if n < 2 {
        return;
    }
    // priority: sabse zyada prio wala ready thread chuno (round-robin same prio me)
    let mut next = CURRENT;
    let mut best: u8 = 0;
    let mut i = 1usize;
    while i <= n {
        let cand = (CURRENT + i) % n;
        if THREADS[cand].state == 2 {
            i += 1;
            continue; // dead thread
        }
        if THREADS[cand].wake > crate::idt::ticks() {
            i += 1;
            continue; // sleeping
        }
        if THREADS[cand].prio > best {
            best = THREADS[cand].prio;
            next = cand;
        }
        i += 1;
    }
    if next == CURRENT {
        return;
    }
    let prev = CURRENT;
    THREADS[prev].state = 0;
    THREADS[next].state = 1;
    CURRENT = next;
    let prev_ptr = core::ptr::addr_of_mut!(THREADS[prev].rsp);
    let next_rsp = THREADS[next].rsp;
    ctx_switch(prev_ptr, next_rsp);
}

pub fn thread_count() -> u64 {
    unsafe { NUM as u64 }
}

pub fn current_id() -> u64 {
    unsafe { THREADS[CURRENT].id }
}

/// Timer hook (called from the IRQ0 handler): preempt every 10 ticks.
pub unsafe fn on_tick(ticks: u64) {
    if ticks % 10 == 0 {
        schedule();
    }
}

/// Current thread ko dead mark karke scheduler ko doosra thread do (user fault ke baad).
pub unsafe fn kill_current() {
    THREADS[CURRENT].state = 2;
    let n = NUM;
    let mut next = usize::MAX;
    let mut i = 1usize;
    while i <= n {
        let c = (CURRENT + i) % n;
        if THREADS[c].state != 2 {
            next = c;
            break;
        }
        i += 1;
    }
    if next == usize::MAX {
        // koi zinda thread nahi — idle
        loop { core::arch::asm!("sti; hlt") }
    }
    let prev = CURRENT;
    THREADS[next].state = 1;
    CURRENT = next;
    ctx_switch(core::ptr::addr_of_mut!(THREADS[prev].rsp), THREADS[next].rsp);
    loop { core::arch::asm!("hlt") }
}

/// Current thread ko `n` ticks ke liye sulao.
pub unsafe fn sleep(n: u64) {
    let now = crate::idt::ticks();
    THREADS[CURRENT].wake = now + n;
    schedule();
    THREADS[CURRENT].wake = 0;
}
