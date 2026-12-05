//! I/O traits and errors, modelled on `std::io`: [`Read`], [`Write`], [`Seek`], [`Error`].
//!
//! The parts of `std::io` that need a heap ([`Read::read_to_end`],
//! [`Read::read_to_string`], `Write for Vec<u8>`) need the `alloc` feature (on by default).

use core::fmt;

#[cfg(feature = "alloc")]
use alloc::{string::String, vec::Vec};

/// The result of an I/O operation.
pub type Result<T> = core::result::Result<T, Error>;

/// The general category of an [`Error`], as in `std::io::ErrorKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The file or directory, or a directory on its path, does not exist.
    NotFound,
    /// Access was denied: e.g. writing to a read-only file, or the directory is full.
    PermissionDenied,
    /// The file or directory already exists.
    AlreadyExists,
    /// A directory was expected.
    NotADirectory,
    /// A file was expected, but it is a directory.
    IsADirectory,
    /// The directory is not empty.
    DirectoryNotEmpty,
    /// The volume is write protected.
    ReadOnlyFilesystem,
    /// The file is in use (locked).
    ResourceBusy,
    /// The disk is full.
    StorageFull,
    /// An argument was invalid, e.g. a malformed or too long path.
    InvalidInput,
    /// Data was not valid, e.g. not UTF-8 when a string was expected.
    InvalidData,
    /// The end of the file was reached before the requested amount of data.
    UnexpectedEof,
    /// A write could not write anything.
    WriteZero,
    /// Not enough memory.
    OutOfMemory,
    /// The operation is not supported (e.g. by this MOS version).
    Unsupported,
    /// Any other error, e.g. a disk error.
    Other,
}

impl ErrorKind {
    fn as_str(self) -> &'static str {
        match self {
            ErrorKind::NotFound => "not found",
            ErrorKind::PermissionDenied => "permission denied",
            ErrorKind::AlreadyExists => "already exists",
            ErrorKind::NotADirectory => "not a directory",
            ErrorKind::IsADirectory => "is a directory",
            ErrorKind::DirectoryNotEmpty => "directory not empty",
            ErrorKind::ReadOnlyFilesystem => "read-only filesystem",
            ErrorKind::ResourceBusy => "resource busy",
            ErrorKind::StorageFull => "no space left on device",
            ErrorKind::InvalidInput => "invalid input",
            ErrorKind::InvalidData => "invalid data",
            ErrorKind::UnexpectedEof => "unexpected end of file",
            ErrorKind::WriteZero => "write zero",
            ErrorKind::OutOfMemory => "out of memory",
            ErrorKind::Unsupported => "unsupported",
            ErrorKind::Other => "other error",
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An I/O error: an [`ErrorKind`], and for errors from MOS its status code (FatFs's
/// `FRESULT`), which [`raw_os_error`](Error::raw_os_error) returns.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    code: Option<u8>,
    message: Option<&'static str>,
}

impl Error {
    /// An error of the given kind with a description.
    pub const fn new(kind: ErrorKind, message: &'static str) -> Error {
        Error { kind, code: None, message: Some(message) }
    }

    /// An error of kind [`ErrorKind::Other`] with a description.
    pub const fn other(message: &'static str) -> Error {
        Error::new(ErrorKind::Other, message)
    }

    /// The error for a MOS status code (FatFs `FRESULT`, or 22/23 from MOS itself).
    pub const fn from_raw_os_error(code: u8) -> Error {
        let kind = match code {
            4 | 5 => ErrorKind::NotFound,           // FR_NO_FILE, FR_NO_PATH
            6 | 9 | 11 | 19 => ErrorKind::InvalidInput, // invalid name/object/drive/parameter
            7 => ErrorKind::PermissionDenied,       // FR_DENIED
            8 => ErrorKind::AlreadyExists,          // FR_EXIST
            10 => ErrorKind::ReadOnlyFilesystem,    // FR_WRITE_PROTECTED
            16 => ErrorKind::ResourceBusy,          // FR_LOCKED
            17 | 22 => ErrorKind::OutOfMemory,      // FR_NOT_ENOUGH_CORE, MOS out of memory
            23 => ErrorKind::Unsupported,           // MOS: not implemented
            _ => ErrorKind::Other,
        };
        Error { kind, code: Some(code), message: None }
    }

    /// The MOS status code (FatFs `FRESULT`), for errors that came from MOS.
    pub fn raw_os_error(&self) -> Option<i32> {
        self.code.map(i32::from)
    }

    /// The category of the error.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    #[cfg(feature = "alloc")]
    pub(crate) const fn with_kind(mut self, kind: ErrorKind) -> Error {
        self.kind = kind;
        self
    }
}

impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Error {
        Error { kind, code: None, message: None }
    }
}

/// MOS's description of a status code.
fn mos_message(code: u8) -> Option<&'static str> {
    Some(match code {
        1 => "error accessing SD card",
        2 => "assertion failed",
        3 => "SD card failure",
        4 => "could not find file",
        5 => "could not find path",
        6 => "invalid path name",
        7 => "access denied or directory full",
        8 => "file or directory already exists",
        9 => "invalid file/directory object",
        10 => "SD card is write protected",
        11 => "logical drive number is invalid",
        12 => "volume has no work area",
        13 => "no valid FAT volume",
        14 => "error occurred during mkfs",
        15 => "volume timeout",
        16 => "volume locked",
        17 => "LFN working buffer could not be allocated",
        18 => "too many open files",
        19 => "invalid parameter",
        20 => "invalid command",
        21 => "invalid executable",
        22 => "out of memory",
        23 => "not implemented",
        24 => "load overlaps system area",
        25 => "bad string",
        26 => "too deep",
        _ => return None,
    })
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = self.message.or_else(|| self.code.and_then(mos_message));
        match (text, self.code) {
            (Some(text), Some(code)) => write!(f, "{} (MOS error {})", text, code),
            (Some(text), None) => f.write_str(text),
            (None, Some(code)) => write!(f, "{} (MOS error {})", self.kind, code),
            (None, None) => write!(f, "{}", self.kind),
        }
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("Error");
        d.field("kind", &self.kind);
        if let Some(code) = self.code {
            d.field("code", &code);
        }
        if let Some(message) = self.message.or_else(|| self.code.and_then(mos_message)) {
            d.field("message", &message);
        }
        d.finish()
    }
}

impl core::error::Error for Error {}

/// Converts a MOS status code into a `Result`.
pub(crate) fn check(code: u8) -> Result<()> {
    if code == 0 { Ok(()) } else { Err(Error::from_raw_os_error(code)) }
}

/// A source of bytes, as `std::io::Read`.
pub trait Read {
    /// Reads up to `buf.len()` bytes into `buf` and returns how many were read; 0 means the
    /// end of the data (or an empty `buf`).
    fn read(&mut self, buf: &mut [u8]) -> Result<usize>;

    /// Reads exactly `buf.len()` bytes, or fails with [`ErrorKind::UnexpectedEof`].
    fn read_exact(&mut self, mut buf: &mut [u8]) -> Result<()> {
        while !buf.is_empty() {
            match self.read(buf)? {
                0 => return Err(Error::new(ErrorKind::UnexpectedEof, "failed to fill whole buffer")),
                n => buf = &mut buf[n..],
            }
        }
        Ok(())
    }

    /// Reads everything to the end and appends it to `buf`; returns the number of bytes read.
    #[cfg(feature = "alloc")]
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
        let start = buf.len();
        let mut chunk = [0u8; 256];
        loop {
            match self.read(&mut chunk)? {
                0 => return Ok(buf.len() - start),
                n => {
                    buf.try_reserve(n).map_err(|_| Error::from(ErrorKind::OutOfMemory))?;
                    buf.extend_from_slice(&chunk[..n]);
                }
            }
        }
    }

    /// Reads everything to the end and appends it to `buf`, which fails with
    /// [`ErrorKind::InvalidData`] (leaving `buf` unchanged) if it is not UTF-8.
    #[cfg(feature = "alloc")]
    fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
        let mut bytes = Vec::new();
        let n = self.read_to_end(&mut bytes)?;
        let s = core::str::from_utf8(&bytes)
            .map_err(|_| Error::new(ErrorKind::InvalidData, "stream did not contain valid UTF-8"))?;
        buf.try_reserve(s.len()).map_err(|_| Error::from(ErrorKind::OutOfMemory))?;
        buf.push_str(s);
        Ok(n)
    }

    /// Borrows this reader (for passing `&mut` to functions taking a reader by value).
    fn by_ref(&mut self) -> &mut Self
    where
        Self: Sized,
    {
        self
    }
}

/// A destination for bytes, as `std::io::Write`.
pub trait Write {
    /// Writes up to `buf.len()` bytes and returns how many were written.
    fn write(&mut self, buf: &[u8]) -> Result<usize>;

    /// Writes any buffered data to its destination.
    fn flush(&mut self) -> Result<()>;

    /// Writes all of `buf`, or fails ([`ErrorKind::WriteZero`] if nothing more can be
    /// written).
    fn write_all(&mut self, mut buf: &[u8]) -> Result<()> {
        while !buf.is_empty() {
            match self.write(buf)? {
                0 => return Err(Error::new(ErrorKind::WriteZero, "failed to write whole buffer")),
                n => buf = &buf[n..],
            }
        }
        Ok(())
    }

    /// Writes formatted text, for `write!`/`writeln!`.
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<()> {
        struct Adapter<'a, W: ?Sized> {
            inner: &'a mut W,
            error: Result<()>,
        }
        impl<W: Write + ?Sized> fmt::Write for Adapter<'_, W> {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                self.inner.write_all(s.as_bytes()).map_err(|e| {
                    self.error = Err(e);
                    fmt::Error
                })
            }
        }
        let mut adapter = Adapter { inner: self, error: Ok(()) };
        match fmt::write(&mut adapter, args) {
            Ok(()) => Ok(()),
            Err(_) => adapter.error.and(Err(Error::other("formatter error"))),
        }
    }

    /// Borrows this writer (for passing `&mut` to functions taking a writer by value).
    fn by_ref(&mut self) -> &mut Self
    where
        Self: Sized,
    {
        self
    }
}

/// Where to seek to, as `std::io::SeekFrom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeekFrom {
    /// This many bytes from the start.
    Start(u64),
    /// The size plus this many bytes.
    End(i64),
    /// The current position plus this many bytes.
    Current(i64),
}

/// A stream with a position that can be moved, as `std::io::Seek`.
pub trait Seek {
    /// Moves the position and returns the new position from the start.
    fn seek(&mut self, pos: SeekFrom) -> Result<u64>;

    /// Moves to the start.
    fn rewind(&mut self) -> Result<()> {
        self.seek(SeekFrom::Start(0)).map(|_| ())
    }

    /// The current position from the start.
    fn stream_position(&mut self) -> Result<u64> {
        self.seek(SeekFrom::Current(0))
    }
}

impl<R: Read + ?Sized> Read for &mut R {
    #[inline]
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        (**self).read(buf)
    }
}

impl<W: Write + ?Sized> Write for &mut W {
    #[inline]
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        (**self).write(buf)
    }
    #[inline]
    fn flush(&mut self) -> Result<()> {
        (**self).flush()
    }
}

impl<S: Seek + ?Sized> Seek for &mut S {
    #[inline]
    fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
        (**self).seek(pos)
    }
}

impl Read for &[u8] {
    #[inline]
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = buf.len().min(self.len());
        buf[..n].copy_from_slice(&self[..n]);
        *self = &self[n..];
        Ok(n)
    }
}

impl Write for &mut [u8] {
    #[inline]
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        let n = buf.len().min(self.len());
        let (head, tail) = core::mem::take(self).split_at_mut(n);
        head.copy_from_slice(&buf[..n]);
        *self = tail;
        Ok(n)
    }
    #[inline]
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

#[cfg(feature = "alloc")]
impl Write for Vec<u8> {
    #[inline]
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        self.try_reserve(buf.len()).map_err(|_| Error::from(ErrorKind::OutOfMemory))?;
        self.extend_from_slice(buf);
        Ok(buf.len())
    }
    #[inline]
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

/// The VDP text console, unbuffered (`\n` is written as `\r\n`, as by `println!`).
impl Write for crate::Console {
    #[inline]
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        let mut rest = buf;
        while let Some(i) = rest.iter().position(|&b| b == b'\n') {
            crate::write(&rest[..i]);
            crate::write(b"\r\n");
            rest = &rest[i + 1..];
        }
        crate::write(rest);
        Ok(buf.len())
    }
    #[inline]
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
