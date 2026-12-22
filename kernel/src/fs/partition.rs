//! HOLA OS Partition Management (FR-503)
//! Master Boot Record (MBR) and partition table parser, boundary verification, and partition devices.

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use super::block::{BlockDevice, SECTOR_SIZE};

#[derive(Debug, Clone, Copy)]
pub struct PartitionInfo {
    pub index: usize,
    pub is_bootable: bool,
    pub part_type: u8,
    pub lba_start: u64,
    pub sector_count: u64,
}

impl PartitionInfo {
    pub fn is_fat32(&self) -> bool {
        self.part_type == 0x0B || self.part_type == 0x0C
    }
}

/// A block device representing a single partition on a disk
pub struct PartitionDevice<'a> {
    device: &'a dyn BlockDevice,
    pub lba_start: u64,
    pub sector_count: u64,
    pub part_type: u8,
}

impl<'a> PartitionDevice<'a> {
    pub fn new(device: &'a dyn BlockDevice, info: &PartitionInfo) -> Self {
        Self {
            device,
            lba_start: info.lba_start,
            sector_count: info.sector_count,
            part_type: info.part_type,
        }
    }
}

impl<'a> BlockDevice for PartitionDevice<'a> {
    fn read_sector(&self, sector: u64, buf: &mut [u8]) -> Result<(), &'static str> {
        if sector >= self.sector_count {
            return Err("PartitionDevice: sector exceeds partition bounds");
        }
        self.device.read_sector(self.lba_start + sector, buf)
    }

    fn write_sector(&self, sector: u64, buf: &[u8]) -> Result<(), &'static str> {
        if sector >= self.sector_count {
            return Err("PartitionDevice: sector exceeds partition bounds");
        }
        self.device.write_sector(self.lba_start + sector, buf)
    }

    fn sector_count(&self) -> u64 {
        self.sector_count
    }

    fn flush(&self) -> Result<(), &'static str> {
        self.device.flush()
    }
}

/// Parse Master Boot Record (MBR) from sector 0 of a block device
pub fn parse_mbr(device: &dyn BlockDevice) -> Result<Vec<PartitionInfo>, &'static str> {
    let mut buf = [0u8; SECTOR_SIZE];
    device.read_sector(0, &mut buf)?;

    // Check MBR boot signature 0x55, 0xAA at offsets 510, 511
    if buf[510] != 0x55 || buf[511] != 0xAA {
        return Err("MBR: invalid boot signature (expected 0x55AA)");
    }

    let mut partitions = Vec::new();

    // 4 partition entries located at 0x1BE (446)
    for i in 0..4 {
        let offset = 446 + (i * 16);
        let status = buf[offset];
        let part_type = buf[offset + 4];
        let lba_start = u32::from_le_bytes([
            buf[offset + 8], buf[offset + 9], buf[offset + 10], buf[offset + 11],
        ]) as u64;
        let sector_count = u32::from_le_bytes([
            buf[offset + 12], buf[offset + 13], buf[offset + 14], buf[offset + 15],
        ]) as u64;

        if part_type != 0 && sector_count > 0 {
            partitions.push(PartitionInfo {
                index: i + 1,
                is_bootable: (status == 0x80),
                part_type,
                lba_start,
                sector_count,
            });
        }
    }

    Ok(partitions)
}

/// Format sector 0 with a valid MBR containing a primary FAT32 partition
pub fn write_mbr_fat32(device: &dyn BlockDevice, lba_start: u32, sector_count: u32) -> Result<(), &'static str> {
    let mut mbr = [0u8; SECTOR_SIZE];

    // Partition 1 at offset 446 (0x1BE)
    let p = 446;
    mbr[p] = 0x80;     // Bootable
    mbr[p + 4] = 0x0C; // FAT32 with LBA

    // LBA Start
    let start_bytes = lba_start.to_le_bytes();
    mbr[p + 8..p + 12].copy_from_slice(&start_bytes);

    // Sector Count
    let count_bytes = sector_count.to_le_bytes();
    mbr[p + 12..p + 16].copy_from_slice(&count_bytes);

    // Boot Signature 0x55AA
    mbr[510] = 0x55;
    mbr[511] = 0xAA;

    device.write_sector(0, &mbr)
}

