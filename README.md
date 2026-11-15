# HOLA OS — Bare-Metal x86_64 Modular Monolithic Operating System

[![Rust Target](https://img.shields.io/badge/target-x86__64--unknown--none-blue.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE)
[![Kernel Design](https://img.shields.io/badge/design-Modular%20Monolithic-orange.svg)](#architecture-summary)
[![QEMU](https://img.shields.io/badge/virtualization-QEMU%20PVH%20ABI-purple.svg)](https://www.qemu.org/)

HOLA OS is a genuinely bootable, bare-metal `x86_64` operating system engineered from scratch using **Rust**, **freestanding C**, and **x86_64 Assembly**. It implements a modular monolithic architecture, featuring hardware initialization, serial telemetry, CPU exception handling, dynamic heap allocation, hardware timer interrupts, an in-memory virtual filesystem (RamFS), cooperative task scheduling, and an interactive command shell.

---

## Key Technical Features

- **Direct 64-Bit PVH Bootloader ABI**: Boots directly from QEMU via direct kernel loading using a standardized Xen ELF note (`XEN_ELFNOTE_PHYS32_ENTRY`, type 18).
- **Long Mode & Identity Paging**: Bootstraps 32-bit protected mode into full 64-bit Long Mode with 1 GiB 2 MiB identity-mapped page tables (`CR4.PAE`, `EFER.LME`, `CR0.PG`).
- **Telemetry & Serial Console**: Full 16550 UART COM1 serial controller driver operating at `0x3F8` with custom formatting macros (`serial_print!`, `serial_println!`).
- **Memory Map Inspection**: Complete parsing of PVH `hvm_start_info` and E820 memory map tables directly from hardware/firmware.
- **Segmentation & Task State Segment**: 64-bit Global Descriptor Table (GDT) and Task State Segment (TSS) with a dedicated 16 KiB Interrupt Stack Table (IST 1) for double fault prevention.
- **Interrupts & Exceptions**: Complete 256-entry Interrupt Descriptor Table (IDT) handling CPU traps (`#DE`, `#BP`, `#UD`, `#DF`, `#GP`, `#PF`) and remapped 8259 dual PIC hardware interrupts (`IRQ0` Timer, `IRQ1` Keyboard).
- **Multi-Language Interoperability**:
  - **Assembly Routines**: Pure assembly routines for CPUID vendor interrogation (`AuthenticAMD`), RDTSC cycle timing, and control register inspection (`CR2`, `CR3`).
  - **Freestanding C Subsystem**: C module compiled with TCC, linked into kernel archive (`libcpart.a`), computing Adler-32 checksums and bidirectional FFI callbacks with Rust across the Microsoft x64 calling convention (`extern "win64"`).
- **Dynamic Kernel Memory**: Locked linked-list heap allocator (`#[global_allocator]`) with 4 MiB capacity, powering `alloc::vec::Vec`, `alloc::string::String`, and `alloc::format!`.
- **In-Memory Root Filesystem (RamFS)**: VFS supporting file creation, listing, reading, and writing (`ls`, `cat`, `write`).
- **Cooperative Task Scheduler**: Task management foundations with state tracking (Ready, Running, Blocked, Terminated), priority, and runtime tick metrics (`ps`, `sched_step`).
- **User-Mode & Syscall Architecture**: Fast syscall MSR initialization (`IA32_EFER.SCE`, `IA32_STAR`, `IA32_LSTAR`, `IA32_FMASK`) and dispatching infrastructure.
- **Automated CI & Interactive Shell**: Built-in 15-command interactive shell and clean automated QEMU exit via `isa-debug-exit` port `0xf4`.

---

## Verified Boot Output (QEMU Demonstration)

```text
=======================================================
        HOLA OS — Bare-Metal x86_64 Kernel
        Modular Monolithic Architecture in Rust
=======================================================
[BOOT] CPU Architecture: x86_64 Long Mode (64-bit active)
[BOOT] 16550 UART COM1 initialized at I/O port 0x3F8
[BOOT] Kernel loaded via QEMU Direct 64-bit PVH ABI
[BOOT] PVH Start Info valid (version 1)
[BOOT] Memory Map entries: 7
  [MEM 00] 0x0000000000000000 - 0x000000000009FC00 (639 KiB) [Usable RAM]
  [MEM 01] 0x000000000009FC00 - 0x00000000000A0000 (1 KiB) [Reserved]
  [MEM 02] 0x00000000000F0000 - 0x0000000000100000 (64 KiB) [Reserved]
  [MEM 03] 0x0000000000100000 - 0x0000000007FE0000 (129920 KiB) [Usable RAM]
  [MEM 04] 0x0000000007FE0000 - 0x0000000008000000 (128 KiB) [Reserved]
  [MEM 05] 0x00000000FFFC0000 - 0x0000000100000000 (256 KiB) [Reserved]
  [MEM 06] 0x000000FD00000000 - 0x0000010000000000 (12582912 KiB) [Reserved]
[BOOT] Total Usable RAM detected: 127 MiB
[GDT] Global Descriptor Table & TSS initialized (IST 1 active).
[IDT] Interrupt Descriptor Table loaded (256 vectors registered).
[TEST] Triggering controlled breakpoint exception (INT3)...
[EXCEPTION #BP] Breakpoint Trap successfully intercepted!
  Instruction Pointer (RIP): 0x00000000001021FA
  Resuming execution after breakpoint...
[TEST] INT3 breakpoint successfully returned to caller!
-------------------------------------------------------
[ASM-INTEROP] Testing x86_64 Assembly Subsystem...
[ASM-INTEROP] CPU Vendor String via CPUID: "AuthenticAMD"
[ASM-INTEROP] Assembly RDTSC T1: 269384350
[ASM-INTEROP] Assembly RDTSC T2: 269581886 (delta: 197536 cycles)
[ASM-INTEROP] Active Page Table Base (CR3): 0x000000000010C000
[ASM-INTEROP] Page Fault Linear Address (CR2): 0x0000000000000000
[ASM-INTEROP] CPU Feature Flags (EDX): 0x00000000078BFBFD
-------------------------------------------------------
-------------------------------------------------------
[C-INTEROP] Initializing C Language Subsystem...
[C-INTEROP] C Subsystem Version reported via FFI: 1.0.0
[C-INTEROP] Rust passed 37 bytes to C
[C-INTEROP] C computed Adler-32 Checksum: 0xBDE70A12
[C-INTEROP] Invoking C diagnostic procedure with Rust callback...
[C-SUBSYSTEM] Initializing freestanding C runtime diagnostics...
[C-SUBSYSTEM] Calling back into Rust serial logger: ABI verified!
[C-SUBSYSTEM] Running Adler-32 integrity self-test in C...
[C-SUBSYSTEM] Self-test PASSED: Checksum computed successfully.
[C-INTEROP] C Diagnostics exit status: 0
-------------------------------------------------------
[HEAP] Dynamic Memory Allocator initialized at 0x00200000 (Capacity: 4096 KiB)
[VFS] In-Memory Root Filesystem (RamFS) mounted with 3 initial nodes.
[SCHEDULER] Spawned Task #1: 'idle_worker' (Priority: 1)
[SCHEDULER] Spawned Task #2: 'telemetry_worker' (Priority: 2)
[SCHEDULER] Cooperative Task Scheduler initialized (2 tasks enqueued).
[USER-MODE] Fast Syscall (SCE) enabled in EFER: 0x0000000000000501
[USER-MODE] Syscall MSRs configured (STAR: 0x0013000800000000, LSTAR: 0x0000000000102BF0, FMASK: 0x200).
[PIC] 8259 Dual PIC remapped to vectors 32..47 (IRQ0, IRQ1 unmasked).
[PIT] Programmable Interval Timer configured at 100 Hz (divisor: 11931).
[CPU] Enabling hardware interrupts (STI)...
[TIMER] Verifying hardware timer interrupts...
[TIMER] Hardware timer operational: observed 5 ticks in sequence.
=======================================================
        HOLA OS Interactive Command Shell
=======================================================
hola> help
Available HOLA OS Commands:
  help         - Display this list of shell commands
  info         - Display OS architecture, version and CPU info
  mem          - Display memory configuration and heap details
  time         - Display system uptime and PIT timer tick count
  ls           - List files in the in-memory RamFS
  cat <file>   - Display contents of a file in RamFS
  write <f> <d>- Write data to a file in RamFS
  ps           - Display process and task status from Scheduler
  sched_step   - Dispatch and advance next ready task
  syscall_test - Verify Ring 3 syscall dispatcher infrastructure
  c_test       - Execute freestanding C Adler-32 diagnostic test
  asm_test     - Execute x86_64 Assembly CPUID & RDTSC benchmark
  alloc_test   - Verify dynamic heap allocation (Vec, String, Box)
  panic        - Trigger deliberate kernel panic to verify telemetry
  exit         - Shutdown QEMU virtual machine safely
hola> info
HOLA OS System Information:
  Architecture : x86_64 Long Mode (64-bit)
  Kernel Model : Modular Monolithic
  CPU Vendor   : AuthenticAMD
  Compiler     : Rust no_std (stable 2021) + Freestanding C
  Boot Mode    : QEMU Direct 64-bit PVH ABI
hola> mem
HOLA OS Memory Subsystem:
  Identity Mapping : 0x0000000000000000 - 0x0000000040000000 (1 GiB, 2MB Pages)
  Kernel Heap Base : 0x00200000
  Kernel Heap Size : 4096 KiB (4 MiB)
  Allocator Type   : Locked Linked-List with Free-List Coalescing
hola> time
System Uptime: 0s 60ms (PIT Timer Ticks: 6)
hola> alloc_test
[HEAP TEST] Allocating dynamic vector on kernel heap...
  Vector contents: [1111, 2222, 3333, 4444, 5555, 6666, 7777, 8888]
  Vector length: 8, capacity: 8
[HEAP TEST] Formatting dynamic String on kernel heap...
  String: "HOLA OS dynamically allocated heap string (len: 8)"
[HEAP TEST] Dynamic allocations successfully freed without leak!
hola> asm_test
[ASM BENCHMARK] 1,000 spin cycles executed in 820160 TSC ticks.
hola> ls
RamFS Directory Listing (3 files):
  - welcome.txt      [56 bytes]
  - version.txt      [50 bytes]
  - arch.txt         [59 bytes]
hola> cat welcome.txt
Welcome to HOLA OS! An x86_64 bare-metal kernel in Rust.
hola> write notes.txt Kernel_P2_Milestone_Verified!
Wrote 29 bytes to file 'notes.txt'
hola> cat notes.txt
Kernel_P2_Milestone_Verified!
hola> ps
HOLA OS Process / Task Table (2 registered):
  PID  NAME                 STATE        PRIO  RUNTIME_TICKS
  1    idle_worker          Ready      1     0
  2    telemetry_worker     Ready      2     0
hola> sched_step
[SCHEDULER] Next scheduled task is PID 1
[SCHEDULER] Dispatching Task #1: 'idle_worker'
  -> [TASK:IDLE] Background system monitor cycle completed.
hola> sched_step
[SCHEDULER] Next scheduled task is PID 2
[SCHEDULER] Dispatching Task #2: 'telemetry_worker'
  -> [TASK:TELEMETRY] Sensor & UART heartbeat tick OK.
hola> ps
HOLA OS Process / Task Table (2 registered):
  PID  NAME                 STATE        PRIO  RUNTIME_TICKS
  1    idle_worker          Terminated 1     1
  2    telemetry_worker     Terminated 2     1
hola> syscall_test
[SYSCALL TEST] Testing user-mode syscall dispatcher...
[SYSCALL] sys_write called from Ring 3 (code: 1, arg: 0x1000)
[SYSCALL TEST] sys_write result: 0
[SYSCALL] sys_yield called from Ring 3
[SYSCALL TEST] sys_yield result: 0
=======================================================
[STATUS] ALL P0, P1, AND P2 CRITERIA SUCCESSFULLY VERIFIED!
  - P0: Bootable Kernel Entry (PVH / Long Mode): OK
  - P0: 16550 Serial UART Telemetry: OK
  - P0: Memory Map Inspection: OK
  - P0: GDT / TSS with IST: OK
  - P0: IDT & Exception Handling (INT3 tested): OK
  - P0: Assembly Low-Level Primitives (CPUID, TSC): OK
  - P0: Bidirectional C <-> Rust FFI: OK
  - P1: Dynamic Kernel Heap (alloc crate, Vec, String): OK
  - P1: 8259 PIC Remap & 8254 PIT Timer Interrupts: OK
  - P1: PS/2 Keyboard Driver Foundations: OK
  - P1: Command Parser & Interactive Shell: OK
  - P2: Round-Robin Task Scheduler Foundations: OK
  - P2: In-Memory RamFS VFS (Create, Read, List): OK
  - P2: User-Mode Syscall MSR Architecture: OK
=======================================================
hola> exit
[SYSTEM] Sending shutdown signal to QEMU via port 0xf4...
```

---

## Release Artifacts & Checksums

| Artifact File | Build Profile | Format | SHA-256 Checksum |
| :--- | :--- | :--- | :--- |
| `target/x86_64-unknown-none/release/kernel` | Release (Optimized) | ELF64 x86_64 | `A512BDBCD10AB9B7BEDB4059CC355C80826E7E8544532C0D72B69B25837335B3` |
| `target/x86_64-unknown-none/debug/kernel` | Debug | ELF64 x86_64 | `4BDE24099C4BE347ED0D3699ADB421D3C9AEF1A3AC38412253F85D81425C69C1` |

---

## Quick Start: Build & Launch

### 1. Build the Operating System
Run the automated PowerShell build script:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/build.ps1
```

### 2. Launch in QEMU
Run automated verification:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/run_qemu.ps1 -Mode test -Profile release
```

Launch interactive serial console session:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/run_qemu.ps1 -Mode interactive -Profile release
```

---

## Repository Documentation Index

- [ARCHITECTURE.md](file:///c:/Users/victus/holaos/ARCHITECTURE.md): Comprehensive subsystem design, memory map, interrupt tables, and FFI boundaries.
- [BUILD.md](file:///c:/Users/victus/holaos/BUILD.md): Step-by-step reproducible build instructions and toolchain specifications.
- [TESTING.md](file:///c:/Users/victus/holaos/TESTING.md): Verification matrix, test methodologies, and automated CI exit design.
- [CONTRIBUTING.md](file:///c:/Users/victus/holaos/CONTRIBUTING.md): Code style, commit rules, and architectural guidelines.
- [SECURITY.md](file:///c:/Users/victus/holaos/SECURITY.md): Memory safety invariants, IST stack isolation, and security reporting.
- [CHANGELOG.md](file:///c:/Users/victus/holaos/CHANGELOG.md): Detailed chronicle of project releases and development milestones.

