//! HOLA OS Design System 1.0 — HOLA Command Bar (Super+Space)
//! Fast offline keyboard-driven command runner and application search surface.

#![allow(dead_code)]
extern crate alloc;
use alloc::string::String;
use alloc::format;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::current_theme;
use crate::graphics::font::FONT_HEIGHT;
use crate::graphics::{SCREEN_WIDTH, SCREEN_HEIGHT};

pub const CMD_W: usize = 480;
pub const CMD_H: usize = 120;
pub const CMD_X: usize = (SCREEN_WIDTH - CMD_W) / 2; // 272
pub const CMD_Y: usize = SCREEN_HEIGHT / 4;        // 192

pub struct HolaCommand {
    pub is_open: bool,
    pub input: String,
    pub result: String,
}

impl HolaCommand {
    pub const fn new() -> Self {
        Self {
            is_open: false,
            input: String::new(),
            result: String::new(),
        }
    }

    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
        if self.is_open {
            self.input.clear();
            self.result = String::from("Type a command or app name (e.g. 'term', 'settings', 'files', 'diag').");
        }
    }

    pub fn handle_char(&mut self, c: char) -> Option<&'static str> {
        match c {
            '\r' | '\n' => {
                let query = self.input.trim();
                let match_app = match query {
                    "term" | "terminal" => Some("terminal"),
                    "settings" | "config" => Some("settings"),
                    "files" | "explorer" => Some("files"),
                    "monitor" | "top" | "ps" => Some("monitor"),
                    "clock" | "timer" => Some("clock"),
                    "screenshot" | "shot" => Some("screenshot"),
                    "diag" | "test" => Some("diag"),
                    "theme" | "dark" | "light" => Some("theme"),
                    "exit" | "shutdown" | "poweroff" => Some("exit"),
                    _ => {
                        self.result = format!("Unknown: '{}'. Try term, files, clock, screenshot, monitor.", query);
                        None
                    }
                };
                if match_app.is_some() {
                    self.is_open = false;
                }
                match_app
            }
            '\x08' | '\x7F' => {
                self.input.pop();
                None
            }
            ch => {
                if ch >= ' ' && ch <= '~' && self.input.len() < 32 {
                    self.input.push(ch);
                }
                None
            }
        }
    }

    pub fn render(&self, canvas: &mut Canvas) {
        if !self.is_open {
            return;
        }

        let theme = current_theme();

        // Command Bar Floating Modal
        canvas.fill_rounded_rect(CMD_X, CMD_Y, CMD_W, CMD_H, 8, theme.secondary_surface);
        canvas.draw_rounded_rect(CMD_X, CMD_Y, CMD_W, CMD_H, 8, theme.accent);

        // Input Box
        let box_x = CMD_X + 16;
        let box_y = CMD_Y + 16;
        let box_w = CMD_W - 32;
        let box_h = 36;
        canvas.fill_rounded_rect(box_x, box_y, box_w, box_h, 6, theme.primary_surface);
        canvas.draw_rounded_rect(box_x, box_y, box_w, box_h, 6, theme.borders);

        let input_display = format!("> {}_", self.input);
        canvas.draw_string(box_x + 12, box_y + 10, &input_display, theme.accent, None);

        // Result / Feedback label
        canvas.draw_string(box_x + 4, box_y + box_h + 16, &self.result, theme.secondary_text, None);
    }
}

pub static HOLA_CMD: spin::Mutex<HolaCommand> = spin::Mutex::new(HolaCommand::new());
