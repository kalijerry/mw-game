//! 挖、剪、种、打、舀得到的东西。表都来自实际结算用的那一份。

use super::Book;
use mw_items::source::Way;
use mw_sandbox::mapping::{
    item_for_block, DROP_OVERRIDES, LEAF_FRUIT, LEAF_SAPLINGS, NATIVE_SAPLING, RENAMED, SEED_GRASS,
    SHEARS_HARVEST, WILD_SEEDS,
};

const SHEARS: &str = "shears";

pub(super) fn add(b: &mut Book<'_>) {
    for block in SHEARS_HARVEST {
        if let Some(item) = item_for_block(b.items, block) {
            b.add(&item, Way::Mine, &[SHEARS], "shears");
        }
    }
    for (block, item) in DROP_OVERRIDES {
        match item_for_block(b.items, block) {
            Some(from) if from != item => b.add(item, Way::Mine, &[&from], "mine"),
            _ => b.add(item, Way::Mine, &[], "mine_ore"),
        }
    }
    // 方块名和物品名不同、又不能原样放回的：挖世界里的矿脉和野生植物。
    for (block, item, place) in RENAMED {
        if place || block.ends_with(item) || block.starts_with("base:campfire") {
            continue;
        }
        if block.starts_with("base:ore_") {
            b.add(item, Way::Mine, &[], "mine_ore");
        } else if ["base:shrub", "base:fern", "base:dry_tuft", "base:snow_tuft"].contains(&block)
            || block == "base:reed"
            || block == "base:cattail"
        {
            b.add(item, Way::Mine, &[], "mine_plant");
        }
    }
    for grass in SEED_GRASS {
        let Some(from) = item_for_block(b.items, grass) else {
            continue;
        };
        b.add("fiber", Way::Mine, &[&from], "clear");
        for seed in WILD_SEEDS.iter().chain(&["seed_wheat"]) {
            b.add(seed, Way::Mine, &[&from], "seed");
        }
    }
    for (leaves, sapling) in LEAF_SAPLINGS {
        if let Some(from) = item_for_block(b.items, leaves) {
            b.add(sapling, Way::Mine, &[&from], "sapling");
            b.add(
                NATIVE_SAPLING,
                Way::Mine,
                &[&from, "tool_grafter"],
                "sapling",
            );
        }
    }
    for (leaves, fruit) in LEAF_FRUIT {
        if let Some(from) = item_for_block(b.items, leaves) {
            b.add(fruit, Way::Mine, &[&from], "fruit");
        }
    }
    #[cfg(feature = "farm")]
    farm(b);
    b.add(
        mw_sandbox::fishing::CATCH_ITEM,
        Way::Interact,
        &[mw_sandbox::fishing::ROD_ITEM],
        "fishing",
    );
    #[cfg(feature = "combat")]
    {
        b.add("chitin", Way::Mob, &[], "crawler");
        b.add("membrane", Way::Mob, &[], "glider");
    }
    #[cfg(feature = "combat")]
    for item in [
        mw_mod_combat::host::BONE_ITEM,
        mw_mod_combat::host::SHOCK_POWDER_ITEM,
    ] {
        b.add(item, Way::Mob, &[], "mob");
    }
}

#[cfg(feature = "farm")]
fn farm(b: &mut Book<'_>) {
    use mw_mod_farm::host::{broken_yield, BERRY_BUSH, FIBER_GRASS, FIELD_CROPS, SCRAPER};
    for crop in &FIELD_CROPS {
        b.add(crop.produce, Way::Farm, &[crop.seed], "crop");
    }
    for bush in [BERRY_BUSH, FIBER_GRASS] {
        if let Some((item, _)) = broken_yield(bush) {
            b.add(item, Way::Mine, &[], "wild_plant");
        }
    }
    b.add("seed_fiber", Way::Interact, &[], "fiber_seed");
    b.add("resin", Way::Interact, &[SCRAPER], "resin");
}
