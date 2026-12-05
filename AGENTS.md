# AGENTS

This project aims to bring rust to the agon light computer.

Rust is cloned in rust/, and an ez80 llvm fork is cloned in ./llvm-compiler-ez80.

Agon Light Platform docs can be found at:
https://agonplatform.github.io/agon-docs/

## Layout

The root repo holds `agon/` (examples, scripts), `tools/` and `config/`.
`rust` (branch `agon`) and `llvm-compiler-ez80` (CE-Programming `z80` fork, branch `ce-z80`)
are git submodules, published as the `agon` branch of `git@github.com:tomm/rust.git` and
the `ce-z80` branch of `git@github.com:tomm/llvm-project.git` (remote `tomm` in each).
`agon-rs` (the runtime crate `agon`, MIT) is a submodule too: branch `main` of
`git@github.com:tomm/agon-rs.git` (remote `origin`). Projects made by `agon-rust-new`, and
the dist's examples, depend on that repository by release tag. Every agon-rs commit is a
release: its `.githooks` (enabled with `core.hooksPath`) bump the patch version and tag
`vX.Y.Z`; push with `--follow-tags`.

Commit changes inside each submodule on its branch, then commit the updated submodule
pointer in the root repo. Push the submodule branch (to `tomm`, or `origin` for `agon-rs`)
before pushing a root commit that points at it, or clones cannot check it out. `rust/bootstrap.toml` (ignored by rust) is a symlink to
`config/rust-bootstrap.toml`.

See `README.md` for building the toolchain and `agon/README.md` for running programs, how
the target works and the list of changes.
