.section .note.Xen, "a", @note
.align 4
.long 2f - 1f
.long 4f - 3f
.long 18
1: .asciz "Xen"
2: .align 4
3: .long pvh_start
4: .align 4

.section .boot, "ax"
.code32
.global pvh_start
pvh_start:
    cli
    cld

    /* Save EBX (pointer to hvm_start_info) in EDI */
    mov edi, ebx

    /* PML4[0] = PDPT | 0x03 */
    mov eax, offset boot_pdpt
    or eax, 0x03
    mov [boot_pml4], eax

    /* PDPT[0..3] = boot_pd0..3 | 0x03 (Maps full 4GB physical space) */
    mov eax, offset boot_pd0
    or eax, 0x03
    mov [boot_pdpt], eax

    mov eax, offset boot_pd0 + 4096
    or eax, 0x03
    mov [boot_pdpt + 8], eax

    mov eax, offset boot_pd0 + 8192
    or eax, 0x03
    mov [boot_pdpt + 16], eax

    mov eax, offset boot_pd0 + 12288
    or eax, 0x03
    mov [boot_pdpt + 24], eax

    /* Identity map first 4GB with 2MB huge pages (2048 entries * 2MB = 4096MB) */
    xor ecx, ecx
1:
    mov eax, 0x200000
    mul ecx
    or eax, 0x83
    mov [boot_pd0 + ecx * 8], eax
    mov [boot_pd0 + ecx * 8 + 4], edx
    inc ecx
    cmp ecx, 2048
    jne 1b

    /* Load CR3 */
    mov eax, offset boot_pml4
    mov cr3, eax

    /* Enable PAE in CR4 (bit 5) */
    mov eax, cr4
    or eax, 0x20
    mov cr4, eax

    /* Enable Long Mode in EFER MSR (0xC0000080, bit 8) */
    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr

    /* Enable Paging in CR0 (bit 31 and bit 0) */
    mov eax, cr0
    or eax, 0x80000001
    mov cr0, eax

    /* Load 64-bit GDT */
    lgdt [gdt64_ptr]

    /* Long jump to 64-bit long mode */
    ljmp 0x08, offset long_mode_start

.code64
long_mode_start:
    /* Load 64-bit data segment selectors */
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax

    /* Set up boot stack */
    mov rsp, offset boot_stack_top

    /* Call Rust entry point (RDI contains hvm_start_info) */
    call kernel_main

.halt:
    cli
    hlt
    jmp .halt

.section .bss, "aw", @nobits
.align 4096
boot_pml4:
    .skip 4096
boot_pdpt:
    .skip 4096
boot_pd0:
    .skip 16384
boot_stack_bottom:
    .skip 65536
boot_stack_top:

.section .rodata, "a"
.align 8
gdt64:
    .quad 0x0000000000000000
    .quad 0x00AF9A000000FFFF
    .quad 0x00CF92000000FFFF
gdt64_end:

gdt64_ptr:
    .word gdt64_end - gdt64 - 1
    .quad gdt64

