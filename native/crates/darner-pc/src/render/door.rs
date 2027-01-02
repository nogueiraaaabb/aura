//! One answer for everybody who wants some of the card's memory. AURA's own.
//!
//! Buffers, pictures and textures each looked at Windows' figures by themselves, with slacks of their own. What the others had been given in the same
//! frame was in none of those figures, and together they went past the limit, where Windows stops everybody to put something away. Here what was given
//! counts at once, until the next frame's figures have it.
//!
//! Nobody waits in here, and no lock is taken: who gets no for an answer comes again, and who cannot do without says what he took ([`takes`]).
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// So much of what may be filled stays free of everything that can wait.
const FREE: u64 = 256 << 20;

struct Door {
    used: AtomicU64,
    /// (0: nobody knows. Then there is room.)
    room: AtomicU64,
    given: AtomicU64,
}

static DOOR: Door = Door { used: AtomicU64::new(0), room: AtomicU64::new(0), given: AtomicU64::new(0) };

impl Door {
    fn look(&self, [used, room]: [u64; 2]) {
        self.used.store(used, Relaxed);
        self.room.store(room, Relaxed);
        self.given.store(0, Relaxed);
    }

    fn has(&self, bytes: u64) -> bool {
        let room = self.room.load(Relaxed);
        room == 0 || self.used.load(Relaxed) + self.given.load(Relaxed) + bytes + FREE <= room
    }
}

/// A frame ended: what Windows says now.
pub(super) fn look(figures: Option<[u64; 2]>) {
    DOOR.look(figures.unwrap_or_default());
}

/// Whether there is room for so much that can wait.
pub(super) fn has(bytes: u64) -> bool {
    DOOR.has(bytes)
}

/// Somebody has so much from now on.
pub(super) fn takes(bytes: u64) {
    DOOR.given.fetch_add(bytes, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_given_counts_before_windows_says_so() {
        let door = Door { used: AtomicU64::new(0), room: AtomicU64::new(0), given: AtomicU64::new(0) };
        assert!(door.has(8 << 30), "nobody knows");
        door.look([4000 << 20, 5000 << 20]);
        assert!(door.has(744 << 20) && !door.has(745 << 20));
        door.given.fetch_add(700 << 20, Relaxed);
        assert!(door.has(44 << 20) && !door.has(45 << 20));
        door.look([4700 << 20, 5000 << 20]);
        assert!(door.has(44 << 20) && !door.has(45 << 20));
    }
}
