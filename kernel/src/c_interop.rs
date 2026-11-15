use core::ffi::{c_char, c_int};
use crate::{serial_print, serial_println};

/// Rust callback function exposed to C, matching the compiler's ABI
#[no_mangle]
pub extern "win64" fn rust_serial_print_from_c(s: *const c_char) {
    if s.is_null() {
        return;
    }
    unsafe {
        let mut ptr = s;
        while *ptr != 0 {
            serial_print!("{}", *ptr as u8 as char);
            ptr = ptr.add(1);
        }
    }
}

extern "win64" {
    pub fn c_hola_get_version() -> u32;
    pub fn c_hola_compute_checksum(data: *const u8, len: usize) -> u32;
    pub fn c_hola_run_diagnostics(print_fn: extern "win64" fn(*const c_char)) -> c_int;
}

/// Safe wrapper to verify bidirectional Rust <-> C FFI
pub fn verify_c_interop() {
    serial_println!("-------------------------------------------------------");
    serial_println!("[C-INTEROP] Initializing C Language Subsystem...");

    let version = unsafe { c_hola_get_version() };
    let major = (version >> 16) & 0xFF;
    let minor = (version >> 8) & 0xFF;
    let patch = version & 0xFF;
    serial_println!(
        "[C-INTEROP] C Subsystem Version reported via FFI: {}.{}.{}",
        major, minor, patch
    );

    let test_payload = b"HOLA OS RUST-TO-C VERIFICATION BUFFER";
    let cksum = unsafe { c_hola_compute_checksum(test_payload.as_ptr(), test_payload.len()) };
    serial_println!("[C-INTEROP] Rust passed {} bytes to C", test_payload.len());
    serial_println!("[C-INTEROP] C computed Adler-32 Checksum: 0x{:08X}", cksum);

    serial_println!("[C-INTEROP] Invoking C diagnostic procedure with Rust callback...");
    let result = unsafe { c_hola_run_diagnostics(rust_serial_print_from_c) };
    serial_println!("[C-INTEROP] C Diagnostics exit status: {}", result);
    serial_println!("-------------------------------------------------------");
}
