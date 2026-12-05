#!/usr/bin/env bash
# Set up this agon-rust toolchain:  /path/to/agon-rust/install.sh
#
# Registers toolchain/ with rustup as "agon-rust" (what projects' rust-toolchain.toml names),
# checks for the eZ80 binutils, and prints the PATH line to add to your shell's startup file. It
# changes nothing else; run it again after moving the toolchain or unpacking a newer one.
set -euo pipefail

sdk="$(cd "$(dirname "$0")" && pwd)"
tc="$sdk/toolchain"
say() { echo "agon-rust: $*"; }

[[ -x "$tc/bin/rustc" ]] || { say "no $tc/bin/rustc: run this from an unpacked agon-rust tarball" >&2; exit 1; }

# rustup
paths=("$sdk/bin")
notes=("agon-rust-new, and agon-rust-run (cargo run's runner)")
if command -v rustup >/dev/null 2>&1; then
    old="$(rustup toolchain list -v 2>/dev/null | awk '$1 == "agon-rust" { print $NF }')"
    rustup toolchain link agon-rust "$tc"
    if [[ -n "$old" && "$old" != "$tc" ]]; then
        say "registered $tc with rustup as agon-rust (was $old)"
    else
        say "registered $tc with rustup as agon-rust"
    fi
    say "in projects (their rust-toolchain.toml names agon-rust), rustup's cargo, rustc and"
    say "rust-analyzer are this toolchain's; elsewhere your default toolchain is unchanged"
else
    say "rustup not found: put this toolchain's cargo on PATH instead (below)"
    paths+=("$tc/bin")
    notes+=("cargo and rustc")
fi

# The eZ80 binutils (rustc runs the assembler and linker; agon-rust-run runs objcopy): the
# bundled copy, else whatever is on PATH.
on_path="$(command -v ez80-none-elf-as || true)"
if [[ -x "$sdk/binutils/bin/ez80-none-elf-as" ]]; then
    paths+=("$sdk/binutils/bin")
    notes+=("GNU binutils for the eZ80 (ez80-none-elf-as, -ld, -objcopy, ...)")
elif [[ -z "$on_path" ]]; then
    say "warning: this toolchain was packaged without binutils, and there is no ez80-none-elf-as" >&2
    say "on PATH: install GNU Binutils configured for z80-none-elf with the program prefix" >&2
    say "ez80-none-elf- (see binutils/ in README.md) and put them on PATH" >&2
fi

command -v cc >/dev/null 2>&1 || say "warning: no C compiler as cc: cargo needs one to link build scripts" >&2

echo
echo "Add this to your shell's startup file (~/.bashrc, ~/.profile, ~/.zshrc, ...):"
echo
echo "    export PATH=\"$(IFS=:; echo "${paths[*]}"):\$PATH\""
echo
echo "The directories hold:"
for i in "${!paths[@]}"; do
    echo "    ${paths[$i]}: ${notes[$i]}"
done
if [[ -n "$on_path" && -x "$sdk/binutils/bin/ez80-none-elf-as" && "$on_path" != "$sdk/binutils/bin/ez80-none-elf-as" ]]; then
    echo "Other eZ80 binutils are on your PATH ($on_path); the bundled ones come first."
fi
