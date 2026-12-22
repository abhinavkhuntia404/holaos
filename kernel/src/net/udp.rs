//! HOLA OS User Datagram Protocol (UDP) (FR-605)

#![allow(dead_code)]

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use super::device::Ipv4Address;
use super::ipv4::{internet_checksum, IP_PROTO_UDP};

pub const UDP_HEADER_LEN: usize = 8;

#[derive(Debug, Clone, Copy)]
pub struct UdpHeader {
    pub src_port: u16,
    pub dst_port: u16,
    pub length: u16,
    pub checksum: u16,
}

impl UdpHeader {
    pub fn parse(data: &[u8]) -> Option<(Self, &[u8])> {
        if data.len() < UDP_HEADER_LEN {
            return None;
        }
        let src_port = u16::from_be_bytes([data[0], data[1]]);
        let dst_port = u16::from_be_bytes([data[2], data[3]]);
        let length = u16::from_be_bytes([data[4], data[5]]);
        let checksum = u16::from_be_bytes([data[6], data[7]]);

        let total = (length as usize).min(data.len());
        if total < UDP_HEADER_LEN {
            return None;
        }

        Some((
            Self {
                src_port,
                dst_port,
                length,
                checksum,
            },
            &data[UDP_HEADER_LEN..total],
        ))
    }

    pub fn build_packet(
        src_ip: Ipv4Address,
        dst_ip: Ipv4Address,
        src_port: u16,
        dst_port: u16,
        payload: &[u8],
    ) -> Vec<u8> {
        let udp_len = (UDP_HEADER_LEN + payload.len()) as u16;
        let mut buf = Vec::with_capacity(udp_len as usize);
        buf.extend_from_slice(&src_port.to_be_bytes());
        buf.extend_from_slice(&dst_port.to_be_bytes());
        buf.extend_from_slice(&udp_len.to_be_bytes());
        buf.extend_from_slice(&[0, 0]); // Checksum placeholder
        buf.extend_from_slice(payload);

        // Compute IPv4 pseudo-header + UDP checksum
        let mut pseudo = Vec::with_capacity(12 + buf.len());
        pseudo.extend_from_slice(&src_ip.0);
        pseudo.extend_from_slice(&dst_ip.0);
        pseudo.push(0);
        pseudo.push(IP_PROTO_UDP);
        pseudo.extend_from_slice(&udp_len.to_be_bytes());
        pseudo.extend_from_slice(&buf);

        let csum = internet_checksum(&pseudo);
        let final_csum = if csum == 0 { 0xFFFF } else { csum };
        buf[6..8].copy_from_slice(&final_csum.to_be_bytes());

        buf
    }
}

#[derive(Debug, Clone)]
pub struct UdpDatagram {
    pub src_ip: Ipv4Address,
    pub src_port: u16,
    pub dst_port: u16,
    pub data: Vec<u8>,
}

pub struct UdpInbox {
    datagrams: VecDeque<UdpDatagram>,
}

impl UdpInbox {
    pub const fn new() -> Self {
        Self {
            datagrams: VecDeque::new(),
        }
    }

    pub fn push(&mut self, dgram: UdpDatagram) {
        if self.datagrams.len() < 32 {
            self.datagrams.push_back(dgram);
        }
    }

    pub fn pop_for_port(&mut self, port: u16) -> Option<UdpDatagram> {
        if let Some(pos) = self.datagrams.iter().position(|d| d.dst_port == port) {
            self.datagrams.remove(pos)
        } else {
            None
        }
    }
}
