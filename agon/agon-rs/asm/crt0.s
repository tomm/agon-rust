; Startup code for ez80-agon-mos programs: the MOS executable header and the entry point,
; which switches to the program's own stack, clears .bss, calls `main` and returns its result
; to MOS.
;
; MOS loads the program at RAM_START and calls its first byte in ADL mode, after checking
; the header at offset 0x40: "MOS", header version 0, 1 for ADL mode. HL holds the command
; line after the program name. MOS reads a nonzero result as an error code and prints its
; message.
;
; __agon_bss_start, __agon_bss_end and __agon_stack_top come from the linker script
; (agon.ld), which also keeps this section (.init) first.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

	.section .init,"ax",@progbits
	.global	__start
__start:
	jp	.Lstart

	.org	0x40
	.ascii	"MOS"
	.byte	0			; header version
	.byte	1			; ADL mode

.Lstart:
	push	af
	push	bc
	push	de
	push	ix
	push	iy			; MOS expects IY back
	ld	(agon_mos_sp), sp
	ld	sp, __agon_stack_top

	; Clear .bss: its first byte, then copy that zero over the rest. Writing the first
	; byte is harmless when .bss is empty: it is free memory at the end of the image.
	xor	a, a
	ld	(__agon_bss_start), a
	ld	hl, __agon_bss_end
	ld	de, __agon_bss_start + 1
	sbc	hl, de			; length - 1 (carry is clear)
	jr	c, .Lbss_done		; empty
	jr	z, .Lbss_done		; one byte
	push	hl
	pop	bc
	ld	hl, __agon_bss_start
	ldir
.Lbss_done:

	call	_main
	; fall through with main's result in HL

	; Return to MOS with HL as the result, from any stack depth.
agon_exit_hl:
	ld	sp, (agon_mos_sp)
	pop	iy
	pop	ix
	pop	de
	pop	bc
	pop	af
	ret

	; void agon_exit(int code): return to MOS with `code` as the result.
	.global	_agon_exit
_agon_exit:
	pop	hl			; return address
	pop	hl			; code
	jr	agon_exit_hl

	; MOS's stack pointer. In .data, not .bss: it is saved before .bss is cleared.
	.section .data.agon_mos_sp,"aw",@progbits
agon_mos_sp:
	.d24	0
