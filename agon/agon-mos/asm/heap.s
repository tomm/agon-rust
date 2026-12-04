; Heap growth for AgonDev's malloc (libagon.a's malloc.c.o calls _sbrk).
;
; AgonDev's linker.conf puts the heap between the end of .bss (___heapbot) and
; ___heaptop, which is also where the stack starts (__stack): heap and stack
; grow towards each other. libagon.a's sbrk only checks against ___heaptop, so
; a growing heap was handed memory in use by the stack. This one also refuses
; to move the break above SP - _agon_stack_reserve (SP when sbrk is called),
; so malloc returns NULL and Rust reports an allocation failure instead. The
; reserve is a variable (default 4 KiB) that agon_mos::set_stack_reserve sets.
; Being in the runtime archive, which precedes libagon.a, it replaces
; libagon.a's sbrk.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

	; void *sbrk(int incr): old break, or NULL (0) if the heap cannot grow.
	.section .text.sbrk,"ax",@progbits
	.global	_sbrk
_sbrk:
	ld	iy, 0
	add	iy, sp
	ld	hl, (iy + 3)		; incr
	ld	de, (__sbrkbase)
	add	hl, de			; new break
	jr	c, .Lfail
	ex	de, hl			; de = new break, hl = old break
	push	hl
	; new break <= ___heaptop
	ld	hl, ___heaptop
	or	a, a
	sbc	hl, de
	jr	c, .Lfail_pop
	; new break <= SP - _agon_stack_reserve
	ld	hl, 0
	add	hl, sp
	ld	bc, (_agon_stack_reserve)
	or	a, a
	sbc	hl, bc			; carry: SP < reserve
	jr	c, .Lfail_pop
	sbc	hl, de			; (carry is clear)
	jr	c, .Lfail_pop
	pop	hl			; old break
	ld	(__sbrkbase), de
	ret
.Lfail_pop:
	pop	hl
.Lfail:
	or	a, a
	sbc	hl, hl
	ret

	; Bytes kept free below the stack pointer (C: size_t agon_stack_reserve).
	.section .data.agon_stack_reserve,"aw",@progbits
	.global	_agon_stack_reserve
_agon_stack_reserve:
	.d24	4096

	; The break. Same name as libagon.a's, because AgonDev's crt0 resets it to
	; ___heapbot at startup.
	.section .data.sbrkbase,"aw",@progbits
	.global	__sbrkbase
__sbrkbase:
	.d24	___heapbot
