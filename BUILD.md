# HOLA OS Reproducible Build Guide

This document describes the environment, prerequisites, and build steps necessary to compile HOLA OS from source into a bootable `x86_64` bare-metal kernel.

---

## 1. Prerequisites & Host Environment

HOLA OS is designed to be built in an offline-capable, reproducible manner on **Windows 11 / 10** or Linux hosts.

### 1.1 Required Toolchains
1. **Rust Toolchain**:
   - Channel: `stable` (v1.80+ or v1.100+).
   - Default Host Toolchain: `stable-x86_64-pc-windows-gnu` (recommended on Windows to avoid MSVC SDK dependency).
   - Bare-Metal Target: `x86_64-unknown-none`.
   - Component: `llvm-tools-preview` (provides `llvm-ar`, `llvm-objdump`, `rust-lld`).
2. **C Compiler**:
   - Tiny C Compiler (`tcc.exe` v0.9.27) or GNU GCC / Clang.
   - Emits freestanding 64-bit ELF object files (`elf64-x86-64`).
3. **Archiver**:
   - `llvm-ar.exe` (bundled in rustlib) or GNU `ar`.
4. **Virtual Machine**:
   - QEMU (`qemu-system-x86_64.exe` v8.0+ or v9.1+).

---

## 2. Automated One-Click Build

The simplest and most reliable method to build HOLA OS is using the automated PowerShell build script:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build.ps1
```

To build a debug profile binary instead of release:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/build.ps1 -Release:$false
```

---

## 3. Manual Step-by-Step Build Procedure

If executing the individual compilation stages manually, follow these four steps:

### Step 1: Ensure Target Directory Exists
```powershell
if (-not (Test-Path "target")) { New-Item -ItemType Directory -Path "target" }
```

### Step 2: Compile Freestanding C Subsystem
Compile `kernel/src/c_src/hola_c.c` into a 64-bit object file:
```powershell
& "C:\Users\victus\tcc\tcc\tcc.exe" -c kernel/src/c_src/hola_c.c -o target/hola_c.o
```

### Step 3: Package into Static Archive
Package `target/hola_c.o` into `target/libcpart.a`:
```powershell
& "C:\Users\victus\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\llvm-ar.exe" rcs target/libcpart.a target/hola_c.o
```

### Step 4: Compile Rust Kernel with Linker Script
Build the kernel using Cargo for the bare-metal target:
```powershell
& "C:\Users\victus\.cargo\bin\cargo.exe" build --package kernel --target x86_64-unknown-none --release --offline
```

The resulting bootable kernel will be located at:
`target/x86_64-unknown-none/release/kernel`

---

## 4. Architectural Linker Configuration

Cargo automatically applies link-time flags defined in [.cargo/config.toml](file:///c:/Users/victus/holaos/.cargo/config.toml):

```toml
[target.x86_64-unknown-none]
rustflags = [
    "-C", "link-arg=-Tkernel/linker.ld",
    "-C", "link-arg=-no-pie",
    "-C", "relocation-model=static",
    "-C", "link-arg=target/libcpart.a"
]
```

- `-Tkernel/linker.ld`: Links the kernel at physical address `1 MiB` (`0x0010_0000`).
- `-no-pie` & `relocation-model=static`: Disables position-independent code generation, ensuring 32-bit absolute relocations in the bootstrap stub resolve cleanly.
- `target/libcpart.a`: Statically links the compiled freestanding C routines into the final ELF binary.

---

## 5. Troubleshooting & Known Platform Constraints

### 5.1 Windows Smart App Control (SAC) / Code Integrity Policy
- **Symptom**: `could not execute process build_script_build: An Application Control policy has blocked this file (os error 4551)`.
- **Root Cause**: Windows 11 Smart App Control blocks newly generated host `.exe` files created in temporary folders during `cargo build`.
- **Resolution**: HOLA OS avoids host `build.rs` dependencies entirely. All C and Assembly routines are built with pre-installed freestanding tools (`tcc`, `llvm-ar`) and linked as static objects.

### 5.2 Missing `link.exe` (MSVC Linker)
- **Symptom**: `error: linker link.exe not found`.
- **Root Cause**: The host Rust toolchain defaulted to `x86_64-pc-windows-msvc` without Visual Studio installed.
- **Resolution**: Switch the host toolchain to `stable-x86_64-pc-windows-gnu`:
  ```powershell
  rustup default stable-x86_64-pc-windows-gnu
  ```

