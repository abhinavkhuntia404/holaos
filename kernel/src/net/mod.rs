//! HOLA OS Native Networking Subsystem (FR-601 to FR-607)
//! Modular TCP/IP stack: VirtIO-Net, Loopback, Ethernet II, ARP, IPv4, ICMP, UDP, TCP, DHCP, DNS.

#![allow(dead_code)]

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use spin::Mutex;
use crate::serial_println;

pub mod arp;
pub mod device;
pub mod dhcp;
pub mod dns;
pub mod ethernet;
pub mod icmp;
pub mod ipv4;
pub mod socket;
pub mod tcp;
pub mod udp;
pub mod virtio_net;

pub use arp::{ArpPacket, ArpTable, ARP_OP_REPLY, ARP_OP_REQUEST};
pub use device::{Ipv4Address, LoopbackNetDevice, MacAddress, NetworkDevice};
pub use dhcp::{build_dhcp_discover, build_dhcp_request, parse_dhcp_reply, DHCP_ACK, DHCP_CLIENT_PORT, DHCP_OFFER, DHCP_SERVER_PORT};
pub use dns::{build_dns_query, parse_dns_response, DNS_PORT};
pub use ethernet::{EthernetHeader, ETHERTYPE_ARP, ETHERTYPE_IPV4};
pub use icmp::{IcmpPacket, ICMP_ECHO_REPLY, ICMP_ECHO_REQUEST};
pub use ipv4::{Ipv4Header, IP_PROTO_ICMP, IP_PROTO_TCP, IP_PROTO_UDP};
pub use tcp::{TcpHeader, TcpManager, TcpState, TCP_FLAG_ACK, TCP_FLAG_FIN, TCP_FLAG_RST, TCP_FLAG_SYN};
pub use udp::{UdpDatagram, UdpHeader, UdpInbox};
pub use virtio_net::VirtioNetDevice;

#[derive(Debug, Clone)]
pub struct NetStatusSnapshot {
    pub iface_name: &'static str,
    pub mac: MacAddress,
    pub ip: Ipv4Address,
    pub netmask: Ipv4Address,
    pub gateway: Ipv4Address,
    pub dns: Ipv4Address,
    pub link_up: bool,
    pub tx_packets: u64,
    pub rx_packets: u64,
    pub tx_bytes: u64,
    pub rx_bytes: u64,
}

pub struct NetworkStack {
    device: Option<Arc<dyn NetworkDevice>>,
    pub ip_addr: Ipv4Address,
    pub netmask: Ipv4Address,
    pub gateway: Ipv4Address,
    pub dns_server: Ipv4Address,
    pub arp_table: ArpTable,
    pub udp_inbox: UdpInbox,
    pub tcp_mgr: TcpManager,
    pub icmp_replies: VecDeque<(Ipv4Address, u16, u16, u64)>,
    pub tx_packets: u64,
    pub rx_packets: u64,
    pub tx_bytes: u64,
    pub rx_bytes: u64,
    next_ip_id: u16,
}

impl NetworkStack {
    pub const fn new() -> Self {
        Self {
            device: None,
            ip_addr: Ipv4Address::UNSPECIFIED,
            netmask: Ipv4Address::new(255, 255, 255, 0),
            gateway: Ipv4Address::UNSPECIFIED,
            dns_server: Ipv4Address::UNSPECIFIED,
            arp_table: ArpTable::new(),
            udp_inbox: UdpInbox::new(),
            tcp_mgr: TcpManager::new(),
            icmp_replies: VecDeque::new(),
            tx_packets: 0,
            rx_packets: 0,
            tx_bytes: 0,
            rx_bytes: 0,
            next_ip_id: 1,
        }
    }

    pub fn attach_device(&mut self, dev: Arc<dyn NetworkDevice>) {
        self.device = Some(dev);
    }

    pub fn mac(&self) -> MacAddress {
        self.device.as_ref().map(|d| d.mac_address()).unwrap_or(MacAddress::ZERO)
    }

    pub fn iface_name(&self) -> &'static str {
        self.device.as_ref().map(|d| d.name()).unwrap_or("none")
    }

    pub fn snapshot(&self) -> NetStatusSnapshot {
        NetStatusSnapshot {
            iface_name: self.iface_name(),
            mac: self.mac(),
            ip: self.ip_addr,
            netmask: self.netmask,
            gateway: self.gateway,
            dns: self.dns_server,
            link_up: self.device.as_ref().map(|d| d.is_link_up()).unwrap_or(false),
            tx_packets: self.tx_packets,
            rx_packets: self.rx_packets,
            tx_bytes: self.tx_bytes,
            rx_bytes: self.rx_bytes,
        }
    }

    fn send_raw_frame(&mut self, frame: &[u8]) -> Result<(), &'static str> {
        let dev = self.device.as_ref().ok_or("net: no network interface attached")?;
        dev.send_packet(frame)?;
        self.tx_packets += 1;
        self.tx_bytes += frame.len() as u64;
        Ok(())
    }

    /// Poll RX queue and dispatch incoming Ethernet frames
    pub fn poll(&mut self) {
        let dev = match self.device.as_ref() {
            Some(d) => d.clone(),
            None => return,
        };

        for _ in 0..16 {
            let pkt = match dev.receive_packet() {
                Some(p) => p,
                None => break,
            };

            self.rx_packets += 1;
            self.rx_bytes += pkt.len() as u64;

            if let Some((eth, payload)) = EthernetHeader::parse(pkt.as_slice()) {
                match eth.ethertype {
                    ETHERTYPE_ARP => self.handle_arp(payload),
                    ETHERTYPE_IPV4 => self.handle_ipv4(eth.src, payload),
                    _ => {}
                }
            }
        }
    }

    fn handle_arp(&mut self, payload: &[u8]) {
        if let Some(arp) = ArpPacket::parse(payload) {
            self.arp_table.insert(arp.sender_ip, arp.sender_mac);

            if arp.operation == ARP_OP_REQUEST && arp.target_ip == self.ip_addr && self.ip_addr != Ipv4Address::UNSPECIFIED {
                let our_mac = self.mac();
                let reply = ArpPacket {
                    operation: ARP_OP_REPLY,
                    sender_mac: our_mac,
                    sender_ip: self.ip_addr,
                    target_mac: arp.sender_mac,
                    target_ip: arp.sender_ip,
                };
                let frame = EthernetHeader::build_frame(
                    arp.sender_mac,
                    our_mac,
                    ETHERTYPE_ARP,
                    &reply.to_bytes(),
                );
                let _ = self.send_raw_frame(&frame);
            }
        }
    }

    fn handle_ipv4(&mut self, src_mac: MacAddress, payload: &[u8]) {
        if let Some((ip_hdr, ip_payload)) = Ipv4Header::parse(payload) {
            // Learn sender MAC -> IP mapping for direct peers
            if ip_hdr.src != Ipv4Address::UNSPECIFIED {
                self.arp_table.insert(ip_hdr.src, src_mac);
            }

            match ip_hdr.protocol {
                IP_PROTO_ICMP => self.handle_icmp(ip_hdr.src, ip_payload),
                IP_PROTO_UDP => self.handle_udp(ip_hdr.src, ip_payload),
                IP_PROTO_TCP => self.handle_tcp(ip_hdr.src, ip_payload),
                _ => {}
            }
        }
    }

    fn handle_icmp(&mut self, src_ip: Ipv4Address, payload: &[u8]) {
        if let Some(icmp) = IcmpPacket::parse(payload) {
            if icmp.msg_type == ICMP_ECHO_REQUEST {
                // Reply to incoming ping
                let reply = IcmpPacket::build_echo(
                    ICMP_ECHO_REPLY,
                    icmp.identifier,
                    icmp.sequence,
                    icmp.payload,
                );
                let _ = self.send_ipv4(src_ip, IP_PROTO_ICMP, &reply);
            } else if icmp.msg_type == ICMP_ECHO_REPLY {
                let ticks = unsafe { crate::arch::x86_64::idt::TIMER_TICKS };
                if self.icmp_replies.len() < 16 {
                    self.icmp_replies.push_back((src_ip, icmp.identifier, icmp.sequence, ticks));
                }
            }
        }
    }

    fn handle_udp(&mut self, src_ip: Ipv4Address, payload: &[u8]) {
        if let Some((udp_hdr, udp_payload)) = UdpHeader::parse(payload) {
            self.udp_inbox.push(UdpDatagram {
                src_ip,
                src_port: udp_hdr.src_port,
                dst_port: udp_hdr.dst_port,
                data: udp_payload.to_vec(),
            });
        }
    }

    fn handle_tcp(&mut self, src_ip: Ipv4Address, payload: &[u8]) {
        if let Some((tcp_hdr, tcp_payload)) = TcpHeader::parse(payload) {
            for sock in self.tcp_mgr.sockets.iter_mut() {
                if sock.local_port == tcp_hdr.dst_port && sock.remote_ip == src_ip {
                    if (tcp_hdr.flags & TCP_FLAG_RST) != 0 {
                        sock.state = TcpState::Closed;
                    } else if sock.state == TcpState::SynSent
                        && (tcp_hdr.flags & (TCP_FLAG_SYN | TCP_FLAG_ACK)) == (TCP_FLAG_SYN | TCP_FLAG_ACK)
                    {
                        sock.ack = tcp_hdr.seq_num.wrapping_add(1);
                        sock.state = TcpState::Established;
                    } else if sock.state == TcpState::Established && !tcp_payload.is_empty() {
                        sock.rx_buffer.extend_from_slice(tcp_payload);
                        sock.ack = sock.ack.wrapping_add(tcp_payload.len() as u32);
                    } else if (tcp_hdr.flags & TCP_FLAG_FIN) != 0 {
                        sock.ack = sock.ack.wrapping_add(1);
                        sock.state = TcpState::CloseWait;
                    }
                    break;
                }
            }
        }
    }

    fn next_hop(&self, dst_ip: Ipv4Address) -> Ipv4Address {
        if dst_ip == Ipv4Address::BROADCAST {
            return dst_ip;
        }
        let mask = self.netmask.to_u32();
        if (self.ip_addr.to_u32() & mask) == (dst_ip.to_u32() & mask) || self.gateway == Ipv4Address::UNSPECIFIED {
            dst_ip
        } else {
            self.gateway
        }
    }

    fn resolve_mac(&mut self, dst_ip: Ipv4Address) -> Option<MacAddress> {
        if dst_ip == Ipv4Address::BROADCAST {
            return Some(MacAddress::BROADCAST);
        }
        if self.iface_name() == "lo0" {
            return Some(self.mac());
        }

        let hop = self.next_hop(dst_ip);
        if let Some(mac) = self.arp_table.lookup(hop) {
            return Some(mac);
        }

        // Send ARP Request
        let our_mac = self.mac();
        let req = ArpPacket {
            operation: ARP_OP_REQUEST,
            sender_mac: our_mac,
            sender_ip: self.ip_addr,
            target_mac: MacAddress::ZERO,
            target_ip: hop,
        };
        let frame = EthernetHeader::build_frame(
            MacAddress::BROADCAST,
            our_mac,
            ETHERTYPE_ARP,
            &req.to_bytes(),
        );
        let _ = self.send_raw_frame(&frame);

        // Poll briefly for ARP Reply
        for _ in 0..200_000 {
            self.poll();
            if let Some(mac) = self.arp_table.lookup(hop) {
                return Some(mac);
            }
            unsafe { core::arch::asm!("pause"); }
        }

        None
    }

    pub fn send_ipv4(&mut self, dst_ip: Ipv4Address, protocol: u8, payload: &[u8]) -> Result<(), &'static str> {
        let dst_mac = self.resolve_mac(dst_ip).ok_or("net: ARP resolution failed (host unreachable)")?;
        let id = self.next_ip_id;
        self.next_ip_id = self.next_ip_id.wrapping_add(1);

        let ip_pkt = Ipv4Header::build_packet(self.ip_addr, dst_ip, protocol, id, payload);
        let frame = EthernetHeader::build_frame(dst_mac, self.mac(), ETHERTYPE_IPV4, &ip_pkt);
        self.send_raw_frame(&frame)
    }

    pub fn send_udp(
        &mut self,
        src_port: u16,
        dst_ip: Ipv4Address,
        dst_port: u16,
        payload: &[u8],
    ) -> Result<(), &'static str> {
        let udp_pkt = UdpHeader::build_packet(self.ip_addr, dst_ip, src_port, dst_port, payload);
        self.send_ipv4(dst_ip, IP_PROTO_UDP, &udp_pkt)
    }

    /// Execute DHCP 4-way handshake (DISCOVER -> OFFER -> REQUEST -> ACK)
    pub fn run_dhcp(&mut self) -> Result<Ipv4Address, &'static str> {
        if self.iface_name() == "lo0" {
            self.ip_addr = Ipv4Address::LOCALHOST;
            self.netmask = Ipv4Address::new(255, 0, 0, 0);
            return Ok(self.ip_addr);
        }

        let xid = 0x484F_4C41u32;
        let mac = self.mac();

        // 1. Send DHCP DISCOVER
        let discover = build_dhcp_discover(mac, xid);
        let udp_disc = UdpHeader::build_packet(
            Ipv4Address::UNSPECIFIED,
            Ipv4Address::BROADCAST,
            DHCP_CLIENT_PORT,
            DHCP_SERVER_PORT,
            &discover,
        );
        let ip_disc = Ipv4Header::build_packet(
            Ipv4Address::UNSPECIFIED,
            Ipv4Address::BROADCAST,
            IP_PROTO_UDP,
            1,
            &udp_disc,
        );
        let eth_disc = EthernetHeader::build_frame(MacAddress::BROADCAST, mac, ETHERTYPE_IPV4, &ip_disc);
        self.send_raw_frame(&eth_disc)?;

        // 2. Wait for DHCP OFFER
        let mut offer = None;
        for _ in 0..400_000 {
            self.poll();
            if let Some(dgram) = self.udp_inbox.pop_for_port(DHCP_CLIENT_PORT) {
                if let Some(lease) = parse_dhcp_reply(&dgram.data, xid) {
                    if lease.msg_type == DHCP_OFFER {
                        offer = Some(lease);
                        break;
                    }
                }
            }
            unsafe { core::arch::asm!("pause"); }
        }

        let offer_lease = offer.ok_or("dhcp: timed out waiting for OFFER")?;

        // 3. Send DHCP REQUEST
        let req = build_dhcp_request(mac, xid, offer_lease.assigned_ip, offer_lease.server_id);
        let udp_req = UdpHeader::build_packet(
            Ipv4Address::UNSPECIFIED,
            Ipv4Address::BROADCAST,
            DHCP_CLIENT_PORT,
            DHCP_SERVER_PORT,
            &req,
        );
        let ip_req = Ipv4Header::build_packet(
            Ipv4Address::UNSPECIFIED,
            Ipv4Address::BROADCAST,
            IP_PROTO_UDP,
            2,
            &udp_req,
        );
        let eth_req = EthernetHeader::build_frame(MacAddress::BROADCAST, mac, ETHERTYPE_IPV4, &ip_req);
        self.send_raw_frame(&eth_req)?;

        // 4. Wait for DHCP ACK
        let mut ack = None;
        for _ in 0..400_000 {
            self.poll();
            if let Some(dgram) = self.udp_inbox.pop_for_port(DHCP_CLIENT_PORT) {
                if let Some(lease) = parse_dhcp_reply(&dgram.data, xid) {
                    if lease.msg_type == DHCP_ACK {
                        ack = Some(lease);
                        break;
                    }
                }
            }
            unsafe { core::arch::asm!("pause"); }
        }

        let final_lease = ack.ok_or("dhcp: timed out waiting for ACK")?;
        self.ip_addr = final_lease.assigned_ip;
        self.netmask = final_lease.subnet_mask;
        self.gateway = final_lease.gateway;
        self.dns_server = final_lease.dns_server;

        Ok(self.ip_addr)
    }

    /// Send ICMP Echo Request and wait for Echo Reply
    pub fn ping(&mut self, dst_ip: Ipv4Address, seq: u16) -> Result<u64, &'static str> {
        let start_ticks = unsafe { crate::arch::x86_64::idt::TIMER_TICKS };
        let id = 0x484Fu16;
        let payload = b"HOLA-OS-PING-64B";
        let icmp = IcmpPacket::build_echo(ICMP_ECHO_REQUEST, id, seq, payload);

        self.send_ipv4(dst_ip, IP_PROTO_ICMP, &icmp)?;

        for _ in 0..400_000 {
            self.poll();
            if let Some(pos) = self.icmp_replies.iter().position(|&(ip, r_id, r_seq, _)| {
                ip == dst_ip && r_id == id && r_seq == seq
            }) {
                let (_, _, _, rx_ticks) = self.icmp_replies.remove(pos).unwrap();
                let elapsed_ticks = rx_ticks.saturating_sub(start_ticks);
                return Ok(elapsed_ticks * 10); // 100 Hz PIT = 10ms per tick
            }
            unsafe { core::arch::asm!("pause"); }
        }

        Err("ping: request timed out")
    }

    /// Resolve hostname via DNS A-record query
    pub fn dns_lookup(&mut self, hostname: &str) -> Result<Ipv4Address, &'static str> {
        if let Some(ip) = Ipv4Address::parse(hostname) {
            return Ok(ip);
        }
        if self.dns_server == Ipv4Address::UNSPECIFIED {
            return Err("dns: no DNS server configured");
        }

        let tx_id = 0x1234u16;
        let local_port = 53053u16;
        let query = build_dns_query(tx_id, hostname);
        self.send_udp(local_port, self.dns_server, DNS_PORT, &query)?;

        for _ in 0..400_000 {
            self.poll();
            if let Some(dgram) = self.udp_inbox.pop_for_port(local_port) {
                if let Some(ip) = parse_dns_response(&dgram.data, tx_id) {
                    return Ok(ip);
                }
            }
            unsafe { core::arch::asm!("pause"); }
        }

        Err("dns: query timed out")
    }
}

pub static GLOBAL_NET: Mutex<NetworkStack> = Mutex::new(NetworkStack::new());

/// Initialize the HOLA Networking Subsystem (FR-601 to FR-607)
pub fn init_network() {
    let mut stack = GLOBAL_NET.lock();

    match crate::arch::x86_64::pci::find_virtio_net() {
        Some(io_base) => {
            serial_println!("[    0.000000] pci: found VirtIO Network controller (io 0x{:04X})", io_base);
            match VirtioNetDevice::new(io_base) {
                Ok(dev) => {
                    stack.attach_device(Arc::new(dev));
                    match stack.run_dhcp() {
                        Ok(ip) => {
                            serial_println!(
                                "[    0.000000] dhcp: eth0 configured IP {} / mask {} / gw {} / dns {}",
                                ip,
                                stack.netmask,
                                stack.gateway,
                                stack.dns_server
                            );
                        }
                        Err(e) => {
                            // Fallback static QEMU user-net defaults if DHCP timed out
                            stack.ip_addr = Ipv4Address::new(10, 0, 2, 15);
                            stack.netmask = Ipv4Address::new(255, 255, 255, 0);
                            stack.gateway = Ipv4Address::new(10, 0, 2, 2);
                            stack.dns_server = Ipv4Address::new(10, 0, 2, 3);
                            serial_println!(
                                "[    0.000000] net: {} — assigned static fallback {}",
                                e,
                                stack.ip_addr
                            );
                        }
                    }
                    return;
                }
                Err(e) => {
                    serial_println!("[    0.000000] virtio-net: init failed: {}", e);
                }
            }
        }
        None => {
            serial_println!("[    0.000000] net: no VirtIO NIC detected; enabling loopback interface lo0");
        }
    }

    let lo = LoopbackNetDevice::new();
    stack.attach_device(Arc::new(lo));
    stack.ip_addr = Ipv4Address::LOCALHOST;
    stack.netmask = Ipv4Address::new(255, 0, 0, 0);
    serial_println!("[    0.000000] net: lo0 active at 127.0.0.1");
}

pub fn poll_network() {
    GLOBAL_NET.lock().poll();
}

pub fn net_snapshot() -> NetStatusSnapshot {
    GLOBAL_NET.lock().snapshot()
}

pub fn net_arp_entries() -> Vec<(Ipv4Address, MacAddress)> {
    GLOBAL_NET.lock().arp_table.entries().to_vec()
}

pub fn net_ping(target: &str, seq: u16) -> Result<(Ipv4Address, u64), &'static str> {
    let mut stack = GLOBAL_NET.lock();
    let ip = stack.dns_lookup(target)?;
    let rtt = stack.ping(ip, seq)?;
    Ok((ip, rtt))
}

pub fn net_dhcp() -> Result<Ipv4Address, &'static str> {
    GLOBAL_NET.lock().run_dhcp()
}

pub fn net_dns_lookup(host: &str) -> Result<Ipv4Address, &'static str> {
    GLOBAL_NET.lock().dns_lookup(host)
}

pub fn net_set_static(ip: Ipv4Address, netmask: Ipv4Address, gateway: Ipv4Address, dns: Ipv4Address) {
    let mut stack = GLOBAL_NET.lock();
    stack.ip_addr = ip;
    stack.netmask = netmask;
    stack.gateway = gateway;
    stack.dns_server = dns;
}

pub fn net_status_badge() -> String {
    let snap = net_snapshot();
    if snap.ip != Ipv4Address::UNSPECIFIED && snap.link_up {
        if snap.iface_name == "lo0" {
            String::from("[NET: LO]")
        } else {
            format!("[NET: {}]", snap.ip)
        }
    } else {
        String::from("[NET: DOWN]")
    }
}
