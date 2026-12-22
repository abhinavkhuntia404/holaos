//! HOLA OS Security, User Management & ELF64 Runtime (Phase 8: FR-801 to FR-806)

#![allow(unused_imports)]

pub mod crypto;
pub mod elf;
pub mod perms;
pub mod users;

pub use elf::{build_sample_elf64, load_elf64_into_space, validate_elf64};
pub use perms::{current_capabilities, has_capability, CAP_ALL, CAP_FS_READ, CAP_FS_WRITE, CAP_NET_ACCESS, CAP_PROC_SPAWN, CAP_SYS_ADMIN};
pub use users::{current_username, init_users, USER_MGR};
