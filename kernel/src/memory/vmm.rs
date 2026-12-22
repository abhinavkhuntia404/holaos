//! HOLA OS Virtual Memory Manager (VMM)
//! Implements x86-64 4-level paging (PML4, PDPT, PD, PT), virtual-to-physical translation,
//! page allocation/mapping, address space isolation, CR3 switching, and TLB invalidation.

#![allow(dead_code)]

use crate::memory::pmm::{PMM, PAGE_SIZE};

pub const PAGE_PRESENT: u64 = 1 << 0;
pub const PAGE_WRITABLE: u64 = 1 << 1;
pub const PAGE_USER: u64 = 1 << 2;
pub const PAGE_WRITE_THROUGH: u64 = 1 << 3;
pub const PAGE_NO_CACHE: u64 = 1 << 4;
pub const PAGE_ACCESSED: u64 = 1 << 5;
pub const PAGE_DIRTY: u64 = 1 << 6;
pub const PAGE_HUGE: u64 = 1 << 7;
pub const PAGE_GLOBAL: u64 = 1 << 8;
pub const PAGE_NO_EXECUTE: u64 = 1 << 63;

pub const ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;

/// Standard user-space memory boundaries
pub const USER_SPACE_START: u64 = 0x0000_0001_0000_0000; // 4 GiB mark (above identity map)
pub const USER_STACK_TOP: u64   = 0x0000_0001_8000_0000; // 6 GiB mark (top of default user stack)
pub const USER_SPACE_END: u64   = 0x0000_7FFF_FFFF_FFFF; // Upper limit of lower canonical half

#[inline]
pub unsafe fn read_cr3() -> u64 {
    let val: u64;
    core::arch::asm!("mov {}, cr3", out(reg) val, options(nomem, nostack, preserves_flags));
    val
}

#[inline]
pub unsafe fn write_cr3(val: u64) {
    core::arch::asm!("mov cr3, {}", in(reg) val, options(nostack, preserves_flags));
}

#[inline]
pub unsafe fn invlpg(vaddr: u64) {
    core::arch::asm!("invlpg [{}]", in(reg) vaddr, options(nostack, preserves_flags));
}

#[repr(C, align(4096))]
pub struct PageTable {
    pub entries: [u64; 512],
}

impl PageTable {
    pub fn zero(&mut self) {
        self.entries.fill(0);
    }
}

/// Represents an isolated 4-level x86-64 virtual address space
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressSpace {
    pub pml4_phys: u64,
}

impl AddressSpace {
    /// Create a new independent address space cloning kernel mappings
    pub fn new() -> Option<Self> {
        let mut pmm = PMM.lock();

        // 1. Allocate physical frame for the new PML4 root table
        let pml4_phys = pmm.allocate_frame()? as u64;
        let pml4 = unsafe { &mut *(pml4_phys as *mut PageTable) };
        pml4.zero();

        // 2. Allocate physical frame for PDPT 0 (maps lower canonical half)
        let pdpt0_phys = pmm.allocate_frame()? as u64;
        let pdpt0 = unsafe { &mut *(pdpt0_phys as *mut PageTable) };
        pdpt0.zero();

        // 3. Connect PDPT 0 to PML4[0] (User + Supervisor accessible)
        pml4.entries[0] = pdpt0_phys | PAGE_PRESENT | PAGE_WRITABLE | PAGE_USER;

        // 4. Copy kernel 4 GiB identity mappings from active boot PDPT (strictly Supervisor-only)
        let active_cr3 = unsafe { read_cr3() };
        let active_pml4 = unsafe { &*(active_cr3 as *const PageTable) };
        if (active_pml4.entries[0] & PAGE_PRESENT) != 0 {
            let active_pdpt0_phys = active_pml4.entries[0] & ADDR_MASK;
            let active_pdpt0 = unsafe { &*(active_pdpt0_phys as *const PageTable) };
            // Copy entries 0..4 (0..4 GiB) with PAGE_USER cleared to enforce kernel/user isolation
            for i in 0..4 {
                pdpt0.entries[i] = active_pdpt0.entries[i] & !PAGE_USER;
            }
        }

        // 5. Copy higher-half kernel entries (256..512) for kernel mappings
        for i in 256..512 {
            pml4.entries[i] = active_pml4.entries[i];
        }

        Some(Self { pml4_phys })
    }

    /// Return the kernel's default boot address space (current CR3)
    pub fn current() -> Self {
        let pml4_phys = unsafe { read_cr3() };
        Self { pml4_phys }
    }

    /// Switch CPU to this address space by loading CR3
    pub fn switch_to(&self) {
        unsafe {
            let current = read_cr3();
            if current != self.pml4_phys {
                write_cr3(self.pml4_phys);
            }
        }
    }

    /// Map a virtual page to a physical frame
    pub fn map_page(&self, vaddr: u64, paddr: u64, flags: u64) -> Result<(), &'static str> {
        map_page(self.pml4_phys, vaddr, paddr, flags)
    }

    /// Unmap a virtual page and return its previously mapped physical frame
    pub fn unmap_page(&self, vaddr: u64) -> Option<u64> {
        unmap_page(self.pml4_phys, vaddr)
    }

    /// Translate a virtual address to its corresponding physical address
    pub fn translate(&self, vaddr: u64) -> Option<u64> {
        translate_addr(self.pml4_phys, vaddr)
    }
}

/// Map a 4KB virtual page to a 4KB physical frame in the specified PML4 table
pub fn map_page(
    pml4_phys: u64,
    vaddr: u64,
    paddr: u64,
    flags: u64,
) -> Result<(), &'static str> {
    if (flags & PAGE_USER) != 0 && (vaddr < USER_SPACE_START || vaddr >= USER_SPACE_END) {
        return Err("vmm: refused PAGE_USER mapping outside user address space");
    }
    let pml4_idx = ((vaddr >> 39) & 0x1FF) as usize;
    let pdpt_idx = ((vaddr >> 30) & 0x1FF) as usize;
    let pd_idx   = ((vaddr >> 21) & 0x1FF) as usize;
    let pt_idx   = ((vaddr >> 12) & 0x1FF) as usize;

    let pml4 = unsafe { &mut *(pml4_phys as *mut PageTable) };

    // 1. PML4 -> PDPT
    let pdpt_phys = if (pml4.entries[pml4_idx] & PAGE_PRESENT) == 0 {
        let frame = PMM.lock().allocate_frame().ok_or("PMM: out of memory for PDPT")? as u64;
        let pdpt = unsafe { &mut *(frame as *mut PageTable) };
        pdpt.zero();
        pml4.entries[pml4_idx] = frame | PAGE_PRESENT | PAGE_WRITABLE | (flags & PAGE_USER);
        frame
    } else {
        if (flags & PAGE_USER) != 0 {
            pml4.entries[pml4_idx] |= PAGE_USER | PAGE_WRITABLE;
        }
        pml4.entries[pml4_idx] & ADDR_MASK
    };

    let pdpt = unsafe { &mut *(pdpt_phys as *mut PageTable) };

    // 2. PDPT -> PD
    let pd_phys = if (pdpt.entries[pdpt_idx] & PAGE_PRESENT) == 0 {
        let frame = PMM.lock().allocate_frame().ok_or("PMM: out of memory for PD")? as u64;
        let pd = unsafe { &mut *(frame as *mut PageTable) };
        pd.zero();
        pdpt.entries[pdpt_idx] = frame | PAGE_PRESENT | PAGE_WRITABLE | (flags & PAGE_USER);
        frame
    } else {
        if (flags & PAGE_USER) != 0 {
            pdpt.entries[pdpt_idx] |= PAGE_USER | PAGE_WRITABLE;
        }
        pdpt.entries[pdpt_idx] & ADDR_MASK
    };

    let pd = unsafe { &mut *(pd_phys as *mut PageTable) };

    // 3. PD -> PT
    let pt_phys = if (pd.entries[pd_idx] & PAGE_PRESENT) == 0 {
        let frame = PMM.lock().allocate_frame().ok_or("PMM: out of memory for PT")? as u64;
        let pt = unsafe { &mut *(frame as *mut PageTable) };
        pt.zero();
        pd.entries[pd_idx] = frame | PAGE_PRESENT | PAGE_WRITABLE | (flags & PAGE_USER);
        frame
    } else {
        if (flags & PAGE_USER) != 0 {
            pd.entries[pd_idx] |= PAGE_USER | PAGE_WRITABLE;
        }
        pd.entries[pd_idx] & ADDR_MASK
    };

    let pt = unsafe { &mut *(pt_phys as *mut PageTable) };

    // 4. Set PT entry
    pt.entries[pt_idx] = (paddr & ADDR_MASK) | (flags & !ADDR_MASK) | PAGE_PRESENT;

    // 5. Invalidate TLB for this virtual address
    unsafe {
        invlpg(vaddr);
    }

    Ok(())
}

/// Unmap a 4KB virtual page, returning its physical frame address if present
pub fn unmap_page(pml4_phys: u64, vaddr: u64) -> Option<u64> {
    let pml4_idx = ((vaddr >> 39) & 0x1FF) as usize;
    let pdpt_idx = ((vaddr >> 30) & 0x1FF) as usize;
    let pd_idx   = ((vaddr >> 21) & 0x1FF) as usize;
    let pt_idx   = ((vaddr >> 12) & 0x1FF) as usize;

    let pml4 = unsafe { &*(pml4_phys as *const PageTable) };
    if (pml4.entries[pml4_idx] & PAGE_PRESENT) == 0 { return None; }

    let pdpt_phys = pml4.entries[pml4_idx] & ADDR_MASK;
    let pdpt = unsafe { &*(pdpt_phys as *const PageTable) };
    if (pdpt.entries[pdpt_idx] & PAGE_PRESENT) == 0 { return None; }

    let pd_phys = pdpt.entries[pdpt_idx] & ADDR_MASK;
    let pd = unsafe { &*(pd_phys as *const PageTable) };
    if (pd.entries[pd_idx] & PAGE_PRESENT) == 0 { return None; }

    let pt_phys = pd.entries[pd_idx] & ADDR_MASK;
    let pt = unsafe { &mut *(pt_phys as *mut PageTable) };
    if (pt.entries[pt_idx] & PAGE_PRESENT) == 0 { return None; }

    let old_paddr = pt.entries[pt_idx] & ADDR_MASK;
    pt.entries[pt_idx] = 0;

    unsafe {
        invlpg(vaddr);
    }

    Some(old_paddr)
}

/// Translate a virtual address to physical address in a given PML4 table
pub fn translate_addr(pml4_phys: u64, vaddr: u64) -> Option<u64> {
    let pml4_idx = ((vaddr >> 39) & 0x1FF) as usize;
    let pdpt_idx = ((vaddr >> 30) & 0x1FF) as usize;
    let pd_idx   = ((vaddr >> 21) & 0x1FF) as usize;
    let pt_idx   = ((vaddr >> 12) & 0x1FF) as usize;
    let offset   = vaddr & 0xFFF;

    let pml4 = unsafe { &*(pml4_phys as *const PageTable) };
    if (pml4.entries[pml4_idx] & PAGE_PRESENT) == 0 { return None; }

    let pdpt_phys = pml4.entries[pml4_idx] & ADDR_MASK;
    let pdpt = unsafe { &*(pdpt_phys as *const PageTable) };
    if (pdpt.entries[pdpt_idx] & PAGE_PRESENT) == 0 { return None; }

    let pd_phys = pdpt.entries[pdpt_idx] & ADDR_MASK;
    let pd = unsafe { &*(pd_phys as *const PageTable) };
    if (pd.entries[pd_idx] & PAGE_PRESENT) == 0 { return None; }

    // Check for 2MB Huge Page at PD level
    if (pd.entries[pd_idx] & PAGE_HUGE) != 0 {
        let base = pd.entries[pd_idx] & 0x000F_FFFF_FFE0_0000;
        let huge_offset = vaddr & 0x001F_FFFF;
        return Some(base | huge_offset);
    }

    let pt_phys = pd.entries[pd_idx] & ADDR_MASK;
    let pt = unsafe { &*(pt_phys as *const PageTable) };
    if (pt.entries[pt_idx] & PAGE_PRESENT) == 0 { return None; }

    let page_base = pt.entries[pt_idx] & ADDR_MASK;
    Some(page_base | offset)
}

/// Verify Virtual Memory Manager operation with automated test
pub fn verify_vmm() -> bool {
    let space = match AddressSpace::new() {
        Some(s) => s,
        None => return false,
    };

    let test_frame = match PMM.lock().allocate_frame() {
        Some(f) => f as u64,
        None => return false,
    };

    let test_vaddr = USER_SPACE_START; // 4 GiB mark

    // Map test page with User + Writable permissions
    if space.map_page(test_vaddr, test_frame, PAGE_USER | PAGE_WRITABLE).is_err() {
        PMM.lock().free_frame(test_frame as usize);
        return false;
    }

    // Verify virtual-to-physical translation
    let translated = space.translate(test_vaddr);
    if translated != Some(test_frame) {
        PMM.lock().free_frame(test_frame as usize);
        return false;
    }

    // Unmap test page
    let unmapped = space.unmap_page(test_vaddr);
    if unmapped != Some(test_frame) {
        PMM.lock().free_frame(test_frame as usize);
        return false;
    }

    // Verify translation is now None
    if space.translate(test_vaddr).is_some() {
        PMM.lock().free_frame(test_frame as usize);
        return false;
    }

    PMM.lock().free_frame(test_frame as usize);
    true
}

