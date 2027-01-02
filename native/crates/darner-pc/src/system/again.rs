//! What the game's archives had for a read that came before, unpacked and kept in the PC's memory. AURA's own.
//!
//! The engine gives up what lies behind the player and asks for it again when he turns around. What was asked for twice is kept, as long as the PC has
//! memory to spare. (Textures are not in here: those the drive keeps unpacked, [`super::store`].)
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::reads::{Packing, Read, Source};

const GIB: u64 = 1 << 30;
/// So much at the most, and half of what the PC would have free beyond [`SPARE`] without it. (It was off on a PC of 16 GiB, where 2 are free in a
/// gunfight, which reads the same 100 MiB a second over and over.)
const MOST: u64 = 768 << 20;
const SPARE: u64 = 5 * GIB / 4;
/// Who was wanted so short a time ago does not go for a new one. (Somebody who looks round and round wants more than there is room for, over and over:
/// with the oldest gone each time, none would be there when its turn comes.)
const FRESH: Duration = Duration::from_secs(20);
/// A larger one is not kept.
const LARGE: u32 = 4 << 20;
/// So many that were asked for once are remembered (then it begins anew).
const SEEN: usize = 1 << 17;

/// Which file, from where, how many bytes as they are stored and unpacked.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Key(usize, u64, u32, u32);

impl Key {
    /// `None`: a read of which nothing is kept. (A mod may change what is read, and only the archives never change.)
    pub(super) fn of(read: &Read) -> Option<Key> {
        let Source::File(file, at) = read.from else { return None };
        let fits = read.packing == Packing::Stream && (1..=LARGE).contains(&read.bytes) && !file.each_by_itself() && file.name.ends_with(".rpf");
        fits.then(|| Key(std::ptr::from_ref(file) as usize, at, read.stored, read.bytes))
    }
}

#[derive(Default)]
struct All {
    seen: HashSet<Key>,
    there: HashMap<Key, (u64, Arc<[u8]>, Instant)>,
    /// From the one nobody has wanted for the longest time on.
    order: BTreeMap<u64, Key>,
    turn: u64,
    bytes: u64,
    most: u64,
    looked: Option<Instant>,
}

impl All {
    fn shrink(&mut self) {
        while self.bytes > self.most {
            let Some((_, key)) = self.order.pop_first() else { return };
            self.bytes -= self.there.remove(&key).map_or(0, |(_, what, _)| what.len() as u64);
        }
    }

    fn get(&mut self, key: Key) -> Result<Arc<[u8]>, bool> {
        let Some((turn, what, wanted)) = self.there.get_mut(&key) else {
            if self.seen.len() >= SEEN {
                self.seen.clear();
            }
            return Err(!self.seen.insert(key));
        };
        self.turn += 1;
        self.order.remove(turn);
        self.order.insert(self.turn, key);
        *turn = self.turn;
        *wanted = Instant::now();
        Ok(what.clone())
    }

    fn put(&mut self, key: Key, what: Arc<[u8]>) {
        if self.there.contains_key(&key) {
            return;
        }
        while self.bytes + what.len() as u64 > self.most {
            let Some((&turn, &old)) = self.order.first_key_value() else { return };
            if self.there.get(&old).is_some_and(|(_, _, wanted)| wanted.elapsed() < FRESH) {
                return;
            }
            self.order.remove(&turn);
            self.bytes -= self.there.remove(&old).map_or(0, |(_, what, _)| what.len() as u64);
        }
        self.turn += 1;
        self.bytes += what.len() as u64;
        self.there.insert(key, (self.turn, what, Instant::now()));
        self.order.insert(self.turn, key);
    }
}

/// How much may be kept with so many bytes of the PC's memory free, when `now` are.
fn may(now: u64, free: u64) -> u64 {
    ((free + now).saturating_sub(SPARE) / 2).min(MOST)
}

/// Bytes of the PC's memory nobody uses.
pub(super) fn free() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a plain question into our own structure, which says how large it is.
    unsafe {
        let mut all: MEMORYSTATUSEX = std::mem::zeroed();
        all.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut all) == 0 { 0 } else { all.ullAvailPhys }
    }
}

#[derive(Default)]
pub(super) struct Again(Mutex<All>);

impl Again {
    fn lock(&self) -> MutexGuard<'_, All> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What was kept of it, or whether it was asked for before: then it is to be kept ([`Self::put`]).
    pub(super) fn get(&self, key: Key) -> Result<Arc<[u8]>, bool> {
        let mut all = self.lock();
        if all.looked.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
            all.looked = Some(Instant::now());
            all.most = may(all.bytes, free());
            all.shrink();
        }
        all.get(key)
    }

    pub(super) fn has(&self, read: &Read) -> bool {
        Key::of(read).is_some_and(|key| self.lock().there.contains_key(&key))
    }

    pub(super) fn put(&self, key: Key, what: &[u8]) {
        if self.lock().most != 0 {
            let what = what.into();
            self.lock().put(key, what);
        }
    }

    pub(super) fn line(&self) -> String {
        let all = self.lock();
        format!("{} of {} MiB in memory for those that come again", all.bytes >> 20, all.most >> 20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_again_is_kept_and_goes_only_when_it_is_old() {
        let key = |n: u64| Key(1, n, 10, 100);
        let mut all = All { most: 250, ..All::default() };
        assert_eq!((all.get(key(1)), all.get(key(1))), (Err(false), Err(true)));
        (1..=2).for_each(|n| all.put(key(n), vec![n as u8; 100].into()));
        assert_eq!(all.get(key(1)).unwrap()[..], [1; 100]);
        all.put(key(3), vec![3; 100].into());
        assert!(all.get(key(3)).is_err() && all.bytes == 200, "both were wanted just now");
        all.there.get_mut(&key(2)).unwrap().2 -= FRESH;
        all.put(key(3), vec![3; 100].into());
        assert!(all.get(key(2)).is_err() && all.get(key(1)).is_ok() && all.get(key(3)).is_ok() && all.bytes == 200);
        all.most = 0;
        all.shrink();
        assert!(all.bytes == 0 && all.there.is_empty() && all.order.is_empty());
    }

    #[test]
    fn it_lives_on_what_is_to_spare() {
        assert_eq!([may(0, GIB), may(0, 9 * GIB / 4), may(0, 16 * GIB), may(GIB / 2, 7 * GIB / 4), may(GIB / 2, GIB / 2)], [0, GIB / 2, MOST, GIB / 2, 0]);
    }
}
