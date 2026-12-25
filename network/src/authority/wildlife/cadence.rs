//! 远处野生生物降频推进：按游戏时间对齐的唤醒时刻补足 `dt_ms`，保证结果与外部更新频率无关。

use super::{ActorOp, ActorsRead, Wildlife};
use mw_coord::{gap_sq, Coord};
use mw_runtime::ActorPose;
use mw_world::sim_range::SimRange;
use mw_world::ChunkPos;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

/// 玩家水平距离不大于这么多毫米时按基础步长推进。
pub(in crate::authority) const NEAR_PLAYER_MM: i64 = 48_000;
const NEAR_PLAYER_SQ: i64 = NEAR_PLAYER_MM * NEAR_PLAYER_MM;
/// 近处生物（与悬空生物）的基础推进间隔，毫秒。
pub(in crate::authority) const BASE_STEP_MS: u64 = 50;
/// 远处生物每隔多少个基础步长唤醒一次。
pub(in crate::authority) const FAR_STRIDE: u64 = 4;
/// 远处生物的推进间隔，毫秒。
pub(in crate::authority) const FAR_STEP_MS: u64 = BASE_STEP_MS * FAR_STRIDE;

struct IdHasher(u64);

impl Hasher for IdHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, _: &[u8]) {
        unreachable!("u64 only")
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0 = i.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

#[derive(Default)]
struct BuildIdHasher;

impl BuildHasher for BuildIdHasher {
    type Hasher = IdHasher;

    fn build_hasher(&self) -> IdHasher {
        IdHasher(0)
    }
}

/// 记录各活跃生物上次结算的游戏时刻（毫秒），销毁或卸载时清理。
#[derive(Default)]
pub(super) struct Cadence {
    last_stepped: HashMap<u64, u64, BuildIdHasher>,
}

impl Cadence {
    pub(super) fn record(&mut self, id: u64, ms: u64) {
        self.last_stepped.insert(id, ms);
    }

    pub(super) fn remove(&mut self, id: u64) {
        self.last_stepped.remove(&id);
    }

    pub(super) fn last_ms(&self, id: u64, default_ms: u64) -> u64 {
        self.last_stepped.get(&id).copied().unwrap_or(default_ms)
    }

    pub(super) fn freeze(&mut self, id: u64, to_ms: u64) {
        self.last_stepped.insert(id, to_ms);
    }
}

/// 是否位于任意在线玩家的近距全频半径内（仅比较水平面距离，64 位坐标）。
pub(super) fn is_near(pos_mm: [Coord; 3], people: &[[Coord; 3]]) -> bool {
    people
        .iter()
        .any(|p| gap_sq(pos_mm[0], p[0]).saturating_add(gap_sq(pos_mm[2], p[2])) <= NEAR_PLAYER_SQ)
}

/// 远处生物是否在 `now_ms` 命中自身错开的相位槽。
#[inline]
pub(super) fn wakes_far_at(id: u64, now_ms: u64) -> bool {
    (id % FAR_STRIDE) * BASE_STEP_MS == now_ms % FAR_STEP_MS
}

/// 计算 `after_ms` 之后的下一个规范唤醒时刻（严格大于 `after_ms`）。
#[inline]
pub(super) fn next_wake_ms(after_ms: u64, id: u64, near: bool) -> u64 {
    if near {
        (after_ms / BASE_STEP_MS)
            .saturating_add(1)
            .saturating_mul(BASE_STEP_MS)
    } else {
        let phase = (id % FAR_STRIDE) * BASE_STEP_MS;
        let rem = after_ms % FAR_STEP_MS;
        let wait = if rem < phase {
            phase - rem
        } else {
            FAR_STEP_MS - rem + phase
        };
        after_ms.saturating_add(wait)
    }
}

impl Wildlife {
    /// 按规范唤醒时刻推进被接管的生物，并将全部位姿变更合并为一次发布。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::authority) fn drive_cadenced(
        &mut self,
        from_ms: u64,
        to_ms: u64,
        people: &[[Coord; 3]],
        sim: Option<&SimRange>,
        is_managed: impl Fn(&str) -> bool,
        mut step: impl FnMut(u64, &str, u64, u64, [Coord; 3], i32, i32) -> ([Coord; 3], i32, i32),
    ) {
        if to_ms < from_ms {
            return;
        }
        let fast_tick = to_ms > from_ms
            && to_ms - from_ms == BASE_STEP_MS
            && to_ms.is_multiple_of(BASE_STEP_MS);
        let names = self.actors.names();
        let mut updates = Vec::new();
        let mut frozen = Vec::new();
        for r in self.actors.book().active() {
            if self.ridden(r.id) || self.carried(r.id) {
                continue;
            }
            let Some(kind) = names.name(r.kind) else {
                continue;
            };
            if !is_managed(kind) {
                continue;
            }
            let c = r.pose.chunk();
            if sim.is_some_and(|range| !range.contains(ChunkPos::new(c.x, c.y, c.z))) {
                frozen.push(r.id);
                continue;
            }
            if fast_tick
                && r.pose.vel_mm_s[1] == 0
                && r.next_turn_ms == u64::MAX
                && !is_near(r.pose.pos_mm, people)
                && !wakes_far_at(r.id, to_ms)
            {
                continue;
            }
            let mut last_ms = self.cadence.last_ms(r.id, from_ms);
            let mut pose = r.pose;
            loop {
                let near = pose.vel_mm_s[1] != 0 || is_near(pose.pos_mm, people);
                let next_t = next_wake_ms(last_ms, r.id, near);
                if next_t > to_ms {
                    break;
                }
                let dt_ms = next_t - last_ms;
                let (pos_mm, yaw_mdeg, vy) = step(
                    r.id,
                    kind,
                    next_t,
                    dt_ms,
                    pose.pos_mm,
                    pose.yaw_mdeg,
                    pose.vel_mm_s[1],
                );
                pose = ActorPose {
                    pos_mm,
                    vel_mm_s: [0, vy, 0],
                    yaw_mdeg,
                };
                last_ms = next_t;
            }
            updates.push((r.id, last_ms, r.next_turn_ms, r.pose, pose));
        }
        for id in frozen {
            self.cadence.freeze(id, to_ms);
        }
        let mut ops = Vec::with_capacity(updates.len());
        for (id, last_ms, next_turn_ms, was, pose) in updates {
            self.cadence.record(id, last_ms);
            if next_turn_ms != u64::MAX {
                ops.push(ActorOp::SetNextTurn {
                    id,
                    next_turn_ms: u64::MAX,
                });
            }
            if was != pose {
                ops.push(ActorOp::SetPose { id, pose });
            }
        }
        if !ops.is_empty() {
            self.run_actor_ops(ops);
        }
    }
}
