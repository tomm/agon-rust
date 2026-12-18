# Rust for the Agon Light — toolchain

A `no_std` Rust toolchain for Agon MOS programs, for x86-64 Linux. The target is
`ez80-agon-mos`: the eZ80 in ADL mode, with 24-bit `usize` and pointers and a flat address
space (programs load at `0x040000` and have up to 448 KiB). The `agon` crate is the runtime:
startup code, the helpers the compiler calls, the heap. GNU Binutils assemble and link.

You get `core` and `alloc` (no `std`), `core::fmt` printing, a heap (`Box`, `Vec`,
`String`, `format!`, collections), integers of every width up to `u128`, `f32`/`f64` (IEEE
soft-float, including formatting and parsing), panics (print the message and exit to MOS)
and inline assembly (`asm!`).

## Contents

| Path | What |
| --- | --- |
| `install.sh` | run once: registers the toolchain with rustup as `agon-rust` and prints the `PATH` line to add to your shell's startup file |
| `toolchain/` | `rustc` (built against CE-Programming's eZ80 LLVM fork) with `core`, `alloc` and `compiler_builtins` prebuilt for `ez80-agon-mos`, `cargo`, `rust-analyzer`, host `std` for build scripts, the library sources (for rust-analyzer) |
| `binutils/` | GNU Binutils 2.45 for the eZ80, as `ez80-none-elf-as`, `-ld`, `-objcopy`, … (unmodified; licence and source in `binutils/NOTICE`). Missing if the tarball was made with `--no-binutils`: then put GNU Binutils configured with `--target=z80-none-elf --program-prefix=ez80-none-elf-` on `PATH` (an [AgonDev](https://github.com/AgonPlatform/agondev) install has them) |
| `bin/agon-rust-new` | creates a new project (`--moslet`: a moslet; see "Standard programs and moslets") |
| `bin/agon-rust-run` | cargo runner: turns the linked ELF into a MOS `.bin` and runs it in fab-agon-emulator, or headless with `AGON_EMULATOR=agon-cli-emulator` (`AGON_SDCARD_IMG=1`: on a FAT SD card image; see Files) |
| `examples/` | `hello`, `smoke` (broad compiler test), `floats`, `asm`, `heap` (`alloc`), `files` (`agon::fs`), `mos` (`agon::mos`, `agon::atomic`), `vdp` (`agon::vdp`: graphics, sprites, sound; needs fab-agon-emulator or an Agon), `gpiovideo` (`agon::gpiovideo`: the EZ80 GPIO video driver's framebuffer, audio and keyboard; needs the driver loaded); each depends on the `agon` crate (see "The agon crate") |
| `VERSION` | the git commits this was built from |

## Requirements

* x86-64 Linux with glibc at least as new as the build machine's, `libz`, `libstdc++`,
  `libzstd`.
* A host C compiler/linker as `cc` (gcc or clang): cargo uses it for build scripts.
* Network access the first time a project builds: cargo fetches the `agon` crate from
  GitHub (see "The agon crate").
* [rustup](https://rustup.rs) (recommended): it selects this toolchain in Agon projects,
  for cargo and editors. Without it, this toolchain's `cargo` goes on `PATH`.
* Optional, to run programs on the PC: [fab-agon-emulator](https://github.com/tomm/fab-agon-emulator)'s
  `agon-cli-emulator` and its MOS firmware (`mos_platform.bin`).

## Installing

Unpack the tarball anywhere (e.g. `~/.local/agon-rust`) and run its `install.sh`:

```sh
$ ~/.local/agon-rust/install.sh
agon-rust: registered /home/you/.local/agon-rust/toolchain with rustup as agon-rust
...
Add this to your shell's startup file (~/.bashrc, ~/.profile, ~/.zshrc, ...):

    export PATH="/home/you/.local/agon-rust/bin:/home/you/.local/agon-rust/binutils/bin:$PATH"
```

and add that line to your shell's startup file. The first directory has `agon-rust-new`
and `agon-rust-run` (the runner `cargo run` uses), the second the eZ80 binutils (rustc
runs the assembler and linker). Without rustup the line also has `toolchain/bin`.

`install.sh` changes nothing but rustup's toolchain list. Run it again after moving the
toolchain or unpacking a newer one (e.g. into the same place): it re-registers `agon-rust`.

## Projects

`agon-rust-new` makes a project with:

* `Cargo.toml`: the `agon` dependency (see "The agon crate" below) and small-code
  profiles (`opt-level = "z"`, `lto = true`; `debug = false` for `dev`, as the eZ80 assembler
  can't take debug info).
* `.cargo/config.toml`: `ez80-agon-mos` as the default target, and `agon-rust-run` as the
  runner for `cargo run`.
* `rust-toolchain.toml`: selects the `agon-rust` toolchain where rustup is used (see
  "rustup and editors").

The target's link settings (the `agon` crate's linker script and the memory layout, which
the crate's `moslet` feature chooses) need no configuration, and its `core`/`alloc` come
prebuilt, so nothing else is needed.

### The agon crate

Programs depend on the `agon` crate, the runtime: startup code and linker script, the
helpers the compiler calls, `print!`/`println!`, the panic handler, the heap, files, MOS
calls and the VDP. It lives in its own repository,
[tomm/agon-rs](https://github.com/tomm/agon-rs) (MIT licence), and cargo fetches it from
there the first time a project builds. Every commit to it is a release with a version tag;
`agon-rust-new` puts in the newest one (or, if it cannot reach GitHub, the one this toolchain
was built with, which the examples use):

```toml
agon = { git = "https://github.com/tomm/agon-rs.git", tag = "v0.1.0" }
```

To update, change the tag and run `cargo update -p agon` (`VERSION` says which one this
toolchain was tested with; a much newer one may need a newer toolchain). `cargo doc --open`
shows its documentation.

### rustup and editors

`install.sh` registers `toolchain/` with rustup as `agon-rust` (`rustup toolchain link
agon-rust …/toolchain`). In a project, whose `rust-toolchain.toml` names `agon-rust`,
rustup's `cargo`, `rustc` and `rust-analyzer` are then this toolchain's; elsewhere your
default toolchain is unchanged.

That is what editors need: have the editor start `rust-analyzer` from `PATH`, which is
rustup's (e.g. `"rust-analyzer.server.path": "rust-analyzer"`, not a bundled or downloaded
one), and in a project it runs this toolchain's, which knows the 24-bit target (a stock one
panics on it), with this toolchain's sysroot.

## Quick start

```sh
$ agon-rust-new mygame
$ cd mygame
$ cargo build --release
$ ls target/ez80-agon-mos/release/mygame.elf
```

`cargo run --release` also writes `mygame.bin` next to the ELF (and runs it, if an
emulator is configured, see below). The `.bin` is the program: copy it to the Agon's SD
card and `load mygame.bin` then `run` (programs are linked to run at `0x040000`, where
`load` puts them).

### Standard programs and moslets

A project builds one of MOS's two kinds of binary:

| Kind | Loaded at | May use | Run with |
| --- | --- | --- | --- |
| standard program (default) | `0x040000` | `0x040000`–`0x0AFFFF` | `load mygame.bin` then `run`, or from `/bin/` by name |
| moslet | `0x0B0000` | `0x0B0000`–`0x0B7FFF` (32 KiB, stack included) | from `/mos/` by name, as a MOS command (also from a running program, e.g. with `oscli`) |

`agon-rust-new --moslet mytool` creates a moslet. The choice is the `agon` dependency's
features in `Cargo.toml`, so changing it later is a one-word edit (then rebuild):

```toml
agon = { git = "https://github.com/tomm/agon-rs.git", tag = "v0.2.3", features = ["moslet"] }
```

With `features = []` it is a standard program. A program that does not fit, `.bss`
included, fails to link ("the program and its .bss do not fit"); the heap and the stack
share what is left (see the crate's `Heap`). `cargo run` loads the program wherever it was
linked to run (`load mytool.bin &B0000`, `run &B0000`).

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
agon-rust-run: target/ez80-agon-mos/release/mygame.bin (1971 bytes)
Hello from Rust on the Agon!
```

The program then runs for `AGON_TIMEOUT` seconds (default 10). `AGON_MOS=/path/to/mos.bin`
selects other MOS firmware.

## Writing programs

A program is a `no_std`, `no_main` crate with a C-ABI `main` returning the exit code:

```rust
#![no_std]
#![no_main]

use agon::println;

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    println!("Hello from Rust on the Agon!");
    0
}
```

`agon` provides `print!`/`println!` (VDU output), `putch`, `write`, `getkey`,
`exit`, `sysvars()` (MOS system variables: timer, keyboard, screen, mouse), a panic
handler, a heap, file access, and in `agon::mos` other MOS API calls: error messages,
`oscli`, the real-time clock, interrupt, keyboard and restart vectors, keyboard events,
interrupt-driven sends to the VDP, UART1, I2C and raw SD card blocks, and in `agon::vdp`
the VDP's commands: text and graphics colours, screen modes, drawing, bitmaps and sprites,
buffers, sound, fonts and the mouse, as in AgonDev's `agon/vdp.h`: methods of a
`VdpWriter`, either `SyncVdpWriter` (each command sent at once) or `AsyncVdpWriter` (MOS
3.2: commands collected and sent from the UART interrupt on `commit`, double buffered, e.g.
a commit per frame; see `examples/vdp`). For anything else, call MOS with inline assembly (below).

### Heap

`agon` sets up a global allocator, so heap types work after `extern crate alloc;`:

```rust
extern crate alloc;
use alloc::{format, string::String, vec::Vec};

let mut v: Vec<u32> = (1..=10).collect();
v.push(11);
let s: String = format!("{} items, sum {}", v.len(), v.iter().sum::<u32>());
```

The heap is the RAM between the program's data and the stack (about 448 KiB minus the
program), less a reserve kept free below the stack pointer: 4 KiB by default. A program
that needs more stack calls `agon::set_stack_reserve(bytes)` at the start of `main`,
before allocating (it does not take back memory the heap already has). The top of RAM, where
the stack starts, is `RAM_START + RAM_SIZE` (0x40000 + 0x70000, set by the target); to keep
memory above the program's stack for other uses, lower `RAM_SIZE` in `.cargo/config.toml`:
`[target.ez80-agon-mos] rustflags = ["-C", "link-arg=--defsym=RAM_SIZE=0x60000"]`. When it runs out, `try_reserve`
returns an error and other allocations panic ("memory allocation of N bytes failed").
To use your own allocator, depend on `agon` with `default-features = false,
features = ["panic-handler"]`.

### Files

`agon::fs`, `agon::io` and `agon::env` give files and directories on the SD
card through MOS's FatFs calls (MOS 3.0 or later), with an API like `std`'s:

```rust
use agon::fs::{self, File, OpenOptions};
use agon::io::{Read, Seek, SeekFrom, Write};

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

C functions can be called with `extern "C"`;
`core::ffi::c_int` is 24 bits (an alias of `isize`), `c_long` 32. Output goes to
`target/ez80-agon-mos/<profile>/`.

### Profiles

New projects use `opt-level = "z"` and `lto = true` for both `dev` and `release`; the
target panics with `abort` and uses one codegen unit. Dev builds keep debug assertions and
overflow checks, which make programs much bigger. Keep `debug = false`: the eZ80 assembler
rejects the directives debug info needs.

## Things to know

* The toolchain is a nightly-style compiler: `#![feature(...)]` works.
* No `std`, threads or atomics.
* Programs must not be put in the same cargo workspace as crates for other targets: the
  config makes `ez80-agon-mos` the target of everything.
* After replacing the toolchain with a newer build, run `cargo clean`: cargo does not
  always notice a changed compiler with the same version number.
