//! 从 `cave_karst` 拆出：`a2_has_monotonic_terraces_and_zero_leak_water`、`pipeline_order_independence_and_digest_match`。

use super::*;

#[test]
fn a2_has_monotonic_terraces_and_zero_leak_water() {
    let gen = make_gen(99);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let pass = KarstPass::new();
    let nodes = find_nodes(ctx.seed, CaveKind::A2Travertine, 12);
    assert!(nodes.len() >= 8);

    let custom_trav = pal.decor.sandstone;
    let blocks = CaveBlocksV2 {
        travertine: Some(custom_trav),
        ..CaveBlocksV2::default()
    };

    for node in &nodes {
        let surf = ctx.height.surface(ctx.seed, node.x, node.z);
        let a = a2_spec_from_node(ctx.seed, node, surf);
        let pad = a.length + a.half_width + 2;
        let (voxels, flags) = run_box(
            &ctx,
            &pass,
            &blocks,
            (a.x0 - pad, a.y_top - a.length / a.step_len - 2, a.z0 - pad),
            (a.x0 + pad, a.y_top + a.arch_height + 2, a.z0 + pad),
        );
        let mut water_levels = BTreeSet::new();
        for (&(x, y, z), &id) in &voxels {
            let s = ctx.height.surface(ctx.seed, x, z);
            if y > s - 4 {
                assert_eq!(id, pal.stone, "A2 broke roof cap at ({x},{y},{z})");
            }
            if id == pal.water {
                water_levels.insert(y);
                assert!((flags[&(x, y, z)] & CaveMask::FLAG_FLOODED) != 0);
                // 池底强制实心岩封底且置 FLAG_LINED
                assert_eq!(
                    voxels.get(&(x, y - 1, z)),
                    Some(&custom_trav),
                    "water floor not sealed at ({x},{y},{z})"
                );
                assert!((flags[&(x, y - 1, z)] & CaveMask::FLAG_LINED) != 0);
                // 四个水平邻边严禁出现空气（零泄漏）
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nb = voxels.get(&(x + dx, y, z + dz)).copied();
                    assert_ne!(
                        nb,
                        Some(pal.air),
                        "water leaks into air from ({x},{y},{z}) toward ({dx},{dz})"
                    );
                }
            }
        }
        assert!(
            water_levels.len() >= 3,
            "expected >= 3 terraced water levels, got {water_levels:?} for {a:?}"
        );
    }
}

#[test]
fn pipeline_order_independence_and_digest_match() {
    let gen = make_gen(2026);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let pipe = CavePipelineSlots::standard(CaveBlocksV2::default(), Arc::new(NoPortals))
        .with_slot(CavePassSlot::Hall4b, Box::new(KarstPass::new()))
        .build();
    let mut coords = Vec::new();
    for cy in 1..4 {
        for cz in -1..2 {
            for cx in -1..2 {
                coords.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    let run_one = |pos: ChunkPos| {
        let mut slab = Slab::new(pos, pal.stone);
        let _ = pipe.run_passes(&ctx, &mut slab);
        digest(&slab.chunk)
    };
    let forward: BTreeMap<_, _> = coords.iter().map(|&p| (p, run_one(p))).collect();
    let backward: BTreeMap<_, _> = coords.iter().rev().map(|&p| (p, run_one(p))).collect();
    assert_eq!(forward, backward);
}
