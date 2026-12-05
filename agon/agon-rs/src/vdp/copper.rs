//! Copper effects (VDU 23, 0, &C4, ...): palettes that change during the frame, switched
//! at the scanlines a signal list (a buffer) gives.

use super::vdu;

/// The VDP variable ([`set_variable`](super::set_variable)) that turns copper effects on.
pub const VARIABLE: u16 = 0x310;

/// Turns copper effects on.
pub fn enable() {
    super::set_variable(VARIABLE, 0)
}

/// Turns copper effects off.
pub fn disable() {
    super::clear_variable(VARIABLE)
}

/// Creates palette `id` (VDU 23, 0, &C4, 0, id;).
pub fn create_palette(id: u16) {
    vdu!(23, 0, 0xC4, 0, id;)
}

/// Deletes palette `id` (VDU 23, 0, &C4, 1, id;).
pub fn delete_palette(id: u16) {
    vdu!(23, 0, 0xC4, 1, id;)
}

/// Sets entry `index` of palette `id` to an RGB colour (VDU 23, 0, &C4, 2, id; index, r, g,
/// b).
pub fn set_palette_entry(id: u16, index: u8, red: u8, green: u8, blue: u8) {
    vdu!(23, 0, 0xC4, 2, id; index, red, green, blue)
}

/// Uses the signal list in buffer `id`: which palette to use from which scanline (VDU 23,
/// 0, &C4, 3, id;).
pub fn set_signal_list(id: u16) {
    vdu!(23, 0, 0xC4, 3, id;)
}

/// Goes back to the default signal list (VDU 23, 0, &C4, 4).
pub fn reset_signal_list() {
    vdu!(23, 0, 0xC4, 4)
}
