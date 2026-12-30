use std::collections::BTreeSet;

use mw_ruins::void_loot::{
    inscribed_gear_chance_bps, roll_sky_ship_cabin, roll_void_site_loot, sky_ship_fixed_rewards,
    validate_void_tables, void_loot_table, AERO_GLIDER_ITEM, ALL_VOID_LOOT_TABLES,
    INSCRIBED_GEAR_ITEMS, SKY_SHIP_CHEST_LOOT, VOID_CITY_TOWER_LOOT, VOID_LINGERING_MIST_ITEM,
    WARDEN_TROPHY_HEAD_ITEM, WARP_GROVE_CACHE_LOOT,
};
use mw_ruins::void_sites::{
    is_outer_island_coord, locate_nearest_void_site, void_anchor_in_cell, void_anchors_in,
    void_city_ship_anchor, void_site_bbox, void_site_contains_pos, void_site_spec, VoidSiteAnchor,
    VoidSiteKind, VOID_OUTER_GATEWAY_LIMIT, VOID_OUTER_ISLAND_MIN_RADIUS,
};
use mw_ruins::SeededRolls;
use mw_world::{BlockPos, Coord};

#[test]
fn site_specs_and_outer_island_radius_validate() {
    assert_eq!(VOID_OUTER_ISLAND_MIN_RADIUS, 1_000);
    assert_eq!(VOID_OUTER_GATEWAY_LIMIT, 20);
    assert!(!is_outer_island_coord(0, 0));
    assert!(!is_outer_island_coord(999, 0));
    assert!(!is_outer_island_coord(700, 700));
    assert!(is_outer_island_coord(1_000, 0));
    assert!(is_outer_island_coord(0, -1_000));
    assert!(is_outer_island_coord(708, 708));
    assert!(is_outer_island_coord(3_000_000_000_000, -4_000_000_000_000));

    let mut salts = BTreeSet::new();
    for kind in VoidSiteKind::ALL {
        let spec = void_site_spec(kind);
        assert_eq!(spec.kind, kind);
        assert_eq!(spec.validate_layout(), Ok(()));
        assert!(spec.margin >= spec.reach());
        assert!(spec.cell > spec.margin * 2);
        assert!(spec.min_y <= spec.max_y);
        assert!(!spec.loot_tables.is_empty());
        assert_eq!(VoidSiteKind::from_slug(kind.slug()), Some(kind));
        assert!(salts.insert(kind.salt()));
    }
    assert_eq!(VoidSiteKind::from_slug("unknown_void"), None);
}

#[test]
fn outer_island_anchors_exclude_main_island_and_stay_within_cells() {
    let rolls = SeededRolls { seed: 6262_2026 };
    for kind in VoidSiteKind::ALL {
        let spec = void_site_spec(kind);
        let mut found = 0usize;
        let mut saw_docked_ship = false;
        for cz in -8..=8 {
            for cx in -8..=8 {
                let first = void_anchor_in_cell(kind, &rolls, cx, cz);
                let second = void_anchor_in_cell(kind, &rolls, cx, cz);
                assert_eq!(first, second);
                if let Some(anchor) = first {
                    found += 1;
                    assert!(is_outer_island_coord(anchor.pos.x, anchor.pos.z));
                    assert!(anchor.pos.y >= spec.min_y && anchor.pos.y <= spec.max_y);
                    assert!(anchor.rotation < 4);
                    let (min, max) = void_site_bbox(&anchor);
                    let cell_min_x: Coord = cx * spec.cell;
                    let cell_max_x: Coord = cell_min_x + spec.cell - 1;
                    let cell_min_z: Coord = cz * spec.cell;
                    let cell_max_z: Coord = cell_min_z + spec.cell - 1;
                    assert!(min.x >= cell_min_x && max.x <= cell_max_x);
                    assert!(min.z >= cell_min_z && max.z <= cell_max_z);
                    assert!(void_site_contains_pos(&anchor, anchor.pos));
                    assert!(void_site_contains_pos(&anchor, min));
                    assert!(void_site_contains_pos(&anchor, max));
                    match kind {
                        VoidSiteKind::WarpGrove => {
                            assert_eq!(anchor.tower_floors, 0);
                            assert!(!anchor.has_sky_ship);
                            assert_eq!(void_city_ship_anchor(&anchor), None);
                        }
                        VoidSiteKind::VoidCity => {
                            assert!((1..=4).contains(&anchor.tower_floors));
                            if let Some(ship) = void_city_ship_anchor(&anchor) {
                                saw_docked_ship = true;
                                assert_eq!(ship.kind, VoidSiteKind::SkyShip);
                                assert!(ship.pos.y > anchor.pos.y);
                                assert_eq!(void_city_ship_anchor(&anchor), Some(ship));
                            }
                        }
                        VoidSiteKind::SkyShip => {
                            assert_eq!(anchor.tower_floors, 0);
                            assert!(anchor.has_sky_ship);
                        }
                    }
                }
            }
        }
        assert!(found > 0, "expected outer island anchors for {kind:?}");
        if kind == VoidSiteKind::VoidCity {
            assert!(saw_docked_ship, "expected at least one city with sky ship");
        }
    }
}

#[test]
fn far_64bit_coord_queries_and_nearest_locate_without_overflow() {
    let seed = 6262_9999_i64;
    let origin: [Coord; 2] = [3_000_000_000_000, -4_000_000_000_000];
    let radius: Coord = 1_800;
    let min = [origin[0] - radius, origin[1] - radius];
    let max = [origin[0] + radius, origin[1] + radius];

    let a = void_anchors_in(VoidSiteKind::VoidCity, seed, min, max);
    let b = void_anchors_in(VoidSiteKind::VoidCity, seed, min, max);
    assert_eq!(a, b);
    assert!(!a.is_empty());

    let nearest = locate_nearest_void_site(VoidSiteKind::VoidCity, seed, origin, radius)
        .expect("expected void city near far 64-bit origin");
    assert!(nearest.pos.x >= min[0] - 48 && nearest.pos.x <= max[0] + 48);
    assert!(nearest.pos.z >= min[1] - 48 && nearest.pos.z <= max[1] + 48);
    assert_eq!(
        locate_nearest_void_site(VoidSiteKind::VoidCity, seed, origin, -1),
        None
    );

    let near_origin = void_anchors_in(VoidSiteKind::WarpGrove, seed, [-900, -900], [900, 900]);
    assert!(near_origin
        .iter()
        .all(|site| is_outer_island_coord(site.pos.x, site.pos.z)));
}

#[test]
fn loot_tables_and_sky_ship_fixed_rewards_are_deterministic() {
    assert!(validate_void_tables().is_empty());
    assert_eq!(ALL_VOID_LOOT_TABLES.len(), 3);
    assert_eq!(
        void_loot_table(VoidSiteKind::WarpGrove).id,
        WARP_GROVE_CACHE_LOOT.id
    );
    assert_eq!(
        void_loot_table(VoidSiteKind::VoidCity).id,
        VOID_CITY_TOWER_LOOT.id
    );
    assert_eq!(
        void_loot_table(VoidSiteKind::SkyShip).id,
        SKY_SHIP_CHEST_LOOT.id
    );

    let fixed = sky_ship_fixed_rewards();
    assert!(fixed
        .iter()
        .any(|s| s.item == AERO_GLIDER_ITEM && s.count == 1));
    assert!(fixed
        .iter()
        .any(|s| s.item == WARDEN_TROPHY_HEAD_ITEM && s.count == 1));
    assert!(fixed
        .iter()
        .any(|s| s.item == VOID_LINGERING_MIST_ITEM && s.count >= 1));

    assert!(
        inscribed_gear_chance_bps(&SKY_SHIP_CHEST_LOOT)
            > inscribed_gear_chance_bps(&VOID_CITY_TOWER_LOOT)
    );
    assert_eq!(inscribed_gear_chance_bps(&WARP_GROVE_CACHE_LOOT), 0);

    let rolls = SeededRolls { seed: 42_6262 };
    let ship_anchor = VoidSiteAnchor {
        kind: VoidSiteKind::SkyShip,
        pos: BlockPos::new(1_500, 108, -1_200),
        size: [41, 24, 15],
        rotation: 2,
        site_key: 0xABCD_1234,
        tower_floors: 0,
        has_sky_ship: true,
        loot_tables: &[SKY_SHIP_CHEST_LOOT.id],
    };
    let c1 = roll_sky_ship_cabin(&ship_anchor, &rolls, 0);
    let c2 = roll_sky_ship_cabin(&ship_anchor, &rolls, 0);
    assert_eq!(c1, c2);
    assert_eq!(c1.fixed, fixed);
    assert!(!c1.chest.is_empty());

    let mut saw_inscribed = false;
    for idx in 0..60_u32 {
        let loot = roll_void_site_loot(&ship_anchor, &rolls, idx);
        if loot.iter().any(|s| INSCRIBED_GEAR_ITEMS.contains(&s.item)) {
            saw_inscribed = true;
            break;
        }
    }
    assert!(
        saw_inscribed,
        "expected sky ship loot to drop inscribed gear"
    );
}
