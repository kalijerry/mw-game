//! 敌怪每步的位移由谁接管：水里的沉到水面下浮着（击退被水拖慢，划水交给闲逛规则），其余照击退物理。

use mw_behavior::float;
use mw_combat::{knockback_steps, step_knockback_body, KNOCKBACK_STEP_MS};
use mw_runtime::ActorPose;

use super::ai::AiOutput;
use super::data::{MOB_DRAFT_MM, MOB_SPEC};
use super::driver::CombatHost;
use super::ground::Ground;
use super::knockback::KnockbackTrack;

/// 水里每个击退步长保留的水平速度，百分比。
const WATER_KEEP_PERCENT: i32 = 70;
/// 慢于这个速度（毫米每秒）就算停住。
const STILL_MM_S: i32 = 200;

impl CombatHost {
    /// 按固定步长让水里的敌怪浮沉，并带着被水拖慢的击退滑一段。返回新位姿和是否仍需暂停 AI 移动。
    pub(super) fn float_one(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: ActorPose,
        g: &dyn Ground,
    ) -> (ActorPose, bool) {
        let mut track = self.kb.knocked.get(&id).copied().unwrap_or(KnockbackTrack {
            at_ms: now_ms.saturating_sub(KNOCKBACK_STEP_MS),
            stun_until_ms: 0,
        });
        // 水里只留水平方向的冲量，不会被打得蹿出水面。
        let mut cur = ActorPose {
            vel_mm_s: [pose.vel_mm_s[0], 0, pose.vel_mm_s[2]],
            ..pose
        };
        for at in knockback_steps(track.at_ms, now_ms) {
            cur = drift(cur, g);
            let cells = |p| g.cell(p);
            (cur.pos_mm, _) = float(&cells, cur.pos_mm, 0, KNOCKBACK_STEP_MS, MOB_DRAFT_MM);
            track.at_ms = at;
        }
        self.kb.knocked.insert(id, track);
        let hold = now_ms < track.stun_until_ms || cur.vel_mm_s != [0; 3];
        (cur, hold)
    }

    /// 在 `step_ai` 中推进击退；返回 `Some(最新位姿)` 表示本步由击退接管，跳过 AI 主动移动。
    pub(super) fn step_knockback_in_ai(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: ActorPose,
        g: &dyn Ground,
        out: &mut AiOutput,
    ) -> Option<ActorPose> {
        let (next, hold) = self.step_knockback_one(now_ms, id, pose, g)?;
        if next != pose {
            out.poses.push((id, next));
        }
        if hold {
            out.frozen.push(id);
            return Some(next);
        }
        None
    }
}

/// 水里滑一步：只算水平位移和撞墙，速度按水阻衰减，慢到一定程度就停。
fn drift(pose: ActorPose, g: &dyn Ground) -> ActorPose {
    if pose.vel_mm_s == [0; 3] {
        return pose;
    }
    let tops = |c| {
        g.cell(c)
            .map(|cell| if cell.liquid { 0 } else { cell.blocks_mm() })
    };
    let (at, vel, _) = step_knockback_body(
        pose.pos_mm,
        pose.vel_mm_s,
        MOB_SPEC.half_width_mm,
        MOB_SPEC.height_mm,
        KNOCKBACK_STEP_MS,
        tops,
    );
    let mut slowed = [vel[0], 0, vel[2]].map(|v| v * WATER_KEEP_PERCENT / 100);
    if slowed.iter().all(|v| v.abs() < STILL_MM_S) {
        slowed = [0; 3];
    }
    ActorPose {
        // 竖直方向归浮沉管。
        pos_mm: [at[0], pose.pos_mm[1], at[2]],
        vel_mm_s: slowed,
        ..pose
    }
}
