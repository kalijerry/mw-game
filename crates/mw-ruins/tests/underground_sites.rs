use std::collections::BTreeSet;

use mw_ruins::underground_loot::{
    heavy_core_chance_bps, roll_site_loot, roll_weighted_table, underground_loot_table,
    validate_underground_tables, HEAVY_CORE_ITEM, TRIAL_VAULT_OMINOUS_LOOT,
    TRIAL_VAULT_STANDARD_LOOT,
};
use mw_ruins::underground_sites::{
    locate_nearest_underground_site, site_contains_pos, underground_anchor_in_cell,
    underground_anchors_in, underground_site_bbox, underground_site_spec, UndergroundSiteAnchor,
    UndergroundSiteKind,
};
use mw_ruins::{SeededRolls, TrialTier};
use mw_world::{BlockPos, Coord};

#[test]
fn specs_validate_and_slugs_roundtrip() {
    let mut salts = BTreeSet::new();
    for kind in UndergroundSiteKind::ALL {
        let spec = underground_site_spec(kind);
        assert_eq!(spec.kind, kind);
        assert_eq!(spec.validate_layout(), Ok(()), "invalid spec for {kind:?}");
        assert!(spec.margin >= spec.reach());
        assert!(spec.cell > spec.margin * 2);
        assert!(spec.min_y <= spec.max_y);
        assert!(!spec.loot_tables.is_empty());
        assert_eq!(UndergroundSiteKind::from_slug(kind.slug()), Some(kind));
        assert!(salts.insert(kind.salt()), "duplicate salt for {kind:?}");
    }
    assert_eq!(UndergroundSiteKind::from_slug("unknown_site"), None);
}

#[test]
fn anchors_are_deterministic_and_contained_in_cells() {
    let rolls = SeededRolls { seed: 42_026 };
    for kind in UndergroundSiteKind::ALL {
        let spec = underground_site_spec(kind);
        let mut found = 0usize;
        for cz in -6..=6 {
            for cx in -6..=6 {
                let first = underground_anchor_in_cell(kind, &rolls, cx, cz);
                let second = underground_anchor_in_cell(kind, &rolls, cx, cz);
                assert_eq!(first, second);
                if let Some(anchor) = first {
                    found += 1;
                    assert!(anchor.pos.y >= spec.min_y && anchor.pos.y <= spec.max_y);
                    assert!(anchor.rotation < 4);
                    let (min, max) = underground_site_bbox(&anchor);
                    let cell_min_x: Coord = cx * spec.cell;
                    let cell_max_x: Coord = cell_min_x + spec.cell - 1;
                    let cell_min_z: Coord = cz * spec.cell;
                    let cell_max_z: Coord = cell_min_z + spec.cell - 1;
                    assert!(min.x >= cell_min_x && max.x <= cell_max_x);
                    assert!(min.z >= cell_min_z && max.z <= cell_max_z);
                    assert!(site_contains_pos(&anchor, anchor.pos));
                    assert!(site_contains_pos(&anchor, min));
                    assert!(site_contains_pos(&anchor, max));
                    assert!(!site_contains_pos(
                        &anchor,
                        BlockPos {
                            x: max.x + 1,
                            y: max.y,
                            z: max.z,
                        }
                    ));
                }
            }
        }
        assert!(found > 0, "expected at least one anchor for {kind:?}");
    }
}

#[test]
fn bbox_swaps_horizontal_axes_on_quarter_turns() {
    let base = UndergroundSiteAnchor {
        kind: UndergroundSiteKind::Mineshaft,
        pos: BlockPos {
            x: 100,
            y: -20,
            z: 200,
        },
        size: [11, 7, 25],
        rotation: 0,
        site_key: 1,
        loot_tables: &[],
    };
    let (min0, max0) = underground_site_bbox(&base);
    assert_eq!(max0.x - min0.x + 1, 11);
    assert_eq!(max0.y - min0.y + 1, 7);
    assert_eq!(max0.z - min0.z + 1, 25);

    let rotated = UndergroundSiteAnchor {
        rotation: 1,
        ..base
    };
    let (min1, max1) = underground_site_bbox(&rotated);
    assert_eq!(max1.x - min1.x + 1, 25);
    assert_eq!(max1.y - min1.y + 1, 7);
    assert_eq!(max1.z - min1.z + 1, 11);
}

#[test]
fn far_64bit_coord_queries_and_locate_work_without_overflow() {
    let seed = 9_876_543_210_i64;
    let origin: [Coord; 2] = [1_000_000_000_000, -2_000_000_000_000];
    let radius: Coord = 1_500;
    let min = [origin[0] - radius, origin[1] - radius];
    let max = [origin[0] + radius, origin[1] + radius];

    let list_a = underground_anchors_in(UndergroundSiteKind::TrialChamber, seed, min, max);
    let list_b = underground_anchors_in(UndergroundSiteKind::TrialChamber, seed, min, max);
    assert_eq!(list_a, list_b);
    assert!(!list_a.is_empty());

    let nearest =
        locate_nearest_underground_site(UndergroundSiteKind::TrialChamber, seed, origin, radius)
            .expect("should locate a trial chamber near far origin");
    assert!(nearest.pos.x >= min[0] - 40 && nearest.pos.x <= max[0] + 40);
    assert!(nearest.pos.z >= min[1] - 40 && nearest.pos.z <= max[1] + 40);
    assert_eq!(
        locate_nearest_underground_site(UndergroundSiteKind::TrialChamber, seed, origin, -1),
        None
    );
}

#[test]
fn loot_tables_are_valid_and_distinguish_trial_vault_tiers() {
    assert!(validate_underground_tables().is_empty());
    assert_eq!(heavy_core_chance_bps(&TRIAL_VAULT_STANDARD_LOOT), 0);
    assert_eq!(heavy_core_chance_bps(&TRIAL_VAULT_OMINOUS_LOOT), 750);

    let std_table = underground_loot_table(UndergroundSiteKind::TrialChamber, TrialTier::Standard);
    let omn_table = underground_loot_table(UndergroundSiteKind::TrialChamber, TrialTier::Ominous);
    assert_ne!(std_table.id, omn_table.id);
    assert!(omn_table.rolls_max >= std_table.rolls_max);

    let rolls = SeededRolls { seed: 2026_6260 };
    let mut standard_saw_core = false;
    let mut ominous_core_hits = 0u32;
    for k in 0..400_i64 {
        let std_loot = roll_weighted_table(std_table, &rolls, 0x1000, k, 0, 0);
        if std_loot.iter().any(|s| s.item == HEAVY_CORE_ITEM) {
            standard_saw_core = true;
        }
        let omn_loot = roll_weighted_table(omn_table, &rolls, 0x2000, k, 1, 1);
        if omn_loot.iter().any(|s| s.item == HEAVY_CORE_ITEM) {
            ominous_core_hits += 1;
        }
    }
    assert!(!standard_saw_core);
    assert!(
        ominous_core_hits > 0,
        "expected ominous vault sampling to yield heavy core"
    );
}

#[test]
fn roll_site_loot_is_deterministic_for_all_kinds() {
    let rolls = SeededRolls { seed: 777 };
    for kind in UndergroundSiteKind::ALL {
        let spec = underground_site_spec(kind);
        let anchor = UndergroundSiteAnchor {
            kind,
            pos: BlockPos {
                x: 64,
                y: spec.min_y,
                z: -64,
            },
            size: spec.size,
            rotation: 0,
            site_key: 0xABCD_1234,
            loot_tables: spec.loot_tables,
        };
        let a = roll_site_loot(&anchor, &rolls, 0, TrialTier::Standard);
        let b = roll_site_loot(&anchor, &rolls, 0, TrialTier::Standard);
        assert_eq!(a, b);
        assert!(!a.is_empty());
        assert!(a.iter().all(|s| s.count > 0));
    }
}
