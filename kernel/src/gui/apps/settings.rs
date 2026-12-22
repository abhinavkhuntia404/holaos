//! HOLA OS Design System 1.0 — Settings Application
//! Sidebar-and-content layout with live Appearance, Display, System, Input, and About categories.

#![allow(dead_code)]
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color, ThemeMode, toggle_theme};
use crate::graphics::font::FONT_HEIGHT;
use super::super::window::TITLEBAR_HEIGHT;

pub struct SettingsApp {
    pub window_id: u32,
    pub selected_tab: usize, // 0 = Appearance, 1 = Display, 2 = System, 3 = Input, 4 = About
}

impl SettingsApp {
    pub fn new(window_id: u32) -> Self {
        Self {
            window_id,
            selected_tab: 0,
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);

        // Sidebar (width = 150px)
        let sidebar_w = 150;
        canvas.fill_rect(0, 0, sidebar_w, content_h, theme.secondary_surface);
        canvas.fill_rect(sidebar_w - 1, 0, 1, content_h, theme.borders);

        const TABS: [&str; 5] = ["Appearance", "Display", "System", "Input", "About HOLA"];

        let tab_h = 36;
        for (i, name) in TABS.iter().enumerate() {
            let ty = 12 + (i * tab_h);
            if i == self.selected_tab {
                // Active selection pill
                canvas.fill_rounded_rect(8, ty, sidebar_w - 16, 28, 4, theme.selection);
                canvas.draw_string(20, ty + 6, name, theme.accent, None);
            } else {
                canvas.draw_string(20, ty + 6, name, theme.secondary_text, None);
            }
        }

        // Main Content Area
        let cx = sidebar_w + 24;
        let mut cy = 16;

        match self.selected_tab {
            0 => {
                // Appearance Category
                canvas.draw_string(cx, cy, "Appearance & Themes", theme.primary_text, None);
                cy += FONT_HEIGHT + 8;
                canvas.fill_rect(cx, cy, win_w - cx - 24, 1, theme.borders);
                cy += 14;

                let mode_str = match theme.mode {
                    ThemeMode::Dark => "Dark Mode (Active)",
                    ThemeMode::Light => "Light Mode (Active)",
                };
                canvas.draw_string(cx, cy, mode_str, theme.accent, None);
                cy += FONT_HEIGHT + 14;

                // Visual theme preview card
                canvas.fill_rounded_rect(cx, cy, 140, 60, 6, theme.secondary_surface);
                canvas.draw_rounded_rect(cx, cy, 140, 60, 6, theme.borders);
                canvas.draw_string(cx + 12, cy + 12, "Theme Switcher", theme.primary_text, None);
                canvas.draw_string(cx + 12, cy + 32, "Click Top Bar [L/D]", theme.secondary_text, None);

                cy += 80;
                canvas.draw_string(cx, cy, "Primary Accent: Muted Blue (#6D9DCA / #4779A8)", theme.secondary_text, None);
                cy += FONT_HEIGHT + 4;
                canvas.draw_string(cx, cy, "Spacing System: 8-Pixel Grid Layout", theme.secondary_text, None);
            }
            1 => {
                // Display Category
                canvas.draw_string(cx, cy, "Display & Framebuffer", theme.primary_text, None);
                cy += FONT_HEIGHT + 8;
                canvas.fill_rect(cx, cy, win_w - cx - 24, 1, theme.borders);
                cy += 14;

                canvas.draw_string(cx, cy, "Resolution: 1024 x 768 pixels", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Color Depth: 32-bit True Color (ARGB8888)", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Display Driver: Bochs Graphics Adapter (BGA)", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "LFB Address: 0xFD000000 (PCI BAR0 Physical)", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Double Buffering: 3.14 MiB Dedicated Back Buffer", theme.primary_text, None);
            }
            2 => {
                // System Category
                canvas.draw_string(cx, cy, "System Architecture", theme.primary_text, None);
                cy += FONT_HEIGHT + 8;
                canvas.fill_rect(cx, cy, win_w - cx - 24, 1, theme.borders);
                cy += 14;

                canvas.draw_string(cx, cy, "Architecture: x86_64 Long Mode (64-bit)", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Kernel: HOLA Modular Monolithic (Rust + C + ASM)", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Physical RAM: 127 MiB Total Memory Pool", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Kernel Heap: 16 MiB Locked Linked-List Allocator", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Frame Allocator: 4KB Bitmap PMM (23,296 Frames)", theme.primary_text, None);
            }
            3 => {
                // Input Category
                canvas.draw_string(cx, cy, "Input Devices", theme.primary_text, None);
                cy += FONT_HEIGHT + 8;
                canvas.fill_rect(cx, cy, win_w - cx - 24, 1, theme.borders);
                cy += 14;

                canvas.draw_string(cx, cy, "Keyboard: AT/PS2 Scancode Controller (IRQ1)", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Mouse: PS/2 3-Byte Packet Controller (IRQ12)", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Timer: Intel 8254 PIT calibrated at 100 Hz (IRQ0)", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Serial Debugging: 16550A UART COM1 (0x3F8)", theme.primary_text, None);
            }
            _ => {
                // About HOLA
                canvas.draw_string(cx, cy, "About HOLA OS", theme.primary_text, None);
                cy += FONT_HEIGHT + 8;
                canvas.fill_rect(cx, cy, win_w - cx - 24, 1, theme.borders);
                cy += 14;

                canvas.draw_string(cx, cy, "HOLA Operating System", theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Version: 1.0 (Design System 1.0)", theme.accent, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Human-Oriented Learning Architecture", theme.secondary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, "Built from the kernel up.", theme.primary_text, None);
            }
        }
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize) {
        if local_x < 150 && local_y >= 12 {
            let tab_idx = (local_y - 12) / 36;
            if tab_idx < 5 {
                self.selected_tab = tab_idx;
            }
        }
    }
}
