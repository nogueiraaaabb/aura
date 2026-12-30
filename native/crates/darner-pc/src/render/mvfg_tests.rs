//! MVFG on the card.
use std::sync::Arc;
use std::time::Instant;

use super::super::generate::{Copies, Said, plain, tests as of, texture};
use super::super::testgpu::{Gpu, committed};
use super::*;

/// What moved lies where it was at each picture's time, at 2x and at the most there is, drawn as large as the screen and smaller.
#[test]
fn what_moves_lies_on_its_way_between_two_frames() {
    let Some(gpu) = Gpu::get() else { return };
    for (size, render, each) in [([1280, 720], [1280, 720], 1), ([1920, 1080], [1280, 720], 1), ([1920, 1080], [1112, 624], 5)] {
        between(&gpu, size, render, each);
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
    // A light square goes 32 of the rendered pixels to the right with every frame.
    const STEP: u32 = 32;
    let inside = |x: u32, y: u32, left: u32| (left..left + 160).contains(&x) && (240..400).contains(&y);
    let onto = |x: u32, side: usize| x * render[side] / size[side];
    let said = Said { render, vectors_size: render, ..of::SAID_LARGE };
    let feature = Feature::new(&gpu.device, For { size, format, render }).unwrap();
    let edges = |t: &ID3D12Resource| {
        let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, u64::from(pitch(size) * size[1]), D3D12_RESOURCE_FLAG_NONE);
        gpu.copy_rows(t, &buffer, format, size, pitch(size), false);
        let row = gpu.read_buffer(&buffer, u64::from(pitch(size) * (320 * size[1] / render[1])), u64::from(size[0] * 4));
        let light: Vec<_> = (0..).zip(row.chunks_exact(4)).filter(|(_, t)| u32::from_le_bytes([t[0], t[1], t[2], t[3]]) & 1023 > 500).map(|(x, _)| x).collect();
        // (No holes in it and nothing left beside it.)
        assert!(!light.is_empty() && light.len() as u32 == light[light.len() - 1] - light[0] + 1, "{size:?}: {light:?}");
        [light[0], light[light.len() - 1] + 1]
    };
    let want = |x: u32| x * size[0] / render[0];
    let mut left = 400;
    for n in 0..4 {
        left += STEP;
        filled(&copies.depth, DXGI_FORMAT_R32_FLOAT, render, &|x, y| if inside(x, y, left) { 0.05f32 } else { 0.001 }.to_bits());
        // (To where it was: -32 as half a float.)
        filled(&copies.vectors, DXGI_FORMAT_R16G16_FLOAT, render, &|x, y| if inside(x, y, left) { 0xD000 } else { 0 });
        let light = |v: u32| v | v << 10 | v << 20 | 3 << 30;
        filled(&picture, format, size, &|x, y| light(if inside(onto(x, 0), onto(y, 1), left) { 900 } else { 100 }));
        let inputs = Inputs { copies: copies.clone(), said, view: None, consumed: Default::default() };
        let mut done = Ok(());
        let began = Instant::now();
        // SAFETY: an open list; everything lives until it has run.
        gpu.run(|list| done = unsafe { Work { feature: &feature, picture: &picture, into: &into, inputs: &inputs, reset: n == 0 }.record(list) });
        println!("{size:?}, {each} each, frame {n}: {:.1} ms with the wait", began.elapsed().as_secs_f32() * 1000.0);
        done.unwrap();
        // SAFETY: as above; copies find them at home, and leave them so.
        for (k, made) in (1..).zip(&into) {
            let at = if n == 0 { left } else { left - STEP + STEP * k / (each + 1) };
            let [from, to] = edges(made);
            assert!(from.abs_diff(want(at)) <= 4 && to.abs_diff(want(at + 160)) <= 4, "{size:?}, frame {n}, picture {k} of {each}: {from} to {to}, not {} to {}", want(at), want(at + 160));
        }
    }
}
