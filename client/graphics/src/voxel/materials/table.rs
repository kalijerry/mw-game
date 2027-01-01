//! 每层 2 位（普通、冷金属、薄晶体、暖金属），后接已有的 32×32 雨遮高度。
//! 只在首次上传材质时分配，降雨时只重写变化过的高度表。
use super::super::{
    layers::{pages, PAGE, PAGES},
    surface::Surface,
};
use mw_scene::voxel::rain::{RainCover, SHELTERED, SIDE};
use wgpu::{
    util::{BufferInitDescriptor, DeviceExt},
    *,
};

const WORDS: usize = PAGE * PAGES / 16;
const CELLS: usize = (SIDE * SIDE) as usize;
const BINDING: u32 = 18;

pub(in crate::voxel) fn entry() -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding: BINDING,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(in crate::voxel) struct Table {
    uniform: Buffer,
    cover: [f32; CELLS],
    valid: bool,
}

impl Table {
    pub fn new(device: &Device, layers: &[(Surface, Vec<u8>)], per_page: usize) -> Self {
        let mut data = [0u32; WORDS + CELLS];
        for (page, p) in pages(layers, per_page).into_iter().enumerate() {
            for (i, (s, _)) in p.iter().enumerate() {
                let tile = page * PAGE + i;
                data[tile / 16] |= u32::from(s.family & 3) << ((tile % 16) * 2);
            }
        }
        let uniform = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("surface classes and rain cover"),
            contents: bytemuck::cast_slice(&data),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });
        Self {
            uniform,
            cover: [0.; CELLS],
            valid: false,
        }
    }

    pub fn binding(&self) -> BindGroupEntry<'_> {
        BindGroupEntry {
            binding: BINDING,
            resource: self.uniform.as_entire_binding(),
        }
    }

    pub fn update(&mut self, queue: &Queue, cover: &RainCover) {
        let mut changed = !self.valid;
        for (i, &height) in cover.heights().iter().enumerate() {
            let snow = cover.snow()[i / 32] & (1 << (i % 32)) != 0;
            let h = if snow { SHELTERED } else { height };
            if self.cover[i] != h {
                self.cover[i] = h;
                changed = true;
            }
        }
        if changed {
            queue.write_buffer(
                &self.uniform,
                (WORDS * 4) as u64,
                bytemuck::cast_slice(&self.cover),
            );
            self.valid = true;
        }
    }
}
