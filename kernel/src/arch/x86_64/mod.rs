pub mod bga;
pub mod gdt;
pub mod idt;
pub mod interrupts;
pub mod io;
pub mod pci;
pub mod serial;
pub mod speaker;
pub mod syscall;
pub mod vga;

core::arch::global_asm!(include_str!("boot.s"));
core::arch::global_asm!(include_str!("asm/routines.s"));
core::arch::global_asm!(include_str!("asm/interrupts.s"));

extern "C" {
    pub fn asm_read_tsc() -> u64;
    pub fn asm_read_cr2() -> u64;
    pub fn asm_read_cr3() -> u64;
    pub fn asm_get_cpu_vendor(buf: *mut u8);
    pub fn asm_get_cpu_features() -> u64;
}

/// Retrieve the 12-character CPU vendor string via CPUID (Assembly routine)
pub fn get_cpu_vendor() -> [u8; 13] {
    let mut buf = [0u8; 13];
    unsafe {
        asm_get_cpu_vendor(buf.as_mut_ptr());
    }
    buf
}

/// Verify execution of assembly routines
pub fn verify_assembly_routines() {
    crate::serial_println!("-------------------------------------------------------");
    crate::serial_println!("[ASM-INTEROP] Testing x86_64 Assembly Subsystem...");

    let vendor_bytes = get_cpu_vendor();
    let vendor_str = core::str::from_utf8(&vendor_bytes[0..12]).unwrap_or("Unknown");
    crate::serial_println!("[ASM-INTEROP] CPU Vendor String via CPUID: \"{}\"", vendor_str);

    let tsc1 = unsafe { asm_read_tsc() };
    let cr3 = unsafe { asm_read_cr3() };
    let cr2 = unsafe { asm_read_cr2() };
    let features = unsafe { asm_get_cpu_features() };
    let tsc2 = unsafe { asm_read_tsc() };

    crate::serial_println!("[ASM-INTEROP] Assembly RDTSC T1: {}", tsc1);
    crate::serial_println!("[ASM-INTEROP] Assembly RDTSC T2: {} (delta: {} cycles)", tsc2, tsc2.wrapping_sub(tsc1));
    crate::serial_println!("[ASM-INTEROP] Active Page Table Base (CR3): 0x{:016X}", cr3);
    crate::serial_println!("[ASM-INTEROP] Page Fault Linear Address (CR2): 0x{:016X}", cr2);
    crate::serial_println!("[ASM-INTEROP] CPU Feature Flags (EDX): 0x{:016X}", features);
    crate::serial_println!("-------------------------------------------------------");
}
