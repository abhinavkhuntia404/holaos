//! HOLA OS Design System 1.0 — Native Calculator (FR-808)
//! Clean 4x4 grid arithmetic calculator with clickable buttons and keyboard support.

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use super::super::window::TITLEBAR_HEIGHT;

const CALC_KEYS: [&str; 16] = [
    "7", "8", "9", "/",
    "4", "5", "6", "*",
    "1", "2", "3", "-",
    "C", "0", "=", "+",
];

pub struct CalculatorApp {
    pub window_id: u32,
    pub display: String,
    pub accumulator: i64,
    pub pending_op: Option<char>,
    pub clear_on_next: bool,
}

impl CalculatorApp {
    pub fn new(window_id: u32) -> Self {
        Self {
            window_id,
            display: String::from("0"),
            accumulator: 0,
            pending_op: None,
            clear_on_next: true,
        }
    }

    pub fn press_key(&mut self, key: &str) {
        match key {
            "C" => {
                self.display = String::from("0");
                self.accumulator = 0;
                self.pending_op = None;
                self.clear_on_next = true;
            }
            "+" | "-" | "*" | "/" => {
                self.evaluate_pending();
                self.pending_op = key.chars().next();
                self.clear_on_next = true;
            }
            "=" => {
                self.evaluate_pending();
                self.pending_op = None;
                self.clear_on_next = true;
            }
            d => {
                if self.clear_on_next || self.display == "0" {
                    self.display = String::from(d);
                    self.clear_on_next = false;
                } else if self.display.len() < 14 {
                    self.display.push_str(d);
                }
            }
        }
    }

    fn evaluate_pending(&mut self) {
        let current = self.display.parse::<i64>().unwrap_or(0);
        let result = match self.pending_op {
            Some('+') => self.accumulator.saturating_add(current),
            Some('-') => self.accumulator.saturating_sub(current),
            Some('*') => self.accumulator.saturating_mul(current),
            Some('/') => {
                if current == 0 {
                    self.display = String::from("Err: Div0");
                    self.accumulator = 0;
                    return;
                }
                self.accumulator / current
            }
            _ => current,
        };
        self.accumulator = result;
        self.display = format!("{}", result);
    }

    pub fn handle_char(&mut self, ch: char) {
        match ch {
            '0'..='9' => {
                let mut s = String::new();
                s.push(ch);
                self.press_key(&s);
            }
            '+' => self.press_key("+"),
            '-' => self.press_key("-"),
            '*' => self.press_key("*"),
            '/' => self.press_key("/"),
            '=' | '\r' | '\n' => self.press_key("="),
            'c' | 'C' => self.press_key("C"),
            _ => {}
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);

        // Display Screen
        canvas.fill_rounded_rect(14, 14, win_w - 28, 48, 8, theme.secondary_surface);
        canvas.draw_rounded_rect(14, 14, win_w - 28, 48, 8, theme.borders);
        let text_x = win_w.saturating_sub(24 + self.display.len() * 8);
        canvas.draw_string(text_x, 31, &self.display, theme.primary_text, None);

        // 4x4 Button Grid
        let btn_w = (win_w - 28 - 24) / 4;
        let btn_h = 42usize;
        let gap = 8usize;

        for (i, label) in CALC_KEYS.iter().enumerate() {
            let row = i / 4;
            let col = i % 4;
            let bx = 14 + col * (btn_w + gap);
            let by = 74 + row * (btn_h + gap);

            let is_accent = *label == "=";
            let is_op = *label == "+" || *label == "-" || *label == "*" || *label == "/" || *label == "C";

            let bg = if is_accent {
                theme.accent
            } else {
                theme.secondary_surface
            };
            let fg = if is_accent {
                Color(0xFFFFFF)
            } else if is_op {
                theme.accent
            } else {
                theme.primary_text
            };

            canvas.fill_rounded_rect(bx, by, btn_w, btn_h, 6, bg);
            canvas.draw_rounded_rect(bx, by, btn_w, btn_h, 6, theme.borders);
            canvas.draw_string(bx + (btn_w / 2) - 4, by + 13, label, fg, None);
        }
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize, win_w: usize) {
        if local_y < 74 || local_x < 14 {
            return;
        }
        let btn_w = (win_w - 28 - 24) / 4;
        let btn_h = 42usize;
        let gap = 8usize;

        let col = (local_x - 14) / (btn_w + gap);
        let row = (local_y - 74) / (btn_h + gap);
        if col < 4 && row < 4 {
            let idx = row * 4 + col;
            self.press_key(CALC_KEYS[idx]);
        }
    }
}
