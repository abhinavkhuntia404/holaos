//! HOLA OS BSD-Style Kernel Socket API (FR-711)
//! Provides socket(), bind(), listen(), accept(), connect(), send(), recv(),
//! sendto(), recvfrom(), shutdown(), and close() over UDP and TCP.

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use spin::Mutex;
use super::device::Ipv4Address;
use super::ipv4::IP_PROTO_TCP;
use super::tcp::{TcpHeader, TcpState, TCP_FLAG_ACK, TCP_FLAG_FIN, TCP_FLAG_PSH, TCP_FLAG_SYN};
use super::GLOBAL_NET;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketDomain {
    AfInet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketType {
    SockStream, // TCP
    SockDgram,  // UDP
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SocketAddr {
    pub ip: Ipv4Address,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub struct KernelSocket {
    pub fd: u32,
    pub domain: SocketDomain,
    pub sock_type: SocketType,
    pub local_port: u16,
    pub remote_ip: Ipv4Address,
    pub remote_port: u16,
    pub is_bound: bool,
    pub is_listening: bool,
    pub is_connected: bool,
    pub tcp_id: Option<u32>,
}

pub struct SocketManager {
    sockets: Vec<KernelSocket>,
    next_fd: u32,
    next_ephemeral_port: u16,
}

impl SocketManager {
    pub const fn new() -> Self {
        Self {
            sockets: Vec::new(),
            next_fd: 100,
            next_ephemeral_port: 49152,
        }
    }

    fn alloc_ephemeral_port(&mut self) -> u16 {
        let p = self.next_ephemeral_port;
        self.next_ephemeral_port = if p == 65534 { 49152 } else { p + 1 };
        p
    }

    pub fn socket(&mut self, domain: SocketDomain, sock_type: SocketType) -> Result<u32, &'static str> {
        let fd = self.next_fd;
        self.next_fd += 1;
        let port = self.alloc_ephemeral_port();

        let tcp_id = if sock_type == SocketType::SockStream {
            Some(GLOBAL_NET.lock().tcp_mgr.create_socket(port))
        } else {
            None
        };

        self.sockets.push(KernelSocket {
            fd,
            domain,
            sock_type,
            local_port: port,
            remote_ip: Ipv4Address::UNSPECIFIED,
            remote_port: 0,
            is_bound: false,
            is_listening: false,
            is_connected: false,
            tcp_id,
        });

        Ok(fd)
    }

    pub fn bind(&mut self, fd: u32, addr: SocketAddr) -> Result<(), &'static str> {
        let sock = self
            .sockets
            .iter_mut()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?;
        sock.local_port = addr.port;
        sock.is_bound = true;

        if let Some(tid) = sock.tcp_id {
            let mut net = GLOBAL_NET.lock();
            if let Some(ts) = net.tcp_mgr.sockets.iter_mut().find(|t| t.id == tid) {
                ts.local_port = addr.port;
            }
        }
        Ok(())
    }

    pub fn listen(&mut self, fd: u32) -> Result<(), &'static str> {
        let sock = self
            .sockets
            .iter_mut()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?;
        if sock.sock_type != SocketType::SockStream {
            return Err("listen: only supported on SOCK_STREAM");
        }
        sock.is_listening = true;
        if let Some(tid) = sock.tcp_id {
            let mut net = GLOBAL_NET.lock();
            if let Some(ts) = net.tcp_mgr.sockets.iter_mut().find(|t| t.id == tid) {
                ts.state = TcpState::Listen;
            }
        }
        Ok(())
    }

    pub fn accept(&mut self, fd: u32) -> Result<(u32, SocketAddr), &'static str> {
        let sock = self
            .sockets
            .iter()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?;
        if !sock.is_listening {
            return Err("accept: socket not listening");
        }
        Err("accept: no pending incoming connections")
    }

    pub fn connect(&mut self, fd: u32, addr: SocketAddr) -> Result<(), &'static str> {
        let sock = self
            .sockets
            .iter_mut()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?;

        sock.remote_ip = addr.ip;
        sock.remote_port = addr.port;

        if sock.sock_type == SocketType::SockDgram {
            sock.is_connected = true;
            return Ok(());
        }

        let tid = sock.tcp_id.ok_or("connect: missing TCP control block")?;
        let local_port = sock.local_port;

        let mut net = GLOBAL_NET.lock();
        let src_ip = net.ip_addr;
        let seq = {
            let ts = net
                .tcp_mgr
                .sockets
                .iter_mut()
                .find(|t| t.id == tid)
                .ok_or("connect: TCP socket not found")?;
            ts.remote_ip = addr.ip;
            ts.remote_port = addr.port;
            ts.state = TcpState::SynSent;
            ts.seq
        };

        let syn = TcpHeader::build_segment(
            src_ip,
            addr.ip,
            local_port,
            addr.port,
            seq,
            0,
            TCP_FLAG_SYN,
            65535,
            &[],
        );
        net.send_ipv4(addr.ip, IP_PROTO_TCP, &syn)?;

        // Poll for SYN-ACK
        for _ in 0..300_000 {
            net.poll();
            let established = net
                .tcp_mgr
                .sockets
                .iter()
                .find(|t| t.id == tid)
                .map(|t| t.state == TcpState::Established)
                .unwrap_or(false);
            if established {
                let (new_seq, ack) = {
                    let ts = net.tcp_mgr.sockets.iter_mut().find(|t| t.id == tid).unwrap();
                    ts.seq = ts.seq.wrapping_add(1);
                    (ts.seq, ts.ack)
                };
                let ack_seg = TcpHeader::build_segment(
                    src_ip,
                    addr.ip,
                    local_port,
                    addr.port,
                    new_seq,
                    ack,
                    TCP_FLAG_ACK,
                    65535,
                    &[],
                );
                let _ = net.send_ipv4(addr.ip, IP_PROTO_TCP, &ack_seg);
                sock.is_connected = true;
                return Ok(());
            }
            unsafe { core::arch::asm!("pause"); }
        }

        Err("connect: TCP handshake timed out")
    }

    pub fn send(&mut self, fd: u32, data: &[u8]) -> Result<usize, &'static str> {
        let sock = self
            .sockets
            .iter()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?
            .clone();

        if !sock.is_connected {
            return Err("send: socket not connected");
        }

        if sock.sock_type == SocketType::SockDgram {
            return self.sendto(fd, data, SocketAddr { ip: sock.remote_ip, port: sock.remote_port });
        }

        let tid = sock.tcp_id.ok_or("send: missing TCP control block")?;
        let mut net = GLOBAL_NET.lock();
        let src_ip = net.ip_addr;
        let (seq, ack) = {
            let ts = net
                .tcp_mgr
                .sockets
                .iter_mut()
                .find(|t| t.id == tid)
                .ok_or("send: TCP socket not found")?;
            let s = ts.seq;
            ts.seq = ts.seq.wrapping_add(data.len() as u32);
            (s, ts.ack)
        };

        let seg = TcpHeader::build_segment(
            src_ip,
            sock.remote_ip,
            sock.local_port,
            sock.remote_port,
            seq,
            ack,
            TCP_FLAG_PSH | TCP_FLAG_ACK,
            65535,
            data,
        );
        net.send_ipv4(sock.remote_ip, IP_PROTO_TCP, &seg)?;
        Ok(data.len())
    }

    pub fn recv(&mut self, fd: u32, buf: &mut [u8]) -> Result<usize, &'static str> {
        let sock = self
            .sockets
            .iter()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?
            .clone();

        if sock.sock_type == SocketType::SockDgram {
            let (n, _) = self.recvfrom(fd, buf)?;
            return Ok(n);
        }

        let tid = sock.tcp_id.ok_or("recv: missing TCP control block")?;
        let mut net = GLOBAL_NET.lock();
        net.poll();

        let ts = net
            .tcp_mgr
            .sockets
            .iter_mut()
            .find(|t| t.id == tid)
            .ok_or("recv: TCP socket not found")?;

        if ts.rx_buffer.is_empty() {
            return Ok(0);
        }

        let n = buf.len().min(ts.rx_buffer.len());
        buf[..n].copy_from_slice(&ts.rx_buffer[..n]);
        ts.rx_buffer.drain(..n);
        Ok(n)
    }

    pub fn sendto(&mut self, fd: u32, data: &[u8], dest: SocketAddr) -> Result<usize, &'static str> {
        let sock = self
            .sockets
            .iter()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?;
        if sock.sock_type != SocketType::SockDgram {
            return Err("sendto: requires SOCK_DGRAM");
        }
        let local_port = sock.local_port;
        GLOBAL_NET.lock().send_udp(local_port, dest.ip, dest.port, data)?;
        Ok(data.len())
    }

    pub fn recvfrom(&mut self, fd: u32, buf: &mut [u8]) -> Result<(usize, SocketAddr), &'static str> {
        let sock = self
            .sockets
            .iter()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?;
        let local_port = sock.local_port;

        let mut net = GLOBAL_NET.lock();
        net.poll();
        if let Some(dgram) = net.udp_inbox.pop_for_port(local_port) {
            let n = buf.len().min(dgram.data.len());
            buf[..n].copy_from_slice(&dgram.data[..n]);
            return Ok((n, SocketAddr { ip: dgram.src_ip, port: dgram.src_port }));
        }
        Err("recvfrom: would block (no datagram available)")
    }

    pub fn shutdown(&mut self, fd: u32) -> Result<(), &'static str> {
        let sock = self
            .sockets
            .iter_mut()
            .find(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?;
        if let Some(tid) = sock.tcp_id {
            if sock.is_connected {
                let mut net = GLOBAL_NET.lock();
                let src_ip = net.ip_addr;
                if let Some(ts) = net.tcp_mgr.sockets.iter_mut().find(|t| t.id == tid) {
                    let seg = TcpHeader::build_segment(
                        src_ip,
                        sock.remote_ip,
                        sock.local_port,
                        sock.remote_port,
                        ts.seq,
                        ts.ack,
                        TCP_FLAG_FIN | TCP_FLAG_ACK,
                        65535,
                        &[],
                    );
                    ts.state = TcpState::FinWait1;
                    let _ = net.send_ipv4(sock.remote_ip, IP_PROTO_TCP, &seg);
                }
            }
        }
        sock.is_connected = false;
        Ok(())
    }

    pub fn close(&mut self, fd: u32) -> Result<(), &'static str> {
        let _ = self.shutdown(fd);
        let pos = self
            .sockets
            .iter()
            .position(|s| s.fd == fd)
            .ok_or("socket: invalid descriptor")?;
        let removed = self.sockets.remove(pos);
        if let Some(tid) = removed.tcp_id {
            let mut net = GLOBAL_NET.lock();
            net.tcp_mgr.sockets.retain(|t| t.id != tid);
        }
        Ok(())
    }

    pub fn list(&self) -> Vec<KernelSocket> {
        self.sockets.clone()
    }
}

pub static SOCKET_MGR: Mutex<SocketManager> = Mutex::new(SocketManager::new());

pub fn socket(domain: SocketDomain, sock_type: SocketType) -> Result<u32, &'static str> {
    SOCKET_MGR.lock().socket(domain, sock_type)
}

pub fn bind(fd: u32, addr: SocketAddr) -> Result<(), &'static str> {
    SOCKET_MGR.lock().bind(fd, addr)
}

pub fn listen(fd: u32) -> Result<(), &'static str> {
    SOCKET_MGR.lock().listen(fd)
}

pub fn accept(fd: u32) -> Result<(u32, SocketAddr), &'static str> {
    SOCKET_MGR.lock().accept(fd)
}

pub fn connect(fd: u32, addr: SocketAddr) -> Result<(), &'static str> {
    SOCKET_MGR.lock().connect(fd, addr)
}

pub fn send(fd: u32, data: &[u8]) -> Result<usize, &'static str> {
    SOCKET_MGR.lock().send(fd, data)
}

pub fn recv(fd: u32, buf: &mut [u8]) -> Result<usize, &'static str> {
    SOCKET_MGR.lock().recv(fd, buf)
}

pub fn sendto(fd: u32, data: &[u8], dest: SocketAddr) -> Result<usize, &'static str> {
    SOCKET_MGR.lock().sendto(fd, data, dest)
}

pub fn recvfrom(fd: u32, buf: &mut [u8]) -> Result<(usize, SocketAddr), &'static str> {
    SOCKET_MGR.lock().recvfrom(fd, buf)
}

pub fn shutdown(fd: u32) -> Result<(), &'static str> {
    SOCKET_MGR.lock().shutdown(fd)
}

pub fn close(fd: u32) -> Result<(), &'static str> {
    SOCKET_MGR.lock().close(fd)
}
