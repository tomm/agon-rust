; 48- and 64-bit runtime helpers for the eZ80 LLVM backend (see int.s for the contract),
; built on byte-loop routines over little-endian values in memory: each helper pushes its
; operands, runs the routine on those copies and pops the result. Operands:
;   48-bit: UDE:UHL op UIY:UBC (shift amount in C); result in UDE:UHL.
;   64-bit: BC:UDE:UHL op the 64-bit value on the stack (above the return address; a shift
;           amount takes a 24-bit slot there); result in BC:UDE:UHL. The upper byte of BC
;           may change.
; Compares return flags only. 32-bit multiplication (int32.s) uses agon_mul_mem too.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

; ---- byte-loop routines ---------------------------------------------------------------

	; (IX) += (IY), B bytes. Clobbers AF, B, IX, IY.
	.section .text.agon_add_mem,"ax",@progbits
agon_add_mem:
	or	a, a
.Ladd_loop:
	ld	a, (ix + 0)
	adc	a, (iy + 0)
	ld	(ix + 0), a
	inc	ix
	inc	iy
	djnz	.Ladd_loop
	ret

	; (IX) -= (IY), B bytes. Clobbers AF, B, IX, IY.
	.section .text.agon_sub_mem,"ax",@progbits
agon_sub_mem:
	or	a, a
.Lsub_loop:
	ld	a, (ix + 0)
	sbc	a, (iy + 0)
	ld	(ix + 0), a
	inc	ix
	inc	iy
	djnz	.Lsub_loop
	ret

	; (IX) &= (IY), B bytes. Clobbers AF, B, IX, IY.
	.section .text.agon_and_mem,"ax",@progbits
agon_and_mem:
	ld	a, (ix + 0)
	and	a, (iy + 0)
	ld	(ix + 0), a
	inc	ix
	inc	iy
	djnz	agon_and_mem
	ret

	; (IX) |= (IY), B bytes. Clobbers AF, B, IX, IY.
	.section .text.agon_or_mem,"ax",@progbits
agon_or_mem:
	ld	a, (ix + 0)
	or	a, (iy + 0)
	ld	(ix + 0), a
	inc	ix
	inc	iy
	djnz	agon_or_mem
	ret

	; (IX) ^= (IY), B bytes. Clobbers AF, B, IX, IY.
	.section .text.agon_xor_mem,"ax",@progbits
agon_xor_mem:
	ld	a, (ix + 0)
	xor	a, (iy + 0)
	ld	(ix + 0), a
	inc	ix
	inc	iy
	djnz	agon_xor_mem
	ret

	; (HL) = -(HL), B bytes. Clobbers AF, B, HL.
	.section .text.agon_neg_mem,"ax",@progbits
agon_neg_mem:
	or	a, a
.Lneg_loop:
	ld	a, 0
	sbc	a, (hl)
	ld	(hl), a
	inc	hl
	djnz	.Lneg_loop
	ret

	; (HL) = ~(HL), B bytes. Clobbers AF, B, HL.
	.section .text.agon_not_mem,"ax",@progbits
agon_not_mem:
	ld	a, (hl)
	cpl
	ld	(hl), a
	inc	hl
	djnz	agon_not_mem
	ret

	; (HL) += 1, B bytes. Clobbers AF, B, HL.
	.section .text.agon_inc_mem,"ax",@progbits
agon_inc_mem:
	scf
.Linc_loop:
	ld	a, (hl)
	adc	a, 0
	ld	(hl), a
	inc	hl
	djnz	.Linc_loop
	ret

	; (HL) -= 1, B bytes. Clobbers AF, B, HL.
	.section .text.agon_dec_mem,"ax",@progbits
agon_dec_mem:
	scf
.Ldec_loop:
	ld	a, (hl)
	sbc	a, 0
	ld	(hl), a
	inc	hl
	djnz	.Ldec_loop
	ret

	; (HL) <<= C, B bytes (whole bytes first, then bits). Clobbers AF, BC, D, HL.
	.section .text.agon_shl_mem,"ax",@progbits
	.global	agon_shl_mem
agon_shl_mem:
	ld	a, c
	cp	a, 8
	jr	c, .Lshl_bits
	sub	a, 8
	ld	c, a
	push	hl			; move each byte up one place, from the top
	ld	d, b
.Lshl_top:
	dec	d
	jr	z, .Lshl_move_start
	inc	hl
	jr	.Lshl_top
.Lshl_move_start:
	ld	d, b
.Lshl_move:
	dec	d
	jr	z, .Lshl_zero
	dec	hl
	ld	a, (hl)
	inc	hl
	ld	(hl), a
	dec	hl
	jr	.Lshl_move
.Lshl_zero:
	ld	(hl), 0
	pop	hl
	jr	agon_shl_mem
.Lshl_bits:
	or	a, a
	ret	z
.Lshl_loop:
	push	hl
	ld	d, b
	or	a, a
.Lshl_rl:
	rl	(hl)
	inc	hl
	dec	d
	jr	nz, .Lshl_rl
	pop	hl
	dec	c
	jr	nz, .Lshl_loop
	ret

	; (HL) >>= C, B bytes, shifting in copies of E (0, or 0xFF for an arithmetic shift of a
	; negative value). Clobbers AF, BC, D, HL.
	.section .text.agon_shr_mem,"ax",@progbits
	.global	agon_shr_mem
agon_shr_mem:
	ld	a, c
	cp	a, 8
	jr	c, .Lshr_bits
	sub	a, 8
	ld	c, a
	push	hl			; move each byte down one place, from the bottom
	ld	d, b
.Lshr_move:
	dec	d
	jr	z, .Lshr_fill
	inc	hl
	ld	a, (hl)
	dec	hl
	ld	(hl), a
	inc	hl
	jr	.Lshr_move
.Lshr_fill:
	ld	(hl), e
	pop	hl
	jr	agon_shr_mem
.Lshr_bits:
	or	a, a
	ret	z
	ld	d, b
.Lshr_top:
	dec	d
	jr	z, .Lshr_loop
	inc	hl
	jr	.Lshr_top
.Lshr_loop:				; HL = the top byte
	push	hl
	ld	d, b
	ld	a, e
	rlca				; carry = the fill bit
.Lshr_rr:
	rr	(hl)
	dec	hl
	dec	d
	jr	nz, .Lshr_rr
	pop	hl
	dec	c
	jr	nz, .Lshr_loop
	ret

	; Flags of (IX) - (IY), B bytes: Z = equal, C = less, unsigned (agon_cmp_mem) or
	; signed (agon_cmps_mem). Clobbers A, B, DE, IX, IY.
	.section .text.agon_cmp_mem,"ax",@progbits
agon_cmp_mem:
	ld	de, 0
	ld	e, b
	dec	de
	add	ix, de			; the top bytes
	add	iy, de
.Lcmp_loop:
	ld	a, (ix + 0)
	cp	a, (iy + 0)
	ret	nz
	dec	ix
	dec	iy
	djnz	.Lcmp_loop
	ret				; Z = 1, C = 0

agon_cmps_mem:
	ld	de, 0
	ld	e, b
	dec	de
	add	ix, de
	add	iy, de
	ld	a, (iy + 0)		; the top bytes, as unsigned with the signs flipped
	xor	a, 0x80
	ld	e, a
	ld	a, (ix + 0)
	xor	a, 0x80
	cp	a, e
	ret	nz
	dec	ix
	dec	iy
	dec	b			; (C is still 0)
	ret	z
	jr	.Lcmp_loop

	; (IX) = (IX) * (IY), B bytes: the low half of the product, schoolbook with MLT. Row i
	; adds x[i] * y into x[i..]; going from the top row down, x[i] is read before any row
	; writes it. Clobbers AF, BC, DE, HL, IY.
	.section .text.agon_mul_mem,"ax",@progbits
	.global	agon_mul_mem
agon_mul_mem:
	ld	c, b			; C = n
.Lmul_outer:
	dec	b			; B = i
	push	bc
	push	iy
	lea	hl, ix + 0
	ld	de, 0
	ld	e, b
	add	hl, de			; &x[i]
	ld	d, (hl)			; t = x[i]
	ld	(hl), 0
	inc	d
	dec	d
	jr	z, .Lmul_row_done
	ld	a, c
	sub	a, b
	ld	c, a			; bytes from x[i] up
	ld	b, d
	call	.Lmul_row
.Lmul_row_done:
	pop	iy
	pop	bc
	inc	b
	dec	b
	jr	nz, .Lmul_outer
	ret

	; Add B * y into the C bytes at HL. Clobbers AF, C, DE, HL, IY.
.Lmul_row:
	ld	d, b
	ld	e, (iy + 0)
	mlt	de
	ld	a, (hl)
	add	a, e
	ld	(hl), a
	dec	c
	ret	z
	inc	hl
	inc	iy
	ld	a, (hl)
	adc	a, d
	ld	(hl), a
	jr	nc, .Lmul_row
	push	hl			; carry into the bytes above
	push	bc
.Lmul_carry:
	dec	c
	jr	z, .Lmul_carried
	inc	hl
	inc	(hl)
	jr	z, .Lmul_carry
.Lmul_carried:
	pop	bc
	pop	hl
	jr	.Lmul_row

	; Division of the B-byte values (B at most 8) at IX (dividend) and IY (divisor): the
	; quotient or the remainder replaces the dividend. C = mode: bit 0 = remainder, bit 1 =
	; signed (the remainder has the dividend's sign). Restoring shift-subtract in a 32-byte
	; frame; offsets from IX once it is set up:
	;   0..7   the dividend, becoming the quotient, in bytes 8-n..7 (so it runs into R)
	;   8..15  R, the remainder
	;   16..23 the divisor
	;   24..26 address of the dividend's low byte
	;   27 bits left, 28 mode, 29 remainder sign, 30 n, 31 quotient sign
	;   32..34 the divisor's address, 35..37 the dividend's (pushed), 38 return address
	; Clobbers AF, BC, DE, HL, IX, IY.
	.section .text.agon_div_mem,"ax",@progbits
agon_div_mem:
	push	ix
	push	iy
	ld	hl, -32
	add	hl, sp
	ld	sp, hl
	push	hl
	pop	ix
	ld	(ix + 30), b
	ld	(ix + 28), c
	lea	hl, ix + 0
	ld	b, 24
.Ldiv_zero:
	ld	(hl), 0
	inc	hl
	djnz	.Ldiv_zero
	lea	hl, ix + 8
	ld	de, 0
	ld	e, (ix + 30)
	or	a, a
	sbc	hl, de
	ld	(ix + 24), hl
	ex	de, hl
	ld	hl, (ix + 35)
	ld	bc, 0
	ld	c, (ix + 30)
	ldir				; the dividend
	lea	de, ix + 16
	ld	hl, (ix + 32)
	ld	c, (ix + 30)		; (B and BCU are 0 after LDIR)
	ldir				; the divisor
	bit	1, (ix + 28)
	jr	z, .Ldiv_start
	ld	a, (ix + 7)		; the dividend's top byte
	ld	(ix + 29), a
	ld	(ix + 31), a
	rla
	jr	nc, .Ldiv_xpos
	ld	hl, (ix + 24)
	ld	b, (ix + 30)
	call	agon_neg_mem
.Ldiv_xpos:
	lea	hl, ix + 15
	ld	de, 0
	ld	e, (ix + 30)
	add	hl, de			; the divisor's top byte
	ld	a, (hl)
	xor	a, (ix + 31)
	ld	(ix + 31), a
	bit	7, (hl)
	jr	z, .Ldiv_start
	lea	hl, ix + 16
	ld	b, (ix + 30)
	call	agon_neg_mem
.Ldiv_start:
	ld	a, (ix + 30)
	add	a, a
	add	a, a
	add	a, a
	ld	(ix + 27), a
.Ldiv_loop:
	ld	hl, (ix + 24)		; shift dividend:R left
	ld	a, (ix + 30)
	add	a, a
	ld	b, a
	or	a, a
.Ldiv_shift:
	rl	(hl)
	inc	hl
	djnz	.Ldiv_shift
	sbc	a, a
	ld	e, a			; 0xFF: R overflowed, so it is above the divisor
	lea	iy, ix + 8
	ld	b, (ix + 30)
	or	a, a
.Ldiv_sub:
	ld	a, (iy + 0)
	sbc	a, (iy + 8)
	ld	(iy + 0), a
	inc	iy
	djnz	.Ldiv_sub
	jr	nc, .Ldiv_fits
	inc	e
	jr	z, .Ldiv_fits
	lea	iy, ix + 8		; put R back
	ld	b, (ix + 30)
	or	a, a
.Ldiv_add:
	ld	a, (iy + 0)
	adc	a, (iy + 8)
	ld	(iy + 0), a
	inc	iy
	djnz	.Ldiv_add
	jr	.Ldiv_next
.Ldiv_fits:
	ld	hl, (ix + 24)
	inc	(hl)			; a quotient bit
.Ldiv_next:
	dec	(ix + 27)
	jr	nz, .Ldiv_loop
	ld	hl, (ix + 24)
	ld	a, (ix + 31)
	bit	0, (ix + 28)
	jr	z, .Ldiv_result
	lea	hl, ix + 8
	ld	a, (ix + 29)
.Ldiv_result:
	bit	1, (ix + 28)
	jr	z, .Ldiv_copy
	rla
	jr	nc, .Ldiv_copy
	push	hl
	ld	b, (ix + 30)
	call	agon_neg_mem
	pop	hl
.Ldiv_copy:
	ld	de, (ix + 35)
	ld	bc, 0
	ld	c, (ix + 30)
	ldir
	lea	hl, ix + 38
	ld	sp, hl
	ret

	; Tails of the compare helpers: set the F pushed last from the flags of agon_cmp_mem or
	; agon_cmps_mem (unsigned: Z and C; signed: Z and S), pop the frame and return.
	.section .text.agon_cmp_ret,"ax",@progbits
agon_cmp_ret_u:
	ld	c, 0
	jr	nz, .Lcmp_ret_u_ne
	ld	c, 0x40			; Z
.Lcmp_ret_u_ne:
	jr	nc, agon_cmp_ret
	inc	c			; C
	jr	agon_cmp_ret
agon_cmp_ret_s:
	ld	c, 0
	jr	nz, .Lcmp_ret_s_ne
	ld	c, 0x40			; Z
.Lcmp_ret_s_ne:
	jr	nc, agon_cmp_ret
	set	7, c			; S
agon_cmp_ret:
	ld	hl, 0
	add	hl, sp
	ld	(hl), c
	pop	af
	pop	hl
	pop	de
	pop	bc
	pop	iy
	pop	ix
	ret

; ---- helpers --------------------------------------------------------------------------

	; Binary operation on the pushed registers: x = UDE:UHL (48-bit, y = UIY:UBC) or
	; BC:UDE:UHL (64-bit, y on the stack); IX = x, IY = y, B = n, C = mode.
	.macro	BINARY name, routine, n, mode=0
	.section .text.\name,"ax",@progbits
	.global	\name
\name:
	push	af
	push	ix
	push	iy
	push	bc
	push	de
	push	hl
	ld	ix, 0
	add	ix, sp
	.if	\n == 8
	lea	iy, ix + 21
	.else
	lea	iy, ix + 6
	.endif
	ld	bc, (\n << 8) | \mode
	call	\routine
	pop	hl
	pop	de
	pop	bc
	pop	iy
	pop	ix
	pop	af
	ret
	.endm

	; Unary operation on the pushed UDE:UHL (n = 6) or BC:UDE:UHL (n = 8): HL = x, B = n.
	.macro	UNARY name, routine, n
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

	; Compare of the pushed x with y (as for BINARY), via agon_cmp_ret_u/s.
	.macro	COMPARE name, routine, ret, n
	.section .text.\name,"ax",@progbits
	.global	\name
\name:
	push	ix
	push	iy
	push	bc
	push	de
	push	hl
	push	af
	ld	ix, 3
	add	ix, sp
	.if	\n == 8
	lea	iy, ix + 18
	.else
	lea	iy, ix + 6
	.endif
	ld	b, \n
	call	\routine
	jp	\ret
	.endm

	BINARY	__i48add, agon_add_mem, 6
	BINARY	__i48sub, agon_sub_mem, 6
	BINARY	__i48and, agon_and_mem, 6
	BINARY	__i48or, agon_or_mem, 6
	BINARY	__i48xor, agon_xor_mem, 6
	BINARY	__i48mulu, agon_mul_mem, 6
	BINARY	__i48divu, agon_div_mem, 6, 0
	BINARY	__i48remu, agon_div_mem, 6, 1
	BINARY	__i48divs, agon_div_mem, 6, 2
	BINARY	__i48rems, agon_div_mem, 6, 3
	UNARY	__i48not, agon_not_mem, 6
	UNARY	__i48neg, agon_neg_mem, 6
	UNARY	__i48add_1, agon_inc_mem, 6
	UNARY	__i48sub_1, agon_dec_mem, 6
	COMPARE	__i48cmpu, agon_cmp_mem, agon_cmp_ret_u, 6
	COMPARE	__i48cmps, agon_cmps_mem, agon_cmp_ret_s, 6

	BINARY	__lladd, agon_add_mem, 8
	BINARY	__llsub, agon_sub_mem, 8
	BINARY	__lland, agon_and_mem, 8
	BINARY	__llor, agon_or_mem, 8
	BINARY	__llxor, agon_xor_mem, 8
	BINARY	__llmulu, agon_mul_mem, 8
	BINARY	__lldivu, agon_div_mem, 8, 0
	BINARY	__llremu, agon_div_mem, 8, 1
	BINARY	__lldivs, agon_div_mem, 8, 2
	BINARY	__llrems, agon_div_mem, 8, 3
	UNARY	__llnot, agon_not_mem, 8
	UNARY	__llneg, agon_neg_mem, 8
	UNARY	__lladd_1, agon_inc_mem, 8
	UNARY	__llsub_1, agon_dec_mem, 8
	COMPARE	__llcmpu, agon_cmp_mem, agon_cmp_ret_u, 8
	COMPARE	__llcmps, agon_cmps_mem, agon_cmp_ret_s, 8

	; UDE:UHL = UDE:UHL << C
	.section .text.__i48shl,"ax",@progbits
	.global	__i48shl
__i48shl:
	push	af
	push	bc
	push	de
	push	hl
	ld	hl, 0
	add	hl, sp
	ld	b, 6
	call	agon_shl_mem
	jr	agon_shift_ret

	; UDE:UHL = UDE:UHL >> C (logical)
	.section .text.__i48shru,"ax",@progbits
	.global	__i48shru
__i48shru:
	push	af
	push	bc
	push	de
	push	hl
	ld	e, 0
	jr	agon_i48shr

	; UDE:UHL = UDE:UHL >> C (arithmetic)
	.section .text.__i48shrs,"ax",@progbits
	.global	__i48shrs
__i48shrs:
	push	af
	push	bc
	push	de
	push	hl
	ld	hl, 5
	add	hl, sp
	ld	a, (hl)			; DEU
	rlca
	sbc	a, a
	ld	e, a
agon_i48shr:
	ld	hl, 0
	add	hl, sp
	ld	b, 6
	call	agon_shr_mem
	; fall through

	; Pop what the shift helpers push and return.
agon_shift_ret:
	pop	hl
	pop	de
	pop	bc
	pop	af
	ret

	; BC:UDE:UHL = BC:UDE:UHL << (the amount on the stack)
	.section .text.__llshl,"ax",@progbits
	.global	__llshl
__llshl:
	push	af
	push	bc
	push	de
	push	hl
	ld	hl, 15
	add	hl, sp
	ld	c, (hl)			; the amount
	ld	hl, 0
	add	hl, sp
	ld	b, 8
	call	agon_shl_mem
	jr	agon_shift_ret

	; BC:UDE:UHL = BC:UDE:UHL >> (the amount on the stack) (logical)
	.section .text.__llshru,"ax",@progbits
	.global	__llshru
__llshru:
	push	af
	push	bc
	push	de
	push	hl
	ld	e, 0
	jr	agon_llshr

	; BC:UDE:UHL = BC:UDE:UHL >> (the amount on the stack) (arithmetic)
	.section .text.__llshrs,"ax",@progbits
	.global	__llshrs
__llshrs:
	push	af
	push	bc
	push	de
	push	hl
	ld	a, b
	rlca
	sbc	a, a
	ld	e, a
agon_llshr:
	ld	hl, 15
	add	hl, sp
	ld	c, (hl)
	ld	hl, 0
	add	hl, sp
	ld	b, 8
	call	agon_shr_mem
	jr	agon_shift_ret

	; Z = (UDE:UHL == 0), S = bit 47
	.section .text.__i48cmpzero,"ax",@progbits
	.global	__i48cmpzero
__i48cmpzero:
	push	bc
	ld	bc, 0
	ex	de, hl
	or	a, a
	sbc	hl, bc			; S = sign, Z = (UDE == 0)
	ex	de, hl
	jr	nz, .Li48cmpzero_done
	or	a, a
	sbc	hl, bc
	jr	nz, .Li48cmpzero_nz
.Li48cmpzero_done:
	pop	bc
	ret
.Li48cmpzero_nz:
	pop	bc
	jp	agon_ret_nz_p

	; Z = (BC:UDE:UHL == 0), S = bit 63; BCU is not looked at.
	.section .text.__llcmpzero,"ax",@progbits
	.global	__llcmpzero
__llcmpzero:
	inc	b
	dec	b			; S = sign, Z = (B == 0)
	ret	nz
	inc	c
	dec	c
	jp	nz, agon_ret_nz_p
	add	hl, bc			; HL unchanged; Z = (UHL == 0)
	or	a, a
	sbc	hl, bc
	jp	nz, agon_ret_nz_p
	ex	de, hl
	add	hl, bc			; Z = (UDE == 0)
	or	a, a
	sbc	hl, bc
	ex	de, hl
	ret	z			; Z = 1, S = 0
	jp	agon_ret_nz_p
