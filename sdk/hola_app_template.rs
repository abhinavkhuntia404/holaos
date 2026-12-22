//! HOLA OS 4.0 SDK — Minimal Native Ring 3 Application Template
#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

const SYS_EXIT: u64 = 1;
const SYS_WRITE: u64 = 2;

#[inline(always)]
unsafe fn syscall3(nr: u64, a1: u64, a2: u64, a3: u64) -> i64 {
    let ret: i64;
    asm!(
        "syscall",
        in("rax") nr,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        lateout("rax") ret,
        out("rcx") _,
        out("r11") _,
    );
    ret
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let msg = b"[HOLA-SDK-APP] Hello from external Ring 3 ELF64 application!\n";
    unsafe {
        syscall3(SYS_WRITE, 1, msg.as_ptr() as u64, msg.len() as u64);
        syscall3(SYS_EXIT, 0, 0, 0);
    }
    loop {}
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    unsafe { syscall3(SYS_EXIT, 1, 0, 0); }
    loop {}
}
