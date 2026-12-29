//! 联机气动滑翔翼服务端权威校验：胸甲穿戴与离地检查、动能上限放宽、火箭推进宽限与三维撞击伤害。
//!
//! 复用 `mw-player::glide` 与 `mw-sandbox::glide` 的统一常量和伤害公式，避免单机与联机规则漂移。

use super::motion::{clear_with_height, PRONE_HEIGHT};
use super::AuthorityState;
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::block_table::reference;
use mw_coord::Coord;
use mw_mod_terrain::TerrainRead;
use mw_mod_vitals::DamageSource;
use mw_player::glide::{
    wall_impact_damage, AeroGlideConfig, MAX_AERO_BOOST_SPEED, MAX_AERO_GLIDE_SPEED,
};
use mw_sandbox::glide::is_usable_aero_glider;
use mw_session::PlayerId;
use mw_wire::LiftDir;
use mw_world::BlockRegistry;

/// 胸甲槽固定下标。
const CHEST_SLOT: usize = 1;
/// 撞墙伤害防抖冷却（游戏毫秒），避免擦墙连帧重复扣血。
const WALL_IMPACT_COOLDOWN_MS: u64 = 200;
/// 火箭推进宽限窗口附加的网络延迟容差（游戏毫秒）。
const BOOST_LATENCY_SLACK_MS: u64 = 200;
/// 计算撞击瞬时速度时采用的最小步长（秒），避免极短帧尖峰误判撞墙。
const MIN_IMPACT_DT_S: f32 = 0.05;
/// 判定离地滑翔的脚下探测深度（米）。
const AIRBORNE_PROBE: f64 = 0.05;

/// 玩家在服务端的气动滑翔运行期状态（不落盘）。
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::authority::presence) struct GlideAuthority {
    boost_until_ms: Option<u64>,
    last_vel: [f32; 3],
    last_impact_ms: u64,
}

impl GlideAuthority {
    /// 授权一次 1–3 档烟花火箭推进宽限窗口。
    pub(in crate::authority::presence) fn grant_boost(&mut self, tier: u8, now_ms: u64) {
        let dur_ms = match tier.clamp(1, 3) {
            1 => 1_000u64,
            2 => 2_000u64,
            _ => 3_200u64,
        };
        let until = now_ms.saturating_add(dur_ms + BOOST_LATENCY_SLACK_MS);
        self.boost_until_ms = Some(self.boost_until_ms.map_or(until, |prev| prev.max(until)));
    }

    /// 当前游戏时刻是否处于服务端确认的火箭推进窗口内（未授权时始终返回 `false`）。
    pub(in crate::authority::presence) fn boost_active(&self, now_ms: u64) -> bool {
        self.boost_until_ms.is_some_and(|until| now_ms <= until)
    }

    /// 清除火箭推进与旧速度记录（传送/下线/落地/升降台跃迁时用）。
    pub(in crate::authority::presence) fn reset(&mut self) {
        self.boost_until_ms = None;
        self.last_vel = [0.0; 3];
    }
}

impl AuthorityState {
    /// 判断玩家胸甲槽是否穿戴了未进入破损保护态的气动滑翔翼。
    pub(in crate::authority::presence) fn wearing_usable_aero_glider(&self, id: PlayerId) -> bool {
        let Some(core) = self.players.state.core(id.0) else {
            return false;
        };
        let Some(stack) = core.active().armor.get(CHEST_SLOT) else {
            return false;
        };
        is_usable_aero_glider(self.players.registry(), stack)
    }

    /// 判断 `feet` 处是否离地且不在液体中（供滑翔加速上限校验）。
    pub(in crate::authority::presence) fn is_airborne_for_glide(
        &self,
        ticket: &[u8; 32],
        feet: [f64; 3],
    ) -> bool {
        let low = [feet[0], feet[1] - AIRBORNE_PROBE, feet[2]];
        if !clear_with_height(self, ticket, feet, low, PRONE_HEIGHT) {
            return false;
        }
        let (Ok(snap), Ok(reg)) = (self.terrain_snapshot(), reference()) else {
            return false;
        };
        let cell = feet.map(|v| v.floor() as Coord);
        let terrain = LocalTerrain::gather(
            snap,
            &self.catalog.block_table,
            &self.chunk_revs,
            [cell[0], cell[1], cell[2]],
            [cell[0], cell[1] + 1, cell[2]],
        );
        let in_liquid = [cell, [cell[0], cell[1] + 1, cell[2]]].iter().any(|&at| {
            terrain
                .block(at)
                .and_then(|b| self.catalog.block_names.get(b.0 as usize))
                .and_then(|name| reg.lookup(name))
                .is_some_and(|id| reg.is_liquid(id))
        });
        !in_liquid
    }

    /// 授权指定玩家一次经服务端确认的烟花火箭推进窗口。
    #[allow(dead_code)]
    pub(in crate::authority) fn grant_glide_boost(&mut self, id: PlayerId, tier: u8, now_ms: u64) {
        if let Some(entry) = self.presence.0.get_mut(&id) {
            entry.walk.glide.grant_boost(tier, now_ms);
        }
    }

    /// 按胸甲滑翔翼、离地状态与火箭推进窗口计算本步允许的水平速度上限（格每秒）。
    ///
    /// 未穿戴、已破损、贴地或在水中时严格返回原 `base_cap`，防止无翼或平地加速外挂。
    pub(in crate::authority::presence) fn glide_horiz_cap(
        &self,
        id: PlayerId,
        ticket: &[u8; 32],
        feet: [f64; 3],
        base_cap: f32,
        ms: u64,
        proposed: &super::PlayerPose,
    ) -> f32 {
        let gliding_pose = proposed.prone && !proposed.crouching;
        if !gliding_pose
            || !self.wearing_usable_aero_glider(id)
            || !self.is_airborne_for_glide(ticket, feet)
        {
            return base_cap;
        }
        let boosted = self
            .presence
            .0
            .get(&id)
            .is_some_and(|e| e.walk.glide.boost_active(ms));
        let cap = if boosted {
            MAX_AERO_BOOST_SPEED
        } else {
            MAX_AERO_GLIDE_SPEED
        };
        base_cap.max(cap)
    }

    /// 采纳已核对步并按服务端采纳位置同时结算滑翔三维撞击伤害与普通坠落伤害。
    pub(super) fn adopt_with_impacts(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        step: super::path::Accepted,
        lift: Option<LiftDir>,
        ms: u64,
    ) {
        let from = self.presence.0[&id].pose.feet;
        let accepted_feet = step.pose.feet;
        let dt_ms = ms.saturating_sub(self.presence.0[&id].last_time_ms);
        let lifted = super::lift::lift_hop(self, from, accepted_feet, lift);
        if lifted {
            if let Some(p) = self.presence.0.get_mut(&id) {
                p.walk.glide.reset();
            }
        }
        self.adopt(id, step, ms);
        if !lifted {
            self.note_glide_wall_impact(id, from, accepted_feet, dt_ms, ms);
        }
        self.note_fall(id, ticket, from, lift);
    }

    /// 在核对通过的一步上结算气动滑翔三维撞击伤害（含水平撞墙与垂直俯冲撞地）。
    pub(in crate::authority::presence) fn note_glide_wall_impact(
        &mut self,
        id: PlayerId,
        from: [f64; 3],
        to: [f64; 3],
        dt_ms: u64,
        now_ms: u64,
    ) {
        if dt_ms == 0 {
            return;
        }
        let gliding = self.wearing_usable_aero_glider(id)
            && self
                .presence
                .0
                .get(&id)
                .is_some_and(|p| p.pose.prone && !p.pose.crouching);
        let dt = (dt_ms as f32 * 0.001).max(MIN_IMPACT_DT_S);
        let cur_vel = std::array::from_fn(|i| ((to[i] - from[i]) as f32 / dt).clamp(-80.0, 80.0));
        let damage = {
            let Some(p) = self.presence.0.get_mut(&id) else {
                return;
            };
            let prev = p.walk.glide.last_vel;
            p.walk.glide.last_vel = if gliding { cur_vel } else { [0.0; 3] };
            if !gliding {
                p.walk.glide.boost_until_ms = None;
                return;
            }
            let cooled =
                now_ms.saturating_sub(p.walk.glide.last_impact_ms) >= WALL_IMPACT_COOLDOWN_MS;
            if !cooled {
                return;
            }
            let prev_speed = (prev[0] * prev[0] + prev[1] * prev[1] + prev[2] * prev[2]).sqrt();
            let cur_speed =
                (cur_vel[0] * cur_vel[0] + cur_vel[1] * cur_vel[1] + cur_vel[2] * cur_vel[2])
                    .sqrt();
            let dmg = wall_impact_damage(prev_speed, cur_speed, &AeroGlideConfig::default());
            if dmg > 0 {
                p.walk.glide.last_impact_ms = now_ms;
            }
            dmg
        };
        if damage == 0 || self.mode_flight(id) || !self.server.srv_world.gamerules.fall_damage {
            return;
        }
        if let Err(e) = self.hurt(id, damage, DamageSource::Fall) {
            eprintln!("glide wall impact damage skipped: {e:#}");
        }
    }
}

#[cfg(test)]
mod tests;
