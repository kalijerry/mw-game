//! 纺织链：从野生纤维一路做到工业用布，并接进现有用途。
#![cfg(feature = "factory")]
use std::collections::BTreeSet;

#[test]
fn industrial_cloth_is_reachable_from_wild_fiber_and_feeds_existing_products() {
    let (items, recipes) = mw_play::default_items().expect("物品与配方表应能装配");
    let key = |id| items.get(id).key.clone();
    let uses = |input: &str, output: &str| {
        recipes.all().iter().any(|r| {
            key(r.output.item) == output && r.ingredients().iter().any(|s| key(s.item) == input)
        })
    };
    for (input, output) in [
        ("fiber", "retted_fiber"),
        ("retted_fiber", "fine_yarn"),
        ("fine_yarn", "canvas"),
        ("cloth", "filter_cloth"),
        ("fine_yarn", "insulating_tape"),
        ("canvas", "drive_belt"),
        ("filter_cloth", "separator_film"),
        ("insulating_tape", "cable"),
        ("drive_belt", "conveyor"),
        ("canvas", "vehicle_wing"),
        ("cloth", "bleached_cloth"),
        ("retted_fiber", "carded_sliver"),
        ("carded_sliver", "fine_yarn"),
        ("fine_yarn", "ply_yarn"),
        ("ply_yarn", "canvas"),
        ("bleached_cloth", "cloth_blue"),
        ("bleached_cloth", "glider"),
        ("fine_yarn", "twill_cloth"),
        ("twill_cloth", "field_bedroll"),
        ("cloth", "wood_pulp"),
        ("filter_cloth", "wood_pulp"),
    ] {
        assert!(uses(input, output), "缺 {input} → {output}");
    }
    let have = mw_content::survival::reachable(&items, &recipes, |_| true).unwrap();
    let missing: BTreeSet<&str> = [
        "retted_fiber",
        "fine_yarn",
        "canvas",
        "filter_cloth",
        "insulating_tape",
        "drive_belt",
        "bleached_cloth",
        "carded_sliver",
        "ply_yarn",
    ]
    .into_iter()
    .filter(|k| !have.contains(*k))
    .collect();
    assert!(missing.is_empty(), "从原料做不出来: {missing:?}");
}

#[test]
fn chlorine_bleaching_leaves_wastewater_that_can_be_treated() {
    let book = mw_content::station_book().expect("流体配方应能读取");
    let bleach = book
        .fluids()
        .iter()
        .find(|f| f.items_out.iter().any(|(k, _)| k == "bleached_cloth"))
        .expect("应有氯漂配方");
    let waste = &bleach.fluids_out[0].0;
    assert!(
        book.fluids()
            .iter()
            .any(|f| f.fluids_in.iter().any(|(k, _)| k == waste)),
        "漂白废水没有去处"
    );
}
