//! Inline assembly (`asm!`) on the Agon, in both Z80 and ADL mode. Every check prints
//! `ok` or `FAIL`.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

use agon_mos::{print, println};
use core::arch::asm;
use core::hint::black_box as bb;

static mut FAILS: u16 = 0;

fn check(name: &str, ok: bool) {
    if ok {
        println!("ok   {}", name);
    } else {
        unsafe { FAILS += 1 };
        println!("FAIL {}", name);
    }
}

/// Prints a character with the MOS `putchar` call (RST 10h), A = the character.
fn putc(c: u8) {
    unsafe {
        #[cfg(target_arch = "z80")]
        asm!("rst.lis 0x10", in("a") c);
        #[cfg(target_arch = "ez80")]
        asm!("rst.lil 0x10", in("a") c);
    }
}

extern "C" fn add_one(x: usize) -> usize {
    x + 1
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    let mode = if cfg!(target_arch = "ez80") {
        "ADL"
    } else {
        "Z80"
    };
    println!("Rust asm! test on Agon ({} mode)", mode);

    // Explicit registers; `usize` fills a whole register pair (24 bits in ADL mode).
    let mut x = bb(usize::MAX / 3);
    unsafe { asm!("add hl, de", inout("hl") x, in("de") bb(5usize)) };
    check("add hl, de (usize)", x == usize::MAX / 3 + 5);

    // Register classes: the backend picks the registers.
    let (a, b) = (bb(0x3cu8), bb(0x0fu8));
    let r: u8;
    unsafe {
        asm!("ld a, {0}", "and a, {1}", "ld {2}, a", in(reg) a, in(reg) b, out(reg) r, out("a") _)
    };
    check("reg (u8)", r == 0x0c);
    let mut p = bb(1000usize);
    unsafe { asm!("add hl, {0}", in(reg_pair) p, inout("hl") p) };
    check("reg_pair (usize)", p == 2000);
    let mut w = bb(0x1234u16);
    let mut v = bb(0x5678u16);
    unsafe { asm!("ex de, hl", inout("hl") w, inout("de") v) };
    check("reg_pair (u16)", w == 0x5678 && v == 0x1234);

    // IY (IX is the frame pointer).
    let mut i = bb(41usize);
    unsafe { asm!("inc {0}", inout(reg_index) i) };
    check("reg_index", i == 42);

    // Pointers go in register pairs: load through one.
    let data = [bb(7u8), 9, 11];
    let got: u8;
    unsafe {
        asm!("inc hl", "ld a, (hl)", inout("hl") data.as_ptr() => _, out("a") got, options(readonly, nostack))
    };
    check("load via pointer", got == 9);

    // Flags: the carry set by `scf` is still there for the `adc`.
    let carry: u8;
    unsafe { asm!("scf", "ld a, 0", "adc a, a", out("a") carry) };
    check("flags (carry set)", carry == 1);
    let t = bb(2u8);
    let z: u8;
    unsafe {
        asm!("ld a, {0}", "add a, a", "ld {1}, a", in(reg) t, lateout(reg) z, out("a") _, options(pure, nomem, nostack))
    };
    check("pure/nomem", z == 4);

    // Calling a Rust function by symbol (C ABI: argument on the stack, result in HL).
    let r: usize;
    unsafe {
        asm!(
            "push hl",
            "call {f}",
            "pop bc",
            f = sym add_one,
            inout("hl") bb(99usize) => r,
            out("bc") _, out("de") _, out("a") _, out("iy") _,
        )
    };
    check("call via sym", r == 100);

    // MOS call through asm!
    for &c in b"asm putchar ok\r\n" {
        putc(c);
    }

    let fails = unsafe { FAILS };
    print!("\n{} failures\n", fails);
    fails as isize
}
