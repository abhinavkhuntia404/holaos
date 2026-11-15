use core::arch::asm;

pub const IA32_EFER: u32 = 0xC000_0080;
pub const IA32_STAR: u32 = 0xC000_0081;
pub const IA32_LSTAR: u32 = 0xC000_0082;
pub const IA32_FMASK: u32 = 0xC000_0084;

/// Read a 64-bit Model-Specific Register (MSR)
pub unsafe fn rdmsr(msr: u32) -> u64 {
    let low: u32;
    let high: u32;
    asm!(
        "rdmsr",
        in("ecx") msr,
        out("eax") low,
        out("edx") high,
        options(nomem, nostack, preserves_flags)
    );
    ((high as u64) << 32) | (low as u64)
}

/// Write a 64-bit Model-Specific Register (MSR)
pub unsafe fn wrmsr(msr: u32, value: u64) {
    let low = value as u32;
    let high = (value >> 32) as u32;
    asm!(
        "wrmsr",
        in("ecx") msr,
        in("eax") low,
        in("edx") high,
        options(nomem, nostack, preserves_flags)
    );
}

/// Architectural syscall dispatcher stub (invoked on fast syscall)
#[no_mangle]
pub extern "C" fn sys_dispatch(syscall_nr: u64, arg1: u64, _arg2: u64) -> u64 {
    match syscall_nr {
        1 => {
            // Syscall 1: SYS_WRITE (arg1 = buffer ptr, arg2 = len)
            crate::serial_println!("[SYSCALL] sys_write called from Ring 3 (code: 1, arg: 0x{:X})", arg1);
            0
        }
        2 => {
            // Syscall 2: SYS_YIELD
            crate::serial_println!("[SYSCALL] sys_yield called from Ring 3");
            0
        }
        _ => {
            crate::serial_println!("[SYSCALL] Unknown syscall: {}", syscall_nr);
            u64::MAX
        }
    }
}

/// Initialize x86_64 fast system call (syscall/sysret) MSR infrastructure
pub fn init_syscall_architecture() {
    unsafe {
        // 1. Enable SCE (System Call Extension) bit in IA32_EFER (Bit 0)
        let efer = rdmsr(IA32_EFER);
        wrmsr(IA32_EFER, efer | 1);

        // 2. Configure IA32_STAR:
        // Bits 47:32 = Kernel CS (0x08)
        // Bits 63:48 = User CS/SS base (0x1B / 0x23)
        let star: u64 = (0x0013_0008u64) << 32;
        wrmsr(IA32_STAR, star);

        // 3. Configure IA32_LSTAR: Target RIP for 64-bit syscall entry
        wrmsr(IA32_LSTAR, sys_dispatch as *const () as u64);

        // 4. Configure IA32_FMASK: Mask IF (Interrupt Flag, 0x200) during syscall entry
        wrmsr(IA32_FMASK, 0x0200);

        // Verify configuration
        let updated_efer = rdmsr(IA32_EFER);
        crate::serial_println!("[USER-MODE] Fast Syscall (SCE) enabled in EFER: 0x{:016X}", updated_efer);
        crate::serial_println!("[USER-MODE] Syscall MSRs configured (STAR: 0x{:016X}, LSTAR: 0x{:016X}, FMASK: 0x200).", star, sys_dispatch as *const () as u64);
    }
}
