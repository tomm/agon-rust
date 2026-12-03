; ADL-mode runtime helpers that the CE-Programming LLVM backend calls but AgDev's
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
