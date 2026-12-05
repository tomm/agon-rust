//! Bitmaps (VDU 23, 27, ...). A bitmap lives in a VDP buffer: bitmap `n` (0-255) of the
//! original API is buffer 64000 + n; the buffer-ID commands ([`select_buffer`],
//! [`from_buffer`]) reach any buffer, e.g. one loaded with
//! [`buffer::write_block`](super::buffer::write_block).

use super::vdu;

/// Bitmap formats, for [`from_buffer`].
pub mod format {
    /// 4 bytes per pixel: red, green, blue, alpha.
    pub const RGBA8888: u8 = 0;
    /// 1 byte per pixel: 2 bits each of red (bits 0-1), green, blue and alpha (bits 6-7).
    pub const RGBA2222: u8 = 1;
    /// 1 bit per pixel, drawn in the graphics foreground colour.
    pub const MONO: u8 = 2;
    /// The screen's own format (as [`capture_buffer`](super::capture_buffer) makes).
    pub const NATIVE: u8 = 3;
}

/// Selects bitmap `n` (0-255; buffer 64000 + n) for the other commands (VDU 23, 27, 0, n).
pub fn select(n: u8) {
    vdu!(23, 27, 0, n)
}

/// Loads `pixels` (RGBA8888: `width * height * 4` bytes, top row first) into the selected
/// bitmap (VDU 23, 27, 1, w; h; ...).
pub fn load(width: u16, height: u16, pixels: &[u8]) {
    vdu!(23, 27, 1, width; height;);
    crate::write(pixels)
}

/// Loads the selected bitmap from a file of raw RGBA8888 pixels, `width * height * 4`
/// bytes, top row first (VDU 23, 27, 1, w; h; ...). If the file cannot be read or is short,
/// the rest of the bitmap is sent as zeros (transparent black), so that the VDP is not left
/// waiting for data, and the error returned.
#[cfg(feature = "alloc")]
pub fn load_file<P: AsRef<str>>(path: P, width: u16, height: u16) -> crate::io::Result<()> {
    use crate::io::{Error, ErrorKind, Read};
    let mut file = crate::fs::File::open(path)?;
    vdu!(23, 27, 1, width; height;);
    let mut left = width as usize * height as usize * 4;
    let mut buf = [0u8; 256];
    while left > 0 {
        let n = match file.read(&mut buf[..left.min(256)]) {
            Ok(0) => Err(Error::new(ErrorKind::UnexpectedEof, "bitmap file too short")),
            r => r,
        };
        let n = match n {
            Ok(n) => n,
            Err(e) => {
                buf.fill(0);
                while left > 0 {
                    let n = left.min(256);
                    crate::write(&buf[..n]);
                    left -= n;
                }
                return Err(e);
            }
        };
        crate::write(&buf[..n]);
        left -= n;
    }
    Ok(())
}

/// Captures the screen rectangle between `x1`, `y1` and `x2`, `y2` into bitmap `n` (VDU 23,
/// 27, 1, n, 0, 0;, after moving the graphics cursor to the corners).
pub fn capture(n: u8, x1: i16, y1: i16, x2: i16, y2: i16) {
    super::move_to(x1, y1);
    super::move_to(x2, y2);
    vdu!(23, 27, 1, n, 0, 0;)
}

/// Captures the screen rectangle between `x1`, `y1` and `x2`, `y2` into a bitmap in buffer
/// `id` (VDU 23, 27, &21, id; 0;, after moving the graphics cursor to the corners).
pub fn capture_buffer(id: u16, x1: i16, y1: i16, x2: i16, y2: i16) {
    super::move_to(x1, y1);
    super::move_to(x2, y2);
    vdu!(23, 27, 0x21, id; 0;)
}

/// Makes the selected bitmap `width` x `height` pixels of one RGBA colour (VDU 23, 27, 2,
/// w; h; colour).
pub fn solid(width: u16, height: u16, red: u8, green: u8, blue: u8, alpha: u8) {
    vdu!(23, 27, 2, width; height; red, green, blue, alpha)
}

/// Draws the selected bitmap with its top left at pixel `x`, `y` (VDU 23, 27, 3, x; y;).
/// [`plot_bitmap`](super::plot_bitmap) draws it at graphics coordinates.
pub fn draw(x: i16, y: i16) {
    vdu!(23, 27, 3, x; y;)
}

/// Selects the bitmap in buffer `id` for the other commands (VDU 23, 27, &20, id;).
pub fn select_buffer(id: u16) {
    vdu!(23, 27, 0x20, id;)
}

/// Makes the selected buffer's data a `width` x `height` bitmap in `format` ([`format`])
/// (VDU 23, 27, &21, w; h; format).
pub fn from_buffer(width: u16, height: u16, format: u8) {
    vdu!(23, 27, 0x21, width; height; format)
}
