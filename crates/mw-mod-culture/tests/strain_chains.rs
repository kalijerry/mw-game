//! 每种菌种要吃的固体料都能从页面放进去，出的固体成品都能拿出站。
use mw_culture::VatRules;
use mw_mod_culture::SUPPLY_ITEMS;

/// 流体走管路或留在站里给实验用，不经背包。
const FLUIDS: [&str; 3] = ["water", "ethanol", "fluid_extract"];

#[test]
fn every_solid_input_can_be_supplied() {
    let rules = VatRules::from_json(include_str!("../data/strains.json")).unwrap();
    for strain in &rules.strains {
        for (key, _) in &strain.recipe.inputs {
            let key = key.as_str();
            assert!(
                FLUIDS.contains(&key) || SUPPLY_ITEMS.contains(&key),
                "{}: {key}",
                strain.id
            );
        }
    }
}
