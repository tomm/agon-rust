#!/usr/bin/env bash
# Set up this agon-rust toolchain:  /path/to/agon-rust/install.sh
#
# Registers toolchain/ with rustup as "agon-rust" (what projects' rust-toolchain.toml names),
# checks for AgonDev, and prints the PATH line to add to your shell's startup file. It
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

# AgonDev's binutils (rustc runs the assembler and linker; agon-rust-run runs objcopy), and
# libagon.a/linker.conf, which the agon crate finds itself: the bundled copy, or $AGONDEV, or
# ~/.local/agondev.
exports=()
on_path="$(command -v ez80-none-elf-as || true)"
if [[ -x "$sdk/agondev/bin/ez80-none-elf-as" ]]; then
    paths+=("$sdk/agondev/bin")
    notes+=("AgonDev's binutils (bundled)")
else
    agondev="${AGONDEV:-$HOME/.local/agondev}"
    if [[ ! -f "$agondev/lib/libagon.a" || ! -f "$agondev/config/linker.conf" ]]; then
        say "warning: no AgonDev at $agondev (this toolchain was packaged without it): install" >&2
        say "AgonDev (https://github.com/AgonPlatform/agondev) there, or set AGONDEV, and run this again" >&2
    fi
    paths+=("$agondev/bin")
    notes+=("AgonDev's binutils")
    [[ "$agondev" == "$HOME/.local/agondev" ]] || exports+=("export AGONDEV=\"$agondev\"")
fi

command -v cc >/dev/null 2>&1 || say "warning: no C compiler as cc: cargo needs one to link build scripts" >&2

echo
echo "Add this to your shell's startup file (~/.bashrc, ~/.profile, ~/.zshrc, ...):"
echo
for e in "${exports[@]}"; do echo "    $e"; done
echo "    export PATH=\"$(IFS=:; echo "${paths[*]}"):\$PATH\""
echo
echo "The directories hold:"
for i in "${!paths[@]}"; do
    echo "    ${paths[$i]}: ${notes[$i]}"
done
if [[ -n "$on_path" && "$on_path" != "${paths[-1]}/ez80-none-elf-as" ]]; then
    echo "AgonDev's binutils are already on your PATH ($on_path): you can leave out the last."
fi
