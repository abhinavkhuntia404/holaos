//! HOLA OS Design System 1.0 — File Manager (Files)
//! Sidebar-and-content layout with directory navigation, FAT32 persistent storage inspection,
//! and live disk capacity telemetry.

#![allow(dead_code)]
extern crate alloc;
use alloc::format;
use alloc::string::String;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use crate::graphics::font::FONT_HEIGHT;
use crate::fs::{vfs_mkdir, vfs_readdir, vfs_read_all, vfs_write_all, vfs_disk_usage, VfsNodeType};
use super::super::window::TITLEBAR_HEIGHT;

pub struct FileExplorerApp {
    pub window_id: u32,
    pub selected_nav: usize, // 0 = Home, 1 = Documents, 2 = System, 3 = Apps, 4 = Logs
}

impl FileExplorerApp {
    pub fn new(window_id: u32) -> Self {
        Self {
            window_id,
            selected_nav: 0,
        }
    }

    pub fn current_path(&self) -> &'static str {
        match self.selected_nav {
            0 => "/",
            1 => "/hola/users/default/Documents",
            2 => "/hola/system",
            3 => "/apps",
            _ => "/logs",
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);

        // Sidebar (width = 140px)
        let sidebar_w = 140;
        canvas.fill_rect(0, 0, sidebar_w, content_h, theme.secondary_surface);
        canvas.fill_rect(sidebar_w - 1, 0, 1, content_h, theme.borders);

        const NAV_ITEMS: [&str; 5] = [
            "Root (/)",
            "Documents",
            "System",
            "Applications",
            "System Logs",
        ];

        let nav_h = 30;
        for (i, name) in NAV_ITEMS.iter().enumerate() {
            let ny = 12 + (i * nav_h);
            if i == self.selected_nav {
                canvas.fill_rounded_rect(8, ny, sidebar_w - 16, 24, 4, theme.selection);
                canvas.draw_string(16, ny + 5, name, theme.accent, None);
            } else {
                canvas.draw_string(16, ny + 5, name, theme.secondary_text, None);
            }
        }

        // Storage Volume Status at bottom of sidebar
        let (total_b, used_b, free_b) = vfs_disk_usage();
        let total_kb = total_b / 1024;
        let used_kb = used_b / 1024;
        let _free_kb = free_b / 1024;
        let percent = if total_b > 0 { (used_b * 100) / total_b } else { 0 };

        let disk_y = content_h.saturating_sub(56);
        canvas.fill_rect(8, disk_y, sidebar_w - 16, 1, theme.borders);
        canvas.draw_string(12, disk_y + 6, "Disk (FAT32)", theme.primary_text, None);
        canvas.draw_string(12, disk_y + 18, &format!("{}KB/{}KB ({}%)", used_kb, total_kb, percent), theme.secondary_text, None);

        // Disk usage mini progress bar
        let bar_w = sidebar_w - 24;
        canvas.fill_rounded_rect(12, disk_y + 32, bar_w, 6, 2, theme.borders);
        let filled_w = (bar_w * (percent as usize).min(100)) / 100;
        if filled_w > 0 {
            canvas.fill_rounded_rect(12, disk_y + 32, filled_w, 6, 2, theme.accent);
        }

        // Main File List Area
        let cx = sidebar_w + 16;
        let mut cy = 12;

        let cur_path = self.current_path();
        let path_label = format!("Location: {}", cur_path);
        canvas.draw_string(cx, cy, &path_label, theme.accent, None);

        // [+ File] & [+ Dir] action buttons
        let fbtn_x = win_w.saturating_sub(152);
        canvas.fill_rounded_rect(fbtn_x, cy - 3, 64, 20, 4, theme.accent);
        canvas.draw_string(fbtn_x + 8, cy, "+ File", Color(0xFFFFFF), None);

        let dbtn_x = win_w.saturating_sub(82);
        canvas.fill_rounded_rect(dbtn_x, cy - 3, 64, 20, 4, theme.secondary_surface);
        canvas.draw_rounded_rect(dbtn_x, cy - 3, 64, 20, 4, theme.borders);
        canvas.draw_string(dbtn_x + 12, cy, "+ Dir", theme.primary_text, None);

        cy += FONT_HEIGHT + 6;
        canvas.fill_rect(cx, cy, win_w - cx - 16, 1, theme.borders);
        cy += 8;

        // Table Header
        canvas.draw_string(cx, cy, "PERMS        TYPE         SIZE    NAME", theme.secondary_text, None);
        cy += FONT_HEIGHT + 4;

        let entries = vfs_readdir(cur_path).unwrap_or_default();

        let mut row_count = 0;
        for entry in &entries {
            if row_count >= 8 {
                break;
            }
            let (type_str, perm_str) = match entry.node_type {
                VfsNodeType::Directory => ("<DIR>     ", "drwxr-xr-x"),
                VfsNodeType::RegularFile => ("FILE      ", "-rw-r--r--"),
                VfsNodeType::CharDevice => ("CHAR-DEV  ", "crw-rw----"),
                VfsNodeType::BlockDevice => ("BLOCK-DEV ", "brw-rw----"),
            };

            let row = format!("{}  {}  {:>5}B   {}", perm_str, type_str, entry.size, entry.name);
            let text_color = if entry.node_type == VfsNodeType::Directory {
                theme.accent
            } else {
                theme.primary_text
            };
            canvas.draw_string(cx, cy, &row, text_color, None);
            cy += FONT_HEIGHT + 4;
            row_count += 1;
        }

        if entries.is_empty() {
            canvas.draw_string(cx, cy, "(empty directory)", theme.secondary_text, None);
            cy += FONT_HEIGHT + 4;
        }

        cy += 8;
        canvas.fill_rect(cx, cy, win_w - cx - 16, 1, theme.borders);
        cy += 8;

        // File Content Preview Pane
        let preview_file = match self.selected_nav {
            0 => Some("/WELCOME.TXT"),
            1 => Some("/hola/users/default/Documents/NOTES.TXT"),
            _ => None,
        };

        if let Some(target) = preview_file {
            if let Ok(content) = vfs_read_all(target) {
                canvas.draw_string(cx, cy, &format!("Preview [{}]:", target), theme.accent, None);
                cy += FONT_HEIGHT + 4;
                if let Ok(preview_str) = core::str::from_utf8(&content) {
                    for line in preview_str.lines().take(4) {
                        canvas.draw_string(cx + 8, cy, line, theme.secondary_text, None);
                        cy += FONT_HEIGHT + 3;
                    }
                }
            }
        }
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize, win_w: usize) {
        if local_x < 140 && local_y >= 12 {
            let idx = (local_y - 12) / 30;
            if idx < 5 {
                self.selected_nav = idx;
            }
            return;
        }
        if local_y >= 8 && local_y <= 30 {
            let fbtn_x = win_w.saturating_sub(152);
            let dbtn_x = win_w.saturating_sub(82);
            let base = self.current_path();
            let prefix = if base == "/" { String::new() } else { String::from(base) };
            if local_x >= fbtn_x && local_x <= fbtn_x + 64 {
                let p = format!("{}/NEWFILE.TXT", prefix);
                if vfs_write_all(&p, b"Created in HOLA Files\n").is_ok() {
                    crate::gui::notify("Files", &format!("Created {}", p), crate::gui::NotifyLevel::Success);
                }
            } else if local_x >= dbtn_x && local_x <= dbtn_x + 64 {
                let p = format!("{}/NEWDIR", prefix);
                if vfs_mkdir(&p).is_ok() {
                    crate::gui::notify("Files", &format!("Created {}", p), crate::gui::NotifyLevel::Success);
                }
            }
        }
    }
}
