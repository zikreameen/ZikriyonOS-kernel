#![no_std]
#![no_main]

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let msg = b"hello from zikriyon userland!\n";
    unsafe {
        core::arch::asm!(
            "int 0x80",
            in("rax") 1u64,          // sys_write
            in("rdi") msg.as_ptr() as u64,
            in("rsi") msg.len() as u64,
        );
        core::arch::asm!("int 0x80", in("rax") 2u64); // sys_exit
    }
    loop {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
