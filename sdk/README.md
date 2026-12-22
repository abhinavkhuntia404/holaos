# HOLA OS Native Application SDK (4.0)

Build standalone `x86_64` Ring 3 ELF64 applications for **HOLA OS** without modifying kernel source code.

## System Call ABI (`syscall` instruction)

| Number | Name | `rdi` (arg1) | `rsi` (arg2) | `rdx` (arg3) | Return (`rax`) |
|---|---|---|---|---|---|
| `1` | `SYS_EXIT` | `exit_code` | — | — | Does not return |
| `2` | `SYS_WRITE` | `fd` (`1`=stdout, `>=3`=VFS) | `buf_ptr` | `len` | Bytes written / `-errno` |
| `3` | `SYS_READ` | `fd` (`0`=stdin, `>=3`=VFS) | `buf_ptr` | `len` | Bytes read / `-errno` |
| `4` | `SYS_YIELD` | — | — | — | `0` |
| `5` | `SYS_GETPID` | — | — | — | Current PID |
| `6` | `SYS_SLEEP` | `ticks` (10ms) | — | — | `0` |
| `7` | `SYS_MMAP` | `vaddr` (`>= 0x100000000`) | `len` | — | Mapped `vaddr` / `-ENOMEM` |
| `8` | `SYS_MUNMAP` | `vaddr` | — | — | `0` / `-EINVAL` |
| `9` | `SYS_OPEN` | `path_ptr` | `path_len` | `flags` (`1`=write, `2`=create) | File descriptor / `-ENOENT` |
| `10` | `SYS_CLOSE` | `fd` | — | — | `0` / `-EBADF` |

## Building a Native Rust App

1. Copy `sdk/hola_app_template.rs` into your project (`#![no_std]`, `#![no_main]`).
2. Compile with `--target x86_64-unknown-none` and link statically at base `0x0000_0001_0000_0000`.
3. Copy the resulting ELF64 binary into `/apps/` on your HOLA FAT32 disk and run via `pkg run` or `elf_test`.
