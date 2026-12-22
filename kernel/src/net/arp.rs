//! HOLA OS Address Resolution Protocol (ARP) (FR-604)

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use super::device::{Ipv4Address, MacAddress};

pub const ARP_OP_REQUEST: u16 = 1;
pub const ARP_OP_REPLY:   u16 = 2;
pub const ARP_PACKET_LEN: usize = 28;

#[derive(Debug, Clone, Copy)]
pub struct ArpPacket {
    pub operation: u16,
    pub sender_mac: MacAddress,
    pub sender_ip: Ipv4Address,
    pub target_mac: MacAddress,
    pub target_ip: Ipv4Address,
}

impl ArpPacket {
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() < ARP_PACKET_LEN {
            return None;
        }
        let htype = u16::from_be_bytes([data[0], data[1]]);
        let ptype = u16::from_be_bytes([data[2], data[3]]);
        let hlen = data[4];
        let plen = data[5];

        if htype != 1 || ptype != 0x0800 || hlen != 6 || plen != 4 {
            return None;
        }

        let operation = u16::from_be_bytes([data[6], data[7]]);
        let mut sha = [0u8; 6];
        let mut spa = [0u8; 4];
        let mut tha = [0u8; 6];
        let mut tpa = [0u8; 4];

        sha.copy_from_slice(&data[8..14]);
        spa.copy_from_slice(&data[14..18]);
        tha.copy_from_slice(&data[18..24]);
        tpa.copy_from_slice(&data[24..28]);

        Some(Self {
            operation,
            sender_mac: MacAddress(sha),
            sender_ip: Ipv4Address(spa),
            target_mac: MacAddress(tha),
            target_ip: Ipv4Address(tpa),
        })
    }

    pub fn to_bytes(&self) -> [u8; ARP_PACKET_LEN] {
        let mut buf = [0u8; ARP_PACKET_LEN];
        buf[0..2].copy_from_slice(&1u16.to_be_bytes());      // HTYPE: Ethernet
        buf[2..4].copy_from_slice(&0x0800u16.to_be_bytes()); // PTYPE: IPv4
        buf[4] = 6; // HLEN
        buf[5] = 4; // PLEN
        buf[6..8].copy_from_slice(&self.operation.to_be_bytes());
        buf[8..14].copy_from_slice(&self.sender_mac.0);
        buf[14..18].copy_from_slice(&self.sender_ip.0);
        buf[18..24].copy_from_slice(&self.target_mac.0);
        buf[24..28].copy_from_slice(&self.target_ip.0);
        buf
    }
}

pub struct ArpTable {
    entries: Vec<(Ipv4Address, MacAddress)>,
}

impl ArpTable {
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn insert(&mut self, ip: Ipv4Address, mac: MacAddress) {
        for (existing_ip, existing_mac) in self.entries.iter_mut() {
            if *existing_ip == ip {
                *existing_mac = mac;
                return;
            }
        }
        if self.entries.len() < 64 {
            self.entries.push((ip, mac));
        }
    }

    pub fn lookup(&self, ip: Ipv4Address) -> Option<MacAddress> {
        self.entries
            .iter()
            .find(|(entry_ip, _)| *entry_ip == ip)
            .map(|(_, mac)| *mac)
    }

    pub fn entries(&self) -> &[(Ipv4Address, MacAddress)] {
        &self.entries
    }
}
