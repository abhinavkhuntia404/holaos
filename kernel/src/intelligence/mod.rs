//! HOLA OS Intelligence Engine 1.0 (FR-903)
//! Independent, local-first, offline-capable intent interpreter & system assistant.
//! Operates strictly through kernel-authorized read/action APIs without external AI dependencies.

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use crate::fs::vfs_disk_usage;
use crate::hal::DEVICE_MGR;
use crate::net::net_snapshot;
use crate::task::SCHEDULER;

#[derive(Debug, Clone)]
pub struct IntelligenceResponse {
    pub reply: String,
    pub action: Option<&'static str>,
}

/// Interpret a natural-language or command query offline
pub fn interpret_query(raw: &str) -> IntelligenceResponse {
    let q = raw.trim().to_ascii_lowercase();

    if q.is_empty() {
        return IntelligenceResponse {
            reply: String::from("HOLA Intelligence: Ask about memory, disk, network, processes, devices, or open apps."),
            action: None,
        };
    }

    if q.contains("network") || q.contains("ip") || q.contains("internet") || q.contains("wifi") {
        let snap = net_snapshot();
        return IntelligenceResponse {
            reply: format!(
                "Network {} ({}) IP {} | GW {} | DNS {} | RX {} TX {} pkts",
                snap.iface_name,
                if snap.link_up { "UP" } else { "DOWN" },
                snap.ip,
                snap.gateway,
                snap.dns,
                snap.rx_packets,
                snap.tx_packets
            ),
            action: if q.contains("open") { Some("network") } else { None },
        };
    }

    if q.contains("disk") || q.contains("storage") || q.contains("space") || q.contains("file") {
        let (total, used, free) = vfs_disk_usage();
        return IntelligenceResponse {
            reply: format!(
                "FAT32 RootFS: {} KiB total, {} KiB used, {} KiB free.",
                total / 1024,
                used / 1024,
                free / 1024
            ),
            action: if q.contains("open") || q.contains("file") { Some("files") } else { None },
        };
    }

    if q.contains("process") || q.contains("task") || q.contains("cpu") || q.contains("memory") || q.contains("ram") {
        let procs = SCHEDULER.lock().list_processes();
        let free_frames = crate::memory::PMM.lock().free_frames();
        return IntelligenceResponse {
            reply: format!(
                "Active tasks: {} | Free physical memory: {} KiB ({} frames).",
                procs.len(),
                free_frames * 4,
                free_frames
            ),
            action: if q.contains("monitor") || q.contains("open") { Some("monitor") } else { None },
        };
    }

    if q.contains("device") || q.contains("hardware") || q.contains("pci") {
        let count = DEVICE_MGR.lock().devices.len();
        return IntelligenceResponse {
            reply: format!("HAL DeviceManager: {} registered hardware devices active.", count),
            action: None,
        };
    }

    if q.contains("light") || q.contains("dark") || q.contains("theme") {
        return IntelligenceResponse {
            reply: String::from("Toggling HOLA Design System theme."),
            action: Some("theme"),
        };
    }

    if q.contains("terminal") {
        return IntelligenceResponse {
            reply: String::from("Focusing HOLA Terminal."),
            action: Some("terminal"),
        };
    }

    if q.contains("setting") {
        return IntelligenceResponse {
            reply: String::from("Opening System Settings."),
            action: Some("settings"),
        };
    }

    if q.contains("diag") || q.contains("health") || q.contains("status") {
        let snap = net_snapshot();
        let (_, used, _) = vfs_disk_usage();
        let procs = SCHEDULER.lock().list_processes().len();
        return IntelligenceResponse {
            reply: format!(
                "System Healthy | {} Tasks | Disk {} KiB used | Net {} ({})",
                procs,
                used / 1024,
                snap.ip,
                snap.iface_name
            ),
            action: None,
        };
    }

    IntelligenceResponse {
        reply: format!("HOLA Intelligence understood '{}'. Try 'status', 'network', 'disk', 'memory', or 'devices'.", raw.trim()),
        action: None,
    }
}
