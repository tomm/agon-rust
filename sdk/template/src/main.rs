#![no_std]
#![no_main]

use agon::println;

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    println!("Hello from Rust on the Agon!");
    0
}
