//! 掉落物物理感表现动画状态机（纯 `mw-scene` 计算，零 GPU/窗口依赖）。
//!
//! 按渲染帧真实 `dt` 驱动六类状态：空中 3D 四元数翻滚、落地阻尼弹性挤压回弹、
//! 平滑扶正与悬浮自转、水中摇曳、拾取幽灵弧线飞入/原地缩淡、合并微弹，
//! 并同步产出 [`DropFxCue`] 与随离地高度衰减的接触阴影参数。

mod math;

use super::{drop_flags, DropFxCue, DropPose, DropVisualEvent, DropVisualInput};
use glam::{Quat, Vec3};
pub use math::PICKUP_DURATION_S;
use math::{
    build_drop_pose, clean_f32, ghost_pose, init_or_advance_clock, primary_tile, seed_for,
    update_rot_and_lift, update_timers, RIGHTING_S, TIME_EPS, TRACK_TTL_S,
};
use std::collections::BTreeMap;

/// 单帧掉落物动画输出：全部可见姿态（含拾取幽灵）与本帧粒子触发提示。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropAnimOutput {
    /// 本帧应绘制的掉落物姿态列表。
    pub poses: Vec<DropPose>,
    /// 本帧需要触发的纯表现粒子提示。
    pub cues: Vec<DropFxCue>,
}

/// 掉落物物理感表现动画状态机（全程 `f64` 世界坐标，无墙钟、线程或字符串分配）。
#[derive(Clone, Debug, Default)]
pub struct DropAnimator {
    tracks: BTreeMap<u64, Track>,
    ghosts: Vec<Ghost>,
    clock: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Track {
    initialized: bool,
    seed: u64,
    phase_time: f64,
    prev_input_age: f32,
    rot: Quat,
    righting_from: Quat,
    righting_age: f64,
    squash_amp: f32,
    squash_age: f64,
    merge_active: bool,
    merge_age: f64,
    merge_cue_suppressed: bool,
    was_on_ground: bool,
    was_in_fluid: bool,
    was_bounced: bool,
    was_merged: bool,
    last_vel_y: f32,
    last_lift: f32,
    ground_y: f64,
    has_ground: bool,
    last_seen: f64,
}

#[derive(Clone, Copy, Debug)]
struct Ghost {
    collector_id: u64,
    is_local: bool,
    start_pos: [f64; 3],
    start_lift: f32,
    start_rot: Quat,
    elapsed: f64,
    pose: DropPose,
}

impl DropAnimator {
    /// 创建一个空的掉落物动画状态机。
    pub fn new() -> Self {
        Self::default()
    }

    /// 清空全部跟踪态与拾取幽灵（用于切换世界或维度）。
    pub fn clear(&mut self) {
        self.tracks.clear();
        self.ghosts.clear();
        self.clock = 0.0;
    }

    /// 推进一帧动画并返回本帧姿态与粒子提示。
    ///
    /// `target_lookup(collector_id, is_local_collector)` 返回目标玩家胸口世界坐标；
    /// 返回 `None` 时（吸物箱或视野外他人），幽灵原地快速缩淡。
    pub fn step(
        &mut self,
        inputs: &[DropVisualInput],
        events: &[DropVisualEvent],
        dt: f32,
        target_lookup: impl Fn(u64, bool) -> Option<[f64; 3]>,
    ) -> DropAnimOutput {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let dt64 = f64::from(dt);
        self.clock += dt64;
        let mut out = DropAnimOutput {
            poses: Vec::with_capacity(inputs.len() + self.ghosts.len()),
            cues: Vec::new(),
        };
        let mut skip = Vec::new();
        if !events.is_empty() {
            self.apply_events(events, &mut out.cues, &mut skip);
        }
        for input in inputs {
            if !skip.is_empty() && skip.contains(&input.id) {
                continue;
            }
            out.poses
                .push(self.step_input(input, dt, dt64, &mut out.cues));
        }
        self.ghosts.retain_mut(|g| {
            g.elapsed += dt64;
            if g.elapsed + TIME_EPS >= PICKUP_DURATION_S {
                return false;
            }
            let target = target_lookup(g.collector_id, g.is_local);
            out.poses.push(ghost_pose(
                g.pose,
                g.start_pos,
                g.start_lift,
                g.start_rot,
                g.elapsed,
                target,
            ));
            true
        });
        let clock = self.clock;
        self.tracks
            .retain(|_, s| clock - s.last_seen <= TRACK_TTL_S);
        out
    }

    #[cfg(test)]
    pub(crate) fn counts(&self) -> (usize, usize) {
        (self.tracks.len(), self.ghosts.len())
    }

    fn apply_events(
        &mut self,
        events: &[DropVisualEvent],
        cues: &mut Vec<DropFxCue>,
        skip: &mut Vec<u64>,
    ) {
        for ev in events {
            match *ev {
                DropVisualEvent::Collected {
                    id,
                    collector_id,
                    is_local_collector,
                    from_pos,
                    shape,
                    copies,
                    item_id,
                    block_light,
                    sky_light,
                } => {
                    skip.push(id);
                    let prev = self.tracks.remove(&id);
                    let (start_lift, start_rot, ground_y, seed) =
                        prev.map_or((0.0, Quat::IDENTITY, from_pos[1], seed_for(id)), |s| {
                            (
                                s.last_lift,
                                s.rot,
                                if s.has_ground {
                                    s.ground_y
                                } else {
                                    from_pos[1]
                                },
                                s.seed,
                            )
                        });
                    cues.push(DropFxCue::PickupSparkle {
                        pos: [
                            from_pos[0],
                            from_pos[1] + f64::from(start_lift),
                            from_pos[2],
                        ],
                        tile: primary_tile(shape),
                    });
                    let pose = DropPose {
                        id,
                        pos: from_pos,
                        lift: start_lift,
                        rot: start_rot,
                        scale: [1.0; 3],
                        ground_y,
                        shadow_alpha: 0.0,
                        shape,
                        copies: copies.clamp(1, 5),
                        item_id,
                        block_light,
                        sky_light,
                        seed,
                    };
                    self.ghosts.push(Ghost {
                        collector_id,
                        is_local: is_local_collector,
                        start_pos: from_pos,
                        start_lift,
                        start_rot,
                        elapsed: 0.0,
                        pose,
                    });
                }
                DropVisualEvent::Merged {
                    survivor_id,
                    absorbed_id,
                    pos,
                } => {
                    skip.push(absorbed_id);
                    self.tracks.remove(&absorbed_id);
                    cues.push(DropFxCue::MergePop { pos });
                    let clock = self.clock;
                    let s = self
                        .tracks
                        .entry(survivor_id)
                        .or_insert_with(|| stub(survivor_id, clock));
                    s.last_seen = clock;
                    s.merge_active = true;
                    s.merge_age = 0.0;
                    s.merge_cue_suppressed = true;
                }
            }
        }
    }

    fn step_input(
        &mut self,
        input: &DropVisualInput,
        dt: f32,
        dt64: f64,
        cues: &mut Vec<DropFxCue>,
    ) -> DropPose {
        let on_ground = input.flags & drop_flags::ON_GROUND != 0;
        let in_fluid = input.flags & drop_flags::IN_FLUID != 0;
        let bounced = input.flags & drop_flags::BOUNCED != 0;
        let merged = input.flags & drop_flags::MERGED != 0;
        let vel = Vec3::from(input.vel.map(clean_f32));
        let input_age = clean_f32(input.age).max(0.0);
        let clock = self.clock;
        let s = self
            .tracks
            .entry(input.id)
            .or_insert_with(|| stub(input.id, clock));
        s.last_seen = clock;
        let first = !s.initialized;
        init_or_advance_clock(s, first, on_ground, in_fluid, input_age, vel.y, dt64);
        update_timers(s, input, first, dt64, cues);
        update_rot_and_lift(s, vel, on_ground, in_fluid, first, dt, dt64);
        (
            s.was_on_ground,
            s.was_in_fluid,
            s.was_bounced,
            s.was_merged,
            s.last_vel_y,
        ) = (on_ground, in_fluid, bounced, merged, vel.y);
        build_drop_pose(input, s)
    }
}

fn stub(id: u64, clock: f64) -> Track {
    Track {
        seed: seed_for(id),
        righting_age: RIGHTING_S,
        last_seen: clock,
        ..Track::default()
    }
}
