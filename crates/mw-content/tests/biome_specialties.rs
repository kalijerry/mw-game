//! 每个地貌带的特产都有自己的一道工序（#4896）。

const NAMES: [&str; 18] = [
    "red_crystal",
    "resin_vine",
    "frost_moss",
    "resin_knot",
    "saltbush",
    "blue_flax",
    "heather",
    "water_willow",
    "peat_clod",
    "snow_salt",
    "magnet_weed",
    "oil_spike",
    "nectar_cup",
    "tannin_bark",
    "latex_gourd",
    "wax_berry",
    "birch_curl",
    "gilt_fungus",
];

#[test]
fn every_biome_specialty_feeds_a_recipe_of_its_own() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut products = std::collections::BTreeSet::new();
    for name in NAMES {
        let input = items
            .id(&format!("specialty_{name}"))
            .unwrap_or_else(|| panic!("缺 {name}"));
        let used = recipes
            .all()
            .iter()
            .find(|r| r.ingredients().iter().any(|i| i.item == input))
            .unwrap_or_else(|| panic!("{name} 没有工序"));
        products.insert((used.station.clone(), used.output.item));
    }
    assert_eq!(products.len(), 18, "有两样特产做的是同一道工序");
}
