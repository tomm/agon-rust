# Rust for the Agon Light — toolchain

A `no_std` Rust toolchain for Agon MOS programs, for x86-64 Linux. The target is
`ez80-agon-mos`: the eZ80 in ADL mode, with 24-bit `usize` and pointers and a flat address
space (programs load at `0x040000` and have up to 448 KiB). Programs use AgonDev's startup
code and `libagon.a` (its C library can be called too).

You get `core` and `alloc` (no `std`), `core::fmt` printing, a heap (`Box`, `Vec`,
`String`, `format!`, collections), integers of every width up to `u128`, `f32`/`f64` (IEEE
soft-float, including formatting and parsing), panics (print the message and exit to MOS)
and inline assembly (`asm!`).

## Contents

| Path | What |
| --- | --- |
| `env.sh` | source this: puts the toolchain on `PATH` and sets `RUSTC`, `AGONDEV`, `RUSTC_BOOTSTRAP` |
| `toolchain/` | `rustc` (built against CE-Programming's eZ80 LLVM fork), `cargo`, host `std` for build scripts, the `core`/`compiler_builtins` sources that `-Zbuild-std` compiles |
| `agondev/` | the parts of [AgonDev](https://github.com/AgonPlatform/agondev) used: GNU binutils for `ez80-none-elf` (assembler, linker, `objcopy`, …), `libagon.a` and `linker.conf` (startup code, C library). Missing if the tarball was made with `--no-agondev`: then install AgonDev and set `AGONDEV` |
| `agon-mos/` | runtime crate every program depends on: startup/exit, MOS calls, `print!`/`println!`, panic handler, global allocator, files and directories (`fs`, `io`, `env`), the runtime helpers the compiler calls |
| `bin/agon-rust-new` | creates a new project |
| `bin/agon-rust-run` | cargo runner: turns the linked ELF into a MOS `.bin` and runs it in fab-agon-emulator, or headless with `AGON_EMULATOR=agon-cli-emulator` (`AGON_SDCARD_IMG=1`: on a FAT SD card image; see Files) |
| `examples/` | `hello`, `smoke` (broad compiler test), `floats`, `asm`, `heap` (`alloc`), `files` (`agon_mos::fs`), `mos` (`agon_mos::mos`) |
| `VERSION` | the git commits this was built from |

## Requirements

* x86-64 Linux with glibc at least as new as the build machine's, `libz`, `libstdc++`,
  `libzstd`.
* A host C compiler/linker as `cc` (gcc or clang): cargo uses it for build scripts.
* Optional, to run programs on the PC: [fab-agon-emulator](https://github.com/tomm/fab-agon-emulator)'s
  `agon-cli-emulator` and its MOS firmware (`mos_platform.bin`).

The toolchain can live anywhere; `env.sh` finds it relative to itself.

## Quick start

```sh
$ . /path/to/agon-rust/env.sh
$ agon-rust-new mygame
$ cd mygame
$ cargo build --release
$ ls target/ez80-agon-mos/release/mygame.elf
```

`cargo run --release` also writes `mygame.bin` next to the ELF (and runs it, if an
emulator is configured, see below). The `.bin` is the program: copy it to the Agon's SD
card and `load mygame.bin` then `run` (programs are linked to run at `0x040000`, where
`load` puts them).

Try the examples:

```sh
$ cd /path/to/agon-rust/examples
$ cargo run -p hello --release
$ cargo run -p smoke --release
```

### Running in the emulator

`cargo run` starts [fab-agon-emulator](https://github.com/tomm/fab-agon-emulator) (it must be
on `PATH`) with `target/ez80-agon-mos/release/` as its SD card. `agon-rust-run` writes the
program there as a MOS executable (`mygame.bin`), with an `autoexec.txt` that loads and
runs it when MOS starts.

To run it headless instead and see its output in the terminal, as tests do, use the
emulator's `agon-cli-emulator`:

```sh
$ AGON_EMULATOR=agon-cli-emulator cargo run --release
agon-rust-run: target/ez80-agon-mos/release/mygame.bin (4211 bytes)
Hello from Rust on the Agon!
```

The program then runs for `AGON_TIMEOUT` seconds (default 10). `AGON_MOS=/path/to/mos.bin`
selects other MOS firmware.

## Writing programs

A program is a `no_std`, `no_main` crate with a C-ABI `main` returning the exit code:

```rust
#![no_std]
#![no_main]

use agon_mos::println;

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    println!("Hello from Rust on the Agon!");
    0
}
```

`agon_mos` provides `print!`/`println!` (VDU output), `putch`, `write`, `getkey`,
`exit`, `sysvars()` (MOS system variables: timer, keyboard, screen, mouse), a panic
handler, a heap, file access, and in `agon_mos::mos` other MOS API calls: error messages,
`oscli`, the real-time clock, interrupt, keyboard and restart vectors, keyboard events,
interrupt-driven sends to the VDP, UART1, I2C and raw SD card blocks. For anything else, call MOS with inline assembly (below).

### Heap

`agon_mos` sets up a global allocator (AgonDev's `malloc`/`free`, shared with C code), so
heap types work after `extern crate alloc;`:

```rust
extern crate alloc;
use alloc::{format, string::String, vec::Vec};

let mut v: Vec<u32> = (1..=10).collect();
v.push(11);
let s: String = format!("{} items, sum {}", v.len(), v.iter().sum::<u32>());
```

The heap is the RAM between the program's data and the stack (about 448 KiB minus the
program), less a reserve kept free below the stack pointer: 4 KiB by default. A program
that needs more stack calls `agon_mos::set_stack_reserve(bytes)` at the start of `main`,
before allocating (the heap never gives back memory it already took). The top of RAM, where
the stack starts, is `RAM_START + RAM_SIZE` in `.cargo/config.toml`; lower `RAM_SIZE` to
keep memory above the program's stack for other uses. When it runs out, `try_reserve`
returns an error and other allocations panic ("memory allocation of N bytes failed").
To use your own allocator, depend on `agon-mos` with `default-features = false,
features = ["panic-handler"]`.

### Files

`agon_mos::fs`, `agon_mos::io` and `agon_mos::env` give files and directories on the SD
card through MOS's FatFs calls (MOS 3.0 or later), with an API like `std`'s:

```rust
use agon_mos::fs::{self, File, OpenOptions};
use agon_mos::io::{Read, Seek, SeekFrom, Write};

fs::create_dir_all("saves")?;
let mut f = File::create("saves/slot1.dat")?;
write!(f, "level {}\n", 3)?;
f.write_all(&[1, 2, 3])?;

let text = fs::read_to_string("readme.txt")?;   // needs alloc (default)
for entry in fs::read_dir("/")? {
    let entry = entry?;
    println!("{} {}", entry.file_name(), entry.metadata()?.len());
}
```

`io::Read`/`Write`/`Seek` are this crate's own traits (there is no `std::io`); errors are
`io::Error`, with an `ErrorKind` and the FatFs status (`raw_os_error`). Paths are `&str`,
absolute or relative to the current directory (`env::set_current_dir`); MOS path prefixes
and system variables are not expanded. Each `File` owns its FatFs `FIL` (in a small heap
block, so `fs` needs the heap); there is no limit on open files beyond memory. See
`examples/files`.

To test file programs headless, run them with `AGON_SDCARD_IMG=1` too (needs `mkfs.fat`
and `mcopy` from dosfstools/mtools): the SD card is then a FAT image, served by MOS's own
FatFs. The default host-directory SD card emulates FatFs calls, not all of them faithfully
(e.g. `sync_all` fails and a file's size is not updated by writes).

### Inline assembly

`asm!` needs no feature attribute:

```rust
use core::arch::asm;

fn putc(c: u8) {
    // MOS putch: RST 10h with the character in A
    unsafe { asm!("rst.lil 0x10", in("a") c) };
}
```

Register classes for `asm!`: `reg` (`a b c d e h l`, 8-bit), `reg_pair` (`bc de hl`:
`u16`, or `usize`/pointers, the full 24-bit register), `reg_index` (`iy`); `ix` is the
frame pointer. Flags are clobbered unless `options(preserves_flags)`. See `examples/asm`.

C functions (e.g. AgonDev's C library) can be called with `extern "C"`;
`core::ffi::c_int` is 24 bits (an alias of `isize`), `c_long` 32. Output goes to
`target/ez80-agon-mos/<profile>/`.

### Profiles

New projects use `opt-level = "z"`, `lto = true` and `panic = "abort"` for both `dev`
and `release`. Release builds also use one codegen unit. Dev builds keep debug
assertions and overflow checks, which make programs much bigger.

## Things to know

* The toolchain is a nightly-style compiler; `env.sh` sets `RUSTC_BOOTSTRAP=1` so that
  `-Zbuild-std` works. It also puts this `cargo` first on
  `PATH`; in another shell your normal Rust toolchain is unaffected.
* `core`, `alloc` and `compiler_builtins` are compiled from source for each project on its first
  build (`-Zbuild-std`, configured in `.cargo/config.toml`); that takes a minute. The
  first build may also need network access to fetch the crate index for the standard
  library's dependencies.
* No `std`, threads or atomics.
* Programs must not be put in the same cargo workspace as crates for other targets: the
  config applies `-Zbuild-std` to everything.
* After replacing the toolchain with a newer build, run `cargo clean`: cargo does not
  always notice a changed compiler with the same version number.
