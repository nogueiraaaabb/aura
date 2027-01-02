//! The world loads before the player is there, where he has been before. AURA's own.
//!
//! The engine asks for what stands at a place when the player is nearly there, and the drive needs its time. So it is written down which reads came while
//! he was where, by squares of the map. When he moves towards such a square once more, a thread of low urgency reads the same before: what the archives
//! have packed is unpacked into memory ([`super::again`]) if the PC has some to spare, and else Windows at least has the bytes in its own. The engine
//! still asks for everything itself and finds it done; nothing is given to it that it did not ask for.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::files::File;
use super::reads::{Packing, Read, Source};

/// Metres of a square's side.
const SIDE: f32 = 64.0;
/// So many reads are written down for a square, and in all: some 700 squares. Then the square farthest from the player goes for a new one. (A drive
/// of five minutes has 300,000, which was the limit once, and nothing was learned after it.)
const IN_ONE: usize = 4096;
const IN_ALL: usize = 3_000_000;
/// How often the thread looks.
const LOOKS: Duration = Duration::from_millis(250);
/// From so many metres a second on he is on his way somewhere, and with more between two looks he was put there.
const MOVES: f32 = 3.0;
const JUMP: f32 = 60.0;
/// Seconds ahead: the nearest, and the farthest at most.
const NEAR: f32 = 2.0;
const FAR: f32 = 6.0;
/// What was brought should be asked for by then, and is not brought again before.
const WANTED: Duration = Duration::from_secs(20);
const SAVES: Duration = Duration::from_secs(60);
const LETTERS: &[u8; 16] = b"aura places 1\0\0\0";

/// So much is brought at one look with so many bytes of the PC's memory free. (A PC of 16 GB has less than 1 GiB free in play. What Windows keeps of a
/// file takes the place of what it has kept for the longest; but with next to nothing free it would take the game's own.)
fn at_a_look(free: u64) -> u64 {
    match free >> 20 {
        1024.. => 24 << 20,
        300.. => 8 << 20,
        _ => 0,
    }
}

pub(super) type Square = (i16, i16);

/// A read: the file's number in the list, from where, how much is stored and unpacked, and whether it is a stream.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Item {
    file: u32,
    at: u64,
    stored: u32,
    bytes: u32,
    packing: u8,
}

/// A file by its name, length and time.
type Name = (Box<str>, u64, u64);

#[derive(Default)]
struct Book {
    names: Vec<Name>,
    /// Those of them this run has opened.
    files: Vec<Option<&'static File>>,
    by_file: HashMap<usize, u32>,
    items: Vec<Item>,
    numbers: HashMap<Item, u32>,
    squares: HashMap<Square, Vec<u32>>,
    all: usize,
    changed: bool,
}

fn square(x: f32, y: f32) -> Option<Square> {
    let one = |v: f32| (v.is_finite() && v.abs() < 1e5).then(|| (v / SIDE).floor() as i16);
    Some((one(x)?, one(y)?))
}

fn packed(packing: Packing) -> u8 {
    match packing {
        Packing::None => 0,
        Packing::Stream => 255,
        Packing::Blocks(n) => n,
    }
}

impl Book {
    fn file(&mut self, file: &'static File) -> u32 {
        if let Some(&n) = self.by_file.get(&(std::ptr::from_ref(file) as usize)) {
            return n;
        }
        let name = (file.name.clone(), file.bytes, file.time);
        let n = self.names.iter().position(|one| *one == name).unwrap_or_else(|| {
            self.names.push(name);
            self.files.push(None);
            self.names.len() - 1
        });
        self.files[n] = Some(file);
        self.by_file.insert(std::ptr::from_ref(file) as usize, n as u32);
        n as u32
    }

    /// This was asked for in that square. Gives its number.
    fn note(&mut self, item: Item, at: Square) -> u32 {
        let n = *self.numbers.entry(item).or_insert_with(|| {
            self.items.push(item);
            self.items.len() as u32 - 1
        });
        if self.all >= IN_ALL {
            self.farthest_goes(at);
        }
        let here = self.squares.entry(at).or_default();
        if here.len() < IN_ONE && !here.contains(&n) {
            here.push(n);
            self.all += 1;
            self.changed = true;
        }
        n
    }

    fn farthest_goes(&mut self, from: Square) {
        let far = |at: &Square| (i32::from(at.0) - i32::from(from.0)).pow(2) + (i32::from(at.1) - i32::from(from.1)).pow(2);
        if let Some(at) = self.squares.keys().copied().filter(|&at| at != from).max_by_key(far) {
            self.all -= self.squares.remove(&at).map_or(0, |gone| gone.len());
        }
    }

    fn written(&self) -> Vec<u8> {
        let mut out = LETTERS.to_vec();
        let mut put = |bytes: &[u8]| out.extend_from_slice(bytes);
        put(&(self.names.len() as u32).to_le_bytes());
        for (name, bytes, time) in &self.names {
            put(&(name.len() as u32).to_le_bytes());
            put(name.as_bytes());
            put(&bytes.to_le_bytes());
            put(&time.to_le_bytes());
        }
        put(&(self.items.len() as u32).to_le_bytes());
        for i in &self.items {
            put(&i.file.to_le_bytes());
            put(&i.at.to_le_bytes());
            put(&i.stored.to_le_bytes());
            put(&i.bytes.to_le_bytes());
            put(&[i.packing]);
        }
        put(&(self.squares.len() as u32).to_le_bytes());
        for ((x, y), here) in &self.squares {
            put(&x.to_le_bytes());
            put(&y.to_le_bytes());
            put(&(here.len() as u32).to_le_bytes());
            here.iter().for_each(|n| put(&n.to_le_bytes()));
        }
        let sum = sum_of(&out);
        out.extend_from_slice(&sum);
        out
    }

    /// `None`: that is no such file, or a damaged one.
    fn read(all: &[u8]) -> Option<Book> {
        let (all, sum) = all.split_at_checked(all.len().checked_sub(32)?)?;
        if sum_of(all) != sum {
            return None;
        }
        let mut left = all.strip_prefix(LETTERS)?;
        fn take<'a>(left: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            let (one, rest) = left.split_at_checked(n)?;
            *left = rest;
            Some(one)
        }
        fn four(left: &mut &[u8]) -> Option<u32> {
            Some(u32::from_le_bytes(take(left, 4)?.try_into().ok()?))
        }
        fn eight(left: &mut &[u8]) -> Option<u64> {
            Some(u64::from_le_bytes(take(left, 8)?.try_into().ok()?))
        }
        let mut book = Book::default();
        for _ in 0..four(&mut left)? {
            let n = four(&mut left)? as usize;
            let name = std::str::from_utf8(take(&mut left, n)?).ok()?.into();
            book.names.push((name, eight(&mut left)?, eight(&mut left)?));
            book.files.push(None);
        }
        for n in 0..four(&mut left)? {
            let (file, at, stored, bytes) = (four(&mut left)?, eight(&mut left)?, four(&mut left)?, four(&mut left)?);
            let item = Item { file, at, stored, bytes, packing: take(&mut left, 1)?[0] };
            (file as usize).lt(&book.names.len()).then_some(())?;
            book.items.push(item);
            book.numbers.insert(item, n);
        }
        for _ in 0..four(&mut left)? {
            let at = four(&mut left)?;
            let at = (at as u16 as i16, (at >> 16) as u16 as i16);
            let n = four(&mut left)?;
            let here = (0..n).map(|_| four(&mut left).filter(|&n| (n as usize) < book.items.len())).collect::<Option<Vec<_>>>()?;
            book.all += here.len();
            book.squares.insert(at, here);
        }
        Some(book)
    }
}

fn sum_of(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}

/// Where he goes: where he was at the last look, and metres a second, evened out.
#[derive(Default)]
struct Way {
    was: Option<[f32; 2]>,
    speed: [f32; 2],
}

impl Way {
    /// He is there now, `seconds` after the last time. The squares he comes to within `reach` seconds, the nearest first.
    fn step(&mut self, at: [f32; 2], seconds: f32, reach: f32) -> Vec<Square> {
        let Some(was) = self.was.replace(at) else { return Vec::new() };
        let went = [at[0] - was[0], at[1] - was[1]];
        if went[0].hypot(went[1]) > JUMP || seconds <= 0.0 {
            self.speed = [0.0; 2];
            return Vec::new();
        }
        for (speed, went) in self.speed.iter_mut().zip(went) {
            *speed += (went / seconds - *speed) * 0.4;
        }
        if self.speed[0].hypot(self.speed[1]) < MOVES {
            return Vec::new();
        }
        let here = square(at[0], at[1]);
        let mut all = Vec::new();
        let mut ahead = NEAR;
        while ahead <= reach {
            let there = square(at[0] + self.speed[0] * ahead, at[1] + self.speed[1] * ahead);
            if let Some(there) = there.filter(|&there| Some(there) != here && !all.contains(&there)) {
                all.push(there);
            }
            ahead += 0.5;
        }
        all
    }
}

/// What was brought, and whether it was of use.
struct Brought {
    since: HashMap<u32, Instant>,
    used: HashSet<u32>,
    reach: f32,
}

impl Brought {
    /// Forgets what is old. Was more than half of it for nothing, he goes another way than it looks, and it reaches half as far; else a little farther.
    fn judge(&mut self, now: Instant) {
        let old: Vec<u32> = self.since.iter().filter(|(_, at)| now.duration_since(**at) >= WANTED).map(|(n, _)| *n).collect();
        if old.len() < 64 {
            return;
        }
        let used = old.iter().filter(|n| self.used.contains(n)).count();
        self.reach = if used * 2 < old.len() { (self.reach / 2.0).max(NEAR) } else { (self.reach + 1.0).min(FAR) };
        for n in old {
            self.since.remove(&n);
            self.used.remove(&n);
        }
    }
}

static ASKED: Mutex<Vec<(&'static File, u64, u32, u32, Packing)>> = Mutex::new(Vec::new());
static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static FREE: AtomicU64 = AtomicU64::new(0);
static AHEAD: AtomicU64 = AtomicU64::new(0);

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The engine asks for these. (Only written down: the thread does the rest.)
pub(super) fn asked<'a>(reads: impl Iterator<Item = &'a Read>) {
    let mut all = lock(&ASKED);
    for read in reads {
        if let Source::File(file, at) = read.from
            && read.stored > 0
            && all.len() < 1 << 16
            && !file.each_by_itself()
        {
            all.push((file, at, read.stored, read.bytes, read.packing));
        }
    }
}

/// Where the camera is.
fn camera(base: usize) -> Option<[f32; 2]> {
    use windows_sys::Win32::System::{Diagnostics::Debug::ReadProcessMemory, Threading::GetCurrentProcess};
    /// The engine's viewer, and its place in it.
    const VIEWER: usize = 0x99f_ecd8;
    const PLACE: usize = 0xbe0;
    fn have<const N: usize>(at: usize) -> Option<[u8; N]> {
        let (mut out, mut got) = ([0; N], 0);
        // SAFETY: room for the answer; Windows itself says if there is nothing at the address.
        let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as _, out.as_mut_ptr().cast(), N, &mut got) };
        (ok != 0 && got == N).then_some(out)
    }
    let viewer = usize::from_le_bytes(have(base + VIEWER)?);
    let place: [u8; 8] = have(viewer.checked_add(PLACE).filter(|_| viewer != 0)?)?;
    let [x, y] = [0, 4].map(|n| f32::from_le_bytes(place[n..n + 4].try_into().expect("four")));
    // (Before there is a world it is at nought, or at 262144.)
    square(x, y).filter(|_| x != 0.0 || y != 0.0).map(|_| [x, y])
}

/// Who brings it: whether the drive has nothing else to do, and a read ahead (into memory, or only through Windows).
pub(super) trait Brings {
    fn idle(&self) -> bool;
    fn bring(&self, read: &Read, into_memory: bool, room: &mut Vec<u8>);
}

/// What one thread does, until the process ends.
pub(super) fn work(folder: &Path, base: impl Fn() -> usize, brings: &impl Brings) -> ! {
    let at: PathBuf = folder.join("places.bin");
    let mut book = std::fs::read(&at).ok().and_then(|all| Book::read(&all)).unwrap_or_default();
    tracing::info!("files: {} squares of the map with {} reads are known from before", book.squares.len(), book.all);
    let mut way = Way::default();
    let mut brought = Brought { since: HashMap::new(), used: HashSet::new(), reach: FAR };
    let (mut looked, mut saved, mut told, mut room) = (Instant::now(), Instant::now(), false, Vec::new());
    loop {
        std::thread::sleep(LOOKS);
        let asked = std::mem::take(&mut *lock(&ASKED));
        let seconds = looked.elapsed().as_secs_f32();
        looked = Instant::now();
        let Some(place) = Some(base()).filter(|&base| base != 0).and_then(camera) else { continue };
        if !told {
            told = true;
            tracing::info!("files: the world is loaded ahead from here on; the camera is at {:.0} {:.0}", place[0], place[1]);
        }
        let here = square(place[0], place[1]).expect("looked at");
        for (file, at, stored, bytes, packing) in asked {
            let item = Item { file: book.file(file), at, stored, bytes, packing: packed(packing) };
            let n = book.note(item, here);
            if brought.since.contains_key(&n) && brought.used.insert(n) {
                COUNTS[1].fetch_add(1, Relaxed);
            }
        }
        brought.judge(looked);
        let free = super::again::free();
        let squares = way.step(place, seconds, brought.reach);
        let mut left = at_a_look(free);
        FREE.store(free, Relaxed);
        AHEAD.store(squares.iter().filter(|at| book.squares.contains_key(at)).count() as u64, Relaxed);
        'all: for n in squares.iter().filter_map(|at| book.squares.get(at)).flatten() {
            if brought.since.contains_key(n) {
                continue;
            }
            let i = book.items[*n as usize];
            let Some(file) = book.files[i.file as usize].filter(|f| !f.each_by_itself()) else { continue };
            // (Whoever plays comes first, and he may have turned around since.)
            if left < u64::from(i.stored) || !brings.idle() || looked.elapsed() >= LOOKS {
                break 'all;
            }
            left -= u64::from(i.stored);
            let packing = match i.packing {
                0 => Packing::None,
                255 => Packing::Stream,
                n => Packing::Blocks(n),
            };
            brings.bring(&Read { from: Source::File(file, i.at), stored: i.stored, packing, to: 0, bytes: i.bytes }, free >= 3 << 30, &mut room);
            brought.since.insert(*n, Instant::now());
            COUNTS[0].fetch_add(1, Relaxed);
            COUNTS[2].fetch_add(u64::from(i.stored), Relaxed);
        }
        if book.changed && saved.elapsed() >= SAVES {
            (book.changed, saved) = (false, Instant::now());
            let new = at.with_extension("new");
            if let Err(why) = std::fs::write(&new, book.written()).and_then(|()| std::fs::rename(&new, &at)) {
                tracing::warn!(%why, "files: what was asked for where is not written down");
            }
        }
    }
}

pub(super) fn line() -> String {
    let [brought, used, bytes] = [0, 1, 2].map(|n| COUNTS[n].swap(0, Relaxed));
    let (free, ahead) = (FREE.load(Relaxed) >> 20, AHEAD.load(Relaxed));
    format!("{brought} read before the player came ({} MiB), {used} of such were asked for, {ahead} known squares before him, {free} MiB of the PC's memory free", bytes >> 20)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_asked_for_in_a_square_is_known_in_the_next_run() {
        let mut book = Book { names: vec![("x64a.rpf".into(), 9, 8)], files: vec![None], ..Book::default() };
        let item = |at| Item { file: 0, at, stored: 5, bytes: 9, packing: 255 };
        for at in [1, 2, 1] {
            book.note(item(at), (-3, 7));
        }
        book.note(item(2), (4, 4));
        let mut full = Book::read(&book.written()).expect("as it was");
        full.all = IN_ALL + 1;
        full.note(item(3), (5, 4));
        assert!(!full.squares.contains_key(&(-3, 7)) && full.squares.len() == 2, "the farthest went");
        let bytes = book.written();
        let again = Book::read(&bytes).expect("the same");
        assert_eq!((&again.names, &again.items, again.all), (&book.names, &book.items, 3));
        assert_eq!((&again.squares[&(-3, 7)], &again.squares[&(4, 4)]), (&vec![0, 1], &vec![1]));
        let mut bad = bytes.clone();
        bad[30] ^= 1;
        assert!(Book::read(&bad).is_none() && Book::read(&bytes[..40]).is_none() && Book::read(&[]).is_none());
    }

    #[test]
    fn he_comes_to_the_squares_before_him_unless_he_was_put_there() {
        let mut way = Way::default();
        let mut last = Vec::new();
        for n in 0..20 {
            last = way.step([n as f32 * 10.0, 10.0], 0.25, FAR);
        }
        // 40 metres a second, at 190: what lies between 270 and 430.
        assert_eq!(last, [(4, 0), (5, 0), (6, 0)]);
        assert!(way.step([5000.0, 10.0], 0.25, FAR).is_empty() && way.step([5000.5, 10.0], 0.25, FAR).is_empty());
    }

    #[test]
    fn it_reaches_less_far_where_most_was_for_nothing() {
        let now = Instant::now();
        let mut brought = Brought { since: (0..100).map(|n| (n, now)).collect(), used: (0..40).collect(), reach: FAR };
        brought.judge(now);
        assert!(brought.reach == FAR && brought.since.len() == 100);
        brought.judge(now + WANTED);
        assert!(brought.reach == FAR / 2.0 && brought.since.is_empty() && brought.used.is_empty());
    }
}
