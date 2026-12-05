; Runtime helpers the eZ80 LLVM backend calls (names from RuntimeLibcalls.td and the Z80
; target in the LLVM fork): 8-, 16- and 24-bit integer arithmetic, and the frame, indirect
; call and compare-fixup helpers. 32-bit ones are in int32.s, 48- and 64-bit ones in
; intmem.s, bit counting in bits.s.
;
; Contract: preserve every register but the result; flags may change. Operands:
;   8-bit:  A, B or C as named per helper; result in A.
;   16-bit: HL op BC (shift amount in C); result in HL. The upper byte of HL may change, and
;           for the divisions that of BC too.
;   24-bit: UHL op UBC (shift amount in C); result in UHL.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

; ---- 8-bit ----------------------------------------------------------------------------

	; A = A << B
	.section .text.__bshl,"ax",@progbits
	.global	__bshl
__bshl:
	push	bc
	inc	b
	jr	.Lbshl_next
.Lbshl_loop:
	add	a, a
.Lbshl_next:
	djnz	.Lbshl_loop
	pop	bc
	ret

	; A = A >> B (logical)
	.section .text.__bshru,"ax",@progbits
	.global	__bshru
__bshru:
	push	bc
	inc	b
	jr	.Lbshru_next
.Lbshru_loop:
	srl	a
.Lbshru_next:
	djnz	.Lbshru_loop
	pop	bc
	ret

	; A = A >> B (arithmetic)
	.section .text.__bshrs,"ax",@progbits
	.global	__bshrs
__bshrs:
	push	bc
	inc	b
	jr	.Lbshrs_next
.Lbshrs_loop:
	sra	a
.Lbshrs_next:
	djnz	.Lbshrs_loop
	pop	bc
	ret

	; A = B * C
	.section .text.__bmulu,"ax",@progbits
	.global	__bmulu
__bmulu:
	push	hl
	ld	h, b
	ld	l, c
	mlt	hl
	ld	a, l
	pop	hl
	ret

	; Unsigned 8-bit division: A / C. Out: L = quotient, A = remainder. Clobbers B.
	.section .text.agon_bdvrmu,"ax",@progbits
agon_bdvrmu:
	ld	l, a
	xor	a, a
	ld	b, 8
.Lbdvrmu_loop:
	sla	l
	rla
	jr	c, .Lbdvrmu_sub		; 9-bit remainder: above any divisor
	cp	a, c
	jr	c, .Lbdvrmu_next
.Lbdvrmu_sub:
	sub	a, c
	inc	l
.Lbdvrmu_next:
	djnz	.Lbdvrmu_loop
	ret

	; A = B / C (unsigned)
	.section .text.__bdivu,"ax",@progbits
	.global	__bdivu
__bdivu:
	push	bc
	push	hl
	ld	a, b
	call	agon_bdvrmu
	ld	a, l
	pop	hl
	pop	bc
	ret

	; A = A % C (unsigned)
	.section .text.__bremu,"ax",@progbits
	.global	__bremu
__bremu:
	push	bc
	push	hl
	call	agon_bdvrmu
	pop	hl
	pop	bc
	ret

	; A = B / C (signed)
	.section .text.__bdivs,"ax",@progbits
	.global	__bdivs
__bdivs:
	push	bc
	push	de
	push	hl
	ld	a, b
	xor	a, c
	ld	d, a			; bit 7: the quotient is negative
	ld	a, c
	or	a, a
	jp	p, .Lbdivs_cpos
	neg
	ld	c, a
.Lbdivs_cpos:
	ld	a, b
	or	a, a
	jp	p, .Lbdivs_bpos
	neg
.Lbdivs_bpos:
	call	agon_bdvrmu
	ld	a, l
	bit	7, d
	jr	z, .Lbdivs_done
	neg
.Lbdivs_done:
	pop	hl
	pop	de
	pop	bc
	ret

	; A = A % C (signed: the remainder has the dividend's sign)
	.section .text.__brems,"ax",@progbits
	.global	__brems
__brems:
	push	bc
	push	de
	push	hl
	ld	d, a			; bit 7: the remainder is negative
	ld	e, a
	ld	a, c
	or	a, a
	jp	p, .Lbrems_cpos
	neg
	ld	c, a
.Lbrems_cpos:
	ld	a, e
	or	a, a
	jp	p, .Lbrems_apos
	neg
.Lbrems_apos:
	call	agon_bdvrmu
	bit	7, d
	jr	z, .Lbrems_done
	neg
.Lbrems_done:
	pop	hl
	pop	de
	pop	bc
	ret

; ---- 16-bit ---------------------------------------------------------------------------

	; HL = HL & BC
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

	; HL = HL | BC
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

	; HL = HL ^ BC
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

	; HL = ~HL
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

	; HL = -HL (also correct for 16 bits, the upper byte changes)
	.section .text.__sneg,"ax",@progbits
	.global	__sneg
__sneg:
	jp	__ineg

	; HL = HL * BC: L*C + ((H*C + L*B) << 8)
	.section .text.__smulu,"ax",@progbits
	.global	__smulu
__smulu:
	push	af
	push	bc
	push	de
	ld	d, h
	ld	e, c
	mlt	de
	ld	a, e			; H*C (low byte)
	ld	d, l
	ld	e, b
	mlt	de
	add	a, e			; + L*B (low byte)
	ld	b, l
	mlt	bc			; L*C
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
	jp	__ishl

	; HL = HL >> C (logical)
	.section .text.__sshru,"ax",@progbits
	.global	__sshru
__sshru:
	push	bc
	ld	b, c
	inc	b
	jr	.Lsshru_next
.Lsshru_loop:
	srl	h
	rr	l
.Lsshru_next:
	djnz	.Lsshru_loop
	pop	bc
	ret

	; HL = HL >> C (arithmetic)
	.section .text.__sshrs,"ax",@progbits
	.global	__sshrs
__sshrs:
	push	bc
	ld	b, c
	inc	b
	jr	.Lsshrs_next
.Lsshrs_loop:
	sra	h
	rr	l
.Lsshrs_next:
	djnz	.Lsshrs_loop
	pop	bc
	ret

	; Zero-extend HL and BC from 16 to 24 bits (the 16-bit divisions may change their
	; upper bytes). Clobbers flags.
	.section .text.agon_zext_hl_bc,"ax",@progbits
agon_zext_hl_bc:
	push	hl
	push	bc
	ld	hl, 2
	add	hl, sp
	ld	(hl), 0			; BCU
	ld	hl, 5
	add	hl, sp
	ld	(hl), 0			; HLU
	pop	bc
	pop	hl
	ret

	; Sign-extend HL and BC from 16 to 24 bits. Clobbers flags.
	.section .text.agon_sext_hl_bc,"ax",@progbits
agon_sext_hl_bc:
	push	af
	push	hl
	push	bc
	ld	hl, 1
	add	hl, sp
	ld	a, (hl)			; B
	rlca
	sbc	a, a
	inc	hl
	ld	(hl), a			; BCU
	inc	hl
	inc	hl
	ld	a, (hl)			; H
	rlca
	sbc	a, a
	inc	hl
	ld	(hl), a			; HLU
	pop	bc
	pop	hl
	pop	af
	ret

	; HL = HL / BC (unsigned)
	.section .text.__sdivu,"ax",@progbits
	.global	__sdivu
__sdivu:
	call	agon_zext_hl_bc
	jp	__idivu

	; HL = HL % BC (unsigned)
	.section .text.__sremu,"ax",@progbits
	.global	__sremu
__sremu:
	call	agon_zext_hl_bc
	jp	__iremu

	; HL = HL / BC (signed)
	.section .text.__sdivs,"ax",@progbits
	.global	__sdivs
__sdivs:
	call	agon_sext_hl_bc
	jp	__idivs

	; HL = HL % BC (signed)
	.section .text.__srems,"ax",@progbits
	.global	__srems
__srems:
	call	agon_sext_hl_bc
	jp	__irems

	; Z = (HL == 0), S = bit 15 of HL; the upper byte of HL is not looked at.
	.section .text.__scmpzero,"ax",@progbits
	.global	__scmpzero
__scmpzero:
	inc	h
	dec	h			; S = sign, Z = (H == 0)
	ret	nz
	inc	l
	dec	l
	ret	z			; Z = 1, S = 0
	jp	agon_ret_nz_p

; ---- 24-bit ---------------------------------------------------------------------------

	; UHL = UHL & UBC
	.section .text.__iand,"ax",@progbits
	.global	__iand
__iand:
	push	af
	ld	a, l
	and	a, c
	ld	l, a
	ld	a, h
	and	a, b
	ld	h, a
	push	hl
	push	bc
	ld	hl, 2
	add	hl, sp			; (hl) = BCU, (hl + 3) = HLU
	ld	a, (hl)
	inc	hl
	inc	hl
	inc	hl
	and	a, (hl)
	ld	(hl), a
	pop	bc
	pop	hl
	pop	af
	ret

	; UHL = UHL | UBC
	.section .text.__ior,"ax",@progbits
	.global	__ior
__ior:
	push	af
	ld	a, l
	or	a, c
	ld	l, a
	ld	a, h
	or	a, b
	ld	h, a
	push	hl
	push	bc
	ld	hl, 2
	add	hl, sp
	ld	a, (hl)
	inc	hl
	inc	hl
	inc	hl
	or	a, (hl)
	ld	(hl), a
	pop	bc
	pop	hl
	pop	af
	ret

	; UHL = UHL ^ UBC
	.section .text.__ixor,"ax",@progbits
	.global	__ixor
__ixor:
	push	af
	ld	a, l
	xor	a, c
	ld	l, a
	ld	a, h
	xor	a, b
	ld	h, a
	push	hl
	push	bc
	ld	hl, 2
	add	hl, sp
	ld	a, (hl)
	inc	hl
	inc	hl
	inc	hl
	xor	a, (hl)
	ld	(hl), a
	pop	bc
	pop	hl
	pop	af
	ret

	; UHL = ~UHL
	.section .text.__inot,"ax",@progbits
	.global	__inot
__inot:
	push	de
	ex	de, hl
	scf
	sbc	hl, hl			; -1
	or	a, a
	sbc	hl, de
	pop	de
	ret

	; UHL = -UHL
	.section .text.__ineg,"ax",@progbits
	.global	__ineg
__ineg:
	push	de
	ex	de, hl
	or	a, a
	sbc	hl, hl
	sbc	hl, de
	pop	de
	ret

	; UHL = UHL * UBC (low 24 bits): with x = x2:x1:x0 and y = y2:y1:y0,
	; x0*y0 + ((x0*y1 + x1*y0) << 8) + ((x0*y2 + x1*y1 + x2*y0) << 16).
	.section .text.__imulu,"ax",@progbits
	.global	__imulu
__imulu:
	push	ix
	push	af
	push	de
	push	bc
	push	hl
	ld	ix, 0
	add	ix, sp			; (ix + 0..2) = x, (ix + 3..5) = y
	ld	d, (ix + 0)
	ld	e, (ix + 5)
	mlt	de
	ld	a, e			; x0*y2
	ld	d, (ix + 1)
	ld	e, (ix + 4)
	mlt	de
	add	a, e			; + x1*y1
	ld	d, (ix + 2)
	ld	e, (ix + 3)
	mlt	de
	add	a, e			; + x2*y0: byte 2, before the carries from below
	ld	d, (ix + 0)
	ld	e, (ix + 4)
	mlt	de			; x0*y1
	add	a, d
	ld	b, (ix + 1)
	ld	c, (ix + 3)
	mlt	bc			; x1*y0
	add	a, b
	ld	b, e			; B, C = low bytes of x0*y1, x1*y0
	ld	h, (ix + 0)
	ld	l, (ix + 3)
	mlt	hl			; x0*y0: L = byte 0
	ld	e, a
	ld	a, h			; byte 1 = H + B + C, carries into byte 2
	add	a, b
	jr	nc, .Limulu_c1
	inc	e
.Limulu_c1:
	add	a, c
	jr	nc, .Limulu_c2
	inc	e
.Limulu_c2:
	ld	(ix + 0), l
	ld	(ix + 1), a
	ld	(ix + 2), e
	pop	hl
	pop	bc
	pop	de
	pop	af
	pop	ix
	ret

	; Unsigned 24-bit division: UHL / UBC. Out: UDE = quotient, UHL = remainder.
	; Clobbers A, flags. The quotient bits shift into DE as the dividend shifts out of it.
	.section .text.agon_idvrmu,"ax",@progbits
agon_idvrmu:
	ex	de, hl
	or	a, a
	sbc	hl, hl
	ld	a, 24
.Lidvrmu_loop:
	ex	de, hl
	add	hl, hl
	ex	de, hl
	adc	hl, hl
	jr	c, .Lidvrmu_sub		; 25-bit remainder: above any divisor
	sbc	hl, bc			; (carry is clear)
	jr	nc, .Lidvrmu_set
	add	hl, bc
	jr	.Lidvrmu_next
.Lidvrmu_sub:
	or	a, a
	sbc	hl, bc
.Lidvrmu_set:
	inc	de
.Lidvrmu_next:
	dec	a
	jr	nz, .Lidvrmu_loop
	ret

	; UHL = UHL / UBC (unsigned)
	.section .text.__idivu,"ax",@progbits
	.global	__idivu
__idivu:
	push	af
	push	de
	call	agon_idvrmu
	ex	de, hl
	pop	de
	pop	af
	ret

	; UHL = UHL % UBC (unsigned)
	.section .text.__iremu,"ax",@progbits
	.global	__iremu
__iremu:
	push	af
	push	de
	call	agon_idvrmu
	pop	de
	pop	af
	ret

	; Signed 24-bit division: UHL / UBC. Out: UDE = quotient, UHL = remainder (with the
	; dividend's sign). Clobbers AF, BC.
	.section .text.agon_idvrms,"ax",@progbits
agon_idvrms:
	ld	de, 0			; D = remainder sign, E = quotient sign (bit 7)
	or	a, a
	sbc	hl, de			; flags of UHL
	jp	p, .Lidvrms_apos
	ld	de, 0x8080
	call	__ineg			; |dividend|
.Lidvrms_apos:
	push	hl
	or	a, a
	sbc	hl, hl
	adc	hl, bc			; flags of UBC
	jp	p, .Lidvrms_bpos
	or	a, a
	sbc	hl, hl
	sbc	hl, bc
	push	hl
	pop	bc			; |divisor|
	ld	a, e
	xor	a, 0x80
	ld	e, a
.Lidvrms_bpos:
	pop	hl
	push	de
	call	agon_idvrmu
	ex	(sp), hl		; HL = signs, (sp) = remainder
	ld	a, l
	bit	7, h
	pop	hl
	call	nz, __ineg
	rla
	ret	nc
	ex	de, hl
	call	__ineg
	ex	de, hl
	ret

	; UHL = UHL / UBC (signed)
	.section .text.__idivs,"ax",@progbits
	.global	__idivs
__idivs:
	push	af
	push	bc
	push	de
	call	agon_idvrms
	ex	de, hl
	pop	de
	pop	bc
	pop	af
	ret

	; UHL = UHL % UBC (signed)
	.section .text.__irems,"ax",@progbits
	.global	__irems
__irems:
	push	af
	push	bc
	push	de
	call	agon_idvrms
	pop	de
	pop	bc
	pop	af
	ret

	; UHL = UHL << C
	.section .text.__ishl,"ax",@progbits
	.global	__ishl
__ishl:
	push	bc
	ld	b, c
	inc	b
	jr	.Lishl_next
.Lishl_loop:
	add	hl, hl
.Lishl_next:
	djnz	.Lishl_loop
	pop	bc
	ret

	; UHL = UHL >> C (logical)
	.section .text.__ishru,"ax",@progbits
	.global	__ishru
__ishru:
	push	af
	push	bc
	push	de
	push	hl
	ld	e, 0
	jr	agon_ishr

	; UHL = UHL >> C (arithmetic)
	.section .text.__ishrs,"ax",@progbits
	.global	__ishrs
__ishrs:
	push	af
	push	bc
	push	de
	push	hl
	ld	hl, 2
	add	hl, sp
	ld	a, (hl)			; HLU
	rlca
	sbc	a, a
	ld	e, a
	; fall through

	; Shift the UHL pushed last right by C, filling with E. Pops what __ishru/__ishrs push.
agon_ishr:
	ld	hl, 0
	add	hl, sp
	ld	b, 3
	call	agon_shr_mem
	pop	hl
	pop	de
	pop	bc
	pop	af
	ret

	; UHL = UHL >> 1 (logical)
	.section .text.__ishru_1,"ax",@progbits
	.global	__ishru_1
__ishru_1:
	push	hl			; (sp) = L, (sp + 1) = H, (sp + 2) = U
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

	; Z = (UHL == 0), S = bit 23 of UHL
	.section .text.__icmpzero,"ax",@progbits
	.global	__icmpzero
__icmpzero:
	push	bc
	ld	bc, 0
	or	a, a
	sbc	hl, bc
	pop	bc
	ret

	; E:UHL = UHL sign-extended to 32 bits
	.section .text.__itol,"ax",@progbits
	.global	__itol
__itol:
	push	af
	push	hl
	ld	hl, 2
	add	hl, sp
	ld	a, (hl)			; HLU
	rlca
	sbc	a, a
	ld	e, a
	pop	hl
	pop	af
	ret

; ---- frames, indirect calls, flags ----------------------------------------------------

	; Function entry with a frame (optimising for size): push IX, IX = SP, then
	; SP += HL (HL = minus the frame size). Clobbers DE, HL.
	.section .text.__frameset,"ax",@progbits
	.global	__frameset
__frameset:
	pop	de			; return address
	push	ix
	ld	ix, 0
	add	ix, sp
	add	hl, sp
	ld	sp, hl
	ex	de, hl
	jp	(hl)

	; __frameset with no locals: push IX, IX = SP. Clobbers HL.
	.section .text.__frameset0,"ax",@progbits
	.global	__frameset0
__frameset0:
	pop	hl
	push	ix
	ld	ix, 0
	add	ix, sp
	jp	(hl)

	; Calls through a register: `call __indcallhl` is `call (hl)`.
	.section .text.__indcallhl,"ax",@progbits
	.global	__indcallhl
__indcallhl:
	jp	(hl)

	.section .text.__indcall,"ax",@progbits
	.global	__indcall
__indcall:
	jp	(iy)

	.section .text.__indcallix,"ax",@progbits
	.global	__indcallix
__indcallix:
	jp	(ix)

	; S = S xor 1. The backend calls this (`call pe, __setflag`) after a signed compare
	; helper, which may leave "less than" as S xor V like a subtraction.
	.section .text.__setflag,"ax",@progbits
	.global	__setflag
__setflag:
	push	hl
	push	af
	ld	hl, 0
	add	hl, sp
	ld	a, (hl)
	xor	a, 0x80
	ld	(hl), a			; F
	pop	af
	pop	hl
	ret

	; Return with Z = 0, S = 0, P/V = 0 and all registers preserved.
	.section .text.agon_ret_nz_p,"ax",@progbits
	.global	agon_ret_nz_p
agon_ret_nz_p:
	push	hl
	push	af
	ld	hl, 0
	add	hl, sp
	ld	(hl), 0			; F
	pop	af
	pop	hl
	ret
