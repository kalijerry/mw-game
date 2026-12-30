//! 村庄群系变体、建材映射、建筑风格与工位分布的接线集成测试。
//! 全部世界坐标使用 64 位 [`Coord`]，纯确定性计算，无 unsafe、墙钟、线程或文件 I/O。

use std::collections::{BTreeMap, BTreeSet};

use mw_coord::Coord;
use mw_village::village_layout::{
    generate_layout, style_templates, validate_layout, LayoutError, PlotBounds, VillageLayout,
    DEFAULT_MIN_GAP, PLAZA_SIZE,
};
use mw_village::village_styles::{BuildingKind, VillageStyle, WorkstationKind};
use mw_village::Profession;

fn is_snake_ascii(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

const BIOME_ALIASES: [(&str, VillageStyle); 17] = {
    use VillageStyle as S;
    [
        ("meadow", S::Meadow),
        ("plains_fallback", S::Meadow),
        ("desert", S::Desert),
        ("badlands", S::Desert),
        ("arid_steppe", S::Desert),
        ("savanna", S::Savanna),
        ("dry_grassland", S::Savanna),
        ("taiga", S::Taiga),
        ("pine_forest", S::Taiga),
        ("boreal", S::Taiga),
        ("snowfield", S::Snowfield),
        ("tundra", S::Snowfield),
        ("frozen_plains", S::Snowfield),
        ("glacier", S::Snowfield),
        ("autumn_grove", S::AutumnGrove),
        ("mottled_autumn", S::AutumnGrove),
        ("birch_autumn", S::AutumnGrove),
    ]
};

#[test]
fn all_biome_aliases_map_to_expected_style_and_distinct_materials() {
    for (biome, expected) in BIOME_ALIASES {
        assert_eq!(VillageStyle::from_biome(biome), expected, "biome={biome}");
    }
    let [mut ids, mut labels, mut paths, mut crops] = [(); 4].map(|_| BTreeSet::new());
    for style in VillageStyle::ALL {
        assert!(ids.insert(style.id()) && labels.insert(style.label_key()));
        assert_eq!(style.buildings(), &BuildingKind::ALL);
        let p = style.palette();
        let keys = [
            p.wall, p.roof, p.floor, p.path, p.fence, p.pillar, p.light, p.crop,
        ];
        assert!(keys.into_iter().all(is_snake_ascii), "bad key in {style:?}");
        assert!(paths.insert(p.path) && crops.insert(p.crop));
        let enc = serde_json::to_string(&style).expect("serialize style");
        assert_eq!(enc, format!("\"{}\"", style.id()));
        let dec: VillageStyle = serde_json::from_str(&enc).unwrap();
        assert_eq!(dec, style);
    }
    assert_eq!(ids.len(), VillageStyle::ALL.len());
}

#[test]
fn building_style_and_workstation_distribution_across_all_biomes() {
    let center: [Coord; 3] = [320, 70, -640];
    let (mut all_ws, mut all_profs) = (BTreeSet::new(), BTreeSet::new());

    for style in VillageStyle::ALL {
        let tpl = style_templates(style);
        let layout = generate_layout(style, center, 1).expect("valid layout");
        validate_layout(&layout).expect("layout validates");
        assert_eq!(layout.plots.len(), tpl.len());

        let plaza_n = layout
            .plots
            .iter()
            .filter(|p| p.kind == BuildingKind::BellPlaza)
            .count();
        let plaza = layout.plaza().expect("plaza exists");
        assert_eq!((plaza_n, plaza.workstation, plaza.beds), (1, None, 0));
        assert_eq!(plaza.bounds.width(), i128::from(PLAZA_SIZE));
        assert_eq!(plaza.bounds.depth(), i128::from(PLAZA_SIZE));
        assert!(plaza.bounds.contains_xz(center[0], center[2]));

        let mut kinds: BTreeMap<BuildingKind, usize> = BTreeMap::new();
        let mut ws_counts: BTreeMap<WorkstationKind, u16> = BTreeMap::new();
        let mut beds = 0u32;

        for (plot, raw) in layout.plots.iter().zip(tpl.iter()) {
            assert_eq!(
                (plot.kind, plot.beds, plot.workstation),
                (raw.kind, raw.beds, raw.workstation)
            );
            *kinds.entry(plot.kind).or_insert(0) += 1;
            if plot.kind == BuildingKind::Dwelling {
                assert!(plot.beds > 0 && plot.workstation.is_none());
            } else {
                assert_eq!(plot.beds, 0);
            }
            beds += u32::from(plot.beds);
            if let Some(ws) = plot.workstation {
                *ws_counts.entry(ws).or_insert(0) += 1;
                all_ws.insert(ws);
                all_profs.insert(ws.profession());
                assert_eq!(WorkstationKind::from_block_id(ws.block_id()), Some(ws));
                assert_eq!(WorkstationKind::for_profession(ws.profession()), ws);
            }
        }
        assert!(BuildingKind::ALL
            .iter()
            .all(|k| kinds.get(k).copied().unwrap_or(0) >= 1));
        let exp_beds = match style {
            VillageStyle::Savanna | VillageStyle::AutumnGrove => 4,
            _ => 6,
        };
        assert_eq!((layout.total_beds, beds), (exp_beds, exp_beds));
        let ws_sum: u32 = ws_counts.values().map(|&n| u32::from(n)).sum();
        assert_eq!(layout.total_workstations(), ws_sum);
        for ws in WorkstationKind::ALL {
            assert_eq!(
                layout.workstation_count(ws),
                ws_counts.get(&ws).copied().unwrap_or(0)
            );
        }
    }
    assert_eq!(
        WorkstationKind::from_block_id("decarver"),
        Some(WorkstationKind::Grindstone)
    );
    assert_eq!(
        (all_ws.len(), all_profs.len()),
        (WorkstationKind::ALL.len(), Profession::ALL.len())
    );
}

#[test]
fn rejects_unknown_biome_fallback_invalid_workstations_and_bad_params() {
    for unknown in ["", "unknown", "Desert", "taiga ", " tundra", "forest/oak"] {
        assert_eq!(VillageStyle::from_biome(unknown), VillageStyle::Meadow);
    }
    for bad_ws in ["", "unknown", "Composter", "lectern ", " anvil"] {
        assert_eq!(WorkstationKind::from_block_id(bad_ws), None);
    }
    assert!(serde_json::from_str::<VillageStyle>("\"volcano\"").is_err());
    assert!(serde_json::from_str::<BuildingKind>("\"tower\"").is_err());
    assert!(serde_json::from_str::<WorkstationKind>("\"anvil\"").is_err());

    let bad_dims = [
        (0, 0, 0, 4),
        (0, 0, 4, 0),
        (0, 0, -1, 4),
        (Coord::MAX, 0, 2, 2),
    ];
    for (x, z, w, d) in bad_dims {
        assert_eq!(PlotBounds::from_origin_size(x, z, w, d), None);
    }
    let bad_centers = [
        [Coord::MAX, 64, 0],
        [Coord::MIN, 64, 0],
        [0, 64, Coord::MAX],
        [0, 64, Coord::MIN],
    ];
    for c in bad_centers {
        let res = generate_layout(VillageStyle::AutumnGrove, c, 0);
        assert_eq!(res, Err(LayoutError::CoordinateOverflow));
    }

    let base = generate_layout(VillageStyle::Taiga, [0, 64, 0], 0).unwrap();
    let mut empty = base.clone();
    empty.plots.clear();
    assert_eq!(validate_layout(&empty), Err(LayoutError::EmptyLayout));

    let mut no_plaza = base.clone();
    no_plaza.plots.retain(|p| p.kind != BuildingKind::BellPlaza);
    assert_eq!(validate_layout(&no_plaza), Err(LayoutError::MissingPlaza));

    let mut bad_plot = base.clone();
    bad_plot.plots[1].bounds.min_x = bad_plot.plots[1].bounds.max_x + 1;
    let err_sz = Err(LayoutError::InvalidPlotSize { index: 1 });
    assert_eq!(validate_layout(&bad_plot), err_sz);

    let mut overlap = base.clone();
    overlap.plots[2].bounds = overlap.plots[1].bounds;
    let err_ov = Err(LayoutError::PlotOverlap {
        first: 1,
        second: 2,
    });
    assert_eq!(validate_layout(&overlap), err_ov);

    let p1 = base.plots[1].bounds;
    let mut gap_bad = base.clone();
    gap_bad.plots[5].bounds =
        PlotBounds::from_origin_size(p1.min_x - DEFAULT_MIN_GAP - 4, p1.min_z, 5, 6).unwrap();
    let err_gap = Err(LayoutError::GapTooSmall {
        first: 1,
        second: 5,
        required: DEFAULT_MIN_GAP,
    });
    assert_eq!(validate_layout(&gap_bad), err_gap);

    let mut road_hit = base;
    road_hit.plots[1].bounds = road_hit.roads[0].bounds;
    let err_rd = Err(LayoutError::RoadOverlap {
        index: 1,
        facing: road_hit.roads[0].facing,
    });
    assert_eq!(validate_layout(&road_hit), err_rd);
}

#[test]
fn seed_and_order_independent_determinism_with_biome_serde() {
    let center: [Coord; 3] = [-1024, 96, 2048];
    let fwd: Vec<VillageLayout> = BIOME_ALIASES
        .iter()
        .map(|&(b, _)| generate_layout(VillageStyle::from_biome(b), center, 7).unwrap())
        .collect();
    let mut rev: Vec<VillageLayout> = BIOME_ALIASES
        .iter()
        .rev()
        .map(|&(b, _)| generate_layout(VillageStyle::from_biome(b), center, 7).unwrap())
        .collect();
    rev.reverse();
    assert_eq!(fwd, rev);

    for style in VillageStyle::ALL {
        let s0 = generate_layout(style, center, 2).unwrap();
        let s4 = generate_layout(style, center, 6).unwrap();
        let s64 = generate_layout(style, center, 66).unwrap();
        assert_eq!(
            (s0.rotation, &s0.plots, &s0.roads, s0.bounds),
            (s4.rotation, &s4.plots, &s4.roads, s4.bounds)
        );
        assert_eq!(
            (s0.total_beds, s0.total_workstations(), &s0.plots),
            (s64.total_beds, s64.total_workstations(), &s64.plots)
        );
        let json = serde_json::to_string(&s0).expect("serialize layout");
        assert_eq!(serde_json::from_str::<VillageLayout>(&json).unwrap(), s0);
        for step in 1..4u64 {
            let rot = generate_layout(style, center, 2 + step).unwrap();
            assert_eq!(
                (rot.total_beds, rot.total_workstations()),
                (s0.total_beds, s0.total_workstations())
            );
            for ws in WorkstationKind::ALL {
                assert_eq!(rot.workstation_count(ws), s0.workstation_count(ws));
            }
        }
    }
}

#[test]
fn far_64bit_coord_biome_layout_determinism() {
    let origin: [Coord; 3] = [0, 0, 0];
    let far_anchors: [[Coord; 3]; 3] = [
        [3_000_000_000_000_000, 5_000_000_000, -3_000_000_000_000_000],
        [
            -3_000_000_000_000_000,
            -5_000_000_000,
            2_500_000_000_000_000,
        ],
        [1_234_567_890_123_456, 3_000_000_000, 9_876_543_210_987_654],
    ];
    for style in VillageStyle::ALL {
        let base = generate_layout(style, origin, 5).unwrap();
        for anchor in far_anchors {
            let far = generate_layout(style, anchor, 5).unwrap();
            validate_layout(&far).unwrap();
            assert_eq!(far, generate_layout(style, anchor, 5).unwrap());
            assert_eq!(
                (far.total_beds, far.total_workstations()),
                (base.total_beds, base.total_workstations())
            );
            assert_eq!(far.bounds.min_x, base.bounds.min_x + anchor[0]);
            assert_eq!(far.bounds.max_z, base.bounds.max_z + anchor[2]);
            for (bp, fp) in base.plots.iter().zip(far.plots.iter()) {
                assert_eq!(
                    (fp.kind, fp.facing, fp.floor_y, fp.workstation),
                    (bp.kind, bp.facing, anchor[1], bp.workstation)
                );
                assert_eq!(
                    fp.entrance,
                    [bp.entrance[0] + anchor[0], bp.entrance[1] + anchor[2]]
                );
            }
        }
    }
    let left = PlotBounds::from_origin_size(Coord::MIN, -2, 5, 5).unwrap();
    let right = PlotBounds::from_origin_size(Coord::MAX - 4, -2, 5, 5).unwrap();
    assert!(!left.intersects_with_gap(&right, Coord::MAX));
    assert!(left.intersects_with_gap(&left, 0));
}
