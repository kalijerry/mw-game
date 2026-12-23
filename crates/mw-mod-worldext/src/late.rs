//! 方块名单：世界后期地形阶段的方块与编号查询，以及区域表、设备的登记。

use mw_oredist::RegionTable;
use mw_world::{BlockDef, BlockRegistry, Registry};
use mw_worldgen::LateBlocks;
use std::collections::BTreeSet;

/// 世界后期地形阶段用到的方块（地貌带、地形生成分片），排在旧的额外方块之后追加，已有编号不变。
pub(crate) const LATE: &[&str] = &[
    "hardpan",
    "mud",
    "crag_rock",
    "stone_banded",
    "flora_cattail",
    "flora_kelp",
    "flora_leaf_pile",
    "flora_water_lily",
    "flora_water_weed",
    "stalagmite",
    "stalactite",
    "cave_moss",
    "glow_mushroom",
    "cave_crystal",
    "landmark_boulder",
    "landmark_spire",
    "landmark_arch",
    // 放置规则（#1669）追加：遗迹档案柜、外域露头、基础矿露头。只在末尾追加，不改已有顺序。
    "ruin_archive",
    "ruin_archive_far",
    "ruin_archive_deep",
    "outcrop_titanium",
    "outcrop_tungsten",
    "outcrop_iridium",
    "outcrop_reef_crystal",
    "outcrop_reef_slag",
    "outcrop_generic",
    "outcrop_iron",
    "outcrop_copper",
    "outcrop_coal",
    "outcrop_tin",
    "outcrop_zinc",
    "outcrop_nickel",
    "outcrop_sulfur",
    "outcrop_quartz",
    "outcrop_gold",
    "outcrop_lead",
    "outcrop_silver",
    // S02 收口追加：铝土、铬、铀专属露头与金/铅矿块，排在末尾不改既有编号。
    "outcrop_bauxite",
    "outcrop_chromium",
    "outcrop_uranium",
    "ore_gold",
    "ore_lead",
];

/// 由其他模块登记的方块：照常进 `Generators` 的方块表，但不再进运行时的登记名单，免得重复登记。
pub(crate) const OWNED_ELSEWHERE: &[&str] = &["outcrop_generic"];

/// 按名称查出后期地形阶段的方块编号。
pub(crate) fn late_blocks(blocks: &Registry) -> Result<LateBlocks, String> {
    let id = |name: &str| {
        blocks
            .lookup(&format!("base:{name}"))
            .ok_or_else(|| format!("区域缺失方块 {name}"))
    };
    Ok(LateBlocks {
        mud: id("mud")?,
        hardpan: id("hardpan")?,
        crag: id("crag_rock")?,
        banded: id("stone_banded")?,
        cattail: id("flora_cattail")?,
        kelp: id("flora_kelp")?,
        leaf_pile: id("flora_leaf_pile")?,
        water_lily: id("flora_water_lily")?,
        water_weed: id("flora_water_weed")?,
        stalagmite: id("stalagmite")?,
        stalactite: id("stalactite")?,
        cave_moss: id("cave_moss")?,
        glow_mushroom: id("glow_mushroom")?,
        cave_crystal: id("cave_crystal")?,
        boulder: id("landmark_boulder")?,
        spire: id("landmark_spire")?,
        arch: id("landmark_arch")?,
    })
}

pub(crate) fn add_names(t: &RegionTable, names: &mut BTreeSet<String>) {
    for k in &t.kinds {
        names.insert(format!("ore_root_{}", k.root));
        names.extend(k.parts().map(|p| p.0.clone()));
    }
    if t.scatter.is_some() {
        names.insert(format!("ore_scatter_{}", t.region));
    }
}

pub(crate) fn register_devices(blocks: &mut Registry, structures: &[&str]) -> Result<(), String> {
    mw_machine::register_machine_blocks(blocks)?;
    mw_vault::register_vault_blocks(blocks)?;
    for &name in structures {
        blocks.register(BlockDef::solid(name, 0))?;
    }
    Ok(())
}

/// 按区域表为显式 `v2` 矿脉耦合路径构建 [`mw_worldgen::WorldGen`]。
pub(crate) fn build_region_v2_veins(
    seed: i64,
    name: &str,
    palette: mw_worldgen::Palette,
    blocks: &Registry,
) -> Option<mw_worldgen::WorldGen> {
    let tables = mw_oredist::builtin_tables().ok()?;
    let table = tables.into_iter().find(|t| t.region == name)?;
    if table.kinds.is_empty() {
        return None;
    }
    let lookup = |key: &str| blocks.lookup(&format!("base:{key}"));
    let mut g = mw_worldgen::WorldGen::standard_v2_veins(seed, palette);
    g.deposits = Box::new(mw_oredist::RegionDeposits::standard(&table, &lookup).ok()?);
    Some(g)
}
