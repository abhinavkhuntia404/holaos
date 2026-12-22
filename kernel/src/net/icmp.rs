//! HOLA OS Internet Control Message Protocol (ICMP) (FR-604)
//! Supports ICMP Echo Request (ping) and Echo Reply generation/parsing.

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use super::ipv4::internet_checksum;

pub const ICMP_ECHO_REPLY:   u8 = 0;
pub const ICMP_ECHO_REQUEST: u8 = 8;

#[derive(Debug, Clone, Copy)]
pub struct IcmpPacket<'a> {
    pub msg_type: u8,
    pub code: u8,
    pub checksum: u16,
    pub identifier: u16,
    pub sequence: u16,
    pub payload: &'a [u8],
}

impl<'a> IcmpPacket<'a> {
    pub fn parse(data: &'a [u8]) -> Option<Self> {
        if data.len() < 8 {
            return None;
        }
        Some(Self {
            msg_type: data[0],
            code: data[1],
            checksum: u16::from_be_bytes([data[2], data[3]]),
            identifier: u16::from_be_bytes([data[4], data[5]]),
            sequence: u16::from_be_bytes([data[6], data[7]]),
            payload: &data[8..],
        })
    }

    pub fn build_echo(msg_type: u8, identifier: u16, sequence: u16, payload: &[u8]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(8 + payload.len());
        buf.push(msg_type);
        buf.push(0); // Code 0
        buf.extend_from_slice(&[0, 0]); // Checksum placeholder
        buf.extend_from_slice(&identifier.to_be_bytes());
        buf.extend_from_slice(&sequence.to_be_bytes());
        buf.extend_from_slice(payload);

        let csum = internet_checksum(&buf);
        buf[2..4].copy_from_slice(&csum.to_be_bytes());
        buf
    }
}
