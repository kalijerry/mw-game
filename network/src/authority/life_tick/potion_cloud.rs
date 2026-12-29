//! 喷溅药水、滞留药水云雾与牛奶桶清除状态效果的权威结算。
//!
//! 喷溅与滞留云雾严格按维度与半径作用于存活非创造玩家（写入持久化体征分片）；
//! 牛奶桶饮用前先核验玩家存活与背包交换，通过后再一键清除全部状态效果并返还空桶。

use super::super::state::AuthorityState;
use anyhow::{anyhow, ensure, Result};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_mod_vitals::StatusKind;
use mw_runtime::action::{Domain, ResKey};
use mw_sandbox::brewing_recipes::is_milk_bucket;
use mw_session::PlayerId;

/// 喷溅药水默认作用半径（格）。
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::authority) const SPLASH_EFFECT_RADIUS: f64 = 4.0;
/// 滞留云雾初始持续时长（毫秒）。
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::authority) const LINGERING_CLOUD_MS: u64 = 30_000;
/// 滞留云雾脉冲间隔（毫秒）。
pub(in crate::authority) const LINGERING_PULSE_MS: u64 = 500;
/// 单服活跃滞留云雾数量上限（防止恶意堆积）。
pub(in crate::authority) const MAX_LINGERING_CLOUDS: usize = 64;
/// 单次推进允许的最大脉冲次数（防止大 `dt` 单刻叠加秒杀）。
pub(in crate::authority) const MAX_PULSES_PER_TICK: u32 = 4;

/// 单个活跃的滞留药水云雾。
#[derive(Clone, Debug, PartialEq)]
pub(in crate::authority) struct LingeringCloud {
    pub(in crate::authority) dim: String,
    pub(in crate::authority) center: [f64; 3],
    pub(in crate::authority) radius: f64,
    pub(in crate::authority) initial_radius: f64,
    pub(in crate::authority) effect: StatusKind,
    pub(in crate::authority) amplifier: u8,
    pub(in crate::authority) effect_duration_ms: u64,
    pub(in crate::authority) remaining_ms: u64,
    pub(in crate::authority) total_ms: u64,
    pub(in crate::authority) pulse_acc_ms: u64,
}

/// 权威端滞留云雾集合。
#[derive(Clone, Debug, Default)]
pub(in crate::authority) struct PotionCloudHost {
    pub(in crate::authority) clouds: Vec<LingeringCloud>,
    last_ms: Option<u64>,
}

impl AuthorityState {
    /// 将喷溅药水效果施加给 `dim` 维度内半径范围内的所有在场存活玩家，返回受影响玩家数。
    pub(in crate::authority) fn apply_splash_status_potion(
        &mut self,
        dim: &str,
        center: [f64; 3],
        radius: f64,
        kind: StatusKind,
        amplifier: u8,
        duration_ms: u64,
    ) -> usize {
        let r2 = radius * radius;
        let targets: Vec<PlayerId> = self
            .online_players()
            .into_iter()
            .map(PlayerId)
            .filter(|&p| {
                self.route.dims.current(p).dim.as_str() == dim
                    && self.life.vitals.rec(p.0).is_some_and(|r| !r.is_dead())
                    && !self.creative(p)
                    && self
                        .player_feet(p)
                        .or_else(|| self.players.state.core(p.0).map(|c| c.pose.pos))
                        .is_some_and(|f| dist_sq(f, center) <= r2)
            })
            .collect();
        let mut hit_count = 0usize;
        for p in targets {
            if self.apply_status_effect(p, kind, amplifier, duration_ms) {
                hit_count += 1;
            }
        }
        hit_count
    }

    /// 在当前维度指定位置生成滞留药水云雾（达到 [`MAX_LINGERING_CLOUDS`] 时淘汰最早云雾）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn spawn_lingering_cloud(
        &mut self,
        center: [f64; 3],
        radius: f64,
        effect: StatusKind,
        amplifier: u8,
        effect_duration_ms: u64,
    ) {
        let clouds = &mut self.tools.potion_clouds.clouds;
        if clouds.len() >= MAX_LINGERING_CLOUDS {
            clouds.remove(0);
        }
        let dim = self.route.cur_dim.as_str().to_owned();
        clouds.push(LingeringCloud {
            dim,
            center,
            radius,
            initial_radius: radius,
            effect,
            amplifier,
            effect_duration_ms,
            remaining_ms: LINGERING_CLOUD_MS,
            total_ms: LINGERING_CLOUD_MS,
            pulse_acc_ms: LINGERING_PULSE_MS,
        });
    }

    /// 推进全部活跃滞留药水云雾（每个模拟刻调用，保留维度过滤与单刻脉冲上限）。
    pub(in crate::authority) fn step_potion_clouds(&mut self) {
        let now = self.world.now_ms();
        let dt = match self.tools.potion_clouds.last_ms {
            Some(prev) => now.saturating_sub(prev).min(60_000),
            None => 0,
        };
        self.tools.potion_clouds.last_ms = Some(now);
        if dt == 0 || self.tools.potion_clouds.clouds.is_empty() {
            return;
        }
        let mut pulses = Vec::new();
        let mut kept = Vec::new();
        for mut cloud in std::mem::take(&mut self.tools.potion_clouds.clouds) {
            if cloud.remaining_ms == 0 {
                continue;
            }
            let active_dt = dt.min(cloud.remaining_ms);
            cloud.pulse_acc_ms = cloud.pulse_acc_ms.saturating_add(active_dt);
            let mut fired = 0u32;
            while cloud.pulse_acc_ms >= LINGERING_PULSE_MS && fired < MAX_PULSES_PER_TICK {
                cloud.pulse_acc_ms -= LINGERING_PULSE_MS;
                fired += 1;
                pulses.push((
                    cloud.dim.clone(),
                    cloud.center,
                    cloud.radius,
                    cloud.effect,
                    cloud.amplifier,
                    cloud.effect_duration_ms,
                ));
            }
            // 超出单刻限流的积压脉冲丢弃，避免大卡顿后瞬时爆发叠加。
            if fired == MAX_PULSES_PER_TICK {
                cloud.pulse_acc_ms %= LINGERING_PULSE_MS;
            }
            cloud.remaining_ms = cloud.remaining_ms.saturating_sub(dt);
            if cloud.remaining_ms > 0 {
                let frac = cloud.remaining_ms as f64 / cloud.total_ms.max(1) as f64;
                cloud.radius = (cloud.initial_radius * frac).max(0.5);
                kept.push(cloud);
            }
        }
        self.tools.potion_clouds.clouds = kept;
        for (dim, center, radius, kind, amp, dur) in pulses {
            self.apply_splash_status_potion(&dim, center, radius, kind, amp, dur);
        }
    }

    /// 饮用牛奶桶：先核验玩家存活与背包交换（非创造），通过后再清除状态并返还空桶。
    pub(in crate::authority) fn drink_milk_bucket(
        &mut self,
        player: PlayerId,
        slot: u16,
    ) -> Result<()> {
        let alive = self.life.vitals.rec(player.0).is_some_and(|r| !r.is_dead());
        ensure!(alive, "dead player cannot drink milk bucket");
        let key = self
            .players
            .state
            .core(player.0)
            .and_then(|c| c.survival.inv.get(usize::from(slot)))
            .map(|s| self.players.registry().get(s.item).key.clone())
            .ok_or_else(|| anyhow!("missing milk bucket slot"))?;
        ensure!(is_milk_bucket(&key), "slot item is not a milk bucket");
        let staged = if self.creative(player) {
            None
        } else {
            let intent = Intent {
                player: player.0,
                expect_rev: None,
                op: Op::SwapOne {
                    slot,
                    from: ResKey::plain(key),
                    to: ResKey::plain("bucket".to_owned()),
                },
            };
            let snap = self.players.snap(player, self.player_feet(player));
            let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow!("{r:?}"))?;
            let mut stage = PlayerStage::default();
            PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
            Some(stage)
        };
        self.clear_status_effects(player)?;
        if let Some(stage) = staged {
            self.players.commit_stage(stage, self.world.now_ms());
        }
        Ok(())
    }
}

fn dist_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}
