//! 铜箱（4 档氧化 + 涂蜡）、雕瓜、陷阱箱、金块与铜傀儡雕像的常量及方块登记。
//!
//! 独立于工业铜箍箱 `base:chest_copper`，追加在方块注册表末尾以免改动既有编号。

use mw_world::{Aabb, BlockId, BlockRegistry, HarvestReq, Registry, TextureLayout, ToolKind};

/// 铜质自动分拣傀儡的实体种类名。
pub const COPPER_GOLEM_KIND: &str = "base:copper_golem";
/// 雕瓜方块名；放在 `base:copper_block` 上方时召唤铜傀儡。
pub const CARVED_PUMPKIN_BLOCK: &str = "base:carved_pumpkin";
/// 陷阱箱方块名；与普通箱子同为铜傀儡投递目标。
pub const TRAPPED_CHEST_BLOCK: &str = "base:trapped_chest";
/// 金储块方块名（9 金锭压成 1 金块）。
pub const GOLD_BLOCK: &str = "base:gold_block";
/// 铜储块方块名（召唤底座）。
pub const COPPER_BLOCK: &str = "base:copper_block";

/// 未涂蜡的 4 档铜箱（0 洁净、1 斑驳、2 锈蚀、3 氧化）。
pub const COPPER_CHEST_UNWAXED: [&str; 4] = [
    "base:copper_chest",
    "base:copper_chest_exposed",
    "base:copper_chest_weathered",
    "base:copper_chest_oxidized",
];

/// 涂蜡的 4 档铜箱。
pub const COPPER_CHEST_WAXED: [&str; 4] = [
    "base:waxed_copper_chest",
    "base:waxed_copper_chest_exposed",
    "base:waxed_copper_chest_weathered",
    "base:waxed_copper_chest_oxidized",
];

/// 未涂蜡的 4 档铜傀儡雕像。
pub const COPPER_STATUE_UNWAXED: [&str; 4] = [
    "base:copper_golem_statue",
    "base:copper_golem_statue_exposed",
    "base:copper_golem_statue_weathered",
    "base:copper_golem_statue_oxidized",
];

/// 涂蜡的 4 档铜傀儡雕像。
pub const COPPER_STATUE_WAXED: [&str; 4] = [
    "base:waxed_copper_golem_statue",
    "base:waxed_copper_golem_statue_exposed",
    "base:waxed_copper_golem_statue_weathered",
    "base:waxed_copper_golem_statue_oxidized",
];

/// 返回铜箱的 `(氧化阶段 0..=3, 是否涂蜡)`。
pub fn copper_chest_state(name: &str) -> Option<(u8, bool)> {
    if let Some(i) = COPPER_CHEST_UNWAXED.iter().position(|n| *n == name) {
        return Some((i as u8, false));
    }
    COPPER_CHEST_WAXED
        .iter()
        .position(|n| *n == name)
        .map(|i| (i as u8, true))
}

/// 按 `(氧化阶段 0..=3, 是否涂蜡)` 返回铜箱方块名。
pub fn copper_chest_name(stage: u8, waxed: bool) -> &'static str {
    let idx = usize::from(stage.min(3));
    if waxed {
        COPPER_CHEST_WAXED[idx]
    } else {
        COPPER_CHEST_UNWAXED[idx]
    }
}

/// 是否为 8 种铜箱之一。
pub fn is_copper_chest(name: &str) -> bool {
    copper_chest_state(name).is_some()
}

/// 是否为铜傀儡投递目标箱（普通箱或陷阱箱）。
pub fn is_sort_target_chest(name: &str) -> bool {
    matches!(name, "base:chest" | TRAPPED_CHEST_BLOCK)
}

/// 返回铜傀儡雕像的 `(氧化阶段 0..=3, 是否涂蜡)`。
pub fn copper_statue_state(name: &str) -> Option<(u8, bool)> {
    if let Some(i) = COPPER_STATUE_UNWAXED.iter().position(|n| *n == name) {
        return Some((i as u8, false));
    }
    COPPER_STATUE_WAXED
        .iter()
        .position(|n| *n == name)
        .map(|i| (i as u8, true))
}

/// 按 `(氧化阶段 0..=3, 是否涂蜡)` 返回铜傀儡雕像方块名。
pub fn copper_statue_name(stage: u8, waxed: bool) -> &'static str {
    let idx = usize::from(stage.min(3));
    if waxed {
        COPPER_STATUE_WAXED[idx]
    } else {
        COPPER_STATUE_UNWAXED[idx]
    }
}

/// 是否为可用作涂蜡材料的物品键。
pub fn is_wax_item(key: &str) -> bool {
    matches!(key, "honeycomb" | "specialty_wax_berry" | "beeswax")
}

/// 登记金块、雕瓜、陷阱箱、8 种铜箱与 8 种铜傀儡雕像；已登记的跳过，不扰动旧编号。
pub fn register_copper_golem_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut ids = Vec::new();
    if reg.lookup(GOLD_BLOCK).is_none() {
        let mut def = reg.texture_slots().solid(GOLD_BLOCK, TextureLayout::Cube)?;
        def.break_ms = 1500;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        ids.push(reg.register(def)?);
    }
    for name in [CARVED_PUMPKIN_BLOCK, TRAPPED_CHEST_BLOCK] {
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = reg.texture_slots().solid(name, TextureLayout::Faced)?;
        def.break_ms = 900;
        def.usable = name == TRAPPED_CHEST_BLOCK;
        ids.push(reg.register(def)?);
    }
    for name in COPPER_CHEST_UNWAXED.iter().chain(COPPER_CHEST_WAXED.iter()) {
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = reg.texture_slots().solid(name, TextureLayout::Faced)?;
        def.break_ms = 900;
        def.usable = true;
        ids.push(reg.register(def)?);
    }
    let statue_box = Aabb::new([6, 0, 6], [26, 28, 26]);
    for name in COPPER_STATUE_UNWAXED
        .iter()
        .chain(COPPER_STATUE_WAXED.iter())
    {
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = reg.texture_slots().solid(name, TextureLayout::Faced)?;
        def.opaque = false;
        def.shape = reg.intern_shape(vec![statue_box]);
        def.break_ms = 900;
        def.usable = true;
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}

/// 本主题补登记的物品（见 `themes::tool_group`）。
pub(crate) const TOOL_GROUP: &[&str] = &[
    "gold_nugget",
    "gold_ingot",
    "gold_block",
    "honeycomb",
    "carved_pumpkin",
    "copper_chest",
    "copper_chest_exposed",
    "copper_chest_weathered",
    "copper_chest_oxidized",
    "waxed_copper_chest",
    "waxed_copper_chest_exposed",
    "waxed_copper_chest_weathered",
    "waxed_copper_chest_oxidized",
    "copper_golem_statue",
    "copper_golem_statue_exposed",
    "copper_golem_statue_weathered",
    "copper_golem_statue_oxidized",
    "waxed_copper_golem_statue",
    "waxed_copper_golem_statue_exposed",
    "waxed_copper_golem_statue_weathered",
    "waxed_copper_golem_statue_oxidized",
];
