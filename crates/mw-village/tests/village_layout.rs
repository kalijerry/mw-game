use mw_coord::Coord;
use mw_village::village_layout::{
    generate_layout, style_templates, validate_layout, Facing, LayoutError, PlotBounds,
    DEFAULT_MIN_GAP, DEFAULT_ROAD_WIDTH, PLAZA_SIZE,
};
use mw_village::village_styles::{BuildingKind, VillageStyle, WorkstationKind};

#[test]
fn all_six_styles_generate_valid_non_overlapping_layouts_across_rotations() {
    let center: [Coord; 3] = [120, 64, -80];
    for style in VillageStyle::ALL {
        assert!(!style_templates(style).is_empty());
        for seed in 0..4u64 {
            let layout = generate_layout(style, center, seed)
                .unwrap_or_else(|e| panic!("{style:?} seed {seed} failed: {e:?}"));
            validate_layout(&layout).unwrap();

            assert_eq!(layout.style, style);
            assert_eq!(layout.rotation, Facing::ALL[(seed % 4) as usize]);
            assert_eq!(layout.min_gap, DEFAULT_MIN_GAP);
            assert_eq!(layout.road_width, DEFAULT_ROAD_WIDTH);
            assert_eq!(layout.roads.len(), 4);

            // 每套风格必须覆盖全部 6 类功能建筑。
            for kind in BuildingKind::ALL {
                assert!(
                    layout.plots.iter().any(|p| p.kind == kind),
                    "{style:?} missing building kind {kind:?}"
                );
            }

            // 铜钟广场严格居中。
            let plaza = layout.plaza().expect("bell plaza must exist");
            assert_eq!(plaza.bounds.width(), i128::from(PLAZA_SIZE));
            assert_eq!(plaza.bounds.depth(), i128::from(PLAZA_SIZE));
            assert!(plaza.bounds.contains_xz(center[0], center[2]));

            // 全部地块与道路均在外接包围盒之内，且床位/工位汇总一致。
            let bed_sum: u32 = layout.plots.iter().map(|p| u32::from(p.beds)).sum();
            assert_eq!(layout.total_beds, bed_sum);
            assert!(layout.total_beds >= 4);
            assert!(layout.total_workstations() >= 3);

            for plot in &layout.plots {
                assert!(layout
                    .bounds
                    .contains_xz(plot.bounds.min_x, plot.bounds.min_z));
                assert!(layout
                    .bounds
                    .contains_xz(plot.bounds.max_x, plot.bounds.max_z));
                assert!(plot.bounds.contains_xz(plot.entrance[0], plot.entrance[1]));
                assert_eq!(plot.floor_y, center[1]);
            }
            for road in &layout.roads {
                assert!(layout
                    .bounds
                    .contains_xz(road.bounds.min_x, road.bounds.min_z));
                assert!(layout
                    .bounds
                    .contains_xz(road.bounds.max_x, road.bounds.max_z));
                assert!(!plaza.bounds.intersects(&road.bounds));
            }
        }
    }
}

#[test]
fn layout_is_deterministic_and_rotation_shifts_facing() {
    let center: [Coord; 3] = [0, 70, 0];
    let a = generate_layout(VillageStyle::Meadow, center, 17).unwrap();
    let b = generate_layout(VillageStyle::Meadow, center, 17).unwrap();
    assert_eq!(a, b);

    let r0 = generate_layout(VillageStyle::Taiga, center, 0).unwrap();
    let r1 = generate_layout(VillageStyle::Taiga, center, 1).unwrap();
    assert_eq!(r0.rotation, Facing::North);
    assert_eq!(r1.rotation, Facing::East);
    assert_eq!(r1.plots[1].facing, r0.plots[1].facing.rotate_steps(1));
    assert_eq!(
        r0.workstation_count(WorkstationKind::BlastFurnace),
        r1.workstation_count(WorkstationKind::BlastFurnace)
    );
}

#[test]
fn large_64bit_coords_and_overflow_guards() {
    let far: [Coord; 3] = [10_000_000_000, 64, -10_000_000_000];
    for style in VillageStyle::ALL {
        let layout = generate_layout(style, far, 3).unwrap();
        validate_layout(&layout).unwrap();
        let plaza = layout.plaza().unwrap();
        assert!(plaza.bounds.contains_xz(far[0], far[2]));
    }

    assert_eq!(
        generate_layout(VillageStyle::Meadow, [Coord::MAX, 64, 0], 0),
        Err(LayoutError::CoordinateOverflow)
    );
    assert_eq!(
        generate_layout(VillageStyle::Desert, [0, 64, Coord::MIN], 2),
        Err(LayoutError::CoordinateOverflow)
    );

    // 极端跨越 i64 全范围的包围盒计算不应溢出或 panic。
    let a = PlotBounds {
        min_x: Coord::MIN,
        max_x: Coord::MIN + 4,
        min_z: -2,
        max_z: 2,
    };
    let b = PlotBounds {
        min_x: Coord::MAX - 4,
        max_x: Coord::MAX,
        min_z: -2,
        max_z: 2,
    };
    assert!(!a.intersects_with_gap(&b, 100));
    assert!(a.intersects(&a));
}

#[test]
fn validator_catches_overlap_gap_and_road_violations() {
    let mut layout = generate_layout(VillageStyle::Meadow, [0, 64, 0], 0).unwrap();

    // 制造重叠。
    layout.plots[2].bounds = layout.plots[1].bounds;
    assert_eq!(
        validate_layout(&layout),
        Err(LayoutError::PlotOverlap {
            first: 1,
            second: 2
        })
    );

    // 制造净间隔不足（gap = 1 < DEFAULT_MIN_GAP = 2）。
    let mut gap_layout = generate_layout(VillageStyle::Meadow, [0, 64, 0], 0).unwrap();
    let p1 = gap_layout.plots[1].bounds;
    gap_layout.plots[5].bounds =
        PlotBounds::from_origin_size(p1.min_x - 5, p1.min_z, 4, 4).unwrap();
    assert_eq!(
        validate_layout(&gap_layout),
        Err(LayoutError::GapTooSmall {
            first: 1,
            second: 5,
            required: DEFAULT_MIN_GAP,
        })
    );

    // 制造道路侵占。
    let mut road_layout = generate_layout(VillageStyle::Meadow, [0, 64, 0], 0).unwrap();
    road_layout.plots[1].bounds = road_layout.roads[0].bounds;
    assert_eq!(
        validate_layout(&road_layout),
        Err(LayoutError::RoadOverlap {
            index: 1,
            facing: road_layout.roads[0].facing,
        })
    );

    // 缺少广场与空布局。
    let mut no_plaza = generate_layout(VillageStyle::Meadow, [0, 64, 0], 0).unwrap();
    no_plaza.plots.retain(|p| p.kind != BuildingKind::BellPlaza);
    assert_eq!(validate_layout(&no_plaza), Err(LayoutError::MissingPlaza));

    no_plaza.plots.clear();
    assert_eq!(validate_layout(&no_plaza), Err(LayoutError::EmptyLayout));
}

#[test]
fn style_specific_workstations_and_quotas_are_distinct() {
    let meadow = generate_layout(VillageStyle::Meadow, [0, 64, 0], 0).unwrap();
    assert_eq!(meadow.workstation_count(WorkstationKind::Composter), 2);
    assert_eq!(meadow.workstation_count(WorkstationKind::BlastFurnace), 1);

    let taiga = generate_layout(VillageStyle::Taiga, [0, 64, 0], 0).unwrap();
    assert_eq!(taiga.workstation_count(WorkstationKind::Stonecutter), 1);
    assert_eq!(taiga.workstation_count(WorkstationKind::Barrel), 1);

    let snow = generate_layout(VillageStyle::Snowfield, [0, 64, 0], 0).unwrap();
    assert_eq!(snow.workstation_count(WorkstationKind::BrewingStand), 1);
    assert_eq!(snow.workstation_count(WorkstationKind::Cauldron), 1);
}
