//! HOLA OS Dynamic Host Configuration Protocol (DHCP) Client (FR-607)

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use super::device::{Ipv4Address, MacAddress};

pub const DHCP_CLIENT_PORT: u16 = 68;
pub const DHCP_SERVER_PORT: u16 = 67;

pub const DHCP_DISCOVER: u8 = 1;
pub const DHCP_OFFER:    u8 = 2;
pub const DHCP_REQUEST:  u8 = 3;
pub const DHCP_ACK:      u8 = 5;

const DHCP_MAGIC_COOKIE: [u8; 4] = [99, 130, 83, 99];

#[derive(Debug, Clone, Copy)]
pub struct DhcpLease {
    pub assigned_ip: Ipv4Address,
    pub subnet_mask: Ipv4Address,
    pub gateway: Ipv4Address,
    pub dns_server: Ipv4Address,
    pub server_id: Ipv4Address,
    pub msg_type: u8,
}

pub fn build_dhcp_discover(mac: MacAddress, xid: u32) -> Vec<u8> {
    let mut pkt = alloc::vec![0u8; 240];
    pkt[0] = 1; // BOOTREQUEST
    pkt[1] = 1; // Ethernet
    pkt[2] = 6; // HLEN
    pkt[4..8].copy_from_slice(&xid.to_be_bytes());
    pkt[10..12].copy_from_slice(&0x8000u16.to_be_bytes()); // Broadcast flag
    pkt[28..34].copy_from_slice(&mac.0);
    pkt[236..240].copy_from_slice(&DHCP_MAGIC_COOKIE);

    // Option 53: DHCP Discover
    pkt.extend_from_slice(&[53, 1, DHCP_DISCOVER]);
    // Option 55: Parameter Request List (Subnet Mask, Router, DNS)
    pkt.extend_from_slice(&[55, 3, 1, 3, 6]);
    // End
    pkt.push(255);
    pkt
}

pub fn build_dhcp_request(
    mac: MacAddress,
    xid: u32,
    requested_ip: Ipv4Address,
    server_id: Ipv4Address,
) -> Vec<u8> {
    let mut pkt = alloc::vec![0u8; 240];
    pkt[0] = 1; // BOOTREQUEST
    pkt[1] = 1; // Ethernet
    pkt[2] = 6; // HLEN
    pkt[4..8].copy_from_slice(&xid.to_be_bytes());
    pkt[10..12].copy_from_slice(&0x8000u16.to_be_bytes());
    pkt[28..34].copy_from_slice(&mac.0);
    pkt[236..240].copy_from_slice(&DHCP_MAGIC_COOKIE);

    // Option 53: DHCP Request
    pkt.extend_from_slice(&[53, 1, DHCP_REQUEST]);
    // Option 50: Requested IP Address
    pkt.extend_from_slice(&[50, 4]);
    pkt.extend_from_slice(&requested_ip.0);
    // Option 54: Server Identifier
    pkt.extend_from_slice(&[54, 4]);
    pkt.extend_from_slice(&server_id.0);
    // Option 55: Parameter Request List
    pkt.extend_from_slice(&[55, 3, 1, 3, 6]);
    // End
    pkt.push(255);
    pkt
}

pub fn parse_dhcp_reply(data: &[u8], expected_xid: u32) -> Option<DhcpLease> {
    if data.len() < 240 {
        return None;
    }
    if data[0] != 2 {
        return None; // Not BOOTREPLY
    }
    let xid = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
    if xid != expected_xid {
        return None;
    }
    if data[236..240] != DHCP_MAGIC_COOKIE {
        return None;
    }

    let assigned_ip = Ipv4Address([data[16], data[17], data[18], data[19]]);
    let mut subnet_mask = Ipv4Address::new(255, 255, 255, 0);
    let mut gateway = Ipv4Address::UNSPECIFIED;
    let mut dns_server = Ipv4Address::UNSPECIFIED;
    let mut server_id = Ipv4Address::UNSPECIFIED;
    let mut msg_type = 0u8;

    let mut i = 240;
    while i < data.len() {
        let opt = data[i];
        if opt == 255 {
            break;
        }
        if opt == 0 {
            i += 1;
            continue;
        }
        if i + 1 >= data.len() {
            break;
        }
        let len = data[i + 1] as usize;
        if i + 2 + len > data.len() {
            break;
        }
        let val = &data[i + 2..i + 2 + len];
        match opt {
            53 if len >= 1 => msg_type = val[0],
            1 if len >= 4 => subnet_mask = Ipv4Address([val[0], val[1], val[2], val[3]]),
            3 if len >= 4 => gateway = Ipv4Address([val[0], val[1], val[2], val[3]]),
            6 if len >= 4 => dns_server = Ipv4Address([val[0], val[1], val[2], val[3]]),
            54 if len >= 4 => server_id = Ipv4Address([val[0], val[1], val[2], val[3]]),
            _ => {}
        }
        i += 2 + len;
    }

    Some(DhcpLease {
        assigned_ip,
        subnet_mask,
        gateway,
        dns_server,
        server_id,
        msg_type,
    })
}
