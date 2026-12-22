//! HOLA OS Virtual Filesystem (VFS) (FR-504)
//! Universal filesystem abstraction layer connecting FAT32 persistent storage,
//! in-memory RamFS, character devices, path canonicalization, and process file descriptors.

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;
use super::fat32::Fat32Filesystem;
use super::ramfs::RamFs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VfsNodeType {
    RegularFile,
    Directory,
    CharDevice,
    BlockDevice,
}

#[derive(Debug, Clone)]
pub struct VfsStat {
    pub name: String,
    pub node_type: VfsNodeType,
    pub size: usize,
    pub permissions: u16,
    pub cluster: u32,
}

#[derive(Debug, Clone)]
pub struct VfsDirEntry {
    pub name: String,
    pub node_type: VfsNodeType,
    pub size: usize,
    pub permissions: u16,
}

#[derive(Debug, Clone)]
pub struct FileDescriptor {
    pub path: String,
    pub cursor: usize,
    pub size: usize,
    pub is_readable: bool,
    pub is_writable: bool,
    pub data: Vec<u8>,
    pub is_dirty: bool,
}

#[derive(Debug, Clone)]
pub struct VfsMount {
    pub device: String,
    pub mount_point: String,
    pub fs_type: String,
    pub flags: String,
}

pub struct VfsManager {
    pub fat32: Option<Fat32Filesystem>,
    pub ramfs: RamFs,
    pub open_files: [Option<FileDescriptor>; 64],
    pub cwd: String,
}

impl VfsManager {
    pub const fn new() -> Self {
        const INIT_SLOT: Option<FileDescriptor> = None;
        Self {
            fat32: None,
            ramfs: RamFs::new(),
            open_files: [INIT_SLOT; 64],
            cwd: String::new(),
        }
    }

    pub fn init(&mut self) {
        self.ramfs.init();
        self.cwd = String::from("/");
    }

    pub fn mount_fat32(&mut self, fs: Fat32Filesystem) {
        self.fat32 = Some(fs);
    }

    /// Resolve relative paths, '.' and '..' components into a canonical absolute path
    pub fn canonicalize_path(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        let abs = if trimmed.starts_with('/') {
            String::from(trimmed)
        } else {
            if self.cwd == "/" {
                format!("/{}", trimmed)
            } else {
                format!("{}/{}", self.cwd, trimmed)
            }
        };

        let mut segments: Vec<&str> = Vec::new();
        for seg in abs.split('/') {
            if seg.is_empty() || seg == "." {
                continue;
            } else if seg == ".." {
                segments.pop();
            } else {
                segments.push(seg);
            }
        }

        if segments.is_empty() {
            return String::from("/");
        }

        let mut result = String::new();
        for seg in segments {
            result.push('/');
            result.push_str(seg);
        }
        result
    }

    /// Open a file in the VFS, allocating an unused descriptor slot
    pub fn open(&mut self, path: &str, write: bool, create: bool) -> Result<u32, &'static str> {
        let canon = self.canonicalize_path(path);

        // Find available descriptor index (0=stdin, 1=stdout, 2=stderr are reserved)
        let mut free_fd = None;
        for i in 3..64 {
            if self.open_files[i].is_none() {
                free_fd = Some(i);
                break;
            }
        }

        let fd = free_fd.ok_or("VFS: maximum open file limit reached (64)")?;

        let data = match self.read_all(&canon) {
            Ok(d) => d,
            Err(_) => {
                if create {
                    Vec::new()
                } else {
                    return Err("VFS: file not found");
                }
            }
        };

        let size = data.len();
        self.open_files[fd] = Some(FileDescriptor {
            path: canon,
            cursor: 0,
            size,
            is_readable: true,
            is_writable: write,
            data,
            is_dirty: false,
        });

        Ok(fd as u32)
    }

    /// Read bytes from open file descriptor into buffer
    pub fn read(&mut self, fd: u32, buf: &mut [u8]) -> Result<usize, &'static str> {
        let idx = fd as usize;
        if idx >= 64 {
            return Err("VFS: invalid file descriptor");
        }

        let handle = self.open_files[idx].as_mut().ok_or("VFS: file descriptor not open")?;
        if !handle.is_readable {
            return Err("VFS: file not open for reading");
        }

        if handle.cursor >= handle.data.len() {
            return Ok(0); // End of file
        }

        let available = handle.data.len() - handle.cursor;
        let to_read = available.min(buf.len());
        buf[..to_read].copy_from_slice(&handle.data[handle.cursor..handle.cursor + to_read]);
        handle.cursor += to_read;

        Ok(to_read)
    }

    /// Write bytes from buffer to open file descriptor
    pub fn write(&mut self, fd: u32, buf: &[u8]) -> Result<usize, &'static str> {
        let idx = fd as usize;
        if idx >= 64 {
            return Err("VFS: invalid file descriptor");
        }

        let handle = self.open_files[idx].as_mut().ok_or("VFS: file descriptor not open")?;
        if !handle.is_writable {
            return Err("VFS: file not open for writing");
        }

        let cur = handle.cursor;
        if cur + buf.len() > handle.data.len() {
            handle.data.resize(cur + buf.len(), 0);
        }

        handle.data[cur..cur + buf.len()].copy_from_slice(buf);
        handle.cursor += buf.len();
        handle.size = handle.data.len();
        handle.is_dirty = true;

        Ok(buf.len())
    }

    /// Set read/write position cursor for open file descriptor
    pub fn seek(&mut self, fd: u32, offset: usize) -> Result<usize, &'static str> {
        let idx = fd as usize;
        if idx >= 64 {
            return Err("VFS: invalid file descriptor");
        }

        let handle = self.open_files[idx].as_mut().ok_or("VFS: file descriptor not open")?;
        handle.cursor = offset.min(handle.data.len());
        Ok(handle.cursor)
    }

    /// Return current read/write position cursor
    pub fn tell(&self, fd: u32) -> Result<usize, &'static str> {
        let idx = fd as usize;
        if idx >= 64 {
            return Err("VFS: invalid file descriptor");
        }

        let handle = self.open_files[idx].as_ref().ok_or("VFS: file descriptor not open")?;
        Ok(handle.cursor)
    }

    /// Flush dirty descriptor data to underlying filesystem
    pub fn flush(&mut self, fd: u32) -> Result<(), &'static str> {
        let idx = fd as usize;
        if idx >= 64 {
            return Err("VFS: invalid file descriptor");
        }

        let (path, data, dirty) = {
            let handle = self.open_files[idx].as_ref().ok_or("VFS: file descriptor not open")?;
            (handle.path.clone(), handle.data.clone(), handle.is_dirty)
        };

        if dirty {
            self.write_all(&path, &data)?;
            if let Some(handle) = self.open_files[idx].as_mut() {
                handle.is_dirty = false;
            }
        }

        Ok(())
    }

    /// Close open file descriptor and flush any pending modifications
    pub fn close(&mut self, fd: u32) -> Result<(), &'static str> {
        let idx = fd as usize;
        if idx >= 64 {
            return Err("VFS: invalid file descriptor");
        }

        self.flush(fd)?;
        self.open_files[idx] = None;
        Ok(())
    }

    /// Read entire file contents by path
    pub fn read_all(&self, raw_path: &str) -> Result<Vec<u8>, &'static str> {
        let canon = self.canonicalize_path(raw_path);

        if canon.starts_with("/tmp") {
            let fname = canon.strip_prefix("/tmp").unwrap_or("").trim_start_matches('/');
            if let Some(data) = self.ramfs.read_file(fname) {
                let mut v = Vec::new();
                v.extend_from_slice(data);
                return Ok(v);
            }
            return Err("VFS: /tmp file not found");
        }

        if let Some(ref fat) = self.fat32 {
            return fat.read_file_at_path(&canon);
        }

        // Fallback to ramfs if FAT32 is unmounted
        let fname = canon.trim_start_matches('/');
        if let Some(data) = self.ramfs.read_file(fname) {
            let mut v = Vec::new();
            v.extend_from_slice(data);
            return Ok(v);
        }

        Err("VFS: file not found")
    }

    /// Write or overwrite entire file contents by path
    pub fn write_all(&mut self, raw_path: &str, data: &[u8]) -> Result<(), &'static str> {
        let canon = self.canonicalize_path(raw_path);

        if canon.starts_with("/tmp") {
            let fname = canon.strip_prefix("/tmp").unwrap_or("").trim_start_matches('/');
            return self.ramfs.create_file(fname, data);
        }

        if let Some(ref fat) = self.fat32 {
            return fat.write_file_at_path(&canon, data);
        }

        let fname = canon.trim_start_matches('/');
        self.ramfs.create_file(fname, data)
    }

    /// Enumerate all directory entries at path
    pub fn readdir(&self, raw_path: &str) -> Result<Vec<VfsDirEntry>, &'static str> {
        let canon = self.canonicalize_path(raw_path);
        let mut list = Vec::new();

        if canon.starts_with("/tmp") {
            let files = self.ramfs.list_files();
            for (name, size) in files {
                list.push(VfsDirEntry {
                    name,
                    node_type: VfsNodeType::RegularFile,
                    size,
                    permissions: 0o644,
                });
            }
            return Ok(list);
        }

        if let Some(ref fat) = self.fat32 {
            let fat_entries = fat.list_directory_at_path(&canon)?;
            for e in fat_entries {
                let (nt, perms) = if e.is_dir {
                    (VfsNodeType::Directory, 0o755)
                } else {
                    (VfsNodeType::RegularFile, 0o644)
                };
                list.push(VfsDirEntry {
                    name: e.name,
                    node_type: nt,
                    size: e.size,
                    permissions: perms,
                });
            }

            // In root directory, include synthetic mount point directories
            if canon == "/" {
                if !list.iter().any(|e| e.name.eq_ignore_ascii_case("tmp")) {
                    list.push(VfsDirEntry {
                        name: String::from("tmp"),
                        node_type: VfsNodeType::Directory,
                        size: 0,
                        permissions: 0o777,
                    });
                }
                if !list.iter().any(|e| e.name.eq_ignore_ascii_case("dev")) {
                    list.push(VfsDirEntry {
                        name: String::from("dev"),
                        node_type: VfsNodeType::Directory,
                        size: 0,
                        permissions: 0o755,
                    });
                }
            }

            return Ok(list);
        }

        // Fallback to ramfs
        let files = self.ramfs.list_files();
        for (name, size) in files {
            list.push(VfsDirEntry {
                name,
                node_type: VfsNodeType::RegularFile,
                size,
                permissions: 0o644,
            });
        }
        Ok(list)
    }

    /// Create directory at path
    pub fn mkdir(&mut self, raw_path: &str) -> Result<(), &'static str> {
        let canon = self.canonicalize_path(raw_path);
        if let Some(ref fat) = self.fat32 {
            return fat.create_dir_at_path(&canon);
        }
        Err("VFS: readonly filesystem or FAT32 not mounted")
    }

    /// Query file metadata (stat)
    pub fn stat(&self, raw_path: &str) -> Result<VfsStat, &'static str> {
        let canon = self.canonicalize_path(raw_path);

        if canon == "/" {
            return Ok(VfsStat {
                name: String::from("/"),
                node_type: VfsNodeType::Directory,
                size: 0,
                permissions: 0o755,
                cluster: 2,
            });
        }

        if canon == "/tmp" {
            return Ok(VfsStat {
                name: String::from("tmp"),
                node_type: VfsNodeType::Directory,
                size: 0,
                permissions: 0o777,
                cluster: 0,
            });
        }

        if let Some(ref fat) = self.fat32 {
            let entry = fat.find_entry_at_path(&canon)?;
            let (nt, perms) = if entry.is_dir {
                (VfsNodeType::Directory, 0o755)
            } else {
                (VfsNodeType::RegularFile, 0o644)
            };
            return Ok(VfsStat {
                name: entry.name,
                node_type: nt,
                size: entry.size,
                permissions: perms,
                cluster: entry.first_cluster,
            });
        }

        Err("VFS: entry not found")
    }

    /// Delete file or directory at path
    pub fn remove(&mut self, raw_path: &str) -> Result<(), &'static str> {
        let canon = self.canonicalize_path(raw_path);
        if let Some(ref fat) = self.fat32 {
            return fat.delete_entry_at_path(&canon);
        }
        Err("VFS: FAT32 not mounted")
    }

    /// Query disk storage capacity (total_bytes, used_bytes, free_bytes)
    pub fn disk_usage(&self) -> (u64, u64, u64) {
        if let Some(ref fat) = self.fat32 {
            fat.get_disk_usage()
        } else {
            (4 * 1024 * 1024, 64 * 1024, 3936 * 1024)
        }
    }

    /// Return list of currently mounted filesystems
    pub fn mount_table(&self) -> Vec<VfsMount> {
        let mut table = Vec::new();
        table.push(VfsMount {
            device: String::from("/dev/vda1"),
            mount_point: String::from("/"),
            fs_type: String::from("fat32"),
            flags: String::from("rw,relatime"),
        });
        table.push(VfsMount {
            device: String::from("ramfs"),
            mount_point: String::from("/tmp"),
            fs_type: String::from("ramfs"),
            flags: String::from("rw"),
        });
        table.push(VfsMount {
            device: String::from("devfs"),
            mount_point: String::from("/dev"),
            fs_type: String::from("devfs"),
            flags: String::from("ro"),
        });
        table
    }
}

pub static GLOBAL_VFS: Mutex<VfsManager> = Mutex::new(VfsManager::new());

pub fn vfs_init() {
    GLOBAL_VFS.lock().init();
}

pub fn vfs_mount_fat32(fs: Fat32Filesystem) {
    GLOBAL_VFS.lock().mount_fat32(fs);
}

pub fn vfs_open(path: &str, write: bool, create: bool) -> Result<u32, &'static str> {
    GLOBAL_VFS.lock().open(path, write, create)
}

pub fn vfs_read(fd: u32, buf: &mut [u8]) -> Result<usize, &'static str> {
    GLOBAL_VFS.lock().read(fd, buf)
}

pub fn vfs_write(fd: u32, buf: &[u8]) -> Result<usize, &'static str> {
    GLOBAL_VFS.lock().write(fd, buf)
}

pub fn vfs_seek(fd: u32, offset: usize) -> Result<usize, &'static str> {
    GLOBAL_VFS.lock().seek(fd, offset)
}

pub fn vfs_tell(fd: u32) -> Result<usize, &'static str> {
    GLOBAL_VFS.lock().tell(fd)
}

pub fn vfs_flush(fd: u32) -> Result<(), &'static str> {
    GLOBAL_VFS.lock().flush(fd)
}

pub fn vfs_close(fd: u32) -> Result<(), &'static str> {
    GLOBAL_VFS.lock().close(fd)
}

pub fn vfs_read_all(path: &str) -> Result<Vec<u8>, &'static str> {
    GLOBAL_VFS.lock().read_all(path)
}

pub fn vfs_write_all(path: &str, data: &[u8]) -> Result<(), &'static str> {
    GLOBAL_VFS.lock().write_all(path, data)
}

pub fn vfs_readdir(path: &str) -> Result<Vec<VfsDirEntry>, &'static str> {
    GLOBAL_VFS.lock().readdir(path)
}

pub fn vfs_mkdir(path: &str) -> Result<(), &'static str> {
    GLOBAL_VFS.lock().mkdir(path)
}

pub fn vfs_stat(path: &str) -> Result<VfsStat, &'static str> {
    GLOBAL_VFS.lock().stat(path)
}

pub fn vfs_remove(path: &str) -> Result<(), &'static str> {
    GLOBAL_VFS.lock().remove(path)
}

pub fn vfs_disk_usage() -> (u64, u64, u64) {
    GLOBAL_VFS.lock().disk_usage()
}

pub fn vfs_mount_list() -> Vec<VfsMount> {
    GLOBAL_VFS.lock().mount_table()
}

pub fn vfs_get_cwd() -> String {
    GLOBAL_VFS.lock().cwd.clone()
}

pub fn vfs_set_cwd(path: &str) -> Result<(), &'static str> {
    let mut vfs = GLOBAL_VFS.lock();
    let canon = vfs.canonicalize_path(path);
    let stat = vfs.stat(&canon)?;
    if stat.node_type != VfsNodeType::Directory {
        return Err("VFS: target path is not a directory");
    }
    vfs.cwd = canon;
    Ok(())
}

