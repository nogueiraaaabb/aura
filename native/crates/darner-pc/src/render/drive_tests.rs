//! What each generator makes of a car that drives on and of somebody the camera goes past, against what was really there at that time. Only where
//! `AURA_DRIVE` names a folder for the pictures.
use super::*;
use crate::render::{anr, mend, mvfg};

const SIZE: [u32; 2] = [1280, 720];
const RENDER: [u32; 2] = [854, 480];
const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R10G10B10A2_UNORM;
const NEAR: f32 = 0.05;
const FAR: f32 = 10_000.0;

/// A camera 1.6 m above a road, `[to the right, on]` metres from the start. The car (or whoever it is) goes with it.
#[derive(Clone, Copy)]
pub(in crate::render) struct Scene {
    now: [f32; 2],
    before: [f32; 2],
}

struct Hit {
    color: [f32; 3],
    far: f32,
    /// It goes with the camera.
    along: bool,
}

fn noise(x: f32, y: f32) -> f32 {
    let at = |x: f32, y: f32| ((x * 127.1 + y * 311.7).sin() * 43758.547).fract().abs();
    let (i, j) = (x.floor(), y.floor());
    let s = |f: f32| f * f * (3.0 - 2.0 * f);
    let (u, v) = (s(x - i), s(y - j));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(at(i, j), at(i + 1.0, j), u), mix(at(i, j + 1.0), at(i + 1.0, j + 1.0), u), v)
}

impl Scene {
    pub(in crate::render) fn step(n: u32, step: [f32; 2]) -> Scene {
        Scene { now: step.map(|s| s * n as f32), before: step.map(|s| s * (n as f32 - 1.0)) }
    }

    fn between(&self, t: f32) -> Scene {
        Scene { now: [0, 1].map(|i| self.before[i] + (self.now[i] - self.before[i]) * t), ..*self }
    }

    fn sees(&self, x: f32, y: f32) -> Hit {
        let tan = (DEGREES.to_radians() / 2.0).tan();
        let (right, up) = ((x * 2.0 - 1.0) * tan * ASPECT, (1.0 - y * 2.0) * tan);
        let (r, h) = (right * 5.0, HIGH + up * 5.0);
        let body = r.abs() < 0.9 && (0.35..1.1).contains(&h) || r.abs() < 0.7 && (1.1..1.5).contains(&h);
        if body {
            let color = if r.abs() > 0.65 && (0.7..0.85).contains(&h) { [0.95, 0.1, 0.1] } else if h > 1.1 { [0.08, 0.1, 0.14] } else { [0.75, 0.72, 0.3] };
            return Hit { color, far: 5.0, along: true };
        }
        let wall = 60.0;
        let road = if up < -0.001 { -HIGH / up } else { f32::MAX };
        let far = road.min(wall);
        let (wx, wy) = (right * far + self.now[0], up * far + HIGH);
        if road >= wall {
            let n = 0.3 + 0.4 * noise(wx * 0.5, wy * 0.5);
            return Hit { color: [n * 0.8, n * 0.9, n], far: wall, along: false };
        }
        let on = far + self.now[1];
        let line = (wx - 1.8).abs() < 0.08 || (wx + 1.8).abs() < 0.08 && (on * 0.25).fract().abs() < 0.5;
        let g = if line { 0.85 } else { 0.25 + 0.25 * noise(wx * 3.0, on * 3.0) };
        let shade = if (right * far).abs() < 1.0 && (4.6..6.4).contains(&far) { 0.25 } else { 1.0 };
        Hit { color: [g * shade, g * shade, g * 0.95 * shade], far, along: false }
    }

    pub(in crate::render) fn view(&self, which: usize) -> View {
        let at = [self.now, self.before][which];
        generate::tests::view_with([at[0], HIGH, -at[1]], NEAR, FAR, DEGREES, ASPECT)
    }

    fn places([wide, high]: [u32; 2]) -> impl Iterator<Item = (f32, f32)> {
        (0..high).flat_map(move |y| (0..wide).map(move |x| ((x as f32 + 0.5) / wide as f32, (y as f32 + 0.5) / high as f32)))
    }

    /// The depth and the movement at every place.
    pub(in crate::render) fn gives(&self, size: [u32; 2]) -> [Vec<u32>; 2] {
        let tan = (DEGREES.to_radians() / 2.0).tan();
        let (mut depths, mut moves) = (Vec::new(), Vec::new());
        for (x, y) in Self::places(size) {
            let hit = self.sees(x, y);
            depths.push(((NEAR * FAR / hit.far - NEAR) / (FAR - NEAR)).to_bits());
            let moved = if hit.along {
                [0.0; 2]
            } else {
                let (right, up) = ((x * 2.0 - 1.0) * tan * ASPECT * hit.far, (1.0 - y * 2.0) * tan * hit.far);
                let (right, far) = (right + self.now[0] - self.before[0], hit.far + self.now[1] - self.before[1]);
                [((right / far / tan / ASPECT + 1.0) / 2.0 - x) * size[0] as f32, ((1.0 - up / far / tan) / 2.0 - y) * size[1] as f32]
            };
            moves.push(half(moved[0]) | half(moved[1]) << 16);
        }
        [depths, moves]
    }

    pub(in crate::render) fn picture(&self, size: [u32; 2]) -> Vec<u32> {
        let bits = |v: f32| (v.clamp(0.0, 1.0) * 1023.0) as u32;
        Self::places(size).map(|(x, y)| self.sees(x, y).color).map(|[r, g, b]| bits(r) | bits(g) << 10 | bits(b) << 20 | 3 << 30).collect()
    }
}

fn saved(name: &str, size: [u32; 2], all: &[u32]) {
    let Some(folder) = std::env::var_os("AURA_DRIVE") else { return };
    let mut bytes = format!("P6 {} {} 255\n", size[0], size[1]).into_bytes();
    bytes.extend(all.iter().flat_map(|v| [0, 10, 20].map(|at| (v >> at >> 2) as u8)));
    std::fs::write(std::path::Path::new(&folder).join(format!("{name}.ppm")), bytes).unwrap();
}

/// How far a picture is from what was there: all of it, and around and below what goes along.
pub(in crate::render) fn off(made: &[u32], real: &[u32]) -> [f64; 3] {
    let far = |i: usize| [0, 10, 20].map(|at| f64::from((made[i] >> at & 1023).abs_diff(real[i] >> at & 1023))).iter().sum::<f64>() / 3.0 / 4.0;
    let mean = |x: std::ops::Range<usize>, y: std::ops::Range<usize>| {
        let n = (x.len() * y.len()) as f64;
        y.flat_map(|y| x.clone().map(move |x| y * SIZE[0] as usize + x)).map(far).sum::<f64>() / n
    };
    [mean(0..1280, 0..720), mean(440..840, 300..560), mean(440..840, 560..720)]
}

#[test]
fn what_goes_along_leaves_nothing_behind() {
    if std::env::var_os("AURA_DRIVE").is_none() {
        return;
    }
    let Some(gpu) = Gpu::get() else { return };
    let library: Option<&'static Library> = std::env::var_os("DARNER_FSR_PATH").map(|f| &*Box::leak(Box::new(load(&PathBuf::from(f)).unwrap().0)));
    let texture = |flags| generate::texture(&gpu.device, &plain(SIZE, FORMAT, flags)).unwrap();
    let (copies, picture) = (copies(&gpu, RENDER), texture(D3D12_RESOURCE_FLAG_NONE));
    let said = Said { render: RENDER, vectors_size: RENDER, planes: [FAR, NEAR], fov: DEGREES.to_radians(), ..generate::tests::SAID_LARGE };
    let of = For { size: SIZE, format: FORMAT, render: RENDER };
    let only = std::env::var("AURA_DRIVE_ONLY").unwrap_or_default();
    for (scene, step) in [("carro", [0.0f32, 1.2]), ("lado", [0.45, 0.0])] {
        for (who, each, mended) in [("fsr", 1u32, 4), ("fsr", 1, 5), ("anr", 1, 4), ("anr", 5, 4), ("mvfg", 1, 4), ("mvfg", 5, 4)] {
            if !only.is_empty() && only != format!("{scene}-{who}") {
                continue;
            }
            if who == "fsr" && library.is_none() || who == "anr" && std::env::var_os("DARNER_ANR_PATH").is_none() {
                continue;
            }
            let into: Vec<_> = (0..each).map(|_| texture(D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)).collect();
            let writes: Vec<_> = into.iter().collect();
            let fsr = (who == "fsr").then(|| Generation::of(library.unwrap(), &gpu.device, of, marks(&said, FORMAT, false)).unwrap());
            let mut anr = None;
            if who == "anr" {
                gpu.run(|list| anr = Some(anr::Feature::new(&gpu.device, list, of).unwrap()));
            }
            let mvfg = (who == "mvfg").then(|| mvfg::Feature::new(&gpu.device, of).unwrap());
            let mut mend = mend::Mend::new(&gpu.device, of).unwrap();
            let mut last = Scene::step(0, step);
            for n in 0..4 {
                let scene = Scene::step(n, step);
                last = scene;
                let [depth, moved] = scene.gives(RENDER);
                fill(&gpu, &copies.depth, DXGI_FORMAT_R32_FLOAT, RENDER, &depth);
                fill(&gpu, &copies.vectors, DXGI_FORMAT_R16G16_FLOAT, RENDER, &moved);
                fill(&gpu, &picture, FORMAT, SIZE, &scene.picture(SIZE));
                let (view, before) = (scene.view(0), scene.view(1));
                let mut used = copies.clone();
                // (1: the pictures are mended; 2: the movements before; 3: FSR without what it has of its own, mended; 4: all of it; 5: and FSR with its own.)
                if [2, 4, 5].contains(&mended) {
                    let inputs = Inputs { copies: copies.clone(), said, view: Some(view), consumed: Default::default() };
                    gpu.run(|list| {
                        if let Some(vectors) = mend.movements(list, &picture, &inputs).unwrap() {
                            used = Arc::new(Copies::for_tests(copies.depth.clone(), vectors));
                        }
                    });
                }
                let inputs = Inputs { copies: used, said, view: Some(view), consumed: Default::default() };
                let reads = [&picture, &inputs.copies.depth, &inputs.copies.vectors];
                let reset = n == 0;
                let mut done = Ok(());
                // SAFETY: open lists; everything lives until they have run.
                gpu.run(|list| unsafe {
                    done = if let Some(made) = &fsr {
                        made.record(list, &Work { swap_chain: std::ptr::null_mut(), picture: &picture, into: &into, inputs: &inputs, view: &view, earlier: Some(&before).filter(|_| ![3, 4].contains(&mended)), milliseconds: 40.0, reset, bright: false })
                    } else if let Some(feature) = &anr {
                        generate::turn(list, &reads, generate::Lie::Home, generate::Lie::Read);
                        generate::turn(list, &writes, generate::Lie::Home, generate::Lie::Written);
                        anr::Work { feature, picture: &picture, into: &into, inputs: &inputs, view: &view, earlier: &before, reset, bright: false }.record(list)
                    } else {
                        mvfg::Work { feature: mvfg.as_ref().unwrap(), picture: &picture, into: &into, inputs: &inputs, reset }.record(list)
                    };
                });
                done.unwrap();
                if who == "anr" {
                    // SAFETY: as above.
                    gpu.run(|list| unsafe {
                        generate::turn(list, &writes, generate::Lie::Written, generate::Lie::Home);
                        generate::turn(list, &reads, generate::Lie::Read, generate::Lie::Home);
                    });
                }
                gpu.run(|list| {
                    if [1, 3, 4, 5].contains(&mended) {
                        mend.pictures(list, &picture, &inputs, &into);
                    }
                    mend.keep(list, Some(&picture));
                });
            }
            for (k, made) in (1..).zip(&into).filter(|(k, _)| [1, 3, 5].contains(k)) {
                let real = last.between(k as f32 / (each + 1) as f32).picture(SIZE);
                let got = words(&gpu, made, FORMAT, SIZE);
                let [all, around, below] = off(&got, &real);
                println!("{scene} {who} {}x corrigido={mended} imagem {k}: tudo {all:.2} em volta {around:.2} embaixo {below:.2}", each + 1);
                saved(&format!("{scene}-{who}{}-{mended}-{k}", each + 1), SIZE, &got);
                saved(&format!("{scene}-real{}-{k}", each + 1), SIZE, &real);
            }
        }
    }
}
