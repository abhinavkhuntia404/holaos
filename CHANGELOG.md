# Changelog — HOLA OS

All notable changes to the HOLA OS project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [0.1.0] — 2026-11-15 (Initial Verified MVP Release)

### Added
- **Core Architecture & Boot (P0)**:
  - Direct 64-bit PVH Bootloader ABI via Xen ELF Note (`XEN_ELFNOTE_PHYS32_ENTRY`, type 18).
  - 32-to-64 bit bootstrap stub (`boot.s`) switching CPU from protected mode to Long Mode with 1 GiB 2 MiB identity paging (`CR4.PAE`, `EFER.LME`, `CR0.PG`).
  - 16550 UART COM1 serial controller driver (`0x3F8`) with telemetry macros `serial_print!` and `serial_println!`.
  - Memory map parser reading Xen PVH `hvm_start_info` and E820 tables, detecting 127 MiB usable RAM.
  - 64-bit Global Descriptor Table (GDT) and Task State Segment (TSS) with 16 KiB dedicated Double Fault stack (`IST 1`).
  - 256-entry Interrupt Descriptor Table (IDT) with handlers for `#DE` (0), `#BP` (3), `#UD` (6), `#DF` (8), `#GP` (13), `#PF` (14).
  - Verified exception handling via controlled `int3` software breakpoint trap returning cleanly to caller.
- **Polyglot Multi-Language Integration (P0)**:
  - Assembly routines in `routines.s`: `asm_read_tsc` (RDTSC), `asm_read_cr2`, `asm_read_cr3`, `asm_get_cpu_vendor` (CPUID leaf 0 returning `"AuthenticAMD"`), and `asm_get_cpu_features`.
  - Freestanding C subsystem in `hola_c.c` compiled with TCC into `libcpart.a`.
  - Bidirectional Rust <-> C FFI supporting Adler-32 checksum calculation (`0xBDE70A12`) and C callback into Rust serial logger across Microsoft x64 calling convention (`extern "win64"`).
- **Kernel Services & Subsystems (P1)**:
  - Dynamic locked linked-list heap allocator (`#[global_allocator]`) with 4 MiB capacity (`0x0020_0000` to `0x0060_0000`).
  - Full support for Rust `alloc` collections: `Vec`, `String`, `Box`, and `format!`.
  - 8259 dual PIC remapped to vectors 32..47 (`IRQ0` Timer, `IRQ1` Keyboard unmasked).
  - 8254 Programmable Interval Timer (PIT) configured at 100 Hz (10 ms resolution).
  - PS/2 Keyboard Driver with Set 1 scancode-to-ASCII translation table.
  - Interactive Command Shell with 15 commands (`help`, `info`, `mem`, `time`, `ls`, `cat`, `write`, `ps`, `sched_step`, `syscall_test`, `c_test`, `asm_test`, `alloc_test`, `panic`, `exit`).
- **Advanced Foundations (P2)**:
  - In-Memory Root Filesystem (RamFS / VFS) with file creation, reading, and listing.
  - Pre-populated root files: `welcome.txt`, `version.txt`, `arch.txt`.
  - Round-robin Task Scheduler foundations with task tables, states (`Ready`, `Running`, `Blocked`, `Terminated`), priority, and execution tick tracking.
  - User-mode & syscall MSR infrastructure configuring `IA32_EFER.SCE`, `IA32_STAR`, `IA32_LSTAR`, and `IA32_FMASK`.
- **Tooling & Automation**:
  - Reproducible PowerShell build script (`scripts/build.ps1`) compiling C subsystem, creating archive, and compiling Rust kernel.
  - QEMU launcher script (`scripts/run_qemu.ps1`) supporting headless automated testing and interactive serial console sessions.
  - Automated CI exit integration via QEMU `isa-debug-exit` device at I/O port `0xF4`.
  - Full documentation suite: `README.md`, `ARCHITECTURE.md`, `BUILD.md`, `TESTING.md`, `CONTRIBUTING.md`, `SECURITY.md`, and `CHANGELOG.md`.

