//! Bindings for the VDP: the VDU command stream that drives the Agon's display, sound,
//! keyboard and mouse. Every function here sends one command (or a short sequence) with
//! [`write`](crate::write); the ones that read something back ([`text_cursor`],
//! [`pixel`], [`mode_info`], ...) then wait for the VDP's reply in MOS's system
//! variables, and return `None` if none comes within two seconds (no VDP, or one too old
//! for the command).
//!
//! They cover AgonDev's `agon/vdp.h`, named without the `vdp_` prefix and grouped by VDP
//! API: the plain VDU codes, `VDU 23, 0` system commands and PLOT (drawing) here; bitmaps
//! in [`bitmap`], sprites in [`sprite`], buffered commands (`VDU 23, 0, &A0`) in
//! [`buffer`], sound (`&85`) in [`audio`], fonts (`&95`) in [`font`], contexts (`&C8`) in
//! [`context`], the mouse (`&89`) in [`mouse`] and copper effects (`&C4`) in [`copper`].
//! AgonDev's `vdp_getKeyMap` is [`mos::kb_map`](crate::mos::kb_map).
//!
//! The VDP documentation (<https://agonplatform.github.io/agon-docs/vdp/>) says what each
//! command does and which VDP version it needs. Coordinates are graphics coordinates
//! (signed 16-bit; by default logical, 1280 x 1024 with the origin bottom left, see
//! [`logical_coordinates`]) unless they are text positions (characters, from the top left).

pub mod audio;
pub mod bitmap;
pub mod buffer;
pub mod context;
pub mod copper;
pub mod font;
pub mod mouse;
pub mod sprite;
mod draw;

pub use draw::*;

use crate::sysvars::{SysVars, sysvars_ptr};
use core::ptr::{addr_of, addr_of_mut};

/// Sends a VDU sequence written as in BBC BASIC: values followed by `,` are sent as one
/// byte, values followed by `;` as a 16-bit little-endian word.
macro_rules! vdu {
    (@ [$($b:expr),*]) => { $crate::vdp::send(&[$($b),*]) };
    (@ [$($b:expr),*] $e:expr; $($r:tt)*) => {
        vdu!(@ [$($b,)* ($e) as u8, ((($e) as u16) >> 8) as u8] $($r)*)
    };
    (@ [$($b:expr),*] $e:expr, $($r:tt)*) => { vdu!(@ [$($b,)* ($e) as u8] $($r)*) };
    (@ [$($b:expr),*] $e:expr) => { vdu!(@ [$($b,)* ($e) as u8]) };
    ($($t:tt)*) => { vdu!(@ [] $($t)*) };
}
pub(crate) use vdu;

/// Sends a short command (under 64 KiB) to the VDP.
#[inline]
pub(crate) fn send(bytes: &[u8]) {
    unsafe { crate::agon_write(bytes.as_ptr(), bytes.len() as u16) }
}

// ---- Replies -------------------------------------------------------------------------

/// Bits of [`SysVars::vpd_pflags`] that MOS sets when a VDP reply arrives.
pub mod pflag {
    /// Text cursor position ([`text_cursor`](super::text_cursor)).
    pub const CURSOR: u8 = 0x01;
    /// Character on screen ([`char_at`](super::char_at)).
    pub const SCRCHAR: u8 = 0x02;
    /// Pixel or palette colour ([`pixel`](super::pixel)).
    pub const POINT: u8 = 0x04;
    /// Audio status ([`audio::status`](super::audio::status)).
    pub const AUDIO: u8 = 0x08;
    /// Screen mode information ([`mode_info`](super::mode_info)).
    pub const MODE: u8 = 0x10;
    /// Real-time clock ([`request_rtc`](super::request_rtc)).
    pub const RTC: u8 = 0x20;
    /// Mouse state.
    pub const MOUSE: u8 = 0x40;
}

/// How long [`request`] waits for a reply, in centiseconds.
const REPLY_TIMEOUT: u8 = 200;

/// Clears `flag` in MOS's VDP protocol flags, sends `command` and waits for the VDP's reply
/// to set the flag again. Returns the system variables (now holding the reply), or `None`
/// if no reply came within [`REPLY_TIMEOUT`].
pub(crate) fn request(flag: u8, command: &[u8]) -> Option<*mut SysVars> {
    let sv = sysvars_ptr();
    unsafe {
        let pflags = addr_of_mut!((*sv).vpd_pflags);
        pflags.write_volatile(pflags.read_volatile() & !flag);
        send(command);
        // The low byte of the centisecond clock: a 4-byte read could tear as it carries.
        let clock = addr_of!((*sv).time).cast::<u8>();
        let start = clock.read_volatile();
        while pflags.read_volatile() & flag == 0 {
            if clock.read_volatile().wrapping_sub(start) > REPLY_TIMEOUT {
                return None;
            }
        }
    }
    Some(sv)
}

/// Reads a field of the system variables MOS updates from interrupts.
macro_rules! sysvar {
    ($sv:expr, $field:ident) => {
        unsafe { core::ptr::addr_of!((*$sv).$field).read_volatile() }
    };
}
pub(crate) use sysvar;

// ---- Colours ---------------------------------------------------------------------------

/// The default palette's colour numbers, for [`set_text_colour`], [`set_graphics_colour`]
/// and friends (modes with fewer colours use the first ones).
pub mod colour {
    pub const BLACK: u8 = 0;
    pub const RED: u8 = 1;
    pub const GREEN: u8 = 2;
    pub const YELLOW: u8 = 3;
    pub const BLUE: u8 = 4;
    pub const MAGENTA: u8 = 5;
    pub const CYAN: u8 = 6;
    pub const WHITE: u8 = 7;
    pub const BRIGHT_BLACK: u8 = 8;
    pub const BRIGHT_RED: u8 = 9;
    pub const BRIGHT_GREEN: u8 = 10;
    pub const BRIGHT_YELLOW: u8 = 11;
    pub const BRIGHT_BLUE: u8 = 12;
    pub const BRIGHT_MAGENTA: u8 = 13;
    pub const BRIGHT_CYAN: u8 = 14;
    pub const BRIGHT_WHITE: u8 = 15;
    /// Added to a colour number to make it a background colour (VDU 17 and 18).
    pub const BACKGROUND: u8 = 128;
}

/// GCOL modes, for [`set_graphics_colour`]: how drawing combines with the screen.
pub mod gcol {
    /// Set the pixel to the colour.
    pub const COLOUR: u8 = 0;
    /// OR the colour with the pixel.
    pub const OR: u8 = 1;
    /// AND the colour with the pixel.
    pub const AND: u8 = 2;
    /// Exclusive-OR the colour with the pixel.
    pub const XOR: u8 = 3;
    /// Invert the pixel.
    pub const INVERT: u8 = 4;
    /// Leave the pixel.
    pub const NOP: u8 = 5;
    /// AND the inverse of the colour with the pixel.
    pub const AND_NOT: u8 = 6;
    /// OR the inverse of the colour with the pixel.
    pub const OR_NOT: u8 = 7;
}

// ---- VDU 0-31 ----------------------------------------------------------------------------

/// Sends the next character to the "printer" only, if it is enabled (VDU 1).
pub fn send_to_printer(c: u8) {
    vdu!(1, c)
}

/// Enables the "printer" (VDU 2): VDU output is copied to the debug serial port.
pub fn enable_printer() {
    vdu!(2)
}

/// Disables the "printer" (VDU 3).
pub fn disable_printer() {
    vdu!(3)
}

/// Writes text at the text cursor (VDU 4), the default.
pub fn write_at_text_cursor() {
    vdu!(4)
}

/// Writes text at the graphics cursor (VDU 5), in the graphics colour.
pub fn write_at_graphics_cursor() {
    vdu!(5)
}

/// Enables the screen (VDU 6), after [`disable_screen`].
pub fn enable_screen() {
    vdu!(6)
}

/// Makes a short beep (VDU 7).
pub fn bell() {
    vdu!(7)
}

/// Moves the text cursor back one character (VDU 8).
pub fn cursor_left() {
    vdu!(8)
}

/// Moves the text cursor forward one character (VDU 9).
pub fn cursor_right() {
    vdu!(9)
}

/// Moves the text cursor down one line (VDU 10).
pub fn cursor_down() {
    vdu!(10)
}

/// Moves the text cursor up one line (VDU 11).
pub fn cursor_up() {
    vdu!(11)
}

/// Clears the text viewport (VDU 12, CLS).
pub fn clear_screen() {
    vdu!(12)
}

/// Moves the text cursor to the start of the line (VDU 13).
pub fn carriage_return() {
    vdu!(13)
}

/// Turns page mode on (VDU 14): output pauses when the screen is full, until shift.
pub fn page_mode_on() {
    vdu!(14)
}

/// Turns page mode off (VDU 15).
pub fn page_mode_off() {
    vdu!(15)
}

/// Clears the graphics viewport (VDU 16, CLG).
pub fn clear_graphics() {
    vdu!(16)
}

/// Sets the text colour (VDU 17); 128 and up ([`colour::BACKGROUND`] + n) set the
/// background colour.
pub fn set_text_colour(colour: u8) {
    vdu!(17, colour)
}

/// Sets the text background colour (VDU 17, 128 + `colour`).
pub fn set_text_bg_colour(colour: u8) {
    vdu!(17, colour | colour::BACKGROUND)
}

/// Sets the graphics colour and GCOL mode ([`gcol`]) (VDU 18); colours 128 and up set the
/// background colour.
pub fn set_graphics_colour(mode: u8, colour: u8) {
    vdu!(18, mode, colour)
}

/// Sets the graphics foreground colour (VDU 18).
pub fn set_graphics_fg_colour(mode: u8, colour: u8) {
    vdu!(18, mode, colour & !colour::BACKGROUND)
}

/// Sets the graphics background colour (VDU 18, mode, 128 + `colour`).
pub fn set_graphics_bg_colour(mode: u8, colour: u8) {
    vdu!(18, mode, colour | colour::BACKGROUND)
}

/// Defines logical colour `logical` (VDU 19): as palette colour `physical`, or, with
/// `physical` 255, as the RGB colour `red`, `green`, `blue`.
pub fn define_colour(logical: u8, physical: u8, red: u8, green: u8, blue: u8) {
    vdu!(19, logical, physical, red, green, blue)
}

/// Resets the palette and the text and graphics colours and modes (VDU 20).
pub fn reset_graphics() {
    vdu!(20)
}

/// Disables the screen (VDU 21): VDU output is ignored until [`enable_screen`].
pub fn disable_screen() {
    vdu!(21)
}

/// Selects screen mode `n` (VDU 22). The VDP then sends the new mode's dimensions, which
/// MOS puts in its system variables (see [`mode_info`]).
pub fn mode(n: u8) {
    vdu!(22, n)
}

/// Redefines how character `c` (32-255) looks (VDU 23, c, ...): eight rows of eight
/// pixels, top first, bit 7 leftmost. [`define_character`] covers 0-31 too.
pub fn redefine_character(c: u8, rows: &[u8; 8]) {
    vdu!(23, c, rows[0], rows[1], rows[2], rows[3], rows[4], rows[5], rows[6], rows[7])
}

/// Shows or hides the text cursor (VDU 23, 1, n).
pub fn cursor_enable(on: bool) {
    vdu!(23, 1, on)
}

/// Sets the dot-dash line pattern (VDU 23, 6, ...): 64 bits, first pixel in bit 7 of the
/// first byte; see [`set_dotdash_pattern_length`].
pub fn set_dotdash_pattern(pattern: &[u8; 8]) {
    let p = pattern;
    vdu!(23, 6, p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7])
}

/// Scrolls (VDU 23, 7, extent, direction, movement): `extent` 0 the text viewport, 1 the
/// whole screen, 2 the graphics viewport, 3 the active viewport; `direction` 0 right, 1
/// left, 2 down, 3 up; `movement` pixels (0: one character).
pub fn scroll(extent: u8, direction: u8, movement: u8) {
    vdu!(23, 7, extent, direction, movement)
}

/// Sets the cursor behaviour flags (VDU 23, 16, setting, mask): new flags are
/// `(old AND mask) XOR setting`.
pub fn cursor_behaviour(setting: u8, mask: u8) {
    vdu!(23, 16, setting, mask)
}

/// Sets the line thickness in pixels (VDU 23, 23, n).
pub fn set_line_thickness(pixels: u8) {
    vdu!(23, 23, pixels)
}

/// Sets the graphics viewport (VDU 24): inclusive corners, in graphics coordinates.
pub fn set_graphics_viewport(left: i16, bottom: i16, right: i16, top: i16) {
    vdu!(24, left; bottom; right; top;)
}

/// Resets the text and graphics viewports to the whole screen (VDU 26).
pub fn reset_viewports() {
    vdu!(26)
}

/// Sends `c` to the screen as a character even if it is a control code (VDU 27, c).
pub fn send_to_screen(c: u8) {
    vdu!(27, c)
}

/// Sets the text viewport (VDU 28): inclusive corners, in characters.
pub fn set_text_viewport(left: u8, bottom: u8, right: u8, top: u8) {
    vdu!(28, left, bottom, right, top)
}

/// Sets the graphics origin (VDU 29).
pub fn graphics_origin(x: i16, y: i16) {
    vdu!(29, x; y;)
}

/// Moves the text cursor to the top left of the text viewport (VDU 30).
pub fn cursor_home() {
    vdu!(30)
}

/// Moves the text cursor to column `x`, row `y` of the text viewport (VDU 31, TAB).
pub fn cursor_tab(x: u8, y: u8) {
    vdu!(31, x, y)
}

// ---- System commands (VDU 23, 0, ...) ----------------------------------------------------

/// Sets the text cursor's first row and appearance (VDU 23, 0, &0A, n): bits 0-4 the row,
/// bits 5-6 0 steady, 1 hidden, 2 fast flash, 3 slow flash.
pub fn set_cursor_start_line(n: u8) {
    vdu!(23, 0, 0x0A, n)
}

/// Sets the text cursor's last row (VDU 23, 0, &0B, n).
pub fn set_cursor_end_line(n: u8) {
    vdu!(23, 0, 0x0B, n)
}

/// Sets the keyboard layout (VDU 23, 0, &81, n): 0 UK, 1 US, 2 German, ... (see the VDP
/// documentation).
pub fn set_keyboard_locale(locale: u8) {
    vdu!(23, 0, 0x81, locale)
}

/// The text cursor's position, column and row (VDU 23, 0, &82).
pub fn text_cursor() -> Option<(u8, u8)> {
    let sv = request(pflag::CURSOR, &[23, 0, 0x82])?;
    Some((sysvar!(sv, cursor_x), sysvar!(sv, cursor_y)))
}

/// The character at column `x`, row `y` of the screen (VDU 23, 0, &83, x; y;): 0 if it is
/// not one the VDP recognises.
pub fn char_at(x: u16, y: u16) -> Option<u8> {
    let sv = request(pflag::SCRCHAR, &[23, 0, 0x83, x as u8, (x >> 8) as u8, y as u8, (y >> 8) as u8])?;
    Some(sysvar!(sv, scrchar))
}

/// A colour the VDP read back: [`pixel`] and [`palette_entry`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Colour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    /// The palette index (logical colour).
    pub index: u8,
}

fn read_colour(sv: *mut SysVars) -> Colour {
    let [red, green, blue] = sysvar!(sv, scrpixel);
    Colour { red, green, blue, index: sysvar!(sv, scrpixel_index) }
}

/// The colour of the pixel at `x`, `y` (VDU 23, 0, &84, x; y;).
pub fn pixel(x: i16, y: i16) -> Option<Colour> {
    let (x, y) = (x as u16, y as u16);
    let sv = request(pflag::POINT, &[23, 0, 0x84, x as u8, (x >> 8) as u8, y as u8, (y >> 8) as u8])?;
    Some(read_colour(sv))
}

/// The current screen mode's dimensions, as MOS's system variables hold them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModeInfo {
    pub mode: u8,
    /// In pixels.
    pub width: u16,
    pub height: u16,
    /// In characters.
    pub columns: u8,
    pub rows: u8,
    /// Number of colours.
    pub colours: u8,
}

/// Asks the VDP for the screen mode's dimensions (VDU 23, 0, &86) and returns them. After
/// [`mode`] the VDP sends them unasked; [`sysvars`](crate::sysvars) then has them.
pub fn mode_info() -> Option<ModeInfo> {
    let sv = request(pflag::MODE, &[23, 0, 0x86])?;
    Some(ModeInfo {
        mode: sysvar!(sv, scr_mode),
        width: sysvar!(sv, scr_width),
        height: sysvar!(sv, scr_height),
        columns: sysvar!(sv, scr_cols),
        rows: sysvar!(sv, scr_rows),
        colours: sysvar!(sv, scr_colours),
    })
}

/// Asks the VDP for the real-time clock (VDU 23, 0, &87, 0), updating
/// [`SysVars::rtc`]; false if it did not answer. [`mos::get_rtc`](crate::mos::get_rtc)
/// and [`mos::set_rtc`](crate::mos::set_rtc) read and set the clock through MOS.
pub fn request_rtc() -> bool {
    request(pflag::RTC, &[23, 0, 0x87, 0]).is_some()
}

/// Sets the keyboard repeat delay and rate in milliseconds and the LEDs (bit 0 scroll
/// lock, 1 caps lock, 2 num lock; 255 leaves them) (VDU 23, 0, &88, delay; rate; led).
pub fn keyboard_control(delay: u16, rate: u16, leds: u8) {
    vdu!(23, 0, 0x88, delay; rate; leds)
}

/// Sets the text cursor's first column (VDU 23, 0, &8A, n).
pub fn set_cursor_start_column(n: u8) {
    vdu!(23, 0, 0x8A, n)
}

/// Sets the text cursor's last column (VDU 23, 0, &8B, n).
pub fn set_cursor_end_column(n: u8) {
    vdu!(23, 0, 0x8B, n)
}

/// Moves the text cursor by `x`, `y` pixels (VDU 23, 0, &8C, x; y;).
pub fn move_cursor_relative(x: i16, y: i16) {
    vdu!(23, 0, 0x8C, x; y;)
}

/// Redefines how character `c` (0-255, control codes included) looks (VDU 23, 0, &90, c,
/// ...): as [`redefine_character`].
pub fn define_character(c: u8, rows: &[u8; 8]) {
    vdu!(23, 0, 0x90, c, rows[0], rows[1], rows[2], rows[3], rows[4], rows[5], rows[6], rows[7])
}

/// Puts back the system font's original characters (VDU 23, 0, &91).
pub fn reset_system_font() {
    vdu!(23, 0, 0x91)
}

/// Draws character `c` as the bitmap in buffer `bitmap` (VDU 23, 0, &92, c, bitmap;).
pub fn map_char_to_bitmap(c: u8, bitmap: u16) {
    vdu!(23, 0, 0x92, c, bitmap;)
}

/// The character at graphics position `x`, `y` (VDU 23, 0, &93, x; y;): 0 if it is not one
/// the VDP recognises.
pub fn char_at_graphics(x: i16, y: i16) -> Option<u8> {
    let (x, y) = (x as u16, y as u16);
    let sv = request(pflag::SCRCHAR, &[23, 0, 0x93, x as u8, (x >> 8) as u8, y as u8, (y >> 8) as u8])?;
    Some(sysvar!(sv, scrchar))
}

/// Palette entry `n`: the colour logical colour `n` shows (VDU 23, 0, &94, n).
pub fn palette_entry(n: u8) -> Option<Colour> {
    let sv = request(pflag::POINT, &[23, 0, 0x94, n])?;
    Some(read_colour(sv))
}

/// Turns the control keys (e.g. ctrl-L clearing the screen) on or off (VDU 23, 0, &98, n).
pub fn control_keys(on: bool) {
    vdu!(23, 0, 0x98, on)
}

/// Sets the text viewport to the rectangle between the last two graphics cursor positions
/// (VDU 23, 0, &9C).
pub fn set_text_viewport_via_plot() {
    vdu!(23, 0, 0x9C)
}

/// Sets the graphics viewport to the rectangle between the last two graphics cursor
/// positions (VDU 23, 0, &9D).
pub fn set_graphics_viewport_via_plot() {
    vdu!(23, 0, 0x9D)
}

/// Sets the graphics origin to the graphics cursor position (VDU 23, 0, &9E).
pub fn set_graphics_origin_via_plot() {
    vdu!(23, 0, 0x9E)
}

/// Moves the graphics origin to the graphics cursor position, and the viewports with it
/// (VDU 23, 0, &9F).
pub fn move_graphics_origin_and_viewport() {
    vdu!(23, 0, 0x9F)
}

/// Turns logical coordinates (1280 x 1024 whatever the mode, origin bottom left; the
/// default) on, or off for pixel coordinates (origin top left) (VDU 23, 0, &C0, n).
pub fn logical_coordinates(on: bool) {
    vdu!(23, 0, 0xC0, on)
}

/// Turns the legacy (VDP 1.03) screen mode numbers on or off (VDU 23, 0, &C1, n).
pub fn legacy_modes(on: bool) {
    vdu!(23, 0, 0xC1, on)
}

/// Swaps the screen buffers in double-buffered modes, or waits for vertical sync (VDU 23,
/// 0, &C3).
pub fn swap() {
    vdu!(23, 0, 0xC3)
}

/// Flushes the drawing commands queued so far to the screen (VDU 23, 0, &CA).
pub fn flush_drawing_commands() {
    vdu!(23, 0, 0xCA)
}

/// Sets how many bits of the dot-dash pattern are used, 1-64 (0: the default, 8 bits)
/// (VDU 23, 0, &F2, n).
pub fn set_dotdash_pattern_length(n: u8) {
    vdu!(23, 0, 0xF2, n)
}

/// Sets VDP variable `id` (VDU 23, 0, &F8, id; value;).
pub fn set_variable(id: u16, value: u16) {
    vdu!(23, 0, 0xF8, id; value;)
}

/// Clears VDP variable `id` (VDU 23, 0, &F9, id;).
pub fn clear_variable(id: u16) {
    vdu!(23, 0, 0xF9, id;)
}

/// Turns console mode (VDU output echoed to the VDP's serial port) on or off (VDU 23, 0,
/// &FE, n).
pub fn console_mode(on: bool) {
    vdu!(23, 0, 0xFE, on)
}

/// Switches the VDP to terminal mode (VDU 23, 0, &FF): it becomes a serial terminal, and
/// MOS can no longer use it.
pub fn terminal_mode() {
    vdu!(23, 0, 0xFF)
}

// ---- Keyboard (MOS's system variables) ---------------------------------------------------

/// The ASCII code of the key that is down, or `None` if none is.
pub fn key_down() -> Option<u8> {
    let sv = sysvars_ptr();
    if sysvar!(sv, vkeydown) != 0 { Some(sysvar!(sv, keyascii)) } else { None }
}

/// Waits until a key is down.
pub fn wait_key_down() {
    let sv = sysvars_ptr();
    while sysvar!(sv, vkeydown) == 0 {}
}

/// Waits until no key is down.
pub fn wait_key_up() {
    let sv = sysvars_ptr();
    while sysvar!(sv, vkeydown) != 0 {}
}
