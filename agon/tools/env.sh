# Source this to build Agon programs:  . tools/env.sh
#
# Puts the AgDev eZ80 binutils on PATH (rustc's external assembler and linker), selects the
# stage1 rustc built in ../rust, and lets the bootstrap's stage0 (beta) cargo use -Z flags.

_agon_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

export AGONDEV="${AGONDEV:-$HOME/.local/agondev}"
export PATH="$AGONDEV/bin:$PATH"

export RUSTC="$_agon_root/rust/build/host/stage1/bin/rustc"
export CARGO_BIN="$_agon_root/rust/build/x86_64-unknown-linux-gnu/stage0/bin/cargo"
export RUSTC_BOOTSTRAP=1
alias cargo-agon='"$CARGO_BIN"'

# Used by tools/agon-run
export AGON_EMULATOR="${AGON_EMULATOR:-$HOME/mycode/agon/fab-agon-emulator/target/release/agon-cli-emulator}"
export AGON_MOS="${AGON_MOS:-$HOME/.local/share/fab-agon-emulator/mos_platform.bin}"

unset _agon_root
