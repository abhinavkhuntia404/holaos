//! HOLA OS Design System 1.0 — Design Tokens & Theme Subsystem
//! Implements strict commercial-grade color specifications for Light and Dark modes.

#![allow(dead_code)]
use spin::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    #[inline]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }

    #[inline]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }

    #[inline]
    pub const fn raw(self) -> u32 {
        self.0
    }

    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const TRANSPARENT: Color = Color(0);
    pub const DESKTOP_BG_DARK: Color = Color::rgb(0x20, 0x23, 0x29);
    pub const DESKTOP_BG_LIGHT: Color = Color::rgb(0xF5, 0xF6, 0xF8);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub mode: ThemeMode,
    pub desktop_bg: Color,
    pub primary_surface: Color,
    pub secondary_surface: Color,
    pub primary_text: Color,
    pub secondary_text: Color,
    pub borders: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub selection: Color,
    pub error: Color,
    pub success: Color,
}

impl Theme {
    pub const fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            desktop_bg: Color::rgb(0x20, 0x23, 0x29),       // #202329
            primary_surface: Color::rgb(0x29, 0x2E, 0x35),  // #292E35
            secondary_surface: Color::rgb(0x30, 0x36, 0x3F),// #30363F
            primary_text: Color::rgb(0xF2, 0xF3, 0xF4),     // #F2F3F4
            secondary_text: Color::rgb(0xA2, 0xA8, 0xB1),   // #A2A8B1
            borders: Color::rgb(0x3B, 0x42, 0x4C),          // #3B424C
            accent: Color::rgb(0x6D, 0x9D, 0xCA),           // #6D9DCA
            accent_hover: Color::rgb(0x84, 0xAF, 0xD5),     // #84AFD5
            selection: Color::rgb(0x34, 0x49, 0x5F),        // #34495F
            error: Color::rgb(0xE1, 0x7B, 0x7B),            // #E17B7B
            success: Color::rgb(0x72, 0xB6, 0x9A),          // #72B69A
        }
    }

    pub const fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            desktop_bg: Color::rgb(0xF5, 0xF6, 0xF8),       // #F5F6F8
            primary_surface: Color::rgb(0xFF, 0xFF, 0xFF),  // #FFFFFF
            secondary_surface: Color::rgb(0xEE, 0xF0, 0xF4),// #EEF0F4
            primary_text: Color::rgb(0x17, 0x1A, 0x21),     // #171A21
            secondary_text: Color::rgb(0x66, 0x6D, 0x7B),   // #666D7B
            borders: Color::rgb(0xE4, 0xE7, 0xEC),          // #E4E7EC
            accent: Color::rgb(0x25, 0x63, 0xEB),           // #2563EB (Cobalt)
            accent_hover: Color::rgb(0x1D, 0x4E, 0xD8),     // #1D4ED8
            selection: Color::rgb(0xEE, 0xF0, 0xFF),        // #EEF0FF
            error: Color::rgb(0xDC, 0x45, 0x45),            // #DC4545
            success: Color::rgb(0x16, 0xA3, 0x6A),          // #16A36A
        }
    }
}

pub static THEME: Mutex<Theme> = Mutex::new(Theme::light());

pub fn current_theme() -> Theme {
    *THEME.lock()
}

pub fn toggle_theme() {
    let mut theme = THEME.lock();
    if theme.mode == ThemeMode::Dark {
        *theme = Theme::light();
    } else {
        *theme = Theme::dark();
    }
}

pub fn set_theme_mode(mode: ThemeMode) {
    let mut theme = THEME.lock();
    *theme = match mode {
        ThemeMode::Dark => Theme::dark(),
        ThemeMode::Light => Theme::light(),
    };
}
