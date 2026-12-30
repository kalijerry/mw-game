//! 底座 16 色染色建筑方块与遮光玻璃尾追加定义（仅补齐缺失的 8 色，共 +57 `BlockId`）。
//!
//! 通过 [`crate::building_ext::register_building_extensions`] 在纯底座基线末尾幂等追加，
//! 保留既有 8 色布块、地毯、玻璃、玻璃板与旗帜的定义和历史 `BlockId` 零偏移。

use mw_world::{BlockId, BlockRegistry, Registry};

use crate::construction::{boxed, solid};

/// 既有 8 色之外补齐的 8 种染料颜色短标识（顺序与 `building_palette::DyeColor` 一致）。
pub const EXTRA_COLORS: [&str; 8] = [
    "light_gray",
    "gray",
    "brown",
    "lime",
    "cyan",
    "light_blue",
    "magenta",
    "pink",
];

/// 遮光玻璃方块名（实心阻光，保留光学玻璃归类）。
pub const TINTED_GLASS: &str = "base:tinted_glass";

/// 补齐的 8 色旗帜方块定义：`(方块名, 显示名, RGB 颜色)`。
pub const EXTRA_BANNERS: [(&str, &str, [u8; 3]); 8] = [
    ("base:banner_light_gray", "浅灰色旗帜", [0x9D, 0x9D, 0x97]),
    ("base:banner_gray", "灰色旗帜", [0x47, 0x4F, 0x52]),
    ("base:banner_brown", "棕色旗帜", [0x83, 0x54, 0x32]),
    ("base:banner_lime", "黄绿色旗帜", [0x80, 0xC7, 0x1F]),
    ("base:banner_cyan", "青色旗帜", [0x16, 0x9C, 0x9C]),
    ("base:banner_light_blue", "淡蓝色旗帜", [0x3A, 0xB3, 0xDA]),
    ("base:banner_magenta", "品红色旗帜", [0xC7, 0x4E, 0xBD]),
    ("base:banner_pink", "粉色旗帜", [0xF3, 0x8B, 0xAA]),
];

/// 4 类玻璃方块前缀：有缝/无缝的整块与薄板。
const GLASS_KINDS: [(&str, bool); 4] = [
    ("glass", false),
    ("sheet_glass", false),
    ("glass_pane", true),
    ("sheet_glass_pane", true),
];

/// 与 `construction.rs` 一致的贴地地毯外形。
const CARPET_BOX: [[[u8; 3]; 2]; 1] = [[[0, 0, 0], [32, 2, 32]]];
/// 与 `glass.rs` 一致的玻璃薄板立柱外形。
const PANE_POST: [[[u8; 3]; 2]; 1] = [[[14, 0, 14], [18, 32, 18]]];

/// 若方块属于本次补齐的 8 色旗帜，返回其地图地标颜色与显示名。
pub fn extra_banner_info(name: &str) -> Option<([u8; 3], &'static str)> {
    EXTRA_BANNERS
        .iter()
        .find(|(b, _, _)| *b == name)
        .map(|(_, label, color)| (*color, *label))
}

/// 判断方块名是否为遮光玻璃。
pub fn is_tinted_glass(name: &str) -> bool {
    name == TINTED_GLASS
}

/// 按登记顺序列出全部 57 个新增方块稳定名。
pub fn all_block_names() -> Vec<String> {
    let mut names = Vec::with_capacity(57);
    for color in EXTRA_COLORS {
        names.push(format!("base:cloth_{color}"));
    }
    for color in EXTRA_COLORS {
        names.push(format!("base:carpet_{color}"));
    }
    for (kind, _) in GLASS_KINDS {
        for color in EXTRA_COLORS {
            names.push(format!("base:{kind}_{color}"));
        }
    }
    names.push(TINTED_GLASS.to_owned());
    for (name, _, _) in EXTRA_BANNERS {
        names.push(name.to_owned());
    }
    names
}

/// 幂等尾追加缺失的 8 色布块、地毯、4 类玻璃/玻璃板、遮光玻璃与旗帜（共 57 个方块）。
pub fn register_building_colors(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut added = Vec::new();
    for color in EXTRA_COLORS {
        let name = format!("base:cloth_{color}");
        if reg.lookup(&name).is_some() {
            continue;
        }
        let def = solid(reg, &name, None)?;
        added.push(reg.register(def)?);
    }
    for color in EXTRA_COLORS {
        let name = format!("base:carpet_{color}");
        if reg.lookup(&name).is_some() {
            continue;
        }
        let mut def = solid(reg, &name, None)?;
        def.solid = false;
        boxed(reg, &mut def, &CARPET_BOX);
        added.push(reg.register(def)?);
    }
    for (kind, pane) in GLASS_KINDS {
        for color in EXTRA_COLORS {
            let name = format!("base:{kind}_{color}");
            if reg.lookup(&name).is_some() {
                continue;
            }
            let mut def = solid(reg, &name, None)?;
            def.opaque = false;
            if pane {
                boxed(reg, &mut def, &PANE_POST);
            }
            added.push(reg.register(def)?);
        }
    }
    if reg.lookup(TINTED_GLASS).is_none() {
        let mut def = solid(reg, TINTED_GLASS, None)?;
        // 遮光玻璃保留实体碰撞并显式阻断光照透过。
        def.solid = true;
        def.opaque = true;
        added.push(reg.register(def)?);
    }
    for (name, _, _) in EXTRA_BANNERS {
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = solid(reg, name, None)?;
        def.solid = false;
        def.opaque = false;
        def.usable = true;
        def.break_ms = 500;
        added.push(reg.register(def)?);
    }
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building_palette::DyeColor;
    use crate::{append_items, append_tool_tail, construction};
    use mw_items::Catalog;
    use mw_world::{BlockDef, Shape};
    use std::collections::BTreeSet;

    fn base_registry() -> Registry {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        crate::blocks::register_basic_blocks(&mut reg).unwrap();
        crate::doors::register_door_blocks(&mut reg).unwrap();
        crate::bed::register_bed_block(&mut reg).unwrap();
        crate::charge::register_charge_blocks(&mut reg).unwrap();
        crate::hopper::register_hopper_blocks(&mut reg).unwrap();
        crate::crafter::register_crafter_block(&mut reg).unwrap();
        construction::register_construction_blocks(&mut reg).unwrap();
        crate::rail::register_rail_blocks(&mut reg).unwrap();
        crate::campfire::register_campfire_blocks(&mut reg).unwrap();
        crate::casting_bed::register_casting_blocks(&mut reg).unwrap();
        crate::enchant::register_enchant_blocks(&mut reg).unwrap();
        crate::mainline_blocks::register_mainline_blocks(&mut reg).unwrap();
        crate::utility_blocks::register_utility_blocks(&mut reg).unwrap();
        crate::omni::register_omni_block(&mut reg).unwrap();
        crate::emitter::register_emitter_blocks(&mut reg).unwrap();
        crate::cartography::register_cartography_blocks(&mut reg).unwrap();
        crate::brewing::register_brewing_blocks(&mut reg).unwrap();
        crate::farming_blocks::register_farming_blocks(&mut reg).unwrap();
        crate::camping::register_camping_tail(&mut reg).unwrap();
        crate::jukebox::register_jukebox_block(&mut reg).unwrap();
        crate::storage_blocks::register_storage_blocks(&mut reg).unwrap();
        crate::copper_golem::register_copper_golem_blocks(&mut reg).unwrap();
        reg
    }

    fn snapshot(reg: &Registry) -> Vec<(BlockId, String)> {
        (0..reg.len())
            .map(|i| {
                let id = BlockId(i as u32);
                (id, reg.def(id).unwrap().name.clone())
            })
            .collect()
    }

    #[test]
    fn colors_cover_all_sixteen_without_overlap() {
        let mut all = BTreeSet::new();
        for c in construction::COLORS {
            let slug = if c == "purple" { "violet" } else { c };
            assert!(all.insert(slug), "duplicate color {slug}");
        }
        for c in EXTRA_COLORS {
            assert!(all.insert(c), "overlap with existing color {c}");
        }
        let palette: BTreeSet<&str> = DyeColor::ALL.into_iter().map(DyeColor::slug).collect();
        assert_eq!(all, palette);
        assert_eq!(all_block_names().len(), 57);
    }

    #[test]
    fn register_building_colors_appends_fifty_seven_idempotently() {
        let mut reg = base_registry();
        let before = snapshot(&reg);

        let first = crate::building_ext::register_building_extensions(&mut reg).unwrap();
        let second = crate::building_ext::register_building_extensions(&mut reg).unwrap();
        let after = snapshot(&reg);

        assert_eq!(first.len(), 57);
        assert!(second.is_empty());
        assert_eq!(after.len(), before.len() + 57);
        assert_eq!(&after[..before.len()], before.as_slice());
        let names: Vec<String> = first
            .iter()
            .map(|&id| {
                assert!(id.0 as usize >= before.len());
                reg.def(id).unwrap().name.clone()
            })
            .collect();
        assert_eq!(names, all_block_names());

        // 核对各类方块的物理与光学属性。
        let cloth = reg.def(reg.lookup("base:cloth_lime").unwrap()).unwrap();
        assert!(cloth.solid && cloth.opaque);
        let carpet = reg.def(reg.lookup("base:carpet_pink").unwrap()).unwrap();
        assert!(!carpet.solid && !carpet.opaque && matches!(carpet.shape, Shape::Boxes(_)));
        let glass = reg.def(reg.lookup("base:glass_cyan").unwrap()).unwrap();
        assert!(glass.solid && !glass.opaque);
        let pane = reg
            .def(reg.lookup("base:sheet_glass_pane_magenta").unwrap())
            .unwrap();
        assert!(pane.solid && !pane.opaque && matches!(pane.shape, Shape::Boxes(_)));
        let tinted = reg.def(reg.lookup(TINTED_GLASS).unwrap()).unwrap();
        assert!(tinted.solid && tinted.opaque && is_tinted_glass(TINTED_GLASS));
        let banner = reg.def(reg.lookup("base:banner_gray").unwrap()).unwrap();
        assert!(!banner.solid && !banner.opaque && banner.usable);
        assert_eq!(
            extra_banner_info("base:banner_gray"),
            Some(([0x47, 0x4F, 0x52], "灰色旗帜"))
        );
        assert_eq!(extra_banner_info("base:banner_white"), None);
    }

    #[test]
    fn building_colors16_theme_loads_standalone_and_with_pre_registered_dyes() {
        // 纯底座直接装载：缺失染料、57 个方块与全部配方齐全。
        let (items, recipes) = crate::builtin().unwrap();
        for dye in ["dye_lime", "dye_cyan", "dye_magenta"] {
            assert!(items.id(dye).is_some(), "missing {dye}");
        }
        for full_name in all_block_names() {
            let key = full_name.strip_prefix("base:").unwrap();
            assert!(items.id(key).is_some(), "missing item {key}");
            assert!(
                !recipes.makers(items.id(key).unwrap()).is_empty(),
                "missing recipe for {key}"
            );
        }

        // 模拟可选玩法包先登记同名染料：经 append_missing 去重且保留原编号。
        let mut catalog = Catalog::default();
        append_items(&mut catalog).unwrap();
        catalog
            .append(
                r#"{"items":[
                    {"key":"dye_lime","name":"黄绿染料","category":"material"},
                    {"key":"dye_cyan","name":"青染料","category":"material"},
                    {"key":"dye_magenta","name":"品红染料","category":"material"}
                ]}"#,
                r#"{"recipes":[]}"#,
            )
            .unwrap();
        let lime_before = catalog.item_keys().position(|k| k == "dye_lime").unwrap();
        append_tool_tail(&mut catalog).unwrap();
        append_tool_tail(&mut catalog).unwrap();
        let (items, _) = catalog.build().unwrap();
        assert_eq!(
            items.id("dye_lime").map(|id| id.0 as usize),
            Some(lime_before)
        );
        assert!(items.id("tinted_glass").is_some());
        assert!(items.id("banner_light_gray").is_some());
    }
}
