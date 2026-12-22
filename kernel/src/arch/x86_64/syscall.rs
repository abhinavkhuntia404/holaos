//! HOLA OS System Call Interface (ABI)
//! Fast x86-64 syscall/sysret handler with pointer boundary validation,
//! error codes, and userland dispatch.

#![allow(dead_code)]

use core::arch::asm;
use crate::memory::vmm::{USER_SPACE_START, USER_SPACE_END};

pub const IA32_EFER: u32 = 0xC000_0080;
pub const IA32_STAR: u32 = 0xC000_0081;
pub const IA32_LSTAR: u32 = 0xC000_0082;
pub const IA32_FMASK: u32 = 0xC000_0084;

// HOLA System Call ABI Numbers
pub const SYS_EXIT: u64   = 1;
pub const SYS_WRITE: u64  = 2;
pub const SYS_READ: u64   = 3;
pub const SYS_YIELD: u64  = 4;
pub const SYS_GETPID: u64 = 5;
pub const SYS_SLEEP: u64  = 6;
pub const SYS_MMAP: u64   = 7;
pub const SYS_MUNMAP: u64 = 8;
pub const SYS_OPEN: u64   = 9;
pub const SYS_CLOSE: u64  = 10;
pub const SYS_WAIT: u64   = 11;

// Standard Error Codes
pub const ESUCCESS: i64 = 0;
pub const EPERM: i64    = -1;
pub const ENOENT: i64   = -2;
pub const ESRCH: i64    = -3;
pub const EINTR: i64    = -4;
pub const EIO: i64      = -5;
pub const EBADF: i64    = -9;
pub const ENOMEM: i64   = -12;
pub const EFAULT: i64   = -14;
pub const EINVAL: i64   = -22;
pub const ENOSYS: i64   = -38;

extern "C" {
    fn syscall_entry();
}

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

/// Validate that a user-supplied pointer and buffer range resides strictly within user address space
pub fn validate_user_pointer(ptr: *const u8, len: usize) -> bool {
    let addr = ptr as u64;
    if addr < USER_SPACE_START || addr.checked_add(len as u64).unwrap_or(u64::MAX) > USER_SPACE_END {
        return false;
    }
    true
}

/// Primary system call dispatcher invoked via fast x86-64 syscall instruction
#[no_mangle]
pub extern "C" fn rust_syscall_handler(
    syscall_nr: u64,
    arg1: u64,
    arg2: u64,
    arg3: u64,
    _arg4: u64,
) -> i64 {
    match syscall_nr {
        SYS_EXIT => {
            let code = arg1 as i32;
            let cur_pid = crate::task::SCHEDULER.lock().current_pid();
            crate::serial_println!("[SYSCALL:SYS_EXIT] Process PID {} exited with code {}", cur_pid, code);
            crate::task::SCHEDULER.lock().kill_process(cur_pid);
            if cur_pid != 1 {
                loop {
                    unsafe { core::arch::asm!("sti; hlt", options(nomem, nostack)); }
                }
            }
            ESUCCESS
        }
        SYS_WRITE => {
            let fd = arg1;
            let ptr = arg2 as *const u8;
            let len = arg3 as usize;

            if !validate_user_pointer(ptr, len) {
                crate::serial_println!("[SECURITY] SYS_WRITE pointer 0x{:016X} violates user space boundary!", arg2);
                return EFAULT;
            }

            if fd == 1 || fd == 2 {
                let slice = unsafe { core::slice::from_raw_parts(ptr, len) };
                if let Ok(text) = core::str::from_utf8(slice) {
                    crate::serial_print!("{}", text);
                }
                return len as i64;
            } else if fd >= 3 {
                if !crate::security::has_capability(crate::security::CAP_FS_WRITE) {
                    return EPERM;
                }
                let slice = unsafe { core::slice::from_raw_parts(ptr, len) };
                match crate::fs::vfs_write(fd as u32, slice) {
                    Ok(written) => return written as i64,
                    Err(_) => return EBADF,
                }
            }
            EBADF
        }
        SYS_READ => {
            let fd = arg1;
            let ptr = arg2 as *mut u8;
            let len = arg3 as usize;

            if !validate_user_pointer(ptr as *const u8, len) {
                return EFAULT;
            }

            if fd == 0 {
                let mut bytes_read = 0;
                while bytes_read < len {
                    if let Some(ch) = crate::keyboard::pop_char() {
                        unsafe { *ptr.add(bytes_read) = ch as u8; }
                        bytes_read += 1;
                    } else {
                        break;
                    }
                }
                return bytes_read as i64;
            } else if fd >= 3 {
                if !crate::security::has_capability(crate::security::CAP_FS_READ) {
                    return EPERM;
                }
                let slice = unsafe { core::slice::from_raw_parts_mut(ptr, len) };
                match crate::fs::vfs_read(fd as u32, slice) {
                    Ok(read) => return read as i64,
                    Err(_) => return EBADF,
                }
            }
            EBADF
        }
        SYS_YIELD => {
            ESUCCESS
        }
        SYS_GETPID => {
            let pid = crate::task::SCHEDULER.lock().current_pid();
            pid as i64
        }
        SYS_SLEEP => {
            ESUCCESS
        }
        SYS_MMAP => {
            let vaddr = arg1;
            let len = arg2 as usize;
            if vaddr < USER_SPACE_START || vaddr.checked_add(len as u64).unwrap_or(u64::MAX) > USER_SPACE_END {
                return EFAULT;
            }
            if let Some(frame) = crate::memory::PMM.lock().allocate_frame() {
                let space = crate::memory::vmm::AddressSpace::current();
                if space.map_page(vaddr, frame as u64, crate::memory::vmm::PAGE_USER | crate::memory::vmm::PAGE_WRITABLE).is_ok() {
                    return vaddr as i64;
                }
            }
            ENOMEM
        }
        SYS_OPEN => {
            let path_ptr = arg1 as *const u8;
            let path_len = arg2 as usize;
            let flags = arg3;

            if !validate_user_pointer(path_ptr, path_len) {
                return EFAULT;
            }

            let slice = unsafe { core::slice::from_raw_parts(path_ptr, path_len) };
            if let Ok(path_str) = core::str::from_utf8(slice) {
                let write = (flags & 1) != 0;
                let create = (flags & 2) != 0;
                let req_cap = if write || create {
                    crate::security::CAP_FS_WRITE
                } else {
                    crate::security::CAP_FS_READ
                };
                if !crate::security::has_capability(req_cap) {
                    return EPERM;
                }
                match crate::fs::vfs_open(path_str, write, create) {
                    Ok(fd) => fd as i64,
                    Err(_) => ENOENT,
                }
            } else {
                EINVAL
            }
        }
        SYS_CLOSE => {
            let fd = arg1 as u32;
            if fd < 3 {
                return EINVAL;
            }
            match crate::fs::vfs_close(fd) {
                Ok(_) => ESUCCESS,
                Err(_) => EBADF,
            }
        }
        SYS_MUNMAP => {
            let vaddr = arg1;
            let space = crate::memory::vmm::AddressSpace::current();
            if let Some(frame) = space.unmap_page(vaddr) {
                crate::memory::PMM.lock().free_frame(frame as usize);
                return ESUCCESS;
            }
            EINVAL
        }
        _ => {
            crate::serial_println!("[SYSCALL] Unrecognized syscall number: {}", syscall_nr);
            ENOSYS
        }
    }
}

/// Initialize x86-64 fast system call (syscall/sysret) MSR infrastructure
pub fn init_syscall_architecture() {
    unsafe {
        // 1. Enable SCE (System Call Extension) bit in IA32_EFER (Bit 0)
        let efer = rdmsr(IA32_EFER);
        wrmsr(IA32_EFER, efer | 1);

        // 2. Configure IA32_STAR:
        // Bits 47:32 = Kernel CS (0x08)
        // Bits 63:48 = User CS/SS base (0x10 -> SS: 0x18|3 = 0x1B, CS: 0x20|3 = 0x23)
        let star: u64 = (0x0010_0008u64) << 32;
        wrmsr(IA32_STAR, star);

        // 3. Configure IA32_LSTAR: Target RIP for 64-bit syscall entry
        wrmsr(IA32_LSTAR, syscall_entry as *const () as u64);

        // 4. Configure IA32_FMASK: Mask IF (Interrupt Flag, 0x200) during syscall entry
        wrmsr(IA32_FMASK, 0x0200);
    }
}
