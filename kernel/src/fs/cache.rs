//! HOLA OS Storage Block Cache (FR-506)
//! Sector cache with dirty block tracking and synchronized flush management.

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use spin::Mutex;
use super::block::{BlockDevice, SECTOR_SIZE};

const CACHE_CAPACITY: usize = 64;

#[derive(Clone)]
struct CacheEntry {
    sector: u64,
    data: [u8; SECTOR_SIZE],
    is_dirty: bool,
    is_valid: bool,
    access_counter: u64,
}

impl CacheEntry {
    const fn empty() -> Self {
        Self {
            sector: 0,
            data: [0u8; SECTOR_SIZE],
            is_dirty: false,
            is_valid: false,
            access_counter: 0,
        }
    }
}

pub struct BlockCache {
    entries: Mutex<Vec<CacheEntry>>,
    access_timer: Mutex<u64>,
}

impl BlockCache {
    pub fn new() -> Self {
        let mut entries = Vec::with_capacity(CACHE_CAPACITY);
        for _ in 0..CACHE_CAPACITY {
            entries.push(CacheEntry::empty());
        }
        Self {
            entries: Mutex::new(entries),
            access_timer: Mutex::new(0),
        }
    }

    /// Read sector through the cache
    pub fn read_sector(&self, device: &dyn BlockDevice, sector: u64, buf: &mut [u8]) -> Result<(), &'static str> {
        let mut entries = self.entries.lock();
        let mut timer = self.access_timer.lock();
        *timer += 1;
        let now = *timer;

        // 1. Cache hit
        for entry in entries.iter_mut() {
            if entry.is_valid && entry.sector == sector {
                entry.access_counter = now;
                buf[..SECTOR_SIZE].copy_from_slice(&entry.data);
                return Ok(());
            }
        }

        // 2. Cache miss: find an empty entry or evict oldest
        let mut victim_idx = 0;
        let mut oldest_access = u64::MAX;

        for (i, entry) in entries.iter().enumerate() {
            if !entry.is_valid {
                victim_idx = i;
                break;
            }
            if entry.access_counter < oldest_access {
                oldest_access = entry.access_counter;
                victim_idx = i;
            }
        }

        // If victim is dirty, flush it first
        let victim = &mut entries[victim_idx];
        if victim.is_valid && victim.is_dirty {
            device.write_sector(victim.sector, &victim.data)?;
            victim.is_dirty = false;
        }

        // Read from device into victim
        device.read_sector(sector, &mut victim.data)?;
        victim.sector = sector;
        victim.is_valid = true;
        victim.is_dirty = false;
        victim.access_counter = now;

        buf[..SECTOR_SIZE].copy_from_slice(&victim.data);
        Ok(())
    }

    /// Write sector through the cache (write-back + write-through)
    pub fn write_sector(&self, device: &dyn BlockDevice, sector: u64, buf: &[u8]) -> Result<(), &'static str> {
        let mut entries = self.entries.lock();
        let mut timer = self.access_timer.lock();
        *timer += 1;
        let now = *timer;

        // Check if sector is already cached
        for entry in entries.iter_mut() {
            if entry.is_valid && entry.sector == sector {
                entry.data[..SECTOR_SIZE].copy_from_slice(&buf[..SECTOR_SIZE]);
                entry.is_dirty = true;
                entry.access_counter = now;
                return device.write_sector(sector, buf);
            }
        }

        // Write directly to device and populate cache
        device.write_sector(sector, buf)?;

        // Find slot to cache
        let mut slot_idx = 0;
        let mut oldest = u64::MAX;
        for (i, entry) in entries.iter().enumerate() {
            if !entry.is_valid {
                slot_idx = i;
                break;
            }
            if entry.access_counter < oldest {
                oldest = entry.access_counter;
                slot_idx = i;
            }
        }

        let slot = &mut entries[slot_idx];
        if slot.is_valid && slot.is_dirty {
            device.write_sector(slot.sector, &slot.data)?;
        }

        slot.sector = sector;
        slot.data[..SECTOR_SIZE].copy_from_slice(&buf[..SECTOR_SIZE]);
        slot.is_valid = true;
        slot.is_dirty = false;
        slot.access_counter = now;

        Ok(())
    }

    /// Flush all dirty cache blocks to device
    pub fn flush(&self, device: &dyn BlockDevice) -> Result<(), &'static str> {
        let mut entries = self.entries.lock();
        for entry in entries.iter_mut() {
            if entry.is_valid && entry.is_dirty {
                device.write_sector(entry.sector, &entry.data)?;
                entry.is_dirty = false;
            }
        }
        device.flush()
    }
}
