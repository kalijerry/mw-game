//! 镜头与框选的公开行为。

use glam::{DVec3, Vec2};
use mw_command::{Area, Marks, Rig, MAX_MARKS, MAX_SIDE, MIN_DISTANCE};
use mw_coord::{coord, Coord};

fn rig() -> Rig {
    Rig::new(DVec3::new(10., 64., 10.), 0., 100.)
}

#[test]
fn pan_follows_the_screen_and_stays_in_range() {
    let mut r = rig();
    r.pan(3., 5.);
    assert!((r.focus() - DVec3::new(13., 64., 5.)).length() < 1e-4);
    r.rotate(std::f32::consts::FRAC_PI_2);
    r.pan(0., 2.);
    assert!((r.focus() - DVec3::new(15., 64., 5.)).length() < 1e-4);
    r.pan(0., 1000.);
    assert_eq!(r.focus().x, 110.);
}

#[test]
fn eye_stays_above_and_looks_at_the_focus() {
    let mut r = rig();
    for _ in 0..2 {
        assert!(r.eye().y > r.focus().y);
        let back = r.eye() + (r.forward() * r.distance()).as_dvec3();
        assert!((back - r.focus()).length() < 1e-3);
        r.toggle_top();
    }
    r.zoom(100);
    assert_eq!(r.distance(), MIN_DISTANCE);
}

#[test]
fn screen_center_ray_is_forward_and_edges_lean_the_right_way() {
    let r = rig();
    let size = Vec2::new(1600., 900.);
    assert!((r.ray(size * 0.5, size) - r.forward()).length() < 1e-5);
    assert!(r.ray(Vec2::new(1600., 450.), size).x > 0.);
    assert!(r.ray(Vec2::new(800., 0.), size).y > r.forward().y);
    assert_eq!(r.ray(Vec2::ZERO, Vec2::ZERO), r.forward());
}

#[test]
fn drag_is_ordered_and_capped() {
    let a = Area::drag([5, 5], [2, 9]);
    assert_eq!((a.min, a.max), ([2, 5], [5, 9]));
    assert_eq!(a.size(), [4, 5]);
    let big = Area::drag([0, 0], [-1000, 1000]);
    assert_eq!(big.size(), [MAX_SIDE, MAX_SIDE]);
    assert_eq!(big.max[0], 0);
    assert_eq!(big.min[1], 0);
}

#[test]
fn border_lists_each_edge_column_once() {
    for (to, count) in [([0, 0], 1), ([3, 0], 4), ([0, 3], 4), ([3, 2], 10)] {
        let mut cells: Vec<_> = Area::drag([0, 0], to).border().collect();
        assert_eq!(cells.len(), count, "{to:?}");
        cells.sort_unstable();
        cells.dedup();
        assert_eq!(cells.len(), count, "{to:?}");
    }
}

#[test]
fn marks_are_bounded_and_popped_last_first() {
    let mut m = Marks::default();
    for i in 0..MAX_MARKS as i32 {
        assert!(m.add(Area::drag([coord(i), 0], [coord(i), 0])));
    }
    assert!(!m.add(Area::drag([0, 0], [0, 0])));
    assert_eq!(m.pop().map(|a| a.min[0]), Some(MAX_MARKS as Coord - 1));
    assert_eq!(m.areas().len(), MAX_MARKS - 1);
}

#[test]
fn the_camera_moves_the_same_far_from_the_origin() {
    let walk = |seat: DVec3| {
        let mut r = Rig::new(seat, 0.7, 100.);
        for _ in 0..50 {
            r.pan(0.25, 0.5);
        }
        r.follow_ground(70., 1.);
        (r.focus() - seat, r.eye() - seat)
    };
    let (focus, eye) = walk(DVec3::new(0.5, 64.5, 0.5));
    for far in [99_999_999_000.5, -99_999_999_000.5] {
        let (f, e) = walk(DVec3::new(far, 64.5, -far));
        // 双精度在这里一步约 0.000015 格。
        assert!(
            f.distance(focus) < 2e-3 && e.distance(eye) < 2e-3,
            "{f} {e}"
        );
    }
}
