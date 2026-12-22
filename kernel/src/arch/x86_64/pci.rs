#![allow(dead_code)]
//! PCI Configuration Space Reader and Hardware Enumerator

use super::io::{inl, outl};

const PCI_CONFIG_ADDRESS: u16 = 0x0CF8;
const PCI_CONFIG_DATA: u16 = 0x0CFC;

#[derive(Debug, Clone, Copy)]
pub struct PciDevice {
    pub bus: u8,
    pub slot: u8,
    pub func: u8,
    pub vendor_id: u16,
    pub device_id: u16,
    pub class_code: u8,
    pub subclass: u8,
    pub bar0: u32,
}

pub unsafe fn pci_read_u32(bus: u8, slot: u8, func: u8, offset: u8) -> u32 {
    let address = (1u32 << 31)
        | ((bus as u32) << 16)
        | ((slot as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC);
    outl(PCI_CONFIG_ADDRESS, address);
    inl(PCI_CONFIG_DATA)
}

pub unsafe fn pci_write_u32(bus: u8, slot: u8, func: u8, offset: u8, value: u32) {
    let address = (1u32 << 31)
        | ((bus as u32) << 16)
        | ((slot as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC);
    outl(PCI_CONFIG_ADDRESS, address);
    outl(PCI_CONFIG_DATA, value);
}

pub unsafe fn pci_read_u16(bus: u8, slot: u8, func: u8, offset: u8) -> u16 {
    let dword = pci_read_u32(bus, slot, func, offset);
    ((dword >> ((offset & 2) * 8)) & 0xFFFF) as u16
}

/// Find a PCI display controller or Bochs/QEMU VGA adapter
pub fn find_vga_device() -> Option<PciDevice> {
    unsafe {
        for bus in 0..=4 {
            for slot in 0..32 {
                let vendor = pci_read_u16(bus, slot, 0, 0);
                if vendor == 0xFFFF || vendor == 0x0000 {
                    continue;
                }
                let device = pci_read_u16(bus, slot, 0, 2);
                let class_word = pci_read_u16(bus, slot, 0, 0x0A);
                let class_code = (class_word >> 8) as u8;
                let subclass = (class_word & 0xFF) as u8;

                // Check for Class 0x03 (Display) or QEMU/Bochs VGA (0x1234:0x1111)
                if class_code == 0x03 || (vendor == 0x1234 && device == 0x1111) {
                    let bar0 = pci_read_u32(bus, slot, 0, 0x10);
                    // Enable Memory Space (bit 1) and Bus Master (bit 2)
                    let cmd = pci_read_u16(bus, slot, 0, 0x04);
                    pci_write_u32(bus, slot, 0, 0x04, (cmd as u32) | 0x07);

                    return Some(PciDevice {
                        bus,
                        slot,
                        func: 0,
                        vendor_id: vendor,
                        device_id: device,
                        class_code,
                        subclass,
                        bar0: bar0 & 0xFFFFFFF0,
                    });
                }
            }
        }
    }
    None
}

/// Find a VirtIO Block PCI device (Vendor 0x1AF4, Device 0x1001)
pub fn find_virtio_blk() -> Option<(u16, u64)> {
    unsafe {
        for bus in 0..=4 {
            for slot in 0..32 {
                let vendor = pci_read_u16(bus, slot, 0, 0);
                if vendor == 0x1AF4 {
                    let device = pci_read_u16(bus, slot, 0, 2);
                    if device == 0x1001 {
                        let bar0 = pci_read_u32(bus, slot, 0, 0x10);
                        let io_base = (bar0 & 0xFFFC) as u16;
                        let cmd = pci_read_u16(bus, slot, 0, 0x04);
                        pci_write_u32(bus, slot, 0, 0x04, (cmd as u32) | 0x07);

                        let cap_lo = inl(io_base + 0x14) as u64;
                        let cap_hi = inl(io_base + 0x18) as u64;
                        let sectors = (cap_hi << 32) | cap_lo;
                        return Some((io_base, sectors));
                    }
                }
            }
        }
    }
    None
}

/// Enumerate all PCI devices across buses 0..=4
pub fn enumerate_all_devices() -> alloc::vec::Vec<PciDevice> {
    extern crate alloc;
    let mut list = alloc::vec::Vec::new();
    unsafe {
        for bus in 0..=4 {
            for slot in 0..32 {
                let vendor = pci_read_u16(bus, slot, 0, 0);
                if vendor == 0xFFFF || vendor == 0x0000 {
                    continue;
                }
                let device = pci_read_u16(bus, slot, 0, 2);
                let class_word = pci_read_u16(bus, slot, 0, 0x0A);
                let class_code = (class_word >> 8) as u8;
                let subclass = (class_word & 0xFF) as u8;
                let bar0 = pci_read_u32(bus, slot, 0, 0x10);
                list.push(PciDevice {
                    bus,
                    slot,
                    func: 0,
                    vendor_id: vendor,
                    device_id: device,
                    class_code,
                    subclass,
                    bar0,
                });
            }
        }
    }
    list
}

/// Find a VirtIO Network PCI device (Vendor 0x1AF4, Device 0x1000)
pub fn find_virtio_net() -> Option<u16> {
    unsafe {
        for bus in 0..=4 {
            for slot in 0..32 {
                let vendor = pci_read_u16(bus, slot, 0, 0);
                if vendor == 0x1AF4 {
                    let device = pci_read_u16(bus, slot, 0, 2);
                    if device == 0x1000 {
                        let bar0 = pci_read_u32(bus, slot, 0, 0x10);
                        let io_base = (bar0 & 0xFFFC) as u16;
                        let cmd = pci_read_u16(bus, slot, 0, 0x04);
                        pci_write_u32(bus, slot, 0, 0x04, (cmd as u32) | 0x07);
                        return Some(io_base);
                    }
                }
            }
        }
    }
    None
}

/// Find an AHCI SATA controller (Class 0x01, Subclass 0x06) and return its BAR5 ABAR MMIO base
pub fn find_ahci_abar() -> Option<usize> {
    unsafe {
        for bus in 0..=4 {
            for slot in 0..32 {
                let vendor = pci_read_u16(bus, slot, 0, 0);
                if vendor == 0xFFFF || vendor == 0x0000 {
                    continue;
                }
                let class_word = pci_read_u16(bus, slot, 0, 0x0A);
                let class_code = (class_word >> 8) as u8;
                let subclass = (class_word & 0xFF) as u8;
                if class_code == 0x01 && subclass == 0x06 {
                    let cmd = pci_read_u16(bus, slot, 0, 0x04);
                    pci_write_u32(bus, slot, 0, 0x04, (cmd as u32) | 0x06);
                    let bar5 = pci_read_u32(bus, slot, 0, 0x24) & 0xFFFF_FFF0;
                    if bar5 != 0 {
                        return Some(bar5 as usize);
                    }
                }
            }
        }
    }
    None
}
