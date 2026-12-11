//! AURA additions, run at each of the title's presents.
//!
//! - Even frame pacing (`VICTORY_PACE_FPS=<fps>`, e.g. `15`): frame
//!   generation places its picture halfway between two of the title's
//!   frames, so it looks even only when those frames come at an even rate.
//!   Each present waits for its slot on a fixed grid (`1 / fps` apart),
//!   sleeping to about 2 ms before it (the process runs at a 1 ms timer) and
//!   spinning the rest. A frame later than its slot by more than half an
//!   interval starts the grid again from now.
//! - Dynamic object detail distance (`VICTORY_DYN_LOD=low,high,min,max`,
//!   e.g. `14,15,0.05,0.5`): the title's LOD scale (`crate::title_tune`,
//!   `lod_scale`) follows the frame rate measured over 2 s windows: under
//!   `low` fps it steps down (x0.87, x0.75 when 3 fps or more under), over
//!   `high` it steps up (x1.05), within `min..max`.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Before the title's present.
pub(crate) fn before_present() {
    dyn_lod_tick();
    pace();
}

// ---- pacing ----

/// Sleep up to this long before a slot, then spin.
const SPIN: Duration = Duration::from_millis(2);

fn interval() -> Option<Duration> {
    static INTERVAL: OnceLock<Option<Duration>> = OnceLock::new();
    *INTERVAL.get_or_init(|| {
        let fps: f64 = std::env::var("VICTORY_PACE_FPS").ok()?.trim().parse().ok()?;
        if !(5.0..=120.0).contains(&fps) {
            tracing::warn!(fps, "VICTORY_PACE_FPS: out of 5 to 120; off");
            return None;
        }
        tracing::info!(fps, "AURA frame pacing: the title's presents leave on an even grid (VICTORY_PACE_FPS)");
        Some(Duration::from_secs_f64(1.0 / fps))
    })
}

static NEXT: Mutex<Option<Instant>> = Mutex::new(None);

/// How long to wait given the slot `next` and the time `now`, and the slot after.
/// Even pacing (`VICTORY_EVEN_PACING`, on unless `0`): a late frame never makes
/// the next one shorter to catch up (presents 56 and 44 ms apart in turn on a
/// 50 ms grid); the grid starts again from the late present. As AURA's NVIDIA
/// build (`pace.rs`).
fn even() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_EVEN_PACING").map_or(true, |v| v.trim() != "0"))
}

fn plan(next: Option<Instant>, now: Instant, interval: Duration) -> (Duration, Instant) {
    plan_with(next, now, interval, even())
}

fn plan_with(next: Option<Instant>, now: Instant, interval: Duration, even: bool) -> (Duration, Instant) {
    match next {
        Some(slot) if slot >= now => (slot - now, slot + interval),
        Some(slot) if !even && now - slot < interval / 2 => (Duration::ZERO, slot + interval),
        _ => (Duration::ZERO, now + interval),
    }
}

fn pace() {
    let Some(interval) = interval() else { return };
    let now = Instant::now();
    let wait = {
        let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
        let (wait, after) = plan(*next, now, interval);
        *next = Some(after);
        wait
    };
    if wait.is_zero() {
        return;
    }
    let until = now + wait;
    if wait > SPIN {
        std::thread::sleep(wait - SPIN);
    }
    while Instant::now() < until {
        std::hint::spin_loop();
    }
}

// ---- dynamic LOD ----

const WINDOW: Duration = Duration::from_secs(2);
/// A frame longer than this (a load, a pause, a menu) starts a new window.
const GAP: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Config {
    low: f32,
    high: f32,
    min: f32,
    max: f32,
}

struct Gov {
    scale: f32,
    last: Option<Instant>,
    start: Option<Instant>,
    frames: u32,
    changes: u32,
    /// The window's frame times (ms): its median decides, so the long
    /// frames of a camera cut or a load inside the window do not.
    times: Vec<f32>,
}

/// The lowest scale the governor holds, whatever `min` says: under 0.5 the
/// title's characters fall to their coarsest models (and vanish in
/// cutscenes) and streamed models arrive late (as the NVIDIA build).
const FLOOR: f32 = 0.5;

static GOV: Mutex<Option<Gov>> = Mutex::new(None);

fn parse(text: &str) -> Option<Config> {
    let v: Vec<f32> = text.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [low, high, min, max] = v.as_slice() else { return None };
    let c = Config { low: *low, high: *high, min: min.max(FLOOR), max: max.max(FLOOR) };
    (c.low > 1.0 && c.high > c.low && c.min >= 0.01 && c.max >= c.min && c.max <= 4.0).then_some(c)
}

fn config() -> Option<Config> {
    static CONFIG: OnceLock<Option<Config>> = OnceLock::new();
    *CONFIG.get_or_init(|| {
        let text = std::env::var("VICTORY_DYN_LOD").ok()?;
        let c = parse(&text);
        match c {
            Some(c) => tracing::info!(
                low = c.low, high = c.high, min = c.min, max = c.max,
                "AURA dynamic object detail distance: on (the title's LOD scale follows the frame rate)"
            ),
            None => tracing::warn!(value = %text, "VICTORY_DYN_LOD: expected low,high,min,max (e.g. 14,15,0.05,0.5); off"),
        }
        c
    })
}

/// The next scale given the one now and the frame rate measured.
fn step(c: Config, was: f32, fps: f32) -> f32 {
    if fps < c.low {
        let k = if fps < c.low - 3.0 { 0.87 } else { 0.93 };
        (was * k).max(c.min)
    } else if fps > c.high {
        (was * 1.08).min(c.max)
    } else {
        was
    }
}

fn dyn_lod_tick() {
    let Some(c) = config() else { return };
    let now = Instant::now();
    let mut slot = GOV.lock().unwrap_or_else(|e| e.into_inner());
    let g = slot.get_or_insert_with(|| Gov { scale: c.max, last: None, start: None, frames: 0, changes: 0, times: Vec::new() });
    let since = g.last.map(|last| now.duration_since(last));
    let gap = since.is_none_or(|d| d > GAP);
    g.last = Some(now);
    if gap {
        g.start = Some(now);
        g.frames = 0;
        g.times.clear();
        return;
    }
    g.frames += 1;
    if let Some(d) = since {
        g.times.push(d.as_secs_f32() * 1000.0);
    }
    let start = *g.start.get_or_insert(now);
    let elapsed = now.duration_since(start);
    if elapsed < WINDOW {
        return;
    }
    let mean_fps = g.frames as f32 / elapsed.as_secs_f32();
    g.times.sort_by(f32::total_cmp);
    let median_ms = g.times.get(g.times.len() / 2).copied().unwrap_or(0.0);
    let fps = if median_ms > 0.0 { 1000.0 / median_ms } else { mean_fps };
    g.times.clear();
    g.start = Some(now);
    g.frames = 0;
    let was = g.scale;
    let next = step(c, was, fps);
    if (next - was).abs() > 1e-4 || g.changes == 0 {
        g.scale = next;
        g.changes += 1;
        crate::title_tune::set_quiet("lod_scale", next);
        if g.changes <= 30 || g.changes % 25 == 0 {
            tracing::info!(
                fps = format_args!("{fps:.1}"),
                from = format_args!("{was:.3}"),
                to = format_args!("{next:.3}"),
                changes = g.changes,
                "AURA dynamic object detail distance"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pacing_grid() {
        let t = Instant::now();
        let i = Duration::from_millis(66);
        assert_eq!(plan(None, t, i), (Duration::ZERO, t + i));
        let slot = t + Duration::from_millis(10);
        assert_eq!(plan(Some(slot), t, i), (Duration::from_millis(10), slot + i));
        let late = t + Duration::from_millis(20);
        assert_eq!(plan_with(Some(t), late, i, false), (Duration::ZERO, t + i));
        assert_eq!(plan_with(Some(t), late, i, true), (Duration::ZERO, late + i));
        let very_late = t + Duration::from_millis(50);
        assert_eq!(plan_with(Some(t), very_late, i, false), (Duration::ZERO, very_late + i));
    }

    #[test]
    fn dyn_lod_config_and_steps() {
        // min and max are held at the floor at least.
        let c = parse("14,15,0.05,0.5").unwrap();
        assert_eq!(c, Config { low: 14.0, high: 15.0, min: 0.5, max: 0.5 });
        assert!(parse("15,14,0.05,0.5").is_none());
        assert!(parse("14,15").is_none());
        let c = parse("15,19,0.5,0.75").unwrap();
        assert!((step(c, 0.75, 14.0) - 0.6975).abs() < 1e-4);
        assert!((step(c, 0.75, 10.0) - 0.6525).abs() < 1e-4);
        assert_eq!(step(c, 0.52, 5.0), 0.5);
        assert_eq!(step(c, 0.75, 25.0), 0.75);
        assert!((step(c, 0.6, 20.0) - 0.648).abs() < 1e-4);
        assert_eq!(step(c, 0.6, 17.0), 0.6);
    }
}
