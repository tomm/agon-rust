//! A tour of `agon::vdp`: screen modes and readback, text and graphics colours, shapes,
//! bitmaps from buffers, a sprite (animated through an `AsyncVdpWriter`, a frame per
//! commit), sound. Needs a real VDP (the Agon, or
//! fab-agon-emulator): agon-cli-emulator has none, so the readbacks report "no reply" and
//! nothing is drawn. Press a key at each "[key]" to go on.

#![no_std]
#![no_main]

use agon::vdp::{AsyncVdpWriter, SyncVdpWriter, VdpWriter, audio, bitmap, colour, gcol};
use agon::{getkey, println};

/// The bitmap and sprite's buffer.
const BALL: u16 = 0x1000;

fn pause() {
    println!("[key]");
    getkey();
}

/// Text: mode, colours, cursor and screen readback.
fn text(vdp: &mut SyncVdpWriter) {
    vdp.mode(8);
    match vdp.mode_info() {
        Some(m) => println!(
            "mode {}: {}x{} pixels, {}x{} characters, {} colours",
            m.mode, m.width, m.height, m.columns, m.rows, m.colours
        ),
        None => println!("mode_info: no reply (no VDP?)"),
    }
    vdp.set_text_colour(colour::BRIGHT_YELLOW);
    vdp.set_text_bg_colour(colour::BLUE);
    println!("yellow on blue");
    vdp.set_text_colour(colour::BRIGHT_WHITE);
    vdp.set_text_bg_colour(colour::BLACK);
    vdp.cursor_tab(10, 5);
    agon::write(b"at column 10, row 5");
    match vdp.text_cursor() {
        Some((x, y)) => println!(" -> cursor now at {x}, {y}"),
        None => println!(" -> text_cursor: no reply"),
    }
    match vdp.char_at(10, 5) {
        Some(c) => println!("char_at(10, 5) = {:?}", c as char),
        None => println!("char_at: no reply"),
    }
    match vdp.palette_entry(colour::RED) {
        Some(c) => println!("colour 1 is #{:02x}{:02x}{:02x}", c.red, c.green, c.blue),
        None => println!("palette_entry: no reply"),
    }
    pause();
}

/// Graphics: shapes in logical coordinates (1280 x 1024, origin bottom left).
fn shapes(vdp: &mut SyncVdpWriter) {
    vdp.clear_screen();
    vdp.set_graphics_colour(gcol::COLOUR, colour::BRIGHT_RED);
    vdp.filled_rectangle(100, 600, 400, 900);
    vdp.set_graphics_colour(gcol::COLOUR, colour::BRIGHT_GREEN);
    vdp.circle(640, 750, 150);
    vdp.set_graphics_colour(gcol::COLOUR, colour::BRIGHT_BLUE);
    vdp.filled_triangle(900, 600, 1200, 600, 1050, 900);
    vdp.set_graphics_colour(gcol::COLOUR, colour::BRIGHT_YELLOW);
    vdp.set_line_thickness(3);
    vdp.line(100, 500, 1180, 500);
    vdp.set_line_thickness(1);
    vdp.set_graphics_colour(gcol::COLOUR, colour::BRIGHT_MAGENTA);
    vdp.fill_path(&[(200, 100), (400, 400), (600, 150), (500, 50)]);
    vdp.set_graphics_colour(gcol::COLOUR, colour::BRIGHT_CYAN);
    vdp.sector(900, 250, 1100, 250, 900, 450);
    match vdp.pixel(250, 750) {
        Some(c) => println!("pixel in the red square: #{:02x}{:02x}{:02x}", c.red, c.green, c.blue),
        None => println!("pixel: no reply"),
    }
    pause();
}

/// A 16 x 16 RGBA2222 ball: one byte per pixel, red in bits 0-1, ..., alpha in bits 6-7.
fn ball_pixels() -> [u8; 256] {
    let mut p = [0u8; 256];
    for y in 0..16i16 {
        for x in 0..16i16 {
            let (dx, dy) = (2 * x - 15, 2 * y - 15);
            let d = dx * dx + dy * dy;
            p[(y * 16 + x) as usize] = if d < 64 {
                0xFF // white
            } else if d < 225 {
                0xC0 | 0x03 // opaque red
            } else {
                0 // transparent
            };
        }
    }
    p
}

/// A bitmap from a buffer, drawn and made a sprite.
fn sprites(vdp: &mut SyncVdpWriter) {
    vdp.clear_screen();
    vdp.logical_coordinates(false);
    vdp.buffer().clear(BALL);
    vdp.buffer().write_block(BALL, &ball_pixels());
    vdp.bitmap().select_buffer(BALL);
    vdp.bitmap().from_buffer(16, 16, bitmap::format::RGBA2222);
    for i in 0..8 {
        vdp.bitmap().draw(20 + i * 24, 20);
    }
    vdp.sprite().create_from_buffers(0, BALL, 1);
    vdp.sprite().activate(1);
    vdp.sprite().move_to(0, 100);
    vdp.sprite().show();
    // Each frame's commands go to the VDP as one commit, sent from the UART interrupt while
    // the next frame is built (MOS 3.2).
    if let Some(mut frames) = AsyncVdpWriter::with_capacity(64) {
        for x in 0..200 {
            frames.sprite().move_to(x, 100 + (x % 40 - 20).abs());
            frames.sprite().refresh();
            frames.swap(); // waits for vertical sync in single-buffered modes
            frames.commit();
        }
    } // dropping it waits for the last frame to be sent
    pause();
    vdp.sprite().hide();
    vdp.sprite().refresh();
    vdp.sprite().reset_all();
    vdp.logical_coordinates(true);
}

/// Sound: a scale with an ADSR envelope, then a stepped frequency envelope.
fn sound(vdp: &mut SyncVdpWriter) {
    println!("sound");
    vdp.audio().volume_envelope_adsr(0, 20, 100, 128, 200);
    for f in [262, 294, 330, 349, 392, 440, 494, 523] {
        vdp.audio().play_note(0, 100, f, 150);
        while vdp.audio().status(0).is_some_and(|s| s & audio::status_bits::PLAYING != 0) {}
    }
    vdp.audio().volume_envelope_disable(0);
    vdp.audio().set_waveform(1, audio::waveform::TRIANGLE);
    vdp.audio().frequency_envelope_stepped(1, audio::frequency_envelope::REPEATS, 20, &[(10, 20), (-10, 20)]);
    vdp.audio().play_note(1, 100, 440, 2000);
    pause();
    vdp.audio().reset_channel(0);
    vdp.audio().reset_channel(1);
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> isize {
    let mut vdp = SyncVdpWriter;
    text(&mut vdp);
    shapes(&mut vdp);
    sprites(&mut vdp);
    sound(&mut vdp);
    vdp.mode(0);
    0
}
