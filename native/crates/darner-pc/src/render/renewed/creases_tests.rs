//! The shade of what stands in the way of the indirect light (`shaders/replace/light_creases.hlsli`), on the card.
use super::super::testgpu::Gpu;
use super::nearby::*;

const CREASES: &[u8] = include_bytes!("../../../shaders/programs/34fb51b8a0312e82.creases.tabled.dxil");

/// A flat wall keeps its light, a place beside what stands before it loses some, and the more frames there were the same it stays: it is not taken again of
/// what was taken already.
#[test]
fn what_stands_before_a_wall_takes_light_from_beside_it_and_only_once() {
    let Some(gpu) = Gpu::get() else { return };
    let run = |post: bool, was: f32| {
        // A fifth of a metre before the wall, right of the middle.
        let now = |x: u32, _| Now { away: if post && x >= 32 { 1.8 } else { 2.0 }, light: 0.8, steady: 15, ..NOW };
        let s = Scene::of(SIZE, now, |x, _| Before { away: if post && x >= 32 { 1.8 } else { 2.0 }, light: was, frames: 7, ..BEFORE });
        let said = s.run(&gpu, CREASES, 1).0;
        [s.says(&said, [31, 16]).0, s.says(&said, [4, 16]).0]
    };
    let flat = run(false, 0.8);
    assert!(flat.iter().all(|v| (v - 0.8).abs() < 0.001), "{flat:?}");
    // Each frame begins with what the one before made of the place.
    let settled = (0..40).fold(0.8, |was, _| run(true, was)[0]);
    let far = run(true, 0.8)[1];
    println!("beside {settled}, far {far}");
    assert!(settled < 0.75 && settled >= 0.19 && (far - 0.8).abs() < 0.02, "{settled} {far}");
    // Where the frames before had it already, it stays.
    let again = run(true, settled)[0];
    assert!((again - settled).abs() < 0.02, "{again} {settled}");
}

/// A light that is another now is there at once, also where the frames before had the old one; what differs from point to point by chance does not come through.
#[test]
fn the_light_of_before_follows_this_frames() {
    let Some(gpu) = Gpu::get() else { return };
    let run = |light: &dyn Fn(u32, u32) -> f32, was: f32| {
        let s = Scene::of(SIZE, |x, y| Now { away: 2.0, light: light(x, y), steady: 15, ..NOW }, |_, _| Before { away: 2.0, light: was, frames: 7, ..BEFORE });
        let said = s.run(&gpu, CREASES, 1).0;
        (8..24).flat_map(|x| (8..24).map(move |y| [x, y])).map(|at| s.says(&said, at).0).collect::<Vec<_>>()
    };
    for (now, was) in [(0.8, 0.2), (0.2, 0.8)] {
        let v = run(&|_, _| now, was);
        assert!(v.iter().all(|v| (v / now - 1.0).abs() < 0.16), "{now} after {was}: {}", v[0]);
    }
    // (Half as bright or half as bright again, as it comes.)
    let grain = |x: u32, y: u32| if (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).wrapping_mul(2_654_435_761) >> 31 == 0 { 0.4 } else { 1.1 };
    let v = run(&grain, 0.75);
    let (least, most) = v.iter().fold((f32::MAX, 0.0f32), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(least > 0.55 && most < 0.95, "{least} to {most}");
}

#[test]
#[ignore = "a measurement"]
fn what_it_costs() {
    let (Some(gpu), Some(plain)) = (Gpu::get(), ours()) else { return };
    let s = Scene::of([1112, 624], |x, y| Now { away: 5.0 + (x / 40 + y / 40) as f32 % 3.0, ..NOW }, |x, y| Before { away: 5.0 + (x / 40 + y / 40) as f32 % 3.0, ..BEFORE });
    let took = |code: &[u8]| s.run(&gpu, code, 300).1;
    println!("{:.3} ms without, {:.3} with; again {:.3} and {:.3}", took(&plain), took(CREASES), took(&plain), took(CREASES));
}
