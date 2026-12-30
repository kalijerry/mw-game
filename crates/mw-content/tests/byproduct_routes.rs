//! Recovery routes in the recipe lookup use installed industrial recipes.

use mw_content::{default_items, shard_items};

#[test]
fn representative_byproducts_feed_the_next_industrial_step() {
    let (items, recipes) = default_items().unwrap();
    let paths: &[(&str, &[&str], &str)] = &[
        (
            "tailings",
            &["shardm_ore_separate_iron", "shardm_ore_wash_iron"],
            "powder_iron",
        ),
        (
            "slag",
            &["shardm_route_slag_iron", "shardm_ore_wash_iron"],
            "powder_iron",
        ),
        (
            "soot",
            &["shardm_route_soot_zinc", "shardm_grade_smelt_powder_zinc"],
            "ingot_zinc",
        ),
        (
            "powder_sulfur",
            &["shardm_route_reagent", "shardm_route_float_washed_iron"],
            "concentrate_iron",
        ),
        (
            "powder_nickel",
            &["shardm_route_nickel_dust"],
            "ingot_nickel",
        ),
    ];
    let byproducts = shard_items::ore_byproducts()
        .into_iter()
        .chain(shard_items::ore_route_byproducts())
        .collect::<Vec<_>>();
    for &(origin, path, output) in paths {
        assert!(byproducts.iter().any(|(id, item, count)| {
            item == origin && *count > 0 && recipes.get(id).is_some()
        }));
        let mut input = items.id(origin).unwrap();
        for id in path {
            let recipe = recipes.get(id).unwrap();
            assert!(recipe.ingredients().iter().any(|s| s.item == input));
            input = recipe.output.item;
        }
        assert_eq!(input, items.id(output).unwrap());
    }
    for (last, origin) in [
        ("shardm_ore_wash_iron", "tailings"),
        ("shardm_route_float_washed_iron", "powder_sulfur"),
    ] {
        assert!(byproducts
            .iter()
            .any(|(id, item, count)| { id == last && item == origin && *count > 0 }));
    }
}
