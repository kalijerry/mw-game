//! 单步路径核对：在已采纳位置与运动模式下校验目标姿态、速度预算与碰撞。
use super::super::motion::{body_height, clear_with_height, in_world, posture};
use super::super::{aboard, chunk, frame_drift, lift, physics, stuck, Entry, PlayerPose};
use super::{Accepted, AuthorityState, RejectReason};
use mw_session::PlayerId;
use mw_wire::{MotionMode, MotionState};

impl AuthorityState {
    /// 从已采纳的位置和运动模式出发，按本步到达时刻及权威身份核对目标与运动声明。
    pub(in crate::authority::presence) fn judge(
        &self,
        id: PlayerId,
        ticket: &[u8; 32],
        (p, mode): (&Entry, MotionMode),
        proposed: PlayerPose,
        (ms, creative): (u64, bool),
        claimed: Option<&MotionState>,
    ) -> std::result::Result<Accepted, RejectReason> {
        if !in_world(proposed.feet) {
            return Err(RejectReason::Other);
        }
        if p.pose.aboard.is_some() || proposed.aboard.is_some() {
            return self.judge_aboard(ticket, (p, mode), proposed, (ms, creative), claimed);
        }
        let (from, to) = (p.pose.feet, proposed.feet);
        // 换姿态的这一段按两头里矮的核对，落点另按新姿态查：起身不能起在放不下的地方。
        let tall = body_height(&proposed);
        let height = body_height(&p.pose).min(tall);
        let dt = ms.saturating_sub(p.last_time_ms) as f32 * 0.001;
        let way = std::array::from_fn(|i| (to[i] - from[i]) as f32);
        let sample = physics::sample_frame(self, None, ms);
        let passive = frame_drift::overworld_passive(p, &sample, from, mode, dt);
        let spectator = self.spectator(id);
        let (horiz_cap, creative) = self.run_limits(id, creative || spectator);
        let horiz_cap = self.glide_horiz_cap(id, ticket, from, horiz_cap, ms, &proposed);
        let try_lift = || {
            // 升降台穿层：不沿途查碰撞，只核对两端与落点。
            let hop = lift::lift_hop(self, from, to, proposed.lift)
                && clear_with_height(self, ticket, to, to, tall);
            hop.then(|| Accepted {
                pose: proposed,
                budget: p.budget.restart(ms),
                rel_vel: [0.0; 3],
                mode: MotionMode::Active,
            })
        };
        if physics::verify_declared_motion(claimed, false, false, creative).is_err() {
            return try_lift().ok_or(RejectReason::Speed);
        }
        let Some(budget) =
            physics::consume_with_passive_capped(&p.budget, ms, way, passive, creative, horiz_cap)
        else {
            return try_lift().ok_or(RejectReason::Speed);
        };
        if spectator {
            let auth_ok = self.grants.authorize(ticket, chunk(from)).is_some()
                && self.grants.authorize(ticket, chunk(to)).is_some();
            if !auth_ok {
                return Err(RejectReason::Collision);
            }
        } else if !(clear_with_height(self, ticket, from, to, height)
            || stuck::gets_out(self, ticket, from, to, height)
            // 被埋住的人原地不动什么也没要，不算撞墙。
            || (from == to && tall <= height))
            || (tall > height && !clear_with_height(self, ticket, to, to, tall))
            || !aboard::beside(self, ticket, from, to, ms, posture(&proposed))
        {
            return try_lift().ok_or(RejectReason::Collision);
        }
        let (mode, rel_vel) = physics::infer_motion(false, false, way, passive, dt);
        Ok(Accepted {
            pose: proposed,
            budget: budget.shrink_carry(way, dt, horiz_cap),
            rel_vel,
            mode,
        })
    }
}
