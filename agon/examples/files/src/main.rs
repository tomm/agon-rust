//! Files and directories on the SD card through `agon_mos::fs` (MOS's FatFs API). Works in
//! a scratch directory `rusttest`, removed at the end. Every check prints `ok` or `FAIL`.

#![no_std]
#![no_main]

extern crate alloc;

use agon_mos::fs::{self, File, OpenOptions};
use agon_mos::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use agon_mos::{env, print, println};
use alloc::string::String;
use alloc::vec::Vec;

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
fn check_err<T>(name: &str, result: io::Result<T>, kind: ErrorKind) {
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

/// Runs the tests that can fail with an I/O error.
fn run() -> io::Result<()> {
    let cwd = env::current_dir()?;
    check("current_dir is /", cwd == "/");
    if fs::exists("rusttest")? {
        fs::remove_dir_all("rusttest")?;
    }

    // Directories
    fs::create_dir_all("rusttest/a/b")?;
    check("create_dir_all", fs::metadata("rusttest/a/b")?.is_dir());
    check_err("create_dir existing", fs::create_dir("rusttest/a"), ErrorKind::AlreadyExists);
    check_err("create_dir no parent", fs::create_dir("rusttest/x/y"), ErrorKind::NotFound);
    check("metadata /", fs::metadata("/")?.is_dir());

    // Write and read back
    fs::write("rusttest/hello.txt", "Hello, Agon!\n")?;
    check("read_to_string", fs::read_to_string("rusttest/hello.txt")? == "Hello, Agon!\n");
    let meta = fs::metadata("rusttest/hello.txt")?;
    check("metadata len/is_file", meta.len() == 13 && meta.is_file() && !meta.permissions().readonly());
    match meta.modified() {
        Ok(t) => println!("     modified {}", t),
        Err(e) => println!("     modified: {}", e),
    }

    // write!, seeking, reading parts
    {
        let mut f = OpenOptions::new().read(true).write(true).create(true).truncate(true).open("rusttest/num.txt")?;
        for i in 0..10 {
            write!(f, "{}", i)?;
        }
        check("stream_position", f.stream_position()? == 10);
        f.seek(SeekFrom::Start(3))?;
        let mut b = [0u8; 4];
        f.read_exact(&mut b)?;
        check("seek start + read_exact", &b == b"3456");
        f.seek(SeekFrom::End(-2))?;
        let mut b = [0u8; 2];
        f.read_exact(&mut b)?;
        check("seek end", &b == b"89");
        f.seek(SeekFrom::Current(-5))?;
        f.write_all(b"ab")?;
        f.rewind()?;
        let mut s = String::new();
        f.read_to_string(&mut s)?;
        check("overwrite in place", s == "01234ab789");
        check_err("read_exact past end", f.read_exact(&mut [0u8; 1]), ErrorKind::UnexpectedEof);
        check_err("seek before start", f.seek(SeekFrom::Current(-100)), ErrorKind::InvalidInput);
        f.set_len(4)?;
        check("set_len shrink", f.metadata()?.len() == 4);
        f.set_len(100)?;
        check("set_len grow", f.metadata()?.len() == 100);
        f.sync_all()?;
    }
    check("size after close", fs::metadata("rusttest/num.txt")?.len() == 100);

    // Append, create_new, open errors
    {
        let mut f = OpenOptions::new().append(true).open("rusttest/hello.txt")?;
        f.write_all(b"more\n")?;
    }
    check("append", fs::read_to_string("rusttest/hello.txt")? == "Hello, Agon!\nmore\n");
    check_err("create_new existing", File::create_new("rusttest/hello.txt"), ErrorKind::AlreadyExists);
    let missing = File::open("rusttest/missing.txt");
    check("open missing: FR_NO_FILE", missing.as_ref().err().and_then(|e| e.raw_os_error()) == Some(4));
    check_err("open missing", missing, ErrorKind::NotFound);
    check_err("open without access", OpenOptions::new().open("rusttest/hello.txt"), ErrorKind::InvalidInput);
    check_err("write to read-only handle", File::open("rusttest/hello.txt")?.write(b"x"), ErrorKind::PermissionDenied);
    let long = "x".repeat(300);
    check_err("path too long", File::open(&long), ErrorKind::InvalidInput);
    check("exists", fs::exists("rusttest/hello.txt")? && !fs::exists("rusttest/nope")?);

    // A bigger file, through &File
    {
        let f = File::create("rusttest/big.bin")?;
        let block: Vec<u8> = (0..=255u8).collect();
        for _ in 0..80 {
            (&f).write_all(&block)?; // 20480 bytes
        }
    }
    let big = fs::read("rusttest/big.bin")?;
    check("big file", big.len() == 20480 && big.iter().enumerate().all(|(i, &b)| b == i as u8));
    check("copy", fs::copy("rusttest/big.bin", "rusttest/a/copy.bin")? == 20480);
    check("copy contents", fs::read("rusttest/a/copy.bin")? == big);
    drop(big);

    // Many files open at once, moved around while open (each owns its FIL)
    {
        let mut files: Vec<File> = Vec::new();
        for i in 0..20 {
            let mut f = File::create(alloc::format!("rusttest/many{}.txt", i))?;
            write!(f, "file {}", i)?;
            files.push(f);
        }
        files.reverse();
        for (i, f) in files.iter_mut().enumerate() {
            write!(f, " moved {}", i)?;
        }
    }
    let mut many = true;
    for i in 0..20 {
        let path = alloc::format!("rusttest/many{}.txt", i);
        many &= fs::read_to_string(&path)? == alloc::format!("file {} moved {}", i, 19 - i);
        fs::remove_file(&path)?;
    }
    check("20 open files, moved", many);

    // Rename: plain, over an existing file, a directory
    fs::rename("rusttest/num.txt", "rusttest/numbers.txt")?;
    check("rename", !fs::exists("rusttest/num.txt")? && fs::exists("rusttest/numbers.txt")?);
    fs::rename("rusttest/hello.txt", "rusttest/numbers.txt")?;
    check("rename replaces", fs::read_to_string("rusttest/numbers.txt")?.starts_with("Hello"));
    fs::rename("rusttest/a/b", "rusttest/c")?;
    check("rename dir", fs::metadata("rusttest/c")?.is_dir() && !fs::exists("rusttest/a/b")?);

    // Listing
    let mut names: Vec<(String, bool, u64)> = Vec::new();
    for entry in fs::read_dir("rusttest")? {
        let entry = entry?;
        let meta = entry.metadata()?;
        names.push((String::from(entry.file_name()), meta.is_dir(), meta.len()));
        check("DirEntry::path", entry.path() == alloc::format!("rusttest/{}", entry.file_name()));
    }
    names.sort();
    println!("     rusttest: {:?}", names);
    check(
        "read_dir",
        names
            == [
                (String::from("a"), true, 0),
                (String::from("big.bin"), false, 20480),
                (String::from("c"), true, 0),
                (String::from("numbers.txt"), false, 18),
            ],
    );

    // Removing
    check_err("remove_file on a dir", fs::remove_file("rusttest/a"), ErrorKind::IsADirectory);
    check_err("remove_dir on a file", fs::remove_dir("rusttest/big.bin"), ErrorKind::NotADirectory);
    check_err("remove_dir not empty", fs::remove_dir("rusttest/a"), ErrorKind::DirectoryNotEmpty);
    fs::remove_file("rusttest/a/copy.bin")?;
    fs::remove_dir("rusttest/a")?;
    check("remove_file/remove_dir", !fs::exists("rusttest/a")?);

    // Current directory and relative paths
    env::set_current_dir("rusttest")?;
    check("set_current_dir", env::current_dir()? == "/rusttest");
    check("relative path", fs::metadata("big.bin")?.len() == 20480);
    check("metadata ..", fs::metadata("..")?.is_dir());
    env::set_current_dir("/")?;
    check_err("set_current_dir missing", env::set_current_dir("nope"), ErrorKind::NotFound);

    fs::remove_dir_all("rusttest")?;
    check("remove_dir_all", !fs::exists("rusttest")?);
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    println!("Rust fs test on Agon");
    if let Err(e) = run() {
        unsafe { FAILS += 1 };
        println!("FAIL error: {} ({:?})", e, e);
    }
    let mut console = agon_mos::Console;
    let _ = writeln!(console, "io::Write for Console");
    let fails = unsafe { FAILS };
    print!("\n{} failures\n", fails);
    fails as isize
}
