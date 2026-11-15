.code64
.section .text

.global asm_read_tsc
.type asm_read_tsc, @function
asm_read_tsc:
    rdtsc
    shl rdx, 32
    or  rax, rdx
    ret

.global asm_read_cr2
.type asm_read_cr2, @function
asm_read_cr2:
    mov rax, cr2
    ret

.global asm_read_cr3
.type asm_read_cr3, @function
asm_read_cr3:
    mov rax, cr3
    ret

.global asm_get_cpu_vendor
.type asm_get_cpu_vendor, @function
/* void asm_get_cpu_vendor(char *buf);
   RDI = pointer to 13-byte buffer */
asm_get_cpu_vendor:
    push rbx
    push rdi

    mov eax, 0
    cpuid

    /* CPUID leaf 0 returns:
       EBX = first 4 chars
       EDX = middle 4 chars
       ECX = last 4 chars */
    pop rdi
    mov [rdi + 0], ebx
    mov [rdi + 4], edx
    mov [rdi + 8], ecx
    mov byte ptr [rdi + 12], 0 /* Null terminator */

    pop rbx
    ret

.global asm_get_cpu_features
.type asm_get_cpu_features, @function
asm_get_cpu_features:
    push rbx
    mov eax, 1
    cpuid
    mov rax, rdx /* EDX holds standard feature flags */
    pop rbx
    ret

