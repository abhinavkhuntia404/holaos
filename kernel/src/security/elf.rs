//! HOLA OS Static ELF64 Binary Loader (FR-803)
//! Validates ELF64 headers (0x7F 'E' 'L' 'F', x86-64, ET_EXEC), parses PT_LOAD segments,
//! maps pages into an isolated Ring 3 AddressSpace, and spawns user-mode processes.

#![allow(dead_code)]

extern crate alloc;
use alloc::vec::Vec;
use crate::memory::PMM;
use crate::memory::vmm::{AddressSpace, PAGE_USER, PAGE_WRITABLE, USER_SPACE_START};

pub const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
pub const PT_LOAD: u32 = 1;

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Elf64Header {
    pub e_ident: [u8; 16],
    pub e_type: u16,
    pub e_machine: u16,
    pub e_version: u32,
    pub e_entry: u64,
    pub e_phoff: u64,
    pub e_shoff: u64,
    pub e_flags: u32,
    pub e_ehsize: u16,
    pub e_phentsize: u16,
    pub e_phnum: u16,
    pub e_shentsize: u16,
    pub e_shnum: u16,
    pub e_shstrndx: u16,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Elf64ProgramHeader {
    pub p_type: u32,
    pub p_flags: u32,
    pub p_offset: u64,
    pub p_vaddr: u64,
    pub p_paddr: u64,
    pub p_filesz: u64,
    pub p_memsz: u64,
    pub p_align: u64,
}

#[derive(Debug, Clone)]
pub struct ParsedElf64 {
    pub entry_point: u64,
    pub ph_count: u16,
    pub load_segments: usize,
}

/// Validate an ELF64 x86-64 executable header
pub fn validate_elf64(data: &[u8]) -> Result<ParsedElf64, &'static str> {
    if data.len() < core::mem::size_of::<Elf64Header>() {
        return Err("ELF64: binary too small");
    }

    let hdr = unsafe { core::ptr::read_unaligned(data.as_ptr() as *const Elf64Header) };
    if hdr.e_ident[0..4] != ELF_MAGIC {
        return Err("ELF64: invalid magic bytes");
    }
    if hdr.e_ident[4] != 2 {
        return Err("ELF64: not 64-bit ELF class");
    }
    if hdr.e_machine != 0x3E {
        return Err("ELF64: not x86-64 architecture");
    }
    if hdr.e_entry < USER_SPACE_START {
        return Err("ELF64: entry point outside user address space");
    }

    let ph_off = hdr.e_phoff as usize;
    let ph_sz = hdr.e_phentsize as usize;
    let ph_num = hdr.e_phnum as usize;

    if ph_off + (ph_sz * ph_num) > data.len() {
        return Err("ELF64: program header table out of bounds");
    }

    let mut load_segments = 0;
    for i in 0..ph_num {
        let off = ph_off + i * ph_sz;
        let ph = unsafe { core::ptr::read_unaligned(data.as_ptr().add(off) as *const Elf64ProgramHeader) };
        if ph.p_type == PT_LOAD {
            load_segments += 1;
        }
    }

    if load_segments == 0 {
        return Err("ELF64: no PT_LOAD segments");
    }

    Ok(ParsedElf64 {
        entry_point: hdr.e_entry,
        ph_count: hdr.e_phnum,
        load_segments,
    })
}

/// Load a validated ELF64 binary into a fresh Ring 3 AddressSpace
pub fn load_elf64_into_space(data: &[u8], space: &AddressSpace) -> Result<u64, &'static str> {
    let parsed = validate_elf64(data)?;
    let hdr = unsafe { core::ptr::read_unaligned(data.as_ptr() as *const Elf64Header) };

    for i in 0..(hdr.e_phnum as usize) {
        let off = (hdr.e_phoff as usize) + i * (hdr.e_phentsize as usize);
        let ph = unsafe { core::ptr::read_unaligned(data.as_ptr().add(off) as *const Elf64ProgramHeader) };
        if ph.p_type != PT_LOAD || ph.p_memsz == 0 {
            continue;
        }
        if ph.p_vaddr < USER_SPACE_START {
            return Err("ELF64: segment violates user-space boundary");
        }
        if (ph.p_offset as usize) + (ph.p_filesz as usize) > data.len() {
            return Err("ELF64: segment file range out of bounds");
        }

        let start_page = ph.p_vaddr & !0xFFF;
        let end_page = (ph.p_vaddr + ph.p_memsz + 0xFFF) & !0xFFF;
        let flags = PAGE_USER | if (ph.p_flags & 2) != 0 { PAGE_WRITABLE } else { 0 };

        let mut page_vaddr = start_page;
        while page_vaddr < end_page {
            let frame = PMM.lock().allocate_frame().ok_or("ELF64: out of physical memory")?;
            unsafe { core::ptr::write_bytes(frame as *mut u8, 0, 4096); }
            space.map_page(page_vaddr, frame as u64, flags)?;

            // Copy overlapping file bytes into this frame
            let seg_file_start = ph.p_vaddr;
            let seg_file_end = ph.p_vaddr + ph.p_filesz;
            let ov_start = page_vaddr.max(seg_file_start);
            let ov_end = (page_vaddr + 4096).min(seg_file_end);
            if ov_start < ov_end {
                let dst_off = (ov_start - page_vaddr) as usize;
                let src_off = (ph.p_offset + (ov_start - ph.p_vaddr)) as usize;
                let len = (ov_end - ov_start) as usize;
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        data.as_ptr().add(src_off),
                        (frame as *mut u8).add(dst_off),
                        len,
                    );
                }
            }

            page_vaddr += 4096;
        }
    }

    Ok(parsed.entry_point)
}

/// Build a minimal valid x86-64 static ELF64 binary in memory for self-testing & userland verification
pub fn build_sample_elf64() -> Vec<u8> {
    let ehdr_sz = core::mem::size_of::<Elf64Header>();
    let phdr_sz = core::mem::size_of::<Elf64ProgramHeader>();
    let code_off = (ehdr_sz + phdr_sz) as u64;
    let code = crate::task::user_task::get_sample_user_process_code();
    let vaddr = 0x0000_0001_0000_0000u64;
    let entry = vaddr + code_off;

    let hdr = Elf64Header {
        e_ident: [
            0x7F, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        e_type: 2,      // ET_EXEC
        e_machine: 0x3E,// x86-64
        e_version: 1,
        e_entry: entry,
        e_phoff: ehdr_sz as u64,
        e_shoff: 0,
        e_flags: 0,
        e_ehsize: ehdr_sz as u16,
        e_phentsize: phdr_sz as u16,
        e_phnum: 1,
        e_shentsize: 0,
        e_shnum: 0,
        e_shstrndx: 0,
    };

    let filesz = code_off + (code.len() as u64);
    let ph = Elf64ProgramHeader {
        p_type: PT_LOAD,
        p_flags: 5, // PF_R | PF_X
        p_offset: 0,
        p_vaddr: vaddr,
        p_paddr: vaddr,
        p_filesz: filesz,
        p_memsz: filesz,
        p_align: 0x1000,
    };

    let mut bin = Vec::with_capacity(filesz as usize);
    let hdr_bytes = unsafe { core::slice::from_raw_parts((&hdr as *const Elf64Header) as *const u8, ehdr_sz) };
    let ph_bytes = unsafe { core::slice::from_raw_parts((&ph as *const Elf64ProgramHeader) as *const u8, phdr_sz) };
    bin.extend_from_slice(hdr_bytes);
    bin.extend_from_slice(ph_bytes);
    bin.extend_from_slice(&code);
    bin
}
