//! Files and directories on the SD card, modelled on `std::fs`, through MOS's FatFs API
//! (the `ffs_*` calls; MOS 3.0 or later).
//!
//! Paths are `&str`s (anything `AsRef<str>`) of at most 255 bytes, `/`-separated, absolute
//! or relative to the current directory ([`crate::env::current_dir`]). They are passed to
//! FatFs as they are: MOS path prefixes and system variables are not expanded.
//!
//! Differences from `std::fs`:
//! * Opening with [`OpenOptions::append`] moves to the end once, when the file is opened;
//!   seeking elsewhere then writes there.
//! * [`rename`] replaces an existing file at the destination by removing it first, so the
//!   replacement is not atomic.
//! * There are no permissions to set and no symbolic links; [`Metadata::modified`] gives
//!   FAT's local date and time ([`DateTime`]).
//! * At most [`MAX_OPEN_FILES`] files and [`MAX_OPEN_DIRS`] [`ReadDir`]s are open at once
//!   (more fail with MOS error 18, "too many open files"): MOS needs its FatFs objects to
//!   stay where they were opened, so they live in fixed slots.
//! * Files are closed when dropped; errors from closing are ignored, as in std. Use
//!   [`File::sync_all`] to see them.

use core::fmt;
use core::ptr::addr_of_mut;

use crate::io::{self, Error, ErrorKind, Read, Seek, SeekFrom, Write, check};

#[cfg(feature = "alloc")]
use alloc::{rc::Rc, string::String, vec::Vec};

// FatFs objects as MOS 3 lays them out (FF_FS_TINY = 1, so FIL has no sector buffer):
// FIL is 36 bytes and DIR 45; a few spare bytes in case a MOS version adds fields.
const FIL_SIZE: usize = 48;
const DIR_SIZE: usize = 56;

#[repr(C)]
struct Fil([u8; FIL_SIZE]);

#[repr(C)]
struct Dir([u8; DIR_SIZE]);

/// How many [`File`]s can be open at once.
pub const MAX_OPEN_FILES: usize = 8;
/// How many [`ReadDir`]s can be open at once.
pub const MAX_OPEN_DIRS: usize = 4;

// An open FIL/DIR must not move: the emulator's host filesystem (and possibly MOS) knows
// open files by their address. So they live here, not in the File/ReadDir.
static mut FILS: [Fil; MAX_OPEN_FILES] = [const { Fil([0; FIL_SIZE]) }; MAX_OPEN_FILES];
static mut FILS_USED: u8 = 0;
static mut DIRS: [Dir; MAX_OPEN_DIRS] = [const { Dir([0; DIR_SIZE]) }; MAX_OPEN_DIRS];
static mut DIRS_USED: u8 = 0;

const FR_TOO_MANY_OPEN_FILES: u8 = 18;

/// Claims a free slot in the `n`-slot bitmap `used`.
unsafe fn take_slot(used: *mut u8, n: usize) -> io::Result<u8> {
    for i in 0..n as u8 {
        if unsafe { *used } & (1 << i) == 0 {
            unsafe { *used |= 1 << i };
            return Ok(i);
        }
    }
    Err(Error::from_raw_os_error(FR_TOO_MANY_OPEN_FILES))
}

unsafe fn free_slot(used: *mut u8, i: u8) {
    unsafe { *used &= !(1 << i) };
}

fn fil_ptr(slot: u8) -> *mut Fil {
    unsafe { addr_of_mut!(FILS[slot as usize]) }
}

fn dir_ptr(slot: u8) -> *mut Dir {
    unsafe { addr_of_mut!(DIRS[slot as usize]) }
}

/// FatFs's FILINFO with long file names (FF_USE_LFN, FF_LFN_BUF = 255, FF_SFN_BUF = 12).
#[repr(C)]
#[derive(Clone)]
struct FilInfo {
    fsize: u32,
    fdate: u16,
    ftime: u16,
    fattrib: u8,
    altname: [u8; 13],
    fname: [u8; 256],
}
const _: () = assert!(core::mem::size_of::<FilInfo>() == 278);

impl FilInfo {
    const fn new() -> FilInfo {
        FilInfo { fsize: 0, fdate: 0, ftime: 0, fattrib: 0, altname: [0; 13], fname: [0; 256] }
    }
}

// MOS FatFs calls (asm/mos.s); each returns the FatFs status (FRESULT).
unsafe extern "C" {
    fn agon_ffs_fopen(fil: *mut Fil, path: *const u8, mode: u8) -> u8;
    fn agon_ffs_fclose(fil: *mut Fil) -> u8;
    fn agon_ffs_fread(fil: *mut Fil, buf: *mut u8, len: usize, done: *mut usize) -> u8;
    fn agon_ffs_fwrite(fil: *mut Fil, buf: *const u8, len: usize, done: *mut usize) -> u8;
    fn agon_ffs_ftruncate(fil: *mut Fil) -> u8;
    fn agon_ffs_fsync(fil: *mut Fil) -> u8;
    fn agon_ffs_ftell(fil: *mut Fil, pos: *mut u32) -> u8;
    fn agon_ffs_fsize(fil: *mut Fil, size: *mut u32) -> u8;
    fn agon_ffs_flseek_p(fil: *mut Fil, offset: *mut u32) -> u8;
    fn agon_ffs_dopen(dir: *mut Dir, path: *const u8) -> u8;
    fn agon_ffs_dclose(dir: *mut Dir) -> u8;
    fn agon_ffs_dread(dir: *mut Dir, info: *mut FilInfo) -> u8;
    fn agon_ffs_stat(info: *mut FilInfo, path: *const u8) -> u8;
    fn agon_ffs_unlink(path: *const u8) -> u8;
    fn agon_ffs_rename(from: *const u8, to: *const u8) -> u8;
    fn agon_ffs_mkdir(path: *const u8) -> u8;
}

const FA_READ: u8 = 0x01;
const FA_WRITE: u8 = 0x02;
const FA_CREATE_NEW: u8 = 0x04;
const FA_CREATE_ALWAYS: u8 = 0x08;
const FA_OPEN_ALWAYS: u8 = 0x10;

const FR_INVALID_NAME: u8 = 6;
const FR_DENIED: u8 = 7;
const FR_EXIST: u8 = 8;

/// FAT attribute bits, as [`Metadata::attributes`] returns them.
pub mod attributes {
    /// Read only.
    pub const READ_ONLY: u8 = 0x01;
    /// Hidden.
    pub const HIDDEN: u8 = 0x02;
    /// System.
    pub const SYSTEM: u8 = 0x04;
    /// A directory.
    pub const DIRECTORY: u8 = 0x10;
    /// Archive (modified since last backup).
    pub const ARCHIVE: u8 = 0x20;
}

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

/// An open file. Closed when dropped.
///
/// Implements [`Read`], [`Write`] and [`Seek`], as does `&File`.
pub struct File {
    slot: u8,
}

impl File {
    /// Opens a file for reading.
    pub fn open<P: AsRef<str>>(path: P) -> io::Result<File> {
        OpenOptions::new().read(true).open(path)
    }

    /// Opens a file for writing, creating it or truncating it.
    pub fn create<P: AsRef<str>>(path: P) -> io::Result<File> {
        OpenOptions::new().write(true).create(true).truncate(true).open(path)
    }

    /// Creates a new file for reading and writing; fails if it exists.
    pub fn create_new<P: AsRef<str>>(path: P) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).create_new(true).open(path)
    }

    /// The options to open a file with, all off.
    pub fn options() -> OpenOptions {
        OpenOptions::new()
    }

    fn fil(&self) -> *mut Fil {
        fil_ptr(self.slot)
    }

    fn tell(&self) -> io::Result<u32> {
        let mut pos = 0u32;
        check(unsafe { agon_ffs_ftell(self.fil(), &mut pos) })?;
        Ok(pos)
    }

    fn size(&self) -> io::Result<u32> {
        let mut size = 0u32;
        check(unsafe { agon_ffs_fsize(self.fil(), &mut size) })?;
        Ok(size)
    }

    fn lseek(&self, pos: u32) -> io::Result<()> {
        let mut pos = pos;
        check(unsafe { agon_ffs_flseek_p(self.fil(), &mut pos) })
    }

    /// The file's metadata: only its size (FatFs keeps the attributes and modification
    /// time in the directory entry; use [`metadata`] with the path for them).
    pub fn metadata(&self) -> io::Result<Metadata> {
        Ok(Metadata { len: self.size()?, attrib: 0, date: 0, time: 0 })
    }

    /// Truncates or extends the file to `size` bytes (extended bytes are unspecified, as
    /// FatFs leaves them). The position stays where it was, or moves to the new end if it
    /// was beyond it.
    pub fn set_len(&self, size: u64) -> io::Result<()> {
        let size = u32::try_from(size).map_err(|_| Error::new(ErrorKind::InvalidInput, "size too large"))?;
        let pos = self.tell()?;
        let len = self.size()?;
        if size < len {
            self.lseek(size)?;
            check(unsafe { agon_ffs_ftruncate(self.fil()) })?;
        } else if size > len {
            // Seeking past the end extends a file open for writing.
            self.lseek(size)?;
            if self.size()? != size {
                self.lseek(pos.min(len))?;
                return Err(Error::from_raw_os_error(FR_DENIED));
            }
        }
        self.lseek(pos.min(size))
    }

    /// Writes cached data and the directory entry to the card.
    pub fn sync_all(&self) -> io::Result<()> {
        check(unsafe { agon_ffs_fsync(self.fil()) })
    }

    /// As [`sync_all`](File::sync_all).
    pub fn sync_data(&self) -> io::Result<()> {
        self.sync_all()
    }
}

impl Drop for File {
    fn drop(&mut self) {
        unsafe {
            agon_ffs_fclose(self.fil());
            free_slot(addr_of_mut!(FILS_USED), self.slot);
        }
    }
}

impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("File").finish_non_exhaustive()
    }
}

impl Read for &File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut done = 0usize;
        check(unsafe { agon_ffs_fread(self.fil(), buf.as_mut_ptr(), buf.len(), &mut done) })?;
        Ok(done)
    }
}

impl Write for &File {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut done = 0usize;
        check(unsafe { agon_ffs_fwrite(self.fil(), buf.as_ptr(), buf.len(), &mut done) })?;
        if done == 0 {
            return Err(Error::from(ErrorKind::StorageFull));
        }
        Ok(done)
    }

    /// Nothing to do: as in std, use [`File::sync_all`] to write cached data to the card.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for &File {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let target = match pos {
            SeekFrom::Start(n) => i64::try_from(n).unwrap_or(i64::MAX),
            SeekFrom::End(off) => i64::from(self.size()?).saturating_add(off),
            SeekFrom::Current(off) => i64::from(self.tell()?).saturating_add(off),
        };
        let target = u32::try_from(target)
            .map_err(|_| Error::new(ErrorKind::InvalidInput, "invalid seek position"))?;
        self.lseek(target)?;
        Ok(u64::from(self.tell()?))
    }
}

impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&*self).read(buf)
    }
}

impl Write for File {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self).write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for File {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        (&*self).seek(pos)
    }
}

/// How to open a file, as `std::fs::OpenOptions`.
#[derive(Clone, Copy, Debug, Default)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    append: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
}

impl OpenOptions {
    /// All options off.
    pub fn new() -> OpenOptions {
        OpenOptions::default()
    }
    /// Open for reading.
    pub fn read(&mut self, read: bool) -> &mut OpenOptions {
        self.read = read;
        self
    }
    /// Open for writing.
    pub fn write(&mut self, write: bool) -> &mut OpenOptions {
        self.write = write;
        self
    }
    /// Open for writing at the end (moves to the end when the file is opened).
    pub fn append(&mut self, append: bool) -> &mut OpenOptions {
        self.append = append;
        self
    }
    /// Truncate an existing file to 0 bytes (needs write access).
    pub fn truncate(&mut self, truncate: bool) -> &mut OpenOptions {
        self.truncate = truncate;
        self
    }
    /// Create the file if it does not exist (needs write access).
    pub fn create(&mut self, create: bool) -> &mut OpenOptions {
        self.create = create;
        self
    }
    /// Create the file, failing if it exists (needs write access; overrides `create` and
    /// `truncate`).
    pub fn create_new(&mut self, create_new: bool) -> &mut OpenOptions {
        self.create_new = create_new;
        self
    }

    /// Opens `path` with these options.
    pub fn open<P: AsRef<str>>(&self, path: P) -> io::Result<File> {
        let write = self.write || self.append;
        if !self.read && !write {
            return Err(Error::new(ErrorKind::InvalidInput, "neither read nor write access"));
        }
        if (self.truncate || self.create || self.create_new) && !write {
            return Err(Error::new(ErrorKind::InvalidInput, "creating or truncating needs write access"));
        }
        if self.truncate && self.append && !self.create_new {
            return Err(Error::new(ErrorKind::InvalidInput, "both truncate and append"));
        }
        let mut mode = 0;
        if self.read {
            mode |= FA_READ;
        }
        if write {
            mode |= FA_WRITE;
        }
        mode |= if self.create_new {
            FA_CREATE_NEW
        } else if self.create && self.truncate {
            FA_CREATE_ALWAYS
        } else if self.create {
            FA_OPEN_ALWAYS
        } else {
            0 // FA_OPEN_EXISTING
        };
        let slot = unsafe { take_slot(addr_of_mut!(FILS_USED), MAX_OPEN_FILES)? };
        let fil = fil_ptr(slot);
        unsafe { fil.write(Fil([0; FIL_SIZE])) };
        if let Err(e) = with_c_path(path.as_ref(), |p| check(unsafe { agon_ffs_fopen(fil, p, mode) })) {
            unsafe { free_slot(addr_of_mut!(FILS_USED), slot) };
            return Err(e);
        }
        // Closes the file (and frees the slot) on the errors below.
        let file = File { slot };
        if self.truncate && !self.create && !self.create_new {
            check(unsafe { agon_ffs_ftruncate(file.fil()) })?;
        }
        if self.append {
            (&file).seek(SeekFrom::End(0))?;
        }
        Ok(file)
    }
}

/// A file's or directory's metadata.
#[derive(Clone, Copy, Debug)]
pub struct Metadata {
    len: u32,
    attrib: u8,
    date: u16,
    time: u16,
}

impl Metadata {
    fn from_info(info: &FilInfo) -> Metadata {
        Metadata { len: info.fsize, attrib: info.fattrib, date: info.fdate, time: info.ftime }
    }

    const fn directory() -> Metadata {
        Metadata { len: 0, attrib: attributes::DIRECTORY, date: 0, time: 0 }
    }

    /// Size in bytes (0 for directories).
    pub fn len(&self) -> u64 {
        u64::from(self.len)
    }
    /// Whether this is a directory.
    pub fn is_dir(&self) -> bool {
        self.attrib & attributes::DIRECTORY != 0
    }
    /// Whether this is a file.
    pub fn is_file(&self) -> bool {
        !self.is_dir()
    }
    /// Always false: FAT has no symbolic links.
    pub fn is_symlink(&self) -> bool {
        false
    }
    /// File or directory.
    pub fn file_type(&self) -> FileType {
        FileType { dir: self.is_dir() }
    }
    /// The read-only attribute.
    pub fn permissions(&self) -> Permissions {
        Permissions { readonly: self.attrib & attributes::READ_ONLY != 0 }
    }
    /// The FAT attribute bits (see [`attributes`]).
    pub fn attributes(&self) -> u8 {
        self.attrib
    }
    /// When the file was last modified (local time, 2-second resolution), or
    /// [`ErrorKind::Unsupported`] if that is not known (the root directory, or metadata from
    /// [`File::metadata`]).
    pub fn modified(&self) -> io::Result<DateTime> {
        DateTime::from_fat(self.date, self.time)
            .ok_or(Error::new(ErrorKind::Unsupported, "modification time not available"))
    }
}

/// Whether an entry is a file or a directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileType {
    dir: bool,
}

impl FileType {
    /// A directory.
    pub fn is_dir(&self) -> bool {
        self.dir
    }
    /// A file.
    pub fn is_file(&self) -> bool {
        !self.dir
    }
    /// Always false: FAT has no symbolic links.
    pub fn is_symlink(&self) -> bool {
        false
    }
}

/// File permissions: FAT has only a read-only attribute (which MOS cannot change).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Permissions {
    readonly: bool,
}

impl Permissions {
    /// The read-only attribute.
    pub fn readonly(&self) -> bool {
        self.readonly
    }
}

/// A FAT timestamp: local date and time, seconds rounded down to even.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    /// 1980 to 2107.
    pub year: u16,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// 0 to 58.
    pub second: u8,
}

impl DateTime {
    fn from_fat(date: u16, time: u16) -> Option<DateTime> {
        let month = ((date >> 5) & 15) as u8;
        let day = (date & 31) as u8;
        if month == 0 || day == 0 {
            return None;
        }
        Some(DateTime {
            year: 1980 + (date >> 9),
            month,
            day,
            hour: (time >> 11) as u8,
            minute: ((time >> 5) & 63) as u8,
            second: ((time & 31) * 2) as u8,
        })
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// Metadata for a path. Works for directories too, including `/`, `.` and `..`
/// (which FatFs's `stat` does not accept; their metadata has no time).
pub fn metadata<P: AsRef<str>>(path: P) -> io::Result<Metadata> {
    let path = path.as_ref();
    let mut info = FilInfo::new();
    match with_c_path(path, |p| check(unsafe { agon_ffs_stat(&mut info, p) })) {
        Ok(()) => Ok(Metadata::from_info(&info)),
        Err(e) if e.raw_os_error() == Some(FR_INVALID_NAME.into()) => {
            // The root and dot entries: a directory if it opens as one.
            let mut dir = Dir([0; DIR_SIZE]);
            with_c_path(path, |p| check(unsafe { agon_ffs_dopen(&mut dir, p) })).map_err(|_| e)?;
            unsafe { agon_ffs_dclose(&mut dir) };
            Ok(Metadata::directory())
        }
        Err(e) => Err(e),
    }
}

/// Whether `path` exists (errors other than "not found" are returned).
pub fn exists<P: AsRef<str>>(path: P) -> io::Result<bool> {
    match metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Iterates over a directory's entries (not including `.` and `..`). Each item is an
/// `io::Result<DirEntry>`.
pub struct ReadDir {
    slot: u8,
    done: bool,
    #[cfg(feature = "alloc")]
    path: Rc<str>,
}

/// Opens a directory to iterate over its entries.
pub fn read_dir<P: AsRef<str>>(path: P) -> io::Result<ReadDir> {
    let path = path.as_ref();
    let slot = unsafe { take_slot(addr_of_mut!(DIRS_USED), MAX_OPEN_DIRS)? };
    let dir = dir_ptr(slot);
    unsafe { dir.write(Dir([0; DIR_SIZE])) };
    if let Err(e) = with_c_path(path, |p| check(unsafe { agon_ffs_dopen(dir, p) })) {
        unsafe { free_slot(addr_of_mut!(DIRS_USED), slot) };
        return Err(e);
    }
    Ok(ReadDir {
        slot,
        done: false,
        #[cfg(feature = "alloc")]
        path: Rc::from(path),
    })
}

impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;

    fn next(&mut self) -> Option<io::Result<DirEntry>> {
        if self.done {
            return None;
        }
        let mut info = FilInfo::new();
        if let Err(e) = check(unsafe { agon_ffs_dread(dir_ptr(self.slot), &mut info) }) {
            self.done = true;
            return Some(Err(e));
        }
        if info.fname[0] == 0 {
            self.done = true;
            return None;
        }
        Some(Ok(DirEntry {
            info,
            #[cfg(feature = "alloc")]
            dir: self.path.clone(),
        }))
    }
}

impl Drop for ReadDir {
    fn drop(&mut self) {
        unsafe {
            agon_ffs_dclose(dir_ptr(self.slot));
            free_slot(addr_of_mut!(DIRS_USED), self.slot);
        }
    }
}

impl fmt::Debug for ReadDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadDir").finish_non_exhaustive()
    }
}

/// An entry from [`read_dir`].
#[derive(Clone)]
pub struct DirEntry {
    info: FilInfo,
    #[cfg(feature = "alloc")]
    dir: Rc<str>,
}

fn c_str(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())]
}

impl DirEntry {
    /// The (long) file name as bytes: FAT names are in code page 437, which is ASCII for
    /// the usual characters.
    pub fn file_name_bytes(&self) -> &[u8] {
        c_str(&self.info.fname)
    }

    /// The (long) file name. Names that are not valid UTF-8 (characters above 127 in code
    /// page 437) give the 8.3 [`short_name`](DirEntry::short_name) instead, or `""`.
    pub fn file_name(&self) -> &str {
        core::str::from_utf8(self.file_name_bytes())
            .or_else(|_| core::str::from_utf8(c_str(&self.info.altname)))
            .unwrap_or("")
    }

    /// The 8.3 short name (empty if the long name is already a valid short name).
    pub fn short_name(&self) -> &str {
        core::str::from_utf8(c_str(&self.info.altname)).unwrap_or("")
    }

    /// The entry's metadata (from the directory, no further MOS call).
    pub fn metadata(&self) -> io::Result<Metadata> {
        Ok(Metadata::from_info(&self.info))
    }

    /// File or directory.
    pub fn file_type(&self) -> io::Result<FileType> {
        Ok(Metadata::from_info(&self.info).file_type())
    }

    /// The directory's path joined with the file name.
    #[cfg(feature = "alloc")]
    pub fn path(&self) -> String {
        join(&self.dir, self.file_name())
    }
}

impl fmt::Debug for DirEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DirEntry").field("name", &self.file_name()).finish_non_exhaustive()
    }
}

#[cfg(feature = "alloc")]
fn join(dir: &str, name: &str) -> String {
    let mut path = String::with_capacity(dir.len() + 1 + name.len());
    path.push_str(dir);
    if !dir.is_empty() && !dir.ends_with('/') {
        path.push('/');
    }
    path.push_str(name);
    path
}

/// Creates a directory (its parent must exist).
pub fn create_dir<P: AsRef<str>>(path: P) -> io::Result<()> {
    with_c_path(path.as_ref(), |p| check(unsafe { agon_ffs_mkdir(p) }))
}

/// Creates a directory and any missing parents.
pub fn create_dir_all<P: AsRef<str>>(path: P) -> io::Result<()> {
    let path = path.as_ref().trim_end_matches('/');
    if path.is_empty() {
        return Ok(());
    }
    let ends = path
        .char_indices()
        .filter(|&(i, c)| c == '/' && i > 0)
        .map(|(i, _)| i)
        .chain(core::iter::once(path.len()));
    for end in ends {
        match create_dir(&path[..end]) {
            Ok(()) => {}
            Err(e) if e.raw_os_error() == Some(FR_EXIST.into()) => {}
            Err(e) => return Err(e),
        }
    }
    if metadata(path)?.is_dir() {
        Ok(())
    } else {
        Err(Error::from(ErrorKind::NotADirectory))
    }
}

fn unlink(path: &str) -> io::Result<()> {
    with_c_path(path, |p| check(unsafe { agon_ffs_unlink(p) }))
}

/// Removes a file.
pub fn remove_file<P: AsRef<str>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    if metadata(path)?.is_dir() {
        return Err(Error::from(ErrorKind::IsADirectory));
    }
    unlink(path)
}

/// Removes an empty directory.
pub fn remove_dir<P: AsRef<str>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    if !metadata(path)?.is_dir() {
        return Err(Error::from(ErrorKind::NotADirectory));
    }
    unlink(path).map_err(|e| {
        // FatFs refuses a directory that is not empty (or is the current one) with FR_DENIED.
        if e.raw_os_error() == Some(FR_DENIED.into()) && read_dir(path).is_ok_and(|mut d| d.next().is_some()) {
            e.with_kind(ErrorKind::DirectoryNotEmpty)
        } else {
            e
        }
    })
}

/// Removes a directory and everything in it.
#[cfg(feature = "alloc")]
pub fn remove_dir_all<P: AsRef<str>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    // Collect the entries first: FatFs directory reads do not survive removals.
    let mut entries: Vec<(String, bool)> = Vec::new();
    for entry in read_dir(path)? {
        let entry = entry?;
        entries.push((entry.path(), entry.metadata()?.is_dir()));
    }
    for (entry, is_dir) in entries {
        if is_dir { remove_dir_all(&entry)? } else { unlink(&entry)? }
    }
    remove_dir(path)
}

/// Renames (moves) a file or directory. An existing file at `to` is replaced (removed
/// first, so not atomically); an existing directory is an error.
pub fn rename<P: AsRef<str>, Q: AsRef<str>>(from: P, to: Q) -> io::Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    let rename = || with_c_path(from, |f| with_c_path(to, |t| check(unsafe { agon_ffs_rename(f, t) })));
    match rename() {
        Err(e) if e.raw_os_error() == Some(FR_EXIST.into()) => {
            if metadata(to)?.is_dir() || metadata(from)?.is_dir() {
                return Err(e);
            }
            unlink(to)?;
            rename()
        }
        result => result,
    }
}

/// Copies the contents of one file to another, creating or truncating it; returns the
/// number of bytes copied.
pub fn copy<P: AsRef<str>, Q: AsRef<str>>(from: P, to: Q) -> io::Result<u64> {
    let mut src = File::open(from)?;
    let mut dst = File::create(to)?;
    let mut buf = [0u8; 512];
    let mut total = 0u64;
    loop {
        match src.read(&mut buf)? {
            0 => return Ok(total),
            n => {
                dst.write_all(&buf[..n])?;
                total += n as u64;
            }
        }
    }
}

/// Reads a whole file.
#[cfg(feature = "alloc")]
pub fn read<P: AsRef<str>>(path: P) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let mut data = Vec::new();
    let size = file.size()? as usize;
    data.try_reserve_exact(size).map_err(|_| Error::from(ErrorKind::OutOfMemory))?;
    file.read_to_end(&mut data)?;
    Ok(data)
}

/// Reads a whole file as UTF-8 text.
#[cfg(feature = "alloc")]
pub fn read_to_string<P: AsRef<str>>(path: P) -> io::Result<String> {
    String::from_utf8(read(path)?)
        .map_err(|_| Error::new(ErrorKind::InvalidData, "stream did not contain valid UTF-8"))
}

/// Writes `contents` to a file, creating or truncating it.
pub fn write<P: AsRef<str>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
    File::create(path)?.write_all(contents.as_ref())
}
