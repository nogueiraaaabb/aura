//! The pictures of the world's first frame, made while the game still loads. AURA's own.
//!
//! A picture gets its memory when something is done with it for the first time, and with nearly all of them that is in one frame: the first one of the
//! world made 592 to 801 MiB and took 0.7 to 1.7 s. Which ones those were is written down, by what they look like, and in the next run as many of each
//! kind are made before, a few in each frame, as soon as the engine has an object for them.
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::textures::Shape;

/// A frame that makes so much is the world's first. (What the game makes of them as it starts is 104.)
const FIRST: u64 = 256 << 20;
/// So much is made ahead in a frame, and one at the least.
const AT_A_TIME: u64 = 32 << 20;
/// Smaller ones cost little when they are wanted.
const LEAST: u64 = 1 << 20;
const LETTERS: &str = "aura first pictures 2";

#[derive(Default)]
pub(super) struct First(Mutex<All>);

#[derive(Default)]
struct All {
    begun: bool,
    over: bool,
    at: Option<PathBuf>,
    /// How many of each kind are still to be made ahead.
    wanted: HashMap<Shape, u32>,
    /// Objects of pictures the engine has spoken of.
    said: VecDeque<usize>,
    /// Kinds made in this frame, and ahead so far.
    now: Vec<Shape>,
    ahead: Vec<Shape>,
    bytes: u64,
}

fn words(s: &Shape) -> [u64; 8] {
    [s.dimension.into(), s.width, s.height.into(), s.depth.into(), s.mips.into(), s.format.into(), s.samples.into(), s.flags.into()]
}

fn written(all: &[Shape]) -> String {
    let lines = all.iter().map(|s| words(s).map(|w| w.to_string()).join(" "));
    std::iter::once(LETTERS.to_owned()).chain(lines).collect::<Vec<_>>().join("\n")
}

/// `None`: that is no such list.
fn read(text: &str) -> Option<HashMap<Shape, u32>> {
    let mut lines = text.lines();
    lines.next().filter(|first| *first == LETTERS)?;
    let mut all = HashMap::new();
    for line in lines {
        let w: Vec<u64> = line.split(' ').map(|w| w.parse().ok()).collect::<Option<_>>()?;
        let [dimension, width, height, depth, mips, format, samples, flags] = w[..].try_into().ok()?;
        let small = |w: u64| u32::try_from(w).ok();
        let shape = Shape {
            dimension: small(dimension)?,
            width,
            height: small(height)?,
            depth: small(depth)?,
            mips: small(mips)?,
            format: small(format)?,
            samples: small(samples)?,
            flags: small(flags)?,
        };
        *all.entry(shape).or_default() += 1;
    }
    Some(all)
}

impl First {
    fn lock(&self) -> MutexGuard<'_, All> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where the list is. (Without this nothing is made ahead.)
    pub(super) fn begin(&self, folder: &Path) {
        let at = folder.join("first-pictures.txt");
        let mut all = self.lock();
        all.wanted = std::fs::read_to_string(&at).ok().and_then(|text| read(&text)).unwrap_or_default();
        (all.begun, all.at) = (true, Some(at));
    }

    /// The engine has an object for a picture.
    pub(super) fn said(&self, object: usize) {
        let mut all = self.lock();
        if all.begun && !all.over && !all.wanted.is_empty() {
            all.said.push_back(object);
        }
    }

    /// One was made because somebody wanted it, or `ahead`.
    pub(super) fn made(&self, shape: Shape, bytes: u64, ahead: bool) {
        let mut all = self.lock();
        if !all.begun || all.over || bytes < LEAST {
            return;
        }
        if ahead {
            all.ahead.push(shape);
        } else {
            all.now.push(shape);
            all.bytes += bytes;
            if let Some(n) = all.wanted.get_mut(&shape) {
                *n = n.saturating_sub(1);
            }
        }
    }

    /// A frame ended. `make`: makes the picture of an object, if it has the kind that is asked for, and says its bytes; `None`: that object has none such.
    pub(super) fn frame(&self, kind: impl Fn(usize) -> Option<Shape>, make: impl Fn(usize, Shape) -> Option<u64>) {
        let mut all = self.lock();
        if !all.begun || all.over {
            return;
        }
        let (now, bytes) = (std::mem::take(&mut all.now), std::mem::take(&mut all.bytes));
        // (If most were made before, no frame makes so many, and the list stays as it is.)
        if bytes >= FIRST {
            all.over = true;
            let (ahead, at) = (std::mem::take(&mut all.ahead), all.at.take());
            drop(all);
            tracing::info!("PC renderer: the world's first pictures: {} were made ahead, {} with {} MiB in its first frame", ahead.len(), now.len(), bytes >> 20);
            if let Some(Err(why)) = at.map(|at| std::fs::write(at, written(&[ahead, now].concat()))) {
                tracing::warn!("PC renderer: the world's first pictures are not written down: {why}");
            }
            return;
        }
        let before = all.ahead.len();
        let (mut made, mut looks) = (0, all.said.len().min(256));
        while made < AT_A_TIME && looks > 0 {
            looks -= 1;
            let Some(object) = all.said.pop_front() else { break };
            // (Nothing of anybody else's is asked with the lock in hand: he may hold his own and want this one.)
            drop(all);
            let shape = kind(object);
            all = self.lock();
            let Some(shape) = shape else { continue };
            let Some(n) = all.wanted.get_mut(&shape).filter(|n| **n > 0) else { continue };
            *n -= 1;
            drop(all);
            made += make(object, shape).unwrap_or(0);
            all = self.lock();
        }
        if before / 25 != all.ahead.len() / 25 {
            tracing::info!("PC renderer: the world's first pictures: {} made ahead so far", all.ahead.len());
        }
        if all.ahead.len() > before && all.wanted.values().all(|n| *n == 0) {
            tracing::info!("PC renderer: the world's first pictures: {} of the last run's were made ahead, none is missing", all.ahead.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_run_makes_those_of_the_last_ones_first_frame_ahead() {
        let folder = std::env::temp_dir().join(format!("aura-first-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let _ = std::fs::remove_file(folder.join("first-pictures.txt"));
        let shape = |width| Shape { dimension: 3, width, height: 1080, depth: 1, mips: 1, format: 10, samples: 1, flags: 1 };
        let run = |objects: &[(usize, u64)]| {
            let first = First::default();
            first.begin(&folder);
            objects.iter().for_each(|&(object, _)| first.said(object));
            let made = std::cell::RefCell::new(Vec::new());
            let kind = |object| objects.iter().find(|o| o.0 == object).map(|o| shape(o.1));
            for _ in 0..8 {
                first.frame(kind, |object, shape| {
                    first.made(shape, 20 << 20, true);
                    made.borrow_mut().push(object);
                    Some(20 << 20)
                });
            }
            (first, made.into_inner())
        };
        let (first, made) = run(&[(1, 64), (2, 64)]);
        assert!(made.is_empty());
        [64, 64, 128].iter().for_each(|&w| first.made(shape(w), 100 << 20, false));
        first.made(shape(7), 100, false);
        first.frame(|_| None, |_, _| None);
        // Two of one kind and one of another, whatever else there is; and the list stays what it was.
        for _ in 0..2 {
            let (first, made) = run(&[(1, 64), (2, 64), (3, 64), (4, 7), (5, 128)]);
            assert_eq!(made, [1, 2, 5]);
            // (A kind no object of the next run has.)
            first.made(shape(9), FIRST, false);
            first.frame(|_| None, |_, _| None);
        }
        assert!(read("something else").is_none() && read(&written(&[shape(1), shape(1)])).is_some_and(|all| all[&shape(1)] == 2));
        let _ = std::fs::remove_dir_all(folder);
    }
}
