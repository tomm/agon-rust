//! A tiny `curl`: fetches an `http://`, `https://` or `ftp://` URL and prints what it
//! gets, or saves it to a file with `-o`. `-v` first prints the module's firmware version
//! (`AT+GMR`).
//!
//! ```text
//! curl http://example.com/
//! curl -o page.htm https://example.com/
//! curl -o readme.txt ftp://ftp.example.com/pub/README
//! curl ftp://user:password@ftp.example.com/pub/
//! ```
//!
//! It uses the ESP8266 Wi-Fi module on UART1, which must already be joined to a network
//! (the module remembers the last one it joined). For HTTPS the module does TLS itself,
//! without checking the server's certificate; that needs ESP-AT 2.x or ESP_ATMod
//! firmware (see `agon::net::Esp8266::tls_connect`).
//!
//! FTP logs in as `anonymous` unless the URL gives a user name and password, and uses
//! passive mode: the data comes over a second connection that curl opens to the server.
//! A path ending in `/` (or none) lists that directory; any other path downloads a file.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use agon::fs::File;
use agon::io::{self, Read, Write};
use agon::net::{Esp8266, TcpStream};
use agon::println;
use core::fmt;
use core::time::Duration;

const USAGE: &str = "usage: curl [-v] [-o file] http[s]://host[:port]/path | ftp://[user:password@]host[:port]/path";

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    // The arguments: a URL, and optionally `-v` and `-o` followed by a file name, in any
    // order.
    let mut url = None;
    let mut output = None;
    let mut verbose = false;
    let mut args = agon::env::args();
    while let Some(arg) = args.next() {
        if arg == "-v" {
            verbose = true;
        } else if arg == "-o" {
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

    match fetch(url, output, verbose) {
        Ok(()) => 0,
        Err(e) => {
            println!("curl: {}", e);
            1
        }
    }
}

/// Fetches `url` and writes what it gets to the file `output`, or to the screen.
fn fetch(url: &str, output: Option<&str>, verbose: bool) -> io::Result<()> {
    let url = parse_url(url)?;

    let net = Esp8266::open()?;
    if verbose {
        net.command("+GMR", Duration::from_secs(2), &mut |line| {
            let _ = Screen.write_all(line);
            println!();
        })?;
    }
    match url.scheme {
        Scheme::Http | Scheme::Https => http_get(&net, &url, output),
        Scheme::Ftp => ftp_get(&net, &url, output),
    }
}

/// Fetches an `http://` or `https://` URL.
fn http_get(net: &Esp8266, url: &Url, output: Option<&str>) -> io::Result<()> {
    let mut stream = if url.scheme == Scheme::Https {
        net.tls_connect((url.host, url.port))?
    } else {
        net.tcp_connect((url.host, url.port))?
    };

    // Send the request. HTTP/1.0 keeps the reply simple: no chunked encoding, and the
    // server closes the connection when it has sent everything. Build the request first
    // and send it whole: each write is a round trip to the module.
    let request = format!(
        "GET {} HTTP/1.0\r\nHost: {}\r\nUser-Agent: agon-curl\r\n\r\n",
        url.path, url.host
    );
    stream.write_all(request.as_bytes())?;
    deliver(output, |out| copy_body(&mut stream, out))
}

/// Fetches an `ftp://` URL: a file (`RETR`), or a directory listing (`LIST`) if the path
/// ends with `/`.
///
/// FTP talks over two connections. Commands and the server's replies go over the
/// *control* connection, as lines; a reply starts with a three digit code (2xx: done,
/// 1xx: started, 3xx: send more, 4xx and 5xx: failed). The file itself comes over a
/// *data* connection: after `PASV` the server says which port to connect to, and closes
/// that connection at the end of the file.
fn ftp_get(net: &Esp8266, url: &Url, output: Option<&str>) -> io::Result<()> {
    let mut ftp = Ftp::new(net.tcp_connect((url.host, url.port))?);
    let code = ftp.reply()?;
    ftp.check(code == 220)?; // the greeting

    // Log in. 331: the server wants a password; 230: logged in.
    let (user, password) = url.login.unwrap_or(("anonymous", "agon-curl@"));
    let mut code = ftp.command(format_args!("USER {}", user))?;
    if code == 331 {
        code = ftp.command(format_args!("PASS {}", password))?;
    }
    ftp.check(code == 230)?;

    // Binary mode, so files arrive unchanged.
    let code = ftp.command(format_args!("TYPE I"))?;
    ftp.check(code == 200)?;

    // URL paths are relative to the directory the server logs us in to.
    let path = url.path.strip_prefix('/').unwrap_or(url.path);
    let listing = path.is_empty() || path.ends_with('/');
    if listing && !path.is_empty() {
        let code = ftp.command(format_args!("CWD {}", path.trim_end_matches('/')))?;
        ftp.check(code == 250)?;
    }

    // Passive mode: the server listens for the data connection, on the port it gives as
    // "227 Entering Passive Mode (h1,h2,h3,h4,p1,p2)", p1 * 256 + p2. Connect to the
    // host we already reach rather than the address in the reply, which is often wrong
    // behind NAT (curl does the same).
    let code = ftp.command(format_args!("PASV"))?;
    ftp.check(code == 227)?;
    let port = ftp.pasv_port().ok_or(io::Error::new(io::ErrorKind::InvalidData, "bad PASV reply"))?;
    let mut data = net.tcp_connect((url.host, port))?;

    let code = if listing {
        ftp.command(format_args!("LIST"))?
    } else {
        ftp.command(format_args!("RETR {}", path))?
    };
    ftp.check(code == 150 || code == 125)?; // the transfer has started

    deliver(output, |out| copy_all(&mut data, out))?;
    drop(data);

    let code = ftp.reply()?;
    ftp.check(code == 226 || code == 250)?; // the transfer is complete
    let _ = ftp.command(format_args!("QUIT"));
    Ok(())
}

/// An FTP control connection.
struct Ftp<'n> {
    stream: TcpStream<'n>,
    /// Received but not yet read.
    buf: [u8; 256],
    start: usize,
    end: usize,
    /// The last line of the last reply (longer lines are cut short).
    line: [u8; 128],
    line_len: usize,
}

impl<'n> Ftp<'n> {
    fn new(stream: TcpStream<'n>) -> Ftp<'n> {
        Ftp { stream, buf: [0; 256], start: 0, end: 0, line: [0; 128], line_len: 0 }
    }

    /// Sends a command and returns the code of the server's reply.
    fn command(&mut self, command: fmt::Arguments<'_>) -> io::Result<u16> {
        // One write: each is a round trip to the module.
        self.stream.write_all(format!("{}\r\n", command).as_bytes())?;
        self.reply()
    }

    /// Reads a reply and returns its code. A reply of several lines starts with
    /// "123-" and ends with a line that starts "123 ".
    fn reply(&mut self) -> io::Result<u16> {
        self.read_line()?;
        let code = self.code().ok_or(io::Error::new(io::ErrorKind::InvalidData, "bad FTP reply"))?;
        if self.line.get(3) == Some(&b'-') {
            loop {
                self.read_line()?;
                if self.code() == Some(code) && self.line.get(3) == Some(&b' ') {
                    break;
                }
            }
        }
        Ok(code)
    }

    /// The code at the start of the last line, if it has one.
    fn code(&self) -> Option<u16> {
        let digits = self.line[..self.line_len].get(..3)?;
        if !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some(digits.iter().fold(0, |n, &d| n * 10 + (d - b'0') as u16))
    }

    /// Reads a line, without its CR LF, into `line`.
    fn read_line(&mut self) -> io::Result<()> {
        self.line_len = 0;
        loop {
            if self.start == self.end {
                self.start = 0;
                self.end = self.stream.read(&mut self.buf)?;
                if self.end == 0 {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the FTP server closed the connection"));
                }
            }
            let byte = self.buf[self.start];
            self.start += 1;
            match byte {
                b'\n' => return Ok(()),
                b'\r' => {}
                _ if self.line_len < self.line.len() => {
                    self.line[self.line_len] = byte;
                    self.line_len += 1;
                }
                _ => {}
            }
        }
    }

    /// Fails, showing the server's reply, unless `ok`.
    fn check(&self, ok: bool) -> io::Result<()> {
        if ok {
            return Ok(());
        }
        let _ = Screen.write_all(b"curl: the FTP server said: ");
        let _ = Screen.write_all(&self.line[..self.line_len]);
        println!();
        Err(io::Error::new(io::ErrorKind::Other, "FTP request failed"))
    }

    /// The port in a "227 ... (h1,h2,h3,h4,p1,p2)" reply: the 5th and 6th numbers after
    /// the code.
    fn pasv_port(&self) -> Option<u16> {
        let text = &self.line[3..self.line_len];
        let mut numbers = text.split(|c| !c.is_ascii_digit()).filter(|n| !n.is_empty());
        let mut next = || {
            let n = numbers.next()?;
            if n.len() > 3 {
                return None;
            }
            let n = n.iter().fold(0u16, |n, &d| n * 10 + (d - b'0') as u16);
            (n <= 255).then_some(n)
        };
        for _ in 0..4 {
            next()?;
        }
        let (hi, lo) = (next()?, next()?);
        Some(hi * 256 + lo)
    }
}

/// Writes what `copy` produces to the file `output`, or to the screen. The file is
/// created only now, once the server has started sending, so that a failed request
/// leaves no empty file.
fn deliver(output: Option<&str>, copy: impl FnOnce(&mut dyn Write) -> io::Result<usize>) -> io::Result<()> {
    match output {
        Some(name) => {
            let mut file = File::create(name)?;
            let bytes = copy(&mut file)?;
            println!("saved {} bytes to {}", bytes, name);
        }
        None => {
            copy(&mut Screen)?;
        }
    }
    Ok(())
}

/// Copies everything from `stream` to `out` until the other end closes the connection.
/// Returns the number of bytes.
fn copy_all(stream: &mut impl Read, out: &mut dyn Write) -> io::Result<usize> {
    let mut buf = [0u8; 256];
    let mut total = 0;
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Ok(total);
        }
        out.write_all(&buf[..n])?;
        total += n;
    }
}

/// Reads the response until the server closes the connection (`read` returns 0), and
/// writes everything after the headers to `out`. The headers end with an empty line, so
/// the body starts after the first "\r\n\r\n". Returns the length of the body.
fn copy_body(stream: &mut impl Read, out: &mut dyn Write) -> io::Result<usize> {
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scheme {
    Http,
    Https,
    Ftp,
}

/// The parts of a URL.
struct Url<'a> {
    scheme: Scheme,
    /// User name and password (`ftp://user:password@host/`).
    login: Option<(&'a str, &'a str)>,
    host: &'a str,
    port: u16,
    /// Starts with "/".
    path: &'a str,
}

/// Splits `scheme://[user:password@]host[:port][/path]`. The port defaults to the
/// scheme's (80, 443 or 21) and the path to "/".
fn parse_url(url: &str) -> io::Result<Url<'_>> {
    let bad = |message| io::Error::new(io::ErrorKind::InvalidInput, message);

    let (scheme, rest) = url.split_once("://").ok_or(bad("no scheme in the URL (http://...)"))?;
    let (scheme, default_port) = match scheme {
        "http" => (Scheme::Http, 80),
        "https" => (Scheme::Https, 443),
        "ftp" => (Scheme::Ftp, 21),
        _ => return Err(bad("only http://, https:// and ftp:// URLs are supported")),
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (login, host_port) = match authority.rsplit_once('@') {
        Some((login, host_port)) => {
            let login = login.split_once(':').ok_or(bad("give user:password before the @"))?;
            (Some(login), host_port)
        }
        None => (None, authority),
    };
    let (host, port) = match host_port.split_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| bad("invalid port"))?),
        None => (host_port, default_port),
    };
    if host.is_empty() {
        return Err(bad("no host in the URL"));
    }
    Ok(Url { scheme, login, host, port, path })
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
