//! HOLA OS Process Management
//! Process Control Block (PCB), execution rings (Ring 0 / Ring 3),
//! address space bindings, per-process kernel stacks, and CPU context saving.

#![allow(dead_code)]

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use crate::arch::x86_64::idt::CpuContext;
use crate::arch::x86_64::gdt::{KERNEL_CS, KERNEL_DS, USER_CS, USER_DS};
use crate::memory::vmm::{AddressSpace, USER_SPACE_START, USER_STACK_TOP, PAGE_USER, PAGE_WRITABLE};
use crate::memory::pmm::{PMM, PAGE_SIZE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    Created,
    Ready,
    Running,
    Blocked(u64), // blocked until tick
    Terminated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionRing {
    Ring0Kernel,
    Ring3User,
}

pub struct Process {
    pub pid: u64,
    pub name: String,
    pub state: ProcessState,
    pub ring: ExecutionRing,
    pub priority: u8,
    pub runtime_ticks: u64,
    pub address_space: AddressSpace,
    pub kernel_stack: Vec<u8>,
    pub kernel_stack_top: u64,
    pub user_stack_top: u64,
    pub cpu_context: CpuContext,
    pub exit_code: Option<i32>,
}

impl Process {
    /// Create a Ring 0 Kernel Task
    pub fn create_kernel_task(pid: u64, name: &str, entry: fn(), priority: u8) -> Self {
        const KSTACK_SIZE: usize = 16384;
        let stack = alloc::vec![0u8; KSTACK_SIZE];
        let stack_top = (stack.as_ptr() as u64) + KSTACK_SIZE as u64;

        let mut ctx = CpuContext::default();
        ctx.rip = entry as *const () as u64;
        ctx.cs = KERNEL_CS as u64; // 0x08
        ctx.ss = KERNEL_DS as u64; // 0x10
        ctx.rsp = stack_top - 16;
        ctx.rflags = 0x202; // IF=1, reserved bit 1 = 1

        Self {
            pid,
            name: String::from(name),
            state: ProcessState::Ready,
            ring: ExecutionRing::Ring0Kernel,
            priority,
            runtime_ticks: 0,
            address_space: AddressSpace::current(),
            kernel_stack: stack,
            kernel_stack_top: stack_top,
            user_stack_top: 0,
            cpu_context: ctx,
            exit_code: None,
        }
    }

    /// Create an isolated Ring 3 User Process
    pub fn create_user_process(pid: u64, name: &str, code: &[u8], priority: u8) -> Option<Self> {
        let space = AddressSpace::new()?;

        // 1. Allocate and map user code page at USER_SPACE_START (4 GiB)
        let code_frame = PMM.lock().allocate_frame()? as u64;
        space.map_page(USER_SPACE_START, code_frame, PAGE_USER | PAGE_WRITABLE).ok()?;

        // Copy user instructions into the frame
        let code_dest = code_frame as *mut u8;
        unsafe {
            core::ptr::write_bytes(code_dest, 0x90, PAGE_SIZE); // NOP sled
            core::ptr::copy_nonoverlapping(code.as_ptr(), code_dest, code.len().min(PAGE_SIZE));
        }

        // 2. Allocate and map user stack page at USER_STACK_TOP - PAGE_SIZE
        let stack_frame = PMM.lock().allocate_frame()? as u64;
        let user_stack_page = USER_STACK_TOP - (PAGE_SIZE as u64);
        space.map_page(user_stack_page, stack_frame, PAGE_USER | PAGE_WRITABLE).ok()?;
        unsafe {
            core::ptr::write_bytes(stack_frame as *mut u8, 0, PAGE_SIZE);
        }

        // 3. Allocate 16 KiB kernel stack for Ring 0 transitions (interrupts/syscalls)
        const KSTACK_SIZE: usize = 16384;
        let kstack = alloc::vec![0u8; KSTACK_SIZE];
        let kstack_top = (kstack.as_ptr() as u64) + KSTACK_SIZE as u64;

        // 4. Initial CPU context set to Ring 3 (User Code & User Data segments)
        let mut ctx = CpuContext::default();
        ctx.rip = USER_SPACE_START;
        ctx.cs = USER_CS as u64; // 0x23 (DPL 3)
        ctx.ss = USER_DS as u64; // 0x1B (DPL 3)
        ctx.rsp = USER_STACK_TOP - 16; // User-mode stack pointer
        ctx.rflags = 0x202; // IF=1

        Some(Self {
            pid,
            name: String::from(name),
            state: ProcessState::Ready,
            ring: ExecutionRing::Ring3User,
            priority,
            runtime_ticks: 0,
            address_space: space,
            kernel_stack: kstack,
            kernel_stack_top: kstack_top,
            user_stack_top: USER_STACK_TOP - 16,
            cpu_context: ctx,
            exit_code: None,
        })
    }

    /// Create an isolated Ring 3 User Process from a static ELF64 binary
    pub fn create_elf64_process(pid: u64, name: &str, elf_bytes: &[u8], priority: u8) -> Option<Self> {
        let space = AddressSpace::new()?;
        let entry_rip = crate::security::load_elf64_into_space(elf_bytes, &space).ok()?;

        // Allocate and map user stack page at USER_STACK_TOP - PAGE_SIZE
        let stack_frame = PMM.lock().allocate_frame()? as u64;
        let user_stack_page = USER_STACK_TOP - (PAGE_SIZE as u64);
        space.map_page(user_stack_page, stack_frame, PAGE_USER | PAGE_WRITABLE).ok()?;
        unsafe {
            core::ptr::write_bytes(stack_frame as *mut u8, 0, PAGE_SIZE);
        }

        const KSTACK_SIZE: usize = 16384;
        let kstack = alloc::vec![0u8; KSTACK_SIZE];
        let kstack_top = (kstack.as_ptr() as u64) + KSTACK_SIZE as u64;

        let mut ctx = CpuContext::default();
        ctx.rip = entry_rip;
        ctx.cs = USER_CS as u64;
        ctx.ss = USER_DS as u64;
        ctx.rsp = USER_STACK_TOP - 16;
        ctx.rflags = 0x202;

        Some(Self {
            pid,
            name: String::from(name),
            state: ProcessState::Ready,
            ring: ExecutionRing::Ring3User,
            priority,
            runtime_ticks: 0,
            address_space: space,
            kernel_stack: kstack,
            kernel_stack_top: kstack_top,
            user_stack_top: USER_STACK_TOP - 16,
            cpu_context: ctx,
            exit_code: None,
        })
    }
}

