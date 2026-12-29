//! 六大地下特色洞穴生态方块登记与纯玩法规则出口。
//!
//! 全部 26 项新方块按固定顺序追加于注册表末尾，不改动既有方块编号。

use mw_world::{BlockDef, BlockId, BlockRegistry, HarvestReq, Registry, ToolKind, WHITE};

pub use crate::cave_biomes_rules::{
    ancient_city_chest_loot, brittle_ice_breaks_for, brittle_ice_drop, budding_crystal_craftable,
    budding_crystal_movable, catalyst_exp_reward, dripstone_fall_damage, dripstone_land_damage,
    icicle_fall_damage, icicle_should_melt, next_crystal_stage, sulfur_pool_applies_nausea,
    sulfur_spike_damage, CRYSTAL_STAGES, ICICLE_MAX_LENGTH, ICICLE_MELT_LIGHT,
};

/// 六大洞穴生态的 26 项新增方块名称（按注册表末尾追加顺序排列）。
pub const CAVE_BIOME_BLOCKS: [&str; 26] = [
    "base:moss_layer",
    "base:azalea_bush",
    "base:spore_blossom",
    "base:glow_vine",
    "base:dripleaf",
    "base:dripstone_block",
    "base:dripstone_spike",
    "base:smooth_basalt",
    "base:calcite",
    "base:budding_crystal",
    "base:crystal_bud_1",
    "base:crystal_bud_2",
    "base:crystal_bud_3",
    "base:crystal_bud_4",
    "base:soul_shale",
    "base:chiseled_soul_shale",
    "base:echo_sensor",
    "base:echo_shrieker",
    "base:echo_catalyst",
    "base:sulfur_rock",
    "base:cinnabar",
    "base:potent_sulfur",
    "base:sulfur_spike",
    "base:icicle",
    "base:frost_cluster",
    "base:brittle_ice",
];

struct CaveBlockEntry {
    name: &'static str,
    solid: bool,
    opaque: bool,
    translucent: bool,
    break_ms: u32,
    tool: ToolKind,
    min_tier: u8,
    light: (u8, [u8; 3]),
}

const DARK: (u8, [u8; 3]) = (0, WHITE);

#[rustfmt::skip]
const SPECS: [CaveBlockEntry; 26] = [
    entry("base:moss_layer", (true, true, false), 300, ToolKind::Shovel, 0, DARK),
    entry("base:azalea_bush", (false, false, false), 200, ToolKind::Axe, 0, DARK),
    entry("base:spore_blossom", (false, false, false), 100, ToolKind::Axe, 0, (3, [0x99, 0xee, 0x88])),
    entry("base:glow_vine", (false, false, false), 150, ToolKind::Axe, 0, (10, [0xff, 0xc8, 0x55])),
    entry("base:dripleaf", (true, false, false), 200, ToolKind::Axe, 0, DARK),
    entry("base:dripstone_block", (true, true, false), 1200, ToolKind::Pickaxe, 0, DARK),
    entry("base:dripstone_spike", (true, false, false), 900, ToolKind::Pickaxe, 0, DARK),
    entry("base:smooth_basalt", (true, true, false), 1500, ToolKind::Pickaxe, 0, DARK),
    entry("base:calcite", (true, true, false), 1000, ToolKind::Pickaxe, 0, DARK),
    entry("base:budding_crystal", (true, true, false), 2200, ToolKind::Pickaxe, 1, DARK),
    entry("base:crystal_bud_1", (false, false, false), 350, ToolKind::Pickaxe, 0, (3, [0xb6, 0x78, 0xff])),
    entry("base:crystal_bud_2", (false, false, false), 400, ToolKind::Pickaxe, 0, (5, [0xc2, 0x8a, 0xff])),
    entry("base:crystal_bud_3", (false, false, false), 450, ToolKind::Pickaxe, 0, (8, [0xce, 0x9e, 0xff])),
    entry("base:crystal_bud_4", (false, false, false), 500, ToolKind::Pickaxe, 0, (12, [0xdf, 0xb8, 0xff])),
    entry("base:soul_shale", (true, true, false), 2000, ToolKind::Pickaxe, 1, DARK),
    entry("base:chiseled_soul_shale", (true, true, false), 2200, ToolKind::Pickaxe, 1, DARK),
    entry("base:echo_sensor", (true, false, false), 1500, ToolKind::Shovel, 0, (2, [0x33, 0xcc, 0xcc])),
    entry("base:echo_shrieker", (true, false, false), 1800, ToolKind::Shovel, 0, (2, [0x33, 0xcc, 0xcc])),
    entry("base:echo_catalyst", (true, true, false), 2000, ToolKind::Shovel, 0, (6, [0x33, 0xee, 0xdd])),
    entry("base:sulfur_rock", (true, true, false), 1300, ToolKind::Pickaxe, 0, DARK),
    entry("base:cinnabar", (true, true, false), 1600, ToolKind::Pickaxe, 1, DARK),
    entry("base:potent_sulfur", (true, true, false), 1400, ToolKind::Pickaxe, 1, (4, [0x99, 0xdd, 0x22])),
    entry("base:sulfur_spike", (true, false, false), 800, ToolKind::Pickaxe, 0, (3, [0xbb, 0xee, 0x44])),
    entry("base:icicle", (true, false, true), 400, ToolKind::Pickaxe, 0, DARK),
    entry("base:frost_cluster", (false, false, false), 400, ToolKind::Pickaxe, 0, (9, [0x77, 0xe8, 0xff])),
    entry("base:brittle_ice", (true, false, true), 250, ToolKind::Pickaxe, 0, DARK),
];

const fn entry(
    name: &'static str,
    vis: (bool, bool, bool),
    break_ms: u32,
    tool: ToolKind,
    min_tier: u8,
    light: (u8, [u8; 3]),
) -> CaveBlockEntry {
    CaveBlockEntry {
        name,
        solid: vis.0,
        opaque: vis.1,
        translucent: vis.2,
        break_ms,
        tool,
        min_tier,
        light,
    }
}

/// 在注册表末尾幂等追加 26 项洞穴生态方块，返回本次新增的编号。
pub fn register_cave_biome_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for spec in SPECS {
        if reg.lookup(spec.name).is_some() {
            continue;
        }
        let tex = slots
            .solid(spec.name, mw_world::TextureLayout::Cube)?
            .textures[0];
        let mut def = BlockDef::solid(spec.name, tex);
        def.solid = spec.solid;
        def.opaque = spec.opaque;
        def.translucent = spec.translucent;
        def.break_ms = spec.break_ms;
        def.harvest = Some(HarvestReq {
            kind: spec.tool,
            min_tier: spec.min_tier,
        });
        def.emission = spec.light.0;
        def.emission_color = spec.light.1;
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}
