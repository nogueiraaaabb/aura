//! MVFG: pictures between the engine's from its own movements and depth, with nobody's library, so on any card and up to 6x. The programs and their
//! rules are those of `crates/darner-gpu/src/mvfg.hlsl`, which says where they come from, and the way they are run is that of `mvfg.rs` beside it
//! (GPL-3.0-or-later). What the texels of the newer frame show is carried to the time asked for, the gaps that leaves get their movement from a
//! pyramid, and each pixel is taken from whichever of the two frames sees it.
//!
//! Of the frame before it keeps the picture, the depth and the movements in textures of its own.
//! Compiled, for each PASS from 0 to 6: `dxc -T cs_6_0 -E main -O3 -HV 2021 -Qstrip_reflect -Qstrip_debug -DPASS=n -Fo mvfg_n.dxil mvfg.hlsl`.
use std::sync::Mutex;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::dlssg::For;
use super::generate::{self, Inputs, Lie, turn};
use super::passes;
use crate::d3d::err;

const PROGRAMS: [&[u8]; 7] = [
    include_bytes!("../../shaders/mvfg_0.dxil"),
    include_bytes!("../../shaders/mvfg_1.dxil"),
    include_bytes!("../../shaders/mvfg_2.dxil"),
    include_bytes!("../../shaders/mvfg_3.dxil"),
    include_bytes!("../../shaders/mvfg_4.dxil"),
    include_bytes!("../../shaders/mvfg_5.dxil"),
    include_bytes!("../../shaders/mvfg_6.dxil"),
];
// (By their PASS.)
const CLEAR: usize = 0;
const PREPARE: usize = 1;
const KEYS: usize = 2;
const SCATTER: usize = 3;
const DOWN: usize = 4;
const UP: usize = 5;
const RESOLVE: usize = 6;

/// Steps of the pyramid below the size the engine draws in.
const LEVELS: usize = 6;
/// What a picture's table holds: t0 to t5; u0 the movements, u1 the keys, u2 to u8 the pyramid, u9 the picture.
const READS: u32 = 6;
const TABLE: u32 = 16;
/// Tables in the heap, used in turn: far more than are on their way to the card at once (5 to a frame).
const TABLES: u32 = 96;

const F_INVERTED: u32 = 1;
const F_LINEAR: u32 = 2;
const F_AS_IT_IS: u32 = 4;

/// `Constants` in the programs.
#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    render: [u32; 2],
    render_before: [u32; 2],
    size: [u32; 2],
    scale: [f32; 2],
    scale_before: [f32; 2],
    t: f32,
    level: u32,
    flags: u32,
    planes: [f32; 2],
    unused: u32,
}
const WORDS: u32 = size_of::<Constants>() as u32 / 4;

/// The frame before: its picture, depth and movements.
struct Before {
    textures: [ID3D12Resource; 3],
    render: [u32; 2],
    scale: [f32; 2],
    /// There is one in them.
    valid: bool,
}

struct State {
    before: Option<Before>,
    /// Those of other sizes, which lists on their way may still use: they go with the generator.
    left: Vec<Before>,
    next: u32,
}

pub(super) struct Feature {
    device: ID3D12Device,
    of: For,
    signature: ID3D12RootSignature,
    pipelines: Vec<ID3D12PipelineState>,
    heap: ID3D12DescriptorHeap,
    step: u32,
    moved: ID3D12Resource,
    keys: ID3D12Resource,
    levels: Vec<(ID3D12Resource, [u32; 2])>,
    state: Mutex<State>,
}

// SAFETY: D3D12's objects are free-threaded.
unsafe impl Send for Feature {}
// SAFETY: as above; what changes is behind its lock.
unsafe impl Sync for Feature {}

/// The movements and the pyramid.
const MOVEMENT: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;

impl Feature {
    pub(super) fn new(device: &ID3D12Device, of: For) -> Result<Feature, String> {
        let signature = signature(device)?;
        let pipelines = PROGRAMS.iter().map(|code| pipeline(device, &signature, code)).collect::<Result<_, _>>()?;
        let mut size = of.render.map(|n| n.max(1));
        let moved = passes::texture(device, size, MOVEMENT)?;
        let keys = keys(device, u64::from(size[0]) * u64::from(size[1]) * 4)?;
        let mut levels = Vec::new();
        for _ in 0..=LEVELS {
            levels.push((passes::texture(device, size, MOVEMENT)?, size));
            size = size.map(|n| n.div_ceil(2));
        }
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        let heap = D3D12_DESCRIPTOR_HEAP_DESC { Type: kind, NumDescriptors: TABLE * TABLES, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 };
        // SAFETY: a plain creation and a plain question.
        let (heap, step) = unsafe { (device.CreateDescriptorHeap(&heap).map_err(err("MVFG's views"))?, device.GetDescriptorHandleIncrementSize(kind)) };
        let state = Mutex::new(State { before: None, left: Vec::new(), next: 0 });
        Ok(Feature { device: device.clone(), of, signature, pipelines, heap, step, moved, keys, levels, state })
    }

    /// Writes one picture's table and says where it is.
    fn table(&self, at: u32, reads: [&ID3D12Resource; READS as usize], into: &ID3D12Resource) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        let first = at % TABLES * TABLE;
        // SAFETY: views inside our heap of textures that are there.
        unsafe {
            let start = self.heap.GetCPUDescriptorHandleForHeapStart().ptr;
            let slot = |n: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + ((first + n) * self.step) as usize };
            for (n, texture) in (0..).zip(reads) {
                let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: passes::plain(texture.GetDesc().Format),
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
                };
                self.device.CreateShaderResourceView(texture, Some(&desc), slot(n));
            }
            let written = |texture: &ID3D12Resource, format, n| {
                let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC { Format: format, ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D, ..Default::default() };
                self.device.CreateUnorderedAccessView(texture, None::<&ID3D12Resource>, Some(&desc), slot(n));
            };
            written(&self.moved, MOVEMENT, READS);
            let [width, height] = self.levels[0].1;
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: DXGI_FORMAT_R32_UINT,
                ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Buffer: D3D12_BUFFER_UAV { NumElements: width * height, ..Default::default() } },
            };
            self.device.CreateUnorderedAccessView(&self.keys, None::<&ID3D12Resource>, Some(&desc), slot(READS + 1));
            (READS + 2..).zip(&self.levels).for_each(|(n, (level, _))| written(level, MOVEMENT, n));
            written(into, passes::plain(self.of.format), TABLE - 1);
            D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.heap.GetGPUDescriptorHandleForHeapStart().ptr + u64::from(first * self.step) }
        }
    }
}

pub(super) struct Work<'a> {
    pub(super) feature: &'a Feature,
    pub(super) picture: &'a ID3D12Resource,
    pub(super) into: &'a [ID3D12Resource],
    pub(super) inputs: &'a Inputs,
    pub(super) reset: bool,
}

impl Work<'_> {
    /// Records the pictures between the frame before and this one, at even steps. Without one before they are this one.
    ///
    /// # Safety
    /// An open list; the textures are at home and live, as the feature does, until it has run. They are at home again behind it.
    pub(super) unsafe fn record(&self, list: &ID3D12GraphicsCommandList7) -> Result<(), String> {
        let (f, said) = (self.feature, &self.inputs.said);
        let (depth, vectors) = (&self.inputs.copies.depth, &self.inputs.copies.vectors);
        if said.vectors_size != said.render || said.render != f.of.render {
            return Err(format!("MVFG: movements of {:?} for a picture drawn in {:?}", said.vectors_size, said.render));
        }
        let mut state = f.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = [self.picture, depth, vectors];
        // SAFETY: plain questions.
        let shape = |t: &ID3D12Resource| unsafe { t.GetDesc() };
        let same = |a: &ID3D12Resource, b: &ID3D12Resource| {
            let (a, b) = (shape(a), shape(b));
            (a.Width, a.Height, a.Format) == (b.Width, b.Height, b.Format)
        };
        if !state.before.as_ref().is_some_and(|b| b.textures.iter().zip(now).all(|(a, b)| same(a, b))) {
            let like = |t: &ID3D12Resource| {
                let d = shape(t);
                let desc = D3D12_RESOURCE_DESC1 {
                    DepthOrArraySize: d.DepthOrArraySize,
                    MipLevels: d.MipLevels,
                    ..generate::plain([d.Width as u32, d.Height], d.Format, d.Flags & D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)
                };
                generate::texture(&f.device, &desc)
            };
            let textures = [like(now[0])?, like(now[1])?, like(now[2])?];
            let old = state.before.replace(Before { textures, render: said.render, scale: [1.0; 2], valid: false });
            state.left.extend(old);
        }
        let first = state.next;
        state.next = (first + self.into.len() as u32) % TABLES;
        let before = state.before.as_mut().ok_or("MVFG: nothing kept of the frame before")?;
        let scale = said.vectors_scale.map(|v| if v == 0.0 { 1.0 } else { v });
        let as_it_is = self.reset || !before.valid;
        let marks = [(said.inverted, F_INVERTED), (f.of.format == DXGI_FORMAT_R16G16B16A16_FLOAT, F_LINEAR), (as_it_is, F_AS_IT_IS)];
        let words = Constants {
            render: said.render,
            render_before: if before.valid { before.render } else { said.render },
            size: f.of.size,
            scale,
            scale_before: if before.valid { before.scale } else { scale },
            t: 0.5,
            level: 0,
            flags: marks.iter().filter(|m| m.0).map(|m| m.1).sum(),
            planes: said.planes,
            unused: 0,
        };
        let [picture_before, depth_before, vectors_before] = &before.textures;
        let seen = [picture_before, self.picture, depth, vectors, depth_before, vectors_before];
        let tables: Vec<_> = (first..).zip(self.into).map(|(n, into)| f.table(n, seen, into)).collect();
        let written: Vec<_> = self.into.iter().chain([&f.moved]).chain(f.levels.iter().map(|l| &l.0)).collect();
        let run = |pass: usize, table, words: &Constants, size: [u32; 2]| {
            // SAFETY: the caller's; the table is written, and the pipelines are of the signature that is set.
            unsafe {
                list.SetPipelineState(&f.pipelines[pass]);
                list.SetComputeRoot32BitConstants(0, WORDS, (words as *const Constants).cast(), 0);
                list.SetComputeRootDescriptorTable(1, table);
                list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
                behind(list);
            }
        };
        // SAFETY: the caller's; ours are at home between lists and live as long as the feature.
        unsafe {
            turn(list, &seen, Lie::Home, Lie::Read);
            turn(list, &written, Lie::Home, Lie::Written);
            list.SetDescriptorHeaps(&[Some(f.heap.clone())]);
            list.SetComputeRootSignature(&f.signature);
            if !as_it_is && let Some(&table) = tables.first() {
                run(PREPARE, table, &words, said.render);
            }
            for (n, &table) in (1..).zip(&tables) {
                let mut words = Constants { t: n as f32 / (tables.len() + 1) as f32, ..words };
                if !as_it_is {
                    [CLEAR, KEYS, SCATTER].into_iter().for_each(|pass| run(pass, table, &words, said.render));
                    let steps = (0..LEVELS).map(|l| (DOWN, l, l + 1)).chain((0..LEVELS).rev().map(|l| (UP, l, l)));
                    for (pass, level, size) in steps {
                        words.level = level as u32;
                        run(pass, table, &words, f.levels[size].1);
                    }
                }
                run(RESOLVE, table, &words, f.of.size);
            }
            turn(list, &written, Lie::Written, Lie::Home);
            turn(list, &seen, Lie::Read, Lie::Home);
            // This one is the frame before the next.
            let kept: Vec<_> = before.textures.iter().collect();
            turn(list, &kept, Lie::Home, Lie::CopiedInto);
            kept.iter().zip(now).for_each(|(into, from)| list.CopyResource(*into, from));
            turn(list, &kept, Lie::CopiedInto, Lie::Home);
        }
        (before.render, before.scale, before.valid) = (said.render, scale, true);
        Ok(())
    }
}

/// What programs wrote is there for the next.
///
/// # Safety
/// An open list.
unsafe fn behind(list: &ID3D12GraphicsCommandList7) {
    let barrier = D3D12_GLOBAL_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC_COMPUTE_SHADING,
        SyncAfter: D3D12_BARRIER_SYNC_COMPUTE_SHADING,
        AccessBefore: D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
        AccessAfter: D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
    };
    let group = D3D12_BARRIER_GROUP { Type: D3D12_BARRIER_TYPE_GLOBAL, NumBarriers: 1, Anonymous: D3D12_BARRIER_GROUP_0 { pGlobalBarriers: &barrier } };
    // SAFETY: the caller's; the barrier lives for the call.
    unsafe { list.Barrier(&[group]) };
}

fn keys(device: &ID3D12Device, bytes: u64) -> Result<ID3D12Resource, String> {
    let desc = D3D12_RESOURCE_DESC1 {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let device: ID3D12Device10 = device.cast().map_err(err("the device is no ID3D12Device10"))?;
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: a plain creation.
    unsafe { device.CreateCommittedResource3(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_BARRIER_LAYOUT_UNDEFINED, None, None, None, &mut made) }.map_err(err("MVFG's keys"))?;
    made.ok_or_else(|| "no buffer for MVFG".into())
}

fn signature(device: &ID3D12Device) -> Result<ID3D12RootSignature, String> {
    let range = |kind, count, at| D3D12_DESCRIPTOR_RANGE { RangeType: kind, NumDescriptors: count, OffsetInDescriptorsFromTableStart: at, ..Default::default() };
    let ranges = [range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, READS, 0), range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, TABLE - READS, READS)];
    let parameters = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { Num32BitValues: WORDS, ..Default::default() } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: ranges.as_ptr() } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
    ];
    let sampler = D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
        MaxLOD: f32::MAX,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        ..Default::default()
    };
    let desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 2, pParameters: parameters.as_ptr(), NumStaticSamplers: 1, pStaticSamplers: &sampler, ..Default::default() };
    // SAFETY: descriptions that live for the calls; the blob's bytes are used while it is there.
    unsafe {
        let mut blob = None;
        D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None).map_err(err("MVFG's root signature"))?;
        let blob = blob.ok_or("no root signature for MVFG")?;
        let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
        device.CreateRootSignature(0, bytes).map_err(err("MVFG's root signature"))
    }
}

fn pipeline(device: &ID3D12Device, signature: &ID3D12RootSignature, code: &[u8]) -> Result<ID3D12PipelineState, String> {
    let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        // SAFETY: a borrowed pointer the description never releases.
        pRootSignature: unsafe { std::mem::transmute_copy(signature) },
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
        ..Default::default()
    };
    // SAFETY: the description, the program and the signature live for the call.
    unsafe { device.CreateComputePipelineState(&desc) }.map_err(err("a program of MVFG's"))
}

#[cfg(test)]
#[path = "mvfg_tests.rs"]
mod tests;
