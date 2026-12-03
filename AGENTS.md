# AGENTS

This project aims to bring rust to the agon light computer.

Rust is cloned in rust/, and an ez80 llvm fork is cloned in ./llvm-compiler-ez80.

Agon Light Platform docs can be found at:
https://agonplatform.github.io/agon-docs/

## Layout

The root repo holds `agon/` (runtime crate, examples, scripts), `tools/` and `config/`.
`rust` (branch `agon`) and `llvm-compiler-ez80` (CE-Programming `z80` fork, branch `ce-z80`)
are git submodules; their URLs are local paths, so the setup only works on this machine
until the branches are pushed somewhere and `git submodule set-url` is run.

Commit changes inside each submodule on its branch, then commit the updated submodule
pointer in the root repo. `rust/bootstrap.toml` (ignored by rust) is a symlink to
`config/rust-bootstrap.toml`.

See `README.md` for building the toolchain and `agon/README.md` for running programs, how
the target works and the list of changes.
