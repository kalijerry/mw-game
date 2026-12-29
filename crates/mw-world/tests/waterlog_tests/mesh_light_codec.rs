//! 含水方块网格剔面、光照衰减、`MWWL` v1 编解码与支撑破坏保水测试。

use super::{env, world};
use mw_world::chunk::archive;
use mw_world::*;

#[test]
fn waterlog_mesh_culls_shared_water_faces_and_attenuates_light() {
    let e = env();
    let mut w = world();
    let p = BlockPos::new(5, 5, 5);
    let nb = BlockPos::new(6, 5, 5);
    w.set_block_with(p, e.water, &e.reg);
    w.set_block_with(p, e.slab, &e.reg);
    w.set_block_with(nb, e.water, &e.reg);
    for m in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher] {
        let mesh = m.mesh(&w, &e.reg, ChunkPos::new(0, 0, 0));
        assert!(!mesh.opaque.is_empty(), "半砖本体可见");
        assert!(!mesh.translucent.is_empty(), "伴生水体可见");
        let inner = mesh
            .translucent
            .vertices
            .iter()
            .filter(|v| (v.pos[0] - 6.0).abs() < 1e-5 && (v.face == 0 || v.face == 1))
            .count();
        assert_eq!(inner, 0, "共享水体面必须剔除");
    }
    let mut w_dry = world();
    let mut w_wet = world();
    w_dry.set_block_with(BlockPos::new(5, 10, 5), e.slab, &e.reg);
    w_wet.set_block_with(BlockPos::new(5, 10, 5), e.water, &e.reg);
    w_wet.set_block_with(BlockPos::new(5, 10, 5), e.slab, &e.reg);
    FloodLight.update(&mut w_dry, &e.reg);
    FloodLight.update(&mut w_wet, &e.reg);
    let dry_sky = w_dry.light(BlockPos::new(5, 10, 5)).sky;
    let wet_sky = w_wet.light(BlockPos::new(5, 10, 5)).sky;
    assert!(
        wet_sky < dry_sky,
        "含水方块应衰减天光: {wet_sky} vs {dry_sky}"
    );
}

#[test]
fn waterlog_codec_round_trips_far_coords_and_keeps_mwch_v3_intact() {
    let e = env();
    let far_chunk = ChunkPos::new(100_000_000, -3, -200_000_000);
    let mut w = World::new();
    w.insert_chunk(far_chunk, Chunk::default());
    let p = far_chunk.origin().offset([3, 4, 5]);
    w.set_block_with(p, e.water, &e.reg);
    w.set_block_with(p, e.stairs, &e.reg);

    let chunk_bytes = archive::encode(far_chunk, w.chunk(far_chunk).unwrap(), &e.reg).unwrap();
    assert_eq!(chunk_bytes[4], 3);
    let loaded = archive::decode(&chunk_bytes, &e.reg).unwrap();
    assert_eq!(loaded.pos, far_chunk);
    assert_eq!(loaded.chunk.get(p.local()), e.stairs);

    let wl = w.waterlog_chunk(far_chunk).unwrap().clone();
    let bytes = encode_chunk_waterlog(far_chunk, &wl).unwrap();
    let (back_pos, back_wl) = decode_chunk_waterlog(&bytes).unwrap();
    assert_eq!(back_pos, far_chunk);
    assert_eq!(back_wl, wl);
    let mut tampered = bytes.clone();
    *tampered.last_mut().unwrap() ^= 0xff;
    assert!(decode_chunk_waterlog(&tampered).is_err());

    let mut sw = world();
    let mut sup = Support::new();
    let lp = BlockPos::new(3, 5, 3);
    sw.set_block(lp.offset([0, -1, 0]), e.stone);
    sw.set_block_with(lp, e.water, &e.reg);
    sw.set_block_with(lp, e.lantern, &e.reg);
    sw.set_block(lp.offset([0, -1, 0]), AIR);
    sup.notice(lp);
    let broke = sup.step(&mut sw, &e.reg, 16);
    assert_eq!(broke.len(), 1);
    assert_eq!(sw.block(lp), Some(e.water));

    // `buffer_chest_t2` 等不透明整格工业方块不得误判为可含水。
    assert!(!is_waterloggable_def(&BlockDef::solid(
        "base:buffer_chest_t2",
        1
    )));
    // 越界区块坐标应被 MWWL v1 拒绝编码。
    let bad_pos = ChunkPos::new(Coord::MAX, 0, 0);
    assert!(encode_chunk_waterlog(bad_pos, &wl).is_err());
}

#[test]
fn edit_chunk_repeated_same_cell_matches_set_block_with() {
    let e = env();
    let cp = ChunkPos::new(0, 0, 0);
    let lp_a = LocalPos::new(2, 2, 2);
    let lp_b = LocalPos::new(4, 2, 2);
    let pos_a = cp.origin().offset([2, 2, 2]);
    let pos_b = cp.origin().offset([4, 2, 2]);

    // 场景 A：原无含水记录，同格依次写 [water, slab, AIR] -> 水源恢复且无幽灵含水。
    let mut w_bulk = world();
    let mut w_seq = world();
    let edits_a = [(lp_a, e.water), (lp_a, e.slab), (lp_a, AIR)];
    w_bulk.edit_chunk(cp, &edits_a, &e.reg);
    for (_, id) in edits_a {
        w_seq.set_block_with(pos_a, id, &e.reg);
    }
    assert_eq!(w_bulk.block(pos_a), Some(e.water));
    assert_eq!(w_bulk.waterlog(pos_a), None);
    assert_eq!(w_bulk.block(pos_a), w_seq.block(pos_a));
    assert_eq!(w_bulk.waterlog(pos_a), w_seq.waterlog(pos_a));

    // 场景 B：原为含水半砖，同格依次写 [stone, stairs] -> 清除旧含水，不误恢复。
    for w in [&mut w_bulk, &mut w_seq] {
        w.set_block_with(pos_b, e.water, &e.reg);
        w.set_block_with(pos_b, e.slab, &e.reg);
    }
    let edits_b = [(lp_b, e.stone), (lp_b, e.stairs)];
    w_bulk.edit_chunk(cp, &edits_b, &e.reg);
    for (_, id) in edits_b {
        w_seq.set_block_with(pos_b, id, &e.reg);
    }
    assert_eq!(w_bulk.block(pos_b), Some(e.stairs));
    assert_eq!(w_bulk.waterlog(pos_b), None);
    assert_eq!(w_bulk.block(pos_b), w_seq.block(pos_b));
    assert_eq!(w_bulk.waterlog(pos_b), w_seq.waterlog(pos_b));

    // 熔岩隔着下半砖整面遮挡的底面不触发接触硬化（四面围石避免水从开放侧面绕流下去）。
    let mut cw = world();
    let mut sim = FluidSim::new();
    let slab_pos = BlockPos::new(6, 5, 6);
    let lava_below = BlockPos::new(6, 4, 6);
    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        cw.set_block(slab_pos.offset(d), e.stone);
    }
    cw.set_block_with(slab_pos, e.water, &e.reg);
    cw.set_block_with(slab_pos, e.slab, &e.reg);
    cw.set_block_with(lava_below, e.lava, &e.reg);
    sim.notify(&cw, &e.reg, lava_below, 0);
    for t in 0..80 {
        sim.step(&mut cw, &e.reg, t, usize::MAX);
    }
    assert_eq!(cw.block(lava_below), Some(e.lava));
}
