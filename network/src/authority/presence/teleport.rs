//! 玩家传送落地核验：只改变请求者本人的已验证位姿，未挂载或越界的落点一律拒绝。

use super::motion::{path_clear_with_height, STAND_HEIGHT};
use super::{motion, way, AuthorityState};
use crate::authority::life_env::VOID_Y;
use crate::authority::Aboard;
use mw_session::PlayerId;
use mw_space::Hold;
use mw_wire::MotionMode;

/// 脚下这么近有主世界的方块就算踩着，格。
const UNDERFOOT: f64 = 0.1;

impl AuthorityState {
    /// 测试用：在场的玩家直接传过去。产品代码走 [`super::arrive`]。
    #[cfg(test)]
    pub(in crate::authority) fn teleport_player<F: Into<f64>>(
        &mut self,
        id: PlayerId,
        _ticket: &[u8; 32],
        feet: [F; 3],
    ) -> bool {
        self.player_feet(id).is_some() && self.land_player(id, feet)
    }

    /// 传送只改变请求者本人的位姿，越界或站不下的落点一律拒绝。调用方要先确认玩家在场：
    /// [`super::arrive`] 已把视距挪到目的地，这时旧位置看不见了，再按它判会把人拒掉。
    pub(super) fn land_player<F: Into<f64>>(&mut self, id: PlayerId, feet: [F; 3]) -> bool {
        // 和客户端收到的一致，之后逐位比较才对得上。
        let feet = mw_wire::wire_feet(feet.map(Into::into));
        // 虚空线以下没有可站的地方，照样过去（和单机一样，到了就掉血）。
        let void = feet[1] < f64::from(VOID_Y);
        if !motion::in_world(feet) || !(void || motion::clear_for(self, id, feet)) {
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
        // 落在大环的重力范围里就直接站到环上，跟着它转。只留在主世界的话，人相对环面
        // 一秒滑上百格，生存身份的限速不认，会被一直拉回来重新滑。
        let aboard = self.ring_under(id, feet);
        let Some(player) = self.presence.0.get_mut(&id) else {
            return false;
        };
        player.pose.feet = feet;
        player.pose.aboard = aboard;
        // 落点是服务端定的，不必等客户端再走一步才作数。
        player.published = true;
        player.budget = player.budget.restart(self.dim.world.now_ms());
        player.rel_vel = [0.0; 3];
        player.mode = MotionMode::Passive;
        player.last_time_ms = self.dim.world.now_ms();
        player.version = player.version.saturating_add(1);
        player.walk.turn_away();
        self.grants.track_position(id, feet);
        self.reconcile_residency();
        self.notify_players_changed();
        true
    }

    /// 主世界的这一点在哪座大环的重力范围里、又站得下身体，给出在环上的位置。
    /// 脚下踩着主世界方块的不算；载具没有自己的重力，要踩上去才算，也不在此列。
    fn ring_under(&self, id: PlayerId, feet: [f64; 3]) -> Option<Aboard> {
        let [x, y, z] = feet;
        if !motion::clear_for(self, id, [x, y - UNDERFOOT, z]) {
            return None;
        }
        self.decks
            .all(self.world.now_ms())
            .find_map(|(space, deck)| {
                let Hold::Field { enter, .. } = deck.hold else {
                    return None;
                };
                let at = deck.placed.grid.unwind(deck.placed.point_in(feet));
                let near = (0.0..enter).contains(&at[1]);
                let fits = || {
                    let mut solid = |p| Some(way::boxes(self, &deck, p));
                    path_clear_with_height(&mut solid, at, at, STAND_HEIGHT)
                };
                (near && fits()).then(|| Aboard {
                    space,
                    feet: at.map(|v| v as f32),
                    yaw: 0.0,
                    pitch: 0.0,
                })
            })
    }
}
