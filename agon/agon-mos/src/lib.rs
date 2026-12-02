//! Minimal runtime support for Rust programs on the Agon Light under MOS, either in eZ80
//! Z80 mode (target `z80-agon-mos`, 16-bit) or ADL mode (target `ez80-agon-mos`, 24-bit).
//!
//! The program provides its entry point as
//!
//! ```ignore
//! #[unsafe(no_mangle)]
//! pub extern "C" fn main() -> isize { 0 }
//! ```
//!
//! (`isize` is the width of C `int` on both targets.) In Z80 mode our startup code
//! (`asm/crt0.s`) calls it after setting up a stack at the top of the program's 64 KiB
//! segment and clearing `.bss`; in ADL mode AgDev's startup code does. The return value is
//! the MOS error code.

#![no_std]

use core::fmt;

unsafe extern "C" {
    fn agon_putchar(c: u8);
    fn agon_write(buf: *const u8, len: u16);
    fn agon_getkey() -> u8;
    fn agon_exit(code: isize) -> !;
}

/// Send one byte to the VDP (MOS `RST 10h`).
#[inline]
pub fn putchar(c: u8) {
    unsafe { agon_putchar(c) }
}

/// Send bytes to the VDP (MOS `RST 18h`).
pub fn write(bytes: &[u8]) {
    for chunk in bytes.chunks(u16::MAX as usize) {
        unsafe { agon_write(chunk.as_ptr(), chunk.len() as u16) }
    }
}

/// Wait for a key press and return its ASCII code (MOS `mos_getkey`).
pub fn getkey() -> u8 {
    unsafe { agon_getkey() }
}

/// Return to MOS immediately with the given error code.
pub fn exit(code: isize) -> ! {
    unsafe { agon_exit(code) }
}

/// The VDP text console. `\n` is translated to `\r\n`.
pub struct Console;

impl fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let mut bytes = s.as_bytes();
        while let Some(i) = bytes.iter().position(|&b| b == b'\n') {
            write(&bytes[..i]);
            write(b"\r\n");
            bytes = &bytes[i + 1..];
        }
        write(bytes);
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        let _ = core::fmt::Write::write_fmt(&mut $crate::Console, format_args!($($arg)*));
    }};
}

#[macro_export]
macro_rules! println {
    () => { $crate::write(b"\r\n") };
    ($($arg:tt)*) => {{
        $crate::print!($($arg)*);
        $crate::write(b"\r\n");
    }};
}

#[cfg(feature = "panic-handler")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    println!("\npanic: {}", info);
    exit(1)
}
