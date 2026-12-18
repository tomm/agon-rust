//! MOS API calls through `agon::mos`: errors, commands, the RTC, interrupt and keyboard
//! vectors, the MOS 3.2 calls (keyboard events, restart vectors, interrupt-driven sends to
//! the VDP, and `agon::vdp::AsyncVdpWriter` over them), UART1, I2C and raw SD card blocks. Every check prints `ok`, `FAIL` or `skip`.
//!
//! The SD card checks need MOS 3.2 (earlier ones get these calls wrong) and, in the
//! emulator, `AGON_SDCARD_IMG=1`, so that the SD card is an image with blocks; they write
//! only to that image.

#![no_std]
#![no_main]

use agon::atomic::{AtomicBits, AtomicCounter, AtomicFlag, AtomicUsize, TryLock};
use agon::io::{ErrorKind, Result};
use agon::mos::{self, I2cSpeed, KeyEvent, RtcSet, SD_BLOCK, SdUnlockCode, UartConfig};
use agon::println;
use agon::vdp::{AsyncVdpWriter, VdpWriter};
use core::arch::{asm, global_asm};
use core::fmt::Write;

static mut FAILS: u16 = 0;

fn check(name: &str, ok: bool) {
    if ok {
        println!("ok   {}", name);
    } else {
        unsafe { FAILS += 1 };
        println!("FAIL {}", name);
    }
}

/// Checks that `result` is an error of `kind`.
fn check_err<T>(name: &str, result: Result<T>, kind: ErrorKind) {
    match result {
        Err(e) if e.kind() == kind => println!("ok   {} ({})", name, e),
        Err(e) => {
            unsafe { FAILS += 1 };
            println!("FAIL {}: {:?}", name, e);
        }
        Ok(_) => {
            unsafe { FAILS += 1 };
            println!("FAIL {}: succeeded", name);
        }
    }
}

fn check_ok<T>(name: &str, result: Result<T>) -> Option<T> {
    match result {
        Ok(v) => {
            println!("ok   {}", name);
            Some(v)
        }
        Err(e) => {
            unsafe { FAILS += 1 };
            println!("FAIL {}: {:?}", name, e);
            None
        }
    }
}

// An interrupt service routine that does nothing, to install and take out again.
global_asm!(
    ".section .text.dummy_isr,\"ax\",@progbits",
    ".global _dummy_isr",
    "_dummy_isr:",
    "ei",
    "reti.l",
);
unsafe extern "C" {
    fn dummy_isr();
}

static mut KEY: Option<KeyEvent> = None;

// A restart 0x10 (VDU output) handler that counts calls (`inc (hl)` on an AtomicCounter),
// then goes on to the previous one.
#[unsafe(no_mangle)]
static RST10_COUNT: AtomicCounter = AtomicCounter::new(0);
#[unsafe(no_mangle)]
static mut RST10_PREV: usize = 0;
global_asm!(
    ".section .text.rst10_hook,\"ax\",@progbits",
    ".global _rst10_hook",
    "_rst10_hook:",
    "push hl",
    "push af",
    "ld hl, _RST10_COUNT",
    "inc (hl)",
    "pop af",
    "ld hl, (_RST10_PREV)",
    "ex (sp), hl",
    "ret",
);
unsafe extern "C" {
    fn rst10_hook();
}

/// Set by the `uart0_async_send` callback (from MOS's UART0 interrupt).
static SENT: AtomicFlag = AtomicFlag::new(false);

extern "C" fn on_sent() {
    SENT.set();
}

extern "C" fn on_key(event: &KeyEvent) {
    unsafe { KEY = Some(*event) };
}

fn errors_and_commands() {
    let mut buf = [0u8; 64];
    check("get_error 4", mos::get_error(4, &mut buf) == "Could not find file");
    let mut small = [0u8; 6];
    check("get_error truncated", mos::get_error(4, &mut small) == "Could");
    check("get_error empty buffer", mos::get_error(4, &mut []) == "");
    check_ok("oscli cd /", mos::oscli("cd /"));
    match mos::oscli("nosuchcommand") {
        Err(e) if e.raw_os_error() == Some(20) => println!("ok   oscli unknown command ({})", e),
        r => {
            unsafe { FAILS += 1 };
            println!("FAIL oscli unknown command: {:?}", r);
        }
    }
    check_err("oscli too long", mos::oscli(core::str::from_utf8(&[b'x'; 300]).unwrap()), ErrorKind::InvalidInput);
}

fn rtc() {
    let mut buf = [0u8; 32];
    let s = mos::get_rtc(&mut buf);
    println!("     get_rtc: {}", s);
    check("get_rtc", !s.is_empty());
    let t = mos::unpack_rtc(mos::RTC_REFRESH_BEFORE);
    let (year, doy) = (t.year, t.day_of_year);
    if t.month == 0 {
        // agon-cli-emulator has no RTC: it answers nothing, and MOS keeps zeros.
        println!("skip unpack_rtc, set_rtc: no RTC (month 0)");
        return;
    }
    println!(
        "     unpack_rtc: {}-{:02}-{:02} {:02}:{:02}:{:02}, day of week {}, day of year {}",
        year, t.month, t.day, t.hour, t.minute, t.second, t.day_of_week, doy
    );
    check(
        "unpack_rtc in range",
        year >= 1980
            && (1..=12).contains(&t.month)
            && (1..=31).contains(&t.day)
            && t.hour < 24
            && t.minute < 60
            && t.second < 60,
    );
    let set = RtcSet { year: 2031, month: 7, day: 8, hour: 9, minute: 10, second: 11 };
    check_ok("set_rtc", mos::set_rtc(&set));
    let u = mos::unpack_rtc(mos::RTC_REFRESH_BEFORE);
    let year2 = u.year;
    println!("     after set_rtc: {}-{:02}-{:02} {:02}:{:02}:{:02}", year2, u.month, u.day, u.hour, u.minute, u.second);
    check(
        "set_rtc then unpack_rtc",
        year2 == 2031 && u.month == 7 && u.day == 8 && u.hour == 9 && u.minute == 10,
    );
    // Put the clock back (to within the seconds this took).
    let back = RtcSet { year, month: t.month, day: t.day, hour: t.hour, minute: t.minute, second: t.second };
    check_ok("set_rtc back", mos::set_rtc(&back));
    check_err("set_rtc year 1979", mos::set_rtc(&RtcSet { year: 1979, ..back }), ErrorKind::InvalidInput);
}

fn vectors() {
    let isr = dummy_isr as *const ();
    let prev = unsafe { mos::set_int_vector(0x1A, isr) };
    let ours = unsafe { mos::set_int_vector(0x1A, prev) };
    check("set_int_vector returns the previous handler", ours == isr && !prev.is_null());

    // MOS calls the keyboard vector from its interrupt handler with the packet in DE; call
    // the trampoline that way here.
    unsafe { mos::set_kb_vector(Some(on_key)) };
    let packet = KeyEvent { ascii: b'q', modifiers: 2, vkey: 0x51, down: 1 };
    let ix_before: usize;
    let ix_after: usize;
    unsafe {
        asm!("push ix", "pop {0}", out(reg_pair) ix_before);
        asm!(
            "call _agon_kb_trampoline",
            inout("de") &packet as *const KeyEvent => _,
            out("a") _, out("bc") _, out("hl") _,
        );
        asm!("push ix", "pop {0}", out(reg_pair) ix_after);
    }
    let key = unsafe { (&raw const KEY).read() };
    check("set_kb_vector handler gets the packet", key == Some(packet));
    check("set_kb_vector trampoline keeps IX", ix_before == ix_after);
    unsafe { mos::set_kb_vector(None) };
}

/// `agon::atomic`, from one side (the interrupt-side uses are `SENT` and `RST10_COUNT`).
fn atomics() {
    let flag = AtomicFlag::new(false);
    check("AtomicFlag::take when clear", !flag.take());
    flag.set();
    check("AtomicFlag::is_set", flag.is_set());
    check("AtomicFlag::take when set", flag.take() && !flag.is_set() && !flag.take());
    flag.set();
    flag.clear();
    check("AtomicFlag::clear", !flag.is_set());

    let n = AtomicCounter::new(0);
    check("AtomicCounter::try_decrement at 0", !n.try_decrement() && n.load() == 0);
    n.increment();
    n.increment();
    check("AtomicCounter::increment", n.load() == 2);
    check("AtomicCounter::try_decrement", n.try_decrement() && n.load() == 1);
    check("AtomicCounter::decrement to 0", n.decrement() && n.load() == 0);
    check("AtomicCounter::decrement wraps", !n.decrement() && n.load() == 255);
    n.increment();
    check("AtomicCounter::increment wraps", n.load() == 0);
    n.store(127);
    check("AtomicCounter::try_decrement at 127", n.try_decrement() && n.load() == 126);
    n.store(2);
    check("AtomicCounter::decrement not to 0", !n.decrement() && n.load() == 1);

    let bits = AtomicBits::new(0b1000_0001);
    bits.set(0b0001_0010);
    check("AtomicBits::set", bits.load() == 0b1001_0011);
    bits.clear(0b1000_0010);
    check("AtomicBits::clear", bits.load() == 0b0001_0001);
    let mut byte = 0xF0u8;
    let mask = core::hint::black_box(0x30u8); // a mask not known at compile time
    unsafe { agon::atomic::clear_bits(&mut byte, mask) };
    unsafe { agon::atomic::set_bits(&mut byte, mask >> 4) };
    check("clear_bits/set_bits (runtime mask)", byte == 0xC3);

    let lock = TryLock::new();
    check("TryLock::try_lock when free", !lock.is_locked() && lock.try_lock() && lock.is_locked());
    check("TryLock::try_lock when held", !lock.try_lock());
    lock.unlock();
    check("TryLock::unlock", !lock.is_locked() && lock.try_lock());

    let x = AtomicUsize::new(0x123456);
    check("AtomicUsize::load", x.load() == 0x123456);
    x.store(0xFEDCBA);
    check("AtomicUsize::store", x.load() == 0xFEDCBA);

    check("AsyncVdpWriter claim", {
        let first = AsyncVdpWriter::new();
        let second = AsyncVdpWriter::new();
        first.is_some() && second.is_none()
    } && AsyncVdpWriter::new().is_some());
}

fn mos_3_2() {
    // Nothing presses keys in the emulator; just drain the buffer.
    let mut events = 0;
    while let Some(e) = mos::poll_keyboard_event() {
        events += 1;
        if events > 64 {
            break;
        }
        println!("     poll_keyboard_event: {:?}", e);
    }
    check("poll_keyboard_event drains", events <= 64);

    check_err("set_reset_vector 0x11", unsafe { mos::set_reset_vector(0x11, core::ptr::null()) }, ErrorKind::InvalidInput);
    let hook = rst10_hook as *const ();
    if let Some(prev) = check_ok("set_reset_vector 0x10", unsafe { mos::set_reset_vector(0x10, hook) }) {
        // No rst 0x10 until the hook knows where to go on to.
        unsafe { (&raw mut RST10_PREV).write_volatile(prev as usize) };
        agon::putch(b'<');
        agon::putch(b'>');
        agon::putch(b' ');
        let count = RST10_COUNT.load();
        let back = unsafe { mos::set_reset_vector(0x10, prev) };
        println!();
        check("set_reset_vector hook sees rst 0x10", count == 3);
        check("set_reset_vector returns the previous handler", matches!(back, Ok(p) if p == hook));
    }

    // Long enough to be still sending when the second call comes, and nothing else may
    // write to the VDP until it is done: check the results afterwards.
    static MESSAGE: &[u8] = b"     (sent by uart0_async_send: \
        0123456789012345678901234567890123456789012345678901234567890123456789\
        0123456789012345678901234567890123456789012345678901234567890123456789)\r\n";
    check_err("uart0_async_send empty", unsafe { mos::uart0_async_send(&[], None) }, ErrorKind::InvalidInput);
    let first = unsafe { mos::uart0_async_send(MESSAGE, Some(on_sent)) };
    let second = unsafe { mos::uart0_async_send(MESSAGE, None) };
    let mut spins = 0u32;
    while mos::uart0_async_busy() && spins < 1_000_000 {
        spins += 1;
    }
    let busy = mos::uart0_async_busy();
    check_ok("uart0_async_send", first);
    check_err("uart0_async_send while busy", second, ErrorKind::ResourceBusy);
    check("uart0_async_send finishes", !busy);
    check("uart0_async_send calls on_done", SENT.take());
    check("AtomicFlag::take clears it", !SENT.is_set());
}

/// `AsyncVdpWriter`: double-buffered sends over `uart0_async_send`. The lines it sends say
/// where they belong in the output; their order there is part of the test.
fn async_vdp() {
    let Some(mut vdp) = AsyncVdpWriter::with_capacity(256) else {
        check("AsyncVdpWriter::new", false);
        return;
    };
    check("AsyncVdpWriter::new", true);
    check("AsyncVdpWriter::new again refused", AsyncVdpWriter::new().is_none());

    let _ = write!(vdp, "never sent\r\n");
    check("AsyncVdpWriter pending", vdp.pending() == 12);
    vdp.discard();
    check("AsyncVdpWriter discard", vdp.pending() == 0);

    // A long first buffer, so that it is still being sent while the second is filled.
    for i in 0..4 {
        let _ = write!(vdp, "     async 1.{i}: 0123456789012345678901234567890123456789012345678901234567890123\r\n");
    }
    vdp.commit();
    let busy = vdp.is_busy();
    let _ = write!(vdp, "     async 2 (after async 1.3)\r\n");
    let refused = !vdp.try_commit();
    vdp.commit(); // waits for the first
    println!("     println (after async 2)");
    let busy_after_println = vdp.is_busy();
    check("AsyncVdpWriter commit returns while sending", busy);
    check("AsyncVdpWriter try_commit while sending", refused);
    check("println waits for the send", !busy_after_println);

    // A query flushes first: everything is sent by the time it returns (whether or not the
    // VDP answers; agon-cli-emulator's does not).
    let _ = write!(vdp, "     async 3 (before the query)\r\n");
    let _ = vdp.text_cursor();
    check("query flushes", vdp.pending() == 0 && !vdp.is_busy());

    let _ = write!(vdp, "     async 4 (sent by drop)\r\n");
    drop(vdp);
    check("AsyncVdpWriter drop sends and waits", !mos::uart0_async_busy());
    check("AsyncVdpWriter::new after drop", AsyncVdpWriter::new().is_some());
}

fn uart() {
    check("ugetc closed", mos::ugetc().is_none());
    check_err("uputc closed", mos::uputc(b'x'), ErrorKind::Other);
    mos::uopen(&UartConfig::new(115200));
    check_ok("uputc open", mos::uputc(b'x'));
    mos::uclose();
    check_err("uputc closed again", mos::uputc(b'x'), ErrorKind::Other);
}

fn i2c() {
    mos::i2c_open(I2cSpeed::Hz115200);
    // What answers depends on the I2C devices: none on a bare Agon ("no response") or in
    // the emulator ("bus error"). Any status will do; the call must just return.
    match mos::i2c_write(0x50, &[0]) {
        Ok(()) => println!("ok   i2c_write: device at 0x50"),
        Err(e) => println!("ok   i2c_write ({})", e),
    }
    let mut buf = [0u8; 4];
    match mos::i2c_read(0x50, &mut buf) {
        Ok(()) => println!("ok   i2c_read: {:?}", buf),
        Err(e) => println!("ok   i2c_read ({})", e),
    }
    check_err("i2c_write over 32 bytes", mos::i2c_write(0x50, &[0; 33]), ErrorKind::InvalidInput);
    check_err("i2c_read over 32 bytes", mos::i2c_read(0x50, &mut [0; 33]), ErrorKind::InvalidInput);
    mos::i2c_close();
}

fn sd() {
    let code = mos::sd_get_unlock_code();
    check("sd_get_unlock_code is stable", mos::sd_get_unlock_code() == code);
    let wrong = SdUnlockCode(code.0 ^ 1);
    if let Err(e) = mos::sd_init(code) {
        if e.kind() == ErrorKind::Other {
            // agon-cli-emulator's default SD card is a host directory, without blocks.
            println!("skip sd_*: no raw SD card ({}); run with AGON_SDCARD_IMG=1", e);
            return;
        }
    }
    println!("ok   sd_init");
    check_err("sd_init wrong code", mos::sd_init(wrong), ErrorKind::PermissionDenied);

    let mut boot = [0u8; SD_BLOCK];
    if check_ok("sd_read_blocks 0", mos::sd_read_blocks(code, 0, &mut boot)).is_none() {
        return;
    }
    check("block 0 ends 55 AA", boot[510..] == [0x55, 0xAA]);
    check_err("sd_read_blocks wrong code", mos::sd_read_blocks(wrong, 0, &mut boot), ErrorKind::PermissionDenied);
    check_err("sd_read_blocks partial block", mos::sd_read_blocks(code, 0, &mut boot[..100]), ErrorKind::InvalidInput);

    // Writing: only on the 32 MiB image agon-rust-run makes (block 0 is its FAT boot sector,
    // 65536 sectors in all), not on a real card. Use its last two blocks, past anything
    // mkfs.fat and the tests put there: write a pattern, read it back, put the old data back.
    let total = u32::from_le_bytes([boot[32], boot[33], boot[34], boot[35]]);
    if total != 65536 {
        println!("skip sd_write_blocks: not agon-rust-run's SD card image");
        return;
    }
    let sector = 65534;
    let mut old = [0u8; 2 * SD_BLOCK];
    if check_ok("sd_read_blocks 2", mos::sd_read_blocks(code, sector, &mut old)).is_none() {
        return;
    }
    let mut pattern = [0u8; 2 * SD_BLOCK];
    for (i, b) in pattern.iter_mut().enumerate() {
        *b = (i * 7 + 3) as u8;
    }
    check_ok("sd_write_blocks", mos::sd_write_blocks(code, sector, &pattern));
    let mut back = [0u8; 2 * SD_BLOCK];
    check_ok("sd_read_blocks back", mos::sd_read_blocks(code, sector, &mut back));
    check("sd_write_blocks wrote the blocks", back == pattern);
    check_ok("sd_write_blocks old data", mos::sd_write_blocks(code, sector, &old));
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    println!("Rust MOS API test on Agon");
    errors_and_commands();
    rtc();
    vectors();
    atomics();
    mos_3_2();
    async_vdp();
    uart();
    i2c();
    sd();
    let fails = unsafe { FAILS };
    println!("{} failures", fails);
    0
}
