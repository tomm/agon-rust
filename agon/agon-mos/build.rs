//! Assembles the Z80-mode startup code and MOS API wrappers with the AgDev eZ80 GNU
//! assembler and links them (whole-archive, so `__start` is always present). Also puts the
//! linker script on the link search path so binaries can use `-Tz80-agon.ld`.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn run(cmd: &mut Command) {
    let status = cmd.status().unwrap_or_else(|e| panic!("failed to run {cmd:?}: {e}"));
    assert!(status.success(), "{cmd:?} failed with {status}");
}

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let as_ = env::var("AGON_AS").unwrap_or_else(|_| "ez80-none-elf-as".into());
    let ar = env::var("AGON_AR").unwrap_or_else(|_| "ez80-none-elf-ar".into());

    let mut objs = Vec::new();
    for name in ["crt0", "mos", "libcalls"] {
        let src = manifest.join("asm").join(format!("{name}.s"));
        let obj = out.join(format!("{name}.o"));
        run(Command::new(&as_).arg("-march=ez80").arg("-o").arg(&obj).arg(&src));
        println!("cargo:rerun-if-changed={}", src.display());
        objs.push(obj);
    }
    let lib = out.join("libagon_mos_rt.a");
    let _ = std::fs::remove_file(&lib);
    run(Command::new(&ar).arg("rcs").arg(&lib).args(&objs));

    std::fs::copy(manifest.join("z80-agon.ld"), out.join("z80-agon.ld")).unwrap();
    println!("cargo:rerun-if-changed=z80-agon.ld");
    println!("cargo:rerun-if-env-changed=AGON_AS");
    println!("cargo:rerun-if-env-changed=AGON_AR");

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=agon_mos_rt");
}
