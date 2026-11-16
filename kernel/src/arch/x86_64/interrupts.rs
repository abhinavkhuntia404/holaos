use super::io::{outb, io_wait};

const PIC1_CMD: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD: u16 = 0xA0;
const PIC2_DATA: u16 = 0xA1;

const PIT_CHANNEL_0: u16 = 0x40;
const PIT_COMMAND: u16 = 0x43;
const PIT_BASE_FREQUENCY: u32 = 1193182;

/// Remap the legacy 8259 PIC to vectors 32..47 to avoid conflicts with CPU exceptions (0..31)
pub fn init_pic() {
    unsafe {
        // ICW1: Start initialization in cascade mode
        outb(PIC1_CMD, 0x11);
        io_wait();
        outb(PIC2_CMD, 0x11);
        io_wait();

        // ICW2: Vector offsets (Master = 32, Slave = 40)
        outb(PIC1_DATA, 32);
        io_wait();
        outb(PIC2_DATA, 40);
        io_wait();

        // ICW3: Cascade setup
        outb(PIC1_DATA, 0x04); // Master: IRQ2 connects to Slave
        io_wait();
        outb(PIC2_DATA, 0x02); // Slave: cascade identity 2
        io_wait();

        // ICW4: 8086 mode
        outb(PIC1_DATA, 0x01);
        io_wait();
        outb(PIC2_DATA, 0x01);
        io_wait();

        // Unmask IRQ0 (Timer), IRQ1 (Keyboard), IRQ2 (Cascade line to PIC2) on Master
        // Unmask IRQ12 (PS/2 Mouse) on Slave
        outb(PIC1_DATA, 0xF8); // 11111000b: IRQ0, IRQ1, IRQ2 unmasked
        outb(PIC2_DATA, 0xEF); // 11101111b: IRQ12 (bit 4) unmasked
    }
}

/// Initialize Intel 8254 Programmable Interval Timer (PIT) for periodic ticks
pub fn init_pit(frequency_hz: u32) {
    let divisor = (PIT_BASE_FREQUENCY / frequency_hz) as u16;

    unsafe {
        // Channel 0, access mode lo/hi byte, mode 3 (square wave), binary
        outb(PIT_COMMAND, 0x36);
        io_wait();
        // Divisor low byte
        outb(PIT_CHANNEL_0, (divisor & 0xFF) as u8);
        io_wait();
        // Divisor high byte
        outb(PIT_CHANNEL_0, ((divisor >> 8) & 0xFF) as u8);
    }
}

/// Send End-of-Interrupt (EOI) to PIC controllers
#[allow(dead_code)]
pub fn send_eoi(irq: u8) {
    unsafe {
        if irq >= 8 {
            outb(PIC2_CMD, 0x20);
        }
        outb(PIC1_CMD, 0x20);
    }
}
