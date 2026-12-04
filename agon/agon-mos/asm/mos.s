; MOS API wrappers for ADL-mode (24-bit) programs, target ez80-agon-mos.
;
; ADL C ABI of the (e)Z80 LLVM backend: arguments on the stack in 3-byte slots
; (narrower values are promoted), caller pops; results in HL (24-bit) or A
; (8-bit). IX is callee-saved. Startup code, exit and the runtime helpers come
; from AgonDev's libagon.a.
;
; Assembled with: ez80-none-elf-as -march=ez80+full

	.assume	adl = 1

	; void agon_putchar(uint8_t c)   -- VDU output (RST 10h)
	.section .text.agon_putchar,"ax",@progbits
	.global	_agon_putchar
_agon_putchar:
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

	; ---- MOS FatFs calls (agon_mos::fs) -----------------------------------
	;
	; uint8_t agon_ffs_xxx(arg1, arg2, arg3): calls MOS function A with
	; HL = arg1, DE = arg2, BC = arg3 (whichever the call uses; slots past the
	; real arguments are read but ignored) and returns A, the FRESULT/status.
	; IX is saved around the call (callee-saved in the C ABI).
	.section .text.agon_ffs,"ax",@progbits
agon_ffs_call:
	push	ix
	ld	iy, 0
	add	iy, sp
	ld	hl, (iy + 6)
	ld	de, (iy + 9)
	ld	bc, (iy + 12)
	rst.lil	0x08
	pop	ix
	ret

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
	jp	agon_ffs_call
_agon_ffs_fclose:		; (FIL *)
	ld	a, 0x81
	jp	agon_ffs_call
_agon_ffs_fread:
	ld	a, 0x82
	jp	agon_ffs_rw
_agon_ffs_fwrite:
	ld	a, 0x83
	jp	agon_ffs_rw
_agon_ffs_ftruncate:		; (FIL *): truncate at the file pointer
	ld	a, 0x85
	jp	agon_ffs_call
_agon_ffs_fsync:		; (FIL *)
	ld	a, 0x86
	jp	agon_ffs_call
_agon_ffs_ftell:		; (FIL *, uint32_t *pos)
	ld	a, 0x8D
	jp	agon_ffs_call
_agon_ffs_fsize:		; (FIL *, uint32_t *size)
	ld	a, 0x8F
	jp	agon_ffs_call
_agon_ffs_dopen:		; (DIR *, const char *path)
	ld	a, 0x91
	jp	agon_ffs_call
_agon_ffs_dclose:		; (DIR *)
	ld	a, 0x92
	jp	agon_ffs_call
_agon_ffs_dread:		; (DIR *, FILINFO *)
	ld	a, 0x93
	jp	agon_ffs_call
_agon_ffs_stat:		; (FILINFO *, const char *path)
	ld	a, 0x96
	jp	agon_ffs_call
_agon_ffs_unlink:		; (const char *path): file or empty directory
	ld	a, 0x97
	jp	agon_ffs_call
_agon_ffs_rename:		; (const char *from, const char *to)
	ld	a, 0x98
	jp	agon_ffs_call
_agon_ffs_mkdir:		; (const char *path)
	ld	a, 0x9B
	jp	agon_ffs_call
_agon_ffs_getcwd:		; (char *buf, size_t len): BC = length, so pass it third
	ld	a, 0x9E
	jp	agon_ffs_call
_agon_ffs_flseek_p:		; (FIL *, uint32_t *offset)
	ld	a, 0xA6
	jp	agon_ffs_call
_agon_ffs_chdir:		; (const char *path)
	ld	a, 0x9C
	jp	agon_ffs_call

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
