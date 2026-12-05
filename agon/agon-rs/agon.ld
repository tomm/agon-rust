/* Linker script for ez80-agon-mos programs (the target passes -Tagon.ld; build.rs puts this
   file on the link search path).

   MOS loads the program at RAM_START and runs it from its first byte; RAM_START and
   RAM_SIZE come from the target's link arguments (--defsym). The startup code (asm/crt0.s,
   section .init) comes first: it holds the MOS header at offset 0x40. .bss follows the
   image and is cleared by the startup code; the heap runs from its end towards the stack,
   which starts at the top of the program's RAM. */

ENTRY(__start)

SECTIONS
{
    . = RAM_START;

    .text : {
        KEEP(*(.init))
        *(.text .text.*)
    }

    .rodata : { *(.rodata .rodata.*) }

    .data : { *(.data .data.*) }

    .bss (NOLOAD) : {
        __agon_bss_start = .;
        *(.bss .bss.* COMMON)
        __agon_bss_end = .;
    }
}

__agon_stack_top = RAM_START + RAM_SIZE;

/* For agon::heap (Rust names agon_heap_start and agon_heap_end). */
_agon_heap_start = __agon_bss_end;
_agon_heap_end = __agon_stack_top;
