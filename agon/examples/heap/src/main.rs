//! Heap allocation (`alloc`: `Box`, `Vec`, `String`, collections, `Rc`) through the agon crate's
//! global allocator (`agon::Heap`). Every check prints `ok` or `FAIL`; `black_box` keeps
//! the work at run time.

#![no_std]
#![no_main]

extern crate alloc;

use agon::{print, println};
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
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

/// A small xorshift generator, so the stress test is reproducible.
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

#[repr(align(16))]
struct Aligned16([u8; 5]);

trait Shape {
    fn area(&self) -> u32;
}
struct Rect(u32, u32);
struct Square(u32);
impl Shape for Rect {
    fn area(&self) -> u32 {
        self.0 * self.1
    }
}
impl Shape for Square {
    fn area(&self) -> u32 {
        self.0 * self.0
    }
}

/// Random allocations, reallocations and frees of blocks filled with a pattern derived
/// from their index; every block is checked before it is resized or freed.
fn stress() -> bool {
    let mut rng = Rng(0x1234_5678);
    let mut blocks: Vec<Option<Vec<u8>>> = (0..40).map(|_| None).collect();
    let fill = |v: &mut Vec<u8>, i: usize| {
        for (j, b) in v.iter_mut().enumerate() {
            *b = (i * 7 + j) as u8;
        }
    };
    let good = |v: &Vec<u8>, i: usize| v.iter().enumerate().all(|(j, &b)| b == (i * 7 + j) as u8);
    for _ in 0..2000 {
        let i = rng.next() as usize % blocks.len();
        let size = (rng.next() % 600) as usize;
        match blocks[i].take() {
            None => {
                let mut v = vec![0u8; size];
                fill(&mut v, i);
                blocks[i] = Some(v);
            }
            Some(mut v) => {
                if !good(&v, i) {
                    return false;
                }
                if rng.next() % 2 == 0 {
                    v.resize(size, 0); // realloc, smaller or larger
                    fill(&mut v, i);
                    blocks[i] = Some(v);
                }
            }
        }
    }
    blocks.iter().enumerate().all(|(i, b)| b.as_ref().is_none_or(|v| good(v, i)))
}

/// Every 61st byte and the last one are `x` (checking every byte of big blocks is slow).
fn sampled(v: &[u8], x: u8) -> bool {
    v.iter().step_by(61).all(|&b| b == x) && v.last() == Some(&x)
}

#[inline(never)]
fn btree() -> bool {
    let mut m = BTreeMap::new();
    for i in 0..bb(200u32) {
        m.insert(i.wrapping_mul(2654435761) % 1000, i);
    }
    let sorted = m.keys().zip(m.keys().skip(1)).all(|(a, b)| a < b);
    if !(m.len() == 200 && sorted) {
        println!("len {} sorted {} first {:?}", m.len(), sorted, m.iter().take(8).collect::<Vec<_>>());
    }
    m.len() == 200 && sorted
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    println!("Rust alloc test on Agon");

    let b = Box::new(bb(41u32));
    check("Box", *b + 1 == 42);

    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Rect(bb(3), 4)), Box::new(Square(bb(5)))];
    check("Box<dyn Trait>", shapes.iter().map(|s| s.area()).sum::<u32>() == 37);

    let mut v = Vec::new();
    for i in 0..bb(1000u32) {
        v.push(i * i);
    }
    check("Vec push 1000", v.len() == 1000 && v[999] == 998001 && v.capacity() >= 1000);
    v.retain(|x| x % 3 == 0);
    v.shrink_to_fit();
    check("Vec retain/shrink", v.len() == 334 && v.capacity() == 334);
    let mut w: Vec<u64> = (0..bb(300u64)).rev().collect();
    w.sort_unstable();
    check("Vec sort", w.iter().enumerate().all(|(i, &x)| x == i as u64));
    let mut w2: Vec<i32> = (0..bb(200i32)).map(|x| (x * 37) % 101 - 50).collect();
    w2.sort(); // merge sort: allocates a buffer
    check("Vec stable sort", w2.windows(2).all(|p| p[0] <= p[1]));

    let mut s = String::new();
    for i in 0..bb(50) {
        s.push_str(&i.to_string());
    }
    check("String", s.len() == 90 && s.ends_with("4849"));
    let f = format!("{}-{:x}-{:?}-{}", bb(-12i32), bb(255u8), bb("q"), bb(1.5f64));
    check("format!", f == "-12-ff-\"q\"-1.5");
    check("to_uppercase", bb("agon é").to_uppercase() == "AGON É");

    check("BTreeMap", btree());
    let mut q: VecDeque<u16> = VecDeque::new();
    for i in 0..bb(100u16) {
        q.push_back(i);
        q.push_front(i);
    }
    check("VecDeque", q.len() == 200 && q.front() == Some(&99) && q.back() == Some(&99));

    let rc = Rc::new(vec![1u8, 2, 3]);
    let rc2 = Rc::clone(&rc);
    check("Rc", Rc::strong_count(&rc) == 2 && rc2[2] == 3);
    drop(rc2);
    check("Rc drop", Rc::strong_count(&rc) == 1);

    let a: Vec<Box<Aligned16>> = (0..bb(8u8)).map(|i| Box::new(Aligned16([i; 5]))).collect();
    check(
        "align(16)",
        a.iter().enumerate().all(|(i, b)| (&**b as *const _ as usize) % 16 == 0 && b.0 == [i as u8; 5]),
    );
    let mut av: Vec<Aligned16> = Vec::new();
    for i in 0..bb(20u8) {
        av.push(Aligned16([i; 5])); // realloc of an over-aligned block
    }
    check(
        "align(16) realloc",
        av.as_ptr() as usize % 16 == 0 && av.iter().enumerate().all(|(i, x)| x.0 == [i as u8; 5]),
    );

    check("stress", stress());

    // A big block (heap is ~400 KiB), freed and then reused.
    let big = vec![0xA5u8; bb(200_000)];
    let big_ptr = big.as_ptr();
    check("200 KB", big.len() == 200_000 && sampled(&big, 0xA5));
    drop(big);
    let again = vec![1u8; bb(150_000)];
    // (the freed block went back to the unused space at the top, where this one starts)
    let again_at = again.as_ptr() as usize;
    check("reuse freed", (big_ptr as usize..big_ptr as usize + 200_000).contains(&again_at));
    drop(again);

    // Running out: try_reserve fails cleanly instead of overrunning the stack. With a
    // bigger reserve below the stack (the heap has not grown that far yet).
    check("stack reserve default", agon::stack_reserve() == 4096);
    const RESERVE: usize = 32 * 1024;
    agon::set_stack_reserve(RESERVE);
    let mut huge: Vec<u8> = Vec::new();
    check("try_reserve too big", huge.try_reserve(bb(1_000_000)).is_err());
    let mut chunks = Vec::new();
    let mut total = 0usize;
    loop {
        let mut c: Vec<u8> = Vec::new();
        if c.try_reserve_exact(bb(16 * 1024)).is_err() {
            break;
        }
        c.resize(16 * 1024, 0x5A);
        total += c.len();
        chunks.push(c);
    }
    let sp = &total as *const usize as usize;
    let top = chunks.iter().map(|c| c.as_ptr() as usize + c.len()).max().unwrap_or(0);
    println!("heap full after {} KiB; highest block end {:x}, SP {:x}", total / 1024, top, sp);
    // Stops within one chunk of SP - RESERVE, and never closer. (The heap sees SP a few call
    // frames below this one, hence the extra 1 KiB.)
    check("heap full", top + RESERVE <= sp && sp - top < RESERVE + 16 * 1024 + 1024 && total > 150 * 1024);
    check("heap intact", chunks.iter().all(|c| sampled(c, 0x5A)));
    drop(chunks);
    agon::set_stack_reserve(4096);
    let mut more: Vec<u8> = Vec::new();
    check("smaller reserve: grows", more.try_reserve_exact(bb(RESERVE - 8 * 1024)).is_ok() && {
        more.resize(RESERVE - 8 * 1024, 1);
        more.as_ptr() as usize + more.len() + 4096 <= sp
    });
    drop(more);
    // The freed chunks merge again into blocks bigger than one chunk.
    check("heap reusable", sampled(&vec![7u8; bb(total - 32 * 1024)], 7));

    let fails = unsafe { FAILS };
    print!("\n{} failures\n", fails);
    fails as isize
}

