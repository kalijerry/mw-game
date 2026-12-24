//! 一大群生物的合批画法：每种造型只上传一次，每帧每只只给位置、朝向、受光和关节量。
//!
//! 场景层用 [`Herd`] 填好 [`CreatureFrame`]，图形后端照着画。顶点怎么跟着关节走写在后端的
//! `shaders/creature_pose.wgsl`，要和 [`super::push_creature`] 摆出同一个姿势。

use super::pose::{joints, within_turn, Joints, JOINTS};
use super::{CreatureModel, CreatureShape, CreatureSkin, Species};
use crate::voxel::actor_mesh::{actor_meshes, ActorDraw};
use crate::voxel::actor_tip::Tip;
use crate::voxel::mesh::ChunkMesh;
use crate::voxel::vertex::flags;
use glam::{DVec3, Quat, Vec3};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// 一只生物这一帧的样子。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CreatureInstance {
    /// 稳定编号，后端据此找到同一只上一帧的姿势。
    pub id: u64,
    /// 脚底，世界坐标。
    pub feet: [f64; 3],
    pub scale: f32,
    /// 整只的转动：先转朝向，再侧倒、前倾，最后跟着地面歪。
    pub turn: [f32; 4],
    /// 只有朝向的转角。明暗按歪倒之前的朝向算，和逐顶点的画法一样。
    pub yaw: f32,
    pub joints: Joints,
    /// 方块光与天光，0..=255。
    pub light: [u8; 2],
    /// 受击变红的级别，0..=4。
    pub hurt: u8,
}

/// 一个 [`CreatureInstance`] 上传时的字节数。
pub const CREATURE_BYTES: usize = 80;

impl CreatureInstance {
    /// 上传布局，全是小端单精度浮点：脚底减去渲染原点 `origin`（x、z）、大小、整只的转动、
    /// 十个关节量、朝向；最后四个字节是两份光照、受击级别和空位。
    pub fn to_bytes(&self, origin: [i64; 2]) -> [u8; CREATURE_BYTES] {
        let mut row = [0.; CREATURE_BYTES / 4 - 1];
        row[0] = (self.feet[0] - origin[0] as f64) as f32;
        row[1] = self.feet[1] as f32;
        row[2] = (self.feet[2] - origin[1] as f64) as f32;
        row[3] = self.scale;
        row[4..8].copy_from_slice(&self.turn);
        row[8..8 + JOINTS].copy_from_slice(&self.joints);
        row[8 + JOINTS] = self.yaw;
        let mut out = [0; CREATURE_BYTES];
        for (slot, v) in out.chunks_exact_mut(4).zip(row) {
            slot.copy_from_slice(&v.to_le_bytes());
        }
        let [block, sky] = self.light;
        out[CREATURE_BYTES - 4..].copy_from_slice(&[block, sky, self.hurt, 0]);
        out
    }
}

/// 同一造型的一段连续实例。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreatureRun {
    /// 造型编号，即 [`Herd::shapes`] 的下标。
    pub shape: u32,
    pub first: u32,
    pub count: u32,
}

/// 一帧里合批画的全部生物。
#[derive(Clone, Debug, Default)]
pub struct CreatureFrame {
    pub instances: Vec<CreatureInstance>,
    pub runs: Vec<CreatureRun>,
    /// 镜头近处几只的网格。逐光线的倒影按面查找，用不上实例。
    pub near: Vec<ChunkMesh>,
}

/// 逐光线的倒影收哪些面：离 `eye` 不到 `reach` 格的，最近的 `faces` 个。
#[derive(Clone, Copy, Debug)]
pub struct MirrorReach {
    pub eye: [f64; 3],
    pub reach: f32,
    pub faces: usize,
}

/// 一份活大约多少只，少于这么多不值得开线程。
const SHARE: usize = 1000;
/// 最多分几份，给区块和模拟的线程留地方。
const MAX_SHARES: usize = 4;

/// 用过的一种造型：种类、贴图和材质包模型都相同才算同一种。
struct Kind {
    tiles: [u16; 6],
    /// 按地址认。这里留着一份，地址不会挪作他用。
    model: Option<Arc<CreatureModel>>,
    /// 不能合批的没有编号。
    shape: Option<u32>,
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

/// 见过的全部造型。
#[derive(Default)]
pub struct Herd {
    kinds: HashMap<Species, Vec<Kind>>,
    shapes: Vec<CreatureShape>,
    revision: u64,
    /// 每种造型这一帧是 `draws` 里的哪几只，留着下一帧接着用。
    bins: Vec<Vec<u32>>,
}

impl Herd {
    /// 要常驻显存的全部造型，下标就是造型编号。只增不减。
    pub fn shapes(&self) -> &[CreatureShape] {
        &self.shapes
    }

    /// 造型表的版本，多一种就换一个；不同的 [`Herd`] 不会重号。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn kind(&mut self, skin: &CreatureSkin) -> &Kind {
        let same = self.kinds.entry(skin.species).or_default();
        if let Some(at) = same.iter().position(|k| k.fits(skin)) {
            return &same[at];
        }
        static REVISIONS: AtomicU64 = AtomicU64::new(1);
        let made = CreatureShape::of(skin);
        // 趴下和浮件的起伏也算进伸出的长度。
        let lift = (skin.lie_drop().abs() + 2.) * super::UNIT;
        same.push(Kind {
            tiles: skin.tiles,
            model: skin.model.clone(),
            shape: made.as_ref().map(|_| self.shapes.len() as u32),
            reach: made.as_ref().map_or(0., |s| s.reach() + lift),
            faces: made.as_ref().map_or(0, |s| s.mesh.indices.len() / 6),
        });
        if let Some(shape) = made {
            self.shapes.push(shape);
            self.bins.push(Vec::new());
            self.revision = REVISIONS.fetch_add(1, Ordering::Relaxed);
        }
        &same[same.len() - 1]
    }

    /// 填好这一帧，返回不能合批、要逐顶点拼网格的那些。`mirror` 给出时另拼近处几只的网格。
    pub fn pose<'a>(
        &mut self,
        draws: &'a [ActorDraw],
        mirror: Option<MirrorReach>,
        revision: u64,
        out: &mut CreatureFrame,
    ) -> Vec<&'a ActorDraw> {
        out.runs.clear();
        out.near.clear();
        self.bins.iter_mut().for_each(Vec::clear);
        let (mut rest, mut near) = (Vec::new(), Vec::new());
        for (i, draw) in draws.iter().enumerate() {
            let kind = draw.creature.as_ref().map(|skin| self.kind(skin));
            let Some((kind, shape)) = kind.and_then(|k| Some((k, k.shape?))) else {
                rest.push(draw);
                continue;
            };
            if let Some(mirror) = &mirror {
                let near_by = Near {
                    draw,
                    away: DVec3::from(draw.actor.pos).distance(mirror.eye.into()) as f32,
                    reach: kind.reach + draw.tip.sink.abs(),
                    faces: kind.faces,
                };
                if near_by.closest() < mirror.reach {
                    near.push(near_by);
                }
            }
            self.bins[shape as usize].push(i as u32);
        }
        let mut order = Vec::with_capacity(draws.len() - rest.len());
        for (shape, bin) in self.bins.iter().enumerate().filter(|(_, b)| !b.is_empty()) {
            out.runs.push(CreatureRun {
                shape: shape as u32,
                first: order.len() as u32,
                count: bin.len() as u32,
            });
            order.extend_from_slice(bin);
        }
        fill(draws, &order, &mut out.instances);
        if let Some(mirror) = mirror {
            out.near = actor_meshes(nearest(near, mirror.faces), revision);
        }
        rest
    }
}

/// 按 `order` 的先后算出每只的姿势。多的时候分给几个线程，结果和分几份无关。
fn fill(draws: &[ActorDraw], order: &[u32], out: &mut Vec<CreatureInstance>) {
    out.resize(order.len(), CreatureInstance::default());
    let shares = order.len().div_ceil(SHARE).clamp(1, MAX_SHARES);
    let each = order.len().div_ceil(shares).max(1);
    let fill = |(order, out): (&[u32], &mut [CreatureInstance])| {
        for (&i, slot) in order.iter().zip(out) {
            let draw = &draws[i as usize];
            if let Some(skin) = &draw.creature {
                *slot = instance(draw, skin);
            }
        }
    };
    let mut work = order.chunks(each).zip(out.chunks_mut(each));
    let first = work.next();
    std::thread::scope(|scope| {
        work.for_each(|share| {
            scope.spawn(move || fill(share));
        });
        first.map(fill);
    });
}

/// 离镜头不远的一只。
struct Near<'a> {
    draw: &'a ActorDraw,
    /// 脚底到镜头，格。
    away: f32,
    /// 身上离脚底最远的一点，格。
    reach: f32,
    faces: usize,
}

impl Near<'_> {
    fn closest(&self) -> f32 {
        self.away - self.reach
    }

    fn farthest(&self) -> f32 {
        self.away + self.reach
    }
}

/// 最近的 `faces` 个面只可能长在哪几只身上。整只都近的凑够这么多面以后，
/// 比它们全都远的就不用看了，所以挑面的结果和把每一只都交过去一样。
fn nearest(mut near: Vec<Near<'_>>, faces: usize) -> impl Iterator<Item = &ActorDraw> {
    near.sort_by(|a, b| a.farthest().total_cmp(&b.farthest()));
    let mut sum = 0;
    let enough = near.iter().find(|n| {
        sum += n.faces;
        sum >= faces
    });
    let edge = enough.map_or(f32::INFINITY, Near::farthest);
    near.retain(|n| n.closest() <= edge);
    near.into_iter().map(|n| n.draw)
}

fn instance(draw: &ActorDraw, skin: &CreatureSkin) -> CreatureInstance {
    let a = &draw.actor;
    let yaw = draw.anim.yaw.unwrap_or(a.yaw);
    let facing = within_turn(yaw + PI);
    let mut feet = DVec3::from(a.pos);
    let mut turn = Quat::from_rotation_y(facing);
    if draw.tip != Tip::default() {
        turn = draw.tip.turn(yaw) * turn;
    }
    let ground = (a.tilt != [0.; 2]).then(|| Tip::standing(a.tilt).turn(a.yaw));
    let sink = Vec3::Y * -draw.tip.sink;
    feet += ground.map_or(sink, |g| g * sink).as_dvec3();
    if let Some(ground) = ground {
        turn = ground * turn;
    }
    CreatureInstance {
        id: a.id,
        feet: feet.to_array(),
        scale: draw.tip.scale(),
        turn: turn.to_array(),
        yaw: facing,
        joints: joints(
            skin.species,
            skin.lie_drop(),
            &skin.paced(&draw.anim),
            skin.down,
        ),
        light: [draw.block_light, draw.sky_light],
        hurt: flags::hurt_step(draw.hurt),
    }
}
