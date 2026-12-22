//! HOLA OS Capability-Based Access Control (HOLA 4.0: FR-4.3)
//! Enforces per-user & per-application capability bitmasks.

#![allow(dead_code)]

use super::users::{UserRole, USER_MGR};

pub const CAP_FS_READ:    u32 = 1 << 0;
pub const CAP_FS_WRITE:   u32 = 1 << 1;
pub const CAP_NET_ACCESS: u32 = 1 << 2;
pub const CAP_PROC_SPAWN: u32 = 1 << 3;
pub const CAP_SYS_ADMIN:  u32 = 1 << 4;
pub const CAP_ALL:        u32 = 0x1F;

pub fn current_capabilities() -> u32 {
    let mgr = USER_MGR.lock();
    match mgr.current_user().map(|u| u.role) {
        Some(UserRole::Administrator) => CAP_ALL,
        Some(UserRole::Standard) => CAP_FS_READ | CAP_FS_WRITE | CAP_NET_ACCESS | CAP_PROC_SPAWN,
        None => CAP_FS_READ,
    }
}

pub fn has_capability(cap: u32) -> bool {
    (current_capabilities() & cap) == cap
}
