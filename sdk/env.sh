# Source this to build Agon programs:  . /path/to/agon-rust/env.sh
#
# Puts this toolchain's cargo/rustc, the eZ80 binutils (the assembler and linker rustc
# runs) and agon-rust-new/agon-rust-run on PATH.

AGON_SDK="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
export AGON_SDK

# AgonDev: the bundled parts, else an installed AgonDev ($AGONDEV or ~/.local/agondev).
if [ -d "$AGON_SDK/agondev/bin" ]; then
    export AGONDEV="$AGON_SDK/agondev"
else
    export AGONDEV="${AGONDEV:-$HOME/.local/agondev}"
    [ -x "$AGONDEV/bin/ez80-none-elf-as" ] ||
        echo "agon-rust: no AgonDev found (programs need its binutils, libagon.a and linker.conf); install it and set AGONDEV (see README.md)" >&2
fi

export PATH="$AGON_SDK/bin:$AGON_SDK/toolchain/bin:$AGONDEV/bin:$PATH"
export RUSTC="$AGON_SDK/toolchain/bin/rustc"
# -Zbuild-std and the unstable features the targets need.
export RUSTC_BOOTSTRAP=1
