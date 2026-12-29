//! 气动滑翔翼破损保护、维护修复与 16 色多形态烟花火箭载荷规则。
//!
//! 气动滑翔翼（`aero_glider`）穿戴于胸甲槽，耐久最低保留 `1` 点并进入破损保护态，
//! 绝不在滑翔损耗路径中被销毁。烟花火箭（1–3 档）与烟花之星共享 `firework.v1` 载荷。

mod firework;

pub use firework::{
    decode_firework, encode_firework, firework_flight_tier, payload_of_stack,
    with_firework_payload, FireworkColor, FireworkPayload, FireworkShape, FIREWORK_DATA_KEY,
    FIREWORK_ROCKET_KEYS, FIREWORK_STAR_KEY,
};

use mw_items::armor::ARMOR_WEAR_KEY;
use mw_items::enchant::unbreaking_skips_wear;
use mw_items::{ItemRegistry, ItemStack};

/// 气动滑翔翼物品键（胸甲槽装备）。
pub const AERO_GLIDER_KEY: &str = "aero_glider";
/// 气动滑翔翼合成与维护修复材料键。
pub const WING_MEMBRANE_KEY: &str = "wing_membrane";
/// 火药物品键。
pub const GUNPOWDER_KEY: &str = "gunpowder";
/// 气动滑翔翼破损保护时的最低保留耐久点数。
pub const AERO_GLIDER_MIN_DURABILITY: u32 = 1;

/// 判断该物品堆是否为气动滑翔翼。
pub fn is_aero_glider(reg: &ItemRegistry, stack: ItemStack) -> bool {
    let key = reg.get(stack.item).key.as_str();
    key.strip_prefix("base:").unwrap_or(key) == AERO_GLIDER_KEY
}

/// 判断气动滑翔翼是否已进入破损保护态（剩余耐久 `<= 1`）。
pub fn is_aero_glider_broken(reg: &ItemRegistry, stack: ItemStack) -> bool {
    if !is_aero_glider(reg, stack) {
        return false;
    }
    reg.armor_durability(stack)
        .is_some_and(|(rem, _)| rem <= AERO_GLIDER_MIN_DURABILITY)
}

/// 判断气动滑翔翼当前是否可张翼滑翔（未进入破损保护态）。
pub fn is_usable_aero_glider(reg: &ItemRegistry, stack: ItemStack) -> bool {
    is_aero_glider(reg, stack) && !is_aero_glider_broken(reg, stack)
}

/// 读取气动滑翔翼的 `unbreaking`（坚韧加固）词条等级。
pub fn aero_glider_unbreaking_level(reg: &ItemRegistry, stack: ItemStack) -> u8 {
    reg.enchant_data(stack)
        .ok()
        .flatten()
        .and_then(|d| d.level_of("unbreaking"))
        .unwrap_or(0)
}

/// 对气动滑翔翼施加滑翔损耗：支持 `unbreaking` 免耗，最低保留 `1` 点耐久不销毁物品。
pub fn wear_aero_glider(
    reg: &ItemRegistry,
    stack: ItemStack,
    amount: u32,
    world_seed: u64,
) -> ItemStack {
    let Some(spec) = reg.armor_spec(stack).filter(|_| is_aero_glider(reg, stack)) else {
        return stack;
    };
    let wear = reg.armor_wear(stack);
    let level = aero_glider_unbreaking_level(reg, stack);
    if amount == 0 || unbreaking_skips_wear(world_seed, wear, level) {
        return stack;
    }
    let max_wear = spec
        .max_durability
        .saturating_sub(AERO_GLIDER_MIN_DURABILITY);
    let next_wear = wear.saturating_add(amount).min(max_wear);
    reg.with_entry(
        stack,
        ARMOR_WEAR_KEY,
        (next_wear > 0).then(|| next_wear.to_le_bytes().to_vec()),
    )
}

/// 使用修复材料恢复气动滑翔翼耐久，每份材料恢复最大耐久的 `25%`（至少 `1` 点）。
pub fn repair_aero_glider(
    reg: &ItemRegistry,
    stack: ItemStack,
    material_units: u32,
) -> Option<ItemStack> {
    if material_units == 0 || !is_aero_glider(reg, stack) {
        return None;
    }
    let spec = reg.armor_spec(stack)?;
    let wear = reg.armor_wear(stack);
    if wear == 0 {
        return None;
    }
    let per_unit = (spec.max_durability / 4).max(1);
    let heal = per_unit.saturating_mul(material_units);
    let next_wear = wear.saturating_sub(heal);
    Some(reg.with_entry(
        stack,
        ARMOR_WEAR_KEY,
        (next_wear > 0).then(|| next_wear.to_le_bytes().to_vec()),
    ))
}

/// 直接修补气动滑翔翼 `amount` 点耐久（供修补词条维护）。
pub fn mend_aero_glider(reg: &ItemRegistry, stack: ItemStack, amount: u32) -> Option<ItemStack> {
    if amount == 0 || !is_aero_glider(reg, stack) {
        return None;
    }
    let wear = reg.armor_wear(stack);
    if wear == 0 {
        return None;
    }
    let next_wear = wear.saturating_sub(amount);
    Some(reg.with_entry(
        stack,
        ARMOR_WEAR_KEY,
        (next_wear > 0).then(|| next_wear.to_le_bytes().to_vec()),
    ))
}
