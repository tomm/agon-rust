//! The current directory, as in `std::env`.

#[cfg(feature = "alloc")]
use crate::path::MAX_PATH;
use crate::path::with_c_path;
use crate::io::{self, Error, ErrorKind, check};

#[cfg(feature = "alloc")]
use alloc::string::String;

unsafe extern "C" {
    fn agon_ffs_getcwd(buf: *mut u8, _unused: usize, len: usize) -> u8;
    fn agon_ffs_chdir(path: *const u8) -> u8;
}

/// Writes the current directory into `buf` and returns it.
pub fn current_dir_into(buf: &mut [u8]) -> io::Result<&str> {
    if buf.is_empty() {
        return Err(Error::new(ErrorKind::InvalidInput, "empty buffer"));
    }
    check(unsafe { agon_ffs_getcwd(buf.as_mut_ptr(), 0, buf.len()) })?;
    let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    core::str::from_utf8(&buf[..len])
        .map_err(|_| Error::new(ErrorKind::InvalidData, "current directory is not UTF-8"))
}

/// The current directory (absolute, e.g. `/` or `/games`).
#[cfg(feature = "alloc")]
pub fn current_dir() -> io::Result<String> {
    let mut buf = [0u8; MAX_PATH + 1];
    current_dir_into(&mut buf).map(String::from)
}

/// Changes the current directory (FatFs `f_chdir`), which relative paths start from.
pub fn set_current_dir<P: AsRef<str>>(path: P) -> io::Result<()> {
    with_c_path(path.as_ref(), |p| check(unsafe { agon_ffs_chdir(p) }))
}
