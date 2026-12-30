//! 验证高空地表移交给绘制端的增量，模拟相机转身、跳转和停止不动。
#[path = "../src/far_view/stream.rs"]
mod stream;
#[path = "../src/far_view/tiles.rs"]
mod tiles;

use mw_horizon::orbit::{plan, Node, View};
use mw_play::FarTerrain;
use mw_world::Coord;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

fn camera() -> View {
    View {
        center: [-3, 5],
        height: 100_000.,
        forward: [0., -0.6, 0.8],
        size: [640, 360],
        fov_y: 70_f32.to_radians(),
        pixels: 2.,
    }
}

#[test]
fn projection_matches_descent_and_keeps_widening() {
    for h in [3072., 4096., 5120., 6144.] {
        assert_eq!(tiles::projected_height(h), h);
    }
    assert!((tiles::projected_height(6145.) - 6145.).abs() < 0.01);
    let high = tiles::projected_height(100_000.);
    assert!(high > tiles::projected_height(10_000.) && high < 10_000.);
    assert!(tiles::projected_height(200_000.) > high);
}

#[test]
fn shared_edges_sample_identical_world_columns() {
    let n = Node {
        origin: [-(1 << 35), 1 << 37],
        level: 9,
        first_child: 0,
    };
    let sample = |x: Coord, z: Coord| [((x >> 9) & 255) as u8, ((z >> 9) & 255) as u8, 0, 1];
    let data = tiles::sample(n, sample);
    let mut east = n;
    east.origin[0] += 32 << n.level;
    let other = tiles::sample(east, sample);
    assert_eq!(data.len(), 34 * 34);
    assert_eq!(data[35], sample(n.origin[0] + 256, n.origin[1] + 256));
    for row in 0..34 {
        let col = 34 * row;
        assert_eq!(data[col + 32..col + 34], other[col..col + 2]);
    }
}

#[test]
fn rapid_turn_reuses_uploaded_slots_and_keeps_complete_roots() {
    let mut cache = tiles::Cache::default();
    let mut old = HashMap::new();
    let mut v = camera();
    let mut pages = cache.select(v);
    for &(_, slot, n) in pages.batch(&mut cache) {
        old.insert((n.origin, n.level), slot);
    }
    assert!(old.len() <= 128 && !pages.done());
    assert!(pages.links[..16].iter().all(|p| p & 65535 != 0));
    v.forward[2] *= -1.;
    let mut next = cache.select(v);
    let mut used = HashSet::new();
    for (n, &link) in plan(v, tiles::LIMIT).iter().zip(&next.links) {
        if let Some(slot) = old.get(&(n.origin, n.level)) {
            assert_eq!(link & 65535, slot + 1);
            assert!(used.insert(*slot));
        } else {
            assert_eq!(link & 65535, 0);
        }
    }
    assert!(used.len() >= 16);
    while !next.done() {
        for &(_, slot, _) in next.batch(&mut cache) {
            assert!(used.insert(slot));
        }
    }
    assert_eq!(used.len(), next.links.len());
    assert!(cache.select(v).done());
}

#[test]
fn recent_pixels_follow_world_positions_and_have_a_limit() {
    let mut recent = tiles::Recent::default();
    let mut n = Node {
        origin: [-(1 << 36), 0],
        level: 3,
        first_child: 0,
    };
    let oldest = n;
    let data = [[1, 2, 3, 4]];
    for _ in 0..2 * tiles::LIMIT {
        recent.remember(&n, &data);
        n.origin[1] += 32 << n.level;
    }
    assert_eq!(recent.get(&oldest), Some(data.as_slice()));
    recent.remember(&n, &data);
    assert!(recent.get(&oldest).is_none());
    n.first_child = 16;
    assert_eq!(recent.get(&n), Some(data.as_slice()));
    n.level += 1;
    assert!(recent.get(&n).is_none());
}

#[test]
fn last_camera_wins_and_resting_does_not_resend() {
    let terrain = Arc::new(FarTerrain::new(2026, true, 2).unwrap());
    let mut background = stream::Stream::start(terrain.clone()).unwrap();
    let mut v = camera();
    let mut pending = None;
    assert!(background.update(v, &mut pending, false));
    v.center = [1 << 36, -(1 << 36)];
    v.forward[2] *= -1.;
    assert!(background.update(v, &mut pending, true));
    let data = pending.take().unwrap();
    let nodes = plan(v, tiles::LIMIT);
    assert_eq!(data.origin, nodes[0].origin);
    assert_eq!(data.links.len(), nodes.len());
    let mut loaded = HashSet::new();
    for (slot, pixels) in data.tiles {
        assert_eq!(pixels.len(), 34 * 34);
        assert_eq!(pixels[35], terrain.aerial(v.center[0], v.center[1]));
        loaded.insert(slot + 1);
    }
    let mut used = HashSet::new();
    for (node, entry) in nodes.iter().zip(data.links) {
        assert_eq!(node.first_child, entry >> 16);
        assert!(loaded.contains(&(entry & 65535)));
        assert!(used.insert(entry & 65535));
    }
    assert!(background.update(v, &mut pending, true));
    assert!(pending.is_none());
}
