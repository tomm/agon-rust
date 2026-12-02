#![no_std]
#![no_main]

use agon_mos::{println, write};

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    write(b"Hello from Rust on the Agon!\r\n");

    let mut sum: u16 = 0;
    for i in 1..=10u16 {
        sum += i * i;
    }
    println!("sum of squares 1..=10 = {}", sum);
    0
}
