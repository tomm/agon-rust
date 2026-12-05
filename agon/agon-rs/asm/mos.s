; MOS API wrappers for ADL-mode (24-bit) programs, target ez80-agon-mos.
;
; ADL C ABI of the (e)Z80 LLVM backend: arguments on the stack in 3-byte slots
; (narrower values are promoted), caller pops; results in HL (24-bit) or A
; (8-bit). IX is callee-saved. Startup code, exit and the runtime helpers come
; from AgonDev's libagon.a.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

	; void agon_putch(uint8_t c)   -- VDU output (RST 10h)
	.section .text.agon_putch,"ax",@progbits
	.global	_agon_putch
_agon_putch:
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

	; void agon_exit(int code)   -- AgonDev's exit() returns to MOS
	.section .text.agon_exit,"ax",@progbits
	.global	_agon_exit
_agon_exit:
	jp	_exit

	; ---- Generic MOS call --------------------------------------------------
	;
	; agon_xxx(arg1, arg2, arg3): calls MOS function A with HL = arg1,
	; DE = arg2, BC = arg3 (whichever the call uses; slots past the real
	; arguments are read but ignored) and returns what MOS leaves in A (the
	; status) and HL. IX is saved around the call (callee-saved in the C ABI).
	.section .text.agon_mos_call,"ax",@progbits
agon_mos_call:
	push	ix
	ld	iy, 0
	add	iy, sp
	ld	hl, (iy + 6)
	ld	de, (iy + 9)
	ld	bc, (iy + 12)
	rst.lil	0x08
	pop	ix
	ret

	; ---- MOS FatFs calls (agon::fs) -----------------------------------
	;
	; uint8_t agon_ffs_xxx(...): agon_mos_call, returning the FRESULT/status.
	.section .text.agon_ffs,"ax",@progbits

	; uint8_t agon_ffs_fread/fwrite(FIL *, void *buf, size_t len, size_t *done)
	; MOS returns the FRESULT in A and the byte count in BC.
agon_ffs_rw:
	push	ix
	ld	iy, 0
	add	iy, sp
	ld	hl, (iy + 6)
	ld	de, (iy + 9)
	ld	bc, (iy + 12)
	rst.lil	0x08
	ld	iy, 0
	add	iy, sp
	ld	hl, (iy + 15)
	ld	(hl), bc
	pop	ix
	ret

	.global	_agon_ffs_fopen, _agon_ffs_fclose, _agon_ffs_fread, _agon_ffs_fwrite
	.global	_agon_ffs_ftruncate, _agon_ffs_fsync, _agon_ffs_ftell, _agon_ffs_fsize
	.global	_agon_ffs_dopen, _agon_ffs_dclose, _agon_ffs_dread, _agon_ffs_stat
	.global	_agon_ffs_unlink, _agon_ffs_rename, _agon_ffs_mkdir, _agon_ffs_getcwd
	.global	_agon_ffs_flseek_p, _agon_ffs_chdir
_agon_ffs_fopen:		; (FIL *, const char *path, uint8_t mode)
	ld	a, 0x80
	jp	agon_mos_call
_agon_ffs_fclose:		; (FIL *)
	ld	a, 0x81
	jp	agon_mos_call
_agon_ffs_fread:
	ld	a, 0x82
	jp	agon_ffs_rw
_agon_ffs_fwrite:
	ld	a, 0x83
	jp	agon_ffs_rw
_agon_ffs_ftruncate:		; (FIL *): truncate at the file pointer
	ld	a, 0x85
	jp	agon_mos_call
_agon_ffs_fsync:		; (FIL *)
	ld	a, 0x86
	jp	agon_mos_call
_agon_ffs_ftell:		; (FIL *, uint32_t *pos)
	ld	a, 0x8D
	jp	agon_mos_call
_agon_ffs_fsize:		; (FIL *, uint32_t *size)
	ld	a, 0x8F
	jp	agon_mos_call
_agon_ffs_dopen:		; (DIR *, const char *path)
	ld	a, 0x91
	jp	agon_mos_call
_agon_ffs_dclose:		; (DIR *)
	ld	a, 0x92
	jp	agon_mos_call
_agon_ffs_dread:		; (DIR *, FILINFO *)
	ld	a, 0x93
	jp	agon_mos_call
_agon_ffs_stat:		; (FILINFO *, const char *path)
	ld	a, 0x96
	jp	agon_mos_call
_agon_ffs_unlink:		; (const char *path): file or empty directory
	ld	a, 0x97
	jp	agon_mos_call
_agon_ffs_rename:		; (const char *from, const char *to)
	ld	a, 0x98
	jp	agon_mos_call
_agon_ffs_mkdir:		; (const char *path)
	ld	a, 0x9B
	jp	agon_mos_call
_agon_ffs_getcwd:		; (char *buf, size_t len): BC = length, so pass it third
	ld	a, 0x9E
	jp	agon_mos_call
_agon_ffs_flseek_p:		; (FIL *, uint32_t *offset)
	ld	a, 0xA6
	jp	agon_mos_call
_agon_ffs_chdir:		; (const char *path)
	ld	a, 0x9C
	jp	agon_mos_call

	; ---- mos_sysvars ------------------------------------------------------
	; SysVars *agon_mos_sysvars(void): MOS returns the pointer in IXU.
	.section .text.agon_mos_sysvars,"ax",@progbits
	.global	_agon_mos_sysvars
_agon_mos_sysvars:
	push	ix
	ld	a, 0x08
	rst.lil	0x08
	push	ix
	pop	hl
	pop	ix
	ret

	; uint8_t *agon_mos_getkbmap(void): MOS returns the pointer in IX.
	.section .text.agon_mos_getkbmap,"ax",@progbits
	.global	_agon_mos_getkbmap
_agon_mos_getkbmap:
	push	ix
	ld	a, 0x1E
	rst.lil	0x08
	push	ix
	pop	hl
	pop	ix
	ret

	; ---- Other MOS calls (agon::mos) ------------------------------------
	;
	; Through agon_mos_call (HL, DE, BC = the first three arguments), each in
	; its own section so that unused ones are dropped.
	.macro	mos_stub name, fn
	.section .text.\name,"ax",@progbits
	.global	_\name
_\name:
	ld	a, \fn
	jp	agon_mos_call
	.endm

	mos_stub agon_mos_geterror, 0x0F	; (char *buf, uint8_t code [E], size_t len)
	mos_stub agon_mos_oscli, 0x10		; uint8_t (const char *command)
	mos_stub agon_mos_getrtc, 0x12		; uint8_t length (char *buf): >= 32 bytes
	mos_stub agon_mos_setrtc, 0x13		; (const uint8_t time[6])
	mos_stub agon_mos_setintvector, 0x14	; void *previous [HL] (void *handler, uint8_t vector [E])
	mos_stub agon_mos_setkbvector, 0x1D	; (void *handler, -, uint8_t length [C]: 0 = 24-bit)
	mos_stub agon_mos_i2c_open, 0x1F	; (-, -, uint8_t frequency [C])
	mos_stub agon_mos_i2c_close, 0x20	; (void)
	mos_stub agon_mos_i2c_write, 0x21	; uint8_t (const void *buf, -, count << 8 | address [B, C])
	mos_stub agon_mos_i2c_read, 0x22	; uint8_t (void *buf, -, count << 8 | address [B, C])
	mos_stub agon_mos_unpackrtc, 0x23	; (void *buf, -, uint8_t flags [C])
	mos_stub agon_mos_sd_getunlockcode, 0x70	; (uint24_t *code)
	mos_stub agon_mos_sd_init, 0x71		; uint8_t (const uint24_t *code)
	mos_stub agon_mos_sd_readblocks, 0x72	; uint8_t (const SdAddr *, void *buf, uint16_t count)
	mos_stub agon_mos_sd_writeblocks, 0x73	; uint8_t (const SdAddr *, const void *buf, uint16_t count)

	; uint8_t agon_mos_uopen(const UART *settings)   -- 0x15, settings in IX
	.section .text.agon_mos_uopen,"ax",@progbits
	.global	_agon_mos_uopen
_agon_mos_uopen:
	push	ix
	ld	iy, 0
	add	iy, sp
	ld	ix, (iy + 6)
	ld	a, 0x15
	rst.lil	0x08
	pop	ix
	ret

	; void agon_mos_uclose(void)   -- 0x16
	.section .text.agon_mos_uclose,"ax",@progbits
	.global	_agon_mos_uclose
_agon_mos_uclose:
	push	ix
	ld	a, 0x16
	rst.lil	0x08
	pop	ix
	ret

	; int agon_mos_ugetc(void)   -- 0x17: the byte, or -1 if UART1 is not open
	; (MOS sets carry on success).
	.section .text.agon_mos_ugetc,"ax",@progbits
	.global	_agon_mos_ugetc
_agon_mos_ugetc:
	push	ix
	ld	a, 0x17
	rst.lil	0x08
	pop	ix
	ld	hl, -1
	ret	nc
	ld	hl, 0
	ld	l, a
	ret

	; uint8_t agon_mos_uputc(uint8_t c)   -- 0x18: nonzero if written, 0 if
	; UART1 is not open (MOS sets carry on success).
	.section .text.agon_mos_uputc,"ax",@progbits
	.global	_agon_mos_uputc
_agon_mos_uputc:
	push	ix
	ld	iy, 0
	add	iy, sp
	ld	c, (iy + 6)
	ld	a, 0x18
	rst.lil	0x08
	pop	ix
	sbc	a, a
	ret

	mos_stub agon_mos_pollkeyboardevent, 0x62	; uint8_t (-, KeyEvent *buf [DE]): 1 if an event

	; uint8_t agon_mos_setresetvector(void *handler, uint8_t rst, void **previous)
	;   -- 0x61 (MOS 3.2): returns the status, stores the previous handler
	.section .text.agon_mos_setresetvector,"ax",@progbits
	.global	_agon_mos_setresetvector
_agon_mos_setresetvector:
	push	ix
	ld	iy, 0
	add	iy, sp
	ld	hl, (iy + 6)
	ld	de, (iy + 9)
	ld	a, 0x61
	rst.lil	0x08
	ld	iy, 0
	add	iy, sp
	ld	de, (iy + 12)
	ex	de, hl
	ld	(hl), de
	pop	ix
	ret

	; uint8_t agon_mos_uart0_async_send(const void *data, size_t len)
	;   -- 0x25 (MOS 3.2), with agon_uart0_trampoline as the completion callback
	.section .text.agon_mos_uart0_async_send,"ax",@progbits
	.global	_agon_mos_uart0_async_send
_agon_mos_uart0_async_send:
	push	ix
	ld	iy, 0
	add	iy, sp
	ld	hl, (iy + 6)
	ld	bc, (iy + 9)
	ld	de, agon_uart0_trampoline
	ld	a, 0x25
	rst.lil	0x08
	pop	ix
	ret

	; ---- Calling Rust from MOS's interrupt handlers -----------------------
	;
	; MOS calls the keyboard vector (mos_setkbvector) and the UART0 send
	; callback (mos_uart0_async_send) from its UART0 interrupt handler,
	; having saved only AF, BC, DE and HL. agon_isr_call calls the C-ABI
	; function at HL with DE as its argument, saving everything else it might
	; use: IX, IY and the shadow registers.
	.section .text.agon_isr_call,"ax",@progbits
agon_isr_call:
	push	ix
	push	iy
	ex	af, af'
	push	af
	exx
	push	bc
	push	de
	push	hl
	exx
	push	de		; the argument
	ld	bc, 1f
	push	bc		; return address
	jp	(hl)
1:	pop	de
	exx
	pop	hl
	pop	de
	pop	bc
	exx
	pop	af
	ex	af, af'
	pop	iy
	pop	ix
	ret

	; The keyboard vector: calls agon_kb_handler(packet in DE).
	.section .bss.agon_kb_handler,"aw",@nobits
	.global	_agon_kb_handler
_agon_kb_handler:
	.skip	3

	.section .text.agon_kb_trampoline,"ax",@progbits
	.global	_agon_kb_trampoline
_agon_kb_trampoline:
	ld	hl, (_agon_kb_handler)
	jp	agon_isr_call

	; The UART0 send callback: clears agon_uart0_busy and calls
	; agon_uart0_handler(), if set.
	.section .bss.agon_uart0,"aw",@nobits
	.global	_agon_uart0_handler, _agon_uart0_busy
_agon_uart0_handler:
	.skip	3
_agon_uart0_busy:
	.skip	1

	.section .text.agon_uart0_trampoline,"ax",@progbits
agon_uart0_trampoline:
	xor	a, a
	ld	(_agon_uart0_busy), a
	ld	hl, (_agon_uart0_handler)
	ld	de, 0
	or	a, a
	sbc	hl, de
	ret	z
	jp	agon_isr_call
