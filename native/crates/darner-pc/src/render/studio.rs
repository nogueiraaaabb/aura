//! The pause screen's page of the two leads, lit without the engine's rays. From AURA 1.1.6.
//!
//! The engine draws the two before a plain backdrop with its usual lighting: their surfaces, then one draw over the picture for each kind of
//! material, which adds up the lights and the indirect light. On that page it runs neither the program that puts the indirect light together
//! (which the estimate follows) nor the one that measures the exposure, and no light of the page reaches the two: without rays they were black.
//!
//! There those draws, and only there, find a texture of ours where the indirect light would be: a studio's light by the way each surface faces.
//! The page is known by both programs missing for [`PAGE`] frames; in a street or a room they run in each frame, and nothing is touched.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R11G11B10_FLOAT;

use super::super::super::passes::{Is, texture, turn};
use super::super::*;
use super::{Given, Groups, Part, Place, Range, Role, Tables, Wanted, pc_format};

/// `PS_CalculateExposure`.
const EXPOSURE: u64 = 0x00fa_e014_69d3_945d;
/// The programs that light one kind of material (`TL_PS_PBR_MATERIAL_…`, `TL_PS_NoDir_PBR_MATERIAL_…`), by rising sums.
const LIGHTS: [u64; 240] = include!("studio_lights.in");
/// Where they have the indirect light and the surfaces' normals.
const INDIRECT: Place = (0, 126);
const NORMALS: Place = (0, 146);
const PAGE: u32 = 4;
/// So many frames until the light is full.
const RISE: u32 = 20;
const KEPT_FOR: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Light {
    texture: Option<(ID3D12Resource, [u32; 2])>,
    /// The frame it was last made in, and from which normals.
    made: (u64, u32),
    used: Option<Instant>,
    /// Those of other sizes, which lists on their way may still read.
    left: Vec<ID3D12Resource>,
}

#[derive(Default)]
pub(super) struct Studio {
    /// Frames since the indirect light was last put together.
    quiet: AtomicU32,
    holds: AtomicBool,
    light: Mutex<Light>,
}

impl Studio {
    /// A program of the engine's ran.
    pub(super) fn note(&self, role: Role) {
        match role {
            Role::Keeps => drop(self.quiet.fetch_add(1, Relaxed)),
            Role::Resolves => {
                self.quiet.store(0, Relaxed);
                if self.holds.load(Relaxed) {
                    let mut light = self.light.lock().unwrap_or_else(|e| e.into_inner());
                    if light.used.is_none_or(|t| t.elapsed() > KEPT_FOR) {
                        *light = Light::default();
                        self.holds.store(false, Relaxed);
                    }
                }
            }
            _ => {}
        }
    }

    /// How many frames of the page there were, if this is one.
    #[inline]
    fn page(&self) -> Option<u32> {
        self.quiet.load(Relaxed).checked_sub(PAGE)
    }
}

impl Recorder {
    /// Before the arguments of a draw: on the page of the two leads its indirect light becomes ours. The table that names ours, to be forgotten
    /// behind the arguments ([`Self::forget_table`]).
    ///
    /// # Safety
    /// As [`Recorder::arguments`], for a draw that is about to be recorded.
    #[inline]
    pub(in super::super) unsafe fn studio(&mut self, list: &ID3D12GraphicsCommandList7) -> Option<usize> {
        let frames = self.r.estimate.studio.page()?;
        // SAFETY: the caller's.
        unsafe { self.studio_light(list, frames) }
    }

    pub(in super::super) fn forget_table(&mut self, i: usize) {
        (self.tables[0][i].dirty, self.tables[0][i].stamp) = (true, 0);
    }

    #[cold]
    unsafe fn studio_light(&mut self, list: &ID3D12GraphicsCommandList7, frames: u32) -> Option<usize> {
        let r = self.shared();
        let pixel = self.hashes()[2]?;
        if pixel == EXPOSURE {
            r.estimate.studio.quiet.store(0, Relaxed);
            return None;
        }
        LIGHTS.binary_search(&pixel).ok()?;
        if !r.estimate.without_rays.load(Relaxed) || Wanted::now().share <= 0.0 {
            return None;
        }
        // SAFETY: the caller's.
        unsafe {
            let roots = Pipe::Graphics.roots(self.ctx)?;
            let i = roots.table_at(INDIRECT.0)?;
            self.table(Pipe::Graphics, 0, i, &roots);
            let normals = self.seen(0, &roots, NORMALS).filter(|n| matches!(pc_format(n.tex.title.format), 27 | 28) && n.tex.title.samples == 1 && !n.tex.title.volume());
            let Some(normals) = normals else { return why(&r, "the leads' page: no normals where its light reads them") };
            let p = self.passes()?;
            let (size, frame) = (normals.size(), r.space.frames());
            let mut light = r.estimate.studio.light.lock().unwrap_or_else(|e| e.into_inner());
            if light.texture.as_ref().is_none_or(|t| t.1 != size) {
                let made = match texture(&r.device, size, DXGI_FORMAT_R11G11B10_FLOAT) {
                    Ok(made) => made,
                    Err(e) => return why(&r, &format!("the leads' page: {e}")),
                };
                let before = light.texture.replace((made, size));
                light.left.extend(before.map(|t| t.0));
                light.made = (u64::MAX, 0);
                tracing::info!("the leads' page: the two are given our light, {}x{}", size[0], size[1]);
            }
            let ours = light.texture.as_ref()?.0.clone();
            light.used = Some(Instant::now());
            r.estimate.studio.holds.store(true, Relaxed);
            let slot = self.ring_slots(2);
            r.views.shows(slot, &ours, false);
            if light.made != (frame, normals.tex.id) {
                light.made = (frame, normals.tex.id);
                r.views.shows(slot + 1, &ours, true);
                let whole = Range::whole(&normals.tex);
                self.tracker.visit(&normals.tex, whole);
                self.tracker.memory();
                self.tracker.emit(list);
                turn(list, &ours, Is::Home, Is::Written);
                let given = Given::new([((frames + 1) as f32 / RISE as f32).min(1.0), 0.0], size);
                let at = Tables { depth: r.views.card(normals.slot), rays: r.views.card(normals.slot), image: r.views.card(slot + 1) };
                let parts: [Groups; 2] = [(Part::StudioMeasure, [1, 1], 1), (Part::StudioShine, size.map(|s| s.div_ceil(8)), 1)];
                p.record(list, &given, at, &parts);
                turn(list, &ours, Is::Written, Is::Home);
                self.tracker.after_visit(&normals.tex, Range::whole(&normals.tex));
                self.forget_state(1);
            }
            drop(light);
            self.names_ours(i, INDIRECT.1, slot);
            Some(i)
        }
    }

    /// An entry of a table of the draw's names a slot of ours instead.
    unsafe fn names_ours(&mut self, i: usize, entry: u32, slot: u32) {
        self.stamps += 1;
        let stamp = 2 << 40 | self.stamps;
        // SAFETY: a variable of the engine's; the caller's table.
        unsafe {
            let first = get::<u64>(self.r.engine.views);
            let t = &mut self.tables[0][i];
            if t.run != NONE {
                // A ready one becomes one put together for the draw, of the same records.
                let said = u32::from(get::<u16>(t.layout + 8));
                let count = if said == 0 { UNSAID } else { said }.max(entry + 1).min(TITLE - t.run);
                let run = u64::from(t.run);
                t.cells.clear();
                t.cells.extend((0..u64::from(count)).map(|e| Cell { record: first + 32 * (run + e), known: false, slot: NONE, ..EMPTY }));
                t.run = NONE;
            }
            t.words.clear();
            t.stamp = stamp;
            if let Some(cell) = t.cells.get_mut(entry as usize) {
                *cell = Cell { slot, ..EMPTY };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_where_nothing_puts_the_light_together() {
        let s = Studio::default();
        assert!(LIGHTS.is_sorted() && !LIGHTS.contains(&EXPOSURE));
        for _ in 0..50 {
            s.note(Role::Keeps);
            assert_eq!(s.page(), None);
            s.note(Role::Resolves);
        }
        (0..PAGE).for_each(|_| s.note(Role::Keeps));
        assert_eq!(s.page(), Some(0));
        s.note(Role::Resolves);
        assert_eq!(s.page(), None);
    }
}
