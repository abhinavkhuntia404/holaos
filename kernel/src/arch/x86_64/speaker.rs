//! HOLA OS PC Speaker Audio Driver (PIT Channel 2)
//! Generates hardware square-wave tones via ports 0x42, 0x43, and 0x61.

#![allow(dead_code)]

use super::io::{inb, outb};

/// Play a tone at `freq_hz` for `duration_ticks` (10ms per tick at 100 Hz)
pub fn play_tone(freq_hz: u32, duration_ticks: u64) {
    if freq_hz == 0 {
        return;
    }
    let divisor = 1_193_180u32 / freq_hz;
    unsafe {
        outb(0x43, 0xB6);
        outb(0x42, (divisor & 0xFF) as u8);
        outb(0x42, ((divisor >> 8) & 0xFF) as u8);

        let tmp = inb(0x61);
        if tmp != (tmp | 3) {
            outb(0x61, tmp | 3);
        }

        let start = super::idt::TIMER_TICKS;
        while super::idt::TIMER_TICKS.wrapping_sub(start) < duration_ticks {
            core::arch::asm!("pause");
        }

        let stop = inb(0x61) & 0xFC;
        outb(0x61, stop);
    }
}

/// Play a short commercial-grade UI chime
pub fn chime() {
    play_tone(880, 4);
    play_tone(1175, 6);
}
