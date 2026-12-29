//! 世界难度分级数值规则（纯整数，零外部/玩法包依赖）。
//!
//! 涵盖：敌怪伤害缩放、区域难度千分比、刷怪护甲武器概率、
//! 饥饿扣血底线及中毒/雷击致命性契约（体征环境接线待 `#6241` 合入后衔接）。

use mw_cheats::Difficulty;

/// 单个难度档位对应的纯整数参数表。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct DifficultyProfile {
    /// 敌怪伤害倍率（千分比：0 / 500 / 1000 / 1500）。
    pub mob_damage_permille: u16,
    /// 区域难度基础加成（千分比）。
    pub regional_bonus_permille: u16,
    /// 敌怪携带护甲或武器的基础概率（千分比）。
    pub gear_spawn_chance_permille: u16,
    /// 饥饿扣血保留的最低生命值（和平 20、简单 10、普通 1、困难 0）。
    pub starve_floor_hp: u32,
    /// 中毒是否致命（仅困难为 `true`）。
    pub poison_lethal: bool,
    /// 雷击基础伤害。
    pub lightning_damage: u32,
    /// 雷击是否致命。
    pub lightning_lethal: bool,
}

impl DifficultyProfile {
    /// 按难度缩放敌怪伤害；和平恒为 `0`，非零原始伤害在其余难度至少保留 `1` 点。
    #[must_use]
    pub(in crate::authority) fn scale_mob_damage(self, raw: u32) -> u32 {
        if raw == 0 || self.mob_damage_permille == 0 {
            return 0;
        }
        let scaled = ((u64::from(raw) * u64::from(self.mob_damage_permille)) + 500) / 1_000;
        scaled.max(1).min(u64::from(u32::MAX)) as u32
    }

    /// 计算区域难度千分比（`0..=1000`），受区块驻留时长、游戏总天数与月相影响。
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub(in crate::authority) fn regional_difficulty_permille(
        self,
        chunk_inhabited_ms: u64,
        total_day_ms: u64,
        moon_phase: u8,
    ) -> u16 {
        if self.mob_damage_permille == 0 {
            return 0;
        }
        // 50 小时驻留达到满区块加成（250‰）；3 游戏日达到满时间加成（150‰）；月相 0..=7 最高 100‰。
        let inhabited = ((chunk_inhabited_ms.min(180_000_000) * 250) / 180_000_000) as u16;
        let time_bonus = ((total_day_ms.min(3_600_000) * 150) / 3_600_000) as u16;
        let moon = u16::from(moon_phase % 8) * 14;
        self.regional_bonus_permille
            .saturating_add(inhabited)
            .saturating_add(time_bonus)
            .saturating_add(moon.min(100))
            .min(1_000)
    }

    /// 计算给定区域难度下敌怪携带护甲/武器的千分比概率（`0..=1000`）。
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub(in crate::authority) fn gear_chance_at(self, regional_permille: u16) -> u16 {
        if self.gear_spawn_chance_permille == 0 {
            return 0;
        }
        let bonus = u32::from(regional_permille.min(1_000))
            * u32::from(self.gear_spawn_chance_permille)
            / 1_000;
        self.gear_spawn_chance_permille
            .saturating_add(bonus as u16)
            .min(1_000)
    }
}

/// 查询世界难度对应的整数参数表。
#[must_use]
pub(in crate::authority) const fn profile(difficulty: Difficulty) -> DifficultyProfile {
    match difficulty {
        Difficulty::Peaceful => DifficultyProfile {
            mob_damage_permille: 0,
            regional_bonus_permille: 0,
            gear_spawn_chance_permille: 0,
            starve_floor_hp: 20,
            poison_lethal: false,
            lightning_damage: 0,
            lightning_lethal: false,
        },
        Difficulty::Easy => DifficultyProfile {
            mob_damage_permille: 500,
            regional_bonus_permille: 150,
            gear_spawn_chance_permille: 50,
            starve_floor_hp: 10,
            poison_lethal: false,
            lightning_damage: 3,
            lightning_lethal: false,
        },
        Difficulty::Normal => DifficultyProfile {
            mob_damage_permille: 1_000,
            regional_bonus_permille: 400,
            gear_spawn_chance_permille: 150,
            starve_floor_hp: 1,
            poison_lethal: false,
            lightning_damage: 5,
            lightning_lethal: true,
        },
        Difficulty::Hard => DifficultyProfile {
            mob_damage_permille: 1_500,
            regional_bonus_permille: 750,
            gear_spawn_chance_permille: 300,
            starve_floor_hp: 0,
            poison_lethal: true,
            lightning_damage: 8,
            lightning_lethal: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_scales_mob_damage_regional_gear_and_lethality() {
        let p = profile(Difficulty::Peaceful);
        let e = profile(Difficulty::Easy);
        let n = profile(Difficulty::Normal);
        let h = profile(Difficulty::Hard);

        assert_eq!(p.scale_mob_damage(10), 0);
        assert_eq!(e.scale_mob_damage(4), 2);
        assert_eq!(e.scale_mob_damage(1), 1);
        assert_eq!(n.scale_mob_damage(4), 4);
        assert_eq!(h.scale_mob_damage(4), 6);
        assert_eq!(h.scale_mob_damage(0), 0);

        assert_eq!(p.regional_difficulty_permille(180_000_000, 3_600_000, 7), 0);
        let e_reg = e.regional_difficulty_permille(0, 0, 0);
        let h_reg = h.regional_difficulty_permille(180_000_000, 3_600_000, 7);
        assert!(e_reg < n.regional_difficulty_permille(0, 0, 0));
        assert_eq!(h_reg, 1_000);

        assert!(e.gear_chance_at(e_reg) < h.gear_chance_at(h_reg));
        assert_eq!(p.gear_chance_at(1_000), 0);

        assert_eq!(
            (e.starve_floor_hp, n.starve_floor_hp, h.starve_floor_hp),
            (10, 1, 0)
        );
        assert!(!e.poison_lethal && !n.poison_lethal && h.poison_lethal);
        assert!(!e.lightning_lethal && n.lightning_lethal && h.lightning_lethal);
        assert!(e.lightning_damage < n.lightning_damage && n.lightning_damage < h.lightning_damage);
    }
}
