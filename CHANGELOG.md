# Changelog — HOLA OS

All notable changes to the HOLA OS project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [1.0.0–5.0.0] — 2026-12-22 (Complete HOLA OS 1.0–5.0 Platform Release)

### Added
- **HOLA 3.0 (Hardware & System Platform)**: Full ACPI RSDP/RSDT/MADT/FADT table parser and MMIO Local APIC reader (`hal/acpi.rs`), plus PCI class discovery for AHCI (`0x01:0x06`), NVMe (`0x01:0x08`), and USB HCI (`0x0C:0x03`) registered in `DeviceManager`.
- **HOLA 4.0 (Security, Services & SDK)**: Capability bitmask permissions (`security/perms.rs`), `ServiceManager` tracking 7 core OS services (`services/mod.rs`), Ring 3 ELF64 application SDK (`sdk/README.md`, `sdk/hola_app_template.rs`), and native `app_store` package lifecycle.
- **HOLA 5.0 (Recovery & Automated QA)**: `recovery::verify_and_repair()` (`recovery.rs`) for `/hola/*`, `/apps`, `/config`, `/logs`, PMM pool, and HAL devices, plus automated QEMU serial regression suite (`scripts/regression_suite.ps1`).
- **Desktop & Applications**: Light/Dark theme engine, 4 workspaces, edge snapping, window resize, clipboard (`Ctrl+C`/`Ctrl+V`), HOLA Command, Login/Power screens, and 9 native applications including `HOLA Browser` and `HOLA App Store`.

---

## [0.2.0] — 2026-11-16 (Phase 2 + Phase 3: Graphical Desktop Release)

### Added
- **High-Resolution Graphical Subsystem & Double-Buffering (FR-01, FR-02, FR-03)**:
  - Extended identity-mapped virtual memory from 1 GiB to full 4 GiB via 4 Page Directory tables in `boot.s` to allow transparent access to PCI MMIO and the Linear Framebuffer.
  - PCI configuration space bus scanner (`pci.rs`) detecting Display Controller Class `0x03` / Bochs/QEMU VGA (`0x1234:0x1111`) and retrieving 32-bit BAR0 Linear Framebuffer base (`0xFD000000`).
  - Bochs Graphics Adapter (BGA) hardware controller driver (`bga.rs`) setting video mode to $1024 \times 768 \times 32\text{ bpp}$ true color.
  - Double buffering engine (`display.rs`) utilizing a dedicated 3.14 MiB backbuffer at physical address `0x0200_0000` with zero-flicker 64-bit quadword block presentation (`present()`).
  - 2D graphics primitive renderer (`canvas.rs`): `draw_pixel`, `draw_rect`, `fill_rect`, `draw_gradient_v`, `draw_line` (Bresenham's algorithm), `draw_char`, `draw_string`, and rectangular `blit`.
  - Embedded 8×16 monospace bitmap font (`font.rs`) for crisp typography.
- **Interactive Mouse & Keyboard Subsystems (FR-04, FR-05)**:
  - PS/2 Mouse Controller Driver (`mouse.rs`) on ports `0x60`/`0x64` with IRQ12 interrupt handler, 3-byte streaming packet decoding, screen coordinate clamping, button click detection, and software arrow cursor rendering.
  - Cascaded PIC configuration unmasking Slave IRQ12 and Master IRQ2.
  - Enhanced keyboard event handling with real-time character delivery to active window.
- **Kernel Memory & Hardware Foundations (FR-06, FR-07)**:
  - Physical Memory Manager (PMM) bitmap frame allocator (`pmm.rs`) managing 23,296 physical 4 KiB frames (~91 MiB) with automated verification tests.
  - Expanded Kernel Locked Linked-List Heap to 16 MiB (`0x0020_0000` to `0x0120_0000`).
  - Interrupt Descriptor Table extended to handle Vector 44 (IRQ12 Mouse).
- **Windowing System & Desktop Environment (FR-08, FR-09, FR-10, FR-11, FR-12)**:
  - Multi-window Window Manager (`wm.rs`, `window.rs`) supporting Z-order stacking, titlebar gradient rendering, close `[X]` and minimize `[-]` buttons, titlebar mouse dragging, and window focusing.
  - Desktop Shell (`desktop.rs`) featuring an original deep slate vertical gradient wallpaper, the bottom HOLA Bar (taskbar) with launcher button `[ HOLA ]`, active window indicators with focus line, and a live system tray (RAM gauge and real-time clock).
  - Application Launcher popup menu with one-click access to Terminal, Settings, File Explorer, Diagnostics, and Power Off.
  - Native Graphical Terminal application (`terminal.rs`) rendering a live monospace text grid inside a movable window with full command history, bidirectional shell, and real-time COM1 serial mirroring.
  - Native Settings application (`settings.rs`) detailing display resolution, memory pools, hardware devices, and themes.
  - Native File Explorer application (`file_explorer.rs`) inspecting in-memory RamFS directory contents and file previews.
  - Real-time timer-driven task scheduling hooked into PIT IRQ0 timer ticks.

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

