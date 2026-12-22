//! HOLA OS Block Device Architecture
//! Standard 512-byte sector block device trait, RAM block device, and I/O error definitions.

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use spin::Mutex;

pub const SECTOR_SIZE: usize = 512;

/// Generic Block Device Interface for 512-byte sector storage media
pub trait BlockDevice: Send + Sync {
    /// Read a single 512-byte sector into the provided buffer
    fn read_sector(&self, sector: u64, buf: &mut [u8]) -> Result<(), &'static str>;

    /// Write a single 512-byte sector from the provided buffer
    fn write_sector(&self, sector: u64, buf: &[u8]) -> Result<(), &'static str>;

    /// Return the total number of 512-byte sectors on this device
    fn sector_count(&self) -> u64;

    /// Return total device capacity in bytes
    fn capacity_bytes(&self) -> u64 {
        self.sector_count() * (SECTOR_SIZE as u64)
    }

    /// Flush any dirty caches to physical media
    fn flush(&self) -> Result<(), &'static str> {
        Ok(())
    }
}

/// In-Memory RAM Block Device (used for temporary drives, ramdisks, and testing)
pub struct RamBlockDevice {
    data: Mutex<Vec<u8>>,
    sector_count: u64,
}

impl RamBlockDevice {
    /// Create a RAM block device with the specified number of 512-byte sectors
    pub fn new(sector_count: u64) -> Self {
        let total_bytes = (sector_count as usize) * SECTOR_SIZE;
        let mut data = Vec::with_capacity(total_bytes);
        data.resize(total_bytes, 0);

        Self {
            data: Mutex::new(data),
            sector_count,
        }
    }
}

impl BlockDevice for RamBlockDevice {
    fn read_sector(&self, sector: u64, buf: &mut [u8]) -> Result<(), &'static str> {
        if sector >= self.sector_count {
            return Err("RamBlockDevice: sector out of bounds");
        }
        if buf.len() < SECTOR_SIZE {
            return Err("RamBlockDevice: buffer too small");
        }

        let start = (sector as usize) * SECTOR_SIZE;
        let guard = self.data.lock();
        buf[..SECTOR_SIZE].copy_from_slice(&guard[start..start + SECTOR_SIZE]);
        Ok(())
    }

    fn write_sector(&self, sector: u64, buf: &[u8]) -> Result<(), &'static str> {
        if sector >= self.sector_count {
            return Err("RamBlockDevice: sector out of bounds");
        }
        if buf.len() < SECTOR_SIZE {
            return Err("RamBlockDevice: buffer too small");
        }

        let start = (sector as usize) * SECTOR_SIZE;
        let mut guard = self.data.lock();
        guard[start..start + SECTOR_SIZE].copy_from_slice(&buf[..SECTOR_SIZE]);
        Ok(())
    }

    fn sector_count(&self) -> u64 {
        self.sector_count
    }
}

