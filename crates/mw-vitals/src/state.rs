//! 生命状态与每帧推进。

use crate::types::{fall_damage, Hit, Surroundings};
use crate::{DamageSource, VitalsConfig};
mod tick_with_heal;

#[derive(Clone, Debug)]
pub struct Vitals {
    pub cfg: VitalsConfig,
    pub(crate) health: u32,
    pub(crate) air_ms: u32,
    pub(crate) burning_ms: u32,
    pub(crate) invuln_ms: u32,
    pub(crate) since_hurt_ms: u32,
    pub(crate) regen_ms: u32,
    pub(crate) lava_ms: u32,
    pub(crate) burn_ms: u32,
    pub(crate) drown_ms: u32,
    pub(crate) suffocate_ms: u32,
    pub(crate) void_ms: u32,
    pub(crate) starve_ms: u32,
    pub(crate) freeze_ms: u32,
    pub(crate) freeze_tick_ms: u32,
    pub(crate) dead: bool,
    pub(crate) invulnerable: bool,
}

impl Default for Vitals {
    fn default() -> Self {
        Self::new(VitalsConfig::default())
    }
}

impl Vitals {
    pub fn new(cfg: VitalsConfig) -> Self {
        Self {
            health: cfg.max_health,
            air_ms: cfg.max_air_ms,
            burning_ms: 0,
            invuln_ms: 0,
            since_hurt_ms: cfg.regen_delay_ms,
            regen_ms: 0,
            // 第一次接触时立刻受伤：计时器从“已满一个间隔”起步。
            lava_ms: cfg.lava_interval_ms,
            burn_ms: 0,
            drown_ms: 0,
            suffocate_ms: cfg.suffocate_interval_ms,
            void_ms: cfg.void_interval_ms,
            starve_ms: 0,
            freeze_ms: 0,
            freeze_tick_ms: 0,
            dead: false,
            invulnerable: false,
            cfg,
        }
    }

    pub fn config(&self) -> &VitalsConfig {
        &self.cfg
    }

    pub fn health(&self) -> u32 {
        self.health
    }

    pub fn max_health(&self) -> u32 {
        self.cfg.max_health
    }

    /// 剩余氧气，毫秒。
    pub fn air_ms(&self) -> u32 {
        self.air_ms
    }

    pub fn burning(&self) -> bool {
        self.burning_ms > 0
    }

    /// 累计冻伤毫秒数（`0..=cfg.freeze_full_ms`）。
    pub fn freeze_ms(&self) -> u32 {
        self.freeze_ms
    }

    /// 冻伤计量槽千分比（`0..=1000`），供界面显示霜冻遮罩与抖动强度。
    pub fn freeze_permille(&self) -> u32 {
        if self.cfg.freeze_full_ms == 0 {
            return 0;
        }
        (u64::from(self.freeze_ms) * 1_000 / u64::from(self.cfg.freeze_full_ms)).min(1_000) as u32
    }

    /// 当前是否带有未消退的冻伤积累。
    pub fn is_freezing(&self) -> bool {
        self.freeze_ms > 0
    }

    /// 点燃实体并立即按火焰倍率解冻（`ms` 为燃烧持续毫秒数）。
    pub fn ignite(&mut self, ms: u32) {
        if !self.invulnerable && !self.dead {
            self.burning_ms = self.burning_ms.max(ms);
        }
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    pub fn invulnerable(&self) -> bool {
        self.invulnerable
    }

    /// 创造模式免伤：除 [`DamageSource::Command`] 外一律无效。
    pub fn set_invulnerable(&mut self, on: bool) {
        self.invulnerable = on;
        if on {
            self.burning_ms = 0;
            self.freeze_ms = 0;
            self.freeze_tick_ms = 0;
        }
    }

    /// 受到伤害。`amount` 是护甲和盾牌处理之后实际受到的点数。没有生效（免伤、无敌时间、
    /// 已死亡、点数为 0）返回 `None`。
    pub fn apply_damage(&mut self, source: DamageSource, amount: u32) -> Option<Hit> {
        if self.dead || amount == 0 {
            return None;
        }
        if !source.bypasses_protection() && (self.invulnerable || self.invuln_ms > 0) {
            return None;
        }
        let floor = if source == DamageSource::Starvation {
            self.cfg.starve_floor
        } else {
            u32::from(source.is_environmental() && !self.cfg.env_can_kill)
        };
        let left = self
            .health
            .saturating_sub(amount)
            .max(floor.min(self.health));
        let taken = self.health - left;
        if taken == 0 {
            return None;
        }
        self.health = left;
        self.invuln_ms = self.cfg.invuln_ms;
        self.since_hurt_ms = 0;
        self.regen_ms = 0;
        self.dead = left == 0;
        Some(Hit {
            source,
            amount: taken,
            died: self.dead,
        })
    }

    /// 落地：`fall` 是这次下落的高度，方块。
    pub fn land(&mut self, fall: f32) -> Option<Hit> {
        self.apply_damage(DamageSource::Fall, fall_damage(&self.cfg, fall))
    }

    /// 回复生命，返回实际回复的点数。死亡后无效。
    pub fn heal(&mut self, n: u32) -> u32 {
        if self.dead {
            return 0;
        }
        let to = self.health.saturating_add(n).min(self.cfg.max_health);
        let got = to - self.health;
        self.health = to;
        got
    }

    /// 重生：满生命、满氧气，不再着火。
    pub fn respawn(&mut self) {
        let invulnerable = self.invulnerable;
        *self = Self::new(self.cfg.clone());
        self.invulnerable = invulnerable;
        self.invuln_ms = self.cfg.respawn_invuln_ms;
    }

    // 同一轮内没有时间流逝。进入无敌期、死亡或触及保护下限后，余下同源伤害也无效。
    fn repeat_hit(&mut self, hits: &mut Vec<Hit>, source: DamageSource, amount: u32, n: u64) {
        for _ in 0..n {
            let Some(hit) = self.apply_damage(source, amount) else {
                break;
            };
            hits.push(hit);
        }
    }

    /// 推进 `dt_ms` 毫秒，返回这段时间里生效的伤害（先发生的在前）。
    pub fn tick(&mut self, env: &Surroundings, dt_ms: u32) -> Vec<Hit> {
        self.tick_with_heal(env, dt_ms).0
    }
}
