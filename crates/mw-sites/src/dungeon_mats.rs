//! Tier 2 立体地牢与地下遗构专用方块表。
//!
//! 全部引用 `mw-worldgen::Palette` 或底座既有方块，缺失时确定性回退至底座材料；
//! 不修改 [`crate::palette::EXTRA_BLOCKS`]，确保既有预设与跨端摘要稳定。

use mw_world::BlockId;
use mw_worldgen::decor::Flora;
use mw_worldgen::palette::Palette;

/// 地牢额外查表方块清单（供完整注册表宿主或测试按需补充，不进入 `EXTRA_BLOCKS`）。
pub const DUNGEON_EXTRA_BLOCKS: &[&str] = &[
    "base:rail",
    "base:rail_booster",
    "base:cart",
    "base:tnt",
    "base:iron_block",
    "base:copper_block",
    "base:cloth_white",
    "base:cloth_orange",
    "base:signal_wire_blue",
];

/// 六座立体地牢与经典遗迹变体共用的方块编号集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonMats {
    /// 空气。
    pub air: BlockId,
    /// 基础石材。
    pub stone: BlockId,
    /// 圆石。
    pub cobble: BlockId,
    /// 深层岩。
    pub deep_stone: BlockId,
    /// 石灰岩。
    pub limestone: BlockId,
    /// 砂岩。
    pub sandstone: BlockId,
    /// 苔石。
    pub moss_stone: BlockId,
    /// 永冻土。
    pub permafrost: BlockId,
    /// 冷却玄武岩。
    pub cooled_basalt: BlockId,
    /// 火山玻璃。
    pub volcanic_glass: BlockId,
    /// 煤块。
    pub coal_block: BlockId,
    /// 木板。
    pub planks: BlockId,
    /// 原木。
    pub log: BlockId,
    /// 木栅栏。
    pub fence: BlockId,
    /// 玻璃。
    pub glass: BlockId,
    /// 冰。
    pub ice: BlockId,
    /// 雪块。
    pub snow: BlockId,
    /// 沙子。
    pub sand: BlockId,
    /// 红沙。
    pub red_sand: BlockId,
    /// 砂砾。
    pub gravel: BlockId,
    /// 遗迹砖。
    pub brick: BlockId,
    /// 裂纹遗迹砖。
    pub brick_cracked: BlockId,
    /// 遗迹地砖。
    pub floor: BlockId,
    /// 遗迹石柱。
    pub pillar: BlockId,
    /// 遗迹阶梯。
    pub stair: BlockId,
    /// 遗迹标石。
    pub marker: BlockId,
    /// 一至三层遗迹门。
    pub doors: [BlockId; 3],
    /// 水。
    pub water: BlockId,
    /// 熔岩。
    pub lava: BlockId,
    /// 木梯。
    pub ladder: BlockId,
    /// 活板门。
    pub hatch: BlockId,
    /// 木门下半。
    pub door_lower: BlockId,
    /// 木门上半。
    pub door_upper: BlockId,
    /// 床。
    pub bed: BlockId,
    /// 熔炉。
    pub furnace: BlockId,
    /// 工作台。
    pub workbench: BlockId,
    /// 普通储物箱。
    pub chest: BlockId,
    /// 遗迹封存宝箱（`UNBREAKABLE` 契约块）。
    pub sealed_chest: BlockId,
    /// 遗迹封印档案柜（`UNBREAKABLE` 契约块）。
    pub sealed_archive: BlockId,
    /// 灯笼。
    pub lantern: BlockId,
    /// 悬挂灯笼。
    pub lantern_hanging: BlockId,
    /// 地面火把。
    pub torch: BlockId,
    /// 铁轨。
    pub rail: BlockId,
    /// 加速铁轨。
    pub rail_booster: BlockId,
    /// 矿车。
    pub cart: BlockId,
    /// 炸药块。
    pub tnt: BlockId,
    /// 铁块。
    pub iron_block: BlockId,
    /// 铜块。
    pub copper_block: BlockId,
    /// 煤矿石。
    pub ore_coal: BlockId,
    /// 铁矿石。
    pub ore_iron: BlockId,
    /// 铜矿石。
    pub ore_copper: BlockId,
    /// 硫矿石（缺失时回退铜块）。
    pub ore_sulfur: BlockId,
    /// 石英矿石（缺失时回退石灰岩）。
    pub ore_quartz: BlockId,
    /// 钨矿石（缺失时回退铁块）。
    pub ore_tungsten: BlockId,
    /// 垂藤。
    pub vine: BlockId,
    /// 荧光蕨。
    pub glow_fern: BlockId,
    /// 孢球。
    pub spore_bulb: BlockId,
    /// 深渊荧光地衣。
    pub deep_glow_lichen: BlockId,
    /// 近域孢花。
    pub near_spore_bloom: BlockId,
    /// 寒霜苔。
    pub frost_moss: BlockId,
    /// 蓝信号线（可选注入，缺失时回退至普通信号线或标石）。
    pub signal_wire_blue: Option<BlockId>,
}

impl DungeonMats {
    /// 从世界生成调色板与宿主查表闭包构造 [`DungeonMats`]。
    pub fn from_lookup(
        base: &Palette,
        cobble: BlockId,
        planks: BlockId,
        lantern: BlockId,
        lookup: &impl Fn(&str) -> Option<BlockId>,
    ) -> Self {
        let opt = |name: &str, fallback: BlockId| lookup(name).unwrap_or(fallback);
        let brick = base.outer.block("ruin_brick").unwrap_or(base.stone);
        let brick_cracked = base.outer.block("ruin_brick_cracked").unwrap_or(cobble);
        let floor = base
            .outer
            .block("ruin_floor")
            .unwrap_or(base.decor.deep_stone);
        let pillar = base
            .outer
            .block("ruin_pillar")
            .unwrap_or(base.decor.deep_stone);
        let stair = base.outer.block("ruin_stair").unwrap_or(cobble);
        let marker = base
            .outer
            .block("ruin_marker")
            .or_else(|| lookup("base:ruin_marker"))
            .unwrap_or(brick_cracked);
        let door_t1 = base.outer.block("ruin_door_t1").unwrap_or(planks);
        let door_t2 = base.outer.block("ruin_door_t2").unwrap_or(door_t1);
        let door_t3 = base.outer.block("ruin_door_t3").unwrap_or(door_t2);
        let chest = opt("base:chest", planks);
        let iron_block = opt("base:iron_block", base.decor.deep_stone);
        let copper_block = opt("base:copper_block", cobble);
        let rail = opt("base:rail", planks);
        let glow_fern = base.decor.flora(Flora::GlowFern);
        Self {
            air: base.air,
            stone: base.stone,
            cobble,
            deep_stone: base.decor.deep_stone,
            limestone: base.decor.limestone,
            sandstone: base.decor.sandstone,
            moss_stone: base.decor.moss_stone,
            permafrost: base.decor.permafrost,
            cooled_basalt: base.lava.basalt,
            volcanic_glass: base.lava.glass,
            coal_block: opt("base:coal_block", base.decor.deep_stone),
            planks,
            log: base.log,
            fence: opt("base:fence_wood", base.log),
            glass: opt("base:glass", base.decor.ice),
            ice: base.decor.ice,
            snow: base.snow,
            sand: base.sand,
            red_sand: base.red_sand,
            gravel: base.gravel,
            brick,
            brick_cracked,
            floor,
            pillar,
            stair,
            marker,
            doors: [door_t1, door_t2, door_t3],
            water: base.water,
            lava: base.lava.source,
            ladder: opt("base:ladder_wood", base.log),
            hatch: opt("base:hatch_wood", planks),
            door_lower: opt("base:wooden_door_lower_closed", planks),
            door_upper: opt("base:wooden_door_upper_closed", planks),
            bed: opt("base:bed", planks),
            furnace: opt("base:furnace", cobble),
            workbench: opt("base:workbench", planks),
            chest,
            sealed_chest: base.outer.block("ruin_sealed_chest").unwrap_or(chest),
            sealed_archive: base
                .outer
                .block("ruin_sealed_archive")
                .unwrap_or(base.decor.deep_stone),
            lantern,
            lantern_hanging: opt("base:lantern_hanging", lantern),
            torch: opt("base:torch_floor", lantern),
            rail,
            rail_booster: opt("base:rail_booster", rail),
            cart: opt("base:cart", iron_block),
            tnt: opt("base:tnt", brick_cracked),
            iron_block,
            copper_block,
            ore_coal: base
                .ore_named("base:ore_coal")
                .unwrap_or(base.decor.deep_stone),
            ore_iron: base.ore_named("base:ore_iron").unwrap_or(iron_block),
            ore_copper: base.ore_named("base:ore_copper").unwrap_or(copper_block),
            ore_sulfur: base
                .ore_named("base:ore_sulfur")
                .or_else(|| base.outer.block("ore_sulfur"))
                .unwrap_or(copper_block),
            ore_quartz: base
                .ore_named("base:ore_quartz")
                .unwrap_or(base.decor.limestone),
            ore_tungsten: base
                .outer
                .block("ore_tungsten")
                .or_else(|| base.ore_named("base:ore_tungsten"))
                .unwrap_or(iron_block),
            vine: base.decor.flora(Flora::Vine),
            glow_fern,
            spore_bulb: base.decor.flora(Flora::SporeBulb),
            deep_glow_lichen: base
                .outer
                .block("specialty_deep_glow_lichen")
                .unwrap_or(glow_fern),
            near_spore_bloom: base
                .outer
                .block("specialty_near_spore_bloom")
                .unwrap_or_else(|| base.decor.flora(Flora::SporeBulb)),
            frost_moss: base
                .outer
                .block("specialty_near_rime_flower")
                .unwrap_or(base.decor.permafrost),
            signal_wire_blue: lookup("base:signal_wire_blue"),
        }
    }
}
