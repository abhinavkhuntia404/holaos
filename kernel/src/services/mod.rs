//! HOLA OS System Service Manager (HOLA 4.0: FR-4.8)
//! Tracks and manages core OS background services and daemons.

#![allow(dead_code)]

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    Running,
    Stopped,
}

#[derive(Debug, Clone)]
pub struct SystemService {
    pub name: String,
    pub description: String,
    pub state: ServiceState,
    pub pid: u64,
}

pub struct ServiceManager {
    pub services: Vec<SystemService>,
}

impl ServiceManager {
    pub const fn new() -> Self {
        Self {
            services: Vec::new(),
        }
    }

    pub fn init(&mut self) {
        if !self.services.is_empty() {
            return;
        }
        let defaults = [
            ("vfs_svc", "Virtual Filesystem & FAT32 Storage", 1),
            ("net_svc", "Native TCP/IP & VirtIO-Net Stack", 1),
            ("dhcp_svc", "DHCPv4 Lease & DNS Resolver", 1),
            ("gui_compositor", "1024x768 Double-Buffered Desktop", 1),
            ("notify_svc", "Desktop Notification & Toast Daemon", 1),
            ("telemetry_svc", "Background Kernel Telemetry Worker", 2),
            ("crash_log_svc", "Panic Persistence (/logs/PANIC.LOG)", 1),
        ];
        for (name, desc, pid) in defaults {
            self.services.push(SystemService {
                name: String::from(name),
                description: String::from(desc),
                state: ServiceState::Running,
                pid,
            });
        }
    }

    pub fn toggle(&mut self, name: &str) -> Result<ServiceState, &'static str> {
        let svc = self
            .services
            .iter_mut()
            .find(|s| s.name == name)
            .ok_or("service: not found")?;
        svc.state = match svc.state {
            ServiceState::Running => ServiceState::Stopped,
            ServiceState::Stopped => ServiceState::Running,
        };
        Ok(svc.state)
    }
}

pub static SERVICE_MGR: Mutex<ServiceManager> = Mutex::new(ServiceManager::new());

pub fn init_services() {
    SERVICE_MGR.lock().init();
}
