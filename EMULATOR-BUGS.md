# Handover: fab-agon-emulator hostfs differences from MOS FatFs

Found while writing `agon_mos::fs` (the Rust wrappers for MOS's `ffs_*` FatFs calls,
2026-12-03). They apply only to the emulator's **hostfs** mode (`--sdcard <dir>`, the
default; `agon-rust-run` uses it unless told otherwise: `cargo run` gives fab-agon-emulator
the target directory as SD card). With `--sdcard-img <FAT image>`, MOS's own FatFs runs,
and `examples/files` passes in full there.

Emulator checked: `~/mycode/agon/fab-agon-emulator`, `v1.2.6` (commit `9195e0f`), MOS 3.0.2.
All code references are to `agon-ez80-emulator/src/agon_machine.rs` (the `hostfs_mos_f_*`
functions) and `agon-ez80-emulator/src/mos.rs`.

## How hostfs works (and why most of these happen)

`execute_instruction` checks whether PC is at the address of one of MOS's internal FatFs
functions (`f_open`, `f_write`, …, `mos_map` in `mos.rs`). If it is, it runs a Rust
implementation on host files and returns to the caller. Open files and directories are
kept in `HashMap`s **keyed by the address of the guest's `FIL`/`DIR` struct**. Only a few
fields of those structs are written: `FIL` is zeroed apart from `obj.objsize` and `fptr`,
and `DIR` is not touched at all. MOS functions that are not trapped, or MOS code that reads
struct fields directly (`ffs_fsize` and `ffs_ftell` read `objsize` and `fptr`), then see
values real FatFs would never produce.

**Observed** = seen in a test run. **Source** = read in the code, not yet reproduced.

## Bugs, most important first

### 1. Open `FIL`/`DIR` can't move (observed)
`open_files`/`open_dirs` are looked up by the struct's address. If a program copies or
moves an open `FIL`, every later call on it fails with `FR_DISK_ERR` (1). Our first
`File` held the `FIL` inline, so returning the `File` from `open` moved it, and the first
write failed. Real FatFs keeps no pointer to the `FIL` (`FF_FS_LOCK = 0`; `FF_FS_TINY`
means `dir_ptr` points into the volume's `win`, not into the `FIL`), so a copied `FIL`
should keep working there. That last part is from the FatFs design, not tested on hardware.
`agon-mos` now boxes the `FIL`/`DIR`, so it works either way.
*Fix idea:* store a handle in the `FIL` (e.g. in `obj.sclust` or `dir_sect`, which MOS
code doesn't read for hostfs files) and look up by that, or document the restriction.

### 2. `f_write`/`f_putc` don't update `obj.objsize` (observed)
Only `fptr` is updated. `ffs_fsize` then returns the size at open time: 0 after
`create` + writing 3 bytes. As a result, seeking from the end (`SeekFrom::End`) lands in
the wrong place, and `File::metadata().len()` is wrong.
*Fix:* after each write, `objsize = max(objsize, fptr)`, as `f_truncate` already does.

### 3. `f_sync` is not trapped (observed)
It is commented out in the trap list ("never referenced in MOS"), but MOS's `ffs_fsync`
(0x86) does reach it. The real `f_sync` then runs on the zeroed `FIL`, fails `validate()`
and returns `FR_INVALID_OBJECT` (9). Any program that syncs fails.
*Fix:* trap it as `File::sync_all` (or a no-op), returning `FR_OK`.

### 4. `f_open` mode bits are mapped wrongly (source)
`hostfs_mos_f_open`:
- `FA_CREATE_NEW` (0x04) uses `.create(true)` rather than `.create_new(true)`, so an
  existing file is opened instead of failing with `FR_EXIST` (8).
- `FA_OPEN_ALWAYS` (0x10) is not handled (its constant in `mos.rs` is commented out).
  Because `mode & FA_OPEN_APPEND (0x30) != 0` is also true for 0x10, `FA_OPEN_ALWAYS`
  opens the host file in **append mode**. A missing file is not created either (`create`
  is false), so the open fails with `FR_NO_FILE`.
- `FA_OPEN_APPEND` uses host `O_APPEND`: every write goes to the end, even after a seek.
  FatFs only moves the pointer to the end once, at open. `FIL.fptr` is also left at 0
  rather than set to the size, so `ffs_ftell` is wrong after an append open.
- Host errors other than "not found" all become `FR_DISK_ERR` (1). For example, a
  permission error should be `FR_DENIED` (7).

With `agon_mos::fs`, these affect `OpenOptions::create(true)` without truncate (sent as
`FA_OPEN_ALWAYS`) and `create_new`. `File::create` (`FA_CREATE_ALWAYS`) is fine.

### 5. `f_lseek` past the end doesn't extend the file (source; seen through #2)
Only the host file position and `fptr` change; `objsize` and the file length stay as they
were. FatFs extends a file opened for writing when you seek past its end, so
`File::set_len` (which grows a file by seeking) does nothing here. All errors also
return 1.

### 6. `FILINFO` contents (observed: seconds, size of directories; source: the rest)
`hostfs_set_filinfo_from_metadata`, used by `f_stat` and `f_readdir`:
- `ftime` stores seconds as-is; FAT stores seconds / 2 (bits 0–4). We saw 62 seconds;
  times with seconds ≥ 32 also corrupt the minute field.
- `fattrib` is only ever `AM_DIR` or 0. Real FatFs sets `AM_ARC` (0x20) on files (seen on
  the FAT image) and `AM_RDO` for read-only files. `AM_HID` and `AM_SYS` are never set.
- `fsize` for a directory is the host's size (e.g. 4096 on ext4); FatFs reports 0.
- `altname` (8.3 name) is never filled.
- Names that aren't UTF-8 panic (`to_str().unwrap()`).

### 7. `f_rename` replaces an existing destination (source)
It calls host `std::fs::rename`, which silently overwrites a file at the destination;
FatFs returns `FR_EXIST` (8). Every error other than "not found" returns 1, and "not
found" is always 4, even when the missing part is a directory (FatFs: `FR_NO_PATH`, 5).

### 8. Wrong error codes elsewhere (source)
- `f_chdir`: a missing path returns 4 (FatFs: `FR_NO_PATH`, 5); a path that is a file
  returns 1 (FatFs: 5).
- `f_opendir` on a file returns 1 (FatFs: `FR_NO_PATH`, 5).
- `f_stat("/")` succeeds and reports the name of the host's SD-card directory. FatFs
  returns `FR_INVALID_NAME` (6) for the root (and for `.`/`..`).

### 9. `f_getcwd` ignores the buffer length (source)
It writes the whole path and a NUL to the buffer whatever length was passed (`BC` in
`ffs_getcwd`), so a deep current directory overflows a small buffer.

### 10. Other untrapped functions (source)
`f_getfree`, `f_setlabel`, `f_puts` and `f_printf` are not trapped. Where MOS calls them
(e.g. `ffs_getfree`, 0xA2), they run real FatFs against a volume that isn't mounted. Not
tested. `f_mount` always succeeds.

### 11. Minor
- `f_write` reads guest memory one byte at a time and writes each byte with its own host
  `write`, which is slow for big writes. On an error partway through, `*bw` is left
  unset rather than set to the count written.
- `f_opendir` leaves the guest `DIR` uninitialized (`// XXX should clear the DIR struct`).

## Reproducing

```sh
cd agon && . tools/env.sh
export AGON_EMULATOR=agon-cli-emulator                                # headless, printing output
AGON_TIMEOUT=20 $CARGO_BIN run -p files --release                     # hostfs: fails (#2, seek from end)
AGON_SDCARD_IMG=1 AGON_TIMEOUT=30 $CARGO_BIN run -p files --release   # FAT image: 0 failures
```

`AGON_SDCARD_IMG=1` makes `tools/agon-rust-run` build a 32 MiB FAT image (`mkfs.fat`),
copy the program onto it (`mcopy`) and pass `--sdcard-img`. To see a single bug, edit
`examples/files/src/main.rs` (each check prints `ok`/`FAIL`). The emulator's own trace:
`debug_hostfs` in `AgonMachine`.

## What agon-mos does about it

Nothing emulator-specific: `agon_mos::fs` follows real FatFs behaviour, apart from boxing
the `FIL`/`DIR` (#1), which also suits real FatFs. Test file code with
`AGON_SDCARD_IMG=1`; `sdk/make-dist --test` does this for `examples/files`.
