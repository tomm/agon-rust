# Rust for the Agon Light

A Rust toolchain for [Agon Light](https://agonplatform.github.io/agon-docs/) MOS programs:
target `ez80-agon-mos` (the eZ80 in ADL mode, 24-bit `usize`), with `core`, `alloc`,
floating point and inline assembly. rustc is built against CE-Programming's eZ80 LLVM fork
and uses GNU Binutils to assemble and link; the `agon` crate provides the startup code and
runtime.

| Where | What |
| --- | --- |
| `agon/` | examples and test tools; its `README.md` explains how the target works and lists every change made |
| `agon-rs/` | submodule: the runtime crate `agon` ([tomm/agon-rs](https://github.com/tomm/agon-rs), branch `main`; MIT) that every program depends on |
| `rust/` | submodule: rustc with the target (branch `agon`) |
| `llvm-compiler-ez80/` | submodule: the eZ80 LLVM fork with local fixes (branch `ce-z80`) |
| `config/rust-bootstrap.toml` | rustc's build configuration |
| `sdk/` | `make-dist` (packages the toolchain as a tarball), `docker-dist` (the same in a Debian 12 container) and the README, `install.sh`, `agon-rust-new` and project template that go into it |
| `tools/` | `build-binutils` (builds the eZ80 GNU binutils into `binutils/`), `z80trace` (eZ80 tracer for debugging); `venv/` (Python virtualenv with cmake/ninja, created below) |

To build Agon programs with a packaged toolchain instead, see `sdk/README.md` (it is the
README inside the tarball).

## Building the tarball in docker

One command builds the whole toolchain in a Debian 12 container and packages it:

```sh
git submodule update --init   # once, see step 1 below
sdk/docker-dist
```

It writes `dist/agon-rust-<date>-<commit>-x86_64-linux.tar.xz` (about 100 MB), which runs on
x86-64 Linux with glibc 2.36 or newer. It needs only docker, network access and about 13 GB
of disk; no binutils, Rust or LLVM on the host. The first run takes about an hour, and later
runs rebuild only what changed.

* **What it builds:** this working tree (uncommitted changes included). Binutils, LLVM,
  rustc and rust-analyzer go into `build-docker/` (gitignored), apart from the host builds of
  steps 2 to 4.
* **Testing:** it runs `make-dist --test`, which builds programs with the new tarball in a
  clean environment. It doesn't run them, as there is no emulator in the container. Any
  arguments you give are passed to `make-dist` instead.
* **The last line** says which glibc version the tarball needs.

The rest of this README builds the toolchain on the host instead.

## Building the toolchain

Needs x86-64 Linux with git, Python 3, a C/C++ compiler (gcc or clang), network access (rust's
bootstrap downloads its stage0 compiler and crates) and about 15 GB of disk: the LLVM build
takes about 4.5 GB, `rust/build` about 9 GB. LLVM is the slow part. All commands run from
the repository root.

### 1. Submodules

```sh
git submodule update --init
```

Not `--recursive`: rust's own submodules are fetched by its bootstrap as needed. The
submodules are the `agon` branch of
[tomm/rust](https://github.com/tomm/rust/tree/agon), the `ce-z80` branch of
[tomm/llvm-project](https://github.com/tomm/llvm-project/tree/ce-z80) and the `main` branch
of [tomm/agon-rs](https://github.com/tomm/agon-rs), with SSH URLs (`git@github.com:…`);
without a GitHub SSH key, switch them to HTTPS first:
`git config submodule.rust.url https://github.com/tomm/rust.git`, likewise
`llvm-compiler-ez80` (`https://github.com/tomm/llvm-project.git`) and `agon-rs`
(`https://github.com/tomm/agon-rs.git`).

### 2. Binutils

```sh
tools/build-binutils
```

downloads GNU Binutils 2.45 (checking its SHA-256), builds it for `z80-none-elf` (which
covers the eZ80) with the program names `ez80-none-elf-*` that the target uses, and installs
it in `binutils/install` (gitignored; under a minute). rustc runs `ez80-none-elf-as` and
`-ld`, the `agon` crate's build script `-as` and `-ar`, and `agon-rust-run` `-objcopy`.
Others with these names work too (e.g. those in an [AgonDev](https://github.com/AgonPlatform/agondev)
install, which are the same version, unmodified): set `AGON_BINUTILS` to the directory above
their `bin`.

### 3. LLVM

```sh
python3 -m venv tools/venv
tools/venv/bin/pip install cmake ninja

cd llvm-compiler-ez80
../tools/venv/bin/cmake -S llvm -B build -G Ninja \
  -DCMAKE_MAKE_PROGRAM="$PWD/../tools/venv/bin/ninja" \
  -DCMAKE_BUILD_TYPE=Release -DLLVM_ENABLE_ASSERTIONS=ON \
  -DLLVM_TARGETS_TO_BUILD=X86 -DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=Z80 \
  -DLLVM_ENABLE_PROJECTS= -DLLVM_INCLUDE_TESTS=OFF -DLLVM_INCLUDE_BENCHMARKS=OFF \
  -DLLVM_INCLUDE_EXAMPLES=OFF -DLLVM_ENABLE_ZSTD=OFF -DLLVM_ENABLE_LIBXML2=OFF \
  -DLLVM_PARALLEL_LINK_JOBS=4 -DLLVM_INSTALL_UTILS=ON -DCMAKE_INSTALL_PREFIX="$PWD/install"
../tools/venv/bin/ninja -C build install
cd ..
```

This installs LLVM in `llvm-compiler-ez80/install`.

### 4. rustc

```sh
ln -s ../config/rust-bootstrap.toml rust/bootstrap.toml
```

`config/rust-bootstrap.toml` gives the absolute path of
`llvm-compiler-ez80/install/bin/llvm-config` (`[target.x86_64-unknown-linux-gnu]
llvm-config`); in a clone at another path, edit it to match. Then, with the binutils on
`PATH`:

```sh
cd rust
PATH="$PWD/../binutils/install/bin:$PATH" \
  ./x build --stage 1 compiler/rustc library src/tools/rust-analyzer/crates/proc-macro-srv-cli \
    src/tools/rustdoc
cd ..
```

This builds the stage 1 rustc (`rust/build/host/stage1`), the host standard library that
cargo needs for build scripts, and the target's `core`, `alloc` and `compiler_builtins`
(`library` builds every target in `build.target`; rustc assembles the target's with
`ez80-none-elf-as`). The third path is rust-analyzer's proc-macro server
(`stage1/libexec/rust-analyzer-proc-macro-srv`). Editors use it to expand proc macros, and it
has to match this rustc. The last is `rustdoc`, for `cargo doc`. `sdk/make-dist` puts both
in the tarball. Keep all the paths in one `./x build` invocation: each invocation recreates
the stage1 sysroot with only what it built, so building the server on its own removes the
standard libraries, and the reverse.

Editors also need a rust-analyzer built from these sources. A stock one panics on
`ez80-agon-mos` (`ptr_sized_integer: unknown pointer bit size 24`), because its `rustc_abi`
(the crates.io `ra-ap-rustc_abi`) knows no 24-bit pointers. `rust/src/tools/rust-analyzer`
patches in a copy with the fork's `Integer::I24` (`lib/ra-ap-rustc_abi`). It needs a newer
cargo than stable, so build it with bootstrap's stage 0 toolchain:

```sh
cd rust/src/tools/rust-analyzer
PATH="$PWD/../../../build/x86_64-unknown-linux-gnu/stage0/bin:$PATH" cargo build --release -p rust-analyzer
cd ../../../..
```

`sdk/make-dist` ships it as `toolchain/bin/rust-analyzer`.

### 5. Try it

To run programs you need [fab-agon-emulator](https://github.com/tomm/fab-agon-emulator) on
`PATH`: `fab-agon-emulator`, and `agon-cli-emulator` for headless runs and tests.

```sh
cd agon
. tools/env.sh            # binutils on PATH, RUSTC=stage1 rustc, CARGO_BIN=bootstrap cargo
$CARGO_BIN run -p hello --release   # opens fab-agon-emulator, which runs it
# Headless, printing the output (AGON_MOS in tools/env.sh selects the MOS firmware):
AGON_EMULATOR=agon-cli-emulator $CARGO_BIN run -p smoke --release   # prints "0 failures"
tools/test-libcalls                 # runtime helper tests, headless; prints "DONE 0688" 3 times
```

`$CARGO_BIN build` only builds (`target/ez80-agon-mos/release/hello.elf`); `run` also
makes the MOS executable (`hello.bin` next to it).

`agon/README.md` lists the examples and tools.

### 6. Package it

```sh
sdk/make-dist --test
```

writes `dist/agon-rust-<date>-<commit>-x86_64-linux.tar.xz` (about 100 MB) with rustc,
cargo, the library sources, the `agon` crate, the examples and the binutils (`--no-binutils`
leaves them out), and with `--test` unpacks it and builds programs with it in a clean
environment (and runs them, with `AGON_EMULATOR=agon-cli-emulator`). Only files git tracks
are packaged; the tarball is named after the root repository's commit.

The tarball's rustc and cargo need the glibc they were built against. For one that runs on
older distributions, use `sdk/docker-dist` (see "Building the tarball in docker" above).

## After changing things

* LLVM: rebuild with `tools/venv/bin/ninja -C llvm-compiler-ez80/build install`, then
  `touch llvm-compiler-ez80/install/bin/llvm-config` so that rust's bootstrap relinks
  rustc, and rebuild rustc (step 4).
* rustc or `rust/library`: rebuild rustc (step 4, which also rebuilds the target's
  `core`/`alloc`), then `rm -rf agon/target` (and `cargo clean` in other projects): cargo
  does not notice a rebuilt compiler with the same version.
* Commit inside each submodule on its branch (`agon`, `ce-z80`, `main` for `agon-rs`), then
  commit the submodule pointers in this repository. Push the submodule first: the tarball's
  examples fetch `agon-rs` from GitHub at the submodule's tag (`make-dist` warns if it is not
  pushed), and new projects at its newest tag.
* `agon-rs`: every commit is a release, tagged by its hooks; after `git submodule update
  --init`, enable them in `agon-rs` with `git config core.hooksPath .githooks` and
  `git config push.followTags true` (see `agon-rs/README.md`). `make-dist` refuses an
  untagged `agon-rs` commit.
