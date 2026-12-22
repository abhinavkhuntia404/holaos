use spin::Mutex;

const BUFFER_SIZE: usize = 128;

pub struct KeyboardQueue {
    buffer: [char; BUFFER_SIZE],
    read_idx: usize,
    write_idx: usize,
}

impl KeyboardQueue {
    pub const fn new() -> Self {
        Self {
            buffer: ['\0'; BUFFER_SIZE],
            read_idx: 0,
            write_idx: 0,
        }
    }

    pub fn push(&mut self, c: char) {
        let next = (self.write_idx + 1) % BUFFER_SIZE;
        if next != self.read_idx {
            self.buffer[self.write_idx] = c;
            self.write_idx = next;
        }
    }

    pub fn pop(&mut self) -> Option<char> {
        if self.read_idx == self.write_idx {
            None
        } else {
            let c = self.buffer[self.read_idx];
            self.read_idx = (self.read_idx + 1) % BUFFER_SIZE;
            Some(c)
        }
    }
}

pub static KEYBOARD_QUEUE: Mutex<KeyboardQueue> = Mutex::new(KeyboardQueue::new());
static SHIFT_ACTIVE: Mutex<bool> = Mutex::new(false);
static CTRL_ACTIVE: Mutex<bool> = Mutex::new(false);
static ALT_ACTIVE: Mutex<bool> = Mutex::new(false);

pub fn push_char(c: char) {
    KEYBOARD_QUEUE.lock().push(c);
}

pub fn pop_char() -> Option<char> {
    KEYBOARD_QUEUE.lock().pop()
}

pub fn handle_scancode(scancode: u8) {
    // Check shift / ctrl press & release
    match scancode {
        0x2A | 0x36 => {
            *SHIFT_ACTIVE.lock() = true;
            return;
        }
        0xAA | 0xB6 => {
            *SHIFT_ACTIVE.lock() = false;
            return;
        }
        0x1D => {
            *CTRL_ACTIVE.lock() = true;
            return;
        }
        0x9D => {
            *CTRL_ACTIVE.lock() = false;
            return;
        }
        0x38 => {
            *ALT_ACTIVE.lock() = true;
            return;
        }
        0xB8 => {
            *ALT_ACTIVE.lock() = false;
            return;
        }
        _ => {}
    }

    // Ignore key release scancodes (bit 7 set)
    if (scancode & 0x80) != 0 {
        return;
    }

    let is_alt = *ALT_ACTIVE.lock();
    if is_alt {
        match scancode {
            0x0F => { push_char('\x11'); return; } // Alt+Tab: Focus next window
            0x3E => { push_char('\x12'); return; } // Alt+F4: Close focused window
            0x02 => { push_char('\x13'); return; } // Alt+1: Workspace 1
            0x03 => { push_char('\x14'); return; } // Alt+2: Workspace 2
            0x04 => { push_char('\x15'); return; } // Alt+3: Workspace 3
            0x05 => { push_char('\x17'); return; } // Alt+4: Workspace 4
            _ => {}
        }
    }

    let is_ctrl = *CTRL_ACTIVE.lock();
    if is_ctrl {
        match scancode {
            0x2E => {
                push_char('\x03'); // Ctrl+C
                return;
            }
            0x2F => {
                push_char('\x16'); // Ctrl+V
                return;
            }
            _ => {}
        }
    }

    let is_shift = *SHIFT_ACTIVE.lock();
    if let Some(ch) = scancode_to_char(scancode, is_shift) {
        push_char(ch);
    }
}

pub fn scancode_to_char(scancode: u8, shift: bool) -> Option<char> {
    match scancode {
        0x02 => Some(if shift { '!' } else { '1' }),
        0x03 => Some(if shift { '@' } else { '2' }),
        0x04 => Some(if shift { '#' } else { '3' }),
        0x05 => Some(if shift { '$' } else { '4' }),
        0x06 => Some(if shift { '%' } else { '5' }),
        0x07 => Some(if shift { '^' } else { '6' }),
        0x08 => Some(if shift { '&' } else { '7' }),
        0x09 => Some(if shift { '*' } else { '8' }),
        0x0A => Some(if shift { '(' } else { '9' }),
        0x0B => Some(if shift { ')' } else { '0' }),
        0x0C => Some(if shift { '_' } else { '-' }),
        0x0D => Some(if shift { '+' } else { '=' }),
        0x0E => Some('\x08'), // Backspace
        0x10 => Some(if shift { 'Q' } else { 'q' }),
        0x11 => Some(if shift { 'W' } else { 'w' }),
        0x12 => Some(if shift { 'E' } else { 'e' }),
        0x13 => Some(if shift { 'R' } else { 'r' }),
        0x14 => Some(if shift { 'T' } else { 't' }),
        0x15 => Some(if shift { 'Y' } else { 'y' }),
        0x16 => Some(if shift { 'U' } else { 'u' }),
        0x17 => Some(if shift { 'I' } else { 'i' }),
        0x18 => Some(if shift { 'O' } else { 'o' }),
        0x19 => Some(if shift { 'P' } else { 'p' }),
        0x1C => Some('\n'), // Enter
        0x1E => Some(if shift { 'A' } else { 'a' }),
        0x1F => Some(if shift { 'S' } else { 's' }),
        0x20 => Some(if shift { 'D' } else { 'd' }),
        0x21 => Some(if shift { 'F' } else { 'f' }),
        0x22 => Some(if shift { 'G' } else { 'g' }),
        0x23 => Some(if shift { 'H' } else { 'h' }),
        0x24 => Some(if shift { 'J' } else { 'j' }),
        0x25 => Some(if shift { 'K' } else { 'k' }),
        0x26 => Some(if shift { 'L' } else { 'l' }),
        0x27 => Some(if shift { ':' } else { ';' }),
        0x28 => Some(if shift { '"' } else { '\'' }),
        0x2C => Some(if shift { 'Z' } else { 'z' }),
        0x2D => Some(if shift { 'X' } else { 'x' }),
        0x2E => Some(if shift { 'C' } else { 'c' }),
        0x2F => Some(if shift { 'V' } else { 'v' }),
        0x30 => Some(if shift { 'B' } else { 'b' }),
        0x31 => Some(if shift { 'N' } else { 'n' }),
        0x32 => Some(if shift { 'M' } else { 'm' }),
        0x33 => Some(if shift { '<' } else { ',' }),
        0x34 => Some(if shift { '>' } else { '.' }),
        0x35 => Some(if shift { '?' } else { '/' }),
        0x39 => Some(' '), // Space
        _ => None,
    }
}
