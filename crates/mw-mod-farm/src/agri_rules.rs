//! 后期农牧规则接线层：温室阵列、作物杂交、基质物种、野生植物、后期种子、只读图鉴与零散规则。
//!
//! 本模块仅转发并校验 `mw_crops` 中已确定的纯规则（整数游戏毫秒、`Coord` 世界坐标）。
//! 待定设计项（见父单 #4378 与 #1608：温室树槽数量、固氮菌接流体管、蜂巢定位器、
//! 嫁接刀、树脂树进育种）在此保持未拍板状态，不凭空填入未确认数值。

use crate::Pos;
pub use mw_crops::bio_cls_rule_later::{
    food_tooltip, hunger_status, meal_class, nutrient_panel, recipe_view, Atlas as RecipeAtlas,
    Filter, FoodTooltip, HungerStatus, MealClass, PanelRow, RecipeRow, SortKey, Tried,
};
pub use mw_crops::bio_cls_seed_later::{
    plant_bag as plant_later_bag, seed_bag as later_seed_bag,
    seed_bag_from_item as later_seed_bag_from_item, seed_sources as later_seed_sources,
    SeedBag as LaterSeedBag, SeedSource, SEED_KEYS as LATER_SEED_KEYS,
};
pub use mw_crops::bio_crop_crossing::{
    cross_checks_between, fertilize, is_moist, maturity_ms, seed_crop, tender_energy_milli,
    StickKind, CROSS_CHECK_MS, MIN_MATURE_NEIGHBORS, NUTRIENT_CAP, QUARTER_FERTILIZER_NUTRIENT,
    RAIN_WET_PERCENT, TENDER_POWER_PER_S, TENDER_RADIUS, WATER_HEIGHT, WATER_RADIUS,
};
pub use mw_crops::bio_greenhouse_array::{
    merge_plants as merge_slot_plants, module_max_shift, port_allows, shell_tier, slot_count,
    stage_water_micro, Flow, PortKind, BASE_POWER_W, MAX_PLANTS, SHIFT_POWER_W, SLOT_POWER_W,
    T3_SLOTS, T4_SLOTS, WATER_MICRO_PER_PLANT,
};
pub use mw_crops::bio_misc::{
    atlas_cell, distinct_dishes, nutrient_effects, probe_bands, scanner_reads, variety_effects,
    variety_tier, AtlasCell, Effects, NUTRIENT_MIN, VARIETY_WINDOW,
};
pub use mw_crops::bio_misc_later::{
    churn, fertilizer_from_fluid, icebox_use, protein_for_biomass, strain_output, swine_cull,
    PlantError, TreeSlot, TreeSlotKind, TreeYield, PROTEIN_BIOMASS_PCT, SWINE_CULL,
    TREE_SLOT_PLANTS,
};
pub use mw_crops::bio_themed_species::{
    comb_cycle as ore_comb_cycle, find_species as find_ore_species, ore_crop_def, OreSpecies,
    COMB_RATE_MILLI as ORE_COMB_RATE_MILLI, FINES_CAP_ITEMS, ORE_SPECIES,
};
pub use mw_crops::bio_wild_flora::{
    boil_glue, braid_rope, transplant as transplant_wild, wild_def, SeedBag as WildSeedBag,
    WildKind, BERRY_PER_PICK, BERRY_REGEN_MS, FIBER_CROP_WINDOW, FIBER_PER_CUT, FIBER_PER_ROPE,
    FIBER_REGEN_MS, RESIN_PER_GLUE,
};

/// 温室阵列只读规格与功耗读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GreenhouseArraySpec {
    /// 控制器档位（3 或 4）。
    pub tier: u8,
    /// 外壳等级（与控制器档位一致）。
    pub shell_tier: u8,
    /// 总种植槽数（3 档 8 槽，4 档 32 槽）。
    pub total_slots: usize,
    /// 气候温度与湿度各自的最大平移档数。
    pub max_shift: u8,
    /// 已种植槽数。
    pub planted_slots: usize,
    /// 温度与湿度平移绝对值之和。
    pub shift_steps: u32,
    /// 按阵列公式计算的每秒功耗点数。
    pub power_w: u32,
}

/// 根据控制器档位、已种槽数与气候平移档数和计算温室阵列规格。
pub fn greenhouse_array_spec(
    tier: u8,
    planted_slots: usize,
    shift_steps: u32,
) -> Option<GreenhouseArraySpec> {
    let total_slots = slot_count(tier)?;
    let max_shift = mw_crops::bio_greenhouse_array::max_shift(tier)?;
    let shell_tier = shell_tier(tier)?;
    Some(GreenhouseArraySpec {
        tier,
        shell_tier,
        total_slots,
        max_shift,
        planted_slots,
        shift_steps,
        power_w: mw_crops::bio_greenhouse_array::power_w(planted_slots, shift_steps),
    })
}

impl crate::FarmSnapshot {
    /// 以只读方式导出当前温室阵列规格与功耗。
    pub fn array_spec(&self) -> Option<GreenhouseArraySpec> {
        let shift_steps =
            u32::from(self.shift.0.unsigned_abs()) + u32::from(self.shift.1.unsigned_abs());
        greenhouse_array_spec(self.tier, self.slots.len(), shift_steps)
    }
}

/// 计算两个世界坐标（`Coord`）在任一轴上的有符号差值（若超出 `i32` 范围则返回 `None`）。
fn delta_i32(origin: Pos, target: Pos) -> Option<(i32, i32, i32)> {
    let dx = i32::try_from(target.x.checked_sub(origin.x)?).ok()?;
    let dy = i32::try_from(target.y.checked_sub(origin.y)?).ok()?;
    let dz = i32::try_from(target.z.checked_sub(origin.z)?).ok()?;
    Some((dx, dy, dz))
}

/// 判断 `water` 位置的水源是否在 `farmland` 的湿润范围内（水平 4 格、高差 1 格）。
pub fn water_in_range_pos(farmland: Pos, water: Pos) -> bool {
    delta_i32(farmland, water)
        .is_some_and(|(dx, dy, dz)| mw_crops::bio_crop_crossing::water_in_range(dx, dy, dz))
}

/// 判断 `target` 位置是否在 `tender` 照料器作用范围内（切比雪夫半径 4 格）。
pub fn tender_covers_pos(tender: Pos, target: Pos) -> bool {
    delta_i32(tender, target)
        .is_some_and(|(dx, dy, dz)| mw_crops::bio_crop_crossing::tender_covers(dx, dy, dz))
}

/// 判断给定作物标识所需的矿块基质是否与正下方第二格方块匹配。
/// 非基质作物直接返回 `true`。
pub fn ore_substrate_matches(crop_id: &str, below2: Option<&str>) -> bool {
    let normalized = crop_id.strip_prefix("base:crop_").unwrap_or(crop_id);
    let full = if crop_id.starts_with("base:crop_") {
        crop_id.to_owned()
    } else {
        format!("base:crop_{normalized}")
    };
    match find_ore_species(&full) {
        Some(sp) => below2 == Some(sp.ore_block),
        None => true,
    }
}

/// 待定设计清单（来自 #1608 与 #4378），本模块未越权设定具体数值。
pub const DEFERRED_DESIGN_ITEMS: &[&str] = &[
    "温室树槽数量",
    "固氮菌接流体管",
    "蜂巢定位器",
    "嫁接刀",
    "树脂树进育种",
];
