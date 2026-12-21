//! `agon::net` against the peers of `echo_server.py` on the host, through the ESP8266 that
//! `agon-cli-emulator --uart1-esp8266` emulates on UART1. Every check prints `ok` or
//! `FAIL`.
//!
//! ```text
//! examples/net/echo_server.py &
//! AGON_EMULATOR=agon-cli-emulator AGON_EMULATOR_ARGS=--uart1-esp8266 $CARGO_BIN run -p net --release
//! ```

#![no_std]
#![no_main]

use agon::io::{ErrorKind, Read, Result, Write};
use agon::mos;
use agon::net::{Esp8266, Ipv4Addr};
use agon::println;
use core::time::Duration;

static mut FAILS: u16 = 0;

fn check(name: &str, ok: bool) {
    if ok {
        println!("ok   {}", name);
    } else {
        unsafe { FAILS += 1 };
        println!("FAIL {}", name);
    }
}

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

/// Unwraps, or counts a failure and returns `None`.
fn try_ok<T>(name: &str, result: Result<T>) -> Option<T> {
    match result {
        Ok(v) => Some(v),
        Err(e) => {
            unsafe { FAILS += 1 };
            println!("FAIL {}: {}", name, e);
            None
        }
    }
}

/// Busy for `cs` centiseconds, reading nothing.
fn busy(cs: u32) {
    let start = agon::sysvars().time;
    while agon::sysvars().time.wrapping_sub(start) < cs {}
}

fn pattern(i: usize) -> u8 {
    (i * 7 + i / 251) as u8
}

const ECHO: (Ipv4Addr, u16) = (Ipv4Addr::LOCALHOST, 7777);

/// Sends `len` bytes of the pattern in pieces of `piece`, then reads them back, after
/// `delay` centiseconds of not reading.
fn echo(net: &Esp8266, name: &str, len: usize, piece: usize, delay: u32) {
    let Some(mut s) = try_ok(name, net.tcp_connect(ECHO)) else { return };
    let mut buf = [0u8; 512];
    let mut sent = 0;
    while sent < len {
        let n = piece.min(len - sent).min(buf.len());
        for (j, b) in buf[..n].iter_mut().enumerate() {
            *b = pattern(sent + j);
        }
        if try_ok(name, s.write_all(&buf[..n])).is_none() {
            return;
        }
        sent += n;
    }
    busy(delay);
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut got = 0;
    let mut good = true;
    while got < len {
        let Some(n) = try_ok(name, s.read(&mut buf)) else { return };
        if n == 0 {
            break;
        }
        for (j, &b) in buf[..n].iter().enumerate() {
            good &= b == pattern(got + j);
        }
        got += n;
    }
    println!("     {}: {} of {} bytes back", name, got, len);
    check(name, good && got == len);
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    // The UART1 vector before (put it back at once).
    let original = unsafe {
        let v = mos::set_int_vector(0x1A, core::ptr::null());
        mos::set_int_vector(0x1A, v);
        v
    };

    let Some(net) = try_ok("open", Esp8266::open()) else { return 1 };
    check("open", true);
    check_err("open twice", Esp8266::open(), ErrorKind::ResourceBusy);
    check("joined", try_ok("join", net.join("FabAgonWiFi", "")).is_some());

    if let Some(ip) = try_ok("local_ip", net.local_ip()) {
        println!("     local ip {}", ip);
        check("local_ip", !ip.is_unspecified());
    }
    if let Some(ip) = try_ok("lookup localhost", net.lookup_host("localhost")) {
        check("lookup localhost", ip == Ipv4Addr::LOCALHOST);
    }
    check_err("lookup bad name", net.lookup_host("no-such-host.invalid"), ErrorKind::NotFound);
    check_err("bad host name", net.tcp_connect(("a\"b", 80)), ErrorKind::InvalidInput);
    check_err("connect refused", net.tcp_connect("127.0.0.1:1"), ErrorKind::ConnectionRefused);

    echo(&net, "echo small", 5, 5, 0);
    echo(&net, "echo 3000 in 512s", 3000, 512, 0);
    echo(&net, "echo 6000, read late", 6000, 512, 100);

    // Read timeout and non-blocking reads with nothing to read.
    if let Some(mut s) = try_ok("connect", net.tcp_connect(ECHO)) {
        let mut buf = [0u8; 16];
        let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
        check_err("read timeout", s.read(&mut buf), ErrorKind::TimedOut);
        let _ = s.set_nonblocking(true);
        check_err("read non-blocking", s.read(&mut buf), ErrorKind::WouldBlock);
        let _ = s.set_nonblocking(false);
        let _ = s.write_all(b"hi");
        busy(20);
        let _ = s.set_nonblocking(true);
        let n = s.read(&mut buf);
        check("read non-blocking with data", matches!(n, Ok(2)) && &buf[..2] == b"hi");
    }

    // The peer sends "bye" and closes: the data, then end of file, then broken pipe.
    if let Some(mut s) = try_ok("connect bye", net.tcp_connect(("localhost", 7778))) {
        busy(30); // the data and the close arrive before reading
        let mut buf = [0u8; 16];
        let mut got = 0;
        loop {
            match s.read(&mut buf[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(e) => {
                    println!("FAIL bye read: {}", e);
                    unsafe { FAILS += 1 };
                    break;
                }
            }
        }
        check("closed by peer: data then eof", &buf[..got] == b"bye");
        check("is_closed", s.is_closed());
        check_err("write after close", s.write(b"x"), ErrorKind::BrokenPipe);
    }

    // All five links, then one more.
    {
        let mut streams = [None, None, None, None, None];
        let mut all = true;
        for s in streams.iter_mut() {
            *s = net.tcp_connect(ECHO).ok();
            all &= s.is_some();
        }
        check("five connections", all);
        check_err("sixth connection", net.tcp_connect(ECHO), ErrorKind::AddrNotAvailable);
        // Each link echoes its own data.
        let mut good = true;
        for (i, s) in streams.iter_mut().enumerate() {
            if let Some(s) = s {
                let _ = s.write_all(&[b'0' + i as u8; 3]);
            }
        }
        for (i, s) in streams.iter_mut().enumerate().rev() {
            if let Some(s) = s {
                let mut buf = [0u8; 3];
                good &= s.read_exact(&mut buf).is_ok() && buf == [b'0' + i as u8; 3];
            }
        }
        check("five connections echo", good);
    }

    // UDP: two datagrams keep their boundaries.
    if let Some(mut u) = try_ok("udp", net.udp_connect(ECHO, 0)) {
        let _ = u.set_read_timeout(Some(Duration::from_secs(3)));
        let a = u.send(b"first datagram");
        let b = u.send(b"second");
        check("udp send", a.is_ok() && b.is_ok());
        let mut buf = [0u8; 64];
        let r1 = u.recv_from(&mut buf);
        check("udp recv 1", matches!(r1, Ok((14, _))) && &buf[..14] == b"first datagram");
        if let Ok((_, from)) = r1 {
            println!("     from {:?}", from);
        }
        let r2 = u.recv(&mut buf);
        check("udp recv 2", matches!(r2, Ok(6)) && &buf[..6] == b"second");
        let _ = u.set_nonblocking(true);
        check_err("udp recv non-blocking", u.recv(&mut buf), ErrorKind::WouldBlock);
        let _ = u.set_nonblocking(false);

        // A datagram bigger than the ring arrives while recv is draining it.
        let mut big = [0u8; 1000];
        for (i, b) in big.iter_mut().enumerate() {
            *b = pattern(i);
        }
        let mut back = [0u8; 1000];
        let ok = u.send(&big).is_ok() && matches!(u.recv(&mut back), Ok(1000)) && back == big;
        check("udp 1000 bytes while receiving", ok);

        // Arriving while nothing reads, it overflows the ring (with real firmware's
        // pushed datagrams): the next call may fail, and then the driver recovers.
        let _ = u.send(&big);
        busy(50);
        let r = net.local_ip();
        println!("     after overflow: {:?}", r.map_err(|e| e.kind()));
        check("recovers after overflow", net.local_ip().is_ok());
    }

    drop(net);
    let after = unsafe {
        let v = mos::set_int_vector(0x1A, core::ptr::null());
        mos::set_int_vector(0x1A, v);
        v
    };
    check("vector restored", after == original);

    // What the exit path does for a program that never drops its Esp8266 (crt0 calls
    // agon_uart1_teardown): forget one, tear it down as crt0 would, then open again.
    if let Some(net) = try_ok("open again", Esp8266::open()) {
        core::mem::forget(net);
        unsafe extern "C" {
            fn agon_uart1_teardown();
        }
        unsafe { agon_uart1_teardown() };
        let after = unsafe {
            let v = mos::set_int_vector(0x1A, core::ptr::null());
            mos::set_int_vector(0x1A, v);
            v
        };
        check("exit teardown restores the vector", after == original);
        check("open after exit teardown", Esp8266::open().is_ok());
    }

    let fails = unsafe { FAILS };
    if fails == 0 {
        println!("all net checks passed");
        0
    } else {
        println!("{} FAILED", fails);
        1
    }
}
