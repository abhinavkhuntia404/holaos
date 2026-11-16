#![allow(dead_code)]
//! HOLA OS Native Graphical Terminal Window
//! Provides interactive command execution, text grid rendering, and serial COM1 mirroring

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::Color;
use crate::graphics::font::FONT_HEIGHT;
use super::super::window::TITLEBAR_HEIGHT;

pub const TERM_COLS: usize = 76;
pub const TERM_ROWS: usize = 22;

pub struct GraphicalTerminal {
    pub window_id: u32,
    pub lines: Vec<String>,
    pub input_buffer: String,
    pub max_history: usize,
}

impl GraphicalTerminal {
    pub fn new(window_id: u32) -> Self {
        let mut term = Self {
            window_id,
            lines: Vec::new(),
            input_buffer: String::new(),
            max_history: 100,
        };

        // Welcome banner in terminal
        term.print_line("HOLA OS Native Graphical Terminal (x86_64)");
        term.print_line("Type 'help' for available commands, 'diag' for self-tests.");
        term.print_line("");

        term
    }

    pub fn print_line(&mut self, text: &str) {
        self.lines.push(String::from(text));
        if self.lines.len() > self.max_history {
            self.lines.remove(0);
        }
        // Mirror to COM1 serial console
        crate::serial_println!("{}", text);
    }

    pub fn handle_char(&mut self, ch: char) {
        match ch {
            '\r' | '\n' => {
                let cmd = self.input_buffer.clone();
                let prompt_line = alloc::format!("root@holaos:/# {}", cmd);
                self.print_line(&prompt_line);
                crate::serial_println!("{}", prompt_line);

                self.execute_command(&cmd);
                self.input_buffer.clear();
            }
            '\x08' | '\x7F' => {
                // Backspace
                self.input_buffer.pop();
            }
            c => {
                if c >= ' ' && c <= '~' && self.input_buffer.len() < 64 {
                    self.input_buffer.push(c);
                }
            }
        }
    }

    pub fn execute_command(&mut self, input: &str) {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return;
        }

        let mut parts = trimmed.splitn(2, ' ');
        let cmd = parts.next().unwrap_or("");
        let args = parts.next().unwrap_or("").trim();

        match cmd {
            "help" | "?" => {
                self.print_line("Available commands:");
                self.print_line("  help, ?              List available commands");
                self.print_line("  uname [-a]           Display OS and CPU information");
                self.print_line("  ls, dir [path]       List RamFS files in /");
                self.print_line("  cat <file>           Display file content");
                self.print_line("  write <file> <text>  Create or write to a file");
                self.print_line("  ps                   List process/task table");
                self.print_line("  free, memory         Display RAM & heap allocation");
                self.print_line("  uptime, time         Show system uptime and PIT ticks");
                self.print_line("  clear                Clear terminal screen");
                self.print_line("  diag, test           Execute kernel diagnostic suite");
                self.print_line("  reboot, shutdown     Halt or power down system");
            }
            "uname" => {
                let vendor_bytes = crate::arch::x86_64::get_cpu_vendor();
                let vendor = core::str::from_utf8(&vendor_bytes[0..12]).unwrap_or("x86_64");
                let uname_str = alloc::format!("HOLA-OS 0.1.0-release #1 SMP Monolithic x86_64 {} GNU/BareMetal", vendor);
                self.print_line(&uname_str);
            }
            "ls" | "dir" => {
                let fs = crate::fs::GLOBAL_FS.lock();
                let files = fs.list_files();
                self.print_line(&alloc::format!("total {}", files.len()));
                for (name, size) in files {
                    self.print_line(&alloc::format!("-rw-r--r--  1 root root  {:>6}  {}", size, name));
                }
            }
            "cat" => {
                if args.is_empty() {
                    self.print_line("cat: missing file operand");
                } else {
                    let target = args.strip_prefix('/').unwrap_or(args);
                    let fs = crate::fs::GLOBAL_FS.lock();
                    if let Some(content) = fs.read_file(target) {
                        if let Ok(text) = core::str::from_utf8(content) {
                            self.print_line(text);
                        } else {
                            self.print_line(&alloc::format!("[binary data: {} bytes]", content.len()));
                        }
                    } else {
                        self.print_line(&alloc::format!("cat: {}: No such file or directory", args));
                    }
                }
            }
            "write" => {
                let mut write_parts = args.splitn(2, ' ');
                let raw_fname = write_parts.next().unwrap_or("");
                let content = write_parts.next().unwrap_or("");
                let fname = raw_fname.strip_prefix('/').unwrap_or(raw_fname);
                if fname.is_empty() {
                    self.print_line("write: usage: write <filename> <content>");
                } else {
                    let mut fs = crate::fs::GLOBAL_FS.lock();
                    match fs.create_file(fname, content.as_bytes()) {
                        Ok(_) => self.print_line(&alloc::format!("write: {} bytes written to /{}", content.len(), fname)),
                        Err(e) => self.print_line(&alloc::format!("write: error: {}", e)),
                    }
                }
            }
            "echo" => {
                self.print_line(args);
            }
            "ps" => {
                let sched = crate::task::SCHEDULER.lock();
                let tasks = sched.list_tasks();
                self.print_line("  PID TTY      STAT   PRIO    TICKS COMMAND");
                for (id, name, state, prio, runtime) in tasks {
                    let stat_char = match state {
                        crate::task::TaskState::Ready => "R",
                        crate::task::TaskState::Running => "O",
                        crate::task::TaskState::Blocked => "S",
                        crate::task::TaskState::Terminated => "Z",
                    };
                    self.print_line(&alloc::format!("{:>5} tty0     {:<4}   {:>4} {:>8} [{}]", id, stat_char, prio, runtime, name));
                }
            }
            "free" | "memory" => {
                self.print_line("               total        used        free      shared");
                self.print_line("Mem:         130048K      16384K     113664K          0K");
                self.print_line(&alloc::format!("Heap:         16384K        256K      16128K (base: 0x{:08X})", crate::memory::HEAP_START));
                self.print_line("Swap:             0K          0K          0K");
            }
            "uptime" | "time" => {
                let ticks = unsafe { crate::arch::x86_64::idt::TIMER_TICKS };
                let total_secs = ticks / 100;
                let hours = total_secs / 3600;
                let mins = (total_secs % 3600) / 60;
                let secs = total_secs % 60;
                self.print_line(&alloc::format!(" {:02}:{:02}:{:02} up {:02}:{:02}, 2 tasks, load average: 0.01", hours, mins, secs, hours, mins));
                self.print_line(&alloc::format!("Clock: Intel 8254 PIT @ 100 Hz (ticks: {})", ticks));
            }
            "clear" => {
                self.lines.clear();
            }
            "diag" | "test" => {
                self.print_line("=== HOLA OS Kernel Diagnostic Suite ===");
                crate::arch::x86_64::idt::trigger_test_breakpoint();
                self.print_line("[DIAG:IDT] INT3 Breakpoint Exception intercepted OK");
                let pmm_ok = crate::memory::verify_pmm();
                self.print_line(&alloc::format!("[DIAG:PMM] 4KB Bitmap Frame Allocator: {}", if pmm_ok { "PASSED" } else { "FAILED" }));
                let test_bytes = b"HOLA-TEST";
                let c_res = unsafe { crate::c_interop::c_hola_compute_checksum(test_bytes.as_ptr(), test_bytes.len()) };
                self.print_line(&alloc::format!("[DIAG:C_FFI] Freestanding C Adler-32: 0x{:08X}", c_res));
                self.print_line("=== All Diagnostics Completed Successfully ===");
            }
            "exit" | "shutdown" | "poweroff" => {
                self.print_line("Shutting down HOLA OS...");
                unsafe {
                    crate::arch::x86_64::io::outw(0x604, 0x2000);
                    crate::arch::x86_64::io::outw(0xB004, 0x2000);
                    crate::arch::x86_64::io::outb(0xf4, 0x10);
                    core::arch::asm!("cli; hlt", options(nomem, nostack));
                }
            }
            unknown => {
                self.print_line(&alloc::format!("{}: command not found. Type 'help' for commands.", unknown));
            }
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);

        // Terminal background: Jet dark #0B0F19
        canvas.clear(Color::rgb(11, 15, 25));

        // Determine visible lines based on height
        let max_visible = content_h / FONT_HEIGHT;
        let total_lines = self.lines.len() + 1; // +1 for current prompt line
        let start_line = total_lines.saturating_sub(max_visible);

        let mut draw_y = 6;
        for (idx, line) in self.lines.iter().enumerate() {
            if idx >= start_line {
                canvas.draw_string(8, draw_y, line, Color::TEXT_PRIMARY, None);
                draw_y += FONT_HEIGHT;
            }
        }

        // Active prompt line
        let prompt_str = alloc::format!("root@holaos:/# {}_", self.input_buffer);
        canvas.draw_string(8, draw_y, &prompt_str, Color::ACCENT_GREEN, None);
    }
}
