//! 从 `state` 拆出：`tick_with_heal`、`to_text`、`restore` 等。

use super::*;

/// 计时器：`active` 时累加 `dt`，返回这次跨过了几个间隔。不活跃时复位：
/// `immediate` 为真则复位到“已满一个间隔”，下次一接触就生效；否则复位到 0。
pub(super) fn due(timer: &mut u32, active: bool, dt: u32, interval: u32, immediate: bool) -> u64 {
    if !active {
        *timer = if immediate { interval } else { 0 };
        return 0;
    }
    // 首次触发还包含预置的一个间隔。即使 dt 能用 u32 表示，两者之和也可能超过上限。
    let interval = u64::from(interval.max(1));
    let elapsed = u64::from(*timer) + u64::from(dt);
    *timer = (elapsed % interval) as u32;
    elapsed / interval
}

impl Vitals {
    /// 推进 `dt_ms` 毫秒，返回 `(生效的伤害, 本段自然回复生命点数)`。
    pub fn tick_with_heal(&mut self, env: &Surroundings, dt_ms: u32) -> (Vec<Hit>, u32) {
        let mut hits = Vec::new();
        if self.dead {
            return (hits, 0);
        }
        let cfg = self.cfg.clone();
        let fx_tick = self.effects.tick(u64::from(dt_ms));
        self.invuln_ms = self.invuln_ms.saturating_sub(dt_ms);
        self.since_hurt_ms = self.since_hurt_ms.saturating_add(dt_ms);

        // 熔岩：每个间隔一次，接触的第一刻立即生效，并点燃。
        if env.in_lava {
            self.burning_ms = cfg.burn_ms;
        } else {
            self.burning_ms = self.burning_ms.saturating_sub(dt_ms);
        }
        if env.in_water || self.invulnerable {
            self.burning_ms = 0;
        }
        let n = due(
            &mut self.lava_ms,
            env.in_lava,
            dt_ms,
            cfg.lava_interval_ms,
            true,
        );
        let fx_fire_resist = if self.effects.fire_damage_multiplier() == 0.0 {
            100
        } else {
            env.fire_resist.min(100)
        };
        let fire = |d: u32| d - d * fx_fire_resist / 100;
        self.repeat_hit(&mut hits, DamageSource::Lava, fire(cfg.lava_damage), n);
        // 着火：熔岩在烧时不重复算。
        let burning = self.burning() && !env.in_lava;
        let n = due(
            &mut self.burn_ms,
            burning,
            dt_ms,
            cfg.burn_interval_ms,
            false,
        );
        self.repeat_hit(&mut hits, DamageSource::Fire, fire(cfg.burn_damage), n);
        // 氧气：头在水里且无水下呼吸/潮涌能量时消耗，耗尽后每个间隔受一次伤；出水后快速恢复。
        let max_air = env.effective_max_air(&cfg);
        let head_submerged = env.head_in_water && !self.effects.water_breathing();
        if head_submerged {
            self.air_ms = self.air_ms.min(max_air).saturating_sub(dt_ms);
        } else {
            self.air_ms = self
                .air_ms
                .saturating_add(dt_ms.saturating_mul(cfg.air_refill))
                .min(max_air);
        }
        let drowning = head_submerged && self.air_ms == 0;
        let n = due(
            &mut self.drown_ms,
            drowning,
            dt_ms,
            cfg.drown_interval_ms,
            false,
        );
        self.repeat_hit(&mut hits, DamageSource::Drowning, cfg.drown_damage, n);
        let n = due(
            &mut self.suffocate_ms,
            env.head_in_solid,
            dt_ms,
            cfg.suffocate_interval_ms,
            true,
        );
        self.repeat_hit(
            &mut hits,
            DamageSource::Suffocation,
            cfg.suffocate_damage,
            n,
        );
        let n = due(
            &mut self.void_ms,
            env.below_void,
            dt_ms,
            cfg.void_interval_ms,
            true,
        );
        self.repeat_hit(&mut hits, DamageSource::Void, cfg.void_damage, n);
        // 饥饿：饱食归零时按间隔扣血，受 starve_floor 保护。
        let starving = env.starving && !self.invulnerable;
        let n = due(
            &mut self.starve_ms,
            starving,
            dt_ms,
            cfg.starve_interval_ms,
            false,
        );
        self.repeat_hit(&mut hits, DamageSource::Starvation, cfg.starve_damage, n);
        // 冻伤：细雪内按整数毫秒蓄槽，轻皮甲/耐寒免疫，着火/熔岩快速解冻。
        let mul = env.cold_sensitivity.damage_mul();
        let immune = self.invulnerable || env.freeze_immune || mul == 0;
        let mut freeze_dt = 0u32;
        if self.invulnerable {
            self.freeze_ms = 0;
            self.freeze_tick_ms = 0;
        } else if env.in_lava || self.burning() {
            self.freeze_ms = self
                .freeze_ms
                .saturating_sub(dt_ms.saturating_mul(cfg.freeze_fire_thaw_rate));
            self.freeze_tick_ms = 0;
        } else if env.in_powder_snow && !immune {
            let total = u64::from(self.freeze_ms) + u64::from(dt_ms);
            let full = u64::from(cfg.freeze_full_ms);
            self.freeze_ms = total.min(full) as u32;
            freeze_dt = total.saturating_sub(full).min(u64::from(dt_ms)) as u32;
        } else {
            self.freeze_ms = self
                .freeze_ms
                .saturating_sub(dt_ms.saturating_mul(cfg.freeze_thaw_rate));
        }
        let freezing = !immune
            && !env.in_lava
            && !self.burning()
            && self.freeze_ms >= cfg.freeze_full_ms
            && cfg.freeze_full_ms > 0;
        let n = due(
            &mut self.freeze_tick_ms,
            freezing,
            freeze_dt,
            cfg.freeze_interval_ms,
            false,
        );
        self.repeat_hit(
            &mut hits,
            DamageSource::Freeze,
            cfg.freeze_damage.saturating_mul(mul),
            n,
        );
        // 状态效果周期性结算：再生先回血，随后中毒/凋蚀/霜冻扣血。
        let mut healed = self.heal(fx_tick.heal);
        if !self.invulnerable {
            let env_floor = u32::from(!cfg.env_can_kill);
            self.apply_effect_damage(&mut hits, DamageSource::Poison, fx_tick.poison_damage, 1);
            self.apply_effect_damage(&mut hits, DamageSource::Wither, fx_tick.wither_damage, 0);
            if !immune && fx_tick.frost_damage > 0 {
                let frost_dmg = fx_tick.frost_damage.saturating_mul(mul);
                self.apply_effect_damage(&mut hits, DamageSource::Freeze, frost_dmg, env_floor);
            }
        }
        // 自然回复：受伤后过一阵才开始；满饱食且有饱和度走快速间隔。
        let max_hp = self.effective_max_health();
        let eligible = env.regen && !self.dead && self.health < max_hp;
        if eligible && self.since_hurt_ms >= cfg.regen_delay_ms {
            let interval = env.regen_interval(&cfg);
            let points = due(&mut self.regen_ms, true, dt_ms, interval, false);
            healed = healed.saturating_add(self.heal(points.min(u64::from(max_hp)) as u32));
        } else {
            self.regen_ms = 0;
        }
        (hits, healed)
    }

    /// 结算周期状态效果伤害（不受常规受击无敌期吞噬，保留指定最低生命下限）。
    fn apply_effect_damage(
        &mut self,
        hits: &mut Vec<Hit>,
        source: DamageSource,
        amount: u32,
        floor: u32,
    ) {
        if self.dead || self.invulnerable || amount == 0 {
            return;
        }
        let left = self
            .health
            .saturating_sub(amount)
            .max(floor.min(self.health));
        let taken = self.health - left;
        if taken == 0 {
            return;
        }
        self.health = left;
        self.since_hurt_ms = 0;
        self.regen_ms = 0;
        self.dead = left == 0;
        hits.push(Hit {
            source,
            amount: taken,
            died: self.dead,
        });
    }

    /// 存档文本：`生命 氧气毫秒`。
    pub fn to_text(&self) -> String {
        format!("{} {}", self.health, self.air_ms)
    }

    /// 读回 [`Self::to_text`]。读不懂或生命为 0（死在存档里）时给满生命，
    /// 免得读档就是一具尸体。
    pub fn restore(&mut self, text: &str) {
        let mut it = text
            .split_whitespace()
            .filter_map(|t| t.parse::<u32>().ok());
        if let (Some(h), Some(a)) = (it.next(), it.next()) {
            if h > 0 {
                self.health = h.min(self.cfg.max_health);
                self.air_ms = a.min(self.cfg.max_air_ms.saturating_mul(10));
            }
        }
    }
}
