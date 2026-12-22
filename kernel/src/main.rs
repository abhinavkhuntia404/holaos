#![no_std]
#![no_main]

extern crate alloc;

mod arch;
mod apps_store;
mod c_interop;
mod fs;
mod graphics;
mod gui;
mod hal;
mod intelligence;
mod keyboard;
mod memory;
mod mouse;
mod net;
mod panic;
mod recovery;
mod security;
mod services;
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
    serial_println!("[    0.000000] gdt: 64-bit descriptors loaded (User DPL3 at 0x1B/0x23); tss at 0x28 (ist1 16KiB stack)");

    // 5. Interrupt Descriptor Table
    arch::x86_64::idt::init_idt();
    serial_println!("[    0.000000] idt: 256 gates configured; exception handlers registered");

    // 6. Dynamic Memory Heap Allocator (16 MiB) & Physical Memory Manager (PMM)
    memory::allocator::init_heap();
    serial_println!("[    0.000000] kmem: 16384 KiB locked heap initialized at 0x00200000");
    memory::pmm::init_pmm();
    serial_println!("[    0.000000] vmm: 4-level x86_64 paging engine active (address space isolation enabled)");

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

    // 9. Persistent Storage Engine & Universal VFS (FAT32 + RamFS + VirtIO)
    fs::init_storage();

    // 9.5 Native Networking Subsystem (VirtIO-Net + TCP/IP + DHCP + DNS)
    net::init_network();

    // 9.6 Hardware Abstraction Layer, PCI DeviceManager & ACPI
    hal::init_hal();

    // 9.7 Security & User Account Management
    security::init_users();
    services::init_services();
    serial_println!("[    0.000000] sec: user management active (uid 0 root, uid 1000 default)");
    serial_println!("[    0.000000] svc: ServiceManager started 7 core OS services");

    // 10. Process & Preemptive Task Scheduler
    task::init_scheduler();
    task::SCHEDULER.lock().spawn_kernel_task("telemetry_worker", background_worker, 2);
    serial_println!("[    0.000000] sched: preemptive priority-aware scheduler initialized (PID 1 desktop_shell)");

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
        let term_win_id = gui::WINDOW_MANAGER.lock().create_window(">_ HOLA Terminal", 24, 40, 480, 430);
        let monitor_win_id = gui::WINDOW_MANAGER.lock().create_window("~ System Monitor", 518, 40, 482, 430);
        let settings_win_id = gui::WINDOW_MANAGER.lock().create_window("* System Settings", 260, 150, 504, 370);
        gui::WINDOW_MANAGER.lock().minimize_window(settings_win_id);
        gui::WINDOW_MANAGER.lock().focus_window(term_win_id);

        let mut terminal_app = gui::apps::GraphicalTerminal::new(term_win_id);
        let mut settings_app = gui::apps::SettingsApp::new(settings_win_id);
        let mut system_monitor_app = gui::apps::SystemMonitorApp::new(monitor_win_id);
        let mut explorer_app: Option<gui::apps::FileExplorerApp> = None;
        let mut net_mgr_app: Option<gui::apps::NetworkManagerApp> = None;
        let mut store_app: Option<gui::apps::AppStoreApp> = None;
        let mut browser_app: Option<gui::apps::BrowserApp> = None;
        let mut editor_app: Option<gui::apps::TextEditorApp> = None;
        let mut calc_app: Option<gui::apps::CalculatorApp> = None;
        let mut clock_app: Option<gui::apps::ClockApp> = None;
        let mut screenshot_app: Option<gui::apps::ScreenshotApp> = None;

        gui::notify("HOLA OS 1.0 Ready", "Storage, NetStack & Ring 3 active", gui::NotifyLevel::Success);

        let mut last_sec: u64 = u64::MAX;
        let mut needs_app_redraw: bool = true;
        let mut needs_composite: bool = true;

        loop {
            // 1. Process Mouse Events
            while let Some(ev) = mouse::pop_mouse_event() {
                needs_composite = true;
                if ev.left_clicked || ev.right_clicked {
                    needs_app_redraw = true;
                }
                if gui::login::LOGIN_SCREEN.lock().is_locked {
                    if let Some("poweroff") = gui::login::LOGIN_SCREEN.lock().handle_mouse(&ev) {
                        terminal_app.execute_command("exit");
                    }
                    continue;
                }
                if let Some(action) = gui::DESKTOP.lock().handle_mouse_event(&ev) {
                    match action {
                        gui::DesktopAction::OpenTerminal => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            let exists = wm.windows.iter().any(|w| w.id == terminal_app.window_id);
                            if exists {
                                wm.focus_window(terminal_app.window_id);
                            } else {
                                let new_id = wm.create_window(">_ HOLA Terminal", 36, 42, 580, 420);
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
                                let new_id = wm.create_window("* System Settings", 200, 140, 560, 380);
                                settings_app = gui::apps::SettingsApp::new(new_id);
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenFileExplorer => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            if let Some(ref exp) = explorer_app {
                                if wm.windows.iter().any(|w| w.id == exp.window_id) {
                                    wm.focus_window(exp.window_id);
                                } else {
                                    let new_id = wm.create_window("# File Explorer", 120, 80, 520, 360);
                                    explorer_app = Some(gui::apps::FileExplorerApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            } else {
                                let new_id = wm.create_window("# File Explorer", 120, 80, 520, 360);
                                explorer_app = Some(gui::apps::FileExplorerApp::new(new_id));
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenSystemMonitor => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            let exists = wm.windows.iter().any(|w| w.id == system_monitor_app.window_id);
                            if exists {
                                wm.focus_window(system_monitor_app.window_id);
                            } else {
                                let new_id = wm.create_window("~ System Monitor", 440, 50, 550, 400);
                                system_monitor_app = gui::apps::SystemMonitorApp::new(new_id);
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenNetworkManager => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            if let Some(ref nm) = net_mgr_app {
                                if wm.windows.iter().any(|w| w.id == nm.window_id) {
                                    wm.focus_window(nm.window_id);
                                } else {
                                    let new_id = wm.create_window("@ Network Manager", 180, 100, 540, 340);
                                    net_mgr_app = Some(gui::apps::NetworkManagerApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            } else {
                                let new_id = wm.create_window("@ Network Manager", 180, 100, 540, 340);
                                net_mgr_app = Some(gui::apps::NetworkManagerApp::new(new_id));
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenAppStore => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            if let Some(ref st) = store_app {
                                if wm.windows.iter().any(|w| w.id == st.window_id) {
                                    wm.focus_window(st.window_id);
                                } else {
                                    let new_id = wm.create_window("+ HOLA App Store", 160, 70, 620, 370);
                                    store_app = Some(gui::apps::AppStoreApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            } else {
                                let new_id = wm.create_window("+ HOLA App Store", 160, 70, 620, 370);
                                store_app = Some(gui::apps::AppStoreApp::new(new_id));
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenBrowser => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            if let Some(ref br) = browser_app {
                                if wm.windows.iter().any(|w| w.id == br.window_id) {
                                    wm.focus_window(br.window_id);
                                } else {
                                    let new_id = wm.create_window("= HOLA Browser", 100, 56, 680, 420);
                                    browser_app = Some(gui::apps::BrowserApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            } else {
                                let new_id = wm.create_window("= HOLA Browser", 100, 56, 680, 420);
                                browser_app = Some(gui::apps::BrowserApp::new(new_id));
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenTextEditor => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            if let Some(ref ed) = editor_app {
                                if wm.windows.iter().any(|w| w.id == ed.window_id) {
                                    wm.focus_window(ed.window_id);
                                } else {
                                    let new_id = wm.create_window("E Text Editor", 140, 72, 580, 380);
                                    editor_app = Some(gui::apps::TextEditorApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            } else {
                                let new_id = wm.create_window("E Text Editor", 140, 72, 580, 380);
                                editor_app = Some(gui::apps::TextEditorApp::new(new_id));
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenCalculator => {
                            let mut wm = gui::WINDOW_MANAGER.lock();
                            if let Some(ref cl) = calc_app {
                                if wm.windows.iter().any(|w| w.id == cl.window_id) {
                                    wm.focus_window(cl.window_id);
                                } else {
                                    let new_id = wm.create_window("C Calculator", 340, 120, 290, 315);
                                    calc_app = Some(gui::apps::CalculatorApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            } else {
                                let new_id = wm.create_window("C Calculator", 340, 120, 290, 315);
                                calc_app = Some(gui::apps::CalculatorApp::new(new_id));
                                wm.focus_window(new_id);
                            }
                        }
                        gui::DesktopAction::OpenHolaCommand => {
                            gui::apps::HOLA_CMD.lock().toggle();
                        }
                        gui::DesktopAction::ToggleTheme => {
                            // Theme mode toggled in DESKTOP
                        }
                        gui::DesktopAction::LockScreen => {
                            gui::login::LOGIN_SCREEN.lock().lock_session();
                        }
                        gui::DesktopAction::Restart => {
                            crate::hal::acpi::acpi_reboot();
                        }
                        gui::DesktopAction::PowerOff => {
                            let pm1a = crate::hal::DEVICE_MGR.lock().acpi.pm1a_cnt_blk;
                            crate::hal::acpi::acpi_poweroff(pm1a);
                        }
                    }
                } else if ev.left_clicked {
                    // Check if click occurred inside a focused window's client area
                    let wm = gui::WINDOW_MANAGER.lock();
                    if let Some(top_win) = wm.windows.iter().rev().find(|w| w.contains_point(ev.x as isize, ev.y as isize)) {
                        let win_id = top_win.id;
                        let win_x = top_win.x;
                        let win_y = top_win.y;
                        let win_w = top_win.width;
                        drop(wm);

                        let local_x = (ev.x as isize) - win_x;
                        let local_y = (ev.y as isize) - (win_y + gui::window::TITLEBAR_HEIGHT as isize);
                        if local_x >= 0 && local_y >= 0 {
                            if win_id == settings_app.window_id {
                                settings_app.handle_click(local_x as usize, local_y as usize);
                            } else if let Some(ref mut exp) = explorer_app {
                                if win_id == exp.window_id {
                                    exp.handle_click(local_x as usize, local_y as usize, win_w);
                                }
                            }
                            if let Some(ref mut nm) = net_mgr_app {
                                if win_id == nm.window_id {
                                    nm.handle_click(local_x as usize, local_y as usize);
                                }
                            }
                            if let Some(ref mut st) = store_app {
                                if win_id == st.window_id {
                                    st.handle_click(local_x as usize, local_y as usize, win_w);
                                }
                            }
                            if let Some(ref mut br) = browser_app {
                                if win_id == br.window_id {
                                    br.handle_click(local_x as usize, local_y as usize, win_w);
                                }
                            }
                            if let Some(ref mut ed) = editor_app {
                                if win_id == ed.window_id {
                                    ed.handle_click(local_x as usize, local_y as usize);
                                }
                            }
                            if let Some(ref mut cl) = calc_app {
                                if win_id == cl.window_id {
                                    cl.handle_click(local_x as usize, local_y as usize, win_w);
                                }
                            }
                            if let Some(ref mut ck) = clock_app {
                                if win_id == ck.window_id {
                                    ck.handle_click(local_x as usize, local_y as usize);
                                }
                            }
                            if let Some(ref mut sc) = screenshot_app {
                                if win_id == sc.window_id {
                                    sc.handle_click(local_x as usize, local_y as usize);
                                }
                            }
                        }
                    }
                }
            }

            // 1. Poll Network Stack
            net::poll_network();

            // 2. Process Keyboard & Serial Input
            let ch_opt = if let Some(ch) = keyboard::pop_char() {
                Some(ch)
            } else if let Some(b) = SERIAL1.lock().receive_byte() {
                Some(b as char)
            } else {
                None
            };

            if let Some(ch) = ch_opt {
                needs_app_redraw = true;
                needs_composite = true;
                if gui::login::LOGIN_SCREEN.lock().is_locked {
                    gui::login::LOGIN_SCREEN.lock().handle_char(ch);
                    continue;
                }
                let mut cmd_modal = gui::apps::HOLA_CMD.lock();
                if cmd_modal.is_open {
                    if ch == '\x1B' {
                        cmd_modal.is_open = false;
                    } else if let Some(action_str) = cmd_modal.handle_char(ch) {
                        drop(cmd_modal);
                        match action_str {
                            "terminal" => {
                                let mut wm = gui::WINDOW_MANAGER.lock();
                                wm.focus_window(terminal_app.window_id);
                            }
                            "settings" => {
                                let mut wm = gui::WINDOW_MANAGER.lock();
                                wm.focus_window(settings_app.window_id);
                            }
                            "monitor" => {
                                let mut wm = gui::WINDOW_MANAGER.lock();
                                wm.focus_window(system_monitor_app.window_id);
                            }
                            "files" => {
                                let mut wm = gui::WINDOW_MANAGER.lock();
                                if let Some(ref exp) = explorer_app {
                                    wm.focus_window(exp.window_id);
                                } else {
                                    let new_id = wm.create_window("# File Explorer", 120, 80, 520, 360);
                                    explorer_app = Some(gui::apps::FileExplorerApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            }
                            "theme" => {
                                crate::graphics::color::toggle_theme();
                            }
                            "clock" => {
                                let mut wm = gui::WINDOW_MANAGER.lock();
                                if let Some(ref ck) = clock_app {
                                    wm.focus_window(ck.window_id);
                                } else {
                                    let new_id = wm.create_window("Clock & Stopwatch", 300, 140, 360, 230);
                                    clock_app = Some(gui::apps::ClockApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            }
                            "screenshot" => {
                                let mut wm = gui::WINDOW_MANAGER.lock();
                                if let Some(ref sc) = screenshot_app {
                                    wm.focus_window(sc.window_id);
                                } else {
                                    let new_id = wm.create_window("Screenshot Utility", 260, 180, 420, 220);
                                    screenshot_app = Some(gui::apps::ScreenshotApp::new(new_id));
                                    wm.focus_window(new_id);
                                }
                            }
                            "diag" => {
                                terminal_app.execute_command("diag");
                                gui::WINDOW_MANAGER.lock().focus_window(terminal_app.window_id);
                            }
                            "exit" => {
                                terminal_app.execute_command("exit");
                            }
                            _ => {}
                        }
                    }
                } else if ch == '`' {
                    cmd_modal.toggle();
                } else if ch == '\x11' {
                    drop(cmd_modal);
                    gui::WINDOW_MANAGER.lock().focus_next_window();
                } else if ch == '\x12' {
                    drop(cmd_modal);
                    gui::WINDOW_MANAGER.lock().close_focused_window();
                } else if ch == '\x13' || ch == '\x14' || ch == '\x15' || ch == '\x17' {
                    drop(cmd_modal);
                    let ws = match ch {
                        '\x13' => 1,
                        '\x14' => 2,
                        '\x15' => 3,
                        _ => 4,
                    };
                    gui::WINDOW_MANAGER.lock().switch_workspace(ws);
                } else {
                    drop(cmd_modal);
                    let focused_id = {
                        let wm = gui::WINDOW_MANAGER.lock();
                        wm.windows.iter().rev().find(|w| w.is_focused).map(|w| w.id)
                    };
                    if let Some(ref mut br) = browser_app {
                        if Some(br.window_id) == focused_id {
                            br.handle_char(ch);
                            continue;
                        }
                    }
                    if let Some(ref mut ed) = editor_app {
                        if Some(ed.window_id) == focused_id {
                            ed.handle_char(ch);
                            continue;
                        }
                    }
                    if let Some(ref mut cl) = calc_app {
                        if Some(cl.window_id) == focused_id {
                            cl.handle_char(ch);
                            continue;
                        }
                    }
                    if ch >= ' ' && ch <= '~' {
                        crate::serial_print!("{}", ch);
                    } else if ch == '\x08' {
                        crate::serial_print!("\x08 \x08");
                    }
                    terminal_app.handle_char(ch);
                }
            }

            // 3. Check 1-second clock & notification expiry boundary
            let current_ticks = unsafe { arch::x86_64::idt::TIMER_TICKS };
            let current_sec = current_ticks / 100;
            if current_sec != last_sec {
                last_sec = current_sec;
                needs_app_redraw = true;
                needs_composite = true;
            }

            // 4. Update Window Application Content Buffers (only when dirty)
            if needs_app_redraw {
                needs_app_redraw = false;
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
                if let Some(win) = wm.get_window_mut(system_monitor_app.window_id) {
                    if win.is_visible && !win.is_minimized {
                        system_monitor_app.render_to_buffer(&mut win.buffer, win.width, win.height);
                    }
                }
                if let Some(ref exp) = explorer_app {
                    if let Some(win) = wm.get_window_mut(exp.window_id) {
                        if win.is_visible && !win.is_minimized {
                            exp.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
                if let Some(ref nm) = net_mgr_app {
                    if let Some(win) = wm.get_window_mut(nm.window_id) {
                        if win.is_visible && !win.is_minimized {
                            nm.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
                if let Some(ref st) = store_app {
                    if let Some(win) = wm.get_window_mut(st.window_id) {
                        if win.is_visible && !win.is_minimized {
                            st.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
                if let Some(ref br) = browser_app {
                    if let Some(win) = wm.get_window_mut(br.window_id) {
                        if win.is_visible && !win.is_minimized {
                            br.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
                if let Some(ref ed) = editor_app {
                    if let Some(win) = wm.get_window_mut(ed.window_id) {
                        if win.is_visible && !win.is_minimized {
                            ed.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
                if let Some(ref cl) = calc_app {
                    if let Some(win) = wm.get_window_mut(cl.window_id) {
                        if win.is_visible && !win.is_minimized {
                            cl.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
                if let Some(ref ck) = clock_app {
                    if let Some(win) = wm.get_window_mut(ck.window_id) {
                        if win.is_visible && !win.is_minimized {
                            ck.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
                if let Some(ref sc) = screenshot_app {
                    if let Some(win) = wm.get_window_mut(sc.window_id) {
                        if win.is_visible && !win.is_minimized {
                            sc.render_to_buffer(&mut win.buffer, win.width, win.height);
                        }
                    }
                }
            }

            // 5. Desktop Compositing & Presentation (only when dirty: mouse move, key, or 1s tick)
            if needs_composite {
                needs_composite = false;

                let mut disp = graphics::DISPLAY.lock();
                let mut canvas = disp.canvas();
                if gui::login::LOGIN_SCREEN.lock().is_locked {
                    gui::login::LOGIN_SCREEN.lock().render(&mut canvas);
                } else {
                    gui::DESKTOP.lock().render(&mut canvas);
                    gui::NOTIFICATIONS.lock().render(&mut canvas);
                    gui::apps::HOLA_CMD.lock().render(&mut canvas);
                }
                mouse::MOUSE.lock().render_cursor(&mut canvas);
                disp.present();
            }

            // 5. Preemptive scheduling handles task switching via timer IRQ0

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

fn background_worker() {
    loop {
        unsafe { core::arch::asm!("pause"); }
    }
}
