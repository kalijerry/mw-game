//! [`StatusEffects`] 的战斗、移速、挖掘、防御与环境修正查询。

use crate::{StatusEffects, StatusKind};

impl StatusEffects {
    /// 力量效果提供的近战额外伤害（一级 +3，二级 +6，依此类推）。
    pub fn melee_bonus(&self) -> u32 {
        self.amplifier(StatusKind::Strength)
            .map_or(0, |amp| 3u32.saturating_mul(u32::from(amp) + 1))
    }

    /// 力量与虚弱合成后的近战伤害增减值（虚弱一级 -4，依此类推）。
    pub fn melee_delta(&self) -> i32 {
        let plus = self.melee_bonus() as i32;
        let minus = self
            .amplifier(StatusKind::Weakness)
            .map_or(0, |amp| 4i32.saturating_mul(i32::from(amp) + 1));
        plus.saturating_sub(minus)
    }

    /// 抗性提升后的承伤倍率（每级 -20%，最低 `0.0`）。
    pub fn damage_taken_multiplier(&self) -> f32 {
        let Some(amp) = self.amplifier(StatusKind::Resistance) else {
            return 1.0;
        };
        (1.0 - 0.2 * f32::from(amp.saturating_add(1))).max(0.0)
    }

    /// 火焰/熔岩伤害倍率：防火生效时为 `0.0`，否则为 `1.0`。
    pub fn fire_damage_multiplier(&self) -> f32 {
        if self.has(StatusKind::FireResist) {
            0.0
        } else {
            1.0
        }
    }

    /// 是否因缓降效果而免除跌落伤害。
    pub fn fall_damage_negated(&self) -> bool {
        self.has(StatusKind::SlowFalling)
    }

    /// 是否免除水下消耗氧气与溺水（水下呼吸或潮涌能量）。
    pub fn water_breathing(&self) -> bool {
        self.has(StatusKind::WaterBreathing) || self.has(StatusKind::ConduitPower)
    }

    /// 迅捷效果提供的移速加成百分比（一级 +20%，二级 +40%，依此类推）。
    pub fn speed_percent(&self) -> u32 {
        self.amplifier(StatusKind::Speed)
            .map_or(0, |amp| 20u32.saturating_mul(u32::from(amp) + 1))
    }

    /// 迅捷、缓慢与海豚助泳合成后的移速变化百分比（下限 `-90%`）。
    pub fn move_speed_percent(&self) -> i32 {
        let fast = self.speed_percent() as i32;
        let slow = self
            .amplifier(StatusKind::Slowness)
            .map_or(0, |amp| 15i32.saturating_mul(i32::from(amp) + 1));
        let swim = if self.has(StatusKind::DolphinsGrace) {
            35
        } else {
            0
        };
        (fast + swim - slow).max(-90)
    }

    /// 急迫、潮涌能量与挖掘疲劳合成后的挖掘速度百分比（下限 `-90%`）。
    pub fn mining_speed_percent(&self) -> i32 {
        let haste = self
            .amplifier(StatusKind::Haste)
            .map_or(0, |amp| 20i32.saturating_mul(i32::from(amp) + 1));
        let conduit = if self.has(StatusKind::ConduitPower) {
            20
        } else {
            0
        };
        let fatigue = self
            .amplifier(StatusKind::MiningFatigue)
            .map_or(0, |amp| 25i32.saturating_mul(i32::from(amp) + 1));
        (haste + conduit - fatigue).max(-90)
    }

    /// 跳跃提升等级（0 表示无加成）。
    pub fn jump_boost_level(&self) -> u8 {
        self.amplifier(StatusKind::JumpBoost)
            .map_or(0, |amp| amp.saturating_add(1))
    }

    /// 生命提升增加的临时生命上限（每级 +4）。
    pub fn max_health_bonus(&self) -> u32 {
        self.amplifier(StatusKind::HealthBoost)
            .map_or(0, |amp| 4u32.saturating_mul(u32::from(amp) + 1))
    }

    /// 伤害吸收提供的临时护盾总量（每级 +4）。
    pub fn absorption_amount(&self) -> u32 {
        self.amplifier(StatusKind::Absorption)
            .map_or(0, |amp| 4u32.saturating_mul(u32::from(amp) + 1))
    }

    /// 是否应触发霜冻抖动视觉反馈。
    pub fn frost_shake_active(&self) -> bool {
        self.has(StatusKind::Frostbite)
    }

    /// 是否具备暗处夜视增强（夜视或潮涌能量）。
    pub fn has_night_vision(&self) -> bool {
        self.has(StatusKind::NightVision) || self.has(StatusKind::ConduitPower)
    }

    /// 是否处于失明或黑暗状态。
    pub fn is_blind_or_dark(&self) -> bool {
        self.has(StatusKind::Blindness) || self.has(StatusKind::Darkness)
    }
}
