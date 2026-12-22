//! HOLA OS Network Device Architecture & Buffer Management (FR-601, FR-603)
//! Generic `NetworkDevice` trait, `NetBuf` packet container, and `LoopbackNetDevice`.

#![allow(dead_code)]

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use spin::Mutex;

pub const ETH_MTU: usize = 1500;
pub const MAX_PACKET_SIZE: usize = 1536;

/// 6-byte IEEE 802 MAC Address
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacAddress(pub [u8; 6]);

impl MacAddress {
    pub const BROADCAST: Self = Self([0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
    pub const ZERO: Self = Self([0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
}

impl core::fmt::Display for MacAddress {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            self.0[0], self.0[1], self.0[2], self.0[3], self.0[4], self.0[5]
        )
    }
}

/// 4-byte IPv4 Address
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv4Address(pub [u8; 4]);

impl Ipv4Address {
    pub const UNSPECIFIED: Self = Self([0, 0, 0, 0]);
    pub const BROADCAST: Self = Self([255, 255, 255, 255]);
    pub const LOCALHOST: Self = Self([127, 0, 0, 1]);

    pub const fn new(a: u8, b: u8, c: u8, d: u8) -> Self {
        Self([a, b, c, d])
    }

    pub fn to_u32(self) -> u32 {
        u32::from_be_bytes(self.0)
    }

    pub fn from_u32(val: u32) -> Self {
        Self(val.to_be_bytes())
    }

    pub fn parse(s: &str) -> Option<Self> {
        let mut parts = s.trim().split('.');
        let a = parts.next()?.parse::<u8>().ok()?;
        let b = parts.next()?.parse::<u8>().ok()?;
        let c = parts.next()?.parse::<u8>().ok()?;
        let d = parts.next()?.parse::<u8>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self([a, b, c, d]))
    }
}

impl core::fmt::Display for Ipv4Address {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}.{}.{}.{}", self.0[0], self.0[1], self.0[2], self.0[3])
    }
}

/// Managed Network Packet Buffer (FR-603)
#[derive(Debug, Clone)]
pub struct NetBuf {
    pub data: Vec<u8>,
}

impl NetBuf {
    pub fn from_slice(slice: &[u8]) -> Self {
        Self {
            data: slice.to_vec(),
        }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            data: Vec::with_capacity(cap),
        }
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }
}

/// Generic Network Interface Controller Trait (FR-601)
pub trait NetworkDevice: Send + Sync {
    /// Driver / interface name (e.g., "eth0", "lo0")
    fn name(&self) -> &'static str;

    /// Hardware MAC address
    fn mac_address(&self) -> MacAddress;

    /// Transmit a raw Ethernet II frame
    fn send_packet(&self, frame: &[u8]) -> Result<(), &'static str>;

    /// Non-blocking poll for a received Ethernet II frame
    fn receive_packet(&self) -> Option<NetBuf>;

    /// Link state
    fn is_link_up(&self) -> bool {
        true
    }
}

/// Software Loopback Network Device (fallback when no physical/VirtIO NIC is present)
pub struct LoopbackNetDevice {
    mac: MacAddress,
    queue: Mutex<VecDeque<NetBuf>>,
}

impl LoopbackNetDevice {
    pub fn new() -> Self {
        Self {
            mac: MacAddress([0x02, 0x48, 0x4F, 0x4C, 0x41, 0x00]),
            queue: Mutex::new(VecDeque::new()),
        }
    }
}

impl NetworkDevice for LoopbackNetDevice {
    fn name(&self) -> &'static str {
        "lo0"
    }

    fn mac_address(&self) -> MacAddress {
        self.mac
    }

    fn send_packet(&self, frame: &[u8]) -> Result<(), &'static str> {
        if frame.len() > MAX_PACKET_SIZE {
            return Err("LoopbackNet: packet exceeds MTU");
        }
        let mut q = self.queue.lock();
        if q.len() < 32 {
            q.push_back(NetBuf::from_slice(frame));
        }
        Ok(())
    }

    fn receive_packet(&self) -> Option<NetBuf> {
        self.queue.lock().pop_front()
    }
}
