//! HOLA OS FAT32 Filesystem Engine (FR-505)
//! Complete FAT32 implementation: BPB parsing, FAT table traversal, cluster allocation,
//! directory records, file reading/writing, and persistent directory formatting.

#![allow(dead_code)]

extern crate alloc;
use alloc::sync::Arc;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::format;
use super::block::{BlockDevice, SECTOR_SIZE};
use super::cache::BlockCache;

pub const ATTR_READ_ONLY: u8 = 0x01;
pub const ATTR_HIDDEN:    u8 = 0x02;
pub const ATTR_SYSTEM:    u8 = 0x04;
pub const ATTR_VOLUME_ID: u8 = 0x08;
pub const ATTR_DIRECTORY: u8 = 0x10;
pub const ATTR_ARCHIVE:   u8 = 0x20;
pub const ATTR_LFN:       u8 = 0x0F;

pub const FAT32_EOF: u32 = 0x0FFF_FFFF;

#[derive(Debug, Clone)]
pub struct Fat32Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: usize,
    pub first_cluster: u32,
}

pub struct Fat32Filesystem {
    device: Arc<dyn BlockDevice>,
    cache: BlockCache,
    pub lba_offset: u64,
    pub bytes_per_sector: u16,
    pub sectors_per_cluster: u8,
    pub reserved_sectors: u16,
    pub fat_count: u8,
    pub sectors_per_fat: u32,
    pub root_cluster: u32,
    pub total_sectors: u32,
    pub cluster_begin_lba: u64,
}

pub fn format_8_3_name(name: &str, is_dir: bool) -> [u8; 11] {
    let mut out = [b' '; 11];
    let trimmed = name.trim();
    if is_dir {
        for (i, b) in trimmed.bytes().take(11).enumerate() {
            out[i] = b.to_ascii_uppercase();
        }
    } else if let Some(dot_idx) = trimmed.rfind('.') {
        let base = &trimmed[..dot_idx];
        let ext = &trimmed[dot_idx + 1..];
        for (i, b) in base.bytes().take(8).enumerate() {
            out[i] = b.to_ascii_uppercase();
        }
        for (i, b) in ext.bytes().take(3).enumerate() {
            out[8 + i] = b.to_ascii_uppercase();
        }
    } else {
        for (i, b) in trimmed.bytes().take(8).enumerate() {
            out[i] = b.to_ascii_uppercase();
        }
    }
    out
}

impl Fat32Filesystem {
    /// Mount an existing FAT32 filesystem from the given block device and LBA partition offset
    pub fn mount(device: Arc<dyn BlockDevice>, lba_offset: u64) -> Result<Self, &'static str> {
        let mut bpb = [0u8; SECTOR_SIZE];
        device.read_sector(lba_offset, &mut bpb)?;

        if bpb[510] != 0x55 || bpb[511] != 0xAA {
            return Err("FAT32: invalid boot signature (expected 0x55AA)");
        }

        let bytes_per_sector = u16::from_le_bytes([bpb[11], bpb[12]]);
        if bytes_per_sector != 512 {
            return Err("FAT32: unsupported sector size (only 512 supported)");
        }

        let sectors_per_cluster = bpb[13];
        if sectors_per_cluster == 0 {
            return Err("FAT32: invalid sectors per cluster");
        }

        let reserved_sectors = u16::from_le_bytes([bpb[14], bpb[15]]);
        let fat_count = bpb[16];
        let total_sectors = u32::from_le_bytes([bpb[32], bpb[33], bpb[34], bpb[35]]);
        let sectors_per_fat = u32::from_le_bytes([bpb[36], bpb[37], bpb[38], bpb[39]]);
        let root_cluster = u32::from_le_bytes([bpb[44], bpb[45], bpb[46], bpb[47]]);

        let cluster_begin_lba = lba_offset + (reserved_sectors as u64) + ((fat_count as u64) * (sectors_per_fat as u64));

        Ok(Self {
            device,
            cache: BlockCache::new(),
            lba_offset,
            bytes_per_sector,
            sectors_per_cluster,
            reserved_sectors,
            fat_count,
            sectors_per_fat,
            root_cluster,
            total_sectors,
            cluster_begin_lba,
        })
    }

    /// Convert a FAT cluster number (>= 2) to physical LBA sector address
    pub fn cluster_to_lba(&self, cluster: u32) -> u64 {
        if cluster < 2 {
            return self.cluster_begin_lba;
        }
        self.cluster_begin_lba + (((cluster - 2) as u64) * (self.sectors_per_cluster as u64))
    }

    /// Read next cluster in chain from the File Allocation Table (FAT)
    pub fn next_cluster(&self, cluster: u32) -> Result<u32, &'static str> {
        let fat_offset = (cluster as u64) * 4;
        let fat_sector = self.lba_offset + (self.reserved_sectors as u64) + (fat_offset / 512);
        let entry_offset = (fat_offset % 512) as usize;

        let mut buf = [0u8; SECTOR_SIZE];
        self.cache.read_sector(&*self.device, fat_sector, &mut buf)?;

        let val = u32::from_le_bytes([
            buf[entry_offset],
            buf[entry_offset + 1],
            buf[entry_offset + 2],
            buf[entry_offset + 3],
        ]) & 0x0FFF_FFFF;

        Ok(val)
    }

    /// Write FAT table entry for a cluster
    pub fn write_fat_entry(&self, cluster: u32, next_val: u32) -> Result<(), &'static str> {
        let fat_offset = (cluster as u64) * 4;
        let fat_sector = self.lba_offset + (self.reserved_sectors as u64) + (fat_offset / 512);
        let entry_offset = (fat_offset % 512) as usize;

        let mut buf = [0u8; SECTOR_SIZE];
        self.cache.read_sector(&*self.device, fat_sector, &mut buf)?;

        let bytes = (next_val & 0x0FFF_FFFF).to_le_bytes();
        buf[entry_offset..entry_offset + 4].copy_from_slice(&bytes);
        self.cache.write_sector(&*self.device, fat_sector, &buf)?;

        // Duplicate write to FAT2 if present
        if self.fat_count > 1 {
            let fat2_sector = fat_sector + (self.sectors_per_fat as u64);
            self.cache.write_sector(&*self.device, fat2_sector, &buf)?;
        }

        Ok(())
    }

    /// Allocate a fresh, unallocated cluster in the FAT table
    pub fn allocate_cluster(&self) -> Result<u32, &'static str> {
        let total_clusters = (self.total_sectors - (self.cluster_begin_lba - self.lba_offset) as u32) / (self.sectors_per_cluster as u32);
        for cluster in 2..total_clusters.min(4096) {
            if self.next_cluster(cluster)? == 0 {
                self.write_fat_entry(cluster, FAT32_EOF)?;
                // Zero out the newly allocated cluster's sectors
                let lba = self.cluster_to_lba(cluster);
                let zeros = [0u8; SECTOR_SIZE];
                for s in 0..(self.sectors_per_cluster as u64) {
                    self.cache.write_sector(&*self.device, lba + s, &zeros)?;
                }
                return Ok(cluster);
            }
        }
        Err("FAT32: disk volume full (no free clusters)")
    }

    /// Enumerate all directory records within a given directory cluster
    pub fn read_directory_entries(&self, start_cluster: u32) -> Result<Vec<Fat32Entry>, &'static str> {
        let mut entries = Vec::new();
        let mut curr_cluster = start_cluster;

        while curr_cluster >= 2 && curr_cluster < 0x0FFF_FFF8 {
            let lba = self.cluster_to_lba(curr_cluster);
            let mut sec_buf = [0u8; SECTOR_SIZE];

            for s in 0..(self.sectors_per_cluster as u64) {
                self.cache.read_sector(&*self.device, lba + s, &mut sec_buf)?;

                for d in 0..16 {
                    let off = d * 32;
                    let first_byte = sec_buf[off];
                    if first_byte == 0x00 {
                        return Ok(entries);
                    }
                    if first_byte == 0xE5 {
                        continue;
                    }

                    let attr = sec_buf[off + 11];
                    if attr == ATTR_LFN || (attr & ATTR_VOLUME_ID) != 0 {
                        continue;
                    }

                    let is_dir = (attr & ATTR_DIRECTORY) != 0;
                    let full_name = if is_dir {
                        let raw_11 = &sec_buf[off..off + 11];
                        String::from(core::str::from_utf8(raw_11).unwrap_or("").trim_end())
                    } else {
                        let name_raw = &sec_buf[off..off + 8];
                        let ext_raw = &sec_buf[off + 8..off + 11];
                        let name_str = core::str::from_utf8(name_raw).unwrap_or("").trim_end();
                        let ext_str = core::str::from_utf8(ext_raw).unwrap_or("").trim_end();

                        if ext_str.is_empty() {
                            String::from(name_str)
                        } else {
                            format!("{}.{}", name_str, ext_str)
                        }
                    };

                    let clus_high = u16::from_le_bytes([sec_buf[off + 20], sec_buf[off + 21]]) as u32;
                    let clus_low = u16::from_le_bytes([sec_buf[off + 26], sec_buf[off + 27]]) as u32;
                    let first_cluster = (clus_high << 16) | clus_low;
                    let size = u32::from_le_bytes([
                        sec_buf[off + 28], sec_buf[off + 29], sec_buf[off + 30], sec_buf[off + 31],
                    ]) as usize;

                    if full_name != "." && full_name != ".." {
                        entries.push(Fat32Entry {
                            name: full_name,
                            is_dir,
                            size,
                            first_cluster,
                        });
                    }
                }
            }

            curr_cluster = self.next_cluster(curr_cluster)?;
        }

        Ok(entries)
    }

    /// Read file content from a file's cluster chain
    pub fn read_file_data(&self, first_cluster: u32, size: usize) -> Result<Vec<u8>, &'static str> {
        let mut data = Vec::with_capacity(size);
        let mut curr_cluster = first_cluster;
        let mut bytes_left = size;

        while curr_cluster >= 2 && curr_cluster < 0x0FFF_FFF8 && bytes_left > 0 {
            let lba = self.cluster_to_lba(curr_cluster);
            let mut sec_buf = [0u8; SECTOR_SIZE];

            for s in 0..(self.sectors_per_cluster as u64) {
                if bytes_left == 0 {
                    break;
                }
                self.cache.read_sector(&*self.device, lba + s, &mut sec_buf)?;
                let to_copy = bytes_left.min(SECTOR_SIZE);
                data.extend_from_slice(&sec_buf[..to_copy]);
                bytes_left -= to_copy;
            }

            curr_cluster = self.next_cluster(curr_cluster)?;
        }

        Ok(data)
    }

    /// Add a directory entry record into a directory cluster
    pub fn add_directory_entry(
        &self,
        dir_cluster: u32,
        name_8_3: &[u8; 11],
        attr: u8,
        first_cluster: u32,
        size: u32,
    ) -> Result<(), &'static str> {
        let mut curr_cluster = dir_cluster;

        while curr_cluster >= 2 && curr_cluster < 0x0FFF_FFF8 {
            let lba = self.cluster_to_lba(curr_cluster);
            let mut sec_buf = [0u8; SECTOR_SIZE];

            for s in 0..(self.sectors_per_cluster as u64) {
                self.cache.read_sector(&*self.device, lba + s, &mut sec_buf)?;

                for d in 0..16 {
                    let off = d * 32;
                    if sec_buf[off] == 0x00 || sec_buf[off] == 0xE5 {
                        sec_buf[off..off + 11].copy_from_slice(name_8_3);
                        sec_buf[off + 11] = attr;
                        sec_buf[off + 12..off + 20].fill(0);

                        let ch_bytes = ((first_cluster >> 16) as u16).to_le_bytes();
                        sec_buf[off + 20..off + 22].copy_from_slice(&ch_bytes);

                        let cl_bytes = (first_cluster as u16).to_le_bytes();
                        sec_buf[off + 26..off + 28].copy_from_slice(&cl_bytes);

                        let sz_bytes = size.to_le_bytes();
                        sec_buf[off + 28..off + 32].copy_from_slice(&sz_bytes);

                        self.cache.write_sector(&*self.device, lba + s, &sec_buf)?;
                        return Ok(());
                    }
                }
            }

            let next = self.next_cluster(curr_cluster)?;
            if next >= 0x0FFF_FFF8 {
                let new_cluster = self.allocate_cluster()?;
                self.write_fat_entry(curr_cluster, new_cluster)?;
                curr_cluster = new_cluster;
            } else {
                curr_cluster = next;
            }
        }

        Err("FAT32: directory full")
    }

    /// Update an existing directory entry record with a new cluster and size
    pub fn update_directory_entry(
        &self,
        dir_cluster: u32,
        name: &str,
        new_first_cluster: u32,
        new_size: u32,
    ) -> Result<bool, &'static str> {
        let mut curr_cluster = dir_cluster;

        while curr_cluster >= 2 && curr_cluster < 0x0FFF_FFF8 {
            let lba = self.cluster_to_lba(curr_cluster);
            let mut sec_buf = [0u8; SECTOR_SIZE];

            for s in 0..(self.sectors_per_cluster as u64) {
                self.cache.read_sector(&*self.device, lba + s, &mut sec_buf)?;

                for d in 0..16 {
                    let off = d * 32;
                    let first_byte = sec_buf[off];
                    if first_byte == 0x00 {
                        return Ok(false);
                    }
                    if first_byte == 0xE5 {
                        continue;
                    }

                    let attr = sec_buf[off + 11];
                    if attr == ATTR_LFN || (attr & ATTR_VOLUME_ID) != 0 {
                        continue;
                    }

                    let is_dir = (attr & ATTR_DIRECTORY) != 0;
                    let entry_name = if is_dir {
                        let raw_11 = &sec_buf[off..off + 11];
                        String::from(core::str::from_utf8(raw_11).unwrap_or("").trim_end())
                    } else {
                        let name_raw = &sec_buf[off..off + 8];
                        let ext_raw = &sec_buf[off + 8..off + 11];
                        let name_str = core::str::from_utf8(name_raw).unwrap_or("").trim_end();
                        let ext_str = core::str::from_utf8(ext_raw).unwrap_or("").trim_end();
                        if ext_str.is_empty() {
                            String::from(name_str)
                        } else {
                            format!("{}.{}", name_str, ext_str)
                        }
                    };

                    if entry_name.eq_ignore_ascii_case(name) {
                        let ch_bytes = ((new_first_cluster >> 16) as u16).to_le_bytes();
                        sec_buf[off + 20..off + 22].copy_from_slice(&ch_bytes);

                        let cl_bytes = (new_first_cluster as u16).to_le_bytes();
                        sec_buf[off + 26..off + 28].copy_from_slice(&cl_bytes);

                        let sz_bytes = new_size.to_le_bytes();
                        sec_buf[off + 28..off + 32].copy_from_slice(&sz_bytes);

                        self.cache.write_sector(&*self.device, lba + s, &sec_buf)?;
                        return Ok(true);
                    }
                }
            }

            curr_cluster = self.next_cluster(curr_cluster)?;
        }

        Ok(false)
    }

    /// Write file data starting at a new cluster chain
    pub fn write_file_clusters(&self, data: &[u8]) -> Result<u32, &'static str> {
        if data.is_empty() {
            return Ok(0);
        }

        let cluster_bytes = (self.sectors_per_cluster as usize) * SECTOR_SIZE;
        let num_clusters = (data.len() + cluster_bytes - 1) / cluster_bytes;

        let first_cluster = self.allocate_cluster()?;
        let mut curr_cluster = first_cluster;

        for c_idx in 0..num_clusters {
            let start = c_idx * cluster_bytes;
            let end = (start + cluster_bytes).min(data.len());
            let chunk = &data[start..end];

            let lba = self.cluster_to_lba(curr_cluster);
            let mut sec_buf = [0u8; SECTOR_SIZE];

            for s in 0..(self.sectors_per_cluster as usize) {
                let s_start = s * SECTOR_SIZE;
                if s_start < chunk.len() {
                    let s_end = (s_start + SECTOR_SIZE).min(chunk.len());
                    sec_buf.fill(0);
                    sec_buf[..(s_end - s_start)].copy_from_slice(&chunk[s_start..s_end]);
                    self.cache.write_sector(&*self.device, lba + (s as u64), &sec_buf)?;
                }
            }

            if c_idx + 1 < num_clusters {
                let next_cluster = self.allocate_cluster()?;
                self.write_fat_entry(curr_cluster, next_cluster)?;
                curr_cluster = next_cluster;
            } else {
                self.write_fat_entry(curr_cluster, FAT32_EOF)?;
            }
        }

        Ok(first_cluster)
    }

    /// Locate an entry by absolute or relative path
    pub fn find_entry_at_path(&self, path: &str) -> Result<Fat32Entry, &'static str> {
        let clean_path = path.trim();
        if clean_path.is_empty() || clean_path == "/" {
            return Ok(Fat32Entry {
                name: String::from("/"),
                is_dir: true,
                size: 0,
                first_cluster: self.root_cluster,
            });
        }

        let parts: Vec<&str> = clean_path.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return Ok(Fat32Entry {
                name: String::from("/"),
                is_dir: true,
                size: 0,
                first_cluster: self.root_cluster,
            });
        }

        let mut curr_cluster = self.root_cluster;

        for (idx, part) in parts.iter().enumerate() {
            let entries = self.read_directory_entries(curr_cluster)?;
            let matched = entries.into_iter().find(|e| e.name.eq_ignore_ascii_case(part));

            match matched {
                Some(entry) => {
                    let is_last = idx == parts.len() - 1;
                    if is_last {
                        return Ok(entry);
                    } else {
                        if !entry.is_dir {
                            return Err("FAT32: intermediate path component is not a directory");
                        }
                        curr_cluster = entry.first_cluster;
                    }
                }
                None => return Err("FAT32: entry not found"),
            }
        }

        Err("FAT32: path resolution failed")
    }

    /// List directory contents at a specific path
    pub fn list_directory_at_path(&self, path: &str) -> Result<Vec<Fat32Entry>, &'static str> {
        let entry = self.find_entry_at_path(path)?;
        if !entry.is_dir {
            return Err("FAT32: path is not a directory");
        }
        self.read_directory_entries(entry.first_cluster)
    }

    /// Read full file contents at a specific path
    pub fn read_file_at_path(&self, path: &str) -> Result<Vec<u8>, &'static str> {
        let entry = self.find_entry_at_path(path)?;
        if entry.is_dir {
            return Err("FAT32: cannot read directory as file");
        }
        self.read_file_data(entry.first_cluster, entry.size)
    }

    /// Write or overwrite a file at a specific path
    pub fn write_file_at_path(&self, path: &str, data: &[u8]) -> Result<(), &'static str> {
        let clean = path.trim();
        let (parent_path, filename) = match clean.rfind('/') {
            Some(idx) => {
                let (p, f) = clean.split_at(idx);
                let parent = if p.is_empty() { "/" } else { p };
                let file = &f[1..];
                (parent, file)
            }
            None => ("/", clean),
        };

        if filename.is_empty() {
            return Err("FAT32: filename cannot be empty");
        }

        let parent_entry = self.find_entry_at_path(parent_path)?;
        if !parent_entry.is_dir {
            return Err("FAT32: parent path is not a directory");
        }

        let dir_cluster = parent_entry.first_cluster;
        let entries = self.read_directory_entries(dir_cluster)?;
        let first_cluster = self.write_file_clusters(data)?;

        if entries.iter().any(|e| e.name.eq_ignore_ascii_case(filename)) {
            self.update_directory_entry(dir_cluster, filename, first_cluster, data.len() as u32)?;
        } else {
            let name_8_3 = format_8_3_name(filename, false);
            self.add_directory_entry(dir_cluster, &name_8_3, ATTR_ARCHIVE, first_cluster, data.len() as u32)?;
        }

        self.cache.flush(&*self.device)?;
        Ok(())
    }

    /// Create a new directory at a specific path
    pub fn create_dir_at_path(&self, path: &str) -> Result<(), &'static str> {
        let clean = path.trim();
        let (parent_path, dirname) = match clean.rfind('/') {
            Some(idx) => {
                let (p, d) = clean.split_at(idx);
                let parent = if p.is_empty() { "/" } else { p };
                let dir = &d[1..];
                (parent, dir)
            }
            None => ("/", clean),
        };

        if dirname.is_empty() {
            return Err("FAT32: directory name cannot be empty");
        }

        let parent_entry = self.find_entry_at_path(parent_path)?;
        if !parent_entry.is_dir {
            return Err("FAT32: parent path is not a directory");
        }

        let dir_cluster = parent_entry.first_cluster;
        let entries = self.read_directory_entries(dir_cluster)?;
        if entries.iter().any(|e| e.name.eq_ignore_ascii_case(dirname)) {
            return Err("FAT32: directory already exists");
        }

        let new_cluster = self.allocate_cluster()?;

        let mut dot_name = [b' '; 11];
        dot_name[0] = b'.';
        self.add_directory_entry(new_cluster, &dot_name, ATTR_DIRECTORY, new_cluster, 0)?;

        let mut dotdot_name = [b' '; 11];
        dotdot_name[0] = b'.';
        dotdot_name[1] = b'.';
        let parent_clus_num = if dir_cluster == self.root_cluster { 0 } else { dir_cluster };
        self.add_directory_entry(new_cluster, &dotdot_name, ATTR_DIRECTORY, parent_clus_num, 0)?;

        let name_8_3 = format_8_3_name(dirname, true);
        self.add_directory_entry(dir_cluster, &name_8_3, ATTR_DIRECTORY, new_cluster, 0)?;

        self.cache.flush(&*self.device)?;
        Ok(())
    }

    /// Delete an entry at a specific path
    pub fn delete_entry_at_path(&self, path: &str) -> Result<(), &'static str> {
        let clean = path.trim();
        let (parent_path, name) = match clean.rfind('/') {
            Some(idx) => {
                let (p, n) = clean.split_at(idx);
                let parent = if p.is_empty() { "/" } else { p };
                let item = &n[1..];
                (parent, item)
            }
            None => ("/", clean),
        };

        let parent_entry = self.find_entry_at_path(parent_path)?;
        let dir_cluster = parent_entry.first_cluster;
        let mut curr_cluster = dir_cluster;

        while curr_cluster >= 2 && curr_cluster < 0x0FFF_FFF8 {
            let lba = self.cluster_to_lba(curr_cluster);
            let mut sec_buf = [0u8; SECTOR_SIZE];

            for s in 0..(self.sectors_per_cluster as u64) {
                self.cache.read_sector(&*self.device, lba + s, &mut sec_buf)?;

                for d in 0..16 {
                    let off = d * 32;
                    let first_byte = sec_buf[off];
                    if first_byte == 0x00 {
                        return Err("FAT32: entry not found to delete");
                    }
                    if first_byte == 0xE5 {
                        continue;
                    }

                    let attr = sec_buf[off + 11];
                    let is_dir = (attr & ATTR_DIRECTORY) != 0;
                    let entry_name = if is_dir {
                        let raw_11 = &sec_buf[off..off + 11];
                        String::from(core::str::from_utf8(raw_11).unwrap_or("").trim_end())
                    } else {
                        let name_raw = &sec_buf[off..off + 8];
                        let ext_raw = &sec_buf[off + 8..off + 11];
                        let name_str = core::str::from_utf8(name_raw).unwrap_or("").trim_end();
                        let ext_str = core::str::from_utf8(ext_raw).unwrap_or("").trim_end();
                        if ext_str.is_empty() {
                            String::from(name_str)
                        } else {
                            format!("{}.{}", name_str, ext_str)
                        }
                    };

                    if entry_name.eq_ignore_ascii_case(name) {
                        sec_buf[off] = 0xE5;
                        self.cache.write_sector(&*self.device, lba + s, &sec_buf)?;
                        self.cache.flush(&*self.device)?;
                        return Ok(());
                    }
                }
            }

            curr_cluster = self.next_cluster(curr_cluster)?;
        }

        Err("FAT32: entry not found to delete")
    }

    /// Calculate total bytes, used bytes, and free bytes
    pub fn get_disk_usage(&self) -> (u64, u64, u64) {
        let total_bytes = (self.total_sectors as u64) * 512;
        let data_sectors = self.total_sectors.saturating_sub((self.cluster_begin_lba - self.lba_offset) as u32);
        let total_clusters = data_sectors / (self.sectors_per_cluster as u32);

        let mut free_clusters = 0u64;
        for c in 2..total_clusters.min(4096) {
            if let Ok(next) = self.next_cluster(c) {
                if next == 0 {
                    free_clusters += 1;
                }
            }
        }

        let cluster_bytes = (self.sectors_per_cluster as u64) * 512;
        let free_bytes = free_clusters * cluster_bytes;
        let used_bytes = total_bytes.saturating_sub(free_bytes);

        (total_bytes, used_bytes, free_bytes)
    }

    /// Format a block device with MBR and pre-populate the complete HOLA OS persistent directory hierarchy
    pub fn format_volume(device: Arc<dyn BlockDevice>, total_sectors: u32) -> Result<(), &'static str> {
        let lba_start = 64u32;
        let part_sectors = total_sectors.saturating_sub(lba_start);

        super::partition::write_mbr_fat32(&*device, lba_start, part_sectors)?;

        let mut bpb = [0u8; SECTOR_SIZE];
        bpb[0] = 0xEB; bpb[1] = 0x58; bpb[2] = 0x90;
        bpb[3..11].copy_from_slice(b"HOLA_OS ");
        bpb[11..13].copy_from_slice(&512u16.to_le_bytes());
        bpb[13] = 1;
        bpb[14..16].copy_from_slice(&32u16.to_le_bytes());
        bpb[16] = 2;
        bpb[17..19].copy_from_slice(&0u16.to_le_bytes());
        bpb[21] = 0xF8;
        bpb[32..36].copy_from_slice(&part_sectors.to_le_bytes());

        let sectors_per_fat = 64u32;
        bpb[36..40].copy_from_slice(&sectors_per_fat.to_le_bytes());
        bpb[44..48].copy_from_slice(&2u32.to_le_bytes());
        bpb[71..82].copy_from_slice(b"HOLA DISK  ");
        bpb[82..90].copy_from_slice(b"FAT32   ");
        bpb[510] = 0x55; bpb[511] = 0xAA;
        device.write_sector(lba_start as u64, &bpb)?;

        let zeros = [0u8; SECTOR_SIZE];
        let fat1_start = (lba_start + 32) as u64;
        let fat2_start = fat1_start + (sectors_per_fat as u64);

        for s in 0..(sectors_per_fat as u64) {
            device.write_sector(fat1_start + s, &zeros)?;
            device.write_sector(fat2_start + s, &zeros)?;
        }

        let mut fat_sec0 = [0u8; SECTOR_SIZE];
        fat_sec0[0..4].copy_from_slice(&0x0FFF_FFF8u32.to_le_bytes());
        fat_sec0[4..8].copy_from_slice(&0x0FFF_FFFFu32.to_le_bytes());
        fat_sec0[8..12].copy_from_slice(&0x0FFF_FFFFu32.to_le_bytes());

        device.write_sector(fat1_start, &fat_sec0)?;
        device.write_sector(fat2_start, &fat_sec0)?;

        let cluster2_lba = fat2_start + (sectors_per_fat as u64);
        device.write_sector(cluster2_lba, &zeros)?;

        let fs = Self::mount(device.clone(), lba_start as u64)?;

        let hola_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(2, b"HOLA       ", ATTR_DIRECTORY, hola_clus, 0)?;

        let apps_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(2, b"APPS       ", ATTR_DIRECTORY, apps_clus, 0)?;

        let cfg_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(2, b"CONFIG     ", ATTR_DIRECTORY, cfg_clus, 0)?;

        let logs_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(2, b"LOGS       ", ATTR_DIRECTORY, logs_clus, 0)?;

        let cache_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(2, b"CACHE      ", ATTR_DIRECTORY, cache_clus, 0)?;

        let boot_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(hola_clus, b"BOOT       ", ATTR_DIRECTORY, boot_clus, 0)?;

        let sys_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(hola_clus, b"SYSTEM     ", ATTR_DIRECTORY, sys_clus, 0)?;

        let usr_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(hola_clus, b"USERS      ", ATTR_DIRECTORY, usr_clus, 0)?;

        let k_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(sys_clus, b"KERNEL     ", ATTR_DIRECTORY, k_clus, 0)?;

        let d_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(sys_clus, b"DRIVERS    ", ATTR_DIRECTORY, d_clus, 0)?;

        let l_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(sys_clus, b"LIBS       ", ATTR_DIRECTORY, l_clus, 0)?;

        let def_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(usr_clus, b"DEFAULT    ", ATTR_DIRECTORY, def_clus, 0)?;

        let desk_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(def_clus, b"DESKTOP    ", ATTR_DIRECTORY, desk_clus, 0)?;

        let doc_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(def_clus, b"DOCUMENTS  ", ATTR_DIRECTORY, doc_clus, 0)?;

        let dl_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(def_clus, b"DOWNLOADS  ", ATTR_DIRECTORY, dl_clus, 0)?;

        let pic_clus = fs.allocate_cluster()?;
        fs.add_directory_entry(def_clus, b"PICTURES   ", ATTR_DIRECTORY, pic_clus, 0)?;

        let welcome_data = b"Welcome to HOLA OS! An independent bare-metal x86-64 operating system.\nPersistent Storage Engine 1.0 (FAT32 + VFS).\n";
        let w_clus = fs.write_file_clusters(welcome_data)?;
        fs.add_directory_entry(2, b"WELCOME TXT", ATTR_ARCHIVE, w_clus, welcome_data.len() as u32)?;

        let cfg_data = b"[hola]\ntheme = dark\nresolution = 1024x768x32\ncompositor = double_buffered\n";
        let c_clus = fs.write_file_clusters(cfg_data)?;
        fs.add_directory_entry(2, b"SYSTEM  CFG", ATTR_ARCHIVE, c_clus, cfg_data.len() as u32)?;

        let notes_data = b"HOLA OS Phase 5 Persistent Storage: All directories and files verified on FAT32.\n";
        let n_clus = fs.write_file_clusters(notes_data)?;
        fs.add_directory_entry(doc_clus, b"NOTES   TXT", ATTR_ARCHIVE, n_clus, notes_data.len() as u32)?;

        fs.cache.flush(&*device)?;
        Ok(())
    }
}
