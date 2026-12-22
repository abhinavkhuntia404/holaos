//! HOLA OS System Clipboard
//! Provides global copy/paste buffer across HOLA Terminal, Browser, and GUI apps.

#![allow(dead_code)]

extern crate alloc;
use alloc::string::String;
use spin::Mutex;

pub static CLIPBOARD: Mutex<String> = Mutex::new(String::new());

/// Copy text into the system clipboard
pub fn copy_text(text: &str) {
    let mut cb = CLIPBOARD.lock();
    cb.clear();
    cb.push_str(text);
    crate::gui::notify("Clipboard", "Copied to clipboard", crate::gui::NotifyLevel::Info);
}

/// Paste text from the system clipboard
pub fn paste_text() -> String {
    CLIPBOARD.lock().clone()
}

/// Check if clipboard currently contains text
pub fn has_text() -> bool {
    !CLIPBOARD.lock().is_empty()
}
