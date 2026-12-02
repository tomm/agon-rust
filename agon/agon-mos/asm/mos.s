; Thin C-ABI wrappers around the MOS API for Z80-mode programs.
;
; Z80-mode C ABI of the (e)Z80 LLVM backend: all arguments on the stack,
; 2 bytes each (8-bit values are promoted), caller pops. 16-bit results in HL,
; 8-bit results in A. IX is callee-saved; everything else is scratch.
;
; MOS RST handlers are entered with RST.LIS so they run in ADL mode and work
; out of Z80 mode; 16-bit pointers are promoted with MBASE.

	; void agon_putchar(uint8_t c)   -- VDU output (RST 10h)
	.section .text.agon_putchar,"ax",@progbits
	.global	_agon_putchar
_agon_putchar:
	ld	hl, 2
	add	hl, sp
	ld	a, (hl)
	rst.lis	0x10
	ret

	; void agon_write(const uint8_t *buf, uint16_t len)   -- RST 18h
	.section .text.agon_write,"ax",@progbits
	.global	_agon_write
_agon_write:
	pop	de		; return address
	pop	hl		; buf
	pop	bc		; len
	push	bc
	push	hl
	push	de
	ld	a, b
	or	a, c
	ret	z		; len 0 would mean "until delimiter"
	rst.lis	0x18
	ret

	; uint8_t agon_getkey(void)   -- mos_getkey (0x00), waits for a key
	.section .text.agon_getkey,"ax",@progbits
	.global	_agon_getkey
_agon_getkey:
	xor	a, a
	rst.lis	0x08
	ret

	; uint8_t agon_mos_call_a(uint8_t fn)   -- generic MOS call, A in/out
	.section .text.agon_mos_call_a,"ax",@progbits
	.global	_agon_mos_call_a
_agon_mos_call_a:
	ld	hl, 2
	add	hl, sp
	ld	a, (hl)
	rst.lis	0x08
	ret

	; uint16_t agon_args(void)   -- MBASE-relative pointer to the command line
	.section .text.agon_args_ptr,"ax",@progbits
	.global	_agon_args_ptr
_agon_args_ptr:
	ld	hl, (__agon_args)
	ret
