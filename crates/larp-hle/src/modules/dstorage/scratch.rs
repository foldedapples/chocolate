//! Per-worker byte buffers that outlive a request: a file read's bytes (the
//! source of a decode, the bounce buffer of a plain read, a store record)
//! and the zlib output that BCPack then unpacks. Before, each request
//! allocated and zeroed them afresh and freed them at its end.
//!
//! Adapted from VODKA v0.7.1 `dstorage/scratch.rs` (skuza-oss), which
//! adapts eyyun's larpcity/larp#1544.
//!
//! A buffer is owned by the one request using it until that request drops
//! it: only then can it go back to its thread's idle slot, so no buffer in
//! use is ever handed out again. The two idle slots of a thread together
//! keep at most [`RETAIN_CAP`] bytes (the store reader's old allowance); a
//! larger request still gets its buffer, allocated for it and freed at its
//! end.

use std::cell::RefCell;
use std::collections::TryReserveError;
use std::ops::{Deref, DerefMut};

/// Bytes a thread keeps idle between requests, both slots together.
pub(super) const RETAIN_CAP: usize = 8 << 20;

#[derive(Clone, Copy)]
enum Slot {
    Read,
    Intermediate,
}

thread_local! {
    static IDLE: RefCell<[Vec<u8>; 2]> = const { RefCell::new([Vec::new(), Vec::new()]) };
}

/// One request's bytes. The vector keeps its initialized high-water mark;
/// only the first `len` bytes are visible, and they may hold an earlier
/// request's bytes: a file read must fill them completely (or fail), a
/// decode reports what it wrote ([`Scratch::truncate`]).
pub(super) struct Scratch {
    bytes: Vec<u8>,
    len: usize,
    slot: Slot,
}

impl Scratch {
    /// A buffer for `len` bytes read from a file.
    pub(super) fn read(len: usize) -> Result<Self, TryReserveError> {
        Self::take(Slot::Read, len)
    }

    /// A buffer for the zlib stage of a zlib-then-BCPack request, held
    /// alongside the file read's.
    pub(super) fn intermediate(len: usize) -> Result<Self, TryReserveError> {
        Self::take(Slot::Intermediate, len)
    }

    fn take(slot: Slot, len: usize) -> Result<Self, TryReserveError> {
        let mut bytes = if (1..=RETAIN_CAP).contains(&len) {
            IDLE.try_with(|cell| {
                let Ok(mut idle) = cell.try_borrow_mut() else {
                    return Vec::new();
                };
                let index = slot as usize;
                if len + idle[1 - index].capacity() <= RETAIN_CAP {
                    std::mem::take(&mut idle[index])
                } else if matches!(slot, Slot::Read)
                    && idle[Slot::Intermediate as usize].len() >= len
                {
                    // An earlier two-stage decode may hold the whole
                    // allowance idle: a plain read reuses it rather than
                    // allocating beside it.
                    std::mem::take(&mut idle[Slot::Intermediate as usize])
                } else {
                    Vec::new()
                }
            })
            .unwrap_or_default()
        } else {
            Vec::new()
        };
        if bytes.len() < len {
            bytes.try_reserve_exact(len - bytes.len())?;
            bytes.resize(len, 0);
        }
        Ok(Self { bytes, len, slot })
    }

    /// Shortens the visible bytes to `len` (never lengthens them).
    pub(super) fn truncate(&mut self, len: usize) {
        self.len = self.len.min(len);
    }
}

impl Deref for Scratch {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

impl DerefMut for Scratch {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.len]
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let cap = self.bytes.capacity();
        if !(1..=RETAIN_CAP).contains(&cap) {
            return;
        }
        let _ = IDLE.try_with(|cell| {
            let Ok(mut idle) = cell.try_borrow_mut() else {
                return;
            };
            let slot = self.slot as usize;
            if cap > idle[slot].capacity() && cap + idle[1 - slot].capacity() <= RETAIN_CAP {
                idle[slot] = std::mem::take(&mut self.bytes);
            }
        });
    }
}

#[cfg(test)]
pub(super) fn idle_bytes() -> usize {
    IDLE.with_borrow(|idle| idle.iter().map(Vec::capacity).sum())
}

#[cfg(test)]
pub(super) fn clear_idle() {
    IDLE.with_borrow_mut(|idle| *idle = [Vec::new(), Vec::new()]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_in_use_is_never_handed_out_again() {
        clear_idle();
        let mut first = Scratch::read(4096).unwrap();
        first.fill(0x11);
        // Same slot, same size, while the first is held: a buffer of its own.
        let mut second = Scratch::read(4096).unwrap();
        second.fill(0x22);
        let mut packed = Scratch::intermediate(4096).unwrap();
        packed.fill(0x33);
        assert_ne!(first.as_ptr(), second.as_ptr());
        assert_ne!(first.as_ptr(), packed.as_ptr());
        assert_ne!(second.as_ptr(), packed.as_ptr());
        assert!(first.iter().all(|&b| b == 0x11));
        assert!(second.iter().all(|&b| b == 0x22));
        // Once dropped it is reused, by the next request only.
        let at = first.as_ptr();
        drop(first);
        let again = Scratch::read(1024).unwrap();
        assert_eq!(again.as_ptr(), at);
        let other = Scratch::read(1024).unwrap();
        assert_ne!(other.as_ptr(), at);
        drop((again, other, second, packed));
        assert!(idle_bytes() <= RETAIN_CAP);
    }

    #[test]
    fn both_stages_expose_only_their_prefix_and_reuse_their_bytes() {
        clear_idle();
        let mut source = Scratch::read(8192).unwrap();
        source.fill(0x2a);
        let mut packed = Scratch::intermediate(16384).unwrap();
        packed.fill(0x7a);
        packed.truncate(12);
        packed.truncate(64);
        assert_eq!(&*packed, &[0x7a; 12]);
        assert_eq!(&*source, &[0x2a; 8192]);
        let addresses = (source.as_ptr(), packed.as_ptr());
        drop((source, packed));
        let source = Scratch::read(4).unwrap();
        let packed = Scratch::intermediate(512).unwrap();
        assert_eq!((source.as_ptr(), packed.as_ptr()), addresses);
        assert_eq!(source.len(), 4);
        assert_eq!(packed.len(), 512);
    }

    #[test]
    fn an_idle_intermediate_at_the_cap_becomes_the_read_buffer() {
        clear_idle();
        let packed = Scratch::intermediate(RETAIN_CAP).unwrap();
        let at = packed.as_ptr();
        drop(packed);
        for _ in 0..3 {
            let source = Scratch::read(1 << 20).unwrap();
            assert_eq!(source.as_ptr(), at);
            assert_eq!(source.len(), 1 << 20);
        }
        assert_eq!(idle_bytes(), RETAIN_CAP);
    }

    #[test]
    fn an_oversized_buffer_is_served_and_freed_and_warm_buffers_stay() {
        clear_idle();
        let warm = Scratch::read(RETAIN_CAP / 2).unwrap();
        let at = warm.as_ptr();
        drop(warm);
        drop(Scratch::intermediate(RETAIN_CAP / 2).unwrap());
        drop(Scratch::read(RETAIN_CAP / 2 + 1).unwrap());
        drop(Scratch::intermediate(RETAIN_CAP / 2 + 1).unwrap());
        let mut big = Scratch::read(RETAIN_CAP + 1).unwrap();
        assert_eq!(big.len(), RETAIN_CAP + 1);
        big.fill(0x5c);
        assert_eq!(big[RETAIN_CAP], 0x5c);
        drop(big);
        assert!(idle_bytes() <= RETAIN_CAP);
        assert_eq!(Scratch::read(1).unwrap().as_ptr(), at);
        // An empty request takes nothing and keeps nothing.
        assert_eq!(Scratch::read(0).unwrap().len(), 0);
        assert!(idle_bytes() <= RETAIN_CAP);
    }
}
