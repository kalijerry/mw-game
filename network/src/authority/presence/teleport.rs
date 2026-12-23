//! 玩家传送落地核验：只改变请求者本人的已验证位姿，未挂载或越界的落点一律拒绝。

use super::{clear, motion, AuthorityState};
use crate::authority::life_env::VOID_Y;
use mw_session::PlayerId;
use mw_wire::MotionMode;

impl AuthorityState {
    /// 测试用：在场的玩家直接传过去。产品代码走 [`super::arrive`]。
    #[cfg(test)]
    pub(in crate::authority) fn teleport_player<F: Into<f64>>(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        feet: [F; 3],
    ) -> bool {
        self.player_feet(id).is_some() && self.land_player(id, ticket, feet)
    }

    /// 传送只改变请求者本人的位姿，越界或站不下的落点一律拒绝。调用方要先确认玩家在场：
    /// [`super::arrive`] 已把视距挪到目的地，这时旧位置看不见了，再按它判会把人拒掉。
    pub(super) fn land_player<F: Into<f64>>(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        feet: [F; 3],
    ) -> bool {
        // 和客户端收到的一致，之后逐位比较才对得上。
        let feet = mw_wire::wire_feet(feet.map(Into::into));
        // 虚空线以下没有可站的地方，照样过去（和单机一样，到了就掉血）。
        let void = feet[1] < f64::from(VOID_Y);
        if !motion::in_world(feet) || !(void || clear(self, ticket, feet, feet)) {
            return false;
        }
        self.place_player(id, feet)
    }

    /// 落点已由调用方核对过时直接改位姿；没有在线位姿返回 `false`。
    pub(in crate::authority) fn place_player<F: Into<f64>>(
        &mut self,
        id: PlayerId,
        feet: [F; 3],
    ) -> bool {
        let feet = mw_wire::wire_feet(feet.map(Into::into));
        let Some(player) = self.presence.0.get_mut(&id) else {
            return false;
        };
        player.pose.feet = feet;
        player.pose.aboard = None;
        // 落点是服务端定的，不必等客户端再走一步才作数。
        player.published = true;
        player.budget = player.budget.restart(self.world.now_ms());
        player.rel_vel = [0.0; 3];
        player.mode = MotionMode::Passive;
        player.last_time_ms = self.world.now_ms();
        player.version = player.version.saturating_add(1);
        player.walk.turn_away();
        self.grants.track_position(id, feet);
        self.reconcile_residency();
        self.notify_players_changed();
        true
    }
}
