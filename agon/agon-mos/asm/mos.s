; MOS API wrappers for ADL-mode (24-bit) programs, target ez80-agon-mos.
;
; ADL C ABI of the (e)Z80 LLVM backend: arguments on the stack in 3-byte slots
; (narrower values are promoted), caller pops; results in HL (24-bit) or A
; (8-bit). IX is callee-saved. Startup code, exit and the runtime helpers come
; from AgDev's libagon.a.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

	; void agon_putchar(uint8_t c)   -- VDU output (RST 10h)
	.section .text.agon_putchar,"ax",@progbits
	.global	_agon_putchar
_agon_putchar:
	ld	iy, 0
	add	iy, sp
	ld	a, (iy + 3)
	rst.lil	0x10
	ret

	; void agon_write(const uint8_t *buf, uint16_t len)   -- RST 18h
	.section .text.agon_write,"ax",@progbits
	.global	_agon_write
_agon_write:
	ld	iy, 0
	add	iy, sp
	ld	hl, (iy + 3)	; buf
	ld	bc, (iy + 6)	; len (zero-extended to 24 bits by the caller)
	ld	a, b
	or	a, c
	ret	z		; len 0 would mean "until delimiter"
	xor	a, a
	rst.lil	0x18
	ret

	; uint8_t agon_getkey(void)   -- mos_getkey (0x00)
	.section .text.agon_getkey,"ax",@progbits
	.global	_agon_getkey
_agon_getkey:
	xor	a, a
	rst.lil	0x08
	ret

	; void agon_exit(int code)   -- AgDev's exit() returns to MOS
	.section .text.agon_exit,"ax",@progbits
	.global	_agon_exit
_agon_exit:
	jp	_exit
