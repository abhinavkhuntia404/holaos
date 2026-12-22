//! PS/2 Mouse Controller Driver (IRQ12, Port 0x60 / 0x64)
//! Handles 3-byte packets, tracks clamped screen coordinates (1024x768), and renders cursor

use spin::Mutex;
use crate::arch::x86_64::io::{inb, outb};
use crate::graphics::canvas::Canvas;
use crate::graphics::color::Color;
use crate::graphics::{SCREEN_WIDTH, SCREEN_HEIGHT};

const MOUSE_PORT_DATA: u16 = 0x60;
const MOUSE_PORT_CMD: u16 = 0x64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseEvent {
    pub x: usize,
    pub y: usize,
    pub left_pressed: bool,
    pub right_pressed: bool,
    pub middle_pressed: bool,
    pub left_clicked: bool,
    pub right_clicked: bool,
}

pub struct MouseState {
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub left_button: bool,
    pub right_button: bool,
    pub middle_button: bool,
    prev_left_button: bool,
    prev_right_button: bool,
    packet: [u8; 3],
    cycle: u8,
    event_queue: [Option<MouseEvent>; 16],
    event_read: usize,
    event_write: usize,
}

impl MouseState {
    pub const fn new() -> Self {
        Self {
            cursor_x: SCREEN_WIDTH / 2,
            cursor_y: SCREEN_HEIGHT / 2,
            left_button: false,
            right_button: false,
            middle_button: false,
            prev_left_button: false,
            prev_right_button: false,
            packet: [0; 3],
            cycle: 0,
            event_queue: [None; 16],
            event_read: 0,
            event_write: 0,
        }
    }

    pub fn push_event(&mut self, ev: MouseEvent) {
        let next = (self.event_write + 1) % 16;
        if next != self.event_read {
            self.event_queue[self.event_write] = Some(ev);
            self.event_write = next;
        }
    }

    pub fn pop_event(&mut self) -> Option<MouseEvent> {
        if self.event_read == self.event_write {
            None
        } else {
            let ev = self.event_queue[self.event_read].take();
            self.event_read = (self.event_read + 1) % 16;
            ev
        }
    }

    pub fn handle_byte(&mut self, byte: u8) {
        match self.cycle {
            0 => {
                // Byte 0 must have bit 3 set to 1 in standard PS/2 protocol
                if (byte & 0x08) != 0 {
                    self.packet[0] = byte;
                    self.cycle = 1;
                }
            }
            1 => {
                self.packet[1] = byte;
                self.cycle = 2;
            }
            2 => {
                self.packet[2] = byte;
                self.cycle = 0;

                // Process complete 3-byte packet
                let flags = self.packet[0];
                let mut dx = self.packet[1] as i32;
                if (flags & 0x10) != 0 {
                    dx -= 256;
                }
                let mut dy = self.packet[2] as i32;
                if (flags & 0x20) != 0 {
                    dy -= 256;
                }

                // Invert dy: in PS/2 up is positive, on screen down is positive
                dy = -dy;

                let new_x = (self.cursor_x as i32 + dx).clamp(0, (SCREEN_WIDTH - 1) as i32) as usize;
                let new_y = (self.cursor_y as i32 + dy).clamp(0, (SCREEN_HEIGHT - 1) as i32) as usize;

                let left = (flags & 0x01) != 0;
                let right = (flags & 0x02) != 0;
                let middle = (flags & 0x04) != 0;

                // Click is detected on mouse release after press
                let left_clicked = self.prev_left_button && !left;
                let right_clicked = self.prev_right_button && !right;

                self.cursor_x = new_x;
                self.cursor_y = new_y;
                self.left_button = left;
                self.right_button = right;
                self.middle_button = middle;
                self.prev_left_button = left;
                self.prev_right_button = right;

                self.push_event(MouseEvent {
                    x: new_x,
                    y: new_y,
                    left_pressed: left,
                    right_pressed: right,
                    middle_pressed: middle,
                    left_clicked,
                    right_clicked,
                });
            }
            _ => self.cycle = 0,
        }
    }

    /// Render the software arrow cursor onto the canvas
    pub fn render_cursor(&self, canvas: &mut Canvas) {
        let cx = self.cursor_x;
        let cy = self.cursor_y;

        // Elegant 12x18 Arrow Pointer Bitmap
        // '.' = transparent, 'X' = black outline, '#' = white fill
        const CURSOR: [&str; 18] = [
            "X...........",
            "XX..........",
            "X#X.........",
            "X##X........",
            "X###X.......",
            "X####X......",
            "X#####X.....",
            "X######X....",
            "X#######X...",
            "X########X..",
            "X#####XXXXX.",
            "X##X##X.....",
            "X#X.X##X....",
            "XX..X##X....",
            "X....X##X...",
            ".....X##X...",
            "......XX....",
            "............",
        ];

        let black = Color::BLACK;
        let white = Color::WHITE;

        for (row_idx, row) in CURSOR.iter().enumerate() {
            for (col_idx, ch) in row.chars().enumerate() {
                let px = cx + col_idx;
                let py = cy + row_idx;
                match ch {
                    'X' => canvas.draw_pixel(px, py, black),
                    '#' => canvas.draw_pixel(px, py, white),
                    _ => {}
                }
            }
        }
    }
}

pub static MOUSE: Mutex<MouseState> = Mutex::new(MouseState::new());

unsafe fn mouse_wait_write() {
    let mut timeout = 100_000;
    while timeout > 0 && (inb(MOUSE_PORT_CMD) & 0x02) != 0 {
        timeout -= 1;
    }
}

unsafe fn mouse_wait_read() {
    let mut timeout = 100_000;
    while timeout > 0 && (inb(MOUSE_PORT_CMD) & 0x01) == 0 {
        timeout -= 1;
    }
}

unsafe fn mouse_write(byte: u8) {
    mouse_wait_write();
    outb(MOUSE_PORT_CMD, 0xD4); // Tell controller next byte is for mouse
    mouse_wait_write();
    outb(MOUSE_PORT_DATA, byte);
}

unsafe fn mouse_read() -> u8 {
    mouse_wait_read();
    inb(MOUSE_PORT_DATA)
}

pub fn init_mouse() {
    unsafe {
        // 1. Enable auxiliary mouse device on 8042 controller
        mouse_wait_write();
        outb(MOUSE_PORT_CMD, 0xA8);

        // 2. Read controller command byte
        mouse_wait_write();
        outb(MOUSE_PORT_CMD, 0x20);
        mouse_wait_read();
        let mut status = inb(MOUSE_PORT_DATA);

        // 3. Enable mouse interrupt (bit 1) and enable mouse clock (clear bit 5)
        status |= 0x02;
        status &= !0x20;

        // 4. Write back command byte
        mouse_wait_write();
        outb(MOUSE_PORT_CMD, 0x60);
        mouse_wait_write();
        outb(MOUSE_PORT_DATA, status);

        // 5. Send command to mouse: Set Defaults (0xF6)
        mouse_write(0xF6);
        let _ = mouse_read(); // Wait for ACK (0xFA)

        // 6. Enable Data Reporting (0xF4)
        mouse_write(0xF4);
        let _ = mouse_read(); // Wait for ACK (0xFA)
    }

    crate::serial_println!("[    0.000000] mouse0: PS/2 mouse initialized on port 0x60 irq 12 (streaming enabled)");
}

pub fn handle_mouse_byte(byte: u8) {
    MOUSE.lock().handle_byte(byte);
}

pub fn pop_mouse_event() -> Option<MouseEvent> {
    MOUSE.lock().pop_event()
}

