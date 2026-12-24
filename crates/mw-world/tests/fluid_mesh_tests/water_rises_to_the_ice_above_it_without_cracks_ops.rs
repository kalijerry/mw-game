//! 从 `fluid_mesh_tests` 拆出：`water_rises_to_the_ice_above_it_without_cracks`、`water_flowing_under_glass_keeps_its_slope`、`water_at_the_edge_of_the_loaded_world_has_no_wall` 等。

use super::*;

#[test]
fn water_rises_to_the_ice_above_it_without_cracks() {
    let (mut r, src, _) = reg();
    let ice = BlockDef {
        translucent: true,
        opaque: false,
        ..BlockDef::solid("base:ice", 2)
    };
    let ice = r.register(ice).unwrap();
    let mut w = world();
    for x in 2..=8 {
        for z in 2..=8 {
            w.set_block(BlockPos::new(x, 3, z), src);
            if (4..=7).contains(&x) && (4..=7).contains(&z) {
                w.set_block(BlockPos::new(x, 4, z), ice);
            }
        }
    }
    for m in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher] {
        let at = surface_corners(m, &w, &r);
        assert_eq!(at.len(), 8 * 8, "每个角只有一种高度，没有裂缝");
        for (x, z, y, calm) in at {
            let inside = (5..=7).contains(&x) && (5..=7).contains(&z);
            assert_eq!((y == 4000, calm), (inside, inside), "({x}, {z}) 高 {y}");
        }
    }
}

#[test]
fn water_flowing_under_glass_keeps_its_slope() {
    let (mut r, src, flow) = reg();
    let glass = BlockDef {
        translucent: true,
        opaque: false,
        ..BlockDef::solid("base:glass", 2)
    };
    let glass = r.register(glass).unwrap();
    let mut w = world();
    for x in 2..=6 {
        let id = if x == 2 { src } else { flow };
        w.set_block(BlockPos::new(x, 3, 3), id);
    }
    let bare = surface_corners(&GreedyMesher, &w, &r);
    for x in 3..=6 {
        w.set_block(BlockPos::new(x, 4, 3), glass);
    }
    assert_eq!(surface_corners(&GreedyMesher, &w, &r), bare);
}

/// 加载范围的边上，水不朝没载入的那边画侧面：那边多半还是水。粗细网格都一样。
#[test]
fn water_at_the_edge_of_the_loaded_world_has_no_wall() {
    let (r, src, _) = reg();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for z in 0..16 {
        for x in 0..16 {
            w.set_block(BlockPos::new(x, 7, z), BlockId(1));
            w.set_block(BlockPos::new(x, 8, z), src);
            w.set_block(BlockPos::new(x, 9, z), src);
        }
    }
    let (lod2, lod4) = (LodMesher::new(2), LodMesher::new(4));
    for mesher in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher, &lod2] {
        let m = mesh(mesher, &w, &r);
        let sides = m.translucent.vertices.iter().filter(|v| v.face != 2);
        assert_eq!(sides.count(), 0);
        assert!(m.translucent.vertices.iter().any(|v| v.face == 2));
    }
    // 旁边真是空气时照画，上沿不高过水面。
    w.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::default());
    for mesher in [&lod2, &lod4] {
        let m = mesh(mesher, &w, &r);
        let height = |face: u8| {
            let on = m
                .translucent
                .vertices
                .iter()
                .filter(move |v| v.face == face);
            on.map(|v| v.pos[1]).fold(f32::MIN, f32::max)
        };
        assert_eq!((height(0), height(1)), (height(2), f32::MIN));
        assert_eq!(height(2), 10.);
    }
}

/// 上面的区块没载入时，贴着区块顶的水面照画。
#[test]
fn water_under_an_unloaded_chunk_keeps_its_surface() {
    let (r, src, _) = reg();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.set_block(BlockPos::new(4, 15, 4), src);
    for mesher in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher] {
        let m = mesh(mesher, &w, &r);
        let top = m.translucent.vertices.iter().filter(|v| v.face == 2);
        assert_eq!(top.count(), 4);
    }
}
