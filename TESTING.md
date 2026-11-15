# HOLA OS Verification & Testing Guide

This document describes the automated testing infrastructure, interactive validation procedures, and acceptance criteria for HOLA OS.

---

## 1. Automated Testing Architecture (Headless CI)

HOLA OS incorporates an automated virtual testing mechanism using QEMU's `isa-debug-exit` virtual hardware device:

```text
+-----------------------+     I/O Port 0xF4      +-------------------------+
|  HOLA OS Kernel Main  | ---------------------> | QEMU isa-debug-exit Dev |
|  (Completed All Tests)|      Write 0x10        | (iobase=0xf4,iosize=0x4)|
+-----------------------+                        +-------------------------+
                                                              |
                                                              v
                                                   Terminates QEMU with code:
                                                   (0x10 << 1) | 1 = 0x21 (33)
```

### Running Automated Test Suite
Execute the automated test script:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/run_qemu.ps1 -Mode test -Profile release
```

- **Output Destination**: Standard Output (`-serial stdio`).
- **Display**: Disabled (`-display none`).
- **Completion Condition**: The kernel automatically executes all diagnostic suites, runs the shell test commands, and issues shutdown signal `outb(0xf4, 0x10)`.

---

## 2. Subsystem Verification Matrix

| Milestone | Subsystem | Verification Technique | Expected Result | Actual Status |
| :--- | :--- | :--- | :--- | :--- |
| **P0** | **Direct PVH Boot** | QEMU `-kernel` load via Xen ELF Note | Bootstraps 32-to-64 bit Long Mode | **PASS** |
| **P0** | **Serial Telemetry** | COM1 UART (`0x3F8`) initialization | Serial banners and telemetry emitted | **PASS** |
| **P0** | **Memory Map** | PVH `hvm_start_info` parser | 7 regions, 127 MiB usable RAM | **PASS** |
| **P0** | **GDT & TSS** | `lgdt` and `ltr` loading with IST 1 | Dedicated 16 KiB double-fault stack | **PASS** |
| **P0** | **Exception Handling** | Controlled `int3` software trap | Intercepted at RIP, resumes caller | **PASS** |
| **P0** | **Assembly Routines** | Pure ASM: `CPUID`, `RDTSC`, `CR2/CR3` | Vendor `"AuthenticAMD"`, cycle count | **PASS** |
| **P0** | **C Interoperability** | Win64 ABI FFI call & Rust callback | Adler-32 `0xBDE70A12`, status `0` | **PASS** |
| **P1** | **Heap Allocator** | `#[global_allocator]` linked-list | `Vec` & `String` dynamic alloc/free | **PASS** |
| **P1** | **Hardware Timer** | 8259 PIC remap & 8254 PIT (100 Hz) | Sequence of 5 periodic timer ticks | **PASS** |
| **P1** | **Keyboard Driver** | PS/2 scancode decoder (Set 1) | Scancode-to-ASCII translation table | **PASS** |
| **P1** | **Command Shell** | 15-command parser dispatcher | Automated & interactive execution | **PASS** |
| **P2** | **In-Memory VFS** | RamFS root mount (`ls`, `cat`, `write`)| Read built-in docs & persist notes | **PASS** |
| **P2** | **Task Scheduler** | Round-robin scheduler (`ps`, `step`) | State transitions Ready -> Terminated | **PASS** |
| **P2** | **Syscall Architecture**| MSR setup (`SCE`, `STAR`, `LSTAR`) | `sys_write` & `sys_yield` dispatch | **PASS** |

---

## 3. Interactive Shell Testing

To launch HOLA OS in an interactive serial session:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/run_qemu.ps1 -Mode interactive -Profile release
```

### Supported Interactive Commands

- `help`: Displays the comprehensive list of shell commands.
- `info`: Displays system architecture, kernel model, CPU vendor, and compiler details.
- `mem`: Inspects physical identity mapping, heap base, and heap capacity.
- `time`: Displays system uptime and cumulative PIT timer tick count.
- `ls`: Lists all files in the in-memory RamFS root directory.
- `cat <filename>`: Reads and prints the text content of a file.
- `write <filename> <content>`: Creates or overwrites a file in RamFS.
- `ps`: Inspects registered tasks, execution state, priority, and runtime ticks.
- `sched_step`: Dispatches and executes the next ready task in the round-robin queue.
- `syscall_test`: Verifies user-mode system call dispatcher infrastructure.
- `c_test`: Executes freestanding C Adler-32 checksum calculation.
- `asm_test`: Runs x86_64 CPUID and RDTSC cycle benchmark.
- `alloc_test`: Verifies dynamic memory allocation and deallocation on the kernel heap.
- `panic`: Triggers a deliberate kernel panic to verify panic telemetry and safe CPU halt.
- `exit`: Shuts down the QEMU virtual machine cleanly via port `0xf4`.

---

## 4. Panic Handler Telemetry Test

To verify failure containment, issuing the `panic` command prints the precise file, line, column, and reason to serial COM1 before halting the processor:

```text
==================== KERNEL PANIC ====================
[PANIC LOCATION] kernel\src\shell.rs:84:13
[PANIC REASON] Deliberate kernel panic triggered from HOLA OS shell!
=======================================================
[SYSTEM HALTED] Execution suspended safely.
```

