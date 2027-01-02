//! Textures of ours that nobody writes any more (`docs/PC_RENDER.md`, "Textures nobody writes").
//!
//! A texture the game draws into has memory from the first time something is done with it until the engine gives it up, and it gives up few: what the map,
//! a photograph, a scope or a lamp in some room once needed stays. A player's card had 1268 MiB of them after five minutes and 1794 after an hour and a
//! half. The log says how many are old, of which sizes, and how much of that is surely no part of the picture any more ([`over_with`]).
//!
//! In some starts the engine makes the pictures of a frame twice while it loads, draws one frame into the first set and keeps it: 250 MiB at 2560x1440,
//! 500 at 3840x2160. (Found by Baphomet's agent.)
//!
//! When there is not enough of the card's memory for everybody, Windows puts away what counts least, and what was ever drawn into counts more than all the
//! rest by itself: so the textures of the files went, which the picture is made of, and the forgotten ones stayed. What is surely over with counts least
//! instead. Nothing of it is lost, and it counts as before from the moment something is done with it again.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

/// Nobody wrote it for so many frames: two minutes at thirty a second. (Frames and not a clock: while the game stands still, nothing grows old.)
pub(super) const OLD: u32 = 3600;
/// A picture of the frame's size that is none of the frame's is over with sooner: the frame's own are written in every one.
pub(super) const OLD_PICTURE: u32 = 1200;
/// One whose memory the engine has given to another that was written since holds nothing any more, on the console too: it may leave a full card after
/// so many frames. (All others may still be read, as maps of shadows are, and wait for [`OLD`].)
pub(super) const WRITTEN_OVER: u32 = 300;
/// After so many frames they are looked for again.
const EVERY: u32 = 600;
/// Written lately: within so many.
const LATELY: u32 = 600;
/// A size so many were written in lately is one of the frame's pictures, from this width on; what is square is as a rule a map of shadows or of the world.
const PICTURES: usize = 8;
const WIDE: u64 = 640;

/// Whether the card is full is looked at after so many frames or so long a time, and it is when less than so much is left of what Windows gives us: what is made then
/// lies outside, and Windows leaves it there.
const LOOK: u32 = 30;
const LOOK_TIME: Duration = Duration::from_millis(500);
const LEFT: u64 = 512 << 20;
/// On a card this close to full, a tenth of what Windows gives within these, what was written over waits by the clock already.
const BEFORE: [u64; 2] = [256 << 20, 768 << 20];
/// So many bytes go beside the card at a time, and so many textures.
const AT_A_TIME: u64 = 32 << 20;
const FEW: usize = 16;

/// Frames nobody wrote a texture for until it may leave a full card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Waits {
    /// One that was written over ([`WRITTEN_OVER`]).
    pub(super) over: u32,
    /// One that is a picture and no map of shadows or of the world.
    pub(super) picture: u32,
    pub(super) old: u32,
}

impl Waits {
    pub(super) const FRAMES: Waits = Waits { over: WRITTEN_OVER, picture: OLD, old: OLD };

    /// The same where Windows has some of our memory outside the card: by the clock, too. That is when frames take longest. What the map had drawn into
    /// stayed for 3600 of them, a minute at sixty a second and a quarter of an hour at the four there were because it stayed. `within`: how many frames there
    /// were in the last time. (Some have to have been: while the game stands still, nothing grows old.)
    fn by_clock(within: impl Fn(Duration) -> u32) -> Waits {
        let of = |seconds, least: u32, most: u32| within(Duration::from_secs(seconds)).clamp(least, most);
        Waits { over: of(5, 30, WRITTEN_OVER), picture: of(20, 60, OLD), old: of(120, 300, OLD) }
    }
}

/// When which frame was, about a second apart, for as long as [`Waits::by_clock`] asks.
static FRAMES: Mutex<VecDeque<(Instant, u32)>> = Mutex::new(VecDeque::new());

fn note(all: &mut VecDeque<(Instant, u32)>, at: Instant, frame: u32) {
    if all.back().is_none_or(|b| at.saturating_duration_since(b.0) >= Duration::from_secs(1)) {
        all.push_back((at, frame));
        while all.len() > 130 {
            all.pop_front();
        }
    }
}

/// Frames since so long ago; if nobody knows, as many as can be.
fn within(all: &VecDeque<(Instant, u32)>, at: Instant, frame: u32, time: Duration) -> u32 {
    all.iter().rev().find(|n| at.saturating_duration_since(n.0) >= time).map_or(u32::MAX, |n| frame.saturating_sub(n.1))
}

/// How long they wait now.
pub(super) fn waits() -> Waits {
    let over = super::strayed::bytes() >= super::strayed::WORTH_A_WORD || super::card::given().is_some_and(|[used, room]| used > room);
    let soon = || super::card::given().is_some_and(|[used, room]| used + (room / 10).clamp(BEFORE[0], BEFORE[1]) > room);
    if !over && !soon() {
        return Waits::FRAMES;
    }
    let (all, at, frame) = (FRAMES.lock().unwrap_or_else(PoisonError::into_inner), Instant::now(), NOW.load(Relaxed));
    let clock = Waits::by_clock(|time| within(&all, at, frame, time));
    if over { clock } else { Waits { over: clock.over, ..Waits::FRAMES } }
}

/// How many of those that lie beside the card, with these sizes, come back to it in this frame: all, but on a full card no more than [`AT_A_TIME`] bytes.
pub(super) fn come_back(sizes: impl Iterator<Item = u64>, full: bool) -> usize {
    let mut all = 0;
    sizes.take_while(|bytes| {
        let first = all == 0;
        all += bytes;
        !full || first || all <= AT_A_TIME
    }).count()
}

/// Frames since the start.
static NOW: AtomicU32 = AtomicU32::new(0);

/// A frame ended. Its number, when it is time to look for old ones.
pub(super) fn frame() -> Option<u32> {
    let now = NOW.fetch_add(1, Relaxed) + 1;
    note(&mut FRAMES.lock().unwrap_or_else(PoisonError::into_inner), Instant::now(), now);
    now.is_multiple_of(EVERY).then_some(now)
}

/// The frame's number, when it is time to look whether the card is full, and it is.
pub(super) fn full() -> Option<u32> {
    let now = NOW.load(Relaxed);
    static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
    let mut looked = LOOKED.lock().unwrap_or_else(PoisonError::into_inner);
    if !now.is_multiple_of(LOOK) && looked.is_some_and(|at| at.elapsed() < LOOK_TIME) {
        return None;
    }
    *looked = Some(Instant::now());
    (super::card::memory_to_fill().is_some_and(|[used, room]| used + LEFT > room)).then_some(now)
}

/// A size as the one it is counted with: the second set of pictures is rounded up to 32, 3840x2176 beside a frame of 3840x2160.
fn rounded(size: [u64; 2]) -> [u64; 2] {
    size.map(|n| n.next_multiple_of(32))
}

/// When something was last done with a texture.
pub(super) struct Used {
    last: AtomicU32,
    /// It counts least.
    least: AtomicBool,
}

impl Used {
    pub(super) fn now() -> Used {
        Used { last: AtomicU32::new(NOW.load(Relaxed)), least: AtomicBool::new(false) }
    }

    /// The same for one that takes its place, beside the card or on it again. (Beside it, it counts least until something is done with it.)
    pub(super) fn of_another(last: u32, beside: bool) -> Used {
        Used { last: AtomicU32::new(last), least: AtomicBool::new(beside) }
    }

    /// Something is written into it, or copied out of it. `true`: it counted least until now.
    #[inline]
    pub(super) fn again(&self) -> bool {
        let now = NOW.load(Relaxed);
        if self.last.load(Relaxed) != now {
            self.last.store(now, Relaxed);
        }
        self.least.load(Relaxed) && self.least.swap(false, Relaxed)
    }

    pub(super) fn last(&self) -> u32 {
        self.last.load(Relaxed)
    }

    pub(super) fn is_least(&self) -> bool {
        self.least.load(Relaxed)
    }

    /// It counts least from here on. `false`: it does so already.
    pub(super) fn goes_first(&self) -> bool {
        !self.least.swap(true, Relaxed)
    }

    #[cfg(test)]
    pub(super) fn was(&self, frame: u32) {
        self.last.store(frame, Relaxed);
    }
}

pub(super) fn is_old(last: u32, now: u32) -> bool {
    now.saturating_sub(last) >= OLD
}

/// A texture: where the engine has it in its memory (0: nobody knows), how much it takes there, its size, and when it was last written.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lies {
    pub(super) at: u64,
    pub(super) bytes: u64,
    pub(super) size: [u64; 2],
    pub(super) last: u32,
}

/// Which of these are no part of the picture any more:
///
/// * nobody wrote it for [`OLD`], and another was written since in the same memory of the engine's, so on the console nothing of it is left;
/// * nobody wrote it for [`OLD_PICTURE`], it is as large as the pictures a frame is made of ([`rounded`]), and is none of them. (One that is still shown, behind a
///   menu, is read once a frame.)
///
/// All others may be read without being written: maps of shadows and of the world are.
pub(super) fn over_with(all: &[Lies], now: u32) -> Vec<bool> {
    let mut sizes: Vec<([u64; 2], usize)> = Vec::new();
    for l in all.iter().filter(|l| l.size[0] >= WIDE && l.size[0] != l.size[1] && now.saturating_sub(l.last) < LATELY) {
        match sizes.iter_mut().find(|(size, _)| *size == rounded(l.size)) {
            Some((_, n)) => *n += 1,
            None => sizes.push((rounded(l.size), 1)),
        }
    }
    let picture = |l: &Lies| l.size[0] != l.size[1] && sizes.iter().any(|&(size, n)| size == rounded(l.size) && n >= PICTURES);
    all.iter().map(|l| (now.saturating_sub(l.last) >= OLD_PICTURE && picture(l)) || (is_old(l.last, now) && written_over(l, all))).collect()
}

/// What is square is as a rule a map of shadows or of the world, which is read without being written.
pub(super) fn is_picture(size: [u64; 2]) -> bool {
    size[0] >= WIDE && size[0] != size[1]
}

/// Another of `all` was written since in the same memory of the engine's.
pub(super) fn written_over(l: &Lies, all: &[Lies]) -> bool {
    l.at != 0 && all.iter().any(|o| o.last > l.last && o.at != 0 && o.at < l.at.saturating_add(l.bytes) && l.at < o.at.saturating_add(o.bytes))
}

/// How many bytes these take in the engine's memory one by one, and how many together: what is between the two they share there, and each has its own here.
pub(super) fn shared(all: impl Iterator<Item = Lies>) -> [u64; 2] {
    let mut rows: Vec<[u64; 2]> = all.filter(|l| l.at != 0).map(|l| [l.at, l.at.saturating_add(l.bytes)]).collect();
    rows.sort_unstable();
    let (mut each, mut together, mut end) = (0, 0, 0);
    for [from, to] in rows {
        each += to - from;
        together += to.saturating_sub(from.max(end));
        end = end.max(to);
    }
    [each, together]
}

/// What comes before all the rest when the card has not enough (`DARNER_KEEP_ON_CARD`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Keeps {
    Nothing,
    /// Pictures of up to 16 MiB that the card writes.
    Small,
    /// Those of up to 64 MiB, and the memory of the engine's buffers: what is drawn lies there.
    More,
}

fn keeps(said: Option<&str>) -> Keeps {
    match said.map(str::trim) {
        Some("0") => Keeps::Nothing,
        Some("1") => Keeps::Small,
        _ => Keeps::More,
    }
}

fn asked() -> Keeps {
    static ASKED: OnceLock<Keeps> = OnceLock::new();
    *ASKED.get_or_init(|| keeps(std::env::var("DARNER_KEEP_ON_CARD").ok().as_deref()))
}

/// Whether a texture of so many bytes with these flags comes before all the rest: the card writes it, and it is not large. Windows ranks what is drawn
/// into by its size, so the small ones are the first of them to go, and reading them over the bus costs as much.
pub(super) fn goes_last(bytes: u64, flags: u32) -> bool {
    comes_first(asked(), bytes, flags)
}

/// Whether the memory of the engine's buffers comes before all the rest, too.
pub(super) fn buffers_go_last() -> bool {
    asked() == Keeps::More
}

fn comes_first(keeps: Keeps, bytes: u64, flags: u32) -> bool {
    const WRITTEN: i32 = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET.0 | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL.0 | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0;
    let most = match keeps {
        Keeps::Nothing => return false,
        Keeps::Small => 16 << 20,
        Keeps::More => 64 << 20,
    };
    flags & WRITTEN as u32 != 0 && bytes <= most
}

/// These count most.
pub(super) fn count_most(these: &[&ID3D12Resource]) {
    rank(these, D3D12_RESIDENCY_PRIORITY_MAXIMUM);
}

/// One of those that may go beside the card: its bytes, when it was last written, and how often it came back from there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Idle {
    pub(super) bytes: u64,
    pub(super) last: u32,
    pub(super) back: u32,
    /// Nothing of it is left on the console ([`written_over`]).
    pub(super) over: bool,
    /// Wide, and not square ([`is_picture`]).
    pub(super) picture: bool,
}

/// So much of the PC's memory stays free at the least when what is over with goes there.
const LEAST: u64 = 512 << 20;

/// Of these those that may go beside the card with `left` bytes of the PC's memory free. With little of it only what is over with: a full card has Windows
/// put as much there anyway, but what it takes is not what nobody wants. (12-29: a PC of 16 GB that began to play with 8.7 free let nothing go for nine
/// minutes, and Windows put 752 MiB away.) `outside`: so much Windows did put there; in its place something else comes back to the card.
pub(super) fn with_room(of: &Idle, left: u64, outside: u64) -> bool {
    left >= of.bytes + if of.over || outside >= of.bytes + AT_A_TIME { LEAST } else { super::limit::OTHERS } + AT_A_TIME
}

/// Which of these go beside the card now: those nobody wrote for as long as `waits` says, the largest first. One that came back stays twice as long each time.
pub(super) fn go_beside(all: &[Idle], now: u32, waits: Waits) -> Vec<usize> {
    let wait = |of: &Idle| if of.over { waits.over } else if of.picture { waits.picture } else { waits.old };
    let mut old: Vec<usize> = (0..all.len()).filter(|&i| now.saturating_sub(all[i].last) >= wait(&all[i]) << all[i].back.min(8)).collect();
    old.sort_by_key(|&i| std::cmp::Reverse(all[i].bytes));
    let mut bytes = 0;
    old.retain(|&i| {
        let goes = bytes == 0 || bytes + all[i].bytes <= AT_A_TIME;
        bytes += if goes { all[i].bytes } else { 0 };
        goes
    });
    old.truncate(FEW);
    old
}

/// These count least when the card has not enough for everybody, or as much as others that are drawn into.
pub(super) fn count(these: &[&ID3D12Resource], least: bool) {
    rank(these, if least { D3D12_RESIDENCY_PRIORITY_MINIMUM } else { D3D12_RESIDENCY_PRIORITY_HIGH });
}

fn rank(these: &[&ID3D12Resource], how: D3D12_RESIDENCY_PRIORITY) {
    let Some(one) = these.first() else { return };
    let how = vec![how; these.len()];
    let all: Vec<Option<ID3D12Pageable>> = these.iter().map(|r| r.cast().ok()).collect();
    let mut device: Option<ID3D12Device1> = None;
    // SAFETY: live textures with memory of their own; both lists live for the call. (If it fails they count as they did.)
    unsafe {
        if one.GetDevice(&mut device).is_ok()
            && let Some(device) = device
        {
            let _ = device.SetResidencyPriority(all.len() as u32, all.as_ptr(), how.as_ptr());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW_IS: u32 = 10 * OLD;

    fn lies(at: u64, size: [u64; 2], ago: u32) -> Lies {
        Lies { at, bytes: size[0] * size[1] * 4, size, last: NOW_IS - ago }
    }

    #[test]
    fn pictures_the_card_writes_come_first_on_trial() {
        assert_eq!([None, Some("0"), Some(" 1 "), Some("2"), Some("3")].map(keeps), [Keeps::More, Keeps::Nothing, Keeps::Small, Keeps::More, Keeps::More]);
        const MIB: u64 = 1 << 20;
        let [target, depth, unordered] = [1, 2, 4];
        for flags in [target, depth, unordered, target | unordered] {
            let first = |keeps| [MIB / 16, 16 * MIB, 17 * MIB, 64 * MIB, 65 * MIB].map(|bytes| comes_first(keeps, bytes, flags));
            assert_eq!(first(Keeps::Nothing), [false; 5]);
            assert_eq!(first(Keeps::Small), [true, true, false, false, false]);
            assert_eq!(first(Keeps::More), [true, true, true, true, false]);
        }
        // What is only read (8: no shader reads it).
        assert!(!comes_first(Keeps::More, MIB, 0) && !comes_first(Keeps::More, MIB, 8));
    }

    #[test]
    fn what_another_was_written_over_is_over_with() {
        let map = [1024, 1024];
        let all = [
            lies(0x1000_0000, map, OLD),
            // Written later, into the end of it.
            lies(0x1000_0000 + (4 << 20) - 0x1000, map, 5),
            // Behind both: nobody wrote there since.
            lies(0x1100_0000, map, 5 * OLD),
            // Written over by one that is old by now as well: that one is the last there and may be read.
            lies(0x1200_0000, map, 3 * OLD),
            lies(0x1200_0000, map, 2 * OLD),
            // Not old enough, and one whose place nobody knows.
            lies(0x1000_0000, map, OLD - 1),
            lies(0, map, 5 * OLD),
        ];
        assert_eq!(over_with(&all, NOW_IS), [true, false, false, true, false, false, false]);
    }

    #[test]
    fn an_old_picture_as_large_as_the_frames_is_over_with() {
        let (frame, other, map) = ([2560, 1440], [1920, 1080], [2048, 2048]);
        let mut all: Vec<Lies> = (0..PICTURES as u64).flat_map(|i| [lies(0, frame, 1), lies(0, map, 1), lies(0x10_0000 * i, [64, 32], 1)]).collect();
        // (Of the other size too few are written for it to be one of the frame's.)
        all.extend((1..PICTURES).map(|_| lies(0, other, 1)));
        let n = all.len();
        all.extend([lies(0, frame, OLD_PICTURE), lies(0, frame, OLD_PICTURE - 1), lies(0, map, 9 * OLD), lies(0, other, 9 * OLD), lies(0, [64, 32], 9 * OLD)]);
        let found = over_with(&all, NOW_IS);
        assert!(!found[..n].contains(&true));
        assert_eq!(found[n..], [true, false, false, false, false]);
    }

    #[test]
    fn the_second_set_is_a_little_larger_than_the_frame() {
        for (frame, set, other) in [([3840, 2160], [3840, 2176], [3840, 2208]), ([1920, 1080], [1920, 1088], [1920, 1024]), ([2560, 1440], [2560, 1440], [2560, 1472])] {
            let mut all = vec![lies(0, frame, 1); PICTURES];
            all.extend([lies(0, set, OLD_PICTURE), lies(0, set, 1), lies(0, other, OLD_PICTURE)]);
            assert_eq!(over_with(&all, NOW_IS)[PICTURES..], [true, false, false], "{frame:?}");
        }
    }

    /// The card is full: the largest nobody wrote for long go beside it, no more at a time than a frame has room for, and one that came back stays longer.
    #[test]
    fn the_largest_old_ones_go_beside_the_card_a_few_at_a_time() {
        const MIB: u64 = 1 << 20;
        let idle = |mib: u64, ago: u32, back: u32| Idle { bytes: mib * MIB, last: NOW_IS - ago, back, over: false, picture: false };
        let all = [idle(8, OLD, 0), idle(60, OLD - 1, 0), idle(16, 2 * OLD, 0), idle(12, OLD, 0), idle(20, OLD, 1), idle(1, 9 * OLD, 0)];
        assert_eq!(go_beside(&all, NOW_IS, Waits::FRAMES), [2, 3, 5], "32 MiB at a time, and what is written or came back lately stays");
        assert_eq!(go_beside(&[idle(20, 2 * OLD, 1), idle(20, 2 * OLD, 2), idle(20, 4 * OLD, 2)], NOW_IS, Waits::FRAMES), [0]);
        assert_eq!(go_beside(&[idle(127, OLD, 0), idle(1, OLD, 0)], NOW_IS, Waits::FRAMES), [0], "one goes however large it is");
        assert_eq!(go_beside(&[idle(1, OLD, 0); 40], NOW_IS, Waits::FRAMES).len(), 16);
        assert!(go_beside(&all[1..2], NOW_IS, Waits::FRAMES).is_empty());
        let over = |ago: u32, back: u32| Idle { over: true, ..idle(8, ago, back) };
        assert_eq!(go_beside(&[over(WRITTEN_OVER, 0), over(WRITTEN_OVER - 1, 0), over(WRITTEN_OVER, 1), idle(8, WRITTEN_OVER, 0)], NOW_IS, Waits::FRAMES), [0]);
    }

    /// The map is closed on a card that is over its memory, at four frames a second: what it was drawn into goes within half a minute, not after 15.
    #[test]
    fn frames_that_take_long_do_not_keep_what_nobody_wants() {
        let (start, mut all) = (Instant::now(), VecDeque::new());
        let second = Duration::from_secs(1);
        // Ten minutes at sixty a second, then thirty seconds at four.
        (0..600u32).for_each(|n| note(&mut all, start + second * n, n * 60));
        let closed = 600 * 60;
        (0..=30u32).for_each(|n| note(&mut all, start + second * (600 + n), closed + n * 4));
        let (at, now) = (start + second * 630, closed + 120);
        let waits = Waits::by_clock(|time| within(&all, at, now, time));
        assert_eq!(waits, Waits { over: 30, picture: 80, old: OLD });
        let map = Idle { bytes: 8 << 20, last: closed, back: 0, over: false, picture: true };
        assert_eq!((go_beside(&[map], now, waits).len(), go_beside(&[map], now, Waits::FRAMES).len()), (1, 0));
        // A map of shadows is read all that time without being written: it stays.
        assert!(go_beside(&[Idle { picture: false, ..map }], now, waits).is_empty());
        // At sixty a second, and while the game stood still.
        let steady: VecDeque<_> = (0..130u32).map(|n| (start + second * n, n * 60)).collect();
        assert_eq!(Waits::by_clock(|time| within(&steady, start + second * 130, 7800, time)), Waits { over: 300, picture: 1200, old: OLD });
        assert_eq!(Waits::by_clock(|_| 0), Waits { over: 30, picture: 60, old: 300 });
        assert_eq!(Waits::by_clock(|time| within(&VecDeque::new(), start, 5, time)), Waits::FRAMES);
        assert!(is_picture([1920, 1080]) && !is_picture([2048, 2048]) && !is_picture([320, 200]));
    }

    #[test]
    fn a_full_card_gets_them_back_a_few_at_a_time() {
        let sizes = || [20u64, 10, 10, 1].into_iter().map(|m| m << 20);
        assert_eq!([come_back(sizes(), false), come_back(sizes(), true), come_back([64 << 20, 1].into_iter(), true), come_back([].into_iter(), true)], [4, 2, 1, 0]);
    }

    #[test]
    fn with_little_memory_in_the_pc_only_what_is_over_with_goes() {
        let of = |over| Idle { bytes: 8 << 20, last: 0, back: 0, over, picture: false };
        let goes = |mib: u64| [with_room(&of(true), mib << 20, 0), with_room(&of(false), mib << 20, 0)];
        assert_eq!([4096, 1500, 500, 0].map(goes), [[true, true], [true, false], [false, false], [false, false]]);
        // (What Windows has put there already is as much: one changes places with the other.)
        assert!(with_room(&of(false), 1500 << 20, 64 << 20) && !with_room(&of(false), 1500 << 20, 32 << 20) && !with_room(&of(false), 500 << 20, 1 << 30));
    }

    #[test]
    fn what_pictures_share_in_the_engines_memory() {
        let at = |at: u64, bytes: u64| Lies { at, bytes, size: [1, 1], last: 0 };
        // Two in one place, one that reaches beyond, one apart, and one whose place nobody knows.
        assert_eq!(shared([at(100, 50), at(400, 10), at(100, 50), at(140, 20), at(0, 99)].into_iter()), [130, 70]);
        assert_eq!(shared([].into_iter()), [0, 0]);
    }

    #[test]
    fn it_counts_as_before_once_something_is_done_with_it() {
        let used = Used::now();
        assert!(!used.again() && !used.is_least());
        assert!(used.goes_first() && !used.goes_first() && used.is_least());
        assert!(used.again() && !used.again() && !used.is_least());
    }
}
