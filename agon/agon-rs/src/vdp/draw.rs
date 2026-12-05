//! PLOT (VDU 25) and the shapes AgonDev draws with it. Re-exported from [`vdp`](super).

use super::vdu;

/// PLOT codes, for [`plot`](super::plot): a shape plus a mode, e.g.
/// `plot::CIRCLE | plot::ABS_FG`.
pub mod plot {
    /// Mode: move the graphics cursor by x, y.
    pub const MOVE_REL: u8 = 0;
    /// Mode: draw relative to the graphics cursor, in the foreground colour.
    pub const REL_FG: u8 = 1;
    /// Mode: draw relative, inverting.
    pub const REL_INVERT: u8 = 2;
    /// Mode: draw relative, in the background colour.
    pub const REL_BG: u8 = 3;
    /// Mode: move the graphics cursor to x, y.
    pub const MOVE_ABS: u8 = 4;
    /// Mode: draw to x, y, in the foreground colour.
    pub const ABS_FG: u8 = 5;
    /// Mode: draw to x, y, inverting.
    pub const ABS_INVERT: u8 = 6;
    /// Mode: draw to x, y, in the background colour.
    pub const ABS_BG: u8 = 7;

    /// Shape: solid line from the graphics cursor.
    pub const LINE: u8 = 0x00;
    /// Shape: solid line, last point omitted.
    pub const LINE_NO_LAST: u8 = 0x08;
    /// Shape: dot-dash line (see [`set_dotdash_pattern`](crate::vdp::set_dotdash_pattern)).
    pub const DOTDASH: u8 = 0x10;
    /// Shape: dot-dash line, last point omitted.
    pub const DOTDASH_NO_LAST: u8 = 0x18;
    /// Shape: solid line, first point omitted.
    pub const LINE_NO_FIRST: u8 = 0x20;
    /// Shape: solid line, both end points omitted.
    pub const LINE_NO_ENDS: u8 = 0x28;
    /// Shape: dot-dash line, first point omitted.
    pub const DOTDASH_NO_FIRST: u8 = 0x30;
    /// Shape: dot-dash line, both end points omitted.
    pub const DOTDASH_NO_ENDS: u8 = 0x38;
    /// Shape: a point.
    pub const POINT: u8 = 0x40;
    /// Shape: horizontal line fill left and right to non-background.
    pub const FILL_LR_TO_NON_BG: u8 = 0x48;
    /// Shape: filled triangle with the last two graphics cursor positions.
    pub const TRIANGLE: u8 = 0x50;
    /// Shape: horizontal line fill right to background.
    pub const FILL_R_TO_BG: u8 = 0x58;
    /// Shape: filled rectangle with the graphics cursor as the opposite corner.
    pub const RECTANGLE: u8 = 0x60;
    /// Shape: horizontal line fill left and right to foreground.
    pub const FILL_LR_TO_FG: u8 = 0x68;
    /// Shape: filled parallelogram with the last two graphics cursor positions.
    pub const PARALLELOGRAM: u8 = 0x70;
    /// Shape: horizontal line fill right to non-foreground.
    pub const FILL_R_TO_NON_FG: u8 = 0x78;
    /// Shape: flood fill to non-background.
    pub const FLOOD_TO_NON_BG: u8 = 0x80;
    /// Shape: flood fill to foreground.
    pub const FLOOD_TO_FG: u8 = 0x88;
    /// Shape: circle outline, centred on the graphics cursor, through x, y.
    pub const CIRCLE: u8 = 0x90;
    /// Shape: filled circle.
    pub const FILLED_CIRCLE: u8 = 0x98;
    /// Shape: arc, centre two positions back, from the last position to x, y.
    pub const ARC: u8 = 0xA0;
    /// Shape: filled segment, as [`ARC`].
    pub const SEGMENT: u8 = 0xA8;
    /// Shape: filled sector, as [`ARC`].
    pub const SECTOR: u8 = 0xB0;
    /// Shape: move (mode 1 or 5) or copy (mode 3 or 7) the rectangle between the last two
    /// graphics cursor positions to x, y (bottom left).
    pub const BLOCK: u8 = 0xB8;
    /// Shape: ellipse outline.
    pub const ELLIPSE: u8 = 0xC0;
    /// Shape: filled ellipse.
    pub const FILLED_ELLIPSE: u8 = 0xC8;
    /// Shape: filled path: a triangle with the last two graphics cursor positions, each
    /// further point adding one more.
    pub const PATH: u8 = 0xD8;
    /// Shape: the selected bitmap, at x, y.
    pub const BITMAP: u8 = 0xE8;
}

/// PLOT `code` at `x`, `y` (VDU 25, code, x; y;): see [`plot`](mod@plot).
pub fn plot(code: u8, x: i16, y: i16) {
    vdu!(25, code, x; y;)
}

/// Moves the graphics cursor to `x`, `y`.
pub fn move_to(x: i16, y: i16) {
    plot(plot::MOVE_ABS, x, y)
}

/// Draws a line from the graphics cursor to `x`, `y`.
pub fn line_to(x: i16, y: i16) {
    plot(plot::LINE | plot::ABS_FG, x, y)
}

/// Draws a line from `x1`, `y1` to `x2`, `y2`.
pub fn line(x1: i16, y1: i16, x2: i16, y2: i16) {
    move_to(x1, y1);
    line_to(x2, y2)
}

/// Draws a dot-dash line from the graphics cursor to `x`, `y`.
pub fn dotdash_line_to(x: i16, y: i16) {
    plot(plot::DOTDASH | plot::ABS_FG, x, y)
}

/// Draws a dot-dash line from `x1`, `y1` to `x2`, `y2`.
pub fn dotdash_line(x1: i16, y1: i16, x2: i16, y2: i16) {
    move_to(x1, y1);
    dotdash_line_to(x2, y2)
}

/// Plots a point at `x`, `y`.
pub fn point(x: i16, y: i16) {
    plot(plot::POINT | plot::ABS_FG, x, y)
}

/// Fills the horizontal line through `x`, `y` left and right up to non-background.
pub fn line_fill_leftright_to_nonbg(x: i16, y: i16) {
    plot(plot::FILL_LR_TO_NON_BG | plot::ABS_FG, x, y)
}

/// Fills the horizontal line through `x`, `y` left and right up to the foreground colour.
pub fn line_fill_leftright_to_fg(x: i16, y: i16) {
    plot(plot::FILL_LR_TO_FG | plot::ABS_FG, x, y)
}

/// Fills the horizontal line from `x`, `y` right up to the background colour.
pub fn line_fill_right_to_bg(x: i16, y: i16) {
    plot(plot::FILL_R_TO_BG | plot::ABS_FG, x, y)
}

/// Fills the horizontal line from `x`, `y` right up to non-foreground.
pub fn line_fill_right_to_nonfg(x: i16, y: i16) {
    plot(plot::FILL_R_TO_NON_FG | plot::ABS_FG, x, y)
}

/// Draws a triangle outline.
pub fn triangle(x1: i16, y1: i16, x2: i16, y2: i16, x3: i16, y3: i16) {
    move_to(x1, y1);
    line_to(x2, y2);
    line_to(x3, y3);
    line_to(x1, y1)
}

/// Draws a filled triangle.
pub fn filled_triangle(x1: i16, y1: i16, x2: i16, y2: i16, x3: i16, y3: i16) {
    move_to(x1, y1);
    move_to(x2, y2);
    plot(plot::TRIANGLE | plot::ABS_FG, x3, y3)
}

/// Draws a circle outline centred on `x`, `y`.
pub fn circle(x: i16, y: i16, radius: i16) {
    plot(plot::CIRCLE | plot::MOVE_ABS, x, y);
    plot(plot::CIRCLE | plot::REL_FG, radius, 0)
}

/// Draws a filled circle centred on `x`, `y`.
pub fn filled_circle(x: i16, y: i16, radius: i16) {
    plot(plot::FILLED_CIRCLE | plot::MOVE_ABS, x, y);
    plot(plot::FILLED_CIRCLE | plot::REL_FG, radius, 0)
}

/// Draws an arc of the circle centred on `cx`, `cy` through `x1`, `y1`, anticlockwise from
/// there to the line through `x2`, `y2`.
pub fn arc(cx: i16, cy: i16, x1: i16, y1: i16, x2: i16, y2: i16) {
    move_to(cx, cy);
    move_to(x1, y1);
    plot(plot::ARC | plot::ABS_FG, x2, y2)
}

/// Draws a filled segment (the arc and its chord), as [`arc`].
pub fn segment(cx: i16, cy: i16, x1: i16, y1: i16, x2: i16, y2: i16) {
    move_to(cx, cy);
    move_to(x1, y1);
    plot(plot::SEGMENT | plot::ABS_FG, x2, y2)
}

/// Draws a filled sector (the arc and the centre), as [`arc`].
pub fn sector(cx: i16, cy: i16, x1: i16, y1: i16, x2: i16, y2: i16) {
    move_to(cx, cy);
    move_to(x1, y1);
    plot(plot::SECTOR | plot::ABS_FG, x2, y2)
}

/// Draws a rectangle outline with opposite corners `x1`, `y1` and `x2`, `y2`.
pub fn rectangle(x1: i16, y1: i16, x2: i16, y2: i16) {
    move_to(x1, y1);
    line_to(x2, y1);
    line_to(x2, y2);
    line_to(x1, y2);
    line_to(x1, y1)
}

/// Draws a filled rectangle with opposite corners `x1`, `y1` and `x2`, `y2`.
pub fn filled_rectangle(x1: i16, y1: i16, x2: i16, y2: i16) {
    move_to(x1, y1);
    plot(plot::RECTANGLE | plot::ABS_FG, x2, y2)
}

/// Draws a parallelogram outline through three consecutive corners; the VDP's filled one
/// takes the same points.
pub fn parallelogram(x1: i16, y1: i16, x2: i16, y2: i16, x3: i16, y3: i16) {
    move_to(x1, y1);
    line_to(x2, y2);
    line_to(x3, y3);
    line_to(x1.wrapping_add(x3.wrapping_sub(x2)), y1.wrapping_add(y3.wrapping_sub(y2)));
    line_to(x1, y1)
}

/// Draws a filled parallelogram through three consecutive corners.
pub fn filled_parallelogram(x1: i16, y1: i16, x2: i16, y2: i16, x3: i16, y3: i16) {
    move_to(x1, y1);
    move_to(x2, y2);
    plot(plot::PARALLELOGRAM | plot::ABS_FG, x3, y3)
}

/// Copies the rectangle between `x1`, `y1` and `x2`, `y2` to bottom left `x`, `y`.
pub fn copy_rectangle(x1: i16, y1: i16, x2: i16, y2: i16, x: i16, y: i16) {
    move_to(x1, y1);
    move_to(x2, y2);
    plot(plot::BLOCK | plot::ABS_BG, x, y)
}

/// Moves the rectangle between `x1`, `y1` and `x2`, `y2` to bottom left `x`, `y`, filling
/// where it was with the background colour.
pub fn move_rectangle(x1: i16, y1: i16, x2: i16, y2: i16, x: i16, y: i16) {
    move_to(x1, y1);
    move_to(x2, y2);
    plot(plot::BLOCK | plot::ABS_FG, x, y)
}

/// Fills the polygon through `points` (at least three; does nothing with fewer).
pub fn fill_path(points: &[(i16, i16)]) {
    let [(x1, y1), (x2, y2), rest @ ..] = points else { return };
    if rest.is_empty() {
        return;
    }
    move_to(*x1, *y1);
    move_to(*x2, *y2);
    for &(x, y) in rest {
        plot(plot::PATH | plot::ABS_FG, x, y);
    }
}

/// Plots the selected bitmap ([`bitmap::select`](super::bitmap::select)) at `x`, `y`, in
/// graphics coordinates (bitmap's bottom left).
pub fn plot_bitmap(x: i16, y: i16) {
    plot(plot::BITMAP | plot::ABS_FG, x, y)
}
