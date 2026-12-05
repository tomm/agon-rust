//! MOS system variables (`mos_sysvars`): timer, keyboard, cursor, screen, RTC and mouse
//! state, updated by MOS's interrupt handlers.

/// MOS's system variable block, as laid out by MOS (`sysvar_*` in AgonDev's `mos.inc`).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SysVars {
    /// Clock timer in centiseconds (incremented by 2 every VBLANK).
    pub time: u32,
    /// Flags set when VDP commands complete.
    pub vpd_pflags: u8,
    /// ASCII code of the key pressed, or 0.
    pub keyascii: u8,
    /// Key modifiers.
    pub keymods: u8,
    pub cursor_x: u8,
    pub cursor_y: u8,
    /// Character read from the screen.
    pub scrchar: u8,
    /// Pixel read from the screen (R, B, G).
    pub scrpixel: [u8; 3],
    pub audio_channel: u8,
    /// Whether the audio note was queued (0 = no, 1 = yes).
    pub audio_success: u8,
    /// Screen width in pixels.
    pub scr_width: u16,
    /// Screen height in pixels.
    pub scr_height: u16,
    /// Screen columns in characters.
    pub scr_cols: u8,
    /// Screen rows in characters.
    pub scr_rows: u8,
    /// Number of colours displayed.
    pub scr_colours: u8,
    /// Index of the pixel read from the screen.
    pub scrpixel_index: u8,
    /// Virtual key code (FabGL).
    pub vkeycode: u8,
    /// Virtual key state (0 = up, 1 = down).
    pub vkeydown: u8,
    /// Incremented for every key packet received.
    pub vkeycount: u8,
    /// Real time clock data (refreshed by `mos_getrtc`).
    pub rtc: [u8; 8],
    /// Keyboard repeat delay.
    pub keydelay: u16,
    /// Keyboard repeat rate.
    pub keyrate: u16,
    /// Keyboard LED status.
    pub keyled: u8,
    /// Screen mode.
    pub scr_mode: u8,
    /// RTC enable flag (0: disabled, 1: use the ESP32 RTC).
    pub rtc_enable: u8,
    pub mouse_x: u16,
    pub mouse_y: u16,
    /// Left, right and middle buttons in bits 0-2 (1 = down).
    pub mouse_buttons: u8,
    pub mouse_wheel: u8,
    pub mouse_x_delta: i16,
    pub mouse_y_delta: i16,
}
const _: () = assert!(core::mem::size_of::<SysVars>() == 0x33);

unsafe extern "C" {
    fn agon_mos_sysvars() -> *mut SysVars;
}

/// The address of MOS's live system variables. MOS changes them from interrupts, so read
/// them with volatile reads (`core::ptr::read_volatile`, or [`sysvars`]); writing them
/// changes MOS's state.
pub fn sysvars_ptr() -> *mut SysVars {
    unsafe { agon_mos_sysvars() }
}

/// A snapshot of MOS's system variables, read with volatile reads so that polling (e.g.
/// waiting for `time` to advance) sees MOS's updates.
pub fn sysvars() -> SysVars {
    // SysVars has alignment 1 (packed), so the volatile read is aligned.
    unsafe { core::ptr::read_volatile(sysvars_ptr()) }
}
