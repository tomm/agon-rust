//! Context management (VDU 23, 0, &C8, ...): the VDP's drawing state (colours, viewports,
//! cursors, fonts, ...) is a context, kept on a stack; there can be several stacks.

use super::vdu;

/// Flags for [`reset`]: which parts of the context to reset.
pub mod reset_flags {
    /// Graphics painting options (colours, GCOL mode, line pattern, ...).
    pub const GRAPHICS_PAINTING: u8 = 0x01;
    /// Graphics positioning: cursor, origin, viewport, coordinate system.
    pub const GRAPHICS_POSITIONING: u8 = 0x02;
    /// Text painting options.
    pub const TEXT_PAINTING: u8 = 0x04;
    /// The text cursor, and the text viewport.
    pub const TEXT_CURSOR: u8 = 0x08;
    /// Text cursor behaviour ([`cursor_behaviour`](crate::vdp::cursor_behaviour)).
    pub const TEXT_CURSOR_BEHAVIOUR: u8 = 0x10;
    pub const FONTS: u8 = 0x20;
    /// Character-to-bitmap mappings ([`map_char_to_bitmap`](crate::vdp::map_char_to_bitmap)).
    pub const CHAR_TO_BITMAP: u8 = 0x40;
    pub const ALL: u8 = 0x7F;
}

/// Selects context stack `id`, creating it if needed (VDU 23, 0, &C8, 0, id).
pub fn select(id: u8) {
    vdu!(23, 0, 0xC8, 0, id)
}

/// Deletes context stack `id` (VDU 23, 0, &C8, 1, id).
pub fn delete(id: u8) {
    vdu!(23, 0, 0xC8, 1, id)
}

/// Resets parts of the current context ([`reset_flags`]) (VDU 23, 0, &C8, 2, flags).
pub fn reset(flags: u8) {
    vdu!(23, 0, 0xC8, 2, flags)
}

/// Pushes a copy of the current context (VDU 23, 0, &C8, 3).
pub fn save() {
    vdu!(23, 0, 0xC8, 3)
}

/// Pops the current context, going back to the one saved (VDU 23, 0, &C8, 4).
pub fn restore() {
    vdu!(23, 0, 0xC8, 4)
}

/// Selects context stack `id`, with a copy of the current context on top (VDU 23, 0, &C8,
/// 5, id).
pub fn save_and_select(id: u8) {
    vdu!(23, 0, 0xC8, 5, id)
}

/// Pops all but the first context of the stack (VDU 23, 0, &C8, 6).
pub fn restore_all() {
    vdu!(23, 0, 0xC8, 6)
}

/// Drops the saved contexts, keeping the current one (VDU 23, 0, &C8, 7).
pub fn clear_stack() {
    vdu!(23, 0, 0xC8, 7)
}
