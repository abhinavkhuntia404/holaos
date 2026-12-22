//! HOLA OS IPv4 Layer & Checksum Engine (FR-604)

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use super::device::Ipv4Address;

pub const IP_PROTO_ICMP: u8 = 1;
pub const IP_PROTO_TCP:  u8 = 6;
pub const IP_PROTO_UDP:  u8 = 17;

pub const IPV4_MIN_HEADER_LEN: usize = 20;

/// Standard RFC 1071 16-bit one's complement Internet Checksum
pub fn internet_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        let word = u16::from_be_bytes([data[i], data[i + 1]]) as u32;
        sum += word;
        i += 2;
    }
    if i < data.len() {
        sum += (data[i] as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

#[derive(Debug, Clone, Copy)]
pub struct Ipv4Header {
    pub version_ihl: u8,
    pub total_len: u16,
    pub id: u16,
    pub ttl: u8,
    pub protocol: u8,
    pub checksum: u16,
    pub src: Ipv4Address,
    pub dst: Ipv4Address,
}

impl Ipv4Header {
    pub fn parse(packet: &[u8]) -> Option<(Self, &[u8])> {
        if packet.len() < IPV4_MIN_HEADER_LEN {
            return None;
        }
        let version = packet[0] >> 4;
        let ihl = ((packet[0] & 0x0F) as usize) * 4;
        if version != 4 || ihl < IPV4_MIN_HEADER_LEN || packet.len() < ihl {
            return None;
        }
        let total_len = u16::from_be_bytes([packet[2], packet[3]]);
        if (total_len as usize) < ihl || (total_len as usize) > packet.len() {
            return None;
        }

        let id = u16::from_be_bytes([packet[4], packet[5]]);
        let ttl = packet[8];
        let protocol = packet[9];
        let checksum = u16::from_be_bytes([packet[10], packet[11]]);
        let src = Ipv4Address([packet[12], packet[13], packet[14], packet[15]]);
        let dst = Ipv4Address([packet[16], packet[17], packet[18], packet[19]]);

        let payload = &packet[ihl..(total_len as usize)];
        Some((
            Self {
                version_ihl: packet[0],
                total_len,
                id,
                ttl,
                protocol,
                checksum,
                src,
                dst,
            },
            payload,
        ))
    }

    pub fn build_packet(
        src: Ipv4Address,
        dst: Ipv4Address,
        protocol: u8,
        id: u16,
        payload: &[u8],
    ) -> Vec<u8> {
        let total_len = (IPV4_MIN_HEADER_LEN + payload.len()) as u16;
        let mut buf = Vec::with_capacity(total_len as usize);
        buf.push(0x45); // Version 4, IHL 5 (20 bytes)
        buf.push(0x00); // DSCP/ECN
        buf.extend_from_slice(&total_len.to_be_bytes());
        buf.extend_from_slice(&id.to_be_bytes());
        buf.extend_from_slice(&0x4000u16.to_be_bytes()); // Don't Fragment
        buf.push(64); // TTL
        buf.push(protocol);
        buf.extend_from_slice(&[0x00, 0x00]); // Checksum placeholder
        buf.extend_from_slice(&src.0);
        buf.extend_from_slice(&dst.0);

        let csum = internet_checksum(&buf[0..IPV4_MIN_HEADER_LEN]);
        buf[10..12].copy_from_slice(&csum.to_be_bytes());

        buf.extend_from_slice(payload);
        buf
    }
}
