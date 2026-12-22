//! HOLA OS Design System 1.0 — Notification Service (FR-904)
//! Compact top-right toast notifications with auto-expiry, priority levels, and history.

#![allow(dead_code)]

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::current_theme;
use crate::graphics::font::FONT_HEIGHT;
use crate::graphics::SCREEN_WIDTH;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub id: u32,
    pub title: String,
    pub body: String,
    pub level: NotifyLevel,
    pub expires_tick: u64,
}

pub struct NotificationCenter {
    pub active: Vec<Notification>,
    pub history: Vec<Notification>,
    pub do_not_disturb: bool,
    next_id: u32,
}

impl NotificationCenter {
    pub const fn new() -> Self {
        Self {
            active: Vec::new(),
            history: Vec::new(),
            do_not_disturb: false,
            next_id: 1,
        }
    }

    pub fn push(&mut self, title: &str, body: &str, level: NotifyLevel, duration_ticks: u64) {
        let now = unsafe { crate::arch::x86_64::idt::TIMER_TICKS };
        let notif = Notification {
            id: self.next_id,
            title: String::from(title),
            body: String::from(body),
            level,
            expires_tick: now + duration_ticks,
        };
        self.next_id += 1;

        if self.history.len() >= 32 {
            self.history.remove(0);
        }
        self.history.push(notif.clone());

        if !self.do_not_disturb {
            if self.active.len() >= 3 {
                self.active.remove(0);
            }
            self.active.push(notif);
        }
    }

    pub fn prune_expired(&mut self, current_ticks: u64) {
        self.active.retain(|n| current_ticks < n.expires_tick);
    }

    pub fn render(&mut self, canvas: &mut Canvas) {
        let now = unsafe { crate::arch::x86_64::idt::TIMER_TICKS };
        self.prune_expired(now);

        if self.active.is_empty() {
            return;
        }

        let theme = current_theme();
        let card_w = 280usize;
        let card_h = 54usize;
        let x = SCREEN_WIDTH - card_w - 14;
        let mut y = 38usize;

        for n in &self.active {
            canvas.fill_rounded_rect(x, y, card_w, card_h, 8, theme.secondary_surface);
            canvas.draw_rounded_rect(x, y, card_w, card_h, 8, theme.borders);

            let bar_col = match n.level {
                NotifyLevel::Info => theme.accent,
                NotifyLevel::Success => theme.success,
                NotifyLevel::Warning => theme.accent,
                NotifyLevel::Error => theme.error,
            };
            canvas.fill_rounded_rect(x + 6, y + 8, 4, card_h - 16, 2, bar_col);
            canvas.draw_string(x + 16, y + 10, &n.title, theme.primary_text, None);
            canvas.draw_string(x + 16, y + 10 + FONT_HEIGHT + 4, &n.body, theme.secondary_text, None);

            y += card_h + 8;
        }
    }
}

pub static NOTIFICATIONS: Mutex<NotificationCenter> = Mutex::new(NotificationCenter::new());

pub fn notify(title: &str, body: &str, level: NotifyLevel) {
    NOTIFICATIONS.lock().push(title, body, level, 500); // 5 seconds at 100 Hz
}
