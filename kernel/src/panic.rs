use core::panic::PanicInfo;
use crate::serial_println;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    serial_println!("\n==================== KERNEL PANIC ====================");
    if let Some(location) = info.location() {
        serial_println!(
            "[PANIC LOCATION] {}:{}:{}",
            location.file(),
            location.line(),
            location.column()
        );
    } else {
        serial_println!("[PANIC LOCATION] Unknown");
    }

    serial_println!("[PANIC REASON] {}", info.message());
    serial_println!("=======================================================");
    serial_println!("[SYSTEM HALTED] Execution suspended safely.");

    loop {
        unsafe {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}

