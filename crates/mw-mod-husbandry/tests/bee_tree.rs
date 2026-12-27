//! 蜂的品系树：从野蜂巢出发能配出每一种，每种蜂巢都离心得出东西。

use mw_husbandry::{bee_mutations, bee_schema, BeeRules, BEE_DATA};
use mw_mod_husbandry::WILD_HIVES;
use std::collections::BTreeSet;

#[test]
fn every_species_can_be_bred_from_wild_nests() {
    let rules = BeeRules::from_json(BEE_DATA).unwrap();
    assert!(rules.species.len() >= 80, "{}", rules.species.len());
    let mut have: BTreeSet<u16> = WILD_HIVES
        .iter()
        .map(|h| bee_schema().allele(0, h.1).unwrap())
        .collect();
    loop {
        let before = have.len();
        for m in &bee_mutations().rules {
            if have.contains(&m.parents.0) && have.contains(&m.parents.1) {
                have.insert(m.result);
            }
        }
        if have.len() == before {
            break;
        }
    }
    let missing: Vec<_> = (rules.species.iter().enumerate())
        .filter(|(i, _)| !have.contains(&(*i as u16)))
        .map(|(_, s)| &s.allele)
        .collect();
    assert!(missing.is_empty(), "配不出来：{missing:?}");
}

#[test]
fn every_comb_spins_into_something() {
    let rules = BeeRules::from_json(BEE_DATA).unwrap();
    let (items, recipes) = mw_content::default_items().unwrap();
    let used: BTreeSet<&str> = recipes
        .all()
        .iter()
        .flat_map(|r| r.ingredients())
        .map(|s| items.get(s.item).key.as_str())
        .collect();
    // 这三种出流体，走二档离心机的流体配方，不在物品配方表里。
    let fluid = ["comb_milk", "comb_oil", "comb_ferment"];
    let mut missing = Vec::new();
    for product in rules.species.iter().flat_map(|s| &s.products) {
        let key = product.item.trim_start_matches("base:");
        assert!(items.id(key).is_some(), "没有物品 {key}");
        if key.starts_with("comb_") && !used.contains(key) && !fluid.contains(&key) {
            missing.push(key.to_owned());
        }
    }
    assert!(missing.is_empty(), "没有去处的蜂巢：{missing:?}");
}
