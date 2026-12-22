//! HOLA OS Storage Subsystem & Filesystem Management (FR-501 to FR-507)

#![allow(unused_imports)]

extern crate alloc;
use alloc::sync::Arc;
use crate::serial_println;

pub mod ahci;
pub mod block;
pub mod cache;
pub mod virtio_blk;
pub mod partition;
pub mod fat32;
pub mod ramfs;
pub mod vfs;

pub use block::{BlockDevice, RamBlockDevice, SECTOR_SIZE};
pub use cache::BlockCache;
pub use virtio_blk::VirtioBlockDevice;
pub use partition::{parse_mbr, write_mbr_fat32, PartitionInfo};
pub use fat32::{Fat32Filesystem, Fat32Entry};
pub use ramfs::{init_fs, GLOBAL_FS, RamFs};
pub use vfs::*;

/// Initialize the HOLA Storage Engine 1.0 (FR-501 to FR-507)
pub fn init_storage() {
    vfs_init();

    // 1. Check for hardware VirtIO Block device
    let blk_opt = crate::arch::x86_64::pci::find_virtio_blk();
    if let Some(abar) = crate::arch::x86_64::pci::find_ahci_abar() {
        if let Some((ahci_dev, port)) = ahci::AhciBlockDevice::probe_and_init(abar) {
            serial_println!(
                "[    0.000000] ahci0: SATA port {} active ({} sectors / {} MiB at ABAR 0x{:X})",
                port,
                ahci_dev.sector_count(),
                ahci_dev.capacity_bytes() / (1024 * 1024),
                abar
            );
        }
    }

    let storage_dev: Arc<dyn BlockDevice> = match blk_opt {
        Some((io_base, capacity_sectors)) => {
            serial_println!("[    0.000000] pci: found VirtIO Block controller (io 0x{:04X}, {} sectors)",
                io_base, capacity_sectors);
            match VirtioBlockDevice::new(io_base, capacity_sectors) {
                Ok(dev) => Arc::new(dev),
                Err(e) => {
                    serial_println!("[    0.000000] storage: failed to init VirtIO block: {}, using RAM disk", e);
                    Arc::new(RamBlockDevice::new(8192))
                }
            }
        }
        None => {
            serial_println!("[    0.000000] storage: no VirtIO block device; creating 4 MiB RAM block device");
            Arc::new(RamBlockDevice::new(8192))
        }
    };

    // 2. Inspect MBR on device; if unpartitioned or invalid, format with FAT32 volume
    let needs_format = match parse_mbr(&*storage_dev) {
        Ok(parts) => parts.is_empty() || parts[0].lba_start == 0,
        Err(_) => true,
    };

    let total_sectors = storage_dev.sector_count().min(65536) as u32;

    if needs_format {
        serial_println!("[    0.000000] storage: formatting block volume with MBR & FAT32 ({} sectors)...", total_sectors);
        if let Err(e) = Fat32Filesystem::format_volume(storage_dev.clone(), total_sectors) {
            serial_println!("[    0.000000] storage: format error: {}", e);
        } else {
            serial_println!("[    0.000000] storage: volume formatted successfully with /hola hierarchy");
        }
    }

    // 3. Mount partition 1 (starts at LBA 64)
    match Fat32Filesystem::mount(storage_dev.clone(), 64) {
        Ok(fat_fs) => {
            serial_println!("[    0.000000] fat32: volume mounted (cluster begin LBA {}, root cluster {})",
                fat_fs.cluster_begin_lba, fat_fs.root_cluster);
            vfs_mount_fat32(fat_fs);
            serial_println!("[    0.000000] vfs: rootfs (FAT32) mounted at / (/dev/vda1)");
            serial_println!("[    0.000000] vfs: ramfs mounted at /tmp");
            serial_println!("[    0.000000] vfs: devfs mounted at /dev");
        }
        Err(e) => {
            serial_println!("[    0.000000] storage: FAT32 mount failed: {}; falling back to ramfs", e);
        }
    }

    let (total, used, free) = vfs_disk_usage();
    serial_println!("[    0.000000] vfs: storage capacity: {} KiB total, {} KiB used, {} KiB free",
        total / 1024, used / 1024, free / 1024);
}
