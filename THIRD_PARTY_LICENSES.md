# Third-Party Licenses — HOLA OS

HOLA OS is an independent bare-metal operating system written from scratch in Rust, C, and Assembly.
The kernel uses minimal external dependencies:

| Dependency | Version | License | Usage |
|---|---|---|---|
| `spin` | `0.9` | MIT | Spinlock & `Once` synchronization primitives in `#![no_std]` kernel |

All other kernel, driver, filesystem, networking, window manager, and application code is original to HOLA OS (`MIT OR Apache-2.0`).
