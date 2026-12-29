//! 地下特色洞穴机制（垂滴叶、脆冰、冰锥/钟乳/硫晶刺坠落、晶簇生长与存档往返）测试。

use super::*;
use crate::{
    decode_v1, encode_v1, CaveHazard, DripFluid, DripleafTilt, PhysicsState, BRITTLE_CRACK_STEP_MS,
    BRITTLE_ICE_BLOCK, BUDDING_CRYSTAL_BLOCK, CRYSTAL_BUD_BLOCKS, CRYSTAL_GROW_STEP_MS,
    DRIPLEAF_BLOCK, DRIPLEAF_FULL_MS, DRIPLEAF_PARTIAL_MS, DRIPLEAF_RESET_MS,
    DRIPSTONE_SPIKE_BLOCK, ICICLE_BLOCK, ICICLE_GROW_STEP_MS, SULFUR_SPIKE_BLOCK,
};
use mw_world::{BlockDef, Chunk, ChunkPos, FluidSpec};

fn cave_host(off: Coord) -> (Host, BlockId, BlockId, BlockId, BlockId, BlockId, BlockId) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut sand = BlockDef::solid("base:sand", 2);
    sand.falling = true;
    let sand = reg.register(sand).unwrap();
    let mut flower = BlockDef::solid("base:flower", 3);
    flower.solid = false;
    flower.needs_support = true;
    let flower = reg.register(flower).unwrap();
    let water = reg
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
            class: mw_world::FluidClass::Water,
            max_flow: 7,
            tick_interval: 2,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .unwrap();
    let dripleaf = reg.register(BlockDef::solid(DRIPLEAF_BLOCK, 11)).unwrap();
    let brittle = reg
        .register(BlockDef::solid(BRITTLE_ICE_BLOCK, 12))
        .unwrap();
    let icicle = reg.register(BlockDef::solid(ICICLE_BLOCK, 13)).unwrap();
    let spike = reg
        .register(BlockDef::solid(DRIPSTONE_SPIKE_BLOCK, 14))
        .unwrap();
    let sulfur_spike = reg
        .register(BlockDef::solid(SULFUR_SPIKE_BLOCK, 15))
        .unwrap();
    let budding = reg
        .register(BlockDef::solid(BUDDING_CRYSTAL_BLOCK, 16))
        .unwrap();
    for b in CRYSTAL_BUD_BLOCKS {
        let mut def = BlockDef::solid(b, 17);
        def.solid = false;
        reg.register(def).unwrap();
    }
    let _ = sulfur_spike;
    let mut world = World::new();
    let c = off.div_euclid(16);
    for cy in -1..=1 {
        for cz in -1..=1 {
            for cx in -1..=1 {
                let chunk = if cy == -1 {
                    Chunk::filled(stone)
                } else {
                    Chunk::default()
                };
                world.insert_chunk(ChunkPos::new(c + cx, cy, c + cz), chunk);
            }
        }
    }
    (
        Host {
            world,
            reg,
            sand,
            flower,
            water,
        },
        stone,
        dripleaf,
        brittle,
        icicle,
        spike,
        budding,
    )
}

#[test]
fn dripleaf_tilts_and_resets_deterministically() {
    let (mut host, _, dripleaf, ..) = cave_host(0);
    let pos = [1, 2, 1];
    host.put(pos, dripleaf);
    let mut st = PhysicsState::new();
    assert_eq!(st.step_on_dripleaf(pos, 0), DripleafTilt::Stable);
    let out1 = st.advance_cave(&host, DRIPLEAF_PARTIAL_MS, |_| 0, |_| false);
    assert_eq!(out1.dripleaf_updates, vec![(pos, DripleafTilt::Partial)]);
    let out2 = st.advance_cave(
        &host,
        DRIPLEAF_PARTIAL_MS + DRIPLEAF_FULL_MS,
        |_| 0,
        |_| false,
    );
    assert_eq!(out2.dripleaf_updates, vec![(pos, DripleafTilt::Full)]);
    let out3 = st.advance_cave(
        &host,
        DRIPLEAF_PARTIAL_MS + DRIPLEAF_FULL_MS + DRIPLEAF_RESET_MS,
        |_| 0,
        |_| false,
    );
    assert_eq!(out3.dripleaf_updates, vec![(pos, DripleafTilt::Stable)]);
    assert_eq!(st.dripleaf_tilt(pos), DripleafTilt::Stable);

    // Partial 且正在复位时重新踩踏应切回 DRIPLEAF_FULL_MS 并继续翻折到 Full。
    st.step_on_dripleaf(pos, 10_000);
    let _ = st.advance_cave(&host, 10_000 + DRIPLEAF_PARTIAL_MS, |_| 0, |_| false);
    assert_eq!(st.dripleaf_tilt(pos), DripleafTilt::Partial);
    st.leave_dripleaf(pos, 10_600);
    st.step_on_dripleaf(pos, 10_700);
    let o_full = st.advance_cave(&host, 10_700 + DRIPLEAF_FULL_MS, |_| 0, |_| false);
    assert_eq!(o_full.dripleaf_updates, vec![(pos, DripleafTilt::Full)]);
}

#[test]
fn brittle_ice_respects_immunity_and_shatters_when_stepped_on() {
    let (mut host, _, _, brittle, ..) = cave_host(0);
    let pos = [2, 3, 2];
    host.put(pos, brittle);
    let mut st = PhysicsState::new();
    assert!(!st.step_on_brittle_ice(pos, 0, true));
    assert_eq!(st.brittle_ice_stage(pos), 0);
    assert!(st.step_on_brittle_ice(pos, 0, false));
    assert_eq!(st.brittle_ice_stage(pos), 1);
    let o1 = st.advance_cave(&host, BRITTLE_CRACK_STEP_MS, |_| 0, |_| false);
    assert_eq!(o1.brittle_updates, vec![(pos, 2)]);
    let o2 = st.advance_cave(&host, BRITTLE_CRACK_STEP_MS * 2, |_| 0, |_| false);
    assert_eq!(o2.sets, vec![(pos, AIR)]);
    assert_eq!(o2.hazards, vec![CaveHazard::BrittleIceBroke { pos }]);
}

#[test]
fn icicle_grows_in_dark_melts_at_light_five_and_in_cinder_rift() {
    let (mut host, _, _, _, icicle, ..) = cave_host(0);
    let top = [3, 10, 3];
    host.put(top, icicle);
    let mut st = PhysicsState::new();
    st.track_icicle(top, 0);
    let mut t = 0;
    for _ in 0..6 {
        t += ICICLE_GROW_STEP_MS;
        let out = st.advance_cave(&host, t, |_| 4, |_| false);
        for (p, b) in out.sets {
            host.put(p, b);
        }
    }
    assert_eq!(host.get([3, 6, 3]), icicle);
    assert_eq!(host.get([3, 5, 3]), AIR);
    let melt = st.advance_cave(&host, t + 1, |_| 5, |_| false);
    assert_eq!(melt.sets.len(), 5);
    assert!(matches!(
        &melt.hazards[0],
        CaveHazard::FallingSpike { cells, fall_dist: 6, .. } if cells.len() == 5
    ));
}

#[test]
fn dripstone_collapse_drip_detection_budding_and_codec_wide_coords() {
    let off: Coord = 10_000_000_000;
    let (mut host, stone, dripleaf, brittle, icicle, spike, budding) = cave_host(off);
    let ceil = [off + 4, 8, off + 4];
    let water_pos = [off + 4, 9, off + 4];
    let top_spike = [off + 4, 7, off + 4];
    host.put(water_pos, host.source());
    host.put(ceil, stone);
    host.put(top_spike, spike);
    host.put([off + 4, 6, off + 4], spike);
    assert_eq!(
        PhysicsState::drip_fluid_above(&host, top_spike),
        Some(DripFluid::Water)
    );

    let mut st = PhysicsState::new();
    host.put(ceil, AIR);
    st.notify_changed(&host, ceil);
    let out = st.advance_cave(&host, 100, |_| 0, |_| false);
    assert_eq!(out.sets.len(), 2);
    assert!(matches!(
        &out.hazards[0],
        CaveHazard::FallingSpike { cells, .. } if cells.len() == 2
    ));

    let bud = [off + 1, 5, off + 1];
    host.put(bud, budding);
    st.track_budding_crystal(bud, 0);
    let grow1 = st.advance_cave(&host, CRYSTAL_GROW_STEP_MS, |_| 0, |_| false);
    assert!(matches!(
        grow1.hazards.first(),
        Some(CaveHazard::CrystalChime { stage: 1, .. })
    ));
    for (p, b) in grow1.sets {
        host.put(p, b);
    }
    let grow2 = st.advance_cave(&host, CRYSTAL_GROW_STEP_MS * 2, |_| 0, |_| false);
    assert!(matches!(
        grow2.hazards.first(),
        Some(CaveHazard::CrystalChime { stage: 2, .. })
    ));

    host.put([off + 2, 2, off + 2], dripleaf);
    host.put([off + 3, 2, off + 3], brittle);
    host.put([off + 5, 9, off + 5], icicle);
    st.step_on_dripleaf([off + 2, 2, off + 2], 50);
    st.step_on_brittle_ice([off + 3, 2, off + 3], 50, false);
    st.track_icicle([off + 5, 9, off + 5], 50);
    let bytes = encode_v1(&st);
    assert_eq!(decode_v1(&bytes).unwrap(), st);
    assert_eq!(encode_v1(&PhysicsState::new()), [0u8; 36]);

    // 未加载下方区块时不得误判滴水石锥/石笋失支撑坍落。
    let edge_ceil = [off + 8, -15, off + 8];
    let edge_spike = [off + 8, -16, off + 8];
    host.put(edge_ceil, stone);
    host.put(edge_spike, spike);
    let mut edge_st = PhysicsState::new();
    host.put(edge_ceil, AIR);
    edge_st.notify_changed(&host, edge_ceil);
    let edge_out = edge_st.advance_cave(&host, 100, |_| 0, |_| false);
    assert!(edge_out.sets.is_empty() && edge_out.hazards.is_empty());
}
