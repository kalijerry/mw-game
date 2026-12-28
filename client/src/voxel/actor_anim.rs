//! 生物的动作：按画面上实际挪了多远算迈步，站住了收腿、呼吸、转头看人。
//!
//! 只管画面。输入是每帧的插值实例和过去的秒数，单机、联机走同一条路；
//! 不写台账、不进存档，也不影响点选和判定。

use crate::voxel::actors::ActorRenderInstance;
use crate::voxel::creature::herd::LOD_DISTANCE;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// 每走一格腿摆过的相位，弧度。
const STRIDE: f32 = 5.0;
/// 这么高以内的野生动物按 [`STRIDE`] 倒腾腿；更高的腿长，步子按身高放慢。
const STRIDE_HEIGHT: f32 = 1.2;
/// 步子最多放慢到几成。
const SLOWEST_STRIDE: f32 = 0.4;
/// 走满步幅的速度，格每秒。
const FULL_STRIDE_SPEED: f32 = 1.5;
/// 腿的最大摆角，弧度。
const LEG_SWING: f32 = 0.65;
/// 一帧挪得比这还远就是瞬移，不迈步。
const JUMP: f32 = 1.5;
/// 多近的观察者会让生物扭头看过来，格。
const LOOK_RANGE: f32 = 8.0;
const LOOK_RANGE_SQ: f32 = LOOK_RANGE * LOOK_RANGE;
const LOD_DIST_SQ: f64 = (LOD_DISTANCE as f64) * (LOD_DISTANCE as f64);
/// 头相对身子最多扭多少，弧度。
const HEAD_TURN: f32 = 1.2;
/// 头最多抬低多少，弧度。
const HEAD_TILT: f32 = 0.6;

/// 这只生物每走一格腿摆过的相位。
fn stride_of(a: &ActorRenderInstance) -> f32 {
    if !a.kind_name.starts_with("base:fauna_") {
        return STRIDE;
    }
    STRIDE * (STRIDE_HEIGHT / a.height.max(0.01)).clamp(SLOWEST_STRIDE, 1.0)
}

/// 一只生物这一帧的姿势；默认是直立站好。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActorAnim {
    /// 迈步：腿绕胯的摆角，两条腿一正一负。
    pub leg: f32,
    /// 手臂在本来姿势上的附加摆角，左手取正右手取负。
    pub arm: f32,
    /// 头相对身子的左右扭角。
    pub head_yaw: f32,
    /// 头的俯仰，负值抬头。
    pub head_pitch: f32,
    /// 身子朝向，比台账的朝向转得平滑。
    pub yaw: Option<f32>,
    /// 这只生物自己的钟，秒；摇尾、浮件按它走。
    pub clock: f32,
    /// 出手前的收身、拉弓或蓄力，0..=1，见 [`crate::voxel::actor_attack`]。
    pub coil: f32,
    /// 扑出去或松弦，0..=1。
    pub lunge: f32,
}

#[derive(Clone, Copy)]
struct State {
    pos: [f64; 3],
    yaw: f32,
    speed: f32,
    phase: f32,
    head: [f32; 2],
}

/// 记着每只生物上一帧在哪、步子迈到哪。
#[derive(Default)]
pub struct Animator {
    /// 先后同上一次的 `actors`。
    states: Vec<(u64, State)>,
    /// 复用上一帧的状态缓冲，避免每帧重新分配。
    scratch: Vec<(u64, State)>,
    seconds: f32,
}

/// `to - from` 归到 `[-PI, PI)`。
#[inline]
fn turn(from: f32, to: f32) -> f32 {
    let diff = to - from;
    if (-PI..PI).contains(&diff) {
        return diff;
    }
    (diff + PI).rem_euclid(TAU) - PI
}

/// 离目标靠近一步；`tau` 越小跟得越紧。
fn ease(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt / tau).exp()
}

/// 观察者在近处且不在背后时，头该扭到的角度。
fn look_at(a: &ActorRenderInstance, yaw: f32, viewer: [f64; 3]) -> Option<[f32; 2]> {
    let dx = (viewer[0] - a.pos[0]) as f32;
    let dz = (viewer[2] - a.pos[2]) as f32;
    let flat_sq = dx * dx + dz * dz;
    if flat_sq >= LOOK_RANGE_SQ || flat_sq <= 0.04 {
        return None;
    }
    let dy = (viewer[1] - a.pos[1]) as f32 - a.height * 0.85;
    let flat = flat_sq.sqrt();
    let side = turn(yaw, dx.atan2(dz));
    (side.abs() < HEAD_TURN + 0.4).then(|| {
        [
            side.clamp(-HEAD_TURN, HEAD_TURN),
            (-dy.atan2(flat)).clamp(-HEAD_TILT, HEAD_TILT),
        ]
    })
}

impl Animator {
    /// 过了 `dt` 秒后各实例的姿势，顺序与 `actors` 相同。`viewer` 是本机玩家的眼睛。
    /// 不在 `actors` 里的生物随即忘掉。
    pub fn update(
        &mut self,
        dt: f32,
        actors: &[ActorRenderInstance],
        viewer: Option<[f64; 3]>,
    ) -> Vec<ActorAnim> {
        let mut out = Vec::new();
        self.update_into(dt, actors, viewer, &mut out);
        out
    }

    /// 复用 `out` 缓冲更新动作姿势，避免每帧重新分配 `Vec<ActorAnim>`。
    pub fn update_into(
        &mut self,
        dt: f32,
        actors: &[ActorRenderInstance],
        viewer: Option<[f64; 3]>,
        out: &mut Vec<ActorAnim>,
    ) {
        let dt = dt.clamp(0.0, 0.25);
        self.seconds += dt;
        let eased = [0.12, 0.08, 0.15].map(|tau| ease(dt, tau));
        let was = &self.states;
        let mut places = None;
        let mut recall = |i: usize, id: u64| {
            if let Some((_, same)) = was.get(i).filter(|w| w.0 == id) {
                return Some(*same);
            }
            let places =
                places.get_or_insert_with(|| was.iter().copied().collect::<HashMap<_, _>>());
            places.get(&id).copied()
        };
        let mut next = std::mem::take(&mut self.scratch);
        next.clear();
        next.reserve(actors.len());
        out.clear();
        out.reserve(actors.len());
        let inv_dt = if dt > 0.0 { 1.0 / dt } else { 0.0 };
        for (i, a) in actors.iter().enumerate() {
            let mut s = recall(i, a.id).unwrap_or(State {
                pos: a.pos,
                yaw: a.yaw,
                speed: 0.0,
                phase: 0.0,
                head: [0.0; 2],
            });
            let dx = a.pos[0] - s.pos[0];
            let dz = a.pos[2] - s.pos[2];
            let moved = if (dx == 0.0 && dz == 0.0)
                || dx.abs() > f64::from(JUMP)
                || dz.abs() > f64::from(JUMP)
            {
                0.0
            } else {
                let m = (dx * dx + dz * dz).sqrt() as f32;
                if m > JUMP {
                    0.0
                } else {
                    m
                }
            };
            if dt > 0.0 {
                s.speed += (moved * inv_dt - s.speed) * eased[0];
            }
            if moved > 0.0 {
                let next_phase = s.phase + moved * stride_of(a);
                s.phase = if next_phase < TAU {
                    next_phase
                } else if next_phase < TAU * 2.0 {
                    next_phase - TAU
                } else {
                    next_phase.rem_euclid(TAU)
                };
            }
            s.pos = a.pos;
            s.yaw += turn(s.yaw, a.yaw) * eased[1];
            let own = self.seconds + (a.id % 97) as f32 * 0.71;
            let far = viewer.is_some_and(|v| {
                let (vx, vy, vz) = (a.pos[0] - v[0], a.pos[1] - v[1], a.pos[2] - v[2]);
                vx * vx + vy * vy + vz * vz >= LOD_DIST_SQ
            });
            if far {
                s.head = [0.0; 2];
                next.push((a.id, s));
                out.push(ActorAnim {
                    leg: 0.0,
                    arm: 0.0,
                    head_yaw: 0.0,
                    head_pitch: 0.0,
                    yaw: Some(s.yaw),
                    clock: own,
                    ..ActorAnim::default()
                });
                continue;
            }
            let head = viewer
                .and_then(|v| look_at(a, s.yaw, v))
                .unwrap_or_else(|| [(own * 0.45).sin().powi(3) * 0.7, 0.0]);
            for (now, want) in s.head.iter_mut().zip(head) {
                *now += (want - *now) * eased[2];
            }
            next.push((a.id, s));
            let stride = (s.speed / FULL_STRIDE_SPEED).min(1.0);
            let walk = s.phase.sin() * LEG_SWING * stride;
            let breathe = (own * 1.8).sin() * 0.05 * (1.0 - stride);
            out.push(ActorAnim {
                leg: walk,
                arm: walk * 0.35 + breathe,
                head_yaw: s.head[0],
                head_pitch: s.head[1],
                yaw: Some(s.yaw),
                clock: own,
                ..ActorAnim::default()
            });
        }
        self.scratch = std::mem::replace(&mut self.states, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64) -> ActorRenderInstance {
        ActorRenderInstance {
            id: 1,
            kind_name: "base:mob_wanderer".into(),
            pos: [x, 0.0, 0.0],
            yaw: 0.0,
            tilt: [0.0; 2],
            half_width: 0.35,
            height: 1.8,
        }
    }

    #[test]
    fn legs_swing_while_moving_and_come_together_when_standing() {
        let mut anim = Animator::default();
        let mut widest = 0.0_f32;
        for n in 0..120 {
            let pose = anim.update(1.0 / 60.0, &[at(f64::from(n) * 0.025)], None)[0];
            widest = widest.max(pose.leg.abs());
        }
        assert!(widest > 0.5, "走动时迈步，最大 {widest}");
        let mut last = ActorAnim::default();
        for _ in 0..90 {
            last = anim.update(1.0 / 60.0, &[at(119.0 * 0.025)], None)[0];
        }
        assert!(last.leg.abs() < 0.01, "站住后收腿：{}", last.leg);
    }

    #[test]
    fn tall_wild_animals_step_slower() {
        let mut a = at(0.0);
        assert_eq!(stride_of(&a), STRIDE);
        a.kind_name = "base:fauna_giraffe".into();
        a.height = 4.0;
        assert_eq!(stride_of(&a), STRIDE * SLOWEST_STRIDE);
        a.height = 0.5;
        assert_eq!(stride_of(&a), STRIDE);
    }

    #[test]
    fn the_head_follows_a_nearby_viewer_only() {
        let mut anim = Animator::default();
        let mut pose = ActorAnim::default();
        for _ in 0..90 {
            pose = anim.update(1.0 / 60.0, &[at(0.0)], Some([3.0, 1.5, 3.0]))[0];
        }
        assert!((pose.head_yaw - PI / 4.0).abs() < 0.05);
        for _ in 0..90 {
            pose = anim.update(1.0 / 60.0, &[at(0.0)], Some([40.0, 1.5, 40.0]))[0];
        }
        assert!(pose.head_yaw.abs() < 0.75);
        assert!(anim.update(0.0, &[], None).is_empty());
    }
}
