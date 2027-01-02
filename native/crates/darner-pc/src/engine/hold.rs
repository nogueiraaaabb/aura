//! Textures do not go back and forth between two levels of detail, and a burst of changes is spread over several frames.
//!
//! Each frame the engine asks for every group of textures how fine it should be, and changes those that are another way at once. Aiming, turning round
//! and braking move many over a threshold and back again. In a gunfight of 15 seconds 19,000 textures were read and 20,000 given up, 1.4 GiB, and
//! the processor was busy with that while the game's own jobs waited for it.
//!
//! [`tier`]: what should become coarser stays as it is for a while. With room on the card that is long; on a full one it is short, and longer only for
//! a group that has come back before. Finer ones are never held back, so nothing looks worse than the engine wants it.
//! [`append`]: a frame begins no more changes than fit into [`BUDGET`]; the engine goes on with the rest in the next one, as it does when its list is full.
//!
//! The two places and the idea are from **PengVIn** (`crates/pengvin-game/src/mips/{hold,pace}.rs`, GPL-3.0-or-later). Theirs holds nothing on a full
//! card; the rules for that are AURA's.
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The engine's calls, and its figures.
const TIER: (usize, [u8; 5]) = (0x04DA_B6BD, [0xE8, 0x5E, 0x00, 0x00, 0x00]);
const APPEND: (usize, [u8; 5]) = (0x04F9_A598, [0xE8, 0x13, 0x2A, 0x16, 0xFB]);
const TICK: usize = 0x0A94_37AC;
const GROUPS: usize = 0x098C_C208;
const POOL: [usize; 2] = [0x098D_26D8, 0x09C3_E060];

/// A group that nobody uses.
const NO_USERS: u8 = 4;
const LIST_FULL: u32 = 2;

/// So long it stays finer than it has to be, in milliseconds: with room on the card, on a full one, and there for each time it came back.
const ROOMY: u32 = 15_000;
const FULL: u32 = 600;
const EACH: u32 = 2_000;
const LONGEST: u32 = 8_000;
/// Who is finer again so soon after it was let go has come back.
const BACK: u32 = 15_000;
/// So many are held on a full card.
const MOST: u32 = 768;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Card {
    Roomy,
    Full,
    /// Windows puts something away already, or the engine's own pool is at its end: nobody is held.
    Over,
}

fn card(memory: Option<[u64; 2]>, pool: [u64; 2]) -> Card {
    const MIB: u64 = 1 << 20;
    if pool[1] != 0 && pool[0] + pool[1] / 16 > pool[1] {
        return Card::Over;
    }
    match memory {
        Some([used, room]) if used > room + 192 * MIB => Card::Over,
        Some([used, room]) if used + 768 * MIB > room => Card::Full,
        Some(_) => Card::Roomy,
        None => Card::Full,
    }
}

/// What is known of one group. (Times in milliseconds; nought: never.)
#[derive(Clone, Copy, Default)]
struct Group {
    /// Since when it is finer than it has to be.
    since: u32,
    let_go: u32,
    returns: u8,
}

impl Group {
    /// How fine it is to be, when the engine wants it `wanted` and it is `applied` (3 is the finest).
    fn tier(&mut self, wanted: u8, applied: u8, now: u32, card: Card, held: u32) -> u8 {
        if wanted >= NO_USERS || applied >= NO_USERS {
            *self = Group::default();
            return wanted;
        }
        if wanted >= applied {
            let back = self.since != 0 || wanted > applied && self.let_go != 0 && now.wrapping_sub(self.let_go) < BACK;
            self.returns = self.returns.saturating_add(back.into()).min(8);
            (self.since, self.let_go) = (0, 0);
            return wanted;
        }
        if self.since == 0 {
            self.since = now;
        }
        let may = match card {
            Card::Roomy => ROOMY,
            Card::Full if held < MOST => (FULL + EACH * u32::from(self.returns)).min(LONGEST),
            _ => 0,
        };
        if now.wrapping_sub(self.since) < may {
            return applied;
        }
        *self = Group { since: 0, let_go: now, returns: self.returns / 2 };
        wanted
    }
}

struct All {
    groups: Vec<Group>,
    tick: u32,
    now: u32,
    card: Card,
    looked: Option<Instant>,
    held: u32,
    first: usize,
    stride: usize,
}

static ALL: Mutex<All> = Mutex::new(All { groups: Vec::new(), tick: 0, now: 1, card: Card::Full, looked: None, held: 0, first: 0, stride: 0 });
static OWN: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// For the log: groups held in the last frame, changes that waited for the next one.
static HELD: AtomicU32 = AtomicU32::new(0);
static LATER: AtomicU64 = AtomicU64::new(0);

/// # Safety
/// `at` is a figure of the running program's.
unsafe fn figure<T: Copy>(at: usize) -> T {
    // SAFETY: by contract.
    unsafe { (at as *const T).read_unaligned() }
}

impl All {
    /// A new frame.
    fn turn(&mut self, tick: u32) {
        static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        self.tick = tick;
        self.now = (BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u32).max(1);
        HELD.store(std::mem::take(&mut self.held), Relaxed);
        if self.looked.is_none_or(|at| at.elapsed() >= Duration::from_millis(250)) {
            self.looked = Some(Instant::now());
            // SAFETY: the engine's own figures.
            self.card = card(crate::render::card_memory_used(), POOL.map(|at| unsafe { figure(crate::system::base() + at) }));
        }
        // SAFETY: the engine's pool of groups: where they begin, how large one is, how many there are.
        let (first, stride, count) = unsafe {
            let pool = figure::<usize>(crate::system::base() + GROUPS);
            if pool == 0 { (0, 0, 0) } else { (figure::<usize>(pool), figure::<u32>(pool + 8) as usize, figure::<u32>(pool + 12) as usize) }
        };
        if (first, stride, count) != (self.first, self.stride, self.groups.len()) {
            (self.first, self.stride) = (first, stride);
            self.groups.clear();
            self.groups.resize(count, Group::default());
        }
    }
}

extern "system" fn tier(group: usize) -> u8 {
    /// Where a group has how fine it is now.
    const APPLIED: usize = 0xD;
    // SAFETY: the function this call was to, which takes the group.
    let wanted = unsafe { std::mem::transmute::<usize, extern "system" fn(usize) -> u8>(OWN[0].load(Relaxed)) }(group);
    // SAFETY: the engine's group and its count of frames.
    let (applied, tick) = unsafe { (figure::<u8>(group + APPLIED) >> 4 & 7, figure::<u32>(crate::system::base() + TICK)) };
    let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
    if all.tick != tick {
        all.turn(tick);
    }
    let All { now, card, held, first, stride, .. } = *all;
    let Some(place) = group.wrapping_sub(first).checked_div(stride) else { return wanted };
    let Some(one) = all.groups.get_mut(place) else { return wanted };
    let to = one.tier(wanted, applied, now, card, held);
    all.held += u32::from(to != wanted);
    to
}

// ---- So many changes in a frame --------------------------------------------------------------------------------------------------------------

/// A frame may take so long over its changes, and begins so many however long they take.
const BUDGET: u64 = 4_000_000;
const FEWEST: u64 = 64;
/// What one costs on average, in nanoseconds (never thought to cost more than the last figure: a wait for the drive says nothing about the next one).
static COST: AtomicU64 = AtomicU64::new(5_000);
const DEAREST: u64 = 50_000;

/// The engine has made so many changes in this time.
pub(super) fn took(changes: u32, time: Duration) {
    if changes != 0 {
        let one = (time.as_nanos() as u64 / u64::from(changes)).clamp(500, DEAREST);
        COST.store((COST.load(Relaxed) * 7 + one) / 8, Relaxed);
    }
}

/// Where a list of changes has how many it holds.
pub(super) const CHANGES: usize = 0x70;

fn quota(cost: u64) -> u64 {
    (BUDGET / cost.max(1)).max(FEWEST)
}

extern "system" fn append(list: usize, texture: usize, wanted: u8, group: u8) -> u32 {
    // SAFETY: the engine's list.
    if u64::from(unsafe { figure::<u32>(list + CHANGES) }) >= quota(COST.load(Relaxed)) {
        LATER.fetch_add(1, Relaxed);
        return LIST_FULL;
    }
    // SAFETY: the function this call was to, with what it takes.
    let own = unsafe { std::mem::transmute::<usize, extern "system" fn(usize, usize, u8, u8) -> u32>(OWN[1].load(Relaxed)) };
    own(list, texture, wanted, group)
}

/// For the log.
pub(crate) fn line() -> String {
    format!("{} groups of textures held as fine as they were, {} times a frame had changes enough", HELD.load(Relaxed), LATER.swap(0, Relaxed))
}

/// # Safety
/// The program of this build is mapped at `base` and nothing of it runs yet.
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    for (i, ((at, is), ours)) in [(TIER, tier as *const () as usize), (APPEND, append as *const () as usize)].into_iter().enumerate() {
        let to = i32::from_le_bytes([is[1], is[2], is[3], is[4]]);
        OWN[i].store((base + at + 5).wrapping_add_signed(to as isize), Relaxed);
        // SAFETY: by contract; the bytes are compared, and ours takes what the engine's function takes.
        unsafe { darner_loader::call_site(base + at, &is, ours) }.map_err(|e| format!("the engine: how fine textures are at +{at:#x}: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_comes_back_is_held_longer_and_nobody_on_a_card_that_is_over() {
        let mut one = Group::default();
        assert_eq!(one.tier(3, 2, 1000, Card::Full, 0), 3, "finer at once");
        assert_eq!([2000, 2599, 2600].map(|now| one.tier(1, 3, now, Card::Full, 0)), [3, 3, 1]);
        // It is back soon: that counts.
        assert_eq!((one.tier(3, 1, 4000, Card::Full, 0), one.returns), (3, 1));
        assert_eq!([5000, 7599, 7600].map(|now| one.tier(1, 3, now, Card::Full, 0)), [3, 3, 1]);
        // Long after, it does not.
        assert_eq!((one.tier(3, 1, 90_000, Card::Full, 0), one.returns), (3, 0));
        assert_eq!(one.tier(1, 3, 91_000, Card::Over, 0), 1);
        assert_eq!(Group::default().tier(1, 3, 91_000, Card::Full, MOST), 1, "enough are held");
        let mut one = Group::default();
        assert_eq!([1, 15_000, 15_001].map(|now| one.tier(0, 2, now, Card::Roomy, MOST)), [2, 2, 0]);
        assert_eq!(one.tier(NO_USERS, 2, 2, Card::Roomy, 0), NO_USERS);
    }

    #[test]
    fn the_card_says_how_long() {
        const MIB: u64 = 1 << 20;
        let pool = [2600 * MIB, 3977 * MIB];
        let of = |used: u64| card(Some([used * MIB, 5197 * MIB]), pool);
        assert_eq!([of(4000), of(4600), of(5300), of(5400)], [Card::Roomy, Card::Full, Card::Full, Card::Over]);
        assert_eq!(card(Some([0, 5197 * MIB]), [3900 * MIB, 3977 * MIB]), Card::Over);
    }

    #[test]
    fn a_frame_begins_what_fits() {
        assert_eq!([quota(5_000), quota(DEAREST), quota(500)], [800, 80, 8000]);
    }
}
