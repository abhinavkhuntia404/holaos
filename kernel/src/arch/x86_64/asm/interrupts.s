.code64
.section .text

.macro ISR_NO_ERR_CODE vec
.global isr_\vec
.type isr_\vec, @function
isr_\vec:
    push 0          /* Dummy error code */
    push \vec       /* Interrupt vector */
    jmp isr_common_stub
.endm

.macro ISR_ERR_CODE vec
.global isr_\vec
.type isr_\vec, @function
isr_\vec:
    /* Error code already pushed by CPU */
    push \vec       /* Interrupt vector */
    jmp isr_common_stub
.endm

/* CPU Exceptions */
ISR_NO_ERR_CODE 0   /* #DE Divide-by-zero */
ISR_NO_ERR_CODE 3   /* #BP Breakpoint */
ISR_NO_ERR_CODE 6   /* #UD Invalid Opcode */
ISR_ERR_CODE    8   /* #DF Double Fault */
ISR_ERR_CODE    13  /* #GP General Protection Fault */
ISR_ERR_CODE    14  /* #PF Page Fault */

/* Hardware IRQs (32..47) */
ISR_NO_ERR_CODE 32  /* IRQ0: PIT Timer */
ISR_NO_ERR_CODE 33  /* IRQ1: PS/2 Keyboard */
ISR_NO_ERR_CODE 44  /* IRQ12: PS/2 Mouse */

.extern rust_interrupt_handler

isr_common_stub:
    /* Save all 15 General Purpose Registers */
    push r15
    push r14
    push r13
    push r12
    push r11
    push r10
    push r9
    push r8
    push rbp
    push rdi
    push rsi
    push rdx
    push rcx
    push rbx
    push rax

    /* RDI = pointer to CPU context frame (RSP) */
    mov rdi, rsp

    /* Ensure 16-byte stack alignment for C/Rust ABI */
    mov rbp, rsp
    and rsp, -16

    call rust_interrupt_handler

    /* Restore stack and registers */
    mov rsp, rbp

    pop rax
    pop rbx
    pop rcx
    pop rdx
    pop rsi
    pop rdi
    pop rbp
    pop r8
    pop r9
    pop r10
    pop r11
    pop r12
    pop r13
    pop r14
    pop r15

    /* Remove vector number and error code */
    add rsp, 16

    iretq

/* ------------------------------------------------------------------------- */
/* Fast Syscall Entry (IA32_LSTAR)                                           */
/* ------------------------------------------------------------------------- */
.global syscall_entry
.extern rust_syscall_handler
syscall_entry:
    mov [user_saved_rsp], rsp
    mov rsp, offset kernel_syscall_stack_top

    push qword ptr [user_saved_rsp]
    push r11
    push rcx
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15

    mov r8, r10     /* arg4 (from R10) */
    mov rcx, rdx    /* arg3 (from RDX) */
    mov rdx, rsi    /* arg2 (from RSI) */
    mov rsi, rdi    /* arg1 (from RDI) */
    mov rdi, rax    /* syscall_nr (from RAX) */

    call rust_syscall_handler

    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    pop rcx
    pop r11
    pop rsp

    sysretq

.section .bss, "aw", @nobits
.align 16
.global user_saved_rsp
user_saved_rsp:
    .quad 0
kernel_syscall_stack:
    .skip 16384
.global kernel_syscall_stack_top
kernel_syscall_stack_top:


