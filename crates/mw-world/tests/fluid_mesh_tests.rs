use mw_world::*;

fn reg() -> (Registry, BlockId, BlockId) {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let w = r
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .unwrap();
    let src = r.fluid_block(w, 8).unwrap();
    let flow = r.fluid_block(w, 4).unwrap();
    (r, src, flow)
}

fn world() -> World {
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    w
}

fn mesh(mesher: &dyn ChunkMesher, w: &World, r: &Registry) -> ChunkMesh {
    mesher.mesh(w, r, ChunkPos::new(0, 0, 0))
}

#[test]
fn single_source_has_lowered_top_and_goes_to_translucent_group() {
    let (r, src, _) = reg();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), src);
    for m in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher] {
        let out = mesh(m, &w, &r);
        assert!(out.opaque.is_empty());
        assert_eq!(out.translucent.vertices.len(), 24);
        let top: Vec<_> = out
            .translucent
            .vertices
            .iter()
            .filter(|v| v.flags & FLAG_LIQUID_SURFACE != 0)
            .collect();
        assert_eq!(top.len(), 4);
        assert!(top
            .iter()
            .all(|v| (v.pos[1] - (3.0 + SOURCE_HEIGHT)).abs() < 1e-6));
    }
}

#[test]
fn adjacent_cells_share_no_inner_faces_and_edges_match() {
    let (r, src, flow) = reg();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), src);
    w.set_block(BlockPos::new(4, 3, 3), flow);
    let out = mesh(&FaceCullMesher, &w, &r).translucent;
    assert_eq!(out.vertices.len() / 4, 10);
    // 共用边（x = 4）两侧的顶面角高度一致。
    let top_on_edge: Vec<f32> = out
        .vertices
        .iter()
        .filter(|v| v.flags & FLAG_LIQUID_SURFACE != 0 && v.pos[0] == 4.0)
        .map(|v| v.pos[1])
        .collect();
    assert_eq!(top_on_edge.len(), 4);
    assert!(top_on_edge
        .iter()
        .all(|&y| (y - top_on_edge[0]).abs() < 1e-6));
}

#[test]
fn covered_cell_is_full_height_and_has_no_top() {
    let (r, src, _) = reg();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), src);
    w.set_block(BlockPos::new(3, 4, 3), src);
    let out = mesh(&FaceCullMesher, &w, &r).translucent;
    let max_y = out.vertices.iter().map(|v| v.pos[1]).fold(0.0, f32::max);
    assert!((max_y - (4.0 + SOURCE_HEIGHT)).abs() < 1e-6);
    // 下层顶面不输出，侧面升到 y = 4。
    assert!(out.vertices.iter().any(|v| (v.pos[1] - 4.0).abs() < 1e-6));
    assert_eq!(out.vertices.len() / 4, 5 + 5);
}

#[test]
fn water_dims_sky_light_by_depth() {
    let (r, src, _) = reg();
    let mut w = world();
    for y in 0..4 {
        for z in 0..16 {
            for x in 0..16 {
                w.set_block(BlockPos::new(x, y, z), src);
            }
        }
    }
    FloodLight.update(&mut w, &r);
    let sky = |y: i32| w.light(BlockPos::new(8, y, 8)).sky;
    assert_eq!(sky(4), 15);
    assert_eq!((sky(3), sky(2), sky(1), sky(0)), (14, 12, 10, 8));
}

#[test]
fn winding_of_fluid_faces_points_outward() {
    let (r, src, flow) = reg();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), src);
    w.set_block(BlockPos::new(4, 3, 3), flow);
    let m = mesh(&FaceCullMesher, &w, &r).translucent;
    for tri in m.indices.chunks(3) {
        let p: Vec<[f32; 3]> = tri.iter().map(|&i| m.vertices[i as usize].pos).collect();
        let f = Face::ALL[m.vertices[tri[0] as usize].face as usize].normal();
        let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let b = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let c = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let dot = c[0] * f[0] as f32 + c[1] * f[1] as f32 + c[2] * f[2] as f32;
        assert!(dot >= 0.0, "三角形朝向应向外或退化");
    }
}

/// 水跨进粗区块时，边界上不立水墙：邻居真是水、真是岸都一样，真是空气才画侧面。
#[test]
fn water_beside_a_coarse_chunk_has_no_wall_unless_it_really_ends_there() {
    let (r, src, _) = reg();
    let stone = BlockId(1);
    let is_coarse = |c: ChunkPos| c == ChunkPos::new(1, 0, 0);
    let walls = |beyond: BlockId| {
        let mut w = World::new();
        for x in 0..2 {
            w.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::default());
        }
        for z in 0..16 {
            for x in 0..32 {
                w.set_block(BlockPos::new(x, 7, z), stone);
                w.set_block(BlockPos::new(x, 8, z), if x < 16 { src } else { beyond });
            }
        }
        let view = CoarseView::new(&w, &is_coarse);
        [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher].map(|mesher| {
            let m = mesher.mesh(&view, &r, ChunkPos::new(0, 0, 0));
            // 石底朝粗区块的侧面照画，盖住粗细之间的缝。
            assert!(m.opaque.vertices.iter().any(|v| v.face == 0));
            let side = m.translucent.vertices.iter().filter(|v| v.face == 0);
            side.count()
        })
    };
    assert_eq!(walls(src), [0; 2]);
    assert_eq!(walls(stone), [0; 2]);
    assert_eq!(walls(AIR), [16 * 4; 2]);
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

#[test]
fn a_sloping_surface_says_which_way_it_flows() {
    let (r, src, flow) = reg();
    let tops = |cells: &[(i32, i32, i32, BlockId)]| {
        let mut w = world();
        for &(x, y, z, id) in cells {
            w.set_block(BlockPos::new(x, y, z), id);
        }
        let out = mesh(&GreedyMesher, &w, &r);
        let on_top = |v: &&Vertex| v.flags & FLAG_LIQUID_SURFACE != 0;
        let tops = out.translucent.vertices.iter().filter(on_top);
        tops.map(|v| (v.pos, v.uv)).collect::<Vec<_>>()
    };
    // 石头围着的水是静的，上面压着水的也一样。
    let mut pool: Vec<_> = (0..5)
        .flat_map(|x| (0..5).map(move |z| (x + 2, 3, z + 2)))
        .map(|(x, y, z)| {
            let inside = (3..6).contains(&x) && (3..6).contains(&z);
            (x, y, z, if inside { src } else { BlockId(1) })
        })
        .collect();
    assert!(tops(&pool).iter().all(|(_, uv)| *uv == [0.; 2]));
    pool.push((4, 4, 4, src));
    assert!(tops(&pool)
        .iter()
        .filter(|(p, _)| p[1] <= 4.)
        .all(|(_, uv)| *uv == [0.; 2]));
    // 水面画的流向就是推动人和物品的那一份：每个角是共用它的几格的平均。
    let cells = [(3, 3, 3, src), (4, 3, 3, flow), (4, 3, 4, flow)];
    let mut w = world();
    for (x, y, z, id) in cells {
        w.set_block(BlockPos::new(x, y, z), id);
    }
    let all = tops(&cells);
    assert!(all.iter().any(|(_, uv)| uv[0].hypot(uv[1]) > 0.5));
    for (pos, uv) in &all {
        let touches = |c: i32, p: f32| c as f32 == p || (c + 1) as f32 == p;
        let round = cells
            .iter()
            .filter(|c| touches(c.0, pos[0]) && touches(c.2, pos[2]));
        let each: Vec<_> = round
            .map(|c| mw_world::drift(&w, &r, BlockPos::new(c.0, c.1, c.2)))
            .collect();
        for a in 0..2 {
            let mean = each.iter().map(|v| v[a]).sum::<f32>() / each.len() as f32;
            assert!((uv[a] - mean).abs() < 1e-5, "{pos:?} {uv:?}");
        }
    }
    // 跨区块也连着：两个区块在共用的边上算出同样的流向。
    let mut w = world();
    w.set_block(BlockPos::new(CHUNK_SIZE - 2, 3, 3), BlockId(1));
    w.set_block(BlockPos::new(CHUNK_SIZE - 1, 3, 3), src);
    w.set_block(BlockPos::new(CHUNK_SIZE, 3, 3), flow);
    let along = |chunk: i32| {
        let m = GreedyMesher.mesh(&w, &r, ChunkPos::new(chunk, 0, 0));
        let seam = (CHUNK_SIZE * (1 - chunk)) as f32;
        let on_seam = |v: &&Vertex| v.flags & FLAG_LIQUID_SURFACE != 0 && v.pos[0] == seam;
        let near = m.translucent.vertices.iter().filter(on_seam);
        near.map(|v| v.uv).collect::<Vec<_>>()
    };
    let (west, east) = (along(0), along(1));
    assert_eq!((west.len(), east.len()), (2, 2));
    assert!(west.iter().chain(&east).all(|uv| *uv == west[0]) && west[0] != [0.; 2]);
}
