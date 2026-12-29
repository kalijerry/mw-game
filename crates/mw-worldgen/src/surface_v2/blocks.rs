//! `surface_biomes_v2` 新增可选方块规格表与平滑回退解析。
//!
//! 全部方块仅追加在 [`Registry`] 末尾，不改变既有 `Palette` 编号。
//! `pack_ice` 与 `blue_ice` 直接复用底座既有注册名，不重复登记。
//! 未登记任意可选方块时，[`lookup_surface_blocks_v2`] 保持 `None`，
//! 生成器自动回退至基础 [`Palette`] 方块以支持纯底座独立运行。

use crate::decor::Flora;
use crate::land::{Species, Surface};
use crate::palette::{BlockId, Palette};
use mw_world::{BlockDef, BlockRegistry, HarvestReq, Registry, TextureLayout, ToolKind, WHITE};

/// 可选新方块在基础调色板中的回退目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceBlockFallback {
    Clay,
    Gravel,
    Seagrass,
    GlowFern,
    Ice,
    Reed,
    Log,
    Silt,
    BogFlower,
    SporeBulb,
    RedSand,
    Sandstone,
    Dirt,
    VioletLeaves,
    BloomPink,
    LavenderSurface,
    Limestone,
    BirchLog,
    BirchLeaves,
    SnowRidgeSurface,
    Vine,
    IceBloom,
    LogResin,
    MapleLeaves,
    GoldenLeaves,
    ShroomBrown,
    ShroomRed,
    BerryBush,
    DryTuft,
    BloomGold,
}

impl SurfaceBlockFallback {
    /// 从基础 [`Palette`] 解析回退方块编号。
    pub fn resolve(self, p: &Palette) -> BlockId {
        let oak = (p.log, p.leaves);
        match self {
            Self::Clay => p.decor.clay,
            Self::Gravel => p.gravel,
            Self::Seagrass => p.decor.flora(Flora::Seagrass),
            Self::GlowFern => p.decor.flora(Flora::GlowFern),
            Self::Ice => p.decor.ice,
            Self::Reed => p.decor.flora(Flora::Reed),
            Self::Log => p.log,
            Self::Silt => p.decor.silt,
            Self::BogFlower => p.decor.flora(Flora::BogFlower),
            Self::SporeBulb => p.decor.flora(Flora::SporeBulb),
            Self::RedSand => p.red_sand,
            Self::Sandstone => p.decor.sandstone,
            Self::Dirt => p.dirt,
            Self::VioletLeaves => p.land.wood(Species::Violet, oak).1,
            Self::BloomPink => p.decor.flora(Flora::BloomPink),
            Self::LavenderSurface => p.land.surface(Surface::Lavender),
            Self::Limestone => p.decor.limestone,
            Self::BirchLog => p.land.wood(Species::Birch, oak).0,
            Self::BirchLeaves => p.land.wood(Species::Birch, oak).1,
            Self::SnowRidgeSurface => p.land.surface(Surface::SnowRidge),
            Self::Vine => p.decor.flora(Flora::Vine),
            Self::IceBloom => p.decor.flora(Flora::IceBloom),
            Self::LogResin => p.land.log_resin,
            Self::MapleLeaves => p.land.wood(Species::Maple, oak).1,
            Self::GoldenLeaves => p.land.wood(Species::Golden, oak).1,
            Self::ShroomBrown => p.decor.flora(Flora::ShroomBrown),
            Self::ShroomRed => p.decor.flora(Flora::ShroomRed),
            Self::BerryBush => p.decor.flora(Flora::BerryBush),
            Self::DryTuft => p.decor.flora(Flora::DryTuft),
            Self::BloomGold => p.decor.flora(Flora::BloomGold),
        }
    }
}

/// 单个新地表群系可选方块的静态定义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceBlockSpec {
    /// 短名（对应物品键）。
    pub short_name: &'static str,
    /// 注册表全名（`base:<short_name>`）。
    pub id: &'static str,
    /// 是否实体碰撞。
    pub solid: bool,
    /// 是否不透明。
    pub opaque: bool,
    /// 是否随风摆动。
    pub waving: bool,
    /// 挖掘耗时（毫秒）。
    pub break_ms: u32,
    /// 推荐采集工具。
    pub tool: ToolKind,
    /// 发光强度与颜色。
    pub emission: u8,
    pub emission_color: [u8; 3],
    /// 缺失时的基础调色板回退项。
    pub fallback: SurfaceBlockFallback,
}

impl SurfaceBlockSpec {
    /// 将规格属性写入 [`BlockDef`]。
    pub fn apply_props(&self, def: &mut BlockDef) {
        def.solid = self.solid;
        def.opaque = self.opaque;
        def.waving = self.waving;
        def.break_ms = self.break_ms;
        def.harvest = Some(HarvestReq {
            kind: self.tool,
            min_tier: 0,
        });
        def.emission = self.emission;
        def.emission_color = self.emission_color;
    }

    /// 转换为 [`BlockDef`]。
    pub fn to_block_def(&self, texture: u32) -> BlockDef {
        let mut def = BlockDef::solid(self.id, texture);
        self.apply_props(&mut def);
        def
    }
}

const fn s(
    short_name: &'static str,
    id: &'static str,
    phys: (bool, bool, bool, u32, ToolKind),
    light: (u8, [u8; 3]),
    fallback: SurfaceBlockFallback,
) -> SurfaceBlockSpec {
    SurfaceBlockSpec {
        short_name,
        id,
        solid: phys.0,
        opaque: phys.1,
        waving: phys.2,
        break_ms: phys.3,
        tool: phys.4,
        emission: light.0,
        emission_color: light.1,
        fallback,
    }
}

const DARK: (u8, [u8; 3]) = (0, WHITE);
const PICKLE_LIGHT: (u8, [u8; 3]) = (9, [0x99, 0xFF, 0xCC]);
const FIREFLY_LIGHT: (u8, [u8; 3]) = (6, [0xDD, 0xFF, 0x66]);
const EYE_LIGHT: (u8, [u8; 3]) = (4, [0xFF, 0xAA, 0x33]);
const HEART_LIGHT: (u8, [u8; 3]) = (5, [0xFF, 0x88, 0x22]);

use SurfaceBlockFallback as Fb;
use ToolKind::{Axe, Pickaxe, Shovel};

/// 33 个新增地表群系方块的完整静态规格（顺序即注册末尾追加顺序）。
#[rustfmt::skip]
pub const SURFACE_BLOCK_SPECS: [SurfaceBlockSpec; 33] = [
    s("coral_block_live", "base:coral_block_live", (true, true, false, 1100, Pickaxe), DARK, Fb::Clay),
    s("coral_block_dead", "base:coral_block_dead", (true, true, false, 1200, Pickaxe), DARK, Fb::Gravel),
    s("coral_fan", "base:coral_fan", (false, false, true, 100, Pickaxe), DARK, Fb::Seagrass),
    s("sea_lantern_bud", "base:sea_lantern_bud", (false, false, false, 150, Pickaxe), PICKLE_LIGHT, Fb::GlowFern),
    s("bamboo_stalk", "base:bamboo_stalk", (true, false, true, 400, Axe), DARK, Fb::Reed),
    s("mangrove_root", "base:mangrove_root", (true, false, false, 700, Axe), DARK, Fb::Log),
    s("mud_block", "base:mud_block", (true, true, false, 500, Shovel), DARK, Fb::Silt),
    s("water_lily_pad", "base:water_lily_pad", (false, false, false, 50, Axe), DARK, Fb::BogFlower),
    s("firefly_shrub", "base:firefly_shrub", (false, false, true, 100, Axe), FIREFLY_LIGHT, Fb::SporeBulb),
    s("terracotta_red", "base:terracotta_red", (true, true, false, 1300, Pickaxe), DARK, Fb::RedSand),
    s("terracotta_ochre", "base:terracotta_ochre", (true, true, false, 1300, Pickaxe), DARK, Fb::Sandstone),
    s("terracotta_umber", "base:terracotta_umber", (true, true, false, 1300, Pickaxe), DARK, Fb::Dirt),
    s("leaves_blossom", "base:leaves_blossom", (true, false, true, 200, Axe), DARK, Fb::VioletLeaves),
    s("petal_carpet", "base:petal_carpet", (false, false, false, 50, Shovel), DARK, Fb::BloomPink),
    s("mycelium_turf", "base:mycelium_turf", (true, true, false, 600, Shovel), DARK, Fb::LavenderSurface),
    s("giant_shroom_cap", "base:giant_shroom_cap", (true, true, false, 400, Axe), DARK, Fb::Limestone),
    s("giant_shroom_stem", "base:giant_shroom_stem", (true, true, false, 400, Axe), DARK, Fb::Log),
    s("log_pale", "base:log_pale", (true, true, false, 1200, Axe), DARK, Fb::BirchLog),
    s("leaves_pale", "base:leaves_pale", (true, false, true, 200, Axe), DARK, Fb::BirchLeaves),
    s("pale_moss", "base:pale_moss", (true, true, false, 300, Shovel), DARK, Fb::SnowRidgeSurface),
    s("pale_hanging_moss", "base:pale_hanging_moss", (false, false, true, 100, Axe), DARK, Fb::Vine),
    s("pale_eyebloom", "base:pale_eyebloom", (false, false, true, 100, Axe), EYE_LIGHT, Fb::IceBloom),
    s("pale_heart", "base:pale_heart", (true, true, false, 2000, Axe), HEART_LIGHT, Fb::LogResin),
    s("resin_block", "base:resin_block", (true, true, false, 600, Pickaxe), DARK, Fb::Clay),
    s("leaves_autumn_red", "base:leaves_autumn_red", (true, false, true, 200, Axe), DARK, Fb::MapleLeaves),
    s("leaves_autumn_orange", "base:leaves_autumn_orange", (true, false, true, 200, Axe), DARK, Fb::GoldenLeaves),
    s("leaves_autumn_yellow", "base:leaves_autumn_yellow", (true, false, true, 200, Axe), DARK, Fb::GoldenLeaves),
    s("bounce_fungus_small", "base:bounce_fungus_small", (false, false, false, 150, Axe), DARK, Fb::ShroomBrown),
    s("bounce_fungus_large", "base:bounce_fungus_large", (true, true, false, 300, Axe), DARK, Fb::ShroomRed),
    s("red_shrub", "base:red_shrub", (false, false, true, 100, Axe), DARK, Fb::BerryBush),
    s("leaf_litter", "base:leaf_litter", (false, false, false, 50, Shovel), DARK, Fb::DryTuft),
    s("wildflower_cluster", "base:wildflower_cluster", (false, false, true, 50, Axe), DARK, Fb::BloomGold),
    s("tall_dry_grass", "base:tall_dry_grass", (false, false, true, 50, Axe), DARK, Fb::DryTuft),
];

/// 可选地表新方块句柄表（全部字段为 `Option<BlockId>`，缺失时回退至 [`Palette`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceBlocksV2 {
    /// 与 [`SURFACE_BLOCK_SPECS`] 一一对应的可选槽位。
    pub slots: [Option<BlockId>; 33],
    /// 复用底座已有的 `base:pack_ice`（缺失时回退 `p.decor.ice`）。
    pub pack_ice: Option<BlockId>,
}

impl Default for SurfaceBlocksV2 {
    fn default() -> Self {
        Self {
            slots: [None; 33],
            pack_ice: None,
        }
    }
}

impl SurfaceBlocksV2 {
    /// 解析第 `idx` 个规格槽位的实际方块编号；缺失时返回基础回退方块。
    pub fn get_or(&self, idx: usize, p: &Palette) -> BlockId {
        self.slots
            .get(idx)
            .copied()
            .flatten()
            .unwrap_or_else(|| SURFACE_BLOCK_SPECS[idx].fallback.resolve(p))
    }

    /// 按短名解析实际方块编号；未知名称返回 `None`。
    pub fn named_or(&self, short_name: &str, p: &Palette) -> Option<BlockId> {
        let idx = SURFACE_BLOCK_SPECS
            .iter()
            .position(|sp| sp.short_name == short_name)?;
        Some(self.get_or(idx, p))
    }

    /// 解析冰山压实冰方块（优先 `base:pack_ice`，缺失时回退 `p.decor.ice`）。
    pub fn pack_ice_or(&self, p: &Palette) -> BlockId {
        self.pack_ice.unwrap_or(p.decor.ice)
    }
}

/// 在注册表末尾按序追加登记全部 33 个可选新方块，并返回对应 [`SurfaceBlocksV2`]。
pub fn register_surface_blocks_v2(reg: &mut Registry) -> Result<SurfaceBlocksV2, String> {
    let mut slots = reg.texture_slots();
    for spec in &SURFACE_BLOCK_SPECS {
        if reg.lookup(spec.id).is_none() {
            let mut def = slots.solid(spec.id, TextureLayout::Cube)?;
            spec.apply_props(&mut def);
            reg.register(def)?;
        }
    }
    Ok(lookup_surface_blocks_v2(reg))
}

/// 从已有注册表查询 [`SurfaceBlocksV2`] 槽位，未登记项保持 `None`。
pub fn lookup_surface_blocks_v2(reg: &dyn BlockRegistry) -> SurfaceBlocksV2 {
    let mut slots = [None; 33];
    for (slot, spec) in slots.iter_mut().zip(&SURFACE_BLOCK_SPECS) {
        *slot = reg.lookup(spec.id);
    }
    SurfaceBlocksV2 {
        slots,
        pack_ice: reg.lookup("base:pack_ice"),
    }
}

pub use crate::surface_v2::blocks_slot as slot;
