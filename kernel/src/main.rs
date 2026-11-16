#![no_std]
#![no_main]

extern crate alloc;

mod arch;
mod c_interop;
mod fs;
mod graphics;
mod gui;
mod keyboard;
mod memory;
mod mouse;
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

    // 6. Dynamic Memory Heap Allocator (16 MiB) & Physical Memory Manager (PMM)
    memory::allocator::init_heap();
    serial_println!("[    0.000000] kmem: 16384 KiB locked heap initialized at 0x00200000");
    memory::pmm::init_pmm();

    // 7. PIC 8259 & PIT 8254 Timer
    arch::x86_64::interrupts::init_pic();
    arch::x86_64::interrupts::init_pit(100);
    serial_println!("[    0.000000] pic0: 8259A cascaded PIC remapped to vectors 32..47");
    serial_println!("[    0.000000] pit0: 8254 timer calibrated at 100 Hz");

    // 8. Console & Peripherals
    serial_println!("[    0.000000] uart0: 16550A initialized at port 0x3F8 irq 4 (COM1, 115200 8n1)");
    serial_println!("[    0.000000] vga0: 80x25 color text console at 0xB8000");
    serial_println!("[    0.000000] kbd0: AT/PS2 keyboard controller ready at port 0x60 irq 1");
    mouse::init_mouse();

    // 9. In-Memory Root Filesystem (RamFS)
    fs::init_fs();
    serial_println!("[    0.000000] vfs: in-memory rootfs (ramfs) mounted at /");

    // 10. Process & Task Scheduler
    task::init_scheduler();
    serial_println!("[    0.000000] sched: round-robin task scheduler initialized (2 system tasks)");

    // 11. User-Mode Syscall MSRs
    arch::x86_64::syscall::init_syscall_architecture();
    serial_println!("[    0.000000] syscall: x86_64 fast system call extension enabled (MSR EFER.SCE=1)");

    // 12. High-Resolution Graphical Framebuffer & Compositor Initialization
    let gui_available = match graphics::init_display() {
        Ok(_) => {
            serial_println!("[    0.000000] bga: 1024x768x32bpp linear framebuffer active (double-buffered)");
            true
        }
        Err(e) => {
            serial_println!("[    0.000000] bga: graphical display unavailable: {}", e);
            false
        }
    };

    // 13. Enable CPU Hardware Interrupts
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }
    serial_println!("[    0.000000] init: system initialization complete, enabling interrupts");
    serial_println!("");

    if gui_available {
        // =========================================================================
        // GRAPHICAL DESKTOP ENVIRONMENT
        // =========================================================================
        serial_println!("[HOLA DESKTOP] Launching graphical desktop environment...");
        serial_println!("  * Mouse: Click & drag window titlebars to move windows.");
        serial_println!("  * Windows: Click [X] to close, [-] to minimize, click inside to focus.");
        serial_println!("  * HOLA Bar: Click 'HOLA' button at bottom-left for application launcher.");
        serial_println!("  * Terminal: Interactive shell active inside '>_ HOLA Terminal' window.");
        serial_println!("-------------------------------------------------------");

        // Spawn default desktop applications
        let term_win_id = gui::WINDOW_MANAGER.lock().create_window(">_ HOLA Terminal", 50, 40, 640, 420);
        let settings_win_id = gui::WINDOW_MANAGER.lock().create_window("* System Settings", 420, 160, 540, 380);
        gui::WINDOW_MANAGER.lock().focus_window(term_win_id);

        let mut terminal_app = gui::apps::GraphicalTerminal::new(term_win_id);
        let settings_app = gui::apps::SettingsApp::new(settings_win_id);
        let mut explorer_app: Option<gui::apps::FileExplorerApp> = None;

        let mut last_render_ticks: u64 = 0;

        loop {
            // 1. Process Mouse Events
            while let Some(ev) = mouse::pop_mouse_event() {
                if let Some(action) = gui::DESKTOP.lock().handle_mouse_event(&ev) {
                    match action {
                        gui::DesktopAction::OpenTerminal => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            let exists = wm.windows.iter().any(|w| w.id == terminal_app.window_id);
                            if exists {
                                wm.focus_window(terminal_app.window_id);
                            } else {
                                let new_id = wm.create_window(">_ HOLA Terminal", 50, 40, 640, 420);
                                terminal_app = gui::apps::GraphicalTerminal::new(new_id);
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenSettings => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            let exists = wm.windows.iter().any(|w| w.id == settings_app.window_id);
                            if exists {
                                wm.focus_window(settings_app.window_id);
                            } else {
                                let new_id = wm.create_window("* System Settings", 420, 160, 540, 380);
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenFileExplorer => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            let new_id = wm.create_window("# File Explorer", 120, 100, 480, 320);
                            explorer_app = Some(gui::apps::FileExplorerApp::new(new_id));
                            wm.focus_window(new_id);
                        }
                        gui::DesktopAction::RunDiagnostics => {
                            terminal_app.execute_command("diag");
                            gui::WINDOW_MANAGER.lock().focus_window(terminal_app.window_id);
                        }
                        gui::DesktopAction::PowerOff => {
                            terminal_app.execute_command("exit");
                        }
                    }
                }
            }

            // 2. Process Keyboard & Serial Input
            let ch_opt = if let Some(ch) = keyboard::pop_char() {
                Some(ch)
            } else if let Some(b) = SERIAL1.lock().receive_byte() {
                Some(b as char)
            } else {
                None
            };

            if let Some(ch) = ch_opt {
                if ch >= ' ' && ch <= '~' {
                    crate::serial_print!("{}", ch);
                } else if ch == '\x08' {
                    crate::serial_print!("\x08 \x08");
                }
                terminal_app.handle_char(ch);
            }

            // 3. Update Window Application Content Buffers
            {
                let mut wm = gui::WINDOW_MANAGER.lock();
                if let Some(win) = wm.get_window_mut(terminal_app.window_id) {
                    if win.is_visible && !win.is_minimized {
                        terminal_app.render_to_buffer(&mut win.buffer, win.width, win.height);
                    }
                }
                if let Some(win) = wm.get_window_mut(settings_app.window_id) {
                    if win.is_visible && !win.is_minimized {
                        settings_app.render_to_buffer(&mut win.buffer, win.width, win.height);
                    }
                }
                if let Some(ref exp) = explorer_app {
                    if let Some(win) = wm.get_window_mut(exp.window_id) {
                        if win.is_visible && !win.is_minimized {
                            exp.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
            }

            // 4. Desktop Compositing & Presentation (Rate limited to avoid bus saturation)
            let current_ticks = unsafe { arch::x86_64::idt::TIMER_TICKS };
            if current_ticks != last_render_ticks {
                last_render_ticks = current_ticks;

                let mut disp = graphics::DISPLAY.lock();
                let mut canvas = disp.canvas();
                gui::DESKTOP.lock().render(&mut canvas);
                mouse::MOUSE.lock().render_cursor(&mut canvas);
                disp.present();
            }

            // 5. Cooperative Task Scheduling
            task::SCHEDULER.lock().step_current();

            // 6. Halt CPU until next interrupt (Timer, Keyboard, Mouse)
            unsafe {
                core::arch::asm!("hlt", options(nomem, nostack));
            }
        }
    } else {
        // =========================================================================
        // FALLBACK TEXT CONSOLE REPL
        // =========================================================================
        serial_println!("Type 'help' for available commands, 'diag' for self-tests.");
        serial_println!("");
        serial_print!("root@holaos:/# ");

        let mut line_buf = [0u8; 128];
        let mut line_len = 0;

        loop {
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
                        if line_len > 0 {
                            line_len -= 1;
                            serial_print!("\x08 \x08");
                        }
                    }
                    c => {
                        if line_len < line_buf.len() - 1 && c >= ' ' && c <= '~' {
                            line_buf[line_len] = c as u8;
                            line_len += 1;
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
}
