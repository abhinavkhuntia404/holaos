//! HOLA OS VirtIO Network Driver (FR-602)
//! Legacy VirtIO-net PCI driver supporting MAC discovery, RX/TX split virtqueues,
//! and zero-copy-ready packet transmission/reception.

#![allow(dead_code)]

extern crate alloc;
use core::sync::atomic::{fence, Ordering};
use spin::Mutex;
use crate::arch::x86_64::io::{inb, inw, outb, outl, outw};
use super::device::{MacAddress, NetBuf, NetworkDevice, MAX_PACKET_SIZE};

// VirtIO PCI Register Offsets
const VIRTIO_REG_DEVICE_FEATURES: u16 = 0x00;
const VIRTIO_REG_DRIVER_FEATURES: u16 = 0x04;
const VIRTIO_REG_QUEUE_ADDRESS:   u16 = 0x08;
const VIRTIO_REG_QUEUE_SIZE:      u16 = 0x0C;
const VIRTIO_REG_QUEUE_SELECT:    u16 = 0x0E;
const VIRTIO_REG_QUEUE_NOTIFY:    u16 = 0x10;
const VIRTIO_REG_DEVICE_STATUS:   u16 = 0x12;
const VIRTIO_REG_ISR_STATUS:      u16 = 0x13;
const VIRTIO_REG_NET_MAC:         u16 = 0x14;

// VirtIO Status Bits
const VIRTIO_STATUS_ACKNOWLEDGE: u8 = 1;
const VIRTIO_STATUS_DRIVER:      u8 = 2;
const VIRTIO_STATUS_DRIVER_OK:   u8 = 4;

// VirtIO Net Feature Bits
const VIRTIO_NET_F_MAC: u32 = 1 << 5;

// Virtqueue Descriptor Flags
const VRING_DESC_F_WRITE: u16 = 2;

const RX_RING_COUNT: usize = 32;
const BUF_SIZE: usize = 2048;
const VIRTIO_NET_HDR_LEN: usize = 10;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct VirtioNetHdr {
    flags: u8,
    gso_type: u8,
    hdr_len: u16,
    gso_size: u16,
    csum_start: u16,
    csum_offset: u16,
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct VringDesc {
    addr:  u64,
    len:   u32,
    flags: u16,
    next:  u16,
}

#[repr(C, align(4096))]
struct VirtqueueMemory {
    desc: [VringDesc; 256],
    avail_flags: u16,
    avail_idx:   u16,
    avail_ring:  [u16; 256],
    avail_event: u16,
    padding: [u8; 3578],
    used_flags: u16,
    used_idx:   u16,
    used_ring:  [(u32, u32); 256],
    used_event: u16,
}

const INIT_DESC: VringDesc = VringDesc { addr: 0, len: 0, flags: 0, next: 0 };

static mut RX_VQ: VirtqueueMemory = VirtqueueMemory {
    desc: [INIT_DESC; 256],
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

static mut TX_VQ: VirtqueueMemory = VirtqueueMemory {
    desc: [INIT_DESC; 256],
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

#[repr(C, align(16))]
struct PacketBuffers {
    rx: [[u8; BUF_SIZE]; RX_RING_COUNT],
    tx: [u8; BUF_SIZE],
}

static mut PKT_BUFS: PacketBuffers = PacketBuffers {
    rx: [[0u8; BUF_SIZE]; RX_RING_COUNT],
    tx: [0u8; BUF_SIZE],
};

pub struct VirtioNetDevice {
    io_base: u16,
    mac: MacAddress,
    last_rx_used: Mutex<u16>,
    tx_lock: Mutex<()>,
}

impl VirtioNetDevice {
    /// Initialize VirtIO Network controller at given PCI I/O port base
    pub fn new(io_base: u16) -> Result<Self, &'static str> {
        let mut mac_bytes = [0u8; 6];

        unsafe {
            // 1. Reset device
            outb(io_base + VIRTIO_REG_DEVICE_STATUS, 0);

            // 2. Acknowledge & Driver
            outb(io_base + VIRTIO_REG_DEVICE_STATUS, VIRTIO_STATUS_ACKNOWLEDGE);
            outb(io_base + VIRTIO_REG_DEVICE_STATUS, VIRTIO_STATUS_ACKNOWLEDGE | VIRTIO_STATUS_DRIVER);

            // 3. Negotiate basic MAC feature only (no mergeable RX buffers => 10-byte VirtioNetHdr)
            outl(io_base + VIRTIO_REG_DRIVER_FEATURES, VIRTIO_NET_F_MAC);

            // 4. Read hardware MAC address from config space
            for i in 0..6 {
                mac_bytes[i] = inb(io_base + VIRTIO_REG_NET_MAC + (i as u16));
            }

            // 5. Setup Queue 0 (RX)
            outw(io_base + VIRTIO_REG_QUEUE_SELECT, 0);
            let rx_qsize = inw(io_base + VIRTIO_REG_QUEUE_SIZE);
            if rx_qsize == 0 {
                return Err("VirtIO-Net: RX queue unavailable");
            }
            let rx_vq_phys = core::ptr::addr_of!(RX_VQ) as u64;
            outl(io_base + VIRTIO_REG_QUEUE_ADDRESS, (rx_vq_phys / 4096) as u32);

            // Populate RX descriptors
            let rx_vq = &mut *core::ptr::addr_of_mut!(RX_VQ);
            let pkt_bufs = &mut *core::ptr::addr_of_mut!(PKT_BUFS);
            for i in 0..RX_RING_COUNT {
                rx_vq.desc[i].addr = pkt_bufs.rx[i].as_ptr() as u64;
                rx_vq.desc[i].len = BUF_SIZE as u32;
                rx_vq.desc[i].flags = VRING_DESC_F_WRITE;
                rx_vq.desc[i].next = 0;
                rx_vq.avail_ring[i] = i as u16;
            }
            fence(Ordering::SeqCst);
            rx_vq.avail_idx = RX_RING_COUNT as u16;
            fence(Ordering::SeqCst);

            // 6. Setup Queue 1 (TX)
            outw(io_base + VIRTIO_REG_QUEUE_SELECT, 1);
            let tx_qsize = inw(io_base + VIRTIO_REG_QUEUE_SIZE);
            if tx_qsize == 0 {
                return Err("VirtIO-Net: TX queue unavailable");
            }
            let tx_vq_phys = core::ptr::addr_of!(TX_VQ) as u64;
            outl(io_base + VIRTIO_REG_QUEUE_ADDRESS, (tx_vq_phys / 4096) as u32);

            // 7. Mark DRIVER_OK
            outb(
                io_base + VIRTIO_REG_DEVICE_STATUS,
                VIRTIO_STATUS_ACKNOWLEDGE | VIRTIO_STATUS_DRIVER | VIRTIO_STATUS_DRIVER_OK,
            );

            // 8. Notify RX queue so device can begin delivering packets
            outw(io_base + VIRTIO_REG_QUEUE_NOTIFY, 0);
        }

        let mac = MacAddress(mac_bytes);
        crate::serial_println!(
            "[    0.000000] virtio-net: eth0 ready (MAC {}, io 0x{:04X})",
            mac,
            io_base
        );

        Ok(Self {
            io_base,
            mac,
            last_rx_used: Mutex::new(0),
            tx_lock: Mutex::new(()),
        })
    }
}

impl NetworkDevice for VirtioNetDevice {
    fn name(&self) -> &'static str {
        "eth0"
    }

    fn mac_address(&self) -> MacAddress {
        self.mac
    }

    fn send_packet(&self, frame: &[u8]) -> Result<(), &'static str> {
        if frame.len() > MAX_PACKET_SIZE {
            return Err("VirtIO-Net: frame exceeds maximum packet size");
        }

        let _guard = self.tx_lock.lock();

        unsafe {
            let pkt_bufs = &mut *core::ptr::addr_of_mut!(PKT_BUFS);
            let tx_ptr = pkt_bufs.tx.as_mut_ptr();

            // Zero 10-byte VirtioNetHdr
            core::ptr::write_bytes(tx_ptr, 0, VIRTIO_NET_HDR_LEN);
            // Copy Ethernet frame immediately after header
            core::ptr::copy_nonoverlapping(
                frame.as_ptr(),
                tx_ptr.add(VIRTIO_NET_HDR_LEN),
                frame.len(),
            );

            let tx_vq = &mut *core::ptr::addr_of_mut!(TX_VQ);
            tx_vq.desc[0].addr = tx_ptr as u64;
            tx_vq.desc[0].len = (VIRTIO_NET_HDR_LEN + frame.len()) as u32;
            tx_vq.desc[0].flags = 0;
            tx_vq.desc[0].next = 0;

            let prev_used = core::ptr::read_volatile(&tx_vq.used_idx);
            let slot = (tx_vq.avail_idx % 256) as usize;
            tx_vq.avail_ring[slot] = 0;
            fence(Ordering::SeqCst);
            tx_vq.avail_idx = tx_vq.avail_idx.wrapping_add(1);
            fence(Ordering::SeqCst);

            // Notify TX Queue (Queue 1)
            outw(self.io_base + VIRTIO_REG_QUEUE_NOTIFY, 1);

            // Poll for TX completion
            let mut timeout = 2_000_000;
            while core::ptr::read_volatile(&tx_vq.used_idx) == prev_used && timeout > 0 {
                core::arch::asm!("pause");
                fence(Ordering::SeqCst);
                timeout -= 1;
            }

            if timeout == 0 {
                return Err("VirtIO-Net: TX timed out");
            }
        }

        Ok(())
    }

    fn receive_packet(&self) -> Option<NetBuf> {
        let mut last_used = self.last_rx_used.lock();

        unsafe {
            let rx_vq = &mut *core::ptr::addr_of_mut!(RX_VQ);
            fence(Ordering::SeqCst);
            let current_used = core::ptr::read_volatile(&rx_vq.used_idx);

            if current_used == *last_used {
                return None;
            }

            let used_slot = (*last_used % 256) as usize;
            let (desc_id, total_len) = rx_vq.used_ring[used_slot];
            *last_used = last_used.wrapping_add(1);

            let idx = (desc_id as usize) % RX_RING_COUNT;
            let total = (total_len as usize).min(BUF_SIZE);

            let pkt_bufs = &*core::ptr::addr_of!(PKT_BUFS);
            let result = if total > VIRTIO_NET_HDR_LEN {
                Some(NetBuf::from_slice(&pkt_bufs.rx[idx][VIRTIO_NET_HDR_LEN..total]))
            } else {
                None
            };

            // Recycle descriptor back into RX available ring
            let avail_slot = (rx_vq.avail_idx % 256) as usize;
            rx_vq.avail_ring[avail_slot] = desc_id as u16;
            fence(Ordering::SeqCst);
            rx_vq.avail_idx = rx_vq.avail_idx.wrapping_add(1);
            fence(Ordering::SeqCst);

            outw(self.io_base + VIRTIO_REG_QUEUE_NOTIFY, 0);

            result
        }
    }
}
