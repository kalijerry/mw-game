//! 地下 `v2` 的 8+1 项可选装饰方块注册规格与平滑回退解析。
//!
//! 全部条目仅追加于注册表末尾，不重排既有方块编号。未登记可选方块时，
//! [`lookup_cave_blocks_v2`] 返回全 `None`，调用方零 panic 回退至基础方块。

use crate::decor::Flora;
use crate::late_terrain::LateBlocks;
use crate::palette::{BlockId, Palette};
use crate::v2_dispatch::CaveBlocksV2;
use mw_world::{BlockDef, BlockRegistry, HarvestReq, Registry, ToolKind, WHITE};

/// 可选新方块在基础调色板或后期地形方块中的回退目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveBlockFallback {
    Limestone,
    CooledBasalt,
    Sandstone,
    DeepStone,
    CaveCrystal,
    GlowMushroom,
    Log,
}

impl CaveBlockFallback {
    /// 解析回退目标对应的方块编号（未传入 [`LateBlocks`] 时晶簇与菌架退至基础荧光植物）。
    pub fn resolve(self, p: &Palette, late: Option<&LateBlocks>) -> BlockId {
        match self {
            Self::Limestone => p.decor.limestone,
            Self::CooledBasalt => p.lava.basalt,
            Self::Sandstone => p.decor.sandstone,
            Self::DeepStone => p.decor.deep_stone,
            Self::CaveCrystal => {
                late.map_or_else(|| p.decor.flora(Flora::GlowFern), |l| l.cave_crystal)
            }
            Self::GlowMushroom => {
                late.map_or_else(|| p.decor.flora(Flora::SporeBulb), |l| l.glow_mushroom)
            }
            Self::Log => p.log,
        }
    }
}

/// 地下 `v2` 单个可选装饰方块的静态属性定义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaveBlockSpec {
    pub short_name: &'static str,
    pub id: &'static str,
    pub solid: bool,
    pub opaque: bool,
    pub break_ms: u32,
    pub tool: ToolKind,
    pub min_tier: u8,
    pub emission: u8,
    pub emission_color: [u8; 3],
    pub carvable_rock: bool,
    pub fallback: CaveBlockFallback,
}

impl CaveBlockSpec {
    /// 按规格构造 [`BlockDef`]。
    pub fn to_block_def(&self, texture: u32) -> BlockDef {
        let mut def = BlockDef::solid(self.id, texture);
        def.solid = self.solid;
        def.opaque = self.opaque;
        def.break_ms = self.break_ms;
        def.harvest = Some(HarvestReq {
            kind: self.tool,
            min_tier: self.min_tier,
        });
        def.emission = self.emission;
        def.emission_color = self.emission_color;
        def
    }
}

#[rustfmt::skip]
const fn spec(
    short_name: &'static str, id: &'static str, phys: (bool, u32, ToolKind, u8),
    light: (u8, [u8; 3]), carvable_rock: bool, fallback: CaveBlockFallback,
) -> CaveBlockSpec {
    CaveBlockSpec {
        short_name, id, solid: phys.0, opaque: phys.0, break_ms: phys.1, tool: phys.2,
        min_tier: phys.3, emission: light.0, emission_color: light.1, carvable_rock, fallback,
    }
}

const CYAN: (u8, [u8; 3]) = (7, [0x55, 0xEE, 0xFF]);
const GREEN: (u8, [u8; 3]) = (4, [0x66, 0xFF, 0x99]);
const AMBER: (u8, [u8; 3]) = (2, [0xFF, 0x77, 0x33]);
const DARK: (u8, [u8; 3]) = (0, WHITE);

/// 8+1 项可选地下新方块的完整属性表（顺序即注册表末尾追加顺序）。
#[rustfmt::skip]
pub const CAVE_BLOCK_SPECS: [CaveBlockSpec; 9] = [
    spec("travertine", "base:travertine", (true, 1400, ToolKind::Pickaxe, 0), DARK, true, CaveBlockFallback::Limestone),
    spec("basalt_column", "base:basalt_column", (true, 2000, ToolKind::Pickaxe, 1), DARK, true, CaveBlockFallback::CooledBasalt),
    spec("halite", "base:halite", (true, 900, ToolKind::Pickaxe, 0), DARK, true, CaveBlockFallback::Sandstone),
    spec("geode_rind", "base:geode_rind", (true, 3500, ToolKind::Pickaxe, 2), DARK, false, CaveBlockFallback::DeepStone),
    spec("crystal_cluster", "base:crystal_cluster", (false, 400, ToolKind::Pickaxe, 0), CYAN, false, CaveBlockFallback::CaveCrystal),
    spec("fungal_shelf", "base:fungal_shelf", (false, 200, ToolKind::Axe, 0), GREEN, false, CaveBlockFallback::GlowMushroom),
    spec("vent_sinter", "base:vent_sinter", (true, 1800, ToolKind::Pickaxe, 1), AMBER, false, CaveBlockFallback::CooledBasalt),
    spec("cave_root", "base:cave_root", (true, 1200, ToolKind::Axe, 0), DARK, false, CaveBlockFallback::Log),
    spec("red_shale", "base:red_shale", (true, 1300, ToolKind::Pickaxe, 0), DARK, true, CaveBlockFallback::Sandstone),
];

/// 按短名查找可选新方块规格。
pub fn spec_by_name(short_name: &str) -> Option<&'static CaveBlockSpec> {
    CAVE_BLOCK_SPECS.iter().find(|s| s.short_name == short_name)
}

/// 在注册表末尾追加登记全部 8+1 项可选新方块，并返回对应 [`CaveBlocksV2`]。
pub fn register_cave_blocks_v2(reg: &mut Registry) -> Result<CaveBlocksV2, String> {
    for s in &CAVE_BLOCK_SPECS {
        if reg.lookup(s.id).is_none() {
            reg.register(s.to_block_def(0))?;
        }
    }
    Ok(lookup_cave_blocks_v2(reg))
}

/// 按注册名查询已有 [`CaveBlocksV2`] 槽位；未登记项保持 `None` 以便平滑回退。
pub fn lookup_cave_blocks_v2(reg: &dyn BlockRegistry) -> CaveBlocksV2 {
    let get = |name: &str| spec_by_name(name).and_then(|s| reg.lookup(s.id));
    CaveBlocksV2 {
        travertine: get("travertine"),
        basalt_column: get("basalt_column"),
        halite: get("halite"),
        geode_rind: get("geode_rind"),
        crystal_cluster: get("crystal_cluster"),
        fungal_shelf: get("fungal_shelf"),
        vent_sinter: get("vent_sinter"),
        cave_root: get("cave_root"),
        red_shale: get("red_shale"),
    }
}

/// 解析指定可选方块槽位的实际编号；缺失时按规格回退表解析。
pub fn resolve_slot(
    name: &str,
    bl: &CaveBlocksV2,
    p: &Palette,
    l: Option<&LateBlocks>,
) -> Option<BlockId> {
    let s = spec_by_name(name)?;
    let slot = [
        ("travertine", bl.travertine),
        ("basalt_column", bl.basalt_column),
        ("halite", bl.halite),
        ("geode_rind", bl.geode_rind),
        ("crystal_cluster", bl.crystal_cluster),
        ("fungal_shelf", bl.fungal_shelf),
        ("vent_sinter", bl.vent_sinter),
        ("cave_root", bl.cave_root),
        ("red_shale", bl.red_shale),
    ]
    .into_iter()
    .find_map(|(k, v)| (k == name).then_some(v))
    .flatten();
    Some(slot.unwrap_or_else(|| s.fallback.resolve(p, l)))
}
