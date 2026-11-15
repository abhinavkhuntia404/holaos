#ifndef HOLA_C_H
#define HOLA_C_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

// Function pointer for serial printing callback from C to Rust
typedef void (*serial_print_fn)(const char *str);

// C Subsystem API
uint32_t c_hola_get_version(void);
uint32_t c_hola_compute_checksum(const uint8_t *data, size_t len);
int32_t  c_hola_run_diagnostics(serial_print_fn print_fn);

#ifdef __cplusplus
}
#endif

#endif // HOLA_C_H

