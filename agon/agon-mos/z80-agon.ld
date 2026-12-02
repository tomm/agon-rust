/*
 * Linker script for Agon MOS programs running in eZ80 Z80 mode.
 *
 * MOS loads the file at 0x040000 and runs it with MBASE = 0x04, so every
 * address in the program is a 16-bit offset into that 64 KiB segment and the
 * image starts at offset 0. The stack grows down from the top of the segment.
 */

ENTRY(__start)

MEMORY {
    SEGMENT (rwx) : ORIGIN = 0x0000, LENGTH = 0x10000
}

SECTIONS
{
    .init : { KEEP(*(.init)) } > SEGMENT
    .text : { *(.text .text.*) } > SEGMENT
    .rodata : { *(.rodata .rodata.*) } > SEGMENT
    .data : { *(.data .data.*) } > SEGMENT
    .bss (NOLOAD) : {
        __bss_start = .;
        *(.bss .bss.* COMMON)
        __bss_end = .;
    } > SEGMENT

    /DISCARD/ : { *(.comment) *(.note*) *(.llvmbc) *(.llvmcmd) }
}

__bss_size = __bss_end - __bss_start;
/* Ideally 0x0000 (first push wraps to 0xFFFE), but pushes from SP=0 misbehave
 * in the Fab Agon emulator, so give up the top two bytes. */
__stack_top = 0xFFFE;
__heap_start = __bss_end;

/* Everything lives in one 64 KiB segment: fail the link rather than let the
 * stack run into .bss. Override with -defsym=__stack_reserve=<bytes>. */
__stack_reserve = DEFINED(__stack_reserve) ? __stack_reserve : 0x800;
ASSERT(__bss_end <= __stack_top - __stack_reserve,
       "Z80-mode program too large: code + data + .bss leave less than __stack_reserve bytes of stack in the 64 KiB segment")
