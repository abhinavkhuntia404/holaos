use core::fmt;
use spin::Mutex;
use super::io::{inb, outb};

pub const COM1_BASE: u16 = 0x3F8;

pub struct SerialPort {
    port: u16,
}

impl SerialPort {
    pub const unsafe fn new(port: u16) -> Self {
        Self { port }
    }

    /// Initialize the 16550 UART serial controller.
    pub fn init(&mut self) {
        unsafe {
            // Disable all interrupts
            outb(self.port + 1, 0x00);
            // Enable DLAB (set baud rate divisor)
            outb(self.port + 3, 0x80);
            // Set divisor to 3 (lo byte) 38400 baud
            outb(self.port + 0, 0x03);
            outb(self.port + 1, 0x00);
            // 8 bits, no parity, one stop bit
            outb(self.port + 3, 0x03);
            // Enable FIFO, clear them, with 14-byte threshold
            outb(self.port + 2, 0xC7);
            // IRQs enabled, RTS/DSR set
            outb(self.port + 4, 0x0B);
        }
    }

    fn line_status(&self) -> u8 {
        unsafe { inb(self.port + 5) }
    }

    /// Send a single byte over the serial line.
    pub fn send_byte(&mut self, byte: u8) {
        // Wait for the transmit buffer to empty (LSR bit 5 = 0x20)
        while (self.line_status() & 0x20) == 0 {
            core::hint::spin_loop();
        }
        unsafe {
            outb(self.port, byte);
        }
    }

    /// Check if a byte is available to read (LSR bit 0 = 0x01).
    #[allow(dead_code)]
    pub fn is_data_ready(&self) -> bool {
        (self.line_status() & 0x01) != 0
    }

    /// Receive a single byte from the serial line.
    #[allow(dead_code)]
    pub fn receive_byte(&mut self) -> Option<u8> {
        if self.is_data_ready() {
            Some(unsafe { inb(self.port) })
        } else {
            None
        }
    }
}

impl fmt::Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            if byte == b'\n' {
                self.send_byte(b'\r');
            }
            self.send_byte(byte);
        }
        Ok(())
    }
}

pub static SERIAL1: Mutex<SerialPort> = Mutex::new(unsafe { SerialPort::new(COM1_BASE) });

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    SERIAL1.lock().write_fmt(args).expect("Printing to serial failed");
}

#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => {
        $crate::arch::x86_64::serial::_print(format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! serial_println {
    () => ($crate::serial_print!("\n"));
    ($($arg:tt)*) => ($crate::serial_print!("{}\n", format_args!($($arg)*)));
}

