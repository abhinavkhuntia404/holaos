ENTRY(pvh_start)

SECTIONS {
    . = 1M;

    .note.pvh : ALIGN(4) {
        KEEP(*(.note.pvh))
        KEEP(*(.note.Xen))
    }

    .boot : ALIGN(4) {
        KEEP(*(.boot))
    }

    .text : ALIGN(4096) {
        *(.text .text.*)
    }

    .rodata : ALIGN(4096) {
        *(.rodata .rodata.*)
    }

    .data : ALIGN(4096) {
        *(.data .data.*)
    }

    .bss : ALIGN(4096) {
        *(.bss .bss.*)
    }
}

