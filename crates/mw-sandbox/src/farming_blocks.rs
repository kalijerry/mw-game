//! 纯底座农耕、林木与堆肥方块登记。
//!
//! 追加在全部已有方块之后，不扰动既有方块编号；若农耕等可选包已提前登记同名方块，
//! 则自动跳过以避免重复键冲突。

use mw_world::{BlockId, BlockRegistry, HarvestReq, Registry, TextureLayout, ToolKind};

/// 耕地方块名。
pub const FARMLAND: &str = "base:farmland";
/// 堆肥桶方块名。
pub const COMPOSTER: &str = "base:composter";
/// 成熟甜瓜方块名。
pub const MELON: &str = "base:melon";
/// 成熟南瓜方块名。
pub const PUMPKIN: &str = "base:pumpkin";
/// 菌丝地表方块名。
pub const MYCELIUM: &str = "base:mycelium";
/// 苔藓块方块名。
pub const MOSS_BLOCK: &str = "base:moss_block";
/// 发光浆果垂藤（未结果）。
pub const GLOW_BERRY_VINE: &str = "base:glow_berry_vine";
/// 发光浆果垂藤（结果发光）。
pub const GLOW_BERRY_VINE_LIT: &str = "base:glow_berry_vine_lit";
/// 水生海带方块名。
pub const FLORA_KELP: &str = "base:flora_kelp";
/// 洞穴苔藓覆盖物。
pub const CAVE_MOSS: &str = "base:cave_moss";
/// 发光蘑菇。
pub const GLOW_MUSHROOM: &str = "base:glow_mushroom";
/// 洞穴晶簇。
pub const CAVE_CRYSTAL: &str = "base:cave_crystal";
/// 树干木耳（常规）。
pub const TRUNK_FUNGUS: &str = "base:trunk_fungus";
/// 树干木耳（骨粉放大）。
pub const TRUNK_FUNGUS_LARGE: &str = "base:trunk_fungus_large";
/// 已采摘野浆果丛方块名。
pub const BERRY_BUSH_PICKED: &str = "base:wild_berry_bush_picked";

/// 纯底座基础作物标识（每项对应 `base:crop_<id>_s1..s4`）。
pub const BASE_CROPS: [&str; 8] = [
    "wheat", "carrot", "potato", "beet", "pumpkin", "melon", "cane", "bamboo",
];

/// 纯底座全部 12 种基础树苗方块名。
pub const BASE_SAPLINGS: [&str; 12] = [
    "base:sapling_oak",
    "base:sapling_birch",
    "base:sapling_pine",
    "base:sapling_steam",
    "base:sapling_resin",
    "base:sapling_nut",
    "base:sapling_citrus",
    "base:sapling_maple",
    "base:sapling_giant",
    "base:sapling_fruit",
    "base:sapling_frost",
    "base:sapling_palm",
];

fn add_solid(
    reg: &mut Registry,
    name: &str,
    layout: TextureLayout,
    opaque: bool,
    usable: bool,
    break_ms: u32,
    harvest: Option<HarvestReq>,
) -> Result<Option<BlockId>, String> {
    if reg.lookup(name).is_some() {
        return Ok(None);
    }
    let mut slots = reg.texture_slots();
    let mut def = slots.solid(name, layout)?;
    if matches!(layout, TextureLayout::Faced) && name == FARMLAND {
        let [side, _, top, _, bottom, _] = def.textures;
        def.textures = [side, side, top, bottom, side, side];
    }
    def.opaque = opaque;
    def.usable = usable;
    def.break_ms = break_ms;
    def.harvest = harvest;
    reg.register(def).map(Some)
}

fn add_flora(
    reg: &mut Registry,
    name: &str,
    waving: bool,
    usable: bool,
    needs_support: bool,
    light: Option<(u8, [u8; 3])>,
    submerged: bool,
) -> Result<Option<BlockId>, String> {
    if reg.lookup(name).is_some() {
        return Ok(None);
    }
    let mut slots = reg.texture_slots();
    let mut def = slots.solid(name, TextureLayout::Cube)?;
    def.solid = false;
    def.opaque = false;
    def.waving = waving;
    def.usable = usable;
    def.needs_support = needs_support;
    def.stacks = name == FLORA_KELP;
    def.break_ms = 0;
    if let Some((level, color)) = light {
        def.emission = level;
        def.emission_color = color;
    }
    if submerged {
        if let Some(water) = reg.lookup("base:water").and_then(|id| reg.fluid(id)) {
            def.fluid = Some(water);
            def.liquid = true;
        }
    }
    reg.register(def).map(Some)
}

/// 在已有方块之后按需补齐纯底座农耕、林木与堆肥方块，返回本次新增的编号。
pub fn register_farming_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut ids = Vec::new();
    let axe0 = Some(HarvestReq {
        kind: ToolKind::Axe,
        min_tier: 0,
    });
    let shovel0 = Some(HarvestReq {
        kind: ToolKind::Shovel,
        min_tier: 0,
    });

    for entry in [
        add_solid(
            reg,
            FARMLAND,
            TextureLayout::Faced,
            true,
            true,
            600,
            shovel0,
        )?,
        add_solid(
            reg,
            COMPOSTER,
            TextureLayout::Capped,
            false,
            true,
            600,
            axe0,
        )?,
        add_solid(reg, MELON, TextureLayout::Capped, true, false, 1000, axe0)?,
        add_solid(reg, PUMPKIN, TextureLayout::Faced, true, false, 1000, axe0)?,
        add_solid(
            reg,
            MYCELIUM,
            TextureLayout::Capped,
            true,
            false,
            600,
            shovel0,
        )?,
        add_solid(reg, MOSS_BLOCK, TextureLayout::Cube, true, false, 200, None)?,
    ]
    .into_iter()
    .flatten()
    {
        ids.push(entry);
    }

    for entry in [
        add_flora(reg, GLOW_BERRY_VINE, true, true, false, None, false)?,
        add_flora(
            reg,
            GLOW_BERRY_VINE_LIT,
            true,
            true,
            false,
            Some((14, [0xff, 0xc8, 0x64])),
            false,
        )?,
        add_flora(reg, FLORA_KELP, true, false, true, None, true)?,
        add_flora(reg, CAVE_MOSS, false, false, true, None, false)?,
        add_flora(
            reg,
            GLOW_MUSHROOM,
            false,
            false,
            true,
            Some((4, [0x66, 0xe8, 0xcc])),
            false,
        )?,
        add_flora(
            reg,
            CAVE_CRYSTAL,
            false,
            false,
            true,
            Some((6, [0xa8, 0xd8, 0xff])),
            false,
        )?,
        add_flora(reg, TRUNK_FUNGUS, false, false, false, None, false)?,
        add_flora(reg, TRUNK_FUNGUS_LARGE, false, false, false, None, false)?,
        add_flora(reg, BERRY_BUSH_PICKED, true, true, true, None, false)?,
    ]
    .into_iter()
    .flatten()
    {
        ids.push(entry);
    }

    for crop in BASE_CROPS {
        for stage in 1..=4 {
            let name = format!("base:crop_{crop}_s{stage}");
            if let Some(id) = add_flora(reg, &name, true, true, false, None, false)? {
                ids.push(id);
            }
        }
    }
    for sapling in BASE_SAPLINGS {
        if let Some(id) = add_flora(reg, sapling, false, false, true, None, false)? {
            ids.push(id);
        }
    }
    Ok(ids)
}
