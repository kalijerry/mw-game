//! 六大地下特色洞穴生态的追加式方块注册规格与零恐慌回退表。
//!
//! 全部 26 项新方块仅追加于注册表末尾，不改动既有方块及原有 9 项 `CAVE_BLOCK_SPECS` 编号。
//! `base:pack_ice` 由上层冰块模块登记，本表仅做只读查询与回退解析。

use crate::cave_blocks_v2::CaveBlockSpec;
use crate::decor::Flora;
use crate::palette::{BlockId, Palette};
use mw_world::{BlockRegistry, HarvestReq, Registry, ToolKind, WHITE};

const DARK: (u8, [u8; 3]) = (0, WHITE);
const SPORE_GLOW: (u8, [u8; 3]) = (3, [0x99, 0xEE, 0x88]);
const BERRY_GLOW: (u8, [u8; 3]) = (10, [0xFF, 0xC8, 0x55]);
const BUD_1_GLOW: (u8, [u8; 3]) = (3, [0xB6, 0x78, 0xFF]);
const BUD_2_GLOW: (u8, [u8; 3]) = (5, [0xC2, 0x8A, 0xFF]);
const BUD_3_GLOW: (u8, [u8; 3]) = (8, [0xCE, 0x9E, 0xFF]);
const BUD_4_GLOW: (u8, [u8; 3]) = (12, [0xDF, 0xB8, 0xFF]);
const ECHO_GLOW: (u8, [u8; 3]) = (2, [0x33, 0xCC, 0xCC]);
const CATALYST_GLOW: (u8, [u8; 3]) = (6, [0x33, 0xEE, 0xDD]);
const SULFUR_GLOW: (u8, [u8; 3]) = (4, [0x99, 0xDD, 0x22]);
const SPIKE_GLOW: (u8, [u8; 3]) = (3, [0xBB, 0xEE, 0x44]);
const FROST_GLOW: (u8, [u8; 3]) = (9, [0x77, 0xE8, 0xFF]);

/// 地下六大生态方块静态规格表（按注册表末尾追加顺序排列）。
#[rustfmt::skip]
const fn eco_spec(
    short_name: &'static str,
    id: &'static str,
    phys: (bool, bool, u32),
    tool: (ToolKind, u8),
    light: (u8, [u8; 3]),
) -> CaveBlockSpec {
    CaveBlockSpec {
        short_name,
        id,
        solid: phys.0,
        opaque: phys.1,
        break_ms: phys.2,
        tool: tool.0,
        min_tier: tool.1,
        emission: light.0,
        emission_color: light.1,
        carvable_rock: false,
        fallback: crate::cave_blocks_v2::CaveBlockFallback::DeepStone,
    }
}

/// 六大特色洞穴生态的 26 项可选方块定义（不含既有的 `base:pack_ice`）。
#[rustfmt::skip]
pub const CAVE_ECOLOGY_BLOCK_SPECS: [CaveBlockSpec; 26] = [
    eco_spec("moss_layer", "base:moss_layer", (true, true, 300), (ToolKind::Shovel, 0), DARK),
    eco_spec("azalea_bush", "base:azalea_bush", (false, false, 200), (ToolKind::Axe, 0), DARK),
    eco_spec("spore_blossom", "base:spore_blossom", (false, false, 100), (ToolKind::Axe, 0), SPORE_GLOW),
    eco_spec("glow_vine", "base:glow_vine", (false, false, 150), (ToolKind::Axe, 0), BERRY_GLOW),
    eco_spec("dripleaf", "base:dripleaf", (true, false, 200), (ToolKind::Axe, 0), DARK),
    eco_spec("dripstone_block", "base:dripstone_block", (true, true, 1200), (ToolKind::Pickaxe, 0), DARK),
    eco_spec("dripstone_spike", "base:dripstone_spike", (true, false, 900), (ToolKind::Pickaxe, 0), DARK),
    eco_spec("smooth_basalt", "base:smooth_basalt", (true, true, 1500), (ToolKind::Pickaxe, 0), DARK),
    eco_spec("calcite", "base:calcite", (true, true, 1000), (ToolKind::Pickaxe, 0), DARK),
    eco_spec("budding_crystal", "base:budding_crystal", (true, true, 2200), (ToolKind::Pickaxe, 1), DARK),
    eco_spec("crystal_bud_1", "base:crystal_bud_1", (false, false, 350), (ToolKind::Pickaxe, 0), BUD_1_GLOW),
    eco_spec("crystal_bud_2", "base:crystal_bud_2", (false, false, 400), (ToolKind::Pickaxe, 0), BUD_2_GLOW),
    eco_spec("crystal_bud_3", "base:crystal_bud_3", (false, false, 450), (ToolKind::Pickaxe, 0), BUD_3_GLOW),
    eco_spec("crystal_bud_4", "base:crystal_bud_4", (false, false, 500), (ToolKind::Pickaxe, 0), BUD_4_GLOW),
    eco_spec("soul_shale", "base:soul_shale", (true, true, 2000), (ToolKind::Pickaxe, 1), DARK),
    eco_spec("chiseled_soul_shale", "base:chiseled_soul_shale", (true, true, 2200), (ToolKind::Pickaxe, 1), DARK),
    eco_spec("echo_sensor", "base:echo_sensor", (true, false, 1500), (ToolKind::Shovel, 0), ECHO_GLOW),
    eco_spec("echo_shrieker", "base:echo_shrieker", (true, false, 1800), (ToolKind::Shovel, 0), ECHO_GLOW),
    eco_spec("echo_catalyst", "base:echo_catalyst", (true, true, 2000), (ToolKind::Shovel, 0), CATALYST_GLOW),
    eco_spec("sulfur_rock", "base:sulfur_rock", (true, true, 1300), (ToolKind::Pickaxe, 0), DARK),
    eco_spec("cinnabar", "base:cinnabar", (true, true, 1600), (ToolKind::Pickaxe, 1), DARK),
    eco_spec("potent_sulfur", "base:potent_sulfur", (true, true, 1400), (ToolKind::Pickaxe, 1), SULFUR_GLOW),
    eco_spec("sulfur_spike", "base:sulfur_spike", (true, false, 800), (ToolKind::Pickaxe, 0), SPIKE_GLOW),
    eco_spec("icicle", "base:icicle", (true, false, 400), (ToolKind::Pickaxe, 0), DARK),
    eco_spec("frost_cluster", "base:frost_cluster", (false, false, 400), (ToolKind::Pickaxe, 0), FROST_GLOW),
    eco_spec("brittle_ice", "base:brittle_ice", (true, false, 250), (ToolKind::Pickaxe, 0), DARK),
];

/// 六大特色洞穴生态的可选方块槽位表（缺失时回退至基础调色板方块）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaveEcologyBlocks {
    pub moss_layer: Option<BlockId>,
    pub azalea_bush: Option<BlockId>,
    pub spore_blossom: Option<BlockId>,
    pub glow_vine: Option<BlockId>,
    pub dripleaf: Option<BlockId>,
    pub dripstone_block: Option<BlockId>,
    pub dripstone_spike: Option<BlockId>,
    pub smooth_basalt: Option<BlockId>,
    pub calcite: Option<BlockId>,
    pub budding_crystal: Option<BlockId>,
    pub crystal_buds: [Option<BlockId>; 4],
    pub soul_shale: Option<BlockId>,
    pub chiseled_soul_shale: Option<BlockId>,
    pub echo_sensor: Option<BlockId>,
    pub echo_shrieker: Option<BlockId>,
    pub echo_catalyst: Option<BlockId>,
    pub sulfur_rock: Option<BlockId>,
    pub cinnabar: Option<BlockId>,
    pub potent_sulfur: Option<BlockId>,
    pub sulfur_spike: Option<BlockId>,
    pub pack_ice: Option<BlockId>,
    pub icicle: Option<BlockId>,
    pub frost_cluster: Option<BlockId>,
    pub brittle_ice: Option<BlockId>,
}

impl CaveEcologyBlocks {
    pub fn moss_layer_or(&self, p: &Palette) -> BlockId {
        self.moss_layer.unwrap_or(p.decor.moss_stone)
    }
    pub fn azalea_bush_or(&self, p: &Palette) -> BlockId {
        self.azalea_bush
            .unwrap_or_else(|| p.decor.flora(Flora::Shrub))
    }
    pub fn spore_blossom_or(&self, p: &Palette) -> BlockId {
        self.spore_blossom
            .unwrap_or_else(|| p.decor.flora(Flora::SporeBulb))
    }
    pub fn glow_vine_or(&self, p: &Palette) -> BlockId {
        self.glow_vine.unwrap_or_else(|| p.decor.flora(Flora::Vine))
    }
    pub fn dripleaf_or(&self, p: &Palette) -> BlockId {
        self.dripleaf.unwrap_or(p.decor.moss_stone)
    }
    pub fn dripstone_block_or(&self, p: &Palette) -> BlockId {
        self.dripstone_block.unwrap_or(p.decor.limestone)
    }
    pub fn dripstone_spike_or(&self, p: &Palette) -> BlockId {
        self.dripstone_spike.unwrap_or(p.decor.limestone)
    }
    pub fn smooth_basalt_or(&self, p: &Palette) -> BlockId {
        self.smooth_basalt.unwrap_or(p.lava.basalt)
    }
    pub fn calcite_or(&self, p: &Palette) -> BlockId {
        self.calcite.unwrap_or(p.decor.limestone)
    }
    pub fn budding_crystal_or(&self, p: &Palette) -> BlockId {
        self.budding_crystal.unwrap_or(p.decor.deep_stone)
    }
    pub fn crystal_bud_or(&self, stage: usize, p: &Palette) -> BlockId {
        self.crystal_buds[stage.min(3)].unwrap_or_else(|| p.decor.flora(Flora::GlowFern))
    }
    pub fn soul_shale_or(&self, p: &Palette) -> BlockId {
        self.soul_shale.unwrap_or(p.decor.deep_stone)
    }
    pub fn chiseled_soul_shale_or(&self, p: &Palette) -> BlockId {
        self.chiseled_soul_shale.unwrap_or(p.decor.deep_stone)
    }
    pub fn echo_sensor_or(&self, p: &Palette) -> BlockId {
        self.echo_sensor
            .unwrap_or_else(|| p.decor.flora(Flora::GlowFern))
    }
    pub fn echo_shrieker_or(&self, p: &Palette) -> BlockId {
        self.echo_shrieker
            .unwrap_or_else(|| p.decor.flora(Flora::SporeBulb))
    }
    pub fn echo_catalyst_or(&self, p: &Palette) -> BlockId {
        self.echo_catalyst.unwrap_or(p.decor.deep_stone)
    }
    pub fn sulfur_rock_or(&self, p: &Palette) -> BlockId {
        self.sulfur_rock.unwrap_or(p.decor.sandstone)
    }
    pub fn cinnabar_or(&self, p: &Palette) -> BlockId {
        self.cinnabar.unwrap_or(p.red_sand)
    }
    pub fn potent_sulfur_or(&self, p: &Palette) -> BlockId {
        self.potent_sulfur.unwrap_or(p.lava.basalt)
    }
    pub fn sulfur_spike_or(&self, p: &Palette) -> BlockId {
        self.sulfur_spike.unwrap_or(p.decor.sandstone)
    }
    pub fn pack_ice_or(&self, p: &Palette) -> BlockId {
        self.pack_ice.unwrap_or(p.decor.ice)
    }
    pub fn icicle_or(&self, p: &Palette) -> BlockId {
        self.icicle.unwrap_or(p.decor.ice)
    }
    pub fn frost_cluster_or(&self, p: &Palette) -> BlockId {
        self.frost_cluster
            .unwrap_or_else(|| p.decor.flora(Flora::IceBloom))
    }
    pub fn brittle_ice_or(&self, p: &Palette) -> BlockId {
        self.brittle_ice.unwrap_or(p.decor.ice)
    }
}

/// 在注册表末尾幂等追加 26 项洞穴生态方块，并同步查询既有 `base:pack_ice`。
pub fn register_cave_ecology_blocks(reg: &mut Registry) -> Result<CaveEcologyBlocks, String> {
    for s in &CAVE_ECOLOGY_BLOCK_SPECS {
        if reg.lookup(s.id).is_none() {
            let mut def = s.to_block_def(0);
            if matches!(s.short_name, "icicle" | "brittle_ice") {
                def.translucent = true;
            }
            def.harvest = Some(HarvestReq {
                kind: s.tool,
                min_tier: s.min_tier,
            });
            reg.register(def)?;
        }
    }
    Ok(lookup_cave_ecology_blocks(reg))
}

/// 按注册名无恐慌查询已有洞穴生态方块；缺失项保留 `None` 以平滑回退。
pub fn lookup_cave_ecology_blocks(reg: &dyn BlockRegistry) -> CaveEcologyBlocks {
    let get = |id: &str| reg.lookup(id);
    CaveEcologyBlocks {
        moss_layer: get("base:moss_layer"),
        azalea_bush: get("base:azalea_bush"),
        spore_blossom: get("base:spore_blossom"),
        glow_vine: get("base:glow_vine"),
        dripleaf: get("base:dripleaf"),
        dripstone_block: get("base:dripstone_block"),
        dripstone_spike: get("base:dripstone_spike"),
        smooth_basalt: get("base:smooth_basalt"),
        calcite: get("base:calcite"),
        budding_crystal: get("base:budding_crystal"),
        crystal_buds: [
            get("base:crystal_bud_1"),
            get("base:crystal_bud_2"),
            get("base:crystal_bud_3"),
            get("base:crystal_bud_4"),
        ],
        soul_shale: get("base:soul_shale"),
        chiseled_soul_shale: get("base:chiseled_soul_shale"),
        echo_sensor: get("base:echo_sensor"),
        echo_shrieker: get("base:echo_shrieker"),
        echo_catalyst: get("base:echo_catalyst"),
        sulfur_rock: get("base:sulfur_rock"),
        cinnabar: get("base:cinnabar"),
        potent_sulfur: get("base:potent_sulfur"),
        sulfur_spike: get("base:sulfur_spike"),
        pack_ice: get("base:pack_ice"),
        icicle: get("base:icicle"),
        frost_cluster: get("base:frost_cluster"),
        brittle_ice: get("base:brittle_ice"),
    }
}
