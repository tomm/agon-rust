//! Exercises a broad slice of the compiler and runtime on the Agon. Every check
//! prints `ok` or `FAIL`; `black_box` keeps the work at run time.

#![no_std]
#![no_main]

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
        Buf { data: [0; 64], len: 0 }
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

trait Shape {
    fn area(&self) -> u32;
    fn name(&self) -> &'static str;
}
struct Rect(u16, u16);
struct Square(u16);
impl Shape for Rect {
    fn area(&self) -> u32 {
        self.0 as u32 * self.1 as u32
    }
    fn name(&self) -> &'static str {
        "rect"
    }
}
impl Shape for Square {
    fn area(&self) -> u32 {
        self.0 as u32 * self.0 as u32
    }
    fn name(&self) -> &'static str {
        "square"
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Point3 {
    x: i32,
    y: i32,
    z: i32,
}

#[inline(never)]
fn make_point(a: i32) -> Point3 {
    Point3 { x: a, y: a * 2, z: -a }
}

#[inline(never)]
fn split_pair(s: &str) -> (&str, &str) {
    s.split_once(',').unwrap_or((s, ""))
}

#[inline(never)]
/// Calls into AgonDev's C library: C `int` is 24 bits, `long` 32.
fn c_ffi() {
    use core::ffi::{c_char, c_int, c_long};

    #[repr(C)]
    struct DivT {
        quot: c_int,
        rem: c_int,
    }
    unsafe extern "C" {
        fn abs(x: c_int) -> c_int;
        fn labs(x: c_long) -> c_long;
        fn atoi(s: *const c_char) -> c_int;
        fn div(n: c_int, d: c_int) -> DivT;
    }

    check("trailing_zeros", bb(0x80u8).trailing_zeros() == 7 && bb(0x0100u16).trailing_zeros() == 8
        && bb(0x40_0000usize).trailing_zeros() == 22 && bb(0usize).trailing_zeros() == 24
        && bb(0x8000_0000u32).trailing_zeros() == 31 && bb(1u64 << 40).trailing_zeros() == 40
        && bb(0u64).trailing_zeros() == 64 && bb(1u128 << 100).trailing_zeros() == 100);
    check("leading_zeros", bb(1u8).leading_zeros() == 7 && bb(1usize).leading_zeros() == 23
        && bb(1u32).leading_zeros() == 31 && bb(1u64).leading_zeros() == 63);
    let sv = agon_mos::sysvars();
    check("sysvars screen", sv.scr_cols > 0 && sv.scr_rows > 0 && sv.scr_width >= sv.scr_cols as u16);
    let t0 = sv.time;
    let mut spins = 0u32;
    while agon_mos::sysvars().time == t0 && spins < 1_000_000 {
        spins += 1;
    }
    check("sysvars time advances", agon_mos::sysvars().time != t0);
    check("c_int is 24-bit", core::mem::size_of::<c_int>() == 3);
    unsafe {
        check("c abs", abs(bb(-1_000_000)) == 1_000_000);
        check("c labs", labs(bb(-100_000_000)) == 100_000_000);
        check("c atoi", atoi(bb(c"-4194303".as_ptr())) == -4_194_303);
        let d = div(bb(-7_654_321), bb(1000));
        check("c div", d.quot == -7654 && d.rem == -321);
    }
}

fn fib(n: u32) -> u32 {
    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    println!("Rust smoke test on Agon");

    // 16-bit arithmetic
    let a: u16 = bb(40000);
    let b: u16 = bb(7);
    check("u16 div/rem", a / b == 5714 && a % b == 2);
    let c: i16 = bb(-1234);
    check("i16 div/rem", c / bb(10) == -123 && c % bb(10) == -4);
    check("u16 mul wrap", a.wrapping_mul(b) == 17856);
    check("u16 shifts", (bb(0x8001u16) >> bb(3)) == 0x1000 && (bb(3u16) << bb(14)) == 0xC000);
    check("i16 sar", (bb(-32768i16) >> bb(15)) == -1);

    // 32-bit
    let x: u32 = bb(3_000_000_000);
    let y: u32 = bb(12345);
    check("u32 div/rem", x / y == 243013 && x % y == 4515);
    check("u32 mul", bb(65537u32).wrapping_mul(bb(65537)) == 131073);
    let z: i32 = bb(-2_000_000_000);
    check("i32 div/rem", z / bb(7) == -285714285 && z % bb(7) == -5);
    check("i32 compare", bb(-5i32) < bb(3i32) && bb(70000i32) > bb(-70000i32));
    check("u32 compare", bb(0x8000_0000u32) > bb(5u32));
    check("u32 shifts", (bb(1u32) << bb(31)) == 0x8000_0000 && (bb(0x8000_0000u32) >> bb(17)) == 0x4000);
    check("checked_add overflow", bb(u32::MAX).checked_add(bb(1)).is_none());

    // 64-bit
    let p: u64 = bb(0x1234_5678_9ABC_DEF0);
    check("u64 add/sub", p + bb(0x10) - bb(0x20) == 0x1234_5678_9ABC_DEE0);
    check("u64 shifts", (p >> bb(36)) == 0x123_4567 && (bb(1u64) << bb(63)) == 1 << 63);
    check("u64 mul", bb(4_000_000_000u64) * bb(3) == 12_000_000_000);
    check("u64 div", bb(12_000_000_000u64) / bb(7) == 1_714_285_714);

    // formatting
    fmt_eq!("fmt u16", "65535", "{}", bb(u16::MAX));
    fmt_eq!("fmt i16", "-32768", "{}", bb(i16::MIN));
    fmt_eq!("fmt u32", "4294967295", "{}", bb(u32::MAX));
    fmt_eq!("fmt i32", "-2147483648", "{}", bb(i32::MIN));
    fmt_eq!("fmt u64", "18446744073709551615", "{}", bb(u64::MAX));
    fmt_eq!("fmt hex", "beef 0xBEEF", "{:x} {:#X}", bb(0xBEEFu16), bb(0xBEEFu16));
    fmt_eq!("fmt pad", "[   42|42   |00042]", "[{:5}|{:<5}|{:05}]", bb(42), bb(42), bb(42));
    fmt_eq!("fmt debug struct", "Point3 { x: 1, y: 2, z: -1 }", "{:?}", make_point(bb(1)));
    fmt_eq!("fmt str/char", "hi Z!", "{} {}{}", "hi", 'Z', '!');
    fmt_eq!("fmt bool/option", "true Some(3) None", "{} {:?} {:?}", bb(true), Some(bb(3u8)), None::<u8>);

    // slices, iterators, closures
    let arr = bb([5u16, 3, 9, 1, 7, 2, 8]);
    let sum: u16 = arr.iter().sum();
    check("iter sum", sum == 35);
    let max = arr.iter().copied().max().unwrap();
    check("iter max", max == 9);
    let evens = arr.iter().filter(|&&v| v % 2 == 0).count();
    check("iter filter", evens == 2);
    let mut sorted = arr;
    sorted.sort_unstable();
    check("sort", sorted == [1, 2, 3, 5, 7, 8, 9]);
    let k = bb(3u16);
    let scaled: u16 = arr.iter().map(|v| v * k).fold(0, |acc, v| acc + v);
    check("closure capture", scaled == 105);

    // strings
    let (l, r) = split_pair(bb("left,right"));
    check("split_once", l == "left" && r == "right");
    check("str parse", bb("12345").parse::<u16>() == Ok(12345) && bb("-77").parse::<i32>() == Ok(-77));
    check("chars", bb("héllo").chars().count() == 5);

    // trait objects (indirect calls)
    let shapes: [&dyn Shape; 2] = [&Rect(bb(300), bb(400)), &Square(bb(12))];
    let total: u32 = shapes.iter().map(|s| s.area()).sum();
    check("dyn dispatch", total == 120144 && shapes[1].name() == "square");

    // struct return, recursion
    check("struct return", make_point(bb(-7)) == Point3 { x: -7, y: -14, z: 7 });
    check("recursion", fib(bb(20)) == 6765);

    // 128-bit
    let big: u128 = bb(u64::MAX as u128) * bb(3);
    check("u128 mul", big == 55340232221128654845);
    fmt_eq!("fmt u128", "55340232221128654845", "{}", big);

    c_ffi();

    let fails = unsafe { FAILS };
    print!("\n{} failures\n", fails);

    if bb(true) {
        // Checked arithmetic panics go through the panic handler and exit to MOS.
        let zero = bb(0u16);
        println!("now dividing by zero to test the panic handler:");
        let _ = bb(1u16) / zero;
    }
    fails as isize
}
