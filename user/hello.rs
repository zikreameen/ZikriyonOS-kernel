#![no_std]
#![no_main]

static mut BUF: [u8; 256] = [0; 256];

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let name = b"HELLO.TXT";
    let mut n: u64;
    unsafe {
        let p = core::ptr::addr_of_mut!(BUF) as *mut u8;
        core::arch::asm!(
            "int 0x80",
            in("rax") 3u64, in("rdi") name.as_ptr() as u64, in("rsi") name.len() as u64,
            in("rdx") p as u64, in("r10") 256u64, lateout("rax") n,
        );
    }
    let msg = b"userland: HELLO.TXT = ";
    unsafe {
        core::arch::asm!("int 0x80", in("rax") 1u64, in("rdi") msg.as_ptr() as u64, in("rsi") msg.len() as u64);
        let p = core::ptr::addr_of!(BUF) as *const u8;
        core::arch::asm!("int 0x80", in("rax") 1u64, in("rdi") p as u64, in("rsi") n);
        core::arch::asm!("int 0x80", in("rax") 2u64);
    }
    loop {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
