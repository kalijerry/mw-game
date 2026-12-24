//! 结构里的箱子：默认世界的地下遗迹，和边境世界的据点。

use super::Book;
use mw_items::source::Way;

/// 据点箱子按种子抽取，抽这么多座就能见全各种物品。
const SAMPLES: u64 = 64;

pub(super) fn add(b: &mut Book<'_>) {
    for item in mw_ruins::home_loot_items() {
        b.add(item, Way::Structure, &[], "ruin_chest");
    }
    sites(b);
}

fn sites(b: &mut Book<'_>) {
    use mw_sites as s;
    let huts = [
        (s::CHEST_FISHERY_MAIN, "hut_chest"),
        (s::CHEST_FISHERY_SUNKEN, "hut_chest"),
        (s::CHEST_QUARRY_ORE, "hut_chest"),
        (s::CHEST_CANOPY_SUPPLY, "hut_chest"),
        (s::CHEST_TUNDRA_LARDER, "hut_chest"),
        (s::CHEST_WINDCATCHER_WATER, "hut_chest"),
        (s::CHEST_KILN_FUEL, "hut_chest"),
    ];
    let towers = [
        s::CHEST_BEACON_SUPPLY,
        s::CHEST_OBS_ARCHIVE,
        s::CHEST_VIADUCT_HANGING,
        s::CHEST_GEOTHERMAL_CACHE,
        s::CHEST_SKYWATCH_TOP_A,
        s::CHEST_SKYWATCH_TOP_B,
    ];
    let dungeons = (0x201..=0x20C).chain(0x211..=0x214);
    let version = s::SITE_VERSION;
    for site in 0..SAMPLES {
        for (tag, note) in huts {
            for e in s::hut_chest_loot(0, version, site, tag) {
                b.add(e.item, Way::Structure, &[], note);
            }
        }
        for tag in towers {
            for e in s::tower_chest_loot(0, version, site, tag) {
                b.add(e.item, Way::Structure, &[], "tower_chest");
            }
        }
        for tag in dungeons.clone() {
            for e in s::dungeon_chest_loot(0, version, site, 0, tag) {
                b.add(e.item, Way::Structure, &[], "dungeon_chest");
            }
        }
    }
}
