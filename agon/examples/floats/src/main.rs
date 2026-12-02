//! Floating-point arithmetic, conversions, comparisons and (ADL only) formatting and
//! parsing, all through the soft-float runtime helpers. Every check prints `ok` or
//! `FAIL`; `black_box` keeps the work at run time.

#![no_std]
#![no_main]
#![cfg_attr(any(target_arch = "ez80", feature = "math"), feature(core_float_math))]
#![cfg_attr(not(target_arch = "ez80"), allow(dead_code, unused_macros))]

use agon_mos::{print, println};
use core::fmt::Write;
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

/// Formats into a fixed buffer so results can be compared as strings.
struct Buf {
    data: [u8; 64],
    len: usize,
}
impl Buf {
    fn new() -> Self {
        Buf {
            data: [0; 64],
            len: 0,
        }
    }
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.data[..self.len]).unwrap()
    }
}
impl Write for Buf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let b = s.as_bytes();
        if self.len + b.len() > self.data.len() {
            return Err(core::fmt::Error);
        }
        self.data[self.len..self.len + b.len()].copy_from_slice(b);
        self.len += b.len();
        Ok(())
    }
}

macro_rules! fmt_eq {
    ($name:expr, $expect:expr, $($arg:tt)*) => {{
        let mut b = Buf::new();
        let _ = write!(b, $($arg)*);
        let ok = b.as_str() == $expect;
        if !ok {
            println!("     got '{}' want '{}'", b.as_str(), $expect);
        }
        check($name, ok);
    }};
}

fn floats() {
    // f32
    let a = bb(1.5f32);
    let b = bb(-2.25f32);
    check("f32 add", a + b == -0.75);
    check("f32 sub", a - b == 3.75);
    check("f32 mul", a * b == -3.375);
    check("f32 div", b / a == -1.5);
    check("f32 neg", -a == -1.5);
    check("f32 cmp", a > b && b < a && a >= a && !(a < a) && a != b);
    check(
        "f32 nan",
        bb(f32::NAN) != bb(f32::NAN) && !(bb(f32::NAN) < a),
    );
    check("f32 abs", b.abs() == 2.25);
    check(
        "f32 zero",
        bb(-0.0f32) == bb(0.0f32) && !(bb(-0.0f32) < bb(0.0f32)),
    );
    check("f32 bits", bb(1.0f32).to_bits() == 0x3f80_0000);
    check("f32 to i32", bb(-123.9f32) as i32 == -123);
    check(
        "f32 to u8 sat",
        bb(300.0f32) as u8 == 255 && bb(-1.0f32) as u8 == 0,
    );
    check("f32 to i64", bb(-1.0e10f32) as i64 == -10_000_000_000);
    check(
        "f32 to u64",
        bb(1.0e18f32) as u64 == 999_999_984_306_749_440,
    );
    check("f32 to usize", bb(40000.0f32) as usize == 40000);
    check("i32 to f32", bb(-1_000_000i32) as f32 == -1.0e6);
    check("u32 to f32", bb(u32::MAX) as f32 == 4_294_967_296.0);
    check(
        "i64 to f32",
        bb(-(1i64 << 40)) as f32 == -1_099_511_627_776.0,
    );
    check("usize to f32", bb(1usize << 15) as f32 == 32768.0);
    // f64
    let x = bb(1.0f64 / 3.0);
    let y = bb(2.0f64);
    check("f64 div", (x * 3.0 - 1.0).abs() < 1e-15);
    check("f64 add", x + x + x == 1.0);
    check("f64 mul", y * y * y == 8.0);
    check("f64 sub", y - 0.5 == 1.5);
    check("f64 cmp", x < y && y > x && x != y);
    check(
        "f64 nan",
        bb(f64::NAN) != bb(f64::NAN) && !(bb(f64::NAN) >= y) && !(y < bb(f64::NAN)),
    );
    check("f64 to u32", bb(4_000_000_000.5f64) as u32 == 4_000_000_000);
    check(
        "i32 to f64",
        bb(-2_147_483_648i32) as f64 == -2_147_483_648.0,
    );
    check(
        "i64 to f64",
        bb(-(1i64 << 62) - 1) as f64 == -4_611_686_018_427_387_904.0,
    );
    check(
        "f64 to u64 sat",
        bb(-1.0f64) as u64 == 0 && bb(1.0e30f64) as u64 == u64::MAX,
    );
    check("f64 bits", bb(1.0f64).to_bits() == 0x3ff0_0000_0000_0000);
    check(
        "f64 to i64",
        bb(-9.0e15f64) as i64 == -9_000_000_000_000_000,
    );
    check(
        "u64 to f64",
        bb(1u64 << 53) as f64 == 9_007_199_254_740_992.0,
    );
    check("f32 to f64", bb(0.1f32) as f64 == 0.10000000149011612);
    check("f64 to f32", bb(0.1f64) as f32 == 0.1f32);
}

/// Float formatting and parsing: core's code and tables for these are ~80 KiB, more than
/// the 64 KiB segment a Z80-mode program has.
#[cfg(target_arch = "ez80")]
fn float_fmt() {
    let x = bb(1.0f64 / 3.0);
    // formatting (core's float printing: dragon/grisu on u64/u128)
    fmt_eq!("fmt f32", "3.25", "{}", bb(3.25f32));
    fmt_eq!("fmt f32 short", "0.1", "{}", bb(0.1f32));
    fmt_eq!("fmt f32 prec", "-2.72", "{:.2}", bb(-2.71828f32));
    fmt_eq!("fmt f64", "0.3333333333333333", "{}", x);
    fmt_eq!("fmt f64 exp", "1.5e300", "{:e}", bb(1.5e300f64));
    fmt_eq!(
        "fmt f64 special",
        "inf NaN -0",
        "{} {} {}",
        bb(f64::INFINITY),
        bb(f64::NAN),
        bb(-0.0f64)
    );
    let parsed: f64 = bb("6.02214076e23").parse().unwrap();
    check("parse f64", parsed == 6.02214076e23);
    let parsed: f32 = bb("-0.15625").parse().unwrap();
    check("parse f32", parsed == -0.15625);
}

/// libm functions (compiler_builtins' f64 versions, not AgDev's 32-bit-double ones) and
/// float `%`. In Z80 mode these do not fit in one program with the rest, so there they
/// are built separately: `--features math`.
#[cfg(any(target_arch = "ez80", feature = "math"))]
fn math() {
    let x = bb(1.0f64 / 3.0);
    let y = bb(2.0f64);
    check(
        "f32 rem",
        bb(7.5f32) % bb(2.0) == 1.5 && bb(-7.5f32) % bb(2.0) == -1.5,
    );
    check("f64 rem", bb(1.0e15f64 + 0.5) % bb(1.0) == 0.5);
    check(
        "f64 min/max",
        x.max(y) == y && x.min(y) == x && bb(f64::NAN).max(y) == y,
    );
    // Through the libm functions (compiler_builtins), not AgDev's 32-bit-double ones.
    check(
        "f64 sqrt",
        core::f64::math::sqrt(bb(2.0f64)) == 1.4142135623730951,
    );
    check("f64 floor", core::f64::math::floor(bb(-2.5f64)) == -3.0);
    check("f32 sqrt", core::f32::math::sqrt(bb(2.0f32)) == 1.4142135);
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    let mode = if cfg!(target_arch = "ez80") {
        "ADL"
    } else {
        "Z80"
    };
    println!("Rust float test on Agon ({} mode)", mode);
    #[cfg(any(target_arch = "ez80", not(feature = "math")))]
    floats();
    #[cfg(any(target_arch = "ez80", feature = "math"))]
    math();
    #[cfg(target_arch = "ez80")]
    float_fmt();
    let fails = unsafe { FAILS };
    print!("\n{} failures\n", fails);
    fails as isize
}
