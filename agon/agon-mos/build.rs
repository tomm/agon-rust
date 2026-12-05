//! Builds the runtime for `ez80-agon-mos`: assembles the MOS API wrappers and the runtime
//! helpers that AgonDev's `libagon.a` lacks or gets wrong, and puts AgonDev's `lib` (`libagon.a`:
//! startup code, `exit`, runtime helpers, libc) and `config` (`linker.conf`) directories on
//! the link search path.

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
    assert_eq!(arch, "ez80", "agon-mos: only the ez80-agon-mos target is supported");

    let mut objs = Vec::new();
    for name in ["mos", "libcalls", "float", "heap"] {
        let src = manifest.join("asm").join(format!("{name}.s"));
        let obj = out.join(format!("{name}.o"));
        run(Command::new(&as_).arg("-march=ez80+full").arg("-o").arg(&obj).arg(&src));
        println!("cargo:rerun-if-changed={}", src.display());
        objs.push(obj);
    }
    let lib = out.join("libagon_mos_rt.a");
    let _ = std::fs::remove_file(&lib);
    run(Command::new(&ar).arg("rcs").arg(&lib).args(&objs));

    println!("cargo:rerun-if-env-changed=AGON_AS");
    println!("cargo:rerun-if-env-changed=AGON_AR");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=agon_mos_rt");

    // AgonDev: $AGONDEV, else the copy bundled next to this crate in the agon-rust toolchain
    // tarball, else ~/.local/agondev.
    let bundled = manifest.join("../agondev");
    let agondev = env::var("AGONDEV").map(PathBuf::from).unwrap_or_else(|_| {
        if bundled.join("lib/libagon.a").exists() {
            bundled
        } else {
            PathBuf::from(env::var("HOME").unwrap()).join(".local/agondev")
        }
    });
    println!("cargo:rerun-if-env-changed=AGONDEV");
    println!("cargo:rustc-link-search=native={}", agondev.join("lib").display());
    println!("cargo:rustc-link-search=native={}", agondev.join("config").display());
    // The ez80-agon-mos target links libagon.a itself (`-lagon` at the end of the link line:
    // after our runtime archive, whose helpers must take precedence over libagon.a's, see
    // asm/libcalls.s and asm/float.s, and after compiler_builtins, which also calls its
    // helpers) and uses linker.conf (`-Tlinker.conf`); these search paths let ld find them.
}
