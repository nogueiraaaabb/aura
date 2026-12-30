//! Lone bright and dark points taken out of the picture before an upscaler reads it (`shaders/lone.hlsl`), on a card without rays. From AURA 1.1.4.
//!
//! Without rays the light in the shade and near windows is made of few points a frame, and single pixels of it come out many times brighter or darker
//! than all around them. FSR, XeSS and the others take each for detail and keep it: people, cars and window frames glitter. They read a copy of ours
//! without them; the engine's own picture is not written. `DARNER_PC_RENDER_LONE=0` leaves it out.
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

use super::clock;
use super::passes::{Is, Pass, Seen, plain, texture, turn};
use super::textures::Tex;

const PROGRAM: &[u8] = include_bytes!("../../shaders/lone.dxil");
/// A point keeps at most so many times the brightness of its brightest neighbour.
const MOST: f32 = 2.0;

struct Copy {
    texture: ID3D12Resource,
    of: ([u32; 2], DXGI_FORMAT),
}

#[derive(Default)]
struct Kept {
    pass: Option<Pass>,
    copy: Option<Copy>,
    /// Those that lists on their way may still use.
    left: Vec<(Instant, Copy)>,
    broken: bool,
}

// SAFETY: D3D12's objects are free-threaded.
unsafe impl Send for Kept {}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !super::light::rays() && std::env::var("DARNER_PC_RENDER_LONE").map_or(true, |v| v.trim() != "0"))
}

/// The first `render` pixels of `color`, which is at home before and after, without them: a texture of ours at home. None: the picture is read as it is.
pub(super) fn without(device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, color: &Tex, render: [u32; 2]) -> Option<ID3D12Resource> {
    if !wanted() {
        return None;
    }
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = kept.get_or_insert_default();
    if kept.broken {
        return None;
    }
    let format = plain(DXGI_FORMAT(color.view_format(0, false, 0).unwrap_or(color.format) as i32));
    match record(kept, device, list, (&color.resource, format), [color.title.width as u32, color.title.height], render) {
        Ok(copy) => Some(copy),
        Err(why) => {
            kept.broken = true;
            tracing::warn!("lone points: they stay in the picture from now on: {why}");
            None
        }
    }
}

fn record(kept: &mut Kept, device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, color: Seen, size: [u32; 2], render: [u32; 2]) -> Result<ID3D12Resource, String> {
    clock::part("lone points");
    let of = (size, color.1);
    kept.left.retain(|(since, _)| since.elapsed() < Duration::from_secs(5));
    if kept.copy.as_ref().is_some_and(|c| c.of != of) {
        kept.left.extend(kept.copy.take().map(|c| (Instant::now(), c)));
    }
    if kept.pass.is_none() {
        kept.pass = Some(Pass::new(device, PROGRAM, 3, 1, 1)?);
        tracing::info!("lone points: taken out of the picture the upscaler reads ({of:?})");
    }
    if kept.copy.is_none() {
        kept.copy = Some(Copy { texture: texture(device, size, color.1)?, of });
    }
    let (Some(pass), Some(Copy { texture: into, .. })) = (&mut kept.pass, &kept.copy) else { return Err("no program".into()) };
    turn(list, color.0, Is::Home, Is::Read);
    turn(list, into, Is::Home, Is::Written);
    pass.run(device, list, &[render[0], render[1], MOST.to_bits()], &[Some(color)], &[(into, color.1)], render.map(|s| s.div_ceil(8)));
    turn(list, into, Is::Written, Is::Home);
    turn(list, color.0, Is::Read, Is::Home);
    Ok(into.clone())
}

#[cfg(test)]
#[path = "lone_tests.rs"]
mod tests;
