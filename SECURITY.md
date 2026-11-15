# Security Policy & Invariants in HOLA OS

## 1. Security Architecture & Invariants

HOLA OS is designed with defense-in-depth principles for bare-metal systems:

### 1.1 Memory Isolation & Protection
- **Hardware Paging**: Paging is permanently enforced in 64-bit Long Mode. The identity map covers physical RAM and memory-mapped hardware devices.
- **Interrupt Stack Table Isolation (IST 1)**: Vector 8 (`#DF`, Double Fault) operates on a dedicated 16 KiB stack isolated from the main kernel thread stack. This guarantees that stack overflow bugs in Ring 0 cannot compromise the CPU or cause uncontrollable triple faults.
- **Kernel Heap Bounds**: Dynamic allocations are bounded strictly to the designated 4 MiB region (`0x0020_0000` to `0x0060_0000`). Allocations outside these bounds panic immediately rather than corrupting memory.

### 1.2 Privilege Boundaries (Ring 0 / Ring 3)
- **Fast Syscall Control**: The `syscall`/`sysret` mechanism is governed by the `IA32_STAR`, `IA32_LSTAR`, and `IA32_FMASK` Model-Specific Registers.
- **Atomic Flag Masking**: `IA32_FMASK` is configured to mask `IF` (Interrupt Flag) upon `syscall` entry, ensuring atomic transition to Ring 0 before the kernel can be preempted.

---

## 2. Reporting Vulnerabilities

If you identify a security issue, vulnerability, or architectural defect:

1. **Do not create a public issue**.
2. Document the exact reproduction steps, faulting register state (`RIP`, `RSP`, `CR2`, `CR3`), and QEMU configuration.
3. Submit the report privately to the systems engineering maintainers.

