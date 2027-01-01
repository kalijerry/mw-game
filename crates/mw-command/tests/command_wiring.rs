//! 指挥台镜头、射线与框选标记的跨模块接线集成测试。

use glam::{DVec3, Vec2};
use mw_command::{
    Area, Marks, Rig, FOV_DEGREES, MAX_DISTANCE, MAX_MARKS, MAX_SIDE, MIN_DISTANCE, POST_BLOCK,
    TILTED_PITCH, TOP_PITCH,
};
use mw_coord::{coord, Coord};

fn hit_ground(rig: &Rig, cursor: Vec2, size: Vec2, ground_y: f64) -> Option<DVec3> {
    let dir = rig.ray(cursor, size).as_dvec3();
    if dir.y.abs() < 1e-9 {
        return None;
    }
    let eye = rig.eye();
    let t = (ground_y - eye.y) / dir.y;
    (t >= 0.0).then_some(eye + dir * t)
}

fn to_cell(pos: DVec3) -> [Coord; 2] {
    [pos.x.floor() as Coord, pos.z.floor() as Coord]
}

#[test]
fn post_block_id_follows_namespace_format() {
    let (ns, name) = POST_BLOCK
        .split_once(':')
        .expect("POST_BLOCK must contain namespace separator");
    assert!(!ns.is_empty());
    assert!(!name.is_empty());
    assert_eq!(POST_BLOCK, "base:command_post");
}

#[test]
fn ray_ground_intersection_wires_into_area_and_marks() {
    let seat = DVec3::new(20.5, 64.0, -10.5);
    let mut rig = Rig::new(seat, 0.0, 120.0);
    let viewport = Vec2::new(1280.0, 720.0);

    let center = hit_ground(&rig, viewport * 0.5, viewport, seat.y)
        .expect("center ray should intersect ground plane");
    assert!((center - seat).length() < 1e-3);

    rig.rotate(std::f32::consts::FRAC_PI_4);
    let from = hit_ground(&rig, Vec2::new(420.0, 240.0), viewport, seat.y)
        .map(to_cell)
        .expect("first corner ray should hit ground");
    let to = hit_ground(&rig, Vec2::new(860.0, 480.0), viewport, seat.y)
        .map(to_cell)
        .expect("second corner ray should hit ground");

    let area = Area::drag(from, to);
    let [w, d] = area.size();
    assert!((1..=MAX_SIDE).contains(&w));
    assert!((1..=MAX_SIDE).contains(&d));

    let border: Vec<_> = area.border().collect();
    let expected_border = if w == 1 && d == 1 {
        1
    } else if w == 1 || d == 1 {
        (w * d) as usize
    } else {
        (2 * (w + d) - 4) as usize
    };
    assert_eq!(border.len(), expected_border);
    for cell in &border {
        let on_x = cell[0] == area.min[0] || cell[0] == area.max[0];
        let on_z = cell[1] == area.min[1] || cell[1] == area.max[1];
        assert!(on_x || on_z, "border cell outside perimeter: {cell:?}");
        assert!(cell[0] >= area.min[0] && cell[0] <= area.max[0]);
        assert!(cell[1] >= area.min[1] && cell[1] <= area.max[1]);
    }

    let mut marks = Marks::default();
    assert!(marks.add(area));
    assert_eq!(marks.areas(), &[area]);
}

#[test]
fn rig_clamps_range_ground_blend_zoom_and_viewport_edges() {
    let seat = DVec3::new(5.0, 70.0, -3.0);
    let mut pinned = Rig::new(seat, 0.0, -25.0);
    pinned.pan(40.0, -60.0);
    assert_eq!(pinned.focus(), seat);

    pinned.follow_ground(100.0, -0.5);
    assert_eq!(pinned.focus().y, 70.0);
    pinned.follow_ground(90.0, 0.5);
    assert_eq!(pinned.focus().y, 80.0);
    pinned.follow_ground(64.0, 2.5);
    assert_eq!(pinned.focus().y, 64.0);

    let mut zoom_clamped = Rig::new(seat, 0.0, 50.0);
    let mut zoom_step = Rig::new(seat, 0.0, 50.0);
    zoom_clamped.zoom(0);
    assert_eq!(zoom_clamped.distance(), 36.0);
    zoom_clamped.zoom(-100);
    zoom_step.zoom(-20);
    assert_eq!(zoom_clamped.distance(), MAX_DISTANCE);
    assert_eq!(zoom_step.distance(), MAX_DISTANCE);

    let mut zoom_in_a = Rig::new(seat, 0.0, 50.0);
    let mut zoom_in_b = Rig::new(seat, 0.0, 50.0);
    zoom_in_a.zoom(100);
    zoom_in_b.zoom(20);
    assert_eq!(zoom_in_a.distance(), MIN_DISTANCE);
    assert_eq!(zoom_in_b.distance(), MIN_DISTANCE);

    assert_eq!(
        pinned.ray(Vec2::new(10.0, 10.0), Vec2::new(-1.0, 600.0)),
        pinned.forward()
    );
    assert_eq!(
        pinned.ray(Vec2::new(10.0, 10.0), Vec2::new(800.0, 0.0)),
        pinned.forward()
    );
}

#[test]
fn rig_pitch_rotation_wrapping_and_ray_fov_are_consistent() {
    let mut rig = Rig::new(DVec3::ZERO, 0.0, 100.0);
    let tilted = rig.forward();
    assert!((tilted.length() - 1.0).abs() < 1e-6);
    assert!((tilted.y + TILTED_PITCH.sin()).abs() < 1e-6);

    rig.toggle_top();
    let top = rig.forward();
    assert!((top.length() - 1.0).abs() < 1e-6);
    assert!((top.y + TOP_PITCH.sin()).abs() < 1e-6);
    assert!(top.y < tilted.y);

    rig.toggle_top();
    assert!((rig.forward() - tilted).length() < 1e-6);

    let mut wrapped = rig;
    wrapped.rotate(-std::f32::consts::TAU * 3.0 + 1.25);
    rig.rotate(1.25);
    assert!((wrapped.forward() - rig.forward()).length() < 1e-5);

    let size = Vec2::new(1000.0, 1000.0);
    let top_edge = rig.ray(Vec2::new(500.0, 0.0), size);
    let bot_edge = rig.ray(Vec2::new(500.0, 1000.0), size);
    let half_fov = top_edge.dot(rig.forward()).acos();
    assert!((half_fov - (FOV_DEGREES * 0.5).to_radians()).abs() < 1e-4);
    assert!((bot_edge.dot(rig.forward()).acos() - half_fov).abs() < 1e-4);
    assert!((top_edge.length() - 1.0).abs() < 1e-6);
}

#[test]
fn area_handles_64_bit_coords_and_saturating_boundaries() {
    let base: Coord = 10_000_000_000_000;
    let far_pos = base + coord(MAX_SIDE + 50);
    let far_neg = base - coord(MAX_SIDE + 50);

    let se = Area::drag([base, base], [far_pos, far_pos]);
    assert_eq!(se.min, [base, base]);
    assert_eq!(
        se.max,
        [base + coord(MAX_SIDE - 1), base + coord(MAX_SIDE - 1)]
    );
    assert_eq!(se.size(), [MAX_SIDE, MAX_SIDE]);

    let nw = Area::drag([base, base], [far_neg, far_neg]);
    assert_eq!(nw.max, [base, base]);
    assert_eq!(
        nw.min,
        [base - coord(MAX_SIDE - 1), base - coord(MAX_SIDE - 1)]
    );
    assert_eq!(nw.size(), [MAX_SIDE, MAX_SIDE]);

    let near_max = Coord::MAX - 2;
    let clamped_hi = Area::drag([near_max, near_max], [Coord::MAX, Coord::MAX]);
    assert_eq!(clamped_hi.min, [near_max, near_max]);
    assert_eq!(clamped_hi.max, [Coord::MAX, Coord::MAX]);
    assert_eq!(clamped_hi.size(), [3, 3]);

    let near_min = Coord::MIN + 2;
    let clamped_lo = Area::drag([near_min, near_min], [Coord::MIN, Coord::MIN]);
    assert_eq!(clamped_lo.min, [Coord::MIN, Coord::MIN]);
    assert_eq!(clamped_lo.max, [near_min, near_min]);
    assert_eq!(clamped_lo.size(), [3, 3]);

    let exact_edge = Area::drag([base, base], [base + coord(3), base + coord(2)]);
    let cells: Vec<_> = exact_edge.border().collect();
    assert_eq!(cells.len(), 10);
    assert_eq!(
        cells[0..4],
        [
            [base, base],
            [base + 1, base],
            [base + 2, base],
            [base + 3, base]
        ]
    );
    assert_eq!(
        cells[4..8],
        [
            [base, base + 2],
            [base + 1, base + 2],
            [base + 2, base + 2],
            [base + 3, base + 2]
        ]
    );
    assert_eq!(cells[8..10], [[base, base + 1], [base + 3, base + 1]]);
}

#[test]
fn marks_reject_overflow_without_mutation_and_preserve_order() {
    let mut marks = Marks::default();
    assert_eq!(marks.pop(), None);
    assert!(marks.areas().is_empty());

    let origin: Coord = -5_000_000_000;
    for i in 0..MAX_MARKS {
        let x = origin + i as Coord;
        assert!(marks.add(Area::drag([x, origin], [x, origin + 1])));
    }
    let before = marks.areas().to_vec();
    let extra = Area::drag([origin + 999, origin], [origin + 1000, origin + 2]);
    assert!(!marks.add(extra));
    assert_eq!(marks.areas(), before.as_slice());

    let popped = marks.pop().expect("full marks must pop last element");
    assert_eq!(popped.min[0], origin + (MAX_MARKS - 1) as Coord);
    assert!(marks.add(extra));
    assert_eq!(marks.areas().len(), MAX_MARKS);
    assert_eq!(marks.areas().last(), Some(&extra));
}

#[test]
fn command_pipeline_is_deterministic() {
    let run = || {
        let seat = DVec3::new(-4_200_000.5, 68.0, 9_100_000.25);
        let mut rig = Rig::new(seat, 0.35, 80.0);
        let mut marks = Marks::default();
        let viewport = Vec2::new(1920.0, 1080.0);

        for step in 0..6 {
            rig.pan(step as f32 * 1.5, -step as f32 * 0.75);
            rig.rotate(0.25);
            rig.zoom(if step % 2 == 0 { 2 } else { -1 });
            if step == 3 {
                rig.toggle_top();
            }
            rig.follow_ground(68.0 + step as f64 * 0.5, 0.4);
            let a = hit_ground(&rig, Vec2::new(640.0, 360.0), viewport, seat.y)
                .map(to_cell)
                .expect("a hits ground");
            let b = hit_ground(&rig, Vec2::new(1280.0, 720.0), viewport, seat.y)
                .map(to_cell)
                .expect("b hits ground");
            assert!(marks.add(Area::drag(a, b)));
        }
        (rig, marks)
    };

    assert_eq!(run(), run());
}
