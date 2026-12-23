//! S03 三维矿脉骨架引擎验收测试：确定性、异形度、零无尾断头、64 位大坐标与 v1 零回归。

use mw_world::{ChunkPos, Registry};
use mw_worldgen::access::digest;
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::generator::WorldGen;
use mw_worldgen::palette::Palette;
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::vein_capsule::{any_capsule_contains, capsule_ratio_q10, eval_capsule, Q10};
use mw_worldgen::vein_layout::veins_intersecting;
use mw_worldgen::vein_shapes::{build_vein, eval_vein};
use mw_worldgen::vein_types::{Vec3i, VeinAabb, VeinArchetype};
use mw_worldgen::WorkDispatch;

struct ThreadedDispatch;

impl WorkDispatch for ThreadedDispatch {
    fn for_each<T: Send>(&self, items: &mut [T], f: impl Fn(&mut T) + Sync) {
        std::thread::scope(|s| {
            let half = items.len() / 2;
            let (left, right) = items.split_at_mut(half);
            s.spawn(|| {
                for x in left {
                    f(x);
                }
            });
            for x in right {
                f(x);
            }
        });
    }
}

fn palette() -> Palette {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap()
}

#[test]
fn vein_generation_is_deterministic_across_orders_and_threads() {
    let gen = WorldGen::standard_v2_veins(2026, palette());
    let mut positions = Vec::new();
    for cy in 1..4 {
        for cz in -2..=2 {
            for cx in -2..=2 {
                positions.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    let fwd: Vec<_> = gen.chunks(&positions, 1).iter().map(digest).collect();
    let mut rev_pos = positions.clone();
    rev_pos.reverse();
    let mut rev: Vec<_> = gen.chunks(&rev_pos, 1).iter().map(digest).collect();
    rev.reverse();
    assert_eq!(fwd, rev);
    let par: Vec<_> = gen
        .chunks_with(&positions, &ThreadedDispatch)
        .iter()
        .map(digest)
        .collect();
    assert_eq!(fwd, par);
}

#[test]
fn wide_coordinates_never_overflow_or_panic() {
    let p = palette();
    let (h, c, prov) = (
        LayeredTerrain::default(),
        LatticeClimate::default(),
        LayeredProvinces::default(),
    );
    for (x, z) in [
        (1_000_000_000_i64, -1_000_000_000_i64),
        (-999_999_984, 888_888_864),
    ] {
        let bounds = VeinAabb::from_chunk_origin(x, 16, z, 16);
        let veins = veins_intersecting(77, bounds, &h, &c, &prov, &p);
        for v in &veins {
            assert!(v.aabb.intersects(&bounds));
            let _ = eval_vein(77, v, Vec3i::new(x + 8, 24, z + 8));
        }
    }
}

#[test]
fn core_archetypes_meet_aspect_ratio_and_branch_requirements() {
    let p = palette();
    for seed in [1_i64, 42, 99] {
        let anchor = Vec3i::new(0, 48, 0);
        // 层状：水平跨度 / 厚度 >= 6。
        let strat = build_vein(
            seed,
            1,
            VeinArchetype::Stratiform,
            anchor,
            p.ore[0],
            p.root[0],
        );
        let seg = &strat.capsules[0];
        let h_span = ((seg.b.x - seg.a.x).pow(2) + (seg.b.z - seg.a.z).pow(2)).isqrt();
        let thick = ((seg.r_a_q10 * 2) / strat.scale_q10[1]).max(1);
        assert!(
            h_span / thick >= 6,
            "stratiform span={h_span}, thick={thick}"
        );

        // 断层分支脉：主轴 / 最窄轴 >= 5 且分叉 >= 1。
        let fault = build_vein(
            seed,
            2,
            VeinArchetype::FaultLode,
            anchor,
            p.ore[4],
            p.root[1],
        );
        let fseg = &fault.capsules[0];
        let main_len = ((fseg.b.x - fseg.a.x).pow(2)
            + (fseg.b.y - fseg.a.y).pow(2)
            + (fseg.b.z - fseg.a.z).pow(2))
        .isqrt();
        let width = ((fseg.r_a_q10 * 2 + Q10 - 1) / Q10).max(1);
        let stringers: Vec<_> = fault.capsules.iter().filter(|s| s.is_stringer).collect();
        assert!(main_len / width >= 5, "fault len={main_len}, width={width}");
        assert!(!stringers.is_empty());

        // 岩浆筒：垂向 / 水平 >= 2.5。
        let pipe = build_vein(
            seed,
            3,
            VeinArchetype::MagmaticPipe,
            anchor,
            p.ore[5],
            p.root[4],
        );
        let pseg = &pipe.capsules[0];
        let v_span = (pseg.b.y - pseg.a.y).abs();
        let diam_x10 = (pseg.r_a_q10.max(pseg.r_b_q10) * 20) / Q10;
        assert!(
            v_span * 10 >= diam_x10 * 25 / 10,
            "pipe v_span={v_span}, diam_x10={diam_x10}"
        );

        // 斑岩穹顶 & 冲积砂矿：均应有合法矿根策略。
        let porph = build_vein(
            seed,
            4,
            VeinArchetype::PorphyryDome,
            anchor,
            p.ore[1],
            p.root[1],
        );
        assert!(porph.root.is_some());
        let placer = build_vein(
            seed,
            5,
            VeinArchetype::AlluvialPlacer,
            anchor,
            p.ore[3],
            p.root[3],
        );
        assert!(placer.root.is_none());
    }
}

#[test]
fn fault_stringers_have_zero_dangling_tips() {
    let p = palette();
    for seed in 0..100_i64 {
        let v = build_vein(
            seed,
            seed as u64,
            VeinArchetype::FaultLode,
            Vec3i::new(seed * 7, 44, -seed * 5),
            p.ore[4],
            p.root[1],
        );
        let main = &v.capsules[0..1];
        for (idx, s) in v.capsules.iter().enumerate().skip(1) {
            assert!(s.is_stringer);
            // 终点要么尖灭至 0，要么回连主脉或其他矿筋起点。
            let pinches_out = s.r_b_q10 == 0;
            let rejoins_main = any_capsule_contains(s.b, main, v.scale_q10);
            let chains_next = v.capsules.get(idx + 1).is_some_and(|n| n.a == s.b);
            assert!(
                pinches_out || rejoins_main || chains_next,
                "seed={seed} idx={idx} dangling stringer tip"
            );
            // 起点必须落在主脉或前一条矿筋终点。
            let starts_on_main = any_capsule_contains(s.a, main, v.scale_q10);
            let from_prev = v.capsules.get(idx - 1).is_some_and(|pr| pr.b == s.a);
            assert!(
                starts_on_main || from_prev,
                "seed={seed} idx={idx} detached start"
            );
            let mid = Vec3i::new(
                (s.a.x + s.b.x) / 2,
                (s.a.y + s.b.y) / 2,
                (s.a.z + s.b.z) / 2,
            );
            let _ = capsule_ratio_q10(eval_capsule(mid, s, v.scale_q10));
        }
    }
}

#[test]
fn vein_aabbs_never_clip_capsule_hits_across_core_archetypes() {
    let p = palette();
    for arch in VeinArchetype::CORE {
        for seed in 0..12_i64 {
            let v = build_vein(
                seed,
                seed as u64,
                arch,
                Vec3i::new(0, 48, 0),
                p.ore[0],
                p.root[0],
            );
            // 在包围盒各外表面外侧 1..=6 格检查，确保不存在被裁剪的真实命中体素。
            let (b, mut misses) = (v.aabb, 0usize);
            for d in 1..=6_i64 {
                for &(dx, dz) in &[(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let x = if dx > 0 {
                        b.max.x + d
                    } else if dx < 0 {
                        b.min.x - d
                    } else {
                        v.anchor.x
                    };
                    let z = if dz > 0 {
                        b.max.z + d
                    } else if dz < 0 {
                        b.min.z - d
                    } else {
                        v.anchor.z
                    };
                    for y in (b.min.y - 2..=b.max.y + 2).step_by(2) {
                        let pt = Vec3i::new(x, y, z);
                        let sample = if arch == VeinArchetype::Stratiform
                            && v.fault_shift_y != 0
                            && pt.x >= v.fault_plane_x
                        {
                            Vec3i::new(pt.x, pt.y.saturating_sub(v.fault_shift_y), pt.z)
                        } else {
                            pt
                        };
                        if any_capsule_contains(sample, &v.capsules, v.scale_q10) {
                            misses += 1;
                        }
                    }
                }
            }
            assert_eq!(
                misses, 0,
                "{arch:?} seed={seed} clipped {misses} outer voxels"
            );
        }
    }
}

#[test]
fn v1_standard_and_standard_v2_skeleton_remain_bit_identical() {
    let p = palette();
    let v1 = WorldGen::standard(42, p.clone());
    let v2_skel = WorldGen::standard_v2(42, p);
    for cz in -1..=1 {
        for cx in -1..=1 {
            let pos = ChunkPos::new(cx, 2, cz);
            assert_eq!(digest(&v1.chunk(pos)), digest(&v2_skel.chunk(pos)));
        }
    }
}
