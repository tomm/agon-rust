//! The heap: memory from the end of `.bss` (`agon_heap_start`, from the linker script) up
//! towards the stack, handed out first-fit from a list of free blocks kept in address order.
//! Each block starts with its size (header included); a free block also holds the next free
//! block's address. Freeing merges a block with free neighbours, and gives memory at the top
//! back. The heap grows only up to `stack_reserve` bytes below the stack pointer at the time.

use core::mem::size_of;
use core::ptr::{self, null_mut};

unsafe extern "C" {
    static agon_heap_start: u8;
    static agon_heap_end: u8;
}

/// The header before each block's data: its size.
const HDR: usize = size_of::<usize>();
/// The smallest block: a free block holds its size and the next free block's address.
const MIN: usize = size_of::<Free>();

#[repr(C)]
struct Free {
    size: usize,
    next: *mut Free,
}

/// Free blocks, in address order.
static mut FREE: *mut Free = null_mut();
/// The end of the heap; 0 until the first allocation (`.bss` is cleared at start-up).
static mut BRK: usize = 0;
static mut STACK_RESERVE: usize = 4096;

pub fn stack_reserve() -> usize {
    unsafe { (&raw const STACK_RESERVE).read() }
}

pub fn set_stack_reserve(bytes: usize) {
    unsafe { (&raw mut STACK_RESERVE).write(bytes) }
}

/// Moves the end of the heap up by `n` bytes; returns the old end.
#[inline(never)]
unsafe fn grow(n: usize) -> Option<usize> {
    let marker = 0u8;
    let sp = core::hint::black_box(&raw const marker) as usize;
    let limit = (&raw const agon_heap_end as usize).min(sp.saturating_sub(stack_reserve()));
    let old = unsafe { BRK };
    let new = old.checked_add(n)?;
    if new > limit {
        return None;
    }
    unsafe { BRK = new };
    Some(old)
}

/// The block size for `size` bytes of data.
fn block_size(size: usize) -> Option<usize> {
    size.checked_add(HDR).map(|n| n.max(MIN))
}

unsafe fn end(b: *mut Free) -> usize {
    b as usize + unsafe { (*b).size }
}

/// Allocates `size` bytes (byte-aligned), or returns null.
pub unsafe fn alloc(size: usize) -> *mut u8 {
    unsafe {
        if BRK == 0 {
            BRK = (&raw const agon_heap_start) as usize;
        }
        let Some(need) = block_size(size) else { return null_mut() };
        let mut link: *mut *mut Free = &raw mut FREE;
        let mut last: *mut Free = null_mut();
        let mut last_link = link;
        while !(*link).is_null() {
            let b = *link;
            if (*b).size >= need {
                take(link, b, need);
                return (b as *mut u8).add(HDR);
            }
            last_link = link;
            last = b;
            link = &raw mut (*b).next;
        }
        // Nothing fits: extend the last free block if it ends the heap, else add a block.
        let b = if !last.is_null() && end(last) == BRK {
            if grow(need - (*last).size).is_none() {
                return null_mut();
            }
            *last_link = null_mut();
            last
        } else {
            match grow(need) {
                Some(at) => at as *mut Free,
                None => return null_mut(),
            }
        };
        (*b).size = need;
        (b as *mut u8).add(HDR)
    }
}

/// Takes `need` bytes from the start of free block `b`, which `*link` points to: the rest,
/// if big enough for a block, stays free in its place. Returns the bytes taken.
unsafe fn take(link: *mut *mut Free, b: *mut Free, need: usize) -> usize {
    unsafe {
        let rest = (*b).size - need;
        if rest >= MIN {
            let r = (b as *mut u8).add(need) as *mut Free;
            (*r).size = rest;
            (*r).next = (*b).next;
            *link = r;
            (*b).size = need;
        } else {
            *link = (*b).next;
        }
        (*b).size
    }
}

/// Frees the block whose data starts at `p`.
pub unsafe fn free(p: *mut u8) {
    unsafe {
        let b = p.sub(HDR) as *mut Free;
        let mut link: *mut *mut Free = &raw mut FREE;
        let mut prev: *mut Free = null_mut();
        let mut prev_link = link;
        while !(*link).is_null() && (*link as usize) < b as usize {
            prev_link = link;
            prev = *link;
            link = &raw mut (*prev).next;
        }
        let next = *link;
        if !next.is_null() && end(b) == next as usize {
            (*b).size += (*next).size;
            (*b).next = (*next).next;
        } else {
            (*b).next = next;
        }
        let (b, link) = if !prev.is_null() && end(prev) == b as usize {
            (*prev).size += (*b).size;
            (*prev).next = (*b).next;
            (prev, prev_link)
        } else {
            *link = b;
            (b, link)
        };
        // The last block, at the top of the heap: give it back.
        if end(b) == BRK {
            BRK = b as usize;
            *link = null_mut();
        }
    }
}

/// Resizes the block whose data starts at `p` to `size` bytes, in place if it can, and
/// returns where the data now is, or null (leaving the block as it was).
pub unsafe fn realloc(p: *mut u8, size: usize) -> *mut u8 {
    unsafe {
        let b = p.sub(HDR) as *mut Free;
        let Some(need) = block_size(size) else { return null_mut() };
        let have = (*b).size;
        if need <= have {
            if have - need >= MIN {
                let r = (b as *mut u8).add(need);
                (*b).size = need;
                (*(r as *mut Free)).size = have - need;
                free(r.add(HDR));
            }
            return p;
        }
        if end(b) == BRK {
            if grow(need - have).is_some() {
                (*b).size = need;
                return p;
            }
        } else {
            // The free block right after this one, if any.
            let mut link: *mut *mut Free = &raw mut FREE;
            while !(*link).is_null() && (*link as usize) < end(b) {
                link = &raw mut (**link).next;
            }
            let next = *link;
            if !next.is_null() && next as usize == end(b) && have + (*next).size >= need {
                (*b).size = have + take(link, next, need - have);
                return p;
            }
        }
        let new = alloc(size);
        if !new.is_null() {
            ptr::copy_nonoverlapping(p, new, have - HDR);
            free(p);
        }
        new
    }
}
