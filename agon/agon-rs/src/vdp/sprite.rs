//! Sprites (VDU 23, 27, ...): up to 256, each a list of bitmap frames, drawn over the
//! screen. Commands act on the selected sprite ([`select`]); changes show after
//! [`refresh`].

use super::vdu;

/// Selects sprite `n` for the other commands (VDU 23, 27, 4, n).
pub fn select(n: u8) {
    vdu!(23, 27, 4, n)
}

/// Removes the selected sprite's frames (VDU 23, 27, 5).
pub fn clear_frames() {
    vdu!(23, 27, 5)
}

/// Adds bitmap `n` (buffer 64000 + n) as a frame of the selected sprite (VDU 23, 27, 6, n).
pub fn add_frame(n: u8) {
    vdu!(23, 27, 6, n)
}

/// Activates sprites 0 to `count` - 1 (VDU 23, 27, 7, n); the others are not drawn.
pub fn activate(count: u8) {
    vdu!(23, 27, 7, count)
}

/// Shows the selected sprite's next frame (VDU 23, 27, 8).
pub fn next_frame() {
    vdu!(23, 27, 8)
}

/// Shows the selected sprite's previous frame (VDU 23, 27, 9).
pub fn prev_frame() {
    vdu!(23, 27, 9)
}

/// Shows frame `n` of the selected sprite (VDU 23, 27, 10, n).
pub fn set_frame(n: u8) {
    vdu!(23, 27, 10, n)
}

/// Shows the selected sprite (VDU 23, 27, 11).
pub fn show() {
    vdu!(23, 27, 11)
}

/// Hides the selected sprite (VDU 23, 27, 12).
pub fn hide() {
    vdu!(23, 27, 12)
}

/// Moves the selected sprite to pixel `x`, `y` (VDU 23, 27, 13, x; y;).
pub fn move_to(x: i16, y: i16) {
    vdu!(23, 27, 13, x; y;)
}

/// Moves the selected sprite by `x`, `y` pixels (VDU 23, 27, 14, x; y;).
pub fn move_by(x: i16, y: i16) {
    vdu!(23, 27, 14, x; y;)
}

/// Redraws the sprites with the changes made since the last refresh (VDU 23, 27, 15).
pub fn refresh() {
    vdu!(23, 27, 15)
}

/// Deletes all bitmaps and sprites (VDU 23, 27, 16).
pub fn reset_all() {
    vdu!(23, 27, 16)
}

/// Deletes all sprites, keeping the bitmaps (VDU 23, 27, 17).
pub fn reset() {
    vdu!(23, 27, 17)
}

/// Sets the selected sprite's GCOL paint mode ([`gcol`](super::gcol)) (VDU 23, 27, 18, n).
pub fn set_paint_mode(mode: u8) {
    vdu!(23, 27, 18, mode)
}

/// Makes the selected sprite a hardware sprite (VDU 23, 27, 19).
pub fn set_hardware() {
    vdu!(23, 27, 19)
}

/// Makes the selected sprite a software sprite, the default (VDU 23, 27, 20).
pub fn set_software() {
    vdu!(23, 27, 20)
}

/// Replaces the selected sprite's current frame with bitmap `n` (VDU 23, 27, 21, n).
pub fn replace_frame(n: u8) {
    vdu!(23, 27, 21, n)
}

/// Adds the bitmap in buffer `id` as a frame of the selected sprite (VDU 23, 27, &26, id;).
pub fn add_frame_buffer(id: u16) {
    vdu!(23, 27, 0x26, id;)
}

/// Replaces the selected sprite's current frame with the bitmap in buffer `id` (VDU 23, 27,
/// &35, id;).
pub fn replace_frame_buffer(id: u16) {
    vdu!(23, 27, 0x35, id;)
}

/// Makes sprite `n` (and selects it) with frames bitmaps `first`, `first` + 1, ... It is
/// drawn once [`activate`]d (`activate(n + 1)` or more) and [`show`]n.
pub fn create(n: u8, first: u8, frames: u8) {
    select(n);
    clear_frames();
    for i in 0..frames {
        add_frame(first.wrapping_add(i));
    }
}

/// [`create`] with frames from buffers `first`, `first` + 1, ...
pub fn create_from_buffers(n: u8, first: u16, frames: u16) {
    select(n);
    clear_frames();
    for i in 0..frames {
        add_frame_buffer(first.wrapping_add(i));
    }
}
