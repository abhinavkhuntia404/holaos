//! HOLA OS VirtIO Block Driver (FR-502)
//! Legacy VirtIO-blk PCI driver supporting sector reading, writing, and capacity detection.

#![allow(dead_code)]

extern crate alloc;
use spin::Mutex;
use crate::arch::x86_64::io::{inb, outb, inw, outw, inl, outl};
use super::block::{BlockDevice, SECTOR_SIZE};

// VirtIO PCI Register Offsets
const VIRTIO_REG_DEVICE_FEATURES: u16 = 0x00;
const VIRTIO_REG_DRIVER_FEATURES: u16 = 0x04;
const VIRTIO_REG_QUEUE_ADDRESS:   u16 = 0x08;
const VIRTIO_REG_QUEUE_SIZE:      u16 = 0x0C;
const VIRTIO_REG_QUEUE_SELECT:    u16 = 0x0E;
const VIRTIO_REG_QUEUE_NOTIFY:    u16 = 0x10;
const VIRTIO_REG_DEVICE_STATUS:   u16 = 0x12;
const VIRTIO_REG_ISR_STATUS:      u16 = 0x13;
const VIRTIO_REG_BLOCK_CAPACITY:  u16 = 0x14;

// VirtIO Status Bits
const VIRTIO_STATUS_ACKNOWLEDGE: u8 = 1;
const VIRTIO_STATUS_DRIVER:      u8 = 2;
const VIRTIO_STATUS_DRIVER_OK:   u8 = 4;
const VIRTIO_STATUS_FAILED:      u8 = 128;

// Virtqueue Descriptor Flags
const VRING_DESC_F_NEXT:  u16 = 1;
const VRING_DESC_F_WRITE: u16 = 2;

// VirtIO Block Request Types
const VIRTIO_BLK_T_IN:  u32 = 0; // Read
const VIRTIO_BLK_T_OUT: u32 = 1; // Write

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct VringDesc {
    addr:  u64,
    len:   u32,
    flags: u16,
    next:  u16,
}

#[repr(C)]
struct VirtioBlkReqHeader {
    type_:    u32,
    reserved: u32,
    sector:   u64,
}

/// Virtqueue memory layout for a queue of size 256
#[repr(C, align(4096))]
struct VirtqueueMemory {
    desc: [VringDesc; 256],
    avail_flags: u16,
    avail_idx:   u16,
    avail_ring:  [u16; 256],
    avail_event: u16,
    // Align used ring to 4096 boundary
    padding: [u8; 3578],
    used_flags: u16,
    used_idx:   u16,
    used_ring:  [(u32, u32); 256], // (id, len)
    used_event: u16,
}

static mut VQ_MEM: VirtqueueMemory = VirtqueueMemory {
    desc: [VringDesc { addr: 0, len: 0, flags: 0, next: 0 }; 256],
    avail_flags: 0,
    avail_idx: 0,
    avail_ring: [0; 256],
    avail_event: 0,
    padding: [0; 3578],
    used_flags: 0,
    used_idx: 0,
    used_ring: [(0, 0); 256],
    used_event: 0,
};

static mut REQ_HEADER: VirtioBlkReqHeader = VirtioBlkReqHeader {
    type_: 0,
    reserved: 0,
    sector: 0,
};

static mut REQ_STATUS: u8 = 0;
static mut SECTOR_BUFFER: [u8; SECTOR_SIZE] = [0u8; SECTOR_SIZE];

pub struct VirtioBlockDevice {
    io_base: u16,
    sector_count: u64,
    lock: Mutex<()>,
}

impl VirtioBlockDevice {
    /// Initialize VirtIO Block device at given I/O port base
    pub fn new(io_base: u16, capacity_sectors: u64) -> Result<Self, &'static str> {
        unsafe {
            // 1. Reset device
            outb(io_base + VIRTIO_REG_DEVICE_STATUS, 0);

            // 2. Acknowledge device
            outb(io_base + VIRTIO_REG_DEVICE_STATUS, VIRTIO_STATUS_ACKNOWLEDGE);

            // 3. Mark Driver
            outb(io_base + VIRTIO_REG_DEVICE_STATUS, VIRTIO_STATUS_ACKNOWLEDGE | VIRTIO_STATUS_DRIVER);

            // 4. Select Queue 0
            outw(io_base + VIRTIO_REG_QUEUE_SELECT, 0);
            let q_size = inw(io_base + VIRTIO_REG_QUEUE_SIZE);
            if q_size == 0 {
                return Err("VirtIO: Queue 0 not available");
            }

            // 5. Provide Queue Physical Frame Number (PFN = physical address / 4096)
            let vq_phys = core::ptr::addr_of!(VQ_MEM) as u64;
            let pfn = (vq_phys / 4096) as u32;
            outl(io_base + VIRTIO_REG_QUEUE_ADDRESS, pfn);

            // 6. Device Status = DRIVER_OK
            outb(io_base + VIRTIO_REG_DEVICE_STATUS, VIRTIO_STATUS_ACKNOWLEDGE | VIRTIO_STATUS_DRIVER | VIRTIO_STATUS_DRIVER_OK);
        }

        crate::serial_println!("[    0.000000] virtio-blk: drive detected ({} sectors / {} MiB at io 0x{:04X})",
            capacity_sectors, (capacity_sectors * 512) / (1024 * 1024), io_base);

        Ok(Self {
            io_base,
            sector_count: capacity_sectors,
            lock: Mutex::new(()),
        })
    }

    fn submit_request(&self, req_type: u32, sector: u64, buf: &mut [u8]) -> Result<(), &'static str> {
        let _guard = self.lock.lock();

        unsafe {
            // Setup Request Header
            REQ_HEADER.type_ = req_type;
            REQ_HEADER.reserved = 0;
            REQ_HEADER.sector = sector;
            REQ_STATUS = 0xFF;

            let sec_buf_ptr = core::ptr::addr_of_mut!(SECTOR_BUFFER) as *mut u8;
            if req_type == VIRTIO_BLK_T_OUT {
                core::ptr::copy_nonoverlapping(buf.as_ptr(), sec_buf_ptr, SECTOR_SIZE);
            }

            let vq = &mut *core::ptr::addr_of_mut!(VQ_MEM);

            // Desc 0: Header (Read-only for device)
            vq.desc[0].addr = core::ptr::addr_of!(REQ_HEADER) as u64;
            vq.desc[0].len = core::mem::size_of::<VirtioBlkReqHeader>() as u32;
            vq.desc[0].flags = VRING_DESC_F_NEXT;
            vq.desc[0].next = 1;

            // Desc 1: Data Buffer
            vq.desc[1].addr = core::ptr::addr_of_mut!(SECTOR_BUFFER) as u64;
            vq.desc[1].len = SECTOR_SIZE as u32;
            vq.desc[1].flags = VRING_DESC_F_NEXT | if req_type == VIRTIO_BLK_T_IN { VRING_DESC_F_WRITE } else { 0 };
            vq.desc[1].next = 2;

            // Desc 2: Status Byte (Device writes status)
            vq.desc[2].addr = core::ptr::addr_of_mut!(REQ_STATUS) as u64;
            vq.desc[2].len = 1;
            vq.desc[2].flags = VRING_DESC_F_WRITE;
            vq.desc[2].next = 0;

            let prev_used = core::ptr::read_volatile(&vq.used_idx);

            // Put Desc 0 in available ring
            let avail_slot = (vq.avail_idx % 256) as usize;
            vq.avail_ring[avail_slot] = 0;
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            vq.avail_idx = vq.avail_idx.wrapping_add(1);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);

            // Notify device on Queue 0
            outw(self.io_base + VIRTIO_REG_QUEUE_NOTIFY, 0);

            // Poll for completion
            let mut timeout = 5_000_000;
            while core::ptr::read_volatile(&vq.used_idx) == prev_used && timeout > 0 {
                core::arch::asm!("pause");
                core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                timeout -= 1;
            }

            if timeout == 0 {
                return Err("VirtIO: request timed out");
            }

            if REQ_STATUS != 0 {
                return Err("VirtIO: device returned error status");
            }

            if req_type == VIRTIO_BLK_T_IN {
                core::ptr::copy_nonoverlapping(sec_buf_ptr, buf.as_mut_ptr(), SECTOR_SIZE);
            }

            Ok(())
        }
    }
}

impl BlockDevice for VirtioBlockDevice {
    fn read_sector(&self, sector: u64, buf: &mut [u8]) -> Result<(), &'static str> {
        if sector >= self.sector_count {
            return Err("virtio-blk: sector out of bounds");
        }
        self.submit_request(VIRTIO_BLK_T_IN, sector, buf)
    }

    fn write_sector(&self, sector: u64, buf: &[u8]) -> Result<(), &'static str> {
        if sector >= self.sector_count {
            return Err("virtio-blk: sector out of bounds");
        }
        let mut temp_buf = [0u8; SECTOR_SIZE];
        temp_buf.copy_from_slice(&buf[..SECTOR_SIZE]);
        self.submit_request(VIRTIO_BLK_T_OUT, sector, &mut temp_buf)
    }

    fn sector_count(&self) -> u64 {
        self.sector_count
    }
}

