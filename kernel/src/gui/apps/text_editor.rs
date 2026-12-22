//! HOLA OS Design System 1.0 — Native Text Editor (FR-808)
//! Persistent FAT32 file editing, keyboard input, Ctrl+C / Ctrl+V clipboard support,
//! and one-click Save to /hola/users/default/Documents/NOTES.TXT.

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use crate::fs::{vfs_read_all, vfs_write_all};
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use crate::graphics::font::FONT_HEIGHT;
use super::super::window::TITLEBAR_HEIGHT;

pub struct TextEditorApp {
    pub window_id: u32,
    pub file_path: String,
    pub lines: Vec<String>,
    pub status_msg: String,
}

impl TextEditorApp {
    pub fn new(window_id: u32) -> Self {
        let mut app = Self {
            window_id,
            file_path: String::from("/hola/users/default/Documents/NOTES.TXT"),
            lines: Vec::new(),
            status_msg: String::from("Loaded"),
        };
        app.open_file("/hola/users/default/Documents/NOTES.TXT");
        app
    }

    pub fn open_file(&mut self, path: &str) {
        self.file_path = String::from(path);
        self.lines.clear();
        match vfs_read_all(path) {
            Ok(bytes) => {
                if let Ok(text) = core::str::from_utf8(&bytes) {
                    for l in text.lines() {
                        self.lines.push(String::from(l));
                    }
                }
                if self.lines.is_empty() {
                    self.lines.push(String::new());
                }
                self.status_msg = format!("Opened {} ({} B)", path, bytes.len());
            }
            Err(_) => {
                self.lines.push(String::new());
                self.status_msg = format!("New buffer: {}", path);
            }
        }
    }

    pub fn save_file(&mut self) {
        let mut content = String::new();
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 {
                content.push('\n');
            }
            content.push_str(l);
        }
        content.push('\n');
        match vfs_write_all(&self.file_path, content.as_bytes()) {
            Ok(_) => {
                self.status_msg = format!("Saved {} ({} B)", self.file_path, content.len());
                crate::gui::notify("Text Editor", &format!("Saved {}", self.file_path), crate::gui::NotifyLevel::Success);
            }
            Err(e) => {
                self.status_msg = format!("Save error: {}", e);
            }
        }
    }

    pub fn handle_char(&mut self, ch: char) {
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        match ch {
            '\r' | '\n' => {
                if self.lines.len() < 18 {
                    self.lines.push(String::new());
                }
            }
            '\x08' | '\x7F' => {
                let num_lines = self.lines.len();
                if let Some(last) = self.lines.last_mut() {
                    if last.is_empty() && num_lines > 1 {
                        self.lines.pop();
                    } else {
                        last.pop();
                    }
                }
            }
            '\x03' => {
                // Ctrl+C: copy last line
                if let Some(last) = self.lines.last() {
                    let txt = last.clone();
                    crate::gui::copy_text(&txt);
                    self.status_msg = String::from("Copied line to clipboard");
                }
            }
            '\x16' => {
                // Ctrl+V: paste into current line
                let pasted = crate::gui::paste_text();
                if let Some(last) = self.lines.last_mut() {
                    for p in pasted.chars() {
                        if p >= ' ' && p <= '~' && last.len() < 64 {
                            last.push(p);
                        }
                    }
                    self.status_msg = String::from("Pasted from clipboard");
                }
            }
            c => {
                if c >= ' ' && c <= '~' {
                    if let Some(last) = self.lines.last_mut() {
                        if last.len() < 64 {
                            last.push(c);
                        }
                    }
                }
            }
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);

        // Toolbar
        canvas.fill_rect(0, 0, win_w, 40, theme.secondary_surface);
        canvas.fill_rect(0, 40, win_w, 1, theme.borders);

        // [Save]
        canvas.fill_rounded_rect(10, 6, 62, 28, 6, theme.accent);
        canvas.draw_string(24, 13, "Save", Color(0xFFFFFF), None);

        // [Clear]
        canvas.fill_rounded_rect(80, 6, 64, 28, 6, theme.primary_surface);
        canvas.draw_rounded_rect(80, 6, 64, 28, 6, theme.borders);
        canvas.draw_string(92, 13, "Clear", theme.primary_text, None);

        // [Paste]
        canvas.fill_rounded_rect(152, 6, 64, 28, 6, theme.primary_surface);
        canvas.draw_rounded_rect(152, 6, 64, 28, 6, theme.borders);
        canvas.draw_string(164, 13, "Paste", theme.primary_text, None);

        canvas.draw_string(228, 13, &self.status_msg, theme.secondary_text, None);

        // Editor lines
        let mut cy = 50usize;
        for (i, line) in self.lines.iter().enumerate() {
            if cy + FONT_HEIGHT > content_h - 8 {
                break;
            }
            let num = format!("{:>2}", i + 1);
            canvas.draw_string(10, cy, &num, theme.secondary_text, None);
            let is_last = i + 1 == self.lines.len();
            if is_last {
                let with_cur = format!("{}_", line);
                canvas.draw_string(36, cy, &with_cur, theme.primary_text, None);
            } else {
                canvas.draw_string(36, cy, line, theme.primary_text, None);
            }
            cy += FONT_HEIGHT + 4;
        }
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize) {
        if local_y >= 6 && local_y <= 34 {
            if local_x >= 10 && local_x <= 72 {
                self.save_file();
            } else if local_x >= 80 && local_x <= 144 {
                self.lines.clear();
                self.lines.push(String::new());
                self.status_msg = String::from("Buffer cleared");
            } else if local_x >= 152 && local_x <= 216 {
                self.handle_char('\x16');
            }
        }
    }
}
