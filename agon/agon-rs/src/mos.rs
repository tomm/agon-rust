//! Bindings for MOS API calls: one function per call, named after it (`mos_getError` is
//! [`get_error`], `mos_i2c_read` [`i2c_read`], `sd_readblocks` [`sd_read_blocks`], ...).
//! Status codes become [`io::Error`]s. See the MOS API documentation
//! (<https://agonplatform.github.io/agon-docs/mos/API/>) for what each call does; calls
//! marked "MOS 3" need MOS 3.0 or later, and fail with [`ErrorKind::Unsupported`] (MOS
//! error 23) or do nothing before it.
//!
//! The calls that install code that runs later, from interrupts or `rst` ([`set_int_vector`],
//! [`set_kb_vector`], [`set_reset_vector`], [`uart0_async_send`]), are `unsafe`: the vector
//! must be put back (or the send finished) before the program exits, or MOS jumps into
//! whatever is loaded there next.

use crate::io::{self, Error, ErrorKind, check};

unsafe extern "C" {
    fn agon_mos_geterror(buf: *mut u8, code: u8, len: usize);
    fn agon_mos_oscli(command: *const u8) -> u8;
    fn agon_mos_getrtc(buf: *mut u8) -> u8;
    fn agon_mos_setrtc(time: *const u8);
    fn agon_mos_setintvector(handler: *const (), vector: u8) -> *const ();
    fn agon_mos_uopen(settings: *const UartConfig) -> u8;
    fn agon_mos_uclose();
    fn agon_mos_ugetc() -> isize;
    fn agon_mos_uputc(c: u8) -> u8;
    fn agon_mos_setkbvector(handler: *const (), _unused: usize, length: u8);
    fn agon_mos_i2c_open(_unused1: usize, _unused2: usize, frequency: u8);
    fn agon_mos_i2c_close();
    fn agon_mos_i2c_write(buf: *const u8, _unused: usize, count_address: usize) -> u8;
    fn agon_mos_i2c_read(buf: *mut u8, _unused: usize, count_address: usize) -> u8;
    fn agon_mos_unpackrtc(buf: *mut RtcTime, _unused: usize, flags: u8);
    fn agon_mos_sd_getunlockcode(code: *mut usize);
    fn agon_mos_sd_init(code: *const usize) -> u8;
    fn agon_mos_sd_readblocks(addr: *const SdAddr, buf: *mut u8, count: usize) -> u8;
    fn agon_mos_sd_writeblocks(addr: *const SdAddr, buf: *const u8, count: usize) -> u8;

    fn agon_mos_pollkeyboardevent(_unused: usize, buf: *mut KeyEvent) -> u8;
    fn agon_mos_getkbmap() -> *const [u8; 16];
    fn agon_mos_setresetvector(handler: *const (), rst: u8, previous: *mut *const ()) -> u8;
    fn agon_mos_uart0_async_send(data: *const u8, len: usize) -> u8;

    /// The function `agon_kb_trampoline` calls (asm/mos.s).
    static mut agon_kb_handler: Option<extern "C" fn(&KeyEvent)>;
    fn agon_kb_trampoline();
    /// What `mos_uart0_async_send`'s callback calls, and the flag it clears (asm/mos.s).
    static mut agon_uart0_handler: Option<extern "C" fn()>;
    static mut agon_uart0_busy: u8;
}

// ---- Errors and commands ----------------------------------------------------------------

/// MOS's message for a status code (`mos_getError`), written into `buf` (truncated to fit,
/// e.g. "Could not find file" for 4).
pub fn get_error(code: u8, buf: &mut [u8]) -> &str {
    if buf.is_empty() {
        return "";
    }
    buf[0] = 0;
    unsafe { agon_mos_geterror(buf.as_mut_ptr(), code, buf.len()) };
    let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    // MOS's messages are ASCII; keep the valid part if a truncated one is not.
    match core::str::from_utf8(&buf[..len]) {
        Ok(s) => s,
        Err(e) => unsafe { core::str::from_utf8_unchecked(&buf[..e.valid_up_to()]) },
    }
}

/// Longest command [`oscli`] takes, in bytes.
pub const MAX_COMMAND: usize = 255;

/// Runs a MOS command line, as typed at the MOS prompt (`mos_oscli`), e.g. `"cd /games"`,
/// and returns its status. Commands that load a program at the usual address (`run`,
/// running a `.bin` by name) overwrite the calling program.
pub fn oscli(command: &str) -> io::Result<()> {
    let bytes = command.as_bytes();
    if bytes.len() > MAX_COMMAND {
        return Err(Error::new(ErrorKind::InvalidInput, "command too long"));
    }
    if bytes.contains(&0) {
        return Err(Error::new(ErrorKind::InvalidInput, "command contains a NUL byte"));
    }
    let mut buf = [0u8; MAX_COMMAND + 1];
    buf[..bytes.len()].copy_from_slice(bytes);
    check(unsafe { agon_mos_oscli(buf.as_ptr()) })
}

// ---- Real-time clock ----------------------------------------------------------------------

/// Reads the real-time clock and writes it into `buf` as text (`mos_getrtc`), e.g.
/// "Thu,04/12/2026 21:32:10"; also refreshes the RTC system variable
/// ([`SysVars::rtc`](crate::SysVars::rtc)).
pub fn get_rtc(buf: &mut [u8; 32]) -> &str {
    let len = unsafe { agon_mos_getrtc(buf.as_mut_ptr()) } as usize;
    let s = &buf[..len.min(buf.len())];
    core::str::from_utf8(s).unwrap_or("")
}

/// A time for [`set_rtc`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RtcSet {
    /// 1980 to 2235.
    pub year: u16,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// 0 to 59.
    pub second: u8,
}

/// Sets the real-time clock (`mos_setrtc`). Fails with [`ErrorKind::InvalidInput`] if the
/// year is outside 1980-2235.
pub fn set_rtc(time: &RtcSet) -> io::Result<()> {
    let Some(year) = time.year.checked_sub(1980).and_then(|y| u8::try_from(y).ok()) else {
        return Err(Error::new(ErrorKind::InvalidInput, "year outside 1980-2235"));
    };
    let data = [year, time.month, time.day, time.hour, time.minute, time.second];
    unsafe { agon_mos_setrtc(data.as_ptr()) };
    Ok(())
}

/// The real-time clock, as [`unpack_rtc`] returns it (MOS's `vdp_time_t`).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RtcTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub day_of_week: u8,
    pub day_of_year: u16,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}
const _: () = assert!(core::mem::size_of::<RtcTime>() == 10);

/// [`unpack_rtc`] flag: ask the VDP for the time first, and wait for it.
pub const RTC_REFRESH_BEFORE: u8 = 1;
/// [`unpack_rtc`] flag: ask the VDP for the time afterwards, without waiting.
pub const RTC_REFRESH_AFTER: u8 = 2;

/// The real-time clock from MOS's RTC system variable, unpacked (`mos_unpackrtc`, MOS 3).
/// `flags`: [`RTC_REFRESH_BEFORE`] and/or [`RTC_REFRESH_AFTER`], or 0 to unpack what MOS
/// last received (stale, or invalid if nothing asked the VDP yet). Do not refresh while a
/// VDP command is being sent.
pub fn unpack_rtc(flags: u8) -> RtcTime {
    let mut time = RtcTime::default();
    unsafe { agon_mos_unpackrtc(&mut time, 0, flags) };
    time
}

// ---- Interrupts and the keyboard ------------------------------------------------------------

/// Sets eZ80 interrupt vector `vector` (e.g. 0x1A for UART1) to `handler` and returns the
/// previous handler (`mos_setintvector`).
///
/// # Safety
///
/// `handler` must be the address of an interrupt service routine: one that saves every
/// register it uses and returns with `ei` and `reti.l` (so not a Rust function; e.g. one
/// written with `global_asm!`). Put the previous handler back before the program exits.
pub unsafe fn set_int_vector(vector: u8, handler: *const ()) -> *const () {
    unsafe { agon_mos_setintvector(handler, vector) }
}

/// A keyboard packet from the VDP, as passed to a [`set_kb_vector`] handler.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// ASCII code, or 0.
    pub ascii: u8,
    /// Modifier keys (shift, ctrl, alt, ...).
    pub modifiers: u8,
    /// FabGL virtual key code.
    pub vkey: u8,
    /// 1 if the key went down, 0 if up.
    pub down: u8,
}

/// Sets (`Some`) or clears (`None`) a handler that MOS calls for every keyboard packet
/// from the VDP (`mos_setkbvector`), before its own keyboard handling (which still
/// happens).
///
/// # Safety
///
/// The handler runs inside MOS's UART0 interrupt handler, with interrupts disabled: it must
/// be short, and must not call MOS or anything else that waits for the VDP. Clear it (with
/// `None`) before the program exits.
pub unsafe fn set_kb_vector(handler: Option<extern "C" fn(&KeyEvent)>) {
    unsafe {
        // Stop MOS calling the trampoline while the handler changes.
        agon_mos_setkbvector(core::ptr::null(), 0, 0);
        core::ptr::addr_of_mut!(agon_kb_handler).write(handler);
        if handler.is_some() {
            agon_mos_setkbvector(agon_kb_trampoline as *const (), 0, 0);
        }
    }
}

/// The next keyboard event from MOS's keyboard buffer, or `None` if there is none
/// (`mos_pollkeyboardevent`, MOS 3.2; always `None` before).
pub fn poll_keyboard_event() -> Option<KeyEvent> {
    let mut event = KeyEvent { ascii: 0, modifiers: 0, vkey: 0, down: 0 };
    if unsafe { agon_mos_pollkeyboardevent(0, &mut event) } == 1 { Some(event) } else { None }
}

/// MOS's keyboard map (`mos_getkbmap`), read now: 16 bytes with one bit per key, set while
/// the key is down. Which bit is which key is tabled in AgonDev's `agon/vdp.h` (above
/// `vdp_getKeyMap`); e.g. bit 1 of byte 0x0C is Z, bit 2 is space.
pub fn kb_map() -> [u8; 16] {
    // MOS updates it from interrupts: read it with a volatile read.
    unsafe { core::ptr::read_volatile(agon_mos_getkbmap()) }
}

/// Sets the handler of restart `rst` (0x08, 0x10, ..., 0x38: what `rst.lil rst` jumps to)
/// and returns the previous one (`mos_setresetvector`, MOS 3.2; fails with
/// [`ErrorKind::Unsupported`] before).
///
/// # Safety
///
/// `handler` must behave as a restart handler (e.g. do something, then jump to the previous
/// one), written in assembly: MOS's own code and other programs' `rst` calls reach it too.
/// 0x08 is the MOS API itself, including the calls in this module. Put the previous
/// handler back before the program exits.
pub unsafe fn set_reset_vector(rst: u8, handler: *const ()) -> io::Result<*const ()> {
    if !(0x08..=0x38).contains(&rst) || rst % 8 != 0 {
        return Err(Error::new(ErrorKind::InvalidInput, "not a restart (0x08, 0x10, ..., 0x38)"));
    }
    let mut previous = core::ptr::null();
    check(unsafe { agon_mos_setresetvector(handler, rst, &mut previous) })?;
    Ok(previous)
}

/// Starts sending `data` to the VDP over UART0, driven by interrupts, and returns at once
/// (`mos_uart0_async_send`, MOS 3.2; fails with [`ErrorKind::Unsupported`] before). When
/// the last byte has gone, [`uart0_async_busy`] becomes false and `on_done` is called.
/// Fails with [`ErrorKind::ResourceBusy`] while a send is in progress, and with
/// [`ErrorKind::InvalidInput`] for empty `data`.
///
/// # Safety
///
/// Wait for the send to finish ([`uart0_async_busy`]) before the program exits, and do not
/// write to the VDP otherwise ([`print!`](crate::print), [`write`](crate::write), ...)
/// meanwhile. `on_done` runs inside MOS's UART0 interrupt handler, with interrupts disabled:
/// it must be short, and must not call MOS or anything else that waits for the VDP.
pub unsafe fn uart0_async_send(data: &'static [u8], on_done: Option<extern "C" fn()>) -> io::Result<()> {
    if data.is_empty() {
        return Err(Error::new(ErrorKind::InvalidInput, "nothing to send"));
    }
    if uart0_async_busy() {
        return Err(Error::new(ErrorKind::ResourceBusy, "a UART0 send is in progress"));
    }
    unsafe {
        core::ptr::addr_of_mut!(agon_uart0_handler).write_volatile(on_done);
        core::ptr::addr_of_mut!(agon_uart0_busy).write_volatile(1);
        let status = agon_mos_uart0_async_send(data.as_ptr(), data.len());
        if status != 0 {
            core::ptr::addr_of_mut!(agon_uart0_busy).write_volatile(0);
        }
        check(status)
    }
}

/// Whether a [`uart0_async_send`] is still sending.
pub fn uart0_async_busy() -> bool {
    unsafe { core::ptr::addr_of!(agon_uart0_busy).read_volatile() != 0 }
}

// ---- UART1 ----------------------------------------------------------------------------------

/// UART1 settings for [`uopen`] (MOS's `UART` struct).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UartConfig {
    /// Baud rate, e.g. 115200.
    pub baud_rate: usize,
    /// Data bits: 5 to 8.
    pub data_bits: u8,
    /// Stop bits: 1 or 2.
    pub stop_bits: u8,
    /// Parity: [`UartConfig::PARITY_NONE`], [`UartConfig::PARITY_ODD`] or
    /// [`UartConfig::PARITY_EVEN`].
    pub parity: u8,
    /// Flow control: 0 for none, 1 for hardware (RTS/CTS).
    pub flow_control: u8,
    /// Interrupts to enable: bit 0 received data, 1 transmit data, 2 line status change,
    /// 3 modem status change, 4 transmit complete. Handle them with [`set_int_vector`]
    /// (UART1 is vector 0x1A).
    pub interrupts: u8,
}
const _: () = assert!(core::mem::size_of::<UartConfig>() == 8);

impl UartConfig {
    pub const PARITY_NONE: u8 = 0;
    pub const PARITY_ODD: u8 = 1;
    pub const PARITY_EVEN: u8 = 3;

    /// `baud_rate`, 8 data bits, no parity, 1 stop bit, no flow control, no interrupts.
    pub const fn new(baud_rate: usize) -> UartConfig {
        UartConfig {
            baud_rate,
            data_bits: 8,
            stop_bits: 1,
            parity: UartConfig::PARITY_NONE,
            flow_control: 0,
            interrupts: 0,
        }
    }
}

/// Opens UART1 (`mos_uopen`).
pub fn uopen(config: &UartConfig) {
    // MOS 3 always returns 0; earlier versions return a stray value.
    unsafe { agon_mos_uopen(config) };
}

/// Closes UART1 (`mos_uclose`).
pub fn uclose() {
    unsafe { agon_mos_uclose() }
}

/// Reads a byte from UART1, waiting for one (`mos_ugetc`); `None` if UART1 is not open.
pub fn ugetc() -> Option<u8> {
    let c = unsafe { agon_mos_ugetc() };
    if c < 0 { None } else { Some(c as u8) }
}

/// Writes a byte to UART1 (`mos_uputc`); fails if UART1 is not open.
pub fn uputc(c: u8) -> io::Result<()> {
    if unsafe { agon_mos_uputc(c) } != 0 {
        Ok(())
    } else {
        Err(Error::other("UART1 is not open"))
    }
}

// ---- I2C ------------------------------------------------------------------------------------

/// I2C bus speeds for [`i2c_open`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum I2cSpeed {
    Hz57600 = 1,
    Hz115200 = 2,
    Hz230400 = 3,
}

/// Longest transfer [`i2c_read`] and [`i2c_write`] take, in bytes.
pub const I2C_MAX: usize = 32;

/// Opens the I2C bus as master (`mos_i2c_open`).
pub fn i2c_open(speed: I2cSpeed) {
    unsafe { agon_mos_i2c_open(0, 0, speed as u8) }
}

/// Closes the I2C bus (`mos_i2c_close`).
pub fn i2c_close() {
    unsafe { agon_mos_i2c_close() }
}

fn i2c_check(status: u8) -> io::Result<()> {
    match status {
        0 => Ok(()),
        1 => Err(Error::new(ErrorKind::NotFound, "no response from I2C device")),
        2 => Err(Error::other("I2C data NACK")),
        4 => Err(Error::new(ErrorKind::ResourceBusy, "I2C bus arbitration lost")),
        8 => Err(Error::other("I2C bus error")),
        _ => Err(Error::other("I2C error")),
    }
}

fn i2c_args(address: u8, len: usize) -> io::Result<usize> {
    if len > I2C_MAX {
        return Err(Error::new(ErrorKind::InvalidInput, "I2C transfer over 32 bytes"));
    }
    Ok(len << 8 | address as usize)
}

/// Writes `data` (at most [`I2C_MAX`] bytes) to the I2C device at `address`
/// (`mos_i2c_write`).
pub fn i2c_write(address: u8, data: &[u8]) -> io::Result<()> {
    let bc = i2c_args(address, data.len())?;
    i2c_check(unsafe { agon_mos_i2c_write(data.as_ptr(), 0, bc) })
}

/// Reads `buf.len()` bytes (at most [`I2C_MAX`]) from the I2C device at `address`
/// (`mos_i2c_read`).
pub fn i2c_read(address: u8, buf: &mut [u8]) -> io::Result<()> {
    let bc = i2c_args(address, buf.len())?;
    i2c_check(unsafe { agon_mos_i2c_read(buf.as_mut_ptr(), 0, bc) })
}

// ---- Raw SD card access (MOS 3) ----------------------------------------------------------

/// SD card block size, in bytes.
pub const SD_BLOCK: usize = 512;

/// The code that unlocks the raw SD card calls, from [`sd_get_unlock_code`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SdUnlockCode(pub usize);

/// What `sd_readblocks`/`sd_writeblocks` take in HL.
#[repr(C, packed)]
struct SdAddr {
    sector: u32,
    code: usize,
}

/// The unlock code the raw SD card calls need (`sd_getunlockcode`, MOS 3). MOS makes a
/// random one the first time.
pub fn sd_get_unlock_code() -> SdUnlockCode {
    let mut code = 0;
    unsafe { agon_mos_sd_getunlockcode(&mut code) };
    SdUnlockCode(code)
}

fn sd_check(status: u8) -> io::Result<()> {
    match status {
        0 => Ok(()),
        1 => Err(Error::other("SD card error")),
        2 => Err(Error::new(ErrorKind::PermissionDenied, "SD card calls locked (wrong unlock code)")),
        _ => Err(Error::other("SD card error")),
    }
}

fn sd_blocks(len: usize) -> io::Result<usize> {
    if len % SD_BLOCK != 0 || len / SD_BLOCK > u16::MAX as usize {
        return Err(Error::new(ErrorKind::InvalidInput, "not a whole number of SD blocks (up to 65535)"));
    }
    Ok(len / SD_BLOCK)
}

/// (Re)initialises the SD card (`sd_init`, MOS 3), e.g. after it was swapped. MOS does
/// this itself when it mounts the card.
pub fn sd_init(code: SdUnlockCode) -> io::Result<()> {
    sd_check(unsafe { agon_mos_sd_init(&code.0) })
}

/// Reads whole blocks into `buf` (its length a multiple of [`SD_BLOCK`]), starting at block
/// `sector` (`sd_readblocks`, MOS 3).
///
/// Needs MOS 3.2: earlier MOS 3 versions look for the unlock code where the sector number
/// is.
pub fn sd_read_blocks(code: SdUnlockCode, sector: u32, buf: &mut [u8]) -> io::Result<()> {
    let count = sd_blocks(buf.len())?;
    let addr = SdAddr { sector, code: code.0 };
    sd_check(unsafe { agon_mos_sd_readblocks(&addr, buf.as_mut_ptr(), count) })
}

/// Writes `data` (its length a multiple of [`SD_BLOCK`]) to the SD card from block
/// `sector` (`sd_writeblocks`, MOS 3), beneath FatFs: writing over the filesystem's blocks
/// corrupts it.
///
/// Needs MOS 3.2: earlier MOS 3 versions look for the unlock code where the sector number
/// is, and read the blocks instead of writing them.
pub fn sd_write_blocks(code: SdUnlockCode, sector: u32, data: &[u8]) -> io::Result<()> {
    let count = sd_blocks(data.len())?;
    let addr = SdAddr { sector, code: code.0 };
    sd_check(unsafe { agon_mos_sd_writeblocks(&addr, data.as_ptr(), count) })
}
