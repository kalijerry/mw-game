//! 宿主注入方块调色板与可选扩展槽位。
//!
//! 结构蓝图只引用 [`MatToken`]，不硬编码具体方块编号；
//! `mw-circuit` 信号元件与 `EXTENDED = 2` 洞穴方块通过可选字段注入，默认 `None` 并确定性回退。

use crate::themes::build_themes;
pub use crate::themes::{BiomeTheme, MatToken};
pub use crate::weather::WeatherMats;
use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::below;
use mw_worldgen::palette::Palette;
mod from_lookup;

/// 所有不在 `mw-worldgen::Palette` 中注册、需要宿主按名称登记并查表的底座方块。
pub const EXTRA_BLOCKS: &[&str] = &[
    "base:planks",
    "base:cobble",
    "base:glass",
    "base:lantern",
    "base:torch_floor",
    "base:fence_wood",
    "base:plank_slab",
    "base:plank_stairs",
    "base:cobble_slab",
    "base:cobble_stairs",
    "base:stone_slab",
    "base:stone_stairs",
    "base:ladder_wood",
    "base:wooden_door_lower_closed",
    "base:wooden_door_upper_closed",
    "base:bed",
    "base:bed_head",
    "base:workbench",
    "base:furnace",
    "base:chest",
    "base:campfire",
    "base:bronze_bell",
    "base:table",
    "base:chair",
    "base:stool",
    "base:curtain",
    "base:coal_block",
    "base:snow_layer",
    "base:hatch_wood",
    "base:casting_bed",
    "base:cloth_orange",
    "base:cloth_white",
    "base:lantern_hanging",
];

/// 来自 `mw-worldgen/src/outer.rs` 的不可破坏契约方块（不带 `base:` 前缀）。
///
/// 任何谜题与可改造安全屋设计均不得假设玩家可挖掘这些方块；
/// `ruin_sealed_chest` 仅通过撬开语义转为 `base:chest`。
pub const UNBREAKABLE_CONTRACT_BLOCKS: [&str; 5] = [
    "realm_seal_stone",
    "realm_gate_frame",
    "realm_gate_core",
    "ruin_sealed_chest",
    "ruin_sealed_archive",
];

pub use crate::palette_ext::{LateCavePalette, SignalPalette, OPTIONAL_BLOCKS};

/// 宿主构建并传入 `SiteStage` 的完整方块调色板。
#[derive(Clone, Debug)]
pub struct BlockPalette {
    /// 空气。
    pub air: BlockId,
    /// 基础石材。
    pub stone: BlockId,
    /// 圆石。
    pub cobble: BlockId,
    /// 木板。
    pub planks: BlockId,
    /// 玻璃。
    pub glass: BlockId,
    /// 灯笼。
    pub lantern: BlockId,
    /// 地面火把。
    pub torch: BlockId,
    /// 木栅栏。
    pub fence: BlockId,
    /// 篝火。
    pub campfire: BlockId,
    /// 青铜钟。
    pub bell: BlockId,
    /// 工作台。
    pub workbench: BlockId,
    /// 熔炉。
    pub furnace: BlockId,
    /// 普通箱子。
    pub chest: BlockId,
    /// 遗迹封存宝箱（`UNBREAKABLE` 契约块）。
    pub sealed_chest: BlockId,
    /// 遗迹封印档案柜（`UNBREAKABLE` 契约块）。
    pub sealed_archive: BlockId,
    /// 积雪薄层。
    pub snow_layer: BlockId,
    /// 可选 `mw-circuit` 信号元件（默认 `None`）。
    pub signals: Option<SignalPalette>,
    /// 可选 `late_terrain` 洞穴方块（默认 `None`）。
    pub late_cave: Option<LateCavePalette>,
    /// 风化与安全检查所用环境方块表。
    pub env: WeatherMats,
    /// 小屋与微型道路叙事点专用方块表。
    pub huts: crate::hut_mats::HutMats,
    /// Tier 1B 高塔与纵深地标专用方块表。
    pub towers: crate::tower_mats::TowerMats,
    /// Tier 1A 五类生态适应村庄专用方块表。
    pub villages: crate::village_mats::VillageMats,
    /// Tier 2 六座立体地牢与经典遗迹变体专用方块表。
    pub dungeons: crate::dungeon_mats::DungeonMats,
    /// Tier 0 四座奇观与跨维度遗构专用方块表。
    pub wonders: crate::wonder_mats::WonderMats,
    /// 18 种生态的材质主题，下标与 `Biome::ALL` 一一对应。
    themes: [BiomeTheme; 18],
    /// 遗迹砖（供地牢/遗迹主题覆写）。
    pub ruin_brick: BlockId,
    /// 裂纹遗迹砖（供纯底座回退）。
    pub ruin_brick_cracked: BlockId,
    /// 遗迹地砖。
    pub ruin_floor: BlockId,
    /// 遗迹石柱。
    pub ruin_pillar: BlockId,
    /// 遗迹封门。
    pub ruin_door: BlockId,
    /// 遗迹标石（供信号槽位无电路注入时的纯底座提示回退）。
    pub ruin_marker: BlockId,
}
