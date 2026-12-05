//! Sound (VDU 23, 0, &85, channel, command, ...). Channels 0-2 are enabled at first (up
//! to 32 with [`enable_channel`]). Volumes are 0-127, frequencies in Hz, durations in
//! milliseconds (65535: until stopped).
//!
//! Samples are numbered -1 to -128 (sample n is buffer 64256 + (-n - 1)); the commands
//! that take a buffer ID instead reach any buffer. Sample data is 8-bit PCM, 16384 Hz unless
//! set otherwise.

use super::{pflag, request, send, sysvar, vdu};

/// Waveforms, for [`set_waveform`]; a sample number (-1 to -128, as a byte) plays a sample.
pub mod waveform {
    pub const SQUARE: u8 = 0;
    pub const TRIANGLE: u8 = 1;
    pub const SAWTOOTH: u8 = 2;
    pub const SINE: u8 = 3;
    pub const NOISE: u8 = 4;
    /// VIC-20 style noise.
    pub const VIC_NOISE: u8 = 5;
}

/// Sample formats, for [`create_sample_from_buffer`].
pub mod sample_format {
    pub const SIGNED_8: u8 = 0;
    pub const UNSIGNED_8: u8 = 1;
    /// Flag: the sample's frequency follows its playback frequency (it is tuneable).
    pub const TUNEABLE: u8 = 16;
}

/// Flags for [`frequency_envelope_stepped`].
pub mod frequency_envelope {
    /// Repeat the envelope while the note plays.
    pub const REPEATS: u8 = 1;
    /// Adjustments carry on from where the previous repeat ended.
    pub const CUMULATIVE: u8 = 2;
    /// Keep the frequency within 0-65535 rather than wrapping.
    pub const RESTRICT: u8 = 4;
}

/// Bits of [`status`].
pub mod status_bits {
    pub const ACTIVE: u8 = 1;
    pub const PLAYING: u8 = 2;
    /// Playing until stopped.
    pub const INDEFINITE: u8 = 4;
    pub const HAS_VOLUME_ENVELOPE: u8 = 8;
    pub const HAS_FREQUENCY_ENVELOPE: u8 = 16;
}

/// Plays a note on `channel` (command 0). The VDP replies whether it could (MOS puts that
/// in [`SysVars::audio_success`](crate::SysVars::audio_success)).
pub fn play_note(channel: u8, volume: u8, frequency: u16, duration: u16) {
    vdu!(23, 0, 0x85, channel, 0, volume, frequency; duration;)
}

/// Plays `channel`'s sample at its own frequency, for its length (command 0 with frequency
/// and duration 0).
pub fn play_sample(channel: u8, volume: u8) {
    vdu!(23, 0, 0x85, channel, 0, volume, 0; 0;)
}

/// `channel`'s status ([`status_bits`]) (command 1).
pub fn status(channel: u8) -> Option<u8> {
    let sv = request(pflag::AUDIO, &[23, 0, 0x85, channel, 1])?;
    Some(sysvar!(sv, audio_success))
}

/// Sets `channel`'s volume (command 2).
pub fn set_volume(channel: u8, volume: u8) {
    vdu!(23, 0, 0x85, channel, 2, volume)
}

/// Sets `channel`'s frequency (command 3).
pub fn set_frequency(channel: u8, frequency: u16) {
    vdu!(23, 0, 0x85, channel, 3, frequency;)
}

/// Sets `channel`'s waveform ([`waveform`], or a sample number as a byte) (command 4).
pub fn set_waveform(channel: u8, waveform: u8) {
    vdu!(23, 0, 0x85, channel, 4, waveform)
}

/// Makes `channel` play the sample in buffer `id` (command 4, waveform 8).
pub fn set_sample(channel: u8, id: u16) {
    vdu!(23, 0, 0x85, channel, 4, 8, id;)
}

/// Loads `data` (8-bit signed PCM) as sample `sample` (-1 to -128) (command 5, 0).
pub fn load_sample(sample: i8, data: &[u8]) {
    let len = data.len();
    vdu!(23, 0, 0x85, sample, 5, 0, len; len >> 16);
    crate::write(data)
}

/// Deletes sample `sample` (command 5, 1).
pub fn clear_sample(sample: i8) {
    vdu!(23, 0, 0x85, sample, 5, 1)
}

/// Makes the data in buffer `id` a sample in `format` ([`sample_format`]), played at
/// `sample_rate` Hz if given, else 16384 Hz (command 5, 2). `channel` is not used.
pub fn create_sample_from_buffer(channel: u8, id: u16, format: u8, sample_rate: Option<u16>) {
    match sample_rate {
        None => vdu!(23, 0, 0x85, channel, 5, 2, id; format),
        Some(rate) => vdu!(23, 0, 0x85, channel, 5, 2, id; format | 8, rate;),
    }
}

/// Sets the frequency sample `sample` plays at its own pitch, for tuneable samples
/// (command 5, 3).
pub fn set_sample_frequency(sample: i8, frequency: u16) {
    vdu!(23, 0, 0x85, sample, 5, 3, frequency;)
}

/// [`set_sample_frequency`] for the sample in buffer `id` (command 5, 4). `channel` is not
/// used.
pub fn set_buffer_frequency(channel: u8, id: u16, frequency: u16) {
    vdu!(23, 0, 0x85, channel, 5, 4, id; frequency;)
}

/// Sets where sample `sample`'s repeat starts, in samples (24-bit) (command 5, 5).
pub fn set_sample_repeat_start(sample: i8, start: u32) {
    vdu!(23, 0, 0x85, sample, 5, 5, start; start >> 16)
}

/// [`set_sample_repeat_start`] for the sample in buffer `id` (command 5, 6).
pub fn set_buffer_repeat_start(channel: u8, id: u16, start: u32) {
    vdu!(23, 0, 0x85, channel, 5, 6, id; start; start >> 16)
}

/// Sets how long sample `sample`'s repeat is, in samples (24-bit; 0 to the end) (command
/// 5, 7).
pub fn set_sample_repeat_length(sample: i8, length: u32) {
    vdu!(23, 0, 0x85, sample, 5, 7, length; length >> 16)
}

/// [`set_sample_repeat_length`] for the sample in buffer `id` (command 5, 8).
pub fn set_buffer_repeat_length(channel: u8, id: u16, length: u32) {
    vdu!(23, 0, 0x85, channel, 5, 8, id; length; length >> 16)
}

/// Removes `channel`'s volume envelope (command 6, 0).
pub fn volume_envelope_disable(channel: u8) {
    vdu!(23, 0, 0x85, channel, 6, 0)
}

/// Gives `channel` an ADSR volume envelope (command 6, 1): attack, decay and release in
/// milliseconds, sustain a level relative to the note's volume (0-255).
pub fn volume_envelope_adsr(channel: u8, attack: u16, decay: u16, sustain: u8, release: u16) {
    vdu!(23, 0, 0x85, channel, 6, 1, attack; decay; sustain, release;)
}

/// Gives `channel` a multi-phase ADSR volume envelope (command 6, 2): each phase a level
/// and a duration in milliseconds; the sustain phases repeat while the note lasts. At most
/// 255 phases of each kind are sent.
pub fn volume_envelope_multiphase(channel: u8, attack: &[(u8, u16)], sustain: &[(u8, u16)], release: &[(u8, u16)]) {
    vdu!(23, 0, 0x85, channel, 6, 2);
    for phases in [attack, sustain, release] {
        let phases = &phases[..phases.len().min(255)];
        send(&[phases.len() as u8]);
        for &(level, duration) in phases {
            vdu!(level, duration;);
        }
    }
}

/// Removes `channel`'s frequency envelope (command 7, 0).
pub fn frequency_envelope_disable(channel: u8) {
    vdu!(23, 0, 0x85, channel, 7, 0)
}

/// Gives `channel` a stepped frequency envelope (command 7, 1): each phase an adjustment
/// per step and a number of steps, steps of `step_length` milliseconds; `control` is
/// [`frequency_envelope`] flags. At most 255 phases are sent.
pub fn frequency_envelope_stepped(channel: u8, control: u8, step_length: u16, phases: &[(i16, u16)]) {
    let phases = &phases[..phases.len().min(255)];
    vdu!(23, 0, 0x85, channel, 7, 1, phases.len(), control, step_length;);
    for &(adjustment, steps) in phases {
        vdu!(adjustment; steps;);
    }
}

/// Enables `channel` (command 8).
pub fn enable_channel(channel: u8) {
    vdu!(23, 0, 0x85, channel, 8)
}

/// Disables `channel` (command 9).
pub fn disable_channel(channel: u8) {
    vdu!(23, 0, 0x85, channel, 9)
}

/// Resets `channel` to its defaults (command 10).
pub fn reset_channel(channel: u8) {
    vdu!(23, 0, 0x85, channel, 10)
}

/// Moves `channel`'s sample playback to `position` (24-bit, in samples) (command 11).
pub fn seek(channel: u8, position: u32) {
    vdu!(23, 0, 0x85, channel, 11, position; position >> 16)
}

/// Sets how long `channel`'s current note plays on, in milliseconds (24-bit; 0xFFFFFF:
/// until stopped) (command 12).
pub fn set_duration(channel: u8, duration: u32) {
    vdu!(23, 0, 0x85, channel, 12, duration; duration >> 16)
}

/// Sets `channel`'s sample rate (command 13).
pub fn set_sample_rate(channel: u8, rate: u16) {
    vdu!(23, 0, 0x85, channel, 13, rate;)
}

/// Sets a parameter of `channel`'s waveform (command 14), e.g. 0 the square wave's duty
/// cycle; parameters with bit 7 set take a 16-bit value, the others a byte.
pub fn set_waveform_parameter(channel: u8, parameter: u8, value: u16) {
    if parameter & 0x80 != 0 {
        vdu!(23, 0, 0x85, channel, 14, parameter, value;)
    } else {
        vdu!(23, 0, 0x85, channel, 14, parameter, value)
    }
}
