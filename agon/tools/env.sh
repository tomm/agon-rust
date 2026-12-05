# Source this to build Agon programs:  . tools/env.sh
#
# Puts the eZ80 binutils on PATH (rustc's external assembler and linker; built by
# ../tools/build-binutils, or AGON_BINUTILS: an install with bin/ez80-none-elf-*), and selects
# the stage1 rustc and rustdoc built in ../rust (its sysroot has the target's core/alloc) and the
# bootstrap's stage0 cargo.

_agon_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

export AGON_BINUTILS="${AGON_BINUTILS:-$_agon_root/binutils/install}"
[[ -x "$AGON_BINUTILS/bin/ez80-none-elf-as" ]] ||
    echo "env.sh: no $AGON_BINUTILS/bin/ez80-none-elf-as: run tools/build-binutils" >&2
export PATH="$AGON_BINUTILS/bin:$PATH"

export RUSTC="$_agon_root/rust/build/host/stage1/bin/rustc"
export RUSTDOC="$_agon_root/rust/build/host/stage1/bin/rustdoc"
export CARGO_BIN="$_agon_root/rust/build/x86_64-unknown-linux-gnu/stage0/bin/cargo"
alias cargo-agon='"$CARGO_BIN"'

# tools/agon-rust-run starts fab-agon-emulator; with AGON_EMULATOR=agon-cli-emulator it runs
# programs headless (tests), with this MOS.
export AGON_MOS="${AGON_MOS:-$HOME/.local/share/fab-agon-emulator/mos_platform.bin}"

unset _agon_root
