//! 铭刻附魔在工具与护甲穿戴层的只读汇总（衔接 `mw-enchant` 与 #2732 护甲系统）。
//!
//! 本模块保持纯整数运算，不写入 `ItemData`，支持 `curse_unstable` 200‰/500‰ 迟滞判定
//! 及跨部位护甲共鸣（`WindGlide`、`ThornShock`）。

use crate::armor::{ArmorStats, ARMOR_KINDS};
use crate::item::{ItemRegistry, ItemStack};
use crate::player::PlayerInv;
use mw_enchant::{
    active_synergies_across, has_synergy, is_enchant_active, summarize_armor, summarize_tool,
    summarize_weapon, ArmorEnchantMod, EnchantData, SynergyId, ToolEnchantMod, WeaponEnchantMod,
};

/// 装备的当前剩余耐久千分比（非耐久物品返回 `1000`）。
pub fn durability_permille(reg: &ItemRegistry, stack: ItemStack) -> u16 {
    let pair = reg
        .tool_durability(stack)
        .or_else(|| reg.armor_durability(stack));
    let Some((cur, max)) = pair else {
        return 1_000;
    };
    if max == 0 {
        return 0;
    }
    ((u64::from(cur) * 1_000) / u64::from(max)).min(1_000) as u16
}

/// 判断单个物品堆当前是否携带激活中的 `soul_anchor`（灵魂绑定）。
///
/// 若物品同时带 `curse_unstable` 且剩余耐久低于 `200‰`，按规则暂停生效。
pub fn is_soul_anchored(reg: &ItemRegistry, stack: ItemStack, was_suspended: bool) -> bool {
    let Ok(Some(data)) = reg.enchant_data(stack) else {
        return false;
    };
    if data.version != mw_enchant::ENCH_VERSION || !data.contains("soul_anchor") {
        return false;
    }
    let has_unstable = data.contains("curse_unstable");
    is_enchant_active(durability_permille(reg, stack), was_suspended, has_unstable)
}

/// 四件在身护甲联合汇总后的附魔效果（含跨部位共鸣）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CombinedArmorEnchant {
    /// 额外护甲值（`ward_shell` + `curse_heavy`）。
    pub armor_bonus: u16,
    /// 额外击退抗性（千分比，已夹紧至 `0..=1000`）。
    pub knockback_resistance_permille: u16,
    /// 移动速度加成（千分比）。
    pub move_speed_permille: i32,
    /// 跳跃初速度偏移（千分比，`curse_heavy` 为 `-120`）。
    pub jump_permille: i32,
    /// 是否穿戴了激活中的 `curse_heavy`（水下沉降加快）。
    pub heavy_active: bool,
    /// 坠落伤害减免（千分比，封顶 `1000`）。
    pub fall_reduction_permille: u16,
    /// 踏水凝冰最大半径（格）。
    pub frost_radius: u8,
    /// 踏熔凝石最大半径（格，`magma_walk` 等级）。
    pub magma_radius: u8,
    /// 踏熔接触熔岩减伤（千分比；`FrostMagma` 共鸣为 `1000` 免疫）。
    pub magma_reduction_permille: u16,
    /// 反震护盾最小冷却毫秒（0 表示未启用）。
    pub shock_cooldown_ms: u32,
    /// 荆棘反伤总点数。
    pub thorn_damage: u8,
    /// 水下屏息延长（千分比）。
    pub breath_bonus_permille: u16,
    /// 激活中的 `aqua_breath` 最高等级（0 表示未启用）。
    pub aqua_breath_level: u8,
    /// 深潜疾游最高等级（0..=3）。
    pub deep_strider_level: u8,
    /// 是否激活 `aqua_dig`（潮涌速掘）。
    pub aqua_dig: bool,
    /// 魂径疾行最高等级（0..=3）。
    pub soul_runner_level: u8,
    /// 静步潜行最高等级（0..=3）。
    pub swift_sneak_level: u8,
    /// 烈焰专项防护总等级（取已穿戴最大值，0..=4）。
    pub fire_ward_level: u8,
    /// 爆震专项防护总等级（取已穿戴最大值，0..=4）。
    pub blast_ward_level: u8,
    /// 弹幕专项防护总等级（取已穿戴最大值，0..=4）。
    pub projectile_ward_level: u8,
    /// 任意在身护甲是否携带激活中的 `mending_xp`。
    pub mending_xp: bool,
    /// 护甲侧最大磁吸半径（格）。
    pub magnet_radius: u8,
    /// 各护甲槽位当前的 `unbreaking` 等级。
    pub unbreaking_levels: [u8; 4],
    /// 各护甲槽位是否携带 `curse_unstable`。
    pub has_unstable: [bool; 4],
    /// 各护甲槽位当前是否处于激活态。
    pub active: [bool; 4],
    /// 是否激活 `FrostMagma`（霜焰步法）共鸣。
    pub frost_magma: bool,
    /// 是否激活 `WindGlide`（借风滑翔）共鸣。
    pub wind_glide: bool,
    /// 是否激活 `ThornShock`（荆棘震荡）共鸣。
    pub thorn_shock: bool,
    /// 全部激活的共鸣列表。
    pub synergies: Vec<SynergyId>,
}

/// 读取工具堆叠的铭刻效果及激活状态。
///
/// 返回 `(汇总效果, 是否携带易散铭印, 当前是否激活, 原始词条数据)`。
pub fn tool_enchant_state(
    reg: &ItemRegistry,
    stack: ItemStack,
    was_suspended: bool,
) -> (ToolEnchantMod, bool, bool, Option<EnchantData>) {
    let Ok(Some(data)) = reg.enchant_data(stack) else {
        return (ToolEnchantMod::default(), false, false, None);
    };
    let has_unstable = data.contains("curse_unstable");
    let active = is_enchant_active(durability_permille(reg, stack), was_suspended, has_unstable);
    let summary = if active {
        summarize_tool(&data)
    } else {
        ToolEnchantMod::default()
    };
    (summary, has_unstable, active, Some(data))
}

/// 读取武器堆叠的铭刻效果及激活状态。
///
/// 返回 `(汇总效果, 是否携带易散铭印, 当前是否激活, 原始词条数据)`。
pub fn weapon_enchant_state(
    reg: &ItemRegistry,
    stack: ItemStack,
    was_suspended: bool,
) -> (WeaponEnchantMod, bool, bool, Option<EnchantData>) {
    let Ok(Some(data)) = reg.enchant_data(stack) else {
        return (WeaponEnchantMod::default(), false, false, None);
    };
    let has_unstable = data.contains("curse_unstable");
    let active = is_enchant_active(durability_permille(reg, stack), was_suspended, has_unstable);
    let summary = if active {
        summarize_weapon(&data)
    } else {
        WeaponEnchantMod::default()
    };
    (summary, has_unstable, active, Some(data))
}

impl PlayerInv {
    /// 汇总四件在身护甲的附魔效果（含跨部位共鸣与 `curse_unstable` 迟滞判定）。
    pub fn armor_enchant_summary(
        &self,
        reg: &ItemRegistry,
        suspended: [bool; 4],
    ) -> CombinedArmorEnchant {
        let mut out = CombinedArmorEnchant::default();
        let mut active_entries: Vec<Vec<mw_enchant::EnchantEntry>> = Vec::new();
        for (slot, stack_opt) in self.armor.slots().iter().enumerate().take(4) {
            let Some(stack) = *stack_opt else {
                continue;
            };
            let Some(spec) = reg.get(stack.item).armor else {
                continue;
            };
            if ARMOR_KINDS.get(slot) != Some(&spec.slot) {
                continue;
            }
            let Ok(Some(data)) = reg.enchant_data(stack) else {
                out.active[slot] = true;
                continue;
            };
            if data.version != mw_enchant::ENCH_VERSION {
                continue;
            }
            let unstable = data.contains("curse_unstable");
            out.has_unstable[slot] = unstable;
            let active = is_enchant_active(
                durability_permille(reg, stack),
                suspended.get(slot).copied().unwrap_or(false),
                unstable,
            );
            out.active[slot] = active;
            if !active {
                continue;
            }
            let m: ArmorEnchantMod = summarize_armor(&data);
            out.armor_bonus = out.armor_bonus.saturating_add(m.armor_bonus);
            out.knockback_resistance_permille = out
                .knockback_resistance_permille
                .saturating_add(m.knockback_resistance_permille)
                .min(1_000);
            out.move_speed_permille = out
                .move_speed_permille
                .saturating_add(m.move_speed_permille);
            if data.contains("curse_heavy") {
                out.heavy_active = true;
                out.jump_permille = -120;
            }
            out.fall_reduction_permille = out
                .fall_reduction_permille
                .saturating_add(m.fall_reduction_permille)
                .min(1_000);
            out.frost_radius = out.frost_radius.max(m.frost_radius);
            if let Some(lv) = data.level_of("magma_walk") {
                out.magma_radius = out.magma_radius.max(lv);
            }
            out.magma_reduction_permille =
                out.magma_reduction_permille.max(m.magma_reduction_permille);
            if m.shock_cooldown_ms > 0 {
                out.shock_cooldown_ms = if out.shock_cooldown_ms == 0 {
                    m.shock_cooldown_ms
                } else {
                    out.shock_cooldown_ms.min(m.shock_cooldown_ms)
                };
            }
            out.thorn_damage = out.thorn_damage.saturating_add(m.thorn_damage);
            out.breath_bonus_permille = out
                .breath_bonus_permille
                .saturating_add(m.breath_bonus_permille);
            if let Some(lv) = data.level_of("aqua_breath") {
                out.aqua_breath_level = out.aqua_breath_level.max(lv);
            }
            out.deep_strider_level = out.deep_strider_level.max(m.deep_strider_level);
            out.aqua_dig |= m.aqua_dig;
            out.soul_runner_level = out.soul_runner_level.max(m.soul_runner_level);
            out.swift_sneak_level = out.swift_sneak_level.max(m.swift_sneak_level);
            out.fire_ward_level = out.fire_ward_level.max(m.fire_ward_level);
            out.blast_ward_level = out.blast_ward_level.max(m.blast_ward_level);
            out.projectile_ward_level = out.projectile_ward_level.max(m.projectile_ward_level);
            out.mending_xp |= m.mending_xp;
            out.magnet_radius = out.magnet_radius.max(m.magnet_radius);
            out.unbreaking_levels[slot] = data.level_of("unbreaking").unwrap_or(0);
            active_entries.push(data.entries);
        }
        let slices: Vec<&[mw_enchant::EnchantEntry]> =
            active_entries.iter().map(Vec::as_slice).collect();
        let synergies = active_synergies_across(&slices);
        out.frost_magma = has_synergy(&synergies, SynergyId::FrostMagma);
        out.wind_glide = has_synergy(&synergies, SynergyId::WindGlide);
        out.thorn_shock = has_synergy(&synergies, SynergyId::ThornShock);
        if out.frost_magma {
            out.magma_reduction_permille = 1_000;
        }
        out.synergies = synergies;
        out
    }

    /// 汇总穿戴护甲的防御属性（含 `ward_shell` 与 `curse_heavy` 附魔加成）。
    pub fn armor_stats_enchanted(&self, reg: &ItemRegistry, suspended: [bool; 4]) -> ArmorStats {
        let mut stats = self.armor_stats(reg);
        let ench = self.armor_enchant_summary(reg, suspended);
        stats.defense = stats.defense.saturating_add(u32::from(ench.armor_bonus));
        stats.knockback_resistance_permille = stats
            .knockback_resistance_permille
            .saturating_add(ench.knockback_resistance_permille)
            .min(1_000);
        stats
    }

    /// 计算当前手持工具与穿戴护甲提供的最大磁吸半径（格）。
    pub fn max_magnet_radius(
        &self,
        reg: &ItemRegistry,
        tool_suspended: bool,
        armor_suspended: [bool; 4],
    ) -> u8 {
        let mut r = self
            .armor_enchant_summary(reg, armor_suspended)
            .magnet_radius;
        if let Some(held) = self.held() {
            let (m, _, _, _) = tool_enchant_state(reg, held, tool_suspended);
            r = r.max(m.magnet_radius);
        }
        // 吸取戒指和吸附护符。
        let worn = self.loadout(reg).pull_radius();
        r.max(u8::try_from(worn).unwrap_or(u8::MAX))
    }
}
