#![no_std]
#![no_main]

static mut LINE: [u8; 128] = [0; 128];
static mut LLEN: usize = 0;

fn wr(s: &[u8]) {
    unsafe { core::arch::asm!("int 0x80", in("rax") 1u64, in("rdi") s.as_ptr() as u64, in("rsi") s.len() as u64) }
}
fn kbd() -> u8 {
    let c: u64;
    unsafe { core::arch::asm!("int 0x80", in("rax") 6u64, lateout("rax") c) }
    c as u8
}

fn run_line() {
    let n = unsafe { LLEN };
    if n == 0 {
        return;
    }
    let line = unsafe { core::slice::from_raw_parts(core::ptr::addr_of!(LINE) as *const u8, n) };
    if line.len() >= 4 && &line[..4] == b"echo" {
        wr(&line[5.min(line.len())..]);
        wr(b"\n");
    } else if line == b"help" {
        wr(b"zik-sh: echo <text>, help, ticks, poweroff, clear\n");
    } else if line == b"ticks" {
        let t: u64;
        unsafe { core::arch::asm!("int 0x80", in("rax") 9u64, lateout("rax") t) }
        let mut b = [0u8; 20];
        let mut n = t;
        let mut i = 0usize;
        if n == 0 { b[0] = b'0'; i = 1; }
        while n > 0 { b[i] = b'0' + (n % 10) as u8; n /= 10; i += 1; }
        wr(b"ticks: ");
        let mut k = i;
        while k > 0 { k -= 1; wr(&[b[k]]); }
        wr(b"\n");
    } else if line == b"poweroff" {
        wr(b"powering off...\n");
        unsafe { core::arch::asm!("int 0x80", in("rax") 8u64) }
    } else if line == b"clear" {
        wr(b"\x1b[2J\x1b[H");
    } else {
        wr(b"zik-sh: unknown command: ");
        wr(line);
        wr(b"\n");
    }
    unsafe { LLEN = 0 }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    wr(b"\nzik-sh 0.1 (Zikriyon Kernel userland)\n");
    loop {
        wr(b"zik-sh> ");
        unsafe { LLEN = 0 }
        loop {
            let c = kbd();
            if c == 0 {
                unsafe { core::arch::asm!("pause") }
                continue;
            }
            if c == b'\n' {
                wr(b"\n");
                run_line();
                break;
            }
            if c == 8 {
                let n = unsafe { LLEN };
                if n > 0 {
                    unsafe { LLEN -= 1 }
                    wr(b"\x08 \x08");
                }
                continue;
            }
            let n = unsafe { LLEN };
            if n < 120 {
                unsafe {
                    *(core::ptr::addr_of_mut!(LINE) as *mut u8).add(n) = c;
                    LLEN = n + 1;
                }
                wr(&[c]);
            }
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
