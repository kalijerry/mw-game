mod common;
use common::{settle, streamer_lod, Shown};
use mw_stream::LodRing;
use mw_world::BlockPos;

const RINGS: [LodRing; 1] = [LodRing { from: 3, step: 4 }];

/// Vertices in chunks whose horizontal distance from the centre is below
/// (`near`) or at least (`!near`) `radius` chunks.
fn count_within(shown: &Shown, near: bool, centre: i32, radius: i32) -> usize {
    shown
        .meshes
        .iter()
        .filter(|(k, _)| ((k[0] - centre).pow(2) + k[2].pow(2) >= radius * radius) != near)
        .map(|(_, m)| m.opaque.vertices.len())
        .sum()
}

fn count(shown: &Shown, near: bool, centre: i32) -> usize {
    count_within(shown, near, centre, 3)
}

#[test]
fn far_chunks_use_far_fewer_vertices_than_a_fine_mesh_of_the_same_ground() {
    let at = BlockPos::new(8, 70, 8);
    let (mut fine, mut coarse) = (Shown::default(), Shown::default());
    let mut a = streamer_lod(7, 3, 5, 2, Vec::new());
    settle(&mut a, at, &mut fine);
    let mut b = streamer_lod(7, 3, 5, 2, RINGS.to_vec());
    settle(&mut b, at, &mut coarse);
    // Same near ground, coarser far ground.
    assert!(count(&coarse, false, 0) < count(&fine, false, 0));
    // Ground two or more chunks inside the ring is untouched.
    assert_eq!(
        count_within(&coarse, true, 0, 2),
        count_within(&fine, true, 0, 2)
    );
    // Fine chunks next to coarse ones add boundary faces that cover the seam, never fewer.
    assert!(count(&coarse, true, 0) >= count(&fine, true, 0));
}

#[test]
fn walking_toward_far_ground_swaps_it_for_fine_meshes_and_back() {
    let (start, ahead) = (BlockPos::new(8, 70, 8), BlockPos::new(8 + 16 * 4, 70, 8));
    let mut shown = Shown::default();
    let mut s = streamer_lod(7, 3, 5, 2, RINGS.to_vec());
    settle(&mut s, start, &mut shown);
    let before = shown.meshes.values().map(|m| m.revision).max().unwrap();
    settle(&mut s, ahead, &mut shown);
    // Chunks the player walked toward were rebuilt (revision grew) at some point.
    assert!(shown.builds.values().any(|n| *n >= 2));
    assert!(shown.meshes.values().map(|m| m.revision).max().unwrap() > before);
    for m in shown.meshes.values() {
        assert!(m.opaque.is_valid() && m.translucent.is_valid());
    }
}

/// 走过去和直接在那里加载，画出来的必须一样：粗细交界处不能留下按旧邻居画的侧面。
#[test]
fn seams_after_walking_match_a_fresh_load() {
    let at = |chunk: i32| BlockPos::new(8 + 16 * chunk, 70, 8);
    let (mut walked, mut fresh) = (Shown::default(), Shown::default());
    let rings = vec![LodRing { from: 4, step: 4 }];
    let mut a = streamer_lod(7, 3, 7, 2, rings.clone());
    for chunk in 0..=4 {
        settle(&mut a, at(chunk), &mut walked);
    }
    let mut b = streamer_lod(7, 3, 7, 2, rings.clone());
    settle(&mut b, at(4), &mut fresh);
    // 靠近环的区块有一圈滞后，只比连邻居都在滞后之外的。
    let inner = |k: &&[i32; 3]| (k[0] - 4).pow(2) + k[2].pow(2) <= 1;
    let mut seen = 0;
    for key in fresh.meshes.keys().filter(inner) {
        let sizes = |s: &Shown| {
            let m = &s.meshes[key];
            [&m.opaque, &m.translucent].map(|p| p.vertices.len())
        };
        assert_eq!(sizes(&walked), sizes(&fresh), "区块 {key:?}");
        seen += 1;
    }
    assert!(seen > 0);
}
