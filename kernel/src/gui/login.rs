//! HOLA OS Design System 1.0 — User Login & Lock Screen (03_user_login)
//! Authenticated via salted FNV-1a verification in `security::USER_MGR`.

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use spin::Mutex;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use crate::graphics::{SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::mouse::MouseEvent;

pub struct LoginScreen {
    pub is_locked: bool,
    pub selected_user_idx: usize, // 0 = root, 1 = default
    pub passphrase: String,
    pub error_msg: String,
}

impl LoginScreen {
    pub const fn new() -> Self {
        Self {
            is_locked: false,
            selected_user_idx: 0,
            passphrase: String::new(),
            error_msg: String::new(),
        }
    }

    pub fn lock_session(&mut self) {
        self.passphrase.clear();
        self.error_msg.clear();
        self.is_locked = true;
    }

    pub fn selected_username(&self) -> &'static str {
        if self.selected_user_idx == 0 { "root" } else { "default" }
    }

    pub fn try_login(&mut self) -> bool {
        let user = self.selected_username();
        let pass = if self.passphrase.is_empty() { "hola" } else { self.passphrase.as_str() };
        match crate::security::USER_MGR.lock().authenticate(user, pass) {
            Ok(_) => {
                self.is_locked = false;
                self.passphrase.clear();
                self.error_msg.clear();
                crate::gui::notify("Session Active", &format!("Signed in as {}", user), crate::gui::NotifyLevel::Success);
                true
            }
            Err(_) => {
                self.error_msg = String::from("Invalid passphrase (try: hola)");
                self.passphrase.clear();
                false
            }
        }
    }

    pub fn handle_char(&mut self, ch: char) -> bool {
        match ch {
            '\r' | '\n' => self.try_login(),
            '\x08' | '\x7F' => {
                self.passphrase.pop();
                false
            }
            c => {
                if c >= ' ' && c <= '~' && self.passphrase.len() < 24 {
                    self.passphrase.push(c);
                }
                false
            }
        }
    }

    pub fn handle_mouse(&mut self, ev: &MouseEvent) -> Option<&'static str> {
        if !ev.left_clicked {
            return None;
        }
        let mx = ev.x;
        let my = ev.y;

        let cw = 340usize;
        let ch = 310usize;
        let cx = (SCREEN_WIDTH - cw) / 2;
        let cy = (SCREEN_HEIGHT - ch) / 2;

        // [Sign In to HOLA OS] button
        if mx >= cx + 28 && mx <= cx + cw - 28 && my >= cy + 196 && my <= cy + 234 {
            self.try_login();
            return None;
        }

        // [Switch User] link
        if mx >= cx + 28 && mx <= cx + 150 && my >= cy + 254 && my <= cy + 280 {
            self.selected_user_idx = (self.selected_user_idx + 1) % 2;
            self.error_msg.clear();
            return None;
        }

        // Bottom-right [Power] button
        if mx >= SCREEN_WIDTH - 108 && mx <= SCREEN_WIDTH - 24 && my >= SCREEN_HEIGHT - 48 && my <= SCREEN_HEIGHT - 16 {
            return Some("poweroff");
        }

        None
    }

    pub fn render(&self, canvas: &mut Canvas) {
        let theme = current_theme();
        canvas.clear(theme.desktop_bg);

        // Top Bar
        canvas.fill_rect(0, 0, SCREEN_WIDTH, 28, theme.primary_surface);
        canvas.fill_rect(0, 27, SCREEN_WIDTH, 1, theme.borders);
        canvas.draw_string(14, 6, "HOLA-X64-01", theme.primary_text, None);
        canvas.draw_string(SCREEN_WIDTH - 140, 6, "Session Locked", theme.secondary_text, None);

        // Centered Login Card
        let cw = 340usize;
        let ch = 310usize;
        let cx = (SCREEN_WIDTH - cw) / 2;
        let cy = (SCREEN_HEIGHT - ch) / 2;

        canvas.fill_rounded_rect(cx, cy, cw, ch, 8, theme.primary_surface);
        canvas.draw_rounded_rect(cx, cy, cw, ch, 8, theme.borders);

        // Avatar circle
        canvas.fill_circle(cx + cw / 2, cy + 44, 22, theme.selection);
        let initial = if self.selected_user_idx == 0 { "R" } else { "D" };
        canvas.draw_string(cx + cw / 2 - 4, cy + 37, initial, theme.accent, None);

        let uname = self.selected_username();
        let utitle = if self.selected_user_idx == 0 { "Administrator (root)" } else { "Standard User (default)" };
        canvas.draw_string(cx + (cw - uname.len() * 8) / 2, cy + 78, uname, theme.primary_text, None);
        canvas.draw_string(cx + (cw - utitle.len() * 8) / 2, cy + 98, utitle, theme.secondary_text, None);

        // Passphrase Label & Input Box
        canvas.draw_string(cx + 28, cy + 128, "Passphrase (hint: hola)", theme.secondary_text, None);
        canvas.fill_rounded_rect(cx + 28, cy + 148, cw - 56, 34, 6, theme.secondary_surface);
        canvas.draw_rounded_rect(cx + 28, cy + 148, cw - 56, 34, 6, theme.borders);

        let mut masked = String::new();
        for _ in 0..self.passphrase.len() {
            masked.push('*');
        }
        masked.push('_');
        canvas.draw_string(cx + 38, cy + 158, &masked, theme.primary_text, None);

        // [Sign In to HOLA OS] Button
        canvas.fill_rounded_rect(cx + 28, cy + 196, cw - 56, 38, 6, theme.accent);
        canvas.draw_string(cx + 94, cy + 208, "Sign In to HOLA OS", Color::WHITE, None);

        if !self.error_msg.is_empty() {
            canvas.draw_string(cx + 28, cy + 238, &self.error_msg, theme.error, None);
        }

        // [Switch User]
        canvas.draw_string(cx + 28, cy + 260, "Switch User", theme.accent, None);
        canvas.draw_string(cx + cw - 96, cy + 260, "US QWERTY", theme.secondary_text, None);

        // Bottom-right [Power Off] pill
        canvas.fill_rounded_rect(SCREEN_WIDTH - 108, SCREEN_HEIGHT - 48, 84, 32, 6, theme.primary_surface);
        canvas.draw_rounded_rect(SCREEN_WIDTH - 108, SCREEN_HEIGHT - 48, 84, 32, 6, theme.borders);
        canvas.draw_string(SCREEN_WIDTH - 92, SCREEN_HEIGHT - 39, "Power", theme.error, None);
    }
}

pub static LOGIN_SCREEN: Mutex<LoginScreen> = Mutex::new(LoginScreen::new());
