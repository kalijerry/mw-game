//! 敌怪每步的位移由谁接管：水里的沉到水面下浮着（水把冲量吃掉，划水交给闲逛规则），其余照击退物理。

use mw_behavior::float;
use mw_combat::{knockback_steps, KNOCKBACK_STEP_MS};
use mw_runtime::ActorPose;

use super::ai::AiOutput;
use super::data::MOB_DRAFT_MM;
use super::driver::CombatHost;
use super::ground::Ground;
use super::knockback::KnockbackTrack;

impl CombatHost {
    /// 按固定步长让水里的敌怪浮沉，返回新位姿。
    pub(super) fn float_one(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: ActorPose,
        g: &dyn Ground,
    ) -> ActorPose {
        let mut track = self.kb.knocked.get(&id).copied().unwrap_or(KnockbackTrack {
            at_ms: now_ms.saturating_sub(KNOCKBACK_STEP_MS),
            stun_until_ms: 0,
        });
        let mut cur = ActorPose {
            vel_mm_s: [0; 3],
            ..pose
        };
        for at in knockback_steps(track.at_ms, now_ms) {
            let cells = |p| g.cell(p);
            (cur.pos_mm, _) = float(&cells, cur.pos_mm, 0, KNOCKBACK_STEP_MS, MOB_DRAFT_MM);
            track.at_ms = at;
        }
        // 硬直随水一起作废：冲量已经没了。
        track.stun_until_ms = 0;
        self.kb.knocked.insert(id, track);
        cur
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
