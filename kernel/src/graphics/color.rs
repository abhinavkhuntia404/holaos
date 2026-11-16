#![allow(dead_code)]
//! HOLA OS 32-bit Color Definitions (ARGB / XRGB 8888)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    // Standard Palette
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const TRANSPARENT: Color = Color(0);

    // Modern HOLA Slate/Indigo Desktop Palette
    pub const DESKTOP_BG_DARK: Color = Color::rgb(15, 23, 42);      // #0F172A
    pub const DESKTOP_BG_MID: Color = Color::rgb(30, 41, 59);       // #1E293B
    pub const DESKTOP_BG_LIGHT: Color = Color::rgb(51, 65, 85);     // #334155

    // HOLA Bar (Taskbar)
    pub const BAR_BG: Color = Color::rgb(17, 24, 39);               // #111827
    pub const BAR_BORDER: Color = Color::rgb(55, 65, 81);           // #374151
    pub const BAR_BUTTON_ACTIVE: Color = Color::rgb(31, 41, 55);    // #1F2937
    pub const BAR_ACCENT: Color = Color::rgb(59, 130, 246);         // #3B82F6 (Blue)

    // Window Manager
    pub const WIN_TITLE_ACTIVE: Color = Color::rgb(37, 99, 235);    // #2563EB (Vibrant Blue)
    pub const WIN_TITLE_INACTIVE: Color = Color::rgb(71, 85, 105);  // #475569
    pub const WIN_BORDER: Color = Color::rgb(100, 116, 139);        // #64748B
    pub const WIN_BORDER_ACTIVE: Color = Color::rgb(96, 165, 250);  // #60A5FA
    pub const WIN_BODY_DARK: Color = Color::rgb(15, 23, 42);        // #0F172A
    pub const WIN_BODY_LIGHT: Color = Color::rgb(241, 245, 249);    // #F1F5F9

    // Window Controls
    pub const BTN_CLOSE: Color = Color::rgb(239, 68, 68);           // #EF4444 (Red)
    pub const BTN_MINIMIZE: Color = Color::rgb(245, 158, 11);       // #F59E0B (Amber)
    pub const BTN_MAXIMIZE: Color = Color::rgb(16, 185, 129);       // #10B981 (Green)

    // UI Typography & Accents
    pub const TEXT_PRIMARY: Color = Color::rgb(248, 250, 252);      // #F8FAFC
    pub const TEXT_MUTED: Color = Color::rgb(148, 163, 184);        // #94A3B8
    pub const TEXT_DARK: Color = Color::rgb(30, 41, 59);            // #1E293B
    pub const ACCENT_CYAN: Color = Color::rgb(56, 189, 248);        // #38BDF8
    pub const ACCENT_GREEN: Color = Color::rgb(74, 222, 128);       // #4ADE80
    pub const ACCENT_YELLOW: Color = Color::rgb(250, 204, 21);      // #FACC15
}
