; Integer runtime helpers ("libcalls") required by the (e)Z80 LLVM backend when
; generating 16-bit (Z80 mode) code. Written from scratch for Z80 mode; the
; names and register interfaces are those the backend expects (see
; Z80CallingConv.td and RuntimeLibcalls.td in the CE-Programming LLVM fork).
;
; Conventions (16-bit mode):
;   i8 helpers    : operands in A/B/C as noted, result in A
;   i16 helpers   : HL op BC -> HL (shift count in C)
;   i32 helpers   : DE:HL op IY:BC -> DE:HL   (high:low)
;   i32 shifts    : IY:BC shifted by A -> DE:HL
;   i32 compares  : DE:HL cmp IY:BC -> flags
; Every register other than the result (and F) must be preserved.
;
; Each helper is in its own section so unused ones are garbage collected.
; Division by zero is undefined (Rust checks for it before dividing).
;
; Assembled with: ez80-none-elf-as -march=ez80

;----------------------------------------------------------------------------
; 8-bit
;----------------------------------------------------------------------------

	; A = B * C (low 8 bits)
	.section .text.__bmulu,"ax",@progbits
	.global	__bmulu
__bmulu:
	push	bc
	mlt	bc
	ld	a, c
	pop	bc
	ret

	; A = A << B
	.section .text.__bshl,"ax",@progbits
	.global	__bshl
__bshl:
	push	bc
	inc	b
	jr	2f
1:	add	a, a
2:	djnz	1b
	pop	bc
	ret

	; A = A >> B (logical)
	.section .text.__bshru,"ax",@progbits
	.global	__bshru
__bshru:
	push	bc
	inc	b
	jr	2f
1:	srl	a
2:	djnz	1b
	pop	bc
	ret

	; A = A >> B (arithmetic)
	.section .text.__bshrs,"ax",@progbits
	.global	__bshrs
__bshrs:
	push	bc
	inc	b
	jr	2f
1:	sra	a
2:	djnz	1b
	pop	bc
	ret

	; Unsigned 8-bit divide core: A / C -> quotient in A, remainder in B.
	; Clobbers nothing else.
	.section .text.__bdivmod_core,"ax",@progbits
__bdivmod_core:
	push	de
	ld	d, a		; dividend / quotient
	ld	e, 8
	xor	a, a		; remainder
1:	sla	d
	rla
	cp	a, c
	jr	c, 2f
	sub	a, c
	inc	d
2:	dec	e
	jr	nz, 1b
	ld	b, a
	ld	a, d
	pop	de
	ret

	; A = B / C (unsigned)
	.section .text.__bdivu,"ax",@progbits
	.global	__bdivu
__bdivu:
	push	bc
	ld	a, b
	call	__bdivmod_core
	pop	bc
	ret

	; A = A % C (unsigned)
	.section .text.__bremu,"ax",@progbits
	.global	__bremu
__bremu:
	push	bc
	call	__bdivmod_core
	ld	a, b
	pop	bc
	ret

	; A = B / C (signed)
	.section .text.__bdivs,"ax",@progbits
	.global	__bdivs
__bdivs:
	push	bc
	push	de
	ld	a, b
	xor	a, c
	ld	e, a		; sign of the quotient in bit 7
	ld	a, c
	or	a, a
	jp	p, 1f
	neg
	ld	c, a
1:	ld	a, b
	or	a, a
	jp	p, 2f
	neg
2:	call	__bdivmod_core
	bit	7, e
	jr	z, 3f
	neg
3:	pop	de
	pop	bc
	ret

	; A = A % C (signed; result has the sign of the dividend)
	.section .text.__brems,"ax",@progbits
	.global	__brems
__brems:
	push	bc
	push	de
	ld	e, a		; sign of the dividend in bit 7
	ld	b, a
	ld	a, c
	or	a, a
	jp	p, 1f
	neg
	ld	c, a
1:	ld	a, b
	or	a, a
	jp	p, 2f
	neg
2:	call	__bdivmod_core
	ld	a, b
	bit	7, e
	jr	z, 3f
	neg
3:	pop	de
	pop	bc
	ret

;----------------------------------------------------------------------------
; 16-bit
;----------------------------------------------------------------------------

	; HL = HL * BC (low 16 bits), using the eZ80 MLT instruction.
	.section .text.__smulu,"ax",@progbits
	.global	__smulu
__smulu:
	push	af
	push	bc
	push	de
	ld	d, c
	ld	e, h
	mlt	de		; H*C
	ld	a, e
	ld	d, b
	ld	e, l
	mlt	de		; L*B
	add	a, e		; low byte of the cross terms
	ld	b, l
	mlt	bc		; L*C
	add	a, b
	ld	h, a
	ld	l, c
	pop	de
	pop	bc
	pop	af
	ret

	; HL = HL << C
	.section .text.__sshl,"ax",@progbits
	.global	__sshl
__sshl:
	push	bc
	ld	b, c
	inc	b
	jr	2f
1:	add	hl, hl
2:	djnz	1b
	pop	bc
	ret

	; HL = HL >> C (logical)
	.section .text.__sshru,"ax",@progbits
	.global	__sshru
__sshru:
	push	bc
	ld	b, c
	inc	b
	jr	2f
1:	srl	h
	rr	l
2:	djnz	1b
	pop	bc
	ret

	; HL = HL >> C (arithmetic)
	.section .text.__sshrs,"ax",@progbits
	.global	__sshrs
__sshrs:
	push	bc
	ld	b, c
	inc	b
	jr	2f
1:	sra	h
	rr	l
2:	djnz	1b
	pop	bc
	ret

	; Unsigned 16-bit divide core: HL / BC -> quotient in HL, remainder in DE.
	; Clobbers A.
	.section .text.__sdivmod_core,"ax",@progbits
__sdivmod_core:
	ld	de, 0
	ld	a, 16
1:	add	hl, hl		; next dividend bit into carry, quotient bit 0 = 0
	ex	de, hl
	adc	hl, hl		; remainder = remainder << 1 | bit
	jr	c, 3f		; bit 16 set: certainly >= divisor
	or	a, a
	sbc	hl, bc
	jr	nc, 4f
	add	hl, bc		; did not fit: restore
	ex	de, hl
	jr	5f
3:	or	a, a
	sbc	hl, bc
4:	ex	de, hl
	inc	l		; quotient bit = 1
5:	dec	a
	jr	nz, 1b
	ret

	; HL = HL / BC (unsigned)
	.section .text.__sdivu,"ax",@progbits
	.global	__sdivu
__sdivu:
	push	af
	push	de
	call	__sdivmod_core
	pop	de
	pop	af
	ret

	; HL = HL % BC (unsigned)
	.section .text.__sremu,"ax",@progbits
	.global	__sremu
__sremu:
	push	af
	push	de
	call	__sdivmod_core
	ex	de, hl
	pop	de
	pop	af
	ret

	; HL = -HL
	.section .text.__sneg,"ax",@progbits
	.global	__sneg
__sneg:
	push	de
	ex	de, hl
	ld	hl, 0
	or	a, a
	sbc	hl, de
	pop	de
	ret

	; Signed 16-bit divide core: HL / BC. Returns quotient in HL, remainder
	; in DE, both with C semantics. Clobbers A, and BC (made positive).
	.section .text.__sdivmods_core,"ax",@progbits
__sdivmods_core:
	ld	a, h
	xor	a, b		; bit 7: sign of the quotient
	push	af
	ld	a, h		; bit 7: sign of the remainder (= dividend)
	push	af
	bit	7, b
	jr	z, 1f
	push	hl
	ld	hl, 0
	or	a, a
	sbc	hl, bc
	ld	b, h
	ld	c, l
	pop	hl
1:	bit	7, h
	call	nz, __sneg
	call	__sdivmod_core
	pop	af
	or	a, a
	jp	p, 2f
	ex	de, hl
	call	__sneg
	ex	de, hl
2:	pop	af
	or	a, a
	jp	p, 3f
	call	__sneg
3:	ret

	; HL = HL / BC (signed)
	.section .text.__sdivs,"ax",@progbits
	.global	__sdivs
__sdivs:
	push	af
	push	bc
	push	de
	call	__sdivmods_core
	pop	de
	pop	bc
	pop	af
	ret

	; HL = HL % BC (signed)
	.section .text.__srems,"ax",@progbits
	.global	__srems
__srems:
	push	af
	push	bc
	push	de
	call	__sdivmods_core
	ex	de, hl
	pop	de
	pop	bc
	pop	af
	ret

	; HL = HL & BC, HL | BC, HL ^ BC, ~HL
	.section .text.__sand,"ax",@progbits
	.global	__sand
__sand:
	push	af
	ld	a, h
	and	a, b
	ld	h, a
	ld	a, l
	and	a, c
	ld	l, a
	pop	af
	ret

	.section .text.__sor,"ax",@progbits
	.global	__sor
__sor:
	push	af
	ld	a, h
	or	a, b
	ld	h, a
	ld	a, l
	or	a, c
	ld	l, a
	pop	af
	ret

	.section .text.__sxor,"ax",@progbits
	.global	__sxor
__sxor:
	push	af
	ld	a, h
	xor	a, b
	ld	h, a
	ld	a, l
	xor	a, c
	ld	l, a
	pop	af
	ret

	.section .text.__snot,"ax",@progbits
	.global	__snot
__snot:
	push	af
	ld	a, h
	cpl
	ld	h, a
	ld	a, l
	cpl
	ld	l, a
	pop	af
	ret

;----------------------------------------------------------------------------
; 32-bit: DE:HL op IY:BC -> DE:HL
;----------------------------------------------------------------------------

	.section .text.__ladd,"ax",@progbits
	.global	__ladd
__ladd:
	push	bc
	add	hl, bc
	push	iy
	pop	bc
	ex	de, hl
	adc	hl, bc
	ex	de, hl
	pop	bc
	ret

	.section .text.__lsub,"ax",@progbits
	.global	__lsub
__lsub:
	push	bc
	or	a, a
	sbc	hl, bc
	push	iy
	pop	bc
	ex	de, hl
	sbc	hl, bc
	ex	de, hl
	pop	bc
	ret

	; DE:HL = -DE:HL
	.section .text.__lneg,"ax",@progbits
	.global	__lneg
__lneg:
	push	bc
	ld	b, h
	ld	c, l
	ld	hl, 0
	or	a, a
	sbc	hl, bc
	push	hl
	ld	b, d
	ld	c, e
	ld	hl, 0
	sbc	hl, bc
	ex	de, hl
	pop	hl
	pop	bc
	ret

	.section .text.__land,"ax",@progbits
	.global	__land
__land:
	push	af
	push	bc
	ld	a, l
	and	a, c
	ld	l, a
	ld	a, h
	and	a, b
	ld	h, a
	push	iy
	pop	bc
	ld	a, e
	and	a, c
	ld	e, a
	ld	a, d
	and	a, b
	ld	d, a
	pop	bc
	pop	af
	ret

	.section .text.__lor,"ax",@progbits
	.global	__lor
__lor:
	push	af
	push	bc
	ld	a, l
	or	a, c
	ld	l, a
	ld	a, h
	or	a, b
	ld	h, a
	push	iy
	pop	bc
	ld	a, e
	or	a, c
	ld	e, a
	ld	a, d
	or	a, b
	ld	d, a
	pop	bc
	pop	af
	ret

	.section .text.__lxor,"ax",@progbits
	.global	__lxor
__lxor:
	push	af
	push	bc
	ld	a, l
	xor	a, c
	ld	l, a
	ld	a, h
	xor	a, b
	ld	h, a
	push	iy
	pop	bc
	ld	a, e
	xor	a, c
	ld	e, a
	ld	a, d
	xor	a, b
	ld	d, a
	pop	bc
	pop	af
	ret

	.section .text.__lnot,"ax",@progbits
	.global	__lnot
__lnot:
	push	af
	ld	a, l
	cpl
	ld	l, a
	ld	a, h
	cpl
	ld	h, a
	ld	a, e
	cpl
	ld	e, a
	ld	a, d
	cpl
	ld	d, a
	pop	af
	ret

	; Flags of DE:HL - IY:BC (unsigned): C if less, Z if equal.
	.section .text.__lcmpu,"ax",@progbits
	.global	__lcmpu
__lcmpu:
	push	de
	push	hl
	push	bc
	push	iy
	pop	bc
	ex	de, hl
	or	a, a
	sbc	hl, bc		; compare high words
	pop	bc
	jr	nz, 1f
	pop	hl
	push	hl
	or	a, a
	sbc	hl, bc		; high words equal: compare low words
1:	pop	hl
	pop	de
	ret

	; Signed compare of DE:HL with IY:BC. Leaves S set if less, Z set if
	; equal, and P/V clear (the caller applies __setflag on overflow).
	.section .text.__lcmps,"ax",@progbits
	.global	__lcmps
__lcmps:
	push	de
	push	hl
	push	bc
	push	af
	ld	a, d
	xor	a, 0x80
	ld	d, a
	push	iy
	pop	bc
	ld	a, b
	xor	a, 0x80
	ld	b, a
	pop	af
	ex	de, hl
	or	a, a
	sbc	hl, bc		; biased high words, unsigned
	pop	bc
	jr	nz, 1f
	pop	hl
	push	hl
	or	a, a
	sbc	hl, bc
1:	ld	hl, 0
	ld	de, 0
	jr	z, 3f		; equal: 0 - 0
	jr	c, 2f
	inc	l		; greater: 1 - 0
	jr	3f
2:	inc	e		; less: 0 - 1
3:	or	a, a
	sbc	hl, de		; S/Z from the ordering, no overflow
	pop	hl
	pop	de
	ret

	; Called after a signed compare when P/V (overflow) is set: flips S.
	.section .text.__setflag,"ax",@progbits
	.global	__setflag
__setflag:
	push	hl
	push	af
	pop	hl
	ld	a, l
	xor	a, 0x80
	ld	l, a
	push	hl
	pop	af
	pop	hl
	ret

	; DE:HL = IY:BC << A
	.section .text.__lshl,"ax",@progbits
	.global	__lshl
__lshl:
	push	af
	push	iy
	pop	de
	ld	h, b
	ld	l, c
	and	a, 31
	jr	z, 2f
1:	add	hl, hl
	ex	de, hl
	adc	hl, hl
	ex	de, hl
	dec	a
	jr	nz, 1b
2:	pop	af
	ret

	; DE:HL = IY:BC >> A (logical)
	.section .text.__lshru,"ax",@progbits
	.global	__lshru
__lshru:
	push	af
	push	iy
	pop	de
	ld	h, b
	ld	l, c
	and	a, 31
	jr	z, 2f
1:	srl	d
	rr	e
	rr	h
	rr	l
	dec	a
	jr	nz, 1b
2:	pop	af
	ret

	; DE:HL = IY:BC >> A (arithmetic)
	.section .text.__lshrs,"ax",@progbits
	.global	__lshrs
__lshrs:
	push	af
	push	iy
	pop	de
	ld	h, b
	ld	l, c
	and	a, 31
	jr	z, 2f
1:	sra	d
	rr	e
	rr	h
	rr	l
	dec	a
	jr	nz, 1b
2:	pop	af
	ret

	; DE:HL = DE:HL * IY:BC (low 32 bits), shift-and-add.
	.section .text.__lmulu,"ax",@progbits
	.global	__lmulu
__lmulu:
	push	af
	push	bc
	ld	(__lmul_a), hl
	ld	(__lmul_a + 2), de
	ld	(__lmul_b), bc
	ld	(__lmul_b + 2), iy
	ld	hl, 0
	ld	de, 0
	ld	a, 32
1:	add	hl, hl		; result <<= 1
	ex	de, hl
	adc	hl, hl
	ex	de, hl
	push	hl
	ld	hl, (__lmul_b)	; b <<= 1, top bit into carry
	add	hl, hl
	ld	(__lmul_b), hl
	ld	hl, (__lmul_b + 2)
	adc	hl, hl
	ld	(__lmul_b + 2), hl
	pop	hl
	jr	nc, 2f
	ld	bc, (__lmul_a)	; result += a
	add	hl, bc
	ex	de, hl
	ld	bc, (__lmul_a + 2)
	adc	hl, bc
	ex	de, hl
2:	dec	a
	jr	nz, 1b
	pop	bc
	pop	af
	ret

	.section .bss.__lmul,"aw",@nobits
__lmul_a:
	.skip	4
__lmul_b:
	.skip	4

	; Unsigned 32-bit divide core.
	; In: (__ldiv_q) dividend, (__ldiv_d) divisor.
	; Out: (__ldiv_q) quotient, DE:HL remainder. Clobbers A, BC.
	.section .text.__ldivmod_core,"ax",@progbits
__ldivmod_core:
	ld	hl, 0
	ld	de, 0
	ld	a, 32
1:	push	hl		; q <<= 1, top bit into carry
	ld	hl, (__ldiv_q)
	add	hl, hl
	ld	(__ldiv_q), hl
	ld	hl, (__ldiv_q + 2)
	adc	hl, hl
	ld	(__ldiv_q + 2), hl
	pop	hl
	adc	hl, hl		; r = r << 1 | bit
	ex	de, hl
	adc	hl, hl
	ex	de, hl
	jr	c, 3f		; bit 32 set: certainly >= divisor
	push	hl
	push	de
	ld	bc, (__ldiv_d)
	or	a, a
	sbc	hl, bc
	ex	de, hl
	ld	bc, (__ldiv_d + 2)
	sbc	hl, bc
	ex	de, hl
	jr	c, 2f
	pop	bc		; fits: drop the saved remainder
	pop	bc
	jr	4f
2:	pop	de		; does not fit: restore
	pop	hl
	jr	5f
3:	ld	bc, (__ldiv_d)
	or	a, a
	sbc	hl, bc
	ex	de, hl
	ld	bc, (__ldiv_d + 2)
	sbc	hl, bc
	ex	de, hl
4:	push	hl		; set quotient bit 0
	ld	hl, __ldiv_q
	set	0, (hl)
	pop	hl
5:	dec	a
	jr	nz, 1b
	ret

	.section .bss.__ldiv,"aw",@nobits
__ldiv_q:
	.skip	4
__ldiv_d:
	.skip	4

	; Store the operands for __ldivmod_core.
	.section .text.__ldiv_setup,"ax",@progbits
__ldiv_setup:
	ld	(__ldiv_q), hl
	ld	(__ldiv_q + 2), de
	ld	(__ldiv_d), bc
	ld	(__ldiv_d + 2), iy
	ret

	; DE:HL = DE:HL / IY:BC (unsigned)
	.section .text.__ldivu,"ax",@progbits
	.global	__ldivu
__ldivu:
	push	af
	push	bc
	call	__ldiv_setup
	call	__ldivmod_core
	ld	hl, (__ldiv_q)
	ld	de, (__ldiv_q + 2)
	pop	bc
	pop	af
	ret

	; DE:HL = DE:HL % IY:BC (unsigned)
	.section .text.__lremu,"ax",@progbits
	.global	__lremu
__lremu:
	push	af
	push	bc
	call	__ldiv_setup
	call	__ldivmod_core
	pop	bc
	pop	af
	ret

	; Signed 32-bit divide: makes the operands positive, divides, and leaves
	; sign info for the caller: returns with the quotient sign in bit 7 of D'
	; ... implemented via a small stack frame:
	;   In: DE:HL dividend, IY:BC divisor.
	;   Out: (__ldiv_q) |quotient|, DE:HL |remainder|,
	;        A bit 7 = quotient negative, bit 6 = remainder negative.
	.section .text.__ldivmods_core,"ax",@progbits
__ldivmods_core:
	ld	a, d
	push	iy
	ex	(sp), hl	; HL = divisor high, dividend low saved
	xor	a, h
	and	a, 0x80		; quotient sign
	bit	7, d
	jr	z, 1f
	or	a, 0x40		; remainder sign = dividend sign
1:	ex	(sp), hl	; restore dividend low; divisor high back on stack
	push	af
	bit	7, d
	call	nz, __lneg	; |dividend|
	ld	(__ldiv_q), hl
	ld	(__ldiv_q + 2), de
	pop	af
	pop	de		; DE = divisor high
	ld	h, b
	ld	l, c		; DE:HL = divisor
	push	af
	bit	7, d
	call	nz, __lneg	; |divisor|
	ld	(__ldiv_d), hl
	ld	(__ldiv_d + 2), de
	call	__ldivmod_core
	pop	af
	ret

	; DE:HL = DE:HL / IY:BC (signed)
	.section .text.__ldivs,"ax",@progbits
	.global	__ldivs
__ldivs:
	push	af
	push	bc
	call	__ldivmods_core
	ld	hl, (__ldiv_q)
	ld	de, (__ldiv_q + 2)
	bit	7, a
	call	nz, __lneg
	pop	bc
	pop	af
	ret

	; DE:HL = DE:HL % IY:BC (signed)
	.section .text.__lrems,"ax",@progbits
	.global	__lrems
__lrems:
	push	af
	push	bc
	call	__ldivmods_core
	bit	6, a
	call	nz, __lneg
	pop	bc
	pop	af
	ret

;----------------------------------------------------------------------------
; Compare with zero: flags only (Z if zero, S if negative, P/V and C clear)
;----------------------------------------------------------------------------

	; flags of DE:HL compared with 0
	.section .text.__lcmpzero,"ax",@progbits
	.global	__lcmpzero
__lcmpzero:
	push	bc
	ld	b, a
	ld	a, d
	or	a, a
	jp	m, 2f
	or	a, e
	or	a, h
	or	a, l
	jr	z, 1f		; A = 0
	ld	a, 1
	jr	1f
2:	ld	a, 0xFF
1:	cp	a, 0		; sets S/Z from A, clears P/V and C
	ld	a, b
	pop	bc
	ret

	; flags of HL compared with 0
	.section .text.__scmpzero,"ax",@progbits
	.global	__scmpzero
__scmpzero:
	push	bc
	ld	b, a
	ld	a, h
	or	a, a
	jp	m, 2f
	or	a, l
	jr	z, 1f
	ld	a, 1
	jr	1f
2:	ld	a, 0xFF
1:	cp	a, 0
	ld	a, b
	pop	bc
	ret

;----------------------------------------------------------------------------
; Frame setup (used by -Os/-Oz prologues) and indirect calls
;----------------------------------------------------------------------------

	; push ix; ix = sp; sp += hl (hl = -frame size). Clobbers HL, DE, F.
	.section .text.__frameset,"ax",@progbits
	.global	__frameset
__frameset:
	pop	de		; return address
	push	ix
	ld	ix, 0
	add	ix, sp
	add	hl, sp
	ld	sp, hl
	ex	de, hl
	jp	(hl)

	; push ix; ix = sp. Clobbers HL.
	.section .text.__frameset0,"ax",@progbits
	.global	__frameset0
__frameset0:
	pop	hl		; return address
	push	ix
	ld	ix, 0
	add	ix, sp
	jp	(hl)

	; call (iy) / (hl) / (ix): the CALL pushed the return address already.
	.section .text.__indcall,"ax",@progbits
	.global	__indcall
__indcall:
	jp	(iy)

	.section .text.__indcallhl,"ax",@progbits
	.global	__indcallhl
__indcallhl:
	jp	(hl)

	.section .text.__indcallix,"ax",@progbits
	.global	__indcallix
__indcallix:
	jp	(ix)

;----------------------------------------------------------------------------
; 64-bit. Operand a: w0=HL, w1=DE, w2=BC, w3 on the stack; operand b (or the
; shift count) follows it on the stack; the caller pops both.
; Result: w0=HL, w1=DE, w2=BC, w3=IY. A and IX are preserved.
; With IX = SP after `push ix`: (ix+4) = a.w3, (ix+6..13) = b.w0..w3.
;----------------------------------------------------------------------------

	.section .text.__lladd,"ax",@progbits
	.global	__lladd
__lladd:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	bc		; a.w2
	ld	bc, (ix + 6)
	add	hl, bc		; w0
	ex	de, hl		; HL = a.w1, DE = w0
	ld	bc, (ix + 8)
	adc	hl, bc		; w1
	ex	(sp), hl	; HL = a.w2, stack = w1
	ld	bc, (ix + 10)
	adc	hl, bc		; w2
	push	hl
	ld	hl, (ix + 4)
	ld	bc, (ix + 12)
	adc	hl, bc		; w3
	push	hl
	pop	iy
	pop	bc		; w2
	ex	de, hl		; HL = w0
	pop	de		; w1
	pop	ix
	ret

	.section .text.__llsub,"ax",@progbits
	.global	__llsub
__llsub:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	bc
	ld	bc, (ix + 6)
	or	a, a
	sbc	hl, bc
	ex	de, hl
	ld	bc, (ix + 8)
	sbc	hl, bc
	ex	(sp), hl
	ld	bc, (ix + 10)
	sbc	hl, bc
	push	hl
	ld	hl, (ix + 4)
	ld	bc, (ix + 12)
	sbc	hl, bc
	push	hl
	pop	iy
	pop	bc
	ex	de, hl
	pop	de
	pop	ix
	ret

	; a << (ix+6)
	.section .text.__llshl,"ax",@progbits
	.global	__llshl
__llshl:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	ld	iy, (ix + 4)
	ld	a, (ix + 6)
	and	a, 63
	jr	z, 2f
1:	add	hl, hl
	ex	de, hl
	adc	hl, hl
	ex	de, hl
	rl	c
	rl	b
	push	hl
	push	iy
	pop	hl
	adc	hl, hl
	push	hl
	pop	iy
	pop	hl
	dec	a
	jr	nz, 1b
2:	pop	af
	pop	ix
	ret

	; a >> (ix+6), logical
	.section .text.__llshru,"ax",@progbits
	.global	__llshru
__llshru:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	ld	a, (ix + 6)
	and	a, 63
	jr	z, 2f
1:	srl	(ix + 5)
	rr	(ix + 4)
	rr	b
	rr	c
	rr	d
	rr	e
	rr	h
	rr	l
	dec	a
	jr	nz, 1b
2:	ld	iy, (ix + 4)
	pop	af
	pop	ix
	ret

	; a >> (ix+6), arithmetic
	.section .text.__llshrs,"ax",@progbits
	.global	__llshrs
__llshrs:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	ld	a, (ix + 6)
	and	a, 63
	jr	z, 2f
1:	sra	(ix + 5)
	rr	(ix + 4)
	rr	b
	rr	c
	rr	d
	rr	e
	rr	h
	rr	l
	dec	a
	jr	nz, 1b
2:	ld	iy, (ix + 4)
	pop	af
	pop	ix
	ret

	; Bitwise ops: result word k = a.wk OP b.wk
	.macro	LLBITOP name, op
	.section .text.\name,"ax",@progbits
	.global	\name
\name:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	ld	a, l
	\op	a, (ix + 6)
	ld	l, a
	ld	a, h
	\op	a, (ix + 7)
	ld	h, a
	ld	a, e
	\op	a, (ix + 8)
	ld	e, a
	ld	a, d
	\op	a, (ix + 9)
	ld	d, a
	ld	a, c
	\op	a, (ix + 10)
	ld	c, a
	ld	a, b
	\op	a, (ix + 11)
	ld	b, a
	ld	a, (ix + 4)
	\op	a, (ix + 12)
	ld	iyl, a
	ld	a, (ix + 5)
	\op	a, (ix + 13)
	ld	iyh, a
	pop	af
	pop	ix
	ret
	.endm

	LLBITOP	__lland, and
	LLBITOP	__llor, or
	LLBITOP	__llxor, xor

	.section .text.__llnot,"ax",@progbits
	.global	__llnot
__llnot:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	ld	a, l
	cpl
	ld	l, a
	ld	a, h
	cpl
	ld	h, a
	ld	a, e
	cpl
	ld	e, a
	ld	a, d
	cpl
	ld	d, a
	ld	a, c
	cpl
	ld	c, a
	ld	a, b
	cpl
	ld	b, a
	ld	a, (ix + 4)
	cpl
	ld	iyl, a
	ld	a, (ix + 5)
	cpl
	ld	iyh, a
	pop	af
	pop	ix
	ret

	.section .text.__llneg,"ax",@progbits
	.global	__llneg
__llneg:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	push	de
	ex	de, hl
	ld	hl, 0
	or	a, a
	sbc	hl, de		; w0
	pop	de
	push	hl
	ld	hl, 0
	sbc	hl, de		; w1
	ex	de, hl
	ld	hl, 0
	sbc	hl, bc		; w2
	ld	b, h
	ld	c, l
	push	bc
	ld	bc, (ix + 4)
	ld	hl, 0
	sbc	hl, bc		; w3
	push	hl
	pop	iy
	pop	bc
	pop	hl
	pop	af
	pop	ix
	ret

	; Flags of a compared with b, unsigned: C if a < b, Z if equal.
	; Preserves all registers.
	.section .text.__llcmpu,"ax",@progbits
	.global	__llcmpu
__llcmpu:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	hl		; (ix-2) a.w0
	push	de		; (ix-4) a.w1
	push	bc		; (ix-6) a.w2
	ld	hl, (ix + 4)
	ld	bc, (ix + 12)
	or	a, a
	sbc	hl, bc
	jr	nz, 1f
	ld	hl, (ix - 6)
	ld	bc, (ix + 10)
	or	a, a
	sbc	hl, bc
	jr	nz, 1f
	ld	hl, (ix - 4)
	ld	bc, (ix + 8)
	or	a, a
	sbc	hl, bc
	jr	nz, 1f
	ld	hl, (ix - 2)
	ld	bc, (ix + 6)
	or	a, a
	sbc	hl, bc
1:	pop	bc
	pop	de
	pop	hl
	pop	ix
	ret

	; Signed compare: S if a < b, Z if equal, P/V clear. Preserves all registers.
	.section .text.__llcmps,"ax",@progbits
	.global	__llcmps
__llcmps:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	hl
	push	de
	push	bc
	ld	bc, 0x8000	; bias the top words so an unsigned compare works
	ld	hl, (ix + 12)
	add	hl, bc
	push	hl
	ld	hl, (ix + 4)
	add	hl, bc
	pop	bc
	or	a, a
	sbc	hl, bc
	jr	nz, 1f
	ld	hl, (ix - 6)
	ld	bc, (ix + 10)
	or	a, a
	sbc	hl, bc
	jr	nz, 1f
	ld	hl, (ix - 4)
	ld	bc, (ix + 8)
	or	a, a
	sbc	hl, bc
	jr	nz, 1f
	ld	hl, (ix - 2)
	ld	bc, (ix + 6)
	or	a, a
	sbc	hl, bc
1:	ld	hl, 0
	ld	de, 0
	jr	z, 3f
	jr	c, 2f
	inc	l		; greater: 1 - 0
	jr	3f
2:	inc	e		; less: 0 - 1
3:	or	a, a
	sbc	hl, de
	pop	bc
	pop	de
	pop	hl
	pop	ix
	ret

	; Flags of a compared with 0: Z if zero, S if negative, P/V and C clear.
	; Preserves all registers.
	.section .text.__llcmpzero,"ax",@progbits
	.global	__llcmpzero
__llcmpzero:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	bc		; (ix-1) = B, (ix-2) = C
	ld	b, a
	ld	a, (ix + 5)
	or	a, a
	jp	m, 2f
	or	a, (ix + 4)
	or	a, (ix - 1)
	or	a, (ix - 2)
	or	a, d
	or	a, e
	or	a, h
	or	a, l
	jr	z, 1f
	ld	a, 1
	jr	1f
2:	ld	a, 0xFF
1:	cp	a, 0
	ld	a, b
	pop	bc
	pop	ix
	ret

;----------------------------------------------------------------------------
; 64-bit multiply / divide on little-endian byte buffers.
;----------------------------------------------------------------------------

	.section .bss.__ll_scratch,"aw",@nobits
__ll_x:	.skip	8		; a / dividend / quotient / product
__ll_y:	.skip	8		; b / divisor
__ll_r:	.skip	8		; result / remainder
__ll_t:	.skip	8		; multiplicand copy
__ll_sign: .skip 1

	; Copy operands into __ll_x (a) and __ll_y (b). Caller has IX frame.
	; Clobbers HL, DE, BC.
	.section .text.__ll_unpack,"ax",@progbits
__ll_unpack:
	ld	(__ll_x), hl
	ld	(__ll_x + 2), de
	ld	(__ll_x + 4), bc
	ld	hl, (ix + 4)
	ld	(__ll_x + 6), hl
	lea	hl, ix + 6
	ld	de, __ll_y
	ld	bc, 8
	ldir
	ret

	; Load the 8 bytes at HL into the result registers HL, DE, BC, IY.
	.section .text.__ll_pack,"ax",@progbits
__ll_pack:
	push	hl
	pop	iy
	ld	bc, (iy + 4)
	ld	de, (iy + 2)
	ld	hl, (iy + 0)
	ld	iy, (iy + 6)
	ret

	; Shift the 8-byte buffer at HL left by one, carry in -> bit 0,
	; bit 63 -> carry. Preserves HL; clobbers B.
	.section .text.__ll_rl8,"ax",@progbits
__ll_rl8:
	push	hl
	ld	b, 8
1:	rl	(hl)
	inc	hl
	djnz	1b
	pop	hl
	ret

	; (HL) += (DE), 8 bytes. Clobbers A, B; preserves HL, DE.
	.section .text.__ll_add8,"ax",@progbits
__ll_add8:
	push	hl
	push	de
	ld	b, 8
	or	a, a
1:	ld	a, (de)
	adc	a, (hl)
	ld	(hl), a
	inc	hl
	inc	de
	djnz	1b
	pop	de
	pop	hl
	ret

	; (HL) = -(HL), 8 bytes. Clobbers A, B.
	.section .text.__ll_neg8,"ax",@progbits
__ll_neg8:
	push	hl
	ld	b, 8
	or	a, a
1:	ld	a, 0
	sbc	a, (hl)
	ld	(hl), a
	inc	hl
	djnz	1b
	pop	hl
	ret

	; a * b (low 64 bits)
	.section .text.__llmulu,"ax",@progbits
	.global	__llmulu
__llmulu:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	call	__ll_unpack
	ld	hl, __ll_r	; r = 0
	ld	b, 8
1:	ld	(hl), 0
	inc	hl
	djnz	1b
	ld	c, 64
2:	ld	hl, __ll_r	; r <<= 1
	or	a, a
	call	__ll_rl8
	ld	hl, __ll_y	; y <<= 1, top bit -> carry
	or	a, a
	call	__ll_rl8
	jr	nc, 3f
	ld	hl, __ll_r	; r += x
	ld	de, __ll_x
	call	__ll_add8
3:	dec	c
	jr	nz, 2b
	ld	hl, __ll_r
	call	__ll_pack
	pop	af
	pop	ix
	ret

	; Unsigned divide core: __ll_x / __ll_y -> quotient in __ll_x,
	; remainder in __ll_r. Clobbers A, BC, DE, HL.
	.section .text.__ll_udivmod,"ax",@progbits
__ll_udivmod:
	ld	hl, __ll_r
	ld	b, 8
1:	ld	(hl), 0
	inc	hl
	djnz	1b
	ld	c, 64
2:	ld	hl, __ll_x	; x <<= 1, top bit -> carry
	or	a, a
	call	__ll_rl8
	ld	hl, __ll_r	; r = r << 1 | bit, bit 64 -> carry
	call	__ll_rl8
	push	af		; remember bit 64
	; t = r - y
	ld	hl, __ll_r
	ld	de, __ll_y
	push	bc
	ld	b, 8
	or	a, a
	push	ix
	ld	ix, __ll_t
3:	ld	a, (hl)
	push	hl
	ex	de, hl
	sbc	a, (hl)
	ex	de, hl
	pop	hl
	ld	(ix + 0), a
	inc	hl
	inc	de
	inc	ix
	djnz	3b
	pop	ix
	pop	bc
	jr	c, 4f		; borrow: r < y unless bit 64 was set
	pop	af
	jr	5f
4:	pop	af
	jr	nc, 6f		; r < y: keep r, quotient bit 0
5:	ld	hl, __ll_t	; r = t, quotient bit 1
	ld	de, __ll_r
	push	bc
	ld	bc, 8
	ldir
	pop	bc
	ld	hl, __ll_x
	set	0, (hl)
6:	dec	c
	jr	nz, 2b
	ret

	.section .text.__lldivu,"ax",@progbits
	.global	__lldivu
__lldivu:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	call	__ll_unpack
	call	__ll_udivmod
	ld	hl, __ll_x
	call	__ll_pack
	pop	af
	pop	ix
	ret

	.section .text.__llremu,"ax",@progbits
	.global	__llremu
__llremu:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	call	__ll_unpack
	call	__ll_udivmod
	ld	hl, __ll_r
	call	__ll_pack
	pop	af
	pop	ix
	ret

	; Make both operands non-negative; __ll_sign bit 7 = quotient negative,
	; bit 6 = remainder (dividend) negative.
	.section .text.__ll_abs2,"ax",@progbits
__ll_abs2:
	ld	a, (__ll_x + 7)
	ld	hl, __ll_y + 7
	xor	a, (hl)
	and	a, 0x80
	ld	c, a
	ld	a, (__ll_x + 7)
	or	a, a
	jp	p, 1f
	set	6, c
	ld	hl, __ll_x
	call	__ll_neg8
1:	ld	a, (__ll_y + 7)
	or	a, a
	jp	p, 2f
	ld	hl, __ll_y
	call	__ll_neg8
2:	ld	a, c
	ld	(__ll_sign), a
	ret

	.section .text.__lldivs,"ax",@progbits
	.global	__lldivs
__lldivs:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	call	__ll_unpack
	call	__ll_abs2
	call	__ll_udivmod
	ld	hl, __ll_x
	ld	a, (__ll_sign)
	bit	7, a
	call	nz, __ll_neg8
	call	__ll_pack
	pop	af
	pop	ix
	ret

	.section .text.__llrems,"ax",@progbits
	.global	__llrems
__llrems:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	af
	call	__ll_unpack
	call	__ll_abs2
	call	__ll_udivmod
	ld	hl, __ll_r
	ld	a, (__ll_sign)
	bit	6, a
	call	nz, __ll_neg8
	call	__ll_pack
	pop	af
	pop	ix
	ret

;----------------------------------------------------------------------------
; Bit counts: result in A, all other registers preserved.
;----------------------------------------------------------------------------

	.section .text.__sctlz,"ax",@progbits
	.global	__sctlz
__sctlz:
	push	bc
	push	hl
	xor	a, a
	ld	b, 16
1:	add	hl, hl
	jr	c, 2f
	inc	a
	djnz	1b
2:	pop	hl
	pop	bc
	ret

	.section .text.__scttz,"ax",@progbits
	.global	__scttz
__scttz:
	push	bc
	push	hl
	xor	a, a
	ld	b, 16
1:	srl	h
	rr	l
	jr	c, 2f
	inc	a
	djnz	1b
2:	pop	hl
	pop	bc
	ret

	.section .text.__spopcnt,"ax",@progbits
	.global	__spopcnt
__spopcnt:
	push	bc
	push	hl
	xor	a, a
	ld	b, 16
1:	add	hl, hl
	adc	a, 0
	djnz	1b
	pop	hl
	pop	bc
	ret

	; 32-bit: input DE:HL
	.section .text.__lctlz,"ax",@progbits
	.global	__lctlz
__lctlz:
	push	bc
	push	de
	push	hl
	xor	a, a
	ld	b, 32
1:	add	hl, hl
	ex	de, hl
	adc	hl, hl
	ex	de, hl
	jr	c, 2f
	inc	a
	djnz	1b
2:	pop	hl
	pop	de
	pop	bc
	ret

	.section .text.__lcttz,"ax",@progbits
	.global	__lcttz
__lcttz:
	push	bc
	push	de
	push	hl
	xor	a, a
	ld	b, 32
1:	srl	d
	rr	e
	rr	h
	rr	l
	jr	c, 2f
	inc	a
	djnz	1b
2:	pop	hl
	pop	de
	pop	bc
	ret

	.section .text.__lpopcnt,"ax",@progbits
	.global	__lpopcnt
__lpopcnt:
	push	bc
	push	de
	push	hl
	xor	a, a
	ld	b, 32
1:	add	hl, hl
	ex	de, hl
	adc	hl, hl
	ex	de, hl
	adc	a, 0
	djnz	1b
	pop	hl
	pop	de
	pop	bc
	ret

	; 64-bit: input HL, DE, BC, (stack word); built from the 32-bit ones.
	.section .text.__llctlz,"ax",@progbits
	.global	__llctlz
__llctlz:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	hl
	push	de
	ld	l, c
	ld	h, b
	ld	de, (ix + 4)
	call	__lctlz		; high half
	cp	a, 32
	jr	c, 1f
	pop	de
	pop	hl
	push	hl
	push	de
	call	__lctlz		; low half
	add	a, 32
1:	pop	de
	pop	hl
	pop	ix
	ret

	.section .text.__llcttz,"ax",@progbits
	.global	__llcttz
__llcttz:
	push	ix
	ld	ix, 0
	add	ix, sp
	call	__lcttz		; low half
	cp	a, 32
	jr	c, 1f
	push	hl
	push	de
	ld	l, c
	ld	h, b
	ld	de, (ix + 4)
	call	__lcttz		; high half
	add	a, 32
	pop	de
	pop	hl
1:	pop	ix
	ret

	.section .text.__llpopcnt,"ax",@progbits
	.global	__llpopcnt
__llpopcnt:
	push	ix
	ld	ix, 0
	add	ix, sp
	push	hl
	push	de
	push	bc
	call	__lpopcnt
	ld	l, c
	ld	h, b
	ld	de, (ix + 4)
	ld	b, a
	call	__lpopcnt
	add	a, b
	pop	bc
	pop	de
	pop	hl
	pop	ix
	ret
