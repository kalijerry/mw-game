//! 灯影里会动的东西：掉落物、玩家、生物和机器部件。
//!
//! 静止区块的图另存一份（第一次有东西投影子时才建）。某面里的投射体变了，就把静止图拷回来再画上它们；
//! 没变就什么都不做，所以站着不动的东西和停着的机器不花钱，东西走开后拷一次就干净。
use super::super::creatures::Creatures;
use super::super::dynamic::DynamicRing;
use super::super::effects::Effects;
use super::super::parts::Parts;
use super::super::VoxelRenderer;
use super::{EDGE, LAMPS};
use crate::pipeline::DEPTH;
use glam::{Mat4, Vec3};
use mw_scene::voxel::Frustum;
use std::ops::Range;
use wgpu::*;

mod draw;
mod gather;

pub(super) use draw::{Draw, Inputs};
pub(in crate::voxel) use gather::{overlaps, Caster, Source};

const FACES: usize = LAMPS * 6;

/// 一张与灯影图同样大小的深度图和逐层视图。
struct Still {
    texture: Texture,
    layers: Vec<TextureView>,
}

#[derive(Clone, Default)]
struct FaceHits {
    hits: Range<usize>,
    hash: u64,
    /// 这盏灯的静止图可用，本帧要核对这一面。
    live: bool,
}

pub(super) struct MoverMaps {
    still: Option<Still>,
    /// 各面显示图上现在叠着的投射体哈希，0 是什么都没叠。
    shown: [u64; FACES],
    faces: [FaceHits; FACES],
    casters: Vec<Caster>,
    hits: Vec<u32>,
    picked: Vec<(f32, u32)>,
    /// 本帧更新了几面。
    pub updated: u32,
}

impl Default for MoverMaps {
    fn default() -> Self {
        Self {
            still: None,
            shown: [0; FACES],
            faces: std::array::from_fn(|_| FaceHits::default()),
            casters: Vec::new(),
            hits: Vec::new(),
            picked: Vec::new(),
            updated: 0,
        }
    }
}

impl MoverMaps {
    /// 静止区块该画到哪一层：建过静止图就画进它，否则直接画进显示图。
    pub fn still_layer(&self, layer: usize) -> Option<&TextureView> {
        self.still.as_ref().map(|s| &s.layers[layer])
    }

    /// 挑出各盏灯各面里的投射体。`lamps` 按槽给出灯的位置和照明半径，没有可用静止图的为空。
    /// 第一次有东西要投影子时建静止图，并把显示图拷进去。
    pub fn plan(
        &mut self,
        (device, encoder): (&Device, &mut CommandEncoder),
        shown: &Texture,
        lamps: &[Option<(Vec3, f32)>; LAMPS],
        projections: &[Mat4; 6],
        inputs: Option<&Inputs<'_>>,
    ) {
        self.casters.clear();
        self.hits.clear();
        if let Some(inputs) = inputs.filter(|_| lamps.iter().any(Option::is_some)) {
            // 先用持图灯的总包围盒粗筛，灯外的东西不算哈希、不进清单。
            let start = [Vec3::INFINITY, Vec3::NEG_INFINITY];
            let within = lamps
                .iter()
                .flatten()
                .fold(start, |[low, high], &(at, reach)| {
                    [low.min(at - reach), high.max(at + reach)]
                });
            gather::all(inputs, within, &mut self.casters);
        }
        for (slot, lamp) in lamps.iter().enumerate() {
            let faces = &mut self.faces[slot * 6..slot * 6 + 6];
            let Some((at, reach)) = *lamp else {
                faces.iter_mut().for_each(|f| f.live = false);
                continue;
            };
            gather::near(&self.casters, at, reach, &mut self.picked);
            let view = Mat4::from_translation(-at);
            for (face, projection) in faces.iter_mut().zip(projections) {
                let frustum = Frustum::from_view_proj(*projection * view);
                let start = self.hits.len();
                let mut hash = 0u64;
                for &(_, i) in &self.picked {
                    let c = &self.casters[i as usize];
                    if frustum.intersects_aabb(c.low.into(), c.high.into()) {
                        self.hits.push(i);
                        hash = hash.wrapping_add(c.hash);
                    }
                }
                // 同类的排在一起，画的时候少换管线。
                self.hits[start..].sort_unstable();
                *face = FaceHits {
                    hits: start..self.hits.len(),
                    hash,
                    live: true,
                };
            }
        }
        if self.still.is_none() && self.faces.iter().any(|f| f.live && f.hash != 0) {
            let still = Still::new(device);
            encoder.copy_texture_to_texture(
                shown.as_image_copy(),
                still.texture.as_image_copy(),
                shown.size(),
            );
            self.still = Some(still);
        }
    }
}

impl Still {
    fn new(device: &Device) -> Self {
        let texture = texture(device, "voxel lamp still maps");
        let layers = (0..FACES as u32).map(|k| layer(&texture, k)).collect();
        Self { texture, layers }
    }
}

/// 全部灯影层的一张深度图，可以互相拷贝。
pub(super) fn texture(device: &Device, label: &str) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: EDGE,
            height: EDGE,
            depth_or_array_layers: FACES as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: DEPTH,
        usage: TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::TEXTURE_BINDING
            | TextureUsages::COPY_SRC
            | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub(super) fn layer(texture: &Texture, k: u32) -> TextureView {
    texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2),
        base_array_layer: k,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

impl VoxelRenderer {
    /// 上一帧因为会动的东西更新了几面灯影，供性能统计。
    pub fn lamp_mover_faces(&self) -> u32 {
        let maps = self.shadow.as_ref().and_then(|s| s.lamps.as_ref());
        maps.map_or(0, |m| m.movers.updated)
    }

    /// 画会动的东西要用的灯图和管线都装着，相关效果也开着。开不开由画质项决定。
    pub(crate) fn lamp_movers_installed(&self) -> bool {
        let p = &self.pipelines;
        self.effects.has(Effects::LAMP)
            && self.effects.has(Effects::SHADOW)
            && self.shadow.as_ref().is_some_and(|s| s.lamps.is_some())
            && p.lamp_shadow.is_some()
            && p.lamp_creatures.is_some()
            && p.lamp_parts.is_some()
    }
}

/// 几份会动内容的借用，和画灯影时对区块表的可变借用分开。
pub(super) fn inputs<'a>(
    dynamic: &'a DynamicRing,
    unseen: &'a DynamicRing,
    creatures: &'a Creatures,
    parts: &'a Parts,
    origin: [i64; 2],
) -> Inputs<'a> {
    Inputs {
        dynamic,
        unseen,
        creatures,
        parts,
        origin,
    }
}
