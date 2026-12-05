; Bit-counting and reversal helpers for the eZ80 LLVM backend (see int.s for the contract):
; leading/trailing zeros and population count (result in A), bit and byte reversal (result
; in the operand's registers). Operands: u8 in A, u16 in HL, u24 in UHL, u32 in E:UHL, u48
; in UDE:UHL, u64 in BC:UDE:UHL. The counts give the width for 0.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

; ---- byte-loop routines ---------------------------------------------------------------

	; A = leading zero bits of the B bytes ending at HL (the top byte). Clobbers BC, HL.
	.section .text.agon_ctlz_mem,"ax",@progbits
agon_ctlz_mem:
	xor	a, a
.Lctlz_byte:
	ld	c, (hl)
	dec	hl
	inc	c
	dec	c
	jr	nz, .Lctlz_bit
	add	a, 8
	djnz	.Lctlz_byte
	ret
.Lctlz_bit:
	sla	c
	ret	c
	inc	a
	jr	.Lctlz_bit

	; A = trailing zero bits of the B bytes from HL (the low byte). Clobbers BC, HL.
	.section .text.agon_cttz_mem,"ax",@progbits
agon_cttz_mem:
	xor	a, a
.Lcttz_byte:
	ld	c, (hl)
	inc	hl
	inc	c
	dec	c
	jr	nz, .Lcttz_bit
	add	a, 8
	djnz	.Lcttz_byte
	ret
.Lcttz_bit:
	rr	c
	ret	c
	inc	a
	jr	.Lcttz_bit

	; A = set bits in the B bytes from HL. Clobbers BC, HL.
	.section .text.agon_popcnt_mem,"ax",@progbits
agon_popcnt_mem:
	xor	a, a
.Lpopcnt_byte:
	ld	c, (hl)
	inc	hl
.Lpopcnt_bit:
	srl	c
	adc	a, 0
	inc	c
	dec	c
	jr	nz, .Lpopcnt_bit
	djnz	.Lpopcnt_byte
	ret

	; Reverse the bits of the B bytes from HL. Clobbers AF, BC, DE, HL.
	.section .text.agon_bitrev_mem,"ax",@progbits
agon_bitrev_mem:
	push	hl
	push	bc
.Lbitrev_byte:
	ld	c, (hl)
	ld	d, 8
.Lbitrev_bit:
	srl	c
	rla
	dec	d
	jr	nz, .Lbitrev_bit
	ld	(hl), a
	inc	hl
	djnz	.Lbitrev_byte
	pop	bc
	pop	hl
	; fall through: then reverse the byte order

	; Reverse the order of the B bytes from HL. Clobbers AF, BC, DE, HL.
agon_bswap_mem:
	ld	de, 0
	ld	e, b
	dec	de
	ex	de, hl
	add	hl, de			; the top byte
	ex	de, hl
	srl	b			; swaps
	ret	z
.Lbswap_loop:
	ld	a, (de)
	ld	c, (hl)
	ld	(hl), a
	ld	a, c
	ld	(de), a
	inc	hl
	dec	de
	djnz	.Lbswap_loop
	ret

; ---- helpers --------------------------------------------------------------------------

	; A = count of the n-byte operand: push it (regs: 1 = A, 2 = UHL, 3 = UDE:UHL, 4 =
	; BC:UDE:UHL), then BC, so that it starts at SP + 3; the routine gets HL = its byte at
	; `off` (the low or the top byte) and B = n.
	.macro	COUNT name, routine, n, regs, off
	.section .text.\name,"ax",@progbits
	.global	\name
\name:
	.if	\regs == 1
	push	hl
	ld	l, a
	push	hl
	.elseif	\regs == 2
	push	hl
	.elseif	\regs == 3
	push	de
	push	hl
	.else
	push	bc
	push	de
	push	hl
	.endif
	push	bc
	ld	hl, \off
	add	hl, sp
	ld	b, \n
	call	\routine
	pop	bc
	.if	\regs == 1
	pop	hl
	pop	hl
	.elseif	\regs == 2
	pop	hl
	.elseif	\regs == 3
	pop	hl
	pop	de
	.else
	pop	hl
	pop	de
	pop	bc
	.endif
	ret
	.endm

	; Reverse the n-byte operand in UHL, UDE:UHL or BC:UDE:UHL in place on the stack.
	.macro	REVERSE name, routine, n
	.section .text.\name,"ax",@progbits
	.global	\name
\name:
	push	af
	push	bc
	push	de
	push	hl
	ld	hl, 0
	add	hl, sp
	ld	b, \n
	call	\routine
	pop	hl
	pop	de
	pop	bc
	pop	af
	ret
	.endm

	COUNT	__bctlz, agon_ctlz_mem, 1, 1, 3
	COUNT	__sctlz, agon_ctlz_mem, 2, 2, 4
	COUNT	__ictlz, agon_ctlz_mem, 3, 2, 5
	COUNT	__lctlz, agon_ctlz_mem, 4, 3, 6
	COUNT	__i48ctlz, agon_ctlz_mem, 6, 3, 8
	COUNT	__llctlz, agon_ctlz_mem, 8, 4, 10

	COUNT	__bcttz, agon_cttz_mem, 1, 1, 3
	COUNT	__scttz, agon_cttz_mem, 2, 2, 3
	COUNT	__icttz, agon_cttz_mem, 3, 2, 3
	COUNT	__lcttz, agon_cttz_mem, 4, 3, 3
	COUNT	__i48cttz, agon_cttz_mem, 6, 3, 3
	COUNT	__llcttz, agon_cttz_mem, 8, 4, 3

	COUNT	__bpopcnt, agon_popcnt_mem, 1, 1, 3
	COUNT	__spopcnt, agon_popcnt_mem, 2, 2, 3
	COUNT	__ipopcnt, agon_popcnt_mem, 3, 2, 3
	COUNT	__lpopcnt, agon_popcnt_mem, 4, 3, 3
	COUNT	__i48popcnt, agon_popcnt_mem, 6, 3, 3
	COUNT	__llpopcnt, agon_popcnt_mem, 8, 4, 3

	; A = A with its bits reversed
	.section .text.__bbitrev,"ax",@progbits
	.global	__bbitrev
__bbitrev:
	push	bc
	ld	c, a
	ld	b, 8
.Lbbitrev_loop:
	srl	c
	rla
	djnz	.Lbbitrev_loop
	pop	bc
	ret

	REVERSE	__sbitrev, agon_bitrev_mem, 2
	REVERSE	__ibitrev, agon_bitrev_mem, 3
	REVERSE	__lbitrev, agon_bitrev_mem, 4
	REVERSE	__i48bitrev, agon_bitrev_mem, 6
	REVERSE	__llbitrev, agon_bitrev_mem, 8
	REVERSE	__lbswap, agon_bswap_mem, 4
	REVERSE	__i48bswap, agon_bswap_mem, 6
	REVERSE	__llbswap, agon_bswap_mem, 8
