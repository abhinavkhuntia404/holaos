//! HOLA OS Ethernet II Frame Layer (FR-604)

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use super::device::MacAddress;

pub const ETH_HEADER_LEN: usize = 14;
pub const ETHERTYPE_IPV4: u16 = 0x0800;
pub const ETHERTYPE_ARP:  u16 = 0x0806;

#[derive(Debug, Clone, Copy)]
pub struct EthernetHeader {
    pub dst: MacAddress,
    pub src: MacAddress,
    pub ethertype: u16,
}

impl EthernetHeader {
    pub fn parse(frame: &[u8]) -> Option<(Self, &[u8])> {
        if frame.len() < ETH_HEADER_LEN {
            return None;
        }
        let mut dst = [0u8; 6];
        let mut src = [0u8; 6];
        dst.copy_from_slice(&frame[0..6]);
        src.copy_from_slice(&frame[6..12]);
        let ethertype = u16::from_be_bytes([frame[12], frame[13]]);

        Some((
            Self {
                dst: MacAddress(dst),
                src: MacAddress(src),
                ethertype,
            },
            &frame[ETH_HEADER_LEN..],
        ))
    }

    pub fn build_frame(dst: MacAddress, src: MacAddress, ethertype: u16, payload: &[u8]) -> Vec<u8> {
        let total = (ETH_HEADER_LEN + payload.len()).max(60);
        let mut frame = Vec::with_capacity(total);
        frame.extend_from_slice(&dst.0);
        frame.extend_from_slice(&src.0);
        frame.extend_from_slice(&ethertype.to_be_bytes());
        frame.extend_from_slice(payload);
        while frame.len() < 60 {
            frame.push(0);
        }
        frame
    }
}
