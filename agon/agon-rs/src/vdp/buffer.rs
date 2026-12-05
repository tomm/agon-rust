//! Buffered commands (VDU 23, 0, &A0, id; command, ...): numbered buffers (0-65534) in the
//! VDP's memory, each a list of blocks, that hold data (bitmaps, samples, fonts) or VDU
//! commands to run later. Buffer 65535 means "the current buffer" in commands run from a
//! buffer. See the VDP documentation's buffered commands API for what each command does.

use super::{send, vdu};

/// Operations of [`adjust`]: one of the operations, plus flags.
pub mod adjust_op {
    pub const NOT: u8 = 0;
    pub const NEGATE: u8 = 1;
    pub const SET: u8 = 2;
    pub const ADD: u8 = 3;
    pub const ADD_WITH_CARRY: u8 = 4;
    pub const AND: u8 = 5;
    pub const OR: u8 = 6;
    pub const XOR: u8 = 7;
    /// Flag: offsets are 24-bit, with an optional block number (as [`jump_offset`](super::jump_offset)'s).
    pub const ADVANCED_OFFSETS: u8 = 0x10;
    /// Flag: the operand is read from a buffer (buffer ID; offset).
    pub const BUFFER_VALUE: u8 = 0x20;
    /// Flag: adjust `count` values from the offset on (a count follows the offset).
    pub const MULTIPLE_TARGETS: u8 = 0x40;
    /// Flag: use `count` operand values.
    pub const MULTIPLE_OPERANDS: u8 = 0x80;
}

/// Conditions of the conditional calls and jumps: one of the conditions, plus flags.
pub mod condition {
    /// The value is non-zero.
    pub const NON_ZERO: u8 = 0;
    /// The value is zero.
    pub const ZERO: u8 = 1;
    pub const EQUAL: u8 = 2;
    pub const NOT_EQUAL: u8 = 3;
    pub const LESS: u8 = 4;
    pub const GREATER: u8 = 5;
    pub const LESS_OR_EQUAL: u8 = 6;
    pub const GREATER_OR_EQUAL: u8 = 7;
    /// Both the value and the operand are non-zero.
    pub const AND: u8 = 8;
    /// The value or the operand is non-zero.
    pub const OR: u8 = 9;
    /// Flag: offsets are 24-bit, with an optional block number.
    pub const ADVANCED_OFFSETS: u8 = 0x10;
    /// Flag: the operand is read from a buffer (buffer ID; offset).
    pub const BUFFER_VALUE: u8 = 0x20;
    /// Flag: the value checked is VDP variable `check_id` ([`set_variable`](crate::vdp::set_variable))
    /// rather than a byte of a buffer; there is no offset.
    pub const VARIABLE: u8 = 0x40;
    /// Flag: compare 16-bit values.
    pub const WORD: u8 = 0x80;
}

/// Options of [`reverse_data`]: a value size, plus flags.
pub mod reverse {
    /// Values are 16-bit.
    pub const VALUES_16_BIT: u8 = 1;
    /// Values are 32-bit.
    pub const VALUES_32_BIT: u8 = 2;
    /// Values are `value_size` bytes.
    pub const VALUE_SIZE: u8 = 3;
    /// Reverse within chunks of `chunk_size` bytes.
    pub const CHUNKED: u8 = 4;
    /// Reverse the order of the blocks too.
    pub const BLOCKS: u8 = 8;
}

/// Sends a list of buffer IDs, ending it with 65535.
fn send_ids(ids: &[u16]) {
    for &id in ids {
        send(&id.to_le_bytes());
    }
    send(&[0xFF, 0xFF]);
}

/// Sends an offset: 16-bit, or with `advanced` as [`send_offset`] does.
fn send_offset_as(advanced: bool, offset: u32, block: Option<u16>) {
    if advanced {
        send_offset(offset, block)
    } else {
        send(&(offset as u16).to_le_bytes())
    }
}

/// Sends a 23-bit offset, with bit 23 set and the block number after it if there is one.
fn send_offset(offset: u32, block: Option<u16>) {
    let high = (offset >> 16) as u8 & 0x7F;
    match block {
        None => vdu!(offset; high),
        Some(b) => vdu!(offset; high | 0x80, b;),
    }
}

/// Appends `data` to buffer `id` as a new block (command 0), or as several blocks of at
/// most 65535 bytes if it is longer.
pub fn write_block(id: u16, data: &[u8]) {
    if data.is_empty() {
        write_block_start(id, 0);
    }
    for chunk in data.chunks(u16::MAX as usize) {
        write_block_start(id, chunk.len() as u16);
        crate::write(chunk);
    }
}

/// Starts appending a `len`-byte block to buffer `id` (command 0): the VDP takes the next
/// `len` bytes sent as its contents, e.g. through [`write`](crate::write) in pieces.
pub fn write_block_start(id: u16, len: u16) {
    vdu!(23, 0, 0xA0, id; 0, len;)
}

/// Runs the VDU commands in buffer `id` (command 1).
pub fn call(id: u16) {
    vdu!(23, 0, 0xA0, id; 1)
}

/// Clears buffer `id` (command 2), or all buffers if it is 65535.
pub fn clear(id: u16) {
    vdu!(23, 0, 0xA0, id; 2)
}

/// Makes buffer `id` a single `len`-byte block of zeros (command 3).
pub fn create(id: u16, len: u16) {
    vdu!(23, 0, 0xA0, id; 3, len;)
}

/// Sends the VDP's replies (normally to MOS) to buffer `id` instead, a writable one made
/// with [`create`]; 0 sends them to MOS again, 65535 discards them (command 4).
pub fn set_output_stream(id: u16) {
    vdu!(23, 0, 0xA0, id; 4)
}

/// Starts adjusting buffer `id`'s contents at `offset` (command 5) with operation `op`
/// ([`adjust_op`]). The offset is 16-bit, or with
/// [`ADVANCED_OFFSETS`](adjust_op::ADVANCED_OFFSETS) 23-bit and in block `block` if given.
/// The rest of the command follows: the count with
/// [`MULTIPLE_TARGETS`](adjust_op::MULTIPLE_TARGETS) or
/// [`MULTIPLE_OPERANDS`](adjust_op::MULTIPLE_OPERANDS) (a word, 24-bit with advanced
/// offsets), then the operand, none for NOT and NEGATE (bytes, or with
/// [`BUFFER_VALUE`](adjust_op::BUFFER_VALUE) a buffer ID and offset); send it with
/// [`write`](crate::write).
pub fn adjust(id: u16, op: u8, offset: u32, block: Option<u16>) {
    vdu!(23, 0, 0xA0, id; 5, op);
    send_offset_as(op & adjust_op::ADVANCED_OFFSETS != 0, offset, block)
}

/// What the conditional commands check: [`call_conditional`], [`jump_conditional`],
/// [`call_offset_conditional`], [`jump_offset_conditional`]. Conditions other than
/// [`NON_ZERO`](condition::NON_ZERO) and [`ZERO`](condition::ZERO) take an operand, which
/// must follow the command (a byte or word, or with
/// [`BUFFER_VALUE`](condition::BUFFER_VALUE) a buffer ID and offset); send it with
/// [`write`](crate::write).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Condition {
    /// The condition ([`condition`]), with its flags.
    pub op: u8,
    /// The buffer to check, or with [`VARIABLE`](condition::VARIABLE) the VDP variable.
    pub id: u16,
    /// Where in the buffer: 16-bit, or with [`ADVANCED_OFFSETS`](condition::ADVANCED_OFFSETS)
    /// 23-bit, in block `block` if that is given.
    pub offset: u32,
    pub block: Option<u16>,
}

impl Condition {
    /// Checks the byte at `offset` of buffer `id` with `op`.
    pub const fn new(op: u8, id: u16, offset: u16) -> Condition {
        Condition { op, id, offset: offset as u32, block: None }
    }

    fn send(&self) {
        vdu!(self.op, self.id;);
        if self.op & condition::VARIABLE == 0 {
            send_offset_as(self.op & condition::ADVANCED_OFFSETS != 0, self.offset, self.block)
        }
    }
}

/// Calls buffer `id` if `condition` holds (command 6).
pub fn call_conditional(id: u16, condition: &Condition) {
    vdu!(23, 0, 0xA0, id; 6);
    condition.send()
}

/// Jumps to buffer `id` (command 7): from a buffer, runs it instead of the rest of the
/// current one.
pub fn jump(id: u16) {
    vdu!(23, 0, 0xA0, id; 7)
}

/// Jumps to buffer `id` if `condition` holds (command 8).
pub fn jump_conditional(id: u16, condition: &Condition) {
    vdu!(23, 0, 0xA0, id; 8);
    condition.send()
}

/// Jumps to byte `offset` (up to 2^23 - 1) of buffer `id`, or of its block `block` (command 9).
pub fn jump_offset(id: u16, offset: u32, block: Option<u16>) {
    vdu!(23, 0, 0xA0, id; 9);
    send_offset(offset, block)
}

/// Jumps to an offset, as [`jump_offset`], if `condition` holds (command 10).
pub fn jump_offset_conditional(id: u16, offset: u32, block: Option<u16>, condition: &Condition) {
    vdu!(23, 0, 0xA0, id; 10);
    send_offset(offset, block);
    condition.send()
}

/// Calls buffer `id` from byte `offset` (up to 2^23 - 1), or from that offset in its block `block`
/// (command 11).
pub fn call_offset(id: u16, offset: u32, block: Option<u16>) {
    vdu!(23, 0, 0xA0, id; 11);
    send_offset(offset, block)
}

/// Calls from an offset, as [`call_offset`], if `condition` holds (command 12).
pub fn call_offset_conditional(id: u16, offset: u32, block: Option<u16>, condition: &Condition) {
    vdu!(23, 0, 0xA0, id; 12);
    send_offset(offset, block);
    condition.send()
}

/// Replaces buffer `target` with copies of the blocks of buffers `sources` (command 13).
pub fn copy(target: u16, sources: &[u16]) {
    vdu!(23, 0, 0xA0, target; 13);
    send_ids(sources)
}

/// Joins buffer `id`'s blocks into one (command 14).
pub fn consolidate(id: u16) {
    vdu!(23, 0, 0xA0, id; 14)
}

/// Splits buffer `id` into blocks of `block_size` bytes (command 15).
pub fn split(id: u16, block_size: u16) {
    vdu!(23, 0, 0xA0, id; 15, block_size;)
}

/// Splits buffer `id` into blocks of `block_size` bytes and spreads them across buffers
/// `targets` in turn (command 16).
pub fn split_into(id: u16, block_size: u16, targets: &[u16]) {
    vdu!(23, 0, 0xA0, id; 16, block_size;);
    send_ids(targets)
}

/// Splits buffer `id` into blocks of `block_size` bytes, into buffers `target`, `target` + 1,
/// ... (command 17).
pub fn split_from(id: u16, block_size: u16, target: u16) {
    vdu!(23, 0, 0xA0, id; 17, block_size; target;)
}

/// Splits buffer `id`, rows of `width` bytes, into `count` blocks of columns (command 18).
pub fn split_by_width(id: u16, width: u16, count: u16) {
    vdu!(23, 0, 0xA0, id; 18, width; count;)
}

/// Splits buffer `id` by width (as [`split_by_width`]) across buffers `targets` (command 19).
pub fn split_by_width_into(id: u16, width: u16, targets: &[u16]) {
    vdu!(23, 0, 0xA0, id; 19, width;);
    send_ids(targets)
}

/// Splits buffer `id` by width into `count` blocks, into buffers `target`, `target` + 1, ...
/// (command 20).
pub fn split_by_width_from(id: u16, width: u16, count: u16, target: u16) {
    vdu!(23, 0, 0xA0, id; 20, width; count; target;)
}

/// Spreads buffer `id`'s blocks across buffers `targets` (command 21).
pub fn spread_into(id: u16, targets: &[u16]) {
    vdu!(23, 0, 0xA0, id; 21);
    send_ids(targets)
}

/// Spreads buffer `id`'s blocks across buffers `target`, `target` + 1, ... (command 22).
pub fn spread_from(id: u16, target: u16) {
    vdu!(23, 0, 0xA0, id; 22, target;)
}

/// Reverses the order of buffer `id`'s blocks (command 23).
pub fn reverse_blocks(id: u16) {
    vdu!(23, 0, 0xA0, id; 23)
}

/// Reverses the data in buffer `id`'s blocks (command 24); `options` ([`reverse`]) says how.
/// `value_size` is sent with [`reverse::VALUE_SIZE`] and `chunk_size` with
/// [`reverse::CHUNKED`]; otherwise they are ignored.
pub fn reverse_data(id: u16, options: u8, value_size: u16, chunk_size: u16) {
    vdu!(23, 0, 0xA0, id; 24, options);
    if options & reverse::VALUE_SIZE == reverse::VALUE_SIZE {
        send(&value_size.to_le_bytes());
    }
    if options & reverse::CHUNKED != 0 {
        send(&chunk_size.to_le_bytes());
    }
}

/// Replaces buffer `target` with the blocks of buffers `sources`, shared rather than copied
/// (command 25).
pub fn copy_by_reference(target: u16, sources: &[u16]) {
    vdu!(23, 0, 0xA0, target; 25);
    send_ids(sources)
}

/// Replaces buffer `target` with copies of the blocks of buffers `sources`, joined into one
/// (command 26).
pub fn copy_and_consolidate(target: u16, sources: &[u16]) {
    vdu!(23, 0, 0xA0, target; 26);
    send_ids(sources)
}

/// Compresses buffer `source` into buffer `target` (command 64).
pub fn compress(target: u16, source: u16) {
    vdu!(23, 0, 0xA0, target; 64, source;)
}

/// Decompresses buffer `source` into buffer `target` (command 65).
pub fn decompress(target: u16, source: u16) {
    vdu!(23, 0, 0xA0, target; 65, source;)
}
