//! HOLA OS Transmission Control Protocol (TCP) State Machine (FR-605)

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use super::device::Ipv4Address;
use super::ipv4::{internet_checksum, IP_PROTO_TCP};

pub const TCP_FLAG_FIN: u8 = 0x01;
pub const TCP_FLAG_SYN: u8 = 0x02;
pub const TCP_FLAG_RST: u8 = 0x04;
pub const TCP_FLAG_PSH: u8 = 0x08;
pub const TCP_FLAG_ACK: u8 = 0x10;

pub const TCP_MIN_HEADER_LEN: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpState {
    Closed,
    Listen,
    SynSent,
    SynReceived,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    LastAck,
    TimeWait,
}

#[derive(Debug, Clone, Copy)]
pub struct TcpHeader {
    pub src_port: u16,
    pub dst_port: u16,
    pub seq_num: u32,
    pub ack_num: u32,
    pub data_offset: u8,
    pub flags: u8,
    pub window: u16,
    pub checksum: u16,
}

impl TcpHeader {
    pub fn parse(data: &[u8]) -> Option<(Self, &[u8])> {
        if data.len() < TCP_MIN_HEADER_LEN {
            return None;
        }
        let src_port = u16::from_be_bytes([data[0], data[1]]);
        let dst_port = u16::from_be_bytes([data[2], data[3]]);
        let seq_num = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        let ack_num = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);
        let data_offset = (data[12] >> 4) * 4;
        if (data_offset as usize) < TCP_MIN_HEADER_LEN || (data_offset as usize) > data.len() {
            return None;
        }
        let flags = data[13];
        let window = u16::from_be_bytes([data[14], data[15]]);
        let checksum = u16::from_be_bytes([data[16], data[17]]);

        Some((
            Self {
                src_port,
                dst_port,
                seq_num,
                ack_num,
                data_offset,
                flags,
                window,
                checksum,
            },
            &data[(data_offset as usize)..],
        ))
    }

    pub fn build_segment(
        src_ip: Ipv4Address,
        dst_ip: Ipv4Address,
        src_port: u16,
        dst_port: u16,
        seq_num: u32,
        ack_num: u32,
        flags: u8,
        window: u16,
        payload: &[u8],
    ) -> Vec<u8> {
        let tcp_len = TCP_MIN_HEADER_LEN + payload.len();
        let mut buf = Vec::with_capacity(tcp_len);
        buf.extend_from_slice(&src_port.to_be_bytes());
        buf.extend_from_slice(&dst_port.to_be_bytes());
        buf.extend_from_slice(&seq_num.to_be_bytes());
        buf.extend_from_slice(&ack_num.to_be_bytes());
        buf.push(0x50); // Data offset = 5 (20 bytes)
        buf.push(flags);
        buf.extend_from_slice(&window.to_be_bytes());
        buf.extend_from_slice(&[0, 0]); // Checksum
        buf.extend_from_slice(&[0, 0]); // Urgent pointer
        buf.extend_from_slice(payload);

        let mut pseudo = Vec::with_capacity(12 + buf.len());
        pseudo.extend_from_slice(&src_ip.0);
        pseudo.extend_from_slice(&dst_ip.0);
        pseudo.push(0);
        pseudo.push(IP_PROTO_TCP);
        pseudo.extend_from_slice(&(tcp_len as u16).to_be_bytes());
        pseudo.extend_from_slice(&buf);

        let csum = internet_checksum(&pseudo);
        buf[16..18].copy_from_slice(&csum.to_be_bytes());
        buf
    }
}

#[derive(Debug, Clone)]
pub struct TcpSocket {
    pub id: u32,
    pub local_port: u16,
    pub remote_ip: Ipv4Address,
    pub remote_port: u16,
    pub state: TcpState,
    pub seq: u32,
    pub ack: u32,
    pub rx_buffer: Vec<u8>,
}

pub struct TcpManager {
    pub sockets: Vec<TcpSocket>,
    next_id: u32,
}

impl TcpManager {
    pub const fn new() -> Self {
        Self {
            sockets: Vec::new(),
            next_id: 1,
        }
    }

    pub fn create_socket(&mut self, local_port: u16) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.sockets.push(TcpSocket {
            id,
            local_port,
            remote_ip: Ipv4Address::UNSPECIFIED,
            remote_port: 0,
            state: TcpState::Closed,
            seq: 0x1000_0000 + id * 1000,
            ack: 0,
            rx_buffer: Vec::new(),
        });
        id
    }
}
