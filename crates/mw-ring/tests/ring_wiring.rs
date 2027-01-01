//! `mw-ring` 跨模块联动集成测试：尺寸校验、轨道推导、放置规则、框架分区、
//! 坐标换算与重力场阈值之间的一致性与边界行为。
use std::collections::BTreeSet;
use std::f64::consts::TAU;

use mw_ring::{
    Cell, Flat, GravityField, PlaceCheck, RingShape, ShapeError, Zone, DEFAULT_MIN_GRAVITY_RATIO,
    DEFAULT_NARROW_EPSILON, FIELD_ENTER, FIELD_LEAVE, LEGACY_ALONG, LEGACY_AROUND, MIN_RADIUS,
    ORBITAL_ALONG, ORBITAL_AROUND, ORBITAL_RIM, SKIN_LAYERS,
};

fn cell(u: i32, h: i32, s: i32) -> Cell {
    Cell { u, h, s }
}

fn flat(u: f64, h: f64, s: f64) -> Flat {
    Flat { u, h, s }
}

fn vec_norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn vec_dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    vec_norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

#[test]
fn for_dimensions_and_shape_errors_coordinate_with_defaults() {
    assert_eq!(
        RingShape::for_dimensions(ORBITAL_ALONG, ORBITAL_AROUND),
        Some(RingShape::standard())
    );
    assert_eq!(
        RingShape::for_dimensions(LEGACY_ALONG, LEGACY_AROUND),
        Some(RingShape::legacy())
    );
    for (along, around) in [
        (4090, ORBITAL_AROUND),
        (ORBITAL_ALONG, 72),
        (0, 80),
        (288, 80),
    ] {
        assert_eq!(RingShape::for_dimensions(along, around), None);
    }

    for rim in [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        -1.0,
        f64::from(SKIN_LAYERS),
    ] {
        assert_eq!(
            RingShape::new(ORBITAL_ALONG, ORBITAL_AROUND, rim),
            Err(ShapeError::ThinRim)
        );
    }

    let messages: BTreeSet<String> = [
        ShapeError::Misaligned,
        ShapeError::TooSmall,
        ShapeError::ThinRim,
        ShapeError::NoDeck,
    ]
    .into_iter()
    .map(|e| e.to_string())
    .collect();
    assert_eq!(messages.len(), 4);
    assert!(messages.iter().all(|m| !m.is_empty()));
}

#[test]
fn rated_spin_parameters_are_consistent_and_reject_invalid_gravity() {
    for ring in [RingShape::standard(), RingShape::legacy()] {
        let r0 = ring.inner_deck_radius();
        for g in [0.5, 1.0, 9.81] {
            let omega = ring.rated_omega(g);
            let period = ring.rated_period(g);
            let rev_per_sec = ring.rated_rev_per_sec(g);
            assert!((omega * omega * r0 - g).abs() < 1e-10);
            assert!((omega * period - TAU).abs() < 1e-10);
            assert!((period * rev_per_sec - 1.0).abs() < 1e-10);
        }

        for bad_g in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(ring.rated_omega(bad_g), 0.0);
            assert_eq!(ring.rated_period(bad_g), 0.0);
            assert_eq!(ring.rated_rev_per_sec(bad_g), 0.0);
        }
    }
}

#[test]
fn max_build_height_follows_binding_constraint_and_rejects_bad_inputs() {
    let ring = RingShape::standard();
    let r0 = ring.inner_deck_radius();

    // 默认参数：收窄上限 5% 比重力下限 90%（允许 10%）更紧。
    assert_eq!(
        ring.inner_build_height_limit(),
        ring.max_build_height(DEFAULT_NARROW_EPSILON, DEFAULT_MIN_GRAVITY_RATIO, 1.0)
    );
    assert_eq!(
        ring.max_build_height(0.05, 0.90, 1.0),
        (r0 * 0.05).floor() as i32
    );
    // 重力下限更紧（1 - 0.96 = 0.04 < 0.05）。
    assert_eq!(
        ring.max_build_height(0.05, 0.96, 1.0),
        (r0 * 0.04).floor() as i32
    );
    // 按比例放大 a_min 与 g_surface 结果保持不变。
    assert_eq!(
        ring.max_build_height(0.08, 9.5, 10.0),
        ring.max_build_height(0.08, 0.95, 1.0)
    );

    for (eps, a_min, g) in [
        (0.0, 0.9, 1.0),
        (-0.1, 0.9, 1.0),
        (f64::NAN, 0.9, 1.0),
        (f64::INFINITY, 0.9, 1.0),
        (0.05, 0.0, 1.0),
        (0.05, -0.5, 1.0),
        (0.05, 1.0, 1.0),
        (0.05, 1.2, 1.0),
        (0.05, f64::NAN, 1.0),
        (0.05, 0.9, f64::INFINITY),
    ] {
        assert_eq!(ring.max_build_height(eps, a_min, g), 0);
    }
}

#[test]
fn place_check_and_is_over_height_coordinate_across_zones_and_wraps() {
    let ring = RingShape::standard();
    let max_h = ring.inner_build_height_limit();
    let (inner_s, outer_s, rim_s) = (5, (ring.around() / 2) as i32 + 5, 30);
    let (along, around) = (ring.along() as i32, ring.around() as i32);

    // 内甲板：最高合法层 h = max_h - 1；超限层 h = max_h 仍可拆（buildable == true）。
    let top_ok = cell(10, max_h - 1, inner_s);
    assert_eq!(ring.check_place(top_ok), PlaceCheck::Allowed);
    assert!(ring.placeable(top_ok) && !ring.is_over_height(top_ok) && ring.buildable(top_ok));

    let over = cell(10, max_h, inner_s);
    assert_eq!(
        ring.check_place(over),
        PlaceCheck::OverHeight { max_height: max_h }
    );
    assert!(!ring.placeable(over) && ring.is_over_height(over) && ring.buildable(over));

    // 外甲板不受内甲板限高约束。
    let outer_high = cell(10, max_h + 12, outer_s);
    assert_eq!(ring.check_place(outer_high), PlaceCheck::Allowed);
    assert!(ring.placeable(outer_high) && !ring.is_over_height(outer_high));

    // 边缘与骨架均不可放置、不可建，也不算内甲板超限。
    for bad in [
        cell(10, 0, rim_s),
        cell(10, -SKIN_LAYERS - 1, inner_s),
        cell(10, -SKIN_LAYERS - 1, outer_s),
    ] {
        assert_eq!(ring.check_place(bad), PlaceCheck::NotBuildable);
        assert!(!ring.placeable(bad) && !ring.buildable(bad) && !ring.is_over_height(bad));
    }

    // 跨接缝绕圈后，所有规则判定与归一格完全一致。
    for base in [top_ok, over, outer_high, cell(10, 0, rim_s)] {
        let wrapped = cell(base.u - along * 2, base.h, base.s + around * 3);
        assert_eq!(ring.normalize(wrapped), ring.normalize(base));
        assert_eq!(ring.check_place(wrapped), ring.check_place(base));
        assert_eq!(ring.placeable(wrapped), ring.placeable(base));
        assert_eq!(ring.is_over_height(wrapped), ring.is_over_height(base));
        assert_eq!(ring.buildable(wrapped), ring.buildable(base));
        assert_eq!(ring.is_frame(wrapped), ring.is_frame(base));
    }
}

#[test]
fn is_frame_and_buildable_partition_skin_and_skeleton_layers() {
    let ring = RingShape::standard();
    for s in 0..ring.around() as i32 {
        let deep = cell(7, -SKIN_LAYERS - 1, s);
        assert!(ring.is_frame(deep) && !ring.buildable(deep));
        for h in -SKIN_LAYERS..0 {
            let c = cell(7, h, s);
            assert_ne!(ring.is_frame(c), ring.buildable(c), "s={s}, h={h}");
        }
        for h in [0, 1, ring.inner_build_height_limit()] {
            assert!(!ring.is_frame(cell(7, h, s)));
        }
    }
}

#[test]
fn wrapped_coordinates_agree_across_to_world_to_flat_and_cell_at() {
    let ring = RingShape::standard();
    let along = f64::from(ring.along());
    let around = f64::from(ring.around());
    let points = [
        flat(12.25, 0.5, 4.5),
        flat(along - 0.25, 2.5, around - 0.25),
        flat(100.75, 1.5, around / 2.0 + 6.25),
        flat(250.5, 3.5, 28.5),
    ];

    for p in points {
        let shifted = flat(p.u + along * 2.0, p.h, p.s - around * 3.0);
        assert!(vec_dist(ring.to_world(p), ring.to_world(shifted)) < 1e-9);
        let rt = ring.to_flat(ring.to_world(shifted));
        assert!(rt.u >= 0.0 && rt.u < along && rt.s >= 0.0 && rt.s < around);
        assert_eq!(ring.cell_at(rt), ring.cell_at(p));
        assert_eq!(ring.cell_at(shifted), ring.cell_at(p));
    }

    // 极小负坐标不会舍入到上界之外。
    let near_zero = ring.to_flat(ring.to_world(flat(-1e-12, 0.0, -1e-12)));
    assert!(near_zero.u >= 0.0 && near_zero.u < along);
    assert!(near_zero.s >= 0.0 && near_zero.s < around);
}

#[test]
fn stretch_frame_and_distance_respect_zone_invariants() {
    let ring = RingShape::standard();
    let (along, around) = (f64::from(ring.along()), f64::from(ring.around()));
    let (inner_s, outer_s, rim_s) = (5.0, around / 2.0 + 5.0, 30.0);

    assert_eq!(ring.zone(inner_s), Zone::Inner);
    assert_eq!(ring.zone(outer_s), Zone::Outer);
    assert_eq!(ring.zone(rim_s), Zone::Rim);

    let (inner_low, inner_high) = (ring.stretch(0.0, inner_s), ring.stretch(10.0, inner_s));
    assert!(inner_low.along < 1.0 && inner_high.along < inner_low.along);
    assert_eq!((inner_low.around, inner_high.around), (1.0, 1.0));

    let (outer_low, outer_high) = (ring.stretch(0.0, outer_s), ring.stretch(10.0, outer_s));
    assert!(outer_low.along > 1.0 && outer_high.along > outer_low.along);
    assert_eq!((outer_low.around, outer_high.around), (1.0, 1.0));

    let (rim_low, rim_high) = (ring.stretch(0.0, rim_s), ring.stretch(6.0, rim_s));
    assert!((rim_low.around - 1.0).abs() < 1e-12);
    assert!((rim_high.around - (ORBITAL_RIM + 6.0) / ORBITAL_RIM).abs() < 1e-12);
    assert!(rim_high.around > rim_low.around);

    let (f0, f1) = (
        ring.frame(25.0, inner_s),
        ring.frame(25.0 + along, inner_s + around),
    );
    for (a, b) in [(f0.along, f1.along), (f0.up, f1.up), (f0.around, f1.around)] {
        assert!((vec_norm(a) - 1.0).abs() < 1e-12 && vec_dist(a, b) < 1e-12);
    }

    let (a, b, c) = (
        flat(0.0, 0.0, inner_s),
        flat(40.0, 4.0, rim_s),
        flat(80.0, 2.0, outer_s),
    );
    assert_eq!(ring.distance(a, a), 0.0);
    assert!((ring.distance(a, b) - ring.distance(b, a)).abs() < 1e-12);
    assert!(ring.distance(a, c) <= ring.distance(a, b) + ring.distance(b, c) + 1e-12);
}

#[test]
fn gravity_field_and_minimum_valid_ring_thresholds_coordinate() {
    let std_ring = RingShape::standard();
    let std_limit = f64::from(std_ring.inner_build_height_limit());
    assert!(std_ring.field_enter() > FIELD_ENTER && std_ring.field_leave() > FIELD_LEAVE);
    assert!(std_ring.field_enter() > std_limit && std_ring.field_leave() > std_ring.field_enter());

    // 最小合法环：304 / 2π ≈ 48.383 >= MIN_RADIUS (48.0)。
    let min_ring = RingShape::new(304, 80, ORBITAL_RIM).expect("minimum aligned ring is valid");
    assert!(min_ring.radius() >= MIN_RADIUS && min_ring.rated_period(1.0) > 0.0);
    assert!(min_ring.field_enter() >= FIELD_ENTER && min_ring.field_leave() >= FIELD_LEAVE);
    assert!(min_ring.field_leave() > min_ring.field_enter());

    let p = flat(15.25, 1.5, 6.5);
    assert_eq!(
        min_ring.cell_at(min_ring.to_flat(min_ring.to_world(p))),
        min_ring.cell_at(p)
    );
    assert_eq!(min_ring.check_place(cell(15, 0, 6)), PlaceCheck::Allowed);

    let mut inside = GravityField::new(true);
    assert!(inside.inside() && !inside.update(FIELD_LEAVE - 0.1));
    assert!(inside.update(FIELD_LEAVE) && !inside.inside());

    let mut outside = GravityField::new(false);
    assert!(!outside.inside() && !outside.update(FIELD_ENTER));
    assert!(outside.update(FIELD_ENTER - 0.1) && outside.inside());
}
