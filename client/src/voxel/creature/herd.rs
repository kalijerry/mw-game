//! 一大群生物的合批画法：每种造型只上传一次，每帧每只只给位置、朝向、受光和关节量。
//!
//! 场景层用 [`Herd`] 填好 [`CreatureFrame`]，图形后端照着画。顶点怎么跟着关节走写在后端的
//! `shaders/creature_pose.wgsl`，要和 [`super::push_creature`] 摆出同一个姿势。
//! 超过 [`LOD_DISTANCE`] 格的生物改用简化造型，并跳过关节三角函数计算。

mod fill;
mod types;

use super::{CreatureModel, CreatureShape, CreatureSkin};
use crate::voxel::actor_mesh::{actor_meshes, ActorDraw};
use fill::{fill, nearest, species_slot, Near, RunWork};
use glam::DVec3;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
pub use types::{
    CreatureFrame, CreatureInstance, CreatureRun, MirrorReach, PoseInput, CREATURE_BYTES,
};

/// 离最近的高精度观察点（主相机或近处监控探头）不小于这么多格时改用简化模型。
pub const LOD_DISTANCE: f32 = 48.0;
const LOD_DIST_SQ: f64 = (LOD_DISTANCE as f64) * (LOD_DISTANCE as f64);

/// 远距简化造型的惰性状态：未用到远距时不构建、不占显存。
enum LodSlot {
    /// 尚未构建，保存原造型的索引数量。
    Pending(usize),
    /// 原造型已经足够简单，复用 `shape`。
    Same,
    /// 已构建的简化造型编号。
    Simple(u32),
}

/// 用过的一种造型：种类、贴图和材质包模型都相同才算同一种。
struct Kind {
    tiles: [u16; 6],
    /// 按地址认。这里留着一份，地址不会挪作他用。
    model: Option<Arc<CreatureModel>>,
    /// 不能合批的没有编号。
    shape: Option<u32>,
    lod: LodSlot,
    reach: f32,
    faces: usize,
}

impl Kind {
    fn fits(&self, skin: &CreatureSkin) -> bool {
        let same = match (&self.model, &skin.model) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same && self.tiles == skin.tiles
    }
}

#[inline]
fn dist_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

/// 见过的全部造型。
#[derive(Default)]
pub struct Herd {
    /// 按 `species_slot` 直接索引，避免热路径哈希查询。
    kinds: Vec<Vec<Kind>>,
    shapes: Vec<CreatureShape>,
    revision: u64,
    /// 每种造型（含简化造型）这一帧是 `draws` 里的哪几只，留着下一帧接着用。
    bins: Vec<Vec<u32>>,
    /// 与 `bins` 一一对应：是否为简化造型（仅随倒地下沉）。
    bin_simple: Vec<bool>,
    /// 复用展平后的下标缓冲，避免每帧重新分配。
    order: Vec<u32>,
    runs_work: Vec<RunWork>,
}

static REVISIONS: AtomicU64 = AtomicU64::new(1);

impl Herd {
    /// 要常驻显存的全部造型，下标就是造型编号。只增不减。
    pub fn shapes(&self) -> &[CreatureShape] {
        &self.shapes
    }

    /// 造型表的版本，多一种就换一个；不同的 [`Herd`] 不会重号。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 指定造型编号是否为远距简化造型。
    pub fn is_simple(&self, shape: u32) -> bool {
        self.bin_simple
            .get(shape as usize)
            .copied()
            .unwrap_or(false)
    }

    fn push_shape(&mut self, shape: CreatureShape, simple: bool) -> u32 {
        let id = self.shapes.len() as u32;
        self.shapes.push(shape);
        self.bins.push(Vec::new());
        self.bin_simple.push(simple);
        id
    }

    fn kind_pos(&mut self, skin: &CreatureSkin) -> (usize, usize, Option<u32>, f32, usize) {
        let slot = species_slot(skin.species);
        if slot >= self.kinds.len() {
            self.kinds.resize_with(slot + 1, Vec::new);
        }
        let same = &self.kinds[slot];
        if let Some(at) = same.iter().position(|k| k.fits(skin)) {
            let k = &same[at];
            return (slot, at, k.shape, k.reach, k.faces);
        }
        let made = CreatureShape::of(skin);
        // 趴下和浮件的起伏也算进伸出的长度。
        let lift = (skin.lie_drop().abs() + 2.) * super::UNIT;
        let reach = made.as_ref().map_or(0., |s| s.reach() + lift);
        let faces = made.as_ref().map_or(0, |s| s.mesh.indices.len() / 6);
        let (shape, lod) = if let Some(full) = made {
            let full_indices = full.mesh.indices.len();
            let full_id = self.push_shape(full, false);
            self.revision = REVISIONS.fetch_add(1, Ordering::Relaxed);
            (Some(full_id), LodSlot::Pending(full_indices))
        } else {
            (None, LodSlot::Same)
        };
        let same = &mut self.kinds[slot];
        let at = same.len();
        same.push(Kind {
            tiles: skin.tiles,
            model: skin.model.clone(),
            shape,
            lod,
            reach,
            faces,
        });
        (slot, at, shape, reach, faces)
    }

    fn lod_shape(&mut self, skin: &CreatureSkin, slot: usize, at: usize, full_shape: u32) -> u32 {
        let full_indices = match self.kinds[slot][at].lod {
            LodSlot::Simple(id) => return id,
            LodSlot::Same => return full_shape,
            LodSlot::Pending(n) => n,
        };
        let next = match CreatureShape::simple(skin, full_indices) {
            Some(lod) => {
                let id = self.push_shape(lod, true);
                self.revision = REVISIONS.fetch_add(1, Ordering::Relaxed);
                LodSlot::Simple(id)
            }
            None => LodSlot::Same,
        };
        let out = match next {
            LodSlot::Simple(id) => id,
            _ => full_shape,
        };
        self.kinds[slot][at].lod = next;
        out
    }

    /// 使用借用输入填好这一帧，返回不能合批的下标。`mirror` 给出时另拼近处几只的网格。
    /// `detail_eyes` 为空时全部用高精度造型；否则离所有观察点不小于 [`LOD_DISTANCE`] 的用简化造型。
    pub fn pose_inputs(
        &mut self,
        inputs: &[PoseInput<'_>],
        mirror: Option<MirrorReach>,
        detail_eyes: &[[f64; 3]],
        revision: u64,
        out: &mut CreatureFrame,
    ) -> Vec<usize> {
        out.runs.clear();
        out.near.clear();
        self.bins.iter_mut().for_each(Vec::clear);
        self.order.clear();
        self.runs_work.clear();
        let (mut rest, mut near) = (Vec::new(), Vec::new());
        let single_eye = (detail_eyes.len() == 1).then(|| detail_eyes[0]);
        for (i, input) in inputs.iter().enumerate() {
            let (slot, at, Some(full_shape), reach, faces) = self.kind_pos(input.skin) else {
                rest.push(i);
                continue;
            };
            let far = match single_eye {
                Some(e) => dist_sq(input.actor.pos, e) >= LOD_DIST_SQ,
                None => {
                    !detail_eyes.is_empty()
                        && detail_eyes
                            .iter()
                            .all(|&e| dist_sq(input.actor.pos, e) >= LOD_DIST_SQ)
                }
            };
            let shape = if far {
                self.lod_shape(input.skin, slot, at, full_shape)
            } else {
                full_shape
            };
            if let Some(mirror) = &mirror {
                let away = DVec3::from(input.actor.pos).distance(mirror.eye.into()) as f32;
                let near_by = Near {
                    index: i,
                    away,
                    reach: reach + input.tip.sink.abs(),
                    faces,
                };
                if near_by.closest() < mirror.reach {
                    near.push(near_by);
                }
            }
            self.bins[shape as usize].push(i as u32);
        }
        self.order.reserve(inputs.len() - rest.len());
        for (shape, bin) in self.bins.iter().enumerate().filter(|(_, b)| !b.is_empty()) {
            let first = self.order.len();
            let count = bin.len();
            out.runs.push(CreatureRun {
                shape: shape as u32,
                first: first as u32,
                count: count as u32,
            });
            self.runs_work.push(RunWork {
                first,
                count,
                simple: self.bin_simple[shape],
            });
            self.order.extend_from_slice(bin);
        }
        fill(inputs, &self.order, &self.runs_work, &mut out.instances);
        if let Some(mirror) = mirror {
            let chosen: Vec<ActorDraw> = nearest(near, mirror.faces)
                .into_iter()
                .map(|idx| {
                    let inp = &inputs[idx];
                    ActorDraw {
                        actor: inp.actor.clone(),
                        tile: 0,
                        eye_tile: 0,
                        skin: None,
                        creature: Some(CreatureSkin {
                            down: inp.down,
                            ..inp.skin.clone()
                        }),
                        arrow: None,
                        tip: inp.tip,
                        anim: inp.anim,
                        block_light: inp.block_light,
                        sky_light: inp.sky_light,
                        hurt: inp.hurt,
                    }
                })
                .collect();
            out.near = actor_meshes(&chosen, revision);
        }
        rest
    }

    /// 填好这一帧，返回不能合批、要逐顶点拼网格的那些。`mirror` 给出时另拼近处几只的网格。
    /// `detail_eyes` 为空时全部用高精度造型；否则离所有观察点不小于 [`LOD_DISTANCE`] 的用简化造型。
    pub fn pose<'a>(
        &mut self,
        draws: &'a [ActorDraw],
        mirror: Option<MirrorReach>,
        detail_eyes: &[[f64; 3]],
        revision: u64,
        out: &mut CreatureFrame,
    ) -> Vec<&'a ActorDraw> {
        let mut inputs = Vec::with_capacity(draws.len());
        let mut rest_idx = Vec::new();
        let mut input_to_draw = Vec::with_capacity(draws.len());
        for (i, draw) in draws.iter().enumerate() {
            if let Some(skin) = draw.creature.as_ref() {
                inputs.push(PoseInput::from_draw(draw, skin));
                input_to_draw.push(i);
            } else {
                rest_idx.push(i);
            }
        }
        let unbatched = self.pose_inputs(&inputs, mirror, detail_eyes, revision, out);
        rest_idx.extend(unbatched.into_iter().map(|idx| input_to_draw[idx]));
        rest_idx.sort_unstable();
        rest_idx.into_iter().map(|i| &draws[i]).collect()
    }
}
