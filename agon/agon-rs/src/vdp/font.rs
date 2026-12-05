//! Fonts (VDU 23, 0, &95, command, id; ...): a font is a buffer of character bitmaps
//! (bit-packed, as [`redefine_character`](super::redefine_character)'s rows), turned into a
//! font with [`create`]. Buffer 65535 is the system font.

use super::vdu;

/// Selects the font in buffer `id` (65535: the system font) for text (VDU 23, 0, &95, 0,
/// id; flags); `flags` bit 0 adjusts the baseline to the font's ascent.
pub fn select(id: u16, flags: u8) {
    vdu!(23, 0, 0x95, 0, id; flags)
}

/// Makes the data in buffer `id` a font of `width` x `height` pixel characters, `ascent`
/// pixels above the baseline (VDU 23, 0, &95, 1, id; width, height, ascent, flags).
pub fn create(id: u16, width: u8, height: u8, ascent: u8, flags: u8) {
    vdu!(23, 0, 0x95, 1, id; width, height, ascent, flags)
}

/// Sets property `field` of the font in buffer `id` to `value` (VDU 23, 0, &95, 2, id;
/// field, value;): see the VDP documentation for the fields.
pub fn set_property(id: u16, field: u8, value: u16) {
    vdu!(23, 0, 0x95, 2, id; field, value;)
}

/// Deletes the font in buffer `id` (VDU 23, 0, &95, 4, id;); the buffer's data stays.
pub fn delete(id: u16) {
    vdu!(23, 0, 0x95, 4, id;)
}

/// Copies the system font into buffer `id` (VDU 23, 0, &95, 5, id;).
pub fn copy_system_font(id: u16) {
    vdu!(23, 0, 0x95, 5, id;)
}
