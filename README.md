# HOLA OS (1.0–5.0) — Independent Bare-Metal x86-64 Operating System

[![Rust Target](https://img.shields.io/badge/target-x86__64--unknown--none-blue.svg)](https://www.rust-lang.org/)
[![Architecture](https://img.shields.io/badge/arch-x86__64%20Long%20Mode-2563EB.svg)](#architecture)
[![QEMU](https://img.shields.io/badge/qemu-PVH%20%2B%20VirtIO-purple.svg)](https://www.qemu.org/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green.svg)](LICENSE)

**HOLA OS** (*Human-Oriented Learning Architecture*) is an independent, bare-metal **x86-64** desktop operating system written from scratch in **Rust**, **Assembly**, and **freestanding C**. It is not a Linux distribution or a skin—it boots directly into 64-bit Long Mode with its own kernel, 4-level paging VMM, preemptive scheduler, Ring 3 user mode, FAT32 filesystem, TCP/IP network stack, window manager, and 9 native graphical applications.

![HOLA OS Desktop](dist/desktop_hola_1_0.png)

---

## Quick Start (Run in QEMU)

No compiler required to run the pre-built release in `dist/`:

- **Windows (PowerShell)**:
  ```powershell
  .\dist\run.ps1
  ```
- **Windows (Command Prompt / Double-Click)**:
  ```bat
  dist\run.bat
  ```
- **Linux / macOS**:
  ```bash
  qemu-system-x86_64 -kernel dist/holaos-kernel-x86_64.elf -netdev user,id=net0 -device virtio-net-pci,netdev=net0 -serial stdio
  ```
- **Complete Manual**: See [`dist/HOLA_OS_User_Guide.pdf`](dist/HOLA_OS_User_Guide.pdf) for a full walkthrough of every app, shortcut, and terminal command.

---

## What's Included in HOLA OS 2.0

### Core Kernel & Isolation
- **64-bit PVH Boot & CPU**: Direct PVH boot (`boot.s`), GDT, TSS (IST1 double-fault stack), 256-gate IDT, 100 Hz Intel 8254 PIT timer, and COM1 16550A UART telemetry.
- **Memory Management**: 4-level x86-64 paging VMM (`PML4`, `PDPT`, `PD`, `PT`) with per-process `AddressSpace` isolation, 4 KiB Bitmap PMM (23,296 frames / 91 MiB), and 16 MiB locked kernel heap.
- **Preemptive Multitasking & Ring 3**: Timer-driven preemptive scheduler, fast `syscall` / `sysret` ABI with user-pointer validation, static **ELF64 loader**, and hardware fault isolation (`#PF`, `#GP`, `#UD`, `#DE`).

### Storage, Networking & Hardware
- **Persistent Storage**: Generic `BlockDevice` trait, **VirtIO-Blk** PCI driver, MBR partition manager, 64-entry LRU block cache, **FAT32** engine, and **VFS** (`/`, `/tmp`, `/dev`).
- **Native Networking**: **VirtIO-Net** PCI driver, Ethernet II, ARP, IPv4, ICMP (`ping`), UDP, TCP state machine, **DHCP** auto-config (`10.0.2.15`), **DNS** resolver, and **BSD Socket API** (`socket`, `bind`, `listen`, `connect`, `send`, `recv`, `close`).
### Hardware, Security, Services & Recovery (HOLA 3.0–5.0)
- **Hardware & ACPI**: PCI bus enumerator (AHCI `0x01:0x06`, NVMe `0x01:0x08`, USB xHCI `0x0C:0x03`, VirtIO-Blk, VirtIO-Net, BGA Display), central `DeviceManager` (10 devices), **ACPI RSDP/RSDT/MADT/FADT** parser, MMIO **Local APIC** ID/version detection, and PIT Channel 2 PC Speaker audio.
- **Security, Services & SDK**: Capability bitmask permissions (`CAP_FS_READ`, `CAP_FS_WRITE`, `CAP_NET_ACCESS`, `CAP_PROC_SPAWN`, `CAP_SYS_ADMIN`), salted user authentication (`root`/`default`), `ServiceManager` tracking 7 core OS services (`vfs_svc`, `net_svc`, `dhcp_svc`, `gui_compositor`, `notify_svc`, `telemetry_svc`, `crash_log_svc`), and Ring 3 `#![no_std]` ELF64 application SDK (`sdk/`).
- **Recovery & QA**: `recovery` integrity checker & auto-repair for `/hola`, `/apps`, `/config`, `/logs`, PMM pool, and HAL devices; panic persistence to `/logs/PANIC.LOG`; and automated QEMU serial regression suite (`scripts/regression_suite.ps1`).

### Desktop Environment & 9 Native Applications
- **Light-First Design System**: $1024 \times 768 \times 32\text{ bpp}$ double-buffered dirty-driven compositor, Light/Dark themes, Top System Bar, Floating Dock, Desktop Shortcuts, Telemetry Card (`HOLA-X64-01`), `HOLA Command` (`` ` ``), Quick Settings, Notification Centre, Login Screen, Power Menu, and System Clipboard (`Ctrl+C` / `Ctrl+V`).
- **Window Manager**: Move, bottom-right **Resize**, Left/Right **Edge Snapping**, Minimize, Maximize/Restore, Z-order focus, and **4 Workspaces** (`WS 1`–`WS 4`).
- **Built-in Applications**:
  1. `>_ HOLA Terminal` (`ls`, `cat`, `write`, `mkdir`, `rm`, `ifconfig`, `ping`, `nslookup`, `netstat`, `wget`, `pkg`, `elf_test`, `lspci`, `users`, `ask`, `copy`/`paste`, `beep`, `diag`)
  2. `# File Explorer` (FAT32 browser, disk usage bar, `+ File`, `+ Dir`, preview pane)
  3. `E Text Editor` (persistent FAT32 editing, `Save`, `Ctrl+C`/`Ctrl+V`)
  4. `C Calculator` (4×4 arithmetic grid + keyboard support)
  5. `= HOLA Browser` (live HTTP/1.0 + DNS rendering, `about:hola`, `about:network`)
  6. `+ HOLA App Store` (download/install ELF64 apps to `/apps/`, launch in Ring 3, remove)
  7. `@ Network Manager` (NIC/IP/MAC/Gateway/DNS, ARP cache, Ping, DHCP, Static IP)
  8. `~ System Monitor` (live PMM frames, heap, PIT ticks, Ring 0/Ring 3 process table)
  9. `* System Settings` (Appearance, Display, System, Input, About HOLA)

---

## Building from Source

```bash
rustup target add x86_64-unknown-none
cargo build --package kernel --target x86_64-unknown-none --release
```

Output ELF binary: `target/x86_64-unknown-none/release/kernel`

---

## Documentation
- [`ARCHITECTURE.md`](ARCHITECTURE.md) — Modular kernel & subsystem architecture
- [`BUILD.md`](BUILD.md) — Toolchain setup & compilation guide
- [`DEPLOY.md`](DEPLOY.md) — QEMU, KVM, PXE, and bare-metal deployment
- [`TESTING.md`](TESTING.md) — Acceptance & diagnostic verification
- [`dist/HOLA_OS_User_Guide.pdf`](dist/HOLA_OS_User_Guide.pdf) — Complete 8-page User & Technical Manual
