//! 服务端玩家战斗护盾接线：复用 `mw_mod_combat::host` 规则与 `combat_state` v4 存档，不依赖 `factory`。

use crate::authority::state::AuthorityState;
use mw_coord::Coord;
use mw_session::PlayerId;

/// 由玩家偏航角计算水平朝向向量（整数千分比，与 `client/play` 的 `(yaw.sin(), -yaw.cos())` 一致）。
fn facing_of(yaw: f32) -> (i32, i32) {
    let (s, c) = yaw.sin_cos();
    ((s * 1_000.0).round() as i32, (-c * 1_000.0).round() as i32)
}

/// 相对玩家的攻击来源水平方向向量 `(attacker - player)`，夹紧到 `i32` 范围内避免远距溢出。
fn dir_from_mm(player_feet: [f64; 3], from_mm: [Coord; 3]) -> (i32, i32) {
    let px = (player_feet[0] * 1_000.0).round() as i64;
    let pz = (player_feet[2] * 1_000.0).round() as i64;
    let dx = from_mm[0].saturating_sub(px);
    let dz = from_mm[2].saturating_sub(pz);
    (
        dx.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        dz.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
    )
}

impl AuthorityState {
    /// 为玩家装备或重置权威战斗护盾（随 `combat_state` v4 持久化）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn combat_shield_set(
        &mut self,
        player: PlayerId,
        max: u32,
    ) -> Result<(), String> {
        let now = self.world.now_ms();
        let combat = self.combat.as_mut().ok_or("combat unavailable")?;
        combat.host.shield_set(now, player.0, max)
    }

    /// 卸下玩家权威战斗护盾。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn combat_shield_drop(&mut self, player: PlayerId) -> bool {
        let now = self.world.now_ms();
        let Some(combat) = self.combat.as_mut() else {
            return false;
        };
        combat.host.shield_drop(now, player.0)
    }

    /// 举起玩家权威战斗护盾。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn combat_shield_raise(
        &mut self,
        player: PlayerId,
    ) -> Result<u32, String> {
        let now = self.world.now_ms();
        let combat = self.combat.as_mut().ok_or("combat unavailable")?;
        combat.host.shield_raise(now, player.0)
    }

    /// 放下玩家权威战斗护盾。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn combat_shield_lower(&mut self, player: PlayerId) -> Option<u32> {
        let now = self.world.now_ms();
        self.combat.as_mut()?.host.shield_lower(now, player.0)
    }

    /// 结算敌怪命中前通过权威战斗护盾格挡，返回穿透后的实际伤害。
    pub(in crate::authority) fn combat_shield_block(
        &mut self,
        player: PlayerId,
        dmg: u32,
        from_mm: Option<[Coord; 3]>,
        now_ms: u64,
    ) -> u32 {
        let (Some(from_mm), Some(pose)) = (from_mm, self.player_pose(player)) else {
            return dmg;
        };
        let feet = pose.feet;
        let facing = facing_of(pose.yaw);
        let from = dir_from_mm(feet, from_mm);
        let Some(combat) = self.combat.as_mut() else {
            return dmg;
        };
        combat
            .host
            .shield_block(player.0, dmg, facing, from, now_ms)
            .map_or(dmg, |o| o.passed)
    }

    /// 供 `MWO1` 状态查询附带的护盾单行文本；未装配战斗或玩家无护盾时为 `None`。
    pub(in crate::authority) fn combat_shield_status(
        &self,
        player: PlayerId,
        now_ms: u64,
    ) -> Option<String> {
        self.combat
            .as_ref()?
            .host
            .shield_status_line(player.0, now_ms)
    }
}
