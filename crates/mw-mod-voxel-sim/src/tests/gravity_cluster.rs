//! 列级悬空判定、大沙漠不退化、有界悬空子簇切分与多方向环境重力测试。

use super::*;
use crate::{
    decode_v1, encode_v1, FallMode, PhysicsState, DEFAULT_GRAVITY, FALL_STEP_MS, MAX_CLUSTER_CELLS,
    MAX_CLUSTER_SPAN, MAX_CLUSTER_VOLUME,
};
use mw_world::{coord, Chunk, ChunkPos};
use std::collections::{BTreeSet, VecDeque};

fn wide_host(
    cx: std::ops::RangeInclusive<i32>,
    cz: std::ops::RangeInclusive<i32>,
    max_cy: i32,
) -> Host {
    let mut host = Host::new();
    for x in cx {
        for z in cz.clone() {
            host.world
                .insert_chunk(ChunkPos::new(coord(x), -1, coord(z)), Chunk::filled(STONE));
            for y in 0..=max_cy {
                host.world.insert_chunk(
                    ChunkPos::new(coord(x), coord(y), coord(z)),
                    Chunk::default(),
                );
            }
        }
    }
    host
}

/// 校验每个子簇都 6 邻接连通且满足格数、单轴跨度与包围盒体积硬上限。
fn assert_valid_cluster(cluster: &[(Pos, BlockId)]) {
    assert!(!cluster.is_empty());
    assert!(cluster.len() <= MAX_CLUSTER_CELLS);
    let mut lo = cluster[0].0;
    let mut hi = cluster[0].0;
    let mut set = BTreeSet::new();
    for &(p, _) in cluster {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
        assert!(set.insert(p), "簇内坐标不应重复: {p:?}");
    }
    let mut vol: i64 = 1;
    for i in 0..3 {
        let span = i64::from(hi[i]) - i64::from(lo[i]) + 1;
        assert!(span <= MAX_CLUSTER_SPAN, "轴 {i} 跨度超限: {span}");
        vol *= span;
    }
    assert!(vol <= MAX_CLUSTER_VOLUME, "包围盒体积超限: {vol}");

    // 6 邻接连通性校验（与 mw_vehicle::Grid::is_whole 一致）。
    let start = cluster[0].0;
    let mut visited = BTreeSet::from([start]);
    let mut q = VecDeque::from([start]);
    while let Some(p) = q.pop_front() {
        for d in [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ] {
            let n = [p[0] + coord(d[0]), p[1] + coord(d[1]), p[2] + coord(d[2])];
            if set.contains(&n) && visited.insert(n) {
                q.push_back(n);
            }
        }
    }
    assert_eq!(visited.len(), set.len(), "子簇必须保持 6 邻接连通");
}

#[test]
fn large_desert_over_5000_cells_digs_column_via_loose_without_grid_fallback() {
    // 72×72 = 5184 > 4096 格连片沙漠铺在石头上（y = 0 为石头，y = 1 为沙漠）。
    let mut host = wide_host(0..=4, 0..=4, 0);
    for x in 0..72 {
        for z in 0..72 {
            host.put([coord(x), 0, coord(z)], STONE);
            host.put([coord(x), 1, coord(z)], host.sand);
        }
    }
    // 在 (20, 1..=4, 20) 叠成 4 格沙柱，挖掉 (20, 0, 20) 的石头支撑。
    for y in 2..=4 {
        host.put([20, coord(y), 20], host.sand);
    }
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);

    host.put([20, 0, 20], air());
    state.notify_changed(&host, [20, 0, 20]);

    let p = state.advance(&host, FALL_STEP_MS);
    assert!(
        p.sets.is_empty(),
        "沙漠挖空不得退回逐格写格子: {:?}",
        p.sets
    );
    assert!(p.broke.is_empty());
    assert_eq!(p.loose.len(), 1);
    let expected: Vec<(Pos, BlockId)> = (1..=4).map(|y| ([20, coord(y), 20], host.sand)).collect();
    assert_eq!(p.loose[0], expected);
    assert_valid_cluster(&p.loose[0]);
}

#[test]
fn oversized_floating_slab_splits_into_bounded_loose_subclusters() {
    // 72×72 = 5184 > MAX_CLUSTER_CELLS(4096) 的整片悬空沙板（位于 y = 5，下方全空气）。
    let mut host = wide_host(0..=4, 0..=4, 0);
    let mut expected = BTreeSet::new();
    for x in 0..72 {
        for z in 0..72 {
            let p = [coord(x), 5, coord(z)];
            host.put(p, host.sand);
            expected.insert(p);
        }
    }
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    state.notify_changed(&host, [0, 5, 0]);

    let mut seen = BTreeSet::new();
    let mut clusters = 0usize;
    for step in 1..=6u64 {
        let p = state.advance(&host, step * FALL_STEP_MS);
        assert!(p.sets.is_empty(), "超限悬空沙板不得退回逐格下落");
        for c in &p.loose {
            assert_valid_cluster(c);
            clusters += 1;
            for &(pos, b) in c {
                assert_eq!(b, host.sand);
                assert!(seen.insert(pos), "重复移交 {pos:?}");
            }
        }
        if seen.len() == expected.len() {
            break;
        }
    }
    assert!(
        clusters >= 2,
        "5184 格悬空沙板应切分为至少 2 个子簇，实得 {clusters}"
    );
    assert_eq!(seen, expected, "所有悬空格都应经有界子簇移交，无遗漏");
}

#[test]
fn long_floating_strip_splits_at_span_limit_192() {
    // 220 格长（> MAX_CLUSTER_SPAN = 192）的悬空沙条，应切分为 2 个满足跨度 <= 192 的子簇。
    let mut host = wide_host(0..=14, 0..=0, 0);
    let mut expected = BTreeSet::new();
    for x in 0..220 {
        let p = [coord(x), 5, 0];
        host.put(p, host.sand);
        expected.insert(p);
    }
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    state.notify_changed(&host, [0, 5, 0]);

    let p = state.advance(&host, FALL_STEP_MS);
    assert!(p.sets.is_empty(), "超长沙条不得退回逐格下落");
    assert_eq!(p.loose.len(), 2, "220 格长条应切成 2 段");
    let mut seen = BTreeSet::new();
    for c in &p.loose {
        assert_valid_cluster(c);
        for &(pos, _) in c {
            assert!(seen.insert(pos));
        }
    }
    assert_eq!(seen, expected);
}

#[test]
fn sparse_3d_axes_exceeding_volume_limit_splits_cleanly() {
    // 三条正交臂各 130 格（总格数 388 <= 4096，单轴 130 <= 192，但包围盒体积 130^3 > 1<<21）。
    let mut host = wide_host(0..=9, 0..=9, 9);
    let mut expected = BTreeSet::new();
    for d in 0..130 {
        for p in [[coord(d), 5, 0], [0, coord(5 + d), 0], [0, 5, coord(d)]] {
            host.put(p, host.sand);
            expected.insert(p);
        }
    }
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    state.notify_changed(&host, [0, 5, 0]);

    let p = state.advance(&host, FALL_STEP_MS);
    assert!(p.sets.is_empty());
    assert!(
        p.loose.len() >= 2,
        "包围盒超 1<<21 必须切分，实得 {}",
        p.loose.len()
    );
    let mut seen = BTreeSet::new();
    for c in &p.loose {
        assert_valid_cluster(c);
        for &(pos, _) in c {
            assert!(seen.insert(pos));
        }
    }
    assert_eq!(seen, expected);
}

#[test]
fn zero_gravity_pauses_falling_and_resumes_when_gravity_returns() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    assert_eq!(state.gravity(), DEFAULT_GRAVITY);
    state.set_fall_mode(FallMode::Bodies);
    state.set_gravity([0.0, -0.02, 0.0]);
    host.put([2, 6, 2], host.sand);
    state.notify_changed(&host, [2, 6, 2]);

    let p0 = state.advance(&host, 3 * FALL_STEP_MS);
    assert!(p0.loose.is_empty());
    assert!(p0.sets.is_empty());
    assert!(p0.wakes.is_empty(), "零重力下不应因待查重力格空转唤醒");
    assert_eq!(state.pending_gravity(), 1, "队列保留待重力恢复后结算");

    // 恢复重力后立即移交；且重力设定不改变 v1 存档字节。
    let p1 = state.advance_with_gravity(&host, 4 * FALL_STEP_MS, None, DEFAULT_GRAVITY);
    assert_eq!(p1.loose, vec![vec![([2, 6, 2], host.sand)]]);
    let bytes = encode_v1(&state);
    let restored = decode_v1(&bytes).unwrap();
    assert_eq!(restored.gravity(), DEFAULT_GRAVITY);
    assert_eq!(encode_v1(&restored), bytes);
}

#[test]
fn non_neg_y_gravity_axes_drive_column_support_handoff_and_grid_fall() {
    // 1. +X 主导重力（Bodies 模式）：(5, 3, 2) 有石头挡住，(4, 3, 2) 贴着被撑住；
    //    (4, 4, 2) 沿 +X 是空气，独立移交；挖掉 (5, 3, 2) 后 (4, 3, 2) 才移交。
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    state.set_gravity([12.0, -3.0, 0.0]);
    host.put([5, 3, 2], STONE);
    host.put([4, 3, 2], host.sand);
    host.put([4, 4, 2], host.sand);
    state.notify_changed(&host, [4, 3, 2]);
    state.notify_changed(&host, [4, 4, 2]);

    let p1 = state.advance(&host, FALL_STEP_MS);
    assert!(p1.sets.is_empty());
    assert_eq!(p1.loose, vec![vec![([4, 4, 2], host.sand)]]);

    host.put([5, 3, 2], air());
    state.notify_changed(&host, [5, 3, 2]);
    let p2 = state.advance(&host, 2 * FALL_STEP_MS);
    assert_eq!(p2.loose, vec![vec![([4, 3, 2], host.sand)]]);

    // 2. +X 主导重力（Grid 模式）：整行 2 格沿 +X 同步移动一格，撞花碎裂。
    let mut gh = Host::new();
    let mut gs = PhysicsState::new();
    gs.set_gravity([10.0, 0.0, 0.0]);
    gh.put([1, 4, 2], gh.sand);
    gh.put([2, 4, 2], gh.sand);
    gh.put([4, 3, 2], STONE);
    gh.put([4, 4, 2], gh.flower);
    gs.notify_changed(&gh, [1, 4, 2]);
    gs.notify_changed(&gh, [2, 4, 2]);

    let g1 = gs.advance(&gh, FALL_STEP_MS);
    gh.apply(&g1);
    assert_eq!(gh.get([1, 4, 2]), air());
    assert_eq!(gh.get([2, 4, 2]), gh.sand);
    assert_eq!(gh.get([3, 4, 2]), gh.sand);

    let g2 = gs.advance(&gh, 2 * FALL_STEP_MS);
    gh.apply(&g2);
    assert_eq!(g2.broke, vec![([3, 4, 2], gh.sand)]);
    assert_eq!(gh.get([2, 4, 2]), air());
    assert_eq!(gh.get([3, 4, 2]), gh.sand);
    let g3 = gs.advance(&gh, 3 * FALL_STEP_MS);
    gh.apply(&g3);
    assert_eq!(g3.broke, vec![([3, 4, 2], gh.sand)]);
    assert_eq!(gh.get([3, 4, 2]), air());
    assert_eq!(gh.get([4, 4, 2]), gh.flower);

    for (g, expect_pos) in [([0.0, 15.0, 0.0], [2, 3, 2]), ([0.0, 0.0, -9.8], [2, 3, 2])] {
        let mut h = Host::new();
        let mut s = PhysicsState::new();
        s.set_fall_mode(FallMode::Bodies);
        s.set_gravity(g);
        h.put(expect_pos, h.sand);
        s.notify_changed(&h, expect_pos);
        let p = s.advance(&h, FALL_STEP_MS);
        assert_eq!(p.loose, vec![vec![(expect_pos, h.sand)]]);
    }
}
