//! HOLA OS Domain Name System (DNS) Resolver (FR-607)

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use super::device::Ipv4Address;

pub const DNS_PORT: u16 = 53;

pub fn build_dns_query(tx_id: u16, hostname: &str) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(64);
    pkt.extend_from_slice(&tx_id.to_be_bytes());
    pkt.extend_from_slice(&0x0100u16.to_be_bytes()); // Standard query, recursion desired
    pkt.extend_from_slice(&1u16.to_be_bytes());      // QDCOUNT = 1
    pkt.extend_from_slice(&0u16.to_be_bytes());      // ANCOUNT = 0
    pkt.extend_from_slice(&0u16.to_be_bytes());      // NSCOUNT = 0
    pkt.extend_from_slice(&0u16.to_be_bytes());      // ARCOUNT = 0

    for label in hostname.trim().split('.') {
        if !label.is_empty() && label.len() <= 63 {
            pkt.push(label.len() as u8);
            pkt.extend_from_slice(label.as_bytes());
        }
    }
    pkt.push(0); // Root label

    pkt.extend_from_slice(&1u16.to_be_bytes()); // QTYPE = A (1)
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QCLASS = IN (1)
    pkt
}

fn skip_dns_name(data: &[u8], mut idx: usize) -> Option<usize> {
    while idx < data.len() {
        let len = data[idx];
        if len == 0 {
            return Some(idx + 1);
        }
        if (len & 0xC0) == 0xC0 {
            return if idx + 2 <= data.len() { Some(idx + 2) } else { None };
        }
        idx += 1 + (len as usize);
    }
    None
}

pub fn parse_dns_response(data: &[u8], expected_tx_id: u16) -> Option<Ipv4Address> {
    if data.len() < 12 {
        return None;
    }
    let tx_id = u16::from_be_bytes([data[0], data[1]]);
    if tx_id != expected_tx_id {
        return None;
    }
    let qdcount = u16::from_be_bytes([data[4], data[5]]);
    let ancount = u16::from_be_bytes([data[6], data[7]]);
    if ancount == 0 {
        return None;
    }

    let mut idx = 12;
    for _ in 0..qdcount {
        idx = skip_dns_name(data, idx)?;
        if idx + 4 > data.len() {
            return None;
        }
        idx += 4; // QTYPE + QCLASS
    }

    for _ in 0..ancount {
        idx = skip_dns_name(data, idx)?;
        if idx + 10 > data.len() {
            return None;
        }
        let rtype = u16::from_be_bytes([data[idx], data[idx + 1]]);
        let rdlength = u16::from_be_bytes([data[idx + 8], data[idx + 9]]) as usize;
        idx += 10;
        if idx + rdlength > data.len() {
            return None;
        }
        if rtype == 1 && rdlength == 4 {
            return Some(Ipv4Address([
                data[idx],
                data[idx + 1],
                data[idx + 2],
                data[idx + 3],
            ]));
        }
        idx += rdlength;
    }

    None
}
