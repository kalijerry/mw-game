//! 工具铭刻采掘规则辅助（单机与服务端共用，纯整数）。
//!
//! 覆盖：`auto_smelt` 熔炉配方查表、`silk_shape` 原方块判定、`vein_chain` 目标筛选、
//! `fortune_ore` + `curse_greed` 额外产出与历练加成、`ArtisanBeat` 统一磨损、
//! `unbreaking` 确定性免耗与 `MoltenMagnet` 共鸣免耗。

use mw_enchant::{
    fortune_bonus_count, has_synergy, unbreaking_skips_wear, EnchantData, SynergyId, ToolEnchantMod,
};
use mw_items::{ItemRegistry, Kind, RecipeRegistry};
use mw_world::Coord;

/// 判定方块名是否为 `vein_chain` 连锁采掘目标（矿石或原木）。
pub fn is_vein_target(raw_block_name: &str) -> bool {
    let base = mw_enchant::normalize_block_base(raw_block_name);
    base.starts_with("ore_") || base.starts_with("log_") || base.ends_with("_log")
}

/// 判定方块名是否适用于 `silk_shape` 精准塑形保留原方块形态（矿石、冰、玻璃、草皮等）。
pub fn is_silk_target(raw_block_name: &str) -> bool {
    let base = mw_enchant::normalize_block_base(raw_block_name);
    base.starts_with("ore_")
        || base.contains("ice")
        || base.contains("glass")
        || base == "grass"
        || base == "grass_block"
        || base == "turf"
        || base == "moss_stone"
}

/// 查询底座熔炉配方表，将单输入掉落物品键换算为 `auto_smelt` 成品键。
///
/// 无对应单输入熔炉配方时返回 `None`，调用方保持原掉落物不变。
pub fn smelt_output(
    recipes: &RecipeRegistry,
    reg: &ItemRegistry,
    item_key: &str,
) -> Option<String> {
    let base = item_key.strip_prefix("base:").unwrap_or(item_key);
    let item_id = reg.id(base)?;
    recipes.at_station("furnace").find_map(|r| {
        if let Kind::Process { inputs, .. } = &r.kind {
            if inputs.len() == 1 && inputs[0].item == item_id && inputs[0].count == 1 {
                return Some(reg.get(r.output.item).key.clone());
            }
        }
        None
    })
}

/// 按工具铭刻计算本轮破坏动作应扣除的基础耐久点数。
///
/// - 激活 `ArtisanBeat` 共鸣且一次施工超过 1 格时，统一仅计 `2` 点基础磨损；
/// - `MoltenMagnet` 共鸣每第 6 次触发免除 `1` 点磨损；
/// - `unbreaking` 按 `(world_seed, wear)` 确定性哈希逐点判定免耗。
pub fn tool_wear_for_break(
    tool_mod: &ToolEnchantMod,
    raw_data: Option<&EnchantData>,
    blocks_broken: usize,
    world_seed: u64,
    current_wear: u32,
    molten_free: bool,
) -> u32 {
    if blocks_broken == 0 {
        return 0;
    }
    let mut base = if blocks_broken > 1 && has_synergy(&tool_mod.synergies, SynergyId::ArtisanBeat)
    {
        2u32
    } else {
        blocks_broken as u32
    };
    if molten_free && base > 0 && has_synergy(&tool_mod.synergies, SynergyId::MoltenMagnet) {
        base = base.saturating_sub(1);
    }
    let unbreaking_lv = raw_data.and_then(|d| d.level_of("unbreaking")).unwrap_or(0);
    if unbreaking_lv == 0 {
        return base;
    }
    let mut total = 0u32;
    for i in 0..base {
        if !unbreaking_skips_wear(world_seed, current_wear.saturating_add(i), unbreaking_lv) {
            total += 1;
        }
    }
    total
}

/// 计算天然矿石在 `fortune_ore` 与 `curse_greed` 加成下的额外产出件数。
pub fn ore_fortune_bonus(
    world_seed: u64,
    pos: [Coord; 3],
    raw_block_name: &str,
    raw_data: Option<&EnchantData>,
) -> u32 {
    if !super::xp::is_ore_block(raw_block_name) {
        return 0;
    }
    let Some(data) = raw_data else {
        return 0;
    };
    let fortune_lv = data.level_of("fortune_ore").unwrap_or(0);
    let has_greed = data.contains("curse_greed");
    fortune_bonus_count(world_seed, pos.map(i64::from), fortune_lv, has_greed)
}

/// 对采掘历练应用 `curse_greed` 的 `+250‰` 额外加成。
pub fn greed_xp_bonus(base_xp: u64, tool_mod: &ToolEnchantMod) -> u64 {
    if base_xp == 0 || tool_mod.greed_xp_bonus_permille == 0 {
        return base_xp;
    }
    base_xp
        .saturating_add(base_xp.saturating_mul(u64::from(tool_mod.greed_xp_bonus_permille)) / 1_000)
}
