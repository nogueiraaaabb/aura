//! What lies on the ground but goes with the camera, in pictures made between the engine's: see `shaders/mend.hlsl`. The same for every generator and
//! every card. It keeps the picture before, and is given all textures at home and leaves them there.
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::dlssg::For;
use super::generate::{self, Inputs, Lie};
use super::passes::{self, Is, Pass};

const PICTURE: &[u8] = include_bytes!("../../shaders/mend_picture.dxil");
const MOVES: &[u8] = include_bytes!("../../shaders/mend_moves.dxil");
const WORDS: usize = 10;

pub(super) struct Mend {
    device: ID3D12Device,
    of: For,
    before: ID3D12Resource,
    /// There is a picture in it.
    valid: bool,
    picture: Pass,
    moves: Pass,
    /// The movements as they are to be, and of which size.
    moved: Option<([u32; 2], ID3D12Resource)>,
}

impl Mend {
    pub(super) fn new(device: &ID3D12Device, of: For) -> Result<Mend, String> {
        Ok(Mend {
            device: device.clone(),
            of,
            before: generate::texture(device, &generate::plain(of.size, of.format, D3D12_RESOURCE_FLAG_NONE))?,
            valid: false,
            picture: Pass::new(device, PICTURE, WORDS as u32, 4, 1)?,
            moves: Pass::new(device, MOVES, WORDS as u32, 4, 1)?,
            moved: None,
        })
    }

    pub(super) fn is_of(&self, of: For) -> bool {
        self.of == of
    }

    fn words(&self, inputs: &Inputs, t: f32) -> [u32; WORDS] {
        let said = &inputs.said;
        let scale = said.vectors_scale.map(|v| if v == 0.0 { 1.0f32 } else { v }.to_bits());
        let ([a, b], [c, d], [e, f]) = (self.of.size, said.render, said.vectors_size);
        [a, b, c, d, e, f, scale[0], scale[1], t.to_bits(), said.inverted.into()]
    }

    fn run(&mut self, list: &ID3D12GraphicsCommandList7, picture: &ID3D12Resource, inputs: &Inputs, into: &[(&ID3D12Resource, DXGI_FORMAT, f32)], of_picture: bool) {
        let copies = &inputs.copies;
        let all = [picture, &self.before, &copies.vectors, &copies.depth];
        // SAFETY: plain questions.
        let reads = all.map(|t| Some((t, passes::plain(unsafe { t.GetDesc() }.Format))));
        all.iter().for_each(|t| passes::turn(list, t, Is::Home, Is::Read));
        for &(into, format, t) in into {
            let (words, size) = (self.words(inputs, t), if of_picture { self.of.size } else { inputs.said.vectors_size });
            passes::turn(list, into, Is::Home, Is::Written);
            let pass = if of_picture { &mut self.picture } else { &mut self.moves };
            pass.run(&self.device, list, &words, &reads, &[(into, format)], size.map(|n| n.div_ceil(8)));
            passes::turn(list, into, Is::Written, Is::Home);
        }
        all.iter().for_each(|t| passes::turn(list, t, Is::Read, Is::Home));
    }

    /// Mends the pictures made between the one kept and `picture`.
    pub(super) fn pictures(&mut self, list: &ID3D12GraphicsCommandList7, picture: &ID3D12Resource, inputs: &Inputs, made: &[ID3D12Resource]) {
        if !self.valid {
            return;
        }
        let n = made.len() as f32 + 1.0;
        let into: Vec<_> = (1..).zip(made).map(|(k, t)| (t, passes::plain(self.of.format), k as f32 / n)).collect();
        self.run(list, picture, inputs, &into, true);
    }

    /// The frame's movements with what stays at its place of the screen; none: there is no picture before.
    pub(super) fn movements(&mut self, list: &ID3D12GraphicsCommandList7, picture: &ID3D12Resource, inputs: &Inputs) -> Result<Option<ID3D12Resource>, String> {
        if !self.valid {
            return Ok(None);
        }
        // SAFETY: a plain question.
        let desc = unsafe { inputs.copies.vectors.GetDesc() };
        let size = [desc.Width as u32, desc.Height];
        let moved = match self.moved.take().filter(|m| m.0 == size) {
            Some((_, moved)) => moved,
            None => passes::texture(&self.device, size, DXGI_FORMAT_R16G16_FLOAT)?,
        };
        self.run(list, picture, inputs, &[(&moved, DXGI_FORMAT_R16G16_FLOAT, 1.0)], false);
        self.moved = Some((size, moved.clone()));
        Ok(Some(moved))
    }

    /// `picture` is the one before the next; none: the next has none before it.
    pub(super) fn keep(&mut self, list: &ID3D12GraphicsCommandList7, picture: Option<&ID3D12Resource>) {
        self.valid = picture.is_some();
        let Some(picture) = picture else { return };
        // SAFETY: an open list; both are at home, where copies read, and kept until it has run.
        unsafe {
            generate::turn(list, &[&self.before], Lie::Home, Lie::CopiedInto);
            list.CopyResource(&self.before, picture);
            generate::turn(list, &[&self.before], Lie::CopiedInto, Lie::Home);
        }
    }
}
