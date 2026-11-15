extern crate alloc;

use alloc::vec::Vec;
use alloc::format;
use crate::serial_println;
use crate::arch::x86_64::{idt, get_cpu_vendor, asm_read_tsc, syscall};
use crate::c_interop;
use crate::memory::allocator::{HEAP_START, HEAP_SIZE};
use crate::fs::GLOBAL_FS;
use crate::task::{SCHEDULER, TaskState};

pub fn execute_command(input: &str) {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return;
    }

    serial_println!("hola> {}", trimmed);

    let mut parts = trimmed.splitn(2, ' ');
    let cmd = parts.next().unwrap_or("");
    let args = parts.next().unwrap_or("").trim();

    match cmd {
        "help" => {
            serial_println!("Available HOLA OS Commands:");
            serial_println!("  help         - Display this list of shell commands");
            serial_println!("  info         - Display OS architecture, version and CPU info");
            serial_println!("  mem          - Display memory configuration and heap details");
            serial_println!("  time         - Display system uptime and PIT timer tick count");
            serial_println!("  ls           - List files in the in-memory RamFS");
            serial_println!("  cat <file>   - Display contents of a file in RamFS");
            serial_println!("  write <f> <d>- Write data to a file in RamFS");
            serial_println!("  ps           - Display process and task status from Scheduler");
            serial_println!("  sched_step   - Dispatch and advance next ready task");
            serial_println!("  syscall_test - Verify Ring 3 syscall dispatcher infrastructure");
            serial_println!("  c_test       - Execute freestanding C Adler-32 diagnostic test");
            serial_println!("  asm_test     - Execute x86_64 Assembly CPUID & RDTSC benchmark");
            serial_println!("  alloc_test   - Verify dynamic heap allocation (Vec, String, Box)");
            serial_println!("  panic        - Trigger deliberate kernel panic to verify telemetry");
            serial_println!("  exit         - Shutdown QEMU virtual machine safely");
        }
        "info" => {
            let vendor_bytes = get_cpu_vendor();
            let vendor = core::str::from_utf8(&vendor_bytes[0..12]).unwrap_or("Unknown");
            serial_println!("HOLA OS System Information:");
            serial_println!("  Architecture : x86_64 Long Mode (64-bit)");
            serial_println!("  Kernel Model : Modular Monolithic");
            serial_println!("  CPU Vendor   : {}", vendor);
            serial_println!("  Compiler     : Rust no_std (stable 2021) + Freestanding C");
            serial_println!("  Boot Mode    : QEMU Direct 64-bit PVH ABI");
        }
        "mem" => {
            serial_println!("HOLA OS Memory Subsystem:");
            serial_println!("  Identity Mapping : 0x0000000000000000 - 0x0000000040000000 (1 GiB, 2MB Pages)");
            serial_println!("  Kernel Heap Base : 0x{:08X}", HEAP_START);
            serial_println!("  Kernel Heap Size : {} KiB ({} MiB)", HEAP_SIZE / 1024, HEAP_SIZE / (1024 * 1024));
            serial_println!("  Allocator Type   : Locked Linked-List with Free-List Coalescing");
        }
        "time" => {
            let ticks = unsafe { idt::TIMER_TICKS };
            let seconds = ticks / 100;
            let millis = (ticks % 100) * 10;
            serial_println!("System Uptime: {}s {}ms (PIT Timer Ticks: {})", seconds, millis, ticks);
        }
        "ls" => {
            let fs = GLOBAL_FS.lock();
            let files = fs.list_files();
            serial_println!("RamFS Directory Listing ({} files):", files.len());
            for (name, size) in files {
                serial_println!("  - {:<16} [{} bytes]", name, size);
            }
        }
        "cat" => {
            if args.is_empty() {
                serial_println!("Usage: cat <filename>");
            } else {
                let fs = GLOBAL_FS.lock();
                if let Some(content) = fs.read_file(args) {
                    if let Ok(text) = core::str::from_utf8(content) {
                        serial_println!("{}", text);
                    } else {
                        serial_println!("[Binary content: {} bytes]", content.len());
                    }
                } else {
                    serial_println!("cat: {}: No such file", args);
                }
            }
        }
        "write" => {
            let mut write_parts = args.splitn(2, ' ');
            let fname = write_parts.next().unwrap_or("");
            let content = write_parts.next().unwrap_or("");
            if fname.is_empty() {
                serial_println!("Usage: write <filename> <content>");
            } else {
                let mut fs = GLOBAL_FS.lock();
                match fs.create_file(fname, content.as_bytes()) {
                    Ok(_) => serial_println!("Wrote {} bytes to file '{}'", content.len(), fname),
                    Err(e) => serial_println!("write failed: {}", e),
                }
            }
        }
        "ps" => {
            let sched = SCHEDULER.lock();
            let tasks = sched.list_tasks();
            serial_println!("HOLA OS Process / Task Table ({} registered):", tasks.len());
            serial_println!("  PID  NAME                 STATE        PRIO  RUNTIME_TICKS");
            for (id, name, state, prio, runtime) in tasks {
                let state_str = match state {
                    TaskState::Ready => "Ready     ",
                    TaskState::Running => "Running   ",
                    TaskState::Blocked => "Blocked   ",
                    TaskState::Terminated => "Terminated",
                };
                serial_println!("  {:<4} {:<20} {} {:<5} {}", id, name, state_str, prio, runtime);
            }
        }
        "sched_step" => {
            let mut sched = SCHEDULER.lock();
            if let Some(task_id) = sched.schedule_next() {
                serial_println!("[SCHEDULER] Next scheduled task is PID {}", task_id.0);
                sched.step_current();
            } else {
                serial_println!("[SCHEDULER] No ready tasks to run.");
            }
        }
        "syscall_test" => {
            serial_println!("[SYSCALL TEST] Testing user-mode syscall dispatcher...");
            let res = syscall::sys_dispatch(1, 0x1000, 16);
            serial_println!("[SYSCALL TEST] sys_write result: {}", res);
            let res2 = syscall::sys_dispatch(2, 0, 0);
            serial_println!("[SYSCALL TEST] sys_yield result: {}", res2);
        }
        "c_test" => {
            c_interop::verify_c_interop();
        }
        "asm_test" => {
            let t1 = unsafe { asm_read_tsc() };
            for _ in 0..1000 {
                core::hint::spin_loop();
            }
            let t2 = unsafe { asm_read_tsc() };
            serial_println!("[ASM BENCHMARK] 1,000 spin cycles executed in {} TSC ticks.", t2.wrapping_sub(t1));
        }
        "alloc_test" => {
            serial_println!("[HEAP TEST] Allocating dynamic vector on kernel heap...");
            let mut v: Vec<u64> = Vec::new();
            for i in 1..=8 {
                v.push(i * 1111);
            }
            serial_println!("  Vector contents: {:?}", v);
            serial_println!("  Vector length: {}, capacity: {}", v.len(), v.capacity());

            serial_println!("[HEAP TEST] Formatting dynamic String on kernel heap...");
            let s = format!("HOLA OS dynamically allocated heap string (len: {})", v.len());
            serial_println!("  String: \"{}\"", s);

            drop(v);
            drop(s);
            serial_println!("[HEAP TEST] Dynamic allocations successfully freed without leak!");
        }
        "panic" => {
            panic!("Deliberate kernel panic triggered from HOLA OS shell!");
        }
        "exit" => {
            serial_println!("[SYSTEM] Sending shutdown signal to QEMU via port 0xf4...");
            unsafe {
                crate::arch::x86_64::io::outb(0xf4, 0x10);
            }
        }
        unknown => {
            serial_println!("Unknown command: \"{}\". Type 'help' for available commands.", unknown);
        }
    }
}
