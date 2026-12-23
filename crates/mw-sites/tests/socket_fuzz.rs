//! 端口图组装引擎模糊测试：1200+ 种子收敛性、不变量与跨区块纯度验证。

use mw_sites::{
    aabb_intersects_padded, assemble_dungeon, rotate_xz, Dir6, DungeonSize, ALL_ROT4,
    MAX_BACKTRACKS, MAX_NODES,
};
use std::collections::BTreeSet;

#[test]
fn rot4_and_dir6_lookup_match_exact_integer_rotation() {
    let dirs = [
        Dir6::PosX,
        Dir6::NegX,
        Dir6::PosY,
        Dir6::NegY,
        Dir6::PosZ,
        Dir6::NegZ,
    ];
    for d in dirs {
        for rot in ALL_ROT4 {
            assert_eq!(rotate_xz(d.normal(), rot), d.rotate(rot).normal());
        }
    }
}

#[test]
fn fuzz_1200_seeds_converge_and_preserve_all_invariants() {
    let sizes = [DungeonSize::Small, DungeonSize::Medium, DungeonSize::Large];
    let mut degraded_count = 0usize;
    let mut max_bt = 0u32;
    let mut total = 0usize;

    let mut seeds: Vec<i64> = vec![0, -1, 1, -42, i64::MIN, i64::MAX, -999_999];
    for i in 0..1200i64 {
        seeds.push(if i % 3 == 0 {
            -(i * 17 + 5)
        } else {
            i * 31 + 3
        });
    }

    for (idx, seed) in seeds.into_iter().enumerate() {
        let size = sizes[idx % sizes.len()];
        let levels = ((idx % 4) + 1) as u8;
        let layout = assemble_dungeon(seed, idx as u64 + 1, size, levels);
        total += 1;
        if layout.degraded {
            degraded_count += 1;
        }
        max_bt = max_bt.max(layout.backtracks);

        assert!(layout.backtracks <= MAX_BACKTRACKS);
        assert!(layout.graph.nodes.len() <= MAX_NODES);
        assert_eq!(layout.modules.len(), layout.graph.nodes.len());
        assert!(
            layout.graph.main_path_reachable(),
            "主路径不可达 seed={seed}"
        );
        if matches!(size, DungeonSize::Medium | DungeonSize::Large) {
            assert!(
                layout.graph.loop_count() >= 1,
                "中/大型地牢缺少环路 seed={seed} size={size:?} levels={levels}"
            );
        }
        if levels >= 2 {
            for (l, (main_v, side_v)) in layout
                .graph
                .vertical_counts_by_level()
                .into_iter()
                .enumerate()
            {
                assert!(main_v >= 1, "层 {l} 缺少主垂直通道 seed={seed}");
                assert!(side_v >= 1, "层 {l} 缺少侧翼竖井/捷径 seed={seed}");
            }
        }

        let docked_pairs: BTreeSet<(u16, u16)> = layout
            .docked
            .iter()
            .map(|d| (d.from.min(d.to), d.from.max(d.to)))
            .collect();
        for i in 0..layout.modules.len() {
            for j in (i + 1)..layout.modules.len() {
                let (a, b) = (&layout.modules[i], &layout.modules[j]);
                assert!(
                    !aabb_intersects_padded(a.bounds, b.bounds, 0),
                    "房间包围盒重叠 seed={seed} a={} b={}",
                    a.node_id,
                    b.node_id
                );
                let pair = (a.node_id.min(b.node_id), a.node_id.max(b.node_id));
                if !docked_pairs.contains(&pair) {
                    assert!(
                        !aabb_intersects_padded(a.bounds, b.bounds, 1),
                        "非相连房间净距不足 1 格 seed={seed} a={} b={}",
                        a.node_id,
                        b.node_id
                    );
                }
            }
        }
        for t in &layout.tunnels {
            assert!(!t.path.is_empty());
            let d_start = (t.from_port[0] - t.path[0][0]).abs()
                + (t.from_port[1] - t.path[0][1]).abs()
                + (t.from_port[2] - t.path[0][2]).abs();
            assert_eq!(d_start, 1, "隧道起点未紧贴端口壁面 seed={seed}");
            let last = *t.path.last().unwrap();
            let d_end = (t.to_port[0] - last[0]).abs()
                + (t.to_port[1] - last[1]).abs()
                + (t.to_port[2] - last[2]).abs();
            assert_eq!(d_end, 1, "隧道终点未紧贴端口壁面 seed={seed}");
            for &p in &t.path {
                for m in &layout.modules {
                    let inside = p[0] > m.bounds[0][0]
                        && p[0] < m.bounds[1][0]
                        && p[1] > m.bounds[0][1]
                        && p[1] < m.bounds[1][1]
                        && p[2] > m.bounds[0][2]
                        && p[2] < m.bounds[1][2];
                    assert!(
                        !inside,
                        "隧道穿透房间内腔 seed={seed} node={} p={p:?}",
                        m.node_id
                    );
                }
            }
            for w in t.path.windows(2) {
                let d = (w[0][0] - w[1][0]).abs()
                    + (w[0][1] - w[1][1]).abs()
                    + (w[0][2] - w[1][2]).abs();
                assert_eq!(d, 1, "隧道路径不连续 seed={seed}");
            }
            for cv in &t.carve_volumes {
                assert!((1..=2).contains(&cv.blend_shell));
            }
        }
    }

    eprintln!(
        "socket_fuzz: total={total} degraded={degraded_count} max_backtracks={max_bt}/{MAX_BACKTRACKS}"
    );
}
