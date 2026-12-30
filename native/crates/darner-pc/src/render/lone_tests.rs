//! The pass on the card: grains go, an edge, a line and what is even stay, and a number that is none does not get through.
use windows::Win32::Graphics::Dxgi::Common::*;

use super::super::testgpu::{Gpu, committed};
use super::*;

const SIZE: [u32; 2] = [32, 16];
const PITCH: u32 = 512;
const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R32G32B32A32_FLOAT;

#[test]
fn lone_points_go_and_edges_and_lines_stay() {
    let Some(gpu) = Gpu::get() else { return };
    let picture = |x: u32, y: u32| match (x, y) {
        (4, 4) => 100.0,
        (8, 4) => 0.0,
        (4, 10) => f32::NAN,
        // A line, and a bright half behind an edge.
        (12, _) => 0.1,
        (20.., _) => 50.0,
        _ => 1.0,
    };
    let mut bytes = vec![0u8; (PITCH * SIZE[1]) as usize];
    for (x, y) in (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| (x, y))) {
        let at = (y * PITCH + 16 * x) as usize;
        let v = picture(x, y);
        [v, v, v, 1.0].into_iter().enumerate().for_each(|(i, n)| bytes[at + 4 * i..at + 4 * i + 4].copy_from_slice(&n.to_le_bytes()));
    }
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, bytes.len() as u64, D3D12_RESOURCE_FLAG_NONE);
    gpu.write_buffer(&buffer, 0, &bytes);
    let color = texture(&gpu.device, SIZE, FORMAT).unwrap();
    gpu.copy_rows(&color, &buffer, FORMAT, SIZE, PITCH, true);
    let (mut kept, mut into) = (Kept::default(), None);
    gpu.run(|l| into = Some(record(&mut kept, &gpu.device, l, (&color, FORMAT), SIZE, SIZE).unwrap()));
    gpu.copy_rows(&into.unwrap(), &buffer, FORMAT, SIZE, PITCH, false);
    let got = gpu.read_buffer(&buffer, 0, bytes.len() as u64);
    for (x, y) in (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| (x, y))) {
        let at = (y * PITCH + 16 * x) as usize;
        let v = f32::from_le_bytes([got[at], got[at + 1], got[at + 2], got[at + 3]]);
        let want = match (x, y) {
            (4, 4) => MOST,
            (8, 4) | (4, 10) => 0.5,
            _ => picture(x, y),
        };
        assert!((v - want).abs() < 1e-3, "{x} {y}: {v}, not {want}");
    }
    assert!(gpu.complaints().is_empty(), "{:?}", gpu.complaints());
}
