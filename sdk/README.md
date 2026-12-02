# Rust for the Agon Light — toolchain

A `no_std` Rust toolchain for Agon MOS programs, for x86-64 Linux. Two targets:

| Target | eZ80 mode | `usize` / pointers | Memory | Notes |
| --- | --- | --- | --- | --- |
| `z80-agon-mos` | Z80 (MBASE-relative) | 16 bits | one 64 KiB segment for code, data and stack | the more mature target |
| `ez80-agon-mos` | ADL | 24 bits | up to 448 KiB, flat | uses AgDev's startup code and `libagon.a`; float formatting fits |

Both have `core` (no `std`, no heap), `core::fmt` printing, integers of every width up to
`u128`, `f32`/`f64` (IEEE soft-float), panics (print the message and exit to MOS) and
inline assembly (`asm!`).

## Contents

| Path | What |
| --- | --- |
| `env.sh` | source this: puts the toolchain on `PATH` and sets `RUSTC`, `AGONDEV`, `RUSTC_BOOTSTRAP` |
| `toolchain/` | `rustc` (built against CE-Programming's eZ80 LLVM fork), `cargo`, host `std` for build scripts, the `core`/`compiler_builtins` sources that `-Zbuild-std` compiles |
| `agondev/` | the parts of [AgDev](https://github.com/pcawte/AgDev) used: GNU binutils for `ez80-none-elf` (assembler, linker, `objcopy`, …), `libagon.a` and `linker.conf` (ADL startup code, C library). Missing if the tarball was made with `--no-agondev`: then install AgDev and set `AGONDEV` |
| `agon-mos/` | runtime crate every program depends on: startup/exit, MOS calls, `print!`/`println!`, panic handler, the runtime helpers the compiler calls |
| `bin/agon-new` | creates a new project |
| `bin/agon-run` | cargo runner: turns the linked ELF into a MOS `.bin`, and runs it in the emulator if `AGON_EMULATOR` is set |
| `examples/` | `hello`, `smoke` (broad compiler test), `floats`, `asm` |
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
$ agon-new mygame            # Z80 mode; `agon-new --adl mygame` for ADL mode
$ cd mygame
$ cargo build --release
$ ls target/z80-agon-mos/release/mygame.elf
```

`cargo run --release` also writes `mygame.bin` next to the ELF (and runs it, if an
emulator is configured, see below). The `.bin` is the program: copy it to the Agon's SD
card and `load mygame.bin` then `run` (programs are linked to run at `0x040000`, where
`load` puts them).

Try the examples:

```sh
$ cd /path/to/agon-rust/examples
$ cargo run -p hello --release
$ cargo run -p smoke --release --target ez80-agon-mos
```

### Running in the emulator

```sh
$ export AGON_EMULATOR=/path/to/agon-cli-emulator
$ export AGON_MOS=/path/to/mos_platform.bin     # if not in the emulator's default place
$ cargo run --release
agon-run: target/z80-agon-mos/release/mygame.bin (8845 bytes)
Hello from Rust on the Agon!
```

The program runs for `AGON_TIMEOUT` seconds (default 10) and its output is printed.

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

`agon_mos` provides `print!`/`println!` (VDU output), `putchar`, `write`, `getkey`,
`exit` and a panic handler. For anything else, call MOS with inline assembly
(`#![feature(asm_experimental_arch)]`):

```rust
use core::arch::asm;

fn putc(c: u8) {
    // Z80 mode: rst.lis 0x10; ADL mode: rst.lil 0x10
    unsafe { asm!("rst.lis 0x10", in("a") c) };
}
```

Register classes for `asm!`: `reg` (`a b c d e h l`, 8-bit), `reg_pair` (`bc de hl`:
`u16`, or `usize`/pointers), `reg_index` (`iy`); `ix` is the frame pointer. Flags are
clobbered unless `options(preserves_flags)`. In ADL mode `hl` is the full 24-bit
register. See `examples/asm`.

C functions (e.g. AgDev's C library in ADL mode) can be called with `extern "C"`;
`core::ffi::c_int` is 16 bits in Z80 mode and 24 bits (`isize`) in ADL mode.

### Choosing the target

The project's `.cargo/config.toml` sets the default target (`[build] target`); override
with `--target ez80-agon-mos` or `--target z80-agon-mos`. Output goes to
`target/<target>/<profile>/`.

* **Z80 mode** (`z80-agon-mos`): code, data, `.bss` and the stack share 64 KiB; the link
  fails if less than 2 KiB is left for the stack. Keep `opt-level = "z"` and `lto = true`
  (set in new projects). Formatting floats (`{}` of an `f32`/`f64`) does not fit.
* **ADL mode** (`ez80-agon-mos`): 24-bit `usize`, much more room, but newer and less
  exercised.

### Profiles

New projects use `opt-level = "z"`, `lto = true` and `panic = "abort"` for both `dev`
and `release`. Release builds also use one codegen unit. Dev builds keep debug
assertions and overflow checks, which make programs much bigger.

## Things to know

* The toolchain is a nightly-style compiler; `env.sh` sets `RUSTC_BOOTSTRAP=1` so that
  `-Zbuild-std` and the unstable features above work. It also puts this `cargo` first on
  `PATH`; in another shell your normal Rust toolchain is unaffected.
* `core` and `compiler_builtins` are compiled from source for each project on its first
  build (`-Zbuild-std`, configured in `.cargo/config.toml`); that takes a minute. The
  first build may also need network access to fetch the crate index for the standard
  library's dependencies.
* No `std`, `alloc` (no heap), threads or atomics.
* Programs must not be put in the same cargo workspace as crates for other targets: the
  config applies `-Zbuild-std` to everything.
* After replacing the toolchain with a newer build, run `cargo clean`: cargo does not
  always notice a changed compiler with the same version number.
