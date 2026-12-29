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
}
