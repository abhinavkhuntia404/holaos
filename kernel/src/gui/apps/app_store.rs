//! HOLA OS Design System 1.0 — HOLA Application Store (FR-1002)
//! Browse, download/install to persistent FAT32 /apps, launch Ring 3 ELF64 apps, and uninstall.

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use crate::apps_store::{
    install_catalog_app, is_installed, run_installed_app, uninstall_catalog_app, CATALOG,
};
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use crate::graphics::font::FONT_HEIGHT;
use super::super::window::TITLEBAR_HEIGHT;

pub struct AppStoreApp {
    pub window_id: u32,
    pub status_msg: String,
}

impl AppStoreApp {
    pub fn new(window_id: u32) -> Self {
        Self {
            window_id,
            status_msg: String::from("HOLA Official Repository Ready"),
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);

        // Top banner
        canvas.draw_string(18, 14, "HOLA Application Store", theme.accent, None);
        canvas.draw_string(230, 14, &self.status_msg, theme.secondary_text, None);
        canvas.fill_rect(18, 36, win_w - 36, 1, theme.borders);

        let row_h = 54usize;
        let start_y = 48usize;

        for (i, item) in CATALOG.iter().enumerate() {
            let ry = start_y + i * row_h;
            if ry + row_h > content_h {
                break;
            }

            // Card row background
            canvas.fill_rounded_rect(18, ry, win_w - 36, 46, 6, theme.secondary_surface);
            canvas.draw_rounded_rect(18, ry, win_w - 36, 46, 6, theme.borders);

            // Title + version
            let title = format!("{}  v{}", item.name, item.version);
            canvas.draw_string(30, ry + 8, &title, theme.primary_text, None);
            canvas.draw_string(30, ry + 8 + FONT_HEIGHT + 4, item.description, theme.secondary_text, None);

            let installed = is_installed(item.filename);
            if installed {
                // [Launch] button
                let lx = win_w - 196;
                canvas.fill_rounded_rect(lx, ry + 10, 76, 26, 6, theme.success);
                canvas.draw_string(lx + 14, ry + 16, "Launch", Color(0xFFFFFF), None);

                // [Remove] button
                let rx = win_w - 110;
                canvas.fill_rounded_rect(rx, ry + 10, 76, 26, 6, theme.error);
                canvas.draw_string(rx + 14, ry + 16, "Remove", Color(0xFFFFFF), None);
            } else {
                // [Download] button
                let dx = win_w - 134;
                canvas.fill_rounded_rect(dx, ry + 10, 100, 26, 6, theme.accent);
                canvas.draw_string(dx + 18, ry + 16, "Download", Color(0xFFFFFF), None);
            }
        }
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize, win_w: usize) {
        let row_h = 54usize;
        let start_y = 48usize;
        if local_y < start_y {
            return;
        }
        let idx = (local_y - start_y) / row_h;
        if idx >= CATALOG.len() {
            return;
        }
        let ry = start_y + idx * row_h;
        if local_y < ry + 8 || local_y > ry + 40 {
            return;
        }

        let item = &CATALOG[idx];
        let installed = is_installed(item.filename);
        if installed {
            let lx = win_w.saturating_sub(196);
            let rx = win_w.saturating_sub(110);
            if local_x >= lx && local_x <= lx + 76 {
                self.status_msg = match run_installed_app(item.id) {
                    Ok(pid) => format!("Launched {} (PID {})", item.name, pid),
                    Err(e) => format!("Error: {}", e),
                };
            } else if local_x >= rx && local_x <= rx + 76 {
                self.status_msg = match uninstall_catalog_app(item.id) {
                    Ok(msg) => msg,
                    Err(e) => format!("Error: {}", e),
                };
            }
        } else {
            let dx = win_w.saturating_sub(134);
            if local_x >= dx && local_x <= dx + 100 {
                self.status_msg = match install_catalog_app(item.id) {
                    Ok(msg) => msg,
                    Err(e) => format!("Error: {}", e),
                };
            }
        }
    }
}
