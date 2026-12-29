//! `sources` 模块单元测试。

use super::*;
use mw_items::FluidRecipe;

#[test]
fn is_wild_excludes_cross_dim_and_vault_ores() {
    let wild = [
        "base:stone",
        "ore_iron",
        "base:ore_copper",
        "log_birch",
        "bloom_gold",
        "clay",
        "vault_ore_resonite",
        "base:vault_ore_resonite_charged",
    ];
    for name in wild {
        assert!(is_wild(name), "{name} should be wild");
    }
    let non_wild = [
        "ore_tungsten",
        "base:ore_tungsten",
        "far_uranium",
        "stellar_particle",
        "base:far_tungsten",
        "base:ore_realm_1",
        "base:ore_complex_controller_t3",
    ];
    for name in non_wild {
        assert!(!is_wild(name), "{name} must not be wild");
    }
}

#[test]
fn fluid_ways_parses_source_and_multi_fluid_recipes() {
    let fluids = vec![
        FluidRecipe {
            station: "pump_rig_t2".into(),
            fluids_out: vec![("crude_oil".into(), 1000)],
            time_ms: 2000,
            ..Default::default()
        },
        FluidRecipe {
            station: "air_separator_t3".into(),
            fluids_out: vec![("nitrogen".into(), 1560), ("oxygen".into(), 420)],
            time_ms: 2000,
            ..Default::default()
        },
        FluidRecipe {
            station: "electrolyzer_t4".into(),
            fluids_in: vec![("water".into(), 8000)],
            fluids_out: vec![("hydrogen".into(), 6400), ("oxygen".into(), 1600)],
            time_ms: 2000,
            ..Default::default()
        },
        FluidRecipe {
            station: "foundry_controller_t3".into(),
            fluids_in: vec![("molten_titanium".into(), 100)],
            items_out: vec![("ingot_titanium".into(), 1)],
            time_ms: 1000,
            ..Default::default()
        },
    ];
    let mut ways = BTreeMap::new();
    fluid_ways_from(&fluids, &|r| r.station.clone(), &mut ways);
    assert!(ways["crude_oil"][0].inputs.is_empty());
    assert_eq!(ways["crude_oil"][0].out, 1000);
    assert_eq!(
        ways["crude_oil"][0].how,
        How::Machine(
            "pump_rig_t2".into(),
            "fluid:src:pump_rig_t2:crude_oil".into()
        )
    );
    assert!(ways["nitrogen"][0].inputs.is_empty());
    assert_eq!(ways["oxygen"].len(), 2);
    assert_eq!(ways["hydrogen"][0].inputs, vec![("water".into(), 8000)]);
    assert_eq!(
        ways["ingot_titanium"][0].inputs,
        vec![("molten_titanium".into(), 100)]
    );
}
