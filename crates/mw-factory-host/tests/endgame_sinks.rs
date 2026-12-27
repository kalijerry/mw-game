//! 终局站点和催化合金的产物都有去处：配方、别的炼法或冷却器至少有一处要它。

use std::collections::BTreeSet;

use mw_content::shard_items::HOT_INGOTS;
use mw_mod_endgame_site::{CATALYST_SMELTS, STAR_FORGE_SMELT};

/// 不进配方表也算有用的产物：钢锭由钢铁厂和压机收。
const USED_ELSEWHERE: [&str; 1] = ["ingot_steel"];

#[test]
fn site_outputs_and_catalyst_forms_are_consumed() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    let mut used: BTreeSet<&str> = recipes
        .all()
        .iter()
        .flat_map(|r| r.ingredients())
        .map(|s| items.get(s.item).key.as_str())
        .collect();
    used.extend(USED_ELSEWHERE);
    used.extend(HOT_INGOTS.iter().map(|h| h.0));
    used.extend(
        CATALYST_SMELTS
            .iter()
            .flat_map(|s| s.inputs.iter().map(|&(k, _)| k)),
    );
    used.extend(STAR_FORGE_SMELT.iter().map(|&(from, _)| from));
    let made = STAR_FORGE_SMELT
        .iter()
        .map(|&(_, to)| to)
        .chain(CATALYST_SMELTS.iter().map(|s| s.output.0))
        .chain([
            "catalyst_alloy_plate",
            "catalyst_alloy_rod",
            "catalyst_alloy_wire",
            "catalyst_alloy_gear",
            "catalyst_alloy_tube",
            "catalyst_alloy_dust",
            "catalyst_alloy_tiny_dust",
        ]);
    let dead: BTreeSet<&str> = made.filter(|k| !used.contains(k)).collect();
    assert!(dead.is_empty(), "这些产物没有任何去处：{dead:?}");
}
