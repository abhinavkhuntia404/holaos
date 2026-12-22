# HOLA OS 5.0.0 — Release Notes (QEMU Engineering Release)

**Release Date:** 2026-12-22  
**Target Architecture:** x86-64 (`x86_64-unknown-none`)  
**Kernel Binary:** `dist/holaos-kernel-x86_64.elf`  
**SHA-256:** `6576BDE51445EAA8E5C798D4B14521D82E3EABAD3B8FE6E2CB6A8F0D4F6416F5`

---

## 1. What's New Across HOLA 1.0–5.0

- **HOLA 1.0 (Kernel Foundation)**: PVH 64-bit Long Mode boot, GDT/TSS (`IST1`), 256-gate IDT, 100 Hz PIT timer, 16 MiB kernel heap, 23,296-frame PMM, 4-level paging VMM, preemptive scheduler, Ring 3 `syscall`/`sysret` ABI, and static ELF64 loader.
- **HOLA 2.0 (Desktop OS)**: $1024 \times 768 \times 32\text{ bpp}$ double-buffered compositor, Light/Dark themes, 4 workspaces, edge snapping, window resize, clipboard (`Ctrl+C`/`Ctrl+V`), `Alt+Tab`/`Alt+F4`/`Alt+1..4` shortcuts, `HOLA Command`, and 11 built-in apps (`Terminal`, `File Explorer`, `Text Editor`, `Calculator`, `Browser`, `App Store`, `Network Manager`, `System Monitor`, `System Settings`, `Clock & Stopwatch`, `Screenshot Utility`).
- **HOLA 3.0 (Hardware & ACPI)**: RSDP/RSDT/MADT/FADT parser, MMIO Local APIC ID/version detection, ACPI S5 power-off & reset, PCI enumerator (`DeviceManager`), and real MMIO **AHCI SATA** `BlockDevice` driver (`ahci0`).
- **HOLA 4.0 (Security & SDK)**: `PBKDF2-HMAC-SHA256` user password hashing, VMM supervisor-only `0..4 GiB` isolation, capability enforcement (`CAP_FS_READ`/`CAP_FS_WRITE`) in `syscall.rs`, SHA-256 package verification in `apps_store`, `ServiceManager` (7 services), and Rust/C SDK in `sdk/`.
- **HOLA 5.0 (Release & Recovery)**: `recovery` integrity checker & auto-repair, `update` release channel & A/B slot manifest verification, and reproducible `scripts/package_dist.ps1` pipeline.

---

## 2. Build Instructions

```powershell
rustup target add x86_64-unknown-none
cargo build --package kernel --target x86_64-unknown-none --release --offline
```

Or run the full distribution & regression pipeline:
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\package_dist.ps1
```

---

## 3. Verified Test Report (QEMU)

Executed via `scripts/regression_suite.ps1` (`74` serial lines captured, **11/11 PASSED**):
- `ACPI RSDP/MADT/FADT` (`RSDP=0x000F5290`, `LAPIC=0xFEE00000 v0x14`)
- `ServiceManager` (`7` core services `Running`)
- `Capabilities` (`root (caps=0x1F)`)
- `Recovery Check` (`7 paths, 0 repaired`, `23296 free frames`, `10 devices`)
- `Update & Channel` (`HOLA OS v5.0.0 | channel=stable | active_slot=A | rollback_slot=B | integrity=OK`)
- `Pkg Install` / `Pkg Run` / `Pkg Remove` (`Hello Ring3 v1.0.0`, SHA-256 verified, `PID 3 exited with code 0`)
- `ICMP Ping` (`10.0.2.2`: `3 transmitted, 3 received`)
- `Ring3 Fault Isolation` (`#PF` terminated faulty PID 4 safely without kernel crash)
- `Kernel Diagnostics` (`diag`: `INT3`, `PMM`, `VMM`, `VFS`, `NET`, `SOCK`, `HAL`, `ELF64`, `SEC`, `C_FFI` all `PASSED`)

Additionally verified `AhciBlockDevice` against QEMU `-device ahci,id=ahci -device ide-hd`:
`ahci0: SATA port 0 active (32768 sectors / 16 MiB at ABAR 0xFEBF1000)`.

---

## 4. Supported Hardware & Known Limitations

- **Supported Target**: QEMU x86-64 (`VirtIO-Blk`, `VirtIO-Net`, `AHCI SATA`, `BGA 1024x768`, `PS/2 Keyboard/Mouse`, `COM1 UART`, `PC Speaker`).
- **Known Limitations**:
  - `nvme0` and `xhci0` are PCI discovery entries only (full NVMe, USB HID, HDA audio, and Wi-Fi drivers are not yet implemented).
  - Built-in desktop apps execute in kernel space; isolated Ring 3 execution is used for ELF64 userland binaries.
  - Physical bare-metal laptop/desktop testing, bootable ISO installer, and external security/legal audits are not yet completed.

---

## 5. Installation, Running & Upgrade

- **Windows**: Double-click `dist\run.bat` or run `.\dist\run.ps1`.
- **Linux / macOS**: Run `./dist/run.sh`.
- **Verify Checksums**: Compare `dist\CHECKSUMS.sha256` with `Get-FileHash` or `sha256sum -c`.
- **Upgrade**: Replace `dist\holaos-kernel-x86_64.elf` and run `update verify` in HOLA Terminal while keeping `dist\hola_disk.img` for persistent `/hola`, `/apps`, and `/config` state.
