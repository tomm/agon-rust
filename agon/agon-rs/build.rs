//! Builds the runtime for `ez80-agon-mos`: assembles `asm/*.s` (startup code, MOS API
//! wrappers, the runtime helpers the backend calls) into `libagon_rt.a`, linked whole, and
//! puts the linker script `agon.ld` (which the target passes as `-Tagon.ld`) on the link
//! search path.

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
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    assert_eq!(arch, "ez80", "agon: only the ez80-agon-mos target is supported");

    let asm = manifest.join("asm");
    println!("cargo:rerun-if-changed={}", asm.display());
    let mut srcs: Vec<PathBuf> = std::fs::read_dir(&asm)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "s"))
        .collect();
    srcs.sort();
    let mut objs = Vec::new();
    for src in &srcs {
        let obj = out.join(src.file_stem().unwrap()).with_extension("o");
        run(Command::new(&as_).arg("-march=ez80+full").arg("-o").arg(&obj).arg(src));
        println!("cargo:rerun-if-changed={}", src.display());
        objs.push(obj);
    }
    let lib = out.join("libagon_rt.a");
    let _ = std::fs::remove_file(&lib);
    run(Command::new(&ar).arg("rcs").arg(&lib).args(&objs));

    let script = manifest.join("agon.ld");
    std::fs::copy(&script, out.join("agon.ld")).unwrap();
    println!("cargo:rerun-if-changed={}", script.display());

    println!("cargo:rerun-if-env-changed=AGON_AS");
    println!("cargo:rerun-if-env-changed=AGON_AR");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=agon_rt");
}
