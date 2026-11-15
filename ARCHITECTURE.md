# HOLA OS Architecture Specification

## 1. System Overview

HOLA OS is an experimental, bare-metal operating system built for the `x86_64` architecture. It employs a **modular monolithic** kernel design: all core OS services (interrupt handling, memory management, process scheduling, virtual filesystem, and hardware drivers) run within a single privilege domain (Ring 0), but are strictly segregated into decoupled, testable Rust modules with explicit unsafe boundaries and standardized language FFI interfaces.

```mermaid
graph TD
    subgraph Boot ["Firmware & Bootloader"]
        QEMU[QEMU -kernel Direct PVH Loader] -->|EBX: hvm_start_info| BootStub["boot.s: 32-to-64 Bootstrap"]
    end

    subgraph Hardware ["x86_64 Hardware Privileges"]
        BootStub -->|Long Mode & Identity Paging| KernelEntry["kernel_main(pvh_info)"]
        KernelEntry --> Serial["16550 UART (COM1 0x3F8)"]
        KernelEntry --> GDT["GDT / TSS (IST 1 Stack)"]
        KernelEntry --> IDT["IDT (256 Gates & Exception Handlers)"]
        KernelEntry --> PIC["8259 PIC Remap (32..47)"]
        KernelEntry --> PIT["8254 PIT Timer (100 Hz)"]
    end

    subgraph KernelServices ["Modular Kernel Services (Ring 0)"]
        KernelEntry --> Heap["Linked-List Heap Allocator (4 MiB)"]
        Heap --> RamFS["In-Memory VFS (RamFS)"]
        Heap --> Sched["Task Scheduler (Round-Robin)"]
        KernelEntry --> SyscallArch["Syscall Architecture (MSRs)"]
    end

    subgraph Polyglot ["Multi-Language FFI Subsystems"]
        KernelEntry --> AsmInterop["Assembly Primitives (CPUID, RDTSC, CR2/CR3)"]
        KernelEntry --> CInterop["Freestanding C Subsystem (Adler-32 & Callbacks)"]
        CInterop -->|Win64 Calling Convention| Serial
    end

    subgraph UI ["User / Test Interface"]
        KernelEntry --> Shell["Interactive Command Shell (15 Commands)"]
        Shell --> ExitPort["QEMU isa-debug-exit (0xF4)"]
    end
```

---

## 2. Boot Sequence & Kernel Entry

### 2.1 QEMU Direct PVH Boot Protocol
HOLA OS utilizes the standardized Xen PVH Boot Protocol (also known as the direct ELF boot protocol supported natively by QEMU's `-kernel` parameter).

1. **ELF Note**: Embedded in section `.note.Xen` with name `"Xen"`, type `18` (`XEN_ELFNOTE_PHYS32_ENTRY`), and entry point `pvh_start`.
2. **Execution State at Entry**:
   - CPU Mode: 32-bit Protected Mode with paging disabled.
   - Register `EBX`: Points to physical address of `hvm_start_info`.
   - Register `EAX`: Contains magic `0x336ec578` (`"xEn3"`).
   - Interrupts: Disabled (`CLI`).
   - A20 Gate: Enabled.

### 2.2 32-to-64 Bit Transition (`boot.s`)
The bootstrap stub performs the complete transition to 64-bit Long Mode:
1. **Initial Stack**: Initializes 32-bit stack pointer `ESP = 0x0009_0000` (below conventional 640 KiB RAM).
2. **Identity Paging**:
   - `boot_pml4` allocated at 4 KiB alignment. Entry 0 points to `boot_pdpt`.
   - `boot_pdpt` entry 0 points to `boot_pd`.
   - `boot_pd` holds 512 entries of 2 MiB huge pages (`PAGE_PRESENT | PAGE_WRITE | PAGE_HUGE = 0x83`), creating a full 1 GiB identity mapping (`0x0000_0000` to `0x4000_0000`).
   - `CR3` is loaded with physical address of `boot_pml4`.
3. **Control Register Flags**:
   - `CR4.PAE` (Physical Address Extension, bit 5) enabled.
   - `MSR 0xC0000080` (`IA32_EFER`) modified: `EFER.LME` (Long Mode Enable, bit 8) enabled.
   - `CR0.PG` (Paging, bit 31) and `CR0.PE` (Protection Enable, bit 0) enabled.
4. **Long Mode Jump**:
   - Loads 64-bit GDT (`gdt64_desc`).
   - Performs far jump `jmp 0x08:long_mode_entry` to flush the CPU pipeline into 64-bit sub-mode.
5. **64-bit Initialization**:
   - Zeros data segment registers (`DS`, `ES`, `FS`, `GS`, `SS`).
   - Sets 64-bit stack pointer `RSP = 0x0009_0000`.
   - Passes `EBX` (preserved across transition) into `RDI` (first integer argument per System V AMD64 ABI).
   - Calls `kernel_main(pvh_info_ptr: u64)`.

---

## 3. Physical & Virtual Memory Architecture

```text
+------------------------------------+ 0x4000_0000 (1 GiB)
|      Identity-Mapped Physical RAM  |
+------------------------------------+ 0x07FE_0000 (127 MiB)
|      Available Physical Frames     |
+------------------------------------+ 0x0060_0000 (6 MiB)
|      Kernel Dynamic Heap (4 MiB)   |
+------------------------------------+ 0x0020_0000 (2 MiB)
|      Kernel ELF (.text, .rodata,   |
|      .data, .bss, IST Stack)       |
+------------------------------------+ 0x0010_0000 (1 MiB Linker Base)
|      BIOS / Video RAM / Extended   |
+------------------------------------+ 0x0009_0000 (Initial Boot Stack Top)
|      Initial Boot Stack (64 KiB)   |
+------------------------------------+ 0x0008_0000
|      Low Conventional RAM          |
+------------------------------------+ 0x0000_0000
```

### 3.1 Memory Map Discovery
The kernel parses the PVH `hvm_start_info` structure passed at boot. In QEMU standard configuration:
- `[MEM 00]` `0x0000_0000` - `0x0009_FC00` (639 KiB): Usable Low RAM
- `[MEM 01]` `0x0009_FC00` - `0x000A_0000` (1 KiB): Reserved (EBDA)
- `[MEM 02]` `0x000F_0000` - `0x0010_0000` (64 KiB): Reserved (BIOS ROM)
- `[MEM 03]` `0x0010_0000` - `0x07FE_0000` (129,920 KiB): Usable High RAM (~127 MiB)
- `[MEM 04]` `0x07FE_0000` - `0x0800_0000` (128 KiB): Reserved (ACPI)
- Total detected usable RAM: **127 MiB**.

### 3.2 Dynamic Kernel Heap Allocator
- **Base Address**: `0x0020_0000` (2 MiB boundary).
- **Capacity**: 4,096 KiB (4 MiB).
- **Algorithm**: Intrusive locked linked-list allocator with first-fit allocation and adjacent block coalescing.
- **Safety**: Wrapped in a spinlock `Mutex<LinkedListAllocator>` implementing Rust's `core::alloc::GlobalAlloc` trait. Enables standard heap collections (`alloc::vec::Vec`, `alloc::string::String`, `alloc::boxed::Box`, `alloc::format!`).

---

## 4. Segmentation, TSS, and Interrupt Subsystem

### 4.1 Global Descriptor Table (GDT) & Task State Segment (TSS)
The GDT establishes segment privilege levels and TSS linkage:
- `0x00`: Null Descriptor
- `0x08`: Kernel Code Segment (64-bit, DPL 0, Exec/Read)
- `0x10`: Kernel Data Segment (64-bit, DPL 0, Read/Write)
- `0x18`: Task State Segment (16-byte system descriptor, Type 0x9, DPL 0)

### 4.2 Double Fault Interrupt Stack Table (IST 1)
To prevent triple faults caused by stack exhaustion or kernel panics during an exception:
- A dedicated 16 KiB static stack (`DOUBLE_FAULT_STACK`) is registered in `TSS.ist[0]`.
- Vector 8 (`#DF`) in the IDT is explicitly configured to switch to `IST 1`.
- When a double fault triggers, the hardware automatically switches `RSP` to the clean dedicated stack before jumping to the ISR.

### 4.3 Interrupt Descriptor Table (IDT)
The IDT contains 256 16-byte descriptors configured as 64-bit Interrupt Gates (Type `0xE`, DPL 0):
- **CPU Exceptions**:
  - Vector 0: `#DE` Divide-by-Zero
  - Vector 3: `#BP` Breakpoint Trap (tested with controlled `int3`)
  - Vector 6: `#UD` Invalid Opcode
  - Vector 8: `#DF` Double Fault (IST 1)
  - Vector 13: `#GP` General Protection Fault
  - Vector 14: `#PF` Page Fault (reads faulting address from `CR2`)
- **Hardware Interrupts (PIC 8259 Remapped)**:
  - Vector 32: `IRQ0` Programmable Interval Timer (PIT)
  - Vector 33: `IRQ1` PS/2 Keyboard Controller

---

## 5. Multi-Language FFI & Calling Conventions

HOLA OS demonstrates genuine cross-language systems engineering, linking Rust, C, and Assembly into a single cohesive binary.

```mermaid
sequenceDiagram
    participant Rust as Rust Kernel (Ring 0)
    participant C as Freestanding C (TCC)
    participant Asm as x86_64 Assembly

    Rust->>Asm: asm_get_cpu_vendor(buf)
    Asm-->>Rust: CPUID Leaf 0 ("AuthenticAMD")

    Rust->>Asm: asm_read_tsc()
    Asm-->>Rust: 64-bit Time-Stamp Counter

    Rust->>C: c_adler32(buf, len) [Win64: RCX, RDX]
    C-->>Rust: Checksum (0xBDE70A12 in RAX)

    Rust->>C: c_entry_point(callback) [Win64: RCX]
    C->>Rust: rust_serial_print_from_c(msg) [Win64: RCX]
    Rust-->>C: Return 0
    C-->>Rust: Status 0
```

### 5.1 Rust <-> Assembly ABI
Assembly routines conform to the standard System V AMD64 ABI:
- Integer arguments: `RDI, RSI, RDX, RCX, R8, R9`.
- Return values: `RAX` (64-bit integer), `RAX:RDX` (128-bit).
- Preserved registers: `RBX, RSP, RBP, R12, R13, R14, R15`.

### 5.2 Rust <-> C ABI Boundary (Win64)
Because the freestanding Tiny C Compiler (TCC) on Windows emits code following the Microsoft x64 Calling Convention:
- Integer arguments: `RCX, RDX, R8, R9`.
- Caller allocates 32 bytes of shadow space immediately above the return address.
- Rust FFI declarations explicitly use `extern "win64"`:
  ```rust
  pub type ExternPrintFn = unsafe extern "win64" fn(*const u8);

  extern "win64" {
      pub fn c_entry_point(callback: ExternPrintFn) -> i32;
      pub fn c_adler32(data: *const u8, len: usize) -> u32;
      pub fn c_get_version() -> u32;
  }
  ```
- This guarantees register parity, preventing stack corruption and triple faults.

---

## 6. Higher-Level Subsystems

### 6.1 In-Memory Root Filesystem (RamFS / VFS)
- Manages an in-memory index of `FileNode` instances.
- Supports regular files, dynamic buffers, and size tracking.
- Pre-populated on boot with system documentation (`welcome.txt`, `version.txt`, `arch.txt`).
- Accessible through shell commands `ls`, `cat <file>`, and `write <file> <content>`.

### 6.2 Round-Robin Task Scheduler
- Manages tasks with explicit lifecycle states: `Ready`, `Running`, `Blocked`, `Terminated`.
- Tracks `TaskId`, descriptive names, execution priorities, and cumulative runtime timer ticks.
- Dispatches runnable tasks and updates process tables, visible via the `ps` and `sched_step` shell commands.

### 6.3 User-Mode & Syscall Architecture
- Configures Model-Specific Registers (MSRs) for fast `syscall`/`sysret`:
  - `IA32_EFER`: Enables bit 0 (`SCE`, System Call Extension).
  - `IA32_STAR`: Specifies target kernel CS/SS (`0x08`/`0x10`) and user CS/SS (`0x1B`/`0x23`).
  - `IA32_LSTAR`: Points to the 64-bit system call handler entry point (`sys_dispatch`).
  - `IA32_FMASK`: Clears `IF` (Interrupt Flag, `0x200`) during syscall entry for atomic privilege escalation.

