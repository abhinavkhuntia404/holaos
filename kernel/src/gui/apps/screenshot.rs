//! HOLA OS Design System 1.0 — Screenshot Utility (HOLA 2.0)
//! Captures the live 1024x768 framebuffer to persistent FAT32 storage (/hola/users/default/Pictures/SCREEN.PPM).

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use crate::fs::{vfs_mkdir, vfs_write_all};
use crate::graphics::{DISPLAY, SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use super::super::window::TITLEBAR_HEIGHT;

pub struct ScreenshotApp {
    pub window_id: u32,
    pub status_msg: String,
    pub capture_count: usize,
}

impl ScreenshotApp {
    pub fn new(window_id: u32) -> Self {
        Self {
            window_id,
            status_msg: String::from("Ready to capture 1024x768 framebuffer"),
            capture_count: 0,
        }
    }

    pub fn capture_now(&mut self) {
        let mut ppm = Vec::with_capacity(32 + SCREEN_WIDTH * SCREEN_HEIGHT * 3);
        let header = format!("P6\n{} {}\n255\n", SCREEN_WIDTH, SCREEN_HEIGHT);
        ppm.extend_from_slice(header.as_bytes());

        {
            let mut disp = DISPLAY.lock();
            let fb = disp.backbuffer_slice_mut();
            for &px in fb.iter().take(SCREEN_WIDTH * SCREEN_HEIGHT) {
                ppm.push(((px >> 16) & 0xFF) as u8);
                ppm.push(((px >> 8) & 0xFF) as u8);
                ppm.push((px & 0xFF) as u8);
            }
        }

        let _ = vfs_mkdir("/hola/users/default/Pictures");
        let path = "/hola/users/default/Pictures/SCREEN.PPM";
        match vfs_write_all(path, &ppm) {
            Ok(()) => {
                self.capture_count += 1;
                self.status_msg = format!("Saved {} ({} KiB)", path, ppm.len() / 1024);
                crate::gui::notify("Screenshot Saved", &self.status_msg, crate::gui::NotifyLevel::Success);
            }
            Err(e) => {
                self.status_msg = format!("Save failed: {}", e);
            }
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);
        canvas.draw_string(18, 14, "HOLA Screenshot Utility", theme.accent, None);
        canvas.fill_rect(18, 36, win_w - 36, 1, theme.borders);

        canvas.fill_rounded_rect(18, 52, win_w - 36, 64, 6, theme.secondary_surface);
        canvas.draw_rounded_rect(18, 52, win_w - 36, 64, 6, theme.borders);
        canvas.draw_string(28, 64, &self.status_msg, theme.primary_text, None);
        let cnt = format!("Captures this session: {}", self.capture_count);
        canvas.draw_string(28, 88, &cnt, theme.secondary_text, None);

        canvas.fill_rounded_rect(18, 132, 168, 32, 6, theme.accent);
        canvas.draw_string(34, 140, "Capture Framebuffer", Color(0xFFFFFF), None);
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize) {
        if local_x >= 18 && local_x <= 186 && local_y >= 132 && local_y <= 164 {
            self.capture_now();
        }
    }
}
