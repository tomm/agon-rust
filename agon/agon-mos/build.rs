//! Builds the runtime for the target:
//!
//! * `z80-agon-mos` (Z80 mode): assembles our startup code, MOS API wrappers and integer
//!   helper routines, and puts `z80-agon.ld` on the link search path (`-Tz80-agon.ld`).
//! * `ez80-agon-mos` (ADL mode): assembles the ADL MOS API wrappers and the runtime helpers
//!   that AgDev's `libagon.a` lacks or gets wrong, and puts AgDev's `lib` (`libagon.a`:
//!   startup code, `exit`, runtime helpers, libc) and `config` (`linker.conf`) directories
//!   on the link search path.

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

    let (sources, march): (&[&str], &str) = match arch.as_str() {
        "z80" => (&["crt0", "mos", "libcalls", "float_z80"], "-march=ez80"),
        "ez80" => (&["mos_adl", "libcalls_adl", "float_adl"], "-march=ez80+full"),
        other => panic!("agon-mos: unsupported target_arch {other}"),
    };

    let mut objs = Vec::new();
    for name in sources {
        let src = manifest.join("asm").join(format!("{name}.s"));
        let obj = out.join(format!("{name}.o"));
        run(Command::new(&as_).arg(march).arg("-o").arg(&obj).arg(&src));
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

    if arch == "z80" {
        std::fs::copy(manifest.join("z80-agon.ld"), out.join("z80-agon.ld")).unwrap();
        println!("cargo:rerun-if-changed=z80-agon.ld");
    } else {
        let agondev = env::var("AGONDEV").map(PathBuf::from).unwrap_or_else(|_| {
            PathBuf::from(env::var("HOME").unwrap()).join(".local/agondev")
        });
        println!("cargo:rerun-if-env-changed=AGONDEV");
        println!("cargo:rustc-link-search=native={}", agondev.join("lib").display());
        println!("cargo:rustc-link-search=native={}", agondev.join("config").display());
        // libagon.a itself is linked by `-C link-arg=-lagon` in .cargo/config.toml, which
        // puts it at the end of the link line: after our runtime archive, whose helpers must
        // take precedence over libagon.a's (see asm/libcalls_adl.s), and after
        // compiler_builtins, which also calls its helpers.
    }
}
