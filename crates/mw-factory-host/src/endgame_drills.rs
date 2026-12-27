//! 批量钻机的装配：各矿根钻出什么。

use crate::industry::Industry;
use mw_mod_endgame_site::{DrillSite, Vein};
use mw_world::{BlockAccess, BlockId, BlockRegistry, Registry};
use mw_worldgen::ores::ScatteredDeposits;
use mw_worldgen::palette::{Palette, ORE_NAMES};
use std::collections::BTreeMap;

/// 与 `ORE_NAMES` 同序的矿石掉落物品名。
const ORE_ITEMS: [&str; 8] = [
    "iron_ore",
    "copper_ore",
    "coal",
    "tin_ore",
    "zinc_ore",
    "nickel_ore",
    "ore_sulfur",
    "quartz",
];

/// 扩展本土与外域矿石方块短名（物品键与方块短名相同）。
const EXTENDED_ORE_ITEMS: [&str; 9] = [
    "ore_gold",
    "ore_lead",
    "ore_silver",
    "ore_bauxite",
    "ore_chromium",
    "ore_uranium",
    "ore_titanium",
    "ore_tungsten",
    "ore_iridium",
];

/// 外域矿根成分（对齐 `mw-oredist` 的 `near`/`far`/`deep` 矿表）；主矿在宿主的物品表里不存在时跳过该矿根。
/// 例外：`ore_root_7` 的钻机产物比矿表多一味金（替掉镍）。钻机从矿根深处带出金，地面矿脉里没有。
/// `far.json` 的 `far_uranium` 与 `far_tungsten` 共用 `ore_root_8`，由 [`install_drills`] 按相邻矿块区分。
const FAR_URANIUM_VEIN: &[(&str, u32)] =
    &[("ore_uranium", 7), ("ore_nickel", 2), ("ore_sulfur", 1)];
const OUTER_ROOT_VEINS: [(&str, &[(&str, u32)]); 6] = [
    (
        "base:ore_root_5",
        &[("ore_titanium", 7), ("ore_nickel", 2), ("ore_quartz", 1)],
    ),
    (
        "base:ore_root_6",
        &[("ore_iron", 7), ("ore_copper", 2), ("ore_quartz", 1)],
    ),
    (
        "base:ore_root_7",
        &[("ore_copper", 7), ("ore_iron", 2), ("ore_gold", 1)],
    ),
    (
        "base:ore_root_8",
        &[("ore_tungsten", 7), ("ore_tin", 2), ("ore_quartz", 1)],
    ),
    (
        "base:ore_root_9",
        &[("ore_iron", 7), ("ore_nickel", 2), ("ore_sulfur", 1)],
    ),
    (
        "base:ore_root_10",
        &[("ore_iridium", 7), ("ore_silver", 2), ("ore_quartz", 1)],
    ),
];

/// 矿石方块名（带或不带 `base:`）对应的掉落物品键。
fn ore_item_key(name: &str) -> Option<&'static str> {
    let short = name.strip_prefix("base:").unwrap_or(name);
    if let Some(ore) = short.strip_prefix("ore_") {
        if let Some(at) = ORE_NAMES.iter().position(|&n| n == ore) {
            return Some(ORE_ITEMS[at]);
        }
    }
    EXTENDED_ORE_ITEMS.into_iter().find(|&b| b == short)
}

/// 把外域矿根 `ore_root_5..=10` 的成分追加进 `out`，缺主矿物品键时不登记。
fn extend_outer_veins(industry: &Industry, registry: &Registry, out: &mut BTreeMap<BlockId, Vein>) {
    let item_id = |block: &str| {
        let key = ore_item_key(block)?;
        industry.items().id(key).map(|i| i.0)
    };
    for (root, parts) in OUTER_ROOT_VEINS {
        let (Some(root_id), Some(&(main, _))) = (registry.lookup(root), parts.first()) else {
            continue;
        };
        if item_id(main).is_none() {
            continue;
        }
        let vein: Vein = parts
            .iter()
            .filter_map(|&(b, w)| Some((item_id(b)?, w)))
            .collect();
        out.entry(root_id).or_insert(vein);
    }
}

/// 宿主方块表里各矿根的成分：本土矿根来自默认矿床表，外域矿根来自 `OUTER_ROOT_VEINS`。
fn veins(industry: &Industry, registry: &Registry) -> BTreeMap<BlockId, Vein> {
    let mut probe = Registry::new();
    let Ok(palette) = Palette::register(&mut probe) else {
        return BTreeMap::new();
    };
    let here = |id: BlockId| registry.lookup(&probe.def(id)?.name);
    let item = |ore: BlockId| {
        let name = &probe.def(ore)?.name;
        let key = ore_item_key(name)?;
        industry.items().id(key).map(|i| i.0)
    };
    let mut out: BTreeMap<BlockId, Vein> = ScatteredDeposits::native_default(&palette)
        .kinds
        .iter()
        .filter_map(|k| {
            let parts = std::iter::once(k.main)
                .chain(k.companions.iter().copied())
                .chain(k.trace);
            let vein: Vein = parts.filter_map(|(b, w)| Some((item(b)?, w))).collect();
            Some((here(k.root)?, vein))
        })
        .collect();
    extend_outer_veins(industry, registry, &mut out);
    out
}

/// 把批量钻机客户端装进工厂。
pub(crate) fn install_drills(industry: &mut Industry, registry: &Registry) -> DrillSite {
    let veins = veins(industry, registry);
    let item_id = |b: &str| ore_item_key(b).and_then(|k| industry.items().id(k).map(|i| i.0));
    let u_vein: Vein = item_id("ore_uranium").map_or_else(Vec::new, |_| {
        FAR_URANIUM_VEIN
            .iter()
            .filter_map(|&(b, w)| Some((item_id(b)?, w)))
            .collect()
    });
    let (root8, u_blk, w_blk) = (
        registry.lookup("base:ore_root_8"),
        registry.lookup("base:ore_uranium"),
        registry.lookup("base:ore_tungsten"),
    );
    let site = DrillSite::install(&mut industry.shop.factory, registry, veins);
    let (Some(r8), Some(ub), false) = (root8, u_blk, u_vein.is_empty()) else {
        return site;
    };
    site.with_vein_picker(move |world, root, below| {
        let (mut u, mut w) = (0usize, 0usize);
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]] {
            let b = world.block(root.offset(d));
            u += usize::from(b == Some(ub));
            w += usize::from(w_blk.is_some() && b == w_blk);
        }
        (below == r8 && u > w).then(|| u_vein.clone())
    })
}
