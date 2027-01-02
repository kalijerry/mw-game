//! 一大群机器的会动部件：形状建一次，每帧只算姿态，远近分档，看不见的不算。

use super::{occlude, solid, Group, Placed, Rig, Slots, UNITS};
use crate::voxel::parts::{PartFrame, PartInstance, PartRun};
use crate::voxel::{Frustum, MeshPart};
use glam::{DVec3, Mat3, Mat4, Quat, Vec3};
use std::collections::BTreeMap;
mod fill;
mod lod;
use fill::{still_groups, still_groups_of};
use lod::TierHistory;
pub use lod::{
    lod_solids, occupied_distance, select_tier, size_scale, Tier, LOD_COUNT, MID_DIST, NEAR_DIST,
    SHADOW_MID_SCALE, SIZE_SCALE_DIVISOR, TIER_HYSTERESIS,
};

/// 部件半径与距离之比大于它时允许投影子。一格大的部件约 20 格内。
const FINE: f32 = 1. / 40.;
/// 小于它时在画面上只剩两三个像素，不画。
const GONE: f32 = 1. / 400.;

/// 一份活大约多少台，少于这么多不值得开线程。
const SHARE: usize = 1000;
/// 最多分几份，给区块和模拟的线程留地方。
const MAX_SHARES: usize = 4;

/// 一台摆在世界里的机器。
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    /// 稳定编号，同一台机器每帧相同。
    pub id: u64,
    /// 造型编号，来自 [`Crowd::find`]。
    pub rig: u32,
    pub placed: Placed,
}

/// 从哪里看。
#[derive(Clone, Copy, Debug)]
pub struct Viewpoint {
    pub eye: DVec3,
    /// 以 `eye` 为原点的视锥。
    pub frustum: Frustum,
}

struct Part {
    group: Group,
    /// 近档形状的编号；中档、远档紧跟其后（共 [`LOD_COUNT`] 个）。
    shape: u32,
    /// 静止时包围盒的半对角线，造型单位。
    radius: f32,
}

/// 手做低模覆盖的单组部件，只占一个形状下标。
struct TierPart {
    group: Group,
    shape: u32,
    radius: f32,
}

struct Kind {
    rig: Rig,
    parts: Vec<Part>,
    /// 手做的中档（`[0]`）与远档（`[1]`）低模覆盖；`None` 表示沿用自动简化。
    overrides: [Option<Vec<TierPart>>; 2],
}

/// 全部造型的会动部件。
#[derive(Default)]
pub struct Crowd {
    kinds: Vec<Kind>,
    names: BTreeMap<String, u32>,
    shapes: Vec<MeshPart>,
    /// 每份活各自的装箱，留着下一帧接着用。
    shares: Vec<Share>,
    /// 每台机器上一帧的档位，用于边界回差。
    tiers: TierHistory,
}

/// 一份活算出的部件。
#[derive(Default)]
struct Share {
    /// 每个形状这一帧的实例，分只投影、又投影又可见、只可见三类。
    bins: Vec<[Vec<PartInstance>; 3]>,
    /// 本份机器本帧选出的档位，并行结束后统一写入 [`Crowd::tiers`]。
    seen_tiers: Vec<(u64, Tier)>,
    order: Print,
}

fn mesh_radius(mesh: &MeshPart) -> f32 {
    if mesh.vertices.is_empty() {
        return 0.;
    }
    let lo = mesh
        .vertices
        .iter()
        .fold(Vec3::MAX, |a, v| a.min(Vec3::from(v.pos)));
    let hi = mesh
        .vertices
        .iter()
        .fold(Vec3::MIN, |a, v| a.max(Vec3::from(v.pos)));
    (hi - lo).length() / 2.
}

impl Crowd {
    /// 只含会动的部件，机身由调用方用 [`Rig::still`] 并进区块网格。`slots` 是贴图名到驻留槽位的表。
    pub fn new(rigs: &BTreeMap<String, Rig>, slots: &Slots) -> Self {
        Self::build(rigs, slots, false)
    }

    /// 机身也当部件画，适合会随时放下、拆走的机器。
    pub fn whole(rigs: &BTreeMap<String, Rig>, slots: &Slots) -> Self {
        Self::build(rigs, slots, true)
    }

    fn build(rigs: &BTreeMap<String, Rig>, slots: &Slots, bodies: bool) -> Self {
        let mut crowd = Self::default();
        for (name, rig) in rigs {
            let still = if bodies {
                still_groups(rig)
            } else {
                Vec::new()
            };
            let moving = rig.groups.iter().filter(|g| !g.ops.is_empty());
            let parts = still
                .iter()
                .chain(moving)
                .map(|g| crowd.part(g, slots))
                .collect();
            let overrides = [
                rig.lod_mid
                    .as_deref()
                    .map(|gs| crowd.override_parts(gs, bodies, slots)),
                rig.lod_far
                    .as_deref()
                    .map(|gs| crowd.override_parts(gs, bodies, slots)),
            ];
            let rig = rig.clone();
            crowd.names.insert(name.clone(), crowd.kinds.len() as u32);
            crowd.kinds.push(Kind {
                rig,
                parts,
                overrides,
            });
        }
        crowd
    }

    fn part(&mut self, group: &Group, slots: &Slots) -> Part {
        let shape = self.shapes.len() as u32;
        let around = group
            .ops
            .is_empty()
            .then(|| occlude::Around::of(std::iter::once(group)));
        for tier in Tier::ALL {
            let mut mesh = MeshPart::default();
            let style = solid::Style {
                slots,
                light: [0; 2],
                near: around.as_ref(),
                coarse: tier.coarse_mesh(),
            };
            for s in lod_solids(group, tier).iter() {
                solid::push(s, Mat4::IDENTITY, &style, &mut mesh);
            }
            self.shapes.push(mesh);
        }
        Part {
            group: group.clone(),
            shape,
            radius: mesh_radius(&self.shapes[shape as usize]),
        }
    }

    fn override_parts(&mut self, groups: &[Group], bodies: bool, slots: &Slots) -> Vec<TierPart> {
        let still = if bodies {
            still_groups_of(groups)
        } else {
            Vec::new()
        };
        let moving = groups.iter().filter(|g| !g.ops.is_empty());
        still
            .iter()
            .chain(moving)
            .map(|g| {
                let shape = self.shapes.len() as u32;
                let around = g
                    .ops
                    .is_empty()
                    .then(|| occlude::Around::of(std::iter::once(g)));
                let mut mesh = MeshPart::default();
                let style = solid::Style {
                    slots,
                    light: [0; 2],
                    near: around.as_ref(),
                    coarse: true,
                };
                for s in &g.solids {
                    solid::push(s, Mat4::IDENTITY, &style, &mut mesh);
                }
                let radius = mesh_radius(&mesh);
                self.shapes.push(mesh);
                TierPart {
                    group: g.clone(),
                    shape,
                    radius,
                }
            })
            .collect()
    }

    /// 造型编号。
    pub fn find(&self, name: &str) -> Option<u32> {
        self.names.get(name).copied()
    }

    /// 按编号取造型。
    pub fn rig(&self, id: u32) -> Option<&Rig> {
        self.kinds.get(id as usize).map(|k| &k.rig)
    }

    /// 要上传一次的全部形状，下标就是形状编号。
    pub fn shapes(&self) -> &[MeshPart] {
        &self.shapes
    }

    /// 算出这一帧的部件，写进 `out`。机器多时分给几个线程，结果和机器的先后一致。
    pub fn pose(&mut self, stands: &[Stand], view: &Viewpoint, out: &mut PartFrame) {
        out.clear();
        let shares = stands.len().div_ceil(SHARE).clamp(1, MAX_SHARES);
        self.shares.resize_with(shares, Share::default);
        let (kinds, shapes, history) = (&self.kinds, self.shapes.len(), &self.tiers);
        let each = stands.len().div_ceil(shares).max(1);
        let mut work = self.shares.iter_mut().zip(
            stands
                .chunks(each)
                .chain(std::iter::repeat(&[] as &[Stand])),
        );
        let first = work.next();
        std::thread::scope(|scope| {
            for (share, stands) in work {
                scope.spawn(move || share.fill(kinds, shapes, stands, view, history));
            }
            if let Some((share, stands)) = first {
                share.fill(kinds, shapes, stands, view, history);
            }
        });
        let mut order = Print::default();
        self.shares.iter().for_each(|s| order.add(s.order.0));
        out.order = order.0;
        self.tiers.commit(
            self.shares
                .iter()
                .flat_map(|s| s.seen_tiers.iter().copied()),
        );
        for shape in 0..shapes {
            let first = out.instances.len() as u32;
            let [hidden, both, plain] = [0, 1, 2].map(|bin| {
                let before = out.instances.len();
                for share in &self.shares {
                    out.instances.extend_from_slice(&share.bins[shape][bin]);
                }
                (out.instances.len() - before) as u32
            });
            let count = hidden + both + plain;
            if count > 0 {
                out.runs.push(PartRun {
                    shape: shape as u32,
                    first,
                    hidden,
                    casts: hidden + both,
                    count,
                });
            }
        }
    }
}

/// 顺序敏感的指纹。
struct Print(u64);
