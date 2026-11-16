#![allow(dead_code)]
//! Physical Memory Manager (PMM) - 4KB Page Frame Allocator
//! Uses a bitmap to track physical 4KB memory frames above the kernel heap & backbuffer.

use spin::Mutex;

pub const PAGE_SIZE: usize = 4096;
pub const PMM_START: usize = 0x0240_0000; // 36 MiB mark
pub const PMM_END: usize = 127 * 1024 * 1024; // 127 MiB (detected physical RAM)
pub const TOTAL_FRAMES: usize = (PMM_END - PMM_START) / PAGE_SIZE; // 23,296 frames (~91 MiB)
pub const BITMAP_WORDS: usize = (TOTAL_FRAMES + 63) / 64; // 364 u64 words

pub struct PhysicalMemoryManager {
    bitmap: [u64; BITMAP_WORDS],
    allocated_count: usize,
}

impl PhysicalMemoryManager {
    pub const fn new() -> Self {
        Self {
            bitmap: [0u64; BITMAP_WORDS],
            allocated_count: 0,
        }
    }

    /// Allocate a single 4KB physical frame, returning its physical base address
    pub fn allocate_frame(&mut self) -> Option<usize> {
        for word_idx in 0..BITMAP_WORDS {
            if self.bitmap[word_idx] != u64::MAX {
                // At least one bit is free in this word
                for bit_idx in 0..64 {
                    let frame_idx = word_idx * 64 + bit_idx;
                    if frame_idx >= TOTAL_FRAMES {
                        return None;
                    }

                    if (self.bitmap[word_idx] & (1u64 << bit_idx)) == 0 {
                        // Mark as allocated
                        self.bitmap[word_idx] |= 1u64 << bit_idx;
                        self.allocated_count += 1;
                        let phys_addr = PMM_START + (frame_idx * PAGE_SIZE);
                        return Some(phys_addr);
                    }
                }
            }
        }
        None
    }

    /// Free a previously allocated 4KB frame
    pub fn free_frame(&mut self, phys_addr: usize) -> bool {
        if phys_addr < PMM_START || phys_addr >= PMM_END || (phys_addr % PAGE_SIZE) != 0 {
            return false;
        }

        let frame_idx = (phys_addr - PMM_START) / PAGE_SIZE;
        let word_idx = frame_idx / 64;
        let bit_idx = frame_idx % 64;

        if (self.bitmap[word_idx] & (1u64 << bit_idx)) != 0 {
            self.bitmap[word_idx] &= !(1u64 << bit_idx);
            self.allocated_count = self.allocated_count.saturating_sub(1);
            true
        } else {
            false // Double free
        }
    }

    pub fn total_frames(&self) -> usize {
        TOTAL_FRAMES
    }

    pub fn allocated_frames(&self) -> usize {
        self.allocated_count
    }

    pub fn free_frames(&self) -> usize {
        TOTAL_FRAMES - self.allocated_count
    }
}

pub static PMM: Mutex<PhysicalMemoryManager> = Mutex::new(PhysicalMemoryManager::new());

pub fn init_pmm() {
    let pmm = PMM.lock();
    crate::serial_println!("[    0.000000] pmm: bitmap initialized ({} frames / {} MiB usable physical memory pool)",
        pmm.total_frames(), (pmm.total_frames() * PAGE_SIZE) / (1024 * 1024));
}

/// Run automated verification test of the physical frame allocator
pub fn verify_pmm() -> bool {
    let mut pmm = PMM.lock();
    let initial_free = pmm.free_frames();

    // 1. Allocate 3 frames
    let f1 = pmm.allocate_frame();
    let f2 = pmm.allocate_frame();
    let f3 = pmm.allocate_frame();

    if f1.is_none() || f2.is_none() || f3.is_none() {
        return false;
    }

    let addr1 = f1.unwrap();
    let addr2 = f2.unwrap();
    let addr3 = f3.unwrap();

    // Verify frames are unique and 4KB aligned
    if addr1 == addr2 || addr2 == addr3 || (addr1 % PAGE_SIZE != 0) {
        return false;
    }

    // Write test patterns to physical frames (identity mapped)
    unsafe {
        let ptr1 = addr1 as *mut u64;
        let ptr2 = addr2 as *mut u64;
        *ptr1 = 0xCAFE_BABE_DEAD_BEEF;
        *ptr2 = 0x1234_5678_9ABC_DEF0;

        if *ptr1 != 0xCAFE_BABE_DEAD_BEEF || *ptr2 != 0x1234_5678_9ABC_DEF0 {
            return false;
        }
    }

    // Free frame 2 and re-allocate
    let freed = pmm.free_frame(addr2);
    if !freed {
        return false;
    }

    let f2_new = pmm.allocate_frame();
    if f2_new != Some(addr2) {
        return false; // Allocator should recycle lowest free frame
    }

    // Clean up
    pmm.free_frame(addr1);
    pmm.free_frame(addr2);
    pmm.free_frame(addr3);

    pmm.free_frames() == initial_free
}
