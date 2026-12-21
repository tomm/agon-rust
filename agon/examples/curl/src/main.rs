//! A tiny `curl`: fetches an `http://` URL and prints the body of the response, or saves
//! it to a file with `-o`.
//!
//! ```text
//! curl http://example.com/
//! curl -o page.htm http://example.com/
//! ```
//!
//! It uses the ESP8266 Wi-Fi module on UART1, which must already be joined to a network
//! (the module remembers the last one it joined). HTTPS is not supported.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use agon::fs::File;
use agon::io::{self, Read, Write};
use agon::net::Esp8266;
use agon::println;

const USAGE: &str = "usage: curl [-o file] http://host[:port]/path";

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    // The arguments: a URL, and optionally `-o` followed by a file name, in either order.
    let mut url = None;
    let mut output = None;
    let mut args = agon::env::args();
    while let Some(arg) = args.next() {
        if arg == "-o" {
            output = args.next();
            if output.is_none() {
                println!("curl: -o needs a file name\n{}", USAGE);
                return 1;
            }
        } else {
            url = Some(arg);
        }
    }
    let Some(url) = url else {
        println!("{}", USAGE);
        return 1;
    };

    match fetch(url, output) {
        Ok(()) => 0,
        Err(e) => {
            println!("curl: {}", e);
            1
        }
    }
}

/// Fetches `url` and writes the response body to the file `output`, or to the screen.
fn fetch(url: &str, output: Option<&str>) -> io::Result<()> {
    let (host, port, path) = parse_url(url)?;

    // Open the Wi-Fi module and connect to the web server.
    let net = Esp8266::open()?;
    let mut stream = net.tcp_connect((host, port))?;

    // Send the request. HTTP/1.0 keeps the reply simple: no chunked encoding, and the
    // server closes the connection when it has sent everything. Build the request first
    // and send it whole: each write is a round trip to the module.
    let request = format!("GET {} HTTP/1.0\r\nHost: {}\r\nUser-Agent: agon-curl\r\n\r\n", path, host);
    stream.write_all(request.as_bytes())?;

    // Where the body goes: anything that implements Write.
    match output {
        Some(name) => {
            let mut file = File::create(name)?;
            let bytes = copy_body(&mut stream, &mut file)?;
            println!("saved {} bytes to {}", bytes, name);
            Ok(())
        }
        None => copy_body(&mut stream, &mut Screen).map(|_| ()),
    }
}

/// Reads the response until the server closes the connection (`read` returns 0), and
/// writes everything after the headers to `out`. The headers end with an empty line, so
/// the body starts after the first "\r\n\r\n". Returns the length of the body.
fn copy_body(stream: &mut impl Read, out: &mut impl Write) -> io::Result<usize> {
    let mut buf = [0u8; 256];
    let mut matched = 0; // how much of "\r\n\r\n" we have just seen; 4 once in the body
    let mut total = 0;
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Ok(total);
        }
        let mut body = &buf[..n];
        // Still in the headers: look for their end in this piece.
        while matched < 4 && !body.is_empty() {
            let byte = body[0];
            body = &body[1..];
            matched = if byte == b"\r\n\r\n"[matched] {
                matched + 1
            } else if byte == b'\r' {
                1
            } else {
                0
            };
        }
        if matched == 4 {
            out.write_all(body)?;
            total += body.len();
        }
    }
}

/// Splits `http://host[:port][/path]` into its host, port (80 if not given) and path
/// ("/" if not given).
fn parse_url(url: &str) -> io::Result<(&str, u16, &str)> {
    let bad = |message| io::Error::new(io::ErrorKind::InvalidInput, message);

    let rest = url.strip_prefix("http://").ok_or(bad("only http:// URLs are supported"))?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| bad("invalid port"))?),
        None => (authority, 80),
    };
    if host.is_empty() {
        return Err(bad("no host in the URL"));
    }
    Ok((host, port, path))
}

/// The screen, as a Write. The VDP reads control characters as commands, so only
/// printable ASCII, newlines and tabs get through; a newline becomes CR LF.
struct Screen;

impl Write for Screen {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        for &byte in buf {
            match byte {
                b'\n' => agon::write(b"\r\n"),
                b'\r' => {}
                b'\t' => agon::putch(b' '),
                b' '..=b'~' => agon::putch(byte),
                _ => agon::putch(b'?'),
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
