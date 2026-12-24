//! 从 `lod_tests` 拆出：`coarse_water_surface_matches_the_fine_surface`、`crowns_get_a_pillar_instead_of_floating`、`thin_trunks_still_hold_up_their_crowns`。

use super::*;

#[test]
fn coarse_water_surface_matches_the_fine_surface() {
    let r = registry();
    // 水填到 y=14（含），真实水面在 15.0。粗格的上沿在 16，顶面要落回 15。
    let w = world(|w| {
        for z in 0..16 {
            for x in 0..16 {
                for y in 0..=14 {
                    w.set_block(BlockPos::new(x, y, z), WATER);
                }
            }
        }
    });
    let c = ChunkPos::new(0, 0, 0);
    let top = |m: mw_world::ChunkMesh| {
        m.translucent
            .vertices
            .iter()
            .filter(|v| v.flags & FLAG_LIQUID_SURFACE != 0)
            .map(|v| v.pos[1])
            .fold(0.0f32, f32::max)
    };
    let fine = top(FaceCullMesher.mesh(&w, &r, c));
    assert_eq!(fine, 15.0);
    for step in [2, 4, 8] {
        assert_eq!(
            top(LodMesher::new(step).mesh(&w, &r, c)),
            fine,
            "步长 {step}"
        );
    }
}

#[test]
fn crowns_get_a_pillar_instead_of_floating() {
    let r = registry();
    let lowest = |block: BlockId| {
        // 4×4×4 的一团方块悬在 y=8..11，下面全是空气。
        let w = world(|w| {
            for z in 0..4 {
                for x in 0..4 {
                    for y in 8..12 {
                        w.set_block(BlockPos::new(x, y, z), block);
                    }
                }
            }
        });
        let m = LodMesher::new(4).mesh(&w, &r, ChunkPos::new(0, 0, 0));
        m.opaque
            .vertices
            .iter()
            .chain(m.translucent.vertices.iter())
            .map(|v| v.pos[1])
            .fold(f32::MAX, f32::min)
    };
    assert_eq!(lowest(BlockId(3)), 0.0, "树冠下补柱到 y=0");
    assert_eq!(lowest(STONE), 8.0, "实心块悬空不补");
}

#[test]
fn thin_trunks_still_hold_up_their_crowns() {
    // 和世界生成里的树叶一样：镂空、不摆动。
    let mut r = registry();
    let leaves = r
        .register(BlockDef {
            opaque: false,
            ..BlockDef::solid("base:cutout", 4)
        })
        .unwrap();
    let tree = |crown: bool| {
        world(move |w| {
            slab(w);
            for y in 8..14 {
                w.set_block(BlockPos::new(5, y, 5), STONE);
            }
            for (x, z) in (3..8).flat_map(|x| (3..8).map(move |z| (x, z))) {
                for y in 14..17 {
                    if crown {
                        w.set_block(BlockPos::new(x, y, z), leaves);
                    }
                }
            }
        })
    };
    for step in [2, 4] {
        let sides_at_waist = |w: &World| {
            let m = LodMesher::new(step).mesh(w, &r, ChunkPos::new(0, 0, 0));
            let low = |v: &&mw_world::Vertex| v.face != 2 && v.face != 3 && v.pos[1] == 8.0;
            m.opaque
                .vertices
                .iter()
                .filter(low)
                .any(|v| v.pos[0] < 16.0 && v.pos[0] > 0.0)
        };
        assert!(sides_at_waist(&tree(true)), "步长 {step}：树干接着树冠");
        assert!(!sides_at_waist(&tree(false)), "步长 {step}：孤立细柱不放大");
    }
}
