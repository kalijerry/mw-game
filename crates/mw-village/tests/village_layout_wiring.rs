//! 村庄布局、主干道路、入口锚点、间距校验与群系风格适配的接线集成测试。
//! 全部世界坐标使用 64 位 [`Coord`]，纯确定性计算，无 unsafe、墙钟、线程或文件 I/O。

use mw_coord::Coord;
use mw_village::village_layout::{
    generate_layout, style_templates, validate_layout, Facing, LayoutError, PlotBounds,
    VillageLayout, DEFAULT_MIN_GAP, DEFAULT_ROAD_WIDTH, PLAZA_SIZE,
};
use mw_village::village_styles::{BuildingKind, VillageStyle, WorkstationKind};

fn exact_axis_gap(a: &PlotBounds, b: &PlotBounds) -> i128 {
    let g = |a0: Coord, a1: Coord, b0: Coord, b1: Coord| {
        i128::from(a0.max(b0)) - i128::from(a1.min(b1)) - 1
    };
    g(a.min_x, a.max_x, b.min_x, b.max_x).max(g(a.min_z, a.max_z, b.min_z, b.max_z))
}

fn assert_tight_union(layout: &VillageLayout) {
    let u = layout.plots[1..]
        .iter()
        .map(|p| p.bounds)
        .chain(layout.roads.iter().map(|r| r.bounds))
        .fold(layout.plots[0].bounds, |acc, b| acc.union(&b));
    assert_eq!(layout.bounds, u);
}

fn assert_shifted(a: PlotBounds, b: PlotBounds, dx: Coord, dz: Coord) {
    let exp = (a.min_x + dx, a.max_x + dx, a.min_z + dz, a.max_z + dz);
    assert_eq!((b.min_x, b.max_x, b.min_z, b.max_z), exp);
}

fn check_road(center: [Coord; 3], plaza: &PlotBounds, facing: Facing, rb: PlotBounds) {
    let (hp, hr, cx, cz) = (PLAZA_SIZE / 2, DEFAULT_ROAD_WIDTH / 2, center[0], center[2]);
    assert!(!rb.intersects(plaza));
    let (a, b, e, ea, eb, ee) = match facing {
        Facing::North => (rb.min_x, rb.max_x, rb.max_z, cx - hr, cx + hr, cz - hp - 1),
        Facing::South => (rb.min_x, rb.max_x, rb.min_z, cx - hr, cx + hr, cz + hp + 1),
        Facing::West => (rb.min_z, rb.max_z, rb.max_x, cz - hr, cz + hr, cx - hp - 1),
        Facing::East => (rb.min_z, rb.max_z, rb.min_x, cz - hr, cz + hr, cx + hp + 1),
    };
    assert_eq!((a, b, e), (ea, eb, ee));
}

#[test]
fn biome_mapping_roads_entrances_and_gaps_hold_across_all_styles() {
    let cases = [
        ("meadow", VillageStyle::Meadow),
        ("desert", VillageStyle::Desert),
        ("savanna", VillageStyle::Savanna),
        ("taiga", VillageStyle::Taiga),
        ("snowfield", VillageStyle::Snowfield),
        ("autumn_grove", VillageStyle::AutumnGrove),
    ];
    let center: [Coord; 3] = [128, 72, -256];

    for (biome, expected) in cases {
        let style = VillageStyle::from_biome(biome);
        assert_eq!(style, expected);
        let tpl = style_templates(style);
        assert!(!tpl.is_empty());

        for seed in 0..4u64 {
            let layout = generate_layout(style, center, seed).expect("valid layout");
            validate_layout(&layout).expect("layout validates");
            assert_eq!(layout.style, style);
            assert_eq!(layout.rotation, Facing::ALL[(seed % 4) as usize]);
            assert_eq!((layout.plots.len(), layout.roads.len()), (tpl.len(), 4));
            assert_tight_union(&layout);

            let plaza = layout.plaza().expect("plaza exists");
            assert_eq!(plaza.bounds.width(), i128::from(PLAZA_SIZE));
            assert_eq!(plaza.bounds.depth(), i128::from(PLAZA_SIZE));
            assert!(plaza.bounds.contains_xz(center[0], center[2]));

            for (road, facing) in layout.roads.iter().zip(Facing::ALL) {
                assert_eq!((road.facing, road.width), (facing, DEFAULT_ROAD_WIDTH));
                check_road(center, &plaza.bounds, facing, road.bounds);
            }

            let (mut ws_total, mut bed_total) = (0u32, 0u32);
            for (i, (plot, raw)) in layout.plots.iter().zip(tpl.iter()).enumerate() {
                let lhs = (plot.index as usize, plot.kind, plot.beds, plot.workstation);
                assert_eq!(lhs, (i, raw.kind, raw.beds, raw.workstation));
                assert_eq!(plot.floor_y, center[1]);
                assert!(plot.bounds.contains_xz(plot.entrance[0], plot.entrance[1]));
                bed_total += u32::from(plot.beds);
                if let Some(ws) = plot.workstation {
                    ws_total += 1;
                    assert_eq!(WorkstationKind::from_block_id(ws.block_id()), Some(ws));
                }

                let b = plot.bounds;
                let mx = (i128::from(b.min_x) + i128::from(b.max_x)).div_euclid(2) as Coord;
                let mz = (i128::from(b.min_z) + i128::from(b.max_z)).div_euclid(2) as Coord;
                let ent = match plot.facing {
                    Facing::North => [mx, b.min_z],
                    Facing::South => [mx, b.max_z],
                    Facing::West => [b.min_x, mz],
                    Facing::East => [b.max_x, mz],
                };
                assert_eq!(plot.entrance, ent);

                if plot.kind != BuildingKind::BellPlaza {
                    assert!(layout.roads.iter().all(|r| !b.intersects(&r.bounds)));
                }
                for other in &layout.plots[i + 1..] {
                    assert!(!b.intersects(&other.bounds));
                    assert!(exact_axis_gap(&b, &other.bounds) >= i128::from(DEFAULT_MIN_GAP));
                }
            }
            assert_eq!(layout.total_beds, bed_total);
            assert_eq!(layout.total_workstations(), ws_total);
        }
    }
}

#[test]
fn rejects_invalid_bounds_overflow_and_layout_violations() {
    for (x, z, w, d) in [
        (0, 0, 0, 5),
        (0, 0, 5, 0),
        (0, 0, -2, 5),
        (0, 0, Coord::MIN, 5),
        (Coord::MAX, 0, 2, 1),
        (0, Coord::MAX, 1, 2),
    ] {
        assert_eq!(PlotBounds::from_origin_size(x, z, w, d), None);
    }

    for bad_center in [
        [Coord::MAX, 64, 0],
        [Coord::MAX - 5, 64, 0],
        [Coord::MIN, 64, 0],
        [Coord::MIN + 5, 64, 0],
        [0, 64, Coord::MAX],
        [0, 64, Coord::MAX - 5],
        [0, 64, Coord::MIN],
        [0, 64, Coord::MIN + 5],
    ] {
        let res = generate_layout(VillageStyle::Meadow, bad_center, 0);
        assert_eq!(res, Err(LayoutError::CoordinateOverflow));
    }

    let base = generate_layout(VillageStyle::Desert, [0, 64, 0], 0).unwrap();

    let mut empty = base.clone();
    empty.plots.clear();
    assert_eq!(validate_layout(&empty), Err(LayoutError::EmptyLayout));

    let mut no_plaza = base.clone();
    no_plaza.plots.retain(|p| p.kind != BuildingKind::BellPlaza);
    assert_eq!(validate_layout(&no_plaza), Err(LayoutError::MissingPlaza));

    let mut bad_x = base.clone();
    bad_x.plots[1].bounds.min_x = bad_x.plots[1].bounds.max_x + 1;
    let err_x = Err(LayoutError::InvalidPlotSize { index: 1 });
    assert_eq!(validate_layout(&bad_x), err_x);

    let mut bad_z = base.clone();
    bad_z.plots[2].bounds.min_z = bad_z.plots[2].bounds.max_z + 1;
    let err_z = Err(LayoutError::InvalidPlotSize { index: 2 });
    assert_eq!(validate_layout(&bad_z), err_z);

    let p1 = base.plots[1].bounds;
    let ok_x = p1.min_x - DEFAULT_MIN_GAP - 5;
    let mut tight_ok = base.clone();
    tight_ok.plots[5].bounds = PlotBounds::from_origin_size(ok_x, p1.min_z, 5, 6).unwrap();
    assert_eq!(validate_layout(&tight_ok), Ok(()));

    let mut tight_bad = tight_ok;
    tight_bad.plots[5].bounds = PlotBounds::from_origin_size(ok_x + 1, p1.min_z, 5, 6).unwrap();
    let gap_err = LayoutError::GapTooSmall {
        first: 1,
        second: 5,
        required: DEFAULT_MIN_GAP,
    };
    assert_eq!(validate_layout(&tight_bad), Err(gap_err));

    let mut overlap = base.clone();
    overlap.plots[2].bounds = overlap.plots[1].bounds;
    let ov_err = LayoutError::PlotOverlap {
        first: 1,
        second: 2,
    };
    assert_eq!(validate_layout(&overlap), Err(ov_err));

    let mut road_hit = base;
    road_hit.plots[1].bounds = road_hit.roads[0].bounds;
    let rd_err = LayoutError::RoadOverlap {
        index: 1,
        facing: road_hit.roads[0].facing,
    };
    assert_eq!(validate_layout(&road_hit), Err(rd_err));
}

#[test]
fn deterministic_across_seed_period_rotation_and_call_order() {
    let center: [Coord; 3] = [-640, 80, 960];

    for style in VillageStyle::ALL {
        for base_seed in 0..4u64 {
            let a = generate_layout(style, center, base_seed).unwrap();
            let b = generate_layout(style, center, base_seed + 4).unwrap();
            let c = generate_layout(style, center, base_seed + 100).unwrap();
            assert_eq!(a.rotation, b.rotation);
            assert_eq!(
                (&a.plots, &a.roads, a.bounds),
                (&b.plots, &b.roads, b.bounds)
            );
            assert_eq!((a.total_beds, &a.plots), (c.total_beds, &c.plots));

            let json = serde_json::to_string(&a).expect("serialize layout");
            let decoded: VillageLayout = serde_json::from_str(&json).expect("deserialize layout");
            assert_eq!(decoded, a);
        }

        let r0 = generate_layout(style, center, 0).unwrap();
        for step in 1..4u8 {
            let rk = generate_layout(style, center, u64::from(step)).unwrap();
            assert_eq!(rk.total_beds, r0.total_beds);
            assert_eq!(rk.total_workstations(), r0.total_workstations());
            for (p0, pk) in r0.plots.iter().zip(rk.plots.iter()) {
                assert_eq!(pk.facing, p0.facing.rotate_steps(step));
                let (w, d) = if step % 2 == 1 {
                    (p0.bounds.depth(), p0.bounds.width())
                } else {
                    (p0.bounds.width(), p0.bounds.depth())
                };
                assert_eq!((pk.bounds.width(), pk.bounds.depth()), (w, d));
            }
        }
    }

    let fwd: Vec<_> = VillageStyle::ALL
        .into_iter()
        .map(|s| generate_layout(s, center, 19).unwrap())
        .collect();
    let mut rev: Vec<_> = VillageStyle::ALL
        .into_iter()
        .rev()
        .map(|s| generate_layout(s, center, 19).unwrap())
        .collect();
    rev.reverse();
    assert_eq!(fwd, rev);
}

#[test]
fn far_64bit_coord_translation_equivariance_and_extreme_gap_safety() {
    let origin: [Coord; 3] = [0, 0, 0];
    let far_anchors: [[Coord; 3]; 4] = [
        [10_000_000_000_000, 64, -10_000_000_000_000],
        [-25_000_000_000_000, -32, 18_000_000_000_000],
        [4_000_000_000_000_000, 128, 4_000_000_000_000_000],
        [-4_000_000_000_000_000, 256, -4_000_000_000_000_000],
    ];

    for style in VillageStyle::ALL {
        let base = generate_layout(style, origin, 3).unwrap();
        for anchor in far_anchors {
            let far = generate_layout(style, anchor, 3).unwrap();
            validate_layout(&far).unwrap();
            assert_eq!(far, generate_layout(style, anchor, 3).unwrap());
            assert_shifted(base.bounds, far.bounds, anchor[0], anchor[2]);
            for (bp, fp) in base.plots.iter().zip(far.plots.iter()) {
                assert_shifted(bp.bounds, fp.bounds, anchor[0], anchor[2]);
                let ent = [bp.entrance[0] + anchor[0], bp.entrance[1] + anchor[2]];
                assert_eq!((fp.entrance, fp.floor_y), (ent, anchor[1]));
            }
            for (br, fr) in base.roads.iter().zip(far.roads.iter()) {
                assert_shifted(br.bounds, fr.bounds, anchor[0], anchor[2]);
            }
        }
    }

    let left = PlotBounds {
        min_x: Coord::MIN,
        max_x: Coord::MIN + 8,
        min_z: -4,
        max_z: 4,
    };
    let right = PlotBounds {
        min_x: Coord::MAX - 8,
        max_x: Coord::MAX,
        min_z: -4,
        max_z: 4,
    };
    assert!(!left.intersects_with_gap(&right, Coord::MAX));
    assert!(!left.intersects_with_gap(&right, -5));
    assert!(left.intersects_with_gap(&left, 0));
    assert!(left.intersects_with_gap(&left, -5));
}
