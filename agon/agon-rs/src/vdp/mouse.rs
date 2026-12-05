//! The mouse (VDU 23, 0, &89, command, ...). The VDP reports its position and buttons,
//! which MOS keeps in [`SysVars`](crate::SysVars) (`mouse_x`, `mouse_buttons`, ...).

use super::vdu;

/// Enables the mouse (VDU 23, 0, &89, 0).
pub fn enable() {
    vdu!(23, 0, 0x89, 0)
}

/// Disables the mouse (VDU 23, 0, &89, 1).
pub fn disable() {
    vdu!(23, 0, 0x89, 1)
}

/// Resets the mouse (VDU 23, 0, &89, 2).
pub fn reset() {
    vdu!(23, 0, 0x89, 2)
}

/// Sets the mouse cursor: one of the built-in ones (0-18), 65535 for none, or one made with
/// [`cursor_from_bitmap`] (its bitmap's buffer ID) (VDU 23, 0, &89, 3, id;).
pub fn set_cursor(id: u16) {
    vdu!(23, 0, 0x89, 3, id;)
}

/// Moves the mouse cursor to pixel `x`, `y` (VDU 23, 0, &89, 4, x; y;).
pub fn set_position(x: u16, y: u16) {
    vdu!(23, 0, 0x89, 4, x; y;)
}

/// Sets the mouse's sample rate, in samples per second (VDU 23, 0, &89, 6, rate).
pub fn set_sample_rate(rate: u8) {
    vdu!(23, 0, 0x89, 6, rate)
}

/// Sets the mouse's resolution (0-3: 1, 2, 4, 8 counts per mm) (VDU 23, 0, &89, 7, n).
pub fn set_resolution(resolution: u8) {
    vdu!(23, 0, 0x89, 7, resolution)
}

/// Sets the mouse's scaling (1 or 2) (VDU 23, 0, &89, 8, n).
pub fn set_scaling(scaling: u8) {
    vdu!(23, 0, 0x89, 8, scaling)
}

/// Sets the mouse's acceleration (VDU 23, 0, &89, 9, n;).
pub fn set_acceleration(acceleration: u16) {
    vdu!(23, 0, 0x89, 9, acceleration;)
}

/// Sets the mouse wheel's acceleration (24-bit) (VDU 23, 0, &89, 10, n; high).
pub fn set_wheel_acceleration(acceleration: u32) {
    vdu!(23, 0, 0x89, 10, acceleration; acceleration >> 16)
}

/// Makes the selected bitmap ([`bitmap::select`](super::bitmap::select)) a mouse cursor
/// with its hotspot at `hot_x`, `hot_y` (VDU 23, 27, &40, x, y); [`set_cursor`] with the
/// bitmap's buffer ID shows it.
pub fn cursor_from_bitmap(hot_x: u8, hot_y: u8) {
    vdu!(23, 27, 0x40, hot_x, hot_y)
}
