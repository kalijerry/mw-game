//! 从 `world_deep_ruins` 拆出：`archive_ties_break_by_position_and_ignore_input_order`、`plans`、`same_seed_gives_identical_layer_two_chests` 等。

use super::*;

#[test]
fn archive_ties_break_by_position_and_ignore_input_order() {
    let a = [
        dep(5, 0, "e"),
        dep(-5, 0, "w"),
        dep(0, 5, "s"),
        dep(0, -5, "n"),
    ];
    let mut b = a.clone();
    b.reverse();
    let (ra, rb) = (
        archive_targets([0, 0, 0], &a),
        archive_targets([0, 0, 0], &b),
    );
    assert_eq!(ra, rb);
    // 坐标升序：(-5,_,0)、(0,_,-5)、(0,_,5)。
    let mains: Vec<_> = ra.iter().map(|d| d.main.as_str()).collect();
    assert_eq!(mains, ["w", "n", "s"]);
}

pub(super) fn plans(seed: i64) -> Vec<mw_ruins::RuinPlan> {
    let cfg = RuinConfig::default();
    let r = SeededRolls { seed };
    let mut v = vec![];
    for cx in -6..6 {
        for cz in -6..6 {
            if let Some(a) = anchor_in_cell(&cfg, &r, &Flat, seed, cx, cz) {
                v.push(plan_ruin(a, &r, cx, cz));
            }
        }
    }
    v
}

#[test]
fn same_seed_gives_identical_layer_two_chests() {
    let cfg = LootCfg::default();
    let loots = |seed| {
        let r = SeededRolls { seed };
        plans(seed)
            .iter()
            .flat_map(|p| [0u8, 1].map(|c| chest_loot(p, &r, 2, c, &cfg)))
            .collect::<Vec<_>>()
    };
    let (a, b) = (loots(42), loots(42));
    assert!(!a.is_empty());
    assert_eq!(a, b);
    assert_ne!(a, loots(43));
}

#[test]
fn chest_loot_items_are_covered_by_the_shard() {
    let ids = shard_ids(&read_shard());
    let cfg = LootCfg::default();
    let r = SeededRolls { seed: 7 };
    let mut seen = BTreeSet::new();
    for p in plans(7) {
        for layer in 1..=4 {
            for chest in 0..2 {
                for s in chest_loot(&p, &r, layer, chest, &cfg) {
                    seen.insert(s.item);
                }
            }
        }
    }
    for item in seen.iter().filter(|i| i.contains("scrap")) {
        assert!(ids.contains(*item), "{item}");
    }
    assert!(seen.iter().any(|i| i.contains("scrap")));
}

#[test]
fn shard_tiers_and_flags() {
    let t = read_shard();
    for n in ["gear", "motor", "board"] {
        let e = entry_text(&t, &format!("base:ruin_scrap_{n}"));
        assert!(e.contains("\"tier\": 0") && e.contains("\"dismantle_only\": true"));
    }
    for n in ["coil", "valve", "casing"] {
        assert!(entry_text(&t, &format!("base:ruin_scrap_{n}")).contains("\"tier\": 1"));
    }
    assert!(entry_text(&t, "base:ruin_archive").contains("\"marks_deposits\": 3"));
    let d = entry_text(&t, "base:ruin_dismantler");
    assert!(d.contains("\"provisional\": true") && d.contains("\"micro_per_unit\": 120"));
}
