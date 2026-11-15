# Contributing to HOLA OS

Thank you for your interest in contributing to HOLA OS. As an experimental bare-metal systems engineering project, we enforce rigorous technical standards to maintain system stability, performance, and reproducibility.

---

## 1. Core Engineering Principles

1. **Bare-Metal First (`#![no_std]`)**:
   - The kernel core must never depend on standard operating system environments (`std`).
   - Dynamic allocations must explicitly draw from `alloc` using our locked kernel heap allocator.
2. **Explicit Unsafe Boundaries**:
   - Every `unsafe` block must be accompanied by a clear safety justification comment explaining the hardware invariants assumed.
   - Avoid creating shared references (`&T`) to `static mut` data; use raw pointer address operations (`core::ptr::addr_of!` / `addr_of_mut!`).
3. **Strict Zero-Warning Policy**:
   - Code must compile with **zero warnings** and zero errors on both debug and release profiles.
4. **No Fabricated Implementations**:
   - Features must be genuine, testable bare-metal implementations. Never submit stub functions disguised as functioning subsystems.
5. **Multi-Language ABI Compliance**:
   - All FFI interfaces between Rust, C, and Assembly must explicitly document and enforce the calling convention (e.g., `extern "win64"` for Windows TCC C routines, `extern "C"` for System V AMD64 routines).

---

## 2. Development Workflow

1. **Verify Toolchains**:
   Ensure you have Rust `stable-x86_64-pc-windows-gnu` (or Linux equivalent), `x86_64-unknown-none` target, Tiny C Compiler, and QEMU installed.
2. **Implement Incrementally**:
   Keep changes small, atomic, and independently testable.
3. **Verify Locally**:
   Run the full build and automated QEMU verification suite:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/build.ps1
   powershell -ExecutionPolicy Bypass -File scripts/run_qemu.ps1 -Mode test -Profile release
   ```
4. **Commit Convention**:
   Use conventional commits:
   - `feat(arch)`: New architectural primitives or drivers
   - `fix(idt)`: Exception or interrupt fixes
   - `docs(readme)`: Documentation improvements
   - `refactor(sched)`: Code restructuring without feature alteration

---

## 3. Pull Request Checklist

Before opening a pull request, verify that:
- [ ] `scripts/build.ps1` completes successfully with zero warnings.
- [ ] `scripts/run_qemu.ps1 -Mode test -Profile release` exits cleanly with code 0.
- [ ] Architecture documentation in `ARCHITECTURE.md` is updated if new MSRs, ports, or segments are introduced.
- [ ] No unapproved host dependencies (`build.rs`) are introduced.

