//! What of the processor's writes the card has already (`docs/PC_RENDER.md`, "Without Resizable BAR"). AURA's own.
//!
//! The engine locks a buffer, writes it anew and unlocks it, most often with the bytes it had: three quarters of all that was copied in a play. Each
//! copy costs the processor, the bus, and the card, whose lists wait for it. So a sum of what was copied last is kept for each piece, and a piece with
//! the same sum is left out.
//!
//! It holds only as long as nobody else writes there: [`Space`](super::space::Space) forgets a piece when its buffer goes, when another write touches it
//! and when other memory comes behind its address. Of buffers the card writes nothing is kept.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

use super::space::GRANULE;

/// A sum of bytes: four rows of eights, each step of which can be undone, so that one changed word always shows.
pub(super) fn sum(bytes: &[u8]) -> u64 {
    const BY: u64 = 0x9e37_79b9_7f4a_7c15;
    let step = |all: u64, word: u64| (all ^ word).wrapping_mul(BY).rotate_left(29);
    let mut rows = [1u64, 2, 3, 4];
    let (fours, rest) = bytes.as_chunks::<32>();
    for four in fours {
        for (row, word) in rows.iter_mut().zip(four.as_chunks::<8>().0) {
            *row = step(*row, u64::from_le_bytes(*word));
        }
    }
    let mut all = rows.into_iter().fold(bytes.len() as u64, step);
    for eight in rest.chunks(8) {
        let mut word = [0; 8];
        word[..eight.len()].copy_from_slice(eight);
        all = step(all, u64::from_le_bytes(word));
    }
    all ^ all >> 32
}

/// From where in its 64 KiB to where, and the sum.
type Piece = (u32, u32, u64);
const SHARDS: usize = 64;

/// By the number of the 64 KiB. No two pieces lie over each other.
pub(super) struct There([Mutex<HashMap<u64, Vec<Piece>>>; SHARDS]);

impl There {
    pub(super) fn new() -> There {
        There(std::array::from_fn(|_| Mutex::default()))
    }

    fn shard(&self, g: u64) -> MutexGuard<'_, HashMap<u64, Vec<Piece>>> {
        self.0[g as usize % SHARDS].lock().unwrap_or_else(|e| e.into_inner())
    }

    fn piece(address: u64, len: u64) -> (u64, u32, u32) {
        let from = (address % GRANULE) as u32;
        (address / GRANULE, from, from + len as u32)
    }

    /// Whether these bytes, all in one 64 KiB, are what was put there last.
    pub(super) fn has(&self, address: u64, len: u64, sum: u64) -> bool {
        let (g, from, to) = Self::piece(address, len);
        self.shard(g).get(&g).is_some_and(|all| all.contains(&(from, to, sum)))
    }

    /// They are from now on.
    pub(super) fn put(&self, address: u64, len: u64, sum: u64) {
        let (g, from, to) = Self::piece(address, len);
        let mut shard = self.shard(g);
        let all = shard.entry(g).or_default();
        all.retain(|p| p.1 <= from || to <= p.0);
        all.push((from, to, sum));
    }

    /// Nobody knows any more what lies there.
    pub(super) fn forget(&self, address: u64, len: u64) {
        let end = address + len.max(1);
        for g in address / GRANULE..=(end - 1) / GRANULE {
            let mut shard = self.shard(g);
            if let Some(all) = shard.get_mut(&g) {
                all.retain(|p| g * GRANULE + u64::from(p.1) <= address || end <= g * GRANULE + u64::from(p.0));
                if all.is_empty() {
                    shard.remove(&g);
                }
            }
        }
    }
}

/// Whether comparing is worth its time where the processor writes in place: a sum reads every byte, as the write would. Of [`Pays::LOOK`] compared bytes
/// three in ten have to be the same, or the next [`Pays::REST`] go unseen.
#[derive(Default)]
pub(super) struct Pays {
    seen: AtomicU64,
    same: AtomicU64,
    rest: AtomicU64,
}

impl Pays {
    const LOOK: u64 = 256 << 20;
    const REST: u64 = 1 << 30;

    /// Whether the next `n` bytes are compared. (Threads may count a little past each other: that moves the border, nothing else.)
    pub(super) fn now(&self, n: u64) -> bool {
        let rest = self.rest.load(Relaxed);
        if rest != 0 {
            self.rest.store(rest.saturating_sub(n), Relaxed);
            return false;
        }
        if self.seen.fetch_add(n, Relaxed) + n >= Self::LOOK {
            let (seen, same) = (self.seen.swap(0, Relaxed), self.same.swap(0, Relaxed));
            if same * 10 < seen * 3 {
                self.rest.store(Self::REST, Relaxed);
            }
        }
        true
    }

    pub(super) fn same(&self, n: u64) {
        self.same.fetch_add(n, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparing_rests_where_little_is_the_same() {
        let (pays, piece) = (Pays::default(), 64 << 10);
        let looked = Pays::LOOK / piece;
        assert!((0..looked).all(|_| pays.now(piece)) && !pays.now(piece), "nothing was the same");
        assert_eq!((0..).take_while(|_| !pays.now(piece)).count() as u64, Pays::REST / piece - 1);
        let pays = Pays::default();
        let half = (0..4 * looked).all(|n| {
            let yes = pays.now(piece);
            if n % 2 == 0 {
                pays.same(piece);
            }
            yes
        });
        assert!(half, "half of it was");
    }

    #[test]
    fn one_changed_byte_shows_wherever_it_is() {
        let mut bytes: Vec<u8> = (0..171u8).collect();
        let was = sum(&bytes);
        for i in 0..bytes.len() {
            bytes[i] ^= 1;
            assert_ne!(sum(&bytes), was, "byte {i}");
            bytes[i] ^= 1;
        }
        assert_eq!(sum(&bytes), was);
        assert_ne!(sum(&bytes[..170]), was);
    }

    #[test]
    fn what_was_written_over_is_not_there() {
        let (t, at) = (There::new(), 7 * GRANULE);
        t.put(at, 100, 1);
        t.put(at + 100, 50, 2);
        assert!(t.has(at, 100, 1) && t.has(at + 100, 50, 2) && !t.has(at, 100, 2) && !t.has(at, 99, 1));
        t.put(at + 90, 20, 3);
        assert!(!t.has(at, 100, 1) && !t.has(at + 100, 50, 2) && t.has(at + 90, 20, 3));
        t.forget(at - 10, 3 * GRANULE);
        assert!(!t.has(at + 90, 20, 3) && t.0.iter().all(|s| s.lock().unwrap().is_empty()));
    }
}
