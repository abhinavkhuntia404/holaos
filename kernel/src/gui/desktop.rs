//! HOLA OS Design System 1.0 — Desktop Shell
//! Implements Top System Bar (28px), Bottom Floating Dock (58px), Understated Surface, Launcher, and Context Menu.

#![allow(unused_imports)]
#![allow(dead_code)]
use spin::Mutex;
use super::wm::{WINDOW_MANAGER, TOP_BAR_HEIGHT};
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color, ThemeMode, toggle_theme};
use crate::graphics::font::FONT_HEIGHT;
use crate::graphics::{SCREEN_WIDTH, SCREEN_HEIGHT};
use crate::mouse::MouseEvent;
use crate::arch::x86_64::idt;

pub const DOCK_W: usize = 540;
pub const DOCK_H: usize = 56;
pub const DOCK_X: usize = (SCREEN_WIDTH - DOCK_W) / 2;
pub const DOCK_Y: usize = SCREEN_HEIGHT - DOCK_H - 10; // Floating 10px above bottom = 702
pub const DOCK_RADIUS: usize = 8;

pub const LAUNCHER_W: usize = 240;
pub const LAUNCHER_H: usize = 350;
pub const LAUNCHER_X: usize = DOCK_X;
pub const LAUNCHER_Y: usize = DOCK_Y.saturating_sub(LAUNCHER_H + 8);

pub const CONTEXT_MENU_W: usize = 180;
pub const CONTEXT_MENU_H: usize = 170;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopAction {
    OpenTerminal,
    OpenSettings,
    OpenFileExplorer,
    OpenSystemMonitor,
    OpenNetworkManager,
    OpenAppStore,
    OpenBrowser,
    OpenTextEditor,
    OpenCalculator,
    OpenHolaCommand,
    ToggleTheme,
    LockScreen,
    Restart,
    PowerOff,
}

pub struct DesktopShell {
    pub launcher_open: bool,
    pub context_menu_open: bool,
    pub quick_settings_open: bool,
    pub power_menu_open: bool,
    pub context_menu_x: usize,
    pub context_menu_y: usize,
}

impl DesktopShell {
    pub const fn new() -> Self {
        Self {
            launcher_open: false,
            context_menu_open: false,
            quick_settings_open: false,
            power_menu_open: false,
            context_menu_x: 0,
            context_menu_y: 0,
        }
    }

    pub fn render(&self, canvas: &mut Canvas) {
        let theme = current_theme();

        // 1. Desktop Surface: Architectural Light-First Wallpaper
        canvas.clear(theme.desktop_bg);

        // Subtle architectural folded-paper facets & signature cobalt accent line
        canvas.draw_line(248, 120, 248, (SCREEN_HEIGHT - 100) as isize, theme.accent);
        canvas.draw_line(249, 120, 249, (SCREEN_HEIGHT - 100) as isize, theme.accent);
        canvas.draw_line(248, 120, 620, 340, theme.borders);
        canvas.draw_line(620, 340, SCREEN_WIDTH as isize, 180, theme.borders);
        canvas.draw_line(248, (SCREEN_HEIGHT - 100) as isize, 580, 480, theme.borders);
        canvas.draw_line(580, 480, SCREEN_WIDTH as isize, 620, theme.borders);

        // Desktop Left-Column Shortcut Cards
        const SHORTCUTS: [&str; 3] = ["Root /", "Notes", "Store"];
        for (i, label) in SHORTCUTS.iter().enumerate() {
            let sx = 24usize;
            let sy = 54 + i * 76;
            canvas.fill_rounded_rect(sx, sy, 68, 60, 8, theme.primary_surface);
            canvas.draw_rounded_rect(sx, sy, 68, 60, 8, theme.borders);
            canvas.fill_rounded_rect(sx + 22, sy + 12, 24, 18, 4, theme.selection);
            let tx = sx + (68usize.saturating_sub(label.len() * 8)) / 2;
            canvas.draw_string(tx, sy + 36, label, theme.primary_text, None);
        }

        // Top-Right System Telemetry Card (HOLA-X64-01)
        let card_w = 210usize;
        let card_h = 84usize;
        let card_x = SCREEN_WIDTH - card_w - 20;
        let card_y = 44usize;
        canvas.fill_rounded_rect(card_x, card_y, card_w, card_h, 8, theme.primary_surface);
        canvas.draw_rounded_rect(card_x, card_y, card_w, card_h, 8, theme.borders);
        canvas.draw_string(card_x + 12, card_y + 10, "HOLA-X64-01", theme.primary_text, None);
        canvas.fill_circle(card_x + card_w - 16, card_y + 16, 4, theme.success);

        let total_mb = (crate::memory::PMM.lock().total_frames() * 4) / 1024;
        let used_mb = (crate::memory::PMM.lock().allocated_frames() * 4) / 1024;
        let mem_line = alloc::format!("Memory  {} / {} MiB", used_mb, total_mb);
        canvas.draw_string(card_x + 12, card_y + 34, &mem_line, theme.secondary_text, None);

        let ticks = unsafe { idt::TIMER_TICKS } / 100;
        let up_line = alloc::format!("Uptime  {:02}:{:02}:{:02}", (ticks / 3600) % 24, (ticks % 3600) / 60, ticks % 60);
        canvas.draw_string(card_x + 12, card_y + 56, &up_line, theme.secondary_text, None);

        // 2. Render Windows (Z-Order)
        WINDOW_MANAGER.lock().render_windows(canvas);

        // 3. Top System Bar (28px height)
        self.render_top_bar(canvas);

        // 4. Bottom Floating Dock (56px height, rounded 8px)
        self.render_dock(canvas);

        // 5. Application Launcher Menu (if open)
        if self.launcher_open {
            self.render_launcher(canvas);
        }

        // 6. Desktop Context Menu (if open)
        if self.context_menu_open {
            self.render_context_menu(canvas);
        }

        // 7. Quick Settings & Notification Centre Popover (if open)
        if self.quick_settings_open {
            self.render_quick_settings(canvas);
        }

        // 8. Power Menu Modal (if open)
        if self.power_menu_open {
            self.render_power_menu(canvas);
        }
    }

    fn render_top_bar(&self, canvas: &mut Canvas) {
        let theme = current_theme();

        // Top bar surface and bottom 1px border
        canvas.fill_rect(0, 0, SCREEN_WIDTH, TOP_BAR_HEIGHT, theme.primary_surface);
        canvas.fill_rect(0, TOP_BAR_HEIGHT - 1, SCREEN_WIDTH, 1, theme.borders);

        // Left: HOLA Brand + Workspace Pill + Active Window Title
        canvas.draw_string(14, 6, "HOLA", theme.accent, None);

        let wm = WINDOW_MANAGER.lock();
        let ws = wm.active_workspace;
        let active_title = wm.windows.iter().rev()
            .find(|w| w.is_focused && !w.is_minimized && w.workspace == ws)
            .map(|w| w.title.clone());
        drop(wm);

        canvas.fill_rounded_rect(58, 4, 92, 20, 4, theme.selection);
        let ws_label = alloc::format!("WS {} Core", ws);
        canvas.draw_string(66, 6, &ws_label, theme.accent, None);

        let title_to_draw = active_title.as_deref().unwrap_or("Desktop");
        canvas.draw_string(162, 6, title_to_draw, theme.primary_text, None);

        // Right side indicators: Theme pill, RAM status, Live Clock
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

        let theme_label = match theme.mode {
            ThemeMode::Dark => "[Theme: Dark]",
            ThemeMode::Light => "[Theme: Light]",
        };

        // Theme toggle button
        let theme_btn_x = SCREEN_WIDTH - 340;
        canvas.draw_string(theme_btn_x, 6, theme_label, theme.accent, None);

        // Network status pill (live from HOLA NetworkStack)
        let net_badge = crate::net::net_status_badge();
        let net_x = SCREEN_WIDTH - 235;
        canvas.draw_string(net_x, 6, &net_badge, theme.secondary_text, None);

        // Live Uptime Clock
        let clock_x = SCREEN_WIDTH - 110;
        canvas.draw_string(clock_x, 6, time_formatted, theme.primary_text, None);
    }

    fn render_dock(&self, canvas: &mut Canvas) {
        let theme = current_theme();

        // Floating dock background card with 8px radius
        canvas.fill_rounded_rect(DOCK_X, DOCK_Y, DOCK_W, DOCK_H, DOCK_RADIUS, theme.primary_surface);
        canvas.draw_rounded_rect(DOCK_X, DOCK_Y, DOCK_W, DOCK_H, DOCK_RADIUS, theme.borders);

        // Dock Items: Launcher [HOLA], Files, Terminal, Web, Store, Settings, Monitor
        const DOCK_ITEMS: [&str; 7] = ["HOLA", "Files", "Terminal", "Web", "Store", "Settings", "Monitor"];
        let item_w = DOCK_W / DOCK_ITEMS.len();

        let wm = WINDOW_MANAGER.lock();

        for (i, name) in DOCK_ITEMS.iter().enumerate() {
            let ix = DOCK_X + (i * item_w);

            // Check if this app has an open window
            let (is_running, is_focused) = match *name {
                "Terminal" => {
                    let w_opt = wm.windows.iter().find(|w| w.title.contains("Terminal"));
                    (w_opt.is_some(), w_opt.map_or(false, |w| w.is_focused))
                }
                "Web" => {
                    let w_opt = wm.windows.iter().find(|w| w.title.contains("Browser"));
                    (w_opt.is_some(), w_opt.map_or(false, |w| w.is_focused))
                }
                "Store" => {
                    let w_opt = wm.windows.iter().find(|w| w.title.contains("Store"));
                    (w_opt.is_some(), w_opt.map_or(false, |w| w.is_focused))
                }
                "Settings" => {
                    let w_opt = wm.windows.iter().find(|w| w.title.contains("Settings"));
                    (w_opt.is_some(), w_opt.map_or(false, |w| w.is_focused))
                }
                "Files" => {
                    let w_opt = wm.windows.iter().find(|w| w.title.contains("Files") || w.title.contains("Explorer"));
                    (w_opt.is_some(), w_opt.map_or(false, |w| w.is_focused))
                }
                "Monitor" => {
                    let w_opt = wm.windows.iter().find(|w| w.title.contains("Monitor"));
                    (w_opt.is_some(), w_opt.map_or(false, |w| w.is_focused))
                }
                _ => (false, false),
            };

            // Text item
            let text_color = if is_focused {
                theme.accent
            } else if is_running {
                theme.primary_text
            } else {
                theme.secondary_text
            };

            let text_x = ix + ((item_w - (name.len() * 8)) / 2);
            canvas.draw_string(text_x, DOCK_Y + 18, name, text_color, None);

            // Active indicator dot
            if is_running {
                let dot_x = ix + (item_w / 2);
                let dot_y = DOCK_Y + DOCK_H - 8;
                let dot_color = if is_focused { theme.accent } else { theme.secondary_text };
                canvas.fill_circle(dot_x, dot_y, 2, dot_color);
            }
        }
    }

    fn render_launcher(&self, canvas: &mut Canvas) {
        let theme = current_theme();

        canvas.fill_rounded_rect(LAUNCHER_X, LAUNCHER_Y, LAUNCHER_W, LAUNCHER_H, 8, theme.secondary_surface);
        canvas.draw_rounded_rect(LAUNCHER_X, LAUNCHER_Y, LAUNCHER_W, LAUNCHER_H, 8, theme.borders);

        // Search bar header
        canvas.fill_rounded_rect(LAUNCHER_X + 8, LAUNCHER_Y + 8, LAUNCHER_W - 16, 28, 4, theme.primary_surface);
        canvas.draw_rounded_rect(LAUNCHER_X + 8, LAUNCHER_Y + 8, LAUNCHER_W - 16, 28, 4, theme.borders);
        canvas.draw_string(LAUNCHER_X + 16, LAUNCHER_Y + 14, "Search applications...", theme.secondary_text, None);

        const ITEMS: [&str; 10] = [
            ">_ Terminal",
            "*  Settings",
            "#  Files",
            "~  System Monitor",
            "@  Network Manager",
            "+  App Store",
            "=  Web Browser",
            "E  Text Editor",
            "C  Calculator",
            "!  Shut Down",
        ];

        let item_h = 28;
        for (i, title) in ITEMS.iter().enumerate() {
            let iy = LAUNCHER_Y + 44 + (i * item_h);
            canvas.draw_string(LAUNCHER_X + 16, iy + 6, title, theme.primary_text, None);
        }
    }

    fn render_context_menu(&self, canvas: &mut Canvas) {
        let theme = current_theme();
        let mx = self.context_menu_x;
        let my = self.context_menu_y;

        canvas.fill_rounded_rect(mx, my, CONTEXT_MENU_W, CONTEXT_MENU_H, 6, theme.secondary_surface);
        canvas.draw_rounded_rect(mx, my, CONTEXT_MENU_W, CONTEXT_MENU_H, 6, theme.borders);

        const MENU_OPTIONS: [&str; 6] = [
            "Toggle Theme",
            "HOLA Command",
            "Open Terminal",
            "Open Settings",
            "System Monitor",
            "Shut Down",
        ];

        let item_h = 26;
        for (i, title) in MENU_OPTIONS.iter().enumerate() {
            let iy = my + 4 + (i * item_h);
            canvas.draw_string(mx + 12, iy + 5, title, theme.primary_text, None);
        }
    }

    fn render_quick_settings(&self, canvas: &mut Canvas) {
        let theme = current_theme();
        let px = SCREEN_WIDTH - 290;
        let py = TOP_BAR_HEIGHT + 8;
        let pw = 276usize;
        let ph = 248usize;

        canvas.fill_rounded_rect(px, py, pw, ph, 8, theme.primary_surface);
        canvas.draw_rounded_rect(px, py, pw, ph, 8, theme.borders);

        canvas.draw_string(px + 14, py + 12, "Quick Settings", theme.accent, None);

        // Toggle Theme button
        canvas.fill_rounded_rect(px + 14, py + 36, 118, 28, 6, theme.secondary_surface);
        canvas.draw_string(px + 22, py + 43, "Toggle Theme", theme.primary_text, None);

        // Do Not Disturb toggle
        let dnd = super::NOTIFICATIONS.lock().do_not_disturb;
        canvas.fill_rounded_rect(px + 140, py + 36, 122, 28, 6, if dnd { theme.accent } else { theme.secondary_surface });
        canvas.draw_string(px + 150, py + 43, if dnd { "DND: ON" } else { "DND: OFF" }, if dnd { Color::WHITE } else { theme.primary_text }, None);

        // Audio Chime & Power Menu
        canvas.fill_rounded_rect(px + 14, py + 72, 118, 28, 6, theme.secondary_surface);
        canvas.draw_string(px + 26, py + 79, "Test Audio", theme.primary_text, None);

        canvas.fill_rounded_rect(px + 140, py + 72, 122, 28, 6, theme.error);
        canvas.draw_string(px + 154, py + 79, "Power Menu", Color::WHITE, None);

        canvas.fill_rect(px + 14, py + 110, pw - 28, 1, theme.borders);
        canvas.draw_string(px + 14, py + 118, "Notification Centre", theme.secondary_text, None);

        let hist = super::NOTIFICATIONS.lock().history.clone();
        let mut ny = py + 140;
        for n in hist.iter().rev().take(4) {
            let line = alloc::format!("{}: {}", n.title, n.body);
            let short: alloc::string::String = line.chars().take(31).collect();
            canvas.draw_string(px + 14, ny, &short, theme.primary_text, None);
            ny += 22;
        }
        if hist.is_empty() {
            canvas.draw_string(px + 14, ny, "(no notifications)", theme.secondary_text, None);
        }
    }

    fn render_power_menu(&self, canvas: &mut Canvas) {
        let theme = current_theme();
        let mw = 280usize;
        let mh = 188usize;
        let mx = (SCREEN_WIDTH - mw) / 2;
        let my = (SCREEN_HEIGHT - mh) / 2;

        canvas.fill_rounded_rect(mx, my, mw, mh, 8, theme.primary_surface);
        canvas.draw_rounded_rect(mx, my, mw, mh, 8, theme.accent);
        canvas.draw_string(mx + 20, my + 16, "HOLA OS Power Options", theme.primary_text, None);

        const BTNS: [&str; 3] = ["Lock Session", "Restart OS", "Shut Down"];
        for (i, label) in BTNS.iter().enumerate() {
            let by = my + 48 + i * 42;
            let bg = if i == 2 { theme.error } else { theme.secondary_surface };
            let fg = if i == 2 { Color::WHITE } else { theme.primary_text };
            canvas.fill_rounded_rect(mx + 20, by, mw - 40, 32, 6, bg);
            canvas.draw_string(mx + 84, by + 9, label, fg, None);
        }
    }

    pub fn handle_mouse_event(&mut self, ev: &MouseEvent) -> Option<DesktopAction> {
        let mx = ev.x;
        let my = ev.y;

        // Right-Click: Open Desktop Context Menu
        if ev.right_clicked {
            // If click is not inside windows or dock, open context menu
            let wm = WINDOW_MANAGER.lock();
            let on_window = wm.windows.iter().any(|w| w.contains_point(mx as isize, my as isize));
            let on_dock = mx >= DOCK_X && mx < (DOCK_X + DOCK_W) && my >= DOCK_Y && my < (DOCK_Y + DOCK_H);
            let on_top_bar = my < TOP_BAR_HEIGHT;

            if !on_window && !on_dock && !on_top_bar {
                self.context_menu_open = true;
                self.context_menu_x = mx.min(SCREEN_WIDTH - CONTEXT_MENU_W - 8);
                self.context_menu_y = my.min(SCREEN_HEIGHT - CONTEXT_MENU_H - 8);
                self.launcher_open = false;
                return None;
            }
        }

        // Left-Click Dispatch
        if ev.left_clicked {
            // 0. Power Menu Modal Clicks
            if self.power_menu_open {
                let mw = 280usize;
                let mh = 188usize;
                let p_x = (SCREEN_WIDTH - mw) / 2;
                let p_y = (SCREEN_HEIGHT - mh) / 2;
                if mx >= p_x + 20 && mx <= p_x + mw - 20 {
                    for i in 0..3 {
                        let by = p_y + 48 + i * 42;
                        if my >= by && my <= by + 32 {
                            self.power_menu_open = false;
                            return match i {
                                0 => Some(DesktopAction::LockScreen),
                                1 => Some(DesktopAction::Restart),
                                _ => Some(DesktopAction::PowerOff),
                            };
                        }
                    }
                }
                self.power_menu_open = false;
                return None;
            }

            // 0.5 Quick Settings Popover Clicks
            if self.quick_settings_open {
                let px = SCREEN_WIDTH - 290;
                let py = TOP_BAR_HEIGHT + 8;
                if mx >= px && mx <= px + 276 && my >= py && my <= py + 248 {
                    if my >= py + 36 && my <= py + 64 {
                        if mx >= px + 14 && mx <= px + 132 {
                            toggle_theme();
                            return Some(DesktopAction::ToggleTheme);
                        } else if mx >= px + 140 && mx <= px + 262 {
                            let mut n = super::NOTIFICATIONS.lock();
                            n.do_not_disturb = !n.do_not_disturb;
                            return None;
                        }
                    } else if my >= py + 72 && my <= py + 100 {
                        if mx >= px + 14 && mx <= px + 132 {
                            crate::arch::x86_64::speaker::chime();
                            return None;
                        } else if mx >= px + 140 && mx <= px + 262 {
                            self.quick_settings_open = false;
                            self.power_menu_open = true;
                            return None;
                        }
                    }
                    return None;
                }
                self.quick_settings_open = false;
            }

            // 1. Context Menu Clicks
            if self.context_menu_open {
                let cm_x = self.context_menu_x;
                let cm_y = self.context_menu_y;
                if mx >= cm_x && mx < (cm_x + CONTEXT_MENU_W) && my >= cm_y && my < (cm_y + CONTEXT_MENU_H) {
                    let item_idx = (my - cm_y - 4) / 26;
                    self.context_menu_open = false;
                    return match item_idx {
                        0 => Some(DesktopAction::ToggleTheme),
                        1 => Some(DesktopAction::OpenHolaCommand),
                        2 => Some(DesktopAction::OpenTerminal),
                        3 => Some(DesktopAction::OpenSettings),
                        4 => Some(DesktopAction::OpenSystemMonitor),
                        5 => Some(DesktopAction::PowerOff),
                        _ => None,
                    };
                }
                self.context_menu_open = false;
            }

            // 2. Top Bar Clicks (Workspace pill, Theme toggle, Network, Clock/QuickSettings)
            if my < TOP_BAR_HEIGHT {
                let theme_btn_x = SCREEN_WIDTH - 340;
                let net_x = SCREEN_WIDTH - 235;
                let clock_x = SCREEN_WIDTH - 115;
                if mx >= 58 && mx <= 150 {
                    let mut wm = WINDOW_MANAGER.lock();
                    let next_ws = (wm.active_workspace % 4) + 1;
                    wm.switch_workspace(next_ws);
                    return None;
                } else if mx >= theme_btn_x && mx < (theme_btn_x + 100) {
                    toggle_theme();
                    return Some(DesktopAction::ToggleTheme);
                } else if mx >= net_x && mx < clock_x {
                    return Some(DesktopAction::OpenNetworkManager);
                } else if mx >= clock_x {
                    self.quick_settings_open = !self.quick_settings_open;
                    self.launcher_open = false;
                    return None;
                }
            }

            // 3. Launcher Menu Clicks
            if self.launcher_open {
                if mx >= LAUNCHER_X && mx < (LAUNCHER_X + LAUNCHER_W) && my >= LAUNCHER_Y && my < (LAUNCHER_Y + LAUNCHER_H) {
                    if my >= (LAUNCHER_Y + 8) && my < (LAUNCHER_Y + 40) {
                        self.launcher_open = false;
                        return Some(DesktopAction::OpenHolaCommand);
                    } else if my >= (LAUNCHER_Y + 44) {
                        let item_idx = (my - (LAUNCHER_Y + 44)) / 28;
                        self.launcher_open = false;
                        return match item_idx {
                            0 => Some(DesktopAction::OpenTerminal),
                            1 => Some(DesktopAction::OpenSettings),
                            2 => Some(DesktopAction::OpenFileExplorer),
                            3 => Some(DesktopAction::OpenSystemMonitor),
                            4 => Some(DesktopAction::OpenNetworkManager),
                            5 => Some(DesktopAction::OpenAppStore),
                            6 => Some(DesktopAction::OpenBrowser),
                            7 => Some(DesktopAction::OpenTextEditor),
                            8 => Some(DesktopAction::OpenCalculator),
                            9 => Some(DesktopAction::PowerOff),
                            _ => None,
                        };
                    }
                } else {
                    self.launcher_open = false;
                }
            }

            // 4. Bottom Dock Clicks
            if mx >= DOCK_X && mx < (DOCK_X + DOCK_W) && my >= DOCK_Y && my < (DOCK_Y + DOCK_H) {
                let item_w = DOCK_W / 7;
                let item_idx = (mx - DOCK_X) / item_w;
                return match item_idx {
                    0 => {
                        self.launcher_open = !self.launcher_open;
                        None
                    }
                    1 => Some(DesktopAction::OpenFileExplorer),
                    2 => Some(DesktopAction::OpenTerminal),
                    3 => Some(DesktopAction::OpenBrowser),
                    4 => Some(DesktopAction::OpenAppStore),
                    5 => Some(DesktopAction::OpenSettings),
                    6 => Some(DesktopAction::OpenSystemMonitor),
                    _ => None,
                };
            }

            // 5. Desktop Left-Column Shortcut Cards
            let wm_empty = !WINDOW_MANAGER.lock().windows.iter().any(|w| w.contains_point(mx as isize, my as isize));
            if wm_empty && mx >= 24 && mx <= 92 {
                if my >= 54 && my <= 114 {
                    return Some(DesktopAction::OpenFileExplorer);
                } else if my >= 130 && my <= 190 {
                    return Some(DesktopAction::OpenTextEditor);
                } else if my >= 206 && my <= 266 {
                    return Some(DesktopAction::OpenAppStore);
                }
            }
        }

        // Delegate to Window Manager for window dragging/focusing
        WINDOW_MANAGER.lock().handle_mouse_event(ev);
        None
    }
}

pub static DESKTOP: Mutex<DesktopShell> = Mutex::new(DesktopShell::new());
