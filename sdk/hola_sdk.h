/* HOLA OS C SDK Header (HOLA 4.0) — Freestanding x86-64 Syscall ABI */
#ifndef HOLA_SDK_H
#define HOLA_SDK_H

#include <stdint.h>
#include <stddef.h>

#define HOLA_SYS_EXIT    1
#define HOLA_SYS_WRITE   2
#define HOLA_SYS_READ    3
#define HOLA_SYS_YIELD   4
#define HOLA_SYS_GETPID  5
#define HOLA_SYS_SLEEP   6
#define HOLA_SYS_MMAP    7
#define HOLA_SYS_MUNMAP  8
#define HOLA_SYS_OPEN    9
#define HOLA_SYS_CLOSE   10
#define HOLA_SYS_WAIT    11

static inline int64_t hola_syscall3(uint64_t nr, uint64_t a1, uint64_t a2, uint64_t a3) {
    int64_t ret;
    __asm__ volatile (
        "syscall"
        : "=a"(ret)
        : "a"(nr), "D"(a1), "S"(a2), "d"(a3)
        : "rcx", "r11", "memory"
    );
    return ret;
}

static inline int64_t hola_write(uint64_t fd, const void *buf, size_t len) {
    return hola_syscall3(HOLA_SYS_WRITE, fd, (uint64_t)buf, (uint64_t)len);
}

static inline int64_t hola_read(uint64_t fd, void *buf, size_t len) {
    return hola_syscall3(HOLA_SYS_READ, fd, (uint64_t)buf, (uint64_t)len);
}

static inline int64_t hola_open(const char *path, size_t len, uint64_t flags) {
    return hola_syscall3(HOLA_SYS_OPEN, (uint64_t)path, (uint64_t)len, flags);
}

static inline int64_t hola_close(uint64_t fd) {
    return hola_syscall3(HOLA_SYS_CLOSE, fd, 0, 0);
}

static inline int64_t hola_getpid(void) {
    return hola_syscall3(HOLA_SYS_GETPID, 0, 0, 0);
}

static inline void hola_yield(void) {
    hola_syscall3(HOLA_SYS_YIELD, 0, 0, 0);
}

static inline void hola_exit(int code) {
    hola_syscall3(HOLA_SYS_EXIT, (uint64_t)code, 0, 0);
    for (;;) { __asm__ volatile("hlt"); }
}

#endif /* HOLA_SDK_H */
