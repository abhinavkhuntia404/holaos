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

    // FR-1006: Persist crash diagnostic log to /logs/PANIC.LOG when VFS is available
    let log_msg = alloc::format!("KERNEL PANIC: {}\n", info.message());
    let _ = crate::fs::vfs_write_all("/logs/PANIC.LOG", log_msg.as_bytes());

    serial_println!("[SYSTEM HALTED] Execution suspended safely.");

    loop {
        unsafe {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}

