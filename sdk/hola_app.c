/* HOLA OS Sample Ring 3 C Application (HOLA 4.0 SDK) */
#include "hola_sdk.h"

void _start(void) {
    const char msg[] = "[C-SDK:RING3] Hello from HOLA C Userland!\n";
    hola_write(1, msg, sizeof(msg) - 1);
    hola_exit(0);
}
