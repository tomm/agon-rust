# Source this to build Agon programs:  . /path/to/agon-rust/env.sh
#
# Puts this toolchain's cargo/rustc, the eZ80 binutils (the assembler and linker rustc
# runs) and agon-rust-new/agon-rust-run on PATH, and registers the toolchain with rustup as
# "agon-rust" (what projects' rust-toolchain.toml names) if it isn't yet.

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

# rustup: link "agon-rust" to this toolchain if it isn't registered, or if what it names is
# gone. If it names another, existing install, leave it: that would change every shell's
# toolchain. Editors' rust-analyzer finds the toolchain through it.
if command -v rustup >/dev/null 2>&1; then
    _agon_linked="$(rustup toolchain list -v 2>/dev/null | awk '$1 == "agon-rust" { print $NF }')"
    if [ -z "$_agon_linked" ] || [ ! -x "$_agon_linked/bin/rustc" ]; then
        rustup toolchain link agon-rust "$AGON_SDK/toolchain" >/dev/null &&
            echo "agon-rust: registered $AGON_SDK/toolchain with rustup as agon-rust" >&2
    elif [ "$(cd "$_agon_linked" && pwd -P)" != "$(cd "$AGON_SDK/toolchain" && pwd -P)" ]; then
        echo "agon-rust: rustup's agon-rust is $_agon_linked; to use this one in editors and" \
            "with rustup's cargo: rustup toolchain link agon-rust \"$AGON_SDK/toolchain\"" >&2
    fi
    unset _agon_linked
fi
