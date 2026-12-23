//! Tier 0 奇观与跨维度遗构专用方块表。
//!
//! 全部方块引用 `mw-worldgen::Palette` 或底座既有方块，缺失时确定性回退；
//! 不修改 [`crate::palette::EXTRA_BLOCKS`]，保证 `v1 / standard` 行为完全不变。

use mw_world::BlockId;
use mw_worldgen::decor::Flora;
use mw_worldgen::palette::Palette;

/// 奇观额外查表方块清单（供完整注册表宿主与双端查表对齐，不进入 `EXTRA_BLOCKS`）。
pub const WONDER_EXTRA_BLOCKS: &[&str] = &[
    "base:iron_block",
    "base:copper_block",
    "base:cloth_orange",
    "base:cloth_red",
    "base:cloth_white",
    "base:cloth_blue",
];

/// 四座奇观共用的方块编号集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WonderMats {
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
    /// 冷却玄武岩。
    pub cooled_basalt: BlockId,
    /// 火山玻璃。
    pub volcanic_glass: BlockId,
    /// 遗迹砖。
    pub ruin_brick: BlockId,
    /// 裂纹遗迹砖。
    pub ruin_brick_cracked: BlockId,
    /// 遗迹地砖。
    pub ruin_floor: BlockId,
    /// 遗迹石柱。
    pub ruin_pillar: BlockId,
    /// 木板。
    pub planks: BlockId,
    /// 木栅栏。
    pub fence: BlockId,
    /// 玻璃。
    pub glass: BlockId,
    /// 冰。
    pub ice: BlockId,
    /// 铁块。
    pub iron_block: BlockId,
    /// 铜块。
    pub copper_block: BlockId,
    /// 橙色彩布。
    pub cloth_orange: BlockId,
    /// 红色彩布。
    pub cloth_red: BlockId,
    /// 木梯。
    pub ladder: BlockId,
    /// 活板门。
    pub hatch: BlockId,
    /// 床。
    pub bed: BlockId,
    /// 熔炉。
    pub furnace: BlockId,
    /// 工作台。
    pub workbench: BlockId,
    /// 木桌。
    pub table: BlockId,
    /// 木椅。
    pub chair: BlockId,
    /// 普通储物箱。
    pub chest: BlockId,
    /// 遗迹封存宝箱（`UNBREAKABLE` 契约块，仅就地撬开）。
    pub sealed_chest: BlockId,
    /// 遗迹封印档案柜（`UNBREAKABLE` 契约块）。
    pub sealed_archive: BlockId,
    /// 领域封印石（`UNBREAKABLE` 契约块）。
    pub realm_seal_stone: BlockId,
    /// 领域门框（`UNBREAKABLE` 契约块）。
    pub realm_gate_frame: BlockId,
    /// 领域门核（`UNBREAKABLE` 契约块，冷紫微光 5）。
    pub realm_gate_core: BlockId,
    /// 篝火。
    pub campfire: BlockId,
    /// 灯笼。
    pub lantern: BlockId,
    /// 悬挂灯笼。
    pub lantern_hanging: BlockId,
    /// 熔岩（仅密封在玻璃暗窗内）。
    pub lava: BlockId,
    /// 荧光蕨。
    pub glow_fern: BlockId,
    /// 孢球。
    pub spore_bulb: BlockId,
}

impl WonderMats {
    /// 从世界生成基础调色板与宿主查表闭包构造 [`WonderMats`]。
    pub fn from_lookup(
        base: &Palette,
        cobble: BlockId,
        planks: BlockId,
        lantern: BlockId,
        lookup: &impl Fn(&str) -> Option<BlockId>,
    ) -> Self {
        let opt = |name: &str, fallback: BlockId| lookup(name).unwrap_or(fallback);
        let ruin_brick = base.outer.block("ruin_brick").unwrap_or(base.stone);
        let ruin_brick_cracked = base.outer.block("ruin_brick_cracked").unwrap_or(cobble);
        let ruin_floor = base
            .outer
            .block("ruin_floor")
            .unwrap_or(base.decor.deep_stone);
        let ruin_pillar = base
            .outer
            .block("ruin_pillar")
            .unwrap_or(base.decor.deep_stone);
        let chest = opt("base:chest", planks);
        let iron_block = opt("base:iron_block", base.decor.deep_stone);
        let copper_block = opt("base:copper_block", cobble);
        let cloth_orange = opt("base:cloth_orange", opt("base:cloth_white", planks));
        let cloth_red = opt("base:cloth_red", cloth_orange);
        Self {
            air: base.air,
            stone: base.stone,
            cobble,
            deep_stone: base.decor.deep_stone,
            limestone: base.decor.limestone,
            sandstone: base.decor.sandstone,
            moss_stone: base.decor.moss_stone,
            cooled_basalt: base.lava.basalt,
            volcanic_glass: base.lava.glass,
            ruin_brick,
            ruin_brick_cracked,
            ruin_floor,
            ruin_pillar,
            planks,
            fence: opt("base:fence_wood", base.log),
            glass: opt("base:glass", base.decor.ice),
            ice: base.decor.ice,
            iron_block,
            copper_block,
            cloth_orange,
            cloth_red,
            ladder: opt("base:ladder_wood", base.log),
            hatch: opt("base:hatch_wood", planks),
            bed: opt("base:bed", planks),
            furnace: opt("base:furnace", cobble),
            workbench: opt("base:workbench", planks),
            table: opt("base:table", planks),
            chair: opt("base:chair", planks),
            chest,
            sealed_chest: base.outer.block("ruin_sealed_chest").unwrap_or(chest),
            sealed_archive: base
                .outer
                .block("ruin_sealed_archive")
                .unwrap_or(base.decor.deep_stone),
            realm_seal_stone: base
                .outer
                .block("realm_seal_stone")
                .unwrap_or(base.lava.glass),
            realm_gate_frame: base
                .outer
                .block("realm_gate_frame")
                .unwrap_or(base.decor.deep_stone),
            realm_gate_core: base
                .outer
                .block("realm_gate_core")
                .unwrap_or(base.lava.glass),
            campfire: opt("base:campfire", lantern),
            lantern,
            lantern_hanging: opt("base:lantern_hanging", lantern),
            lava: base.lava.source,
            glow_fern: base.decor.flora(Flora::GlowFern),
            spore_bulb: base.decor.flora(Flora::SporeBulb),
        }
    }
}
