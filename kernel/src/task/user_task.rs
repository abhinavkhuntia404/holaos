//! HOLA OS User Task Generators & Test Binaries
//! Pre-assembled x86-64 machine code for Ring 3 user execution and fault isolation tests.

#![allow(dead_code)]

use crate::memory::vmm::USER_SPACE_START;

/// Return machine code for a well-behaved Ring 3 user process
/// 1. Calls SYS_WRITE (stdout) to announce itself from Ring 3
/// 2. Performs arithmetic computation
/// 3. Calls SYS_EXIT (0) to exit cleanly
pub fn get_sample_user_process_code() -> [u8; 128] {
    let mut code = [0x90u8; 128]; // NOP sled

    // 1. mov rax, 2 (SYS_WRITE)
    // 48 c7 c0 02 00 00 00
    code[0] = 0x48; code[1] = 0xC7; code[2] = 0xC0; code[3] = 0x02; code[4] = 0x00; code[5] = 0x00; code[6] = 0x00;

    // 2. mov rdi, 1 (stdout)
    // 48 c7 c7 01 00 00 00
    code[7] = 0x48; code[8] = 0xC7; code[9] = 0xC7; code[10] = 0x01; code[11] = 0x00; code[12] = 0x00; code[13] = 0x00;

    // 3. mov rsi, USER_SPACE_START + 0x40 (pointer to string)
    // 48 be 40 00 00 00 01 00 00 00
    let str_addr = USER_SPACE_START + 0x40;
    code[14] = 0x48; code[15] = 0xBE;
    code[16..24].copy_from_slice(&str_addr.to_le_bytes());

    // 4. mov rdx, 36 (message length)
    // 48 c7 c2 24 00 00 00
    code[24] = 0x48; code[25] = 0xC7; code[26] = 0xC2; code[27] = 0x24; code[28] = 0x00; code[29] = 0x00; code[30] = 0x00;

    // 5. syscall (SYS_WRITE)
    // 0f 05
    code[31] = 0x0F; code[32] = 0x05;

    // 6. mov rax, 1 (SYS_EXIT)
    // 48 c7 c0 01 00 00 00
    code[33] = 0x48; code[34] = 0xC7; code[35] = 0xC0; code[36] = 0x01; code[37] = 0x00; code[38] = 0x00; code[39] = 0x00;

    // 7. xor rdi, rdi (status 0)
    // 48 31 ff
    code[40] = 0x48; code[41] = 0x31; code[42] = 0xFF;

    // 8. syscall (SYS_EXIT)
    // 0f 05
    code[43] = 0x0F; code[44] = 0x05;

    // Embed Message String at offset 0x40 (36 bytes)
    let msg = b"[USERLAND:RING3] Hello from User Mode!\n";
    code[0x40..(0x40 + msg.len())].copy_from_slice(msg);

    code
}

/// Return machine code for a user process that attempts an illegal write to kernel memory (< 4GB)
/// Demonstrates hardware Page Fault (#PF) isolation
pub fn get_page_fault_user_code() -> [u8; 32] {
    let mut code = [0x90u8; 32];
    // mov rax, 0x0010_0000 (Protected Kernel Memory Address)
    // 48 c7 c0 00 00 10 00
    code[0] = 0x48; code[1] = 0xC7; code[2] = 0xC0; code[3] = 0x00; code[4] = 0x00; code[5] = 0x10; code[6] = 0x00;

    // mov byte ptr [rax], 0xFF (Triggers immediate hardware #PF!)
    // c6 00 ff
    code[7] = 0xC6; code[8] = 0x00; code[9] = 0xFF;
    code
}

/// Return machine code that triggers Divide-by-Zero (#DE) in user mode
pub fn get_div_zero_user_code() -> [u8; 16] {
    let mut code = [0x90u8; 16];
    // xor ecx, ecx (31 c9)
    code[0] = 0x31; code[1] = 0xC9;
    // div ecx (f7 f1)
    code[2] = 0xF7; code[3] = 0xF1;
    code
}

