# Rust for the Agon Light — `z80-agon-mos` (Z80 mode)

A `no_std` Rust target for Agon MOS programs that run in the eZ80's **Z80 mode**
(16-bit, MBASE-relative addresses; header byte `0x44 = 0`). Programs are linked
at offset 0 of a 64 KiB segment, loaded by MOS at `0x040000`, entered with
`CALL.IS` and return with `RET.LIS`.

```
$ . tools/env.sh
$ $CARGO_BIN run -p hello --release
agon-run: target/z80-agon-mos/release/hello.bin (8845 bytes)
Hello from Rust on the Agon!
sum of squares 1..=10 = 385
```

## Pieces

| Where | What |
|---|---|
| `../llvm-compiler-ez80` (branch `ce-z80`) | CE-Programming's (e)Z80 LLVM fork (LLVM 22.1) + local fixes, installed in `../llvm-compiler-ez80/install` |
| `../rust` (branch `agon`) | rustc with the `z80-agon-mos` target, built against that LLVM (`bootstrap.toml`) |
| `agon-mos/` | runtime crate: startup code + MOS header (`asm/crt0.s`), MOS API wrappers (`asm/mos.s`), integer helper routines the backend calls (`asm/libcalls.s`), linker script, `print!`/`println!`, panic handler |
| `examples/hello`, `examples/smoke` | examples; `smoke` checks integer ops of every width, `core::fmt`, iterators, `dyn`, `u128`, panics |
| `tools/agon-run` | cargo runner: ELF → MOS `.bin`, runs it in the headless Agon CLI emulator |
| `tools/test-libcalls` | 463 generated tests of `libcalls.s` (results and register preservation) run in the emulator |
| `tools/test-libcalls-adl` | the same for the ADL-mode helpers (`libcalls_adl.s` + AgDev's `libagon.a`): 998 tests |
| `../tools/z80trace` | runs a `.bin` on the `ez80` CPU core with an optional per-instruction trace (debugging); for ADL programs pass `_main`'s address as entry to skip AgDev's startup code |

Requirements: AgDev (`~/.local/agondev/bin`: `ez80-none-elf-as`/`-ld`/`-objcopy`) and,
to run programs, `agon-cli-emulator` from fab-agon-emulator (`AGON_EMULATOR`, `AGON_MOS`
in `tools/env.sh`).

## How it works

* The CE LLVM backend has no object-file writer, so the target sets the new
  `external_assembler` target option: rustc emits assembly (`-z80-gas-style`) and runs
  `ez80-none-elf-as -march=ez80` to make each `.o`. Linking uses `ez80-none-elf-ld` with
  `agon-mos/z80-agon.ld`.
* `core` and `compiler_builtins` are built with `-Zbuild-std` (see `.cargo/config.toml`).
* The backend calls CE-style runtime helpers (`__smulu`, `__ladd`, `__lcmpu`, `__lldivu`,
  `__frameset`, …) with register-based conventions; `agon-mos/asm/libcalls.s` implements
  the ones Rust code needs, in Z80 mode. 128-bit helpers (`__udivti3`, …) come from
  `compiler_builtins`.
* Code + data + `.bss` + stack share one 64 KiB segment; the link fails if less than
  `__stack_reserve` (2 KiB) is left for the stack. Use `opt-level = "z"` and LTO (set in
  both profiles in `Cargo.toml`).

## Building the toolchain from scratch

`rust` and `llvm-compiler-ez80` are submodules of the root repo. Their URLs are local
paths, which git refuses for submodules by default, so initialise them with
`git -c protocol.file.allow=always submodule update --init` (not `--recursive`: rust's
own submodules are fetched by bootstrap as needed).
rustc's config is `config/rust-bootstrap.toml`; link it into place with
`ln -s ../config/rust-bootstrap.toml rust/bootstrap.toml`.

```
# LLVM (cmake/ninja come from ../tools/venv: python3 -m venv ../tools/venv && ../tools/venv/bin/pip install cmake ninja)
cd ../llvm-compiler-ez80
cmake -S llvm -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DLLVM_ENABLE_ASSERTIONS=ON \
  -DLLVM_TARGETS_TO_BUILD=X86 -DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=Z80 \
  -DLLVM_ENABLE_PROJECTS= -DLLVM_INCLUDE_TESTS=OFF -DLLVM_INCLUDE_BENCHMARKS=OFF \
  -DLLVM_INCLUDE_EXAMPLES=OFF -DLLVM_ENABLE_ZSTD=OFF -DLLVM_ENABLE_LIBXML2=OFF \
  -DLLVM_PARALLEL_LINK_JOBS=4 -DLLVM_INSTALL_UTILS=ON -DCMAKE_INSTALL_PREFIX=$PWD/install
ninja -C build install

# rustc (stage 1) + host std for build scripts
cd ../rust && ./x build --stage 1 compiler/rustc library
```

After changing LLVM, `touch ../llvm-compiler-ez80/install/bin/llvm-config` so bootstrap
relinks rustc, and `cargo clean` here: cargo does not notice a rebuilt rustc of the same
version.

## Changes made

**rustc** (`../rust`, branch `agon`): `Arch::Z80` + the `z80-agon-mos` target spec (16-bit
pointers, 16-bit `c_int`, data layout `...-S16`), Z80 registered in `rustc_llvm`, a Z80
C-ABI module (`callconv/z80.rs`, everything on the stack; aggregates by reference),
`va_arg` with 2-byte slots, f16/f128 disabled, `c_int = i16` and `VaArgSafe` for
`i16`/`u16` in `core`, the `external_assembler` target option, and octal escapes for `"`
and `\` in embedded bitcode (the z80 GNU as rejects `\"`).

**LLVM** (`../llvm-compiler-ez80`, branch `ce-z80`):
* Z80 GlobalISel call lowering: struct return values from calls (`{ptr, i16}` — every Rust
  slice/`&str` return), and sret demotion of return values that do not fit in registers
  (`i128`, `{i64, i64}`) on both caller and callee side.
* Legalizer: libcalls for 128-bit div/rem, i128 `ctlz/cttz/ctpop` split in halves,
  lowering of `fptosi.sat`/`fptoui.sat` and `minimumnum`/`maximumnum`.
* 16-bit stack alignment of 2 bytes (frames rounded to even sizes). Without it, Rust's
  `fmt::Arguments` (which tags the low pointer bit and relies on `repr(align(2))`) breaks.
* AsmPrinter no longer emits `.assume ADL = 1` after module-level asm for z80 triples.
* Fixes for regressions the fork's new `MVT::i24` causes in **x86** codegen (used by
  rustc for build scripts): a DAGCombiner/legalizer infinite loop on `zext (load i24)`, and
  X86 FastISel opcode tables indexed by `VT - MVT::i8`.

## `ez80-agon-mos` (ADL mode, 24-bit `usize`) — work in progress

`$CARGO_BIN run -p hello --release --target ez80-agon-mos` builds a MOS program that runs in
eZ80 ADL mode with 24-bit pointers and `usize`. Startup code, `exit` and most runtime
helpers come from AgDev's `libagon.a` (linked with AgDev's `linker.conf`, last on the link
line); `agon-mos/asm/libcalls_adl.s` adds the helpers it lacks or gets wrong.

* rustc: `Integer::I24` (only ever the pointer-sized integer; no surface `i24`), 24-bit
  pointer width accepted, `Arch::Ez80` sharing the Z80 C ABI, and the target spec.
* core: `usize`/`isize` impls with `ActualT = usize` (no 24-bit primitive to delegate to),
  `NonZero`, `TryFrom`, `Step`, `Alignment`, `TypeId` (16 bytes is not a multiple of 3),
  `fmt::Arguments` tags its `&str` form with bit 23 (the stack is only byte aligned),
  word-at-a-time `str`/`memchr`/ASCII code aligns to `align_of::<usize>()` (= 1).
* `core::ffi::c_int`/`c_uint` are `isize`/`usize` (C `int` is 24 bits, and those are the
  only 24-bit Rust integers), so `c_int` and `isize` are the same type on this target.
  `smoke` calls AgDev's `abs`/`labs`/`atoi`/`div` to check the C ABI.
* compiler_builtins: the word-wise `memcpy`/`memmove`/`memset` paths need a power-of-two
  word size, so they are disabled for 3-byte words.
* LLVM: `getReturnInfo` marks multi-register return parts as split (as the real
  assignment does), so an `i64` is returned in BC:UDE:UHL instead of being demoted to sret.
* libagon.a's `__ldivu`/`__lremu` expect an older `__ldvrmu` (wrong results / A clobbered;
  `__ldivs`/`__lrems` call them) and its `__scmpzero`/`__llcmpzero` clobber the upper byte
  of an input register: replaced in `libcalls_adl.s`.

* LLVM: frame-offset fix-ups that wrap an `ADD` in `PUSH AF`/`POP AF` to keep the flags
  marked A as unread (`undef`), so MachineCopyPropagation deleted copies into A that were
  live across them (lost the top byte of 32-bit values in E/A under register pressure; seen
  as wrong `u64`/`u128` multiplies). The PUSH now reads A when A is live; the liveness scan
  also counts an instruction that reads and writes a register (`ADC`) as a use.

Status: `hello` and `smoke` pass on `ez80-agon-mos` in dev and release (0 failures,
including `u128`, formatting and the panic handler).
AgDev's startup code reaches its exit path (`.fini`) by falling through from `call _main`,
so `.cargo/config.toml` passes `--undefined=_exit` to keep `--gc-sections` from dropping it.
After changing anything under `../rust/library`, `rm -rf target/ez80-agon-mos`: cargo does
not always rebuild `core` for `-Zbuild-std`.

## Known limits / next steps

* ADL mode is a work in progress (see above).
* No inline `asm!` support for Z80 yet; MOS calls go through `agon-mos/asm/mos.s`.
* Floating point needs the CE float helpers (`__fadd`, …) which are not implemented yet
  for Z80 mode (libagon.a has them for ADL mode; untested).
* Atomics: `max_atomic_width = 0`.
* The Fab emulator misbehaves on pushes from SP = 0, so the stack starts at `0xFFFE`.
