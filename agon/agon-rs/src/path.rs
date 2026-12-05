//! Paths as MOS takes them: NUL-terminated strings.

use crate::io::{self, Error, ErrorKind};

/// Longest path, in bytes.
pub const MAX_PATH: usize = 255;

/// Calls `f` with `path` as a NUL-terminated string.
pub(crate) fn with_c_path<T>(path: &str, f: impl FnOnce(*const u8) -> io::Result<T>) -> io::Result<T> {
    let bytes = path.as_bytes();
    if bytes.len() > MAX_PATH {
        return Err(Error::new(ErrorKind::InvalidInput, "path too long"));
    }
    if bytes.contains(&0) {
        return Err(Error::new(ErrorKind::InvalidInput, "path contains a NUL byte"));
    }
    let mut buf = [0u8; MAX_PATH + 1];
    buf[..bytes.len()].copy_from_slice(bytes);
    f(buf.as_ptr())
}
