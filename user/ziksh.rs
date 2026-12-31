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
        wr(b"zik-sh: echo <text>, help, clear\n");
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
