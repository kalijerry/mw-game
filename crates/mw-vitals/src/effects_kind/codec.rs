//! [`StatusKind`] 稳定编号、字符串键与周期触发间隔映射。

use super::StatusKind;

impl StatusKind {
    /// 网络与存档用的稳定编号（1..=40，前 8 项与旧版本严格一致）。
    pub const fn code(self) -> u8 {
        match self {
            Self::FireResist => 1,
            Self::Regeneration => 2,
            Self::NightVision => 3,
            Self::Poison => 4,
            Self::Strength => 5,
            Self::SlowFalling => 6,
            Self::Speed => 7,
            Self::WaterBreathing => 8,
            Self::Slowness => 9,
            Self::Haste => 10,
            Self::MiningFatigue => 11,
            Self::InstantHealth => 12,
            Self::InstantDamage => 13,
            Self::JumpBoost => 14,
            Self::Nausea => 15,
            Self::Resistance => 16,
            Self::Invisibility => 17,
            Self::Blindness => 18,
            Self::Darkness => 19,
            Self::Hunger => 20,
            Self::Weakness => 21,
            Self::Wither => 22,
            Self::HealthBoost => 23,
            Self::Absorption => 24,
            Self::Saturation => 25,
            Self::Glowing => 26,
            Self::Levitation => 27,
            Self::Luck => 28,
            Self::Unluck => 29,
            Self::ConduitPower => 30,
            Self::DolphinsGrace => 31,
            Self::BadOmen => 32,
            Self::RaidOmen => 33,
            Self::TrialOmen => 34,
            Self::HeroOfVillage => 35,
            Self::WindCharged => 36,
            Self::Weaving => 37,
            Self::Oozing => 38,
            Self::Infested => 39,
            Self::Frostbite => 40,
        }
    }

    /// [`Self::code`] 的逆映射；未知编号返回 `None`。
    pub const fn from_code(code: u8) -> Option<Self> {
        let idx = code as usize;
        if idx == 0 || idx > Self::ALL.len() {
            return None;
        }
        Some(Self::ALL[idx - 1])
    }

    /// 稳定 ASCII 标识符。
    pub const fn key(self) -> &'static str {
        match self {
            Self::FireResist => "fire_resist",
            Self::Regeneration => "regeneration",
            Self::NightVision => "night_vision",
            Self::Poison => "poison",
            Self::Strength => "strength",
            Self::SlowFalling => "slow_falling",
            Self::Speed => "speed",
            Self::WaterBreathing => "water_breathing",
            Self::Slowness => "slowness",
            Self::Haste => "haste",
            Self::MiningFatigue => "mining_fatigue",
            Self::InstantHealth => "instant_health",
            Self::InstantDamage => "instant_damage",
            Self::JumpBoost => "jump_boost",
            Self::Nausea => "nausea",
            Self::Resistance => "resistance",
            Self::Invisibility => "invisibility",
            Self::Blindness => "blindness",
            Self::Darkness => "darkness",
            Self::Hunger => "hunger",
            Self::Weakness => "weakness",
            Self::Wither => "wither",
            Self::HealthBoost => "health_boost",
            Self::Absorption => "absorption",
            Self::Saturation => "saturation",
            Self::Glowing => "glowing",
            Self::Levitation => "levitation",
            Self::Luck => "luck",
            Self::Unluck => "unluck",
            Self::ConduitPower => "conduit_power",
            Self::DolphinsGrace => "dolphins_grace",
            Self::BadOmen => "bad_omen",
            Self::RaidOmen => "raid_omen",
            Self::TrialOmen => "trial_omen",
            Self::HeroOfVillage => "hero_of_village",
            Self::WindCharged => "wind_charged",
            Self::Weaving => "weaving",
            Self::Oozing => "oozing",
            Self::Infested => "infested",
            Self::Frostbite => "frostbite",
        }
    }

    /// 周期性效果的触发间隔（毫秒）；非周期性效果返回 `None`。
    pub const fn periodic_interval_ms(self, amplifier: u8) -> Option<u64> {
        let shift = if amplifier > 5 { 5 } else { amplifier };
        let base = match self {
            Self::Regeneration => 2_500u64,
            Self::Poison => 1_250u64,
            Self::Wither => 2_000u64,
            Self::Frostbite => 2_000u64,
            Self::Hunger => 2_000u64,
            Self::Saturation => 1_000u64,
            _ => return None,
        };
        let interval = base >> shift;
        Some(if interval < 50 { 50 } else { interval })
    }
}
