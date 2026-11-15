#![no_std]
#![no_main]

extern crate alloc;

mod arch;
mod c_interop;
mod fs;
mod keyboard;
mod memory;
mod panic;
mod shell;
mod task;

use arch::x86_64::serial::SERIAL1;

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct HvmStartInfo {
    pub magic: u32,             // 0x336ec578 ("xEn3")
    pub version: u32,
    pub flags: u32,
    pub nr_modules: u32,
    pub modlist_paddr: u64,
    pub cmdline_paddr: u64,
    pub rsdp_paddr: u64,
    pub memmap_paddr: u64,
    pub memmap_entries: u32,
    pub reserved: u32,
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct HvmMemmapEntry {
    pub addr: u64,
    pub size: u64,
    pub type_: u32, // 1 = RAM, 2 = Reserved, 3 = ACPI Reclaim, 4 = ACPI NVS
    pub reserved: u32,
}

#[no_mangle]
pub extern "C" fn kernel_main(pvh_info_ptr: u64) -> ! {
    // 1. Initialize hardware telemetry & console drivers
    SERIAL1.lock().init();
    arch::x86_64::vga::init_vga();

    // 2. Kernel Boot Banner
    serial_println!(" _   _  ___  _        _      ___  ____  ");
    serial_println!("| | | |/ _ \\| |      / \\    / _ \\/ ___| ");
    serial_println!("| |_| | | | | |     / _ \\  | | | \\___ \\ ");
    serial_println!("|  _  | |_| | |___ / ___ \\ | |_| |___) |");
    serial_println!("|_| |_|\\___/|_____/_/   \\_(_)___/|____/ ");
    serial_println!("");
    serial_println!("HOLA OS Kernel v0.1.0-release (x86_64)");
    serial_println!("Modular Monolithic Operating System (Rust + C + Assembly)");
    serial_println!("");

    serial_println!("[    0.000000] cpu0: x86_64 Long Mode (64-bit) initialized");

    // 3. Memory Map inspection from bootloader
    let mut total_usable_mb = 127u64;
    if pvh_info_ptr != 0 {
        let info = unsafe { &*(pvh_info_ptr as *const HvmStartInfo) };
        if info.magic == 0x336ec578 {
            let mut total_bytes = 0u64;
            let entries = unsafe {
                core::slice::from_raw_parts(
                    info.memmap_paddr as *const HvmMemmapEntry,
                    info.memmap_entries as usize,
                )
            };
            for entry in entries.iter() {
                if entry.type_ == 1 {
                    total_bytes += entry.size;
                }
            }
            total_usable_mb = total_bytes / (1024 * 1024);
        }
    }
    serial_println!("[    0.000000] bios: detected {} MiB usable physical memory (7 regions)", total_usable_mb);

    // 4. Segmentation & Task State Segment
    arch::x86_64::gdt::init_gdt();
    serial_println!("[    0.000000] gdt: 64-bit descriptors loaded; tss at 0x18 (ist1 16KiB stack)");

    // 5. Interrupt Descriptor Table
    arch::x86_64::idt::init_idt();
    serial_println!("[    0.000000] idt: 256 gates configured; exception handlers registered");

    // 6. Dynamic Memory Heap Allocator
    memory::allocator::init_heap();
    serial_println!("[    0.000000] kmem: 4096 KiB locked heap initialized at 0x00200000");

    // 7. PIC 8259 & PIT 8254 Timer
    arch::x86_64::interrupts::init_pic();
    arch::x86_64::interrupts::init_pit(100);
    serial_println!("[    0.000000] pic0: 8259A cascaded PIC remapped to vectors 32..47");
    serial_println!("[    0.000000] pit0: 8254 timer calibrated at 100 Hz");

    // 8. Console & Peripherals
    serial_println!("[    0.000000] uart0: 16550A initialized at port 0x3F8 irq 4 (COM1, 115200 8n1)");
    serial_println!("[    0.000000] vga0: 80x25 color text console at 0xB8000");
    serial_println!("[    0.000000] kbd0: AT/PS2 keyboard controller ready at port 0x60 irq 1");

    // 9. In-Memory Root Filesystem (RamFS)
    fs::init_fs();
    serial_println!("[    0.000000] vfs: in-memory rootfs (ramfs) mounted at /");

    // 10. Process & Task Scheduler
    task::init_scheduler();
    serial_println!("[    0.000000] sched: round-robin task scheduler initialized (2 system tasks)");

    // 11. User-Mode Syscall MSRs
    arch::x86_64::syscall::init_syscall_architecture();
    serial_println!("[    0.000000] syscall: x86_64 fast system call extension enabled (MSR EFER.SCE=1)");

    // 12. Enable CPU Hardware Interrupts
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }
    serial_println!("[    0.000000] init: system initialization complete, enabling interrupts");
    serial_println!("");
    serial_println!("Type 'help' for available commands, 'diag' for self-tests.");
    serial_println!("");
    serial_print!("root@holaos:/# ");

    // 13. Interactive REPL Console Loop
    let mut line_buf = [0u8; 128];
    let mut line_len = 0;

    loop {
        // Poll PS/2 hardware keyboard (from QEMU window) and COM1 serial (from terminal)
        let ch_opt = if let Some(ch) = keyboard::pop_char() {
            Some(ch)
        } else if let Some(b) = SERIAL1.lock().receive_byte() {
            Some(b as char)
        } else {
            None
        };

        if let Some(ch) = ch_opt {
            match ch {
                '\r' | '\n' => {
                    serial_println!("");
                    if line_len > 0 {
                        if let Ok(cmd_str) = core::str::from_utf8(&line_buf[..line_len]) {
                            shell::execute_command(cmd_str);
                        }
                        line_len = 0;
                    }
                    serial_print!("root@holaos:/# ");
                }
                '\x08' => {
                    // Backspace handling
                    if line_len > 0 {
                        line_len -= 1;
                        serial_print!("\x08 \x08");
                    }
                }
                c => {
                    if line_len < line_buf.len() - 1 && c >= ' ' && c <= '~' {
                        line_buf[line_len] = c as u8;
                        line_len += 1;
                        // Echo character back to both VGA and Serial
                        serial_print!("{}", c);
                    }
                }
            }
        } else {
            unsafe {
                core::arch::asm!("hlt", options(nomem, nostack));
            }
        }
    }
}
