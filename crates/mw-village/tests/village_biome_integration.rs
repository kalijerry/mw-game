//! 多群系村庄布局、建材风格、村民作息/繁殖与傀儡守护的跨模块集成测试。
//! 全部坐标使用 64 位 [`Coord`]，纯游戏时间驱动，无墙钟、线程或文件 I/O。

use std::collections::{BTreeMap, BTreeSet};

use mw_coord::Coord;
use mw_village::village_layout::{
    generate_layout, validate_layout, LayoutError, PlotBounds, DEFAULT_MIN_GAP, PLAZA_SIZE,
};
use mw_village::village_styles::{BuildingKind, VillageStyle, WorkstationKind};
use mw_village::villager_life::{
    can_breed, choose_activity, day_phase, match_iron_golem_pattern, match_snow_golem_pattern,
    should_spawn_iron_golem, try_breed, DayPhase, GolemSpawnCtx, LifeRecord, VillagerActivity,
    BREED_FOOD_THRESHOLD, CARVED_GOURD_BLOCK, IRON_BLOCK_ID, IRON_GOLEM_COOLDOWN_MS,
    IRON_GOLEM_GOSSIP_MIN_VILLAGERS, IRON_GOLEM_PANIC_MIN_VILLAGERS, SNOW_BLOCK_ID,
    SNOW_GOLEM_LEAVES_SNOW_TRAIL, SNOW_GOLEM_PROJECTILE,
};

const DAY_MS: u64 = 1_200_000;

fn hour_ms(hour: u64) -> u64 {
    hour * (DAY_MS / 24)
}

fn plot_gap(a: &PlotBounds, b: &PlotBounds) -> i128 {
    let gap = |a0: Coord, a1: Coord, b0: Coord, b1: Coord| {
        i128::from(a0.max(b0)) - i128::from(a1.min(b1)) - 1
    };
    gap(a.min_x, a.max_x, b.min_x, b.max_x).max(gap(a.min_z, a.max_z, b.min_z, b.max_z))
}

#[test]
fn all_six_biome_styles_layout_and_palette_consistency() {
    for (biomes, expected) in [
        (&["meadow", "plains_fallback"][..], VillageStyle::Meadow),
        (&["desert", "badlands"], VillageStyle::Desert),
        (&["savanna", "dry_grassland"], VillageStyle::Savanna),
        (&["taiga", "boreal"], VillageStyle::Taiga),
        (&["snowfield", "glacier"], VillageStyle::Snowfield),
        (&["autumn_grove", "birch_autumn"], VillageStyle::AutumnGrove),
    ] {
        for &b in biomes {
            assert_eq!(VillageStyle::from_biome(b), expected, "biome={b}");
        }
    }

    let (mut ids, mut labels, mut crops) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let anchor: [Coord; 3] = [256, 68, -512];
    for style in VillageStyle::ALL {
        assert!(ids.insert(style.id()) && labels.insert(style.label_key()));
        let pal = style.palette();
        assert!(!pal.wall.is_empty() && !pal.roof.is_empty() && !pal.floor.is_empty());
        assert!(!pal.path.is_empty() && !pal.fence.is_empty() && !pal.pillar.is_empty());
        assert!(!pal.light.is_empty() && crops.insert(pal.crop));

        for seed in 0..4u64 {
            let layout = generate_layout(style, anchor, seed).unwrap();
            validate_layout(&layout).unwrap();
            let plaza = layout.plaza().unwrap();
            assert_eq!(plaza.bounds.width(), i128::from(PLAZA_SIZE));
            assert_eq!(plaza.bounds.depth(), i128::from(PLAZA_SIZE));
            assert!(plaza.bounds.contains_xz(anchor[0], anchor[2]));
            assert!(BuildingKind::ALL
                .iter()
                .all(|&k| layout.plots.iter().any(|p| p.kind == k)));
            for (i, a) in layout.plots.iter().enumerate() {
                for b in layout.plots.iter().skip(i + 1) {
                    assert!(!a.bounds.intersects(&b.bounds));
                    assert!(plot_gap(&a.bounds, &b.bounds) >= i128::from(DEFAULT_MIN_GAP));
                }
                if a.kind != BuildingKind::BellPlaza {
                    assert!(layout.roads.iter().all(|r| !a.bounds.intersects(&r.bounds)));
                }
                if let Some(ws) = a.workstation {
                    assert_eq!(WorkstationKind::from_block_id(ws.block_id()), Some(ws));
                    assert_eq!(WorkstationKind::for_profession(ws.profession()), ws);
                }
            }
        }
    }
}

#[test]
fn large_64bit_coord_anchor_translation_is_exact_and_deterministic() {
    let origin: [Coord; 3] = [0, 64, 0];
    let far_anchors: [[Coord; 3]; 2] = [
        [2_500_000_000_000, 96, -3_700_000_000_000],
        [-9_000_000_000_000, 128, 4_200_000_000_000],
    ];
    for style in VillageStyle::ALL {
        let base = generate_layout(style, origin, 5).unwrap();
        assert_eq!(base, generate_layout(style, origin, 5).unwrap());
        for anchor in far_anchors {
            let shifted = generate_layout(style, anchor, 5).unwrap();
            validate_layout(&shifted).unwrap();
            assert_eq!(shifted, generate_layout(style, anchor, 5).unwrap());
            assert_eq!(
                (shifted.total_beds, shifted.plots.len()),
                (base.total_beds, base.plots.len())
            );
            for (bp, sp) in base.plots.iter().zip(shifted.plots.iter()) {
                assert_eq!(
                    (sp.kind, sp.facing, sp.floor_y),
                    (bp.kind, bp.facing, anchor[1])
                );
                assert_eq!(
                    (sp.bounds.min_x, sp.bounds.max_x),
                    (bp.bounds.min_x + anchor[0], bp.bounds.max_x + anchor[0])
                );
                assert_eq!(
                    (sp.bounds.min_z, sp.bounds.max_z),
                    (bp.bounds.min_z + anchor[2], bp.bounds.max_z + anchor[2])
                );
                assert!(sp.bounds.contains_xz(sp.entrance[0], sp.entrance[1]));
                // geom::entrance_for uses truncating `/ 2`, so crossing 0 may shift by 1.
                assert!((sp.entrance[0] - (bp.entrance[0] + anchor[0])).abs() <= 1);
                assert!((sp.entrance[1] - (bp.entrance[1] + anchor[2])).abs() <= 1);
            }
            for (br, sr) in base.roads.iter().zip(shifted.roads.iter()) {
                assert_eq!(sr.bounds.min_x, br.bounds.min_x + anchor[0]);
                assert_eq!(sr.bounds.max_z, br.bounds.max_z + anchor[2]);
            }
        }
    }
    assert_eq!(
        generate_layout(VillageStyle::Taiga, [Coord::MAX, 64, 0], 1),
        Err(LayoutError::CoordinateOverflow)
    );
    assert_eq!(
        generate_layout(VillageStyle::Snowfield, [0, 64, Coord::MIN], 3),
        Err(LayoutError::CoordinateOverflow)
    );
}

#[test]
fn biome_village_day_cycle_workstation_claim_and_restock_chain() {
    let anchor: [Coord; 3] = [4_000_000_000, 72, -4_000_000_000];
    let layout = generate_layout(VillageStyle::from_biome("birch_autumn"), anchor, 2).unwrap();
    let bed_plot = layout.plots.iter().find(|p| p.beds > 0).unwrap();
    let ws_plots: Vec<_> = layout
        .plots
        .iter()
        .filter(|p| p.workstation.is_some())
        .collect();
    let primary_ws = ws_plots[0].workstation.unwrap();
    let alt_ws = ws_plots
        .iter()
        .find_map(|p| p.workstation.filter(|&w| w != primary_ws))
        .unwrap();

    let mut villager = LifeRecord::new_adult(101);
    let bed_pos = [bed_plot.entrance[0], bed_plot.floor_y, bed_plot.entrance[1]];
    let ws_pos = [
        ws_plots[0].entrance[0],
        ws_plots[0].floor_y,
        ws_plots[0].entrance[1],
    ];
    villager.claim_bed(bed_pos);
    assert!(villager.claim_workstation(ws_pos, primary_ws));
    assert_eq!(villager.profession, Some(primary_ws.profession()));

    for (t, exp_phase, exp_act) in [
        (hour_ms(6), DayPhase::Wake, VillagerActivity::Roam),
        (hour_ms(9), DayPhase::Work, VillagerActivity::Work),
        (hour_ms(12), DayPhase::Gather, VillagerActivity::Gather),
        (hour_ms(15), DayPhase::Work, VillagerActivity::Work),
        (hour_ms(19), DayPhase::Idle, VillagerActivity::Roam),
        (hour_ms(23), DayPhase::Sleep, VillagerActivity::Sleep),
    ] {
        let phase = day_phase(t, DAY_MS);
        assert_eq!(phase, exp_phase);
        assert_eq!(choose_activity(phase, false), exp_act);
        assert_eq!(choose_activity(phase, true), VillagerActivity::Flee);
    }

    let (morning, gather, afternoon) = (hour_ms(9), hour_ms(12), hour_ms(15));
    let r = &mut villager.restock;
    assert!(!r.try_restock(morning, DAY_MS, false, DayPhase::Work));
    assert!(!r.try_restock(gather, DAY_MS, true, DayPhase::Gather));
    assert!(r.try_restock(morning, DAY_MS, true, DayPhase::Work));
    assert!(!r.try_restock(morning + 500, DAY_MS, true, DayPhase::Work));
    assert!(r.try_restock(afternoon, DAY_MS, true, DayPhase::Work));
    assert!(!r.try_restock(afternoon + 500, DAY_MS, true, DayPhase::Work));
    assert!(r.try_restock(DAY_MS + morning, DAY_MS, true, DayPhase::Work));

    villager.xp = 1;
    assert!(!villager.claim_workstation(ws_pos, alt_ws));
    assert!(villager.claim_workstation(ws_pos, primary_ws));
}

#[test]
fn layout_bed_capacity_drives_breeding_and_rejects_boundaries() {
    let anchor: [Coord; 3] = [100_000_000_000, 68, 200_000_000_000];
    let layout = generate_layout(VillageStyle::from_biome("badlands"), anchor, 0).unwrap();
    let ws_kind = layout.plots.iter().find_map(|p| p.workstation).unwrap();

    let mut parent_a = LifeRecord::new_adult(1);
    let mut parent_b = LifeRecord::new_adult(2);
    parent_a.food_points = BREED_FOOD_THRESHOLD - 1;
    parent_b.food_points = BREED_FOOD_THRESHOLD + 3;

    let spare_beds = layout.total_beds.saturating_sub(2);
    assert!(spare_beds >= 1);
    assert!(!can_breed(&parent_a, &parent_a, spare_beds));
    assert!(try_breed(&mut parent_a, &mut parent_b, spare_beds, 3).is_none());

    parent_a.food_points = BREED_FOOD_THRESHOLD + 3;
    assert!(try_breed(&mut parent_a, &mut parent_b, 0, 3).is_none());

    let mut child = try_breed(&mut parent_a, &mut parent_b, 1, 3).expect("breed succeeds");
    assert!(child.is_child);
    assert_eq!((parent_a.food_points, parent_b.food_points), (3, 3));
    assert!(!can_breed(&child, &parent_b, spare_beds));
    assert!(!child.claim_workstation(anchor, ws_kind));

    parent_a.food_points = BREED_FOOD_THRESHOLD;
    parent_b.food_points = BREED_FOOD_THRESHOLD;
    assert!(try_breed(&mut parent_a, &mut parent_b, 0, 4).is_none());
}

#[test]
fn golem_guard_natural_triggers_and_manual_patterns_on_village_plaza() {
    let anchor: [Coord; 3] = [5_000_000_000_000, 80, -5_000_000_000_000];
    let layout = generate_layout(VillageStyle::from_biome("glacier"), anchor, 1).unwrap();
    let plaza = layout.plaza().unwrap();
    let head = [plaza.entrance[0], plaza.floor_y + 2, plaza.entrance[1]];

    let base = GolemSpawnCtx {
        villager_count: IRON_GOLEM_PANIC_MIN_VILLAGERS,
        has_claimed_beds: true,
        panicked: true,
        gathering: false,
        golem_nearby: false,
        now_ms: 100_000,
        last_spawn_ms: None,
    };
    let ok = |beds, count, panicked, gathering, nearby, last| {
        should_spawn_iron_golem(&GolemSpawnCtx {
            has_claimed_beds: beds,
            villager_count: count,
            panicked,
            gathering,
            golem_nearby: nearby,
            last_spawn_ms: last,
            ..base
        })
    };
    let (p_min, g_min) = (
        IRON_GOLEM_PANIC_MIN_VILLAGERS,
        IRON_GOLEM_GOSSIP_MIN_VILLAGERS,
    );
    assert!(should_spawn_iron_golem(&base));
    assert!(!ok(false, p_min, true, false, false, None));
    assert!(!ok(true, p_min - 1, true, false, false, None));
    assert!(!ok(true, p_min, true, false, true, None));
    assert!(!ok(
        true,
        p_min,
        true,
        false,
        false,
        Some(100_000 - IRON_GOLEM_COOLDOWN_MS + 1)
    ));
    assert!(ok(
        true,
        p_min,
        true,
        false,
        false,
        Some(100_000 - IRON_GOLEM_COOLDOWN_MS)
    ));
    assert!(!ok(true, g_min - 1, false, true, false, None));
    assert!(ok(true, g_min, false, true, false, None));

    let (x, y, z) = (head[0], head[1], head[2]);
    let mut iron_x = BTreeMap::from([
        ([x, y, z], CARVED_GOURD_BLOCK),
        ([x, y - 1, z], IRON_BLOCK_ID),
        ([x, y - 2, z], IRON_BLOCK_ID),
        ([x - 1, y - 1, z], IRON_BLOCK_ID),
        ([x + 1, y - 1, z], IRON_BLOCK_ID),
    ]);
    assert!(match_iron_golem_pattern(head, |p| iron_x.get(&p).copied()).is_some());
    iron_x.remove(&[x + 1, y - 1, z]);
    assert!(match_iron_golem_pattern(head, |p| iron_x.get(&p).copied()).is_none());

    let mut snow = BTreeMap::from([
        ([x, y, z], CARVED_GOURD_BLOCK),
        ([x, y - 1, z], SNOW_BLOCK_ID),
        ([x, y - 2, z], SNOW_BLOCK_ID),
    ]);
    assert!(match_snow_golem_pattern(head, |p| snow.get(&p).copied()).is_some());
    snow.remove(&[x, y - 2, z]);
    assert!(match_snow_golem_pattern(head, |p| snow.get(&p).copied()).is_none());
    const { assert!(SNOW_GOLEM_LEAVES_SNOW_TRAIL) };
    assert_eq!(SNOW_GOLEM_PROJECTILE, "snowball");
}
