//! 上下附着空间的权威核对。高速大环的角度有时差时，原地起飞后校正到服务端的位置。
use super::{
    aboard, Accepted, AuthorityState, Entry, MotionMode, MotionState, PlayerPose, RejectReason,
};
use crate::authority::presence::{budget::SWITCH_SLACK, motion, physics::MAX_FUTURE_MS};

impl AuthorityState {
    pub(super) fn judge_aboard(
        &self,
        ticket: &[u8; 32],
        (p, mode): (&Entry, MotionMode),
        proposed: PlayerPose,
        (ms, creative): (u64, bool),
        claimed: Option<&MotionState>,
    ) -> Result<Accepted, RejectReason> {
        let from = (&p.pose, &p.budget, p.rel_vel, mode, p.last_time_ms);
        let check = |pose| aboard::step(self, ticket, from, pose, (ms, creative), claimed);
        let (pose, budget, rel_vel, mode) = check(proposed)
            .or_else(|| {
                if !creative || proposed.aboard.is_some() {
                    return None;
                }
                let exit = self.ring_exit(ticket, p, proposed, ms)?;
                check(exit)
            })
            .ok_or(RejectReason::Collision)?;
        Ok(Accepted {
            pose,
            budget,
            rel_vel,
            mode,
        })
    }

    /// 只认时差窗口内同一环面位置的起飞请求。两帧间的弦可能穿过甲板，
    /// 不采纳这段位移，改以当前权威眼位离环，再完整核对权限、预算、落点和碰撞。
    fn ring_exit(
        &self,
        ticket: &[u8; 32],
        p: &Entry,
        proposed: PlayerPose,
        ms: u64,
    ) -> Option<PlayerPose> {
        let a = p.pose.aboard?;
        self.grants
            .authorize(ticket, motion::chunk(proposed.feet))?;
        let deck = self.decks.at(a.space, ms)?;
        let mw_space::Grid::Ring(_) = deck.placed.grid else {
            return None;
        };
        let mut local = a.feet.map(f64::from);
        local[1] += motion::eye_height(&p.pose);
        let eye = deck.placed.point_out(local);
        let height = motion::eye_height(&proposed);
        let [x, y, z] = proposed.feet;
        let target = [x, y + height, z];
        let way = std::array::from_fn(|i| (target[i] - eye[i]) as f32);
        p.budget.switch(ms, way, true)?;

        // 环绕局部 z 轴转。用两眼位在环平面上的夹角估算相差的毫秒，
        // 再按真实驱动重采样，排除偏离环面、静止环和超出时钟容差的请求。
        let pose = deck.placed.pose;
        let [x, y, _] = pose.point_in(eye);
        let [u, v, _] = pose.point_in(target);
        let spin = pose.way_in(pose.spin)[2];
        let dt = (x * v - y * u).atan2(x * u + y * v) * 1_000.0 / spin;
        if !dt.is_finite() || dt.abs() > MAX_FUTURE_MS as f64 {
            return None;
        }
        let sampled = self
            .decks
            .at(a.space, ms.checked_add_signed(dt.round() as i64)?)?;
        let expected = sampled.placed.point_out(local);
        let err = (0..3)
            .map(|i| (expected[i] - target[i]).powi(2))
            .sum::<f64>();
        if err > f64::from(SWITCH_SLACK).powi(2) {
            return None;
        }
        let [x, y, z] = eye;
        let feet = [x, y - height, z];
        motion::in_world(feet).then_some(PlayerPose { feet, ..proposed })
    }
}
