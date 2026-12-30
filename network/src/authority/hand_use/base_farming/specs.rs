//! 纯底座农耕、树苗、堆肥与野生植物在宿主流水规则表中的破坏规格补缺。

use crate::authority::block_table::BlockTable;
use mw_mod_terrain::BreakSpec;
use mw_sandbox::farming_blocks::{
    BASE_CROPS, BASE_SAPLINGS, BERRY_BUSH_PICKED, CAVE_CRYSTAL, CAVE_MOSS, COMPOSTER, FARMLAND,
    FLORA_KELP, GLOW_BERRY_VINE, GLOW_BERRY_VINE_LIT, GLOW_MUSHROOM, MELON, MOSS_BLOCK, MYCELIUM,
    PUMPKIN, TRUNK_FUNGUS, TRUNK_FUNGUS_LARGE,
};

fn spec(name: &str, hardness_ms: u32, drops: &[(&str, u32)]) -> BreakSpec {
    BreakSpec {
        name: name.to_owned(),
        hardness_ms,
        tool: None,
        min_tier: 0,
        drops: drops.iter().map(|&(k, n)| (k.to_owned(), n)).collect(),
        container: None,
    }
}

fn crop_drops(crop: &str, stage: usize) -> Vec<(&'static str, u32)> {
    let (produce, seed) = match crop {
        "wheat" => ("produce_wheat", "seed_wheat"),
        "carrot" => ("produce_carrot", "seed_carrot"),
        "potato" => ("produce_potato", "seed_potato"),
        "beet" => ("produce_beet", "seed_beet"),
        "pumpkin" => ("produce_pumpkin", "seed_pumpkin"),
        "melon" => ("produce_melon", "seed_melon"),
        "cane" => ("produce_cane", "seed_cane"),
        "bamboo" => ("produce_bamboo", "seed_bamboo"),
        _ => return Vec::new(),
    };
    if stage == 4 {
        vec![(produce, 2), (seed, 2)]
    } else {
        vec![(seed, 1)]
    }
}

/// 在纯底座模式下补齐农耕、堆肥桶、树苗及特殊植物的破坏规格与可通行属性。
/// 若 `farm` 包已接线并覆盖了自身方块，请仅在 `!farm_active` 时覆盖作物与耕地，其余底座独有块照常补齐。
pub(in crate::authority) fn apply_base_specs(table: &mut BlockTable, farm_active: bool) {
    table.override_block(COMPOSTER, spec(COMPOSTER, 600, &[("composter", 1)]), true);
    table.override_block(MELON, spec(MELON, 1000, &[("produce_melon", 3)]), true);
    table.override_block(
        PUMPKIN,
        spec(PUMPKIN, 1000, &[("produce_pumpkin", 1)]),
        true,
    );
    table.override_block(MYCELIUM, spec(MYCELIUM, 600, &[("dirt", 1)]), true);
    table.override_block(
        MOSS_BLOCK,
        spec(MOSS_BLOCK, 200, &[("moss_block", 1)]),
        true,
    );
    table.override_block(FLORA_KELP, spec(FLORA_KELP, 0, &[("kelp", 1)]), false);
    table.override_block(CAVE_MOSS, spec(CAVE_MOSS, 0, &[("moss_block", 1)]), false);
    table.override_block(GLOW_MUSHROOM, spec(GLOW_MUSHROOM, 0, &[]), false);
    table.override_block(CAVE_CRYSTAL, spec(CAVE_CRYSTAL, 0, &[]), false);
    table.override_block(GLOW_BERRY_VINE, spec(GLOW_BERRY_VINE, 0, &[]), false);
    table.override_block(
        GLOW_BERRY_VINE_LIT,
        spec(GLOW_BERRY_VINE_LIT, 0, &[("glow_berry", 1)]),
        false,
    );
    table.override_block(
        TRUNK_FUNGUS,
        spec(TRUNK_FUNGUS, 0, &[("trunk_fungus", 1)]),
        false,
    );
    table.override_block(
        TRUNK_FUNGUS_LARGE,
        spec(TRUNK_FUNGUS_LARGE, 0, &[("trunk_fungus", 2)]),
        false,
    );

    if farm_active {
        return;
    }

    table.override_block(FARMLAND, spec(FARMLAND, 600, &[("dirt", 1)]), true);
    table.override_block(
        "base:wild_berry_bush",
        spec("base:wild_berry_bush", 0, &[("berry", 1)]),
        false,
    );
    table.override_block(BERRY_BUSH_PICKED, spec(BERRY_BUSH_PICKED, 0, &[]), false);
    for crop in BASE_CROPS {
        for stage in 1..=4usize {
            let name = format!("base:crop_{crop}_s{stage}");
            let owned = crop_drops(crop, stage);
            let pairs: Vec<_> = owned.into_iter().collect();
            table.override_block(&name, spec(&name, 0, &pairs), false);
        }
    }
    for name in BASE_SAPLINGS {
        let item = name.strip_prefix("base:").unwrap_or(name);
        table.override_block(name, spec(name, 0, &[(item, 1)]), false);
    }
}
