//! 联机气动滑翔翼服务端权威校验：胸甲穿戴检查、动能上限放宽、火箭推进宽限与撞墙伤害。
//!
//! 复用 `mw-player::glide` 与 `mw-sandbox::glide` 的统一常量和伤害公式，避免单机与联机规则漂移。

use super::AuthorityState;
use mw_mod_vitals::DamageSource;
use mw_player::glide::{
    wall_impact_damage, AeroGlideConfig, MAX_AERO_BOOST_SPEED, MAX_AERO_GLIDE_SPEED,
};
use mw_sandbox::glide::is_usable_aero_glider;
use mw_session::PlayerId;

/// 胸甲槽固定下标。
const CHEST_SLOT: usize = 1;
/// 撞墙伤害防抖冷却（游戏毫秒），避免擦墙连帧重复扣血。
const WALL_IMPACT_COOLDOWN_MS: u64 = 200;
/// 火箭推进宽限窗口附加的网络延迟容差（游戏毫秒）。
const BOOST_LATENCY_SLACK_MS: u64 = 200;

/// 玩家在服务端的气动滑翔运行期状态（不落盘）。
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::authority::presence) struct GlideAuthority {
    boost_until_ms: u64,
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
        self.boost_until_ms = self.boost_until_ms.max(until);
    }

    /// 当前游戏时刻是否处于服务端确认的火箭推进窗口内。
    pub(in crate::authority::presence) fn boost_active(&self, now_ms: u64) -> bool {
        now_ms <= self.boost_until_ms
    }

    /// 清除火箭推进与旧速度记录（传送/下线/落地时用）。
    pub(in crate::authority::presence) fn reset(&mut self) {
        self.boost_until_ms = 0;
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

    /// 授权指定玩家一次经服务端确认的烟花火箭推进窗口。
    #[allow(dead_code)]
    pub(in crate::authority) fn grant_glide_boost(&mut self, id: PlayerId, tier: u8, now_ms: u64) {
        if let Some(entry) = self.presence.0.get_mut(&id) {
            entry.walk.glide.grant_boost(tier, now_ms);
        }
    }

    /// 按胸甲滑翔翼与火箭推进窗口计算本步允许的水平速度上限（格每秒）。
    ///
    /// 未穿戴或已破损时严格返回原 `base_cap`，防止无翼加速外挂。
    pub(in crate::authority::presence) fn glide_horiz_cap(
        &self,
        id: PlayerId,
        base_cap: f32,
        ms: u64,
        gliding_pose: bool,
    ) -> f32 {
        if !gliding_pose || !self.wearing_usable_aero_glider(id) {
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

    /// 采纳已核对步并同时结算气动滑翔撞墙伤害与普通坠落伤害。
    pub(super) fn adopt_with_impacts(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        step: super::path::Accepted,
        proposed_feet: [f64; 3],
        lift: Option<mw_wire::LiftDir>,
        ms: u64,
    ) {
        let from = self.presence.0[&id].pose.feet;
        let dt_ms = ms.saturating_sub(self.presence.0[&id].last_time_ms);
        self.adopt(id, step, ms);
        self.note_glide_wall_impact(id, from, proposed_feet, dt_ms, ms);
        self.note_fall(id, ticket, from, lift);
    }

    /// 在核对通过的一步上结算气动滑翔撞墙动能伤害，并更新速度记录。
    pub(in crate::authority::presence) fn note_glide_wall_impact(
        &mut self,
        id: PlayerId,
        from: [f64; 3],
        to: [f64; 3],
        dt_ms: u64,
        now_ms: u64,
    ) {
        let gliding = self.wearing_usable_aero_glider(id)
            && self
                .presence
                .0
                .get(&id)
                .is_some_and(|p| p.pose.prone && !p.pose.crouching);
        let cur_vel = if dt_ms > 0 {
            let dt = (dt_ms as f32 * 0.001).max(1e-3);
            std::array::from_fn(|i| ((to[i] - from[i]) as f32 / dt).clamp(-80.0, 80.0))
        } else {
            [0.0; 3]
        };
        let damage = {
            let Some(p) = self.presence.0.get_mut(&id) else {
                return;
            };
            let prev = p.walk.glide.last_vel;
            p.walk.glide.last_vel = if gliding { cur_vel } else { [0.0; 3] };
            if !gliding {
                p.walk.glide.boost_until_ms = 0;
                return;
            }
            let prev_h = prev[0].hypot(prev[2]);
            let cur_h = cur_vel[0].hypot(cur_vel[2]);
            let cooled =
                now_ms.saturating_sub(p.walk.glide.last_impact_ms) >= WALL_IMPACT_COOLDOWN_MS;
            if !cooled {
                return;
            }
            let dmg = wall_impact_damage(prev_h, cur_h, &AeroGlideConfig::default());
            if dmg > 0 {
                p.walk.glide.last_impact_ms = now_ms;
            }
            dmg
        };
        if damage == 0 || self.creative(id) || !self.server.srv_world.gamerules.fall_damage {
            return;
        }
        if let Err(e) = self.hurt(id, damage, DamageSource::Fall) {
            eprintln!("glide wall impact damage skipped: {e:#}");
        }
    }
}
