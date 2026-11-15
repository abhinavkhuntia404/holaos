extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    RegularFile,
    #[allow(dead_code)]
    Directory,
}

#[derive(Debug, Clone)]
pub struct FileNode {
    pub name: String,
    #[allow(dead_code)]
    pub file_type: FileType,
    pub content: Vec<u8>,
}

pub struct RamFs {
    entries: Vec<FileNode>,
}

impl RamFs {
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn init(&mut self) {
        // Pre-populate with essential OS documentation & telemetry files
        self.create_file("welcome.txt", b"Welcome to HOLA OS! An x86_64 bare-metal kernel in Rust.").ok();
        self.create_file("version.txt", b"HOLA OS v0.1.0-alpha (Target: x86_64-unknown-none)").ok();
        self.create_file("arch.txt", b"Kernel: Modular Monolithic | Languages: Rust, C, x86_64 ASM").ok();
    }

    pub fn create_file(&mut self, name: &str, data: &[u8]) -> Result<(), &'static str> {
        if self.entries.iter().any(|f| f.name == name) {
            // Overwrite existing file
            if let Some(entry) = self.entries.iter_mut().find(|f| f.name == name) {
                entry.content.clear();
                entry.content.extend_from_slice(data);
                return Ok(());
            }
        }

        let mut content = Vec::new();
        content.extend_from_slice(data);

        self.entries.push(FileNode {
            name: String::from(name),
            file_type: FileType::RegularFile,
            content,
        });

        Ok(())
    }

    pub fn read_file(&self, name: &str) -> Option<&[u8]> {
        self.entries.iter()
            .find(|f| f.name == name)
            .map(|f| f.content.as_slice())
    }

    pub fn list_files(&self) -> Vec<(String, usize)> {
        let mut list = Vec::new();
        for entry in &self.entries {
            list.push((entry.name.clone(), entry.content.len()));
        }
        list
    }
}

pub static GLOBAL_FS: Mutex<RamFs> = Mutex::new(RamFs::new());

pub fn init_fs() {
    GLOBAL_FS.lock().init();
    crate::serial_println!("[VFS] In-Memory Root Filesystem (RamFS) mounted with 3 initial nodes.");
}
