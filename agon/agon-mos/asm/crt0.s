; Agon MOS startup code for programs running in eZ80 "Z80 mode".
;
; MOS loads the binary at 0x040000, sees the header at offset 0x40 with the
; Z80-mode flag, sets MBASE to the segment (0x04) and enters at offset 0 with
; CALL.IS, so all code here runs with 16-bit, MBASE-relative addresses and we
; return to MOS with RET.LIS. On entry HL holds the 16-bit (MBASE-relative)
; pointer to the command line arguments. SPS is undefined on entry.
;
; Assembled with: ez80-none-elf-as -march=ez80

	; Where MOS loads Z80-mode programs (MBASE = 0x04).
	.equ	SEGMENT_BASE, 0x40000

	.section .init,"ax",@progbits
	.global	__start
__start:
	jp	__crt_start

	; MOS executable header must be at offset 0x40.
	.org	0x40
	.ascii	"MOS"
	.byte	0		; header version
	.byte	0		; 0 = Z80 mode, 1 = ADL mode

__crt_start:
	ld	(__crt_saved_sp), sp
	; MOS needs the full 24-bit IY back (Z80-mode 16-bit loads zero IYU), so
	; save IX/IY with long (.LIL) accesses to absolute addresses.
	ld.lil	(SEGMENT_BASE + __crt_saved_ix), ix
	ld.lil	(SEGMENT_BASE + __crt_saved_iy), iy
	ld	sp, __stack_top
	ld	(__agon_args), hl

	; Zero .bss
	ld	hl, __bss_start
	ld	bc, __bss_size
	ld	a, b
	or	a, c
	jr	z, 1f
	ld	(hl), 0
	dec	bc
	ld	a, b
	or	a, c
	jr	z, 1f
	ld	de, __bss_start + 1
	ldir
1:
	; int main(void) -- the 16-bit return value is the MOS error code.
	call	_main
	; fall through with the exit code in HL

__crt_exit:
	ld.lil	ix, (SEGMENT_BASE + __crt_saved_ix)
	ld.lil	iy, (SEGMENT_BASE + __crt_saved_iy)
	ld	sp, (__crt_saved_sp)
	ret.lis		; Z80-mode programs must return to MOS with RET.LIS

	; void agon_exit(int code) -- return to MOS from anywhere.
	.section .text.agon_exit,"ax",@progbits
	.global	_agon_exit
_agon_exit:
	pop	de		; discard return address
	pop	hl		; code
	jp	__crt_exit	; absolute: __crt_exit is in another section

	; In .data (not .bss) because they are written before .bss is zeroed.
	.section .data,"aw",@progbits
__crt_saved_sp:
	.word	0
__crt_saved_ix:
	.byte	0, 0, 0
__crt_saved_iy:
	.byte	0, 0, 0
	.global	__agon_args
__agon_args:
	.word	0
