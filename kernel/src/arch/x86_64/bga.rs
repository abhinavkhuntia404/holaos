#![allow(dead_code)]
//! Bochs Graphics Adapter (BGA) Driver for QEMU / Bochs / VirtualBox
//! Provides hardware-accelerated modesetting up to 1024x768x32bpp

use super::io::{inw, outw};
use super::pci::find_vga_device;

pub const VBE_DISPI_IOPORT_INDEX: u16 = 0x01CE;
pub const VBE_DISPI_IOPORT_DATA: u16 = 0x01CF;

pub const VBE_DISPI_INDEX_ID: u16 = 0;
pub const VBE_DISPI_INDEX_XRES: u16 = 1;
pub const VBE_DISPI_INDEX_YRES: u16 = 2;
pub const VBE_DISPI_INDEX_BPP: u16 = 3;
pub const VBE_DISPI_INDEX_ENABLE: u16 = 4;
pub const VBE_DISPI_INDEX_BANK: u16 = 5;
pub const VBE_DISPI_INDEX_VIRT_WIDTH: u16 = 6;
pub const VBE_DISPI_INDEX_VIRT_HEIGHT: u16 = 7;
pub const VBE_DISPI_INDEX_X_OFFSET: u16 = 8;
pub const VBE_DISPI_INDEX_Y_OFFSET: u16 = 9;

pub const VBE_DISPI_DISABLED: u16 = 0x00;
pub const VBE_DISPI_ENABLED: u16 = 0x01;
pub const VBE_DISPI_LFB_ENABLED: u16 = 0x40;
pub const VBE_DISPI_NOCLEARMEM: u16 = 0x80;

#[derive(Debug, Clone, Copy)]
pub struct FramebufferConfig {
    pub base_address: usize,
    pub width: usize,
    pub height: usize,
    pub bpp: usize,
    pub pitch: usize,
}

pub static mut FRAMEBUFFER_INFO: FramebufferConfig = FramebufferConfig {
    base_address: 0xFD00_0000,
    width: 1024,
    height: 768,
    bpp: 32,
    pitch: 1024 * 4,
};

pub unsafe fn bga_read(index: u16) -> u16 {
    outw(VBE_DISPI_IOPORT_INDEX, index);
    inw(VBE_DISPI_IOPORT_DATA)
}

pub unsafe fn bga_write(index: u16, data: u16) {
    outw(VBE_DISPI_IOPORT_INDEX, index);
    outw(VBE_DISPI_IOPORT_DATA, data);
}

pub fn bga_is_available() -> bool {
    unsafe {
        let id = bga_read(VBE_DISPI_INDEX_ID);
        id >= 0xB0C0 && id <= 0xB0C6
    }
}

pub fn init_framebuffer(width: usize, height: usize, bpp: usize) -> Result<FramebufferConfig, &'static str> {
    if !bga_is_available() {
        return Err("Bochs Graphic Adapter (BGA) hardware ports not responding");
    }

    // Determine physical framebuffer base address via PCI configuration scan
    let mut fb_addr: usize = 0xFD00_0000;
    if let Some(pci_dev) = find_vga_device() {
        if pci_dev.bar0 != 0 {
            fb_addr = pci_dev.bar0 as usize;
            crate::serial_println!("[    0.000000] pci: found VGA display at {:02X}:{:02X}.0 (BAR0 LFB = 0x{:08X})",
                pci_dev.bus, pci_dev.slot, pci_dev.bar0);
        }
    } else {
        crate::serial_println!("[    0.000000] bga: PCI scan bypassed, using default LFB address 0x{:08X}", fb_addr);
    }

    unsafe {
        bga_write(VBE_DISPI_INDEX_ENABLE, VBE_DISPI_DISABLED);
        bga_write(VBE_DISPI_INDEX_XRES, width as u16);
        bga_write(VBE_DISPI_INDEX_YRES, height as u16);
        bga_write(VBE_DISPI_INDEX_BPP, bpp as u16);
        bga_write(VBE_DISPI_INDEX_ENABLE, VBE_DISPI_ENABLED | VBE_DISPI_LFB_ENABLED);

        FRAMEBUFFER_INFO = FramebufferConfig {
            base_address: fb_addr,
            width,
            height,
            bpp,
            pitch: width * (bpp / 8),
        };

        Ok(FRAMEBUFFER_INFO)
    }
}
