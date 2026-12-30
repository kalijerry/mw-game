//! 对照旧规划的完整顺序、生成前缀和缓存复用。

use super::*;

fn reference(s: &ChunkStreamer) -> Vec<[i32; 3]> {
    let mut offsets = ChunkLoader::sorted_offsets(s.cfg.radius_h, s.cfg.radius_v);
    if s.lead != [0; 3] {
        let dot = |a: [f64; 3], b: [f64; 3]| a.into_iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let lead = s.lead.map(f64::from);
        offsets.sort_by_key(|&offset| {
            let p = offset.map(f64::from);
            let center = dot(p, p);
            if center <= 3.0 {
                return center as u64;
            }
            let t = (dot(p, lead) / dot(lead, lead)).clamp(0., 1.);
            let from_path = std::array::from_fn(|i| p[i] - t * lead[i]);
            (center + 3.0 * dot(from_path, from_path)).round() as u64 + 4
        });
    }
    offsets
}

fn check_order(s: &ChunkStreamer) {
    let expected = reference(s);
    let near = s.max_generating().min(expected.len());
    assert_eq!(s.load_offsets[..near], expected[..near]);
    assert_eq!(s.load_offsets, expected);
}

#[test]
fn speed_changes_keep_one_geometry_and_stable_ties() {
    for h in [12, 32, 64] {
        let mut s = test_streamer(1, h, 6);
        let original = s.load_offsets.as_ptr();
        let mut old_builds = 1;
        for velocity in [
            [0.0; 3],
            [100.0, 0.0, 0.0],
            [200.0, 0.0, 0.0],
            [-200.0, 0.0, 0.0],
            [100.0, -100.0, 100.0],
            [0.0; 3],
        ] {
            s.set_motion(velocity);
            let changed = s.lead != s.offsets_lead;
            old_builds += usize::from(changed);
            s.load_cursor = 7;
            s.refresh_load_offsets();
            assert_eq!(original, s.load_offsets.as_ptr());
            assert_eq!(s.load_cursor, if changed { 0 } else { 7 });
            check_order(&s);
            s.load_cursor = 9;
            s.refresh_load_offsets();
            assert_eq!(s.load_cursor, 9);
        }
        assert_eq!((old_builds, s.geometry_builds), (6, 1));
        assert!(s.offset_cache.bucket_passes > 0);
    }
}

#[test]
fn changing_view_with_old_lead_then_crossing_a_column() {
    let mut s = test_streamer(1, 64, 6);
    s.set_motion([800.0, 0.0, 0.0]);
    s.refresh_load_offsets();
    s.set_view(2, 2);
    assert_eq!(s.offset_cache.bucket_passes, 0);
    check_order(&s);
    s.set_vertical(3);
    check_order(&s);
    s.set_view(32, 2);
    assert_eq!(s.geometry_builds, 4);
    check_order(&s);
    s.set_motion([0.0; 3]);
    s.refresh_load_offsets();
    check_order(&s);
    let original = s.load_offsets.as_ptr();
    s.update(BlockPos::new(8, 8, 8));
    s.load_cursor = s.load_offsets.len();
    s.update(BlockPos::new(24, 8, 8));
    assert!(s.load_cursor <= s.cfg.max_generating * depth::MOST);
    assert_eq!(original, s.load_offsets.as_ptr());
    check_order(&s);
}
