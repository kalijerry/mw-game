use std::collections::BTreeSet;

use mw_ruins::cinder_loot::{
    bastion_loot_table, cinder_loot_table, debris_weight_at_y, roll_cinder_site_loot,
    roll_debris_vein, upgrade_template_chance_bps, validate_cinder_tables, ALL_CINDER_LOOT_TABLES,
    ANCIENT_DEBRIS_BANDS, BASTION_BRIDGE_LOOT, BASTION_TREASURY_LOOT, CITADEL_BREW_CHEST_LOOT,
    CITADEL_GOLD_CHEST_LOOT, UPGRADE_TEMPLATE_ITEM,
};
use mw_ruins::cinder_sites::{
    cinder_anchor_in_cell, cinder_anchors_in, cinder_site_bbox, cinder_site_contains_pos,
    cinder_site_spec, locate_nearest_cinder_site, select_cinder_biome, BastionLayout, CinderBiome,
    CinderSiteAnchor, CinderSiteKind,
};
use mw_ruins::SeededRolls;
use mw_world::{BlockPos, Coord};

#[test]
fn five_cinder_biomes_roundtrip_and_climate_selection() {
    assert_eq!(CinderBiome::ALL.len(), 5);
    let mut slugs = BTreeSet::new();
    for biome in CinderBiome::ALL {
        assert!(slugs.insert(biome.slug()));
        assert_eq!(CinderBiome::from_slug(biome.slug()), Some(biome));
        let c = biome.climate();
        assert!(c.surface_y_min <= c.surface_y_max);
        assert_eq!(
            select_cinder_biome(c.temp_permille, c.humidity_permille, c.weirdness_permille),
            biome
        );
        let theme = biome.theme();
        assert!(!theme.ground_block.is_empty());
        assert!(!theme.light_block.is_empty());
    }
    assert_eq!(CinderBiome::from_slug("unknown_cinder"), None);
    assert!(CinderBiome::CrimsonGrove.theme().fire_proof_wood.is_some());
    assert!(CinderBiome::WarpedGrove.theme().fire_proof_wood.is_some());
    assert!(CinderBiome::SoulValley.theme().slows_movement);
    assert!(CinderBiome::BasaltDelta.theme().has_ash_particles);
}

#[test]
fn site_specs_and_bastion_layouts_validate() {
    let mut salts = BTreeSet::new();
    for kind in CinderSiteKind::ALL {
        let spec = cinder_site_spec(kind);
        assert_eq!(spec.kind, kind);
        assert_eq!(spec.validate_layout(), Ok(()));
        assert!(spec.margin >= spec.reach());
        assert!(spec.cell > spec.margin * 2);
        assert!(spec.min_y <= spec.max_y);
        assert!(!spec.loot_tables.is_empty());
        assert_eq!(CinderSiteKind::from_slug(kind.slug()), Some(kind));
        assert!(salts.insert(kind.salt()));
    }
    let mut layout_tables = BTreeSet::new();
    for layout in BastionLayout::ALL {
        assert_eq!(BastionLayout::from_slug(layout.slug()), Some(layout));
        assert!(layout_tables.insert(layout.loot_table_id()));
    }
    assert_eq!(CinderSiteKind::from_slug("missing"), None);
    assert_eq!(BastionLayout::from_slug("missing"), None);
}

#[test]
fn anchors_are_deterministic_and_cover_all_bastion_layouts() {
    let rolls = SeededRolls { seed: 6261_2026 };
    let mut seen_layouts = BTreeSet::new();
    for kind in CinderSiteKind::ALL {
        let spec = cinder_site_spec(kind);
        let mut found = 0usize;
        for cz in -8..=8 {
            for cx in -8..=8 {
                let first = cinder_anchor_in_cell(kind, &rolls, cx, cz);
                let second = cinder_anchor_in_cell(kind, &rolls, cx, cz);
                assert_eq!(first, second);
                if let Some(anchor) = first {
                    found += 1;
                    assert!(anchor.pos.y >= spec.min_y && anchor.pos.y <= spec.max_y);
                    assert!(anchor.rotation < 4);
                    match kind {
                        CinderSiteKind::Citadel => assert_eq!(anchor.bastion_layout, None),
                        CinderSiteKind::Bastion => {
                            let layout = anchor.bastion_layout.expect("bastion must have layout");
                            seen_layouts.insert(layout);
                        }
                    }
                    let (min, max) = cinder_site_bbox(&anchor);
                    let cell_min_x: Coord = cx * spec.cell;
                    let cell_max_x: Coord = cell_min_x + spec.cell - 1;
                    let cell_min_z: Coord = cz * spec.cell;
                    let cell_max_z: Coord = cell_min_z + spec.cell - 1;
                    assert!(min.x >= cell_min_x && max.x <= cell_max_x);
                    assert!(min.z >= cell_min_z && max.z <= cell_max_z);
                    assert!(cinder_site_contains_pos(&anchor, anchor.pos));
                    assert!(cinder_site_contains_pos(&anchor, min));
                    assert!(cinder_site_contains_pos(&anchor, max));
                }
            }
        }
        assert!(found > 0, "expected anchors for {kind:?}");
    }
    assert_eq!(seen_layouts.len(), 4);
}

#[test]
fn far_64bit_coord_queries_and_nearest_locate_without_overflow() {
    let seed = 1_234_567_890_i64;
    let origin: [Coord; 2] = [3_000_000_000_000, -4_000_000_000_000];
    let radius: Coord = 1_800;
    let min = [origin[0] - radius, origin[1] - radius];
    let max = [origin[0] + radius, origin[1] + radius];

    let a = cinder_anchors_in(CinderSiteKind::Bastion, seed, min, max);
    let b = cinder_anchors_in(CinderSiteKind::Bastion, seed, min, max);
    assert_eq!(a, b);
    assert!(!a.is_empty());

    let nearest = locate_nearest_cinder_site(CinderSiteKind::Bastion, seed, origin, radius)
        .expect("expected bastion near far 64-bit origin");
    assert!(nearest.pos.x >= min[0] - 48 && nearest.pos.x <= max[0] + 48);
    assert!(nearest.pos.z >= min[1] - 48 && nearest.pos.z <= max[1] + 48);
    assert_eq!(
        locate_nearest_cinder_site(CinderSiteKind::Bastion, seed, origin, -1),
        None
    );
}

#[test]
fn loot_tables_and_ancient_debris_distribution_are_deterministic() {
    assert!(validate_cinder_tables().is_empty());
    assert_eq!(ALL_CINDER_LOOT_TABLES.len(), 6);
    assert_eq!(
        cinder_loot_table(CinderSiteKind::Citadel, None, false).id,
        CITADEL_BREW_CHEST_LOOT.id
    );
    assert_eq!(
        cinder_loot_table(CinderSiteKind::Citadel, None, true).id,
        CITADEL_GOLD_CHEST_LOOT.id
    );
    for layout in BastionLayout::ALL {
        assert_eq!(bastion_loot_table(layout).id, layout.loot_table_id());
    }
    assert!(
        upgrade_template_chance_bps(&BASTION_TREASURY_LOOT)
            > upgrade_template_chance_bps(&BASTION_BRIDGE_LOOT)
    );
    assert_eq!(upgrade_template_chance_bps(&CITADEL_BREW_CHEST_LOOT), 0);
    assert!(debris_weight_at_y(15) > debris_weight_at_y(40));
    assert!(debris_weight_at_y(40) > debris_weight_at_y(90));
    assert_eq!(debris_weight_at_y(125), 0);

    let rolls = SeededRolls { seed: 99_6261 };
    let anchor = CinderSiteAnchor {
        kind: CinderSiteKind::Bastion,
        bastion_layout: Some(BastionLayout::Treasury),
        pos: BlockPos::new(128, 48, -128),
        size: [65, 36, 65],
        rotation: 1,
        site_key: 0xDEAD_BEEF,
        loot_tables: &[BASTION_TREASURY_LOOT.id],
    };
    let l1 = roll_cinder_site_loot(&anchor, &rolls, 0, false);
    let l2 = roll_cinder_site_loot(&anchor, &rolls, 0, false);
    assert_eq!(l1, l2);
    assert!(!l1.is_empty());

    let mut saw_template = false;
    for idx in 0..80_u32 {
        let loot = roll_cinder_site_loot(&anchor, &rolls, idx, false);
        if loot.iter().any(|s| s.item == UPGRADE_TEMPLATE_ITEM) {
            saw_template = true;
            break;
        }
    }
    assert!(
        saw_template,
        "expected treasury loot to drop upgrade template"
    );

    let mut deep_hits = 0usize;
    let mut upper_hits = 0usize;
    for attempt in 0..300_u32 {
        let (p1, s1) = roll_debris_vein(&rolls, 12, -34, attempt).expect("debris vein");
        let (p2, s2) = roll_debris_vein(&rolls, 12, -34, attempt).expect("debris vein");
        assert_eq!((p1, s1), (p2, s2));
        assert!(p1.x >= 12 * 16 && p1.x < 13 * 16);
        assert!(p1.z >= -34 * 16 && p1.z < -33 * 16);
        assert!((1..=3).contains(&s1));
        if (ANCIENT_DEBRIS_BANDS[0].min_y..=ANCIENT_DEBRIS_BANDS[0].max_y).contains(&p1.y) {
            deep_hits += 1;
        } else if (ANCIENT_DEBRIS_BANDS[2].min_y..=ANCIENT_DEBRIS_BANDS[2].max_y).contains(&p1.y) {
            upper_hits += 1;
        }
    }
    assert!(deep_hits > upper_hits);
}
