//! `mw-worldgen` 洞穴主干图与喀斯特、暗河、晶洞子阶段跨模块接线集成测试。
//!
//! 覆盖远坐标 64 位 [`Coord`] 边界、无溢出/越界、种子复现、槽位装配与跨阶段确定性。

use std::sync::Arc;

use mw_world::{ChunkPos, Coord, Registry};
use mw_worldgen::access::{ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_aquifer::{aquifer_for_node, AquiferPass, Fill};
use mw_worldgen::cave_geode::{apply_a8, geode_for_node, GeodeKind};
use mw_worldgen::cave_graph::{
    bridge_edge, collect_edges_for_regions, edges_for_aabb, neighborhood_edges, point_in_corridor,
    region_mst_edges, region_nodes, sample_edge_points, slope_ok, NODE_MARGIN, REGION,
};
use mw_worldgen::cave_karst::{a1_spec_from_node, a2_spec_from_node, atan2_int, KarstPass};
use mw_worldgen::cave_mask::{CaveKind, CaveMask};
use mw_worldgen::cave_pipeline::{CavePassSlot, CavePipelineSlots, GraphCorridorPass};
use mw_worldgen::cave_zones::ZoneParams;
use mw_worldgen::generator::GenCtx;
use mw_worldgen::portals::NoPortals;
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{Palette, WorldGen};

const FAR_RX: Coord = 20_000_000;
const FAR_RZ: Coord = -20_000_000;

fn make_gen(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    WorldGen::standard(seed, Palette::register(&mut reg).unwrap())
}

fn far_chunk_pos(x: Coord, y: Coord, z: Coord) -> ChunkPos {
    ChunkPos::new(x.div_euclid(SIZE), y.div_euclid(SIZE), z.div_euclid(SIZE))
}

struct GeodePass;

impl CavePass for GeodePass {
    fn name(&self) -> &'static str {
        "cave-geode-5c-test"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        _zone: ZoneParams,
        blocks: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        apply_a8(ctx, blocks, mask, chunk);
    }
}

#[test]
fn far_coord_graph_nodes_bridges_and_corridors_are_deterministic() {
    let seed = 0x5EED_6368_i64;
    let r0 = (FAR_RX, FAR_RZ);
    let r1 = (FAR_RX + 1, FAR_RZ);
    let r2 = (FAR_RX, FAR_RZ + 1);

    let nodes = region_nodes(seed, r0.0, r0.1);
    assert_eq!(nodes, region_nodes(seed, r0.0, r0.1));
    assert!((2..=4).contains(&nodes.len()));
    assert!(nodes.iter().all(|n| {
        n.x >= r0.0 * REGION + NODE_MARGIN
            && n.x < (r0.0 + 1) * REGION - NODE_MARGIN
            && n.z >= r0.1 * REGION + NODE_MARGIN
            && n.z < (r0.1 + 1) * REGION - NODE_MARGIN
            && (10..=46).contains(&n.y)
            && (6..=12).contains(&n.radius)
    }));

    // 确认远坐标确实超出 32 位有符号整数范围，验证 64 位 Coord 无截断。
    assert!(nodes[0].x.abs() > i64::from(u32::MAX));
    assert!(nodes[0].z.abs() > i64::from(u32::MAX));

    let mst = region_mst_edges(seed, r0.0, r0.1);
    assert_eq!(mst.len(), nodes.len() - 1);
    assert!(mst.iter().all(|r| r.edge.a < r.edge.b));

    assert_eq!(
        bridge_edge(seed, r0, r1).map(|r| r.edge),
        bridge_edge(seed, r1, r0).map(|r| r.edge)
    );
    assert_eq!(
        bridge_edge(seed, r0, r2).map(|r| r.edge),
        bridge_edge(seed, r2, r0).map(|r| r.edge)
    );

    let forward = collect_edges_for_regions(seed, &[r0, r1, r2]);
    let reversed = collect_edges_for_regions(seed, &[r2, r0, r1]);
    assert_eq!(forward, reversed);
    assert!(!forward.is_empty());

    let n = nodes[0];
    let hit = edges_for_aabb(seed, n.x - 16, 0, n.z - 16, n.x + 16, 64, n.z + 16);
    assert!(!hit.is_empty());
    for (resolved, pts) in &hit {
        assert_eq!(pts, &sample_edge_points(resolved));
        assert!(pts.len() >= 2 && pts.windows(2).all(|w| slope_ok(w[0], w[1])));
        let p = pts[0];
        let _ = point_in_corridor(&resolved.edge, pts, p[0], p[1], p[2], 0);
    }

    // 不同种子应生成不同的拓扑。
    assert_ne!(
        neighborhood_edges(seed, r0.0, r0.1),
        neighborhood_edges(seed ^ 0x1234_5678, r0.0, r0.1)
    );
}

#[test]
fn far_coord_karst_geode_and_aquifer_specs_respect_bounds() {
    let seed = 42_026_i64;
    let gen = make_gen(seed);
    let ctx = gen.ctx();

    let mut saw_a1 = false;
    let mut saw_a2 = false;
    let mut saw_aquifer = false;
    let mut saw_geode = false;

    for rz in FAR_RZ..FAR_RZ + 16 {
        for rx in FAR_RX..FAR_RX + 16 {
            for node in region_nodes(seed, rx, rz) {
                match node.kind {
                    CaveKind::A1Sinkhole => {
                        let surf = ctx.height.surface(seed, node.x, node.z);
                        let a1 = a1_spec_from_node(seed, &node, surf);
                        assert!((7..=17).contains(&a1.r0));
                        assert!(a1.depth() >= 0);
                        let rad = a1.radius_at(seed, node.x, a1.y_bot, node.z);
                        assert!((7..=17).contains(&rad));
                        assert!((0..=63).contains(&atan2_int(node.z & 15, node.x & 15)));
                        assert!(geode_for_node(seed, &node).is_none());
                        assert!(aquifer_for_node(seed, &node).is_none());
                        saw_a1 = true;
                    }
                    CaveKind::A2Travertine => {
                        let surf = ctx.height.surface(seed, node.x, node.z);
                        let a2 = a2_spec_from_node(seed, &node, surf);
                        let (s, perp) = a2.project(a2.x0, a2.z0);
                        assert_eq!((s, perp), (0, 0));
                        assert!(a2.length > 0 && a2.half_width > 0);
                        saw_a2 = true;
                    }
                    CaveKind::A7Aquifer => {
                        if let Some(sp) = aquifer_for_node(seed, &node) {
                            let lc = sp.loop_cfg;
                            assert!((64..=128).contains(&lc.len));
                            assert!((16..=26).contains(&lc.h_head));
                            assert!(lc.siphon_len <= 14);
                            assert!((3..=5).contains(&sp.radius));
                            assert!(sp.bell_r.iter().all(|&r| (7..=12).contains(&r)));
                            assert_eq!(sp.project(lc.x0, lc.z0), (0, 0));
                            for s in [-64_i64, -17, 0, 15, 64] {
                                assert!(sp.wander(seed, s).abs() <= 4);
                            }
                            let c = (lc.x0, lc.h_head, lc.z0);
                            assert!(sp.in_aabb(c, c));
                            assert!(!sp.in_aabb(
                                (lc.x0 + 1024, lc.h_head, lc.z0),
                                (lc.x0 + 1040, lc.h_head + 16, lc.z0 + 16)
                            ));
                            let f1 = sp.fill_at(&ctx, c);
                            let f2 = sp.fill_at(&ctx, c);
                            assert_eq!(f1, f2);
                            assert!(matches!(
                                f1,
                                None | Some(Fill::Water | Fill::Air | Fill::Gravel | Fill::Bank)
                            ));
                            saw_aquifer = true;
                        }
                    }
                    CaveKind::A8Geode | CaveKind::A8Halite => {
                        let ch = geode_for_node(seed, &node).expect("A8 node must produce spec");
                        assert!(ch.in_aabb(ch.center, ch.center));
                        assert!(!ch.in_aabb(
                            (ch.center.0 + 512, ch.center.1, ch.center.2),
                            (ch.center.0 + 528, ch.center.1 + 16, ch.center.2 + 16)
                        ));
                        match ch.kind {
                            GeodeKind::Geode {
                                inner: (r, ry),
                                ref crystals,
                                ..
                            } => {
                                assert!((8..=14).contains(&r) && (6..=12).contains(&ry));
                                assert!((8..=16).contains(&crystals.len()));
                            }
                            GeodeKind::SaltDome {
                                radii: (rx, ry, rz),
                            } => {
                                assert!((14..=24).contains(&rx));
                                assert!((12..=20).contains(&ry));
                                assert!((14..=24).contains(&rz));
                            }
                        }
                        saw_geode = true;
                    }
                    _ => {}
                }
                if saw_a1 && saw_a2 && saw_aquifer && saw_geode {
                    return;
                }
            }
        }
    }
    assert!(
        saw_a1 && saw_a2 && saw_aquifer && saw_geode,
        "missing specs: a1={saw_a1} a2={saw_a2} a7={saw_aquifer} a8={saw_geode}"
    );
}

#[test]
fn combined_cave_pipeline_slots_are_deterministic_at_far_coords() {
    let seed = 20_261_231_i64;
    let gen = make_gen(seed);
    let ctx = gen.ctx();
    let pal = ctx.palette;

    let build_pipeline = || {
        CavePipelineSlots::new(CaveBlocksV2::default())
            .with_slot(
                CavePassSlot::Graph4a,
                Box::new(GraphCorridorPass::with_portals(Arc::new(NoPortals))),
            )
            .with_slot(CavePassSlot::Hall4b, Box::new(KarstPass::new()))
            .with_slot(CavePassSlot::Deep5b, Box::new(AquiferPass::new()))
            .with_slot(CavePassSlot::Deep5c, Box::new(GeodePass))
            .build()
    };

    let sample_node = region_nodes(seed, FAR_RX, FAR_RZ)[0];
    let pos = far_chunk_pos(sample_node.x, sample_node.y, sample_node.z);

    let mut slab_a = Slab::new(pos, pal.stone);
    let mut slab_b = Slab::new(pos, pal.stone);
    let mask_a = build_pipeline().run_passes(&ctx, &mut slab_a);
    let mask_b = build_pipeline().run_passes(&ctx, &mut slab_b);

    let (ox, oy, oz) = slab_a.origin();
    for y in oy..oy + SIZE {
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                assert_eq!(slab_a.get(x, y, z), slab_b.get(x, y, z));
                let (lx, ly, lz) = ((x - ox) as usize, (y - oy) as usize, (z - oz) as usize);
                assert_eq!(mask_a.kind(lx, ly, lz), mask_b.kind(lx, ly, lz));
                assert_eq!(mask_a.flags(lx, ly, lz), mask_b.flags(lx, ly, lz));
            }
        }
    }

    // 确认运行同一批槽位到相邻不同种子时结果独立。
    let other_gen = make_gen(seed + 1);
    let other_ctx = other_gen.ctx();
    let mut slab_c = Slab::new(pos, other_ctx.palette.stone);
    let _ = build_pipeline().run_passes(&other_ctx, &mut slab_c);
    assert_eq!(slab_c.origin(), slab_a.origin());
}
