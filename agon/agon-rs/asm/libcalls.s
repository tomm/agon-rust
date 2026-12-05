; ADL-mode runtime helpers that the CE-Programming LLVM backend calls but AgonDev's
; libagon.a (built for an older clang) does not provide or gets wrong. Everything
; else comes from libagon.a, which is linked after this archive so that these
; definitions take precedence. Same contract as all backend libcalls: preserve every register except
; the result (flags may be clobbered).
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

	; UHL = UHL >> 1 (logical). The upper byte of HL is not directly
	; addressable, so shift it through the stack.
	.section .text.__ishru_1,"ax",@progbits
	.global	__ishru_1
__ishru_1:
	push	hl		; (sp) = L, (sp+1) = H, (sp+2) = U
	ld	hl, 2
	add	hl, sp
	srl	(hl)
	dec	hl
	rr	(hl)
	dec	hl
	rr	(hl)
	pop	hl
	ret

	; UHL = UHL >> 1 (arithmetic)
	.section .text.__ishrs_1,"ax",@progbits
	.global	__ishrs_1
__ishrs_1:
	push	hl
	ld	hl, 2
	add	hl, sp
	sra	(hl)
	dec	hl
	rr	(hl)
	dec	hl
	rr	(hl)
	pop	hl
	ret

	; HL = ~HL (16-bit)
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

	; Z, S = flags of HL (16-bit) compared with zero. libagon.a's version
	; clobbers the upper byte of HL (sbc.sil), which may hold a live value.
	.section .text.__scmpzero,"ax",@progbits
	.global	__scmpzero
__scmpzero:
	inc	h
	dec	h		; S = sign, Z = (H == 0)
	ret	nz
	inc	l
	dec	l
	ret	z		; Z = 1, S = 0
	jp	__agon_nz_p	; (another section: jr might not reach)

	; Z, S = flags of BC:UDE:UHL (64-bit) compared with zero. libagon.a's
	; version clobbers the upper byte of BC, which may hold a live value.
	.section .text.__llcmpzero,"ax",@progbits
	.global	__llcmpzero
__llcmpzero:
	inc	b
	dec	b		; S = sign, Z = (B == 0)
	ret	nz
	inc	c
	dec	c
	jr	nz, __agon_nz_p
	add	hl, bc		; HL unchanged; Z = (UHL == 0)
	or	a, a
	sbc	hl, bc
	jr	nz, __agon_nz_p
	ex	de, hl
	add	hl, bc		; Z = (UDE == 0)
	or	a, a
	sbc	hl, bc
	ex	de, hl
	ret	z		; Z = 1, S = 0
	; fall through

	; Return with Z = 0, S = 0 and all registers preserved.
__agon_nz_p:
	push	bc
	ld	b, 2
	dec	b
	pop	bc
	ret

	; 32-bit unsigned division: libagon.a's __ldivu and __lremu are written for an
	; older __ldvrmu (remainder left in the alternate registers, interrupts
	; disabled); with its current __ldvrmu, __lremu returns garbage and __ldivu
	; clobbers A (part of the divisor, which the backend expects preserved).
	; libagon.a's __ldivs/__lrems are built on these two, so replacing them here
	; fixes those as well.
	;
	; Shift-subtract loop as in __ldvrmu: E:UHL / A:UBC; quotient bits shift
	; into E:UIX, the remainder builds up in A:UHL. Clobbers A, HL, E, IX, IY.
	.section .text.__agon_ldvrmu,"ax",@progbits
__agon_ldvrmu:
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

	; E:UHL = E:UHL / A:UBC (unsigned 32-bit)
	.section .text.__ldivu,"ax",@progbits
	.global	__ldivu
__ldivu:
	push	af
	push	ix
	push	iy
	push	de
	call	__agon_ldvrmu
	lea	hl, ix + 0
	ld	a, e
	pop	de
	ld	e, a
	pop	iy
	pop	ix
	pop	af
	ret

	; E:UHL = E:UHL % A:UBC (unsigned 32-bit)
	.section .text.__lremu,"ax",@progbits
	.global	__lremu
__lremu:
	push	af
	push	ix
	push	iy
	push	de
	call	__agon_ldvrmu
	pop	de
	ld	e, a
	pop	iy
	pop	ix
	pop	af
	ret

	; ---- count trailing zeros: __bcttz/__scttz/__icttz/__lcttz/__i48cttz/__llcttz
	; (u8 in A, u16 in HL, u24 in UHL, u32 in E:UHL, u48 in UDE:UHL, u64 in
	; BC:UDE:UHL). The count is returned in A (the width for 0); only A and the
	; flags change. The backend calls these for trailing_zeros(); libagon.a only has
	; the ctlz ones.
	.section .text.agon_cttz,"ax",@progbits
	.global	__bcttz, __scttz, __icttz, __lcttz, __i48cttz, __llcttz
	; In: HL = lowest byte of the value in memory, B = its length in bytes.
	; Out: A = trailing zero bits. Clobbers BC, HL, flags.
agon_ctz_mem:
	xor	a, a
.Lctz_byte:
	ld	c, (hl)
	inc	hl
	inc	c
	dec	c
	jr	nz, .Lctz_bit
	add	a, 8
	djnz	.Lctz_byte
	ret
.Lctz_bit:
	rr	c
	ret	c
	inc	a
	jr	.Lctz_bit

__bcttz:
	push	hl
	push	bc
	ld	l, a
	ld	b, 1
	push	hl
	ld	hl, 0
	add	hl, sp
	call	agon_ctz_mem
	pop	hl
	pop	bc
	pop	hl
	ret
__scttz:
	push	hl
	push	bc
	ld	b, 2
	jr	.Lctz_hl
__icttz:
	push	hl
	push	bc
	ld	b, 3
.Lctz_hl:			; stack: BC, then the value from HL
	ld	hl, 3
	add	hl, sp
	call	agon_ctz_mem
	pop	bc
	pop	hl
	ret
__lcttz:
	push	de
	push	hl
	push	bc
	ld	b, 4
	jr	.Lctz_dehl
__i48cttz:
	push	de
	push	hl
	push	bc
	ld	b, 6
.Lctz_dehl:			; stack: BC, then UHL, UDE: the value low byte first
	ld	hl, 3
	add	hl, sp
	call	agon_ctz_mem
	pop	bc
	pop	hl
	pop	de
	ret
__llcttz:
	push	bc
	push	de
	push	hl
	ld	hl, 0
	add	hl, sp
	ld	b, 8
	call	agon_ctz_mem
	pop	hl
	pop	de
	pop	bc
	ret
