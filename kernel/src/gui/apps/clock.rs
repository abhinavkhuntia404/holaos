//! HOLA OS Design System 1.0 — Clock & Stopwatch Utility (HOLA 2.0)

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use crate::arch::x86_64::idt;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use crate::graphics::font::FONT_HEIGHT;
use super::super::window::TITLEBAR_HEIGHT;

pub struct ClockApp {
    pub window_id: u32,
    pub sw_running: bool,
    pub sw_start_ticks: u64,
    pub sw_elapsed_ticks: u64,
}

impl ClockApp {
    pub fn new(window_id: u32) -> Self {
        Self {
            window_id,
            sw_running: false,
            sw_start_ticks: 0,
            sw_elapsed_ticks: 0,
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);
        canvas.draw_string(18, 14, "HOLA Clock & Stopwatch", theme.accent, None);
        canvas.fill_rect(18, 36, win_w - 36, 1, theme.borders);

        let ticks = unsafe { idt::TIMER_TICKS };
        let secs = ticks / 100;
        let h = (secs / 3600) % 24;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        let uptime_str = format!("System Uptime: {:02}:{:02}:{:02} ({} ticks)", h, m, s, ticks);

        canvas.fill_rounded_rect(18, 50, win_w - 36, 48, 6, theme.secondary_surface);
        canvas.draw_rounded_rect(18, 50, win_w - 36, 48, 6, theme.borders);
        canvas.draw_string(28, 66, &uptime_str, theme.primary_text, None);

        // Stopwatch card
        let total_sw = self.sw_elapsed_ticks
            + if self.sw_running {
                ticks.saturating_sub(self.sw_start_ticks)
            } else {
                0
            };
        let sw_sec = total_sw / 100;
        let sw_cs = total_sw % 100;
        let sw_str = format!("Stopwatch: {:02}:{:02}.{:02}", sw_sec / 60, sw_sec % 60, sw_cs);

        canvas.fill_rounded_rect(18, 112, win_w - 36, 72, 6, theme.secondary_surface);
        canvas.draw_rounded_rect(18, 112, win_w - 36, 72, 6, theme.borders);
        canvas.draw_string(28, 126, &sw_str, theme.primary_text, None);

        let toggle_lbl = if self.sw_running { "Pause" } else { "Start" };
        let toggle_col = if self.sw_running { theme.error } else { theme.success };
        canvas.fill_rounded_rect(28, 150, 84, 24, 6, toggle_col);
        canvas.draw_string(48, 154, toggle_lbl, Color(0xFFFFFF), None);

        canvas.fill_rounded_rect(124, 150, 84, 24, 6, theme.accent);
        canvas.draw_string(144, 154, "Reset", Color(0xFFFFFF), None);
        let _ = FONT_HEIGHT;
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize) {
        if local_y >= 150 && local_y <= 174 {
            let ticks = unsafe { idt::TIMER_TICKS };
            if local_x >= 28 && local_x <= 112 {
                if self.sw_running {
                    self.sw_elapsed_ticks += ticks.saturating_sub(self.sw_start_ticks);
                    self.sw_running = false;
                } else {
                    self.sw_start_ticks = ticks;
                    self.sw_running = true;
                }
            } else if local_x >= 124 && local_x <= 208 {
                self.sw_running = false;
                self.sw_elapsed_ticks = 0;
                self.sw_start_ticks = ticks;
            }
        }
    }
}
