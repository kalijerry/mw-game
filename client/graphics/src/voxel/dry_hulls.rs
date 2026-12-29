//! 干船舱交给着色器的两份，第 0 组里的两项：一小块常量记每艘船摆在哪，
//! 一张整数贴图记哪些格子是干的。布局与 `shaders/dry_hull.wgsl` 一致。
//!
//! 格子走贴图而不是常量缓冲：常量缓冲各种显卡只保证得了几十 KiB，一艘大船就装不下。
use super::VoxelRenderer;
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4};
use mw_scene::voxel::{DryHull, PlacedHull, Placement};
use std::sync::Arc;
use wgpu::*;

const BINDING: u32 = 5;
const BITS_BINDING: u32 = 6;
/// 最多几艘，再多只管离镜头近的。
const MOST: usize = 16;
/// 贴图一行几个字，一个字 32 格。各种显卡都开得出这么宽。
const ACROSS: u32 = 2048;
const ROWS: u32 = 256;
/// 所有船合起来最多几个字：一千六百多万格，贴图占 2 MiB。
const WORDS: usize = (ACROSS * ROWS) as usize;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Hull {
    into: [f32; 16],
    size: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Head {
    count: [u32; 4],
    all: [Hull; MOST],
}

pub(super) struct DryHulls {
    head: Buffer,
    texture: Texture,
    view: TextureView,
    /// 缓冲里现在有没有船。
    filled: bool,
    /// 贴图里现在依次是哪几艘的格子；没换就不用重传。
    held: Vec<Arc<DryHull>>,
}

pub(super) fn layout_entries() -> [BindGroupLayoutEntry; 2] {
    let entry = |binding, ty| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    [
        entry(
            BINDING,
            BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        ),
        entry(
            BITS_BINDING,
            BindingType::Texture {
                sample_type: TextureSampleType::Uint,
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
        ),
    ]
}

impl DryHulls {
    pub fn new(device: &Device) -> Self {
        // 新缓冲全是零，一艘也没有。
        let head = device.create_buffer(&BufferDescriptor {
            label: Some("dry hulls"),
            size: std::mem::size_of::<Head>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("dry hull cells"),
            size: Extent3d {
                width: ACROSS,
                height: ROWS,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R32Uint,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        Self {
            head,
            texture,
            view,
            filled: false,
            held: Vec::new(),
        }
    }

    pub fn entries(&self) -> [BindGroupEntry<'_>; 2] {
        [
            BindGroupEntry {
                binding: BINDING,
                resource: self.head.as_entire_binding(),
            },
            BindGroupEntry {
                binding: BITS_BINDING,
                resource: BindingResource::TextureView(&self.view),
            },
        ]
    }
}

/// 离 `eye` 近的先放，放不下的跳过。`origin` 是渲染原点。
/// 第二项是放进去的几艘，格子按这个次序一艘接一艘排。
fn pack(hulls: &[PlacedHull], eye: DVec3, origin: DVec3) -> (Head, Vec<Arc<DryHull>>) {
    let mut head = Head::zeroed();
    let mut near: Vec<_> = hulls.iter().collect();
    let away = |h: &PlacedHull| h.place.at.distance_squared(eye);
    near.sort_by(|a, b| away(a).total_cmp(&away(b)));
    let (mut chosen, mut used) = (Vec::new(), 0);
    for h in near {
        let words = h.hull.bits().len();
        if chosen.len() == MOST {
            break;
        }
        if used + words > WORDS {
            continue;
        }
        let place = Placement {
            at: h.place.at - origin,
            ..h.place
        };
        let corner = DVec3::from(h.hull.lo().map(f64::from)).as_vec3();
        let [x, y, z] = h.hull.size();
        head.all[chosen.len()] = Hull {
            into: (Mat4::from_translation(-corner) * place.matrix().inverse()).to_cols_array(),
            size: [x, y, z, used as u32],
        };
        used += words;
        chosen.push(h.hull.clone());
    }
    head.count[0] = chosen.len() as u32;
    (head, chosen)
}

/// 要传的整行：几艘船的格子首尾相接，末行补零。
fn rows(chosen: &[Arc<DryHull>]) -> Vec<u32> {
    let mut words: Vec<u32> = chosen.iter().flat_map(|h| h.bits()).copied().collect();
    words.resize(words.len().next_multiple_of(ACROSS as usize), 0);
    words
}

impl VoxelRenderer {
    /// 这一帧有哪些干船舱，主世界的水不画进去。每帧在画之前给一次，`eye` 是镜头。
    pub fn set_dry_hulls(&mut self, hulls: &[PlacedHull], eye: DVec3) {
        let dry = &mut self.dry_hulls;
        if hulls.is_empty() && !std::mem::take(&mut dry.filled) {
            return;
        }
        let [x, z] = self.origin.blocks();
        let (head, chosen) = pack(hulls, eye, DVec3::new(x as f64, 0., z as f64));
        dry.filled = !hulls.is_empty();
        self.queue
            .write_buffer(&dry.head, 0, bytemuck::bytes_of(&head));
        let same = dry.held.len() == chosen.len()
            && dry.held.iter().zip(&chosen).all(|(a, b)| Arc::ptr_eq(a, b));
        if same || chosen.is_empty() {
            return;
        }
        let words = rows(&chosen);
        self.queue.write_texture(
            dry.texture.as_image_copy(),
            bytemuck::cast_slice(&words),
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ACROSS * 4),
                rows_per_image: None,
            },
            Extent3d {
                width: ACROSS,
                height: words.len() as u32 / ACROSS,
                depth_or_array_layers: 1,
            },
        );
        dry.held = chosen;
    }
}

#[cfg(test)]
mod tests;
