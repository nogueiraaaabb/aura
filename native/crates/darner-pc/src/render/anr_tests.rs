//! ANR FG on the card. Only where `DARNER_ANR_PATH` names a folder with it.
use std::sync::Arc;
use std::time::Instant;

use windows::Win32::Graphics::Dxgi::Common::*;

use super::super::generate::{Copies, Lie, Said, plain, tests as of, texture, turn};
use super::super::testgpu::{Gpu, committed};
use super::*;

/// What moved lies in the middle of its way, in both of a screen's usual sizes; the queue is there before the library is, as in play.
#[test]
fn the_library_makes_the_picture_between_two() {
    if std::env::var_os("DARNER_ANR_PATH").is_none() {
        return;
    }
    let Some(gpu) = Gpu::get() else { return };
    // `DARNER_ANR_EACH`: pictures to a frame.
    let each = std::env::var("DARNER_ANR_EACH").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    between(&gpu, [1920, 1080], [1280, 720], each);
    // (And for another window's size, as after a change in the menu.)
    if std::env::var_os("DARNER_ANR_AGAIN").is_some() {
        between(&gpu, [1280, 720], [1280, 720], each);
        between(&gpu, [1920, 1080], [1280, 720], 1);
    }
    let complaints = gpu.complaints();
    assert!(complaints.is_empty(), "{}", complaints.join(" | "));
}

fn between(gpu: &Gpu, size: [u32; 2], render: [u32; 2], each: u32) {
    let format = DXGI_FORMAT_R10G10B10A2_UNORM;
    let make = |size, format, flags| texture(&gpu.device, &plain(size, format, flags)).unwrap();
    let pitch = |size: [u32; 2]| (size[0] * 4).next_multiple_of(256);
    let filled = |t: &ID3D12Resource, format, size: [u32; 2], value: &dyn Fn(u32, u32) -> u32| {
        let mut rows = vec![0u8; (pitch(size) * size[1]) as usize];
        for (y, row) in (0..).zip(rows.chunks_exact_mut(pitch(size) as usize)) {
            (0..size[0]).zip(row.chunks_exact_mut(4)).for_each(|(x, at)| at.copy_from_slice(&value(x, y).to_le_bytes()));
        }
        let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, rows.len() as u64, D3D12_RESOURCE_FLAG_NONE);
        gpu.write_buffer(&buffer, 0, &rows);
        gpu.copy_rows(t, &buffer, format, size, pitch(size), true);
        // SAFETY: an open list, a texture that is there.
        gpu.run(|list| unsafe { turn(list, &[t], Lie::CopiedInto, Lie::Home) });
    };
    let [depth, vectors] = [DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R16G16_FLOAT].map(|format| make(render, format, D3D12_RESOURCE_FLAG_NONE));
    let copies = Arc::new(Copies::for_tests(depth, vectors));
    let picture = make(size, format, D3D12_RESOURCE_FLAG_NONE);
    let into: Vec<_> = (0..each).map(|_| make(size, format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)).collect();
    let writes: Vec<_> = into.iter().collect();
    // A light square goes 32 of the rendered pixels to the right with every frame.
    const STEP: u32 = 32;
    let inside = |x: u32, y: u32, left: u32| (left..left + 160).contains(&x) && (280..440).contains(&y);
    let onto = |x: u32, side: usize| x * render[side] / size[side];
    let said = Said { render, vectors_size: render, ..of::SAID_LARGE };
    let view = of::view_at(0.0);
    let mut made = None;
    gpu.run(|list| made = Some(Feature::new(&gpu.device, list, For { size, format, render })));
    let made = made.unwrap().unwrap();
    let mut left = 400;
    for n in 0..24 {
        left = 400 + STEP * (n % 8 + 1);
        filled(&copies.depth, DXGI_FORMAT_R32_FLOAT, render, &|x, y| if inside(x, y, left) { 0.05f32 } else { 0.001 }.to_bits());
        // (To where it was: -32 as half a float.)
        filled(&copies.vectors, DXGI_FORMAT_R16G16_FLOAT, render, &|x, y| if inside(x, y, left) { 0xD000 } else { 0 });
        let light = |v: u32| v | v << 10 | v << 20 | 3 << 30;
        filled(&picture, format, size, &|x, y| light(if inside(onto(x, 0), onto(y, 1), left) { 900 } else { 100 }));
        let inputs = Inputs { copies: copies.clone(), said, view: Some(view), consumed: Default::default() };
        let work = Work { feature: &made, picture: &picture, into: &into, inputs: &inputs, view: &view, earlier: &view, reset: n % 8 == 0, bright: false };
        let reads = [&picture, &copies.depth, &copies.vectors];
        let mut done = Ok(());
        let began = Instant::now();
        // SAFETY: open lists; everything lives until they have run.
        gpu.run(|list| unsafe {
            turn(list, &reads, Lie::Home, Lie::Read);
            turn(list, &writes, Lie::Home, Lie::Written);
            done = work.record(list);
        });
        println!("{size:?}, picture {n}: {:.1} ms with the wait", began.elapsed().as_secs_f32() * 1000.0);
        done.unwrap();
        // SAFETY: as above.
        gpu.run(|list| unsafe {
            turn(list, &writes, Lie::Written, Lie::Home);
            turn(list, &reads, Lie::Read, Lie::Home);
        });
    }
    for (n, into) in (1..).zip(&into) {
        let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, u64::from(pitch(size) * size[1]), D3D12_RESOURCE_FLAG_NONE);
        gpu.copy_rows(into, &buffer, format, size, pitch(size), false);
        let row = gpu.read_buffer(&buffer, u64::from(pitch(size) * (size[1] / 2)), u64::from(size[0] * 4));
        let light: Vec<usize> = row.chunks_exact(4).enumerate().filter(|(_, t)| u32::from_le_bytes([t[0], t[1], t[2], t[3]]) & 1023 > 500).map(|(x, _)| x).collect();
        assert!(!light.is_empty(), "{size:?}, {n} of {each}: nothing was written");
        let (from, to) = (light[0] as u32, light[light.len() - 1] as u32);
        let want = |x: u32| x * size[0] / render[0];
        println!("{size:?}, {n} of {each}: the square was at {}, is at {}, and lies from {from} to {to} between", want(left - STEP), want(left));
        let middle = want(left - STEP) + STEP * size[0] / render[0] * n / (each + 1);
        assert!(from.abs_diff(middle) <= 8 && to.abs_diff(middle + want(160)) <= 8, "{n} of {each}: {from} to {to}, not {middle} to {}", middle + want(160));
    }
}
