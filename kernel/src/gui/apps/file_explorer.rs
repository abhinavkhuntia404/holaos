//! HOLA OS Native File Explorer Window (RamFS Browser)

use crate::graphics::canvas::Canvas;
use crate::graphics::color::Color;
use crate::graphics::font::FONT_HEIGHT;
use crate::fs::GLOBAL_FS;
use super::super::window::TITLEBAR_HEIGHT;

pub struct FileExplorerApp {
    pub window_id: u32,
}

impl FileExplorerApp {
    pub fn new(window_id: u32) -> Self {
        Self { window_id }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);

        canvas.clear(Color::rgb(15, 23, 42));

        let mut y = 12;
        canvas.draw_string(16, y, "RamFS Root Directory: /", Color::ACCENT_CYAN, None);
        y += FONT_HEIGHT + 8;
        canvas.fill_rect(16, y, win_w - 32, 1, Color::rgb(51, 65, 85));
        y += 8;

        canvas.draw_string(20, y, "PERMS       SIZE  FILENAME", Color::TEXT_MUTED, None);
        y += FONT_HEIGHT + 4;

        let fs = GLOBAL_FS.lock();
        let files = fs.list_files();

        for (name, size) in &files {
            let mut line_buf = [b' '; 50];
            let perms = b"-rw-r--r--";
            line_buf[..perms.len()].copy_from_slice(perms);

            // Format size
            let s_str = alloc::format!("{:>6}B", size);
            let s_bytes = s_str.as_bytes();
            line_buf[12..12 + s_bytes.len()].copy_from_slice(s_bytes);

            // Format name
            let n_bytes = name.as_bytes();
            line_buf[22..22 + n_bytes.len().min(24)].copy_from_slice(&n_bytes[..n_bytes.len().min(24)]);

            if let Ok(line) = core::str::from_utf8(&line_buf[..22 + n_bytes.len().min(24)]) {
                canvas.draw_string(20, y, line, Color::TEXT_PRIMARY, None);
                y += FONT_HEIGHT + 2;
            }
        }

        y += 12;
        canvas.fill_rect(16, y, win_w - 32, 1, Color::rgb(51, 65, 85));
        y += 8;

        // Preview of welcome.txt
        if let Some(content) = fs.read_file("welcome.txt") {
            if let Ok(preview) = core::str::from_utf8(content) {
                canvas.draw_string(16, y, "Preview [welcome.txt]:", Color::ACCENT_GREEN, None);
                y += FONT_HEIGHT + 4;
                canvas.draw_string(20, y, preview, Color::TEXT_MUTED, None);
            }
        }
    }
}
