#[repr(C, packed)]
pub struct TaskStateSegment {
    reserved1: u32,
    pub rsp: [u64; 3],
    reserved2: u64,
    pub ist: [u64; 7],
    reserved3: u64,
    reserved4: u16,
    pub iopb_offset: u16,
}

impl TaskStateSegment {
    pub const fn new() -> Self {
        Self {
            reserved1: 0,
            rsp: [0; 3],
            reserved2: 0,
            ist: [0; 7],
            reserved3: 0,
            reserved4: 0,
            iopb_offset: core::mem::size_of::<TaskStateSegment>() as u16,
        }
    }
}

// 16 KiB dedicated stack for Double Faults (IST 1)
static mut DOUBLE_FAULT_STACK: [u8; 16384] = [0; 16384];

pub static mut TSS: TaskStateSegment = TaskStateSegment::new();

#[repr(C, packed)]
pub struct GdtDescriptor {
    limit: u16,
    base: u64,
}

#[repr(C, align(8))]
pub struct GdtEntries {
    null: u64,
    kernel_code: u64,
    kernel_data: u64,
    tss_low: u64,
    tss_high: u64,
}

pub static mut GDT: GdtEntries = GdtEntries {
    null: 0,
    kernel_code: 0x00AF9A000000FFFF, // 64-bit code segment, DPL 0
    kernel_data: 0x00CF92000000FFFF, // 64-bit data segment, DPL 0
    tss_low: 0,
    tss_high: 0,
};

pub fn init_gdt() {
    unsafe {
        // Set up IST 1 stack pointer for Double Faults
        let stack_ptr = core::ptr::addr_of_mut!(DOUBLE_FAULT_STACK) as *mut u8;
        let stack_top = stack_ptr.add(16384) as u64;
        (*core::ptr::addr_of_mut!(TSS)).ist[0] = stack_top;

        // Populate 16-byte TSS descriptor in GDT
        let tss_ptr = core::ptr::addr_of!(TSS) as u64;
        let tss_len = (core::mem::size_of::<TaskStateSegment>() - 1) as u64;

        // TSS Low (type 0x9 = 64-bit available TSS, Present, DPL 0)
        let tss_low = (tss_len & 0xFFFF)
            | ((tss_ptr & 0xFFFF) << 16)
            | (((tss_ptr >> 16) & 0xFF) << 32)
            | (0x89u64 << 40) // Present | Type 9
            | (((tss_len >> 16) & 0x0F) << 48)
            | (((tss_ptr >> 24) & 0xFF) << 56);

        // TSS High
        let tss_high = tss_ptr >> 32;

        (*core::ptr::addr_of_mut!(GDT)).tss_low = tss_low;
        (*core::ptr::addr_of_mut!(GDT)).tss_high = tss_high;

        let gdt_desc = GdtDescriptor {
            limit: (core::mem::size_of::<GdtEntries>() - 1) as u16,
            base: core::ptr::addr_of!(GDT) as u64,
        };

        // Load GDT
        core::arch::asm!(
            "lgdt [{0}]",
            in(reg) &gdt_desc,
            options(readonly, nostack, preserves_flags)
        );

        // Reload segment registers
        core::arch::asm!(
            "mov ds, ax",
            "mov es, ax",
            "mov fs, ax",
            "mov gs, ax",
            "mov ss, ax",
            in("ax") 0x10u16,
            options(nostack, preserves_flags)
        );

        // Load Task Register (TSS selector is 0x18)
        core::arch::asm!(
            "ltr ax",
            in("ax") 0x18u16,
            options(nostack, preserves_flags)
        );
    }

    crate::serial_println!("[GDT] Global Descriptor Table & TSS initialized (IST 1 active).");
}
