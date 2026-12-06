//! `agon::gpiovideo`, the EZ80 GPIO video driver (framebuffer Agon: Rainbow MOS, the GPIO
//! VGA adapter and the driver, `load video_driver.bin` and `run`): lists the modes, draws
//! the RGB332 palette in mode 2, scrolls it with the scanline offsets, counts frames with
//! a pre-image callback and plays a square wave, until a key is pressed (or 600 frames).

#![no_std]
#![no_main]

extern crate alloc;

use agon::gpiovideo::{GpioVideo, mode_flags};
use agon::println;
use alloc::vec;
use core::ptr::{addr_of, addr_of_mut};

const MODE: u8 = 2;

/// Counted by the pre-image callback (in the driver's interrupt).
static mut CALLBACKS: usize = 0;

extern "C" fn pre_image() {
    unsafe { addr_of_mut!(CALLBACKS).write_volatile(addr_of!(CALLBACKS).read_volatile() + 1) };
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    let Some(video) = GpioVideo::new() else {
        println!("no GPIO video driver loaded");
        return 1;
    };
    println!("GPIO video driver, API version {}", video.version());
    for (n, m) in video.modes() {
        let khz = if m.flags & mode_flags::KHZ_31 != 0 { "31kHz" } else { "15kHz" };
        let hz = if m.flags & mode_flags::HZ_50 != 0 { 50 } else { 60 };
        let slow = if m.flags & mode_flags::SLOW != 0 { ", slow" } else { "" };
        println!("mode {n:2}: {}x{} x{} ({khz} {hz}Hz{slow})", m.width, m.height, m.scan_multiplier);
    }

    // The framebuffer, the scanline offsets (the driver keeps reading both: leaked, and put
    // back below before exiting) and the mode.
    let saved_fb = video.framebuffer();
    let saved_offsets = video.scanline_offsets();
    let info = video.lookup_mode(MODE).unwrap();
    let (w, h) = (info.width, info.height);
    let fb = vec![0u8; w * h].leak();
    for y in 0..h {
        for x in 0..w {
            fb[y * w + x] = (x * 256 / w) as u8 ^ (y as u8 & 0xE0);
        }
    }
    video.set_framebuffer(fb.as_mut_ptr());
    let offsets = vec![0usize; info.scanlines()].leak();
    let offsets_ptr = offsets.as_mut_ptr();
    video.set_mode_with(MODE, offsets).unwrap();
    let m = video.mode_info().unwrap();
    println!("now in {}x{}, {} scanlines", m.width, m.height, m.scanlines());
    // Each row shown scan_multiplier times.
    let offsets = unsafe { core::slice::from_raw_parts_mut(offsets_ptr, m.scanlines()) };
    println!("offsets: {} {} {} {} {} ... {}", offsets[0], offsets[1], offsets[3], offsets[4], offsets[5], offsets[m.scanlines() - 1]);
    // fillscanlineoffsetarray makes the same array.
    let mut check = vec![1usize; m.scanlines()];
    video.fill_scanline_offsets(&mut check, w, m.height, m.scan_multiplier as u8).unwrap();
    println!("fill_scanline_offsets {}", if check[..] == offsets[..] { "matches" } else { "DIFFERS" });
    let previous = unsafe { video.set_pre_image_callback(Some(pre_image)) };

    let mut audio = video.audio();
    let square = [0u8, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
    let (mut frames, mut phase, mut spins, mut scroll) = (0usize, 0usize, 0usize, 0usize);
    let mut key = None;
    let mut last = video.frame_counter();
    while frames < 600 && spins < 2_000_000 {
        audio.refresh();
        while audio.try_queue(square[phase % square.len()]) {
            phase += 1;
        }
        if let Some(e) = video.poll_keyboard_event() {
            if e.down != 0 {
                key = Some(e);
                break;
            }
        }
        let counter = video.frame_counter();
        spins += 1;
        if counter != last {
            frames += counter.wrapping_sub(last) as usize;
            last = counter;
            spins = 0;
            // Scroll: the image starts a row further down each frame.
            scroll = if scroll + 1 == h { 0 } else { scroll + 1 };
            let mut row = scroll;
            for line in offsets.chunks_mut(m.scan_multiplier) {
                line.fill(row * w);
                row = if row + 1 == h { 0 } else { row + 1 };
            }
        }
    }

    unsafe { video.set_pre_image_routine(previous) };
    video.stop();
    unsafe { video.set_scanline_offsets(saved_offsets) };
    video.set_framebuffer(saved_fb);
    println!("{frames} frames, {} pre-image callbacks, {phase} audio packets", unsafe { addr_of!(CALLBACKS).read_volatile() });
    if let Some(e) = key {
        println!("stopped by key {:?}", e);
    }
    0
}
