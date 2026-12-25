//! 合批生物实例的姿势填充与近处反光面筛选，从 `herd.rs` 拆分以控制文件规模。

use super::{CreatureInstance, PoseInput, CREATURE_BYTES};
use crate::voxel::actor_tip::Tip;
use crate::voxel::creature::pose::{joints, simple_joints};
use crate::voxel::creature::Species;
use crate::voxel::vertex::flags;
use glam::{DVec3, Quat, Vec3};
use std::f32::consts::{PI, TAU};

#[inline]
pub(super) fn species_slot(species: Species) -> usize {
    match species {
        Species::Wild(i) => Species::ALL.len() + usize::from(i),
        other => other.index().unwrap_or(0),
    }
}

#[inline]
pub(super) fn to_bytes(one: &CreatureInstance, origin: [i64; 2]) -> [u8; CREATURE_BYTES] {
    let mut out = [0; CREATURE_BYTES];
    let mut put = |idx: usize, v: f32| out[idx * 4..idx * 4 + 4].copy_from_slice(&v.to_le_bytes());
    put(0, (one.feet[0] - origin[0] as f64) as f32);
    put(1, one.feet[1] as f32);
    put(2, (one.feet[2] - origin[1] as f64) as f32);
    put(3, one.scale);
    for (i, &v) in one.turn.iter().enumerate() {
        put(4 + i, v);
    }
    for (i, &v) in one.joints.iter().enumerate() {
        put(8 + i, v);
    }
    put(18, one.yaw);
    let [block, sky] = one.light;
    out[CREATURE_BYTES - 4..].copy_from_slice(&[block, sky, one.hurt, 0]);
    out
}

/// 一份活大约多少只，少于这么多不值得开线程。
const SHARE: usize = 1000;
/// 最多分几份，给区块和模拟的线程留地方。
const MAX_SHARES: usize = 4;

/// 一段连续实例的填法：区间与是否使用简化关节量。
pub(super) struct RunWork {
    pub(super) first: usize,
    pub(super) count: usize,
    pub(super) simple: bool,
}

/// 同一个方向的 `[-PI, PI)` 以内的角度。
#[inline]
fn within_turn(angle: f32) -> f32 {
    let diff = angle + PI;
    if (0.0..TAU).contains(&diff) {
        return diff - PI;
    }
    diff.rem_euclid(TAU) - PI
}

/// 离镜头不远的一只。
pub(super) struct Near {
    pub(super) index: usize,
    /// 脚底到镜头，格。
    pub(super) away: f32,
    /// 身上离脚底最远的一点，格。
    pub(super) reach: f32,
    pub(super) faces: usize,
}

impl Near {
    pub(super) fn closest(&self) -> f32 {
        self.away - self.reach
    }

    fn farthest(&self) -> f32 {
        self.away + self.reach
    }
}

/// 最近的 `faces` 个面只可能长在哪几只身上。整只都近的凑够这么多面以后，
/// 比它们全都远的就不用看了，所以挑面的结果和把每一只都交过去一样。
pub(super) fn nearest(mut near: Vec<Near>, faces: usize) -> Vec<usize> {
    near.sort_by(|a, b| a.farthest().total_cmp(&b.farthest()));
    let mut sum = 0;
    let enough = near.iter().find(|n| {
        sum += n.faces;
        sum >= faces
    });
    let edge = enough.map_or(f32::INFINITY, Near::farthest);
    near.retain(|n| n.closest() <= edge);
    near.into_iter().map(|n| n.index).collect()
}

/// 按 `order` 的先后算出每只的姿势。多的时候分给几个线程，结果和分几份无关。
pub(super) fn fill(
    inputs: &[PoseInput<'_>],
    order: &[u32],
    runs: &[RunWork],
    out: &mut Vec<CreatureInstance>,
) {
    out.resize(order.len(), CreatureInstance::default());
    if order.len() < SHARE {
        for run in runs {
            let range = run.first..run.first + run.count;
            fill_slice(inputs, &order[range.clone()], &mut out[range], run.simple);
        }
        return;
    }
    let shares = order.len().div_ceil(SHARE).clamp(1, MAX_SHARES);
    let each = order.len().div_ceil(shares).max(1);
    let worker = |(base, (ids, slots)): (usize, (&[u32], &mut [CreatureInstance]))| {
        let end = base + ids.len();
        for run in runs {
            let lo = base.max(run.first);
            let hi = end.min(run.first + run.count);
            if lo < hi {
                fill_slice(
                    inputs,
                    &ids[lo - base..hi - base],
                    &mut slots[lo - base..hi - base],
                    run.simple,
                );
            }
        }
    };
    let mut work = order
        .chunks(each)
        .zip(out.chunks_mut(each))
        .enumerate()
        .map(|(k, pair)| (k * each, pair));
    let first = work.next();
    std::thread::scope(|scope| {
        work.for_each(|share| {
            scope.spawn(move || worker(share));
        });
        if let Some(first) = first {
            worker(first);
        }
    });
}

fn fill_slice(inputs: &[PoseInput<'_>], order: &[u32], out: &mut [CreatureInstance], simple: bool) {
    for (&i, slot) in order.iter().zip(out) {
        *slot = instance(&inputs[i as usize], simple);
    }
}

fn instance(input: &PoseInput<'_>, simple: bool) -> CreatureInstance {
    let a = input.actor;
    let skin = input.skin;
    let yaw = input.anim.yaw.unwrap_or(a.yaw);
    let facing = within_turn(yaw + PI);
    let mut feet = DVec3::from(a.pos);
    let mut turn = Quat::from_rotation_y(facing);
    if input.tip != Tip::default() {
        turn = input.tip.turn(yaw) * turn;
    }
    let ground = (a.tilt != [0.; 2]).then(|| Tip::standing(a.tilt).turn(a.yaw));
    if input.tip.sink != 0.0 {
        let sink = Vec3::Y * -input.tip.sink;
        feet += ground.map_or(sink, |g| g * sink).as_dvec3();
    }
    if let Some(ground) = ground {
        turn = ground * turn;
    }
    let pose_joints = if simple {
        simple_joints(skin.lie_drop(), input.down)
    } else {
        joints(
            skin.species,
            skin.lie_drop(),
            &skin.paced(&input.anim),
            input.down,
        )
    };
    CreatureInstance {
        id: a.id,
        feet: feet.to_array(),
        scale: input.tip.scale(),
        turn: turn.to_array(),
        yaw: facing,
        joints: pose_joints,
        light: [input.block_light, input.sky_light],
        hurt: flags::hurt_step(input.hurt),
    }
}
