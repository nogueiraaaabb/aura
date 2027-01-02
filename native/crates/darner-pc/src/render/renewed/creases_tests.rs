//! The shade of what stands in the way of the indirect light (`shaders/replace/light_creases.hlsli`), on the card.
use super::super::testgpu::Gpu;
use super::nearby::*;

const CREASES: &[u8] = include_bytes!("../../../shaders/programs/34fb51b8a0312e82.creases.tabled.dxil");

/// A flat wall keeps its light, also beside who stands loose before it (a rim round his head went with him); a place in a corner loses some, and the more frames there were the same it stays: it is not taken again of
/// what was taken already.
#[test]
fn a_corner_takes_light_and_who_stands_before_a_wall_does_not() {
    let Some(gpu) = Gpu::get() else { return };
    let shape = |there: u32, x: u32| match there {
        // Three tenths of a metre before the wall, right of the middle.
        1 if x >= 32 => 1.7,
        // A wall that comes towards the eye.
        2 if x >= 32 => 2.0 - 0.02 * (x - 31) as f32,
        _ => 2.0,
    };
    let run = |there: u32, was: f32| {
        let now = |x: u32, _| Now { away: shape(there, x), light: 0.8, steady: 15, ..NOW };
        let s = Scene::of(SIZE, now, |x, _| Before { away: shape(there, x), light: was, frames: 7, ..BEFORE });
        let said = s.run(&gpu, CREASES, 1).0;
        // (Each point has looks of its own: the mean of a column.)
        [31, 4].map(|x| (8..24).map(|y| s.says(&said, [x, y]).0).sum::<f32>() / 16.0)
    };
    let flat = run(0, 0.8);
    assert!(flat.iter().all(|v| (v - 0.8).abs() < 0.001), "{flat:?}");
    let person = run(1, 0.8);
    println!("beside a person {person:?}");
    assert!(person.iter().all(|v| (v - 0.8).abs() < 0.03), "{person:?}");
    // Each frame begins with what the one before made of the place.
    let settled = (0..40).fold(0.8, |was, _| run(2, was)[0]);
    let far = run(2, 0.8)[1];
    println!("beside {settled}, far {far}");
    assert!(settled < 0.792 && settled >= 0.19 && (far - 0.8).abs() < 0.02, "{settled} {far}");
    // Where the frames before had it already, it stays.
    let again = run(2, settled)[0];
    assert!((again - settled).abs() < 0.02, "{again} {settled}");
}

/// The ground beside what stands on it is darker, the ground farther off is not; one look or another, frame after frame, makes no grain.
#[test]
fn what_stands_on_the_ground_takes_light_from_it() {
    let Some(gpu) = Gpu::get() else { return };
    let run = |stands: bool| {
        let away = move |x: u32| if stands && x >= 32 { 1.2 } else { 2.0 };
        let mut s = Scene::of(SIZE, |x, _| Now { away: away(x), light: 0.8, steady: 15, ..NOW }, |x, _| Before { away: away(x), light: 0.8, frames: 7, ..BEFORE });
        s.from_above = true;
        let said = s.run(&gpu, CREASES, 1).0;
        [30, 26, 2].map(|x| s.says(&said, [x, 16]).0)
    };
    let (bare, stands) = (run(false), run(true));
    println!("ground {bare:?}, beside what stands on it {stands:?}");
    assert!(bare.iter().all(|v| (v - 0.8).abs() < 0.001), "{bare:?}");
    assert!(stands[0] < 0.75 && stands[0] > 0.1 && (stands[2] - 0.8).abs() < 0.02, "{stands:?}");
}

/// A light that is another now is there at once, also where the frames before had the old one; what differs from point to point by chance does not come through.
#[test]
fn the_light_of_before_follows_this_frames() {
    let Some(gpu) = Gpu::get() else { return };
    let run = |light: &dyn Fn(u32, u32) -> f32, was: f32| {
        let s = Scene::of([64, 64], |x, y| Now { away: 2.0, light: light(x, y), steady: 15, ..NOW }, |_, _| Before { away: 2.0, light: was, frames: 7, ..BEFORE });
        let said = s.run(&gpu, CREASES, 1).0;
        (8..24).flat_map(|x| (8..24).map(move |y| [x, y])).map(|at| s.says(&said, at).0).collect::<Vec<_>>()
    };
    for (now, was) in [(0.8, 0.2), (0.2, 0.8)] {
        let v = run(&|_, _| now, was);
        assert!(v.iter().all(|v| (v / now - 1.0).abs() < 0.16), "{now} after {was}: {}", v[0]);
    }
    // (Half as bright or half as bright again, as it comes.)
    let mixed = |v: u32| ((v ^ v >> 15).wrapping_mul(0x2c1b_3c6d) ^ v >> 12).wrapping_mul(0x297a_2d39);
    let grain = |x: u32, y: u32| if mixed(mixed(x + 1) ^ y.wrapping_mul(19_349_663)) >> 31 == 0 { 0.4 } else { 1.1 };
    let mut v = run(&grain, 0.75);
    v.sort_by(f32::total_cmp);
    // (Nine points of so rough a grain are all of a kind now and then.)
    let (least, most) = (v[v.len() * 3 / 100], v[v.len() * 97 / 100]);
    assert!(least > 0.55 && most < 0.95, "{least} to {most}");
}

/// The few rays of a probe find more in one frame and less in the next, and the 16 texels round it are brighter or darker as one: that is no other light.
#[test]
fn a_probe_that_finds_more_in_a_frame_does_not_flicker() {
    let Some(gpu) = Gpu::get() else { return };
    let probe = |x: u32, y: u32| ((x / 16).wrapping_mul(73_856_093) ^ (y / 16).wrapping_mul(19_349_663)).wrapping_mul(2_654_435_761) >> 30;
    let light = |x: u32, y: u32| 0.8 * [0.7, 0.9, 1.1, 1.3][probe(x, y) as usize];
    let size = [160, 96];
    let s = Scene::of(size, |x, y| Now { away: 2.0, light: light(x, y), steady: 15, ..NOW }, |_, _| Before { away: 2.0, light: 0.8, frames: 15, ..BEFORE });
    let said = s.run(&gpu, CREASES, 1).0;
    let off: Vec<f32> = (0..size[0]).step_by(4).flat_map(|x| (0..size[1]).step_by(4).map(move |y| [x, y])).map(|at| (s.says(&said, at).0 / 0.8 - 1.0).abs()).collect();
    let (mean, most) = (off.iter().sum::<f32>() / off.len() as f32, off.iter().copied().fold(0.0, f32::max));
    println!("probes 20 of a hundred off: the light beside is off by {mean:.3}, at the most {most:.3}");
    assert!(mean < 0.02 && most < 0.16, "{mean} {most}");
}

#[test]
#[ignore = "a measurement"]
fn what_it_costs() {
    let (Some(gpu), Some(plain)) = (Gpu::get(), ours()) else { return };
    let s = Scene::of([1112, 624], |x, y| Now { away: 5.0 + (x / 40 + y / 40) as f32 % 3.0, ..NOW }, |x, y| Before { away: 5.0 + (x / 40 + y / 40) as f32 % 3.0, ..BEFORE });
    let took = |code: &[u8]| s.run(&gpu, code, 300).1;
    println!("{:.3} ms without, {:.3} with; again {:.3} and {:.3}", took(&plain), took(CREASES), took(&plain), took(CREASES));
}
