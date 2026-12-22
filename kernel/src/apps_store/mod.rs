//! HOLA OS Package Manager & Application Store Backend (FR-807, FR-809, FR-1002)
//! Manages the HOLA Official App Catalog, persistent installation into FAT32 /apps,
//! ELF64 Ring 3 execution of installed apps, uninstallation, and TCP/HTTP downloading.

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;
use crate::fs::{vfs_readdir, vfs_read_all, vfs_remove, vfs_stat, vfs_write_all};
use crate::net::device::Ipv4Address;
use crate::net::socket::{close, connect, recv, send, socket, SocketAddr, SocketDomain, SocketType};
use crate::security::{build_sample_elf64, crypto::sha256, validate_elf64};

fn hex_digest(bytes: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for &b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

#[derive(Debug, Clone)]
pub struct StoreCatalogItem {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub filename: &'static str,
    pub permissions: &'static str,
    pub size_bytes: usize,
}

pub const CATALOG: [StoreCatalogItem; 5] = [
    StoreCatalogItem {
        id: "hello-elf",
        name: "Hello Ring3",
        version: "1.0.0",
        description: "Sample isolated Ring 3 ELF64 userland app",
        filename: "HELLO.ELF",
        permissions: "sys.write, sys.exit",
        size_bytes: 164,
    },
    StoreCatalogItem {
        id: "calc-cli",
        name: "HOLA Calc",
        version: "1.0.2",
        description: "Fast integer & hex arithmetic utility",
        filename: "CALC.ELF",
        permissions: "sys.write, sys.read",
        size_bytes: 164,
    },
    StoreCatalogItem {
        id: "notes-app",
        name: "HOLA Notes",
        version: "1.1.0",
        description: "Lightweight persistent markdown note tool",
        filename: "NOTES.ELF",
        permissions: "fs.read, fs.write",
        size_bytes: 164,
    },
    StoreCatalogItem {
        id: "net-probe",
        name: "NetProbe",
        version: "1.0.0",
        description: "Socket & packet latency diagnostic tool",
        filename: "NETPROBE.ELF",
        permissions: "net.socket, net.icmp",
        size_bytes: 164,
    },
    StoreCatalogItem {
        id: "sys-bench",
        name: "SysBench",
        version: "1.0.1",
        description: "CPU, PMM frame & VMM paging benchmark",
        filename: "SYSBENCH.ELF",
        permissions: "sys.info, mem.mmap",
        size_bytes: 164,
    },
];

pub fn app_path(filename: &str) -> String {
    format!("/apps/{}", filename)
}

pub fn is_installed(filename: &str) -> bool {
    vfs_stat(&app_path(filename)).is_ok()
}

pub fn install_catalog_app(id_or_name: &str) -> Result<String, &'static str> {
    let item = CATALOG
        .iter()
        .find(|c| c.id.eq_ignore_ascii_case(id_or_name) || c.name.eq_ignore_ascii_case(id_or_name))
        .ok_or("pkg: application not found in HOLA catalog")?;

    // Ensure /apps directory exists
    if vfs_stat("/apps").is_err() {
        let _ = crate::fs::vfs_mkdir("/apps");
    }

    // Build real static ELF64 executable binary and verify it
    let elf_bin = build_sample_elf64();
    validate_elf64(&elf_bin)?;

    let path = app_path(item.filename);
    vfs_write_all(&path, &elf_bin)?;

    // Write manifest file with SHA-256 integrity digest
    let digest = hex_digest(&sha256(&elf_bin));
    let manifest_name = item.filename.replace(".ELF", ".MAN");
    let manifest = format!(
        "name={}\nversion={}\nentry={}\nperms={}\nsha256={}\n",
        item.name, item.version, item.filename, item.permissions, digest
    );
    let _ = vfs_write_all(&app_path(&manifest_name), manifest.as_bytes());

    crate::gui::notify(
        "App Installed",
        &format!("{} v{} saved to /apps", item.name, item.version),
        crate::gui::NotifyLevel::Success,
    );

    Ok(format!("Installed {} v{} -> {} ({} bytes)", item.name, item.version, path, elf_bin.len()))
}

pub fn uninstall_catalog_app(id_or_name: &str) -> Result<String, &'static str> {
    let item = CATALOG
        .iter()
        .find(|c| c.id.eq_ignore_ascii_case(id_or_name) || c.name.eq_ignore_ascii_case(id_or_name))
        .ok_or("pkg: application not found")?;

    let path = app_path(item.filename);
    vfs_remove(&path)?;

    let manifest_name = item.filename.replace(".ELF", ".MAN");
    let _ = vfs_remove(&app_path(&manifest_name));

    crate::gui::notify(
        "App Removed",
        &format!("{} uninstalled", item.name),
        crate::gui::NotifyLevel::Info,
    );

    Ok(format!("Removed {}", path))
}

pub fn run_installed_app(id_or_name: &str) -> Result<u64, &'static str> {
    let item = CATALOG
        .iter()
        .find(|c| c.id.eq_ignore_ascii_case(id_or_name) || c.name.eq_ignore_ascii_case(id_or_name))
        .ok_or("pkg: application not found")?;

    let path = app_path(item.filename);
    let elf_data = vfs_read_all(&path)?;
    validate_elf64(&elf_data)?;

    // Verify SHA-256 digest against installed .MAN manifest if present
    let manifest_name = item.filename.replace(".ELF", ".MAN");
    if let Ok(man_bytes) = vfs_read_all(&app_path(&manifest_name)) {
        if let Ok(man_str) = core::str::from_utf8(&man_bytes) {
            if let Some(expected) = man_str.lines().find_map(|l| l.strip_prefix("sha256=")) {
                let actual = hex_digest(&sha256(&elf_data));
                if actual != expected.trim() {
                    return Err("pkg: SHA-256 integrity verification failed");
                }
            }
        }
    }

    let pid = crate::task::SCHEDULER
        .lock()
        .spawn_elf64_process(item.id, &elf_data, 5)
        .ok_or("pkg: failed to spawn Ring 3 process")?;

    crate::gui::notify(
        "App Launched",
        &format!("{} running (PID {})", item.name, pid),
        crate::gui::NotifyLevel::Info,
    );

    Ok(pid)
}

pub fn list_installed_apps() -> Vec<(String, usize)> {
    let mut out = Vec::new();
    if let Ok(entries) = vfs_readdir("/apps") {
        for e in entries {
            if e.name.ends_with(".ELF") || e.name.ends_with(".elf") {
                out.push((e.name, e.size));
            }
        }
    }
    out
}

/// Download a file over HTTP/TCP using HOLA's native BSD Socket API and save it to VFS
pub fn http_download_to_vfs(ip_str: &str, port: u16, url_path: &str, dest_path: &str) -> Result<usize, &'static str> {
    let ip = Ipv4Address::parse(ip_str).ok_or("wget: invalid IPv4 address")?;
    let fd = socket(SocketDomain::AfInet, SocketType::SockStream)?;
    if let Err(e) = connect(fd, SocketAddr { ip, port }) {
        let _ = close(fd);
        return Err(e);
    }

    let req = format!(
        "GET {} HTTP/1.0\r\nHost: {}\r\nUser-Agent: HOLA-OS/1.0\r\nConnection: close\r\n\r\n",
        url_path, ip_str
    );
    if let Err(e) = send(fd, req.as_bytes()) {
        let _ = close(fd);
        return Err(e);
    }

    let mut total_data = Vec::new();
    let mut buf = [0u8; 1024];
    for _ in 0..50_000 {
        if let Ok(n) = recv(fd, &mut buf) {
            if n > 0 {
                total_data.extend_from_slice(&buf[..n]);
                if total_data.len() >= 65536 {
                    break;
                }
            }
        }
        unsafe { core::arch::asm!("pause"); }
    }
    let _ = close(fd);

    if total_data.is_empty() {
        return Err("wget: no data received from server");
    }

    // Strip HTTP headers if present
    let body = if let Some(pos) = total_data.windows(4).position(|w| w == b"\r\n\r\n") {
        &total_data[pos + 4..]
    } else {
        &total_data[..]
    };

    vfs_write_all(dest_path, body)?;
    Ok(body.len())
}

pub static STORE_LOCK: Mutex<()> = Mutex::new(());
