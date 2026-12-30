//! 六大地下特色洞穴生态方块登记、物品清单与玩法规则测试。

use mw_sandbox::cave_biomes::{
    ancient_city_chest_loot, brittle_ice_breaks_for, brittle_ice_drop, budding_crystal_craftable,
    budding_crystal_movable, catalyst_exp_reward, dripstone_fall_damage, dripstone_land_damage,
    icicle_fall_damage, icicle_should_melt, next_crystal_stage, register_cave_biome_blocks,
    sulfur_pool_applies_nausea, sulfur_spike_damage, CAVE_BIOME_BLOCKS, CRYSTAL_STAGES,
    ICICLE_MELT_LIGHT,
};
use mw_world::{BlockDef, BlockRegistry, Registry};

#[test]
fn cave_biome_blocks_append_idempotently_with_expected_properties() {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let before = reg.len();
    let ids = register_cave_biome_blocks(&mut reg).unwrap();
    assert_eq!(ids.len(), CAVE_BIOME_BLOCKS.len());
    assert_eq!(reg.len(), before + CAVE_BIOME_BLOCKS.len());
    assert!(register_cave_biome_blocks(&mut reg).unwrap().is_empty());

    for (i, name) in CAVE_BIOME_BLOCKS.iter().enumerate() {
        let id = reg.lookup(name).unwrap();
        assert_eq!(id.0 as usize, before + i, "{name} 须追加于末尾");
    }
    let icicle = reg.def(reg.lookup("base:icicle").unwrap()).unwrap();
    assert!(icicle.translucent && !icicle.opaque);
    let bud4 = reg.def(reg.lookup("base:crystal_bud_4").unwrap()).unwrap();
    assert_eq!(bud4.emission, 12);
    let frost = reg.def(reg.lookup("base:frost_cluster").unwrap()).unwrap();
    assert_eq!(frost.emission, 9);
    let sulfur = reg.def(reg.lookup("base:potent_sulfur").unwrap()).unwrap();
    assert_eq!(sulfur.emission, 4);
}

#[test]
fn cave_biome_items_and_rules_satisfy_contracts() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    for key in [
        "moss_layer",
        "azalea_bush",
        "spore_blossom",
        "glow_vine",
        "glow_berry",
        "dripleaf",
        "dripstone_block",
        "dripstone_spike",
        "smooth_basalt",
        "calcite",
        "budding_crystal",
        "crystal_bud_1",
        "crystal_bud_2",
        "crystal_bud_3",
        "crystal_bud_4",
        "soul_shale",
        "chiseled_soul_shale",
        "echo_sensor",
        "echo_shrieker",
        "echo_catalyst",
        "sulfur_rock",
        "cinnabar",
        "potent_sulfur",
        "sulfur_spike",
        "icicle",
        "frost_cluster",
        "brittle_ice",
        "swift_sneak_scroll",
    ] {
        assert!(items.id(key).is_some(), "missing item {key}");
    }
    let bud_id = items.id("budding_crystal").unwrap();
    assert!(recipes.makers(bud_id).is_empty());
    assert!(!budding_crystal_movable());
    assert!(!budding_crystal_craftable());

    assert_eq!(
        next_crystal_stage(CRYSTAL_STAGES[0]),
        Some(CRYSTAL_STAGES[1])
    );
    assert_eq!(next_crystal_stage(CRYSTAL_STAGES[3]), None);
    assert_eq!(ICICLE_MELT_LIGHT, 5);
    assert!(!icicle_should_melt(4, false));
    assert!(icicle_should_melt(5, false));
    assert!(icicle_should_melt(0, true));
    assert!(icicle_fall_damage(5, 6) > icicle_fall_damage(1, 6));
    assert!(dripstone_fall_damage(8) > 0);
    assert!(dripstone_land_damage(6) > dripstone_land_damage(2));
    assert_eq!(dripstone_land_damage(1), 0);
    assert!(sulfur_spike_damage(4, 3) > sulfur_spike_damage(4, 1));
    assert!(sulfur_pool_applies_nausea(true, true));
    assert!(!sulfur_pool_applies_nausea(false, true));
    assert_eq!(brittle_ice_drop(true), Some("brittle_ice"));
    assert_eq!(brittle_ice_drop(false), None);
    assert!(!brittle_ice_breaks_for("frost_stalker"));
    assert!(brittle_ice_breaks_for("player"));
    assert_eq!(catalyst_exp_reward(12), 12);

    assert_eq!(dripstone_fall_damage(i64::MAX), 40);
    assert_eq!(icicle_fall_damage(5, i64::MAX), 36);
    assert_eq!(sulfur_spike_damage(i64::MAX, 5), 38);

    let loot_a = ancient_city_chest_loot(42, [10_000_000_000, 14, -10_000_000_000]);
    let loot_b = ancient_city_chest_loot(42, [10_000_000_000, 14, -10_000_000_000]);
    assert_eq!(loot_a, loot_b);
    assert_eq!(loot_a, vec![("chiseled_soul_shale", 6), ("echo_shard", 1)]);
    assert_eq!(
        ancient_city_chest_loot(7, [128, 12, -64]),
        vec![("chiseled_soul_shale", 2)]
    );
}
