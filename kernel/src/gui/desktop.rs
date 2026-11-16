#![allow(unused_imports)]
//! HOLA OS Desktop Shell: Wallpaper, HOLA Bar (Taskbar), App Launcher & System Tray

use spin::Mutex;
use super::wm::WINDOW_MANAGER;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::Color;
use crate::graphics::font::FONT_HEIGHT;
use crate::graphics::{SCREEN_WIDTH, SCREEN_HEIGHT};
use crate::mouse::MouseEvent;
use crate::arch::x86_64::idt;

pub const TASKBAR_HEIGHT: usize = 40;
pub const TASKBAR_Y: usize = SCREEN_HEIGHT - TASKBAR_HEIGHT;
pub const LAUNCHER_BTN_W: usize = 90;
pub const LAUNCHER_BTN_H: usize = 32;

pub const MENU_W: usize = 220;
pub const MENU_H: usize = 185;
pub const MENU_Y: usize = TASKBAR_Y.saturating_sub(MENU_H + 5);

pub struct DesktopShell {
    pub launcher_open: bool,
}

impl DesktopShell {
    pub const fn new() -> Self {
        Self {
            launcher_open: false,
        }
    }

    pub fn render(&self, canvas: &mut Canvas) {
        // 1. Wallpaper: Rich deep slate vertical gradient with subtle accent banner
        canvas.draw_gradient_v(
            0,
            0,
            SCREEN_WIDTH,
            TASKBAR_Y,
            Color::rgb(15, 23, 42),   // #0F172A
            Color::rgb(30, 41, 59),   // #1E293B
        );

        // Elegant centered HOLA OS watermark
        let watermark_text = "HOLA OS -- Modular Monolithic x86_64";
        canvas.draw_string(
            SCREEN_WIDTH / 2 - 140,
            (TASKBAR_Y / 2) - 10,
            watermark_text,
            Color::rgb(71, 85, 105),
            None,
        );
        canvas.draw_string(
            SCREEN_WIDTH / 2 - 120,
            (TASKBAR_Y / 2) + 12,
            "Independent Desktop Operating System",
            Color::rgb(51, 65, 85),
            None,
        );

        // 2. Render all Desktop Windows (Z-Order)
        WINDOW_MANAGER.lock().render_windows(canvas);

        // 3. Render HOLA Bar (Taskbar)
        canvas.fill_rect(0, TASKBAR_Y, SCREEN_WIDTH, TASKBAR_HEIGHT, Color::BAR_BG);
        canvas.fill_rect(0, TASKBAR_Y, SCREEN_WIDTH, 1, Color::BAR_BORDER);

        // 4. HOLA Launcher Button
        let btn_x = 8;
        let btn_y = TASKBAR_Y + 4;
        let btn_bg = if self.launcher_open {
            Color::rgb(37, 99, 235) // Active Blue
        } else {
            Color::rgb(31, 41, 55)
        };
        canvas.fill_rect(btn_x, btn_y, LAUNCHER_BTN_W, LAUNCHER_BTN_H, btn_bg);
        canvas.draw_rect(btn_x, btn_y, LAUNCHER_BTN_W, LAUNCHER_BTN_H, Color::BAR_ACCENT);
        canvas.draw_string(btn_x + 16, btn_y + 8, "HOLA", Color::TEXT_PRIMARY, None);

        // 5. Running Application Buttons on Taskbar
        let mut cur_tb_x = btn_x + LAUNCHER_BTN_W + 12;
        let wm = WINDOW_MANAGER.lock();
        for win in &wm.windows {
            let tb_item_w = 140;
            if cur_tb_x + tb_item_w > SCREEN_WIDTH - 280 {
                break;
            }

            let item_bg = if win.is_focused {
                Color::rgb(31, 41, 55)
            } else {
                Color::rgb(17, 24, 39)
            };
            canvas.fill_rect(cur_tb_x, btn_y, tb_item_w, LAUNCHER_BTN_H, item_bg);
            canvas.draw_rect(cur_tb_x, btn_y, tb_item_w, LAUNCHER_BTN_H, Color::rgb(55, 65, 81));

            if win.is_focused {
                // Vibrant indicator line at bottom
                canvas.fill_rect(cur_tb_x, btn_y + LAUNCHER_BTN_H - 2, tb_item_w, 2, Color::BAR_ACCENT);
            }

            // Window title snippet
            let max_chars = 14;
            let display_title = if win.title.len() > max_chars {
                &win.title[..max_chars]
            } else {
                &win.title
            };
            let text_color = if win.is_focused { Color::TEXT_PRIMARY } else { Color::TEXT_MUTED };
            canvas.draw_string(cur_tb_x + 8, btn_y + 8, display_title, text_color, None);

            cur_tb_x += tb_item_w + 6;
        }
        drop(wm);

        // 6. System Tray on Right
        let ticks = unsafe { idt::TIMER_TICKS };
        let total_secs = ticks / 100;
        let hours = (total_secs / 3600) % 24;
        let mins = (total_secs % 3600) / 60;
        let secs = total_secs % 60;

        let mut time_str = [b'0'; 8];
        time_str[0] = b'0' + ((hours / 10) as u8);
        time_str[1] = b'0' + ((hours % 10) as u8);
        time_str[2] = b':';
        time_str[3] = b'0' + ((mins / 10) as u8);
        time_str[4] = b'0' + ((mins % 10) as u8);
        time_str[5] = b':';
        time_str[6] = b'0' + ((secs / 10) as u8);
        time_str[7] = b'0' + ((secs % 10) as u8);
        let time_formatted = core::str::from_utf8(&time_str).unwrap_or("00:00:00");

        let tray_x = SCREEN_WIDTH - 250;
        canvas.draw_string(tray_x, TASKBAR_Y + 12, "RAM: 16M/127M", Color::TEXT_MUTED, None);
        canvas.draw_string(tray_x + 120, TASKBAR_Y + 12, time_formatted, Color::ACCENT_CYAN, None);

        // 7. Render Application Launcher Menu if open
        if self.launcher_open {
            self.render_launcher_menu(canvas);
        }
    }

    fn render_launcher_menu(&self, canvas: &mut Canvas) {
        let mx = 8;
        let my = MENU_Y;

        // Elevated menu panel
        canvas.fill_rect(mx, my, MENU_W, MENU_H, Color::rgb(30, 41, 59));
        canvas.draw_rect(mx, my, MENU_W, MENU_H, Color::rgb(71, 85, 105));

        // Menu Header
        canvas.fill_rect(mx + 1, my + 1, MENU_W - 2, 28, Color::rgb(15, 23, 42));
        canvas.draw_string(mx + 12, my + 7, "HOLA Applications", Color::ACCENT_CYAN, None);

        // Menu items
        const ITEMS: [(&str, &str); 5] = [
            (">_ Terminal", "Shell & CLI tools"),
            ("*  Settings", "System configuration"),
            ("#  File Explorer", "Inspect RamFS files"),
            ("~  Diagnostics", "Run kernel self-tests"),
            ("!  Shut Down", "Power off virtual machine"),
        ];

        let item_h = 28;
        for (i, (title, _desc)) in ITEMS.iter().enumerate() {
            let item_y = my + 32 + (i * item_h);
            canvas.draw_string(mx + 14, item_y + 6, title, Color::TEXT_PRIMARY, None);
        }
    }

    pub fn handle_mouse_event(&mut self, ev: &MouseEvent) -> Option<DesktopAction> {
        let mx = ev.x;
        let my = ev.y;

        if ev.left_clicked {
            // Check Launcher Button click
            if mx >= 8 && mx < (8 + LAUNCHER_BTN_W) && my >= TASKBAR_Y && my < SCREEN_HEIGHT {
                self.launcher_open = !self.launcher_open;
                return None;
            }

            // Check Launcher Menu clicks
            if self.launcher_open {
                if mx >= 8 && mx < (8 + MENU_W) && my >= MENU_Y && my < (MENU_Y + MENU_H) {
                    let clicked_offset = my.saturating_sub(MENU_Y + 32);
                    let item_idx = clicked_offset / 28;
                    self.launcher_open = false;
                    return match item_idx {
                        0 => Some(DesktopAction::OpenTerminal),
                        1 => Some(DesktopAction::OpenSettings),
                        2 => Some(DesktopAction::OpenFileExplorer),
                        3 => Some(DesktopAction::RunDiagnostics),
                        4 => Some(DesktopAction::PowerOff),
                        _ => None,
                    };
                } else {
                    // Click outside menu closes launcher
                    self.launcher_open = false;
                }
            }

            // Check Taskbar Application Button clicks
            if my >= TASKBAR_Y && my < SCREEN_HEIGHT {
                let btn_x = 8 + LAUNCHER_BTN_W + 12;
                let mut cur_tb_x = btn_x;
                let mut clicked_win_id = None;
                let wm = WINDOW_MANAGER.lock();
                for win in &wm.windows {
                    let tb_item_w = 140;
                    if mx >= cur_tb_x && mx < (cur_tb_x + tb_item_w) {
                        clicked_win_id = Some(win.id);
                        break;
                    }
                    cur_tb_x += tb_item_w + 6;
                }
                drop(wm);

                if let Some(id) = clicked_win_id {
                    let mut wm = WINDOW_MANAGER.lock();
                    wm.focus_window(id);
                    return None;
                }
            }
        }

        // Delegate mouse event to Window Manager
        WINDOW_MANAGER.lock().handle_mouse_event(ev);
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopAction {
    OpenTerminal,
    OpenSettings,
    OpenFileExplorer,
    RunDiagnostics,
    PowerOff,
}

pub static DESKTOP: Mutex<DesktopShell> = Mutex::new(DesktopShell::new());
