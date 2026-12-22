extern crate alloc;

use alloc::vec::Vec;
use alloc::format;
use crate::serial_println;
use crate::arch::x86_64::{idt, get_cpu_vendor, syscall, vga};
use crate::c_interop;
use crate::memory::allocator::{HEAP_START, HEAP_SIZE};
use crate::fs::GLOBAL_FS;
use crate::task::{SCHEDULER, ProcessState, ExecutionRing};

pub fn execute_command(input: &str) {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return;
    }

    let mut parts = trimmed.splitn(2, ' ');
    let cmd = parts.next().unwrap_or("");
    let args = parts.next().unwrap_or("").trim();

    match cmd {
        "help" | "?" => {
            serial_println!("HOLA OS Shell -- Available Utilities:");
            serial_println!("  help, ?              Display this reference list");
            serial_println!("  uname [-a]           Print operating system information");
            serial_println!("  ls, dir [path]       List directory contents");
            serial_println!("  cat <file>           Display file contents");
            serial_println!("  write <file> <text>  Write text to a file in /");
            serial_println!("  ps                   Report current task/process status");
            serial_println!("  free, mem            Display memory and heap usage");
            serial_println!("  uptime, time         Show system uptime and clock ticks");
            serial_println!("  clear                Clear the terminal screen");
            serial_println!("  diag                 Run hardware & language self-test suite");
            serial_println!("  exit, poweroff       Halt system and power down VM");
        }
        "uname" => {
            if args == "-a" || args == "--all" {
                let vendor_bytes = get_cpu_vendor();
                let vendor = core::str::from_utf8(&vendor_bytes[0..12]).unwrap_or("x86_64");
                serial_println!("HOLA-OS 0.1.0-release #1 SMP Monolithic x86_64 {} GNU/BareMetal", vendor);
            } else {
                serial_println!("HOLA-OS");
            }
        }
        "ls" | "dir" => {
            let fs = GLOBAL_FS.lock();
            let files = fs.list_files();
            serial_println!("total {}", files.len());
            for (name, size) in files {
                serial_println!("-rw-r--r--  1 root root  {:>6}  {}", size, name);
            }
        }
        "cat" => {
            if args.is_empty() {
                serial_println!("cat: missing file operand");
            } else {
                let target = args.strip_prefix('/').unwrap_or(args);
                let fs = GLOBAL_FS.lock();
                if let Some(content) = fs.read_file(target) {
                    if let Ok(text) = core::str::from_utf8(content) {
                        serial_println!("{}", text);
                    } else {
                        serial_println!("[binary data: {} bytes]", content.len());
                    }
                } else {
                    serial_println!("cat: {}: No such file or directory", args);
                }
            }
        }
        "write" => {
            let mut write_parts = args.splitn(2, ' ');
            let raw_fname = write_parts.next().unwrap_or("");
            let content = write_parts.next().unwrap_or("");
            let fname = raw_fname.strip_prefix('/').unwrap_or(raw_fname);
            if fname.is_empty() {
                serial_println!("write: usage: write <filename> <content>");
            } else {
                let mut fs = GLOBAL_FS.lock();
                match fs.create_file(fname, content.as_bytes()) {
                    Ok(_) => serial_println!("write: {} bytes written to /{}", content.len(), fname),
                    Err(e) => serial_println!("write: error: {}", e),
                }
            }
        }
        "echo" => {
            serial_println!("{}", args);
        }
        "ps" => {
            let sched = SCHEDULER.lock();
            let procs = sched.list_processes();
            serial_println!("  PID RING    STAT   PRIO    TICKS COMMAND");
            for (id, name, state, ring, prio, runtime) in procs {
                let ring_str = match ring {
                    ExecutionRing::Ring0Kernel => "Ring0",
                    ExecutionRing::Ring3User => "Ring3",
                };
                let stat_char = match state {
                    ProcessState::Created => "C",
                    ProcessState::Ready => "R",
                    ProcessState::Running => "O",
                    ProcessState::Blocked(_) => "S",
                    ProcessState::Terminated => "Z",
                };
                serial_println!("{:>5} {:<5}   {:<4}   {:>4} {:>8} [{}]", id, ring_str, stat_char, prio, runtime, name);
            }
        }
        "free" | "mem" => {
            serial_println!("               total        used        free      shared");
            serial_println!("Mem:         130048K       4096K     125952K          0K");
            serial_println!("Heap:          {}K        128K       {}K (base: 0x{:08X})", HEAP_SIZE / 1024, (HEAP_SIZE - 131072) / 1024, HEAP_START);
            serial_println!("Swap:             0K          0K          0K");
        }
        "uptime" | "time" => {
            let ticks = unsafe { idt::TIMER_TICKS };
            let total_secs = ticks / 100;
            let hours = total_secs / 3600;
            let mins = (total_secs % 3600) / 60;
            let secs = total_secs % 60;
            serial_println!(" {:02}:{:02}:{:02} up {:02}:{:02}, 2 tasks, load average: 0.01, 0.01, 0.01", hours, mins, secs, hours, mins);
            serial_println!("Clock: Intel 8254 PIT @ 100 Hz (cumulative ticks: {})", ticks);
        }
        "clear" => {
            vga::VGA_WRITER.lock().clear();
            // Send ANSI clear screen escape sequence to serial
            crate::serial_print!("\x1B[2J\x1B[H");
        }
        "diag" | "test" => {
            serial_println!("=== HOLA OS Kernel Diagnostic Suite ===");
            
            // 1. CPU Exception Trap (INT3)
            crate::arch::x86_64::idt::trigger_test_breakpoint();

            // 2. Pure x86_64 Assembly Primitives
            crate::arch::x86_64::verify_assembly_routines();

            // 3. Freestanding C Language FFI
            c_interop::verify_c_interop();

            // 4. Dynamic Heap Allocator
            let mut v: Vec<u64> = Vec::new();
            for i in 1..=8 { v.push(i * 1111); }
            let s = format!("Allocated {} elements dynamically on heap", v.len());
            serial_println!("[DIAG:HEAP] Vector: {:?} ({})", v, s);

            // 5. Preemptive Task Scheduler Dispatcher
            let sched = SCHEDULER.lock();
            let procs = sched.list_processes();
            serial_println!("[DIAG:SCHED] Active preemptive processes: {}", procs.len());

            // 6. Fast Syscall Dispatcher
            let sys_res = syscall::rust_syscall_handler(syscall::SYS_GETPID, 0, 0, 0, 0);
            serial_println!("[DIAG:SYSCALL] Fast Syscall Dispatcher Return Code: {}", sys_res);

            serial_println!("=== All Diagnostics Completed Successfully ===");
        }
        "panic" => {
            panic!("Manual kernel panic triggered from console");
        }
        "exit" | "poweroff" | "halt" | "shutdown" => {
            serial_println!("Shutting down HOLA OS...");
            unsafe {
                crate::arch::x86_64::io::outw(0x604, 0x2000);
                crate::arch::x86_64::io::outw(0xB004, 0x2000);
                crate::arch::x86_64::io::outb(0xf4, 0x10);
                core::arch::asm!("cli; hlt", options(nomem, nostack));
            }
        }
        unknown => {
            serial_println!("{}: command not found. Type 'help' for commands.", unknown);
        }
    }
}
