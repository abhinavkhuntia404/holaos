//! HOLA OS Native Settings Application Window

use crate::graphics::canvas::Canvas;
use crate::graphics::color::Color;
use crate::graphics::font::FONT_HEIGHT;
use super::super::window::TITLEBAR_HEIGHT;

pub struct SettingsApp {
    pub window_id: u32,
}

impl SettingsApp {
    pub fn new(window_id: u32) -> Self {
        Self { window_id }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);

        // Settings background: Crisp modern slate #0F172A
        canvas.clear(Color::rgb(15, 23, 42));

        let mut y = 12;

        // Title Header
        canvas.draw_string(16, y, "HOLA OS System Configuration & Settings", Color::ACCENT_CYAN, None);
        y += FONT_HEIGHT + 10;
        canvas.fill_rect(16, y, win_w - 32, 1, Color::rgb(51, 65, 85));
        y += 8;

        // Section 1: Display & Graphics Engine
        canvas.draw_string(16, y, "[ Display & Compositor ]", Color::ACCENT_GREEN, None);
        y += FONT_HEIGHT + 4;
        canvas.draw_string(28, y, "Resolution : 1024 x 768 @ 32 bpp (ARGB8888)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "Controller : Bochs/QEMU BGA (PCI BAR0 LFB)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "Compositor : 3.14 MiB Double-Buffering (Hardware Blit)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 10;

        // Section 2: Memory & Storage Architecture
        canvas.draw_string(16, y, "[ Memory & Storage Architecture ]", Color::ACCENT_GREEN, None);
        y += FONT_HEIGHT + 4;
        canvas.draw_string(28, y, "Physical RAM: 127 MiB Usable Memory (7 Regions)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "PMM Allocator: 4KB Bitmap Frame Manager (23,296 Frames)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "Kernel Heap : 16 MiB Locked Linked-List Allocator", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "Filesystem  : In-Memory RamFS VFS mounted at '/'", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 10;

        // Section 3: Hardware Devices & Interrupts
        canvas.draw_string(16, y, "[ Hardware Devices & Subsystems ]", Color::ACCENT_GREEN, None);
        y += FONT_HEIGHT + 4;
        canvas.draw_string(28, y, "CPU Arch    : x86-64 Long Mode (64-bit Monolithic)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "System Timer: Intel 8254 PIT @ 100 Hz (IRQ0)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "Keyboard    : AT/PS2 Scancode Controller (IRQ1)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "Mouse       : PS/2 3-Byte Packet Streaming (IRQ12)", Color::TEXT_PRIMARY, None);
        y += FONT_HEIGHT + 2;
        canvas.draw_string(28, y, "Serial Port : 16550A UART COM1 115200 8n1 (0x3F8)", Color::TEXT_PRIMARY, None);
    }
}
