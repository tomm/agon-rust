//! Minimal runtime support for Rust programs on the Agon Light under MOS, running in eZ80
//! ADL mode (target `ez80-agon-mos`, 24-bit addresses).
//!
//! The program provides its entry point as
//!
//! ```ignore
//! #[unsafe(no_mangle)]
//! pub extern "C" fn main() -> isize { 0 }
//! ```
//!
//! (`isize` is the width of C `int`, 24 bits.) AgonDev's startup code calls it; the return
//! value is the MOS error code.

#![no_std]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod env;
#[cfg(feature = "alloc")]
pub mod fs;
pub mod io;
pub mod mos;
mod path;
mod sysvars;
pub mod vdp;

pub use sysvars::{SysVars, sysvars, sysvars_ptr};

use core::fmt;

unsafe extern "C" {
    fn agon_putch(c: u8);
    fn agon_write(buf: *const u8, len: u16);
    fn agon_getkey() -> u8;
    fn agon_exit(code: isize) -> !;
}

/// Send one byte to the VDP (MOS `RST 10h`).
#[inline]
pub fn putch(c: u8) {
    unsafe { agon_putch(c) }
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

/// The heap: AgonDev's `malloc`/`realloc`/`free` from `libagon.a`, so Rust and C code share
/// one allocator. The heap starts after `.bss` and grows towards the stack; it stops
/// [`stack_reserve`] bytes (4 KiB unless changed) short of the stack pointer
/// (`asm/heap.s`), and allocations beyond that fail.
///
/// With the `global-allocator` feature (on by default) this is the `#[global_allocator]`,
/// which makes `alloc` (`Box`, `Vec`, `String`, `format!`, ...) usable.
pub struct Malloc;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut u8;
    fn realloc(ptr: *mut u8, size: usize) -> *mut u8;
    fn free(ptr: *mut u8);
}

unsafe extern "C" {
    /// Read by `sbrk` in `asm/heap.s`.
    static mut agon_stack_reserve: usize;
}

/// Bytes the heap leaves free below the stack pointer: it does not grow past
/// `SP - stack_reserve()`, measured when it grows. 4096 unless changed with
/// [`set_stack_reserve`].
pub fn stack_reserve() -> usize {
    unsafe { core::ptr::addr_of!(agon_stack_reserve).read() }
}

/// Sets how many bytes the heap leaves free below the stack pointer (see
/// [`stack_reserve`]). Raise it at the start of `main`, before allocating, for programs
/// that need more stack than that below where `main` runs; it does not take back memory
/// the heap already has. Nothing detects the stack outgrowing the reserve.
pub fn set_stack_reserve(bytes: usize) {
    unsafe { core::ptr::addr_of_mut!(agon_stack_reserve).write(bytes) }
}

/// Bytes before an over-aligned block holding the pointer `malloc` returned.
const PTR: usize = core::mem::size_of::<usize>();

unsafe impl core::alloc::GlobalAlloc for Malloc {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        // `malloc` returns byte-aligned blocks, which is all that the target's types need
        // (everything is 1-aligned) unless one asks for more with `#[repr(align(N))]`.
        if layout.align() == 1 {
            return unsafe { malloc(layout.size()) };
        }
        // Over-allocate, align within the block and keep the original pointer just
        // before the aligned one.
        let Some(size) = layout.size().checked_add(layout.align() - 1 + PTR) else {
            return core::ptr::null_mut();
        };
        let raw = unsafe { malloc(size) };
        if raw.is_null() {
            return raw;
        }
        let addr = (raw as usize + PTR).next_multiple_of(layout.align());
        let ptr = unsafe { raw.add(addr - raw as usize) };
        unsafe { ptr.sub(PTR).cast::<*mut u8>().write_unaligned(raw) };
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: core::alloc::Layout) {
        let raw = if layout.align() == 1 {
            ptr
        } else {
            unsafe { ptr.sub(PTR).cast::<*mut u8>().read_unaligned() }
        };
        unsafe { free(raw) }
    }

    unsafe fn realloc(
        &self,
        ptr: *mut u8,
        layout: core::alloc::Layout,
        new_size: usize,
    ) -> *mut u8 {
        if layout.align() == 1 {
            return unsafe { realloc(ptr, new_size) };
        }
        let new_layout =
            unsafe { core::alloc::Layout::from_size_align_unchecked(new_size, layout.align()) };
        let new = unsafe { self.alloc(new_layout) };
        if !new.is_null() {
            unsafe {
                core::ptr::copy_nonoverlapping(ptr, new, layout.size().min(new_size));
                self.dealloc(ptr, layout);
            }
        }
        new
    }
}

#[cfg(feature = "global-allocator")]
#[global_allocator]
static ALLOCATOR: Malloc = Malloc;

#[cfg(feature = "panic-handler")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    println!("\npanic: {}", info);
    exit(1)
}
