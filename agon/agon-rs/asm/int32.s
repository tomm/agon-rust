; 32-bit runtime helpers for the eZ80 LLVM backend (see int.s for the contract). Operands:
; E:UHL op A:UBC, result in E:UHL; the shifts take the value in A:UBC and the amount in L
; and return A:UBC. Compares return flags only.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

	; E:UHL = E:UHL + A:UBC
	.section .text.__ladd,"ax",@progbits
	.global	__ladd
__ladd:
	push	af
	add	hl, bc
	adc	a, e
	ld	e, a
	pop	af
	ret

	; E:UHL = E:UHL - A:UBC
	.section .text.__lsub,"ax",@progbits
	.global	__lsub
__lsub:
	push	af
	push	de
	or	a, a
	sbc	hl, bc
	ld	d, a
	ld	a, e
	sbc	a, d
	pop	de
	ld	e, a
	pop	af
	ret

	; E:UHL = E:UHL + 1
	.section .text.__ladd_1,"ax",@progbits
	.global	__ladd_1
__ladd_1:
	push	bc
	ld	bc, 1
	add	hl, bc
	pop	bc
	ret	nc
	inc	e
	ret

	; E:UHL = E:UHL - 1
	.section .text.__lsub_1,"ax",@progbits
	.global	__lsub_1
__lsub_1:
	push	bc
	ld	bc, 1
	or	a, a
	sbc	hl, bc
	pop	bc
	ret	nc
	dec	e
	ret

	; E:UHL = E:UHL & A:UBC
	.section .text.__land,"ax",@progbits
	.global	__land
__land:
	push	af
	and	a, e
	ld	e, a
	pop	af
	jp	__iand

	; E:UHL = E:UHL | A:UBC
	.section .text.__lor,"ax",@progbits
	.global	__lor
__lor:
	push	af
	or	a, e
	ld	e, a
	pop	af
	jp	__ior

	; E:UHL = E:UHL ^ A:UBC
	.section .text.__lxor,"ax",@progbits
	.global	__lxor
__lxor:
	push	af
	xor	a, e
	ld	e, a
	pop	af
	jp	__ixor

	; E:UHL = ~E:UHL
	.section .text.__lnot,"ax",@progbits
	.global	__lnot
__lnot:
	push	af
	ld	a, e
	cpl
	ld	e, a
	pop	af
	jp	__inot

	; E:UHL = -E:UHL
	.section .text.__lneg,"ax",@progbits
	.global	__lneg
__lneg:
	push	af
	push	de
	ex	de, hl
	or	a, a
	sbc	hl, hl
	sbc	hl, de			; carry: the low 24 bits were not 0
	pop	de
	ld	a, 0
	sbc	a, e
	ld	e, a
	pop	af
	ret

	; A:UBC = -A:UBC (A changes: not a backend helper)
	.section .text.agon_lneg_abc,"ax",@progbits
agon_lneg_abc:
	push	hl
	or	a, a
	sbc	hl, hl
	sbc	hl, bc
	push	hl
	pop	bc
	pop	hl
	cpl				; -A - borrow = ~A + 1 - borrow
	ret	c
	inc	a
	ret

	; E:UHL = E:UHL * A:UBC (low 32 bits), with agon_mul_mem on copies on the stack.
	.section .text.__lmulu,"ax",@progbits
	.global	__lmulu
__lmulu:
	push	ix
	push	iy
	push	de
	push	hl			; x = L, H, HLU, E
	push	af
	inc	sp			; (sp) = A
	push	bc			; y = C, B, BCU, A
	ld	iy, 0
	add	iy, sp
	lea	ix, iy + 5
	ld	b, 4
	call	agon_mul_mem
	pop	bc
	dec	sp
	pop	af
	pop	hl
	pop	de			; E = the result's top byte; D and DEU as they were
	pop	iy
	pop	ix
	ret

	; Unsigned 32-bit division: E:UHL / A:UBC. Quotient bits shift into E:UIX, the
	; remainder builds up in A:UHL. Clobbers A, HL, E, IX, IY.
	.section .text.agon_ldvrmu,"ax",@progbits
agon_ldvrmu:
	push	hl
	pop	ix
	ld	iyh, a
	xor	a, a
	sbc	hl, hl
	ld	iyl, 32
.Lldvrmu_loop:
	add	ix, ix
	rl	e
	adc	hl, hl
	rla
	sbc	hl, bc
	sbc	a, iyh
	inc	ixl
	jr	nc, .Lldvrmu_skip
	add	hl, bc
	adc	a, iyh
	dec	ixl
.Lldvrmu_skip:
	dec	iyl
	jr	nz, .Lldvrmu_loop
	ret

	; E:UHL = E:UHL / A:UBC (unsigned)
	.section .text.__ldivu,"ax",@progbits
	.global	__ldivu
__ldivu:
	push	af
	push	ix
	push	iy
	push	de
	call	agon_ldvrmu
	lea	hl, ix + 0
	ld	a, e
	pop	de
	ld	e, a
	pop	iy
	pop	ix
	pop	af
	ret

	; E:UHL = E:UHL % A:UBC (unsigned)
	.section .text.__lremu,"ax",@progbits
	.global	__lremu
__lremu:
	push	af
	push	ix
	push	iy
	push	de
	call	agon_ldvrmu
	pop	de
	ld	e, a
	pop	iy
	pop	ix
	pop	af
	ret

	; E:UHL = E:UHL / A:UBC (signed)
	.section .text.__ldivs,"ax",@progbits
	.global	__ldivs
__ldivs:
	push	iy
	push	af
	push	bc
	ld	iyl, a			; the divisor's top byte
	xor	a, e
	ld	iyh, a			; bit 7: the quotient is negative
	bit	7, e
	call	nz, __lneg
	ld	a, iyl
	bit	7, a
	call	nz, agon_lneg_abc
	call	__ldivu
	ld	a, iyh
	rla
	call	c, __lneg
	pop	bc
	pop	af
	pop	iy
	ret

	; E:UHL = E:UHL % A:UBC (signed: the remainder has the dividend's sign)
	.section .text.__lrems,"ax",@progbits
	.global	__lrems
__lrems:
	push	iy
	push	af
	push	bc
	ld	iyh, e			; bit 7: the remainder is negative
	bit	7, e
	call	nz, __lneg
	bit	7, a
	call	nz, agon_lneg_abc
	call	__lremu
	ld	a, iyh
	rla
	call	c, __lneg
	pop	bc
	pop	af
	pop	iy
	ret

	; A:UBC = A:UBC << L
	.section .text.__lshl,"ax",@progbits
	.global	__lshl
__lshl:
	push	de
	push	hl
	push	af
	inc	sp
	push	bc			; the value: C, B, BCU, A
	ld	c, l
	ld	hl, 0
	add	hl, sp
	ld	b, 4
	call	agon_shl_mem
	jr	agon_lshift_done

	; A:UBC = A:UBC >> L (logical)
	.section .text.__lshru,"ax",@progbits
	.global	__lshru
__lshru:
	push	de
	push	hl
	ld	e, 0
	jr	agon_lshr

	; A:UBC = A:UBC >> L (arithmetic)
	.section .text.__lshrs,"ax",@progbits
	.global	__lshrs
__lshrs:
	push	de
	push	hl
	ld	e, a
	rl	e			; carry = the sign
	sbc	hl, hl			; 0 or -1
	ld	e, l			; the fill byte
	pop	hl
	push	hl			; L = the amount again
	; fall through

	; Shift right with fill byte E; pops what __lshru/__lshrs push.
agon_lshr:
	push	af
	inc	sp
	push	bc
	ld	c, l
	ld	hl, 0
	add	hl, sp
	ld	b, 4
	call	agon_shr_mem
	; fall through

agon_lshift_done:
	pop	bc
	dec	sp
	pop	af
	pop	hl
	pop	de
	ret

	; Flags of E:UHL - A:UBC (unsigned): Z = equal, C = less.
	.section .text.__lcmpu,"ax",@progbits
	.global	__lcmpu
__lcmpu:
	cp	a, e			; A - E
	jr	nz, .Llcmpu_high
	push	hl
	or	a, a
	sbc	hl, bc
	pop	hl
	ret
.Llcmpu_high:
	ccf				; C = (E < A)
	ret

	; Signed compare of E:UHL with A:UBC: S = less, Z = equal, P/V = 0.
	.section .text.__lcmps,"ax",@progbits
	.global	__lcmps
__lcmps:
	push	hl
	push	de
	push	af
	xor	a, 0x80			; compare the top bytes as unsigned with the signs flipped
	ld	d, a
	ld	a, e
	xor	a, 0x80
	cp	a, d
	jr	nz, .Llcmps_flags
	or	a, a
	sbc	hl, bc
.Llcmps_flags:
	ld	d, 0
	jr	nz, .Llcmps_ne
	ld	d, 0x40			; Z
.Llcmps_ne:
	sbc	a, a
	and	a, 0x80			; S = C
	or	a, d
	ld	hl, 0
	add	hl, sp
	ld	(hl), a			; F
	pop	af
	pop	de
	pop	hl
	ret

	; Z = (E:UHL == 0), S = bit 31
	.section .text.__lcmpzero,"ax",@progbits
	.global	__lcmpzero
__lcmpzero:
	inc	e
	dec	e			; S = sign, Z = (E == 0)
	ret	nz
	push	bc
	ld	bc, 0
	or	a, a
	sbc	hl, bc
	pop	bc
	ret	z			; Z = 1, S = 0
	jp	agon_ret_nz_p
