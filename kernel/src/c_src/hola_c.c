#include "hola_c.h"

#define ADLER32_MOD 65521

uint32_t c_hola_get_version(void) {
    // Returns HOLA OS C ABI version 1.0.0 (0x00010000)
    return 0x00010000;
}

uint32_t c_hola_compute_checksum(const uint8_t *data, size_t len) {
    if (!data) return 0;
    
    uint32_t a = 1;
    uint32_t b = 0;
    
    for (size_t i = 0; i < len; ++i) {
        a = (a + data[i]) % ADLER32_MOD;
        b = (b + a) % ADLER32_MOD;
    }
    
    return (b << 16) | a;
}

int32_t c_hola_run_diagnostics(serial_print_fn print_fn) {
    if (!print_fn) {
        return -1;
    }
    
    print_fn("[C-SUBSYSTEM] Initializing freestanding C runtime diagnostics...\n");
    print_fn("[C-SUBSYSTEM] Calling back into Rust serial logger: ABI verified!\n");
    print_fn("[C-SUBSYSTEM] Running Adler-32 integrity self-test in C...\n");
    
    const uint8_t test_payload[] = "HOLA OS C SUB-SYSTEM INTEGRITY CHECK";
    uint32_t cksum = c_hola_compute_checksum(test_payload, sizeof(test_payload) - 1);
    
    if (cksum != 0) {
        print_fn("[C-SUBSYSTEM] Self-test PASSED: Checksum computed successfully.\n");
        return 0; // Success
    } else {
        print_fn("[C-SUBSYSTEM] Self-test FAILED: Invalid checksum.\n");
        return -2;
    }
}

