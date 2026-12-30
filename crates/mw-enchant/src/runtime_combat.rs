//! 武器、专项防护、经验修补与掠夺的纯整数运行期换算函数。

use crate::modifiers::WeaponEnchantMod;
use crate::rng::SplitMix64;
use crate::runtime::OVERHEAT_SPEED_PERMILLE;

/// 护甲专项防护匹配的伤害类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WardKind {
    /// 火焰/熔岩。
    Fire,
    /// 爆炸。
    Blast,
    /// 弹射物。
    Projectile,
}

/// 每级专项防护的减伤千分比（封顶 `800‰`）。
pub const WARD_PER_LEVEL_PERMILLE: u16 = 160;
/// 专项防护最大减伤千分比。
pub const WARD_MAX_PERMILLE: u16 = 800;
/// 剑类满蓄力基础横扫伤害比例（千分比）。
pub const BASE_SWEEP_PERMILLE: u16 = 300;
/// 每点历练修补的耐久点数。
pub const MEND_WEAR_PER_XP: u64 = 2;

/// 按专项防护等级（`fire_ward` / `blast_ward` / `projectile_ward`）计算减免后的整数伤害。
pub fn ward_damage_after(raw: u32, fire_lv: u8, blast_lv: u8, proj_lv: u8, kind: WardKind) -> u32 {
    if raw == 0 {
        return 0;
    }
    let lv = match kind {
        WardKind::Fire => fire_lv,
        WardKind::Blast => blast_lv,
        WardKind::Projectile => proj_lv,
    };
    let red = (u16::from(lv).saturating_mul(WARD_PER_LEVEL_PERMILLE)).min(WARD_MAX_PERMILLE);
    let keep = 1_000u64.saturating_sub(u64::from(red));
    ((u64::from(raw) * keep) / 1_000).max(1) as u32
}

/// 含 `aqua_dig`（潮涌速掘）的生效采掘速度倍率（千分比，下限 `100‰`）。
pub fn effective_mine_speed_with_aqua_dig(
    base_bonus: i32,
    overheated: bool,
    underwater: bool,
    aqua_breath_level: u8,
    aqua_dig: bool,
) -> i32 {
    let mut mult = if overheated {
        OVERHEAT_SPEED_PERMILLE
    } else {
        1_000i32.saturating_add(base_bonus)
    };
    if underwater && !aqua_dig {
        let water_mult = if aqua_breath_level > 0 { 750 } else { 500 };
        mult = mult.saturating_mul(water_mult) / 1_000;
    }
    mult.max(100)
}

/// 按武器词条计算近战命中最终基础伤害（纯整数，保留 `base == 0` 为 `0`）。
pub fn weapon_damage_with_enchants(
    base: u32,
    mod_: &WeaponEnchantMod,
    fall_blocks: u32,
    target_wet: bool,
) -> u32 {
    if base == 0 {
        return 0;
    }
    let mult = 1_000i128
        .saturating_add(i128::from(mod_.damage_bonus_permille))
        .max(100);
    let mut dmg = ((i128::from(base) * mult + 500) / 1_000).clamp(1, i128::from(u32::MAX)) as u32;
    if mod_.density_level > 0 && fall_blocks > 0 {
        // 每下落 1 格按重坠压迫等级附加 1 点整数伤害（上限 40 点防止溢出）。
        let bonus = fall_blocks
            .saturating_mul(u32::from(mod_.density_level))
            .min(40);
        dmg = dmg.saturating_add(bonus);
    }
    if mod_.impale_level > 0 && target_wet {
        // 渊潮穿刺对潮湿或水中目标每级额外 +2 伤害。
        dmg = dmg.saturating_add(u32::from(mod_.impale_level).saturating_mul(2));
    }
    dmg
}

/// 计算剑类满蓄力横扫伤害千分比：未带 `arc_sweep` 时采用基础 `300‰`，上限 `1000‰`。
pub const fn sweep_damage_permille(arc_sweep_permille: u16) -> u16 {
    if arc_sweep_permille > 1_000 {
        1_000
    } else if arc_sweep_permille > BASE_SWEEP_PERMILLE {
        arc_sweep_permille
    } else {
        BASE_SWEEP_PERMILLE
    }
}

/// 计算 `mending_xp` 吸收 `xp_amount` 点历练可修复的耐久点数。
pub const fn xp_mend_repair(xp_amount: u64) -> u32 {
    let repaired = xp_amount.saturating_mul(MEND_WEAR_PER_XP);
    if repaired > u32::MAX as u64 {
        u32::MAX
    } else {
        repaired as u32
    }
}

/// 按 `quick_draw` 等级计算弩装填时间（每级缩短 `200‰`，下限 `min(250, base_ms)` ms）。
pub fn crossbow_reload_ms(base_ms: u32, quick_draw_level: u8) -> u32 {
    let red = u32::from(quick_draw_level.min(3)).saturating_mul(200);
    let keep = 1_000u64.saturating_sub(u64::from(red));
    let floor = base_ms.min(250);
    ((u64::from(base_ms) * keep) / 1_000).max(u64::from(floor)) as u32
}

/// 基于 `(world_seed, actor_id, loot_level)` 的确定性掠夺额外掉落数量。
pub fn plunder_extra_drops(world_seed: u64, actor_id: u64, loot_level: u8) -> u32 {
    if loot_level == 0 {
        return 0;
    }
    let mut rng = SplitMix64::new(world_seed ^ actor_id.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    (rng.next_u64() % (u64::from(loot_level) + 1)) as u32
}
