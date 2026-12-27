//! 连锁挖掘的选格、方块分类和饱食预算。

use mw_actions::chain::{chains, select, ChainRules};
use mw_actions::enchant::is_vein_target;

#[test]
fn default_is_off_and_on_allows_sixty_four_cells() {
    assert_eq!(ChainRules::default().extra_limit(), 0);
    assert_eq!(ChainRules::ON.extra_limit(), 63);
}

#[test]
fn selection_crosses_edges_and_corners_and_stops_at_the_limit() {
    // 一条只有角相连的对角线。
    let diagonal = |p: [_; 3]| p[0] == p[1] && p[1] == p[2] && p[0] > 0;
    let found = select([0, 0, 0], 5, diagonal);
    assert_eq!(found, (1..=5).map(|i| [i, i, i]).collect::<Vec<_>>());
    let all = select([0, 0, 0], ChainRules::ON.extra_limit(), |_| true);
    assert_eq!(all.len(), 63);
    assert_eq!(all[0], [0, 0, -1]);
    assert!(!all.contains(&[0, 0, 0]));
}

#[test]
fn selection_never_jumps_a_gap() {
    let found = select([0, 0, 0], 63, |p| p[1] == 0 && p[2] == 0 && p[0] >= 2);
    assert!(found.is_empty());
}

#[test]
fn only_natural_ores_logs_stone_and_soil_chain() {
    let yes = [
        "base:ore_iron",
        "base:ore_copper",
        "base:vault_ore_resonite",
        "base:clump_ore_a",
        "base:log",
        "base:log_birch",
        "base:harmony_wood_log",
        "base:stone",
        "base:deep_stone",
        "base:dirt",
        "base:grass",
    ];
    for name in yes {
        assert!(chains(name), "{name}");
    }
    let no = [
        "base:ore_root_1",
        "base:ore_complex_controller_t2",
        "base:log_washer",
        "base:stone_slab",
        "base:deco_stone_brick",
        "base:chest",
        "base:sand",
    ];
    for name in no {
        assert!(!chains(name), "{name}");
    }
    assert!(is_vein_target("base:vault_ore_resonite"));
    assert!(!is_vein_target("base:log_washer"));
    assert!(!is_vein_target("base:ore_complex_controller_t2"));
}

#[test]
fn hunger_budget_counts_food_saturation_and_pending_exhaustion() {
    let rules = ChainRules::ON;
    // 一点饱食能多挖 40 格。
    assert_eq!(rules.fed_cells(1, 0, 0), 40);
    assert_eq!(rules.fed_cells(1, 500, 0), 60);
    assert_eq!(rules.fed_cells(1, 0, 3_950_000), 0);
    assert_eq!(rules.fed_cells(0, 0, 0), 0);
}
