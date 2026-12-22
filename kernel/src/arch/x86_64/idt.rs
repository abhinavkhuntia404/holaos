use crate::serial_println;
use super::io::{inb, outb};

#[repr(C, packed)]
#[derive(Copy, Clone)]
pub struct IdtEntry {
    offset_low: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    offset_mid: u16,
    offset_high: u32,
    zero: u32,
}

impl IdtEntry {
    pub const fn empty() -> Self {
        Self {
            offset_low: 0,
            selector: 0,
            ist: 0,
            type_attr: 0,
            offset_mid: 0,
            offset_high: 0,
            zero: 0,
        }
    }

    pub fn set_handler(&mut self, handler_addr: u64, ist: u8) {
        self.offset_low = (handler_addr & 0xFFFF) as u16;
        self.selector = 0x08; // Kernel Code Segment
        self.ist = ist & 0x07;
        self.type_attr = 0x8E; // Present, DPL 0, 64-bit Interrupt Gate
        self.offset_mid = ((handler_addr >> 16) & 0xFFFF) as u16;
        self.offset_high = ((handler_addr >> 32) & 0xFFFFFFFF) as u32;
        self.zero = 0;
    }
}

#[repr(C, packed)]
pub struct IdtDescriptor {
    limit: u16,
    base: u64,
}

pub static mut IDT: [IdtEntry; 256] = [IdtEntry::empty(); 256];

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CpuContext {
    pub rax: u64,
    pub rbx: u64,
    pub rcx: u64,
    pub rdx: u64,
    pub rsi: u64,
    pub rdi: u64,
    pub rbp: u64,
    pub r8: u64,
    pub r9: u64,
    pub r10: u64,
    pub r11: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
    pub vector: u64,
    pub error_code: u64,
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

extern "C" {
    fn isr_0();
    fn isr_3();
    fn isr_6();
    fn isr_8();
    fn isr_13();
    fn isr_14();
    fn isr_32();
    fn isr_33();
    fn isr_44();
}

pub static mut TIMER_TICKS: u64 = 0;

#[no_mangle]
pub extern "C" fn rust_interrupt_handler(ctx: &mut CpuContext) {
    let is_user_mode = (ctx.cs & 3) == 3;
    let current_ticks = unsafe { TIMER_TICKS };

    match ctx.vector {
        0 => {
            // #DE Divide-by-Zero
            if is_user_mode {
                serial_println!("\n[FAULT ISOLATION: #DE] User Process divide-by-zero at RIP: 0x{:016X}! Terminating user task safely.", ctx.rip);
                if let Some(mut sched) = crate::task::SCHEDULER.try_lock() {
                    sched.terminate_current(ctx, -1, current_ticks);
                }
            } else {
                serial_println!("\n[EXCEPTION #DE] Kernel Divide-by-Zero Error!");
                serial_println!("  RIP: 0x{:016X}  CS: 0x{:04X}  RFLAGS: 0x{:016X}", ctx.rip, ctx.cs, ctx.rflags);
                serial_println!("  RSP: 0x{:016X}  SS: 0x{:04X}", ctx.rsp, ctx.ss);
                serial_println!("[SYSTEM] Halting on fatal kernel exception.");
                loop { unsafe { core::arch::asm!("cli; hlt"); } }
            }
        }
        3 => {
            serial_println!("[EXCEPTION #BP] Breakpoint Trap successfully intercepted!");
            serial_println!("  Instruction Pointer (RIP): 0x{:016X}", ctx.rip);
            serial_println!("  Resuming execution after breakpoint...");
        }
        6 => {
            // #UD Invalid Opcode
            if is_user_mode {
                serial_println!("\n[FAULT ISOLATION: #UD] User Process invalid opcode at RIP: 0x{:016X}! Terminating user task safely.", ctx.rip);
                if let Some(mut sched) = crate::task::SCHEDULER.try_lock() {
                    sched.terminate_current(ctx, -1, current_ticks);
                }
            } else {
                serial_println!("\n[EXCEPTION #UD] Kernel Invalid Opcode!");
                serial_println!("  Faulting RIP: 0x{:016X}", ctx.rip);
                loop { unsafe { core::arch::asm!("cli; hlt"); } }
            }
        }
        8 => {
            serial_println!("\n[CRITICAL #DF] DOUBLE FAULT CAUGHT ON DEDICATED IST STACK!");
            serial_println!("  Error Code: 0x{:X}", ctx.error_code);
            serial_println!("  Faulting RIP: 0x{:016X}  Faulting RSP: 0x{:016X}", ctx.rip, ctx.rsp);
            loop { unsafe { core::arch::asm!("cli; hlt"); } }
        }
        13 => {
            // #GP General Protection Fault
            if is_user_mode {
                serial_println!("\n[FAULT ISOLATION: #GP] User Process General Protection Fault at RIP: 0x{:016X} (err: 0x{:X})! Terminating user task safely.", ctx.rip, ctx.error_code);
                if let Some(mut sched) = crate::task::SCHEDULER.try_lock() {
                    sched.terminate_current(ctx, -1, current_ticks);
                }
            } else {
                serial_println!("\n[EXCEPTION #GP] Kernel General Protection Fault!");
                serial_println!("  Error Code: 0x{:X}  RIP: 0x{:016X}", ctx.error_code, ctx.rip);
                loop { unsafe { core::arch::asm!("cli; hlt"); } }
            }
        }
        14 => {
            // #PF Page Fault
            let cr2: u64;
            unsafe { core::arch::asm!("mov {}, cr2", out(reg) cr2); }
            if is_user_mode {
                serial_println!("\n[FAULT ISOLATION: #PF] User Process Page Fault at linear 0x{:016X} (RIP: 0x{:016X}, err: 0x{:X})! Terminating user task safely.", cr2, ctx.rip, ctx.error_code);
                if let Some(mut sched) = crate::task::SCHEDULER.try_lock() {
                    sched.terminate_current(ctx, -1, current_ticks);
                }
            } else {
                serial_println!("\n[EXCEPTION #PF] Kernel Page Fault at linear address: 0x{:016X}", cr2);
                serial_println!("  Error Code: 0x{:X}  RIP: 0x{:016X}", ctx.error_code, ctx.rip);
                loop { unsafe { core::arch::asm!("cli; hlt"); } }
            }
        }
        32 => {
            // IRQ0: Timer
            let current_ticks = unsafe {
                TIMER_TICKS = TIMER_TICKS.wrapping_add(1);
                outb(0x20, 0x20); // EOI to Master PIC
                TIMER_TICKS
            };

            // Preemptive Context Switch
            if let Some(mut sched) = crate::task::SCHEDULER.try_lock() {
                sched.on_timer_tick(ctx, current_ticks);
            }
        }
        33 => {
            // IRQ1: Keyboard
            unsafe {
                let scancode = inb(0x60);
                crate::keyboard::handle_scancode(scancode);
                // Send EOI to PIC master
                outb(0x20, 0x20);
            }
        }
        44 => {
            // IRQ12: PS/2 Mouse
            unsafe {
                let byte = inb(0x60);
                crate::mouse::handle_mouse_byte(byte);
                // Send EOI to both Slave (0xA0) and Master (0x20) PIC
                outb(0xA0, 0x20);
                outb(0x20, 0x20);
            }
        }
        _ => {
            serial_println!("[INTERRUPT] Unhandled Vector: {}", ctx.vector);
            if ctx.vector >= 32 {
                unsafe { outb(0x20, 0x20); }
            }
        }
    }
}

pub fn init_idt() {
    unsafe {
        IDT[0].set_handler(isr_0 as *const () as u64, 0);
        IDT[3].set_handler(isr_3 as *const () as u64, 0);
        IDT[6].set_handler(isr_6 as *const () as u64, 0);
        IDT[8].set_handler(isr_8 as *const () as u64, 1); // Dedicated IST 1 for Double Fault!
        IDT[13].set_handler(isr_13 as *const () as u64, 0);
        IDT[14].set_handler(isr_14 as *const () as u64, 0);
        IDT[32].set_handler(isr_32 as *const () as u64, 0);
        IDT[33].set_handler(isr_33 as *const () as u64, 0);
        IDT[44].set_handler(isr_44 as *const () as u64, 0);

        let idt_desc = IdtDescriptor {
            limit: (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16,
            base: core::ptr::addr_of!(IDT) as *const _ as u64,
        };

        core::arch::asm!(
            "lidt [{0}]",
            in(reg) &idt_desc,
            options(readonly, nostack, preserves_flags)
        );
    }
}

/// Trigger a controlled breakpoint exception (`int3`) to verify handler operation
pub fn trigger_test_breakpoint() {
    crate::serial_println!("[TEST] Triggering controlled breakpoint exception (INT3)...");
    unsafe {
        core::arch::asm!("int3", options(nomem, nostack));
    }
    crate::serial_println!("[TEST] INT3 breakpoint successfully returned to caller!");
}
