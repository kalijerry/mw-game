use super::*;
use mw_motion::Quat;
use std::collections::BTreeSet;

fn pose_at(at: [f64; 3], turn: Quat) -> Pose {
    Pose {
        at,
        turn,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    }
}

#[test]
fn box_intersection_handles_range_boundaries_rotation_and_forced_chunks() {
    let range = SimRange::new(vec![ChunkPos::new(0, 0, 0)], 1, BTreeSet::new());
    let near = pose_at([0.0, 100.0, 0.0], Quat::IDENTITY);
    assert!(box_intersects_sim_range(near, [0, 0, 0], [3, 2, 3], &range));
    let far = pose_at([200.0, 0.0, 0.0], Quat::IDENTITY);
    assert!(!box_intersects_sim_range(far, [0, 0, 0], [3, 2, 3], &range));

    // 贴在区块 [0, 16) 上界时不误触区块 1。
    let forced_c1 = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(1, 0, 0)]));
    let exact = pose_at([0.0; 3], Quat::IDENTITY);
    assert!(!box_intersects_sim_range(
        exact,
        [0, 0, 0],
        [15, 15, 15],
        &forced_c1
    ));
    let forced_c0 = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(0, 0, 0)]));
    assert!(box_intersects_sim_range(
        exact,
        [0, 0, 0],
        [15, 15, 15],
        &forced_c0
    ));
    let forced_y1 = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(0, 1, 0)]));
    assert!(!box_intersects_sim_range(
        exact,
        [0, 0, 0],
        [15, 15, 15],
        &forced_y1
    ));

    // 旋转后的载具外接盒扩大到相邻区块。
    let turned = pose_at([16.0, 0.0, 16.0], Quat::about([0.0, 1.0, 0.0], 0.785));
    assert!(box_intersects_sim_range(
        turned,
        [-4, 0, -4],
        [4, 2, 4],
        &forced_c0
    ));
}

#[test]
fn ring_intersection_rejects_far_rings_and_hollow_forced_centers() {
    let shape = RingShape::for_dimensions(480, 80).unwrap();
    let vertical = pose_at([0.0, 0.0, 0.0], Quat::IDENTITY);
    let far_player = SimRange::new(vec![ChunkPos::new(50, 0, 0)], 2, BTreeSet::new());
    assert!(!ring_intersects_sim_range(vertical, shape, &far_player));
    assert!(!ring_intersects_sim_range(
        vertical,
        shape,
        &SimRange::empty()
    ));

    let side_far = SimRange::new(vec![ChunkPos::new(0, 0, 10)], 2, BTreeSet::new());
    assert!(!ring_intersects_sim_range(vertical, shape, &side_far));

    // 强制加载环心空洞不得激活整座环，强制加载环甲板区块应激活。
    let hollow = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(0, 0, 0)]));
    assert!(!ring_intersects_sim_range(vertical, shape, &hollow));
    let deck_y = (-(shape.radius() - shape.rim()) / 16.0).floor() as Coord;
    let on_deck = SimRange::new(vec![], 0, BTreeSet::from([ChunkPos::new(0, deck_y, 0)]));
    assert!(ring_intersects_sim_range(vertical, shape, &on_deck));

    // 水平摆放的大环：玩家在环心正下方且模拟半径够不到环壁时应冻结。
    let horizontal = pose_at(
        [0.0, 100.0, 0.0],
        Quat::about([1.0, 0.0, 0.0], std::f64::consts::FRAC_PI_2),
    );
    let center_small = SimRange::new(vec![ChunkPos::new(0, 0, 0)], 1, BTreeSet::new());
    assert!(!ring_intersects_sim_range(horizontal, shape, &center_small));
    let on_rim = SimRange::new(vec![ChunkPos::new(5, 0, 0)], 1, BTreeSet::new());
    assert!(ring_intersects_sim_range(horizontal, shape, &on_rim));
}
