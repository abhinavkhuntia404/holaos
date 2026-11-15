use core::fmt;
use spin::Mutex;

const VGA_BUFFER: *mut u8 = 0x000B_8000 as *mut u8;
const VGA_WIDTH: usize = 80;
const VGA_HEIGHT: usize = 25;

/// Color codes for VGA text mode
#[allow(dead_code)]
pub mod color {
    pub const BLACK: u8 = 0x00;
    pub const BLUE: u8 = 0x01;
    pub const GREEN: u8 = 0x02;
    pub const CYAN: u8 = 0x03;
    pub const RED: u8 = 0x04;
    pub const MAGENTA: u8 = 0x05;
    pub const BROWN: u8 = 0x06;
    pub const LIGHT_GRAY: u8 = 0x07;
    pub const DARK_GRAY: u8 = 0x08;
    pub const LIGHT_BLUE: u8 = 0x09;
    pub const LIGHT_GREEN: u8 = 0x0A;
    pub const LIGHT_CYAN: u8 = 0x0B;
    pub const LIGHT_RED: u8 = 0x0C;
    pub const PINK: u8 = 0x0D;
    pub const YELLOW: u8 = 0x0E;
    pub const WHITE: u8 = 0x0F;

    pub const fn make_attr(fg: u8, bg: u8) -> u8 {
        (bg << 4) | (fg & 0x0F)
    }
}

pub struct VgaWriter {
    row: usize,
    col: usize,
    attr: u8,
}

impl VgaWriter {
    pub const fn new() -> Self {
        Self {
            row: 0,
            col: 0,
            attr: color::make_attr(color::LIGHT_CYAN, color::BLACK),
        }
    }

    #[allow(dead_code)]
    pub fn set_attr(&mut self, attr: u8) {
        self.attr = attr;
    }

    pub fn clear(&mut self) {
        unsafe {
            for i in 0..(VGA_WIDTH * VGA_HEIGHT) {
                *VGA_BUFFER.add(i * 2) = b' ';
                *VGA_BUFFER.add(i * 2 + 1) = self.attr;
            }
        }
        self.row = 0;
        self.col = 0;
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            0x08 | 0x7F => {
                // Backspace
                if self.col > 0 {
                    self.col -= 1;
                    unsafe {
                        let offset = (self.row * VGA_WIDTH + self.col) * 2;
                        *VGA_BUFFER.add(offset) = b' ';
                        *VGA_BUFFER.add(offset + 1) = self.attr;
                    }
                }
            }
            b'\r' => {
                self.col = 0;
            }
            b => {
                if self.col >= VGA_WIDTH {
                    self.new_line();
                }
                unsafe {
                    let offset = (self.row * VGA_WIDTH + self.col) * 2;
                    *VGA_BUFFER.add(offset) = b;
                    *VGA_BUFFER.add(offset + 1) = self.attr;
                }
                self.col += 1;
            }
        }
    }

    pub fn write_str(&mut self, s: &str) {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
    }

    fn new_line(&mut self) {
        self.col = 0;
        if self.row < VGA_HEIGHT - 1 {
            self.row += 1;
        } else {
            // Scroll the screen up by one row
            unsafe {
                for y in 1..VGA_HEIGHT {
                    let src = VGA_BUFFER.add(y * VGA_WIDTH * 2);
                    let dst = VGA_BUFFER.add((y - 1) * VGA_WIDTH * 2);
                    core::ptr::copy(src, dst, VGA_WIDTH * 2);
                }
                // Blank the bottom row
                let last_row = VGA_BUFFER.add((VGA_HEIGHT - 1) * VGA_WIDTH * 2);
                for x in 0..VGA_WIDTH {
                    *last_row.add(x * 2) = b' ';
                    *last_row.add(x * 2 + 1) = self.attr;
                }
            }
        }
    }
}

impl fmt::Write for VgaWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_str(s);
        Ok(())
    }
}

pub static VGA_WRITER: Mutex<VgaWriter> = Mutex::new(VgaWriter::new());

pub fn init_vga() {
    VGA_WRITER.lock().clear();
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    VGA_WRITER.lock().write_fmt(args).ok();
}
