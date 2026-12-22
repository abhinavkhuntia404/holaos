//! HOLA OS ACPI Table Parser (RSDT, MADT, FADT) & Local APIC Probe (HOLA 3.0: FR-3.1)

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct AcpiSdtHeader {
    pub signature: [u8; 4],
    pub length: u32,
    pub revision: u8,
    pub checksum: u8,
    pub oem_id: [u8; 6],
    pub oem_table_id: [u8; 8],
    pub oem_revision: u32,
    pub creator_id: u32,
    pub creator_revision: u32,
}

#[derive(Debug, Clone)]
pub struct AcpiPlatformInfo {
    pub rsdp_found: bool,
    pub rsdp_addr: u64,
    pub rsdt_addr: u32,
    pub oem_id: [u8; 6],
    pub revision: u8,
    pub lapic_addr: u32,
    pub ioapic_addr: u32,
    pub cpu_apic_ids: Vec<u8>,
    pub pm1a_cnt_blk: u32,
    pub fadt_found: bool,
    pub madt_found: bool,
}

impl AcpiPlatformInfo {
    pub const fn empty() -> Self {
        Self {
            rsdp_found: false,
            rsdp_addr: 0,
            rsdt_addr: 0,
            oem_id: *b"HOLA  ",
            revision: 0,
            lapic_addr: 0xFEE0_0000,
            ioapic_addr: 0xFEC0_0000,
            cpu_apic_ids: Vec::new(),
            pm1a_cnt_blk: 0x604,
            fadt_found: false,
            madt_found: false,
        }
    }
}

fn validate_sdt_checksum(addr: usize, len: usize) -> bool {
    if addr == 0 || len < core::mem::size_of::<AcpiSdtHeader>() || len > 65536 {
        return false;
    }
    let slice = unsafe { core::slice::from_raw_parts(addr as *const u8, len) };
    let mut sum: u8 = 0;
    for &b in slice {
        sum = sum.wrapping_add(b);
    }
    sum == 0
}

/// Discover RSDP and parse RSDT, MADT (APIC), and FADT (FACP) tables
pub fn parse_acpi_tables() -> AcpiPlatformInfo {
    let mut info = AcpiPlatformInfo::empty();
    let signature = b"RSD PTR ";

    let mut addr = 0x000E_0000usize;
    while addr < 0x0010_0000 {
        let ptr = addr as *const u8;
        let matches = unsafe { core::slice::from_raw_parts(ptr, 8) == signature };
        if matches {
            let bytes = unsafe { core::slice::from_raw_parts(ptr, 36) };
            let mut sum: u8 = 0;
            for b in &bytes[..20] {
                sum = sum.wrapping_add(*b);
            }
            if sum == 0 {
                info.rsdp_found = true;
                info.rsdp_addr = addr as u64;
                info.oem_id.copy_from_slice(&bytes[9..15]);
                info.revision = bytes[15];
                info.rsdt_addr = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
                break;
            }
        }
        addr += 16;
    }

    if !info.rsdp_found || info.rsdt_addr == 0 {
        info.cpu_apic_ids.push(0);
        return info;
    }

    let rsdt_ptr = info.rsdt_addr as usize;
    let rsdt_hdr = unsafe { core::ptr::read_unaligned(rsdt_ptr as *const AcpiSdtHeader) };
    let rsdt_len = rsdt_hdr.length as usize;
    if !validate_sdt_checksum(rsdt_ptr, rsdt_len) {
        info.cpu_apic_ids.push(0);
        return info;
    }

    let hdr_sz = core::mem::size_of::<AcpiSdtHeader>();
    let entry_count = (rsdt_len - hdr_sz) / 4;
    for i in 0..entry_count {
        let entry_ptr = (rsdt_ptr + hdr_sz + i * 4) as *const u32;
        let tbl_addr = unsafe { core::ptr::read_unaligned(entry_ptr) } as usize;
        if tbl_addr == 0 {
            continue;
        }
        let tbl_hdr = unsafe { core::ptr::read_unaligned(tbl_addr as *const AcpiSdtHeader) };
        let tbl_len = tbl_hdr.length as usize;
        if !validate_sdt_checksum(tbl_addr, tbl_len) {
            continue;
        }

        if &tbl_hdr.signature == b"APIC" && tbl_len >= hdr_sz + 8 {
            info.madt_found = true;
            let bytes = unsafe { core::slice::from_raw_parts(tbl_addr as *const u8, tbl_len) };
            info.lapic_addr = u32::from_le_bytes([
                bytes[hdr_sz], bytes[hdr_sz + 1], bytes[hdr_sz + 2], bytes[hdr_sz + 3],
            ]);
            let mut off = hdr_sz + 8;
            while off + 2 <= tbl_len {
                let rec_type = bytes[off];
                let rec_len = bytes[off + 1] as usize;
                if rec_len < 2 || off + rec_len > tbl_len {
                    break;
                }
                if rec_type == 0 && rec_len >= 8 {
                    // Processor Local APIC
                    let flags = u32::from_le_bytes([
                        bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7],
                    ]);
                    if (flags & 1) != 0 {
                        info.cpu_apic_ids.push(bytes[off + 3]);
                    }
                } else if rec_type == 1 && rec_len >= 12 {
                    // I/O APIC
                    info.ioapic_addr = u32::from_le_bytes([
                        bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7],
                    ]);
                }
                off += rec_len;
            }
        } else if &tbl_hdr.signature == b"FACP" && tbl_len >= 68 {
            info.fadt_found = true;
            let bytes = unsafe { core::slice::from_raw_parts(tbl_addr as *const u8, tbl_len) };
            info.pm1a_cnt_blk = u32::from_le_bytes([bytes[64], bytes[65], bytes[66], bytes[67]]);
        }
    }

    if info.cpu_apic_ids.is_empty() {
        info.cpu_apic_ids.push(0);
    }

    info
}

/// Read Local APIC ID and Version from MMIO registers (safe when identity-mapped)
pub fn read_lapic_id_and_version(lapic_base: u32) -> (u32, u32) {
    if lapic_base == 0 {
        return (0, 0);
    }
    unsafe {
        let id = core::ptr::read_volatile((lapic_base as usize + 0x20) as *const u32) >> 24;
        let ver = core::ptr::read_volatile((lapic_base as usize + 0x30) as *const u32) & 0xFF;
        (id, ver)
    }
}

/// ACPI S5 Soft Power-Off via FADT PM1a_CNT_BLK (with QEMU/Bochs fallback)
pub fn acpi_poweroff(pm1a_cnt_blk: u32) -> ! {
    unsafe {
        if pm1a_cnt_blk != 0 {
            crate::arch::x86_64::io::outw(pm1a_cnt_blk as u16, 0x2000);
        }
        crate::arch::x86_64::io::outw(0x0604, 0x2000);
        crate::arch::x86_64::io::outw(0xB004, 0x2000);
        crate::arch::x86_64::io::outb(0xF4, 0x00);
        loop {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}

/// Hardware Reset via PCI Reset Control (0xCF9) and 8042 Keyboard Controller (0x64)
pub fn acpi_reboot() -> ! {
    unsafe {
        crate::arch::x86_64::io::outb(0xCF9, 0x06);
        crate::arch::x86_64::io::outb(0x64, 0xFE);
        loop {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}
